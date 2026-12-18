// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! جسر دمج shell (فريق C6-WALLET) — طبقة إعادة بناء من
//! عندنا وفق SPEC-AR.md بند 22، ليست ترجمة حرفية ولا
//! تدّعي ذلك. غرضها أن يستهلك `crates/shell` صيغة hex
//! الحالية عنده (خزنة `ONYX-VAULT-1` ومحفظة المرحلة 5)
//! من هذه الحزمة بدل مكرره المحلي `vault::to_hex/from_hex`،
//! بلا تغيير أي بايت على القرص، مع إغلاق REV4-01.
//!
//! الدلالات مطابقة shell الحالي حرفيًا (بما فيه رفض غير
//! ASCII بـ`None`، REV4-01) عدا فرق مقصود واحد موثق في
//! موضعه: رد رصيد RPC الفارغ يُرفض بدل عرضه صفرًا
//! مؤكدًا (REV4-21). خطوات الربط الدقيقة في
//! `docs/TEAM6-WALLET-AR.md`. لا أموال حقيقية ولا شبكة هنا.

use crate::hex_utils::{from_hex_unprefixed_or_prefixed, to_hex_unprefixed};

/// بديل `shell::vault::to_hex` المباشر: خانتان صغيرتان
/// لكل بايت، بلا بادئة `0x`، والفراغ سلسلة فارغة.
/// ليست [`crate::to_hex`] الحرفية (تلك تسبق `0x` والفراغ
/// عندها `0x0`؛ استبدالها هنا يكسر صيغة الملف وعنوان
/// EIP-55 الذي يجزّئ النص بلا بادئة).
pub fn vault_to_hex(bytes: &[u8]) -> String {
    to_hex_unprefixed(bytes)
}

/// بديل `shell::vault::from_hex` المباشر: قصّ مسافات
/// طرفية، بادئة `0x` اختيارية (صغيرة فقط كما shell)،
/// عدد خانات زوجي إلزامي، وأي خانة غير hex رفض كامل،
/// ومدخل غير ASCII (مفتاح ملصوق مثلًا) يرجع `None`
/// بلا panic حدود UTF-8 (REV4-01).
pub fn vault_from_hex(input: &str) -> Option<Vec<u8>> {
    from_hex_unprefixed_or_prefixed(input)
}

/// فك hex بطول ثابت بالضبط كما يحتاجه shell: مفتاح خاص
/// `N=32` في `EvmWallet::import_hex` وعنوان `N=20` في
/// `LegacyTx::validate`. التحقق من صلاحية المفتاح على
/// المنحنى (صفر/≥ رتبة المجموعة) يبقى في shell لأنه ليس
/// في هذه الحزمة المترجمة بعد؛ هذه الدالة شكلية فقط.
pub fn parse_fixed_hex<const N: usize>(input: &str) -> Option<[u8; N]> {
    vault_from_hex(input)?.try_into().ok()
}

/// الجزء hex من `LegacyTx::validate` في shell حرفيًا:
/// عنوان 20 بايتًا صالح، وبيانات فارغة أو hex زوجي صالح.
/// بقية الفحوص (chain_id/غاز) تبقى في shell.
pub fn tx_hex_fields_valid(to: &str, data_hex: &str) -> bool {
    parse_fixed_hex::<20>(to).is_some()
        && (data_hex.trim().is_empty() || vault_from_hex(data_hex).is_some())
}

/// رصيد `eth_getBalance` (hex wei) إلى wei ‏u128، بديل
/// قلب `balance_eth_from_rpc_hex` في shell: قصّ، بادئة
/// `0x` اختيارية، خانات فردية تُحشى بصفر كما shell،
/// وفوق 16 بايتًا رفض صريح لا رقم مضلل. الفرق المقصود:
/// الفارغ/`0x` وحده يُرفض `None` بدل `"0"` في shell
/// الحالي (REV4-21: رد فاسد لا يُعرض رصيدًا مؤكدًا).
/// تحويل wei إلى نص ETH العشري يبقى عرضًا في shell.
pub fn rpc_balance_wei_u128(hex_wei: &str) -> Option<u128> {
    let trimmed = hex_wei.trim();
    let digits = trimmed.strip_prefix("0x").unwrap_or(trimmed);
    if digits.is_empty() {
        return None;
    }
    let padded;
    let digits = if digits.len() % 2 == 1 {
        padded = format!("0{digits}");
        &padded
    } else {
        digits
    };
    let bytes = vault_from_hex(digits)?;
    if bytes.len() > 16 {
        return None;
    }
    let mut wei: u128 = 0;
    for b in &bytes {
        wei = (wei << 8) | u128::from(*b);
    }
    Some(wei)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vault_hex_matches_shell_format() {
        assert_eq!(vault_to_hex(&[]), "");
        assert_eq!(vault_to_hex(&[0x00, 0x0f, 0xff, 0xab]), "000fffab");
        let all: Vec<u8> = (0..=255).collect();
        assert_eq!(vault_from_hex(&vault_to_hex(&all)), Some(all));
        assert_eq!(vault_from_hex(" 0xAB "), Some(vec![0xab]));
        assert_eq!(vault_from_hex(""), Some(vec![]));
        // فردي/فاسد/بادئة كبيرة: رفض كما shell الحالي.
        assert_eq!(vault_from_hex("abc"), None);
        assert_eq!(vault_from_hex("zz"), None);
        assert_eq!(vault_from_hex("0Xab"), None);
    }

    #[test]
    fn vault_from_hex_rejects_non_ascii_instead_of_panicking() {
        // REV4-01: `€a` طوله 4 بايتات؛ قطع `&s[0..2]`
        // كان ينهار. هنا رفض هادئ.
        assert_eq!(vault_from_hex("€a"), None);
        assert_eq!(vault_from_hex("ab€"), None);
        assert_eq!(vault_from_hex("١٢"), None);
    }

    #[test]
    fn fixed_hex_and_tx_fields() {
        let key = "11".repeat(32);
        assert_eq!(parse_fixed_hex::<32>(&key), Some([0x11; 32]));
        assert_eq!(parse_fixed_hex::<32>(&format!("0x{key}")), Some([0x11; 32]));
        assert_eq!(parse_fixed_hex::<32>(&"11".repeat(31)), None);
        assert!(tx_hex_fields_valid(&"22".repeat(20), ""));
        assert!(tx_hex_fields_valid(&"22".repeat(20), "deadbeef"));
        assert!(!tx_hex_fields_valid(&"22".repeat(19), ""));
        assert!(!tx_hex_fields_valid(&"22".repeat(20), "abc"));
        assert!(!tx_hex_fields_valid("€a", ""));
    }

    #[test]
    fn rpc_balance_wei() {
        assert_eq!(rpc_balance_wei_u128("0x0"), Some(0));
        assert_eq!(
            rpc_balance_wei_u128("0xde0b6b3a7640000"),
            Some(10u128.pow(18))
        );
        assert_eq!(rpc_balance_wei_u128("f"), Some(15)); // فردي يُحشى
        assert_eq!(rpc_balance_wei_u128(""), None); // REV4-21
        assert_eq!(rpc_balance_wei_u128("0x"), None);
        assert_eq!(rpc_balance_wei_u128("zz"), None);
        assert_eq!(rpc_balance_wei_u128(&"ff".repeat(17)), None); // > u128
        assert_eq!(rpc_balance_wei_u128(&"ff".repeat(16)), Some(u128::MAX));
    }
}
