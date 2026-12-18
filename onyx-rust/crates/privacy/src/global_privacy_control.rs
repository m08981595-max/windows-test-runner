// Copyright (c) 2025 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! Global Privacy Control — ترجمة حرفية كاملة لمكوّن
//! `components/global_privacy_control/` من brave-core 1.104.1،
//! commit `94b90e57081f23ad4fed2e803cd5f06a5708a85b`، وفق
//! SPEC-AR.md بنود 14 و15 و16 و17 و18: المحرك Chromium يبقى تحت
//! كما هو، والترجمة مكوّنًا بمكوّن بلا تقريب ولا اختراع، وما
//! لا يُترجم حرفيًا عيب مطابقة صريح.
//!
//! خريطة المكوّن كله (6 ملفات في الأصل):
//! - `global_privacy_control_utils.h` + `.cc` → هذا الملف:
//!   الدالة الوحيدة `IsGlobalPrivacyControlEnabled` بفروعها
//!   وترتيبها وتعليقاتها كما في الأصل.
//! - `pref_names.h` → [`pref_names`]: الثابت الوحيد بقيمته.
//! - `global_privacy_control_utils_unittest.cc` → اختبارات هذا
//!   الملف: الحالات الأربع كلها بنفس الترتيب والبيانات.
//! - `BUILD.gn` و`DEPS` → لا مقابل سلوكي؛ يقابلهما وصف
//!   الحزمة في `Cargo.toml` (صفر تبعيات خارجية هنا مقابل
//!   `//base` و`//components/prefs` في الأصل، وهما حد الربط
//!   أدناه لا تبعية Rust).
//!
//! ## عيوب مطابقة صريحة (حدود Chromium، بندا 14 و15)
//! - `PrefService` من `components/prefs/pref_service.h` ليس في
//!   لقطة brave-core: يظهر كواجهة [`crate::pref_service`] بأسماء
//!   الأصل، بلا تنفيذ إنتاجي في هذه الحزمة حتى يقوم ربط
//!   Chromium الحقيقي. اختبارات هذا الملف تستعمل بديل اختبار
//!   موثقًا في مكانه يعكس سطح `TestingPrefServiceSimple` الذي
//!   يستعمله الاختبار الأصلي فقط (`RegisterBooleanPref` بافتراضي
//!   `true`، و`SetBoolean`، و`SetManagedPref`)، ولا يُقدَّم
//!   كترجمة لـ`PrefService`.
//! - `CHECK(prefs)` في الأصل انهيار في كل البناءات عند مؤشر
//!   فارغ: يقابله هنا `Option<&dyn PrefService>` مع `assert!`
//!   (لا `debug_assert!`) في الموضع نفسه قبل أي قراءة، فلا
//!   يتحول إلى سلوك مختلف في release (عيب-02 في تدقيق الموجة
//!   الرابعة).
//! - بقية ميزة GPC ليست في هذا المكوّن أصلًا ولا تُدّعى هنا:
//!   ترويسة `Sec-GPC` و`navigator.globalPrivacyControl` وربط
//!   WebPreferences والسياسة في `browser/` و`chromium_src/`
//!   و`ios/`، وتسجيل الـpref بافتراضي `true` في
//!   `browser/brave_profile_prefs.cc`. كلها في نطاق الترجمة
//!   الكاملة بلا استثناء (بند 14) لكنها خارج ملكية هذه الموجة.

pub mod pref_names;

use crate::pref_service::PrefService;
use pref_names::K_GLOBAL_PRIVACY_CONTROL_ENABLED;

