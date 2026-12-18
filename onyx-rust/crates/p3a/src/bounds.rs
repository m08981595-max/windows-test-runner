// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! حدود Chromium المشتركة لوحدات هذه الحزمة — ليست ترجمة
//! لملف Brave واحد، بل أنواع وواجهات رمزية بأسماء الأصل
//! للأنواع التي تستدعيها الوحدات المترجمة من Chromium
//! (ليست في لقطة brave-core، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b`):
//! `base::Feature`/`base::FeatureList`
//! (`base/feature_list.h`)، و`base::Value`/`DictValue`/
//! `ListValue` (`base/values.h`)، و`PrefService`/
//! `PrefRegistrySimple` (`components/prefs/`)،
//! و`base::CommandLine` (`base/command_line.h`)،
//! و`base::Time`/`base::TimeDelta` (`base/time/time.h`)،
//! و`base::UmaHistogramExactLinear`
//! (`base/metrics/histogram_functions.h`).
//! لا تنفيذ مخترع لسلوك Chromium هنا: العمليات المعلنة هي
//! فقط ما تستدعيه الوحدات المترجمة، والتنفيذ الحقيقي
//! (field trials، تخزين الـprefs وسياساتها، المنطقة
//! الزمنية المحلية وDST، تسجيل الـhistograms وإرسالها)
//! عند حد الربط بـChromium. بديل الاختبار أسفل الملف يقابل
//! `TestingPrefServiceSimple` بقدر ما تستعمله اختبارات
//! الأصل المنعكسة فقط.
//!
//! عيوب مطابقة صريحة في هذا الحد:
//! - `base::Value` الكامل (null وdouble وbinary وغيرها)
//!   غير ممثل؛ [`Value`] فيه فقط الأنواع التي تستعملها
//!   الوحدات المترجمة واختباراتها المنعكسة (bool وint
//!   وstring وlist وdict)، زائد [`Value::Time`] تمثيلًا
//!   حدّيًا لقيمة `base::TimeToValue`/`base::ValueToTime`
//!   (`base/json/values_util.h`، ليست في اللقطة) التي يخزن
//!   بها الأصل تواريخ التفعيل في قاموس pref؛ صيغة
//!   التسلسل الفعلية عند حد الربط ولا تُدّعى هنا.
//! - `base::DictValue` في الأصل خريطة مرتبة بالمفتاح؛
//!   [`DictValue`] هنا `BTreeMap` بنفس الترتيب المرئي
//!   والمساواة، بلا ادعاء تطابق التمثيل الداخلي.
//! - `ScopedDictPrefUpdate` في الأصل RAII يكتب ويُشعر
//!   المراقبين عند التدمير؛
//!   [`PrefService::scoped_dict_pref_update`] يعيد مرجعًا
//!   قابلًا للتعديل فقط، والإشعار عند حد الربط.
//! - `base::Time` داخليًا ميكروثوانٍ منذ 1601-01-01 كما
//!   الأصل، فصفرها هو الفراغ (`is_null`) وUnix epoch وقت
//!   حقيقي غير فارغ. `LocalExplode`/`FromLocalExploded`/
//!   `LocalMidnight` هنا بتوقيت UTC؛ المنطقة الزمنية
//!   المحلية وDST خلف حد الربط، فيتغير ناتج الدوال
//!   المعتمدة على المحلي خارج UTC حتى الربط. حساب
//!   التقويم (ميلادي استباقي) ومديات
//!   `Exploded::HasValidValues` إعادة بناء لدلالة
//!   Chromium غير الموجودة في اللقطة، لا ترجمة لملفها.
//! - `base::Time::Now()` عالمي في الأصل؛ هنا حد [`Clock`]
//!   يمرَّر صراحة للدوال المستدعية له، فتختلف توقيعاتها
//!   عن الأصل بوسيط الساعة فقط.

use std::collections::BTreeMap;

/// تعريف feature بقدر ما تقرأه الوحدات المترجمة من
/// `base::Feature`: رمز الأصل واسمه النصي إن ورد في
/// الأصل وافتراضي التفعيل.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BaseFeature {
    /// رمز الأصل كما في `BASE_FEATURE(...)` حرفيًا.
    pub symbol: &'static str,
    /// الاسم النصي كما في الأصل حرفيًا.
    pub name: &'static str,
    /// `base::FEATURE_ENABLED_BY_DEFAULT` يقابله `true` و
    /// `base::FEATURE_DISABLED_BY_DEFAULT` يقابله `false`.
    pub enabled_by_default: bool,
}

