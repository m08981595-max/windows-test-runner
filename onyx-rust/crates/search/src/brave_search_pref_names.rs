/* Copyright (c) 2026 The Brave Authors. All rights reserved.
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this file,
 * You can obtain one at https://mozilla.org/MPL/2.0/. */

//! أسماء prefs الخاصة بـBrave Search — ترجمة حرفية إلى Rust
//! من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفان بترتيب الأصل وقيمهما وتعليقاتهما حرفيًا:
//! - `components/brave_search/common/pref_names.h`
//!   (حقوق 2026، namespace `brave_search::prefs`)
//! - `components/brave_search/browser/prefs.h`
//!   (حقوق 2021، namespace `brave_search::prefs`)
//!
//! لا اختبار أصلي لهذه الوحدة في اللقطة؛ اختبارات أسفل
//! الملف من عندنا على الأسماء والترتيب وشرط المنصة.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - شرط `#if BUILDFLAG(IS_ANDROID)` حول `kFetchFromNative`
//!   وقت الترجمة ممثل بمدخل `is_android` في
//!   [`k_fetch_from_native`] حتى تُختبر الفروع على أي مضيف؛
//!   على بناء فعلي يمرر حد الربط منصة البناء الحقيقية.
//! - تسجيل الـprefs وقراءتها عند حدود `PrefService` في
//!   الوحدات المستدعية، لا هنا.

/// Set when the `newtab_v1` NTP searchbox source was enabled via the day zero
/// experiment at install time, so that it remains enabled afterwards.
///
/// يقابل `kNewTabV1SourceEnabledAtFirstRun`.
pub const K_NEW_TAB_V1_SOURCE_ENABLED_AT_FIRST_RUN: &str =
    "brave.brave_search.new_tab_v1_first_run";

/// Suffix appended to the `newtab_v1` source: "c" if the source was enabled at
/// first run, otherwise "b".
///
/// يقابل `kNewTabV1SourceSuffix`.
pub const K_NEW_TAB_V1_SOURCE_SUFFIX: &str = "brave.brave_search.new_tab_v1_source_suffix";

// من `components/brave_search/browser/prefs.h` (2021) بالترتيب نفسه:

/// يقابل `kDailyAsked`.
pub const K_DAILY_ASKED: &str = "brave.brave_search.daily_asked";
/// يقابل `kTotalAsked`.
pub const K_TOTAL_ASKED: &str = "brave.brave_search.total_asked";

/// يقابل `kFetchFromNative`، المعرف في الأصل تحت
/// `#if BUILDFLAG(IS_ANDROID)` فقط؛ خارج Android لا وجود
/// للثابت في الأصل فيرجع `None`.
pub const fn k_fetch_from_native(is_android: bool) -> Option<&'static str> {
    if is_android {
        Some("brave.brave_search.fetch_se_from_native")
    } else {
        None
    }
}

/// يقابل `kBackupResultsDailyRequestCount`.
pub const K_BACKUP_RESULTS_DAILY_REQUEST_COUNT: &str =
    "brave.search.backup_results.daily_request_count";
/// يقابل `kBackupResultsDailyRequestWindowStart`.
pub const K_BACKUP_RESULTS_DAILY_REQUEST_WINDOW_START: &str =
    "brave.search.backup_results.daily_request_window_start";
/// يقابل `kBackupResultsLastViewWidth`.
pub const K_BACKUP_RESULTS_LAST_VIEW_WIDTH: &str = "brave.search.backup_results.last_view_width";
/// يقابل `kBackupResultsLastViewHeight`.
pub const K_BACKUP_RESULTS_LAST_VIEW_HEIGHT: &str = "brave.search.backup_results.last_view_height";
/// يقابل `kBackupResultsLastWindowX`.
pub const K_BACKUP_RESULTS_LAST_WINDOW_X: &str = "brave.search.backup_results.last_window_x";
/// يقابل `kBackupResultsLastWindowY`.
pub const K_BACKUP_RESULTS_LAST_WINDOW_Y: &str = "brave.search.backup_results.last_window_y";
/// يقابل `kBackupResultsLastWindowWidth`.
pub const K_BACKUP_RESULTS_LAST_WINDOW_WIDTH: &str =
    "brave.search.backup_results.last_window_width";
