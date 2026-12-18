// Copyright (c) 2025 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! `components/ntp_background_images/common/` كاملة — ترجمة حرفية
//! إلى Rust من brave-core 1.104.1، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (MPL 2.0)، وفق
//! SPEC-AR.md بنود 13–17: القيم والترتيب والفروع كما في الأصل
//! بالحرف، وما لا يُترجم حرفيًا عيب مطابقة صريح لا تقريب.
//!
//! خريطة الأصل ← Rust (كل ملفات `common/` في BUILD.gn):
//! - `infobar_constants.h` → [`NEW_TAB_TAKEOVER_INFOBAR_REMAINING_DISPLAY_COUNT_THRESHOLD`]
//! - `new_tab_takeover_disclosure_constants.h` →
//!   [`NEW_TAB_TAKEOVER_DISCLOSURE_TOOLTIP_REMAINING_DISPLAY_COUNT_THRESHOLD`]
//! - `pref_names.h` → وحدة [`prefs`] (الأسماء الأربعة الأولى)
//! - `view_counter_pref_names.h` → وحدة [`prefs`] (الأسماء الثلاثة الأخيرة)
//! - `url_constants.h` → [`NEW_TAB_TAKEOVER_LEARN_MORE_LINK_URL`]
//! - `view_counter_pref_registry.{h,cc}` →
//!   [`register_local_state_prefs`], [`register_profile_prefs`],
//!   [`register_profile_prefs_for_migration`],
//!   [`migrate_obsolete_profile_prefs`] وثوابت الـprefs المهجورة
//!   الستة الخاصة بالملف.
//! - `BUILD.gn`/`DEPS` ملفا بناء لا منطق فيهما؛ شرط
//!   `enable_brave_ads` فيهما هو نفسه شرط
//!   `BUILDFLAG(ENABLE_BRAVE_ADS)` في `.cc` ويُمثَّل مدخلًا
//!   صريحًا `enable_brave_ads` أدناه.
//!
//! حدّ Chromium (عيب مطابقة صريح، لا يُخفى): `PrefRegistrySimple`
//! و`PrefRegistrySyncable` و`PrefService` ليست في لقطة brave-core،
//! فالتسجيل والترحيل هنا خطط كتابة مرتبة بنفس ترتيب استدعاءات
//! الأصل وقيمها، لا تنفيذ قراءة/كتابة فعلي في مخزن prefs. اسم
//! `brave_ads::prefs::kSponsoredEnabled` مأخوذ حرفيًا من
//! `components/brave_ads/core/public/prefs/pref_names.h:31` في
//! اللقطة نفسها. لا اختبارات أصلية لهذه الوحدة في الشجرة
//! (`common/` بلا `*_unittest.cc`)؛ الاختبارات أدناه تثبّت القيم
//! والترتيب والفروع من نص الأصل مباشرة.

/// `kNewTabTakeoverInfobarRemainingDisplayCountThreshold`
/// (`common/infobar_constants.h`).
pub const NEW_TAB_TAKEOVER_INFOBAR_REMAINING_DISPLAY_COUNT_THRESHOLD: i32 = 5;

/// `kNewTabTakeoverDisclosureTooltipRemainingDisplayCountThreshold`
/// (`common/new_tab_takeover_disclosure_constants.h`).
pub const NEW_TAB_TAKEOVER_DISCLOSURE_TOOLTIP_REMAINING_DISPLAY_COUNT_THRESHOLD: i32 = 5;

/// `kNewTabTakeoverLearnMoreLinkUrl` (`common/url_constants.h`).
/// نطاق Brave باقٍ حرفيًا حتى يقوم مقابلنا (SPEC-AR.md بند 6).
pub const NEW_TAB_TAKEOVER_LEARN_MORE_LINK_URL: &str =
    "https://support.brave.app/hc/en-us/articles/35182999599501";

