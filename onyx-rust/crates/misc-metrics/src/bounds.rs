// Copyright (c) 2026 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! حدود Chromium/P3A التي يستدعيها مكوّن `misc_metrics`
//! فقط، بأسماء الأصل، بلا تنفيذ مخترع ولا وجهة إرسال
//! منسوخة صامتًا — ترجمة حرفية إلى Rust من brave-core
//! (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! وفق SPEC-AR.md بنود 13–20.
//!
//! لا ملف أصل واحد يقابل هذا الملف؛ هو تجميع واجهات
//! الحدود المستعملة في `components/misc_metrics/*`:
//! `base::Time`/`base::TimeDelta`/`base::WallClockTimer`،
//! `PrefService`/`PrefRegistrySimple`/`base::DictValue`،
//! `base::UmaHistogram*` و`UMA_HISTOGRAM_*`،
//! `p3a_utils::SetCustomAttribute`، ومخازن
//! `components/time_period_storage` (`WeeklyStorage`/
//! `MonthlyStorage`/`ISOWeeklyStorage`)، و`GURL` بقدر ما
//! يستعمله المكوّن. التنفيذات المرفقة هنا بدائل اختبار
//! فقط (ساعة وهمية، `TestingPrefService`،
//! `HistogramTester`، مخازن ذاكرية بنفس دلالات الفترة
//! الموثقة في ترويسات الأصل) وليست ربط Chromium
//! الإنتاجي؛ الربط الفعلي عيب صريح MISC-01 في
//! `docs/WAVE11-MISC-METRICS-AR.md`. لا طلب شبكة يخرج
//! من هذه الحزمة ولا تُرسل أي مقاييس لأي وجهة.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

/// يقابل `base::TimeDelta` بقدر ما يستعمله المكوّن:
/// ميكروثانية موقعة، وبنّاءات `Seconds/Minutes/Hours/Days`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct TimeDelta {
    micros: i64,
}

impl TimeDelta {
    pub const ZERO: TimeDelta = TimeDelta { micros: 0 };

    pub const fn seconds(n: i64) -> Self {
        TimeDelta {
            micros: n * 1_000_000,
        }
    }
    pub const fn minutes(n: i64) -> Self {
        TimeDelta {
            micros: n * 60 * 1_000_000,
        }
    }
    pub const fn hours(n: i64) -> Self {
        TimeDelta {
            micros: n * 60 * 60 * 1_000_000,
        }
    }
    pub const fn days(n: i64) -> Self {
        TimeDelta {
            micros: n * 24 * 60 * 60 * 1_000_000,
        }
    }
    pub const fn in_microseconds(self) -> i64 {
        self.micros
    }
    /// يقابل `InMinutes()` (اقتطاع نحو الصفر كما الأصل).
    pub const fn in_minutes(self) -> i64 {
        self.micros / (60 * 1_000_000)
    }
    /// يقابل `InDaysFloored()`.
    pub const fn in_days_floored(self) -> i64 {
        self.micros.div_euclid(24 * 60 * 60 * 1_000_000)
    }
}

impl std::ops::Add for TimeDelta {
    type Output = TimeDelta;
    fn add(self, rhs: TimeDelta) -> TimeDelta {
        TimeDelta {
            micros: self.micros + rhs.micros,
        }
    }
}

/// يقابل `base::Time` بقدر ما يستعمله المكوّن: ميكروثانية
/// منذ Unix epoch، و`NULL` هي الصفر كما `is_null()`.
/// المنطقة الزمنية المحلية حدّ ربط؛ `local_midnight` هنا
/// منتصف ليل UTC في بديل الاختبار فقط (عيب MISC-01).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct Time {
    micros_since_unix_epoch: i64,
}

impl Time {
    pub const NULL: Time = Time {
        micros_since_unix_epoch: 0,
    };

