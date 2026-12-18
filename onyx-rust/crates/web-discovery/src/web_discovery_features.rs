/* Copyright (c) 2024 The Brave Authors. All rights reserved.
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this file,
 * You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Features خاصة بـWeb Discovery — ترجمة حرفية إلى Rust
//! من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفان بترتيب الأصل وقيمهما وفروعهما حرفيًا:
//! - `components/web_discovery/common/features.h`
//!   (namespace `web_discovery::features`)
//! - `components/web_discovery/common/features.cc`
//!
//! لا اختبار أصلي مباشر لهذه الوحدة في اللقطة؛ اختبارات
//! أسفل الملف من عندنا على التعريفات وفرعي Android.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `base::FeatureList` و`BASE_DECLARE_FEATURE` و
//!   `BASE_FEATURE` و`base::FeatureParam<T>` (Chromium
//!   `base/feature_list.h` و`base/metrics/field_trial_params.h`،
//!   ليست في اللقطة): القيم الحالية (field trials وتجاوزات
//!   سطر الأوامر) لا تُقرأ هنا؛ المترجم هو التعريفات
//!   وافتراضياتها فقط، والقيمة الحالية عند حد الربط.
//! - `kBraveWebDiscoveryNative` معرّف بصيغة `BASE_FEATURE`
//!   ذات الوسيطين، فاسمه النصي يولّده ماكرو Chromium غير
//!   الموجود في اللقطة؛ لا يُخترع هنا ([`BaseFeature::name`]
//!   يساوي `None`) والمحفوظ رمز الأصل لتمييز الـfeature عند
//!   الحد لا كاسم نصي.
//! - شرط `#if BUILDFLAG(IS_ANDROID)` وقت الترجمة ممثل
//!   بمدخل `is_android` حتى تُختبر الفروع على أي مضيف؛
//!   على بناء فعلي يمرر حد الربط منصة البناء الحقيقية.

/// تعريف feature بقدر ما يقرأه هذا الملف من `base::Feature`:
/// رمز الأصل واسمه النصي إن ورد في الأصل وافتراضي التفعيل.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BaseFeature {
    /// رمز الأصل كما في `BASE_FEATURE(...)` حرفيًا.
    pub symbol: &'static str,
    /// الاسم النصي كما في الأصل حرفيًا؛ `None` حين يولّده
    /// ماكرو Chromium خارج اللقطة (لا يُخترع).
    pub name: Option<&'static str>,
    /// `base::FEATURE_ENABLED_BY_DEFAULT` يقابله `true` و
    /// `base::FEATURE_DISABLED_BY_DEFAULT` يقابله `false`.
    pub enabled_by_default: bool,
}

/// يقابل `base::FeatureParam<T>`: الـfeature المالكة واسم
/// الـparam وقيمته الافتراضية كما في الأصل حرفيًا. القيمة
/// الحالية (field trial) عند حد الربط.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FeatureParam<T> {
    /// رمز الـfeature المالكة كما في الأصل.
    pub feature_symbol: &'static str,
    /// اسم الـparam كما في الأصل حرفيًا.
    pub name: &'static str,
    /// القيمة الافتراضية كما في الأصل حرفيًا.
    pub default_value: T,
}

// Enables the native re-implementation of the Web Discovery Project.
// If enabled, the Web Discovery component of the extension should be disabled.

/// يقابل `kBraveWebDiscoveryNative`:
/// `FEATURE_ENABLED_BY_DEFAULT` على Android و
/// `FEATURE_DISABLED_BY_DEFAULT` في غيره.
pub const fn k_brave_web_discovery_native(is_android: bool) -> BaseFeature {
    BaseFeature {
        symbol: "kBraveWebDiscoveryNative",
        name: None,
        enabled_by_default: is_android,
    }
}

/// يقابل `kPatternsPath` من نوع
/// `base::FeatureParam<std::string>` على
/// `kBraveWebDiscoveryNative` باسم `"patterns_path"`،
/// وافتراضيه `"patterns-android.gz"` على Android و`""` في
/// غيره.
pub const fn k_patterns_path(is_android: bool) -> FeatureParam<&'static str> {
    FeatureParam {
        feature_symbol: "kBraveWebDiscoveryNative",
        name: "patterns_path",
        default_value: if is_android {
            "patterns-android.gz"
        } else {
            ""
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_feature_android_branch() {
        let feature = k_brave_web_discovery_native(true);
        assert_eq!(feature.symbol, "kBraveWebDiscoveryNative");
        assert_eq!(feature.name, None);
        assert!(feature.enabled_by_default);
        assert_eq!(k_patterns_path(true).default_value, "patterns-android.gz");
    }

    #[test]
    fn native_feature_non_android_branch() {
        let feature = k_brave_web_discovery_native(false);
        assert!(!feature.enabled_by_default);
        let param = k_patterns_path(false);
        assert_eq!(param.feature_symbol, "kBraveWebDiscoveryNative");
        assert_eq!(param.name, "patterns_path");
        assert_eq!(param.default_value, "");
    }
}
