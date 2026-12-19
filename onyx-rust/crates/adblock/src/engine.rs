//! محرك قواعد ABP محلي: شبكية + تجميلية + scriptlets.
//!
//! مجموعة فرعية صادقة من صيغة Adblock Plus/uBlock — ما لا
//! يُنفَّذ كاملًا (csp/cookie/header وإجرائية غير
//! `:has-text`…) تُتخطى قاعدته وتُعدّ في [`EngineStats`]
//! بدل تنفيذ نصفها حجبًا أوسع أو أضيق من قصدها.
//! TEAM9 وسّع: regex آمن NFA، و`$redirect`/`$redirect-rule`
//! و`$removeparam` كنتائج؛ TEAM10 طبّقها في المضيف الحي
//! (موارد بديلة في [`crate::redirect`] تُخدم محليًا،
//! وإعادة كتابة على الطلب الحي، واستثناءات مخصصة)،
//! وإجرائية `:has-text`/`:contains`. لا قوائم خارجية ولا
//! شبكة هنا؛ القوائم نص يمرّره المستدعي.

use std::collections::{HashMap, HashSet};

use std::time::Duration;

use crate::cname::{resolve_chain_waiting, CnameChain, CnameResolver, DEFAULT_MAX_CNAME_DEPTH};
use crate::regex::Regex;
use crate::url::{host_matches, host_of, is_ip_host, is_third_party, registrable, replace_host};

/// نوع مورد الطلب (أسماء خيارات ABP).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ResourceType {
    Script,
    Image,
    Stylesheet,
    XmlHttpRequest,
    SubDocument,
    Document,
    Font,
    Media,
    WebSocket,
    Ping,
    Object,
    Other,
}
impl ResourceType {
    pub fn option_name(self) -> &'static str {
        match self {
            ResourceType::Script => "script",
            ResourceType::Image => "image",
            ResourceType::Stylesheet => "stylesheet",
            ResourceType::XmlHttpRequest => "xmlhttprequest",
            ResourceType::SubDocument => "subdocument",
            ResourceType::Document => "document",
            ResourceType::Font => "font",
            ResourceType::Media => "media",
            ResourceType::WebSocket => "websocket",
            ResourceType::Ping => "ping",
            ResourceType::Object => "object",
            ResourceType::Other => "other",
        }
    }
    pub fn from_option_name(name: &str) -> Option<Self> {
        Some(match name {
            "script" => ResourceType::Script,
            "image" => ResourceType::Image,
            "stylesheet" | "css" => ResourceType::Stylesheet,
            "xmlhttprequest" | "xhr" => ResourceType::XmlHttpRequest,
            "subdocument" | "frame" => ResourceType::SubDocument,
            "document" | "doc" => ResourceType::Document,
            "font" => ResourceType::Font,
            "media" => ResourceType::Media,
            "websocket" => ResourceType::WebSocket,
            "ping" | "beacon" => ResourceType::Ping,
            "object" | "object-subrequest" => ResourceType::Object,
            "fetch" => ResourceType::XmlHttpRequest,
            "other" => ResourceType::Other,
            _ => return None,
        })
    }
}

/// طلب شبكي واحد للفحص (يقابل وسائط `matches` في مرجع
/// adblock: url/hostname/initiator/type/third-party/method).
#[derive(Debug, Clone, Copy)]
pub struct Request<'a> {
    pub url: &'a str,
    pub first_party_url: &'a str,
    pub resource_type: ResourceType,
    /// طريقة HTTP إن عرفها المضيف (`$method=` يحتاجها؛
    /// غيابها يعني قاعدة method لا تنطبق).
    pub method: Option<&'a str>,
}
impl<'a> Request<'a> {
    pub fn new(url: &'a str, first_party_url: &'a str, resource_type: ResourceType) -> Self {
        Request {
            url,
            first_party_url,
            resource_type,
            method: None,
        }
    }
    pub fn with_method(mut self, method: &'a str) -> Self {
        self.method = Some(method);
        self
    }
}

/// نتيجة فحص طلب — تقابل `BlockerResult` في المرجع.
/// TEAM9/TEAM10: `redirect` اسم مورد `$redirect`
/// المطابق و`rewritten_url` ناتج `$removeparam`؛
/// المضيف يخدم المورد من `crate::redirect` ويطبق
/// إعادة الكتابة على الطلب الحي عبر FFI الكامل.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BlockerResult {
    /// قرار الحجب النهائي: important، أو قاعدة بلا استثناء.
    pub matched: bool,
    pub important: bool,
    pub has_exception: bool,
    /// نص القاعدة الحاجبة المطابقة كما وردت.
    pub filter: Option<String>,
    /// نمط القاعدة الحاجبة وحده (بلا @@/خيارات).
    pub filter_pattern: Option<String>,
    /// نص قاعدة الاستثناء المطابقة إن وجدت.
    pub exception_filter: Option<String>,
    /// هل طابقت أي قاعدة حاجبة نمطُها يبدأ بـ`/`؟ سياسة
    /// الوضع القياسي في Shields تستعمله لحجب مسارات الطرف
    /// الأول الصريحة.
    pub path_pattern_matched: bool,
    /// اسم مورد `$redirect`/`$redirect-rule` الحاسم إن وجد.
    pub redirect: Option<String>,
    /// رابط بعد حذف بارامترات `$removeparam` إن تغيّر.
    pub rewritten_url: Option<String>,
}

/// نتيجة فحص مع فك CNAME.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CnameCheckResult {
    pub result: BlockerResult,
    pub chain: CnameChain,
    /// هل القرار جاء من إعادة فحص المضيف الكنسي؟
    pub uncloaked: bool,
    /// الرابط بالمضيف الكنسي إن أُعيد فحصه.
    pub canonical_url: Option<String>,
}

/// إجرائية مدعومة: عنصر يطابق `base_selector` ونصه
/// يحتوي `has_text` (uBO `:has-text` / AdGuard
/// `:contains`). غيرها من الإجرائية unsupported ظاهر.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProceduralRule {
    pub base_selector: String,
    pub has_text: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CosmeticRule {
    pub domains: Vec<String>,
    pub excluded_domains: Vec<String>,
    pub selector: String,
    pub exception: bool,
    pub raw: String,
    /// Some = قاعدة إجرائية؛ `selector` حينها النص الكامل
    /// كما ورد ولا يدخل كتلة CSS أبدًا.
    pub procedural: Option<ProceduralRule>,
}
impl CosmeticRule {
    /// قاعدة عامة (بلا نطاقات شاملة) — تخضع لـgenerichide.
    pub fn is_generic(&self) -> bool {
        self.domains.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScriptletRule {
    pub domains: Vec<String>,
    pub excluded_domains: Vec<String>,
    pub name: String,
    pub args: Vec<String>,
    pub exception: bool,
    pub raw: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct NetworkRule {
    raw: String,
    pattern: String,
    exception: bool,
    important: bool,
    third_party_only: bool,
    first_party_only: bool,
    types: Vec<ResourceType>,
    excluded_types: Vec<ResourceType>,
    domains: Vec<String>,
    excluded_domains: Vec<String>,
    /// `$to=` وجهة الطلب، `$from=` مصدره (uBlock).
    to_domains: Vec<String>,
    from_domains: Vec<String>,
    methods: Vec<String>,
    excluded_methods: Vec<String>,
    match_case: bool,
    /// `@@…$generichide` / `$specifichide`.
    generichide: bool,
    specifichide: bool,
    /// قاعدة `/regex/` مجمّعة NFA آمنة (TEAM9).
    regex: Option<Regex>,
    /// `$redirect=اسم` / `$redirect-rule=اسم`.
    redirect: Option<String>,
    /// redirect-rule: لا يحسم وحده، يحتاج قاعدة حاجبة أخرى.
    redirect_rule_only: bool,
    /// `$removeparam=اسم` (بديل `*` في الاسم مسموح).
    remove_params: Vec<String>,
    /// `$all` (uBO): كل الأنواع، يلغي قيود النوع.
    all_types: bool,
}

/// بيانات قائمة وصفية (`! Title:` إلخ) كما `read_list_metadata`
/// في المرجع.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FilterListMetadata {
    pub title: Option<String>,
    pub homepage: Option<String>,
    pub expires_hours: Option<u16>,
}

/// عدّادات المحرك — التخطي ظاهر لا صامت.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct EngineStats {
    pub network_rules: usize,
    pub cosmetic_rules: usize,
    pub scriptlet_rules: usize,
    /// أسطر تُخطيت لأي سبب (صيغة فاسدة أو غير مدعومة).
    pub skipped_lines: usize,
    /// منها: خيار/صيغة غير منفذة عندنا (redirect/csp/…).
    pub unsupported_lines: usize,
    /// قواعد ألغاها `$badfilter`.
    pub badfiltered_rules: usize,
    /// قواعد regex `/…/` مقبولة (TEAM9).
    pub regex_rules: usize,
    /// قواعد `$redirect`/`$redirect-rule` مقبولة.
    pub redirect_rules: usize,
    /// قواعد `$removeparam` مقبولة.
    pub removeparam_rules: usize,
    /// قواعد إجرائية `:has-text` مقبولة.
    pub procedural_rules: usize,
    /// scriptlets مقبولة صيغةً بلا تنفيذ عندنا (المنفذ:
    /// set-constant/noeval) — ظاهرة لا صامتة.
    pub unsupported_scriptlet_rules: usize,
}

/// scriptlets تُنفّذ فعلًا في حقن Shields؛ غيرها يُعدّ
/// في [`EngineStats::unsupported_scriptlet_rules`].
pub const SUPPORTED_SCRIPTLETS: &[&str] = &["set-constant", "set", "noeval"];

#[derive(Debug, Default, Clone)]
pub struct Engine {
    rules: Vec<NetworkRule>,
    /// فهرس قواعد `||domain…` بمفتاح النطاق: الفحص يزور
    /// لواحق مضيف الطلب فقط بدل مسح كل القواعد لكل طلب
    /// (قوائم حقيقية بعشرات آلاف القواعد). ما لا يُفهرس
    /// (أنماط عامة/بدائل في النطاق) في `generic_rules`.
    domain_index: HashMap<String, Vec<usize>>,
    generic_rules: Vec<usize>,
    cosmetic: Vec<CosmeticRule>,
    scriptlets: Vec<ScriptletRule>,
    /// مفاتيح قواعد أُلغيت بـbadfilter قبل وصولها.
    pending_badfilters: HashSet<String>,
    skipped_lines: usize,
    unsupported_lines: usize,
    badfiltered_rules: usize,
    metadata: FilterListMetadata,
}

enum LineOutcome {
    Added,
    Skipped,
    Unsupported,
}

impl Engine {
    pub fn new() -> Self {
        Self::default()
    }

