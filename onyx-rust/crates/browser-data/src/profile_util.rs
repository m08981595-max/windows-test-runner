// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! أدوات الملف الشخصي — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1):
//! - `browser/profiles/profile_util.{h,cc}` (حقوق 2019):
//!   الدالتان المنفذتان بفروعهما.
//! - اسم الـpref من `chromium_src/components/
//!   search_engines/search_engines_pref_names.h` وقيمتا
//!   الإصدار من `components/search_engines/
//!   brave_prepopulated_engines.h` (مترجمتان أيضًا في
//!   crate البحث؛ هنا موضع استعمالهما).
//!
//! إعلان `MigrateFingerprintingSettings` في الترويسة بلا
//! تعريف في `.cc` (ترحيل البصمة الفعلي في
//! `BravePrefProvider`) فلا دالة مخترعة له (عيب في
//! الوثيقة). اسم pref وضع الكوكيز وقيمته الرقمية عند
//! Chromium فالوضع رمزي هنا. اختبارات الأصل الأربعة
//! (`profile_util_unittest.cc`) منعكسة.

/// يقابل `prefs::kBraveDefaultSearchVersion`.
pub const K_BRAVE_DEFAULT_SEARCH_VERSION: &str = "brave.search.default_version";

/// يقابل `TemplateURLPrepopulateData::kBraveCurrentDataVersion`.
pub const K_BRAVE_CURRENT_DATA_VERSION: i32 = 35;

/// يقابل `TemplateURLPrepopulateData::
/// kBraveFirstTrackedDataVersion`.
pub const K_BRAVE_FIRST_TRACKED_DATA_VERSION: i32 = 6;

/// يقابل `content_settings::CookieControlsMode` رمزيًا؛
/// قيمه الرقمية عند Chromium.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CookieControlsMode {
    /// يقابل `CookieControlsMode::kBlockThirdParty`.
    BlockThirdParty,
}

/// حد ربط `PrefService` بقدر ما تستعمله الدالتان.
pub trait ProfilePrefs {
    /// يقابل `FindPreference(name)` ثم `HasUserSetting()`.
    /// عقد حد الربط (بند 20): الأصل (`profile_util.cc:21-22`)
    /// يفك مؤشر الـpref بلا فحص null وبلا CHECK، فغيابه
    /// UB/انهيار موضعي لا إيقاف CHECK موثق، والتسجيل
    /// يجعله مستحيلًا عمليًا. لذا يعيد حد الربط `bool`
    /// غير اختياري (ضمان التسجيل بالنوع) فلا expect ولا
    /// abort مخترع في المستدعي.
    fn find_preference_has_user_setting(&self, name: &str) -> bool;
    /// يقابل `GetInteger(name)`.
    fn get_integer(&self, name: &str) -> i32;
    /// يقابل `SetInteger(name, value)`.
    fn set_integer(&mut self, name: &str, value: i32);
    /// يقابل `SetDefaultPrefValue(kCookieControlsMode,
    /// Value(int(mode)))`.
    fn set_default_cookie_controls_mode(&mut self, mode: CookieControlsMode);
}

/// Used for capturing the value of kBraveCurrentDataVersion
/// so that the default search engine for that version can
/// be determined. New profiles will get locked into newer
/// versions when created. Existing profiles missing this
/// value are backfilled to the first version introduced.
///
/// يقابل `brave::SetDefaultSearchVersion(profile,
/// is_new_profile)`.
pub fn set_default_search_version(prefs: &mut dyn ProfilePrefs, is_new_profile: bool) {
    // الأصل (`profile_util.cc:21-22`):
    // `pref_default_search_version->HasUserSetting()` بلا
    // فحص null وبلا CHECK؛ عقد الـbool غير الاختياري
    // موثق على `ProfilePrefs` (بند 20).
    let has_user_setting = prefs.find_preference_has_user_setting(K_BRAVE_DEFAULT_SEARCH_VERSION);
    if !has_user_setting {
        prefs.set_integer(
            K_BRAVE_DEFAULT_SEARCH_VERSION,
            if is_new_profile {
                K_BRAVE_CURRENT_DATA_VERSION
            } else {
                K_BRAVE_FIRST_TRACKED_DATA_VERSION
            },
        );
    }
}

