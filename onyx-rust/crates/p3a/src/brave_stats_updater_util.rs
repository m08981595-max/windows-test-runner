/* Copyright (c) 2019 The Brave Authors. All rights reserved.
 * Copyright (c) 2026 The Brave Authors. All rights reserved.
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this file,
 * You can obtain one at https://mozilla.org/MPL/2.0/. */

//! أدوات محدّث Brave Stats — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفات بترتيب الأصل وقيمها وفروعها حرفيًا:
//! - `components/brave_stats/browser/brave_stats_updater_util.h`
//! - `components/brave_stats/browser/brave_stats_updater_util.cc`
//! - انعكاس
//!   `components/brave_stats/browser/brave_stats_updater_util_unittest.cc`
//!   بحالاته السبع والعشرين بنفس البيانات والتوقعات
//!   والترتيب (`base::Time::FromString` لتواريخ
//!   الاستعمال يقابله بناء منتصف ليل محلي بنفس التاريخ،
//!   و`FieldsAre` يقابله فحص الحقول نفسها).
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - شروط البناء (`BUILDFLAG(IS_WIN)` وغيرها و
//!   `ARCH_CPU_ARM64`/`ARCH_CPU_X86_64`) تقابلها شروط
//!   `cfg` في Rust بنفس الفروع والترتيب؛ فرع Mac بلا
//!   ARM64 ولا x86_64 في الأصل بلا عودة (سلوك غير
//!   معرف) يقابله هنا نص فارغ كفرع «غير ذلك» الأخير.
//! - `base::SysInfo::OperatingSystemArchitecture()`
//!   (Chromium، ليست في اللقطة) وسيط صريح
//!   `os_architecture` لا يُقرأ إلا في فرع Windows غير
//!   ARM64 كما الأصل.
//! - `std::localtime` و`strftime("%V")` و
//!   `LocalExplode`/`FromLocalExploded`: المنطقة
//!   المحلية عند حد [`crate::bounds`] (UTC هنا)، ورقم
//!   أسبوع ISO محسوب من التاريخ المحلي نفسه؛ فشل
//!   `StringToInt` في الأصل يعيد صفرًا وهو فرع لا
//!   يبلغه ناتج `strftime` الصحيح.
//! - `base::SplitStringPiece(..., TRIM_WHITESPACE,
//!   SPLIT_WANT_NONEMPTY)` و`base::StringToInt`
//!   (Chromium، ليستا في اللقطة): تقسيم على `-` مع
//!   تشذيب المسافات وإسقاط الفارغ، وتحليل عدد صحيح
//!   صارم كما `str::parse`.
//! - `GetAPIKey`: متغير البيئة `BRAVE_STATS_API_KEY`
//!   وقيمة buildflag `BRAVE_STATS_API_KEY` وسيطان
//!   صريحان؛ لا قيمة مفتاح مضمّنة في هذه الترجمة
//!   ولا تُنسخ من ملفات البناء.

use crate::bounds::{Exploded, Time};

/// يقابل `GetDateAsYMD(time, use_utc = false)` بصيغة
/// `"%d-%02d-%02d"` في الأصل.
pub fn get_date_as_ymd(time: Time, use_utc: bool) -> String {
    let exploded = if use_utc {
        time.utc_explode()
    } else {
        time.local_explode()
    };
    format!(
        "{}-{:02}-{:02}",
        exploded.year, exploded.month, exploded.day_of_month
    )
}

// Returns platform with architecture information i.e. winx64-bc, osxarm64-bc
/// يقابل `GetPlatformIdentifier()` بفروع البناء بترتيب
/// الأصل؛ `os_architecture` حد
/// `OperatingSystemArchitecture` (انظر رأس الملف).
pub fn get_platform_identifier(os_architecture: &str) -> String {
    #[cfg(target_os = "windows")]
    {
        #[cfg(target_arch = "aarch64")]
        {
            let _ = os_architecture;
            "winarm64-bc".to_string()
        }
        #[cfg(not(target_arch = "aarch64"))]
        {
            if os_architecture == "x86" {
                "winia32-bc".to_string()
            } else {
                "winx64-bc".to_string()
            }
        }
    }
    #[cfg(target_os = "macos")]
    {
        let _ = os_architecture;
        #[cfg(target_arch = "aarch64")]
        {
            "osxarm64-bc".to_string()
        }
        #[cfg(target_arch = "x86_64")]
        {
            "osx-bc".to_string()
        }
        #[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
        {
            String::new()
        }
    }
    #[cfg(target_os = "android")]
    {
        let _ = os_architecture;
        "android-bc".to_string()
    }
    #[cfg(target_os = "linux")]
    {
        let _ = os_architecture;
        #[cfg(target_arch = "aarch64")]
        {
            "linuxarm64-bc".to_string()
        }
        #[cfg(not(target_arch = "aarch64"))]
        {
            "linux-bc".to_string()
        }
    }
    #[cfg(target_os = "ios")]
    {
        let _ = os_architecture;
        "ios".to_string()
    }
    #[cfg(not(any(
        target_os = "windows",
        target_os = "macos",
        target_os = "android",
        target_os = "linux",
        target_os = "ios"
    )))]
    {
        let _ = os_architecture;
        String::new()
    }
}

