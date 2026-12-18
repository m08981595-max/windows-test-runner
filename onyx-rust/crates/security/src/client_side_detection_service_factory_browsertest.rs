// Copyright (c) 2026 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! ترجمة حرفية إلى Rust من
//! `browser/safe_browsing/client_side_detection_service_factory_browsertest.cc`
//! في brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! وهدف بنائه في `browser/safe_browsing/BUILD.gn`.
//!
//! الأصل اختبار متصفح واحد
//! `BraveClientSideDetectionServiceFactoryBrowserTest.
//! NoFactoryOrService` يتوقع غياب المصنع والخدمة معًا:
//! `ClientSideDetectionServiceFactory::GetInstance() ==
//! nullptr` و`GetForProfile(profile) == nullptr`. تعريف
//! المصنع نفسه في `chromium_src/` خارج مواضع هذا
//! المسار، فهنا واجهة حدّ بأسماء الأصل وتوقع الاختبار
//! منعكسًا، ولا تنفيذ مخترع للمصنع. تشغيله الحقيقي على
//! متصفح Chromium عند الربط (عيب صريح في وثيقة الموجة).

/// يقابل `safe_browsing::ClientSideDetectionServiceFactory`
/// بقدر ما يستعمله الاختبار؛ الخدمة والمصنع رمزيان.
pub trait ClientSideDetectionServiceFactory {
    /// نوع الخدمة التي يعيدها `GetForProfile` في الأصل.
    type Service;
    /// يقابل `GetInstance()`؛ `None` يقابل `nullptr`.
    fn get_instance(&self) -> Option<&Self>;
    /// يقابل `GetForProfile(profile)`؛ الملف الشخصي عند
    /// Chromium رمزي هنا، و`None` يقابل `nullptr`.
    fn get_for_profile(&self, profile: &dyn Profile) -> Option<&Self::Service>;
}

/// حد `chrome/browser/profiles/profile.h` بقدر ما يحتاجه
/// الاختبار: هوية ملف شخصي فقط.
pub trait Profile {}

/// يقابل جسم اختبار الأصل حرفيًا: التوقعان معًا.
/// يعيد `true` إن تحققا كما `EXPECT_EQ(..., nullptr)`.
pub fn no_factory_or_service<F: ClientSideDetectionServiceFactory>(
    factory: &F,
    profile: &dyn Profile,
) -> bool {
    // `EXPECT_EQ` في الأصل غير قاتل: التوقعان يُقيَّمان
    // معًا دائمًا، فلا قصر دائرة هنا.
    let no_instance = factory.get_instance().is_none();
    let no_service = factory.get_for_profile(profile).is_none();
    no_instance && no_service
}

/// يقابل هدف `source_set("browser_tests")` في
/// `browser/safe_browsing/BUILD.gn` بتعريفه وتبعياته
/// كما الأصل، للمراجعة الحرفية.
pub const BROWSER_TESTS_TARGET: &str = "browser_tests";
/// `testonly = true` في الأصل.
pub const BROWSER_TESTS_TESTONLY: bool = true;
/// `defines = [ "HAS_OUT_OF_PROC_TEST_RUNNER" ]` في الأصل.
pub const BROWSER_TESTS_DEFINES: [&str; 1] = ["HAS_OUT_OF_PROC_TEST_RUNNER"];
/// `sources` في الأصل.
pub const BROWSER_TESTS_SOURCES: [&str; 1] =
    ["client_side_detection_service_factory_browsertest.cc"];
/// `deps` في الأصل بترتيبها.
pub const BROWSER_TESTS_DEPS: [&str; 5] = [
    "//chrome/browser/profiles:profile",
    "//chrome/browser/safe_browsing",
    "//chrome/test/base:chrome_test_utils",
    "//chrome/test/base:platform_browser_test",
    "//content/test:test_support",
];

#[cfg(test)]
mod tests {
    use super::*;

    struct FakeProfile;
    impl Profile for FakeProfile {}

    struct AbsentFactory;
    impl ClientSideDetectionServiceFactory for AbsentFactory {
        type Service = ();
        fn get_instance(&self) -> Option<&Self> {
            None
        }
        fn get_for_profile(&self, _profile: &dyn Profile) -> Option<&Self::Service> {
            None
        }
    }

    struct PresentFactory {
        profile_calls: std::cell::Cell<i32>,
    }
    impl ClientSideDetectionServiceFactory for PresentFactory {
        type Service = ();
        fn get_instance(&self) -> Option<&Self> {
            Some(self)
        }
        fn get_for_profile(&self, _profile: &dyn Profile) -> Option<&Self::Service> {
            self.profile_calls.set(self.profile_calls.get() + 1);
            None
        }
    }

    // انعكاس `NoFactoryOrService` في الأصل بتوقعيه.
    #[test]
    fn no_factory_or_service_expectations() {
        assert!(no_factory_or_service(&AbsentFactory, &FakeProfile));
        let present = PresentFactory {
            profile_calls: std::cell::Cell::new(0),
        };
        assert!(!no_factory_or_service(&present, &FakeProfile));
        // مراجعة 7: التوقع الثاني يُقيَّم ولو فشل الأول،
        // كما `EXPECT_EQ` غير القاتل في الأصل.
        assert_eq!(present.profile_calls.get(), 1);
    }

    #[test]
    fn build_target_matches_original() {
        assert_eq!(
            (BROWSER_TESTS_TARGET, BROWSER_TESTS_TESTONLY),
            ("browser_tests", true)
        );
        assert_eq!(BROWSER_TESTS_DEFINES, ["HAS_OUT_OF_PROC_TEST_RUNNER"]);
        assert_eq!(
            BROWSER_TESTS_SOURCES,
            ["client_side_detection_service_factory_browsertest.cc"]
        );
        assert_eq!(
            BROWSER_TESTS_DEPS,
            [
                "//chrome/browser/profiles:profile",
                "//chrome/browser/safe_browsing",
                "//chrome/test/base:chrome_test_utils",
                "//chrome/test/base:platform_browser_test",
                "//content/test:test_support",
            ]
        );
    }
}
