// Copyright (c) 2026 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! حدود ربط Chromium لمكوّن serp_metrics — أنواع بأسماء الأصل
//! بقدر ما تستعمله وحدات المكوّن فقط، بلا تنفيذ مخترع يدّعي أنه
//! Chromium. مرجع المكوّن: brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! `components/serp_metrics/`.
//!
//! ما هنا:
//! - `base::Time`/`base::TimeDelta`/`base::Time::Exploded` بميكروثانية
//!   منذ Unix epoch، والوقت الفارغ `base::Time()` يقابله `None`
//!   (أصغر من أي وقت كما في الأصل). الحساب المدني (أيام/تواريخ)
//!   رياضيات تقويم غريغوري نقية. `Time::now()` ساعة النظام، مع
//!   تجاوز اختبار thread-local يقابل `TaskEnvironment::MOCK_TIME`
//!   في اختبارات الأصل؛ ربط الإنتاج لا يضبطه أبدًا.
//! - المنطقة الزمنية المحلية: الأصل يستعمل libc/ICU بقاعدة IANA
//!   كاملة. هنا جدول إزاحات للمناطق التي تذكرها اختبارات المكوّن
//!   فقط، بقواعد DST الحالية لها (EU/US/NZ)؛ أي منطقة أخرى
//!   إزاحتها صفر هنا — عيب SERP-06 في وثيقة الموجة، والربط
//!   الحقيقي بـICU/libc لم يُترجم.
//! - `base::Value`/`DictValue`/`ListValue` بقدر `FindDouble`/
//!   `FindList`/`Set`/`Remove`/`Append` المستعملة. `DictValue` في
//!   الأصل flat_map مرتبة بالمفتاح، وهنا كذلك.
//! - `PrefService` واجهة بالدوال المستعملة، وتنفيذ ذاكرة
//!   `TestingPrefServiceSimple` يقابل نظيره في اختبارات Chromium
//!   بقدر التسجيل والقراءة والكتابة؛ الـprefs الحقيقية على القرص
//!   ومراقبوها ربط لم يُترجم (عيب SERP-05).
//! - `GURL` تحليل أدنى (scheme/host/path/query) و
//!   `net::GetValueForKeyInQuery` بلا فك ترميز percent/`+`
//!   (عيب SERP-04)؛ التطبيع الكامل عند ربط Chromium.
//! - `SearchEngineType` (Chromium `components/search_engines/
//!   search_engine_type.h`، غير موجود في اللقطة إلا إضافة Brave في
//!   `chromium_src/components/search_engines/search_engine_type.h:9-13`:
//!   `SEARCH_ENGINE_STARTER_PACK_ASK_BRAVE_SEARCH = 100` ثم
//!   `SEARCH_ENGINE_MAX` أي 101). القيم الرقمية لبقية المحركات عند
//!   حد الربط ولا تُخترع هنا (عيب SERP-03).
//! - `TemplateURL`/`TemplateURLData`/`PrepopulatedEngine` حدود
//!   معتمة: قرارات المصنّف في `serp_classifier`، ومطابقة قالب
//!   البحث وبيانات المحركات المعبأة مسبقًا عند الربط (عيب SERP-02).
//!
//! لا مواضع إيقاف فوري في هذا الملف: لا CHECK/NOTREACHED/DCHECK في
//! حدوده، وصفر unwrap/expect/panic/assert/فهرسة إنتاجية.

use std::cell::{Cell, RefCell};
use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::time::{SystemTime, UNIX_EPOCH};

/// ميكروثانية اليوم الواحد.
const MICROS_PER_DAY: i64 = 24 * 60 * 60 * 1_000_000;

/// ميكروثانية `base::Time()` الفارغ (1601-01-01 UTC) منذ Unix
/// epoch: ‏-11644473600 ثانية كما في Chromium.
const NULL_MICROS_SINCE_UNIX: i64 = -11_644_473_600_000_000;

thread_local! {
    /// تجاوز `Time::now()` للاختبارات (MOCK_TIME في الأصل).
    static MOCK_NOW: Cell<Option<Time>> = const { Cell::new(None) };
    /// المنطقة الزمنية المحلية الحالية لهذا الخيط.
    static LOCAL_TIMEZONE: RefCell<String> = const { RefCell::new(String::new()) };
}

/// يضبط ساعة الاختبار؛ `None` يعيد ساعة النظام. يقابل
/// `base::test::TaskEnvironment(TimeSource::MOCK_TIME)` و
/// `AdvanceClock` في اختبارات الأصل.
#[cfg(any(test, feature = "test-support"))]
pub fn set_mock_now(now: Option<Time>) {
    MOCK_NOW.with(|cell| cell.set(now));
}

/// يقدّم ساعة الاختبار كما `TaskEnvironment::AdvanceClock`.
/// بلا ساعة مضبوطة لا يفعل شيئًا (اختباراتنا تضبطها دائمًا أولًا).
#[cfg(any(test, feature = "test-support"))]
pub fn advance_mock_clock(delta: TimeDelta) {
    MOCK_NOW.with(|cell| {
        if let Some(now) = cell.get() {
            cell.set(Some(now + delta));
        }
    });
}

/// يضبط المنطقة الزمنية المحلية لهذا الخيط ويعيد السابقة؛ يقابل
/// `test::ScopedTimezoneForTesting` (libc + ICU في الأصل).
pub fn set_local_timezone(timezone_id: &str) -> String {
    LOCAL_TIMEZONE.with(|cell| cell.replace(timezone_id.to_string()))
}

fn local_timezone() -> String {
    LOCAL_TIMEZONE.with(|cell| cell.borrow().clone())
}

/// يقابل `base::TimeDelta` بالميكروثانية.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct TimeDelta(pub i64);

/// `base::Days(n)`.
pub const fn days(count: i64) -> TimeDelta {
    TimeDelta(count.saturating_mul(MICROS_PER_DAY))
}

/// `base::Hours(n)`.
pub const fn hours(count: i64) -> TimeDelta {
    TimeDelta(count.saturating_mul(60 * 60 * 1_000_000))
}

/// `base::Minutes(n)`.
pub const fn minutes(count: i64) -> TimeDelta {
    TimeDelta(count.saturating_mul(60 * 1_000_000))
}

/// `base::Milliseconds(n)`.
pub const fn milliseconds(count: i64) -> TimeDelta {
    TimeDelta(count.saturating_mul(1_000))
}

