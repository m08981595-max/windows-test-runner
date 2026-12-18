/* Copyright (c) 2019 The Brave Authors. All rights reserved.
 * Copyright (c) 2020 The Brave Authors. All rights reserved.
 * Copyright (c) 2026 The Brave Authors. All rights reserved.
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this file,
 * You can obtain one at https://mozilla.org/MPL/2.0/. */

//! معاملات محدّث Brave Stats — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفان بترتيب الأصل وقيمهما وفروعهما حرفيًا:
//! - `browser/brave_stats/brave_stats_updater_params.h`
//! - `browser/brave_stats/brave_stats_updater_params.cc`
//! - ثابتا pref من `components/constants/pref_names.h`
//!   و`components/brave_referrals/common/pref_names.h`
//!   و`components/serp_metrics/pref_names.h` كما
//!   يستعملها هذا الملف فقط، وتعداد
//!   `components/serp_metrics/serp_metric_type.h` بقيمه.
//!
//! اختبار الأصل لهذه الوحدة داخل
//! `browser/brave_stats/brave_stats_updater_unittest.cc`
//! (757 سطرًا) مختلط ببقية المحدّث غير المترجمة؛ لم
//! يُعكس هنا، واختبارات أسفل الملف من عندنا على الفروع
//! (عيب صريح في وثيقة الموجة).
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `PrefService*` لا يُحتفظ به مؤشرًا؛ القيم تُقرأ عند
//!   البناء كما `LoadPrefs` و`SavePrefs` تأخذ الخدمة
//!   صراحة. أسماء الـprefs حرفية أسفل الملف.
//! - `GetFirstRunTime(stats_pref_service_)` من
//!   [`crate::first_run_util`] قيمته وسيط صريح
//!   `first_run_time` عند البناء، و`base::Time::Now()`
//!   ساعة حد تمرَّر قيمتها؛ المتغيران العالميان
//!   `g_current_time` و`g_force_first_run` ودالتا
//!   ضبطهما للاختبار حقول/دوال على النسخة هنا بدل
//!   العالمية.
//! - `headless::IsHeadlessMode()` ومفتاح
//!   `switches::kEnableAutomation` (Chromium، ليستا في
//!   اللقطة) مدخلان صريحان لدالة
//!   [`is_headless_or_automation_mode`].
//! - `serp_metrics::SerpMetricsAllProfilesAggregator`
//!   (مكوّن آخر لم يُترجم بعد) حد
//!   [`SerpMetricsAllProfilesAggregator`] بالعمليتين
//!   المستدعاتين فقط.
//! - `GURL` و`net::AppendQueryParameter` (Chromium
//!   `url/` و`net/base/url_util.h`، ليستا في اللقطة):
//!   الرابط نص، وإلحاق المعامل بترميز نسبة مئوية
//!   للأحرف غير المحفوظة؛ تقنين GURL الكامل وقواعد
//!   هروب net الدقيقة عند حد الربط. أسماء المعاملات
//!   وترتيبها وقيمها حرفية كما الأصل. وجهة الإرسال
//!   نفسها خدمة تحتاج مقابلًا عندنا (عيب صريح في
//!   وثيقة الموجة)؛ لا طلب يخرج من هذه الوحدة.
//! - `base::CompareCaseInsensitiveASCII` مقارنة ASCII
//!   بلا حساسية حالة كما الأصل.

use crate::bounds::{CommandLine, FeatureList, PrefService, Time, TimeDelta};
use crate::brave_stats_features::is_headless_client_refcode_enabled;
use crate::brave_stats_updater_util::{get_date_as_ymd, get_iso_week_number, get_last_monday_time};

/// يقابل `kHeadlessRefcode`.
pub const K_HEADLESS_REFCODE: &str = "HED001";

// أسماء prefs كما يستعملها هذا الملف فقط، حرفيًا من
// ملفاتها الأصلية (انظر رأس الملف).
const K_LAST_CHECK_YMD: &str = "brave.stats.last_check_ymd";
const K_LAST_CHECK_WOY: &str = "brave.stats.last_check_woy";
const K_LAST_CHECK_MONTH: &str = "brave.stats.last_check_month";
const K_FIRST_CHECK_MADE: &str = "brave.stats.first_check_made";
const K_WEEK_OF_INSTALLATION: &str = "brave.stats.week_of_installation";
const K_REFERRAL_PROMO_CODE: &str = "brave.referral.promo_code";
const K_LAST_REPORTED_AT: &str = "brave.serp_metrics.last_reported_at";