    /// محرك من نص قائمة واحدة.
    pub fn with_rules(text: &str) -> Self {
        let mut e = Self::new();
        e.add_filter_list(text);
        e
    }

    pub fn stats(&self) -> EngineStats {
        EngineStats {
            network_rules: self.rules.len(),
            cosmetic_rules: self.cosmetic.len(),
            scriptlet_rules: self.scriptlets.len(),
            skipped_lines: self.skipped_lines,
            unsupported_lines: self.unsupported_lines,
            badfiltered_rules: self.badfiltered_rules,
            regex_rules: self.rules.iter().filter(|r| r.regex.is_some()).count(),
            redirect_rules: self.rules.iter().filter(|r| r.redirect.is_some()).count(),
            removeparam_rules: self
                .rules
                .iter()
                .filter(|r| !r.remove_params.is_empty())
                .count(),
            procedural_rules: self
                .cosmetic
                .iter()
                .filter(|r| r.procedural.is_some())
                .count(),
            unsupported_scriptlet_rules: self
                .scriptlets
                .iter()
                .filter(|r| !r.exception && !SUPPORTED_SCRIPTLETS.contains(&r.name.as_str()))
                .count(),
        }
    }
    pub fn metadata(&self) -> &FilterListMetadata {
        &self.metadata
    }
    pub fn cosmetic_rules(&self) -> &[CosmeticRule] {
        &self.cosmetic
    }
    pub fn scriptlet_rules(&self) -> &[ScriptletRule] {
        &self.scriptlets
    }

    /// إضافة قائمة (تتراكم على ما قبلها). ترجع إحصاءات
    /// ما بعد الإضافة.
    pub fn add_filter_list(&mut self, text: &str) -> EngineStats {
        let meta = read_list_metadata(text);
        if meta.title.is_some() || meta.homepage.is_some() || meta.expires_hours.is_some() {
            self.metadata = meta;
        }
        for raw in text.lines() {
            let line = raw.trim();
            if line.is_empty() || line.starts_with('!') || line.starts_with('[') {
                continue;
            }
            match self.add_line(line) {
                LineOutcome::Added => {}
                LineOutcome::Skipped => self.skipped_lines += 1,
                LineOutcome::Unsupported => {
                    self.skipped_lines += 1;
                    self.unsupported_lines += 1;
                }
            }
        }
        self.rebuild_index();
        self.stats()
    }

    fn rebuild_index(&mut self) {
        self.domain_index.clear();
        self.generic_rules.clear();
        for (i, rule) in self.rules.iter().enumerate() {
            match index_domain(&rule.pattern) {
                Some(domain) => self.domain_index.entry(domain).or_default().push(i),
                None => self.generic_rules.push(i),
            }
        }
    }

    fn add_line(&mut self, line: &str) -> LineOutcome {
        // صيغة hosts (قوائم StevenBlack ونحوها):
        // `0.0.0.0 ads.example` — قبلها كانت تتحول نمطًا
        // حرفيًا لا يطابق شيئًا وتُعدّ قاعدة صامتًا.
        if let Some(outcome) = self.add_hosts_line(line) {
            return outcome;
        }
        // scriptlet: domains##+js(name, args) واستثناؤه #@#+js
        for (sep, exception) in [("#@#+js(", true), ("##+js(", false)] {
            if let Some(pos) = line.find(sep) {
                let Some(inner) = line[pos + sep.len()..].strip_suffix(')') else {
                    return LineOutcome::Skipped;
                };
                let (domains, excluded_domains) = split_domains(&line[..pos]);
                let mut parts = inner.split(',').map(|p| p.trim().to_string());
                let Some(name) = parts.next() else {
                    return LineOutcome::Skipped;
                };
                if name.is_empty()
                    || !name
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.')
                {
                    return LineOutcome::Skipped;
                }
                self.scriptlets.push(ScriptletRule {
                    domains,
                    excluded_domains,
                    name,
                    args: parts.collect(),
                    exception,
                    raw: line.to_string(),
                });
                return LineOutcome::Added;
            }
        }
        // حقن أسلوب/سكربت uBlock: غير منفذ ظاهر.
        if line.contains("#$#") || line.contains("#%#") {
            return LineOutcome::Unsupported;
        }
        // تجميلية/إجرائية: ##selector و#?#selector
        // واستثناءاهما. أطول فاصل أولًا حتى لا يبتلع ## ‏#?#.
        for (sep, exception) in [("#@?#", true), ("#?#", false), ("#@#", true), ("##", false)] {
            if let Some(pos) = line.find(sep) {
                let selector = line[pos + sep.len()..].trim();
                if selector.is_empty()
                    || selector.starts_with("+js")
                    || selector
                        .chars()
                        .any(|c| matches!(c, '{' | '}' | '<') || c.is_control())
                {
                    return LineOutcome::Skipped;
                }
                // إجرائية مدعومة: :has-text(نص) / :contains(نص)
                // في ذيل المحدد. غيرها من زائفات uBO إجرائية
                // غير منفذة ظاهرة؛ :has( العادية CSS حديثة
                // تبقى تجميلية كما هي.
                let procedural = match parse_has_text(selector) {
                    Ok(p) => p,
                    Err(()) => return LineOutcome::Unsupported,
                };
                if sep.contains('?') && procedural.is_none() {
                    // #?# بلا إجرائية مدعومة: لا تنفيذ نصفي.
                    return LineOutcome::Unsupported;
                }
                let (domains, excluded_domains) = split_domains(&line[..pos]);
                self.cosmetic.push(CosmeticRule {
                    domains,
                    excluded_domains,
                    selector: selector.to_string(),
                    exception,
                    raw: line.to_string(),
                    procedural,
                });
                return LineOutcome::Added;
            }
        }
        self.add_network_line(line)
    }

    /// سطر hosts واحد: عنوان حجب + اسم أو أكثر.
    /// `None` = ليس سطر hosts أصلًا (يكمل التحليل العادي).
    fn add_hosts_line(&mut self, line: &str) -> Option<LineOutcome> {
        let body = line.split('#').next().unwrap_or("").trim();
        let mut parts = body.split_whitespace();
        let addr = parts.next()?;
        if !matches!(addr, "0.0.0.0" | "127.0.0.1" | "::" | "::1") {
            return None;
        }
        let names: Vec<&str> = parts.collect();
        if names.is_empty() {
            return None;
        }
        // أسماء محلية في ملفات hosts ليست قواعد حجب.
        const LOCAL: &[&str] = &[
            "localhost",
            "broadcasthost",
            "ip6-localhost",
            "ip6-loopback",
            "ip6-localnet",
            "ip6-mcastprefix",
            "ip6-allnodes",
            "ip6-allrouters",
            "ip6-allhosts",
        ];
        let mut added = false;
        for name in names {
            let domain = name.trim_end_matches('.').to_lowercase();
            if LOCAL.contains(&domain.as_str()) {
                continue;
            }
            let valid = domain.contains('.')
                && domain.len() <= 253
                && domain.split('.').all(|label| {
                    !label.is_empty()
                        && label.len() <= 63
                        && !label.starts_with('-')
                        && !label.ends_with('-')
                        && label
                            .chars()
                            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
                });
            if !valid {
                return Some(LineOutcome::Skipped);
            }
            // نفس مسار القاعدة الشبكية: badfilter/الفهرس
            // يعملان كما لو كتب المستخدم ||domain^.
            match self.add_network_line(&format!("||{domain}^")) {
                LineOutcome::Added => added = true,
                other => return Some(other),
            }
        }
        // سطر أسماء محلية فقط: مقبول بلا قاعدة، لا تخطي.
        let _ = added;
        Some(LineOutcome::Added)
    }

