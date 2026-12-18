// Copyright 2022 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! مقاييس استعمال الميزات — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفان بترتيب الأصل وفروعهما وتعليقات إجاباتهما
//! حرفيًا:
//! - `components/p3a_utils/feature_usage.h`
//! - `components/p3a_utils/feature_usage.cc`
//! - انعكاس `components/p3a_utils/feature_usage_unittest.cc`
//!   بحالاته الست بنفس البيانات والتوقعات والترتيب؛
//!   `TaskEnvironment` بزمن وهمي و`AdvanceClock` بالأيام
//!   يقابلهما ساعة وهمية تتقدم بالأيام، و
//!   `HistogramTester` يقابله بديل الحد في
//!   [`crate::bounds`] (`ExpectUniqueSample` يقابله
//!   `ExpectBucketCount` مع `ExpectTotalCount` بنفس
//!   التوقعات).
//!
//! نسخة جزئية من هذه الدوال موجودة أصلًا داخل
//! `crates/playlist` كتبعية لوحدتها؛ هذه هي الترجمة
//! القانونية لمكوّن p3a_utils، وتوحيد النسختين عمل
//! لاحق لا يلمس حزمة قائمة في هذه الموجة.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `MonthlyStorage` و`WeeklyStorage`
//!   (`components/time_period_storage/`، مكوّن آخر لم
//!   يُترجم بعد): حدا [`MonthlyStorage`] و
//!   [`WeeklyStorage`] بالعمليات المستدعاة فقط. في
//!   الأصل يُبنى التخزين عند كل استدعاء فوق `prefs`
//!   واسم الـpref ويقرأ `base::Time::Now()` داخليًا؛
//!   هنا كائن حدّي يمرَّر صراحة وتأخذ عملياته الوقت
//!   الحالي من ساعة الحد، وبناؤه فوق الـpref عند حد
//!   الربط. بديلا الاختبار أسفل الملف نافذتا أيام
//!   متميزة بسيطتان وليسا ترجمة للتخزين الأصلي.
//! - `base::Time::Now()` و`LocalMidnight()` و`InDays()`
//!   عند حدود [`crate::bounds`] (الساعة وسيط صريح،
//!   ومنتصف الليل UTC حتى الربط بالمنطقة المحلية).
//! - أسماء prefs اختيارية في الأصل مؤشرات قد تفرغ؛ هنا
//!   `Option<&str>` بالفروع نفسها. أسماء مطلوبة في
//!   الأصل مؤشرات يفحصها `DCHECK`؛ هنا `&str` غير فارغ
//!   بالنوع.
//!
//! ## بند 19 — `DCHECK`
//! `DCHECK(!last_new_use_time.is_null())` يقابله
//! `debug_assert!`. فحوص المؤشرات غير الفارغة
//! (`DCHECK(prefs)` وأسماء الـprefs والـhistogram) لا
//! مقابل لها لأن المراجع والأسماء هنا غير فارغة
//! بالنوع. لا إيقاف فوري لأخطاء عادية.

use crate::bounds::{
    Clock, PrefRegistrySimple, PrefService, Time, TimeDelta, UmaHistogramBoundary,
};
use crate::bucket::record_to_histogram_bucket;

const K_DAYS_IN_MONTH_BUCKETS: [i32; 8] = [0, 1, 2, 5, 10, 15, 20, 100];
const K_DAYS_IN_WEEK_BUCKETS: [i32; 4] = [0, 2, 4, 6];

/// حد `MonthlyStorage` بالعمليتين المستدعاتين في هذا
/// الملف فقط (انظر رأس الملف).
pub trait MonthlyStorage {
    /// يقابل `storage.ReplaceIfGreaterForDate(date, 1)`.
    fn replace_if_greater_for_date(&mut self, date: Time, value: u64);
    /// يقابل `storage.GetMonthlySum()`؛ الوقت الحالي
    /// يصل من ساعة الحد بدل `Now()` الداخلي في الأصل.
    fn get_monthly_sum(&self, now: Time) -> u64;
}

/// حد `WeeklyStorage` بالعمليتين المستدعاتين في هذا
/// الملف فقط (انظر رأس الملف).
pub trait WeeklyStorage {
    /// يقابل `storage.ReplaceTodaysValueIfGreater(1)`؛
    /// «اليوم» يصل من ساعة الحد بدل `Now()` الداخلي.
    fn replace_todays_value_if_greater(&mut self, now: Time, value: u64);
    /// يقابل `storage.GetWeeklySum()`؛ الوقت الحالي يصل
    /// من ساعة الحد بدل `Now()` الداخلي في الأصل.
    fn get_weekly_sum(&self, now: Time) -> u64;
}

