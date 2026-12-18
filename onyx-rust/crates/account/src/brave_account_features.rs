/* Copyright (c) 2025 The Brave Authors. All rights reserved.
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this file,
 * You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Features خاصة بـBrave Account — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفات:
//! - `components/brave_account/features.h`
//! - `components/brave_account/features.cc`
//!
//! اختبارات أسفل الملف تعكس
//! `components/brave_account/features_unittest.cc` بحالاته
//! الأربع بنفس الأسماء والبيانات والترتيب.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `base::FeatureList::IsEnabled(kBraveAccount)`
//!   (Chromium، ليست في اللقطة): حد [`FeatureList`]،
//!   والقيمة الحالية (field trials وتجاوزات سطر الأوامر)
//!   خلف الحد. اسم الـfeature النصي يولّده ماكرو
//!   `BASE_FEATURE` خارج اللقطة فلا يُخترع؛ المحفوظ رمز
//!   الأصل `kBraveAccount` وافتراضيه المعطّل.
//! - فرع `#if BUILDFLAG(ENABLE_EMAIL_ALIASES)` وقت الترجمة
//!   في الأصل ممثل بمدخل `Option`: `None` يعني الفرع غير
//!   مبني (غير موجود في الكود كما في الأصل)، و`Some`
//!   يعني مبنيًا والدالة التابعة خلف الحد. قصر دائرة `||`
//!   في الأصل محفوظ: الدالة التابعة لا تُستدعى إن كان
//!   `kBraveAccount` مفعّلًا.
//! - الدالتان التابعتان
//!   `email_aliases::features::IsEmailAliasesEnabled` و
//!   `IsEmailAliasesEnabledForProfile` من
//!   `components/email_aliases/features.{h,cc}` خارج نطاق
//!   هذه الحزمة ولم تُترجما هنا؛ تصلان عند حد الربط.

use crate::bounds::{BaseFeature, FeatureList, PrefService};

/// يقابل `kBraveAccount` في النطاق المجهول بـ
/// `features.cc`: `FEATURE_DISABLED_BY_DEFAULT` بلا شرط
/// منصة. في الأصل غير معلن في الرأس؛ لا يصل إليه الخارج
/// إلا عبر [`brave_account_feature_for_testing`].
const K_BRAVE_ACCOUNT: BaseFeature = BaseFeature {
    symbol: "kBraveAccount",
    enabled_by_default: false,
};

/// حد الدالة التابعة لكل بروفايل
/// (`email_aliases::features::IsEmailAliasesEnabledForProfile`)
/// حين فرعها مبني؛ `None` في موضع الاستدعاء يعني الفرع
/// غير مبني في الأصل.
pub type EmailAliasesEnabledForProfile<'a> = &'a dyn Fn(&dyn PrefService) -> bool;

/// Process-wide: true if kBraveAccount is on, or a dependent feature (e.g.
/// Email Aliases) is built and feature-flagged on. Use when per-profile state
/// shouldn't or can't influence the answer.
///
/// يقابل `IsBraveAccountEnabled()`. مدخل
/// `email_aliases_enabled` هو فرع
/// `BUILDFLAG(ENABLE_EMAIL_ALIASES)` ودالته التابعة (انظر
/// رأس الملف).
pub fn is_brave_account_enabled(
    feature_list: &dyn FeatureList,
    email_aliases_enabled: Option<&dyn Fn() -> bool>,
) -> bool {
    feature_list.is_enabled(K_BRAVE_ACCOUNT)
        || match email_aliases_enabled {
            Some(is_email_aliases_enabled) => is_email_aliases_enabled(),
            None => false,
        }
}

/// Per-profile: "is Brave Account active for this profile?".
/// Use for UI gating and other per-profile decisions. The result can differ
/// across profiles because dependent features (Email Aliases) consult a
/// per-profile pref.
///
/// يقابل `IsBraveAccountEnabledForProfile(const PrefService&
/// pref_service)`. حين فرع Email Aliases غير مبني في الأصل
/// لا يُستعمل `pref_service`، وهو محفوظ هنا.
pub fn is_brave_account_enabled_for_profile(
    feature_list: &dyn FeatureList,
    pref_service: &dyn PrefService,
    email_aliases_enabled_for_profile: Option<EmailAliasesEnabledForProfile<'_>>,
) -> bool {
    feature_list.is_enabled(K_BRAVE_ACCOUNT)
        || match email_aliases_enabled_for_profile {
            Some(is_email_aliases_enabled_for_profile) => {
                is_email_aliases_enabled_for_profile(pref_service)
            }
            None => false,
        }
}

/// يقابل `BraveAccountFeatureForTesting()`: يعيد تعريف
/// `kBraveAccount` نفسه.
pub const fn brave_account_feature_for_testing() -> BaseFeature {
    K_BRAVE_ACCOUNT
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::collections::BTreeMap;

    /// يقابل `base::test::ScopedFeatureList` مع
    /// `InitWithFeatureStates` بقدر ما يستعمله اختبار
    /// الأصل: حالة مضبوطة لكل feature برمزه، وما لم يُضبط
    /// يأخذ افتراضي تعريفه.
    #[derive(Default)]
    struct ScopedFeatureList {
        states: BTreeMap<&'static str, bool>,
    }

    impl ScopedFeatureList {
        fn init_with_feature_states(&mut self, states: &[(BaseFeature, bool)]) {
            for (feature, enabled) in states {
                self.states.insert(feature.symbol, *enabled);
            }
        }
    }

    impl FeatureList for ScopedFeatureList {
        fn is_enabled(&self, feature: BaseFeature) -> bool {
            self.states
                .get(feature.symbol)
                .copied()
                .unwrap_or(feature.enabled_by_default)
        }
    }

    /// رمز `email_aliases::features::kEmailAliases` كما
    /// يستعمله اختبار الأصل في `InitWithFeatureStates`؛
    /// تعريفه في `components/email_aliases/features.cc`
    /// (`FEATURE_DISABLED_BY_DEFAULT`) خارج هذه الحزمة،
    /// والدالة التابعة خلف الحد تقرأ حالته من نفس القائمة
    /// كما في الأصل
    /// (`IsEmailAliasesEnabled()` =
    /// `FeatureList::IsEnabled(kEmailAliases)`).
    const K_EMAIL_ALIASES: BaseFeature = BaseFeature {
        symbol: "kEmailAliases",
        enabled_by_default: false,
    };

    struct BraveAccountFeaturesTestCase {
        test_name: &'static str,
        brave_account_enabled: bool,
        email_aliases_enabled: bool,
        expected_is_brave_account_enabled: bool,
    }

    /// انعكاس `TEST_P(BraveAccountFeaturesTest,
    /// IsBraveAccountEnabled)` بحالاته الأربع بنفس الأسماء
    /// والبيانات وترتيب `INSTANTIATE_TEST_SUITE_P`.
    #[test]
    fn is_brave_account_enabled_reflects_original_cases() {
        let cases = [
            BraveAccountFeaturesTestCase {
                test_name: "brave_account_disabled_email_aliases_disabled",
                brave_account_enabled: false,
                email_aliases_enabled: false,
                expected_is_brave_account_enabled: false,
            },
            BraveAccountFeaturesTestCase {
                test_name: "brave_account_disabled_email_aliases_enabled",
                brave_account_enabled: false,
                email_aliases_enabled: true,
                expected_is_brave_account_enabled: true,
            },
            BraveAccountFeaturesTestCase {
                test_name: "brave_account_enabled_email_aliases_disabled",
                brave_account_enabled: true,
                email_aliases_enabled: false,
                expected_is_brave_account_enabled: true,
            },
            BraveAccountFeaturesTestCase {
                test_name: "brave_account_enabled_email_aliases_enabled",
                brave_account_enabled: true,
                email_aliases_enabled: true,
                expected_is_brave_account_enabled: true,
            },
        ];

        for test_case in cases {
            let mut scoped_feature_list = ScopedFeatureList::default();
            scoped_feature_list.init_with_feature_states(&[
                (
                    brave_account_feature_for_testing(),
                    test_case.brave_account_enabled,
                ),
                (K_EMAIL_ALIASES, test_case.email_aliases_enabled),
            ]);

            let email_aliases_calls = Cell::new(0usize);
            let is_email_aliases_enabled = || {
                email_aliases_calls.set(email_aliases_calls.get() + 1);
                scoped_feature_list.is_enabled(K_EMAIL_ALIASES)
            };

            assert_eq!(
                is_brave_account_enabled(&scoped_feature_list, Some(&is_email_aliases_enabled)),
                test_case.expected_is_brave_account_enabled,
                "{}",
                test_case.test_name
            );
            // قصر دائرة `||` في الأصل: الدالة التابعة لا
            // تُستدعى إن كان kBraveAccount مفعّلًا.
            assert_eq!(
                email_aliases_calls.get(),
                usize::from(!test_case.brave_account_enabled),
                "{}",
                test_case.test_name
            );
        }
    }

    /// لا اختبار أصلي لفرع عدم بناء Email Aliases ولا
    /// للدالة لكل بروفايل ولا للافتراضي؛ اختبارنا عليها
    /// كما هي في الأصل.
    #[test]
    fn without_email_aliases_build_and_per_profile() {
        // الافتراضي: kBraveAccount معطّل افتراضيًا.
        assert_eq!(brave_account_feature_for_testing().symbol, "kBraveAccount");
        const { assert!(!brave_account_feature_for_testing().enabled_by_default) };

        // BUILDFLAG(ENABLE_EMAIL_ALIASES) مطفأ: النتيجة هي
        // حالة kBraveAccount وحدها.
        let mut scoped_feature_list = ScopedFeatureList::default();
        assert!(!is_brave_account_enabled(&scoped_feature_list, None));
        scoped_feature_list
            .init_with_feature_states(&[(brave_account_feature_for_testing(), true)]);
        assert!(is_brave_account_enabled(&scoped_feature_list, None));

        // لكل بروفايل: الدالة التابعة تستلم نفس PrefService
        // ولا تُستدعى إن كان kBraveAccount مفعّلًا.
        struct UnusedPrefService;
        impl PrefService for UnusedPrefService {
            fn get_dict(&self, _path: &str) -> &crate::bounds::DictValue {
                unreachable!("not read in this test")
            }
            fn set_dict(&mut self, _path: &str, _value: crate::bounds::DictValue) {
                unreachable!("not read in this test")
            }
            fn get_boolean(&self, _path: &str) -> bool {
                unreachable!("not read in this test")
            }
            fn set_boolean(&mut self, _path: &str, _value: bool) {
                unreachable!("not read in this test")
            }
            fn has_pref_path(&self, _path: &str) -> bool {
                unreachable!("not read in this test")
            }
            fn clear_pref(&mut self, _path: &str) {
                unreachable!("not read in this test")
            }
            fn scoped_dict_pref_update(&mut self, _path: &str) -> &mut crate::bounds::DictValue {
                unreachable!("not read in this test")
            }
        }
        let pref_service = UnusedPrefService;
        let calls = Cell::new(0usize);
        let dependent = |_: &dyn PrefService| {
            calls.set(calls.get() + 1);
            true
        };
        // kBraveAccount مفعّل: قصر الدائرة يمنع الاستدعاء.
        assert!(is_brave_account_enabled_for_profile(
            &scoped_feature_list,
            &pref_service,
            Some(&dependent)
        ));
        assert_eq!(calls.get(), 0);
        // kBraveAccount معطّل والدالة التابعة صادقة.
        let disabled = ScopedFeatureList::default();
        assert!(is_brave_account_enabled_for_profile(
            &disabled,
            &pref_service,
            Some(&dependent)
        ));
        assert_eq!(calls.get(), 1);
        // فرع غير مبني: النتيجة حالة kBraveAccount وحدها.
        assert!(!is_brave_account_enabled_for_profile(
            &disabled,
            &pref_service,
            None
        ));
        assert!(is_brave_account_enabled_for_profile(
            &scoped_feature_list,
            &pref_service,
            None
        ));
    }
}
