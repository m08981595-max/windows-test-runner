// Copyright (c) 2022 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! أدوات دعم Rewards — ترجمة حرفية إلى Rust من brave-core
//! (MPL 2.0)، commit `94b90e57081f23ad4fed2e803cd5f06a5708a85b`
//! (1.104.1)، الملفات:
//! - `components/brave_rewards/core/rewards_util.h`
//! - `components/brave_rewards/core/rewards_util.cc`
//!
//! لا اختبار أصلي لهذه الوحدة في اللقطة؛ اختبارات أسفل
//! الملف من عندنا على فروع الأصل وترتيب قصره، ولا تُنسب
//! للأصل.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `PrefService` (Chromium `components/prefs`، ليست في
//!   اللقطة): القراءتان اللتان يستعملهما الأصل واجهة حد
//!   [`RewardsUtilBoundary`] باسم الـpref نفسه
//!   (`prefs::kDisabledByPolicy` من [`crate::pref_names`]).
//!   `DCHECK(prefs)` في الأصل انهيار debug فقط عند مؤشر
//!   فارغ؛ هنا المرجع `&dyn` لا يكون فارغًا بنيويًا
//!   بنوعه، فالفرع مستحيل الحدوث ولا قيمة هادئة تحل محله
//!   (بند 19: الإيقاف الفوري حسب دلالة الأصل، ولا توسعة
//!   لأخطاء عادية). لا اختبار `should_panic` ممكنًا هنا
//!   لأن تمرير مرجع فارغ مستحيل في Rust الآمنة
//!   (`#![forbid(unsafe_code)]`) — الاستحالة بالنوع أقوى
//!   من فحص debug.
//! - `base::FeatureList::IsEnabled(features::kBraveRewards)`
//!   على Android فقط: قيمة حالية تصل من الحد؛ تعريف
//!   الـfeature وافتراضيه في [`crate::features`].
//! - `brave_l10n::GetDefaultISOCountryCodeString` و
//!   `brave_l10n::IsISOCountryCodeOFACSanctioned` من
//!   `components/l10n/common` — موجودتان في اللقطة لكنهما
//!   مكوّن آخر خارج وحدات هذه الموجة، فهما حد هنا ولم
//!   تُترجما في هذا الـcrate؛ قائمة دول OFAC لا تُخترع ولا
//!   تُنسخ هنا.
//! - شرط `BUILDFLAG(IS_ANDROID)` وقت الترجمة ممثل بمدخل
//!   [`Platform`] كما في [`crate::features`] حتى تُختبر
//!   الفروع كلها؛ حد الربط يمرر منصة البناء الحقيقية.
//! - اكتشاف: `SetCountryCodeForOFACTesting` معلنة في
//!   `rewards_util.h` ولا تعريف لها في اللقطة كلها (بحث
//!   شامل 2026-12-17: الهيدر وحده) ولا مستدعٍ لها؛ إعلان
//!   ميت في الأصل. لا تُنفذ هنا اختراعًا، وغيابها عيب
//!   مطابقة صريح حتى يظهر تعريفها في مصدر لاحق.

use crate::features::Platform;
use crate::pref_names;

/// حد ما يقرأه الأصل من خارج الوحدة، بدوال بأسماء أصولها.
pub trait RewardsUtilBoundary {
    /// `prefs->IsManagedPreference(name)`
    fn is_managed_preference(&self, name: &str) -> bool;
    /// `prefs->GetBoolean(name)`
    fn get_boolean(&self, name: &str) -> bool;
    /// `base::FeatureList::IsEnabled(features::kBraveRewards)`
    /// — لا يُستشار إلا على Android كما في الأصل.
    fn is_brave_rewards_feature_enabled(&self) -> bool;
    /// `brave_l10n::GetDefaultISOCountryCodeString()`
    fn get_default_iso_country_code_string(&self) -> String;
    /// `brave_l10n::IsISOCountryCodeOFACSanctioned(country_code)`
    fn is_iso_country_code_ofac_sanctioned(&self, country_code: &str) -> bool;
}

/// `IsSupportedOptions` بترتيب الأصل وقيمه الضمنية (0، 1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum IsSupportedOptions {
    /// `kNone` — الافتراضي في هيدر الأصل.
    None = 0,
    /// `kSkipRegionCheck`
    SkipRegionCheck = 1,
}

