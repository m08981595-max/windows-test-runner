// Copyright (c) 2023 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! أسماء prefs مساعد ONYX RUST (`onyx.ai_chat.*` بهويتنا،
//! بند 25) — ترجمة حرفية إلى Rust من brave-core
//! (MPL 2.0)، commit `94b90e57081f23ad4fed2e803cd5f06a5708a85b`
//! (1.104.1)، الملف:
//! - `components/ai_chat/core/common/pref_names.h`
//!   (الأسماء الـ63 كلها، بترتيب الأصل وقيمها حرفيًا؛ التسجيل
//!   نفسه في [`super`] من `pref_names.cc`).
//!
//! ملحوظات أمانة:
//! - الأسماء الستة المنتهية بـ`Android` في الأصل داخل
//!   `#if BUILDFLAG(IS_ANDROID)` فلا توجد أصلًا خارج Android؛
//!   هنا الثوابت موجودة كبيانات دائمًا وخطط التسجيل في
//!   [`super`] تحجبها خارج Android — فرق بنيوي موثق في
//!   `docs/WAVE4-LEO-AR.md`، لا يُدّعى أنه مطابق بنيويًا.
//! - خطأ إملائي في اسم الأصل `kObselete...` محفوظ في التوثيق
//!   ([`OBSELETE_AI_CHAT_AUTO_GENERATE_QUESTIONS`]) وقيمة
//!   الـpref نفسها كما هي.
//! - أسماء P3A الكثيرة هنا لا تُسجَّل في `pref_names.cc`
//!   أصلًا (تسجيلها خارج هذه الوحدة)؛ وجود الاسم لا يعني
//!   تسجيله هنا.

/// `kLastAcceptedDisclaimer`
pub const LAST_ACCEPTED_DISCLAIMER: &str = "onyx.ai_chat.last_accepted_disclaimer";
/// `kBraveChatStorageEnabled`
pub const AI_CHAT_STORAGE_ENABLED: &str = "onyx.ai_chat.storage_enabled";
/// `kBraveChatAutocompleteProviderEnabled`
pub const AI_CHAT_AUTOCOMPLETE_PROVIDER_ENABLED: &str =
    "onyx.ai_chat.autocomplete_provider_enabled";
/// `kBraveChatP3AChatCountWeeklyStorage`
pub const AI_CHAT_P3A_CHAT_COUNT_WEEKLY_STORAGE: &str = "onyx.ai_chat.p3a_chat_count";
/// `kBraveChatP3AChatWithHistoryCountWeeklyStorage`
pub const AI_CHAT_P3A_CHAT_WITH_HISTORY_COUNT_WEEKLY_STORAGE: &str =
    "onyx.ai_chat.p3a_chat_with_history_count";
/// `kBraveChatP3AChatDurationsWeeklyStorage`
pub const AI_CHAT_P3A_CHAT_DURATIONS_WEEKLY_STORAGE: &str = "onyx.ai_chat.p3a_chat_durations";
/// `kBraveChatP3APromptCountWeeklyStorage`
pub const AI_CHAT_P3A_PROMPT_COUNT_WEEKLY_STORAGE: &str = "onyx.ai_chat.p3a_prompt_count";
/// `kBraveChatP3ASkillsWeeklySessionsStorage`
pub const AI_CHAT_P3A_SKILLS_WEEKLY_SESSIONS_STORAGE: &str =
    "onyx.ai_chat.p3a_skills_weekly_sessions";
/// `kBraveChatP3ASkillsExplicitSelectionStorage`
pub const AI_CHAT_P3A_SKILLS_EXPLICIT_SELECTION_STORAGE: &str =
    "onyx.ai_chat.p3a_skills_explicit_selection";
/// `kBraveChatP3ASkillsPromptCountStorage`
pub const AI_CHAT_P3A_SKILLS_PROMPT_COUNT_STORAGE: &str = "onyx.ai_chat.p3a_skills_prompt_count";
/// `kBraveChatP3ASessionDurationWithSkillStorage`
pub const AI_CHAT_P3A_SESSION_DURATION_WITH_SKILL_STORAGE: &str =
    "onyx.ai_chat.p3a_session_duration_with_skill";