    fn add_network_line(&mut self, line: &str) -> LineOutcome {
        let (exception, rest) = match line.strip_prefix("@@") {
            Some(r) => (true, r),
            None => (false, line),
        };
        // قاعدة regex /…/ (TEAM9): إغلاق غير مهروب ثم
        // نهاية أو $خيارات. تجميع NFA بعد معرفة match-case؛
        // صيغة غير مدعومة unsupported ظاهرة لا نصف تنفيذ.
        let mut regex_source: Option<String> = None;
        let mut regex_options: Option<&str> = None;
        if rest.starts_with('/') && !rest.starts_with("//") {
            let bytes = rest.as_bytes();
            let mut i = 1usize;
            let mut closing = None;
            while i < bytes.len() {
                match bytes[i] {
                    b'\\' => i += 2,
                    b'/' => {
                        closing = Some(i);
                        break;
                    }
                    _ => i += 1,
                }
            }
            if let Some(end) = closing {
                let after = &rest[end + 1..];
                if after.is_empty() {
                    regex_source = Some(rest[1..end].to_string());
                    regex_options = Some("");
                } else if let Some(opts) = after.strip_prefix('$') {
                    if !valid_options(opts) {
                        return LineOutcome::Unsupported;
                    }
                    regex_source = Some(rest[1..end].to_string());
                    regex_options = Some(opts);
                }
            }
        }
        // خيار غير منفذ بقيمة خارج charset الخيارات
        // ($csp=script-src 'none') يُكشف قبل التقسيم حتى لا
        // يتحول لنمط حرفي صامت.
        if regex_source.is_none() {
            if let Some(pos) = rest.find('$') {
                let first = rest[pos + 1..]
                    .split([',', '='])
                    .next()
                    .unwrap_or("")
                    .to_lowercase();
                if matches!(
                    first.as_str(),
                    "csp"
                        | "rewrite"
                        | "cookie"
                        | "header"
                        | "denyallow"
                        | "ipaddress"
                        | "replace"
                        | "urlskip"
                        | "jsonprune"
                        | "permissions"
                        | "referrerpolicy"
                        | "popup"
                        | "popunder"
                ) {
                    return LineOutcome::Unsupported;
                }
            }
        }
        // removeparam بصيغة regex قيمة خارج charset
        // الخيارات فلا يصل لتقسيم الخيارات أصلًا؛ يُكشف
        // هنا unsupported لا نمطًا حرفيًا صامتًا.
        if regex_source.is_none()
            && (rest.contains("$removeparam=/") || rest.contains(",removeparam=/"))
        {
            return LineOutcome::Unsupported;
        }
        let (pattern, options) = match regex_options {
            Some(opts) => (
                // النمط المحفوظ /…/ كاملًا ليتعرف عليه الفهرس/
                // التسلسل؛ التجميع من regex_source.
                &rest[..rest.len() - if opts.is_empty() { 0 } else { opts.len() + 1 }],
                opts,
            ),
            None => match rest.rsplit_once('$') {
                Some((p, o)) if !p.is_empty() && valid_options(o) => (p, o),
                _ => (rest, ""),
            },
        };
        if pattern.is_empty() {
            return LineOutcome::Skipped;
        }
        let mut rule = NetworkRule {
            raw: line.to_string(),
            pattern: pattern.to_string(),
            exception,
            important: false,
            third_party_only: false,
            first_party_only: false,
            types: Vec::new(),
            excluded_types: Vec::new(),
            domains: Vec::new(),
            excluded_domains: Vec::new(),
            to_domains: Vec::new(),
            from_domains: Vec::new(),
            methods: Vec::new(),
            excluded_methods: Vec::new(),
            match_case: false,
            generichide: false,
            specifichide: false,
            regex: None,
            redirect: None,
            redirect_rule_only: false,
            remove_params: Vec::new(),
            all_types: false,
        };
        let mut badfilter = false;
        for opt in options.split(',').filter(|o| !o.is_empty()) {
            let opt_l = opt.to_lowercase();
            match opt_l.as_str() {
                "important" => rule.important = true,
                "third-party" | "3p" => rule.third_party_only = true,
                "~third-party" | "1p" | "first-party" => rule.first_party_only = true,
                "match-case" => rule.match_case = true,
                "badfilter" => badfilter = true,
                "generichide" | "ghide" => rule.generichide = true,
                "specifichide" | "shide" => rule.specifichide = true,
                // ABP $elemhide على استثناء = إطفاء التجميل
                // كله لهذا الموقع (شائع في EasyList لإصلاح
                // كسر موقع)؛ قبلها كان الاستثناء يسقط
                // unsupported فيبقى الإخفاء ويكسر الموقع.
                "elemhide" | "ehide" => rule.specifichide = true,
                // uBO $all: كل أنواع الموارد.
                "all" => rule.all_types = true,
                // ABP $collapse: إخفاء العنصر النائب بعد
                // الحجب؛ الحجب نفسه قائم وتجميليّنا يخفي.
                "collapse" => {}
                _ => {
                    if let Some(t) = ResourceType::from_option_name(&opt_l) {
                        rule.types.push(t);
                    } else if let Some(t) = opt_l
                        .strip_prefix('~')
                        .and_then(ResourceType::from_option_name)
                    {
                        rule.excluded_types.push(t);
                    } else if let Some(d) = opt_l.strip_prefix("domain=") {
                        for x in d.split('|') {
                            if let Some(r) = x.strip_prefix('~') {
                                rule.excluded_domains.push(r.to_string());
                            } else {
                                rule.domains.push(x.to_string());
                            }
                        }
                    } else if let Some(d) = opt_l.strip_prefix("to=") {
                        rule.to_domains.extend(d.split('|').map(str::to_string));
                    } else if let Some(d) = opt_l.strip_prefix("from=") {
                        rule.from_domains.extend(d.split('|').map(str::to_string));
                    } else if let Some(name) = opt_l
                        .strip_prefix("redirect-rule=")
                        .map(|n| (n, true))
                        .or_else(|| opt_l.strip_prefix("redirect=").map(|n| (n, false)))
                    {
                        let (name, rule_only) = name;
                        // TEAM10: @@…$redirect=اسم استثناء
                        // يلغي redirect بنفس الاسم وحده.
                        if name.is_empty()
                            || !name
                                .chars()
                                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '.' | '_'))
                        {
                            return LineOutcome::Unsupported;
                        }
                        rule.redirect = Some(name.to_string());
                        rule.redirect_rule_only = rule_only;
                    } else if let Some(name) = opt_l.strip_prefix("removeparam=") {
                        // اسم بارامتر أو نمط * أو ~اسم
                        // (احذف الكل إلا المطابق، وحدة Sol
                        // بمراجعة Muse)؛ regex /…/ وحدها
                        // غير منفذة ظاهرة.
                        // TEAM10: @@…$removeparam=اسم استثناء
                        // يبقي البارامتر المطابق وحده.
                        let bare = name.strip_prefix('~').unwrap_or(name);
                        if bare.is_empty()
                            || !bare.chars().all(|c| {
                                c.is_ascii_alphanumeric() || matches!(c, '-' | '.' | '_' | '*')
                            })
                        {
                            return LineOutcome::Unsupported;
                        }
                        rule.remove_params.push(name.to_string());
                    } else if let Some(m) = opt_l.strip_prefix("method=") {
                        for x in m.split('|') {
                            if let Some(r) = x.strip_prefix('~') {
                                rule.excluded_methods.push(r.to_string());
                            } else {
                                rule.methods.push(x.to_string());
                            }
                        }
                    } else {
                        // csp/cookie/denyallow/…: تخطي القاعدة
                        // بدل تنفيذ نصفها.
                        return LineOutcome::Unsupported;
                    }
                }
            }
        }
        if rule.redirect.is_some() && !rule.remove_params.is_empty() {
            return LineOutcome::Unsupported;
        }
        // generichide/specifichide/elemhide دلالتها على
        // الاستثناء وحده؛ على قاعدة حاجبة كانت تُبتلع
        // صامتًا بلا أي أثر وتُعدّ قاعدة شبكية.
        if !exception && (rule.generichide || rule.specifichide) {
            return LineOutcome::Unsupported;
        }
        if let Some(source) = &regex_source {
            match Regex::new_with_case(source, !rule.match_case) {
                Ok(re) => rule.regex = Some(re),
                Err(_) => return LineOutcome::Unsupported,
            }
        }
        if badfilter {
            // إلغاء القاعدة المطابقة (نفس النمط/الاستثناء/
            // الخيارات بلا badfilter)، ولو لم تصل بعد.
            let key = badfilter_key(&rule);
            let before = self.rules.len();
            self.rules.retain(|r| badfilter_key(r) != key);
            self.badfiltered_rules += before - self.rules.len();
            self.pending_badfilters.insert(key);
            return LineOutcome::Added;
        }
        if self.pending_badfilters.contains(&badfilter_key(&rule)) {
            self.badfiltered_rules += 1;
            return LineOutcome::Added;
        }
        self.rules.push(rule);
        LineOutcome::Added
    }

    fn rule_applies(&self, rule: &NetworkRule, req: &Request) -> bool {
        if rule.generichide || rule.specifichide {
            return false; // تُستهلك تجميليًا لا شبكيًا
        }
        let third = is_third_party(req.url, req.first_party_url);
        if rule.third_party_only && !third {
            return false;
        }
        if rule.first_party_only && third {
            return false;
        }
        if !rule.all_types {
            if !rule.types.is_empty() && !rule.types.contains(&req.resource_type) {
                return false;
            }
            if rule.excluded_types.contains(&req.resource_type) {
                return false;
            }
        }
        if !rule.methods.is_empty() || !rule.excluded_methods.is_empty() {
            let Some(method) = req.method else {
                return false;
            };
            let m = method.to_lowercase();
            if !rule.methods.is_empty() && !rule.methods.contains(&m) {
                return false;
            }
            if rule.excluded_methods.contains(&m) {
                return false;
            }
        }
        let fp_host = host_of(req.first_party_url);
        if !domains_apply(&rule.domains, &rule.excluded_domains, &fp_host) {
            return false;
        }
        if !rule.from_domains.is_empty()
            && !rule.from_domains.iter().any(|d| host_matches(&fp_host, d))
        {
            return false;
        }
        if !rule.to_domains.is_empty() {
            let host = host_of(req.url);
            if !rule.to_domains.iter().any(|d| host_matches(&host, d)) {
                return false;
            }
        }
        match &rule.regex {
            Some(re) => re.is_match(req.url),
            None => pattern_matches(&rule.pattern, req.url, rule.match_case),
        }
    }

    /// فحص طلب: important يغلب الاستثناء (صيغة المرجع
    /// `did_match_important` أولًا)، وإلا قاعدة بلا استثناء.
    pub fn check_request(&self, req: &Request) -> BlockerResult {
        let mut result = BlockerResult::default();
        let mut any_match = false;
        let mut redirect_candidates: Vec<&NetworkRule> = Vec::new();
        let mut redirect_rule_candidates: Vec<&NetworkRule> = Vec::new();
        let mut remove_params: Vec<String> = Vec::new();
        // TEAM10: استثناءات مخصصة @@…$redirect/$removeparam
        // تلغي فعلها وحده ولا تفتح حجبًا عاديًا.
        let mut exception_redirects: Vec<String> = Vec::new();
        let mut exception_remove_params: Vec<String> = Vec::new();
        // مرشحون: العامة + مفهرسة على لواحق مضيف الطلب،
        // بترتيب الإدخال الأصلي (قرار حتمي كالمسح الكامل).
        let host = host_of(req.url);
        let mut candidates: Vec<usize> = self.generic_rules.clone();
        let mut suffix = host.as_str();
        loop {
            if let Some(indices) = self.domain_index.get(suffix) {
                candidates.extend(indices.iter().copied());
            }
            match suffix.split_once('.') {
                Some((_, rest)) => suffix = rest,
                None => break,
            }
        }
        candidates.sort_unstable();
        for rule in candidates.iter().map(|&i| &self.rules[i]) {
            if !self.rule_applies(rule, req) {
                continue;
            }
            if rule.exception {
                if let Some(name) = &rule.redirect {
                    exception_redirects.push(name.clone());
                } else if !rule.remove_params.is_empty() {
                    exception_remove_params.extend(rule.remove_params.iter().cloned());
                } else {
                    result.has_exception = true;
                    if result.exception_filter.is_none() {
                        result.exception_filter = Some(rule.raw.clone());
                    }
                }
            } else if rule.redirect.is_some() {
                // redirect يحسم وحده؛ redirect-rule يحتاج
                // قاعدة حاجبة عادية أخرى (دلالة uBO).
                if rule.pattern.starts_with('/') && rule.regex.is_none() {
                    result.path_pattern_matched = true;
                }
                if rule.important {
                    result.important = true;
                }
                if rule.redirect_rule_only {
                    redirect_rule_candidates.push(rule);
                } else {
                    redirect_candidates.push(rule);
                }
            } else if !rule.remove_params.is_empty() {
                // removeparam لا يحجب؛ يجمع أسماء الحذف.
                remove_params.extend(rule.remove_params.iter().cloned());
            } else {
                any_match = true;
                if rule.pattern.starts_with('/') && rule.regex.is_none() {
                    result.path_pattern_matched = true;
                }
                if rule.important {
                    result.important = true;
                    result.filter = Some(rule.raw.clone());
                    result.filter_pattern = Some(rule.pattern.clone());
                } else if result.filter.is_none() {
                    result.filter = Some(rule.raw.clone());
                    result.filter_pattern = Some(rule.pattern.clone());
                }
            }
        }
        // أول مرشح لم يلغه استثناء بنفس الاسم (important
        // يغلب الاستثناء المخصص كما يغلب العام).
        let live = |rule: &&NetworkRule| {
            rule.important
                || !exception_redirects
                    .iter()
                    .any(|n| Some(n) == rule.redirect.as_ref())
        };
        let redirect_candidate = redirect_candidates.iter().copied().find(live);
        let redirect_rule_candidate = redirect_rule_candidates.iter().copied().find(live);
        let redirect_decides =
            redirect_candidate.is_some() || (redirect_rule_candidate.is_some() && any_match);
        result.matched =
            result.important || ((any_match || redirect_decides) && !result.has_exception);
        if result.matched {
            if let Some(rule) = redirect_candidate.or(redirect_rule_candidate) {
                if redirect_decides || result.important {
                    result.redirect = rule.redirect.clone();
                    if result.filter.is_none() {
                        result.filter = Some(rule.raw.clone());
                        result.filter_pattern = Some(rule.pattern.clone());
                    }
                }
            }
        }
        if !result.matched && !result.important {
            // لا قرار حجب: لا ننسب قاعدة حاجبة.
            if !any_match {
                result.filter = None;
                result.filter_pattern = None;
                result.path_pattern_matched = false;
            }
        }
        if !remove_params.is_empty() {
            result.rewritten_url =
                strip_query_params(req.url, &remove_params, &exception_remove_params);
        }
        result
    }

    pub fn check(
        &self,
        url: &str,
        first_party_url: &str,
        resource_type: ResourceType,
    ) -> BlockerResult {
        self.check_request(&Request::new(url, first_party_url, resource_type))
    }

    /// فحص مع فك CNAME بحلّال محقون: إن لم يُحجب الطلب
    /// مباشرة وكان مضيفه اسمًا مستعارًا لمضيف من نطاق
    /// قابل للتسجيل مختلف، يُعاد فحص الرابط بالمضيف
    /// الكنسي (طرف ثالث بالنسبة للصفحة إن كان كذلك فعلًا،
    /// واستثناءات الكنسي تسري). استثناء المضيف المموّه
    /// وحده لا يمنع إعادة الفحص — هذا مقصد الفكّ.
    /// بلا حلّال حي لا يحدث شيء: انظر حدود الوثيقة.
    pub fn check_with_cname<R: CnameResolver + ?Sized>(
        &self,
        req: &Request,
        resolver: &R,
    ) -> CnameCheckResult {
        self.check_with_cname_waiting(req, resolver, Duration::ZERO)
    }

    /// كـ[`Engine::check_with_cname`] بميزانية انتظار
    /// كلية لامتلاء كاش الحلّال الحي (TEAM9 أول طلب).
    pub fn check_with_cname_waiting<R: CnameResolver + ?Sized>(
        &self,
        req: &Request,
        resolver: &R,
        budget: Duration,
    ) -> CnameCheckResult {
        let direct = self.check_request(req);
        let host = host_of(req.url);
        let empty_chain = CnameChain {
            original: host.clone(),
            canonical: host.clone(),
            hops: Vec::new(),
            outcome: crate::cname::CnameOutcome::NotQueried,
        };
        if direct.matched || is_ip_host(&host) || host == "localhost" || !host.contains('.') {
            return CnameCheckResult {
                result: direct,
                chain: empty_chain,
                uncloaked: false,
                canonical_url: None,
            };
        }
        let chain = resolve_chain_waiting(resolver, &host, DEFAULT_MAX_CNAME_DEPTH, budget);
        if !chain.is_usable() || registrable(&chain.canonical) == registrable(&host) {
            return CnameCheckResult {
                result: direct,
                chain,
                uncloaked: false,
                canonical_url: None,
            };
        }
        let canonical_url = replace_host(req.url, &chain.canonical);
        let canonical_req = Request {
            url: &canonical_url,
            ..*req
        };
        let mut canonical_result = self.check_request(&canonical_req);
        if canonical_result.matched {
            CnameCheckResult {
                result: canonical_result,
                chain,
                uncloaked: true,
                canonical_url: Some(canonical_url),
            }
        } else if direct.rewritten_url.is_none() && canonical_result.rewritten_url.is_some() {
            // TEAM10: removeparam على المضيف الكنسي يسري
            // على الطلب المموّه، لكن إعادة الكتابة ترجع
            // بمضيف الطلب الأصلي لا الكنسي — المضيف
            // يطبقها على رابطه الحي كما هو.
            // تطعيم استعلام/جزء الناتج الكنسي على رابط
            // الأصلي نفسه: يحفظ مضيفه ومنفذه ومساره.
            canonical_result.rewritten_url = canonical_result.rewritten_url.as_deref().map(|u| {
                let base_end = req.url.find(['?', '#']).unwrap_or(req.url.len());
                let tail_start = u.find(['?', '#']).unwrap_or(u.len());
                format!("{}{}", &req.url[..base_end], &u[tail_start..])
            });
            CnameCheckResult {
                result: canonical_result,
                chain,
                uncloaked: true,
                canonical_url: Some(canonical_url),
            }
        } else {
            CnameCheckResult {
                result: direct,
                chain,
                uncloaked: false,
                canonical_url: Some(canonical_url),
            }
        }
    }

    /// محددات تجميلية منطبقة على مضيف: عام + خاص − استثناءات،
    /// مع `@@…$generichide` (يسقط العام فقط) و`$specifichide`
    /// (يسقط الكل) حين يطابق نمطهما المضيف.
    fn hide_flags(&self, host: &str) -> (bool, bool) {
        let page = format!("https://{host}/");
        let (mut generichide, mut specifichide) = (false, false);
        for rule in &self.rules {
            let applies = rule.exception
                && (rule.generichide || rule.specifichide)
                && match &rule.regex {
                    Some(re) => re.is_match(&page),
                    None => pattern_matches(&rule.pattern, &page, rule.match_case),
                };
            if applies {
                generichide |= rule.generichide;
                specifichide |= rule.specifichide;
            }
        }
        (generichide, specifichide)
    }

    pub fn cosmetic_selectors(&self, host: &str) -> Vec<String> {
        let host = host.to_lowercase();
        let (generichide, specifichide) = self.hide_flags(&host);
        if specifichide {
            return Vec::new();
        }
        let mut out: Vec<String> = Vec::new();
        let mut excepted: Vec<String> = Vec::new();
        for rule in &self.cosmetic {
            if rule.procedural.is_some() {
                continue; // إجرائية لا تدخل كتلة CSS أبدًا
            }
            if generichide && rule.is_generic() && !rule.exception {
                continue;
            }
            if !domains_apply(&rule.domains, &rule.excluded_domains, &host) {
                continue;
            }
            if rule.exception {
                excepted.push(rule.selector.clone());
            } else if !out.contains(&rule.selector) {
                out.push(rule.selector.clone());
            }
        }
        out.retain(|s| !excepted.contains(s));
        out
    }

    /// قواعد إجرائية `:has-text` منطبقة على مضيف، ناقص
    /// استثناءاتها وبوابتي generichide/specifichide.
    pub fn procedural_rules(&self, host: &str) -> Vec<&ProceduralRule> {
        let host = host.to_lowercase();
        let (generichide, specifichide) = self.hide_flags(&host);
        if specifichide {
            return Vec::new();
        }
        let excepted: Vec<&ProceduralRule> = self
            .cosmetic
            .iter()
            .filter(|r| {
                r.exception
                    && r.procedural.is_some()
                    && domains_apply(&r.domains, &r.excluded_domains, &host)
            })
            .filter_map(|r| r.procedural.as_ref())
            .collect();
        self.cosmetic
            .iter()
            .filter(|r| {
                !r.exception
                    && r.procedural.is_some()
                    && !(generichide && r.is_generic())
                    && domains_apply(&r.domains, &r.excluded_domains, &host)
            })
            .filter_map(|r| r.procedural.as_ref())
            .filter(|p| !excepted.contains(p))
            .collect()
    }

    /// محددات عامة `.class`/`#id` موجودة فعلًا في الصفحة —
    /// يقابل `hidden_class_id_selectors` في المرجع.
    pub fn hidden_class_id_selectors(
        &self,
        classes: &[&str],
        ids: &[&str],
        exceptions: &[&str],
    ) -> Vec<String> {
        let excepted: Vec<&str> = self
            .cosmetic
            .iter()
            .filter(|r| r.exception && r.is_generic())
            .map(|r| r.selector.as_str())
            .collect();
        let mut out = Vec::new();
        for rule in &self.cosmetic {
            if rule.exception
                || rule.procedural.is_some()
                || !rule.is_generic()
                || exceptions.contains(&rule.selector.as_str())
                || excepted.contains(&rule.selector.as_str())
            {
                continue;
            }
            let hit = if let Some(class) = rule.selector.strip_prefix('.') {
                !class.contains(['.', '#', ' ', '[', ':']) && classes.contains(&class)
            } else if let Some(id) = rule.selector.strip_prefix('#') {
                !id.contains(['.', '#', ' ', '[', ':']) && ids.contains(&id)
            } else {
                false
            };
            if hit && !out.contains(&rule.selector) {
                out.push(rule.selector.clone());
            }
        }
        out
    }

    /// scriptlets منطبقة على مضيف، ناقص استثناءات `#@#+js`.
    /// الاستثناء بوسائط يلغي المثيل المطابق وحده (اسمًا
    /// ووسائط)؛ بلا وسائط يلغي كل مثيلات الاسم. قبلها كان
    /// استثناء set-constant واحد يلغي كل set-constant على
    /// المضيف فيمرّ ما قصدته القوائم الأخرى.
    pub fn scriptlets_for(&self, host: &str) -> Vec<&ScriptletRule> {
        let host = host.to_lowercase();
        let excepted: Vec<&ScriptletRule> = self
            .scriptlets
            .iter()
            .filter(|r| r.exception && domains_apply(&r.domains, &r.excluded_domains, &host))
            .collect();
        self.scriptlets
            .iter()
            .filter(|r| {
                !r.exception
                    && !excepted
                        .iter()
                        .any(|e| e.name == r.name && (e.args.is_empty() || e.args == r.args))
                    && domains_apply(&r.domains, &r.excluded_domains, &host)
            })
            .collect()
    }

    /// تسلسل نصي للقواعد المقبولة (سطر لكل قاعدة) وإعادة
    /// بنائه بـ[`Engine::deserialize_rules`]. ليس صيغة
    /// adblock-rust الثنائية — حدّ موثق. قواعد badfilter
    /// المعلّقة لا تُحفظ.
    pub fn serialize_rules(&self) -> String {
        let mut lines: Vec<&str> = Vec::new();
        lines.extend(self.rules.iter().map(|r| r.raw.as_str()));
        lines.extend(self.cosmetic.iter().map(|r| r.raw.as_str()));
        lines.extend(self.scriptlets.iter().map(|r| r.raw.as_str()));
        lines.join("\n")
    }
    pub fn deserialize_rules(text: &str) -> Self {
        Self::with_rules(text)
    }
}

