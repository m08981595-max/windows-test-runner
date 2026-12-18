/* Copyright (c) 2019 The Brave Authors. All rights reserved.
 * Copyright (c) 2021 The Brave Authors. All rights reserved.
 * Copyright (c) 2024 The Brave Authors. All rights reserved.
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this file,
 * You can obtain one at https://mozilla.org/MPL/2.0/. */

//! محدّث Brave Stats — ترجمة حرفية جزئية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الثوابت والتعليق بترتيب الأصل وقيمهما حرفيًا:
//! - `browser/brave_stats/brave_stats_updater.cc`
//!   (`kInvalidUrl` وفاصلا البدء والدوري وتعليق
//!   `AnonymousStatsAnnotation` بنصه الخام كاملًا)
//! - `browser/brave_stats/buildflags.gni`
//!   (`brave_stats_updater_url` و
//!   `enable_brave_stats_updater` بشرطه)
//! - `components/brave_stats/browser/brave_stats_updater_observer.h`
//!   (واجهة المراقب)
//!
//! اختبار الأصل `brave_stats_updater_unittest.cc`
//! (757 سطرًا) و`brave_stats_updater_browsertest.cc`
//! يختبران المحدّث الكامل غير المترجم؛ لم يُعكسا هنا
//! (عيب صريح في وثيقة الموجة)، واختبارات أسفل الملف
//! من عندنا على الثوابت.
//!
//! ## ما لم يُترجم (عيوب مطابقة صريحة)
//! - خدمة usage ping على سيرفر: الثوابت حرفية هنا
//!   والخدمة تحتاج مقابلًا عندنا — عيب صريح لا حذف
//!   ولا نسخ وجهة صامتًا في التنفيذ. لا طلب شبكة يخرج
//!   من هذه الوحدة.
//! - جسم `BraveStatsUpdater` كله (المؤقتات وطلب الشبكة
//!   وترويسة مفتاح API وترحيل SERP metrics وفحوص
//!   `CHECK`/`CHECK_IS_TEST`/`CHECK_DEREF`/`DCHECK`)
//!   عند حد الربط بالشبكة والملفات الشخصية؛ معاملات
//!   الرابط مترجمة في
//!   [`crate::brave_stats_updater_params`].
//! - `net::DefineNetworkTrafficAnnotation` عند حد
//!   الربط كما في [`crate::network_annotations`]؛
//!   الاسم والنص الخام حرفيان هنا.

use crate::bounds::{PrefRegistrySimple, PrefService, Time};
use crate::network_annotations::NetworkTrafficAnnotationTag;

/// يقابل `kInvalidUrl` في النطاق المجهول.
pub const K_INVALID_URL: &str = "https://no-thanks.invalid";

// Ping the update server shortly after startup.
/// يقابل `kUpdateServerStartupPingDelaySeconds`.
pub const K_UPDATE_SERVER_STARTUP_PING_DELAY_SECONDS: i32 = 3;

// Every five minutes, check if we need to ping the update server for
// today.
/// يقابل `kUpdateServerPeriodicPingFrequencySeconds =
/// 5 * 60`.
pub const K_UPDATE_SERVER_PERIODIC_PING_FREQUENCY_SECONDS: i32 = 5 * 60;

/// يقابل `brave_stats_updater_url` من
/// `browser/brave_stats/buildflags.gni` حرفيًا؛ الخدمة
/// تحتاج مقابلًا عندنا (انظر رأس الملف).
pub const BRAVE_STATS_UPDATER_URL: &str = "https://usage-ping.brave.com";

/// يقابل شرط `enable_brave_stats_updater =
/// !is_brave_origin_branded` من buildflags.gni.
pub fn enable_brave_stats_updater(is_brave_origin_branded: bool) -> bool {
    !is_brave_origin_branded
}

/// يقابل `AnonymousStatsAnnotation()` في النطاق
/// المجهول باسمه ونصه الخام حرفيًا.
pub fn anonymous_stats_annotation() -> NetworkTrafficAnnotationTag {
    NetworkTrafficAnnotationTag {
        name: "brave_stats_updater",
        annotation: r#"
    semantics {
      sender:
        "Brave Stats Updater"
      description:
        "This service sends anonymous usage statistics to Brave."
      trigger:
        "Stats are automatically sent at intervals while Brave "
        "is running."
      data: "Anonymous usage statistics."
      destination: WEBSITE
    }
    policy {
      cookies_allowed: NO
      setting:
        "This feature cannot be disabled by settings."
      policy_exception_justification:
        "Not implemented."
    }"#,
    }
}

