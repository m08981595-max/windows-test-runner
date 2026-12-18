//! قرارات Shields لكل موقع — ترجمة وفية إلى Rust من brave-core
//! (MPL 2.0)، commit `94b90e57081f23ad4fed2e803cd5f06a5708a85b`
//! (1.104.1)، الملفات:
//! - `components/brave_shields/core/browser/brave_shields_utils.h/.cc`
//!   (المنطق الأساسي: أنماط المضيف، مستويات الحجب، الاستثناءات)
//! - `components/content_settings/core/common/content_settings_util.cc`
//!   (`CreateHostPattern` و`CreateShieldsCookiesPatterns`)
//! - `components/brave_shields/core/common/shields_settings.mojom`
//!   (قيم `FarblingLevel`)
//! - `components/brave_shields/core/common/features.cc` (الافتراضيات
//!   الموثقة للـfeatures المستعملة هنا)
//! - `components/constants/url_constants.h` (`kChromeExtensionScheme`)
//!
//! الاختبارات في أسفل الملف تعكس حالات
//! `components/brave_shields/core/test/brave_shields_utils_unittest.cc`
//! الأصلية حالة بحالة حيثما كان المنطق نقيًا، وتضيف حدودًا.
//!
//! ## حد الترجمة (صريح لا صامت)
//! الأصل يعمل فوق `HostContentSettingsMap` و`GURL` و`PrefService`
//! من طبقة Chromium. هنا تُترجم طبقة القرار النقية فوقها: المدخلات
//! هي أجزاء URL محللة مسبقًا (`SiteUrl`) وقيمة `ContentSetting`
//! المحسومة من الخريطة، ومخرجات الـsetters «خطط كتابة»
//! (`WritePlan`) تصف بالضبط ما كان الأصل سيكتبه في الخريطة
//! والـprefs، بلا تنفيذ الكتابة نفسها. تخزين الخريطة وتحليل URL
//! وترتيب أولوية القواعد ومطابقة `ContentSettingsPattern` الكاملة
//! تنتمي لطبقة Chromium ولم تُترجم بعد (SPEC-AR.md بند 5)؛ النمط
//! هنا هو الجزء الذي يبنيه Shields نفسه: scheme مضيفًا أو wildcard،
//! ومضيفًا دقيقًا أو `[*.]domain`، ومسار/port wildcard دائمًا.
//! تسجيل P3A نفسه (وحدة `brave_shields_p3a`) لم يُترجم بعد،
//! لكن الخطة تحمل أفعال التسجيل مرتبة داخل تسلسل العمليات
//! بوسائطها كما في الأصل (قبل الكتابة في الكوكيز وبعدها في
//! غيرها، والتسجيلات التفصيلية للتصفية التجميلية والبصمة
//! وHTTPS) — مراجعة مستقلة 2026-12-17، عيب-04. وأفعال
//! `LogError`/`DumpWithoutCrashing` تمثل تشخيص الأصل في
//! مواضعها بترتيبها (عيب-07 جزئيًا)؛ تنفيذ التسجيل والlogging
//! نفسهما عند حد الربط.
//!
//! ## قرارات الأداء
//! - صفر تخصيص ذاكرة في كل المسارات: شرائح مقترضة، خطط كتابة
//!   بمصفوفات ثابتة الحجم على الـstack، و`ControlTypeToString`
//!   يرجع `&'static str` بدل `std::string` المخصصة في الأصل.
//! - كل الأنواع `Copy`؛ المطابقة مقارنة شرائح مباشرة بلا بناء
//!   نمط نصي (`*://host/*`) كما يفعل الأصل عند كل استدعاء.

// Copyright (c) 2020 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

use crate::{
    ControlType, CosmeticFilteringSetting, ShieldsContentType, ShieldsSetting, StoredSetting,
};

/// يقابل `ContentSetting` في طبقة Chromium
/// (`components/content_settings/core/common/content_settings.h`).
/// القيم الرقمية تنتمي لطبقة Chromium ولم تُدَّعَ هنا؛ Shields
/// يستعمل هذه القيم الأربع فقط رمزيًا في كل السورس المترجم.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ContentSetting {
    Default,
    Allow,
    Block,
    Ask,
}

/// يقابل `kChromeExtensionScheme` في `components/constants/url_constants.h`.
pub const CHROME_EXTENSION_SCHEME: &str = "chrome-extension";

/// حالة صلاحية URL كما يميزها الأصل عبر `GURL::is_empty` و`is_valid`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum UrlValidity {
    /// يقابل `GURL()` الفارغ تمامًا.
    Empty,
    Valid,
    /// غير فارغ لكن غير صالح.
    Invalid,
}

/// أجزاء URL محللة مسبقًا: ما يقرأه منطق Shields من `GURL` فعلًا
/// (`SchemeIsHTTPOrHTTPS` و`host()` و`is_empty` و`is_valid`).
/// تحليل URL وتطبيعه (حروف صغيرة للمضيف والـscheme) عمل طبقة
/// Chromium؛ المستدعي يمرر القيم القانونية كما يعطيها `GURL`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SiteUrl<'a> {
    pub scheme: &'a str,
    pub host: &'a str,
    pub validity: UrlValidity,
}

impl<'a> SiteUrl<'a> {
    pub const fn empty() -> Self {
        Self {
            scheme: "",
            host: "",
            validity: UrlValidity::Empty,
        }
    }

    pub const fn valid(scheme: &'a str, host: &'a str) -> Self {
        Self {
            scheme,
            host,
            validity: UrlValidity::Valid,
        }
    }

    pub const fn invalid(scheme: &'a str, host: &'a str) -> Self {
        Self {
            scheme,
            host,
            validity: UrlValidity::Invalid,
        }
    }

    pub const fn is_empty(self) -> bool {
        matches!(self.validity, UrlValidity::Empty)
    }

    pub const fn is_valid(self) -> bool {
        matches!(self.validity, UrlValidity::Valid)
    }

    /// يقابل `GURL::SchemeIsHTTPOrHTTPS`.
    pub const fn scheme_is_http_or_https(self) -> bool {
        matches!(self.scheme.as_bytes(), b"http" | b"https")
    }

    /// يقابل `GURL::SchemeIs`.
    pub fn scheme_is(self, scheme: &str) -> bool {
        self.scheme == scheme
    }
}

/// جزء المضيف من نمط `ContentSettingsPattern` بالقدر الذي يبنيه
/// Shields: wildcard، مضيف دقيق، أو `[*.]domain`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HostPattern<'a> {
    Wildcard,
    Host(&'a str),
    /// يقابل `[*.]domain`: يطابق النطاق نفسه وأي نطاق فرعي منه.
    DomainWildcard(&'a str),
    Invalid,
}

impl<'a> HostPattern<'a> {
    pub const fn is_valid(self) -> bool {
        // مضيف/نطاق فارغ نمط غير صالح كما في
        // `ContentSettingsPattern::FromString("*:///*")` و
        // `"*://[*.]/*"`؛ بناؤه ممكن بنيويًا في enum Rust
        // فيُرفض هنا وفي المطابقة (عيب-03، مراجعة مستقلة).
        match self {
            Self::Wildcard => true,
            Self::Host(host) | Self::DomainWildcard(host) => !host.is_empty(),
            Self::Invalid => false,
        }
    }

    /// يقابل `ContentSettingsPattern::MatchesAllHosts`.
    pub const fn matches_all_hosts(self) -> bool {
        matches!(self, Self::Wildcard)
    }

    /// المضيف النصي إن وجد (بلا `[*.]` للنطاق).
    pub const fn host(self) -> Option<&'a str> {
        match self {
            Self::Host(host) | Self::DomainWildcard(host) => Some(host),
            Self::Wildcard | Self::Invalid => None,
        }
    }

    /// مطابقة مضيف قانوني (كما يعطيه `GURL::host()`).
    pub fn matches_host(self, host: &str) -> bool {
        match self {
            Self::Wildcard => true,
            Self::Host(pattern_host) => !pattern_host.is_empty() && pattern_host == host,
            Self::DomainWildcard(domain) => {
                !domain.is_empty()
                    && (host == domain
                        || (host.len() > domain.len()
                            && host.ends_with(domain)
                            && host.as_bytes()[host.len() - domain.len() - 1] == b'.'))
            }
            Self::Invalid => false,
        }
    }
}

/// نمط محتوى بالقدر الذي يستعمله Shields: scheme دقيق أو wildcard
/// (سلسلة فارغة، لأن scheme فارغًا ليس scheme صالحًا في نمط)،
/// ومضيف كما في `HostPattern`، ومسار/port wildcard دائمًا
/// (كل الأنماط المبنية هنا تنتهي بـ`/*` وبلا port).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ContentPattern<'a> {
    pub scheme: &'a str,
    pub host: HostPattern<'a>,
}

impl<'a> ContentPattern<'a> {
    /// يقابل `ContentSettingsPattern::Wildcard()` (`*`).
    pub const WILDCARD: Self = Self {
        scheme: "",
        host: HostPattern::Wildcard,
    };

    pub const fn is_valid(self) -> bool {
        // scheme فارغ أو `*` يعني wildcard في هذا التمثيل؛ غير
        // ذلك يجب أن يكون scheme قانونيًا كما يعطيه `GURL`
        // (حرف صغير أول ثم حروف صغيرة/أرقام/`+`/`-`/`.`).
        // scheme بأحرف كبيرة أو رموز غريبة لا ينتجه الأصل
        // (التطبيع في طبقة Chromium) فيُعد غير صالح هنا بدل
        // مطابقته حرفيًا بصمت (عيب-03، مراجعة مستقلة).
        let bytes = self.scheme.as_bytes();
        let mut scheme_valid = bytes.is_empty() || (bytes.len() == 1 && bytes[0] == b'*');
        if !scheme_valid && bytes[0].is_ascii_lowercase() {
            scheme_valid = true;
            let mut i = 1;
            while i < bytes.len() {
                let b = bytes[i];
                if !(b.is_ascii_lowercase()
                    || b.is_ascii_digit()
                    || b == b'+'
                    || b == b'-'
                    || b == b'.')
                {
                    scheme_valid = false;
                    break;
                }
                i += 1;
            }
        }
        scheme_valid && self.host.is_valid()
    }

    pub const fn matches_all_hosts(self) -> bool {
        self.host.matches_all_hosts()
    }

    /// يقابل `ContentSettingsPattern::Matches` لهذا الجزء من الأنماط:
    /// المسار والـport لا يدخلان المطابقة أصلًا في أنماط Shields.
    pub fn matches(self, url: SiteUrl<'_>) -> bool {
        if !self.is_valid() {
            return false;
        }
        let scheme_matches =
            self.scheme.is_empty() || self.scheme == "*" || self.scheme == url.scheme;
        scheme_matches && self.host.matches_host(url.host)
    }
}

/// يقابل `ContentSettingsPattern::ToString` للأنماط التي
/// يبنيها Shields (scheme/port/مسار wildcard): مضيف دقيق
/// يعطي المضيف وحده كما يؤكد اختبار الأصل
/// (`brianbondy.com`)، و`[*.]domain` للنطاق، و`*` للـwildcard
/// الكامل. scheme دقيق يظهر كما في `https://balanced`.
/// نمط غير صالح يعطي سلسلة فارغة. قدرة أصلية لا تُختصر
/// بحجة التخصيص (SPEC بند 18، مراجعة مستقلة). تُعرَض عبر
/// `Display` اصطلاح Rust، و`.to_string()` يعمل كما في الأصل.
impl core::fmt::Display for ContentPattern<'_> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        if !self.is_valid() {
            return Ok(());
        }
        let host_part = match self.host {
            HostPattern::Wildcard => "*",
            HostPattern::Host(host) => host,
            HostPattern::DomainWildcard(domain) => {
                if self.scheme.is_empty() || self.scheme == "*" {
                    return write!(f, "[*.]{domain}");
                }
                return write!(f, "{}://[*.]{domain}", self.scheme);
            }
            HostPattern::Invalid => return Ok(()),
        };
        if self.scheme.is_empty() || self.scheme == "*" {
            f.write_str(host_part)
        } else {
            write!(f, "{}://{}", self.scheme, host_part)
        }
    }
}

/// يقابل `GetPatternFromURL` في `brave_shields_utils.cc`، أي
/// `content_settings::CreateHostPattern`: URL فارغ يعطي wildcard،
/// وغيره يعطي `*://host/*` — scheme وport ومسار wildcard، ومضيف
/// دقيق لا يطابق النطاقات الفرعية. مضيف `*` يعطي نمطًا يطابق كل
/// المضيفين كما في `ContentSettingsPattern::FromString("*://*/*")`،
/// ومضيف فارغ في URL غير فارغ يعطي نمطًا غير صالح
/// (`FromString("*:///*")`).
pub fn pattern_from_url<'a>(url: SiteUrl<'a>) -> ContentPattern<'a> {
    // يقابل `DCHECK(url.is_empty() ? spec == "" : url.is_valid())`
    // في `CreateHostPattern`: فارغ يعني spec فارغًا تمامًا
    // (بلا scheme/host)، وغير الفارغ يجب أن يكون صالحًا.
    // في release يسقط الـDCHECK ويكمل الأصل بـ`url.host()`
    // كما هنا (عيب-03، مراجعة مستقلة).
    debug_assert!(
        if url.is_empty() {
            url.scheme.is_empty() && url.host.is_empty()
        } else {
            url.is_valid()
        },
        "CreateHostPattern requires empty spec or valid URL"
    );
    if url.is_empty() {
        return ContentPattern::WILDCARD;
    }
    let host = match url.host {
        "" => HostPattern::Invalid,
        "*" => HostPattern::Wildcard,
        host => HostPattern::Host(host),
    };
    ContentPattern { scheme: "", host }
}

/// يقابل `content_settings::ShieldsCookiesPatterns`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShieldsCookiesPatterns<'a> {
    pub host_pattern: ContentPattern<'a>,
    pub domain_pattern: ContentPattern<'a>,
}

/// يقابل `content_settings::CreateShieldsCookiesPatterns`:
/// `host_pattern` هو `*://host/*` و`domain_pattern` هو
/// `*://[*.]registrable_domain/*`. النطاق المسجل (eTLD+1) يحسبه
/// الأصل بقائمة اللواحق العامة في طبقة net؛ هنا يمرره المستدعي،
/// و`None`/فارغ يقابل حالة عنوان IP في الأصل (النطاق الفارغ) فيرجع
/// نمط المضيف نفسه. مضيف فارغ يجعل النمطين متطابقين كما في الأصل.
pub fn shields_cookies_patterns<'a>(
    url: SiteUrl<'a>,
    registrable_domain: Option<&'a str>,
) -> ShieldsCookiesPatterns<'a> {
    let host_pattern = pattern_from_url(url);
    if host_pattern.host.host().is_none() {
        return ShieldsCookiesPatterns {
            host_pattern,
            domain_pattern: host_pattern,
        };
    }
    let domain_pattern = match registrable_domain {
        Some(domain) if !domain.is_empty() => ContentPattern {
            scheme: "",
            host: HostPattern::DomainWildcard(domain),
        },
        _ => host_pattern,
    };
    ShieldsCookiesPatterns {
        host_pattern,
        domain_pattern,
    }
}

/// يقابل `ControlTypeToString`. الأصل يبني `std::string`؛ هنا
/// `&'static str` بلا تخصيص. القيمة غير الصالحة في الأصل
/// `NOTREACHED`، وهي غير قابلة للتمثيل في enum Rust.
pub const fn control_type_to_string(control_type: ControlType) -> &'static str {
    match control_type {
        ControlType::Allow => "allow",
        ControlType::Block => "block",
        ControlType::BlockThirdParty => "block_third_party",
        ControlType::Default => "default",
    }
}

