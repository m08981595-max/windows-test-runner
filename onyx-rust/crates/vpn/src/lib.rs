//! VPN — منطق إعدادات وقرارات `common/` النقي (الموجة الثالثة).
//!
//! ترجمة وفية إلى Rust من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)، الملفات:
//! - `components/brave_vpn/common/features.h` و`features.cc`
//!   (ستة features وافتراضياتها المشروطة بالمنصة)
//! - `components/brave_vpn/common/pref_names.h` (أسماء prefs كلها)
//! - `components/brave_vpn/common/brave_vpn_constants.h`
//!   (روابط الإدارة ونقاط v1 المهجورة ومفاتيح الاعتماد)
//! - `components/brave_vpn/common/brave_vpn_utils.h` و`.cc`
//!   (قرارات التفعيل/السياسة/WireGuard، اسم الإدخال حسب القناة،
//!   رابط الإدارة حسب البيئة والنوع، تسجيل prefs، وترحيلاتها)
//! - `components/brave_vpn/common/buildflags/buildflags.gni`
//!   (افتراضيات أعلام البناء v1/v2/WireGuard/اللوحة/التطبيقات)
//! - `components/brave_vpn/common/mojom/brave_vpn.mojom`
//!   (قيم `ManageURLType` فقط، لأن `GetManageURLForUIType` يستهلكها)
//! - مدخلات حدود من خارج الوحدة، حرفيًا من مصدرها:
//!   `components/skus/browser/skus_utils.h` (أسماء البيئات الثلاث)
//!   و`components/skus/common/features.cc` (افتراضي `kSkusFeature`)
//!   و`components/skus/browser/skus_utils.cc`
//!   (`GetDefaultEnvironment`: production في البناء الرسمي،
//!   development otherwise).
//!
//! ما ليس هنا صراحة: خدمة VPN وسيرفراتها (Guardian/account) ليست
//! في السورس أصلًا — العميل فقط، ولا يُخترع لها مقابل. وحدود
//! Chromium (`PrefService`/`PrefRegistry`/`FeatureList`/`GURL`/
//! `version_info::Channel`) تبقى تحت كما هي بقرار عبد الله 18:51
//! (SPEC-AR.md بند 14): الدوال هنا تأخذ قيم تلك الحدود كمدخلات
//! وتُرجع القرار أو خطة الكتابة بترتيب الأصل وشروطه، ولا تنفّذ
//! الربط نفسه. بقية `components/brave_vpn/` (browser/app والاتصال
//! IKEv2/WireGuard والوكيل v2) لم تُترجم بعد.
//!
//! ## قرارات الأداء (التوأم أسرع وأخف من أول مكوّن)
//! - صفر تخصيص ذاكرة في كل المسارات: الثوابت `&'static str`،
//!   والقرارات `const fn` فوق structs صغيرة على الـstack، وجداول
//!   تسجيل prefs ثابتة تُصفّى بمكرِّر بلا تخصيص.
//! - الأصل يبني اسم الإدخال بـ`std::string` + جمع عند كل استدعاء؛
//!   هنا إحدى خمس سلاسل ثابتة جاهزة ([`entry_name`]).
//! - الأصل يقرأ `base::FeatureList` و`PrefService` عند كل قرار؛
//!   هنا القيم تُمرَّر مرة واحدة والقرار حساب نقي فوقها.
//! - لا تبعيات خارجية إطلاقًا.
//!
//! ## فروق مفروضة بالبنية (موثقة لا مخفية)
//! - الثوابت تحمل نطاقات Brave/Guardian حرفيًا كما في الأصل، لأن
//!   مقابلنا الخادمي غير موجود بعد (SPEC-AR.md بند 6)؛ تُستبدل
//!   حين يقوم المقابل ويُعرض الاستبدال على عبد الله.
//! - أسماء الـfeatures النصية: `BASE_FEATURE(kX, ...)` يولّد الاسم
//!   `X` (المعرّف بلا `k` البادئة)؛ الدليل داخل اللقطة نفسها في
//!   `chromium_src/base/feature_internal.h` حيث يُحسب الاسم
//!   `std::string_view(#feature).substr(1)`. الأسماء في
//!   [`feature_names`] (عيب-16 شق VPN).
//! - `NOTREACHED()` في الأصل (بيئة مجهولة في `GetManageUrl`، ونوع
//!   `SUPPORT` في `GetManageURLForUIType`) و`CHECK` على صلاحية
//!   `GURL` إيقاف فوري في الأصل، ويُحفظ هنا كما هو بقرار عبد الله
//!   (SPEC بند 19، عيب-02) — لا قيم آمنة بديلة، ولا توسيع
//!   للإيقاف على أخطاء التشغيل العادية.
//! - `RegisterAndroidProfilePrefs` معلَنة في `brave_vpn_utils.h`
//!   ولا تعريف ولا استعمال لها في الشجرة كلها (بحث كامل) — إعلان
//!   ميت في الأصل، فلا مقابل له هنا.
//! - افتراضيات prefs الـP3A الأربعة من
//!   `components/p3a_utils/feature_usage.cc`
//!   (`RegisterFeatureUsagePrefs`) في اللقطة نفسها: وقتان فارغان،
//!   ثم `false`، ثم قائمة (عيب-14).

// Copyright (c) 2021 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at http://mozilla.org/MPL/2.0/.

#![forbid(unsafe_code)]

/// المنصة كما تظهر في شروط `BUILDFLAG(IS_*)` في ملفات الوحدة.
/// `Other` لأي منصة لا يذكرها شرط في هذه الملفات (مثل Linux في
/// بعضها يُذكر صراحة، فله قيمة خاصة).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Platform {
    Windows,
    MacOs,
    Linux,
    Android,
    Ios,
    Other,
}

impl Platform {
    pub const fn is_windows(self) -> bool {
        matches!(self, Platform::Windows)
    }
    pub const fn is_mac(self) -> bool {
        matches!(self, Platform::MacOs)
    }
    pub const fn is_linux(self) -> bool {
        matches!(self, Platform::Linux)
    }
    pub const fn is_android(self) -> bool {
        matches!(self, Platform::Android)
    }
}

/// افتراضيات أعلام البناء من `buildflags.gni` بالضبط. هذه قيم
/// `declare_args` الافتراضية؛ GN يستطيع تجاوزها عند البناء، فمن
/// يبني بغير الافتراضي يمرّر أعلامه هو لا ناتج هذه الدالة.
/// `v2_bundling` ثابت `false` في الأصل حتى تجهز حزمة الوكيل.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BuildFlags {
    /// `enable_brave_vpn_v1`
    pub v1: bool,
    /// `enable_brave_vpn_v2`
    pub v2: bool,
    /// `enable_brave_vpn` = v1 أو v2
    pub vpn: bool,
    /// `enable_brave_vpn_panel`
    pub panel: bool,
    /// `enable_brave_vpn_wireguard`
    pub wireguard: bool,
    /// `enable_brave_vpn_v2_apps`
    pub v2_apps: bool,
    /// `enable_brave_vpn_v2_bundling`
    pub v2_bundling: bool,
}

/// يقابل حسابات `buildflags.gni` بترتيبها: v1 وv2 كلٌّ منهما
/// `(win || android || mac || ios) && !is_brave_origin_branded`،
/// ثم `vpn = v1 || v2`، واللوحة `(win || mac) && vpn`، وWireGuard
/// `(mac || win) && vpn` (تعليق الأصل يقول Windows فقط لكن الشرط
/// يشمل mac — الشرط هو الملزم)، وتطبيقات v2
/// `(win || linux || mac) && v2`.
pub const fn default_build_flags(platform: Platform, brave_origin_branded: bool) -> BuildFlags {
    build_flags(platform, brave_origin_branded, BuildFlagOverrides::NONE)
}

/// تجاوزات `declare_args` المستقلة في `buildflags.gni` (عيب-14):
/// `enable_brave_vpn_v1` و`enable_brave_vpn_v2` في كتلة، و
/// `enable_brave_vpn_panel` و`enable_brave_vpn_wireguard` في كتلة
/// ثانية افتراضياتها مبنية على `enable_brave_vpn` المحسوب من
/// القيمتين المتجاوزتين. أما `enable_brave_vpn` نفسه و
/// `enable_brave_vpn_v2_apps` و`enable_brave_vpn_v2_bundling`
/// فليست `declare_args` في الأصل، فلا تجاوز مستقلًا لها.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BuildFlagOverrides {
    pub v1: Option<bool>,
    pub v2: Option<bool>,
    pub panel: Option<bool>,
    pub wireguard: Option<bool>,
}

impl BuildFlagOverrides {
    pub const NONE: Self = Self {
        v1: None,
        v2: None,
        panel: None,
        wireguard: None,
    };
}

/// حساب أعلام البناء كما في `buildflags.gni` بترتيبه، مع تجاوزات
/// `declare_args` إن وُجدت.
pub const fn build_flags(
    platform: Platform,
    brave_origin_branded: bool,
    overrides: BuildFlagOverrides,
) -> BuildFlags {
    let arch_supported = matches!(
        platform,
        Platform::Windows | Platform::Android | Platform::MacOs | Platform::Ios
    ) && !brave_origin_branded;
    let v1 = match overrides.v1 {
        Some(value) => value,
        None => arch_supported,
    };
    let v2 = match overrides.v2 {
        Some(value) => value,
        None => arch_supported,
    };
    let vpn = v1 || v2;
    BuildFlags {
        v1,
        v2,
        vpn,
        panel: match overrides.panel {
            Some(value) => value,
            None => matches!(platform, Platform::Windows | Platform::MacOs) && vpn,
        },
        wireguard: match overrides.wireguard {
            Some(value) => value,
            None => matches!(platform, Platform::MacOs | Platform::Windows) && vpn,
        },
        v2_apps: matches!(
            platform,
            Platform::Windows | Platform::Linux | Platform::MacOs
        ) && v2,
        v2_bundling: false,
    }
}

