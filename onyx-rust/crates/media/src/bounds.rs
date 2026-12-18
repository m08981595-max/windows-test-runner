// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! حدود Chromium المشتركة لوحدات هذه الحزمة — ليست ترجمة
//! لملف Brave واحد، بل أنواع وواجهات بأسماء الأصل للأنواع
//! التي تستدعيها الوحدات المترجمة من Chromium (ليست في
//! لقطة brave-core، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b`):
//! `PrefService`/`PrefRegistrySimple` (`components/prefs/`)،
//! و`permissions::PermissionDecision` و`RequestType`
//! (`components/permissions/`)، و`update_client::CrxUpdateItem`
//! و`ComponentState` (`components/update_client/`)،
//! و`gfx::Size`/`SizeF` (`ui/gfx/geometry/`)،
//! و`SkBitmap`/`SkImageInfo` (Skia)،
//! و`base::ReadOnlySharedMemoryRegion` (`base/memory/`)،
//! وثابتا `printing::kPointsPerInch` و`kDefaultPdfDpi`
//! (`printing/units.h`؛ قيمتاهما 72 و300 كما يوثّقهما تعليق
//! `services/printing/pdf_to_bitmap_converter.cc` نفسه:
//! النقطة 1/72 بوصة والتكبير من 72 إلى 300 dpi).
//! لا تنفيذ مخترع لسلوك Chromium هنا: العمليات المعلنة هي
//! فقط ما تستدعيه الوحدات المترجمة، والتنفيذ الحقيقي عند
//! حد الربط بـChromium. بدائل الاختبار في وحدات الاختبار.
//!
//! عيوب مطابقة صريحة في هذا الحد (انظر
//! `docs/WAVE10-MEDIA-AR.md`):
//! - أعلام البناء في الأصل وقت ترجمة (`BUILDFLAG(IS_LINUX)`
//!   و`IS_ANDROID` و`ARCH_CPU_X86_64` و
//!   `ENABLE_WIDEVINE_CDM_COMPONENT`)؛ هنا [`BuildFlags`]
//!   قيمة صريحة تمرَّر للدوال حتى تُختبر كل الفروع، وعند
//!   الربط تُثبَّت قيمتها على المنصة الفعلية (MEDIA-07).
//! - `PermissionDecision` في الأصل قيم أكثر (إلغاء/تجاهل)؛
//!   الوحدات المترجمة لا تميّز إلا `kAllow` و`kDeny`
//!   وكل ما عداهما فرع «Cancelled» واحد، فجُمع في
//!   [`PermissionDecision::Other`] (MEDIA-15). وكذلك
//!   `RequestType` لا يُميَّز منه إلا `kWidevine`.
//! - `GURL` وتنسيق الأصل للعرض الأمني
//!   (`FormatUrlForSecurityDisplay` و
//!   `DeprecatedGetOriginAsURL` و
//!   `GetLastCommittedOriginAsURL`) عند حد الربط؛ هنا
//!   نصوص أصل جاهزة (MEDIA-16).
//! - معرّفات موارد grit الرقمية ليست في اللقطة؛
//!   [`WidevineResourceId`] أسماء `IDS_...` فقط (MEDIA-06).

/// أعلام بناء المنصة كما ترد في فروع `BUILDFLAG` بالأصل.
/// في الأصل وقت ترجمة؛ هنا قيمة صريحة (انظر رأس الملف).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BuildFlags {
    /// `BUILDFLAG(IS_LINUX)`.
    pub is_linux: bool,
    /// `BUILDFLAG(IS_ANDROID)`.
    pub is_android: bool,
    /// `defined(ARCH_CPU_X86_64)`.
    pub arch_cpu_x86_64: bool,
    /// `BUILDFLAG(ENABLE_WIDEVINE_CDM_COMPONENT)`.
    pub enable_widevine_cdm_component: bool,
    /// `BUILDFLAG(BUNDLE_WIDEVINE_CDM)`.
    pub bundle_widevine_cdm: bool,
}

