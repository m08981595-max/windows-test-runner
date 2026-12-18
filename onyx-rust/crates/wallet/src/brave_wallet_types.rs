// Copyright (c) 2021 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! أنواع 256 بت من `brave_wallet_types.h` — ترجمة جزئية حرفية
//! من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)، الملف:
//! - `components/brave_wallet/common/brave_wallet_types.h`
//!
//! المترجم هنا فقط ما تحتاجه وحدة `hex_utils` من هذا الملف:
//! `using uint256_t = unsigned _BitInt(256);` و
//! `using int256_t = _BitInt(256);` وثابتا
//! `kMax256BitInt`/`kMin256BitInt`. بقية الملف لم تُترجم بعد
//! ولا يُدّعى غير ذلك: `uint128_t`/`int128_t` و`SecureVector`
//! و`kMaxSafeIntegerUint64` ودوال حدود Solidity
//! (`ValidSolidityBits`/`MaxSolidityUint`/`MaxSolidityInt`/
//! `MinSolidityInt`) وبنى `Log`/`TransactionReceipt`/
//! `ImportInfo`/`SolanaSignatureStatus`/`SolanaAccountInfo`
//! و`kMetamaskExtensionId`.
//!
//! ## عيوب مطابقة صريحة (SPEC-AR.md بند 15)
//! - في الأصل النوعان عددان صحيحان `_BitInt(256)` بعمليات
//!   حسابية كاملة؛ Rust لا يملك عددًا صحيحًا 256 بت مدمجًا،
//!   فالمقابل هنا تمثيل بتات صريح (أربع خانات `u64`، الأقل
//!   أهمية أولًا) بلا عمليات حسابية (المقارنة الترتيبية
//!   `Ord` موجودة كما في الأعداد الأصلية — إصلاح مراجعة
//!   مستقلة). أي عملية حسابية لاحقة تُترجم عند حاجة وحدتها
//!   من استعمال الأصل، لا تُخترع هنا.
//! - تعليق الأصل فوق `kMin256BitInt` يقول `-(2^255 -1)` لكن
//!   القيمة `std::numeric_limits<int256_t>::min()` هي
//!   `-2^255`، واختبار `HexValueToInt256` في الأصل يؤكد
//!   القيمة (`0x8000...0`). تُرجمت القيمة لا التعليق.

/// مقابل `uint256_t` (`unsigned _BitInt(256)`) في
/// `brave_wallet_types.h`: تمثيل بتات فقط، انظر عيب المطابقة
/// في رأس الوحدة.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Uint256([u64; 4]);

impl Uint256 {
    pub const ZERO: Self = Self([0; 4]);
    /// `std::numeric_limits<uint256_t>::max()` في الأصل.
    pub const MAX: Self = Self([u64::MAX; 4]);

    pub const fn from_u64(value: u64) -> Self {
        Self([value, 0, 0, 0])
    }

    pub const fn from_u128(value: u128) -> Self {
        Self([value as u64, (value >> 64) as u64, 0, 0])
    }

    pub const fn from_be_bytes(bytes: [u8; 32]) -> Self {
        let mut limbs = [0u64; 4];
        let mut limb = 0;
        while limb < 4 {
            // الخانة الأعلى أهمية أولًا في البايتات، والأخيرة
            // في ترتيب الخانات الداخلي.
            let offset = (3 - limb) * 8;
            let mut value = 0u64;
            let mut i = 0;
            while i < 8 {
                value = (value << 8) | bytes[offset + i] as u64;
                i += 1;
            }
            limbs[limb] = value;
            limb += 1;
        }
        Self(limbs)
    }

    pub const fn to_be_bytes(self) -> [u8; 32] {
        let mut bytes = [0u8; 32];
        let mut limb = 0;
        while limb < 4 {
            let offset = (3 - limb) * 8;
            let value = self.0[limb];
            let mut i = 0;
            while i < 8 {
                bytes[offset + i] = (value >> (56 - i * 8)) as u8;
                i += 1;
            }
            limb += 1;
        }
        bytes
    }

    pub const fn is_zero(self) -> bool {
        self.0[0] == 0 && self.0[1] == 0 && self.0[2] == 0 && self.0[3] == 0
    }

