// Copyright (c) 2026 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! مقاييس تجريد بيانات الصور الوصفية — ترجمة حرفية إلى
//! Rust من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1):
//! `components/misc_metrics/image_metadata_stripper_metrics.{h,cc}`
//! و`image_metadata_stripper_metrics_test_util.{h,cc}`
//! بترتيب الأصل وفروعه، وانعكاس
//! `image_metadata_stripper_metrics_unittest.cc` بحالاته
//! الإحدى عشرة بنفس البيانات والتوقعات والترتيب.
//! `StrippingClient` من
//! `components/image_metadata_stripper/common/stripping_client.h`
//! بقيمه الثلاث. وفق SPEC-AR.md بنود 13–20.
//!
//! ## بنود 19/20 — الإيقاف
//! `CHECK(local_state_)` في المنشئ و`CHECK(count_key)`
//! بعد `switch (client)`: الأول غيابه مستحيل بعقد
//! المنشئ، والثاني لا يبقى `nullptr` إلا لقيمة تعداد
//! خارج الثلاث (cast غير صالح في C++)؛ هنا `None` وقيمة
//! خام خارج الثلاث إيقاف فوري كامل `panic!` كما الأصل،
//! مختبران `should_panic` أسفل الملف. عدّ صفر أو نافذة
//! لم تنته أخطاء عادية كما الأصل بلا إيقاف.

use crate::bounds::{
    ClockHandle, HistogramHandle, PrefHandle, PrefRegistrySimple, Time, TimeDelta, TimerHandle,
    Value,
};
use crate::bucket;

// This helps in respecting the 7 day boundary from the
// last time the metrics was recorded. Metrics are
// recorded from inside the browser process which keeps
// track of a weekly timer in-memory. So, if the process
// dies and restarted again within the week mark, we
// wouldn't want to emit the histogram again. So, keeping
// this last track timer helps to keep that window tight
// across process restarts. See
// image_metadata_stripper_metrics.cc for implementation
// details.
/// `kLastRecordedTimePref`.
pub const K_LAST_RECORDED_TIME_PREF: &str = "brave.image_metadata_stripper.last_recorded_time";

// This is the main pref key mapping to a dictionary in
// the local state which will keep track of all actual
// the counts.
// "brave.image_metadata_stripper.metric_counts" : {
//   "fbmd": {
//     "download_stripped": value,
//     "upload_stripped": value,
//   },
// }
/// `kRootPrefKey`.
pub const K_ROOT_PREF_KEY: &str = "brave.image_metadata_stripper.metric_counts";

// Nested under |kRootPrefKey| for FBMD stripping counts.
/// `kFbmdPrefKey`.
pub const K_FBMD_PREF_KEY: &str = "fbmd";
/// `kDownloadStrippedPrefKey`.
pub const K_DOWNLOAD_STRIPPED_PREF_KEY: &str = "download_stripped";
/// `kUploadStrippedPrefKey`.
pub const K_UPLOAD_STRIPPED_PREF_KEY: &str = "upload_stripped";

// Histogram goes here. Keep them in sync with
// components/p3a/metric_names.h.
/// `kDownloadFBMDCountStrippedHistogramName`.
pub const K_DOWNLOAD_FBMD_COUNT_STRIPPED_HISTOGRAM_NAME: &str =
    "Brave.Shields.DownloadFBMDStripped";
/// `kUploadFBMDCountStrippedHistogramName`.
pub const K_UPLOAD_FBMD_COUNT_STRIPPED_HISTOGRAM_NAME: &str = "Brave.Shields.UploadFBMDStripped";

/// `kReportInterval`.
const K_REPORT_INTERVAL: TimeDelta = TimeDelta::days(7);

// 1-5, 6-10, 11-20, 21-30, 31+
/// `kCountBuckets`.
const K_COUNT_BUCKETS: [i32; 4] = [5, 10, 20, 30];

/// Maps a count stored in local state to the histogram it
/// is reported under. يقابل `HistogramDetails`.
struct HistogramDetails {
    histogram_name: &'static str,
    count_key: &'static str,
}

/// `kHistogramsToReport` بترتيب الأصل.
const K_HISTOGRAMS_TO_REPORT: [HistogramDetails; 2] = [
    HistogramDetails {
        histogram_name: K_DOWNLOAD_FBMD_COUNT_STRIPPED_HISTOGRAM_NAME,
        count_key: K_DOWNLOAD_STRIPPED_PREF_KEY,
    },
    HistogramDetails {
        histogram_name: K_UPLOAD_FBMD_COUNT_STRIPPED_HISTOGRAM_NAME,
        count_key: K_UPLOAD_STRIPPED_PREF_KEY,
    },
];