impl BuildFlags {
    /// القيم التي يؤكدها اختبار الأصل `WidevineBuildFlag.FlagTest`
    /// (`browser/widevine/widevine_cdm_component_installer_unittest.cc`):
    /// «We don't bundle. Only use widevine as a component» —
    /// `BUNDLE_WIDEVINE_CDM` خطأ و`ENABLE_WIDEVINE_CDM_COMPONENT`
    /// صواب. ذلك الهدف يُبنى فقط حين يكون الثاني مفعّلًا
    /// (`browser/widevine/BUILD.gn`، هدف `unittests`)، فهذه
    /// ليست قيمة كل منصة (MEDIA-07). بقية الحقول للمنصة
    /// المكتبية غير Linux وغير Android بمعمارية x86_64.
    pub const BRAVE_COMPONENT_CONFIG: Self = Self {
        is_linux: false,
        is_android: false,
        arch_cpu_x86_64: true,
        enable_widevine_cdm_component: true,
        bundle_widevine_cdm: false,
    };
}

/// حد `PrefService` بقدر ما تستعمله الوحدات المترجمة:
/// قراءة وكتابة pref منطقي (`GetBoolean`/`SetBoolean`).
/// التخزين والسياسات والإشعارات عند حد الربط.
pub trait PrefService {
    /// يقابل `PrefService::GetBoolean(name)`.
    fn get_boolean(&self, name: &str) -> bool;
    /// يقابل `PrefService::SetBoolean(name, value)`.
    fn set_boolean(&mut self, name: &str, value: bool);
}

/// حد `PrefRegistrySimple` بقدر المستعمل:
/// `RegisterBooleanPref(name, default_value)`.
pub trait PrefRegistrySimple {
    /// يقابل `PrefRegistrySimple::RegisterBooleanPref`.
    fn register_boolean_pref(&mut self, name: &str, default_value: bool);
}

/// يقابل `permissions::PermissionDecision` بقدر ما تميّزه
/// الوحدات المترجمة: `kAllow` و`kDeny`، وكل قيمة أخرى
/// (إلغاء/تجاهل) فرع واحد (MEDIA-15).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PermissionDecision {
    /// `PermissionDecision::kAllow`.
    Allow,
    /// `PermissionDecision::kDeny`.
    Deny,
    /// كل قيمة أخرى؛ تعليق الأصل عليها «Cancelled».
    Other,
}

/// يقابل `permissions::RequestType` بقدر ما تميّزه الوحدات
/// المترجمة: `kWidevine` فقط، وما عداه مجمّع (MEDIA-15).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RequestType {
    /// `permissions::RequestType::kWidevine`.
    Widevine,
    /// كل نوع طلب آخر.
    Other,
}

/// يقابل `update_client::ComponentState` بقدر ما تميّزه
/// الوحدات المترجمة: `kUpdated` فقط.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ComponentState {
    /// `update_client::ComponentState::kUpdated`.
    Updated,
    /// كل حالة أخرى.
    Other,
}

/// يقابل `update_client::CrxUpdateItem` بقدر الحقلين
/// اللذين تقرأهما الوحدات المترجمة: `state` و`id`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CrxUpdateItem {
    /// `item.state`.
    pub state: ComponentState,
    /// `item.id` — معرّف المكوّن.
    pub id: String,
}

/// أسماء موارد grit التي تستعملها وحدات Widevine، من
/// `app/brave_generated_resources.grd` (خارج نطاق هذا
/// المسار) كما ترد في `widevine_utils.cc` و
/// `widevine_permission_request.cc`. القيم الرقمية يولّدها
/// grit وليست في اللقطة، والنصوص المترجمة عند حد الربط
/// (MEDIA-06).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WidevineResourceId {
    /// `IDS_WIDEVINE_PERMISSION_REQUEST_TEXT_FRAGMENT`.
    PermissionRequestTextFragment,
    /// `IDS_WIDEVINE_PERMISSION_REQUEST_TEXT_FRAGMENT_INSTALL`
    /// (Linux فقط في الأصل).
    PermissionRequestTextFragmentInstall,
    /// `IDS_WIDEVINE_PERMISSION_REQUEST_TEXT_FRAGMENT_RESTART_BROWSER`
    /// (Linux فقط في الأصل).
    PermissionRequestTextFragmentRestartBrowser,
    /// `IDS_WIDEVINE_PERMISSION_REQUEST_TEXT_FRAGMENT_ANDROID`
    /// (Android فقط في الأصل؛ نصه يحمل عنصر `$1` للأصل).
    PermissionRequestTextFragmentAndroid,
    /// `IDS_WIDEVINE_INSTALL_MESSAGE`.
    InstallMessage,
    /// `IDS_WIDEVINE_PERMISSIONS_BUBBLE_FOOTNOTE_TEXT`
    /// (حاشية فقاعة الإذن؛ يستعملها تجاوز فقاعة الأذونات
    /// في `chromium_src` خارج هذا المسار).
    PermissionsBubbleFootnoteText,
    /// `IDS_WIDEVINE_PERMISSIONS_BUBBLE_LEARN_MORE`.
    PermissionsBubbleLearnMore,
    /// `IDS_PERMISSIONS_BUBBLE_SETTINGS_EXTENSIONS_LINK`
    /// (`translateable="false"` في الأصل).
    PermissionsBubbleSettingsExtensionsLink,
}

