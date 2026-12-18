// Copyright (c) 2026 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! قاعدة مقاييس النسب المئوية — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1):
//! `components/misc_metrics/page_percentage_metrics.{h,cc}`
//! بترتيب الأصل وفروعه. الوراثة في الأصل
//! (`BraveSearchMetrics`/`NavigationSourceMetrics` يرثان
//! هذه القاعدة) تقابلها هنا تركيبة: كل منهما يملك
//! `PagePercentageMetrics` ويمرر حدوده نفسها. وفق
//! SPEC-AR.md بنود 13–20؛ لا NOTREACHED/CHECK/DCHECK
//! في هذا الملف، والأخطاء العادية (مجموع صفر، عدّ صفر)
//! تعود بصمت كما الأصل بلا إيقاف.

use crate::bounds::{ClockHandle, DictValue, HistogramHandle, PrefHandle, TimeDelta, Value};
use crate::bucket;

/// `kPercentageBuckets`.
pub const K_PERCENTAGE_BUCKETS: [i32; 5] = [0, 5, 20, 80, 95];

/// Base class for tracking percentage-based metrics over a
/// reporting interval. يقابل `PagePercentageMetrics`.
pub struct PagePercentageMetrics {
    /// `local_state_`.
    pub local_state: PrefHandle,
    clock: ClockHandle,
    histogram: HistogramHandle,
    counts_pref_key: &'static str,
    frame_start_pref_key: &'static str,
    report_interval: TimeDelta,
}

impl PagePercentageMetrics {
    /// يقابل المنشئ المحمي بفاصل افتراضي `base::Hours(24)`
    /// عند عدم تمريره في الأصل؛ هنا يُمرَّر صراحة من
    /// الوارثين كما قيمتهما في الأصل.
    pub fn new(
        local_state: PrefHandle,
        clock: ClockHandle,
        histogram: HistogramHandle,
        counts_pref_key: &'static str,
        frame_start_pref_key: &'static str,
        report_interval: TimeDelta,
    ) -> Self {
        let frame_start = local_state.borrow().get_time(frame_start_pref_key);
        if frame_start.is_null() {
            local_state
                .borrow_mut()
                .set_time(frame_start_pref_key, clock.now());
        }
        PagePercentageMetrics {
            local_state,
            clock,
            histogram,
            counts_pref_key,
            frame_start_pref_key,
            report_interval,
        }
    }

    /// يقابل `IncrementDictCount(key)`:
    /// `ScopedDictPrefUpdate` على قاموس العدّات.
    pub fn increment_dict_count(&self, key: &str) {
        let mut local_state = self.local_state.borrow_mut();
        let mut update = local_state.get_dict(self.counts_pref_key);
        let current = update.find_int(key).unwrap_or(0);
        update.set(key, Value::Int(current + 1));
        local_state.set_dict(self.counts_pref_key, update);
    }

    /// يقابل `RecordPercentageHistogram(counts, total,
    /// count_key, histogram_name, report_if_zero = false)`
    /// بفروعه بترتيب الأصل.
    pub fn record_percentage_histogram(
        &self,
        counts: &DictValue,
        total: i32,
        count_key: &str,
        histogram_name: &str,
        report_if_zero: bool,
    ) {
        if total == 0 {
            return;
        }
        let count = counts.find_int(count_key).unwrap_or(0);
        if count == 0 && !report_if_zero {
            return;
        }
        bucket::record_percentage_histogram(
            &mut *self.histogram.borrow_mut(),
            histogram_name,
            &K_PERCENTAGE_BUCKETS,
            count,
            total,
        );
    }

    /// يقابل `HasReportIntervalElapsed()`.
    pub fn has_report_interval_elapsed(&self) -> bool {
        let frame_start = self
            .local_state
            .borrow()
            .get_time(self.frame_start_pref_key);
        let now = self.clock.now();
        now - frame_start >= self.report_interval
    }

    /// يقابل `ResetCounts()`.
    pub fn reset_counts(&self) {
        let mut local_state = self.local_state.borrow_mut();
        local_state.set_time(self.frame_start_pref_key, self.clock.now());
        local_state.set_dict(self.counts_pref_key, DictValue::new());
    }
}
