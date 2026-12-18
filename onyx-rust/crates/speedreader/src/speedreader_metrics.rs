/* Copyright (c) 2025 The Brave Authors. All rights reserved.
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! مقاييس Speedreader (P3A) — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفات:
//! - `components/speedreader/speedreader_metrics.h`
//! - `components/speedreader/speedreader_metrics.cc`
//! - منطق الـbucket من تبعية `components/p3a_utils/bucket.h`
//!   (`BucketIndex` و`RecordToHistogramBucket` فقط، بقدر ما
//!   يستدعيه هذا الملف)
//!
//! اختبارات أسفل الملف تعكس `speedreader_metrics_unittest.cc`
//! بحالتيه (`RecordPageViews` و`EnabledSitesMetric`) بنفس
//! الأعداد والتوقعات، عدا مقطع تقدير الزمن 45 يومًا في
//! الحالة الأولى (انظر حد الربط). مضافًا إليها حالات فروع من
//! عندنا موسومة بذلك.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `MonthlyStorage` (`components/time_period_storage/`،
//!   وحدة أخرى لم تُترجم بعد) و`PrefService` الذي يُبنى به
//!   مع `kSpeedreaderPageViewsStoragePref`: حد
//!   [`MonthlyStorage`] بالعمليتين المستدعاتين فقط
//!   (`AddDelta` و`GetMonthlySum`)، والبناء عند حد الربط.
//!   لذلك مقطع `FastForwardBy(base::Days(45))` في اختبار
//!   الأصل (توقعات 34/39) لا يُعكس هنا: يعتمد على انقضاء
//!   نافذة الشهر في `MonthlyStorage` وعلى زمن وهمي، وكلاهما
//!   خلف الحد.
//! - `HostContentSettingsMap` و`ContentSettingsType::
//!   BRAVE_SPEEDREADER` و`CONTENT_SETTING_ALLOW` (Chromium
//!   `components/content_settings/`، ليست في اللقطة): حد
//!   [`HostContentSettingsMap`] يرجع إعدادات النوع نفسه،
//!   و[`ContentSetting`] يميز `ALLOW` عن غيره فقط لأن هذا
//!   كل ما يقرأه الأصل (مقارنة مساواة واحدة)؛ بقية قيم
//!   التعداد الأصلي غير ممثلة.
//! - `UMA_HISTOGRAM_ENUMERATION` و`base::
//!   UmaHistogramExactLinear` (Chromium): حد
//!   [`UmaHistogramBoundary`] بالاسم والعينة والحد كما
//!   يمررها الأصل؛ التسجيل الفعلي وإرسال P3A خلف الحد.
//! - `base::WallClockTimer` و`base::Time::Now() +
//!   kUpdateInterval`: حد [`WallClockTimer`] يأخذ الفاصل
//!   (`base::Days(1)`) عند كل `ReportPageViews` كما في
//!   الأصل؛ ربط رد النداء `&SpeedreaderMetrics::
//!   ReportPageViews` وإطلاقه بعد يوم خلف الحد (يحتاج مرجعًا
//!   ذاتيًا عند الربط الفعلي بـChromium).
//! - `PrefRegistrySimple::RegisterListPref`: حد
//!   [`PrefRegistrySimple`] بعملية التسجيل المستدعاة فقط.
//! - `int page_views = GetMonthlySum()` في الأصل يحوّل
//!   `uint64_t` إلى `int` بقطع؛ هنا `as i32` بالقطع نفسه.

use std::time::Duration;

use crate::pref_names::K_SPEEDREADER_PAGE_VIEWS_STORAGE_PREF;

/// يقابل `kSpeedreaderPageViewsHistogramName`.
pub const K_SPEEDREADER_PAGE_VIEWS_HISTOGRAM_NAME: &str = "Brave.Speedreader.PageViews";
/// يقابل `kSpeedreaderEnabledSitesHistogramName`.
pub const K_SPEEDREADER_ENABLED_SITES_HISTOGRAM_NAME: &str = "Brave.Speedreader.EnabledSites";

/// يقابل `kPageViewsBuckets` في النطاق المجهول.
const K_PAGE_VIEWS_BUCKETS: [i32; 4] = [5, 10, 20, 30];

/// يقابل `kUpdateInterval = base::Days(1)`.
const K_UPDATE_INTERVAL: Duration = Duration::from_secs(24 * 60 * 60);

/// يقابل `enum class EnabledSitesMetricValue` في النطاق
/// المجهول بقيمه وتعليقاته؛ `kMaxValue = kAll`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(i32)]
enum EnabledSitesMetricValue {
    /// `kNone` — No sites enabled
    None = 0,
    /// `kOne` — 1 site enabled
    One = 1,
    /// `kMultiple` — 2+ sites enabled
    Multiple = 2,
    /// `kAll` — All sites enabled
    All = 3,
}

impl EnabledSitesMetricValue {
    /// يقابل `kMaxValue = kAll`؛ يمر إلى حد UMA مع كل عينة
    /// (SR-R3-06).
    const MAX_VALUE: Self = EnabledSitesMetricValue::All;
}

/// حد `MonthlyStorage` بقدر ما يستدعيه هذا الملف.
pub trait MonthlyStorage {
    /// يقابل `AddDelta(uint64_t delta)`.
    fn add_delta(&mut self, delta: u64);
    /// يقابل `GetMonthlySum() const` الراجع `uint64_t`.
    fn get_monthly_sum(&self) -> u64;
}

/// قيمة إعداد محتوى بقدر ما يقرأها هذا الملف: مساواتها
/// لـ`CONTENT_SETTING_ALLOW` فقط (انظر حد الربط أعلى الملف).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ContentSetting {
    /// `CONTENT_SETTING_ALLOW`
    Allow,
    /// أي قيمة أخرى في تعداد Chromium الأصلي.
    Other,
}

/// حد `HostContentSettingsMap` بقدر ما يستدعيه هذا الملف.
pub trait HostContentSettingsMap {
    /// يقابل `GetSettingsForOneType(ContentSettingsType::
    /// BRAVE_SPEEDREADER)` ثم `GetContentSetting()` على كل
    /// إعداد؛ ترتيب الإعدادات كما يرجعها الأصل (العدّ فقط
    /// هو المستعمل).
    fn get_settings_for_one_type_brave_speedreader(&self) -> Vec<ContentSetting>;
}

/// حد تسجيل UMA بقدر ما يستدعيه هذا الملف وتبعية bucket.
pub trait UmaHistogramBoundary {
    /// يقابل `UMA_HISTOGRAM_ENUMERATION(name, value)`؛
    /// `max_value` هو `kMaxValue` في تعداد الأصل، يمر عبر
    /// الحد حتى لا يضيع حد الـhistogram (مراجعة 3،
    /// SR-R3-06) وصيغة الماكرو نفسها خلف الحد.
    fn uma_histogram_enumeration(&mut self, name: &str, value: i32, max_value: i32);
    /// يقابل `base::UmaHistogramExactLinear(name, sample,
    /// max)`.
    fn uma_histogram_exact_linear(&mut self, name: &str, sample: i32, max: i32);
}

/// حد `base::WallClockTimer` بقدر ما يستدعيه هذا الملف.
pub trait WallClockTimer {
    /// يقابل `update_timer_.Start(FROM_HERE, base::Time::Now()
    /// + interval, this, &SpeedreaderMetrics::ReportPageViews)`.
    fn start(&mut self, interval: Duration);
}

/// حد `PrefRegistrySimple` بقدر ما يستدعيه هذا الملف.
pub trait PrefRegistrySimple {
    /// يقابل `registry->RegisterListPref(name)`.
    fn register_list_pref(&mut self, name: &str);
}

/// يقابل `p3a_utils::BucketIndex` من
/// `components/p3a_utils/bucket.h`: `std::lower_bound` على
/// الـbuckets؛ `DCHECK_GE(value, 0)` يقابله `debug_assert!`.
fn bucket_index(buckets: &[i32], value: i32) -> i32 {
    debug_assert!(value >= 0);
    buckets
        .iter()
        .position(|&bucket| bucket >= value)
        .unwrap_or(buckets.len()) as i32
}

/// يقابل `p3a_utils::RecordToHistogramBucket`:
/// `UmaHistogramExactLinear(name, BucketIndex(buckets, value),
/// size(buckets) + 1)`. (`DCHECK(histogram_name)` لا مقابل
/// له؛ الاسم هنا `&str` غير فارغ النوع.)
fn record_to_histogram_bucket(
    uma: &mut dyn UmaHistogramBoundary,
    histogram_name: &str,
    buckets: &[i32],
    value: i32,
) {
    uma.uma_histogram_exact_linear(
        histogram_name,
        bucket_index(buckets, value),
        buckets.len() as i32 + 1,
    );
}

/// يقابل `class SpeedreaderMetrics`؛ الحقول الحدودية تقابل
/// `page_views_storage_` و`host_content_settings_map_` (قد
/// يكون فارغًا في الأصل فهو `Option`) و`update_timer_`.
/// `local_state_` في الأصل لا يُقرأ إلا لبناء التخزين،
/// فبناؤه عند حد الربط (انظر أعلى الملف).
pub struct SpeedreaderMetrics<S, H, U, T>
where
    S: MonthlyStorage,
    H: HostContentSettingsMap,
    U: UmaHistogramBoundary,
    T: WallClockTimer,
{
    page_views_storage: S,
    host_content_settings_map: Option<H>,
    uma: U,
    update_timer: T,
}

impl<S, H, U, T> SpeedreaderMetrics<S, H, U, T>
where
    S: MonthlyStorage,
    H: HostContentSettingsMap,
    U: UmaHistogramBoundary,
    T: WallClockTimer,
{
    /// يقابل المنشئ: `ReportPageViews()` ثم
    /// `UpdateEnabledSitesMetric(is_allowed_for_all_readable_sites)`
    /// بهذا الترتيب. التخزين يصل مبنيًا بـ`local_state` و
    /// `kSpeedreaderPageViewsStoragePref` عند حد الربط.
    pub fn new(
        page_views_storage: S,
        host_content_settings_map: Option<H>,
        uma: U,
        update_timer: T,
        is_allowed_for_all_readable_sites: bool,
    ) -> Self {
        let mut metrics = SpeedreaderMetrics {
            page_views_storage,
            host_content_settings_map,
            uma,
            update_timer,
        };
        metrics.report_page_views();
        metrics.update_enabled_sites_metric(is_allowed_for_all_readable_sites);
        metrics
    }

    /// يقابل `static RegisterPrefs`.
    pub fn register_prefs(registry: &mut dyn PrefRegistrySimple) {
        registry.register_list_pref(K_SPEEDREADER_PAGE_VIEWS_STORAGE_PREF);
    }

    /// يقابل `RecordPageView`.
    pub fn record_page_view(&mut self) {
        self.page_views_storage.add_delta(1);
        self.report_page_views();
    }

    /// يقابل `UpdateEnabledSitesMetric` بفروعه وترتيبه حرفيًا.
    pub fn update_enabled_sites_metric(&mut self, is_allowed_for_all_readable_sites: bool) {
        let mut value = EnabledSitesMetricValue::None;

        if is_allowed_for_all_readable_sites {
            value = EnabledSitesMetricValue::All;
        } else if let Some(host_content_settings_map) = &self.host_content_settings_map {
            let settings = host_content_settings_map.get_settings_for_one_type_brave_speedreader();
            let enabled_sites_count = settings
                .iter()
                .filter(|setting| **setting == ContentSetting::Allow)
                .count();
            if enabled_sites_count == 1 {
                value = EnabledSitesMetricValue::One;
            } else if enabled_sites_count > 1 {
                value = EnabledSitesMetricValue::Multiple;
            }
        }

        self.uma.uma_histogram_enumeration(
            K_SPEEDREADER_ENABLED_SITES_HISTOGRAM_NAME,
            value as i32,
            EnabledSitesMetricValue::MAX_VALUE as i32,
        );
    }

    /// يقابل `ReportPageViews` الخاص؛ رد نداء المؤقت في
    /// الأصل، وربطه خلف حد [`WallClockTimer`].
    fn report_page_views(&mut self) {
        let page_views = self.page_views_storage.get_monthly_sum() as i32;
        if page_views > 0 {
            record_to_histogram_bucket(
                &mut self.uma,
                K_SPEEDREADER_PAGE_VIEWS_HISTOGRAM_NAME,
                &K_PAGE_VIEWS_BUCKETS,
                page_views,
            );
        }

        self.update_timer.start(K_UPDATE_INTERVAL);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;

    #[derive(Default)]
    struct FakeStorage {
        sum: u64,
    }

    impl MonthlyStorage for FakeStorage {
        fn add_delta(&mut self, delta: u64) {
            self.sum += delta;
        }
        fn get_monthly_sum(&self) -> u64 {
            self.sum
        }
    }

    #[derive(Default)]
    struct FakeHostMap {
        settings: Rc<RefCell<Vec<ContentSetting>>>,
    }

    impl HostContentSettingsMap for FakeHostMap {
        fn get_settings_for_one_type_brave_speedreader(&self) -> Vec<ContentSetting> {
            self.settings.borrow().clone()
        }
    }

    type UmaSamples = Rc<RefCell<Vec<(String, i32, Option<i32>)>>>;

    #[derive(Default, Clone)]
    struct FakeUma {
        samples: UmaSamples,
    }

    impl UmaHistogramBoundary for FakeUma {
        fn uma_histogram_enumeration(&mut self, name: &str, value: i32, max_value: i32) {
            self.samples
                .borrow_mut()
                .push((name.to_string(), value, Some(max_value)));
        }
        fn uma_histogram_exact_linear(&mut self, name: &str, sample: i32, max: i32) {
            self.samples
                .borrow_mut()
                .push((name.to_string(), sample, Some(max)));
        }
    }

    impl FakeUma {
        fn bucket_count(&self, name: &str, bucket: i32) -> usize {
            self.samples
                .borrow()
                .iter()
                .filter(|(n, v, _)| n == name && *v == bucket)
                .count()
        }
        fn total_count(&self, name: &str) -> usize {
            self.samples
                .borrow()
                .iter()
                .filter(|(n, _, _)| n == name)
                .count()
        }
    }

    #[derive(Default)]
    struct FakeTimer {
        starts: Rc<RefCell<Vec<Duration>>>,
    }

    impl WallClockTimer for FakeTimer {
        fn start(&mut self, interval: Duration) {
            self.starts.borrow_mut().push(interval);
        }
    }

    #[derive(Default)]
    struct FakeRegistry {
        list_prefs: Vec<String>,
    }

    impl PrefRegistrySimple for FakeRegistry {
        fn register_list_pref(&mut self, name: &str) {
            self.list_prefs.push(name.to_string());
        }
    }

    type TestMetrics = SpeedreaderMetrics<FakeStorage, FakeHostMap, FakeUma, FakeTimer>;

    fn make_metrics(
        settings: Rc<RefCell<Vec<ContentSetting>>>,
        uma: FakeUma,
        timer_starts: Rc<RefCell<Vec<Duration>>>,
    ) -> TestMetrics {
        SpeedreaderMetrics::new(
            FakeStorage::default(),
            Some(FakeHostMap { settings }),
            uma,
            FakeTimer {
                starts: timer_starts,
            },
            false,
        )
    }

    /// انعكاس `TEST_F(SpeedreaderMetricsTest, RecordPageViews)`
    /// عدا مقطع `FastForwardBy(base::Days(45))` (حد الربط
    /// أعلى الملف).
    #[test]
    fn record_page_views() {
        let uma = FakeUma::default();
        let timer_starts = Rc::new(RefCell::new(Vec::new()));
        let mut metrics = make_metrics(
            Rc::new(RefCell::new(Vec::new())),
            uma.clone(),
            timer_starts.clone(),
        );

        for _ in 0..5 {
            metrics.record_page_view();
        }

        // ExpectUniqueSample(kSpeedreaderPageViewsHistogramName, 0, 5)
        assert_eq!(
            uma.bucket_count(K_SPEEDREADER_PAGE_VIEWS_HISTOGRAM_NAME, 0),
            5
        );
        assert_eq!(uma.total_count(K_SPEEDREADER_PAGE_VIEWS_HISTOGRAM_NAME), 5);

        for _ in 0..5 {
            metrics.record_page_view();
        }

        // ExpectBucketCount(..., 1, 5); ExpectTotalCount(..., 10)
        assert_eq!(
            uma.bucket_count(K_SPEEDREADER_PAGE_VIEWS_HISTOGRAM_NAME, 1),
            5
        );
        assert_eq!(uma.total_count(K_SPEEDREADER_PAGE_VIEWS_HISTOGRAM_NAME), 10);

        // المؤقت يُعاد ضبطه عند كل ReportPageViews: المنشئ + 10.
        assert_eq!(timer_starts.borrow().len(), 11);
        assert!(timer_starts
            .borrow()
            .iter()
            .all(|d| *d == Duration::from_secs(24 * 60 * 60)));
    }

    /// انعكاس `TEST_F(SpeedreaderMetricsTest,
    /// EnabledSitesMetric)` بنفس الترتيب.
    #[test]
    fn enabled_sites_metric() {
        let settings = Rc::new(RefCell::new(Vec::new()));
        let uma = FakeUma::default();
        let mut metrics = make_metrics(
            settings.clone(),
            uma.clone(),
            Rc::new(RefCell::new(Vec::new())),
        );

        // ExpectUniqueSample(kSpeedreaderEnabledSitesHistogramName, 0, 1)
        assert_eq!(
            uma.bucket_count(K_SPEEDREADER_ENABLED_SITES_HISTOGRAM_NAME, 0),
            1
        );
        assert_eq!(
            uma.total_count(K_SPEEDREADER_ENABLED_SITES_HISTOGRAM_NAME),
            1
        );

        // *://example.com/* بـCONTENT_SETTING_ALLOW
        settings.borrow_mut().push(ContentSetting::Allow);
        metrics.update_enabled_sites_metric(false);
        assert_eq!(
            uma.bucket_count(K_SPEEDREADER_ENABLED_SITES_HISTOGRAM_NAME, 1),
            1
        );

        // *://brave.com/* بـCONTENT_SETTING_ALLOW أيضًا
        settings.borrow_mut().push(ContentSetting::Allow);
        metrics.update_enabled_sites_metric(false);
        assert_eq!(
            uma.bucket_count(K_SPEEDREADER_ENABLED_SITES_HISTOGRAM_NAME, 2),
            1
        );

        metrics.update_enabled_sites_metric(true);
        assert_eq!(
            uma.bucket_count(K_SPEEDREADER_ENABLED_SITES_HISTOGRAM_NAME, 3),
            1
        );

        // كل عينة تعداد تحمل kMaxValue=3 عبر الحد (SR-R3-06).
        assert!(uma
            .samples
            .borrow()
            .iter()
            .filter(|(n, _, _)| n == K_SPEEDREADER_ENABLED_SITES_HISTOGRAM_NAME)
            .all(|(_, _, max)| *max == Some(3)));
    }

    /// حالات فروع من عندنا: تسجيل الـpref، غياب الخريطة،
    /// إعدادات غير ALLOW، وحدود الـbuckets.
    #[test]
    fn register_prefs_and_branch_cases() {
        let mut registry = FakeRegistry::default();
        TestMetrics::register_prefs(&mut registry);
        assert_eq!(registry.list_prefs, vec!["brave.speedreader.page_views"]);

        // خريطة غائبة وبلا سماح للكل: kNone؛ ومع السماح: kAll.
        let uma = FakeUma::default();
        let mut metrics: SpeedreaderMetrics<FakeStorage, FakeHostMap, FakeUma, FakeTimer> =
            SpeedreaderMetrics::new(
                FakeStorage::default(),
                None,
                uma.clone(),
                FakeTimer::default(),
                false,
            );
        assert_eq!(
            uma.bucket_count(K_SPEEDREADER_ENABLED_SITES_HISTOGRAM_NAME, 0),
            1
        );
        metrics.update_enabled_sites_metric(true);
        assert_eq!(
            uma.bucket_count(K_SPEEDREADER_ENABLED_SITES_HISTOGRAM_NAME, 3),
            1
        );

        // إعدادات غير ALLOW لا تُعدّ.
        let settings = Rc::new(RefCell::new(vec![
            ContentSetting::Other,
            ContentSetting::Other,
        ]));
        let uma = FakeUma::default();
        let metrics = make_metrics(settings, uma.clone(), Rc::new(RefCell::new(Vec::new())));
        drop(metrics);
        // المنشئ وحده سجّل kNone مرة.
        assert_eq!(
            uma.bucket_count(K_SPEEDREADER_ENABLED_SITES_HISTOGRAM_NAME, 0),
            1
        );

        assert_eq!(EnabledSitesMetricValue::MAX_VALUE as i32, 3);
        // حدود lower_bound كما في bucket.h.
        assert_eq!(bucket_index(&K_PAGE_VIEWS_BUCKETS, 0), 0);
        assert_eq!(bucket_index(&K_PAGE_VIEWS_BUCKETS, 5), 0);
        assert_eq!(bucket_index(&K_PAGE_VIEWS_BUCKETS, 6), 1);
        assert_eq!(bucket_index(&K_PAGE_VIEWS_BUCKETS, 10), 1);
        assert_eq!(bucket_index(&K_PAGE_VIEWS_BUCKETS, 20), 2);
        assert_eq!(bucket_index(&K_PAGE_VIEWS_BUCKETS, 30), 3);
        assert_eq!(bucket_index(&K_PAGE_VIEWS_BUCKETS, 31), 4);
    }

    /// من عندنا: مجموع شهري صفر لا يسجّل عينة مشاهدات لكن
    /// المؤقت يبدأ (فرع `page_views > 0` في الأصل).
    #[test]
    fn zero_page_views_records_nothing_but_starts_timer() {
        let uma = FakeUma::default();
        let timer_starts = Rc::new(RefCell::new(Vec::new()));
        let _metrics = make_metrics(
            Rc::new(RefCell::new(Vec::new())),
            uma.clone(),
            timer_starts.clone(),
        );
        assert_eq!(uma.total_count(K_SPEEDREADER_PAGE_VIEWS_HISTOGRAM_NAME), 0);
        assert_eq!(timer_starts.borrow().len(), 1);
    }
}