    /// عدد الأصفار البادئة في 256 بت؛ يقابل
    /// `__builtin_clzg(input)` في `Uint256ValueToHex` الأصلية
    /// (غير معرّف عند الصفر في الأصل، والدالة الأصلية تعالج
    /// الصفر قبل الوصول إليه).
    pub(crate) const fn leading_zeros(self) -> u32 {
        if self.0[3] != 0 {
            self.0[3].leading_zeros()
        } else if self.0[2] != 0 {
            64 + self.0[2].leading_zeros()
        } else if self.0[1] != 0 {
            128 + self.0[1].leading_zeros()
        } else {
            192 + self.0[0].leading_zeros()
        }
    }

    /// إعادة تفسير البتات نفسها كـ`int256_t`؛ يقابل
    /// `static_cast<int256_t>(val)` في `HexValueToInt256`.
    pub const fn to_int256_bits(self) -> Int256 {
        Int256(self.0)
    }
}

impl PartialOrd for Uint256 {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Uint256 {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        // الخانة الأعلى أهمية أولًا، كما تقارن الأعداد الأصلية.
        for limb in (0..4).rev() {
            match self.0[limb].cmp(&other.0[limb]) {
                std::cmp::Ordering::Equal => {}
                ordering => return ordering,
            }
        }
        std::cmp::Ordering::Equal
    }
}

/// مقابل `int256_t` (`_BitInt(256)`) في
/// `brave_wallet_types.h`: تمثيل بتات بمتمم اثنين فقط، انظر
/// عيب المطابقة في رأس الوحدة.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Int256([u64; 4]);

impl Int256 {
    pub const ZERO: Self = Self([0; 4]);
    /// `std::numeric_limits<int256_t>::max()` = `2^255 - 1`.
    pub const MAX: Self = Self([u64::MAX, u64::MAX, u64::MAX, 0x7fff_ffff_ffff_ffff]);
    /// `std::numeric_limits<int256_t>::min()` = `-2^255`
    /// (تعليق الأصل يقول غير ذلك؛ انظر رأس الوحدة).
    pub const MIN: Self = Self([0, 0, 0, 0x8000_0000_0000_0000]);

    pub const fn from_i64(value: i64) -> Self {
        let sign = if value < 0 { u64::MAX } else { 0 };
        Self([value as u64, sign, sign, sign])
    }

    /// إعادة تفسير البتات نفسها كـ`uint256_t`.
    pub const fn to_uint256_bits(self) -> Uint256 {
        Uint256(self.0)
    }
}

impl PartialOrd for Int256 {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Int256 {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        // متمم اثنين: بت الإشارة أولًا، ثم بقية الخانات من
        // الأعلى أهمية كما تقارن الأعداد الموقعة الأصلية.
        let self_negative = self.0[3] >> 63 != 0;
        let other_negative = other.0[3] >> 63 != 0;
        match (self_negative, other_negative) {
            (true, false) => return std::cmp::Ordering::Less,
            (false, true) => return std::cmp::Ordering::Greater,
            _ => {}
        }
        for limb in (0..4).rev() {
            match self.0[limb].cmp(&other.0[limb]) {
                std::cmp::Ordering::Equal => {}
                ordering => return ordering,
            }
        }
        std::cmp::Ordering::Equal
    }
}

/// مقابل `kMax256BitInt` في `brave_wallet_types.h`.
pub const K_MAX_256_BIT_INT: Int256 = Int256::MAX;
/// مقابل `kMin256BitInt` في `brave_wallet_types.h`.
pub const K_MIN_256_BIT_INT: Int256 = Int256::MIN;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ordering_matches_original_integers() {
        // مراجعة مستقلة: _BitInt(256) عدد قابل للمقارنة
        // الترتيبية؛ التمثيل بالبتات يجب أن يقارن كعدد لا
        // كخانات من الأقل أهمية.
        assert!(Uint256::ZERO < Uint256::from_u64(1));
        assert!(Uint256::from_u128(u128::MAX) < Uint256::MAX);
        assert!(Uint256::from_be_bytes([0x01; 32]) > Uint256::from_be_bytes([0x00; 32]));
        assert_eq!(Uint256::MAX.cmp(&Uint256::MAX), std::cmp::Ordering::Equal);

        assert!(Int256::MIN < Int256::from_i64(-1));
        assert!(Int256::from_i64(-1) < Int256::ZERO);
        assert!(Int256::ZERO < Int256::from_i64(1));
        assert!(Int256::from_i64(1) < Int256::MAX);
        assert!(K_MIN_256_BIT_INT < K_MAX_256_BIT_INT);
    }
}
