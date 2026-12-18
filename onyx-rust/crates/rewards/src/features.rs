// Copyright (c) 2021 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Features خاصة بـRewards — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفات:
//! - `components/brave_rewards/core/features.h`
//! - `components/brave_rewards/core/features.cc`
//!
//! لا اختبار أصلي لهذه الوحدة في اللقطة؛ اختبارات أسفل
//! الملف من عندنا على الافتراضيات وشروط المنصات كما هي.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `base::FeatureList` و`BASE_FEATURE` (Chromium، ليست في
//!   اللقطة): القيم الحالية (field trials وتجاوزات سطر
//!   الأوامر) لا تُقرأ هنا؛ المترجم هو التعريفات
//!   وافتراضياتها وشروط منصاتها فقط، والقيمة الحالية تصل
//!   كمدخل عند حد الربط (انظر `rewards_util`).
//! - `kBraveRewards` معرّف بصيغة `BASE_FEATURE` ذات
//!   الوسيطين، فاسمه النصي يولّده ماكرو Chromium غير
//!   الموجود في اللقطة؛ لا يُخترع هنا (الأسماء الصريحة
//!   الخمسة منقولة حرفيًا في الثوابت أسفله).
//! - شروط الأصل وقت الترجمة (`BUILDFLAG(IS_ANDROID)` و
//!   `IS_IOS` و`ARCH_CPU_X86_FAMILY` و`OFFICIAL_BUILD`)
//!   ممثلة بمدخلات [`Platform`] ووسيطين منطقيين حتى تُختبر
//!   كل الفروع على أي مضيف؛ على بناء فعلي يمرر حد الربط
//!   قيم البناء الحقيقية. `kBraveRewards` لا يوجد أصلًا
//!   خارج Android في الأصل، فحقله `Option` وغيابه `None`
//!   لا `false`.

/// المنصة بقدر ما تميزها شروط هذه الوحدة والأصل في
/// `rewards_util.cc`: Android وiOS وغيرهما. بقية المنصات
/// لا يميزها أي شرط في الوحدتين، فجمعها في `Other` مطابق
/// سلوكيًا لا تقريب.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Platform {
    Android,
    Ios,
    Other,
}

impl Platform {
    pub const fn is_android(self) -> bool {
        matches!(self, Platform::Android)
    }
    pub const fn is_ios(self) -> bool {
        matches!(self, Platform::Ios)
    }
}

/// اسم `kVerboseLoggingFeature` الصريح في الأصل.
pub const VERBOSE_LOGGING_FEATURE_NAME: &str = "BraveRewardsVerboseLogging";
/// اسم `kAllowUnsupportedWalletProvidersFeature` الصريح.
pub const ALLOW_UNSUPPORTED_WALLET_PROVIDERS_FEATURE_NAME: &str =
    "BraveRewardsAllowUnsupportedWalletProviders";
/// اسم `kAllowSelfCustodyProvidersFeature` الصريح.
pub const ALLOW_SELF_CUSTODY_PROVIDERS_FEATURE_NAME: &str = "BraveRewardsAllowSelfCustodyProviders";
/// اسم `kAnimatedBackgroundFeature` الصريح.
pub const ANIMATED_BACKGROUND_FEATURE_NAME: &str = "BraveRewardsAnimatedBackground";
/// اسم `kPlatformCreatorDetectionFeature` الصريح.
pub const PLATFORM_CREATOR_DETECTION_FEATURE_NAME: &str = "BraveRewardsPlatformCreatorDetection";

/// حالة features الـRewards وافتراضياتها كما في
/// `features.cc` بالترتيب نفسه. الحقول قيم افتراضية
/// (`FEATURE_ENABLED/DISABLED_BY_DEFAULT`) لا قيم حالية؛
/// القيمة الحالية عند حد `FeatureList`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RewardsFeatures {
    /// `kBraveRewards` (Android فقط): معطّل افتراضيًا على
    /// x86 في البناء الرسمي، مفعّل افتراضيًا في غير ذلك.
    /// `None` خارج Android لأنه غير معرّف أصلًا هناك.
    pub brave_rewards: Option<bool>,
    /// `kVerboseLoggingFeature`: معطّل افتراضيًا.
    pub verbose_logging: bool,
    /// `kAllowUnsupportedWalletProvidersFeature`: معطّل
    /// افتراضيًا.
    pub allow_unsupported_wallet_providers: bool,
    /// `kAllowSelfCustodyProvidersFeature`: مفعّل افتراضيًا.
    pub allow_self_custody_providers: bool,
    /// `kAnimatedBackgroundFeature`: معطّل افتراضيًا.
    pub animated_background: bool,
    /// `kPlatformCreatorDetectionFeature`: معطّل افتراضيًا
    /// على Android وiOS، مفعّل افتراضيًا في غيرهما.
    pub platform_creator_detection: bool,
}

