//! مقابلات خدمات ONYX RUST الخاصة بنا — SPEC بندا 25/26
//! (قرارا عبد الله 2026-12-18 15:26 و16:31 Cairo): الخدمات
//! كاملة زي Brave في الشكل والاستعمال والقدرات، بخدماتنا
//! المقابلة الخاصة حيث الخدمة خادمية، لا بنسخ نقاط Brave
//! أو مفاتيحها أو وجهاتها.
//!
//! ما هنا: لكل خدمة من الست عشرة مقابل محلي كامل المنطق
//! (حالة وبروتوكول وقرارات) مختبر، وواجهة تهيئة صريحة
//! لوجهة خدمتنا نحن. ما ليس هنا ولا يُدّعى: أي خادم منشور
//! أو نطاق محجوز أو حساب مزود أو شبكة حية. لا طلب شبكة
//! يخرج افتراضيًا: النقل [`Transport`] يحقنه المضيف،
//! وافتراضيًا [`NoTransport`] يفشل مغلقًا. الاستثناء
//! الوحيد المعلن [`loopback`]: خادم/عميل اختباري صريح
//! الاستدعاء يرتبط بـ127.0.0.1 فقط ويرفض غير المحلي،
//! لإثبات البروتوكول محليًا لا لخدمة منشورة. حتى
//! تُهيَّأ وجهة صالحة صراحة، كل فعل خادمي يرجع بوابة
//! [`Gate::NotConfigured`] — لا نجاح كاذب ولا رجوع صامت
//! لأي خدمة خارجية.
//!
//! الربط بـshell: الكريت يعتمد على كريتات الخدمات الحالية
//! التي يعتمد عليها shell أصلًا ويعيد استعمال قراراتها
//! المترجمة عبر واجهاتها، ويعرض [`shell_bridge`] سطحًا
//! جاهزًا (صفوف واجهة وبوابات بمعنى `ServiceGate` في
//! `link_crates`) يستدعيه مالك shell بخطافه؛ لم يُعدَّل
//! `Cargo`/`lib` في shell ولا `cef-host` ولا صفحات
//! الأسرار في هذا العمل (حدّ الفريق). التفصيل والجدول في
//! `docs/TEAM7-SERVICES-AR.md`.

#![forbid(unsafe_code)]

pub mod account;
pub mod ads;
pub mod crypto;
pub mod email_aliases;
pub mod leo;
pub mod loopback;
pub mod news;
pub mod p3a;
pub mod protocol;
pub mod psst;
pub mod rewards;
pub mod search;
pub mod shell_bridge;
pub mod sync;
pub mod talk;
pub mod tor;
pub mod translate;
pub mod updates;
pub mod vpn;
pub mod web_discovery;

/// الخدمات الست عشرة بترتيب مهمة الفريق.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ServiceId {
    Sync,
    Translate,
    Leo,
    News,
    Search,
    Account,
    Talk,
    Updates,
    P3a,
    WebDiscovery,
    Psst,
    EmailAliases,
    Vpn,
    Tor,
    Rewards,
    Ads,
}

impl ServiceId {
    pub const ALL: [ServiceId; 16] = [
        ServiceId::Sync,
        ServiceId::Translate,
        ServiceId::Leo,
        ServiceId::News,
        ServiceId::Search,
        ServiceId::Account,
        ServiceId::Talk,
        ServiceId::Updates,
        ServiceId::P3a,
        ServiceId::WebDiscovery,
        ServiceId::Psst,
        ServiceId::EmailAliases,
        ServiceId::Vpn,
        ServiceId::Tor,
        ServiceId::Rewards,
        ServiceId::Ads,
    ];

