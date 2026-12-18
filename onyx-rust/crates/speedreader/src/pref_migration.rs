/* Copyright (c) 2025 The Brave Authors. All rights reserved.
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! ترحيل prefs قديمة خاصة بـSpeedreader — ترجمة حرفية إلى
//! Rust من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفات:
//! - `components/speedreader/speedreader_pref_migration.h`
//! - `components/speedreader/speedreader_pref_migration.cc`
//!
//! لا اختبار أصلي لهذه الوحدة في اللقطة؛ اختبارات أسفل الملف
//! من عندنا على فرعيها وترتيب عملياتها.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `PrefService` و`PrefRegistrySimple` (Chromium
//!   `components/prefs/`، ليست في اللقطة): واجهتا trait
//!   بأسماء الأصل والعمليات التي يستدعيها هذا الملف فقط، بلا
//!   تنفيذ إنتاجي حتى يقوم الربط؛ التخزين والسياسات والمراقبة
//!   خلف الحد.

use crate::pref_names::{
    K_SPEEDREADER_ALLOWED_FOR_ALL_READABLE_SITES, K_SPEEDREADER_PREF_ENABLED_DEPRECATED,
};

/// حد `PrefRegistrySimple` بقدر ما يستدعيه هذا الملف:
/// `RegisterBooleanPref`.
pub trait PrefRegistrySimple {
    /// يقابل `registry->RegisterBooleanPref(name, default)`.
    fn register_boolean_pref(&mut self, name: &str, default_value: bool);
}

/// حد `PrefService` بقدر ما يستدعيه هذا الملف.
pub trait PrefService {
    /// يقابل `prefs->HasPrefPath(name)`.
    fn has_pref_path(&self, name: &str) -> bool;
    /// يقابل `prefs->GetBoolean(name)`.
    fn get_boolean(&self, name: &str) -> bool;
    /// يقابل `prefs->SetBoolean(name, value)`.
    fn set_boolean(&mut self, name: &str, value: bool);
    /// يقابل `prefs->ClearPref(name)`.
    fn clear_pref(&mut self, name: &str);
}

/// يقابل `RegisterProfilePrefsForMigration` حرفيًا.
pub fn register_profile_prefs_for_migration(registry: &mut dyn PrefRegistrySimple) {
    // Legacy preference - keep for migration purposes only
    registry.register_boolean_pref(K_SPEEDREADER_PREF_ENABLED_DEPRECATED, false);
}

/// يقابل `MigrateObsoleteProfilePrefs` بفرعه وترتيبه حرفيًا.
pub fn migrate_obsolete_profile_prefs(prefs: &mut dyn PrefService) {
    // Check if the deprecated pref has been explicitly set by a user
    if prefs.has_pref_path(K_SPEEDREADER_PREF_ENABLED_DEPRECATED) {
        let old_value = prefs.get_boolean(K_SPEEDREADER_PREF_ENABLED_DEPRECATED);

        // The old "enabled" pref controlled whether speedreader was enabled
        // for all sites. Migrate only the all-sites preference - let the
        // feature toggle use its default value (enabled).
        prefs.set_boolean(K_SPEEDREADER_ALLOWED_FOR_ALL_READABLE_SITES, old_value);

        // Clear the deprecated preference
        prefs.clear_pref(K_SPEEDREADER_PREF_ENABLED_DEPRECATED);
    }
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

    #[derive(Default)]
    struct FakePrefs {
        has_path: bool,
        value: bool,
        log: Vec<String>,
    }

    impl PrefService for FakePrefs {
        fn has_pref_path(&self, name: &str) -> bool {
            assert_eq!(name, "brave.speedreader.enabled");
            self.has_path
        }
        fn get_boolean(&self, name: &str) -> bool {
            assert_eq!(name, "brave.speedreader.enabled");
            self.value
        }
        fn set_boolean(&mut self, name: &str, value: bool) {
            self.log.push(format!("set:{name}={value}"));
        }
        fn clear_pref(&mut self, name: &str) {
            self.log.push(format!("clear:{name}"));
        }
    }

    /// لا اختبار أصلي؛ اختباراتنا على فرعي الأصل.
    #[test]
    fn registers_legacy_pref_with_false_default() {
        let mut registry = FakeRegistry::default();
        register_profile_prefs_for_migration(&mut registry);
        assert_eq!(
            registry.registered,
            vec![("brave.speedreader.enabled".to_string(), false)]
        );
    }

    #[test]
    fn migrates_only_when_explicitly_set() {
        // مضبوط صراحة بقيمة true: يُنقل ثم يُمسح، بهذا الترتيب.
        let mut prefs = FakePrefs {
            has_path: true,
            value: true,
            log: Vec::new(),
        };
        migrate_obsolete_profile_prefs(&mut prefs);
        assert_eq!(
            prefs.log,
            vec![
                "set:brave.speedreader.enabled_for_all_sites=true".to_string(),
                "clear:brave.speedreader.enabled".to_string(),
            ]
        );

        // مضبوط صراحة بقيمة false: يُنقل false أيضًا (الفحص
        // على الوجود لا على القيمة).
        let mut prefs = FakePrefs {
            has_path: true,
            value: false,
            log: Vec::new(),
        };
        migrate_obsolete_profile_prefs(&mut prefs);
        assert_eq!(
            prefs.log,
            vec![
                "set:brave.speedreader.enabled_for_all_sites=false".to_string(),
                "clear:brave.speedreader.enabled".to_string(),
            ]
        );

        // غير مضبوط: لا عملية إطلاقًا.
        let mut prefs = FakePrefs::default();
        migrate_obsolete_profile_prefs(&mut prefs);
        assert!(prefs.log.is_empty());
    }
}
