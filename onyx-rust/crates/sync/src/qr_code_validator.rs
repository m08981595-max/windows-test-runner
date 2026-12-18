// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at http://mozilla.org/MPL/2.0/.
//
// ترجمة إلى Rust من brave-core (MPL 2.0)، commit
// `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1):
// - `components/brave_sync/qr_code_validator.h`
// - `components/brave_sync/qr_code_validator.cc`
// الاختبارات تعكس `components/brave_sync/qr_code_validator_unittest.cc`.
//
// مكافئة موثقة في `is_valid_seed_hex` (لا بديل مخترع):
// الأصل يفك الـhex إلى بايتات، ويشترط 32 بايت، ثم يولّد عبارة BIP39
// منها عبر `crypto::PassphraseFromBytes32` ويشترط ألا تكون فارغة وأن
// تكون 24 كلمة. توليد عبارة BIP39 من إنتروبيا 32 بايت لا يمكن أن
// يفشل سلوكيًا: 256 بت إنتروبيا + 8 بت checksum = 264 بت = 24 كلمة
// دائمًا لأي 32 بايت (الفشل الوحيد في مكتبة wally هو فشل تخصيص،
// ويقابله في الأصل `CHECK` ينهي العملية). لذلك الشرطان الأخيران
// محققان حتمًا متى تحقق شرط الـ32 بايت، والفحص المكافئ هو: بعد قصّ
// " \n\t" يكون النص 64 حرف hex بالضبط. بهذا لا تحتاج الوحدة قائمة
// كلمات BIP39 (غير موجودة أصلًا في لقطة السورس: مجلد
// `third_party/bip39wally-core-native` غائب) ولا تشفيرًا، والسلوك
// المرئي مطابق حالة بحالة. ترجمة `crypto` نفسها (PassphraseFromBytes32
// وغيرها) وحدة لاحقة مستقلة.

use crate::qr_code_data::{now_unix_us, QrCodeData, CURRENT_QR_CODE_DATA_VERSION};

/// مقابل `QrCodeDataValidationResult` بقيمه الرقمية نفسها.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(i32)]
pub enum QrCodeDataValidationResult {
    Valid = 0,
    NotWellFormed = 1,
    VersionNotRecognized = 2,
    VersionDeprecated = 3,
    Expired = 4,
    ValidForTooLong = 5,
}

/// مقابل `kIntervalForValidForTooLong` = 60 دقيقة، بالمللي ثانية.
const INTERVAL_FOR_VALID_FOR_TOO_LONG_MS: i64 = 60 * 60_000;
/// مقابل `kSeedBytesCount`.
const SEED_BYTES_COUNT: usize = 32;
/// مقابل `kPassphraseWordsCount`: عدد كلمات عبارة BIP39 من 32 بايت
/// حتمًا (انظر مكافئة رأس الملف)؛ لا يُفحص مباشرة هنا لأن توليد
/// العبارة نفسه غير مترجم بعد (عيب-11).
#[allow(dead_code)]
const PASSPHRASE_WORDS_COUNT: usize = 24;
/// مقابل `kQRv1SunsetDate` = "Sat, 1 Jan 2022 00:00:00 GMT"
/// بالمللي ثانية منذ Unix epoch (1640995200 ثانية).
const QR_V1_SUNSET_DAY_UNIX_MS: i64 = 1_640_995_200_000;

/// مقابل `QrCodeDataValidator::GetQRv1SunsetDay`.
///
/// الأصل يهيّئ `base::Time` كسولًا من نص UTC مع `CHECK` على نجاح
/// التحويل؛ هنا ثابت وقت ترجمة بنفس القيمة، فلا تهيئة ولا فشل ممكن.
pub const fn qr_v1_sunset_day_unix_ms() -> i64 {
    QR_V1_SUNSET_DAY_UNIX_MS
}

/// مقابل `QrCodeDataValidator::ValidateQrDataJson` بساعة النظام،
/// بدقة الميكروثانية كما `base::Time::Now()` في الأصل (عيب-10):
/// اقتطاع «الآن» إلى مللي ثانية كان يقلب حكم الانتهاء/الصلاحية
/// داخل أول مللي ثانية بعد الحد.
pub fn validate_qr_data_json(qr_data_string: &str) -> QrCodeDataValidationResult {
    validate_qr_data_json_at_us(qr_data_string, now_unix_us())
}

/// نفس التحقق بـ«الآن» مُمرَّرة بالمللي ثانية (اختبارات الحدود).
#[cfg(test)]
pub(crate) fn validate_qr_data_json_at(
    qr_data_string: &str,
    now_unix_ms: i64,
) -> QrCodeDataValidationResult {
    validate_qr_data_json_at_us(qr_data_string, now_unix_ms.saturating_mul(1000))
}