/// حالة features الـVPN وافتراضياتها كما في `features.cc` بالضبط.
/// الحقول `Option` لأن الأصل لا يعرّف الـfeature أصلًا خارج
/// منصته (`#if BUILDFLAG(IS_WIN)`/`IS_MAC`)، فغيابه ليس `false`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct VpnFeatures {
    /// `kBraveVPN`: مفعّل افتراضيًا إلا على Linux.
    pub brave_vpn: bool,
    /// `kBraveVPNExperimentalV2`: معطّل افتراضيًا.
    pub experimental_v2: bool,
    /// `kBraveVPNLinkSubscriptionAndroidUI`: مفعّل افتراضيًا.
    pub link_subscription_android_ui: bool,
    /// `kBraveVPNDnsProtection` (Windows فقط): مفعّل افتراضيًا.
    pub dns_protection: Option<bool>,
    /// `kBraveVPNUseWireguardService` (Windows فقط): مفعّل افتراضيًا.
    pub use_wireguard_service: Option<bool>,
    /// `kBraveVPNEnableWireguardForOSX` (macOS فقط): معطّل افتراضيًا.
    pub enable_wireguard_for_osx: Option<bool>,
    /// `skus::features::kSkusFeature` من خارج الوحدة
    /// (`components/skus/common/features.cc`): مفعّل افتراضيًا،
    /// ويدخل في قرار التفعيل كما في `IsBraveVPNFeatureEnabled`.
    pub skus: bool,
}

impl VpnFeatures {
    /// الافتراضيات لمنصة بعينها، كما يعرّفها `features.cc`.
    pub const fn defaults(platform: Platform) -> Self {
        VpnFeatures {
            brave_vpn: !platform.is_linux(),
            experimental_v2: false,
            link_subscription_android_ui: true,
            dns_protection: if platform.is_windows() {
                Some(true)
            } else {
                None
            },
            use_wireguard_service: if platform.is_windows() {
                Some(true)
            } else {
                None
            },
            enable_wireguard_for_osx: if platform.is_mac() { Some(false) } else { None },
            skus: true,
        }
    }
}

/// أسماء الـfeatures النصية كما يولّدها `BASE_FEATURE(kX, ...)`:
/// المعرّف بلا `k` البادئة (انظر رأس الملف للدليل داخل اللقطة).
/// شروط المنصة هي شروط تعريف كل feature في `features.cc`.
pub mod feature_names {
    /// `kBraveVPN`
    pub const BRAVE_VPN: &str = "BraveVPN";
    /// `kBraveVPNExperimentalV2`
    pub const BRAVE_VPN_EXPERIMENTAL_V2: &str = "BraveVPNExperimentalV2";
    /// `kBraveVPNLinkSubscriptionAndroidUI`
    pub const BRAVE_VPN_LINK_SUBSCRIPTION_ANDROID_UI: &str = "BraveVPNLinkSubscriptionAndroidUI";
    /// `kBraveVPNDnsProtection` (Windows فقط)
    pub const BRAVE_VPN_DNS_PROTECTION: &str = "BraveVPNDnsProtection";
    /// `kBraveVPNUseWireguardService` (Windows فقط)
    pub const BRAVE_VPN_USE_WIREGUARD_SERVICE: &str = "BraveVPNUseWireguardService";
    /// `kBraveVPNEnableWireguardForOSX` (macOS فقط)
    pub const BRAVE_VPN_ENABLE_WIREGUARD_FOR_OSX: &str = "BraveVPNEnableWireguardForOSX";
    /// `skus::features::kSkusFeature`
    pub const SKUS_FEATURE: &str = "SkusFeature";
}

/// يقابل `IsBraveVPNFeatureEnabled`: `kBraveVPN && kSkusFeature`
/// بهذا الترتيب.
pub const fn is_feature_enabled(features: VpnFeatures) -> bool {
    features.brave_vpn && features.skus
}

/// يقابل `IsBraveVPNDisabledByPolicy` بترتيب فحوصه الصارم:
/// وجود الـpref، ثم (إلا على macOS) كونه مُدارًا بالسياسة، ثم
/// قيمته. تعليق الأصل: على macOS قد يعطي `IsManagedPreference`
/// ‏`false` مع ضبط `defaults write`، والـpref لا يُضبط إلا
/// بالسياسة فتخطي الشرط هناك مقصود. `DCHECK(prefs)` في الأصل
/// حدّ ربط: المدخلات هنا هي ما كان سيقرأه من `PrefService`.
pub const fn is_disabled_by_policy(
    platform: Platform,
    pref_exists: bool,
    is_managed: bool,
    pref_value: bool,
) -> bool {
    pref_exists && (platform.is_mac() || is_managed) && pref_value
}

/// يقابل `IsBraveVPNEnabled`:
/// `!IsBraveVPNDisabledByPolicy && IsBraveVPNFeatureEnabled`.
pub const fn is_enabled(
    platform: Platform,
    features: VpnFeatures,
    policy_pref_exists: bool,
    policy_is_managed: bool,
    policy_pref_value: bool,
) -> bool {
    !is_disabled_by_policy(
        platform,
        policy_pref_exists,
        policy_is_managed,
        policy_pref_value,
    ) && is_feature_enabled(features)
}

/// يقابل `IsBraveVPNWireguardEnabled` بترتيبه: إن لم يكن الـfeature
/// مفعّلًا فـ`false` أولًا، ثم إن غاب علم بناء WireGuard فـ`false`،
/// وإلا قيمة الـpref مقترنة على macOS بـfeature الـOSX.
/// `enable_wireguard_for_osx` يُمرَّر `false` خارج macOS ولا يُقرأ.
pub const fn is_wireguard_enabled(
    platform: Platform,
    features: VpnFeatures,
    wireguard_build_enabled: bool,
    wireguard_pref: bool,
    enable_wireguard_for_osx: bool,
) -> bool {
    if !is_feature_enabled(features) {
        return false;
    }
    if !wireguard_build_enabled {
        return false;
    }
    if platform.is_mac() {
        wireguard_pref && enable_wireguard_for_osx
    } else {
        wireguard_pref
    }
}

/// يقابل `EnableWireguardIfPossible` (Windows فقط في الأصل): إن
/// وُجد pref الـWireGuard وكان على قيمته الافتراضية، يُكتب فيه
/// حال feature خدمة WireGuard؛ وإلا لا كتابة. الناتج خطة كتابة:
/// `Some(قيمة)` تعني `SetBoolean(kBraveVPNWireguardEnabled, قيمة)`.
pub const fn enable_wireguard_if_possible(
    wireguard_pref_exists: bool,
    wireguard_pref_is_default: bool,
    use_wireguard_service_feature: bool,
) -> Option<bool> {
    if wireguard_pref_exists && wireguard_pref_is_default {
        Some(use_wireguard_service_feature)
    } else {
        None
    }
}

/// قناة الإصدار كما يستهلكها `GetBraveVPNEntryName` من
/// `version_info::Channel` (حد Chromium). `Other` يقابل فرع
/// `default` في الأصل.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Channel {
    Unknown,
    Canary,
    Dev,
    Beta,
    Stable,
    Other,
}

/// يقابل `GetBraveVPNEntryName`: الأساس `BraveVPN` ولاحقة القناة.
/// الأصل يجمع سلسلتين بتخصيص؛ هنا سلسلة ثابتة جاهزة لكل فرع.
pub const fn entry_name(channel: Channel) -> &'static str {
    match channel {
        Channel::Unknown => "BraveVPNDevelopment",
        Channel::Canary => "BraveVPNNightly",
        Channel::Dev => "BraveVPNDev",
        Channel::Beta => "BraveVPNBeta",
        Channel::Stable | Channel::Other => "BraveVPN",
    }
}

/// أسماء البيئات من `components/skus/browser/skus_utils.h` حرفيًا
/// (حد خارج الوحدة يستهلكه `GetManageUrl` واختبار الأصل).
pub mod env {
    /// `skus::kEnvProduction`
    pub const PRODUCTION: &str = "production";
    /// `skus::kEnvStaging`
    pub const STAGING: &str = "staging";
    /// `skus::kEnvDevelopment`
    pub const DEVELOPMENT: &str = "development";
}

/// يقابل `skus::GetDefaultEnvironment` (حد خارج الوحدة): البناء
/// الرسمي production وغيره development. هو افتراضي pref البيئة
/// في تسجيل local state.
pub const fn default_environment(official_build: bool) -> &'static str {
    if official_build {
        env::PRODUCTION
    } else {
        env::DEVELOPMENT
    }
}

/// يقابل `GetBraveVPNPaymentsEnv`: يعيد البيئة كما هي (تعليق
/// الأصل: بيئة الدفع هي نفسها بيئة SKUs).
pub const fn payments_env(env: &str) -> &str {
    env
}

