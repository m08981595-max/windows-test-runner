// Copyright (c) 2026 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! مقاييس مصادر التنقل — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1):
//! `components/misc_metrics/navigation_source_metrics.{h,cc}`
//! بترتيب الأصل وفروعه، وانعكاس
//! `navigation_source_metrics_unittest.cc` بحالاته السبع
//! عشرة بنفس البيانات والتوقعات والترتيب. وفق
//! SPEC-AR.md بنود 13–20؛ لا NOTREACHED/CHECK/DCHECK
//! في هذا الملف، ومجموع صفر أو مصدر صفر أخطاء عادية
//! كما الأصل بلا إيقاف.

use crate::bounds::{
    ClockHandle, HistogramHandle, PrefHandle, PrefRegistrySimple, Time, TimeDelta, Value,
};
use crate::page_percentage_metrics::PagePercentageMetrics;
use crate::pref_names::{
    K_MISC_METRICS_NAV_SOURCE_COUNTS, K_MISC_METRICS_NAV_SOURCE_REPORT_FRAME_START_TIME,
};

/// `kNavSourceCustomTopSitesSourcePercentHistogramName`.
pub const K_NAV_SOURCE_CUSTOM_TOP_SITES_SOURCE_PERCENT_HISTOGRAM_NAME: &str =
    "Brave.Core.CustomTopSitesSourcePercent";
/// `kNavSourceFrequentTopSitesSourcePercentHistogramName`.
pub const K_NAV_SOURCE_FREQUENT_TOP_SITES_SOURCE_PERCENT_HISTOGRAM_NAME: &str =
    "Brave.Core.FrequentTopSitesSourcePercent";
/// `kNavSourceBookmarksSourcePercentHistogramName`.
pub const K_NAV_SOURCE_BOOKMARKS_SOURCE_PERCENT_HISTOGRAM_NAME: &str =
    "Brave.Core.BookmarksSourcePercent";
/// `kNavSourceDirectURLSourcePercentHistogramName`.
pub const K_NAV_SOURCE_DIRECT_URL_SOURCE_PERCENT_HISTOGRAM_NAME: &str =
    "Brave.Core.DirectURLSourcePercent";
/// `kNavSourceHistorySourcePercentHistogramName`.
pub const K_NAV_SOURCE_HISTORY_SOURCE_PERCENT_HISTOGRAM_NAME: &str =
    "Brave.Core.HistorySourcePercent";
/// `kNavSourceExternalSourcePercentHistogramName`.
pub const K_NAV_SOURCE_EXTERNAL_SOURCE_PERCENT_HISTOGRAM_NAME: &str =
    "Brave.Core.ExternalNavigationSourcePercent";
/// `kNavSourcePWASourcePercentHistogramName`.
pub const K_NAV_SOURCE_PWA_SOURCE_PERCENT_HISTOGRAM_NAME: &str = "Brave.Core.PWASourcePercent";
/// `kNavSourceNavigatedHistogramName`.
pub const K_NAV_SOURCE_NAVIGATED_HISTOGRAM_NAME: &str = "Brave.Core.Navigated";

const K_TOTAL_COUNT_KEY: &str = "total";
const K_TOP_SITES_FAVORITES_COUNT_KEY: &str = "top_sites_favorites";
const K_TOP_SITES_FREQUENTED_COUNT_KEY: &str = "top_sites_frequented";
const K_BOOKMARKS_COUNT_KEY: &str = "bookmarks";
const K_DIRECT_URL_COUNT_KEY: &str = "direct_url";
const K_HISTORY_COUNT_KEY: &str = "history";
const K_EXTERNAL_COUNT_KEY: &str = "external";
const K_PWA_COUNT_KEY: &str = "pwa";

/// Tracks the daily percentage of navigations from each
/// source (top sites, bookmarks, direct URL, history,
/// external). يقابل `NavigationSourceMetrics`.
pub struct NavigationSourceMetrics {
    base: PagePercentageMetrics,
    histogram: HistogramHandle,
    is_android: bool,
}

impl NavigationSourceMetrics {
    /// يقابل المنشئ: قاعدة بفاصل 24 ساعة الافتراضي ثم
    /// `ReportAllMetrics()`.
    pub fn new(
        local_state: PrefHandle,
        clock: ClockHandle,
        histogram: HistogramHandle,
        is_android: bool,
    ) -> Self {
        let base = PagePercentageMetrics::new(
            local_state,
            clock,
            histogram.clone(),
            K_MISC_METRICS_NAV_SOURCE_COUNTS,
            K_MISC_METRICS_NAV_SOURCE_REPORT_FRAME_START_TIME,
            TimeDelta::hours(24),
        );
        let mut metrics = NavigationSourceMetrics {
            base,
            histogram,
            is_android,
        };
        metrics.report_all_metrics();
        metrics
    }