/// يقابل `kBackupResultsLastWindowHeight`.
pub const K_BACKUP_RESULTS_LAST_WINDOW_HEIGHT: &str =
    "brave.search.backup_results.last_window_height";

/// يقابل `kBackupResultsTotalQueryCount`.
pub const K_BACKUP_RESULTS_TOTAL_QUERY_COUNT: &str =
    "brave.search.backup_results.total_query_count";
/// يقابل `kBackupResultsFailedQueryCount`.
pub const K_BACKUP_RESULTS_FAILED_QUERY_COUNT: &str =
    "brave.search.backup_results.failed_query_count";
/// يقابل `kBackupResultsLastReportTime`.
pub const K_BACKUP_RESULTS_LAST_REPORT_TIME: &str = "brave.search.backup_results.last_report_time";

// Deprecated 07/2026
/// يقابل `kBackupResultsLastQueryTime` (مهجور 07/2026 كما
/// في تعليق الأصل).
pub const K_BACKUP_RESULTS_LAST_QUERY_TIME: &str = "brave.search.backup_results.last_query_time";
/// يقابل `kBackupResultsFailuresStorage` (مهجور 07/2026 كما
/// في تعليق الأصل).
pub const K_BACKUP_RESULTS_FAILURES_STORAGE: &str = "brave.search.backup_results.failures_storage";

#[cfg(test)]
mod tests {
    use super::*;

    /// لا اختبار أصلي؛ اختبارنا على القيم بترتيب الأصل.
    #[test]
    fn pref_name_values_in_order() {
        let names = [
            K_NEW_TAB_V1_SOURCE_ENABLED_AT_FIRST_RUN,
            K_NEW_TAB_V1_SOURCE_SUFFIX,
            K_DAILY_ASKED,
            K_TOTAL_ASKED,
            K_BACKUP_RESULTS_DAILY_REQUEST_COUNT,
            K_BACKUP_RESULTS_DAILY_REQUEST_WINDOW_START,
            K_BACKUP_RESULTS_LAST_VIEW_WIDTH,
            K_BACKUP_RESULTS_LAST_VIEW_HEIGHT,
            K_BACKUP_RESULTS_LAST_WINDOW_X,
            K_BACKUP_RESULTS_LAST_WINDOW_Y,
            K_BACKUP_RESULTS_LAST_WINDOW_WIDTH,
            K_BACKUP_RESULTS_LAST_WINDOW_HEIGHT,
            K_BACKUP_RESULTS_TOTAL_QUERY_COUNT,
            K_BACKUP_RESULTS_FAILED_QUERY_COUNT,
            K_BACKUP_RESULTS_LAST_REPORT_TIME,
            K_BACKUP_RESULTS_LAST_QUERY_TIME,
            K_BACKUP_RESULTS_FAILURES_STORAGE,
        ];
        assert_eq!(
            names,
            [
                "brave.brave_search.new_tab_v1_first_run",
                "brave.brave_search.new_tab_v1_source_suffix",
                "brave.brave_search.daily_asked",
                "brave.brave_search.total_asked",
                "brave.search.backup_results.daily_request_count",
                "brave.search.backup_results.daily_request_window_start",
                "brave.search.backup_results.last_view_width",
                "brave.search.backup_results.last_view_height",
                "brave.search.backup_results.last_window_x",
                "brave.search.backup_results.last_window_y",
                "brave.search.backup_results.last_window_width",
                "brave.search.backup_results.last_window_height",
                "brave.search.backup_results.total_query_count",
                "brave.search.backup_results.failed_query_count",
                "brave.search.backup_results.last_report_time",
                "brave.search.backup_results.last_query_time",
                "brave.search.backup_results.failures_storage",
            ]
        );
    }

    /// شرط `IS_ANDROID` كما في الأصل: الثابت موجود على
    /// Android فقط.
    #[test]
    fn fetch_from_native_only_on_android() {
        assert_eq!(
            k_fetch_from_native(true),
            Some("brave.brave_search.fetch_se_from_native")
        );
        assert_eq!(k_fetch_from_native(false), None);
    }
}
