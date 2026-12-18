//! واجهة إضافات Talk — ترجمة حرفية إلى Rust من brave-core
//! (MPL 2.0)، commit `94b90e57081f23ad4fed2e803cd5f06a5708a85b`
//! (1.104.1)، الملفات:
//! - `browser/extensions/api/brave_talk_api.h`:
//!   `BraveTalkIsSupportedFunction` بـ
//!   `DECLARE_EXTENSION_FUNCTION("braveTalk.isSupported", UNKNOWN)`.
//! - `browser/extensions/api/brave_talk_api.cc`: `Run()` كاملًا.
//! - `common/extensions/api/brave_talk.json`: namespace
//!   `braveTalk` ودالة `isSupported` الوحيدة (بلا parameters،
//!   callback بمعامل `supported: boolean`،
//!   `does_not_support_promises: "Requires refactoring"`،
//!   و`events`/`types`/`properties` فارغة).
//! - `common/extensions/api/_brave_talk_api_features.json`:
//!   بيانات التوفر (أضافتها المراجعة المستقلة R4-TALK-02).
//! - `components/brave_new_tab_ui/api/initialData.ts`:
//!   قرار `braveTalkSupported` عند غياب الـAPI
//!   (R4-TALK-03).
//!
//! لا اختبار أصلي لهذه الوحدة في اللقطة؛ اختبارات أسفل
//! الملف من عندنا على فروع `Run()` الحرفية. تسجيل الـAPI في
//! نظام إضافات Chromium (`api_sources.gni` وBUILD.gn)
//! وبنية `ExtensionFunction` حدود طبقة Chromium لم تُترجم
//! (عيب TALK-04)؛ هنا قرار الدالة فقط.

/// اسم الدالة كما في `DECLARE_EXTENSION_FUNCTION` وJSON.
pub const BRAVE_TALK_IS_SUPPORTED_FUNCTION_NAME: &str = "braveTalk.isSupported";

/// namespace الـAPI كما في `brave_talk.json`.
pub const BRAVE_TALK_API_NAMESPACE: &str = "braveTalk";

/// بيانات توفر الـAPI من
/// `common/extensions/api/_brave_talk_api_features.json`
/// حرفيًا (فاتت الموجة السابعة؛ R4-TALK-02): القناة
/// والسياقات والاعتماديات وأنماط المطابقة بترتيب الأصل.
pub const BRAVE_TALK_API_CHANNEL: &str = "stable";
pub const BRAVE_TALK_API_CONTEXTS: [&str; 1] = ["webui"];
pub const BRAVE_TALK_API_DEPENDENCIES: [&str; 0] = [];
pub const BRAVE_TALK_API_MATCHES: [&str; 1] = ["chrome://newtab/*"];

/// نص خطأ الأصل حرفيًا في فرع Tor:
/// `RespondNow(Error("Not available in Tor profile"))`.
pub const NOT_AVAILABLE_IN_TOR_PROFILE_ERROR: &str = "Not available in Tor profile";

/// حد طبقة Chromium: `Profile` بأسماء الأصل (`IsTor`).
/// التنفيذ في طبقة Chromium تحت كما هو (بند 14).
pub trait Profile {
    fn is_tor(&self) -> bool;
}

/// نتيجة `Run()` بفرعي الأصل: `RespondNow(Error(...))` أو
/// `RespondNow(WithArguments(true))`. لاحظ أن الأصل لا يفحص
/// سياسة التعطيل ولا buildflag هنا؛ الدعم `true` دائمًا
/// خارج Tor كما في الكود حرفيًا بلا إضافة من عندنا.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BraveTalkIsSupportedResponse {
    Error(&'static str),
    WithArguments(bool),
}

/// `BraveTalkIsSupportedFunction::Run()` حرفيًا:
/// إن كان البروفايل Tor يرجع خطأ، وإلا `true`.
pub fn brave_talk_is_supported_run(profile: &impl Profile) -> BraveTalkIsSupportedResponse {
    if profile.is_tor() {
        return BraveTalkIsSupportedResponse::Error(NOT_AVAILABLE_IN_TOR_PROFILE_ERROR);
    }

    BraveTalkIsSupportedResponse::WithArguments(true)
}

/// قرار `braveTalkSupported` في بيانات NTP القديم الأولية
/// (`components/brave_new_tab_ui/api/initialData.ts`، فات
/// الموجة السابعة؛ R4-TALK-03): إن لم يكن `'braveTalk' in
/// chrome` يُحسم `false` دون استدعاء، وإلا قيمة رد
/// `chrome.braveTalk.isSupported`. الـ`None` هنا يعني غياب
/// الـAPI (لا استدعاء أصلًا في الأصل).
pub const fn brave_talk_supported_initial_data(is_supported_result: Option<bool>) -> bool {
    match is_supported_result {
        Some(supported) => supported,
        None => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct FakeProfile {
        is_tor: bool,
    }

    impl Profile for FakeProfile {
        fn is_tor(&self) -> bool {
            self.is_tor
        }
    }

    /// لا اختبار أصلي؛ فرعا `Run()` كما في الأصل.
    #[test]
    fn run_returns_error_in_tor_profile() {
        assert_eq!(
            brave_talk_is_supported_run(&FakeProfile { is_tor: true }),
            BraveTalkIsSupportedResponse::Error("Not available in Tor profile")
        );
    }

    #[test]
    fn run_returns_true_outside_tor_profile() {
        assert_eq!(
            brave_talk_is_supported_run(&FakeProfile { is_tor: false }),
            BraveTalkIsSupportedResponse::WithArguments(true)
        );
    }

    /// R4-TALK-02/03: بيانات features وقرار initialData.
    #[test]
    fn api_features_and_initial_data_match_originals() {
        assert_eq!(BRAVE_TALK_API_CHANNEL, "stable");
        assert_eq!(BRAVE_TALK_API_CONTEXTS, ["webui"]);
        assert!(BRAVE_TALK_API_DEPENDENCIES.is_empty());
        assert_eq!(BRAVE_TALK_API_MATCHES, ["chrome://newtab/*"]);
        assert!(!brave_talk_supported_initial_data(None));
        assert!(brave_talk_supported_initial_data(Some(true)));
        assert!(!brave_talk_supported_initial_data(Some(false)));
    }

    #[test]
    fn api_names_match_originals() {
        assert_eq!(BRAVE_TALK_API_NAMESPACE, "braveTalk");
        assert_eq!(
            BRAVE_TALK_IS_SUPPORTED_FUNCTION_NAME,
            "braveTalk.isSupported"
        );
    }
}

// Copyright (c) 2020 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.
