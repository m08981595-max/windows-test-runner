//! Translate — منطق إعدادات وقرارات ترجمة الصفحات لمقابلنا
//! الخاص بنفس شكل Brave واستعماله وقدراته (SPEC بند 25):
//! خدمة ترجمتنا على نطاقنا ومفاتيحنا، لا نقطة Brave ولا
//! مفتاحها ولا وجهتها، ولا رجوع صامت لخدمة خارجية.
//!
//! مبني على ترجمة وفية إلى Rust من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)، الملفات:
//! - `components/translate/core/common/brave_translate_constants.h`
//!   (origin وسكربت ومسار static)
//! - `components/translate/core/common/brave_translate_features.h/.cc`
//!   (featureان وparam وقرارات التوفر الأربعة)
//! - `components/translate/core/common/brave_translate_switches.h`
//!   (switch اختبار وجهة خارجية في الأصل — حُذف عندنا، انظر
//!   فروق الهوية أدناه)
//! - `browser/translate/brave_translate_prefs_migration.h/.cc`
//!   (مفتاح pref الترحيل وافتراضيه ومسحه)
//! - `browser/translate/brave_translate_utils.cc`
//!   (بوابة تفعيل إضافة الترجمة)
//! - بوابات الـoverrides الصغيرة في `chromium_src/` التي تستهلك
//!   القرارات أعلاه: `translate_prefs.cc`، `translate_ui_delegate.cc`،
//!   `translate_language_list.cc`، `translate_script.cc`،
//!   `translate_util.cc`، `ranker_url_fetcher.cc`،
//!   `isolated_world_util.cc`، و`translate_bubble_view.h`
//!   (كلها تحت `chromium_src/components/translate/` عدا الأخير تحت
//!   `chromium_src/chrome/browser/ui/views/translate/`).
//!
//! ما ليس هنا صراحة: خدمة الترجمة نفسها ليست في السورس
//! أصلًا — العميل فقط. خدمتنا لم تقم على نطاقنا بعد، فوجهتها
//! الافتراضية فارغة = غير مضبوطة وفشل مغلق، ولا يُخترع نطاق
//! ولا تُستعمل وجهة Brave؛ العمل الحالي في shell بخدمة يضبطها
//! المستخدم نفسه أو مسرد محلي محدود.
//! ومحرك Chromium للترجمة (كشف اللغة، قائمة اللغات المدعومة،
//! فقاعة الترجمة، حقن السكربت) طبقة Chromium لم تُترجم بعد؛
//! البوابات هنا تأخذ نتيجة طبقة Chromium كمدخل وتطبق قرارنا
//! فوقها بنفس منطق الـoverrides الأصلية. وسكربت ترجمتنا مورد
//! JS يعمل في عالم معزول، لا منطق Rust.
//!
//! ## الأداء بعد القدرة (SPEC بند 18)
//! - الاحتفاظ بكل قدرات الأصل أولًا؛ السرعة مكسب إضافي ولا
//!   تبرر اختصار أي قدرة. الثوابت `&'static str` والحالة
//!   struct من ثلاثة `bool` والقرارات النقية `const fn` حيث
//!   لا أثر جانبي، لكن تجميع نص السكربت الكامل يخصص كما
//!   يخصص الأصل بـ`base::StrCat` لأنه قدرة أصلية.
//! - بادئة السكربت سلسلة ثابتة واحدة بهويتنا
//!   (`script_prefix`)، والتجميع الكامل في
//!   `on_script_fetch_complete`.
//! - الأصل يقرأ `base::FeatureList` و`base::CommandLine` عالميين
//!   عند كل قرار؛ هنا القيم تُمرَّر مرة واحدة في
//!   [`TranslateFeatures`] والقرارات حساب نقي فوقها.
//! - لا تبعيات خارجية إطلاقًا.
//!
//! ## فروق الهوية والخدمة (بند 25، موثقة لا مخفية)
//! - ثوابت الـorigin والسكربت بهويتنا: فارغة حتى تُضبط وجهة
//!   خدمتنا صراحة عند حد الربط، ومسار الموارد الثابتة
//!   `/static/v1/` شكل خدمتنا نفسه. لا ثابت وجهة Brave هنا.
//! - switch اختبار الأصل الذي يحوّل الطلبات لوجهة Google
//!   حُذف: لا وجهة خارجية ولا رجوع صامت عندنا؛ CSP العالم
//!   المعزول تُفرض دائمًا (سلوك الافتراضي في الأصل).
//! - `kReplaceSecurityOriginParam` معلَن `extern` في
//!   `brave_translate_features.h` ولا تعريف ولا استعمال له في
//!   الشجرة كلها (بحث كامل) — إعلان ميت في الأصل، فلا مقابل له
//!   هنا ولا يُخترع له اسم param أو افتراضي.
//! - أسماء الـfeatures النصية يولّدها ماكرو `BASE_FEATURE` في
//!   طبقة Chromium غير الموجودة في هذا السورس، فلا تُدّعى هنا؛
//!   اسم الـparam الوحيد الحرفي في السورس هو `update-languages`.

