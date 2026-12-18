// Copyright (c) 2026 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at http://mozilla.org/MPL/2.0/.

//! `browser/wallpapers/` (عدا مزوّد New Tab Takeover) — ترجمة
//! حرفية إلى Rust من brave-core 1.104.1، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (MPL 2.0)، وفق
//! SPEC-AR.md بنود 13–17. الاختبارات تعكس
//! `ntp_wallpaper_provider_util_unittest.cc` (6 حالات) وحالات
//! الأهلية/الأولوية في `ntp_wallpaper_provider_selector_unittest.cc`
//! (6 حالات) ومنطق الحمولات من ملفات المزودين نفسها.
//!
//! خريطة الأصل ← Rust:
//! - `ntp_wallpaper_provider.h` → [`NtpWallpaperProvider`]
//! - `ntp_wallpaper_provider_constants.h` → [`WALLPAPER_TYPE_IMAGE`]
//!   و[`WALLPAPER_TYPE_COLOR`]
//! - `ntp_wallpaper_provider_util.{h,cc}` → [`is_gradient_color`]
//! - `ntp_custom_background_delegate.h` →
//!   [`NtpCustomBackgroundDelegate`]
//! - `ntp_use_your_own_wallpaper_provider.{h,cc}` →
//!   [`NtpUseYourOwnWallpaperProvider`]
//! - `ntp_gradient_wallpaper_provider.{h,cc}` →
//!   [`NtpGradientWallpaperProvider`]
//! - `ntp_solid_color_wallpaper_provider.{h,cc}` →
//!   [`NtpSolidColorWallpaperProvider`]
//! - `ntp_brave_background_wallpaper_provider.{h,cc}` →
//!   [`NtpBraveBackgroundWallpaperProvider`]
//! - `ntp_wallpaper_provider_selector.{h,cc}` →
//!   [`NtpWallpaperProviderSelector`]
//!
//! غير مترجم هنا (عيب مطابقة صريح): مزوّد
//! `ntp_new_tab_takeover_wallpaper_provider.{h,cc}` (مرتبط
//! بـbrave_ads وخدمة الإعلانات) واختبارات المزودين الأربعة
//! المفصلة (`*_unittest.cc` لكل مزوّد) لم تُعكس حالةً حالة؛
//! المنعكس هنا util وselector كاملين وحمولات المزودين من
//! سورسهم. حدود Chromium: `base::OnceCallback` يقابله إرجاع
//! `Option<OrderedDict>` مباشرة (المزودون الأربعة هنا متزامنون
//! في الأصل؛ اللاتزامن في مزوّد NTT غير المترجم)، و`GURL`
//! يقابله نص الـspec، و`base::FilePath` نص UTF-8.

use crate::ntp_browser::{
    IS_BACKGROUND_KEY, WALLPAPER_COLOR_KEY, WALLPAPER_RANDOM_KEY, WALLPAPER_TYPE_KEY,
    WALLPAPER_URL_KEY,
};
use crate::ntp_data::{DictValue, NtpBackgroundImagesData, OrderedDict};
use crate::view_counter_model::ViewCounterModel;

/// `kWallpaperTypeImage` (`ntp_wallpaper_provider_constants.h`).
pub const WALLPAPER_TYPE_IMAGE: &str = "image";
/// `kWallpaperTypeColor` (`ntp_wallpaper_provider_constants.h`).
pub const WALLPAPER_TYPE_COLOR: &str = "color";

/// `IsGradientColor(std::string_view)`
/// (`ntp_wallpaper_provider_util.cc`): بادئتا التدرج حرفيًا.
pub fn is_gradient_color(color: &str) -> bool {
    color.starts_with("linear-gradient(") || color.starts_with("radial-gradient(")
}

/// `class NTPWallpaperProvider` (`ntp_wallpaper_provider.h`).
/// `MaybeGetWallpaper(callback)` في الأصل؛ هنا الإرجاع مباشر
/// (حدّ موثق في رأس الملف) وبنفس دلالة `nullopt`.
pub trait NtpWallpaperProvider {
    fn is_eligible(&self) -> bool;
    fn maybe_get_wallpaper(&self) -> Option<OrderedDict>;
}

