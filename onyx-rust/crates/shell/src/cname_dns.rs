//! حلّال CNAME حي محلي لفكّ إخفاء المتعقبات في مسار
//! طلبات stage6/stage7 (TEAM8-TF456 ثم TEAM9): استعلام DNS سلكي حقيقي
//! (QTYPE=A؛ ردّه يحمل سجلات CNAME في سلسلة الاسم
//! المستعار، وبعض المحلّلات ترفض QTYPE=CNAME أصلًا —
//! مثبت على محلّل بيئة Muse) عبر UDP إلى خادم أسماء
//! النظام من
//! `/etc/resolv.conf`، بلا تبعيات خارجية وبلا
//! `getaddrinfo` — اسم `AI_CANONNAME` الكنسي لا يضمن
//! هدف CNAME (على بيئة Muse الحالية يعيد الاسم نفسه
//! دائمًا لأن DNSها مسطّح)، فلا يُبنى قرار عليه.
//!
//! لماذا غير حاجب: `OnBeforeResourceLoad` على خيط
//! إدخال/إخراج CEF؛ استعلام متزامن لكل مضيف غير
//! مخزّن يجمّد طلبات الصفحة كلها عند بطء DNS. هنا
//! `resolve_cname` يقرأ الكاش فقط ويرجع فورًا، وغياب
//! المضيف يطلق خيط استعلام واحدًا بسقف تزامن فيملأ
//! الكاش للطلب/الصفحة التاليين. TEAM9 قلّل ثمن أول
//! طلب: مسار القرار ينتظر امتلاء الكاش انتظارًا
//! محدودًا (`resolve_cname_waiting`، ميزانية يضبطها
//! Shields لأول طلب مموّه مرشح فقط) ثم يفشل مفتوحًا
//! والاستعلام الخلفي يكمل. إن انتهت ميزانية انتظار
//! مرة، يُكبح الانتظار 5 ثوانٍ (DNS بطيء) فلا تتراكم
//! تأخيرات متسلسلة على صفحة واحدة. لا تجميد مفتوح.
//!
//! حدود صريحة:
//! - فشل/مهلة/رد فاسد = لا فكّ (fail-open كقرار
//!   الحجب المباشر وحده). TEAM10: الرد المقتطع (TC)
//!   يُعاد عبر TCP لنفس الخادم، وفشل خادم أسماء يجرّب
//!   التالي في resolv.conf قبل القاطع، وسلسلة CNAME
//!   كاملة في رد واحد تُخزّن كل قفزاتها فلا استعلام
//!   لكل قفزة. قاطع دائرة يوقف الاستعلامات 60 ثانية
//!   بعد فشل الخوادم كلها حتى لا تتحول DNS معطوبة
//!   لخيوط متراكمة.
//! - لا خادم أسماء مكتشف (Windows بلا resolv.conf
//!   مثلًا) = لا استعلام أصلًا؛ عقد المضيف هناك حقن
//!   خادم/حلّال من طبقة شبكته، ولا يُخترع خادم عام.
//! - الاستعلام يذهب لخادم نظام التشغيل نفسه الذي
//!   يحلّ به CEF حاليًا (لا DoH مضبوط في المضيف)؛ إن
//!   فُعّل DoH لاحقًا وجب إطفاء هذا الحلّال أو تمريره
//!   عبر القناة نفسها حتى لا يتسرب اسم مضيف خارجها.
//!   مفتاح إطفاء فوري: `ONYX_DISABLE_CNAME_UNCLOAK=1`.
//! - كاش موجب بTTL السجل مقيّدًا 30..3600 ثانية،
//!   وسالب 60 ثانية، وسقف إدخالات بالأقدم خروجًا.

use std::collections::{HashMap, HashSet, VecDeque};
use std::io::{Read, Write};
use std::net::{IpAddr, SocketAddr, TcpStream, UdpSocket};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use onyx_rust_adblock::CnameResolver;

const MAX_CACHE_ENTRIES: usize = 1024;
const MAX_IN_FLIGHT: usize = 8;
const NEGATIVE_TTL: Duration = Duration::from_secs(60);
const CIRCUIT_OPEN_FOR: Duration = Duration::from_secs(60);
const QUERY_TIMEOUT: Duration = Duration::from_millis(2000);
/// كبح الانتظار بعد انتهاء ميزانية مرة (DNS بطيء):
/// طلبات لاحقة تطلق خلفية بلا انتظار حتى تنقضي.
const SLOW_DNS_SUPPRESS: Duration = Duration::from_secs(5);

struct CacheEntry {
    target: Option<String>,
    expires: Instant,
}

struct Inner {
    cache: HashMap<String, CacheEntry>,
    order: VecDeque<String>,
    in_flight: HashSet<String>,
    circuit_open_until: Option<Instant>,
    slow_until: Option<Instant>,
}

#[cfg(test)]
type QueryFn = dyn Fn(&str) -> Result<Option<(String, Duration)>, ()> + Send + Sync;

