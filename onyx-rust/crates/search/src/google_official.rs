//! بحث Google — مساران مشروعان فقط وبشروطهما، وفشل مغلق
//! (قرار فريق 12، `docs/TEAM12-GOOGLE-AR.md`).
//!
//! 1. **تنقّل باختيار المستخدم**: محرك بحث في قائمة
//!    المحركات كما في Brave الأصلي (`brave_google` يعدّل
//!    محرك Chromium بالكلمة `:g` فقط، والافتراضي Brave
//!    Search لا Google). اختيار المستخدم له افتراضيًا أو
//!    استعماله بالكلمة يفتح صفحة Google Search نفسها في
//!    تبويب — تصفح عادي بطلب المستخدم، لا API ولا كشط
//!    نتائج ولا قراءة SERP برمجيًا. لا رابط اقتراحات
//!    (suggestions) إطلاقًا: نقطة الاقتراحات غير موثقة
//!    كواجهة عامة، فتبقى `None` فشلًا مغلقًا حتى لا
//!    تتسرب كل ضغطة مفتاح قبل أن يقرر المستخدم البحث.
//! 2. **برمجيًا**: Custom Search JSON API الرسمي فقط، وهو
//!    مغلق لعملاء جدد ويتوقف 2027-01-01 بحسب Google؛
//!    لذا لا يُفعَّل إلا بإقرار صريح أن المستخدم عميل
//!    حالي، وبمفتاحه ومعرّف محركه (cx) وموافقته وسقف
//!    يومي. البدائل الرسمية (Agent/Vertex AI Search لبيانات
//!    يملكها العميل، وGrounding with Google Search داخل
//!    Gemini) لا تعيد قائمة نتائج بحث ويب عامة، فلا تُقدَّم
//!    هنا كمحرك بحث متصفح — اختيارها يفشل مغلقًا بسبب
//!    صريح بدل محاكاة نتائج.
//!
//! ممنوع ولا يُبنى له مسار: كشط google.com/search أو
//! محاكاة متصفح لاستخراج النتائج، ونقاط اقتراحات/إكمال
//! غير موثقة، ومفاتيح مدمجة أو مفاتيح Brave/Chromium،
//! ووسطاء SERP الذين يكشطون Google. هذا الملف لا يرسل
//! شيئًا: بناء روابط/طلبات فقط، والتنفيذ عبر ناقل محقون
//! بعد كل البوابات، والاختبارات بعدّاد وهمي بلا شبكة.

use std::fmt;

/// قالب تنقّل Google Search كما يستعمله المستخدم يدويًا.
pub const GOOGLE_SEARCH_NAVIGATION_TEMPLATE: &str = "https://www.google.com/search?q=%s";
/// كلمة المحرك كما في `brave_google` بالأصل.
pub const GOOGLE_SEARCH_KEYWORD: &str = ":g";
/// الوجهة الرسمية الوحيدة لـCustom Search JSON API.
pub const GOOGLE_CUSTOM_SEARCH_ENDPOINT: &str =
    "https://customsearch.googleapis.com/customsearch/v1";
/// استعلامات مجانية يوميًا لعملاء Custom Search الحاليين.
pub const CUSTOM_SEARCH_FREE_QUERIES_PER_DAY: u64 = 100;
/// سعر ما فوق المجاني: 5$ لكل 1000 استعلام.
pub const CUSTOM_SEARCH_USD_PER_1000_QUERIES: u64 = 5;
/// سقف يومي مطلق حتى مع الفوترة.
pub const CUSTOM_SEARCH_MAX_QUERIES_PER_DAY: u64 = 10_000;
/// نتائج كل طلب: 1..=10، ومجموع start+num لا يتجاوز 100.
pub const CUSTOM_SEARCH_MAX_RESULTS_PER_REQUEST: u32 = 10;
pub const CUSTOM_SEARCH_MAX_RESULTS_PER_QUERY: u32 = 100;
/// تاريخ إيقاف Custom Search JSON API المعلن رسميًا.
pub const CUSTOM_SEARCH_DISCONTINUATION_DATE: &str = "2027-01-01";

