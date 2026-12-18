//! مرحلة 3 — Shields فعليًا (منطق نقي مختبر؛ المضيف يطبّقه
//! على طلبات CEF الحقيقية).
//!
//! الدراسة (بند 23، `docs/CORE-STUDY-AR.md` §3): قرار الحجب
//! في Brave: يُحجب إن وُجدت قاعدة important مطابقة، أو قاعدة
//! مطابقة بلا استثناء؛ يوتيوب عدواني دائمًا؛ إعدادات كل موقع
//! في خريطة محتوى بأنواع Shields؛ عدّادات prefs. محرك
//! adblock-rust الأصلي غير متوفر محليًا في بيئتنا (لا في
//! cargo registry cache ولا في الشجرة إلا واجهة cxx في
//! reference)، فلا تنزيل ولا ادعاء: هنا محرك فلاتر ABP
//! فرعي مكتوب عندنا (قواعد شبكية/استثناءات/تجميلية/
//! scriptlets بخيارات third-party وresource-type وimportant
//! وdomain=) فوق قائمة مدمجة من تأليفنا (ترخيصها ترخيص
//! المشروع) + قوائم مستخدم من ملف البروفايل. الفجوة عن
//! adblock-rust وقوائم Brave المجمّعة عيب مرقم في الوثيقة.
//! قيم المستويات من `crates/shields` المنسوخ كما هي.
//!
//! فريق C6-SHIELDS (2026-12-18، `docs/TEAM6-SHIELDS-AR.md`):
//! إعدادات كل موقع لم تعد نموذجًا موازيًا يرث من النطاق الأب؛
//! `SiteSettings` مخزن content-settings صغير ينفّذ خطط الكتابة
//! `WritePlan` من `crates/shields::site` المترجمة ويقرأ بدوالها
//! (`get_*_control_type`/`is_brave_shields_enabled`/
//! `get_farbling_level`/`should_upgrade_to_https`...). الافتراضيات
//! كما Brave: بصمة Standard (`ControlType::Default`، farbling
//! Balanced) لا Strict، وتجميل ثلاثي الحالات افتراضيه
//! `BlockThirdParty` مربوط بمستوى الإعلانات. حدّان صريحان:
//! CNAME uncloaking يحتاج حل DNS من طبقة الشبكة (غير موجود هنا)،
//! و`crates/adblock` هيكل `not-started` وليس dependency في shell
//! ولا نملك تعديل Cargo — فمحرك ABP الفرعي باقٍ بحدوده الموثقة.

use std::collections::{BTreeSet, HashMap};

use onyx_rust_shields::site::{
    get_ad_control_type, get_cookie_control_type, get_cosmetic_filtering_control_type,
    get_domain_blocking_type, get_farbling_level, get_fingerprinting_control_type,
    get_https_upgrade_control_type, get_no_script_control_type, is_brave_shields_enabled,
    is_first_party_cosmetic_filtering_enabled, is_show_strict_fingerprinting_mode_enabled,
    reset_shields_settings_for_site, set_ad_control_type, set_brave_shields_enabled,
    set_cookie_control_type, set_cosmetic_filtering_control_type, set_fingerprinting_control_type,
    set_https_upgrade_control_type, set_no_script_control_type, should_do_reduce_language,
    should_force_https, should_upgrade_to_https, ContentSetting, CookieControlsMode,
    CookieDefaults, CookieRuleLookup, CosmeticFilteringP3aInputs, DomainBlockingInputs,
    DomainBlockingType, FingerprintingP3aInputs, HttpsUpgradeInputs, ReduceLanguageInputs,
    SettingAction, SettingTarget, SiteUrl, WritePlan,
};
use onyx_rust_shields::{
    AdBlockMode, AutoShredMode, AutoShredSetting, ControlType, CookieBlockMode,
    CosmeticFilteringSetting, FarblingLevel, FingerprintMode, HttpsUpgradeMode, SettingValue,
    ShieldsContentType, ShieldsSetting, StoredSetting,
};

/// نوع مورد الطلب (أسماء خيارات ABP).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResourceType {
    Script,
    Image,
    Stylesheet,
    XmlHttpRequest,
    SubDocument,
    Font,
    Media,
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
            ResourceType::Font => "font",
            ResourceType::Media => "media",
            ResourceType::Other => "other",
        }
    }
}

/// مضيف رابط (بلا منفذ/مسار)، حروف صغيرة.
pub fn host_of(url: &str) -> String {
    let after = url.split("://").nth(1).unwrap_or(url);
    let authority = after.split(['/', '?', '#']).next().unwrap_or("");
    // userinfo@host و[IPv6]:port (S23-05)
    let hostport = authority.rsplit('@').next().unwrap_or("");
    if let Some(rest) = hostport.strip_prefix('[') {
        return rest.split(']').next().unwrap_or("").to_lowercase();
    }
    hostport.split(':').next().unwrap_or("").to_lowercase()
}
pub fn is_ip_host(host: &str) -> bool {
    host.contains(':')
        || (!host.is_empty()
            && host
                .split('.')
                .all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit())))
}

