/* Copyright (c) 2020 The Brave Authors. All rights reserved.
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this file,
 * You can obtain one at https://mozilla.org/MPL/2.0/. */

//! أسماء prefs الخاصة بـBrave Referrals — ترجمة حرفية
//! إلى Rust من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملف: `components/brave_referrals/common/pref_names.h`.
//! الثوابت الثلاثة بترتيب الأصل وقيمها حرفيًا؛ في الأصل
//! بلا نطاق (global namespace) وهو موثق هنا.
//!
//! لا اختبار أصلي لهذه الوحدة في اللقطة؛ اختبار أسفل
//! الملف من عندنا على القيم والترتيب كما هي.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - تسجيل الـprefs وقراءتها عند حدود `PrefService` في
//!   خدمة referrals غير المترجمة؛ خدمة الإحالة على
//!   سيرفرات Brave تحتاج مقابلًا عندنا ولا تُخترع.

/// يقابل `kReferralPromoCode` (بلا نطاق في الأصل).
pub const K_REFERRAL_PROMO_CODE: &str = "brave.referral.promo_code";
/// يقابل `kReferralCheckedForPromoCodeFile` (بلا نطاق في
/// الأصل).
pub const K_REFERRAL_CHECKED_FOR_PROMO_CODE_FILE: &str =
    "brave.referral.checked_for_promo_code_file";
/// يقابل `kReferralInitialization` (بلا نطاق في الأصل).
pub const K_REFERRAL_INITIALIZATION: &str = "brave.referral.initialization";

#[cfg(test)]
mod tests {
    use super::*;

    /// لا اختبار أصلي؛ اختبارنا على القيم الثلاث بترتيب
    /// الأصل.
    #[test]
    fn pref_name_values_in_order() {
        assert_eq!(
            [
                K_REFERRAL_PROMO_CODE,
                K_REFERRAL_CHECKED_FOR_PROMO_CODE_FILE,
                K_REFERRAL_INITIALIZATION,
            ],
            [
                "brave.referral.promo_code",
                "brave.referral.checked_for_promo_code_file",
                "brave.referral.initialization",
            ]
        );
    }
}