/// يقابل `image_metadata_stripper::StrippingClient`
/// بقيمه وترتيبه.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StrippingClient {
    /// Download flow. `kDownloadManager`.
    DownloadManager,
    /// Upload flow. `kFileSelect`.
    FileSelect,
    /// Files dropped onto a page. `kDragDrop`.
    DragDrop,
}

impl StrippingClient {
    /// تحويل قيمة التعداد الخام كما تصل من حد الربط؛
    /// قيمة خارج الثلاث تترك `count_key` فارغًا في
    /// `switch` الأصل فيطلق `CHECK(count_key)` — إيقاف
    /// فوري كما الأصل (بندا 19/20).
    pub fn from_raw(value: i32) -> Self {
        match value {
            0 => StrippingClient::DownloadManager,
            1 => StrippingClient::FileSelect,
            2 => StrippingClient::DragDrop,
            _ => panic!("CHECK failed: count_key"),
        }
    }
}

/// Collects the FBMD metadata stripping counts and
/// reports them to P3A once a week. Owned by the browser
/// (e.g. ProcessMiscMetrics) and created on the UI
/// thread. يقابل `ImageMetadataStripperMetrics`.
pub struct ImageMetadataStripperMetrics {
    timer: TimerHandle,
    clock: ClockHandle,
    histogram: HistogramHandle,
    local_state: PrefHandle,
}

impl ImageMetadataStripperMetrics {
    /// Schedules the first P3A report. Does not emit on a
    /// first-ever registration. يقابل المنشئ:
    /// `CHECK(local_state_)` ثم `MaybeReport()`.
    pub fn new(
        local_state: Option<PrefHandle>,
        clock: ClockHandle,
        histogram: HistogramHandle,
        timer: TimerHandle,
    ) -> Self {
        let local_state = match local_state {
            Some(local_state) => local_state,
            // CHECK(local_state_) — بندا 19/20.
            None => panic!("CHECK failed: local_state_"),
        };
        let metrics = ImageMetadataStripperMetrics {
            timer,
            clock,
            histogram,
            local_state,
        };
        metrics.maybe_report();
        metrics
    }

    /// Registers the various prefs to store the histogram
    /// count. يقابل `RegisterPrefs(registry)` بترتيب
    /// الأصل.
    pub fn register_prefs(registry: &mut dyn PrefRegistrySimple) {
        registry.register_dictionary_pref(K_ROOT_PREF_KEY);
        registry.register_time_pref(K_LAST_RECORDED_TIME_PREF, Time::NULL);
    }

    /// Records that an image carrying the FBMD marker was
    /// seen. |client| selects the download or the upload
    /// flow. Must be called on the sequence that owns this
    /// reporter (the UI thread). يقابل `RecordFbmd(client)`.
    pub fn record_fbmd(&self, client: StrippingClient) {
        let count_key = match client {
            StrippingClient::DownloadManager => K_DOWNLOAD_STRIPPED_PREF_KEY,
            StrippingClient::FileSelect | StrippingClient::DragDrop => K_UPLOAD_STRIPPED_PREF_KEY,
        };
        // CHECK(count_key) في الأصل؛ هنا المطابقة شاملة
        // فلا قيمة فارغة ممكنة، والقيمة الخام الخارجة
        // تُوقف في `StrippingClient::from_raw`.

        let mut local_state = self.local_state.borrow_mut();
        let mut root = local_state.get_dict(K_ROOT_PREF_KEY);
        root.ensure_dict_with(K_FBMD_PREF_KEY, |fbmd| {
            let next = fbmd.find_int(count_key).unwrap_or(0) + 1;
            fbmd.set(count_key, Value::Int(next));
        });
        local_state.set_dict(K_ROOT_PREF_KEY, root);
    }