    pub const fn from_micros_since_unix_epoch(micros: i64) -> Self {
        Time {
            micros_since_unix_epoch: micros,
        }
    }
    pub const fn is_null(self) -> bool {
        self.micros_since_unix_epoch == 0
    }
    pub const fn in_microseconds_since_unix_epoch(self) -> i64 {
        self.micros_since_unix_epoch
    }
    /// رقم اليوم (UTC) منذ epoch؛ يستعمله بديل مخازن الفترة.
    pub const fn day_index(self) -> i64 {
        self.micros_since_unix_epoch
            .div_euclid(24 * 60 * 60 * 1_000_000)
    }
    /// يقابل `LocalMidnight()` عند حد الربط؛ بديل الاختبار
    /// يحسب منتصف ليل UTC (عيب MISC-01).
    pub const fn local_midnight(self) -> Time {
        Time {
            micros_since_unix_epoch: self.day_index() * 24 * 60 * 60 * 1_000_000,
        }
    }
}

impl std::ops::Add<TimeDelta> for Time {
    type Output = Time;
    fn add(self, rhs: TimeDelta) -> Time {
        Time {
            micros_since_unix_epoch: self.micros_since_unix_epoch + rhs.micros,
        }
    }
}

impl std::ops::Sub for Time {
    type Output = TimeDelta;
    fn sub(self, rhs: Time) -> TimeDelta {
        TimeDelta {
            micros: self.micros_since_unix_epoch - rhs.micros_since_unix_epoch,
        }
    }
}

/// حد `base::Time::Now()`: الساعة تُحقن حتى تُختبر
/// النوافذ الزمنية كما `MOCK_TIME` في اختبارات الأصل.
pub trait Clock {
    fn now(&self) -> Time;
}

/// بديل اختبار: ساعة وهمية قابلة للتقديم.
#[derive(Debug, Clone)]
pub struct FakeClock {
    now: Rc<RefCell<Time>>,
}

impl FakeClock {
    pub fn new(start: Time) -> Self {
        FakeClock {
            now: Rc::new(RefCell::new(start)),
        }
    }
    pub fn advance(&self, delta: TimeDelta) {
        let mut now = self.now.borrow_mut();
        *now = *now + delta;
    }
    pub fn set(&self, time: Time) {
        *self.now.borrow_mut() = time;
    }
}

impl Clock for FakeClock {
    fn now(&self) -> Time {
        *self.now.borrow()
    }
}

pub type ClockHandle = Rc<dyn Clock>;

/// يقابل قيمة `base::Value` بقدر ما يستعمله المكوّن في
/// قواميس الـprefs (أعداد وbool وdouble وقواميس متداخلة).
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Int(i32),
    Bool(bool),
    Double(f64),
    Dict(DictValue),
}

/// يقابل `base::DictValue` بقدر الاستعمال: `FindInt`/
/// `FindBool`/`FindDouble`/`FindDict`/`Set`/`EnsureDict`/
/// `empty` والتكرار بترتيب الإدخال الأصلي غير مضمون في
/// الأصل (`base::DictValue` خريطة)؛ هنا `BTreeMap`
/// بترتيب المفاتيح، وأثره الوحيد كسر تعادل
/// `std::ranges::max_element` في `menu_metrics` موثق
/// هناك وعيب MISC-02.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct DictValue {
    entries: BTreeMap<String, Value>,
}