/// حد `base::FeatureList::IsEnabled` (Chromium، ليست في
/// اللقطة): القيمة الحالية للـfeature عند حد الربط.
pub trait FeatureList {
    /// يقابل `base::FeatureList::IsEnabled(feature)`.
    fn is_enabled(&self, feature: &BaseFeature) -> bool;
}

/// قيمة `base::Value` بقدر الأنواع المستعملة في الوحدات
/// المترجمة واختباراتها المنعكسة فقط (انظر رأس الملف).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Value {
    Bool(bool),
    Int(i64),
    String(String),
    List(ListValue),
    Dict(DictValue),
    /// تمثيل حدّي لقيمة `base::TimeToValue` (انظر الرأس).
    Time(Time),
}

impl Value {
    /// يقابل `value.is_bool()`.
    pub fn is_bool(&self) -> bool {
        matches!(self, Value::Bool(_))
    }

    /// يقابل `value.is_string()`.
    pub fn is_string(&self) -> bool {
        matches!(self, Value::String(_))
    }

    /// يقابل `value.is_list()`.
    pub fn is_list(&self) -> bool {
        matches!(self, Value::List(_))
    }

    /// يقابل `value.GetBool()`؛ لا يُستدعى في الأصل إلا
    /// بعد `is_bool()`.
    pub fn get_bool(&self) -> bool {
        // DCHECK(is_bool) في الأصل: debug_assert هنا،
        // وسلوك release غير معرف في الأصل.
        debug_assert!(self.is_bool(), "GetBool on non-bool base::Value");
        match self {
            Value::Bool(value) => *value,
            _ => false,
        }
    }

    /// يقابل `value.GetString()`؛ لا يُستدعى في الأصل إلا
    /// بعد `is_string()`.
    pub fn get_string(&self) -> &str {
        debug_assert!(self.is_string(), "GetString on non-string base::Value");
        match self {
            Value::String(value) => value,
            _ => "",
        }
    }

    /// يقابل `value.GetList()`؛ لا يُستدعى في الأصل إلا
    /// بعد `is_list()`.
    pub fn get_list(&self) -> &ListValue {
        debug_assert!(self.is_list(), "GetList on non-list base::Value");
        match self {
            Value::List(value) => value,
            _ => {
                static EMPTY: std::sync::OnceLock<ListValue> = std::sync::OnceLock::new();
                EMPTY.get_or_init(ListValue::new)
            }
        }
    }
}

impl From<bool> for Value {
    fn from(value: bool) -> Self {
        Value::Bool(value)
    }
}

impl From<i64> for Value {
    fn from(value: i64) -> Self {
        Value::Int(value)
    }
}

impl From<i32> for Value {
    fn from(value: i32) -> Self {
        Value::Int(i64::from(value))
    }
}

impl From<&str> for Value {
    fn from(value: &str) -> Self {
        Value::String(value.to_string())
    }
}

impl From<String> for Value {
    fn from(value: String) -> Self {
        Value::String(value)
    }
}

impl From<ListValue> for Value {
    fn from(value: ListValue) -> Self {
        Value::List(value)
    }
}

impl From<DictValue> for Value {
    fn from(value: DictValue) -> Self {
        Value::Dict(value)
    }
}

/// يقابل `base::ListValue` بقدر ما تستعمله الوحدات
/// المترجمة: `Append` المتسلسل والمرور والحجم والوصول
/// المحروس بـ`get`. لا `impl Index` (بند 20):
/// `base::ListValue::operator[]` في Chromium خارج
/// اللقطة ولا دليل CHECK/DCHECK عليه فيها، ففهرسة
/// عامة منهية إنتاجيًا عند التجاوز تعميم للإيقاف بلا
/// مقابل أصلي؛ مستدعي الفهرسة السابق محروس في الأصل
/// (components/p3a/metric_config.cc:122-126) ويُترجم
/// بتكرار لا يفهرس.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ListValue {
    items: Vec<Value>,
}

impl ListValue {
    /// يقابل `base::ListValue()` الفارغ.
    pub fn new() -> Self {
        ListValue::default()
    }

    /// يقابل `ListValue().Append(value)` على قيمة مؤقتة:
    /// يضيف العنصر ويعيد القائمة ليتسلسل كما في الأصل.
    pub fn append(mut self, value: impl Into<Value>) -> Self {
        self.items.push(value.into());
        self
    }

    /// يقابل `list.size()`.
    pub fn size(&self) -> usize {
        self.items.len()
    }