    /// Reports histograms iff their corresponding count
    /// recorded in the last week was non zero. This also
    /// schedules the next report. يقابل `MaybeReport()`
    /// بفروعه بترتيب الأصل؛ عامة لأن تنفيذ المؤقّت حدّ
    /// ربط والاختبارات تستدعيها كما يطلقها المؤقّت.
    pub fn maybe_report(&self) {
        let now = self.clock.now();
        let last_recorded_time = self
            .local_state
            .borrow()
            .get_time(K_LAST_RECORDED_TIME_PREF);

        // A last recorded time in the future (e.g. the
        // clock was moved back) is treated as an expired
        // window, otherwise reporting would stall until
        // the clock catches up.
        let within_last_report_window = !last_recorded_time.is_null()
            && last_recorded_time <= now
            && now - last_recorded_time < K_REPORT_INTERVAL;

        // We are still in the previous window, so wait for
        // it to end. The window start must not be moved,
        // otherwise every restart would push the report
        // further out.
        if within_last_report_window {
            self.timer
                .borrow_mut()
                .start_at(last_recorded_time + K_REPORT_INTERVAL);
            return;
        }

        self.local_state
            .borrow_mut()
            .set_time(K_LAST_RECORDED_TIME_PREF, now);
        self.timer.borrow_mut().start_at(now + K_REPORT_INTERVAL);

        // First run would not have any data to emit.
        if last_recorded_time.is_null() {
            return;
        }

        let root = self.local_state.borrow().get_dict(K_ROOT_PREF_KEY);
        let Some(fbmd) = root.find_dict(K_FBMD_PREF_KEY) else {
            self.local_state.borrow_mut().clear_pref(K_ROOT_PREF_KEY);
            return;
        };
        for details in &K_HISTOGRAMS_TO_REPORT {
            let count = fbmd.find_int(details.count_key).unwrap_or(0);
            if count > 0 {
                bucket::record_to_histogram_bucket(
                    &mut *self.histogram.borrow_mut(),
                    details.histogram_name,
                    &K_COUNT_BUCKETS,
                    count,
                );
            }
        }
        self.local_state.borrow_mut().clear_pref(K_ROOT_PREF_KEY);
    }
}