/// يقابل `GetManageUrl` (`brave_vpn_utils.cc:250`) بمقارناته
/// الصارمة وترتيبها: production ثم staging ثم development. أي
/// قيمة أخرى `NOTREACHED() << "All env handled above."` إيقاف
/// فوري كما الأصل (بند 19). الفرع مستحيل في الاستعمال الأصلي
/// لأن البيئة تأتي من `GetCurrentEnvironment` ولا تحمل إلا
/// إحدى قيم SKUs الثلاث؛ غيرها كسر عقد داخلي لا خطأ عادي.
pub const fn manage_url(env: &str) -> &'static str {
    // مقارنة سلاسل في const fn: حلقة بايتات بلا تخصيص.
    const fn eq(a: &str, b: &str) -> bool {
        let (a, b) = (a.as_bytes(), b.as_bytes());
        if a.len() != b.len() {
            return false;
        }
        let mut i = 0;
        while i < a.len() {
            if a[i] != b[i] {
                return false;
            }
            i += 1;
        }
        true
    }
    if eq(env, env::PRODUCTION) {
        constants::MANAGE_URL_PROD
    } else if eq(env, env::STAGING) {
        constants::MANAGE_URL_STAGING
    } else if eq(env, env::DEVELOPMENT) {
        constants::MANAGE_URL_DEV
    } else {
        panic!("NOTREACHED: All env handled above.")
    }
}

/// قيم `mojom::ManageURLType` من `brave_vpn.mojom` بترتيبها.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(i32)]
pub enum ManageUrlType {
    Checkout = 0,
    Recover = 1,
    Privacy = 2,
    About = 3,
    Manage = 4,
    Support = 5,
    AboutSmartProxy = 6,
}

/// ناتج قرار `GetManageURLForUIType` قبل حد `GURL`: الأصل يبني
/// `GURL` فعليًا (استبدال query أو رابط ثابت أو رابط الإدارة
/// نفسه)؛ هنا القرار فقط وحد الربط يبني الرابط.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ManageUrlDecision {
    /// استبدل query رابط الإدارة بهذه السلسلة حرفيًا
    /// (`GURL::Replacements::SetQueryStr`).
    ReplaceQuery(&'static str),
    /// رابط ثابت حرفي من الأصل، يتجاهل رابط الإدارة.
    Fixed(&'static str),
    /// رابط الإدارة نفسه كما مُرّر.
    ManageUrl,
}

/// يقابل `GetManageURLForUIType` (`brave_vpn_utils.cc:136`):
/// `CHECK(manage_url.is_valid())` أولًا إيقاف فوري كما الأصل،
/// ثم الفرع حسب النوع بسلاسله الحرفية، و`default` (يقع فيه
/// `SUPPORT` الذي لا يمرره أي مستدعٍ أصلي) `NOTREACHED()` إيقاف
/// فوري كما الأصل (بند 19)؛ كلا الفرعين كسر عقد داخلي مستحيل
/// في الاستعمال الأصلي، لا خطأ تشغيل عادي.
pub const fn manage_url_for_ui_type(
    url_type: ManageUrlType,
    manage_url_is_valid: bool,
) -> ManageUrlDecision {
    if !manage_url_is_valid {
        panic!("CHECK failed: manage_url.is_valid()");
    }
    match url_type {
        ManageUrlType::Checkout => {
            ManageUrlDecision::ReplaceQuery("intent=checkout&product=vpn")
        }
        ManageUrlType::Recover => {
            ManageUrlDecision::ReplaceQuery("intent=recover&product=vpn")
        }
        ManageUrlType::Privacy => {
            ManageUrlDecision::Fixed("https://brave.com/privacy/browser/#vpn")
        }
        ManageUrlType::About => ManageUrlDecision::Fixed(constants::ABOUT_URL),
        ManageUrlType::Manage => ManageUrlDecision::ManageUrl,
        ManageUrlType::AboutSmartProxy => ManageUrlDecision::Fixed(
            "https://support.brave.app/hc/en-us/articles/32105253704333-What-is-Smart-Proxy-Routing",
        ),
        ManageUrlType::Support => panic!("NOTREACHED: GetManageURLForUIType default"),
    }
}

/// ثوابت `brave_vpn_constants.h` حرفيًا. النطاقات Brave/Guardian
/// كما هي حتى يقوم مقابلنا الخادمي (انظر رأس الملف).
pub mod constants {
    /// `kManageUrlProd`
    pub const MANAGE_URL_PROD: &str = "https://account.brave.com/account/";
    /// `kManageUrlStaging`
    pub const MANAGE_URL_STAGING: &str = "https://account.bravesoftware.com/account/";
    /// `kManageUrlDev`
    pub const MANAGE_URL_DEV: &str = "https://account.brave.software/account/";
    /// `kFeedbackUrl` (تعليق الأصل: مؤقت حتى يجهز رابط ملاحظات VPN)
    pub const FEEDBACK_URL: &str = "https://support.brave.app/";
    /// `kAboutUrl`
    pub const ABOUT_URL: &str = "https://brave.com/firewall-vpn/";
    /// نقاط `v1::endpoints` المهجورة حرفيًا. تعليق الأصل:
    /// TODO إزالتها كلها (issue 54596) لأنها لبنية v1 فقط؛
    /// تبقى هنا ما بقيت في الأصل.
    pub mod v1_endpoints {
        /// `kCreateSupportTicket`
        pub const CREATE_SUPPORT_TICKET: &str = "api/v1.2/partners/support-ticket";
        /// `kSupportTicketEmailKey`
        pub const SUPPORT_TICKET_EMAIL_KEY: &str = "email";
        /// `kSupportTicketSubjectKey`
        pub const SUPPORT_TICKET_SUBJECT_KEY: &str = "subject";
        /// `kSupportTicketSupportTicketKey`
        pub const SUPPORT_TICKET_SUPPORT_TICKET_KEY: &str = "support-ticket";
        /// `kSupportTicketPartnerClientIdKey`
        pub const SUPPORT_TICKET_PARTNER_CLIENT_ID_KEY: &str = "partner-client-id";
        /// `kSupportTicketSubscriberCredential`
        pub const SUPPORT_TICKET_SUBSCRIBER_CREDENTIAL: &str = "subscriber-credential";
        /// `kSupportTicketPaymentValidationMethodKey`
        pub const SUPPORT_TICKET_PAYMENT_VALIDATION_METHOD_KEY: &str = "payment-validation-method";
        /// `kVpnHost`
        pub const VPN_HOST: &str = "connect-api.guardianapp.com";
        /// `kServerRegionsWithCities`
        pub const SERVER_REGIONS_WITH_CITIES: &str = "api/v1.3/servers/all-server-regions/";
        /// `kTimezonesForRegions`
        pub const TIMEZONES_FOR_REGIONS: &str = "api/v1.1/servers/timezones-for-regions";
        /// `kHostnameForRegionNew`
        pub const HOSTNAME_FOR_REGION_NEW: &str = "api/v1.3/servers/hostnames-for-region";
        /// `kProfileCredential`
        pub const PROFILE_CREDENTIAL: &str = "api/v1.1/register-and-create";
        /// `kCredential`
        pub const CREDENTIAL: &str = "api/v1.3/device/";
        /// `kVerifyPurchaseToken`
        pub const VERIFY_PURCHASE_TOKEN: &str = "api/v1.1/verify-purchase-token";
        /// `kCreateSubscriberCredentialV12`
        pub const CREATE_SUBSCRIBER_CREDENTIAL_V12: &str = "api/v1.2/subscriber-credential/create";
        /// `kServerStatus`
        pub const SERVER_STATUS: &str = "api/v1.3/server-status";
    }

    /// `kP3AIntervalHours`
    pub const P3A_INTERVAL_HOURS: i32 = 24;
    /// `kSubscriberCredentialKey`
    pub const SUBSCRIBER_CREDENTIAL_KEY: &str = "credential";
    /// `kSkusCredentialKey`
    pub const SKUS_CREDENTIAL_KEY: &str = "skus_credential";
    /// `kRetriedSkusCredentialKey`
    pub const RETRIED_SKUS_CREDENTIAL_KEY: &str = "retried_skus_credential";
    /// `kSubscriberCredentialExpirationKey`
    pub const SUBSCRIBER_CREDENTIAL_EXPIRATION_KEY: &str = "expiration";
    /// `kProxyUrl` (نقطة PAC للـsmart proxy routing عند Guardian)
    pub const PROXY_URL: &str =
        "https://connect-api.guardianapp.com/api/v1/smart-proxy-routing/static-pac";
    /// `kCredentialSummaryActiveKey`
    pub const CREDENTIAL_SUMMARY_ACTIVE_KEY: &str = "active";
    /// `kCredentialSummaryRemainingCredentialCountKey`
    pub const CREDENTIAL_SUMMARY_REMAINING_CREDENTIAL_COUNT_KEY: &str =
        "remaining_credential_count";
    /// `kTokenNoLongerValid`
    pub const TOKEN_NO_LONGER_VALID: &str = "Token No Longer Valid";
}

/// أسماء prefs من `pref_names.h` حرفيًا وبترتيب الملف. ما كان
/// مشروطًا بمنصة أو علم بناء في الأصل موثق على ثابتته؛ الثابت
/// نفسه موجود هنا دائمًا لأن شرط وجوده يخص التسجيل والاستعمال
/// (خطط التسجيل أدناه تطبق الشروط)، لا قيمة السلسلة.
pub mod prefs {
    /// `kManagedBraveVPNDisabled`
    pub const MANAGED_DISABLED: &str = "brave.brave_vpn.disabled_by_policy";
    /// `kBraveVPNLocalStateMigrated`
    pub const LOCAL_STATE_MIGRATED: &str = "brave.brave_vpn.migrated";
    /// `kBraveVPNRootPref`
    pub const ROOT: &str = "brave.brave_vpn";
    /// `kBraveVPNShowButton`
    pub const SHOW_BUTTON: &str = "brave.brave_vpn.show_button";
    /// `kBraveVPNDeviceRegion`
    pub const DEVICE_REGION: &str = "brave.brave_vpn.device_region_name";
    /// `kBraveVPNSelectedRegion` — اسم v1 محفوظ للتوافق الرجعي
    /// (تعليق الأصل: بروفايل مُرحَّل على Brave أقدم قد ينهار لو
    /// وجد اسم v2 في قائمة v1).
    pub const SELECTED_REGION: &str = "brave.brave_vpn.selected_region_name";
    /// `kBraveVPNSelectedRegionV2`
    pub const SELECTED_REGION_V2: &str = "brave.brave_vpn.selected_region_name_v2";
    /// `kBraveVPNRegionListVersion`
    pub const REGION_LIST_VERSION: &str = "brave.brave_vpn.region_list_version";
    /// `kBraveVpnShowDNSPolicyWarningDialog` (Windows فقط في الأصل)
    pub const SHOW_DNS_POLICY_WARNING_DIALOG: &str =
        "brave.brave_vpn.show_dns_policy_warning_dialog";
    /// `kBraveVPNShowNotificationDialog` (Windows فقط في الأصل)
    pub const SHOW_NOTIFICATION_DIALOG: &str = "brave.brave_vpn.show_notification_dialog";
    /// `kBraveVPNWireguardFallbackDialog` (Windows فقط في الأصل)
    pub const WIREGUARD_FALLBACK_DIALOG: &str = "brave.brave_vpn.show_wireguard_fallback_dialog";
    /// `kBraveVPNWireguardEnabled` (بعلم بناء WireGuard في الأصل)
    pub const WIREGUARD_ENABLED: &str = "brave.brave_vpn.wireguard_enabled";
    /// `kBraveVPNWireguardAllowLanTraffic` (بعلم بناء WireGuard)
    pub const WIREGUARD_ALLOW_LAN_TRAFFIC: &str = "brave.brave_vpn.wireguard_allow_lan_traffic";
    /// `kBraveVPNOnDemandEnabled` (macOS فقط في الأصل)
    pub const ON_DEMAND_ENABLED: &str = "brave.brave_vpn.on_demand_enabled";
    /// `kBraveVPNSmartProxyRoutingEnabled`
    pub const SMART_PROXY_ROUTING_ENABLED: &str = "brave.brave_vpn.smart_proxy_routing_enabled";
    /// `kBraveVPNWireguardProfileCredentials`
    pub const WIREGUARD_PROFILE_CREDENTIALS: &str = "brave.brave_vpn.wireguard.profile_credentials";
    /// `kBraveVPNEnvironment`
    pub const ENVIRONMENT: &str = "brave.brave_vpn.env";
    /// `kBraveVPNSubscriberCredential` — قاموس فيه اعتماد المشترك
    /// وتاريخ انتهائه (تعليق الأصل).
    pub const SUBSCRIBER_CREDENTIAL: &str = "brave.brave_vpn.subscriber_credential";
    /// `kBraveVPNLastCredentialExpiry` — انتهاء آخر اعتماد مُستبدل
    /// (تعليق الأصل: مفيد إن فشل الاستبدال واستُنفدت الاعتمادات).
    pub const LAST_CREDENTIAL_EXPIRY: &str = "brave.brave_vpn.last_credential_expiry";
    /// `kBraveVPNSessionExpiredDate` — وقت انتهاء الجلسة.
    pub const SESSION_EXPIRED_DATE: &str = "brave.brave_vpn.session_expired_date";
    /// `kBraveVPNPurchaseTokenAndroid` (Android فقط في الأصل)
    pub const PURCHASE_TOKEN_ANDROID: &str = "brave.brave_vpn.purchase_token_android";
    /// `kBraveVPNPackageAndroid` (Android فقط في الأصل)
    pub const PACKAGE_ANDROID: &str = "brave.brave_vpn.package_android";
    /// `kBraveVPNProductIdAndroid` (Android فقط في الأصل)
    pub const PRODUCT_ID_ANDROID: &str = "brave.brave_vpn.product_id_android";
    /// `kBraveVPNFirstUseTime`
    pub const FIRST_USE_TIME: &str = "brave.brave_vpn.first_use_time";
    /// `kBraveVPNLastUseTime`
    pub const LAST_USE_TIME: &str = "brave.brave_vpn.last_use_time";
    /// `kBraveVPNUsedSecondDay`
    pub const USED_SECOND_DAY: &str = "brave.brave_vpn.used_second_day";
    /// `kBraveVPNDaysInMonthUsed`
    pub const DAYS_IN_MONTH_USED: &str = "brave.brave_vpn.days_in_month_used";
    /// `kBraveVPNWidgetUsageWeeklyStorage`
    pub const WIDGET_USAGE_WEEKLY_STORAGE: &str = "brave.brave_vpn.widget_usage";
    /// `kBraveVPNConnectedMinutesWeeklyStorage`
    pub const CONNECTED_MINUTES_WEEKLY_STORAGE: &str = "brave.brave_vpn.connected_minutes";
    /// `kBraveVPNRegionList` — DEPRECATED في الأصل، لا يُستعمل جديدًا.
    pub const REGION_LIST_DEPRECATED: &str = "brave.brave_vpn.region_list";
    /// `kBraveVPNRegionListFetchedDate` — DEPRECATED في الأصل.
    pub const REGION_LIST_FETCHED_DATE_DEPRECATED: &str =
        "brave.brave_vpn.region_list_fetched_date";
}

/// افتراضي pref عند تسجيله، بنوعه كما في استدعاء `Register*Pref`
/// الأصلي.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PrefDefault {
    Bool(bool),
    Integer(i32),
    String(&'static str),
    Dictionary,
    List,
    /// `RegisterTimePref(name, {})` — وقت فارغ.
    TimeEmpty,
    /// افتراضيه `skus::GetDefaultEnvironment()`؛ يُحسم عند الربط
    /// بـ[`default_environment`].
    DefaultEnvironment,
}

/// سطر واحد في خطة تسجيل prefs: الاسم وافتراضيه.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PrefRegistration {
    pub name: &'static str,
    pub default: PrefDefault,
}

