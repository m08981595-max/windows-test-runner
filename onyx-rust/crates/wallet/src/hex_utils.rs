// Copyright (c) 2021 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! أدوات hex لمحفظة Brave — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفات:
//! - `components/brave_wallet/common/hex_utils.h`
//! - `components/brave_wallet/common/hex_utils.cc`
//! - اختباراتها: `components/brave_wallet/common/hex_utils_unittest.cc`
//! - نوعا المدخل فقط من
//!   `components/brave_wallet/common/brave_wallet_types.h`
//!   (`uint256_t`/`int256_t` وثابتا الحدين)، في
//!   [`crate::brave_wallet_types`].
//!
//! ترتيب الدوال والفروع والقيم كما في `hex_utils.cc` تمامًا
//! (SPEC-AR.md بند 15)، بما فيها الحالات الحدّية: `0x` وحدها
//! صالحة وقيمتها صفر/فارغة، الفراغ في [`to_hex`] يخرج
//! `0x0` لا `0x`، الحشو حتى 64 خانة وما بلغها يمر كما هو،
//! ومسح مخرج [`concat_hex_strings_many`] عند فشل عنصر لاحق
//! مقابل ترك المخرج كما هو في بقية الدوال.
//!
//! ## عيوب مطابقة صريحة (لا تُخفى، بند 15)
//! - مساعدات طبقة Chromium (`base::HexEncodeLower` و
//!   `base::IsHexDigit` و`base::HexStringToBytes` و
//!   `base::HexStringToSpan` و`base::internal::HexStringToIntImpl`
//!   و`base::RemovePrefix`) ليست في لقطة brave-core، فأُعيد
//!   تنفيذ معناها هنا من عقدها الظاهر في استعمال الأصل
//!   واختباراته فقط. ما لا يغطيه الاختبار الأصلي غير مُتحقق
//!   منه حرفيًا، وأهمه: (أ) أصفار بادئة بأكثر من 64 خانة في
//!   [`hex_value_to_uint256`] — هنا تُقبل ما دامت القيمة لا
//!   تفيض، والأصل مختبر حتى 25 خانة محشوة فقط؛ (ب) هل تكتب
//!   دوال الأصل جزئيًا في المخرج عند الفشل داخل
//!   `HexStringToIntImpl`/`HexStringToSpan` — هنا لا يُكتب
//!   في [`hex_value_to_uint256_into`] عند الفشل، وفي
//!   [`prefixed_hex_string_to_fixed`] تُكتب كل بايت بعد
//!   التحقق من خانتيها فيبقى ما قبل الخانة الفاسدة مكتوبًا،
//!   وكتابة البايت الأولى في مسار الخانات الفردية قبل فحص
//!   بقية الطول حرفية من `hex_utils.cc` نفسه.
//! - مدخلات الأصل `std::string_view` بايتات خام، وهي هنا
//!   `&[u8]` بنفس المجال (إصلاح مراجعة مستقلة: النسخة الأولى
//!   استعملت `&str` فضيّقت المجال إلى UTF-8 صالح؛ البايتات
//!   غير الصالحة تُرفض هنا كخانات غير hex كما في الأصل).
//! - فروع المؤشر الفارغ (`if (!out)`) و`CHECK(bytes)` في
//!   الأصل لا مقابل لها: مراجع Rust لا تكون فارغة، فالفرع
//!   مستحيل بالبناء لا محذوف صمتًا.
//! - إعلانان ميتان في `hex_utils.h` بلا تعريف ولا استعمال في
//!   شجرة `brave_wallet` كلها (بحث كامل): `internal::
//!   WritePrefixedHexStringToFixed` ونسخة
//!   `std::string PadHexEncodedParameter(std::string_view)`؛
//!   لا مقابل لهما هنا لأنه لا سلوك لهما في الأصل أصلًا.
//! - تعليق الهيدر عن [`concat_hex_strings`] يقول إن `0x` مع
//!   `0x` تصنع `0x00`، لكن التنفيذ والاختبار الأصلي يقولان
//!   `0x`؛ تُرجم التنفيذ والاختبار لا التعليق. وتعليق
//!   `HexValueToInt256` يصف `~val + 1` لكن الكود
//!   `static_cast` إعادة تفسير بتات؛ تُرجم الكود.
//! - الهيدر الأصلي يضمّن نفسه (`#include ".../hex_utils.h"`)
//!   بلا أثر بفضل حارس التضمين؛ لا مقابل له في Rust.
//!
//! ## قرارات الأداء
//! - صفر تبعيات خارجية، وصفر تخصيص في الفحص والتحويل إلى
//!   بايتات ثابتة و256 بت؛ التخصيص فقط حيث النتيجة نفسها
//!   سلسلة/متجه كما في الأصل، وبسعة محجوزة مرة واحدة.
//! - الأصل ينسخ السلسلة ويسبقها بصفر عند الخانات الفردية
//!   في `PrefixedHexStringToBytes`؛ هنا تُقرأ الخانة الأولى
//!   وحدها بلا نسخ، والنتيجة نفسها.

use crate::brave_wallet_types::{Int256, Uint256};

/// مقابل `NibbleToChar` في النطاق المجهول بـ`hex_utils.cc`،
/// بفرعها نفسه (المدخل خانة واحدة 0..=15 من المستدعين).
const fn nibble_to_char(val: u8) -> u8 {
    if val < 0xa {
        b'0' + val
    } else {
        b'a' + val - 0xa
    }
}

