//! Search — مقابلنا الخاص: محركنا في موضع محرك الأصل
//! بنفس اختيار المحركات والاقتراحات وقواعد الخاص/Tor،
//! وخدمة نتائج على وجهتنا عند تهيئتها (مزود مرخص خلفها
//! قرار عبد الله وميزانيته). محليًا: فهرس مقلوب حقيقي
//! فوق وثائق يزودها المنادي واقتراحات من سجل المستخدم
//! فقط — لا استعلام يغادر بلا وجهة وموافقة. واصف
//! DuckDuckGo من كريت search الحالي كخيار مستخدم.

use crate::{bounded_text, valid_web_url, Endpoint, Gate, ServiceConfig, ServiceId};

/// حدود فهرس/سجل/استعلام محلية.
pub const MAX_INDEX_DOCS: usize = 10_000;
pub const MAX_HISTORY_TERMS: usize = 1_000;
pub const MAX_QUERY_CHARS: usize = 512;
pub const MAX_LOCAL_RESULTS: usize = 50;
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
    /// `search.suggest_enabled`: افتراضيه في الأصل false
    /// (`brave_profile_prefs.cc:247-249` «Disable search
    /// suggestion»)، ولا يصير افتراضيه true إلا بمسار أول
    /// تشغيل لبلد مستهدف (انظر الدالتين أسفل).
    pub suggestions_enabled: bool,
    /// `brave.enable_search_suggestions_by_default` (local
    /// state): مسجل false (`brave_local_state_prefs.cc:223`)
    /// ويُضبط عند أول تشغيل فقط.
    pub enable_search_suggestions_by_default: bool,
    index: BTreeMap<String, Vec<usize>>,
    docs: Vec<(String, String, String)>, // title,url,text
    history_terms: Vec<String>,
    backup_used_today: u32,
    backup_day: i64,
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
            suggestions_enabled: false,
            enable_search_suggestions_by_default: false,
            index: BTreeMap::new(),
            docs: Vec::new(),
            history_terms: Vec::new(),
            backup_used_today: 0,
            backup_day: i64::MIN,
            backup_daily_limit: 20,
        }
    }

    /// `PrepareSearchSuggestionsConfig` حرفيًا
    /// (`search_engine_provider_util.cc:142-154`): عند أول
    /// تشغيل فقط يُضبط علم local state بحسب بلد افتراضي
    /// ضمن القائمة المستهدفة حرفيًا (سطرا 35-37)؛ غير أول
    /// تشغيل لا يمس شيئًا.
    pub fn prepare_search_suggestions_config(&mut self, first_run: bool, country_code: &str) {
        if !first_run {
            return;
        }
        const TARGET_COUNTRIES: [&str; 12] = [
            "AR", "AT", "BR", "CA", "DE", "ES", "FR", "GB", "IN", "IT", "MX", "US",
        ];
        self.enable_search_suggestions_by_default = TARGET_COUNTRIES.contains(&country_code);
    }

    /// `UpdateDefaultSearchSuggestionsPrefs` حرفيًا
    /// (سطور 156-164): إن كان علم local state مفعّلًا صار
    /// افتراضي `search.suggest_enabled` هو true؛ وإلا لا
    /// يُمس. هنا الحقل هو القيمة الفعالة للمستخدم الذي لم
    /// يختر بعد، فالتفعيل يرفعه ولا يطفئ اختيارًا قائمًا.
    pub fn update_default_search_suggestions_prefs(&mut self) {
        if self.enable_search_suggestions_by_default {
            self.suggestions_enabled = true;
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
            && bounded_text(q, MAX_QUERY_CHARS, false)
            && !q.contains("://")
            && !q.contains('@')
            && !q.to_ascii_lowercase().starts_with("www.")
            // أرقام بأي كتابة (عربية مشرقية إلخ) لا ASCII فقط:
            // رقم هاتف/بطاقة لا يغادر كاقتراح بأي صورة.
            && q.chars().filter(|c| c.is_numeric()).count() < 7
    }

    pub fn index_document(&mut self, title: &str, url: &str, text: &str) -> bool {
        if self.docs.len() >= MAX_INDEX_DOCS
            || !valid_web_url(url)
            || !bounded_text(title, 512, false)
            || !bounded_text(text, 65_536, true)
            || self.docs.iter().any(|(_, u, _)| u == url)
        {
            return false;
        }
        let id = self.docs.len();
        for term in tokenize(&format!("{title} {text}")) {
            let entry = self.index.entry(term).or_default();
            if entry.last() != Some(&id) {
                entry.push(id);
            }
        }
        self.docs.push((title.into(), url.into(), text.into()));
        true
    }

    pub fn record_history_term(&mut self, term: &str) {
        // لا يُحفظ أصلًا ما لا يجوز اقتراحه (بريد/رابط/
        // أرقام طويلة): كان يُحفظ ثم يظهر باقتراح جزئي.
        let term = term.trim();
        if !Self::strict_query_ok(term)
            || self
                .history_terms
                .iter()
                .any(|t| t.eq_ignore_ascii_case(term))
        {
            return;
        }
        if self.history_terms.len() >= MAX_HISTORY_TERMS {
            self.history_terms.remove(0);
        }
        self.history_terms.push(term.into());
    }
    pub fn clear_history_terms(&mut self) {
        self.history_terms.clear();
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
        // النافذة الخاصة أشد لا أخف: كان الفحص الصارم
        // يُتخطى فيها فيغادر استعلام حساس لخادمنا. الآن
        // الاستعلام غير الصارم لا يُرسل تلقائيًا أبدًا،
        // وفي الخاصة لا يُرسل أي استعلام لخادمنا أصلًا
        // (المحلي فقط) حتى لا يرتبط بحث خاص بحساب/جلسة.
        if !bounded_text(query.trim(), MAX_QUERY_CHARS, false) || query.trim().is_empty() {
            return SearchOutcome::StrictQueryRejected;
        }
        if !private_window
            && !Self::strict_query_ok(query)
            && self.config.may_call_server(ServiceId::Search)
        {
            return SearchOutcome::StrictQueryRejected;
        }
        if !private_window && self.config.may_call_server(ServiceId::Search) {
            let ep: &Endpoint = self.config.endpoint.as_ref().unwrap();
            return SearchOutcome::RemoteRequest {
                url: ep.url(&format!("search?q={}", url_encode(query))),
            };
        }
        // مصطلحات مكررة في الاستعلام لا تضخّم الدرجة.
        let mut terms = tokenize(query);
        terms.sort();
        terms.dedup();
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
        results.truncate(MAX_LOCAL_RESULTS);
        SearchOutcome::Local(results)
    }

    /// نتائج احتياطية بحد يومي كما شكل الأصل. اليوم
    /// (أيام منذ الحقبة) من المنادي: كان العداد لا يتصفر
    /// أبدًا فالحد «اليومي» يصبح حدًا أبديًا بعد أول يوم.
    pub fn backup_results_allowed(&mut self, today: i64) -> bool {
        if today != self.backup_day {
            self.backup_day = today;
            self.backup_used_today = 0;
        }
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
        // الافتراضي معطّل كما الأصل: لا اقتراح قبل تفعيل.
        assert!(s.suggest("ony").is_empty());
        s.suggestions_enabled = true;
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
        assert!(s.backup_results_allowed(20_000));
        assert!(!s.backup_results_allowed(20_000));
        // يوم جديد يصفّر العداد.
        assert!(s.backup_results_allowed(20_001));
    }
    #[test]
    fn private_window_never_sends_and_sensitive_terms_not_stored() {
        let mut s = SearchService::new();
        s.config = ServiceConfig {
            endpoint: Some(Endpoint::parse("https://search.example.com").unwrap()),
            enabled: true,
            consent: true,
        };
        s.index_document("ONYX", "https://example.com/onyx", "private browser");
        // خاصة: محلي فقط ولو الخادم مهيأ وموافق عليه.
        assert!(matches!(
            s.search("private browser", true),
            SearchOutcome::Local(_)
        ));
        // استعلام حساس لا يُرسل تلقائيًا في العادية أيضًا.
        assert_eq!(
            s.search("user@example.com", false),
            SearchOutcome::StrictQueryRejected
        );
        assert_eq!(
            s.search("٠١٢٣٤٥٦٧٨٩٠", false),
            SearchOutcome::StrictQueryRejected
        );
        // ولا يُحفظ في سجل الاقتراحات أصلًا.
        s.suggestions_enabled = true;
        s.record_history_term("user@example.com");
        s.record_history_term("onyx rust");
        assert!(s.suggest("user").is_empty());
        assert_eq!(s.suggest("ony"), vec!["onyx rust".to_string()]);
        s.clear_history_terms();
        assert!(s.suggest("ony").is_empty());
        // وثيقة برابط سكربت أو مكررة لا تدخل الفهرس.
        assert!(!s.index_document("x", "javascript:alert(1)", "private"));
        assert!(!s.index_document("dup", "https://example.com/onyx", "private"));
    }

    #[test]
    fn team14_suggestions_default_off_first_run_countries() {
        // افتراضي الأصل: معطّلة، وعلم local state معطّل.
        let mut s = SearchService::new();
        assert!(!s.suggestions_enabled);
        assert!(!s.enable_search_suggestions_by_default);
        s.update_default_search_suggestions_prefs();
        assert!(!s.suggestions_enabled);
        // غير أول تشغيل: لا ضبط ولو بلد مستهدف.
        s.prepare_search_suggestions_config(false, "US");
        assert!(!s.enable_search_suggestions_by_default);
        // أول تشغيل بلد غير مستهدف: يبقى معطّلًا.
        s.prepare_search_suggestions_config(true, "EG");
        assert!(!s.enable_search_suggestions_by_default);
        s.update_default_search_suggestions_prefs();
        assert!(!s.suggestions_enabled);
        // أول تشغيل بلد مستهدف: العلم ثم الافتراضي true.
        let mut t = SearchService::new();
        t.prepare_search_suggestions_config(true, "DE");
        assert!(t.enable_search_suggestions_by_default);
        assert!(!t.suggestions_enabled, "العلم وحده لا يفعّل قبل التحديث");
        t.update_default_search_suggestions_prefs();
        assert!(t.suggestions_enabled);
    }
}
