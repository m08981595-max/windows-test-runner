//! ربط حدود المحرك بتنفيذ فعلي (إصلاح R-01 من مراجعة
//! مرحلتي 0 و1): مضيف CEF ‏C++ يستدعي هذه الدوال عبر FFI
//! ثابت، فقرار Shields والحقن والكوكيز وHTTPS وتفسير
//! العنوان وعدّاد كل موقع كلها من منطق Rust المختبر خلف
//! [`EngineBoundary`]، لا مرآة C++ ثانية تتباعد. ما يبقى
//! عند المضيف: النوافذ والتبويبات والرسم (عيب موثق حتى
//! ربط WebView2 على ويندوز خلف نفس الحدود).

#![allow(unsafe_code, clippy::missing_safety_doc)]

use std::collections::HashMap;
use std::ffi::{c_char, c_int, CStr};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use onyx_rust_shields::{AdBlockMode, CookieBlockMode, HttpsUpgradeMode};

use crate::cname_dns::SystemCnameResolver;
use crate::engine::{EngineBoundary, EngineRequest, EngineTabId, RequestDecision};
use crate::omnibox::resolve_input;
use crate::profile::SearchEngine;
use crate::shields_engine::{
    https_upgrade, strip_cookie_header, FilterEngine, ResourceType, ShieldsDecision,
};

/// نواة الحدود: محرك فلاتر + عدّادات لكل موقع بلا عدّ مسبق
/// مزدوج (نفس الرابط على نفس الموقع خلال ثانيتين = مرة،
/// إصلاح R-04) + حالة تبويبات مرآة لمعرّفات المضيف.
pub struct BoundaryCore {
    engine: FilterEngine,
    /// حلّال CNAME الحي المحلي لمسار طلبات stage7
    /// (`cname_dns`): كاش غير حاجب، استعلام DNS سلكي
    /// للنظام في الخلفية، فشل مفتوح دائمًا.
    cname_resolver: SystemCnameResolver,
    custom_filters: String,
    site_counts: HashMap<String, u64>,
    recent_blocks: HashMap<(String, String), Instant>,
    tabs: Vec<EngineTabId>,
    next_tab: u64,
    injected: Vec<String>,
}

impl Default for BoundaryCore {
    fn default() -> Self {
        BoundaryCore {
            engine: FilterEngine::bundled(),
            cname_resolver: SystemCnameResolver::from_system(),
            custom_filters: String::new(),
            site_counts: HashMap::new(),
            recent_blocks: HashMap::new(),
            tabs: Vec::new(),
            next_tab: 0,
            injected: Vec::new(),
        }
    }
}

impl BoundaryCore {
    pub fn set_custom_filters(&mut self, text: &str) {
        if text != self.custom_filters {
            self.custom_filters = text.to_string();
            self.engine = FilterEngine::bundled();
            self.engine.add_list(text);
        }
    }
    /// تسجيل حجب؛ يعيد عدّاد الموقع، أو -1 إن كان عدًّا
    /// مسبقًا مكررًا لنفس الرابط خلال نافذة الإلغاء.
    pub fn note_blocked(&mut self, site_host: &str, url: &str) -> i64 {
        let key = (site_host.to_lowercase(), url.to_string());
        let now = Instant::now();
        if let Some(t) = self.recent_blocks.get(&key) {
            if now.duration_since(*t) < Duration::from_secs(2) {
                return -1;
            }
        }
        // حد نمو الخرائط طوال الجلسة (S23-04).
        if self.recent_blocks.len() > 4096 {
            self.recent_blocks.clear();
        }
        if self.site_counts.len() > 1024 {
            self.site_counts.clear();
        }
        self.recent_blocks.insert(key, now);
        let count = self
            .site_counts
            .entry(site_host.to_lowercase())
            .or_insert(0);
        *count += 1;
        *count as i64
    }
    /// تصفير عدّاد موقع عند تنقّل رئيسي جديد (S23-04:
    /// العدّاد لتحميل واحد كما لوحة Brave لا تراكمي جلسة).
    pub fn reset_site_count(&mut self, site_host: &str) {
        self.site_counts.remove(&site_host.to_lowercase());
        self.recent_blocks
            .retain(|(h, _), _| h != &site_host.to_lowercase());
    }
    pub fn site_blocked_count(&self, site_host: &str) -> u64 {
        self.site_counts
            .get(&site_host.to_lowercase())
            .copied()
            .unwrap_or(0)
    }
    pub fn injection_js(&self, host: &str, gpc: bool, cosmetic: bool) -> String {
        self.engine.injection_js(host, gpc, cosmetic)
    }
}

impl BoundaryCore {
    /// قرار طلب مع فك CNAME حي لمسار stage7 وحده حتى لا
    /// يتغير سلوك مضيفي المراحل الأقدم صامتًا. بوابات
    /// عدم الاستعلام: تنقّل رئيسي، وضع Allow، مضيف
    /// الطلب هو مضيف الصفحة نفسه (أصول الموقع نفسه لا
    /// تُستعلم؛ النطاق الفرعي المموّه يُستعلم وهو مقصد
    /// الفكّ)، وحسم مباشر داخل المحرك قبل أي استعلام.
    /// الحلّال بانتظار محدود: غياب الكاش ينتظر امتلاءه
    /// ضمن حدّ زمني قصير، فأول طلب لمضيف مموّه يُحسم
    /// بقرار الكنسي نفسه (حجبًا إن طابق قاعدة) لا يمر
    /// صامتًا — سلوك فريق adblock المطلوب (TEAM9).
    pub fn decide_request_with_cname(&mut self, request: &EngineRequest) -> RequestDecision {
        self.decide_request_inner(request, true)
    }

    fn decide_request_inner(
        &mut self,
        request: &EngineRequest,
        use_cname: bool,
    ) -> RequestDecision {
        // المدخل الثنائي القديم: redirect/المجهول حجب،
        // وإعادة الكتابة مرور بلا تغيير (مضيف قديم لا
        // يطبقها — المضيف الحي يستعمل القرار الكامل).
        match self.decide_request_full(request, "GET", use_cname) {
            ShieldsDecision::Block
            | ShieldsDecision::BlockUnknownRedirect(_)
            | ShieldsDecision::Redirect(_) => RequestDecision::Block,
            ShieldsDecision::Continue | ShieldsDecision::Rewrite(_) => RequestDecision::Continue,
        }
    }

    /// قرار كامل للمضيف الحي (TEAM10): redirect يُخدم
    /// محليًا وremoveparam يعيد كتابة الرابط، مع CNAME
    /// حي وطريقة HTTP حقيقية لقواعد `$method=`.
    pub fn decide_request_full(
        &mut self,
        request: &EngineRequest,
        method: &str,
        use_cname: bool,
    ) -> ShieldsDecision {
        if request.is_navigation {
            return ShieldsDecision::Continue;
        }
        let rtype = match request.resource_type.as_str() {
            "script" => ResourceType::Script,
            "image" => ResourceType::Image,
            "stylesheet" => ResourceType::Stylesheet,
            "xmlhttprequest" => ResourceType::XmlHttpRequest,
            "subdocument" => ResourceType::SubDocument,
            "document" => ResourceType::Document,
            "font" => ResourceType::Font,
            "media" => ResourceType::Media,
            // TEAM12: $ping/$object/$websocket كانت تسقط
            // Other فلا تطابق قواعدها أبدًا في المضيف.
            "ping" | "beacon" => ResourceType::Ping,
            "object" => ResourceType::Object,
            "websocket" => ResourceType::WebSocket,
            _ => ResourceType::Other,
        };
        let mode = match request.ads_mode {
            0 => AdBlockMode::Aggressive,
            2 => AdBlockMode::Allow,
            _ => AdBlockMode::Standard,
        };
        if use_cname
            && mode != AdBlockMode::Allow
            && crate::shields_engine::host_of(&request.url)
                != crate::shields_engine::host_of(&request.first_party_url)
        {
            self.engine.decide_full_with_cname(
                &request.url,
                &request.first_party_url,
                rtype,
                mode,
                method,
                &self.cname_resolver,
            )
        } else {
            self.engine
                .decide_full(&request.url, &request.first_party_url, rtype, mode, method)
        }
    }
}

impl EngineBoundary for BoundaryCore {
    type Error = String;
    fn create_tab(&mut self, _url: &str) -> Result<EngineTabId, String> {
        self.next_tab += 1;
        let id = EngineTabId(self.next_tab);
        self.tabs.push(id);
        Ok(id)
    }
    fn close_tab(&mut self, tab: EngineTabId) -> Result<(), String> {
        self.tabs.retain(|t| *t != tab);
        Ok(())
    }
    fn navigate(&mut self, _tab: EngineTabId, _url: &str) -> Result<(), String> {
        Ok(())
    }
    fn go_back(&mut self, _tab: EngineTabId) -> Result<(), String> {
        Ok(())
    }
    fn go_forward(&mut self, _tab: EngineTabId) -> Result<(), String> {
        Ok(())
    }
    fn reload(&mut self, _tab: EngineTabId) -> Result<(), String> {
        Ok(())
    }
    fn inject_early_script(&mut self, script: &str) -> Result<(), String> {
        self.injected.push(script.to_string());
        Ok(())
    }
    fn decide_request(&mut self, request: &EngineRequest) -> RequestDecision {
        self.decide_request_inner(request, false)
    }
    fn suspend_tab(&mut self, _tab: EngineTabId) -> Result<bool, String> {
        Ok(false)
    }
    fn resume_tab(&mut self, _tab: EngineTabId) -> Result<(), String> {
        Ok(())
    }
}

static CORE: Mutex<Option<BoundaryCore>> = Mutex::new(None);
fn with_core<R>(f: impl FnOnce(&mut BoundaryCore) -> R) -> R {
    let mut guard = CORE.lock().unwrap_or_else(|e| e.into_inner());
    let core = guard.get_or_insert_with(BoundaryCore::default);
    f(core)
}

unsafe fn cstr(ptr: *const c_char) -> String {
    if ptr.is_null() {
        return String::new();
    }
    unsafe { CStr::from_ptr(ptr) }
        .to_string_lossy()
        .into_owned()
}
unsafe fn write_out(text: &str, out: *mut c_char, cap: c_int) -> c_int {
    if out.is_null() || cap <= 0 {
        return -1;
    }
    let bytes = text.as_bytes();
    // S7-15: لا اقتطاع صامت؛ -2 تعني تجاوز البفر صراحة.
    if bytes.len() >= cap as usize {
        return -2;
    }
    let n = bytes.len();
    unsafe {
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), out as *mut u8, n);
        *out.add(n) = 0;
    }
    n as c_int
}

/// سقف صريح لخرج حقن التنقّل الديناميكي (TF-05):
/// فلاتر مستخدم كبيرة تتجاوز بفر 64KiB القديم فتُحقن
/// كاملة حتى هذا السقف، وفوقه فشل معلن -2 لا صمت ولا
/// قصّ. 64MiB أضعاف أي قائمة تجميل واقعية لموقع واحد.
pub const LINK_NAVIGATION_MAX_BYTES: usize = 64 << 20;
/// سقف صريح لخرج قصّ التاريخ الديناميكي (TF-06):
/// التطبيع يمدد أسطر الرابط-وحده، فلا بفر مشتق من حجم
/// الداخل؛ فوق السقف فشل معلن والمضيف يبقي أسطره.
pub const LINK_HISTORY_PRUNE_MAX_BYTES: usize = 256 << 20;

/// تخصيص خرج ديناميكي يملكه Rust ويحرره المضيف بـ
/// [`onyx_link_free`] بنفس الطول. فارغ صالح = مؤشر غير
/// فارغ بطول 0؛ الفشل = مؤشر فارغ وحالة صريحة
/// (-2 فوق السقف، -1 تخصيص/طول غير صالح).
unsafe fn alloc_out(
    text: &str,
    max_bytes: usize,
    len_out: *mut i64,
    status_out: *mut c_int,
) -> *mut c_char {
    let set = |len: i64, status: c_int| unsafe {
        if !len_out.is_null() {
            *len_out = len;
        }
        if !status_out.is_null() {
            *status_out = status;
        }
    };
    if text.len() > max_bytes || text.len() > i64::MAX as usize - 1 {
        set(0, -2);
        return std::ptr::null_mut();
    }
    let mut buf: Vec<u8> = Vec::new();
    if buf.try_reserve_exact(text.len() + 1).is_err() {
        set(0, -1);
        return std::ptr::null_mut();
    }
    buf.extend_from_slice(text.as_bytes());
    buf.push(0);
    let len = text.len() as i64;
    let ptr = Box::leak(buf.into_boxed_slice()).as_mut_ptr() as *mut c_char;
    set(len, 0);
    ptr
}

/// تحرير خرج [`alloc_out`] بنفس الطول الذي أُعيد معه.
/// فارغ آمن؛ طول سالب لا يحرر شيئًا (عقد المضيف أن
/// يمرر الطول المعاد حرفيًا).
#[no_mangle]
pub unsafe extern "C" fn onyx_link_free(ptr: *mut c_char, len: i64) {
    if ptr.is_null() || len < 0 {
        return;
    }
    let slice = unsafe { std::slice::from_raw_parts_mut(ptr as *mut u8, len as usize + 1) };
    drop(unsafe { Box::from_raw(slice as *mut [u8]) });
}

/// 1 = احجب، 0 = اسمح. `custom_filters` نص قوائم المستخدم.
/// هذا المدخل بلا فك CNAME لمضيفي المراحل الأقدم.
#[no_mangle]
pub unsafe extern "C" fn onyx_shields_decide(
    url: *const c_char,
    first_party_url: *const c_char,
    resource_type: *const c_char,
    ads_mode: c_int,
    custom_filters: *const c_char,
) -> c_int {
    unsafe {
        shields_decide_inner(
            url,
            first_party_url,
            resource_type,
            ads_mode,
            custom_filters,
            false,
        )
    }
}

/// كـ[`onyx_shields_decide`] مع فك إخفاء CNAME حي محلي
/// (`cname_dns`) — مستدعيه الوحيد مسار طلبات stage7
/// (`OnBeforeResourceLoad`). الحلّال غير حاجب وفشل
/// DNS مفتوح، فلا طلب يتجمد ولا حجب يُخترع من خطأ.
#[no_mangle]
pub unsafe extern "C" fn onyx_shields_decide_cname(
    url: *const c_char,
    first_party_url: *const c_char,
    resource_type: *const c_char,
    ads_mode: c_int,
    custom_filters: *const c_char,
) -> c_int {
    unsafe {
        shields_decide_inner(
            url,
            first_party_url,
            resource_type,
            ads_mode,
            custom_filters,
            true,
        )
    }
}

unsafe fn shields_decide_inner(
    url: *const c_char,
    first_party_url: *const c_char,
    resource_type: *const c_char,
    ads_mode: c_int,
    custom_filters: *const c_char,
    use_cname: bool,
) -> c_int {
    let request = EngineRequest {
        tab: EngineTabId(0),
        url: unsafe { cstr(url) },
        first_party_url: unsafe { cstr(first_party_url) },
        resource_type: unsafe { cstr(resource_type) },
        is_navigation: false,
        ads_mode,
    };
    let custom = unsafe { cstr(custom_filters) };
    with_core(|core| {
        core.set_custom_filters(&custom);
        let decision = if use_cname {
            core.decide_request_with_cname(&request)
        } else {
            core.decide_request(&request)
        };
        match decision {
            RequestDecision::Block => 1,
            _ => 0,
        }
    })
}

/// كتابة بايتات ثنائية (جسم مورد redirect قد يحمل
/// أصفارًا) بلا اقتطاع صامت: -2 تجاوز البفر صراحة.
unsafe fn write_bytes_out(bytes: &[u8], out: *mut c_char, cap: c_int) -> c_int {
    if out.is_null() || cap <= 0 {
        return -1;
    }
    if bytes.len() >= cap as usize {
        return -2;
    }
    unsafe {
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), out as *mut u8, bytes.len());
        *out.add(bytes.len()) = 0;
    }
    bytes.len() as c_int
}

