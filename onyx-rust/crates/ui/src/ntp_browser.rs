// Copyright (c) 2020 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at http://mozilla.org/MPL/2.0/.

//! ثوابت وقرارات `components/ntp_background_images/browser/`
//! الصغيرة — ترجمة حرفية إلى Rust من brave-core 1.104.1، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (MPL 2.0)، وفق
//! SPEC-AR.md بنود 13–17.
//!
//! خريطة الأصل ← Rust:
//! - `browser/features.{h,cc}` → [`features`] (الـfeatureان
//!   والبارامترات الثلاثة بقيمها الافتراضية وأسمائها).
//! - `browser/switches.h` → [`switches`].
//! - `browser/url_constants.h` → ثوابت هذا الملف بترتيب الأصل.
//! - `browser/ntp_p3a_util.{h,cc}` →
//!   [`record_sponsored_images_enabled_p3a`] (قرار القيمة واسم
//!   الـhistogram؛ الإرسال الفعلي حدّ Chromium أدناه).
//! - `browser/component_ready_callback.h` →
//!   [`ComponentReadyCallback`] (شكل الـcallback فقط).
//! - `buildflags/buildflags.gni` → [`enable_custom_background`].
//!
//! حدود Chromium (عيوب مطابقة صريحة): `base::FeatureList` وربط
//! البارامترات بالتجارب الميدانية، و`UMA_HISTOGRAM_BOOLEAN`،
//! و`base::RepeatingCallback`/`base::FilePath` ليست في اللقطة؛
//! القيم الافتراضية والأسماء والفروع حرفية والربط الفعلي غير
//! مترجم. `BASE_FEATURE(kCenterNttCtaButton, ...)` في الأصل بلا
//! سلسلة اسم صريحة (الاسم يشتقه ماكرو Chromium غير الموجود في
//! اللقطة) فسجلناه `None` ولم نخترع اسمًا. لا اختبارات أصلية
//! مباشرة لهذه الملفات؛ الاختبارات تثبّت نص الأصل.

/// `buildflags/buildflags.gni`:
/// `enable_custom_background = is_win || is_mac || is_linux`.
pub fn enable_custom_background(is_win: bool, is_mac: bool, is_linux: bool) -> bool {
    is_win || is_mac || is_linux
}

/// `component_ready_callback.h`:
/// `base::RepeatingCallback<void(const base::FilePath& install_path)>`.
/// مملوك قابل للنسخ والنداء المتكرر كما الأصل (`Rc` هنا؛
/// أصلحت المراجعة 2 صورة `&dyn Fn` المقترضة، عيب-65). المسار
/// هنا `&str` (UTF-8)؛ `base::FilePath` بترميزه الأصلي حدّ
/// Chromium غير مترجم.
pub type ComponentReadyCallback = std::rc::Rc<dyn Fn(&str)>;

/// `browser/features.{h,cc}` — `ntp_background_images::features`.
pub mod features {
    use std::time::Duration;

    /// تعريف feature كما في `BASE_FEATURE`: الاسم الصريح إن وُجد
    /// في الأصل، وحالة التفعيل الافتراضية.
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct Feature {
        pub name: Option<&'static str>,
        pub enabled_by_default: bool,
    }

    /// بارامتر feature كما في `base::FeatureParam<T>`: مرتبط
    /// بالـfeature، باسمه وقيمته الافتراضية.
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct FeatureParam<T> {
        pub feature: &'static Feature,
        pub name: &'static str,
        pub default_value: T,
    }

    /// `kBraveNTPNewTabTakeoverWallpaper`:
    /// `BASE_FEATURE(..., "BraveNTPBrandedWallpaper",
    /// base::FEATURE_ENABLED_BY_DEFAULT)`.
    pub const BRAVE_NTP_NEW_TAB_TAKEOVER_WALLPAPER: Feature = Feature {
        name: Some("BraveNTPBrandedWallpaper"),
        enabled_by_default: true,
    };

    /// `kCenterNttCtaButton`:
    /// `BASE_FEATURE(kCenterNttCtaButton,
    /// base::FEATURE_DISABLED_BY_DEFAULT)` — بلا اسم صريح في
    /// الأصل.
    pub const CENTER_NTT_CTA_BUTTON: Feature = Feature {
        name: None,
        enabled_by_default: false,
    };

    /// `kInitialCountToNewTabTakeoverWallpaper`:
    /// "The branded wallpaper will initially be displayed on the
    /// nth new tab. The minimum value is 1."
    pub const INITIAL_COUNT_TO_NEW_TAB_TAKEOVER_WALLPAPER: FeatureParam<i32> = FeatureParam {
        feature: &BRAVE_NTP_NEW_TAB_TAKEOVER_WALLPAPER,
        name: "initial_count_to_branded_wallpaper",
        default_value: 2,
    };