/// `class NTPCustomBackgroundDelegate`
/// (`ntp_custom_background_delegate.h`): أسئلة المنصة كما في
/// الأصل وبنفس الترتيب.
pub trait NtpCustomBackgroundDelegate {
    fn is_custom_image_background_enabled(&self) -> bool;
    fn get_custom_background_image_local_file_path(&self, url: &str) -> String;
    /// `GURL GetCustomBackgroundImageURL()` — نص الـspec هنا.
    fn get_custom_background_image_url(&self) -> String;

    fn is_color_background_enabled(&self) -> bool;
    fn get_color(&self) -> String;
    fn should_use_random_value(&self) -> bool;

    fn has_preferred_brave_background(&self) -> bool;
    fn get_preferred_brave_background(&self) -> OrderedDict;
}

/// `NTPUseYourOwnWallpaperProvider`
/// (`ntp_use_your_own_wallpaper_provider.{h,cc}`).
pub struct NtpUseYourOwnWallpaperProvider<'a> {
    custom_background_delegate: &'a dyn NtpCustomBackgroundDelegate,
}

impl<'a> NtpUseYourOwnWallpaperProvider<'a> {
    pub fn new(custom_background_delegate: &'a dyn NtpCustomBackgroundDelegate) -> Self {
        NtpUseYourOwnWallpaperProvider {
            custom_background_delegate,
        }
    }
}

impl NtpWallpaperProvider for NtpUseYourOwnWallpaperProvider<'_> {
    fn is_eligible(&self) -> bool {
        self.custom_background_delegate
            .is_custom_image_background_enabled()
    }

    fn maybe_get_wallpaper(&self) -> Option<OrderedDict> {
        let url = self
            .custom_background_delegate
            .get_custom_background_image_url();
        Some(
            OrderedDict::new()
                .set(IS_BACKGROUND_KEY, DictValue::Bool(true))
                .set(WALLPAPER_URL_KEY, DictValue::String(url))
                .set(
                    WALLPAPER_TYPE_KEY,
                    DictValue::String(WALLPAPER_TYPE_IMAGE.to_string()),
                )
                .set(
                    WALLPAPER_RANDOM_KEY,
                    DictValue::Bool(self.custom_background_delegate.should_use_random_value()),
                ),
        )
    }
}

/// `NTPGradientWallpaperProvider`
/// (`ntp_gradient_wallpaper_provider.{h,cc}`).
pub struct NtpGradientWallpaperProvider<'a> {
    custom_background_delegate: &'a dyn NtpCustomBackgroundDelegate,
}

impl<'a> NtpGradientWallpaperProvider<'a> {
    pub fn new(custom_background_delegate: &'a dyn NtpCustomBackgroundDelegate) -> Self {
        NtpGradientWallpaperProvider {
            custom_background_delegate,
        }
    }
}

impl NtpWallpaperProvider for NtpGradientWallpaperProvider<'_> {
    fn is_eligible(&self) -> bool {
        self.custom_background_delegate
            .is_color_background_enabled()
            && is_gradient_color(&self.custom_background_delegate.get_color())
    }

    fn maybe_get_wallpaper(&self) -> Option<OrderedDict> {
        // Gradients do not get a wallpaper type of their own; the renderer only
        // ever receives a CSS color string, so this reuses the color shape.
        Some(color_wallpaper_dict(self.custom_background_delegate))
    }
}

/// `NTPSolidColorWallpaperProvider`
/// (`ntp_solid_color_wallpaper_provider.{h,cc}`).
pub struct NtpSolidColorWallpaperProvider<'a> {
    custom_background_delegate: &'a dyn NtpCustomBackgroundDelegate,
}

impl<'a> NtpSolidColorWallpaperProvider<'a> {
    pub fn new(custom_background_delegate: &'a dyn NtpCustomBackgroundDelegate) -> Self {
        NtpSolidColorWallpaperProvider {
            custom_background_delegate,
        }
    }
}

