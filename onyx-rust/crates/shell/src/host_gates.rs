//! TEAM11-HOST-GATES — توصيل بوابات TEAM10 بالمضيف
//! الحي (stage7/CEF) وإغلاق ما يمكن محليًا من حدودها.
//!
//! المحفظة: حقن EIP-1193/EIP-6963 فعلي في الإطار
//! الرئيسي لأصل آمن وحده، بهوية ONYX RUST Wallet،
//! وموافقة أصل صريحة من نافذة المضيف قبل كشف أي
//! حساب. حد ثقة القناة معلن: إشارة الطلب تصل عبر
//! console بمعرّف وطريقة فقط، وصفحة خبيثة تستطيع
//! تزوير الإشارة لنفسها — لذلك الأصل يُؤخذ من إطار
//! المتصفح عند المضيف لا من نص الرسالة، وparams لا
//! تغادر الصفحة أصلًا، ولا توقيع/معاملة يُنفَّذ بناءً
//! عليها. ما يُنفَّذ محليًا بلا RPC: هوية السلسلة،
//! حسابات أصل موافق عليه ومحفظة مفتوحة، أذونات
//! الاتصال وإلغاؤها. التوقيع والإرسال وRPC القراءة
//! بوابات صريحة (4200) حتى سطح توقيع بموافقة على
//! params موثوقة وخدمة RPC مقابلنا — لا مفاتيح
//! Brave ولا وجهاتها (SPEC بنود 25/32/33).
//!
//! بقية الحدود: DRM فحص CDM محلي موصول بحدث EME
//! الحي بلا تسجيل مدّعى (لا API تسجيل Widevine في
//! رؤوس CEF الحالية، ومحدّث مكوّنات Chromium وجهته
//! Google فلا يُستعمل)؛ PDF محلي يُرسم فعلًا
//! بالمحرّك النظامي المعزول ويُكتب BMP معاينة،
//! والبعيد بوابة بلا جلب مخترع؛ تهديد: قائمة محلية
//! من البروفايل تحكم تنزيلًا مكتملًا بمحتواه
//! (حجر عند الحجب، لا حذف)؛ جلب قوائم/PSST/مكوّن
//! من مرآة مجلد محلية مضبوطة في البروفايل عبر خط
//! TEAM10 كاملًا، وبلا مرآة/وجهة مقابلنا بوابة
//! خدمة صريحة. لا نشر خدمة ولا جهاز ولا تثبيت.
//!
//! TEAM12: DRM لأصل آمن وحده (EME سياق آمن)،
//! قراءات PDF/تهديد/قائمة/بروفايل محدودة الحجم
//! وملف عادي وبصمة متدفقة وحجر بلا دهس ملف قائم،
//! وجلب من نقل HTTP loopback حقيقي عند ضبط وجهة
//! loopback بلا مرآة — HTTPS/خدمة سحابية ما زالا
//! بوابة صريحة، لا ادعاء DRM مشغّل ولا PDF مضمّن.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use crate::gates::{
    classify_wallet_method, drm_cdm_plan, key_system_gate, probe_cdm, secure_origin,
    validate_wallet_request, wallet_error_js, wallet_response_js, CapabilityGate, CdmPlatform,
    CdmProbe, DrmCdmOutcome, DrmCdmPlan, GateSettings, LocalThreatAction, LocalThreatList,
    PdfOpenBehavior, PdfRasterOutcome, UpdateKind, UpdateOutcome, WalletMethodClass,
    WidevineLicenseState,
};
use crate::stage6_core::write_atomic_bytes;
use crate::wallet_stage5::sha256_hex;

/// سلسلة افتراضية قبل أي تبديل مضبوط من المستخدم
/// (Ethereum mainnet كما Brave)؛ المختارة الفعلية
/// من `selected_chain_id_local`.
pub const WALLET_CHAIN_ID_HEX: &str = "0x1";
/// uuid إعلان EIP-6963 ثابت لهوية المزوّد (مشتق
/// بصمة اسم ثابتة، لا سر ولا معرّف مستخدم).
pub const WALLET_ANNOUNCE_UUID: &str = "6f6e7978-7275-7374-7761-6c6c65742d31";
const APPROVALS_FILE: &str = "wallet-origins.txt";
const MAX_APPROVALS: usize = 256;
const MAX_PENDING: usize = 16;
const PENDING_TTL_SECS: i64 = 180;

fn now_unix() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// نص `profile.txt` بقراءة محدودة (TEAM12):
/// ملف عملاق/غير عادي = لا نص، فإعدادات افتراضية
/// فشلًا مغلقًا (لا موافقة DRM مخترعة) ولا وجهة.
fn profile_text(profile_dir: &Path) -> Option<String> {
    let bytes =
        crate::gates::read_regular_file_bounded(&profile_dir.join("profile.txt"), 1024 * 1024)?;
    String::from_utf8(bytes).ok()
}

/// إعدادات البوابات من `profile.txt` البروفايل نفسه
/// الذي يقرأه المضيف؛ غياب الملف = افتراضات الأصل.
pub fn gate_settings(profile_dir: &Path) -> GateSettings {
    let text = profile_text(profile_dir).unwrap_or_default();
    GateSettings::parse_profile(&text)
}

/// خطة DRM الحالية لبروفايل: ترخيص Widevine الرسمي
/// غير قائم عندنا اليوم (`NotLicensed` هو الواقع، لا
/// إعداد مستخدم يصنعه)، فالخطة تمنع جلب CDM وتشغيله
/// معًا حتى يقوم الترخيص واعتماد VMP حيث يلزم
/// (TEAM12-DRM-THREAT). المضيف يقرأ
/// `component_update_may_run` وحده إذنًا لمحدّث
/// مكوّنات CEF؛ `false` يعني تعطيله عند الإقلاع حتى
/// لا يجلب CEF ‏CDM قبل موافقة وترخيص كافٍ.
pub fn drm_plan_for_profile(profile_dir: &Path, is_tor_profile: bool) -> DrmCdmOutcome {
    let settings = gate_settings(profile_dir);
    let probe = probe_cdm(profile_dir, CdmPlatform::current());
    drm_cdm_plan(
        &settings,
        is_tor_profile,
        CdmPlatform::current(),
        WidevineLicenseState::NotLicensed,
        &probe,
    )
}

/// سلوك فتح PDF الثنائي من إعداد البروفايل نفسه
/// (افتراضي الأصل: فتح داخل المتصفح).
pub fn pdf_open_behavior(profile_dir: &Path) -> PdfOpenBehavior {
    gate_settings(profile_dir).pdf_open_behavior
}

fn profile_value(profile_dir: &Path, key: &str) -> Option<String> {
    // آخر قيمة تفوز كما قراءة wallet_signing، حتى لا
    // يرى سطحان قيمة مختلفة لمفتاح مكرر (TEAM13).
    let text = profile_text(profile_dir)?;
    let mut value = None;
    for line in text.lines() {
        if let Some((k, v)) = line.split_once('=') {
            if k.trim() == key && !v.trim().is_empty() {
                value = Some(v.trim().to_string());
            }
        }
    }
    value
}

/// سلسلة مختارة من البروفايل (افتراض 1 كما Brave)؛
/// مسار console/connect كان يثبّت 0x1 حتى بعد تبديل
/// سلسلة بموافقة نافذة (TEAM13).
fn selected_chain_id_local(profile_dir: &Path) -> u64 {
    profile_value(profile_dir, "onyx.wallet.chain_id")
        .and_then(|value| value.parse::<u64>().ok())
        .filter(|chain| *chain > 0)
        .unwrap_or(1)
}

/// أصل رابط (`scheme://authority`) إن كان أصلًا
/// آمنًا صارمًا بمقياس `gates::secure_origin`؛
/// مسار/استعلام الرابط لا يدخلان الأصل ولا السجل.
pub fn origin_of_url(url: &str) -> Option<String> {
    let (scheme, rest) = url.split_once("://")?;
    let authority = rest.split(['/', '?', '#']).next()?;
    let scheme = scheme.to_ascii_lowercase();
    let raw = format!("{scheme}://{authority}");
    if !secure_origin(&raw) {
        return None;
    }
    // TEAM13: تطبيع أصل كما المتصفح (مضيف صغير
    // الحروف، نقطة أخيرة وIPv6 مطبّعة بـhost_of_url،
    // منفذ افتراضي محذوف) حتى لا تنكسر موافقة أصل
    // أو مطابقة إطار فرعي باختلاف شكلي وحده
    // (EXAMPLE.com:443 مقابل example.com).
    let host = crate::gates::host_of_url(&raw)?;
    let port = if let Some(inner) = authority.strip_prefix('[') {
        inner
            .split_once(']')
            .and_then(|(_, tail)| tail.strip_prefix(':'))
    } else {
        authority.rsplit_once(':').map(|(_, port)| port)
    };
    let default_port: u16 = if scheme == "https" { 443 } else { 80 };
    let port = port.and_then(|port| port.parse::<u16>().ok());
    let host_part = if host.contains(':') {
        format!("[{host}]")
    } else {
        host
    };
    Some(match port {
        Some(port) if port != default_port => {
            format!("{scheme}://{host_part}:{port}")
        }
        _ => format!("{scheme}://{host_part}"),
    })
}

// ---------- حقن المزوّد عند المضيف ----------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WalletInjection {
    /// سكربت الحقن؛ فارغ عند أي رفض (لا حقن جزئي).
    pub js: String,
    pub gate: CapabilityGate,
    pub reason: &'static str,
    pub origin: String,
}