    /// يقابل `RegisterPrefs(registry)` بترتيب الأصل.
    pub fn register_prefs(registry: &mut dyn PrefRegistrySimple) {
        registry.register_time_pref(
            K_MISC_METRICS_NAV_SOURCE_REPORT_FRAME_START_TIME,
            Time::NULL,
        );
        registry.register_dictionary_pref(K_MISC_METRICS_NAV_SOURCE_COUNTS);
    }

    /// Records a directly typed URL navigation.
    pub fn record_direct_navigation(&self) {
        self.base.increment_dict_count(K_DIRECT_URL_COUNT_KEY);
    }

    /// Records a history item selected from the omnibox.
    pub fn record_history_navigation(&self) {
        self.base.increment_dict_count(K_HISTORY_COUNT_KEY);
    }

    /// Records a bookmark navigation (bar, manager, or
    /// omnibox selection).
    pub fn record_bookmark_navigation(&self) {
        self.base.increment_dict_count(K_BOOKMARKS_COUNT_KEY);
    }

    /// Records a top site tile click. |is_custom| = pinned
    /// tile, else frequented.
    pub fn record_top_site_navigation(&self, is_custom: bool) {
        if self.is_android {
            // On Android, NTP tile navigations use
            // PAGE_TRANSITION_AUTO_BOOKMARK, so
            // PageMetricsTabHelper will have already
            // recorded a bookmark navigation for this same
            // event. Subtract it out so the top site is
            // not double-counted.
            let mut local_state = self.base.local_state.borrow_mut();
            let mut update = local_state.get_dict(K_MISC_METRICS_NAV_SOURCE_COUNTS);
            let current = update.find_int(K_BOOKMARKS_COUNT_KEY).unwrap_or(0);
            update.set(K_BOOKMARKS_COUNT_KEY, Value::Int(current - 1));
            local_state.set_dict(K_MISC_METRICS_NAV_SOURCE_COUNTS, update);
        }
        if is_custom {
            self.base
                .increment_dict_count(K_TOP_SITES_FAVORITES_COUNT_KEY);
        } else {
            self.base
                .increment_dict_count(K_TOP_SITES_FREQUENTED_COUNT_KEY);
        }
    }

    /// Records a navigation opened externally via
    /// PAGE_TRANSITION_AUTO_TOPLEVEL.
    pub fn record_external_navigation(&self) {
        self.base.increment_dict_count(K_EXTERNAL_COUNT_KEY);
    }

    /// Records a navigation that occurred in a PWA
    /// (installed app) window.
    pub fn record_pwa_navigation(&self) {
        self.base.increment_dict_count(K_PWA_COUNT_KEY);
    }

    /// Increments the total navigation count.
    pub fn increment_pages_loaded_count(&self) {
        self.base.increment_dict_count(K_TOTAL_COUNT_KEY);
    }

