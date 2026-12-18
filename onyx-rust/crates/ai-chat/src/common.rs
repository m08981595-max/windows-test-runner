// Copyright (c) 2023 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! منطق `core/common` النقي لمساعد ONYX RUST — مقابلنا الخاص
//! لشكل مساعد Brave واستعماله وقدراته (SPEC بند 25)، مبني على
//! ترجمة حرفية إلى Rust
//! من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفات:
//! - `components/ai_chat/core/common/buildflags/buildflags.gni`
//!   و`buildflags/BUILD.gn` (افتراضيات أعلام البناء ومفتاح الخدمة)
//! - `components/ai_chat/core/common/constants.h` (الثوابت كلها)
//! - `components/ai_chat/core/common/features.h` و`features.cc`
//!   (الـfeatures الثلاثون وبارامتراتها الـ23 وقرارات `Is*`)
//! - `components/ai_chat/core/common/pref_names.h` (في
//!   [`crate::pref_names`]) و`pref_names.cc` (خطط التسجيل هنا)
//! - `components/ai_chat/core/common/utils.h` و`utils.cc`
//!   واختباراتهما `utils_unittest.cc`
//! - `components/ai_chat/core/common/ai_chat_urls.h` و`.cc`
//! - `components/ai_chat/core/common/leo_workspace_util.h`
//!   واختباراته `leo_workspace_util_unittest.cc`
//! - مدخلات حدود حرفيًا من مصدرها خارج الوحدة:
//!   `components/constants/webui_url_constants.h`
//!   (`kAIChatUIURL` فقط، لأن `ai_chat_urls.cc` يستهلكه).
//!
//! ما ليس هنا صراحة: خدمة النماذج وسيرفراتها (نقاط النماذج،
//! الاعتمادات المميزة، المشاركة، البحث الغني) ليست في السورس
//! أصلًا — العميل فقط هو ميدان الترجمة. بهوية بند 25 لا نقطة
//! Brave ولا مفتاحها ولا وجهتها هنا: وجهات خدمتنا (مشاركة
//! المحادثة، ودجت البحث الغني) فارغة = غير مضبوطة حتى تقوم
//! خدمتنا على نطاقنا، ولا يُخترع نطاق، والمساعد يعمل الآن
//! بنموذج يضبطه المستخدم (BYOM/محلي) كما في صفحة shell.
//! اسم المساعد التجاري قرار عبد الله المعلّق في دراسة الخدمات؛
//! العرض الحالي «مساعد ONYX RUST» من اسم المنتج نفسه لا اسم
//! مخترع جديد. بقية `core/common`
//! (`prefs.{h,cc}` و`proto_conversion` و`yt_util` والـmojom)
//! وبقية `components/ai_chat/` لم تُترجم بعد.
//!
//! ## حدود الربط (عيوب مطابقة صريحة، لا تمرير كأنها مطابقة)
//! - `base::FeatureList`/`FeatureParam` (Chromium): القيم
//!   الحالية تصل كمدخلات ([`AiChatFeatures`]) والافتراضيات
//!   والبارامترات مترجمة حرفيًا؛ قراءة field trials ليست هنا.
//!   أسماء الـfeatures النصية غير الصريحة يولّدها ماكرو
//!   `BASE_FEATURE` في طبقة Chromium غير الموجودة في اللقطة،
//!   فلا تُخترع هنا؛ الصريحة الستة فقط منقولة.
//! - `PrefService`/`PrefRegistrySimple`: التسجيل خطة بترتيب
//!   الأصل وشروطه، والكتابة في `IsShowAIChatInputOnNewTabPage`
//!   خطة كتابة؛ التنفيذ عند حد الربط. `CHECK(local_state)`
//!   انهيار في الأصل ولا مقابل له هنا.
//! - `GURL` (تحليل/تطبيع الروابط): المدخل مكوّنات محللة
//!   ([`UrlParts`]) كما يعيدها `GURL`، و`ConversationUrl`
//!   الأصلية تبني `GURL` بتخصيص؛ هنا بادئة ثابتة والجمع عند
//!   المستدعي. قيم مخططات `url::k*Scheme` من Chromium.
//! - نطاق خدمة بحثنا (بيئة/CLI عند حد الربط): نتيجته مدخل
//!   لـ[`is_onyx_search_url`]، ولا نطاق بحث Brave ثابت هنا.
//!
//! ## قرارات الأداء
//! - صفر تخصيص ذاكرة في كل المسارات: ثوابت `&'static str`،
//!   وقرارات `const fn` فوق structs صغيرة، وجداول تسجيل ثابتة
//!   تُصفّى بمكرِّر، ونتائج مقترضة من المدخلات.
//! - لا تبعيات خارجية إطلاقًا.

use std::time::Duration;

use crate::pref_names as prefs;

/// المنصة كما تظهر في شروط `BUILDFLAG(IS_*)` في ملفات الوحدة.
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
    pub const fn is_android(self) -> bool {
        matches!(self, Platform::Android)
    }
    pub const fn is_ios(self) -> bool {
        matches!(self, Platform::Ios)
    }
}

/// افتراضيات أعلام البناء من `buildflags.gni` بالضبط. هذه قيم
/// `declare_args` الافتراضية؛ GN يستطيع تجاوزها عند البناء.
/// `features.h` فيه `static_assert(BUILDFLAG(ENABLE_AI_CHAT))`:
/// وحدة الـfeatures لا تُبنى أصلًا إن عُطّل `enable_ai_chat`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BuildFlags {
    /// `enable_ai_chat` = `!origin_branded` (بناء أصل بلا مساعد)
    pub enable_ai_chat: bool,
    /// `enable_ai_chat_agent_profile` =
    /// `enable_ai_chat && !is_android`
    pub enable_ai_chat_agent_profile: bool,
    /// `enable_ai_chat_tab_management_tool` =
    /// `enable_ai_chat && !is_android`
    pub enable_ai_chat_tab_management_tool: bool,
}

/// يقابل حسابات `buildflags.gni` بترتيبها.
pub const fn default_build_flags(platform: Platform, origin_branded: bool) -> BuildFlags {
    let enable_ai_chat = !origin_branded;
    BuildFlags {
        enable_ai_chat,
        enable_ai_chat_agent_profile: enable_ai_chat && !platform.is_android(),
        enable_ai_chat_tab_management_tool: enable_ai_chat && !platform.is_android(),
    }
}

/// لا مفتاح خدمة مضمّن في العميل إطلاقًا (بند 25): الأصل كان
/// يحقن مفتاح خدمته عند البناء الرسمي ليوقّع طلبات لخدمته؛
/// عندنا مفاتيح المزودين على خادمنا وحده إن قامت بوابتنا، أو
/// مفتاح المستخدم نفسه في BYOM محفوظًا محليًا مشفرًا — لا
/// ثابت مفتاح هنا ولا آلية توقيع لخدمة غيرنا.
pub const EMBEDDED_SERVICE_KEY: Option<&str> = None;

/// اسم عرض مساعدنا الحالي من اسم المنتج (قرار الاسم التجاري
/// لعبد الله معلّق؛ لا اسم Brave ولا شعاره).
pub const ASSISTANT_DISPLAY_NAME: &str = "مساعد ONYX RUST";

/// ثوابت `constants.h` كلها، بقيمها وترتيبها.
pub mod constants {
    /// `kOnyxSearchURLPrefix`
    pub const ONYX_SEARCH_URL_PREFIX: &str = "search";

    /// `kBraveUntrustedContentOpenTag`
    pub const ONYX_UNTRUSTED_CONTENT_OPEN_TAG: &str = "<onyx_untrusted_content>";
    /// `kBraveUntrustedContentCloseTag`
    pub const ONYX_UNTRUSTED_CONTENT_CLOSE_TAG: &str = "</onyx_untrusted_content>";
    /// `kBraveUntrustedContentTagName`
    pub const ONYX_UNTRUSTED_CONTENT_TAG_NAME: &str = "onyx_untrusted_content";

    /// `kAllowedContentSchemes`: في الأصل
    /// `MakeFixedFlatSet({kHttpsScheme, kHttpScheme, kFileScheme,
    /// kDataScheme})` والمجموعة المسطحة تفرز داخليًا، فالترتيب
    /// هنا هو ترتيبها الفعلي المرتب. قيم المخططات نفسها من
    /// `url/url_constants.h` في Chromium (حد خارج اللقطة).
    pub const ALLOWED_CONTENT_SCHEMES: &[&str] = &["data", "file", "http", "https"];

    /// عضوية `kAllowedContentSchemes` ببحث ثنائي على الشريحة
    /// المرتبة، كما يفعل `fixed_flat_set::contains` في الأصل.
    pub fn is_allowed_content_scheme(scheme: &str) -> bool {
        ALLOWED_CONTENT_SCHEMES.binary_search(&scheme).is_ok()
    }

    /// `kChatAutomaticModelKey` — مفتاح النموذج التلقائي.
    pub const CHAT_AUTOMATIC_MODEL_KEY: &str = "chat-automatic";
    /// `kClaudeSonnetModelKey` — مفتاح نموذج Claude Sonnet.
    pub const CLAUDE_SONNET_MODEL_KEY: &str = "chat-claude-sonnet";

    /// `kCustomModelItemModelKey` — مفتاح prefs النماذج المخصصة.
    pub const CUSTOM_MODEL_ITEM_MODEL_KEY: &str = "model_request_name";
    /// `kCustomModelItemEndpointUrlKey`
    pub const CUSTOM_MODEL_ITEM_ENDPOINT_URL_KEY: &str = "endpoint_url";

    /// `kFaviconDataURLSizeInPixels`
    pub const FAVICON_DATA_URL_SIZE_IN_PIXELS: i32 = 64;

