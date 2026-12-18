// Copyright (c) 2026 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! `SerpMetricsTimePeriodStorage` — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفان:
//! - `components/serp_metrics/time_period_storage/serp_metrics_time_period_storage.h:15-51`
//! - `components/serp_metrics/time_period_storage/serp_metrics_time_period_storage.cc:18-172`
//!
//! `base::Time` و`base::ListValue`/`DictValue` حدود في `bounds`؛
//! المنطقة الزمنية المحلية جدول إزاحات مناطق الاختبارات فقط
//! (عيب SERP-06). مواضع الإيقاف الفوري الأربعة في هذا الملف
//! (CHECK في `.cc:59,118,160,161`) بـ`assert!` كما SPEC بندا
//! 19/20، ولكل موضع اختبار `should_panic` في وحدة اختبارات هذا
//! الملف؛ لا DCHECK/NOTREACHED في أصله، وصفر
//! unwrap/expect/panic/unreachable/فهرسة إنتاجية بلا مقابل أصلي.

use std::collections::VecDeque;

use crate::bounds::{days, DictValue, Exploded, ListValue, Time};
use crate::time_period_storage::serp_metrics_time_period_store::SerpMetricsTimePeriodStore;
use crate::time_period_storage::serp_time_period_storage_daily_value_info::DailyValueInfo;

/// `kDayKey` (`serp_metrics_time_period_storage.cc:22`).
const K_DAY_KEY: &str = "day";
/// `kValueKey` (`serp_metrics_time_period_storage.cc:23`).
const K_VALUE_KEY: &str = "value";

/// `MaybeMigrateLocalTimeBucket`
/// (`serp_metrics_time_period_storage.cc:29-51`): Pre migration
/// buckets were created by local midnight, so a plain
/// `UTCMidnight()` would land on the wrong calendar day. Migrate
/// them to UTC midnight of the same local day. Post migration UTC
/// buckets pass through unchanged.
fn maybe_migrate_local_time_bucket(bucket_time: Time) -> Time {
    // UTC midnight buckets are already in the correct format. This
    // also handles legacy buckets from `UTC+0` users: their local
    // midnight equals UTC midnight, so returning unchanged is
    // correct. No other timezone offset is a multiple of 24 hours
    // (offsets are bounded by UTC±14), so local midnight can
    // never coincide with a UTC midnight in any other zone.
    if bucket_time == bucket_time.utc_midnight() {
        return bucket_time;
    }

    if bucket_time != bucket_time.local_midnight() {
        return bucket_time.utc_midnight();
    }

    let local_exploded: Exploded = bucket_time.local_explode();
    match Time::from_utc_exploded(&local_exploded) {
        Some(utc_midnight) => utc_midnight,
        None => bucket_time.utc_midnight(),
    }
}

/// Allows to track a sum of some values added from time to time
/// via `AddCount` over the last predefined time period.
/// (`serp_metrics_time_period_storage.h:19-49`)
pub struct SerpMetricsTimePeriodStorage {
    time_period_store: Box<dyn SerpMetricsTimePeriodStore>,
    period_days: usize,
    // `base::circular_deque<DailyValueInfo>` في الأصل؛ الأحدث في
    // المقدمة (`front`) والأقدم في المؤخرة (`back`).
    daily_values: VecDeque<DailyValueInfo>,
}

impl SerpMetricsTimePeriodStorage {
    /// `SerpMetricsTimePeriodStorage(store, period_days)`
    /// (`serp_metrics_time_period_storage.cc:55-62`).
    /// `store` يقابل `std::unique_ptr<...>` القابل لأن يكون
    /// `nullptr` في الأصل، وCHECK الأصل على عدم فراغه محفوظ
    /// (موضع إيقاف SERP-STOP-10).
    pub fn new(
        store: Option<Box<dyn SerpMetricsTimePeriodStore>>,
        period_days: usize,
    ) -> SerpMetricsTimePeriodStorage {
        // CHECK(time_period_store_) — `.cc:59`. مستحيل في
        // الاستعمال الصحيح: المصنعان في الأصل (pref/fake)
        // يعيدان دائمًا كائنًا مبنيًا بـmake_unique.
        assert!(store.is_some(), "CHECK(time_period_store_)");
        #[allow(clippy::empty_loop)]
        let time_period_store = match store {
            Some(store) => store,
            // لا يُبلغ: assert أعلاه أوقف التنفيذ كما CHECK؛
            // الحلقة حشو نوعي فقط.
            None => loop {},
        };
        let mut storage = SerpMetricsTimePeriodStorage {
            time_period_store,
            period_days,
            daily_values: VecDeque::new(),
        };
        storage.load();
        storage
    }

    /// `AddCount(uint64_t count)` (`.cc:66-70`).
    pub fn add_count(&mut self, count: u64) {
        self.fill_to_today();
        // `daily_values_.front().value += count` في الأصل؛
        // FillToToday يضمن مقدمة موجودة (يزرع دلو اليوم إن
        // فرغت، أو الدلو الأخير باقٍ)، فغيابها مستحيل ولا
        // إيقاف مخترع هنا.
        if let Some(front) = self.daily_values.front_mut() {
            front.value = front.value.wrapping_add(count);
        }
        self.save();
    }

    /// `GetCountForTimeRange(start_time, end_time) const`
    /// (`.cc:72-82`).
    pub fn get_count_for_time_range(&self, start_time: Time, end_time: Time) -> u64 {
        let mut count: u64 = 0;
        for daily_value in &self.daily_values {
            if daily_value.time >= start_time && daily_value.time <= end_time {
                count = count.wrapping_add(daily_value.value);
            }
        }
        count
    }

    /// `GetCount() const` (`.cc:84-89`).
    pub fn get_count(&self) -> u64 {
        let now = Time::now();
        // `base::Days(period_days_ - 1)`: طرح size_t في الأصل
        // يلتف عند صفر؛ هنا التفاف صريح بنفس الدلالة.
        let n_days_ago = now.utc_midnight() - days((self.period_days as i64).wrapping_sub(1));
        self.get_count_for_time_range(n_days_ago, now)
    }

    /// `Clear()` (`.cc:91-94`).
    pub fn clear(&mut self) {
        self.daily_values.clear();
        self.time_period_store.clear();
    }

