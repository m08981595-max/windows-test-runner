// Copyright (c) 2024 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! مقاييس علامة التبويب الجديدة — ترجمة حرفية إلى Rust
//! من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1):
//! `components/misc_metrics/new_tab_metrics.{h,cc}`
//! بترتيب الأصل وفروعه، وانعكاس
//! `new_tab_metrics_unittest.cc` بحالاته الثلاث بنفس
//! البيانات والتوقعات والترتيب. واجهة Mojo
//! (`brave_new_tab_page::mojom::NewTabMetrics` و`Bind`)
//! حدّ ربط؛ الدالتان نفسهما مترجمتان. وفق SPEC-AR.md
//! بنود 13–20؛ لا NOTREACHED/CHECK/DCHECK في هذا
//! الملف، ومعرّف غائب أو محرك آخر أخطاء عادية كما
//! الأصل بلا إيقاف.

use crate::bounds::{
    ClockHandle, HistogramHandle, PrefRegistrySimple, TimeDelta, TimerHandle, WeeklyStorageBoundary,
};
use crate::bucket;
use crate::engine_ids::{
    prepopulated_engine_id_brave, prepopulated_engine_id_duckduckgo_au_nz_ie,
    prepopulated_engine_id_duckduckgo_de, prepopulated_engine_id_qwant,
    prepopulated_engine_id_startpage, PREPOPULATED_ENGINE_ID_BING,
    PREPOPULATED_ENGINE_ID_DUCKDUCKGO, PREPOPULATED_ENGINE_ID_ECOSIA,
    PREPOPULATED_ENGINE_ID_GOOGLE,
};
use crate::pref_names::K_MISC_METRICS_NTP_WIDGET_USAGE_STORAGE;

/// `kNTPSearchEngineHistogramName`.
pub const K_NTP_SEARCH_ENGINE_HISTOGRAM_NAME: &str = "Brave.Search.WidgetDefault";
/// `kNTPSearchUsageHistogramName`.
pub const K_NTP_SEARCH_USAGE_HISTOGRAM_NAME: &str = "Brave.Search.WidgetUsage";
/// `kNTPGoogleWidgetUsageHistogramName`.
pub const K_NTP_GOOGLE_WIDGET_USAGE_HISTOGRAM_NAME: &str = "Brave.Search.GoogleWidgetUsage";

/// يقابل `enum class NTPSearchEngine` بقيمه وترتيبه.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NtpSearchEngine {
    Brave = 0,
    Google = 1,
    Ddg = 2,
    Qwant = 3,
    Bing = 4,
    Startpage = 5,
    Ecosia = 6,
    Other = 7,
}

/// `kUpdateInterval`.
const K_UPDATE_INTERVAL: TimeDelta = TimeDelta::days(1);
/// `kUsageBuckets`.
const K_USAGE_BUCKETS: [i32; 3] = [10, 30, 40];

/// يقابل `NewTabMetrics`.
pub struct NewTabMetrics {
    clock: ClockHandle,
    histogram: HistogramHandle,
    timer: TimerHandle,
    is_android: bool,
    usage_storage: Box<dyn WeeklyStorageBoundary>,
}

impl NewTabMetrics {
    /// يقابل المنشئ ثم `ReportCounts()`.
    pub fn new(
        clock: ClockHandle,
        histogram: HistogramHandle,
        timer: TimerHandle,
        is_android: bool,
        usage_storage: Box<dyn WeeklyStorageBoundary>,
    ) -> Self {
        let mut metrics = NewTabMetrics {
            clock,
            histogram,
            timer,
            is_android,
            usage_storage,
        };
        metrics.report_counts();
        metrics
    }

    /// يقابل `RegisterPrefs(registry)`.
    pub fn register_prefs(registry: &mut dyn PrefRegistrySimple) {
        registry.register_list_pref(K_MISC_METRICS_NTP_WIDGET_USAGE_STORAGE);
    }

    /// يقابل `ReportNTPSearchDefaultEngine(prepopulate_id)`
    /// بفروع `switch` بترتيب الأصل.
    pub fn report_ntp_search_default_engine(&self, prepopulate_id: Option<i64>) {
        let Some(prepopulate_id) = prepopulate_id else {
            self.histogram.borrow_mut().uma_histogram_exact_linear(
                K_NTP_SEARCH_ENGINE_HISTOGRAM_NAME,
                i32::MAX - 1,
                8,
            );
            return;
        };

        let search_engine = if prepopulate_id == PREPOPULATED_ENGINE_ID_DUCKDUCKGO
            || prepopulate_id == prepopulated_engine_id_duckduckgo_de(self.is_android)
            || prepopulate_id == prepopulated_engine_id_duckduckgo_au_nz_ie(self.is_android)
        {
            NtpSearchEngine::Ddg
        } else if prepopulate_id == prepopulated_engine_id_brave(self.is_android) {
            NtpSearchEngine::Brave
        } else if prepopulate_id == PREPOPULATED_ENGINE_ID_BING {
            NtpSearchEngine::Bing
        } else if prepopulate_id == prepopulated_engine_id_qwant(self.is_android) {
            NtpSearchEngine::Qwant
        } else if prepopulate_id == prepopulated_engine_id_startpage(self.is_android) {
            NtpSearchEngine::Startpage
        } else if prepopulate_id == PREPOPULATED_ENGINE_ID_ECOSIA {
            NtpSearchEngine::Ecosia
        } else if prepopulate_id == PREPOPULATED_ENGINE_ID_GOOGLE {
            NtpSearchEngine::Google
        } else {
            NtpSearchEngine::Other
        };

        // UMA_HISTOGRAM_ENUMERATION بحد kMaxValue + 1 = 8.
        self.histogram.borrow_mut().uma_histogram_enumeration(
            K_NTP_SEARCH_ENGINE_HISTOGRAM_NAME,
            search_engine as i32,
            8,
        );
    }