/// يقابل `ControlTypeFromString` (`brave_shields_utils.cc:171`).
/// أي سلسلة أخرى في الأصل `NOTREACHED()` إيقاف فوري، ويُحفظ هنا
/// كما هو بقرار عبد الله (SPEC بند 19، عيب-02) — لا قيمة آمنة
/// بديلة. الفرع مستحيل في الاستعمال الأصلي لأن المستدعين يمررون
/// فقط السلاسل الأربع التي تنتجها `ControlTypeToString`/واجهة
/// الإعدادات؛ وصول غيرها يعني كسر عقد داخلي لا خطأ تشغيل عاديًا،
/// فلا يُوسَّع الإيقاف لأخطاء التشغيل العادية.
pub fn control_type_from_string(string: &str) -> ControlType {
    match string {
        "allow" => ControlType::Allow,
        "block" => ControlType::Block,
        "block_third_party" => ControlType::BlockThirdParty,
        "default" => ControlType::Default,
        _ => unreachable!("NOTREACHED: ControlTypeFromString unknown string"),
    }
}

/// يقابل `GetDefaultBlockFromControlType` في الـanonymous namespace:
/// `Default` يبقى `Default`، و`Allow` يبقى `Allow`، وكل ما عداهما
/// (`Block` و`BlockThirdParty`) يصير `Block`.
pub const fn default_block_from_control_type(control_type: ControlType) -> ContentSetting {
    match control_type {
        ControlType::Default => ContentSetting::Default,
        ControlType::Allow => ContentSetting::Allow,
        ControlType::Block | ControlType::BlockThirdParty => ContentSetting::Block,
    }
}

/// هدف كتابة في خطة: نوع محتوى Shields، أو أنواع Chromium التي
/// يكتبها Shields مباشرة. أسماء أنواع webcompat تمرر كما هي
/// (`BRAVE_WEBCOMPAT_*`) لأن تعدادها في طبقة Chromium.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SettingTarget {
    Shields(ShieldsContentType),
    /// يقابل `ContentSettingsType::COOKIES`.
    Cookies,
    /// يقابل `ContentSettingsType::HTTP_ALLOWED`.
    HttpAllowed,
    /// يقابل نوع `ContentSettingsType::BRAVE_WEBCOMPAT_*` باسمه.
    Webcompat(&'static str),
}

/// يقابل `content_settings::CookieControlsMode` رمزيًا؛ قيمه الرقمية
/// في طبقة Chromium.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CookieControlsMode {
    Off,
    BlockThirdParty,
}

/// عملية كتابة واحدة كان الأصل سيجريها على الخريطة أو الـprefs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingAction<'a> {
    /// يقابل `SetContentSettingCustomScope`.
    SetContentSetting {
        target: SettingTarget,
        primary: ContentPattern<'a>,
        secondary: ContentPattern<'a>,
        setting: ContentSetting,
    },
    /// يقابل `SetWebsiteSettingCustomScope`؛ `None` يقابل
    /// `base::Value()` الفارغة (مسح القيمة).
    SetWebsiteSetting {
        target: SettingTarget,
        primary: ContentPattern<'a>,
        secondary: ContentPattern<'a>,
        value: Option<StoredSetting>,
    },
    /// يقابل `SetDefaultContentSetting`.
    SetDefaultContentSetting {
        target: SettingTarget,
        setting: ContentSetting,
    },
    /// يقابل `ClearSettingsForOneType`.
    ClearSettingsForOneType { target: SettingTarget },
    /// يقابل `SetWebsiteSettingDefaultScope` بقيمة فارغة على
    /// `https://host` (مسح إدخال HTTP_ALLOWED الاحتياطي).
    ClearHttpsWebsiteSetting {
        target: SettingTarget,
        host: &'a str,
    },
    /// يقابل كتابة pref `kCookieControlsMode`.
    SetCookieControlsMode(CookieControlsMode),
    /// يقابل كتابة pref boolean بمفتاحه الحرفي
    /// (`PrefService::SetBoolean`).
    SetBooleanPref { key: &'static str, value: bool },
    /// يقابل `MaybeRecordShieldsUsageP3A(usage, local_state)`
    /// في موضعه من تسلسل الأصل بالضبط (عيب-04). تنفيذ
    /// التسجيل في وحدة `brave_shields_p3a` لم يُترجم بعد؛
    /// `local_state` يمرره منفذ الخطة كما يمرره مستدعي الأصل
    /// (وقد يكون غائبًا فيتصرف التسجيل كما في الأصل).
    RecordShieldsUsageP3a(ShieldsIconUsage),
    /// يقابل `RecordShieldsAdsSetting(setting)`.
    RecordShieldsAdsSetting(ControlType),
    /// يقابل `RecordShieldsFingerprintSetting(setting)` بالقيمة
    /// بعد تطبيع `BlockThirdParty` إلى `Default` كما في الأصل.
    RecordShieldsFingerprintSetting(ControlType),
    /// يقابل `RecordShieldsDomainSettingCounts(profile_prefs,
    /// is_fingerprint, global_setting)`.
    RecordShieldsDomainSettingCounts {
        is_fingerprint: bool,
        global_setting: ControlType,
    },
    /// يقابل `RecordShieldsDomainSettingCountsWithChange(
    /// profile_prefs, is_fingerprint, global_setting,
    /// prev_setting, new_setting)`؛ `prev_setting: None`
    /// يقابل مؤشر `nullptr` عند `was_default` في الأصل.
    RecordShieldsDomainSettingCountsWithChange {
        is_fingerprint: bool,
        global_setting: ControlType,
        prev_setting: Option<ControlType>,
        new_setting: ControlType,
    },
    /// يقابل `RecordHTTPSUpgradeSettingP3A(map)`؛ الخريطة
    /// يمررها منفذ الخطة عند حد الربط.
    RecordHttpsUpgradeSettingP3a,
    /// يقابل `LOG(ERROR)` بنصه الحرفي في موضعه من التسلسل
    /// (عيب-07 جزئيًا)؛ طبقة logging نفسها عند حد الربط.
    LogError(&'static str),
    /// يقابل `DLOG(ERROR)` بنصه الحرفي؛ الجزء الديناميكي من
    /// رسالة الأصل (spec الرابط) غير ممثل في `SiteUrl` فيُحمل
    /// البادئ الحرفي فقط ويُوثق النقص في وثيقة المراجعة.
    DLogError(&'static str),
    /// يقابل `base::debug::DumpWithoutCrashing()` في release.
    DumpWithoutCrashing,
}

/// يقابل `ShieldsIconUsage` في `brave_shields_p3a.h` بقيمه
/// وترتيبه (تعداد append-only لhistogram كما يحذر تعليق الأصل).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(i32)]
pub enum ShieldsIconUsage {
    NeverClicked = 0,
    Clicked = 1,
    ShutOffShields = 2,
    ChangedPerSiteShields = 3,
    Size = 4,
}

/// خطة كتابة setter: العمليات — كتابات وتسجيلات P3A وتشخيص —
/// بترتيب الأصل نفسه داخل تسلسل واحد، على الـstack بلا تخصيص
/// (عيب-04: لا حقل P3A منفصل بلا موضع بعد الآن).
///
/// عقد السعة (SPEC بند 20؛ جرد مواضع الإيقاف
/// `docs/ASSERT-SITES-INVENTORY-AR.md` صف shields
/// `site.rs:520` قبل هذا الإصلاح): `WritePlan` تجريد Rust
/// صرف بلا مقابل في الأصل — setters الأصل تكتب مباشرة في
/// الخريطة والـprefs بلا سعة ولا إيقاف عند عدد كتابات معين —
/// فتجاوز السعة ليس موضع إيقاف أصليًا ولا يجوز أن يُنهي
/// العملية إنتاجيًا (لا تعميم للإيقاف الفوري خارج مواضع
/// الأصل). سعة كل setter المعلنة `N` هي بالضبط أقصى دفعات
/// فروعه، ويثبت ذلك اختبار
/// `write_plan_capacities_cover_every_setter_branch` بمسح
/// فروع مدخلات كل setter عام ومقارنة أقصى `len` بسعته؛
/// تجاوزها بعد ذلك كسر invariant داخلي في هذه الحزمة
/// (setter يدفع أكثر مما أعلن) لا حالة أصلية ولا خطأ تشغيل
/// عاديًا، فيُكشف بـ`debug_assert` في debug ويُسقط الفعل
/// الزائد وحده في release كما في [`WritePlan::push`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WritePlan<'a, const N: usize> {
    actions: [Option<SettingAction<'a>>; N],
    len: usize,
}

impl<'a, const N: usize> WritePlan<'a, N> {
    const fn empty() -> Self {
        Self {
            actions: [None; N],
            len: 0,
        }
    }

    /// دفع فعل واحد في آخر الخطة بترتيب الأصل. غير منهِ
    /// إنتاجيًا (SPEC بند 20): لا مقابل إيقاف لهذا التجريد
    /// في الأصل (انظر عقد السعة على [`WritePlan`])، فلا
    /// فهرسة قد تُنهي العملية عند تجاوز `N`. إن وجد موضع
    /// كتب ورفع `len` — فلا يتجاوز `len` سعة `N` بنيويًا
    /// أبدًا — وإلا فهو كسر invariant داخلي (setter دفع
    /// أكثر من سعته المعلنة، وهو ما ينفيه اختبار مسح
    /// الفروع لكل setter): `debug_assert!(false, ...)`
    /// يكشفه في debug، وفي release يُسقط هذا الفعل الزائد
    /// وحده موثقًا هنا لا بصمت، ويبقى التسلسل السابق سليمًا
    /// بترتيبه و`len` كما هو. أي تسلسل سليم (دفعات ≤ `N`،
    /// وهو كل فروع الـsetters الحالية) لا يتغير إطلاقًا.
    fn push(&mut self, action: SettingAction<'a>) {
        match self.actions.get_mut(self.len) {
            Some(slot) => {
                *slot = Some(action);
                self.len += 1;
            }
            None => debug_assert!(
                false,
                "WritePlan capacity exceeded: setter pushed more actions \
                 than its declared N (internal invariant broken; no \
                 counterpart in original Brave, SPEC clause 20)"
            ),
        }
    }

    pub fn actions(&self) -> impl Iterator<Item = SettingAction<'a>> + '_ {
        // `WritePlan` تجريد Rust صرف بلا مقابل إيقاف في
        // الأصل (بند 20): البادئة `[..len]` ممتلئة بثابت
        // داخلي — الحقول خاصة و`push` وحده يملأ ويرفع
        // `len`، ولا يرفعه إلا بعد كتابة ناجحة عبر
        // `get_mut` فلا يتجاوز `len` سعة `N` بنيويًا —
        // و`filter_map` يلغي الـexpect بلا تغيير في
        // التسلسل المُعاد.
        self.actions[..self.len].iter().filter_map(|action| *action)
    }

    pub const fn len(&self) -> usize {
        self.len
    }

    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }
}

fn set_content_setting<'a>(
    target: SettingTarget,
    primary: ContentPattern<'a>,
    setting: ContentSetting,
) -> SettingAction<'a> {
    SettingAction::SetContentSetting {
        target,
        primary,
        secondary: ContentPattern::WILDCARD,
        setting,
    }
}

/// يقابل `SetBraveShieldsEnabled`. `default_setting` هو
/// `map->GetDefaultContentSetting(BRAVE_SHIELDS)` و`off_the_record`
/// هو `map->IsOffTheRecord()`. كتابة قيمة تساوي الافتراضية تمسح
/// الاستثناء (`Default`) بدل تثبيته، إلا في off-the-record حيث
/// تُكتب القيمة نفسها دائمًا وبلا تسجيل P3A. تشخيص الأصل
/// (`LOG(ERROR)` عند URL فارغ/نمط wildcard، و`DLOG(ERROR)` عند
/// نمط غير صالح، و`DumpWithoutCrashing` في release) أفعال
/// مرتبة في الخطة بنصوصها الحرفية (عيب-07 جزئيًا)؛ انهيار
/// debug عند wildcard يقابله `debug_assert` كما في
/// `NOTREACHED` تحت `DCHECK_IS_ON`، بعد فعل الـLOG في الترتيب
/// لكن الخطة لا تُرجع عند الانهيار كما في الأصل.
pub fn set_brave_shields_enabled<'a>(
    enable: bool,
    url: SiteUrl<'a>,
    off_the_record: bool,
    default_setting: ContentSetting,
) -> WritePlan<'a, 2> {
    let mut plan = WritePlan::empty();
    if url.is_valid() && !url.scheme_is_http_or_https() {
        return plan;
    }
    if url.is_empty() {
        plan.push(SettingAction::LogError(
            "url for shields setting cannot be blank",
        ));
        return plan;
    }
    let primary_pattern = pattern_from_url(url);
    if primary_pattern.matches_all_hosts() {
        plan.push(SettingAction::LogError(
            "Url for shields setting cannot be blank or result in a wildcard content setting.",
        ));
        // الأصل: NOTREACHED تحت DCHECK_IS_ON، و
        // DumpWithoutCrashing ثم رجوع في release.
        debug_assert!(false, "wildcard content setting for shields");
        plan.push(SettingAction::DumpWithoutCrashing);
        return plan;
    }
    if !primary_pattern.is_valid() {
        plan.push(SettingAction::DLogError(
            "Invalid primary pattern for Url: ",
        ));
        return plan;
    }
    // this is 'allow_brave_shields' so 'enable' == 'allow'
    let setting = if enable {
        ContentSetting::Allow
    } else {
        ContentSetting::Block
    };
    if off_the_record || setting != default_setting {
        plan.push(set_content_setting(
            SettingTarget::Shields(ShieldsContentType::BraveShields),
            primary_pattern,
            setting,
        ));
        if !off_the_record {
            // RecordShieldsToggled بعد الكتابة كما في الأصل.
            plan.push(SettingAction::RecordShieldsUsageP3a(
                ShieldsIconUsage::ShutOffShields,
            ));
        }
    } else {
        plan.push(set_content_setting(
            SettingTarget::Shields(ShieldsContentType::BraveShields),
            primary_pattern,
            ContentSetting::Default,
        ));
    }
    plan
}

/// يقابل `IsBraveShieldsEnabled`. `setting` هو قيمة `BRAVE_SHIELDS`
/// المحسومة من الخريطة، و`extension_network_blocking_enabled` هو
/// feature `kBraveExtensionNetworkBlocking` (معطلة افتراضيًا في
/// `features.cc`): عند تفعيلها روابط الإضافات Shields مفعّلة
/// دائمًا. URL صالح غير HTTP(S) يعني Shields مطفأة؛ الفارغ وغير
/// الصالح يسقطان لقيمة الخريطة كما في الأصل.
pub fn is_brave_shields_enabled(
    setting: ContentSetting,
    url: SiteUrl<'_>,
    extension_network_blocking_enabled: bool,
) -> bool {
    if extension_network_blocking_enabled && url.scheme_is(CHROME_EXTENSION_SCHEME) {
        return true;
    }
    if url.is_valid() && !url.scheme_is_http_or_https() {
        return false;
    }
    // see EnableBraveShields - allow and default == true
    setting != ContentSetting::Block
}

/// يقابل `SetAdControlType`: يكتب النوع نفسه على `BRAVE_ADS`
/// و`BRAVE_TRACKERS` معًا. `BlockThirdParty` و`Default` ممنوعان
/// بـ`DCHECK` في الأصل.
pub fn set_ad_control_type<'a>(control_type: ControlType, url: SiteUrl<'a>) -> WritePlan<'a, 3> {
    debug_assert_ne!(control_type, ControlType::BlockThirdParty);
    debug_assert_ne!(control_type, ControlType::Default);
    let mut plan = WritePlan::empty();
    let primary_pattern = pattern_from_url(url);
    if !primary_pattern.is_valid() {
        return plan;
    }
    let setting = default_block_from_control_type(control_type);
    plan.push(set_content_setting(
        SettingTarget::Shields(ShieldsContentType::BraveAds),
        primary_pattern,
        setting,
    ));
    plan.push(set_content_setting(
        SettingTarget::Shields(ShieldsContentType::BraveTrackers),
        primary_pattern,
        setting,
    ));
    // RecordShieldsSettingChanged بعد الكتابتين كما في الأصل،
    // بلا شرط off-the-record.
    plan.push(SettingAction::RecordShieldsUsageP3a(
        ShieldsIconUsage::ChangedPerSiteShields,
    ));
    plan
}

