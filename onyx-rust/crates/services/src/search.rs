//! Search — مقابلنا الخاص: محركنا في موضع محرك الأصل
//! بنفس اختيار المحركات والاقتراحات وقواعد الخاص/Tor،
//! وخدمة نتائج على وجهتنا عند تهيئتها (مزود مرخص خلفها
//! قرار عبد الله وميزانيته). محليًا: فهرس مقلوب حقيقي
//! فوق وثائق يزودها المنادي واقتراحات من سجل المستخدم
//! فقط — لا استعلام يغادر بلا وجهة وموافقة. واصف
//! DuckDuckGo من كريت search الحالي كخيار مستخدم.

use crate::{Endpoint, Gate, ServiceConfig, ServiceId};
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EngineDescriptor {
    pub name: String,
    pub keyword: String,
    pub search_url_template: String,
    pub suggest_url_template: Option<String>,
    pub is_ours: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchResult {
    pub title: String,
    pub url: String,
    pub snippet: String,
    pub score: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SearchOutcome {
    Local(Vec<SearchResult>),
    RemoteRequest {
        url: String,
    },
    Gated(Gate),
    /// استعلام صارم مرفوض قبل أي إرسال اقتراحات.
    StrictQueryRejected,
}

pub struct SearchService {
    pub config: ServiceConfig,
    pub suggestions_enabled: bool,
    index: BTreeMap<String, Vec<usize>>,
    docs: Vec<(String, String, String)>, // title,url,text
    history_terms: Vec<String>,
    backup_used_today: u32,
    pub backup_daily_limit: u32,
}

impl Default for SearchService {
    fn default() -> Self {
        Self::new()
    }
}

impl SearchService {
    pub fn new() -> Self {
        Self {
            config: ServiceConfig::default(),
            suggestions_enabled: true,
            index: BTreeMap::new(),
            docs: Vec::new(),
            history_terms: Vec::new(),
            backup_used_today: 0,
            backup_daily_limit: 20,
        }
    }

    /// واصف محركنا من وجهتنا المهيأة؛ بلا وجهة لا واصف
    /// مخترع (يبقى خيار الطرف الثالث من الكريت الحالي).
    pub fn our_engine(&self) -> Option<EngineDescriptor> {
        let ep = self.config.endpoint.as_ref()?;
        Some(EngineDescriptor {
            name: "ONYX Search".into(),
            keyword: "onyx".into(),
            search_url_template: ep.url("search?q={searchTerms}"),
            suggest_url_template: Some(ep.url("api/suggest?q={searchTerms}")),
            is_ours: true,
        })
    }

    pub fn third_party_default() -> EngineDescriptor {
        let e = onyx_rust_search::brave_prepopulated_engines::duckduckgo(false);
        EngineDescriptor {
            name: e.name,
            keyword: e.keyword,
            search_url_template: e.search_url.unwrap_or_default(),
            suggest_url_template: e.suggest_url,
            is_ours: false,
        }
    }

    /// فحص استعلام صارم قبل الاقتراحات: لا روابط ولا
    /// بريد ولا أرقام طويلة تغادر كاقتراح.
    pub fn strict_query_ok(query: &str) -> bool {
        let q = query.trim();
        !q.is_empty()
            && !q.contains("://")
            && !q.contains('@')
            && q.chars().filter(|c| c.is_ascii_digit()).count() < 7
    }

    pub fn index_document(&mut self, title: &str, url: &str, text: &str) {
        let id = self.docs.len();
        for term in tokenize(&format!("{title} {text}")) {
            let entry = self.index.entry(term).or_default();
            if entry.last() != Some(&id) {
                entry.push(id);
            }
        }
        self.docs.push((title.into(), url.into(), text.into()));
    }

    pub fn record_history_term(&mut self, term: &str) {
        if !self.history_terms.iter().any(|t| t == term) {
            self.history_terms.push(term.into());
        }
    }

    /// اقتراحات محلية من سجل المستخدم فقط.
    pub fn suggest(&self, prefix: &str) -> Vec<String> {
        if !self.suggestions_enabled || !Self::strict_query_ok(prefix) {
            return Vec::new();
        }
        let p = prefix.to_lowercase();
        self.history_terms
            .iter()
            .filter(|t| t.to_lowercase().starts_with(&p))
            .take(8)
            .cloned()
            .collect()
    }

    /// بحث: وجهة مهيأة وموافق ← طلب لخدمتنا؛ غير ذلك
    /// فهرس محلي؛ وفارغ محلي بلا وجهة = بوابة صريحة.
    pub fn search(&mut self, query: &str, private_window: bool) -> SearchOutcome {
        if !Self::strict_query_ok(query) && !private_window {
            // الاستعلام نفسه يذهب لصفحة نتائج مختارة، لكن
            // الاقتراحات الصارمة مرفوضة؛ هنا نرفض الإرسال
            // التلقائي فقط عند غياب اختيار صريح للمحرك.
            if self.config.may_call_server(ServiceId::Search) {
                return SearchOutcome::StrictQueryRejected;
            }
        }
        if self.config.may_call_server(ServiceId::Search) {
            let ep: &Endpoint = self.config.endpoint.as_ref().unwrap();
            return SearchOutcome::RemoteRequest {
                url: ep.url(&format!("search?q={}", url_encode(query))),
            };
        }
        let terms = tokenize(query);
        let mut scores: BTreeMap<usize, u32> = BTreeMap::new();
        for term in &terms {
            if let Some(ids) = self.index.get(term) {
                for id in ids {
                    *scores.entry(*id).or_default() += 1;
                }
            }
        }
        if scores.is_empty() {
            return SearchOutcome::Gated(self.config.gate(ServiceId::Search));
        }
        let mut results: Vec<SearchResult> = scores
            .into_iter()
            .map(|(id, score)| {
                let (title, url, text) = &self.docs[id];
                SearchResult {
                    title: title.clone(),
                    url: url.clone(),
                    snippet: text.chars().take(160).collect(),
                    score,
                }
            })
            .collect();
        results.sort_by_key(|a| std::cmp::Reverse(a.score));
        SearchOutcome::Local(results)
    }

    /// نتائج احتياطية بحد يومي كما شكل الأصل.
    pub fn backup_results_allowed(&mut self) -> bool {
        if self.backup_used_today >= self.backup_daily_limit {
            return false;
        }
        self.backup_used_today += 1;
        true
    }
}

fn tokenize(text: &str) -> Vec<String> {
    text.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|t| t.chars().count() > 1)
        .map(|t| t.to_string())
        .collect()
}

pub fn url_encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_index_suggest_and_gate() {
        let mut s = SearchService::new();
        s.index_document(
            "ONYX browser",
            "https://example.com/onyx",
            "fast private browser",
        );
        s.index_document("Cooking", "https://example.com/food", "recipes and kitchen");
        match s.search("private browser", false) {
            SearchOutcome::Local(r) => {
                assert_eq!(r[0].title, "ONYX browser");
                assert_eq!(r[0].score, 2);
            }
            other => panic!("{other:?}"),
        }
        assert!(matches!(s.search("zzzqqq", false), SearchOutcome::Gated(_)));
        s.record_history_term("onyx rust");
        assert_eq!(s.suggest("ony"), vec!["onyx rust".to_string()]);
        assert!(s.suggest("user@example.com").is_empty());
        assert!(s.our_engine().is_none());
        assert!(!SearchService::third_party_default().is_ours);
    }

    #[test]
    fn configured_own_engine_and_backup_limit() {
        let mut s = SearchService::new();
        s.config = ServiceConfig {
            endpoint: Some(Endpoint::parse("https://search.example.com").unwrap()),
            enabled: true,
            consent: true,
        };
        let engine = s.our_engine().unwrap();
        assert!(engine.is_ours && engine.search_url_template.contains("search.example.com"));
        match s.search("hello world", false) {
            SearchOutcome::RemoteRequest { url } => {
                assert_eq!(url, "https://search.example.com/search?q=hello+world")
            }
            other => panic!("{other:?}"),
        }
        s.backup_daily_limit = 1;
        assert!(s.backup_results_allowed());
        assert!(!s.backup_results_allowed());
    }
}