impl DictValue {
    pub fn new() -> Self {
        DictValue::default()
    }
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
    pub fn set(&mut self, key: &str, value: Value) {
        self.entries.insert(key.to_string(), value);
    }
    pub fn find_int(&self, key: &str) -> Option<i32> {
        match self.entries.get(key) {
            Some(Value::Int(v)) => Some(*v),
            _ => None,
        }
    }
    pub fn find_bool(&self, key: &str) -> Option<bool> {
        match self.entries.get(key) {
            Some(Value::Bool(v)) => Some(*v),
            _ => None,
        }
    }
    pub fn find_double(&self, key: &str) -> Option<f64> {
        match self.entries.get(key) {
            // `FindDouble` في الأصل يقبل int وdouble معًا.
            Some(Value::Double(v)) => Some(*v),
            Some(Value::Int(v)) => Some(*v as f64),
            _ => None,
        }
    }
    pub fn find_dict(&self, key: &str) -> Option<&DictValue> {
        match self.entries.get(key) {
            Some(Value::Dict(d)) => Some(d),
            _ => None,
        }
    }
    /// يقابل `EnsureDict(key)`: قيمة غير قاموسية قائمة
    /// تُستبدل بقاموس فارغ، وقاموس قائم يبقى بمحتواه،
    /// ثم يُمرَّر القاموس إلى `f`. صيغة الـclosure تلغي
    /// `unreachable!` الذي لا مقابل CHECK له في الأصل
    /// (مراجعة R8-MISC-01، بندا 19/20: لا إيقاف بلا
    /// مقابل أصلي)؛ إرجاع `&mut` من variant يستحيل
    /// إثباته للمترجم بلا إيقاف أو unsafe.
    pub fn ensure_dict_with<R>(&mut self, key: &str, f: impl FnOnce(&mut DictValue) -> R) -> R {
        match self.entries.get_mut(key) {
            Some(Value::Dict(d)) => f(d),
            _ => {
                self.entries
                    .insert(key.to_string(), Value::Dict(DictValue::new()));
                self.ensure_dict_with(key, f)
            }
        }
    }
    pub fn iter(&self) -> impl Iterator<Item = (&String, &Value)> {
        self.entries.iter()
    }
}

/// قيمة pref مسجلة بقدر أنواع التسجيل في المكوّن.
#[derive(Debug, Clone, PartialEq)]
pub enum PrefValue {
    Bool(bool),
    String(String),
    Time(Time),
    TimeDelta(TimeDelta),
    Dict(DictValue),
    List,
}

/// حد `PrefRegistrySimple` بقدر ما يستعمله المكوّن.
pub trait PrefRegistrySimple {
    fn register_boolean_pref(&mut self, name: &str, default: bool);
    fn register_string_pref(&mut self, name: &str, default: &str);
    fn register_time_pref(&mut self, name: &str, default: Time);
    fn register_time_delta_pref(&mut self, name: &str, default: TimeDelta);
    fn register_dictionary_pref(&mut self, name: &str);
    fn register_list_pref(&mut self, name: &str);
}

/// حد `PrefService` بقدر ما يستعمله المكوّن، بأسماء
/// الأصل. `ScopedDictPrefUpdate` يقابله قراءة القاموس
/// وتعديله وإعادته بـ`set_dict` بنفس الأثر المرئي.
pub trait PrefService {
    fn get_boolean(&self, name: &str) -> bool;
    fn set_boolean(&mut self, name: &str, value: bool);
    fn get_string(&self, name: &str) -> String;
    fn set_string(&mut self, name: &str, value: &str);
    fn get_time(&self, name: &str) -> Time;
    fn set_time(&mut self, name: &str, value: Time);
    fn get_time_delta(&self, name: &str) -> TimeDelta;
    fn set_time_delta(&mut self, name: &str, value: TimeDelta);
    fn get_dict(&self, name: &str) -> DictValue;
    fn set_dict(&mut self, name: &str, value: DictValue);
    fn clear_pref(&mut self, name: &str);
    fn has_pref_path(&self, name: &str) -> bool;
}

pub type PrefHandle = Rc<RefCell<dyn PrefService>>;