/// يقابل `GetAdControlType`: `Allow` فقط تعني سماحًا، وكل ما عداها
/// حجب. روابط الإضافات مع feature الحجب تعني `Block` دائمًا.
pub fn get_ad_control_type(
    setting: ContentSetting,
    url: SiteUrl<'_>,
    extension_network_blocking_enabled: bool,
) -> ControlType {
    if extension_network_blocking_enabled && url.scheme_is(CHROME_EXTENSION_SCHEME) {
        return ControlType::Block;
    }
    if setting == ContentSetting::Allow {
        ControlType::Allow
    } else {
        ControlType::Block
    }
}

/// مدخلات تسجيل P3A التفصيلي في `SetCosmeticFilteringControlType`
/// كما يقرأها الأصل من الخريطة قبل الكتابة (`prev_setting` و
/// `was_default` بمكونيه) وبعدها (`global_setting` لموقع بعينه:
/// `GetCosmeticFilteringControlType(map, GURL())` بعد الكتابة —
/// على المستدعي تمرير القيمة كما تُقرأ بعد كتابة الموقع).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CosmeticFilteringP3aInputs {
    /// `GetCosmeticFilteringControlType(map, url)` قبل الكتابة.
    pub prev_setting: ControlType,
    /// `web_setting.is_none()` قبل الكتابة.
    pub web_setting_is_none: bool,
    /// `setting_info.primary_pattern.MatchesAllHosts()` قبل الكتابة.
    pub primary_pattern_matches_all_hosts: bool,
    /// المستوى العام كما يُقرأ بعد الكتابة (لموقع بعينه فقط).
    pub global_setting: ControlType,
}

/// يقابل `SetCosmeticFilteringControlType`: قيمة website setting
/// تحت `BRAVE_COSMETIC_FILTERING` ثم تسجيل P3A التفصيلي بترتيب
/// الأصل ووسائطه (عيب-04) ما لم يكن off-the-record. `Default`
/// ممنوع بـ`DCHECK` في الأصل.
pub fn set_cosmetic_filtering_control_type<'a>(
    control_type: ControlType,
    url: SiteUrl<'a>,
    off_the_record: bool,
    p3a_inputs: CosmeticFilteringP3aInputs,
) -> WritePlan<'a, 4> {
    debug_assert_ne!(control_type, ControlType::Default);
    let mut plan = WritePlan::empty();
    let primary_pattern = pattern_from_url(url);
    if !primary_pattern.is_valid() {
        return plan;
    }
    let was_default =
        p3a_inputs.web_setting_is_none || p3a_inputs.primary_pattern_matches_all_hosts;
    plan.push(SettingAction::SetWebsiteSetting {
        target: SettingTarget::Shields(ShieldsContentType::BraveCosmeticFiltering),
        primary: primary_pattern,
        secondary: ContentPattern::WILDCARD,
        value: Some(CosmeticFilteringSetting::to_stored(control_type)),
    });
    if !off_the_record {
        // Only report to P3A if not a guest/incognito profile.
        plan.push(SettingAction::RecordShieldsUsageP3a(
            ShieldsIconUsage::ChangedPerSiteShields,
        ));
        if url.is_empty() {
            plan.push(SettingAction::RecordShieldsAdsSetting(control_type));
            plan.push(SettingAction::RecordShieldsDomainSettingCounts {
                is_fingerprint: false,
                global_setting: control_type,
            });
        } else {
            plan.push(SettingAction::RecordShieldsDomainSettingCountsWithChange {
                is_fingerprint: false,
                global_setting: p3a_inputs.global_setting,
                prev_setting: if was_default {
                    None
                } else {
                    Some(p3a_inputs.prev_setting)
                },
                new_setting: control_type,
            });
        }
    }
    plan
}

/// يقابل `GetCosmeticFilteringControlType`: القيمة المخزنة المحسومة
/// من الخريطة تمر بـ`CosmeticFilteringSetting::FromValue` (افتراضي
/// `BlockThirdParty`)، وروابط الإضافات مع feature الحجب `Block`.
pub fn get_cosmetic_filtering_control_type(
    stored: Option<&[(&str, Option<i32>)]>,
    url: SiteUrl<'_>,
    extension_network_blocking_enabled: bool,
) -> ControlType {
    if extension_network_blocking_enabled && url.scheme_is(CHROME_EXTENSION_SCHEME) {
        return ControlType::Block;
    }
    CosmeticFilteringSetting::from_stored(stored)
}

/// يقابل `IsFirstPartyCosmeticFilteringEnabled`: التصفية التجميلية
/// للطرف الأول مفعّلة فقط عند المستوى العدواني `Block`.
pub const fn is_first_party_cosmetic_filtering_enabled(control_type: ControlType) -> bool {
    matches!(control_type, ControlType::Block)
}

/// مدخلات `ShouldDoReduceLanguage` المحسومة من الخريطة والـprefs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReduceLanguageInputs {
    /// feature `kBraveReduceLanguage` (مفعّلة افتراضيًا).
    pub feature_enabled: bool,
    /// pref `kReduceLanguageEnabled`.
    pub pref_enabled: bool,
    pub shields_enabled: bool,
    pub fingerprinting_control_type: ControlType,
    /// استثناء webcompat للغة (`BRAVE_WEBCOMPAT_LANGUAGE`).
    pub webcompat_language_enabled: bool,
}

/// يقابل `IsReduceLanguageEnabledForProfile` + `ShouldDoReduceLanguage`.
pub const fn should_do_reduce_language(inputs: ReduceLanguageInputs) -> bool {
    if !is_reduce_language_enabled_for_profile(inputs.feature_enabled, inputs.pref_enabled) {
        return false;
    }
    // Don't reduce language if Brave Shields is down (this also handles
    // cases where the URL is not HTTP(S))
    if !inputs.shields_enabled {
        return false;
    }
    // Don't reduce language if fingerprinting is off
    if matches!(inputs.fingerprinting_control_type, ControlType::Allow) {
        return false;
    }
    // Don't reduce language if there's a webcompat exception
    if inputs.webcompat_language_enabled {
        return false;
    }
    true
}

/// يقابل `DomainBlockingType` في `brave_shields_utils.h`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DomainBlockingType {
    /// Don't block a website, open as is.
    None,
    /// Proceed to a website, but use Ephemeral Storage.
    FirstPartyEphemeralStorage,
    /// Show an interstitial before proceeding to a website.
    Aggressive,
}

/// مدخلات `GetDomainBlockingType` المحسومة من الخريطة والـfeatures.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DomainBlockingInputs {
    /// feature `kBraveDomainBlock` (مفعّلة افتراضيًا).
    pub domain_block_feature_enabled: bool,
    pub shields_enabled: bool,
    pub ad_control_type: ControlType,
    pub cosmetic_filtering_control_type: ControlType,
    /// feature `kBraveFirstPartyEphemeralStorage` في طبقة net.
    pub first_party_ephemeral_storage_enabled: bool,
    /// feature `kBraveDomainBlock1PES` (مفعّلة افتراضيًا).
    pub domain_block_1pes_feature_enabled: bool,
}

/// يقابل `GetDomainBlockingType`: الحجب العدواني عند تصفية تجميلية
/// `Block`، و1PES عند المستوى القياسي `BlockThirdParty` مع
/// تفعيل featureَي التخزين المؤقت، وكل ذلك فقط وShields مفعّلة
/// وحجب الإعلانات `Block`.
pub const fn get_domain_blocking_type(inputs: DomainBlockingInputs) -> DomainBlockingType {
    if !inputs.domain_block_feature_enabled {
        return DomainBlockingType::None;
    }
    if !inputs.shields_enabled {
        return DomainBlockingType::None;
    }
    if !matches!(inputs.ad_control_type, ControlType::Block) {
        return DomainBlockingType::None;
    }
    // Block if ad blocking is "aggressive".
    if matches!(inputs.cosmetic_filtering_control_type, ControlType::Block) {
        return DomainBlockingType::Aggressive;
    }
    // Block using 1PES if ad blocking is "standard".
    if matches!(
        inputs.cosmetic_filtering_control_type,
        ControlType::BlockThirdParty
    ) && inputs.first_party_ephemeral_storage_enabled
        && inputs.domain_block_1pes_feature_enabled
    {
        return DomainBlockingType::FirstPartyEphemeralStorage;
    }
    DomainBlockingType::None
}

/// نتيجة بحث قاعدة كوكيز واحدة في الخريطة: القيمة، وهل النمطان
/// الأساسي والثانوي wildcard (ما يفحصه `BraveCookieRules::Get`
/// عبر `SettingInfo` لتطبيع القيمة الافتراضية العامة).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CookieRuleLookup {
    pub setting: ContentSetting,
    pub primary_is_wildcard: bool,
    pub secondary_is_wildcard: bool,
}

/// افتراضيات الكوكيز من `CookieSettings` في طبقة Chromium.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CookieDefaults {
    /// يقابل `GetDefaultCookieSetting`.
    pub default_setting: ContentSetting,
    /// يقابل `ShouldBlockThirdPartyCookies`.
    pub should_block_third_party_cookies: bool,
    /// هل الافتراضي مفروض بسياسة (`ProviderType::kPolicyProvider`).
    pub managed_by_policy: bool,
}

/// يقابل `BraveCookieRules` في الـanonymous namespace.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CookieRules {
    pub general_setting: ContentSetting,
    pub first_party_setting: ContentSetting,
}

impl CookieRules {
    fn has_default(self) -> bool {
        self.general_setting == ContentSetting::Default
            || self.first_party_setting == ContentSetting::Default
    }

    fn normalize(lookup: CookieRuleLookup) -> ContentSetting {
        if lookup.primary_is_wildcard && lookup.secondary_is_wildcard {
            ContentSetting::Default
        } else {
            lookup.setting
        }
    }

    /// يقابل `BraveCookieRules::GetDefault`.
    pub const fn default_rules(defaults: CookieDefaults) -> Self {
        if matches!(defaults.default_setting, ContentSetting::Block) {
            // All cookies are blocked.
            Self {
                general_setting: ContentSetting::Block,
                first_party_setting: ContentSetting::Block,
            }
        } else if defaults.should_block_third_party_cookies {
            // First-party cookies are allowed.
            Self {
                general_setting: ContentSetting::Block,
                first_party_setting: ContentSetting::Allow,
            }
        } else {
            // All cookies are allowed.
            Self {
                general_setting: ContentSetting::Allow,
                first_party_setting: ContentSetting::Allow,
            }
        }
    }

    /// يقابل `BraveCookieRules::CalculateRules`: سياسة مفروضة تلغي
    /// قواعد الموقع كلها، وغير ذلك تُدمج الافتراضيات في مواضع
    /// `Default` فقط. `general` بحث `(فارغ، url)` و`first_party`
    /// بحث `(url, url)` على `BRAVE_COOKIES` كما في الأصل.
    pub fn calculate(
        general: CookieRuleLookup,
        first_party: CookieRuleLookup,
        defaults: CookieDefaults,
    ) -> Self {
        let default_rules = Self::default_rules(defaults);
        if defaults.managed_by_policy {
            return default_rules;
        }
        let mut result = Self {
            general_setting: Self::normalize(general),
            first_party_setting: Self::normalize(first_party),
        };
        if result.has_default() {
            if result.general_setting == ContentSetting::Default {
                result.general_setting = default_rules.general_setting;
            }
            if result.first_party_setting == ContentSetting::Default {
                result.first_party_setting = default_rules.first_party_setting;
            }
        }
        result
    }
}

/// يقابل `GetCookieControlType`.
pub fn get_cookie_control_type(
    general: CookieRuleLookup,
    first_party: CookieRuleLookup,
    defaults: CookieDefaults,
) -> ControlType {
    let result = CookieRules::calculate(general, first_party, defaults);
    if result.general_setting == ContentSetting::Allow {
        return ControlType::Allow;
    }
    if result.first_party_setting != ContentSetting::Block {
        return ControlType::BlockThirdParty;
    }
    ControlType::Block
}

/// يقابل `SetCookieControlType`. URL فارغ (نمط مضيف wildcard) يعني
/// الافتراضي العام: كتابة `COOKIES` الافتراضية وpref وضع التحكم،
/// مع قلبة `Off` ثم `BlockThirdParty` عند الحجب كما في الأصل
/// بالضبط لإجبار حدث تحديث الـpref. لكل موقع: قاعدة referrers
/// دائمًا، ثم قاعدة عامة `[wildcard, host]` واستثناء طرف أول
/// `[domain, host]` عند `BlockThirdParty`، أو مسح الاستثناء عند
/// `Allow`/`Block`. `Default` في الأصل `NOTREACHED` في الحالتين.
/// تسجيل P3A أول فعل في الخطة قبل أي كتابة كما في الأصل
/// (عيب-04)، وبلا شرط off-the-record. تنبيه باقٍ: عند
/// `Default` يسجّل الأصل (ويكتب referrers لموقع) قبل انهيار
/// `NOTREACHED`، أما الخطة فلا تُرجع عند الانهيار فتضيع
/// الآثار السابقة له من النموذج — موثق في وثيقة المراجعة.
pub fn set_cookie_control_type<'a>(
    control_type: ControlType,
    url: SiteUrl<'a>,
    registrable_domain: Option<&'a str>,
) -> WritePlan<'a, 4> {
    let mut plan = WritePlan::empty();
    let patterns = shields_cookies_patterns(url, registrable_domain);
    if !patterns.host_pattern.is_valid() {
        return plan;
    }
    plan.push(SettingAction::RecordShieldsUsageP3a(
        ShieldsIconUsage::ChangedPerSiteShields,
    ));

    if patterns.host_pattern == ContentPattern::WILDCARD {
        // Default settings.
        match control_type {
            ControlType::Allow => {
                plan.push(SettingAction::SetDefaultContentSetting {
                    target: SettingTarget::Cookies,
                    setting: ContentSetting::Allow,
                });
                plan.push(SettingAction::SetCookieControlsMode(
                    CookieControlsMode::Off,
                ));
            }
            ControlType::Block => {
                plan.push(SettingAction::SetDefaultContentSetting {
                    target: SettingTarget::Cookies,
                    setting: ContentSetting::Block,
                });
                // Toggle the state off->on to enforce the pref update event.
                plan.push(SettingAction::SetCookieControlsMode(
                    CookieControlsMode::Off,
                ));
                plan.push(SettingAction::SetCookieControlsMode(
                    CookieControlsMode::BlockThirdParty,
                ));
            }
            ControlType::BlockThirdParty => {
                plan.push(SettingAction::SetDefaultContentSetting {
                    target: SettingTarget::Cookies,
                    setting: ContentSetting::Allow,
                });
                // Toggle the state off->on to enforce the pref update event.
                plan.push(SettingAction::SetCookieControlsMode(
                    CookieControlsMode::Off,
                ));
                plan.push(SettingAction::SetCookieControlsMode(
                    CookieControlsMode::BlockThirdParty,
                ));
            }
            ControlType::Default => unreachable!("Invalid ControlType for cookies"),
        }
        return plan;
    }

    plan.push(set_content_setting(
        SettingTarget::Shields(ShieldsContentType::BraveReferrers),
        patterns.host_pattern,
        default_block_from_control_type(control_type),
    ));

    match control_type {
        ControlType::BlockThirdParty => {
            // general-rule:
            plan.push(SettingAction::SetContentSetting {
                target: SettingTarget::Shields(ShieldsContentType::BraveCookies),
                primary: ContentPattern::WILDCARD,
                secondary: patterns.host_pattern,
                setting: ContentSetting::Block,
            });
            // first-party rule:
            plan.push(SettingAction::SetContentSetting {
                target: SettingTarget::Shields(ShieldsContentType::BraveCookies),
                primary: patterns.domain_pattern,
                secondary: patterns.host_pattern,
                setting: ContentSetting::Allow,
            });
        }
        ControlType::Allow | ControlType::Block => {
            // Remove first-party rule:
            plan.push(SettingAction::SetContentSetting {
                target: SettingTarget::Shields(ShieldsContentType::BraveCookies),
                primary: patterns.domain_pattern,
                secondary: patterns.host_pattern,
                setting: ContentSetting::Default,
            });
            // general-rule:
            plan.push(SettingAction::SetContentSetting {
                target: SettingTarget::Shields(ShieldsContentType::BraveCookies),
                primary: ContentPattern::WILDCARD,
                secondary: patterns.host_pattern,
                setting: if control_type == ControlType::Allow {
                    ContentSetting::Allow
                } else {
                    ContentSetting::Block
                },
            });
        }
        ControlType::Default => unreachable!("Invalid ControlType for cookies"),
    }
    plan
}

