// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! ترجمة حرفية للمنطق النقي وقرارات
//! `components/cosmetic_filters/renderer/cosmetic_filters_js_handler.{h,cc}`
//! (brave-core commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b`، 1.104.1):
//! الثوابت وقوالب السكربتات بنصها، و`IsVettedSearchEngine`،
//! وقرارات `ProcessURL` و`ApplyRules` و`CSSRulesRoutine` و
//! `OnHiddenClassIdSelectors` و`ExecuteObservingBundleEntryPoint`
//! بترتيب فروعها وعوداتها المبكرة، وأسماء دوال `cf_worker`
//! بترتيب ربطها، وخرائط خصائص السمة/التوطين بترتيب إنشائها.
//!
//! حدود بلا تنفيذ مخترع (عيوب صريحة في
//! `docs/WAVE11-COSMETIC-FILTERS-AR.md`):
//! - COSM-07: تنفيذ JS فعليًا (`ExecuteScriptInIsolatedWorld`
//!   و`InsertStyleSheet` وV8/gin وMojo وTRACE/UMA وموارد
//!   الحزم `IDR_COSMETIC_FILTERS_*_BUNDLE_JS`) حدّ Chromium؛
//!   واجهة [`JsExecutor`] بأسماء الأصل ونتائجها فقط، ونص
//!   الحزمة يُمرَّر من الحدّ.
//! - COSM-08: `net::registry_controlled_domains` و`GURL`
//!   و`url::Origin` حدود Chromium؛ تُمرَّر نتائجها
//!   (`domain_and_registry` و`registry` وصلاحية الرابط
//!   و`SameDomainOrHost`) كقيم.
//! - COSM-09: `base::JSONWriter::Write` و`FeatureList`
//!   ومعاملات الميزات (`kCosmeticFilteringSubFrameFirstSelectorsPollingDelayMs`
//!   افتراضي `"1000"` و`kCosmeticFilteringswitchToSelectorsPollingThreshold`
//!   افتراضي `"1000"` و`kCosmeticFilteringFetchNewClassIdRulesThrottlingMs`
//!   افتراضي `"100"` من `brave_shields/core/common/features.cc`)
//!   حدود تُمرَّر كقيم/واجهة.
//! - مواضع `CHECK` الأصلية إيقاف فوري كامل كما هي (SPEC
//!   بندا 19/20) وموثقة في جدول الوثيقة؛ لا `NOTREACHED`
//!   في هذا الملف.

use crate::mojom::ElementPickerLocalization;
use crate::scriptlet_constants::get_scriptlet_globals_script;
use crate::value::{DictValue, ListValue, Value};

/// مقابل `kVettedSearchEngines` بترتيب الأصل.
pub const K_VETTED_SEARCH_ENGINES: [&str; 8] = [
    "duckduckgo",
    "qwant",
    "bing",
    "startpage",
    "google",
    "yandex",
    "ecosia",
    "brave",
];

/// نقطة دخول سكربت `content_cosmetic.ts` (تعليق الأصل):
/// `kObservingScriptletEntryPoint` حرفيًا.
pub const K_OBSERVING_SCRIPTLET_ENTRY_POINT: &str =
    "window.content_cosmetic.tryScheduleQueuePump()";

/// قالب الأصل `kScriptletInitScript` حرفيًا بموضعي `%s`.
pub const K_SCRIPTLET_INIT_SCRIPT: &str = r##"(function() {
          let text =
              `(function() {\n%s\n` + %s + '})()';
          let script;
          try {
            script = document.createElement('script');
            const textNode = document.createTextNode(text);
            script.appendChild(textNode);
            (document.head || document.documentElement).appendChild(script);
          } catch (ex) {
            /* Unused catch */
          }
          if (script) {
            if (script.parentNode) {
              script.parentNode.removeChild(script);
            }
            script.textContent = '';
          }
        })();"##;

/// قالب الأصل `kPreInitScript` حرفيًا بموضع `%s`.
pub const K_PRE_INIT_SCRIPT: &str = r##"(function() {
          if (window.content_cosmetic == undefined) {
            window.content_cosmetic = {};
          }
          %s
        })();"##;

/// قالب الأصل `kCosmeticFilteringInitScript` حرفيًا بخمسة
/// مواضع `%s`.
pub const K_COSMETIC_FILTERING_INIT_SCRIPT: &str = r##"{
        const CC = window.content_cosmetic
        if (CC.hide1pContent === undefined)
          CC.hide1pContent = %s;
        if (CC.generichide === undefined)
          CC.generichide = %s;
        if (CC.firstSelectorsPollingDelayMs === undefined)
          CC.firstSelectorsPollingDelayMs = %s;
        if (CC.switchToSelectorsPollingThreshold === undefined)
          CC.switchToSelectorsPollingThreshold = %s;
        if (CC.fetchNewClassIdRulesThrottlingMs === undefined)
          CC.fetchNewClassIdRulesThrottlingMs = %s;
       }"##;

/// قالب الأصل `kHideSelectorsInjectScript` حرفيًا بموضع `%s`.
pub const K_HIDE_SELECTORS_INJECT_SCRIPT: &str = r##"(function() {
          let nextIndex =
              window.content_cosmetic.cosmeticStyleSheet.rules.length;
          const selectors = %s;
          selectors.forEach(selector => {
            if ((typeof selector === 'string') &&
                (window.content_cosmetic.hide1pContent ||
                !window.content_cosmetic.allSelectorsToRules.has(selector))) {
              let rule = selector + '{display:none !important;}';
              try {
                window.content_cosmetic.cosmeticStyleSheet.insertRule(
                  `${rule}`, nextIndex);
                if (!window.content_cosmetic.hide1pContent) {
                  window.content_cosmetic.allSelectorsToRules.set(
                    selector, nextIndex);
                  window.content_cosmetic.firstRunQueue.add(selector);
                }
                nextIndex++;
              } catch (e) {
                console.warn('Brave Shields ignored an invalid CSS injection: ' + rule)
              }
            }
          });
          if (!document.adoptedStyleSheets.includes(
              window.content_cosmetic.cosmeticStyleSheet)) {
            document.adoptedStyleSheets =
              [window.content_cosmetic.cosmeticStyleSheet,
                ...document.adoptedStyleSheets];
          };
        })();"##;

// أسماء خصائص الأصل حرفيًا، بما فيها خطأ الإملاء "Propery"
// في معرّفات الأصل نفسه (محفوظ قصدًا للمطابقة).
pub const K_IS_DARK_MODE_ENABLED_PROPERTY: &str = "isDarkModeEnabled";
pub const K_BACKGROUND_COLOR_PROPERTY: &str = "bgcolor";
pub const K_BTN_CREATE_DISABLED_TEXT_PROPERTY: &str = "btnCreateDisabledText";
pub const K_BTN_CREATE_ENABLED_TEXT_PROPERTY: &str = "btnCreateEnabledText";
pub const K_BTN_MANAGE_TEXT_PROPERTY: &str = "btnManageText";
pub const K_BTN_SHOW_RULES_BOX_TEXT_PROPERTY: &str = "btnShowRulesBoxText";
pub const K_BTN_HIDE_RULES_BOX_TEXT_PROPERTY: &str = "btnHideRulesBoxText";
pub const K_BTN_QUIT_TEXT_PROPERTY: &str = "btnQuitText";

/// مقابل `TRACE_CATEGORY`.
pub const TRACE_CATEGORY: &str = "brave.adblock";

/// مقابل `CHECK(...)` الأصلي: إيقاف فوري كامل (SPEC بندا
/// 19/20)، فقط في مواضع الأصل الموثقة في جدول الوثيقة.
fn check(condition: bool, expression: &str) {
    if !condition {
        panic!("CHECK failed: {expression}");
    }
}

/// مقابل `absl::StrFormat` بمواضع `%s` متتابعة: استبدال
/// أحادي المرور لا يعيد مسح النص المستبدَل. مواضع القوالب
/// ثابتة وقت ترجمة في الأصل (فحص صيغة StrFormat) وكل
/// مواضع الاستدعاء هنا تمرر عدد الوسائط المطابق لقالب
/// ثابت، فلا `expect` منهِ إنتاجيًا (مراجعة 8، مصنف ج في
/// جرد الإيقاف): غياب موضع — غير قابل للبلوغ من مواضع
/// الاستدعاء — يبقي بقية القالب كما هي بدل إيقاف لا
/// مقابل له في الأصل.
fn str_format(template: &str, args: &[&str]) -> String {
    let mut out = String::with_capacity(template.len() + 64);
    let mut rest = template;
    for arg in args {
        let Some(pos) = rest.find("%s") else {
            break;
        };
        out.push_str(&rest[..pos]);
        out.push_str(arg);
        rest = &rest[pos + 2..];
    }
    out.push_str(rest);
    out
}

/// مقابل `IsVettedSearchEngine(url)` بمدخلات حدّية:
/// `domain_and_registry` هي نتيجة `GetDomainAndRegistry(url,
/// INCLUDE_PRIVATE_REGISTRIES)` و`registry` نتيجة
/// `GetRegistry(url, EXCLUDE_UNKNOWN_REGISTRIES,
/// INCLUDE_PRIVATE_REGISTRIES)` (COSM-08). المنطق والشرط
/// والقصّ كما في الأصل حرفيًا.
pub fn is_vetted_search_engine(domain_and_registry: &str, registry: Option<&str>) -> bool {
    if let Some(registry) = registry {
        if domain_and_registry.len() > registry.len() + 1 {
            // الأصل يقصّ بايتات `std::string_view` ويقارنها؛
            // القصّ بفهرس سلسلة Rust قد يقع وسط حرف متعدد
            // البايتات لمدخلات حدّية غير متسقة فينهي بلا
            // مقابل أصلي (مراجعة 8). المقارنة بالبايتات هي
            // دلالة الأصل نفسها.
            let host =
                &domain_and_registry.as_bytes()[..domain_and_registry.len() - registry.len() - 1];
            if K_VETTED_SEARCH_ENGINES
                .iter()
                .any(|engine| engine.as_bytes() == host)
            {
                return true;
            }
        }
    }
    false
}

