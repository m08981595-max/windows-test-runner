// Copyright (c) 2026 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! `SerpMetrics` — ترجمة حرفية إلى Rust من brave-core
//! (MPL 2.0)، commit `94b90e57081f23ad4fed2e803cd5f06a5708a85b`
//! (1.104.1)، الملفان:
//! - `components/serp_metrics/serp_metrics.h:20-85`
//! - `components/serp_metrics/serp_metrics.cc:23-195`
//!
//! `PrefService` و`base::Time` حدود في `bounds`؛ قيمة
//! `FeatureList::IsEnabled(kSerpMetricsFeature)` و
//! `kSerpMetricsTimePeriodInDays.Get()` تصلان كمدخلين عند موضع
//! القرار (ربط FeatureList لم يُترجم، عيب SERP-05) بدل قراءة
//! عالمية. مواضع الإيقاف الفوري السبعة في هذا الملف (CHECK في
//! `.cc:109,115,118,126,129,159,162`) بـ`assert!` كما SPEC
//! بندا 19/20، ولكل موضع اختبار `should_panic`؛ لا
//! DCHECK/NOTREACHED في أصله.

use std::cell::RefCell;
use std::rc::Rc;

use crate::bounds::{days, milliseconds, PrefService, Time};
use crate::pref_names;
use crate::serp_metric_type::SerpMetricType;
use crate::serp_metrics_migration::get_migration_stale_boundary_from_last_check_ymd;
use crate::time_period_storage::serp_metrics_time_period_storage::SerpMetricsTimePeriodStorage;
use crate::time_period_storage::serp_metrics_time_period_store_factory::SerpMetricsTimePeriodStoreFactory;

/// `struct TimePeriodStorageInfo` (`serp_metrics.cc:27-30`).
struct TimePeriodStorageInfo {
    serp_metric_type: SerpMetricType,
    pref_key: &'static str,
}

/// `kTimePeriodStorages` (`serp_metrics.cc:32-39`) بنفس الترتيب.
const K_TIME_PERIOD_STORAGES: [TimePeriodStorageInfo; 3] = [
    TimePeriodStorageInfo {
        serp_metric_type: SerpMetricType::Brave,
        pref_key: "brave_search_engine",
    },
    TimePeriodStorageInfo {
        serp_metric_type: SerpMetricType::Google,
        pref_key: "google_search_engine",
    },
    TimePeriodStorageInfo {
        serp_metric_type: SerpMetricType::Other,
        pref_key: "other_search_engine",
    },
];

/// `BuildTimePeriodStorages` (`serp_metrics.cc:41-56`).
/// `time_period_in_days` يقابل
/// `kSerpMetricsTimePeriodInDays.Get()` عند حد الربط.
/// `base::flat_map` في الأصل مرتبة بنوع المقياس، وترتيب
/// `kTimePeriodStorages` نفسه (Brave, Google, Other) هو ترتيب
/// التمييزات، فالقائمة هنا بنفس الترتيب.
fn build_time_period_storages(
    time_period_store_factory: &dyn SerpMetricsTimePeriodStoreFactory,
    time_period_in_days: usize,
) -> Vec<(SerpMetricType, SerpMetricsTimePeriodStorage)> {
    let mut time_period_storages = Vec::new();
    for info in &K_TIME_PERIOD_STORAGES {
        let time_period_store = time_period_store_factory.build(info.pref_key);
        time_period_storages.push((
            info.serp_metric_type,
            SerpMetricsTimePeriodStorage::new(Some(time_period_store), time_period_in_days),
        ));
    }
    time_period_storages
}

/// `GetStartOfYesterday` (`serp_metrics.cc:61-63`): Returns the
/// start of yesterday in UTC (midnight beginning the previous UTC
/// calendar day). UTC days are always exactly 24 hours, so no DST
/// correction is needed.
fn get_start_of_yesterday(now: Time) -> Time {
    now.utc_midnight() - days(1)
}

/// `GetEndOfYesterday` (`serp_metrics.cc:69-71`): Returns the end
/// of yesterday in UTC, defined as the final millisecond before
/// today's UTC midnight. Subtracting one millisecond ensures the
/// yesterday time range is inclusive of all events on that day
/// without spilling into today.
fn get_end_of_yesterday(now: Time) -> Time {
    now.utc_midnight() - milliseconds(1)
}

/// `GetEndOfStalePeriod` (`serp_metrics.cc:76-78`): Returns the
/// end of the stale period in UTC, defined as the final
/// millisecond before the start of yesterday. This establishes a
/// clear boundary between stale metrics and yesterday's metrics
/// without overlap.
fn get_end_of_stale_period(now: Time) -> Time {
    get_start_of_yesterday(now) - milliseconds(1)
}

/// `GetYesterdaySumAfterLastCheckedCutoff`
/// (`serp_metrics.cc:85-99`): Returns the sum of metrics recorded
/// during yesterday (UTC) that have not already been reported.
/// The later of the start of yesterday and the start of the stale
/// period is used as the cutoff to avoid double-counting
/// previously reported metrics. If the resulting time range does
/// not include any portion of yesterday, the function returns 0.
fn get_yesterday_sum_after_last_checked_cutoff(
    time_period_storage: &SerpMetricsTimePeriodStorage,
    start_of_yesterday: Time,
    end_of_yesterday: Time,
    start_of_stale_period: Time,
) -> usize {
    let start_time = if !start_of_stale_period.is_null() {
        std::cmp::max(start_of_yesterday, start_of_stale_period)
    } else {
        start_of_yesterday
    };
    if start_time > end_of_yesterday {
        return 0;
    }
    time_period_storage.get_count_for_time_range(start_time, end_of_yesterday) as usize
}

/// `SerpMetrics` records and aggregates search engine usage
/// counts.
///
/// Counts are exposed for two reporting windows, based on a
/// stale-period cutoff (derived from `kLastReportedAt` by
/// default, or from an explicit `last_reported_at` parameter when
/// provided):
///  - Yesterday: searches from the most recent completed calendar
///    day (00:00:00 to 23:59:59 UTC), adjusted so that searches
///    already covered by the cutoff are not re-counted.
///  - Stale period: searches older than yesterday (but still
///    within the `TimePeriodStorage` retention window) and not
///    yet covered by the cutoff.
///
/// (`serp_metrics.h:25-83`)
pub struct SerpMetrics {
    local_state: Rc<RefCell<dyn PrefService>>,
    time_period_storages: Vec<(SerpMetricType, SerpMetricsTimePeriodStorage)>,
}