// Copyright (c) 2021 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at http://mozilla.org/MPL/2.0/.

#![forbid(unsafe_code)]

/// ترجمة Google بالواجهة الرسمية فقط وبموافقة ومفتاح
/// المستخدم وفشل مغلق (فريق 12، `docs/TEAM12-GOOGLE-AR.md`).
pub mod google_official;

// لا ثوابت هيكل مخترعة هنا (REFERENCE_PATHS/TRANSLATION_STATUS
// أزيلا في المراجعة المستقلة 2026-12-17: لا مقابل أصلي لهما).

/// وجهة خدمة ترجمتنا الافتراضية: فارغة = غير مضبوطة بعد.
/// تُضبط صراحة عند حد الربط حين تقوم خدمتنا على نطاقنا؛
/// لا وجهة Brave ولا نطاق مخترع (بند 25).
pub const ONYX_TRANSLATE_ORIGIN: &str = "";

/// رابط سكربت ترجمتنا الافتراضي: فارغ تبعًا للوجهة أعلاه؛
/// عند الضبط يكون `<وجهتنا>/static/v1/element.js` بنفس
/// شكل الأصل واستعماله.
pub const ONYX_TRANSLATE_SCRIPT_URL: &str = "";

/// مسار موارد ترجمتنا الثابتة (js/css) على خدمتنا، بنفس
/// شكل مسار الأصل؛ يحل في سكربتنا محل جزء
/// `/translate_static/` في روابط السكربت الأصلية.
pub const ONYX_TRANSLATE_STATIC_PATH: &str = "/static/v1/";

/// اسم param تحديث قائمة اللغات حرفيًا كما في تعريف
/// `kUpdateLanguageListParam` (`brave_translate_features.cc`).
pub const UPDATE_LANGUAGE_LIST_PARAM_NAME: &str = "update-languages";

/// يقابل `translate::prefs::kMigratedToInternalTranslation`
/// (`brave_translate_prefs_migration.h`): مفتاح pref الترحيل من
/// إضافة الترجمة إلى الترجمة الداخلية.
pub const PREF_MIGRATED_TO_INTERNAL_TRANSLATION: &str = "onyx.translate_migrated_from_extension";

/// حالة features الترجمة وswitch الاختبار، بقيمها الافتراضية كما
/// في `brave_translate_features.cc` بالضبط:
///
/// - محرك ترجمتنا الداخلي: مفعّل افتراضيًا كالأصل، لكن
///   تنفيذه يحتاج وجهة مضبوطة (انظر قرار طلب السكربت).
/// - `kUpdateLanguageListParam`: افتراضيه `false`.
/// - الترجمة التلقائية: معطّلة افتراضيًا كالأصل.
///
/// الأصل يقرأ هذه القيم من `base::FeatureList` و`base::CommandLine`
/// العالميين عند كل قرار؛ هنا تُجمَع مرة واحدة وتُمرَّر، والقرارات
/// دوال نقية فوقها بنفس المنطق الحرفي.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TranslateFeatures {
    /// تفعيل محرك ترجمتنا الداخلي.
    pub use_onyx_translate_service: bool,
    /// يقابل قيمة `kUpdateLanguageListParam` (`update-languages`).
    pub update_language_list: bool,
    /// تفعيل الترجمة التلقائية (منطقًا وواجهة).
    pub enable_auto_translate: bool,
}

impl TranslateFeatures {
    /// الافتراضيات كما في الأصل تمامًا: محرك الترجمة الداخلي
    /// متاح، تحديث قائمة اللغات من الخلفية معطّل، والترجمة
    /// التلقائية معطّلة.
    pub const DEFAULT: Self = Self {
        use_onyx_translate_service: true,
        update_language_list: false,
        enable_auto_translate: false,
    };

    /// هل محرك ترجمتنا الداخلي متاح؟ وإن كان `false` فلا
    /// ترجمة متاحة أصلًا ويجب تعطيل ترجمة Chromium أيضًا
    /// (تعليق الأصل) — لا رجوع لوجهة خارجية.
    pub const fn is_onyx_translate_service_available(self) -> bool {
        self.use_onyx_translate_service
    }

    /// يقابل `translate::ShouldUpdateLanguagesList()`: قائمة
    /// اللغات المدعومة تُحدَّث من الخلفية فقط إن كان المحرك
    /// متاحًا والـparam مفعّلًا. `false` افتراضيًا.
    pub const fn should_update_languages_list(self) -> bool {
        self.is_onyx_translate_service_available() && self.update_language_list
    }

    /// هل الترجمة التلقائية مفعّلة؟ منطق
    /// الترجمة التلقائية وعناصر واجهته مفعّلة. معطّلة افتراضيًا.
    pub const fn is_auto_translate_enabled(self) -> bool {
        self.enable_auto_translate
    }
}