/// نطاق قابل للتسجيل تقريبيًا (آخر مقطعين؛ بلا قائمة PSL —
/// عيب موثق: co.uk وأمثالها تُحسب خطأ).
pub fn registrable(host: &str) -> String {
    // IP/localhost طرف بذاته؛ 127.0.0.1 و192.168.0.1 ليسا
    // طرفًا واحدًا (S23-06).
    if is_ip_host(host) || host == "localhost" || !host.contains('.') {
        return host.to_string();
    }
    let parts: Vec<&str> = host.split('.').filter(|p| !p.is_empty()).collect();
    if parts.len() <= 2 {
        host.to_string()
    } else {
        parts[parts.len() - 2..].join(".")
    }
}
pub fn is_third_party(request_url: &str, first_party_url: &str) -> bool {
    let a = registrable(&host_of(request_url));
    let b = registrable(&host_of(first_party_url));
    !a.is_empty() && !b.is_empty() && a != b
}
fn host_matches(host: &str, domain: &str) -> bool {
    host == domain || host.ends_with(&format!(".{domain}"))
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct NetworkRule {
    /// نمط ABP بعد تجريد || و@@ والخيارات؛ * بديل، ^ فاصل.
    pattern: String,
    exception: bool,
    important: bool,
    third_party_only: bool,
    first_party_only: bool,
    types: Vec<String>,
    domains: Vec<String>,          // domain= : ينطبق على هذه الصفحات فقط
    excluded_domains: Vec<String>, // domain=~x : لا ينطبق عليها
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CosmeticRule {
    pub domains: Vec<String>,          // فارغ = عام
    pub excluded_domains: Vec<String>, // ~domain## : عام إلا هذه
    pub selector: String,
    pub exception: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScriptletRule {
    pub domains: Vec<String>,
    pub excluded_domains: Vec<String>,
    pub name: String,
    pub args: Vec<String>,
}

/// محرك فلاتر فرعي ABP.
#[derive(Debug, Default, Clone)]
pub struct FilterEngine {
    rules: Vec<NetworkRule>,
    pub cosmetic: Vec<CosmeticRule>,
    pub scriptlets: Vec<ScriptletRule>,
    pub skipped_lines: usize,
}

/// قائمة مدمجة من تأليفنا لهذه النواة (أسماء نطاقات متعقبة
/// معروفة علنًا؛ لا نسخ من EasyList — ترخيصها MPL كالمشروع).
/// تُستبدل/تُوسّع بقوائم موثقة الترخيص عند توفر adblock-rust.
pub const BUNDLED_FILTERS: &str = "\
! ONYX RUST bundled filters (authored for this project, MPL-2.0)
||doubleclick.net^
||googlesyndication.com^
||googleadservices.com^
||google-analytics.com^
||googletagmanager.com^
||facebook.net/tr^$third-party
||connect.facebook.net^$third-party
||ads.twitter.com^
||analytics.twitter.com^
||bat.bing.com^
||scorecardresearch.com^
||quantserve.com^
||hotjar.com^$third-party
||fullstory.com^$third-party
||mixpanel.com^$third-party
||segment.io^$third-party
||amplitude.com^$third-party
||criteo.com^
||taboola.com^
||outbrain.com^
||adnxs.com^
||adsrvr.org^
||amazon-adsystem.com^
/ads/banner*$script,image
/blocked-tracker*
##.ad-banner
##.adsbygoogle
##[id^=\"google_ads\"]
##.taboola-widget
youtube.com##.ytp-ad-module
";

impl FilterEngine {
    pub fn bundled() -> Self {
        let mut e = FilterEngine::default();
        e.add_list(BUNDLED_FILTERS);
        e
    }
    pub fn rule_count(&self) -> usize {
        self.rules.len()
    }

    pub fn add_list(&mut self, text: &str) {
        for raw in text.lines() {
            let line = raw.trim();
            if line.is_empty() || line.starts_with('!') || line.starts_with('[') {
                continue;
            }
            if !self.add_line(line) {
                self.skipped_lines += 1;
            }
        }
    }

    fn add_line(&mut self, line: &str) -> bool {
        // scriptlet: domains##+js(name, args...)
        if let Some(pos) = line.find("##+js(") {
            let (domains, excluded_domains) = split_domains(&line[..pos]);
            let inner = line[pos + 6..].trim_end_matches(')');
            let mut parts = inner.split(',').map(|p| p.trim().to_string());
            let Some(name) = parts.next() else {
                return false;
            };
            if name.is_empty() {
                return false;
            }
            self.scriptlets.push(ScriptletRule {
                domains,
                excluded_domains,
                name,
                args: parts.collect(),
            });
            return true;
        }
        // تجميلية: ##selector / #@#selector / domain##selector
        for (sep, exception) in [("#@#", true), ("##", false)] {
            if let Some(pos) = line.find(sep) {
                let selector = line[pos + sep.len()..].trim();
                if selector.is_empty() || selector.starts_with("+js") {
                    return false;
                }
                let (domains, excluded_domains) = split_domains(&line[..pos]);
                self.cosmetic.push(CosmeticRule {
                    domains,
                    excluded_domains,
                    selector: selector.to_string(),
                    exception,
                });
                return true;
            }
        }
        // شبكية
        let (exception, rest) = match line.strip_prefix("@@") {
            Some(r) => (true, r),
            None => (false, line),
        };
        let (pattern, options) = match rest.rsplit_once('$') {
            Some((p, o)) if !o.contains('/') => (p, o),
            _ => (rest, ""),
        };
        if pattern.is_empty() {
            return false;
        }
        let mut rule = NetworkRule {
            pattern: pattern.to_string(),
            exception,
            important: false,
            third_party_only: false,
            first_party_only: false,
            types: Vec::new(),
            domains: Vec::new(),
            excluded_domains: Vec::new(),
        };
        for opt in options.split(',').filter(|o| !o.is_empty()) {
            match opt {
                "important" => rule.important = true,
                "third-party" | "3p" => rule.third_party_only = true,
                "~third-party" | "1p" => rule.first_party_only = true,
                "script" | "image" | "stylesheet" | "xmlhttprequest" | "subdocument" | "font"
                | "media" | "other" => rule.types.push(opt.to_string()),
                _ => {
                    if let Some(d) = opt.strip_prefix("domain=") {
                        for x in d.split('|') {
                            if let Some(rest) = x.strip_prefix('~') {
                                rule.excluded_domains.push(rest.to_lowercase());
                            } else {
                                rule.domains.push(x.to_lowercase());
                            }
                        }
                    } else if opt.starts_with('~')
                        && [
                            "script",
                            "image",
                            "stylesheet",
                            "xmlhttprequest",
                            "subdocument",
                            "font",
                            "media",
                            "other",
                        ]
                        .contains(&&opt[1..])
                    {
                        // نوع مستثنى غير مدعوم: القاعدة كلها تُتخطى
                        // بدل حجب أوسع من قصدها.
                        return false;
                    } else {
                        // خيار مجهول (redirect/csp/rewrite...):
                        // تخطي القاعدة بدل تنفيذ نصفها حجبًا (S23-07).
                        return false;
                    }
                }
            }
        }
        self.rules.push(rule);
        true
    }

    fn rule_applies(
        &self,
        rule: &NetworkRule,
        url: &str,
        first_party_url: &str,
        rtype: ResourceType,
    ) -> bool {
        let third = is_third_party(url, first_party_url);
        if rule.third_party_only && !third {
            return false;
        }
        if rule.first_party_only && third {
            return false;
        }
        if !rule.types.is_empty() && !rule.types.iter().any(|t| t == rtype.option_name()) {
            return false;
        }
        {
            let fp_host = host_of(first_party_url);
            if !domains_apply(&rule.domains, &rule.excluded_domains, &fp_host) {
                return false;
            }
        }
        pattern_matches(&rule.pattern, url)
    }

    /// قرار الحجب كما دراسة §3.2: important يغلب الاستثناء؛
    /// وإلا قاعدة بلا استثناء. الوضع القياسي لا يحجب موارد
    /// الطرف الأول إلا important (تقريب لسلوك Brave القياسي
    /// مقابل العدواني — عيب موثق)، والعدواني يحجب الكل،
    /// ويوتيوب عدواني دائمًا كما الأصل.
    pub fn should_block(
        &self,
        url: &str,
        first_party_url: &str,
        rtype: ResourceType,
        mode: AdBlockMode,
    ) -> bool {
        if mode == AdBlockMode::Allow {
            return false;
        }
        let aggressive = mode == AdBlockMode::Aggressive
            || host_matches(&host_of(first_party_url), "youtube.com");
        let mut matched = false;
        let mut excepted = false;
        let mut important_block = false;
        for rule in &self.rules {
            if !self.rule_applies(rule, url, first_party_url, rtype) {
                continue;
            }
            match (rule.exception, rule.important) {
                // PAR2-09: صيغة المرجع
                // (`brave_ad_block_tp_network_delegate_helper.cc:257`)
                // الحجب إن `did_match_important` أو (قاعدة بلا
                // استثناء)؛ لا أولوية لاستثناء `$important` على
                // حجب important، فالاستثناء — important أو عادي —
                // يلغي القواعد العادية فقط.
                (true, _) => excepted = true,
                (false, true) => important_block = true,
                (false, false) => matched = true,
            }
        }
        if important_block {
            return true;
        }
        if !matched || excepted {
            return false;
        }
        if !aggressive && !is_third_party(url, first_party_url) {
            // قياسي: لا حجب طرف أول (إلا أنماط مسار صريحة
            // كـ/ads/ تُحجب لأنها ليست نطاقًا) — نبسّط: أنماط
            // تبدأ بـ/ تُحجب دائمًا.
            return self.rules.iter().any(|r| {
                !r.exception
                    && r.pattern.starts_with('/')
                    && self.rule_applies(r, url, first_party_url, rtype)
            });
        }
        true
    }

    /// محددات تجميلية منطبقة على مضيف (عام + خاص − استثناءات).
    pub fn cosmetic_selectors(&self, host: &str) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        let mut excepted: Vec<String> = Vec::new();
        for rule in &self.cosmetic {
            let applies = domains_apply(&rule.domains, &rule.excluded_domains, host);
            if !applies {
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

    pub fn scriptlets_for(&self, host: &str) -> Vec<&ScriptletRule> {
        self.scriptlets
            .iter()
            .filter(|r| domains_apply(&r.domains, &r.excluded_domains, host))
            .collect()
    }

    /// JS حقن مبكر: إخفاء تجميلي + scriptlets مدعومة
    /// (set-constant) + GPC. يُحقن قبل سكربتات الصفحة.
    pub fn injection_js(&self, host: &str, gpc: bool, cosmetic: bool) -> String {
        let mut js = String::new();
        if gpc {
            js += "try{Object.defineProperty(navigator,'globalPrivacyControl',{value:true});}catch(e){}\n";
        }
        let selectors = if cosmetic {
            self.cosmetic_selectors(host)
        } else {
            Vec::new()
        };
        if !selectors.is_empty() {
            // الحقن مبكر قبل DOM: نعيد التطبيق عند DOMContentLoaded
            // لأن عنصر style الملحق قبل التحليل قد يُستبدل.
            js += &format!(
                "window.__onyx_selectors={};function __onyxHide(){{try{{if(document.getElementById('onyx-cosmetic'))return;var s=document.createElement('style');s.id='onyx-cosmetic';s.textContent={};(document.head||document.documentElement).appendChild(s);}}catch(e){{}}}}__onyxHide();document.addEventListener('DOMContentLoaded',__onyxHide);\n",
                js_string(&selectors.join(",")),
                js_string(&format!(
                    "{} {{display:none!important}}",
                    selectors.join(",")
                ))
            );
        }
        for sc in if cosmetic {
            self.scriptlets_for(host)
        } else {
            Vec::new()
        } {
            if sc.name == "set-constant" && sc.args.len() >= 2 {
                js += &format!(
                    "try{{Object.defineProperty(window,{0},{{value:{1},writable:false,configurable:true}});window.__onyx_scriptlet={0};}}catch(e){{window.__onyx_scriptlet_error=String(e);}}\n",
                    js_string(&sc.args[0]),
                    js_literal(&sc.args[1])
                );
            }
        }
        js += "window.__onyx_shields_injected=true;\n";
        js
    }

    /// حقن حسب إعدادات موقع محسومة من المخزن المترجم: إطفاء
    /// Shields أو تجميل `Allow` يعني لا محددات/scriptlets،
    /// وGPC يتبع تفعيل Shields للموقع.
    pub fn injection_js_for_site(&self, host: &str, gpc: bool, site: &SiteShields) -> String {
        self.injection_js(host, gpc && site.enabled, site.cosmetic_injection_enabled())
    }
}

/// (شاملة، مستثناة): `~example.com##.x` عام إلا example.com
/// لا العكس (S23-07).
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
fn domains_apply(domains: &[String], excluded: &[String], host: &str) -> bool {
    if excluded.iter().any(|d| host_matches(host, d)) {
        return false;
    }
    domains.is_empty() || domains.iter().any(|d| host_matches(host, d))
}
/// هروب سلسلة JS بصيغة JSON آمنة (لا صيغة Rust Debug).
fn js_string(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out += "\\\"",
            '\\' => out += "\\\\",
            '\n' => out += "\\n",
            '\r' => out += "\\r",
            '\t' => out += "\\t",
            '<' => out += "\\u003c",
            c if (c as u32) < 0x20 => out += &format!("\\u{:04x}", c as u32),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}
fn js_literal(v: &str) -> String {
    match v {
        "true" | "false" | "null" | "undefined" => v.to_string(),
        _ if v.parse::<f64>().is_ok() => v.to_string(),
        _ => js_string(v),
    }
}

/// مطابقة نمط ABP مبسطة: ||نطاق^ ، |بداية، نهاية|، * بديل،
/// ^ فاصل (غير أبجدي رقمي أو نهاية).
pub fn pattern_matches(pattern: &str, url: &str) -> bool {
    let url_l = url.to_lowercase();
    if let Some(rest) = pattern.strip_prefix("||") {
        let host = host_of(url);
        let (domain, tail) = match rest.find(['^', '/', '*']) {
            Some(i) => (&rest[..i], &rest[i..]),
            None => (rest, ""),
        };
        if !host_matches(&host, &domain.to_lowercase()) {
            return false;
        }
        if tail.is_empty() || tail == "^" {
            return true;
        }
        let host_end = url_l.find(&host).map(|i| i + host.len()).unwrap_or(0);
        let path_start = url_l[host_end..]
            .find('/')
            .map(|i| host_end + i)
            .unwrap_or(url_l.len());
        // ||example.com^/ads/* : ^ فاصل قبل المسار.
        let tail = tail.strip_prefix('^').unwrap_or(tail);
        return wildcard_match(&tail.to_lowercase(), &url_l[path_start..]);
    }
    if let Some(rest) = pattern.strip_prefix('|') {
        return wildcard_match(&rest.to_lowercase(), &url_l);
    }
    // نمط جزئي في أي موضع
    wildcard_match(&format!("*{}*", pattern.to_lowercase()), &url_l)
}

fn wildcard_match(pattern: &str, text: &str) -> bool {
    // ^ = فاصل أو نهاية؛ نحوّل لفحص بسيط بتقسيم على *
    let mut pos = 0usize;
    let parts: Vec<&str> = pattern.split('*').collect();
    for (i, part) in parts.iter().enumerate() {
        if part.is_empty() {
            continue;
        }
        if i == 0 && !pattern.starts_with('*') {
            if !separator_match_at(part, text, 0) {
                return false;
            }
            pos = part.chars().filter(|c| *c != '^').count();
            continue;
        }
        // ابحث عن الجزء من pos
        let mut found = None;
        let mut start = pos;
        while start <= text.len() {
            if separator_match_at(part, text, start) {
                found = Some(start);
                break;
            }
            start += text[start..]
                .chars()
                .next()
                .map(|c| c.len_utf8())
                .unwrap_or(1);
        }
        match found {
            Some(s) => pos = s + part.chars().filter(|c| *c != '^').count(),
            None => return false,
        }
    }
    if !pattern.ends_with('*') {
        // آخر جزء يجب أن ينتهي عند نهاية النص (أو ^ أخيرة = فاصل/نهاية)
        let last = parts.last().copied().unwrap_or("");
        if last.ends_with('^') {
            return pos >= text.len() || !text[pos..].chars().next().unwrap().is_alphanumeric();
        }
        return pos == text.len()
            || pattern.contains('*') && pos <= text.len() && {
                // نمط بلا * أخيرة لكن بمطابقة جزئية مغلّفة أصلًا
                true
            };
    }
    true
}
fn separator_match_at(part: &str, text: &str, start: usize) -> bool {
    let mut ti = start;
    for pc in part.chars() {
        if pc == '^' {
            if ti >= text.len() {
                continue;
            }
            let tc = text[ti..].chars().next().unwrap();
            if tc.is_alphanumeric() || tc == '_' || tc == '-' || tc == '.' || tc == '%' {
                return false;
            }
            ti += tc.len_utf8();
        } else {
            if ti >= text.len() || !text[ti..].starts_with(pc) {
                return false;
            }
            ti += pc.len_utf8();
        }
    }
    true
}

/// إعدادات Shields لموقع واحد كما تعرضها اللوحة (منظر محسوم
/// من مخزن content-settings، لا التخزين نفسه). الافتراضيات
/// كما Brave (PAR2-01/02): إعلانات Standard وتجميل
/// `BlockThirdParty` مربوط بها، كوكيز CrossSiteBlocked،
/// HTTPS Standard، بصمة Standard (`ControlType::Default` —
/// farbling Balanced، وStrict مخفي افتراضيًا في المرجع)،
/// NoScript مطفأ، AutoShred `Never`، Reduce Language مفعّل
/// (pref افتراضيه `true` في `RegisterProfilePrefs` بالمرجع).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SiteShields {
    pub enabled: bool,
    pub ads: AdBlockMode,
    pub cookies: CookieBlockMode,
    pub https: HttpsUpgradeMode,
    /// ثلاثي الحالات كما الأصل، لا bool: `Block` عدواني،
    /// `BlockThirdParty` قياسي، `Allow` سماح.
    pub cosmetic: ControlType,
    /// `Default` = Standard، `Block` = Strict، `Allow` = سماح.
    /// `BlockThirdParty` لا ترجعها قراءة الأصل أبدًا وتُطبَّع
    /// إلى `Default` عند الكتابة كما في
    /// `SetFingerprintingControlType` المترجمة.
    pub fingerprint: ControlType,
    pub noscript_blocked: bool,
    pub auto_shred: AutoShredMode,
    /// pref عام للبروفايل (`brave.reduce_language`)، لا إعداد
    /// لكل موقع؛ يظهر هنا لأن اللوحة/القرار يقرآنه مع الموقع.
    pub reduce_language: bool,
}
impl Default for SiteShields {
    fn default() -> Self {
        SiteShields {
            enabled: true,
            ads: AdBlockMode::Standard,
            cookies: CookieBlockMode::CrossSiteBlocked,
            https: HttpsUpgradeMode::StandardMode,
            cosmetic: CosmeticFilteringSetting::DEFAULT,
            fingerprint: ControlType::Default,
            noscript_blocked: false,
            auto_shred: AutoShredSetting::DEFAULT,
            reduce_language: true,
        }
    }
}
impl SiteShields {
    /// ربط التجميل بمستوى الإعلانات كما `SetAdBlockMode` في
    /// `brave_shields_settings_service.cc:125` بالمرجع:
    /// Aggressive=Block، Standard=BlockThirdParty، Allow=Allow.
    pub const fn cosmetic_for_ads_mode(mode: AdBlockMode) -> ControlType {
        match mode {
            AdBlockMode::Aggressive => ControlType::Block,
            AdBlockMode::Standard => ControlType::BlockThirdParty,
            AdBlockMode::Allow => ControlType::Allow,
        }
    }
    pub fn with_ads_mode(mut self, mode: AdBlockMode) -> Self {
        self.ads = mode;
        self.cosmetic = Self::cosmetic_for_ads_mode(mode);
        self
    }
    /// كما `GetFingerprintMode` في خدمة إعدادات المرجع.
    pub const fn fingerprint_mode(self) -> FingerprintMode {
        match self.fingerprint {
            ControlType::Allow => FingerprintMode::AllowMode,
            ControlType::Block => FingerprintMode::StrictMode,
            _ => FingerprintMode::StandardMode,
        }
    }
    /// مستوى farbling بدالة `crates/shields::site` المترجمة
    /// (feature مفعّلة افتراضيًا في المرجع). `BlockThirdParty`
    /// تُطبَّع إلى `Default` قبل النداء لأن قراءة الأصل لا
    /// ترجعها وفرعها في الدالة `NOTREACHED`.
    pub fn farbling_level(self) -> FarblingLevel {
        let fingerprint = match self.fingerprint {
            ControlType::BlockThirdParty => ControlType::Default,
            other => other,
        };
        get_farbling_level(true, self.enabled, fingerprint)
    }
    pub const fn first_party_cosmetic_enabled(self) -> bool {
        is_first_party_cosmetic_filtering_enabled(self.cosmetic)
    }
    /// هل تُحقن المحددات التجميلية/scriptlets لهذا الموقع؟
    /// السماح أو إطفاء Shields يعني لا حقن؛ القياسي والعدواني
    /// يحقنان (الفرق بينهما في التجميل للطرف الأول وحجب
    /// النطاق الرئيسي، لا في وجود الحقن).
    pub const fn cosmetic_injection_enabled(self) -> bool {
        self.enabled && !matches!(self.cosmetic, ControlType::Allow)
    }

    /// حقول التسلسل بعد المضيف:
    /// `enabled;ads;cookies;https;cosmetic;fingerprint;noscript;auto_shred;reduce_language`
    /// (أعدادها قيم التعدادات المترجمة نفسها).
    pub(crate) fn to_serialized_fields(self) -> String {
        format!(
            "{};{};{};{};{};{};{};{};{}",
            self.enabled,
            self.ads as i32,
            self.cookies as i32,
            self.https as i32,
            self.cosmetic as i32,
            self.fingerprint as i32,
            self.noscript_blocked,
            self.auto_shred as i32,
            self.reduce_language
        )
    }
    /// تحليل حقول التسلسل مع ترحيل الصيغ القديمة: 5 حقول
    /// (تجميل bool وبلا بصمة)، 6 (بصمة عددية)، 8، 9. قيمة
    /// عددية غير معروفة تسقط لافتراضي Brave لا لأشدّ منه
    /// (البصمة المجهولة `Default` لا `Block` كما كان، PAR2-05).
    /// التجميل bool القديم: `false`=Allow، و`true` يُشتق من
    /// مستوى الإعلانات بالربط الأصلي بدل تثبيته عدوانيًا.
    pub(crate) fn from_serialized_fields(f: &[&str]) -> Option<Self> {
        if f.len() < 5 || f.len() > 9 {
            return None;
        }
        let ads = match f[1] {
            "0" => AdBlockMode::Aggressive,
            "2" => AdBlockMode::Allow,
            _ => AdBlockMode::Standard,
        };
        let cosmetic = match f[4] {
            "true" => Self::cosmetic_for_ads_mode(ads),
            "false" => ControlType::Allow,
            other => ControlType::from_int(other.parse().unwrap_or(-1))
                .filter(|c| *c != ControlType::Default)
                .unwrap_or_else(|| Self::cosmetic_for_ads_mode(ads)),
        };
        Some(SiteShields {
            enabled: f[0] == "true",
            ads,
            cookies: match f[2] {
                "1" => CookieBlockMode::Blocked,
                "2" => CookieBlockMode::Allow,
                _ => CookieBlockMode::CrossSiteBlocked,
            },
            https: match f[3] {
                "0" => HttpsUpgradeMode::StrictMode,
                "2" => HttpsUpgradeMode::DisabledMode,
                _ => HttpsUpgradeMode::StandardMode,
            },
            cosmetic,
            fingerprint: match f.get(5).copied() {
                Some("0") => ControlType::Allow,
                Some("1") => ControlType::Block,
                // "2" BlockThirdParty تُطبَّع Standard كما الأصل،
                // و"3"/المجهول/الغائب كلها Default.
                _ => ControlType::Default,
            },
            noscript_blocked: f.get(6).copied() == Some("true"),
            auto_shred: f
                .get(7)
                .and_then(|v| v.parse::<i32>().ok())
                .and_then(AutoShredMode::from_int)
                .unwrap_or(AutoShredSetting::DEFAULT),
            reduce_language: f.get(8).copied() != Some("false"),
        })
    }
}

/// مفتاح مخزن content-settings: (نوع، نمط أساسي، نمط ثانوي)
/// بصيغة أنماط `crates/shields::site` المترجمة نفسها
/// (مضيف دقيق، `*`، `[*.]domain`).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct StoreKey {
    target: String,
    primary: String,
    secondary: String,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum StoredValue {
    Content(ContentSetting),
    Website(Option<StoredSetting>),
}

/// إعدادات Shields: افتراضيات عامة + مخزن قواعد لكل موقع
/// تُكتب بخطط `crates/shields::site` المترجمة وتُقرأ بدوالها.
/// النمط الأساسي مضيف دقيق كما الأصل (PAR2-04): استثناء
/// `example.com` لا يسري على `sub.example.com`، ونمط النطاق
/// `[*.]eTLD+1` للكوكيز وحدها كما خططها المترجمة (eTLD+1
/// عندنا تقريبي بلا PSL — حد PAR2-12 باقٍ).
#[derive(Debug, Clone)]
pub struct SiteSettings {
    pub defaults: SiteShields,
    /// feature `kBraveShowStrictFingerprintingMode` — معطلة
    /// افتراضيًا في المرجع، فبصمة Strict المخزنة تُقرأ
    /// Standard ما لم تُفعَّل صراحة.
    pub show_strict_fingerprinting: bool,
    store: HashMap<StoreKey, StoredValue>,
    hosts: BTreeSet<String>,
    cookie_controls_mode: Option<CookieControlsMode>,
    boolean_prefs: HashMap<&'static str, bool>,
    plan_log: Vec<&'static str>,
}
impl Default for SiteSettings {
    fn default() -> Self {
        SiteSettings::new(SiteShields::default())
    }
}
impl SiteSettings {
    pub fn new(defaults: SiteShields) -> Self {
        SiteSettings {
            defaults,
            show_strict_fingerprinting: is_show_strict_fingerprinting_mode_enabled(false),
            store: HashMap::new(),
            hosts: BTreeSet::new(),
            cookie_controls_mode: None,
            boolean_prefs: HashMap::new(),
            plan_log: Vec::new(),
        }
    }
    /// أسماء أفعال خطط الكتابة المترجمة المنفَّذة بترتيبها
    /// (دليل أن المنطق المترجم هو المنفَّذ لا نسخة موازية؛
    /// أفعال P3A/التشخيص تُسجَّل هنا ولا تُنفَّذ — لا خدمة
    /// P3A/logging في shell بعد).
    pub fn plan_log(&self) -> &[&'static str] {
        &self.plan_log
    }
    pub fn cookie_controls_mode(&self) -> Option<CookieControlsMode> {
        self.cookie_controls_mode
    }
    pub fn has_override(&self, host: &str) -> bool {
        self.hosts.contains(&host.to_lowercase())
    }

    fn log(&mut self, name: &'static str) {
        if self.plan_log.len() >= 512 {
            self.plan_log.drain(..256);
        }
        self.plan_log.push(name);
    }
    fn target_name(target: SettingTarget) -> String {
        match target {
            SettingTarget::Shields(t) => t.name().to_string(),
            // أنواع Chromium التي يكتبها Shields مباشرة؛ أسماء
            // داخلية مميزة عن مفاتيح Shields حتى لا تتصادم.
            SettingTarget::Cookies => "chromium:cookies".to_string(),
            SettingTarget::HttpAllowed => "chromium:http_allowed".to_string(),
            SettingTarget::Webcompat(name) => name.to_string(),
        }
    }
    fn apply<const N: usize>(&mut self, plan: WritePlan<'_, N>) {
        for action in plan.actions() {
            match action {
                SettingAction::SetContentSetting {
                    target,
                    primary,
                    secondary,
                    setting,
                } => {
                    self.log("set_content_setting");
                    let key = StoreKey {
                        target: Self::target_name(target),
                        primary: primary.to_string(),
                        secondary: secondary.to_string(),
                    };
                    // Default في خريطة الأصل مسحٌ للقاعدة.
                    if setting == ContentSetting::Default {
                        self.store.remove(&key);
                    } else {
                        self.store.insert(key, StoredValue::Content(setting));
                    }
                }
                SettingAction::SetWebsiteSetting {
                    target,
                    primary,
                    secondary,
                    value,
                } => {
                    self.log("set_website_setting");
                    let key = StoreKey {
                        target: Self::target_name(target),
                        primary: primary.to_string(),
                        secondary: secondary.to_string(),
                    };
                    match value {
                        Some(v) => {
                            self.store.insert(key, StoredValue::Website(Some(v)));
                        }
                        None => {
                            self.store.remove(&key);
                        }
                    }
                }
                SettingAction::SetDefaultContentSetting { target, setting } => {
                    self.log("set_default_content_setting");
                    if target == SettingTarget::Cookies {
                        self.defaults.cookies = match setting {
                            ContentSetting::Block => CookieBlockMode::Blocked,
                            _ => CookieBlockMode::CrossSiteBlocked,
                        };
                    }
                }
                SettingAction::ClearSettingsForOneType { target } => {
                    self.log("clear_settings_for_one_type");
                    let name = Self::target_name(target);
                    self.store.retain(|k, _| k.target != name);
                }
                SettingAction::ClearHttpsWebsiteSetting { target, host } => {
                    self.log("clear_https_website_setting");
                    let name = Self::target_name(target);
                    for primary in [host.to_string(), format!("https://{host}")] {
                        self.store.remove(&StoreKey {
                            target: name.clone(),
                            primary,
                            secondary: "*".to_string(),
                        });
                    }
                }
                SettingAction::SetCookieControlsMode(mode) => {
                    self.log("set_cookie_controls_mode");
                    self.cookie_controls_mode = Some(mode);
                }
                SettingAction::SetBooleanPref { key, value } => {
                    self.log("set_boolean_pref");
                    self.boolean_prefs.insert(key, value);
                }
                SettingAction::RecordShieldsUsageP3a(_) => self.log("record_shields_usage_p3a"),
                SettingAction::RecordShieldsAdsSetting(_) => self.log("record_shields_ads_setting"),
                SettingAction::RecordShieldsFingerprintSetting(_) => {
                    self.log("record_shields_fingerprint_setting")
                }
                SettingAction::RecordShieldsDomainSettingCounts { .. } => {
                    self.log("record_shields_domain_setting_counts")
                }
                SettingAction::RecordShieldsDomainSettingCountsWithChange { .. } => {
                    self.log("record_shields_domain_setting_counts_with_change")
                }
                SettingAction::RecordHttpsUpgradeSettingP3a => {
                    self.log("record_https_upgrade_setting_p3a")
                }
                SettingAction::LogError(_) => self.log("log_error"),
                SettingAction::DLogError(_) => self.log("dlog_error"),
                SettingAction::DumpWithoutCrashing => self.log("dump_without_crashing"),
            }
        }
    }
    /// بحث خريطة content-settings بمطابقة الأنماط لا بالمفتاح
    /// الحرفي: قاعدة `[*, host]` العامة للكوكيز تطابق بحث
    /// `(url, url)` أيضًا كما في خريطة الأصل، وقاعدة النطاق
    /// `[[*.]domain, host]` أخصّ منها فتغلبها. `primary_host`
    /// فارغ يعني بحث wildcard الأساسي، و`secondary_host="*"`
    /// يعني ثانويًا wildcard فقط.
    fn lookup(
        &self,
        target: &str,
        primary_host: &str,
        secondary_host: &str,
    ) -> Option<StoredValue> {
        fn pattern_matches(pattern: &str, host: &str) -> bool {
            pattern == "*"
                || pattern == host
                || pattern
                    .strip_prefix("[*.]")
                    .map(|d| host == d || host.ends_with(&format!(".{d}")))
                    .unwrap_or(false)
        }
        fn specificity(pattern: &str) -> u8 {
            if pattern == "*" {
                0
            } else if pattern.starts_with("[*.]") {
                1
            } else {
                2
            }
        }
        self.store
            .iter()
            .filter(|(k, _)| {
                k.target == target
                    && if primary_host.is_empty() {
                        k.primary == "*"
                    } else {
                        pattern_matches(&k.primary, primary_host)
                    }
                    && if secondary_host == "*" {
                        k.secondary == "*"
                    } else {
                        pattern_matches(&k.secondary, secondary_host)
                    }
            })
            .max_by_key(|(k, _)| {
                (
                    specificity(&k.primary) + specificity(&k.secondary),
                    specificity(&k.primary),
                )
            })
            .map(|(_, v)| *v)
    }
    fn content(
        &self,
        target: &str,
        primary_host: &str,
        secondary_host: &str,
    ) -> Option<ContentSetting> {
        match self.lookup(target, primary_host, secondary_host) {
            Some(StoredValue::Content(s)) => Some(s),
            _ => None,
        }
    }
    fn website(
        &self,
        target: &str,
        primary_host: &str,
        secondary_host: &str,
    ) -> Option<StoredSetting> {
        match self.lookup(target, primary_host, secondary_host) {
            Some(StoredValue::Website(v)) => v,
            _ => None,
        }
    }
    fn resolved_content(
        &self,
        target: ShieldsContentType,
        host: &str,
        fallback: ContentSetting,
    ) -> ContentSetting {
        self.content(target.name(), host, "*").unwrap_or(fallback)
    }
    /// مضيف بلا أي قاعدة باقية لا يبقى «مستثنى» ولا يُحفظ
    /// مثبّتًا على افتراضيات اليوم (دلالة reset في الأصل).
    fn cleanup_host(&mut self, host: &str) {
        let domain_pattern = format!("[*.]{}", registrable(host));
        let referenced = self
            .store
            .keys()
            .any(|k| k.primary == host || k.secondary == host || k.primary == domain_pattern);
        if referenced {
            self.hosts.insert(host.to_string());
        } else {
            self.hosts.remove(host);
        }
    }

    pub fn set_enabled_for_host(&mut self, host: &str, enable: bool) {
        let host = host.to_lowercase();
        let default_setting = if self.defaults.enabled {
            ContentSetting::Allow
        } else {
            ContentSetting::Block
        };
        let plan = set_brave_shields_enabled(
            enable,
            SiteUrl::valid("https", &host),
            false,
            default_setting,
        );
        self.apply(plan);
        self.cleanup_host(&host);
    }
    /// مستوى الإعلانات مع ربط التجميل به (خطتان مترجمتان:
    /// إعلانات/متعقبات ثم تجميل) كما `SetAdBlockMode` بالمرجع.
    pub fn set_ads_mode_for_host(&mut self, host: &str, mode: AdBlockMode) {
        let host = host.to_lowercase();
        let ad_control = if mode == AdBlockMode::Allow {
            ControlType::Allow
        } else {
            ControlType::Block
        };
        let plan = set_ad_control_type(ad_control, SiteUrl::valid("https", &host));
        self.apply(plan);
        self.set_cosmetic_for_host(&host, SiteShields::cosmetic_for_ads_mode(mode));
        self.cleanup_host(&host);
    }
    pub fn set_cosmetic_for_host(&mut self, host: &str, cosmetic: ControlType) {
        let host = host.to_lowercase();
        // Default ممنوعة في setter الأصل (DCHECK) وافتراضي
        // القراءة BlockThirdParty، فتُطبَّع إليه قبل الكتابة.
        let cosmetic = if cosmetic == ControlType::Default {
            CosmeticFilteringSetting::DEFAULT
        } else {
            cosmetic
        };
        let p3a = CosmeticFilteringP3aInputs {
            prev_setting: self.for_host(&host).cosmetic,
            web_setting_is_none: self
                .website(
                    ShieldsContentType::BraveCosmeticFiltering.name(),
                    &host,
                    "*",
                )
                .is_none(),
            primary_pattern_matches_all_hosts: false,
            global_setting: self.defaults.cosmetic,
        };
        let plan = set_cosmetic_filtering_control_type(
            cosmetic,
            SiteUrl::valid("https", &host),
            false,
            p3a,
        );
        self.apply(plan);
        self.cleanup_host(&host);
    }
    pub fn set_cookies_mode_for_host(&mut self, host: &str, mode: CookieBlockMode) {
        let host = host.to_lowercase();
        let control = match mode {
            CookieBlockMode::Allow => ControlType::Allow,
            CookieBlockMode::CrossSiteBlocked => ControlType::BlockThirdParty,
            CookieBlockMode::Blocked => ControlType::Block,
        };
        let domain = registrable(&host);
        let registrable_domain = if is_ip_host(&host) {
            None
        } else {
            Some(domain.as_str())
        };
        let plan =
            set_cookie_control_type(control, SiteUrl::valid("https", &host), registrable_domain);
        self.apply(plan);
        self.cleanup_host(&host);
    }
    pub fn set_fingerprint_for_host(&mut self, host: &str, fingerprint: ControlType) {
        let host = host.to_lowercase();
        let p3a = FingerprintingP3aInputs {
            prev_setting: self.for_host(&host).fingerprint,
            web_setting_is_none: self
                .content(ShieldsContentType::BraveFingerprintingV2.name(), &host, "*")
                .is_none(),
            primary_pattern_matches_all_hosts: false,
            source_is_remote_list: false,
            global_setting: self.defaults.fingerprint,
        };
        let plan = set_fingerprinting_control_type(
            fingerprint,
            SiteUrl::valid("https", &host),
            false,
            p3a,
        );
        self.apply(plan);
        self.cleanup_host(&host);
    }
    pub fn set_fingerprint_mode_for_host(&mut self, host: &str, mode: FingerprintMode) {
        let control = match mode {
            FingerprintMode::AllowMode => ControlType::Allow,
            FingerprintMode::StrictMode => ControlType::Block,
            FingerprintMode::StandardMode => ControlType::Default,
        };
        self.set_fingerprint_for_host(host, control);
    }
    pub fn set_https_mode_for_host(&mut self, host: &str, mode: HttpsUpgradeMode) {
        let host = host.to_lowercase();
        let control = match mode {
            HttpsUpgradeMode::DisabledMode => ControlType::Allow,
            HttpsUpgradeMode::StrictMode => ControlType::Block,
            HttpsUpgradeMode::StandardMode => ControlType::BlockThirdParty,
        };
        let plan = set_https_upgrade_control_type(control, SiteUrl::valid("https", &host));
        self.apply(plan);
        self.cleanup_host(&host);
    }
    pub fn set_noscript_blocked_for_host(&mut self, host: &str, blocked: bool) {
        let host = host.to_lowercase();
        let control = if blocked {
            ControlType::Block
        } else {
            ControlType::Allow
        };
        let plan = set_no_script_control_type(control, SiteUrl::valid("https", &host));
        self.apply(plan);
        self.cleanup_host(&host);
    }
    pub fn set_auto_shred_for_host(&mut self, host: &str, mode: AutoShredMode) {
        let host = host.to_lowercase();
        let key = StoreKey {
            target: ShieldsContentType::BraveAutoShred.name().to_string(),
            primary: host.clone(),
            secondary: "*".to_string(),
        };
        if mode == self.defaults.auto_shred {
            self.store.remove(&key);
        } else {
            self.store.insert(
                key,
                StoredValue::Website(Some(AutoShredSetting::to_stored(mode))),
            );
        }
        self.cleanup_host(&host);
    }
    /// تطبيق منظر كامل على موقع عبر الـsetters المترجمة.
    /// `reduce_language` pref عام فلا يُكتب لكل موقع هنا.
    pub fn set_for_host(&mut self, host: &str, settings: SiteShields) {
        self.set_enabled_for_host(host, settings.enabled);
        self.set_ads_mode_for_host(host, settings.ads);
        if settings.cosmetic != SiteShields::cosmetic_for_ads_mode(settings.ads) {
            self.set_cosmetic_for_host(host, settings.cosmetic);
        }
        self.set_cookies_mode_for_host(host, settings.cookies);
        self.set_fingerprint_for_host(host, settings.fingerprint);
        self.set_https_mode_for_host(host, settings.https);
        self.set_noscript_blocked_for_host(host, settings.noscript_blocked);
        self.set_auto_shred_for_host(host, settings.auto_shred);
    }
    /// إعادة تعيين موقع بخطة `ResetShieldsSettingsForSite`
    /// المترجمة (كل الأنواع إلى Default) + مسح AutoShred.
    pub fn reset_host(&mut self, host: &str) {
        let host = host.to_lowercase();
        let domain = registrable(&host);
        let registrable_domain = if is_ip_host(&host) {
            None
        } else {
            Some(domain.as_str())
        };
        let plan =
            reset_shields_settings_for_site(SiteUrl::valid("https", &host), registrable_domain);
        self.apply(plan);
        self.store.remove(&StoreKey {
            target: ShieldsContentType::BraveAutoShred.name().to_string(),
            primary: host.clone(),
            secondary: "*".to_string(),
        });
        self.cleanup_host(&host);
    }

    /// المنظر المحسوم لمضيف بدوال قراءة `crates/shields::site`
    /// المترجمة فوق المخزن والافتراضيات العامة.
    pub fn for_host(&self, host: &str) -> SiteShields {
        let host = host.to_lowercase();
        let url = SiteUrl::valid("https", &host);
        let enabled = is_brave_shields_enabled(
            self.resolved_content(
                ShieldsContentType::BraveShields,
                &host,
                if self.defaults.enabled {
                    ContentSetting::Allow
                } else {
                    ContentSetting::Block
                },
            ),
            url,
            false,
        );
        let cosmetic_stored = self
            .website(
                ShieldsContentType::BraveCosmeticFiltering.name(),
                &host,
                "*",
            )
            .unwrap_or_else(|| CosmeticFilteringSetting::to_stored(self.defaults.cosmetic));
        let cosmetic = get_cosmetic_filtering_control_type(
            Some(&[(cosmetic_stored.0, Some(cosmetic_stored.1))]),
            url,
            false,
        );
        let ad_control = get_ad_control_type(
            self.resolved_content(
                ShieldsContentType::BraveAds,
                &host,
                if self.defaults.ads == AdBlockMode::Allow {
                    ContentSetting::Allow
                } else {
                    ContentSetting::Block
                },
            ),
            url,
            false,
        );
        // قراءة `GetAdBlockMode` بالمرجع: سماح الإعلانات يغلب،
        // وتجميل Block يعني عدوانيًا، وغير ذلك قياسي.
        let ads = if ad_control == ControlType::Allow {
            AdBlockMode::Allow
        } else if cosmetic == ControlType::Block {
            AdBlockMode::Aggressive
        } else {
            AdBlockMode::Standard
        };
        let cookies = {
            let general = CookieRuleLookup {
                setting: self
                    .content(ShieldsContentType::BraveCookies.name(), "", &host)
                    .unwrap_or(ContentSetting::Default),
                primary_is_wildcard: true,
                secondary_is_wildcard: false,
            };
            let first_party = CookieRuleLookup {
                setting: self
                    .content(ShieldsContentType::BraveCookies.name(), &host, &host)
                    .unwrap_or(ContentSetting::Default),
                primary_is_wildcard: false,
                secondary_is_wildcard: false,
            };
            let defaults = match self.defaults.cookies {
                CookieBlockMode::Allow => CookieDefaults {
                    default_setting: ContentSetting::Allow,
                    should_block_third_party_cookies: false,
                    managed_by_policy: false,
                },
                CookieBlockMode::CrossSiteBlocked => CookieDefaults {
                    default_setting: ContentSetting::Allow,
                    should_block_third_party_cookies: true,
                    managed_by_policy: false,
                },
                CookieBlockMode::Blocked => CookieDefaults {
                    default_setting: ContentSetting::Block,
                    should_block_third_party_cookies: true,
                    managed_by_policy: false,
                },
            };
            match get_cookie_control_type(general, first_party, defaults) {
                ControlType::Allow => CookieBlockMode::Allow,
                ControlType::Block => CookieBlockMode::Blocked,
                _ => CookieBlockMode::CrossSiteBlocked,
            }
        };
        let fingerprint = get_fingerprinting_control_type(
            self.resolved_content(
                ShieldsContentType::BraveFingerprintingV2,
                &host,
                match self.defaults.fingerprint {
                    ControlType::Allow => ContentSetting::Allow,
                    ControlType::Block => ContentSetting::Block,
                    _ => ContentSetting::Ask,
                },
            ),
            self.show_strict_fingerprinting,
        );
        let https = match get_https_upgrade_control_type(
            self.resolved_content(
                ShieldsContentType::BraveHttpsUpgrade,
                &host,
                match self.defaults.https {
                    HttpsUpgradeMode::StrictMode => ContentSetting::Block,
                    HttpsUpgradeMode::StandardMode => ContentSetting::Ask,
                    HttpsUpgradeMode::DisabledMode => ContentSetting::Allow,
                },
            ),
            url,
        ) {
            ControlType::Allow => HttpsUpgradeMode::DisabledMode,
            ControlType::Block => HttpsUpgradeMode::StrictMode,
            _ => HttpsUpgradeMode::StandardMode,
        };
        let noscript_blocked = get_no_script_control_type(self.resolved_content(
            ShieldsContentType::Javascript,
            &host,
            if self.defaults.noscript_blocked {
                ContentSetting::Block
            } else {
                ContentSetting::Allow
            },
        )) == ControlType::Block;
        let auto_shred = self
            .website(ShieldsContentType::BraveAutoShred.name(), &host, "*")
            .map(|stored| AutoShredSetting::from_stored(Some(&[(stored.0, Some(stored.1))])))
            .unwrap_or(self.defaults.auto_shred);
        SiteShields {
            enabled,
            ads,
            cookies,
            https,
            cosmetic,
            fingerprint,
            noscript_blocked,
            auto_shred,
            reduce_language: self.defaults.reduce_language,
        }
    }

    /// هل Referrers محجوبة لهذا الموقع؟ قاعدتها تُكتب مقترنة
    /// بالكوكيز في خطة `SetCookieControlType` المترجمة.
    pub fn referrers_blocked_for_host(&self, host: &str) -> bool {
        let host = host.to_lowercase();
        self.resolved_content(
            ShieldsContentType::BraveReferrers,
            &host,
            if self.defaults.cookies == CookieBlockMode::Allow {
                ContentSetting::Allow
            } else {
                ContentSetting::Block
            },
        ) == ContentSetting::Block
    }
    /// قرار حجب النطاق الرئيسي (Domain Block/1PES) بدالة
    /// المترجمة؛ featureاه مفعّلتان افتراضيًا في المرجع،
    /// والتخزين المؤقت للطرف الأول مدخل من طبقة الشبكة.
    /// صفحة التحذير نفسها خارج نطاق هذا الملف.
    pub fn domain_blocking_type(
        &self,
        host: &str,
        first_party_ephemeral_storage_enabled: bool,
    ) -> DomainBlockingType {
        let s = self.for_host(host);
        get_domain_blocking_type(DomainBlockingInputs {
            domain_block_feature_enabled: true,
            shields_enabled: s.enabled,
            ad_control_type: if s.ads == AdBlockMode::Allow {
                ControlType::Allow
            } else {
                ControlType::Block
            },
            cosmetic_filtering_control_type: s.cosmetic,
            first_party_ephemeral_storage_enabled,
            domain_block_1pes_feature_enabled: true,
        })
    }
    pub fn should_reduce_language_for(&self, host: &str, webcompat_language_enabled: bool) -> bool {
        let s = self.for_host(host);
        should_do_reduce_language(ReduceLanguageInputs {
            feature_enabled: true,
            pref_enabled: self.defaults.reduce_language,
            shields_enabled: s.enabled,
            fingerprinting_control_type: s.fingerprint,
            webcompat_language_enabled,
        })
    }

    /// تسلسل للبروفايل: سطر `site=host;...` لكل مضيف مستثنى
    /// (صيغة متوافقة مع قارئ المضيف الحالي في أول 6 حقول،
    /// عدا التجميل صار عددًا فيقرأه المضيف fallback=true حتى
    /// يُحدَّث — خارج نطاق هذا الفريق). البصمة تُحفظ بقيمتها
    /// المخزنة لا المحسومة حتى لا تضيع Strict عند إخفائها.
    pub fn serialize(&self) -> String {
        self.hosts
            .iter()
            .map(|h| {
                let mut s = self.for_host(h);
                if let Some(setting) =
                    self.content(ShieldsContentType::BraveFingerprintingV2.name(), h, "*")
                {
                    s.fingerprint = match setting {
                        ContentSetting::Allow => ControlType::Allow,
                        ContentSetting::Block => ControlType::Block,
                        _ => ControlType::Default,
                    };
                }
                format!("site={};{}\n", h, s.to_serialized_fields())
            })
            .collect()
    }
    pub fn parse_into(&mut self, text: &str) {
        for line in text.lines() {
            let Some(rest) = line.strip_prefix("site=") else {
                continue;
            };
            let f: Vec<&str> = rest.split(';').collect();
            if f.len() < 6 {
                continue;
            }
            if let Some(settings) = SiteShields::from_serialized_fields(&f[1..]) {
                self.set_for_host(f[0], settings);
            }
        }
    }
}

/// بيانات لوحة Shields لموقع (نموذج اللوحة الحقيقي الذي
/// تستهلكه الواجهة؛ نص «Per-site controls arrive...» النائب
/// في `main.rs` ولوحة المضيف C++ خارج نطاق هذا الفريق،
/// فإغلاقه البصري يحتاج مالكهما — انظر وثيقة الفريق).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShieldsPanelData {
    pub host: String,
    pub settings: SiteShields,
    pub fingerprint_mode: FingerprintMode,
    pub farbling_level: FarblingLevel,
    pub first_party_cosmetic_enabled: bool,
    pub has_site_override: bool,
    pub counters: BlockCounters,
}
impl SiteSettings {
    pub fn panel_data(&self, host: &str, counters: BlockCounters) -> ShieldsPanelData {
        let settings = self.for_host(host);
        ShieldsPanelData {
            host: host.to_lowercase(),
            settings,
            fingerprint_mode: settings.fingerprint_mode(),
            farbling_level: settings.farbling_level(),
            first_party_cosmetic_enabled: settings.first_party_cosmetic_enabled(),
            has_site_override: self.has_override(host),
            counters,
        }
    }
}

/// قرار كوكيز: هل تُجرَّد ترويسة Cookie من هذا الطلب؟
/// المستوى نفسه محسوم من المخزن بدالة `get_cookie_control_type`
/// المترجمة (قاعدتان + Referrers مقترنة)؛ هنا تطبيق المستوى
/// على طلب بعينه فقط. معالجة Set-Cookie/التخزين طبقة شبكة
/// خارج هذا الملف (حد PAR2-14 الباقي).
pub fn strip_cookie_header(
    request_url: &str,
    first_party_url: &str,
    mode: CookieBlockMode,
) -> bool {
    let control = match mode {
        CookieBlockMode::Allow => ControlType::Allow,
        CookieBlockMode::Blocked => ControlType::Block,
        CookieBlockMode::CrossSiteBlocked => ControlType::BlockThirdParty,
    };
    match control {
        ControlType::Allow => false,
        ControlType::Block => true,
        _ => is_third_party(request_url, first_party_url),
    }
}

/// حدّ خدمة استثناءات ترقية HTTPS صريحًا (REV-LINK
/// LINK-06.1): لا قيمة سماح مثبّتة عندنا. في مرجع
/// brave-core (`components/brave_shields/core/browser/
/// brave_shields_utils.cc` ‏`ShouldUpgradeToHttps`)
/// غياب الخدمة يعني لا ترقية قياسية، وStandard يرقّي
/// فقط إن قالت الخدمة `CanUpgradeToHTTPS`، بينما
/// Strict مسار قسري مستقل (`ShouldForceHttps` في
/// الملف نفسه، يستهلكه `https_upgrades_util.cc`).
/// لا خدمة استثناءات في shell بعد (تحتاج مقابلًا
/// عندنا، SPEC بند 6) فالمستدعي يعلن ذلك هنا بدل
/// تمرير `can_upgrade=true` مثبّتة تساوي Standard
/// بـStrict.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HttpsExceptionsService {
    /// لا خدمة استثناءات موصولة: Standard لا يرقّي.
    Unavailable,
    /// خدمة موصولة أجابت عن هذا المضيف بعينه.
    Available { can_upgrade_to_https: bool },
}

/// قرار ترقية HTTPS بدالتي `should_upgrade_to_https`/
/// `should_force_https` المترجمتين (PAR2-13): Strict
/// يرقّي قسريًا بلا خدمة استثناءات، وStandard يرقّي
/// فقط بخدمة حاضرة سمحت لهذا المضيف، وبلا خدمة لا
/// يرقّي — فلا يساوي Strict. Shields مطفأة تعني لا
/// ترقية في الكل. استثناءات المضيف المحلي/IP/onion/
/// intranet من طبقة URL (S23-05).
pub fn https_upgrade_decision(
    url: &str,
    shields_enabled: bool,
    mode: HttpsUpgradeMode,
    exceptions_service: HttpsExceptionsService,
) -> Option<String> {
    let rest = url.strip_prefix("http://")?;
    let host = host_of(url);
    if host == "localhost" || host.ends_with(".localhost") {
        return None;
    }
    if is_ip_host(&host)
        || host.ends_with(".onion")
        || host.ends_with(".local")
        || !host.contains('.')
    {
        return None; // IP/onion/intranet: لا ترقية (S23-05)
    }
    let upgrade = match mode {
        // مسار ShouldForceHttps: لا يتوقف على الخدمة.
        HttpsUpgradeMode::StrictMode => should_force_https(shields_enabled, ControlType::Block),
        HttpsUpgradeMode::StandardMode => match exceptions_service {
            HttpsExceptionsService::Unavailable => false,
            HttpsExceptionsService::Available {
                can_upgrade_to_https,
            } => should_upgrade_to_https(
                HttpsUpgradeInputs {
                    exceptions_service_available: true,
                    // لا FeatureList عندنا بعد؛ افتراضي
                    // المرجع المفعّل حدّ باقٍ معلن، لا
                    // يغيّر فرق Standard/Strict أعلاه.
                    https_by_default_enabled: true,
                    shields_enabled,
                    control_type: ControlType::BlockThirdParty,
                    can_upgrade_to_https,
                },
                SiteUrl::valid("http", &host),
            ),
        },
        HttpsUpgradeMode::DisabledMode => false,
    };
    upgrade.then(|| format!("https://{rest}"))
}

/// ترقية HTTPS بواجهة FFI الحالية: المضيف يفحص تفعيل
/// Shields للموقع قبل النداء، ولا خدمة استثناءات
/// موصولة بعد فتُعلن [`HttpsExceptionsService::
/// Unavailable`] صراحة — Standard لا يرقّي حتى توصل
/// الخدمة، وStrict يرقّي قسريًا. لا سماح مثبّت.
pub fn https_upgrade(url: &str, mode: HttpsUpgradeMode) -> Option<String> {
    https_upgrade_decision(url, true, mode, HttpsExceptionsService::Unavailable)
}

/// ترويسة GPC كما `components/global_privacy_control`.
pub fn gpc_header(enabled: bool) -> Option<(&'static str, &'static str)> {
    enabled.then_some(("Sec-GPC", "1"))
}

/// عدّادات لوحة Shields لتبويب/موقع.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct BlockCounters {
    pub ads_trackers: u64,
    pub cookies_stripped: u64,
    pub https_upgrades: u64,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn engine() -> FilterEngine {
        let mut e = FilterEngine::default();
        e.add_list(
            "||tracker.example^\n@@||tracker.example/allowed^\n\
             ||ads.example^$third-party,script\n\
             ||important.example^$important\n@@||important.example^\n\
             /ads/banner*\n##.ad-box\nexample.com##.promo\nexample.com#@#.promo\n\
             example.com##+js(set-constant, adBlocked, true)\n",
        );
        e
    }

    #[test]
    fn network_block_exception_important() {
        let e = engine();
        let fp = "https://site.example/page";
        assert!(e.should_block(
            "https://tracker.example/x.js",
            fp,
            ResourceType::Script,
            AdBlockMode::Standard
        ));
        assert!(!e.should_block(
            "https://tracker.example/allowed/x.js",
            fp,
            ResourceType::Script,
            AdBlockMode::Standard
        ));
        assert!(e.should_block(
            "https://important.example/x.js",
            fp,
            ResourceType::Script,
            AdBlockMode::Standard
        ));
        assert!(!e.should_block(
            "https://tracker.example/x.js",
            fp,
            ResourceType::Script,
            AdBlockMode::Allow
        ));
    }

    #[test]
    fn third_party_and_type_options() {
        let e = engine();
        assert!(e.should_block(
            "https://ads.example/a.js",
            "https://site.example/",
            ResourceType::Script,
            AdBlockMode::Standard
        ));
        assert!(!e.should_block(
            "https://ads.example/a.png",
            "https://site.example/",
            ResourceType::Image,
            AdBlockMode::Standard
        ));
        // طرف أول قياسي لا يُحجب، عدواني يُحجب
        assert!(!e.should_block(
            "https://ads.example/a.js",
            "https://ads.example/",
            ResourceType::Script,
            AdBlockMode::Standard
        ));
        assert!(e.should_block(
            "https://tracker.example/x.js",
            "https://tracker.example/",
            ResourceType::Script,
            AdBlockMode::Aggressive
        ));
        // نمط مسار طرف أول يُحجب قياسيًا
        assert!(e.should_block(
            "https://site.example/ads/banner1.js",
            "https://site.example/",
            ResourceType::Script,
            AdBlockMode::Standard
        ));
    }

    #[test]
    fn youtube_forced_aggressive() {
        let e = engine();
        assert!(e.should_block(
            "https://tracker.example/x.js",
            "https://www.youtube.com/watch",
            ResourceType::Script,
            AdBlockMode::Standard
        ));
    }

    #[test]
    fn cosmetic_and_scriptlet_and_injection() {
        let e = engine();
        let sel = e.cosmetic_selectors("www.example.com");
        assert!(sel.contains(&".ad-box".to_string()));
        assert!(!sel.contains(&".promo".to_string())); // استثناء
        let js = e.injection_js("www.example.com", true, true);
        assert!(js.contains("globalPrivacyControl"));
        assert!(js.contains(".ad-box"));
        assert!(js.contains("adBlocked"));
    }

    #[test]
    fn bundled_list_blocks_known_trackers() {
        let e = FilterEngine::bundled();
        assert!(e.rule_count() >= 20);
        assert!(e.should_block(
            "https://www.google-analytics.com/analytics.js",
            "https://news.example/",
            ResourceType::Script,
            AdBlockMode::Standard
        ));
        let mut e2 = FilterEngine::default();
        e2.add_list("||localhost/tracker.js^$third-party\n");
        assert!(e2.should_block(
            "http://localhost:18765/tracker.js",
            "http://127.0.0.1:18765/",
            ResourceType::Script,
            AdBlockMode::Standard
        ));
        assert!(!e.should_block(
            "https://news.example/app.js",
            "https://news.example/",
            ResourceType::Script,
            AdBlockMode::Standard
        ));
    }

    #[test]
    fn custom_scriptlet_for_ip_host() {
        let mut e = FilterEngine::bundled();
        e.add_list("127.0.0.1##+js(set-constant, onyxAdBlocked, true)\n");
        let js = e.injection_js("127.0.0.1", true, true);
        assert!(js.contains("onyxAdBlocked"), "js={js}");
    }

    #[test]
    fn site_settings_exact_host_and_serialize() {
        // PAR2-04: النمط الأساسي مضيف دقيق كما الأصل، فاستثناء
        // example.com لا يسري على www.example.com (كان يرث).
        let mut s = SiteSettings::default();
        let off = SiteShields {
            enabled: false,
            ..Default::default()
        };
        s.set_for_host("example.com", off);
        assert!(!s.for_host("example.com").enabled);
        assert!(s.for_host("www.example.com").enabled);
        assert!(s.for_host("other.example").enabled);
        let mut s2 = SiteSettings::default();
        s2.parse_into(&s.serialize());
        assert!(!s2.for_host("example.com").enabled);
        assert_eq!(s2.for_host("example.com"), s.for_host("example.com"));
    }

    #[test]
    fn cookies_https_gpc() {
        assert!(strip_cookie_header(
            "https://tracker.example/",
            "https://site.example/",
            CookieBlockMode::CrossSiteBlocked
        ));
        assert!(!strip_cookie_header(
            "https://cdn.site.example/",
            "https://site.example/",
            CookieBlockMode::CrossSiteBlocked
        ));
        // بلا خدمة استثناءات (واجهة FFI الحالية):
        // Standard لا يرقّي وStrict يرقّي قسريًا.
        assert!(https_upgrade("http://example.com/a", HttpsUpgradeMode::StandardMode).is_none());
        assert_eq!(
            https_upgrade("http://example.com/a", HttpsUpgradeMode::StrictMode).as_deref(),
            Some("https://example.com/a")
        );
        assert!(https_upgrade("http://127.0.0.1:8080/", HttpsUpgradeMode::StrictMode).is_none());
        assert!(https_upgrade("http://example.com/", HttpsUpgradeMode::DisabledMode).is_none());
        assert_eq!(gpc_header(true), Some(("Sec-GPC", "1")));
        assert_eq!(gpc_header(false), None);
    }
}

#[cfg(test)]
mod s23_tests {
    use super::*;

    #[test]
    fn cosmetic_excluded_domain_not_inverted() {
        let mut e = FilterEngine::default();
        e.add_list("~example.com##.promo\n");
        assert!(e.cosmetic_selectors("example.com").is_empty());
        assert_eq!(e.cosmetic_selectors("other.org"), vec![".promo"]);
    }

    #[test]
    fn network_domain_exclusion_and_important_exception() {
        let mut e = FilterEngine::default();
        e.add_list("||ads.example^$domain=~news.example\n");
        assert!(!e.should_block(
            "https://ads.example/x.js",
            "https://news.example/",
            ResourceType::Script,
            AdBlockMode::Aggressive
        ));
        assert!(e.should_block(
            "https://ads.example/x.js",
            "https://blog.example/",
            ResourceType::Script,
            AdBlockMode::Aggressive
        ));
        // PAR2-09: استثناء $important لا يلغي حجب important
        // (صيغة المرجع did_match_important أولًا).
        let mut e2 = FilterEngine::default();
        e2.add_list("||ads.example^$important\n@@||ads.example^$important\n");
        assert!(e2.should_block(
            "https://ads.example/x.js",
            "https://news.example/",
            ResourceType::Script,
            AdBlockMode::Aggressive
        ));
    }

    #[test]
    fn unknown_option_rule_skipped_and_caret_path() {
        let mut e = FilterEngine::default();
        e.add_list("||ads.example^$redirect=noop.js\n");
        assert!(!e.should_block(
            "https://ads.example/x.js",
            "https://news.example/",
            ResourceType::Script,
            AdBlockMode::Aggressive
        ));
        assert!(pattern_matches(
            "||example.com^/ads/*",
            "https://example.com/ads/banner.js"
        ));
        assert!(!pattern_matches(
            "||example.com^/ads/*",
            "https://example.com/news"
        ));
    }

    #[test]
    fn ip_registrable_and_https_exclusions() {
        assert_ne!(registrable("127.0.0.1"), registrable("192.168.0.1"));
        assert!(is_third_party(
            "http://localhost:1/a",
            "http://127.0.0.1:1/"
        ));
        assert_eq!(
            host_of("https://user:pass@example.com:8443/x"),
            "example.com"
        );
        assert_eq!(host_of("https://[::1]:8443/x"), "::1");
        for url in [
            "http://example.onion/",
            "http://intranet/",
            "http://printer.local/",
        ] {
            assert_eq!(https_upgrade(url, HttpsUpgradeMode::StrictMode), None);
        }
        assert!(https_upgrade("http://example.com/", HttpsUpgradeMode::StrictMode).is_some());
        // Standard بلا خدمة استثناءات لا يساوي Strict.
        assert!(https_upgrade("http://example.com/", HttpsUpgradeMode::StandardMode).is_none());
    }
}

#[cfg(test)]
mod c6_tests {
    use super::*;

    #[test]
    fn defaults_are_brave_standard_not_strict() {
        // PAR2-01/02: بصمة Standard/Balanced وتجميل BlockThirdParty.
        let d = SiteShields::default();
        assert_eq!(d.fingerprint, ControlType::Default);
        assert_eq!(d.fingerprint_mode(), FingerprintMode::StandardMode);
        assert_eq!(d.farbling_level(), FarblingLevel::Balanced);
        assert_eq!(d.cosmetic, ControlType::BlockThirdParty);
        assert_eq!(d.cosmetic, CosmeticFilteringSetting::DEFAULT);
        assert_eq!(d.ads, AdBlockMode::Standard);
        assert_eq!(d.auto_shred, AutoShredMode::Never);
        assert!(d.reduce_language);
        assert!(!d.first_party_cosmetic_enabled());
        let s = SiteSettings::default();
        assert_eq!(s.for_host("example.com"), d);
        assert!(!s.has_override("example.com"));
        assert!(s.serialize().is_empty());
    }

    #[test]
    fn ads_mode_couples_cosmetic_and_reads_back() {
        let mut s = SiteSettings::default();
        s.set_ads_mode_for_host("a.example", AdBlockMode::Aggressive);
        let a = s.for_host("a.example");
        assert_eq!(a.ads, AdBlockMode::Aggressive);
        assert_eq!(a.cosmetic, ControlType::Block);
        assert!(a.first_party_cosmetic_enabled());
        s.set_ads_mode_for_host("a.example", AdBlockMode::Allow);
        let a = s.for_host("a.example");
        assert_eq!(a.ads, AdBlockMode::Allow);
        assert_eq!(a.cosmetic, ControlType::Allow);
        assert!(!a.cosmetic_injection_enabled());
        s.set_ads_mode_for_host("a.example", AdBlockMode::Standard);
        let a = s.for_host("a.example");
        assert_eq!(a.ads, AdBlockMode::Standard);
        assert_eq!(a.cosmetic, ControlType::BlockThirdParty);
        // خطط الكتابة المترجمة هي المنفَّذة فعلًا.
        assert!(s.plan_log().contains(&"set_content_setting"));
        assert!(s.plan_log().contains(&"set_website_setting"));
        assert!(s.plan_log().contains(&"record_shields_usage_p3a"));
    }

    #[test]
    fn fingerprint_strict_hidden_until_feature_enabled() {
        let mut s = SiteSettings::default();
        s.set_fingerprint_mode_for_host("a.example", FingerprintMode::StrictMode);
        // feature إظهار Strict معطلة افتراضيًا: تُقرأ Standard
        // كما get_fingerprinting_control_type المترجمة.
        assert_eq!(s.for_host("a.example").fingerprint, ControlType::Default);
        assert_eq!(
            s.for_host("a.example").farbling_level(),
            FarblingLevel::Balanced
        );
        // لكن القيمة المخزنة Strict لا تضيع في التسلسل.
        let text = s.serialize();
        assert!(text.contains(";1;"), "serialize={text}");
        s.show_strict_fingerprinting = true;
        assert_eq!(s.for_host("a.example").fingerprint, ControlType::Block);
        assert_eq!(
            s.for_host("a.example").farbling_level(),
            FarblingLevel::Maximum
        );
        let mut s2 = SiteSettings::default();
        s2.parse_into(&text);
        s2.show_strict_fingerprinting = true;
        assert_eq!(s2.for_host("a.example").fingerprint, ControlType::Block);
        // BlockThirdParty تُطبَّع Standard عند الكتابة.
        s.set_fingerprint_for_host("b.example", ControlType::BlockThirdParty);
        assert_eq!(s.for_host("b.example").fingerprint, ControlType::Default);
    }

    #[test]
    fn cookies_referrers_and_reset_use_translated_plans() {
        let mut s = SiteSettings::default();
        assert!(s.referrers_blocked_for_host("a.example"));
        s.set_cookies_mode_for_host("a.example", CookieBlockMode::Allow);
        assert_eq!(s.for_host("a.example").cookies, CookieBlockMode::Allow);
        assert!(!s.referrers_blocked_for_host("a.example"));
        s.set_cookies_mode_for_host("a.example", CookieBlockMode::Blocked);
        assert_eq!(s.for_host("a.example").cookies, CookieBlockMode::Blocked);
        assert!(s.referrers_blocked_for_host("a.example"));
        s.set_cookies_mode_for_host("a.example", CookieBlockMode::CrossSiteBlocked);
        assert_eq!(
            s.for_host("a.example").cookies,
            CookieBlockMode::CrossSiteBlocked
        );
        // reset بخطة المترجمة: يرجع للافتراضيات ولا يبقى مستثنى.
        s.set_ads_mode_for_host("a.example", AdBlockMode::Allow);
        s.set_noscript_blocked_for_host("a.example", true);
        s.set_auto_shred_for_host("a.example", AutoShredMode::AppExit);
        assert!(s.has_override("a.example"));
        s.reset_host("a.example");
        assert_eq!(s.for_host("a.example"), SiteShields::default());
        assert!(!s.has_override("a.example"));
        assert!(s.serialize().is_empty());
    }

    #[test]
    fn https_noscript_autoshred_roundtrip() {
        let mut s = SiteSettings::default();
        let site = SiteShields {
            https: HttpsUpgradeMode::StrictMode,
            noscript_blocked: true,
            auto_shred: AutoShredMode::LastTabClosed,
            ..Default::default()
        };
        s.set_for_host("a.example", site);
        assert_eq!(s.for_host("a.example"), site);
        let mut s2 = SiteSettings::default();
        s2.parse_into(&s.serialize());
        assert_eq!(s2.for_host("a.example"), site);
    }

    #[test]
    fn legacy_serialized_lines_migrate_defaults() {
        // صيغة قديمة: تجميل bool وبلا بصمة -> Standard/Balanced
        // وتجميل مشتق من مستوى الإعلانات لا عدواني مثبّت.
        let mut s = SiteSettings::default();
        s.parse_into("site=old.example;true;1;0;1;true\n");
        let old = s.for_host("old.example");
        assert_eq!(old.fingerprint, ControlType::Default);
        assert_eq!(old.cosmetic, ControlType::BlockThirdParty);
        // بصمة مجهولة في صيغة أحدث تسقط Default لا Block.
        s.parse_into("site=bad.example;true;1;0;1;true;99\n");
        assert_eq!(s.for_host("bad.example").fingerprint, ControlType::Default);
        // تجميل false قديم = Allow وإعلانات Allow تبقى.
        s.parse_into("site=off.example;true;2;2;2;false;0\n");
        let off = s.for_host("off.example");
        assert_eq!(off.cosmetic, ControlType::Allow);
        assert_eq!(off.fingerprint, ControlType::Allow);
        assert_eq!(off.farbling_level(), FarblingLevel::Off);
    }

    #[test]
    fn https_decision_standard_vs_strict_and_shields_off() {
        // PAR2-13 + LINK-06.1: Standard بلا خدمة
        // استثناءات أو بمنعها لا يرقّي، وبسماحها يرقّي؛
        // Strict يرقّي قسريًا حتى بلا خدمة، وإطفاء
        // Shields يمنع الكل. لا سماح مثبّت.
        let allowed = HttpsExceptionsService::Available {
            can_upgrade_to_https: true,
        };
        let denied = HttpsExceptionsService::Available {
            can_upgrade_to_https: false,
        };
        assert!(https_upgrade_decision(
            "http://example.com/",
            true,
            HttpsUpgradeMode::StandardMode,
            HttpsExceptionsService::Unavailable
        )
        .is_none());
        assert!(https_upgrade_decision(
            "http://example.com/",
            true,
            HttpsUpgradeMode::StandardMode,
            denied
        )
        .is_none());
        assert!(https_upgrade_decision(
            "http://example.com/",
            true,
            HttpsUpgradeMode::StandardMode,
            allowed
        )
        .is_some());
        assert!(https_upgrade_decision(
            "http://example.com/",
            true,
            HttpsUpgradeMode::StrictMode,
            HttpsExceptionsService::Unavailable
        )
        .is_some());
        assert!(https_upgrade_decision(
            "http://example.com/",
            true,
            HttpsUpgradeMode::StrictMode,
            denied
        )
        .is_some());
        assert!(https_upgrade_decision(
            "http://example.com/",
            false,
            HttpsUpgradeMode::StrictMode,
            allowed
        )
        .is_none());
        assert!(https_upgrade_decision(
            "http://example.com/",
            false,
            HttpsUpgradeMode::StandardMode,
            allowed
        )
        .is_none());
    }

    #[test]
    fn panel_data_and_domain_blocking_and_reduce_language() {
        let mut s = SiteSettings::default();
        let counters = BlockCounters {
            ads_trackers: 3,
            cookies_stripped: 1,
            https_upgrades: 2,
        };
        let panel = s.panel_data("Example.COM", counters);
        assert_eq!(panel.host, "example.com");
        assert_eq!(panel.fingerprint_mode, FingerprintMode::StandardMode);
        assert_eq!(panel.farbling_level, FarblingLevel::Balanced);
        assert!(!panel.has_site_override);
        assert_eq!(panel.counters.ads_trackers, 3);
        // قياسي + تخزين مؤقت = 1PES؛ عدواني = Aggressive؛
        // سماح الإعلانات = لا حجب نطاق.
        assert_eq!(
            s.domain_blocking_type("example.com", true),
            DomainBlockingType::FirstPartyEphemeralStorage
        );
        assert_eq!(
            s.domain_blocking_type("example.com", false),
            DomainBlockingType::None
        );
        s.set_ads_mode_for_host("example.com", AdBlockMode::Aggressive);
        assert_eq!(
            s.domain_blocking_type("example.com", false),
            DomainBlockingType::Aggressive
        );
        assert!(s.panel_data("example.com", counters).has_site_override);
        assert!(s.should_reduce_language_for("example.com", false));
        assert!(!s.should_reduce_language_for("example.com", true));
        s.set_fingerprint_mode_for_host("example.com", FingerprintMode::AllowMode);
        assert!(!s.should_reduce_language_for("example.com", false));
    }

    #[test]
    fn injection_for_site_respects_cosmetic_allow_and_disabled() {
        let e = FilterEngine::bundled();
        let standard = SiteShields::default();
        let js = e.injection_js_for_site("example.com", true, &standard);
        assert!(js.contains(".ad-banner"));
        assert!(js.contains("globalPrivacyControl"));
        let allow = standard.with_ads_mode(AdBlockMode::Allow);
        let js = e.injection_js_for_site("example.com", true, &allow);
        assert!(!js.contains(".ad-banner"));
        let disabled = SiteShields {
            enabled: false,
            ..standard
        };
        let js = e.injection_js_for_site("example.com", true, &disabled);
        assert!(!js.contains(".ad-banner"));
        assert!(!js.contains("globalPrivacyControl"));
    }
}
