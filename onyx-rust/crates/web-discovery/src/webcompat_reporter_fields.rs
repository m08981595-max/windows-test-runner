/* Copyright (c) 2023 The Brave Authors. All rights reserved.
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this file,
 * You can obtain one at https://mozilla.org/MPL/2.0/. */

//! حقول تقرير WebCompat — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفان بترتيب الأصل وقيمهما وفروعهما حرفيًا:
//! - `components/webcompat_reporter/browser/fields.h`
//!   (namespace `webcompat_reporter`)
//! - `components/webcompat_reporter/browser/fields.cc`
//!
//! لا اختبار أصلي مباشر لهذه الوحدة في اللقطة؛ اختبارات
//! أسفل الملف من عندنا على الثوابت وفروع الدالتين وفرعي
//! `NOTREACHED`.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `brave_shields::mojom::AdBlockMode` و
//!   `FingerprintMode` من `components/brave_shields/core/
//!   common/shields_settings.mojom` (مكوّن آخر) ممثلان
//!   بتعدادين بقيم كتابتهما في الأصل (mojom يرقّم من صفر
//!   بلا قيم صريحة)؛ توليد mojom عند حد الربط.
//!
//! ## بندا 19 و20 — `NOTREACHED`
//! دالتا الأصل `switch` على تعداد mojom بكل قيمه ثم
//! `NOTREACHED()` (`fields.cc:30` و`fields.cc:43`)؛
//! القيمة الخارجة عن التعداد مستحيلة في
//! الاستعمال الصحيح (لا ينتجها mojom) واستبدالها بقيمة
//! افتراضية آمنة تغيير للسلوك. المدخل هنا قيمة خام
//! `i32` كما تصل عبر IPC حتى يبقى الفرع موجودًا، وهو
//! إيقاف فوري `panic!` باختباري `should_panic` أسفل
//! الملف، ولا يمتد لأي خطأ عادي.

/// يقابل `kFPBlockSettingField`.
pub const K_FP_BLOCK_SETTING_FIELD: &str = "fpBlockSetting";
/// يقابل `kAdBlockSettingField`.
pub const K_AD_BLOCK_SETTING_FIELD: &str = "adBlockSetting";
/// يقابل `kAdBlockListsField`.
pub const K_AD_BLOCK_LISTS_FIELD: &str = "adBlockLists";
/// يقابل `kAdBlockComponentsVersionField`.
pub const K_AD_BLOCK_COMPONENTS_VERSION_FIELD: &str = "adBlockComponentsInfo";
/// يقابل `kShieldsEnabledField`.
pub const K_SHIELDS_ENABLED_FIELD: &str = "shieldsEnabled";
/// يقابل `kAdblockOnlyModeEnabledField`.
pub const K_ADBLOCK_ONLY_MODE_ENABLED_FIELD: &str = "adblockOnlyModeEnabled";
/// يقابل `kLanguagesField`.
pub const K_LANGUAGES_FIELD: &str = "languages";
/// يقابل `kLanguageFarblingField`.
pub const K_LANGUAGE_FARBLING_FIELD: &str = "languageFarblingEnabled";
/// يقابل `kBraveVPNEnabledField`.
pub const K_BRAVE_VPN_ENABLED_FIELD: &str = "braveVPNEnabled";
/// يقابل `kChannelField`.
pub const K_CHANNEL_FIELD: &str = "channel";
/// يقابل `kVersionField`.
pub const K_VERSION_FIELD: &str = "version";
/// يقابل `kCookiePolicyField`.
pub const K_COOKIE_POLICY_FIELD: &str = "cookie_policy";
/// يقابل `kBlockScriptsField`.
pub const K_BLOCK_SCRIPTS_FIELD: &str = "block_scripts";
/// يقابل `kWebcompatReportErrorsField`.
pub const K_WEBCOMPAT_REPORT_ERRORS_FIELD: &str = "webcompatReportErrors";

/// يقابل `kSiteURLField`.
pub const K_SITE_URL_FIELD: &str = "url";
/// يقابل `kDomainField`.
pub const K_DOMAIN_FIELD: &str = "domain";
/// يقابل `kCategoryField`.
pub const K_CATEGORY_FIELD: &str = "category";
/// يقابل `kDetailsField`.
pub const K_DETAILS_FIELD: &str = "additionalDetails";
/// يقابل `kContactField`.
pub const K_CONTACT_FIELD: &str = "contactInfo";
/// يقابل `kApiKeyField`.
pub const K_API_KEY_FIELD: &str = "api_key";
/// يقابل `kContactInfoSaveFlagField`.
pub const K_CONTACT_INFO_SAVE_FLAG_FIELD: &str = "contactInfoSaveFlag";
/// يقابل `kComponents`.
pub const K_COMPONENTS: &str = "components";

/// يقابل `kUISourceField`.
pub const K_UI_SOURCE_FIELD: &str = "ui_source";
/// يقابل `kIsErrorPage`.
pub const K_IS_ERROR_PAGE: &str = "isErrorPage";

// من الـanonymous namespace في fields.cc بالترتيب نفسه:
const K_AGGRESSIVE: &str = "aggressive";
const K_STANDARD: &str = "standard";
const K_ALLOW: &str = "allow";

