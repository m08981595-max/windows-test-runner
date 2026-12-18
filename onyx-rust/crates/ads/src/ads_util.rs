// Copyright (c) 2023 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! أدوات Ads العامة — ترجمة حرفية إلى Rust من brave-core
//! (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفات:
//! - `components/brave_ads/core/public/ads_util.h`
//! - `components/brave_ads/core/internal/ads_util.cc`
//! - `components/brave_ads/core/internal/ads_util_unittest.cc`
//!   (حالاته الست منعكسة أسفل الملف بنفس البيانات والترتيب)
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `PrefService` (Chromium `components/prefs`، ليست في
//!   اللقطة): القراءة الوحيدة التي يستعملها الأصل
//!   (`GetBoolean` على Android فقط، ووسيط `prefs` موسوم
//!   `[[maybe_unused]]` في غيرها) واجهة حد
//!   [`AdsUtilBoundary`] باسم الـpref نفسه.
//! - `brave_rewards::prefs::kUseRewardsStagingServer` من
//!   `components/brave_rewards/core/pref_names.h` — مكوّن
//!   آخر مترجم في crate `onyx-rust-rewards`؛ قيمته منقولة
//!   هنا حرفيًا كثابت حدّي بلا تبعية بين الـcrates حتى لا
//!   يُفرض ترتيب بناء لم يقرره المنسق، ومتحققة آليًا ضد
//!   الأصل (انظر `docs/WAVE6-ADS-AR.md`).
//! - `ParseEnvironmentCommandLineSwitch` مترجمة في
//!   [`crate::environment`]؛ قراءتها الأصلية لسطر الأوامر
//!   عبر `RewardsFlags::ForCurrentProcess` حدّ هنا.
//! - `CurrentCountryCode` حدّ عبر [`crate::locale_util`]
//!   (تنفيذ `Locale` لم يُترجم بعد).
//! - `brave_l10n::IsISOCountryCodeOFACSanctioned` من
//!   `components/l10n/common/ofac_sanction_util.h` — موجودة
//!   في اللقطة لكنها مكوّن آخر خارج وحدات هذه الموجة، فهي
//!   حد هنا ولم تُترجم في هذا الـcrate؛ قائمة دول OFAC لا
//!   تُخترع ولا تُنسخ هنا.
//! - شرطا `BUILDFLAG(IS_ANDROID)` و`OFFICIAL_BUILD` وقت
//!   الترجمة ممثلان بمدخلين ([`Platform`] ووسيط منطقي)
//!   حتى تُختبر كل الفروع على أي مضيف؛ حد الربط يمرر قيم
//!   البناء الحقيقية.

use crate::environment::{
    default_environment_type, parse_environment_command_line_switch, EnvironmentType,
    RewardsEnvironment,
};
use crate::features::Platform;
use crate::locale_util::LocaleBoundary;

/// `brave_rewards::prefs::kUseRewardsStagingServer` — قيمة
/// الأصل حرفيًا (انظر رأس الملف).
pub const USE_REWARDS_STAGING_SERVER_PREF: &str = "brave.rewards.use_staging_server";

/// حد ما يقرأه الأصل من خارج الوحدة، بدوال بأسماء أصولها.
/// `CurrentCountryCode` موروثة من [`LocaleBoundary`].
pub trait AdsUtilBoundary: LocaleBoundary {
    /// `prefs.GetBoolean(name)` — لا يُستشار إلا على
    /// Android كما في الأصل.
    fn get_boolean(&self, name: &str) -> bool;
    /// `brave_rewards::RewardsFlags::ForCurrentProcess()
    /// .environment` — مدخل
    /// `ParseEnvironmentCommandLineSwitch`.
    fn rewards_flags_environment(&self) -> Option<RewardsEnvironment>;
    /// `brave_l10n::IsISOCountryCodeOFACSanctioned(country_code)`
    fn is_iso_country_code_ofac_sanctioned(&self, country_code: &str) -> bool;
}

/// `IsStagingEnvironment`: على Android وحده، pref
/// `kUseRewardsStagingServer` المفعّل يفرض staging مهما
/// كانت البيئة (مفتاح واجهة للمطورين في الأصل، مع TODO
/// إزالته لصالح مفتاح سطر أوامر — issue 52800 في الأصل).
/// وإلا فبيئة سطر الأوامر أو الافتراضية بحسب رسمية
/// البناء، وstaging وحدها تعني `true`. ترتيب الفروع
/// وقصرها كما في الأصل: الـpref لا يُقرأ خارج Android.
pub fn is_staging_environment(
    boundary: &dyn AdsUtilBoundary,
    platform: Platform,
    official_build: bool,
) -> bool {
    if platform.is_android() && boundary.get_boolean(USE_REWARDS_STAGING_SERVER_PREF) {
        return true;
    }
    let environment_type =
        parse_environment_command_line_switch(boundary.rewards_flags_environment())
            .unwrap_or_else(|| default_environment_type(official_build));
    environment_type == EnvironmentType::Staging
}

/// `IsSupportedRegion`: مدعومة ما لم تكن الدولة الحالية
/// على قائمة OFAC، بنفي الأصل نفسه.
pub fn is_supported_region(boundary: &dyn AdsUtilBoundary) -> bool {
    !boundary.is_iso_country_code_ofac_sanctioned(&boundary.current_country_code())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    /// بديل اختبار يسجل الاستشارات ليثبت ترتيب الأصل
    /// وقصره. فحص OFAC هنا بديل اختبار وحده يعكس توقع
    /// اختبار الأصل (`US` مدعومة و`CU` غير مدعومة)؛
    /// القائمة الحقيقية في `components/l10n` ولم تُنسخ.
    struct FakeBoundary {
        use_staging_server_pref: bool,
        environment: Option<RewardsEnvironment>,
        country_code: &'static str,
        get_boolean_calls: Cell<u32>,
    }

    impl FakeBoundary {
        fn new(environment: Option<RewardsEnvironment>) -> Self {
            Self {
                use_staging_server_pref: false,
                environment,
                country_code: "US",
                get_boolean_calls: Cell::new(0),
            }
        }
    }

    impl LocaleBoundary for FakeBoundary {
        fn current_language_code(&self) -> String {
            // لا يستعملها `ads_util` في الأصل؛ قيمة افتراض
            // الأصل حتى لا يُخترع سلوك.
            crate::locale_util::DEFAULT_LANGUAGE_CODE.to_string()
        }
        fn current_country_code(&self) -> String {
            self.country_code.to_string()
        }
    }

    impl AdsUtilBoundary for FakeBoundary {
        fn get_boolean(&self, name: &str) -> bool {
            assert_eq!(name, USE_REWARDS_STAGING_SERVER_PREF);
            self.get_boolean_calls.set(self.get_boolean_calls.get() + 1);
            self.use_staging_server_pref
        }
        fn rewards_flags_environment(&self) -> Option<RewardsEnvironment> {
            self.environment
        }
        fn is_iso_country_code_ofac_sanctioned(&self, country_code: &str) -> bool {
            country_code == "CU"
        }
    }

    // حالات `ads_util_unittest.cc` الست بنفس ترتيب الأصل.

    #[test]
    fn uses_default_environment() {
        // `UsesDefaultEnvironment`: رسمي يعني production
        // وغير رسمي يعني staging.
        let boundary = FakeBoundary::new(None);
        assert!(!is_staging_environment(&boundary, Platform::Other, true));
        assert!(is_staging_environment(&boundary, Platform::Other, false));
        // الـpref لا يُقرأ خارج Android (`[[maybe_unused]]`).
        assert_eq!(boundary.get_boolean_calls.get(), 0);
    }

    #[test]
    fn uses_staging_environment_when_enabled_from_command_line() {
        // `staging=true` في الأصل تصل هنا `kStaging` بعد
        // تحليل RewardsFlags.
        let boundary = FakeBoundary::new(Some(RewardsEnvironment::Staging));
        assert!(is_staging_environment(&boundary, Platform::Other, true));
    }

    #[test]
    fn uses_production_when_disabled_from_command_line() {
        // `staging=false` في الأصل تصل هنا `kProduction`.
        let boundary = FakeBoundary::new(Some(RewardsEnvironment::Production));
        assert!(!is_staging_environment(&boundary, Platform::Other, false));
    }

    #[test]
    fn uses_staging_when_enabled_on_android() {
        // حالة Android في الأصل: `staging=false` ومع ذلك
        // الـpref المفعّل يفرض staging.
        let mut boundary = FakeBoundary::new(Some(RewardsEnvironment::Production));
        boundary.use_staging_server_pref = true;
        assert!(is_staging_environment(&boundary, Platform::Android, true));
        assert_eq!(boundary.get_boolean_calls.get(), 1);
    }

    #[test]
    fn is_supported_region_us() {
        let boundary = FakeBoundary::new(None);
        assert!(is_supported_region(&boundary));
    }

    #[test]
    fn is_unsupported_region_cu() {
        let mut boundary = FakeBoundary::new(None);
        boundary.country_code = "CU"; // cuba كما في تعليق الأصل
        assert!(!is_supported_region(&boundary));
    }

    // حالات إضافية من عندنا، موسومة كذلك ولا تُنسب للأصل.

    #[test]
    fn android_pref_disabled_falls_through_to_environment() {
        let boundary = FakeBoundary::new(Some(RewardsEnvironment::Staging));
        assert!(is_staging_environment(&boundary, Platform::Android, true));
        assert_eq!(boundary.get_boolean_calls.get(), 1);
    }

    #[test]
    fn development_environment_is_staging() {
        // فرع `kDevelopment` المشترك في محلل الأصل، عبر
        // هذه الوحدة.
        let boundary = FakeBoundary::new(Some(RewardsEnvironment::Development));
        assert!(is_staging_environment(&boundary, Platform::Other, true));
    }
}