    /// `kCountToNewTabTakeoverWallpaper`:
    /// "After the initial display, the branded wallpaper will be
    /// shown on every nth new tab. The minimum value is 1."
    pub const COUNT_TO_NEW_TAB_TAKEOVER_WALLPAPER: FeatureParam<i32> = FeatureParam {
        feature: &BRAVE_NTP_NEW_TAB_TAKEOVER_WALLPAPER,
        name: "count_to_branded_wallpaper",
        default_value: 3,
    };

    /// `kResetCounterAfter`:
    /// "The counter that tracks the display of the branded
    /// wallpaper on nth tabs will be reset after the specified
    /// duration has elapsed while sponsored content is enabled."
    /// الافتراضي `base::Days(1)`.
    pub const RESET_COUNTER_AFTER: FeatureParam<Duration> = FeatureParam {
        feature: &BRAVE_NTP_NEW_TAB_TAKEOVER_WALLPAPER,
        name: "reset_counter_after",
        default_value: Duration::from_secs(24 * 60 * 60),
    };
}

/// `browser/switches.h` — `ntp_background_images::switches`.
pub mod switches {
    /// `kOverrideSponsoredImagesComponentPath`:
    /// "Optional testing override of the sponsored images
    /// component's path."
    pub const OVERRIDE_SPONSORED_IMAGES_COMPONENT_PATH: &str =
        "ntp-sponsored-images-component-path";
}

// `browser/url_constants.h` — بترتيب الأصل حرفيًا.

/// `kBackgroundWallpaperHost`.
pub const BACKGROUND_WALLPAPER_HOST: &str = "background-wallpaper";
/// `kNewTabTakeoverWallpaperHost`.
pub const NEW_TAB_TAKEOVER_WALLPAPER_HOST: &str = "branded-wallpaper";
/// `kSponsoredImagesPath`.
pub const SPONSORED_IMAGES_PATH: &str = "sponsored-images/";

/// `kSponsoredSiteImageHost`.
pub const SPONSORED_SITE_IMAGE_HOST: &str = "sponsored-site-image";

/// `kCustomWallpaperHost`.
pub const CUSTOM_WALLPAPER_HOST: &str = "custom-wallpaper";
/// `kCustomWallpaperURL`.
pub const CUSTOM_WALLPAPER_URL: &str = "chrome://custom-wallpaper/";

/// `kCampaignsKey`.
pub const CAMPAIGNS_KEY: &str = "campaigns";

/// `kLogoKey`.
pub const LOGO_KEY: &str = "logo";

/// `kCampaignIdKey`.
pub const CAMPAIGN_ID_KEY: &str = "campaignId";
/// `kCampaignTypeKey`.
pub const CAMPAIGN_TYPE_KEY: &str = "type";
/// `kCampaignMetricsKey`.
pub const CAMPAIGN_METRICS_KEY: &str = "metrics";

/// `kImagesKey`.
pub const IMAGES_KEY: &str = "images";
/// `kIsBackgroundKey`.
pub const IS_BACKGROUND_KEY: &str = "isBackground";
/// `kImageSourceKey`.
pub const IMAGE_SOURCE_KEY: &str = "source";
/// `kImageAuthorKey`.
pub const IMAGE_AUTHOR_KEY: &str = "author";
/// `kImageLinkKey`.
pub const IMAGE_LINK_KEY: &str = "link";

/// `kDestinationURLKey`.
pub const DESTINATION_URL_KEY: &str = "destinationUrl";
/// `kCompanyNameKey`.
pub const COMPANY_NAME_KEY: &str = "companyName";

/// `kCreativeInstanceIDKey`.
pub const CREATIVE_INSTANCE_ID_KEY: &str = "creativeInstanceId";
/// `kWallpaperIDKey`.
pub const WALLPAPER_ID_KEY: &str = "wallpaperId";

/// `kIsSponsoredKey`.
pub const IS_SPONSORED_KEY: &str = "isSponsored";
/// `kWallpaperURLKey`.
pub const WALLPAPER_URL_KEY: &str = "wallpaperImageUrl";
/// `kWallpaperFilePathKey`.
pub const WALLPAPER_FILE_PATH_KEY: &str = "wallpaperImagePath";
/// `kWallpaperColorKey`.
pub const WALLPAPER_COLOR_KEY: &str = "wallpaperColor";
/// `kWallpaperMetricTypeKey`.
pub const WALLPAPER_METRIC_TYPE_KEY: &str = "metricType";
/// `kWallpaperTypeKey`.
pub const WALLPAPER_TYPE_KEY: &str = "type";
/// `kShouldDisplayNewTabTakeoverDisclosureKey`.
pub const SHOULD_DISPLAY_NEW_TAB_TAKEOVER_DISCLOSURE_KEY: &str =
    "shouldDisplayNewTabTakeoverDisclosure";