struct Shared {
    nameservers: Vec<SocketAddr>,
    timeout: Duration,
    disabled: bool,
    inner: Mutex<Inner>,
    /// يُخطر منتظري أول طلب عند امتلاء الكاش/فشل الاستعلام.
    done: Condvar,
    active_queries: AtomicUsize,
    /// حقن اختبارات فقط: بيئة Muse تحظر UDP loopback
    /// (EPERM مثبت) فلا خادم DNS محلي مزيف يعمل فيها؛
    /// الإنتاج `None` دائمًا ويستعلم سلكيًا.
    #[cfg(test)]
    query_override: Option<Arc<QueryFn>>,
}

/// حلّال CNAME حي: كاش + استعلامات خلفية محدودة.
/// الاستنساخ رخيص (حالة مشتركة)؛ `resolve_cname`
/// لا يحجب أبدًا.
#[derive(Clone)]
pub struct SystemCnameResolver {
    shared: Arc<Shared>,
}

impl Default for SystemCnameResolver {
    fn default() -> Self {
        Self::from_system()
    }
}

impl SystemCnameResolver {
    /// من نظام التشغيل: خوادم `/etc/resolv.conf` إن
    /// وُجدت، ومفتاح الإطفاء البيئي الصريح.
    pub fn from_system() -> Self {
        let disabled = std::env::var("ONYX_DISABLE_CNAME_UNCLOAK")
            .map(|v| v == "1")
            .unwrap_or(false);
        // TEAM12: تجاوز بيئي صريح لخادم الأسماء
        // (تشخيص/إثبات محلي بخادم DNS عندنا؛ يضعه مشغّل
        // العملية وحده كما ONYX_DISABLE_CNAME_UNCLOAK).
        // قيمة فاسدة = تجاهل والرجوع لresolv.conf.
        let nameservers = std::env::var("ONYX_CNAME_NAMESERVER")
            .ok()
            .and_then(|v| v.trim().parse::<SocketAddr>().ok())
            .map(|addr| vec![addr])
            .unwrap_or_else(|| {
                std::fs::read_to_string("/etc/resolv.conf")
                    .map(|text| parse_resolv_conf(&text))
                    .unwrap_or_default()
            });
        Self::with_nameservers(nameservers, QUERY_TIMEOUT, disabled)
    }

    /// حقن صريح لمضيف يعرف خادم أسمائه (عقد Windows
    /// مثلًا). قائمة فارغة = لا استعلام.
    pub fn with_nameservers(
        nameservers: Vec<SocketAddr>,
        timeout: Duration,
        disabled: bool,
    ) -> Self {
        SystemCnameResolver {
            shared: Arc::new(Shared {
                nameservers,
                timeout,
                disabled,
                inner: Mutex::new(Inner {
                    cache: HashMap::new(),
                    order: VecDeque::new(),
                    in_flight: HashSet::new(),
                    circuit_open_until: None,
                    slow_until: None,
                }),
                done: Condvar::new(),
                active_queries: AtomicUsize::new(0),
                #[cfg(test)]
                query_override: None,
            }),
        }
    }

    /// حلّال اختبار باستعلام محقون (انظر `query_override`).
    #[cfg(test)]
    pub(crate) fn with_query_fn<F>(f: F) -> Self
    where
        F: Fn(&str) -> Result<Option<(String, Duration)>, ()> + Send + Sync + 'static,
    {
        let mut resolver = Self::with_nameservers(
            vec!["127.0.0.1:53".parse().unwrap()],
            Duration::from_millis(500),
            false,
        );
        // الحالة لم تُشارك بعد فالتعديل مباشر آمن.
        if let Some(shared) = Arc::get_mut(&mut resolver.shared) {
            shared.query_override = Some(Arc::new(f));
        }
        resolver
    }

    pub fn nameserver_count(&self) -> usize {
        self.shared.nameservers.len()
    }

    fn cached(&self, host: &str) -> Option<Option<String>> {
        let mut inner = self.shared.inner.lock().unwrap_or_else(|e| e.into_inner());
        match inner.cache.get(host) {
            Some(entry) if entry.expires > Instant::now() => Some(entry.target.clone()),
            Some(_) => {
                inner.cache.remove(host);
                None
            }
            None => None,
        }
    }

    fn store(&self, host: &str, target: Option<String>, ttl: Duration) {
        {
            let mut inner = self.shared.inner.lock().unwrap_or_else(|e| e.into_inner());
            if !inner.cache.contains_key(host) {
                // إدخال منتهٍ أُزيل من الكاش في `cached` قد
                // يترك اسمه في الطابور؛ لا تكرار يطرد إدخالًا
                // حيًا مبكرًا عند الإخلاء.
                inner.order.retain(|queued| queued != host);
                inner.order.push_back(host.to_string());
                while inner.order.len() > MAX_CACHE_ENTRIES {
                    if let Some(old) = inner.order.pop_front() {
                        inner.cache.remove(&old);
                    }
                }
            }
            inner.cache.insert(
                host.to_string(),
                CacheEntry {
                    target,
                    expires: Instant::now() + ttl,
                },
            );
        }
        self.shared.done.notify_all();
    }

