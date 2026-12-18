//! Shields — قيم إعدادات Shields (أول مكوّن مترجم فعليًا).
//!
//! ترجمة وفية إلى Rust من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)، الملفات:
//! - `components/brave_shields/core/common/brave_shields_settings_values.h`
//!   (المنطق الأساسي: `ControlType` وtraits التحويل و`BraveShieldsSetting`)
//! - `components/brave_shields/core/common/brave_shield_constants.h`
//!   (كل ثوابته: أسماء مفاتيح التخزين وجدول
//!   `kShieldsContentTypeNames` ومجموعة
//!   `kShieldsContentSettingsTypes` والembeds والمهجورات وUUIDs
//!   قوائم الفلاتر ومفاتيح المكونات وhistograms الكوكيز
//!   ومجموعتا AdBlockOnly — مراجعة مستقلة 2026-12-17، عيب-06)
//! - `components/brave_shields/core/common/shields_settings.mojom`
//!   (كل تعداداته وبنية `ShieldsSettings` بترتيب الملف؛
//!   `FarblingLevel` و`ContentSettingSource` معرّفان هنا
//!   ويُعاد تصديرهما من `site` و`rules`)
//!
//! الاختبارات في أسفل الملف تعكس حالات
//! `brave_shields_settings_values_unittest.cc` الأصلية وتضيف حالات حدية.
//!
//! ## قرارات الأداء (التوأم أسرع وأخف من أول مكوّن)
//! - الأصل يبني `base::Value`/`base::DictValue` عند كل كتابة (تخصيص
//!   ذاكرة وخريطة). هنا التمثيل المخزَّن زوج `(&'static str, i32)`
//!   على الـstack بلا أي تخصيص، والقراءة تأخذ شريحة مقترضة
//!   `&[(&str, Option<i32>)]` بلا نسخ ولا تخصيص.
//! - بحث الاسم في الأصل خطي وقت الترجمة (`consteval`)؛ هنا `match`
//!   شامل وقت الترجمة أيضًا (`const fn`)، والمترجم يحوّله لجدول قفز
//!   أو ثوابت مباشرة — لا بحث وقت التشغيل أصلًا.
//! - كل الأنواع `Copy` وحجمها كلمة آلة أو أقل؛ لا `Box` ولا `String`
//!   ولا `HashMap` في أي مسار.
//!
//! ## فروق مفروضة باللغة (موثقة لا مخفية)
//! - الأصل `SettingTraits<ControlType>::To` فيه `CHECK` ينهي العملية
//!   عند قيمة غير صالحة، واختباره الأصلي `EXPECT_DEATH` على
//!   `static_cast<ControlType>(-1)`. في Rust القيمة غير الصالحة غير
//!   قابلة للتمثيل في الـenum أصلًا، فالتحويل للخارج لا يمكن أن يفشل
//!   ولا يحتاج فحصًا وقت التشغيل — نفس الضمان، بلا تكلفته.
//! - الأصل عند بنية مخزَّنة غير صالحة يسجّل خطأ و`DCHECK(false)`
//!   (ينهار في بناء debug) ثم يرجع القيمة الافتراضية في release.
//!   هنا `debug_assert!(false, ..)` يقابل الـDCHECK بالضبط، والرجوع
//!   للافتراضية في release كما هو. تسجيل الخطأ (LOG) لم يُترجم بعد
//!   لأنه يحتاج طبقة logging لم تُبنَ؛ السلوك المرئي للمستدعي نفسه.
//! - `ContentSettingsType` نوع من طبقة Chromium؛ هنا enum محلي
//!   بالأنواع الاثني عشر التي يستعملها جدول Shields فقط، بنفس
//!   الأسماء. ترجمة طبقة Chromium كاملة في النطاق (SPEC-AR.md بند 5)
//!   لكنها ليست جزءًا من هذا المكوّن الأول.

// Copyright (c) 2025 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v.  2.0.  If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

#![forbid(unsafe_code)]

/// مسح قواعد Shields وعدّاداتها (`brave_shield_utils`) — موجة ثانية.
pub mod rules;
/// قرارات Shields لكل موقع (`brave_shields_utils`) — موجة ثانية.
pub mod site;

/// يقابل `brave_shields::ControlType` في
/// `brave_shields_settings_values.h` — نفس القيم الرقمية المخزَّنة.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(i32)]
pub enum ControlType {
    Allow = 0,
    Block = 1,
    BlockThirdParty = 2,
    Default = 3,
}

/// يقابل `brave_shields::mojom::AutoShredMode` في `shields_settings.mojom`.
/// تعليق الأصل: «Do not change order of this enum. The order is relied
/// upon for it's accompanying shield setting.» — الترتيب والقيم كما هي.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(i32)]
pub enum AutoShredMode {
    Never = 0,
    LastTabClosed = 1,
    AppExit = 2,
}

/// يقابل `brave_shields::mojom::FarblingLevel` في
/// `shields_settings.mojom` (أول تعداد في الملف) بنفس القيم
/// والترتيب. يُعاد تصديره من `site` حيث يُستهلك.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(i32)]
pub enum FarblingLevel {
    Off = 0,
    Balanced = 1,
    Maximum = 2,
}

/// يقابل `brave_shields::mojom::ContentSettingSource` في
/// `shields_settings.mojom` (تعليق الأصل: Maps to
/// content_settings::SettingSource) بنفس القيم والترتيب.
/// يُعاد تصديره من `rules` حيث يُستهلك.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(i32)]
pub enum ContentSettingSource {
    None = 0,
    Policy = 1,
    Extension = 2,
    User = 3,
    AllowList = 4,
    RemoteList = 5,
    Supervised = 6,
    InstalledWebApp = 7,
    OsJavascriptOptimizer = 8,
    Test = 9,
}