/// نطاق فهرسة نمط `||domain…` إن كان حرفيًا بلا بدائل.
fn index_domain(pattern: &str) -> Option<String> {
    let rest = pattern.strip_prefix("||")?;
    // بديل داخل مقطع النطاق (||ads*.example^) لا يُفهرس.
    let segment_end = rest.find(['^', '/']).unwrap_or(rest.len());
    if rest[..segment_end].contains('*') {
        return None;
    }
    let domain = match rest.find(['^', '/', '*', ':']) {
        Some(i) => &rest[..i],
        None => rest,
    };
    if domain.is_empty() {
        return None;
    }
    Some(domain.to_lowercase())
}

fn badfilter_key(rule: &NetworkRule) -> String {
    // مفتاح بلا badfilter: النمط والاستثناء وبقية الخيارات
    // كما في النص الأصلي بعد حذف badfilter منه.
    let raw = rule
        .raw
        .replace(",badfilter", "")
        .replace("$badfilter,", "$")
        .replace("$badfilter", "");
    raw.to_lowercase()
}

fn valid_options(options: &str) -> bool {
    !options.is_empty()
        && options.chars().all(|c| {
            c.is_ascii_alphanumeric() || matches!(c, '-' | '~' | '=' | '|' | '.' | '_' | ',' | '*')
        })
}