impl SerpMetrics {
    /// `SerpMetrics(PrefService* local_state, const
    /// SerpMetricsTimePeriodStoreFactory& time_period_store_factory)`
    /// (`serp_metrics.cc:103-110`). `feature_enabled` يقابل
    /// `base::FeatureList::IsEnabled(kSerpMetricsFeature)` و
    /// `time_period_in_days` يقابل
    /// `kSerpMetricsTimePeriodInDays.Get()` عند حد الربط.
    pub fn new(
        local_state: Rc<RefCell<dyn PrefService>>,
        time_period_store_factory: &dyn SerpMetricsTimePeriodStoreFactory,
        feature_enabled: bool,
        time_period_in_days: usize,
    ) -> SerpMetrics {
        let serp_metrics = SerpMetrics {
            local_state,
            time_period_storages: build_time_period_storages(
                time_period_store_factory,
                time_period_in_days,
            ),
        };
        // CHECK(base::FeatureList::IsEnabled(
        //     serp_metrics::kSerpMetricsFeature)) — `.cc:109`.
        // مستحيل في الاستعمال الصحيح: `SerpMetricsService` لا
        // يبني `SerpMetrics` إلا والـfeature مفعّلة
        // (`serp_metrics_service.cc:19-22`).
        assert!(
            feature_enabled,
            "CHECK(base::FeatureList::IsEnabled(kSerpMetricsFeature))"
        );
        serp_metrics
    }

    /// `RecordSearch(SerpMetricType type)` (`serp_metrics.cc:114-121`).
    pub fn record_search(&mut self, metric_type: SerpMetricType) {
        // CHECK_NE(SerpMetricType::kUndefined, type) — `.cc:115`.
        // مستحيل في الاستعمال الصحيح: المستدعون يمررون نوع
        // محرك مصنّف (Brave/Google/Other) لا kUndefined.
        assert!(
            metric_type != SerpMetricType::Undefined,
            "CHECK_NE(SerpMetricType::kUndefined, type)"
        );

        let storage = self.storage_mut(metric_type);
        storage.add_count(1);
    }

    /// `GetSearchCountForYesterday(type, last_reported_at) const`
    /// (`serp_metrics.h:53-55`, `.cc:123-135`): Returns the count
    /// for yesterday (the most recent completed UTC calendar
    /// day), excluding any portion already covered by the
    /// stale-period cutoff. When `last_reported_at` is provided,
    /// it overrides the default `kLastReportedAt`-based cutoff. A
    /// null `base::Time` means nothing has been reported yet, so
    /// the entire retention period is considered stale.
    pub fn get_search_count_for_yesterday(
        &self,
        metric_type: SerpMetricType,
        last_reported_at: Option<Time>,
    ) -> usize {
        // CHECK_NE(SerpMetricType::kUndefined, type) — `.cc:126`.
        assert!(
            metric_type != SerpMetricType::Undefined,
            "CHECK_NE(SerpMetricType::kUndefined, type)"
        );

        let storage = self.storage(metric_type);
        let now = Time::now();
        get_yesterday_sum_after_last_checked_cutoff(
            storage,
            get_start_of_yesterday(now),
            get_end_of_yesterday(now),
            self.get_start_of_stale_period(last_reported_at),
        )
    }

    /// `GetSearchCountForStalePeriod(last_reported_at) const`
    /// (`serp_metrics.h:60-61`, `.cc:137-150`): Returns the total
    /// search count across all engine types for the stale period
    /// (older than yesterday, within retention, not yet
    /// reported). Uses the same cutoff semantics as
    /// `GetSearchCountForYesterday`.
    pub fn get_search_count_for_stale_period(&self, last_reported_at: Option<Time>) -> usize {
        let now = Time::now();
        let start_of_stale_period = self.get_start_of_stale_period(last_reported_at);
        let end_of_stale_period = get_end_of_stale_period(now);

        let mut count: usize = 0;
        for (_, time_period_storage) in &self.time_period_storages {
            count = count.wrapping_add(
                time_period_storage
                    .get_count_for_time_range(start_of_stale_period, end_of_stale_period)
                    as usize,
            );
        }
        count
    }

    /// `ClearHistory()` (`serp_metrics.cc:152-156`).
    pub fn clear_history(&mut self) {
        for (_, time_period_storage) in &mut self.time_period_storages {
            time_period_storage.clear();
        }
    }

    /// `GetSearchCountForTesting(SerpMetricType type) const`
    /// (`serp_metrics.h:68`, `.cc:158-165`): Test helpers to
    /// return the total search count stored in
    /// `SerpMetricsTimePeriodStorage` without filtering by time
    /// range or staleness.
    pub fn get_search_count_for_testing(&self, metric_type: SerpMetricType) -> usize {
        // CHECK_NE(SerpMetricType::kUndefined, type) — `.cc:159`.
        assert!(
            metric_type != SerpMetricType::Undefined,
            "CHECK_NE(SerpMetricType::kUndefined, type)"
        );

        let storage = self.storage(metric_type);
        storage.get_count() as usize
    }

    /// بحث `time_period_storages_.find(type)` مع
    /// CHECK(iter != cend) في مواضعه الثلاثة
    /// (`.cc:118,129,162`): كل موضع استدعاء في الأصل له CHECKه
    /// الخاص قبل فك المؤشر؛ هنا دالة واحدة تحمل نفس الإيقاف،
    /// واختبارات should_panic الثلاثة تمر بكل مسار عام على حدة.
    /// مستحيل في الاستعمال الصحيح: بعد فحص kUndefined لا تبقى
    /// إلا الأنواع الثلاثة المبنية في kTimePeriodStorages.
    #[allow(clippy::empty_loop)]
    fn storage(&self, metric_type: SerpMetricType) -> &SerpMetricsTimePeriodStorage {
        let found = self
            .time_period_storages
            .iter()
            .find(|(stored_type, _)| *stored_type == metric_type);
        // CHECK(iter != time_period_storages_.cend()) — `.cc:129`
        // و`.cc:162` بحسب المستدعي. الحلقة الفارغة بعدها حشو
        // نوعي لا يُبلغ: assert يوقف التنفيذ كما CHECK.
        assert!(
            found.is_some(),
            "CHECK(iter != time_period_storages_.cend())"
        );
        match found {
            Some((_, storage)) => storage,
            None => loop {},
        }
    }

    #[allow(clippy::empty_loop)]
    fn storage_mut(&mut self, metric_type: SerpMetricType) -> &mut SerpMetricsTimePeriodStorage {
        let position = self
            .time_period_storages
            .iter()
            .position(|(stored_type, _)| *stored_type == metric_type);
        // CHECK(iter != time_period_storages_.cend()) — `.cc:118`
        assert!(
            position.is_some(),
            "CHECK(iter != time_period_storages_.cend())"
        );
        match position {
            Some(index) => match self.time_period_storages.get_mut(index) {
                Some((_, storage)) => storage,
                None => loop {},
            },
            None => loop {},
        }
    }