impl NtpWallpaperProvider for NtpSolidColorWallpaperProvider<'_> {
    fn is_eligible(&self) -> bool {
        self.custom_background_delegate
            .is_color_background_enabled()
            && !is_gradient_color(&self.custom_background_delegate.get_color())
    }

    fn maybe_get_wallpaper(&self) -> Option<OrderedDict> {
        Some(color_wallpaper_dict(self.custom_background_delegate))
    }
}

/// حمولة اللون المشتركة حرفيًا بين مزوّدي التدرج واللون الصلب
/// في الأصل (نفس المفاتيح والقيم والترتيب في الملفين).
fn color_wallpaper_dict(delegate: &dyn NtpCustomBackgroundDelegate) -> OrderedDict {
    OrderedDict::new()
        .set(IS_BACKGROUND_KEY, DictValue::Bool(true))
        .set(WALLPAPER_COLOR_KEY, DictValue::String(delegate.get_color()))
        .set(
            WALLPAPER_TYPE_KEY,
            DictValue::String(WALLPAPER_TYPE_COLOR.to_string()),
        )
        .set(
            WALLPAPER_RANDOM_KEY,
            DictValue::Bool(delegate.should_use_random_value()),
        )
}

/// `NTPBraveBackgroundWallpaperProvider`
/// (`ntp_brave_background_wallpaper_provider.{h,cc}`).
/// الأصل يحتفظ بمرجع الخدمة ويسأل
/// `GetBackgroundImagesData()` عند كل `MaybeGetWallpaper`؛
/// هنا الاستعلام الحي نفسه دالة (`None` يقابل `nullptr`) لا
/// لقطة محسومة وقت البناء قد تَقدم (عيب-71 في المراجعة 2).
pub struct NtpBraveBackgroundWallpaperProvider<'a> {
    custom_background_delegate: &'a dyn NtpCustomBackgroundDelegate,
    get_background_images_data: &'a dyn Fn() -> Option<&'a NtpBackgroundImagesData>,
    view_counter_model: &'a ViewCounterModel,
}

impl<'a> NtpBraveBackgroundWallpaperProvider<'a> {
    pub fn new(
        custom_background_delegate: &'a dyn NtpCustomBackgroundDelegate,
        get_background_images_data: &'a dyn Fn() -> Option<&'a NtpBackgroundImagesData>,
        view_counter_model: &'a ViewCounterModel,
    ) -> Self {
        NtpBraveBackgroundWallpaperProvider {
            custom_background_delegate,
            get_background_images_data,
            view_counter_model,
        }
    }
}

impl NtpWallpaperProvider for NtpBraveBackgroundWallpaperProvider<'_> {
    fn is_eligible(&self) -> bool {
        true
    }

    fn maybe_get_wallpaper(&self) -> Option<OrderedDict> {
        if self
            .custom_background_delegate
            .has_preferred_brave_background()
        {
            let mut brave_background_dict = self
                .custom_background_delegate
                .get_preferred_brave_background();
            if !brave_background_dict.is_empty() {
                brave_background_dict.set_in_place(WALLPAPER_RANDOM_KEY, DictValue::Bool(false));
                return Some(brave_background_dict);
            }
            // The pinned photo's data is missing. Fall back to a random one below.
        }

        let background_images_data = (self.get_background_images_data)()?;

        let index = self.view_counter_model.current_wallpaper_image_index();
        if index < 0 || index as usize >= background_images_data.backgrounds.len() {
            // A component update can shrink `backgrounds` after `index` was chosen
            // against the previous count.
            return None;
        }

        let mut background_dict = background_images_data.get_background_at(index as usize);
        background_dict.set_in_place(WALLPAPER_RANDOM_KEY, DictValue::Bool(true));
        Some(background_dict)
    }
}

/// أيّ مزوّد اختاره الـselector — مقابل إرجاع مرجع المزوّد في
/// الأصل، بنفس أولوية الفحص.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SelectedWallpaperProvider {
    UseYourOwn,
    Gradient,
    SolidColor,
    BraveBackground,
}