/// يقابل `g_dtoi_delete_delta = base::Seconds(30 * 24 *
/// 60 * 60)` في النطاق المجهول.
const G_DTOI_DELETE_DELTA: TimeDelta = TimeDelta::seconds(30 * 24 * 60 * 60);

/// يقابل `enum class serp_metrics::SerpMetricType` بقيمه
/// وترتيبه.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SerpMetricType {
    /// يقابل `SerpMetricType::kUndefined`.
    KUndefined,
    /// يقابل `SerpMetricType::kBrave`.
    KBrave,
    /// يقابل `SerpMetricType::kGoogle`.
    KGoogle,
    /// يقابل `SerpMetricType::kOther`.
    KOther,
}

/// حد `serp_metrics::SerpMetricsAllProfilesAggregator`
/// بالعمليتين المستدعاتين في هذا الملف فقط.
pub trait SerpMetricsAllProfilesAggregator {
    /// يقابل `GetSearchCountForYesterday(type,
    /// last_reported_at)`؛ النداء هنا بـ`std::nullopt`
    /// كما الأصل فيمرَّر `None`.
    fn get_search_count_for_yesterday(
        &self,
        metric_type: SerpMetricType,
        last_reported_at: Option<Time>,
    ) -> usize;
    /// يقابل `GetSearchCountForStalePeriod(
    /// last_reported_at)`؛ النداء هنا بـ`std::nullopt`
    /// كما الأصل فيمرَّر `None`.
    fn get_search_count_for_stale_period(&self, last_reported_at: Option<Time>) -> usize;
}

/// يقابل `IsHeadlessOrAutomationMode()` بفرعه؛ مدخلا
/// headless ومفتاح الأتمتة حدا ربط (انظر رأس الملف)،
/// واسم المفتاح `enable-automation` من Chromium
/// `content/public/common/content_switches.h` كما
/// يستعمله الأصل عبر `switches::kEnableAutomation`.
pub fn is_headless_or_automation_mode(headless_mode: bool, command_line: &dyn CommandLine) -> bool {
    headless_mode || command_line.has_switch("enable-automation")
}

/// يقابل `class BraveStatsUpdaterParams` بحقوله وترتيبها
/// كما في الأصل، عدا مؤشر الخدمة والعالميين (انظر رأس
/// الملف).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BraveStatsUpdaterParams {
    ymd: String,
    woy: i32,
    month: i32,
    last_check_ymd: String,
    last_check_woy: i32,
    last_check_month: i32,
    first_check_made: bool,
    week_of_installation: String,
    date_of_installation: Time,
    referral_promo_code: String,
    current_time_override: Option<Time>,
    force_first_run: bool,
}

impl BraveStatsUpdaterParams {
    /// يقابل المنشئ المفوّض
    /// `BraveStatsUpdaterParams(stats_pref_service)`
    /// الذي يحسب ymd وwoy والشهر من الوقت الحالي؛
    /// الوقت الحالي ووقت أول تشغيل وسيطان صريحان (انظر
    /// رأس الملف).
    pub fn new_current(
        stats_pref_service: &dyn PrefService,
        first_run_time: Time,
        now: Time,
    ) -> Self {
        Self::new(
            stats_pref_service,
            get_current_date_as_ymd(now),
            get_current_iso_week_number(now),
            get_current_month(now),
            first_run_time,
            now,
        )
    }

    /// يقابل المنشئ
    /// `BraveStatsUpdaterParams(stats_pref_service, ymd,
    /// woy, month)` مع `LoadPrefs()` بترتيب الأصل؛ وقت
    /// أول تشغيل والوقت الحالي وسيطان صريحان (انظر رأس
    /// الملف).
    pub fn new(
        stats_pref_service: &dyn PrefService,
        ymd: String,
        woy: i32,
        month: i32,
        first_run_time: Time,
        now: Time,
    ) -> Self {
        let mut params = BraveStatsUpdaterParams {
            ymd,
            woy,
            month,
            last_check_ymd: String::new(),
            last_check_woy: 0,
            last_check_month: 0,
            first_check_made: false,
            week_of_installation: String::new(),
            date_of_installation: Time::NULL,
            referral_promo_code: String::new(),
            current_time_override: None,
            force_first_run: false,
        };
        params.load_prefs(stats_pref_service, first_run_time, now);
        params
    }