/// معنى `base::IsHexDigit` الظاهر من استعمال الأصل واختباره
/// (طبقة Chromium ليست في اللقطة؛ انظر عيوب المطابقة).
const fn is_hex_digit(c: u8) -> bool {
    c.is_ascii_hexdigit()
}

/// قيمة خانة hex؛ لا تُستدعى إلا بعد [`is_hex_digit`].
const fn hex_digit_value(c: u8) -> u8 {
    match c {
        b'0'..=b'9' => c - b'0',
        b'a'..=b'f' => c - b'a' + 10,
        _ => c - b'A' + 10,
    }
}

/// معنى `base::HexEncodeLower` الظاهر من استعمال الأصل
/// واختباره: خانتان صغيرتان لكل بايت، بلا بادئة.
fn hex_encode_lower(data: &[u8], out: &mut String) {
    for &byte in data {
        out.push(nibble_to_char(byte >> 4) as char);
        out.push(nibble_to_char(byte & 0xf) as char);
    }
}

/// مقابل `ToHex(std::string_view)`؛ تعليق الهيدر: مكافئة
/// `web3.utils.toHex(string)`. الفراغ يخرج `0x0` كما في
/// الأصل.
pub fn to_hex(data: &[u8]) -> String {
    to_hex_bytes(data)
}

/// مقابل `ToHex(base::span<const uint8_t>)`. الفراغ يخرج
/// `0x0` كما في الأصل.
pub fn to_hex_bytes(data: &[u8]) -> String {
    if data.is_empty() {
        return "0x0".to_string();
    }
    let mut result = String::with_capacity(2 + data.len() * 2);
    result.push_str("0x");
    hex_encode_lower(data, &mut result);
    result
}

/// مقابل `IsValidHexString`: البادئة `0x` الصغيرة حرفيًا
/// وكل ما بعدها خانات hex؛ `0x` وحدها صالحة كما في الأصل.
pub fn is_valid_hex_string(hex_input: &[u8]) -> bool {
    if hex_input.len() < 2 {
        return false;
    }
    if !hex_input.starts_with(b"0x") {
        return false;
    }
    for &c in &hex_input[2..] {
        if !is_hex_digit(c) {
            return false;
        }
    }
    true
}

/// مقابل `PadHexEncodedParameter(std::string_view, std::string*)`:
/// حشو بأصفار يسارًا حتى 64 خانة (32 بايت)؛ ما بلغ طوله
/// 66 حرفًا أو أكثر يمر كما هو. عند الفشل يبقى `out` كما
/// كان، كما في الأصل.
pub fn pad_hex_encoded_parameter(hex_input: &[u8], out: &mut String) -> bool {
    if !is_valid_hex_string(hex_input) {
        return false;
    }
    if hex_input.len() >= 64 + 2 {
        out.clear();
        // المدخل متحقق منه hex ببادئة 0x، فكل بايتاته ASCII.
        out.extend(hex_input.iter().map(|&b| b as char));
        return true;
    }
    let hex_substr = &hex_input[2..];
    let padding_len = 64 - hex_substr.len();
    out.clear();
    out.reserve(2 + 64);
    out.push_str("0x");
    for _ in 0..padding_len {
        out.push('0');
    }
    out.extend(hex_substr.iter().map(|&b| b as char));
    true
}

/// مقابل `ConcatHexStrings(std::string_view, std::string_view,
/// std::string*)`: مدخلان ببادئة `0x` يخرجان ببادئة واحدة
/// (`0x1` و`0x2` تصنعان `0x12`)، بلا معالجة خاصة للفراغ
/// (`0x` مع `0x` تصنع `0x` كما في تنفيذ الأصل واختباره).
/// عند الفشل يبقى `out` كما كان، كما في الأصل.
pub fn concat_hex_strings(hex_input1: &[u8], hex_input2: &[u8], out: &mut String) -> bool {
    if !is_valid_hex_string(hex_input1) || !is_valid_hex_string(hex_input2) {
        return false;
    }
    out.clear();
    out.reserve(hex_input1.len() + hex_input2.len() - 2);
    // المدخلان متحقق منهما hex ببادئة 0x، فبايتاتهما ASCII.
    out.extend(hex_input1.iter().map(|&b| b as char));
    out.extend(hex_input2[2..].iter().map(|&b| b as char));
    true
}

/// مقابل `ConcatHexStrings(const std::vector<std::string>&,
/// std::string*)`: فارغة أو أولها فاسد يفشل و`out` كما كان؛
/// فاسد لاحق يمسح `out` ويفشل، بترتيب كتابة الأصل نفسه.
pub fn concat_hex_strings_many(hex_inputs: &[&[u8]], out: &mut String) -> bool {
    if hex_inputs.is_empty() {
        return false;
    }
    if !is_valid_hex_string(hex_inputs[0]) {
        return false;
    }
    out.clear();
    out.extend(hex_inputs[0].iter().map(|&b| b as char));
    for hex_input in &hex_inputs[1..] {
        if !is_valid_hex_string(hex_input) {
            out.clear();
            return false;
        }
        out.extend(hex_input[2..].iter().map(|&b| b as char));
    }
    true
}

