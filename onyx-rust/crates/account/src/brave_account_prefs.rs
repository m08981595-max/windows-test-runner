/* Copyright (c) 2025 The Brave Authors. All rights reserved.
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this file,
 * You can obtain one at https://mozilla.org/MPL/2.0/. */

//! تسجيل prefs الخاصة بـBrave Account وترحيلها — ترجمة
//! حرفية إلى Rust من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفات:
//! - `components/brave_account/prefs.h`
//! - `components/brave_account/prefs.cc`
//!
//! اختبارات أسفل الملف تعكس
//! `components/brave_account/prefs_unittest.cc` بحالاته
//! الثلاث بنفس الأسماء والبيانات والترتيب.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `PrefRegistrySimple` و`PrefService` و`base::DictValue`
//!   و`ScopedDictPrefUpdate` (Chromium، ليست في اللقطة):
//!   حدود في [`crate::bounds`] بالعمليات المستدعاة فقط؛
//!   التخزين وإشعار المراقبين عند حد الربط.
//! - `CHECK_DEREF(registry)` و`CHECK_DEREF(prefs)` في
//!   الأصل (Chromium `base/check_deref.h`): إيقاف فوري إن
//!   كان المؤشر فارغًا، في كل البناءات. المؤشر الفارغ
//!   مستحيل في الاستدعاءات الأصلية لأن المسجِّل والخدمة
//!   يملكهما المتصفح طوال عمر البروفايل ويمرران دائمًا
//!   صالحين؛ الفرع حارس عقد لا مسار تشغيل. وفق بند 19
//!   يقابله هنا `Option` فارغ يؤدي إلى panic فوري كما
//!   الأصل، باختباري `should_panic`، ولا يمتد الإيقاف
//!   لأي خطأ تشغيل عادي: غياب `kind` نفسه ليس خطأ بل
//!   حالة الترحيل العادية ويعالج كما في الأصل.

use crate::bounds::{DictValue, PrefRegistrySimple, PrefService};
use crate::brave_account_pref_names::{keys, state_kinds, K_BRAVE_ACCOUNT_STATE};

/// يقابل `RegisterPrefs(PrefRegistrySimple* registry)`.
/// `None` يقابل مؤشرًا فارغًا يوقفه `CHECK_DEREF` فورًا
/// (بند 19، انظر رأس الملف).
pub fn register_prefs(registry: Option<&mut dyn PrefRegistrySimple>) {
    // Registered unconditionally, rather than gated on IsBraveAccountEnabled(),
    // so MigrateObsoleteProfilePrefs() can reach it for every profile. This
    // includes profiles whose state dict was written while the feature was
    // enabled, but is now read while the feature is disabled. Keeping the pref
    // registered lets us heal the dict before the feature is re-enabled. See
    // MigrateObsoleteProfilePrefs().
    let registry = registry.expect("CHECK_DEREF(registry): registry must not be null");
    registry.register_dictionary_pref(
        K_BRAVE_ACCOUNT_STATE,
        DictValue::new().set(keys::K_KIND, state_kinds::K_LOGGED_OUT),
    );
}