impl Default for TranslateFeatures {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// يقابل pref الترحيل المسجَّل في
/// `RegisterBraveProfilePrefsForMigration`
/// (`brave_translate_prefs_migration.cc`): boolean افتراضيه
/// `false`، وبلا مزامنة (تعليق الأصل: «No sync for migration
/// prefs» — يُسجَّل بـ`RegisterBooleanPref` العادي لا syncable).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MigratedToInternalTranslationPref {
    /// القيمة الحالية المخزَّنة.
    pub value: bool,
}

impl MigratedToInternalTranslationPref {
    /// مفتاح التخزين حرفيًا.
    pub const KEY: &'static str = PREF_MIGRATED_TO_INTERNAL_TRANSLATION;

    /// القيمة الافتراضية عند التسجيل: `false`.
    pub const DEFAULT_VALUE: bool = false;

    /// الـpref لا يُزامَن، كما في الأصل.
    pub const SYNCABLE: bool = false;

    /// حالة جديدة بالافتراضي المسجَّل.
    pub const fn new() -> Self {
        Self {
            value: Self::DEFAULT_VALUE,
        }
    }

    /// يقابل `ClearMigrationBraveProfilePrefs` (`prefs->ClearPref`):
    /// المسح يرجع بالقيمة إلى الافتراضي المسجَّل.
    pub fn clear(&mut self) {
        self.value = Self::DEFAULT_VALUE;
    }
}

impl Default for MigratedToInternalTranslationPref {
    fn default() -> Self {
        Self::new()
    }
}

/// يقابل بوابة `TranslatePrefs::ShouldAutoTranslate`
/// (`chromium_src/components/translate/core/browser/translate_prefs.cc`):
/// إن كانت الترجمة التلقائية معطّلة فالجواب `false` دائمًا ولا
/// يُستدعى منطق Chromium أصلًا ولا يُمس `target_language`
/// (مؤشر الخرج في الأصل)، وإلا يُفوَّض لتنفيذ Chromium الذي
/// قد يكتب لغة الهدف في `target_language` كما في الأصل
/// بالضبط (عيب-12، مراجعة مستقلة). التفويض كسول بالإغلاق
/// حتى لا يحدث أثر Chromium الجانبي عند المنع.
pub fn should_auto_translate(
    features: TranslateFeatures,
    target_language: &mut String,
    chromium_impl: impl FnOnce(&mut String) -> bool,
) -> bool {
    if !features.is_auto_translate_enabled() {
        return false;
    }
    chromium_impl(target_language)
}

/// يقابل بوابة `TranslateUIDelegate::ShouldShowAlwaysTranslateShortcut`
/// (`chromium_src/.../translate_ui_delegate.cc`): اختصار «ترجم
/// دائمًا» لا يظهر أصلًا إن كانت الترجمة التلقائية معطّلة، وإلا
/// يُفوَّض لجواب Chromium.
pub const fn should_show_always_translate_shortcut(
    features: TranslateFeatures,
    chromium_decision: bool,
) -> bool {
    if !features.is_auto_translate_enabled() {
        return false;
    }
    chromium_decision
}

/// يقابل بوابة `TranslateUIDelegate::ShouldAutoAlwaysTranslate`
/// (`chromium_src/.../translate_ui_delegate.cc`). في الأصل هذه
/// الدالة موجودة فقط على Android/iOS
/// (`BUILDFLAG(IS_ANDROID) || BUILDFLAG(IS_IOS)`)، فهي مقيدة
/// بنفس الشرط هنا ولا توجد على غيرهما (عيب-12، مراجعة
/// مستقلة)؛ منطقها بوابة الترجمة التلقائية نفسها.
#[cfg(any(target_os = "android", target_os = "ios"))]
pub const fn should_auto_always_translate(
    features: TranslateFeatures,
    chromium_decision: bool,
) -> bool {
    if !features.is_auto_translate_enabled() {
        return false;
    }
    chromium_decision
}

/// يقابل أثر مُنشئ `TranslateBubbleView`
/// (`chromium_src/chrome/browser/ui/views/translate/translate_bubble_view.h`):
/// إن كانت الترجمة التلقائية معطّلة تُفرَض حالة التخفي على
/// الفقاعة لتعطيل عناصر واجهة الترجمة التلقائية (وخيارات «لا
/// تترجم هذه اللغة أبدًا» تظل تعمل، تعليق الأصل)؛ وإن كانت
/// مفعّلة تبقى حالة التخفي الفعلية كما هي.
pub const fn bubble_effective_incognito(
    features: TranslateFeatures,
    actual_incognito: bool,
) -> bool {
    if !features.is_auto_translate_enabled() {
        return true;
    }
    actual_incognito
}

/// يقابل قيمة `allowed` بعد بوابة
/// `TranslateLanguageList::SetResourceRequestsAllowed`
/// (`chromium_src/.../translate_language_list.cc`): طلبات موارد
/// قائمة اللغات تُمنع قسرًا ما لم يكن تحديث القائمة مسموحًا
/// ([`TranslateFeatures::should_update_languages_list`])، وإلا
/// تمر القيمة المطلوبة كما هي إلى تنفيذ Chromium.
pub const fn language_list_resource_requests_allowed(
    features: TranslateFeatures,
    requested: bool,
) -> bool {
    if !features.should_update_languages_list() {
        return false;
    }
    requested
}

