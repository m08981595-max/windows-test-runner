/* Copyright (c) 2026 The Brave Authors. All rights reserved.
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this file,
 * You can obtain one at https://mozilla.org/MPL/2.0/. */

//! سلوك مسح نموذج كلمات المرور عند تعطيل المزامنة —
//! ترجمة حرفية إلى Rust من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفات:
//! - `browser/password_manager/android/brave_wipe_model_upon_sync_disabled_behavior.h`
//! - `browser/password_manager/android/brave_wipe_model_upon_sync_disabled_behavior.cc`
//!
//! القرار بفروعه وقصر دائرته وتعليقه حرفيًا: مخزن الحساب
//! يُمسح دائمًا إلا تحت
//! `kBraveAndroidSyncPasswordsInProfileStore`، ومخزن
//! الملف الشخصي لا يُمسح أبدًا.
//!
//! اختبارات أسفل الملف تعكس
//! `brave_wipe_model_upon_sync_disabled_behavior_unittest.cc`
//! بحالاته الأربع بنفس الترتيب والبيانات والتوقعات
//! والتعليقات.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `password_manager::IsAccountStore` و
//!   `syncer::WipeModelUponSyncDisabledBehavior` في
//!   Chromium (ليسا في اللقطة): نوعان رمزيان بأسماء
//!   الأصل وقيمتيه المستدعاتين فقط (`kAlways` و`kNever`)؛
//!   بقية قيم التعداد الأصلي إن وجدت خلف الحد (PWD-14).
//! - `base::FeatureList::IsEnabled` حد في وحدة
//!   [`crate::brave_sync_features`]، وقصر دائرة الأصل
//!   محفوظ: الـfeature لا يُسأل لمخزن الملف الشخصي
//!   (PWD-04).

use crate::brave_sync_features::{FeatureList, K_BRAVE_ANDROID_SYNC_PASSWORDS_IN_PROFILE_STORE};

/// حد `password_manager::IsAccountStore` الرمزي بقيمته
/// المنطقية كما يستعملها هذا الملف واختباره.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct IsAccountStore(pub bool);

impl IsAccountStore {
    /// يقابل `.value()`.
    pub fn value(self) -> bool {
        self.0
    }
}

/// حد `syncer::WipeModelUponSyncDisabledBehavior` الرمزي
/// بقيمتيه المستدعاتين في هذا الملف.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WipeModelUponSyncDisabledBehavior {
    /// يقابل `kAlways`.
    Always,
    /// يقابل `kNever`.
    Never,
}

// The behavior a password store backend for `is_account_store` has to be
// created with on Android, see CreatePasswordStoreBackend.
/// يقابل `brave_password_manager::GetWipeModelUponSyncDisabledBehavior(is_account_store)`.
pub fn get_wipe_model_upon_sync_disabled_behavior(
    is_account_store: IsAccountStore,
    feature_list: &dyn FeatureList,
) -> WipeModelUponSyncDisabledBehavior {
    // Under kBraveAndroidSyncPasswordsInProfileStore the profile store is the
    // synced one and the account store is drained into it by the startup
    // migrator, so account-store credentials have to survive leaving the sync
    // chain. The profile store is never wiped either way.
    let wipe_account_store_upon_sync_disabled = is_account_store.value()
        && !feature_list.is_enabled(K_BRAVE_ANDROID_SYNC_PASSWORDS_IN_PROFILE_STORE);
    if wipe_account_store_upon_sync_disabled {
        WipeModelUponSyncDisabledBehavior::Always
    } else {
        WipeModelUponSyncDisabledBehavior::Never
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::brave_sync_features::BaseFeature;
    use std::cell::Cell;

    const K_ACCOUNT_STORE: IsAccountStore = IsAccountStore(true);
    const K_PROFILE_STORE: IsAccountStore = IsAccountStore(false);

    struct TestCase {
        name: &'static str,
        is_account_store: IsAccountStore,
        feature_enabled: bool,
        expected: WipeModelUponSyncDisabledBehavior,
    }

    /// يقابل `base::test::ScopedFeatureList` بقدر ما يستعمله
    /// اختبار الأصل: `InitWithFeatureState` على
    /// `kBraveAndroidSyncPasswordsInProfileStore`.
    struct ScopedFeatureList {
        feature_enabled: bool,
        is_enabled_calls: Cell<usize>,
    }

    impl ScopedFeatureList {
        fn init_with_feature_state(feature_enabled: bool) -> Self {
            ScopedFeatureList {
                feature_enabled,
                is_enabled_calls: Cell::new(0),
            }
        }
    }

    impl FeatureList for ScopedFeatureList {
        fn is_enabled(&self, feature: BaseFeature) -> bool {
            assert_eq!(feature.symbol, "kBraveAndroidSyncPasswordsInProfileStore");
            self.is_enabled_calls.set(self.is_enabled_calls.get() + 1);
            self.feature_enabled
        }
    }

    /// انعكاس `TEST(BraveWipeModelUponSyncDisabledBehaviorTest,
    /// GetWipeModelUponSyncDisabledBehavior)` بحالاته الأربع
    /// بنفس الترتيب والبيانات والتوقعات.
    #[test]
    fn get_wipe_model_upon_sync_disabled_behavior_cases() {
        // Store          | Feature state | Expected behavior
        // ---------------+---------------+------------------
        // account store  | disabled      | kAlways
        // account store  | enabled       | kNever
        // profile store  | disabled      | kNever
        // profile store  | enabled       | kNever
        let cases = [
            // Without the feature the account store keeps the upstream behavior: its
            // credentials are the synced ones and go away with the sync chain.
            TestCase {
                name: "account store, feature disabled",
                is_account_store: K_ACCOUNT_STORE,
                feature_enabled: false,
                expected: WipeModelUponSyncDisabledBehavior::Always,
            },
            // With the feature the profile store is the synced one, so account-store
            // credentials have to survive leaving the sync chain for the startup
            // migrator to move them.
            TestCase {
                name: "account store, feature enabled",
                is_account_store: K_ACCOUNT_STORE,
                feature_enabled: true,
                expected: WipeModelUponSyncDisabledBehavior::Never,
            },
            // The profile store holds the local credentials and is never wiped,
            // including when it becomes the synced store.
            TestCase {
                name: "profile store, feature disabled",
                is_account_store: K_PROFILE_STORE,
                feature_enabled: false,
                expected: WipeModelUponSyncDisabledBehavior::Never,
            },
            TestCase {
                name: "profile store, feature enabled",
                is_account_store: K_PROFILE_STORE,
                feature_enabled: true,
                expected: WipeModelUponSyncDisabledBehavior::Never,
            },
        ];

        for test_case in &cases {
            let features = ScopedFeatureList::init_with_feature_state(test_case.feature_enabled);
            assert_eq!(
                test_case.expected,
                get_wipe_model_upon_sync_disabled_behavior(test_case.is_account_store, &features),
                "{}",
                test_case.name
            );
            // قصر دائرة الأصل: الـfeature لا يُسأل لمخزن
            // الملف الشخصي (من عندنا توثيقًا للترتيب).
            let expected_calls = if test_case.is_account_store.value() {
                1
            } else {
                0
            };
            assert_eq!(
                features.is_enabled_calls.get(),
                expected_calls,
                "{}",
                test_case.name
            );
        }
    }
}