    /// يقابل `GetDailyParam()`: مقارنة ASCII بلا حساسية
    /// حالة نتيجتها 1 (أكبر) كما الأصل.
    pub fn get_daily_param(&self) -> String {
        boolean_to_string(
            compare_case_insensitive_ascii(&self.ymd, &self.last_check_ymd)
                == std::cmp::Ordering::Greater,
        )
    }

    /// يقابل `GetWeeklyParam()`.
    pub fn get_weekly_param(&self) -> String {
        boolean_to_string(self.last_check_woy == 0 || self.woy != self.last_check_woy)
    }

    /// يقابل `GetMonthlyParam()`.
    pub fn get_monthly_param(&self) -> String {
        boolean_to_string(self.last_check_month == 0 || self.month != self.last_check_month)
    }

    /// يقابل `GetFirstCheckMadeParam()`.
    pub fn get_first_check_made_param(&self) -> String {
        boolean_to_string(!self.first_check_made)
    }

    /// يقابل `GetWeekOfInstallationParam()`.
    pub fn get_week_of_installation_param(&self) -> &str {
        &self.week_of_installation
    }

    /// يقابل `GetDateOfInstallationParam()` بفرعه كما
    /// الأصل؛ الوقت الحالي وسيط صريح (انظر رأس الملف).
    pub fn get_date_of_installation_param(&self, now: Time) -> String {
        if self.get_current_time_now(now) - self.date_of_installation >= G_DTOI_DELETE_DELTA {
            "null".to_string()
        } else {
            get_date_as_ymd(self.date_of_installation, false)
        }
    }

    /// يقابل `GetReferralCodeParam()` بفرعه كما الأصل؛
    /// مدخل headless/الأتمتة وقائمة الـfeatures حدا ربط
    /// (انظر رأس الملف).
    pub fn get_referral_code_param(
        &self,
        headless_or_automation_mode: bool,
        feature_list: &dyn FeatureList,
    ) -> String {
        if headless_or_automation_mode && is_headless_client_refcode_enabled(feature_list) {
            return K_HEADLESS_REFCODE.to_string();
        }
        if self.referral_promo_code.is_empty() {
            "none".to_string()
        } else {
            self.referral_promo_code.clone()
        }
    }

    /// يقابل `LoadPrefs()` بترتيب قراءات الأصل وفروعه؛
    /// `LOG(WARNING)` عند تاريخ أول تشغيل فارغ تسجيل
    /// تشخيصي لا مقابل له.
    fn load_prefs(
        &mut self,
        stats_pref_service: &dyn PrefService,
        first_run_time: Time,
        now: Time,
    ) {
        self.last_check_ymd = stats_pref_service.get_string(K_LAST_CHECK_YMD);
        self.last_check_woy = stats_pref_service.get_integer(K_LAST_CHECK_WOY);
        self.last_check_month = stats_pref_service.get_integer(K_LAST_CHECK_MONTH);
        self.first_check_made = stats_pref_service.get_boolean(K_FIRST_CHECK_MADE);
        self.week_of_installation = stats_pref_service.get_string(K_WEEK_OF_INSTALLATION);
        if self.week_of_installation.is_empty() {
            self.week_of_installation = get_last_monday_as_ymd(self.get_current_time_now(now));
        }

        if self.should_force_first_run() {
            self.date_of_installation = self.get_current_time_now(now);
        } else {
            self.date_of_installation = first_run_time;
        }

        self.referral_promo_code = stats_pref_service.get_string(K_REFERRAL_PROMO_CODE);
    }

    /// يقابل `SavePrefs()` بترتيب كتابات الأصل؛ الخدمة
    /// والوقت الحالي وسيطان صريحان (انظر رأس الملف).
    pub fn save_prefs(&self, stats_pref_service: &mut dyn PrefService, now: Time) {
        stats_pref_service.set_string(K_LAST_CHECK_YMD, &self.ymd);
        stats_pref_service.set_integer(K_LAST_CHECK_WOY, self.woy);
        stats_pref_service.set_integer(K_LAST_CHECK_MONTH, self.month);
        stats_pref_service.set_boolean(K_FIRST_CHECK_MADE, true);
        stats_pref_service.set_string(K_WEEK_OF_INSTALLATION, &self.week_of_installation);
        // `kLastReportedAt` records the time of the last successful ping; this
        // method is only reached after a confirmed 2xx server response.
        stats_pref_service.set_time(K_LAST_REPORTED_AT, self.get_current_time_now(now));
    }