/// يقابل `TranslateLanguageList::SetResourceRequestsAllowed`
/// كاملة بحدّها: تُحسب القيمة المبوّبة ثم تُمرر لتنفيذ
/// Chromium (`chromium_setter`) دائمًا كما في الأصل، حتى عند
/// المنع القسري (عيب-12).
pub fn set_language_list_resource_requests_allowed(
    features: TranslateFeatures,
    requested: bool,
    chromium_setter: impl FnOnce(bool),
) {
    chromium_setter(language_list_resource_requests_allowed(features, requested));
}

/// قرار طلب سكربت الترجمة قبل أي شبكة، بنفس شكل بوابة
/// الأصل (`TranslateScript::Request`) واستعمالها.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ScriptRequestDecision {
    /// المحرك متاح ووجهة خدمتنا مضبوطة: يُفوَّض الطلب
    /// لتنفيذ Chromium ليجلب من وجهتنا وحدها.
    DelegateToChromium,
    /// المحرك غير متاح أو الوجهة غير مضبوطة: لا جلب أصلًا
    /// ولا سقوط لوجهة خارجية، ويُستدعى الـcallback بـ`false`
    /// (في الأصل عبر مهمة منشورة، أي غير متزامن).
    FailWithoutFetch,
}

/// بوابة طلب السكربت: تفويض فقط إن كان محرك ترجمتنا
/// متاحًا ووجهة خدمتنا مضبوطة صراحة (`service_configured`
/// من حد الربط، لأن الوجهة الافتراضية فارغة حتى تقوم
/// خدمتنا). غير ذلك فشل مغلق بلا جلب (بند 25).
pub const fn script_request_decision(
    features: TranslateFeatures,
    service_configured: bool,
) -> ScriptRequestDecision {
    if !features.is_onyx_translate_service_available() || !service_configured {
        return ScriptRequestDecision::FailWithoutFetch;
    }
    ScriptRequestDecision::DelegateToChromium
}

/// بادئة سكربت ترجمتنا التي تسبق نص السكربت المجلوب من
/// خدمتنا، قبل مورد سكربتنا ثم البيانات نفسها، بهويتنا:
///
/// `const onyxTranslateStaticPath = '/static/v1/';`
///
/// لا علم وجهة خارجية فيها: سكربتنا يطلب خدمتنا وحدها.
pub const fn script_prefix() -> &'static str {
    "const onyxTranslateStaticPath = '/static/v1/';"
}

/// طلب السكربت بحدّه التنفيذي: عند الفشل المغلق يُنشَر
/// callback بـ`false` غير متزامن عبر `post_task` ولا يحدث
/// جلب؛ وإلا يُفوَّض الطلب لتنفيذ Chromium.
pub fn request_script(
    features: TranslateFeatures,
    service_configured: bool,
    post_task: impl FnOnce(bool),
    delegate_to_chromium: impl FnOnce(),
) {
    match script_request_decision(features, service_configured) {
        ScriptRequestDecision::FailWithoutFetch => post_task(false),
        ScriptRequestDecision::DelegateToChromium => delegate_to_chromium(),
    }
}

/// خطة اكتمال جلب السكربت: علم النجاح كما هو والنص الجديد
/// المجموع بترتيب الأصل، ليمررا لتنفيذ Chromium.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScriptFetchCompletePlan {
    pub success: bool,
    pub new_data: String,
}

/// تجميع اكتمال الجلب كاملًا بترتيبه: بادئة
/// [`script_prefix`] ثم مورد سكربت ترجمتنا
/// (`onyx_translate_js`) ثم البيانات المجلوبة من خدمتنا
/// `data`، بلا أي فاصل كما في الأصل.
pub fn on_script_fetch_complete(
    success: bool,
    onyx_translate_js: &str,
    data: &str,
) -> ScriptFetchCompletePlan {
    let mut new_data =
        String::with_capacity(script_prefix().len() + onyx_translate_js.len() + data.len());
    new_data.push_str(script_prefix());
    new_data.push_str(onyx_translate_js);
    new_data.push_str(data);
    ScriptFetchCompletePlan { success, new_data }
}

/// مضيف سكربت ترجمتنا الافتراضي: فارغ = غير مضبوط حتى
/// تقوم خدمتنا على نطاقنا؛ لا مضيف Brave (بند 25).
pub const ONYX_TRANSLATE_SCRIPT_HOST: &str = "";
/// مسار سكربت ترجمتنا على خدمتنا، بنفس شكل مسار الأصل.
pub const ONYX_TRANSLATE_SCRIPT_PATH: &str = "/static/v1/element.js";

/// أجزاء رابط سكربت محللة كما يقرأها ويكتبها
/// `AddHostLocaleToUrl`: المضيف والمسار للفحص والاستبدال،
/// وبقية المكونات تمر كما هي.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScriptUrlParts<'a> {
    pub scheme: &'a str,
    pub host: &'a str,
    pub port: Option<u16>,
    pub path: &'a str,
    pub query: Option<&'a str>,
    pub fragment: Option<&'a str>,
}