/// مقابل `MakeUniquePerfId`: عدّاد يبدأ صفرًا ويُزاد قبل
/// الإرجاع. في الأصل `static` على مستوى العملية (يُستعمل
/// في `TRACE_ID_WITH_SCOPE` ويجب أن يكون فريدًا عبر
/// العملية)؛ مشاركة الحالة العالمية حدّ موثق ضمن COSM-07.
#[derive(Debug, Default)]
pub struct PerfIdCounter {
    counter: i32,
}

impl PerfIdCounter {
    pub fn make_unique_perf_id(&mut self) -> i32 {
        // عدّاد الأصل `int` يفيض بسلوك غير معرّف عند الحد؛
        // الالتفاف هنا يمنع إيقاف debug لا مقابل له ويبقي
        // التسلسل نفسه قبل الحد (مراجعة 8).
        self.counter = self.counter.wrapping_add(1);
        self.counter
    }
}

/// مقابل `CosmeticFilterPerfTracker`: يسجل أحداث أداء من
/// `content_filter.ts` كآثار غير متزامنة و/أو UMA (تعليق
/// الأصل)؛ إصدار الأثر نفسه حدّ Chromium (COSM-07)،
/// والمعرّفات وترتيبها كما في الأصل.
#[derive(Debug, Default)]
pub struct CosmeticFilterPerfTracker {
    ids: PerfIdCounter,
}

impl CosmeticFilterPerfTracker {
    pub fn on_handle_mutations_begin(&mut self) -> i32 {
        self.ids.make_unique_perf_id()
    }

    pub fn on_handle_mutations_end(&mut self, _event_id: i32) {}

    pub fn on_query_selectors_begin(&mut self) -> i32 {
        self.ids.make_unique_perf_id()
    }

    pub fn on_query_selectors_end(&mut self, _event_id: i32) {}
}

/// نتيجة تنفيذ سكربت `procedural_actions_script` عند الحدّ:
/// تقابل فحوص الأصل بالترتيب — حارس الضعيف (انفصل الإطار
/// أثناء التنفيذ) ثم قيمة مرجعة غير فارغة وسلسلة وطولها
/// أكبر من صفر.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProceduralScriptResult {
    /// `!guard`: لا تكمل استعمال الكائن.
    FrameDetached,
    /// قيمة فارغة أو غير سلسلة أو سلسلة فارغة: لا حقن.
    NoStylesheet,
    /// سلسلة غير فارغة تُحقن بـ`InjectStylesheet`.
    Stylesheet(String),
}

/// حدّ تنفيذ JS بأسماء الأصل فقط (COSM-07). `run_js` يقابل
/// `RunJS`: يعيد `false` إن انفصل الإطار أثناء تنفيذ
/// السكربت، وعندها لا تكمل استعمال الكائن (تعليق الأصل).
pub trait JsExecutor {
    fn run_js(&mut self, script: &str) -> bool;
    fn inject_stylesheet(&mut self, stylesheet: &str);
    fn execute_procedural_actions_script(&mut self, script: &str) -> ProceduralScriptResult;
}

/// حدّ `base::JSONWriter::Write(value, &out)`: `None` يقابل
/// إرجاع `false` (COSM-09).
pub trait JsonWriter {
    fn write(&mut self, value: &Value) -> Option<String>;
}

/// بناء ورقة أنماط الإخفاء كما يتكرر في الأصل حرفيًا:
/// لكل عنصر سلسلة `selector + "{display:none !important}"`
/// (بلا فاصلة منقوطة)، وتخطي غير السلاسل.
pub fn stylesheet_from_selectors(selectors: &ListValue) -> String {
    let mut stylesheet = String::new();
    for selector in &selectors.0 {
        if selector.is_string() {
            stylesheet += selector.get_string();
            stylesheet += "{display:none !important}";
        }
    }
    stylesheet
}

/// مقابل `GetPlatform`: `"android"` عند `BUILDFLAG(IS_ANDROID)`
/// وإلا `"desktop"`؛ العلم حدّ بناء يُمرَّر كقيمة.
pub fn get_platform(is_android: bool) -> &'static str {
    if is_android {
        "android"
    } else {
        "desktop"
    }
}

/// أسماء دوال `cf_worker` بترتيب `BindFunctionsToObject`
/// حرفيًا؛ الأربع الأخيرة فقط إن وُجد `perf_tracker_`
/// (ميزة `kCosmeticFilteringExtraPerfMetrics`، معطلة
/// افتراضيًا في الأصل).
pub fn bound_function_names(perf_tracker_present: bool) -> Vec<&'static str> {
    let mut names = vec![
        "hiddenClassIdSelectors",
        "isFirstPartyUrl",
        "injectStylesheet",
        "addSiteCosmeticFilter",
        "manageCustomFilters",
        "getElementPickerThemeInfo",
        "getLocalizedTexts",
        "getPlatform",
    ];
    if perf_tracker_present {
        names.extend([
            "onHandleMutationsBegin",
            "onHandleMutationsEnd",
            "onQuerySelectorsBegin",
            "onQuerySelectorsEnd",
        ]);
    }
    names
}

/// قرار `CreateWorkerObject`: إن فشل `global->Get("cf_worker")`
/// أو لم تكن القيمة كائنًا يُنشأ كائن جديد وتُربط الدوال،
/// وإلا لا شيء. (الأصل يضبطه بـ`Symbol` باسم `cf_worker`
/// ويقرأه بسلسلة — حدّ V8 ضمن COSM-07.)
pub fn should_create_worker_object(get_succeeded: bool, existing_is_object: bool) -> bool {
    !get_succeeded || !existing_is_object
}

/// قرار `LaunchContentPicker`: إطار مؤقت (provisional) يعني
/// عودة بلا تنفيذ؛ وإلا يُنفذ نص حزمة element picker عند
/// الحدّ.
pub fn should_launch_content_picker(web_frame_is_provisional: bool) -> bool {
    !web_frame_is_provisional
}

/// مقابل `OnIsFirstParty` بمدخلات حدّية: `resolved_url_valid`
/// هي `url_.Resolve(url_string).is_valid()` و
/// `same_domain_or_host` نتيجة `SameDomainOrHost(url, url_,
/// INCLUDE_PRIVATE_REGISTRIES)` (COSM-08).
pub fn on_is_first_party(resolved_url_valid: bool, same_domain_or_host: bool) -> bool {
    if !resolved_url_valid {
        return false;
    }
    same_domain_or_host
}

/// قرار `EnsureConnected`: إن لم يكن الـremote مربوطًا
/// يُربط عبر وسيط واجهات المتصفح ويُضبط معالج الانفصال،
/// ثم يُرجع `is_bound()`. يعيد `(should_bind, connected)`.
pub fn ensure_connected_decision(is_bound: bool, bind_succeeds: bool) -> (bool, bool) {
    if !is_bound {
        (true, bind_succeeds)
    } else {
        (false, true)
    }
}

/// قرار `GetElementPickerRemoteHandler`: يُعاد الإنشاء إن
/// غاب المعالج أو لم يكن متصلًا.
pub fn should_recreate_element_picker_handler(has_handler: bool, is_connected: bool) -> bool {
    !has_handler || !is_connected
}

/// قرار `OnRemoteDisconnect`: يُصفَّر الـremote ثم يُعاد
/// الاتصال فورًا بـ`EnsureConnected()` (لا انتظار لاستدعاء
/// لاحق كما قد يُقرأ من قرار الاتصال وحده). يعيد هل صار
/// مربوطًا بعد إعادة المحاولة.
pub fn on_remote_disconnect_decision(bind_succeeds: bool) -> bool {
    ensure_connected_decision(false, bind_succeeds).1
}

/// قرار `GetCosmeticFilterThemeInfo`/`GetLocalizedTexts`:
/// إن كان `Promise::Resolver::New` فارغًا يُرجع وعد فارغ
/// ولا يُستدعى معالج element picker أصلًا؛ وإلا يُطلب منه.
pub fn should_request_element_picker_info(resolver_is_empty: bool) -> bool {
    !resolver_is_empty
}

/// مقابل `CHECK(handler)` في `MakeCosmeticFiltersHandler`
/// (سطر 208 في الأصل): إيقاف فوري إن غابت الواجهة.
pub fn check_element_picker_handler_present(handler_present: bool) {
    check(handler_present, "handler");
}

/// مقابل `CHECK(CreateDataProperty(...).ToChecked())`
/// المتكرر في `OnGetCosmeticFilterThemeInfo` (سطرا 366 و370)
/// و`OnGetLocalizedTexts` (أسطر 417–437): إيقاف فوري إن
/// فشل إنشاء الخاصية.
pub fn check_create_data_property(created: bool) {
    check(created, "CreateDataProperty(...).ToChecked()");
}

/// مقابل تتمة `MakeCosmeticFiltersHandler`: بعد
/// `CHECK(handler)` (سطر 208) يُضبط `reset_on_disconnect`
/// دائمًا. يعيد هل يُضبط (دائمًا عند عدم الإيقاف).
pub fn make_cosmetic_filters_handler(handler_present: bool) -> bool {
    check_element_picker_handler_present(handler_present);
    true
}