/// قرار Shields كامل للمضيف الحي (TEAM10-ADBLOCK-HOST).
/// الرموز: 0 مرور، 1 حجب، 2 redirect (الجسم الثنائي
/// في `out` وطوله في `out_len`، والنوع في `mime_out`،
/// والاسم الكنسي في `name_out`)، 3 إعادة كتابة
/// removeparam (الرابط
/// الجديد في `out`)، 4 حجب لمورد redirect غير معروف
/// (الاسم في `name_out` للسجل)، سالب = فشل بفر صريح
/// (-2 تجاوز) فيحجب المضيف redirect ويمرّر إعادة
/// الكتابة بلا تغيير مع سجل، لا قصّ صامت.
/// `use_cname` غير الصفر = فك CNAME حي كما
/// [`onyx_shields_decide_cname`]. الإطار الرئيسي يمرر
/// نوع `document` ويطبق المضيف إعادة الكتابة وحدها.
#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub unsafe extern "C" fn onyx_shields_decide_full(
    url: *const c_char,
    first_party_url: *const c_char,
    resource_type: *const c_char,
    ads_mode: c_int,
    custom_filters: *const c_char,
    method: *const c_char,
    use_cname: c_int,
    out: *mut c_char,
    out_cap: c_int,
    out_len: *mut c_int,
    mime_out: *mut c_char,
    mime_cap: c_int,
    name_out: *mut c_char,
    name_cap: c_int,
) -> c_int {
    let request = EngineRequest {
        tab: EngineTabId(0),
        url: unsafe { cstr(url) },
        first_party_url: unsafe { cstr(first_party_url) },
        resource_type: unsafe { cstr(resource_type) },
        is_navigation: false,
        ads_mode,
    };
    let custom = unsafe { cstr(custom_filters) };
    let method = unsafe { cstr(method) };
    let decision = with_core(|core| {
        core.set_custom_filters(&custom);
        core.decide_request_full(&request, &method, use_cname != 0)
    });
    match decision {
        ShieldsDecision::Continue => 0,
        ShieldsDecision::Block => 1,
        ShieldsDecision::BlockUnknownRedirect(name) => {
            let _ = unsafe { write_out(&name, name_out, name_cap) };
            4
        }
        ShieldsDecision::Redirect(resource) => {
            if unsafe { write_out(resource.mime, mime_out, mime_cap) } < 0
                || unsafe { write_out(resource.name, name_out, name_cap) } < 0
            {
                return -2;
            }
            let n = unsafe { write_bytes_out(resource.body, out, out_cap) };
            if n < 0 {
                n
            } else {
                if !out_len.is_null() {
                    unsafe { *out_len = n };
                }
                2
            }
        }
        ShieldsDecision::Rewrite(rewritten) => {
            let n = unsafe { write_out(&rewritten, out, out_cap) };
            if n < 0 {
                n
            } else {
                if !out_len.is_null() {
                    unsafe { *out_len = n };
                }
                3
            }
        }
    }
}

/// GPC الفعّال من جسر privacy (C6-FIX-HOST/REVSEC-07):
/// المضيف لا يقرر بالمفتاح الخام بعد؛ يمرر مفتاح
/// المستخدم وسياسة مفروضة ثلاثية (0 إطفاء مفروض،
/// 1 تشغيل مفروض، غير ذلك لا سياسة) ويستهلك ناتج
/// `data_stage4::gpc_effective` (جسر
/// `onyx-rust-privacy`) للترويسة وحقن JS معًا، فإطفاء
/// المستخدم يعمل بلا سياسة والسياسة تحسم إن وُجدت.
/// لا مصدر سياسة في المضيف بعد فيمرر -1؛ عند وصوله
/// يمرر 0/1 هنا بلا تغيير في منطق القرار.
#[no_mangle]
pub unsafe extern "C" fn onyx_gpc_effective(user_enabled: c_int, policy: c_int) -> c_int {
    let policy = match policy {
        0 => Some(false),
        1 => Some(true),
        _ => None,
    };
    crate::data_stage4::gpc_effective(user_enabled != 0, policy) as c_int
}

#[no_mangle]
pub unsafe extern "C" fn onyx_injection_js(
    host: *const c_char,
    gpc: c_int,
    cosmetic: c_int,
    custom_filters: *const c_char,
    out: *mut c_char,
    cap: c_int,
) -> c_int {
    let host = unsafe { cstr(host) };
    let custom = unsafe { cstr(custom_filters) };
    let js = with_core(|core| {
        core.set_custom_filters(&custom);
        core.injection_js(&host, gpc != 0, cosmetic != 0)
    });
    unsafe { write_out(&js, out, cap) }
}

#[no_mangle]
pub unsafe extern "C" fn onyx_note_blocked(site_host: *const c_char, url: *const c_char) -> i64 {
    let host = unsafe { cstr(site_host) };
    let url = unsafe { cstr(url) };
    with_core(|core| core.note_blocked(&host, &url))
}

#[no_mangle]
pub unsafe extern "C" fn onyx_reset_site_count(site_host: *const c_char) {
    let host = unsafe { cstr(site_host) };
    with_core(|core| core.reset_site_count(&host));
}

#[no_mangle]
pub unsafe extern "C" fn onyx_site_blocked_count(site_host: *const c_char) -> i64 {
    let host = unsafe { cstr(site_host) };
    with_core(|core| core.site_blocked_count(&host) as i64)
}

#[no_mangle]
pub unsafe extern "C" fn onyx_strip_cookie(
    url: *const c_char,
    first_party_url: *const c_char,
    cookie_mode: c_int,
) -> c_int {
    let mode = match cookie_mode {
        1 => CookieBlockMode::Blocked,
        2 => CookieBlockMode::Allow,
        _ => CookieBlockMode::CrossSiteBlocked,
    };
    strip_cookie_header(
        &unsafe { cstr(url) },
        &unsafe { cstr(first_party_url) },
        mode,
    ) as c_int
}

#[no_mangle]
pub unsafe extern "C" fn onyx_https_upgrade(
    url: *const c_char,
    https_mode: c_int,
    out: *mut c_char,
    cap: c_int,
) -> c_int {
    let mode = match https_mode {
        0 => HttpsUpgradeMode::StrictMode,
        2 => HttpsUpgradeMode::DisabledMode,
        _ => HttpsUpgradeMode::StandardMode,
    };
    match https_upgrade(&unsafe { cstr(url) }, mode) {
        Some(upgraded) => unsafe { write_out(&upgraded, out, cap) },
        None => -1,
    }
}

/// تفسير شريط العنوان بمنطق omnibox.rs المختبر (إصلاح R-05)
/// مع محرك بحث البروفايل.
#[no_mangle]
pub unsafe extern "C" fn onyx_resolve_input(
    input: *const c_char,
    search_engine: *const c_char,
    out: *mut c_char,
    cap: c_int,
) -> c_int {
    let input = unsafe { cstr(input) };
    let engine = SearchEngine::from_id(&unsafe { cstr(search_engine) });
    let target = resolve_input(&input);
    let url = match &target {
        crate::omnibox::NavigationTarget::Search { query, .. } => {
            engine.search_url(&percent_encode(query))
        }
        other => other.display_url().to_string(),
    };
    unsafe { write_out(&url, out, cap) }
}

/// اقتراحات شريط العنوان من منطق `visual_parity` المختبر.
/// المدخلات: المكتوب، سجل `url\ttitle` بسطر لكل زيارة (الأقدم
/// أولًا)، إشارات `title\turl`. المخرجات أسطر `kind\ttitle\turl`
/// ‏(kind: typed/history/bookmark/internal/search). لا شبكة هنا:
/// اقتراحات بحث خارجية ليست عندنا بعد (عيب مرقم في وثيقة
/// التكافؤ البصري)، فلا تُرسل كتابة المستخدم لأي خادم.
#[no_mangle]
pub unsafe extern "C" fn onyx_omnibox_suggestions(
    query: *const c_char,
    history_tsv: *const c_char,
    bookmarks_tsv: *const c_char,
    out: *mut c_char,
    cap: c_int,
) -> c_int {
    unsafe {
        onyx_omnibox_suggestions2(
            query,
            history_tsv,
            bookmarks_tsv,
            std::ptr::null(),
            out,
            cap,
        )
    }
}

/// كالسابق مع تبويبات مفتوحة `title\turl\tindex` بسطر لكل
/// تبويب؛ المخرجات `kind\ttitle\turl\ttab_index`.
#[no_mangle]
pub unsafe extern "C" fn onyx_omnibox_suggestions2(
    query: *const c_char,
    history_tsv: *const c_char,
    bookmarks_tsv: *const c_char,
    open_tabs_tsv: *const c_char,
    out: *mut c_char,
    cap: c_int,
) -> c_int {
    let query = unsafe { cstr(query) };
    let parse = |text: String| -> Vec<(String, String)> {
        text.lines()
            .filter_map(|line| {
                let (a, b) = line.split_once('\t')?;
                Some((a.to_string(), b.to_string()))
            })
            .collect()
    };
    let history = parse(unsafe { cstr(history_tsv) });
    let bookmarks = parse(unsafe { cstr(bookmarks_tsv) });
    let internal: Vec<(String, String)> = [
        ("Settings الإعدادات", "onyx://settings"),
        ("History السجل", "onyx://history"),
        ("Bookmarks الإشارات", "onyx://bookmarks"),
        ("Downloads التنزيلات", "onyx://downloads"),
        ("Passwords كلمات المرور", "onyx://passwords"),
        ("Extensions الإضافات", "onyx://extensions"),
        ("Wallet المحفظة", "onyx://wallet"),
        ("News الأخبار", "onyx://news"),
        ("Playlist قائمة التشغيل", "onyx://playlist"),
        ("ONYX Assistant مساعد ONYX", "onyx://leo"),
        ("Sync المزامنة", "onyx://sync"),
        ("Version الإصدار", "onyx://version"),
        (
            "Keyboard shortcuts اختصارات لوحة المفاتيح",
            "onyx://shortcuts",
        ),
        ("Permissions أذونات المواقع", "onyx://permissions"),
        ("Services خدمات ONYX", "onyx://services"),
        ("Clear data مسح بيانات التصفح", "onyx://clear-data"),
        ("Host surfaces أسطح المضيف", "onyx://host-surfaces"),
    ]
    .iter()
    .map(|(t, u)| (t.to_string(), u.to_string()))
    .collect();
    let open_tabs: Vec<(String, String, i32)> = if open_tabs_tsv.is_null() {
        Vec::new()
    } else {
        unsafe { cstr(open_tabs_tsv) }
            .lines()
            .filter_map(|line| {
                let mut f = line.split('\t');
                let title = f.next()?.to_string();
                let url = f.next()?.to_string();
                let index: i32 = f.next()?.parse().ok()?;
                Some((title, url, index))
            })
            .collect()
    };
    // TEAM9/VIS-12: خاصة بنيويًا بلا سجل/إشارات:
    // history_tsv فارغ sentinel من مدخل الخاصة
    // وحده (انظر onyx_omnibox_suggestions_private)
    // فيُستدعى منطق الخاصة الذي لا يستقبلهما أصلًا.
    let suggestions = if history_tsv.is_null() {
        crate::visual_parity::omnibox_suggestions_private(&query, &internal, &open_tabs)
    } else {
        crate::visual_parity::omnibox_suggestions_with_tabs(
            &query, &history, &bookmarks, &internal, &open_tabs,
        )
    };
    let mut text = String::new();
    for s in suggestions {
        let kind = match s.kind {
            crate::visual_parity::SuggestionKind::Typed => "typed",
            crate::visual_parity::SuggestionKind::History => "history",
            crate::visual_parity::SuggestionKind::Bookmark => "bookmark",
            crate::visual_parity::SuggestionKind::Internal => "internal",
            crate::visual_parity::SuggestionKind::Search => "search",
            crate::visual_parity::SuggestionKind::OpenTab => "tab",
        };
        let clean = |v: &str| v.replace(['\t', '\n'], " ");
        text.push_str(&format!(
            "{kind}\t{}\t{}\t{}\n",
            clean(&s.title),
            clean(&s.url),
            s.tab_index
        ));
    }
    unsafe { write_out(&text, out, cap) }
}

/// اقتراحات نافذة خاصة (VIS-12): لا معامل سجل ولا
/// إشارات في التوقيع نفسه، فلا تسرب بقراءة كود؛
/// تبويبات النافذة نفسها وصفحات داخلية وبحث فقط.
/// المضيف الخاص ينادي هذه لا العامة.
#[no_mangle]
pub unsafe extern "C" fn onyx_omnibox_suggestions_private(
    query: *const c_char,
    open_tabs_tsv: *const c_char,
    out: *mut c_char,
    cap: c_int,
) -> c_int {
    unsafe {
        onyx_omnibox_suggestions2(
            query,
            std::ptr::null(),
            std::ptr::null(),
            open_tabs_tsv,
            out,
            cap,
        )
    }
}

// ---------- مرحلتا 4 و5: صفحات وأفعال وأذونات وإضافات ----------

#[no_mangle]
pub unsafe extern "C" fn onyx_stage45_page(
    page: *const c_char,
    profile_dir: *const c_char,
    query: *const c_char,
    out: *mut c_char,
    cap: c_int,
) -> c_int {
    let html = crate::pages_stage45::render_page(
        &unsafe { cstr(page) },
        std::path::Path::new(&unsafe { cstr(profile_dir) }),
        &unsafe { cstr(query) },
    );
    unsafe { write_out(&html, out, cap) }
}

#[no_mangle]
pub unsafe extern "C" fn onyx_stage45_action(
    page: *const c_char,
    profile_dir: *const c_char,
    query: *const c_char,
    out: *mut c_char,
    cap: c_int,
) -> c_int {
    let log = crate::pages_stage45::handle_action(
        &unsafe { cstr(page) },
        std::path::Path::new(&unsafe { cstr(profile_dir) }),
        &unsafe { cstr(query) },
    );
    unsafe { write_out(&log, out, cap) }
}

/// حد جسم POST لفعل صفحة داخلية (C6-INT-HOST): نماذج
/// الأسرار حقولها قصيرة (رئيسية/مفتاح/رسالة توقيع)،
/// و256KiB سخي لها وحاجز ذاكرة صريح في آن. المضيف
/// يفرض الحد نفسه قبل الاستدعاء؛ هنا حزام ثانٍ فلا
/// يعتمد الرفض على مضيف واحد.
const INTERNAL_POST_BODY_MAX: usize = 256 * 1024;

/// `private` من المضيف وحده لا من النموذج: يُحذف أي
/// زوج `private` في الجسم (ولو مفتاحه مرمّزًا بالنسبة
/// المئوية) ثم تُلصق قيمة المضيف إن كانت النافذة
/// خاصة، فلا يستطيع نموذج مزوّر إخفاء الخاصة عن
/// `handle_action_body` ولا ادعاءها في عادية.
fn body_with_host_private(body: &str, is_private: bool) -> String {
    let mut kept: Vec<&str> = body
        .split('&')
        .filter(|pair| {
            !pair.is_empty()
                && !crate::pages_stage45::url_decode(pair.split('=').next().unwrap_or(""))
                    .eq_ignore_ascii_case("private")
        })
        .collect();
    if is_private {
        kept.push("private=1");
    }
    kept.join("&")
}

/// قناة جسم POST لأفعال الصفحات الداخلية (C6-INT-HOST
/// لمرحلتي 4 و5، وC6-FIX-HOST لمرحلتي 6 و7 بعد وصول
/// `handle_action_body` عندهما من C6-FIX-S67): المضيف
/// يقرأ `CefRequest::GetPostData` ويمرر البايتات
/// بطولها الصريح وعلم الخاصة من عنده، فتصل معالج
/// الجسم وحده — القناة الوحيدة لأفعال الأسرار. الجسم
/// لا يُسجَّل هنا ولا عند المضيف؛ الخارج سطر رمز آمن
/// فقط. جسم فارغ/متجاوز/غير UTF-8/فيه NUL رفض مغلق
/// برمز، بلا تنفيذ وبلا سقوط لقناة query.
#[allow(clippy::too_many_arguments)]
unsafe fn action_body_dispatch(
    page: *const c_char,
    profile_dir: *const c_char,
    body: *const u8,
    body_len: c_int,
    is_private: c_int,
    out: *mut c_char,
    cap: c_int,
    handler: fn(&str, &std::path::Path, &str) -> String,
) -> c_int {
    if body_len <= 0 || body.is_null() {
        return unsafe { write_out("POST_BODY_REJECTED_EMPTY", out, cap) };
    }
    if body_len as usize > INTERNAL_POST_BODY_MAX {
        return unsafe { write_out("POST_BODY_TOO_LARGE", out, cap) };
    }
    let bytes = unsafe { std::slice::from_raw_parts(body, body_len as usize) };
    let Ok(text) = std::str::from_utf8(bytes) else {
        return unsafe { write_out("POST_BODY_REJECTED_ENCODING", out, cap) };
    };
    if text.contains('\0') {
        return unsafe { write_out("POST_BODY_REJECTED_ENCODING", out, cap) };
    }
    let mut effective = body_with_host_private(text, is_private != 0);
    let log = handler(
        &unsafe { cstr(page) },
        std::path::Path::new(&unsafe { cstr(profile_dir) }),
        &effective,
    );
    // تصفير نسختنا من الجسم (فيه السر) بعد التنفيذ؛
    // نسخ Rust الداخلية الأخرى حدودها موثقة في C6-SEC.
    unsafe { effective.as_mut_vec() }.fill(0);
    unsafe { write_out(&log, out, cap) }
}

#[no_mangle]
pub unsafe extern "C" fn onyx_stage45_action_body(
    page: *const c_char,
    profile_dir: *const c_char,
    body: *const u8,
    body_len: c_int,
    is_private: c_int,
    out: *mut c_char,
    cap: c_int,
) -> c_int {
    unsafe {
        action_body_dispatch(
            page,
            profile_dir,
            body,
            body_len,
            is_private,
            out,
            cap,
            crate::pages_stage45::handle_action_body,
        )
    }
}