impl WidevineResourceId {
    /// اسم مورد grit كما في
    /// `app/brave_generated_resources.grd`.
    pub fn grd_name(self) -> &'static str {
        match self {
            Self::PermissionRequestTextFragment => "IDS_WIDEVINE_PERMISSION_REQUEST_TEXT_FRAGMENT",
            Self::PermissionRequestTextFragmentInstall => {
                "IDS_WIDEVINE_PERMISSION_REQUEST_TEXT_FRAGMENT_INSTALL"
            }
            Self::PermissionRequestTextFragmentRestartBrowser => {
                "IDS_WIDEVINE_PERMISSION_REQUEST_TEXT_FRAGMENT_RESTART_BROWSER"
            }
            Self::PermissionRequestTextFragmentAndroid => {
                "IDS_WIDEVINE_PERMISSION_REQUEST_TEXT_FRAGMENT_ANDROID"
            }
            Self::InstallMessage => "IDS_WIDEVINE_INSTALL_MESSAGE",
            Self::PermissionsBubbleFootnoteText => "IDS_WIDEVINE_PERMISSIONS_BUBBLE_FOOTNOTE_TEXT",
            Self::PermissionsBubbleLearnMore => "IDS_WIDEVINE_PERMISSIONS_BUBBLE_LEARN_MORE",
            Self::PermissionsBubbleSettingsExtensionsLink => {
                "IDS_PERMISSIONS_BUBBLE_SETTINGS_EXTENSIONS_LINK"
            }
        }
    }

    /// نص المصدر الإنجليزي كما في
    /// `app/brave_generated_resources.grd` (مراجعة 7،
    /// R7-MEDIA-09: الملف في اللقطة فالنصوص ليست خارجها؛
    /// القيم الرقمية والترجمات عند حد الربط، MEDIA-06).
    /// العناصر `$1`/`$2` كما الأصل.
    pub fn source_text(self) -> &'static str {
        match self {
            Self::PermissionRequestTextFragment => "Install and run Google Widevine",
            Self::PermissionRequestTextFragmentInstall => "Install Google Widevine",
            Self::PermissionRequestTextFragmentRestartBrowser => {
                "Restart browser to enable Google Widevine"
            }
            Self::PermissionRequestTextFragmentAndroid => {
                "$1 wants to play protected Google Widevine content, which \
                 requires you to allow Android system support for Widevine. \
                 By allowing, you'll agree to Google's terms of use."
            }
            Self::InstallMessage => {
                "Widevine is sometimes needed to play media on a webpage. \
                 It's a Google extension loaded from Google servers, which \
                 Brave cannot inspect. By installing, you'll agree to \
                 Google's terms of use."
            }
            Self::PermissionsBubbleFootnoteText => "$1.\nOr change later at $2.",
            Self::PermissionsBubbleLearnMore => "Learn more about Widevine",
            Self::PermissionsBubbleSettingsExtensionsLink => "brave://settings/extensions",
        }
    }
}

/// يقابل `gfx::Size` (عرض وارتفاع صحيحان).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Size {
    /// `width()`.
    pub width: i32,
    /// `height()`.
    pub height: i32,
}