const fn reg(name: &'static str, default: PrefDefault) -> PrefRegistration {
    PrefRegistration { name, default }
}

/// شرط ظهور سطر التسجيل كما في `#if` الأصل.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RegCondition {
    Always,
    NotAndroid,
    Windows,
    Android,
    MacOs,
    WireguardBuild,
}

impl RegCondition {
    const fn holds(self, platform: Platform, wireguard_build_enabled: bool) -> bool {
        match self {
            RegCondition::Always => true,
            RegCondition::NotAndroid => !platform.is_android(),
            RegCondition::Windows => platform.is_windows(),
            RegCondition::Android => platform.is_android(),
            RegCondition::MacOs => platform.is_mac(),
            RegCondition::WireguardBuild => wireguard_build_enabled,
        }
    }
}

/// مكرِّر خطط التسجيل: يمشي الجدول الثابت بترتيب الأصل ويتخطى ما
/// لا ينطبق شرطه. صفر تخصيص.
#[derive(Debug, Clone, Copy)]
pub struct PrefRegistrations {
    table: &'static [(RegCondition, PrefRegistration)],
    platform: Platform,
    wireguard_build_enabled: bool,
    index: usize,
}

impl Iterator for PrefRegistrations {
    type Item = PrefRegistration;

    fn next(&mut self) -> Option<PrefRegistration> {
        while self.index < self.table.len() {
            let (condition, registration) = self.table[self.index];
            self.index += 1;
            if condition.holds(self.platform, self.wireguard_build_enabled) {
                return Some(registration);
            }
        }
        None
    }
}

