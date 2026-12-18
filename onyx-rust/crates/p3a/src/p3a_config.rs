/* Copyright (c) 2022 The Brave Authors. All rights reserved.
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this file,
 * You can obtain one at https://mozilla.org/MPL/2.0/. */

//! إعداد P3A — ترجمة حرفية إلى Rust من brave-core
//! (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفان بترتيب الأصل وقيمهما وفروعهما حرفيًا:
//! - `components/p3a/p3a_config.h`
//! - `components/p3a/p3a_config.cc`
//!
//! لا اختبار أصلي مباشر لهذه الوحدة في اللقطة؛ اختبارات
//! أسفل الملف من عندنا على الافتراضيات وفروع التجاوز
//! وفرع `CHECK`.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `brave_domains::GetServicesDomain(prefix)`
//!   (`components/brave_domains/service_domains.{h,cc}`،
//!   مكوّن آخر لم يُترجم بعد): حد [`ServicesDomain`]
//!   بالعملية المستدعاة فقط؛ بادئتا المضيفين
//!   (`collector.bsg` و`star-randsrv.bsg`) وتركيب
//!   `https://` حرفيان هنا، ونطاق الخدمات الفعلي
//!   (prod/staging/dev وتجاوزات سطر الأوامر) عند حد
//!   الربط. خدمة الإرسال نفسها تحتاج مقابلًا عندنا
//!   (عيب صريح في وثيقة الموجة)؛ الثوابت باقية حرفيًا
//!   ولا تُخترع وجهة ولا يُنسخ نطاق Brave صامتًا في
//!   التنفيذ.
//! - `base::CommandLine::ForCurrentProcess()` حد
//!   [`crate::bounds::CommandLine`] يمرَّر صراحة.
//! - `GURL` و`url::kHttpsScheme` و
//!   `url::kStandardSchemeSeparator` (Chromium `url/`،
//!   ليست في اللقطة): الثابتان حرفيان (`https` و`://`)،
//!   وفحص صلاحية الرابط في `CheckURL` حد مبسط
//!   (مخطط http/https ومضيف غير فارغ)؛ تحليل GURL
//!   الكامل عند حد الربط.
//! - `base::StringToInt64` و`base::StringToUint`
//!   (Chromium، ليستا في اللقطة): تحليل صارم بلا مسافات
//!   ولا بقايا كما `str::parse`؛ قطع قيمة epoch الوهمية
//!   إلى `uint8_t` كما تحويل C++ في الأصل محفوظ.
//! - `base::flat_map` خريطة مرتبة؛ هنا `BTreeMap` بنفس
//!   الترتيب المرئي، ومنه أن قراءة
//!   `json_rotation_intervals[log_type]` في الأصل تُدخل
//!   افتراضيًا صفريًا عند الغياب.
//! - `VLOG(2)` في آخر `LoadFromCommandLine` تسجيل
//!   تشخيصي لا مقابل له هنا.
//!
//! ## بند 19 — `CHECK` في `CheckURL`
//! تحت `OFFICIAL_BUILD` فقط يفحص الأصل
//! `CHECK(url.is_valid() && url.SchemeIsHTTPOrHTTPS())`
//! على مضيف العشوائية الافتراضي المبني من نطاق
//! الخدمات، ففشله يعني كسر ثابت بناء لا خطأ تشغيل
//! عاديًا. محفوظ إيقافًا فوريًا `panic!` عند تمرير
//! `official_build` صادقة، باختبار `should_panic`
//! أسفل الملف، ولا يمتد لأي خطأ عادي: تجاوزات سطر
//! الأوامر غير الصالحة تعود للافتراضي كما الأصل.

use std::collections::BTreeMap;