    /// `FillToToday()` (`.cc:96-115`).
    fn fill_to_today(&mut self) {
        let now_midnight = Time::now().utc_midnight();

        if self.daily_values.is_empty() {
            // No prior data; seed with an empty bucket for today.
            self.daily_values.push_front(DailyValueInfo {
                time: now_midnight,
                value: 0,
            });
            return;
        }

        // `daily_values_` are already migrated to UTC midnight by
        // `Load()`.
        let last_recorded_at = match self.daily_values.front() {
            Some(front) => front.time,
            // لا يُبلغ: فحص الفراغ أعلاه.
            None => return,
        };
        let mut midnight_bucket = last_recorded_at.utc_midnight() + days(1);
        while midnight_bucket <= now_midnight {
            self.daily_values.push_front(DailyValueInfo {
                time: midnight_bucket,
                value: 0,
            });
            if self.daily_values.len() > self.period_days {
                self.daily_values.pop_back();
            }
            midnight_bucket += days(1);
        }
    }

    /// `Load()` (`.cc:117-157`).
    fn load(&mut self) {
        // CHECK(daily_values_.empty()) — `.cc:118`. مستحيل في
        // الاستعمال الصحيح: Load خاص ويُستدعى مرة واحدة من
        // المنشئ على deque فارغة حديثًا.
        assert!(self.daily_values.is_empty(), "CHECK(daily_values_.empty())");

        let Some(list) = self.time_period_store.get() else {
            return;
        };

        for daily_value in &list {
            if !daily_value.is_dict() {
                continue;
            }
            let Some(dict) = daily_value.get_dict() else {
                continue;
            };

            let Some(day) = dict.find_double(K_DAY_KEY) else {
                continue;
            };

            let Some(value) = dict.find_double(K_VALUE_KEY) else {
                continue;
            };

            let bucket_time = Time::from_seconds_since_unix_epoch(day);
            let utc_bucket_time = maybe_migrate_local_time_bucket(bucket_time);

            // Merge adjacent daily values that map to the same
            // UTC midnight.
            let merge_into_back = match self.daily_values.back() {
                Some(back) => back.time == utc_bucket_time,
                None => false,
            };
            if merge_into_back {
                if let Some(back) = self.daily_values.back_mut() {
                    back.value = back.value.wrapping_add(value as u64);
                }
                continue;
            }

            if self.daily_values.len() == self.period_days {
                break;
            }

            self.daily_values.push_back(DailyValueInfo {
                time: utc_bucket_time,
                value: value as u64,
            });
        }
    }