// Registers preferences required for managing common feature usage metrics.
// first_use_time_pref_name and last_use_time_pref_name are required.
// used_second_day_pref_name is only required if using the NewUserReturning
// metric. days_in_month_used_pref_name is only required if using the
// DaysInMonth metric.
/// يقابل `RegisterFeatureUsagePrefs(registry,
/// first_use_time_pref_name, last_use_time_pref_name,
/// used_second_day_pref_name, days_in_month_used_pref_name,
/// days_in_week_used_pref_name)` بفروعه بترتيب الأصل.
pub fn register_feature_usage_prefs(
    registry: &mut dyn PrefRegistrySimple,
    first_use_time_pref_name: Option<&str>,
    last_use_time_pref_name: Option<&str>,
    used_second_day_pref_name: Option<&str>,
    days_in_month_used_pref_name: Option<&str>,
    days_in_week_used_pref_name: Option<&str>,
) {
    if let Some(first_use_time_pref_name) = first_use_time_pref_name {
        registry.register_time_pref(first_use_time_pref_name, Time::NULL);
    }
    if let Some(last_use_time_pref_name) = last_use_time_pref_name {
        registry.register_time_pref(last_use_time_pref_name, Time::NULL);
    }

    if let Some(used_second_day_pref_name) = used_second_day_pref_name {
        registry.register_boolean_pref(used_second_day_pref_name, false);
    }
    if let Some(days_in_month_used_pref_name) = days_in_month_used_pref_name {
        registry.register_list_pref(days_in_month_used_pref_name);
    }
    if let Some(days_in_week_used_pref_name) = days_in_week_used_pref_name {
        registry.register_list_pref(days_in_week_used_pref_name);
    }
}

// Updates the first/last use time preferences which will be used by
// the metric recording functions below. To be called for each usage of the
// relevant feature.
/// يقابل `RecordFeatureUsage(prefs,
/// first_use_time_pref_name, last_use_time_pref_name)`
/// بصيغته بلا وقت صريح؛ الساعة حد الربط (انظر الرأس).
pub fn record_feature_usage(
    clock: &dyn Clock,
    prefs: &mut dyn PrefService,
    first_use_time_pref_name: Option<&str>,
    last_use_time_pref_name: &str,
) {
    record_feature_usage_at(
        prefs,
        first_use_time_pref_name,
        last_use_time_pref_name,
        clock.now(),
    );
}

// Updates the first/last use time preferences using an external timestamp;
/// يقابل صيغة `RecordFeatureUsage(prefs,
/// first_use_time_pref_name, last_use_time_pref_name,
/// last_new_use_time)` بفروعها بترتيب الأصل.
pub fn record_feature_usage_at(
    prefs: &mut dyn PrefService,
    first_use_time_pref_name: Option<&str>,
    last_use_time_pref_name: &str,
    last_new_use_time: Time,
) {
    debug_assert!(!last_new_use_time.is_null());

    let new_time_midnight = last_new_use_time.local_midnight();
    prefs.set_time(last_use_time_pref_name, new_time_midnight);
    if let Some(first_use_time_pref_name) = first_use_time_pref_name {
        if prefs.get_time(first_use_time_pref_name).is_null() {
            prefs.set_time(first_use_time_pref_name, new_time_midnight);
        }
    }
}

// Assists in migrating existing external last use timestamps that existed
// before this P3A utility was created.
/// يقابل `MaybeRecordFeatureExistingUsageTimestamp(prefs,
/// first_use_time_pref_name, last_use_time_pref_name,
/// external_last_use_timestamp)` بفروعه بترتيب الأصل.
pub fn maybe_record_feature_existing_usage_timestamp(
    prefs: &mut dyn PrefService,
    first_use_time_pref_name: &str,
    last_use_time_pref_name: &str,
    external_last_use_timestamp: Time,
) {
    if !prefs.get_time(first_use_time_pref_name).is_null() || external_last_use_timestamp.is_null()
    {
        return;
    }
    // If first use time is null and external ts is not,
    // set the last use time to the external ts so the user does not appear new
    // in the "new user returning" metric
    prefs.set_time(
        first_use_time_pref_name,
        external_last_use_timestamp - TimeDelta::days(90),
    );
    prefs.set_time(last_use_time_pref_name, external_last_use_timestamp);
}

