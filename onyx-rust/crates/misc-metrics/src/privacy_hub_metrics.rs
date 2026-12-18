// Copyright (c) 2023 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! مقاييس مركز الخصوصية — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1):
//! `components/misc_metrics/privacy_hub_metrics.{h,cc}`
//! بترتيب الأصل وفروعه، وانعكاس
//! `privacy_hub_metrics_unittest.cc` بحالته بنفس
//! البيانات والتوقعات والترتيب. `MonthlyStorage` حدّ
//! بأسماء الأصل. وفق SPEC-AR.md بنود 13–20؛
//! لا NOTREACHED/CHECK/DCHECK في هذا الملف، وتعطيل
//! الميزة يعلّق المقياس بـ`INT_MAX - 1` كما الأصل بلا
//! إيقاف.

use crate::bounds::{
    ClockHandle, HistogramHandle, MonthlyStorageBoundary, PrefRegistrySimple, TimeDelta,
    TimerHandle,
};
use crate::bucket;
use crate::pref_names::K_MISC_METRICS_PRIVACY_HUB_VIEWS;

/// `kViewsMonthlyHistogramName`.
pub const K_VIEWS_MONTHLY_HISTOGRAM_NAME: &str = "Brave.PrivacyHub.Views";
/// `kIsEnabledHistogramName`.
pub const K_IS_ENABLED_HISTOGRAM_NAME: &str = "Brave.PrivacyHub.IsEnabled";

/// `kViewsMonthlyBucketValues`.
const K_VIEWS_MONTHLY_BUCKET_VALUES: [i32; 3] = [1, 10, 20];
/// `kReportUpdateInterval`.
const K_REPORT_UPDATE_INTERVAL: TimeDelta = TimeDelta::days(1);

/// يقابل `PrivacyHubMetrics`.
pub struct PrivacyHubMetrics {
    clock: ClockHandle,
    histogram: HistogramHandle,
    timer: TimerHandle,
    view_storage: Box<dyn MonthlyStorageBoundary>,
}

impl PrivacyHubMetrics {
    /// يقابل المنشئ ثم `SetUpTimer()`.
    pub fn new(
        clock: ClockHandle,
        histogram: HistogramHandle,
        timer: TimerHandle,
        view_storage: Box<dyn MonthlyStorageBoundary>,
    ) -> Self {
        let metrics = PrivacyHubMetrics {
            clock,
            histogram,
            timer,
            view_storage,
        };
        metrics.set_up_timer();
        metrics
    }

    /// يقابل `RegisterPrefs(registry)`.
    pub fn register_prefs(registry: &mut dyn PrefRegistrySimple) {
        registry.register_list_pref(K_MISC_METRICS_PRIVACY_HUB_VIEWS);
    }

    /// يقابل `RecordView()`.
    pub fn record_view(&mut self) {
        self.view_storage.add_delta(1);
        self.record_view_count();
    }

    /// يقابل `RecordEnabledStatus(is_enabled)`.
    pub fn record_enabled_status(&self, is_enabled: bool) {
        // suspend metric if not enabled; we only want to
        // report if the feature is enabled
        let histogram_value = if is_enabled { 1 } else { i32::MAX - 1 };
        self.histogram.borrow_mut().uma_histogram_exact_linear(
            K_IS_ENABLED_HISTOGRAM_NAME,
            histogram_value,
            2,
        );
    }

    /// يقابل `RecordViewCount()`؛ عامة لأن تنفيذ المؤقّت
    /// حدّ ربط والاختبارات تستدعيها كما يطلقها المؤقّت
    /// اليومي.
    pub fn record_view_count(&mut self) {
        let sum = self.view_storage.get_monthly_sum();
        if sum > 0 {
            bucket::record_to_histogram_bucket(
                &mut *self.histogram.borrow_mut(),
                K_VIEWS_MONTHLY_HISTOGRAM_NAME,
                &K_VIEWS_MONTHLY_BUCKET_VALUES,
                sum as i32,
            );
        }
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
        FakeClock, FakeMonthlyStorage, FakeWallClockTimer, HistogramTester, TestingPrefService,
        Time,
    };
    use std::cell::RefCell;
    use std::rc::Rc;

    // انعكاس Views.
    #[test]
    fn views() {
        let clock = FakeClock::new(Time::from_micros_since_unix_epoch(1_700_000_000_000_000));
        let local_state = Rc::new(RefCell::new(TestingPrefService::new()));
        PrivacyHubMetrics::register_prefs(&mut *local_state.borrow_mut());
        let tester = Rc::new(RefCell::new(HistogramTester::new()));
        let clock_handle: ClockHandle = Rc::new(clock.clone());
        let mut metrics = PrivacyHubMetrics::new(
            clock_handle.clone(),
            tester.clone() as HistogramHandle,
            Rc::new(RefCell::new(FakeWallClockTimer::new())) as TimerHandle,
            Box::new(FakeMonthlyStorage::new(
                clock_handle,
                K_MISC_METRICS_PRIVACY_HUB_VIEWS,
            )),
        );

        tester
            .borrow()
            .expect_total_count(K_VIEWS_MONTHLY_HISTOGRAM_NAME, 0);

        for _ in 0..4 {
            metrics.record_view();
        }

        tester
            .borrow()
            .expect_bucket_count(K_VIEWS_MONTHLY_HISTOGRAM_NAME, 0, 1);
        tester
            .borrow()
            .expect_bucket_count(K_VIEWS_MONTHLY_HISTOGRAM_NAME, 1, 3);

        for _ in 0..30 {
            clock.advance(TimeDelta::days(1));
            metrics.record_view_count();
        }
        tester
            .borrow()
            .expect_bucket_count(K_VIEWS_MONTHLY_HISTOGRAM_NAME, 1, 32);

        for _ in 0..10 {
            clock.advance(TimeDelta::days(1));
            metrics.record_view_count();
        }
        tester
            .borrow()
            .expect_bucket_count(K_VIEWS_MONTHLY_HISTOGRAM_NAME, 1, 32);
    }

    #[test]
    fn record_enabled_status_suspends_when_disabled() {
        // من عندنا: فرع التعليق كما الأصل.
        let clock = FakeClock::new(Time::from_micros_since_unix_epoch(1_700_000_000_000_000));
        let tester = Rc::new(RefCell::new(HistogramTester::new()));
        let clock_handle: ClockHandle = Rc::new(clock);
        let metrics = PrivacyHubMetrics::new(
            clock_handle.clone(),
            tester.clone() as HistogramHandle,
            Rc::new(RefCell::new(FakeWallClockTimer::new())) as TimerHandle,
            Box::new(FakeMonthlyStorage::new(
                clock_handle,
                K_MISC_METRICS_PRIVACY_HUB_VIEWS,
            )),
        );
        metrics.record_enabled_status(true);
        metrics.record_enabled_status(false);
        tester
            .borrow()
            .expect_bucket_count(K_IS_ENABLED_HISTOGRAM_NAME, 1, 1);
        tester
            .borrow()
            .expect_bucket_count(K_IS_ENABLED_HISTOGRAM_NAME, i32::MAX - 1, 1);
    }
}
