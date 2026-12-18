/* Copyright (c) 2019 The Brave Authors. All rights reserved.
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this file,
 * You can obtain one at https://mozilla.org/MPL/2.0/. */

//! مصنف مخطط الإكمال التلقائي الخاص بـBrave — ترجمة
//! حرفية إلى Rust من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفان بترتيب الأصل وفروعهما حرفيًا:
//! - `browser/autocomplete/brave_autocomplete_scheme_classifier.h`
//! - `browser/autocomplete/brave_autocomplete_scheme_classifier.cc`
//! - `kBraveUIScheme` من التبعية
//!   `components/constants/url_constants.h` (حقوق 2019)
//!   بقيمته حرفيًا.
//!
//! لا اختبار أصلي مباشر لهذه الوحدة في اللقطة
//! (`chrome_autocomplete_provider_client_unittest.cc` في
//! المجلد نفسه على وحدة أخرى)؛ اختبارات أسفل الملف من
//! عندنا على فروع الأصل.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `ChromeAutocompleteSchemeClassifier` و`Profile` و
//!   `metrics::OmniboxInputType` (Chromium، ليست في
//!   اللقطة): الوراثة حد trait
//!   ([`ChromeAutocompleteSchemeClassifier`]) بالعملية
//!   المستدعاة فقط، وبناء المصنف من `Profile*` عند حد
//!   الربط، وقيم `OmniboxInputType` الرقمية وبقية أنواعه
//!   عند حد الربط والمحفوظ رمزا المستعملين هنا
//!   ([`OmniboxInputType`]).
//! - `base::IsStringASCII` و`base::EqualsCaseInsensitiveASCII`
//!   (Chromium `base/strings/string_util.h`): منطقاهما على
//!   بايتات ASCII حرفيًا هنا كما يسميهما الأصل.

/// يقابل `kBraveUIScheme` من
/// `components/constants/url_constants.h` حرفيًا.
pub const K_BRAVE_UI_SCHEME: &str = "brave";

/// يقابل `metrics::OmniboxInputType` (Chromium) رمزيًا
/// بقدر الرمزين المستعملين في هذا الملف؛ القيم الرقمية
/// وبقية الأنواع عند حد الربط.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OmniboxInputType {
    /// `metrics::OmniboxInputType::EMPTY`.
    Empty,
    /// `metrics::OmniboxInputType::URL`.
    Url,
    /// أي نوع آخر برمز الأصل كما هو عند حد الربط.
    Other(&'static str),
}

/// حد `ChromeAutocompleteSchemeClassifier` (Chromium)
/// بالعملية المستدعاة في هذا الملف فقط.
pub trait ChromeAutocompleteSchemeClassifier {
    /// يقابل
    /// `ChromeAutocompleteSchemeClassifier::GetInputTypeForScheme(scheme)`.
    fn get_input_type_for_scheme(&self, scheme: &str) -> OmniboxInputType;
}

/// يقابل `BraveAutocompleteSchemeClassifier` الموروث من
/// `ChromeAutocompleteSchemeClassifier`؛ النسخ والإسناد
/// محذوفان في الأصل وبناءه من `Profile*` عند حد الربط،
/// فالمحفوظ هنا تجاوز `GetInputTypeForScheme` وحده.
pub struct BraveAutocompleteSchemeClassifier<'a> {
    /// الأساس Chromium عند حد الربط.
    pub base: &'a dyn ChromeAutocompleteSchemeClassifier,
}

impl BraveAutocompleteSchemeClassifier<'_> {
    // Without this override, typing in brave:// URLs will search Google
    /// يقابل `GetInputTypeForScheme(scheme)` بفروع الأصل
    /// وقصر دائرتها: فارغ ← `EMPTY`، و`brave` بلا حساسية
    /// حالة ASCII ← `URL`، وغير ذلك تفويض للأساس.
    pub fn get_input_type_for_scheme(&self, scheme: &str) -> OmniboxInputType {
        if scheme.is_empty() {
            return OmniboxInputType::Empty;
        }
        if is_string_ascii(scheme) && equals_case_insensitive_ascii(scheme, K_BRAVE_UI_SCHEME) {
            return OmniboxInputType::Url;
        }

        self.base.get_input_type_for_scheme(scheme)
    }
}

/// يقابل `base::IsStringASCII(s)`: كل البايتات ASCII.
fn is_string_ascii(s: &str) -> bool {
    s.bytes().all(|b| b.is_ascii())
}

/// يقابل `base::EqualsCaseInsensitiveASCII(a, b)`: مساواة
/// بلا حساسية حالة على ASCII.
fn equals_case_insensitive_ascii(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    /// بديل أساس Chromium مبرمج وعدّاد تفويض لتوثيق قصر
    /// الدائرة.
    struct FakeBase {
        calls: Cell<usize>,
    }

    impl ChromeAutocompleteSchemeClassifier for FakeBase {
        fn get_input_type_for_scheme(&self, _scheme: &str) -> OmniboxInputType {
            self.calls.set(self.calls.get() + 1);
            OmniboxInputType::Other("QUERY")
        }
    }

    /// لا اختبار أصلي مباشر؛ اختبارنا على فروع الأصل وقصر
    /// دائرتها: فارغ و`brave` بحالاته لا يفوضان، وغيرهما
    /// يفوض للأساس.
    #[test]
    fn scheme_classifier_branches() {
        let base = FakeBase {
            calls: Cell::new(0),
        };
        let classifier = BraveAutocompleteSchemeClassifier { base: &base };

        assert_eq!(
            classifier.get_input_type_for_scheme(""),
            OmniboxInputType::Empty
        );
        assert_eq!(
            classifier.get_input_type_for_scheme("brave"),
            OmniboxInputType::Url
        );
        assert_eq!(
            classifier.get_input_type_for_scheme("BRAVE"),
            OmniboxInputType::Url
        );
        assert_eq!(
            classifier.get_input_type_for_scheme("BrAvE"),
            OmniboxInputType::Url
        );
        assert_eq!(base.calls.get(), 0);

        assert_eq!(
            classifier.get_input_type_for_scheme("https"),
            OmniboxInputType::Other("QUERY")
        );
        assert_eq!(base.calls.get(), 1);
        // غير ASCII لا يطابق حتى لو بدأ بـbrave.
        assert_eq!(
            classifier.get_input_type_for_scheme("braveé"),
            OmniboxInputType::Other("QUERY")
        );
        assert_eq!(base.calls.get(), 2);
    }
}