    /// `kAIChatCodeSandboxUIHost`
    pub const AI_CHAT_CODE_SANDBOX_UI_HOST: &str = "aichat-code-sandbox";
    /// `kAIChatCodeSandboxUIURL`
    pub const AI_CHAT_CODE_SANDBOX_UI_URL: &str = "chrome-untrusted://aichat-code-sandbox/";

    /// `kAIChatWorkspaceUIHost`
    pub const AI_CHAT_WORKSPACE_UI_HOST: &str = "onyx-workspace";
    /// `kAIChatWorkspaceUIHostSuffix` — الأصل فيه
    /// `static_assert` أن اللاحقة بعد النقطة هي المضيف نفسه.
    pub const AI_CHAT_WORKSPACE_UI_HOST_SUFFIX: &str = ".onyx-workspace";
    /// `kAIChatWorkspaceViewUIHostPrefix`
    pub const AI_CHAT_WORKSPACE_VIEW_UI_HOST_PREFIX: &str = "view.";
    /// `kAIChatWorkspaceScheme`
    pub const AI_CHAT_WORKSPACE_SCHEME: &str = "workspace";
}

/// حالة الـfeatures الثلاثين وافتراضياتها كما في `features.cc`
/// بالضبط وبترتيب تعريفها. `tab_management_tool` قيمة
/// `Option` لأن الأصل لا يعرّف الـfeature أصلًا إلا تحت
/// `BUILDFLAG(ENABLE_AI_CHAT_TAB_MANAGEMENT_TOOL)`، فغيابه ليس
/// `false`. القيم الحالية (بعد field trials) تصل من حد
/// `FeatureList`؛ [`AiChatFeatures::defaults`] هي الافتراضيات
/// الحرفية فقط.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct AiChatFeatures {
    /// `kAIChat`: مفعّل افتراضيًا.
    pub ai_chat: bool,
    /// `kAIChatRemoteModelsConfig`: معطّل افتراضيًا.
    pub ai_chat_remote_models_config: bool,
    /// `kAIChatHistory`: مفعّل افتراضيًا.
    pub ai_chat_history: bool,
    /// `kAIChatFirst`: معطّل افتراضيًا.
    pub ai_chat_first: bool,
    /// `kAIChatUserChoiceTool`: مفعّل افتراضيًا.
    pub ai_chat_user_choice_tool: bool,
    /// `kAIChatWorkspaceTools`: معطّل افتراضيًا.
    pub ai_chat_workspace_tools: bool,
    /// `kAIChatAgentProfile`: معطّل افتراضيًا.
    pub ai_chat_agent_profile: bool,
    /// `kAIChatContentAgentMainProfiles`: معطّل افتراضيًا.
    pub ai_chat_content_agent_main_profiles: bool,
    /// `kAIChatDetailedPageContentExtraction`: معطّل افتراضيًا.
    pub ai_chat_detailed_page_content_extraction: bool,
    /// `kAIChatGlobalSidePanelEverywhere`: مفعّل افتراضيًا.
    pub ai_chat_global_side_panel_everywhere: bool,
    /// `kAIChatMoveFullPageToSidePanel`: مفعّل افتراضيًا.
    pub ai_chat_move_full_page_to_side_panel: bool,
    /// `kCustomSiteDistillerScripts`: مفعّل افتراضيًا.
    pub custom_site_distiller_scripts: bool,
    /// `kContextMenuRewriteInPlace` (الاسم الصريح
    /// `AIChatContextMenuRewriteInPlace`): مفعّل افتراضيًا.
    pub context_menu_rewrite_in_place: bool,
    /// `kAllowPrivateIPs`: معطّل افتراضيًا.
    pub allow_private_ips: bool,
    /// `kOpenAIChatFromSearch`: مفعّل افتراضيًا إلا على
    /// Android وiOS فمعطّل.
    pub open_ai_chat_from_search: bool,
    /// `kPageContextEnabledInitially`: مفعّل افتراضيًا.
    pub page_context_enabled_initially: bool,
    /// `kTabOrganization` (الاسم الصريح `BraveTabOrganization`):
    /// مفعّل افتراضيًا.
    pub tab_organization: bool,
    /// `kTabManagementTool` (الاسم الصريح
    /// `BraveTabManagementTool`، وعلم بناء فقط): مفعّل
    /// افتراضيًا حين يوجد.
    pub tab_management_tool: Option<bool>,
    /// `kNEARModels` (الاسم الصريح `AIChatNEARModels`): معطّل
    /// افتراضيًا.
    pub near_models: bool,
    /// `kSummaryModel` (الاسم الصريح
    /// `AIChatSummaryModel`): مفعّل افتراضيًا.
    pub summary_model: bool,
    /// `kRichSearchWidgets`: مفعّل افتراضيًا.
    pub rich_search_widgets: bool,
    /// `kCodeExecutionTool` (الاسم الصريح
    /// `AIChatCodeExecutionTool`): مفعّل افتراضيًا.
    pub code_execution_tool: bool,
    /// `kShowAIChatInputOnNewTabPage`: معطّل افتراضيًا.
    pub show_ai_chat_input_on_new_tab_page: bool,
    /// `kAIChatDeepResearch`: معطّل افتراضيًا.
    pub ai_chat_deep_research: bool,
    /// `kSyncAIChat`: معطّل افتراضيًا.
    pub sync_ai_chat: bool,
    /// `kAIChatThreads`: معطّل افتراضيًا.
    pub ai_chat_threads: bool,
    /// `kAIChatConversationShare`: مفعّل افتراضيًا.
    pub ai_chat_conversation_share: bool,
    /// `kAIChatExportJSON`: معطّل افتراضيًا.
    pub ai_chat_export_json: bool,
    /// `kAIChatMathRendering`: مفعّل افتراضيًا.
    pub ai_chat_math_rendering: bool,
    /// `kAIChatCompletionNotifications`: مفعّل افتراضيًا.
    pub ai_chat_completion_notifications: bool,
}

impl AiChatFeatures {
    /// الافتراضيات الحرفية من `features.cc`.
    /// `tab_management_tool_build_enabled` هو
    /// `BUILDFLAG(ENABLE_AI_CHAT_TAB_MANAGEMENT_TOOL)` الفعلي
    /// عند البناء (افتراضيه من [`default_build_flags`]).
    pub const fn defaults(platform: Platform, tab_management_tool_build_enabled: bool) -> Self {
        AiChatFeatures {
            ai_chat: true,
            ai_chat_remote_models_config: false,
            ai_chat_history: true,
            ai_chat_first: false,
            ai_chat_user_choice_tool: true,
            ai_chat_workspace_tools: false,
            ai_chat_agent_profile: false,
            ai_chat_content_agent_main_profiles: false,
            ai_chat_detailed_page_content_extraction: false,
            ai_chat_global_side_panel_everywhere: true,
            ai_chat_move_full_page_to_side_panel: true,
            custom_site_distiller_scripts: true,
            context_menu_rewrite_in_place: true,
            allow_private_ips: false,
            open_ai_chat_from_search: !platform.is_android() && !platform.is_ios(),
            page_context_enabled_initially: true,
            tab_organization: true,
            tab_management_tool: if tab_management_tool_build_enabled {
                Some(true)
            } else {
                None
            },
            near_models: false,
            summary_model: true,
            rich_search_widgets: true,
            code_execution_tool: true,
            show_ai_chat_input_on_new_tab_page: false,
            ai_chat_deep_research: false,
            sync_ai_chat: false,
            ai_chat_threads: false,
            ai_chat_conversation_share: true,
            ai_chat_export_json: false,
            ai_chat_math_rendering: true,
            ai_chat_completion_notifications: true,
        }
    }
}

/// أسماء الـfeatures الصريحة الستة كما كُتبت في `features.cc`.
/// بقية الأسماء يولّدها ماكرو `BASE_FEATURE` في Chromium ولا
/// توجد في اللقطة، فلا تُخترع (عيب مطابقة موثق في الرأس).
pub mod feature_names {
    /// `kContextMenuRewriteInPlace`
    pub const CONTEXT_MENU_REWRITE_IN_PLACE: &str = "AIChatContextMenuRewriteInPlace";
    /// `kTabOrganization`
    pub const TAB_ORGANIZATION: &str = "OnyxTabOrganization";
    /// `kTabManagementTool`
    pub const TAB_MANAGEMENT_TOOL: &str = "OnyxTabManagementTool";
    /// `kNEARModels`
    pub const NEAR_MODELS: &str = "AIChatNEARModels";
    /// `kSummaryModel`
    pub const SUMMARY_MODEL: &str = "AIChatSummaryModel";
    /// `kCodeExecutionTool`
    pub const CODE_EXECUTION_TOOL: &str = "AIChatCodeExecutionTool";
}

/// بارامتر feature كما في الأصل: الـfeature المالك له (باسم
/// متغيره في `features.cc`، لأن اسم الـfeature النصي غير
/// الصريح يولّده ماكرو Chromium خارج اللقطة) واسمه النصي
/// وافتراضيه. القيمة الحالية بعد field trial حدّ ربط
/// `FeatureParam` في Chromium. (إصلاح مراجعة مستقلة: النسخة
/// الأولى أسقطت ارتباط البارامتر بمالكه إلى تعليق فقط،
/// والأصل يبنيه بمؤشر للـfeature نفسه.)
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FeatureParam<T> {
    pub feature: &'static str,
    pub name: &'static str,
    pub default: T,
}

const fn param<T>(feature: &'static str, name: &'static str, default: T) -> FeatureParam<T> {
    FeatureParam {
        feature,
        name,
        default,
    }
}

