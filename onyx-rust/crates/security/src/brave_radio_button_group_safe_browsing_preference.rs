// Copyright (c) 2021 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! ترجمة حرفية إلى Rust من
//! `browser/safe_browsing/android/java/src/org/chromium/chrome/browser/safe_browsing/settings/BraveRadioButtonGroupSafeBrowsingPreference.java`
//! في brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1).
//!
//! الأصل يرث `RadioButtonGroupSafeBrowsingPreference`
//! من Chromium: المنشئ يقرأ
//! `R.string.brave_safe_browsing_no_protection_summary`
//! في `mNoProtectionSummary`، و`onBindViewHolder` يستدعي
//! الأب ثم يخفي زر الحماية المحسّنة
//! (`R.id.enhanced_protection` بـ`View.GONE`) ويضع نص
//! عدم الحماية وصفًا لزر `R.id.no_protection`. نص المورد
//! نفسه خارج مواضع هذا المسار فلا يُخترع؛ يأتي من حد
//! الربط، واسمه ثابت هنا. استدعاء الأب حدّ صريح.
//! `assert ... != null` في Java للتأكيدات فقط فيقابله
//! `debug_assert!` بنفس الرسالة (بند 19)، وفحص `!= null`
//! بعده يبقى كما الأصل. لا اختبار أصلي في اللقطة.

use crate::bounds::{PreferenceViewHolder, ViewVisibility};

/// هدف `android_library("java")` في
/// `browser/safe_browsing/android/java/src/org/chromium/chrome/browser/safe_browsing/settings/BUILD.gn`
/// بتبعياته وحزمة موارده كما الأصل (مراجعة 7).
pub const SETTINGS_ANDROID_LIBRARY_TARGET: &str = "java";
/// `import(...)` في ملف البناء.
pub const SETTINGS_BUILD_GN_IMPORT: &str = "//build/config/android/rules.gni";
/// `sources` الهدف.
pub const SETTINGS_ANDROID_LIBRARY_SOURCES: [&str; 1] =
    ["BraveRadioButtonGroupSafeBrowsingPreference.java"];
/// `deps` الهدف بترتيبها.
pub const SETTINGS_ANDROID_LIBRARY_DEPS: [&str; 5] = [
    "//brave/build/android:android_brave_strings_grd",
    "//chrome/browser/safe_browsing/android:java",
    "//chrome/browser/safe_browsing/android:java_resources",
    "//components/browser_ui/widget/android:java",
    "//third_party/androidx:androidx_preference_preference_java",
];
/// `resources_package` الهدف.
pub const SETTINGS_RESOURCES_PACKAGE: &str = "org.chromium.chrome.browser.safe_browsing.settings";

/// اسم مورد النص الذي يقرأه المنشئ في الأصل:
/// `R.string.brave_safe_browsing_no_protection_summary`.
pub const NO_PROTECTION_SUMMARY_STRING_RESOURCE: &str = "brave_safe_browsing_no_protection_summary";

/// اسم معرّف زر الحماية المحسّنة: `R.id.enhanced_protection`.
pub const ENHANCED_PROTECTION_VIEW_ID: &str = "enhanced_protection";

/// اسم معرّف زر عدم الحماية: `R.id.no_protection`.
pub const NO_PROTECTION_VIEW_ID: &str = "no_protection";

/// يقابل `BraveRadioButtonGroupSafeBrowsingPreference`
/// في الأصل: حقل `mNoProtectionSummary` واستدعاء الأب
/// `super.onBindViewHolder(holder)` حدّ ربط صريح.
/// حد استدعاء الأب `super.onBindViewHolder(holder)`.
pub type SuperOnBindViewHolder = Box<dyn Fn(&dyn PreferenceViewHolder)>;

pub struct BraveRadioButtonGroupSafeBrowsingPreference {
    no_protection_summary: String,
    super_on_bind_view_holder: SuperOnBindViewHolder,
}

impl BraveRadioButtonGroupSafeBrowsingPreference {
    /// يقابل المنشئ `(Context, AttributeSet)` في الأصل
    /// بقدر أثره: `super(context, attrs)` عند الربط،
    /// وحفظ نص المورد المحلول عند الربط في الحقل.
    pub fn new(
        no_protection_summary: String,
        super_on_bind_view_holder: SuperOnBindViewHolder,
    ) -> Self {
        Self {
            no_protection_summary,
            super_on_bind_view_holder,
        }
    }