/// مدخلات تسجيل P3A التفصيلي في `SetFingerprintingControlType`
/// كما يقرأها الأصل قبل الكتابة وبعدها (انظر
/// [`CosmeticFilteringP3aInputs`])، مع مكون `was_default`
/// الإضافي الخاص بالبصمة: مصدر القاعدة `kRemoteList`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FingerprintingP3aInputs {
    /// `GetFingerprintingControlType(map, url)` قبل الكتابة.
    pub prev_setting: ControlType,
    /// `web_setting.is_none()` قبل الكتابة.
    pub web_setting_is_none: bool,
    /// `setting_info.primary_pattern.MatchesAllHosts()` قبل الكتابة.
    pub primary_pattern_matches_all_hosts: bool,
    /// `setting_info.source == SettingSource::kRemoteList`.
    pub source_is_remote_list: bool,
    /// المستوى العام كما يُقرأ بعد الكتابة (لموقع بعينه فقط).
    pub global_setting: ControlType,
}

/// يقابل `SetFingerprintingControlType`: `Default` و
/// `BlockThirdParty` يُطبَّعان إلى `Ask` (المستوى القياسي)
/// وإلى `Default` في قيمة التسجيل كما يفعل الأصل بتعديل
/// `type` نفسه، و`Allow`/`Block` كما هما. تسجيل P3A التفصيلي
/// بترتيب الأصل ووسائطه (عيب-04) ما لم يكن off-the-record.
pub fn set_fingerprinting_control_type<'a>(
    control_type: ControlType,
    url: SiteUrl<'a>,
    off_the_record: bool,
    p3a_inputs: FingerprintingP3aInputs,
) -> WritePlan<'a, 4> {
    let mut plan = WritePlan::empty();
    let primary_pattern = pattern_from_url(url);
    if !primary_pattern.is_valid() {
        return plan;
    }
    let was_default = p3a_inputs.web_setting_is_none
        || p3a_inputs.primary_pattern_matches_all_hosts
        || p3a_inputs.source_is_remote_list;
    let (recorded_type, content_setting) = match control_type {
        ControlType::Default | ControlType::BlockThirdParty => {
            (ControlType::Default, ContentSetting::Ask)
        }
        ControlType::Allow | ControlType::Block => {
            (control_type, default_block_from_control_type(control_type))
        }
    };
    plan.push(set_content_setting(
        SettingTarget::Shields(ShieldsContentType::BraveFingerprintingV2),
        primary_pattern,
        content_setting,
    ));
    if !off_the_record {
        plan.push(SettingAction::RecordShieldsUsageP3a(
            ShieldsIconUsage::ChangedPerSiteShields,
        ));
        if url.is_empty() {
            plan.push(SettingAction::RecordShieldsFingerprintSetting(
                recorded_type,
            ));
            plan.push(SettingAction::RecordShieldsDomainSettingCounts {
                is_fingerprint: true,
                global_setting: recorded_type,
            });
        } else {
            plan.push(SettingAction::RecordShieldsDomainSettingCountsWithChange {
                is_fingerprint: true,
                global_setting: p3a_inputs.global_setting,
                prev_setting: if was_default {
                    None
                } else {
                    Some(p3a_inputs.prev_setting)
                },
                new_setting: recorded_type,
            });
        }
    }
    plan
}

/// يقابل `GetFingerprintingControlType` فوق قيمة القواعد المحسومة
/// (انظر `rules::fp_content_setting_from_rules`).
/// `show_strict_mode_enabled` هو feature
/// `kBraveShowStrictFingerprintingMode` (معطلة افتراضيًا): بلا
/// تفعيلها حتى `Block` المخزنة تُقرأ `Default` (قياسي).
pub const fn get_fingerprinting_control_type(
    fp_setting: ContentSetting,
    show_strict_mode_enabled: bool,
) -> ControlType {
    match fp_setting {
        ContentSetting::Ask | ContentSetting::Default => ControlType::Default,
        ContentSetting::Block if !show_strict_mode_enabled => ControlType::Default,
        ContentSetting::Allow => ControlType::Allow,
        ContentSetting::Block => ControlType::Block,
    }
}

/// يقابل `SetHttpsUpgradeControlType`: `Allow` سماح بـHTTP،
/// و`Block` إلزام HTTPS، و`BlockThirdParty` تفضيل HTTPS (`Ask`)،
/// مع مسح خريطة الاحتياط `HTTP_ALLOWED` (كلها للافتراضي العام،
/// وإدخال المضيف لموقع بعينه). `Default` ممنوع بـ`DCHECK` ويسقط
/// في release لفرع `Default` كما في الأصل. بعد الكتابتين
/// تسجيلا P3A بترتيب الأصل: الاستعمال ثم
/// `RecordHTTPSUpgradeSettingP3A` (عيب-04).
pub fn set_https_upgrade_control_type<'a>(
    control_type: ControlType,
    url: SiteUrl<'a>,
) -> WritePlan<'a, 4> {
    debug_assert_ne!(control_type, ControlType::Default);
    let mut plan = WritePlan::empty();
    if !url.scheme_is_http_or_https() && !url.is_empty() {
        return plan;
    }
    let primary_pattern = pattern_from_url(url);
    if !primary_pattern.is_valid() {
        return plan;
    }
    let setting = match control_type {
        // Allow http connections
        ControlType::Allow => ContentSetting::Allow,
        // Require https
        ControlType::Block => ContentSetting::Block,
        // Prefer https
        ControlType::BlockThirdParty => ContentSetting::Ask,
        // Fall back to default
        ControlType::Default => ContentSetting::Default,
    };
    plan.push(set_content_setting(
        SettingTarget::Shields(ShieldsContentType::BraveHttpsUpgrade),
        primary_pattern,
        setting,
    ));
    // Reset the HTTPS fallback map.
    if url.is_empty() {
        plan.push(SettingAction::ClearSettingsForOneType {
            target: SettingTarget::HttpAllowed,
        });
    } else {
        plan.push(SettingAction::ClearHttpsWebsiteSetting {
            target: SettingTarget::HttpAllowed,
            host: url.host,
        });
    }
    plan.push(SettingAction::RecordShieldsUsageP3a(
        ShieldsIconUsage::ChangedPerSiteShields,
    ));
    plan.push(SettingAction::RecordHttpsUpgradeSettingP3a);
    plan
}

/// يقابل `GetHttpsUpgradeControlType`: URL غير HTTP(S) وغير فارغ
/// يعني `Allow` (لا ترقيات)، و`Ask` تعني تفضيل HTTPS، وكل ما عدا
/// ذلك `Default` (ترقية عند التوفر).
pub fn get_https_upgrade_control_type(setting: ContentSetting, url: SiteUrl<'_>) -> ControlType {
    if !url.scheme_is_http_or_https() && !url.is_empty() {
        // No upgrades happen for non-http(s) URLs.
        return ControlType::Allow;
    }
    match setting {
        // Disabled (allow http)
        ContentSetting::Allow => ControlType::Allow,
        // HTTPS Only (require https)
        ContentSetting::Block => ControlType::Block,
        // HTTPS Only (prefer https)
        ContentSetting::Ask => ControlType::BlockThirdParty,
        // HTTPS by default (upgrade when available)
        ContentSetting::Default => ControlType::Default,
    }
}

/// مدخلات `ShouldUpgradeToHttps` المحسومة من الخدمات والخريطة.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HttpsUpgradeInputs {
    /// وجود خدمة استثناءات ترقية HTTPS.
    pub exceptions_service_available: bool,
    /// feature `kBraveHttpsByDefault` في طبقة net.
    pub https_by_default_enabled: bool,
    pub shields_enabled: bool,
    pub control_type: ControlType,
    /// يقابل `HttpsUpgradeExceptionsService::CanUpgradeToHTTPS`.
    pub can_upgrade_to_https: bool,
}

/// يقابل `ShouldUpgradeToHttps`: المستوى الصارم `Block` يرقّي
/// دائمًا، والقياسي `BlockThirdParty` يرقّي إن لم يكن المضيف في
/// قائمة الاستثناءات، وكل ذلك فقط وShields مفعّلة.
pub const fn should_upgrade_to_https(inputs: HttpsUpgradeInputs, url: SiteUrl<'_>) -> bool {
    // Don't upgrade if we don't have an exceptions service.
    if !inputs.exceptions_service_available {
        return false;
    }
    // Don't upgrade if feature is disabled.
    if !inputs.https_by_default_enabled {
        return false;
    }
    if !url.scheme_is_http_or_https() && !url.is_empty() {
        return false;
    }
    // Don't upgrade if shields are down.
    if !inputs.shields_enabled {
        return false;
    }
    // Always upgrade for Strict HTTPS Upgrade.
    if matches!(inputs.control_type, ControlType::Block) {
        return true;
    }
    // Upgrade for Standard HTTPS upgrade if host is not on the
    // exceptions list.
    if matches!(inputs.control_type, ControlType::BlockThirdParty) && inputs.can_upgrade_to_https {
        return true;
    }
    false
}

/// يقابل `ShouldForceHttps`.
pub const fn should_force_https(shields_enabled: bool, control_type: ControlType) -> bool {
    shields_enabled && matches!(control_type, ControlType::Block)
}

/// يقابل `SetNoScriptControlType`: `Allow` فقط سماح، وكل ما عداها
/// (بما فيه `Default`) حجب. `BlockThirdParty` ممنوع بـ`DCHECK`.
pub fn set_no_script_control_type<'a>(
    control_type: ControlType,
    url: SiteUrl<'a>,
) -> WritePlan<'a, 2> {
    debug_assert_ne!(control_type, ControlType::BlockThirdParty);
    let mut plan = WritePlan::empty();
    let primary_pattern = pattern_from_url(url);
    if !primary_pattern.is_valid() {
        return plan;
    }
    plan.push(set_content_setting(
        SettingTarget::Shields(ShieldsContentType::Javascript),
        primary_pattern,
        if control_type == ControlType::Allow {
            ContentSetting::Allow
        } else {
            ContentSetting::Block
        },
    ));
    plan.push(SettingAction::RecordShieldsUsageP3a(
        ShieldsIconUsage::ChangedPerSiteShields,
    ));
    plan
}

/// يقابل `GetNoScriptControlType`.
pub const fn get_no_script_control_type(setting: ContentSetting) -> ControlType {
    if matches!(setting, ContentSetting::Allow) {
        ControlType::Allow
    } else {
        ControlType::Block
    }
}

/// يقابل `ResetShieldsSettingsForSite`: مسح كل استثناءات Shields
/// للموقع (المفتاح، الإعلانات، المتعقبات، التصفية التجميلية،
/// الكوكيز بقاعدتيها، البصمة، ترقية HTTPS مع احتياطها، السكربتات)
/// ليرجع للافتراضيات العامة الحالية والمستقبلية. URL غير HTTP(S)
/// أو نمط غير صالح أو يطابق كل المضيفين يعني لا شيء.
pub fn reset_shields_settings_for_site<'a>(
    url: SiteUrl<'a>,
    registrable_domain: Option<&'a str>,
) -> WritePlan<'a, 12> {
    let mut plan = WritePlan::empty();
    if !url.scheme_is_http_or_https() {
        return plan;
    }
    let host_pattern = pattern_from_url(url);
    if !host_pattern.is_valid() || host_pattern.matches_all_hosts() {
        // Not a valid per-site pattern -- nothing to reset.
        return plan;
    }
    for content_type in [
        ShieldsContentType::BraveShields,
        ShieldsContentType::BraveAds,
        ShieldsContentType::BraveTrackers,
    ] {
        plan.push(set_content_setting(
            SettingTarget::Shields(content_type),
            host_pattern,
            ContentSetting::Default,
        ));
    }
    // Cosmetic filtering is a base::Value website setting, not a plain
    // ContentSetting, so it's cleared with base::Value().
    plan.push(SettingAction::SetWebsiteSetting {
        target: SettingTarget::Shields(ShieldsContentType::BraveCosmeticFiltering),
        primary: host_pattern,
        secondary: ContentPattern::WILDCARD,
        value: None,
    });
    // Cookie blocking: clear every entry SetCookieControlType can create.
    let cookie_patterns = shields_cookies_patterns(url, registrable_domain);
    plan.push(set_content_setting(
        SettingTarget::Shields(ShieldsContentType::BraveReferrers),
        cookie_patterns.host_pattern,
        ContentSetting::Default,
    ));
    plan.push(SettingAction::SetContentSetting {
        target: SettingTarget::Shields(ShieldsContentType::BraveCookies),
        primary: ContentPattern::WILDCARD,
        secondary: cookie_patterns.host_pattern,
        setting: ContentSetting::Default,
    });
    plan.push(SettingAction::SetContentSetting {
        target: SettingTarget::Shields(ShieldsContentType::BraveCookies),
        primary: cookie_patterns.domain_pattern,
        secondary: cookie_patterns.host_pattern,
        setting: ContentSetting::Default,
    });
    plan.push(set_content_setting(
        SettingTarget::Shields(ShieldsContentType::BraveFingerprintingV2),
        host_pattern,
        ContentSetting::Default,
    ));
    plan.push(set_content_setting(
        SettingTarget::Shields(ShieldsContentType::BraveHttpsUpgrade),
        host_pattern,
        ContentSetting::Default,
    ));
    // Also clear the HTTP_ALLOWED fallback entry.
    plan.push(SettingAction::ClearHttpsWebsiteSetting {
        target: SettingTarget::HttpAllowed,
        host: url.host,
    });
    plan.push(set_content_setting(
        SettingTarget::Shields(ShieldsContentType::Javascript),
        host_pattern,
        ContentSetting::Default,
    ));
    // RecordShieldsSettingChanged بعد كل المسح كما في الأصل.
    plan.push(SettingAction::RecordShieldsUsageP3a(
        ShieldsIconUsage::ChangedPerSiteShields,
    ));
    plan
}

/// يقابل `SetWebcompatEnabled`. `webcompat_target` اسم نوع
/// `BRAVE_WEBCOMPAT_*` كما هو في طبقة Chromium.
pub fn set_webcompat_enabled<'a>(
    webcompat_target: &'static str,
    enabled: bool,
    url: SiteUrl<'a>,
) -> WritePlan<'a, 2> {
    let mut plan = WritePlan::empty();
    if !url.scheme_is_http_or_https() && !url.is_empty() {
        return plan;
    }
    let primary_pattern = pattern_from_url(url);
    if !primary_pattern.is_valid() {
        return plan;
    }
    plan.push(set_content_setting(
        SettingTarget::Webcompat(webcompat_target),
        primary_pattern,
        if enabled {
            ContentSetting::Allow
        } else {
            ContentSetting::Block
        },
    ));
    plan.push(SettingAction::RecordShieldsUsageP3a(
        ShieldsIconUsage::ChangedPerSiteShields,
    ));
    plan
}

/// يقابل `IsWebcompatEnabled`: URL غير HTTP(S) وغير فارغ يعني
/// لا استثناء، وغير ذلك `Allow` فقط تعني مفعّلًا.
pub fn is_webcompat_enabled(setting: ContentSetting, url: SiteUrl<'_>) -> bool {
    if !url.scheme_is_http_or_https() && !url.is_empty() {
        return false;
    }
    setting == ContentSetting::Allow
}

/// يقابل `prefs::kReduceLanguageEnabled` في
/// `brave_shields/core/common/pref_names.h` حرفيًا.
pub const PREF_REDUCE_LANGUAGE_ENABLED: &str = "brave.reduce_language";