// Records the NewUserReturning metric. If `active_users_only` is enabled,
// the metric will only be reported for users that have used the feature at
// least once.
//
// Question: As a first time user of the feature this week,
//           did I return again to use it during the week?
// Answers:
// 0. I have never used the feature
// 1. I have used the feature, but I'm not a first time
//    feature user this week
// 2. I'm a first time feature user this week but, no,
//    I did not return the rest of the week
// 3. I'm a first time feature this week and, yes,
//    I returned and used it again the following day
// 4. I'm a first time feature user this week and,
//    yes, I returned and used it again this week but not the following day
/// يقابل `RecordFeatureNewUserReturning(prefs,
/// first_use_time_pref_name, last_use_time_pref_name,
/// used_second_day_pref_name, histogram_name,
/// write_to_histogram = true, active_users_only = false)`
/// بفروعه بترتيب الأصل؛ الساعة وحد الـhistogram وسيطان
/// صريحان (انظر الرأس).
#[allow(clippy::too_many_arguments)]
pub fn record_feature_new_user_returning(
    clock: &dyn Clock,
    histogram: &mut dyn UmaHistogramBoundary,
    prefs: &mut dyn PrefService,
    first_use_time_pref_name: &str,
    last_use_time_pref_name: &str,
    used_second_day_pref_name: &str,
    histogram_name: &str,
    write_to_histogram: bool,
    active_users_only: bool,
) {
    let last_use_time = prefs.get_time(last_use_time_pref_name);
    let first_use_time = prefs.get_time(first_use_time_pref_name);

    let mut answer = 0;
    if !first_use_time.is_null() {
        // If the first use time was set, we can assume that
        // the feature was used at least once
        let prev_used_second_day = prefs.get_boolean(used_second_day_pref_name);
        let first_now_delta_days = (clock.now() - first_use_time).in_days();
        let first_last_delta_days = (last_use_time - first_use_time).in_days();
        if first_now_delta_days >= 7 {
            // I used the feature, but I'm not a first time user this week
            answer = 1;
        } else if first_last_delta_days == 0 {
            // I'm a first time user this week, but did not return again during the
            // week
            answer = 2;
        } else if prev_used_second_day || first_last_delta_days == 1 {
            // I'm a first time user this week, and I returned the following day
            answer = 3;
            if !prev_used_second_day {
                // Set a preference flag to ensure that the same answer
                // is recorded for the rest of the week
                prefs.set_boolean(used_second_day_pref_name, true);
            }
        } else {
            // I'm a first time user this week, and returned this week (but not the
            // following day)
            answer = 4;
        }
    }
    if write_to_histogram {
        if active_users_only && answer == 0 {
            // Skip reporting if not an active user.
            return;
        }
        histogram.uma_histogram_exact_linear(histogram_name, answer, 5);
    }
}

// Records the DaysInMonthUsed metric. Will not report if feature never used.
//
// Question: As an opted in feature user, how many days did I
//           use the feature in the last 30 days?
// Answers:
// 0. 0 days
// 1. 1 day
// 2. 2 days
// 3. 3 to 5 days
// 4. 6 to 10 days
// 5. 11 to 15 days
// 6. 16 to 20 days
// 7. More than 20 days
/// يقابل صيغة `RecordFeatureDaysInMonthUsed(prefs,
/// add_date, last_use_time_pref_name,
/// days_in_month_used_pref_name, histogram_name,
/// write_to_histogram = true)` بفروعها بترتيب الأصل؛
/// التخزين والساعة وحد الـhistogram وسائط صريحة (انظر
/// الرأس)، واسم Pref التخزين يبقى للتوثيق لأن بناء
/// التخزين فوقه عند حد الربط.
#[allow(clippy::too_many_arguments)]
pub fn record_feature_days_in_month_used_at(
    clock: &dyn Clock,
    histogram: &mut dyn UmaHistogramBoundary,
    storage: &mut dyn MonthlyStorage,
    prefs: &mut dyn PrefService,
    add_date: Time,
    last_use_time_pref_name: &str,
    days_in_month_used_pref_name: &str,
    histogram_name: &str,
    write_to_histogram: bool,
) {
    let _ = days_in_month_used_pref_name;
    if prefs.get_time(last_use_time_pref_name).is_null() {
        // Don't report if feature was never used
        return;
    }
    if !add_date.is_null() {
        storage.replace_if_greater_for_date(add_date, 1);
    }
    if write_to_histogram {
        record_to_histogram_bucket(
            histogram,
            histogram_name,
            &K_DAYS_IN_MONTH_BUCKETS,
            storage.get_monthly_sum(clock.now()) as i32,
        );
    }
}

// Adds feature usage to monthly storage for a provided date,
// and records the DaysInMonthUsed metric.
/// يقابل صيغة `RecordFeatureDaysInMonthUsed(prefs,
/// is_add, last_use_time_pref_name,
/// days_in_month_used_pref_name, histogram_name,
/// write_to_histogram = true)` بفرعها كما الأصل.
#[allow(clippy::too_many_arguments)]
pub fn record_feature_days_in_month_used(
    clock: &dyn Clock,
    histogram: &mut dyn UmaHistogramBoundary,
    storage: &mut dyn MonthlyStorage,
    prefs: &mut dyn PrefService,
    is_add: bool,
    last_use_time_pref_name: &str,
    days_in_month_used_pref_name: &str,
    histogram_name: &str,
    write_to_histogram: bool,
) {
    record_feature_days_in_month_used_at(
        clock,
        histogram,
        storage,
        prefs,
        if is_add { clock.now() } else { Time::NULL },
        last_use_time_pref_name,
        days_in_month_used_pref_name,
        histogram_name,
        write_to_histogram,
    );
}