/// تحليل ذيل `:has-text(نص)`/`:contains(نص)` إجرائي.
/// `Ok(None)` محدد تجميلي عادي، `Err` إجرائية غير
/// مدعومة أو صيغة فاسدة فتُعدّ unsupported ظاهرة.
fn parse_has_text(selector: &str) -> Result<Option<ProceduralRule>, ()> {
    const UNSUPPORTED: &[&str] = &[
        ":xpath(",
        ":upward(",
        ":style(",
        ":remove()",
        ":matches-css",
        ":watch-attr",
        ":nth-ancestor",
        ":min-text-length",
        ":others(",
        ":has-text-length",
    ];
    if UNSUPPORTED.iter().any(|m| selector.contains(m)) {
        return Err(());
    }
    for marker in [":has-text(", ":contains("] {
        if let Some(pos) = selector.find(marker) {
            let base = selector[..pos].trim();
            let rest = &selector[pos + marker.len()..];
            let Some(arg) = rest.strip_suffix(')') else {
                return Err(());
            };
            // نص مقتبس أو عارٍ؛ أقواس/فواصل داخلية غير
            // مقتبسة صيغة ملتبسة فلا تنفيذ نصفي.
            let arg = arg.trim();
            let text = if arg.len() >= 2
                && ((arg.starts_with('"') && arg.ends_with('"'))
                    || (arg.starts_with('\'') && arg.ends_with('\'')))
            {
                &arg[1..arg.len() - 1]
            } else {
                arg
            };
            if base.is_empty()
                || text.is_empty()
                || text.chars().any(|c| c.is_control())
                || base.contains(":has-text(")
                || base.contains(":contains(")
            {
                return Err(());
            }
            return Ok(Some(ProceduralRule {
                base_selector: base.to_string(),
                has_text: text.to_string(),
            }));
        }
    }
    Ok(None)
}

/// حذف بارامترات استعلام بأسماء (بديل `*` مسموح، حساسية
/// حالة الاسم كما ورد) مع إبقاء البقية والجزء `#…`.
/// `None` إن لم يتغير الرابط.
fn strip_query_params(url: &str, names: &[String], exceptions: &[String]) -> Option<String> {
    let (before_frag, frag) = match url.split_once('#') {
        Some((b, f)) => (b, Some(f)),
        None => (url, None),
    };
    let (base, query) = before_frag.split_once('?')?;
    if query.is_empty() {
        return None;
    }
    // ~اسم: احذف كل البارامترات إلا المطابق (دلالة
    // uBlock/AdGuard، وحدة Sol بمراجعة Muse واختبار).
    let tilde: Vec<&str> = names.iter().filter_map(|n| n.strip_prefix('~')).collect();
    let kept: Vec<&str> = query
        .split('&')
        .filter(|pair| {
            if pair.is_empty() {
                // قطعة فارغة تبقى إلا إن طابقها نمط حذف
                // شامل (*)؛ ~ وحده لا يحذفها.
                return !names
                    .iter()
                    .filter(|n| !n.starts_with('~'))
                    .any(|pat| wildcard_match(pat, ""));
            }
            let name = pair.split('=').next().unwrap_or("").to_lowercase();
            // استثناء @@…$removeparam يبقي البارامتر ولو
            // طابق نمط حذف أوسع (utm_* مقابل utm_source).
            exceptions.iter().any(|pat| wildcard_match(pat, &name))
                || ((tilde.is_empty() || tilde.iter().any(|pat| wildcard_match(pat, &name)))
                    && !names
                        .iter()
                        .filter(|n| !n.starts_with('~'))
                        .any(|pat| wildcard_match(pat, &name)))
        })
        .collect();
    if kept.len() == query.split('&').count() {
        return None;
    }
    let mut out = base.to_string();
    if !kept.is_empty() {
        out.push('?');
        out.push_str(&kept.join("&"));
    }
    if let Some(f) = frag {
        out.push('#');
        out.push_str(f);
    }
    Some(out)
}

/// `(شاملة، مستثناة)`: `~example.com##.x` عام إلا example.com.
fn split_domains(s: &str) -> (Vec<String>, Vec<String>) {
    let mut inc = Vec::new();
    let mut exc = Vec::new();
    for d in s.split(',').map(|d| d.trim()).filter(|d| !d.is_empty()) {
        if let Some(rest) = d.strip_prefix('~') {
            exc.push(rest.to_lowercase());
        } else {
            inc.push(d.to_lowercase());
        }
    }
    (inc, exc)
}

pub fn domains_apply(domains: &[String], excluded: &[String], host: &str) -> bool {
    if excluded.iter().any(|d| host_matches(host, d)) {
        return false;
    }
    domains.is_empty() || domains.iter().any(|d| host_matches(host, d))
}

/// بيانات قائمة وصفية من تعليقاتها الأولى.
pub fn read_list_metadata(text: &str) -> FilterListMetadata {
    let mut meta = FilterListMetadata::default();
    for line in text.lines().take(64) {
        let Some(comment) = line.trim().strip_prefix('!') else {
            continue;
        };
        let Some((key, value)) = comment.split_once(':') else {
            continue;
        };
        let value = value.trim();
        match key.trim().to_lowercase().as_str() {
            "title" if !value.is_empty() => meta.title = Some(value.to_string()),
            "homepage" if !value.is_empty() => meta.homepage = Some(value.to_string()),
            "expires" => {
                // "4 days" / "12 hours" / "1 day (update frequency)"
                let mut parts = value.split_whitespace();
                if let (Some(n), Some(unit)) = (parts.next(), parts.next()) {
                    if let Ok(n) = n.parse::<u32>() {
                        let hours = if unit.starts_with("day") { n * 24 } else { n };
                        meta.expires_hours = u16::try_from(hours).ok();
                    }
                }
            }
            _ => {}
        }
    }
    meta
}