use crate::bounds::{CommandLine, TimeDelta};
use crate::metric_log_type::{MetricLogType, K_ALL_METRIC_LOG_TYPES};
use crate::switches::{
    K_P3A_CONSTELLATION_UPLOAD_HOST, K_P3A_DISABLE_STAR_ATTESTATION,
    K_P3A_DO_NOT_RANDOMIZE_UPLOAD_INTERVAL, K_P3A_EXPRESS_ROTATION_INTERVAL_SECONDS,
    K_P3A_FAKE_EXPRESS_STAR_EPOCH, K_P3A_FAKE_SLOW_STAR_EPOCH, K_P3A_FAKE_TYPICAL_STAR_EPOCH,
    K_P3A_IGNORE_SERVER_ERRORS, K_P3A_SLOW_ROTATION_INTERVAL_SECONDS, K_P3A_STAR_RANDOMNESS_HOST,
    K_P3A_TYPICAL_ROTATION_INTERVAL_SECONDS, K_P3A_UPLOAD_INTERVAL_SECONDS,
};

// Average intervals used while priority metrics are pending.
/// يقابل `kAveragePrepPriorityInterval = base::Seconds(7)`.
pub const K_AVERAGE_PREP_PRIORITY_INTERVAL: TimeDelta = TimeDelta::seconds(7);
/// يقابل `kAverageUploadPriorityInterval = base::Seconds(2)`.
pub const K_AVERAGE_UPLOAD_PRIORITY_INTERVAL: TimeDelta = TimeDelta::seconds(2);

const K_DEFAULT_UPLOAD_INTERVAL_SECONDS: u64 = 60; // 1 minute.
const K_CONSTELLATION_COLLECTOR_HOST_PREFIX: &str = "collector.bsg";
const K_RANDOMNESS_HOST_PREFIX: &str = "star-randsrv.bsg";

/// حد `brave_domains::GetServicesDomain(prefix)` (انظر
/// رأس الملف).
pub trait ServicesDomain {
    /// يقابل `GetServicesDomain(prefix)` بافتراضي
    /// الإنتاج في الأصل.
    fn get_services_domain(&self, prefix: &str) -> String;
}

/// يقابل `struct P3AConfig` بحقوله وترتيبها وافتراضياتها
/// كما في الأصل.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct P3AConfig {
    // The average interval between uploading different values.
    /// يقابل `average_upload_interval`.
    pub average_upload_interval: TimeDelta,
    /// يقابل `randomize_upload_interval = true`.
    pub randomize_upload_interval: bool,
    // Interval between rotations, only used for testing from the command line.
    /// يقابل `json_rotation_intervals`.
    pub json_rotation_intervals: BTreeMap<MetricLogType, TimeDelta>,

    // Fake STAR epoch for testing purposes.
    /// يقابل `fake_star_epochs`.
    pub fake_star_epochs: BTreeMap<MetricLogType, Option<u8>>,

    // Host for uploading P3A metrics encrypted by Constellation/STAR
    /// يقابل `p3a_constellation_upload_host`.
    pub p3a_constellation_upload_host: String,
    // Host for generating randomness points for STAR encryption of measurements
    /// يقابل `star_randomness_host`.
    pub star_randomness_host: String,

    // Disable Nitro Enclave attestation of the randomness server
    /// يقابل `disable_star_attestation = false`.
    pub disable_star_attestation: bool,

    /// يقابل `ignore_server_errors = false`.
    pub ignore_server_errors: bool,
}

fn maybe_override_time_delta_from_command_line(
    cmdline: &dyn CommandLine,
    switch_name: &str,
    default_config_value: TimeDelta,
) -> TimeDelta {
    if cmdline.has_switch(switch_name) {
        let seconds_str = cmdline.get_switch_value_ascii(switch_name);
        if let Ok(seconds) = seconds_str.parse::<i64>() {
            if seconds > 0 {
                return TimeDelta::seconds(seconds);
            }
        }
    }
    default_config_value
}

fn maybe_set_uint8_from_command_line(cmdline: &dyn CommandLine, switch_name: &str) -> Option<u8> {
    if cmdline.has_switch(switch_name) {
        if let Ok(value) = cmdline.get_switch_value_ascii(switch_name).parse::<u32>() {
            // تحويل unsigned إلى uint8_t في الأصل يقطع.
            return Some(value as u8);
        }
    }
    None
}