/// جسم POST لصفحات مرحلة 6 (استيراد كلمات المرور
/// `master`): نفس عقد مرحلتي 4 و5 حرفيًا.
#[no_mangle]
pub unsafe extern "C" fn onyx_stage6_action_body(
    page: *const c_char,
    profile_dir: *const c_char,
    body: *const u8,
    body_len: c_int,
    is_private: c_int,
    out: *mut c_char,
    cap: c_int,
) -> c_int {
    unsafe {
        action_body_dispatch(
            page,
            profile_dir,
            body,
            body_len,
            is_private,
            out,
            cap,
            crate::pages_stage6::handle_action_body,
        )
    }
}

/// جسم POST لصفحات مرحلة 7 (مفاتيح الترجمة/المساعد
/// وكلمة سر Sync): نفس العقد؛ المضيف لا يستدعي
/// `fetch_spec` بعد فعل سر (عقد C6-FIX-S67).
#[no_mangle]
pub unsafe extern "C" fn onyx_stage7_action_body(
    page: *const c_char,
    profile_dir: *const c_char,
    body: *const u8,
    body_len: c_int,
    is_private: c_int,
    out: *mut c_char,
    cap: c_int,
) -> c_int {
    unsafe {
        action_body_dispatch(
            page,
            profile_dir,
            body,
            body_len,
            is_private,
            out,
            cap,
            crate::pages_stage7::handle_action_body,
        )
    }
}

/// 0 اسأل المستخدم، 1 سماح محفوظ، 2 حظر محفوظ.
#[no_mangle]
pub unsafe extern "C" fn onyx_permission_decide(
    profile_dir: *const c_char,
    origin: *const c_char,
    cef_bits: c_int,
) -> c_int {
    let dir = unsafe { cstr(profile_dir) };
    // TEAM9: انتهاءات أذونات مؤقتة تُمسح قبل القرار
    // وتُزال قواعدها من permissions.txt، فلا يحكم
    // سماح منتهٍ طلبًا جديدًا.
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    with_integration(|integration| {
        integration.host_permission_sweep(std::path::Path::new(&dir), now)
    });
    crate::pages_stage45::permission_decide(
        std::path::Path::new(&dir),
        &unsafe { cstr(origin) },
        cef_bits as u32,
    )
}

#[no_mangle]
pub unsafe extern "C" fn onyx_extension_scripts_frame(
    profile_dir: *const c_char,
    url: *const c_char,
    is_main_frame: c_int,
    out: *mut c_char,
    cap: c_int,
) -> c_int {
    let js = crate::pages_stage45::extension_scripts_js_frame(
        std::path::Path::new(&unsafe { cstr(profile_dir) }),
        &unsafe { cstr(url) },
        is_main_frame != 0,
    );
    unsafe { write_out(&js, out, cap) }
}

/// أسماء تنزيلات جارية محجوزة (مجلد، اسم): التفريد ضد
/// ملفات القرص وحده لا يكفي، فتنزيلات متزامنة بنفس الاسم
/// المقترح تأخذ كلها الاسم نفسه قبل أن يوجد أي ملف، ثم
/// يفرّد Chromium الملفات الفعلية بصمت وتبقى سجلاتنا
/// كلها باسم واحد لا يطابق ملفاتها (عيب كشفه اختبار
/// الثبات SOAK-01). الحجز يُحرَّر عند انتهاء التنزيل أو
/// إلغائه عبر `onyx_release_download_name`.
fn reserved_download_names() -> &'static Mutex<std::collections::HashSet<(String, String)>> {
    static RESERVED: std::sync::OnceLock<Mutex<std::collections::HashSet<(String, String)>>> =
        std::sync::OnceLock::new();
    RESERVED.get_or_init(|| Mutex::new(std::collections::HashSet::new()))
}

#[no_mangle]
pub unsafe extern "C" fn onyx_safe_download_name(
    suggested: *const c_char,
    url: *const c_char,
    download_dir: *const c_char,
    out: *mut c_char,
    cap: c_int,
) -> c_int {
    let dir = unsafe { cstr(download_dir) };
    let mut existing: Vec<String> = std::fs::read_dir(&dir)
        .map(|rd| {
            rd.flatten()
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    let safe =
        crate::data_stage4::safe_file_name(&unsafe { cstr(suggested) }, &unsafe { cstr(url) });
    let unique = {
        let mut reserved = reserved_download_names()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        existing.extend(
            reserved
                .iter()
                .filter(|(d, _)| *d == dir)
                .map(|(_, n)| n.clone()),
        );
        let unique = crate::data_stage4::unique_file_name(&safe, &existing);
        reserved.insert((dir.clone(), unique.clone()));
        unique
    };
    unsafe { write_out(&unique, out, cap) }
}

/// تحرير حجز اسم تنزيل انتهى/أُلغي (SOAK-01). اسم غير
/// محجوز لا أثر له.
#[no_mangle]
pub unsafe extern "C" fn onyx_release_download_name(
    download_dir: *const c_char,
    name: *const c_char,
) {
    let dir = unsafe { cstr(download_dir) };
    let name = unsafe { cstr(name) };
    if let Ok(mut reserved) = reserved_download_names().lock() {
        reserved.remove(&(dir, name));
    }
}

#[no_mangle]
pub unsafe extern "C" fn onyx_is_dangerous_file(name: *const c_char) -> c_int {
    crate::data_stage4::is_dangerous_file(&unsafe { cstr(name) }) as c_int
}

#[no_mangle]
pub unsafe extern "C" fn onyx_permission_names(
    cef_bits: c_int,
    out: *mut c_char,
    cap: c_int,
) -> c_int {
    let names: Vec<&str> = crate::data_stage4::SitePermission::from_cef_bits(cef_bits as u32)
        .iter()
        .map(|p| match p {
            crate::data_stage4::SitePermission::Camera => "الكاميرا",
            crate::data_stage4::SitePermission::Microphone => "الميكروفون",
            crate::data_stage4::SitePermission::Location => "الموقع الجغرافي",
            crate::data_stage4::SitePermission::Notifications => "الإشعارات",
            crate::data_stage4::SitePermission::Clipboard => "الحافظة",
            crate::data_stage4::SitePermission::Midi => "أجهزة MIDI",
            crate::data_stage4::SitePermission::ProtectedMedia => "الوسائط المحمية DRM",
        })
        .collect();
    let text = if names.is_empty() {
        "إذن غير معروف".to_string()
    } else {
        names.join("، ")
    };
    unsafe { write_out(&text, out, cap) }
}

#[no_mangle]
pub unsafe extern "C" fn onyx_extension_scripts(
    profile_dir: *const c_char,
    url: *const c_char,
    out: *mut c_char,
    cap: c_int,
) -> c_int {
    let js = crate::pages_stage45::extension_scripts_js(
        std::path::Path::new(&unsafe { cstr(profile_dir) }),
        &unsafe { cstr(url) },
    );
    unsafe { write_out(&js, out, cap) }
}

fn percent_encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            _ => out += &format!("%{b:02X}"),
        }
    }
    out
}

// ---------- مرحلة 6: صفحات وأفعال وقرار تعليق ----------

#[no_mangle]
pub unsafe extern "C" fn onyx_stage6_page(
    page: *const c_char,
    profile_dir: *const c_char,
    query: *const c_char,
    out: *mut c_char,
    cap: c_int,
) -> c_int {
    let html = crate::pages_stage6::render_page(
        &unsafe { cstr(page) },
        std::path::Path::new(&unsafe { cstr(profile_dir) }),
        &unsafe { cstr(query) },
    );
    unsafe { write_out(&html, out, cap) }
}

#[no_mangle]
pub unsafe extern "C" fn onyx_stage6_action(
    page: *const c_char,
    profile_dir: *const c_char,
    query: *const c_char,
    out: *mut c_char,
    cap: c_int,
) -> c_int {
    let log = crate::pages_stage6::handle_action(
        &unsafe { cstr(page) },
        std::path::Path::new(&unsafe { cstr(profile_dir) }),
        &unsafe { cstr(query) },
    );
    unsafe { write_out(&log, out, cap) }
}

/// قرار تعليق تبويب من سياسة Rust المختبرة (موفر ذاكرة
/// 8GB). flags: 1 نشط، 2 مثبت، 4 صوتي، 8 نموذج غير
/// محفوظ، 16 داخلي، 32 معلَّق أصلًا. mode: 0 إيقاف،
/// 1 معتدل، 2 أقصى. idle_override>0 عتبة اختبار صريحة
/// (لا تُستعمل في الاستعمال العادي).
#[no_mangle]
pub unsafe extern "C" fn onyx_tab_should_suspend(
    idle_seconds: i64,
    flags: c_int,
    mode: c_int,
    memory_pressure: c_int,
    idle_override: i64,
) -> c_int {
    use crate::stage6_core::{tab_should_suspend, MemorySaverMode, SuspendCandidate};
    let tab = SuspendCandidate {
        index: 0,
        idle_seconds: idle_seconds.max(0) as u64,
        pinned: flags & 2 != 0,
        audible: flags & 4 != 0,
        has_unsaved_form: flags & 8 != 0,
        is_active: flags & 1 != 0,
        is_internal: flags & 16 != 0,
        already_suspended: flags & 32 != 0,
        estimated_mb: 0,
    };
    if idle_override > 0 {
        // عتبة اختبار: نفس الاستثناءات، زمن أقصر فقط.
        let blocked = tab.is_active
            || tab.pinned
            || tab.audible
            || tab.has_unsaved_form
            || tab.is_internal
            || tab.already_suspended;
        return (!blocked && tab.idle_seconds >= idle_override as u64) as c_int;
    }
    let mode = match mode {
        0 => MemorySaverMode::Off,
        2 => MemorySaverMode::Maximum,
        _ => MemorySaverMode::Moderate,
    };
    tab_should_suspend(&tab, mode, memory_pressure != 0) as c_int
}

// ---------- مرحلة 7: صفحات وأفعال وجلب واستقبال ----------

#[no_mangle]
pub unsafe extern "C" fn onyx_stage7_page(
    page: *const c_char,
    profile_dir: *const c_char,
    query: *const c_char,
    out: *mut c_char,
    cap: c_int,
) -> c_int {
    let html = crate::pages_stage7::render_page(
        &unsafe { cstr(page) },
        std::path::Path::new(&unsafe { cstr(profile_dir) }),
        &unsafe { cstr(query) },
    );
    unsafe { write_out(&html, out, cap) }
}

#[no_mangle]
pub unsafe extern "C" fn onyx_stage7_action(
    page: *const c_char,
    profile_dir: *const c_char,
    query: *const c_char,
    out: *mut c_char,
    cap: c_int,
) -> c_int {
    let log = crate::pages_stage7::handle_action(
        &unsafe { cstr(page) },
        std::path::Path::new(&unsafe { cstr(profile_dir) }),
        &unsafe { cstr(query) },
    );
    unsafe { write_out(&log, out, cap) }
}

/// مواصفة طلب شبكة (RSS/ترجمة/مساعد) أو فارغ. قد تحمل
/// مفتاح المستخدم: المضيف لا يسجلها أبدًا.
/// S7-02/S7-15: مواصفة قطع ترجمة متعددة تتجاوز حد
/// `FETCH_SPEC_MAX_BYTES` ترجع -2 صراحة (المضيف يسجل
/// FETCH_SPEC_TOO_LARGE ولا يجلب شيئًا)، لا اقتطاع
/// صامت يرسل بعض القطع ويبدو كاملًا.
#[no_mangle]
pub unsafe extern "C" fn onyx_stage7_fetch_spec(
    page: *const c_char,
    profile_dir: *const c_char,
    query: *const c_char,
    out: *mut c_char,
    cap: c_int,
) -> c_int {
    let spec = crate::pages_stage7::fetch_spec(
        &unsafe { cstr(page) },
        std::path::Path::new(&unsafe { cstr(profile_dir) }),
        &unsafe { cstr(query) },
    );
    if spec.len() > crate::stage7_core::FETCH_SPEC_MAX_BYTES {
        return -2;
    }
    unsafe { write_out(&spec, out, cap) }
}

/// استقبال جسم استخراج/جلب بطوله الصريح (قد يحمل NUL).
#[no_mangle]
pub unsafe extern "C" fn onyx_stage7_ingest(
    kind: *const c_char,
    profile_dir: *const c_char,
    meta: *const c_char,
    body: *const c_char,
    body_len: c_int,
    out: *mut c_char,
    cap: c_int,
) -> c_int {
    let body_text = if body.is_null() || body_len <= 0 {
        String::new()
    } else {
        let bytes = unsafe { std::slice::from_raw_parts(body as *const u8, body_len as usize) };
        String::from_utf8_lossy(bytes).into_owned()
    };
    let log = crate::pages_stage7::ingest(
        &unsafe { cstr(kind) },
        std::path::Path::new(&unsafe { cstr(profile_dir) }),
        &unsafe { cstr(meta) },
        &body_text,
    );
    unsafe { write_out(&log, out, cap) }
}

// ---------- تصليب بصري: favicons ولون مجموعة ----------

/// اختيار رابط أيقونة من قائمة المحرك (سطر لكل رابط) أو
/// الافتراضي `/favicon.ico` لأصل الصفحة. -1 = لا أيقونة.
#[no_mangle]
pub unsafe extern "C" fn onyx_favicon_choose(
    urls_newline: *const c_char,
    page_url: *const c_char,
    out: *mut c_char,
    cap: c_int,
) -> c_int {
    let urls: Vec<String> = unsafe { cstr(urls_newline) }
        .lines()
        .map(str::to_string)
        .collect();
    let page = unsafe { cstr(page_url) };
    match crate::visual_parity::choose_favicon_url(&urls)
        .or_else(|| crate::visual_parity::default_favicon_url(&page))
    {
        Some(u) => unsafe { write_out(&u, out, cap) },
        None => -1,
    }
}

/// اسم ملف تخزين أيقونة أصل الصفحة داخل مجلد البيانات.
#[no_mangle]
pub unsafe extern "C" fn onyx_favicon_cache_name(
    page_url: *const c_char,
    out: *mut c_char,
    cap: c_int,
) -> c_int {
    match crate::visual_parity::favicon_cache_name(&unsafe { cstr(page_url) }) {
        Some(n) => unsafe { write_out(&n, out, cap) },
        None => -1,
    }
}

/// تطبيع بايتات أيقونة مجلوبة (أو data URL إن مُرر) إلى
/// PNG/JPEG. الإخراج ثنائي بلا صفر نهاية؛ -1 مرفوض،
/// -2 تجاوز البفر صراحة (S7-15).
#[no_mangle]
pub unsafe extern "C" fn onyx_favicon_normalize(
    data_url: *const c_char,
    bytes: *const u8,
    len: c_int,
    out: *mut u8,
    cap: c_int,
) -> c_int {
    if out.is_null() || cap <= 0 {
        return -1;
    }
    let data = unsafe { cstr(data_url) };
    let normalized = if !data.is_empty() {
        crate::visual_parity::normalize_favicon_data_url(&data)
    } else if bytes.is_null() || len <= 0 {
        None
    } else {
        let slice = unsafe { std::slice::from_raw_parts(bytes, len as usize) };
        crate::visual_parity::normalize_favicon(slice)
    };
    match normalized {
        Some(v) if v.len() <= cap as usize => {
            unsafe { std::ptr::copy_nonoverlapping(v.as_ptr(), out, v.len()) };
            v.len() as c_int
        }
        Some(_) => -2,
        None => -1,
    }
}

/// لون مجموعة بفهرس لوحة مختار من المستخدم.
#[no_mangle]
pub unsafe extern "C" fn onyx_group_color_index(index: c_int, out_rgb: *mut u8) -> c_int {
    if out_rgb.is_null() {
        return 0;
    }
    let ((r, g, b), black_text) = crate::visual_parity::group_color_by_index(index);
    unsafe {
        *out_rgb = r;
        *out_rgb.add(1) = g;
        *out_rgb.add(2) = b;
    }
    c_int::from(black_text)
}

/// لون رقاقة مجموعة: يكتب RGB في `out_rgb[3]` ويعيد
/// 1 إن كان النص الأسود هو المقروء على الخلفية.
#[no_mangle]
pub unsafe extern "C" fn onyx_group_color(group_id: c_int, out_rgb: *mut u8) -> c_int {
    if out_rgb.is_null() {
        return 0;
    }
    let ((r, g, b), black_text) = crate::visual_parity::group_color(group_id);
    unsafe {
        *out_rgb = r;
        *out_rgb.add(1) = g;
        *out_rgb.add(2) = b;
    }
    c_int::from(black_text)
}

// ---------- TEAM7-INTEGRATION: LinkRuntime + OwnServices ----------
//
// مستدعون حيون: المضيفان stage6/stage7 يستبدلان مساراتهما
// الموازية (حقن bool، ntp_views % 4، إعلان إتمام IsComplete،
// مرآة PruneHistoryLines) بنداءات هذه الدوال، وصفحة
// onyx://services تعرض صفوف OwnServices. وحدة تكامل واحدة
// خلف Mutex عالمي لحد FFI؛ مزامنة حالة المضيف قبل كل حدث
// داخل integration.rs (فلاتر المستخدم لا تضيع، وموقع
// Shields مطفأة لا يُحقن فيه شيء).

