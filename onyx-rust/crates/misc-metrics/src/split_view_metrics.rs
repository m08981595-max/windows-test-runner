// Copyright (c) 2025 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! مقاييس العرض المقسّم — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1):
//! `components/misc_metrics/split_view_metrics.{h,cc}`
//! بترتيب الأصل وفروعه، وانعكاس
//! `split_view_metrics_unittest.cc` بحالته بنفس
//! البيانات والتوقعات والترتيب. `MonthlyStorage` حدّ
//! بأسماء الأصل. وفق SPEC-AR.md بنود 13–20؛
//! لا NOTREACHED/CHECK/DCHECK في هذا الملف.

use crate::bounds::{
    ClockHandle, HistogramHandle, MonthlyStorageBoundary, PrefHandle, PrefRegistrySimple,
    TimeDelta, TimerHandle,
};
use crate::bucket;
use crate::pref_names::K_MISC_METRICS_SPLIT_VIEW_USAGE_STORAGE;

/// `kSplitViewUsageHistogramName`.
pub const K_SPLIT_VIEW_USAGE_HISTOGRAM_NAME: &str = "Brave.SplitView.UsageMonthly";

/// `kSplitViewUsageBuckets`.
const K_SPLIT_VIEW_USAGE_BUCKETS: [i32; 4] = [0, 5, 11, 20];

/// `kUpdateInterval`.
const K_UPDATE_INTERVAL: TimeDelta = TimeDelta::days(1);

/// يقابل `SplitViewMetrics`.
pub struct SplitViewMetrics {
    /// `local_state_` في الأصل (يُمرَّر للمخزن فقط).
    #[allow(dead_code)]
    local_state: PrefHandle,
    clock: ClockHandle,
    histogram: HistogramHandle,
    timer: TimerHandle,
    usage_storage: Box<dyn MonthlyStorageBoundary>,
}

impl SplitViewMetrics {
    /// يقابل المنشئ ثم `ReportMetrics()`.
    pub fn new(
        local_state: PrefHandle,
        clock: ClockHandle,
        histogram: HistogramHandle,
        timer: TimerHandle,
        usage_storage: Box<dyn MonthlyStorageBoundary>,
    ) -> Self {
        let mut metrics = SplitViewMetrics {
            local_state,
            clock,
            histogram,
            timer,
            usage_storage,
        };
        metrics.report_metrics();
        metrics
    }

    /// يقابل `RegisterPrefs(registry)`.
    pub fn register_prefs(registry: &mut dyn PrefRegistrySimple) {
        registry.register_list_pref(K_MISC_METRICS_SPLIT_VIEW_USAGE_STORAGE);
    }

    /// Called when a user creates a split view. يقابل
    /// `ReportSplitViewUsage()`.
    pub fn report_split_view_usage(&mut self) {
        self.usage_storage.add_delta(1);
        self.report_metrics();
    }

    /// يقابل `ReportMetrics()`؛ عامة لأن تنفيذ المؤقّت
    /// حدّ ربط والاختبارات تستدعيها كما يطلقها المؤقّت
    /// اليومي.
    pub fn report_metrics(&mut self) {
        let monthly_usage = self.usage_storage.get_monthly_sum();
        bucket::record_to_histogram_bucket(
            &mut *self.histogram.borrow_mut(),
            K_SPLIT_VIEW_USAGE_HISTOGRAM_NAME,
            &K_SPLIT_VIEW_USAGE_BUCKETS,
            monthly_usage as i32,
        );

        self.timer
            .borrow_mut()
            .start_at(self.clock.now() + K_UPDATE_INTERVAL);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bounds::{
        FakeClock, FakeMonthlyStorage, FakeWallClockTimer, HistogramTester, TestingPrefService,
        Time,
    };
    use std::cell::RefCell;
    use std::rc::Rc;

    // انعكاس MonthlyUsage.
    #[test]
    fn monthly_usage() {
        let clock = FakeClock::new(Time::from_micros_since_unix_epoch(1_700_000_000_000_000));
        let pref_service = Rc::new(RefCell::new(TestingPrefService::new()));
        SplitViewMetrics::register_prefs(&mut *pref_service.borrow_mut());
        let tester = Rc::new(RefCell::new(HistogramTester::new()));
        let clock_handle: ClockHandle = Rc::new(clock.clone());
        let mut metrics = SplitViewMetrics::new(
            pref_service as PrefHandle,
            clock_handle.clone(),
            tester.clone() as HistogramHandle,
            Rc::new(RefCell::new(FakeWallClockTimer::new())) as TimerHandle,
            Box::new(FakeMonthlyStorage::new(
                clock_handle,
                K_MISC_METRICS_SPLIT_VIEW_USAGE_STORAGE,
            )),
        );

        // Initial report should show 0 usage
        tester
            .borrow()
            .expect_unique_sample(K_SPLIT_VIEW_USAGE_HISTOGRAM_NAME, 0, 1);

        // Report usage once
        metrics.report_split_view_usage();
        tester
            .borrow()
            .expect_bucket_count(K_SPLIT_VIEW_USAGE_HISTOGRAM_NAME, 1, 1);
        tester
            .borrow()
            .expect_total_count(K_SPLIT_VIEW_USAGE_HISTOGRAM_NAME, 2);

        // Report usage 4 more times (total 5)
        for _ in 0..4 {
            metrics.report_split_view_usage();
        }
        tester
            .borrow()
            .expect_bucket_count(K_SPLIT_VIEW_USAGE_HISTOGRAM_NAME, 1, 5);
        tester
            .borrow()
            .expect_total_count(K_SPLIT_VIEW_USAGE_HISTOGRAM_NAME, 6);

        // Fast forward a day to trigger the daily report
        clock.advance(TimeDelta::days(1));
        metrics.report_metrics();
        tester
            .borrow()
            .expect_bucket_count(K_SPLIT_VIEW_USAGE_HISTOGRAM_NAME, 1, 6);
        tester
            .borrow()
            .expect_total_count(K_SPLIT_VIEW_USAGE_HISTOGRAM_NAME, 7);

        // Report usage 6 more times (total 11)
        for _ in 0..6 {
            metrics.report_split_view_usage();
        }
        tester
            .borrow()
            .expect_bucket_count(K_SPLIT_VIEW_USAGE_HISTOGRAM_NAME, 2, 6);
        tester
            .borrow()
            .expect_total_count(K_SPLIT_VIEW_USAGE_HISTOGRAM_NAME, 13);

        // Fast forward a month to ensure monthly data is
        // still reported
        for _ in 0..30 {
            clock.advance(TimeDelta::days(1));
            metrics.report_metrics();
        }
        tester
            .borrow()
            .expect_bucket_count(K_SPLIT_VIEW_USAGE_HISTOGRAM_NAME, 2, 35);
        tester
            .borrow()
            .expect_bucket_count(K_SPLIT_VIEW_USAGE_HISTOGRAM_NAME, 0, 2);
        tester
            .borrow()
            .expect_total_count(K_SPLIT_VIEW_USAGE_HISTOGRAM_NAME, 43);
    }
}