/// مقابل `HexValueToUint256(std::string_view, uint256_t*)`:
/// `0x` وحدها صفر ناجح؛ قيمة تفيض عن 256 بت تفشل. عند
/// الفشل يبقى `out` كما كان (انظر عيوب المطابقة عن كتابة
/// `HexStringToIntImpl` الجزئية غير الموجودة في اللقطة).
pub fn hex_value_to_uint256_into(hex_input: &[u8], out: &mut Uint256) -> bool {
    if !is_valid_hex_string(hex_input) {
        return false;
    }
    let hex_input = &hex_input[2..];
    if hex_input.is_empty() {
        *out = Uint256::ZERO;
        return true;
    }
    // تجميع خانة خانة مع كشف الفيض قبل الإزاحة: أي خانة
    // عليا غير صفرية تعني أن الإزاحة تخرج عن 256 بت.
    let mut bytes = [0u8; 32];
    for &c in hex_input {
        if bytes[0] >> 4 != 0 {
            return false;
        }
        let mut carry = hex_digit_value(c);
        for byte in bytes.iter_mut().rev() {
            let next_carry = *byte >> 4;
            *byte = (*byte << 4) | carry;
            carry = next_carry;
        }
    }
    *out = Uint256::from_be_bytes(bytes);
    true
}

/// مقابل `HexValueToUint256(std::string_view)` الاختيارية.
pub fn hex_value_to_uint256(hex_input: &[u8]) -> Option<Uint256> {
    let mut result = Uint256::ZERO;
    if !hex_value_to_uint256_into(hex_input, &mut result) {
        return None;
    }
    Some(result)
}

/// مقابل `HexValueToInt256(std::string_view, int256_t*)`:
/// إعادة تفسير بتات القيمة غير الموقعة نفسها
/// (`static_cast<int256_t>` في الأصل)، فـ`0xFF...FF` هي
/// ‎-1 و`0x80...00` هي الحد الأدنى.
pub fn hex_value_to_int256_into(hex_input: &[u8], out: &mut Int256) -> bool {
    let mut val = Uint256::ZERO;
    if !hex_value_to_uint256_into(hex_input, &mut val) {
        return false;
    }
    *out = val.to_int256_bits();
    true
}

/// مقابل `HexValueToInt256(std::string_view)` الاختيارية.
pub fn hex_value_to_int256(hex_input: &[u8]) -> Option<Int256> {
    let mut result = Int256::ZERO;
    if !hex_value_to_int256_into(hex_input, &mut result) {
        return None;
    }
    Some(result)
}

/// مقابل `Uint256ValueToHex`: hex صغيرة تبدأ بأول خانة
/// معنوية؛ الصفر يخرج `0x0` حالة خاصة كما في الأصل،
/// وبنفس حساب البتات المعنوية (`256 - (clz / 4) * 4`).
pub fn uint256_value_to_hex(input: Uint256) -> String {
    if input.is_zero() {
        return "0x0".to_string();
    }
    let significant_bits_count = 256 - (input.leading_zeros() / 4) * 4;
    let bytes = input.to_be_bytes();
    let mut result = String::with_capacity(2 + (significant_bits_count / 4) as usize);
    result.push_str("0x");
    let mut i = 4;
    while i <= significant_bits_count {
        let shift = significant_bits_count - i;
        let nibble = (bytes[31 - (shift / 8) as usize] >> (shift % 8)) & 0xf;
        result.push(nibble_to_char(nibble) as char);
        i += 4;
    }
    result
}

/// مقابل `PrefixedHexStringToBytes(std::string_view,
/// std::vector<uint8_t>*)`: يمسح `bytes` أولًا دائمًا كما
/// في الأصل (حتى عند الفشل)، `0x` نجاح فارغ، والخانات
/// الفردية تُقرأ كأن صفرًا يسبقها (`0x1` بايت واحد قيمته
/// 1).
pub fn prefixed_hex_string_to_bytes_into(input: &[u8], bytes: &mut Vec<u8>) -> bool {
    bytes.clear();
    if !is_valid_hex_string(input) {
        return false;
    }
    if input.len() == 2 {
        return true;
    }
    let hex_substr = &input[2..];
    bytes.reserve(hex_substr.len().div_ceil(2));
    let digits = hex_substr;
    let mut index = 0;
    if digits.len() % 2 == 1 {
        bytes.push(hex_digit_value(digits[0]));
        index = 1;
    }
    while index < digits.len() {
        bytes.push((hex_digit_value(digits[index]) << 4) | hex_digit_value(digits[index + 1]));
        index += 2;
    }
    true
}

/// مقابل `PrefixedHexStringToBytes(std::string_view)`
/// الاختيارية.
pub fn prefixed_hex_string_to_bytes(input: &[u8]) -> Option<Vec<u8>> {
    let mut result = Vec::new();
    if !prefixed_hex_string_to_bytes_into(input, &mut result) {
        return None;
    }
    Some(result)
}

/// مقابل `PrefixedHexStringToFixed` (`[[nodiscard]]` في
/// الأصل): تحليل في مخزن ثابت الحجم يشترط بادئة `0x`
/// وتطابق الطول تمامًا؛ الخانات الفردية تُقرأ كأن صفرًا
/// يسبقها (`0x123` كـ`0x0123`). بترتيب فروع الأصل: مخزن
/// فارغ يفشل دائمًا، وفي مسار الفردية تُكتب البايت الأولى
/// قبل فحص بقية الطول.
#[must_use]
pub fn prefixed_hex_string_to_fixed(input: &[u8], out: &mut [u8]) -> bool {
    if out.is_empty() {
        return false;
    }
    let Some(mut input) = input.strip_prefix(b"0x".as_slice()) else {
        return false;
    };
    if input.is_empty() {
        return false;
    }
    let mut out = out;
    if input.len() % 2 == 1 {
        let (before, after) = out.split_at_mut(1);
        out = after;
        let first = input[0];
        if !is_hex_digit(first) {
            return false;
        }
        before[0] = hex_digit_value(first);
        input = &input[1..];
        if input.is_empty() {
            return out.is_empty();
        }
    }
    // معنى base::HexStringToSpan الظاهر من اختبار الأصل:
    // الطول ضعف المخزن تمامًا وكل الخانات hex.
    if input.len() != out.len() * 2 {
        return false;
    }
    let digits = input;
    for (index, byte) in out.iter_mut().enumerate() {
        let (high, low) = (digits[index * 2], digits[index * 2 + 1]);
        if !is_hex_digit(high) || !is_hex_digit(low) {
            return false;
        }
        *byte = (hex_digit_value(high) << 4) | hex_digit_value(low);
    }
    true
}