/// `kBraveChatP3ASkillsLastEngagementTime`
pub const AI_CHAT_P3A_SKILLS_LAST_ENGAGEMENT_TIME: &str =
    "onyx.ai_chat.p3a_skills_last_engagement_time";
/// `kBraveChatP3ASkillsUsedStorage`
pub const AI_CHAT_P3A_SKILLS_USED_STORAGE: &str = "onyx.ai_chat.p3a_skills_used";
/// `kBraveChatPremiumCredentialCache`
pub const AI_CHAT_PREMIUM_CREDENTIAL_CACHE: &str = "onyx.ai_chat.premium_credential_cache";
/// `kAIChatObliviousHttpKeyConfigs`
pub const AI_CHAT_OBLIVIOUS_HTTP_KEY_CONFIGS: &str = "onyx.ai_chat.oblivious_http_key_configs";
/// `kUserDismissedPremiumPrompt`
pub const USER_DISMISSED_PREMIUM_PROMPT: &str = "onyx.ai_chat.user_dismissed_premium_prompt";
/// `kUserDismissedStorageNotice`
pub const USER_DISMISSED_STORAGE_NOTICE: &str = "onyx.ai_chat.user_dismissed_storage_notice";
/// `kBraveChatP3AOmniboxOpenWeeklyStorage`
pub const AI_CHAT_P3A_OMNIBOX_OPEN_WEEKLY_STORAGE: &str = "onyx.ai_chat.p3a_omnibox_open";
/// `kBraveChatP3AOmniboxAutocompleteWeeklyStorage`
pub const AI_CHAT_P3A_OMNIBOX_AUTOCOMPLETE_WEEKLY_STORAGE: &str =
    "onyx.ai_chat.p3a_omnibox_autocomplete";
/// `kBraveChatP3ALastPremiumCheck`
pub const AI_CHAT_P3A_LAST_PREMIUM_CHECK: &str = "onyx.ai_chat.p3a_last_premium_check";
/// `kBraveChatP3ALastPremiumStatus`
pub const AI_CHAT_P3A_LAST_PREMIUM_STATUS: &str = "onyx.ai_chat.p3a_last_premium_status";
/// `kBraveChatP3AFirstUsageTime`
pub const AI_CHAT_P3A_FIRST_USAGE_TIME: &str = "onyx.ai_chat.p3a_first_usage_time";
/// `kBraveChatP3ALastUsageTime`
pub const AI_CHAT_P3A_LAST_USAGE_TIME: &str = "onyx.ai_chat.p3a_last_usage_time";
/// `kBraveChatP3AUsedSecondDay`
pub const AI_CHAT_P3A_USED_SECOND_DAY: &str = "onyx.ai_chat.p3a_used_second_day";
/// `kBraveChatP3AContextMenuUsages`
pub const AI_CHAT_P3A_CONTEXT_MENU_USAGES: &str = "onyx.ai_chat.p3a_context_menu_usages";
/// `kBraveChatP3AEntryPointUsages`
pub const AI_CHAT_P3A_ENTRY_POINT_USAGES: &str = "onyx.ai_chat.p3a_entry_point_usages";
/// `kBraveChatP3ASidebarUsages`
pub const AI_CHAT_P3A_SIDEBAR_USAGES: &str = "onyx.ai_chat.p3a_sidebar_usages";
/// `kBraveChatP3AFullPageSwitches`
pub const AI_CHAT_P3A_FULL_PAGE_SWITCHES: &str = "onyx.ai_chat.p3a_full_page_switches";
/// `kBraveChatP3ALastContextMenuUsageTime`
pub const AI_CHAT_P3A_LAST_CONTEXT_MENU_USAGE_TIME: &str =
    "onyx.ai_chat.p3a_last_context_menu_time";