/// خصائص كائن السمة بترتيب إنشائها في
/// `OnGetCosmeticFilterThemeInfo`: `isDarkModeEnabled` ثم
/// `bgcolor`.
pub fn theme_info_properties(
    is_dark_mode_enabled: bool,
    background_color: i32,
) -> [(&'static str, Value); 2] {
    [
        (
            K_IS_DARK_MODE_ENABLED_PROPERTY,
            Value::Bool(is_dark_mode_enabled),
        ),
        (K_BACKGROUND_COLOR_PROPERTY, Value::Int(background_color)),
    ]
}

/// خصائص كائن التوطين بترتيب إنشائها في `OnGetLocalizedTexts`
/// حرفيًا: المعطّل قبل المفعّل رغم ترتيب mojom المعاكس.
pub fn localized_texts_properties(loc: &ElementPickerLocalization) -> [(&'static str, Value); 6] {
    [
        (
            K_BTN_CREATE_DISABLED_TEXT_PROPERTY,
            Value::String(loc.create_disabled_text.clone()),
        ),
        (
            K_BTN_CREATE_ENABLED_TEXT_PROPERTY,
            Value::String(loc.create_enabled_text.clone()),
        ),
        (
            K_BTN_MANAGE_TEXT_PROPERTY,
            Value::String(loc.manage_text.clone()),
        ),
        (
            K_BTN_SHOW_RULES_BOX_TEXT_PROPERTY,
            Value::String(loc.show_rules_text.clone()),
        ),
        (
            K_BTN_HIDE_RULES_BOX_TEXT_PROPERTY,
            Value::String(loc.hide_rules_text.clone()),
        ),
        (
            K_BTN_QUIT_TEXT_PROPERTY,
            Value::String(loc.quit_text.clone()),
        ),
    ]
}

/// مقابل تسلسل `OnGetCosmeticFilterThemeInfo` كاملًا:
/// إنشاء الخاصيتين بترتيبهما مع `CHECK(...ToChecked())`
/// بعد كل إنشاء (سطرا 366 و370) — فشل الأول يوقف قبل
/// الثاني كما في الأصل، لا فحص مجمّع بعد بناء الكل
/// (مراجعة 8). `created` نتائج إنشاء V8 عند الحدّ.
pub fn theme_info_properties_checked(
    is_dark_mode_enabled: bool,
    background_color: i32,
    created: [bool; 2],
) -> [(&'static str, Value); 2] {
    let properties = theme_info_properties(is_dark_mode_enabled, background_color);
    check_create_data_property(created[0]);
    check_create_data_property(created[1]);
    properties
}

/// مقابل تسلسل `OnGetLocalizedTexts` كاملًا: ست خصائص
/// بترتيب إنشائها وCHECK بعد كل واحدة (أسطر 417–437).
pub fn localized_texts_properties_checked(
    loc: &ElementPickerLocalization,
    created: [bool; 6],
) -> [(&'static str, Value); 6] {
    let properties = localized_texts_properties(loc);
    for was_created in created {
        check_create_data_property(was_created);
    }
    properties
}

/// حالة إطار في سلسلة `GetWebContentSettingsClient` عند
/// الحدّ: عميل إعدادات محتوى حاضر؟ له قواعد؟ ونوع الأب.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FrameContentSettings {
    pub has_client: bool,
    pub has_content_settings_rules: bool,
    pub parent: ParentFrame,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParentFrame {
    None,
    Local,
    NonLocal,
}

/// مقابل `GetWebContentSettingsClient(render_frame)`: يمشي
/// من الإطار صعودًا مراعيًا وسطاء مثل `about:blank` (تعليق
/// الأصل). `frames[0]` هو الإطار نفسه وكل عنصر تالٍ هو
/// الأب المحلي الذي صعد إليه الأصل. يعيد فهرس الإطار الذي
/// يُرجع عميله، أو `None` مقابل `nullptr`.
/// `CHECK(render_frame)` (سطر 182) إيقاف فوري إن غاب.
pub fn get_web_content_settings_client(
    render_frame_present: bool,
    frames: &[FrameContentSettings],
) -> Option<usize> {
    check(render_frame_present, "render_frame");
    let mut index = 0;
    loop {
        let frame = frames.get(index)?;
        if frame.has_client && frame.has_content_settings_rules {
            return Some(index);
        }
        match frame.parent {
            ParentFrame::Local => index += 1,
            // لا أب أو أب غير محلي: يُرجع عميل هذا الإطار
            // كما هو، ولو كان nullptr.
            ParentFrame::None | ParentFrame::NonLocal => {
                return if frame.has_client { Some(index) } else { None };
            }
        }
    }
}

/// مدخلات قرار `ProcessURL` الحدّية بترتيب استعمال الأصل.
#[derive(Clone, Copy, Debug)]
pub struct ProcessUrlInputs {
    /// نتيجة `EnsureConnected()`.
    pub connected: bool,
    pub url_is_empty: bool,
    pub url_is_valid: bool,
    /// حضور `render_frame_` نفسه؛ غيابه `CHECK(render_frame)`
    /// داخل `GetWebContentSettingsClient` (سطر 182)، بعد فحص
    /// الاتصال/الفراغ/الصلاحية وقبل `CHECK(content_settings)`.
    pub render_frame_present: bool,
    /// حضور `GetWebContentSettingsClient(render_frame_)`؛
    /// غيابه `CHECK` (سطر 625).
    pub has_content_settings: bool,
    pub force_cosmetic_filtering: bool,
    pub page_in_reader_mode: bool,
    /// `content_settings->IsCosmeticFilteringEnabled()`.
    pub cosmetic_filtering_enabled: bool,
    /// `IsCrossOriginToOutermostMainFrame()`.
    pub cross_origin_to_outermost_main_frame: bool,
    /// `content_settings->IsFirstPartyCosmeticFilteringEnabled()`.
    pub first_party_cosmetic_filtering_enabled: bool,
    /// `SameDomainOrHost(url_, https://youtube.com:443,
    /// INCLUDE_PRIVATE_REGISTRIES)` (COSM-08).
    pub same_domain_or_host_youtube: bool,
}

/// قرار `OnUrlCosmeticResources`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OnUrlCosmeticResourcesDecision {
    /// `!EnsureConnected()`: عودة دون تشغيل الـcallback.
    ReturnWithoutCallback,
    /// تخزين القاموس إن كان الناتج قاموسًا، ثم تشغيل
    /// الـcallback.
    StoreAndRunCallback { store_dict: bool },
}

pub fn on_url_cosmetic_resources_decision(
    connected: bool,
    result_is_dict: bool,
) -> OnUrlCosmeticResourcesDecision {
    if !connected {
        return OnUrlCosmeticResourcesDecision::ReturnWithoutCallback;
    }
    OnUrlCosmeticResourcesDecision::StoreAndRunCallback {
        store_dict: result_is_dict,
    }
}

/// مقابل `cosmetic_filters::CosmeticFiltersJSHandler` بحالته
/// النقية: مسؤول عن تنفيذ JS داخل إطار عرض معطى والتفاعل
/// مع `CosmeticFiltersResources` في العملية الرئيسية
/// (تعليق الأصل). المؤشرات والـremotes والـV8 حدود
/// (COSM-07/08/09) لا تُخزَّن هنا.
#[derive(Debug)]
pub struct CosmeticFiltersJSHandler {
    generichide: bool,
    enabled_1st_party_cf: bool,
    exceptions: Vec<String>,
    /// مقابل `url_` (يُضبط في أول `ProcessURL` حتى عند
    /// العودة المبكرة).
    url: String,
    /// مقابل `resources_dict_` (يُصفَّر في أول `ProcessURL`
    /// ويُخزَّن من ناتج `UrlCosmeticResources` إن كان
    /// قاموسًا، متزامنًا كان أو عبر الـcallback).
    resources_dict: Option<DictValue>,
    bundle_injected: bool,
    isolated_world_id: i32,
    perf_tracker: Option<CosmeticFilterPerfTracker>,
}

impl CosmeticFiltersJSHandler {
    /// مقابل المنشئ: `enabled_1st_party_cf_` يبدأ `false`،
    /// و`perf_tracker_` يُنشأ فقط إن فُعّلت ميزة
    /// `kCosmeticFilteringExtraPerfMetrics` (معطلة
    /// افتراضيًا). ربط واجهة `CosmeticFiltersAgent`
    /// و`EnsureConnected()` حدّا Mojo (COSM-07).
    pub fn new(isolated_world_id: i32, perf_tracker_enabled: bool) -> Self {
        Self {
            generichide: false,
            enabled_1st_party_cf: false,
            exceptions: Vec::new(),
            url: String::new(),
            resources_dict: None,
            bundle_injected: false,
            isolated_world_id,
            perf_tracker: if perf_tracker_enabled {
                Some(CosmeticFilterPerfTracker::default())
            } else {
                None
            },
        }
    }

    pub fn generichide(&self) -> bool {
        self.generichide
    }

    pub fn enabled_1st_party_cf(&self) -> bool {
        self.enabled_1st_party_cf
    }

    pub fn exceptions(&self) -> &[String] {
        &self.exceptions
    }

    pub fn url(&self) -> &str {
        &self.url
    }

    pub fn resources_dict(&self) -> Option<&DictValue> {
        self.resources_dict.as_ref()
    }

    /// مقابل تخزين ناتج `UrlCosmeticResources` في المسارين:
    /// `auto* dict = result.GetIfDict(); if (dict)
    /// resources_dict_ = std::move(*dict);` — ناتج غير
    /// قاموسي يترك المخزَّن كما هو (مصفَّرًا من
    /// `ProcessURL`). يعيد هل خُزّن.
    pub fn store_url_cosmetic_resources_result(&mut self, result: Value) -> bool {
        match result {
            Value::Dict(dict) => {
                self.resources_dict = Some(dict);
                true
            }
            _ => false,
        }
    }

    /// مقابل `OnUrlCosmeticResources(callback, result)`
    /// بحالته: إن لم يتصل عودة دون تخزين ودون تشغيل
    /// الـcallback؛ وإلا تخزين القاموس إن كان الناتج
    /// قاموسًا ثم تشغيل الـcallback عند الحدّ.
    pub fn on_url_cosmetic_resources(
        &mut self,
        connected: bool,
        result: Value,
    ) -> OnUrlCosmeticResourcesDecision {
        let decision =
            on_url_cosmetic_resources_decision(connected, matches!(result, Value::Dict(_)));
        if let OnUrlCosmeticResourcesDecision::StoreAndRunCallback { .. } = decision {
            self.store_url_cosmetic_resources_result(result);
        }
        decision
    }

    pub fn bundle_injected(&self) -> bool {
        self.bundle_injected
    }

    pub fn isolated_world_id(&self) -> i32 {
        self.isolated_world_id
    }

    pub fn perf_tracker_present(&self) -> bool {
        self.perf_tracker.is_some()
    }

    /// مقابل قرار `HiddenClassIdSelectors(input)` في
    /// الـhandler: إن لم يتصل عودة، وإلا يُستدعى
    /// `cosmetic_filters_resources_->HiddenClassIdSelectors(
    /// input, exceptions_, ...)` عند الحدّ.
    pub fn should_request_hidden_class_id_selectors(&self, connected: bool) -> bool {
        connected
    }

    /// مقابل `AddJavaScriptObjectToFrame`: `CHECK(
    /// render_frame_)` (سطر 459) قبل فحص فراغ السياق؛
    /// سياق فارغ يعني عودة دون إنشاء ودون تصفير
    /// `bundle_injected_`؛ وإلا يُنشأ كائن العامل عند الحدّ
    /// ويُصفَّر `bundle_injected_`. يعيد هل أُنشئ الكائن.
    pub fn add_javascript_object_to_frame(
        &mut self,
        render_frame_present: bool,
        context_is_empty: bool,
    ) -> bool {
        check(render_frame_present, "render_frame_");
        if context_is_empty {
            return false;
        }
        self.bundle_injected = false;
        true
    }

    /// مقابل قرار `ProcessURL(url, callback)`: يجلب مجموعة
    /// موارد أولية لحقنها إن فُعّلت الفلترة التجميلية،
    /// ويعيد هل يُكمل بها (تعليق الأصل). أولًا كما في
    /// الأصل حرفيًا: `resources_dict_ = std::nullopt` ثم
    /// `url_ = url` ثم `enabled_1st_party_cf_ = false` —
    /// حتى عند العودة المبكرة لرابط مشوّه يبقى الرابط
    /// الجديد مخزَّنًا والقاموس القديم مصفَّرًا. ثم الفروع
    /// بترتيب الأصل، ومنها `CHECK(render_frame)` (سطر 182
    /// داخل `GetWebContentSettingsClient`) قبل
    /// `CHECK(content_settings)` (سطر 625). الاستدعاء
    /// المتزامن/غير المتزامن لـ`UrlCosmeticResources` نفسه
    /// حدّ Mojo؛ وجود callback يختار المسار غير المتزامن
    /// في الأصل ولا يغيّر هذا القرار، وناتجه يُخزَّن بـ
    /// [`Self::store_url_cosmetic_resources_result`] أو
    /// [`Self::on_url_cosmetic_resources`].
    pub fn process_url(&mut self, url: &str, inputs: ProcessUrlInputs) -> bool {
        self.resources_dict = None;
        self.url = url.to_string();
        self.enabled_1st_party_cf = false;

        // Trivially, don't make exceptions for malformed URLs.
        if !inputs.connected || inputs.url_is_empty || !inputs.url_is_valid {
            return false;
        }

        check(inputs.render_frame_present, "render_frame");
        check(inputs.has_content_settings, "content_settings");

        if inputs.page_in_reader_mode
            || (!inputs.force_cosmetic_filtering && !inputs.cosmetic_filtering_enabled)
        {
            return false;
        }

        self.enabled_1st_party_cf = inputs.force_cosmetic_filtering
            || inputs.cross_origin_to_outermost_main_frame
            || inputs.first_party_cosmetic_filtering_enabled
            || inputs.same_domain_or_host_youtube;

        true
    }

    /// مقابل `ExecuteObservingBundleEntryPoint`: يحقن حزمة
    /// content_cosmetic إن لزم وينادي نقطة الدخول؛ يعيد
    /// `false` إن انفصل الإطار فلا تكمل استعمال الكائن
    /// (تعليق الأصل). `CHECK(web_frame)` (سطر 910) إيقاف
    /// فوري. `bundle_script` نص الحزمة من الحدّ
    /// (`IDR_COSMETIC_FILTERS_COSMETIC_FILTERS_BUNDLE_JS`)،
    /// و`bundle_injected_` يُضبط `true` قبل التنفيذ كما في
    /// الأصل، ونقطة الدخول نادتها الحزمة نفسها أول مرة.
    pub fn execute_observing_bundle_entry_point(
        &mut self,
        executor: &mut impl JsExecutor,
        web_frame_present: bool,
        bundle_script: &str,
    ) -> bool {
        check(web_frame_present, "web_frame");

        if !self.bundle_injected {
            self.bundle_injected = true;
            return executor.run_js(bundle_script);
        }

        executor.run_js(K_OBSERVING_SCRIPTLET_ENTRY_POINT)
    }

    /// مقابل `ApplyRules(de_amp_enabled)` بترتيب الأصل
    /// وعوداته المبكرة، على `resources_dict_` المخزَّن في
    /// الحالة كما في الأصل. المدخلات الحدّية: كون الإطار
    /// مؤقتًا وحاضرًا،
    /// وعلم `kBraveAdblockScriptletDebugLogs` (معطل
    /// افتراضيًا)، وكون الإطار رئيسيًا، ومعاملات الميزات
    /// الثلاثة كنصوص كما يمررها `StrFormat` في الأصل،
    /// ونص حزمة المراقبة، ونتائج نطاق الرابط لـ
    /// `IsVettedSearchEngine` داخل `CSSRulesRoutine`.
    #[allow(clippy::too_many_arguments)]
    pub fn apply_rules(
        &mut self,
        executor: &mut impl JsExecutor,
        json_writer: &mut impl JsonWriter,
        web_frame_is_provisional: bool,
        web_frame_present: bool,
        de_amp_enabled: bool,
        scriptlet_debug_enabled: bool,
        is_main_frame: bool,
        subframe_first_selectors_polling_delay_ms: &str,
        switch_to_selectors_polling_threshold: &str,
        fetch_new_class_id_rules_throttling_ms: &str,
        observing_bundle_script: &str,
        url_domain_and_registry: &str,
        url_registry: Option<&str>,
    ) {
        // نسخة من القاموس المخزَّن حتى لا يتعارض الاستعارة
        // مع تعديل الحالة أثناء الروتين؛ الأصل يقرأ
        // `resources_dict_` بمرجع ولا يعدّله في هذا المسار.
        let Some(resources_dict) = self.resources_dict.clone() else {
            return;
        };
        if web_frame_is_provisional {
            return;
        }

        let mut scriptlet_script = String::new();
        if let Some(injected_script) = resources_dict.find("injected_script") {
            if let Some(json_scriptlet) = json_writer.write(injected_script) {
                let scriptlet_globals =
                    get_scriptlet_globals_script(de_amp_enabled, scriptlet_debug_enabled);
                scriptlet_script = str_format(
                    K_SCRIPTLET_INIT_SCRIPT,
                    &[&scriptlet_globals, &json_scriptlet],
                );
            }
        }

        if !scriptlet_script.is_empty() && !executor.run_js(&scriptlet_script) {
            return;
        }

        // Working on css rules (تعليق الأصل).
        self.generichide = resources_dict.find_bool("generichide").unwrap_or(false);
        let cosmetic_filtering_init_script = str_format(
            K_COSMETIC_FILTERING_INIT_SCRIPT,
            &[
                if self.enabled_1st_party_cf {
                    "true"
                } else {
                    "false"
                },
                if self.generichide { "true" } else { "false" },
                if is_main_frame {
                    "undefined"
                } else {
                    subframe_first_selectors_polling_delay_ms
                },
                switch_to_selectors_polling_threshold,
                fetch_new_class_id_rules_throttling_ms,
            ],
        );
        let pre_init_script = str_format(K_PRE_INIT_SCRIPT, &[&cosmetic_filtering_init_script]);

        if !executor.run_js(&pre_init_script) {
            return;
        }

        if let Some(procedural_actions_script) =
            resources_dict.find_string("procedural_actions_script")
        {
            match executor.execute_procedural_actions_script(procedural_actions_script) {
                ProceduralScriptResult::FrameDetached => return,
                ProceduralScriptResult::NoStylesheet => {}
                ProceduralScriptResult::Stylesheet(stylesheet) => {
                    executor.inject_stylesheet(&stylesheet);
                }
            }
        }

        if !self.execute_observing_bundle_entry_point(
            executor,
            web_frame_present,
            observing_bundle_script,
        ) {
            return;
        }

        self.css_rules_routine(
            executor,
            json_writer,
            &resources_dict,
            web_frame_present,
            observing_bundle_script,
            url_domain_and_registry,
            url_registry,
        );
    }

    /// مقابل `CSSRulesRoutine(resources_dict)` بترتيب الأصل:
    /// تجميع `exceptions_` (تتراكم عبر الاستدعاءات، لا
    /// تُصفَّر في الأصل)، ثم `hide_selectors` (تُحجب كلها
    /// لمحرك بحث موثوق خارج الوضع العدواني)، ثم
    /// `force_hide_selectors`، ثم حقن ورقة الأنماط إن لم
    /// تفرغ، ثم نقطة دخول الحزمة إن لم يكن الوضع عدوانيًا.
    #[allow(clippy::too_many_arguments)]
    pub fn css_rules_routine(
        &mut self,
        executor: &mut impl JsExecutor,
        json_writer: &mut impl JsonWriter,
        resources_dict: &DictValue,
        web_frame_present: bool,
        observing_bundle_script: &str,
        url_domain_and_registry: &str,
        url_registry: Option<&str>,
    ) {
        if let Some(cf_exceptions_list) = resources_dict.find_list("exceptions") {
            for item in &cf_exceptions_list.0 {
                if item.is_string() {
                    self.exceptions.push(item.get_string().to_string());
                }
            }
        }

        // إن كان محرك بحث موثوقًا ولسنا في الوضع العدواني،
        // لا تطبق الفلترة التجميلية من المحرك الافتراضي
        // (تعليق الأصل).
        let hide_selectors_list = if is_vetted_search_engine(url_domain_and_registry, url_registry)
            && !self.enabled_1st_party_cf
        {
            None
        } else {
            resources_dict.find_list("hide_selectors")
        };

        let mut stylesheet = String::new();

        if let Some(hide_selectors_list) = hide_selectors_list {
            if !hide_selectors_list.empty() {
                // تُعامل hide_selectors كـforce_hide_selectors
                // إن فُعّل الوضع العدواني (تعليق الأصل).
                if self.enabled_1st_party_cf {
                    stylesheet += &stylesheet_from_selectors(hide_selectors_list);
                } else {
                    // الأصل يتجاهل قيمة إرجاع Write هنا
                    // ويفحص فراغ الناتج فقط.
                    let mut json_selectors = json_writer
                        .write(&Value::List(hide_selectors_list.clone()))
                        .unwrap_or_default();
                    if json_selectors.is_empty() {
                        json_selectors = "[]".to_string();
                    }
                    let new_selectors_script =
                        str_format(K_HIDE_SELECTORS_INJECT_SCRIPT, &[&json_selectors]);
                    if !executor.run_js(&new_selectors_script) {
                        return;
                    }
                }
            }
        }

        if let Some(force_hide_selectors_list) = resources_dict.find_list("force_hide_selectors") {
            stylesheet += &stylesheet_from_selectors(force_hide_selectors_list);
        }

        if !stylesheet.is_empty() {
            executor.inject_stylesheet(&stylesheet);
        }

        if !self.enabled_1st_party_cf
            && !self.execute_observing_bundle_entry_point(
                executor,
                web_frame_present,
                observing_bundle_script,
            )
        {
            // عودة كما في الأصل؛ لا عمل بعدها في الدالة.
        }
    }

    /// مقابل `OnHiddenClassIdSelectors(result)` بترتيب
    /// الأصل، بما فيه حقن ورقة أنماط فارغة إن كانت كل
    /// عناصر `force_hide_selectors` غير سلاسل (الأصل يحقن
    /// داخل فرع الحجم غير الصفري بلا فحص فراغ الورقة)،
    /// وفحص `!Write || empty` المختلف عن `CSSRulesRoutine`.
    #[allow(clippy::too_many_arguments)]
    pub fn on_hidden_class_id_selectors(
        &mut self,
        executor: &mut impl JsExecutor,
        json_writer: &mut impl JsonWriter,
        result: &DictValue,
        web_frame_present: bool,
        observing_bundle_script: &str,
        url_domain_and_registry: &str,
        url_registry: Option<&str>,
    ) {
        if self.generichide {
            return;
        }

        let Some(hide_selectors) = result.find_list("hide_selectors") else {
            return;
        };

        if let Some(force_hide_selectors) = result.find_list("force_hide_selectors") {
            if force_hide_selectors.size() != 0 {
                let stylesheet = stylesheet_from_selectors(force_hide_selectors);
                executor.inject_stylesheet(&stylesheet);
            }
        }

        // إن كان محرك بحث موثوقًا ولسنا في الوضع العدواني،
        // لا تفحص عناصر المحرك الافتراضي (في hide_selectors)
        // (تعليق الأصل).
        if !self.enabled_1st_party_cf
            && is_vetted_search_engine(url_domain_and_registry, url_registry)
        {
            return;
        }

        if self.enabled_1st_party_cf {
            let stylesheet = stylesheet_from_selectors(hide_selectors);
            executor.inject_stylesheet(&stylesheet);
        } else {
            let written = json_writer.write(&Value::List(hide_selectors.clone()));
            let json_selectors = match written {
                Some(json) if !json.is_empty() => json,
                _ => "[]".to_string(),
            };
            let new_selectors_script =
                str_format(K_HIDE_SELECTORS_INJECT_SCRIPT, &[&json_selectors]);
            if hide_selectors.size() != 0 && !executor.run_js(&new_selectors_script) {
                return;
            }

            if !self.enabled_1st_party_cf
                && !self.execute_observing_bundle_entry_point(
                    executor,
                    web_frame_present,
                    observing_bundle_script,
                )
            {
                // عودة كما في الأصل؛ لا عمل بعدها في الدالة.
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct FakeExecutor {
        log: Vec<String>,
        run_js_results: Vec<bool>,
        procedural_result: Option<ProceduralScriptResult>,
    }

    impl JsExecutor for FakeExecutor {
        fn run_js(&mut self, script: &str) -> bool {
            self.log.push(format!("run_js:{script}"));
            if self.run_js_results.is_empty() {
                true
            } else {
                self.run_js_results.remove(0)
            }
        }

        fn inject_stylesheet(&mut self, stylesheet: &str) {
            self.log.push(format!("inject:{stylesheet}"));
        }

        fn execute_procedural_actions_script(&mut self, script: &str) -> ProceduralScriptResult {
            self.log.push(format!("procedural:{script}"));
            self.procedural_result
                .clone()
                .unwrap_or(ProceduralScriptResult::NoStylesheet)
        }
    }

    /// كاتب JSON تجريبي يمثل الحدّ: يفشل إن طُلب، وإلا يعيد
    /// تمثيلًا ثابتًا لقائمة/سلسلة بما يكفي لفحص الفروع.
    struct FakeJsonWriter {
        fail: bool,
        empty: bool,
    }

    impl JsonWriter for FakeJsonWriter {
        fn write(&mut self, value: &Value) -> Option<String> {
            if self.fail {
                return None;
            }
            if self.empty {
                return Some(String::new());
            }
            match value {
                Value::String(s) => Some(format!("\"{s}\"")),
                Value::List(list) => {
                    let items: Vec<String> = list
                        .0
                        .iter()
                        .filter(|v| v.is_string())
                        .map(|v| format!("\"{}\"", v.get_string()))
                        .collect();
                    Some(format!("[{}]", items.join(",")))
                }
                _ => Some("null".to_string()),
            }
        }
    }

    fn ok_writer() -> FakeJsonWriter {
        FakeJsonWriter {
            fail: false,
            empty: false,
        }
    }

    fn dict(pairs: Vec<(&str, Value)>) -> DictValue {
        DictValue(pairs.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
    }

    fn string_list(items: &[&str]) -> Value {
        Value::List(ListValue(
            items.iter().map(|s| Value::String(s.to_string())).collect(),
        ))
    }

    fn handler(enabled_1st: bool) -> CosmeticFiltersJSHandler {
        let mut h = CosmeticFiltersJSHandler::new(7, false);
        h.enabled_1st_party_cf = enabled_1st;
        h
    }

    #[test]
    fn vetted_search_engines() {
        for host in K_VETTED_SEARCH_ENGINES {
            assert!(is_vetted_search_engine(&format!("{host}.com"), Some("com")));
        }
        assert!(is_vetted_search_engine("google.co.uk", Some("co.uk")));
        assert!(!is_vetted_search_engine("example.com", Some("com")));
        assert!(!is_vetted_search_engine("www.google.com", Some("com")));
        assert!(!is_vetted_search_engine("google.com", None));
        // طول لا يتجاوز registry+1: لا host.
        assert!(!is_vetted_search_engine("com", Some("com")));
        assert!(!is_vetted_search_engine(".com", Some("com")));
    }

    #[test]
    fn perf_ids_start_at_one_and_increment() {
        let mut tracker = CosmeticFilterPerfTracker::default();
        assert_eq!(tracker.on_handle_mutations_begin(), 1);
        tracker.on_handle_mutations_end(1);
        assert_eq!(tracker.on_query_selectors_begin(), 2);
        tracker.on_query_selectors_end(2);
        assert_eq!(tracker.on_handle_mutations_begin(), 3);
    }

    #[test]
    fn platform_and_bound_names() {
        assert_eq!(get_platform(true), "android");
        assert_eq!(get_platform(false), "desktop");
        assert_eq!(bound_function_names(false).len(), 8);
        let with_perf = bound_function_names(true);
        assert_eq!(with_perf.len(), 12);
        assert_eq!(with_perf[0], "hiddenClassIdSelectors");
        assert_eq!(with_perf[7], "getPlatform");
        assert_eq!(with_perf[11], "onQuerySelectorsEnd");
    }

    #[test]
    fn worker_object_and_picker_decisions() {
        assert!(should_create_worker_object(false, false));
        assert!(should_create_worker_object(true, false));
        assert!(!should_create_worker_object(true, true));
        assert!(should_launch_content_picker(false));
        assert!(!should_launch_content_picker(true));
        assert!(!on_is_first_party(false, true));
        assert!(on_is_first_party(true, true));
        assert!(!on_is_first_party(true, false));
        assert_eq!(ensure_connected_decision(true, false), (false, true));
        assert_eq!(ensure_connected_decision(false, true), (true, true));
        assert_eq!(ensure_connected_decision(false, false), (true, false));
        assert!(should_recreate_element_picker_handler(false, true));
        assert!(should_recreate_element_picker_handler(true, false));
        assert!(!should_recreate_element_picker_handler(true, true));
    }

    #[test]
    fn theme_and_localization_property_order() {
        let theme = theme_info_properties(true, -16777216);
        assert_eq!(theme[0].0, "isDarkModeEnabled");
        assert_eq!(theme[0].1, Value::Bool(true));
        assert_eq!(theme[1].0, "bgcolor");
        assert_eq!(theme[1].1, Value::Int(-16777216));

        let loc = ElementPickerLocalization {
            create_enabled_text: "create".to_string(),
            create_disabled_text: "disabled".to_string(),
            manage_text: "manage".to_string(),
            show_rules_text: "show".to_string(),
            hide_rules_text: "hide".to_string(),
            quit_text: "quit".to_string(),
        };
        let props = localized_texts_properties(&loc);
        let names: Vec<&str> = props.iter().map(|(n, _)| *n).collect();
        assert_eq!(
            names,
            vec![
                "btnCreateDisabledText",
                "btnCreateEnabledText",
                "btnManageText",
                "btnShowRulesBoxText",
                "btnHideRulesBoxText",
                "btnQuitText",
            ]
        );
        assert_eq!(props[0].1, Value::String("disabled".to_string()));
        assert_eq!(props[1].1, Value::String("create".to_string()));
    }

    #[test]
    #[should_panic(expected = "CHECK failed: handler")]
    fn missing_element_picker_handler_checks() {
        check_element_picker_handler_present(false);
    }

    #[test]
    #[should_panic(expected = "CHECK failed: CreateDataProperty")]
    fn failed_create_data_property_checks() {
        check_create_data_property(false);
    }

    #[test]
    fn content_settings_client_walk() {
        let frame = |has_client, rules, parent| FrameContentSettings {
            has_client,
            has_content_settings_rules: rules,
            parent,
        };
        // عميل بقواعد في الإطار نفسه.
        assert_eq!(
            get_web_content_settings_client(true, &[frame(true, true, ParentFrame::None)]),
            Some(0)
        );
        // about:blank بلا قواعد يصعد للأب المحلي صاحب القواعد.
        assert_eq!(
            get_web_content_settings_client(
                true,
                &[
                    frame(true, false, ParentFrame::Local),
                    frame(true, true, ParentFrame::None),
                ]
            ),
            Some(1)
        );
        // أب غير محلي: يُرجع عميل الإطار الحالي ولو بلا قواعد.
        assert_eq!(
            get_web_content_settings_client(true, &[frame(true, false, ParentFrame::NonLocal)]),
            Some(0)
        );
        // لا عميل ولا أب: nullptr.
        assert_eq!(
            get_web_content_settings_client(true, &[frame(false, false, ParentFrame::None)]),
            None
        );
        // صعود ثم لا عميل عند القمة: nullptr.
        assert_eq!(
            get_web_content_settings_client(
                true,
                &[
                    frame(false, false, ParentFrame::Local),
                    frame(false, false, ParentFrame::None),
                ]
            ),
            None
        );
    }

    #[test]
    #[should_panic(expected = "CHECK failed: render_frame")]
    fn content_settings_missing_frame_checks() {
        get_web_content_settings_client(false, &[]);
    }

    fn process_inputs() -> ProcessUrlInputs {
        ProcessUrlInputs {
            connected: true,
            url_is_empty: false,
            url_is_valid: true,
            render_frame_present: true,
            has_content_settings: true,
            force_cosmetic_filtering: false,
            page_in_reader_mode: false,
            cosmetic_filtering_enabled: true,
            cross_origin_to_outermost_main_frame: false,
            first_party_cosmetic_filtering_enabled: false,
            same_domain_or_host_youtube: false,
        }
    }

    #[test]
    fn process_url_branches() {
        let mut h = handler(true);
        // غير متصل / فارغ / غير صالح: false ويُصفَّر العلم.
        for mutate in [
            |i: &mut ProcessUrlInputs| i.connected = false,
            |i: &mut ProcessUrlInputs| i.url_is_empty = true,
            |i: &mut ProcessUrlInputs| i.url_is_valid = false,
        ] {
            h.enabled_1st_party_cf = true;
            let mut inputs = process_inputs();
            mutate(&mut inputs);
            assert!(!h.process_url("https://example.com/", inputs));
            assert!(!h.enabled_1st_party_cf());
        }
        // وضع القارئ يوقف حتى مع الإجبار.
        let mut inputs = process_inputs();
        inputs.page_in_reader_mode = true;
        inputs.force_cosmetic_filtering = true;
        assert!(!h.process_url("https://example.com/", inputs));
        // معطل بالإعدادات وبلا إجبار: false.
        let mut inputs = process_inputs();
        inputs.cosmetic_filtering_enabled = false;
        assert!(!h.process_url("https://example.com/", inputs));
        // الإجبار يتجاوز الإعدادات ويشعل الطرف الأول.
        inputs.force_cosmetic_filtering = true;
        assert!(h.process_url("https://example.com/", inputs));
        assert!(h.enabled_1st_party_cf());
        // كل سبب من أسباب الطرف الأول وحده.
        for mutate in [
            |i: &mut ProcessUrlInputs| i.cross_origin_to_outermost_main_frame = true,
            |i: &mut ProcessUrlInputs| i.first_party_cosmetic_filtering_enabled = true,
            |i: &mut ProcessUrlInputs| i.same_domain_or_host_youtube = true,
        ] {
            let mut inputs = process_inputs();
            mutate(&mut inputs);
            assert!(h.process_url("https://example.com/", inputs));
            assert!(h.enabled_1st_party_cf());
        }
        // بلا أي سبب: يكمل والطرف الأول مطفأ.
        assert!(h.process_url("https://example.com/", process_inputs()));
        assert!(!h.enabled_1st_party_cf());
    }

    #[test]
    #[should_panic(expected = "CHECK failed: content_settings")]
    fn process_url_missing_content_settings_checks() {
        let mut h = handler(false);
        let mut inputs = process_inputs();
        inputs.has_content_settings = false;
        h.process_url("https://example.com/", inputs);
    }

    #[test]
    fn process_url_malformed_returns_before_content_settings_check() {
        // ترتيب الأصل: فحص الاتصال/الفراغ/الصلاحية قبل CHECK.
        let mut h = handler(false);
        let mut inputs = process_inputs();
        inputs.url_is_valid = false;
        inputs.has_content_settings = false;
        assert!(!h.process_url("https://example.com/", inputs));
    }

    #[test]
    fn on_url_resources_decision() {
        assert_eq!(
            on_url_cosmetic_resources_decision(false, true),
            OnUrlCosmeticResourcesDecision::ReturnWithoutCallback
        );
        assert_eq!(
            on_url_cosmetic_resources_decision(true, true),
            OnUrlCosmeticResourcesDecision::StoreAndRunCallback { store_dict: true }
        );
        assert_eq!(
            on_url_cosmetic_resources_decision(true, false),
            OnUrlCosmeticResourcesDecision::StoreAndRunCallback { store_dict: false }
        );
    }

    #[test]
    fn add_javascript_object_to_frame_branches() {
        let mut h = handler(false);
        h.bundle_injected = true;
        // سياق فارغ: عودة دون تصفير.
        assert!(!h.add_javascript_object_to_frame(true, true));
        assert!(h.bundle_injected());
        assert!(h.add_javascript_object_to_frame(true, false));
        assert!(!h.bundle_injected());
    }

    #[test]
    #[should_panic(expected = "CHECK failed: render_frame_")]
    fn add_javascript_object_missing_frame_checks() {
        let mut h = handler(false);
        h.add_javascript_object_to_frame(false, true);
    }

    #[test]
    fn observing_bundle_entry_point_state() {
        let mut h = handler(false);
        let mut executor = FakeExecutor::default();
        assert!(h.execute_observing_bundle_entry_point(&mut executor, true, "BUNDLE"));
        assert!(h.bundle_injected());
        assert!(h.execute_observing_bundle_entry_point(&mut executor, true, "BUNDLE"));
        assert_eq!(
            executor.log,
            vec![
                "run_js:BUNDLE".to_string(),
                format!("run_js:{K_OBSERVING_SCRIPTLET_ENTRY_POINT}"),
            ]
        );
        // فشل أول حقن: العلم مضبوط قبل التنفيذ كما في الأصل.
        let mut h = handler(false);
        let mut executor = FakeExecutor {
            run_js_results: vec![false],
            ..Default::default()
        };
        assert!(!h.execute_observing_bundle_entry_point(&mut executor, true, "BUNDLE"));
        assert!(h.bundle_injected());
    }

    #[test]
    #[should_panic(expected = "CHECK failed: web_frame")]
    fn observing_bundle_missing_web_frame_checks() {
        let mut h = handler(false);
        let mut executor = FakeExecutor::default();
        h.execute_observing_bundle_entry_point(&mut executor, false, "BUNDLE");
    }

    #[test]
    fn css_routine_aggressive_injects_hide_and_force() {
        let mut h = handler(true);
        let mut executor = FakeExecutor::default();
        let resources = dict(vec![
            ("exceptions", string_list(&[".keep"])),
            ("hide_selectors", string_list(&[".ad", "#banner"])),
            ("force_hide_selectors", string_list(&[".force"])),
        ]);
        h.css_rules_routine(
            &mut executor,
            &mut ok_writer(),
            &resources,
            true,
            "BUNDLE",
            "example.com",
            Some("com"),
        );
        assert_eq!(h.exceptions(), [".keep".to_string()]);
        assert_eq!(
            executor.log,
            vec![
                "inject:.ad{display:none !important}#banner{display:none !important}\
                 .force{display:none !important}"
                    .to_string()
            ]
        );
    }

    #[test]
    fn css_routine_non_aggressive_runs_script_then_bundle() {
        let mut h = handler(false);
        let mut executor = FakeExecutor::default();
        let resources = dict(vec![("hide_selectors", string_list(&[".ad"]))]);
        h.css_rules_routine(
            &mut executor,
            &mut ok_writer(),
            &resources,
            true,
            "BUNDLE",
            "example.com",
            Some("com"),
        );
        assert_eq!(executor.log.len(), 2);
        assert!(executor.log[0].contains("const selectors = [\".ad\"];"));
        assert_eq!(executor.log[1], "run_js:BUNDLE");
    }

    #[test]
    fn css_routine_vetted_engine_skips_hide_but_not_force() {
        let mut h = handler(false);
        let mut executor = FakeExecutor::default();
        let resources = dict(vec![
            ("hide_selectors", string_list(&[".ad"])),
            ("force_hide_selectors", string_list(&[".force"])),
        ]);
        h.css_rules_routine(
            &mut executor,
            &mut ok_writer(),
            &resources,
            true,
            "BUNDLE",
            "google.com",
            Some("com"),
        );
        assert_eq!(
            executor.log,
            vec![
                "inject:.force{display:none !important}".to_string(),
                "run_js:BUNDLE".to_string(),
            ]
        );
    }

    #[test]
    fn css_routine_run_js_failure_returns_before_force() {
        let mut h = handler(false);
        let mut executor = FakeExecutor {
            run_js_results: vec![false],
            ..Default::default()
        };
        let resources = dict(vec![
            ("hide_selectors", string_list(&[".ad"])),
            ("force_hide_selectors", string_list(&[".force"])),
        ]);
        h.css_rules_routine(
            &mut executor,
            &mut ok_writer(),
            &resources,
            true,
            "BUNDLE",
            "example.com",
            Some("com"),
        );
        assert_eq!(executor.log.len(), 1);
        assert!(executor.log[0].starts_with("run_js:"));
    }

    #[test]
    fn css_routine_json_write_failure_falls_back_to_empty_list() {
        let mut h = handler(false);
        let mut executor = FakeExecutor::default();
        let resources = dict(vec![("hide_selectors", string_list(&[".ad"]))]);
        h.css_rules_routine(
            &mut executor,
            &mut FakeJsonWriter {
                fail: true,
                empty: false,
            },
            &resources,
            true,
            "BUNDLE",
            "example.com",
            Some("com"),
        );
        assert!(executor.log[0].contains("const selectors = [];"));
    }

    #[test]
    fn on_hidden_generichide_and_missing_hide_return() {
        let mut h = handler(false);
        h.generichide = true;
        let mut executor = FakeExecutor::default();
        let result = dict(vec![("hide_selectors", string_list(&[".ad"]))]);
        h.on_hidden_class_id_selectors(
            &mut executor,
            &mut ok_writer(),
            &result,
            true,
            "BUNDLE",
            "example.com",
            Some("com"),
        );
        assert!(executor.log.is_empty());

        let mut h = handler(false);
        let result = dict(vec![("force_hide_selectors", string_list(&[".f"]))]);
        h.on_hidden_class_id_selectors(
            &mut executor,
            &mut ok_writer(),
            &result,
            true,
            "BUNDLE",
            "example.com",
            Some("com"),
        );
        assert!(executor.log.is_empty());
    }

    #[test]
    fn on_hidden_force_then_vetted_return() {
        let mut h = handler(false);
        let mut executor = FakeExecutor::default();
        let result = dict(vec![
            ("hide_selectors", string_list(&[".ad"])),
            ("force_hide_selectors", string_list(&[".force"])),
        ]);
        h.on_hidden_class_id_selectors(
            &mut executor,
            &mut ok_writer(),
            &result,
            true,
            "BUNDLE",
            "bing.com",
            Some("com"),
        );
        assert_eq!(
            executor.log,
            vec!["inject:.force{display:none !important}".to_string()]
        );
    }

    #[test]
    fn on_hidden_aggressive_injects_even_empty_stylesheet() {
        // كل العناصر غير سلاسل: الأصل يحقن ورقة فارغة في
        // فرعي force والعدواني بلا فحص فراغ.
        let mut h = handler(true);
        let mut executor = FakeExecutor::default();
        let result = dict(vec![
            (
                "hide_selectors",
                Value::List(ListValue(vec![Value::Int(1)])),
            ),
            (
                "force_hide_selectors",
                Value::List(ListValue(vec![Value::Bool(true)])),
            ),
        ]);
        h.on_hidden_class_id_selectors(
            &mut executor,
            &mut ok_writer(),
            &result,
            true,
            "BUNDLE",
            "example.com",
            Some("com"),
        );
        assert_eq!(
            executor.log,
            vec!["inject:".to_string(), "inject:".to_string()]
        );
    }

    #[test]
    fn on_hidden_non_aggressive_empty_list_skips_script_but_runs_bundle() {
        let mut h = handler(false);
        let mut executor = FakeExecutor::default();
        let result = dict(vec![("hide_selectors", string_list(&[]))]);
        h.on_hidden_class_id_selectors(
            &mut executor,
            &mut ok_writer(),
            &result,
            true,
            "BUNDLE",
            "example.com",
            Some("com"),
        );
        assert_eq!(executor.log, vec!["run_js:BUNDLE".to_string()]);
    }

    #[test]
    fn apply_rules_early_returns() {
        let mut h = handler(false);
        let mut executor = FakeExecutor::default();
        // لا قاموس موارد.
        h.apply_rules(
            &mut executor,
            &mut ok_writer(),
            false,
            true,
            false,
            false,
            true,
            "1000",
            "1000",
            "100",
            "BUNDLE",
            "example.com",
            Some("com"),
        );
        assert!(executor.log.is_empty());
        // إطار مؤقت.
        h.resources_dict = Some(dict(vec![]));
        h.apply_rules(
            &mut executor,
            &mut ok_writer(),
            true,
            true,
            false,
            false,
            true,
            "1000",
            "1000",
            "100",
            "BUNDLE",
            "example.com",
            Some("com"),
        );
        assert!(executor.log.is_empty());
    }

    #[test]
    fn apply_rules_full_order_main_frame() {
        let mut h = handler(true);
        let mut executor = FakeExecutor {
            procedural_result: Some(ProceduralScriptResult::Stylesheet(
                ".p{color:red}".to_string(),
            )),
            ..Default::default()
        };
        let resources = dict(vec![
            ("injected_script", Value::String("scriptlet()".to_string())),
            ("generichide", Value::Bool(true)),
            (
                "procedural_actions_script",
                Value::String("PROC".to_string()),
            ),
            ("hide_selectors", string_list(&[".ad"])),
        ]);
        h.resources_dict = Some(resources);
        h.apply_rules(
            &mut executor,
            &mut ok_writer(),
            false,
            true,
            true,
            false,
            true,
            "1000",
            "1000",
            "100",
            "BUNDLE",
            "example.com",
            Some("com"),
        );
        assert!(h.generichide());
        assert_eq!(executor.log.len(), 6);
        // سكربت scriptlet أولًا وفيه globals وJSON المحقون.
        assert!(executor.log[0].contains("deAmpEnabled = true"));
        assert!(executor.log[0].contains("\"scriptlet()\""));
        // pre-init: إطار رئيسي يعني undefined للتأخير.
        assert!(executor.log[1].contains("CC.hide1pContent = true;"));
        assert!(executor.log[1].contains("CC.generichide = true;"));
        assert!(executor.log[1].contains("CC.firstSelectorsPollingDelayMs = undefined;"));
        assert!(executor.log[1].contains("CC.switchToSelectorsPollingThreshold = 1000;"));
        assert!(executor.log[1].contains("CC.fetchNewClassIdRulesThrottlingMs = 100;"));
        assert_eq!(executor.log[2], "procedural:PROC");
        assert_eq!(executor.log[3], "inject:.p{color:red}");
        // الحزمة ثم CSS الروتيني العدواني... ترتيب الأصل:
        // ExecuteObservingBundleEntryPoint قبل CSSRulesRoutine.
        assert_eq!(executor.log[4], "run_js:BUNDLE");
        assert_eq!(
            executor.log[5],
            "inject:.ad{display:none !important}".to_string()
        );
    }

    #[test]
    fn apply_rules_subframe_delay_and_detached_procedural() {
        let mut h = handler(false);
        let mut executor = FakeExecutor {
            procedural_result: Some(ProceduralScriptResult::FrameDetached),
            ..Default::default()
        };
        let resources = dict(vec![
            (
                "procedural_actions_script",
                Value::String("PROC".to_string()),
            ),
            ("hide_selectors", string_list(&[".ad"])),
        ]);
        h.resources_dict = Some(resources);
        h.apply_rules(
            &mut executor,
            &mut ok_writer(),
            false,
            true,
            false,
            false,
            false,
            "1000",
            "1000",
            "100",
            "BUNDLE",
            "example.com",
            Some("com"),
        );
        // انفصال الإطار يوقف قبل الحزمة وCSS.
        assert_eq!(executor.log.len(), 2);
        assert!(executor.log[0].contains("CC.firstSelectorsPollingDelayMs = 1000;"));
        assert!(executor.log[0].contains("CC.hide1pContent = false;"));
        assert!(executor.log[0].contains("CC.generichide = false;"));
        assert_eq!(executor.log[1], "procedural:PROC");
    }

    #[test]
    fn apply_rules_scriptlet_run_failure_returns() {
        let mut h = handler(false);
        let mut executor = FakeExecutor {
            run_js_results: vec![false],
            ..Default::default()
        };
        let resources = dict(vec![(
            "injected_script",
            Value::String("scriptlet()".to_string()),
        )]);
        h.resources_dict = Some(resources);
        h.apply_rules(
            &mut executor,
            &mut ok_writer(),
            false,
            true,
            false,
            true,
            true,
            "1000",
            "1000",
            "100",
            "BUNDLE",
            "example.com",
            Some("com"),
        );
        assert_eq!(executor.log.len(), 1);
        assert!(executor.log[0].contains("canDebug"));
    }

    #[test]
    fn str_format_missing_placeholder_does_not_abort() {
        // مصنف ج سابقًا: لا expect؛ القوالب الحقيقية كلها
        // بمواضع مطابقة، والغياب يبقي النص كما هو.
        assert_eq!(str_format("a %s b %s", &["1", "2"]), "a 1 b 2");
        assert_eq!(str_format("a %s b", &["1", "extra"]), "a 1 b");
        assert_eq!(str_format("plain", &["x"]), "plain");
        // النص المستبدَل لا يُعاد مسحه.
        assert_eq!(str_format("%s %s", &["%s", "y"]), "%s y");
    }

    #[test]
    fn vetted_engine_non_boundary_input_does_not_panic() {
        // قصّ بايتات الأصل: مدخل حدّي غير متسق يقع قصّه
        // وسط حرف متعدد البايتات يعيد false لا إيقافًا.
        assert!(!is_vetted_search_engine("\u{e9}x", Some("x")));
        assert!(is_vetted_search_engine("google.com", Some("com")));
    }

    #[test]
    fn perf_id_wraps_at_i32_max() {
        let mut counter = PerfIdCounter { counter: i32::MAX };
        assert_eq!(counter.make_unique_perf_id(), i32::MIN);
    }

    #[test]
    fn disconnect_and_resolver_decisions() {
        assert!(on_remote_disconnect_decision(true));
        assert!(!on_remote_disconnect_decision(false));
        assert!(!should_request_element_picker_info(true));
        assert!(should_request_element_picker_info(false));
        assert!(make_cosmetic_filters_handler(true));
    }

    #[test]
    #[should_panic(expected = "CHECK failed: handler")]
    fn make_handler_missing_checks() {
        make_cosmetic_filters_handler(false);
    }

    #[test]
    #[should_panic(expected = "CHECK failed: CreateDataProperty")]
    fn theme_properties_checked_first_failure_checks() {
        theme_info_properties_checked(true, 0, [false, true]);
    }

    #[test]
    fn checked_property_builders_pass_when_created() {
        assert_eq!(
            theme_info_properties_checked(false, 7, [true, true])[1].1,
            Value::Int(7)
        );
        let loc = ElementPickerLocalization::default();
        assert_eq!(localized_texts_properties_checked(&loc, [true; 6]).len(), 6);
    }

    #[test]
    #[should_panic(expected = "CHECK failed: render_frame")]
    fn process_url_missing_render_frame_checks() {
        let mut h = handler(false);
        let mut inputs = process_inputs();
        inputs.render_frame_present = false;
        h.process_url("https://example.com/", inputs);
    }

    #[test]
    fn process_url_stores_url_and_clears_resources_even_on_early_return() {
        let mut h = handler(false);
        h.resources_dict = Some(dict(vec![]));
        let mut inputs = process_inputs();
        inputs.url_is_valid = false;
        inputs.render_frame_present = false;
        inputs.has_content_settings = false;
        // رابط مشوّه يعود قبل CHECKي الإطار والمحتوى، لكن
        // بعد تصفير القاموس وتخزين الرابط كما في الأصل.
        assert!(!h.process_url("not a url", inputs));
        assert_eq!(h.url(), "not a url");
        assert!(h.resources_dict().is_none());
    }

    #[test]
    fn url_resources_result_storage_branches() {
        let mut h = handler(false);
        // ناتج غير قاموسي في المسار المتزامن: لا تخزين.
        assert!(!h.store_url_cosmetic_resources_result(Value::Null));
        assert!(h.resources_dict().is_none());
        assert!(h.store_url_cosmetic_resources_result(Value::Dict(dict(vec![]))));
        assert!(h.resources_dict().is_some());
        // callback غير متصل: لا تخزين ولا تشغيل.
        let decision = h.on_url_cosmetic_resources(
            false,
            Value::Dict(dict(vec![("generichide", Value::Bool(true))])),
        );
        assert_eq!(
            decision,
            OnUrlCosmeticResourcesDecision::ReturnWithoutCallback
        );
        assert!(h
            .resources_dict()
            .unwrap()
            .find_bool("generichide")
            .is_none());
        // متصل: تخزين ثم callback.
        let decision = h.on_url_cosmetic_resources(
            true,
            Value::Dict(dict(vec![("generichide", Value::Bool(true))])),
        );
        assert_eq!(
            decision,
            OnUrlCosmeticResourcesDecision::StoreAndRunCallback { store_dict: true }
        );
        assert_eq!(
            h.resources_dict().unwrap().find_bool("generichide"),
            Some(true)
        );
    }

    #[test]
    fn bound_function_names_full_order() {
        assert_eq!(
            bound_function_names(true),
            vec![
                "hiddenClassIdSelectors",
                "isFirstPartyUrl",
                "injectStylesheet",
                "addSiteCosmeticFilter",
                "manageCustomFilters",
                "getElementPickerThemeInfo",
                "getLocalizedTexts",
                "getPlatform",
                "onHandleMutationsBegin",
                "onHandleMutationsEnd",
                "onQuerySelectorsBegin",
                "onQuerySelectorsEnd",
            ]
        );
    }

    #[test]
    fn apply_rules_json_write_failure_skips_scriptlet_only() {
        // فشل JSONWriter على injected_script: لا scriptlet،
        // ويكمل pre-init والحزمة كما في الأصل.
        let mut h = handler(true);
        h.resources_dict = Some(dict(vec![(
            "injected_script",
            Value::String("scriptlet()".to_string()),
        )]));
        let mut executor = FakeExecutor::default();
        h.apply_rules(
            &mut executor,
            &mut FakeJsonWriter {
                fail: true,
                empty: false,
            },
            false,
            true,
            false,
            false,
            true,
            "1000",
            "1000",
            "100",
            "BUNDLE",
            "example.com",
            Some("com"),
        );
        assert_eq!(executor.log.len(), 2);
        assert!(executor.log[0].contains("window.content_cosmetic = {};"));
        assert_eq!(executor.log[1], "run_js:BUNDLE");
    }

    #[test]
    fn apply_rules_pre_init_failure_and_procedural_no_stylesheet() {
        // فشل pre-init يوقف قبل الإجرائي والحزمة وCSS.
        let mut h = handler(false);
        h.resources_dict = Some(dict(vec![(
            "procedural_actions_script",
            Value::String("PROC".to_string()),
        )]));
        let mut executor = FakeExecutor {
            run_js_results: vec![false],
            ..Default::default()
        };
        h.apply_rules(
            &mut executor,
            &mut ok_writer(),
            false,
            true,
            false,
            false,
            true,
            "1000",
            "1000",
            "100",
            "BUNDLE",
            "example.com",
            Some("com"),
        );
        assert_eq!(executor.log.len(), 1);
        // نتيجة إجرائية بلا ورقة: لا حقن ويكمل للحزمة.
        let mut executor = FakeExecutor::default();
        h.apply_rules(
            &mut executor,
            &mut ok_writer(),
            false,
            true,
            false,
            false,
            true,
            "1000",
            "1000",
            "100",
            "BUNDLE",
            "example.com",
            Some("com"),
        );
        // pre-init ثم إجرائي ثم حزمة، ثم CSS الروتيني غير
        // العدواني ينادي نقطة دخول الحزمة ثانية كما الأصل.
        assert_eq!(executor.log.len(), 4);
        assert_eq!(executor.log[1], "procedural:PROC");
        assert_eq!(executor.log[2], "run_js:BUNDLE");
        assert_eq!(
            executor.log[3],
            format!("run_js:{K_OBSERVING_SCRIPTLET_ENTRY_POINT}")
        );
    }

    #[test]
    fn css_exceptions_accumulate_across_calls() {
        let mut h = handler(true);
        let mut executor = FakeExecutor::default();
        for name in [".one", ".two"] {
            let resources = dict(vec![("exceptions", string_list(&[name]))]);
            h.css_rules_routine(
                &mut executor,
                &mut ok_writer(),
                &resources,
                true,
                "BUNDLE",
                "example.com",
                Some("com"),
            );
        }
        assert_eq!(h.exceptions(), [".one".to_string(), ".two".to_string()]);
    }

    #[test]
    fn on_hidden_json_failure_and_run_js_failure() {
        // فشل الكتابة: [] كما في فحص !Write || empty.
        let mut h = handler(false);
        let mut executor = FakeExecutor::default();
        let result = dict(vec![("hide_selectors", string_list(&[".ad"]))]);
        h.on_hidden_class_id_selectors(
            &mut executor,
            &mut FakeJsonWriter {
                fail: true,
                empty: false,
            },
            &result,
            true,
            "BUNDLE",
            "example.com",
            Some("com"),
        );
        assert!(executor.log[0].contains("const selectors = [];"));
        assert_eq!(executor.log[1], "run_js:BUNDLE");
        // فشل RunJS: عودة قبل الحزمة.
        let mut executor = FakeExecutor {
            run_js_results: vec![false],
            ..Default::default()
        };
        h.on_hidden_class_id_selectors(
            &mut executor,
            &mut ok_writer(),
            &result,
            true,
            "BUNDLE",
            "example.com",
            Some("com"),
        );
        assert_eq!(executor.log.len(), 1);
    }

    #[test]
    fn templates_keep_original_shape() {
        assert!(K_SCRIPTLET_INIT_SCRIPT.starts_with("(function() {"));
        assert_eq!(K_SCRIPTLET_INIT_SCRIPT.matches("%s").count(), 2);
        assert!(K_PRE_INIT_SCRIPT.contains("window.content_cosmetic == undefined"));
        assert_eq!(K_COSMETIC_FILTERING_INIT_SCRIPT.matches("%s").count(), 5);
        assert!(K_HIDE_SELECTORS_INJECT_SCRIPT.contains("const selectors = %s;"));
        assert!(K_HIDE_SELECTORS_INJECT_SCRIPT
            .contains("Brave Shields ignored an invalid CSS injection: "));
    }
}