/// نفس التحقق بـ«الآن» مُمرَّرة بالميكروثانية — مقابل آلية
/// `ScopedTimeClockOverrides` في اختبارات الأصل، لا تغيير في منطق
/// التحقق أو ترتيب فحوصه.
pub(crate) fn validate_qr_data_json_at_us(
    qr_data_string: &str,
    now_unix_us: i64,
) -> QrCodeDataValidationResult {
    use QrCodeDataValidationResult::*;

    let qr_code_data = match QrCodeData::from_json(qr_data_string) {
        Some(data) => data,
        None => {
            // ليس JSON صالحًا: ربما كود QR قديم v1 (seed hex خام).
            if is_valid_seed_hex(qr_data_string) {
                if now_unix_us < qr_v1_sunset_day_unix_ms().saturating_mul(1000) {
                    return Valid;
                }
                return VersionDeprecated;
            }
            return NotWellFormed;
        }
    };

    if qr_code_data.sync_code_hex.is_empty() {
        return NotWellFormed;
    }

    if qr_code_data.version < CURRENT_QR_CODE_DATA_VERSION {
        return VersionDeprecated;
    } else if qr_code_data.version > CURRENT_QR_CODE_DATA_VERSION {
        return VersionNotRecognized;
    }

    if !is_valid_seed_hex(&qr_code_data.sync_code_hex) {
        return NotWellFormed;
    }

    if now_unix_us as i128 > qr_code_data.not_after_unix_ms as i128 * 1000 {
        return Expired;
    }

    // i128 حتى لا يفيض الطرح عند قيم not_after قصوى؛ الأصل يقارن
    // TimeDelta ولا يفيض عمليًا في نطاق base::Time.
    if qr_code_data.not_after_unix_ms as i128 * 1000 - now_unix_us as i128
        > INTERVAL_FOR_VALID_FOR_TOO_LONG_MS as i128 * 1000
    {
        return ValidForTooLong;
    }

    Valid
}