/// مقابل `global_privacy_control::IsGlobalPrivacyControlEnabled`
/// في الأصل، بترتيب فحوصه نفسه:
///
/// - `CHECK(prefs)`: `None` هنا انهيار بـ`assert!` كما في
///   الأصل في كل البناءات.
/// - إن لم تكن القيمة مفروضة بسياسة، الافتراضي مفعَّل (`true`)
///   بصرف النظر عن قيمة الـpref المخزنة — هذا هو سلوك الأصل
///   حرفيًا، ويثبّته اختباره الثاني.
/// - إن فُرضت بسياسة، تُستعمل قيمة الـpref كما هي.
pub fn is_global_privacy_control_enabled(prefs: Option<&dyn PrefService>) -> bool {
    // CHECK(prefs) في الأصل: إيقاف فوري في كل البناءات
    // (بند 19) لا قيمة هادئة. الفرع مستحيل في عقد الدالة:
    // المستدعي يمرّر PrefService الملف الشخصي القائم دائمًا،
    // والمؤشر الفارغ خطأ برمجي لا حالة تشغيل عادية. موضع
    // إيقاف واحد (REV4-20): كان assert! ثم expect على نفس
    // الفحص، فُوحّد بلا تغيير سلوك.
    let prefs = prefs.expect("CHECK(prefs)");

    // If the policy is not set, we default to enabled.
    if !prefs.is_managed_preference(K_GLOBAL_PRIVACY_CONTROL_ENABLED) {
        return true;
    }

    // If the policy is set, we use it.
    prefs.get_boolean(K_GLOBAL_PRIVACY_CONTROL_ENABLED)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pref_service::Preference;

    /// بديل اختبار لسطح `TestingPrefServiceSimple` الذي يستعمله
    /// `global_privacy_control_utils_unittest.cc` فقط: تسجيل
    /// pref منطقي بافتراضي، وقيمة مستخدم، وقيمة سياسة
    /// (managed) تتقدم عليهما في `GetBoolean` وتُرى في
    /// `IsManagedPreference`. ليس ترجمة لـ`PrefService`
    /// (عيب مطابقة موثق في رأس الملف).
    #[derive(Default)]
    struct TestingPrefServiceSimple {
        registered_default: Option<bool>,
        user_value: Option<bool>,
        managed_value: Option<bool>,
    }

    impl TestingPrefServiceSimple {
        // مقابل prefs_.registry()->RegisterBooleanPref(name, true)
        // في مُنشئ fixture الاختبار الأصلي.
        fn new() -> Self {
            Self {
                registered_default: Some(true),
                user_value: None,
                managed_value: None,
            }
        }

        // مقابل GetPrefs()->SetBoolean(name, value).
        fn set_boolean(&mut self, value: bool) {
            self.user_value = Some(value);
        }

        // مقابل GetPrefs()->SetManagedPref(name, base::Value(value)).
        fn set_managed_pref(&mut self, value: bool) {
            self.managed_value = Some(value);
        }
    }

    impl PrefService for TestingPrefServiceSimple {
        fn is_managed_preference(&self, name: &str) -> bool {
            assert_eq!(name, K_GLOBAL_PRIVACY_CONTROL_ENABLED);
            self.managed_value.is_some()
        }

        fn get_boolean(&self, name: &str) -> bool {
            assert_eq!(name, K_GLOBAL_PRIVACY_CONTROL_ENABLED);
            self.managed_value
                .or(self.user_value)
                .or(self.registered_default)
                .expect("registered in fixture")
        }

        fn find_preference(&self, _name: &str) -> Option<Preference> {
            unreachable!("GPC utils never call FindPreference in the original")
        }
    }

    // الحالات الأربع التالية منقولة من
    // global_privacy_control_utils_unittest.cc بنفس الترتيب
    // والبيانات والتوقعات.

    #[test]
    fn global_privacy_control_enabled_without_policy_when_pref_enabled() {
        let mut prefs = TestingPrefServiceSimple::new();
        prefs.set_boolean(true);

        assert!(is_global_privacy_control_enabled(Some(&prefs)));
    }

    #[test]
    fn global_privacy_control_enabled_without_policy_when_pref_disabled() {
        let mut prefs = TestingPrefServiceSimple::new();
        prefs.set_boolean(false);
        assert!(is_global_privacy_control_enabled(Some(&prefs)));
    }

    #[test]
    fn global_privacy_control_enabled_with_policy_when_pref_enabled() {
        let mut prefs = TestingPrefServiceSimple::new();
        prefs.set_managed_pref(true);
        assert!(is_global_privacy_control_enabled(Some(&prefs)));
    }

    #[test]
    fn global_privacy_control_disabled_with_policy_when_pref_disabled() {
        let mut prefs = TestingPrefServiceSimple::new();
        prefs.set_managed_pref(false);
        assert!(!is_global_privacy_control_enabled(Some(&prefs)));
    }

    // اختبار مضاف (ليس في الأصل): CHECK(prefs) انهيار عند
    // المؤشر الفارغ، في debug وrelease معًا.
    #[test]
    #[should_panic]
    fn null_prefs_check_panics_like_original() {
        let _ = is_global_privacy_control_enabled(None);
    }
}
