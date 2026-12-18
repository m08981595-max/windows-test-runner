// Copyright (c) 2026 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! أسماء prefs مكوّن email_aliases — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)، الملف:
//! `components/email_aliases/pref_names.h` (الثوابت الثمانية
//! بترتيبها وتعليقاتها). التسجيل نفسه في مواضعه الأصلية:
//! `EmailAliasesService::RegisterProfilePrefs` و
//! `EmailAliasesMetrics::RegisterProfilePrefs` و
//! `EmailAliasesNotes::RegisterProfilePrefs`. حدود
//! `PrefRegistrySimple`/`PrefService` في [`crate::bounds`]. لا
//! اختبار أصلي لهذا الملف؛ اختبار أسفله من عندنا.

/// `kEmailAliasesEnabled`.
pub const EMAIL_ALIASES_ENABLED: &str = "brave.email_aliases.enabled";

/// `kEmailAliasesNotes`: Preference key for storing the aliases notes.
pub const EMAIL_ALIASES_NOTES: &str = "brave.email_aliases.notes";

/// `kAliasesPresent`: Set to true once the user has at least one alias.
pub const ALIASES_PRESENT: &str = "brave.email_aliases.aliases_present";

/// `kClipboardCopyCountStorage`: Weekly storage list for clipboard
/// copy count metric.
pub const CLIPBOARD_COPY_COUNT_STORAGE: &str = "brave.email_aliases.clipboard_copy_count_storage";

/// `kSettingsPageMethodReported`: Set to true once the settings page
/// access method metric has been recorded.
pub const SETTINGS_PAGE_METHOD_REPORTED: &str = "brave.email_aliases.settings_page_method_reported";

/// `kPromoShown`.
pub const PROMO_SHOWN: &str = "brave.email_aliases.promo_shown";

/// `kEmailAliasesNewAliasAutofillSuggestionEnabled`: Whether to
/// suggest email aliases in autofill.
pub const EMAIL_ALIASES_NEW_ALIAS_AUTOFILL_SUGGESTION_ENABLED: &str =
    "brave.email_aliases.new_alias_autofill_suggestion_enabled";

/// `kCachedAliases`: List of alias email addresses cached from the
/// last successful refresh.
pub const CACHED_ALIASES: &str = "brave.email_aliases.cached_aliases";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pref_names_match_original_in_order() {
        assert_eq!(
            [
                EMAIL_ALIASES_ENABLED,
                EMAIL_ALIASES_NOTES,
                ALIASES_PRESENT,
                CLIPBOARD_COPY_COUNT_STORAGE,
                SETTINGS_PAGE_METHOD_REPORTED,
                PROMO_SHOWN,
                EMAIL_ALIASES_NEW_ALIAS_AUTOFILL_SUGGESTION_ENABLED,
                CACHED_ALIASES,
            ],
            [
                "brave.email_aliases.enabled",
                "brave.email_aliases.notes",
                "brave.email_aliases.aliases_present",
                "brave.email_aliases.clipboard_copy_count_storage",
                "brave.email_aliases.settings_page_method_reported",
                "brave.email_aliases.promo_shown",
                "brave.email_aliases.new_alias_autofill_suggestion_enabled",
                "brave.email_aliases.cached_aliases",
            ]
        );
    }
}