/// مقابل `QrCodeDataValidator::IsValidSeedHex` بالمكافئة الموثقة في
/// رأس الملف: قصّ " \n\t" فقط (لا `\r`، كما في الأصل حرفيًا)، ثم
/// 64 حرف hex بالضبط (= 32 بايت). صفر تخصيص؛ الأصل يخصّص نصًا
/// مقصوصًا ومتجه بايتات وعبارة BIP39 كاملة عند كل فحص.
fn is_valid_seed_hex(seed_hex: &str) -> bool {
    let trimmed = seed_hex.trim_matches(|c| matches!(c, ' ' | '\n' | '\t'));
    trimmed.len() == SEED_BYTES_COUNT * 2 && trimmed.bytes().all(|b| b.is_ascii_hexdigit())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::qr_code_data::QrCodeData;
    use QrCodeDataValidationResult::*;

    // ثوابت اختبار الأصل حرفيًا.
    const SEED_HEX: &str = "AABBCCFC6C2AC10EA018E7DA5AEC4D34707F3022CDBC3B209D1EE233498AC06B";
    const NOT_AFTER: i64 = 1_637_080_050; // ثوانٍ منذ epoch

    fn json_with(version: &str, sync_code_hex: &str, not_after: &str) -> String {
        format!(
            "{{\"version\":\"{version}\",\"sync_code_hex\":\"{sync_code_hex}\",\"not_after\":\"{not_after}\"}}"
        )
    }

    // يعكس TEST(QrCodeDataValidator, ValidData): كود مولّد الآن صالح.
    #[test]
    fn valid_data() {
        let qr_data = QrCodeData::create_with_actual_date(SEED_HEX);
        assert_eq!(validate_qr_data_json(&qr_data.to_json()), Valid);
    }

    // يعكس TEST(QrCodeDataValidator, QRv1SunsetDay): اليوم غير صفري
    // وهو 2022-01-01 00:00:00.000 UTC (1640995200 ثانية).
    #[test]
    fn qr_v1_sunset_day() {
        assert_ne!(qr_v1_sunset_day_unix_ms(), 0);
        assert_eq!(qr_v1_sunset_day_unix_ms(), 1_640_995_200_000);
        assert_eq!(
            QrCodeData::to_epoch_seconds(qr_v1_sunset_day_unix_ms()),
            1_640_995_200
        );
    }

    // يعكس VersionDeprecatedBeforeSunset: seed خام قبل الغروب بيوم صالح.
    #[test]
    fn version_deprecated_before_sunset() {
        let now = qr_v1_sunset_day_unix_ms() - 24 * 60 * 60_000;
        assert_eq!(validate_qr_data_json_at(SEED_HEX, now), Valid);
    }

    // يعكس VersionDeprecatedAfterSunset: seed خام بعد الغروب بيوم مهجور.
    #[test]
    fn version_deprecated_after_sunset() {
        let now = qr_v1_sunset_day_unix_ms() + 24 * 60 * 60_000;
        assert_eq!(validate_qr_data_json_at(SEED_HEX, now), VersionDeprecated);
    }

    // يعكس TEST(QrCodeDataValidator, NotWellFormed) بحالاته الثماني،
    // عند «الآن» = NOT_AFTER - 10 دقائق كما في الأصل.
    #[test]
    fn not_well_formed() {
        let not_after_ms = QrCodeData::from_epoch_seconds(NOT_AFTER);
        // تأكيدا الأصل: NOT_AFTER في 2021 وقبل يوم غروب v1.
        const { assert!(NOT_AFTER >= 1_609_459_200) }; // 2021-01-01 UTC
        assert!(not_after_ms < qr_v1_sunset_day_unix_ms());
        let now = not_after_ms - 10 * 60_000;
        let not_after_str = NOT_AFTER.to_string();

        // إصدار أصغر من الحالي
        assert_eq!(
            validate_qr_data_json_at(&json_with("1", SEED_HEX, &not_after_str), now),
            VersionDeprecated
        );
        // إصدار أحدث من الحالي
        assert_eq!(
            validate_qr_data_json_at(&json_with("3", SEED_HEX, &not_after_str), now),
            VersionNotRecognized
        );
        // sync_code_hex أقصر من اللازم (SEED_HEX_TOO_SHORT في الأصل:
        // 60 حرف hex بدل 64)
        let too_short = "AABBCCFC6C2AC10EA018E7DA5AEC4D34707F3022CDBC3B209D1EE233498A";
        assert_eq!(
            validate_qr_data_json_at(&json_with("2", too_short, &not_after_str), now),
            NotWellFormed
        );
        // أطول ببايت
        let too_long = format!("{SEED_HEX}AB");
        assert_eq!(
            validate_qr_data_json_at(&json_with("2", &too_long, &not_after_str), now),
            NotWellFormed
        );
        // حرف غير hex في النهاية
        let wrong = format!("{SEED_HEX}Z");
        assert_eq!(
            validate_qr_data_json_at(&json_with("2", &wrong, &not_after_str), now),
            NotWellFormed
        );
        // غياب sync_code_hex
        assert_eq!(
            validate_qr_data_json_at(
                &format!("{{\"version\":\"2\",\"not_after\":\"{not_after_str}\" }}"),
                now
            ),
            NotWellFormed
        );
        // غياب version
        assert_eq!(
            validate_qr_data_json_at(
                &format!("{{\"sync_code_hex\":\"{SEED_HEX}\",\"not_after\":\"{not_after_str}\"}}"),
                now
            ),
            NotWellFormed
        );
        // غياب not_after
        assert_eq!(
            validate_qr_data_json_at(
                &format!("{{\"version\":\"2\",\"sync_code_hex\":\"{SEED_HEX}\"}}"),
                now
            ),
            NotWellFormed
        );
    }

    // يعكس TEST(QrCodeDataValidator, Expired).
    #[test]
    fn expired() {
        let now = QrCodeData::from_epoch_seconds(NOT_AFTER) + 10 * 60_000;
        assert_eq!(
            validate_qr_data_json_at(&json_with("2", SEED_HEX, &NOT_AFTER.to_string()), now),
            Expired
        );
    }

    // يعكس TEST(QrCodeDataValidator, ValidForTooLong).
    #[test]
    fn valid_for_too_long() {
        let now = QrCodeData::from_epoch_seconds(NOT_AFTER) - 61 * 60_000;
        assert_eq!(
            validate_qr_data_json_at(&json_with("2", SEED_HEX, &NOT_AFTER.to_string()), now),
            ValidForTooLong
        );
    }

    // حالات حدية إضافية على حدود الأصل الدقيقة (لا اختبارات أصلية لها):
    // المقارنات الصارمة > و< كما هي، لا >=.
    #[test]
    fn boundaries_match_original_comparisons() {
        let not_after_ms = QrCodeData::from_epoch_seconds(NOT_AFTER);
        let json = json_with("2", SEED_HEX, &NOT_AFTER.to_string());
        // now == not_after: ليس منتهيًا (الأصل: now > not_after)
        assert_eq!(validate_qr_data_json_at(&json, not_after_ms), Valid);
        // بعده بمللي ثانية: منتهٍ
        assert_eq!(validate_qr_data_json_at(&json, not_after_ms + 1), Expired);
        // الصلاحية 60 دقيقة بالضبط: ليست طويلة أكثر من اللازم
        assert_eq!(
            validate_qr_data_json_at(&json, not_after_ms - 60 * 60_000),
            Valid
        );
        // 60 دقيقة + مللي ثانية: طويلة أكثر من اللازم
        assert_eq!(
            validate_qr_data_json_at(&json, not_after_ms - 60 * 60_000 - 1),
            ValidForTooLong
        );
        // seed خام عند لحظة الغروب بالضبط: مهجور (الأصل: now < sunset)
        assert_eq!(
            validate_qr_data_json_at(SEED_HEX, qr_v1_sunset_day_unix_ms()),
            VersionDeprecated
        );
        assert_eq!(
            validate_qr_data_json_at(SEED_HEX, qr_v1_sunset_day_unix_ms() - 1),
            Valid
        );
    }

    #[test]
    fn seed_hex_rules_match_original() {
        let now = QrCodeData::from_epoch_seconds(NOT_AFTER);
        // hex صغير الحروف صالح، وأي 32 بايت صالحة (المكافئة الموثقة)
        let lower = SEED_HEX.to_lowercase();
        assert_eq!(
            validate_qr_data_json_at(&json_with("2", &lower, &NOT_AFTER.to_string()), now),
            Valid
        );
        let zeros = "00".repeat(32);
        assert_eq!(
            validate_qr_data_json_at(&json_with("2", &zeros, &NOT_AFTER.to_string()), now),
            Valid
        );
        // قصّ " \n\t" حول الـseed (تصل مهروبة داخل JSON فتُفك ثم تُقصّ)
        let padded_json = format!(
            "{{\"version\":\"2\",\"sync_code_hex\":\" \\n\\t{SEED_HEX}\\t\\n \",\"not_after\":\"{NOT_AFTER}\"}}"
        );
        assert_eq!(validate_qr_data_json_at(&padded_json, now), Valid);
        // \r ليس من حروف القصّ في الأصل، فيفسد الفحص
        let cr_json = format!(
            "{{\"version\":\"2\",\"sync_code_hex\":\"\\r{SEED_HEX}\",\"not_after\":\"{NOT_AFTER}\"}}"
        );
        assert_eq!(validate_qr_data_json_at(&cr_json, now), NotWellFormed);
        // sync_code_hex فارغ: فحص صريح قبل الإصدار والـseed
        assert_eq!(
            validate_qr_data_json_at(&json_with("2", "", &NOT_AFTER.to_string()), now),
            NotWellFormed
        );
        // ترتيب الفحوص: إصدار مهجور مع seed فاسد يرجع مهجورًا لا مشوّهًا،
        // وإصدار غير معروف كذلك، والفارغ يسبق الإصدار
        assert_eq!(
            validate_qr_data_json_at(&json_with("1", "zz", &NOT_AFTER.to_string()), now),
            VersionDeprecated
        );
        assert_eq!(
            validate_qr_data_json_at(&json_with("3", "zz", &NOT_AFTER.to_string()), now),
            VersionNotRecognized
        );
        assert_eq!(
            validate_qr_data_json_at(&json_with("1", "", &NOT_AFTER.to_string()), now),
            NotWellFormed
        );
        // مدخل فارغ/نص حر: ليس JSON ولا seed
        assert_eq!(validate_qr_data_json_at("", now), NotWellFormed);
        assert_eq!(validate_qr_data_json_at("hello world", now), NotWellFormed);
        // قيم الـenum الرقمية كما في الأصل
        assert_eq!(Valid as i32, 0);
        assert_eq!(NotWellFormed as i32, 1);
        assert_eq!(VersionNotRecognized as i32, 2);
        assert_eq!(VersionDeprecated as i32, 3);
        assert_eq!(Expired as i32, 4);
        assert_eq!(ValidForTooLong as i32, 5);
    }

    #[test]
    fn microsecond_boundaries_match_base_time_now() {
        // عيب-10: نصف مللي ثانية بعد الانتهاء = منتهٍ عند الأصل
        // (دقة ميكروثانية)، وكان اقتطاع «الآن» لمللي ثانية يجعله
        // صالحًا. وعند لحظة الانتهاء بالضبط ليس منتهيًا (مقارنة >).
        let not_after_ms = QrCodeData::from_epoch_seconds(NOT_AFTER);
        let json = json_with("2", SEED_HEX, &NOT_AFTER.to_string());
        assert_eq!(
            validate_qr_data_json_at_us(&json, not_after_ms * 1000),
            Valid
        );
        assert_eq!(
            validate_qr_data_json_at_us(&json, not_after_ms * 1000 + 500),
            Expired
        );
        // صلاحية 60 دقيقة + نصف مللي ثانية = طويلة أكثر من اللازم.
        assert_eq!(
            validate_qr_data_json_at_us(
                &json,
                not_after_ms * 1000 - INTERVAL_FOR_VALID_FOR_TOO_LONG_MS * 1000 - 500
            ),
            ValidForTooLong
        );
        assert_eq!(PASSPHRASE_WORDS_COUNT, 24);
    }
}
