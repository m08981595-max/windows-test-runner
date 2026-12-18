// Copyright (c) 2019 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! `braveTheme.setBraveThemeType` — ترجمة حرفية إلى Rust
//! من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفات:
//! - `browser/extensions/api/brave_theme_api.h`
//! - `browser/extensions/api/brave_theme_api.cc`
//! - `browser/extensions/api/brave_theme_api_unittest.cc`
//!   (حالة `SetBraveThemeTypeTest` منعكسة أسفله بنفس
//!   الترتيب: Dark ثم Light ثم System)
//!
//! تعليق الأصل محفوظ: TODO إزالة هذه الـAPI، واجهة
//! الترحيب وحدها تستعملها (brave-browser#50556) — قدرة
//! قائمة لا تُحذف من عندنا.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `extensions::ExtensionFunction` وإطار استدعائها و
//!   `brave_theme::SetBraveThemeType::Params::Create(args())`
//!   المولّد من `common/extensions/api/brave_theme.json`
//!   (غير المترجم بعد) و`EXTENSION_FUNCTION_VALIDATE`:
//!   يصل هنا `params->type` مستخرجًا ومتحققًا عند حد
//!   الربط، و`RespondNow(NoArguments())` عنده أيضًا.
//! - `ThemeService` و`ThemeServiceFactory` و`Profile`
//!   (Chromium): واجهة [`ThemeService`] بقدر ما تستعمله
//!   الوحدة. `CHECK(theme_service)` في الأصل يقابله هنا
//!   أن المرجع `&mut dyn` لا يكون فارغًا ببناء النوع،
//!   فلا فرع يُستبدل بقيمة آمنة (بند 19).
//! - فرع `NOTREACHED()` في `ConvertToBrowserColorScheme`
//!   يبقى إيقافًا فوريًا `panic!` وفق بند 19، بلا قيمة
//!   افتراضية. تصحيح مراجعة 3: الفرع ليس مستحيلًا —
//!   مخطط `brave_theme.json` يعرّف `type` سلسلة حرة
//!   (وصفها «Dark or Light») بلا تعداد، فأي مستدعٍ
//!   للـAPI بقيمة خارج الثلاث يصل إليه في الأصل
//!   ويُسقط العملية؛ الإيقاف محفوظ لأنه سلوك الأصل
//!   وقرار عبد الله بند 19، لا لاستحالة الوصول،
//!   واختبار أسفله يؤكد نفس النتيجة.

/// اسم الدالة في `DECLARE_EXTENSION_FUNCTION`.
pub const FUNCTION_NAME: &str = "braveTheme.setBraveThemeType";

/// `ThemeService::BrowserColorScheme` بقيمه المستعملة هنا.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BrowserColorScheme {
    /// `kSystem`.
    System,
    /// `kLight`.
    Light,
    /// `kDark`.
    Dark,
}

/// حد `ThemeService` (Chromium) بقدر ما تستعمله الوحدة.
pub trait ThemeService {
    fn set_browser_color_scheme(&mut self, scheme: BrowserColorScheme);
    fn get_browser_color_scheme(&self) -> BrowserColorScheme;
}

/// `ConvertToBrowserColorScheme(scheme)` في namespace
/// مجهولة في الأصل: `"System"`/`"Light"`/`"Dark"` بترتيب
/// فروعها، وغيرها `NOTREACHED()`.
fn convert_to_browser_color_scheme(scheme: &str) -> BrowserColorScheme {
    if scheme == "System" {
        BrowserColorScheme::System
    } else if scheme == "Light" {
        BrowserColorScheme::Light
    } else if scheme == "Dark" {
        BrowserColorScheme::Dark
    } else {
        // NOTREACHED() في الأصل.
        panic!("NOTREACHED: unknown brave theme type {scheme:?}")
    }
}

/// جسم `BraveThemeSetBraveThemeTypeFunction::Run()` بعد
/// استخراج `params->type` والتحقق منه عند حد الربط:
/// `theme_service->SetBrowserColorScheme(Convert...(type))`.
pub fn run_set_brave_theme_type(params_type: &str, theme_service: &mut dyn ThemeService) {
    theme_service.set_browser_color_scheme(convert_to_browser_color_scheme(params_type));
}

#[cfg(test)]
mod tests {
    use super::*;

    struct FakeThemeService(BrowserColorScheme);
    impl ThemeService for FakeThemeService {
        fn set_browser_color_scheme(&mut self, scheme: BrowserColorScheme) {
            self.0 = scheme;
        }
        fn get_browser_color_scheme(&self) -> BrowserColorScheme {
            self.0
        }
    }

    // انعكاس SetBraveThemeTypeTest بنفس الترتيب والمدخلات.
    #[test]
    fn set_brave_theme_type_test() {
        let mut theme_service = FakeThemeService(BrowserColorScheme::System);
        run_set_brave_theme_type("Dark", &mut theme_service);
        assert_eq!(
            theme_service.get_browser_color_scheme(),
            BrowserColorScheme::Dark
        );
        run_set_brave_theme_type("Light", &mut theme_service);
        assert_eq!(
            theme_service.get_browser_color_scheme(),
            BrowserColorScheme::Light
        );
        run_set_brave_theme_type("System", &mut theme_service);
        assert_eq!(
            theme_service.get_browser_color_scheme(),
            BrowserColorScheme::System
        );
    }

    #[test]
    fn function_name_literal() {
        assert_eq!(FUNCTION_NAME, "braveTheme.setBraveThemeType");
    }

    // من عندنا: فرع NOTREACHED وحساسية حالة الأحرف.
    #[test]
    #[should_panic(expected = "NOTREACHED")]
    fn unknown_scheme_notreached() {
        let _ = convert_to_browser_color_scheme("dark");
    }
}