/// إفصاح قبل جعل Google افتراضيًا أو تفعيل أي مسار برمجي.
pub const CONSENT_DISCLOSURE_AR: &str = "بحث Google ليس الافتراضي. إن اخترته بنفسك افتراضيًا أو استعملت كلمته :g تُرسل كلمات بحثك وعنوان IP إلى Google وتخضع لسياساتها، وقد تُخصَّص النتائج إن كنت مسجلًا دخولك. لا نرسل اقتراحات أثناء الكتابة ولا نكشط النتائج. أما البحث البرمجي عبر Custom Search JSON API فمغلق لعملاء جدد ويتوقف في 2027-01-01، ولا يعمل إلا إن كنت عميلًا حاليًا وبمفتاحك ومعرّف محركك وموافقتك (100 استعلام مجانًا يوميًا ثم 5 دولارات لكل 1000 حتى 10000 يوميًا).";

/// اختيار محرك البحث الافتراضي. الافتراضي ليس Google،
/// كما في Brave (Brave Search افتراضيًا وGoogle خيار).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum DefaultSearchChoice {
    #[default]
    OnyxOrBraveSearch,
    /// اختاره المستخدم صراحة من الإعدادات.
    GoogleByExplicitUserChoice,
    /// بدائل Google الرسمية الأخرى ليست محرك نتائج ويب
    /// عامًا للمتصفح (بيانات العميل أو إجابة Gemini).
    GoogleAgentOrGroundingNotAResultsEngine,
}

/// أسباب المنع — فشل مغلق بلا إرسال وبلا بديل صامت.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SearchBlocked {
    GoogleNotChosenByUser,
    NotAResultsApi,
    EmptyQuery,
    NoExplicitConsent,
    NotAttestedExistingCustomSearchCustomer,
    MissingApiKey,
    MissingSearchEngineId,
    InvalidResultWindow,
    DailyBudgetExceeded,
}

fn percent_encode(s: &str, out: &mut String) {
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
}

/// رابط تنقّل لبحث Google، فقط إن اختار المستخدم Google
/// افتراضيًا صراحة أو استعمل كلمته `:g` لهذا البحث بعينه
/// (`used_keyword`). غير ذلك منع، ولا اقتراحات أبدًا.
pub fn google_navigation_url(
    choice: DefaultSearchChoice,
    used_keyword: bool,
    query: &str,
) -> Result<String, SearchBlocked> {
    match choice {
        DefaultSearchChoice::GoogleAgentOrGroundingNotAResultsEngine => {
            return Err(SearchBlocked::NotAResultsApi)
        }
        DefaultSearchChoice::OnyxOrBraveSearch if !used_keyword => {
            return Err(SearchBlocked::GoogleNotChosenByUser)
        }
        _ => {}
    }
    if query.trim().is_empty() {
        return Err(SearchBlocked::EmptyQuery);
    }
    let mut url = String::from("https://www.google.com/search?q=");
    percent_encode(query, &mut url);
    Ok(url)
}

/// رابط الاقتراحات: لا يوجد. ثابت صريح حتى لا يضيف حد
/// الربط نقطة إكمال غير موثقة سهوًا.
pub const GOOGLE_SUGGESTIONS_URL: Option<&str> = None;

/// مفتاح/معرّف يجلبه المستخدم؛ لا يُطبع المفتاح أبدًا.
#[derive(Clone, PartialEq, Eq)]
pub struct SearchApiKey(String);

impl SearchApiKey {
    pub fn new(raw: impl Into<String>) -> Option<Self> {
        let raw = raw.into();
        let t = raw.trim();
        if t.is_empty()
            || t.len() != raw.len()
            || t.chars()
                .any(|c| c.is_whitespace() || c == '"' || c == '\'')
        {
            return None;
        }
        Some(Self(t.to_owned()))
    }
    /// للناقل عند حد الربط فقط لوضع الترويسة؛ لا تُسجَّل ولا تُعرض.
    pub fn header_value(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for SearchApiKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SearchApiKey(<redacted>)")
    }
}

/// إعداد Custom Search JSON API الرسمي. كل شيء مغلق
/// افتراضيًا، والسقف الافتراضي = المجاني فقط.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GoogleCustomSearchConfig {
    pub explicit_consent: bool,
    /// إقرار أن المستخدم عميل حالي قبل إغلاق الباب؛
    /// بلا هذا لا يُبنى طلب لخدمة لا تقبل جددًا.
    pub attested_existing_customer: bool,
    pub api_key: Option<SearchApiKey>,
    /// معرّف Programmable Search Engine الخاص بالمستخدم.
    pub search_engine_id_cx: Option<String>,
    pub daily_query_budget: u64,
    pub queries_used_today: u64,
}