/// جدول `RegisterLocalStatePrefs` بترتيبه: أولًا prefs الـP3A
/// الأربعة عبر `RegisterFeatureUsagePrefs` (بترتيب وسائطه:
/// first, last, used_second_day, days_in_month_used، والوسيط
/// الأخير `nullptr` فلا خامس) وبافتراضياتها من
/// `components/p3a_utils/feature_usage.cc`: وقت، وقت، `false`،
/// قائمة. ثم `RegisterVPNLocalStatePrefs` بسطوره.
static LOCAL_STATE_TABLE: &[(RegCondition, PrefRegistration)] = &[
    (
        RegCondition::Always,
        reg(prefs::FIRST_USE_TIME, PrefDefault::TimeEmpty),
    ),
    (
        RegCondition::Always,
        reg(prefs::LAST_USE_TIME, PrefDefault::TimeEmpty),
    ),
    (
        RegCondition::Always,
        reg(prefs::USED_SECOND_DAY, PrefDefault::Bool(false)),
    ),
    (
        RegCondition::Always,
        reg(prefs::DAYS_IN_MONTH_USED, PrefDefault::List),
    ),
    (
        RegCondition::NotAndroid,
        reg(prefs::REGION_LIST_VERSION, PrefDefault::Integer(1)),
    ),
    (
        RegCondition::NotAndroid,
        reg(prefs::DEVICE_REGION, PrefDefault::String("")),
    ),
    (
        RegCondition::NotAndroid,
        reg(prefs::SELECTED_REGION, PrefDefault::String("")),
    ),
    (
        RegCondition::NotAndroid,
        reg(prefs::SELECTED_REGION_V2, PrefDefault::String("")),
    ),
    (
        RegCondition::Always,
        reg(prefs::ENVIRONMENT, PrefDefault::DefaultEnvironment),
    ),
    (
        RegCondition::Always,
        reg(
            prefs::WIREGUARD_PROFILE_CREDENTIALS,
            PrefDefault::String(""),
        ),
    ),
    (
        RegCondition::Always,
        reg(prefs::ROOT, PrefDefault::Dictionary),
    ),
    (
        RegCondition::Always,
        reg(prefs::SUBSCRIBER_CREDENTIAL, PrefDefault::Dictionary),
    ),
    (
        RegCondition::Always,
        reg(prefs::LAST_CREDENTIAL_EXPIRY, PrefDefault::TimeEmpty),
    ),
    (
        RegCondition::Always,
        reg(prefs::LOCAL_STATE_MIGRATED, PrefDefault::Bool(false)),
    ),
    (
        RegCondition::Always,
        reg(prefs::SESSION_EXPIRED_DATE, PrefDefault::TimeEmpty),
    ),
    (
        RegCondition::WireguardBuild,
        reg(prefs::WIREGUARD_ENABLED, PrefDefault::Bool(false)),
    ),
    (
        RegCondition::WireguardBuild,
        reg(prefs::WIREGUARD_ALLOW_LAN_TRAFFIC, PrefDefault::Bool(true)),
    ),
    (
        RegCondition::MacOs,
        reg(prefs::ON_DEMAND_ENABLED, PrefDefault::Bool(false)),
    ),
    (
        RegCondition::Always,
        reg(prefs::SMART_PROXY_ROUTING_ENABLED, PrefDefault::Bool(true)),
    ),
    (
        RegCondition::Always,
        reg(prefs::WIDGET_USAGE_WEEKLY_STORAGE, PrefDefault::List),
    ),
    (
        RegCondition::Always,
        reg(prefs::CONNECTED_MINUTES_WEEKLY_STORAGE, PrefDefault::List),
    ),
];

/// يقابل `RegisterLocalStatePrefs` كخطة بترتيب الأصل وشروطه.
pub const fn local_state_pref_registrations(
    platform: Platform,
    wireguard_build_enabled: bool,
) -> PrefRegistrations {
    PrefRegistrations {
        table: LOCAL_STATE_TABLE,
        platform,
        wireguard_build_enabled,
        index: 0,
    }
}

/// جدول `RegisterProfilePrefs` بترتيبه. ملحوظة: pref تحذير DNS
/// ‏(`SHOW_DNS_POLICY_WARNING_DIALOG`) غير مسجَّل هنا في الأصل.
static PROFILE_TABLE: &[(RegCondition, PrefRegistration)] = &[
    (
        RegCondition::Always,
        reg(prefs::MANAGED_DISABLED, PrefDefault::Bool(false)),
    ),
    (
        RegCondition::Always,
        reg(prefs::ROOT, PrefDefault::Dictionary),
    ),
    (
        RegCondition::Always,
        reg(prefs::SHOW_BUTTON, PrefDefault::Bool(true)),
    ),
    (
        RegCondition::Windows,
        reg(prefs::SHOW_NOTIFICATION_DIALOG, PrefDefault::Bool(true)),
    ),
    (
        RegCondition::Windows,
        reg(prefs::WIREGUARD_FALLBACK_DIALOG, PrefDefault::Bool(true)),
    ),
    (
        RegCondition::Android,
        reg(prefs::PURCHASE_TOKEN_ANDROID, PrefDefault::String("")),
    ),
    (
        RegCondition::Android,
        reg(prefs::PACKAGE_ANDROID, PrefDefault::String("")),
    ),
    (
        RegCondition::Android,
        reg(prefs::PRODUCT_ID_ANDROID, PrefDefault::String("")),
    ),
];

/// يقابل `RegisterProfilePrefs` كخطة بترتيب الأصل وشروطه.
pub const fn profile_pref_registrations(platform: Platform) -> PrefRegistrations {
    PrefRegistrations {
        table: PROFILE_TABLE,
        platform,
        wireguard_build_enabled: false,
        index: 0,
    }
}

/// جدول `RegisterLocalStatePrefsForMigration` (أُضيف 02/2026 في
/// تعليق الأصل، وغير Android فقط).
static MIGRATION_TABLE: &[(RegCondition, PrefRegistration)] = &[
    (
        RegCondition::NotAndroid,
        reg(prefs::REGION_LIST_DEPRECATED, PrefDefault::List),
    ),
    (
        RegCondition::NotAndroid,
        reg(
            prefs::REGION_LIST_FETCHED_DATE_DEPRECATED,
            PrefDefault::TimeEmpty,
        ),
    ),
];

/// يقابل `RegisterLocalStatePrefsForMigration` كخطة.
pub const fn migration_pref_registrations(platform: Platform) -> PrefRegistrations {
    PrefRegistrations {
        table: MIGRATION_TABLE,
        platform,
        wireguard_build_enabled: false,
        index: 0,
    }
}

/// خريطة أسماء مناطق v1 إلى v2 (`kV1ToV2Map`)، 33 مدخلًا بترتيب
/// كتابتها في الأصل حرفيًا، بما فيها مداخل الهوية. الأصل
/// `fixed_flat_map` يفرزها داخليًا؛ البحث هنا خطي على الجدول
/// الثابت ونتيجته مطابقة لأن المفاتيح فريدة.
pub const V1_TO_V2_REGION_MAP: &[(&str, &str)] = &[
    ("au-au", "ocn-aus"),
    ("eu-at", "eu-at"),
    ("eu-be", "eu-be"),
    ("sa-brazil", "sa-brz"),
    ("ca-east", "na-can"),
    ("sa-cl", "sa-cl"),
    ("sa-colombia", "sa-co"),
    ("eu-cr", "eu-cr"),
    ("eu-cz", "eu-cz"),
    ("eu-dk", "eu-dk"),
    ("eu-fr", "eu-fr"),
    ("eu-de", "eu-de"),
    ("eu-gr", "eu-gr"),
    ("eu-ir", "eu-ie"),
    ("eu-italy", "eu-it"),
    ("asia-jp", "asia-jp"),
    ("sa-mexico", "sa-mx"),
    ("eu-nl", "eu-nl"),
    ("eu-pl", "eu-pl"),
    ("eu-pt", "eu-pt"),
    ("eu-ro", "eu-ro"),
    ("asia-sg", "asia-sg"),
    ("af-za", "af-za"),
    ("eu-es", "eu-es"),
    ("eu-sweden", "eu-se"),
    ("eu-ch", "eu-ch"),
    ("us-central", "na-usa"),
    ("us-east", "na-usa"),
    ("us-mountain", "na-usa"),
    ("us-north-west", "na-usa"),
    ("us-west", "na-usa"),
    ("eu-ua", "eu-ua"),
    ("eu-en", "eu-en"),
];

/// بحث `kV1ToV2Map.contains/at`: الاسم المقابل أو [`None`].
/// مقارنة صارمة كاملة كما في `string_view` الأصلي.
pub const fn v2_region_name(v1_name: &str) -> Option<&'static str> {
    let mut i = 0;
    while i < V1_TO_V2_REGION_MAP.len() {
        let (from, to) = V1_TO_V2_REGION_MAP[i];
        if from.len() == v1_name.len() {
            let (a, b) = (from.as_bytes(), v1_name.as_bytes());
            let mut j = 0;
            let mut equal = true;
            while j < a.len() {
                if a[j] != b[j] {
                    equal = false;
                    break;
                }
                j += 1;
            }
            if equal {
                return Some(to);
            }
        }
        i += 1;
    }
    None
}

/// خطة `MigrateLocalStatePrefs` (و`MigrateFromV1ToV2` داخلها).
/// على Android جسم الدالة كله خارج البناء في الأصل، فالخطة فارغة.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct LocalStateMigrationPlan {
    /// `SetString(kBraveVPNSelectedRegionV2, ...)` إن وُجد مقابل.
    pub set_selected_region_v2: Option<&'static str>,
    /// `SetInteger(kBraveVPNRegionListVersion, 2)`.
    pub set_region_list_version_2: bool,
    /// مسح الـprefين المهجورين (يقع دائمًا خارج Android، حتى لو
    /// لم يكن الإصدار 1) بترتيب الأصل: القائمة ثم تاريخ جلبها.
    pub clear_deprecated_region_prefs: bool,
}

/// يقابل `MigrateLocalStatePrefs` بترتيب فحوصه: Android لا شيء؛
/// ثم إن كان إصدار قائمة المناطق 1 بالضبط رُحّل الاسم المختار
/// (فارغ: لا اسم جديد؛ معروف: مقابله v2؛ مجهول: لا كتابة للاسم)
/// وكُتب الإصدار 2 في كل أحوال الترحيل؛ ثم مسح المهجور دائمًا.
/// اسم v1 نفسه لا يُمسّ (يبقى للتوافق الرجعي).
pub const fn migrate_local_state_prefs(
    platform: Platform,
    region_list_version: i32,
    selected_region_v1: &str,
) -> LocalStateMigrationPlan {
    if platform.is_android() {
        return LocalStateMigrationPlan {
            set_selected_region_v2: None,
            set_region_list_version_2: false,
            clear_deprecated_region_prefs: false,
        };
    }
    let mut plan = LocalStateMigrationPlan {
        set_selected_region_v2: None,
        set_region_list_version_2: false,
        clear_deprecated_region_prefs: true,
    };
    if region_list_version == 1 {
        if !selected_region_v1.is_empty() {
            plan.set_selected_region_v2 = v2_region_name(selected_region_v1);
        }
        plan.set_region_list_version_2 = true;
    }
    plan
}

