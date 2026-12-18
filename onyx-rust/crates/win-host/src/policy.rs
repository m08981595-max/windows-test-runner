//! قرار اعتراض الطلبات — منطق نقي بلا أي واجهة نظام تشغيل.
//!
//! هذا هو جانب القرار من مسار Shields الشبكي كما تحدده حدود
//! المحرك في `crates/shell/src/engine.rs` (`RequestDecision` /
//! `EngineRequest`): المضيف على ويندوز يترجم حدث
//! `WebResourceRequested` إلى [`RequestInfo`]، يسأل
//! [`BlockPolicy::decide`]، ثم ينفذ القرار (يمضي الطلب، أو ردّ
//! 403 فارغ، أو ردّ 302). لا اعتماد هنا على كريت shell حتى لا
//! يرتبط المضيف بواجهته؛ طبقة الدمج تترجم بين النوعين.
//!
//! قواعد القرار الحالية مقصودة ومحدودة، لا محرك فلاتر كامل:
//! قوائم لاحقات مضيف (حجب/سماح) وأجزاء URL. محرك adblock الحقيقي
//! يحل محل [`BlockPolicy`] خلف نفس توقيع `decide` لاحقًا، بشرط
//! السرعة والتزامن: الطلب محجوب حتى يعود المعالج
//! (docs/ENGINE-SPIKE-WEBVIEW2-AR.md §5.1).

/// نوع المورد كما يراه معالج الاعتراض.
///
/// القيم الرقمية هي `COREWEBVIEW2_WEB_RESOURCE_CONTEXT` من واجهة
/// WebView2؛ التحويل هنا نقي حتى يُختبر بلا ويندوز.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ResourceKind {
    All,
    Document,
    Stylesheet,
    Image,
    Media,
    Font,
    Script,
    XmlHttpRequest,
    Fetch,
    TextTrack,
    EventSource,
    WebSocket,
    Manifest,
    SignedExchange,
    Ping,
    CspViolationReport,
    Other,
    /// قيمة مستقبلية/غير معروفة من runtime أحدث؛ لا تُخفى.
    Unknown(i32),
}

impl ResourceKind {
    /// من قيمة `COREWEBVIEW2_WEB_RESOURCE_CONTEXT` الخام.
    pub fn from_context_value(value: i32) -> Self {
        match value {
            0 => Self::All,
            1 => Self::Document,
            2 => Self::Stylesheet,
            3 => Self::Image,
            4 => Self::Media,
            5 => Self::Font,
            6 => Self::Script,
            7 => Self::XmlHttpRequest,
            8 => Self::Fetch,
            9 => Self::TextTrack,
            10 => Self::EventSource,
            11 => Self::WebSocket,
            12 => Self::Manifest,
            13 => Self::SignedExchange,
            14 => Self::Ping,
            15 => Self::CspViolationReport,
            16 => Self::Other,
            other => Self::Unknown(other),
        }
    }

    /// اسم ثابت للسجلات.
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::All => "all",
            Self::Document => "document",
            Self::Stylesheet => "stylesheet",
            Self::Image => "image",
            Self::Media => "media",
            Self::Font => "font",
            Self::Script => "script",
            Self::XmlHttpRequest => "xml-http-request",
            Self::Fetch => "fetch",
            Self::TextTrack => "text-track",
            Self::EventSource => "event-source",
            Self::WebSocket => "websocket",
            Self::Manifest => "manifest",
            Self::SignedExchange => "signed-exchange",
            Self::Ping => "ping",
            Self::CspViolationReport => "csp-violation-report",
            Self::Other => "other",
            Self::Unknown(_) => "unknown",
        }
    }

    /// طلب مستند (تنقل رئيسي أو إطار فرعي؛ الحدث الأساسي لا
    /// يميز بينهما هنا — انظر قاعدة عدم حجب المستند في `decide`).
    pub fn is_document(&self) -> bool {
        matches!(self, Self::Document)
    }
}