/// يقابل `mojo_base.mojom.Token` المستورد في
/// `shields_settings.mojom`. تعريف Token نفسه في طبقة Mojo
/// غير الموجودة في لقطة brave-core، فحقول هذا التمثيل
/// (قيمتان 64 بت) حدّ ربط موثق لا ادعاء حرفية أسماء حقول؛
/// يُستكمل من مرجع Mojo عند بناء حد الربط.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FarblingToken(pub [u64; 2]);

/// يقابل بنية `brave_shields::mojom::ShieldsSettings` بحقولها
/// وترتيبها كما في `shields_settings.mojom`. لا `Default`
/// مدّعى: افتراضيات البنية المولّدة من mojom في طبقة Mojo
/// غير الموجودة في اللقطة.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShieldsSettings {
    pub farbling_level: FarblingLevel,
    pub farbling_token: FarblingToken,
    pub origins_to_allow_scripts: Vec<String>,
    pub reduce_language: bool,
    pub enforced_script_blocking: bool,
    // Set for sites on the brave-checks.txt list, which report
    // "Google Chrome" instead of "Brave" in Sec-CH-UA and
    // navigator.userAgentData. (تعليق الأصل)
    pub hide_brave_brand: bool,
}

/// يقابل `brave_shields::mojom::AdBlockMode` بنفس القيم والترتيب.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(i32)]
pub enum AdBlockMode {
    Aggressive = 0,
    Standard = 1,
    Allow = 2,
}

/// يقابل `brave_shields::mojom::FingerprintMode` بنفس القيم
/// والترتيب (STRICT_MODE لأن STRICT تصطدم بـWindows SDK في الأصل).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(i32)]
pub enum FingerprintMode {
    StrictMode = 0,
    StandardMode = 1,
    AllowMode = 2,
}

/// يقابل `brave_shields::mojom::CookieBlockMode` بنفس القيم والترتيب.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(i32)]
pub enum CookieBlockMode {
    CrossSiteBlocked = 0,
    Blocked = 1,
    Allow = 2,
}

/// يقابل `brave_shields::mojom::HttpsUpgradeMode` بنفس القيم
/// والترتيب (STRICT_MODE لأن STRICT تصطدم بـWindows SDK في الأصل).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(i32)]
pub enum HttpsUpgradeMode {
    StrictMode = 0,
    StandardMode = 1,
    DisabledMode = 2,
}

/// أنواع محتوى Shields الاثنا عشر في جدول `kShieldsContentTypeNames`
/// (`brave_shield_constants.h`)، بنفس ترتيب الجدول الأصلي.
/// الأسماء تقابل `ContentSettingsType::BRAVE_*` (و`JAVASCRIPT`)
/// في طبقة Chromium.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ShieldsContentType {
    BraveAds,
    BraveCosmeticFiltering,
    BraveTrackers,
    BraveHttpUpgradableResources,
    BraveHttpsUpgrade,
    Javascript,
    BraveFingerprintingV2,
    BraveShields,
    BraveShieldsMetadata,
    BraveReferrers,
    BraveCookies,
    BraveAutoShred,
}

impl ShieldsContentType {
    /// كل الأنواع بترتيب جدول `kShieldsContentTypeNames` الأصلي.
    pub const ALL: [Self; 12] = [
        Self::BraveAds,
        Self::BraveCosmeticFiltering,
        Self::BraveTrackers,
        Self::BraveHttpUpgradableResources,
        Self::BraveHttpsUpgrade,
        Self::Javascript,
        Self::BraveFingerprintingV2,
        Self::BraveShields,
        Self::BraveShieldsMetadata,
        Self::BraveReferrers,
        Self::BraveCookies,
        Self::BraveAutoShred,
    ];

    /// مفتاح التخزين، يقابل `GetShieldsContentTypeName` + ثوابت
    /// `kAds`/`kCosmeticFiltering`/... في `brave_shield_constants.h`.
    /// في الأصل بحث خطي `consteval` وغياب النوع خطأ ترجمة؛ هنا
    /// `match` شامل `const fn` — الغياب مستحيل بنيويًا.
    pub const fn name(self) -> &'static str {
        match self {
            Self::BraveAds => ADS,
            Self::BraveCosmeticFiltering => COSMETIC_FILTERING,
            Self::BraveTrackers => TRACKERS,
            Self::BraveHttpUpgradableResources => HTTP_UPGRADABLE_RESOURCES,
            Self::BraveHttpsUpgrade => HTTPS_UPGRADES,
            Self::Javascript => JAVASCRIPT,
            Self::BraveFingerprintingV2 => FINGERPRINTING_V2,
            Self::BraveShields => BRAVE_SHIELDS,
            Self::BraveShieldsMetadata => BRAVE_SHIELDS_METADATA,
            Self::BraveReferrers => REFERRERS,
            Self::BraveCookies => COOKIES,
            Self::BraveAutoShred => BRAVE_AUTO_SHRED,
        }
    }

    /// يقابل عضوية مجموعة `kShieldsContentSettingsTypes` في
    /// `brave_shield_constants.h` (تسعة أنواع؛ لاحظ غياب
    /// `BRAVE_HTTPS_UPGRADE` و`JAVASCRIPT` و`BRAVE_SHIELDS_METADATA`
    /// رغم وجودها في جدول الأسماء — كما في الأصل بالضبط).
    pub const fn is_shields_content_settings_type(self) -> bool {
        matches!(
            self,
            Self::BraveAds
                | Self::BraveCosmeticFiltering
                | Self::BraveTrackers
                | Self::BraveHttpUpgradableResources
                | Self::BraveFingerprintingV2
                | Self::BraveShields
                | Self::BraveReferrers
                | Self::BraveCookies
                | Self::BraveAutoShred
        )
    }
}