/// `kWallpaperRandomKey`.
pub const WALLPAPER_RANDOM_KEY: &str = "random";
/// `kWallpaperFocalPointXKey`.
pub const WALLPAPER_FOCAL_POINT_X_KEY: &str = "wallpaperFocalPointX";
/// `kWallpaperFocalPointYKey`.
pub const WALLPAPER_FOCAL_POINT_Y_KEY: &str = "wallpaperFocalPointY";
/// `kImageKey`.
pub const IMAGE_KEY: &str = "image";
/// `kImagePathKey`.
pub const IMAGE_PATH_KEY: &str = "imagePath";
/// `kLogoDestinationURLPath`.
pub const LOGO_DESTINATION_URL_PATH: &str = "logo.destinationUrl";
/// `kLogoImagePath`.
pub const LOGO_IMAGE_PATH: &str = "logo.imagePath";

/// `kAltKey`.
pub const ALT_KEY: &str = "alt";

/// `kSchemaVersionKey`.
pub const SCHEMA_VERSION_KEY: &str = "schemaVersion";

/// قرار `RecordSponsoredImagesEnabledP3A(const PrefService*)`
/// (`browser/ntp_p3a_util.cc`): اسم الـhistogram والقيمة كما في
/// الأصل. الأصل يبدأ بـ`CHECK(prefs)` و`static_assert(
/// BUILDFLAG(ENABLE_BRAVE_ADS))` في الهيدر؛ الإرسال الفعلي
/// بـ`UMA_HISTOGRAM_BOOLEAN` حدّ Chromium غير مترجم.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SponsoredImagesEnabledP3a {
    pub histogram_name: &'static str,
    pub is_sponsored_image_enabled: bool,
}