    /// يقابل `GetReferenceTime()`: الوقت الحالي ناقص
    /// يوم كما الأصل.
    pub fn get_reference_time(&self, now: Time) -> Time {
        self.get_current_time_now(now) - TimeDelta::days(1)
    }

    /// يقابل `GetCurrentTimeNow()`: تجاوز الاختبار إن
    /// ضُبط وإلا الوقت الحالي الممرَّر (انظر رأس الملف).
    fn get_current_time_now(&self, now: Time) -> Time {
        self.current_time_override.unwrap_or(now)
    }

    /// يقابل `GetUpdateURL(base_update_url, platform_id,
    /// channel_name, full_brave_version,
    /// serp_metrics_aggregator)` بترتيب المعاملات
    /// وفروعها كما الأصل؛ حدود GURL والتجميع والوقت
    /// وheadless في رأس الملف.
    #[allow(clippy::too_many_arguments)]
    pub fn get_update_url(
        &self,
        base_update_url: &str,
        platform_id: &str,
        channel_name: &str,
        full_brave_version: &str,
        serp_metrics_aggregator: Option<&dyn SerpMetricsAllProfilesAggregator>,
        now: Time,
        headless_or_automation_mode: bool,
        feature_list: &dyn FeatureList,
    ) -> String {
        let mut update_url = base_update_url.to_string();
        update_url = append_query_parameter(&update_url, "platform", platform_id);
        update_url = append_query_parameter(&update_url, "channel", channel_name);
        update_url = append_query_parameter(&update_url, "version", full_brave_version);
        update_url = append_query_parameter(&update_url, "daily", &self.get_daily_param());
        update_url = append_query_parameter(&update_url, "weekly", &self.get_weekly_param());
        update_url = append_query_parameter(&update_url, "monthly", &self.get_monthly_param());
        update_url =
            append_query_parameter(&update_url, "first", &self.get_first_check_made_param());
        update_url =
            append_query_parameter(&update_url, "woi", self.get_week_of_installation_param());
        update_url = append_query_parameter(
            &update_url,
            "dtoi",
            &self.get_date_of_installation_param(now),
        );
        update_url = append_query_parameter(
            &update_url,
            "ref",
            &self.get_referral_code_param(headless_or_automation_mode, feature_list),
        );
        if let Some(serp_metrics_aggregator) = serp_metrics_aggregator {
            if self.ymd != self.last_check_ymd {
                // If `kSerpMetricsFeature` is disabled, `serp_metrics_aggregator` will be
                // null and SERP metrics will not be reported.

                update_url = append_query_parameter(
                    &update_url,
                    "braveSearch",
                    &serp_metrics_aggregator
                        .get_search_count_for_yesterday(SerpMetricType::KBrave, None)
                        .to_string(),
                );

                update_url = append_query_parameter(
                    &update_url,
                    "googleSearch",
                    &serp_metrics_aggregator
                        .get_search_count_for_yesterday(SerpMetricType::KGoogle, None)
                        .to_string(),
                );

                update_url = append_query_parameter(
                    &update_url,
                    "otherSearch",
                    &serp_metrics_aggregator
                        .get_search_count_for_yesterday(SerpMetricType::KOther, None)
                        .to_string(),
                );

                update_url = append_query_parameter(
                    &update_url,
                    "staleSearch",
                    &serp_metrics_aggregator
                        .get_search_count_for_stale_period(None)
                        .to_string(),
                );
            }
        }

        update_url
    }

    /// يقابل `ShouldForceFirstRun()`.
    fn should_force_first_run(&self) -> bool {
        self.force_first_run
    }

    /// يقابل `SetCurrentTimeForTest(current_time)` على
    /// النسخة بدل العالمية (انظر رأس الملف).
    pub fn set_current_time_for_test(&mut self, current_time: Time) {
        self.current_time_override = Some(current_time);
    }

    /// يقابل `SetFirstRunForTest(first_run)` على النسخة
    /// بدل العالمية؛ ملاحظة أن الأصل يقرأ العلم في
    /// `LoadPrefs` عند البناء، فأثره هنا عند إعادة
    /// البناء بقيمته المضبوطة قبلها عند حد الربط.
    pub fn set_first_run_for_test(&mut self, first_run: bool) {
        self.force_first_run = first_run;
    }
}

fn boolean_to_string(bool_value: bool) -> String {
    if bool_value {
        "true".to_string()
    } else {
        "false".to_string()
    }
}