/// مصدر قاموس الجذر الذي يُكتب في local state عند الترحيل.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MigratedRootSource {
    /// قاموس البروفايل وحده (لا قاموس في local state).
    ProfileOnly,
    /// قاموس local state مدموجًا فيه قاموس البروفايل، بهذا
    /// الاتجاه كما في الأصل: `result = local.Clone();
    /// result.Merge(profile)` — دلالة الدمج عند تعارض المفاتيح
    /// تملكها `base::DictValue` في حد Chromium.
    LocalMergedWithProfile,
}

/// خطة `MigrateVPNSettings` بعملياتها بترتيب تنفيذ الأصل.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum VpnSettingsMigrationPlan {
    /// `kBraveVPNLocalStateMigrated` مضبوط أصلًا: عودة فورية،
    /// لا كتابة ولا مسح.
    AlreadyMigrated,
    /// لا قاموس جذر في البروفايل: يُضبط علم الترحيل فقط.
    MarkMigratedOnly,
    /// ترحيل فعلي، والعمليات بالترتيب:
    /// 1. `SetDict(local, ROOT, الناتج)` بعد حذف مفتاح
    ///    `show_button` منه إن كان موجودًا كقيمة bool
    ///    (`FindBool` في الأصل: غير الـbool لا يُحذف).
    /// 2. `SetBoolean(local, LOCAL_STATE_MIGRATED, true)`.
    /// 3. قراءة `show_button` من البروفايل (قبل المسح) ثم
    ///    `ClearPref(profile, ROOT)`.
    /// 4. `SetBoolean(profile, SHOW_BUTTON, القيمة المقروءة)`.
    Migrate {
        root_source: MigratedRootSource,
        remove_show_button_key: bool,
        restore_show_button: bool,
    },
}

/// يقابل `MigrateVPNSettings` بترتيب فحوصه الصارم: علم الترحيل
/// أولًا، ثم وجود قاموس البروفايل، ثم الدمج والحذف والمسح
/// والاستعادة. `result_show_button_is_bool` هو ناتج
/// `result.FindBool("show_button")` في الأصل (آخر جزء من اسم
/// الـpref بعد تقسيمه على `.`)، و`profile_show_button` قيمة
/// `GetBoolean(SHOW_BUTTON)` قبل مسح الجذر.
pub const fn migrate_vpn_settings(
    local_state_already_migrated: bool,
    profile_has_root: bool,
    local_has_root: bool,
    result_show_button_is_bool: bool,
    profile_show_button: bool,
) -> VpnSettingsMigrationPlan {
    if local_state_already_migrated {
        return VpnSettingsMigrationPlan::AlreadyMigrated;
    }
    if !profile_has_root {
        return VpnSettingsMigrationPlan::MarkMigratedOnly;
    }
    VpnSettingsMigrationPlan::Migrate {
        root_source: if local_has_root {
            MigratedRootSource::LocalMergedWithProfile
        } else {
            MigratedRootSource::ProfileOnly
        },
        remove_show_button_key: result_show_button_is_bool,
        restore_show_button: profile_show_button,
    }
}

/// مقابل `brave_vpn::Hostname` في `brave_vpn_data_types.h`
/// (عيب-14) بحقوله الخمسة وترتيبها وأنواعها. لا افتراضيات في
/// الأصل (struct تجميعي بلا مهيّئات)، فلا `Default` هنا.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Hostname {
    pub hostname: String,
    pub display_name: String,
    pub is_offline: bool,
    pub capacity_score: i32,
    pub smart_routing_enabled: bool,
}

/// يقابل `ClearSubscriberCredential`: اسم الـpref الذي يُمسح من
/// local state (`ClearPref` عند حد الربط).
pub const CLEAR_SUBSCRIBER_CREDENTIAL_PREF: &str = prefs::SUBSCRIBER_CREDENTIAL;

#[cfg(test)]
mod tests {
    use super::*;