    /// مفتاح تهيئة ثابت لكل خدمة (يُستعمل في ملف إعداداتنا
    /// وفي مسارات خدمتنا، لا اسم Brave ولا وجهته).
    pub const fn key(self) -> &'static str {
        match self {
            ServiceId::Sync => "sync",
            ServiceId::Translate => "translate",
            ServiceId::Leo => "assistant",
            ServiceId::News => "news",
            ServiceId::Search => "search",
            ServiceId::Account => "account",
            ServiceId::Talk => "talk",
            ServiceId::Updates => "updates",
            ServiceId::P3a => "p3a",
            ServiceId::WebDiscovery => "web-discovery",
            ServiceId::Psst => "psst",
            ServiceId::EmailAliases => "email-aliases",
            ServiceId::Vpn => "vpn",
            ServiceId::Tor => "tor",
            ServiceId::Rewards => "rewards",
            ServiceId::Ads => "ads",
        }
    }

    /// رمز سلكي ثابت لبروتوكولنا (لا يتغير بإعادة ترتيب).
    pub const fn code(self) -> u8 {
        match self {
            ServiceId::Sync => 1,
            ServiceId::Translate => 2,
            ServiceId::Leo => 3,
            ServiceId::News => 4,
            ServiceId::Search => 5,
            ServiceId::Account => 6,
            ServiceId::Talk => 7,
            ServiceId::Updates => 8,
            ServiceId::P3a => 9,
            ServiceId::WebDiscovery => 10,
            ServiceId::Psst => 11,
            ServiceId::EmailAliases => 12,
            ServiceId::Vpn => 13,
            ServiceId::Tor => 14,
            ServiceId::Rewards => 15,
            ServiceId::Ads => 16,
        }
    }

    pub fn from_code(code: u8) -> Option<Self> {
        Self::ALL.iter().copied().find(|id| id.code() == code)
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|id| id.key() == key)
    }

    /// هل تحتاج الخدمة خادمًا حقيقيًا لقدرتها الكاملة؟
    /// Tor وحده شبه محلي (شبكة عامة + عميل محلي).
    pub const fn needs_server(self) -> bool {
        !matches!(self, ServiceId::Tor)
    }

    /// هل تتطلب موافقة صريحة قبل أي إرسال (opt-in كما
    /// الأصل)؟ التحديثات وحدها لازمة للأمان فلا opt-in.
    pub const fn requires_consent(self) -> bool {
        !matches!(self, ServiceId::Updates | ServiceId::Tor)
    }
}

/// بوابة أي فعل خدمي. المعنى مطابق لبوابة shell الحالية
/// (`ServiceGate` في `link_crates.rs`) وموسّع بحالتي
/// الجاهزية الصريحتين حتى لا يُخلط «مهيأ» بـ«منشور».
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gate {
    /// الميزة مطفأة بقرار/سياسة؛ لا فعل أصلًا.
    DisabledByDecision,
    /// لا وجهة خدمتنا مهيأة بعد؛ المقابل المحلي وحده يعمل.
    NotConfigured,
    /// وجهة مهيأة لكن بلا موافقة مستخدم صريحة بعد.
    NeedsConsent,
    /// المقابل المحلي جاهز ويعمل بلا خادم (اختبار/محلي).
    ReadyLocal,
    /// وجهة خدمتنا مهيأة وصالحة الشكل؛ لم تُتحقق حيًا هنا
    /// ولا يُدّعى أنها منشورة أو تعمل.
    ReadyConfiguredUnverified,
}

/// وجهة خدمتنا نحن بعد التحقق من شكلها. لا تُبنى إلا بـ
/// [`Endpoint::parse`]، فلا وجهة Brave ولا نص صريح بعيد
/// ولا بيانات اعتماد مضمّنة تمرّ.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Endpoint {
    origin: String,
    host: String,
    port: Option<u16>,
    local: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EndpointError {
    Empty,
    /// مخطط غير https (وhttp لغير المحلي).
    Scheme,
    /// وجهة Brave أو نطاقها: ممنوعة ببند 25.
    ForbiddenHost,
    /// بيانات اعتماد/استعلام/جزء في الوجهة.
    CredentialsOrQuery,
    MalformedHost,
    /// مسار غير جذري في الوجهة: الوجهة أصل فقط، والمسار
    /// يأتي من طلب الخدمة لا من التهيئة صامتًا.
    PathNotAllowed,
}