// TEAM9: الحالة العالمية في integration.rs حتى
// تراها صفحة host-surfaces نفسها (مصدر واحد).
fn with_integration<R>(f: impl FnOnce(&mut crate::integration::Integration) -> R) -> R {
    crate::integration::with_global_integration(f)
}

/// تنقّل رئيسي عبر LinkRuntime: إعدادات موقع محسومة
/// ثلاثية التجميل بصيغة تسلسل Rust (`site_fields`)،
/// وفلاتر مستخدم `filters.txt` تُزامن قبل الحقن فلا
/// تضيع، وglobals تجميل الكريت تسبق حقن Shields.
/// الخارج: JS الحقن في `out` (فارغ لموقع Shields مطفأة:
/// لا حقن إطلاقًا)، وبيانات `domain_blocking<TAB>gpc
/// <TAB>psst_count` في `meta_out`. -2 تجاوز بفر صريح.
#[allow(clippy::too_many_arguments)]
#[no_mangle]
pub unsafe extern "C" fn onyx_link_navigation(
    host: *const c_char,
    url: *const c_char,
    site_fields: *const c_char,
    shields_default_enabled: c_int,
    gpc_user_enabled: c_int,
    gpc_policy: c_int,
    custom_filters: *const c_char,
    out: *mut c_char,
    cap: c_int,
    meta_out: *mut c_char,
    meta_cap: c_int,
) -> c_int {
    let (js, meta) = navigation_outcome(
        host,
        url,
        site_fields,
        shields_default_enabled,
        gpc_user_enabled,
        gpc_policy,
        custom_filters,
    );
    let meta_n = unsafe { write_out(&meta, meta_out, meta_cap) };
    if meta_n < 0 {
        return meta_n;
    }
    unsafe { write_out(&js, out, cap) }
}

/// حساب تنقّل واحد مشترك بين صيغة البفر وصيغة
/// التخصيص الديناميكي: لا إعادة حساب عند تجاوز حجم،
/// فلا أثر جانبي مكرر في LinkRuntime.
#[allow(clippy::too_many_arguments)]
fn navigation_outcome(
    host: *const c_char,
    url: *const c_char,
    site_fields: *const c_char,
    shields_default_enabled: c_int,
    gpc_user_enabled: c_int,
    gpc_policy: c_int,
    custom_filters: *const c_char,
) -> (String, String) {
    let host = unsafe { cstr(host) };
    let url = unsafe { cstr(url) };
    let site_fields = unsafe { cstr(site_fields) };
    let custom = unsafe { cstr(custom_filters) };
    let policy = match gpc_policy {
        0 => Some(false),
        1 => Some(true),
        _ => None,
    };
    let outcome = with_integration(|integration| {
        integration.navigation(
            &host,
            &url,
            &site_fields,
            shields_default_enabled != 0,
            gpc_user_enabled != 0,
            policy,
            &custom,
        )
    });
    let meta = format!(
        "{}\t{}\t{}",
        outcome.domain_blocking,
        outcome.gpc_header.is_some() as c_int,
        outcome.psst_rules.len()
    );
    (outcome.injection_js, meta)
}

/// TF-05: تنقّل بخرج ديناميكي بدل بفر المضيف الثابت
/// 64KiB الذي كان يفشل صامتًا مع فلاتر كبيرة. يعيد
/// مؤشر JS يحرره المضيف بـ`onyx_link_free(ptr, len)`
/// بعد نسخه، وطوله في `len_out` وحالته في
/// `status_out` (0 نجاح، -2 فوق سقف 64MiB، -1 فشل
/// تخصيص/بيانات). الفشل مؤشر فارغ صريح يسجله المضيف
/// `INJECTION_FFI_FAILED`، لا غياب حقن بلا أثر.
#[allow(clippy::too_many_arguments)]
#[no_mangle]
pub unsafe extern "C" fn onyx_link_navigation_alloc(
    host: *const c_char,
    url: *const c_char,
    site_fields: *const c_char,
    shields_default_enabled: c_int,
    gpc_user_enabled: c_int,
    gpc_policy: c_int,
    custom_filters: *const c_char,
    len_out: *mut i64,
    meta_out: *mut c_char,
    meta_cap: c_int,
    status_out: *mut c_int,
) -> *mut c_char {
    let (js, meta) = navigation_outcome(
        host,
        url,
        site_fields,
        shields_default_enabled,
        gpc_user_enabled,
        gpc_policy,
        custom_filters,
    );
    if unsafe { write_out(&meta, meta_out, meta_cap) } < 0 {
        unsafe {
            if !len_out.is_null() {
                *len_out = 0;
            }
            if !status_out.is_null() {
                *status_out = -1;
            }
        }
        return std::ptr::null_mut();
    }
    unsafe { alloc_out(&js, LINK_NAVIGATION_MAX_BYTES, len_out, status_out) }
}

/// تبويب جديد عبر نموذج عدّاد NTP المترجم
/// (`register_ntp_view`) بدل `ntp_views % 4` عند
/// المضيف: عدّاد المضيف المحفوظ يُزامن قبل الحدث،
/// ويعيد فهرس الخلفية ويكتب العدّاد الجديد في
/// `out_views` ليحفظه المضيف كما الآن.
#[no_mangle]
pub unsafe extern "C" fn onyx_link_new_tab(
    ntp_views: i64,
    background_index: c_int,
    now_micros: i64,
    out_views: *mut i64,
) -> c_int {
    let (bg, views) = with_integration(|integration| {
        integration.new_tab(
            ntp_views.max(0) as u64,
            background_index.max(0) as usize,
            now_micros,
        )
    });
    if !out_views.is_null() {
        unsafe { *out_views = views as i64 };
    }
    bg as c_int
}

/// بوابة إتمام تنزيل أعلنه CEF مكتملًا: لا إعلان إتمام
/// قبل بوابة LinkRuntime، وصورة مدعومة تُجرَّد IPTC
/// محليًا ثم يُرد للبوابة قبل الإعلان. الرموز:
/// 0 جاهز، 2 تجريد جارٍ (لا إعلان)، 3 الأعلى غير جاهز
/// (لا إعلان)، 5 جاهز بعد تجريد فعلي، 6 جاهز بعد
/// محاولة تجريد بلا إزالة/فشل معلن (كما الأصل يتمم
/// بأي حال، بلا ادعاء تجريد).
#[no_mangle]
pub unsafe extern "C" fn onyx_link_download_complete(
    profile_dir: *const c_char,
    host_download_id: i64,
    url: *const c_char,
    file_name: *const c_char,
    full_path: *const c_char,
) -> c_int {
    let profile_dir = unsafe { cstr(profile_dir) };
    let url = unsafe { cstr(url) };
    let file_name = unsafe { cstr(file_name) };
    let full_path = unsafe { cstr(full_path) };
    with_integration(|integration| {
        integration
            .download_complete(
                &profile_dir,
                host_download_id.max(0) as u32,
                &url,
                &file_name,
                &full_path,
            )
            .code()
    })
}

/// قصّ احتفاظ تاريخ عبر LinkRuntime بدل مرآة
/// `PruneHistoryLines` في C++: نص الأسطر داخلًا، والنص
/// المقصوص خارجًا بصيغة الأسطر نفسها، وعدد المقصوص في
/// `pruned_out`. -2 تجاوز بفر صريح (المضيف يبقي أسطره
/// ويسجل، لا قصّ صامت جزئي).
#[no_mangle]
pub unsafe extern "C" fn onyx_link_history_prune(
    text: *const c_char,
    now_unix: i64,
    retention_days_pref: c_int,
    out: *mut c_char,
    cap: c_int,
    pruned_out: *mut i64,
) -> c_int {
    let text = unsafe { cstr(text) };
    let (pruned_text, pruned) = with_integration(|integration| {
        integration.prune_history_text(&text, now_unix, retention_days_pref)
    });
    if !pruned_out.is_null() {
        unsafe { *pruned_out = pruned as i64 };
    }
    unsafe { write_out(&pruned_text, out, cap) }
}

/// TF-06: قصّ تاريخ بخرج ديناميكي بدل بفر المضيف
/// `text.size()+1024` الذي لا يتسع لتمدد تطبيع أسطر
/// الرابط-وحده الكثيرة، وبلا تحويل حجم إلى `int`.
/// يعيد مؤشر النص المقصوص يحرره المضيف
/// بـ`onyx_link_free(ptr, len)`، وطوله في `len_out`
/// وعدد المقصوص في `pruned_out` وحالته في
/// `status_out` (0 نجاح، -2 فوق سقف 256MiB، -1 فشل
/// تخصيص). الفشل مؤشر فارغ صريح: المضيف يبقي أسطره
/// ويسجل `HISTORY_PRUNE_FFI_FAILED` كما كان.
#[no_mangle]
pub unsafe extern "C" fn onyx_link_history_prune_alloc(
    text: *const c_char,
    now_unix: i64,
    retention_days_pref: c_int,
    len_out: *mut i64,
    pruned_out: *mut i64,
    status_out: *mut c_int,
) -> *mut c_char {
    let text = unsafe { cstr(text) };
    let (pruned_text, pruned) = with_integration(|integration| {
        integration.prune_history_text(&text, now_unix, retention_days_pref)
    });
    if !pruned_out.is_null() {
        unsafe { *pruned_out = pruned as i64 };
    }
    unsafe {
        alloc_out(
            &pruned_text,
            LINK_HISTORY_PRUNE_MAX_BYTES,
            len_out,
            status_out,
        )
    }
}

/// صفوف خدماتنا الخمس عشرة TSV ببواباتها الصريحة من
/// قرارات المستخدم في `stage7.txt` نفسها التي تقرأها
/// صفحة onyx://services (TF-10 `rows_with_decisions`):
/// وجهة بلا قرار DisabledByDecision، وتفعيل بلا
/// موافقة NeedsConsent (تظهر NeedsOwnService في TSV
/// بمعنى `shell_gate`)، ووجهة Brave مرفوضة. يستدعيه
/// المضيفان عند الإقلاع لملخص بوابات معلن.
#[no_mangle]
pub unsafe extern "C" fn onyx_link_services_rows(
    profile_dir: *const c_char,
    out: *mut c_char,
    cap: c_int,
) -> c_int {
    let dir = unsafe { cstr(profile_dir) };
    let tsv = with_integration(|integration| {
        let rows = integration.services_rows_for_dir(std::path::Path::new(&dir));
        crate::integration::services_rows_tsv(&rows)
    });
    unsafe { write_out(&tsv, out, cap) }
}

/// TF-08 خطاف حد البروفايل عند FFI: عزل حالة التكامل
/// العابرة (LinkRuntime/تنزيلات/تهيئة خدمات). يستدعيه
/// المضيفان عند تدمير نافذة خاصة، فلا تحكم حالة
/// الخاصة بروفايلًا لاحقًا في العملية نفسها. الحدث
/// التالي يعيد مزامنة ما يحتاجه من المضيف/القرص.
#[no_mangle]
pub unsafe extern "C" fn onyx_link_reset_transient_state() {
    with_integration(|integration| integration.reset_transient_state());
}

// ---------- TEAM9: أسطح المضيف + VIS حية ----------
//
// حدث سطح مضيف واحد ببروتوكول TSV صريح: `event` اسم
// ثابت و`fields` حقول مفصولة بتاب بحسب الحدث، والخرج
// أسطر `key\tvalue` فيها دائمًا `action` و`gate`.
// أحداث: drm(dir,origin) pdf(url,w,h)
// threat(subject,safety_net_csv,sb_type) ack-threat(id)
// wallet(origin,accounts_csv) permission-grant(origin,
// perm_key,lifetime_idx) permission-sweep(dir)
// page-close(origin) blocklist(dir,channel)
// ack-extension(id) component-schedule(now,interval,
// disabled,allow_switch,enable_updater)
// component-tick(now,disabled,allow_switch,enable_updater)
// private-pref(normal_dir,name,value) psst(dir,url)
// ack-psst(url,rule,version) counts()
// خطوات PSST الجديدة تخرج أسطرًا إضافية
// `psst_step\trule\tversion` وسكربتاتها في خرج
// منفصل؟ لا: السكربت قد يحوي تاب/سطر، فيخرج
// بترميز طولي في حقل `psst_scripts` واحد بصيغة
// `rule\tversion\tlen\n<script>` مكررة — يقرأها
// المضيف وينفذها في الصفحة ثم يعترف لكل خطوة.
#[no_mangle]
pub unsafe extern "C" fn onyx_host_surface_event(
    event: *const c_char,
    fields: *const c_char,
    out: *mut c_char,
    cap: c_int,
) -> c_int {
    use crate::host_surfaces::{
        ComponentScheduleAction, ComponentTickAction, ComponentUpdateInputs, DrmAction,
        PdfPreviewAction, PrivatePrefAction, PsstPageAction, WalletAction,
    };
    use crate::integration::host_gate_label;
    let event = unsafe { cstr(event) };
    let fields = unsafe { cstr(fields) };
    let f: Vec<&str> = fields.split('\t').collect();
    let get = |i: usize| f.get(i).copied().unwrap_or("");
    let now_unix = || {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0)
    };
    let component_inputs = |base: usize| ComponentUpdateInputs {
        is_component_update_disabled: get(base) == "1",
        allow_switch_present: get(base + 1) == "1",
        enable_updater: get(base + 2) != "0",
        is_mac: cfg!(target_os = "macos"),
    };
    let text = with_integration(|integration| -> String {
        match event.as_str() {
            "drm" => {
                let o = integration.host_drm_request(std::path::Path::new(get(0)), get(1));
                let (action, id) = match o.action {
                    DrmAction::PlayPendingCdmActivation => ("play-pending-cdm", 0),
                    DrmAction::ShowOptInPrompt { prompt_id } => ("show-opt-in-prompt", prompt_id),
                    DrmAction::Blocked => ("blocked", 0),
                };
                format!(
                    "action\t{action}\ngate\t{}\nid\t{id}\n",
                    host_gate_label(o.gate)
                )
            }
            "pdf" => {
                let w: f32 = get(1).parse().unwrap_or(0.0);
                let h: f32 = get(2).parse().unwrap_or(0.0);
                let o = integration.host_pdf_preview(get(0), w, h);
                match o.action {
                    PdfPreviewAction::RenderBitmapPendingHost { width, height } => format!(
                        "action\trender-bitmap-pending-host\ngate\t{}\nwidth\t{width}\nheight\t{height}\n",
                        host_gate_label(o.gate)
                    ),
                    PdfPreviewAction::RejectedInvalidInput => format!(
                        "action\trejected-invalid-input\ngate\t{}\n",
                        host_gate_label(o.gate)
                    ),
                }
            }
            "threat" => {
                let safety: Vec<i32> = get(1)
                    .split(',')
                    .filter_map(|v| v.trim().parse().ok())
                    .collect();
                let sb: i32 = get(2).parse().unwrap_or(999);
                let o = integration.host_threat_report(get(0), &safety, sb);
                let action = match o.action {
                    crate::link_bridges::ThreatAction::Allow => "allow",
                    crate::link_bridges::ThreatAction::Block => "block",
                    crate::link_bridges::ThreatAction::UnknownNeverSafe => "unknown-never-safe",
                };
                format!(
                    "action\t{action}\ngate\t{}\nid\t{}\n",
                    host_gate_label(o.gate),
                    o.warning_id.unwrap_or(0)
                )
            }
            "ack-threat" => {
                let ok = integration.host_ack_threat(get(0).parse().unwrap_or(0));
                format!("action\tack\ngate\tPendingHost\nok\t{}\n", ok as i32)
            }
            "wallet" => {
                let accounts: Vec<String> =
                    get(1).split(',').map(|a| a.trim().to_string()).collect();
                let o = integration.host_wallet_request(get(0), &accounts);
                let (action, id) = match o.action {
                    WalletAction::ShowWalletPrompt { request_id } => {
                        ("show-wallet-prompt", request_id)
                    }
                    WalletAction::RejectOrigin => ("reject-origin", 0),
                };
                format!(
                    "action\t{action}\ngate\t{}\nid\t{id}\naccepted\t{}\naccounts\t{}\n",
                    host_gate_label(o.gate),
                    o.accepted as i32,
                    o.sanitized_account_count
                )
            }
            "permission-grant" => {
                let idx: usize = get(2).parse().unwrap_or(usize::MAX);
                match integration.host_permission_grant(get(0), get(1), idx, now_unix()) {
                    Some(expiry) => {
                        let label = match expiry {
                            crate::data_stage4::LifetimeExpiry::PageClose => {
                                "page-close".to_string()
                            }
                            crate::data_stage4::LifetimeExpiry::Forever => "forever".to_string(),
                            crate::data_stage4::LifetimeExpiry::AtUnix(at) => format!("at:{at}"),
                        };
                        format!(
                            "action\tgranted\ngate\tPendingHost\nexpiry\t{label}\npersistence\tInMemoryOnlyTsvColumnMissing\n"
                        )
                    }
                    None => "action\trejected\ngate\tBlockedByDecision\n".to_string(),
                }
            }
            "permission-sweep" => {
                let removed =
                    integration.host_permission_sweep(std::path::Path::new(get(0)), now_unix());
                format!(
                    "action\tswept\ngate\tPendingHost\nremoved\t{}\n",
                    removed.len()
                )
            }
            "page-close" => {
                let n = integration.host_page_close(get(0));
                format!("action\tpage-close\ngate\tPendingHost\nremoved\t{n}\n")
            }
            "blocklist" => {
                let o = integration.host_extension_blocklist(std::path::Path::new(get(0)), get(1));
                format!(
                    "action\t{}\ngate\t{}\ndisabled\t{}\nnotices\t{}\n",
                    if o.sweep_ran { "swept" } else { "no-sweep" },
                    host_gate_label(o.gate),
                    o.disabled_ids.join(","),
                    o.notices.len()
                )
            }
            "ack-extension" => {
                let ok = integration.host_ack_extension_notice(get(0));
                format!("action\tack\ngate\tPendingHost\nok\t{}\n", ok as i32)
            }
            "component-schedule" => {
                let now: i64 = get(0).parse().unwrap_or_else(|_| now_unix());
                let interval: i64 = get(1).parse().unwrap_or(0);
                let o = integration.host_component_schedule(now, interval, component_inputs(2));
                let action = match o.action {
                    ComponentScheduleAction::Scheduled => "scheduled",
                    ComponentScheduleAction::DisabledByDecision => "disabled-by-decision",
                    ComponentScheduleAction::RejectedInvalidInterval => "rejected-invalid-interval",
                };
                format!(
                    "action\t{action}\ngate\t{}\nnext_due\t{}\nmay_run\t{}\n",
                    host_gate_label(o.gate),
                    o.next_due_unix.unwrap_or(0),
                    o.may_run as i32
                )
            }
            "component-tick" => {
                let now: i64 = get(0).parse().unwrap_or_else(|_| now_unix());
                let o = integration.host_component_tick(now, component_inputs(1));
                let (action, next) = match o.action {
                    ComponentTickAction::DuePendingOwnServiceFetch => {
                        ("due-pending-own-service-fetch", 0)
                    }
                    ComponentTickAction::NotDue { next_due_unix } => ("not-due", next_due_unix),
                    ComponentTickAction::NotScheduled => ("not-scheduled", 0),
                    ComponentTickAction::DisabledByDecision => ("disabled-by-decision", 0),
                };
                format!(
                    "action\t{action}\ngate\t{}\nnext_due\t{next}\n",
                    host_gate_label(o.gate)
                )
            }
            "private-pref" => {
                let (o, applied) = integration.host_private_pref_write(
                    std::path::Path::new(get(0)),
                    get(1),
                    get(2),
                );
                let action = match o.action {
                    PrivatePrefAction::PersistPendingHost => "persist-applied",
                    PrivatePrefAction::SessionOnly => "session-only",
                    PrivatePrefAction::RejectedEmptyName => "rejected-empty-name",
                };
                format!(
                    "action\t{action}\ngate\t{}\npersists\t{}\napplied\t{applied}\n",
                    host_gate_label(o.gate),
                    o.persists_to_disk as i32
                )
            }
            "psst" => {
                let o = integration.host_psst_page(std::path::Path::new(get(0)), get(1));
                let action = match o.action {
                    PsstPageAction::ExecuteInPagePendingHost => "execute-in-page",
                    PsstPageAction::AlreadyPending => "already-pending",
                    PsstPageAction::MissingScriptsBlocked => "missing-scripts-blocked",
                    PsstPageAction::NoMatchingRules => "no-matching-rules",
                };
                let mut text = format!(
                    "action\t{action}\ngate\t{}\nsteps\t{}\nalready_pending\t{}\nmissing\t{}\n",
                    host_gate_label(o.gate),
                    o.new_steps.len(),
                    o.already_pending,
                    o.missing_script_rules.join(",")
                );
                for step in &o.new_steps {
                    // سكربتا user/policy بترميز طولي صريح
                    // حتى لا يكسر تاب/سطر داخل السكربت
                    // بروتوكول TSV.
                    text.push_str(&format!(
                        "psst_step\t{}\t{}\t{}\t{}\n",
                        step.rule_name.replace(['\t', '\n'], " "),
                        step.version,
                        step.user_script.len(),
                        step.policy_script.len()
                    ));
                    text.push_str(&step.user_script);
                    text.push_str(&step.policy_script);
                    text.push('\n');
                }
                text
            }
            "ack-psst" => {
                let ok = integration.host_ack_psst(get(0), get(1), get(2).parse().unwrap_or(0));
                format!("action\tack\ngate\tPendingHost\nok\t{}\n", ok as i32)
            }
            "counts" => {
                let c = integration.host_pending_counts();
                format!(
                    "action\tcounts\ngate\tPendingHost\ndrm\t{}\nthreat\t{}\nwallet\t{}\nextension\t{}\npsst\t{}\npref_writes\t{}\ncomponent_next_due\t{}\n",
                    c.drm_prompts,
                    c.threat_warnings,
                    c.wallet_requests,
                    c.extension_notices,
                    c.psst_steps,
                    c.persistent_pref_writes,
                    c.component_next_due_unix.unwrap_or(0)
                )
            }
            _ => "action\tunknown-event\ngate\tBlockedByDecision\n".to_string(),
        }
    });
    unsafe { write_out(&text, out, cap) }
}