    /// يقابل المرور على `value.GetList()`.
    pub fn iter(&self) -> std::slice::Iter<'_, Value> {
        self.items.iter()
    }

    /// وصول محروس بموضع: `None` خارج الحد بلا إنهاء
    /// (بند 20؛ لا مقابل CHECK موثق لـ`operator[]`
    /// الأصلي في اللقطة).
    pub fn get(&self, index: usize) -> Option<&Value> {
        self.items.get(index)
    }
}

/// يقابل `base::DictValue` بقدر ما تستعمله الوحدات
/// المترجمة: `Set` المتسلسل و`Find` و`FindString` و
/// `contains` و`erase` والمرور بالمفاتيح.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DictValue {
    entries: BTreeMap<String, Value>,
}

impl DictValue {
    /// يقابل `base::DictValue()` الفارغ.
    pub fn new() -> Self {
        DictValue::default()
    }

    /// يقابل `DictValue().Set(key, value)` على قيمة
    /// مؤقتة: يضع المدخل ويعيد القاموس ليتسلسل كما في
    /// الأصل.
    pub fn set(mut self, key: &str, value: impl Into<Value>) -> Self {
        self.entries.insert(key.to_string(), value.into());
        self
    }

    /// يقابل `dict.Set(key, value)` على قيمة قائمة (كما
    /// في `ScopedDictPrefUpdate::operator->()->Set(...)`).
    pub fn set_in_place(&mut self, key: &str, value: impl Into<Value>) {
        self.entries.insert(key.to_string(), value.into());
    }

    /// يقابل `dict.Find(key)`.
    pub fn find(&self, key: &str) -> Option<&Value> {
        self.entries.get(key)
    }

    /// يقابل `FindString(key)`: `Some` إن وجد المفتاح
    /// وقيمته string، و`None` غير ذلك.
    pub fn find_string(&self, key: &str) -> Option<&str> {
        match self.entries.get(key) {
            Some(Value::String(value)) => Some(value),
            _ => None,
        }
    }

    /// يقابل `dict.contains(key)`.
    pub fn contains(&self, key: &str) -> bool {
        self.entries.contains_key(key)
    }

    /// يقابل `dict.erase(key)`؛ يعيد هل كان موجودًا.
    pub fn erase(&mut self, key: &str) -> bool {
        self.entries.remove(key).is_some()
    }

    /// مفاتيح القاموس بترتيبها المرئي في الأصل.
    pub fn keys(&self) -> impl Iterator<Item = &str> {
        self.entries.keys().map(String::as_str)
    }
}

/// يقابل `base::TimeToValue(time)` عند الحد (انظر الرأس).
pub fn time_to_value(time: Time) -> Value {
    Value::Time(time)
}

/// يقابل `base::ValueToTime(value)` عند الحد: `Some` إن
/// كانت القيمة تمثيل وقت، و`None` غير ذلك.
pub fn value_to_time(value: &Value) -> Option<Time> {
    match value {
        Value::Time(time) => Some(*time),
        _ => None,
    }
}

/// حد `PrefRegistrySimple` بقدر ما تستدعيه الوحدات
/// المترجمة.
pub trait PrefRegistrySimple {
    /// يقابل `RegisterDictionaryPref(path, default_value)`.
    /// الصيغة بلا وسيط افتراضي في الأصل
    /// (`RegisterDictionaryPref(path)`) افتراضيها قاموس
    /// فارغ في Chromium، فيمرَّر `DictValue::new()`
    /// صراحة.
    fn register_dictionary_pref(&mut self, path: &str, default_value: DictValue);
    /// يقابل `RegisterBooleanPref(path, default_value)`.
    fn register_boolean_pref(&mut self, path: &str, default_value: bool);
    /// يقابل `RegisterStringPref(path, default_value)`.
    fn register_string_pref(&mut self, path: &str, default_value: &str);
    /// يقابل `RegisterIntegerPref(path, default_value)`.
    fn register_integer_pref(&mut self, path: &str, default_value: i32);
    /// يقابل `RegisterTimePref(path, default_value)`.
    fn register_time_pref(&mut self, path: &str, default_value: Time);
    /// يقابل `RegisterListPref(path)` بافتراضي قائمة
    /// فارغة.
    fn register_list_pref(&mut self, path: &str);
}