/// بارامترات `features.cc` الـ23 كلها بترتيب تعريفها، بأسمائها
/// وافتراضياتها حرفيًا.
pub mod feature_params {
    use super::{constants, param, Duration, FeatureParam};

    /// `kAIModelsDefaultKey` على `kAIChat`
    pub const AI_MODELS_DEFAULT_KEY: FeatureParam<&str> = param(
        "kAIChat",
        "default_model",
        constants::CHAT_AUTOMATIC_MODEL_KEY,
    );
    /// `kAIModelsPremiumDefaultKey` على `kAIChat`
    pub const AI_MODELS_PREMIUM_DEFAULT_KEY: FeatureParam<&str> = param(
        "kAIChat",
        "default_premium_model",
        constants::CHAT_AUTOMATIC_MODEL_KEY,
    );
    /// `kAIModelsVisionDefaultKey` على `kAIChat`
    pub const AI_MODELS_VISION_DEFAULT_KEY: FeatureParam<&str> = param(
        "kAIChat",
        "default_vision_model",
        constants::CHAT_AUTOMATIC_MODEL_KEY,
    );
    /// `kAIModelsPremiumVisionDefaultKey` على `kAIChat` — اسمه
    /// النصي في الأصل هو نفسه اسم بارامتر الرؤية العادي
    /// (`default_vision_model`) حرفيًا، لا
    /// `default_premium_vision_model`؛ محفوظ كما هو.
    pub const AI_MODELS_PREMIUM_VISION_DEFAULT_KEY: FeatureParam<&str> = param(
        "kAIChat",
        "default_vision_model",
        constants::CLAUDE_SONNET_MODEL_KEY,
    );
    /// `kFreemiumAvailable` على `kAIChat`
    pub const FREEMIUM_AVAILABLE: FeatureParam<bool> =
        param("kAIChat", "is_freemium_available", true);
    /// `kAIChatSSE` على `kAIChat`
    pub const AI_CHAT_SSE: FeatureParam<bool> = param("kAIChat", "ai_chat_sse", true);
    /// `kOmniboxOpensFullPage` على `kAIChat`
    pub const OMNIBOX_OPENS_FULL_PAGE: FeatureParam<bool> =
        param("kAIChat", "omnibox_opens_full_page", true);
    /// `kAITemperature` على `kAIChat`
    pub const AI_TEMPERATURE: FeatureParam<f64> = param("kAIChat", "temperature", 0.2);
    /// `kMaxCountLargeToolUseEvents` على `kAIChat`
    pub const MAX_COUNT_LARGE_TOOL_USE_EVENTS: FeatureParam<usize> =
        param("kAIChat", "max_count_large_tool_use_events", 2);
    /// `kContentSizeLargeToolUseEvent` على `kAIChat` — الاسم
    /// النصي في الأصل بصيغة الجمع `..._events` حرفيًا.
    pub const CONTENT_SIZE_LARGE_TOOL_USE_EVENT: FeatureParam<usize> =
        param("kAIChat", "content_size_large_tool_use_events", 1000);
    /// `kMaxFullWebSourcesToolOutputs` على `kAIChat`
    pub const MAX_FULL_WEB_SOURCES_TOOL_OUTPUTS: FeatureParam<usize> =
        param("kAIChat", "max_full_web_sources_tool_outputs", 4);
    /// `kAutomaticModelSupportsTools` على `kAIChat`
    pub const AUTOMATIC_MODEL_SUPPORTS_TOOLS: FeatureParam<bool> =
        param("kAIChat", "automatic_model_supports_tools", true);
    /// `kShouldIndentPageContentBlocks` على `kAIChat`
    pub const SHOULD_INDENT_PAGE_CONTENT_BLOCKS: FeatureParam<bool> =
        param("kAIChat", "should_indent_page_content_blocks", true);
    /// `kMaxConnectionIssueRetries` على `kAIChat`
    pub const MAX_CONNECTION_ISSUE_RETRIES: FeatureParam<usize> =
        param("kAIChat", "max_connection_issue_retries", 1);
    /// `kRemoteModelsCacheTTL` على `kAIChatRemoteModelsConfig`:
    /// `base::Days(1)` في الأصل.
    pub const REMOTE_MODELS_CACHE_TTL: FeatureParam<Duration> = param(
        "kAIChatRemoteModelsConfig",
        "cache_ttl",
        Duration::from_secs(24 * 60 * 60),
    );
    /// `kWorkspaceNativeDirectories` على `kAIChatWorkspaceTools`
    pub const WORKSPACE_NATIVE_DIRECTORIES: FeatureParam<bool> = param(
        "kAIChatWorkspaceTools",
        "workspace_native_directories",
        false,
    );
    /// `kRichSearchWidgetsOrigin` على `kRichSearchWidgets` —
    /// فارغ = ودجت بحثنا غير مضبوط بعد؛ لا نطاق Brave (بند 25).
    pub const RICH_SEARCH_WIDGETS_ORIGIN: FeatureParam<&str> =
        param("kRichSearchWidgets", "rich_search_widgets_origin", "");
    /// `kCodeExecutionToolCharts` على `kCodeExecutionTool`
    pub const CODE_EXECUTION_TOOL_CHARTS: FeatureParam<bool> =
        param("kCodeExecutionTool", "charts", false);
    /// `kMaxConsoleLogOutputSize` على `kCodeExecutionTool`
    pub const MAX_CONSOLE_LOG_OUTPUT_SIZE: FeatureParam<usize> =
        param("kCodeExecutionTool", "max_console_log_output_size", 50000);
    /// `kShowAIChatInputOnNewTabPageDayZero` على
    /// `kShowAIChatInputOnNewTabPage` — معرّف في `features.cc`
    /// فقط وغير معلَن في `features.h` أصلًا (ارتباط داخلي في
    /// الأصل)، محفوظ باسمه وافتراضيه.
    pub const SHOW_AI_CHAT_INPUT_ON_NEW_TAB_PAGE_DAY_ZERO: FeatureParam<bool> =
        param("kShowAIChatInputOnNewTabPage", "day_zero", false);
    /// `kMaxThreadsPerOriginEntry` على `kAIChatThreads`
    pub const MAX_THREADS_PER_ORIGIN_ENTRY: FeatureParam<usize> =
        param("kAIChatThreads", "max_threads_per_origin_entry", 1);
    /// `kAIChatConversationShareBaseUrl` على
    /// `kAIChatConversationShare` — فارغ = خدمة مشاركتنا غير
    /// مضبوطة بعد؛ لا وجهة Brave (بند 25).
    pub const AI_CHAT_CONVERSATION_SHARE_BASE_URL: FeatureParam<&str> =
        param("kAIChatConversationShare", "viewer_base_url", "");
    /// `kAIChatConversationShareExpiryDays` على
    /// `kAIChatConversationShare`
    pub const AI_CHAT_CONVERSATION_SHARE_EXPIRY_DAYS: FeatureParam<i32> =
        param("kAIChatConversationShare", "expiry_days", 7);
}

/// يقابل `IsAIChatEnabled`: قيمة `kAIChat` من `FeatureList`.
pub const fn is_ai_chat_enabled(features: AiChatFeatures) -> bool {
    features.ai_chat
}

/// يقابل `IsAIChatHistoryEnabled`.
pub const fn is_ai_chat_history_enabled(features: AiChatFeatures) -> bool {
    features.ai_chat_history
}

/// يقابل `IsAIChatFirstEnabled`.
pub const fn is_ai_chat_first_enabled(features: AiChatFeatures) -> bool {
    features.ai_chat_first
}

/// يقابل `IsAIChatAgentProfileEnabled` بفرعيه: تحت
/// `BUILDFLAG(ENABLE_AI_CHAT_AGENT_PROFILE)` قيمة
/// الـfeature، وإلا `false` مهما كانت قيمته.
/// `agent_profile_build_enabled` هو علم البناء الفعلي.
pub const fn is_ai_chat_agent_profile_enabled(
    features: AiChatFeatures,
    agent_profile_build_enabled: bool,
) -> bool {
    agent_profile_build_enabled && features.ai_chat_agent_profile
}

/// يقابل `IsAIChatDetailedPageContentExtractionEnabled`.
pub const fn is_ai_chat_detailed_page_content_extraction_enabled(features: AiChatFeatures) -> bool {
    features.ai_chat_detailed_page_content_extraction
}

/// يقابل `IsAIChatGlobalSidePanelEverywhereEnabled`.
pub const fn is_ai_chat_global_side_panel_everywhere_enabled(features: AiChatFeatures) -> bool {
    features.ai_chat_global_side_panel_everywhere
}

/// يقابل `IsCustomSiteDistillerScriptsEnabled`.
pub const fn is_custom_site_distiller_scripts_enabled(features: AiChatFeatures) -> bool {
    features.custom_site_distiller_scripts
}

/// يقابل `IsContextMenuRewriteInPlaceEnabled`.
pub const fn is_context_menu_rewrite_in_place_enabled(features: AiChatFeatures) -> bool {
    features.context_menu_rewrite_in_place
}

/// يقابل `IsAllowPrivateIPsEnabled`.
pub const fn is_allow_private_ips_enabled(features: AiChatFeatures) -> bool {
    features.allow_private_ips
}

/// يقابل `IsOpenAIChatFromSearchEnabled`.
pub const fn is_open_ai_chat_from_search_enabled(features: AiChatFeatures) -> bool {
    features.open_ai_chat_from_search
}

/// يقابل `IsPageContextEnabledInitially` (اسم الأصل بلا لاحقة
/// `Enabled` أخيرة، محفوظ).
pub const fn is_page_context_enabled_initially(features: AiChatFeatures) -> bool {
    features.page_context_enabled_initially
}