    /// استعلام سلكي متزامن (خيط الخلفية وحده
    /// والاختبارات): يجرب خوادم الأسماء بالترتيب،
    /// وTC يعيد المحاولة TCP على الخادم نفسه.
    pub(crate) fn query_now(&self, host: &str) -> Result<DnsAnswer, ()> {
        #[cfg(test)]
        if let Some(f) = &self.shared.query_override {
            return f(host).map(|primary| DnsAnswer {
                chain: primary
                    .as_ref()
                    .map(|(target, ttl)| vec![(host.to_string(), target.clone(), *ttl)])
                    .unwrap_or_default(),
                primary,
            });
        }
        if self.shared.nameservers.is_empty() {
            return Err(());
        }
        for server in &self.shared.nameservers {
            match self.query_udp(*server, host) {
                Ok(answer) => return Ok(answer),
                Err(QueryError::Truncated) => {
                    if let Ok(answer) = self.query_tcp(*server, host) {
                        return Ok(answer);
                    }
                }
                Err(QueryError::Failed) => {}
            }
        }
        Err(())
    }

    fn query_udp(&self, server: SocketAddr, host: &str) -> Result<DnsAnswer, QueryError> {
        let (query, id) = build_cname_query(host).ok_or(QueryError::Failed)?;
        let bind: SocketAddr = if server.is_ipv6() {
            "[::]:0".parse().map_err(|_| QueryError::Failed)?
        } else {
            "0.0.0.0:0".parse().map_err(|_| QueryError::Failed)?
        };
        let socket = UdpSocket::bind(bind).map_err(|_| QueryError::Failed)?;
        socket.connect(server).map_err(|_| QueryError::Failed)?;
        socket
            .set_read_timeout(Some(self.shared.timeout))
            .map_err(|_| QueryError::Failed)?;
        socket.send(&query).map_err(|_| QueryError::Failed)?;
        let mut buf = [0u8; 4096];
        let n = socket.recv(&mut buf).map_err(|_| QueryError::Failed)?;
        parse_cname_answer(&buf[..n], id, host)
    }

    /// إعادة الاستعلام عبر TCP بعد TC (تأطير طول
    /// ببايتين كما DNS-over-TCP القياسي، بلا TLS/DoT).
    fn query_tcp(&self, server: SocketAddr, host: &str) -> Result<DnsAnswer, QueryError> {
        let (query, id) = build_cname_query(host).ok_or(QueryError::Failed)?;
        let mut stream = TcpStream::connect_timeout(&server, self.shared.timeout)
            .map_err(|_| QueryError::Failed)?;
        stream
            .set_read_timeout(Some(self.shared.timeout))
            .map_err(|_| QueryError::Failed)?;
        stream
            .set_write_timeout(Some(self.shared.timeout))
            .map_err(|_| QueryError::Failed)?;
        stream
            .write_all(&tcp_frame(&query))
            .map_err(|_| QueryError::Failed)?;
        let mut len_buf = [0u8; 2];
        stream
            .read_exact(&mut len_buf)
            .map_err(|_| QueryError::Failed)?;
        let len = u16::from_be_bytes(len_buf) as usize;
        if len == 0 || len > 65535 {
            return Err(QueryError::Failed);
        }
        let mut buf = vec![0u8; len];
        stream
            .read_exact(&mut buf)
            .map_err(|_| QueryError::Failed)?;
        parse_cname_answer(&buf, id, host)
    }

    /// يطلق استعلام خلفية إن لزم. `true` = استعلام لهذا
    /// المضيف جارٍ فعلًا (بدأ الآن أو قبله) فيصح انتظار
    /// نتيجته؛ `false` = قاطع/سقف تزامن منعاه فلا انتظار.
    fn spawn_query(&self, host: String) -> bool {
        {
            let mut inner = self.shared.inner.lock().unwrap_or_else(|e| e.into_inner());
            if inner.in_flight.contains(&host) {
                return true;
            }
            if let Some(until) = inner.circuit_open_until {
                if until > Instant::now() {
                    return false;
                }
                inner.circuit_open_until = None;
            }
            if self.shared.active_queries.load(Ordering::Relaxed) >= MAX_IN_FLIGHT {
                return false;
            }
            inner.in_flight.insert(host.clone());
            // العدّ داخل القفل حتى لا يتجاوز متزامنون السقف.
            self.shared.active_queries.fetch_add(1, Ordering::Relaxed);
        }
        let resolver = self.clone();
        let host_for_cleanup = host.clone();
        let spawned = std::thread::Builder::new()
            .name("onyx-cname-dns".to_string())
            .spawn(move || {
                match resolver.query_now(&host) {
                    Ok(answer) => {
                        // كل قفزات السلسلة في الرد الواحد
                        // تُخزّن، فالقفزة التالية لا تحتاج
                        // استعلامًا جديدًا ولا انتظارًا.
                        for (owner, target, ttl) in &answer.chain {
                            resolver.store(owner, Some(target.clone()), *ttl);
                        }
                        match answer.primary {
                            Some((target, ttl)) => resolver.store(&host, Some(target), ttl),
                            None => resolver.store(&host, None, NEGATIVE_TTL),
                        }
                    }
                    Err(()) => {
                        let mut inner = resolver
                            .shared
                            .inner
                            .lock()
                            .unwrap_or_else(|e| e.into_inner());
                        inner.circuit_open_until = Some(Instant::now() + CIRCUIT_OPEN_FOR);
                    }
                }
                {
                    let mut inner = resolver
                        .shared
                        .inner
                        .lock()
                        .unwrap_or_else(|e| e.into_inner());
                    inner.in_flight.remove(&host);
                }
                resolver
                    .shared
                    .active_queries
                    .fetch_sub(1, Ordering::Relaxed);
                resolver.shared.done.notify_all();
            });
        if spawned.is_err() {
            {
                let mut inner = self.shared.inner.lock().unwrap_or_else(|e| e.into_inner());
                inner.in_flight.remove(&host_for_cleanup);
                inner.circuit_open_until = Some(Instant::now() + CIRCUIT_OPEN_FOR);
            }
            self.shared.active_queries.fetch_sub(1, Ordering::Relaxed);
            self.shared.done.notify_all();
            return false;
        }
        true
    }
}