// ---------- TEAM11: محفظة حية + حدود بوابات ----------
//
// خرج JS مخصص يملكه Rust ويحرره المضيف بـ
// `onyx_link_free(ptr, len)`، وmeta TSV ثابتة
// المفاتيح في بفر المضيف. كلمة مرور فتح المحفظة
// تمر في `onyx_wallet_resolve` وحده ولا تُسجَّل
// ولا تدخل meta أبدًا.

fn wallet_meta(outcome: &crate::host_gates::WalletHostOutcome) -> String {
    format!(
        "action\t{}\ngate\t{}\nreason\t{}\norigin\t{}\nmethod\t{}\npending_id\t{}\nbrowser_id\t{}\n",
        outcome.action,
        outcome.gate.label(),
        outcome.reason,
        outcome.origin,
        outcome.method,
        outcome.pending_id,
        outcome.browser_id
    )
}

/// سكربت حقن مزوّد EIP-1193/6963 لإطار رئيسي
/// بأصل آمن، أو فارغ بسبب صريح في meta.
#[allow(clippy::too_many_arguments)]
#[no_mangle]
pub unsafe extern "C" fn onyx_wallet_provider_js(
    profile_dir: *const c_char,
    url: *const c_char,
    is_main_frame: c_int,
    is_private: c_int,
    len_out: *mut i64,
    meta_out: *mut c_char,
    meta_cap: c_int,
    status_out: *mut c_int,
) -> *mut c_char {
    let dir = unsafe { cstr(profile_dir) };
    let url = unsafe { cstr(url) };
    let outcome = crate::host_gates::wallet_injection(
        std::path::Path::new(&dir),
        &url,
        is_main_frame != 0,
        is_private != 0,
    );
    let meta = format!(
        "gate\t{}\nreason\t{}\norigin\t{}\n",
        outcome.gate.label(),
        outcome.reason,
        outcome.origin
    );
    if unsafe { write_out(&meta, meta_out, meta_cap) } < 0 {
        return std::ptr::null_mut();
    }
    unsafe { alloc_out(&outcome.js, 64 * 1024, len_out, status_out) }
}

/// طلب مزوّد من صفحة (معرّف وطريقة فقط؛ params
/// لا تغادر الصفحة). الخرج JS رد أو فارغ مع
/// `action=prompt` وpending_id لنافذة الموافقة.
#[allow(clippy::too_many_arguments)]
#[no_mangle]
pub unsafe extern "C" fn onyx_wallet_request(
    profile_dir: *const c_char,
    url: *const c_char,
    browser_id: i64,
    page_request_id: i64,
    method: *const c_char,
    is_private: c_int,
    len_out: *mut i64,
    meta_out: *mut c_char,
    meta_cap: c_int,
    status_out: *mut c_int,
) -> *mut c_char {
    let dir = unsafe { cstr(profile_dir) };
    let url = unsafe { cstr(url) };
    let method = unsafe { cstr(method) };
    let path = std::path::Path::new(&dir);
    let address = crate::pages_stage45::unlocked_wallet_address(path);
    let outcome = crate::host_gates::wallet_host_request(
        path,
        &url,
        browser_id,
        page_request_id.max(0) as u64,
        &method,
        is_private != 0,
        address.as_deref(),
        crate::pages_stage45::wallet_exists(path),
    );
    if unsafe { write_out(&wallet_meta(&outcome), meta_out, meta_cap) } < 0 {
        return std::ptr::null_mut();
    }
    unsafe { alloc_out(&outcome.js, 64 * 1024, len_out, status_out) }
}

/// حسم موافقة أصل من نافذة المضيف؛ كلمة مرور
/// اختيارية لفتح محفظة مقفلة قبل الموافقة،
/// تُستعمل هنا ولا تُحفظ ولا تُسجَّل.
#[allow(clippy::too_many_arguments)]
#[no_mangle]
pub unsafe extern "C" fn onyx_wallet_resolve(
    profile_dir: *const c_char,
    pending_id: i64,
    decision: *const c_char,
    password: *const c_char,
    len_out: *mut i64,
    meta_out: *mut c_char,
    meta_cap: c_int,
    status_out: *mut c_int,
) -> *mut c_char {
    let dir = unsafe { cstr(profile_dir) };
    let decision = unsafe { cstr(decision) };
    let mut password = unsafe { cstr(password) };
    let path = std::path::Path::new(&dir);
    let mut address = crate::pages_stage45::unlocked_wallet_address(path);
    if address.is_none() && decision.starts_with("approve") && !password.is_empty() {
        address = crate::pages_stage45::unlock_wallet(path, &password);
    }
    // تصفير نسختنا من كلمة المرور فور الاستعمال.
    password = "0".repeat(password.len());
    std::hint::black_box(&password);
    let outcome = crate::host_gates::wallet_host_resolve(
        path,
        pending_id.max(0) as u64,
        &decision,
        address.as_deref(),
        crate::pages_stage45::wallet_exists(path),
    );
    if unsafe { write_out(&wallet_meta(&outcome), meta_out, meta_cap) } < 0 {
        return std::ptr::null_mut();
    }
    unsafe { alloc_out(&outcome.js, 64 * 1024, len_out, status_out) }
}

// ---------- TEAM12-WALLET: توقيع/RPC/إطار فرعي ----------
//
// نفس بروتوكول TEAM11 (خرج مخصص + meta TSV) مع
// حقول إضافية مرمزة percent حتى لا تكسر TSV:
// frame_id وprompt_summary وrpc_endpoint. الملخص
// ونقطة RPC للمضيف وحده ولا يُسجَّلان عنده أبدًا.

fn wallet_pct_encode(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

fn wallet_sign_meta(outcome: &crate::wallet_signing::WalletSignOutcome) -> String {
    format!(
        "action\t{}\ngate\t{}\nreason\t{}\norigin\t{}\nmethod\t{}\npending_id\t{}\nbrowser_id\t{}\nframe_id\t{}\nprompt_kind\tsign\nprompt_summary\t{}\nrpc_endpoint\t{}\nrpc_id\t{}\n",
        outcome.action,
        outcome.gate.label(),
        outcome.reason,
        outcome.origin,
        outcome.method,
        outcome.pending_id,
        outcome.browser_id,
        wallet_pct_encode(&outcome.frame_id),
        wallet_pct_encode(&outcome.prompt_summary),
        wallet_pct_encode(&outcome.rpc_endpoint),
        outcome.rpc_id
    )
}

/// حقن مزوّد بقاعدة إطار فرعي Brave: نفس الأصل عن
/// الرئيسي الأعلى وحده، ومبهم/خاصة/غير آمن رفض.
#[allow(clippy::too_many_arguments)]
#[no_mangle]
pub unsafe extern "C" fn onyx_wallet_provider_js2(
    profile_dir: *const c_char,
    url: *const c_char,
    is_main_frame: c_int,
    main_frame_url: *const c_char,
    is_private: c_int,
    opaque_origin: c_int,
    len_out: *mut i64,
    meta_out: *mut c_char,
    meta_cap: c_int,
    status_out: *mut c_int,
) -> *mut c_char {
    let dir = unsafe { cstr(profile_dir) };
    let url = unsafe { cstr(url) };
    let main_frame_url = unsafe { cstr(main_frame_url) };
    let outcome = crate::wallet_signing::wallet_injection2(
        std::path::Path::new(&dir),
        &url,
        is_main_frame != 0,
        &main_frame_url,
        is_private != 0,
        opaque_origin != 0,
    );
    let meta = format!(
        "gate\t{}\nreason\t{}\norigin\t{}\n",
        outcome.gate.label(),
        outcome.reason,
        outcome.origin
    );
    if unsafe { write_out(&meta, meta_out, meta_cap) } < 0 {
        return std::ptr::null_mut();
    }
    unsafe { alloc_out(&outcome.js, 64 * 1024, len_out, status_out) }
}

/// طلب مزوّد بقناة native منسوبة للإطار الطالب
/// (params JSON محدودة عند Rust). طرق التوقيع/RPC
/// لسطح TEAM12 وغيرها لمسار TEAM11 كما هو، والرد
/// يُنفَّذ في إطار الطلب نفسه عند المضيف.
#[allow(clippy::too_many_arguments)]
#[no_mangle]
pub unsafe extern "C" fn onyx_wallet_request2(
    profile_dir: *const c_char,
    url: *const c_char,
    browser_id: i64,
    frame_id: *const c_char,
    page_request_id: i64,
    method: *const c_char,
    params_json: *const c_char,
    is_private: c_int,
    tab_active: c_int,
    len_out: *mut i64,
    meta_out: *mut c_char,
    meta_cap: c_int,
    status_out: *mut c_int,
) -> *mut c_char {
    let dir = unsafe { cstr(profile_dir) };
    let url = unsafe { cstr(url) };
    let frame_id = unsafe { cstr(frame_id) };
    let method = unsafe { cstr(method) };
    let params_json = unsafe { cstr(params_json) };
    let path = std::path::Path::new(&dir);
    let page_id = page_request_id.max(0) as u64;
    if crate::wallet_signing::is_signing_or_rpc_method(&method) {
        let outcome = crate::wallet_signing::wallet_sign_request(
            path,
            &url,
            browser_id,
            &frame_id,
            page_id,
            &method,
            &params_json,
            is_private != 0,
            tab_active != 0,
        );
        if unsafe { write_out(&wallet_sign_meta(&outcome), meta_out, meta_cap) } < 0 {
            return std::ptr::null_mut();
        }
        return unsafe { alloc_out(&outcome.payload, 512 * 1024, len_out, status_out) };
    }
    let address = crate::pages_stage45::unlocked_wallet_address(path);
    let outcome = crate::host_gates::wallet_host_request(
        path,
        &url,
        browser_id,
        page_id,
        &method,
        is_private != 0,
        address.as_deref(),
        crate::pages_stage45::wallet_exists(path),
    );
    let meta = format!(
        "{}frame_id\t{}\nprompt_kind\tconnect\nprompt_summary\t\nrpc_endpoint\t\nrpc_id\t0\n",
        wallet_meta(&outcome),
        wallet_pct_encode(&frame_id)
    );
    if unsafe { write_out(&meta, meta_out, meta_cap) } < 0 {
        return std::ptr::null_mut();
    }
    unsafe { alloc_out(&outcome.js, 512 * 1024, len_out, status_out) }
}

/// حسم موافقة توقيع من نافذة المضيف؛ كلمة مرور
/// اختيارية لفتح المحفظة، تُصفَّر هنا ولا تُسجَّل.
#[allow(clippy::too_many_arguments)]
#[no_mangle]
pub unsafe extern "C" fn onyx_wallet_sign_resolve(
    profile_dir: *const c_char,
    pending_id: i64,
    decision: *const c_char,
    password: *const c_char,
    len_out: *mut i64,
    meta_out: *mut c_char,
    meta_cap: c_int,
    status_out: *mut c_int,
) -> *mut c_char {
    let dir = unsafe { cstr(profile_dir) };
    let decision = unsafe { cstr(decision) };
    let mut password = unsafe { cstr(password) };
    let outcome = crate::wallet_signing::wallet_sign_resolve(
        std::path::Path::new(&dir),
        pending_id.max(0) as u64,
        &decision,
        &password,
    );
    password = "x".repeat(password.len());
    std::hint::black_box(&password);
    if unsafe { write_out(&wallet_sign_meta(&outcome), meta_out, meta_cap) } < 0 {
        return std::ptr::null_mut();
    }
    unsafe { alloc_out(&outcome.payload, 512 * 1024, len_out, status_out) }
}

/// نتيجة RPC نفذه المضيف بشبكة Chromium؛ التحقق
/// والخطوة التالية في Rust وحده.
#[allow(clippy::too_many_arguments)]
#[no_mangle]
pub unsafe extern "C" fn onyx_wallet_rpc_result(
    profile_dir: *const c_char,
    rpc_id: i64,
    http_status: i64,
    body: *const c_char,
    truncated: c_int,
    len_out: *mut i64,
    meta_out: *mut c_char,
    meta_cap: c_int,
    status_out: *mut c_int,
) -> *mut c_char {
    let dir = unsafe { cstr(profile_dir) };
    let body = unsafe { cstr(body) };
    let outcome = crate::wallet_signing::wallet_rpc_result(
        std::path::Path::new(&dir),
        rpc_id.max(0) as u64,
        http_status,
        &body,
        truncated != 0,
    );
    if unsafe { write_out(&wallet_sign_meta(&outcome), meta_out, meta_cap) } < 0 {
        return std::ptr::null_mut();
    }
    unsafe { alloc_out(&outcome.payload, 512 * 1024, len_out, status_out) }
}

/// حد بوابة حي واحد ببروتوكول TSV: أحداث
/// `drm(dir,origin,key_system)` و`pdf(dir,url)` و
/// `threat-file(dir,download_dir,url,filename,path)`
/// و`gate-fetch(dir,kind)` و`gate-report(dir)`.
/// الخرج أسطر `key\tvalue` فيها action/gate/
/// reason/defect دائمًا (تقرير الست أسطر gate_line).
#[no_mangle]
pub unsafe extern "C" fn onyx_gate_boundary(
    event: *const c_char,
    fields: *const c_char,
    out: *mut c_char,
    cap: c_int,
) -> c_int {
    let event = unsafe { cstr(event) };
    let fields = unsafe { cstr(fields) };
    let f: Vec<&str> = fields.split('\t').collect();
    let get = |i: usize| f.get(i).copied().unwrap_or("");
    let dir = std::path::Path::new(get(0));
    if event == "gate-report" {
        let text = crate::host_gates::host_gate_report(dir);
        return unsafe { write_out(&text, out, cap) };
    }
    let outcome = match event.as_str() {
        "drm" => crate::host_gates::drm_boundary(dir, get(1), get(2)),
        "pdf" => crate::host_gates::pdf_boundary(dir, get(1)),
        "threat-file" => crate::host_gates::threat_file_boundary(
            dir,
            std::path::Path::new(get(1)),
            get(2),
            get(3),
            std::path::Path::new(get(4)),
        ),
        "gate-fetch" => crate::host_gates::fetch_boundary(dir, get(1)),
        _ => crate::host_gates::BoundaryOutcome {
            action: "unknown-event",
            gate: crate::gates::CapabilityGate::BlockedByDecision,
            reason: "gate-event-unknown",
            defect: "-",
            fields: vec![],
        },
    };
    let mut text = format!(
        "action\t{}\ngate\t{}\nreason\t{}\ndefect\t{}\n",
        outcome.action,
        outcome.gate.label(),
        outcome.reason,
        outcome.defect
    );
    for (key, value) in &outcome.fields {
        // قيمة حقل لا تكسر بروتوكول TSV أبدًا.
        text.push_str(&format!(
            "{key}\t{}\n",
            value.replace(['\t', '\n', '\r'], " ")
        ));
    }
    unsafe { write_out(&text, out, cap) }
}

/// أسلوب حبة تبويب من `visual_parity`/`theme`/
/// `brave_layout` (VIS-01): يكتب bg RGB ثم text RGB
/// في `out_rgb[6]` ويعيد نصف القطر؛ المضيف يرسم
/// الخلفية ممتلئة بهذه القيم لا مرآة ألوان عنده.
#[no_mangle]
pub unsafe extern "C" fn onyx_tab_pill_style(
    active: c_int,
    hovered: c_int,
    out_rgb: *mut u8,
) -> c_int {
    if out_rgb.is_null() {
        return 0;
    }
    let style = crate::visual_parity::tab_pill_style(active != 0, hovered != 0);
    unsafe {
        *out_rgb = style.bg.0;
        *out_rgb.add(1) = style.bg.1;
        *out_rgb.add(2) = style.bg.2;
        *out_rgb.add(3) = style.text.0;
        *out_rgb.add(4) = style.text.1;
        *out_rgb.add(5) = style.text.2;
    }
    style.radius
}

/// أسلوب حبة TEAM12 الكامل للمضيف الحي: يكتب في
/// `out[10]` ‏bg RGB ثم text RGB ثم border RGB
/// (أصفار إن لا حد) ثم علم فاصل غير النشطة، ويعيد
/// نصف القطر. الحد الذهبي الكامل للنشط وحده.
#[no_mangle]
pub unsafe extern "C" fn onyx_tab_pill_style2(
    active: c_int,
    hovered: c_int,
    out: *mut u8,
) -> c_int {
    if out.is_null() {
        return 0;
    }
    let style = crate::visual_parity::tab_pill_style(active != 0, hovered != 0);
    let border = style.border.unwrap_or(crate::theme::Rgb(0, 0, 0));
    let bytes = [
        style.bg.0,
        style.bg.1,
        style.bg.2,
        style.text.0,
        style.text.1,
        style.text.2,
        border.0,
        border.1,
        border.2,
        style.separator_visible as u8,
    ];
    unsafe {
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), out, bytes.len());
    }
    style.radius
}