impl std::ops::Add for TimeDelta {
    type Output = TimeDelta;
    fn add(self, rhs: TimeDelta) -> TimeDelta {
        TimeDelta(self.0.saturating_add(rhs.0))
    }
}

impl std::ops::Sub for TimeDelta {
    type Output = TimeDelta;
    fn sub(self, rhs: TimeDelta) -> TimeDelta {
        TimeDelta(self.0.saturating_sub(rhs.0))
    }
}

/// يقابل `base::Time::Exploded` بحقولها المستعملة في المكوّن
/// واختباراته (year/month/day_of_month) وبقية الحقول كما في الأصل.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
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

/// أيام منذ 1970-01-01 لتاريخ مدني غريغوري (خوارزمية تقويم نقية).
fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = if year >= 0 { year } else { year - 399 } / 400;
    let year_of_era = year - era * 400;
    let month_prime = if month > 2 { month - 3 } else { month + 9 };
    let day_of_year = (153 * month_prime + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

/// عكس `days_from_civil`: (year, month, day).
fn civil_from_days(days_since_epoch: i64) -> (i64, i64, i64) {
    let shifted = days_since_epoch + 719_468;
    let era = if shifted >= 0 {
        shifted
    } else {
        shifted - 146_096
    } / 146_097;
    let day_of_era = shifted - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let year = year_of_era + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_prime = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_prime + 2) / 5 + 1;
    let month = if month_prime < 10 {
        month_prime + 3
    } else {
        month_prime - 9
    };
    (if month <= 2 { year + 1 } else { year }, month, day)
}

fn is_leap_year(year: i64) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