/// مطابقة نمط ABP: `||نطاق^`، `|بداية`، `نهاية|`، `*` بديل،
/// `^` فاصل (غير أبجدي رقمي عدا `_-.%`، أو نهاية النص).
pub fn pattern_matches(pattern: &str, url: &str, match_case: bool) -> bool {
    let (pattern_owned, url_owned);
    let (pattern, url) = if match_case {
        (pattern, url)
    } else {
        pattern_owned = pattern.to_lowercase();
        url_owned = url.to_lowercase();
        (pattern_owned.as_str(), url_owned.as_str())
    };
    if let Some(rest) = pattern.strip_prefix("||") {
        let host = host_of(url);
        // نطاق فيه بديل (||ads*.example^): النطاق حتى ^ أو /
        // كاملًا ببدائله؛ بلا بديل: حتى ^ أو / أو * أو منفذ.
        let segment_end = rest.find(['^', '/']).unwrap_or(rest.len());
        let (domain, tail) = if rest[..segment_end].contains('*') {
            (&rest[..segment_end], &rest[segment_end..])
        } else {
            match rest.find(['^', '/', '*', ':']) {
                Some(i) => (&rest[..i], &rest[i..]),
                None => (rest, ""),
            }
        };
        let domain_l = domain.to_lowercase();
        let host_ok = if domain_l.contains('*') {
            // ||ads*.example^ : بديل داخل النطاق، على المضيف
            // أو أي لاحقة منه.
            let mut suffix = host.as_str();
            loop {
                if wildcard_match(&domain_l, suffix) {
                    break true;
                }
                match suffix.split_once('.') {
                    Some((_, rest)) => suffix = rest,
                    None => break false,
                }
            }
        } else {
            host_matches(&host, &domain_l)
        };
        if !host_ok {
            return false;
        }
        if tail.is_empty() || tail == "^" {
            return true;
        }
        // بقية الرابط بعد المضيف (منفذ/مسار/استعلام).
        let host_end = url.find(&host).map(|i| i + host.len()).unwrap_or(0);
        let remainder = &url[host_end..];
        if let Some(after_caret) = tail.strip_prefix('^') {
            // ||example.com^/ads : ^ فاصل قبل المسار؛ المنفذ
            // إن وجد يُتخطى لأنه فاصل أيضًا.
            let path = match remainder.find('/') {
                Some(i) => &remainder[i..],
                None => "",
            };
            return wildcard_match(&format!("{after_caret}*"), path)
                || wildcard_match(after_caret, path);
        }
        if tail.starts_with('/') {
            // ذيل مسار: يطابق المسار وحده، والمنفذ قبله
            // لا يكسره (||localhost/tracker.js^ على :18765).
            let path = match remainder.find('/') {
                Some(i) => &remainder[i..],
                None => "/",
            };
            return wildcard_match(&format!("{tail}*"), path) || wildcard_match(tail, path);
        }
        // ذيل * أو :منفذ — يطابق البقية كما هي.
        let remainder = if remainder.is_empty() { "/" } else { remainder };
        return wildcard_match(&format!("{tail}*"), remainder) || wildcard_match(tail, remainder);
    }
    if let Some(rest) = pattern.strip_prefix('|') {
        return match rest.strip_suffix('|') {
            Some(body) => wildcard_match(body, url),
            None => wildcard_match(&format!("{rest}*"), url),
        };
    }
    if let Some(body) = pattern.strip_suffix('|') {
        return wildcard_match(&format!("*{body}"), url);
    }
    wildcard_match(&format!("*{pattern}*"), url)
}

/// مطابقة كاملة بنمط `*`/`^` (برمجة ديناميكية على الحروف).
fn wildcard_match(pattern: &str, text: &str) -> bool {
    // ^ أخيرة = فاصل ثم أي شيء (||example.com^ دلالتها).
    let pattern_owned;
    let pattern = if pattern.ends_with('^') && !pattern.ends_with("^^") {
        pattern_owned = format!("{pattern}*");
        pattern_owned.as_str()
    } else {
        pattern
    };
    let p: Vec<char> = pattern.chars().collect();
    let t: Vec<char> = text.chars().collect();
    // dp[i] = أول i حرف نمط طابقت النص حتى الموضع الحالي.
    let mut dp = vec![false; p.len() + 1];
    dp[0] = true;
    for i in 1..=p.len() {
        dp[i] = dp[i - 1] && (p[i - 1] == '*' || p[i - 1] == '^');
    }
    for tc in &t {
        let mut prev = dp[0];
        dp[0] = false;
        for i in 1..=p.len() {
            let cur = dp[i];
            dp[i] = match p[i - 1] {
                '*' => dp[i] || dp[i - 1],
                '^' => prev && is_separator(*tc),
                pc => prev && pc == *tc,
            };
            prev = cur;
        }
    }
    // ^ أو * أخيرة تطابق نهاية النص أيضًا.
    for i in 1..=p.len() {
        if p[i - 1] == '*' || p[i - 1] == '^' {
            dp[i] = dp[i] || dp[i - 1];
        }
    }
    dp[p.len()]
}