/// تحقق مضيف عارٍ (بلا مخطط/منفذ) بنفس قواعد الوجهة:
/// وسوم DNS صالحة أو IP صالح، ولا نطاق Brave. يرجع
/// الصورة المطبعة صغيرة الحروف. يستعمله نطاق الأسماء
/// المستعارة وغيره بدل نسخ القواعد.
pub fn validate_host(host: &str) -> Result<String, EndpointError> {
    let host = host.trim().to_ascii_lowercase();
    if host.is_empty() || host.len() > 253 {
        return Err(EndpointError::MalformedHost);
    }
    if let Ok(ip) = host.parse::<std::net::IpAddr>() {
        return Ok(ip.to_string());
    }
    // شكل IP رقمي فاسد (999.1.1.1 / 127.1) لا يمرّ كاسم.
    if host.bytes().all(|b| b.is_ascii_digit() || b == b'.') {
        return Err(EndpointError::MalformedHost);
    }
    for label in host.split('.') {
        if label.is_empty()
            || label.len() > 63
            || label.starts_with('-')
            || label.ends_with('-')
            || !label
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-')
        {
            return Err(EndpointError::MalformedHost);
        }
    }
    // حارس بند 25: لا وجهة Brave بأي نطاقها المعروف.
    // هذا رفض لا استعمال؛ القائمة للمنع فقط.
    for suffix in [
        "brave.com",
        "brave.app",
        "brave.software",
        "bravesoftware.com",
    ] {
        if host == suffix || host.ends_with(&format!(".{suffix}")) {
            return Err(EndpointError::ForbiddenHost);
        }
    }
    Ok(host)
}

fn host_is_local(host: &str) -> bool {
    if host == "localhost" || host.ends_with(".localhost") {
        return true;
    }
    host.parse::<std::net::IpAddr>()
        .map(|ip| ip.is_loopback())
        .unwrap_or(false)
}

impl Endpoint {
    pub fn parse(url: &str) -> Result<Self, EndpointError> {
        let url = url.trim();
        if url.is_empty() {
            return Err(EndpointError::Empty);
        }
        if url.bytes().any(|b| b <= b' ' || b == 0x7f || b == b'\\') {
            return Err(EndpointError::MalformedHost);
        }
        let (scheme_raw, rest) = url.split_once("://").ok_or(EndpointError::Scheme)?;
        let scheme = scheme_raw.to_ascii_lowercase();
        if scheme != "https" && scheme != "http" {
            return Err(EndpointError::Scheme);
        }
        if rest.contains('@') || rest.contains('?') || rest.contains('#') {
            return Err(EndpointError::CredentialsOrQuery);
        }
        let (authority, path) = match rest.split_once('/') {
            Some((a, p)) => (a, p),
            None => (rest, ""),
        };
        if !path.is_empty() {
            return Err(EndpointError::PathNotAllowed);
        }
        // سلطة: مضيف[:منفذ] أو [IPv6][:منفذ]، منفذ 1..=65535.
        let (host_raw, port) = if let Some(after_bracket) = authority.strip_prefix('[') {
            let (inside, tail) = after_bracket
                .split_once(']')
                .ok_or(EndpointError::MalformedHost)?;
            let port = match tail {
                "" => None,
                _ => Some(tail.strip_prefix(':').ok_or(EndpointError::MalformedHost)?),
            };
            (inside.to_string(), port)
        } else if let Some((h, p)) = authority.rsplit_once(':') {
            if h.contains(':') {
                return Err(EndpointError::MalformedHost);
            }
            (h.to_string(), Some(p))
        } else {
            (authority.to_string(), None)
        };
        let port = match port {
            None => None,
            Some(p) => {
                if p.is_empty() || !p.bytes().all(|b| b.is_ascii_digit()) {
                    return Err(EndpointError::MalformedHost);
                }
                let value: u32 = p.parse().map_err(|_| EndpointError::MalformedHost)?;
                if value == 0 || value > 65535 {
                    return Err(EndpointError::MalformedHost);
                }
                Some(value as u16)
            }
        };
        let host = validate_host(&host_raw)?;
        let local = host_is_local(&host);
        if scheme == "http" && !local {
            return Err(EndpointError::Scheme);
        }
        if !local && !host.contains('.') && host.parse::<std::net::IpAddr>().is_err() {
            return Err(EndpointError::MalformedHost);
        }
        let authority_out = if host.contains(':') {
            format!("[{host}]")
        } else {
            host.clone()
        };
        let origin = match port {
            Some(p) => format!("{scheme}://{authority_out}:{p}"),
            None => format!("{scheme}://{authority_out}"),
        };
        Ok(Self {
            origin,
            host,
            port,
            local,
        })
    }

