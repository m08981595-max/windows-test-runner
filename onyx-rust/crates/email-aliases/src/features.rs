// Copyright (c) 2025 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! Features مكوّن email_aliases — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)، الملفات:
//! - `components/email_aliases/features.h`
//! - `components/email_aliases/features.cc`
//!
//! `BASE_FEATURE`/`base::FeatureList::IsEnabled` حدود Chromium في
//! [`crate::bounds`]؛ هنا الاسم والحالة الافتراضية وقرارا
//! `IsEmailAliasesEnabled` و`IsEmailAliasesEnabledForProfile`
//! بترتيب فروع الأصل. لا اختبار أصلي لهذا الملف؛ اختبارات أسفله
//! من عندنا. لا إيقاف فوري في هذا الملف.

use crate::bounds::{BaseFeature, FeatureList, PrefService};
use crate::pref_names;

/// `BASE_FEATURE(kEmailAliases, base::FEATURE_DISABLED_BY_DEFAULT)`.
pub const K_EMAIL_ALIASES: BaseFeature = BaseFeature {
    name: "EmailAliases",
    enabled_by_default: false,
};

/// `IsEmailAliasesEnabled()`:
/// `return base::FeatureList::IsEnabled(kEmailAliases);`
pub fn is_email_aliases_enabled(feature_list: &dyn FeatureList) -> bool {
    feature_list.is_enabled(K_EMAIL_ALIASES)
}

/// `IsEmailAliasesEnabledForProfile(pref_service)`:
/// `IsEmailAliasesEnabled() && pref_service.GetBoolean(
/// prefs::kEmailAliasesEnabled)` — قصر الدائرة كما الأصل.
pub fn is_email_aliases_enabled_for_profile(
    feature_list: &dyn FeatureList,
    pref_service: &dyn PrefService,
) -> bool {
    is_email_aliases_enabled(feature_list)
        && pref_service.get_boolean(pref_names::EMAIL_ALIASES_ENABLED)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bounds::{PrefRegistrySimple, TestingPrefServiceSimple};
    use std::cell::Cell;

    struct FakeFeatureList {
        enabled: bool,
        calls: Cell<usize>,
    }

    impl FeatureList for FakeFeatureList {
        fn is_enabled(&self, feature: BaseFeature) -> bool {
            assert_eq!(feature, K_EMAIL_ALIASES);
            self.calls.set(self.calls.get() + 1);
            self.enabled
        }
    }

    #[test]
    #[allow(clippy::assertions_on_constants)]
    fn feature_matches_original() {
        assert_eq!(K_EMAIL_ALIASES.name, "EmailAliases");
        assert!(!K_EMAIL_ALIASES.enabled_by_default);
    }

    #[test]
    fn enabled_for_profile_requires_feature_and_pref() {
        let mut prefs = TestingPrefServiceSimple::new();
        prefs.register_boolean_pref(pref_names::EMAIL_ALIASES_ENABLED, true);

        let on = FakeFeatureList {
            enabled: true,
            calls: Cell::new(0),
        };
        assert!(is_email_aliases_enabled(&on));
        assert!(is_email_aliases_enabled_for_profile(&on, &prefs));

        prefs.set_boolean(pref_names::EMAIL_ALIASES_ENABLED, false);
        assert!(!is_email_aliases_enabled_for_profile(&on, &prefs));

        let off = FakeFeatureList {
            enabled: false,
            calls: Cell::new(0),
        };
        prefs.set_boolean(pref_names::EMAIL_ALIASES_ENABLED, true);
        assert!(!is_email_aliases_enabled_for_profile(&off, &prefs));
    }
}