impl RewardsFeatures {
    /// الافتراضيات لمنصة وبناء بعينهما، بشروط `features.cc`
    /// حرفيًا. `arch_cpu_x86_family` يقابل
    /// `defined(ARCH_CPU_X86_FAMILY)` و`official_build`
    /// يقابل `defined(OFFICIAL_BUILD)`، ولا يؤثران إلا في
    /// `kBraveRewards` على Android.
    pub const fn defaults(
        platform: Platform,
        arch_cpu_x86_family: bool,
        official_build: bool,
    ) -> Self {
        RewardsFeatures {
            brave_rewards: if platform.is_android() {
                Some(!(arch_cpu_x86_family && official_build))
            } else {
                None
            },
            verbose_logging: false,
            allow_unsupported_wallet_providers: false,
            allow_self_custody_providers: true,
            animated_background: false,
            platform_creator_detection: !(platform.is_android() || platform.is_ios()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// لا اختبار أصلي؛ اختباراتنا على افتراضيات الأصل.
    #[test]
    fn defaults_on_other_platform() {
        let f = RewardsFeatures::defaults(Platform::Other, false, false);
        assert_eq!(f.brave_rewards, None);
        assert!(!f.verbose_logging);
        assert!(!f.allow_unsupported_wallet_providers);
        assert!(f.allow_self_custody_providers);
        assert!(!f.animated_background);
        assert!(f.platform_creator_detection);
    }

    #[test]
    fn brave_rewards_android_x86_official_only_disabled() {
        // Android + x86 + رسمي: معطّل.
        assert_eq!(
            RewardsFeatures::defaults(Platform::Android, true, true).brave_rewards,
            Some(false)
        );
        // أي شرط ناقص: مفعّل.
        assert_eq!(
            RewardsFeatures::defaults(Platform::Android, true, false).brave_rewards,
            Some(true)
        );
        assert_eq!(
            RewardsFeatures::defaults(Platform::Android, false, true).brave_rewards,
            Some(true)
        );
        assert_eq!(
            RewardsFeatures::defaults(Platform::Android, false, false).brave_rewards,
            Some(true)
        );
        // خارج Android غير معرّف مهما كانت بقية الشروط.
        assert_eq!(
            RewardsFeatures::defaults(Platform::Ios, true, true).brave_rewards,
            None
        );
        assert_eq!(
            RewardsFeatures::defaults(Platform::Other, true, true).brave_rewards,
            None
        );
    }

    #[test]
    fn platform_creator_detection_disabled_on_mobile() {
        assert!(
            !RewardsFeatures::defaults(Platform::Android, false, false).platform_creator_detection
        );
        assert!(!RewardsFeatures::defaults(Platform::Ios, false, false).platform_creator_detection);
        assert!(
            RewardsFeatures::defaults(Platform::Other, false, false).platform_creator_detection
        );
    }

    #[test]
    fn explicit_feature_names() {
        assert_eq!(VERBOSE_LOGGING_FEATURE_NAME, "BraveRewardsVerboseLogging");
        assert_eq!(
            ALLOW_UNSUPPORTED_WALLET_PROVIDERS_FEATURE_NAME,
            "BraveRewardsAllowUnsupportedWalletProviders"
        );
        assert_eq!(
            ALLOW_SELF_CUSTODY_PROVIDERS_FEATURE_NAME,
            "BraveRewardsAllowSelfCustodyProviders"
        );
        assert_eq!(
            ANIMATED_BACKGROUND_FEATURE_NAME,
            "BraveRewardsAnimatedBackground"
        );
        assert_eq!(
            PLATFORM_CREATOR_DETECTION_FEATURE_NAME,
            "BraveRewardsPlatformCreatorDetection"
        );
    }
}