impl CnameResolver for SystemCnameResolver {
    fn resolve_cname(&self, host: &str) -> Option<String> {
        if self.shared.disabled || self.shared.nameservers.is_empty() {
            return None;
        }
        let host = normalize_query_host(host)?;
        if let Some(cached) = self.cached(&host) {
            return cached;
        }
        self.spawn_query(host);
        None
    }

    /// انتظار محدود لامتلاء الكاش (أول طلب مموّه):
    /// يطلق الاستعلام الخلفي وينتظر إخطاره حتى
    /// الميزانية، ثم فشل مفتوح والخلفية تكمل. DNS
    /// بطيء انتهت ميزانيته مرة يُكبح انتظاره 5 ثوانٍ.
    fn resolve_cname_waiting(&self, host: &str, budget: Duration) -> Option<String> {
        if budget.is_zero() || self.shared.disabled || self.shared.nameservers.is_empty() {
            return self.resolve_cname(host);
        }
        let host = normalize_query_host(host)?;
        if let Some(cached) = self.cached(&host) {
            return cached;
        }
        {
            let inner = self.shared.inner.lock().unwrap_or_else(|e| e.into_inner());
            if inner.slow_until.is_some_and(|until| until > Instant::now()) {
                drop(inner);
                self.spawn_query(host);
                return None;
            }
        }
        if !self.spawn_query(host.clone()) {
            return None; // قاطع/سقف: لا شيء ننتظره
        }
        let deadline = Instant::now() + budget;
        let mut inner = self.shared.inner.lock().unwrap_or_else(|e| e.into_inner());
        loop {
            if let Some(entry) = inner.cache.get(&host) {
                if entry.expires > Instant::now() {
                    return entry.target.clone();
                }
            }
            if !inner.in_flight.contains(&host) {
                // انتهى الاستعلام بخطأ/قاطع بلا كاش: فشل مفتوح.
                return inner
                    .cache
                    .get(&host)
                    .and_then(|entry| entry.target.clone());
            }
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                inner.slow_until = Some(Instant::now() + SLOW_DNS_SUPPRESS);
                return None;
            }
            let (guard, _) = self
                .shared
                .done
                .wait_timeout(inner, remaining)
                .unwrap_or_else(|e| e.into_inner());
            inner = guard;
        }
    }
}

/// تطبيع/تحقق مضيف قبل أي استعلام: لا IP ولا localhost
/// ولا اسم بمقطع واحد ولا محارف غريبة تخرج للشبكة.
fn normalize_query_host(host: &str) -> Option<String> {
    let host = host.trim().trim_end_matches('.').to_ascii_lowercase();
    if host.is_empty()
        || host.len() > 253
        || !host.contains('.')
        || host == "localhost"
        || host.parse::<IpAddr>().is_ok()
    {
        return None;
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
            return None;
        }
    }
    Some(host)
}

/// خوادم أسماء resolv.conf (IPv4/IPv6) بمنفذ 53،
/// بترتيب الملف وبلا تكرار، وسقف 3.
pub fn parse_resolv_conf(text: &str) -> Vec<SocketAddr> {
    let mut out: Vec<SocketAddr> = Vec::new();
    for line in text.lines() {
        let line = line.split(['#', ';']).next().unwrap_or("");
        let mut parts = line.split_whitespace();
        if parts.next() != Some("nameserver") {
            continue;
        }
        if let Some(ip) = parts.next().and_then(|v| v.parse::<IpAddr>().ok()) {
            let addr = SocketAddr::new(ip, 53);
            if !out.contains(&addr) {
                out.push(addr);
            }
            if out.len() >= 3 {
                break;
            }
        }
    }
    out
}

