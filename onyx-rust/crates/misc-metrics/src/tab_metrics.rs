// Copyright (c) 2023 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! مقاييس علامات التبويب — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1):
//! `components/misc_metrics/tab_metrics.{h,cc}` بترتيب
//! الأصل وفروعه، وانعكاس `tab_metrics_unittest.cc`
//! بحالتيه بنفس البيانات والتوقعات والترتيب.
//! `WeeklyStorage` حدّ بأسماء الأصل. وفق SPEC-AR.md
//! بنود 13–20؛ لا NOTREACHED/CHECK/DCHECK في هذا
//! الملف، ومجموع صفر يعود بصمت كما الأصل بلا إيقاف.

use crate::bounds::{
    ClockHandle, HistogramHandle, PrefRegistrySimple, TimeDelta, TimerHandle, WeeklyStorageBoundary,
};
use crate::bucket;
use crate::pref_names::{
    K_MISC_METRICS_NEW_TAB_LOCATION_BAR_ENTRIES_STORAGE,
    K_MISC_METRICS_TAB_SWITCHER_NEW_TABS_STORAGE,
    K_MISC_METRICS_TOTAL_LOCATION_BAR_ENTRIES_STORAGE, K_MISC_METRICS_TOTAL_NEW_TABS_STORAGE,
};

/// `kLocationNewEntriesHistogramName`.
pub const K_LOCATION_NEW_ENTRIES_HISTOGRAM_NAME: &str = "Brave.Core.LocationNewEntries";
/// `kNewTabMethodsHistogramName`.
pub const K_NEW_TAB_METHODS_HISTOGRAM_NAME: &str = "Brave.Core.NewTabMethods";

/// `kPercentBucketValues`.
const K_PERCENT_BUCKET_VALUES: [i32; 3] = [25, 50, 75];
/// `kReportUpdateInterval`.
const K_REPORT_UPDATE_INTERVAL: TimeDelta = TimeDelta::days(1);

/// يقابل `TabMetrics`.
pub struct TabMetrics {
    clock: ClockHandle,
    histogram: HistogramHandle,
    timer: TimerHandle,
    tab_switcher_new_tabs_storage: Box<dyn WeeklyStorageBoundary>,
    total_new_tabs_storage: Box<dyn WeeklyStorageBoundary>,
    new_tab_location_bar_entries_storage: Box<dyn WeeklyStorageBoundary>,
    total_location_bar_entries_storage: Box<dyn WeeklyStorageBoundary>,
}