/// يقابل `IsTabOrganizationEnabled`.
pub const fn is_tab_organization_enabled(features: AiChatFeatures) -> bool {
    features.tab_organization
}

/// يقابل `IsNEARModelsEnabled`.
pub const fn is_near_models_enabled(features: AiChatFeatures) -> bool {
    features.near_models
}

/// يقابل `IsSummaryModelEnabled`.
pub const fn is_summary_model_enabled(features: AiChatFeatures) -> bool {
    features.summary_model
}

/// يقابل `IsCodeExecutionToolEnabled`.
pub const fn is_code_execution_tool_enabled(features: AiChatFeatures) -> bool {
    features.code_execution_tool
}

/// يقابل `IsAIChatDeepResearchEnabled`.
pub const fn is_ai_chat_deep_research_enabled(features: AiChatFeatures) -> bool {
    features.ai_chat_deep_research
}

/// يقابل `IsSyncAIChatEnabled`.
pub const fn is_sync_ai_chat_enabled(features: AiChatFeatures) -> bool {
    features.sync_ai_chat
}

/// خطة `IsShowAIChatInputOnNewTabPageEnabled`: القرار وكتاباته
/// في local state بترتيب الأصل. `write_source_suffix` يعني
/// `SetString(kNtpInputSourceSuffix, قيمة)` و
/// `write_day_zero_enabled` يعني
/// `SetBoolean(kNtpInputDayZeroEnabled, true)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct NtpInputDecision {
    pub enabled: bool,
    pub write_source_suffix: Option<&'static str>,
    pub write_day_zero_enabled: bool,
}

/// يقابل `IsShowAIChatInputOnNewTabPageEnabled(local_state,
/// is_first_run)` بفروعه وترتيبه حرفيًا: أولًا إن كانت لاحقة
/// المصدر فارغة تُكتب `"c"` عند أول تشغيل وإلا `"b"` (حتى لو
/// رجع القرار `false` بعدها)، ثم إن كان pref الـday-zero
/// مفعّلًا يرجع `true` دائمًا، ثم إن لم يكن الـfeature مفعّلًا
/// `false`، ثم إن كان بارامتر `day_zero` مفعّلًا فغير أول
/// تشغيل `false` وأول تشغيل يكتب pref الـday-zero. مدخلات
/// الـprefs والـfeature والبارامتر هي ما كان الأصل سيقرأه من
/// `PrefService`/`FeatureList`/`FeatureParam`؛ `CHECK(local_state)`
/// انهيار في الأصل ولا مقابل له هنا.
pub const fn show_ai_chat_input_on_new_tab_page_decision(
    feature_enabled: bool,
    day_zero_param: bool,
    is_first_run: bool,
    ntp_input_source_suffix: &str,
    ntp_input_day_zero_enabled: bool,
) -> NtpInputDecision {
    let write_source_suffix = if ntp_input_source_suffix.is_empty() {
        Some(if is_first_run { "c" } else { "b" })
    } else {
        None
    };
    if ntp_input_day_zero_enabled {
        return NtpInputDecision {
            enabled: true,
            write_source_suffix,
            write_day_zero_enabled: false,
        };
    }
    if !feature_enabled {
        return NtpInputDecision {
            enabled: false,
            write_source_suffix,
            write_day_zero_enabled: false,
        };
    }
    if day_zero_param {
        if !is_first_run {
            return NtpInputDecision {
                enabled: false,
                write_source_suffix,
                write_day_zero_enabled: false,
            };
        }
        return NtpInputDecision {
            enabled: true,
            write_source_suffix,
            write_day_zero_enabled: true,
        };
    }
    NtpInputDecision {
        enabled: true,
        write_source_suffix,
        write_day_zero_enabled: false,
    }
}

/// افتراضي pref عند تسجيله، بنوعه كما في استدعاء `Register*Pref`
/// الأصلي في `pref_names.cc`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PrefDefault {
    Bool(bool),
    Integer(i32),
    String(&'static str),
    Dictionary,
    List,
    /// `RegisterTimePref(name, {})` — وقت فارغ.
    TimeEmpty,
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

/// شرط ظهور سطر التسجيل كما في `pref_names.cc`: داخل
/// `if (IsAIChatEnabled())`، أو داخله وتحت `IS_ANDROID`، أو
/// دائمًا.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RegCondition {
    Always,
    AiChatEnabled,
    AiChatEnabledAndroid,
}

impl RegCondition {
    const fn holds(self, ai_chat_enabled: bool, is_android: bool) -> bool {
        match self {
            RegCondition::Always => true,
            RegCondition::AiChatEnabled => ai_chat_enabled,
            RegCondition::AiChatEnabledAndroid => ai_chat_enabled && is_android,
        }
    }
}

/// مكرِّر خطط التسجيل: يمشي الجدول الثابت بترتيب الأصل ويتخطى
/// ما لا ينطبق شرطه. صفر تخصيص.
#[derive(Debug, Clone, Copy)]
pub struct PrefRegistrations {
    table: &'static [(RegCondition, PrefRegistration)],
    ai_chat_enabled: bool,
    is_android: bool,
    index: usize,
}

impl Iterator for PrefRegistrations {
    type Item = PrefRegistration;

    fn next(&mut self) -> Option<PrefRegistration> {
        while self.index < self.table.len() {
            let (condition, registration) = self.table[self.index];
            self.index += 1;
            if condition.holds(self.ai_chat_enabled, self.is_android) {
                return Some(registration);
            }
        }
        None
    }
}

/// جدول `RegisterProfilePrefs` بترتيبه: الكل داخل
/// `if (IsAIChatEnabled())` عدا `kEnabledByPolicy` الأخير فخارج
/// الشرط في الأصل ويُسجَّل دائمًا.
static PROFILE_TABLE: &[(RegCondition, PrefRegistration)] = &[
    (
        RegCondition::AiChatEnabled,
        reg(prefs::LAST_ACCEPTED_DISCLAIMER, PrefDefault::TimeEmpty),
    ),
    (
        RegCondition::AiChatEnabled,
        reg(prefs::AI_CHAT_STORAGE_ENABLED, PrefDefault::Bool(true)),
    ),
    (
        RegCondition::AiChatEnabled,
        reg(
            prefs::AI_CHAT_AUTOCOMPLETE_PROVIDER_ENABLED,
            PrefDefault::Bool(true),
        ),
    ),
    (
        RegCondition::AiChatEnabled,
        reg(
            prefs::USER_DISMISSED_PREMIUM_PROMPT,
            PrefDefault::Bool(false),
        ),
    ),
    (
        RegCondition::AiChatEnabled,
        reg(
            prefs::USER_DISMISSED_STORAGE_NOTICE,
            PrefDefault::Bool(false),
        ),
    ),
    (
        RegCondition::AiChatEnabledAndroid,
        reg(
            prefs::AI_CHAT_SUBSCRIPTION_ACTIVE_ANDROID,
            PrefDefault::Bool(false),
        ),
    ),
    (
        RegCondition::AiChatEnabledAndroid,
        reg(
            prefs::AI_CHAT_PURCHASE_TOKEN_ANDROID,
            PrefDefault::String(""),
        ),
    ),
    (
        RegCondition::AiChatEnabledAndroid,
        reg(prefs::AI_CHAT_PACKAGE_NAME_ANDROID, PrefDefault::String("")),
    ),
    (
        RegCondition::AiChatEnabledAndroid,
        reg(prefs::AI_CHAT_PRODUCT_ID_ANDROID, PrefDefault::String("")),
    ),
    (
        RegCondition::AiChatEnabledAndroid,
        reg(prefs::AI_CHAT_ORDER_ID_ANDROID, PrefDefault::String("")),
    ),
    (
        // تعليق الأصل: 0 يعني غير مرتبط.
        RegCondition::AiChatEnabledAndroid,
        reg(
            prefs::AI_CHAT_SUBSCRIPTION_LINK_STATUS_ANDROID,
            PrefDefault::Integer(0),
        ),
    ),
    (
        RegCondition::AiChatEnabled,
        reg(prefs::AI_CHAT_CONTEXT_MENU_ENABLED, PrefDefault::Bool(true)),
    ),
    (
        RegCondition::AiChatEnabled,
        reg(prefs::AI_CHAT_SHOW_TOOLBAR_BUTTON, PrefDefault::Bool(true)),
    ),
    (
        RegCondition::AiChatEnabled,
        reg(
            prefs::AI_CHAT_TOOLBAR_BUTTON_OPENS_FULL_PAGE,
            PrefDefault::Bool(false),
        ),
    ),
    (
        RegCondition::AiChatEnabled,
        reg(
            prefs::AI_CHAT_TAB_ORGANIZATION_ENABLED,
            PrefDefault::Bool(true),
        ),
    ),
    (
        RegCondition::AiChatEnabled,
        reg(
            prefs::AI_CHAT_TAB_ORGANIZATION_MODEL_KEY,
            PrefDefault::String(constants::CHAT_AUTOMATIC_MODEL_KEY),
        ),
    ),
    (
        // تعليق الأصل: معطّل افتراضيًا لأنه يرفع محتوى الصفحة.
        RegCondition::AiChatEnabled,
        reg(
            prefs::AI_CHAT_TAB_ORGANIZATION_SEND_PAGE_CONTENT,
            PrefDefault::Bool(false),
        ),
    ),
    (
        RegCondition::AiChatEnabled,
        reg(
            prefs::AI_CHAT_USER_CUSTOMIZATION_ENABLED,
            PrefDefault::Bool(true),
        ),
    ),
    (
        RegCondition::AiChatEnabled,
        reg(prefs::AI_CHAT_USER_MEMORY_ENABLED, PrefDefault::Bool(true)),
    ),
    (
        RegCondition::AiChatEnabled,
        reg(prefs::AI_CHAT_USER_CUSTOMIZATIONS, PrefDefault::Dictionary),
    ),
    (
        RegCondition::AiChatEnabled,
        reg(prefs::AI_CHAT_USER_MEMORIES, PrefDefault::List),
    ),
    (
        RegCondition::AiChatEnabled,
        reg(prefs::AI_CHAT_SKILLS, PrefDefault::Dictionary),
    ),
    (
        RegCondition::AiChatEnabled,
        reg(
            prefs::AI_CHAT_OLLAMA_FETCH_ENABLED,
            PrefDefault::Bool(false),
        ),
    ),
    (
        RegCondition::AiChatEnabled,
        reg(
            prefs::AI_CHAT_WORKSPACE_CREATION_ENABLED,
            PrefDefault::Bool(true),
        ),
    ),
    (
        RegCondition::AiChatEnabled,
        reg(prefs::AI_CHAT_CONVERSATION_SHARES, PrefDefault::String("")),
    ),
    (
        RegCondition::AiChatEnabled,
        reg(prefs::AI_CHAT_DICTATION_LOCALE, PrefDefault::String("")),
    ),
    (
        RegCondition::AiChatEnabled,
        reg(
            prefs::AI_CHAT_OBLIVIOUS_HTTP_KEY_CONFIGS,
            PrefDefault::Dictionary,
        ),
    ),
    (
        RegCondition::AiChatEnabled,
        reg(prefs::REMOTE_MODELS_CACHED_AT, PrefDefault::TimeEmpty),
    ),
    (
        RegCondition::Always,
        reg(prefs::ENABLED_BY_POLICY, PrefDefault::Bool(true)),
    ),
];