    pub fn origin(&self) -> &str {
        &self.origin
    }
    pub fn host(&self) -> &str {
        &self.host
    }
    pub fn port(&self) -> Option<u16> {
        self.port
    }
    pub fn is_local(&self) -> bool {
        self.local
    }
    /// مسار على خدمتنا نحن فقط. التحقق الصارم من المسار
    /// عند [`Registry::call`] قبل أي نقل.
    pub fn url(&self, path: &str) -> String {
        format!("{}/{}", self.origin, path.trim_start_matches('/'))
    }
}

/// تهيئة خدمة واحدة: وجهة اختيارية + تفعيل + موافقة.
/// الافتراضي كله مطفأ وغير مهيأ (فشل مغلق).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ServiceConfig {
    pub endpoint: Option<Endpoint>,
    pub enabled: bool,
    pub consent: bool,
}

impl ServiceConfig {
    pub fn gate(&self, id: ServiceId) -> Gate {
        if !self.enabled {
            return Gate::DisabledByDecision;
        }
        match &self.endpoint {
            None => Gate::NotConfigured,
            Some(ep) => {
                if id.requires_consent() && !self.consent {
                    Gate::NeedsConsent
                } else if ep.is_local() {
                    Gate::ReadyLocal
                } else {
                    Gate::ReadyConfiguredUnverified
                }
            }
        }
    }
    /// هل يجوز محاولة فعل خادمي عبر النقل المحقون؟
    pub fn may_call_server(&self, id: ServiceId) -> bool {
        matches!(
            self.gate(id),
            Gate::ReadyLocal | Gate::ReadyConfiguredUnverified
        )
    }
}