/// يقابل `gfx::SizeF` (عرض وارتفاع بفاصلة عائمة `float`
/// كما الأصل).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SizeF {
    /// `width()`.
    pub width: f32,
    /// `height()`.
    pub height: f32,
}

impl SizeF {
    /// يقابل `gfx::ScaleSize(size, scale)` بمعامل واحد كما
    /// يستعمله `pdf_to_bitmap_converter.cc`.
    pub fn scale(self, scale: f32) -> Self {
        Self {
            width: self.width * scale,
            height: self.height * scale,
        }
    }

    /// يقابل `gfx::ToCeiledSize(size)`: سقف كل بُعد.
    pub fn to_ceiled_size(self) -> Size {
        Size {
            width: self.width.ceil() as i32,
            height: self.height.ceil() as i32,
        }
    }
}

/// يقابل `printing::kPointsPerInch` (`printing/units.h`)؛
/// القيمة 72 كما يوثّقها تعليق `pdf_to_bitmap_converter.cc`.
pub const K_POINTS_PER_INCH: i32 = 72;
/// يقابل `printing::kDefaultPdfDpi` (`printing/units.h`)؛
/// القيمة 300 كما يوثّقها تعليق `pdf_to_bitmap_converter.cc`
/// («Scale up the page size from 72 dpi to 300 dpi»).
pub const K_DEFAULT_PDF_DPI: i32 = 300;

/// يقابل `kBGRA_8888_SkColorType` في
/// `SkImageInfo::Make(...)` بمحوّل PDF (مراجعة 7،
/// R7-MEDIA-10: كانت القيمة في التوثيق فقط).
pub const SK_BGRA_8888_COLOR_TYPE: &str = "kBGRA_8888_SkColorType";
/// يقابل `kOpaque_SkAlphaType` في `SkImageInfo::Make(...)`
/// بمحوّل PDF.
pub const SK_OPAQUE_ALPHA_TYPE: &str = "kOpaque_SkAlphaType";

/// يقابل `SkBitmap` بقدر ما يستعمله محوّل PDF: فارغة
/// افتراضيًا (`SkBitmap()` في فروع الفشل) أو بأبعاد وبكسلات
/// `kBGRA_8888_SkColorType`/`kOpaque_SkAlphaType` كما يطلبها
/// الأصل. التخصيص والرسم الفعليان عند حد الربط بـSkia
/// وchrome_pdf (MEDIA-08).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Bitmap {
    /// عرض البكسلات؛ صفر في الفارغة.
    pub width: i32,
    /// ارتفاع البكسلات؛ صفر في الفارغة.
    pub height: i32,
    /// بايتات البكسلات كما كتبها الراسم عند حد الربط.
    pub pixels: Vec<u8>,
}

impl Bitmap {
    /// يقابل `SkBitmap()` الافتراضية الفارغة التي يعيدها
    /// الأصل في كل فرع فشل.
    pub fn empty() -> Self {
        Self::default()
    }

    /// هل هي الفارغة الافتراضية؟
    pub fn is_empty(&self) -> bool {
        self.width == 0 && self.height == 0 && self.pixels.is_empty()
    }
}

/// يقابل `base::ReadOnlySharedMemoryRegion` و
/// `ReadOnlySharedMemoryMapping` بقدر ما يستعمله محوّل
/// PDF: `Map()` قد تفشل (`IsValid()` خطأ) أو تعطي بايتات
/// PDF. الذاكرة المشتركة ونقل mojo عند حد الربط (MEDIA-08).
#[derive(Debug, Clone, Copy)]
pub struct ReadOnlySharedMemoryRegion<'a> {
    mapping: Option<&'a [u8]>,
}

impl<'a> ReadOnlySharedMemoryRegion<'a> {
    /// منطقة تصلح للخريطة إلى `bytes` (بديل اختبار/ربط).
    pub fn from_bytes(bytes: &'a [u8]) -> Self {
        Self {
            mapping: Some(bytes),
        }
    }

    /// منطقة تفشل خريطتها، كي يقابل فرع `!pdf_map.IsValid()`.
    pub fn invalid() -> Self {
        Self { mapping: None }
    }

    /// يقابل `pdf_region.Map()` ثم فحص `IsValid()` وقراءة
    /// `GetMemoryAsSpan<const uint8_t>()`: `None` عند فشل
    /// الخريطة.
    pub fn map(&self) -> Option<&'a [u8]> {
        self.mapping
    }
}