// Records the DaysInWeekUsed metric. Will only record histogram
// value when sum is above 0. This is best used as an ephemeral metric,
// so we can stop reporting when a user is no longer "active".
//
// Question: As an opted in feature user, how many days did I
//           use the feature in the last 7 days?
// Answers:
// 1. 1 to 2 days
// 2. 3 to 4 days
// 3. 5 to 6 days
// 4. 7 days
/// يقابل `RecordFeatureDaysInWeekUsed(prefs, is_add,
/// days_in_week_used_pref_name, histogram_name)` بفروعه
/// بترتيب الأصل؛ التخزين والساعة وحد الـhistogram
/// وسائط صريحة (انظر الرأس).
pub fn record_feature_days_in_week_used(
    clock: &dyn Clock,
    histogram: &mut dyn UmaHistogramBoundary,
    storage: &mut dyn WeeklyStorage,
    is_add: bool,
    days_in_week_used_pref_name: &str,
    histogram_name: &str,
) {
    let _ = days_in_week_used_pref_name;
    if is_add {
        storage.replace_todays_value_if_greater(clock.now(), 1);
    }

    let sum = storage.get_weekly_sum(clock.now());
    if sum == 0 {
        return;
    }

    record_to_histogram_bucket(
        histogram,
        histogram_name,
        &K_DAYS_IN_WEEK_BUCKETS,
        sum as i32,
    );
}