/// إعادة توجيه رابط سكربت المنبع (نتيجة تنفيذ Chromium
/// التي تضيف locale) إلى خدمتنا: إن كان مضيفها مضيف سكربت
/// المنبع (`upstream_script_host` من طبقة Chromium) يُستبدل
/// المضيف والمسار بمضيف خدمتنا المضبوط (`service_host` من
/// حد الربط) ومسار سكربتنا وبقية المكونات كما هي. إن لم
/// تُضبط خدمتنا بعد (مضيف فارغ) فالمضيف والمسار فارغان =
/// فشل مغلق، لا جلب من المنبع ولا من Brave. غير مضيف
/// المنبع يرجع كما هو.
pub fn add_host_locale_to_url<'a>(
    chromium_result: ScriptUrlParts<'a>,
    upstream_script_host: &str,
    service_host: &'a str,
) -> ScriptUrlParts<'a> {
    if chromium_result.host == upstream_script_host {
        if service_host.is_empty() {
            ScriptUrlParts {
                host: "",
                path: "",
                ..chromium_result
            }
        } else {
            ScriptUrlParts {
                host: service_host,
                path: ONYX_TRANSLATE_SCRIPT_PATH,
                ..chromium_result
            }
        }
    } else {
        chromium_result
    }
}

/// سياسة أمان المحتوى (CSP) المفروضة على عالم الترجمة
/// المعزول لحصر كل طلبات الشبكة في الـsecurity origin،
/// حرفيًا كما تُركَّب في الأصل.
pub const ISOLATED_WORLD_CSP: &str = "default-src 'none'; \
    frame-ancestors 'none'; base-uri 'none';\
    style-src 'self' 'unsafe-inline';\
    connect-src 'self';\
    script-src 'self' 'unsafe-eval' 'unsafe-inline';\
    img-src 'self' data:";

/// قرار CSP العالم المعزول: تُفرض [`ISOLATED_WORLD_CSP`]
/// دائمًا عندنا (لا وضع وجهة خارجية يرفعها كما كان switch
/// اختبار الأصل)؛ وهي سلوك الافتراضي في الأصل.
pub const fn isolated_world_csp_override() -> Option<&'static str> {
    Some(ISOLATED_WORLD_CSP)
}

/// معلومات العالم المعزول بحدّها: تُنسخ كما هي (كل حقولها
/// الأخرى محفوظة لأن `info` نفسه يمر)، وتُستبدل CSP
/// دائمًا، ثم تُمرر لتنفيذ Chromium دائمًا كما في الأصل.
/// `set_csp` يكتب حقل `content_security_policy` في بنية
/// طبقة Blink.
pub fn adjusted_set_isolated_world_info<I>(
    mut info: I,
    set_csp: impl FnOnce(&mut I, &'static str),
    set_isolated_world_info: impl FnOnce(I),
) {
    if let Some(csp) = isolated_world_csp_override() {
        set_csp(&mut info, csp);
    }
    set_isolated_world_info(info);
}

/// الـsecurity origin لعالم الترجمة: وجهة خدمتنا المضبوطة
/// عند حد الربط (`configured_origin`، فارغة = غير مضبوطة
/// فلا عالم ترجمة يُفتح)، إلا إن حضر switch طبقة Chromium
/// فقيمته تحل محلها كما هي (حتى لو فارغة؛ صلاحية الرابط
/// مسؤولية طبقة الروابط وفحص الوجهة عند حد الربط، الذي
/// يرفض وجهات Brave في shell).
pub const fn translate_security_origin<'a>(
    switch_value: Option<&'a str>,
    configured_origin: &'a str,
) -> &'a str {
    match switch_value {
        Some(value) => value,
        None => configured_origin,
    }
}

/// يقابل `translate::IsTFLiteLanguageDetectionEnabled`
/// (`chromium_src/.../translate_util.cc`): كشف اللغة بـTFLite
/// معطّل دائمًا عندنا كما في الأصل (تعليقه حرفيًا).
pub const fn is_tflite_language_detection_enabled() -> bool {
    false
}

/// يقابل `translate::RankerURLFetcher::Request`
/// (`chromium_src/.../ranker_url_fetcher.cc`): لا يُبدأ أي طلب
/// جلب لنموذج الـranker أبدًا، والـcallback لا يعمل أبدًا —
/// وهو جزء موثق من عقد الدالة الأصلية يعتمد عليه المستدعي
/// الوحيد (`RankerModelLoaderImpl::StartLoadFromURL`).
/// `false` تعني: لم يبدأ طلب.
pub const fn ranker_url_fetch_request_started() -> bool {
    false
}