/// قرار حقن حي: إطار رئيسي وحده (إطار فرعي عبر
/// الأصل لا تُنسب طلباته لأصل الرئيسي خطأً)، لا
/// خاصة (محفظة لا تُحقن في تصفح خاص)، إعدادات
/// المزوّد محترمة، وأصل آمن وحده.
pub fn wallet_injection(
    profile_dir: &Path,
    url: &str,
    is_main_frame: bool,
    is_private: bool,
) -> WalletInjection {
    let rejected = |reason: &'static str| WalletInjection {
        js: String::new(),
        gate: CapabilityGate::BlockedByDecision,
        reason,
        origin: String::new(),
    };
    if is_private {
        return rejected("wallet-private-not-injected");
    }
    if !is_main_frame {
        return rejected("wallet-subframe-not-injected");
    }
    let Some(origin) = origin_of_url(url) else {
        return rejected("wallet-origin-not-secure");
    };
    let settings = gate_settings(profile_dir);
    let chain_hex = format!("0x{:x}", selected_chain_id_local(profile_dir));
    let Some(plan) = settings.wallet_plan(&origin, &chain_hex, WALLET_ANNOUNCE_UUID) else {
        return WalletInjection {
            origin,
            ..rejected("wallet-provider-disabled-by-setting")
        };
    };
    WalletInjection {
        js: plan.injection_js,
        gate: CapabilityGate::ReadyLocal,
        reason: "eip1193-6963-injected-by-host",
        origin,
    }
}

// ---------- موافقات الأصل ----------

/// موافقات جلسة (مرة واحدة/خاصة): ذاكرة فقط،
/// مفتاحها مجلد البروفايل + الأصل فلا ترث خاصةٌ
/// موافقةَ عادية ولا العكس.
static SESSION_APPROVALS: Mutex<BTreeSet<(String, String)>> = Mutex::new(BTreeSet::new());

fn load_approved_origins(profile_dir: &Path) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let Some(bytes) =
        crate::gates::read_regular_file_bounded(&profile_dir.join(APPROVALS_FILE), 256 * 1024)
    else {
        return out;
    };
    let Ok(text) = String::from_utf8(bytes) else {
        return out;
    };
    for line in text.lines() {
        // صيغة الملف الأصلية: أصل<TAB>وقت الموافقة؛
        // سطر بلا وقت مقبول أيضًا. تحليل صارم: ما ليس
        // أصلًا آمنًا مسلسلًا يُتجاهل وحده.
        let origin = line.split('\t').next().unwrap_or("").trim();
        if secure_origin(origin) && out.len() < MAX_APPROVALS {
            out.insert(origin.to_string());
        }
    }
    out
}

fn save_approved_origins(profile_dir: &Path, origins: &BTreeSet<String>) -> bool {
    let mut text = String::new();
    for origin in origins.iter().take(MAX_APPROVALS) {
        text.push_str(origin);
        text.push('\t');
        text.push_str(&now_unix().to_string());
        text.push('\n');
    }
    write_atomic_bytes(&profile_dir.join(APPROVALS_FILE), text.as_bytes()).is_ok()
}

fn session_key(profile_dir: &Path, origin: &str) -> (String, String) {
    (
        profile_dir.to_string_lossy().into_owned(),
        origin.to_string(),
    )
}

/// هل الأصل موافق عليه؟ خاصة: جلسة فقط ولا تقرأ
/// ملف العادية أبدًا. عادية: ملف متذكّر أو جلسة.
pub fn origin_approved(profile_dir: &Path, origin: &str, is_private: bool) -> bool {
    if SESSION_APPROVALS
        .lock()
        .map(|set| set.contains(&session_key(profile_dir, origin)))
        .unwrap_or(false)
    {
        return true;
    }
    !is_private && load_approved_origins(profile_dir).contains(origin)
}

/// غلاف TEAM12 لتوقيع المحفظة: نفس قرار الموافقة
/// الحي، لا نسخة ثانية تنحرف عنه.
pub fn wallet_origin_approved(profile_dir: &Path, origin: &str, is_private: bool) -> bool {
    origin_approved(profile_dir, origin, is_private)
}

fn record_approval(profile_dir: &Path, origin: &str, remember: bool, is_private: bool) {
    if remember && !is_private {
        let mut origins = load_approved_origins(profile_dir);
        if origins.len() < MAX_APPROVALS || origins.contains(origin) {
            origins.insert(origin.to_string());
            if save_approved_origins(profile_dir, &origins) {
                return;
            }
        }
        // فشل الحفظ/السقف: جلسة فقط، لا ادعاء تذكّر.
    }
    if let Ok(mut set) = SESSION_APPROVALS.lock() {
        set.insert(session_key(profile_dir, origin));
    }
}

fn revoke_approval(profile_dir: &Path, origin: &str, is_private: bool) {
    if let Ok(mut set) = SESSION_APPROVALS.lock() {
        set.remove(&session_key(profile_dir, origin));
    }
    if !is_private {
        let mut origins = load_approved_origins(profile_dir);
        if origins.remove(origin) {
            let _ = save_approved_origins(profile_dir, &origins);
        }
    }
}

// ---------- طلبات المزوّد المعلّقة ----------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WalletHostOutcome {
    /// `respond` (js رد) أو `prompt` (نافذة موافقة).
    pub action: &'static str,
    pub gate: CapabilityGate,
    pub reason: &'static str,
    pub origin: String,
    pub method: String,
    pub pending_id: u64,
    pub browser_id: i64,
    pub js: String,
}

struct PendingApproval {
    id: u64,
    profile_dir: String,
    origin: String,
    browser_id: i64,
    page_request_ids: Vec<u64>,
    method: String,
    is_private: bool,
    created_unix: i64,
}

struct PendingState {
    next_id: u64,
    pending: Vec<PendingApproval>,
}

static PENDING: Mutex<PendingState> = Mutex::new(PendingState {
    next_id: 1,
    pending: Vec::new(),
});

#[allow(clippy::too_many_arguments)]
fn wallet_outcome(
    action: &'static str,
    reason: &'static str,
    origin: String,
    method: &str,
    browser_id: i64,
    pending_id: u64,
    js: String,
) -> WalletHostOutcome {
    WalletHostOutcome {
        action,
        gate: if action == "prompt" {
            CapabilityGate::PendingHost
        } else {
            CapabilityGate::ReadyLocal
        },
        reason,
        origin,
        method: method.to_string(),
        pending_id,
        browser_id,
        js,
    }
}

fn accounts_json(address: Option<&str>) -> String {
    match address {
        Some(addr) => format!("[\"{addr}\"]"),
        None => "[]".to_string(),
    }
}

fn emit_accounts_js(address: Option<&str>) -> String {
    format!(
        "window.__onyxWalletEmit&&window.__onyxWalletEmit('accountsChanged',{});",
        accounts_json(address)
    )
}

/// طلب مزوّد حي (قناة console: معرّف وطريقة فقط،
/// params لا تغادر الصفحة). ما يُنفَّذ محليًا بلا
/// RPC: سلسلة/حسابات موافق عليها/إلغاء؛ التوقيع
/// والمعاملة وقراءة الشبكة رفض صريح 4200 هنا
/// (سطح التوقيع الموثوق في `wallet_signing`).
#[allow(clippy::too_many_arguments)]
pub fn wallet_host_request(
    profile_dir: &Path,
    url: &str,
    browser_id: i64,
    page_request_id: u64,
    method: &str,
    is_private: bool,
    unlocked_address: Option<&str>,
    wallet_exists: bool,
) -> WalletHostOutcome {
    let respond_error = |origin: String, code: i32, reason: &'static str| {
        wallet_outcome(
            "respond",
            reason,
            origin,
            method,
            browser_id,
            0,
            wallet_error_js(page_request_id, code, reason),
        )
    };
    if is_private {
        return respond_error(String::new(), 4100, "wallet-private-window");
    }
    let Some(origin) = origin_of_url(url) else {
        return respond_error(String::new(), 4100, "wallet-origin-not-secure");
    };
    let verdict = validate_wallet_request(&origin, method, None);
    match verdict.class {
        WalletMethodClass::Forbidden => {
            return respond_error(origin, 4200, "wallet-method-forbidden");
        }
        WalletMethodClass::Unknown => {
            return respond_error(origin, -32601, "wallet-method-unknown");
        }
        _ => {}
    }
    let approved = origin_approved(profile_dir, &origin, false);
    let respond = |reason: &'static str, result_json: &str| {
        wallet_outcome(
            "respond",
            reason,
            origin.clone(),
            method,
            browser_id,
            0,
            wallet_response_js(page_request_id, result_json).unwrap_or_default(),
        )
    };
    match method {
        "eth_chainId" => respond(
            "wallet-chain-id-local",
            &format!("\"0x{:x}\"", selected_chain_id_local(profile_dir)),
        ),
        "net_version" => respond(
            "wallet-network-version-local",
            &format!("\"{}\"", selected_chain_id_local(profile_dir)),
        ),
        "web3_clientVersion" => {
            respond("wallet-client-version-local", "\"ONYX RUST Wallet/0.1.0\"")
        }
        "wallet_getCapabilities" => respond("wallet-capabilities-local", "{}"),
        "eth_accounts" => {
            let address = if approved { unlocked_address } else { None };
            respond("wallet-accounts", &accounts_json(address))
        }
        "wallet_getPermissions" => {
            let result = if approved {
                "[{\"parentCapability\":\"eth_accounts\"}]"
            } else {
                "[]"
            };
            respond("wallet-permissions", result)
        }
        "wallet_revokePermissions" => {
            revoke_approval(profile_dir, &origin, false);
            let mut out = respond("wallet-permissions-revoked", "null");
            out.js = format!("{}{}", emit_accounts_js(None), out.js);
            out
        }
        "eth_requestAccounts" | "wallet_requestPermissions" => {
            if approved {
                if let Some(address) = unlocked_address {
                    return respond("wallet-accounts", &accounts_json(Some(address)));
                }
            }
            // تعليق للموافقة: تكرار الطلب نفسه يلتحق
            // بالمعلّق القائم، والسقف/المهلة فشل مغلق.
            let now = now_unix();
            let Ok(mut state) = PENDING.lock() else {
                return respond_error(origin, 4100, "wallet-pending-unavailable");
            };
            state
                .pending
                .retain(|p| now - p.created_unix <= PENDING_TTL_SECS);
            let dir_key = profile_dir.to_string_lossy().into_owned();
            if let Some(existing) = state.pending.iter_mut().find(|p| {
                p.profile_dir == dir_key
                    && p.origin == origin
                    && p.browser_id == browser_id
                    && !p.is_private
            }) {
                if !existing.page_request_ids.contains(&page_request_id) {
                    existing.page_request_ids.push(page_request_id);
                }
                let id = existing.id;
                return wallet_outcome(
                    "prompt",
                    "wallet-origin-approval-required",
                    origin,
                    method,
                    browser_id,
                    id,
                    String::new(),
                );
            }
            if state.pending.len() >= MAX_PENDING {
                return respond_error(origin, -32002, "wallet-approval-pending-limit");
            }
            let id = state.next_id;
            state.next_id += 1;
            state.pending.push(PendingApproval {
                id,
                profile_dir: dir_key,
                origin: origin.clone(),
                browser_id,
                page_request_ids: vec![page_request_id],
                method: method.to_string(),
                is_private,
                created_unix: now,
            });
            wallet_outcome(
                "prompt",
                "wallet-origin-approval-required",
                origin,
                method,
                browser_id,
                id,
                String::new(),
            )
        }
        _ => {
            // قراءة شبكية/توقيع/معاملة/تبديل سلسلة:
            // لا تنفيذ على قناة params غير موثوقة.
            let _ = wallet_exists;
            let _ = classify_wallet_method(method);
            respond_error(origin, 4200, "wallet-method-unsupported-surface")
        }
    }
}