/// حد `PrefService` بقدر ما تستدعيه الوحدات المترجمة.
pub trait PrefService {
    /// يقابل `GetDict(path)`.
    fn get_dict(&self, path: &str) -> &DictValue;
    /// يقابل `GetBoolean(path)`.
    fn get_boolean(&self, path: &str) -> bool;
    /// يقابل `SetBoolean(path, value)`.
    fn set_boolean(&mut self, path: &str, value: bool);
    /// يقابل `GetString(path)`.
    fn get_string(&self, path: &str) -> String;
    /// يقابل `SetString(path, value)`.
    fn set_string(&mut self, path: &str, value: &str);
    /// يقابل `GetInteger(path)`.
    fn get_integer(&self, path: &str) -> i32;
    /// يقابل `SetInteger(path, value)`.
    fn set_integer(&mut self, path: &str, value: i32);
    /// يقابل `GetTime(path)`.
    fn get_time(&self, path: &str) -> Time;
    /// يقابل `SetTime(path, value)`.
    fn set_time(&mut self, path: &str, value: Time);
    /// يقابل `HasPrefPath(path)`: صادقة إن وجدت قيمة
    /// مستخدم مضبوطة، لا لمجرد التسجيل بافتراضي.
    fn has_pref_path(&self, path: &str) -> bool;
    /// يقابل `ScopedDictPrefUpdate(prefs, path)` ثم
    /// `operator->()`: مرجع قابل للتعديل لقاموس الـpref،
    /// يُنشأ من الافتراضي المسجل إن لم توجد قيمة مستخدم.
    /// إشعار المراقبين عند تدمير الـRAII في الأصل عند حد
    /// الربط (انظر رأس الملف).
    fn scoped_dict_pref_update(&mut self, path: &str) -> &mut DictValue;
    /// يقابل `ClearPref(path)`: مسح قيمة المستخدم
    /// والعودة للافتراضي المسجل.
    fn clear_pref(&mut self, path: &str);
}

/// حد `base::CommandLine` بقدر ما تستدعيه الوحدات
/// المترجمة (`ForCurrentProcess()` عند حد الربط).
pub trait CommandLine {
    /// يقابل `cmdline->HasSwitch(name)`.
    fn has_switch(&self, name: &str) -> bool;
    /// يقابل `cmdline->GetSwitchValueASCII(name)`.
    fn get_switch_value_ascii(&self, name: &str) -> String;
}

/// حد `base::Time::Now()` (انظر رأس الملف).
pub trait Clock {
    /// يقابل `base::Time::Now()`.
    fn now(&self) -> Time;
}

/// ساعة النظام الحقيقية لحد [`Clock`].
#[derive(Debug, Clone, Copy, Default)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> Time {
        Time::now()
    }
}

/// حد `base::UmaHistogramExactLinear` (Chromium): التسجيل
/// الفعلي وإرسال P3A خلف الحد.
pub trait UmaHistogramBoundary {
    /// يقابل `base::UmaHistogramExactLinear(name, sample,
    /// exclusive_max)`.
    fn uma_histogram_exact_linear(&mut self, name: &str, sample: i32, exclusive_max: i32);
}

const MICROS_PER_MILLISECOND: i64 = 1_000;
const MICROS_PER_SECOND: i64 = 1_000_000;
const MICROS_PER_DAY: i64 = 24 * 60 * 60 * MICROS_PER_SECOND;

/// إزاحة Unix epoch عن 1601-01-01 بالميكروثواني، وهي عدد
/// صحيح من الأيام (134774 يومًا) فلا تغير منتصف الليل
/// UTC.
const WINDOWS_TO_UNIX_EPOCH_MICROS: i64 = 11_644_473_600_000_000;

/// يقابل `base::TimeDelta` بقدر ما تبنيه الوحدات
/// المترجمة وتقرأه: ميكروثوانٍ داخليًا كما الأصل،
/// والحساب مشبع عند الحدود لا فيض.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct TimeDelta {
    micros: i64,
}

impl TimeDelta {
    /// يقابل `base::TimeDelta()` الصفري.
    pub const ZERO: TimeDelta = TimeDelta { micros: 0 };

    /// يقابل `base::Seconds(n)`.
    pub const fn seconds(n: i64) -> Self {
        TimeDelta {
            micros: n.saturating_mul(MICROS_PER_SECOND),
        }
    }

    /// يقابل `base::Minutes(n)`.
    pub const fn minutes(n: i64) -> Self {
        TimeDelta::seconds(n.saturating_mul(60))
    }

    /// يقابل `base::Hours(n)`.
    pub const fn hours(n: i64) -> Self {
        TimeDelta::minutes(n.saturating_mul(60))
    }

    /// يقابل `base::Days(n)`.
    pub const fn days(n: i64) -> Self {
        TimeDelta {
            micros: n.saturating_mul(MICROS_PER_DAY),
        }
    }

    /// يقابل `delta.InDays()`: قطع نحو الصفر كما الأصل.
    pub const fn in_days(self) -> i64 {
        self.micros / MICROS_PER_DAY
    }