/// مدخلات قرار P3A المحسومة من حدّ Chromium: وجود `prefs`
/// (`CHECK(prefs)` ببند 19) وقيمتا الـprefين
/// بترتيب قراءة الأصل (`kNewTabPageShowBackgroundImage` ثم
/// `brave_ads::prefs::kSponsoredEnabled`، و`&&` قصيرة الدائرة
/// في الأصل فلا تُقرأ الثانية إن كانت الأولى false — هنا
/// القيمتان محسومتان قبل النداء، عيب حدّ موثق).
pub fn record_sponsored_images_enabled_p3a(
    prefs_present: bool,
    show_background_image: bool,
    sponsored_enabled: bool,
) -> SponsoredImagesEnabledP3a {
    // CHECK(prefs) في الأصل: إيقاف فوري ببند 19. الفرع مستحيل
    // في الاستعمال السليم (المستدعي يمرر PrefService البروفايل
    // دائمًا)؛ غيابه خطأ برمجي لا خطأ تشغيل عادي.
    assert!(prefs_present, "CHECK(prefs)");
    SponsoredImagesEnabledP3a {
        histogram_name: "Brave.NTP.SponsoredMediaType",
        is_sponsored_image_enabled: show_background_image && sponsored_enabled,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn enable_custom_background_matches_gni() {
        assert!(enable_custom_background(true, false, false));
        assert!(enable_custom_background(false, true, false));
        assert!(enable_custom_background(false, false, true));
        assert!(!enable_custom_background(false, false, false));
    }

    #[test]
    fn features_match_original() {
        assert_eq!(
            features::BRAVE_NTP_NEW_TAB_TAKEOVER_WALLPAPER,
            features::Feature {
                name: Some("BraveNTPBrandedWallpaper"),
                enabled_by_default: true,
            }
        );
        assert_eq!(
            features::CENTER_NTT_CTA_BUTTON,
            features::Feature {
                name: None,
                enabled_by_default: false,
            }
        );
        assert_eq!(
            features::INITIAL_COUNT_TO_NEW_TAB_TAKEOVER_WALLPAPER.name,
            "initial_count_to_branded_wallpaper"
        );
        assert_eq!(
            features::INITIAL_COUNT_TO_NEW_TAB_TAKEOVER_WALLPAPER.default_value,
            2
        );
        assert_eq!(
            features::COUNT_TO_NEW_TAB_TAKEOVER_WALLPAPER.name,
            "count_to_branded_wallpaper"
        );
        assert_eq!(
            features::COUNT_TO_NEW_TAB_TAKEOVER_WALLPAPER.default_value,
            3
        );
        assert_eq!(features::RESET_COUNTER_AFTER.name, "reset_counter_after");
        assert_eq!(
            features::RESET_COUNTER_AFTER.default_value,
            Duration::from_secs(86_400)
        );
        // البارامترات الثلاثة مرتبطة بنفس الـfeature في الأصل.
        assert!(std::ptr::eq(
            features::INITIAL_COUNT_TO_NEW_TAB_TAKEOVER_WALLPAPER.feature,
            &features::BRAVE_NTP_NEW_TAB_TAKEOVER_WALLPAPER
        ));
        assert!(std::ptr::eq(
            features::COUNT_TO_NEW_TAB_TAKEOVER_WALLPAPER.feature,
            &features::BRAVE_NTP_NEW_TAB_TAKEOVER_WALLPAPER
        ));
        assert!(std::ptr::eq(
            features::RESET_COUNTER_AFTER.feature,
            &features::BRAVE_NTP_NEW_TAB_TAKEOVER_WALLPAPER
        ));
    }

    #[test]
    fn switches_match_original() {
        assert_eq!(
            switches::OVERRIDE_SPONSORED_IMAGES_COMPONENT_PATH,
            "ntp-sponsored-images-component-path"
        );
    }

    #[test]
    fn url_constants_match_original_in_order() {
        assert_eq!(
            [
                BACKGROUND_WALLPAPER_HOST,
                NEW_TAB_TAKEOVER_WALLPAPER_HOST,
                SPONSORED_IMAGES_PATH,
                SPONSORED_SITE_IMAGE_HOST,
                CUSTOM_WALLPAPER_HOST,
                CUSTOM_WALLPAPER_URL,
                CAMPAIGNS_KEY,
                LOGO_KEY,
                CAMPAIGN_ID_KEY,
                CAMPAIGN_TYPE_KEY,
                CAMPAIGN_METRICS_KEY,
                IMAGES_KEY,
                IS_BACKGROUND_KEY,
                IMAGE_SOURCE_KEY,
                IMAGE_AUTHOR_KEY,
                IMAGE_LINK_KEY,
                DESTINATION_URL_KEY,
                COMPANY_NAME_KEY,
                CREATIVE_INSTANCE_ID_KEY,
                WALLPAPER_ID_KEY,
                IS_SPONSORED_KEY,
                WALLPAPER_URL_KEY,
                WALLPAPER_FILE_PATH_KEY,
                WALLPAPER_COLOR_KEY,
                WALLPAPER_METRIC_TYPE_KEY,
                WALLPAPER_TYPE_KEY,
                SHOULD_DISPLAY_NEW_TAB_TAKEOVER_DISCLOSURE_KEY,
                WALLPAPER_RANDOM_KEY,
                WALLPAPER_FOCAL_POINT_X_KEY,
                WALLPAPER_FOCAL_POINT_Y_KEY,
                IMAGE_KEY,
                IMAGE_PATH_KEY,
                LOGO_DESTINATION_URL_PATH,
                LOGO_IMAGE_PATH,
                ALT_KEY,
                SCHEMA_VERSION_KEY,
            ],
            [
                "background-wallpaper",
                "branded-wallpaper",
                "sponsored-images/",
                "sponsored-site-image",
                "custom-wallpaper",
                "chrome://custom-wallpaper/",
                "campaigns",
                "logo",
                "campaignId",
                "type",
                "metrics",
                "images",
                "isBackground",
                "source",
                "author",
                "link",
                "destinationUrl",
                "companyName",
                "creativeInstanceId",
                "wallpaperId",
                "isSponsored",
                "wallpaperImageUrl",
                "wallpaperImagePath",
                "wallpaperColor",
                "metricType",
                "type",
                "shouldDisplayNewTabTakeoverDisclosure",
                "random",
                "wallpaperFocalPointX",
                "wallpaperFocalPointY",
                "image",
                "imagePath",
                "logo.destinationUrl",
                "logo.imagePath",
                "alt",
                "schemaVersion",
            ]
        );
    }

    #[test]
    fn p3a_decision_matches_original() {
        for (show, sponsored, expected) in [
            (true, true, true),
            (true, false, false),
            (false, true, false),
            (false, false, false),
        ] {
            let record = record_sponsored_images_enabled_p3a(true, show, sponsored);
            assert_eq!(record.histogram_name, "Brave.NTP.SponsoredMediaType");
            assert_eq!(record.is_sponsored_image_enabled, expected);
        }
    }

    #[test]
    #[should_panic(expected = "CHECK(prefs)")]
    fn p3a_null_prefs_check_stops_immediately() {
        // بند 19: CHECK(prefs) إيقاف فوري لا قيمة هادئة.
        let _ = record_sponsored_images_enabled_p3a(false, true, true);
    }

    #[test]
    fn component_ready_callback_is_owned_and_repeatable() {
        // RepeatingCallback في الأصل: نسخ ونداء متكرر.
        let calls = std::rc::Rc::new(std::cell::Cell::new(0));
        let counter = std::rc::Rc::clone(&calls);
        let callback: ComponentReadyCallback =
            std::rc::Rc::new(move |_path: &str| counter.set(counter.get() + 1));
        let cloned = std::rc::Rc::clone(&callback);
        callback("/installed");
        cloned("/installed");
        assert_eq!(calls.get(), 2);
    }
}