/// يقابل `brave_shields::mojom::AdBlockMode` بترتيب كتابته
/// في `shields_settings.mojom`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(i32)]
pub enum AdBlockMode {
    /// يقابل `AGGRESSIVE`.
    Aggressive = 0,
    /// يقابل `STANDARD`.
    Standard = 1,
    /// يقابل `ALLOW`.
    Allow = 2,
}

/// يقابل `brave_shields::mojom::FingerprintMode` بترتيب
/// كتابته في `shields_settings.mojom`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(i32)]
pub enum FingerprintMode {
    // STRICT clashes with Windows SDK
    /// يقابل `STRICT_MODE`.
    StrictMode = 0,
    /// يقابل `STANDARD_MODE`.
    StandardMode = 1,
    /// يقابل `ALLOW_MODE`.
    AllowMode = 2,
}

/// يقابل `GetAdBlockModeString(brave_shields::mojom::
/// AdBlockMode ad_block_mode)` بفروع `switch` الأصل
/// وترتيبها؛ القيمة الخام خارج التعداد فرع `NOTREACHED`
/// المستحيل (بند 19).
pub fn get_ad_block_mode_string(ad_block_mode: i32) -> &'static str {
    match ad_block_mode {
        value if value == AdBlockMode::Aggressive as i32 => K_AGGRESSIVE,
        value if value == AdBlockMode::Standard as i32 => K_STANDARD,
        value if value == AdBlockMode::Allow as i32 => K_ALLOW,
        _ => panic!("NOTREACHED()"),
    }
}

/// يقابل `GetFingerprintModeString(brave_shields::mojom::
/// FingerprintMode fp_block_mode)` بفروع `switch` الأصل
/// وترتيبها؛ القيمة الخام خارج التعداد فرع `NOTREACHED`
/// المستحيل (بند 19).
pub fn get_fingerprint_mode_string(fp_block_mode: i32) -> &'static str {
    match fp_block_mode {
        value if value == FingerprintMode::StrictMode as i32 => K_AGGRESSIVE,
        value if value == FingerprintMode::StandardMode as i32 => K_STANDARD,
        value if value == FingerprintMode::AllowMode as i32 => K_ALLOW,
        _ => panic!("NOTREACHED()"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn field_names_in_original_order() {
        assert_eq!(
            [
                K_FP_BLOCK_SETTING_FIELD,
                K_AD_BLOCK_SETTING_FIELD,
                K_AD_BLOCK_LISTS_FIELD,
                K_AD_BLOCK_COMPONENTS_VERSION_FIELD,
                K_SHIELDS_ENABLED_FIELD,
                K_ADBLOCK_ONLY_MODE_ENABLED_FIELD,
                K_LANGUAGES_FIELD,
                K_LANGUAGE_FARBLING_FIELD,
                K_BRAVE_VPN_ENABLED_FIELD,
                K_CHANNEL_FIELD,
                K_VERSION_FIELD,
                K_COOKIE_POLICY_FIELD,
                K_BLOCK_SCRIPTS_FIELD,
                K_WEBCOMPAT_REPORT_ERRORS_FIELD,
                K_SITE_URL_FIELD,
                K_DOMAIN_FIELD,
                K_CATEGORY_FIELD,
                K_DETAILS_FIELD,
                K_CONTACT_FIELD,
                K_API_KEY_FIELD,
                K_CONTACT_INFO_SAVE_FLAG_FIELD,
                K_COMPONENTS,
                K_UI_SOURCE_FIELD,
                K_IS_ERROR_PAGE,
            ],
            [
                "fpBlockSetting",
                "adBlockSetting",
                "adBlockLists",
                "adBlockComponentsInfo",
                "shieldsEnabled",
                "adblockOnlyModeEnabled",
                "languages",
                "languageFarblingEnabled",
                "braveVPNEnabled",
                "channel",
                "version",
                "cookie_policy",
                "block_scripts",
                "webcompatReportErrors",
                "url",
                "domain",
                "category",
                "additionalDetails",
                "contactInfo",
                "api_key",
                "contactInfoSaveFlag",
                "components",
                "ui_source",
                "isErrorPage",
            ]
        );
    }

    #[test]
    fn ad_block_mode_strings() {
        assert_eq!(
            get_ad_block_mode_string(AdBlockMode::Aggressive as i32),
            "aggressive"
        );
        assert_eq!(
            get_ad_block_mode_string(AdBlockMode::Standard as i32),
            "standard"
        );
        assert_eq!(get_ad_block_mode_string(AdBlockMode::Allow as i32), "allow");
    }

    #[test]
    fn fingerprint_mode_strings() {
        assert_eq!(
            get_fingerprint_mode_string(FingerprintMode::StrictMode as i32),
            "aggressive"
        );
        assert_eq!(
            get_fingerprint_mode_string(FingerprintMode::StandardMode as i32),
            "standard"
        );
        assert_eq!(
            get_fingerprint_mode_string(FingerprintMode::AllowMode as i32),
            "allow"
        );
    }

    #[test]
    #[should_panic(expected = "NOTREACHED()")]
    fn ad_block_mode_out_of_range_panics() {
        let _ = get_ad_block_mode_string(3);
    }

    #[test]
    #[should_panic(expected = "NOTREACHED()")]
    fn fingerprint_mode_out_of_range_panics() {
        let _ = get_fingerprint_mode_string(-1);
    }
}