/// سلوك فتح PDF الثنائي من بروفايل المضيف:
/// 0 فتح داخل المتصفح (افتراضي الأصل)، 1 تنزيل.
/// المضيف يترجمه قبل التنقل إلى تفضيل Chromium
/// `plugins.always_open_pdf_externally`.
#[no_mangle]
pub unsafe extern "C" fn onyx_pdf_open_behavior(profile_dir: *const c_char) -> c_int {
    let dir = unsafe { cstr(profile_dir) };
    match crate::host_gates::pdf_open_behavior(std::path::Path::new(&dir)) {
        crate::gates::PdfOpenBehavior::OpenInBrowser => 0,
        crate::gates::PdfOpenBehavior::Download => 1,
    }
}

// ---------- TEAM14: قرار PDF للمضيف الرئيسي ----------
//
// أكواد ثابتة من `pdf_viewer::PdfHostDecision::code`:
// 0 فتح في العارض، 1 تنزيل، 2 مخطط محظور، 3 ليست
// PDF (مسار عادي)، -1 مدخل فاسد. 2 و-1 فشل مغلق:
// المضيف يلغي التنقل/الفعل ولا يفتح ولا ينزّل صامتًا.

fn pdf_behavior_for(profile_dir: &str) -> crate::pdf_viewer::PdfOpenBehavior {
    match crate::host_gates::pdf_open_behavior(std::path::Path::new(profile_dir)) {
        crate::gates::PdfOpenBehavior::OpenInBrowser => {
            crate::pdf_viewer::PdfOpenBehavior::OpenInBrowser
        }
        crate::gates::PdfOpenBehavior::Download => crate::pdf_viewer::PdfOpenBehavior::Download,
    }
}

/// حسم استجابة PDF عند المضيف الرئيسي بنوع المحتوى
/// و`Content-Disposition` وإعداد البروفايل الثنائي.
/// يُستدعى حيث يعرف المضيف نوع المحتوى فعلًا (استجابة
/// المورد)، لا بتخمين الامتداد.
#[no_mangle]
pub unsafe extern "C" fn onyx_pdf_decide_response(
    profile_dir: *const c_char,
    url: *const c_char,
    content_type: *const c_char,
    content_disposition: *const c_char,
) -> c_int {
    let dir = unsafe { cstr(profile_dir) };
    let url = unsafe { cstr(url) };
    let content_type = unsafe { cstr(content_type) };
    let disposition = unsafe { cstr(content_disposition) };
    crate::pdf_viewer::decide_pdf_response(
        pdf_behavior_for(&dir),
        &url,
        &content_type,
        &disposition,
    )
    .code()
}

/// بوابة فعل عارض: 0 عرض، 1 طباعة، 2 تنزيل الأصل،
/// 3 حفظ نسخة PDF. فعل مجهول = -1 فشل مغلق.
/// `requires_unlicensed_drm != 0` (حماية بلا ترخيص
/// عندنا) = 4 لكل فعل، لا عرض ولا طباعة ولا تنزيل.
#[no_mangle]
pub unsafe extern "C" fn onyx_pdf_decide_action(
    action: c_int,
    url: *const c_char,
    requires_unlicensed_drm: c_int,
) -> c_int {
    use crate::pdf_viewer::PdfViewerAction;
    let action = match action {
        0 => PdfViewerAction::ViewDocument,
        1 => PdfViewerAction::PrintDocument,
        2 => PdfViewerAction::DownloadOriginal,
        3 => PdfViewerAction::SaveAsPdfCopy,
        _ => return -1,
    };
    let url = unsafe { cstr(url) };
    crate::pdf_viewer::decide_pdf_action(action, &url, requires_unlicensed_drm != 0).code()
}

/// بوابة طباعة مستند PDF: 0 مسموح، 5 العارض غير
/// جاهز بعد (طباعة الآن تطبع هيكله لا المستند)،
/// 4 DRM بلا ترخيص، 2 مخطط محظور، -1 فاسد.
#[no_mangle]
pub unsafe extern "C" fn onyx_pdf_print_gate(
    url: *const c_char,
    viewer_ready: c_int,
    requires_unlicensed_drm: c_int,
) -> c_int {
    let url = unsafe { cstr(url) };
    crate::pdf_viewer::decide_pdf_print(&url, viewer_ready != 0, requires_unlicensed_drm != 0)
        .code()
}

/// رابط صفحة بعينها بمعاملات العارض الحالية في
/// الرابط نفسه: طول مكتوب، أو -1 مدخل فاسد/صفحة
/// خارج حد، أو -2 بفر صغير (لا قصّ صامت).
#[no_mangle]
pub unsafe extern "C" fn onyx_pdf_url_for_page(
    url: *const c_char,
    page: c_int,
    out: *mut c_char,
    cap: c_int,
) -> c_int {
    let url = unsafe { cstr(url) };
    if page <= 0 {
        return -1;
    }
    let fragment = url.split_once('#').map(|(_, f)| f).unwrap_or("");
    let params = crate::pdf_viewer::PdfViewerParams::parse_fragment(fragment);
    let Some(nav) = crate::pdf_viewer::PdfPageNav::new(page as u32, 0) else {
        return -1;
    };
    let Some(next) = nav.url_for(&url, &params) else {
        return -1;
    };
    unsafe { write_out(&next, out, cap) }
}

/// عقد مفاتيح إقلاع المضيف (سطر لكل مفتاح
/// `name`/`name=value`): 0 سليم، 1 مفتاح قاتل
/// للعارض، 2 تعطيلات Drive غائبة، -1 مدخل فارغ.
#[no_mangle]
pub unsafe extern "C" fn onyx_pdf_host_switches_ok(switches: *const c_char) -> c_int {
    let text = unsafe { cstr(switches) };
    if text.trim().is_empty() {
        return -1;
    }
    match crate::pdf_viewer::pdf_host_switches_ok(text.lines()) {
        Ok(()) => 0,
        Err("defect-pdf-host-disable-extensions-kills-viewer") => 1,
        Err(_) => 2,
    }
}

/// حالة بحث عارض لكل متصفح (تبويب) عند حد FFI:
/// المضيف يغذّي عدّ `CefFindHandler` هنا ويقرأ
/// الموضع النشط الملتف كما الأصل، بدل مرآة C++.
static PDF_FIND_SESSIONS: Mutex<Option<HashMap<c_int, crate::pdf_viewer::PdfFindState>>> =
    Mutex::new(None);

fn pdf_find_sessions(
) -> std::sync::MutexGuard<'static, Option<HashMap<c_int, crate::pdf_viewer::PdfFindState>>> {
    PDF_FIND_SESSIONS.lock().unwrap_or_else(|e| e.into_inner())
}

/// بدء/استبدال بحث متصفح: 0 مقبول، -1 استعلام
/// فاسد/متجاوز حد أو جلسات ممتلئة (فشل مغلق،
/// لا بحث بنص مقصوص ولا حالة بلا سقف).
#[no_mangle]
pub unsafe extern "C" fn onyx_pdf_find_begin(browser_id: c_int, query: *const c_char) -> c_int {
    let query = unsafe { cstr(query) };
    let Some(state) = crate::pdf_viewer::PdfFindState::checked(&query) else {
        return -1;
    };
    let mut guard = pdf_find_sessions();
    let sessions = guard.get_or_insert_with(HashMap::new);
    if !sessions.contains_key(&browser_id)
        && sessions.len() >= crate::pdf_viewer::MAX_PDF_FIND_SESSIONS
    {
        return -1;
    }
    sessions.insert(browser_id, state);
    0
}

/// نتيجة محرك البحث: يعيد الموضع النشط المضبوط
/// (0 بلا مطابقات)، أو -1 بلا جلسة لهذا المتصفح.
#[no_mangle]
pub extern "C" fn onyx_pdf_find_result(
    browser_id: c_int,
    count: c_int,
    active_ordinal: c_int,
) -> c_int {
    if count < 0 || active_ordinal < 0 {
        return -1;
    }
    let mut guard = pdf_find_sessions();
    let Some(state) = guard.as_mut().and_then(|s| s.get_mut(&browser_id)) else {
        return -1;
    };
    state.on_result(count as u32, active_ordinal as u32);
    state.active_ordinal as c_int
}

/// التالي (`forward != 0`)/السابق مع اللف: الموضع
/// الجديد، 0 بلا مطابقات، -1 بلا جلسة.
#[no_mangle]
pub extern "C" fn onyx_pdf_find_step(browser_id: c_int, forward: c_int) -> c_int {
    let mut guard = pdf_find_sessions();
    let Some(state) = guard.as_mut().and_then(|s| s.get_mut(&browser_id)) else {
        return -1;
    };
    let next = if forward != 0 {
        state.next_match()
    } else {
        state.previous_match()
    };
    next.map(|n| n as c_int).unwrap_or(0)
}

/// إنهاء جلسة بحث متصفح (إغلاق شريط/تبويب).
#[no_mangle]
pub extern "C" fn onyx_pdf_find_close(browser_id: c_int) {
    let mut guard = pdf_find_sessions();
    if let Some(sessions) = guard.as_mut() {
        sessions.remove(&browser_id);
    }
}

/// إذن محدّث مكوّنات CEF لجلب CDM: 1 فقط بموافقة
/// وترخيص Widevine كافٍ (غير قائم اليوم فالنتيجة
/// 0)، و0 يعني تعطيل المحدّث عند إقلاع المضيف حتى
/// لا يُجلب CDM قبل الموافقة والترخيص (TEAM12).
#[no_mangle]
pub unsafe extern "C" fn onyx_drm_component_update_may_run(profile_dir: *const c_char) -> c_int {
    let dir = unsafe { cstr(profile_dir) };
    crate::host_gates::drm_plan_for_profile(std::path::Path::new(&dir), false)
        .component_update_may_run as c_int
}

/// جلسة سحب تبويب بالماوس (VIS-02) عند حد FFI:
/// ضغط/حركة/إفلات/إلغاء بمنطق `DragSession` النقي
/// نفسه؛ المضيف يغذّي إحداثيات ماوس حقيقية ومراكز
/// التبويبات، والإفلات يعيد ترتيبًا جديدًا TSV أو
/// فارغًا لنقرة. جلسة واحدة (ماوس واحد).
static DRAG_SESSION: Mutex<Option<crate::visual_parity::DragSession>> = Mutex::new(None);

#[no_mangle]
pub unsafe extern "C" fn onyx_tab_drag_press(from: c_int, x: c_int) {
    if from < 0 {
        return;
    }
    let mut guard = DRAG_SESSION.lock().unwrap_or_else(|e| e.into_inner());
    *guard = Some(crate::visual_parity::DragSession::press(from as usize, x));
}

/// حركة سحب: `centers_csv` مراكز التبويبات بترتيب
/// العرض. يعيد 1 إن بدأ السحب فعلًا (تجاوز العتبة)
/// وموضع الهبوط في `out_insert`، وإلا 0.
#[no_mangle]
pub unsafe extern "C" fn onyx_tab_drag_move(
    x: c_int,
    centers_csv: *const c_char,
    rtl: c_int,
    out_insert: *mut c_int,
) -> c_int {
    let centers: Vec<i32> = unsafe { cstr(centers_csv) }
        .split(',')
        .filter_map(|v| v.trim().parse().ok())
        .collect();
    let mut guard = DRAG_SESSION.lock().unwrap_or_else(|e| e.into_inner());
    let Some(session) = guard.as_mut() else {
        return 0;
    };
    session.on_move(x, &centers, rtl != 0);
    if !out_insert.is_null() {
        unsafe { *out_insert = session.insert_index as c_int };
    }
    session.dragging as c_int
}

/// إفلات سحب: `order_csv` ترتيب فهارس التبويبات
/// الحالي. خرج TSV بترتيب جديد إن كان سحبًا فعليًا،
/// وفارغ لنقرة (المضيف يفعّل كالمعتاد).
#[no_mangle]
pub unsafe extern "C" fn onyx_tab_drag_release(
    order_csv: *const c_char,
    pinned_count: c_int,
    out: *mut c_char,
    cap: c_int,
) -> c_int {
    let order: Vec<usize> = unsafe { cstr(order_csv) }
        .split(',')
        .filter_map(|v| v.trim().parse().ok())
        .collect();
    let session = {
        let mut guard = DRAG_SESSION.lock().unwrap_or_else(|e| e.into_inner());
        guard.take()
    };
    let text = match session.and_then(|s| s.release(&order, pinned_count.max(0) as usize)) {
        Some(new_order) => new_order
            .iter()
            .map(usize::to_string)
            .collect::<Vec<_>>()
            .join(","),
        None => String::new(),
    };
    unsafe { write_out(&text, out, cap) }
}

