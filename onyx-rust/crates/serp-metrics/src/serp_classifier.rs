// Copyright (c) 2026 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! مصنّف SERP — ترجمة حرفية إلى Rust من brave-core (MPL 2.0)،
//! commit `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفان:
//! - `components/serp_metrics/serp_classifier.h:18-27`
//! - `components/serp_metrics/serp_classifier.cc:21-164`
//!
//! SERP classifier determines whether a URL is a search engine
//! results page and, if so, identifies the corresponding search
//! engine.
//!
//! قرارات المصنّف وفروعها وترتيب بحثها مترجمة حرفيًا. ما عند حد
//! الربط (`bounds::ClassifierEnvironment`/`TemplateUrl`، عيب
//! SERP-02): بيانات المحركات المعبأة مسبقًا
//! (`regional_capabilities::GetAllPrepopulatedEngines` و
//! `kBraveEngines`)، بيانات Ask Brave Search starter pack، وبناء
//! `TemplateURL` ومطابقته (`IsSearchURL`/`KeepSearchTermsInURL`/
//! `GetEngineType`) — كلها خارج المكوّن في Chromium/Brave
//! search_engines. لا إيقاف فوري في هذا الملف.

use crate::bounds::{
    ClassifierEnvironment, GUrl, PrepopulatedEngine, SearchEngineType, StarterPackId, TemplateUrl,
    TemplateUrlData,
};
use crate::serp_classifier_utils::is_allowed_search_engine;

/// `kStartpageUrlHost` (`serp_classifier.cc:25`).
const K_STARTPAGE_URL_HOST: &str = "www.startpage.com";
/// `kStartpageUrlPath` (`serp_classifier.cc:26`).
const K_STARTPAGE_URL_PATH: &str = "/sp/search";

/// `MaybeGetTemplateURLIfSearchUrl` (`serp_classifier.cc:31-51`):
/// Returns a `TemplateURL` built from `template_url_data` if `url`
/// matches its search URL. If `allow_startpage_fallback` is true,
/// also returns the built `TemplateURL` when `url` matches
/// Startpage's path-based SERP URL.
fn maybe_get_template_url_if_search_url(
    environment: &dyn ClassifierEnvironment,
    template_url_data: &TemplateUrlData,
    url: &GUrl,
    allow_startpage_fallback: bool,
) -> Option<Box<dyn TemplateUrl>> {
    let template_url = environment.build_template_url(template_url_data);

    if template_url.is_search_url(url) {
        return Some(template_url);
    }

    if allow_startpage_fallback
        && url.host() == K_STARTPAGE_URL_HOST
        && url.path() == K_STARTPAGE_URL_PATH
    {
        // Startpage uses a path-based SERP URL. Chromium still
        // checks the legacy query-based format and does not support
        // the new one. Even if we update the search URL,
        // `TemplateURL::IsSearchURL` still fails because it
        // requires non-empty search terms.
        return Some(template_url);
    }

    None
}

/// `MaybeGetTemplateURLForPrepopulatedEngine`
/// (`serp_classifier.cc:55-66`): Returns a `TemplateURL` if `url`
/// matches the search engine results page for
/// `prepopulated_engine`.
fn maybe_get_template_url_for_prepopulated_engine(
    environment: &dyn ClassifierEnvironment,
    prepopulated_engine: &PrepopulatedEngine,
    url: &GUrl,
) -> Option<Box<dyn TemplateUrl>> {
    if !is_allowed_search_engine(prepopulated_engine.engine_type) {
        return None;
    }

    maybe_get_template_url_if_search_url(
        environment,
        &prepopulated_engine.template_url_data,
        url,
        // allow_startpage_fallback
        prepopulated_engine.engine_type == SearchEngineType::Startpage,
    )
}

/// `MaybeGetTemplateURLForAskBraveSearch`
/// (`serp_classifier.cc:72-78`): Returns a `TemplateURL` if `url`
/// matches the Ask Brave Search starter pack. Unlike
/// `MaybeGetTemplateURLForPrepopulatedEngine`, this is not gated
/// by `IsAllowedSearchEngine` because
/// `SEARCH_ENGINE_STARTER_PACK_ASK_BRAVE_SEARCH` is not a
/// prepopulated engine type and is always classified as Brave
/// Search.
fn maybe_get_template_url_for_ask_brave_search(
    environment: &dyn ClassifierEnvironment,
    url: &GUrl,
) -> Option<Box<dyn TemplateUrl>> {
    maybe_get_template_url_if_search_url(
        environment,
        &environment.ask_brave_search_data(),
        url,
        // allow_startpage_fallback
        false,
    )
}