    /// يقابل `ReportNTPSearchUsage(prepopulate_id)`.
    pub fn report_ntp_search_usage(&mut self, prepopulate_id: i64) {
        if prepopulate_id == PREPOPULATED_ENGINE_ID_GOOGLE {
            self.histogram
                .borrow_mut()
                .uma_histogram_boolean(K_NTP_GOOGLE_WIDGET_USAGE_HISTOGRAM_NAME, true);
        }
        self.usage_storage.add_delta(1);
        self.report_counts();
    }

    /// يقابل `ReportCounts()`؛ عامة لأن تنفيذ المؤقّت
    /// حدّ ربط والاختبارات تستدعيها كما يطلقها المؤقّت
    /// اليومي.
    pub fn report_counts(&mut self) {
        let usage_count = self.usage_storage.get_weekly_sum() as i32;
        if usage_count > 0 {
            bucket::record_to_histogram_bucket(
                &mut *self.histogram.borrow_mut(),
                K_NTP_SEARCH_USAGE_HISTOGRAM_NAME,
                &K_USAGE_BUCKETS,
                usage_count,
            );
        }
        self.timer
            .borrow_mut()
            .start_at(self.clock.now() + K_UPDATE_INTERVAL);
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

    // يقابل NewTabMetricsTest.
    struct Fixture {
        clock: FakeClock,
        tester: Rc<RefCell<HistogramTester>>,
        metrics: NewTabMetrics,
    }

    impl Fixture {
        fn new() -> Self {
            let clock = FakeClock::new(Time::from_micros_since_unix_epoch(1_700_000_000_000_000));
            let pref_service = Rc::new(RefCell::new(TestingPrefService::new()));
            NewTabMetrics::register_prefs(&mut *pref_service.borrow_mut());
            let tester = Rc::new(RefCell::new(HistogramTester::new()));
            let clock_handle: ClockHandle = Rc::new(clock.clone());
            let metrics = NewTabMetrics::new(
                clock_handle.clone(),
                tester.clone() as HistogramHandle,
                Rc::new(RefCell::new(FakeWallClockTimer::new())) as TimerHandle,
                false,
                Box::new(FakeWeeklyStorage::new(
                    clock_handle,
                    K_MISC_METRICS_NTP_WIDGET_USAGE_STORAGE,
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
                self.metrics.report_counts();
            }
        }
    }

    // انعكاس ReportNTPSearchDefaultEngine.
    #[test]
    fn report_ntp_search_default_engine() {
        let f = Fixture::new();
        f.metrics
            .report_ntp_search_default_engine(Some(prepopulated_engine_id_brave(false)));
        f.tester
            .borrow()
            .expect_unique_sample(K_NTP_SEARCH_ENGINE_HISTOGRAM_NAME, 0, 1);

        f.metrics.report_ntp_search_default_engine(None);
        f.tester
            .borrow()
            .expect_bucket_count(K_NTP_SEARCH_ENGINE_HISTOGRAM_NAME, i32::MAX - 1, 1);

        f.metrics
            .report_ntp_search_default_engine(Some(PREPOPULATED_ENGINE_ID_DUCKDUCKGO));
        f.tester
            .borrow()
            .expect_bucket_count(K_NTP_SEARCH_ENGINE_HISTOGRAM_NAME, 2, 1);
        f.tester
            .borrow()
            .expect_total_count(K_NTP_SEARCH_ENGINE_HISTOGRAM_NAME, 3);
    }

    // انعكاس ReportNTPSearchUsage.
    #[test]
    fn report_ntp_search_usage() {
        let mut f = Fixture::new();
        for _ in 0..10 {
            f.metrics
                .report_ntp_search_usage(prepopulated_engine_id_brave(false));
        }
        f.tester
            .borrow()
            .expect_unique_sample(K_NTP_SEARCH_USAGE_HISTOGRAM_NAME, 0, 10);
        f.tester
            .borrow()
            .expect_total_count(K_NTP_SEARCH_USAGE_HISTOGRAM_NAME, 10);

        for _ in 0..5 {
            f.metrics
                .report_ntp_search_usage(prepopulated_engine_id_brave(false));
        }
        f.tester
            .borrow()
            .expect_bucket_count(K_NTP_SEARCH_USAGE_HISTOGRAM_NAME, 1, 5);
        f.tester
            .borrow()
            .expect_total_count(K_NTP_SEARCH_USAGE_HISTOGRAM_NAME, 15);

        f.fast_forward_days(7);
        f.tester
            .borrow()
            .expect_bucket_count(K_NTP_SEARCH_USAGE_HISTOGRAM_NAME, 1, 11);
        f.tester
            .borrow()
            .expect_total_count(K_NTP_SEARCH_USAGE_HISTOGRAM_NAME, 21);

        f.fast_forward_days(7);
        f.tester
            .borrow()
            .expect_total_count(K_NTP_SEARCH_USAGE_HISTOGRAM_NAME, 21);
    }

    // انعكاس ReportGoogleNTPSearchUsage.
    #[test]
    fn report_google_ntp_search_usage() {
        let mut f = Fixture::new();
        f.metrics
            .report_ntp_search_usage(prepopulated_engine_id_brave(false));
        f.tester
            .borrow()
            .expect_total_count(K_NTP_GOOGLE_WIDGET_USAGE_HISTOGRAM_NAME, 0);
        f.metrics
            .report_ntp_search_usage(PREPOPULATED_ENGINE_ID_GOOGLE);
        f.tester
            .borrow()
            .expect_unique_sample(K_NTP_GOOGLE_WIDGET_USAGE_HISTOGRAM_NAME, 1, 1);
    }
}