fn get_current_date_as_ymd(now: Time) -> String {
    get_date_as_ymd(now, false)
}

fn get_last_monday_as_ymd(now: Time) -> String {
    let last_monday = get_last_monday_time(now);

    get_date_as_ymd(last_monday, false)
}

fn get_current_month(now: Time) -> i32 {
    now.local_explode().month
}

fn get_current_iso_week_number(now: Time) -> i32 {
    get_iso_week_number(now)
}

/// يقابل `base::CompareCaseInsensitiveASCII(a, b)`.
fn compare_case_insensitive_ascii(a: &str, b: &str) -> std::cmp::Ordering {
    a.bytes()
        .map(|byte| byte.to_ascii_lowercase())
        .cmp(b.bytes().map(|byte| byte.to_ascii_lowercase()))
}

/// يقابل `net::AppendQueryParameter(url, name, value)`
/// عند الحد (انظر رأس الملف).
fn append_query_parameter(url: &str, name: &str, value: &str) -> String {
    // net::AppendQueryParameter يلحق قبل جزء fragment
    // إن وجد، لا بعده.
    let (base, fragment) = match url.split_once('#') {
        Some((base, fragment)) => (base, Some(fragment)),
        None => (url, None),
    };
    let separator = if base.contains('?') {
        if base.ends_with('?') || base.ends_with('&') {
            ""
        } else {
            "&"
        }
    } else {
        "?"
    };
    let mut result = format!(
        "{base}{separator}{}={}",
        escape_query_component(name),
        escape_query_component(value)
    );
    if let Some(fragment) = fragment {
        result.push('#');
        result.push_str(fragment);
    }
    result
}

