/* Copyright (c) 2024 The Brave Authors. All rights reserved.
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this file,
 * You can obtain one at https://mozilla.org/MPL/2.0/. */

//! أسماء prefs الخاصة بمحركات البحث — ترجمة حرفية إلى Rust
//! من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفان بترتيب الأصل وقيمهما وتعليقاتهما حرفيًا:
//! - `components/search_engines/brave_search_engines_pref_names.h`
//!   (حقوق 2024، namespace `prefs`)
//! - `browser/search_engines/pref_names.h`
//!   (حقوق 2022، بلا namespace)
//! - `chromium_src/components/search_engines/search_engines_pref_names.h`
//!   (حقوق 2021، namespace `prefs`) — ثوابت Brave الأربعة
//!   فيه بقيمها وترتيبها؛ رأس Chromium الأصلي الذي يصدّره
//!   ليس في اللقطة.
//! - قيمة `prefs::kSearchSuggestEnabled` (تعريفه في رأس
//!   Chromium غير الموجود في اللقطة) شاهدها في اللقطة
//!   `pref-key="search.suggest_enabled"` في
//!   `browser/resources/settings/brave_search_engines_page/brave_search_engines_page.html`.
//!
//! لا اختبار أصلي لهذه الوحدة في اللقطة؛ اختبار أسفل
//! الملف من عندنا على الأسماء والترتيب. تسجيل الـprefs
//! وقراءتها عند حدود `PrefService` في الوحدات المستدعية.

/// يقابل `prefs::kAddOpenSearchEngines`.
pub const K_ADD_OPEN_SEARCH_ENGINES: &str = "brave.other_search_engines_enabled";

// من `browser/search_engines/pref_names.h` (2022) بالترتيب نفسه:

// local state
/// يقابل `kEnableSearchSuggestionsByDefault` (حالة محلية
/// كما في تعليق الأصل).
pub const K_ENABLE_SEARCH_SUGGESTIONS_BY_DEFAULT: &str =
    "brave.enable_search_suggestions_by_default";

// Profile prefs
/// يقابل `kMigratedSearchDefaultInJP` (pref ملف شخصي كما
/// في تعليق الأصل).
pub const K_MIGRATED_SEARCH_DEFAULT_IN_JP: &str = "brave.migrated_search_default_in_jp";

// من `chromium_src/components/search_engines/search_engines_pref_names.h`
// (2021) بالترتيب نفسه:

/// يقابل `prefs::kDefaultSearchProviderByExtension`.
pub const K_DEFAULT_SEARCH_PROVIDER_BY_EXTENSION: &str =
    "brave.default_search_provider_by_extension";
/// يقابل `prefs::kBraveDefaultSearchVersion`.
pub const K_BRAVE_DEFAULT_SEARCH_VERSION: &str = "brave.search.default_version";
/// يقابل `prefs::kSyncedDefaultPrivateSearchProviderGUID`.
pub const K_SYNCED_DEFAULT_PRIVATE_SEARCH_PROVIDER_GUID: &str =
    "brave.default_private_search_provider_guid";
/// يقابل `prefs::kSyncedDefaultPrivateSearchProviderData`.
pub const K_SYNCED_DEFAULT_PRIVATE_SEARCH_PROVIDER_DATA: &str =
    "brave.default_private_search_provider_data";

/// يقابل `prefs::kSearchSuggestEnabled`؛ تعريفه في رأس
/// Chromium خارج اللقطة وقيمته شاهدها `pref-key` في صفحة
/// إعدادات محركات البحث في اللقطة (انظر رأس الملف).
pub const K_SEARCH_SUGGEST_ENABLED: &str = "search.suggest_enabled";

#[cfg(test)]
mod tests {
    use super::*;

    /// لا اختبار أصلي؛ اختبارنا على القيم بترتيب الأصل.
    #[test]
    fn pref_name_values_in_order() {
        assert_eq!(
            [
                K_ADD_OPEN_SEARCH_ENGINES,
                K_ENABLE_SEARCH_SUGGESTIONS_BY_DEFAULT,
                K_MIGRATED_SEARCH_DEFAULT_IN_JP,
                K_DEFAULT_SEARCH_PROVIDER_BY_EXTENSION,
                K_BRAVE_DEFAULT_SEARCH_VERSION,
                K_SYNCED_DEFAULT_PRIVATE_SEARCH_PROVIDER_GUID,
                K_SYNCED_DEFAULT_PRIVATE_SEARCH_PROVIDER_DATA,
                K_SEARCH_SUGGEST_ENABLED,
            ],
            [
                "brave.other_search_engines_enabled",
                "brave.enable_search_suggestions_by_default",
                "brave.migrated_search_default_in_jp",
                "brave.default_search_provider_by_extension",
                "brave.search.default_version",
                "brave.default_private_search_provider_guid",
                "brave.default_private_search_provider_data",
                "search.suggest_enabled",
            ]
        );
    }
}