/// يقابل `kBraveUsageStandardPath` من
/// `components/constants/network_constants.h` كما
/// يستعمله `SendServerPing` في الأصل.
pub const K_BRAVE_USAGE_STANDARD_PATH: &str = "/1/usage/brave-core";
/// يقابل ترويسة `X-Brave-API-Key` في `SendServerPing`؛
/// قيمة المفتاح لا تُضمّن هنا.
pub const K_BRAVE_API_KEY_HEADER: &str = "X-Brave-API-Key";

// أسماء prefs كما يستعملها تسجيل الأصل فقط، حرفيًا من
// ملفاتها (components/constants/pref_names.h و
// components/serp_metrics/pref_names.h و
// components/brave_wallet/browser/pref_names.h).
const K_FIRST_CHECK_MADE: &str = "brave.stats.first_check_made";
const K_LAST_CHECK_WOY: &str = "brave.stats.last_check_woy";
const K_LAST_CHECK_MONTH: &str = "brave.stats.last_check_month";
const K_LAST_CHECK_YMD: &str = "brave.stats.last_check_ymd";
const K_WEEK_OF_INSTALLATION: &str = "brave.stats.week_of_installation";
const K_LAST_REPORTED_AT: &str = "brave.serp_metrics.last_reported_at";
const K_THRESHOLD_CHECK_MADE: &str = "brave.stats.threshold_check_made";
const K_THRESHOLD_QUERY: &str = "brave.stats.threshold_query";
const K_BRAVE_WALLET_PING_REPORTED_UNLOCK_TIME_DEPRECATED: &str =
    "brave.wallet.wallet_report_unlock_time_ping";

/// يقابل `RegisterLocalStatePrefs(registry)` بترتيب
/// تسجيل الأصل وافتراضياته.
pub fn register_local_state_prefs(registry: &mut dyn PrefRegistrySimple) {
    registry.register_boolean_pref(K_FIRST_CHECK_MADE, false);
    registry.register_integer_pref(K_LAST_CHECK_WOY, 0);
    registry.register_integer_pref(K_LAST_CHECK_MONTH, 0);
    registry.register_string_pref(K_LAST_CHECK_YMD, "");
    registry.register_string_pref(K_WEEK_OF_INSTALLATION, "");
    registry.register_time_pref(K_LAST_REPORTED_AT, Time::NULL);
}

/// يقابل `RegisterLocalStatePrefsForMigration(registry)`
/// بترتيب الأصل؛ `enable_brave_wallet` يقابل
/// `BUILDFLAG(ENABLE_BRAVE_WALLET)`.
pub fn register_local_state_prefs_for_migration(
    registry: &mut dyn PrefRegistrySimple,
    enable_brave_wallet: bool,
) {
    // Added 08/2023
    registry.register_boolean_pref(K_THRESHOLD_CHECK_MADE, false);
    registry.register_string_pref(K_THRESHOLD_QUERY, "");
    if enable_brave_wallet {
        // Deprecated 12/2025
        registry.register_time_pref(
            K_BRAVE_WALLET_PING_REPORTED_UNLOCK_TIME_DEPRECATED,
            Time::NULL,
        );
    }
}

/// يقابل `MigrateObsoleteLocalStatePrefs(local_state)`
/// بترتيب مسح الأصل.
pub fn migrate_obsolete_local_state_prefs(
    local_state: &mut dyn PrefService,
    enable_brave_wallet: bool,
) {
    // Added 08/2023
    local_state.clear_pref(K_THRESHOLD_CHECK_MADE);
    local_state.clear_pref(K_THRESHOLD_QUERY);
    if enable_brave_wallet {
        // Deprecated 12/2025
        local_state.clear_pref(K_BRAVE_WALLET_PING_REPORTED_UNLOCK_TIME_DEPRECATED);
    }
}

/// يقابل قرار `OnSimpleLoaderComplete` بقدر حفظ
/// الـprefs: نجاح فقط إن `NetError() == net::OK`
/// وكود الاستجابة 200..=299 (و`-1` بلا ترويسات).
pub fn on_simple_loader_complete_should_save_prefs(
    net_error_is_ok: bool,
    headers_response_code: Option<i32>,
) -> bool {
    let response_code = headers_response_code.unwrap_or(-1);
    !(!net_error_is_ok || !(200..=299).contains(&response_code))
}

/// يقابل قرار `OnServerPingTimerFired` بفروعه بترتيب
/// الأصل: أُرسل اليوم فلا شيء، والتقارير معطلة فيُبلَّغ
/// `kInvalidUrl` لرد اختبار، وإلا إرسال.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServerPingTimerDecision {
    /// عودة صامتة: آخر فحص هو اليوم نفسه.
    AlreadyPingedToday,
    /// `g_testing_stats_updated_callback->Run(GURL(kInvalidUrl))`.
    ReportInvalidUrlForTesting,
    /// `SendServerPing()` عند حد الشبكة.
    SendServerPing,
}