/// يقابل `IsReduceLanguageEnabledForProfile` كدالة مستقلة
/// (عيب-05): feature `kBraveReduceLanguage` (مفعّلة افتراضيًا)
/// وpref [`PREF_REDUCE_LANGUAGE_ENABLED`] معًا، بترتيب فحص
/// الأصل (feature أولًا).
pub const fn is_reduce_language_enabled_for_profile(
    feature_enabled: bool,
    pref_enabled: bool,
) -> bool {
    if !feature_enabled {
        return false;
    }
    if !pref_enabled {
        return false;
    }
    true
}

/// يقابل `IsShowStrictFingerprintingModeEnabled` كدالة مستقلة
/// (عيب-05): feature `kBraveShowStrictFingerprintingMode`
/// معطلة افتراضيًا في `features.cc`.
pub const fn is_show_strict_fingerprinting_mode_enabled(feature_enabled: bool) -> bool {
    feature_enabled
}

/// يقابل `prefs::kAdBlockDeveloperMode` في
/// `brave_shields/core/common/pref_names.h` حرفيًا.
pub const PREF_AD_BLOCK_DEVELOPER_MODE: &str = "brave.ad_block.developer_mode";

/// يقابل `IsDeveloperModeEnabled` (عيب-05): قيمة pref
/// [`PREF_AD_BLOCK_DEVELOPER_MODE`] كما هي من `PrefService`.
pub const fn is_developer_mode_enabled(pref_value: bool) -> bool {
    pref_value
}

/// يقابل `prefs::kAllowElementBlockerInPrivateMode` في
/// `brave_shields/core/common/pref_names.h` حرفيًا.
pub const PREF_ALLOW_ELEMENT_BLOCKER_IN_PRIVATE_MODE: &str =
    "brave.allow_element_blocker_in_private_mode";

/// يقابل `SetAllowElementBlockerInPrivateModeEnabled`
/// (عيب-05): خطة كتابة pref boolean على local state بمفتاحه
/// الحرفي، بلا أي شرط كما في الأصل.
pub fn set_allow_element_blocker_in_private_mode_enabled(value: bool) -> WritePlan<'static, 1> {
    let mut plan = WritePlan::empty();
    plan.push(SettingAction::SetBooleanPref {
        key: PREF_ALLOW_ELEMENT_BLOCKER_IN_PRIVATE_MODE,
        value,
    });
    plan
}

/// يقابل `GetAllowElementBlockerInPrivateModeEnabled`
/// (عيب-05): قيمة pref
/// [`PREF_ALLOW_ELEMENT_BLOCKER_IN_PRIVATE_MODE`] كما هي.
pub const fn get_allow_element_blocker_in_private_mode_enabled(pref_value: bool) -> bool {
    pref_value
}

/// يقابل `mojom::FarblingLevel` — معرّف في جذر الحزمة مع بقية
/// `shields_settings.mojom` ويُعاد تصديره هنا حيث يُستهلك.
pub use crate::FarblingLevel;