    /// يقابل `delta.InMilliseconds()` بقطع نحو الصفر.
    pub const fn in_milliseconds(self) -> i64 {
        self.micros / MICROS_PER_MILLISECOND
    }

    /// الميكروثواني الداخلية كما في الأصل.
    pub const fn in_microseconds(self) -> i64 {
        self.micros
    }
}

impl std::ops::Add for TimeDelta {
    type Output = TimeDelta;

    fn add(self, rhs: TimeDelta) -> TimeDelta {
        TimeDelta {
            micros: self.micros.saturating_add(rhs.micros),
        }
    }
}

impl std::ops::Sub for TimeDelta {
    type Output = TimeDelta;

    fn sub(self, rhs: TimeDelta) -> TimeDelta {
        TimeDelta {
            micros: self.micros.saturating_sub(rhs.micros),
        }
    }
}

/// يقابل `base::Time::Exploded` بحقوله وترتيبها:
/// `day_of_week` صفره الأحد كما الأصل.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Exploded {
    pub year: i32,
    pub month: i32,
    pub day_of_week: i32,
    pub day_of_month: i32,
    pub hour: i32,
    pub minute: i32,
    pub second: i32,
    pub millisecond: i32,
}

impl Exploded {
    /// يقابل `exploded.HasValidValues()` بمديات Chromium
    /// (انظر رأس الملف): سنة 1601..=30828، وشهر 1..=12،
    /// ويوم أسبوع 0..=6، ويوم شهر 1..=31 (بلا فحص
    /// صلاحيته لشهره؛ ذلك فشل التحويل نفسه)، وساعة
    /// 0..=23، ودقيقة 0..=59، وثانية 0..=60، وميلي
    /// ثانية 0..=999.
    pub fn has_valid_values(&self) -> bool {
        (1601..=30828).contains(&self.year)
            && (1..=12).contains(&self.month)
            && (0..=6).contains(&self.day_of_week)
            && (1..=31).contains(&self.day_of_month)
            && (0..=23).contains(&self.hour)
            && (0..=59).contains(&self.minute)
            && (0..=60).contains(&self.second)
            && (0..=999).contains(&self.millisecond)
    }
}

const fn is_leap_year(year: i32) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

const fn days_in_month(year: i32, month: i32) -> i32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if is_leap_year(year) {
                29
            } else {
                28
            }
        }
        _ => 0,
    }
}

/// أيام منذ Unix epoch لتاريخ ميلادي استباقي (خوارزمية
/// مدنية قياسية؛ انظر رأس الملف).
const fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (month + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// عكس [`days_from_civil`]: (سنة، شهر، يوم شهر).
const fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    (if month <= 2 { y + 1 } else { y }, month, day)
}

/// يقابل `base::Time` بقدر ما تقرأه الوحدات المترجمة:
/// ميكروثوانٍ منذ 1601-01-01 داخليًا كما الأصل، والصفر
/// هو `base::Time()` الفارغ (`is_null`)، وUnix epoch وقت
/// حقيقي غير فارغ. المنطقة الزمنية المحلية خلف حد الربط
/// (انظر أعلى الملف).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Time {
    micros_since_windows_epoch: i64,
}

impl Time {
    /// يقابل `base::Time()` الفارغ.
    pub const NULL: Time = Time {
        micros_since_windows_epoch: 0,
    };

    /// يقابل `base::Time::kMillisecondsPerDay`.
    pub const K_MILLISECONDS_PER_DAY: i64 = 24 * 60 * 60 * 1_000;

    /// بناء من ميكروثوانٍ منذ Unix epoch.
    pub const fn from_micros_since_unix_epoch(micros: i64) -> Self {
        Time {
            micros_since_windows_epoch: micros.saturating_add(WINDOWS_TO_UNIX_EPOCH_MICROS),
        }
    }

    /// يقابل `base::Time::FromMillisecondsSinceUnixEpoch`.
    pub const fn from_milliseconds_since_unix_epoch(millis: i64) -> Self {
        Time::from_micros_since_unix_epoch(millis.saturating_mul(MICROS_PER_MILLISECOND))
    }

    /// يقابل `time.InMillisecondsFSinceUnixEpoch()` بقدر
    /// ما تستعمله الوحدات المترجمة (ميلي ثانية صحيحة
    /// بقطع نحو الصفر؛ الكسر عند حد الربط).
    pub const fn in_milliseconds_since_unix_epoch(self) -> i64 {
        (self.micros_since_windows_epoch - WINDOWS_TO_UNIX_EPOCH_MICROS) / MICROS_PER_MILLISECOND
    }

