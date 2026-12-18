//! أسماء prefs خاصة بـTalk — ترجمة حرفية إلى Rust من brave-core
//! (MPL 2.0)، commit `94b90e57081f23ad4fed2e803cd5f06a5708a85b`
//! (1.104.1)، الملف: `components/brave_talk/pref_names.h` كاملًا
//! (الثابتان بترتيب الأصل وقيمهما حرفيًا، وnamespace
//! `brave_talk::prefs` يقابله هذا الموديول)، وافتراضيات
//! التسجيل من `browser/brave_profile_prefs.cc` (داخل
//! `#if BUILDFLAG(ENABLE_BRAVE_TALK)`).
//!
//! حارس التضمين في الأصل: `static_assert(BUILDFLAG(
//! ENABLE_BRAVE_TALK), "brave_talk/pref_names.h should not be
//! included when ENABLE_BRAVE_TALK is false")` — مقابله فحص
//! ثابت وقت الترجمة في [`crate::buildflags`].
//!
//! لا اختبار أصلي لأسماء الـprefs نفسها؛ اختبار
//! `browser/policy/brave_talk_policy_unittest.cc` يختبر سلوك
//! pref السياسة عبر PrefService، ومقابله في
//! [`crate::talk_decisions`]. اختبارات أسفل الملف من عندنا.

/// `brave_talk::prefs::kNewTabPageShowBraveTalk` في الأصل.
/// لاحظ أن قيمة الـpref تحمل `show_together` لا `show_talk`؛
/// محفوظة حرفيًا كما في الأصل بلا «تصحيح».
pub const K_NEW_TAB_PAGE_SHOW_BRAVE_TALK: &str = "brave.new_tab_page.show_together";

/// `brave_talk::prefs::kDisabledByPolicy` في الأصل.
pub const K_DISABLED_BY_POLICY: &str = "brave.talk.disabled_by_policy";

/// افتراضي تسجيل `kNewTabPageShowBraveTalk`: `true`
/// (`browser/brave_profile_prefs.cc`:
/// `RegisterBooleanPref(..., true)`).
pub const K_NEW_TAB_PAGE_SHOW_BRAVE_TALK_DEFAULT: bool = true;

/// افتراضي تسجيل `kDisabledByPolicy`: `false`
/// (`browser/brave_profile_prefs.cc`:
/// `RegisterBooleanPref(..., false)`؛ ويؤكده تسجيل الاختبار في
/// `browser/policy/brave_talk_policy_unittest.cc` و
/// `components/sidebar/browser/sidebar_service_unittest.cc`،
/// وتسجيل iOS في `ios/browser/shared/prefs/browser_prefs_impl.mm`
/// — iOS خارج نطاق هذا الـcrate، ذُكر للتحقق فقط).
pub const K_DISABLED_BY_POLICY_DEFAULT: bool = false;

/// حد طبقة Chromium: `PrefRegistrySimple` بأسماء الأصل
/// (`RegisterBooleanPref`). التنفيذ في طبقة Chromium تحت كما
/// هو (بند 14) ولم يُترجم هنا.
pub trait PrefRegistrySimple {
    fn register_boolean_pref(&mut self, path: &str, default_value: bool);
}

/// حد طبقة Chromium: `PrefService` بأسماء الأصل (`GetBoolean`،
/// `SetBoolean`، `IsManagedPreference`، `FindPreference`).
/// التنفيذ في طبقة Chromium تحت كما هو (بند 14).
pub trait PrefService {
    fn get_boolean(&self, path: &str) -> bool;
    fn set_boolean(&mut self, path: &str, value: bool);
    fn is_managed_preference(&self, path: &str) -> bool;
    fn find_preference(&self, path: &str) -> bool;
}

/// تسجيل prefَّي Talk بترتيب الأصل وافتراضييه، من مقطع
/// `#if BUILDFLAG(ENABLE_BRAVE_TALK)` في
/// `browser/brave_profile_prefs.cc`. البوابة مدخل صريح لأن
/// `#if` الأصل يستبعد التسجيل كله حين Talk غير مدمج؛ عندها
/// لا يُسجَّل شيء (كما في الأصل حرفيًا).
pub fn register_profile_prefs(registry: &mut impl PrefRegistrySimple, enable_brave_talk: bool) {
    if enable_brave_talk {
        registry.register_boolean_pref(
            K_NEW_TAB_PAGE_SHOW_BRAVE_TALK,
            K_NEW_TAB_PAGE_SHOW_BRAVE_TALK_DEFAULT,
        );
        registry.register_boolean_pref(K_DISABLED_BY_POLICY, K_DISABLED_BY_POLICY_DEFAULT);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct RecordingRegistry {
        registered: Vec<(&'static str, bool)>,
    }

    impl PrefRegistrySimple for RecordingRegistry {
        fn register_boolean_pref(&mut self, path: &str, default_value: bool) {
            // الثوابت الممررة هنا 'static؛ التسجيل للاختبار فقط.
            let path: &'static str = match path {
                p if p == K_NEW_TAB_PAGE_SHOW_BRAVE_TALK => K_NEW_TAB_PAGE_SHOW_BRAVE_TALK,
                p if p == K_DISABLED_BY_POLICY => K_DISABLED_BY_POLICY,
                _ => panic!("unexpected pref path in test registry"),
            };
            self.registered.push((path, default_value));
        }
    }

    /// لا اختبار أصلي؛ القيمتان بترتيب الأصل.
    #[test]
    fn pref_names_in_original_order() {
        assert_eq!(
            [K_NEW_TAB_PAGE_SHOW_BRAVE_TALK, K_DISABLED_BY_POLICY],
            [
                "brave.new_tab_page.show_together",
                "brave.talk.disabled_by_policy"
            ]
        );
    }

    #[test]
    fn register_profile_prefs_when_enabled() {
        let mut registry = RecordingRegistry::default();
        register_profile_prefs(&mut registry, true);
        assert_eq!(
            registry.registered,
            vec![
                ("brave.new_tab_page.show_together", true),
                ("brave.talk.disabled_by_policy", false),
            ]
        );
    }

    /// فرع `#if` المستبعد: لا تسجيل إطلاقًا.
    #[test]
    fn register_profile_prefs_when_not_compiled_in() {
        let mut registry = RecordingRegistry::default();
        register_profile_prefs(&mut registry, false);
        assert!(registry.registered.is_empty());
    }
}

// Copyright (c) 2025 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.