/// بديل اختبار يقابل `TestingPrefServiceSimple`: قيم
/// افتراضية عند التسجيل، وقيم مستخدم فوقها، و`ClearPref`
/// يرجع للافتراضي، و`HasPrefPath` تعني وجود قيمة مستخدم.
#[derive(Debug, Default)]
pub struct TestingPrefService {
    defaults: BTreeMap<String, PrefValue>,
    user_values: BTreeMap<String, PrefValue>,
    /// سجل التسجيلات بترتيبها للتحقق في الاختبارات.
    pub registrations: Vec<(String, &'static str)>,
}

impl TestingPrefService {
    pub fn new() -> Self {
        TestingPrefService::default()
    }
    fn value(&self, name: &str) -> Option<&PrefValue> {
        self.user_values
            .get(name)
            .or_else(|| self.defaults.get(name))
    }
    fn register(&mut self, name: &str, kind: &'static str, default: PrefValue) {
        self.registrations.push((name.to_string(), kind));
        self.defaults.insert(name.to_string(), default);
    }
}

impl PrefRegistrySimple for TestingPrefService {
    fn register_boolean_pref(&mut self, name: &str, default: bool) {
        self.register(name, "boolean", PrefValue::Bool(default));
    }
    fn register_string_pref(&mut self, name: &str, default: &str) {
        self.register(name, "string", PrefValue::String(default.to_string()));
    }
    fn register_time_pref(&mut self, name: &str, default: Time) {
        self.register(name, "time", PrefValue::Time(default));
    }
    fn register_time_delta_pref(&mut self, name: &str, default: TimeDelta) {
        self.register(name, "time_delta", PrefValue::TimeDelta(default));
    }
    fn register_dictionary_pref(&mut self, name: &str) {
        self.register(name, "dictionary", PrefValue::Dict(DictValue::new()));
    }
    fn register_list_pref(&mut self, name: &str) {
        self.register(name, "list", PrefValue::List);
    }
}

impl PrefService for TestingPrefService {
    fn get_boolean(&self, name: &str) -> bool {
        match self.value(name) {
            Some(PrefValue::Bool(v)) => *v,
            _ => false,
        }
    }
    fn set_boolean(&mut self, name: &str, value: bool) {
        self.user_values
            .insert(name.to_string(), PrefValue::Bool(value));
    }
    fn get_string(&self, name: &str) -> String {
        match self.value(name) {
            Some(PrefValue::String(v)) => v.clone(),
            _ => String::new(),
        }
    }
    fn set_string(&mut self, name: &str, value: &str) {
        self.user_values
            .insert(name.to_string(), PrefValue::String(value.to_string()));
    }
    fn get_time(&self, name: &str) -> Time {
        match self.value(name) {
            Some(PrefValue::Time(v)) => *v,
            _ => Time::NULL,
        }
    }
    fn set_time(&mut self, name: &str, value: Time) {
        self.user_values
            .insert(name.to_string(), PrefValue::Time(value));
    }
    fn get_time_delta(&self, name: &str) -> TimeDelta {
        match self.value(name) {
            Some(PrefValue::TimeDelta(v)) => *v,
            _ => TimeDelta::ZERO,
        }
    }
    fn set_time_delta(&mut self, name: &str, value: TimeDelta) {
        self.user_values
            .insert(name.to_string(), PrefValue::TimeDelta(value));
    }
    fn get_dict(&self, name: &str) -> DictValue {
        match self.value(name) {
            Some(PrefValue::Dict(d)) => d.clone(),
            _ => DictValue::new(),
        }
    }
    fn set_dict(&mut self, name: &str, value: DictValue) {
        self.user_values
            .insert(name.to_string(), PrefValue::Dict(value));
    }
    fn clear_pref(&mut self, name: &str) {
        self.user_values.remove(name);
    }
    fn has_pref_path(&self, name: &str) -> bool {
        self.user_values.contains_key(name)
    }
}

/// حد تسجيل الـhistograms: `UMA_HISTOGRAM_BOOLEAN`/
/// `UMA_HISTOGRAM_EXACT_LINEAR`/`UMA_HISTOGRAM_ENUMERATION`
/// و`base::UmaHistogramExactLinear`. لا وجهة إرسال هنا؛
/// الربط الإنتاجي بـP3A/UMA عيب MISC-01 ولا يُنسخ
/// صامتًا.
pub trait UmaHistogramBoundary {
    fn uma_histogram_boolean(&mut self, name: &str, value: bool);
    fn uma_histogram_exact_linear(&mut self, name: &str, sample: i32, boundary: i32);
    /// `UMA_HISTOGRAM_ENUMERATION(name, enum)` حدّه
    /// `kMaxValue + 1` في الأصل.
    fn uma_histogram_enumeration(&mut self, name: &str, sample: i32, boundary: i32);
}

pub type HistogramHandle = Rc<RefCell<dyn UmaHistogramBoundary>>;

/// بديل اختبار يقابل `base::HistogramTester` بفحوصه
/// المستعملة في اختبارات الأصل. بوابة `#[cfg(test)]`
/// على البنية وimpls كلها (بند 20): الأصل
/// `ExpectTotalCount`/`ExpectBucketCount` فحصا EXPECT
/// اختباريان غير قاتلين في كود اختبار فقط
/// (components/misc_metrics/brave_search_metrics_unittest.cc:78,101)
/// ولا CHECK إنتاجي يقابلهما، فلا يُترجم هذا النوع
/// إنتاجيًا أصلًا؛ كل استعمالاته داخل الحزمة في وحدات
/// اختبار فقط ولا مستدعٍ إنتاجي له.
#[cfg(test)]
#[derive(Debug, Default)]
pub struct HistogramTester {
    samples: BTreeMap<String, Vec<i32>>,
    /// حدود آخر تسجيل لكل اسم، للتحقق عند الحاجة.
    pub boundaries: BTreeMap<String, i32>,
}

#[cfg(test)]
impl HistogramTester {
    pub fn new() -> Self {
        HistogramTester::default()
    }
    fn record(&mut self, name: &str, sample: i32, boundary: i32) {
        self.samples
            .entry(name.to_string())
            .or_default()
            .push(sample);
        self.boundaries.insert(name.to_string(), boundary);
    }
    pub fn expect_total_count(&self, name: &str, count: usize) {
        assert_eq!(
            self.samples.get(name).map_or(0, |v| v.len()),
            count,
            "ExpectTotalCount({name})"
        );
    }
    pub fn expect_bucket_count(&self, name: &str, bucket: i32, count: usize) {
        assert_eq!(
            self.get_bucket_count(name, bucket),
            count,
            "ExpectBucketCount({name}, {bucket})"
        );
    }
    pub fn expect_unique_sample(&self, name: &str, sample: i32, count: usize) {
        self.expect_bucket_count(name, sample, count);
        self.expect_total_count(name, count);
    }
    pub fn get_bucket_count(&self, name: &str, bucket: i32) -> usize {
        self.samples
            .get(name)
            .map_or(0, |v| v.iter().filter(|s| **s == bucket).count())
    }
}

#[cfg(test)]
impl UmaHistogramBoundary for HistogramTester {
    fn uma_histogram_boolean(&mut self, name: &str, value: bool) {
        self.record(name, i32::from(value), 2);
    }
    fn uma_histogram_exact_linear(&mut self, name: &str, sample: i32, boundary: i32) {
        self.record(name, sample, boundary);
    }
    fn uma_histogram_enumeration(&mut self, name: &str, sample: i32, boundary: i32) {
        self.record(name, sample, boundary);
    }
}

/// حد `p3a_utils::SetCustomAttribute(name, value)`.
pub trait CustomAttributesBoundary {
    fn set_custom_attribute(&mut self, name: &str, value: Option<&str>);
}

pub type CustomAttributesHandle = Rc<RefCell<dyn CustomAttributesBoundary>>;

/// بديل اختبار يقابل `p3a_utils::TestEventRelayObserver`
/// بقدر `GetCustomAttribute`.
#[derive(Debug, Default)]
pub struct TestEventRelayObserver {
    attributes: BTreeMap<String, Option<String>>,
}

impl TestEventRelayObserver {
    pub fn new() -> Self {
        TestEventRelayObserver::default()
    }
    pub fn get_custom_attribute(&self, name: &str) -> Option<&str> {
        self.attributes.get(name).and_then(|v| v.as_deref())
    }
}

impl CustomAttributesBoundary for TestEventRelayObserver {
    fn set_custom_attribute(&mut self, name: &str, value: Option<&str>) {
        self.attributes
            .insert(name.to_string(), value.map(str::to_string));
    }
}

/// حد `base::WallClockTimer::Start(FROM_HERE, fire_time,
/// callback)`: الجدولة تُسجَّل ولا تُنفَّذ هنا؛ تنفيذ
/// الـcallback عند حلول الوقت ربط إنتاجي (عيب MISC-01)،
/// والاختبارات تستدعي دالة التحديث نفسها بترتيب الأصل.
pub trait WallClockTimerBoundary {
    fn start_at(&mut self, fire_time: Time);
}

pub type TimerHandle = Rc<RefCell<dyn WallClockTimerBoundary>>;

/// بديل اختبار يسجل أوقات الإطلاق المطلوبة بترتيبها.
#[derive(Debug, Default)]
pub struct FakeWallClockTimer {
    pub starts: Vec<Time>,
}

impl FakeWallClockTimer {
    pub fn new() -> Self {
        FakeWallClockTimer::default()
    }
}

impl WallClockTimerBoundary for FakeWallClockTimer {
    fn start_at(&mut self, fire_time: Time) {
        self.starts.push(fire_time);
    }
}

/// مخزن فترة ذاكري لبدائل الاختبار: قيم يومية، والمجموع
/// على آخر `period_days` يومًا شاملًا اليوم (قيمة عمرها
/// `period_days` يومًا بالضبط خرجت من الفترة) — دلالات
/// `TimePeriodStorage` الموثقة في ترويسات
/// `components/time_period_storage` بقدر ما تثبته
/// اختبارات هذا المكوّن. ترجمة ذلك المكوّن نفسه ليست
/// ملكية هذه الموجة (عيب MISC-03).
#[derive(Clone)]
pub struct DailyValues {
    period_days: i64,
    clock: ClockHandle,
    values: BTreeMap<i64, u64>,
}

impl DailyValues {
    pub fn new(period_days: i64, clock: ClockHandle) -> Self {
        DailyValues {
            period_days,
            clock,
            values: BTreeMap::new(),
        }
    }
    fn today(&self) -> i64 {
        self.clock.now().day_index()
    }
    pub fn add_delta(&mut self, delta: u64) {
        *self.values.entry(self.today()).or_insert(0) += delta;
    }
    pub fn sub_delta(&mut self, mut delta: u64) {
        // الأصل (time_period_storage.cc:104-115) يطرح
        // عبر أيام الفترة بدءًا باليوم ثم الأقدم، لا من
        // اليوم وحده (مراجعة R8-MISC-07).
        let today = self.today();
        for day in (today - self.period_days + 1..=today).rev() {
            if delta == 0 {
                break;
            }
            if let Some(value) = self.values.get_mut(&day) {
                let day_delta = (*value).min(delta);
                *value -= day_delta;
                delta -= day_delta;
            }
        }
    }
    pub fn replace_todays_value_if_greater(&mut self, value: u64) {
        let entry = self.values.entry(self.today()).or_insert(0);
        if value > *entry {
            *entry = value;
        }
    }
    pub fn get_period_sum(&self) -> u64 {
        let today = self.today();
        self.values
            .iter()
            .filter(|(day, _)| today - **day < self.period_days && **day <= today)
            .map(|(_, v)| *v)
            .sum()
    }
    pub fn get_period_sum_in_time_range(&self, start: Time, end: Time) -> u64 {
        self.values
            .iter()
            .filter(|(day, _)| **day >= start.day_index() && **day <= end.day_index())
            .map(|(_, v)| *v)
            .sum()
    }
    /// مجموع أيام في مجال أرقام أيام شامل الطرفين؛
    /// يستعمله بديل `ISOWeeklyStorage`.
    pub fn sum_day_range(&self, first_day: i64, last_day: i64) -> u64 {
        self.values
            .iter()
            .filter(|(day, _)| **day >= first_day && **day <= last_day)
            .map(|(_, v)| *v)
            .sum()
    }
    pub fn clear(&mut self) {
        self.values.clear();
    }
}

/// حد `WeeklyStorage` (`kDaysInWeek = 7`) بقدر الاستعمال.
pub trait WeeklyStorageBoundary {
    fn add_delta(&mut self, delta: u64);
    fn sub_delta(&mut self, delta: u64);
    fn get_weekly_sum(&self) -> u64;
    fn get_period_sum_in_time_range(&self, start: Time, end: Time) -> u64;
}

/// بديل اختبار لـ`WeeklyStorage`.
#[derive(Clone)]
pub struct FakeWeeklyStorage {
    inner: DailyValues,
    /// اسم الـpref (والمفتاح داخل القاموس إن وجد) كما
    /// يُمرَّر لمنشئ الأصل، للتحقق في الاختبارات.
    pub pref_name: String,
    pub dict_key: Option<String>,
}

impl FakeWeeklyStorage {
    pub fn new(clock: ClockHandle, pref_name: &str) -> Self {
        FakeWeeklyStorage {
            inner: DailyValues::new(7, clock),
            pref_name: pref_name.to_string(),
            dict_key: None,
        }
    }
    pub fn with_dict_key(clock: ClockHandle, pref_name: &str, dict_key: &str) -> Self {
        FakeWeeklyStorage {
            inner: DailyValues::new(7, clock),
            pref_name: pref_name.to_string(),
            dict_key: Some(dict_key.to_string()),
        }
    }
}

impl WeeklyStorageBoundary for FakeWeeklyStorage {
    fn add_delta(&mut self, delta: u64) {
        self.inner.add_delta(delta);
    }
    fn sub_delta(&mut self, delta: u64) {
        self.inner.sub_delta(delta);
    }
    fn get_weekly_sum(&self) -> u64 {
        self.inner.get_period_sum()
    }
    fn get_period_sum_in_time_range(&self, start: Time, end: Time) -> u64 {
        self.inner.get_period_sum_in_time_range(start, end)
    }
}

/// حد `MonthlyStorage` (`kAverageDaysInMonth = 30`).
pub trait MonthlyStorageBoundary {
    fn add_delta(&mut self, delta: u64);
    fn get_monthly_sum(&self) -> u64;
}

/// بديل اختبار لـ`MonthlyStorage`.
#[derive(Clone)]
pub struct FakeMonthlyStorage {
    inner: DailyValues,
    pub pref_name: String,
}

impl FakeMonthlyStorage {
    pub fn new(clock: ClockHandle, pref_name: &str) -> Self {
        FakeMonthlyStorage {
            inner: DailyValues::new(30, clock),
            pref_name: pref_name.to_string(),
        }
    }
}

impl MonthlyStorageBoundary for FakeMonthlyStorage {
    fn add_delta(&mut self, delta: u64) {
        self.inner.add_delta(delta);
    }
    fn get_monthly_sum(&self) -> u64 {
        self.inner.get_period_sum()
    }
}

/// حد `ISOWeeklyStorage` (`kRecordPeriodDays = 14`) بقدر
/// الاستعمال في `general_browser_usage`.
pub trait IsoWeeklyStorageBoundary {
    fn replace_todays_value_if_greater(&mut self, value: u64);
    fn get_last_iso_week_sum(&self) -> u64;
}

/// بديل اختبار لـ`ISOWeeklyStorage`: مجموع الاثنين إلى
/// الأحد من الأسبوع الماضي كما `GetLastISOWeekSum`/
/// `GetLastMondayTime` في الأصل (بتوقيت UTC هنا،
/// عيب MISC-01 للمنطقة الزمنية).
#[derive(Clone)]
pub struct FakeIsoWeeklyStorage {
    inner: DailyValues,
    clock: ClockHandle,
    pub pref_name: String,
}

impl FakeIsoWeeklyStorage {
    pub fn new(clock: ClockHandle, pref_name: &str) -> Self {
        FakeIsoWeeklyStorage {
            inner: DailyValues::new(14, clock.clone()),
            clock,
            pref_name: pref_name.to_string(),
        }
    }
    /// رقم يوم اثنين الأسبوع الحالي كما `GetLastMondayTime(0)`.
    fn last_monday_day_index(&self) -> i64 {
        let today = self.clock.now().day_index();
        // 1970-01-01 خميس؛ day_of_week: الأحد=0 .. السبت=6.
        let day_of_week = (today + 4).rem_euclid(7);
        let days_after_monday = if day_of_week >= 1 { day_of_week - 1 } else { 6 };
        today - days_after_monday
    }
}

impl IsoWeeklyStorageBoundary for FakeIsoWeeklyStorage {
    fn replace_todays_value_if_greater(&mut self, value: u64) {
        self.inner.replace_todays_value_if_greater(value);
    }
    fn get_last_iso_week_sum(&self) -> u64 {
        let monday = self.last_monday_day_index();
        self.inner.sum_day_range(monday - 7, monday - 1)
    }
}

/// حد `GURL` بقدر ما يستعمله المكوّن: `host()`/`path()`/
/// `has_query()`/`spec()`/`is_empty()`/`is_valid()`/
/// `SchemeIsHTTPOrHTTPS()`. التحليل هنا حد أدنى لروابط
/// `scheme://host/path?query` و`about:blank`؛ تحليل
/// Chromium الكامل ربط إنتاجي (عيب MISC-01).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Gurl {
    spec: String,
    scheme: String,
    host: String,
    path: String,
    has_query: bool,
    is_valid: bool,
}

