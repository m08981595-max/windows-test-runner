/* Copyright (c) 2026 The Brave Authors. All rights reserved.
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this file,
 * You can obtain one at https://mozilla.org/MPL/2.0/. */

//! أدوات Playlist في طبقة المتصفح الأساسية — ترجمة حرفية
//! إلى Rust من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفات:
//! - `components/playlist/core/browser/utils.h`
//! - `components/playlist/core/browser/utils.cc`
//!
//! اختبارات أسفل الملف تعكس
//! `core/browser/utils_unittest.cc` بحالاته الخمس
//! (`DisallowedWhenFeatureOff` و
//! `AllowedByDefaultWithFeatureOn` و
//! `UserPrefOffKeepsPlaylistAllowed` و
//! `ManagedPrefForcedOffDisallows` و
//! `ManagedPrefForcedOnKeepsAllowed`) بنفس الترتيب
//! والإعداد: تسجيل `kPlaylistEnabledPref` بافتراضي `true`
//! كما منشئ `PlaylistUtilsTest`، و`ScopedFeatureList`
//! بتفعيل/تعطيل `features::kPlaylist`، و`SetUserPref` و
//! `SetManagedPref` بقيمهما.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `PrefService` (Chromium `components/prefs/
//!   pref_service.h`، ليست في اللقطة): حد [`PrefService`]
//!   بالعمليتين المستدعاتين فقط (`IsManagedPreference` و
//!   `GetBoolean`) بأسماء الأصل. `DCHECK(prefs)` في
//!   `IsPlaylistAllowed` وحدها (لا في `IsDisabledByPolicy`)
//!   لا مقابل له؛ المرجع هنا غير فارغ بالنوع، و`DCHECK`
//!   يقابله `debug_assert!` حيث يوجد فرع قابل للفحص
//!   (SPEC-AR.md بند 19) ولا يوجد هنا.
//! - `base::FeatureList::IsEnabled(features::kPlaylist)`
//!   (Chromium `base/feature_list.h`، ليست في اللقطة): حد
//!   [`FeatureList`] بعملية `IsEnabled` على تعريف
//!   [`crate::features::BaseFeature`]؛ القيمة الحالية
//!   (field trials وتجاوزات سطر الأوامر) خلف الحد، وترتيب
//!   التقييم في الأصل قصير الدائرة: الـfeature أولًا ولا
//!   يُقرأ الـpref إلا إن كان مفعّلًا، وهو محفوظ هنا.
//! - `static_assert(BUILDFLAG(ENABLE_PLAYLIST))` في
//!   `utils.h`: شرطه في وحدة [`crate::buildflags`]، وفرضه
//!   وقت البناء عند حد الربط.

use crate::features::{k_playlist, BaseFeature, Platform};
use crate::pref_names::K_PLAYLIST_ENABLED_PREF;

/// حد `PrefService` بقدر ما يستدعيه هذا الملف.
pub trait PrefService {
    /// يقابل `IsManagedPreference(path)`.
    fn is_managed_preference(&self, path: &str) -> bool;
    /// يقابل `GetBoolean(path)`.
    fn get_boolean(&self, path: &str) -> bool;
}

/// حد `base::FeatureList` بقدر ما يستدعيه هذا الملف.
pub trait FeatureList {
    /// يقابل `base::FeatureList::IsEnabled(feature)`.
    fn is_enabled(&self, feature: BaseFeature) -> bool;
}

/// يقابل `IsDisabledByPolicy` في النطاق المجهول بفروعها
/// وترتيبها حرفيًا: قصر الدائرة في الأصل فلا يُقرأ
/// `GetBoolean` إلا إن كان الـpref مُدارًا.
fn is_disabled_by_policy(prefs: &dyn PrefService) -> bool {
    prefs.is_managed_preference(K_PLAYLIST_ENABLED_PREF)
        && !prefs.get_boolean(K_PLAYLIST_ENABLED_PREF)
}