/// يقابل بوابة `translate::IsTranslateExtensionEnabled`
/// (`browser/translate/brave_translate_utils.cc`): بلا دعم
/// إضافات في البناء (`BUILDFLAG(ENABLE_EXTENSIONS)` غائب)
/// الجواب `false` دائمًا؛ ومع الدعم، الجواب هو احتواء سجل
/// الإضافات المفعّلة على `google_translate_extension_id`
/// (ثابت من طبقة Chromium، `extensions/common/constants.h`،
/// قيمته ليست في سورس brave-core فلا تُدّعى هنا؛
/// `registry_contains_translate_extension` هي نتيجة فحص
/// السجل نفسه).
pub const fn is_translate_extension_enabled(
    extensions_build_enabled: bool,
    registry_contains_translate_extension: bool,
) -> bool {
    if !extensions_build_enabled {
        return false;
    }
    registry_contains_translate_extension
}

#[cfg(test)]
mod tests {
    use super::*;

    fn features(go: bool, update: bool, auto: bool) -> TranslateFeatures {
        TranslateFeatures {
            use_onyx_translate_service: go,
            update_language_list: update,
            enable_auto_translate: auto,
        }
    }

    #[test]
    fn constants_are_own_identity_no_brave_destination() {
        // بند 25: وجهة خدمتنا غير مضبوطة بعد = فارغة، ولا
        // ثابت يحمل وجهة Brave أو مفتاحها.
        assert_eq!(ONYX_TRANSLATE_ORIGIN, "");
        assert_eq!(ONYX_TRANSLATE_SCRIPT_URL, "");
        assert_eq!(ONYX_TRANSLATE_SCRIPT_HOST, "");
        assert_eq!(ONYX_TRANSLATE_STATIC_PATH, "/static/v1/");
        assert_eq!(ONYX_TRANSLATE_SCRIPT_PATH, "/static/v1/element.js");
        for value in [
            ONYX_TRANSLATE_ORIGIN,
            ONYX_TRANSLATE_SCRIPT_URL,
            ONYX_TRANSLATE_SCRIPT_HOST,
            ONYX_TRANSLATE_STATIC_PATH,
            ONYX_TRANSLATE_SCRIPT_PATH,
            PREF_MIGRATED_TO_INTERNAL_TRANSLATION,
        ] {
            assert!(!value.contains("brave"), "{value}");
        }
        assert_eq!(UPDATE_LANGUAGE_LIST_PARAM_NAME, "update-languages");
        assert_eq!(
            PREF_MIGRATED_TO_INTERNAL_TRANSLATION,
            "onyx.translate_migrated_from_extension"
        );
    }

    #[test]
    fn defaults_match_original_feature_states() {
        // محركنا مفعّل افتراضيًا، والباقي معطّل.
        let d = TranslateFeatures::DEFAULT;
        assert!(d.use_onyx_translate_service);
        assert!(!d.update_language_list);
        assert!(!d.enable_auto_translate);
        assert_eq!(TranslateFeatures::default(), d);
        // القرارات عند الافتراضي.
        assert!(d.is_onyx_translate_service_available());
        assert!(!d.should_update_languages_list());
        assert!(!d.is_auto_translate_enabled());
    }

    #[test]
    fn feature_decisions_full_truth_table() {
        // كل تركيبات المدخلات الثماني، بمنطق الأصل: go وحده
        // للتوفر، وgo شرط لازم لتحديث القائمة، والتلقائية
        // بعلمها وحده.
        for bits in 0..8u8 {
            let go = bits & 1 != 0;
            let update = bits & 2 != 0;
            let auto = bits & 4 != 0;
            let f = features(go, update, auto);
            assert_eq!(f.is_onyx_translate_service_available(), go, "bits={bits}");
            assert_eq!(
                f.should_update_languages_list(),
                go && update,
                "bits={bits}"
            );
            assert_eq!(f.is_auto_translate_enabled(), auto, "bits={bits}");
        }
    }

    #[test]
    fn migration_pref_default_and_clear() {
        assert_eq!(
            MigratedToInternalTranslationPref::KEY,
            "onyx.translate_migrated_from_extension"
        );
        const { assert!(!MigratedToInternalTranslationPref::DEFAULT_VALUE) };
        const { assert!(!MigratedToInternalTranslationPref::SYNCABLE) };
        let mut pref = MigratedToInternalTranslationPref::new();
        assert!(!pref.value);
        assert_eq!(MigratedToInternalTranslationPref::default(), pref);
        pref.value = true;
        pref.clear();
        assert!(!pref.value);
        // المسح على القيمة الافتراضية أصلًا يبقيها.
        pref.clear();
        assert!(!pref.value);
    }

