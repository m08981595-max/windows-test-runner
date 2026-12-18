// Copyright (c) 2026 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! أدوات مصنّف SERP — ترجمة حرفية إلى Rust من brave-core
//! (MPL 2.0)، commit `94b90e57081f23ad4fed2e803cd5f06a5708a85b`
//! (1.104.1)، الملفان:
//! - `components/serp_metrics/serp_classifier_utils.h:13-25`
//! - `components/serp_metrics/serp_classifier_utils.cc:14-61`
//!
//! `GURL` و`net::GetValueForKeyInQuery` و`SearchEngineType` حدود
//! Chromium في `bounds` (عيبا SERP-03/SERP-04). لا إيقاف فوري
//! في هذا الملف: لا CHECK/NOTREACHED/DCHECK في أصله.

use crate::bounds::{get_value_for_key_in_query, GUrl, SearchEngineType};

/// `kAllowedSearchEngines` (`serp_classifier_utils.cc:18-22`)
/// بنفس الترتيب: Bing, Google, Yahoo, DuckDuckGo, Qwant, Ecosia,
/// Brave, Startpage. في الأصل `base::MakeFixedFlatSet` مرتبة
/// بقيم enum الرقمية؛ العضوية وحدها هي المستعملة.
const K_ALLOWED_SEARCH_ENGINES: [SearchEngineType; 8] = [
    SearchEngineType::Bing,
    SearchEngineType::Google,
    SearchEngineType::Yahoo,
    SearchEngineType::Duckduckgo,
    SearchEngineType::Qwant,
    SearchEngineType::Ecosia,
    SearchEngineType::Brave,
    SearchEngineType::Startpage,
];

// Google URL query parameter names that select a search vertical.
// Known `tbm` verticals: isch (images), nws (news), vid (video),
// shop (shopping), bks (books).
// Known `udm` verticals: 2 (images), 7 (video), 12 (news),
// 18 (forums), 28 (shopping), 39 (short videos).
/// `kTbmParam` (`serp_classifier_utils.cc:29`).
const K_TBM_PARAM: &str = "tbm";
/// `kUdmParam` (`serp_classifier_utils.cc:30`).
const K_UDM_PARAM: &str = "udm";

// `udm` values that represent a plain web search. `udm=0` is the
// implicit default; `udm=14` is the Web tab without AI Overviews;
// `udm=web` is a string alias Google uses for the Web tab.
/// `kUdmAllResults` (`serp_classifier_utils.cc:35`).
const K_UDM_ALL_RESULTS: &str = "0";
/// `kUdmWebNoAiOverview` (`serp_classifier_utils.cc:36`).
const K_UDM_WEB_NO_AI_OVERVIEW: &str = "14";
/// `kUdmWebString` (`serp_classifier_utils.cc:37`).
const K_UDM_WEB_STRING: &str = "web";

/// `IsAllowedSearchEngine(SearchEngineType type)`
/// (`serp_classifier_utils.h:15-16`, `.cc:41-43`): Returns `true` if
/// the search engine type is allowed to be classified.
pub fn is_allowed_search_engine(engine_type: SearchEngineType) -> bool {
    K_ALLOWED_SEARCH_ENGINES.contains(&engine_type)
}

