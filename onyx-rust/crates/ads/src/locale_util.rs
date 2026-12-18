// Copyright (c) 2023 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! لغة/دولة Ads الحالية — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملف:
//! - `components/brave_ads/core/public/common/locale/locale_util.h`
//!   (الثابتان وإعلانا الدالتين)
//! - `components/brave_ads/core/internal/common/locale/locale_util.cc`
//!   (تفويض الدالتين إلى `Locale::GetInstance()`؛ هنا
//!   يفوّضان إلى حد الربط)
//! - `components/brave_ads/core/internal/common/locale/locale_util_unittest.cc`
//!   (حالتاه منعكستان أسفل الملف بنفس البيانات)
//!
//! التنفيذ الأصلي
//! `internal/common/locale/locale_util.cc` يفوّض إلى
//! `Locale::GetInstance()` في
//! `internal/common/locale/locale.{h,cc}` مع ملفات لغة لكل
//! منصة (`language_code_*.{cc,mm}`) — لم تُترجم بعد، فهي
//! حد ربط هنا لا تنفيذ مخترع (عيب مطابقة صريح في
//! `docs/WAVE6-ADS-AR.md`). دلالات الأصل الموثقة في
//! الهيدر — نتيجة أول استدعاء تُخزَّن مؤقتًا وتغيير اللغة/
//! الدولة يتطلب إعادة تشغيل التطبيق — مسؤولية تنفيذ الحد
//! عند ترجمته، لا تُحاكى هنا.

/// `kDefaultLanguageCode`
pub const DEFAULT_LANGUAGE_CODE: &str = "en";
/// `kDefaultCountryCode`
pub const DEFAULT_COUNTRY_CODE: &str = "US";

/// `CurrentLanguageCode()` في الأصل: تفويض مباشر إلى
/// `Locale::GetInstance().GetLanguageCode()`؛ هنا إلى حد
/// الربط، والتخزين المؤقت من أول استدعاء مسؤوليته.
pub fn current_language_code(boundary: &dyn LocaleBoundary) -> String {
    boundary.current_language_code()
}

/// `CurrentCountryCode()` في الأصل: تفويض مباشر إلى
/// `Locale::GetInstance().GetCountryCode()`؛ هنا إلى حد
/// الربط، والتخزين المؤقت من أول استدعاء مسؤوليته.
pub fn current_country_code(boundary: &dyn LocaleBoundary) -> String {
    boundary.current_country_code()
}

/// حد ما يقرأه الأصل من `Locale`، بدوال بأسماء أصولها.
pub trait LocaleBoundary {
    /// `CurrentLanguageCode()` — مخزنة مؤقتًا من أول
    /// استدعاء في الأصل.
    fn current_language_code(&self) -> String;
    /// `CurrentCountryCode()` — مخزنة مؤقتًا من أول
    /// استدعاء في الأصل.
    fn current_country_code(&self) -> String;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_codes_match_original() {
        assert_eq!(DEFAULT_LANGUAGE_CODE, "en");
        assert_eq!(DEFAULT_COUNTRY_CODE, "US");
    }

    /// بديل `FakeLocale` في اختبار الأصل: يثبت ما ضُبط.
    struct FakeLocale {
        language_code: &'static str,
        country_code: &'static str,
    }

    impl LocaleBoundary for FakeLocale {
        fn current_language_code(&self) -> String {
            self.language_code.to_string()
        }
        fn current_country_code(&self) -> String {
            self.country_code.to_string()
        }
    }

    // حالتا `locale_util_unittest.cc` بنفس ترتيب الأصل.

    #[test]
    fn current_language_code_matches_original_test() {
        let fake_locale = FakeLocale {
            language_code: "en",
            country_code: "US",
        };
        assert_eq!(current_language_code(&fake_locale), "en");
    }

    #[test]
    fn current_country_code_matches_original_test() {
        let fake_locale = FakeLocale {
            language_code: "en",
            country_code: "KY",
        };
        assert_eq!(current_country_code(&fake_locale), "KY");
    }
}