// ثوابت `brave_shield_constants.h` كلها بترتيب الملف الأصلي
// وقيمها حرفيًا (عيب-06 في تدقيق الحرفية، أُصلح في المراجعة
// المستقلة). أسماء Rust هي أسماء الأصل بلا بادئة k وبصيغة
// الثوابت؛ القيم والترتيب هما الحرفية المقصودة.

// Content/Web settings:
/// يقابل `kAds`.
pub const ADS: &str = "shieldsAds";
/// يقابل `kCosmeticFiltering`.
pub const COSMETIC_FILTERING: &str = "cosmeticFilteringV2";
/// يقابل `kTrackers`.
pub const TRACKERS: &str = "trackers";
/// يقابل `kHTTPUpgradableResources`.
pub const HTTP_UPGRADABLE_RESOURCES: &str = "httpUpgradableResources";
/// يقابل `kHTTPSUpgrades`.
pub const HTTPS_UPGRADES: &str = "httpsUpgrades";
/// يقابل `kJavaScript`.
pub const JAVASCRIPT: &str = "javascript";
/// يقابل `kFingerprintingV2`.
pub const FINGERPRINTING_V2: &str = "fingerprintingV2";
/// يقابل `kBraveShields`.
pub const BRAVE_SHIELDS: &str = "braveShields";
/// يقابل `kBraveShieldsMetadata`.
pub const BRAVE_SHIELDS_METADATA: &str = "braveShieldsMetadata";
/// يقابل `kReferrers`.
pub const REFERRERS: &str = "referrers";
/// يقابل `kCookies`.
pub const COOKIES: &str = "shieldsCookiesV3";
/// يقابل `kBraveAutoShred`.
pub const BRAVE_AUTO_SHRED: &str = "braveAutoShred";

// Prefs:
/// يقابل `kFacebookEmbeds`.
pub const FACEBOOK_EMBEDS: &str = "fb-embeds";
/// يقابل `kTwitterEmbeds`.
pub const TWITTER_EMBEDS: &str = "twitter-embeds";
/// يقابل `kLinkedInEmbeds`.
pub const LINKEDIN_EMBEDS: &str = "linked-in-embeds";

// مجموعة `kShieldsContentSettingsTypes` وجدول
// `kShieldsContentTypeNames` وفحص `CheckShieldsContentTypeNames`
// يقابلها `ShieldsContentType::is_shields_content_settings_type`
// و`name` واختبارا الأسماء والتفرد أسفل الملف. تنبيه ترتيب:
// الأصل `fixed_flat_set`/`fixed_flat_map` مرتبان بمفتاح
// `ContentSettingsType` الرقمي من طبقة Chromium غير الموجودة
// في اللقطة، فترتيب تجوالهما غير مدّعى هنا؛ العضوية والقيم
// حرفية وترتيب `ALL` هو ترتيب إعلان الجدول في الملف.

// Values used before the migration away from ResourceIdentifier,
// kept around for migration purposes only. (تعليق الأصل)
/// يقابل `kObsoleteAds`.
pub const OBSOLETE_ADS: &str = "ads";
/// يقابل `kObsoleteCookies`.
pub const OBSOLETE_COOKIES: &str = "cookies";
/// يقابل `kObsoleteShieldsCookies`.
pub const OBSOLETE_SHIELDS_COOKIES: &str = "shieldsCookies";
/// يقابل `kObsoleteCosmeticFiltering`.
pub const OBSOLETE_COSMETIC_FILTERING: &str = "cosmeticFiltering";
// Some users were not properly migrated from fingerprinting V1.
/// يقابل `kObsoleteFingerprinting`.
pub const OBSOLETE_FINGERPRINTING: &str = "fingerprinting";

// Key for procedural and action filters in the
// UrlCosmeticResources struct from adblock-rust. (تعليق الأصل)
/// يقابل `kCosmeticResourcesProceduralActions`.
pub const COSMETIC_RESOURCES_PROCEDURAL_ACTIONS: &str = "procedural_actions";

// Filename for cached text from a custom filter list
// subscription. (تعليق الأصل) في الأصل
// `base::FilePath::CharType` (UTF-16 على Windows)؛ القيمة
// الحرفية نفسها هنا ونوع المسار حدّ ربط.
pub const CUSTOM_SUBSCRIPTION_LIST_TEXT: &str = "list_text.txt";

/// يقابل `kDefaultAdblockFiltersListUuid`.
pub const DEFAULT_ADBLOCK_FILTERS_LIST_UUID: &str = "default";
/// يقابل `kFirstPartyAdblockFiltersListUuid`.
pub const FIRST_PARTY_ADBLOCK_FILTERS_LIST_UUID: &str = "E99CBD02-FFD1-4651-9BDD-6A9ED7B87819";
/// يقابل `kCookieListUuid`.
pub const COOKIE_LIST_UUID: &str = "AC023D22-AE88-4060-A978-4FEEEC4221693";
/// يقابل `kMobileNotificationsListUuid`.
pub const MOBILE_NOTIFICATIONS_LIST_UUID: &str = "2F3DCE16-A19A-493C-A88F-2E110FBD37D6";
/// يقابل `kExperimentalListUuid`.
pub const EXPERIMENTAL_LIST_UUID: &str = "564C3B75-8731-404C-AD7C-5683258BA0B0";
/// يقابل `kAdblockOnlySupplementalListUuid`.
pub const ADBLOCK_ONLY_SUPPLEMENTAL_LIST_UUID: &str = "61C6046C-B040-4CE4-8C8E-F3E8F316AA72";