/// أسماء الـprefs: `ntp_background_images::prefs` في الأصل، من
/// `common/pref_names.h` ثم `common/view_counter_pref_names.h`
/// بنفس ترتيب الملفين.
pub mod prefs {
    /// `kNewTabTakeoverNotificationDismissed` (`pref_names.h`).
    pub const NEW_TAB_TAKEOVER_NOTIFICATION_DISMISSED: &str =
        "brave.branded_wallpaper_notification_dismissed";
    /// `kNewTabPageShowBackgroundImage` (`pref_names.h`).
    pub const NEW_TAB_PAGE_SHOW_BACKGROUND_IMAGE: &str = "brave.new_tab_page.show_background_image";
    /// `kNewTabTakeoverInfobarRemainingDisplayCount` (`pref_names.h`).
    pub const NEW_TAB_TAKEOVER_INFOBAR_REMAINING_DISPLAY_COUNT: &str =
        "brave.new_tab_page.new_tab_takeover_infobar_remaining_display_count";
    /// `kNewTabTakeoverDisclosureTooltipRemainingDisplayCount`
    /// (`pref_names.h`؛ سلسلتان متجاورتان في الأصل).
    pub const NEW_TAB_TAKEOVER_DISCLOSURE_TOOLTIP_REMAINING_DISPLAY_COUNT: &str =
        "brave.new_tab_page.new_tab_takeover_disclosure_tooltip_remaining_display_count";
    /// `kNewTabsCreated` (`view_counter_pref_names.h`).
    pub const NEW_TABS_CREATED: &str = "brave.new_tab_page.p3a_new_tabs_created";
    /// `kNewTabsCreatedDaily` (`view_counter_pref_names.h`).
    pub const NEW_TABS_CREATED_DAILY: &str = "brave.new_tab_page.p3a_new_tabs_created_daily";
    /// `kSponsoredNewTabsCreated` (`view_counter_pref_names.h`).
    pub const SPONSORED_NEW_TABS_CREATED: &str =
        "brave.new_tab_page.p3a_sponsored_new_tabs_created";
}

/// `brave_ads::prefs::kSponsoredEnabled`
/// (`components/brave_ads/core/public/prefs/pref_names.h:31`) —
/// يُكتب في ترحيل 08/2026 عند تفعيل brave_ads فقط.
pub const BRAVE_ADS_SPONSORED_ENABLED_PREF: &str = "brave.brave_ads.sponsored.enabled";

// الثوابت المهجورة الخاصة بـ`view_counter_pref_registry.cc`
// (namespace مجهولة في الأصل)، بنفس الترتيب وتواريخ الإضافة.

// Added 09/2023. `kCountToNewTabTakeoverWallpaperPref`.
const COUNT_TO_NEW_TAB_TAKEOVER_WALLPAPER_PREF: &str = "brave.count_to_branded_wallpaper";

// Added 05/2025. `kNewTabTakeoverInfobarShowCount`.
// Migration was needed for the following reasons:
// - Reset the counter as the infobar was incorrectly displayed due to a bug
// - Changed preference name as part of using 'display' instead of 'show'
const NEW_TAB_TAKEOVER_INFOBAR_SHOW_COUNT: &str =
    "brave.new_tab_page.new_tab_takeover_infobar_show_count";

// Added 11/2025. `kNewTabPageSuperReferralThemesOption`.
const NEW_TAB_PAGE_SUPER_REFERRAL_THEMES_OPTION: &str =
    "brave.new_tab_page.super_referral_themes_option";

// Added 08/2026. `kObsoleteNewTabPageShowSponsoredImages`.
const OBSOLETE_NEW_TAB_PAGE_SHOW_SPONSORED_IMAGES: &str =
    "brave.new_tab_page.show_branded_background_image";
// Added 08/2026. `kObsoleteNewTabPageShowSponsoredSites`.
const OBSOLETE_NEW_TAB_PAGE_SHOW_SPONSORED_SITES: &str = "brave.new_tab_page.show_sponsored_sites";

// Added 09/2026. `kObsoleteNewTabPageSponsoredImagesSurveyPanelist`.
const OBSOLETE_NEW_TAB_PAGE_SPONSORED_IMAGES_SURVEY_PANELIST: &str =
    "brave.new_tab_page.sponsored_images.survey_panelist";

/// نوع الـpref وقيمته الافتراضية كما في استدعاءات
/// `Register*Pref` في الأصل. `List` و`Dictionary` بلا قيمة
/// افتراضية صريحة في الأصل (افتراضي Chromium فارغ).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PrefDefault {
    Boolean(bool),
    Integer(i32),
    List,
    Dictionary,
    String(&'static str),
}

/// تسجيل pref واحد: الاسم والنوع/الافتراضي.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PrefRegistration {
    pub name: &'static str,
    pub default: PrefDefault,
}