/// `kBraveChatP3AFirstChatPromptsReported`
pub const AI_CHAT_P3A_FIRST_CHAT_PROMPTS_REPORTED: &str =
    "onyx.ai_chat.p3a_first_chat_prompts_reported";
/// `kBraveChatP3AContextSourceUsages`
pub const AI_CHAT_P3A_CONTEXT_SOURCE_USAGES: &str = "onyx.ai_chat.p3a_context_source_usages";
/// `kBraveChatP3ARateLimitStops`
pub const AI_CHAT_P3A_RATE_LIMIT_STOPS: &str = "onyx.ai_chat.p3a_rate_limit_stops";
/// `kBraveChatP3AContextLimits`
pub const AI_CHAT_P3A_CONTEXT_LIMITS: &str = "onyx.ai_chat.p3a_context_limits";
/// `kTabFocusP3ATotalTabCount`
pub const TAB_FOCUS_P3A_TOTAL_TAB_COUNT: &str = "onyx.ai_chat.p3a_tab_focus_total_tab_count";
/// `kTabFocusP3AMaxTabCount`
pub const TAB_FOCUS_P3A_MAX_TAB_COUNT: &str = "onyx.ai_chat.p3a_tab_focus_max_tab_count";
/// `kTabFocusP3ASessionCount`
pub const TAB_FOCUS_P3A_SESSION_COUNT: &str = "onyx.ai_chat.p3a_tab_focus_session_count";
/// `kTabFocusP3ALastUsageTime`
pub const TAB_FOCUS_P3A_LAST_USAGE_TIME: &str = "onyx.ai_chat.p3a_tab_focus_last_usage_time";
/// `kBraveChatSubscriptionActiveAndroid` (Android فقط في الأصل)
pub const AI_CHAT_SUBSCRIPTION_ACTIVE_ANDROID: &str = "onyx.ai_chat.subscription_active_android";
/// `kBraveChatPurchaseTokenAndroid` (Android فقط في الأصل)
pub const AI_CHAT_PURCHASE_TOKEN_ANDROID: &str = "onyx.ai_chat.purchase_token_android";
/// `kBraveChatPackageNameAndroid` (Android فقط في الأصل)
pub const AI_CHAT_PACKAGE_NAME_ANDROID: &str = "onyx.ai_chat.package_name_android";
/// `kBraveChatProductIdAndroid` (Android فقط في الأصل)
pub const AI_CHAT_PRODUCT_ID_ANDROID: &str = "onyx.ai_chat.product_id_android";
/// `kBraveChatOrderIdAndroid` (Android فقط في الأصل)
pub const AI_CHAT_ORDER_ID_ANDROID: &str = "onyx.ai_chat.order_id_android";
/// `kBraveChatSubscriptionLinkStatusAndroid` (Android فقط في الأصل)
pub const AI_CHAT_SUBSCRIPTION_LINK_STATUS_ANDROID: &str =
    "onyx.ai_chat.subscription_link_status_android";
/// `kBraveAIChatContextMenuEnabled`
pub const AI_CHAT_CONTEXT_MENU_ENABLED: &str = "onyx.ai_chat.context_menu_enabled";
/// `kBraveAIChatShowToolbarButton`
pub const AI_CHAT_SHOW_TOOLBAR_BUTTON: &str = "onyx.ai_chat.show_toolbar_button";
/// `kBraveAIChatToolbarButtonOpensFullPage`
pub const AI_CHAT_TOOLBAR_BUTTON_OPENS_FULL_PAGE: &str =
    "onyx.ai_chat.toolbar_button_opens_full_page";
