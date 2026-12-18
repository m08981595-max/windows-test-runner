// Copyright (c) 2023 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! مساعد ONYX RUST — مقابلنا الخاص لشكل مساعد Brave واستعماله
//! وقدراته بهويتنا وخدماتنا (SPEC بند 25)، مبني على ترجمة
//! جزئية حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1).
//!
//! المترجم حتى الآن من `components/ai_chat/`:
//! - منطق `core/common` النقي في [`common`] و[`pref_names`]:
//!   أعلام البناء، ثوابت `constants.h`، الـfeatures الثلاثون
//!   وبارامتراتها الـ23 وقرارات `Is*` (بما فيها خطة كتابة
//!   إدخال صفحة التبويب الجديد)، أسماء الـprefs الـ63 وخطط
//!   تسجيلها بترتيب الأصل، قرارا روابط بحثنا، روابط
//!   المحادثة، وشكل مضيف مساحة عملنا — باختبارات تعكس
//!   `utils_unittest.cc` و`leo_workspace_util_unittest.cc`
//!   وحالات الملفات نفسها. (`pref_names_unittest.cc` في الأصل
//!   هيكل اختبار فارغ بلا أي حالة، فلا تغطية تُدّعى منه.)
//!
//! بقية المكوّن لم تُترجم بعد ولا يُدّعى غير ذلك: بقية
//! `core/common` (`prefs` و`proto_conversion` و`yt_util`
//! والـmojom)، و`core/browser` (الخدمة والنماذج والمحادثات
//! والأدوات والمزامنة)، و`content` و`renderer` وواجهة
//! `resources` و`ios`. خدمة النماذج وسيرفراتها ليست في
//! السورس أصلًا (SPEC-AR.md بند 6)؛ مقابلنا الخاص يقوم على
//! نطاقنا ومفاتيحنا، وحتى يقوم لا وجهة Brave ولا مفتاحها هنا
//! (وجهات المشاركة/الودجت فارغة = غير مضبوطة) والعمل بنموذج
//! المستخدم BYOM/المحلي. محرك Chromium يبقى تحت بقرار عبد الله
//! (بند 14)، والترجمة حرفية مكوّنًا بمكوّن (بند 15)؛ حدود
//! الربط وعيوب المطابقة الصريحة موثقة في [`common`]،
//! والتفصيل في `docs/WAVE4-LEO-AR.md`.

#![forbid(unsafe_code)]

pub mod common;
pub mod pref_names;

pub use common::{
    conversation_url, conversation_uuid_from_path, default_build_flags,
    is_ai_chat_agent_profile_enabled, is_ai_chat_deep_research_enabled,
    is_ai_chat_detailed_page_content_extraction_enabled, is_ai_chat_enabled,
    is_ai_chat_first_enabled, is_ai_chat_global_side_panel_everywhere_enabled,
    is_ai_chat_history_enabled, is_ai_chat_workspace_host, is_ai_chat_workspace_view_host,
    is_allow_private_ips_enabled, is_code_execution_tool_enabled,
    is_context_menu_rewrite_in_place_enabled, is_custom_site_distiller_scripts_enabled,
    is_near_models_enabled, is_onyx_search_url, is_open_ai_chat_button_from_search_url,
    is_open_ai_chat_from_search_enabled, is_page_context_enabled_initially,
    is_summary_model_enabled, is_tab_organization_enabled, local_state_pref_registrations,
    profile_pref_registrations, profile_pref_registrations_for_migration,
    show_ai_chat_input_on_new_tab_page_decision, AiChatFeatures, BuildFlags, FeatureParam,
    NtpInputDecision, Platform, PrefDefault, PrefRegistration, PrefRegistrations, UrlParts,
    AI_CHAT_UI_URL, ASSISTANT_DISPLAY_NAME, CONVERSATION_URL_PREFIX, EMBEDDED_SERVICE_KEY,
    TAB_ASSOCIATED_CONVERSATION_URL,
};
