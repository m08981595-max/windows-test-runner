// Copyright (c) 2026 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! نطاق سجل البحث الدلالي في الـomnibox — ترجمة حرفية
//! إلى Rust من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفان بترتيب الأصل وفروعهما حرفيًا:
//! - `components/omnibox/browser/semantic_history_scope.h`
//! - `components/omnibox/browser/semantic_history_scope.cc`
//!
//! لا اختبار أصلي لهذه الوحدة في اللقطة؛ اختبارات أسفل
//! الملف من عندنا على فروع الأصل وقصر دائرتها.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `TemplateURLService` و`TemplateURL` و
//!   `AutocompleteProviderClient` و
//!   `template_url_starter_pack_data::StarterPackId`
//!   (Chromium، ليست في اللقطة): حدود traits بالعمليات
//!   المستدعاة فقط وبأسماء الأصل، و`StarterPackId` رمزي
//!   بقدر `kHistory` المستعمل هنا.
//! - الكلمة المفتاحية `std::u16string` في الأصل؛ هنا
//!   `&str` بقيمتها والتحويل UTF-16 عند حد الربط.
//! - `l10n_util::GetStringUTF16(IDS_OMNIBOX_SEMANTIC_HISTORY_SCOPE_PLACEHOLDER_TEXT)`:
//!   النص المصدر الإنجليزي في
//!   `components/resources/omnibox_strings.grdp` محفوظ
//!   حرفيًا، والترجمة للغات الأخرى عند حد الربط.

/// يقابل `template_url_starter_pack_data::StarterPackId`
/// (Chromium) رمزيًا بقدر `kHistory` المستعمل هنا؛ قيمته
/// الرقمية وبقية الأنواع عند حد الربط.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StarterPackId {
    /// `StarterPackId::kHistory`.
    History,
    /// أي نوع آخر برمز الأصل كما هو عند حد الربط.
    Other(&'static str),
}

/// يقابل `TemplateURL` (Chromium) بقدر ما يقرأه هذا
/// الملف: `starter_pack_id()`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TemplateUrl {
    /// `starter_pack_id()`.
    pub starter_pack_id: StarterPackId,
}

/// حد `TemplateURLService` (Chromium) بالعملية المستدعاة
/// في هذا الملف فقط.
pub trait TemplateUrlService {
    /// يقابل `GetTemplateURLForKeyword(keyword)`.
    fn get_template_url_for_keyword(&self, keyword: &str) -> Option<TemplateUrl>;
}

/// حد `AutocompleteProviderClient` (Chromium) بالعملية
/// المستدعاة في هذا الملف فقط.
pub trait AutocompleteProviderClient {
    /// يقابل `GetBraveHistoryEmbeddingsSearch()`.
    fn get_brave_history_embeddings_search(&self) -> bool;
}

/// Whether `keyword` selects the @history scope while the profile has semantic
/// history search, the same check that gates its omnibox matches. Either
/// pointer may be null, which means no.
///
/// يقابل `IsSemanticHistoryScope(keyword,
/// template_url_service, provider_client)` بفروع الأصل
/// وقصر دائرتها: كلمة فارغة أو أي مؤشر فارغ ← `false`،
/// وإلا مطابقة حزمة البدء `kHistory` وتفعيل بحث تضمينات
/// السجل معًا.
pub fn is_semantic_history_scope(
    keyword: &str,
    template_url_service: Option<&dyn TemplateUrlService>,
    provider_client: Option<&dyn AutocompleteProviderClient>,
) -> bool {
    // حارس الأصل (semantic_history_scope.cc:18-20):
    // كلمة فارغة أو أي مؤشر فارغ ← false، والفك بعده
    // (:22 و:26)؛ هنا match على الثلاثة فلا expect
    // ينهي العملية بلا مقابل أصلي (بند 20).
    let (false, Some(template_url_service), Some(provider_client)) =
        (keyword.is_empty(), template_url_service, provider_client)
    else {
        return false;
    };
    let template_url = template_url_service.get_template_url_for_keyword(keyword);
    template_url.is_some_and(|url| url.starter_pack_id == StarterPackId::History)
        && provider_client.get_brave_history_embeddings_search()
}

/// يقابل رمز مورد
/// `IDS_OMNIBOX_SEMANTIC_HISTORY_SCOPE_PLACEHOLDER_TEXT`
/// حرفيًا؛ نصه المترجم عند حد الربط ولا يُخترع.
pub const IDS_OMNIBOX_SEMANTIC_HISTORY_SCOPE_PLACEHOLDER_TEXT_SYMBOL: &str =
    "IDS_OMNIBOX_SEMANTIC_HISTORY_SCOPE_PLACEHOLDER_TEXT";