/// حسم نافذة موافقة الأصل: رفض/إغلاق 4001 لكل
/// طلب ملتحق، وموافقة بلا محفظة مفتوحة 4100 بلا
/// تسجيل أصل، وموافقة مفتوحة تكشف الحساب وتُعلم
/// `accountsChanged`/`connect`.
pub fn wallet_host_resolve(
    profile_dir: &Path,
    pending_id: u64,
    decision: &str,
    unlocked_address: Option<&str>,
    wallet_exists: bool,
) -> WalletHostOutcome {
    let pending = PENDING.lock().ok().and_then(|mut state| {
        let now = now_unix();
        state
            .pending
            .retain(|p| now - p.created_unix <= PENDING_TTL_SECS);
        let pos = state.pending.iter().position(|p| p.id == pending_id)?;
        Some(state.pending.remove(pos))
    });
    let Some(pending) = pending else {
        return wallet_outcome(
            "respond",
            "wallet-pending-not-found",
            String::new(),
            "",
            0,
            0,
            String::new(),
        );
    };
    // حسم من بروفايل غير بروفايل الطلب لا يمسّ المعلّق.
    if pending.profile_dir != profile_dir.to_string_lossy() {
        return wallet_outcome(
            "respond",
            "wallet-pending-profile-mismatch",
            String::new(),
            &pending.method,
            pending.browser_id,
            0,
            String::new(),
        );
    }
    let dir = Path::new(&pending.profile_dir);
    if decision != "approve" && decision != "approve-remember" {
        let js = pending
            .page_request_ids
            .iter()
            .map(|id| wallet_error_js(*id, 4001, "wallet-user-rejected"))
            .collect::<Vec<_>>()
            .join("");
        return wallet_outcome(
            "respond",
            "wallet-user-rejected",
            pending.origin,
            &pending.method,
            pending.browser_id,
            0,
            js,
        );
    }
    let Some(address) = unlocked_address else {
        let js = pending
            .page_request_ids
            .iter()
            .map(|id| wallet_error_js(*id, 4100, "wallet-locked"))
            .collect::<Vec<_>>()
            .join("");
        return wallet_outcome(
            "respond",
            "wallet-locked",
            pending.origin,
            &pending.method,
            pending.browser_id,
            0,
            js,
        );
    };
    if !wallet_exists {
        let js = pending
            .page_request_ids
            .iter()
            .map(|id| wallet_error_js(*id, 4100, "wallet-not-created"))
            .collect::<Vec<_>>()
            .join("");
        return wallet_outcome(
            "respond",
            "wallet-not-created",
            pending.origin,
            &pending.method,
            pending.browser_id,
            0,
            js,
        );
    }
    let remember = decision == "approve-remember";
    record_approval(dir, &pending.origin, remember, pending.is_private);
    let mut js = emit_accounts_js(Some(address));
    js.push_str(&format!(
        "window.__onyxWalletEmit&&window.__onyxWalletEmit('connect',{{chainId:'0x{:x}'}});",
        selected_chain_id_local(dir)
    ));
    for id in &pending.page_request_ids {
        if let Some(response) = wallet_response_js(*id, &accounts_json(Some(address))) {
            js.push_str(&response);
        }
    }
    wallet_outcome(
        "respond",
        if remember {
            "wallet-origin-approved-remembered"
        } else {
            "wallet-origin-approved-once"
        },
        pending.origin,
        &pending.method,
        pending.browser_id,
        0,
        js,
    )
}

// ---------- حدود DRM / PDF / تهديد / جلب الحية ----------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoundaryOutcome {
    pub action: &'static str,
    pub gate: CapabilityGate,
    pub reason: &'static str,
    /// عيب مطابقة باقٍ صريح (بند 33) أو `-`.
    pub defect: &'static str,
    /// حقول إضافية ثابتة المفاتيح لعرض/سجل المضيف.
    pub fields: Vec<(&'static str, String)>,
}

