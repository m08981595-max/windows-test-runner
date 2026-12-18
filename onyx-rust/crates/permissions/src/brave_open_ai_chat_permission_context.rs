// Copyright (c) 2024 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! ترجمة حرفية من
//! `components/permissions/contexts/brave_open_ai_chat_permission_context.h`
//! و`.cc` في brave-core 1.104.1، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b`،
//! واختباراته منعكسة من
//! `brave_open_ai_chat_permission_context_unittest.cc`
//! بقدر الحد (المطالبة الفعلية في قاعدة Chromium).
//! `brave_domains::GetServicesDomain("search")` حد عند
//! [`crate::bounds`]؛ نطاق الخدمة يحتاج مقابلًا عندنا
//! (بند 6) والقيمة الحرفية باقية حتى يقوم.

use crate::bounds::{
    get_services_domain_search, ContentSetting, ContentSettingsType, Gurl, K_HTTPS_SCHEME,
};

/// يقابل `permissions::BraveOpenAIChatPermissionContext`.
#[derive(Debug)]
pub struct BraveOpenAiChatPermissionContext {
    content_settings_type: ContentSettingsType,
}

impl BraveOpenAiChatPermissionContext {
    // لا منشئ افتراضي في الأصل (يحتاج BrowserContext).
    #[allow(clippy::new_without_default)]
    pub fn new() -> Self {
        BraveOpenAiChatPermissionContext {
            content_settings_type: ContentSettingsType::BRAVE_OPEN_AI_CHAT,
        }
    }

    pub fn content_settings_type(&self) -> ContentSettingsType {
        self.content_settings_type
    }

    /// يقابل `GetContentSettingStatusInternal`: غير
    /// `https://search.brave.com` محظور، وما عداه
    /// يفوض لقاعدة Chromium (`base_status` هنا).
    pub fn get_content_setting_status_internal(
        &self,
        requesting_origin: &Gurl,
        base_status: ContentSetting,
    ) -> ContentSetting {
        // Check if origin is https://search.brave.com.
        if !requesting_origin.scheme_is(K_HTTPS_SCHEME)
            || requesting_origin.host() != get_services_domain_search()
        {
            return ContentSetting::CONTENT_SETTING_BLOCK;
        }
        base_status
    }

    /// يقابل `IsRestrictedToSecureOrigins` في الأصل.
    pub fn is_restricted_to_secure_origins(&self) -> bool {
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prompt_for_brave_search_delegates_to_base() {
        // PromptForBraveSearch: الأصل يطالب ويمنح؛ هنا
        // التفويض للقاعدة هو الجزء المترجم.
        let context = BraveOpenAiChatPermissionContext::new();
        assert_eq!(
            context.get_content_setting_status_internal(
                &Gurl::new("https://search.brave.com"),
                ContentSetting::CONTENT_SETTING_ASK
            ),
            ContentSetting::CONTENT_SETTING_ASK
        );
    }

    #[test]
    fn block_for_non_brave_search() {
        let context = BraveOpenAiChatPermissionContext::new();
        assert_eq!(
            context.get_content_setting_status_internal(
                &Gurl::new("https://brave.com"),
                ContentSetting::CONTENT_SETTING_ASK
            ),
            ContentSetting::CONTENT_SETTING_BLOCK
        );
    }

    #[test]
    fn not_allowed_in_insecure_origins() {
        let context = BraveOpenAiChatPermissionContext::new();
        assert!(context.is_restricted_to_secure_origins());
        assert_eq!(
            context.get_content_setting_status_internal(
                &Gurl::new("http://search.brave.com"),
                ContentSetting::CONTENT_SETTING_ASK
            ),
            ContentSetting::CONTENT_SETTING_BLOCK
        );
        assert_eq!(
            context.get_content_setting_status_internal(
                &Gurl::new("https://search.brave.com"),
                ContentSetting::CONTENT_SETTING_ASK
            ),
            ContentSetting::CONTENT_SETTING_ASK
        );
    }
}