/// `NTPWallpaperProviderSelector`
/// (`ntp_wallpaper_provider_selector.{h,cc}`): ترتيب وسائط
/// البنّاء وأولوية `GetWallpaperProvider` كما في الأصل —
/// UseYourOwn ثم Gradient ثم SolidColor ثم BraveBackground
/// دائمًا أخيرًا.
pub struct NtpWallpaperProviderSelector<'a> {
    use_your_own_wallpaper_provider: &'a dyn NtpWallpaperProvider,
    gradient_wallpaper_provider: &'a dyn NtpWallpaperProvider,
    solid_color_wallpaper_provider: &'a dyn NtpWallpaperProvider,
    brave_background_wallpaper_provider: &'a dyn NtpWallpaperProvider,
}

impl<'a> NtpWallpaperProviderSelector<'a> {
    pub fn new(
        use_your_own_wallpaper_provider: &'a dyn NtpWallpaperProvider,
        gradient_wallpaper_provider: &'a dyn NtpWallpaperProvider,
        solid_color_wallpaper_provider: &'a dyn NtpWallpaperProvider,
        brave_background_wallpaper_provider: &'a dyn NtpWallpaperProvider,
    ) -> Self {
        NtpWallpaperProviderSelector {
            use_your_own_wallpaper_provider,
            gradient_wallpaper_provider,
            solid_color_wallpaper_provider,
            brave_background_wallpaper_provider,
        }
    }

    /// `GetWallpaperProvider()`: أول مؤهل بترتيب الأصل؛
    /// BraveBackground هو الاحتياطي دائمًا.
    pub fn get_wallpaper_provider(&self) -> SelectedWallpaperProvider {
        if self.use_your_own_wallpaper_provider.is_eligible() {
            return SelectedWallpaperProvider::UseYourOwn;
        }
        if self.gradient_wallpaper_provider.is_eligible() {
            return SelectedWallpaperProvider::Gradient;
        }
        if self.solid_color_wallpaper_provider.is_eligible() {
            return SelectedWallpaperProvider::SolidColor;
        }
        SelectedWallpaperProvider::BraveBackground
    }