/// The placeholder the @history scope shows while semantic history search is on.
///
/// يقابل `GetSemanticHistoryScopePlaceholder()` بقدر ما
/// يحدده هذا الملف: رمز المورد الذي يقرأه
/// `l10n_util::GetStringUTF16` عند حد الربط.
pub fn get_semantic_history_scope_placeholder_symbol() -> &'static str {
    IDS_OMNIBOX_SEMANTIC_HISTORY_SCOPE_PLACEHOLDER_TEXT_SYMBOL
}

/// النص المصدر الإنجليزي لـ
/// `IDS_OMNIBOX_SEMANTIC_HISTORY_SCOPE_PLACEHOLDER_TEXT`
/// من `components/resources/omnibox_strings.grdp` حرفيًا؛
/// `GetStringUTF16` يعيد ترجمته بحسب اللغة عند حد الربط.
pub const SEMANTIC_HISTORY_SCOPE_PLACEHOLDER_SOURCE_TEXT: &str =
    "In a few words, describe what you're searching for";

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    struct FakeService {
        url: Option<TemplateUrl>,
        calls: Cell<usize>,
    }

    impl TemplateUrlService for FakeService {
        fn get_template_url_for_keyword(&self, _keyword: &str) -> Option<TemplateUrl> {
            self.calls.set(self.calls.get() + 1);
            self.url
        }
    }

    struct FakeClient {
        enabled: bool,
        calls: Cell<usize>,
    }

    impl AutocompleteProviderClient for FakeClient {
        fn get_brave_history_embeddings_search(&self) -> bool {
            self.calls.set(self.calls.get() + 1);
            self.enabled
        }
    }

    /// لا اختبار أصلي؛ اختبارنا على فروع الأصل وقصر
    /// دائرتها.
    #[test]
    fn semantic_history_scope_branches() {
        let history_service = FakeService {
            url: Some(TemplateUrl {
                starter_pack_id: StarterPackId::History,
            }),
            calls: Cell::new(0),
        };
        let enabled_client = FakeClient {
            enabled: true,
            calls: Cell::new(0),
        };

        // كلمة فارغة أو مؤشر فارغ: لا، بلا قراءة الحدود.
        assert!(!is_semantic_history_scope(
            "",
            Some(&history_service),
            Some(&enabled_client)
        ));
        assert!(!is_semantic_history_scope(
            "@history",
            None,
            Some(&enabled_client)
        ));
        assert!(!is_semantic_history_scope(
            "@history",
            Some(&history_service),
            None
        ));
        assert_eq!(history_service.calls.get(), 0);
        assert_eq!(enabled_client.calls.get(), 0);

        // حزمة تاريخ وبحث مفعّل: نعم.
        assert!(is_semantic_history_scope(
            "@history",
            Some(&history_service),
            Some(&enabled_client)
        ));

        // بحث معطّل: لا.
        let disabled_client = FakeClient {
            enabled: false,
            calls: Cell::new(0),
        };
        assert!(!is_semantic_history_scope(
            "@history",
            Some(&history_service),
            Some(&disabled_client)
        ));

        // حزمة غير التاريخ: لا، وقصر الدائرة لا يقرأ العميل.
        let other_service = FakeService {
            url: Some(TemplateUrl {
                starter_pack_id: StarterPackId::Other("kBookmarks"),
            }),
            calls: Cell::new(0),
        };
        let client = FakeClient {
            enabled: true,
            calls: Cell::new(0),
        };
        assert!(!is_semantic_history_scope(
            "@bookmarks",
            Some(&other_service),
            Some(&client)
        ));
        assert_eq!(client.calls.get(), 0);

        // لا قالب للكلمة: لا.
        let empty_service = FakeService {
            url: None,
            calls: Cell::new(0),
        };
        assert!(!is_semantic_history_scope(
            "@history",
            Some(&empty_service),
            Some(&enabled_client)
        ));

        assert_eq!(
            get_semantic_history_scope_placeholder_symbol(),
            "IDS_OMNIBOX_SEMANTIC_HISTORY_SCOPE_PLACEHOLDER_TEXT"
        );
        assert_eq!(
            SEMANTIC_HISTORY_SCOPE_PLACEHOLDER_SOURCE_TEXT,
            "In a few words, describe what you're searching for"
        );
    }
}