/// `RegisterLocalStatePrefs(PrefRegistrySimple*)`
/// (`view_counter_pref_registry.cc`): خطوات التسجيل بترتيب الأصل.
pub fn register_local_state_prefs() -> [PrefRegistration; 2] {
    [
        PrefRegistration {
            name: prefs::NEW_TABS_CREATED,
            default: PrefDefault::List,
        },
        PrefRegistration {
            name: prefs::SPONSORED_NEW_TABS_CREATED,
            default: PrefDefault::List,
        },
    ]
}

/// `RegisterProfilePrefs(PrefRegistrySyncable*)`
/// (`view_counter_pref_registry.cc`): خطوات التسجيل بترتيب الأصل.
pub fn register_profile_prefs() -> [PrefRegistration; 5] {
    [
        PrefRegistration {
            name: prefs::NEW_TAB_TAKEOVER_NOTIFICATION_DISMISSED,
            default: PrefDefault::Boolean(false),
        },
        PrefRegistration {
            name: prefs::NEW_TAB_PAGE_SHOW_BACKGROUND_IMAGE,
            default: PrefDefault::Boolean(true),
        },
        PrefRegistration {
            name: prefs::NEW_TAB_TAKEOVER_INFOBAR_REMAINING_DISPLAY_COUNT,
            default: PrefDefault::Integer(
                NEW_TAB_TAKEOVER_INFOBAR_REMAINING_DISPLAY_COUNT_THRESHOLD,
            ),
        },
        PrefRegistration {
            name: prefs::NEW_TAB_TAKEOVER_DISCLOSURE_TOOLTIP_REMAINING_DISPLAY_COUNT,
            default: PrefDefault::Integer(
                NEW_TAB_TAKEOVER_DISCLOSURE_TOOLTIP_REMAINING_DISPLAY_COUNT_THRESHOLD,
            ),
        },
        PrefRegistration {
            name: prefs::NEW_TABS_CREATED_DAILY,
            default: PrefDefault::List,
        },
    ]
}

/// `RegisterProfilePrefsForMigration(PrefRegistrySyncable*)`
/// (`view_counter_pref_registry.cc`): خطوات التسجيل بترتيب الأصل
/// وتواريخ إضافتها.
pub fn register_profile_prefs_for_migration() -> [PrefRegistration; 6] {
    [
        // Added 09/2023.
        PrefRegistration {
            name: COUNT_TO_NEW_TAB_TAKEOVER_WALLPAPER_PREF,
            default: PrefDefault::Integer(0),
        },
        // Added 05/2025.
        PrefRegistration {
            name: NEW_TAB_TAKEOVER_INFOBAR_SHOW_COUNT,
            default: PrefDefault::Integer(0),
        },
        // Added 11/2025.
        PrefRegistration {
            name: NEW_TAB_PAGE_SUPER_REFERRAL_THEMES_OPTION,
            default: PrefDefault::Integer(0),
        },
        // Added 08/2026.
        PrefRegistration {
            name: OBSOLETE_NEW_TAB_PAGE_SHOW_SPONSORED_IMAGES,
            default: PrefDefault::Boolean(true),
        },
        PrefRegistration {
            name: OBSOLETE_NEW_TAB_PAGE_SHOW_SPONSORED_SITES,
            default: PrefDefault::Boolean(true),
        },
        // Added 09/2026.
        PrefRegistration {
            name: OBSOLETE_NEW_TAB_PAGE_SPONSORED_IMAGES_SURVEY_PANELIST,
            default: PrefDefault::Boolean(false),
        },
    ]
}

/// كتابة واحدة في خطة الترحيل، بترتيب تنفيذ الأصل.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PrefWrite {
    /// `prefs->ClearPref(name)`.
    ClearPref(&'static str),
    /// `prefs->SetBoolean(name, value)`.
    SetBoolean(&'static str, bool),
}

/// مدخلات `MigrateObsoleteProfilePrefs(PrefService*)` المحسومة من
/// حدّ Chromium: `HasPrefPath`/`GetBoolean` للـprefين المهجورين
/// 08/2026، وعلم البناء `BUILDFLAG(ENABLE_BRAVE_ADS)`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MigrateObsoleteProfilePrefsInputs {
    pub enable_brave_ads: bool,
    pub has_obsolete_show_sponsored_images: bool,
    pub has_obsolete_show_sponsored_sites: bool,
    pub obsolete_show_sponsored_images: bool,
    pub obsolete_show_sponsored_sites: bool,
}