/// `kEnabledByPolicy`
pub const ENABLED_BY_POLICY: &str = "onyx.ai_chat.enabled_by_policy";
/// `kObseleteBraveChatAutoGenerateQuestions`
pub const OBSELETE_AI_CHAT_AUTO_GENERATE_QUESTIONS: &str = "onyx.ai_chat.auto_generate_questions";
/// `kBraveAIChatTabOrganizationEnabled`
pub const AI_CHAT_TAB_ORGANIZATION_ENABLED: &str = "onyx.ai_chat.tab_organization_enabled";
/// `kBraveAIChatTabOrganizationModelKey`
pub const AI_CHAT_TAB_ORGANIZATION_MODEL_KEY: &str = "onyx.ai_chat.tab_organization_model_key";
/// `kBraveAIChatTabOrganizationSendPageContent`
pub const AI_CHAT_TAB_ORGANIZATION_SEND_PAGE_CONTENT: &str =
    "onyx.ai_chat.tab_organization_send_page_content";
/// `kNtpInputDayZeroEnabled`
pub const NTP_INPUT_DAY_ZERO_ENABLED: &str = "onyx.ai_chat.ntp_input_day_zero_enabled";
/// `kNtpInputSourceSuffix`
pub const NTP_INPUT_SOURCE_SUFFIX: &str = "onyx.ai_chat.ntp_input_source_suffix";
/// `kBraveAIChatUserCustomizationEnabled`
pub const AI_CHAT_USER_CUSTOMIZATION_ENABLED: &str = "onyx.ai_chat.user_customization_enabled";
/// `kBraveAIChatUserCustomizations`
pub const AI_CHAT_USER_CUSTOMIZATIONS: &str = "onyx.ai_chat.user_customizations";
/// `kBraveAIChatUserMemoryEnabled`
pub const AI_CHAT_USER_MEMORY_ENABLED: &str = "onyx.ai_chat.user_memory_enabled";
/// `kBraveAIChatUserMemories`
pub const AI_CHAT_USER_MEMORIES: &str = "onyx.ai_chat.user_memories";
/// `kBraveAIChatSkills`
pub const AI_CHAT_SKILLS: &str = "onyx.ai_chat.smart_modes";
/// `kBraveAIChatOllamaFetchEnabled`
pub const AI_CHAT_OLLAMA_FETCH_ENABLED: &str = "onyx.ai_chat.ollama_fetch_enabled";
/// `kBraveAIChatWorkspaceCreationEnabled`
pub const AI_CHAT_WORKSPACE_CREATION_ENABLED: &str = "onyx.ai_chat.workspace_creation_enabled";
/// `kBraveAIChatConversationShares`
pub const AI_CHAT_CONVERSATION_SHARES: &str = "onyx.ai_chat.conversation_shares";
/// `kBraveAIChatDictationLocale`
pub const AI_CHAT_DICTATION_LOCALE: &str = "onyx.ai_chat.dictation_locale";
/// `kRemoteModelsCachedAt`
pub const REMOTE_MODELS_CACHED_AT: &str = "onyx.ai_chat.remote_models_cached_at";