fn days_in_month(year: i64, month: i64) -> i64 {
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

/// يوم الأسبوع (0 = الأحد) لأيام منذ epoch؛ 1970-01-01 خميس.
fn day_of_week(days_since_epoch: i64) -> i64 {
    (days_since_epoch + 4).rem_euclid(7)
}

/// يوم الشهر لأول/ثاني/آخر أحد (weekday=0) في شهر معين.
fn sunday_of_month(year: i64, month: i64, which: i64) -> i64 {
    let first = days_from_civil(year, month, 1);
    let first_sunday = 1 + (7 - day_of_week(first)) % 7;
    if which < 0 {
        let last = days_in_month(year, month);
        first_sunday + 7 * ((last - first_sunday) / 7)
    } else {
        first_sunday + 7 * (which - 1)
    }
}

/// إزاحة المنطقة الزمنية المحلية بالدقائق عند وقت معين، للمناطق
/// التي تذكرها اختبارات المكوّن فقط (عيب SERP-06). قواعد DST
/// الحالية: EU آخر أحد مارس/أكتوبر 01:00 UTC، US ثاني أحد مارس
/// وأول أحد نوفمبر، NZ آخر أحد سبتمبر وأول أحد أبريل.
fn local_offset_minutes_at(timezone_id: &str, micros_since_unix: i64) -> i64 {
    let days_since_epoch = micros_since_unix.div_euclid(MICROS_PER_DAY);
    let (year, _, _) = civil_from_days(days_since_epoch);
    // لحظة انتقال بصيغة (شهر، يوم أحد رقم which، ساعة UTC).
    let transition = |month: i64, which: i64, hour_utc: i64, minute_utc: i64| -> i64 {
        let day = sunday_of_month(year, month, which);
        let micros = (i128::from(days_from_civil(year, month, day)) * 24 * 60
            + i128::from(hour_utc) * 60
            + i128::from(minute_utc))
            * 60
            * 1_000_000;
        micros.clamp(i128::from(i64::MIN), i128::from(i64::MAX)) as i64
    };
    let in_range = |start: i64, end: i64| micros_since_unix >= start && micros_since_unix < end;
    match timezone_id {
        "Pacific/Pago_Pago" => -11 * 60,
        "Pacific/Baker" => -12 * 60,
        "Pacific/Kiritimati" => 14 * 60,
        "Asia/Kolkata" => 5 * 60 + 30,
        "Asia/Tokyo" => 9 * 60,
        "UTC" | "" => 0,
        "Europe/Paris" | "Europe/Berlin" => {
            if in_range(transition(3, -1, 1, 0), transition(10, -1, 1, 0)) {
                2 * 60
            } else {
                60
            }
        }
        "America/New_York" => {
            if in_range(transition(3, 2, 7, 0), transition(11, 1, 6, 0)) {
                -4 * 60
            } else {
                -5 * 60
            }
        }
        "America/St_Johns" => {
            if in_range(transition(3, 2, 5, 30), transition(11, 1, 4, 30)) {
                -(2 * 60 + 30)
            } else {
                -(3 * 60 + 30)
            }
        }
        "America/Los_Angeles" => {
            if in_range(transition(3, 2, 10, 0), transition(11, 1, 9, 0)) {
                -7 * 60
            } else {
                -8 * 60
            }
        }
        "Pacific/Auckland" => {
            // DST من آخر أحد سبتمبر إلى أول أحد أبريل (نصف الكرة الجنوبي).
            let dst_start = transition(9, -1, 14, 0).wrapping_sub(days(1).0);
            let dst_end = transition(4, 1, 14, 0).wrapping_sub(days(1).0);
            if micros_since_unix >= dst_start || micros_since_unix < dst_end {
                13 * 60
            } else {
                12 * 60
            }
        }
        _ => 0,
    }
}

/// يقابل `base::Time`: ميكروثانية منذ Unix epoch، و`None` هو
/// `base::Time()` الفارغ (`is_null()`). الترتيب: الفارغ أصغر من
/// كل وقت كما في الأصل.
#[derive(Clone, Copy, Debug, Default)]
pub struct Time(pub Option<i64>);

impl Time {
    fn effective_micros(&self) -> i64 {
        self.0.unwrap_or(NULL_MICROS_SINCE_UNIX)
    }
}

impl PartialEq for Time {
    fn eq(&self, other: &Self) -> bool {
        self.effective_micros() == other.effective_micros()
    }
}

impl Eq for Time {}

impl PartialOrd for Time {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Time {
    fn cmp(&self, other: &Self) -> Ordering {
        self.effective_micros().cmp(&other.effective_micros())
    }
}

impl Time {
    /// `base::Time()` الفارغ.
    pub const NULL: Time = Time(None);

    /// وقت من ميكروثانية منذ Unix epoch (لبناء بيانات الاختبار).
    pub const fn from_micros_since_unix_epoch(micros: i64) -> Time {
        if micros == NULL_MICROS_SINCE_UNIX {
            Time::NULL
        } else {
            Time(Some(micros))
        }
    }

    /// `base::Time::Now()`؛ تجاوز الاختبار إن ضُبط، وإلا ساعة النظام.
    pub fn now() -> Time {
        if let Some(mock) = MOCK_NOW.with(|cell| cell.get()) {
            return mock;
        }
        match SystemTime::now().duration_since(UNIX_EPOCH) {
            Ok(delta) => Time(Some(delta.as_micros() as i64)),
            Err(error) => Time(Some(-(error.duration().as_micros() as i64))),
        }
    }

    /// `base::Time::is_null()`.
    pub fn is_null(&self) -> bool {
        self.0.is_none()
    }

    /// `base::Time::FromSecondsSinceUnixEpoch(double)`.
    pub fn from_seconds_since_unix_epoch(seconds: f64) -> Time {
        Time::from_micros_since_unix_epoch((seconds * 1_000_000.0) as i64)
    }

    /// `base::Time::InSecondsFSinceUnixEpoch()`. للفارغ
    /// (1601-01-01) يعيد ‎-11644473600.0 كما في الأصل.
    pub fn in_seconds_f_since_unix_epoch(&self) -> f64 {
        self.0.unwrap_or(NULL_MICROS_SINCE_UNIX) as f64 / 1_000_000.0
    }

    /// `base::Time::UTCMidnight()`. للفارغ يبقى فارغًا هنا؛ الأصل
    /// لا يستدعيه على فارغ في هذا المكوّن (فحص `is_null` قبله).
    pub fn utc_midnight(&self) -> Time {
        match self.0 {
            Some(micros) => Time(Some(micros.div_euclid(MICROS_PER_DAY) * MICROS_PER_DAY)),
            None => Time::NULL,
        }
    }

    /// `base::Time::LocalMidnight()` بإزاحة المنطقة المضبوطة.
    pub fn local_midnight(&self) -> Time {
        match self.0 {
            Some(micros) => {
                let timezone = local_timezone();
                let offset_micros = local_offset_minutes_at(&timezone, micros) * 60 * 1_000_000;
                let local = micros.wrapping_add(offset_micros);
                let local_midnight = local.div_euclid(MICROS_PER_DAY) * MICROS_PER_DAY;
                // إزاحة منتصف الليل نفسه قد تختلف عن إزاحة الوقت
                // في يوم انتقال DST؛ كرر حتى تستقر (كما libc).
                let mut result = local_midnight.wrapping_sub(offset_micros);
                for _ in 0..3 {
                    let midnight_offset =
                        local_offset_minutes_at(&timezone, result) * 60 * 1_000_000;
                    let next = local_midnight.wrapping_sub(midnight_offset);
                    if next == result {
                        break;
                    }
                    result = next;
                }
                Time::from_micros_since_unix_epoch(result)
            }
            None => Time::NULL,
        }
    }

    fn explode_at_offset(&self, offset_minutes: i64) -> Exploded {
        let micros = self
            .0
            .unwrap_or(NULL_MICROS_SINCE_UNIX)
            .wrapping_add(offset_minutes * 60 * 1_000_000);
        let days_since_epoch = micros.div_euclid(MICROS_PER_DAY);
        let micros_of_day = micros.rem_euclid(MICROS_PER_DAY);
        let (year, month, day) = civil_from_days(days_since_epoch);
        Exploded {
            year: year as i32,
            month: month as i32,
            day_of_week: day_of_week(days_since_epoch) as i32,
            day_of_month: day as i32,
            hour: (micros_of_day / 3_600_000_000) as i32,
            minute: (micros_of_day / 60_000_000 % 60) as i32,
            second: (micros_of_day / 1_000_000 % 60) as i32,
            millisecond: (micros_of_day / 1_000 % 1_000) as i32,
        }
    }

    /// `base::Time::LocalExplode(&exploded)`.
    pub fn local_explode(&self) -> Exploded {
        let offset = match self.0 {
            Some(micros) => local_offset_minutes_at(&local_timezone(), micros),
            None => 0,
        };
        self.explode_at_offset(offset)
    }

    /// `base::Time::FromUTCExploded(exploded, &time)`؛ `None` عند
    /// فشل التحويل كما يعيد الأصل `false`.
    pub fn from_utc_exploded(exploded: &Exploded) -> Option<Time> {
        let (year, month, day) = (
            i64::from(exploded.year),
            i64::from(exploded.month),
            i64::from(exploded.day_of_month),
        );
        if !(1..=12).contains(&month) || day < 1 || day > days_in_month(year, month) {
            return None;
        }
        let micros = days_from_civil(year, month, day)
            .checked_mul(MICROS_PER_DAY)?
            .checked_add(i64::from(exploded.hour).checked_mul(3_600_000_000)?)?
            .checked_add(i64::from(exploded.minute).checked_mul(60_000_000)?)?
            .checked_add(i64::from(exploded.second).checked_mul(1_000_000)?)?
            .checked_add(i64::from(exploded.millisecond).checked_mul(1_000)?)?;
        Some(Time::from_micros_since_unix_epoch(micros))
    }

    /// `base::Time::FromUTCString(const char*, &time)` بقدر الصيغ
    /// التي يستعملها المكوّن واختباراته: `YYYY-MM-DD` (قيمة
    /// `kLastCheckYMD`)، `YYYY-MM-DD HH:MM:SS`، و
    /// `D Mon YYYY HH:MM:SS`. غيرها فشل (`None`) كما في الأصل
    /// مع `"invalid"`/`"InvalidDate"`. تحليل Chromium الكامل
    /// (RFC 2822 وغيره) عند حد الربط (عيب SERP-06).
    pub fn from_utc_string(text: &str) -> Option<Time> {
        let parts: Vec<&str> = text.split_whitespace().collect();
        let (year, month, day, hour, minute, second) = match parts.as_slice() {
            [date] => {
                let (year, month, day) = parse_iso_date(date)?;
                (year, month, day, 0, 0, 0)
            }
            [date, time] => {
                let (year, month, day) = parse_iso_date(date)?;
                let (hour, minute, second) = parse_hms(time)?;
                (year, month, day, hour, minute, second)
            }
            [day, month_name, year, time] => {
                let month = month_from_name(month_name)?;
                let (hour, minute, second) = parse_hms(time)?;
                (
                    year.parse::<i64>().ok()?,
                    month,
                    day.parse::<i64>().ok()?,
                    hour,
                    minute,
                    second,
                )
            }
            _ => return None,
        };
        Time::from_utc_exploded(&Exploded {
            year: i32::try_from(year).ok()?,
            month: i32::try_from(month).ok()?,
            day_of_month: i32::try_from(day).ok()?,
            hour: i32::try_from(hour).ok()?,
            minute: i32::try_from(minute).ok()?,
            second: i32::try_from(second).ok()?,
            ..Exploded::default()
        })
    }
}

fn parse_iso_date(date: &str) -> Option<(i64, i64, i64)> {
    let mut split = date.split('-');
    let year = split.next()?.parse::<i64>().ok()?;
    let month = split.next()?.parse::<i64>().ok()?;
    let day = split.next()?.parse::<i64>().ok()?;
    if split.next().is_some() {
        return None;
    }
    Some((year, month, day))
}

fn parse_hms(time: &str) -> Option<(i64, i64, i64)> {
    let mut split = time.split(':');
    let hour = split.next()?.parse::<i64>().ok()?;
    let minute = split.next()?.parse::<i64>().ok()?;
    let second = split.next()?.parse::<i64>().ok()?;
    if split.next().is_some() || !(0..24).contains(&hour) || !(0..60).contains(&minute) {
        return None;
    }
    if !(0..60).contains(&second) {
        return None;
    }
    Some((hour, minute, second))
}

fn month_from_name(name: &str) -> Option<i64> {
    match name {
        "Jan" => Some(1),
        "Feb" => Some(2),
        "Mar" => Some(3),
        "Apr" => Some(4),
        "May" => Some(5),
        "Jun" => Some(6),
        "Jul" => Some(7),
        "Aug" => Some(8),
        "Sep" => Some(9),
        "Oct" => Some(10),
        "Nov" => Some(11),
        "Dec" => Some(12),
        _ => None,
    }
}

impl std::ops::Add<TimeDelta> for Time {
    type Output = Time;
    fn add(self, rhs: TimeDelta) -> Time {
        Time::from_micros_since_unix_epoch(
            self.0
                .unwrap_or(NULL_MICROS_SINCE_UNIX)
                .saturating_add(rhs.0),
        )
    }
}

impl std::ops::Sub<TimeDelta> for Time {
    type Output = Time;
    fn sub(self, rhs: TimeDelta) -> Time {
        Time::from_micros_since_unix_epoch(
            self.0
                .unwrap_or(NULL_MICROS_SINCE_UNIX)
                .saturating_sub(rhs.0),
        )
    }
}

impl std::ops::Sub for Time {
    type Output = TimeDelta;
    fn sub(self, rhs: Time) -> TimeDelta {
        TimeDelta(
            self.0
                .unwrap_or(NULL_MICROS_SINCE_UNIX)
                .saturating_sub(rhs.0.unwrap_or(NULL_MICROS_SINCE_UNIX)),
        )
    }
}

impl std::ops::AddAssign<TimeDelta> for Time {
    fn add_assign(&mut self, rhs: TimeDelta) {
        *self = *self + rhs;
    }
}

/// يقابل `base::Value` بقدر أنواع المكوّن واختباراته.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Null,
    Bool(bool),
    Int(i64),
    Double(f64),
    String(String),
    List(ListValue),
    Dict(DictValue),
}

impl Value {
    /// `base::Value::is_dict()`.
    pub fn is_dict(&self) -> bool {
        matches!(self, Value::Dict(_))
    }

    /// `base::Value::GetDict()`؛ يستدعيه الأصل بعد فحص `is_dict`.
    /// هنا `None` لغير القاموس بدل سلوك غير معرّف، والمستدعي
    /// يفحص أولًا كما في الأصل.
    pub fn get_dict(&self) -> Option<&DictValue> {
        match self {
            Value::Dict(dict) => Some(dict),
            _ => None,
        }
    }

    /// `base::Value::GetIfDict()`.
    pub fn get_if_dict(&self) -> Option<&DictValue> {
        self.get_dict()
    }
}

impl From<i64> for Value {
    fn from(value: i64) -> Value {
        Value::Int(value)
    }
}

impl From<i32> for Value {
    fn from(value: i32) -> Value {
        Value::Int(i64::from(value))
    }
}

impl From<f64> for Value {
    fn from(value: f64) -> Value {
        Value::Double(value)
    }
}

impl From<ListValue> for Value {
    fn from(value: ListValue) -> Value {
        Value::List(value)
    }
}

impl From<DictValue> for Value {
    fn from(value: DictValue) -> Value {
        Value::Dict(value)
    }
}

/// يقابل `base::ListValue`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ListValue(pub Vec<Value>);

impl ListValue {
    pub fn new() -> ListValue {
        ListValue(Vec::new())
    }

    /// `base::ListValue::Append(value)` بسلسلة كما في الأصل.
    pub fn append(mut self, value: impl Into<Value>) -> ListValue {
        self.0.push(value.into());
        self
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }
}

impl<'a> IntoIterator for &'a ListValue {
    type Item = &'a Value;
    type IntoIter = std::slice::Iter<'a, Value>;
    fn into_iter(self) -> Self::IntoIter {
        self.0.iter()
    }
}

/// يقابل `base::DictValue` (flat_map مرتبة بالمفتاح في الأصل).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DictValue(pub BTreeMap<String, Value>);

impl DictValue {
    pub fn new() -> DictValue {
        DictValue(BTreeMap::new())
    }

    /// `base::DictValue::Set(key, value)` بسلسلة كما في الأصل.
    pub fn set(mut self, key: &str, value: impl Into<Value>) -> DictValue {
        self.0.insert(key.to_string(), value.into());
        self
    }

    /// إدراج بلا سلسلة (لـ`ScopedDictPrefUpdate::Set`).
    pub fn insert(&mut self, key: &str, value: Value) {
        self.0.insert(key.to_string(), value);
    }

    /// `base::DictValue::Remove(key)`.
    pub fn remove(&mut self, key: &str) -> Option<Value> {
        self.0.remove(key)
    }

    /// `base::DictValue::FindDouble(key)`: يقبل double وint كما
    /// في الأصل (الأعداد الصحيحة في JSON تُقرأ int).
    pub fn find_double(&self, key: &str) -> Option<f64> {
        match self.0.get(key) {
            Some(Value::Double(value)) => Some(*value),
            Some(Value::Int(value)) => Some(*value as f64),
            _ => None,
        }
    }

    /// `base::DictValue::FindList(key)`؛ نسخة مملوكة هنا بدل
    /// مؤشر الأصل الذي لا يُخزَّن (نفس القيم).
    pub fn find_list(&self, key: &str) -> Option<ListValue> {
        match self.0.get(key) {
            Some(Value::List(list)) => Some(list.clone()),
            _ => None,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// حد ربط Chromium: `PrefService` بالدوال التي يستعملها المكوّن
/// واختباراته فقط، بأسماء الأصل. `GetValue`/`GetDict` يعيدان
/// نسخًا مملوكة بدل مراجع الأصل (نفس القيم، بلا تخزين مؤشر).
pub trait PrefService {
    /// `GetString(path)`.
    fn get_string(&self, path: &str) -> String;
    /// `SetString(path, value)`.
    fn set_string(&mut self, path: &str, value: &str);
    /// `GetTime(path)`.
    fn get_time(&self, path: &str) -> Time;
    /// `SetTime(path, value)`.
    fn set_time(&mut self, path: &str, value: Time);
    /// `GetValue(path)`.
    fn get_value(&self, path: &str) -> Value;
    /// `GetDict(path)`.
    fn get_dict(&self, path: &str) -> DictValue;
    /// `SetUserPref(path, value)` (اختبارات الأصل).
    fn set_user_pref(&mut self, path: &str, value: Value);
    /// ما يفعله `ScopedDictPrefUpdate(prefs, path)->Set(key, value)`.
    fn scoped_dict_pref_update_set(&mut self, path: &str, key: &str, value: Value);
    /// ما يفعله `ScopedDictPrefUpdate(prefs, path)->Remove(key)`.
    fn scoped_dict_pref_update_remove(&mut self, path: &str, key: &str);
}

/// تنفيذ ذاكرة يقابل `TestingPrefServiceSimple` بقدر ما تستعمله
/// اختبارات المكوّن: تسجيل افتراضيات وقراءة وكتابة. للاختبار
/// فقط كما `test_support` في BUILD الأصل. قراءة/كتابة pref غير
/// مسجل أو بنوع مخالف CHECK في PrefService الأصل؛ هنا assert
/// بنفس الشرط في هذا التنفيذ الاختباري وحده، وربط الإنتاج
/// (PrefService الحقيقي على القرص) عيب SERP-05.
#[cfg(any(test, feature = "test-support"))]
#[derive(Clone, Debug, Default)]
pub struct TestingPrefServiceSimple {
    values: BTreeMap<String, Value>,
    defaults: BTreeMap<String, Value>,
}

#[cfg(any(test, feature = "test-support"))]
impl TestingPrefServiceSimple {
    pub fn new() -> TestingPrefServiceSimple {
        TestingPrefServiceSimple::default()
    }

    /// `registry()->RegisterStringPref(path, default_value)`.
    pub fn register_string_pref(&mut self, path: &str, default_value: &str) {
        self.defaults
            .insert(path.to_string(), Value::String(default_value.to_string()));
    }

    /// `registry()->RegisterTimePref(path, default_value)`.
    pub fn register_time_pref(&mut self, path: &str, default_value: Time) {
        self.defaults.insert(
            path.to_string(),
            Value::Double(default_value.in_seconds_f_since_unix_epoch()),
        );
    }

    /// `registry()->RegisterDictionaryPref(path)`.
    pub fn register_dictionary_pref(&mut self, path: &str) {
        self.defaults
            .insert(path.to_string(), Value::Dict(DictValue::new()));
    }

    fn effective(&self, path: &str) -> Option<Value> {
        match self.values.get(path) {
            Some(value) => Some(value.clone()),
            None => self.defaults.get(path).cloned(),
        }
    }

    fn assert_registered(&self, path: &str, kind: &str) {
        let registered = matches!(
            (kind, self.defaults.get(path)),
            ("string", Some(Value::String(_)))
                | ("time", Some(Value::Double(_)))
                | ("dict", Some(Value::Dict(_)))
                | ("any", Some(_))
        );
        assert!(
            registered,
            "CHECK(pref registered with matching type: {path})"
        );
    }
}

#[cfg(any(test, feature = "test-support"))]
impl PrefService for TestingPrefServiceSimple {
    fn get_string(&self, path: &str) -> String {
        self.assert_registered(path, "string");
        match self.effective(path) {
            Some(Value::String(value)) => value,
            _ => String::new(),
        }
    }

    fn set_string(&mut self, path: &str, value: &str) {
        self.assert_registered(path, "string");
        self.values
            .insert(path.to_string(), Value::String(value.to_string()));
    }

    fn get_time(&self, path: &str) -> Time {
        self.assert_registered(path, "time");
        match self.effective(path) {
            Some(Value::Double(seconds)) => Time::from_seconds_since_unix_epoch(seconds),
            _ => Time::NULL,
        }
    }

    fn set_time(&mut self, path: &str, value: Time) {
        self.assert_registered(path, "time");
        // `PrefService::SetTime` يحفظ ثواني Unix كـdouble؛
        // الفارغ ‎-11644473600.0 ويعود فارغًا عند القراءة.
        self.values.insert(
            path.to_string(),
            Value::Double(value.in_seconds_f_since_unix_epoch()),
        );
    }

    fn get_value(&self, path: &str) -> Value {
        self.assert_registered(path, "any");
        self.effective(path).unwrap_or(Value::Null)
    }

    fn get_dict(&self, path: &str) -> DictValue {
        self.assert_registered(path, "dict");
        match self.effective(path) {
            Some(Value::Dict(dict)) => dict,
            _ => DictValue::new(),
        }
    }

    fn set_user_pref(&mut self, path: &str, value: Value) {
        self.assert_registered(path, "any");
        self.values.insert(path.to_string(), value);
    }

    fn scoped_dict_pref_update_set(&mut self, path: &str, key: &str, value: Value) {
        let mut dict = self.get_dict(path);
        dict.insert(key, value);
        self.values.insert(path.to_string(), Value::Dict(dict));
    }

    fn scoped_dict_pref_update_remove(&mut self, path: &str, key: &str) {
        let mut dict = self.get_dict(path);
        dict.remove(key);
        self.values.insert(path.to_string(), Value::Dict(dict));
    }
}

/// يقابل `GURL` بتحليل أدنى: scheme/userinfo/host/path/query/
/// fragment. صالح إن وُجد `scheme://host` بلا مسافات وبـscheme
/// ومنفذ صالحين؛ غير ذلك `is_valid()` كاذبة وhost فارغ كما
/// `GURL("invalid")` في اختبار الأصل. التطبيع الكامل
/// (percent-encoding، IDN، إزالة النقط) عند حد الربط (عيب SERP-04).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GUrl {
    spec: String,
    valid: bool,
    scheme: String,
    userinfo: String,
    host: String,
    path: String,
    query: String,
    has_query: bool,
    fragment: String,
    has_fragment: bool,
}

impl GUrl {
    pub fn new(spec: &str) -> GUrl {
        let invalid = GUrl {
            spec: spec.to_string(),
            valid: false,
            scheme: String::new(),
            userinfo: String::new(),
            host: String::new(),
            path: String::new(),
            query: String::new(),
            has_query: false,
            fragment: String::new(),
            has_fragment: false,
        };
        if spec.is_empty() || spec.chars().any(|c| c.is_whitespace()) {
            return invalid;
        }
        let Some((scheme, rest)) = spec.split_once("://") else {
            return invalid;
        };
        let mut scheme_chars = scheme.chars();
        let scheme_valid = match scheme_chars.next() {
            Some(first) => {
                first.is_ascii_alphabetic()
                    && scheme_chars
                        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
            }
            None => false,
        };
        if !scheme_valid {
            return invalid;
        }
        let (authority, tail) = match rest.find(['/', '?', '#']) {
            Some(index) => rest.split_at(index),
            None => (rest, ""),
        };
        let (userinfo, host_port) = match authority.rsplit_once('@') {
            Some((before_at, after_at)) => (before_at, after_at),
            None => ("", authority),
        };
        let (host, port) = if let Some(rest) = host_port.strip_prefix('[') {
            match rest.split_once(']') {
                Some((host, after)) => {
                    let port = match after.strip_prefix(':') {
                        Some(port) => Some(port),
                        None if after.is_empty() => None,
                        None => return invalid,
                    };
                    (format!("[{host}]"), port)
                }
                None => return invalid,
            }
        } else {
            match host_port.split_once(':') {
                Some((host, port)) => (host.to_string(), Some(port)),
                None => (host_port.to_string(), None),
            }
        };
        if host.is_empty() || host == "[]" {
            return invalid;
        }
        if let Some(port) = port {
            if port.is_empty()
                || !port.chars().all(|c| c.is_ascii_digit())
                || port.parse::<u32>().map_or(true, |value| value > 65_535)
            {
                return invalid;
            }
        }
        let (path, query, has_query, fragment, has_fragment) = parse_path_query(tail);
        GUrl {
            spec: spec.to_string(),
            valid: true,
            scheme: scheme.to_ascii_lowercase(),
            userinfo: userinfo.to_string(),
            host: host.to_ascii_lowercase(),
            path,
            query,
            has_query,
            fragment,
            has_fragment,
        }
    }

    /// `GURL::is_valid()`.
    pub fn is_valid(&self) -> bool {
        self.valid
    }

    /// `GURL::host()`.
    pub fn host(&self) -> &str {
        &self.host
    }

    /// `GURL::path()`.
    pub fn path(&self) -> &str {
        &self.path
    }

    /// `GURL::query()`.
    pub fn query(&self) -> &str {
        &self.query
    }

    /// `GURL::spec()`.
    pub fn spec(&self) -> &str {
        &self.spec
    }

    /// ما يفعله `GURL::Replacements::ClearPort()` ثم
    /// `ReplaceComponents` في `NormalizeUrl` بالمصنّف.
    pub fn clear_port(&self) -> GUrl {
        if !self.valid {
            return self.clone();
        }
        // ClearPort يزيل المنفذ وحده؛ userinfo وquery وfragment
        // تبقى كما في الأصل.
        let userinfo = if self.userinfo.is_empty() {
            String::new()
        } else {
            format!("{}@", self.userinfo)
        };
        let mut spec = format!("{}://{}{}{}", self.scheme, userinfo, self.host, self.path);
        if self.has_query {
            spec.push('?');
            spec.push_str(&self.query);
        }
        if self.has_fragment {
            spec.push('#');
            spec.push_str(&self.fragment);
        }
        GUrl::new(&spec)
    }
}

fn parse_path_query(tail: &str) -> (String, String, bool, String, bool) {
    let (without_fragment, fragment, has_fragment) = match tail.split_once('#') {
        Some((before, fragment)) => (before, fragment.to_string(), true),
        None => (tail, String::new(), false),
    };
    match without_fragment.split_once('?') {
        Some((path, query)) => (
            if path.is_empty() {
                "/".to_string()
            } else {
                path.to_string()
            },
            query.to_string(),
            true,
            fragment,
            has_fragment,
        ),
        None => (
            if without_fragment.is_empty() {
                "/".to_string()
            } else {
                without_fragment.to_string()
            },
            String::new(),
            false,
            fragment,
            has_fragment,
        ),
    }
}

/// يقابل `net::GetValueForKeyInQuery(url, key, &value)`: `Some`
/// بالقيمة إن وُجد المفتاح (ولو فارغة)، و`None` إن غاب. المفتاح
/// والقيمة مفكوكا percent/`+` كما `net::QueryIterator` في
/// الأصل؛ بقية تطبيع GURL عند حد الربط (عيب SERP-04).
pub fn get_value_for_key_in_query(url: &GUrl, key: &str) -> Option<String> {
    for pair in url.query().split('&') {
        if pair.is_empty() {
            continue;
        }
        match pair.split_once('=') {
            Some((name, value)) if unescape_query_component(name) == key => {
                return Some(unescape_query_component(value));
            }
            None if unescape_query_component(pair) == key => {
                return Some(String::new());
            }
            _ => {}
        }
    }
    None
}

fn unescape_query_component(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        match bytes.get(index) {
            Some(b'+') => {
                decoded.push(b' ');
                index += 1;
            }
            Some(b'%') => {
                let hex = |offset: usize| -> Option<u8> {
                    match bytes.get(index + offset) {
                        Some(byte @ b'0'..=b'9') => Some(byte - b'0'),
                        Some(byte @ b'a'..=b'f') => Some(byte - b'a' + 10),
                        Some(byte @ b'A'..=b'F') => Some(byte - b'A' + 10),
                        _ => None,
                    }
                };
                match (hex(1), hex(2)) {
                    (Some(high), Some(low)) => {
                        decoded.push(high * 16 + low);
                        index += 3;
                    }
                    _ => {
                        decoded.push(b'%');
                        index += 1;
                    }
                }
            }
            Some(byte) => {
                decoded.push(*byte);
                index += 1;
            }
            None => break,
        }
    }
    String::from_utf8_lossy(&decoded).into_owned()
}

/// يقابل `SearchEngineType` (Chromium) رمزيًا: المحركات الثمانية
/// المسموحة في المصنّف، و`SEARCH_ENGINE_STARTER_PACK_ASK_BRAVE_SEARCH`
/// (= 100 كما في chromium_src)، و`SEARCH_ENGINE_MAX` (= 101)،
/// وبقية قيم Chromium تمر برقمها عند حد الربط دون اختراع أسماء أو
/// أرقام للمسماة (عيب SERP-03).
#[derive(Clone, Copy, Debug)]
pub enum SearchEngineType {
    /// `SEARCH_ENGINE_BING`.
    Bing,
    /// `SEARCH_ENGINE_GOOGLE`.
    Google,
    /// `SEARCH_ENGINE_YAHOO`.
    Yahoo,
    /// `SEARCH_ENGINE_DUCKDUCKGO`.
    Duckduckgo,
    /// `SEARCH_ENGINE_QWANT`.
    Qwant,
    /// `SEARCH_ENGINE_ECOSIA`.
    Ecosia,
    /// `SEARCH_ENGINE_BRAVE`.
    Brave,
    /// `SEARCH_ENGINE_STARTPAGE`.
    Startpage,
    /// `SEARCH_ENGINE_STARTER_PACK_ASK_BRAVE_SEARCH` = 100.
    StarterPackAskBraveSearch,
    /// `SEARCH_ENGINE_MAX` = 101.
    Max,
    /// قيمة Chromium أخرى برقمها عند حد الربط.
    Chromium(i32),
}

impl SearchEngineType {
    fn normalized(self) -> SearchEngineType {
        match self {
            SearchEngineType::Chromium(100) => SearchEngineType::StarterPackAskBraveSearch,
            SearchEngineType::Chromium(101) => SearchEngineType::Max,
            other => other,
        }
    }
}

impl PartialEq for SearchEngineType {
    fn eq(&self, other: &Self) -> bool {
        // Chromium(100/101) هي نفس قيمتي Ask/MAX المسماتين.
        match (self.normalized(), other.normalized()) {
            (SearchEngineType::Chromium(left), SearchEngineType::Chromium(right)) => left == right,
            (left, right) => std::mem::discriminant(&left) == std::mem::discriminant(&right),
        }
    }
}

impl Eq for SearchEngineType {}

impl std::hash::Hash for SearchEngineType {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        match self.normalized() {
            SearchEngineType::Chromium(value) => {
                10u8.hash(state);
                value.hash(state);
            }
            other => {
                let discriminant: u8 = match other {
                    SearchEngineType::Bing => 0,
                    SearchEngineType::Google => 1,
                    SearchEngineType::Yahoo => 2,
                    SearchEngineType::Duckduckgo => 3,
                    SearchEngineType::Qwant => 4,
                    SearchEngineType::Ecosia => 5,
                    SearchEngineType::Brave => 6,
                    SearchEngineType::Startpage => 7,
                    SearchEngineType::StarterPackAskBraveSearch => 8,
                    SearchEngineType::Max => 9,
                    SearchEngineType::Chromium(_) => 10,
                };
                discriminant.hash(state);
            }
        }
    }
}

impl SearchEngineType {
    /// `SEARCH_ENGINE_STARTER_PACK_ASK_BRAVE_SEARCH` رقميًا كما في
    /// `chromium_src/components/search_engines/search_engine_type.h:11`.
    pub const STARTER_PACK_ASK_BRAVE_SEARCH_VALUE: i32 = 100;
    /// `SEARCH_ENGINE_MAX` رقميًا (التالي بعد 100 في نفس السطر).
    pub const MAX_VALUE: i32 = 101;

    /// تحويل رقم Chromium عند حد الربط؛ المسماة بلا أرقام معروفة
    /// في اللقطة فلا تُدّعى، و100/101 وحدهما محسومان من المصدر.
    pub fn from_chromium_value(value: i32) -> SearchEngineType {
        match value {
            Self::STARTER_PACK_ASK_BRAVE_SEARCH_VALUE => {
                SearchEngineType::StarterPackAskBraveSearch
            }
            Self::MAX_VALUE => SearchEngineType::Max,
            other => SearchEngineType::Chromium(other),
        }
    }
}

/// يقابل `template_url_starter_pack_data::StarterPackId` بقدر
/// المقارنة المستعملة في المصنّف.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StarterPackId {
    /// `StarterPackId::kAskBraveSearch`.
    AskBraveSearch,
    /// أي starter pack آخر برمزه عند حد الربط.
    Other(String),
    /// ليس starter pack.
    None,
}