impl Default for GoogleCustomSearchConfig {
    fn default() -> Self {
        Self {
            explicit_consent: false,
            attested_existing_customer: false,
            api_key: None,
            search_engine_id_cx: None,
            daily_query_budget: CUSTOM_SEARCH_FREE_QUERIES_PER_DAY,
            queries_used_today: 0,
        }
    }
}

/// طلب مُعدّ ولم يُرسل؛ المفتاح في ترويسة لا في الرابط.
#[derive(Clone, PartialEq, Eq)]
pub struct PreparedCustomSearchRequest {
    pub method: &'static str,
    pub url: String,
    pub api_key_header: SearchApiKey,
}

impl fmt::Debug for PreparedCustomSearchRequest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PreparedCustomSearchRequest")
            .field("method", &self.method)
            .field("url_len", &self.url.len())
            .field("api_key_header", &self.api_key_header)
            .finish()
    }
}

/// هل الوجهة هي الرسمية الوحيدة للبحث البرمجي؟
pub fn is_official_custom_search_endpoint(url: &str) -> bool {
    url == GOOGLE_CUSTOM_SEARCH_ENDPOINT
}

/// تكلفة يوم بالسنتات فوق المجاني، تقريبًا لأعلى.
pub const fn estimated_daily_cost_cents(queries: u64) -> u64 {
    let billable = queries.saturating_sub(CUSTOM_SEARCH_FREE_QUERIES_PER_DAY);
    (billable * (CUSTOM_SEARCH_USD_PER_1000_QUERIES * 100)).div_ceil(1000)
}