    /// Reports daily source percentages via P3A. يقابل
    /// `ReportAllMetrics()` بترتيب الأصل.
    pub fn report_all_metrics(&mut self) {
        if !self.base.has_report_interval_elapsed() {
            return;
        }

        let counts = self
            .base
            .local_state
            .borrow()
            .get_dict(K_MISC_METRICS_NAV_SOURCE_COUNTS);
        let total = counts.find_int(K_TOTAL_COUNT_KEY).unwrap_or(0);

        self.histogram
            .borrow_mut()
            .uma_histogram_boolean(K_NAV_SOURCE_NAVIGATED_HISTOGRAM_NAME, total > 0);

        if total > 0 {
            self.base.record_percentage_histogram(
                &counts,
                total,
                K_TOP_SITES_FAVORITES_COUNT_KEY,
                K_NAV_SOURCE_CUSTOM_TOP_SITES_SOURCE_PERCENT_HISTOGRAM_NAME,
                false,
            );
            self.base.record_percentage_histogram(
                &counts,
                total,
                K_TOP_SITES_FREQUENTED_COUNT_KEY,
                K_NAV_SOURCE_FREQUENT_TOP_SITES_SOURCE_PERCENT_HISTOGRAM_NAME,
                false,
            );
            self.base.record_percentage_histogram(
                &counts,
                total,
                K_BOOKMARKS_COUNT_KEY,
                K_NAV_SOURCE_BOOKMARKS_SOURCE_PERCENT_HISTOGRAM_NAME,
                false,
            );
            self.base.record_percentage_histogram(
                &counts,
                total,
                K_DIRECT_URL_COUNT_KEY,
                K_NAV_SOURCE_DIRECT_URL_SOURCE_PERCENT_HISTOGRAM_NAME,
                false,
            );
            self.base.record_percentage_histogram(
                &counts,
                total,
                K_HISTORY_COUNT_KEY,
                K_NAV_SOURCE_HISTORY_SOURCE_PERCENT_HISTOGRAM_NAME,
                false,
            );
            self.base.record_percentage_histogram(
                &counts,
                total,
                K_EXTERNAL_COUNT_KEY,
                K_NAV_SOURCE_EXTERNAL_SOURCE_PERCENT_HISTOGRAM_NAME,
                false,
            );
            self.base.record_percentage_histogram(
                &counts,
                total,
                K_PWA_COUNT_KEY,
                K_NAV_SOURCE_PWA_SOURCE_PERCENT_HISTOGRAM_NAME,
                false,
            );
        }

        self.base.reset_counts();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bounds::{FakeClock, HistogramTester, TestingPrefService};
    use std::cell::RefCell;
    use std::rc::Rc;

    // يقابل NavigationSourceMetricsUnitTest.
    struct Fixture {
        clock: FakeClock,
        tester: Rc<RefCell<HistogramTester>>,
        metrics: NavigationSourceMetrics,
    }

    impl Fixture {
        fn new() -> Self {
            let clock = FakeClock::new(Time::from_micros_since_unix_epoch(1_700_000_000_000_000));
            let local_state = Rc::new(RefCell::new(TestingPrefService::new()));
            NavigationSourceMetrics::register_prefs(&mut *local_state.borrow_mut());
            let tester = Rc::new(RefCell::new(HistogramTester::new()));
            let metrics = NavigationSourceMetrics::new(
                local_state as PrefHandle,
                Rc::new(clock.clone()) as ClockHandle,
                tester.clone() as HistogramHandle,
                false,
            );
            Fixture {
                clock,
                tester,
                metrics,
            }
        }

        fn fast_forward_and_report(&mut self, delta: TimeDelta) {
            self.clock.advance(delta);
            self.metrics.report_all_metrics();
        }

        fn load_pages(&self, count: i32) {
            for _ in 0..count {
                self.metrics.increment_pages_loaded_count();
            }
        }
    }

    // انعكاس NoReportBeforeFrameExpires.
    #[test]
    fn no_report_before_frame_expires() {
        let mut f = Fixture::new();
        f.load_pages(10);
        f.metrics.record_bookmark_navigation();
        f.fast_forward_and_report(TimeDelta::hours(12));
        f.tester
            .borrow()
            .expect_total_count(K_NAV_SOURCE_BOOKMARKS_SOURCE_PERCENT_HISTOGRAM_NAME, 0);
    }

    // انعكاس NoReportWhenTotalIsZero.
    #[test]
    fn no_report_when_total_is_zero() {
        let mut f = Fixture::new();
        f.fast_forward_and_report(TimeDelta::days(1));
        f.tester
            .borrow()
            .expect_total_count(K_NAV_SOURCE_BOOKMARKS_SOURCE_PERCENT_HISTOGRAM_NAME, 0);
        f.tester
            .borrow()
            .expect_total_count(K_NAV_SOURCE_DIRECT_URL_SOURCE_PERCENT_HISTOGRAM_NAME, 0);
        f.tester
            .borrow()
            .expect_unique_sample(K_NAV_SOURCE_NAVIGATED_HISTOGRAM_NAME, 0, 1);
    }

    // انعكاس BookmarkBarNavigation.
    #[test]
    fn bookmark_bar_navigation() {
        let mut f = Fixture::new();
        f.load_pages(10);
        for _ in 0..5 {
            f.metrics.record_bookmark_navigation();
        }
        f.fast_forward_and_report(TimeDelta::days(1));
        f.tester.borrow().expect_unique_sample(
            K_NAV_SOURCE_BOOKMARKS_SOURCE_PERCENT_HISTOGRAM_NAME,
            3,
            1,
        );
        f.tester
            .borrow()
            .expect_total_count(K_NAV_SOURCE_DIRECT_URL_SOURCE_PERCENT_HISTOGRAM_NAME, 0);
        f.tester
            .borrow()
            .expect_unique_sample(K_NAV_SOURCE_NAVIGATED_HISTOGRAM_NAME, 1, 1);
    }

    // انعكاس OmniboxBookmarkNavigation.
    #[test]
    fn omnibox_bookmark_navigation() {
        let mut f = Fixture::new();
        f.load_pages(10);
        for _ in 0..2 {
            f.metrics.record_bookmark_navigation();
        }
        f.fast_forward_and_report(TimeDelta::days(1));
        f.tester.borrow().expect_unique_sample(
            K_NAV_SOURCE_BOOKMARKS_SOURCE_PERCENT_HISTOGRAM_NAME,
            2,
            1,
        );
    }

    // انعكاس DirectURLNavigation.
    #[test]
    fn direct_url_navigation() {
        let mut f = Fixture::new();
        f.load_pages(100);
        for _ in 0..90 {
            f.metrics.record_direct_navigation();
        }
        f.fast_forward_and_report(TimeDelta::days(1));
        f.tester.borrow().expect_unique_sample(
            K_NAV_SOURCE_DIRECT_URL_SOURCE_PERCENT_HISTOGRAM_NAME,
            4,
            1,
        );
    }

    // انعكاس HistoryNavigation.
    #[test]
    fn history_navigation() {
        let mut f = Fixture::new();
        f.load_pages(100);
        for _ in 0..15 {
            f.metrics.record_history_navigation();
        }
        f.fast_forward_and_report(TimeDelta::days(1));
        f.tester.borrow().expect_unique_sample(
            K_NAV_SOURCE_HISTORY_SOURCE_PERCENT_HISTOGRAM_NAME,
            2,
            1,
        );
    }

    // انعكاس CustomTopSiteNavigation.
    #[test]
    fn custom_top_site_navigation() {
        let mut f = Fixture::new();
        f.load_pages(20);
        for _ in 0..4 {
            f.metrics.record_top_site_navigation(true);
        }
        f.fast_forward_and_report(TimeDelta::days(1));
        f.tester.borrow().expect_unique_sample(
            K_NAV_SOURCE_CUSTOM_TOP_SITES_SOURCE_PERCENT_HISTOGRAM_NAME,
            2,
            1,
        );
        f.tester.borrow().expect_total_count(
            K_NAV_SOURCE_FREQUENT_TOP_SITES_SOURCE_PERCENT_HISTOGRAM_NAME,
            0,
        );
    }

    // انعكاس FrequentTopSiteNavigation.
    #[test]
    fn frequent_top_site_navigation() {
        let mut f = Fixture::new();
        f.load_pages(20);
        for _ in 0..4 {
            f.metrics.record_top_site_navigation(false);
        }
        f.fast_forward_and_report(TimeDelta::days(1));
        f.tester.borrow().expect_unique_sample(
            K_NAV_SOURCE_FREQUENT_TOP_SITES_SOURCE_PERCENT_HISTOGRAM_NAME,
            2,
            1,
        );
        f.tester.borrow().expect_total_count(
            K_NAV_SOURCE_CUSTOM_TOP_SITES_SOURCE_PERCENT_HISTOGRAM_NAME,
            0,
        );
    }

    // انعكاس CountsClearedAfterReport.
    #[test]
    fn counts_cleared_after_report() {
        let mut f = Fixture::new();
        f.load_pages(10);
        f.metrics.record_bookmark_navigation();
        f.fast_forward_and_report(TimeDelta::days(1));
        f.tester
            .borrow()
            .expect_total_count(K_NAV_SOURCE_BOOKMARKS_SOURCE_PERCENT_HISTOGRAM_NAME, 1);
        f.tester
            .borrow()
            .expect_bucket_count(K_NAV_SOURCE_NAVIGATED_HISTOGRAM_NAME, 1, 1);

        f.fast_forward_and_report(TimeDelta::days(1));
        f.tester
            .borrow()
            .expect_total_count(K_NAV_SOURCE_BOOKMARKS_SOURCE_PERCENT_HISTOGRAM_NAME, 1);
        f.tester
            .borrow()
            .expect_bucket_count(K_NAV_SOURCE_NAVIGATED_HISTOGRAM_NAME, 0, 1);
        f.tester
            .borrow()
            .expect_total_count(K_NAV_SOURCE_NAVIGATED_HISTOGRAM_NAME, 2);
    }

    // انعكاس ZeroPercentSourceNotReported.
    #[test]
    fn zero_percent_source_not_reported() {
        let mut f = Fixture::new();
        f.load_pages(10);
        f.fast_forward_and_report(TimeDelta::days(1));
        f.tester
            .borrow()
            .expect_total_count(K_NAV_SOURCE_BOOKMARKS_SOURCE_PERCENT_HISTOGRAM_NAME, 0);
        f.tester
            .borrow()
            .expect_total_count(K_NAV_SOURCE_HISTORY_SOURCE_PERCENT_HISTOGRAM_NAME, 0);
        f.tester.borrow().expect_total_count(
            K_NAV_SOURCE_CUSTOM_TOP_SITES_SOURCE_PERCENT_HISTOGRAM_NAME,
            0,
        );
    }

    // انعكاس SmallPercentageReportsAtLeastOneBucket.
    #[test]
    fn small_percentage_reports_at_least_one_bucket() {
        let mut f = Fixture::new();
        f.load_pages(100);
        f.metrics.record_bookmark_navigation();
        f.fast_forward_and_report(TimeDelta::days(1));
        f.tester.borrow().expect_unique_sample(
            K_NAV_SOURCE_BOOKMARKS_SOURCE_PERCENT_HISTOGRAM_NAME,
            1,
            1,
        );
    }

    // انعكاس ExternalNavigation.
    #[test]
    fn external_navigation() {
        let mut f = Fixture::new();
        f.load_pages(20);
        for _ in 0..6 {
            f.metrics.record_external_navigation();
        }
        f.fast_forward_and_report(TimeDelta::days(1));
        f.tester.borrow().expect_unique_sample(
            K_NAV_SOURCE_EXTERNAL_SOURCE_PERCENT_HISTOGRAM_NAME,
            3,
            1,
        );
    }

    // انعكاس PWANavigation.
    #[test]
    fn pwa_navigation() {
        let mut f = Fixture::new();
        f.load_pages(20);
        for _ in 0..4 {
            f.metrics.record_pwa_navigation();
        }
        f.fast_forward_and_report(TimeDelta::days(1));
        f.tester.borrow().expect_unique_sample(
            K_NAV_SOURCE_PWA_SOURCE_PERCENT_HISTOGRAM_NAME,
            2,
            1,
        );
        f.tester
            .borrow()
            .expect_total_count(K_NAV_SOURCE_EXTERNAL_SOURCE_PERCENT_HISTOGRAM_NAME, 0);
    }

    // انعكاس PWANavigationZeroNotReported.
    #[test]
    fn pwa_navigation_zero_not_reported() {
        let mut f = Fixture::new();
        f.load_pages(10);
        f.fast_forward_and_report(TimeDelta::days(1));
        f.tester
            .borrow()
            .expect_total_count(K_NAV_SOURCE_PWA_SOURCE_PERCENT_HISTOGRAM_NAME, 0);
    }

    // انعكاس ExternalNavigationZeroNotReported.
    #[test]
    fn external_navigation_zero_not_reported() {
        let mut f = Fixture::new();
        f.load_pages(10);
        f.fast_forward_and_report(TimeDelta::days(1));
        f.tester
            .borrow()
            .expect_total_count(K_NAV_SOURCE_EXTERNAL_SOURCE_PERCENT_HISTOGRAM_NAME, 0);
    }

    // انعكاس NavigatedInPreviousFrameReported.
    #[test]
    fn navigated_in_previous_frame_reported() {
        let mut f = Fixture::new();
        f.load_pages(5);
        f.fast_forward_and_report(TimeDelta::hours(12));
        f.tester
            .borrow()
            .expect_total_count(K_NAV_SOURCE_NAVIGATED_HISTOGRAM_NAME, 0);
        f.fast_forward_and_report(TimeDelta::hours(12));
        f.tester
            .borrow()
            .expect_unique_sample(K_NAV_SOURCE_NAVIGATED_HISTOGRAM_NAME, 1, 1);
    }

    // انعكاس NavigatedInPreviousFrameNotReportedWhenNoNavigations.
    #[test]
    fn navigated_in_previous_frame_not_reported_when_no_navigations() {
        let mut f = Fixture::new();
        f.fast_forward_and_report(TimeDelta::days(1));
        f.tester
            .borrow()
            .expect_unique_sample(K_NAV_SOURCE_NAVIGATED_HISTOGRAM_NAME, 0, 1);
    }
}