/// يقابل `TemplateURLData` معتمًا: بياناته عند حد الربط، والمصنّف
/// يمررها فقط إلى بناء `TemplateURL` كما في الأصل.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TemplateUrlData {
    pub opaque: String,
}

impl TemplateUrlData {
    pub fn new(opaque: &str) -> TemplateUrlData {
        TemplateUrlData {
            opaque: opaque.to_string(),
        }
    }
}

/// يقابل `TemplateURLPrepopulateData::PrepopulatedEngine` بقدر
/// الحقلين اللذين يقرأهما المصنّف: `type` وبيانات بناء القالب
/// (في الأصل `TemplateURLDataFromPrepopulatedEngine(engine)`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PrepopulatedEngine {
    pub engine_type: SearchEngineType,
    pub template_url_data: TemplateUrlData,
}

/// حد ربط Chromium: `TemplateURL` بالدوال التي يستدعيها المصنّف.
/// مطابقة قالب البحث (`IsSearchURL` بقواعد `{searchTerms}`) و
/// `KeepSearchTermsInURL` و`GetEngineType` تنفيذها عند الربط
/// (عيب SERP-02)؛ قرارات المصنّف حولها مترجمة حرفيًا.
pub trait TemplateUrl {
    /// `TemplateURL::IsSearchURL(url, SearchTermsData())`.
    fn is_search_url(&self, url: &GUrl) -> bool;
    /// `TemplateURL::KeepSearchTermsInURL(url, SearchTermsData(),
    /// keep_search_intent_params=false, normalize_search_terms=true,
    /// &out_url, nullptr)`.
    fn keep_search_terms_in_url(&self, url: &GUrl) -> GUrl;
    /// `TemplateURL::starter_pack_id()`.
    fn starter_pack_id(&self) -> StarterPackId;
    /// `TemplateURL::GetEngineType(SearchTermsData())`.
    fn get_engine_type(&self) -> SearchEngineType;
}