fn boundary(
    action: &'static str,
    gate: CapabilityGate,
    reason: &'static str,
    defect: &'static str,
    fields: Vec<(&'static str, String)>,
) -> BoundaryOutcome {
    BoundaryOutcome {
        action,
        gate,
        reason,
        defect,
        fields,
    }
}

/// حد DRM الحي: نظام مفاتيح غير Widevine رفض،
/// وWidevine بخطة TEAM12 الكاملة (موافقة/ترخيص/
/// VMP/منصة/فحص CDM). بلا ترخيص رسمي قائم لا
/// جلب ولا تشغيل ولا إذن محدّث مكوّنات، ولو وُجد
/// مكوّن على القرص.
pub fn drm_boundary(profile_dir: &Path, origin: &str, key_system: &str) -> BoundaryOutcome {
    // أصل غير آمن لا يُصدى خامًا في الحقول/السجل.
    let safe_origin = if secure_origin(origin) {
        origin.to_string()
    } else {
        String::new()
    };
    if key_system_gate(key_system) == CapabilityGate::BlockedByDecision {
        return boundary(
            "blocked",
            CapabilityGate::BlockedByDecision,
            "drm-key-system-unsupported",
            "defect-drm-key-system-unsupported",
            vec![("origin", safe_origin)],
        );
    }
    // EME سياق آمن وحده (TEAM12): http بعيد/أصل
    // فارغ/فاسد لا prompt ولا تشغيل معلّق، حتى لو
    // وُجد CDM وموافقة عامة في البروفايل.
    if !secure_origin(origin) {
        return boundary(
            "blocked",
            CapabilityGate::BlockedByDecision,
            "drm-origin-not-secure",
            "defect-cdm-fetch-license-service-missing",
            vec![("origin", safe_origin)],
        );
    }
    let settings = gate_settings(profile_dir);
    let probe = probe_cdm(profile_dir, CdmPlatform::current());
    let (cdm_state, version) = match &probe {
        CdmProbe::PresentUnverified { version, .. } => ("present-unverified", version.clone()),
        CdmProbe::Absent { .. } => ("absent", String::new()),
        CdmProbe::Invalid { reason, .. } => (*reason, String::new()),
    };
    let plan = drm_cdm_plan(
        &settings,
        false,
        CdmPlatform::current(),
        WidevineLicenseState::NotLicensed,
        &probe,
    );
    let plan_name = match plan.plan {
        DrmCdmPlan::BlockedTorProfile => "blocked-tor-profile",
        DrmCdmPlan::BlockedUnsupportedPlatform => "blocked-unsupported-platform",
        DrmCdmPlan::ShowOptInPrompt => "show-opt-in-prompt",
        DrmCdmPlan::BlockedDontAskAgain => "blocked-dont-ask-again",
        DrmCdmPlan::NeedsOfficialLicense => "needs-official-license",
        DrmCdmPlan::NeedsVmpCertification => "needs-vmp-certification",
        DrmCdmPlan::NeedsOfficialCdmInstall => "needs-official-cdm-install",
        DrmCdmPlan::PendingHostRegistration => "pending-host-registration",
        DrmCdmPlan::BlockedInvalidComponent => "blocked-invalid-component",
    };
    let fields = vec![
        ("origin", safe_origin),
        ("cdm", cdm_state.to_string()),
        ("cdm_version", version),
        (
            "widevine_opted_in",
            (settings.widevine_opted_in as i32).to_string(),
        ),
        ("drm_plan", plan_name.to_string()),
        (
            "component_update_may_run",
            (plan.component_update_may_run as i32).to_string(),
        ),
        (
            "restart_required",
            (plan.restart_required as i32).to_string(),
        ),
    ];
    let action = match plan.plan {
        DrmCdmPlan::ShowOptInPrompt => "show-opt-in-prompt",
        DrmCdmPlan::PendingHostRegistration => "play-pending-cdm-register",
        DrmCdmPlan::NeedsOfficialLicense
        | DrmCdmPlan::NeedsVmpCertification
        | DrmCdmPlan::NeedsOfficialCdmInstall => "needs-own-service",
        _ => "blocked",
    };
    boundary(action, plan.gate, plan.reason, plan.defect, fields)
}

/// BMP 24-bit من RGB خام (صفوف مقلوبة وحشو 4):
/// صيغة معاينة يفتحها أي عارض، بلا مكتبة صور.
fn bmp24(width: u32, height: u32, rgb: &[u8]) -> Option<Vec<u8>> {
    let row = (width as usize).checked_mul(3)?;
    let padded_row = (row + 3) & !3;
    let image_size = padded_row.checked_mul(height as usize)?;
    if rgb.len() < row.checked_mul(height as usize)? {
        return None;
    }
    let mut out = Vec::with_capacity(54 + image_size);
    out.extend_from_slice(b"BM");
    out.extend_from_slice(&((54 + image_size) as u32).to_le_bytes());
    out.extend_from_slice(&[0; 4]);
    out.extend_from_slice(&54u32.to_le_bytes());
    out.extend_from_slice(&40u32.to_le_bytes());
    out.extend_from_slice(&(width as i32).to_le_bytes());
    out.extend_from_slice(&(height as i32).to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&24u16.to_le_bytes());
    out.extend_from_slice(&[0; 4]);
    out.extend_from_slice(&(image_size as u32).to_le_bytes());
    out.extend_from_slice(&[0; 16]);
    for y in (0..height as usize).rev() {
        let start = y * row;
        for x in 0..width as usize {
            let i = start + x * 3;
            out.extend_from_slice(&[rgb[i + 2], rgb[i + 1], rgb[i]]);
        }
        out.resize(out.len() + (padded_row - row), 0);
    }
    Some(out)
}

/// حد PDF الحي: ملف محلي وحده يُرسم فعلًا (صفحة
/// أولى، 96dpi) ويُكتب `pdf-preview.bmp` في
/// البروفايل بكتابة ذرية؛ رابط بعيد بوابة صريحة
/// بلا جلب شبكي مخترع في Rust (التنزيل مسار
/// المتصفح، ثم الملف المحلي يدخل هنا).
pub fn pdf_boundary(profile_dir: &Path, url: &str) -> BoundaryOutcome {
    let settings = gate_settings(profile_dir);
    let Some(path_text) = url.strip_prefix("file://") else {
        return boundary(
            "remote-pdf-pending-host",
            CapabilityGate::PendingHost,
            "pdf-remote-fetch-not-in-rust",
            "defect-bundled-pdf-engine-missing",
            vec![(
                "url_host",
                crate::gates::host_of_url(url).unwrap_or_default(),
            )],
        );
    };
    // file://host/path: مضيف فارغ/localhost وحده.
    // على Windows مسار القرص نفسه يصل بصيغتين:
    // file:///C:/... (القياسية) وfile://C:\...
    // (ما يبنيه format!("file://{}", path.display()))؛
    // الثانية تُقبل كمسار محلي لا كمضيف، وتُطبَّع
    // فواصلها. سلوك Unix لا يتغير.
    let drive_form = cfg!(windows)
        && path_text.len() >= 2
        && path_text.as_bytes()[0].is_ascii_alphabetic()
        && path_text.as_bytes()[1] == b':'
        && (path_text.len() == 2 || matches!(path_text.as_bytes()[2], b'/' | b'\\'));
    let normalized;
    let path_text = match path_text.strip_prefix("localhost") {
        Some(rest) if rest.starts_with('/') => rest,
        _ if path_text.starts_with('/') => path_text,
        _ if drive_form => {
            normalized = path_text.replace('\\', "/");
            &normalized
        }
        _ => {
            return boundary(
                "rejected",
                CapabilityGate::BlockedByDecision,
                "pdf-file-host-invalid",
                "defect-bundled-pdf-engine-missing",
                vec![],
            )
        }
    };
    // استعلام/جزء خام في رابط ملف ليس مسارًا:
    // يجب ترميزه مئويًا إن كان جزءًا من الاسم.
    if path_text.contains(['?', '#', '\\'])
        || path_text
            .chars()
            .any(|c| c.is_control() || c.is_whitespace())
    {
        return boundary(
            "rejected",
            CapabilityGate::BlockedByDecision,
            "pdf-file-url-invalid",
            "defect-bundled-pdf-engine-missing",
            vec![],
        );
    }
    let Some(decoded) = percent_decode_path(path_text) else {
        return boundary(
            "rejected",
            CapabilityGate::BlockedByDecision,
            "pdf-file-url-invalid",
            "defect-bundled-pdf-engine-missing",
            vec![],
        );
    };
    // file:///C:/... على Windows: الشرطة قبل حرف
    // القرص جزء من صيغة الرابط لا من المسار.
    let decoded = if cfg!(windows)
        && decoded.len() >= 3
        && decoded.starts_with('/')
        && decoded.as_bytes()[1].is_ascii_alphabetic()
        && decoded.as_bytes()[2] == b':'
        && (decoded.len() == 3 || decoded.as_bytes()[3] == b'/')
    {
        decoded[1..].to_string()
    } else {
        decoded
    };
    let path = Path::new(&decoded);
    // ملف عادي وحجم قبل القراءة (TEAM12): عملاق/
    // FIFO/جهاز لا يُقرأ كاملًا ثم يُرفض.
    let oversize = std::fs::metadata(path)
        .map(|m| m.is_file() && m.len() > 64 * 1024 * 1024)
        .unwrap_or(false);
    if oversize {
        return boundary(
            "rejected",
            CapabilityGate::BlockedByDecision,
            "pdf-file-oversize",
            "defect-bundled-pdf-engine-missing",
            vec![],
        );
    }
    let Some(bytes) = crate::gates::read_regular_file_bounded(path, 64 * 1024 * 1024) else {
        return boundary(
            "rejected",
            CapabilityGate::BlockedByDecision,
            "pdf-file-unreadable",
            "defect-bundled-pdf-engine-missing",
            vec![],
        );
    };
    let work_dir = profile_dir.join("pdf-work");
    let _ = std::fs::create_dir_all(&work_dir);
    match settings.rasterize_pdf(&bytes, 0, 96, &work_dir) {
        PdfRasterOutcome::Rendered {
            width,
            height,
            rgb,
            renderer,
            gate,
        } => {
            let preview = profile_dir.join("pdf-preview.bmp");
            let written = bmp24(width, height, &rgb)
                .map(|bmp| write_atomic_bytes(&preview, &bmp).is_ok())
                .unwrap_or(false);
            boundary(
                if written {
                    "rendered-local-preview"
                } else {
                    "rendered-preview-write-failed"
                },
                gate,
                "pdf-rendered-system-renderer",
                crate::gates::PDF_RENDERED_DEFECT,
                vec![
                    ("width", width.to_string()),
                    ("height", height.to_string()),
                    ("renderer", renderer.to_string()),
                    ("preview", preview.to_string_lossy().into_owned()),
                ],
            )
        }
        PdfRasterOutcome::RendererUnavailable { gate } => boundary(
            "renderer-unavailable",
            gate,
            "no-system-renderer-pending-host-engine",
            "defect-pdf-raster-unavailable",
            vec![],
        ),
        PdfRasterOutcome::Rejected { reason, gate } => boundary(
            "rejected",
            gate,
            reason,
            "defect-bundled-pdf-engine-missing",
            vec![],
        ),
    }
}

/// فك ترميز مسار ملف صارم (TEAM12): هروب مئوي
/// فاسد/ناقص، أو صفر/تحكم بعد الفك، أو UTF-8
/// فاسد = `None` فشلًا مغلقًا، لا استبدال lossy
/// قد يطابق مسارًا آخر غير المقصود.
fn percent_decode_path(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let hex = std::str::from_utf8(bytes.get(i + 1..i + 3)?).ok()?;
            let value = u8::from_str_radix(hex, 16).ok()?;
            if value == 0 || value.is_ascii_control() {
                return None;
            }
            out.push(value);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    let decoded = String::from_utf8(out).ok()?;
    if decoded.chars().any(|c| c.is_control()) {
        return None;
    }
    Some(decoded)
}

/// قائمة تهديد محلية من البروفايل إن وُجدت وسليمة؛
/// فاسدة = لا قائمة مع سبب، لا قائمة نصف مقروءة.
pub fn load_threat_list(profile_dir: &Path) -> (Option<LocalThreatList>, &'static str) {
    // قراءة محدودة قبل التحليل (TEAM12): قائمة
    // عملاقة لا تُقرأ كاملة ليرفضها سقف التحليل.
    let path = profile_dir.join("threat-list.txt");
    let Some(bytes) = crate::gates::read_regular_file_bounded(&path, 4 * 1024 * 1024) else {
        return if std::fs::metadata(&path)
            .map(|m| m.is_file() && m.len() > 4 * 1024 * 1024)
            .unwrap_or(false)
        {
            (None, "threat-list-oversize")
        } else {
            (None, "threat-list-absent")
        };
    };
    let Ok(text) = String::from_utf8(bytes) else {
        return (None, "threat-list-not-utf8");
    };
    match LocalThreatList::parse(&text) {
        Ok(list) => (Some(list), "threat-list-loaded"),
        Err(reason) => (None, reason),
    }
}

/// رأس ملف عادي بسقف بايتات للشمّ وحده.
fn read_file_head(path: &Path, max_bytes: usize) -> Option<Vec<u8>> {
    use std::io::Read as _;
    if !std::fs::metadata(path)
        .map(|m| m.is_file())
        .unwrap_or(false)
    {
        return None;
    }
    let mut file = std::fs::File::open(path).ok()?;
    let mut head = Vec::with_capacity(max_bytes);
    file.by_ref()
        .take(max_bytes as u64)
        .read_to_end(&mut head)
        .ok()?;
    Some(head)
}

/// حجر بلا دهس (TEAM12): رابط صلب لاسم حجر غير
/// موجود (يفشل ذريًا إن وُجد) ثم إزالة الأصل؛
/// اسم مشغول يجرّب لاحقة مرقمة، ولا `rename`
/// يدهس ملف مستخدم قائمًا بصمت.
fn quarantine_no_overwrite(real: &Path) -> Option<PathBuf> {
    let base = real.with_extension(format!(
        "{}.onyx-blocked",
        real.extension()
            .map(|e| e.to_string_lossy().into_owned())
            .unwrap_or_else(|| "bin".to_string())
    ));
    for attempt in 0..100u32 {
        let target = if attempt == 0 {
            base.clone()
        } else {
            let mut name = base.as_os_str().to_owned();
            name.push(format!(".{attempt}"));
            PathBuf::from(name)
        };
        match std::fs::hard_link(real, &target) {
            Ok(()) => {
                if std::fs::remove_file(real).is_ok() {
                    return Some(target);
                }
                let _ = std::fs::remove_file(&target);
                return None;
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            // نظام ملفات بلا روابط صلبة (FAT): إعادة
            // تسمية لهدف تأكدنا غيابه توًا وحده.
            Err(e)
                if e.kind() == std::io::ErrorKind::Unsupported
                    && std::fs::symlink_metadata(&target).is_err() =>
            {
                return std::fs::rename(real, &target).ok().map(|()| target);
            }
            Err(_) => return None,
        }
    }
    None
}

/// حد تهديد حي لتنزيل مكتمل: حكم محلي بمحتوى
/// الملف الفعلي (بصمة/سحر/تمويه) وقائمة البروفايل.
/// حجب = حجر بإعادة تسمية `.onyx-blocked` لا حذف
/// صامت لملف المستخدم؛ غير الحجب ليس «آمن» أبدًا.
/// الملف محصور بمجلد التنزيل الممرر من المضيف.
pub fn threat_file_boundary(
    profile_dir: &Path,
    download_dir: &Path,
    url: &str,
    filename: &str,
    file_path: &Path,
) -> BoundaryOutcome {
    let (Ok(real), Ok(dir_real)) = (
        std::fs::canonicalize(file_path),
        std::fs::canonicalize(download_dir),
    ) else {
        return boundary(
            "unknown-never-safe",
            CapabilityGate::ReadyLocal,
            "threat-file-missing",
            "defect-remote-threat-source-missing",
            vec![],
        );
    };
    if !real.starts_with(&dir_real) || real == dir_real {
        return boundary(
            "unknown-never-safe",
            CapabilityGate::ReadyLocal,
            "threat-file-outside-download-dir",
            "defect-remote-threat-source-missing",
            vec![],
        );
    }
    let settings = gate_settings(profile_dir);
    if !settings.download_protection_enabled() {
        return boundary(
            "protection-off-by-setting",
            CapabilityGate::BlockedByDecision,
            "download-protection-off",
            "defect-remote-threat-source-missing",
            vec![],
        );
    }
    // ملف عادي وحده (TEAM12): FIFO/جهاز داخل مجلد
    // التنزيل لا يعلّق الحكم بقراءة لا تنتهي.
    let meta = std::fs::metadata(&real).ok();
    if !meta.as_ref().map(|m| m.is_file()).unwrap_or(false) {
        return boundary(
            "unknown-never-safe",
            CapabilityGate::ReadyLocal,
            "threat-file-not-regular",
            "defect-remote-threat-source-missing",
            vec![],
        );
    }
    let file_len = meta.map(|m| m.len()).unwrap_or(0);
    // الاسم على القرص هو ما سيفتحه المستخدم؛ اسم
    // ممرر مختلف الامتداد لا يخفي تمويهًا (TEAM12).
    let disk_name = real
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| filename.to_string());
    let (list, list_reason) = load_threat_list(profile_dir);
    // بصمة متدفقة بسقف 64MiB بلا حمل الملف؛ أكبر
    // منه رأس 8KiB للشمّ وحكم مجهول صريح بلا
    // بصمة جزئية (كان بلا محتوى أصلًا فيفلت تمويه
    // تنفيذي عملاق من الشمّ).
    const THREAT_HASH_MAX_BYTES: u64 = 64 * 1024 * 1024;
    let verdict = if file_len <= THREAT_HASH_MAX_BYTES {
        match std::fs::File::open(&real).ok().and_then(|mut f| {
            crate::gates::hash_reader_bounded(&mut f, THREAT_HASH_MAX_BYTES, 8192)
        }) {
            Some(streamed) => crate::gates::assess_local_threat_head(
                url,
                &disk_name,
                Some(&streamed.head),
                Some(&streamed.sha256),
                list.as_ref(),
                now_unix(),
            ),
            // نمو/خطأ أثناء البصمة: رأس وحده إن أمكن.
            None => {
                let head = read_file_head(&real, 8192);
                crate::gates::assess_local_threat_head(
                    url,
                    &disk_name,
                    head.as_deref(),
                    None,
                    list.as_ref(),
                    now_unix(),
                )
            }
        }
    } else {
        let head = read_file_head(&real, 8192);
        crate::gates::assess_local_threat_head(
            url,
            &disk_name,
            head.as_deref(),
            None,
            list.as_ref(),
            now_unix(),
        )
    };
    let reasons = verdict
        .reasons
        .iter()
        .map(|r| r.label())
        .collect::<Vec<_>>()
        .join(",");
    let fields = vec![
        ("list", list_reason.to_string()),
        ("reasons", reasons),
        ("sha256", verdict.sha256.clone().unwrap_or_default()),
    ];
    match verdict.action {
        LocalThreatAction::Block => {
            let quarantine = quarantine_no_overwrite(&real);
            let quarantined = quarantine.is_some();
            let mut fields = fields;
            fields.push((
                "quarantine",
                quarantine
                    .map(|q| q.to_string_lossy().into_owned())
                    .unwrap_or_default(),
            ));
            boundary(
                if quarantined {
                    "blocked-quarantined"
                } else {
                    "blocked-quarantine-failed"
                },
                CapabilityGate::ReadyLocal,
                "local-threat-block",
                "defect-remote-threat-source-missing",
                fields,
            )
        }
        LocalThreatAction::Allowlisted => boundary(
            "allowlisted",
            CapabilityGate::ReadyLocal,
            "local-allowlisted",
            "defect-remote-threat-source-missing",
            fields,
        ),
        LocalThreatAction::NoLocalSignal => boundary(
            "no-local-signal-not-safe",
            CapabilityGate::ReadyLocal,
            "local-no-signal-not-safe",
            "defect-remote-threat-source-missing",
            fields,
        ),
        LocalThreatAction::UnknownNeverSafe => boundary(
            "unknown-never-safe",
            CapabilityGate::ReadyLocal,
            "local-unknown-never-safe",
            "defect-remote-threat-source-missing",
            fields,
        ),
    }
}

/// حد جلب حي: مرآة مجلد محلية مضبوطة في البروفايل
/// (`onyx.gates.update_mirror_dir` + وجهة
/// `onyx.gates.update_endpoint`) أو وجهة HTTP
/// loopback بلا مرآة عبر نقل مقبس حقيقي (TEAM12)،
/// وكلاهما يمر بخط TEAM10 كاملًا ويثبّت فعلًا.
/// وجهة HTTPS بلا مرآة = بوابة صريحة (نقل HTTPS
/// لخدمة مقابلنا لم يقم)، وبلا ضبط = بوابة خدمة،
/// ووجهة Brave/Google مرفوضة حتى بلا مرآة.
pub fn fetch_boundary(profile_dir: &Path, kind_label: &str) -> BoundaryOutcome {
    let kind = match kind_label {
        "extension-blocklist" => UpdateKind::ExtensionBlocklist,
        "psst-component" => UpdateKind::PsstComponent,
        "component" => UpdateKind::Component,
        _ => {
            return boundary(
                "rejected",
                CapabilityGate::BlockedByDecision,
                "update-kind-unknown",
                "defect-lists-components-service-missing",
                vec![],
            )
        }
    };
    let defect = match kind {
        UpdateKind::PsstComponent => "defect-psst-update-service-missing",
        _ => "defect-lists-components-service-missing",
    };
    let endpoint = profile_value(profile_dir, "onyx.gates.update_endpoint");
    let mirror = profile_value(profile_dir, "onyx.gates.update_mirror_dir");
    let Some(endpoint) = endpoint else {
        return boundary(
            "needs-own-service",
            CapabilityGate::NeedsOwnService,
            "no-own-service-endpoint-or-mirror",
            defect,
            vec![("kind", kind.label().to_string())],
        );
    };
    // وجهة ممنوعة/فاسدة تُرفض صراحة حتى بلا مرآة
    // (كانت تُخفى خلف بوابة خدمة عامة).
    if let Err(reason) = crate::gates::validate_update_endpoint(&endpoint) {
        return boundary(
            "rejected",
            CapabilityGate::BlockedByDecision,
            reason,
            defect,
            vec![("kind", kind.label().to_string())],
        );
    }
    // مانيفست كل نوع بمسار ثابت تحت الوجهة المضبوطة.
    let manifest_url = format!("{}/{}.json", endpoint.trim_end_matches('/'), kind.label());
    let settings = gate_settings(profile_dir);
    let (outcome, source, installed_defect) = if let Some(mirror) = mirror {
        let mut transport = crate::gates::LocalDirTransport {
            root: PathBuf::from(mirror),
        };
        (
            settings.fetch_update(
                kind,
                Some(&manifest_url),
                Some(&mut transport),
                profile_dir,
                now_unix(),
            ),
            "local-mirror",
            "defect-network-update-transport-missing",
        )
    } else if crate::gates::is_loopback_http_endpoint(&manifest_url) {
        let mut transport = crate::gates::LoopbackHttpTransport::default();
        (
            settings.fetch_update(
                kind,
                Some(&manifest_url),
                Some(&mut transport),
                profile_dir,
                now_unix(),
            ),
            "loopback-http",
            "defect-https-update-transport-missing",
        )
    } else {
        // HTTPS صحيحة الشكل لكن نقلها/خدمتها غائبان.
        return boundary(
            "needs-own-service",
            CapabilityGate::NeedsOwnService,
            "https-update-transport-not-implemented",
            "defect-https-update-transport-missing",
            vec![("kind", kind.label().to_string())],
        );
    };
    match outcome {
        UpdateOutcome::Installed {
            version,
            payload_sha256,
            gate,
            ..
        } => boundary(
            "installed-verified",
            gate,
            if source == "loopback-http" {
                "installed-from-loopback-http"
            } else {
                "installed-from-local-mirror"
            },
            installed_defect,
            vec![
                ("kind", kind.label().to_string()),
                ("version", version),
                ("sha256", payload_sha256),
                ("transport", source.to_string()),
            ],
        ),
        UpdateOutcome::UpToDate { version, gate, .. } => boundary(
            "up-to-date-verified",
            gate,
            if source == "loopback-http" {
                "up-to-date-from-loopback-http"
            } else {
                "up-to-date-from-local-mirror"
            },
            installed_defect,
            vec![
                ("kind", kind.label().to_string()),
                ("version", version),
                ("transport", source.to_string()),
            ],
        ),
        UpdateOutcome::NeedsOwnService { gate, .. } => boundary(
            "needs-own-service",
            gate,
            "no-own-service-endpoint",
            defect,
            vec![("kind", kind.label().to_string())],
        ),
        UpdateOutcome::Rejected { reason, gate, .. } => boundary(
            "rejected",
            gate,
            reason,
            defect,
            vec![("kind", kind.label().to_string())],
        ),
    }
}

/// تقرير حدود الست من حالة البروفايل الحقيقية
/// لعرض/سجل المضيف: كل سطر بوابته وعيبه، والمحفظة
/// `ReadyLocal` لأن الحقن موصول بالمضيف فعلًا
/// (TEAM11) مع عيب سطح التوقيع/RPC الباقي صريحًا.
pub fn host_gate_report(profile_dir: &Path) -> String {
    let settings = gate_settings(profile_dir);
    // سطر DRM من حالة البروفايل وحدها بلا أصل طلب
    // مخترع (TEAM12): التقرير ليس طلب EME، وطلب
    // حقيقي بأصل فارغ يُحظر في `drm_boundary`.
    let probe = probe_cdm(profile_dir, CdmPlatform::current());
    let (drm_gate, drm_reason, drm_defect) = if !settings.widevine_opted_in {
        (
            CapabilityGate::PendingHost,
            "drm-widevine-opt-in-required",
            "defect-cdm-fetch-license-service-missing",
        )
    } else {
        match &probe {
            CdmProbe::PresentUnverified { .. } => (
                CapabilityGate::PendingHost,
                "cdm-present-not-registered-by-host",
                crate::gates::CDM_PRESENT_DEFECT,
            ),
            CdmProbe::Absent { .. } => (
                CapabilityGate::NeedsOwnService,
                "cdm-absent-fetch-needs-license-service",
                "defect-cdm-fetch-license-service-missing",
            ),
            CdmProbe::Invalid { reason, .. } => (
                CapabilityGate::NeedsOwnService,
                *reason,
                "defect-cdm-fetch-license-service-missing",
            ),
        }
    };
    let (list, list_reason) = load_threat_list(profile_dir);
    let threat_gate = if settings.download_protection_enabled() {
        CapabilityGate::ReadyLocal
    } else {
        CapabilityGate::BlockedByDecision
    };
    let wallet_on = settings.wallet_provider_enabled
        && settings.wallet_default_provider == crate::gates::WalletDefaultProvider::OnyxWallet;
    let pdf_renderer = crate::gates::find_system_pdf_renderer().is_some();
    // حالة نقل الجلب المضبوط فعلًا: مرآة بوجهة
    // صالحة، أو loopback HTTP، أو HTTPS بلا نقل،
    // أو وجهة ممنوعة، أو لا ضبط.
    let endpoint = profile_value(profile_dir, "onyx.gates.update_endpoint");
    let mirror = profile_value(profile_dir, "onyx.gates.update_mirror_dir").is_some();
    #[derive(Clone, Copy, PartialEq)]
    enum FetchConfig {
        Mirror,
        Loopback,
        HttpsNoTransport,
        Invalid(&'static str),
        None,
    }
    let fetch_config = match &endpoint {
        None => FetchConfig::None,
        Some(endpoint) => match crate::gates::validate_update_endpoint(endpoint) {
            Err(reason) => FetchConfig::Invalid(reason),
            Ok(()) if mirror => FetchConfig::Mirror,
            Ok(()) if crate::gates::is_loopback_http_endpoint(endpoint) => FetchConfig::Loopback,
            Ok(()) => FetchConfig::HttpsNoTransport,
        },
    };
    let fetch_line = |service_defect: &'static str| match fetch_config {
        FetchConfig::Mirror => (
            CapabilityGate::ReadyLocal,
            "local-mirror-configured",
            "defect-network-update-transport-missing",
        ),
        FetchConfig::Loopback => (
            CapabilityGate::ReadyLocal,
            "loopback-http-configured",
            "defect-https-update-transport-missing",
        ),
        FetchConfig::HttpsNoTransport => (
            CapabilityGate::NeedsOwnService,
            "https-update-transport-not-implemented",
            "defect-https-update-transport-missing",
        ),
        FetchConfig::Invalid(reason) => (CapabilityGate::BlockedByDecision, reason, service_defect),
        FetchConfig::None => (
            CapabilityGate::NeedsOwnService,
            "no-own-service-endpoint-or-mirror",
            service_defect,
        ),
    };
    let (lists_gate, lists_reason, lists_defect) =
        fetch_line("defect-lists-components-service-missing");
    let (psst_gate, psst_reason, psst_defect) = fetch_line("defect-psst-update-service-missing");
    let lines = [
        ("cdm-widevine", drm_gate, drm_reason, drm_defect),
        (
            "threat-verdict",
            threat_gate,
            if list.is_some() {
                "local-list-loaded"
            } else {
                list_reason
            },
            "defect-remote-threat-source-missing",
        ),
        (
            "wallet-provider-injection",
            if wallet_on {
                CapabilityGate::ReadyLocal
            } else {
                CapabilityGate::BlockedByDecision
            },
            if wallet_on {
                "eip1193-6963-injected-by-host"
            } else {
                "wallet-provider-disabled-by-setting"
            },
            "defect-wallet-signing-rpc-surface-missing",
        ),
        (
            "pdf-raster",
            if pdf_renderer {
                CapabilityGate::ReadyLocal
            } else {
                CapabilityGate::UnavailableLocal
            },
            if pdf_renderer {
                "system-renderer-available-local-file"
            } else {
                "no-system-renderer-pending-host-engine"
            },
            if pdf_renderer {
                crate::gates::PDF_RENDERED_DEFECT
            } else {
                "defect-pdf-raster-unavailable"
            },
        ),
        (
            "extension-lists-components-fetch",
            lists_gate,
            lists_reason,
            lists_defect,
        ),
        (
            "psst-update",
            if !settings.psst_enabled {
                CapabilityGate::BlockedByDecision
            } else {
                psst_gate
            },
            psst_reason,
            psst_defect,
        ),
    ];
    let mut out = String::new();
    for (name, gate, reason, defect) in lines {
        out.push_str(&format!(
            "gate_line\t{name}\t{}\t{reason}\t{defect}\n",
            gate.label()
        ));
    }
    // بصمة تقرير للسجل بلا محتوى بروفايل.
    out.push_str(&format!("report_sha256\t{}\n", sha256_hex(out.as_bytes())));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "onyx-team11-host-gates-{name}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    const ADDR: &str = "0x1111111111111111111111111111111111111111";

    #[test]
    fn origin_normalization_matches_browser_origin() {
        // TEAM13: اختلاف شكلي وحده لا يصنع أصلًا آخر.
        for (url, origin) in [
            ("https://EXAMPLE.com:443/page", "https://example.com"),
            ("https://example.com.:0443/", "https://example.com"),
            ("http://LOCALHOST:80/app", "http://localhost"),
            ("http://127.0.0.1:8545/", "http://127.0.0.1:8545"),
            ("https://[0:0:0:0:0:0:0:1]:443/", "https://[::1]"),
            ("https://dapp.example:8443/", "https://dapp.example:8443"),
        ] {
            assert_eq!(origin_of_url(url).as_deref(), Some(origin), "{url}");
        }
        assert!(origin_of_url("https://user@dapp.example/").is_none());
        assert!(origin_of_url("http://dapp.example/").is_none());
    }

    #[test]
    fn injection_gates_main_frame_private_setting_and_origin() {
        let dir = temp_dir("inject");
        let ok = wallet_injection(&dir, "https://dapp.example/page?x=1", true, false);
        assert_eq!(ok.gate, CapabilityGate::ReadyLocal);
        assert!(ok.js.contains("ONYX RUST Wallet"));
        assert!(ok.js.contains("eip6963:announceProvider"));
        assert!(ok.js.contains("data:image/svg+xml"));
        assert_eq!(ok.origin, "https://dapp.example");
        // إطار فرعي/خاصة/أصل غير آمن/إعداد مطفأ: لا حقن.
        assert!(
            wallet_injection(&dir, "https://dapp.example/", false, false)
                .js
                .is_empty()
        );
        assert!(wallet_injection(&dir, "https://dapp.example/", true, true)
            .js
            .is_empty());
        assert!(wallet_injection(&dir, "http://dapp.example/", true, false)
            .js
            .is_empty());
        assert!(
            wallet_injection(&dir, "http://127.0.0.1:8545/", true, false)
                .js
                .contains("isOnyxRust")
        );
        std::fs::write(
            dir.join("profile.txt"),
            "onyx.gates.wallet_provider=false\n",
        )
        .unwrap();
        let off = wallet_injection(&dir, "https://dapp.example/", true, false);
        assert!(off.js.is_empty());
        assert_eq!(off.reason, "wallet-provider-disabled-by-setting");
    }

    #[test]
    fn origin_approval_flow_never_leaks_account_before_consent() {
        let dir = temp_dir("approve");
        let url = "https://dapp.example/app";
        // قبل الموافقة: حسابات فارغة رغم محفظة مفتوحة.
        let out = wallet_host_request(&dir, url, 7, 1, "eth_accounts", false, Some(ADDR), true);
        assert!(out.js.contains("[]"), "{}", out.js);
        assert!(!out.js.contains(ADDR));
        // طلب اتصال: prompt معلّق، لا حساب في أي خرج.
        let prompt = wallet_host_request(
            &dir,
            url,
            7,
            2,
            "eth_requestAccounts",
            false,
            Some(ADDR),
            true,
        );
        assert_eq!(prompt.action, "prompt");
        assert!(prompt.pending_id > 0 && prompt.js.is_empty());
        // تكرار الطلب يلتحق بالمعلّق نفسه.
        let again = wallet_host_request(
            &dir,
            url,
            7,
            3,
            "eth_requestAccounts",
            false,
            Some(ADDR),
            true,
        );
        assert_eq!(again.pending_id, prompt.pending_id);
        // رفض: 4001 للطلبين، ولا موافقة محفوظة.
        let rejected = wallet_host_resolve(&dir, prompt.pending_id, "reject", Some(ADDR), true);
        assert!(rejected.js.contains("4001"));
        assert!(!origin_approved(&dir, "https://dapp.example", false));
        // موافقة وتذكّر: حساب + accountsChanged + ملف.
        let prompt = wallet_host_request(
            &dir,
            url,
            7,
            4,
            "eth_requestAccounts",
            false,
            Some(ADDR),
            true,
        );
        let approved = wallet_host_resolve(
            &dir,
            prompt.pending_id,
            "approve-remember",
            Some(ADDR),
            true,
        );
        assert!(approved.js.contains(ADDR), "{}", approved.js);
        assert!(approved.js.contains("accountsChanged"));
        assert!(origin_approved(&dir, "https://dapp.example", false));
        // خاصة لا ترث موافقة العادية المحفوظة.
        assert!(!origin_approved(&dir, "https://dapp.example", true));
        // بعد الموافقة eth_accounts يكشف، والإلغاء يفرّغ.
        let out = wallet_host_request(&dir, url, 7, 5, "eth_accounts", false, Some(ADDR), true);
        assert!(out.js.contains(ADDR));
        let revoked = wallet_host_request(
            &dir,
            url,
            7,
            6,
            "wallet_revokePermissions",
            false,
            Some(ADDR),
            true,
        );
        assert!(revoked.js.contains("accountsChanged"));
        assert!(!origin_approved(&dir, "https://dapp.example", false));
        let out = wallet_host_request(&dir, url, 7, 7, "eth_accounts", false, Some(ADDR), true);
        assert!(!out.js.contains(ADDR));
    }

    #[test]
    fn locked_wallet_and_unsupported_methods_fail_closed() {
        let dir = temp_dir("locked");
        let url = "https://locked.example/";
        // موافقة بلا عنوان مفتوح: لا تسجيل أصل، 4100.
        let prompt = wallet_host_request(&dir, url, 9, 1, "eth_requestAccounts", false, None, true);
        assert_eq!(prompt.action, "prompt");
        let out = wallet_host_resolve(&dir, prompt.pending_id, "approve-remember", None, true);
        assert!(out.js.contains("4100"), "{}", out.js);
        assert_eq!(out.reason, "wallet-locked");
        assert!(!origin_approved(&dir, "https://locked.example", false));
        // سلسلة محلية تعمل، توقيع/RPC/ممنوع/مجهول رفض صريح.
        let chain = wallet_host_request(&dir, url, 9, 2, "eth_chainId", false, None, true);
        assert!(chain.js.contains("0x1"));
        for (method, code) in [
            ("personal_sign", "4200"),
            ("eth_sendTransaction", "4200"),
            ("eth_call", "4200"),
            ("wallet_switchEthereumChain", "4200"),
            ("eth_sign", "4200"),
            ("eth_evil", "-32601"),
        ] {
            let out = wallet_host_request(&dir, url, 9, 3, method, false, Some(ADDR), true);
            assert_eq!(out.action, "respond", "{method}");
            assert!(out.js.contains(code), "{method}: {}", out.js);
            assert!(!out.js.contains(ADDR), "{method}");
        }
        // أصل غير آمن وخاصة: 4100 بلا prompt.
        let out = wallet_host_request(
            &dir,
            "http://evil.example/",
            9,
            4,
            "eth_requestAccounts",
            false,
            Some(ADDR),
            true,
        );
        assert!(out.js.contains("4100"));
        let out = wallet_host_request(&dir, url, 9, 5, "eth_chainId", true, Some(ADDR), true);
        assert!(out.js.contains("4100"));
    }

    #[test]
    fn drm_pdf_threat_fetch_boundaries_are_explicit() {
        let dir = temp_dir("bounds");
        // DRM: نظام غريب رفض، Widevine بلا موافقة prompt،
        // وبموافقة وبلا CDM بوابة خدمة لا تشغيل مدّعى.
        let out = drm_boundary(&dir, "https://video.example", "com.microsoft.playready");
        assert_eq!(out.gate, CapabilityGate::BlockedByDecision);
        let out = drm_boundary(&dir, "https://video.example", "com.widevine.alpha");
        assert_eq!(out.action, "show-opt-in-prompt");
        std::fs::write(dir.join("profile.txt"), "brave.widevine_opted_in=true\n").unwrap();
        let out = drm_boundary(&dir, "https://video.example", "com.widevine.alpha");
        assert_eq!(out.gate, CapabilityGate::NeedsOwnService);
        assert_eq!(out.defect, "defect-cdm-license-missing");
        // PDF بعيد: بوابة بلا جلب؛ محلي فاسد: رفض.
        let out = pdf_boundary(&dir, "https://example.com/doc.pdf");
        assert_eq!(out.action, "remote-pdf-pending-host");
        let bad = dir.join("bad.pdf");
        std::fs::write(&bad, b"not a pdf at all, long enough to inspect......").unwrap();
        let out = pdf_boundary(&dir, &format!("file://{}", bad.display()));
        assert_eq!(out.action, "rejected");
        // جلب بلا مرآة: بوابة خدمة، ووجهة Brave في
        // الإعداد لا تمر حتى مع مرآة (تحقق TEAM10).
        let out = fetch_boundary(&dir, "extension-blocklist");
        assert_eq!(out.gate, CapabilityGate::NeedsOwnService);
        let mirror = temp_dir("bounds-mirror");
        std::fs::write(
            dir.join("profile.txt"),
            format!(
                "onyx.gates.update_endpoint=https://updates.brave.com/x\n\
                 onyx.gates.update_mirror_dir={}\n",
                mirror.display()
            ),
        )
        .unwrap();
        let out = fetch_boundary(&dir, "extension-blocklist");
        assert_eq!(out.action, "rejected");
        assert_eq!(out.reason, "update-endpoint-forbidden-destination");
        // تقرير الست: محفظة ReadyLocal وعيوب صريحة.
        let report = host_gate_report(&dir);
        assert!(
            report.contains("wallet-provider-injection\tReadyLocal"),
            "{report}"
        );
        assert!(report.contains("defect-wallet-signing-rpc-surface-missing"));
        assert!(report.contains("defect-remote-threat-source-missing"));
    }

    #[test]
    fn threat_file_quarantines_listed_and_never_calls_unknown_safe() {
        let dir = temp_dir("threat");
        let downloads = dir.join("downloads");
        std::fs::create_dir_all(&downloads).unwrap();
        let payload = b"MZ fake executable payload for threat test";
        let file = downloads.join("setup.exe");
        std::fs::write(&file, payload).unwrap();
        // بلا قائمة: مجهول لا آمن، والملف يبقى مكانه.
        let out = threat_file_boundary(
            &dir,
            &downloads,
            "https://files.example/setup.exe",
            "setup.exe",
            &file,
        );
        assert_ne!(out.action, "allowlisted");
        assert!(file.exists());
        // قائمة محلية ببصمة الملف: حجب وحجر لا حذف.
        let expires = now_unix() + 86_400;
        std::fs::write(
            dir.join("threat-list.txt"),
            format!(
                "# onyx-threat-list v1\nversion: 1\nexpires: {expires}\nsha256:{}\n",
                sha256_hex(payload)
            ),
        )
        .unwrap();
        let out = threat_file_boundary(
            &dir,
            &downloads,
            "https://files.example/setup.exe",
            "setup.exe",
            &file,
        );
        assert_eq!(out.action, "blocked-quarantined", "{out:?}");
        assert!(!file.exists());
        assert!(downloads.join("setup.exe.onyx-blocked").exists());
        // خارج مجلد التنزيل: لا لمس.
        let outside = dir.join("outside.exe");
        std::fs::write(&outside, payload).unwrap();
        let out = threat_file_boundary(
            &dir,
            &downloads,
            "https://files.example/outside.exe",
            "outside.exe",
            &outside,
        );
        assert_eq!(out.reason, "threat-file-outside-download-dir");
        assert!(outside.exists());
    }

    #[test]
    fn fetch_from_local_mirror_installs_verified_blocklist() {
        let dir = temp_dir("fetch");
        let mirror = temp_dir("fetch-mirror");
        let payload = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\n";
        let manifest = serde_json::json!({
            "kind": "extension-blocklist",
            "version": "1",
            "issued_unix": now_unix() - 60,
            "expires_unix": now_unix() + 86_400,
            "payload_path": "blocklist.txt",
            "payload_sha256": sha256_hex(payload.as_bytes()),
            "payload_size": payload.len()
        });
        std::fs::write(
            mirror.join("extension-blocklist.json"),
            manifest.to_string(),
        )
        .unwrap();
        std::fs::write(mirror.join("blocklist.txt"), payload).unwrap();
        std::fs::write(
            dir.join("profile.txt"),
            format!(
                "onyx.gates.update_endpoint=https://updates.onyx.example\n\
                 onyx.gates.update_mirror_dir={}\n",
                mirror.display()
            ),
        )
        .unwrap();
        let out = fetch_boundary(&dir, "extension-blocklist");
        assert_eq!(out.action, "installed-verified", "{out:?}");
        assert_eq!(out.gate, CapabilityGate::ReadyLocal);
        assert_eq!(
            std::fs::read_to_string(dir.join("extension-blocklist.txt")).unwrap(),
            payload
        );
        // مرة ثانية: محدّث بالبصمة نفسها بلا كتابة جديدة.
        let out = fetch_boundary(&dir, "extension-blocklist");
        assert_eq!(out.action, "up-to-date-verified");
    }

    #[test]
    fn team12_drm_insecure_origin_and_pdf_url_fail_closed() {
        let dir = temp_dir("team12-drm-pdf");
        std::fs::write(dir.join("profile.txt"), "brave.widevine_opted_in=true\n").unwrap();
        // موافقة عامة لا تنقذ أصلًا غير آمن/فارغًا.
        for origin in ["http://video.example", "", "https://video.example/path"] {
            let out = drm_boundary(&dir, origin, "com.widevine.alpha");
            assert_eq!(out.action, "blocked", "{origin}");
            assert_eq!(out.reason, "drm-origin-not-secure", "{origin}");
        }
        // أصل خبيث لا يُصدى خامًا في الحقول.
        let out = drm_boundary(&dir, "http://x.example\nFAKE\tline", "com.widevine.alpha");
        assert!(out.fields.iter().all(|(_, v)| !v.contains("FAKE")));
        // تقرير بلا طلب: سطر DRM حالة بروفايل لا حظر أصل.
        let report = host_gate_report(&dir);
        assert!(
            report.contains("cdm-widevine\tNeedsOwnService\tcdm-absent"),
            "{report}"
        );
        // روابط ملف فاسدة الترميز/باستعلام: رفض صريح.
        for url in [
            "file:///tmp/doc%zz.pdf",
            "file:///tmp/doc%00.pdf",
            "file:///tmp/doc.pdf?download=1",
            "file://evil.example/tmp/doc.pdf",
        ] {
            let out = pdf_boundary(&dir, url);
            assert_eq!(out.action, "rejected", "{url}");
        }
        // ملف عملاق متفرق: رفض بالحجم قبل القراءة.
        let big = dir.join("big.pdf");
        let file = std::fs::File::create(&big).unwrap();
        file.set_len(64 * 1024 * 1024 + 1).unwrap();
        drop(file);
        let out = pdf_boundary(&dir, &format!("file://{}", big.display()));
        assert_eq!(out.reason, "pdf-file-oversize");
        // مجلد مكان ملف: غير عادي يرفض لا يعلّق.
        let out = pdf_boundary(&dir, &format!("file://{}", dir.display()));
        assert_eq!(out.action, "rejected");
    }

    #[test]
    fn team12_threat_oversize_masquerade_disk_name_and_quarantine() {
        let dir = temp_dir("team12-threat");
        let downloads = dir.join("downloads");
        std::fs::create_dir_all(&downloads).unwrap();
        // تنفيذي عملاق متنكر كمستند: رأس الشمّ يحجبه
        // رغم تجاوز سقف البصمة (كان بلا محتوى أصلًا).
        let big = downloads.join("invoice.pdf");
        std::fs::write(&big, b"MZ executable head").unwrap();
        let file = std::fs::OpenOptions::new().write(true).open(&big).unwrap();
        file.set_len(64 * 1024 * 1024 + 1).unwrap();
        drop(file);
        let out = threat_file_boundary(
            &dir,
            &downloads,
            "https://files.example/invoice.pdf",
            "invoice.pdf",
            &big,
        );
        assert_eq!(out.action, "blocked-quarantined", "{out:?}");
        assert!(!big.exists());
        // الاسم على القرص يغلب اسمًا ممررًا مضللًا.
        let disguised = downloads.join("invoice.pdf.exe");
        std::fs::write(&disguised, b"MZ payload").unwrap();
        let out = threat_file_boundary(
            &dir,
            &downloads,
            "https://files.example/invoice.pdf",
            "invoice.pdf",
            &disguised,
        );
        assert_eq!(out.action, "blocked-quarantined", "{out:?}");
        // حجر لا يدهس ملفًا قائمًا باسم الحجر.
        let payload = b"MZ listed payload";
        let setup = downloads.join("setup.exe");
        std::fs::write(&setup, payload).unwrap();
        let sentinel = downloads.join("setup.exe.onyx-blocked");
        std::fs::write(&sentinel, b"user file keep me").unwrap();
        std::fs::write(
            dir.join("threat-list.txt"),
            format!(
                "version: 1\nexpires: {}\nsha256:{}\n",
                now_unix() + 86_400,
                sha256_hex(payload)
            ),
        )
        .unwrap();
        let out = threat_file_boundary(
            &dir,
            &downloads,
            "https://files.example/setup.exe",
            "setup.exe",
            &setup,
        );
        assert_eq!(out.action, "blocked-quarantined", "{out:?}");
        assert_eq!(std::fs::read(&sentinel).unwrap(), b"user file keep me");
        assert!(downloads.join("setup.exe.onyx-blocked.1").exists());
        assert!(!setup.exists());
    }

    #[test]
    fn team12_fetch_https_gate_brave_rejected_loopback_installs() {
        use std::io::{Read as _, Write as _};
        let dir = temp_dir("team12-fetch");
        // HTTPS بلا مرآة: بوابة نقل صريحة لا خدمة مدّعاة.
        std::fs::write(
            dir.join("profile.txt"),
            "onyx.gates.update_endpoint=https://updates.onyx.example\n",
        )
        .unwrap();
        let out = fetch_boundary(&dir, "extension-blocklist");
        assert_eq!(out.gate, CapabilityGate::NeedsOwnService);
        assert_eq!(out.reason, "https-update-transport-not-implemented");
        assert_eq!(out.defect, "defect-https-update-transport-missing");
        let report = host_gate_report(&dir);
        assert!(
            report.contains("extension-lists-components-fetch\tNeedsOwnService\thttps-update-transport-not-implemented"),
            "{report}"
        );
        // وجهة Brave بلا مرآة: رفض صريح لا بوابة عامة.
        std::fs::write(
            dir.join("profile.txt"),
            "onyx.gates.update_endpoint=https://updates.brave.com\n",
        )
        .unwrap();
        let out = fetch_boundary(&dir, "extension-blocklist");
        assert_eq!(out.action, "rejected");
        assert_eq!(out.reason, "update-endpoint-forbidden-destination");
        // loopback حقيقي بمقبس: تثبيت موثّق بالبصمة.
        let payload = format!("{}\n", "b".repeat(32));
        let manifest = serde_json::json!({
            "kind": "extension-blocklist",
            "version": "1",
            "issued_unix": now_unix() - 60,
            "expires_unix": now_unix() + 86_400,
            "payload_path": "blocklist.txt",
            "payload_sha256": sha256_hex(payload.as_bytes()),
            "payload_size": payload.len()
        })
        .to_string();
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let payload_thread = payload.clone();
        let server = std::thread::spawn(move || {
            for _ in 0..2 {
                let (mut stream, _) = listener.accept().unwrap();
                let mut request = Vec::new();
                let mut byte = [0u8; 1];
                while !request.ends_with(b"\r\n\r\n") {
                    if stream.read(&mut byte).unwrap() == 0 {
                        break;
                    }
                    request.push(byte[0]);
                }
                let text = String::from_utf8_lossy(&request).into_owned();
                let body = if text.contains("/extension-blocklist.json") {
                    manifest.as_bytes()
                } else {
                    payload_thread.as_bytes()
                };
                let response = format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                stream.write_all(response.as_bytes()).unwrap();
                stream.write_all(body).unwrap();
            }
        });
        std::fs::write(
            dir.join("profile.txt"),
            format!("onyx.gates.update_endpoint=http://127.0.0.1:{port}\n"),
        )
        .unwrap();
        let out = fetch_boundary(&dir, "extension-blocklist");
        assert_eq!(out.action, "installed-verified", "{out:?}");
        assert_eq!(out.reason, "installed-from-loopback-http");
        assert_eq!(out.defect, "defect-https-update-transport-missing");
        assert_eq!(
            std::fs::read_to_string(dir.join("extension-blocklist.txt")).unwrap(),
            payload
        );
        server.join().unwrap();
    }
}