/// طلب شبكي كما يراه معالج الاعتراض (يقابل `EngineRequest` في
/// حدود shell، بلا حقول Shields التي لم تصل المضيف بعد:
/// الطرف الأول ووضع الإعلانات يُضافان عند الدمج لا تخمينًا).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RequestInfo {
    pub url: String,
    pub method: String,
    pub kind: ResourceKind,
}

/// قرار طلب واحد (يقابل `RequestDecision` في حدود shell حرفيًا).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decision {
    /// يمضي الطلب طبيعيًا (لا ردّ من المضيف).
    Continue,
    /// يُحجب الطلب بردّ 403 فارغ من المضيف.
    Block,
    /// يُردّ بـ302 إلى هذا العنوان. [`BlockPolicy`] الحالية لا
    /// تُصدره (لا قواعد إعادة توجيه بعد)؛ المضيف ينفذه حتى لا
    /// يتغير مسار التنفيذ عند وصول قواعد Shields الحقيقية.
    Redirect(String),
}

/// سياسة حجب بسيطة قابلة للاختبار: لاحقات مضيف محجوبة/مسموحة
/// وأجزاء URL محجوبة. التطبيع عند الإدخال: حروف صغيرة، إزالة
/// نقطة بداية/نهاية، تجاهل الفارغ (قاعدة فارغة لا تحجب العالم).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BlockPolicy {
    blocked_host_suffixes: Vec<String>,
    allowed_host_suffixes: Vec<String>,
    blocked_url_substrings: Vec<String>,
}

impl BlockPolicy {
    pub fn new() -> Self {
        Self::default()
    }

    /// لاحقة مضيف محجوبة: `example.com` تحجب `example.com`
    /// و`ads.example.com`، لا `badexample.com`.
    pub fn block_host_suffix(&mut self, suffix: &str) {
        push_normalized(&mut self.blocked_host_suffixes, suffix);
    }

    /// لاحقة مضيف مسموحة دائمًا؛ السماح يغلب الحجب والجزء.
    pub fn allow_host_suffix(&mut self, suffix: &str) {
        push_normalized(&mut self.allowed_host_suffixes, suffix);
    }

    /// جزء URL محجوب بمطابقة حرفية حساسة لحالة الأحرف
    /// (مسار URL حساس للحالة؛ المضيف نفسه يُطابَق باللاحقة).
    pub fn block_url_substring(&mut self, substring: &str) {
        if !substring.is_empty() && !self.blocked_url_substrings.iter().any(|s| s == substring) {
            self.blocked_url_substrings.push(substring.to_string());
        }
    }

    pub fn blocked_host_suffixes(&self) -> &[String] {
        &self.blocked_host_suffixes
    }

    pub fn allowed_host_suffixes(&self) -> &[String] {
        &self.allowed_host_suffixes
    }

    pub fn blocked_url_substrings(&self) -> &[String] {
        &self.blocked_url_substrings
    }

    /// هل توجد أي قاعدة أصلًا؟ (للسجل عند بدء المضيف.)
    pub fn is_empty(&self) -> bool {
        self.blocked_host_suffixes.is_empty()
            && self.allowed_host_suffixes.is_empty()
            && self.blocked_url_substrings.is_empty()
    }

    /// قرار طلب واحد. ترتيب القواعد مقصود وموثق:
    ///
    /// 1. مستند (`Document`) يمضي دائمًا هنا: الحدث الأساسي لا
    ///    يميز التنقل الرئيسي الذي كتبه المستخدم من إطار فرعي،
    ///    وحجب تنقل المستخدم بقاعدة متعقب كسرٌ لا حماية. حجب
    ///    مستندات الإطارات الفرعية يحتاج تمييز إطار موثقًا من
    ///    runtime (عيب مفتوح معلن، لا سلوك مخفي).
    /// 2. مخطط غير شبكي (`data:`/`about:`/`blob:`/`file:`...)
    ///    يمضي: الاعتراض الشبكي للمخططات المدعومة رسميًا
    ///    (file/http/https) وقواعدنا لمضيفات شبكية.
    /// 3. مضيف مسموح باللاحقة يمضي (السماح يغلب كل حجب).
    /// 4. مضيف محجوب باللاحقة يُحجب.
    /// 5. جزء URL محجوب يُحجب.
    /// 6. غير ذلك يمضي.
    pub fn decide(&self, request: &RequestInfo) -> Decision {
        if request.kind.is_document() {
            return Decision::Continue;
        }
        let Some(host) = parse_host(&request.url) else {
            return Decision::Continue;
        };
        if self
            .allowed_host_suffixes
            .iter()
            .any(|suffix| host_matches_suffix(&host, suffix))
        {
            return Decision::Continue;
        }
        if self
            .blocked_host_suffixes
            .iter()
            .any(|suffix| host_matches_suffix(&host, suffix))
        {
            return Decision::Block;
        }
        if self
            .blocked_url_substrings
            .iter()
            .any(|part| request.url.contains(part.as_str()))
        {
            return Decision::Block;
        }
        Decision::Continue
    }
}