static QUERY_COUNTER: AtomicU64 = AtomicU64::new(0);

fn build_cname_query(host: &str) -> Option<(Vec<u8>, u16)> {
    let host = normalize_query_host(host)?;
    let seq = QUERY_COUNTER.fetch_add(1, Ordering::Relaxed);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);
    let id = (nanos ^ seq.wrapping_mul(0x9E37_79B9) ^ (std::process::id() as u64) << 7) as u16;
    let mut q = Vec::with_capacity(host.len() + 18);
    q.extend_from_slice(&id.to_be_bytes());
    q.extend_from_slice(&0x0100u16.to_be_bytes()); // RD
    q.extend_from_slice(&1u16.to_be_bytes()); // QDCOUNT
    q.extend_from_slice(&[0, 0, 0, 0, 0, 0]); // AN/NS/AR
    for label in host.split('.') {
        q.push(label.len() as u8);
        q.extend_from_slice(label.as_bytes());
    }
    q.push(0);
    q.extend_from_slice(&1u16.to_be_bytes()); // QTYPE A (الرد يحمل CNAME السلسلة)
    q.extend_from_slice(&1u16.to_be_bytes()); // QCLASS IN
    Some((q, id))
}

/// قراءة اسم DNS بضغط مؤشرات، بحد قفزات وحدود صارمة.
/// يعيد (الاسم، الموضع بعد الاسم في مكانه الأصلي).
fn read_dns_name(msg: &[u8], mut pos: usize) -> Option<(String, usize)> {
    let mut labels: Vec<String> = Vec::new();
    let mut next: Option<usize> = None;
    let mut jumps = 0usize;
    loop {
        let len = *msg.get(pos)? as usize;
        if len == 0 {
            return Some((labels.join("."), next.unwrap_or(pos + 1)));
        }
        if len & 0xC0 == 0xC0 {
            let b2 = *msg.get(pos + 1)? as usize;
            let target = ((len & 0x3F) << 8) | b2;
            if next.is_none() {
                next = Some(pos + 2);
            }
            jumps += 1;
            if jumps > 16 || target >= msg.len() {
                return None;
            }
            pos = target;
            continue;
        }
        if len & 0xC0 != 0 || len > 63 {
            return None;
        }
        let start = pos + 1;
        let end = start.checked_add(len)?;
        let label = std::str::from_utf8(msg.get(start..end)?).ok()?;
        labels.push(label.to_ascii_lowercase());
        if labels.iter().map(|l| l.len() + 1).sum::<usize>() > 254 {
            return None;
        }
        pos = end;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum QueryError {
    Failed,
    /// رد UDP مقتطع TC: أعد عبر TCP.
    Truncated,
}

/// رد DNS محلل: هدف المضيف المستعلم عنه، وكل سجلات
/// CNAME في قسم الإجابة (مالك، هدف، ttl) لتخزين
/// السلسلة كاملة من رد واحد.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DnsAnswer {
    pub primary: Option<(String, Duration)>,
    pub chain: Vec<(String, String, Duration)>,
}

/// تأطير DNS-over-TCP: طول ببايتين ثم الرسالة.
fn tcp_frame(query: &[u8]) -> Vec<u8> {
    let mut framed = Vec::with_capacity(query.len() + 2);
    framed.extend_from_slice(&(query.len() as u16).to_be_bytes());
    framed.extend_from_slice(query);
    framed
}

/// تحليل رد CNAME: تحقق معرّف/QR/RCODE/TC وسؤال واحد،
/// ثم كل سجلات CNAME في الإجابة بمالكين صالحين.
fn parse_cname_answer(msg: &[u8], expect_id: u16, host: &str) -> Result<DnsAnswer, QueryError> {
    if msg.len() < 12 {
        return Err(QueryError::Failed);
    }
    let id = u16::from_be_bytes([msg[0], msg[1]]);
    let flags = u16::from_be_bytes([msg[2], msg[3]]);
    if id != expect_id || flags & 0x8000 == 0 {
        return Err(QueryError::Failed);
    }
    if flags & 0x0200 != 0 {
        return Err(QueryError::Truncated);
    }
    let rcode = flags & 0x000F;
    if rcode == 3 {
        return Ok(DnsAnswer {
            primary: None,
            chain: Vec::new(),
        }); // NXDOMAIN
    }
    if rcode != 0 {
        return Err(QueryError::Failed);
    }
    let qd = u16::from_be_bytes([msg[4], msg[5]]) as usize;
    if qd != 1 {
        return Err(QueryError::Failed);
    }
    let an = u16::from_be_bytes([msg[6], msg[7]]) as usize;
    let mut pos = 12usize;
    for _ in 0..qd {
        let (_, after) = read_dns_name(msg, pos).ok_or(QueryError::Failed)?;
        pos = after.checked_add(4).ok_or(QueryError::Failed)?;
        if pos > msg.len() {
            return Err(QueryError::Failed);
        }
    }
    let mut answer = DnsAnswer {
        primary: None,
        chain: Vec::new(),
    };
    for _ in 0..an {
        let (owner, after) = read_dns_name(msg, pos).ok_or(QueryError::Failed)?;
        if after + 10 > msg.len() {
            return Err(QueryError::Failed);
        }
        let rtype = u16::from_be_bytes([msg[after], msg[after + 1]]);
        let ttl = u32::from_be_bytes([
            msg[after + 4],
            msg[after + 5],
            msg[after + 6],
            msg[after + 7],
        ]);
        let rdlen = u16::from_be_bytes([msg[after + 8], msg[after + 9]]) as usize;
        let rdata = after + 10;
        let rend = rdata.checked_add(rdlen).ok_or(QueryError::Failed)?;
        if rend > msg.len() {
            return Err(QueryError::Failed);
        }
        if rtype == 5 {
            if let (Some(owner), Ok((target, _))) = (
                normalize_query_host(&owner),
                read_dns_name(msg, rdata).ok_or(QueryError::Failed),
            ) {
                if let Some(target) = normalize_query_host(&target) {
                    if target != owner {
                        let ttl = Duration::from_secs(u64::from(ttl).clamp(30, 3600));
                        if owner == host && answer.primary.is_none() {
                            answer.primary = Some((target.clone(), ttl));
                        }
                        if !answer.chain.iter().any(|(o, _, _)| o == &owner) {
                            answer.chain.push((owner, target, ttl));
                        }
                    }
                }
            }
        }
        pos = rend;
    }
    Ok(answer)
}

/// غلاف الهدف الأول وحده (اختبارات السلك القائمة).
#[cfg(test)]
fn parse_cname_response(
    msg: &[u8],
    expect_id: u16,
    host: &str,
) -> Result<Option<(String, Duration)>, QueryError> {
    parse_cname_answer(msg, expect_id, host).map(|a| a.primary)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize as TestCounter;

    fn response_with_cname(query: &[u8], target_labels: &[&str]) -> Vec<u8> {
        let mut r = Vec::new();
        r.extend_from_slice(&query[0..2]); // id
        r.extend_from_slice(&0x8180u16.to_be_bytes());
        r.extend_from_slice(&1u16.to_be_bytes()); // qd
        r.extend_from_slice(&1u16.to_be_bytes()); // an
        r.extend_from_slice(&[0, 0, 0, 0]);
        r.extend_from_slice(&query[12..]); // question
        r.extend_from_slice(&[0xC0, 0x0C]); // owner = pointer to question
        r.extend_from_slice(&5u16.to_be_bytes());
        r.extend_from_slice(&1u16.to_be_bytes());
        r.extend_from_slice(&300u32.to_be_bytes());
        let mut rdata = Vec::new();
        for label in target_labels {
            rdata.push(label.len() as u8);
            rdata.extend_from_slice(label.as_bytes());
        }
        rdata.push(0);
        r.extend_from_slice(&(rdata.len() as u16).to_be_bytes());
        r.extend_from_slice(&rdata);
        r
    }

    fn empty_response(query: &[u8], flags: u16) -> Vec<u8> {
        let mut r = Vec::new();
        r.extend_from_slice(&query[0..2]);
        r.extend_from_slice(&flags.to_be_bytes());
        r.extend_from_slice(&1u16.to_be_bytes());
        r.extend_from_slice(&[0, 0, 0, 0, 0, 0]);
        r.extend_from_slice(&query[12..]);
        r
    }

    #[test]
    fn cname_dns_wire_format_parse_and_reject() {
        // بناء الاستعلام وتحليل رد CNAME بضغط مؤشر،
        // بلا شبكة: UDP loopback محظور في بيئة Muse
        // (EPERM) فلا خادم مزيف محلي؛ السلك الحي نفسه
        // يُثبت بالاختبار المهمل أدناه على محلّل النظام.
        let (query, id) = build_cname_query("cdn.news.example").unwrap();
        assert_eq!(&query[0..2], &id.to_be_bytes());
        // QTYPE=A في ذيل السؤال.
        assert_eq!(&query[query.len() - 4..], &[0, 1, 0, 1]);
        let reply = response_with_cname(&query, &["tracker", "vendor", "example"]);
        let (target, ttl) = parse_cname_response(&reply, id, "cdn.news.example")
            .unwrap()
            .expect("cname");
        assert_eq!(target, "tracker.vendor.example");
        assert_eq!(ttl, Duration::from_secs(300));
        // رد بلا إجابات وNXDOMAIN = لا CNAME لا خطأ.
        assert_eq!(
            parse_cname_response(&empty_response(&query, 0x8180), id, "cdn.news.example").unwrap(),
            None
        );
        assert_eq!(
            parse_cname_response(&empty_response(&query, 0x8183), id, "cdn.news.example").unwrap(),
            None
        );
        // معرّف خاطئ/قمامة/مقتطع/REFUSED = خطأ لا يُبنى
        // عليه قرار.
        assert!(parse_cname_response(&reply, id ^ 1, "cdn.news.example").is_err());
        assert!(parse_cname_response(&[0xFF; 40], id, "cdn.news.example").is_err());
        assert!(parse_cname_response(&reply[..20], id, "cdn.news.example").is_err());
        assert!(
            parse_cname_response(&empty_response(&query, 0x8185), id, "cdn.news.example").is_err()
        );
        // QDCOUNT غير 1 لا يطابق سؤالنا الواحد.
        let mut no_question = reply.clone();
        no_question[4] = 0;
        no_question[5] = 0;
        assert!(parse_cname_response(&no_question, id, "cdn.news.example").is_err());
        // مالك غير المستعلم عنه لا يُقبل هدفًا.
        assert_eq!(
            parse_cname_response(&reply, id, "other.example").unwrap(),
            None
        );
    }

    #[test]
    fn cname_dns_chain_answer_tc_and_tcp_frame() {
        // رد واحد بسجلّي CNAME: القفزتان تُقرآن معًا
        // فيُخزّنان بلا استعلام ثانٍ للقفزة التالية.
        let (query, id) = build_cname_query("cdn.news.example").unwrap();
        let mut r = Vec::new();
        r.extend_from_slice(&query[0..2]);
        r.extend_from_slice(&0x8180u16.to_be_bytes());
        r.extend_from_slice(&1u16.to_be_bytes()); // qd
        r.extend_from_slice(&2u16.to_be_bytes()); // an
        r.extend_from_slice(&[0, 0, 0, 0]);
        r.extend_from_slice(&query[12..]);
        let record = |r: &mut Vec<u8>, owner: &[&str], target: &[&str]| {
            for label in owner {
                r.push(label.len() as u8);
                r.extend_from_slice(label.as_bytes());
            }
            r.push(0);
            r.extend_from_slice(&5u16.to_be_bytes());
            r.extend_from_slice(&1u16.to_be_bytes());
            r.extend_from_slice(&300u32.to_be_bytes());
            let mut rdata = Vec::new();
            for label in target {
                rdata.push(label.len() as u8);
                rdata.extend_from_slice(label.as_bytes());
            }
            rdata.push(0);
            r.extend_from_slice(&(rdata.len() as u16).to_be_bytes());
            r.extend_from_slice(&rdata);
        };
        record(
            &mut r,
            &["cdn", "news", "example"],
            &["edge", "vendor", "example"],
        );
        record(
            &mut r,
            &["edge", "vendor", "example"],
            &["tracker", "example"],
        );
        let answer = parse_cname_answer(&r, id, "cdn.news.example").unwrap();
        assert_eq!(
            answer.primary.as_ref().map(|(t, _)| t.as_str()),
            Some("edge.vendor.example")
        );
        assert_eq!(answer.chain.len(), 2);
        assert_eq!(answer.chain[1].0, "edge.vendor.example");
        assert_eq!(answer.chain[1].1, "tracker.example");
        // TC مصنّف اقتطاعًا يعيد TCP، لا فشلًا عامًا.
        let tc = empty_response(&query, 0x8380);
        assert_eq!(
            parse_cname_answer(&tc, id, "cdn.news.example"),
            Err(QueryError::Truncated)
        );
        // تأطير TCP: طول ببايتين ثم الاستعلام حرفيًا.
        let framed = tcp_frame(&query);
        assert_eq!(
            u16::from_be_bytes([framed[0], framed[1]]) as usize,
            query.len()
        );
        assert_eq!(&framed[2..], &query[..]);
    }

    #[test]
    fn cname_dns_cache_fill_gates_and_fail_open() {
        let count = Arc::new(TestCounter::new(0));
        let counter = Arc::clone(&count);
        let resolver = SystemCnameResolver::with_query_fn(move |host| {
            counter.fetch_add(1, Ordering::Relaxed);
            match host {
                "cdn.news.example" => Ok(Some((
                    "tracker.vendor.example".to_string(),
                    Duration::from_secs(300),
                ))),
                "broken.example" => Err(()),
                _ => Ok(None),
            }
        });
        // مسار الطلب غير حاجب: أول نداء يطلق الخلفية
        // ويرجع None، وبعد امتلاء الكاش يرجع الهدف بلا
        // استعلام جديد.
        assert_eq!(resolver.resolve_cname("cdn.news.example"), None);
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            if resolver.resolve_cname("cdn.news.example").as_deref()
                == Some("tracker.vendor.example")
            {
                break;
            }
            assert!(Instant::now() < deadline, "cache never filled");
            std::thread::sleep(Duration::from_millis(10));
        }
        let before = count.load(Ordering::Relaxed);
        assert_eq!(
            resolver.resolve_cname("cdn.news.example").as_deref(),
            Some("tracker.vendor.example")
        );
        assert_eq!(count.load(Ordering::Relaxed), before);
        // مضيفات لا تُستعلم أصلًا.
        for bad in [
            "localhost",
            "127.0.0.1",
            "single",
            "bad_host.example",
            "-x.example",
        ] {
            assert_eq!(resolver.resolve_cname(bad), None);
        }
        assert_eq!(count.load(Ordering::Relaxed), before);
        // خطأ استعلام = لا فكّ وقاطع دائرة يمنع إعادة
        // الاستعلام فورًا لمضيف آخر.
        assert_eq!(resolver.resolve_cname("broken.example"), None);
        let deadline = Instant::now() + Duration::from_secs(5);
        while count.load(Ordering::Relaxed) == before {
            assert!(Instant::now() < deadline, "broken query never ran");
            std::thread::sleep(Duration::from_millis(10));
        }
        std::thread::sleep(Duration::from_millis(100));
        let after_broken = count.load(Ordering::Relaxed);
        assert_eq!(resolver.resolve_cname("another.example"), None);
        std::thread::sleep(Duration::from_millis(100));
        assert_eq!(count.load(Ordering::Relaxed), after_broken);
        // بلا خوادم/معطّل: لا استعلام ولا فكّ.
        let none =
            SystemCnameResolver::with_nameservers(Vec::new(), Duration::from_millis(100), false);
        assert_eq!(none.resolve_cname("cdn.news.example"), None);
        let off = SystemCnameResolver::with_nameservers(
            vec!["127.0.0.1:53".parse().unwrap()],
            Duration::from_millis(100),
            true,
        );
        assert_eq!(off.resolve_cname("cdn.news.example"), None);
    }

    #[test]
    fn cname_dns_waiting_first_request_and_slow_suppression() {
        // استعلام سريع نسبيًا: أول نداء منتظر يرجع الهدف
        // نفسه بدل مرور أول طلب قبل الكاش.
        let fast = SystemCnameResolver::with_query_fn(|host| {
            std::thread::sleep(Duration::from_millis(30));
            if host == "cdn.news.example" {
                Ok(Some((
                    "tracker.vendor.example".to_string(),
                    Duration::from_secs(300),
                )))
            } else {
                Ok(None)
            }
        });
        let started = Instant::now();
        assert_eq!(
            fast.resolve_cname_waiting("cdn.news.example", Duration::from_millis(500))
                .as_deref(),
            Some("tracker.vendor.example")
        );
        assert!(started.elapsed() < Duration::from_millis(500));

        // استعلام بطيء: الميزانية تنتهي، فشل مفتوح سريع،
        // والانتظار التالي مكبوح فلا تأخير متسلسل، بينما
        // الخلفية تملأ الكاش لاحقًا.
        let slow = SystemCnameResolver::with_query_fn(|_| {
            std::thread::sleep(Duration::from_millis(400));
            Ok(Some((
                "tracker.vendor.example".to_string(),
                Duration::from_secs(300),
            )))
        });
        let started = Instant::now();
        assert_eq!(
            slow.resolve_cname_waiting("cdn.news.example", Duration::from_millis(50)),
            None
        );
        assert!(started.elapsed() < Duration::from_millis(300));
        let started = Instant::now();
        assert_eq!(
            slow.resolve_cname_waiting("other.news.example", Duration::from_millis(500)),
            None
        );
        assert!(
            started.elapsed() < Duration::from_millis(100),
            "slow dns wait not suppressed: {:?}",
            started.elapsed()
        );
        // بعد اكتمال الخلفية الكاش يخدم بلا انتظار.
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            if slow.resolve_cname("cdn.news.example").as_deref() == Some("tracker.vendor.example") {
                break;
            }
            assert!(Instant::now() < deadline, "background cache never filled");
            std::thread::sleep(Duration::from_millis(20));
        }
        // ميزانية صفر = سلوك كاش فقط القديم.
        let zero = SystemCnameResolver::with_query_fn(|_| {
            Ok(Some((
                "tracker.vendor.example".to_string(),
                Duration::from_secs(300),
            )))
        });
        assert_eq!(
            zero.resolve_cname_waiting("cdn.news.example", Duration::ZERO),
            None
        );
    }

    #[test]
    fn cname_dns_resolv_conf_parsing() {
        let text = "# comment\nnameserver 198.19.0.1\nnameserver fd8b::1 ; v6\n\
                    search example\nnameserver 198.19.0.1\nnameserver not-an-ip\n";
        let servers = parse_resolv_conf(text);
        assert_eq!(servers.len(), 2);
        assert_eq!(servers[0].to_string(), "198.19.0.1:53");
        assert!(servers[1].is_ipv6());
    }

    /// إثبات سلكي حي على محلّل نظام البيئة الحالية:
    /// `example.com` بلا CNAME فيرجع Ok(None) من رد
    /// DNS حقيقي. مهمل افتراضيًا حتى لا تعتمد المجموعة
    /// على شبكة؛ يُشغّل صراحة بـ`--ignored`.
    #[test]
    #[ignore = "live system DNS"]
    fn cname_dns_live_system_resolver() {
        let resolver = SystemCnameResolver::from_system();
        assert!(resolver.nameserver_count() > 0);
        assert_eq!(resolver.query_now("example.com").unwrap().primary, None);
    }
}