/// الأسماء الـ63 كلها بترتيب ظهورها في `pref_names.h`
/// (بما فيها الستة الخاصة بـAndroid، انظر ملحوظة الرأس).
pub const ALL_PREF_NAMES: &[&str] = &[
    LAST_ACCEPTED_DISCLAIMER,
    AI_CHAT_STORAGE_ENABLED,
    AI_CHAT_AUTOCOMPLETE_PROVIDER_ENABLED,
    AI_CHAT_P3A_CHAT_COUNT_WEEKLY_STORAGE,
    AI_CHAT_P3A_CHAT_WITH_HISTORY_COUNT_WEEKLY_STORAGE,
    AI_CHAT_P3A_CHAT_DURATIONS_WEEKLY_STORAGE,
    AI_CHAT_P3A_PROMPT_COUNT_WEEKLY_STORAGE,
    AI_CHAT_P3A_SKILLS_WEEKLY_SESSIONS_STORAGE,
    AI_CHAT_P3A_SKILLS_EXPLICIT_SELECTION_STORAGE,
    AI_CHAT_P3A_SKILLS_PROMPT_COUNT_STORAGE,
    AI_CHAT_P3A_SESSION_DURATION_WITH_SKILL_STORAGE,
    AI_CHAT_P3A_SKILLS_LAST_ENGAGEMENT_TIME,
    AI_CHAT_P3A_SKILLS_USED_STORAGE,
    AI_CHAT_PREMIUM_CREDENTIAL_CACHE,
    AI_CHAT_OBLIVIOUS_HTTP_KEY_CONFIGS,
    USER_DISMISSED_PREMIUM_PROMPT,
    USER_DISMISSED_STORAGE_NOTICE,
    AI_CHAT_P3A_OMNIBOX_OPEN_WEEKLY_STORAGE,
    AI_CHAT_P3A_OMNIBOX_AUTOCOMPLETE_WEEKLY_STORAGE,
    AI_CHAT_P3A_LAST_PREMIUM_CHECK,
    AI_CHAT_P3A_LAST_PREMIUM_STATUS,
    AI_CHAT_P3A_FIRST_USAGE_TIME,
    AI_CHAT_P3A_LAST_USAGE_TIME,
    AI_CHAT_P3A_USED_SECOND_DAY,
    AI_CHAT_P3A_CONTEXT_MENU_USAGES,
    AI_CHAT_P3A_ENTRY_POINT_USAGES,
    AI_CHAT_P3A_SIDEBAR_USAGES,
    AI_CHAT_P3A_FULL_PAGE_SWITCHES,
    AI_CHAT_P3A_LAST_CONTEXT_MENU_USAGE_TIME,
    AI_CHAT_P3A_FIRST_CHAT_PROMPTS_REPORTED,
    AI_CHAT_P3A_CONTEXT_SOURCE_USAGES,
    AI_CHAT_P3A_RATE_LIMIT_STOPS,
    AI_CHAT_P3A_CONTEXT_LIMITS,
    TAB_FOCUS_P3A_TOTAL_TAB_COUNT,
    TAB_FOCUS_P3A_MAX_TAB_COUNT,
    TAB_FOCUS_P3A_SESSION_COUNT,
    TAB_FOCUS_P3A_LAST_USAGE_TIME,
    AI_CHAT_SUBSCRIPTION_ACTIVE_ANDROID,
    AI_CHAT_PURCHASE_TOKEN_ANDROID,
    AI_CHAT_PACKAGE_NAME_ANDROID,
    AI_CHAT_PRODUCT_ID_ANDROID,
    AI_CHAT_ORDER_ID_ANDROID,
    AI_CHAT_SUBSCRIPTION_LINK_STATUS_ANDROID,
    AI_CHAT_CONTEXT_MENU_ENABLED,
    AI_CHAT_SHOW_TOOLBAR_BUTTON,
    AI_CHAT_TOOLBAR_BUTTON_OPENS_FULL_PAGE,
    ENABLED_BY_POLICY,
    OBSELETE_AI_CHAT_AUTO_GENERATE_QUESTIONS,
    AI_CHAT_TAB_ORGANIZATION_ENABLED,
    AI_CHAT_TAB_ORGANIZATION_MODEL_KEY,
    AI_CHAT_TAB_ORGANIZATION_SEND_PAGE_CONTENT,
    NTP_INPUT_DAY_ZERO_ENABLED,
    NTP_INPUT_SOURCE_SUFFIX,
    AI_CHAT_USER_CUSTOMIZATION_ENABLED,
    AI_CHAT_USER_CUSTOMIZATIONS,
    AI_CHAT_USER_MEMORY_ENABLED,
    AI_CHAT_USER_MEMORIES,
    AI_CHAT_SKILLS,
    AI_CHAT_OLLAMA_FETCH_ENABLED,
    AI_CHAT_WORKSPACE_CREATION_ENABLED,
    AI_CHAT_CONVERSATION_SHARES,
    AI_CHAT_DICTATION_LOCALE,
    REMOTE_MODELS_CACHED_AT,
];