    /// يقابل `time.is_null()`.
    pub const fn is_null(self) -> bool {
        self.micros_since_windows_epoch == 0
    }

    /// يقابل `base::Time::Now()` بساعة النظام.
    pub fn now() -> Self {
        match std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH) {
            Ok(duration) => Time::from_micros_since_unix_epoch(
                i64::try_from(duration.as_micros()).unwrap_or(i64::MAX),
            ),
            Err(error) => Time::from_micros_since_unix_epoch(
                -i64::try_from(error.duration().as_micros()).unwrap_or(i64::MAX),
            ),
        }
    }

    /// يقابل `time.UTCExplode(&exploded)`.
    pub fn utc_explode(self) -> Exploded {
        let micros = self.micros_since_windows_epoch - WINDOWS_TO_UNIX_EPOCH_MICROS;
        let days = micros.div_euclid(MICROS_PER_DAY);
        let day_micros = micros.rem_euclid(MICROS_PER_DAY);
        let (year, month, day_of_month) = civil_from_days(days);
        // 1970-01-01 خميس (day_of_week = 4 بصفر الأحد).
        let day_of_week = (days + 4).rem_euclid(7);
        Exploded {
            year: year as i32,
            month: month as i32,
            day_of_week: day_of_week as i32,
            day_of_month: day_of_month as i32,
            hour: (day_micros / (60 * 60 * MICROS_PER_SECOND)) as i32,
            minute: (day_micros / (60 * MICROS_PER_SECOND) % 60) as i32,
            second: (day_micros / MICROS_PER_SECOND % 60) as i32,
            millisecond: (day_micros / MICROS_PER_MILLISECOND % 1_000) as i32,
        }
    }

    /// يقابل `time.LocalExplode(&exploded)`؛ هنا UTC
    /// والمنطقة المحلية عند حد الربط (انظر رأس الملف).
    pub fn local_explode(self) -> Exploded {
        self.utc_explode()
    }

    /// يقابل `base::Time::FromUTCExploded(exploded, &time)`:
    /// `None` إن فشل التحويل لقيم غير صالحة.
    pub fn from_utc_exploded(exploded: &Exploded) -> Option<Time> {
        if !exploded.has_valid_values()
            || exploded.day_of_month > days_in_month(exploded.year, exploded.month)
        {
            // يوم لا يوجد في شهره (مثل 30 فبراير) يمر
            // HasValidValues في الأصل ويفشل التحويل نفسه.
            return None;
        }
        let days = days_from_civil(
            i64::from(exploded.year),
            i64::from(exploded.month),
            i64::from(exploded.day_of_month),
        );
        let micros = days
            .saturating_mul(MICROS_PER_DAY)
            .saturating_add(i64::from(exploded.hour) * 60 * 60 * MICROS_PER_SECOND)
            .saturating_add(i64::from(exploded.minute) * 60 * MICROS_PER_SECOND)
            .saturating_add(i64::from(exploded.second) * MICROS_PER_SECOND)
            .saturating_add(i64::from(exploded.millisecond) * MICROS_PER_MILLISECOND);
        Some(Time::from_micros_since_unix_epoch(micros))
    }

    /// يقابل `base::Time::FromLocalExploded(exploded,
    /// &time)`؛ هنا UTC والمنطقة المحلية عند حد الربط.
    pub fn from_local_exploded(exploded: &Exploded) -> Option<Time> {
        Time::from_utc_exploded(exploded)
    }

    /// يقابل `time.LocalMidnight()`؛ هنا منتصف ليل UTC
    /// والمنطقة المحلية عند حد الربط (انظر رأس الملف).
    pub fn local_midnight(self) -> Time {
        let exploded = self.utc_explode();
        Time::from_utc_exploded(&Exploded {
            hour: 0,
            minute: 0,
            second: 0,
            millisecond: 0,
            ..exploded
        })
        .unwrap_or(Time::NULL)
    }
}

impl std::ops::Add<TimeDelta> for Time {
    type Output = Time;

    fn add(self, rhs: TimeDelta) -> Time {
        Time {
            micros_since_windows_epoch: self.micros_since_windows_epoch.saturating_add(rhs.micros),
        }
    }
}

impl std::ops::Sub<TimeDelta> for Time {
    type Output = Time;

    fn sub(self, rhs: TimeDelta) -> Time {
        Time {
            micros_since_windows_epoch: self.micros_since_windows_epoch.saturating_sub(rhs.micros),
        }
    }
}

impl std::ops::Sub<Time> for Time {
    type Output = TimeDelta;