/// حد ربط Chromium لمصادر بيانات المصنّف خارج المكوّن:
/// `regional_capabilities::GetAllPrepopulatedEngines()` و
/// `TemplateURLPrepopulateData::kBraveEngines` و
/// `template_url_starter_pack_data::ask_brave_search` وبناء
/// `TemplateURL` من `TemplateURLData` (عيب SERP-02).
pub trait ClassifierEnvironment {
    fn all_prepopulated_engines(&self) -> Vec<PrepopulatedEngine>;
    fn brave_engines(&self) -> Vec<PrepopulatedEngine>;
    fn ask_brave_search_data(&self) -> TemplateUrlData;
    fn build_template_url(&self, data: &TemplateUrlData) -> Box<dyn TemplateUrl>;
}

#[cfg(test)]
mod tests {
    use super::*;

    /// لا اختبارات أصلية لهذه الحدود في المكوّن؛ اختباراتنا على
    /// القدر الذي تقرأه وحدات serp_metrics فقط.
    #[test]
    fn time_utc_midnight_and_null_ordering() {
        let time = Time::from_utc_string("2050-01-04 12:35:56");
        assert_eq!(
            time.map(|time| time.utc_midnight()),
            Time::from_utc_string("2050-01-04 00:00:00")
        );
        assert!(Time::NULL < Time::from_seconds_since_unix_epoch(0.0));
        assert_eq!(Time::from_utc_string("invalid"), None);
        assert_eq!(Time::from_utc_string("InvalidDate"), None);
        assert_eq!(
            Time::from_utc_string("2050-01-04"),
            Time::from_utc_string("2050-01-04 00:00:00")
        );
        assert_eq!(
            Time::from_utc_string("29 Feb 2052 12:00:00")
                .map(|time| time.utc_midnight().in_seconds_f_since_unix_epoch()),
            Some(2_592_777_600.0)
        );
        // الفارغ 1601-01-01 كما في الأصل، لا صفر Unix.
        assert_eq!(
            Time::NULL.in_seconds_f_since_unix_epoch(),
            -11_644_473_600.0
        );
        assert_eq!(
            Time::from_seconds_since_unix_epoch(-11_644_473_600.0),
            Time::NULL
        );
        assert!(Time::NULL + days(1) > Time::NULL);
        assert_eq!((Time::NULL + days(1)) - Time::NULL, days(1));
        // سنة ضخمة فشل تحليل لا فيض/إيقاف Rust صرف.
        assert_eq!(Time::from_utc_string("999999999-01-01"), None);
        assert_eq!(Time::from_utc_string("4294967297-01-01"), None);
        assert!(days(i64::MAX) > days(0));
        assert!(days(i64::MIN) < days(0));
        assert!(hours(i64::MAX) > hours(0));
    }