    /// المزوّد المختار نفسه لنداء `maybe_get_wallpaper`.
    pub fn selected_provider(&self) -> &dyn NtpWallpaperProvider {
        match self.get_wallpaper_provider() {
            SelectedWallpaperProvider::UseYourOwn => self.use_your_own_wallpaper_provider,
            SelectedWallpaperProvider::Gradient => self.gradient_wallpaper_provider,
            SelectedWallpaperProvider::SolidColor => self.solid_color_wallpaper_provider,
            SelectedWallpaperProvider::BraveBackground => self.brave_background_wallpaper_provider,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    // مقابل `FakeNTPCustomBackgroundDelegate` في اختبارات الأصل
    // بالقدر الذي تستعمله حالات selector.
    #[derive(Default)]
    struct FakeDelegate {
        custom_image_enabled: Cell<bool>,
        color_enabled: Cell<bool>,
        color: std::cell::RefCell<String>,
        random: Cell<bool>,
        has_preferred: Cell<bool>,
        preferred: std::cell::RefCell<OrderedDict>,
    }

    impl NtpCustomBackgroundDelegate for FakeDelegate {
        fn is_custom_image_background_enabled(&self) -> bool {
            self.custom_image_enabled.get()
        }
        fn get_custom_background_image_local_file_path(&self, _url: &str) -> String {
            String::new()
        }
        fn get_custom_background_image_url(&self) -> String {
            "chrome://custom-wallpaper/foo.jpg".to_string()
        }
        fn is_color_background_enabled(&self) -> bool {
            self.color_enabled.get()
        }
        fn get_color(&self) -> String {
            self.color.borrow().clone()
        }
        fn should_use_random_value(&self) -> bool {
            self.random.get()
        }
        fn has_preferred_brave_background(&self) -> bool {
            self.has_preferred.get()
        }
        fn get_preferred_brave_background(&self) -> OrderedDict {
            self.preferred.borrow().clone()
        }
    }

    struct Fixture {
        delegate: FakeDelegate,
        model: ViewCounterModel,
        data: Option<NtpBackgroundImagesData>,
    }

    impl Fixture {
        fn new() -> Self {
            Fixture {
                delegate: FakeDelegate::default(),
                model: ViewCounterModel::new(true),
                data: None,
            }
        }

        fn select(&self) -> SelectedWallpaperProvider {
            let use_your_own = NtpUseYourOwnWallpaperProvider::new(&self.delegate);
            let gradient = NtpGradientWallpaperProvider::new(&self.delegate);
            let solid = NtpSolidColorWallpaperProvider::new(&self.delegate);
            let get_data = || self.data.as_ref();
            let brave =
                NtpBraveBackgroundWallpaperProvider::new(&self.delegate, &get_data, &self.model);
            NtpWallpaperProviderSelector::new(&use_your_own, &gradient, &solid, &brave)
                .get_wallpaper_provider()
        }
    }

    // حالات `ntp_wallpaper_provider_util_unittest.cc` الست.
    #[test]
    fn is_gradient_color_for_linear_gradient() {
        assert!(is_gradient_color("linear-gradient(0deg, #ff0000, #0000ff)"));
    }

    #[test]
    fn is_gradient_color_for_radial_gradient() {
        assert!(is_gradient_color(
            "radial-gradient(circle, #ff0000, #0000ff)"
        ));
    }

    #[test]
    fn is_gradient_color_false_for_solid_color() {
        assert!(!is_gradient_color("#ff0000"));
    }

    #[test]
    fn is_gradient_color_false_for_empty_string() {
        assert!(!is_gradient_color(""));
    }

    #[test]
    fn is_gradient_color_false_when_prefix_is_not_at_the_start() {
        assert!(!is_gradient_color(
            "not-linear-gradient(0deg, #ff0000, #0000ff)"
        ));
    }

    #[test]
    fn is_gradient_color_true_for_bare_prefix() {
        assert!(is_gradient_color("linear-gradient("));
    }

    // حالات `ntp_wallpaper_provider_selector_unittest.cc` الست.
    #[test]
    fn selector_returns_brave_background_by_default() {
        assert_eq!(
            Fixture::new().select(),
            SelectedWallpaperProvider::BraveBackground
        );
    }

    #[test]
    fn selector_returns_use_your_own_when_set() {
        let fixture = Fixture::new();
        fixture.delegate.custom_image_enabled.set(true);
        assert_eq!(fixture.select(), SelectedWallpaperProvider::UseYourOwn);
    }

    #[test]
    fn selector_returns_gradient_when_set() {
        let fixture = Fixture::new();
        fixture.delegate.color_enabled.set(true);
        *fixture.delegate.color.borrow_mut() =
            "linear-gradient(0deg, #ff0000, #0000ff)".to_string();
        assert_eq!(fixture.select(), SelectedWallpaperProvider::Gradient);
    }

    #[test]
    fn selector_returns_solid_color_when_set() {
        let fixture = Fixture::new();
        fixture.delegate.color_enabled.set(true);
        *fixture.delegate.color.borrow_mut() = "#ff0000".to_string();
        assert_eq!(fixture.select(), SelectedWallpaperProvider::SolidColor);
    }

    #[test]
    fn selector_returns_use_your_own_over_gradient_when_both_eligible() {
        let fixture = Fixture::new();
        fixture.delegate.custom_image_enabled.set(true);
        fixture.delegate.color_enabled.set(true);
        *fixture.delegate.color.borrow_mut() =
            "linear-gradient(0deg, #ff0000, #0000ff)".to_string();
        assert_eq!(fixture.select(), SelectedWallpaperProvider::UseYourOwn);
    }

    #[test]
    fn selector_returns_use_your_own_over_solid_color_when_both_eligible() {
        let fixture = Fixture::new();
        fixture.delegate.custom_image_enabled.set(true);
        fixture.delegate.color_enabled.set(true);
        *fixture.delegate.color.borrow_mut() = "#ff0000".to_string();
        assert_eq!(fixture.select(), SelectedWallpaperProvider::UseYourOwn);
    }

    #[test]
    fn use_your_own_payload_matches_original() {
        let delegate = FakeDelegate::default();
        delegate.random.set(true);
        let provider = NtpUseYourOwnWallpaperProvider::new(&delegate);
        assert!(!provider.is_eligible());
        assert_eq!(
            provider.maybe_get_wallpaper().unwrap().entries(),
            [
                ("isBackground".to_string(), DictValue::Bool(true)),
                ("random".to_string(), DictValue::Bool(true)),
                ("type".to_string(), DictValue::String("image".to_string())),
                (
                    "wallpaperImageUrl".to_string(),
                    DictValue::String("chrome://custom-wallpaper/foo.jpg".to_string()),
                ),
            ]
        );
    }

    #[test]
    fn gradient_and_solid_color_payloads_match_original() {
        let delegate = FakeDelegate::default();
        delegate.color_enabled.set(true);
        *delegate.color.borrow_mut() = "linear-gradient(0deg, #ff0000, #0000ff)".to_string();
        let gradient = NtpGradientWallpaperProvider::new(&delegate);
        let solid = NtpSolidColorWallpaperProvider::new(&delegate);
        assert!(gradient.is_eligible());
        assert!(!solid.is_eligible());
        assert_eq!(
            gradient.maybe_get_wallpaper().unwrap().entries(),
            [
                ("isBackground".to_string(), DictValue::Bool(true)),
                ("random".to_string(), DictValue::Bool(false)),
                ("type".to_string(), DictValue::String("color".to_string())),
                (
                    "wallpaperColor".to_string(),
                    DictValue::String("linear-gradient(0deg, #ff0000, #0000ff)".to_string()),
                ),
            ]
        );
        *delegate.color.borrow_mut() = "#ff0000".to_string();
        assert!(!gradient.is_eligible());
        assert!(solid.is_eligible());
        assert_eq!(
            solid.maybe_get_wallpaper().unwrap().get("wallpaperColor"),
            Some(&DictValue::String("#ff0000".to_string()))
        );
    }

    #[test]
    fn brave_background_preferred_missing_and_random_paths() {
        let delegate = FakeDelegate::default();
        let model = ViewCounterModel::new(true);
        // بلا بيانات: nullopt كما في الأصل.
        let no_data = || None;
        let provider = NtpBraveBackgroundWallpaperProvider::new(&delegate, &no_data, &model);
        assert!(provider.is_eligible());
        assert_eq!(provider.maybe_get_wallpaper(), None);

        // مفضّلة موجودة: random=false.
        delegate.has_preferred.set(true);
        *delegate.preferred.borrow_mut() =
            OrderedDict::new().set("wallpaperImageUrl", DictValue::String("x".to_string()));
        let dict = provider.maybe_get_wallpaper().unwrap();
        assert_eq!(dict.get("random"), Some(&DictValue::Bool(false)));

        // مفضّلة فارغة: سقوط للعشوائي من البيانات، random=true.
        *delegate.preferred.borrow_mut() = OrderedDict::new();
        let data = NtpBackgroundImagesData::from_json(
            r#"{"schemaVersion":1,"images":[{"source":"a.webp","author":"Brave Software","link":"https://brave.com/"}]}"#,
            "/dir",
        );
        let get_data = || Some(&data);
        let provider = NtpBraveBackgroundWallpaperProvider::new(&delegate, &get_data, &model);
        let dict = provider.maybe_get_wallpaper().unwrap();
        assert_eq!(dict.get("random"), Some(&DictValue::Bool(true)));
        assert_eq!(
            dict.get("wallpaperImageUrl"),
            Some(&DictValue::String(
                "chrome://background-wallpaper/a.webp".to_string()
            ))
        );
    }
}