/// Sets the default value for Cookie Controls Mode to
/// 'Block Third Party' instead of 'Block Third Party in
/// Incognito'
///
/// يقابل `brave::SetDefaultThirdPartyCookieBlockValue(profile)`.
pub fn set_default_third_party_cookie_block_value(prefs: &mut dyn ProfilePrefs) {
    prefs.set_default_cookie_controls_mode(CookieControlsMode::BlockThirdParty);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[derive(Default)]
    struct FakePrefs {
        integers: HashMap<String, i32>,
        cookie_default: Option<CookieControlsMode>,
    }

    impl ProfilePrefs for FakePrefs {
        fn find_preference_has_user_setting(&self, name: &str) -> bool {
            self.integers.contains_key(name)
        }
        fn get_integer(&self, name: &str) -> i32 {
            self.integers.get(name).copied().unwrap_or_default()
        }
        fn set_integer(&mut self, name: &str, value: i32) {
            self.integers.insert(name.to_string(), value);
        }
        fn set_default_cookie_controls_mode(&mut self, mode: CookieControlsMode) {
            self.cookie_default = Some(mode);
        }
    }

    // انعكاس BraveProfileUtilTest.
    // SetDefaultSearchVersionExistingProfileNoEntryYet.
    #[test]
    fn set_default_search_version_existing_profile_no_entry_yet() {
        let mut prefs = FakePrefs::default();
        assert!(!prefs.find_preference_has_user_setting(K_BRAVE_DEFAULT_SEARCH_VERSION));
        set_default_search_version(&mut prefs, false);
        assert_eq!(
            prefs.get_integer(K_BRAVE_DEFAULT_SEARCH_VERSION),
            K_BRAVE_FIRST_TRACKED_DATA_VERSION
        );
    }

    // انعكاس BraveProfileUtilTest.
    // SetDefaultSearchVersionNewProfileNoEntryYet.
    #[test]
    fn set_default_search_version_new_profile_no_entry_yet() {
        let mut prefs = FakePrefs::default();
        assert!(!prefs.find_preference_has_user_setting(K_BRAVE_DEFAULT_SEARCH_VERSION));
        set_default_search_version(&mut prefs, true);
        assert_eq!(
            prefs.get_integer(K_BRAVE_DEFAULT_SEARCH_VERSION),
            K_BRAVE_CURRENT_DATA_VERSION
        );
    }

    // انعكاس BraveProfileUtilTest.
    // SetDefaultSearchVersionExistingProfileHasEntryKeepsValue.
    #[test]
    fn set_default_search_version_existing_profile_has_entry_keeps_value() {
        let mut prefs = FakePrefs::default();
        prefs.set_integer(K_BRAVE_DEFAULT_SEARCH_VERSION, 1);
        assert!(prefs.find_preference_has_user_setting(K_BRAVE_DEFAULT_SEARCH_VERSION));
        set_default_search_version(&mut prefs, false);
        assert_eq!(prefs.get_integer(K_BRAVE_DEFAULT_SEARCH_VERSION), 1);
    }

    // انعكاس BraveProfileUtilTest.
    // SetDefaultSearchVersionNewProfileHasEntryKeepsValue
    // (anomaly case; new profile won't ever have a hard set
    // value).
    #[test]
    fn set_default_search_version_new_profile_has_entry_keeps_value() {
        let mut prefs = FakePrefs::default();
        prefs.set_integer(K_BRAVE_DEFAULT_SEARCH_VERSION, 1);
        assert!(prefs.find_preference_has_user_setting(K_BRAVE_DEFAULT_SEARCH_VERSION));
        set_default_search_version(&mut prefs, true);
        assert_eq!(prefs.get_integer(K_BRAVE_DEFAULT_SEARCH_VERSION), 1);
    }

    #[test]
    fn cookie_block_default_is_block_third_party() {
        let mut prefs = FakePrefs::default();
        set_default_third_party_cookie_block_value(&mut prefs);
        assert_eq!(
            prefs.cookie_default,
            Some(CookieControlsMode::BlockThirdParty)
        );
        assert_eq!(
            K_BRAVE_DEFAULT_SEARCH_VERSION,
            "brave.search.default_version"
        );
    }
}