/// Returns true when the Playlist feature flag is enabled and the feature has
/// not been disabled by administrator policy (BravePlaylistEnabled managed and
/// forced off). A user toggling the pref off via settings does not count as
/// "disabled by policy" -- UI remains reachable so the user can flip it back.
///
/// يقابل `IsPlaylistAllowed(PrefService* prefs)`؛ منصة
/// البناء مدخل لأن تعريف `kPlaylist` شرطي عليها في الأصل
/// (انظر وحدة [`crate::features`])، و`DCHECK(prefs)` بلا
/// مقابل لأن المرجع غير فارغ بالنوع.
pub fn is_playlist_allowed(
    prefs: &dyn PrefService,
    feature_list: &dyn FeatureList,
    platform: Platform,
) -> bool {
    feature_list.is_enabled(k_playlist(platform)) && !is_disabled_by_policy(prefs)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    /// يقابل `TestingPrefServiceSimple` بقدر ما يستعمله
    /// اختبار الأصل: تسجيل boolean بافتراضي، وقيمة مستخدم
    /// (`SetUserPref`)، وقيمة مُدارة (`SetManagedPref`)
    /// تسبق قيمة المستخدم في `GetBoolean` وتجعل
    /// `IsManagedPreference` صادقة.
    #[derive(Default)]
    struct TestingPrefServiceSimple {
        registered_default: Option<bool>,
        user_pref: Option<bool>,
        managed_pref: Option<bool>,
        get_boolean_calls: Cell<usize>,
    }

    impl TestingPrefServiceSimple {
        /// يقابل منشئ `PlaylistUtilsTest`:
        /// `RegisterBooleanPref(kPlaylistEnabledPref, true)`.
        fn new() -> Self {
            TestingPrefServiceSimple {
                registered_default: Some(true),
                ..Default::default()
            }
        }

        fn set_user_pref(&mut self, value: bool) {
            self.user_pref = Some(value);
        }

        fn set_managed_pref(&mut self, value: bool) {
            self.managed_pref = Some(value);
        }
    }

    impl PrefService for TestingPrefServiceSimple {
        fn is_managed_preference(&self, path: &str) -> bool {
            assert_eq!(path, K_PLAYLIST_ENABLED_PREF);
            self.managed_pref.is_some()
        }

        fn get_boolean(&self, path: &str) -> bool {
            assert_eq!(path, K_PLAYLIST_ENABLED_PREF);
            self.get_boolean_calls.set(self.get_boolean_calls.get() + 1);
            self.managed_pref
                .or(self.user_pref)
                .or(self.registered_default)
                .expect("pref registered in fixture")
        }
    }

    /// يقابل `base::test::ScopedFeatureList` بقدر ما يستعمله
    /// اختبار الأصل: `InitAndEnableFeature` و
    /// `InitAndDisableFeature` على `features::kPlaylist`.
    struct ScopedFeatureList {
        playlist_enabled: bool,
    }

    impl ScopedFeatureList {
        fn init_and_enable_feature() -> Self {
            ScopedFeatureList {
                playlist_enabled: true,
            }
        }

        fn init_and_disable_feature() -> Self {
            ScopedFeatureList {
                playlist_enabled: false,
            }
        }
    }

    impl FeatureList for ScopedFeatureList {
        fn is_enabled(&self, feature: BaseFeature) -> bool {
            assert_eq!(feature.symbol, "kPlaylist");
            self.playlist_enabled
        }
    }

    /// انعكاس `TEST_F(PlaylistUtilsTest,
    /// DisallowedWhenFeatureOff)`.
    #[test]
    fn disallowed_when_feature_off() {
        let feature_list = ScopedFeatureList::init_and_disable_feature();
        let prefs = TestingPrefServiceSimple::new();
        assert!(!is_playlist_allowed(&prefs, &feature_list, Platform::Other));
        // قصر الدائرة في الأصل: الـpref لا يُقرأ والـfeature
        // معطّل (من عندنا توثيقًا للترتيب).
        assert_eq!(prefs.get_boolean_calls.get(), 0);
    }

    /// انعكاس `TEST_F(PlaylistUtilsTest,
    /// AllowedByDefaultWithFeatureOn)`.
    #[test]
    fn allowed_by_default_with_feature_on() {
        let feature_list = ScopedFeatureList::init_and_enable_feature();
        let prefs = TestingPrefServiceSimple::new();
        assert!(is_playlist_allowed(&prefs, &feature_list, Platform::Other));
    }

    /// انعكاس `TEST_F(PlaylistUtilsTest,
    /// UserPrefOffKeepsPlaylistAllowed)`.
    #[test]
    fn user_pref_off_keeps_playlist_allowed() {
        let feature_list = ScopedFeatureList::init_and_enable_feature();
        let mut prefs = TestingPrefServiceSimple::new();
        // A user turning the pref off from settings is not a policy-managed
        // state: the UI must remain reachable so the user can flip the pref
        // back.
        prefs.set_user_pref(false);
        assert!(is_playlist_allowed(&prefs, &feature_list, Platform::Other));
        // غير مُدار فقصر الدائرة لا يقرأ القيمة أصلًا.
        assert_eq!(prefs.get_boolean_calls.get(), 0);
    }

    /// انعكاس `TEST_F(PlaylistUtilsTest,
    /// ManagedPrefForcedOffDisallows)`.
    #[test]
    fn managed_pref_forced_off_disallows() {
        let feature_list = ScopedFeatureList::init_and_enable_feature();
        let mut prefs = TestingPrefServiceSimple::new();
        prefs.set_managed_pref(false);
        assert!(!is_playlist_allowed(&prefs, &feature_list, Platform::Other));
    }

    /// انعكاس `TEST_F(PlaylistUtilsTest,
    /// ManagedPrefForcedOnKeepsAllowed)`.
    #[test]
    fn managed_pref_forced_on_keeps_allowed() {
        let feature_list = ScopedFeatureList::init_and_enable_feature();
        let mut prefs = TestingPrefServiceSimple::new();
        prefs.set_managed_pref(true);
        assert!(is_playlist_allowed(&prefs, &feature_list, Platform::Other));
    }
}