/// حد `DLOG(ERROR)` بقدر ما يستعمله محوّل PDF: رسالة
/// تشخيصية في بناءات debug. وجهتها عند حد الربط.
pub trait ErrorLog {
    /// يقابل `DLOG(ERROR) << message`.
    fn dlog_error(&mut self, message: &str);
}

#[cfg(test)]
pub(crate) mod test_support {
    use super::*;
    use std::collections::BTreeMap;

    /// بديل اختبار لـ`PrefService` بقدر المستعمل؛ يقابل دور
    /// `TestingPrefServiceSimple` في اختبارات الأصل فقط.
    #[derive(Debug, Default)]
    pub struct TestingPrefService {
        values: BTreeMap<String, bool>,
        defaults: BTreeMap<String, bool>,
    }

    impl TestingPrefService {
        pub fn new() -> Self {
            Self::default()
        }
    }

    impl PrefService for TestingPrefService {
        fn get_boolean(&self, name: &str) -> bool {
            self.values
                .get(name)
                .or_else(|| self.defaults.get(name))
                .copied()
                .unwrap_or(false)
        }

        fn set_boolean(&mut self, name: &str, value: bool) {
            self.values.insert(name.to_string(), value);
        }
    }

    impl PrefRegistrySimple for TestingPrefService {
        fn register_boolean_pref(&mut self, name: &str, default_value: bool) {
            self.defaults.insert(name.to_string(), default_value);
        }
    }

    /// بديل اختبار لـ[`ErrorLog`] يجمع الرسائل بترتيبها.
    #[derive(Debug, Default)]
    pub struct CollectingErrorLog {
        pub messages: Vec<String>,
    }

    impl ErrorLog for CollectingErrorLog {
        fn dlog_error(&mut self, message: &str) {
            self.messages.push(message.to_string());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn widevine_resource_source_texts_are_literal() {
        // مراجعة 7 (R7-MEDIA-09): نصوص grd المصدرية حرفيًا.
        let cases = [
            (
                WidevineResourceId::PermissionRequestTextFragment,
                "IDS_WIDEVINE_PERMISSION_REQUEST_TEXT_FRAGMENT",
                "Install and run Google Widevine",
            ),
            (
                WidevineResourceId::PermissionRequestTextFragmentInstall,
                "IDS_WIDEVINE_PERMISSION_REQUEST_TEXT_FRAGMENT_INSTALL",
                "Install Google Widevine",
            ),
            (
                WidevineResourceId::PermissionRequestTextFragmentRestartBrowser,
                "IDS_WIDEVINE_PERMISSION_REQUEST_TEXT_FRAGMENT_RESTART_BROWSER",
                "Restart browser to enable Google Widevine",
            ),
            (
                WidevineResourceId::PermissionsBubbleLearnMore,
                "IDS_WIDEVINE_PERMISSIONS_BUBBLE_LEARN_MORE",
                "Learn more about Widevine",
            ),
            (
                WidevineResourceId::PermissionsBubbleSettingsExtensionsLink,
                "IDS_PERMISSIONS_BUBBLE_SETTINGS_EXTENSIONS_LINK",
                "brave://settings/extensions",
            ),
        ];
        for (resource, name, text) in cases {
            assert_eq!(resource.grd_name(), name);
            assert_eq!(resource.source_text(), text);
        }
        assert!(WidevineResourceId::PermissionRequestTextFragmentAndroid
            .source_text()
            .starts_with("$1 wants to play protected Google Widevine content"));
        assert!(WidevineResourceId::InstallMessage
            .source_text()
            .contains("which Brave cannot inspect"));
        assert_eq!(
            WidevineResourceId::PermissionsBubbleFootnoteText.source_text(),
            "$1.\nOr change later at $2."
        );
    }

    #[test]
    fn skia_image_info_constants_are_literal() {
        assert_eq!(SK_BGRA_8888_COLOR_TYPE, "kBGRA_8888_SkColorType");
        assert_eq!(SK_OPAQUE_ALPHA_TYPE, "kOpaque_SkAlphaType");
    }
}