/// يقابل `kAdBlockResourceComponentName`.
pub const AD_BLOCK_RESOURCE_COMPONENT_NAME: &str = "Brave Ad Block Resources Library";
/// يقابل `kAdBlockResourceComponentPublicKeySHA256` بايتًا ببايت
/// (32 بايتًا = `crypto::kSHA256Length` كما يؤكد static_assert
/// الأصل).
pub const AD_BLOCK_RESOURCE_COMPONENT_PUBLIC_KEY_SHA256: [u8; 32] = [
    0xc5, 0x33, 0x81, 0xc1, 0xbc, 0x12, 0x2f, 0x03, 0x5d, 0x36, 0x0a, 0x8e, 0xfc, 0xc7, 0x41, 0xef,
    0xc6, 0x97, 0x1a, 0x07, 0x29, 0x1c, 0x97, 0x2c, 0x18, 0x2e, 0x1a, 0xd5, 0x76, 0xa6, 0x59, 0xfc,
];

/// يقابل `kAdBlockFilterListCatalogComponentName`.
pub const AD_BLOCK_FILTER_LIST_CATALOG_COMPONENT_NAME: &str = "Brave Ad Block List Catalog";
/// يقابل `kAdBlockFilterListCatalogComponentPublicKeySHA256`
/// بايتًا ببايت (32 بايتًا كما يؤكد static_assert الأصل).
pub const AD_BLOCK_FILTER_LIST_CATALOG_COMPONENT_PUBLIC_KEY_SHA256: [u8; 32] = [
    0x6a, 0x1e, 0x0e, 0xbf, 0xef, 0xab, 0x76, 0xfb, 0x70, 0x08, 0x1e, 0x89, 0xda, 0xbe, 0x6c, 0x12,
    0xd2, 0x32, 0x31, 0x85, 0xec, 0x24, 0xb0, 0x3d, 0x11, 0xe4, 0x69, 0x45, 0xb5, 0x29, 0x95, 0x62,
];

/// يقابل `kCookieListEnabledHistogram`.
pub const COOKIE_LIST_ENABLED_HISTOGRAM: &str = "Brave.Shields.CookieListEnabled";
/// يقابل `kCookieListPromptHistogram`.
pub const COOKIE_LIST_PROMPT_HISTOGRAM: &str = "Brave.Shields.CookieListPrompt";

// The list of UUIDs of filter lists that will be loaded by
// AdBlockOnlyMode. (تعليق الأصل) الأصل `fixed_flat_set` من
// `string_view` فيُتجوَّل مرتبًا معجميًا؛ المصفوفة هنا بترتيب
// تجوال المجموعة الأصلية نفسه لا ترتيب الإعلان
// (default، first-party، supplemental).
pub const ADBLOCK_ONLY_MODE_FILTER_LIST_UUIDS: [&str; 3] = [
    ADBLOCK_ONLY_SUPPLEMENTAL_LIST_UUID,
    FIRST_PARTY_ADBLOCK_FILTERS_LIST_UUID,
    DEFAULT_ADBLOCK_FILTERS_LIST_UUID,
];

/// يقابل عضوية `kAdblockOnlyModeFilterListUUIDs`.
pub fn is_adblock_only_mode_filter_list_uuid(uuid: &str) -> bool {
    ADBLOCK_ONLY_MODE_FILTER_LIST_UUIDS.contains(&uuid)
}

// The list of language codes that are supported by Ad Block Only
// mode. (تعليق الأصل)
pub const ADBLOCK_ONLY_MODE_SUPPORTED_LANGUAGE_CODES: [&str; 1] = ["en"];

/// يقابل عضوية `kAdblockOnlyModeSupportedLanguageCodes`.
pub fn is_adblock_only_mode_supported_language_code(code: &str) -> bool {
    ADBLOCK_ONLY_MODE_SUPPORTED_LANGUAGE_CODES.contains(&code)
}

/// يقابل `traits::SettingTraits<Setting>` في الأصل: تحويل بين قيمة
/// الإعداد وعددها الصحيح المخزَّن.
pub trait SettingValue: Copy + PartialEq {
    /// يقابل `SettingTraits::From` — `None` خارج النطاق الصالح.
    fn from_int(value: i32) -> Option<Self>;
    /// يقابل `SettingTraits::To`. في الأصل `CHECK` على النطاق؛ هنا
    /// القيمة غير الصالحة غير قابلة للتمثيل فلا فحص وقت تشغيل.
    fn to_int(self) -> i32;
}

impl SettingValue for ControlType {
    fn from_int(value: i32) -> Option<Self> {
        // الأصل: ALLOW <= v <= DEFAULT.
        match value {
            0 => Some(Self::Allow),
            1 => Some(Self::Block),
            2 => Some(Self::BlockThirdParty),
            3 => Some(Self::Default),
            _ => None,
        }
    }

    fn to_int(self) -> i32 {
        self as i32
    }
}

impl SettingValue for AutoShredMode {
    fn from_int(value: i32) -> Option<Self> {
        // الأصل: NEVER <= v <= kMaxValue، وkMaxValue في mojom هي
        // آخر قيمة (APP_EXIT = 2).
        match value {
            0 => Some(Self::Never),
            1 => Some(Self::LastTabClosed),
            2 => Some(Self::AppExit),
            _ => None,
        }
    }

    fn to_int(self) -> i32 {
        self as i32
    }
}

