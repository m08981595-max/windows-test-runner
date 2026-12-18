// Copyright (c) 2022 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! ترجمة حرفية من
//! `components/permissions/contexts/brave_google_sign_in_permission_context.h`
//! و`.cc` في brave-core 1.104.1، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b`.
//! القاعدة `ContentSettingPermissionContextBase` و
//! `BrowserContext` و`PermissionsPolicyFeature::kNotFound`
//! حدود Chromium؛ المترجم هنا هو تخصيص Brave فقط:
//! نوع الإعداد وعدم التقييد بالأصول الآمنة.

use crate::bounds::ContentSettingsType;

/// يقابل `permissions::BraveGoogleSignInPermissionContext`.
#[derive(Debug)]
pub struct BraveGoogleSignInPermissionContext {
    content_settings_type: ContentSettingsType,
}

impl BraveGoogleSignInPermissionContext {
    // لا منشئ افتراضي في الأصل (يحتاج BrowserContext).
    #[allow(clippy::new_without_default)]
    pub fn new() -> Self {
        BraveGoogleSignInPermissionContext {
            content_settings_type: ContentSettingsType::BRAVE_GOOGLE_SIGN_IN,
        }
    }

    pub fn content_settings_type(&self) -> ContentSettingsType {
        self.content_settings_type
    }

    /// يقابل `IsRestrictedToSecureOrigins` في الأصل.
    pub fn is_restricted_to_secure_origins(&self) -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn type_and_not_restricted() {
        let context = BraveGoogleSignInPermissionContext::new();
        assert_eq!(
            context.content_settings_type(),
            ContentSettingsType::BRAVE_GOOGLE_SIGN_IN
        );
        assert!(!context.is_restricted_to_secure_origins());
    }
}