/// طلب لخدمتنا نحن. الجسم بايتات بروتوكولنا؛ لا ترويسات
/// سرية هنا (التوكن يضيفه المضيف عند حد النقل).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    pub service: ServiceId,
    pub method: &'static str,
    pub url: String,
    pub body: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Response {
    pub status: u16,
    pub body: Vec<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransportError {
    /// لا نقل محقون: الحالة الافتراضية الصريحة.
    NoTransport,
    /// البوابة منعت المحاولة قبل النقل.
    Gated(Gate),
    /// طريقة/مسار/جسم طلب فاسد الشكل: رُفض قبل النقل
    /// (حقن ترويسات أو هروب مسار أو حجم فوق الحد).
    InvalidRequest,
    Failed,
}

/// حد جسم طلب/رد خدمي واحد في بروتوكولنا المحلي.
pub const MAX_BODY_BYTES: usize = 1024 * 1024;

/// تحقق طريقة ومسار طلب قبل أي نقل: طرق معروفة فقط،
/// ومسار نسبي بلا هروب (`..`) ولا مخطط ولا تحكم/مسافات
/// ولا جزء (`#`). الاستعلام مسموح بلا تحكم.
pub fn validate_request(method: &str, path: &str, body_len: usize) -> Result<(), TransportError> {
    if !matches!(method, "GET" | "POST" | "PUT" | "PATCH" | "DELETE" | "HEAD") {
        return Err(TransportError::InvalidRequest);
    }
    if body_len > MAX_BODY_BYTES || path.is_empty() || path.len() > 2048 {
        return Err(TransportError::InvalidRequest);
    }
    if path.contains("://")
        || path.starts_with("//")
        || path.contains('#')
        || path.bytes().any(|b| b <= b' ' || b == 0x7f || b == b'\\')
    {
        return Err(TransportError::InvalidRequest);
    }
    let path_only = path.split('?').next().unwrap_or("");
    if path_only
        .split('/')
        .any(|segment| segment == ".." || segment == ".")
    {
        return Err(TransportError::InvalidRequest);
    }
    // هروب مشفر (%2e%2e / %2f / %5c) أو ترميز مزدوج
    // (%252e) قد يفكّه خادم لاحق إلى هروب مسار؛ يُرفض
    // قبل النقل بدل الاعتماد على فكّ كل خادم.
    let lower = path_only.to_ascii_lowercase();
    if ["%2e", "%2f", "%5c", "%252e", "%252f", "%255c"]
        .iter()
        .any(|needle| lower.contains(needle))
    {
        return Err(TransportError::InvalidRequest);
    }
    Ok(())
}

/// نقل يحقنه المضيف (CEF/شبكة). افتراضيًا لا مقبس يُفتح
/// ولا وجهة إلا من التهيئة؛ [`loopback`] وحده الاستثناء
/// المحلي الصريح.
pub trait Transport {
    fn send(&mut self, request: &Request) -> Result<Response, TransportError>;
}

pub struct NoTransport;
impl Transport for NoTransport {
    fn send(&mut self, _request: &Request) -> Result<Response, TransportError> {
        Err(TransportError::NoTransport)
    }
}

/// سجل تهيئة الخدمات الست عشرة كلها في مكان واحد (طبقة
/// الإعداد المركزي التي أوصت بها دراسات SVC-STUDY).
#[derive(Debug, Clone, Default)]
pub struct Registry {
    configs: Vec<(ServiceId, ServiceConfig)>,
}

impl Registry {
    pub fn new() -> Self {
        Self {
            configs: ServiceId::ALL
                .iter()
                .map(|id| (*id, ServiceConfig::default()))
                .collect(),
        }
    }

    pub fn config(&self, id: ServiceId) -> &ServiceConfig {
        &self.configs.iter().find(|(s, _)| *s == id).unwrap().1
    }

    pub fn configure(
        &mut self,
        id: ServiceId,
        endpoint_url: Option<&str>,
        enabled: bool,
        consent: bool,
    ) -> Result<Gate, EndpointError> {
        let endpoint = match endpoint_url {
            Some(u) => Some(Endpoint::parse(u)?),
            None => None,
        };
        let slot = &mut self.configs.iter_mut().find(|(s, _)| *s == id).unwrap().1;
        slot.endpoint = endpoint;
        slot.enabled = enabled;
        slot.consent = consent;
        Ok(slot.gate(id))
    }

    pub fn gate(&self, id: ServiceId) -> Gate {
        self.config(id).gate(id)
    }

    /// كل الخدمات وبواباتها بترتيب ثابت لجدول الحالة.
    pub fn status_table(&self) -> Vec<(ServiceId, Gate)> {
        ServiceId::ALL
            .iter()
            .map(|id| (*id, self.gate(*id)))
            .collect()
    }

    /// محاولة طلب خادمي: البوابة أولًا، فلا يصل النقل
    /// طلبٌ لخدمة غير مهيأة/غير موافق عليها أبدًا.
    pub fn call(
        &self,
        transport: &mut dyn Transport,
        id: ServiceId,
        method: &'static str,
        path: &str,
        body: Vec<u8>,
    ) -> Result<Response, TransportError> {
        let cfg = self.config(id);
        if !cfg.may_call_server(id) {
            return Err(TransportError::Gated(cfg.gate(id)));
        }
        validate_request(method, path, body.len())?;
        let endpoint = cfg.endpoint.as_ref().unwrap();
        let response = transport.send(&Request {
            service: id,
            method,
            url: endpoint.url(path),
            body,
        })?;
        // رد فوق حد البروتوكول لا يمرّ للمستهلك مهما كان
        // النقل المحقون (دفاع ضد خادم/نقل مخترق يغرق الذاكرة).
        if response.body.len() > MAX_BODY_BYTES {
            return Err(TransportError::Failed);
        }
        Ok(response)
    }
}

/// رابط محتوى ويب صالح للعرض/الفتح (مقال/نتيجة/خلاصة):
/// http/https فقط، مضيف صالح الشكل، بلا بيانات اعتماد
/// ولا تحكم/مسافات. هذا رابط محتوى لا وجهة خدمة، فلا
/// حارس نطاقات هنا؛ وجهات خدمتنا تمرّ بـ[`Endpoint`]
/// وحدها. يمنع `javascript:`/`data:`/`file:` من الوصول
/// لصفحات shell كروابط قابلة للنقر.
pub fn valid_web_url(url: &str) -> bool {
    if url.is_empty() || url.len() > 4096 {
        return false;
    }
    if url
        .bytes()
        .any(|b| b <= b' ' || b == 0x7f || b == b'\\' || b == b'"' || b == b'<' || b == b'>')
    {
        return false;
    }
    let Some((scheme, rest)) = url.split_once("://") else {
        return false;
    };
    if !scheme.eq_ignore_ascii_case("https") && !scheme.eq_ignore_ascii_case("http") {
        return false;
    }
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    if authority.is_empty() || authority.contains('@') {
        return false;
    }
    let host = if let Some(after) = authority.strip_prefix('[') {
        match after.split_once(']') {
            Some((inside, tail)) => {
                if !tail.is_empty()
                    && !tail.strip_prefix(':').is_some_and(|p| {
                        !p.is_empty()
                            && p.bytes().all(|b| b.is_ascii_digit())
                            && p.parse::<u32>().is_ok_and(|v| (1..=65535).contains(&v))
                    })
                {
                    return false;
                }
                inside.to_string()
            }
            None => return false,
        }
    } else if let Some((h, p)) = authority.rsplit_once(':') {
        if h.contains(':')
            || p.is_empty()
            || !p.bytes().all(|b| b.is_ascii_digit())
            || !p.parse::<u32>().is_ok_and(|v| (1..=65535).contains(&v))
        {
            return false;
        }
        h.to_string()
    } else {
        authority.to_string()
    };
    // validate_host يرفض نطاقات Brave كوجهات؛ لرابط محتوى
    // نتحقق من الشكل فقط، فنمرّ المضيف بعد استبدال أي
    // لاحقة محظورة بفحص شكلي مكافئ عبر فحص الوسوم هنا.
    let host_l = host.to_ascii_lowercase();
    if let Ok(ip) = host_l.parse::<std::net::IpAddr>() {
        return !ip.is_unspecified();
    }
    if host_l.bytes().all(|b| b.is_ascii_digit() || b == b'.') {
        return false;
    }
    host_l.split('.').all(|label| {
        !label.is_empty()
            && label.len() <= 63
            && !label.starts_with('-')
            && !label.ends_with('-')
            && label
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-')
    }) && host_l.len() <= 253
}

/// نص حر محدود الطول وخالٍ من محارف التحكم (عدا سطر
/// جديد/تاب عند السماح): حدّ مدخلات الواجهة المشترك.
pub fn bounded_text(text: &str, max_chars: usize, allow_newline: bool) -> bool {
    text.chars().count() <= max_chars
        && text
            .chars()
            .all(|c| !c.is_control() || (allow_newline && matches!(c, '\n' | '\t')))
}

/// هروب JSON نصي بسيط لتصدير المحادثات/الخلاصات محليًا.
pub fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn endpoint_rejects_brave_and_plaintext_remote() {
        // وجهات Brave مرفوضة كحارس بند 25 (لا تُستعمل).
        assert_eq!(
            Endpoint::parse("https://search.brave.com"),
            Err(EndpointError::ForbiddenHost)
        );
        assert_eq!(
            Endpoint::parse("https://account.brave.software"),
            Err(EndpointError::ForbiddenHost)
        );
        // TF-01: brave.app نطاق Brave أيضًا (وجهة المساعد
        // leo-ai.brave.app كانت تمرّ قبل هذا الإصلاح).
        assert_eq!(
            Endpoint::parse("https://leo-ai.brave.app"),
            Err(EndpointError::ForbiddenHost)
        );
        assert_eq!(
            Endpoint::parse("https://brave.app"),
            Err(EndpointError::ForbiddenHost)
        );
        // لا رفض زائد: نطاق يشبهه دون أن يكونه يمرّ.
        assert!(Endpoint::parse("https://notbrave.app").is_ok());
        assert!(Endpoint::parse("https://brave.app.example.com").is_ok());
        assert_eq!(
            Endpoint::parse("http://services.example.com"),
            Err(EndpointError::Scheme)
        );
        assert_eq!(
            Endpoint::parse("https://user:pw@services.example.com"),
            Err(EndpointError::CredentialsOrQuery)
        );
        assert!(Endpoint::parse("https://services.example.com").is_ok());
        assert!(Endpoint::parse("http://localhost:8443").unwrap().is_local());
        assert!(Endpoint::parse("http://127.0.0.1:9000").unwrap().is_local());
    }

    #[test]
    fn registry_fails_closed_until_configured_and_consented() {
        let mut reg = Registry::new();
        assert_eq!(reg.status_table().len(), 16);
        let mut no = NoTransport;
        // افتراضيًا: مطفأ، فلا نقل.
        assert_eq!(
            reg.call(&mut no, ServiceId::Sync, "POST", "v1/commit", vec![]),
            Err(TransportError::Gated(Gate::DisabledByDecision))
        );
        // مفعّل بلا وجهة: غير مهيأ.
        assert_eq!(
            reg.configure(ServiceId::Sync, None, true, true).unwrap(),
            Gate::NotConfigured
        );
        // وجهة بعيدة بلا موافقة: يحتاج موافقة، ولا يُدّعى نشر.
        assert_eq!(
            reg.configure(
                ServiceId::Sync,
                Some("https://sync.example.com"),
                true,
                false
            )
            .unwrap(),
            Gate::NeedsConsent
        );
        assert_eq!(
            reg.configure(
                ServiceId::Sync,
                Some("https://sync.example.com"),
                true,
                true
            )
            .unwrap(),
            Gate::ReadyConfiguredUnverified
        );
        // محلي مهيأ + موافقة: جاهز محليًا، والنقل الافتراضي
        // يفشل صراحة بدل نجاح كاذب.
        reg.configure(ServiceId::Sync, Some("http://localhost:8443"), true, true)
            .unwrap();
        assert_eq!(reg.gate(ServiceId::Sync), Gate::ReadyLocal);
        assert_eq!(
            reg.call(&mut no, ServiceId::Sync, "POST", "v1/commit", vec![1]),
            Err(TransportError::NoTransport)
        );
    }

    #[test]
    fn endpoint_hardening_ports_ipv6_canonical_and_path() {
        // منفذ فوق الحد/صفر كان يمرّ قبل TEAM8.
        assert_eq!(
            Endpoint::parse("https://services.example.com:99999"),
            Err(EndpointError::MalformedHost)
        );
        assert_eq!(
            Endpoint::parse("http://localhost:0"),
            Err(EndpointError::MalformedHost)
        );
        // مسار غير جذري كان يُبتلع صامتًا.
        assert_eq!(
            Endpoint::parse("https://services.example.com/v1"),
            Err(EndpointError::PathNotAllowed)
        );
        assert!(Endpoint::parse("https://services.example.com/").is_ok());
        // تطبيع حالة المخطط/المضيف ووسوم فاسدة وIP رقمي فاسد.
        let ep = Endpoint::parse("HTTPS://Services.Example.COM:8443").unwrap();
        assert_eq!(ep.origin(), "https://services.example.com:8443");
        assert_eq!(ep.port(), Some(8443));
        assert_eq!(
            Endpoint::parse("https://-bad.example.com"),
            Err(EndpointError::MalformedHost)
        );
        assert_eq!(
            Endpoint::parse("https://999.1.1.1"),
            Err(EndpointError::MalformedHost)
        );
        // loopback كامل: 127/8 و::1 و*.localhost.
        assert!(Endpoint::parse("http://127.0.0.2:9000").unwrap().is_local());
        assert!(Endpoint::parse("http://[::1]:9000").unwrap().is_local());
        assert_eq!(
            Endpoint::parse("http://[::1]:9000").unwrap().origin(),
            "http://[::1]:9000"
        );
        assert!(Endpoint::parse("http://sync.localhost:9000")
            .unwrap()
            .is_local());
        assert_eq!(
            Endpoint::parse("http://192.168.1.1:9000"),
            Err(EndpointError::Scheme)
        );
    }

    #[test]
    fn registry_rejects_injected_method_path_and_oversize() {
        let mut reg = Registry::new();
        reg.configure(ServiceId::Sync, Some("http://localhost:8443"), true, true)
            .unwrap();
        let mut no = NoTransport;
        for (method, path) in [
            ("POST\r\nInjected: x", "v1/commit"),
            ("POST", "../admin"),
            ("POST", "v1/../admin"),
            ("POST", "https://evil.example.com/x"),
            ("POST", "//evil.example.com/x"),
            ("POST", "v1/commit#frag"),
            ("FETCH", "v1/commit"),
            ("POST", "v1/%2e%2e/admin"),
            ("POST", "v1/%252e%252e/admin"),
            ("POST", "v1/..%2fadmin"),
        ] {
            assert_eq!(
                reg.call(&mut no, ServiceId::Sync, method, path, vec![]),
                Err(TransportError::InvalidRequest),
                "{method} {path}"
            );
        }
        assert_eq!(
            reg.call(
                &mut no,
                ServiceId::Sync,
                "POST",
                "v1/commit",
                vec![0u8; MAX_BODY_BYTES + 1]
            ),
            Err(TransportError::InvalidRequest)
        );
        // رموز الخدمات ثابتة ومتقابلة.
        for id in ServiceId::ALL {
            assert_eq!(ServiceId::from_code(id.code()), Some(id));
            assert_eq!(ServiceId::from_key(id.key()), Some(id));
        }
        assert_eq!(ServiceId::from_code(0), None);
        assert_eq!(ServiceId::from_code(17), None);
    }

    #[test]
    fn updates_need_no_consent_but_still_need_endpoint() {
        let mut reg = Registry::new();
        assert_eq!(
            reg.configure(
                ServiceId::Updates,
                Some("https://updates.example.com"),
                true,
                false
            )
            .unwrap(),
            Gate::ReadyConfiguredUnverified
        );
    }
    #[test]
    fn web_url_validator_blocks_script_and_credential_urls() {
        assert!(valid_web_url("https://example.com/a?b=1#frag"));
        assert!(valid_web_url("http://127.0.0.1:8080/feed"));
        for bad in [
            "javascript:alert(1)",
            "data:text/html,<script>1</script>",
            "file:///etc/passwd",
            "https://user:pw@example.com/",
            "https://example.com:99999/",
            "https://999.1.1.1/",
            "https://exa mple.com/",
            "//example.com/path",
            "https://0.0.0.0/",
        ] {
            assert!(!valid_web_url(bad), "{bad}");
        }
        assert!(bounded_text("أهلًا", 10, false));
        assert!(!bounded_text("a\u{0}b", 10, true));
        assert!(!bounded_text("طويل جدًا هنا", 3, false));
    }
}