/// التمثيل المخزَّن لقيمة إعداد: يقابل `base::Value` القاموسي
/// `{kName: int}` في الأصل، لكن كزوج على الـstack بلا تخصيص ذاكرة.
pub type StoredSetting = (&'static str, i32);

/// يقابل قالب `traits::BraveShieldsSetting<content_settings_type,
/// SettingType, default_value>` في الأصل.
pub trait ShieldsSetting {
    type Value: SettingValue;
    /// يقابل `kContentSettingsType`.
    const CONTENT_TYPE: ShieldsContentType;
    /// يقابل `kDefaultValue`.
    const DEFAULT: Self::Value;

    /// يقابل `kName` — مشتق وقت الترجمة من نوع المحتوى.
    fn name() -> &'static str {
        Self::CONTENT_TYPE.name()
    }

    /// يقابل `DefaultValue()`.
    fn default_stored() -> StoredSetting {
        Self::to_stored(Self::DEFAULT)
    }

    /// يقابل `ToValue(setting)`.
    fn to_stored(setting: Self::Value) -> StoredSetting {
        (Self::name(), setting.to_int())
    }

    /// يقابل `FromValue(value)`.
    ///
    /// `dict` يقابل `value.GetIfDict()`: `None` إذا لم تكن القيمة
    /// قاموسًا. كل مدخل `(مفتاح، قيمة)` وقيمته `None` تعني أن
    /// `FindInt` لم يجد عددًا صحيحًا (قيمة غير عددية) — في الأصل
    /// الحالتان (لا قاموس / لا عدد تحت المفتاح) تسقطان في مسار
    /// الخطأ: `DCHECK(false)` ثم القيمة الافتراضية. أما عدد موجود
    /// خارج النطاق الصالح فيرجع الافتراضية بهدوء
    /// (`value_or(kDefaultValue)`) بلا DCHECK — كما في الأصل بالضبط.
    fn from_stored(dict: Option<&[(&str, Option<i32>)]>) -> Self::Value {
        if let Some(entries) = dict {
            // `base::DictValue` مفاتيحه فريدة والأخير يكتب فوق
            // الأول عند البناء، فعند تكرار المفتاح في الشريحة
            // يفوز الأخير كما في الأصل (عيب-18، مراجعة مستقلة).
            if let Some((_, Some(value))) =
                entries.iter().rev().find(|(key, _)| *key == Self::name())
            {
                return Self::Value::from_int(*value).unwrap_or(Self::DEFAULT);
            }
        }
        // الأصل: LOG(ERROR) + DCHECK(false) + return kDefaultValue.
        // الـLOG لم يُترجم (لا طبقة logging بعد)؛ الـDCHECK يقابله
        // debug_assert، والرجوع للافتراضية في release كما هو.
        debug_assert!(false, "Invalid value.");
        Self::DEFAULT
    }
}

/// يقابل `CosmeticFilteringSetting` في الأصل:
/// `BRAVE_COSMETIC_FILTERING` + `ControlType` + افتراضي `BLOCK_THIRD_PARTY`.
pub struct CosmeticFilteringSetting;

impl ShieldsSetting for CosmeticFilteringSetting {
    type Value = ControlType;
    const CONTENT_TYPE: ShieldsContentType = ShieldsContentType::BraveCosmeticFiltering;
    const DEFAULT: ControlType = ControlType::BlockThirdParty;
}

/// يقابل `AutoShredSetting` في الأصل:
/// `BRAVE_AUTO_SHRED` + `AutoShredMode` + افتراضي `NEVER`.
pub struct AutoShredSetting;

impl ShieldsSetting for AutoShredSetting {
    type Value = AutoShredMode;
    const CONTENT_TYPE: ShieldsContentType = ShieldsContentType::BraveAutoShred;
    const DEFAULT: AutoShredMode = AutoShredMode::Never;
}

#[cfg(test)]
mod tests {
    use super::*;

    // يعكس ControlTypeAllShieldsSettingsValuesChecker في الاختبار
    // الأصلي: كل نوع محتوى في الجدول × كل قيم ControlType الأربع،
    // بقيمة افتراضية هي القيمة نفسها في كل مرة (ValuesChecker).
    macro_rules! check_setting {
        ($content_type:expr, $default:expr) => {{
            struct S;
            impl ShieldsSetting for S {
                type Value = ControlType;
                const CONTENT_TYPE: ShieldsContentType = $content_type;
                const DEFAULT: ControlType = $default;
            }
            // kDefaultValue == value
            assert_eq!(S::DEFAULT, $default);
            // ToValue(value) == DefaultValue()
            assert_eq!(S::to_stored($default), S::default_stored());
            // FromValue(DefaultValue()) == kDefaultValue
            let (k, v) = S::default_stored();
            assert_eq!(S::from_stored(Some(&[(k, Some(v))])), S::DEFAULT);
            // FromValue(ToValue(value)) == value
            let (k, v) = S::to_stored($default);
            assert_eq!(S::from_stored(Some(&[(k, Some(v))])), $default);
            // structure_checker: قاموس فيه عدد تحت اسم النوع
            assert_eq!(k, $content_type.name());
        }};
    }

    #[test]
    fn control_type_setting_type_success_all_content_types() {
        // نفس الأنواع الاثني عشر في الاختبار الأصلي وبنفس الترتيب،
        // وكل قيمة ControlType كما في ValuesChecker الأصلي
        // (DEFAULT, ALLOW, BLOCK, BLOCK_THIRD_PARTY).
        macro_rules! check_all_values {
            ($content_type:expr) => {{
                check_setting!($content_type, ControlType::Default);
                check_setting!($content_type, ControlType::Allow);
                check_setting!($content_type, ControlType::Block);
                check_setting!($content_type, ControlType::BlockThirdParty);
            }};
        }
        // نفس قائمة ControlTypeAllShieldsSettingsValuesChecker الأصلية.
        check_all_values!(ShieldsContentType::BraveAds);
        check_all_values!(ShieldsContentType::BraveCosmeticFiltering);
        check_all_values!(ShieldsContentType::BraveTrackers);
        check_all_values!(ShieldsContentType::BraveHttpUpgradableResources);
        check_all_values!(ShieldsContentType::BraveHttpsUpgrade);
        check_all_values!(ShieldsContentType::Javascript);
        check_all_values!(ShieldsContentType::BraveFingerprintingV2);
        check_all_values!(ShieldsContentType::BraveShields);
        check_all_values!(ShieldsContentType::BraveShieldsMetadata);
        check_all_values!(ShieldsContentType::BraveReferrers);
        check_all_values!(ShieldsContentType::BraveCookies);
        check_all_values!(ShieldsContentType::BraveAutoShred);
        // static_assert الأصلي: حجم جدول الأسماء == عدد الأنواع المفحوصة.
        assert_eq!(ShieldsContentType::ALL.len(), 12);
    }