    #[test]
    fn local_midnight_offsets_match_test_zones() {
        // 2050-01-04 12:35:56 UTC؛ منتصف الليل المحلي في Tokyo
        // (+9) هو 2050-01-04 15:00 UTC لليوم التالي محليًا؟ لا:
        // الوقت المحلي 21:35 في 4 يناير، فمنتصفه 3 يناير 15:00 UTC.
        let time = Time::from_utc_string("2050-01-04 12:35:56");
        let previous = set_local_timezone("Asia/Tokyo");
        assert_eq!(
            time.map(|time| time.local_midnight()),
            Time::from_utc_string("2050-01-03 15:00:00")
        );
        set_local_timezone(&previous);
        // يوم انتقال DST: منتصف ليل Paris في 2026-03-29 هو
        // 2026-03-28 23:00 UTC (CET) ولو الوقت بعد الانتقال.
        let previous = set_local_timezone("Europe/Paris");
        assert_eq!(
            Time::from_utc_string("2026-03-29 12:00:00").map(|time| time.local_midnight()),
            Time::from_utc_string("2026-03-28 23:00:00")
        );
        assert_eq!(
            Time::from_utc_string("2026-10-25 12:00:00").map(|time| time.local_midnight()),
            Time::from_utc_string("2026-10-24 22:00:00")
        );
        set_local_timezone(&previous);
    }