fn push_normalized(list: &mut Vec<String>, suffix: &str) {
    let normalized = suffix
        .trim()
        .trim_start_matches('.')
        .trim_end_matches('.')
        .to_ascii_lowercase();
    if !normalized.is_empty() && !list.contains(&normalized) {
        list.push(normalized);
    }
}

/// مطابقة لاحقة مضيف على حدّ نقطة فقط.
fn host_matches_suffix(host: &str, suffix: &str) -> bool {
    host == suffix
        || (host.len() > suffix.len()
            && host.ends_with(suffix)
            && host.as_bytes()[host.len() - suffix.len() - 1] == b'.')
}

/// استخراج المضيف من URL شبكي، أو `None` لغير الشبكي/غير الصالح.
///
/// نقي ومحدود عمدًا (لا مكتبة URL): يتعامل مع
/// `scheme://[userinfo@]host[:port]/...` وIPv6 بين قوسين،
/// ويعيد المضيف بحروف صغيرة وبلا نقطة أخيرة. أسماء IDN تبقى
/// كما جاءت (punycode من runtime عادة)؛ لا فك ترميز هنا.
pub fn parse_host(url: &str) -> Option<String> {
    let (scheme, rest) = url.split_once("://")?;
    let scheme = scheme.to_ascii_lowercase();
    if !matches!(scheme.as_str(), "http" | "https" | "ws" | "wss") {
        return None;
    }
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    // آخر @ يفصل بيانات المستخدم عن المضيف.
    let host_port = match authority.rsplit_once('@') {
        Some((_, after)) => after,
        None => authority,
    };
    let host = if let Some(stripped) = host_port.strip_prefix('[') {
        // IPv6: [::1]:8080
        stripped.split(']').next().unwrap_or("")
    } else {
        host_port.split(':').next().unwrap_or("")
    };
    let host = host.trim_end_matches('.').to_ascii_lowercase();
    if host.is_empty() {
        None
    } else {
        Some(host)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn req(url: &str, kind: ResourceKind) -> RequestInfo {
        RequestInfo {
            url: url.to_string(),
            method: "GET".to_string(),
            kind,
        }
    }

    fn policy() -> BlockPolicy {
        let mut p = BlockPolicy::new();
        p.block_host_suffix("tracker.example");
        p.allow_host_suffix("cdn.tracker.example");
        p.block_url_substring("/ads/banner");
        p
    }

    #[test]
    fn blocks_host_and_subdomains_on_dot_boundary_only() {
        let p = policy();
        assert_eq!(
            p.decide(&req(
                "https://tracker.example/pixel.gif",
                ResourceKind::Image
            )),
            Decision::Block
        );
        assert_eq!(
            p.decide(&req(
                "https://ads.tracker.example/pixel.gif",
                ResourceKind::Image
            )),
            Decision::Block
        );
        // لاحقة بلا حد نقطة ليست نفس المضيف.
        assert_eq!(
            p.decide(&req(
                "https://badtracker.example/pixel.gif",
                ResourceKind::Image
            )),
            Decision::Continue
        );
        assert_eq!(
            p.decide(&req(
                "https://tracker.example.evil.test/pixel.gif",
                ResourceKind::Image
            )),
            Decision::Continue
        );
    }

    #[test]
    fn allowlist_wins_over_blocklist_and_substring() {
        let p = policy();
        assert_eq!(
            p.decide(&req(
                "https://cdn.tracker.example/ads/banner.js",
                ResourceKind::Script
            )),
            Decision::Continue
        );
        assert_eq!(
            p.decide(&req(
                "https://static.cdn.tracker.example/lib.js",
                ResourceKind::Script
            )),
            Decision::Continue
        );
    }

    #[test]
    fn blocks_url_substring_on_any_host() {
        let p = policy();
        assert_eq!(
            p.decide(&req(
                "https://news.example/ads/banner-300x250.png",
                ResourceKind::Image
            )),
            Decision::Block
        );
        assert_eq!(
            p.decide(&req("https://news.example/article", ResourceKind::Fetch)),
            Decision::Continue
        );
    }

    #[test]
    fn document_and_non_network_schemes_always_continue() {
        let p = policy();
        // تنقل المستخدم لمضيف محجوب لا يُحجب بهذه السياسة.
        assert_eq!(
            p.decide(&req("https://tracker.example/", ResourceKind::Document)),
            Decision::Continue
        );
        for url in [
            "data:text/html,<title>x</title>",
            "about:blank",
            "blob:https://tracker.example/id",
            "file:///C:/tracker.example/ads/banner",
        ] {
            assert_eq!(
                p.decide(&req(url, ResourceKind::Script)),
                Decision::Continue,
                "{url}"
            );
        }
    }

    #[test]
    fn empty_rules_never_block_everything() {
        let mut p = BlockPolicy::new();
        p.block_host_suffix("");
        p.block_host_suffix(" . ");
        p.allow_host_suffix("");
        p.block_url_substring("");
        assert!(p.is_empty());
        assert_eq!(
            p.decide(&req("https://example.com/app.js", ResourceKind::Script)),
            Decision::Continue
        );
    }

    #[test]
    fn suffixes_are_normalized_and_deduplicated() {
        let mut p = BlockPolicy::new();
        p.block_host_suffix(".Tracker.Example.");
        p.block_host_suffix("tracker.example");
        assert_eq!(p.blocked_host_suffixes(), ["tracker.example"]);
        assert_eq!(
            p.decide(&req(
                "https://ADS.TRACKER.EXAMPLE/x.js",
                ResourceKind::Script
            )),
            Decision::Block
        );
    }

    #[test]
    fn parse_host_handles_userinfo_port_case_and_ipv6() {
        assert_eq!(
            parse_host("https://user:pass@Example.COM:8443/path?q=1").as_deref(),
            Some("example.com")
        );
        assert_eq!(
            parse_host("http://example.com./").as_deref(),
            Some("example.com")
        );
        assert_eq!(parse_host("http://[::1]:8080/x").as_deref(), Some("::1"));
        assert_eq!(
            parse_host("ws://socket.example/stream").as_deref(),
            Some("socket.example")
        );
        assert_eq!(parse_host("data:text/html,hi"), None);
        assert_eq!(parse_host("example.com/no-scheme"), None);
        assert_eq!(parse_host("https:///no-host"), None);
        assert_eq!(parse_host(""), None);
    }

    #[test]
    fn resource_kind_context_values_round_trip() {
        let cases = [
            (0, ResourceKind::All),
            (1, ResourceKind::Document),
            (2, ResourceKind::Stylesheet),
            (3, ResourceKind::Image),
            (6, ResourceKind::Script),
            (8, ResourceKind::Fetch),
            (11, ResourceKind::WebSocket),
            (16, ResourceKind::Other),
            (99, ResourceKind::Unknown(99)),
            (-1, ResourceKind::Unknown(-1)),
        ];
        for (value, kind) in cases {
            assert_eq!(ResourceKind::from_context_value(value), kind);
        }
        assert!(ResourceKind::Document.is_document());
        assert!(!ResourceKind::Script.is_document());
        assert_eq!(ResourceKind::Fetch.as_str(), "fetch");
    }
}