/// يقابل فروع `OnServerPingTimerFired` كما وصف
/// [`ServerPingTimerDecision`]؛ مقارنة اليوم ASCII بلا
/// حساسية حالة كما `CompareCaseInsensitiveASCII == 0`
/// في الأصل.
pub fn on_server_ping_timer_fired_decision(
    today_ymd: &str,
    last_check_ymd: &str,
    stats_reporting_enabled: bool,
) -> ServerPingTimerDecision {
    if today_ymd.eq_ignore_ascii_case(last_check_ymd) {
        return ServerPingTimerDecision::AlreadyPingedToday;
    }
    if !stats_reporting_enabled {
        return ServerPingTimerDecision::ReportInvalidUrlForTesting;
    }
    ServerPingTimerDecision::SendServerPing
}

/// يقابل `brave_stats::BraveStatsUpdaterObserver`
/// بواجهته؛ `base::CheckedObserver` عند حد الربط.
pub trait BraveStatsUpdaterObserver {
    /// يقابل `OnStatsPingFired()`؛ افتراضيه في الأصل
    /// جسم فارغ.
    fn on_stats_ping_fired(&mut self) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_and_annotation() {
        assert_eq!(K_INVALID_URL, "https://no-thanks.invalid");
        assert_eq!(K_UPDATE_SERVER_STARTUP_PING_DELAY_SECONDS, 3);
        assert_eq!(K_UPDATE_SERVER_PERIODIC_PING_FREQUENCY_SECONDS, 300);
        assert_eq!(BRAVE_STATS_UPDATER_URL, "https://usage-ping.brave.com");
        assert!(enable_brave_stats_updater(false));
        assert!(!enable_brave_stats_updater(true));
        let tag = anonymous_stats_annotation();
        assert_eq!(tag.name, "brave_stats_updater");
        assert!(tag.annotation.contains("Brave Stats Updater"));
        assert!(tag.annotation.contains("cookies_allowed: NO"));
    }
    #[test]
    fn register_and_migrate_prefs() {
        // مراجعة 6: تسجيلات الأصل النقية بافتراضياتها.
        use crate::bounds::TestingPrefServiceSimple;
        let mut prefs = TestingPrefServiceSimple::new();
        register_local_state_prefs(prefs.registry());
        register_local_state_prefs_for_migration(prefs.registry(), true);
        assert!(!prefs.get_boolean(K_FIRST_CHECK_MADE));
        assert_eq!(prefs.get_integer(K_LAST_CHECK_WOY), 0);
        assert_eq!(prefs.get_string(K_LAST_CHECK_YMD), "");
        assert_eq!(prefs.get_time(K_LAST_REPORTED_AT), Time::NULL);
        prefs.set_boolean(K_THRESHOLD_CHECK_MADE, true);
        prefs.set_string(K_THRESHOLD_QUERY, "q");
        migrate_obsolete_local_state_prefs(&mut prefs, true);
        assert!(!prefs.get_boolean(K_THRESHOLD_CHECK_MADE));
        assert_eq!(prefs.get_string(K_THRESHOLD_QUERY), "");
        assert_eq!(K_BRAVE_USAGE_STANDARD_PATH, "/1/usage/brave-core");
        assert_eq!(K_BRAVE_API_KEY_HEADER, "X-Brave-API-Key");
    }

    #[test]
    fn loader_complete_and_timer_decisions() {
        assert!(on_simple_loader_complete_should_save_prefs(true, Some(200)));
        assert!(on_simple_loader_complete_should_save_prefs(true, Some(299)));
        assert!(!on_simple_loader_complete_should_save_prefs(
            true,
            Some(300)
        ));
        assert!(!on_simple_loader_complete_should_save_prefs(true, None));
        assert!(!on_simple_loader_complete_should_save_prefs(
            false,
            Some(200)
        ));
        assert_eq!(
            on_server_ping_timer_fired_decision("2020-03-31", "2020-03-31", true),
            ServerPingTimerDecision::AlreadyPingedToday
        );
        assert_eq!(
            on_server_ping_timer_fired_decision("2020-03-31", "2020-03-30", false),
            ServerPingTimerDecision::ReportInvalidUrlForTesting
        );
        assert_eq!(
            on_server_ping_timer_fired_decision("2020-03-31", "2020-03-30", true),
            ServerPingTimerDecision::SendServerPing
        );
    }
}