    /// يقابل `onBindViewHolder(holder)` في الأصل بترتيبه:
    /// الأب أولًا، ثم إخفاء الحماية المحسّنة، ثم وصف
    /// عدم الحماية، بفحصي الفراغ كما الأصل.
    pub fn on_bind_view_holder(&self, holder: &dyn PreferenceViewHolder) {
        (self.super_on_bind_view_holder)(holder);

        let enhanced_protection = holder.find_enhanced_protection();
        debug_assert!(
            enhanced_protection.is_some(),
            "Something has changed in the upstream!"
        );
        if let Some(enhanced_protection) = enhanced_protection {
            enhanced_protection.set_visibility(ViewVisibility::Gone);
        }

        let no_protection = holder.find_no_protection();
        debug_assert!(
            no_protection.is_some(),
            "Something has changed in the upstream!"
        );
        if let Some(no_protection) = no_protection {
            no_protection.set_description_text(&self.no_protection_summary);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bounds::{EnhancedProtectionButton, NoProtectionButton};
    use std::cell::RefCell;
    use std::rc::Rc;

    #[derive(Default)]
    struct RecordingEnhanced {
        visibilities: RefCell<Vec<ViewVisibility>>,
    }
    impl EnhancedProtectionButton for RecordingEnhanced {
        fn set_visibility(&self, visibility: ViewVisibility) {
            self.visibilities.borrow_mut().push(visibility);
        }
    }

    #[derive(Default)]
    struct RecordingNoProtection {
        descriptions: RefCell<Vec<String>>,
    }
    impl NoProtectionButton for RecordingNoProtection {
        fn set_description_text(&self, text: &str) {
            self.descriptions.borrow_mut().push(text.to_string());
        }
    }

    struct FakeHolder {
        enhanced: Option<RecordingEnhanced>,
        no_protection: Option<RecordingNoProtection>,
    }
    impl PreferenceViewHolder for FakeHolder {
        fn find_enhanced_protection(&self) -> Option<&dyn EnhancedProtectionButton> {
            self.enhanced
                .as_ref()
                .map(|button| button as &dyn EnhancedProtectionButton)
        }
        fn find_no_protection(&self) -> Option<&dyn NoProtectionButton> {
            self.no_protection
                .as_ref()
                .map(|button| button as &dyn NoProtectionButton)
        }
    }

    #[test]
    fn resource_names_match_original() {
        assert_eq!(
            NO_PROTECTION_SUMMARY_STRING_RESOURCE,
            "brave_safe_browsing_no_protection_summary"
        );
        assert_eq!(ENHANCED_PROTECTION_VIEW_ID, "enhanced_protection");
        assert_eq!(NO_PROTECTION_VIEW_ID, "no_protection");
        assert_eq!(SETTINGS_ANDROID_LIBRARY_TARGET, "java");
        assert_eq!(SETTINGS_ANDROID_LIBRARY_DEPS.len(), 5);
        assert_eq!(
            SETTINGS_RESOURCES_PACKAGE,
            "org.chromium.chrome.browser.safe_browsing.settings"
        );
    }

    #[test]
    fn bind_hides_enhanced_and_sets_no_protection_summary() {
        let order = Rc::new(RefCell::new(Vec::new()));
        let super_order = Rc::clone(&order);
        let preference = BraveRadioButtonGroupSafeBrowsingPreference::new(
            "summary text".to_string(),
            Box::new(move |_holder| super_order.borrow_mut().push("super")),
        );
        let holder = FakeHolder {
            enhanced: Some(RecordingEnhanced::default()),
            no_protection: Some(RecordingNoProtection::default()),
        };
        preference.on_bind_view_holder(&holder);
        assert_eq!(*order.borrow(), vec!["super"]);
        assert_eq!(
            *holder.enhanced.unwrap().visibilities.borrow(),
            vec![ViewVisibility::Gone]
        );
        assert_eq!(
            *holder.no_protection.unwrap().descriptions.borrow(),
            vec!["summary text".to_string()]
        );
    }

    // غياب الزرين في release: فحصا `!= null` في الأصل
    // يجعلان الربط لا شيء بعد الأب، بلا إيقاف.
    #[cfg(not(debug_assertions))]
    #[test]
    fn bind_missing_buttons_release_is_noop() {
        let preference = BraveRadioButtonGroupSafeBrowsingPreference::new(
            "summary".to_string(),
            Box::new(|_holder| {}),
        );
        let holder = FakeHolder {
            enhanced: None,
            no_protection: None,
        };
        preference.on_bind_view_holder(&holder);
    }

    #[cfg(debug_assertions)]
    #[test]
    #[should_panic(expected = "Something has changed in the upstream!")]
    fn bind_missing_no_protection_debug_assert() {
        let preference = BraveRadioButtonGroupSafeBrowsingPreference::new(
            "summary".to_string(),
            Box::new(|_holder| {}),
        );
        let holder = FakeHolder {
            enhanced: Some(RecordingEnhanced::default()),
            no_protection: None,
        };
        preference.on_bind_view_holder(&holder);
    }

    #[cfg(debug_assertions)]
    #[test]
    #[should_panic(expected = "Something has changed in the upstream!")]
    fn bind_missing_enhanced_debug_assert() {
        let preference = BraveRadioButtonGroupSafeBrowsingPreference::new(
            "summary".to_string(),
            Box::new(|_holder| {}),
        );
        let holder = FakeHolder {
            enhanced: None,
            no_protection: Some(RecordingNoProtection::default()),
        };
        preference.on_bind_view_holder(&holder);
    }
}