fn is_separator(c: char) -> bool {
    !(c.is_alphanumeric() || matches!(c, '_' | '-' | '.' | '%'))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cname::MapCnameResolver;

    const FP: &str = "https://news.example/article";
    fn engine(text: &str) -> Engine {
        Engine::with_rules(text)
    }
    fn blocked(e: &Engine, url: &str) -> bool {
        e.check(url, FP, ResourceType::Script).matched
    }

    #[test]
    fn domain_anchor_and_separator() {
        let e = engine("||tracker.example^\n");
        assert!(blocked(&e, "https://tracker.example/x.js"));
        assert!(blocked(&e, "https://sub.tracker.example/x.js"));
        assert!(blocked(&e, "https://tracker.example:8443/x.js"));
        assert!(!blocked(&e, "https://nottracker.example/x.js"));
        assert!(!blocked(&e, "https://tracker.example.evil.com/x.js"));
        assert!(!blocked(&e, "https://news.example/?u=tracker.example"));
        let e = engine("||localhost/tracker.js^$third-party\n");
        assert!(
            e.check(
                "http://localhost:18765/tracker.js",
                "http://127.0.0.1:18765/",
                ResourceType::Script
            )
            .matched
        );
    }

    #[test]
    fn anchors_wildcards_and_path() {
        let e = engine("||ads.example/banner/*\n|https://exact.example/a.js|\n/blocked-tracker*\n");
        assert!(blocked(&e, "https://ads.example/banner/1.js"));
        assert!(!blocked(&e, "https://ads.example/other/1.js"));
        assert!(blocked(&e, "https://exact.example/a.js"));
        assert!(!blocked(&e, "https://exact.example/a.js?v=2"));
        assert!(blocked(&e, "https://news.example/blocked-tracker-9.js"));
        let r = e.check(
            "https://news.example/blocked-tracker-9.js",
            FP,
            ResourceType::Script,
        );
        assert!(r.path_pattern_matched);
    }

    #[test]
    fn exception_and_important() {
        let e = engine("||tracker.example^\n@@||tracker.example/allowed^\n||imp.example^$important\n@@||imp.example^\n");
        assert!(blocked(&e, "https://tracker.example/x.js"));
        let r = e.check(
            "https://tracker.example/allowed/x.js",
            FP,
            ResourceType::Script,
        );
        assert!(!r.matched && r.has_exception && r.exception_filter.is_some());
        // important يغلب الاستثناء (حتى $important منه).
        let r = e.check("https://imp.example/x.js", FP, ResourceType::Script);
        assert!(r.matched && r.important);
    }

    #[test]
    fn options_party_type_domain_method() {
        let e = engine(
            "||a.example^$third-party,script\n||b.example^$~image\n||c.example^$domain=news.example|~blog.example\n||d.example^$method=post\n||e.example^$to=e.example,from=news.example\n",
        );
        assert!(blocked(&e, "https://a.example/x.js"));
        assert!(
            !e.check("https://a.example/x.png", FP, ResourceType::Image)
                .matched
        );
        assert!(
            !e.check(
                "https://a.example/x.js",
                "https://a.example/",
                ResourceType::Script
            )
            .matched
        );
        assert!(blocked(&e, "https://b.example/x.js"));
        assert!(
            !e.check("https://b.example/x.png", FP, ResourceType::Image)
                .matched
        );
        assert!(blocked(&e, "https://c.example/x.js"));
        assert!(
            !e.check(
                "https://c.example/x.js",
                "https://blog.example/",
                ResourceType::Script
            )
            .matched
        );
        assert!(!blocked(&e, "https://d.example/x.js")); // بلا method
        let post =
            Request::new("https://d.example/x.js", FP, ResourceType::Script).with_method("POST");
        assert!(e.check_request(&post).matched);
        assert!(blocked(&e, "https://e.example/x.js"));
        assert!(
            !e.check(
                "https://e.example/x.js",
                "https://other.example/",
                ResourceType::Script
            )
            .matched
        );
    }

    #[test]
    fn unsupported_skipped_visibly_regex_supported() {
        // TEAM9: redirect وregex صارا منفذين؛ csp وregex
        // بمرجع خلفي يبقيان unsupported ظاهرين.
        let e = engine("||a.example^$redirect=noop.js\n||b.example^$csp=script-src 'none'\n/ad[0-9]+/\n/(x)\\1/\n||ok.example^\n");
        let s = e.stats();
        assert_eq!(s.network_rules, 3, "stats={s:?}");
        assert_eq!(s.regex_rules, 1);
        assert_eq!(s.redirect_rules, 1);
        assert!(s.unsupported_lines >= 2, "stats={s:?}");
        assert!(blocked(&e, "https://news.example/ad42.js"));
        assert!(blocked(&e, "https://ok.example/x.js"));
    }

    #[test]
    fn regex_rule_options_exception_case() {
        let e = engine("/track(er)?\\.js/$script\n@@/allowed-track\\.js/\n/Ads\\//\n");
        assert!(blocked(&e, "https://x.example/tracker.js"));
        assert!(
            !e.check("https://x.example/tracker.png", FP, ResourceType::Image)
                .matched
        );
        assert!(!blocked(&e, "https://x.example/allowed-track.js"));
        // بلا match-case: غير حساس.
        assert!(blocked(&e, "https://x.example/ads/banner"));
        let e = engine("/Ads\\//$match-case\n");
        assert!(!blocked(&e, "https://x.example/ads/banner"));
        assert!(blocked(&e, "https://x.example/Ads/banner"));
    }

    #[test]
    fn redirect_and_redirect_rule_semantics() {
        let e = engine("||ads.example^$redirect=noop.js\n||both.example^\n||both.example^$redirect-rule=1x1.gif\n||only-rule.example^$redirect-rule=noop.js\n@@||ads.example/allowed^\n");
        let r = e.check("https://ads.example/x.js", FP, ResourceType::Script);
        assert!(r.matched);
        assert_eq!(r.redirect.as_deref(), Some("noop.js"));
        // استثناء يلغي redirect غير important.
        let r = e.check("https://ads.example/allowed/x.js", FP, ResourceType::Script);
        assert!(!r.matched && r.redirect.is_none());
        // redirect-rule مع قاعدة حاجبة: يحجب ويحمل المورد.
        let r = e.check("https://both.example/x.js", FP, ResourceType::Script);
        assert!(r.matched);
        assert_eq!(r.redirect.as_deref(), Some("1x1.gif"));
        // redirect-rule وحده لا يحسم.
        let r = e.check("https://only-rule.example/x.js", FP, ResourceType::Script);
        assert!(!r.matched && r.redirect.is_none());
    }

    #[test]
    fn removeparam_rewrites_without_blocking() {
        let e = engine("||news.example^$removeparam=utm_*\n||news.example^$removeparam=fbclid\n");
        let r = e.check(
            "https://news.example/a?utm_source=x&id=7&fbclid=y#top",
            FP,
            ResourceType::Document,
        );
        assert!(!r.matched);
        assert_eq!(
            r.rewritten_url.as_deref(),
            Some("https://news.example/a?id=7#top")
        );
        let r = e.check("https://news.example/a?id=7", FP, ResourceType::Document);
        assert_eq!(r.rewritten_url, None);
        // صيغة regex للاسم غير منفذة ظاهرة.
        let e = engine("||a.example^$removeparam=/utm_.*/\n");
        assert_eq!(e.stats().unsupported_lines, 1);
    }

    #[test]
    fn redirect_removeparam_exceptions_are_scoped() {
        // TEAM10: @@…$removeparam يبقي بارامترًا بعينه
        // ولا يفتح حجبًا عاديًا؛ @@…$redirect يلغي موردًا
        // بعينه ولا يفتح حجبًا عاديًا كذلك.
        let e = engine(
            "||news.example^$removeparam=utm_*\n@@||news.example^$removeparam=utm_source\n||ads.example^$redirect=noop.js\n@@||ads.example^$redirect=noop.js\n||both.example^\n||both.example^$redirect=noop.js\n@@||both.example^$redirect=noop.js\n",
        );
        let r = e.check(
            "https://news.example/a?utm_source=x&utm_medium=y&id=7",
            FP,
            ResourceType::Document,
        );
        assert_eq!(
            r.rewritten_url.as_deref(),
            Some("https://news.example/a?utm_source=x&id=7")
        );
        let r = e.check("https://ads.example/x.js", FP, ResourceType::Script);
        assert!(!r.matched && r.redirect.is_none(), "{r:?}");
        // قاعدة حاجبة عادية تبقى رغم استثناء redirect.
        let r = e.check("https://both.example/x.js", FP, ResourceType::Script);
        assert!(r.matched && r.redirect.is_none(), "{r:?}");
    }

    #[test]
    fn cname_canonical_removeparam_rewrites_original_url() {
        let e = engine("||tracker.example^$removeparam=uid\n");
        let resolver = MapCnameResolver::from_pairs([("cdn.news.example", "tracker.example")]);
        let req = Request::new(
            "https://cdn.news.example:8443/t.js?uid=9&keep=1",
            FP,
            ResourceType::Script,
        );
        let r = e.check_with_cname(&req, &resolver);
        assert!(r.uncloaked && !r.result.matched);
        assert_eq!(
            r.result.rewritten_url.as_deref(),
            Some("https://cdn.news.example:8443/t.js?keep=1")
        );
    }

    #[test]
    fn procedural_has_text_supported_others_unsupported() {
        let e = engine("news.example##.ad:has-text(Sponsored)\n##.promo:contains(Ad)\nnews.example#@#.ad:has-text(Sponsored)\nother.example##.ad:has-text(Sponsored)\n##.x:xpath(//div)\n##.y:upward(2)\n");
        let rules = e.procedural_rules("other.example");
        assert_eq!(rules.len(), 2, "{rules:?}");
        assert_eq!(rules[0].base_selector, ".promo");
        assert_eq!(rules[1].has_text, "Sponsored");
        // استثناء news يسقط قاعدتها ويبقي العامة.
        assert_eq!(e.procedural_rules("news.example").len(), 1);
        // الإجرائية لا تتسرب لمحددات CSS.
        assert!(e.cosmetic_selectors("other.example").is_empty());
        assert_eq!(e.stats().procedural_rules, 4);
        assert_eq!(e.stats().unsupported_lines, 2);
    }

    #[test]
    fn badfilter_cancels_before_and_after() {
        let e =
            engine("||a.example^\n||a.example^$badfilter\n||b.example^$badfilter\n||b.example^\n");
        assert!(!blocked(&e, "https://a.example/x.js"));
        assert!(!blocked(&e, "https://b.example/x.js"));
        assert_eq!(e.stats().badfiltered_rules, 2);
    }

    #[test]
    fn match_case_option() {
        let e = engine("/Ads/Banner*$match-case\n");
        assert!(blocked(&e, "https://news.example/Ads/Banner1.js"));
        assert!(!blocked(&e, "https://news.example/ads/banner1.js"));
    }

    #[test]
    fn cosmetic_generic_specific_exception_generichide() {
        let e = engine("##.ad-box\n##.promo\nnews.example##.local-ad\n~news.example##.not-here\n##.promo\n#@#.promo\n@@||quiet.example^$generichide\n@@||silent.example^$specifichide\nquiet.example##.local-ad\nsilent.example##.local-ad\n");
        let sel = e.cosmetic_selectors("news.example");
        assert!(sel.contains(&".ad-box".to_string()));
        assert!(sel.contains(&".local-ad".to_string()));
        assert!(!sel.contains(&".promo".to_string()));
        assert!(!sel.contains(&".not-here".to_string()));
        assert_eq!(e.cosmetic_selectors("quiet.example"), vec![".local-ad"]);
        assert!(e.cosmetic_selectors("silent.example").is_empty());
        assert_eq!(
            e.hidden_class_id_selectors(&["ad-box", "promo"], &[], &[]),
            vec![".ad-box"]
        );
    }

    #[test]
    fn scriptlets_and_exception() {
        let e = engine("news.example##+js(set-constant, adBlocked, true)\n##+js(noeval)\nnews.example#@#+js(noeval)\n");
        let names: Vec<&str> = e
            .scriptlets_for("news.example")
            .iter()
            .map(|s| s.name.as_str())
            .collect();
        assert_eq!(names, vec!["set-constant"]);
        assert_eq!(e.scriptlets_for("other.example").len(), 1);
    }

    #[test]
    fn metadata_and_serialize_round_trip() {
        let text = "! Title: My List\n! Homepage: https://example.org/list\n! Expires: 4 days\n||tracker.example^\n##.ad-box\n";
        let e = engine(text);
        assert_eq!(e.metadata().title.as_deref(), Some("My List"));
        assert_eq!(e.metadata().expires_hours, Some(96));
        let e2 = Engine::deserialize_rules(&e.serialize_rules());
        assert!(blocked(&e2, "https://tracker.example/x.js"));
        assert_eq!(e2.cosmetic_selectors("news.example"), vec![".ad-box"]);
    }

    #[test]
    fn cname_uncloaking_blocks_first_party_alias() {
        let e = engine("||tracker.example^\n");
        let resolver = MapCnameResolver::from_pairs([("cdn.news.example", "tracker.example")]);
        let req = Request::new("https://cdn.news.example/t.js", FP, ResourceType::Script);
        // بلا فك: طرف أول ظاهريًا، لا قاعدة تطابقه.
        assert!(!e.check_request(&req).matched);
        let r = e.check_with_cname(&req, &resolver);
        assert!(r.result.matched && r.uncloaked);
        assert_eq!(r.chain.canonical, "tracker.example");
        assert_eq!(
            r.canonical_url.as_deref(),
            Some("https://tracker.example/t.js")
        );
    }

    #[test]
    fn cname_noop_same_registrable_and_exception_on_canonical() {
        let e = engine("||tracker.example^\n@@||tracker.example/allowed^\n");
        let req = Request::new("https://cdn.news.example/t.js", FP, ResourceType::Script);
        // حلّال فارغ: لا فكّ، لا حجب — لا ادعاء DNS.
        let r = e.check_with_cname(&req, &crate::cname::NoopCnameResolver);
        assert!(!r.result.matched && !r.uncloaked);
        // هدف داخل نفس النطاق القابل للتسجيل: ليس إخفاء متعقب.
        let same = MapCnameResolver::from_pairs([("cdn.news.example", "static.news.example")]);
        assert!(!e.check_with_cname(&req, &same).uncloaked);
        // استثناء على الكنسي يسري بعد الفك.
        let resolver = MapCnameResolver::from_pairs([("cdn.news.example", "tracker.example")]);
        let allowed = Request::new(
            "https://cdn.news.example/allowed/t.js",
            FP,
            ResourceType::Script,
        );
        assert!(!e.check_with_cname(&allowed, &resolver).result.matched);
        // حلقة CNAME لا تُبنى عليها قرارات.
        let loopy = MapCnameResolver::from_pairs([
            ("cdn.news.example", "x.vendor.example"),
            ("x.vendor.example", "cdn.news.example"),
        ]);
        let r = e.check_with_cname(&req, &loopy);
        assert!(!r.result.matched && !r.uncloaked);
    }

    #[test]
    fn domain_index_keeps_decisions() {
        // قواعد مفهرسة كثيرة + عامة + استثناء: القرار كما
        // المسح الكامل، والمفهرس لا يسرّب لنطاق شبيه.
        let mut text = String::new();
        for i in 0..500 {
            text += &format!("||tracker{i}.example^\n");
        }
        text += "||tracker42.example/allowed^\n@@||tracker42.example/allowed^\n/blocked-tracker*\n||ads*.example^\n";
        let e = engine(&text);
        assert!(blocked(&e, "https://sub.tracker42.example/x.js"));
        assert!(!blocked(&e, "https://tracker42.example/allowed/x.js"));
        assert!(!blocked(&e, "https://nottracker42.example/x.js"));
        assert!(blocked(&e, "https://news.example/blocked-tracker-1.js"));
        assert!(blocked(&e, "https://ads9.example/x.js"));
        assert!(!blocked(&e, "https://unrelated.example/x.js"));
    }

    #[test]
    fn cosmetic_selector_injection_rejected() {
        let e = engine("##.a}body{display:block\n##.fine\n");
        assert_eq!(e.cosmetic_selectors("news.example"), vec![".fine"]);
        assert_eq!(e.stats().skipped_lines, 1);
    }

    // وحدة Sol (مراجعة Muse): تثبيت دلالة strip_query_params الحالية.
    #[test]
    fn strip_query_params_lowercases_names_and_preserves_empty_segments() {
        let names: Vec<String> = ["utm_*"].iter().map(|s| s.to_string()).collect();
        let exceptions: Vec<String> = ["utm_keep"].iter().map(|s| s.to_string()).collect();

        assert_eq!(
            super::strip_query_params(
                "https://example.com/?keep=1&&UTM_SOURCE=ads&tail=2",
                &names,
                &exceptions,
            ),
            Some("https://example.com/?keep=1&&tail=2".to_string()),
        );
    }

    #[test]
    fn strip_query_params_returns_none_when_unchanged() {
        let names: Vec<String> = ["utm_*"].iter().map(|s| s.to_string()).collect();
        let exceptions: Vec<String> = ["utm_keep"].iter().map(|s| s.to_string()).collect();

        for url in [
            "https://example.com/?keep=1#fragment",
            "https://example.com/?utm_keep=1#fragment",
            "https://example.com/?",
            "https://example.com/#fragment",
        ] {
            assert_eq!(
                super::strip_query_params(url, &names, &exceptions),
                None,
                "URL should remain unchanged: {}",
                url,
            );
        }
    }

    #[test]
    fn strip_query_params_honors_exceptions_preserves_fragment_and_removes_empty_query() {
        let names: Vec<String> = ["utm_*"].iter().map(|s| s.to_string()).collect();
        let exceptions: Vec<String> = ["utm_keep"].iter().map(|s| s.to_string()).collect();

        assert_eq!(
            super::strip_query_params(
                "https://example.com/?utm_source=ads&utm_keep=1#fragment",
                &names,
                &exceptions,
            ),
            Some("https://example.com/?utm_keep=1#fragment".to_string()),
        );

        assert_eq!(
            super::strip_query_params(
                "https://example.com/?utm_source=ads&utm_medium=email#fragment",
                &names,
                &exceptions,
            ),
            Some("https://example.com/#fragment".to_string()),
        );
    }

    // اختبارات عدائية كتبها DeepSeek TokenRouter مفتاح ثانٍ deepseek/deepseek-v4.1-flash-1214-free، تحقق Muse حرفيًا
    // وشغّلها قبل الدمج (docs/DEEPSEEK-ONYX-RUST-AR.md).
    #[test]
    fn ds_r2_exception_beats_broad_wildcard_and_parses_pairs() {
        let url = "https://example.com/p?UTM_SOURCE=a&utm_medium=b&ref=x=y&flag&utm_campaign=#frag";
        let names = vec!["utm_*".to_string(), "ref".to_string(), "flag".to_string()];
        let exceptions = vec!["utm_source".to_string()];

        let out = strip_query_params(url, &names, &exceptions);

        assert_eq!(
            out,
            Some("https://example.com/p?UTM_SOURCE=a#frag".to_string())
        );
    }

    #[test]
    fn ds_r2_unicode_star_and_trailing_caret_patterns() {
        let url = "https://h.test/q?ÜMLAUT=1&foo=2&foobar=3&x=4#z";
        let names = vec!["ümlaut".to_string(), "foo^".to_string(), "x*".to_string()];
        let exceptions: Vec<String> = Vec::new();

        let out = strip_query_params(url, &names, &exceptions);

        assert_eq!(out, Some("https://h.test/q?foobar=3#z".to_string()));
    }

    #[test]
    fn ds_r2_none_returns_and_empty_segments_with_wildcard() {
        let names = vec!["z*".to_string()];
        let exceptions: Vec<String> = Vec::new();

        assert_eq!(
            strip_query_params("https://h/p?a=1&&b=2&#f", &names, &exceptions),
            None
        );
        assert_eq!(
            strip_query_params("https://h/p?a=1#f", &names, &exceptions),
            None
        );
        assert_eq!(
            strip_query_params("https://h/p?", &names, &exceptions),
            None
        );
        assert_eq!(
            strip_query_params("https://h/p#f", &names, &exceptions),
            None
        );

        let star = vec!["*".to_string()];
        assert_eq!(
            strip_query_params("https://h/p?a=1&&b=2&#f", &star, &exceptions),
            Some("https://h/p#f".to_string())
        );
    }
    #[test]
    fn removeparam_tilde_keeps_only_named() {
        // وحدة Sol بمراجعة Muse: ~name يحذف الكل إلا المطابق.
        let e = engine("||news.example^$removeparam=~keep\n");
        let r = e.check(
            "https://news.example/?a=1&KEEP=2&b=3",
            FP,
            ResourceType::Document,
        );
        assert_eq!(
            r.rewritten_url.as_deref(),
            Some("https://news.example/?KEEP=2")
        );
        let e2 = engine("||news.example^$removeparam=~utm_*\n");
        let r2 = e2.check(
            "https://news.example/?x=1&&utm_source=a",
            FP,
            ResourceType::Document,
        );
        assert_eq!(
            r2.rewritten_url.as_deref(),
            Some("https://news.example/?&utm_source=a")
        );
    }

    #[test]
    fn team12_all_collapse_elemhide_and_hosts_format() {
        // $all يحجب كل نوع (كان يسقط unsupported فتمر الإعلانات).
        let e = engine("||ads.example^$all\n||pix.example^$collapse,image\n");
        assert_eq!(e.stats().unsupported_lines, 0);
        for t in [
            ResourceType::Script,
            ResourceType::Image,
            ResourceType::XmlHttpRequest,
            ResourceType::SubDocument,
        ] {
            assert!(e.check("https://ads.example/x", FP, t).matched, "{t:?}");
        }
        assert!(
            e.check("https://pix.example/a.png", FP, ResourceType::Image)
                .matched
        );
        // $elemhide على استثناء يطفئ التجميل كله للموقع.
        let e = engine("##.ad-box\nexample.com##.promo\n@@||example.com^$elemhide\n");
        assert!(e.cosmetic_selectors("example.com").is_empty());
        assert_eq!(e.cosmetic_selectors("other.example"), vec![".ad-box"]);
        // generichide على قاعدة حاجبة: unsupported ظاهر لا صامت.
        let e = engine("||ads.example^$generichide\n");
        assert_eq!(e.stats().unsupported_lines, 1);
        assert_eq!(e.stats().network_rules, 0);
        // صيغة hosts: حجب فعلي، وأسماء محلية بلا قاعدة.
        let e = engine(
            "0.0.0.0 ads.tracker.example # تعليق\n127.0.0.1 localhost\n0.0.0.0 a.example b.example\n",
        );
        assert_eq!(e.stats().network_rules, 3);
        assert_eq!(e.stats().skipped_lines, 0);
        assert!(blocked(&e, "https://ads.tracker.example/x.js"));
        assert!(blocked(&e, "https://sub.b.example/x.js"));
        assert!(!blocked(&e, "https://localhost/x.js"));
        // سطر hosts فاسد الاسم: تخطي ظاهر.
        let e = engine("0.0.0.0 not a domain!!\n");
        assert_eq!(e.stats().skipped_lines, 1);
    }

    #[test]
    fn team12_scriptlet_exception_is_arg_specific() {
        let e = engine(
            "example.com##+js(set-constant, adBlocked, true)\n\
             example.com##+js(set-constant, canShowAds, false)\n\
             example.com#@#+js(set-constant, adBlocked, true)\n",
        );
        let live = e.scriptlets_for("example.com");
        assert_eq!(live.len(), 1);
        assert_eq!(live[0].args, vec!["canShowAds", "false"]);
        // استثناء بلا وسائط يلغي الاسم كله كما قبل.
        let e = engine("example.com##+js(noeval)\nexample.com#@#+js(noeval)\n");
        assert!(e.scriptlets_for("example.com").is_empty());
    }

    #[test]
    fn team12_ping_object_websocket_types_match_only_their_type() {
        let e = engine("/ping-track*$ping\n/object-track*$object\n/ws-track*$websocket\n");
        assert!(
            e.check("http://127.0.0.1/ping-track", FP, ResourceType::Ping)
                .matched
        );
        assert!(
            e.check(
                "http://127.0.0.1/object-track.swf",
                FP,
                ResourceType::Object
            )
            .matched
        );
        // رابط ws نفسه يطابق قاعدة $websocket.
        assert!(
            e.check("ws://127.0.0.1/ws-track", FP, ResourceType::WebSocket)
                .matched
        );
        assert!(
            e.check("wss://127.0.0.1/ws-track", FP, ResourceType::WebSocket)
                .matched
        );
        // النوع الخاطئ لا يطابق أيًّا منها.
        for url in [
            "http://127.0.0.1/ping-track",
            "http://127.0.0.1/object-track.swf",
            "ws://127.0.0.1/ws-track",
        ] {
            assert!(!e.check(url, FP, ResourceType::Script).matched, "{url}");
            assert!(!e.check(url, FP, ResourceType::Other).matched, "{url}");
        }
    }
}