/// الوسيط الافتراضي في هيدر الأصل
/// (`options = IsSupportedOptions::kNone`)؛ Rust بلا وسائط
/// افتراضية فيُشفَّر بـ`Default` (مراجعة مستقلة 2، عيب-47).
impl Default for IsSupportedOptions {
    fn default() -> Self {
        IsSupportedOptions::None
    }
}

/// `IsDisabledByPolicy` في النطاق المجهول: مُدار بالسياسة
/// وقيمته `true` معًا، بهذا الترتيب وقصره. (`DCHECK(prefs)`
/// في الأصل: مرجع Rust لا يكون فارغًا بنوعه فالفرع
/// مستحيل، بلا قيمة هادئة — بند 19، انظر رأس الملف.)
fn is_disabled_by_policy(boundary: &dyn RewardsUtilBoundary) -> bool {
    boundary.is_managed_preference(pref_names::DISABLED_BY_POLICY)
        && boundary.get_boolean(pref_names::DISABLED_BY_POLICY)
}

/// `IsDisabledByFeature`: على Android فقط يُفحص الـfeature؛
/// في غيرها `false` دائمًا ولا يُستشار الحد.
fn is_disabled_by_feature(boundary: &dyn RewardsUtilBoundary, platform: Platform) -> bool {
    // صيغة الأصل `if (...) return true; return false;`
    // بنفس القصر: الحد لا يُستشار خارج Android.
    platform.is_android() && !boundary.is_brave_rewards_feature_enabled()
}

/// `IsOFACSanctionedRegion`
fn is_ofac_sanctioned_region(boundary: &dyn RewardsUtilBoundary, country_code: &str) -> bool {
    boundary.is_iso_country_code_ofac_sanctioned(country_code)
}

/// `GetCountryCode`
fn get_country_code(boundary: &dyn RewardsUtilBoundary) -> String {
    boundary.get_default_iso_country_code_string()
}

/// `IsSupported`: سياسة ثم feature بقصر `&&` كما في
/// الأصل، وفحص المنطقة فقط إن بقي مدعومًا ولم يُطلب
/// تخطيه. الافتراضي في الأصل `kNone`، وهو
/// `IsSupportedOptions::default()` هنا.
pub fn is_supported(
    boundary: &dyn RewardsUtilBoundary,
    platform: Platform,
    options: IsSupportedOptions,
) -> bool {
    let is_supported =
        !is_disabled_by_policy(boundary) && !is_disabled_by_feature(boundary, platform);
    if is_supported && options != IsSupportedOptions::SkipRegionCheck {
        return !is_unsupported_region(boundary);
    }
    is_supported
}

/// `IsUnsupportedRegion`
pub fn is_unsupported_region(boundary: &dyn RewardsUtilBoundary) -> bool {
    is_ofac_sanctioned_region(boundary, &get_country_code(boundary))
}

