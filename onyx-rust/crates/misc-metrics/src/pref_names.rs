// Copyright (c) 2022 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! أسماء prefs المكوّن — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1):
//! `components/misc_metrics/pref_names.h` بثوابته الـ48
//! بترتيب الأصل وقيمها حرفيًا، بما فيها المهجورة
//! المعلّمة DEPRECATED في الأصل. وفق SPEC-AR.md
//! بنود 13–20؛ لا إيقاف فوري في هذا الملف.

/// `kMiscMetricsBrowserUsageList`
pub const K_MISC_METRICS_BROWSER_USAGE_LIST: &str = "brave.misc_metrics.browser_usage";
/// `kMiscMetricsMenuDismissStorage`
pub const K_MISC_METRICS_MENU_DISMISS_STORAGE: &str = "brave.misc_metrics.menu_dismiss_storage";
/// `kMiscMetricsMenuGroupActionCounts`
pub const K_MISC_METRICS_MENU_GROUP_ACTION_COUNTS: &str = "brave.misc_metrics.menu_group_actions";
/// `kMiscMetricsMenuShownStorage`
pub const K_MISC_METRICS_MENU_SHOWN_STORAGE: &str = "brave.misc_metrics.menu_shown_storage";
/// `kMiscMetricsPagesLoadedCount`
pub const K_MISC_METRICS_PAGES_LOADED_COUNT: &str = "brave.core_metrics.pages_loaded";
/// `kMiscMetricsPagesReloadedCount`
pub const K_MISC_METRICS_PAGES_RELOADED_COUNT: &str = "brave.core_metrics.pages_reloaded";
/// `kMiscMetricsInterstitialAllowDecisionCount`
pub const K_MISC_METRICS_INTERSTITIAL_ALLOW_DECISION_COUNT: &str =
    "brave.misc_metrics.interstitial_allow_decisions";
/// `kMiscMetricsFailedHTTPSUpgradeCount`
pub const K_MISC_METRICS_FAILED_HTTPS_UPGRADE_COUNT: &str =
    "brave.misc_metrics.failed_https_upgrades";
/// `kMiscMetricsFailedHTTPSUpgradeMetricAddedTime`
pub const K_MISC_METRICS_FAILED_HTTPS_UPGRADE_METRIC_ADDED_TIME: &str =
    "brave.misc_metrics.failed_https_upgrade_metric_added_time";
/// `kMiscMetricsPrivacyHubViews`
pub const K_MISC_METRICS_PRIVACY_HUB_VIEWS: &str = "brave.misc_metrics.privacy_hub_views";
/// `kMiscMetricsOpenTabsStorage`
pub const K_MISC_METRICS_OPEN_TABS_STORAGE: &str = "brave.misc_metrics.open_tabs_storage";
/// `kMiscMetricsGroupTabsStorage`
pub const K_MISC_METRICS_GROUP_TABS_STORAGE: &str = "brave.misc_metrics.group_tabs_storage";
/// `kMiscMetricsPinnedTabsStorage`
pub const K_MISC_METRICS_PINNED_TABS_STORAGE: &str = "brave.misc_metrics.pinned_tabs_storage";
/// `kMiscMetricsSearchSwitchedAwayFromBrave`
pub const K_MISC_METRICS_SEARCH_SWITCHED_AWAY_FROM_BRAVE: &str =
    "brave.misc_metrics.search_switched_from_brave";
/// `kMiscMetricsSearchBraveQueryCount`
pub const K_MISC_METRICS_SEARCH_BRAVE_QUERY_COUNT: &str =
    "brave.misc_metrics.search_brave_query_count";
/// `kMiscMetricsBraveSearchReportFrameStartTime`
pub const K_MISC_METRICS_BRAVE_SEARCH_REPORT_FRAME_START_TIME: &str =
    "brave.misc_metrics.brave_search_report_frame_start_time";
/// `kMiscMetricsBraveSearchQueryCounts`
pub const K_MISC_METRICS_BRAVE_SEARCH_QUERY_COUNTS: &str =
    "brave.misc_metrics.brave_search_query_counts";
/// `kMiscMetricsTotalDnsRequestStorage`
pub const K_MISC_METRICS_TOTAL_DNS_REQUEST_STORAGE: &str = "brave.misc_metrics.total_dns_requests";
/// `kMiscMetricsUpgradedDnsRequestStorage`
pub const K_MISC_METRICS_UPGRADED_DNS_REQUEST_STORAGE: &str =
    "brave.misc_metrics.upgraded_dns_requests";
/// `kMiscMetricsLastDohFallback`
pub const K_MISC_METRICS_LAST_DOH_FALLBACK: &str = "brave.misc_metrics.last_doh_fallback";
/// `kDailyUptimesListPrefName`
pub const K_DAILY_UPTIMES_LIST_PREF_NAME: &str = "daily_uptimes";
/// `kDailyUptimeSumPrefName`
pub const K_DAILY_UPTIME_SUM_PREF_NAME: &str = "brave.misc_metrics.uptime_sum";
/// `kDailyUptimeFrameStartTimePrefName`
pub const K_DAILY_UPTIME_FRAME_START_TIME_PREF_NAME: &str =
    "brave.misc_metrics.uptime_frame_start_time_v2";
/// `kWeeklyUptimeStoragePrefName`
pub const K_WEEKLY_UPTIME_STORAGE_PREF_NAME: &str = "brave.misc_metrics.weekly_uptime_storage";
/// `kMiscMetricsTabSwitcherNewTabsStorage`
pub const K_MISC_METRICS_TAB_SWITCHER_NEW_TABS_STORAGE: &str =
    "brave.misc_metrics.tab_switcher_new_tabs_storage";