impl GoogleCustomSearchConfig {
    /// بناء طلب رسمي أو منع مغلق. `num` في 1..=10 و
    /// `start` يبدأ من 1 و`start + num - 1 <= 100`.
    pub fn prepare(
        &self,
        query: &str,
        num: u32,
        start: u32,
    ) -> Result<PreparedCustomSearchRequest, SearchBlocked> {
        if !self.explicit_consent {
            return Err(SearchBlocked::NoExplicitConsent);
        }
        if !self.attested_existing_customer {
            return Err(SearchBlocked::NotAttestedExistingCustomSearchCustomer);
        }
        let Some(api_key) = &self.api_key else {
            return Err(SearchBlocked::MissingApiKey);
        };
        let Some(cx) = self
            .search_engine_id_cx
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty() && !s.chars().any(char::is_whitespace))
        else {
            return Err(SearchBlocked::MissingSearchEngineId);
        };
        if query.trim().is_empty() {
            return Err(SearchBlocked::EmptyQuery);
        }
        if num == 0
            || num > CUSTOM_SEARCH_MAX_RESULTS_PER_REQUEST
            || start == 0
            || start + num - 1 > CUSTOM_SEARCH_MAX_RESULTS_PER_QUERY
        {
            return Err(SearchBlocked::InvalidResultWindow);
        }
        let budget = self
            .daily_query_budget
            .min(CUSTOM_SEARCH_MAX_QUERIES_PER_DAY);
        if self.queries_used_today.saturating_add(1) > budget {
            return Err(SearchBlocked::DailyBudgetExceeded);
        }
        let mut url = String::from(GOOGLE_CUSTOM_SEARCH_ENDPOINT);
        url.push_str("?cx=");
        percent_encode(cx, &mut url);
        url.push_str("&q=");
        percent_encode(query, &mut url);
        url.push_str(&format!("&num={num}&start={start}"));
        Ok(PreparedCustomSearchRequest {
            method: "GET",
            url,
            api_key_header: api_key.clone(),
        })
    }

    /// تنفيذ عبر ناقل محقون فقط بعد كل البوابات؛ عند
    /// المنع لا يُستدعى الناقل إطلاقًا.
    pub fn execute<T>(
        &self,
        query: &str,
        num: u32,
        start: u32,
        transport: impl FnOnce(&PreparedCustomSearchRequest) -> T,
    ) -> Result<T, SearchBlocked> {
        let prepared = self.prepare(query, num, start)?;
        Ok(transport(&prepared))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    fn ready() -> GoogleCustomSearchConfig {
        GoogleCustomSearchConfig {
            explicit_consent: true,
            attested_existing_customer: true,
            api_key: SearchApiKey::new("user-own-test-key"),
            search_engine_id_cx: Some("user-cx-id".into()),
            ..Default::default()
        }
    }

    #[test]
    fn google_is_not_default_and_no_suggestions() {
        assert_eq!(
            DefaultSearchChoice::default(),
            DefaultSearchChoice::OnyxOrBraveSearch
        );
        assert_eq!(GOOGLE_SUGGESTIONS_URL, None);
        assert_eq!(
            google_navigation_url(DefaultSearchChoice::default(), false, "rust"),
            Err(SearchBlocked::GoogleNotChosenByUser)
        );
    }

    #[test]
    fn navigation_only_by_choice_or_keyword_and_encoded() {
        let by_keyword =
            google_navigation_url(DefaultSearchChoice::default(), true, "a b&c=د").unwrap();
        assert!(by_keyword.starts_with("https://www.google.com/search?q=a%20b%26c%3D"));
        let by_choice = google_navigation_url(
            DefaultSearchChoice::GoogleByExplicitUserChoice,
            false,
            "rust",
        )
        .unwrap();
        assert_eq!(by_choice, "https://www.google.com/search?q=rust");
        assert_eq!(
            google_navigation_url(
                DefaultSearchChoice::GoogleAgentOrGroundingNotAResultsEngine,
                true,
                "rust"
            ),
            Err(SearchBlocked::NotAResultsApi)
        );
        assert_eq!(
            google_navigation_url(DefaultSearchChoice::GoogleByExplicitUserChoice, false, " "),
            Err(SearchBlocked::EmptyQuery)
        );
    }

    #[test]
    fn custom_search_every_gate_blocks_without_transport() {
        let cases: Vec<(GoogleCustomSearchConfig, SearchBlocked)> = vec![
            (
                GoogleCustomSearchConfig::default(),
                SearchBlocked::NoExplicitConsent,
            ),
            (
                GoogleCustomSearchConfig {
                    attested_existing_customer: false,
                    ..ready()
                },
                SearchBlocked::NotAttestedExistingCustomSearchCustomer,
            ),
            (
                GoogleCustomSearchConfig {
                    api_key: None,
                    ..ready()
                },
                SearchBlocked::MissingApiKey,
            ),
            (
                GoogleCustomSearchConfig {
                    search_engine_id_cx: None,
                    ..ready()
                },
                SearchBlocked::MissingSearchEngineId,
            ),
            (
                GoogleCustomSearchConfig {
                    queries_used_today: CUSTOM_SEARCH_FREE_QUERIES_PER_DAY,
                    ..ready()
                },
                SearchBlocked::DailyBudgetExceeded,
            ),
        ];
        for (cfg, want) in cases {
            let calls = Cell::new(0);
            assert_eq!(
                cfg.execute("rust", 10, 1, |_| calls.set(calls.get() + 1)),
                Err(want)
            );
            assert_eq!(calls.get(), 0, "transport called despite {want:?}");
        }
    }

    #[test]
    fn custom_search_window_and_prepared_request() {
        let cfg = ready();
        assert_eq!(
            cfg.prepare("rust", 0, 1),
            Err(SearchBlocked::InvalidResultWindow)
        );
        assert_eq!(
            cfg.prepare("rust", 11, 1),
            Err(SearchBlocked::InvalidResultWindow)
        );
        assert_eq!(
            cfg.prepare("rust", 10, 92),
            Err(SearchBlocked::InvalidResultWindow)
        );
        let calls = Cell::new(0);
        let req = cfg
            .execute("a b", 10, 91, |r| {
                calls.set(calls.get() + 1);
                r.clone()
            })
            .unwrap();
        assert_eq!(calls.get(), 1);
        assert!(req.url.starts_with(GOOGLE_CUSTOM_SEARCH_ENDPOINT));
        assert!(req.url.contains("cx=user-cx-id&q=a%20b&num=10&start=91"));
        assert!(!req.url.contains("key="));
        assert!(!req.url.contains("user-own-test-key"));
        assert_eq!(req.api_key_header.header_value(), "user-own-test-key");
        assert!(!format!("{req:?}").contains("user-own-test-key"));
    }

    #[test]
    fn unofficial_search_endpoints_rejected_and_cost_math() {
        for bad in [
            "https://www.google.com/search?q=x",
            "https://suggestqueries.google.com/complete/search?q=x",
            "https://www.googleapis.com/customsearch/v1?key=x",
        ] {
            assert!(!is_official_custom_search_endpoint(bad), "{bad}");
        }
        assert!(is_official_custom_search_endpoint(
            GOOGLE_CUSTOM_SEARCH_ENDPOINT
        ));
        assert_eq!(estimated_daily_cost_cents(100), 0);
        assert_eq!(estimated_daily_cost_cents(1100), 500);
        assert_eq!(CUSTOM_SEARCH_DISCONTINUATION_DATE, "2027-01-01");
    }
}