fn escape_query_component(component: &str) -> String {
    let mut escaped = String::new();
    for byte in component.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                escaped.push(byte as char)
            }
            _ => escaped.push_str(&format!("%{byte:02X}")),
        }
    }
    escaped
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bounds::{BaseFeature, Exploded, PrefRegistrySimple, TestingPrefServiceSimple};

    struct FakeFeatureList(bool);

    impl FeatureList for FakeFeatureList {
        fn is_enabled(&self, _feature: &BaseFeature) -> bool {
            self.0
        }
    }

    struct FakeAggregator;

    impl SerpMetricsAllProfilesAggregator for FakeAggregator {
        fn get_search_count_for_yesterday(
            &self,
            metric_type: SerpMetricType,
            last_reported_at: Option<Time>,
        ) -> usize {
            assert_eq!(last_reported_at, None);
            match metric_type {
                SerpMetricType::KBrave => 3,
                SerpMetricType::KGoogle => 5,
                SerpMetricType::KOther => 7,
                SerpMetricType::KUndefined => 0,
            }
        }

        fn get_search_count_for_stale_period(&self, last_reported_at: Option<Time>) -> usize {
            assert_eq!(last_reported_at, None);
            11
        }
    }

    fn time_from_local(year: i32, month: i32, day: i32) -> Time {
        Time::from_local_exploded(&Exploded {
            year,
            month,
            day_of_month: day,
            ..Exploded::default()
        })
        .unwrap()
    }

    fn registered_prefs() -> TestingPrefServiceSimple {
        let mut prefs = TestingPrefServiceSimple::new();
        prefs.registry().register_string_pref(K_LAST_CHECK_YMD, "");
        prefs.registry().register_integer_pref(K_LAST_CHECK_WOY, 0);
        prefs
            .registry()
            .register_integer_pref(K_LAST_CHECK_MONTH, 0);
        prefs
            .registry()
            .register_boolean_pref(K_FIRST_CHECK_MADE, false);
        prefs
            .registry()
            .register_string_pref(K_WEEK_OF_INSTALLATION, "");
        prefs
            .registry()
            .register_string_pref(K_REFERRAL_PROMO_CODE, "");
        prefs
            .registry()
            .register_time_pref(K_LAST_REPORTED_AT, Time::NULL);
        prefs
    }

    #[test]
    fn first_run_params_and_save_prefs() {
        let mut prefs = registered_prefs();
        let now = time_from_local(2020, 3, 31);
        let params =
            BraveStatsUpdaterParams::new(&prefs, "2020-03-31".to_string(), 14, 3, now, now);
        // لا فحص سابق: اليومي والأسبوعي والشهري والأول
        // كلها true كما فروع الأصل.
        assert_eq!(params.get_daily_param(), "true");
        assert_eq!(params.get_weekly_param(), "true");
        assert_eq!(params.get_monthly_param(), "true");
        assert_eq!(params.get_first_check_made_param(), "true");
        // أسبوع التثبيت فارغ فيُحسب اثنين 2020-03-30.
        assert_eq!(params.get_week_of_installation_param(), "2020-03-30");
        assert_eq!(params.get_date_of_installation_param(now), "2020-03-31");
        assert_eq!(
            params.get_referral_code_param(false, &FakeFeatureList(true)),
            "none"
        );

        params.save_prefs(&mut prefs, now);
        assert_eq!(prefs.get_string(K_LAST_CHECK_YMD), "2020-03-31");
        assert_eq!(prefs.get_integer(K_LAST_CHECK_WOY), 14);
        assert_eq!(prefs.get_integer(K_LAST_CHECK_MONTH), 3);
        assert!(prefs.get_boolean(K_FIRST_CHECK_MADE));
        assert_eq!(prefs.get_string(K_WEEK_OF_INSTALLATION), "2020-03-30");
        assert_eq!(prefs.get_time(K_LAST_REPORTED_AT), now);
    }

    #[test]
    fn same_day_params_and_dtoi_deletion() {
        let mut prefs = registered_prefs();
        prefs.set_string(K_LAST_CHECK_YMD, "2020-03-31");
        prefs.set_integer(K_LAST_CHECK_WOY, 14);
        prefs.set_integer(K_LAST_CHECK_MONTH, 3);
        prefs.set_boolean(K_FIRST_CHECK_MADE, true);
        prefs.set_string(K_WEEK_OF_INSTALLATION, "2020-03-30");
        prefs.set_string(K_REFERRAL_PROMO_CODE, "BRV123");
        let install = time_from_local(2020, 3, 1);
        let now = time_from_local(2020, 3, 31);
        let params =
            BraveStatsUpdaterParams::new(&prefs, "2020-03-31".to_string(), 14, 3, install, now);
        assert_eq!(params.get_daily_param(), "false");
        assert_eq!(params.get_weekly_param(), "false");
        assert_eq!(params.get_monthly_param(), "false");
        assert_eq!(params.get_first_check_made_param(), "false");
        // 30 يومًا بالضبط: dtoi يصبح null كما فرع >=.
        assert_eq!(params.get_date_of_installation_param(now), "null");
        assert_eq!(
            params.get_referral_code_param(false, &FakeFeatureList(true)),
            "BRV123"
        );
        // headless مع feature مفعلة يعيد HED001، ومعطلة
        // يعيد كود الإحالة.
        assert_eq!(
            params.get_referral_code_param(true, &FakeFeatureList(true)),
            "HED001"
        );
        assert_eq!(
            params.get_referral_code_param(true, &FakeFeatureList(false)),
            "BRV123"
        );
    }

    #[test]
    fn update_url_parameter_order_and_serp() {
        let prefs = registered_prefs();
        let now = time_from_local(2020, 3, 31);
        let params =
            BraveStatsUpdaterParams::new(&prefs, "2020-03-31".to_string(), 14, 3, now, now);
        let url = params.get_update_url(
            "https://example.invalid/ping",
            "linux-bc",
            "release",
            "1.104.1",
            Some(&FakeAggregator),
            now,
            false,
            &FakeFeatureList(true),
        );
        assert_eq!(
            url,
            "https://example.invalid/ping?platform=linux-bc&channel=release\
             &version=1.104.1&daily=true&weekly=true&monthly=true&first=true\
             &woi=2020-03-30&dtoi=2020-03-31&ref=none&braveSearch=3\
             &googleSearch=5&otherSearch=7&staleSearch=11"
        );

        // بلا مجمّع لا معاملات SERP.
        let url = params.get_update_url(
            "https://example.invalid/ping",
            "linux-bc",
            "release",
            "1.104.1",
            None,
            now,
            false,
            &FakeFeatureList(true),
        );
        assert!(!url.contains("braveSearch"));
    }
    #[test]
    fn append_query_parameter_before_fragment() {
        // مراجعة 6: المعامل قبل fragment كما net في
        // الأصل، لا بعده.
        assert_eq!(
            append_query_parameter("https://example.invalid/ping#frag", "daily", "true"),
            "https://example.invalid/ping?daily=true#frag"
        );
        assert_eq!(
            append_query_parameter("https://example.invalid/ping?x=1#frag", "daily", "true"),
            "https://example.invalid/ping?x=1&daily=true#frag"
        );
    }
}