    #[test]
    fn gurl_host_path_query_and_clear_port() {
        let url = GUrl::new("https://www.startpage.com:8443/sp/search?q=foo&t=web");
        assert!(url.is_valid());
        assert_eq!(url.host(), "www.startpage.com");
        assert_eq!(url.path(), "/sp/search");
        assert_eq!(
            get_value_for_key_in_query(&url, "q"),
            Some("foo".to_string())
        );
        assert_eq!(get_value_for_key_in_query(&url, "udm"), None);
        assert_eq!(
            url.clear_port().spec(),
            "https://www.startpage.com/sp/search?q=foo&t=web"
        );
        assert!(!GUrl::new("invalid").is_valid());
        assert_eq!(GUrl::new("invalid").host(), "");
        // ClearPort يبقي userinfo وfragment كما في الأصل.
        assert_eq!(
            GUrl::new("https://user:pass@example.com:8443/p?q=1#frag")
                .clear_port()
                .spec(),
            "https://user:pass@example.com/p?q=1#frag"
        );
        assert_eq!(GUrl::new("https://[::1]:8080/p").host(), "[::1]");
        assert!(!GUrl::new("https://example.com:abc/p").is_valid());
        assert!(!GUrl::new("https://example.com:99999/p").is_valid());
        assert!(!GUrl::new("1https://example.com/p").is_valid());
        // فك percent/+ في المفتاح والقيمة كما QueryIterator.
        let encoded = GUrl::new("https://www.google.com/search?q=a+b&%75dm=%31%34");
        assert_eq!(
            get_value_for_key_in_query(&encoded, "udm"),
            Some("14".to_string())
        );
        assert_eq!(
            get_value_for_key_in_query(&encoded, "q"),
            Some("a b".to_string())
        );
        assert_eq!(
            SearchEngineType::Chromium(100),
            SearchEngineType::StarterPackAskBraveSearch
        );
        assert_eq!(SearchEngineType::Chromium(101), SearchEngineType::Max);
    }

    #[test]
    #[should_panic(expected = "CHECK(pref registered with matching type: unregistered)")]
    fn testing_pref_service_unregistered_pref_panics() {
        let prefs = TestingPrefServiceSimple::new();
        let _ = prefs.get_string("unregistered");
    }
}