/// `MigrateObsoleteProfilePrefs(PrefService*)`
/// (`view_counter_pref_registry.cc`): خطة الكتابة بترتيب الأصل
/// وفروعه حرفيًا — كتابة `kSponsoredEnabled` داخل
/// `#if BUILDFLAG(ENABLE_BRAVE_ADS)` وبشرط وجود أحد المسارين،
/// وقيمتها AND القيمتين، وتقع قبل مسح الـprefين المهجورين.
pub fn migrate_obsolete_profile_prefs(inputs: MigrateObsoleteProfilePrefsInputs) -> Vec<PrefWrite> {
    let mut writes = Vec::with_capacity(7);
    // Added 09/2023.
    writes.push(PrefWrite::ClearPref(
        COUNT_TO_NEW_TAB_TAKEOVER_WALLPAPER_PREF,
    ));
    // Added 05/2025.
    writes.push(PrefWrite::ClearPref(NEW_TAB_TAKEOVER_INFOBAR_SHOW_COUNT));
    // Added 11/2025.
    writes.push(PrefWrite::ClearPref(
        NEW_TAB_PAGE_SUPER_REFERRAL_THEMES_OPTION,
    ));
    // Added 08/2026.
    if inputs.enable_brave_ads
        && (inputs.has_obsolete_show_sponsored_images || inputs.has_obsolete_show_sponsored_sites)
    {
        writes.push(PrefWrite::SetBoolean(
            BRAVE_ADS_SPONSORED_ENABLED_PREF,
            inputs.obsolete_show_sponsored_images && inputs.obsolete_show_sponsored_sites,
        ));
    }
    writes.push(PrefWrite::ClearPref(
        OBSOLETE_NEW_TAB_PAGE_SHOW_SPONSORED_IMAGES,
    ));
    writes.push(PrefWrite::ClearPref(
        OBSOLETE_NEW_TAB_PAGE_SHOW_SPONSORED_SITES,
    ));
    // Added 09/2026.
    writes.push(PrefWrite::ClearPref(
        OBSOLETE_NEW_TAB_PAGE_SPONSORED_IMAGES_SURVEY_PANELIST,
    ));
    writes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_match_original() {
        assert_eq!(
            NEW_TAB_TAKEOVER_INFOBAR_REMAINING_DISPLAY_COUNT_THRESHOLD,
            5
        );
        assert_eq!(
            NEW_TAB_TAKEOVER_DISCLOSURE_TOOLTIP_REMAINING_DISPLAY_COUNT_THRESHOLD,
            5
        );
        assert_eq!(
            NEW_TAB_TAKEOVER_LEARN_MORE_LINK_URL,
            "https://support.brave.app/hc/en-us/articles/35182999599501"
        );
    }

    #[test]
    fn pref_names_match_original_in_order() {
        assert_eq!(
            [
                prefs::NEW_TAB_TAKEOVER_NOTIFICATION_DISMISSED,
                prefs::NEW_TAB_PAGE_SHOW_BACKGROUND_IMAGE,
                prefs::NEW_TAB_TAKEOVER_INFOBAR_REMAINING_DISPLAY_COUNT,
                prefs::NEW_TAB_TAKEOVER_DISCLOSURE_TOOLTIP_REMAINING_DISPLAY_COUNT,
                prefs::NEW_TABS_CREATED,
                prefs::NEW_TABS_CREATED_DAILY,
                prefs::SPONSORED_NEW_TABS_CREATED,
            ],
            [
                "brave.branded_wallpaper_notification_dismissed",
                "brave.new_tab_page.show_background_image",
                "brave.new_tab_page.new_tab_takeover_infobar_remaining_display_count",
                "brave.new_tab_page.new_tab_takeover_disclosure_tooltip_remaining_display_count",
                "brave.new_tab_page.p3a_new_tabs_created",
                "brave.new_tab_page.p3a_new_tabs_created_daily",
                "brave.new_tab_page.p3a_sponsored_new_tabs_created",
            ]
        );
        assert_eq!(
            BRAVE_ADS_SPONSORED_ENABLED_PREF,
            "brave.brave_ads.sponsored.enabled"
        );
    }

    #[test]
    fn local_state_registrations_match_original() {
        assert_eq!(
            register_local_state_prefs(),
            [
                PrefRegistration {
                    name: "brave.new_tab_page.p3a_new_tabs_created",
                    default: PrefDefault::List,
                },
                PrefRegistration {
                    name: "brave.new_tab_page.p3a_sponsored_new_tabs_created",
                    default: PrefDefault::List,
                },
            ]
        );
    }

    #[test]
    fn profile_registrations_match_original() {
        assert_eq!(
            register_profile_prefs(),
            [
                PrefRegistration {
                    name: "brave.branded_wallpaper_notification_dismissed",
                    default: PrefDefault::Boolean(false),
                },
                PrefRegistration {
                    name: "brave.new_tab_page.show_background_image",
                    default: PrefDefault::Boolean(true),
                },
                PrefRegistration {
                    name: "brave.new_tab_page.new_tab_takeover_infobar_remaining_display_count",
                    default: PrefDefault::Integer(5),
                },
                PrefRegistration {
                    name: "brave.new_tab_page.new_tab_takeover_disclosure_tooltip_remaining_display_count",
                    default: PrefDefault::Integer(5),
                },
                PrefRegistration {
                    name: "brave.new_tab_page.p3a_new_tabs_created_daily",
                    default: PrefDefault::List,
                },
            ]
        );
    }

    #[test]
    fn migration_registrations_match_original() {
        assert_eq!(
            register_profile_prefs_for_migration(),
            [
                PrefRegistration {
                    name: "brave.count_to_branded_wallpaper",
                    default: PrefDefault::Integer(0),
                },
                PrefRegistration {
                    name: "brave.new_tab_page.new_tab_takeover_infobar_show_count",
                    default: PrefDefault::Integer(0),
                },
                PrefRegistration {
                    name: "brave.new_tab_page.super_referral_themes_option",
                    default: PrefDefault::Integer(0),
                },
                PrefRegistration {
                    name: "brave.new_tab_page.show_branded_background_image",
                    default: PrefDefault::Boolean(true),
                },
                PrefRegistration {
                    name: "brave.new_tab_page.show_sponsored_sites",
                    default: PrefDefault::Boolean(true),
                },
                PrefRegistration {
                    name: "brave.new_tab_page.sponsored_images.survey_panelist",
                    default: PrefDefault::Boolean(false),
                },
            ]
        );
    }

    fn inputs(
        enable_brave_ads: bool,
        has_images: bool,
        has_sites: bool,
        images: bool,
        sites: bool,
    ) -> MigrateObsoleteProfilePrefsInputs {
        MigrateObsoleteProfilePrefsInputs {
            enable_brave_ads,
            has_obsolete_show_sponsored_images: has_images,
            has_obsolete_show_sponsored_sites: has_sites,
            obsolete_show_sponsored_images: images,
            obsolete_show_sponsored_sites: sites,
        }
    }

    const CLEARS_WITHOUT_SET: [PrefWrite; 6] = [
        PrefWrite::ClearPref("brave.count_to_branded_wallpaper"),
        PrefWrite::ClearPref("brave.new_tab_page.new_tab_takeover_infobar_show_count"),
        PrefWrite::ClearPref("brave.new_tab_page.super_referral_themes_option"),
        PrefWrite::ClearPref("brave.new_tab_page.show_branded_background_image"),
        PrefWrite::ClearPref("brave.new_tab_page.show_sponsored_sites"),
        PrefWrite::ClearPref("brave.new_tab_page.sponsored_images.survey_panelist"),
    ];

    #[test]
    fn migration_without_brave_ads_only_clears_in_order() {
        assert_eq!(
            migrate_obsolete_profile_prefs(inputs(false, true, true, true, true)),
            CLEARS_WITHOUT_SET
        );
    }

    #[test]
    fn migration_with_brave_ads_but_no_obsolete_path_only_clears() {
        assert_eq!(
            migrate_obsolete_profile_prefs(inputs(true, false, false, true, true)),
            CLEARS_WITHOUT_SET
        );
    }

    #[test]
    fn migration_sets_sponsored_enabled_as_and_before_clears() {
        for (has_images, has_sites, images, sites, expected) in [
            (true, false, true, true, true),
            (false, true, true, false, false),
            (true, true, false, true, false),
            (true, true, true, true, true),
        ] {
            let writes =
                migrate_obsolete_profile_prefs(inputs(true, has_images, has_sites, images, sites));
            assert_eq!(writes.len(), 7);
            assert_eq!(
                writes[3],
                PrefWrite::SetBoolean("brave.brave_ads.sponsored.enabled", expected)
            );
            assert_eq!(&writes[..3], &CLEARS_WITHOUT_SET[..3]);
            assert_eq!(&writes[4..], &CLEARS_WITHOUT_SET[3..]);
        }
    }
}