/// `MaybeGetTemplateUrl` (`serp_classifier.cc:83-106`): Returns a
/// `TemplateURL` if `url` matches the search engine results page
/// for any prepopulated engine in the allow list, or the Ask
/// Brave Search starter pack. ترتيب البحث كما في الأصل:
/// محركات المناطق، ثم `kBraveEngines`، ثم Ask Brave Search.
fn maybe_get_template_url(
    environment: &dyn ClassifierEnvironment,
    url: &GUrl,
) -> Option<Box<dyn TemplateUrl>> {
    for prepopulated_engine in environment.all_prepopulated_engines() {
        if let Some(search_engine) =
            maybe_get_template_url_for_prepopulated_engine(environment, &prepopulated_engine, url)
        {
            return Some(search_engine);
        }
    }

    for prepopulated_engine in environment.brave_engines() {
        if let Some(search_engine) =
            maybe_get_template_url_for_prepopulated_engine(environment, &prepopulated_engine, url)
        {
            return Some(search_engine);
        }
    }

    if let Some(search_engine) = maybe_get_template_url_for_ask_brave_search(environment, url) {
        return Some(search_engine);
    }

    None
}

/// `NormalizeUrl` (`serp_classifier.cc:111-133`): Normalizes a
/// SERP URL so equivalent search queries produce the same URL for
/// comparison. Strips ports, removes non-search parameters, and
/// canonicalizes the search terms.
fn normalize_url(environment: &dyn ClassifierEnvironment, url: &GUrl) -> GUrl {
    if !url.is_valid() {
        return url.clone();
    }

    // Strip the port. Search engine template search URLs never
    // include explicit ports, and test servers use random ones.
    // Google tests handle this via
    // `switches::kIgnoreGooglePortNumbers`, but that switch is
    // Google-specific and does not apply to other hosts.
    let mut normalized_url = url.clear_port();

    if let Some(template_url) = maybe_get_template_url(environment, &normalized_url) {
        // KeepSearchTermsInURL(normalized_url, SearchTermsData(),
        // keep_search_intent_params=false,
        // normalize_search_terms=true, &normalized_url, nullptr)
        normalized_url = template_url.keep_search_terms_in_url(&normalized_url);
    }

    normalized_url
}

/// `IsSameSearchQuery(const GURL& lhs, const GURL& rhs)`
/// (`serp_classifier.h:21`, `.cc:137-145`): Returns `true` if
/// `lhs` and `rhs` represent the same search results page.
pub fn is_same_search_query(
    environment: &dyn ClassifierEnvironment,
    lhs: &GUrl,
    rhs: &GUrl,
) -> bool {
    if lhs.host() == K_STARTPAGE_URL_HOST || rhs.host() == K_STARTPAGE_URL_HOST {
        // For Startpage, we cannot determine whether two URLs
        // represent the same search results page, so these pages
        // are always classified.
        return false;
    }

    normalize_url(environment, lhs) == normalize_url(environment, rhs)
}