    #[test]
    fn stored_names_match_original_constants() {
        // ثوابت brave_shield_constants.h حرفيًا.
        let expected = [
            "shieldsAds",
            "cosmeticFilteringV2",
            "trackers",
            "httpUpgradableResources",
            "httpsUpgrades",
            "javascript",
            "fingerprintingV2",
            "braveShields",
            "braveShieldsMetadata",
            "referrers",
            "shieldsCookiesV3",
            "braveAutoShred",
        ];
        for (content_type, name) in ShieldsContentType::ALL.iter().zip(expected) {
            assert_eq!(content_type.name(), name);
        }
    }

    #[test]
    fn stored_names_are_unique() {
        // يقابل static_assert CheckShieldsContentTypeNames في الأصل.
        for (i, a) in ShieldsContentType::ALL.iter().enumerate() {
            for b in &ShieldsContentType::ALL[i + 1..] {
                assert_ne!(a.name(), b.name());
            }
        }
    }

    #[test]
    fn shields_content_settings_types_membership() {
        // kShieldsContentSettingsTypes: تسعة أنواع فقط.
        let members: Vec<_> = ShieldsContentType::ALL
            .iter()
            .filter(|t| t.is_shields_content_settings_type())
            .collect();
        assert_eq!(members.len(), 9);
        assert!(!ShieldsContentType::BraveHttpsUpgrade.is_shields_content_settings_type());
        assert!(!ShieldsContentType::Javascript.is_shields_content_settings_type());
        assert!(!ShieldsContentType::BraveShieldsMetadata.is_shields_content_settings_type());
    }

    #[test]
    fn control_type_from_int_range() {
        // يعكس EXPECT_EQ(nullopt, From(-1)) في اختبار الأصل، ويمدّه
        // لحدود النطاق كاملة.
        assert_eq!(ControlType::from_int(-1), None);
        assert_eq!(ControlType::from_int(0), Some(ControlType::Allow));
        assert_eq!(ControlType::from_int(1), Some(ControlType::Block));
        assert_eq!(ControlType::from_int(2), Some(ControlType::BlockThirdParty));
        assert_eq!(ControlType::from_int(3), Some(ControlType::Default));
        assert_eq!(ControlType::from_int(4), None);
        assert_eq!(ControlType::from_int(i32::MIN), None);
        assert_eq!(ControlType::from_int(i32::MAX), None);
    }

    #[test]
    fn control_type_to_int_values() {
        // القيم الرقمية المخزَّنة كما في enum الأصل (ALLOW=0 ثم تتابع).
        assert_eq!(ControlType::Allow.to_int(), 0);
        assert_eq!(ControlType::Block.to_int(), 1);
        assert_eq!(ControlType::BlockThirdParty.to_int(), 2);
        assert_eq!(ControlType::Default.to_int(), 3);
    }

    #[test]
    fn auto_shred_mode_range_and_values() {
        // ترتيب mojom: NEVER=0, LAST_TAB_CLOSED=1, APP_EXIT=2 (=kMaxValue).
        assert_eq!(AutoShredMode::from_int(-1), None);
        assert_eq!(AutoShredMode::from_int(0), Some(AutoShredMode::Never));
        assert_eq!(
            AutoShredMode::from_int(1),
            Some(AutoShredMode::LastTabClosed)
        );
        assert_eq!(AutoShredMode::from_int(2), Some(AutoShredMode::AppExit));
        assert_eq!(AutoShredMode::from_int(3), None);
        assert_eq!(AutoShredMode::Never.to_int(), 0);
        assert_eq!(AutoShredMode::LastTabClosed.to_int(), 1);
        assert_eq!(AutoShredMode::AppExit.to_int(), 2);
    }

    #[test]
    fn cosmetic_filtering_setting_alias() {
        // using CosmeticFilteringSetting في الأصل.
        assert_eq!(CosmeticFilteringSetting::name(), "cosmeticFilteringV2");
        assert_eq!(
            CosmeticFilteringSetting::DEFAULT,
            ControlType::BlockThirdParty
        );
        assert_eq!(
            CosmeticFilteringSetting::default_stored(),
            ("cosmeticFilteringV2", 2)
        );
        assert_eq!(
            CosmeticFilteringSetting::from_stored(Some(&[("cosmeticFilteringV2", Some(0))])),
            ControlType::Allow
        );
    }

    #[test]
    fn auto_shred_setting_alias() {
        // using AutoShredSetting في الأصل.
        assert_eq!(AutoShredSetting::name(), "braveAutoShred");
        assert_eq!(AutoShredSetting::DEFAULT, AutoShredMode::Never);
        assert_eq!(AutoShredSetting::default_stored(), ("braveAutoShred", 0));
        for mode in [
            AutoShredMode::Never,
            AutoShredMode::LastTabClosed,
            AutoShredMode::AppExit,
        ] {
            let (k, v) = AutoShredSetting::to_stored(mode);
            assert_eq!(AutoShredSetting::from_stored(Some(&[(k, Some(v))])), mode);
        }
    }

    #[test]
    fn invalid_stored_int_falls_back_to_default() {
        // يعكس آخر حالة في اختبار الأصل: بنية سليمة وقيمة -1
        // ترجع الافتراضية بهدوء (value_or) بلا DCHECK.
        assert_eq!(
            CosmeticFilteringSetting::from_stored(Some(&[("cosmeticFilteringV2", Some(-1))])),
            CosmeticFilteringSetting::DEFAULT
        );
        assert_eq!(
            CosmeticFilteringSetting::from_stored(Some(&[("cosmeticFilteringV2", Some(4))])),
            CosmeticFilteringSetting::DEFAULT
        );
        assert_eq!(
            AutoShredSetting::from_stored(Some(&[("braveAutoShred", Some(3))])),
            AutoShredSetting::DEFAULT
        );
    }