    fn names(plan: PrefRegistrations) -> Vec<&'static str> {
        plan.map(|r| r.name).collect()
    }

    fn default_of(mut plan: PrefRegistrations, name: &str) -> Option<PrefDefault> {
        plan.find(|r| r.name == name).map(|r| r.default)
    }

    // يعكس BraveVPNUtilsUnitTest.MigrateAndMerge: قاموسا البروفايل
    // وlocal state موجودان، بلا show_button bool في الناتج.
    #[test]
    fn migrate_and_merge() {
        assert_eq!(
            migrate_vpn_settings(false, true, true, false, true),
            VpnSettingsMigrationPlan::Migrate {
                root_source: MigratedRootSource::LocalMergedWithProfile,
                remove_show_button_key: false,
                restore_show_button: true,
            }
        );
    }

    // يعكس BraveVPNUtilsUnitTest.Migrate: بروفايل فقط وفيه
    // show_button فيُحذف من الناتج ويُستعاد في البروفايل.
    #[test]
    fn migrate() {
        assert_eq!(
            migrate_vpn_settings(false, true, false, true, true),
            VpnSettingsMigrationPlan::Migrate {
                root_source: MigratedRootSource::ProfileOnly,
                remove_show_button_key: true,
                restore_show_button: true,
            }
        );
    }

    // يعكس BraveVPNUtilsUnitTest.NoMigration.
    #[test]
    fn no_migration() {
        assert_eq!(
            migrate_vpn_settings(false, false, true, false, true),
            VpnSettingsMigrationPlan::MarkMigratedOnly
        );
    }

    // يعكس BraveVPNUtilsUnitTest.AlreadyMigrated: العلم يسبق كل شيء.
    #[test]
    fn already_migrated() {
        assert_eq!(
            migrate_vpn_settings(true, true, true, true, true),
            VpnSettingsMigrationPlan::AlreadyMigrated
        );
    }

    // حدود من السلوك المقروء: show_button غير bool لا يُحذف
    // (FindBool)، وقيمة false تُستعاد كما هي.
    #[test]
    fn migrate_show_button_boundaries() {
        assert_eq!(
            migrate_vpn_settings(false, true, false, false, false),
            VpnSettingsMigrationPlan::Migrate {
                root_source: MigratedRootSource::ProfileOnly,
                remove_show_button_key: false,
                restore_show_button: false,
            }
        );
    }

    // يعكس BraveVPNUtilsUnitTest.SelectedRegionNameMigration.
    #[test]
    fn selected_region_name_migration() {
        assert_eq!(
            default_of(
                local_state_pref_registrations(Platform::Windows, true),
                prefs::REGION_LIST_VERSION
            ),
            Some(PrefDefault::Integer(1))
        );
        let plan = migrate_local_state_prefs(Platform::Windows, 1, "au-au");
        assert_eq!(plan.set_selected_region_v2, Some("ocn-aus"));
        assert!(plan.set_region_list_version_2);
        assert!(plan.clear_deprecated_region_prefs);
    }

    // يعكس BraveVPNUtilsUnitTest.InvalidSelectedRegionNameMigration:
    // الاسم المجهول لا يكتب v2 لكن الإصدار يصير 2.
    #[test]
    fn invalid_selected_region_name_migration() {
        let plan = migrate_local_state_prefs(Platform::Windows, 1, "invalid");
        assert_eq!(plan.set_selected_region_v2, None);
        assert!(plan.set_region_list_version_2);
    }

    // حدود الترحيل: اسم فارغ، إصدار غير 1، وAndroid بلا أي عملية.
    #[test]
    fn local_state_migration_boundaries() {
        let empty = migrate_local_state_prefs(Platform::MacOs, 1, "");
        assert_eq!(empty.set_selected_region_v2, None);
        assert!(empty.set_region_list_version_2);
        assert!(empty.clear_deprecated_region_prefs);

        for version in [0, 2, 3, -1] {
            let plan = migrate_local_state_prefs(Platform::Linux, version, "au-au");
            assert_eq!(plan.set_selected_region_v2, None);
            assert!(!plan.set_region_list_version_2);
            // مسح المهجور خارج شرط الإصدار في الأصل.
            assert!(plan.clear_deprecated_region_prefs);
        }

        assert_eq!(
            migrate_local_state_prefs(Platform::Android, 1, "au-au"),
            LocalStateMigrationPlan {
                set_selected_region_v2: None,
                set_region_list_version_2: false,
                clear_deprecated_region_prefs: false,
            }
        );
    }

    // الخريطة كلها حرفيًا، ومقارنة صارمة (حالة الأحرف والمسافات).
    #[test]
    fn v1_to_v2_map_exact() {
        assert_eq!(V1_TO_V2_REGION_MAP.len(), 33);
        for (from, to) in V1_TO_V2_REGION_MAP {
            assert_eq!(v2_region_name(from), Some(*to));
        }
        assert_eq!(v2_region_name("us-east"), Some("na-usa"));
        assert_eq!(v2_region_name("eu-ir"), Some("eu-ie"));
        assert_eq!(v2_region_name("AU-AU"), None);
        assert_eq!(v2_region_name("au-au "), None);
        assert_eq!(v2_region_name(""), None);
    }

    // يعكس BraveVPNUtilsUnitTest.VPNPaymentsEnv.
    #[test]
    fn vpn_payments_env() {
        assert_eq!(payments_env(env::PRODUCTION), "production");
        assert_eq!(payments_env(env::STAGING), "staging");
        assert_eq!(payments_env(env::DEVELOPMENT), "development");
    }

    // يعكس BraveVPNUtilsUnitTest.IsBraveVPNEnabled: featureان
    // مفعّلان، وسياسة false تسمح وtrue تمنع.
    #[test]
    fn is_brave_vpn_enabled() {
        let features = VpnFeatures::defaults(Platform::Windows);
        assert!(is_feature_enabled(features));
        assert!(is_enabled(Platform::Windows, features, true, true, false));
        assert!(!is_enabled(Platform::Windows, features, true, true, true));
    }

    // حدود السياسة: غياب الـpref أو عدم إدارته (خارج mac) لا يمنع،
    // وعلى mac تُتخطى الإدارة كما في تعليق الأصل.
    #[test]
    fn disabled_by_policy_boundaries() {
        assert!(!is_disabled_by_policy(Platform::Windows, false, true, true));
        assert!(!is_disabled_by_policy(Platform::Windows, true, false, true));
        assert!(!is_disabled_by_policy(Platform::Windows, true, true, false));
        assert!(is_disabled_by_policy(Platform::MacOs, true, false, true));
        assert!(!is_disabled_by_policy(Platform::MacOs, false, false, true));
        assert!(!is_disabled_by_policy(Platform::MacOs, true, false, false));
    }

    // يعكس BraveVPNUtilsUnitTest.FeatureTest: الافتراضي مفعّل إلا
    // على Linux، وSKUs شرط لازم.
    #[test]
    fn feature_defaults_by_platform() {
        for platform in [
            Platform::Windows,
            Platform::MacOs,
            Platform::Android,
            Platform::Ios,
            Platform::Other,
        ] {
            assert!(is_feature_enabled(VpnFeatures::defaults(platform)));
        }
        assert!(!is_feature_enabled(VpnFeatures::defaults(Platform::Linux)));

        let mut no_skus = VpnFeatures::defaults(Platform::Windows);
        no_skus.skus = false;
        assert!(!is_feature_enabled(no_skus));
        let mut no_vpn = VpnFeatures::defaults(Platform::Windows);
        no_vpn.brave_vpn = false;
        assert!(!is_feature_enabled(no_vpn));
    }

    // وجود الـfeatures المشروطة وافتراضياتها لكل منصة.
    #[test]
    fn platform_gated_feature_presence() {
        let win = VpnFeatures::defaults(Platform::Windows);
        assert_eq!(win.dns_protection, Some(true));
        assert_eq!(win.use_wireguard_service, Some(true));
        assert_eq!(win.enable_wireguard_for_osx, None);
        assert!(!win.experimental_v2);
        assert!(win.link_subscription_android_ui);

        let mac = VpnFeatures::defaults(Platform::MacOs);
        assert_eq!(mac.dns_protection, None);
        assert_eq!(mac.use_wireguard_service, None);
        assert_eq!(mac.enable_wireguard_for_osx, Some(false));
    }

    // يعكس BraveVPNUtilsUnitTest.DefaultPrefsTest.
    #[test]
    fn default_prefs() {
        let mac = local_state_pref_registrations(Platform::MacOs, true);
        assert_eq!(
            default_of(mac, prefs::ON_DEMAND_ENABLED),
            Some(PrefDefault::Bool(false))
        );
        let win = local_state_pref_registrations(Platform::Windows, true);
        assert_eq!(
            default_of(win, prefs::SMART_PROXY_ROUTING_ENABLED),
            Some(PrefDefault::Bool(true))
        );
        assert_eq!(
            default_of(win, prefs::WIREGUARD_ALLOW_LAN_TRAFFIC),
            Some(PrefDefault::Bool(true))
        );
    }

    // يعكس BraveVPNUtilsUnitTest.IsBraveVPNWireguardEnabledMac
    // بتركيباته الأربع.
    #[test]
    fn wireguard_enabled_mac() {
        let features = VpnFeatures::defaults(Platform::MacOs);
        // feature OSX معطّل: pref معطّل ثم مفعّل، وكلاهما false.
        assert!(!is_wireguard_enabled(
            Platform::MacOs,
            features,
            true,
            false,
            false
        ));
        assert!(!is_wireguard_enabled(
            Platform::MacOs,
            features,
            true,
            true,
            false
        ));
        // feature OSX مفعّل: pref معطّل false ومفعّل true.
        assert!(!is_wireguard_enabled(
            Platform::MacOs,
            features,
            true,
            false,
            true
        ));
        assert!(is_wireguard_enabled(
            Platform::MacOs,
            features,
            true,
            true,
            true
        ));
    }

    // حدود WireGuard: غياب علم البناء أو الـfeature يسبق الـpref،
    // وخارج mac لا يدخل feature الـOSX.
    #[test]
    fn wireguard_enabled_boundaries() {
        let win = VpnFeatures::defaults(Platform::Windows);
        assert!(is_wireguard_enabled(
            Platform::Windows,
            win,
            true,
            true,
            false
        ));
        assert!(!is_wireguard_enabled(
            Platform::Windows,
            win,
            false,
            true,
            true
        ));
        let mut off = win;
        off.brave_vpn = false;
        assert!(!is_wireguard_enabled(
            Platform::Windows,
            off,
            true,
            true,
            true
        ));
    }

    // EnableWireguardIfPossible: الكتابة فقط عند وجود pref افتراضي.
    #[test]
    fn enable_wireguard_if_possible_cases() {
        assert_eq!(enable_wireguard_if_possible(true, true, true), Some(true));
        assert_eq!(enable_wireguard_if_possible(true, true, false), Some(false));
        assert_eq!(enable_wireguard_if_possible(true, false, true), None);
        assert_eq!(enable_wireguard_if_possible(false, true, true), None);
    }

    // خطط التسجيل: الترتيب والشروط لكل منصة.
    #[test]
    fn registration_plans_order_and_gates() {
        let win = names(local_state_pref_registrations(Platform::Windows, true));
        assert_eq!(win.len(), 20);
        assert_eq!(win[0], prefs::FIRST_USE_TIME);
        assert_eq!(win[4], prefs::REGION_LIST_VERSION);
        assert!(!win.contains(&prefs::ON_DEMAND_ENABLED));

        let android = names(local_state_pref_registrations(Platform::Android, false));
        assert_eq!(android.len(), 14);
        assert!(!android.contains(&prefs::REGION_LIST_VERSION));
        assert!(!android.contains(&prefs::WIREGUARD_ENABLED));

        let mac = names(local_state_pref_registrations(Platform::MacOs, true));
        assert_eq!(mac.len(), 21);
        assert!(mac.contains(&prefs::ON_DEMAND_ENABLED));

        assert_eq!(
            names(profile_pref_registrations(Platform::Windows)),
            vec![
                prefs::MANAGED_DISABLED,
                prefs::ROOT,
                prefs::SHOW_BUTTON,
                prefs::SHOW_NOTIFICATION_DIALOG,
                prefs::WIREGUARD_FALLBACK_DIALOG,
            ]
        );
        assert_eq!(
            names(profile_pref_registrations(Platform::Android)),
            vec![
                prefs::MANAGED_DISABLED,
                prefs::ROOT,
                prefs::SHOW_BUTTON,
                prefs::PURCHASE_TOKEN_ANDROID,
                prefs::PACKAGE_ANDROID,
                prefs::PRODUCT_ID_ANDROID,
            ]
        );
        assert_eq!(profile_pref_registrations(Platform::Linux).count(), 3);
        assert_eq!(migration_pref_registrations(Platform::Windows).count(), 2);
        assert_eq!(migration_pref_registrations(Platform::Android).count(), 0);
    }

    // افتراضيات التسجيل الباقية حرفيًا.
    #[test]
    fn registration_defaults_exact() {
        let win = local_state_pref_registrations(Platform::Windows, true);
        assert_eq!(
            default_of(win, prefs::ENVIRONMENT),
            Some(PrefDefault::DefaultEnvironment)
        );
        assert_eq!(
            default_of(win, prefs::LOCAL_STATE_MIGRATED),
            Some(PrefDefault::Bool(false))
        );
        assert_eq!(
            default_of(win, prefs::WIREGUARD_ENABLED),
            Some(PrefDefault::Bool(false))
        );
        assert_eq!(default_of(win, prefs::ROOT), Some(PrefDefault::Dictionary));
        assert_eq!(
            default_of(win, prefs::LAST_CREDENTIAL_EXPIRY),
            Some(PrefDefault::TimeEmpty)
        );
        assert_eq!(
            default_of(win, prefs::WIDGET_USAGE_WEEKLY_STORAGE),
            Some(PrefDefault::List)
        );
        assert_eq!(
            default_of(win, prefs::SELECTED_REGION),
            Some(PrefDefault::String(""))
        );
        assert_eq!(
            default_of(
                profile_pref_registrations(Platform::Windows),
                prefs::SHOW_BUTTON
            ),
            Some(PrefDefault::Bool(true))
        );
        assert_eq!(default_environment(true), "production");
        assert_eq!(default_environment(false), "development");
    }

    // أعلام البناء الافتراضية لكل منصة، وبوابة Brave Origin.
    #[test]
    fn build_flag_defaults() {
        let win = default_build_flags(Platform::Windows, false);
        assert!(win.v1 && win.v2 && win.vpn && win.panel && win.wireguard && win.v2_apps);
        assert!(!win.v2_bundling);

        let linux = default_build_flags(Platform::Linux, false);
        assert!(!linux.v1 && !linux.v2 && !linux.vpn && !linux.panel);
        assert!(!linux.wireguard && !linux.v2_apps);

        let android = default_build_flags(Platform::Android, false);
        assert!(android.vpn && !android.panel && !android.wireguard && !android.v2_apps);

        let origin = default_build_flags(Platform::Windows, true);
        assert!(!origin.v1 && !origin.v2 && !origin.vpn && !origin.wireguard);
    }

    // اسم الإدخال لكل قناة وفرع default.
    #[test]
    fn entry_names() {
        assert_eq!(entry_name(Channel::Unknown), "BraveVPNDevelopment");
        assert_eq!(entry_name(Channel::Canary), "BraveVPNNightly");
        assert_eq!(entry_name(Channel::Dev), "BraveVPNDev");
        assert_eq!(entry_name(Channel::Beta), "BraveVPNBeta");
        assert_eq!(entry_name(Channel::Stable), "BraveVPN");
        assert_eq!(entry_name(Channel::Other), "BraveVPN");
    }

    // رابط الإدارة حسب البيئة بمقارنة صارمة؛ المجهول NOTREACHED.
    #[test]
    fn manage_url_by_env() {
        assert_eq!(
            manage_url("production"),
            "https://account.brave.com/account/"
        );
        assert_eq!(
            manage_url("staging"),
            "https://account.bravesoftware.com/account/"
        );
        assert_eq!(
            manage_url("development"),
            "https://account.brave.software/account/"
        );
    }

    // عيب-02/بند 19: بيئة مجهولة = NOTREACHED الأصل، إيقاف فوري.
    #[test]
    #[should_panic(expected = "All env handled above.")]
    fn manage_url_unknown_env_not_reached() {
        let _ = manage_url("Production");
    }

    // قرار رابط الإدارة لكل نوع، وفحص الصلاحية يسبق الفروع،
    // وSUPPORT يقع في NOTREACHED كما في الأصل.
    #[test]
    fn manage_url_for_ui_types() {
        assert_eq!(
            manage_url_for_ui_type(ManageUrlType::Checkout, true),
            ManageUrlDecision::ReplaceQuery("intent=checkout&product=vpn")
        );
        assert_eq!(
            manage_url_for_ui_type(ManageUrlType::Recover, true),
            ManageUrlDecision::ReplaceQuery("intent=recover&product=vpn")
        );
        assert_eq!(
            manage_url_for_ui_type(ManageUrlType::Privacy, true),
            ManageUrlDecision::Fixed("https://brave.com/privacy/browser/#vpn")
        );
        assert_eq!(
            manage_url_for_ui_type(ManageUrlType::About, true),
            ManageUrlDecision::Fixed("https://brave.com/firewall-vpn/")
        );
        assert_eq!(
            manage_url_for_ui_type(ManageUrlType::Manage, true),
            ManageUrlDecision::ManageUrl
        );
        assert_eq!(
            manage_url_for_ui_type(ManageUrlType::AboutSmartProxy, true),
            ManageUrlDecision::Fixed(
                "https://support.brave.app/hc/en-us/articles/32105253704333-What-is-Smart-Proxy-Routing"
            )
        );
    }

    // عيب-02/بند 19: SUPPORT يقع في default = NOTREACHED الأصل.
    #[test]
    #[should_panic(expected = "NOTREACHED")]
    fn manage_url_for_ui_support_not_reached() {
        let _ = manage_url_for_ui_type(ManageUrlType::Support, true);
    }

    // عيب-02/بند 19: رابط غير صالح = CHECK الأصل قبل أي فرع،
    // حتى لنوع كان سيقع في NOTREACHED.
    #[test]
    #[should_panic(expected = "CHECK failed")]
    fn manage_url_for_ui_invalid_url_check() {
        let _ = manage_url_for_ui_type(ManageUrlType::Support, false);
    }

    // الثوابت وأسماء prefs حرفيًا (عينة حارسة لكل مجموعة).
    #[test]
    fn constants_and_pref_names_exact() {
        assert_eq!(constants::FEEDBACK_URL, "https://support.brave.app/");
        assert_eq!(constants::P3A_INTERVAL_HOURS, 24);
        assert_eq!(constants::TOKEN_NO_LONGER_VALID, "Token No Longer Valid");
        assert_eq!(
            constants::v1_endpoints::VPN_HOST,
            "connect-api.guardianapp.com"
        );
        assert_eq!(constants::v1_endpoints::CREDENTIAL, "api/v1.3/device/");
        assert_eq!(
            prefs::MANAGED_DISABLED,
            "brave.brave_vpn.disabled_by_policy"
        );
        assert_eq!(prefs::ROOT, "brave.brave_vpn");
        assert_eq!(
            prefs::SELECTED_REGION_V2,
            "brave.brave_vpn.selected_region_name_v2"
        );
        assert_eq!(prefs::REGION_LIST_DEPRECATED, "brave.brave_vpn.region_list");
        assert_eq!(
            CLEAR_SUBSCRIBER_CREDENTIAL_PREF,
            "brave.brave_vpn.subscriber_credential"
        );
    }

    // عيب-13: ترتيب إعلان الثوابت كما الملف: v1 قبل P3A والمفاتيح.
    // (يُثبَّت هنا بوجود القيم؛ الترتيب نفسه في موضع الإعلان أعلاه.)
    #[test]
    fn feature_names_and_manage_url_type_values() {
        assert_eq!(feature_names::BRAVE_VPN, "BraveVPN");
        assert_eq!(
            feature_names::BRAVE_VPN_EXPERIMENTAL_V2,
            "BraveVPNExperimentalV2"
        );
        assert_eq!(
            feature_names::BRAVE_VPN_LINK_SUBSCRIPTION_ANDROID_UI,
            "BraveVPNLinkSubscriptionAndroidUI"
        );
        assert_eq!(
            feature_names::BRAVE_VPN_DNS_PROTECTION,
            "BraveVPNDnsProtection"
        );
        assert_eq!(
            feature_names::BRAVE_VPN_USE_WIREGUARD_SERVICE,
            "BraveVPNUseWireguardService"
        );
        assert_eq!(
            feature_names::BRAVE_VPN_ENABLE_WIREGUARD_FOR_OSX,
            "BraveVPNEnableWireguardForOSX"
        );
        assert_eq!(feature_names::SKUS_FEATURE, "SkusFeature");
        assert_eq!(ManageUrlType::Checkout as i32, 0);
        assert_eq!(ManageUrlType::Support as i32, 5);
        assert_eq!(ManageUrlType::AboutSmartProxy as i32, 6);
    }

    // عيب-14: تجاوزات declare_args المستقلة.
    #[test]
    fn build_flag_overrides_are_independent() {
        // v1 معطّل وحده: vpn يبقى بـv2 واللوحة/WireGuard يتبعانه.
        let flags = build_flags(
            Platform::Windows,
            false,
            BuildFlagOverrides {
                v1: Some(false),
                ..BuildFlagOverrides::NONE
            },
        );
        assert!(!flags.v1 && flags.v2 && flags.vpn && flags.panel && flags.wireguard);
        // v1 وv2 معطّلان: vpn واللوحة وWireGuard وتطبيقات v2 تسقط.
        let flags = build_flags(
            Platform::Windows,
            false,
            BuildFlagOverrides {
                v1: Some(false),
                v2: Some(false),
                ..BuildFlagOverrides::NONE
            },
        );
        assert!(!flags.vpn && !flags.panel && !flags.wireguard && !flags.v2_apps);
        // تجاوز اللوحة وحدها يعمل حتى بلا vpn، كما declare_args.
        let flags = build_flags(
            Platform::Linux,
            false,
            BuildFlagOverrides {
                panel: Some(true),
                wireguard: Some(true),
                ..BuildFlagOverrides::NONE
            },
        );
        assert!(!flags.vpn && flags.panel && flags.wireguard);
        // بلا تجاوزات = الافتراضيات.
        assert_eq!(
            build_flags(Platform::MacOs, false, BuildFlagOverrides::NONE),
            default_build_flags(Platform::MacOs, false)
        );
    }

    // عيب-14: افتراضيات P3A الأربعة وHostname.
    #[test]
    fn p3a_defaults_and_hostname() {
        let win = local_state_pref_registrations(Platform::Windows, true);
        assert_eq!(
            default_of(win, prefs::FIRST_USE_TIME),
            Some(PrefDefault::TimeEmpty)
        );
        assert_eq!(
            default_of(win, prefs::LAST_USE_TIME),
            Some(PrefDefault::TimeEmpty)
        );
        assert_eq!(
            default_of(win, prefs::USED_SECOND_DAY),
            Some(PrefDefault::Bool(false))
        );
        assert_eq!(
            default_of(win, prefs::DAYS_IN_MONTH_USED),
            Some(PrefDefault::List)
        );
        let host = Hostname {
            hostname: "h".to_owned(),
            display_name: "d".to_owned(),
            is_offline: false,
            capacity_score: 7,
            smart_routing_enabled: true,
        };
        assert_eq!(host.capacity_score, 7);
        assert!(host.smart_routing_enabled);
    }
}
