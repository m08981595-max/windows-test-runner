/* Copyright (c) 2022 The Brave Authors. All rights reserved.
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this file,
 * You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Prefs الـomnibox الخاصة بـBrave — ترجمة حرفية إلى Rust
//! من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفان بترتيب الأصل وقيمهما وتعليقاتهما حرفيًا:
//! - `components/omnibox/browser/brave_omnibox_prefs.h`
//! - `components/omnibox/browser/brave_omnibox_prefs.cc`
//!
//! لا اختبار أصلي مباشر لهذه الوحدة في اللقطة؛ اختبارات
//! أسفل الملف من عندنا على الأسماء وترتيب التسجيل
//! وافتراضياته.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `PrefRegistrySimple` (Chromium
//!   `components/prefs/pref_registry_simple.h`، ليست في
//!   اللقطة) حد trait بالعملية المستدعاة فقط
//!   (`RegisterBooleanPref`) وباسم الأصل؛ التسجيل الفعلي
//!   وسياسات الإدارة خلف الحد.

/// حد `PrefRegistrySimple` (Chromium، ليست في اللقطة)
/// بالعملية المستدعاة في هذه الوحدة فقط.
pub trait PrefRegistrySimple {
    /// يقابل `RegisterBooleanPref(name, default_value)`.
    fn register_boolean_pref(&mut self, name: &str, default_value: bool);
}

/// Controls whether or not auto complete is enabled. If disabled, this overrides
/// the individual prefs listed below.
///
/// يقابل `omnibox::kAutocompleteEnabled`.
pub const K_AUTOCOMPLETE_ENABLED: &str = "brave.autocomplete_enabled";

/// Determines whether on-device head suggestions show up in the omnibox results.
/// This controls the BraveOnDeviceHeadProvider which provides ML-based
/// autocomplete suggestions generated locally on the device. Note: This
/// preference previously controlled both TopSitesProvider and
/// BraveOnDeviceHeadProvider. TopSitesProvider has been removed, so now this
/// only controls on-device suggestions.
///
/// يقابل `omnibox::kOnDeviceSuggestionsEnabled`.
pub const K_ON_DEVICE_SUGGESTIONS_ENABLED: &str = "brave.top_site_suggestions_enabled";

/// Determines whether history suggestions show up in the omnibox results. This
/// includes:
/// 1. Results from the |HistoryURLProvider|, which aren't "What-You-Typed".
/// 2. Results from the |HistoryQuickProvider|.
/// 3. Results from the |ShortcutsProvider|.
/// 4. Results from the |SearchProvider|, which aren't "What-You-Typed".
///
/// يقابل `omnibox::kHistorySuggestionsEnabled`.
pub const K_HISTORY_SUGGESTIONS_ENABLED: &str = "brave.omnibox.history_suggestions_enabled";

/// Determines whether bookmarks show up in the omnibox results. This controls
/// whether or not we include results from the |BookmarkProvider|.
///
/// يقابل `omnibox::kBookmarkSuggestionsEnabled`.
pub const K_BOOKMARK_SUGGESTIONS_ENABLED: &str = "brave.omnibox.bookmark_suggestions_enabled";

/// Determines whether commander suggestions show up in normal omnibox results.
/// This doesn't affect commander suggestions triggered by the prefix.
///
/// يقابل `omnibox::kCommanderSuggestionsEnabled`.
pub const K_COMMANDER_SUGGESTIONS_ENABLED: &str = "brave.omnibox.commander_suggestions_enabled";

/// يقابل `omnibox::RegisterBraveProfilePrefs(registry)`
/// بترتيب تسجيل الأصل وافتراضياته حرفيًا: الخمسة كلها
/// `true`.
pub fn register_brave_profile_prefs(registry: &mut dyn PrefRegistrySimple) {
    registry.register_boolean_pref(K_AUTOCOMPLETE_ENABLED, true);
    registry.register_boolean_pref(K_ON_DEVICE_SUGGESTIONS_ENABLED, true);
    registry.register_boolean_pref(K_HISTORY_SUGGESTIONS_ENABLED, true);
    registry.register_boolean_pref(K_BOOKMARK_SUGGESTIONS_ENABLED, true);
    registry.register_boolean_pref(K_COMMANDER_SUGGESTIONS_ENABLED, true);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct FakeRegistry {
        registered: Vec<(String, bool)>,
    }

    impl PrefRegistrySimple for FakeRegistry {
        fn register_boolean_pref(&mut self, name: &str, default_value: bool) {
            self.registered.push((name.to_string(), default_value));
        }
    }

    /// لا اختبار أصلي مباشر؛ اختبارنا على الأسماء بترتيب
    /// الأصل وعلى تسجيل الخمسة بافتراضي `true` بالترتيب
    /// نفسه.
    #[test]
    fn pref_names_and_registration_in_order() {
        assert_eq!(
            [
                K_AUTOCOMPLETE_ENABLED,
                K_ON_DEVICE_SUGGESTIONS_ENABLED,
                K_HISTORY_SUGGESTIONS_ENABLED,
                K_BOOKMARK_SUGGESTIONS_ENABLED,
                K_COMMANDER_SUGGESTIONS_ENABLED,
            ],
            [
                "brave.autocomplete_enabled",
                "brave.top_site_suggestions_enabled",
                "brave.omnibox.history_suggestions_enabled",
                "brave.omnibox.bookmark_suggestions_enabled",
                "brave.omnibox.commander_suggestions_enabled",
            ]
        );

        let mut registry = FakeRegistry::default();
        register_brave_profile_prefs(&mut registry);
        assert_eq!(
            registry.registered,
            vec![
                ("brave.autocomplete_enabled".to_string(), true),
                ("brave.top_site_suggestions_enabled".to_string(), true),
                (
                    "brave.omnibox.history_suggestions_enabled".to_string(),
                    true
                ),
                (
                    "brave.omnibox.bookmark_suggestions_enabled".to_string(),
                    true
                ),
                (
                    "brave.omnibox.commander_suggestions_enabled".to_string(),
                    true
                ),
            ]
        );
    }
}