impl TabMetrics {
    /// يقابل المنشئ ثم `UpdateMetrics()`.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        clock: ClockHandle,
        histogram: HistogramHandle,
        timer: TimerHandle,
        tab_switcher_new_tabs_storage: Box<dyn WeeklyStorageBoundary>,
        total_new_tabs_storage: Box<dyn WeeklyStorageBoundary>,
        new_tab_location_bar_entries_storage: Box<dyn WeeklyStorageBoundary>,
        total_location_bar_entries_storage: Box<dyn WeeklyStorageBoundary>,
    ) -> Self {
        let mut metrics = TabMetrics {
            clock,
            histogram,
            timer,
            tab_switcher_new_tabs_storage,
            total_new_tabs_storage,
            new_tab_location_bar_entries_storage,
            total_location_bar_entries_storage,
        };
        metrics.update_metrics();
        metrics
    }

    /// يقابل `RegisterPrefs(registry)` بترتيب الأصل.
    pub fn register_prefs(registry: &mut dyn PrefRegistrySimple) {
        registry.register_list_pref(K_MISC_METRICS_TAB_SWITCHER_NEW_TABS_STORAGE);
        registry.register_list_pref(K_MISC_METRICS_TOTAL_NEW_TABS_STORAGE);
        registry.register_list_pref(K_MISC_METRICS_NEW_TAB_LOCATION_BAR_ENTRIES_STORAGE);
        registry.register_list_pref(K_MISC_METRICS_TOTAL_LOCATION_BAR_ENTRIES_STORAGE);
    }

    /// يقابل `RecordLocationBarChange(is_new_tab)`.
    pub fn record_location_bar_change(&mut self, is_new_tab: bool) {
        if is_new_tab {
            self.new_tab_location_bar_entries_storage.add_delta(1);
        }
        self.total_location_bar_entries_storage.add_delta(1);
        self.record_location_entries();
    }

    /// يقابل `RecordAppMenuNewTab()`.
    pub fn record_app_menu_new_tab(&mut self) {
        self.total_new_tabs_storage.add_delta(1);
        self.record_new_tab_methods();
    }

    /// يقابل `RecordTabSwitcherNewTab()`.
    pub fn record_tab_switcher_new_tab(&mut self) {
        self.tab_switcher_new_tabs_storage.add_delta(1);
        self.total_new_tabs_storage.add_delta(1);
        self.record_new_tab_methods();
    }

    /// يقابل `RecordLocationEntries()`.
    fn record_location_entries(&self) {
        let total = self.total_location_bar_entries_storage.get_weekly_sum();
        if total == 0 {
            return;
        }

        let percent = (self.new_tab_location_bar_entries_storage.get_weekly_sum() as f64
            / total as f64
            * 100.0) as i32;
        bucket::record_to_histogram_bucket(
            &mut *self.histogram.borrow_mut(),
            K_LOCATION_NEW_ENTRIES_HISTOGRAM_NAME,
            &K_PERCENT_BUCKET_VALUES,
            percent,
        );
    }

    /// يقابل `RecordNewTabMethods()`.
    fn record_new_tab_methods(&self) {
        let total = self.total_new_tabs_storage.get_weekly_sum();
        if total == 0 {
            return;
        }

        let percent = (self.tab_switcher_new_tabs_storage.get_weekly_sum() as f64 / total as f64
            * 100.0) as i32;
        bucket::record_to_histogram_bucket(
            &mut *self.histogram.borrow_mut(),
            K_NEW_TAB_METHODS_HISTOGRAM_NAME,
            &K_PERCENT_BUCKET_VALUES,
            percent,
        );
    }

    /// يقابل `UpdateMetrics()`؛ عامة لأن تنفيذ المؤقّت
    /// حدّ ربط والاختبارات تستدعيها كما يطلقها المؤقّت
    /// اليومي.
    pub fn update_metrics(&mut self) {
        self.record_location_entries();
        self.record_new_tab_methods();

        self.set_up_timer();
    }

    /// يقابل `SetUpTimer()`.
    fn set_up_timer(&self) {
        self.timer
            .borrow_mut()
            .start_at(self.clock.now() + K_REPORT_UPDATE_INTERVAL);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bounds::{
        FakeClock, FakeWallClockTimer, FakeWeeklyStorage, HistogramTester, TestingPrefService, Time,
    };
    use std::cell::RefCell;
    use std::rc::Rc;

    // يقابل TabMetricsUnitTest.
    struct Fixture {
        clock: FakeClock,
        tester: Rc<RefCell<HistogramTester>>,
        metrics: TabMetrics,
    }

    impl Fixture {
        fn new() -> Self {
            let clock = FakeClock::new(Time::from_micros_since_unix_epoch(1_700_000_000_000_000));
            let local_state = Rc::new(RefCell::new(TestingPrefService::new()));
            TabMetrics::register_prefs(&mut *local_state.borrow_mut());
            let tester = Rc::new(RefCell::new(HistogramTester::new()));
            let clock_handle: ClockHandle = Rc::new(clock.clone());
            let metrics = TabMetrics::new(
                clock_handle.clone(),
                tester.clone() as HistogramHandle,
                Rc::new(RefCell::new(FakeWallClockTimer::new())) as TimerHandle,
                Box::new(FakeWeeklyStorage::new(
                    clock_handle.clone(),
                    K_MISC_METRICS_TAB_SWITCHER_NEW_TABS_STORAGE,
                )),
                Box::new(FakeWeeklyStorage::new(
                    clock_handle.clone(),
                    K_MISC_METRICS_TOTAL_NEW_TABS_STORAGE,
                )),
                Box::new(FakeWeeklyStorage::new(
                    clock_handle.clone(),
                    K_MISC_METRICS_NEW_TAB_LOCATION_BAR_ENTRIES_STORAGE,
                )),
                Box::new(FakeWeeklyStorage::new(
                    clock_handle,
                    K_MISC_METRICS_TOTAL_LOCATION_BAR_ENTRIES_STORAGE,
                )),
            );
            Fixture {
                clock,
                tester,
                metrics,
            }
        }

        fn fast_forward_days(&mut self, days: i64) {
            for _ in 0..days {
                self.clock.advance(TimeDelta::days(1));
                self.metrics.update_metrics();
            }
        }
    }

    // انعكاس NewTabMethods.
    #[test]
    fn new_tab_methods() {
        let mut f = Fixture::new();
        f.tester
            .borrow()
            .expect_total_count(K_NEW_TAB_METHODS_HISTOGRAM_NAME, 0);

        for _ in 0..6 {
            f.metrics.record_app_menu_new_tab();
        }
        f.tester
            .borrow()
            .expect_bucket_count(K_NEW_TAB_METHODS_HISTOGRAM_NAME, 0, 6);

        for _ in 0..2 {
            f.metrics.record_tab_switcher_new_tab();
        }
        f.tester
            .borrow()
            .expect_bucket_count(K_NEW_TAB_METHODS_HISTOGRAM_NAME, 0, 8);

        f.metrics.record_tab_switcher_new_tab();
        f.tester
            .borrow()
            .expect_bucket_count(K_NEW_TAB_METHODS_HISTOGRAM_NAME, 1, 1);

        for _ in 0..4 {
            f.metrics.record_tab_switcher_new_tab();
        }
        f.tester
            .borrow()
            .expect_bucket_count(K_NEW_TAB_METHODS_HISTOGRAM_NAME, 2, 1);

        for _ in 0..12 {
            f.metrics.record_tab_switcher_new_tab();
        }
        f.tester
            .borrow()
            .expect_bucket_count(K_NEW_TAB_METHODS_HISTOGRAM_NAME, 3, 1);

        f.fast_forward_days(7);
        f.tester
            .borrow()
            .expect_bucket_count(K_NEW_TAB_METHODS_HISTOGRAM_NAME, 3, 7);

        f.fast_forward_days(3);
        f.tester
            .borrow()
            .expect_bucket_count(K_NEW_TAB_METHODS_HISTOGRAM_NAME, 3, 7);
    }

    // انعكاس LocationNewEntries.
    #[test]
    fn location_new_entries() {
        let mut f = Fixture::new();
        f.tester
            .borrow()
            .expect_total_count(K_LOCATION_NEW_ENTRIES_HISTOGRAM_NAME, 0);

        for _ in 0..6 {
            f.metrics.record_location_bar_change(false);
        }
        f.tester
            .borrow()
            .expect_bucket_count(K_LOCATION_NEW_ENTRIES_HISTOGRAM_NAME, 0, 6);

        for _ in 0..2 {
            f.metrics.record_location_bar_change(true);
        }
        f.tester
            .borrow()
            .expect_bucket_count(K_LOCATION_NEW_ENTRIES_HISTOGRAM_NAME, 0, 8);

        f.metrics.record_location_bar_change(true);
        f.tester
            .borrow()
            .expect_bucket_count(K_LOCATION_NEW_ENTRIES_HISTOGRAM_NAME, 1, 1);

        for _ in 0..4 {
            f.metrics.record_location_bar_change(true);
        }
        f.tester
            .borrow()
            .expect_bucket_count(K_LOCATION_NEW_ENTRIES_HISTOGRAM_NAME, 2, 1);

        for _ in 0..12 {
            f.metrics.record_location_bar_change(true);
        }
        f.tester
            .borrow()
            .expect_bucket_count(K_LOCATION_NEW_ENTRIES_HISTOGRAM_NAME, 3, 1);

        f.fast_forward_days(7);
        f.tester
            .borrow()
            .expect_bucket_count(K_LOCATION_NEW_ENTRIES_HISTOGRAM_NAME, 3, 7);

        f.fast_forward_days(3);
        f.tester
            .borrow()
            .expect_bucket_count(K_LOCATION_NEW_ENTRIES_HISTOGRAM_NAME, 3, 7);
    }
}
