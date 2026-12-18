/* Copyright (c) 2023 The Brave Authors. All rights reserved.
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this file,
 * You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Manages P3A metrics for playlist
//!
//! ترجمة حرفية إلى Rust من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفات:
//! - `components/playlist/content/browser/playlist_p3a.h`
//! - `components/playlist/content/browser/playlist_p3a.cc`
//! - منطق التبعية `components/p3a_utils/bucket.h`
//!   (`BucketIndex` و`RecordToHistogramBucket` فقط) و
//!   `components/p3a_utils/feature_usage.{h,cc}` بالدوال
//!   الأربع المستدعاة من هذا الملف فقط
//!   (`RecordFeatureUsage` و`RecordFeatureNewUserReturning`
//!   و`RecordFeatureDaysInWeekUsed` و
//!   `RecordFeatureLastUsageTimeMetric`)، بترتيبها في
//!   `feature_usage.cc` وفروعها وتعليقات إجاباتها كما في
//!   الأصل.
//!
//! اختبارات أسفل الملف تعكس
//! `content/browser/playlist_p3a_unittest.cc` بحالاته
//! الخمس (`LastUsageTime` و`DaysInWeekUsed` و
//! `NewUserReturning` و`FirstTimeOffsetFirstWeek` و
//! `FirstTimeOffsetThirdWeek`) بنفس البيانات والتوقعات
//! والترتيب: `TaskEnvironment` بزمن وهمي و`FastForwardBy`
//! بالأيام يقابلهما ساعة وهمية تتقدم يومًا يومًا وتطلق
//! رد نداء المؤقت اليومي (`Update(false)`) كما يطلقه
//! `WallClockTimer` في الأصل، و`HistogramTester` يقابله
//! مسجل عينات بالتوقعات نفسها (`ExpectTotalCount` و
//! `ExpectUniqueSample` و`ExpectBucketCount`).
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `base::Time` و`base::Time::Now()` و`LocalMidnight()`
//!   و`InDays()` و`InDaysFloored()` (Chromium
//!   `base/time/time.h`، ليست في اللقطة): [`Time`] داخليًا
//!   ميكروثوانٍ منذ 1601-01-01 كما `base::Time`، فصفرها هو
//!   الفراغ (`is_null`) وUnix epoch وقت حقيقي غير فارغ، و
//!   `LocalMidnight` هنا منتصف ليل UTC؛ المنطقة الزمنية
//!   المحلية وDST خلف حد الربط. `InDays` قطع نحو الصفر و
//!   `InDaysFloored` تقريب لأسفل كما في الأصل، والحساب
//!   مشبع عند الحدود لا فيض. الساعة حد [`Clock`] لأن
//!   `Time::Now()` عالمي في الأصل.
//! - `PrefService` و`PrefRegistrySimple` (Chromium
//!   `components/prefs/`، ليست في اللقطة): حدا
//!   [`PrefService`] و[`PrefRegistrySimple`] بالعمليات
//!   المستدعاة فقط بأسماء الأصل. `CHECK(local_state)` في
//!   المنشئ فرع إيقاف فوري كما الأصل (SPEC-AR.md بند 19):
//!   المنشئ يأخذ `Option` وغيابه `panic!`، باختبار
//!   `should_panic` أسفل الملف، ولا يُوسَّع الإيقاف لأخطاء
//!   عادية. `DCHECK(...)` في `feature_usage.cc` و
//!   `bucket.h` يقابله `debug_assert!` حيث يوجد فرع قابل
//!   للفحص (`DCHECK_GE(value, 0)` و
//!   `DCHECK(!last_new_use_time.is_null())`)، وفحوص المؤشرات
//!   غير الفارغة بلا مقابل لأن المراجع والأسماء هنا غير
//!   فارغة بالنوع.
//! - `WeeklyStorage` (`components/time_period_storage/`،
//!   مكوّن آخر لم يُترجم بعد): حد [`WeeklyStorage`]
//!   بالعمليتين المستدعاتين فقط (`ReplaceTodaysValueIfGreater`
//!   و`GetWeeklySum`). في الأصل يُبنى التخزين عند كل استدعاء
//!   فوق `local_state_` واسم الـpref؛ هنا كائن حدّي واحد
//!   يحمله [`PlaylistP3A`] وبناؤه فوق الـpref عند حد الربط.
//!   بديل الاختبار أسفل الملف نافذة سبعة أيام بسيطة وليس
//!   ترجمة للتخزين الأصلي.
//! - `base::UmaHistogramExactLinear` (Chromium): حد
//!   [`UmaHistogramBoundary`] بالاسم والعينة والحد كما
//!   يمررها الأصل؛ التسجيل الفعلي وإرسال P3A خلف الحد.
//! - `base::WallClockTimer` و`base::BindOnce(&PlaylistP3A::
//!   Update, Unretained(this), false)`: حد [`WallClockTimer`]
//!   يأخذ الفاصل (`base::Days(1)`) عند كل `SetUpTimer` كما
//!   في الأصل — ومنه أن المنشئ يبدأ المؤقت مرتين
//!   (`SetUpTimer` ثم `Update` الذي يعيد ضبطه في آخره) —
//!   وربط رد النداء وإطلاقه بعد يوم خلف الحد (يحتاج
//!   مرجعًا ذاتيًا عند الربط الفعلي بـChromium).
//! - `auto sum = GetWeeklySum()` في الأصل `uint64_t` يتحول
//!   ضمنيًا إلى `int` عند تمريره لـ`RecordToHistogramBucket`
//!   بقطع؛ هنا `as i32` بالقطع نفسه.

use std::time::Duration;

use crate::pref_names::{
    K_PLAYLIST_FIRST_USAGE_TIME, K_PLAYLIST_LAST_USAGE_TIME, K_PLAYLIST_USAGE_WEEKLY_STORAGE,
    K_PLAYLIST_USED_SECOND_DAY,
};

/// يقابل `kLastUsageTimeHistogramName`.
pub const K_LAST_USAGE_TIME_HISTOGRAM_NAME: &str = "Brave.Playlist.LastUsageTime";
/// يقابل `kFirstTimeOffsetHistogramName`.
pub const K_FIRST_TIME_OFFSET_HISTOGRAM_NAME: &str = "Brave.Playlist.FirstTimeOffset";
/// يقابل `kUsageDaysInWeekHistogramName`.
pub const K_USAGE_DAYS_IN_WEEK_HISTOGRAM_NAME: &str = "Brave.Playlist.UsageDaysInWeek";
/// يقابل `kNewUserReturningHistogramName`.
pub const K_NEW_USER_RETURNING_HISTOGRAM_NAME: &str = "Brave.Playlist.NewUserReturning";

/// يقابل `kUpdateInterval = base::Days(1)`.
const K_UPDATE_INTERVAL: Duration = Duration::from_secs(24 * 60 * 60);

/// يقابل `kFirstTimeOffsetBuckets` في النطاق المجهول.
const K_FIRST_TIME_OFFSET_BUCKETS: [i32; 5] = [0, 6, 13, 20, 27];

/// يقابل `kDaysInWeekBuckets` في النطاق المجهول من
/// `components/p3a_utils/feature_usage.cc`.
const K_DAYS_IN_WEEK_BUCKETS: [i32; 4] = [0, 2, 4, 6];

const MICROS_PER_DAY: i64 = 24 * 60 * 60 * 1_000_000;

/// إزاحة Unix epoch عن 1601-01-01 بالميكروثواني، وهي عدد
/// صحيح من الأيام (134774 يومًا) فلا تغير منتصف الليل UTC.
const WINDOWS_TO_UNIX_EPOCH_MICROS: i64 = 11_644_473_600_000_000;

/// يقابل `base::Time` بقدر ما يقرأه هذا الملف وتبعية
/// `feature_usage`: ميكروثوانٍ منذ 1601-01-01 داخليًا كما
/// الأصل، والصفر هو `base::Time()` الفارغ (`is_null`)،
/// وUnix epoch وقت حقيقي غير فارغ. المنطقة الزمنية
/// المحلية خلف حد الربط (انظر أعلى الملف).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Time {
    micros_since_windows_epoch: i64,
}

impl Time {
    /// يقابل `base::Time()` الفارغ.
    pub const NULL: Time = Time {
        micros_since_windows_epoch: 0,
    };

    pub const fn from_micros_since_unix_epoch(micros: i64) -> Self {
        Time {
            micros_since_windows_epoch: micros.saturating_add(WINDOWS_TO_UNIX_EPOCH_MICROS),
        }
    }

    pub const fn micros_since_unix_epoch(self) -> i64 {
        self.micros_since_windows_epoch
            .saturating_sub(WINDOWS_TO_UNIX_EPOCH_MICROS)
    }

    /// يقابل `is_null()`.
    pub const fn is_null(self) -> bool {
        self.micros_since_windows_epoch == 0
    }

    /// يقابل `LocalMidnight()` بقدر حد الربط: منتصف ليل UTC
    /// لليوم نفسه.
    pub const fn local_midnight(self) -> Time {
        Time {
            micros_since_windows_epoch: self
                .micros_since_windows_epoch
                .div_euclid(MICROS_PER_DAY)
                .saturating_mul(MICROS_PER_DAY),
        }
    }

    pub const fn add_days(self, days: i64) -> Time {
        Time {
            micros_since_windows_epoch: self
                .micros_since_windows_epoch
                .saturating_add(days.saturating_mul(MICROS_PER_DAY)),
        }
    }

    /// يقابل `(self - earlier).InDays()`: قطع نحو الصفر،
    /// مشبعًا عند حدود `int`.
    const fn in_days_since(self, earlier: Time) -> i32 {
        let days = self
            .micros_since_windows_epoch
            .saturating_sub(earlier.micros_since_windows_epoch)
            / MICROS_PER_DAY;
        if days > i32::MAX as i64 {
            i32::MAX
        } else if days < i32::MIN as i64 {
            i32::MIN
        } else {
            days as i32
        }
    }

    /// يقابل `(self - earlier).InDaysFloored()`: تقريب
    /// لأسفل، مشبعًا عند حدود `int`.
    const fn in_days_floored_since(self, earlier: Time) -> i32 {
        let days = self
            .micros_since_windows_epoch
            .saturating_sub(earlier.micros_since_windows_epoch)
            .div_euclid(MICROS_PER_DAY);
        if days > i32::MAX as i64 {
            i32::MAX
        } else if days < i32::MIN as i64 {
            i32::MIN
        } else {
            days as i32
        }
    }
}

/// حد `base::Time::Now()` العالمي في الأصل.
pub trait Clock {
    /// يقابل `base::Time::Now()`.
    fn now(&self) -> Time;
}

/// حد `PrefService` بقدر ما يستدعيه هذا الملف وتبعية
/// `feature_usage`.
pub trait PrefService {
    /// يقابل `GetTime(path)`.
    fn get_time(&self, path: &str) -> Time;
    /// يقابل `SetTime(path, value)`.
    fn set_time(&mut self, path: &str, value: Time);
    /// يقابل `GetBoolean(path)`.
    fn get_boolean(&self, path: &str) -> bool;
    /// يقابل `SetBoolean(path, value)`.
    fn set_boolean(&mut self, path: &str, value: bool);
}

/// حد `PrefRegistrySimple` بقدر ما يستدعيه هذا الملف.
pub trait PrefRegistrySimple {
    /// يقابل `RegisterTimePref(name, default_value)`.
    fn register_time_pref(&mut self, name: &str, default_value: Time);
    /// يقابل `RegisterBooleanPref(name, default_value)`.
    fn register_boolean_pref(&mut self, name: &str, default_value: bool);
    /// يقابل `RegisterListPref(name)`.
    fn register_list_pref(&mut self, name: &str);
}

/// حد `WeeklyStorage` بقدر ما تستدعيه تبعية
/// `feature_usage` (انظر حد الربط أعلى الملف).
pub trait WeeklyStorage {
    /// يقابل `ReplaceTodaysValueIfGreater(value)`.
    fn replace_todays_value_if_greater(&mut self, value: u64);
    /// يقابل `GetWeeklySum() const` الراجع `uint64_t`.
    fn get_weekly_sum(&self) -> u64;
}

/// حد تسجيل UMA بقدر ما يستدعيه هذا الملف وتبعيتاه.
pub trait UmaHistogramBoundary {
    /// يقابل `base::UmaHistogramExactLinear(name, sample,
    /// max)`.
    fn uma_histogram_exact_linear(&mut self, name: &str, sample: i32, max: i32);
}

/// حد `base::WallClockTimer` بقدر ما يستدعيه هذا الملف.
pub trait WallClockTimer {
    /// يقابل `update_timer_.Start(FROM_HERE, base::Time::Now()
    /// + interval, BindOnce(&PlaylistP3A::Update, ..., false))`.
    fn start(&mut self, interval: Duration);
}

/// يقابل `p3a_utils::BucketIndex` من
/// `components/p3a_utils/bucket.h`: `std::lower_bound` على
/// الـbuckets؛ `DCHECK_GE(value, 0)` يقابله
/// `debug_assert!`.
fn bucket_index(buckets: &[i32], value: i32) -> i32 {
    debug_assert!(value >= 0);
    buckets
        .iter()
        .position(|&bucket| bucket >= value)
        .unwrap_or(buckets.len()) as i32
}

/// يقابل `p3a_utils::RecordToHistogramBucket`:
/// `UmaHistogramExactLinear(name, BucketIndex(buckets, value),
/// size(buckets) + 1)`. (`DCHECK(histogram_name)` لا مقابل
/// له؛ الاسم هنا `&str` غير فارغ النوع.)
fn record_to_histogram_bucket(
    uma: &mut dyn UmaHistogramBoundary,
    histogram_name: &str,
    buckets: &[i32],
    value: i32,
) {
    uma.uma_histogram_exact_linear(
        histogram_name,
        bucket_index(buckets, value),
        buckets.len() as i32 + 1,
    );
}

/// يقابل `p3a_utils::RecordFeatureUsage` بثلاثة وسائط:
/// يمرر `base::Time::Now()` للصيغة ذات الأربعة.
fn record_feature_usage<P: PrefService>(
    prefs: &mut P,
    clock: &dyn Clock,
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

/// يقابل `p3a_utils::RecordFeatureUsage` بأربعة وسائط
/// بفروعها وترتيبها حرفيًا. `DCHECK(prefs)` و
/// `DCHECK(last_use_time_pref_name)` بلا مقابل لأن المرجع
/// والاسم غير فارغين بالنوع؛
/// `DCHECK(!last_new_use_time.is_null())` يقابله
/// `debug_assert!`.
fn record_feature_usage_at<P: PrefService>(
    prefs: &mut P,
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

/// يقابل `p3a_utils::RecordFeatureNewUserReturning`
/// بفروعها وترتيبها حرفيًا.
///
/// Records the NewUserReturning metric. If `active_users_only` is enabled,
/// the metric will only be reported for users that have used the feature at
/// least once.
///
/// Question: As a first time user of the feature this week,
///           did I return again to use it during the week?
/// Answers:
/// 0. I have never used the feature
/// 1. I have used the feature, but I'm not a first time
///    feature user this week
/// 2. I'm a first time feature user this week but, no,
///    I did not return the rest of the week
/// 3. I'm a first time feature this week and, yes,
///    I returned and used it again the following day
/// 4. I'm a first time feature user this week and,
///    yes, I returned and used it again this week but not the following day
#[allow(clippy::too_many_arguments)]
fn record_feature_new_user_returning<P: PrefService>(
    prefs: &mut P,
    clock: &dyn Clock,
    uma: &mut dyn UmaHistogramBoundary,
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
        let first_now_delta_days = clock.now().in_days_since(first_use_time);
        let first_last_delta_days = last_use_time.in_days_since(first_use_time);
        if first_now_delta_days >= 7 {
            // I used the feature, but I'm not a first time user this week
            answer = 1;
        } else if first_last_delta_days == 0 {
            // I'm a first time user this week, but did not return again during
            // the week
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
            // I'm a first time user this week, and returned this week (but not
            // the following day)
            answer = 4;
        }
    }
    if write_to_histogram {
        if active_users_only && answer == 0 {
            // Skip reporting if not an active user.
            return;
        }
        uma.uma_histogram_exact_linear(histogram_name, answer, 5);
    }
}

/// يقابل `p3a_utils::RecordFeatureDaysInWeekUsed` بفروعها
/// وترتيبها حرفيًا؛ بناء `WeeklyStorage(prefs,
/// days_in_week_used_pref_name)` عند حد الربط (انظر أعلى
/// الملف)، فاسم الـpref محفوظ في التوقيع بلا قراءة هنا.
///
/// Records the DaysInWeekUsed metric. Will only record histogram
/// value when sum is above 0. This is best used as an ephemeral metric,
/// so we can stop reporting when a user is no longer "active".
///
/// Question: As an opted in feature user, how many days did I
/// use the feature in the last 7 days?
///
/// Answers:
/// 1. 1 to 2 days
/// 2. 3 to 4 days
/// 3. 5 to 6 days
/// 4. 7 days
fn record_feature_days_in_week_used<W: WeeklyStorage>(
    storage: &mut W,
    uma: &mut dyn UmaHistogramBoundary,
    is_add: bool,
    days_in_week_used_pref_name: &str,
    histogram_name: &str,
) {
    let _ = days_in_week_used_pref_name;
    if is_add {
        storage.replace_todays_value_if_greater(1);
    }

    let sum = storage.get_weekly_sum();
    if sum == 0 {
        return;
    }

    record_to_histogram_bucket(uma, histogram_name, &K_DAYS_IN_WEEK_BUCKETS, sum as i32);
}

/// يقابل `p3a_utils::RecordFeatureLastUsageTimeMetric`
/// بفروعها وترتيبها حرفيًا.
///
/// Records the LastUsageTime metric. Will not report if feature never used.
///
/// Question: As an opted in feature user, when was the last time I used the
/// feature?
///
/// Answers, if not single month:
/// 1. 0 - 6 days ago (less than a week)
/// 2. 7 - 13 days ago (one week ago or more)
/// 3. 14 - 20 days ago (two weeks ago or more)
/// 4. 21 - 27 days ago (three weeks ago or more)
/// 5. 28 - 59 days ago (four weeks ago or more)
/// 6. 60 days ago or more (two months ago or more)
///
/// Answers, if single month:
/// 1. Within the last 6 days
/// 2. 7 - 13 days ago
/// 3. 14 - 20 days ago
/// 4. 21 - 30 days ago
fn record_feature_last_usage_time_metric<P: PrefService>(
    prefs: &P,
    clock: &dyn Clock,
    uma: &mut dyn UmaHistogramBoundary,
    last_use_time_pref_name: &str,
    histogram_name: &str,
    single_month_only: bool,
) {
    let last_use_time = prefs.get_time(last_use_time_pref_name);
    if last_use_time.is_null() {
        return;
    }
    // `int answer = 0` في الأصل تُستبدل في كل فرع غير
    // راجع؛ صيغة التعبير هنا بالفروع والترتيب أنفسهما.
    let duration_days = clock.now().in_days_since(last_use_time);
    let duration_weeks = duration_days / 7;
    let answer = if duration_weeks < 4 {
        duration_weeks + 1
    } else if single_month_only {
        if duration_days <= 30 {
            4
        } else {
            // Do not record if past 30 days.
            return;
        }
    } else {
        let duration_months = duration_days / 30;
        if duration_months < 2 {
            5
        } else {
            6
        }
    };

    uma.uma_histogram_exact_linear(histogram_name, answer, 7);
}

/// يقابل `class PlaylistP3A`؛ الحقول تقابل `local_state_`
/// و`browser_first_run_time_` و`update_timer_`، وحدود
/// UMA و`WeeklyStorage` والساعة عند حدود الربط أعلى
/// الملف. النسخ والإسناد محذوفان في الأصل
/// (`= delete`)؛ هنا لا `Clone` ولا `Copy`.
pub struct PlaylistP3A<P, U, T, W, C>
where
    P: PrefService,
    U: UmaHistogramBoundary,
    T: WallClockTimer,
    W: WeeklyStorage,
    C: Clock,
{
    local_state: P,
    browser_first_run_time: Time,
    update_timer: T,
    uma: U,
    weekly_storage: W,
    clock: C,
}

impl<P, U, T, W, C> PlaylistP3A<P, U, T, W, C>
where
    P: PrefService,
    U: UmaHistogramBoundary,
    T: WallClockTimer,
    W: WeeklyStorage,
    C: Clock,
{
    /// يقابل `static RegisterLocalStatePrefs` بترتيبه
    /// حرفيًا.
    pub fn register_local_state_prefs(registry: &mut dyn PrefRegistrySimple) {
        registry.register_time_pref(K_PLAYLIST_FIRST_USAGE_TIME, Time::NULL);
        registry.register_time_pref(K_PLAYLIST_LAST_USAGE_TIME, Time::NULL);
        registry.register_boolean_pref(K_PLAYLIST_USED_SECOND_DAY, false);
        registry.register_list_pref(K_PLAYLIST_USAGE_WEEKLY_STORAGE);
    }

    /// يقابل المنشئ: `CHECK(local_state)` ثم `SetUpTimer()`
    /// ثم `Update(false)` بهذا الترتيب. فرع `CHECK` إيقاف
    /// فوري كما الأصل (SPEC-AR.md بند 19): غياب
    /// `local_state` مستحيل في بناء سليم لأن المستدعي
    /// يمرر خدمة prefs حية، واستبداله بقيمة افتراضية
    /// تغيير للسلوك.
    pub fn new(
        local_state: Option<P>,
        browser_first_run_time: Time,
        uma: U,
        update_timer: T,
        weekly_storage: W,
        clock: C,
    ) -> Self {
        let local_state = match local_state {
            Some(local_state) => local_state,
            None => panic!("CHECK failed: local_state"),
        };
        let mut playlist_p3a = PlaylistP3A {
            local_state,
            browser_first_run_time,
            update_timer,
            uma,
            weekly_storage,
            clock,
        };
        playlist_p3a.set_up_timer();
        playlist_p3a.update(false);
        playlist_p3a
    }

    /// يقابل `ReportNewUsage` بفروعها وترتيبها حرفيًا.
    pub fn report_new_usage(&mut self) {
        if self
            .local_state
            .get_time(K_PLAYLIST_FIRST_USAGE_TIME)
            .is_null()
        {
            let days_since_install = self
                .clock
                .now()
                .in_days_floored_since(self.browser_first_run_time);
            record_to_histogram_bucket(
                &mut self.uma,
                K_FIRST_TIME_OFFSET_HISTOGRAM_NAME,
                &K_FIRST_TIME_OFFSET_BUCKETS,
                days_since_install,
            );
        }
        record_feature_usage(
            &mut self.local_state,
            &self.clock,
            Some(K_PLAYLIST_FIRST_USAGE_TIME),
            K_PLAYLIST_LAST_USAGE_TIME,
        );
        self.update(true);
    }

    /// يقابل `SetUpTimer` الخاص.
    fn set_up_timer(&mut self) {
        self.update_timer.start(K_UPDATE_INTERVAL);
    }

    /// يقابل `Update` الخاص بترتيبه حرفيًا: أيام الأسبوع،
    /// ثم آخر استعمال، ثم عودة المستخدم الجديد
    /// (`write_to_histogram` و`active_users_only` صادقان)،
    /// ثم إعادة ضبط المؤقت. رد نداء المؤقت في الأصل؛ ربطه
    /// خلف حد [`WallClockTimer`].
    fn update(&mut self, new_usage: bool) {
        record_feature_days_in_week_used(
            &mut self.weekly_storage,
            &mut self.uma,
            new_usage,
            K_PLAYLIST_USAGE_WEEKLY_STORAGE,
            K_USAGE_DAYS_IN_WEEK_HISTOGRAM_NAME,
        );
        record_feature_last_usage_time_metric(
            &self.local_state,
            &self.clock,
            &mut self.uma,
            K_PLAYLIST_LAST_USAGE_TIME,
            K_LAST_USAGE_TIME_HISTOGRAM_NAME,
            // single_month_only: افتراضي الأصل `false`.
            false,
        );
        record_feature_new_user_returning(
            &mut self.local_state,
            &self.clock,
            &mut self.uma,
            K_PLAYLIST_FIRST_USAGE_TIME,
            K_PLAYLIST_LAST_USAGE_TIME,
            K_PLAYLIST_USED_SECOND_DAY,
            K_NEW_USER_RETURNING_HISTOGRAM_NAME,
            // write_to_histogram
            true,
            // active_users_only
            true,
        );
        self.set_up_timer();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::{Cell, RefCell};
    use std::collections::HashMap;
    use std::rc::Rc;

    /// بداية الزمن الوهمي: منتصف ليل يوم بعيد عن الصفر حتى
    /// لا يلتبس بالفراغ. يقابل بداية `MOCK_TIME` في الأصل
    /// بقدر ما تقرأه التوقعات (فروق بالأيام فقط).
    const START: Time = Time::from_micros_since_unix_epoch(20_000 * MICROS_PER_DAY);

    #[derive(Clone)]
    struct FakeClock {
        now: Rc<Cell<Time>>,
    }

    impl Clock for FakeClock {
        fn now(&self) -> Time {
            self.now.get()
        }
    }

    /// يقابل `TestingPrefServiceSimple` بقدر ما يستعمله
    /// اختبار الأصل و`RegisterLocalStatePrefs`: قيم وقت
    /// وboolean بافتراضيات التسجيل.
    #[derive(Default)]
    struct FakePrefService {
        times: HashMap<String, Time>,
        booleans: HashMap<String, bool>,
    }

    impl PrefService for FakePrefService {
        fn get_time(&self, path: &str) -> Time {
            self.times.get(path).copied().unwrap_or(Time::NULL)
        }
        fn set_time(&mut self, path: &str, value: Time) {
            self.times.insert(path.to_string(), value);
        }
        fn get_boolean(&self, path: &str) -> bool {
            self.booleans.get(path).copied().unwrap_or(false)
        }
        fn set_boolean(&mut self, path: &str, value: bool) {
            self.booleans.insert(path.to_string(), value);
        }
    }

    #[derive(Default)]
    struct FakeRegistry {
        registrations: Vec<String>,
        prefs: FakePrefService,
    }

    impl PrefRegistrySimple for FakeRegistry {
        fn register_time_pref(&mut self, name: &str, default_value: Time) {
            self.registrations.push(format!("time:{name}"));
            self.prefs.times.insert(name.to_string(), default_value);
        }
        fn register_boolean_pref(&mut self, name: &str, default_value: bool) {
            self.registrations.push(format!("boolean:{name}"));
            self.prefs.booleans.insert(name.to_string(), default_value);
        }
        fn register_list_pref(&mut self, name: &str) {
            self.registrations.push(format!("list:{name}"));
        }
    }

    type UmaSamples = Rc<RefCell<Vec<(String, i32, i32)>>>;

    #[derive(Default, Clone)]
    struct FakeUma {
        samples: UmaSamples,
    }

    impl UmaHistogramBoundary for FakeUma {
        fn uma_histogram_exact_linear(&mut self, name: &str, sample: i32, max: i32) {
            self.samples
                .borrow_mut()
                .push((name.to_string(), sample, max));
        }
    }

    impl FakeUma {
        /// يقابل `HistogramTester::ExpectTotalCount`.
        fn expect_total_count(&self, name: &str, count: usize) {
            assert_eq!(
                self.samples
                    .borrow()
                    .iter()
                    .filter(|(n, _, _)| n == name)
                    .count(),
                count,
                "ExpectTotalCount({name})"
            );
        }

        /// يقابل `HistogramTester::ExpectBucketCount`.
        fn expect_bucket_count(&self, name: &str, bucket: i32, count: usize) {
            assert_eq!(
                self.samples
                    .borrow()
                    .iter()
                    .filter(|(n, v, _)| n == name && *v == bucket)
                    .count(),
                count,
                "ExpectBucketCount({name}, {bucket})"
            );
        }

        /// يقابل `HistogramTester::ExpectUniqueSample`: كل
        /// العينات في bucket واحد وبعددها.
        fn expect_unique_sample(&self, name: &str, bucket: i32, count: usize) {
            self.expect_total_count(name, count);
            self.expect_bucket_count(name, bucket, count);
        }
    }

    #[derive(Default)]
    struct FakeTimer {
        starts: Rc<RefCell<Vec<Duration>>>,
    }

    impl WallClockTimer for FakeTimer {
        fn start(&mut self, interval: Duration) {
            self.starts.borrow_mut().push(interval);
        }
    }

    /// بديل اختبار لحد [`WeeklyStorage`]: نافذة سبعة أيام
    /// بسيطة (قيمة لكل يوم، والمجموع لما هو أحدث من سبعة
    /// أيام). ليس ترجمة `TimePeriodStorage` الأصلي.
    struct FakeWeeklyStorage {
        clock: FakeClock,
        daily_values: Vec<(Time, u64)>,
    }

    impl WeeklyStorage for FakeWeeklyStorage {
        fn replace_todays_value_if_greater(&mut self, value: u64) {
            let today = self.clock.now().local_midnight();
            match self.daily_values.iter_mut().find(|(day, _)| *day == today) {
                Some((_, existing)) => {
                    if value > *existing {
                        *existing = value;
                    }
                }
                None => self.daily_values.push((today, value)),
            }
        }

        fn get_weekly_sum(&self) -> u64 {
            let cutoff = self.clock.now().local_midnight().add_days(-7);
            self.daily_values
                .iter()
                .filter(|(day, _)| *day > cutoff)
                .map(|(_, value)| value)
                .sum()
        }
    }

    type TestP3A = PlaylistP3A<FakePrefService, FakeUma, FakeTimer, FakeWeeklyStorage, FakeClock>;

    /// يقابل `PlaylistP3AUnitTest` وإعداده: زمن وهمي،
    /// تسجيل prefs، وبناء `PlaylistP3A` بزمن أول تشغيل هو
    /// الآن الوهمي.
    struct Fixture {
        clock: FakeClock,
        uma: FakeUma,
        timer_starts: Rc<RefCell<Vec<Duration>>>,
        playlist_p3a: TestP3A,
    }

    impl Fixture {
        fn new() -> Self {
            let clock = FakeClock {
                now: Rc::new(Cell::new(START)),
            };
            let uma = FakeUma::default();
            let timer_starts = Rc::new(RefCell::new(Vec::new()));
            let mut registry = FakeRegistry::default();
            TestP3A::register_local_state_prefs(&mut registry);
            let playlist_p3a = PlaylistP3A::new(
                Some(registry.prefs),
                clock.now(),
                uma.clone(),
                FakeTimer {
                    starts: timer_starts.clone(),
                },
                FakeWeeklyStorage {
                    clock: clock.clone(),
                    daily_values: Vec::new(),
                },
                clock.clone(),
            );
            Fixture {
                clock,
                uma,
                timer_starts,
                playlist_p3a,
            }
        }

        /// يقابل `task_environment_.FastForwardBy(base::Days(n))`:
        /// تقدم يومًا يومًا وإطلاق رد نداء المؤقت اليومي
        /// (`Update(false)`) عند كل يوم.
        fn fast_forward_by_days(&mut self, days: i64) {
            for _ in 0..days {
                self.clock.now.set(self.clock.now().add_days(1));
                self.playlist_p3a.update(false);
            }
        }
    }

    /// انعكاس `TEST_F(PlaylistP3AUnitTest, LastUsageTime)`
    /// بنفس التوقعات والترتيب.
    #[test]
    fn last_usage_time() {
        let mut fixture = Fixture::new();
        fixture
            .uma
            .expect_total_count(K_LAST_USAGE_TIME_HISTOGRAM_NAME, 0);
        fixture.fast_forward_by_days(8);
        fixture
            .uma
            .expect_total_count(K_LAST_USAGE_TIME_HISTOGRAM_NAME, 0);

        fixture.playlist_p3a.report_new_usage();

        fixture
            .uma
            .expect_unique_sample(K_LAST_USAGE_TIME_HISTOGRAM_NAME, 1, 1);

        fixture.fast_forward_by_days(7);

        fixture
            .uma
            .expect_bucket_count(K_LAST_USAGE_TIME_HISTOGRAM_NAME, 2, 1);

        fixture.fast_forward_by_days(7);

        fixture
            .uma
            .expect_bucket_count(K_LAST_USAGE_TIME_HISTOGRAM_NAME, 3, 1);
    }

    /// انعكاس `TEST_F(PlaylistP3AUnitTest, DaysInWeekUsed)`
    /// بنفس التوقعات والترتيب.
    #[test]
    fn days_in_week_used() {
        let mut fixture = Fixture::new();
        fixture
            .uma
            .expect_total_count(K_USAGE_DAYS_IN_WEEK_HISTOGRAM_NAME, 0);
        fixture.fast_forward_by_days(8);
        fixture
            .uma
            .expect_total_count(K_USAGE_DAYS_IN_WEEK_HISTOGRAM_NAME, 0);

        fixture.playlist_p3a.report_new_usage();

        fixture
            .uma
            .expect_unique_sample(K_USAGE_DAYS_IN_WEEK_HISTOGRAM_NAME, 1, 1);

        fixture.fast_forward_by_days(2);

        fixture
            .uma
            .expect_unique_sample(K_USAGE_DAYS_IN_WEEK_HISTOGRAM_NAME, 1, 3);

        fixture.playlist_p3a.report_new_usage();
        fixture.playlist_p3a.report_new_usage();

        fixture
            .uma
            .expect_bucket_count(K_USAGE_DAYS_IN_WEEK_HISTOGRAM_NAME, 1, 5);

        fixture.fast_forward_by_days(1);
        fixture.playlist_p3a.report_new_usage();
        fixture
            .uma
            .expect_bucket_count(K_USAGE_DAYS_IN_WEEK_HISTOGRAM_NAME, 2, 1);

        fixture
            .uma
            .expect_total_count(K_USAGE_DAYS_IN_WEEK_HISTOGRAM_NAME, 7);

        fixture.fast_forward_by_days(7);

        fixture
            .uma
            .expect_total_count(K_USAGE_DAYS_IN_WEEK_HISTOGRAM_NAME, 13);

        fixture.fast_forward_by_days(7);

        // no new reports if not active
        fixture
            .uma
            .expect_total_count(K_USAGE_DAYS_IN_WEEK_HISTOGRAM_NAME, 13);
    }

    /// انعكاس `TEST_F(PlaylistP3AUnitTest, NewUserReturning)`
    /// بنفس التوقعات والترتيب.
    #[test]
    fn new_user_returning() {
        let mut fixture = Fixture::new();
        fixture
            .uma
            .expect_total_count(K_NEW_USER_RETURNING_HISTOGRAM_NAME, 0);
        fixture.fast_forward_by_days(8);
        fixture
            .uma
            .expect_total_count(K_NEW_USER_RETURNING_HISTOGRAM_NAME, 0);

        fixture.playlist_p3a.report_new_usage();

        fixture
            .uma
            .expect_unique_sample(K_NEW_USER_RETURNING_HISTOGRAM_NAME, 2, 1);
        fixture.playlist_p3a.report_new_usage();
        fixture
            .uma
            .expect_unique_sample(K_NEW_USER_RETURNING_HISTOGRAM_NAME, 2, 2);

        fixture.fast_forward_by_days(1);
        fixture.playlist_p3a.report_new_usage();

        fixture
            .uma
            .expect_bucket_count(K_NEW_USER_RETURNING_HISTOGRAM_NAME, 3, 1);

        fixture.fast_forward_by_days(7);

        fixture
            .uma
            .expect_bucket_count(K_NEW_USER_RETURNING_HISTOGRAM_NAME, 1, 2);
    }

    /// انعكاس `TEST_F(PlaylistP3AUnitTest,
    /// FirstTimeOffsetFirstWeek)` بنفس التوقعات والترتيب.
    #[test]
    fn first_time_offset_first_week() {
        let mut fixture = Fixture::new();
        fixture
            .uma
            .expect_total_count(K_FIRST_TIME_OFFSET_HISTOGRAM_NAME, 0);
        fixture.fast_forward_by_days(1);
        fixture
            .uma
            .expect_total_count(K_FIRST_TIME_OFFSET_HISTOGRAM_NAME, 0);

        fixture.playlist_p3a.report_new_usage();

        fixture
            .uma
            .expect_unique_sample(K_FIRST_TIME_OFFSET_HISTOGRAM_NAME, 1, 1);

        fixture.fast_forward_by_days(7);
        fixture.playlist_p3a.report_new_usage();

        fixture
            .uma
            .expect_unique_sample(K_FIRST_TIME_OFFSET_HISTOGRAM_NAME, 1, 1);
    }

    /// انعكاس `TEST_F(PlaylistP3AUnitTest,
    /// FirstTimeOffsetThirdWeek)` بنفس التوقعات والترتيب.
    #[test]
    fn first_time_offset_third_week() {
        let mut fixture = Fixture::new();
        fixture
            .uma
            .expect_total_count(K_FIRST_TIME_OFFSET_HISTOGRAM_NAME, 0);
        fixture.fast_forward_by_days(17);
        fixture
            .uma
            .expect_total_count(K_FIRST_TIME_OFFSET_HISTOGRAM_NAME, 0);

        fixture.playlist_p3a.report_new_usage();

        fixture
            .uma
            .expect_unique_sample(K_FIRST_TIME_OFFSET_HISTOGRAM_NAME, 3, 1);

        fixture.fast_forward_by_days(7);
        fixture.playlist_p3a.report_new_usage();

        fixture
            .uma
            .expect_unique_sample(K_FIRST_TIME_OFFSET_HISTOGRAM_NAME, 3, 1);
    }

    /// من عندنا: ترتيب تسجيل الـprefs وافتراضياتها، وبدء
    /// المؤقت مرتين في المنشئ بفاصل يوم كما الأصل، وأسماء
    /// الـhistograms حرفيًا.
    #[test]
    fn register_prefs_timer_and_names() {
        let mut registry = FakeRegistry::default();
        TestP3A::register_local_state_prefs(&mut registry);
        assert_eq!(
            registry.registrations,
            vec![
                "time:brave.playlist.first_usage_time",
                "time:brave.playlist.last_usage_time",
                "boolean:brave.playlist.used_second_day",
                "list:brave.playlist.usage_weekly_storage",
            ]
        );
        assert!(registry
            .prefs
            .get_time(K_PLAYLIST_FIRST_USAGE_TIME)
            .is_null());
        assert!(registry
            .prefs
            .get_time(K_PLAYLIST_LAST_USAGE_TIME)
            .is_null());
        assert!(!registry.prefs.get_boolean(K_PLAYLIST_USED_SECOND_DAY));

        let fixture = Fixture::new();
        // SetUpTimer في المنشئ ثم Update يعيد ضبطه في آخره.
        assert_eq!(fixture.timer_starts.borrow().len(), 2);
        assert!(fixture
            .timer_starts
            .borrow()
            .iter()
            .all(|d| *d == Duration::from_secs(24 * 60 * 60)));

        assert_eq!(
            K_LAST_USAGE_TIME_HISTOGRAM_NAME,
            "Brave.Playlist.LastUsageTime"
        );
        assert_eq!(
            K_FIRST_TIME_OFFSET_HISTOGRAM_NAME,
            "Brave.Playlist.FirstTimeOffset"
        );
        assert_eq!(
            K_USAGE_DAYS_IN_WEEK_HISTOGRAM_NAME,
            "Brave.Playlist.UsageDaysInWeek"
        );
        assert_eq!(
            K_NEW_USER_RETURNING_HISTOGRAM_NAME,
            "Brave.Playlist.NewUserReturning"
        );
    }

    /// فرع `CHECK(local_state)` الأصلي: غياب خدمة الـprefs
    /// إيقاف فوري كما الأصل (بند 19).
    #[test]
    #[should_panic(expected = "CHECK failed: local_state")]
    fn null_local_state_panics() {
        let clock = FakeClock {
            now: Rc::new(Cell::new(START)),
        };
        let _playlist_p3a: TestP3A = PlaylistP3A::new(
            None,
            START,
            FakeUma::default(),
            FakeTimer::default(),
            FakeWeeklyStorage {
                clock: clock.clone(),
                daily_values: Vec::new(),
            },
            clock,
        );
    }

    /// من عندنا: فراغ `base::Time()` ليس Unix epoch،
    /// والحساب عند الحدود مشبع لا فيض (في debug أيضًا).
    #[test]
    fn time_null_is_not_unix_epoch_and_arithmetic_saturates() {
        assert!(Time::NULL.is_null());
        assert!(Time::default().is_null());
        let unix_epoch = Time::from_micros_since_unix_epoch(0);
        assert!(!unix_epoch.is_null());
        assert_eq!(unix_epoch.micros_since_unix_epoch(), 0);
        assert_eq!(unix_epoch.local_midnight(), unix_epoch);
        assert_eq!(
            Time::NULL.micros_since_unix_epoch(),
            -WINDOWS_TO_UNIX_EPOCH_MICROS
        );

        let far_future = Time::from_micros_since_unix_epoch(i64::MAX);
        assert_eq!(far_future.add_days(1), far_future);
        assert_eq!(
            far_future.in_days_since(Time::NULL) as i64,
            i64::MAX / MICROS_PER_DAY
        );
        assert_eq!(
            far_future.in_days_floored_since(Time::NULL) as i64,
            i64::MAX / MICROS_PER_DAY
        );
        let far_past = Time::from_micros_since_unix_epoch(i64::MIN);
        assert_eq!(far_past.add_days(-1).micros_since_unix_epoch(), i64::MIN);
        assert_eq!(
            Time::NULL.in_days_since(far_future) as i64,
            -(i64::MAX / MICROS_PER_DAY)
        );
    }

    /// حالات فروع من عندنا: حدود الـbuckets، وفرع غياب اسم
    /// أول استعمال في `RecordFeatureUsage`، وفروع
    /// `LastUsageTime` بعد الشهر، وإجابة 4 في
    /// `NewUserReturning`.
    #[test]
    fn branch_cases() {
        // حدود lower_bound كما في bucket.h.
        assert_eq!(bucket_index(&K_FIRST_TIME_OFFSET_BUCKETS, 0), 0);
        assert_eq!(bucket_index(&K_FIRST_TIME_OFFSET_BUCKETS, 6), 1);
        assert_eq!(bucket_index(&K_FIRST_TIME_OFFSET_BUCKETS, 7), 2);
        assert_eq!(bucket_index(&K_FIRST_TIME_OFFSET_BUCKETS, 27), 4);
        assert_eq!(bucket_index(&K_FIRST_TIME_OFFSET_BUCKETS, 28), 5);
        assert_eq!(bucket_index(&K_DAYS_IN_WEEK_BUCKETS, 1), 1);
        assert_eq!(bucket_index(&K_DAYS_IN_WEEK_BUCKETS, 2), 1);
        assert_eq!(bucket_index(&K_DAYS_IN_WEEK_BUCKETS, 7), 4);

        // أول استعمال غائب الاسم: يُكتب آخر استعمال فقط،
        // وبمنتصف الليل.
        let mut prefs = FakePrefService::default();
        let noon = START.add_days(3).add_days(0);
        let noon = Time::from_micros_since_unix_epoch(
            noon.micros_since_unix_epoch() + 12 * 60 * 60 * 1_000_000,
        );
        record_feature_usage_at(&mut prefs, None, K_PLAYLIST_LAST_USAGE_TIME, noon);
        assert_eq!(
            prefs.get_time(K_PLAYLIST_LAST_USAGE_TIME),
            START.add_days(3)
        );
        assert!(prefs.get_time(K_PLAYLIST_FIRST_USAGE_TIME).is_null());

        // أول استعمال موجود لا يُستبدل.
        record_feature_usage_at(
            &mut prefs,
            Some(K_PLAYLIST_FIRST_USAGE_TIME),
            K_PLAYLIST_LAST_USAGE_TIME,
            START.add_days(5),
        );
        assert_eq!(
            prefs.get_time(K_PLAYLIST_FIRST_USAGE_TIME),
            START.add_days(5)
        );
        record_feature_usage_at(
            &mut prefs,
            Some(K_PLAYLIST_FIRST_USAGE_TIME),
            K_PLAYLIST_LAST_USAGE_TIME,
            START.add_days(6),
        );
        assert_eq!(
            prefs.get_time(K_PLAYLIST_FIRST_USAGE_TIME),
            START.add_days(5)
        );

        // LastUsageTime: 28-59 يومًا إجابة 5، و60+ إجابة 6،
        // وشهر واحد: حتى 30 إجابة 4 وبعده لا تسجيل.
        let clock = FakeClock {
            now: Rc::new(Cell::new(START.add_days(100))),
        };
        let mut uma = FakeUma::default();
        let mut prefs = FakePrefService::default();
        prefs.set_time(K_PLAYLIST_LAST_USAGE_TIME, START.add_days(100 - 28));
        record_feature_last_usage_time_metric(
            &prefs,
            &clock,
            &mut uma,
            K_PLAYLIST_LAST_USAGE_TIME,
            K_LAST_USAGE_TIME_HISTOGRAM_NAME,
            false,
        );
        uma.expect_bucket_count(K_LAST_USAGE_TIME_HISTOGRAM_NAME, 5, 1);
        prefs.set_time(K_PLAYLIST_LAST_USAGE_TIME, START.add_days(100 - 60));
        record_feature_last_usage_time_metric(
            &prefs,
            &clock,
            &mut uma,
            K_PLAYLIST_LAST_USAGE_TIME,
            K_LAST_USAGE_TIME_HISTOGRAM_NAME,
            false,
        );
        uma.expect_bucket_count(K_LAST_USAGE_TIME_HISTOGRAM_NAME, 6, 1);
        prefs.set_time(K_PLAYLIST_LAST_USAGE_TIME, START.add_days(100 - 30));
        record_feature_last_usage_time_metric(
            &prefs,
            &clock,
            &mut uma,
            K_PLAYLIST_LAST_USAGE_TIME,
            K_LAST_USAGE_TIME_HISTOGRAM_NAME,
            true,
        );
        uma.expect_bucket_count(K_LAST_USAGE_TIME_HISTOGRAM_NAME, 4, 1);
        prefs.set_time(K_PLAYLIST_LAST_USAGE_TIME, START.add_days(100 - 31));
        record_feature_last_usage_time_metric(
            &prefs,
            &clock,
            &mut uma,
            K_PLAYLIST_LAST_USAGE_TIME,
            K_LAST_USAGE_TIME_HISTOGRAM_NAME,
            true,
        );
        uma.expect_total_count(K_LAST_USAGE_TIME_HISTOGRAM_NAME, 3);

        // NewUserReturning إجابة 4: عودة في الأسبوع لا في
        // اليوم التالي، وبلا كتابة عند write_to_histogram
        // كاذبة، وإجابة 0 تُسجل إن لم يكن active_users_only.
        let clock = FakeClock {
            now: Rc::new(Cell::new(START.add_days(3))),
        };
        let mut uma = FakeUma::default();
        let mut prefs = FakePrefService::default();
        prefs.set_time(K_PLAYLIST_FIRST_USAGE_TIME, START);
        prefs.set_time(K_PLAYLIST_LAST_USAGE_TIME, START.add_days(3));
        record_feature_new_user_returning(
            &mut prefs,
            &clock,
            &mut uma,
            K_PLAYLIST_FIRST_USAGE_TIME,
            K_PLAYLIST_LAST_USAGE_TIME,
            K_PLAYLIST_USED_SECOND_DAY,
            K_NEW_USER_RETURNING_HISTOGRAM_NAME,
            true,
            true,
        );
        uma.expect_bucket_count(K_NEW_USER_RETURNING_HISTOGRAM_NAME, 4, 1);
        assert!(!prefs.get_boolean(K_PLAYLIST_USED_SECOND_DAY));

        let mut prefs = FakePrefService::default();
        record_feature_new_user_returning(
            &mut prefs,
            &clock,
            &mut uma,
            K_PLAYLIST_FIRST_USAGE_TIME,
            K_PLAYLIST_LAST_USAGE_TIME,
            K_PLAYLIST_USED_SECOND_DAY,
            K_NEW_USER_RETURNING_HISTOGRAM_NAME,
            false,
            false,
        );
        uma.expect_total_count(K_NEW_USER_RETURNING_HISTOGRAM_NAME, 1);
        record_feature_new_user_returning(
            &mut prefs,
            &clock,
            &mut uma,
            K_PLAYLIST_FIRST_USAGE_TIME,
            K_PLAYLIST_LAST_USAGE_TIME,
            K_PLAYLIST_USED_SECOND_DAY,
            K_NEW_USER_RETURNING_HISTOGRAM_NAME,
            true,
            false,
        );
        uma.expect_bucket_count(K_NEW_USER_RETURNING_HISTOGRAM_NAME, 0, 1);
    }
}