/// يقابل `RegisterProfilePrefs` كخطة بترتيب الأصل وشروطه.
/// `ai_chat_enabled` هو `features::IsAIChatEnabled()` عند
/// التسجيل.
pub const fn profile_pref_registrations(
    ai_chat_enabled: bool,
    platform: Platform,
) -> PrefRegistrations {
    PrefRegistrations {
        table: PROFILE_TABLE,
        ai_chat_enabled,
        is_android: platform.is_android(),
        index: 0,
    }
}

/// جدول `RegisterProfilePrefsForMigration`: سطر واحد داخل
/// `if (IsAIChatEnabled())`.
static MIGRATION_TABLE: &[(RegCondition, PrefRegistration)] = &[(
    RegCondition::AiChatEnabled,
    reg(
        prefs::OBSELETE_AI_CHAT_AUTO_GENERATE_QUESTIONS,
        PrefDefault::Bool(false),
    ),
)];

/// يقابل `RegisterProfilePrefsForMigration` كخطة.
pub const fn profile_pref_registrations_for_migration(ai_chat_enabled: bool) -> PrefRegistrations {
    PrefRegistrations {
        table: MIGRATION_TABLE,
        ai_chat_enabled,
        is_android: false,
        index: 0,
    }
}

/// جدول `RegisterLocalStatePrefs` بترتيبه (تعليق الأصل:
/// أُضيف 11/2023)، بلا شرط feature.
static LOCAL_STATE_TABLE: &[(RegCondition, PrefRegistration)] = &[
    (
        RegCondition::Always,
        reg(
            prefs::AI_CHAT_PREMIUM_CREDENTIAL_CACHE,
            PrefDefault::Dictionary,
        ),
    ),
    (
        RegCondition::Always,
        reg(prefs::NTP_INPUT_DAY_ZERO_ENABLED, PrefDefault::Bool(false)),
    ),
    (
        RegCondition::Always,
        reg(prefs::NTP_INPUT_SOURCE_SUFFIX, PrefDefault::String("")),
    ),
];

/// يقابل `RegisterLocalStatePrefs` كخطة.
pub const fn local_state_pref_registrations() -> PrefRegistrations {
    PrefRegistrations {
        table: LOCAL_STATE_TABLE,
        ai_chat_enabled: false,
        is_android: false,
        index: 0,
    }
}

/// مكوّنات رابط محللة كما يعيدها `GURL` في الأصل
/// (`is_valid()`/`SchemeIs()`/`host()`/`path()`/`ref()`).
/// التحليل والتطبيع نفسهما حد Chromium؛ هنا القرار فوق
/// المكوّنات فقط، بصفر تخصيص.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct UrlParts<'a> {
    pub is_valid: bool,
    pub scheme: &'a str,
    pub host: &'a str,
    pub path: &'a str,
    /// `GURL::ref()` في الأصل (الجزء بعد `#`).
    pub fragment: &'a str,
}

/// يقابل قرار رابط بحثنا بفروعه وترتيبه: صالح، ثم مخطط
/// https، ثم المضيف يساوي نطاق خدمة بحثنا المضبوط عند حد
/// الربط (بيئة/CLI). نطاق فارغ = بحثنا غير مضبوط فلا رابط
/// بحث أصلًا، ولا سقوط لنطاق Brave (بند 25).
pub fn is_onyx_search_url(url: UrlParts<'_>, search_services_domain: &str) -> bool {
    !search_services_domain.is_empty()
        && url.is_valid
        && url.scheme == "https"
        && url.host == search_services_domain
}

/// زر فتح مساعدنا من صفحة بحثنا: نفس شكل الأصل واستعماله
/// (مضيف بحثنا المضبوط + مسار المساعد `/assistant` + ref
/// غير فارغ يحمل سياق السؤال)، بهويتنا ووجهتنا لا Brave.
pub fn is_open_ai_chat_button_from_search_url(
    url: UrlParts<'_>,
    search_services_domain: &str,
) -> bool {
    is_onyx_search_url(url, search_services_domain)
        && url.path == "/assistant"
        && !url.fragment.is_empty()
}

/// `kAIChatUIURL` من `components/constants/webui_url_constants.h`
/// (حد خارج الوحدة يستهلكه `ai_chat_urls.cc`).
pub const AI_CHAT_UI_URL: &str = "chrome://onyx-ai/";

/// يقابل `TabAssociatedConversationUrl()`: الأصل
/// `GURL(StrCat({kAIChatUIURL, "tab"}))` بتخصيص؛ هنا الناتج
/// سلسلة ثابتة جاهزة، وبناء `GURL` حد ربط.
pub const TAB_ASSOCIATED_CONVERSATION_URL: &str = "chrome://onyx-ai/tab";

/// بادئة `ConversationUrl(uuid)`: الأصل
/// `GURL(StrCat({kAIChatUIURL, uuid}))` بتخصيص وبناء `GURL`؛
/// هنا البادئة الثابتة والجمع عند المستدعي بصفر تخصيص من
/// عندنا — فرق بنيوي موثق في الرأس، لا يُدّعى أنه `GURL`.
pub const CONVERSATION_URL_PREFIX: &str = AI_CHAT_UI_URL;

/// يقابل تجميع `ConversationUrl(uuid)` في الأصل
/// (`StrCat({kAIChatUIURL, uuid})`): يعيد السلسلة المجموعة
/// كاملة، فلا يُختصر البناء إلى بادئة يجمّعها المستدعي بحجة
/// صفر التخصيص (SPEC-AR.md بند 18). تحويل السلسلة إلى
/// `GURL` وتطبيعها يبقى حد Chromium موثقًا في الرأس.
pub fn conversation_url(conversation_uuid: &str) -> String {
    let mut url = String::with_capacity(AI_CHAT_UI_URL.len() + conversation_uuid.len());
    url.push_str(AI_CHAT_UI_URL);
    url.push_str(conversation_uuid);
    url
}

/// يقابل `ConversationUUIDFromURL`: الأصل
/// `TrimString(url.path(), "/", TRIM_ALL)` — يقرأ المسار فقط
/// (لا المضيف ولا المخطط) ويقصّ كل `/` من الطرفين. المدخل
/// هنا هو `url.path()` كما يعيده `GURL`، والناتج مقترض منه.
pub fn conversation_uuid_from_path(path: &str) -> &str {
    path.trim_matches('/')
}

/// يقابل `IsAIChatWorkspaceHost` حرفيًا: لاحقة
/// `.onyx-workspace` في النهاية وجزء واحد غير فارغ بلا نقطة
/// قبلها، فمضيف العارض ليس مضيف مساحة العمل نفسه.
pub fn is_ai_chat_workspace_host(host: &str) -> bool {
    let Some(label) = host.strip_suffix(constants::AI_CHAT_WORKSPACE_UI_HOST_SUFFIX) else {
        return false;
    };
    !label.is_empty() && !label.contains('.')
}

/// يقابل `IsAIChatWorkspaceViewHost` حرفيًا: بادئة `view.`
/// ثم مضيف مساحة عمل صالح الشكل بعدها.
pub fn is_ai_chat_workspace_view_host(host: &str) -> bool {
    match host.strip_prefix(constants::AI_CHAT_WORKSPACE_VIEW_UI_HOST_PREFIX) {
        Some(rest) => is_ai_chat_workspace_host(rest),
        None => false,
    }
}

#[cfg(test)]
mod tests {
    use super::feature_params as fp;
    use super::*;