fn maybe_override_string_from_command_line(
    cmdline: &dyn CommandLine,
    switch_name: &str,
    default_config_value: String,
) -> String {
    if cmdline.has_switch(switch_name) {
        return cmdline.get_switch_value_ascii(switch_name);
    }
    default_config_value
}

fn maybe_override_bool_from_command_line(
    cmdline: &dyn CommandLine,
    switch_name: &str,
    default_config_value: bool,
) -> bool {
    if cmdline.has_switch(switch_name) {
        return true;
    }
    default_config_value
}

/// يقابل `CheckURL(url)` تحت `OFFICIAL_BUILD`؛ انظر
/// بند 19 في رأس الملف وحد GURL المبسط.
fn check_url(url: &str, official_build: bool) {
    if official_build {
        // GURL يطبّع حالة المخطط ويرفض المسافات
        // وأحرف التحكم في الرابط كله.
        let has_whitespace_or_control = url.bytes().any(|byte| byte <= b' ' || byte == 0x7f);
        let valid_http_or_https = !has_whitespace_or_control
            && url.split_once("://").is_some_and(|(scheme, rest)| {
                (scheme.eq_ignore_ascii_case("http") || scheme.eq_ignore_ascii_case("https"))
                    && !rest.is_empty()
                    && !rest.starts_with('/')
                    && !rest.starts_with('?')
                    && !rest.starts_with('#')
            });
        assert!(
            valid_http_or_https,
            "CHECK failed: url.is_valid() && url.SchemeIsHTTPOrHTTPS()"
        );
    }
}

fn get_default_host(services_domain: &dyn ServicesDomain, host_prefix: &str) -> String {
    // base::StrCat({url::kHttpsScheme,
    // url::kStandardSchemeSeparator,
    // brave_domains::GetServicesDomain(host_prefix)})
    format!(
        "https://{}",
        services_domain.get_services_domain(host_prefix)
    )
}

impl P3AConfig {
    /// يقابل `P3AConfig::P3AConfig()` بترتيب تهيئة
    /// الأصل؛ حدا نطاق الخدمات والبناء الرسمي وسيطان
    /// صريحان (انظر رأس الملف).
    pub fn new(services_domain: &dyn ServicesDomain, official_build: bool) -> Self {
        let mut config = P3AConfig {
            average_upload_interval: TimeDelta::seconds(K_DEFAULT_UPLOAD_INTERVAL_SECONDS as i64),
            randomize_upload_interval: true,
            json_rotation_intervals: BTreeMap::new(),
            fake_star_epochs: BTreeMap::new(),
            p3a_constellation_upload_host: get_default_host(
                services_domain,
                K_CONSTELLATION_COLLECTOR_HOST_PREFIX,
            ),
            star_randomness_host: get_default_host(services_domain, K_RANDOMNESS_HOST_PREFIX),
            disable_star_attestation: false,
            ignore_server_errors: false,
        };
        check_url(&config.star_randomness_host.clone(), official_build);
        for log_type in K_ALL_METRIC_LOG_TYPES {
            config.fake_star_epochs.insert(log_type, None);
        }
        config
    }