    #[test]
    fn auto_translate_gates_block_when_disabled() {
        // يعكس حالة NoAutoTranslate في brave_translate_browsertest.cc:
        // زوج «ترجم دائمًا» موجود (قرار Chromium نعم) لكن feature
        // الترجمة التلقائية معطّلة، فلا ترجمة تلقائية.
        let off = features(true, false, false);
        // معطّلة: لا استدعاء لتنفيذ Chromium أصلًا ولا مس
        // لمؤشر خرج لغة الهدف (عيب-12).
        let mut target = "unchanged".to_string();
        assert!(!should_auto_translate(off, &mut target, |_| panic!(
            "chromium impl must not run"
        )));
        assert_eq!(target, "unchanged");
        assert!(!should_show_always_translate_shortcut(off, true));
        #[cfg(any(target_os = "android", target_os = "ios"))]
        assert!(!should_auto_always_translate(off, true));
        // مفعّلة: يُفوَّض لتنفيذ Chromium الذي قد يكتب لغة
        // الهدف، وجوابه كما هو نعمًا ولا.
        let on = features(true, false, true);
        let mut target = String::new();
        assert!(should_auto_translate(on, &mut target, |t| {
            *t = "en".to_string();
            true
        }));
        assert_eq!(target, "en");
        assert!(!should_auto_translate(on, &mut target, |_| false));
        assert_eq!(target, "en");
        assert!(should_show_always_translate_shortcut(on, true));
        assert!(!should_show_always_translate_shortcut(on, false));
        #[cfg(any(target_os = "android", target_os = "ios"))]
        {
            assert!(should_auto_always_translate(on, true));
            assert!(!should_auto_always_translate(on, false));
        }
        // بوابة الترجمة التلقائية لا تعتمد على توفر المحرك.
        let on_no_go = features(false, false, true);
        assert!(should_auto_translate(on_no_go, &mut target, |_| true));
    }

    #[test]
    fn bubble_incognito_forced_when_auto_disabled() {
        let off = features(true, false, false);
        assert!(bubble_effective_incognito(off, false));
        assert!(bubble_effective_incognito(off, true));
        let on = features(true, false, true);
        assert!(!bubble_effective_incognito(on, false));
        assert!(bubble_effective_incognito(on, true));
    }

    #[test]
    fn language_list_requests_gated_by_update_param() {
        // يعكس InternalTranslation في browsertest: param التحديث
        // false، فلا تحميل جارٍ لقائمة اللغات مهما طُلب.
        let d = TranslateFeatures::DEFAULT;
        assert!(!language_list_resource_requests_allowed(d, true));
        assert!(!language_list_resource_requests_allowed(d, false));
        // param مفعّل والمحرك متاح: تمر القيمة المطلوبة.
        let on = features(true, true, false);
        assert!(language_list_resource_requests_allowed(on, true));
        assert!(!language_list_resource_requests_allowed(on, false));
        // param مفعّل لكن المحرك معطّل: ممنوع قسرًا.
        let no_go = features(false, true, false);
        assert!(!language_list_resource_requests_allowed(no_go, true));
        // التنفيذ يمرر القيمة المبوّبة لتنفيذ Chromium دائمًا،
        // حتى عند المنع القسري كما في الأصل (عيب-12).
        let mut passed = None;
        set_language_list_resource_requests_allowed(d, true, |v| passed = Some(v));
        assert_eq!(passed, Some(false));
        set_language_list_resource_requests_allowed(on, true, |v| passed = Some(v));
        assert_eq!(passed, Some(true));
    }

    #[test]
    fn script_request_fails_without_engine_or_configured_service() {
        // مضبوطة + محرك متاح: تفويض. غير مضبوطة (حالنا حتى
        // تقوم خدمتنا) أو محرك معطّل: فشل مغلق بلا جلب ولا
        // سقوط لوجهة خارجية.
        assert_eq!(
            script_request_decision(TranslateFeatures::DEFAULT, true),
            ScriptRequestDecision::DelegateToChromium
        );
        assert_eq!(
            script_request_decision(TranslateFeatures::DEFAULT, false),
            ScriptRequestDecision::FailWithoutFetch
        );
        let no_go = features(false, true, true);
        assert_eq!(
            script_request_decision(no_go, true),
            ScriptRequestDecision::FailWithoutFetch
        );
        let mut posted = None;
        let mut delegated = false;
        request_script(no_go, true, |v| posted = Some(v), || delegated = true);
        assert_eq!(posted, Some(false));
        assert!(!delegated);
        request_script(
            TranslateFeatures::DEFAULT,
            false,
            |v| posted = Some(v),
            || delegated = true,
        );
        assert!(!delegated);
        request_script(
            TranslateFeatures::DEFAULT,
            true,
            |v| posted = Some(v),
            || delegated = true,
        );
        assert!(delegated);
    }

    #[test]
    fn script_fetch_complete_assembly_order() {
        // بادئة بهويتنا ثم مورد سكربتنا ثم البيانات، بلا
        // فاصل، وعلم النجاح كما هو.
        let plan = on_script_fetch_complete(true, "/*onyx_translate.js*/", "DATA");
        assert!(plan.success);
        assert_eq!(
            plan.new_data,
            "const onyxTranslateStaticPath = '/static/v1/';/*onyx_translate.js*/DATA"
        );
        let plan = on_script_fetch_complete(false, "", "");
        assert!(!plan.success);
        assert_eq!(plan.new_data, script_prefix());
    }