impl Gurl {
    pub fn new(spec: &str) -> Self {
        if spec.is_empty() {
            return Gurl::default();
        }
        if let Some(rest) = spec.strip_prefix("about:") {
            return Gurl {
                spec: spec.to_string(),
                scheme: "about".to_string(),
                host: String::new(),
                path: rest.to_string(),
                has_query: false,
                is_valid: true,
            };
        }
        let Some((scheme, rest)) = spec.split_once("://") else {
            return Gurl {
                spec: spec.to_string(),
                ..Gurl::default()
            };
        };
        let (host, tail) = match rest.find('/') {
            Some(i) => (&rest[..i], &rest[i..]),
            None => (rest, ""),
        };
        let (path, has_query) = match tail.split_once('?') {
            Some((p, q)) => (p.to_string(), !q.is_empty()),
            None => (tail.to_string(), false),
        };
        Gurl {
            spec: spec.to_string(),
            scheme: scheme.to_string(),
            host: host.to_string(),
            path,
            has_query,
            is_valid: !host.is_empty(),
        }
    }
    pub fn spec(&self) -> &str {
        &self.spec
    }
    pub fn host(&self) -> &str {
        &self.host
    }
    pub fn path(&self) -> &str {
        &self.path
    }
    pub fn has_query(&self) -> bool {
        self.has_query
    }
    pub fn is_empty(&self) -> bool {
        self.spec.is_empty()
    }
    pub fn is_valid(&self) -> bool {
        self.is_valid
    }
    pub fn scheme_is_http_or_https(&self) -> bool {
        self.scheme == "http" || self.scheme == "https"
    }
}