    #[test]
    fn extra_dict_keys_are_ignored() {
        // FindInt يبحث عن المفتاح فقط؛ مفاتيح أخرى لا تؤثر.
        assert_eq!(
            CosmeticFilteringSetting::from_stored(Some(&[
                ("trackers", Some(0)),
                ("cosmeticFilteringV2", Some(1)),
                ("shieldsAds", Some(3)),
            ])),
            ControlType::Block
        );
    }

    // بنية غير صالحة: الأصل EXPECT_DEATH مع DCHECK، والافتراضية بدونه.
    // debug_assert يقابل DCHECK، فالاختبار يتفرع بنفس الطريقة.
    #[cfg(debug_assertions)]
    #[test]
    #[should_panic(expected = "Invalid value.")]
    fn invalid_structure_death_in_debug() {
        // Setting::FromValue(base::Value()) في الأصل.
        let _ = CosmeticFilteringSetting::from_stored(None);
    }

    #[cfg(not(debug_assertions))]
    #[test]
    fn invalid_structure_default_in_release() {
        assert_eq!(
            CosmeticFilteringSetting::from_stored(None),
            CosmeticFilteringSetting::DEFAULT
        );
    }

    #[cfg(debug_assertions)]
    #[test]
    #[should_panic(expected = "Invalid value.")]
    fn missing_key_death_in_debug() {
        let _ = CosmeticFilteringSetting::from_stored(Some(&[("trackers", Some(1))]));
    }

    #[cfg(debug_assertions)]
    #[test]
    #[should_panic(expected = "Invalid value.")]
    fn non_int_value_death_in_debug() {
        // FindInt يرجع nullopt لقيمة غير عددية -> مسار الخطأ نفسه.
        let _ = CosmeticFilteringSetting::from_stored(Some(&[("cosmeticFilteringV2", None)]));
    }

    #[cfg(not(debug_assertions))]
    #[test]
    fn missing_or_non_int_default_in_release() {
        assert_eq!(
            CosmeticFilteringSetting::from_stored(Some(&[("trackers", Some(1))])),
            CosmeticFilteringSetting::DEFAULT
        );
        assert_eq!(
            CosmeticFilteringSetting::from_stored(Some(&[("cosmeticFilteringV2", None)])),
            CosmeticFilteringSetting::DEFAULT
        );
    }

    #[test]
    fn shield_constants_all_literal() {
        // كل ثوابت brave_shield_constants.h بقيمها وترتيب ملفها
        // (عيب-06): embeds والمهجورات وUUIDs والمكونات
        // وhistograms ومجموعتا AdBlockOnly.
        assert_eq!(FACEBOOK_EMBEDS, "fb-embeds");
        assert_eq!(TWITTER_EMBEDS, "twitter-embeds");
        assert_eq!(LINKEDIN_EMBEDS, "linked-in-embeds");
        assert_eq!(OBSOLETE_ADS, "ads");
        assert_eq!(OBSOLETE_COOKIES, "cookies");
        assert_eq!(OBSOLETE_SHIELDS_COOKIES, "shieldsCookies");
        assert_eq!(OBSOLETE_COSMETIC_FILTERING, "cosmeticFiltering");
        assert_eq!(OBSOLETE_FINGERPRINTING, "fingerprinting");
        assert_eq!(COSMETIC_RESOURCES_PROCEDURAL_ACTIONS, "procedural_actions");
        assert_eq!(CUSTOM_SUBSCRIPTION_LIST_TEXT, "list_text.txt");
        assert_eq!(DEFAULT_ADBLOCK_FILTERS_LIST_UUID, "default");
        assert_eq!(
            FIRST_PARTY_ADBLOCK_FILTERS_LIST_UUID,
            "E99CBD02-FFD1-4651-9BDD-6A9ED7B87819"
        );
        assert_eq!(COOKIE_LIST_UUID, "AC023D22-AE88-4060-A978-4FEEEC4221693");
        assert_eq!(
            MOBILE_NOTIFICATIONS_LIST_UUID,
            "2F3DCE16-A19A-493C-A88F-2E110FBD37D6"
        );
        assert_eq!(
            EXPERIMENTAL_LIST_UUID,
            "564C3B75-8731-404C-AD7C-5683258BA0B0"
        );
        assert_eq!(
            ADBLOCK_ONLY_SUPPLEMENTAL_LIST_UUID,
            "61C6046C-B040-4CE4-8C8E-F3E8F316AA72"
        );
        assert_eq!(
            AD_BLOCK_RESOURCE_COMPONENT_NAME,
            "Brave Ad Block Resources Library"
        );
        // مفاتيح SHA256 بايتًا ببايت كما في الأصل (32 بايتًا).
        assert_eq!(
            AD_BLOCK_RESOURCE_COMPONENT_PUBLIC_KEY_SHA256,
            [
                0xc5, 0x33, 0x81, 0xc1, 0xbc, 0x12, 0x2f, 0x03, 0x5d, 0x36, 0x0a, 0x8e, 0xfc, 0xc7,
                0x41, 0xef, 0xc6, 0x97, 0x1a, 0x07, 0x29, 0x1c, 0x97, 0x2c, 0x18, 0x2e, 0x1a, 0xd5,
                0x76, 0xa6, 0x59, 0xfc,
            ]
        );
        assert_eq!(
            AD_BLOCK_FILTER_LIST_CATALOG_COMPONENT_NAME,
            "Brave Ad Block List Catalog"
        );
        assert_eq!(
            AD_BLOCK_FILTER_LIST_CATALOG_COMPONENT_PUBLIC_KEY_SHA256,
            [
                0x6a, 0x1e, 0x0e, 0xbf, 0xef, 0xab, 0x76, 0xfb, 0x70, 0x08, 0x1e, 0x89, 0xda, 0xbe,
                0x6c, 0x12, 0xd2, 0x32, 0x31, 0x85, 0xec, 0x24, 0xb0, 0x3d, 0x11, 0xe4, 0x69, 0x45,
                0xb5, 0x29, 0x95, 0x62,
            ]
        );
        assert_eq!(
            COOKIE_LIST_ENABLED_HISTOGRAM,
            "Brave.Shields.CookieListEnabled"
        );
        assert_eq!(
            COOKIE_LIST_PROMPT_HISTOGRAM,
            "Brave.Shields.CookieListPrompt"
        );
        // مجموعة AdBlockOnly بترتيب تجوال fixed_flat_set المعجمي.
        assert_eq!(
            ADBLOCK_ONLY_MODE_FILTER_LIST_UUIDS,
            [
                "61C6046C-B040-4CE4-8C8E-F3E8F316AA72",
                "E99CBD02-FFD1-4651-9BDD-6A9ED7B87819",
                "default",
            ]
        );
        assert!(is_adblock_only_mode_filter_list_uuid("default"));
        assert!(is_adblock_only_mode_filter_list_uuid(
            FIRST_PARTY_ADBLOCK_FILTERS_LIST_UUID
        ));
        assert!(!is_adblock_only_mode_filter_list_uuid(COOKIE_LIST_UUID));
        assert_eq!(ADBLOCK_ONLY_MODE_SUPPORTED_LANGUAGE_CODES, ["en"]);
        assert!(is_adblock_only_mode_supported_language_code("en"));
        assert!(!is_adblock_only_mode_supported_language_code("ar"));
    }