    /// `Save()` (`.cc:159-170`).
    fn save(&mut self) {
        // CHECK(!daily_values_.empty()) — `.cc:160`. مستحيل في
        // الاستعمال الصحيح: Save خاص ويُستدعى من AddCount بعد
        // FillToToday الذي يضمن دلوًا واحدًا على الأقل.
        assert!(
            !self.daily_values.is_empty(),
            "CHECK(!daily_values_.empty())"
        );
        // CHECK_LE(daily_values_.size(), period_days_) — `.cc:161`.
        // مستحيل في الاستعمال الصحيح: Load يتوقف عند period_days
        // وFillToToday يطرد من المؤخرة فوقها.
        assert!(
            self.daily_values.len() <= self.period_days,
            "CHECK_LE(daily_values_.size(), period_days_)"
        );

        let mut list = ListValue::new();
        for daily_value in &self.daily_values {
            list = list.append(
                DictValue::new()
                    .set(K_DAY_KEY, daily_value.time.in_seconds_f_since_unix_epoch())
                    .set(K_VALUE_KEY, daily_value.value as f64),
            );
        }
        self.time_period_store.set(list);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;

    use crate::bounds::{
        advance_mock_clock, days, hours, milliseconds, minutes, set_local_timezone, set_mock_now,
        PrefService, TestingPrefServiceSimple, Value,
    };
    use crate::time_period_storage::serp_metrics_pref_time_period_store::SerpMetricsPrefTimePeriodStore;
    use crate::time_period_storage::test_support::ScopedTimezoneForTesting;

    // اختبارات الأصل منعكسة بنفس البيانات والترتيب:
    // `serp_metrics_time_period_storage_unittest.cc` (27)،
    // `serp_metrics_time_period_storage_migration_unittest.cc`
    // (6 × 8 مناطق)، و
    // `serp_metrics_time_period_storage_migration_travel_unittest.cc`
    // (11). ساعة الاختبار تبدأ 2050-01-04 12:35:56 UTC كما
    // يضبطها منشئ fixture الأصل، والمنطقة الافتراضية UTC هنا
    // (الأصل يعتمد منطقة جهاز الاختبار؛ حسابات UTC لا تتأثر).

    const K_BAZ_PREF_NAME: &str = "baz";
    const K_FOO_DICT_KEY: &str = "foo";
    const K_BAR_DICT_KEY: &str = "bar";
    const K_PERIOD_DAYS: usize = 7;

    struct Fixture {
        pref_service: Rc<RefCell<TestingPrefServiceSimple>>,
        storage: Option<SerpMetricsTimePeriodStorage>,
    }

    impl Fixture {
        fn new() -> Fixture {
            set_local_timezone("UTC");
            let pref_service = Rc::new(RefCell::new(TestingPrefServiceSimple::new()));
            pref_service
                .borrow_mut()
                .register_dictionary_pref(K_BAZ_PREF_NAME);
            // Advance to a specific time so tests have a
            // predictable starting point.
            set_mock_now(Time::from_utc_string("2050-01-04 12:35:56"));
            Fixture {
                pref_service,
                storage: None,
            }
        }

        fn init(&mut self, days: usize) {
            self.init_with_key(days, K_FOO_DICT_KEY);
        }

        fn init_with_key(&mut self, days: usize, pref_key: &str) {
            let prefs: Rc<RefCell<dyn PrefService>> = self.pref_service.clone();
            self.storage = Some(SerpMetricsTimePeriodStorage::new(
                Some(Box::new(SerpMetricsPrefTimePeriodStore::new(
                    prefs,
                    K_BAZ_PREF_NAME,
                    pref_key,
                ))),
                days,
            ));
        }

        fn storage(&mut self) -> &mut SerpMetricsTimePeriodStorage {
            match self.storage.as_mut() {
                Some(storage) => storage,
                None => panic!("storage not initialized in test"),
            }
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

        fn stored_list(&self) -> Option<ListValue> {
            self.pref_service
                .borrow()
                .get_dict(K_BAZ_PREF_NAME)
                .find_list(K_FOO_DICT_KEY)
        }
    }

    fn day_value_list(pairs: &[(f64, f64)]) -> ListValue {
        let mut list = ListValue::new();
        for (day, value) in pairs {
            list = list.append(DictValue::new().set("day", *day).set("value", *value));
        }
        list
    }

    #[test]
    fn starts_zero() {
        let mut fixture = Fixture::new();
        fixture.init(K_PERIOD_DAYS);
        assert_eq!(fixture.storage().get_count(), 0);
    }

    #[test]
    fn accumulates_values() {
        let mut fixture = Fixture::new();
        fixture.init(K_PERIOD_DAYS);
        fixture.storage().add_count(10_000);
        assert_eq!(fixture.storage().get_count(), 10_000);
        fixture.storage().add_count(10_000);
        fixture.storage().add_count(10_000);
        assert_eq!(fixture.storage().get_count(), 30_000);
    }

    #[test]
    fn sums_values_in_time_range() {
        let start_offset = days(9) + hours(1);
        let end_offset = days(4) - hours(1);
        let mut fixture = Fixture::new();
        fixture.init(14);
        fixture.storage().add_count(10_000);
        advance_mock_clock(days(1));
        fixture.storage().add_count(10_000);
        fixture.storage().add_count(10_000);
        advance_mock_clock(days(2));
        let mut midnight = Time::now().utc_midnight();
        assert_eq!(
            fixture
                .storage()
                .get_count_for_time_range(midnight - start_offset, midnight - end_offset),
            0
        );
        advance_mock_clock(days(1));
        midnight = Time::now().utc_midnight();
        assert_eq!(
            fixture
                .storage()
                .get_count_for_time_range(midnight - start_offset, midnight - end_offset),
            10_000
        );
        advance_mock_clock(days(1));
        midnight = Time::now().utc_midnight();
        assert_eq!(
            fixture
                .storage()
                .get_count_for_time_range(midnight - start_offset, midnight - end_offset),
            30_000
        );
        advance_mock_clock(days(5));
        midnight = Time::now().utc_midnight();
        assert_eq!(
            fixture
                .storage()
                .get_count_for_time_range(midnight - start_offset, midnight - end_offset),
            20_000
        );
        advance_mock_clock(days(1));
        midnight = Time::now().utc_midnight();
        assert_eq!(
            fixture
                .storage()
                .get_count_for_time_range(midnight - start_offset, midnight - end_offset),
            0
        );
    }

    #[test]
    fn forgets_old_values_weekly() {
        let mut fixture = Fixture::new();
        fixture.init(K_PERIOD_DAYS);
        fixture.storage().add_count(10_000);
        assert_eq!(fixture.storage().get_count(), 10_000);
        advance_mock_clock(days(8));
        fixture.storage().add_count(10_000);
        fixture.storage().add_count(10_000);
        assert_eq!(fixture.storage().get_count(), 20_000);
    }

    #[test]
    fn forgets_old_values_monthly() {
        let mut fixture = Fixture::new();
        fixture.init(30);
        fixture.storage().add_count(10_000);
        assert_eq!(fixture.storage().get_count(), 10_000);
        advance_mock_clock(days(31));
        fixture.storage().add_count(10_000);
        fixture.storage().add_count(10_000);
        assert_eq!(fixture.storage().get_count(), 20_000);
    }

    #[test]
    fn one_day_window_forgets_previous_day() {
        let mut fixture = Fixture::new();
        fixture.init(1);
        fixture.storage().add_count(10_000);
        advance_mock_clock(days(1));
        fixture.storage().add_count(10_000);
        assert_eq!(fixture.storage().get_count(), 10_000);
    }

    #[test]
    fn retrieves_daily_values() {
        let mut fixture = Fixture::new();
        fixture.init(K_PERIOD_DAYS);
        for _day in 0..=7 {
            advance_mock_clock(days(1));
            fixture.storage().add_count(10_000);
        }
        assert_eq!(fixture.storage().get_count(), 70_000);
    }

    #[test]
    fn handles_skipped_day() {
        let mut fixture = Fixture::new();
        fixture.init(K_PERIOD_DAYS);
        for day in 0..7 {
            advance_mock_clock(days(1));
            if day == 3 {
                continue;
            }
            fixture.storage().add_count(10_000);
        }
        assert_eq!(fixture.storage().get_count(), 60_000);
    }

    #[test]
    fn intermittent_usage_weekly() {
        let mut fixture = Fixture::new();
        fixture.init(K_PERIOD_DAYS);
        for _day in 0..10 {
            advance_mock_clock(days(2));
            fixture.storage().add_count(10_000);
        }
        assert_eq!(fixture.storage().get_count(), 40_000);
    }

    #[test]
    fn intermittent_usage_monthly() {
        let mut fixture = Fixture::new();
        fixture.init(30);
        for _day in 0..40 {
            advance_mock_clock(days(10));
            fixture.storage().add_count(10_000);
        }
        assert_eq!(fixture.storage().get_count(), 30_000);
    }

    #[test]
    fn infrequent_usage_weekly() {
        let mut fixture = Fixture::new();
        fixture.init(K_PERIOD_DAYS);
        fixture.storage().add_count(10_000);
        advance_mock_clock(days(6));
        fixture.storage().add_count(10_000);
        assert_eq!(fixture.storage().get_count(), 20_000);
    }

    #[test]
    fn infrequent_usage_monthly() {
        let mut fixture = Fixture::new();
        fixture.init(30);
        fixture.storage().add_count(10_000);
        advance_mock_clock(days(29));
        fixture.storage().add_count(10_000);
        assert_eq!(fixture.storage().get_count(), 20_000);
    }

    #[test]
    fn segregated_lists_in_dictionary() {
        let mut fixture = Fixture::new();
        fixture.init_with_key(K_PERIOD_DAYS, K_FOO_DICT_KEY);
        fixture.storage().add_count(55);
        fixture.init_with_key(K_PERIOD_DAYS, K_BAR_DICT_KEY);
        fixture.storage().add_count(33);
        fixture.init_with_key(K_PERIOD_DAYS, K_FOO_DICT_KEY);
        assert_eq!(fixture.storage().get_count(), 55);
        fixture.init_with_key(K_PERIOD_DAYS, K_BAR_DICT_KEY);
        assert_eq!(fixture.storage().get_count(), 33);
    }

    #[test]
    fn clear_removes_stored_data() {
        let mut fixture = Fixture::new();
        fixture.init(K_PERIOD_DAYS);
        fixture.storage().add_count(10_000);
        fixture.storage().clear();
        assert_eq!(fixture.storage().get_count(), 0);
    }

    #[test]
    fn accumulates_after_clear() {
        let mut fixture = Fixture::new();
        fixture.init(K_PERIOD_DAYS);
        fixture.storage().add_count(10_000);
        fixture.storage().clear();
        fixture.storage().add_count(5_000);
        assert_eq!(fixture.storage().get_count(), 5_000);
    }

    #[test]
    fn range_query_excludes_bucket_before_start() {
        let mut fixture = Fixture::new();
        fixture.init(K_PERIOD_DAYS);
        fixture.storage().add_count(10_000);
        let midnight = Time::now().utc_midnight();
        assert_eq!(
            fixture
                .storage()
                .get_count_for_time_range(midnight + minutes(30), midnight + days(1)),
            0
        );
    }

    #[test]
    fn range_query_includes_bucket_at_start_boundary() {
        let mut fixture = Fixture::new();
        fixture.init(K_PERIOD_DAYS);
        fixture.storage().add_count(10_000);
        let midnight = Time::now().utc_midnight();
        assert_eq!(
            fixture
                .storage()
                .get_count_for_time_range(midnight, midnight + days(1)),
            10_000
        );
    }

    #[test]
    fn range_query_includes_bucket_at_end_boundary() {
        let mut fixture = Fixture::new();
        fixture.init(K_PERIOD_DAYS);
        advance_mock_clock(days(1));
        fixture.storage().add_count(10_000);
        let midnight_today = Time::now().utc_midnight();
        assert_eq!(
            fixture
                .storage()
                .get_count_for_time_range(midnight_today - days(1), midnight_today),
            10_000
        );
    }

    #[test]
    fn range_query_excludes_bucket_after_end() {
        let mut fixture = Fixture::new();
        fixture.init(K_PERIOD_DAYS);
        advance_mock_clock(days(1));
        fixture.storage().add_count(10_000);
        let midnight_yesterday = Time::now().utc_midnight() - days(1);
        assert_eq!(
            fixture
                .storage()
                .get_count_for_time_range(midnight_yesterday, midnight_yesterday + hours(1)),
            0
        );
    }

    #[test]
    fn add_count_just_before_midnight_is_in_today_bucket() {
        let mut fixture = Fixture::new();
        fixture.advance_clock_to_just_before_next_utc_midnight();
        fixture.init(K_PERIOD_DAYS);
        fixture.storage().add_count(1);
        // January 4 00:00:00 UTC
        assert_eq!(
            fixture.stored_list(),
            Some(day_value_list(&[(2_524_867_200.0, 1.0)]))
        );
    }

    #[test]
    fn add_count_at_exact_midnight_is_in_next_day_bucket() {
        let mut fixture = Fixture::new();
        fixture.advance_clock_to_next_utc_midnight();
        fixture.init(K_PERIOD_DAYS);
        fixture.storage().add_count(1);
        // January 5 00:00:00 UTC
        assert_eq!(
            fixture.stored_list(),
            Some(day_value_list(&[(2_524_953_600.0, 1.0)]))
        );
    }

    #[test]
    fn add_count_just_after_midnight_is_in_next_day_bucket() {
        let mut fixture = Fixture::new();
        fixture.init(K_PERIOD_DAYS);
        fixture.advance_clock_to_next_utc_midnight();
        advance_mock_clock(milliseconds(1));
        fixture.storage().add_count(1);
        // January 5 00:00:00 UTC
        assert_eq!(
            fixture.stored_list(),
            Some(day_value_list(&[(2_524_953_600.0, 1.0)]))
        );
    }

    #[test]
    fn add_count_at_afternoon_is_in_today_bucket() {
        let mut fixture = Fixture::new();
        advance_mock_clock(hours(4));
        fixture.init(K_PERIOD_DAYS);
        fixture.storage().add_count(1);
        // January 4 00:00:00 UTC
        assert_eq!(
            fixture.stored_list(),
            Some(day_value_list(&[(2_524_867_200.0, 1.0)]))
        );
    }

    #[test]
    fn fill_buckets_up_to_today_for_skipped_days_with_no_counts() {
        let mut fixture = Fixture::new();
        fixture.init(K_PERIOD_DAYS);
        fixture.storage().add_count(1);
        advance_mock_clock(days(4));
        fixture.storage().add_count(1);
        assert_eq!(
            fixture.stored_list(),
            Some(day_value_list(&[
                (2_525_212_800.0, 1.0), // January 8
                (2_525_126_400.0, 0.0), // January 7
                (2_525_040_000.0, 0.0), // January 6
                (2_524_953_600.0, 0.0), // January 5
                (2_524_867_200.0, 1.0), // January 4
            ]))
        );
    }

    #[test]
    fn get_count_excludes_bucket_after_period_days_have_elapsed() {
        let mut fixture = Fixture::new();
        fixture.init(K_PERIOD_DAYS);
        fixture.storage().add_count(10_000);
        advance_mock_clock(days(K_PERIOD_DAYS as i64));
        assert_eq!(fixture.storage().get_count(), 0);
    }

    #[test]
    fn persists_across_reload_and_creates_bucket_on_next_day() {
        let mut fixture = Fixture::new();
        fixture.init(K_PERIOD_DAYS);
        fixture.storage().add_count(1);
        fixture.advance_clock_to_next_utc_midnight();
        advance_mock_clock(hours(6));
        fixture.init(K_PERIOD_DAYS);
        fixture.storage().add_count(1);
        assert_eq!(
            fixture.stored_list(),
            Some(day_value_list(&[
                (2_524_953_600.0, 1.0), // January 5
                (2_524_867_200.0, 1.0), // January 4
            ]))
        );
    }

    #[test]
    fn leap_day_gets_separate_utc_midnight_bucket() {
        // 2052 is a leap year. February 29 must produce a
        // distinct bucket at its own UTC midnight, not be skipped
        // or merged with February 28 or March 1.
        let mut fixture = Fixture::new();
        let time = Time::from_utc_string("28 Feb 2052 12:34:56");
        set_mock_now(time);
        fixture.init(K_PERIOD_DAYS);
        fixture.storage().add_count(1);
        advance_mock_clock(days(1));
        fixture.storage().add_count(1);
        advance_mock_clock(days(1));
        fixture.storage().add_count(1);
        assert_eq!(
            fixture.stored_list(),
            Some(day_value_list(&[
                (2_592_864_000.0, 1.0), // March 1
                (2_592_777_600.0, 1.0), // February 29
                (2_592_691_200.0, 1.0), // February 28
            ]))
        );
    }

    // --- serp_metrics_time_period_storage_migration_unittest.cc ---
    // kFooPrefName="foo"، kBarDictKey="bar"، kPeriodDays=7،
    // والساعة 2050-01-04 12:35:56 كما في fixture الأصل.
    const K_FOO_PREF_NAME: &str = "foo";

    struct LocalTimeBucketTimezoneInfo {
        timezone_id: &'static str,
        stored: [(f64, f64); 2],
    }

    // Time period buckets across representative IANA time zones,
    // each storing two adjacent local midnight buckets:
    // 2050-01-03 (first day, value 1) and 2050-01-04 (second
    // day, value 2). بنفس ترتيب وبيانات الأصل.
    const K_LOCAL_TIME_BUCKET_TIMEZONES: [LocalTimeBucketTimezoneInfo; 8] = [
        LocalTimeBucketTimezoneInfo {
            timezone_id: "Pacific/Pago_Pago", // UTC−11, no DST.
            stored: [(2_524_820_400.0, 1.0), (2_524_906_800.0, 2.0)],
        },
        LocalTimeBucketTimezoneInfo {
            timezone_id: "America/New_York", // UTC−5/−4, DST.
            stored: [(2_524_798_800.0, 1.0), (2_524_885_200.0, 2.0)],
        },
        LocalTimeBucketTimezoneInfo {
            timezone_id: "America/St_Johns", // UTC−3:30/−2:30, DST.
            stored: [(2_524_793_400.0, 1.0), (2_524_879_800.0, 2.0)],
        },
        LocalTimeBucketTimezoneInfo {
            timezone_id: "UTC", // UTC±0, no DST.
            stored: [(2_524_780_800.0, 1.0), (2_524_867_200.0, 2.0)],
        },
        LocalTimeBucketTimezoneInfo {
            timezone_id: "Europe/Paris", // UTC+1/+2, DST.
            stored: [(2_524_777_200.0, 1.0), (2_524_863_600.0, 2.0)],
        },
        LocalTimeBucketTimezoneInfo {
            timezone_id: "Asia/Kolkata", // UTC+5:30, no DST.
            stored: [(2_524_761_000.0, 1.0), (2_524_847_400.0, 2.0)],
        },
        LocalTimeBucketTimezoneInfo {
            timezone_id: "Asia/Tokyo", // UTC+9, no DST.
            stored: [(2_524_748_400.0, 1.0), (2_524_834_800.0, 2.0)],
        },
        LocalTimeBucketTimezoneInfo {
            timezone_id: "Pacific/Auckland", // UTC+12/+13, DST.
            stored: [(2_524_734_000.0, 1.0), (2_524_820_400.0, 2.0)],
        },
    ];

    fn first_day_utc_midnight() -> Time {
        Time::from_utc_string("2050-01-03 00:00:00").unwrap_or(Time::NULL)
    }

    fn second_day_utc_midnight() -> Time {
        Time::from_utc_string("2050-01-04 00:00:00").unwrap_or(Time::NULL)
    }

    struct MigrationFixture {
        pref_service: Rc<RefCell<TestingPrefServiceSimple>>,
    }

    impl MigrationFixture {
        fn new(pref_name: &str) -> MigrationFixture {
            let pref_service = Rc::new(RefCell::new(TestingPrefServiceSimple::new()));
            pref_service
                .borrow_mut()
                .register_dictionary_pref(pref_name);
            set_mock_now(Time::from_utc_string("2050-01-04 12:35:56"));
            MigrationFixture { pref_service }
        }

        fn create_storage(
            &self,
            pref_name: &str,
            stored: &[(f64, f64)],
            period_days: usize,
        ) -> SerpMetricsTimePeriodStorage {
            self.pref_service.borrow_mut().set_user_pref(
                pref_name,
                Value::Dict(DictValue::new().set(K_BAR_DICT_KEY, day_value_list(stored))),
            );
            let prefs: Rc<RefCell<dyn PrefService>> = self.pref_service.clone();
            SerpMetricsTimePeriodStorage::new(
                Some(Box::new(SerpMetricsPrefTimePeriodStore::new(
                    prefs,
                    pref_name,
                    K_BAR_DICT_KEY,
                ))),
                period_days,
            )
        }

        fn stored_list(&self, pref_name: &str) -> Option<ListValue> {
            self.pref_service
                .borrow()
                .get_dict(pref_name)
                .find_list(K_BAR_DICT_KEY)
        }
    }

    // الاختبارات الستة المعلمَة في الأصل: كل اختبار يمر على
    // المناطق الثماني بنفس الترتيب (INSTANTIATE_TEST_SUITE_P).

    #[test]
    fn migration_no_bucket_counted_in_day_before_first_bucket() {
        for info in &K_LOCAL_TIME_BUCKET_TIMEZONES {
            let _timezone = ScopedTimezoneForTesting::new(info.timezone_id);
            let fixture = MigrationFixture::new(K_FOO_PREF_NAME);
            let storage = fixture.create_storage(K_FOO_PREF_NAME, &info.stored, K_PERIOD_DAYS);
            assert_eq!(
                storage.get_count_for_time_range(
                    first_day_utc_midnight() - days(1),
                    first_day_utc_midnight() - milliseconds(1)
                ),
                0,
                "{}",
                info.timezone_id
            );
        }
    }

    #[test]
    fn migration_no_bucket_counted_in_day_after_second_bucket() {
        for info in &K_LOCAL_TIME_BUCKET_TIMEZONES {
            let _timezone = ScopedTimezoneForTesting::new(info.timezone_id);
            let fixture = MigrationFixture::new(K_FOO_PREF_NAME);
            let storage = fixture.create_storage(K_FOO_PREF_NAME, &info.stored, K_PERIOD_DAYS);
            assert_eq!(
                storage.get_count_for_time_range(
                    second_day_utc_midnight() + days(1),
                    second_day_utc_midnight() + days(2) - milliseconds(1)
                ),
                0,
                "{}",
                info.timezone_id
            );
        }
    }

    #[test]
    fn migration_only_first_bucket_counted_for_range_ending_at_day_boundary() {
        for info in &K_LOCAL_TIME_BUCKET_TIMEZONES {
            let _timezone = ScopedTimezoneForTesting::new(info.timezone_id);
            let fixture = MigrationFixture::new(K_FOO_PREF_NAME);
            let storage = fixture.create_storage(K_FOO_PREF_NAME, &info.stored, K_PERIOD_DAYS);
            assert_eq!(
                storage.get_count_for_time_range(
                    first_day_utc_midnight(),
                    second_day_utc_midnight() - milliseconds(1)
                ),
                1,
                "{}",
                info.timezone_id
            );
        }
    }

    #[test]
    fn migration_only_second_bucket_counted_for_range_starting_at_day_boundary() {
        for info in &K_LOCAL_TIME_BUCKET_TIMEZONES {
            let _timezone = ScopedTimezoneForTesting::new(info.timezone_id);
            let fixture = MigrationFixture::new(K_FOO_PREF_NAME);
            let storage = fixture.create_storage(K_FOO_PREF_NAME, &info.stored, K_PERIOD_DAYS);
            assert_eq!(
                storage.get_count_for_time_range(
                    second_day_utc_midnight(),
                    second_day_utc_midnight() + days(1) - milliseconds(1)
                ),
                2,
                "{}",
                info.timezone_id
            );
        }
    }

    #[test]
    fn migration_both_buckets_counted_for_range_starting_at_first_bucket() {
        for info in &K_LOCAL_TIME_BUCKET_TIMEZONES {
            let _timezone = ScopedTimezoneForTesting::new(info.timezone_id);
            let fixture = MigrationFixture::new(K_FOO_PREF_NAME);
            let storage = fixture.create_storage(K_FOO_PREF_NAME, &info.stored, K_PERIOD_DAYS);
            assert_eq!(
                storage.get_count_for_time_range(
                    first_day_utc_midnight(),
                    first_day_utc_midnight() + days(7)
                ),
                3,
                "{}",
                info.timezone_id
            );
        }
    }

    #[test]
    fn migration_both_buckets_counted_for_range_ending_at_second_bucket() {
        for info in &K_LOCAL_TIME_BUCKET_TIMEZONES {
            let _timezone = ScopedTimezoneForTesting::new(info.timezone_id);
            let fixture = MigrationFixture::new(K_FOO_PREF_NAME);
            let storage = fixture.create_storage(K_FOO_PREF_NAME, &info.stored, K_PERIOD_DAYS);
            assert_eq!(
                storage.get_count_for_time_range(
                    second_day_utc_midnight() - days(7),
                    second_day_utc_midnight()
                ),
                3,
                "{}",
                info.timezone_id
            );
        }
    }

    // --- serp_metrics_time_period_storage_migration_travel_unittest.cc ---
    // kFooPrefName="foo"، kBarDictKey="bar"، kPeriodDays=28.

    const K_TRAVEL_PERIOD_DAYS: usize = 28;

    fn from_utc_string(text: &str) -> Time {
        Time::from_utc_string(text).unwrap_or(Time::NULL)
    }

    fn travel_storage(
        timezone_id: &str,
        stored: &[(f64, f64)],
    ) -> (MigrationFixture, SerpMetricsTimePeriodStorage) {
        set_mock_now(Time::from_utc_string("2050-01-04 12:35:56"));
        let _timezone = ScopedTimezoneForTesting::new(timezone_id);
        let fixture = MigrationFixture::new(K_FOO_PREF_NAME);
        let storage = fixture.create_storage(K_FOO_PREF_NAME, stored, K_TRAVEL_PERIOD_DAYS);
        (fixture, storage)
    }

    #[test]
    fn extreme_east_to_extreme_west_migrates_legacy_buckets_one_day_back() {
        let (_fixture, storage) = travel_storage(
            "Pacific/Baker",
            &[(2_524_730_400.0, 1.0), (2_524_816_800.0, 2.0)],
        );
        // Pacific/Kiritimati Jan 3 midnight (UTC Jan 2 10:00) is
        // not a Pacific/Baker midnight, so it passes through
        // migration and falls in UTC Jan 2.
        assert_eq!(
            storage.get_count_for_time_range(
                from_utc_string("2050-01-02 00:00:00"),
                from_utc_string("2050-01-03 00:00:00") - milliseconds(1)
            ),
            1
        );
        assert_eq!(
            storage.get_count_for_time_range(
                from_utc_string("2050-01-03 00:00:00"),
                from_utc_string("2050-01-04 00:00:00") - milliseconds(1)
            ),
            2
        );
    }

    #[test]
    fn extreme_west_to_extreme_east_migrates_legacy_buckets_one_day_forward() {
        let (_fixture, storage) = travel_storage(
            "Pacific/Kiritimati",
            &[(2_524_824_000.0, 1.0), (2_524_910_400.0, 2.0)],
        );
        assert_eq!(
            storage.get_count_for_time_range(
                from_utc_string("2050-01-03 00:00:00"),
                from_utc_string("2050-01-04 00:00:00") - milliseconds(1)
            ),
            1
        );
        assert_eq!(
            storage.get_count_for_time_range(
                from_utc_string("2050-01-04 00:00:00"),
                from_utc_string("2050-01-05 00:00:00") - milliseconds(1)
            ),
            2
        );
    }

    #[test]
    fn utc_to_extreme_west_migrates_legacy_buckets_correctly() {
        let (_fixture, storage) = travel_storage(
            "Pacific/Baker",
            &[(2_524_780_800.0, 1.0), (2_524_867_200.0, 2.0)],
        );
        assert_eq!(
            storage.get_count_for_time_range(
                from_utc_string("2050-01-03 00:00:00"),
                from_utc_string("2050-01-04 00:00:00") - milliseconds(1)
            ),
            1
        );
        assert_eq!(
            storage.get_count_for_time_range(
                from_utc_string("2050-01-04 00:00:00"),
                from_utc_string("2050-01-05 00:00:00") - milliseconds(1)
            ),
            2
        );
    }

    #[test]
    fn extreme_west_to_utc_migrates_legacy_buckets_correctly() {
        let (_fixture, storage) =
            travel_storage("UTC", &[(2_524_824_000.0, 1.0), (2_524_910_400.0, 2.0)]);
        assert_eq!(
            storage.get_count_for_time_range(
                from_utc_string("2050-01-03 00:00:00"),
                from_utc_string("2050-01-04 00:00:00") - milliseconds(1)
            ),
            1
        );
        assert_eq!(
            storage.get_count_for_time_range(
                from_utc_string("2050-01-04 00:00:00"),
                from_utc_string("2050-01-05 00:00:00") - milliseconds(1)
            ),
            2
        );
    }

    #[test]
    fn utc_to_extreme_east_migrates_legacy_buckets_correctly() {
        let (_fixture, storage) = travel_storage(
            "Pacific/Kiritimati",
            &[(2_524_780_800.0, 1.0), (2_524_867_200.0, 2.0)],
        );
        assert_eq!(
            storage.get_count_for_time_range(
                from_utc_string("2050-01-03 00:00:00"),
                from_utc_string("2050-01-04 00:00:00") - milliseconds(1)
            ),
            1
        );
        assert_eq!(
            storage.get_count_for_time_range(
                from_utc_string("2050-01-04 00:00:00"),
                from_utc_string("2050-01-05 00:00:00") - milliseconds(1)
            ),
            2
        );
    }

    #[test]
    fn extreme_east_to_utc_migrates_legacy_buckets_one_day_back() {
        let (_fixture, storage) =
            travel_storage("UTC", &[(2_524_730_400.0, 1.0), (2_524_816_800.0, 2.0)]);
        assert_eq!(
            storage.get_count_for_time_range(
                from_utc_string("2050-01-02 00:00:00"),
                from_utc_string("2050-01-03 00:00:00") - milliseconds(1)
            ),
            1
        );
        assert_eq!(
            storage.get_count_for_time_range(
                from_utc_string("2050-01-03 00:00:00"),
                from_utc_string("2050-01-04 00:00:00") - milliseconds(1)
            ),
            2
        );
    }

    #[test]
    fn add_count_creates_new_bucket_at_utc_midnight_when_stored_midnights_are_bad() {
        let _timezone = ScopedTimezoneForTesting::new("Europe/Berlin");
        // Loads the production pref data from the bug report and
        // verifies that `AddCount` after the DST change creates a
        // new bucket at the correct UTC midnight. البيانات بنفس
        // ترتيب الأصل: CEST +1h من 9 أبريل إلى 30 مارس، ثم CET
        // من 29 إلى 13 مارس.
        let fixture = MigrationFixture::new(K_FOO_PREF_NAME);
        let mut storage = fixture.create_storage(
            K_FOO_PREF_NAME,
            &[
                (1_775_689_200.0, 23.0),
                (1_775_602_800.0, 5.0),
                (1_775_516_400.0, 2.0),
                (1_775_430_000.0, 2.0),
                (1_775_343_600.0, 8.0),
                (1_775_257_200.0, 0.0),
                (1_775_170_800.0, 3.0),
                (1_775_084_400.0, 2.0),
                (1_774_998_000.0, 1.0),
                (1_774_911_600.0, 11.0),
                (1_774_825_200.0, 5.0),
                (1_774_738_800.0, 22.0),
                (1_774_652_400.0, 1.0),
                (1_774_566_000.0, 4.0),
                (1_774_479_600.0, 4.0),
                (1_774_393_200.0, 5.0),
                (1_774_306_800.0, 1.0),
                (1_774_220_400.0, 1.0),
                (1_774_134_000.0, 9.0),
                (1_774_047_600.0, 10.0),
                (1_773_961_200.0, 11.0),
                (1_773_874_800.0, 4.0),
                (1_773_788_400.0, 1.0),
                (1_773_702_000.0, 0.0),
                (1_773_615_600.0, 3.0),
                (1_773_529_200.0, 2.0),
                (1_773_442_800.0, 2.0),
                (1_773_356_400.0, 0.0),
            ],
            K_TRAVEL_PERIOD_DAYS,
        );
        // April 10 09:00 CEST (April 10 07:00 UTC).
        set_mock_now(Time::from_utc_string("10 Apr 2026 07:00:00"));
        storage.add_count(1);
        assert_eq!(
            fixture.stored_list(K_FOO_PREF_NAME),
            Some(day_value_list(&[
                (1_775_779_200.0, 1.0),
                (1_775_692_800.0, 0.0),
                (1_775_606_400.0, 23.0),
                (1_775_520_000.0, 5.0),
                (1_775_433_600.0, 2.0),
                (1_775_347_200.0, 2.0),
                (1_775_260_800.0, 8.0),
                (1_775_174_400.0, 0.0),
                (1_775_088_000.0, 3.0),
                (1_775_001_600.0, 2.0),
                (1_774_915_200.0, 1.0),
                (1_774_828_800.0, 11.0),
                (1_774_742_400.0, 27.0),
                (1_774_656_000.0, 1.0),
                (1_774_569_600.0, 4.0),
                (1_774_483_200.0, 4.0),
                (1_774_396_800.0, 5.0),
                (1_774_310_400.0, 1.0),
                (1_774_224_000.0, 1.0),
                (1_774_137_600.0, 9.0),
                (1_774_051_200.0, 10.0),
                (1_773_964_800.0, 11.0),
                (1_773_878_400.0, 4.0),
                (1_773_792_000.0, 1.0),
                (1_773_705_600.0, 0.0),
                (1_773_619_200.0, 3.0),
                (1_773_532_800.0, 2.0),
                (1_773_446_400.0, 2.0),
            ]))
        );
        // The new April 10 bucket is created at the UTC midnight.
        // March 13 00:00 UTC is dropped because the 28 day window
        // can only keep 28 entries.
        assert_eq!(storage.get_count(), 143);
    }

    #[test]
    fn each_day_gets_its_own_bucket_when_recording_across_dst_start() {
        // Simulates 28 days of activity starting on March 13 in
        // Munich (CET, UTC+1), then a trip to San Francisco
        // starting on March 22 San Francisco time (PDT, UTC-7),
        // and a return to Munich on March 28, just before the
        // March 29 switch to CEST.
        let _munich = ScopedTimezoneForTesting::new("Europe/Berlin");
        let fixture = MigrationFixture::new(K_FOO_PREF_NAME);
        let mut storage = fixture.create_storage(K_FOO_PREF_NAME, &[], K_TRAVEL_PERIOD_DAYS);
        set_mock_now(Time::from_utc_string("12 Mar 2026 23:00:00"));
        // March 13 through March 22 in Munich.
        for day in 0..10 {
            if day > 0 {
                advance_mock_clock(days(1));
            }
            storage.add_count(1);
        }
        {
            let _los_angeles = ScopedTimezoneForTesting::new("America/Los_Angeles");
            // March 22 through March 26 in San Francisco (local
            // time).
            for _day in 0..5 {
                advance_mock_clock(days(1));
                storage.add_count(1);
            }
        }
        // March 28 onward back in Munich.
        for _day in 0..13 {
            advance_mock_clock(days(1));
            storage.add_count(1);
        }
        let mut expected = Vec::new();
        let mut day = 1_775_606_400.0;
        for _ in 0..28 {
            expected.push((day, 1.0));
            day -= 86_400.0;
        }
        assert_eq!(
            fixture.stored_list(K_FOO_PREF_NAME),
            Some(day_value_list(&expected))
        );
        assert_eq!(storage.get_count(), 28);
    }

    #[test]
    fn utc_midnight_bucket_in_utc_timezone_are_not_migrated() {
        let (_fixture, storage) =
            travel_storage("UTC", &[(2_524_867_200.0, 1.0), (2_524_780_800.0, 2.0)]);
        assert_eq!(
            storage.get_count_for_time_range(
                from_utc_string("2050-01-04 00:00:00"),
                from_utc_string("2050-01-05 00:00:00") - milliseconds(1)
            ),
            1
        );
        assert_eq!(
            storage.get_count_for_time_range(
                from_utc_string("2050-01-03 00:00:00"),
                from_utc_string("2050-01-04 00:00:00") - milliseconds(1)
            ),
            2
        );
    }

    #[test]
    fn buckets_that_map_to_the_same_utc_day_after_migration_are_merged() {
        let _timezone = ScopedTimezoneForTesting::new("Europe/Berlin");
        set_mock_now(Time::from_utc_string("1 Apr 2026 12:34:56"));
        // March 30 00:00 CEST + 1h (March 29 23:00 UTC) which is
        // not a local midnight, migrates to March 29 UTC. March
        // 29 00:00 CET (March 28 23:00 UTC) is a local midnight
        // and also migrates to March 29 UTC. Both become the same
        // UTC day and are merged.
        let fixture = MigrationFixture::new(K_FOO_PREF_NAME);
        let storage = fixture.create_storage(
            K_FOO_PREF_NAME,
            &[(1_774_825_200.0, 5.0), (1_774_738_800.0, 22.0)],
            K_TRAVEL_PERIOD_DAYS,
        );
        assert_eq!(
            storage.get_count_for_time_range(
                from_utc_string("2026-03-29 00:00:00"),
                from_utc_string("2026-03-30 00:00:00") - milliseconds(1)
            ),
            27
        );
        assert_eq!(
            storage.get_count_for_time_range(
                from_utc_string("2026-03-30 00:00:00"),
                from_utc_string("2026-03-31 00:00:00") - milliseconds(1)
            ),
            0
        );
    }

    #[test]
    fn merged_bucket_does_not_consume_extra_capacity_slot() {
        let _timezone = ScopedTimezoneForTesting::new("Europe/Berlin");
        set_mock_now(Time::from_utc_string("1 Apr 2026 12:34:56"));
        // 4 entries spanning 3 distinct UTC days. Two entries
        // (values 2 and 3) map to March 29 UTC and are merged.
        // With a 3-day period, the freed slot lets March 28 UTC
        // fit rather than being dropped at capacity.
        let fixture = MigrationFixture::new(K_FOO_PREF_NAME);
        let storage = fixture.create_storage(
            K_FOO_PREF_NAME,
            &[
                (1_774_911_600.0, 1.0),
                (1_774_825_200.0, 2.0),
                (1_774_738_800.0, 3.0),
                (1_774_652_400.0, 4.0),
            ],
            3,
        );
        assert_eq!(
            storage.get_count_for_time_range(
                from_utc_string("2026-03-30 00:00:00"),
                from_utc_string("2026-03-31 00:00:00") - milliseconds(1)
            ),
            1
        );
        assert_eq!(
            storage.get_count_for_time_range(
                from_utc_string("2026-03-29 00:00:00"),
                from_utc_string("2026-03-30 00:00:00") - milliseconds(1)
            ),
            5
        );
        assert_eq!(
            storage.get_count_for_time_range(
                from_utc_string("2026-03-28 00:00:00"),
                from_utc_string("2026-03-29 00:00:00") - milliseconds(1)
            ),
            4
        );
    }

    // مواضع الإيقاف الفوري الأربعة في هذا الملف (SPEC بندا
    // 19/20): اختبار should_panic لكل موضع.

    /// `.cc:59` CHECK(time_period_store_).
    #[test]
    #[should_panic(expected = "CHECK(time_period_store_)")]
    fn check_null_store_panics() {
        let _storage = SerpMetricsTimePeriodStorage::new(None, K_PERIOD_DAYS);
    }

    /// `.cc:118` CHECK(daily_values_.empty()) — Load ثانٍ على
    /// deque غير فارغة؛ في الاستعمال الصحيح Load من المنشئ فقط.
    #[test]
    #[should_panic(expected = "CHECK(daily_values_.empty())")]
    fn check_load_on_non_empty_panics() {
        let mut fixture = Fixture::new();
        fixture.init(K_PERIOD_DAYS);
        fixture.storage().add_count(1);
        fixture.storage().load();
    }

    /// `.cc:160` CHECK(!daily_values_.empty()) — Save على فارغة؛
    /// في الاستعمال الصحيح AddCount يملأ قبل Save.
    #[test]
    #[should_panic(expected = "CHECK(!daily_values_.empty())")]
    fn check_save_on_empty_panics() {
        let mut fixture = Fixture::new();
        fixture.init(K_PERIOD_DAYS);
        fixture.storage().save();
    }

    /// `.cc:161` CHECK_LE(size, period_days) — تجاوز السعة؛ في
    /// الاستعمال الصحيح Load/FillToToday يمنعانه.
    #[test]
    #[should_panic(expected = "CHECK_LE(daily_values_.size(), period_days_)")]
    fn check_save_over_capacity_panics() {
        let mut fixture = Fixture::new();
        fixture.init(1);
        fixture.storage().add_count(1);
        fixture.storage().daily_values.push_back(DailyValueInfo {
            time: Time::now().utc_midnight() - days(1),
            value: 0,
        });
        fixture.storage().save();
    }
}