/// مجموعة أسماء مسجلة للتحقق من عدم تكرار التسجيل في
/// الاختبارات عند الحاجة.
pub type RegisteredNames = BTreeSet<String>;

#[cfg(test)]
mod tests {
    use super::*;

    // مراجعة R8-MISC-01: EnsureDict بلا unreachable.
    #[test]
    fn ensure_dict_replaces_non_dict_and_preserves_dict() {
        let mut root = DictValue::new();
        root.set("fbmd", Value::Int(7));
        assert!(root.ensure_dict_with("fbmd", |d| d.is_empty()));
        root.ensure_dict_with("fbmd", |d| {
            d.set("download_stripped", Value::Int(3));
        });
        assert_eq!(
            root.ensure_dict_with("fbmd", |d| d.find_int("download_stripped")),
            Some(3)
        );
        assert!(root.ensure_dict_with("new_key", |d| d.is_empty()));
    }

    // مراجعة R8-MISC-07: SubDelta عبر أيام الفترة.
    #[test]
    fn sub_delta_spans_period_days_newest_first() {
        let clock = FakeClock::new(Time::from_micros_since_unix_epoch(1_700_000_000_000_000));
        let handle: ClockHandle = Rc::new(clock.clone());
        let mut storage = FakeWeeklyStorage::new(handle, "pref");
        storage.add_delta(5);
        clock.advance(TimeDelta::days(1));
        storage.add_delta(1);
        storage.sub_delta(3);
        // اليوم 1 -> 0، ثم الأمس 5 -> 3؛ المجموع 3.
        assert_eq!(storage.get_weekly_sum(), 3);
        storage.sub_delta(100);
        assert_eq!(storage.get_weekly_sum(), 0);
    }
}