#[no_mangle]
pub unsafe extern "C" fn onyx_tab_drag_cancel() {
    let mut guard = DRAG_SESSION.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(session) = guard.take() {
        let _ = session.cancel();
    }
}

/// ملاءمة قائمة/لوحة لارتفاع النافذة (VIS-05):
/// يعيد الارتفاع المعروض ويكتب حاجة التمرير.
#[no_mangle]
pub unsafe extern "C" fn onyx_menu_fit(
    window_height: c_int,
    top_offset: c_int,
    content_height: c_int,
    bottom_margin: c_int,
    out_needs_scroll: *mut c_int,
) -> c_int {
    let (height, scroll) =
        crate::brave_layout::menu_fit(window_height, top_offset, content_height, bottom_margin);
    if !out_needs_scroll.is_null() {
        unsafe { *out_needs_scroll = scroll as c_int };
    }
    height
}

/// موضع قائمة سياق داكنة عند نقطة النقر (TEAM13)
/// بمنطق `visual_parity::menu_anchor`: RTL تنفتح
/// يسارًا وLTR يمينًا، انقلاب فوق النقر عند القاع،
/// وحبس داخل النافذة. يكتب x في `out_x` وy في
/// `out_y` بإحداثيات نافذة المضيف.
#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub unsafe extern "C" fn onyx_menu_anchor(
    window_width: c_int,
    window_height: c_int,
    menu_width: c_int,
    menu_height: c_int,
    click_x: c_int,
    click_y: c_int,
    rtl: c_int,
    out_x: *mut c_int,
    out_y: *mut c_int,
) {
    let (x, y) = crate::visual_parity::menu_anchor(
        window_width,
        window_height,
        menu_width,
        menu_height,
        click_x,
        click_y,
        rtl != 0,
    );
    if !out_x.is_null() {
        unsafe { *out_x = x };
    }
    if !out_y.is_null() {
        unsafe { *out_y = y };
    }
}

/// ارتفاع صف القائمة الداكنة عند ضيق النافذة
/// (TEAM13) بمنطق `visual_parity::menu_row_height`:
/// انكماش معلن حتى يظهر كل أمر، لا قصّ آخر صف.
#[no_mangle]
pub unsafe extern "C" fn onyx_menu_row_height(
    rows: c_int,
    separators: c_int,
    available: c_int,
    chrome: c_int,
) -> c_int {
    crate::visual_parity::menu_row_height(
        rows.max(0) as usize,
        separators.max(0) as usize,
        available,
        chrome,
    )
}

/// عرض شريط العنوان وهامشه بمنطق Brave الحرفي
/// (VIS-10): يعيد العرض ويكتب الهامش لكل جهة.
#[no_mangle]
pub unsafe extern "C" fn onyx_location_bar_layout(
    toolbar_width: c_int,
    available: c_int,
    min_width: c_int,
    out_margin: *mut c_int,
) -> c_int {
    let (width, margin) =
        crate::brave_layout::location_bar_layout(toolbar_width, available, min_width);
    if !out_margin.is_null() {
        unsafe { *out_margin = margin };
    }
    width
}

/// عرض رقاقة مجموعة وقصّ اسمها المعلن (VIS-09).
#[no_mangle]
pub unsafe extern "C" fn onyx_group_chip_layout(
    name_width_px: c_int,
    max_width_px: c_int,
    out_truncated: *mut c_int,
) -> c_int {
    let (width, truncated) = crate::visual_parity::group_chip_layout(name_width_px, max_width_px);
    if !out_truncated.is_null() {
        unsafe { *out_truncated = truncated as c_int };
    }
    width
}