    /// `GetStartOfStalePeriod(last_reported_at) const`
    /// (`serp_metrics.h:76-77`, `.cc:169-193`): Returns the start
    /// of the stale period in UTC, based on the last day metrics
    /// were reported. Searches recorded since that day have not
    /// yet been reported, so the stale period begins at UTC
    /// midnight of that day. If the last reported date is
    /// unavailable or invalid, an empty time is returned to
    /// indicate that the full retention period should be
    /// considered stale.
    fn get_start_of_stale_period(&self, last_reported_at: Option<Time>) -> Time {
        if let Some(last_reported_at) = last_reported_at {
            // Passed by `SerpMetricsP3A` from
            // `kP3ALastReportedAtDict`. Null means the metric has
            // never been cycled, so the full retention window is
            // stale.
            return if last_reported_at.is_null() {
                Time::NULL
            } else {
                last_reported_at.utc_midnight()
            };
        }

        // `kLastReportedAt` tracks when SERP metrics were last
        // reported, so we can compute how far back metrics should
        // be considered stale.
        let local_state = self.local_state.borrow();
        let pref_last_reported_at = local_state.get_time(pref_names::K_LAST_REPORTED_AT);
        if pref_last_reported_at.is_null() {
            // `kLastReportedAt` was not yet written, so fall back
            // to the daily ping `kLastCheckYMD` pref. Once the
            // ping with UTC base SERP metric is sent,
            // `kLastReportedAt` will be populated and this branch
            // will no longer be taken.
            return get_migration_stale_boundary_from_last_check_ymd(&*local_state);
        }

        // Searches recorded on the day of `kLastReportedAt` have
        // not yet been reported, so the stale period begins at
        // UTC midnight of that day.
        pref_last_reported_at.utc_midnight()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bounds::{
        advance_mock_clock, hours, set_local_timezone, set_mock_now, TestingPrefServiceSimple,
    };
    use crate::serp_metrics_migration::K_LAST_CHECK_YMD;
    use crate::time_period_storage::test_support::{
        FakeSerpMetricsTimePeriodStoreFactory, ScopedTimezoneForTesting, K_TIMEZONES,
    };

    // Day numbering is relative to the start of the test: Day 0
    // is the first day, Day 1 is the next day, and so on. "Today"
    // always refers to the most recent day. Daily usage pings are
    // simulated at specific times to verify which metrics are
    // included or excluded based on `kLastReportedAt`. Usage
    // pings report metrics from yesterday as well as from the
    // stale period.
    //
    // اختبارات الأصل منعكسة بنفس البيانات والترتيب:
    // `serp_metrics_unittest.cc` (42)،
    // `serp_metrics_last_reported_at_pref_migration_unittest.cc`
    // (8)، `serp_metrics_timezone_unittest.cc` (1 × 8 مناطق)،
    // `serp_metrics_travel_unittest.cc` (6). الـfixture يقابل
    // SerpMetricsTest: تسجيل kLastCheckYMD فارغ وkLastReportedAt
    // فارغ، feature مفعّلة بـtime_period_in_days=7، ومصنع fake.
    // ساعة الاختبار تبدأ 2050-01-04 12:35:56 UTC (الأصل ساعة
    // mock نسبية؛ الترقيم اليومي نسبي كما في تعليقه).

    struct Fixture {
        local_state: Rc<RefCell<TestingPrefServiceSimple>>,
        serp_metrics: SerpMetrics,
    }

    impl Fixture {
        fn new() -> Fixture {
            Self::with_period(7)
        }

        fn with_period(time_period_in_days: usize) -> Fixture {
            set_local_timezone("UTC");
            set_mock_now(Time::from_utc_string("2050-01-04 12:35:56"));
            let local_state = Rc::new(RefCell::new(TestingPrefServiceSimple::new()));
            local_state
                .borrow_mut()
                .register_string_pref(K_LAST_CHECK_YMD, "");
            local_state
                .borrow_mut()
                .register_time_pref(pref_names::K_LAST_REPORTED_AT, Time::NULL);
            let prefs: Rc<RefCell<dyn PrefService>> = local_state.clone();
            let serp_metrics = SerpMetrics::new(
                prefs,
                &FakeSerpMetricsTimePeriodStoreFactory::new(),
                true,
                time_period_in_days,
            );
            Fixture {
                local_state,
                serp_metrics,
            }
        }

        fn record(&mut self, metric_type: SerpMetricType, count: usize) {
            for _ in 0..count {
                self.serp_metrics.record_search(metric_type);
            }
        }

        fn yesterday(&self, metric_type: SerpMetricType) -> usize {
            self.serp_metrics
                .get_search_count_for_yesterday(metric_type, None)
        }

        fn stale(&self) -> usize {
            self.serp_metrics.get_search_count_for_stale_period(None)
        }

        fn set_last_reported_at(&self, time: Time) {
            self.local_state
                .borrow_mut()
                .set_time(pref_names::K_LAST_REPORTED_AT, time);
        }

        fn set_last_check_ymd(&self, value: &str) {
            self.local_state
                .borrow_mut()
                .set_string(K_LAST_CHECK_YMD, value);
        }

        // Advances the clock to the start of a brand new day.
        fn advance_clock_to_next_day(&self) {
            advance_mock_clock(days(1));
        }

        // Advances the clock beyond retention, dropping expired
        // metrics.
        fn advance_clock_by_retention_period(&self) {
            advance_mock_clock(days(7));
        }

        fn advance_clock_to_next_utc_midnight(&self) {
            let now = Time::now();
            advance_mock_clock(now.utc_midnight() + days(1) - now);
        }

        // Advances the clock to one millisecond shy of the next
        // UTC midnight.
        fn advance_clock_to_just_before_next_utc_midnight(&self) {
            let now = Time::now();
            advance_mock_clock(now.utc_midnight() + days(1) - milliseconds(1) - now);
        }
    }

    use SerpMetricType::{Brave, Google, Other};

    #[test]
    fn no_search_counts_when_no_searches_recorded() {
        let fixture = Fixture::new();
        assert_eq!(fixture.yesterday(Brave), 0);
        assert_eq!(fixture.yesterday(Google), 0);
        assert_eq!(fixture.yesterday(Other), 0);
        assert_eq!(fixture.stale(), 0);
    }

    #[test]
    fn no_brave_search_count_for_yesterday() {
        let mut fixture = Fixture::new();
        // Day 0: Stale
        fixture.record(Brave, 2);
        fixture.advance_clock_to_next_day();
        // Day 1: Yesterday (no searches)
        fixture.advance_clock_to_next_day();
        // Day 2: Today
        fixture.record(Brave, 3);
        assert_eq!(fixture.yesterday(Brave), 0);
    }

    #[test]
    fn brave_search_count_for_yesterday() {
        let mut fixture = Fixture::new();
        fixture.record(Brave, 2);
        fixture.advance_clock_to_next_day();
        fixture.record(Brave, 3);
        assert_eq!(fixture.yesterday(Brave), 2);
    }

    #[test]
    fn no_google_search_count_for_yesterday() {
        let mut fixture = Fixture::new();
        fixture.record(Google, 2);
        fixture.advance_clock_to_next_day();
        fixture.advance_clock_to_next_day();
        fixture.record(Google, 3);
        assert_eq!(fixture.yesterday(Google), 0);
    }

    #[test]
    fn google_search_count_for_yesterday() {
        let mut fixture = Fixture::new();
        fixture.record(Google, 2);
        fixture.advance_clock_to_next_day();
        fixture.record(Google, 3);
        assert_eq!(fixture.yesterday(Google), 2);
    }

    #[test]
    fn no_other_search_count_for_yesterday() {
        let mut fixture = Fixture::new();
        fixture.record(Other, 2);
        fixture.advance_clock_to_next_day();
        fixture.advance_clock_to_next_day();
        fixture.record(Other, 3);
        assert_eq!(fixture.yesterday(Other), 0);
    }

    #[test]
    fn other_search_count_for_yesterday() {
        let mut fixture = Fixture::new();
        fixture.record(Other, 2);
        fixture.advance_clock_to_next_day();
        fixture.record(Other, 3);
        assert_eq!(fixture.yesterday(Other), 2);
    }

    #[test]
    fn search_count_for_yesterday() {
        let mut fixture = Fixture::new();
        // Day 0: Yesterday
        fixture.record(Brave, 1);
        fixture.record(Google, 2);
        fixture.record(Other, 3);
        fixture.advance_clock_to_next_day();
        // Day 1: Today
        fixture.record(Brave, 1);
        fixture.record(Google, 1);
        fixture.record(Other, 1);
        assert_eq!(fixture.yesterday(Brave), 1);
        assert_eq!(fixture.yesterday(Google), 2);
        assert_eq!(fixture.yesterday(Other), 3);
    }

    #[test]
    fn search_count_for_yesterday_on_cusp_of_day_rollover() {
        let mut fixture = Fixture::new();
        fixture.record(Brave, 1);
        fixture.record(Google, 2);
        fixture.record(Other, 3);
        fixture.advance_clock_to_next_day();
        fixture.record(Brave, 1);
        fixture.record(Google, 1);
        fixture.record(Other, 1);
        fixture.advance_clock_to_just_before_next_utc_midnight();
        assert_eq!(fixture.yesterday(Brave), 1);
        assert_eq!(fixture.yesterday(Google), 2);
        assert_eq!(fixture.yesterday(Other), 3);
    }

    #[test]
    fn search_count_for_yesterday_when_today_has_no_recorded_searches() {
        let mut fixture = Fixture::new();
        fixture.record(Brave, 1);
        fixture.record(Google, 2);
        fixture.record(Other, 3);
        fixture.advance_clock_to_next_day();
        // Day 1: Today (no searches)
        assert_eq!(fixture.yesterday(Brave), 1);
        assert_eq!(fixture.yesterday(Google), 2);
        assert_eq!(fixture.yesterday(Other), 3);
    }

    #[test]
    fn daily_usage_ping_includes_yesterday_counts() {
        // Verifies that yesterday's searches are included when the
        // last daily usage ping was sent on the previous day.
        let mut fixture = Fixture::new();
        // Day 0: Yesterday
        fixture.record(Brave, 1);
        fixture.record(Google, 1);
        fixture.record(Other, 1);
        fixture.set_last_reported_at(Time::now());
        fixture.advance_clock_to_next_day();
        // Day 1: Today
        fixture.record(Brave, 1);
        fixture.record(Google, 1);
        fixture.record(Other, 1);
        assert_eq!(fixture.yesterday(Brave), 1);
        assert_eq!(fixture.yesterday(Google), 1);
        assert_eq!(fixture.yesterday(Other), 1);
    }

    #[test]
    fn brave_search_count_for_stale_period() {
        let mut fixture = Fixture::new();
        fixture.record(Brave, 2);
        fixture.advance_clock_to_next_day();
        fixture.record(Brave, 3);
        fixture.advance_clock_to_next_day();
        fixture.record(Brave, 4);
        assert_eq!(fixture.stale(), 2);
    }

    #[test]
    fn google_search_count_for_stale_period() {
        let mut fixture = Fixture::new();
        fixture.record(Google, 2);
        fixture.advance_clock_to_next_day();
        fixture.record(Google, 3);
        fixture.advance_clock_to_next_day();
        fixture.record(Google, 4);
        assert_eq!(fixture.stale(), 2);
    }

    #[test]
    fn other_search_count_for_stale_period() {
        let mut fixture = Fixture::new();
        fixture.record(Other, 2);
        fixture.advance_clock_to_next_day();
        fixture.record(Other, 3);
        fixture.advance_clock_to_next_day();
        fixture.record(Other, 4);
        assert_eq!(fixture.stale(), 2);
    }

    #[test]
    fn stale_count_is_zero_when_no_searches_precede_yesterday() {
        let mut fixture = Fixture::new();
        // Day 0: Yesterday
        fixture.record(Brave, 1);
        fixture.record(Google, 1);
        fixture.advance_clock_to_next_day();
        // Day 1: Today
        fixture.record(Other, 1);
        assert_eq!(fixture.stale(), 0);
    }

    #[test]
    fn search_count_for_stale_period_across_multiple_days() {
        let mut fixture = Fixture::new();
        // Day 0: Stale
        fixture.record(Brave, 1);
        fixture.record(Google, 1);
        fixture.advance_clock_to_next_day();
        // Day 1: Stale
        fixture.record(Google, 1);
        fixture.record(Other, 2);
        fixture.advance_clock_to_next_day();
        // Day 2: Stale
        fixture.record(Other, 1);
        fixture.advance_clock_to_next_day();
        // Day 3: Yesterday
        fixture.record(Brave, 1);
        fixture.record(Google, 1);
        fixture.record(Other, 1);
        fixture.advance_clock_to_next_day();
        // Day 4: Today
        fixture.record(Brave, 1);
        fixture.record(Google, 1);
        fixture.record(Other, 1);
        assert_eq!(fixture.stale(), 6);
    }

    #[test]
    fn search_counts_for_yesterday_and_stale_period() {
        let mut fixture = Fixture::new();
        // Day 0: Stale
        fixture.record(Brave, 1);
        fixture.record(Google, 2);
        fixture.record(Other, 1);
        fixture.advance_clock_to_next_day();
        // Day 1: Yesterday
        fixture.record(Brave, 1);
        fixture.record(Other, 2);
        fixture.advance_clock_to_next_day();
        // Day 2: Today
        fixture.record(Google, 1);
        assert_eq!(fixture.yesterday(Brave), 1);
        assert_eq!(fixture.yesterday(Google), 0);
        assert_eq!(fixture.yesterday(Other), 2);
        assert_eq!(fixture.stale(), 4);
    }

    #[test]
    fn search_count_for_stale_period_on_cusp_of_day_rollover() {
        let mut fixture = Fixture::new();
        // Day 0: Stale
        fixture.record(Brave, 1);
        fixture.record(Google, 1);
        fixture.record(Other, 1);
        fixture.advance_clock_to_next_day();
        // Day 1: Yesterday
        fixture.record(Brave, 1);
        fixture.record(Google, 1);
        fixture.advance_clock_to_next_day();
        // Day 2: Today
        fixture.record(Brave, 1);
        fixture.record(Google, 1);
        fixture.record(Other, 1);
        fixture.advance_clock_to_just_before_next_utc_midnight();
        assert_eq!(fixture.stale(), 3);
    }

    #[test]
    fn do_not_count_searches_before_last_daily_usage_ping_was_sent() {
        // Verifies that sending the daily usage ping updates the
        // reporting cutoff and prevents re-reporting older
        // searches.
        let mut fixture = Fixture::new();
        // Day 0: Stale
        fixture.record(Brave, 1);
        fixture.record(Google, 1);
        fixture.advance_clock_to_next_day();
        // Day 1: Stale
        fixture.record(Google, 1);
        fixture.record(Other, 1);
        let first_daily_usage_ping_at = Time::now();
        fixture.advance_clock_to_next_day();
        // Day 2: Stale
        fixture.record(Google, 1);
        fixture.record(Other, 1);
        fixture.advance_clock_to_next_day();
        // Day 3: Yesterday
        fixture.record(Brave, 1);
        let second_daily_usage_ping_at = Time::now();
        fixture.record(Google, 2);
        fixture.record(Other, 3);
        fixture.advance_clock_to_next_day();
        // Day 4: Today
        fixture.record(Brave, 1);
        // First daily usage ping.
        fixture.set_last_reported_at(first_daily_usage_ping_at);
        assert_eq!(fixture.yesterday(Brave), 1);
        assert_eq!(fixture.yesterday(Google), 2);
        assert_eq!(fixture.yesterday(Other), 3);
        assert_eq!(fixture.stale(), 4);
        // Second daily usage ping.
        fixture.set_last_reported_at(second_daily_usage_ping_at);
        assert_eq!(fixture.yesterday(Brave), 1);
        assert_eq!(fixture.yesterday(Google), 2);
        assert_eq!(fixture.yesterday(Other), 3);
        assert_eq!(fixture.stale(), 0);
        // Final daily usage ping.
        fixture.set_last_reported_at(Time::now());
        assert_eq!(fixture.yesterday(Brave), 0);
        assert_eq!(fixture.yesterday(Google), 0);
        assert_eq!(fixture.yesterday(Other), 0);
        assert_eq!(fixture.stale(), 0);
    }

    #[test]
    fn daily_ping_today_suppresses_both_yesterday_and_stale_counts() {
        let mut fixture = Fixture::new();
        fixture.record(Brave, 1);
        fixture.advance_clock_to_next_day();
        // Day 1: Yesterday
        fixture.record(Brave, 2);
        fixture.advance_clock_to_next_day();
        // Day 2: Today
        fixture.set_last_reported_at(Time::now());
        assert_eq!(fixture.yesterday(Brave), 0);
        assert_eq!(fixture.stale(), 0);
    }

    #[test]
    fn count_all_searches_if_daily_usage_ping_was_never_sent() {
        let mut fixture = Fixture::new();
        fixture.record(Brave, 1);
        fixture.advance_clock_to_next_day();
        fixture.record(Google, 1);
        fixture.record(Other, 1);
        fixture.advance_clock_to_next_day();
        // Day 2: Yesterday
        fixture.record(Brave, 1);
        fixture.record(Google, 1);
        fixture.record(Other, 1);
        fixture.advance_clock_to_next_day();
        // Day 3: Today
        fixture.record(Brave, 1);
        fixture.set_last_check_ymd(""); // Never checked.
        assert_eq!(fixture.yesterday(Brave), 1);
        assert_eq!(fixture.yesterday(Google), 1);
        assert_eq!(fixture.yesterday(Other), 1);
        assert_eq!(fixture.stale(), 3);
    }

    #[test]
    fn dont_count_searches_if_legacy_date_is_unparseable() {
        let mut fixture = Fixture::new();
        fixture.record(Brave, 1);
        fixture.advance_clock_to_next_day();
        fixture.record(Google, 1);
        fixture.record(Other, 1);
        fixture.advance_clock_to_next_day();
        fixture.record(Brave, 1);
        fixture.record(Google, 1);
        fixture.record(Other, 1);
        fixture.advance_clock_to_next_day();
        fixture.record(Brave, 1);
        fixture.set_last_check_ymd("invalid");
        assert_eq!(fixture.yesterday(Brave), 0);
        assert_eq!(fixture.yesterday(Google), 0);
        assert_eq!(fixture.yesterday(Other), 0);
        assert_eq!(fixture.stale(), 0);
    }

    #[test]
    fn do_not_count_searches_when_last_checked_date_is_in_future() {
        let mut fixture = Fixture::new();
        // Day 0: Yesterday
        fixture.record(Brave, 1);
        fixture.record(Google, 1);
        fixture.advance_clock_to_next_day();
        // Day 1: Today
        fixture.record(Other, 1);
        // Time travel for testing purposes only.
        fixture.set_last_reported_at(Time::now() + days(365));
        assert_eq!(fixture.yesterday(Brave), 0);
        assert_eq!(fixture.yesterday(Google), 0);
        assert_eq!(fixture.yesterday(Other), 0);
        assert_eq!(fixture.stale(), 0);
    }

    #[test]
    fn do_not_count_searches_outside_given_retention_period() {
        let mut fixture = Fixture::new();
        // Day 0: Stale
        fixture.record(Brave, 1);
        fixture.record(Google, 1);
        fixture.record(Other, 1);
        fixture.advance_clock_by_retention_period();
        // Day 7: Stale (day 0 falls outside the retention window)
        fixture.record(Other, 1);
        fixture.advance_clock_to_next_day();
        // Day 8: Yesterday
        fixture.record(Brave, 1);
        fixture.record(Google, 1);
        fixture.record(Other, 1);
        fixture.advance_clock_to_next_day();
        // Day 9: Today (no searches)
        assert_eq!(fixture.yesterday(Brave), 1);
        assert_eq!(fixture.yesterday(Google), 1);
        assert_eq!(fixture.yesterday(Other), 1);
        assert_eq!(fixture.stale(), 1);
    }

    #[test]
    fn clear_history_clears_all_search_counts() {
        let mut fixture = Fixture::new();
        fixture.record(Brave, 1);
        assert_eq!(fixture.serp_metrics.get_search_count_for_testing(Brave), 1);
        fixture.advance_clock_to_next_day();
        fixture.record(Google, 1);
        assert_eq!(fixture.serp_metrics.get_search_count_for_testing(Google), 1);
        fixture.advance_clock_to_next_day();
        fixture.record(Other, 1);
        assert_eq!(fixture.serp_metrics.get_search_count_for_testing(Other), 1);
        fixture.serp_metrics.clear_history();
        assert_eq!(fixture.serp_metrics.get_search_count_for_testing(Brave), 0);
        assert_eq!(fixture.serp_metrics.get_search_count_for_testing(Google), 0);
        assert_eq!(fixture.serp_metrics.get_search_count_for_testing(Other), 0);
    }

    #[test]
    fn clear_history_does_not_restore_cleared_search_counts() {
        let mut fixture = Fixture::new();
        fixture.record(Brave, 1);
        assert_eq!(fixture.serp_metrics.get_search_count_for_testing(Brave), 1);
        fixture.advance_clock_to_next_day();
        fixture.record(Google, 1);
        assert_eq!(fixture.serp_metrics.get_search_count_for_testing(Google), 1);
        fixture.advance_clock_to_next_day();
        fixture.record(Other, 1);
        assert_eq!(fixture.serp_metrics.get_search_count_for_testing(Other), 1);
        fixture.serp_metrics.clear_history();
        assert_eq!(fixture.serp_metrics.get_search_count_for_testing(Brave), 0);
        assert_eq!(fixture.serp_metrics.get_search_count_for_testing(Google), 0);
        assert_eq!(fixture.serp_metrics.get_search_count_for_testing(Other), 0);
        fixture.record(Other, 1);
        assert_eq!(fixture.serp_metrics.get_search_count_for_testing(Brave), 0);
        assert_eq!(fixture.serp_metrics.get_search_count_for_testing(Google), 0);
        assert_eq!(fixture.serp_metrics.get_search_count_for_testing(Other), 1);
    }

    #[test]
    fn clear_history_with_no_searches_recorded() {
        let mut fixture = Fixture::new();
        // Day 0: Today (no searches)
        fixture.serp_metrics.clear_history();
        assert_eq!(fixture.serp_metrics.get_search_count_for_testing(Brave), 0);
        assert_eq!(fixture.serp_metrics.get_search_count_for_testing(Google), 0);
        assert_eq!(fixture.serp_metrics.get_search_count_for_testing(Other), 0);
    }

    #[test]
    fn clear_history_does_not_affect_daily_usage_ping() {
        let mut fixture = Fixture::new();
        fixture.record(Brave, 1);
        fixture.advance_clock_to_next_day();
        let ping_time = Time::now();
        fixture.set_last_reported_at(ping_time);
        fixture.advance_clock_to_next_day();
        fixture.record(Brave, 1);
        fixture.serp_metrics.clear_history();
        assert_eq!(
            fixture
                .local_state
                .borrow()
                .get_time(pref_names::K_LAST_REPORTED_AT),
            ping_time
        );
    }

    #[test]
    fn clear_history_is_idempotent() {
        let mut fixture = Fixture::new();
        fixture.record(Other, 1);
        fixture.serp_metrics.clear_history();
        fixture.serp_metrics.clear_history();
        assert_eq!(fixture.serp_metrics.get_search_count_for_testing(Other), 0);
    }

    #[test]
    fn search_recorded_just_before_utc_midnight_counts_as_yesterday() {
        let mut fixture = Fixture::new();
        fixture.advance_clock_to_just_before_next_utc_midnight();
        fixture.record(Brave, 1);
        advance_mock_clock(milliseconds(1));
        assert_eq!(fixture.yesterday(Brave), 1);
    }

    #[test]
    fn search_recorded_at_exact_utc_midnight_counts_as_today() {
        let mut fixture = Fixture::new();
        fixture.advance_clock_to_next_utc_midnight();
        fixture.record(Brave, 1);
        assert_eq!(fixture.yesterday(Brave), 0);
    }

    #[test]
    fn search_recorded_just_after_utc_midnight_counts_as_today() {
        let mut fixture = Fixture::new();
        fixture.advance_clock_to_next_utc_midnight();
        advance_mock_clock(milliseconds(1));
        fixture.record(Brave, 1);
        assert_eq!(fixture.yesterday(Brave), 0);
    }

    #[test]
    fn search_recorded_at_midday_counts_as_yesterday_after_midnight() {
        let mut fixture = Fixture::new();
        advance_mock_clock(hours(12));
        fixture.record(Brave, 1);
        fixture.advance_clock_to_next_day();
        assert_eq!(fixture.yesterday(Brave), 1);
    }

    #[test]
    fn search_at_utc_midnight_ends_up_in_yesterday_not_stale() {
        let mut fixture = Fixture::new();
        fixture.set_last_reported_at(Time::now());
        fixture.advance_clock_to_next_utc_midnight();
        // Day 1: Yesterday
        fixture.record(Brave, 1);
        fixture.advance_clock_to_next_day();
        // Day 2: Today
        assert_eq!(fixture.yesterday(Brave), 1);
        assert_eq!(fixture.stale(), 0);
    }

    #[test]
    fn search_just_before_utc_midnight_ends_up_in_stale_not_yesterday() {
        let mut fixture = Fixture::new();
        fixture.advance_clock_to_just_before_next_utc_midnight();
        fixture.record(Brave, 1);
        advance_mock_clock(milliseconds(1));
        fixture.advance_clock_to_next_day();
        assert_eq!(fixture.yesterday(Brave), 0);
        assert_eq!(fixture.stale(), 1);
    }

    #[test]
    fn last_checked_at_on_yesterday_midnight_yields_zero_stale() {
        let mut fixture = Fixture::new();
        fixture.record(Brave, 1);
        fixture.advance_clock_to_next_day();
        // Day 1: Yesterday
        fixture.record(Brave, 1);
        fixture.set_last_reported_at(Time::now());
        fixture.advance_clock_to_next_day();
        // Day 2: Today
        assert_eq!(fixture.stale(), 0);
    }

    #[test]
    fn last_checked_at_just_before_yesterday_midnight_yields_one_stale_day() {
        let mut fixture = Fixture::new();
        fixture.record(Brave, 2);
        fixture.advance_clock_to_next_day();
        fixture.record(Brave, 1);
        fixture.advance_clock_to_next_day();
        let just_before_yesterday_midnight = Time::now().utc_midnight() - days(1) - milliseconds(1);
        fixture.set_last_reported_at(just_before_yesterday_midnight);
        assert_eq!(fixture.stale(), 2);
    }

    #[test]
    fn search_recorded_on_december31_utc_counts_as_yesterday_on_january1() {
        let mut fixture = Fixture::new();
        set_mock_now(Time::from_utc_string("31 Dec 2049 12:34:56"));
        fixture.record(Brave, 1);
        fixture.advance_clock_to_next_day();
        assert_eq!(fixture.yesterday(Brave), 1);
        assert_eq!(fixture.stale(), 0);
    }

    #[test]
    fn search_recorded_on_leap_day_utc_is_reported_as_yesterday_on_march1() {
        let mut fixture = Fixture::new();
        set_mock_now(Time::from_utc_string("29 Feb 2052 12:00:00"));
        fixture.record(Brave, 1);
        fixture.advance_clock_to_next_utc_midnight();
        assert_eq!(fixture.yesterday(Brave), 1);
        assert_eq!(fixture.stale(), 0);
    }

    #[test]
    fn yesterday_uses_explicit_cutoff() {
        let mut fixture = Fixture::new();
        // Day 0: Today — record searches.
        fixture.record(Brave, 1);
        fixture.record(Google, 1);
        // Day 1: Yesterday.
        fixture.advance_clock_to_next_utc_midnight();
        fixture.record(Brave, 1);
        // Day 2: Today.
        fixture.advance_clock_to_next_utc_midnight();
        assert_eq!(
            fixture
                .serp_metrics
                .get_search_count_for_yesterday(Brave, None),
            1
        );
        let today_start = Time::now().utc_midnight();
        assert_eq!(
            fixture
                .serp_metrics
                .get_search_count_for_yesterday(Brave, Some(today_start)),
            0
        );
        assert_eq!(
            fixture
                .serp_metrics
                .get_search_count_for_stale_period(Some(today_start)),
            0
        );
    }

    #[test]
    fn stale_period_uses_explicit_cutoff() {
        let mut fixture = Fixture::new();
        // Day 0: Stale.
        fixture.record(Brave, 1);
        fixture.record(Google, 1);
        fixture.record(Other, 1);
        fixture.advance_clock_to_next_utc_midnight();
        // Day 1: Yesterday.
        fixture.record(Brave, 1);
        fixture.advance_clock_to_next_utc_midnight();
        // Day 2: Today.
        assert_eq!(
            fixture.serp_metrics.get_search_count_for_stale_period(None),
            3
        );
        // A null base::Time cutoff means nothing reported.
        assert_eq!(
            fixture
                .serp_metrics
                .get_search_count_for_stale_period(Some(Time::NULL)),
            3
        );
        let day1_start = Time::now().utc_midnight() - days(1);
        assert_eq!(
            fixture
                .serp_metrics
                .get_search_count_for_stale_period(Some(day1_start)),
            0
        );
    }

    #[test]
    fn explicit_cutoff_overrides_k_last_reported_at() {
        let mut fixture = Fixture::new();
        fixture.record(Brave, 1);
        fixture.set_last_reported_at(Time::now());
        fixture.advance_clock_to_next_utc_midnight();
        assert_eq!(
            fixture
                .serp_metrics
                .get_search_count_for_yesterday(Brave, None),
            1
        );
        let today_start = Time::now().utc_midnight();
        assert_eq!(
            fixture
                .serp_metrics
                .get_search_count_for_yesterday(Brave, Some(today_start)),
            0
        );
    }

    // --- serp_metrics_last_reported_at_pref_migration_unittest.cc ---
    // المنطقة Europe/Paris طوال الاختبار، وفترة الاحتفاظ
    // الافتراضية 28 (لا ScopedFeatureList في fixture الأصل).

    fn set_legacy_last_check_ymd_pref(fixture: &Fixture, at: Time) {
        let exploded = at.local_explode();
        fixture.set_last_check_ymd(&format!(
            "{:04}-{:02}-{:02}",
            exploded.year, exploded.month, exploded.day_of_month
        ));
    }

    #[test]
    fn serp_metrics_counts_uses_utc_midnight_of_legacy_last_check_ymd() {
        let mut fixture = Fixture::with_period(28);
        let _timezone = ScopedTimezoneForTesting::new("Europe/Paris");
        // Day 0
        fixture.record(Brave, 1);
        fixture.advance_clock_to_next_utc_midnight();
        fixture.record(Brave, 2);
        set_legacy_last_check_ymd_pref(&fixture, Time::now().local_midnight());
        fixture.advance_clock_to_next_utc_midnight();
        fixture.record(Brave, 3);
        fixture.advance_clock_to_next_utc_midnight();
        // Day 2: Yesterday
        fixture.record(Brave, 4);
        fixture.advance_clock_to_next_utc_midnight();
        // Day 3: Today
        assert_eq!(fixture.stale(), 5);
        assert_eq!(fixture.yesterday(Brave), 4);
    }

    #[test]
    fn last_checked_at_pref_takes_priority_over_legacy_last_check_ymd() {
        let mut fixture = Fixture::with_period(28);
        let _timezone = ScopedTimezoneForTesting::new("Europe/Paris");
        fixture.record(Brave, 1);
        set_legacy_last_check_ymd_pref(&fixture, Time::now().local_midnight());
        fixture.advance_clock_to_next_utc_midnight();
        fixture.record(Brave, 1);
        fixture.set_last_reported_at(Time::now());
        fixture.advance_clock_to_next_utc_midnight();
        // Day 2: Yesterday
        fixture.record(Brave, 1);
        fixture.advance_clock_to_next_utc_midnight();
        // Day 3: Today
        assert_eq!(fixture.yesterday(Brave), 1);
        assert_eq!(fixture.stale(), 1);
    }

    #[test]
    fn legacy_last_check_ymd_for_today_drops_search_counts_as_already_reported() {
        let mut fixture = Fixture::with_period(28);
        let _timezone = ScopedTimezoneForTesting::new("Europe/Paris");
        fixture.record(Brave, 1);
        fixture.advance_clock_to_next_utc_midnight();
        // Day 1: Yesterday
        fixture.record(Brave, 2);
        fixture.advance_clock_to_next_utc_midnight();
        // Day 2: Today
        set_legacy_last_check_ymd_pref(&fixture, Time::now());
        assert_eq!(fixture.yesterday(Brave), 0);
        assert_eq!(fixture.stale(), 0);
    }

    #[test]
    fn legacy_last_check_ymd_for_yesterday_yields_zero_stale_and_full_yesterday_count() {
        let mut fixture = Fixture::with_period(28);
        let _timezone = ScopedTimezoneForTesting::new("Europe/Paris");
        fixture.record(Brave, 1);
        fixture.advance_clock_to_next_utc_midnight();
        // Day 1: Yesterday
        fixture.record(Brave, 2);
        set_legacy_last_check_ymd_pref(&fixture, Time::now().local_midnight());
        fixture.advance_clock_to_next_utc_midnight();
        // Day 2: Today
        assert_eq!(fixture.yesterday(Brave), 2);
        assert_eq!(fixture.stale(), 0);
    }

    #[test]
    fn empty_legacy_last_check_ymd_assumes_full_time_period() {
        let mut fixture = Fixture::with_period(28);
        let _timezone = ScopedTimezoneForTesting::new("Europe/Paris");
        fixture.record(Brave, 1);
        fixture.advance_clock_to_next_utc_midnight();
        fixture.record(Brave, 2);
        fixture.advance_clock_to_next_utc_midnight();
        assert_eq!(fixture.yesterday(Brave), 2);
        assert_eq!(fixture.stale(), 1);
    }

    #[test]
    fn invalid_legacy_last_check_ymd_assumes_now() {
        let mut fixture = Fixture::with_period(28);
        let _timezone = ScopedTimezoneForTesting::new("Europe/Paris");
        fixture.set_last_check_ymd("InvalidDate");
        fixture.record(Brave, 1);
        fixture.advance_clock_to_next_utc_midnight();
        fixture.record(Brave, 2);
        fixture.advance_clock_to_next_utc_midnight();
        assert_eq!(fixture.yesterday(Brave), 0);
        assert_eq!(fixture.stale(), 0);
    }

    #[test]
    fn new_last_reported_at_pref_takes_priority_over_invalid_legacy_last_check_ymd() {
        let mut fixture = Fixture::with_period(28);
        let _timezone = ScopedTimezoneForTesting::new("Europe/Paris");
        fixture.set_last_check_ymd("InvalidDate");
        fixture.record(Brave, 1);
        fixture.advance_clock_to_next_utc_midnight();
        fixture.record(Brave, 2);
        fixture.set_last_reported_at(Time::now());
        fixture.advance_clock_to_next_utc_midnight();
        assert_eq!(fixture.yesterday(Brave), 2);
        assert_eq!(fixture.stale(), 0);
    }

    #[test]
    fn last_reported_at_takes_priority_over_empty_legacy_last_check_ymd() {
        let mut fixture = Fixture::with_period(28);
        let _timezone = ScopedTimezoneForTesting::new("Europe/Paris");
        fixture.record(Brave, 1);
        fixture.advance_clock_to_next_utc_midnight();
        fixture.record(Brave, 2);
        fixture.set_last_reported_at(Time::now());
        fixture.advance_clock_to_next_utc_midnight();
        assert_eq!(fixture.yesterday(Brave), 2);
        assert_eq!(fixture.stale(), 0);
    }

    // --- serp_metrics_timezone_unittest.cc و
    // serp_metrics_travel_unittest.cc ---
    // 24 hours covers a standard day; the extra 2 hours covers
    // the maximum DST shift (Antarctica/Troll), guaranteeing the
    // result lands inside the next calendar day without
    // overshooting into the day after.
    fn next_local_midnight(time: Time) -> Time {
        (time + hours(24) + hours(2)).local_midnight()
    }

    fn advance_clock_to_next_local_midnight() {
        let now = Time::now();
        advance_mock_clock(next_local_midnight(now) - now);
    }

    #[test]
    fn search_counts_correct_after_local_time_ping() {
        // اختبار معلّم واحد في الأصل على المناطق الثماني
        // (kTimezones) بنفس الترتيب.
        for timezone_id in K_TIMEZONES {
            let mut fixture = Fixture::with_period(28);
            let _timezone = ScopedTimezoneForTesting::new(timezone_id);
            advance_clock_to_next_local_midnight();
            // Ping fires at local midnight and sets
            // `kLastReportedAt` value.
            fixture.set_last_reported_at(Time::now());
            fixture.advance_clock_to_next_utc_midnight();
            // Day 0: Stale
            fixture.record(Brave, 1);
            fixture.advance_clock_to_next_utc_midnight();
            // Day 1: Yesterday
            fixture.record(Brave, 2);
            fixture.advance_clock_to_next_utc_midnight();
            // Day 2: Today
            assert_eq!(fixture.yesterday(Brave), 2, "{timezone_id}");
            assert_eq!(fixture.stale(), 1, "{timezone_id}");
        }
    }

    fn travel_scenario(from_timezone: &str, to_timezone: &str) {
        let mut fixture = Fixture::with_period(28);
        {
            let _timezone = ScopedTimezoneForTesting::new(from_timezone);
            advance_clock_to_next_local_midnight();
            fixture.set_last_reported_at(Time::now());
            fixture.advance_clock_to_next_utc_midnight();
            // Day 0: Stale
            fixture.record(Brave, 1);
            fixture.advance_clock_to_next_utc_midnight();
        }
        {
            let _timezone = ScopedTimezoneForTesting::new(to_timezone);
            // Day 1: Yesterday
            fixture.record(Brave, 2);
            fixture.advance_clock_to_next_utc_midnight();
            // Day 2: Today
            assert_eq!(fixture.yesterday(Brave), 2);
            assert_eq!(fixture.stale(), 1);
        }
    }

    #[test]
    fn search_counts_correct_after_local_time_ping_and_east_to_west_travel() {
        travel_scenario("Pacific/Kiritimati", "Pacific/Baker");
    }

    #[test]
    fn search_counts_correct_after_local_time_ping_when_traveling_from_extreme_west_to_extreme_east(
    ) {
        travel_scenario("Pacific/Baker", "Pacific/Kiritimati");
    }

    #[test]
    fn search_counts_correct_after_local_time_ping_when_traveling_from_utc_to_extreme_west() {
        travel_scenario("UTC", "Pacific/Baker");
    }

    #[test]
    fn search_counts_correct_after_local_time_ping_when_traveling_from_extreme_west_to_utc() {
        travel_scenario("Pacific/Baker", "UTC");
    }

    #[test]
    fn search_counts_correct_after_local_time_ping_when_traveling_from_utc_to_extreme_east() {
        travel_scenario("UTC", "Pacific/Kiritimati");
    }

    #[test]
    fn search_counts_correct_after_local_time_ping_when_traveling_from_extreme_east_to_utc() {
        travel_scenario("Pacific/Kiritimati", "UTC");
    }

    // مواضع الإيقاف الفوري السبعة في هذا الملف (SPEC بندا
    // 19/20): اختبار should_panic لكل موضع. مواضع iter
    // (`.cc:118,129,162`) مستحيلة عبر الواجهة العامة بعد فحص
    // kUndefined، فتُبلغ بحذف تخزين من القائمة داخل الاختبار.

    /// `.cc:109` CHECK(feature enabled).
    #[test]
    #[should_panic(expected = "CHECK(base::FeatureList::IsEnabled(kSerpMetricsFeature))")]
    fn check_feature_disabled_panics() {
        let local_state = Rc::new(RefCell::new(TestingPrefServiceSimple::new()));
        let prefs: Rc<RefCell<dyn PrefService>> = local_state;
        let _metrics = SerpMetrics::new(
            prefs,
            &FakeSerpMetricsTimePeriodStoreFactory::new(),
            false,
            28,
        );
    }

    /// `.cc:115` CHECK_NE(kUndefined) في RecordSearch.
    #[test]
    #[should_panic(expected = "CHECK_NE(SerpMetricType::kUndefined, type)")]
    fn check_record_undefined_panics() {
        let mut fixture = Fixture::new();
        fixture
            .serp_metrics
            .record_search(SerpMetricType::Undefined);
    }

    /// `.cc:118` CHECK(iter != cend) في RecordSearch.
    #[test]
    #[should_panic(expected = "CHECK(iter != time_period_storages_.cend())")]
    fn check_record_missing_storage_panics() {
        let mut fixture = Fixture::new();
        fixture
            .serp_metrics
            .time_period_storages
            .retain(|(metric_type, _)| *metric_type != Brave);
        fixture.serp_metrics.record_search(Brave);
    }

    /// `.cc:126` CHECK_NE(kUndefined) في GetSearchCountForYesterday.
    #[test]
    #[should_panic(expected = "CHECK_NE(SerpMetricType::kUndefined, type)")]
    fn check_yesterday_undefined_panics() {
        let fixture = Fixture::new();
        fixture
            .serp_metrics
            .get_search_count_for_yesterday(SerpMetricType::Undefined, None);
    }

    /// `.cc:129` CHECK(iter != cend) في GetSearchCountForYesterday.
    #[test]
    #[should_panic(expected = "CHECK(iter != time_period_storages_.cend())")]
    fn check_yesterday_missing_storage_panics() {
        let mut fixture = Fixture::new();
        fixture
            .serp_metrics
            .time_period_storages
            .retain(|(metric_type, _)| *metric_type != Brave);
        fixture
            .serp_metrics
            .get_search_count_for_yesterday(Brave, None);
    }

    /// `.cc:159` CHECK_NE(kUndefined) في GetSearchCountForTesting.
    #[test]
    #[should_panic(expected = "CHECK_NE(SerpMetricType::kUndefined, type)")]
    fn check_testing_undefined_panics() {
        let fixture = Fixture::new();
        fixture
            .serp_metrics
            .get_search_count_for_testing(SerpMetricType::Undefined);
    }

    /// `.cc:162` CHECK(iter != cend) في GetSearchCountForTesting.
    #[test]
    #[should_panic(expected = "CHECK(iter != time_period_storages_.cend())")]
    fn check_testing_missing_storage_panics() {
        let mut fixture = Fixture::new();
        fixture
            .serp_metrics
            .time_period_storages
            .retain(|(metric_type, _)| *metric_type != Brave);
        fixture.serp_metrics.get_search_count_for_testing(Brave);
    }
}