/// `IsAutoContributeSupportedForCountry`: اليابان والهند
/// فقط غير مدعومتين، والمقارنة حساسة لحالة الأحرف كما في
/// الأصل (`"jp"` مدعومة حرفيًا).
pub fn is_auto_contribute_supported_for_country(country_code: &str) -> bool {
    country_code != "JP" && country_code != "IN"
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    /// بديل اختبار يسجل الاستشارات ليثبت ترتيب الأصل وقصره.
    struct FakeBoundary {
        managed: bool,
        policy_value: bool,
        feature_enabled: bool,
        country_code: &'static str,
        ofac_sanctioned: bool,
        feature_calls: Cell<u32>,
        country_calls: Cell<u32>,
        get_boolean_calls: Cell<u32>,
    }

    impl FakeBoundary {
        fn supported() -> Self {
            FakeBoundary {
                managed: false,
                policy_value: false,
                feature_enabled: true,
                country_code: "DE",
                ofac_sanctioned: false,
                feature_calls: Cell::new(0),
                country_calls: Cell::new(0),
                get_boolean_calls: Cell::new(0),
            }
        }
    }

    impl RewardsUtilBoundary for FakeBoundary {
        fn is_managed_preference(&self, name: &str) -> bool {
            assert_eq!(name, "brave.rewards.disabled_by_policy");
            self.managed
        }
        fn get_boolean(&self, name: &str) -> bool {
            assert_eq!(name, "brave.rewards.disabled_by_policy");
            self.get_boolean_calls.set(self.get_boolean_calls.get() + 1);
            self.policy_value
        }
        fn is_brave_rewards_feature_enabled(&self) -> bool {
            self.feature_calls.set(self.feature_calls.get() + 1);
            self.feature_enabled
        }
        fn get_default_iso_country_code_string(&self) -> String {
            self.country_calls.set(self.country_calls.get() + 1);
            self.country_code.to_string()
        }
        fn is_iso_country_code_ofac_sanctioned(&self, country_code: &str) -> bool {
            assert_eq!(country_code, self.country_code);
            self.ofac_sanctioned
        }
    }

    /// لا اختبار أصلي؛ اختباراتنا على فروع الأصل.
    #[test]
    fn supported_when_nothing_disables() {
        let b = FakeBoundary::supported();
        assert!(is_supported(&b, Platform::Other, IsSupportedOptions::None));
        assert_eq!(b.country_calls.get(), 1);
        // خارج Android لا يُستشار الـfeature أصلًا.
        assert_eq!(b.feature_calls.get(), 0);
    }

    #[test]
    fn disabled_by_policy_short_circuits() {
        let mut b = FakeBoundary::supported();
        b.managed = true;
        b.policy_value = true;
        assert!(!is_supported(
            &b,
            Platform::Android,
            IsSupportedOptions::None
        ));
        // القصر: لا feature ولا منطقة بعد السياسة.
        assert_eq!(b.feature_calls.get(), 0);
        assert_eq!(b.country_calls.get(), 0);
    }

    #[test]
    fn policy_requires_managed_and_true() {
        // قيمة true بلا إدارة: لا تعطيل، ولا تُقرأ القيمة
        // أصلًا بسبب قصر && (يثبته العدّاد، مراجعة 2 عيب-48).
        let mut b = FakeBoundary::supported();
        b.managed = false;
        b.policy_value = true;
        assert!(is_supported(&b, Platform::Other, IsSupportedOptions::None));
        assert_eq!(b.get_boolean_calls.get(), 0);

        // مُدار وقيمته false: لا تعطيل.
        let mut b = FakeBoundary::supported();
        b.managed = true;
        b.policy_value = false;
        assert!(is_supported(&b, Platform::Other, IsSupportedOptions::None));
    }

    #[test]
    fn android_feature_gate() {
        let mut b = FakeBoundary::supported();
        b.feature_enabled = false;
        assert!(!is_supported(
            &b,
            Platform::Android,
            IsSupportedOptions::None
        ));
        assert_eq!(b.feature_calls.get(), 1);
        assert_eq!(b.country_calls.get(), 0);

        // نفس القيمة خارج Android لا أثر لها.
        let mut b = FakeBoundary::supported();
        b.feature_enabled = false;
        assert!(is_supported(&b, Platform::Ios, IsSupportedOptions::None));
        assert!(is_supported(&b, Platform::Other, IsSupportedOptions::None));
        assert_eq!(b.feature_calls.get(), 0);
    }

    #[test]
    fn unsupported_region_and_skip_option() {
        let mut b = FakeBoundary::supported();
        b.ofac_sanctioned = true;
        assert!(is_unsupported_region(&b));
        assert!(!is_supported(&b, Platform::Other, IsSupportedOptions::None));
        // تخطي فحص المنطقة يعيد is_supported كما هو.
        let calls = b.country_calls.get();
        assert!(is_supported(
            &b,
            Platform::Other,
            IsSupportedOptions::SkipRegionCheck
        ));
        assert_eq!(b.country_calls.get(), calls);
    }

    #[test]
    fn auto_contribute_country_exclusions() {
        assert!(!is_auto_contribute_supported_for_country("JP"));
        assert!(!is_auto_contribute_supported_for_country("IN"));
        assert!(is_auto_contribute_supported_for_country("DE"));
        assert!(is_auto_contribute_supported_for_country("US"));
        assert!(is_auto_contribute_supported_for_country(""));
        // حساسية حالة الأحرف كما في الأصل.
        assert!(is_auto_contribute_supported_for_country("jp"));
        assert!(is_auto_contribute_supported_for_country("in"));
        assert!(is_auto_contribute_supported_for_country("JP "));
        assert!(is_auto_contribute_supported_for_country("JPN"));
    }

    /// قيم التعداد الضمنية والافتراضي كما في الهيدر
    /// (مراجعة مستقلة 2، عيبا 47 و48).
    #[test]
    fn options_discriminants_and_default() {
        assert_eq!(IsSupportedOptions::None as i32, 0);
        assert_eq!(IsSupportedOptions::SkipRegionCheck as i32, 1);
        assert_eq!(IsSupportedOptions::default(), IsSupportedOptions::None);
    }
}
