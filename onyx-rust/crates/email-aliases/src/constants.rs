// Copyright (c) 2026 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! ثوابت مكوّن email_aliases — ترجمة حرفية إلى Rust من brave-core
//! (MPL 2.0)، commit `94b90e57081f23ad4fed2e803cd5f06a5708a85b`
//! (1.104.1)، الملف: `components/email_aliases/constants.h`.
//! النطاق `brave://` حرفي كما الأصل؛ إعادة تسمية الهوية عند الربط
//! بالواجهة عيب EALIAS-07. لا اختبار أصلي؛ اختبار أسفل الملف من
//! عندنا.

/// `kEmailAliasesSettingsURL`.
pub const EMAIL_ALIASES_SETTINGS_URL: &str = "brave://settings/email-aliases";

/// `kEmailAliasesSettingsHost`.
pub const EMAIL_ALIASES_SETTINGS_HOST: &str = "email-aliases";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_match_original() {
        assert_eq!(EMAIL_ALIASES_SETTINGS_URL, "brave://settings/email-aliases");
        assert_eq!(EMAIL_ALIASES_SETTINGS_HOST, "email-aliases");
    }
}
