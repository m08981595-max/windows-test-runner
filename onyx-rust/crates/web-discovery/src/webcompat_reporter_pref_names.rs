// Copyright (c) 2024 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! أسماء prefs الخاصة بـWebCompat Reporter — ترجمة حرفية
//! إلى Rust من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفان بترتيب الأصل وقيمهما وفروعهما حرفيًا:
//! - `components/webcompat_reporter/common/pref_names.h`
//!   (namespace `webcompat_reporter::prefs`)
//! - `components/webcompat_reporter/common/pref_names.cc`
//!
//! لا اختبار أصلي مباشر لهذه الوحدة في اللقطة؛ اختبارات
//! أسفل الملف من عندنا على الأسماء والتسجيل وافتراضييه.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `PrefRegistrySimple` (Chromium
//!   `components/prefs/pref_registry_simple.h`) حد trait
//!   بالعمليتين المستدعاتين في الأصل وبأسمائهما؛ التسجيل
//!   الفعلي عند حد الربط.

/// يقابل `kContactInfoSaveFlagPrefs`.
pub const K_CONTACT_INFO_SAVE_FLAG_PREFS: &str = "brave.webcompat.report.enable_save_contact_info";
/// يقابل `kContactInfoPrefs`.
pub const K_CONTACT_INFO_PREFS: &str = "brave.webcompat.report.contact_info";

/// حد `PrefRegistrySimple` بالعمليتين المستدعاتين في
/// `RegisterProfilePrefs` وبأسماء الأصل.
pub trait PrefRegistrySimple {
    /// يقابل `RegisterBooleanPref(name, default_value)`.
    fn register_boolean_pref(&mut self, name: &str, default_value: bool);
    /// يقابل `RegisterStringPref(name, default_value)`.
    fn register_string_pref(&mut self, name: &str, default_value: &str);
}

/// يقابل `RegisterProfilePrefs(PrefRegistrySimple*
/// registry)` بترتيب تسجيلَي الأصل وافتراضييهما حرفيًا.
pub fn register_profile_prefs(registry: &mut dyn PrefRegistrySimple) {
    registry.register_boolean_pref(K_CONTACT_INFO_SAVE_FLAG_PREFS, true);
    registry.register_string_pref(K_CONTACT_INFO_PREFS, "");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct FakeRegistry {
        boolean_prefs: Vec<(String, bool)>,
        string_prefs: Vec<(String, String)>,
    }

    impl PrefRegistrySimple for FakeRegistry {
        fn register_boolean_pref(&mut self, name: &str, default_value: bool) {
            self.boolean_prefs.push((name.to_string(), default_value));
        }

        fn register_string_pref(&mut self, name: &str, default_value: &str) {
            self.string_prefs
                .push((name.to_string(), default_value.to_string()));
        }
    }

    #[test]
    fn register_profile_prefs_defaults_in_order() {
        let mut registry = FakeRegistry::default();
        register_profile_prefs(&mut registry);
        assert_eq!(
            registry.boolean_prefs,
            vec![(
                "brave.webcompat.report.enable_save_contact_info".to_string(),
                true
            )]
        );
        assert_eq!(
            registry.string_prefs,
            vec![(
                "brave.webcompat.report.contact_info".to_string(),
                String::new()
            )]
        );
    }
}
