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
//! يخرج من هذا الكريت أصلًا: النقل [`Transport`] يحقنه
//! المضيف، وافتراضيًا [`NoTransport`] يفشل مغلقًا. حتى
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
pub mod news;
pub mod p3a;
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
}

impl Endpoint {
    pub fn parse(url: &str) -> Result<Self, EndpointError> {
        let url = url.trim();
        if url.is_empty() {
            return Err(EndpointError::Empty);
        }
        let (scheme, rest) = url.split_once("://").ok_or(EndpointError::Scheme)?;
        if scheme != "https" && scheme != "http" {
            return Err(EndpointError::Scheme);
        }
        if rest.contains('@') || rest.contains('?') || rest.contains('#') {
            return Err(EndpointError::CredentialsOrQuery);
        }
        let authority = rest.split('/').next().unwrap_or("");
        let host = authority
            .rsplit_once(':')
            .map(|(h, p)| {
                if p.is_empty() || !p.bytes().all(|b| b.is_ascii_digit()) {
                    ""
                } else {
                    h
                }
            })
            .unwrap_or(authority)
            .to_ascii_lowercase();
        if host.is_empty()
            || host.starts_with('.')
            || host.ends_with('.')
            || host.contains("..")
            || !host
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-')
        {
            return Err(EndpointError::MalformedHost);
        }
        // حارس بند 25: لا وجهة Brave بأي نطاقها المعروف.
        // هذا رفض لا استعمال؛ القائمة للمنع فقط.
        for suffix in ["brave.com", "brave.software", "bravesoftware.com"] {
            if host == suffix || host.ends_with(&format!(".{suffix}")) {
                return Err(EndpointError::ForbiddenHost);
            }
        }
        let local = host == "localhost" || host == "127.0.0.1";
        if scheme == "http" && !local {
            return Err(EndpointError::Scheme);
        }
        if !local && !host.contains('.') {
            return Err(EndpointError::MalformedHost);
        }
        Ok(Self {
            origin: format!("{scheme}://{authority}"),
            host,
            local,
        })
    }

    pub fn origin(&self) -> &str {
        &self.origin
    }
    pub fn host(&self) -> &str {
        &self.host
    }
    pub fn is_local(&self) -> bool {
        self.local
    }
    /// مسار على خدمتنا نحن فقط.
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
    Failed,
}

/// نقل يحقنه المضيف (CEF/شبكة). هذا الكريت لا يفتح
/// مقبسًا ولا يعرف وجهة إلا من التهيئة.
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
        let endpoint = cfg.endpoint.as_ref().unwrap();
        transport.send(&Request {
            service: id,
            method,
            url: endpoint.url(path),
            body,
        })
    }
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
}