    /// يقابل `P3AConfig::LoadFromCommandLine()` بترتيب
    /// تجاوزات الأصل؛ حدا سطر الأوامر ونطاق الخدمات
    /// والبناء الرسمي وسائط صريحة (انظر رأس الملف).
    pub fn load_from_command_line(
        cmdline: &dyn CommandLine,
        services_domain: &dyn ServicesDomain,
        official_build: bool,
    ) -> Self {
        let mut config = P3AConfig::new(services_domain, official_build);

        config.average_upload_interval = maybe_override_time_delta_from_command_line(
            cmdline,
            K_P3A_UPLOAD_INTERVAL_SECONDS,
            config.average_upload_interval,
        );

        config.randomize_upload_interval =
            !cmdline.has_switch(K_P3A_DO_NOT_RANDOMIZE_UPLOAD_INTERVAL);

        // قراءة operator[] في الأصل تُدخل افتراضيًا
        // صفريًا عند الغياب قبل التجاوز.
        for (log_type, switch_name) in [
            (MetricLogType::KSlow, K_P3A_SLOW_ROTATION_INTERVAL_SECONDS),
            (
                MetricLogType::KTypical,
                K_P3A_TYPICAL_ROTATION_INTERVAL_SECONDS,
            ),
            (
                MetricLogType::KExpress,
                K_P3A_EXPRESS_ROTATION_INTERVAL_SECONDS,
            ),
        ] {
            let current = *config
                .json_rotation_intervals
                .entry(log_type)
                .or_insert(TimeDelta::ZERO);
            config.json_rotation_intervals.insert(
                log_type,
                maybe_override_time_delta_from_command_line(cmdline, switch_name, current),
            );
        }

        config.fake_star_epochs.insert(
            MetricLogType::KSlow,
            maybe_set_uint8_from_command_line(cmdline, K_P3A_FAKE_SLOW_STAR_EPOCH),
        );
        config.fake_star_epochs.insert(
            MetricLogType::KTypical,
            maybe_set_uint8_from_command_line(cmdline, K_P3A_FAKE_TYPICAL_STAR_EPOCH),
        );
        config.fake_star_epochs.insert(
            MetricLogType::KExpress,
            maybe_set_uint8_from_command_line(cmdline, K_P3A_FAKE_EXPRESS_STAR_EPOCH),
        );

        config.p3a_constellation_upload_host = maybe_override_string_from_command_line(
            cmdline,
            K_P3A_CONSTELLATION_UPLOAD_HOST,
            std::mem::take(&mut config.p3a_constellation_upload_host),
        );
        config.star_randomness_host = maybe_override_string_from_command_line(
            cmdline,
            K_P3A_STAR_RANDOMNESS_HOST,
            std::mem::take(&mut config.star_randomness_host),
        );

        config.disable_star_attestation = maybe_override_bool_from_command_line(
            cmdline,
            K_P3A_DISABLE_STAR_ATTESTATION,
            config.disable_star_attestation,
        );

        config.ignore_server_errors = maybe_override_bool_from_command_line(
            cmdline,
            K_P3A_IGNORE_SERVER_ERRORS,
            config.ignore_server_errors,
        );

        config
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    struct FakeServicesDomain;

    impl ServicesDomain for FakeServicesDomain {
        fn get_services_domain(&self, prefix: &str) -> String {
            // بديل اختبار لحد نطاق الخدمات؛ النطاق الفعلي
            // عند حد الربط ولا يُدّعى هنا.
            format!("{prefix}.example.invalid")
        }
    }

    #[derive(Default)]
    struct FakeCommandLine {
        switches: BTreeMap<String, String>,
    }

    impl FakeCommandLine {
        fn with(mut self, name: &str, value: &str) -> Self {
            self.switches.insert(name.to_string(), value.to_string());
            self
        }
    }

    impl CommandLine for FakeCommandLine {
        fn has_switch(&self, name: &str) -> bool {
            self.switches.contains_key(name)
        }

        fn get_switch_value_ascii(&self, name: &str) -> String {
            self.switches.get(name).cloned().unwrap_or_default()
        }
    }

    #[test]
    fn defaults() {
        assert_eq!(K_AVERAGE_PREP_PRIORITY_INTERVAL, TimeDelta::seconds(7));
        assert_eq!(K_AVERAGE_UPLOAD_PRIORITY_INTERVAL, TimeDelta::seconds(2));
        let config = P3AConfig::new(&FakeServicesDomain, true);
        assert_eq!(config.average_upload_interval, TimeDelta::seconds(60));
        assert!(config.randomize_upload_interval);
        assert!(config.json_rotation_intervals.is_empty());
        assert_eq!(config.fake_star_epochs.len(), 3);
        assert!(config.fake_star_epochs.values().all(Option::is_none));
        assert_eq!(
            config.p3a_constellation_upload_host,
            "https://collector.bsg.example.invalid"
        );
        assert_eq!(
            config.star_randomness_host,
            "https://star-randsrv.bsg.example.invalid"
        );
        assert!(!config.disable_star_attestation);
        assert!(!config.ignore_server_errors);
    }

    #[test]
    fn load_from_command_line_no_switches() {
        let config = P3AConfig::load_from_command_line(
            &FakeCommandLine::default(),
            &FakeServicesDomain,
            false,
        );
        assert_eq!(config.average_upload_interval, TimeDelta::seconds(60));
        assert!(config.randomize_upload_interval);
        // operator[] في الأصل يُدخل الأصفار الثلاثة.
        assert_eq!(config.json_rotation_intervals.len(), 3);
        assert!(config
            .json_rotation_intervals
            .values()
            .all(|value| *value == TimeDelta::ZERO));
    }

    #[test]
    fn load_from_command_line_overrides() {
        let cmdline = FakeCommandLine::default()
            .with(K_P3A_UPLOAD_INTERVAL_SECONDS, "5")
            .with(K_P3A_DO_NOT_RANDOMIZE_UPLOAD_INTERVAL, "")
            .with(K_P3A_SLOW_ROTATION_INTERVAL_SECONDS, "100")
            .with(K_P3A_TYPICAL_ROTATION_INTERVAL_SECONDS, "0")
            .with(K_P3A_EXPRESS_ROTATION_INTERVAL_SECONDS, "abc")
            .with(K_P3A_FAKE_SLOW_STAR_EPOCH, "7")
            .with(K_P3A_FAKE_TYPICAL_STAR_EPOCH, "300")
            .with(K_P3A_FAKE_EXPRESS_STAR_EPOCH, "-1")
            .with(K_P3A_CONSTELLATION_UPLOAD_HOST, "http://localhost:1234")
            .with(K_P3A_DISABLE_STAR_ATTESTATION, "")
            .with(K_P3A_IGNORE_SERVER_ERRORS, "");
        let config = P3AConfig::load_from_command_line(&cmdline, &FakeServicesDomain, false);
        assert_eq!(config.average_upload_interval, TimeDelta::seconds(5));
        assert!(!config.randomize_upload_interval);
        assert_eq!(
            config.json_rotation_intervals[&MetricLogType::KSlow],
            TimeDelta::seconds(100)
        );
        // صفر وغير رقمي يعودان للافتراضي الصفري كما
        // الأصل (شرط seconds > 0).
        assert_eq!(
            config.json_rotation_intervals[&MetricLogType::KTypical],
            TimeDelta::ZERO
        );
        assert_eq!(
            config.json_rotation_intervals[&MetricLogType::KExpress],
            TimeDelta::ZERO
        );
        assert_eq!(config.fake_star_epochs[&MetricLogType::KSlow], Some(7));
        // قطع uint8_t كما تحويل C++ في الأصل.
        assert_eq!(config.fake_star_epochs[&MetricLogType::KTypical], Some(44));
        assert_eq!(config.fake_star_epochs[&MetricLogType::KExpress], None);
        assert_eq!(
            config.p3a_constellation_upload_host,
            "http://localhost:1234"
        );
        assert!(config.disable_star_attestation);
        assert!(config.ignore_server_errors);
    }

    #[test]
    #[should_panic]
    fn check_url_official_build_panics_on_invalid() {
        // بند 19: CHECK تحت OFFICIAL_BUILD إيقاف فوري.
        check_url("not-a-url", true);
    }

    #[test]
    fn check_url_non_official_build_is_silent() {
        check_url("not-a-url", false);
        check_url("https://example.invalid", true);
        // مراجعة 6: حالة المخطط الكبيرة صالحة في GURL.
        check_url("HTTPS://example.invalid", true);
    }
    #[test]
    #[should_panic]
    fn check_url_official_build_panics_on_whitespace() {
        // مراجعة 6: رابط بمسافة غير صالح في GURL.
        check_url("https://exa mple.invalid", true);
    }
}