/// يقابل `MigrateObsoleteProfilePrefs(PrefService* prefs)`.
/// `None` يقابل مؤشرًا فارغًا يوقفه `CHECK_DEREF` فورًا
/// (بند 19، انظر رأس الملف).
pub fn migrate_obsolete_profile_prefs(prefs: Option<&mut dyn PrefService>) {
    // Added 2026-06: kBraveAccountState used to be registered as an empty dict,
    // with an absent `kind` treated as logged-out. It now always carries a
    // `kind`. Stamp it onto pre-existing dicts so the invariant holds for
    // profiles that wrote the pref before the default existed.
    //
    // Runs unconditionally, matching RegisterPrefs(): a dict persisted while the
    // feature was enabled survives on disk after the feature is disabled, and
    // must be healed while disabled so it cannot resurface kind-less on
    // re-enable.
    let prefs = prefs.expect("CHECK_DEREF(prefs): prefs must not be null");
    if prefs
        .get_dict(K_BRAVE_ACCOUNT_STATE)
        .find_string(keys::K_KIND)
        .is_none()
    {
        prefs
            .scoped_dict_pref_update(K_BRAVE_ACCOUNT_STATE)
            .set_in_place(keys::K_KIND, state_kinds::K_LOGGED_OUT);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bounds::TestingPrefServiceSimple;

    struct MigrateObsoleteProfilePrefsTestCase {
        test_name: &'static str,
        // The dict to seed before migrating, or None to leave the registered
        // default ({ "kind": "logged-out" }) in place.
        seed: Option<DictValue>,
        // The `kind` expected after migrating.
        expected_kind: &'static str,
    }

    // A profile that wrote the pref before the default existed has an empty dict
    // (no `kind`). The migration stamps { "kind": "logged-out" } onto it.
    fn stamps_kind_onto_legacy_empty_dict() -> MigrateObsoleteProfilePrefsTestCase {
        MigrateObsoleteProfilePrefsTestCase {
            test_name: "stamps_kind_onto_legacy_empty_dict",
            seed: Some(DictValue::new()),
            expected_kind: state_kinds::K_LOGGED_OUT,
        }
    }

    // An already-valid state (here, logged-in) must be left untouched.
    fn leaves_existing_kind_untouched() -> MigrateObsoleteProfilePrefsTestCase {
        MigrateObsoleteProfilePrefsTestCase {
            test_name: "leaves_existing_kind_untouched",
            seed: Some(DictValue::new().set(keys::K_KIND, state_kinds::K_LOGGED_IN)),
            expected_kind: state_kinds::K_LOGGED_IN,
        }
    }

    // A freshly-registered pref already carries the default `kind`; the migration
    // is a no-op.
    fn no_op_on_default_dict() -> MigrateObsoleteProfilePrefsTestCase {
        MigrateObsoleteProfilePrefsTestCase {
            test_name: "no_op_on_default_dict",
            seed: None,
            expected_kind: state_kinds::K_LOGGED_OUT,
        }
    }

    /// انعكاس `TEST_P(BraveAccountPrefsMigrationTest,
    /// MigrateObsoleteProfilePrefs)` بحالاته الثلاث بنفس
    /// الأسماء والبيانات وترتيب `INSTANTIATE_TEST_SUITE_P`.
    #[test]
    fn migrate_obsolete_profile_prefs_reflects_original_cases() {
        let cases = [
            stamps_kind_onto_legacy_empty_dict(),
            leaves_existing_kind_untouched(),
            no_op_on_default_dict(),
        ];

        for test_case in cases {
            let mut pref_service = TestingPrefServiceSimple::new();
            register_prefs(Some(&mut pref_service));

            if let Some(seed) = test_case.seed {
                pref_service.set_dict(K_BRAVE_ACCOUNT_STATE, seed);
            }

            migrate_obsolete_profile_prefs(Some(&mut pref_service));

            let kind = pref_service
                .get_dict(K_BRAVE_ACCOUNT_STATE)
                .find_string(keys::K_KIND);
            assert!(kind.is_some(), "{}", test_case.test_name);
            assert_eq!(
                kind.expect("asserted above"),
                test_case.expected_kind,
                "{}",
                test_case.test_name
            );
        }
    }

    /// مراجعة مستقلة: فرعان بسلوك الأصل حرفيًا لا يغطيهما
    /// اختبار الأصل — الافتراضي المسجل هو
    /// `{ "kind": "logged-out" }` بالضبط، و`kind` غير
    /// النصي يعيد `FindString` له فارغًا فيُختم
    /// `logged-out` فوقه مع بقاء بقية مفاتيح القاموس
    /// (`ScopedDictPrefUpdate` يعدّل القاموس القائم).
    #[test]
    fn register_default_and_non_string_kind_branches() {
        let mut pref_service = TestingPrefServiceSimple::new();
        register_prefs(Some(&mut pref_service));
        assert_eq!(
            pref_service.get_dict(K_BRAVE_ACCOUNT_STATE),
            &DictValue::new().set(keys::K_KIND, state_kinds::K_LOGGED_OUT)
        );

        pref_service.set_dict(
            K_BRAVE_ACCOUNT_STATE,
            DictValue::new()
                .set(keys::K_KIND, true)
                .set(keys::K_EMAIL, "user@example.com"),
        );
        migrate_obsolete_profile_prefs(Some(&mut pref_service));
        assert_eq!(
            pref_service.get_dict(K_BRAVE_ACCOUNT_STATE),
            &DictValue::new()
                .set(keys::K_KIND, state_kinds::K_LOGGED_OUT)
                .set(keys::K_EMAIL, "user@example.com")
        );
    }

    /// بند 19: `CHECK_DEREF(registry)` إيقاف فوري عند
    /// المؤشر الفارغ، وهو مستحيل في الاستدعاءات الأصلية
    /// (انظر رأس الملف).
    #[test]
    #[should_panic(expected = "CHECK_DEREF(registry)")]
    fn register_prefs_null_registry_stops_immediately() {
        register_prefs(None);
    }

    /// بند 19: `CHECK_DEREF(prefs)` إيقاف فوري عند
    /// المؤشر الفارغ، وهو مستحيل في الاستدعاءات الأصلية
    /// (انظر رأس الملف).
    #[test]
    #[should_panic(expected = "CHECK_DEREF(prefs)")]
    fn migrate_null_prefs_stops_immediately() {
        migrate_obsolete_profile_prefs(None);
    }
}