// Records the LastUsageTime metric. Will not report if feature never used.
//
// Question: As an opted in feature user, when was the last time I used the
// feature?
//
// Answers, if not single month:
// 1. 0 - 6 days ago (less than a week)
// 2. 7 - 13 days ago (one week ago or more)
// 3. 14 - 20 days ago (two weeks ago or more)
// 4. 21 - 27 days ago (three weeks ago or more)
// 5. 28 - 59 days ago (four weeks ago or more)
// 6. 60 days ago or more (two months ago or more)
//
// Answers, if single month:
// 1. Within the last 6 days
// 2. 7 - 13 days ago
// 3. 14 - 20 days ago
// 4. 21 - 30 days ago
/// يقابل `RecordFeatureLastUsageTimeMetric(prefs,
/// last_use_time_pref_name, histogram_name,
/// single_month_only = false)` بفروعه بترتيب الأصل؛
/// الساعة وحد الـhistogram وسيطان صريحان (انظر الرأس).
pub fn record_feature_last_usage_time_metric(
    clock: &dyn Clock,
    histogram: &mut dyn UmaHistogramBoundary,
    prefs: &mut dyn PrefService,
    last_use_time_pref_name: &str,
    histogram_name: &str,
    single_month_only: bool,
) {
    let last_use_time = prefs.get_time(last_use_time_pref_name);
    if last_use_time.is_null() {
        return;
    }
    let answer;
    let duration_days = (clock.now() - last_use_time).in_days();
    let duration_weeks = duration_days / 7;
    if duration_weeks < 4 {
        answer = duration_weeks + 1;
    } else if single_month_only {
        if duration_days <= 30 {
            answer = 4;
        } else {
            // Do not record if past 30 days.
            return;
        }
    } else {
        let duration_months = duration_days / 30;
        answer = if duration_months < 2 { 5 } else { 6 };
    }

    histogram.uma_histogram_exact_linear(histogram_name, answer as i32, 7);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bounds::{Exploded, FakeClock, HistogramTester, TestingPrefServiceSimple};

    const K_FIRST_USAGE_PREF_NAME: &str = "brave.feature_usage.first_use";
    const K_LAST_USAGE_PREF_NAME: &str = "brave.feature_usage.last_use";
    const K_USED_SECOND_DAY_PREF_NAME: &str = "brave.feature_usage.used_second_day";
    const K_DAYS_IN_MONTH_PREF_NAME: &str = "brave.feature_usage.days_in_month";
    const K_DAYS_IN_WEEK_PREF_NAME: &str = "brave.feature_usage.days_in_week";

    const K_NEW_USER_RETURNING_HISTOGRAM_NAME: &str = "Brave.Feature.NewUserReturning";
    const K_DAYS_IN_MONTH_HISTOGRAM_NAME: &str = "Brave.Feature.DaysInMonth";
    const K_DAYS_IN_WEEK_HISTOGRAM_NAME: &str = "Brave.Feature.DaysInWeek";
    const K_LAST_USAGE_TIME_HISTOGRAM_NAME: &str = "Brave.Feature.LastUsageTime";

    // بديلا تخزين الاختبار: نافذتا أيام متميزة بسيطتان،
    // ليستا ترجمة MonthlyStorage/WeeklyStorage (انظر
    // رأس الملف).
    #[derive(Default)]
    struct FakeMonthlyStorage {
        days: Vec<Time>,
    }

    impl MonthlyStorage for FakeMonthlyStorage {
        fn replace_if_greater_for_date(&mut self, date: Time, _value: u64) {
            let day = date.local_midnight();
            if !self.days.contains(&day) {
                self.days.push(day);
            }
        }

        fn get_monthly_sum(&self, now: Time) -> u64 {
            self.days
                .iter()
                .filter(|day| (now - **day).in_days() < 30)
                .count() as u64
        }
    }

    #[derive(Default)]
    struct FakeWeeklyStorage {
        days: Vec<Time>,
    }

    impl WeeklyStorage for FakeWeeklyStorage {
        fn replace_todays_value_if_greater(&mut self, now: Time, _value: u64) {
            let day = now.local_midnight();
            if !self.days.contains(&day) {
                self.days.push(day);
            }
        }

        fn get_weekly_sum(&self, now: Time) -> u64 {
            self.days
                .iter()
                .filter(|day| (now - **day).in_days() < 7)
                .count() as u64
        }
    }

    // يقابل FeatureUsageTest: تسجيل الـprefs في SetUp
    // وتقديم الساعة الوهمية يومين.
    struct FeatureUsageTest {
        clock: FakeClock,
        histogram_tester: HistogramTester,
        pref_service: TestingPrefServiceSimple,
        monthly_storage: FakeMonthlyStorage,
        weekly_storage: FakeWeeklyStorage,
    }

    impl FeatureUsageTest {
        fn new() -> Self {
            let mut pref_service = TestingPrefServiceSimple::new();
            register_feature_usage_prefs(
                pref_service.registry(),
                Some(K_FIRST_USAGE_PREF_NAME),
                Some(K_LAST_USAGE_PREF_NAME),
                Some(K_USED_SECOND_DAY_PREF_NAME),
                Some(K_DAYS_IN_MONTH_PREF_NAME),
                Some(K_DAYS_IN_WEEK_PREF_NAME),
            );
            // بداية ثابتة عند منتصف ليل UTC ثم AdvanceClock
            // بيومين كما SetUp في الأصل.
            let start = Time::from_utc_exploded(&Exploded {
                year: 2020,
                month: 1,
                day_of_month: 1,
                ..Exploded::default()
            })
            .unwrap();
            let mut test = FeatureUsageTest {
                clock: FakeClock { now: start },
                histogram_tester: HistogramTester::new(),
                pref_service,
                monthly_storage: FakeMonthlyStorage::default(),
                weekly_storage: FakeWeeklyStorage::default(),
            };
            test.advance_clock_days(2);
            test
        }

        fn advance_clock_days(&mut self, days: i64) {
            self.clock.now = self.clock.now + TimeDelta::days(days);
        }

        fn record_feature_usage(&mut self) {
            record_feature_usage(
                &self.clock,
                &mut self.pref_service,
                Some(K_FIRST_USAGE_PREF_NAME),
                K_LAST_USAGE_PREF_NAME,
            );
        }

        fn record_feature_new_user_returning(&mut self) {
            record_feature_new_user_returning(
                &self.clock,
                &mut self.histogram_tester,
                &mut self.pref_service,
                K_FIRST_USAGE_PREF_NAME,
                K_LAST_USAGE_PREF_NAME,
                K_USED_SECOND_DAY_PREF_NAME,
                K_NEW_USER_RETURNING_HISTOGRAM_NAME,
                true,
                false,
            );
        }

        fn record_feature_days_in_month_used(&mut self, is_add: bool) {
            record_feature_days_in_month_used(
                &self.clock,
                &mut self.histogram_tester,
                &mut self.monthly_storage,
                &mut self.pref_service,
                is_add,
                K_LAST_USAGE_PREF_NAME,
                K_DAYS_IN_MONTH_PREF_NAME,
                K_DAYS_IN_MONTH_HISTOGRAM_NAME,
                true,
            );
        }

        fn record_feature_days_in_week_used(&mut self, is_add: bool) {
            record_feature_days_in_week_used(
                &self.clock,
                &mut self.histogram_tester,
                &mut self.weekly_storage,
                is_add,
                K_DAYS_IN_WEEK_PREF_NAME,
                K_DAYS_IN_WEEK_HISTOGRAM_NAME,
            );
        }

        fn record_feature_last_usage_time_metric(&mut self) {
            record_feature_last_usage_time_metric(
                &self.clock,
                &mut self.histogram_tester,
                &mut self.pref_service,
                K_LAST_USAGE_PREF_NAME,
                K_LAST_USAGE_TIME_HISTOGRAM_NAME,
                false,
            );
        }

        fn record_feature_last_usage_time_metric_single_month(&mut self) {
            record_feature_last_usage_time_metric(
                &self.clock,
                &mut self.histogram_tester,
                &mut self.pref_service,
                K_LAST_USAGE_PREF_NAME,
                K_LAST_USAGE_TIME_HISTOGRAM_NAME,
                true,
            );
        }
    }

    // انعكاس TEST_F(FeatureUsageTest, TestLastUsageTime).
    #[test]
    fn test_last_usage_time() {
        let mut test = FeatureUsageTest::new();
        test.record_feature_last_usage_time_metric();
        // Should not report if News was never used
        test.histogram_tester
            .expect_total_count(K_LAST_USAGE_TIME_HISTOGRAM_NAME, 0);

        test.record_feature_usage();
        test.record_feature_last_usage_time_metric();
        test.histogram_tester
            .expect_total_count(K_LAST_USAGE_TIME_HISTOGRAM_NAME, 1);
        test.histogram_tester
            .expect_bucket_count(K_LAST_USAGE_TIME_HISTOGRAM_NAME, 1, 1);

        test.advance_clock_days(7);
        test.record_feature_last_usage_time_metric();
        test.histogram_tester
            .expect_total_count(K_LAST_USAGE_TIME_HISTOGRAM_NAME, 2);
        test.histogram_tester
            .expect_bucket_count(K_LAST_USAGE_TIME_HISTOGRAM_NAME, 2, 1);

        test.advance_clock_days(7);
        test.record_feature_last_usage_time_metric();
        test.histogram_tester
            .expect_total_count(K_LAST_USAGE_TIME_HISTOGRAM_NAME, 3);
        test.histogram_tester
            .expect_bucket_count(K_LAST_USAGE_TIME_HISTOGRAM_NAME, 3, 1);

        test.record_feature_usage();
        test.record_feature_last_usage_time_metric();
        test.histogram_tester
            .expect_total_count(K_LAST_USAGE_TIME_HISTOGRAM_NAME, 4);
        test.histogram_tester
            .expect_bucket_count(K_LAST_USAGE_TIME_HISTOGRAM_NAME, 1, 2);

        test.advance_clock_days(21);
        test.record_feature_last_usage_time_metric();
        test.histogram_tester
            .expect_total_count(K_LAST_USAGE_TIME_HISTOGRAM_NAME, 5);
        test.histogram_tester
            .expect_bucket_count(K_LAST_USAGE_TIME_HISTOGRAM_NAME, 4, 1);

        test.advance_clock_days(7);
        test.record_feature_last_usage_time_metric();
        test.histogram_tester
            .expect_total_count(K_LAST_USAGE_TIME_HISTOGRAM_NAME, 6);
        test.histogram_tester
            .expect_bucket_count(K_LAST_USAGE_TIME_HISTOGRAM_NAME, 5, 1);

        test.advance_clock_days(33);
        test.record_feature_last_usage_time_metric();
        test.histogram_tester
            .expect_total_count(K_LAST_USAGE_TIME_HISTOGRAM_NAME, 7);
        test.histogram_tester
            .expect_bucket_count(K_LAST_USAGE_TIME_HISTOGRAM_NAME, 6, 1);

        test.advance_clock_days(90);
        test.record_feature_last_usage_time_metric();
        test.histogram_tester
            .expect_total_count(K_LAST_USAGE_TIME_HISTOGRAM_NAME, 8);
        test.histogram_tester
            .expect_bucket_count(K_LAST_USAGE_TIME_HISTOGRAM_NAME, 6, 2);
    }

    // انعكاس TEST_F(FeatureUsageTest, TestLastUsageTimeSingleMonth).
    #[test]
    fn test_last_usage_time_single_month() {
        let mut test = FeatureUsageTest::new();
        test.record_feature_last_usage_time_metric_single_month();
        // Should not report if News was never used
        test.histogram_tester
            .expect_total_count(K_LAST_USAGE_TIME_HISTOGRAM_NAME, 0);

        test.record_feature_usage();
        test.record_feature_last_usage_time_metric_single_month();
        test.histogram_tester
            .expect_total_count(K_LAST_USAGE_TIME_HISTOGRAM_NAME, 1);
        test.histogram_tester
            .expect_bucket_count(K_LAST_USAGE_TIME_HISTOGRAM_NAME, 1, 1);

        test.advance_clock_days(7);
        test.record_feature_last_usage_time_metric_single_month();
        test.histogram_tester
            .expect_total_count(K_LAST_USAGE_TIME_HISTOGRAM_NAME, 2);
        test.histogram_tester
            .expect_bucket_count(K_LAST_USAGE_TIME_HISTOGRAM_NAME, 2, 1);

        test.advance_clock_days(7);
        test.record_feature_last_usage_time_metric_single_month();
        test.histogram_tester
            .expect_total_count(K_LAST_USAGE_TIME_HISTOGRAM_NAME, 3);
        test.histogram_tester
            .expect_bucket_count(K_LAST_USAGE_TIME_HISTOGRAM_NAME, 3, 1);

        test.record_feature_usage();
        test.record_feature_last_usage_time_metric_single_month();
        test.histogram_tester
            .expect_total_count(K_LAST_USAGE_TIME_HISTOGRAM_NAME, 4);
        test.histogram_tester
            .expect_bucket_count(K_LAST_USAGE_TIME_HISTOGRAM_NAME, 1, 2);

        test.advance_clock_days(21);
        test.record_feature_last_usage_time_metric_single_month();
        test.histogram_tester
            .expect_total_count(K_LAST_USAGE_TIME_HISTOGRAM_NAME, 5);
        test.histogram_tester
            .expect_bucket_count(K_LAST_USAGE_TIME_HISTOGRAM_NAME, 4, 1);

        test.advance_clock_days(7);
        test.record_feature_last_usage_time_metric_single_month();
        test.histogram_tester
            .expect_total_count(K_LAST_USAGE_TIME_HISTOGRAM_NAME, 6);
        test.histogram_tester
            .expect_bucket_count(K_LAST_USAGE_TIME_HISTOGRAM_NAME, 4, 2);

        test.advance_clock_days(2);
        test.record_feature_last_usage_time_metric_single_month();
        test.histogram_tester
            .expect_total_count(K_LAST_USAGE_TIME_HISTOGRAM_NAME, 7);
        test.histogram_tester
            .expect_bucket_count(K_LAST_USAGE_TIME_HISTOGRAM_NAME, 4, 3);

        test.advance_clock_days(1);
        test.record_feature_last_usage_time_metric_single_month();
        test.histogram_tester
            .expect_total_count(K_LAST_USAGE_TIME_HISTOGRAM_NAME, 7);
    }

    // انعكاس TEST_F(FeatureUsageTest, TestDaysInMonthUsedCount).
    #[test]
    fn test_days_in_month_used_count() {
        let mut test = FeatureUsageTest::new();
        test.record_feature_days_in_month_used(false);
        // Should not report if News was never used
        test.histogram_tester
            .expect_total_count(K_DAYS_IN_MONTH_HISTOGRAM_NAME, 0);

        test.record_feature_usage();
        test.record_feature_days_in_month_used(true);

        test.histogram_tester
            .expect_bucket_count(K_DAYS_IN_MONTH_HISTOGRAM_NAME, 1, 1);
        test.advance_clock_days(1);

        test.record_feature_days_in_month_used(true);

        test.histogram_tester
            .expect_bucket_count(K_DAYS_IN_MONTH_HISTOGRAM_NAME, 2, 1);
        test.advance_clock_days(14);

        test.record_feature_days_in_month_used(true);
        test.record_feature_days_in_month_used(true);
        test.record_feature_days_in_month_used(true);

        test.advance_clock_days(1);

        test.record_feature_days_in_month_used(true);
        test.record_feature_days_in_month_used(true);
        test.record_feature_days_in_month_used(true);

        test.histogram_tester
            .expect_total_count(K_DAYS_IN_MONTH_HISTOGRAM_NAME, 8);
        test.histogram_tester
            .expect_bucket_count(K_DAYS_IN_MONTH_HISTOGRAM_NAME, 3, 6);

        test.advance_clock_days(20);
        test.record_feature_days_in_month_used(false);

        test.histogram_tester
            .expect_total_count(K_DAYS_IN_MONTH_HISTOGRAM_NAME, 9);
        test.histogram_tester
            .expect_bucket_count(K_DAYS_IN_MONTH_HISTOGRAM_NAME, 2, 2);
    }

    // انعكاس TEST_F(FeatureUsageTest, TestDaysInWeekUsedCount)؛
    // ExpectUniqueSample(name, bucket, count) في الأصل
    // يقابله هنا ExpectBucketCount مع ExpectTotalCount
    // بنفس العدد (انظر رأس الملف).
    #[test]
    fn test_days_in_week_used_count() {
        let mut test = FeatureUsageTest::new();
        test.histogram_tester
            .expect_total_count(K_DAYS_IN_WEEK_HISTOGRAM_NAME, 0);
        test.record_feature_days_in_week_used(true);

        test.histogram_tester
            .expect_bucket_count(K_DAYS_IN_WEEK_HISTOGRAM_NAME, 1, 1);
        test.histogram_tester
            .expect_total_count(K_DAYS_IN_WEEK_HISTOGRAM_NAME, 1);
        // same day
        test.record_feature_days_in_week_used(true);
        test.histogram_tester
            .expect_bucket_count(K_DAYS_IN_WEEK_HISTOGRAM_NAME, 1, 2);
        test.histogram_tester
            .expect_total_count(K_DAYS_IN_WEEK_HISTOGRAM_NAME, 2);
        test.advance_clock_days(1);

        test.record_feature_days_in_week_used(true);
        // second day
        test.histogram_tester
            .expect_bucket_count(K_DAYS_IN_WEEK_HISTOGRAM_NAME, 1, 3);
        test.histogram_tester
            .expect_total_count(K_DAYS_IN_WEEK_HISTOGRAM_NAME, 3);
        test.advance_clock_days(1);

        test.record_feature_days_in_week_used(true);
        test.histogram_tester
            .expect_bucket_count(K_DAYS_IN_WEEK_HISTOGRAM_NAME, 2, 1);

        test.advance_clock_days(14);
        test.record_feature_days_in_week_used(true);
        test.histogram_tester
            .expect_bucket_count(K_DAYS_IN_WEEK_HISTOGRAM_NAME, 1, 4);
        test.record_feature_days_in_week_used(false);
        test.record_feature_days_in_week_used(false);
        test.record_feature_days_in_week_used(false);
        test.record_feature_days_in_week_used(false);
        test.histogram_tester
            .expect_bucket_count(K_DAYS_IN_WEEK_HISTOGRAM_NAME, 1, 8);

        test.histogram_tester
            .expect_total_count(K_DAYS_IN_WEEK_HISTOGRAM_NAME, 9);
        test.advance_clock_days(14);
        test.record_feature_days_in_week_used(false);
        test.histogram_tester
            .expect_total_count(K_DAYS_IN_WEEK_HISTOGRAM_NAME, 9);
    }

    // انعكاس TEST_F(FeatureUsageTest, TestNewUserReturningFollowingDay).
    #[test]
    fn test_new_user_returning_following_day() {
        let mut test = FeatureUsageTest::new();
        test.record_feature_new_user_returning();
        test.histogram_tester
            .expect_total_count(K_NEW_USER_RETURNING_HISTOGRAM_NAME, 1);
        test.histogram_tester
            .expect_bucket_count(K_NEW_USER_RETURNING_HISTOGRAM_NAME, 0, 1);

        test.record_feature_usage();
        test.record_feature_new_user_returning();
        test.histogram_tester
            .expect_total_count(K_NEW_USER_RETURNING_HISTOGRAM_NAME, 2);
        test.histogram_tester
            .expect_bucket_count(K_NEW_USER_RETURNING_HISTOGRAM_NAME, 2, 1);

        test.advance_clock_days(1);
        test.record_feature_usage();
        test.record_feature_new_user_returning();
        test.histogram_tester
            .expect_total_count(K_NEW_USER_RETURNING_HISTOGRAM_NAME, 3);
        test.histogram_tester
            .expect_bucket_count(K_NEW_USER_RETURNING_HISTOGRAM_NAME, 3, 1);

        test.advance_clock_days(2);
        test.record_feature_usage();
        test.record_feature_new_user_returning();
        test.histogram_tester
            .expect_total_count(K_NEW_USER_RETURNING_HISTOGRAM_NAME, 4);
        test.histogram_tester
            .expect_bucket_count(K_NEW_USER_RETURNING_HISTOGRAM_NAME, 3, 2);

        test.advance_clock_days(5);
        test.record_feature_new_user_returning();
        test.histogram_tester
            .expect_total_count(K_NEW_USER_RETURNING_HISTOGRAM_NAME, 5);
        test.histogram_tester
            .expect_bucket_count(K_NEW_USER_RETURNING_HISTOGRAM_NAME, 1, 1);
    }

    // انعكاس TEST_F(FeatureUsageTest, TestNewUserReturningNotFollowingDay).
    #[test]
    fn test_new_user_returning_not_following_day() {
        let mut test = FeatureUsageTest::new();
        test.record_feature_new_user_returning();
        test.histogram_tester
            .expect_total_count(K_NEW_USER_RETURNING_HISTOGRAM_NAME, 1);
        test.histogram_tester
            .expect_bucket_count(K_NEW_USER_RETURNING_HISTOGRAM_NAME, 0, 1);

        test.record_feature_usage();
        test.record_feature_new_user_returning();
        test.histogram_tester
            .expect_total_count(K_NEW_USER_RETURNING_HISTOGRAM_NAME, 2);
        test.histogram_tester
            .expect_bucket_count(K_NEW_USER_RETURNING_HISTOGRAM_NAME, 2, 1);

        test.advance_clock_days(2);
        test.record_feature_new_user_returning();
        test.histogram_tester
            .expect_total_count(K_NEW_USER_RETURNING_HISTOGRAM_NAME, 3);
        test.histogram_tester
            .expect_bucket_count(K_NEW_USER_RETURNING_HISTOGRAM_NAME, 2, 2);

        test.record_feature_usage();
        test.record_feature_new_user_returning();
        test.histogram_tester
            .expect_total_count(K_NEW_USER_RETURNING_HISTOGRAM_NAME, 4);
        test.histogram_tester
            .expect_bucket_count(K_NEW_USER_RETURNING_HISTOGRAM_NAME, 4, 1);

        test.advance_clock_days(2);
        test.record_feature_new_user_returning();
        test.histogram_tester
            .expect_total_count(K_NEW_USER_RETURNING_HISTOGRAM_NAME, 5);
        test.histogram_tester
            .expect_bucket_count(K_NEW_USER_RETURNING_HISTOGRAM_NAME, 4, 2);

        test.advance_clock_days(4);
        test.record_feature_new_user_returning();
        test.histogram_tester
            .expect_total_count(K_NEW_USER_RETURNING_HISTOGRAM_NAME, 6);
        test.histogram_tester
            .expect_bucket_count(K_NEW_USER_RETURNING_HISTOGRAM_NAME, 1, 1);
    }

    #[test]
    #[cfg(debug_assertions)]
    #[should_panic]
    fn record_feature_usage_null_time_debug_assert() {
        // بند 19: DCHECK(!last_new_use_time.is_null())
        // يقابله debug_assert! في debug فقط.
        let mut pref_service = TestingPrefServiceSimple::new();
        record_feature_usage_at(
            &mut pref_service,
            Some(K_FIRST_USAGE_PREF_NAME),
            K_LAST_USAGE_PREF_NAME,
            Time::NULL,
        );
    }
}