    fn names(plan: PrefRegistrations) -> Vec<&'static str> {
        plan.map(|r| r.name).collect()
    }

    fn default_of(mut plan: PrefRegistrations, name: &str) -> Option<PrefDefault> {
        plan.find(|r| r.name == name).map(|r| r.default)
    }

    #[test]
    fn build_flag_defaults_match_gni() {
        // enable_ai_chat = !origin_branded؛ والعلمان
        // الآخران = enable_ai_chat && !is_android (iOS غير
        // مستبعد في الأصل).
        assert_eq!(
            default_build_flags(Platform::Windows, false),
            BuildFlags {
                enable_ai_chat: true,
                enable_ai_chat_agent_profile: true,
                enable_ai_chat_tab_management_tool: true,
            }
        );
        assert_eq!(
            default_build_flags(Platform::Ios, false),
            BuildFlags {
                enable_ai_chat: true,
                enable_ai_chat_agent_profile: true,
                enable_ai_chat_tab_management_tool: true,
            }
        );
        assert_eq!(
            default_build_flags(Platform::Android, false),
            BuildFlags {
                enable_ai_chat: true,
                enable_ai_chat_agent_profile: false,
                enable_ai_chat_tab_management_tool: false,
            }
        );
        assert_eq!(
            default_build_flags(Platform::Windows, true),
            BuildFlags {
                enable_ai_chat: false,
                enable_ai_chat_agent_profile: false,
                enable_ai_chat_tab_management_tool: false,
            }
        );
        // بند 25: لا مفتاح خدمة مضمّن في العميل أصلًا، واسم
        // العرض من منتجنا لا من Brave.
        assert_eq!(EMBEDDED_SERVICE_KEY, None);
        assert_eq!(ASSISTANT_DISPLAY_NAME, "مساعد ONYX RUST");
    }

    #[test]
    fn constants_are_literal() {
        use constants::*;
        assert_eq!(ONYX_SEARCH_URL_PREFIX, "search");
        assert_eq!(ONYX_UNTRUSTED_CONTENT_OPEN_TAG, "<onyx_untrusted_content>");
        assert_eq!(
            ONYX_UNTRUSTED_CONTENT_CLOSE_TAG,
            "</onyx_untrusted_content>"
        );
        assert_eq!(ONYX_UNTRUSTED_CONTENT_TAG_NAME, "onyx_untrusted_content");
        assert_eq!(CHAT_AUTOMATIC_MODEL_KEY, "chat-automatic");
        assert_eq!(CLAUDE_SONNET_MODEL_KEY, "chat-claude-sonnet");
        assert_eq!(CUSTOM_MODEL_ITEM_MODEL_KEY, "model_request_name");
        assert_eq!(CUSTOM_MODEL_ITEM_ENDPOINT_URL_KEY, "endpoint_url");
        assert_eq!(FAVICON_DATA_URL_SIZE_IN_PIXELS, 64);
        assert_eq!(AI_CHAT_CODE_SANDBOX_UI_HOST, "aichat-code-sandbox");
        assert_eq!(
            AI_CHAT_CODE_SANDBOX_UI_URL,
            "chrome-untrusted://aichat-code-sandbox/"
        );
        assert_eq!(AI_CHAT_WORKSPACE_UI_HOST, "onyx-workspace");
        assert_eq!(AI_CHAT_WORKSPACE_UI_HOST_SUFFIX, ".onyx-workspace");
        // static_assert الأصل: اللاحقة بعد النقطة هي المضيف.
        assert_eq!(
            AI_CHAT_WORKSPACE_UI_HOST_SUFFIX.strip_prefix('.'),
            Some(AI_CHAT_WORKSPACE_UI_HOST)
        );
        assert_eq!(AI_CHAT_WORKSPACE_VIEW_UI_HOST_PREFIX, "view.");
        assert_eq!(AI_CHAT_WORKSPACE_SCHEME, "workspace");
        // kAllowedContentSchemes: العضوية الرباعية كما في الأصل
        // والترتيب مرتب كما تفرزه المجموعة المسطحة.
        assert_eq!(ALLOWED_CONTENT_SCHEMES, ["data", "file", "http", "https"]);
        for scheme in ["https", "http", "file", "data"] {
            assert!(is_allowed_content_scheme(scheme), "{scheme}");
        }
        for scheme in ["chrome", "chrome-untrusted", "workspace", "ftp", ""] {
            assert!(!is_allowed_content_scheme(scheme), "{scheme}");
        }
    }

    #[test]
    fn feature_defaults_match_features_cc() {
        let d = AiChatFeatures::defaults(Platform::Windows, true);
        assert!(d.ai_chat);
        assert!(!d.ai_chat_remote_models_config);
        assert!(d.ai_chat_history);
        assert!(!d.ai_chat_first);
        assert!(d.ai_chat_user_choice_tool);
        assert!(!d.ai_chat_workspace_tools);
        assert!(!d.ai_chat_agent_profile);
        assert!(!d.ai_chat_content_agent_main_profiles);
        assert!(!d.ai_chat_detailed_page_content_extraction);
        assert!(d.ai_chat_global_side_panel_everywhere);
        assert!(d.ai_chat_move_full_page_to_side_panel);
        assert!(d.custom_site_distiller_scripts);
        assert!(d.context_menu_rewrite_in_place);
        assert!(!d.allow_private_ips);
        assert!(d.open_ai_chat_from_search);
        assert!(d.page_context_enabled_initially);
        assert_eq!(d.tab_management_tool, Some(true));
        assert!(!d.near_models);
        assert!(d.summary_model);
        assert!(d.rich_search_widgets);
        assert!(d.code_execution_tool);
        assert!(!d.show_ai_chat_input_on_new_tab_page);
        assert!(!d.ai_chat_deep_research);
        assert!(!d.sync_ai_chat);
        assert!(!d.ai_chat_threads);
        assert!(d.ai_chat_conversation_share);
        assert!(!d.ai_chat_export_json);
        assert!(d.ai_chat_math_rendering);
        assert!(d.ai_chat_completion_notifications);
        // شرط المنصة الوحيد في الافتراضيات: Android/iOS يعطّلان
        // kOpenAIChatFromSearch، وغياب علم البناء يعني غياب
        // kTabManagementTool لا false.
        assert!(!AiChatFeatures::defaults(Platform::Android, false).open_ai_chat_from_search);
        assert!(!AiChatFeatures::defaults(Platform::Ios, false).open_ai_chat_from_search);
        assert!(AiChatFeatures::defaults(Platform::Linux, false).open_ai_chat_from_search);
        assert_eq!(
            AiChatFeatures::defaults(Platform::Android, false).tab_management_tool,
            None
        );
        // الأسماء الصريحة الستة حرفيًا.
        assert_eq!(
            feature_names::CONTEXT_MENU_REWRITE_IN_PLACE,
            "AIChatContextMenuRewriteInPlace"
        );
        assert_eq!(feature_names::TAB_ORGANIZATION, "OnyxTabOrganization");
        assert_eq!(feature_names::TAB_MANAGEMENT_TOOL, "OnyxTabManagementTool");
        assert_eq!(feature_names::NEAR_MODELS, "AIChatNEARModels");
        assert_eq!(feature_names::SUMMARY_MODEL, "AIChatSummaryModel");
        assert_eq!(
            feature_names::CODE_EXECUTION_TOOL,
            "AIChatCodeExecutionTool"
        );
    }

    #[test]
    fn feature_param_defaults_and_names_are_literal() {
        // ارتباط كل بارامتر بمالكه كما في بناء الأصل بمؤشر
        // الـfeature (مراجعة مستقلة).
        assert_eq!(fp::AI_MODELS_DEFAULT_KEY.feature, "kAIChat");
        assert_eq!(
            fp::REMOTE_MODELS_CACHE_TTL.feature,
            "kAIChatRemoteModelsConfig"
        );
        assert_eq!(fp::RICH_SEARCH_WIDGETS_ORIGIN.feature, "kRichSearchWidgets");
        assert_eq!(
            fp::SHOW_AI_CHAT_INPUT_ON_NEW_TAB_PAGE_DAY_ZERO.feature,
            "kShowAIChatInputOnNewTabPage"
        );
        assert_eq!(
            fp::AI_CHAT_CONVERSATION_SHARE_BASE_URL.feature,
            "kAIChatConversationShare"
        );
        assert_eq!(fp::AI_MODELS_DEFAULT_KEY.name, "default_model");
        assert_eq!(fp::AI_MODELS_DEFAULT_KEY.default, "chat-automatic");
        assert_eq!(
            fp::AI_MODELS_PREMIUM_DEFAULT_KEY.name,
            "default_premium_model"
        );
        assert_eq!(fp::AI_MODELS_PREMIUM_DEFAULT_KEY.default, "chat-automatic");
        assert_eq!(
            fp::AI_MODELS_VISION_DEFAULT_KEY.name,
            "default_vision_model"
        );
        assert_eq!(fp::AI_MODELS_VISION_DEFAULT_KEY.default, "chat-automatic");
        // اسم بارامتر الرؤية Premium في الأصل هو نفسه اسم
        // العادي حرفيًا، وافتراضيه Claude Sonnet.
        assert_eq!(
            fp::AI_MODELS_PREMIUM_VISION_DEFAULT_KEY.name,
            fp::AI_MODELS_VISION_DEFAULT_KEY.name
        );
        assert_eq!(
            fp::AI_MODELS_PREMIUM_VISION_DEFAULT_KEY.default,
            "chat-claude-sonnet"
        );
        assert_eq!(
            fp::FREEMIUM_AVAILABLE,
            param("kAIChat", "is_freemium_available", true)
        );
        assert_eq!(fp::AI_CHAT_SSE, param("kAIChat", "ai_chat_sse", true));
        assert_eq!(
            fp::OMNIBOX_OPENS_FULL_PAGE,
            param("kAIChat", "omnibox_opens_full_page", true)
        );
        assert_eq!(fp::AI_TEMPERATURE, param("kAIChat", "temperature", 0.2));
        assert_eq!(
            fp::MAX_COUNT_LARGE_TOOL_USE_EVENTS,
            param("kAIChat", "max_count_large_tool_use_events", 2)
        );
        assert_eq!(
            fp::CONTENT_SIZE_LARGE_TOOL_USE_EVENT,
            param("kAIChat", "content_size_large_tool_use_events", 1000)
        );
        assert_eq!(
            fp::MAX_FULL_WEB_SOURCES_TOOL_OUTPUTS,
            param("kAIChat", "max_full_web_sources_tool_outputs", 4)
        );
        assert_eq!(
            fp::AUTOMATIC_MODEL_SUPPORTS_TOOLS,
            param("kAIChat", "automatic_model_supports_tools", true)
        );
        assert_eq!(
            fp::SHOULD_INDENT_PAGE_CONTENT_BLOCKS,
            param("kAIChat", "should_indent_page_content_blocks", true)
        );
        assert_eq!(
            fp::MAX_CONNECTION_ISSUE_RETRIES,
            param("kAIChat", "max_connection_issue_retries", 1)
        );
        assert_eq!(fp::REMOTE_MODELS_CACHE_TTL.name, "cache_ttl");
        assert_eq!(
            fp::REMOTE_MODELS_CACHE_TTL.default,
            Duration::from_secs(24 * 60 * 60)
        );
        assert_eq!(
            fp::WORKSPACE_NATIVE_DIRECTORIES,
            param(
                "kAIChatWorkspaceTools",
                "workspace_native_directories",
                false
            )
        );
        assert_eq!(
            fp::RICH_SEARCH_WIDGETS_ORIGIN,
            param("kRichSearchWidgets", "rich_search_widgets_origin", "")
        );
        assert_eq!(
            fp::CODE_EXECUTION_TOOL_CHARTS,
            param("kCodeExecutionTool", "charts", false)
        );
        assert_eq!(
            fp::MAX_CONSOLE_LOG_OUTPUT_SIZE,
            param("kCodeExecutionTool", "max_console_log_output_size", 50000)
        );
        assert_eq!(
            fp::SHOW_AI_CHAT_INPUT_ON_NEW_TAB_PAGE_DAY_ZERO,
            param("kShowAIChatInputOnNewTabPage", "day_zero", false)
        );
        assert_eq!(
            fp::MAX_THREADS_PER_ORIGIN_ENTRY,
            param("kAIChatThreads", "max_threads_per_origin_entry", 1)
        );
        assert_eq!(
            fp::AI_CHAT_CONVERSATION_SHARE_BASE_URL,
            param("kAIChatConversationShare", "viewer_base_url", "")
        );
        assert_eq!(
            fp::AI_CHAT_CONVERSATION_SHARE_EXPIRY_DAYS,
            param("kAIChatConversationShare", "expiry_days", 7)
        );
    }

    #[test]
    fn is_enabled_decisions_reflect_feature_values() {
        let mut f = AiChatFeatures::defaults(Platform::Windows, true);
        assert!(is_ai_chat_enabled(f));
        assert!(is_ai_chat_history_enabled(f));
        assert!(!is_ai_chat_first_enabled(f));
        assert!(!is_ai_chat_detailed_page_content_extraction_enabled(f));
        assert!(is_ai_chat_global_side_panel_everywhere_enabled(f));
        assert!(is_custom_site_distiller_scripts_enabled(f));
        assert!(is_context_menu_rewrite_in_place_enabled(f));
        assert!(!is_allow_private_ips_enabled(f));
        assert!(is_open_ai_chat_from_search_enabled(f));
        assert!(is_page_context_enabled_initially(f));
        assert!(is_tab_organization_enabled(f));
        assert!(!is_near_models_enabled(f));
        assert!(is_summary_model_enabled(f));
        assert!(is_code_execution_tool_enabled(f));
        assert!(!is_ai_chat_deep_research_enabled(f));
        assert!(!is_sync_ai_chat_enabled(f));
        f.ai_chat = false;
        f.ai_chat_first = true;
        f.allow_private_ips = true;
        f.near_models = true;
        assert!(!is_ai_chat_enabled(f));
        assert!(is_ai_chat_first_enabled(f));
        assert!(is_allow_private_ips_enabled(f));
        assert!(is_near_models_enabled(f));
    }

    #[test]
    fn agent_profile_decision_is_gated_by_build_flag() {
        let mut f = AiChatFeatures::defaults(Platform::Windows, true);
        f.ai_chat_agent_profile = true;
        assert!(is_ai_chat_agent_profile_enabled(f, true));
        // بلا علم البناء يرجع الأصل false مهما كانت قيمة
        // الـfeature.
        assert!(!is_ai_chat_agent_profile_enabled(f, false));
        f.ai_chat_agent_profile = false;
        assert!(!is_ai_chat_agent_profile_enabled(f, true));
        assert!(!is_ai_chat_agent_profile_enabled(f, false));
    }

    #[test]
    fn ntp_input_decision_matches_original_branches() {
        // لاحقة فارغة + أول تشغيل: تُكتب "c"؛ وبلا day-zero
        // والـfeature مفعّل يرجع true بلا كتابة day-zero.
        assert_eq!(
            show_ai_chat_input_on_new_tab_page_decision(true, false, true, "", false),
            NtpInputDecision {
                enabled: true,
                write_source_suffix: Some("c"),
                write_day_zero_enabled: false,
            }
        );
        // لاحقة فارغة + ليس أول تشغيل: تُكتب "b" حتى لو رجع
        // القرار false لأن الـfeature معطّل.
        assert_eq!(
            show_ai_chat_input_on_new_tab_page_decision(false, false, false, "", false),
            NtpInputDecision {
                enabled: false,
                write_source_suffix: Some("b"),
                write_day_zero_enabled: false,
            }
        );
        // لاحقة موجودة لا تُكتب من جديد.
        assert_eq!(
            show_ai_chat_input_on_new_tab_page_decision(true, false, false, "b", false)
                .write_source_suffix,
            None
        );
        // pref الـday-zero مفعّل: true دائمًا حتى لو الـfeature
        // معطّل الآن (تعليق الأصل: يبقى مفعّلًا للأبد).
        assert!(
            show_ai_chat_input_on_new_tab_page_decision(false, false, false, "b", true).enabled
        );
        // day-zero param + ليس أول تشغيل: خارج الدراسة.
        assert_eq!(
            show_ai_chat_input_on_new_tab_page_decision(true, true, false, "b", false),
            NtpInputDecision {
                enabled: false,
                write_source_suffix: None,
                write_day_zero_enabled: false,
            }
        );
        // day-zero param + أول تشغيل: مفعّل ويُكتب pref
        // الـday-zero.
        assert_eq!(
            show_ai_chat_input_on_new_tab_page_decision(true, true, true, "", false),
            NtpInputDecision {
                enabled: true,
                write_source_suffix: Some("c"),
                write_day_zero_enabled: true,
            }
        );
        // الـfeature معطّل يسبق فحص day-zero: لا كتابة day-zero.
        assert_eq!(
            show_ai_chat_input_on_new_tab_page_decision(false, true, true, "c", false),
            NtpInputDecision {
                enabled: false,
                write_source_suffix: None,
                write_day_zero_enabled: false,
            }
        );
    }

    #[test]
    fn pref_names_are_complete_unique_and_literal() {
        assert_eq!(prefs::ALL_PREF_NAMES.len(), 63);
        let mut sorted = prefs::ALL_PREF_NAMES.to_vec();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted.len(), 63);
        assert!(prefs::ALL_PREF_NAMES
            .iter()
            .all(|n| n.starts_with("onyx.ai_chat.")));
        // عينات حرفية بما فيها الاسم القديم smart_modes والخطأ
        // الإملائي في اسم الثابت الأصلي.
        assert_eq!(prefs::AI_CHAT_SKILLS, "onyx.ai_chat.smart_modes");
        assert_eq!(
            prefs::OBSELETE_AI_CHAT_AUTO_GENERATE_QUESTIONS,
            "onyx.ai_chat.auto_generate_questions"
        );
        assert_eq!(prefs::ENABLED_BY_POLICY, "onyx.ai_chat.enabled_by_policy");
        assert_eq!(
            prefs::REMOTE_MODELS_CACHED_AT,
            "onyx.ai_chat.remote_models_cached_at"
        );
    }

    #[test]
    fn profile_registration_plan_matches_original_order() {
        let plan = names(profile_pref_registrations(true, Platform::Windows));
        assert_eq!(
            plan,
            [
                prefs::LAST_ACCEPTED_DISCLAIMER,
                prefs::AI_CHAT_STORAGE_ENABLED,
                prefs::AI_CHAT_AUTOCOMPLETE_PROVIDER_ENABLED,
                prefs::USER_DISMISSED_PREMIUM_PROMPT,
                prefs::USER_DISMISSED_STORAGE_NOTICE,
                prefs::AI_CHAT_CONTEXT_MENU_ENABLED,
                prefs::AI_CHAT_SHOW_TOOLBAR_BUTTON,
                prefs::AI_CHAT_TOOLBAR_BUTTON_OPENS_FULL_PAGE,
                prefs::AI_CHAT_TAB_ORGANIZATION_ENABLED,
                prefs::AI_CHAT_TAB_ORGANIZATION_MODEL_KEY,
                prefs::AI_CHAT_TAB_ORGANIZATION_SEND_PAGE_CONTENT,
                prefs::AI_CHAT_USER_CUSTOMIZATION_ENABLED,
                prefs::AI_CHAT_USER_MEMORY_ENABLED,
                prefs::AI_CHAT_USER_CUSTOMIZATIONS,
                prefs::AI_CHAT_USER_MEMORIES,
                prefs::AI_CHAT_SKILLS,
                prefs::AI_CHAT_OLLAMA_FETCH_ENABLED,
                prefs::AI_CHAT_WORKSPACE_CREATION_ENABLED,
                prefs::AI_CHAT_CONVERSATION_SHARES,
                prefs::AI_CHAT_DICTATION_LOCALE,
                prefs::AI_CHAT_OBLIVIOUS_HTTP_KEY_CONFIGS,
                prefs::REMOTE_MODELS_CACHED_AT,
                prefs::ENABLED_BY_POLICY,
            ]
        );
        let plan = profile_pref_registrations(true, Platform::Windows);
        assert_eq!(
            default_of(plan, prefs::LAST_ACCEPTED_DISCLAIMER),
            Some(PrefDefault::TimeEmpty)
        );
        assert_eq!(
            default_of(plan, prefs::AI_CHAT_STORAGE_ENABLED),
            Some(PrefDefault::Bool(true))
        );
        assert_eq!(
            default_of(plan, prefs::USER_DISMISSED_PREMIUM_PROMPT),
            Some(PrefDefault::Bool(false))
        );
        assert_eq!(
            default_of(plan, prefs::AI_CHAT_TAB_ORGANIZATION_MODEL_KEY),
            Some(PrefDefault::String("chat-automatic"))
        );
        assert_eq!(
            default_of(plan, prefs::AI_CHAT_USER_CUSTOMIZATIONS),
            Some(PrefDefault::Dictionary)
        );
        assert_eq!(
            default_of(plan, prefs::AI_CHAT_USER_MEMORIES),
            Some(PrefDefault::List)
        );
        assert_eq!(
            default_of(plan, prefs::AI_CHAT_CONVERSATION_SHARES),
            Some(PrefDefault::String(""))
        );
        assert_eq!(
            default_of(plan, prefs::ENABLED_BY_POLICY),
            Some(PrefDefault::Bool(true))
        );
    }

    #[test]
    fn profile_registration_android_and_disabled_branches() {
        // Android: الستة الخاصة به في موضعها بعد
        // kUserDismissedStorageNotice مباشرة كما في الأصل.
        let plan = names(profile_pref_registrations(true, Platform::Android));
        assert_eq!(plan.len(), 29);
        assert_eq!(
            &plan[5..11],
            [
                prefs::AI_CHAT_SUBSCRIPTION_ACTIVE_ANDROID,
                prefs::AI_CHAT_PURCHASE_TOKEN_ANDROID,
                prefs::AI_CHAT_PACKAGE_NAME_ANDROID,
                prefs::AI_CHAT_PRODUCT_ID_ANDROID,
                prefs::AI_CHAT_ORDER_ID_ANDROID,
                prefs::AI_CHAT_SUBSCRIPTION_LINK_STATUS_ANDROID,
            ]
        );
        assert_eq!(
            default_of(
                profile_pref_registrations(true, Platform::Android),
                prefs::AI_CHAT_SUBSCRIPTION_LINK_STATUS_ANDROID
            ),
            Some(PrefDefault::Integer(0))
        );
        // الـfeature معطّل: لا شيء إلا kEnabledByPolicy خارج
        // الشرط، على أي منصة.
        for platform in [Platform::Windows, Platform::Android] {
            assert_eq!(
                names(profile_pref_registrations(false, platform)),
                [prefs::ENABLED_BY_POLICY]
            );
        }
    }

    #[test]
    fn migration_and_local_state_plans_match_original() {
        assert_eq!(
            names(profile_pref_registrations_for_migration(true)),
            [prefs::OBSELETE_AI_CHAT_AUTO_GENERATE_QUESTIONS]
        );
        assert_eq!(
            default_of(
                profile_pref_registrations_for_migration(true),
                prefs::OBSELETE_AI_CHAT_AUTO_GENERATE_QUESTIONS
            ),
            Some(PrefDefault::Bool(false))
        );
        assert_eq!(
            names(profile_pref_registrations_for_migration(false)).len(),
            0
        );
        let plan = local_state_pref_registrations();
        assert_eq!(
            names(plan),
            [
                prefs::AI_CHAT_PREMIUM_CREDENTIAL_CACHE,
                prefs::NTP_INPUT_DAY_ZERO_ENABLED,
                prefs::NTP_INPUT_SOURCE_SUFFIX,
            ]
        );
        assert_eq!(
            default_of(plan, prefs::AI_CHAT_PREMIUM_CREDENTIAL_CACHE),
            Some(PrefDefault::Dictionary)
        );
        assert_eq!(
            default_of(plan, prefs::NTP_INPUT_DAY_ZERO_ENABLED),
            Some(PrefDefault::Bool(false))
        );
        assert_eq!(
            default_of(plan, prefs::NTP_INPUT_SOURCE_SUFFIX),
            Some(PrefDefault::String(""))
        );
    }

    fn parts<'a>(
        is_valid: bool,
        scheme: &'a str,
        host: &'a str,
        path: &'a str,
        fragment: &'a str,
    ) -> UrlParts<'a> {
        UrlParts {
            is_valid,
            scheme,
            host,
            path,
            fragment,
        }
    }

    #[test]
    fn onyx_search_url_decision_and_unconfigured_fail_closed() {
        // نفس فروع قرار الأصل، على نطاق بحثنا المضبوط عند حد
        // الربط (مثال اختبار عام، لا نطاق منتج مدّعى).
        let domain = "search.example";
        assert!(is_onyx_search_url(
            parts(true, "https", "search.example", "/", ""),
            domain
        ));
        assert!(!is_onyx_search_url(
            parts(true, "http", "search.example", "/", ""),
            domain
        ));
        assert!(!is_onyx_search_url(
            parts(true, "https", "test.example", "/", ""),
            domain
        ));
        assert!(!is_onyx_search_url(
            parts(true, "https", "example", "/", ""),
            domain
        ));
        assert!(!is_onyx_search_url(parts(false, "", "", "", ""), domain));
        // غير مضبوط: لا رابط بحث ولا سقوط لوجهة Brave.
        assert!(!is_onyx_search_url(
            parts(true, "https", "search.example", "/", ""),
            ""
        ));
        assert!(!is_onyx_search_url(parts(true, "https", "", "/", ""), ""));
    }

    #[test]
    fn open_ai_chat_button_url_own_identity() {
        // نفس شكل زر الأصل واستعماله: مضيف بحثنا + مسار
        // مساعدنا + ref سياق غير فارغ.
        let domain = "search.example";
        assert!(is_open_ai_chat_button_from_search_url(
            parts(true, "https", "search.example", "/assistant", "5566"),
            domain
        ));
        assert!(!is_open_ai_chat_button_from_search_url(
            parts(false, "", "", "", ""),
            domain
        ));
        assert!(!is_open_ai_chat_button_from_search_url(
            parts(true, "https", "search.example", "/", ""),
            domain
        ));
        // ref فارغ ("/assistant#") يُرفض.
        assert!(!is_open_ai_chat_button_from_search_url(
            parts(true, "https", "search.example", "/assistant", ""),
            domain
        ));
        assert!(!is_open_ai_chat_button_from_search_url(
            parts(true, "https", "example", "/assistant", "5566"),
            domain
        ));
        // مسار هوية الأصل لا يفتح مساعدنا.
        assert!(!is_open_ai_chat_button_from_search_url(
            parts(true, "https", "search.example", "/leo", "5566"),
            domain
        ));
    }

    #[test]
    fn conversation_urls_match_original_construction() {
        assert_eq!(AI_CHAT_UI_URL, "chrome://onyx-ai/");
        assert_eq!(TAB_ASSOCIATED_CONVERSATION_URL, "chrome://onyx-ai/tab");
        assert_eq!(CONVERSATION_URL_PREFIX, "chrome://onyx-ai/");
        // بند 18: بناء الرابط كاملًا قدرة قائمة لا بادئة فقط.
        assert_eq!(conversation_url("abc-123"), "chrome://onyx-ai/abc-123");
        assert_eq!(conversation_url(""), "chrome://onyx-ai/");
        // TrimString(path, "/", TRIM_ALL): قصّ كل / من الطرفين.
        assert_eq!(conversation_uuid_from_path("/abc-123/"), "abc-123");
        assert_eq!(conversation_uuid_from_path("abc-123"), "abc-123");
        assert_eq!(conversation_uuid_from_path("///abc///"), "abc");
        assert_eq!(conversation_uuid_from_path("/"), "");
        assert_eq!(conversation_uuid_from_path(""), "");
        // الشرطات الداخلية لا تُمَس.
        assert_eq!(conversation_uuid_from_path("/a/b/"), "a/b");
    }

    #[test]
    fn workspace_host_shapes_mirror_original_unittest() {
        // حالات WorkspaceHostShapes الثمانية كما هي: (مضيف،
        // مساحة عمل؟، عارض؟).
        let expectations: [(&str, bool, bool); 8] = [
            ("abc.onyx-workspace", true, false),
            ("onyx-workspace", false, false),
            (".onyx-workspace", false, false),
            ("abc.onyx-workspace.evil", false, false),
            ("view.abc.onyx-workspace", false, true),
            ("view.onyx-workspace", true, false),
            ("view.a.b.onyx-workspace", false, false),
            ("view.view.abc.onyx-workspace", false, false),
        ];
        for (host, is_workspace, is_view) in expectations {
            assert_eq!(is_ai_chat_workspace_host(host), is_workspace, "{host}");
            assert_eq!(is_ai_chat_workspace_view_host(host), is_view, "{host}");
        }
        // مضيف هوية الأصل لا يُقبل مساحة عمل عندنا.
        assert!(!is_ai_chat_workspace_host("abc.leo-workspace"));
    }
}