    fn sub(self, rhs: Time) -> TimeDelta {
        TimeDelta {
            micros: self
                .micros_since_windows_epoch
                .saturating_sub(rhs.micros_since_windows_epoch),
        }
    }
}

/// بديل اختبار يقابل `TestingPrefServiceSimple` بقدر ما
/// تستعمله اختبارات الأصل المنعكسة في هذه الحزمة: تسجيل
/// dict/boolean/string/integer/time/list بافتراضي، وقيم
/// مستخدم، و`HasPrefPath` بقيمة المستخدم فقط.
#[cfg(test)]
#[derive(Default)]
pub(crate) struct TestingPrefServiceSimple {
    registered_dicts: BTreeMap<String, DictValue>,
    registered_booleans: BTreeMap<String, bool>,
    registered_strings: BTreeMap<String, String>,
    registered_integers: BTreeMap<String, i32>,
    registered_times: BTreeMap<String, Time>,
    user_dicts: BTreeMap<String, DictValue>,
    user_booleans: BTreeMap<String, bool>,
    user_strings: BTreeMap<String, String>,
    user_integers: BTreeMap<String, i32>,
    user_times: BTreeMap<String, Time>,
    user_lists: BTreeMap<String, ListValue>,
    empty_dict: DictValue,
}

#[cfg(test)]
impl TestingPrefServiceSimple {
    pub(crate) fn new() -> Self {
        TestingPrefServiceSimple::default()
    }

    /// وصول لبديل الاختبار لقاموس الـregistry كما في
    /// `local_state_.registry()` في الأصل؛ هنا الخدمة
    /// نفسها تنفذ [`PrefRegistrySimple`].
    pub(crate) fn registry(&mut self) -> &mut Self {
        self
    }
}

#[cfg(test)]
impl PrefRegistrySimple for TestingPrefServiceSimple {
    fn register_dictionary_pref(&mut self, path: &str, default_value: DictValue) {
        self.registered_dicts
            .insert(path.to_string(), default_value);
    }

    fn register_boolean_pref(&mut self, path: &str, default_value: bool) {
        self.registered_booleans
            .insert(path.to_string(), default_value);
    }

    fn register_string_pref(&mut self, path: &str, default_value: &str) {
        self.registered_strings
            .insert(path.to_string(), default_value.to_string());
    }

    fn register_integer_pref(&mut self, path: &str, default_value: i32) {
        self.registered_integers
            .insert(path.to_string(), default_value);
    }

    fn register_time_pref(&mut self, path: &str, default_value: Time) {
        self.registered_times
            .insert(path.to_string(), default_value);
    }

    fn register_list_pref(&mut self, path: &str) {
        self.user_lists.entry(path.to_string()).or_default();
    }
}

#[cfg(test)]
impl PrefService for TestingPrefServiceSimple {
    fn get_dict(&self, path: &str) -> &DictValue {
        self.user_dicts
            .get(path)
            .or_else(|| self.registered_dicts.get(path))
            .unwrap_or(&self.empty_dict)
    }

    fn get_boolean(&self, path: &str) -> bool {
        self.user_booleans
            .get(path)
            .or_else(|| self.registered_booleans.get(path))
            .copied()
            .unwrap_or(false)
    }

    fn set_boolean(&mut self, path: &str, value: bool) {
        self.user_booleans.insert(path.to_string(), value);
    }

    fn get_string(&self, path: &str) -> String {
        self.user_strings
            .get(path)
            .or_else(|| self.registered_strings.get(path))
            .cloned()
            .unwrap_or_default()
    }

    fn set_string(&mut self, path: &str, value: &str) {
        self.user_strings
            .insert(path.to_string(), value.to_string());
    }

    fn get_integer(&self, path: &str) -> i32 {
        self.user_integers
            .get(path)
            .or_else(|| self.registered_integers.get(path))
            .copied()
            .unwrap_or(0)
    }

    fn set_integer(&mut self, path: &str, value: i32) {
        self.user_integers.insert(path.to_string(), value);
    }

    fn get_time(&self, path: &str) -> Time {
        self.user_times
            .get(path)
            .or_else(|| self.registered_times.get(path))
            .copied()
            .unwrap_or(Time::NULL)
    }

    fn set_time(&mut self, path: &str, value: Time) {
        self.user_times.insert(path.to_string(), value);
    }

    fn has_pref_path(&self, path: &str) -> bool {
        self.user_dicts.contains_key(path)
            || self.user_booleans.contains_key(path)
            || self.user_strings.contains_key(path)
            || self.user_integers.contains_key(path)
            || self.user_times.contains_key(path)
    }