/// حداثة كاش favicon ‏7 أيام (VIS-03/CLOSE-08).
#[no_mangle]
pub unsafe extern "C" fn onyx_favicon_cache_fresh(fetched_unix: i64, now_unix: i64) -> c_int {
    crate::visual_parity::favicon_cache_fresh(fetched_unix, now_unix) as c_int
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn boundary_core_decides_through_engine_boundary() {
        let mut core = BoundaryCore::default();
        let req = EngineRequest {
            tab: EngineTabId(1),
            url: "https://www.google-analytics.com/analytics.js".into(),
            first_party_url: "https://news.example/".into(),
            resource_type: "script".into(),
            is_navigation: false,
            ads_mode: 1,
        };
        assert_eq!(core.decide_request(&req), RequestDecision::Block);
        let nav = EngineRequest {
            is_navigation: true,
            ..req.clone()
        };
        assert_eq!(core.decide_request(&nav), RequestDecision::Continue);
    }

    #[test]
    fn suspend_ffi_flags_block_audible_and_unsaved() {
        // TEAM11: أعلام المضيف 4=صوتي و8=نموذج غير محفوظ
        // تحجب التعليق في مسار العتبة العادي ومسار تجاوز
        // الاختبار معًا، والعادي يمر.
        unsafe {
            // idle ضخم، وضع أقصى، ضغط ذاكرة.
            assert_eq!(onyx_tab_should_suspend(999_999, 0, 2, 1, 0), 1);
            assert_eq!(onyx_tab_should_suspend(999_999, 4, 2, 1, 0), 0);
            assert_eq!(onyx_tab_should_suspend(999_999, 8, 2, 1, 0), 0);
            assert_eq!(onyx_tab_should_suspend(999_999, 12, 2, 1, 0), 0);
            // تجاوز اختبار بعتبة 3ث: نفس الاستثناءات.
            assert_eq!(onyx_tab_should_suspend(999_999, 0, 1, 0, 3), 1);
            assert_eq!(onyx_tab_should_suspend(999_999, 4, 1, 0, 3), 0);
            assert_eq!(onyx_tab_should_suspend(999_999, 8, 1, 0, 3), 0);
        }
    }

    #[test]
    fn team14_pdf_ffi_decisions_fail_closed() {
        use std::ffi::CString;
        let cs = |s: &str| CString::new(s).unwrap();
        unsafe {
            // بروفايل غير موجود = افتراضي الأصل (فتح).
            assert_eq!(
                onyx_pdf_decide_response(
                    cs("/nonexistent-onyx-team14").as_ptr(),
                    cs("https://a.test/x").as_ptr(),
                    cs("application/pdf").as_ptr(),
                    cs("").as_ptr(),
                ),
                0
            );
            assert_eq!(
                onyx_pdf_decide_response(
                    cs("/nonexistent-onyx-team14").as_ptr(),
                    cs("https://a.test/x.pdf").as_ptr(),
                    cs("text/html").as_ptr(),
                    cs("").as_ptr(),
                ),
                3
            );
            assert_eq!(
                onyx_pdf_decide_response(
                    cs("/nonexistent-onyx-team14").as_ptr(),
                    cs("data:application/pdf;base64,AAAA").as_ptr(),
                    cs("application/pdf").as_ptr(),
                    cs("").as_ptr(),
                ),
                2
            );
            assert_eq!(
                onyx_pdf_decide_response(
                    cs("/nonexistent-onyx-team14").as_ptr(),
                    std::ptr::null(),
                    cs("application/pdf").as_ptr(),
                    cs("").as_ptr(),
                ),
                -1
            );
            // DRM بلا ترخيص: كل فعل 4، وفعل مجهول -1.
            for action in 0..=3 {
                assert_eq!(
                    onyx_pdf_decide_action(action, cs("https://a.test/x.pdf").as_ptr(), 1),
                    4
                );
                assert_eq!(
                    onyx_pdf_decide_action(action, cs("https://a.test/x.pdf").as_ptr(), 0),
                    0
                );
            }
            assert_eq!(
                onyx_pdf_decide_action(99, cs("https://a.test/x.pdf").as_ptr(), 0),
                -1
            );
            // رابط صفحة: نجاح، صفحة فاسدة، بفر صغير.
            let mut buf = [0 as c_char; 128];
            let n = onyx_pdf_url_for_page(
                cs("https://a.test/x.pdf#page=1&zoom=150").as_ptr(),
                3,
                buf.as_mut_ptr(),
                buf.len() as c_int,
            );
            assert!(n > 0);
            let got = CStr::from_ptr(buf.as_ptr()).to_str().unwrap();
            assert_eq!(got, "https://a.test/x.pdf#page=3&zoom=150");
            assert_eq!(
                onyx_pdf_url_for_page(
                    cs("https://a.test/x.pdf").as_ptr(),
                    0,
                    buf.as_mut_ptr(),
                    buf.len() as c_int,
                ),
                -1
            );
            assert_eq!(
                onyx_pdf_url_for_page(cs("https://a.test/x.pdf").as_ptr(), 2, buf.as_mut_ptr(), 8,),
                -2
            );
            // عقد مفاتيح المضيف.
            assert_eq!(
                onyx_pdf_host_switches_ok(
                    cs("use-angle=swiftshader\ndisable-features=PdfSaveToDrive,PdfSaveToDriveSurvey")
                        .as_ptr(),
                ),
                0
            );
            assert_eq!(
                onyx_pdf_host_switches_ok(cs("disable-extensions").as_ptr()),
                1
            );
            assert_eq!(onyx_pdf_host_switches_ok(cs("no-first-run").as_ptr()), 2);
            assert_eq!(onyx_pdf_host_switches_ok(std::ptr::null()), -1);
        }
    }

    #[test]
    fn team14_pdf_find_ffi_sessions_wrap_and_close() {
        use std::ffi::CString;
        let id = 140_014;
        unsafe {
            assert_eq!(
                onyx_pdf_find_begin(id, CString::new("onyx").unwrap().as_ptr()),
                0
            );
            assert_eq!(
                onyx_pdf_find_begin(id, CString::new("").unwrap().as_ptr()),
                -1
            );
        }
        assert_eq!(onyx_pdf_find_result(id, 3, 1), 1);
        assert_eq!(onyx_pdf_find_step(id, 1), 2);
        assert_eq!(onyx_pdf_find_step(id, 1), 3);
        assert_eq!(onyx_pdf_find_step(id, 1), 1);
        assert_eq!(onyx_pdf_find_step(id, 0), 3);
        assert_eq!(onyx_pdf_find_result(id, 0, 0), 0);
        assert_eq!(onyx_pdf_find_step(id, 1), 0);
        assert_eq!(onyx_pdf_find_result(id, -1, 0), -1);
        onyx_pdf_find_close(id);
        assert_eq!(onyx_pdf_find_step(id, 1), -1);
    }

    #[test]
    fn cname_uncloak_decides_after_cache_fill_only() {
        // استعلام محقون (UDP loopback محظور في بيئة
        // Muse): cdn.news.example ← tracker.vendor.example،
        // وقاعدة مستخدم تحجب الكنسي وحده. أول قرار
        // يُحجب بالانتظار المحدود لامتلاء الكاش؛ بلا
        // CNAME (مسار المراحل الأقدم) يمر
        // دائمًا، وAllow/مضيف الصفحة نفسه لا يستعلم.
        use std::sync::atomic::{AtomicUsize, Ordering};
        let queries = std::sync::Arc::new(AtomicUsize::new(0));
        let counter = std::sync::Arc::clone(&queries);
        let mut core = BoundaryCore {
            cname_resolver: SystemCnameResolver::with_query_fn(move |host| {
                counter.fetch_add(1, Ordering::Relaxed);
                if host == "cdn.news.example" {
                    Ok(Some((
                        "tracker.vendor.example".to_string(),
                        Duration::from_secs(300),
                    )))
                } else {
                    Ok(None)
                }
            }),
            ..BoundaryCore::default()
        };
        core.set_custom_filters("||tracker.vendor.example^\n");
        let req = EngineRequest {
            tab: EngineTabId(1),
            url: "https://cdn.news.example/pixel.js".into(),
            first_party_url: "https://news.example/".into(),
            resource_type: "script".into(),
            is_navigation: false,
            ads_mode: 1,
        };
        assert_eq!(core.decide_request(&req), RequestDecision::Continue);
        assert_eq!(queries.load(Ordering::Relaxed), 0);
        assert_eq!(core.decide_request_with_cname(&req), RequestDecision::Block);
        assert!(queries.load(Ordering::Relaxed) > 0);
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            if core.decide_request_with_cname(&req) == RequestDecision::Block {
                break;
            }
            assert!(Instant::now() < deadline, "cname cache never filled");
            std::thread::sleep(Duration::from_millis(10));
        }
        // استقرار عدّاد الاستعلامات (قفزة السلسلة الثانية
        // تُخزّن سلبًا) قبل قياس بوابات عدم الاستعلام.
        let settle_deadline = Instant::now() + Duration::from_secs(5);
        loop {
            let seen = queries.load(Ordering::Relaxed);
            std::thread::sleep(Duration::from_millis(150));
            assert_eq!(core.decide_request_with_cname(&req), RequestDecision::Block);
            if queries.load(Ordering::Relaxed) == seen {
                break;
            }
            assert!(Instant::now() < settle_deadline, "queries never settled");
        }
        // Allow يغلبه ولا يستعلم من جديد.
        let before = queries.load(Ordering::Relaxed);
        let allow = EngineRequest {
            ads_mode: 2,
            ..req.clone()
        };
        assert_eq!(
            core.decide_request_with_cname(&allow),
            RequestDecision::Continue
        );
        // مضيف الصفحة نفسه لا يُستعلم.
        let same_host = EngineRequest {
            url: "https://news.example/app.js".into(),
            ..req.clone()
        };
        assert_eq!(
            core.decide_request_with_cname(&same_host),
            RequestDecision::Continue
        );
        assert_eq!(queries.load(Ordering::Relaxed), before);
    }

    #[test]
    fn shields_decide_full_ffi_redirect_rewrite_unknown() {
        use std::ffi::CString;
        let custom = CString::new(
            "||ads.example^$redirect=noop.js\n||news.example^$removeparam=utm_*\n||odd.example^$redirect=no-such-thing.js\n",
        )
        .unwrap();
        let fp = CString::new("https://news.example/article").unwrap();
        let script = CString::new("script").unwrap();
        let document = CString::new("document").unwrap();
        let get = CString::new("GET").unwrap();
        let call = |url: &str, rtype: &CString| {
            let url = CString::new(url).unwrap();
            let mut out = vec![0 as c_char; 8192];
            let mut mime = vec![0 as c_char; 128];
            let mut name = vec![0 as c_char; 256];
            let mut out_len: c_int = -1;
            let code = unsafe {
                onyx_shields_decide_full(
                    url.as_ptr(),
                    fp.as_ptr(),
                    rtype.as_ptr(),
                    1,
                    custom.as_ptr(),
                    get.as_ptr(),
                    0,
                    out.as_mut_ptr(),
                    out.len() as c_int,
                    &mut out_len,
                    mime.as_mut_ptr(),
                    mime.len() as c_int,
                    name.as_mut_ptr(),
                    name.len() as c_int,
                )
            };
            let text = |buf: &[c_char]| {
                let bytes: Vec<u8> = buf
                    .iter()
                    .take_while(|b| **b != 0)
                    .map(|b| *b as u8)
                    .collect();
                String::from_utf8_lossy(&bytes).into_owned()
            };
            (code, out_len, text(&out), text(&mime), text(&name))
        };
        let (code, len, body, mime, name) = call("https://ads.example/x.js", &script);
        assert_eq!(code, 2);
        assert!(len > 0 && body.len() == len as usize, "{len} {body:?}");
        assert_eq!(mime, "application/javascript");
        assert_eq!(name, "noop.js");
        let (code, _, rewritten, _, _) =
            call("https://news.example/a?utm_source=x&id=7", &document);
        assert_eq!(code, 3);
        assert_eq!(rewritten, "https://news.example/a?id=7");
        let (code, _, _, _, name) = call("https://odd.example/x.js", &script);
        assert_eq!(code, 4);
        assert_eq!(name, "no-such-thing.js");
    }

    #[test]
    fn write_out_never_truncates_silently() {
        // S7-15: ما يتسع مع صفر النهاية يمر، وما لا يتسع
        // يرجع -2 دون كتابة جزئية في البفر.
        let mut buf = [b'X' as c_char; 8];
        let n = unsafe { write_out("1234567", buf.as_mut_ptr(), 8) };
        assert_eq!(n, 7);
        assert_eq!(buf[7], 0);
        let mut buf = [b'X' as c_char; 8];
        let n = unsafe { write_out("12345678", buf.as_mut_ptr(), 8) };
        assert_eq!(n, -2);
        assert!(buf.iter().all(|b| *b == b'X' as c_char));
    }

    #[test]
    fn alloc_out_dynamic_and_declared_cap_failure() {
        // TF-05/TF-06: خرج أكبر من 64KiB يمر كاملًا
        // بطوله، وفوق السقف مؤشر فارغ وحالة -2 صريحة
        // لا قصّ صامت، والفارغ الصالح غير الفشل.
        let big = "x".repeat(200_000);
        let (mut len, mut status) = (0i64, 99 as c_int);
        let ptr = unsafe { alloc_out(&big, LINK_NAVIGATION_MAX_BYTES, &mut len, &mut status) };
        assert!(!ptr.is_null());
        assert_eq!((len, status), (200_000, 0));
        let got = unsafe { std::slice::from_raw_parts(ptr as *const u8, len as usize) };
        assert!(got.iter().all(|b| *b == b'x'));
        unsafe { onyx_link_free(ptr, len) };

        let (mut len, mut status) = (7i64, 0 as c_int);
        let ptr = unsafe { alloc_out("123456789", 8, &mut len, &mut status) };
        assert!(ptr.is_null());
        assert_eq!((len, status), (0, -2));

        let (mut len, mut status) = (7i64, 99 as c_int);
        let ptr = unsafe { alloc_out("", 8, &mut len, &mut status) };
        assert!(!ptr.is_null());
        assert_eq!((len, status), (0, 0));
        unsafe { onyx_link_free(ptr, len) };
        unsafe { onyx_link_free(std::ptr::null_mut(), 0) };
    }

    #[test]
    fn link_alloc_ffi_large_filters_and_bare_history() {
        // TF-05 من الطرف للطرف: فلاتر مستخدم تولّد حقنًا
        // فوق بفر 64KiB القديم فيصل كاملًا بآخر محدد.
        let mut custom = String::new();
        for i in 0..4000 {
            custom.push_str(&format!("example.com##.promo-{i:04}\n"));
        }
        let host = std::ffi::CString::new("example.com").unwrap();
        let url = std::ffi::CString::new("https://example.com/").unwrap();
        let site = std::ffi::CString::new("true;1;0;1;2;3;false;0;true").unwrap();
        let custom_c = std::ffi::CString::new(custom).unwrap();
        let (mut len, mut status) = (0i64, 99 as c_int);
        let mut meta = [0 as c_char; 256];
        let ptr = unsafe {
            onyx_link_navigation_alloc(
                host.as_ptr(),
                url.as_ptr(),
                site.as_ptr(),
                1,
                1,
                -1,
                custom_c.as_ptr(),
                &mut len,
                meta.as_mut_ptr(),
                meta.len() as c_int,
                &mut status,
            )
        };
        assert!(!ptr.is_null(), "status={status}");
        assert_eq!(status, 0);
        assert!(len > 65_536, "len={len}");
        let js = String::from_utf8(
            unsafe { std::slice::from_raw_parts(ptr as *const u8, len as usize) }.to_vec(),
        )
        .unwrap();
        assert!(js.contains(".promo-3999"), "last selector missing");
        unsafe { onyx_link_free(ptr, len) };

        // TF-06 من الطرف للطرف: أسطر رابط-وحده كثيرة
        // تتمدد عند التطبيع بأكثر من هامش 1024 القديم
        // وتبقى كلها مع pref للأبد (-1).
        let mut text = String::new();
        for i in 0..500 {
            text.push_str(&format!("https://bare-{i}.test/\n"));
        }
        let text_c = std::ffi::CString::new(text.clone()).unwrap();
        let (mut len, mut pruned, mut status) = (0i64, -1i64, 99 as c_int);
        let ptr = unsafe {
            onyx_link_history_prune_alloc(
                text_c.as_ptr(),
                1_800_000_000,
                -1,
                &mut len,
                &mut pruned,
                &mut status,
            )
        };
        assert!(!ptr.is_null(), "status={status}");
        assert_eq!((pruned, status), (0, 0));
        assert!(
            len as usize > text.len() + 1024,
            "len={len} input={}",
            text.len()
        );
        let out = String::from_utf8(
            unsafe { std::slice::from_raw_parts(ptr as *const u8, len as usize) }.to_vec(),
        )
        .unwrap();
        assert!(out.contains("bare-499.test"));
        assert_eq!(out.lines().count(), 500);
        unsafe { onyx_link_free(ptr, len) };
    }

    #[test]
    fn post_body_private_comes_from_host_not_form() {
        // C6-INT-HOST: private مزوّرة في الجسم (صريحة أو
        // مرمّزة المفتاح) تُحذف، وقيمة المضيف وحدها تبقى.
        assert_eq!(
            body_with_host_private("action=create&private=0&master=x", true),
            "action=create&master=x&private=1"
        );
        assert_eq!(
            body_with_host_private("action=create&%70rivate=0&master=x", true),
            "action=create&master=x&private=1"
        );
        assert_eq!(
            body_with_host_private("action=create&private=1&master=x", false),
            "action=create&master=x"
        );
        // تنكر حالة private يُحذف كذلك، وقيمة المضيف وحدها.
        assert_eq!(
            body_with_host_private("action=create&Private=0&master=x", true),
            "action=create&master=x&private=1"
        );
        assert_eq!(
            body_with_host_private("action=create&PRIVATE=1&master=x", false),
            "action=create&master=x"
        );
    }

    #[test]
    fn post_body_ffi_rejects_bad_and_private_then_creates() {
        // قناة الجسم من الطرف للطرف على مستوى FFI:
        // رفض فارغ/ترميز/حجم، رفض خاصة بعلم المضيف رغم
        // private=0 مزوّرة (بلا ملف خزنة)، ثم إنشاء
        // حقيقي في عادية. السر لا يظهر في سطر الخرج.
        let dir = std::env::temp_dir().join(format!("onyx-c6inthost-ffi-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let page = std::ffi::CString::new("passwords").unwrap();
        let dir_c = std::ffi::CString::new(dir.to_str().unwrap()).unwrap();
        let call = |body: &[u8], is_private: c_int| -> String {
            let mut buf = [0 as c_char; 256];
            let n = unsafe {
                onyx_stage45_action_body(
                    page.as_ptr(),
                    dir_c.as_ptr(),
                    body.as_ptr(),
                    body.len() as c_int,
                    is_private,
                    buf.as_mut_ptr(),
                    buf.len() as c_int,
                )
            };
            assert!(n > 0, "ffi n={n}");
            String::from_utf8(buf[..n as usize].iter().map(|b| *b as u8).collect()).unwrap()
        };
        assert_eq!(call(b"", 0), "POST_BODY_REJECTED_EMPTY");
        assert_eq!(
            call(b"action=create&master=\xff", 0),
            "POST_BODY_REJECTED_ENCODING"
        );
        assert_eq!(
            call(b"action=create&master=a\0b", 0),
            "POST_BODY_REJECTED_ENCODING"
        );
        let big = vec![b'a'; INTERNAL_POST_BODY_MAX + 1];
        assert_eq!(call(&big, 0), "POST_BODY_TOO_LARGE");
        let secret = "action=create&private=0&master=c6inthost-master-1";
        assert_eq!(call(secret.as_bytes(), 1), "PRIVATE_ACTION_REJECTED");
        assert!(!dir.join("passwords.vault").exists());
        let log = call(secret.as_bytes(), 0);
        assert_eq!(log, "VAULT_CREATED");
        assert!(!log.contains("c6inthost-master-1"));
        let sealed = std::fs::read_to_string(dir.join("passwords.vault")).unwrap();
        assert!(!sealed.contains("c6inthost-master-1"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn gpc_effective_ffi_uses_privacy_bridge() {
        // C6-FIX-HOST/REVSEC-07: بلا سياسة (-1) مفتاح
        // المستخدم يحسم (إطفاؤه يعمل)، والسياسة المفروضة
        // 0/1 تحسم فوقه؛ قيمة سياسة غير معروفة = لا سياسة.
        assert_eq!(unsafe { onyx_gpc_effective(1, -1) }, 1);
        assert_eq!(unsafe { onyx_gpc_effective(0, -1) }, 0);
        assert_eq!(unsafe { onyx_gpc_effective(0, 1) }, 1);
        assert_eq!(unsafe { onyx_gpc_effective(1, 0) }, 0);
        assert_eq!(unsafe { onyx_gpc_effective(1, 99) }, 1);
        assert_eq!(unsafe { onyx_gpc_effective(0, 99) }, 0);
    }

    #[test]
    fn stage6_stage7_post_body_ffi_private_and_secrets() {
        // C6-FIX-HOST: قناة جسم مرحلتي 6 و7 من الطرف
        // للطرف على مستوى FFI. خاصة بعلم المضيف رغم
        // private=0 مزوّرة تُرفض بلا أثر، ثم تنفيذ حقيقي
        // في عادية والسر غائب من الخرج ومن الملفات.
        let dir = std::env::temp_dir().join(format!("onyx-c6fixhost-ffi-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let dir_c = std::ffi::CString::new(dir.to_str().unwrap()).unwrap();
        let call = |ffi: unsafe extern "C" fn(
            *const c_char,
            *const c_char,
            *const u8,
            c_int,
            c_int,
            *mut c_char,
            c_int,
        ) -> c_int,
                    page: &str,
                    body: &[u8],
                    is_private: c_int|
         -> String {
            let page_c = std::ffi::CString::new(page).unwrap();
            let mut buf = [0 as c_char; 256];
            let n = unsafe {
                ffi(
                    page_c.as_ptr(),
                    dir_c.as_ptr(),
                    body.as_ptr(),
                    body.len() as c_int,
                    is_private,
                    buf.as_mut_ptr(),
                    buf.len() as c_int,
                )
            };
            assert!(n > 0, "ffi n={n}");
            String::from_utf8(buf[..n as usize].iter().map(|b| *b as u8).collect()).unwrap()
        };
        // مرحلة 6: استيراد كلمات مرور.
        let csv = dir.join("import.csv");
        std::fs::write(
            &csv,
            "name,url,username,password\nA,https://a.example,u,p1\n",
        )
        .unwrap();
        let body6 = format!(
            "action=passwords&confirm=1&private=0&path={}&master=c6fixhost-master-6",
            csv.to_str().unwrap()
        );
        assert_eq!(
            call(onyx_stage6_action_body, "import", body6.as_bytes(), 1),
            "STAGE6_PRIVATE_REJECTED"
        );
        assert!(!dir.join("passwords.vault").exists());
        let log = call(onyx_stage6_action_body, "import", body6.as_bytes(), 0);
        assert_eq!(log, "IMPORT_PASSWORDS 1");
        assert!(!log.contains("c6fixhost-master-6"));
        let sealed = std::fs::read_to_string(dir.join("passwords.vault")).unwrap();
        assert!(!sealed.contains("c6fixhost-master-6"));
        // مرحلة 7: مفتاح المساعد؛ خاصة مزوّرة لا تخفي،
        // والتنفيذ في عادية يكتب المفتاح ولا يعيده.
        let body7 = "action=save-config&private=0&key=c6fixhost-leo-key-7";
        let log = call(onyx_stage7_action_body, "leo", body7.as_bytes(), 0);
        assert_eq!(log, "LEO_CONFIG_SAVED");
        assert!(!log.contains("c6fixhost-leo-key-7"));
        // جسم فاسد/فارغ رفض مغلق في القناتين الجديدتين.
        assert_eq!(
            call(onyx_stage6_action_body, "import", b"", 0),
            "POST_BODY_REJECTED_EMPTY"
        );
        assert_eq!(
            call(
                onyx_stage7_action_body,
                "leo",
                b"action=save-config&key=\xff",
                0
            ),
            "POST_BODY_REJECTED_ENCODING"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn per_site_counter_dedupes_preload_double_count() {
        let mut core = BoundaryCore::default();
        assert_eq!(
            core.note_blocked("news.example", "https://t.example/a.js"),
            1
        );
        // تحميل مسبق + فعلي لنفس الرابط: لا عدّ ثانٍ
        assert_eq!(
            core.note_blocked("news.example", "https://t.example/a.js"),
            -1
        );
        assert_eq!(
            core.note_blocked("news.example", "https://t.example/b.js"),
            2
        );
        assert_eq!(core.site_blocked_count("news.example"), 2);
        assert_eq!(core.site_blocked_count("other.example"), 0);
    }

    #[test]
    fn concurrent_download_names_are_reserved_until_released() {
        // SOAK-01: تنزيلان متزامنان بنفس الاسم المقترح قبل
        // وجود أي ملف على القرص يجب أن يأخذا اسمين مختلفين،
        // والتحرير يعيد الاسم للاستعمال.
        let dir = std::env::temp_dir().join(format!("onyx-soak-dl-names-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let dir_c = std::ffi::CString::new(dir.to_str().unwrap()).unwrap();
        let name_c = std::ffi::CString::new("soak.bin").unwrap();
        let url_c = std::ffi::CString::new("http://127.0.0.1/soak.bin").unwrap();
        let call = || {
            let mut buf = vec![0u8; 256];
            let n = unsafe {
                onyx_safe_download_name(
                    name_c.as_ptr(),
                    url_c.as_ptr(),
                    dir_c.as_ptr(),
                    buf.as_mut_ptr() as *mut c_char,
                    buf.len() as c_int,
                )
            };
            assert!(n > 0);
            String::from_utf8_lossy(&buf[..n as usize]).into_owned()
        };
        let first = call();
        let second = call();
        assert_eq!(first, "soak.bin");
        assert_eq!(second, "soak (1).bin");
        let first_c = std::ffi::CString::new(first.as_str()).unwrap();
        unsafe { onyx_release_download_name(dir_c.as_ptr(), first_c.as_ptr()) };
        assert_eq!(call(), "soak.bin");
        let _ = std::fs::remove_dir_all(&dir);
    }
    #[test]
    fn team9_visual_and_host_event_ffi() {
        // حبة نشط ممتلئة بيضاء/أسود بنصف قطر 16.
        let mut rgb = [0u8; 6];
        let radius = unsafe { onyx_tab_pill_style(1, 0, rgb.as_mut_ptr()) };
        assert_eq!(radius, 8);
        assert_eq!(rgb, [42, 42, 42, 255, 255, 255]);
        // سحب: نقرة لا تنقل، سحب فعلي ينقل.
        unsafe { onyx_tab_drag_press(0, 50) };
        let centers = std::ffi::CString::new("50,150,250,350").unwrap();
        let mut insert = -1;
        let dragging = unsafe { onyx_tab_drag_move(52, centers.as_ptr(), 0, &mut insert) };
        assert_eq!(dragging, 0);
        let order = std::ffi::CString::new("0,1,2,3").unwrap();
        let mut buf = vec![0u8; 256];
        let n = unsafe {
            onyx_tab_drag_release(
                order.as_ptr(),
                0,
                buf.as_mut_ptr() as *mut c_char,
                buf.len() as c_int,
            )
        };
        assert_eq!(n, 0);
        unsafe { onyx_tab_drag_press(0, 50) };
        let dragging = unsafe { onyx_tab_drag_move(210, centers.as_ptr(), 0, &mut insert) };
        assert_eq!(dragging, 1);
        assert_eq!(insert, 2);
        let n = unsafe {
            onyx_tab_drag_release(
                order.as_ptr(),
                0,
                buf.as_mut_ptr() as *mut c_char,
                buf.len() as c_int,
            )
        };
        assert_eq!(&buf[..n as usize], b"1,2,0,3");
        // قائمة/عنوان/رقاقة/favicon من منطق Rust نفسه.
        let mut scroll = 0;
        assert_eq!(unsafe { onyx_menu_fit(800, 80, 900, 8, &mut scroll) }, 712);
        assert_eq!(scroll, 1);
        let mut margin = 0;
        assert_eq!(
            unsafe { onyx_location_bar_layout(1920, 1600, 200, &mut margin) },
            1080
        );
        let mut truncated = 0;
        assert_eq!(
            unsafe { onyx_group_chip_layout(200, 120, &mut truncated) },
            120
        );
        assert_eq!(truncated, 1);
        assert_eq!(unsafe { onyx_favicon_cache_fresh(1_000, 2_000) }, 1);
        // اقتراحات خاصة: لا سجل في التوقيع، بحث/مكتوب فقط.
        let query = std::ffi::CString::new("git").unwrap();
        let tabs = std::ffi::CString::new("").unwrap();
        let mut buf = vec![0u8; 4096];
        let n = unsafe {
            onyx_omnibox_suggestions_private(
                query.as_ptr(),
                tabs.as_ptr(),
                buf.as_mut_ptr() as *mut c_char,
                buf.len() as c_int,
            )
        };
        let text = String::from_utf8_lossy(&buf[..n as usize]).into_owned();
        assert!(!text.contains("history"), "{text}");
        assert!(!text.contains("bookmark"), "{text}");
        // حدث سطح: عدّادات ببوابة صريحة.
        let event = std::ffi::CString::new("counts").unwrap();
        let fields = std::ffi::CString::new("").unwrap();
        let n = unsafe {
            onyx_host_surface_event(
                event.as_ptr(),
                fields.as_ptr(),
                buf.as_mut_ptr() as *mut c_char,
                buf.len() as c_int,
            )
        };
        let text = String::from_utf8_lossy(&buf[..n as usize]).into_owned();
        assert!(text.contains("action\tcounts"), "{text}");
        assert!(text.contains("gate\tPendingHost"), "{text}");
    }
}
