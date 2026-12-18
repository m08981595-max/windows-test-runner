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

use crate::engine::{EngineBoundary, EngineRequest, EngineTabId, RequestDecision};
use crate::omnibox::resolve_input;
use crate::profile::SearchEngine;
use crate::shields_engine::{https_upgrade, strip_cookie_header, FilterEngine, ResourceType};

/// نواة الحدود: محرك فلاتر + عدّادات لكل موقع بلا عدّ مسبق
/// مزدوج (نفس الرابط على نفس الموقع خلال ثانيتين = مرة،
/// إصلاح R-04) + حالة تبويبات مرآة لمعرّفات المضيف.
pub struct BoundaryCore {
    engine: FilterEngine,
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
        if request.is_navigation {
            return RequestDecision::Continue;
        }
        let rtype = match request.resource_type.as_str() {
            "script" => ResourceType::Script,
            "image" => ResourceType::Image,
            "stylesheet" => ResourceType::Stylesheet,
            "xmlhttprequest" => ResourceType::XmlHttpRequest,
            "subdocument" => ResourceType::SubDocument,
            "font" => ResourceType::Font,
            "media" => ResourceType::Media,
            _ => ResourceType::Other,
        };
        let mode = match request.ads_mode {
            0 => AdBlockMode::Aggressive,
            2 => AdBlockMode::Allow,
            _ => AdBlockMode::Standard,
        };
        if self
            .engine
            .should_block(&request.url, &request.first_party_url, rtype, mode)
        {
            RequestDecision::Block
        } else {
            RequestDecision::Continue
        }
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

/// 1 = احجب، 0 = اسمح. `custom_filters` نص قوائم المستخدم.
#[no_mangle]
pub unsafe extern "C" fn onyx_shields_decide(
    url: *const c_char,
    first_party_url: *const c_char,
    resource_type: *const c_char,
    ads_mode: c_int,
    custom_filters: *const c_char,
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
        match core.decide_request(&request) {
            RequestDecision::Block => 1,
            _ => 0,
        }
    })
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
    let suggestions = crate::visual_parity::omnibox_suggestions_with_tabs(
        &query, &history, &bookmarks, &internal, &open_tabs,
    );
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
    crate::pages_stage45::permission_decide(
        std::path::Path::new(&unsafe { cstr(profile_dir) }),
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

#[no_mangle]
pub unsafe extern "C" fn onyx_safe_download_name(
    suggested: *const c_char,
    url: *const c_char,
    download_dir: *const c_char,
    out: *mut c_char,
    cap: c_int,
) -> c_int {
    let dir = unsafe { cstr(download_dir) };
    let existing: Vec<String> = std::fs::read_dir(&dir)
        .map(|rd| {
            rd.flatten()
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    let safe =
        crate::data_stage4::safe_file_name(&unsafe { cstr(suggested) }, &unsafe { cstr(url) });
    let unique = crate::data_stage4::unique_file_name(&safe, &existing);
    unsafe { write_out(&unique, out, cap) }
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

static INTEGRATION: Mutex<Option<crate::integration::Integration>> = Mutex::new(None);
fn with_integration<R>(f: impl FnOnce(&mut crate::integration::Integration) -> R) -> R {
    let mut guard = INTEGRATION.lock().unwrap_or_else(|e| e.into_inner());
    let integration = guard.get_or_insert_with(crate::integration::Integration::new);
    f(integration)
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
    let meta_n = unsafe { write_out(&meta, meta_out, meta_cap) };
    if meta_n < 0 {
        return meta_n;
    }
    unsafe { write_out(&outcome.injection_js, out, cap) }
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

/// صفوف خدماتنا الست عشرة TSV ببواباتها الصريحة مهيأة
/// من وجهتي بروفايل المستخدم (ترجمة/مساعد في
/// `stage7.txt`)؛ وجهة Brave مرفوضة فبوابتها
/// NeedsOwnService لا نجاح كاذب. يستدعيه المضيفان عند
/// الإقلاع لملخص بوابات معلن، وصفحة onyx://services
/// تعرض الصفوف نفسها للمستخدم.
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
}