/// `IsGoogleWebSearch(const GURL& url)`
/// (`serp_classifier_utils.h:18-23`, `.cc:45-59`): Returns `true` if
/// `url` is a Google web search. Returns `false` if `tbm` is
/// present (a vertical search such as images, news, or video) or
/// `udm` is present with a value other than `0`, `14`, or `"web"`
/// (e.g., `28` for shopping or `39` for short videos). `udm=0`,
/// `udm=14` (web without AI Overviews), and `udm=web` all
/// represent a plain web search.
pub fn is_google_web_search(url: &GUrl) -> bool {
    if get_value_for_key_in_query(url, K_TBM_PARAM).is_some() {
        // Any `tbm` value routes to a vertical search (images,
        // news, video, etc.).
        return false;
    }
    if let Some(value) = get_value_for_key_in_query(url, K_UDM_PARAM) {
        if value != K_UDM_ALL_RESULTS
            && value != K_UDM_WEB_NO_AI_OVERVIEW
            && value != K_UDM_WEB_STRING
        {
            // Any other `udm` value routes to a vertical search
            // (images, video, shopping, etc.).
            return false;
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    // اختبارات الأصل في `serp_classifier_utils_unittest.cc`
    // منعكسة بنفس البيانات والترتيب (16 اختبارًا).

    #[test]
    fn is_allowed_search_engine_test() {
        // `SerpClassifierUtilsTest.IsAllowedSearchEngine`
        // (`serp_classifier_utils_unittest.cc:15-29`): الحلقة في
        // الأصل من 0 إلى `SEARCH_ENGINE_MAX` شاملًا، والمقارنة
        // بمجموعة الثمانية. القيم الرقمية للمسماة عند حد الربط
        // (عيب SERP-03) فتنعكس الحلقة على الأرقام 0..=101 كما هي
        // (100 و101 محسومان من chromium_src) مع فحص المسماة
        // الثمانية صراحة بنفس ترتيب الأصل.
        let expected = [
            SearchEngineType::Bing,
            SearchEngineType::Google,
            SearchEngineType::Yahoo,
            SearchEngineType::Duckduckgo,
            SearchEngineType::Qwant,
            SearchEngineType::Ecosia,
            SearchEngineType::Brave,
            SearchEngineType::Startpage,
        ];
        for engine_type in expected {
            assert!(is_allowed_search_engine(engine_type));
        }
        for value in 0..=SearchEngineType::MAX_VALUE {
            let engine_type = SearchEngineType::from_chromium_value(value);
            assert_eq!(
                is_allowed_search_engine(engine_type),
                expected.contains(&engine_type)
            );
        }
    }

    // Web searches (no vertical params).
    #[test]
    fn is_google_web_search_with_no_special_params() {
        assert!(is_google_web_search(&GUrl::new(
            "https://www.google.com/search?q=foo"
        )));
    }

    #[test]
    fn is_google_web_search_with_udm_zero() {
        assert!(is_google_web_search(&GUrl::new(
            "https://www.google.com/search?q=foo&udm=0"
        )));
    }

    #[test]
    fn is_google_web_search_with_udm_web_string() {
        assert!(is_google_web_search(&GUrl::new(
            "https://www.google.com/search?q=foo&udm=web"
        )));
    }

    #[test]
    fn is_not_google_web_search_with_udm_shopping() {
        assert!(!is_google_web_search(&GUrl::new(
            "https://www.google.com/search?q=foo&udm=28"
        )));
    }

    // Vertical searches via tbm.
    #[test]
    fn is_not_google_web_search_with_tbm_images() {
        assert!(!is_google_web_search(&GUrl::new(
            "https://www.google.com/search?q=foo&tbm=isch"
        )));
    }

    #[test]
    fn is_not_google_web_search_with_tbm_news() {
        assert!(!is_google_web_search(&GUrl::new(
            "https://www.google.com/search?q=foo&tbm=nws"
        )));
    }

    #[test]
    fn is_not_google_web_search_with_tbm_video() {
        assert!(!is_google_web_search(&GUrl::new(
            "https://www.google.com/search?q=foo&tbm=vid"
        )));
    }

    #[test]
    fn is_not_google_web_search_with_tbm_shopping() {
        assert!(!is_google_web_search(&GUrl::new(
            "https://www.google.com/search?q=foo&tbm=shop"
        )));
    }

    #[test]
    fn is_not_google_web_search_with_tbm_books() {
        assert!(!is_google_web_search(&GUrl::new(
            "https://www.google.com/search?q=foo&tbm=bks"
        )));
    }

    // Vertical searches via udm.
    #[test]
    fn is_not_google_web_search_with_udm_images() {
        assert!(!is_google_web_search(&GUrl::new(
            "https://www.google.com/search?q=foo&udm=2"
        )));
    }

    #[test]
    fn is_not_google_web_search_with_udm_video() {
        assert!(!is_google_web_search(&GUrl::new(
            "https://www.google.com/search?q=foo&udm=7"
        )));
    }

    #[test]
    fn is_google_web_search_with_udm_fourteen() {
        assert!(is_google_web_search(&GUrl::new(
            "https://www.google.com/search?q=foo&udm=14"
        )));
    }

    #[test]
    fn is_not_google_web_search_with_udm_discussions() {
        assert!(!is_google_web_search(&GUrl::new(
            "https://www.google.com/search?q=foo&udm=18"
        )));
    }

    #[test]
    fn is_not_google_web_search_with_udm_short_videos() {
        assert!(!is_google_web_search(&GUrl::new(
            "https://www.google.com/search?q=foo&udm=39"
        )));
    }

    #[test]
    fn is_not_google_web_search_with_tbm_and_udm() {
        assert!(!is_google_web_search(&GUrl::new(
            "https://www.google.com/search?q=foo&tbm=vid&udm=14"
        )));
    }
}