// Returns platform without architecture information i.e. windows, macos
/// يقابل `GetGeneralPlatformIdentifier()` بفروع البناء
/// بترتيب الأصل.
pub fn get_general_platform_identifier() -> String {
    #[cfg(target_os = "windows")]
    {
        "windows".to_string()
    }
    #[cfg(target_os = "macos")]
    {
        "macos".to_string()
    }
    #[cfg(target_os = "linux")]
    {
        "linux".to_string()
    }
    #[cfg(target_os = "ios")]
    {
        "ios".to_string()
    }
    #[cfg(target_os = "android")]
    {
        "android".to_string()
    }
    #[cfg(not(any(
        target_os = "windows",
        target_os = "macos",
        target_os = "linux",
        target_os = "ios",
        target_os = "android"
    )))]
    {
        String::new()
    }
}

/// أيام منذ Unix epoch لتاريخ مفكك (حساب مدني قياسي؛
/// المنطقة المحلية عند حد [`crate::bounds`]).
fn days_since_unix_epoch(year: i64, month: i64, day: i64) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (month + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// يقابل `GetIsoWeekNumber(time)`: رقم أسبوع ISO
/// (`strftime "%V"`) للتاريخ المحلي.
pub fn get_iso_week_number(time: Time) -> i32 {
    let exploded = time.local_explode();
    let days = days_since_unix_epoch(
        i64::from(exploded.year),
        i64::from(exploded.month),
        i64::from(exploded.day_of_month),
    );
    // يوم الأسبوع بصفر الاثنين؛ خميس الأسبوع نفسه يحدد
    // سنة ISO.
    let weekday_monday_zero = i64::from((exploded.day_of_week + 6) % 7);
    let thursday = days - weekday_monday_zero + 3;
    // سنة الخميس: أول خميس في سنته هو في الأسبوع 1.
    let thursday_time =
        Time::from_milliseconds_since_unix_epoch(thursday * Time::K_MILLISECONDS_PER_DAY);
    let iso_year = i64::from(thursday_time.utc_explode().year);
    let jan_first = days_since_unix_epoch(iso_year, 1, 1);
    // خميس أسبوع 1: الخميس الواقع في أسبوع 1 يناير.
    let jan_first_weekday = (jan_first + 3).rem_euclid(7); // صفر الاثنين: 1970-01-01 خميس = 3
    let first_thursday = jan_first - jan_first_weekday + 3;
    ((thursday - first_thursday) / 7 + 1) as i32
}

/// يقابل `GetLastMondayTime(time)` بفرعه وحسابه كما
/// الأصل.
pub fn get_last_monday_time(time: Time) -> Time {
    let exploded = time.local_explode();

    let days_adjusted = if exploded.day_of_week == 0 {
        6
    } else {
        exploded.day_of_week - 1
    };
    Time::from_milliseconds_since_unix_epoch(
        time.in_milliseconds_since_unix_epoch()
            - i64::from(days_adjusted) * Time::K_MILLISECONDS_PER_DAY,
    )
}

/// يقابل `GetYMDAsDate(ymd, use_utc = false)` بفروعه
/// بترتيب الأصل.
pub fn get_ymd_as_date(ymd: &str, use_utc: bool) -> Option<Time> {
    // SplitStringPiece(ymd, "-", TRIM_WHITESPACE,
    // SPLIT_WANT_NONEMPTY)
    let pieces: Vec<&str> = ymd
        .split('-')
        // TRIM_WHITESPACE في الأصل مسافات ASCII فقط.
        .map(|piece| piece.trim_matches(|c| matches!(c, ' ' | '\t' | '\r' | '\n')))
        .filter(|piece| !piece.is_empty())
        .collect();
    if pieces.len() != 3 {
        return None;
    }

    let exploded = Exploded {
        year: pieces[0].parse::<i32>().ok()?,
        month: pieces[1].parse::<i32>().ok()?,
        day_of_month: pieces[2].parse::<i32>().ok()?,
        ..Exploded::default()
    };

    if !exploded.has_valid_values() {
        return None;
    }

    if use_utc {
        Time::from_utc_exploded(&exploded)
    } else {
        Time::from_local_exploded(&exploded)
    }
}

/// اسم متغير البيئة في `GetAPIKey()` حرفيًا كما الأصل.
pub const K_BRAVE_STATS_API_KEY_ENV_VAR: &str = "BRAVE_STATS_API_KEY";

/// يقابل `GetAPIKey()`: قيمة متغير البيئة
/// `BRAVE_STATS_API_KEY` إن وجدت وإلا قيمة buildflag؛
/// كلتاهما وسيطان صريحان ولا مفتاح مضمّن (انظر الرأس).
pub fn get_api_key(env_value: Option<String>, buildflag_value: &str) -> String {
    env_value.unwrap_or_else(|| buildflag_value.to_string())
}

/// يقابل `GetAPIKey()` بقراءة متغير البيئة نفسه كما
/// `base::Environment::Create()->GetVar(...)` في
/// الأصل؛ قيمة buildflag وحدها وسيط صريح ولا مفتاح
/// مضمّن.
pub fn get_api_key_from_env(buildflag_value: &str) -> String {
    get_api_key(
        std::env::var(K_BRAVE_STATS_API_KEY_ENV_VAR).ok(),
        buildflag_value,
    )
}

/// يقابل `kIsInactiveUser = 0`.
pub const K_IS_INACTIVE_USER: u8 = 0;
/// يقابل `kIsDailyUser = (1 << 0)`.
pub const K_IS_DAILY_USER: u8 = 1 << 0;
/// يقابل `kIsWeeklyUser = (1 << 1)`.
pub const K_IS_WEEKLY_USER: u8 = 1 << 1;
/// يقابل `kIsMonthlyUser = (1 << 2)`.
pub const K_IS_MONTHLY_USER: u8 = 1 << 2;

// This is a helper method for dealing with timestamps set by other services in
// the browser. This method makes the assumption that enabling the service
// required a user interaction, and thus the uasge ping for the current day has
// already fired. All calculations for daily, weekly, and monthly can use a
// caller-specified timestamp as a reference, to accomodate non-reactive
// services (stats_updater).
//
// The method returns a bitstring with the following values according to the
// timestamp. All unannotated fields are unused.
//
// 0b00000000
//        |||
//        |||_____ Daily
//        ||______ Weekly
//        |_______ Monthly
/// يقابل `UsageBitfieldFromTimestamp(last_usage_time,
/// last_reported_usage_time)` بفروعه بترتيب الأصل.
pub fn usage_bitfield_from_timestamp(last_usage_time: Time, last_reported_usage_time: Time) -> u8 {
    let mut result = K_IS_INACTIVE_USER;

    let usage_time_exp = last_usage_time.local_explode();
    let report_time_exp = last_reported_usage_time.local_explode();

    let is_year_diff = report_time_exp.year != usage_time_exp.year;
    let is_month_diff = report_time_exp.month != usage_time_exp.month;

    if is_year_diff || is_month_diff {
        result |= K_IS_MONTHLY_USER;
    }
    if is_year_diff
        || get_iso_week_number(last_usage_time) != get_iso_week_number(last_reported_usage_time)
    {
        result |= K_IS_WEEKLY_USER;
    }
    if is_year_diff || is_month_diff || usage_time_exp.day_of_month != report_time_exp.day_of_month
    {
        result |= K_IS_DAILY_USER;
    }

    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn time_from_local(year: i32, month: i32, day: i32) -> Time {
        Time::from_local_exploded(&Exploded {
            year,
            month,
            day_of_month: day,
            ..Exploded::default()
        })
        .unwrap()
    }

    fn time_from_utc(year: i32, month: i32, day: i32) -> Time {
        Time::from_utc_exploded(&Exploded {
            year,
            month,
            day_of_month: day,
            ..Exploded::default()
        })
        .unwrap()
    }

    // انعكاس GetYMDAsDateParsesValidLocalDate.
    #[test]
    fn get_ymd_as_date_parses_valid_local_date() {
        let time = get_ymd_as_date("2018-06-22", false).unwrap();
        let exploded = time.local_explode();
        assert_eq!(
            exploded,
            Exploded {
                year: 2018,
                month: 6,
                day_of_week: 5,
                day_of_month: 22,
                hour: 0,
                minute: 0,
                second: 0,
                millisecond: 0,
            }
        );
    }

    // انعكاس GetYMDAsDateParsesValidUtcDate.
    #[test]
    fn get_ymd_as_date_parses_valid_utc_date() {
        let time = get_ymd_as_date("2018-06-22", true).unwrap();
        let exploded = time.utc_explode();
        assert_eq!(
            exploded,
            Exploded {
                year: 2018,
                month: 6,
                day_of_week: 5,
                day_of_month: 22,
                hour: 0,
                minute: 0,
                second: 0,
                millisecond: 0,
            }
        );
    }

    // انعكاس GetYMDAsDateReturnsNulloptForEmptyLocalDate.
    #[test]
    fn get_ymd_as_date_returns_nullopt_for_empty_local_date() {
        assert!(get_ymd_as_date("", false).is_none());
    }

    // انعكاس GetYMDAsDateReturnsNulloptForEmptyUtcDate.
    #[test]
    fn get_ymd_as_date_returns_nullopt_for_empty_utc_date() {
        assert!(get_ymd_as_date("", true).is_none());
    }

    // انعكاس GetYMDAsDateReturnsNulloptForInvalidOnePieceLocalDate.
    #[test]
    fn get_ymd_as_date_returns_nullopt_for_invalid_one_piece_local_date() {
        assert!(get_ymd_as_date("2018", false).is_none());
    }

    // انعكاس GetYMDAsDateReturnsNulloptForInvalidOnePieceUtcDate.
    #[test]
    fn get_ymd_as_date_returns_nullopt_for_invalid_one_piece_utc_date() {
        assert!(get_ymd_as_date("2018", true).is_none());
    }

    // انعكاس GetYMDAsDateReturnsNulloptForInvalidTwoPiecesLocalDate.
    #[test]
    fn get_ymd_as_date_returns_nullopt_for_invalid_two_pieces_local_date() {
        assert!(get_ymd_as_date("2018-06", false).is_none());
    }

    // انعكاس GetYMDAsDateReturnsNulloptForInvalidTwoPiecesUtcDate.
    #[test]
    fn get_ymd_as_date_returns_nullopt_for_invalid_two_pieces_utc_date() {
        assert!(get_ymd_as_date("2018-06", true).is_none());
    }

    // انعكاس GetYMDAsDateReturnsNulloptForNonNumericLocalDate.
    #[test]
    fn get_ymd_as_date_returns_nullopt_for_non_numeric_local_date() {
        assert!(get_ymd_as_date("xxxx-xx-xx", false).is_none());
    }

    // انعكاس GetYMDAsDateReturnsNulloptForNonNumericUtcDate.
    #[test]
    fn get_ymd_as_date_returns_nullopt_for_non_numeric_utc_date() {
        assert!(get_ymd_as_date("xxxx-xx-xx", true).is_none());
    }

    // انعكاس GetYMDAsDateReturnsNulloptForInvalidLocalMonth.
    #[test]
    fn get_ymd_as_date_returns_nullopt_for_invalid_local_month() {
        assert!(get_ymd_as_date("2018-13-01", false).is_none());
    }

    // انعكاس GetYMDAsDateReturnsNulloptForInvalidUtcMonth.
    #[test]
    fn get_ymd_as_date_returns_nullopt_for_invalid_utc_month() {
        assert!(get_ymd_as_date("2018-13-01", true).is_none());
    }

    // انعكاس GetYMDAsDateReturnsNulloptForInvalidLocalDay.
    #[test]
    fn get_ymd_as_date_returns_nullopt_for_invalid_local_day() {
        assert!(get_ymd_as_date("2018-02-32", false).is_none());
    }

    // انعكاس GetYMDAsDateReturnsNulloptForInvalidUtcDay.
    #[test]
    fn get_ymd_as_date_returns_nullopt_for_invalid_utc_day() {
        assert!(get_ymd_as_date("2018-02-32", true).is_none());
    }

    // انعكاس GetDateAsYMDFormatsLocalDate.
    #[test]
    fn get_date_as_ymd_formats_local_date() {
        let time = time_from_local(2018, 6, 22);
        assert_eq!("2018-06-22", get_date_as_ymd(time, false));
    }

    // انعكاس GetDateAsYMDCorrectlyFormatsUtcDate.
    #[test]
    fn get_date_as_ymd_correctly_formats_utc_date() {
        let time = time_from_utc(2018, 6, 22);
        assert_eq!("2018-06-22", get_date_as_ymd(time, true));
    }

    // انعكاس GetDateAsYMDReturnsOriginalStringForLocalTime.
    #[test]
    fn get_date_as_ymd_returns_original_string_for_local_time() {
        let time = get_ymd_as_date("2018-06-22", false).unwrap();
        assert_eq!("2018-06-22", get_date_as_ymd(time, false));
    }

    // انعكاس GetDateAsYMDReturnsOriginalStringForUtcTime.
    #[test]
    fn get_date_as_ymd_returns_original_string_for_utc_time() {
        let time = get_ymd_as_date("2018-06-22", true).unwrap();
        assert_eq!("2018-06-22", get_date_as_ymd(time, true));
    }

    // انعكاس GetYMDAsDateForLocalTime.
    #[test]
    fn get_ymd_as_date_for_local_time() {
        let time = time_from_local(2018, 6, 22);
        let ymd = get_date_as_ymd(time, false);
        assert_eq!(Some(time), get_ymd_as_date(&ymd, false));
    }

    // انعكاس GetYMDAsDateForUtcTime.
    #[test]
    fn get_ymd_as_date_for_utc_time() {
        let time = time_from_utc(2018, 6, 22);
        let ymd = get_date_as_ymd(time, true);
        assert_eq!(Some(time), get_ymd_as_date(&ymd, true));
    }

    // انعكاس GetIsoWeekNumber.
    #[test]
    fn get_iso_week_number_original_test() {
        let mut exploded = Exploded {
            hour: 0,
            minute: 0,
            second: 0,
            millisecond: 0,
            day_of_week: 1,
            day_of_month: 29,
            month: 7,
            year: 2019,
        };

        let time = Time::from_local_exploded(&exploded).unwrap();
        assert_eq!(get_iso_week_number(time), 31);

        exploded.day_of_month = 30;
        exploded.month = 9;

        let time = Time::from_local_exploded(&exploded).unwrap();
        assert_eq!(get_iso_week_number(time), 40);

        exploded.day_of_month = 1;
        exploded.month = 9;
        exploded.day_of_week = 0;

        let time = Time::from_local_exploded(&exploded).unwrap();
        assert_eq!(get_iso_week_number(time), 35);
    }

    // انعكاس UsageBitstringDaily؛ FromString لتواريخ
    // الأصل يقابله منتصف ليل محلي بنفس التاريخ.
    #[test]
    fn usage_bitstring_daily() {
        let last_use = time_from_local(2020, 3, 31);
        let last_reported_use = time_from_local(2020, 3, 30);

        assert_eq!(
            0b001,
            usage_bitfield_from_timestamp(last_use, last_reported_use)
        );
    }

    // انعكاس UsageBitstringWeekly.
    #[test]
    fn usage_bitstring_weekly() {
        let last_use = time_from_local(2020, 3, 31);
        let last_reported_use = time_from_local(2020, 3, 26);

        assert_eq!(
            0b011,
            usage_bitfield_from_timestamp(last_use, last_reported_use)
        );
    }

    // انعكاس UsageBitstringMonthlySameWeek.
    #[test]
    fn usage_bitstring_monthly_same_week() {
        let last_use = time_from_local(2020, 7, 1);
        let last_reported_use = time_from_local(2020, 6, 30);

        assert_eq!(
            0b101,
            usage_bitfield_from_timestamp(last_use, last_reported_use)
        );
    }

    // انعكاس UsageBitstringMonthlyDiffWeek.
    #[test]
    fn usage_bitstring_monthly_diff_week() {
        let last_use = time_from_local(2020, 3, 1);
        let last_reported_use = time_from_local(2020, 2, 15);

        assert_eq!(
            0b111,
            usage_bitfield_from_timestamp(last_use, last_reported_use)
        );
    }

    // انعكاس UsageBitstringInactive.
    #[test]
    fn usage_bitstring_inactive() {
        let last_use = time_from_local(2020, 3, 31);
        let last_reported_use = time_from_local(2020, 3, 31);

        assert_eq!(
            0b000,
            usage_bitfield_from_timestamp(last_use, last_reported_use)
        );
    }

    // انعكاس UsageBitstringNeverUsed.
    #[test]
    fn usage_bitstring_never_used() {
        assert_eq!(0b000, usage_bitfield_from_timestamp(Time::NULL, Time::NULL));
    }

    #[test]
    fn platform_identifiers_for_this_build() {
        // من عندنا: فرع البناء الحالي فقط؛ بقية الفروع
        // بترتيب الأصل في متن الدالتين.
        #[cfg(all(target_os = "linux", not(target_arch = "aarch64")))]
        {
            assert_eq!(get_platform_identifier("x86_64"), "linux-bc");
            assert_eq!(get_general_platform_identifier(), "linux");
        }
        #[cfg(all(target_os = "linux", target_arch = "aarch64"))]
        {
            assert_eq!(get_platform_identifier("aarch64"), "linuxarm64-bc");
            assert_eq!(get_general_platform_identifier(), "linux");
        }
    }

    #[test]
    fn last_monday_and_api_key() {
        // من عندنا: 2018-06-22 جمعة، اثنينه 2018-06-18؛
        // والأحد 2018-06-24 اثنينه 2018-06-18 أيضًا.
        let friday = time_from_local(2018, 6, 22);
        assert_eq!(
            get_date_as_ymd(get_last_monday_time(friday), false),
            "2018-06-18"
        );
        let sunday = time_from_local(2018, 6, 24);
        assert_eq!(
            get_date_as_ymd(get_last_monday_time(sunday), false),
            "2018-06-18"
        );
        let monday = time_from_local(2018, 6, 18);
        assert_eq!(get_last_monday_time(monday), monday);

        assert_eq!(
            get_api_key(Some("env-value".to_string()), "buildflag-value"),
            "env-value"
        );
        assert_eq!(get_api_key(None, "buildflag-value"), "buildflag-value");
        // مراجعة 6: اسم متغير البيئة حرفي في الكود.
        assert_eq!(K_BRAVE_STATS_API_KEY_ENV_VAR, "BRAVE_STATS_API_KEY");
    }
}