    fn scoped_dict_pref_update(&mut self, path: &str) -> &mut DictValue {
        if !self.user_dicts.contains_key(path) {
            let default = self.registered_dicts.get(path).cloned().unwrap_or_default();
            self.user_dicts.insert(path.to_string(), default);
        }
        self.user_dicts
            .get_mut(path)
            .expect("dict pref just inserted")
    }

    fn clear_pref(&mut self, path: &str) {
        self.user_dicts.remove(path);
        self.user_booleans.remove(path);
        self.user_strings.remove(path);
        self.user_integers.remove(path);
        self.user_times.remove(path);
        self.user_lists.remove(path);
    }
}

/// بديل اختبار لحد [`UmaHistogramBoundary`] يقابل
/// `base::HistogramTester` بقدر توقعات اختبارات الأصل
/// المنعكسة: `ExpectBucketCount` و`ExpectTotalCount`.
#[cfg(test)]
#[derive(Default)]
pub(crate) struct HistogramTester {
    samples: Vec<(String, i32, i32)>,
}

#[cfg(test)]
impl HistogramTester {
    pub(crate) fn new() -> Self {
        HistogramTester::default()
    }

    /// يقابل `histogram_tester.ExpectBucketCount(name,
    /// bucket, count)`.
    pub(crate) fn expect_bucket_count(&self, name: &str, bucket: i32, count: usize) {
        let actual = self
            .samples
            .iter()
            .filter(|(n, sample, _)| n == name && *sample == bucket)
            .count();
        assert_eq!(actual, count, "bucket count for {name} bucket {bucket}");
    }

    /// يقابل `histogram_tester.ExpectTotalCount(name,
    /// count)`.
    pub(crate) fn expect_total_count(&self, name: &str, count: usize) {
        let actual = self.samples.iter().filter(|(n, _, _)| n == name).count();
        assert_eq!(actual, count, "total count for {name}");
    }
}

#[cfg(test)]
impl UmaHistogramBoundary for HistogramTester {
    fn uma_histogram_exact_linear(&mut self, name: &str, sample: i32, exclusive_max: i32) {
        self.samples.push((name.to_string(), sample, exclusive_max));
    }
}

/// ساعة وهمية لاختبارات الوحدات المستدعية
/// `base::Time::Now()`.
#[cfg(test)]
#[derive(Clone, Copy)]
pub(crate) struct FakeClock {
    pub(crate) now: Time,
}

#[cfg(test)]
impl Clock for FakeClock {
    fn now(&self) -> Time {
        self.now
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exploded_valid_values_day_range_as_chromium() {
        // مراجعة 6: 30 فبراير يمر HasValidValues
        // (يوم شهر <= 31) ويفشل التحويل، و32 يفشل
        // الفحص نفسه.
        let feb30 = Exploded {
            year: 2018,
            month: 2,
            day_of_month: 30,
            ..Exploded::default()
        };
        assert!(feb30.has_valid_values());
        assert_eq!(Time::from_utc_exploded(&feb30), None);
        let feb32 = Exploded {
            day_of_month: 32,
            ..feb30
        };
        assert!(!feb32.has_valid_values());
    }

    #[test]
    fn list_value_get_out_of_bounds_none_no_abort() {
        // بند 20: لا impl Index منهٍ إنتاجيًا؛ get خارج
        // الحد يرجع None بلا إنهاء، وداخله يرجع العنصر.
        let list = ListValue::new().append("a").append(42);
        assert_eq!(list.get(0), Some(&Value::String("a".to_string())));
        assert_eq!(list.get(1), Some(&Value::Int(42)));
        assert_eq!(list.get(2), None);
        assert_eq!(list.get(usize::MAX), None);
        assert_eq!(ListValue::new().get(0), None);
    }

    #[test]
    #[cfg(debug_assertions)]
    #[should_panic]
    fn get_bool_non_bool_debug_assert() {
        // بند 19: DCHECK في GetBool يقابله debug_assert.
        Value::Int(1).get_bool();
    }

    #[test]
    #[cfg(debug_assertions)]
    #[should_panic]
    fn get_string_non_string_debug_assert() {
        // بند 20: DCHECK في GetString يقابله debug_assert
        // فقط، بلا إيقاف في release كما الأصل.
        Value::Int(1).get_string();
    }

    #[test]
    #[cfg(debug_assertions)]
    #[should_panic]
    fn get_list_non_list_debug_assert() {
        // بند 20: DCHECK في GetList يقابله debug_assert
        // فقط، بلا إيقاف في release كما الأصل.
        Value::Int(1).get_list();
    }
}