/// `kMiscMetricsTotalNewTabsStorage`
pub const K_MISC_METRICS_TOTAL_NEW_TABS_STORAGE: &str = "brave.misc_metrics.total_new_tabs_storage";
/// `kMiscMetricsNewTabLocationBarEntriesStorage`
pub const K_MISC_METRICS_NEW_TAB_LOCATION_BAR_ENTRIES_STORAGE: &str =
    "brave.misc_metrics.new_tab_location_bar_entries_storage";
/// `kMiscMetricsTotalLocationBarEntriesStorage`
pub const K_MISC_METRICS_TOTAL_LOCATION_BAR_ENTRIES_STORAGE: &str =
    "brave.misc_metrics.total_location_bar_entries_storage";
/// `kMiscMetricsDayZeroVariantAtInstall`
pub const K_MISC_METRICS_DAY_ZERO_VARIANT_AT_INSTALL: &str =
    "brave.misc_metrics.day_zero_variant_at_install";
/// `kMiscMetricsLastDayZeroReport`
pub const K_MISC_METRICS_LAST_DAY_ZERO_REPORT: &str = "brave.misc_metrics.last_day_zero_report";
/// `kMiscMetricsNTPWidgetUsageStorage`
pub const K_MISC_METRICS_NTP_WIDGET_USAGE_STORAGE: &str = "brave.misc_metrics.ntp_widget_usage";
/// `kMiscMetricsSplitViewUsageStorage`
pub const K_MISC_METRICS_SPLIT_VIEW_USAGE_STORAGE: &str = "brave.misc_metrics.split_view_usage";
/// `kMiscMetricsMediaSessionPlayingTime`
pub const K_MISC_METRICS_MEDIA_SESSION_PLAYING_TIME: &str =
    "brave.misc_metrics.media_session_playing_time";
/// `kMiscMetricsMediaSessionActiveProcessTime`
pub const K_MISC_METRICS_MEDIA_SESSION_ACTIVE_PROCESS_TIME: &str =
    "brave.misc_metrics.media_session_active_process_time";
/// `kMiscMetricsMediaSessionFrameStartTime`
pub const K_MISC_METRICS_MEDIA_SESSION_FRAME_START_TIME: &str =
    "brave.misc_metrics.media_session_frame_start_time";
/// `kMiscMetricsNavSourceReportFrameStartTime`
pub const K_MISC_METRICS_NAV_SOURCE_REPORT_FRAME_START_TIME: &str =
    "brave.misc_metrics.nav_source_report_frame_start_time";
/// `kMiscMetricsNavSourceCounts`
pub const K_MISC_METRICS_NAV_SOURCE_COUNTS: &str = "brave.misc_metrics.nav_source_counts";
/// `kMiscMetricsQuickSearchActionStorage`
pub const K_MISC_METRICS_QUICK_SEARCH_ACTION_STORAGE: &str =
    "brave.misc_metrics.quick_search_actions";
/// `kMiscMetricsQuickSearchLastClickTime`
pub const K_MISC_METRICS_QUICK_SEARCH_LAST_CLICK_TIME: &str =
    "brave.misc_metrics.quick_search_last_click_time";
/// `kMiscMetricsCombinedSearchStudyFrameStartTime`
pub const K_MISC_METRICS_COMBINED_SEARCH_STUDY_FRAME_START_TIME: &str =
    "brave.misc_metrics.combined_search_study_frame_start_time";
/// `kMiscMetricsCombinedSearchStudySearchMade`
pub const K_MISC_METRICS_COMBINED_SEARCH_STUDY_SEARCH_MADE: &str =
    "brave.misc_metrics.combined_search_study_search_made";
/// `kMiscMetricsCombinedSearchStudyMediaTime`
pub const K_MISC_METRICS_COMBINED_SEARCH_STUDY_MEDIA_TIME: &str =
    "brave.misc_metrics.combined_search_study_media_time";
/// `kMiscMetricsFingerprintHashes`
pub const K_MISC_METRICS_FINGERPRINT_HASHES: &str = "brave.misc_metrics.fp_hashes";
/// `kMiscMetricsFingerprintChangeCounts`
pub const K_MISC_METRICS_FINGERPRINT_CHANGE_COUNTS: &str = "brave.misc_metrics.fp_change_counts";
/// `kMiscMetricsFingerprintReportFrameStartTime`
pub const K_MISC_METRICS_FINGERPRINT_REPORT_FRAME_START_TIME: &str =
    "brave.misc_metrics.fp_report_frame_start_time";
/// `kMiscMetricsFingerprintLastExecutionTime`
pub const K_MISC_METRICS_FINGERPRINT_LAST_EXECUTION_TIME: &str =
    "brave.misc_metrics.fp_last_execution_time";
/// `kMiscMetricsCaptchaDictionaryPref`
pub const K_MISC_METRICS_CAPTCHA_DICTIONARY_PREF: &str = "brave.misc_metrics.captcha_dict";
/// `kMiscMetricsCaptchaLastRecordTime`
pub const K_MISC_METRICS_CAPTCHA_LAST_RECORD_TIME: &str =
    "brave.misc_metrics.captcha_last_record_time";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pref_names_spot_values() {
        // من عندنا: قيم حرفية من الأصل.
        assert_eq!(
            K_MISC_METRICS_BROWSER_USAGE_LIST,
            "brave.misc_metrics.browser_usage"
        );
        assert_eq!(
            K_MISC_METRICS_PAGES_LOADED_COUNT,
            "brave.core_metrics.pages_loaded"
        );
        assert_eq!(K_DAILY_UPTIMES_LIST_PREF_NAME, "daily_uptimes");
        assert_eq!(
            K_MISC_METRICS_CAPTCHA_LAST_RECORD_TIME,
            "brave.misc_metrics.captcha_last_record_time"
        );
    }
}