    #[test]
    fn add_host_locale_redirects_to_own_service_or_fails_closed() {
        // مضيف سكربت المنبع يُستبدل بمضيف خدمتنا المضبوط
        // ومسار سكربتنا وبقية المكونات كما هي؛ غير مضبوطة
        // فمضيف/مسار فارغان لا جلب منهما؛ وغير المنبع كما هو.
        let upstream = ScriptUrlParts {
            scheme: "https",
            host: "upstream.example",
            port: None,
            path: "/translate_a/element.js",
            query: Some("hl=en"),
            fragment: None,
        };
        let redirected = add_host_locale_to_url(upstream, "upstream.example", "translate.example");
        assert_eq!(redirected.host, "translate.example");
        assert_eq!(redirected.path, "/static/v1/element.js");
        assert_eq!(redirected.scheme, "https");
        assert_eq!(redirected.query, Some("hl=en"));
        let unconfigured = add_host_locale_to_url(upstream, "upstream.example", "");
        assert_eq!(unconfigured.host, "");
        assert_eq!(unconfigured.path, "");
        let other = ScriptUrlParts {
            host: "example.com",
            ..upstream
        };
        assert_eq!(
            add_host_locale_to_url(other, "upstream.example", "translate.example"),
            other
        );
    }

    #[test]
    fn isolated_world_info_other_fields_preserved() {
        // بقية حقول WebIsolatedWorldInfo محفوظة وCSP وحدها
        // تُستبدل، والتمرير لتنفيذ Chromium دائمًا (عيب-12).
        #[derive(Debug, PartialEq)]
        struct Info {
            csp: Option<&'static str>,
            other: u32,
        }
        let mut received = None;
        adjusted_set_isolated_world_info(
            Info {
                csp: None,
                other: 7,
            },
            |info, csp| info.csp = Some(csp),
            |info| received = Some(info),
        );
        assert_eq!(
            received,
            Some(Info {
                csp: Some(ISOLATED_WORLD_CSP),
                other: 7
            })
        );
        // CSP قائمة أصلًا تُستبدل بحصرنا دائمًا: لا وضع
        // وجهة خارجية يرفع الحصر عندنا.
        let mut received = None;
        adjusted_set_isolated_world_info(
            Info {
                csp: Some("original"),
                other: 1,
            },
            |info, csp| info.csp = Some(csp),
            |info| received = Some(info),
        );
        assert_eq!(
            received,
            Some(Info {
                csp: Some(ISOLATED_WORLD_CSP),
                other: 1
            })
        );
    }

    #[test]
    fn script_prefix_own_identity() {
        assert_eq!(
            script_prefix(),
            "const onyxTranslateStaticPath = '/static/v1/';"
        );
        assert!(!script_prefix().contains("brave"));
        assert!(!script_prefix().contains("Google"));
    }

    #[test]
    fn isolated_world_csp_literal_and_always_forced() {
        assert_eq!(
            ISOLATED_WORLD_CSP,
            "default-src 'none'; frame-ancestors 'none'; \
             base-uri 'none';style-src 'self' 'unsafe-inline';\
             connect-src 'self';\
             script-src 'self' 'unsafe-eval' 'unsafe-inline';\
             img-src 'self' data:"
        );
        assert_eq!(isolated_world_csp_override(), Some(ISOLATED_WORLD_CSP));
    }

    #[test]
    fn security_origin_configured_or_empty_and_switch_override() {
        // غير مضبوطة: فارغة فلا عالم ترجمة؛ مضبوطة: وجهتنا.
        assert_eq!(translate_security_origin(None, ONYX_TRANSLATE_ORIGIN), "");
        assert_eq!(
            translate_security_origin(None, "https://translate.example"),
            "https://translate.example"
        );
        assert_eq!(
            translate_security_origin(Some("https://example.test"), "https://translate.example"),
            "https://example.test"
        );
        // قيمة switch فارغة تمر كما هي كما في الأصل.
        assert_eq!(
            translate_security_origin(Some(""), "https://translate.example"),
            ""
        );
    }

    #[test]
    fn always_disabled_decisions() {
        assert!(!is_tflite_language_detection_enabled());
        // يعكس LoadRemoteRankerNoFetch في
        // ranker_model_loader_impl_unittest.cc من جهة Brave:
        // طلب جلب نموذج الـranker لا يبدأ أصلًا فلا شبكة.
        assert!(!ranker_url_fetch_request_started());
    }

    #[test]
    fn extension_gate_buildflag_and_registry() {
        assert!(!is_translate_extension_enabled(false, true));
        assert!(!is_translate_extension_enabled(false, false));
        assert!(is_translate_extension_enabled(true, true));
        assert!(!is_translate_extension_enabled(true, false));
    }

    #[test]
    fn types_are_small_and_copy() {
        assert_eq!(std::mem::size_of::<TranslateFeatures>(), 3);
        assert_eq!(std::mem::size_of::<MigratedToInternalTranslationPref>(), 1);
        assert_eq!(std::mem::size_of::<ScriptRequestDecision>(), 1);
        // القرارات const: تُحسم وقت الترجمة.
        const AVAILABLE: bool = TranslateFeatures::DEFAULT.is_onyx_translate_service_available();
        const PREFIX: &str = script_prefix();
        const { assert!(AVAILABLE) };
        assert!(PREFIX.starts_with("const onyxTranslateStaticPath"));
    }
}