    #[test]
    fn shields_settings_mojom_values_and_struct() {
        // تعدادات shields_settings.mojom كلها بقيمها وترتيبها
        // (عيب-06) وبنية ShieldsSettings بحقولها.
        assert_eq!(FarblingLevel::Off as i32, 0);
        assert_eq!(FarblingLevel::Balanced as i32, 1);
        assert_eq!(FarblingLevel::Maximum as i32, 2);
        assert_eq!(ContentSettingSource::None as i32, 0);
        assert_eq!(ContentSettingSource::Test as i32, 9);
        assert_eq!(AdBlockMode::Aggressive as i32, 0);
        assert_eq!(AdBlockMode::Standard as i32, 1);
        assert_eq!(AdBlockMode::Allow as i32, 2);
        assert_eq!(FingerprintMode::StrictMode as i32, 0);
        assert_eq!(FingerprintMode::StandardMode as i32, 1);
        assert_eq!(FingerprintMode::AllowMode as i32, 2);
        assert_eq!(CookieBlockMode::CrossSiteBlocked as i32, 0);
        assert_eq!(CookieBlockMode::Blocked as i32, 1);
        assert_eq!(CookieBlockMode::Allow as i32, 2);
        assert_eq!(HttpsUpgradeMode::StrictMode as i32, 0);
        assert_eq!(HttpsUpgradeMode::StandardMode as i32, 1);
        assert_eq!(HttpsUpgradeMode::DisabledMode as i32, 2);
        let settings = ShieldsSettings {
            farbling_level: FarblingLevel::Balanced,
            farbling_token: FarblingToken([1, 2]),
            origins_to_allow_scripts: vec!["https://example.com".to_string()],
            reduce_language: true,
            enforced_script_blocking: false,
            hide_brave_brand: true,
        };
        assert_eq!(settings.farbling_level, FarblingLevel::Balanced);
        assert_eq!(settings.origins_to_allow_scripts.len(), 1);
        assert!(settings.reduce_language && settings.hide_brave_brand);
        assert!(!settings.enforced_script_blocking);
    }

    #[test]
    fn duplicate_dict_key_last_wins() {
        // DictValue مفاتيحه فريدة والأخير يكتب فوق الأول عند
        // البناء (عيب-18): تكرار المفتاح في الشريحة يقرأ الأخير.
        assert_eq!(
            CosmeticFilteringSetting::from_stored(Some(&[
                ("cosmeticFilteringV2", Some(0)),
                ("cosmeticFilteringV2", Some(1)),
            ])),
            ControlType::Block
        );
        // أخير خارج النطاق: افتراضية بهدوء ولو كان الأول صالحًا.
        assert_eq!(
            CosmeticFilteringSetting::from_stored(Some(&[
                ("cosmeticFilteringV2", Some(0)),
                ("cosmeticFilteringV2", Some(-1)),
            ])),
            CosmeticFilteringSetting::DEFAULT
        );
    }

    #[cfg(debug_assertions)]
    #[test]
    #[should_panic(expected = "Invalid value.")]
    fn duplicate_dict_key_last_non_int_death_in_debug() {
        // أخير غير عددي: FindInt لا يجد عددًا فيسقط في مسار
        // الخطأ ولو كان الأول عدديًا صالحًا.
        let _ = CosmeticFilteringSetting::from_stored(Some(&[
            ("cosmeticFilteringV2", Some(0)),
            ("cosmeticFilteringV2", None),
        ]));
    }

    #[cfg(not(debug_assertions))]
    #[test]
    fn duplicate_dict_key_last_non_int_default_in_release() {
        assert_eq!(
            CosmeticFilteringSetting::from_stored(Some(&[
                ("cosmeticFilteringV2", Some(0)),
                ("cosmeticFilteringV2", None),
            ])),
            CosmeticFilteringSetting::DEFAULT
        );
    }

    #[test]
    fn types_are_small_and_copy() {
        // ضمان خفة: لا تخصيصات، أحجام على الـstack.
        assert_eq!(std::mem::size_of::<ControlType>(), 4);
        assert_eq!(std::mem::size_of::<AutoShredMode>(), 4);
        assert!(std::mem::size_of::<StoredSetting>() <= 24);
    }
}