/// Reads an FBMD stripped count recorded in |local_state|
/// for |count_key| (kDownloadStrippedPrefKey or
/// kUploadStrippedPrefKey). Returns 0 when nothing has
/// been recorded for that key yet. يقابل
/// `GetFbmdStrippedCountInLocalState` من
/// `image_metadata_stripper_metrics_test_util.cc`.
pub fn get_fbmd_stripped_count_in_local_state(
    local_state: &dyn crate::bounds::PrefService,
    count_key: &str,
) -> i32 {
    let root = local_state.get_dict(K_ROOT_PREF_KEY);
    let Some(fbmd) = root.find_dict(K_FBMD_PREF_KEY) else {
        return 0;
    };
    fbmd.find_int(count_key).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bounds::{
        Clock, FakeClock, FakeWallClockTimer, HistogramTester, PrefService, TestingPrefService,
    };
    use std::cell::RefCell;
    use std::rc::Rc;

    // يقابل ImageMetadataStripperMetricsTest.
    struct Fixture {
        clock: FakeClock,
        pref_service: Rc<RefCell<TestingPrefService>>,
        tester: Rc<RefCell<HistogramTester>>,
        reporter: ImageMetadataStripperMetrics,
    }

    impl Fixture {
        fn new() -> Self {
            let clock = FakeClock::new(Time::from_micros_since_unix_epoch(1_700_000_000_000_000));
            let pref_service = Rc::new(RefCell::new(TestingPrefService::new()));
            ImageMetadataStripperMetrics::register_prefs(&mut *pref_service.borrow_mut());
            let tester = Rc::new(RefCell::new(HistogramTester::new()));
            let reporter = Self::create_reporter(&clock, &pref_service, &tester);
            Fixture {
                clock,
                pref_service,
                tester,
                reporter,
            }
        }

        fn create_reporter(
            clock: &FakeClock,
            pref_service: &Rc<RefCell<TestingPrefService>>,
            tester: &Rc<RefCell<HistogramTester>>,
        ) -> ImageMetadataStripperMetrics {
            ImageMetadataStripperMetrics::new(
                Some(pref_service.clone() as PrefHandle),
                Rc::new(clock.clone()) as ClockHandle,
                tester.clone() as HistogramHandle,
                Rc::new(RefCell::new(FakeWallClockTimer::new())) as TimerHandle,
            )
        }

        fn recreate_reporter(&mut self) {
            self.reporter = Self::create_reporter(&self.clock, &self.pref_service, &self.tester);
        }

        fn record_fbmd(&self, client: StrippingClient) {
            self.reporter.record_fbmd(client);
        }

        /// تقدم أيام مع إطلاق MaybeReport عند نهاية كل
        /// نافذة أسبوعية كما مؤقّت الأصل: خطوات يومية
        /// واستدعاء عند كل يوم سابع من آخر إطلاق فعلي
        /// يطابق عدّات الأصل لأن MaybeReport داخل النافذة
        /// لا يفعل شيئًا سوى إعادة الجدولة.
        fn fast_forward_days(&mut self, days: i64) {
            for _ in 0..days {
                self.clock.advance(TimeDelta::days(1));
                self.reporter.maybe_report();
            }
        }

        fn expect_no_samples(&self) {
            self.tester
                .borrow()
                .expect_total_count(K_DOWNLOAD_FBMD_COUNT_STRIPPED_HISTOGRAM_NAME, 0);
            self.tester
                .borrow()
                .expect_total_count(K_UPLOAD_FBMD_COUNT_STRIPPED_HISTOGRAM_NAME, 0);
        }
    }

    // انعكاس DoesNotReportOnConstruction.
    #[test]
    fn does_not_report_on_construction() {
        let f = Fixture::new();
        f.expect_no_samples();
    }

    // انعكاس DoesNotReportUntilInterval.
    #[test]
    fn does_not_report_until_interval() {
        let mut f = Fixture::new();
        f.record_fbmd(StrippingClient::DownloadManager);
        f.record_fbmd(StrippingClient::FileSelect);
        f.fast_forward_days(6);
        f.expect_no_samples();
    }

    // انعكاس DoesNotRereportOnRestartWithinInterval.
    #[test]
    fn does_not_rereport_on_restart_within_interval() {
        let mut f = Fixture::new();
        f.record_fbmd(StrippingClient::DownloadManager);
        f.recreate_reporter();
        f.expect_no_samples();
    }

    // انعكاس CheckWeeklyMetricsRecordedForTwoConsecutiveWeek.
    #[test]
    fn check_weekly_metrics_recorded_for_two_consecutive_week() {
        let mut f = Fixture::new();
        f.record_fbmd(StrippingClient::DownloadManager);
        f.fast_forward_days(6);

        f.recreate_reporter();
        f.expect_no_samples();

        f.fast_forward_days(1);
        f.tester
            .borrow()
            .expect_total_count(K_DOWNLOAD_FBMD_COUNT_STRIPPED_HISTOGRAM_NAME, 1);

        f.record_fbmd(StrippingClient::DownloadManager);
        f.fast_forward_days(7);
        f.tester
            .borrow()
            .expect_total_count(K_DOWNLOAD_FBMD_COUNT_STRIPPED_HISTOGRAM_NAME, 2);
    }

    // انعكاس ClockMovedBackStartsNewWindow.
    #[test]
    fn clock_moved_back_starts_new_window() {
        let mut f = Fixture::new();
        f.record_fbmd(StrippingClient::DownloadManager);

        let future = f.clock.now() + TimeDelta::days(30);
        f.pref_service
            .borrow_mut()
            .set_time(K_LAST_RECORDED_TIME_PREF, future);
        f.recreate_reporter();

        f.tester
            .borrow()
            .expect_total_count(K_DOWNLOAD_FBMD_COUNT_STRIPPED_HISTOGRAM_NAME, 1);
        assert_eq!(
            f.pref_service.borrow().get_time(K_LAST_RECORDED_TIME_PREF),
            f.clock.now()
        );
        assert!(f.pref_service.borrow().get_dict(K_ROOT_PREF_KEY).is_empty());

        f.record_fbmd(StrippingClient::DownloadManager);
        f.fast_forward_days(6);
        f.tester
            .borrow()
            .expect_total_count(K_DOWNLOAD_FBMD_COUNT_STRIPPED_HISTOGRAM_NAME, 1);
        f.fast_forward_days(1);
        f.tester
            .borrow()
            .expect_total_count(K_DOWNLOAD_FBMD_COUNT_STRIPPED_HISTOGRAM_NAME, 2);
    }

    // انعكاس ReportsDownloadCount.
    #[test]
    fn reports_download_count() {
        let mut f = Fixture::new();
        f.record_fbmd(StrippingClient::DownloadManager);
        f.fast_forward_days(7);
        f.tester
            .borrow()
            .expect_bucket_count(K_DOWNLOAD_FBMD_COUNT_STRIPPED_HISTOGRAM_NAME, 0, 1);
        f.tester
            .borrow()
            .expect_total_count(K_UPLOAD_FBMD_COUNT_STRIPPED_HISTOGRAM_NAME, 0);
    }

    // انعكاس ReportsUploadCountFromFileSelectFlow.
    #[test]
    fn reports_upload_count_from_file_select_flow() {
        let mut f = Fixture::new();
        f.record_fbmd(StrippingClient::FileSelect);
        f.fast_forward_days(7);
        f.tester
            .borrow()
            .expect_bucket_count(K_UPLOAD_FBMD_COUNT_STRIPPED_HISTOGRAM_NAME, 0, 1);
        f.tester
            .borrow()
            .expect_total_count(K_DOWNLOAD_FBMD_COUNT_STRIPPED_HISTOGRAM_NAME, 0);
    }

    // انعكاس ReportsUploadCountFromDragAndDropFlow.
    #[test]
    fn reports_upload_count_from_drag_and_drop_flow() {
        let mut f = Fixture::new();
        f.record_fbmd(StrippingClient::DragDrop);
        f.fast_forward_days(7);
        f.tester
            .borrow()
            .expect_bucket_count(K_UPLOAD_FBMD_COUNT_STRIPPED_HISTOGRAM_NAME, 0, 1);
        f.tester
            .borrow()
            .expect_total_count(K_DOWNLOAD_FBMD_COUNT_STRIPPED_HISTOGRAM_NAME, 0);
    }

    // انعكاس BucketsCounts.
    #[test]
    fn buckets_counts() {
        let mut f = Fixture::new();
        // Buckets: 1-5, 6-10, 11-20, 21-30, 31+
        let counts_per_window = [1, 6, 11, 21, 31];
        for (bucket, count) in counts_per_window.iter().enumerate() {
            for _ in 0..*count {
                f.record_fbmd(StrippingClient::DownloadManager);
            }
            f.fast_forward_days(7);
            f.tester.borrow().expect_bucket_count(
                K_DOWNLOAD_FBMD_COUNT_STRIPPED_HISTOGRAM_NAME,
                bucket as i32,
                1,
            );
        }
        f.tester.borrow().expect_total_count(
            K_DOWNLOAD_FBMD_COUNT_STRIPPED_HISTOGRAM_NAME,
            counts_per_window.len(),
        );
    }

    // انعكاس StoresCountsInFbmdDict.
    #[test]
    fn stores_counts_in_fbmd_dict() {
        let f = Fixture::new();
        f.record_fbmd(StrippingClient::DownloadManager);
        f.record_fbmd(StrippingClient::DownloadManager);
        f.record_fbmd(StrippingClient::FileSelect);

        let root = f.pref_service.borrow().get_dict(K_ROOT_PREF_KEY);
        let fbmd = root.find_dict(K_FBMD_PREF_KEY).expect("fbmd dict");
        assert_eq!(fbmd.find_int(K_DOWNLOAD_STRIPPED_PREF_KEY), Some(2));
        assert_eq!(fbmd.find_int(K_UPLOAD_STRIPPED_PREF_KEY), Some(1));
        // أداة الاختبار المترجمة من test_util.
        assert_eq!(
            get_fbmd_stripped_count_in_local_state(
                &*f.pref_service.borrow(),
                K_DOWNLOAD_STRIPPED_PREF_KEY
            ),
            2
        );
    }

    // انعكاس ClearsCountsAfterReporting.
    #[test]
    fn clears_counts_after_reporting() {
        let mut f = Fixture::new();
        f.record_fbmd(StrippingClient::DownloadManager);
        f.fast_forward_days(7);
        f.tester
            .borrow()
            .expect_bucket_count(K_DOWNLOAD_FBMD_COUNT_STRIPPED_HISTOGRAM_NAME, 0, 1);
        assert!(f.pref_service.borrow().get_dict(K_ROOT_PREF_KEY).is_empty());

        f.fast_forward_days(7);
        f.tester
            .borrow()
            .expect_total_count(K_DOWNLOAD_FBMD_COUNT_STRIPPED_HISTOGRAM_NAME, 1);
    }

    /// بندا 19/20: `CHECK(local_state_)` إيقاف فوري كما
    /// الأصل.
    #[test]
    #[should_panic(expected = "CHECK failed: local_state_")]
    fn null_local_state_panics() {
        let clock = FakeClock::new(Time::from_micros_since_unix_epoch(1_700_000_000_000_000));
        let tester = Rc::new(RefCell::new(HistogramTester::new()));
        let _metrics = ImageMetadataStripperMetrics::new(
            None,
            Rc::new(clock) as ClockHandle,
            tester as HistogramHandle,
            Rc::new(RefCell::new(FakeWallClockTimer::new())) as TimerHandle,
        );
    }

    /// بندا 19/20: `CHECK(count_key)` لقيمة تعداد خارج
    /// الثلاث إيقاف فوري كما الأصل.
    #[test]
    #[should_panic(expected = "CHECK failed: count_key")]
    fn invalid_stripping_client_panics() {
        let _client = StrippingClient::from_raw(3);
    }
}