/// إضافة ONYX (SPEC بند 22: نكمل من عندنا فوق النواة
/// المنسوخة) — ليست ترجمة من brave-core ولا تُقدَّم كذلك.
/// صيغة خزنة shell (`ONYX-VAULT-1`) ومفاتيحها hex بلا بادئة
/// `0x`، بينما [`to_hex`] حرفية الأصل تسبق `0x` والفراغ
/// عندها `0x0`، فليست بديلًا مباشرًا (دمجها كما هي يكسر
/// صيغة الملف وحساب عنوان EIP-55 الذي يجزّئ النص بلا
/// بادئة). هذه الدالة هي `base::HexEncodeLower` نفسها
/// مكشوفة: خانتان صغيرتان لكل بايت، والفراغ سلسلة فارغة.
/// دلالتها مطابقة `shell::vault::to_hex` الحالية حرفيًا،
/// ليتسنى حذف المكرر من shell عند الربط (خارج نطاق
/// MERGE3) بلا تغيير أي بايت مكتوب على القرص.
pub fn to_hex_unprefixed(data: &[u8]) -> String {
    let mut result = String::with_capacity(data.len() * 2);
    hex_encode_lower(data, &mut result);
    result
}

/// إضافة ONYX (بند 22) كأختها أعلاه — ليست ترجمة.
/// مقابل قراءة shell الحالية (`vault::from_hex`): قصّ
/// المسافات الطرفية، بادئة `0x` اختيارية، وعدد خانات
/// زوجي إلزامي، وأي خانة غير hex رفض كامل `None`.
/// الفرق الوحيد المقصود: العمل على البايتات لا على
/// شرائح `&str`، فالمدخل غير ASCII (مفتاح ملصوق مثلًا)
/// يُرفض بـ`None` بدل أن ينهار بفهرسة حدود UTF-8
/// (REV4-01: نص واحد ملصوق كان يقتل العملية بـ
/// panic=abort). لاحظ اختلافها عن
/// [`prefixed_hex_string_to_bytes`] الحرفية: تلك تشترط
/// `0x` وتقبل الخانات الفردية، وهذه تقبل غياب البادئة
/// وترفض الفردية — صيغتا ملف/واجهة مختلفتان لا تُخلطان.
pub fn from_hex_unprefixed_or_prefixed(input: &str) -> Option<Vec<u8>> {
    let trimmed = input.trim();
    let digits = trimmed.strip_prefix("0x").unwrap_or(trimmed).as_bytes();
    if !digits.len().is_multiple_of(2) {
        return None;
    }
    let mut bytes = Vec::with_capacity(digits.len() / 2);
    for pair in digits.as_chunks::<2>().0 {
        let (high, low) = (pair[0], pair[1]);
        if !is_hex_digit(high) || !is_hex_digit(low) {
            return None;
        }
        bytes.push((hex_digit_value(high) << 4) | hex_digit_value(low));
    }
    Some(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::brave_wallet_types::{K_MAX_256_BIT_INT, K_MIN_256_BIT_INT};

    // الاختبارات التالية تعكس حالات hex_utils_unittest.cc
    // كما هي، بنفس المدخلات والتوقعات وترتيبها، ما لم يُذكر
    // أنها فروع من hex_utils.cc لا يغطيها الاختبار الأصلي.

    #[test]
    fn to_hex_mirrors_unittest() {
        let str = b"hello world";
        assert_eq!(to_hex(b""), "0x0");
        assert_eq!(to_hex(str), "0x68656c6c6f20776f726c64");
        assert_eq!(to_hex_bytes(str), "0x68656c6c6f20776f726c64");
        assert_eq!(to_hex_bytes(&[]), "0x0");
        let bytes = str.to_vec();
        assert_eq!(to_hex_bytes(&bytes), "0x68656c6c6f20776f726c64");
    }

    #[test]
    fn hex_encode_lower_mirrors_unittest() {
        // في الأصل هذا اختبار base::HexEncodeLower نفسها.
        let mut out = String::new();
        hex_encode_lower(b"hello world", &mut out);
        assert_eq!(out, "68656c6c6f20776f726c64");
    }

    #[test]
    fn is_valid_hex_string_mirrors_unittest() {
        assert!(is_valid_hex_string(b"0x"));
        assert!(is_valid_hex_string(b"0x0"));
        assert!(is_valid_hex_string(
            b"0x4e02f254184E904300e0775E4b8eeCB14a1b29f0"
        ));
        assert!(!is_valid_hex_string(b"0xZ"));
        assert!(!is_valid_hex_string(b"123"));
        assert!(!is_valid_hex_string(b"0"));
        assert!(!is_valid_hex_string(b""));
        assert!(!is_valid_hex_string(b"0xBraVe"));
        assert!(!is_valid_hex_string(b"0x12$$"));
    }

    #[test]
    fn pad_hex_encoded_parameter_mirrors_unittest() {
        let mut out = String::new();
        assert!(pad_hex_encoded_parameter(
            b"0x4e02f254184E904300e0775E4b8eeCB14a1b29f0",
            &mut out
        ));
        assert_eq!(
            out,
            "0x0000000000000000000000004e02f254184E904300e0775E4b8eeCB14a1b29f0"
        );
        // Corner case: 62
        assert!(pad_hex_encoded_parameter(
            b"0x11111111112222222222333333333344444444445555555555666666666600",
            &mut out
        ));
        assert_eq!(
            out,
            "0x0011111111112222222222333333333344444444445555555555666666666600"
        );
        assert!(pad_hex_encoded_parameter(b"0x0", &mut out));
        assert_eq!(
            out,
            "0x0000000000000000000000000000000000000000000000000000000000000000"
        );
        assert!(pad_hex_encoded_parameter(b"0x", &mut out));
        assert_eq!(
            out,
            "0x0000000000000000000000000000000000000000000000000000000000000000"
        );
        assert!(!pad_hex_encoded_parameter(b"0", &mut out));
        assert!(!pad_hex_encoded_parameter(b"", &mut out));
    }

    #[test]
    fn concat_hex_strings_mirrors_unittest() {
        let mut out = String::new();
        assert!(concat_hex_strings(
            b"0x70a08231",
            b"0x0000000000000000000000004e02f254184E904300e0775E4b8eeCB14a1b29f0",
            &mut out
        ));
        assert_eq!(
            out,
            "0x70a082310000000000000000000000004e02f254184E904300e0775E4b8eeCB14a1b29f0"
        );
        assert!(concat_hex_strings(b"0x0", b"0x0", &mut out));
        assert_eq!(out, "0x00");
        assert!(concat_hex_strings(b"0x00", b"0x00", &mut out));
        assert_eq!(out, "0x0000");
        assert!(concat_hex_strings(b"0x", b"0x", &mut out));
        assert_eq!(out, "0x");
        assert!(concat_hex_strings(b"0x0", b"0x", &mut out));
        assert_eq!(out, "0x0");
        assert!(concat_hex_strings(b"0x", b"0x0", &mut out));
        assert_eq!(out, "0x0");
        assert!(!concat_hex_strings(b"0x0", b"0", &mut out));
    }

    #[test]
    fn hex_value_to_uint256_mirrors_unittest() {
        let mut out = Uint256::ZERO;
        assert!(hex_value_to_uint256_into(b"0x", &mut out));
        assert_eq!(out, Uint256::from_u64(0));
        assert!(hex_value_to_uint256_into(b"0x0", &mut out));
        assert_eq!(out, Uint256::from_u64(0));
        assert!(hex_value_to_uint256_into(b"0x1", &mut out));
        assert_eq!(out, Uint256::from_u64(1));
        assert!(hex_value_to_uint256_into(b"0x1234", &mut out));
        assert_eq!(out, Uint256::from_u64(4660));
        assert!(hex_value_to_uint256_into(b"0xB", &mut out));
        assert_eq!(out, Uint256::from_u64(11));

        let expected_val = Uint256::MAX;
        assert!(hex_value_to_uint256_into(
            b"0xFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFF",
            &mut out
        ));
        assert_eq!(out, expected_val);
        assert_eq!(
            Some(expected_val),
            hex_value_to_uint256(
                b"0xFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFF"
            )
        );

        assert!(!hex_value_to_uint256_into(
            b"0x10000000000000000000000000000000000000000000000000000000000000000",
            &mut out
        ));
        assert_eq!(
            None,
            hex_value_to_uint256(
                b"0x10000000000000000000000000000000000000000000000000000000000000000"
            )
        );
        assert!(!hex_value_to_uint256_into(
            b"0x1FFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFF",
            &mut out
        ));
        assert_eq!(
            None,
            hex_value_to_uint256(
                b"0x1FFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFF"
            )
        );

        assert!(hex_value_to_uint256_into(
            b"0x00000000000000000000000F0",
            &mut out
        ));
        assert_eq!(out, Uint256::from_u64(240));
        assert_eq!(
            hex_value_to_uint256(b"0x00000000000000000000000F0"),
            Some(out)
        );
    }

    #[test]
    fn hex_value_to_int256_mirrors_unittest() {
        let mut out = Int256::ZERO;
        assert!(hex_value_to_int256_into(b"0x", &mut out));
        assert_eq!(out, Int256::from_i64(0));
        assert_eq!(hex_value_to_int256(b"0x"), Some(Int256::from_i64(0)));

        assert!(hex_value_to_int256_into(b"0x0", &mut out));
        assert_eq!(out, Int256::from_i64(0));
        assert_eq!(hex_value_to_int256(b"0x0"), Some(Int256::from_i64(0)));

        assert!(hex_value_to_int256_into(b"0x1", &mut out));
        assert_eq!(out, Int256::from_i64(1));
        assert_eq!(hex_value_to_int256(b"0x1"), Some(Int256::from_i64(1)));

        assert!(hex_value_to_int256_into(b"0x1234", &mut out));
        assert_eq!(out, Int256::from_i64(4660));
        assert_eq!(hex_value_to_int256(b"0x1234"), Some(Int256::from_i64(4660)));

        assert!(hex_value_to_int256_into(b"0xB", &mut out));
        assert_eq!(out, Int256::from_i64(11));
        assert_eq!(hex_value_to_int256(b"0xB"), Some(Int256::from_i64(11)));

        let mut expected_val = K_MAX_256_BIT_INT;
        assert!(hex_value_to_int256_into(
            b"0x7FFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFF",
            &mut out
        ));
        assert_eq!(out, expected_val);
        assert_eq!(
            hex_value_to_int256(
                b"0x7FFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFF"
            ),
            Some(expected_val)
        );

        expected_val = K_MIN_256_BIT_INT;
        assert!(hex_value_to_int256_into(
            b"0x8000000000000000000000000000000000000000000000000000000000000000",
            &mut out
        ));
        assert_eq!(out, expected_val);
        assert_eq!(
            hex_value_to_int256(
                b"0x8000000000000000000000000000000000000000000000000000000000000000"
            ),
            Some(expected_val)
        );

        expected_val = Int256::from_i64(-1);
        assert!(hex_value_to_int256_into(
            b"0xFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFF",
            &mut out
        ));
        assert_eq!(out, expected_val);
        assert_eq!(
            hex_value_to_int256(
                b"0xFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFF"
            ),
            Some(expected_val)
        );

        assert!(!hex_value_to_int256_into(
            b"0x10000000000000000000000000000000000000000000000000000000000000000",
            &mut out
        ));
        assert_eq!(
            None,
            hex_value_to_int256(
                b"0x10000000000000000000000000000000000000000000000000000000000000000"
            )
        );
        assert!(!hex_value_to_int256_into(
            b"0x1FFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFF",
            &mut out
        ));
        assert_eq!(
            None,
            hex_value_to_int256(
                b"0x1FFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFF"
            )
        );

        assert!(hex_value_to_int256_into(
            b"0x00000000000000000000000F0",
            &mut out
        ));
        assert_eq!(out, Int256::from_i64(240));
        assert_eq!(
            hex_value_to_int256(b"0x00000000000000000000000F0"),
            Some(Int256::from_i64(240))
        );
    }

    #[test]
    fn uint256_value_to_hex_mirrors_unittest() {
        assert_eq!(uint256_value_to_hex(Uint256::from_u64(0)), "0x0");
        assert_eq!(uint256_value_to_hex(Uint256::from_u64(1)), "0x1");
        assert_eq!(uint256_value_to_hex(Uint256::from_u64(15)), "0xf");
        assert_eq!(uint256_value_to_hex(Uint256::from_u64(4660)), "0x1234");
        assert_eq!(uint256_value_to_hex(Uint256::from_u64(11)), "0xb");
        // "10240000000000000000000000" في الأصل: 102400000000000 * 100000000000
        let input_val = Uint256::from_u128(102_400_000_000_000u128 * 100_000_000_000u128);
        assert_eq!(uint256_value_to_hex(input_val), "0x878678326eac900000000");
        assert_eq!(
            uint256_value_to_hex(Uint256::from_u64(3_735_928_559)),
            "0xdeadbeef"
        );
        // الحرفيات الكبيرة في الأصل __wb منقولة بايت بايت.
        assert_eq!(
            uint256_value_to_hex(Uint256::from_be_bytes([
                0x00, 0x00, 0xbe, 0xef, 0xca, 0xfe, 0xba, 0xbe, 0xde, 0xad, 0xf0, 0x0d, 0xab, 0xcd,
                0xef, 0x89, 0x12, 0x34, 0x56, 0x78, 0x98, 0x76, 0x54, 0x32, 0xf0, 0x0d, 0xca, 0xfe,
                0xd0, 0x0d, 0xfa, 0xba,
            ])),
            "0xbeefcafebabedeadf00dabcdef891234567898765432f00dcafed00dfaba"
        );
        assert_eq!(
            uint256_value_to_hex(Uint256::from_be_bytes([
                0x00, 0x01, 0xbe, 0xef, 0xca, 0xfe, 0xba, 0xbe, 0xde, 0xad, 0xf0, 0x0d, 0xab, 0xcd,
                0xef, 0x89, 0x12, 0x34, 0x56, 0x78, 0x98, 0x76, 0x54, 0x32, 0xf0, 0x0d, 0xca, 0xfe,
                0xd0, 0x0d, 0xfa, 0xba,
            ])),
            "0x1beefcafebabedeadf00dabcdef891234567898765432f00dcafed00dfaba"
        );
        assert_eq!(
            uint256_value_to_hex(Uint256::from_be_bytes([
                0x0f, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff,
                0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff,
                0xff, 0xff, 0xff, 0xff,
            ])),
            "0xfffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff"
        );
        assert_eq!(
            uint256_value_to_hex(Uint256::from_be_bytes([
                0xef, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff,
                0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff,
                0xff, 0xff, 0xff, 0xff,
            ])),
            "0xefffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff"
        );
        assert_eq!(
            uint256_value_to_hex(Uint256::MAX),
            "0xffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff"
        );
        assert_eq!(
            uint256_value_to_hex(Uint256::from_be_bytes([
                0xf0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
                0, 0, 0, 0, 0,
            ])),
            "0xf000000000000000000000000000000000000000000000000000000000000000"
        );
        assert_eq!(
            uint256_value_to_hex(Uint256::from_be_bytes([
                0x10, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
                0, 0, 0, 0, 0,
            ])),
            "0x1000000000000000000000000000000000000000000000000000000000000000"
        );
    }

    #[test]
    fn prefixed_hex_string_to_bytes_mirrors_unittest() {
        let mut bytes: Vec<u8> = Vec::new();
        assert!(prefixed_hex_string_to_bytes_into(b"0x", &mut bytes));
        assert_eq!(bytes, Vec::<u8>::new());
        assert!(prefixed_hex_string_to_bytes_into(b"0x0", &mut bytes));
        assert_eq!(bytes, vec![0]);
        assert!(prefixed_hex_string_to_bytes_into(b"0x00", &mut bytes));
        assert_eq!(bytes, vec![0]);
        assert!(prefixed_hex_string_to_bytes_into(b"0x1", &mut bytes));
        assert_eq!(bytes, vec![1]);
        assert!(prefixed_hex_string_to_bytes_into(b"0xdeadbeef", &mut bytes));
        assert_eq!(bytes, vec![222, 173, 190, 239]);
        assert!(!prefixed_hex_string_to_bytes_into(b"0x0g", &mut bytes));
        assert!(!prefixed_hex_string_to_bytes_into(b"hello", &mut bytes));
        assert!(!prefixed_hex_string_to_bytes_into(b"01", &mut bytes));
        assert!(!prefixed_hex_string_to_bytes_into(b"", &mut bytes));

        assert_eq!(prefixed_hex_string_to_bytes(b"0x"), Some(Vec::<u8>::new()));
        assert_eq!(prefixed_hex_string_to_bytes(b"0x0"), Some(vec![0]));
        assert_eq!(prefixed_hex_string_to_bytes(b"0x00"), Some(vec![0]));
        assert_eq!(prefixed_hex_string_to_bytes(b"0x1"), Some(vec![1]));
        assert_eq!(
            prefixed_hex_string_to_bytes(b"0xdeadbeef"),
            Some(vec![222, 173, 190, 239])
        );
        assert_eq!(prefixed_hex_string_to_bytes(b"0x0g"), None);
        assert_eq!(prefixed_hex_string_to_bytes(b"hello"), None);
        assert_eq!(prefixed_hex_string_to_bytes(b"01"), None);
        assert_eq!(prefixed_hex_string_to_bytes(b""), None);
    }

    #[test]
    fn prefixed_hex_string_to_fixed_mirrors_unittest() {
        let mut out0 = [0u8; 0];
        let mut out1 = [0u8; 1];
        let mut out2 = [0u8; 2];
        let mut out4 = [0u8; 4];
        let mut out8 = [0u8; 8];
        let mut out16 = [0u8; 16];
        let mut out32 = [0u8; 32];

        assert!(!prefixed_hex_string_to_fixed(b"", &mut out0));
        assert!(!prefixed_hex_string_to_fixed(b"0x", &mut out0));
        assert!(!prefixed_hex_string_to_fixed(b"0xy", &mut out0));
        assert!(!prefixed_hex_string_to_fixed(b"0xxy", &mut out0));
        assert!(!prefixed_hex_string_to_fixed(b"0x123", &mut out0));
        assert!(!prefixed_hex_string_to_fixed(b"0x1234", &mut out0));

        assert!(!prefixed_hex_string_to_fixed(b"0x", &mut out1));
        assert!(!prefixed_hex_string_to_fixed(b"", &mut out1));

        assert!(!prefixed_hex_string_to_fixed(b"0xy", &mut out1));
        assert!(!prefixed_hex_string_to_fixed(b"0xxy", &mut out1));

        assert!(!prefixed_hex_string_to_fixed(b"0", &mut out1));
        assert!(!prefixed_hex_string_to_fixed(b"00", &mut out1));
        assert!(!prefixed_hex_string_to_fixed(b"123", &mut out2));
        assert!(!prefixed_hex_string_to_fixed(b"0123", &mut out2));

        assert!(!prefixed_hex_string_to_fixed(b"0x11223", &mut out4));
        assert!(!prefixed_hex_string_to_fixed(b"0x112233", &mut out4));
        assert!(!prefixed_hex_string_to_fixed(b"0x112233445", &mut out4));
        assert!(!prefixed_hex_string_to_fixed(b"0x1122334455", &mut out4));
        assert!(!prefixed_hex_string_to_fixed(b"0x1", &mut out16));
        assert!(!prefixed_hex_string_to_fixed(b"0x11", &mut out16));

        assert!(prefixed_hex_string_to_fixed(b"0x0", &mut out1));
        assert_eq!(out1, [0x00]);
        assert!(prefixed_hex_string_to_fixed(b"0x01", &mut out1));
        assert_eq!(out1, [0x01]);
        assert!(prefixed_hex_string_to_fixed(b"0xf", &mut out1));
        assert_eq!(out1, [0x0f]);
        assert!(prefixed_hex_string_to_fixed(b"0x3", &mut out1));
        assert_eq!(out1, [0x03]);
        assert!(prefixed_hex_string_to_fixed(b"0x0123", &mut out2));
        assert_eq!(out2, [0x01, 0x23]);
        assert!(prefixed_hex_string_to_fixed(b"0x123", &mut out2));
        assert_eq!(out2, [0x01, 0x23]);
        assert!(prefixed_hex_string_to_fixed(b"0xdeadbeef", &mut out4));
        assert_eq!(out4, [0xde, 0xad, 0xbe, 0xef]);
        assert!(prefixed_hex_string_to_fixed(
            b"0x0123456789abcdef",
            &mut out8
        ));
        assert_eq!(out8, [0x01, 0x23, 0x45, 0x67, 0x89, 0xab, 0xcd, 0xef]);
        assert!(prefixed_hex_string_to_fixed(
            b"0xfedcba9876543210",
            &mut out8
        ));
        assert_eq!(out8, [0xfe, 0xdc, 0xba, 0x98, 0x76, 0x54, 0x32, 0x10]);

        let hash = b"0xba38d3e0e1033e97a3aa294e59741c9f4ab8786c8d55c493d0ebc58b885961b3";
        assert!(prefixed_hex_string_to_fixed(hash, &mut out32));
        // في الأصل المقارنة بـbase::HexEncode الكبيرة؛ هنا
        // البايتات نفسها منقولة من السلسلة.
        assert_eq!(
            out32,
            [
                0xba, 0x38, 0xd3, 0xe0, 0xe1, 0x03, 0x3e, 0x97, 0xa3, 0xaa, 0x29, 0x4e, 0x59, 0x74,
                0x1c, 0x9f, 0x4a, 0xb8, 0x78, 0x6c, 0x8d, 0x55, 0xc4, 0x93, 0xd0, 0xeb, 0xc5, 0x8b,
                0x88, 0x59, 0x61, 0xb3,
            ]
        );
    }

    // فروع من hex_utils.cc لا يغطيها الاختبار الأصلي،
    // مختبرة هنا من نص التنفيذ نفسه لا من اختراع.

    #[test]
    fn concat_hex_strings_many_branches_from_cc() {
        // نسخة المتجه غير مختبرة في الأصل إطلاقًا.
        let mut out = String::from("keep");
        assert!(!concat_hex_strings_many(&[], &mut out));
        assert_eq!(out, "keep");
        assert!(!concat_hex_strings_many(
            &[b"0".as_slice(), b"0x1"],
            &mut out
        ));
        assert_eq!(out, "keep");
        assert!(concat_hex_strings_many(
            &[b"0x1".as_slice(), b"0x2", b"0x"],
            &mut out
        ));
        assert_eq!(out, "0x12");
        assert!(concat_hex_strings_many(&[b"0x".as_slice()], &mut out));
        assert_eq!(out, "0x");
        // فاسد لاحق يمسح المخرج، خلاف بقية الدوال.
        assert!(!concat_hex_strings_many(
            &[b"0x1".as_slice(), b"0xZ"],
            &mut out
        ));
        assert_eq!(out, "");
    }

    #[test]
    fn failure_side_effects_from_cc() {
        // الحشو والدمج الثنائي يتركان المخرج عند الفشل.
        let mut out = String::from("keep");
        assert!(!pad_hex_encoded_parameter(b"0xZ", &mut out));
        assert_eq!(out, "keep");
        assert!(!concat_hex_strings(b"0xZ", b"0x1", &mut out));
        assert_eq!(out, "keep");
        // ما بلغ 66 حرفًا يمر كما هو بلا حشو ولا قص.
        let long = format!("0x{}", "1".repeat(64));
        assert!(pad_hex_encoded_parameter(long.as_bytes(), &mut out));
        assert_eq!(out, long);
        let longer = format!("0x{}", "1".repeat(65));
        assert!(pad_hex_encoded_parameter(longer.as_bytes(), &mut out));
        assert_eq!(out, longer);
        // التحويل إلى بايتات يمسح أولًا حتى عند الفشل.
        let mut bytes = vec![9u8, 9];
        assert!(!prefixed_hex_string_to_bytes_into(b"0xZ", &mut bytes));
        assert!(bytes.is_empty());
        // مسار الفردية في الثابت يكتب البايت الأولى قبل فحص
        // بقية الطول، فتبقى مكتوبة عند فشل الطول.
        let mut fixed = [0u8; 4];
        assert!(!prefixed_hex_string_to_fixed(b"0x11223", &mut fixed));
        assert_eq!(fixed[0], 0x01);
        // مراجعة مستقلة: مدخلات بايتات خام كما string_view في
        // الأصل؛ بايت غير UTF-8 يُرفض كخانة غير hex لا يمنع
        // التمرير أصلًا، وto_hex يقبله بايتًا.
        assert!(!is_valid_hex_string(b"0x\xff"));
        assert_eq!(hex_value_to_uint256(b"0x\xff"), None);
        assert_eq!(to_hex(b"\xff"), "0xff");
    }

    #[test]
    fn onyx_unprefixed_bridge_matches_shell_vault_format() {
        // إضافة بند 22 لا ترجمة: دلالة shell::vault الحالية
        // نفسها (بلا بادئة، فراغ فارغ) عدا رفض غير ASCII
        // بدل الانهيار (REV4-01).
        assert_eq!(to_hex_unprefixed(&[]), "");
        assert_eq!(to_hex_unprefixed(&[0xde, 0xad, 0x00, 0xff]), "dead00ff");
        assert_eq!(from_hex_unprefixed_or_prefixed(""), Some(vec![]));
        assert_eq!(
            from_hex_unprefixed_or_prefixed("dead00ff"),
            Some(vec![0xde, 0xad, 0x00, 0xff])
        );
        assert_eq!(
            from_hex_unprefixed_or_prefixed("  0xDEAD  "),
            Some(vec![0xde, 0xad])
        );
        // فردي أو خانة فاسدة أو غير ASCII: رفض كامل لا انهيار.
        assert_eq!(from_hex_unprefixed_or_prefixed("abc"), None);
        assert_eq!(from_hex_unprefixed_or_prefixed("0xzz"), None);
        assert_eq!(from_hex_unprefixed_or_prefixed("abé"), None);
        assert_eq!(from_hex_unprefixed_or_prefixed("éé"), None);
        // ذهاب وعودة على كل قيم البايت.
        let all: Vec<u8> = (0..=255u8).collect();
        assert_eq!(
            from_hex_unprefixed_or_prefixed(&to_hex_unprefixed(&all)),
            Some(all)
        );
    }
}