/// يقابل `GetFarblingLevel`. `farbling_feature_enabled` هو feature
/// `kBraveFarbling` (مفعّلة افتراضيًا). `BlockThirdParty` في الأصل
/// `NOTREACHED` لأن `GetFingerprintingControlType` لا يرجعها أبدًا؛
/// يقابلها `unreachable!` هنا.
pub fn get_farbling_level(
    farbling_feature_enabled: bool,
    shields_enabled: bool,
    fingerprinting_control_type: ControlType,
) -> FarblingLevel {
    if !farbling_feature_enabled {
        return FarblingLevel::Off;
    }
    if !shields_enabled {
        return FarblingLevel::Off;
    }
    match fingerprinting_control_type {
        ControlType::Allow => FarblingLevel::Off,
        ControlType::Block => FarblingLevel::Maximum,
        ControlType::BlockThirdParty => {
            unreachable!("GetFingerprintingControlType never returns BLOCK_THIRD_PARTY")
        }
        ControlType::Default => FarblingLevel::Balanced,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn url(scheme: &'static str, host: &'static str) -> SiteUrl<'static> {
        SiteUrl::valid(scheme, host)
    }

    // يعكس GetPatternFromURL في الاختبار الأصلي حالة بحالة؛ المسار
    // والـport لا يدخلان النمط أصلًا فتُفحص المطابقة بالـscheme
    // والمضيف وحدهما كما يقررهما النمط.
    #[test]
    fn pattern_from_url_matches_original() {
        // wildcard
        assert_eq!(pattern_from_url(SiteUrl::empty()), ContentPattern::WILDCARD);

        // scheme is a wildcard, should match any scheme
        let pattern = pattern_from_url(url("http", "brave.com"));
        assert!(pattern.matches(url("http", "brave.com")));
        assert!(pattern.matches(url("https", "brave.com")));
        assert!(pattern.matches(url("ftp", "brave.com")));
        assert!(!pattern.matches(url("http", "subdomain.brave.com")));
        assert!(!pattern.matches(url("http", "brave2.com")));

        // path/port are wildcards: النمط نفسه لأي مسار أو port،
        // لأن المدخل مضيف فقط.
        assert_eq!(pattern_from_url(url("http", "brave.com")), pattern);

        // with implied/specified port: ToString تعطي المضيف وحده
        // كما في اختبار الأصل حرفيًا.
        assert_eq!(
            pattern_from_url(url("https", "brianbondy.com")).to_string(),
            "brianbondy.com"
        );
        assert_eq!(
            pattern_from_url(url("http", "brianbondy.com")).to_string(),
            "brianbondy.com"
        );
        assert_eq!(ContentPattern::WILDCARD.to_string(), "*");
        assert_eq!(
            shields_cookies_patterns(url("https", "www.cnn.com"), Some("cnn.com"))
                .domain_pattern
                .to_string(),
            "[*.]cnn.com"
        );
    }

    #[test]
    fn pattern_from_url_boundaries() {
        // مضيف فارغ في URL غير فارغ: نمط غير صالح لا يطابق شيئًا.
        let invalid = pattern_from_url(url("http", ""));
        assert!(!invalid.is_valid());
        assert!(!invalid.matches(url("http", "")));
        // مضيف * يطابق كل المضيفين.
        let all = pattern_from_url(url("http", "*"));
        assert!(all.matches_all_hosts());
        assert!(all.matches(url("https", "anything.example")));
        // نمط النطاق [*.] يطابق النطاق وفروعه لا الشبيه به.
        let domain = HostPattern::DomainWildcard("cnn.com");
        assert!(domain.matches_host("cnn.com"));
        assert!(domain.matches_host("www.cnn.com"));
        assert!(domain.matches_host("a.b.cnn.com"));
        assert!(!domain.matches_host("fakecnn.com"));
        assert!(!domain.matches_host("cnn.com.evil.example"));
        assert!(!domain.matches_host(""));
    }

    #[test]
    fn shields_cookies_patterns_match_original_construction() {
        // مثال تعليق الأصل: https://www.cnn.com
        let patterns = shields_cookies_patterns(url("https", "www.cnn.com"), Some("cnn.com"));
        assert_eq!(patterns.host_pattern.host, HostPattern::Host("www.cnn.com"));
        assert_eq!(
            patterns.domain_pattern.host,
            HostPattern::DomainWildcard("cnn.com")
        );
        // عنوان IP: النطاق فارغ فيرجع نمط المضيف.
        let ip = shields_cookies_patterns(url("http", "127.0.0.1"), None);
        assert_eq!(ip.domain_pattern, ip.host_pattern);
        // URL فارغ: النمطان wildcard متطابقان.
        let empty = shields_cookies_patterns(SiteUrl::empty(), Some("cnn.com"));
        assert_eq!(empty.host_pattern, ContentPattern::WILDCARD);
        assert_eq!(empty.domain_pattern, ContentPattern::WILDCARD);
    }

    // يعكس ControlTypeToString وControlTypeFromString الأصليين،
    // ويضيف Default التي يعالجها الكود ولا يفحصها الاختبار الأصلي.
    #[test]
    fn control_type_string_round_trip() {
        assert_eq!(control_type_to_string(ControlType::Block), "block");
        assert_eq!(control_type_to_string(ControlType::Allow), "allow");
        assert_eq!(
            control_type_to_string(ControlType::BlockThirdParty),
            "block_third_party"
        );
        assert_eq!(control_type_to_string(ControlType::Default), "default");
        assert_eq!(control_type_from_string("block"), ControlType::Block);
        assert_eq!(control_type_from_string("allow"), ControlType::Allow);
        assert_eq!(
            control_type_from_string("block_third_party"),
            ControlType::BlockThirdParty
        );
        assert_eq!(control_type_from_string("default"), ControlType::Default);
    }

    // عيب-02/بند 19: سلسلة مجهولة = NOTREACHED الأصل، إيقاف فوري.
    #[test]
    #[should_panic(expected = "NOTREACHED")]
    fn control_type_from_string_unknown_not_reached() {
        let _ = control_type_from_string("ALLOW");
    }

    #[test]
    fn default_block_from_control_type_all_values() {
        assert_eq!(
            default_block_from_control_type(ControlType::Default),
            ContentSetting::Default
        );
        assert_eq!(
            default_block_from_control_type(ControlType::Allow),
            ContentSetting::Allow
        );
        assert_eq!(
            default_block_from_control_type(ControlType::Block),
            ContentSetting::Block
        );
        assert_eq!(
            default_block_from_control_type(ControlType::BlockThirdParty),
            ContentSetting::Block
        );
    }

    // يعكس SetBraveShieldsEnabled_ForOrigin وIsBraveShieldsEnabled_*
    // في جزئهما النقي: قرار الكتابة وقراءة القيمة المحسومة.
    // أولوية السياسات المدارة عمل الخريطة ولم تُترجم.
    #[test]
    fn shields_enabled_decisions() {
        let brave = url("http", "brave.com");
        // تعطيل لموقع: كتابة Block على نمط المضيف وتسجيل تبديل.
        let plan = set_brave_shields_enabled(false, brave, false, ContentSetting::Allow);
        // كتابة ثم تسجيل تبديل بعدها بترتيب الأصل (عيب-04).
        assert_eq!(plan.len(), 2);
        assert_eq!(
            plan.actions().nth(1),
            Some(SettingAction::RecordShieldsUsageP3a(
                ShieldsIconUsage::ShutOffShields
            ))
        );
        assert_eq!(
            plan.actions().next(),
            Some(SettingAction::SetContentSetting {
                target: SettingTarget::Shields(ShieldsContentType::BraveShields),
                primary: pattern_from_url(brave),
                secondary: ContentPattern::WILDCARD,
                setting: ContentSetting::Block,
            })
        );
        // تفعيل يساوي الافتراضية: مسح الاستثناء بلا تسجيل.
        let plan = set_brave_shields_enabled(true, brave, false, ContentSetting::Allow);
        assert_eq!(plan.len(), 1);
        assert!(matches!(
            plan.actions().next(),
            Some(SettingAction::SetContentSetting {
                setting: ContentSetting::Default,
                ..
            })
        ));
        // تفعيل ضد افتراضية Block: كتابة Allow وتسجيل.
        let plan = set_brave_shields_enabled(true, brave, false, ContentSetting::Block);
        assert_eq!(plan.len(), 2);
        assert!(matches!(
            plan.actions().next(),
            Some(SettingAction::SetContentSetting {
                setting: ContentSetting::Allow,
                ..
            })
        ));
        // off-the-record: كتابة القيمة نفسها دائمًا وبلا تسجيل.
        let plan = set_brave_shields_enabled(true, brave, true, ContentSetting::Allow);
        assert_eq!(plan.len(), 1);
        assert!(matches!(
            plan.actions().next(),
            Some(SettingAction::SetContentSetting {
                setting: ContentSetting::Allow,
                ..
            })
        ));
        // غير HTTP(S): لا شيء. الفارغ: LOG(ERROR) الأصل وحده
        // بلا كتابة (عيب-07).
        assert!(set_brave_shields_enabled(
            true,
            url("chrome", "preferences"),
            false,
            ContentSetting::Allow
        )
        .is_empty());
        let plan = set_brave_shields_enabled(true, SiteUrl::empty(), false, ContentSetting::Allow);
        assert_eq!(
            plan.actions().collect::<Vec<_>>(),
            vec![SettingAction::LogError(
                "url for shields setting cannot be blank"
            )]
        );
        // نمط غير صالح: DLOG(ERROR) الأصل وحده.
        let plan = set_brave_shields_enabled(true, url("http", ""), false, ContentSetting::Allow);
        assert_eq!(
            plan.actions().collect::<Vec<_>>(),
            vec![SettingAction::DLogError(
                "Invalid primary pattern for Url: "
            )]
        );

        // القراءة: الافتراضي مفعّل، Block فقط تطفئ.
        assert!(is_brave_shields_enabled(
            ContentSetting::Allow,
            SiteUrl::empty(),
            false
        ));
        assert!(is_brave_shields_enabled(
            ContentSetting::Allow,
            brave,
            false
        ));
        assert!(is_brave_shields_enabled(
            ContentSetting::Default,
            url("https", "brave.com"),
            false
        ));
        assert!(!is_brave_shields_enabled(
            ContentSetting::Block,
            brave,
            false
        ));
        assert!(is_brave_shields_enabled(ContentSetting::Ask, brave, false));
        // IsNotHttpHttps الأصلي.
        assert!(!is_brave_shields_enabled(
            ContentSetting::Allow,
            url("chrome", "preferences"),
            false
        ));
        assert!(!is_brave_shields_enabled(
            ContentSetting::Allow,
            url("about", "blank"),
            false
        ));
        // روابط الإضافات: فقط مع feature الحجب.
        let extension = url(CHROME_EXTENSION_SCHEME, "abcdefgh");
        assert!(is_brave_shields_enabled(
            ContentSetting::Block,
            extension,
            true
        ));
        assert!(!is_brave_shields_enabled(
            ContentSetting::Block,
            extension,
            false
        ));
    }

    #[cfg(debug_assertions)]
    #[test]
    #[should_panic(expected = "wildcard")]
    fn shields_enabled_wildcard_host_death_in_debug() {
        // NOTREACHED تحت DCHECK_IS_ON في الأصل.
        let _ = set_brave_shields_enabled(false, url("http", "*"), false, ContentSetting::Allow);
    }

    #[cfg(not(debug_assertions))]
    #[test]
    fn shields_enabled_wildcard_host_noop_in_release() {
        // LOG(ERROR) ثم DumpWithoutCrashing ثم رجوع في الأصل.
        let plan = set_brave_shields_enabled(false, url("http", "*"), false, ContentSetting::Allow);
        assert_eq!(
            plan.actions().collect::<Vec<_>>(),
            vec![
                SettingAction::LogError(
                    "Url for shields setting cannot be blank or result in a wildcard content setting."
                ),
                SettingAction::DumpWithoutCrashing,
            ]
        );
    }

    // يعكس SetAdControlType_* وGetAdControlType_* في جزئهما النقي.
    #[test]
    fn ad_control_decisions() {
        let brave = url("http", "brave.com");
        // الافتراضي العام: نمط wildcard على الإعلانات والمتعقبات.
        let plan = set_ad_control_type(ControlType::Allow, SiteUrl::empty());
        let actions: Vec<_> = plan.actions().collect();
        assert_eq!(actions.len(), 3);
        assert!(matches!(
            actions[0],
            SettingAction::SetContentSetting {
                target: SettingTarget::Shields(ShieldsContentType::BraveAds),
                primary: ContentPattern::WILDCARD,
                setting: ContentSetting::Allow,
                ..
            }
        ));
        assert!(matches!(
            actions[1],
            SettingAction::SetContentSetting {
                target: SettingTarget::Shields(ShieldsContentType::BraveTrackers),
                setting: ContentSetting::Allow,
                ..
            }
        ));
        // التسجيل بعد الكتابتين بترتيب الأصل (عيب-04).
        assert_eq!(
            actions[2],
            SettingAction::RecordShieldsUsageP3a(ShieldsIconUsage::ChangedPerSiteShields)
        );
        // لموقع: نمط مضيف، وBlock تُكتب Block ثم تسجيل.
        let plan = set_ad_control_type(ControlType::Block, brave);
        let actions: Vec<_> = plan.actions().collect();
        assert_eq!(actions.len(), 3);
        assert!(actions[..2].iter().all(|action| matches!(
            action,
            SettingAction::SetContentSetting { setting: ContentSetting::Block, primary, .. }
                if *primary == pattern_from_url(brave)
        )));
        // نمط غير صالح: لا كتابة ولا تسجيل.
        let plan = set_ad_control_type(ControlType::Allow, url("http", ""));
        assert!(plan.is_empty());

        assert_eq!(
            get_ad_control_type(ContentSetting::Block, SiteUrl::empty(), false),
            ControlType::Block
        );
        assert_eq!(
            get_ad_control_type(ContentSetting::Allow, brave, false),
            ControlType::Allow
        );
        assert_eq!(
            get_ad_control_type(ContentSetting::Default, brave, false),
            ControlType::Block
        );
        assert_eq!(
            get_ad_control_type(ContentSetting::Ask, brave, false),
            ControlType::Block
        );
        let extension = url(CHROME_EXTENSION_SCHEME, "abcdefgh");
        assert_eq!(
            get_ad_control_type(ContentSetting::Allow, extension, true),
            ControlType::Block
        );
        assert_eq!(
            get_ad_control_type(ContentSetting::Allow, extension, false),
            ControlType::Allow
        );
    }

    #[test]
    fn cosmetic_filtering_decisions() {
        let brave = url("http", "brave.com");
        let p3a = CosmeticFilteringP3aInputs {
            prev_setting: ControlType::BlockThirdParty,
            web_setting_is_none: false,
            primary_pattern_matches_all_hosts: false,
            global_setting: ControlType::BlockThirdParty,
        };
        let plan = set_cosmetic_filtering_control_type(ControlType::Block, brave, false, p3a);
        assert_eq!(
            plan.actions().next(),
            Some(SettingAction::SetWebsiteSetting {
                target: SettingTarget::Shields(ShieldsContentType::BraveCosmeticFiltering),
                primary: pattern_from_url(brave),
                secondary: ContentPattern::WILDCARD,
                value: Some(("cosmeticFilteringV2", 1)),
            })
        );
        // لموقع: كتابة ثم استعمال ثم عدّادات بتغيير بوسائطها
        // وترتيبها (عيب-04).
        assert_eq!(
            plan.actions().collect::<Vec<_>>()[1..],
            [
                SettingAction::RecordShieldsUsageP3a(ShieldsIconUsage::ChangedPerSiteShields),
                SettingAction::RecordShieldsDomainSettingCountsWithChange {
                    is_fingerprint: false,
                    global_setting: ControlType::BlockThirdParty,
                    prev_setting: Some(ControlType::BlockThirdParty),
                    new_setting: ControlType::Block,
                },
            ]
        );
        // was_default: prev مؤشر فارغ في الأصل.
        let plan = set_cosmetic_filtering_control_type(
            ControlType::Allow,
            brave,
            false,
            CosmeticFilteringP3aInputs {
                web_setting_is_none: true,
                ..p3a
            },
        );
        assert!(matches!(
            plan.actions().nth(2),
            Some(SettingAction::RecordShieldsDomainSettingCountsWithChange {
                prev_setting: None,
                ..
            })
        ));
        // عام: كتابة ثم استعمال ثم إعداد إعلانات ثم عدّادات.
        let plan =
            set_cosmetic_filtering_control_type(ControlType::Block, SiteUrl::empty(), false, p3a);
        assert_eq!(
            plan.actions().collect::<Vec<_>>()[1..],
            [
                SettingAction::RecordShieldsUsageP3a(ShieldsIconUsage::ChangedPerSiteShields),
                SettingAction::RecordShieldsAdsSetting(ControlType::Block),
                SettingAction::RecordShieldsDomainSettingCounts {
                    is_fingerprint: false,
                    global_setting: ControlType::Block,
                },
            ]
        );
        // off-the-record: كتابة بلا أي تسجيل.
        let plan = set_cosmetic_filtering_control_type(ControlType::Allow, brave, true, p3a);
        assert_eq!(plan.len(), 1);

        // الافتراضي BlockThirdParty عند غياب قيمة مخزنة سليمة البنية.
        assert_eq!(
            get_cosmetic_filtering_control_type(
                Some(&[("cosmeticFilteringV2", Some(-1))]),
                brave,
                false
            ),
            ControlType::BlockThirdParty
        );
        assert_eq!(
            get_cosmetic_filtering_control_type(
                Some(&[("cosmeticFilteringV2", Some(1))]),
                brave,
                false
            ),
            ControlType::Block
        );
        let extension = url(CHROME_EXTENSION_SCHEME, "abcdefgh");
        assert_eq!(
            get_cosmetic_filtering_control_type(
                Some(&[("cosmeticFilteringV2", Some(0))]),
                extension,
                true
            ),
            ControlType::Block
        );
        assert!(is_first_party_cosmetic_filtering_enabled(
            ControlType::Block
        ));
        assert!(!is_first_party_cosmetic_filtering_enabled(
            ControlType::BlockThirdParty
        ));
        assert!(!is_first_party_cosmetic_filtering_enabled(
            ControlType::Allow
        ));
    }

    #[test]
    fn reduce_language_decisions() {
        let base = ReduceLanguageInputs {
            feature_enabled: true,
            pref_enabled: true,
            shields_enabled: true,
            fingerprinting_control_type: ControlType::Default,
            webcompat_language_enabled: false,
        };
        assert!(should_do_reduce_language(base));
        assert!(!should_do_reduce_language(ReduceLanguageInputs {
            feature_enabled: false,
            ..base
        }));
        assert!(!should_do_reduce_language(ReduceLanguageInputs {
            pref_enabled: false,
            ..base
        }));
        assert!(!should_do_reduce_language(ReduceLanguageInputs {
            shields_enabled: false,
            ..base
        }));
        assert!(!should_do_reduce_language(ReduceLanguageInputs {
            fingerprinting_control_type: ControlType::Allow,
            ..base
        }));
        assert!(should_do_reduce_language(ReduceLanguageInputs {
            fingerprinting_control_type: ControlType::Block,
            ..base
        }));
        assert!(!should_do_reduce_language(ReduceLanguageInputs {
            webcompat_language_enabled: true,
            ..base
        }));
    }

    // يعكس اختبارات GetDomainBlockingType الأربعة في الأصل،
    // بما فيها جدول الحالات الست.
    #[test]
    fn domain_blocking_decisions() {
        let base = DomainBlockingInputs {
            domain_block_feature_enabled: true,
            shields_enabled: true,
            ad_control_type: ControlType::Block,
            cosmetic_filtering_control_type: ControlType::BlockThirdParty,
            first_party_ephemeral_storage_enabled: true,
            domain_block_1pes_feature_enabled: true,
        };
        // feature معطلة.
        assert_eq!(
            get_domain_blocking_type(DomainBlockingInputs {
                domain_block_feature_enabled: false,
                ..base
            }),
            DomainBlockingType::None
        );
        // Shields مطفأة (وتشمل غير HTTP(S) عبر is_brave_shields_enabled).
        assert_eq!(
            get_domain_blocking_type(DomainBlockingInputs {
                shields_enabled: false,
                ..base
            }),
            DomainBlockingType::None
        );
        assert!(!is_brave_shields_enabled(
            ContentSetting::Allow,
            url("chrome", "preferences"),
            false
        ));
        assert!(!is_brave_shields_enabled(
            ContentSetting::Allow,
            url("about", "blank"),
            false
        ));
        // جدول الحالات الست الأصلي.
        let cases = [
            (
                ControlType::Allow,
                ControlType::Allow,
                DomainBlockingType::None,
            ),
            (
                ControlType::Allow,
                ControlType::BlockThirdParty,
                DomainBlockingType::None,
            ),
            (
                ControlType::Allow,
                ControlType::Block,
                DomainBlockingType::None,
            ),
            (
                ControlType::Block,
                ControlType::Allow,
                DomainBlockingType::None,
            ),
            (
                ControlType::Block,
                ControlType::BlockThirdParty,
                DomainBlockingType::FirstPartyEphemeralStorage,
            ),
            (
                ControlType::Block,
                ControlType::Block,
                DomainBlockingType::Aggressive,
            ),
        ];
        for (ad, cosmetic, expected) in cases {
            assert_eq!(
                get_domain_blocking_type(DomainBlockingInputs {
                    ad_control_type: ad,
                    cosmetic_filtering_control_type: cosmetic,
                    ..base
                }),
                expected
            );
        }
        // الافتراضي القياسي يعطي 1PES، وإطفاء أي feature تخزين يلغيه.
        assert_eq!(
            get_domain_blocking_type(base),
            DomainBlockingType::FirstPartyEphemeralStorage
        );
        assert_eq!(
            get_domain_blocking_type(DomainBlockingInputs {
                first_party_ephemeral_storage_enabled: false,
                ..base
            }),
            DomainBlockingType::None
        );
        assert_eq!(
            get_domain_blocking_type(DomainBlockingInputs {
                domain_block_1pes_feature_enabled: false,
                ..base
            }),
            DomainBlockingType::None
        );
        // العدواني لا يحتاج featureَي التخزين.
        assert_eq!(
            get_domain_blocking_type(DomainBlockingInputs {
                cosmetic_filtering_control_type: ControlType::Block,
                first_party_ephemeral_storage_enabled: false,
                domain_block_1pes_feature_enabled: false,
                ..base
            }),
            DomainBlockingType::Aggressive
        );
    }

    fn lookup(setting: ContentSetting) -> CookieRuleLookup {
        CookieRuleLookup {
            setting,
            primary_is_wildcard: false,
            secondary_is_wildcard: false,
        }
    }

    fn wildcard_lookup(setting: ContentSetting) -> CookieRuleLookup {
        CookieRuleLookup {
            setting,
            primary_is_wildcard: true,
            secondary_is_wildcard: true,
        }
    }

    // يعكس GetCookieControlType_Default وForOrigin وManagedPref*
    // في جزئها النقي.
    #[test]
    fn cookie_control_get_decisions() {
        // الافتراضي الأصلي: حجب طرف ثالث.
        let block_3p = CookieDefaults {
            default_setting: ContentSetting::Allow,
            should_block_third_party_cookies: true,
            managed_by_policy: false,
        };
        let no_rule = wildcard_lookup(ContentSetting::Allow);
        assert_eq!(
            get_cookie_control_type(no_rule, no_rule, block_3p),
            ControlType::BlockThirdParty
        );
        // افتراضي سماح كامل.
        let allow_all = CookieDefaults {
            should_block_third_party_cookies: false,
            ..block_3p
        };
        assert_eq!(
            get_cookie_control_type(no_rule, no_rule, allow_all),
            ControlType::Allow
        );
        // افتراضي حجب كامل.
        let block_all = CookieDefaults {
            default_setting: ContentSetting::Block,
            ..block_3p
        };
        assert_eq!(
            get_cookie_control_type(no_rule, no_rule, block_all),
            ControlType::Block
        );
        // قاعدة موقع سماح/حجب/طرف ثالث فوق الافتراضي القياسي.
        assert_eq!(
            get_cookie_control_type(
                lookup(ContentSetting::Allow),
                lookup(ContentSetting::Allow),
                block_3p
            ),
            ControlType::Allow
        );
        assert_eq!(
            get_cookie_control_type(
                lookup(ContentSetting::Block),
                lookup(ContentSetting::Block),
                block_3p
            ),
            ControlType::Block
        );
        assert_eq!(
            get_cookie_control_type(
                lookup(ContentSetting::Block),
                lookup(ContentSetting::Allow),
                block_3p
            ),
            ControlType::BlockThirdParty
        );
        // تطبيع wildcard: قيمة Block تحت نمطين wildcard تُقرأ Default
        // ثم تُدمج من الافتراضيات، لا تُحترم كقاعدة موقع.
        assert_eq!(
            get_cookie_control_type(
                wildcard_lookup(ContentSetting::Block),
                wildcard_lookup(ContentSetting::Block),
                allow_all
            ),
            ControlType::Allow
        );
        // دمج جزئي: عامة محددة وطرف أول افتراضي يأخذ من الافتراضيات.
        assert_eq!(
            get_cookie_control_type(lookup(ContentSetting::Block), no_rule, allow_all),
            ControlType::BlockThirdParty
        );
        // ManagedPrefOverridesBlockAllCookies: سياسة سماح تلغي حجب الموقع،
        // لكن حجب الطرف الثالث الافتراضي يبقى.
        let managed_allow = CookieDefaults {
            managed_by_policy: true,
            ..block_3p
        };
        assert_eq!(
            get_cookie_control_type(
                lookup(ContentSetting::Block),
                lookup(ContentSetting::Block),
                managed_allow
            ),
            ControlType::BlockThirdParty
        );
        // ManagedPrefOverridesBlockThirdPartyCookies: سياسة حجب تلغي القياسي.
        let managed_block = CookieDefaults {
            managed_by_policy: true,
            ..block_all
        };
        assert_eq!(
            get_cookie_control_type(
                lookup(ContentSetting::Block),
                lookup(ContentSetting::Allow),
                managed_block
            ),
            ControlType::Block
        );
    }

    // يعكس SetCookieControlType_Default وForOrigin في جزئهما النقي.
    #[test]
    fn cookie_control_set_decisions() {
        // تسجيل P3A أول فعل قبل أي كتابة كما في الأصل (عيب-04).
        // افتراضي سماح: تسجيل ثم COOKIES Allow ووضع Off.
        let plan = set_cookie_control_type(ControlType::Allow, SiteUrl::empty(), None);
        let actions: Vec<_> = plan.actions().collect();
        assert_eq!(
            actions,
            vec![
                SettingAction::RecordShieldsUsageP3a(ShieldsIconUsage::ChangedPerSiteShields),
                SettingAction::SetDefaultContentSetting {
                    target: SettingTarget::Cookies,
                    setting: ContentSetting::Allow,
                },
                SettingAction::SetCookieControlsMode(CookieControlsMode::Off),
            ]
        );
        // افتراضي حجب: COOKIES Block وقلبة Off ثم BlockThirdParty.
        for control_type in [ControlType::Block, ControlType::BlockThirdParty] {
            let plan = set_cookie_control_type(control_type, SiteUrl::empty(), None);
            let actions: Vec<_> = plan.actions().collect();
            assert_eq!(actions.len(), 4);
            assert_eq!(
                actions[2],
                SettingAction::SetCookieControlsMode(CookieControlsMode::Off)
            );
            assert_eq!(
                actions[3],
                SettingAction::SetCookieControlsMode(CookieControlsMode::BlockThirdParty)
            );
        }
        let plan = set_cookie_control_type(ControlType::Block, SiteUrl::empty(), None);
        assert!(matches!(
            plan.actions().nth(1),
            Some(SettingAction::SetDefaultContentSetting {
                setting: ContentSetting::Block,
                ..
            })
        ));
        let plan = set_cookie_control_type(ControlType::BlockThirdParty, SiteUrl::empty(), None);
        assert!(matches!(
            plan.actions().nth(1),
            Some(SettingAction::SetDefaultContentSetting {
                setting: ContentSetting::Allow,
                ..
            })
        ));

        // لموقع www.cnn.com بنطاق cnn.com: تسجيل ثم referrers
        // ثم قاعدتا الكوكيز.
        let site = url("https", "www.cnn.com");
        let plan = set_cookie_control_type(ControlType::BlockThirdParty, site, Some("cnn.com"));
        let actions: Vec<_> = plan.actions().collect();
        assert_eq!(actions.len(), 4);
        assert_eq!(
            actions[0],
            SettingAction::RecordShieldsUsageP3a(ShieldsIconUsage::ChangedPerSiteShields)
        );
        assert!(matches!(
            actions[1],
            SettingAction::SetContentSetting {
                target: SettingTarget::Shields(ShieldsContentType::BraveReferrers),
                setting: ContentSetting::Block,
                ..
            }
        ));
        assert!(matches!(
            actions[2],
            SettingAction::SetContentSetting {
                target: SettingTarget::Shields(ShieldsContentType::BraveCookies),
                primary: ContentPattern::WILDCARD,
                setting: ContentSetting::Block,
                ..
            }
        ));
        assert!(matches!(
            actions[3],
            SettingAction::SetContentSetting {
                target: SettingTarget::Shields(ShieldsContentType::BraveCookies),
                primary: ContentPattern {
                    host: HostPattern::DomainWildcard("cnn.com"),
                    ..
                },
                setting: ContentSetting::Allow,
                ..
            }
        ));
        // سماح لموقع: مسح استثناء الطرف الأول ثم قاعدة عامة Allow.
        let plan = set_cookie_control_type(ControlType::Allow, site, Some("cnn.com"));
        let actions: Vec<_> = plan.actions().collect();
        assert!(matches!(
            actions[1],
            SettingAction::SetContentSetting {
                setting: ContentSetting::Allow,
                ..
            }
        ));
        assert!(matches!(
            actions[2],
            SettingAction::SetContentSetting {
                setting: ContentSetting::Default,
                ..
            }
        ));
        assert!(matches!(
            actions[3],
            SettingAction::SetContentSetting {
                primary: ContentPattern::WILDCARD,
                setting: ContentSetting::Allow,
                ..
            }
        ));
        // نمط غير صالح: لا شيء.
        assert!(set_cookie_control_type(ControlType::Allow, url("http", ""), None).is_empty());
    }

    #[test]
    #[should_panic(expected = "Invalid ControlType for cookies")]
    fn cookie_control_default_type_notreached() {
        let _ = set_cookie_control_type(ControlType::Default, SiteUrl::empty(), None);
    }

    // يعكس SetFingerprintingControlType_* وGetFingerprintingControlType_ManagedPref
    // في جزئها النقي.
    #[test]
    fn fingerprinting_decisions() {
        let brave = url("http", "brave.com");
        let p3a = FingerprintingP3aInputs {
            prev_setting: ControlType::Default,
            web_setting_is_none: false,
            primary_pattern_matches_all_hosts: false,
            source_is_remote_list: false,
            global_setting: ControlType::Default,
        };
        for (control_type, expected) in [
            (ControlType::Allow, ContentSetting::Allow),
            (ControlType::Block, ContentSetting::Block),
            (ControlType::Default, ContentSetting::Ask),
            (ControlType::BlockThirdParty, ContentSetting::Ask),
        ] {
            let plan = set_fingerprinting_control_type(control_type, brave, false, p3a);
            assert!(matches!(
                plan.actions().next(),
                Some(SettingAction::SetContentSetting {
                    target: SettingTarget::Shields(ShieldsContentType::BraveFingerprintingV2),
                    setting,
                    ..
                }) if setting == expected
            ));
            // كتابة ثم استعمال ثم عدّادات بتغيير؛ قيمة التسجيل
            // مطبعة BlockThirdParty -> Default كما في الأصل.
            let recorded = if control_type == ControlType::BlockThirdParty {
                ControlType::Default
            } else {
                control_type
            };
            assert_eq!(
                plan.actions().collect::<Vec<_>>()[1..],
                [
                    SettingAction::RecordShieldsUsageP3a(ShieldsIconUsage::ChangedPerSiteShields),
                    SettingAction::RecordShieldsDomainSettingCountsWithChange {
                        is_fingerprint: true,
                        global_setting: ControlType::Default,
                        prev_setting: Some(ControlType::Default),
                        new_setting: recorded,
                    },
                ]
            );
        }
        // عام: إعداد بصمة ثم عدّادات، وwas_default من مصدر
        // kRemoteList وحده يجعل prev فارغًا لموقع.
        let plan = set_fingerprinting_control_type(
            ControlType::BlockThirdParty,
            SiteUrl::empty(),
            false,
            p3a,
        );
        assert_eq!(
            plan.actions().collect::<Vec<_>>()[1..],
            [
                SettingAction::RecordShieldsUsageP3a(ShieldsIconUsage::ChangedPerSiteShields),
                SettingAction::RecordShieldsFingerprintSetting(ControlType::Default),
                SettingAction::RecordShieldsDomainSettingCounts {
                    is_fingerprint: true,
                    global_setting: ControlType::Default,
                },
            ]
        );
        let plan = set_fingerprinting_control_type(
            ControlType::Allow,
            brave,
            false,
            FingerprintingP3aInputs {
                source_is_remote_list: true,
                ..p3a
            },
        );
        assert!(matches!(
            plan.actions().nth(2),
            Some(SettingAction::RecordShieldsDomainSettingCountsWithChange {
                prev_setting: None,
                ..
            })
        ));
        // off-the-record: كتابة بلا أي تسجيل.
        let plan = set_fingerprinting_control_type(ControlType::Allow, brave, true, p3a);
        assert_eq!(plan.len(), 1);

        // بلا وضع صارم: Block المخزنة تُقرأ Default.
        assert_eq!(
            get_fingerprinting_control_type(ContentSetting::Default, false),
            ControlType::Default
        );
        assert_eq!(
            get_fingerprinting_control_type(ContentSetting::Ask, false),
            ControlType::Default
        );
        assert_eq!(
            get_fingerprinting_control_type(ContentSetting::Block, false),
            ControlType::Default
        );
        assert_eq!(
            get_fingerprinting_control_type(ContentSetting::Allow, false),
            ControlType::Allow
        );
        // مع الوضع الصارم: Block تبقى Block.
        assert_eq!(
            get_fingerprinting_control_type(ContentSetting::Block, true),
            ControlType::Block
        );
        assert_eq!(
            get_fingerprinting_control_type(ContentSetting::Ask, true),
            ControlType::Default
        );
        assert_eq!(
            get_fingerprinting_control_type(ContentSetting::Allow, true),
            ControlType::Allow
        );
    }

    // يعكس GetHttpsUpgradeControlType_ManagedPref ومنطق setter/الترقية.
    #[test]
    fn https_upgrade_decisions() {
        let brave = url("http", "brave.com");
        assert_eq!(
            get_https_upgrade_control_type(ContentSetting::Allow, SiteUrl::empty()),
            ControlType::Allow
        );
        assert_eq!(
            get_https_upgrade_control_type(ContentSetting::Allow, brave),
            ControlType::Allow
        );
        assert_eq!(
            get_https_upgrade_control_type(ContentSetting::Block, brave),
            ControlType::Block
        );
        assert_eq!(
            get_https_upgrade_control_type(ContentSetting::Ask, brave),
            ControlType::BlockThirdParty
        );
        assert_eq!(
            get_https_upgrade_control_type(ContentSetting::Default, brave),
            ControlType::Default
        );
        // غير HTTP(S): Allow مهما كانت القيمة.
        assert_eq!(
            get_https_upgrade_control_type(ContentSetting::Block, url("chrome", "preferences")),
            ControlType::Allow
        );

        for (control_type, expected) in [
            (ControlType::Allow, ContentSetting::Allow),
            (ControlType::Block, ContentSetting::Block),
            (ControlType::BlockThirdParty, ContentSetting::Ask),
        ] {
            let plan = set_https_upgrade_control_type(control_type, brave);
            let actions: Vec<_> = plan.actions().collect();
            assert_eq!(actions.len(), 4);
            assert!(matches!(
                actions[0],
                SettingAction::SetContentSetting {
                    target: SettingTarget::Shields(ShieldsContentType::BraveHttpsUpgrade),
                    setting,
                    ..
                } if setting == expected
            ));
            assert_eq!(
                actions[1],
                SettingAction::ClearHttpsWebsiteSetting {
                    target: SettingTarget::HttpAllowed,
                    host: "brave.com",
                }
            );
            // تسجيلا P3A بعد الكتابتين بترتيب الأصل (عيب-04).
            assert_eq!(
                actions[2],
                SettingAction::RecordShieldsUsageP3a(ShieldsIconUsage::ChangedPerSiteShields)
            );
            assert_eq!(actions[3], SettingAction::RecordHttpsUpgradeSettingP3a);
        }
        // الافتراضي العام يمسح خريطة الاحتياط كلها.
        let plan = set_https_upgrade_control_type(ControlType::Block, SiteUrl::empty());
        assert!(matches!(
            plan.actions().nth(1),
            Some(SettingAction::ClearSettingsForOneType {
                target: SettingTarget::HttpAllowed
            })
        ));
        // غير HTTP(S): لا كتابة.
        assert!(
            set_https_upgrade_control_type(ControlType::Block, url("ftp", "brave.com")).is_empty()
        );

        let base = HttpsUpgradeInputs {
            exceptions_service_available: true,
            https_by_default_enabled: true,
            shields_enabled: true,
            control_type: ControlType::BlockThirdParty,
            can_upgrade_to_https: true,
        };
        assert!(should_upgrade_to_https(base, brave));
        assert!(!should_upgrade_to_https(
            HttpsUpgradeInputs {
                can_upgrade_to_https: false,
                ..base
            },
            brave
        ));
        // الصارم يرقّي حتى مع الاستثناء.
        assert!(should_upgrade_to_https(
            HttpsUpgradeInputs {
                control_type: ControlType::Block,
                can_upgrade_to_https: false,
                ..base
            },
            brave
        ));
        assert!(!should_upgrade_to_https(
            HttpsUpgradeInputs {
                exceptions_service_available: false,
                ..base
            },
            brave
        ));
        assert!(!should_upgrade_to_https(
            HttpsUpgradeInputs {
                https_by_default_enabled: false,
                ..base
            },
            brave
        ));
        assert!(!should_upgrade_to_https(
            HttpsUpgradeInputs {
                shields_enabled: false,
                ..base
            },
            brave
        ));
        assert!(!should_upgrade_to_https(
            HttpsUpgradeInputs {
                control_type: ControlType::Allow,
                ..base
            },
            brave
        ));
        assert!(!should_upgrade_to_https(
            HttpsUpgradeInputs {
                control_type: ControlType::Default,
                ..base
            },
            brave
        ));
        assert!(!should_upgrade_to_https(base, url("ftp", "brave.com")));

        assert!(should_force_https(true, ControlType::Block));
        assert!(!should_force_https(false, ControlType::Block));
        assert!(!should_force_https(true, ControlType::BlockThirdParty));
    }

    // يعكس SetNoScriptControlType_* وGetNoScriptControlType_*.
    #[test]
    fn no_script_decisions() {
        let brave = url("http", "brave.com");
        let plan = set_no_script_control_type(ControlType::Block, brave);
        assert!(matches!(
            plan.actions().next(),
            Some(SettingAction::SetContentSetting {
                target: SettingTarget::Shields(ShieldsContentType::Javascript),
                setting: ContentSetting::Block,
                ..
            })
        ));
        let plan = set_no_script_control_type(ControlType::Allow, SiteUrl::empty());
        assert!(matches!(
            plan.actions().next(),
            Some(SettingAction::SetContentSetting {
                primary: ContentPattern::WILDCARD,
                setting: ContentSetting::Allow,
                ..
            })
        ));
        // Default تُكتب Block كما في الأصل.
        let plan = set_no_script_control_type(ControlType::Default, brave);
        assert!(matches!(
            plan.actions().next(),
            Some(SettingAction::SetContentSetting {
                setting: ContentSetting::Block,
                ..
            })
        ));

        assert_eq!(
            get_no_script_control_type(ContentSetting::Allow),
            ControlType::Allow
        );
        assert_eq!(
            get_no_script_control_type(ContentSetting::Block),
            ControlType::Block
        );
        assert_eq!(
            get_no_script_control_type(ContentSetting::Default),
            ControlType::Block
        );
        assert_eq!(
            get_no_script_control_type(ContentSetting::Ask),
            ControlType::Block
        );
    }

    #[test]
    fn reset_site_decisions() {
        let site = url("https", "www.cnn.com");
        let plan = reset_shields_settings_for_site(site, Some("cnn.com"));
        // 11 مسحًا ثم تسجيل استعمال أخيرًا بترتيب الأصل.
        assert_eq!(plan.len(), 12);
        assert_eq!(
            plan.actions().nth(11),
            Some(SettingAction::RecordShieldsUsageP3a(
                ShieldsIconUsage::ChangedPerSiteShields
            ))
        );
        let actions: Vec<_> = plan.actions().take(11).collect();
        // كل كتابات ContentSetting مسح بـDefault، وقيمة التصفية فارغة.
        for action in &actions {
            match action {
                SettingAction::SetContentSetting { setting, .. } => {
                    assert_eq!(*setting, ContentSetting::Default)
                }
                SettingAction::SetWebsiteSetting { value, .. } => assert_eq!(*value, None),
                SettingAction::ClearHttpsWebsiteSetting { host, .. } => {
                    assert_eq!(*host, "www.cnn.com")
                }
                other => panic!("unexpected reset action: {other:?}"),
            }
        }
        // ترتيب الأصل: shields, ads, trackers, cosmetic, referrers,
        // cookies x2, fingerprinting, https, http_allowed, javascript.
        let targets: Vec<_> = actions
            .iter()
            .map(|action| match action {
                SettingAction::SetContentSetting { target, .. }
                | SettingAction::SetWebsiteSetting { target, .. }
                | SettingAction::ClearHttpsWebsiteSetting { target, .. } => *target,
                _ => unreachable!(),
            })
            .collect();
        assert_eq!(
            targets,
            vec![
                SettingTarget::Shields(ShieldsContentType::BraveShields),
                SettingTarget::Shields(ShieldsContentType::BraveAds),
                SettingTarget::Shields(ShieldsContentType::BraveTrackers),
                SettingTarget::Shields(ShieldsContentType::BraveCosmeticFiltering),
                SettingTarget::Shields(ShieldsContentType::BraveReferrers),
                SettingTarget::Shields(ShieldsContentType::BraveCookies),
                SettingTarget::Shields(ShieldsContentType::BraveCookies),
                SettingTarget::Shields(ShieldsContentType::BraveFingerprintingV2),
                SettingTarget::Shields(ShieldsContentType::BraveHttpsUpgrade),
                SettingTarget::HttpAllowed,
                SettingTarget::Shields(ShieldsContentType::Javascript),
            ]
        );
        // حراس الأصل: غير HTTP(S)، فارغ، مضيف wildcard.
        assert!(reset_shields_settings_for_site(url("chrome", "preferences"), None).is_empty());
        assert!(reset_shields_settings_for_site(SiteUrl::empty(), None).is_empty());
        assert!(reset_shields_settings_for_site(url("http", "*"), None).is_empty());
        assert!(reset_shields_settings_for_site(url("http", ""), None).is_empty());
    }

    #[test]
    fn webcompat_decisions() {
        let brave = url("http", "brave.com");
        let plan = set_webcompat_enabled("BRAVE_WEBCOMPAT_LANGUAGE", true, brave);
        assert!(matches!(
            plan.actions().next(),
            Some(SettingAction::SetContentSetting {
                target: SettingTarget::Webcompat("BRAVE_WEBCOMPAT_LANGUAGE"),
                setting: ContentSetting::Allow,
                ..
            })
        ));
        let plan = set_webcompat_enabled("BRAVE_WEBCOMPAT_LANGUAGE", false, brave);
        assert!(matches!(
            plan.actions().next(),
            Some(SettingAction::SetContentSetting {
                setting: ContentSetting::Block,
                ..
            })
        ));
        assert!(set_webcompat_enabled(
            "BRAVE_WEBCOMPAT_LANGUAGE",
            true,
            url("chrome", "preferences")
        )
        .is_empty());
        // الافتراضي العام مسموح في الأصل (URL فارغ): كتابة
        // ثم تسجيل.
        assert_eq!(
            set_webcompat_enabled("BRAVE_WEBCOMPAT_LANGUAGE", true, SiteUrl::empty()).len(),
            2
        );

        assert!(is_webcompat_enabled(ContentSetting::Allow, brave));
        assert!(!is_webcompat_enabled(ContentSetting::Block, brave));
        assert!(!is_webcompat_enabled(ContentSetting::Default, brave));
        assert!(!is_webcompat_enabled(
            ContentSetting::Allow,
            url("chrome", "preferences")
        ));
        assert!(is_webcompat_enabled(
            ContentSetting::Allow,
            SiteUrl::empty()
        ));
    }

    #[test]
    fn farbling_level_decisions() {
        assert_eq!(
            get_farbling_level(false, true, ControlType::Block),
            FarblingLevel::Off
        );
        assert_eq!(
            get_farbling_level(true, false, ControlType::Block),
            FarblingLevel::Off
        );
        // حراس feature/Shields قبل switch: BlockThirdParty هنا لا تنهار.
        assert_eq!(
            get_farbling_level(false, true, ControlType::BlockThirdParty),
            FarblingLevel::Off
        );
        assert_eq!(
            get_farbling_level(true, false, ControlType::BlockThirdParty),
            FarblingLevel::Off
        );
        assert_eq!(
            get_farbling_level(true, true, ControlType::Allow),
            FarblingLevel::Off
        );
        assert_eq!(
            get_farbling_level(true, true, ControlType::Block),
            FarblingLevel::Maximum
        );
        assert_eq!(
            get_farbling_level(true, true, ControlType::Default),
            FarblingLevel::Balanced
        );
        // قيم mojom الرقمية.
        assert_eq!(FarblingLevel::Off as i32, 0);
        assert_eq!(FarblingLevel::Balanced as i32, 1);
        assert_eq!(FarblingLevel::Maximum as i32, 2);
    }

    #[test]
    #[should_panic(expected = "never returns")]
    fn farbling_level_block_third_party_notreached() {
        let _ = get_farbling_level(true, true, ControlType::BlockThirdParty);
    }

    #[test]
    fn pattern_validity_boundaries_review() {
        // عيب-03: مضيف/نطاق فارغ غير صالح ولا يطابق شيئًا،
        // وscheme غريب غير صالح، و`*` scheme wildcard.
        assert!(!HostPattern::Host("").is_valid());
        assert!(!HostPattern::DomainWildcard("").is_valid());
        assert!(!HostPattern::Host("").matches_host(""));
        assert!(!HostPattern::DomainWildcard("").matches_host(""));
        assert!(!HostPattern::DomainWildcard("").matches_host("brave.com"));
        let bad_scheme = ContentPattern {
            scheme: "HTTPS",
            host: HostPattern::Host("brave.com"),
        };
        assert!(!bad_scheme.is_valid());
        assert!(!bad_scheme.matches(url("https", "brave.com")));
        let star_scheme = ContentPattern {
            scheme: "*",
            host: HostPattern::Host("brave.com"),
        };
        assert!(star_scheme.is_valid());
        assert!(star_scheme.matches(url("ftp", "brave.com")));
        assert!(!star_scheme.matches(url("ftp", "sub.brave.com")));
    }

    #[cfg(debug_assertions)]
    #[test]
    #[should_panic(expected = "empty spec or valid URL")]
    fn pattern_from_url_invalid_death_in_debug() {
        // DCHECK CreateHostPattern: غير الفارغ يجب أن يكون صالحًا.
        let _ = pattern_from_url(SiteUrl::invalid("http", "brave.com"));
    }

    #[test]
    fn standalone_pref_helpers_review() {
        // عيب-05: الدوال الثلاث الأخيرة ومساعدتا feature/pref
        // بأسماء prefs الحرفية.
        assert_eq!(PREF_REDUCE_LANGUAGE_ENABLED, "brave.reduce_language");
        assert!(is_reduce_language_enabled_for_profile(true, true));
        assert!(!is_reduce_language_enabled_for_profile(false, true));
        assert!(!is_reduce_language_enabled_for_profile(true, false));
        assert!(is_show_strict_fingerprinting_mode_enabled(true));
        assert!(!is_show_strict_fingerprinting_mode_enabled(false));
        assert_eq!(
            PREF_AD_BLOCK_DEVELOPER_MODE,
            "brave.ad_block.developer_mode"
        );
        assert!(is_developer_mode_enabled(true));
        assert!(!is_developer_mode_enabled(false));
        assert_eq!(
            PREF_ALLOW_ELEMENT_BLOCKER_IN_PRIVATE_MODE,
            "brave.allow_element_blocker_in_private_mode"
        );
        let plan = set_allow_element_blocker_in_private_mode_enabled(true);
        assert_eq!(
            plan.actions().collect::<Vec<_>>(),
            vec![SettingAction::SetBooleanPref {
                key: "brave.allow_element_blocker_in_private_mode",
                value: true,
            }]
        );
        assert!(get_allow_element_blocker_in_private_mode_enabled(true));
        assert!(!get_allow_element_blocker_in_private_mode_enabled(false));
        // قيم ShieldsIconUsage لhistogram الاستعمال.
        assert_eq!(ShieldsIconUsage::NeverClicked as i32, 0);
        assert_eq!(ShieldsIconUsage::Clicked as i32, 1);
        assert_eq!(ShieldsIconUsage::ShutOffShields as i32, 2);
        assert_eq!(ShieldsIconUsage::ChangedPerSiteShields as i32, 3);
        assert_eq!(ShieldsIconUsage::Size as i32, 4);
    }

    // عقد سعة WritePlan (SPEC بند 20؛ جرد مواضع الإيقاف صف
    // shields site.rs:520): كل خطة مرصودة داخل السعة، وعدد
    // أفعالها المعدودة يساوي len (لا فعل ساقط داخل السعة).
    fn observe_plan<const N: usize>(plan: &WritePlan<'_, N>, max: &mut usize) {
        assert!(plan.len() <= N, "len {} exceeds capacity {N}", plan.len());
        assert_eq!(plan.actions().count(), plan.len());
        *max = (*max).max(plan.len());
    }

    // مسح فروع مدخلات كل setter عام يرجع WritePlan: أقصى
    // دفعات كل setter عبر كل فئات مدخلاته يساوي سعته المعلنة
    // N بالضبط (سعة مشدودة لا فائض ولا نقص)، فلا فرع يدفع
    // أكثر من N — وفي debug أي تجاوز كان سيُنهي هذا الاختبار
    // نفسه بـdebug_assert في push. فئات URL: فارغ (افتراضي
    // عام)، موقع HTTP(S)، مضيف فارغ (نمط غير صالح)، مضيف
    // wildcard، غير HTTP(S). الاستثناءات الوحيدة من المسح هي
    // فروع موت أصلية لا فروع خطة: NOTREACHED/DCHECK الأصل
    // (مضيف wildcard في set_brave_shields_enabled تحت
    // DCHECK، وقيم ControlType الممنوعة بـDCHECK في setters
    // الإعلانات/التصفية/HTTPS/السكربتات، وURL غير صالح
    // الصلاحية في pattern_from_url) تُستبعد في debug حيث
    // تموت كما الأصل — وموتها مغطى باختبارات should_panic
    // القائمة — وتدخل المسح في release حيث يكمل الأصل
    // ويرجع خطة. Default في الكوكيز NOTREACHED في الوضعين
    // كما الأصل فيُستبعد دائمًا (موته مغطى قائمًا).
    #[test]
    fn write_plan_capacities_cover_every_setter_branch() {
        let control_types = [
            ControlType::Allow,
            ControlType::Block,
            ControlType::BlockThirdParty,
            ControlType::Default,
        ];
        let content_settings = [
            ContentSetting::Default,
            ContentSetting::Allow,
            ContentSetting::Block,
            ContentSetting::Ask,
        ];
        let bools = [false, true];
        let domains = [None, Some("cnn.com"), Some("")];
        let mut urls = vec![
            SiteUrl::empty(),
            url("https", "brave.com"),
            url("http", "www.cnn.com"),
            url("https", ""),
            url("https", "*"),
            url("chrome", "preferences"),
        ];
        if !cfg!(debug_assertions) {
            urls.extend([
                SiteUrl::invalid("https", "brave.com"),
                SiteUrl::invalid("https", ""),
                SiteUrl::invalid("chrome", "preferences"),
            ]);
        }

        // set_brave_shields_enabled: سعة 2.
        let mut max = 0;
        for enable in bools {
            for site in &urls {
                // NOTREACHED تحت DCHECK في الأصل (debug فقط).
                if cfg!(debug_assertions) && site.host == "*" {
                    continue;
                }
                for off_the_record in bools {
                    for default_setting in content_settings {
                        observe_plan(
                            &set_brave_shields_enabled(
                                enable,
                                *site,
                                off_the_record,
                                default_setting,
                            ),
                            &mut max,
                        );
                    }
                }
            }
        }
        assert_eq!(max, 2, "set_brave_shields_enabled max pushes vs N=2");

        // set_ad_control_type: سعة 3. BlockThirdParty/Default
        // ممنوعان بـDCHECK في الأصل (debug فقط).
        let mut max = 0;
        for control_type in control_types {
            if cfg!(debug_assertions)
                && matches!(
                    control_type,
                    ControlType::BlockThirdParty | ControlType::Default
                )
            {
                continue;
            }
            for site in &urls {
                observe_plan(&set_ad_control_type(control_type, *site), &mut max);
            }
        }
        assert_eq!(max, 3, "set_ad_control_type max pushes vs N=3");

        // set_cosmetic_filtering_control_type: سعة 4 (أقصاها
        // افتراضي عام بلا off-the-record: كتابة + 3 تسجيلات).
        // Default ممنوع بـDCHECK في الأصل (debug فقط).
        let mut max = 0;
        for control_type in control_types {
            if cfg!(debug_assertions) && control_type == ControlType::Default {
                continue;
            }
            for site in &urls {
                for off_the_record in bools {
                    for prev_setting in control_types {
                        for web_setting_is_none in bools {
                            for primary_pattern_matches_all_hosts in bools {
                                for global_setting in control_types {
                                    observe_plan(
                                        &set_cosmetic_filtering_control_type(
                                            control_type,
                                            *site,
                                            off_the_record,
                                            CosmeticFilteringP3aInputs {
                                                prev_setting,
                                                web_setting_is_none,
                                                primary_pattern_matches_all_hosts,
                                                global_setting,
                                            },
                                        ),
                                        &mut max,
                                    );
                                }
                            }
                        }
                    }
                }
            }
        }
        assert_eq!(
            max, 4,
            "set_cosmetic_filtering_control_type max pushes vs N=4"
        );

        // set_cookie_control_type: سعة 4 (أقصاها افتراضي عام
        // حاجب بقلبة pref، أو موقع بقاعدتيه وreferrers).
        // Default NOTREACHED في الأصل في الوضعين.
        let mut max = 0;
        for control_type in control_types {
            if control_type == ControlType::Default {
                continue;
            }
            for site in &urls {
                for domain in domains {
                    observe_plan(
                        &set_cookie_control_type(control_type, *site, domain),
                        &mut max,
                    );
                }
            }
        }
        assert_eq!(max, 4, "set_cookie_control_type max pushes vs N=4");

        // set_fingerprinting_control_type: سعة 4 (أقصاها
        // افتراضي عام بلا off-the-record: كتابة + 3 تسجيلات).
        let mut max = 0;
        for control_type in control_types {
            for site in &urls {
                for off_the_record in bools {
                    for prev_setting in control_types {
                        for web_setting_is_none in bools {
                            for primary_pattern_matches_all_hosts in bools {
                                for source_is_remote_list in bools {
                                    for global_setting in control_types {
                                        observe_plan(
                                            &set_fingerprinting_control_type(
                                                control_type,
                                                *site,
                                                off_the_record,
                                                FingerprintingP3aInputs {
                                                    prev_setting,
                                                    web_setting_is_none,
                                                    primary_pattern_matches_all_hosts,
                                                    source_is_remote_list,
                                                    global_setting,
                                                },
                                            ),
                                            &mut max,
                                        );
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        assert_eq!(max, 4, "set_fingerprinting_control_type max pushes vs N=4");

        // set_https_upgrade_control_type: سعة 4 (كتابة + مسح
        // احتياط + تسجيلان). Default ممنوع بـDCHECK في
        // الأصل ويسقط لفرع Default في release.
        let mut max = 0;
        for control_type in control_types {
            if cfg!(debug_assertions) && control_type == ControlType::Default {
                continue;
            }
            for site in &urls {
                observe_plan(
                    &set_https_upgrade_control_type(control_type, *site),
                    &mut max,
                );
            }
        }
        assert_eq!(max, 4, "set_https_upgrade_control_type max pushes vs N=4");

        // set_no_script_control_type: سعة 2. BlockThirdParty
        // ممنوع بـDCHECK في الأصل (debug فقط).
        let mut max = 0;
        for control_type in control_types {
            if cfg!(debug_assertions) && control_type == ControlType::BlockThirdParty {
                continue;
            }
            for site in &urls {
                observe_plan(&set_no_script_control_type(control_type, *site), &mut max);
            }
        }
        assert_eq!(max, 2, "set_no_script_control_type max pushes vs N=2");

        // reset_shields_settings_for_site: سعة 12 (11 مسحًا —
        // منها حلقة الأنواع الثلاثة — + تسجيل أخير) مهما كان
        // النطاق المسجل.
        let mut max = 0;
        for site in &urls {
            for domain in domains {
                observe_plan(&reset_shields_settings_for_site(*site, domain), &mut max);
            }
        }
        assert_eq!(
            max, 12,
            "reset_shields_settings_for_site max pushes vs N=12"
        );

        // set_webcompat_enabled: سعة 2.
        let mut max = 0;
        for enabled in bools {
            for site in &urls {
                observe_plan(
                    &set_webcompat_enabled("BRAVE_WEBCOMPAT_LANGUAGE", enabled, *site),
                    &mut max,
                );
            }
        }
        assert_eq!(max, 2, "set_webcompat_enabled max pushes vs N=2");

        // set_allow_element_blocker_in_private_mode_enabled:
        // سعة 1 بلا أي شرط.
        let mut max = 0;
        for value in bools {
            observe_plan(
                &set_allow_element_blocker_in_private_mode_enabled(value),
                &mut max,
            );
        }
        assert_eq!(
            max, 1,
            "set_allow_element_blocker_in_private_mode_enabled max pushes vs N=1"
        );
    }

    #[cfg(debug_assertions)]
    #[test]
    #[should_panic(expected = "WritePlan capacity exceeded")]
    fn write_plan_push_overflow_death_in_debug() {
        // كسر invariant داخلي يُكشف في debug؛ لا مقابل إيقاف
        // لهذا التجريد في الأصل (SPEC بند 20).
        let mut plan: WritePlan<'_, 1> = WritePlan::empty();
        plan.push(SettingAction::RecordHttpsUpgradeSettingP3a);
        plan.push(SettingAction::DumpWithoutCrashing);
    }

    #[cfg(not(debug_assertions))]
    #[test]
    fn write_plan_push_overflow_drops_excess_in_release() {
        // إنتاجيًا لا إنهاء: يُسقط الفعل الزائد وحده موثقًا
        // في push، والتسلسل السابق وlen يبقيان كما هما.
        let mut plan: WritePlan<'_, 1> = WritePlan::empty();
        plan.push(SettingAction::RecordHttpsUpgradeSettingP3a);
        plan.push(SettingAction::DumpWithoutCrashing);
        assert_eq!(plan.len(), 1);
        assert_eq!(
            plan.actions().collect::<Vec<_>>(),
            vec![SettingAction::RecordHttpsUpgradeSettingP3a]
        );
    }

    #[test]
    fn types_are_small_and_copy() {
        assert!(std::mem::size_of::<ContentSetting>() <= 4);
        assert!(std::mem::size_of::<SiteUrl<'_>>() <= 40);
        // أحجام على x86_64: النمط 40 بايت. حجم العملية والخطة
        // كبرا بأفعال P3A المرتبة (عيب-04) — الاحتفاظ بالقدرة
        // أولًا (SPEC بند 18) والحجم يُقاس لا يُختصر به سلوك.
        assert_eq!(std::mem::size_of::<ContentPattern<'_>>(), 40);
        assert!(std::mem::size_of::<SettingAction<'_>>() <= 160);
        assert!(std::mem::size_of::<WritePlan<'_, 12>>() <= 2048);
    }
}