/// `MaybeClassifySearchEngine(const GURL& url)`
/// (`serp_classifier.h:25`, `.cc:147-162`): Returns the
/// corresponding search engine type if `url` is a SERP. Returns
/// `std::nullopt` if `url` is not a SERP.
pub fn maybe_classify_search_engine(
    environment: &dyn ClassifierEnvironment,
    url: &GUrl,
) -> Option<SearchEngineType> {
    let normalized_url = normalize_url(environment, url);
    if let Some(template_url) = maybe_get_template_url(environment, &normalized_url) {
        if template_url.starter_pack_id() == StarterPackId::AskBraveSearch {
            // Ask Brave Search is a starter pack, not a
            // prepopulated engine, so `GetEngineType()` cannot
            // resolve it. It is still genuine use of Brave Search,
            // so it counts toward the same total.
            return Some(SearchEngineType::Brave);
        }

        return Some(template_url.get_engine_type());
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bounds::get_value_for_key_in_query;

    // اختبارات الأصل في `serp_classifier_unittest.cc` منعكسة
    // بنفس الروابط والتوقعات والترتيب (13 اختبارًا). بيئة
    // الاختبار هنا بديل حدّي صغير عن بيانات المحركات المعبأة
    // مسبقًا وقوالبها في Chromium (عيب SERP-02): قوالب
    // host/path/param للمحركات المسموحة الثمانية وAsk Brave
    // Search، ومحرك غير مسموح واحد لاختبار
    // OnlyClassifyAllowedSearchEngines الذي يمر في الأصل على كل
    // محركات المناطق وkBraveEngines الحقيقية.

    struct FakeTemplateUrl {
        host: &'static str,
        path: &'static str,
        param: &'static str,
        engine_type: SearchEngineType,
        starter_pack_id: StarterPackId,
    }

    impl TemplateUrl for FakeTemplateUrl {
        fn is_search_url(&self, url: &GUrl) -> bool {
            url.host() == self.host
                && url.path() == self.path
                && get_value_for_key_in_query(url, self.param)
                    .is_some_and(|terms| !terms.is_empty())
        }

        fn keep_search_terms_in_url(&self, url: &GUrl) -> GUrl {
            match get_value_for_key_in_query(url, self.param) {
                Some(terms) => GUrl::new(&format!(
                    "https://{}{}?{}={}",
                    self.host, self.path, self.param, terms
                )),
                None => url.clone(),
            }
        }

        fn starter_pack_id(&self) -> StarterPackId {
            self.starter_pack_id.clone()
        }

        fn get_engine_type(&self) -> SearchEngineType {
            self.engine_type
        }
    }

    struct FakeEnvironment;

    fn engine(engine_type: SearchEngineType, id: &str) -> PrepopulatedEngine {
        PrepopulatedEngine {
            engine_type,
            template_url_data: TemplateUrlData::new(id),
        }
    }

    impl ClassifierEnvironment for FakeEnvironment {
        fn all_prepopulated_engines(&self) -> Vec<PrepopulatedEngine> {
            vec![
                engine(SearchEngineType::Bing, "bing"),
                engine(SearchEngineType::Google, "google"),
                engine(SearchEngineType::Yahoo, "yahoo"),
                engine(SearchEngineType::Duckduckgo, "duckduckgo"),
                engine(SearchEngineType::Qwant, "qwant"),
                engine(SearchEngineType::Ecosia, "ecosia"),
                engine(SearchEngineType::Brave, "brave"),
                engine(SearchEngineType::Startpage, "startpage"),
                // محرك غير مسموح: رابطه يطابق قالبه لكن نوعه خارج
                // قائمة السماح، كما محركات المناطق غير المسموحة
                // في اختبار الأصل.
                engine(SearchEngineType::Chromium(999), "perplexity"),
            ]
        }

        fn brave_engines(&self) -> Vec<PrepopulatedEngine> {
            vec![engine(SearchEngineType::Brave, "brave")]
        }

        fn ask_brave_search_data(&self) -> TemplateUrlData {
            TemplateUrlData::new("ask_brave_search")
        }

        fn build_template_url(&self, data: &TemplateUrlData) -> Box<dyn TemplateUrl> {
            let (host, path, param, engine_type, starter_pack_id) = match data.opaque.as_str() {
                "bing" => (
                    "www.bing.com",
                    "/search",
                    "q",
                    SearchEngineType::Bing,
                    StarterPackId::None,
                ),
                "google" => (
                    "www.google.com",
                    "/search",
                    "q",
                    SearchEngineType::Google,
                    StarterPackId::None,
                ),
                "yahoo" => (
                    "search.yahoo.com",
                    "/search",
                    "p",
                    SearchEngineType::Yahoo,
                    StarterPackId::None,
                ),
                "duckduckgo" => (
                    "duckduckgo.com",
                    "/",
                    "q",
                    SearchEngineType::Duckduckgo,
                    StarterPackId::None,
                ),
                "qwant" => (
                    "www.qwant.com",
                    "/",
                    "q",
                    SearchEngineType::Qwant,
                    StarterPackId::None,
                ),
                "ecosia" => (
                    "www.ecosia.org",
                    "/search",
                    "q",
                    SearchEngineType::Ecosia,
                    StarterPackId::None,
                ),
                "brave" => (
                    "search.brave.com",
                    "/search",
                    "q",
                    SearchEngineType::Brave,
                    StarterPackId::None,
                ),
                "startpage" => (
                    "www.startpage.com",
                    "/do/search",
                    "query",
                    SearchEngineType::Startpage,
                    StarterPackId::None,
                ),
                "perplexity" => (
                    "www.perplexity.ai",
                    "/search",
                    "q",
                    SearchEngineType::Chromium(999),
                    StarterPackId::None,
                ),
                _ => (
                    "search.brave.com",
                    "/ask",
                    "q",
                    SearchEngineType::StarterPackAskBraveSearch,
                    StarterPackId::AskBraveSearch,
                ),
            };
            Box::new(FakeTemplateUrl {
                host,
                path,
                param,
                engine_type,
                starter_pack_id,
            })
        }
    }

    fn classify(url: &str) -> Option<SearchEngineType> {
        maybe_classify_search_engine(&FakeEnvironment, &GUrl::new(url))
    }

    fn same(lhs: &str, rhs: &str) -> bool {
        is_same_search_query(&FakeEnvironment, &GUrl::new(lhs), &GUrl::new(rhs))
    }

    #[test]
    fn is_same_search_query_test() {
        assert!(same(
            "https://search.brave.com/search?q=foobar",
            "https://search.brave.com/search?q=foobar&t=web"
        ));
    }

    #[test]
    fn is_same_search_query_with_different_param_order() {
        assert!(same(
            "https://search.brave.com/search?q=foobar",
            "https://search.brave.com/search?t=web&q=foobar"
        ));
    }

    #[test]
    fn is_not_same_search_query() {
        assert!(!same(
            "https://search.brave.com/search?q=foo&t=web",
            "https://search.brave.com/search?q=bar&t=web"
        ));
    }

    #[test]
    fn is_not_same_search_query_with_invalid_url() {
        assert!(!same("https://search.brave.com/search?q=foobar", "invalid"));
    }

    #[test]
    fn is_not_same_search_query_with_startpage() {
        assert!(!same(
            "https://www.startpage.com/sp/search",
            "https://www.startpage.com/sp/search"
        ));
        assert!(!same(
            "https://search.brave.com/search?q=foobar",
            "https://www.startpage.com/sp/search"
        ));
    }

    #[test]
    fn only_classify_allowed_search_engines() {
        // `VerifySerpClassifierExpectation` في الأصل يولّد رابط
        // بحث لكل محرك معبأ مسبقًا ويتحقق أن أي تصنيف ناتج
        // مسموح. هنا نفس التحقق على قائمة بيئة الاختبار
        // (الثمانية المسموحة + غير مسموح واحد) بروابط مولدة
        // من قوالبها بـ"test" كما في الأصل.
        let environment = FakeEnvironment;
        let generated_urls = [
            "https://www.bing.com/search?q=test",
            "https://www.google.com/search?q=test",
            "https://search.yahoo.com/search?p=test",
            "https://duckduckgo.com/?q=test",
            "https://www.qwant.com/?q=test",
            "https://www.ecosia.org/search?q=test",
            "https://search.brave.com/search?q=test",
            "https://www.startpage.com/do/search?query=test",
            "https://www.perplexity.ai/search?q=test",
        ];
        for url in generated_urls {
            let url = GUrl::new(url);
            assert!(url.is_valid());
            if let Some(search_engine_type) = maybe_classify_search_engine(&environment, &url) {
                assert!(is_allowed_search_engine(search_engine_type));
            }
        }
    }

    #[test]
    fn classify_startpage_search_engine() {
        // Startpage uses a path-based SERP URL that Chromium's
        // query-based detection does not support.
        assert!(classify("https://www.startpage.com/sp/search").is_some());
    }

    #[test]
    fn classify_ask_brave_search_as_brave_search() {
        let search_engine_type = classify("https://search.brave.com/ask?q=foobar");
        assert_eq!(search_engine_type, Some(SearchEngineType::Brave));
    }

    #[test]
    fn do_not_classify_ask_brave_search_without_search_terms() {
        assert_eq!(classify("https://search.brave.com/ask"), None);
    }

    #[test]
    fn do_not_classify_ask_brave_search_with_wrong_host() {
        assert_eq!(classify("https://foo.com/ask?q=bar"), None);
    }

    #[test]
    fn is_same_search_query_for_ask_brave_search() {
        assert!(same(
            "https://search.brave.com/ask?q=foobar",
            "https://search.brave.com/ask?q=foobar&t=web"
        ));
    }

    #[test]
    fn is_not_same_search_query_for_ask_brave_search() {
        assert!(!same(
            "https://search.brave.com/ask?q=foo",
            "https://search.brave.com/ask?q=bar"
        ));
    }

    #[test]
    fn do_not_classify_non_search_engine() {
        assert_eq!(classify("https://www.perplexity.ai/search/new/foo"), None);
        assert_eq!(classify("https://brave.com/"), None);
        assert_eq!(classify("https://bar.com/baz"), None);
        assert_eq!(classify("https://qux.quux.com/corge"), None);
        assert_eq!(classify("https://startpage.com/grault"), None);
        assert_eq!(classify("https://uk.search.yahoo.com/garply"), None);
        assert_eq!(classify("https://search.yahoo.com/waldo"), None);
    }
}
