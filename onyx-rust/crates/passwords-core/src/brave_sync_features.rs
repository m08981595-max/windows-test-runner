/* Copyright (c) 2020 The Brave Authors. All rights reserved.
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this file,
 * You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Features مزامنة كلمات المرور — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفات:
//! - `components/brave_sync/features.h`
//! - `components/brave_sync/features.cc`
//!
//! المترجم هنا الـfeatureان الخاصان بكلمات المرور ودالة
//! قراءة الثاني، بترتيب الأصل وافتراضييهما وتعليقه حرفيًا.
//! لا اختبار أصلي لهذه الوحدة في اللقطة؛ اختبارات أسفل
//! الملف من عندنا على الافتراضيات والتفويض كما هما.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `kBraveSync` أول تعريفات الملف يخص مكوّن المزامنة
//!   العام ولم يُترجم في هذا المسار (PWD-03).
//! - `base::FeatureList` و`BASE_DECLARE_FEATURE` و
//!   `BASE_FEATURE` (Chromium `base/feature_list.h`، ليست في
//!   اللقطة): القيم الحالية (field trials وتجاوزات سطر
//!   الأوامر) لا تُقرأ هنا؛ المترجم هو التعريفان
//!   وافتراضياهما فقط، والقيمة الحالية تصل عند حد
//!   [`FeatureList`] (PWD-04).
//! - الـfeatureان معرّفان بصيغة `BASE_FEATURE` ذات الوسيطين،
//!   فاسماهما النصيان يولّدهما ماكرو Chromium غير الموجود
//!   في اللقطة؛ لا يُخترعان هنا. المحفوظ هو رمز الأصل في
//!   [`BaseFeature::symbol`] لتمييز الـfeature عند الحد لا
//!   كاسم نصي (PWD-04).

/// تعريف feature بقدر ما يقرأه هذا الملف من `base::Feature`:
/// رمز الأصل وافتراضي التفعيل. الاسم النصي مولّد بالماكرو
/// خارج اللقطة (انظر حد الربط أعلى الملف).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BaseFeature {
    /// رمز الأصل كما في `BASE_FEATURE(...)` حرفيًا.
    pub symbol: &'static str,
    /// `base::FEATURE_ENABLED_BY_DEFAULT` يقابله `true` و
    /// `base::FEATURE_DISABLED_BY_DEFAULT` يقابله `false`.
    pub enabled_by_default: bool,
}

/// حد `base::FeatureList` بقدر ما تستدعيه وحدات هذا الـcrate.
pub trait FeatureList {
    /// يقابل `base::FeatureList::IsEnabled(feature)`.
    fn is_enabled(&self, feature: BaseFeature) -> bool;
}

/// يقابل `kBraveSyncDefaultPasswords` في
/// `brave_sync::features`: `FEATURE_ENABLED_BY_DEFAULT`.
pub const K_BRAVE_SYNC_DEFAULT_PASSWORDS: BaseFeature = BaseFeature {
    symbol: "kBraveSyncDefaultPasswords",
    enabled_by_default: true,
};

// Android only: sync passwords via the profile store (like desktop) instead of
// the account store, migrating existing account-store passwords to the profile
// store on startup. Staged rollout; not cleanly reversible once migrated.
/// يقابل `kBraveAndroidSyncPasswordsInProfileStore` في
/// `brave_sync::features`: `FEATURE_DISABLED_BY_DEFAULT`.
pub const K_BRAVE_ANDROID_SYNC_PASSWORDS_IN_PROFILE_STORE: BaseFeature = BaseFeature {
    symbol: "kBraveAndroidSyncPasswordsInProfileStore",
    enabled_by_default: false,
};

// Lets chromium_src overrides read the flag via a forward declaration, without
// including this header into an upstream target.
/// يقابل `IsBraveAndroidSyncPasswordsInProfileStoreEnabled()`:
/// تفويض مباشر إلى `base::FeatureList::IsEnabled` على
/// `kBraveAndroidSyncPasswordsInProfileStore`.
pub fn is_brave_android_sync_passwords_in_profile_store_enabled(
    feature_list: &dyn FeatureList,
) -> bool {
    feature_list.is_enabled(K_BRAVE_ANDROID_SYNC_PASSWORDS_IN_PROFILE_STORE)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    struct FakeFeatureList {
        enabled: bool,
        last_symbol: Cell<Option<&'static str>>,
    }

    impl FeatureList for FakeFeatureList {
        fn is_enabled(&self, feature: BaseFeature) -> bool {
            self.last_symbol.set(Some(feature.symbol));
            self.enabled
        }
    }

    /// لا اختبار أصلي؛ اختبارنا على افتراضيي الأصل كما هما.
    #[test]
    fn feature_defaults() {
        assert_eq!(
            K_BRAVE_SYNC_DEFAULT_PASSWORDS.symbol,
            "kBraveSyncDefaultPasswords"
        );
        const { assert!(K_BRAVE_SYNC_DEFAULT_PASSWORDS.enabled_by_default) };
        assert_eq!(
            K_BRAVE_ANDROID_SYNC_PASSWORDS_IN_PROFILE_STORE.symbol,
            "kBraveAndroidSyncPasswordsInProfileStore"
        );
        const { assert!(!K_BRAVE_ANDROID_SYNC_PASSWORDS_IN_PROFILE_STORE.enabled_by_default) };
    }

    /// لا اختبار أصلي؛ اختبارنا على أن الدالة تفوّض إلى
    /// `IsEnabled` على الـfeature نفسه وتعيد قيمته كما هي.
    #[test]
    fn is_enabled_delegates_to_feature_list() {
        let on = FakeFeatureList {
            enabled: true,
            last_symbol: Cell::new(None),
        };
        assert!(is_brave_android_sync_passwords_in_profile_store_enabled(
            &on
        ));
        assert_eq!(
            on.last_symbol.get(),
            Some("kBraveAndroidSyncPasswordsInProfileStore")
        );

        let off = FakeFeatureList {
            enabled: false,
            last_symbol: Cell::new(None),
        };
        assert!(!is_brave_android_sync_passwords_in_profile_store_enabled(
            &off
        ));
    }
}
