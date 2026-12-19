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

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use crate::gates::{
    assess_local_threat, classify_wallet_method, key_system_gate, probe_cdm, secure_origin,
    validate_wallet_request, wallet_error_js, wallet_response_js, CapabilityGate, CdmPlatform,
    CdmProbe, GateSettings, LocalThreatAction, LocalThreatList, PdfRasterOutcome, UpdateKind,
    UpdateOutcome, WalletMethodClass,
};
use crate::stage6_core::write_atomic_bytes;
use crate::wallet_stage5::sha256_hex;

/// سلسلة افتراضية وحيدة اليوم: لا خدمة RPC مقابلنا
/// بعد، فتبديل السلسلة بوابة لا وعد شبكة.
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

/// إعدادات البوابات من `profile.txt` البروفايل نفسه
/// الذي يقرأه المضيف؛ غياب الملف = افتراضات الأصل.
pub fn gate_settings(profile_dir: &Path) -> GateSettings {
    let text = std::fs::read_to_string(profile_dir.join("profile.txt")).unwrap_or_default();
    GateSettings::parse_profile(&text)
}

fn profile_value(profile_dir: &Path, key: &str) -> Option<String> {
    let text = std::fs::read_to_string(profile_dir.join("profile.txt")).ok()?;
    for line in text.lines() {
        if let Some((k, v)) = line.split_once('=') {
            if k.trim() == key && !v.trim().is_empty() {
                return Some(v.trim().to_string());
            }
        }
    }
    None
}

/// أصل رابط (`scheme://authority`) إن كان أصلًا
/// آمنًا صارمًا بمقياس `gates::secure_origin`؛
/// مسار/استعلام الرابط لا يدخلان الأصل ولا السجل.
pub fn origin_of_url(url: &str) -> Option<String> {
    let (scheme, rest) = url.split_once("://")?;
    let authority = rest.split(['/', '?', '#']).next()?;
    let origin = format!("{}://{}", scheme.to_ascii_lowercase(), authority);
    secure_origin(&origin).then_some(origin)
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
    let rejected = |reason: &'static str, origin: String| WalletInjection {
        js: String::new(),
        gate: CapabilityGate::BlockedByDecision,
        reason,
        origin,
    };
    if !is_main_frame {
        return rejected("wallet-subframe-not-injected", String::new());
    }
    if is_private {
        return rejected("wallet-private-not-injected", String::new());
    }
    let Some(origin) = origin_of_url(url) else {
        return rejected("wallet-origin-not-secure", String::new());
    };
    let settings = gate_settings(profile_dir);
    match settings.wallet_plan(&origin, WALLET_CHAIN_ID_HEX, WALLET_ANNOUNCE_UUID) {
        Some(plan) => WalletInjection {
            js: plan.injection_js,
            // الحقن نفسه ينفذه المضيف فورًا بعد هذا
            // القرار؛ القدرة قائمة محليًا لا PendingHost.
            gate: CapabilityGate::ReadyLocal,
            reason: "eip1193-6963-injected-by-host",
            origin,
        },
        None => rejected("wallet-provider-disabled-by-setting", origin),
    }
}

// ---------- موافقات الأصل ----------

/// موافقات محفوظة: سطر `origin<TAB>unix` لكل أصل،
/// تحليل صارم (سطر فاسد يُسقط وحده لا يفتح بابًا)،
/// سقف عدد، وكتابة ذرية 0600 عبر مسار الخزنة.
fn load_approvals(profile_dir: &Path) -> BTreeSet<String> {
    let Ok(text) = std::fs::read_to_string(profile_dir.join(APPROVALS_FILE)) else {
        return BTreeSet::new();
    };
    if text.len() > 256 * 1024 {
        return BTreeSet::new();
    }
    text.lines()
        .filter_map(|line| {
            let (origin, at) = line.split_once('\t')?;
            let at: i64 = at.trim().parse().ok()?;
            (at > 0 && secure_origin(origin.trim())).then(|| origin.trim().to_string())
        })
        .take(MAX_APPROVALS)
        .collect()
}

fn save_approvals(profile_dir: &Path, approvals: &BTreeSet<String>) -> bool {
    let now = now_unix();
    let text: String = approvals
        .iter()
        .take(MAX_APPROVALS)
        .map(|origin| format!("{origin}\t{now}\n"))
        .collect();
    write_atomic_bytes(&profile_dir.join(APPROVALS_FILE), text.as_bytes()).is_ok()
}

/// موافقات جلسة (مرة واحدة/خاصة): ذاكرة العملية
/// بمفتاح (بروفايل، أصل)، لا قرص إطلاقًا.
fn session_approvals() -> &'static Mutex<BTreeSet<(String, String, bool)>> {
    static SESSION: Mutex<BTreeSet<(String, String, bool)>> = Mutex::new(BTreeSet::new());
    &SESSION
}

fn origin_approved(profile_dir: &Path, origin: &str, is_private: bool) -> bool {
    let key = (
        profile_dir.to_string_lossy().into_owned(),
        origin.to_string(),
        is_private,
    );
    if session_approvals()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .contains(&key)
    {
        return true;
    }
    // خاصة لا تقرأ موافقات العادية المحفوظة أبدًا.
    !is_private && load_approvals(profile_dir).contains(origin)
}

fn approve_origin(profile_dir: &Path, origin: &str, remember: bool, is_private: bool) -> bool {
    if remember && !is_private {
        let mut approvals = load_approvals(profile_dir);
        if approvals.len() >= MAX_APPROVALS && !approvals.contains(origin) {
            return false;
        }
        approvals.insert(origin.to_string());
        if !save_approvals(profile_dir, &approvals) {
            return false;
        }
    }
    session_approvals()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .insert((
            profile_dir.to_string_lossy().into_owned(),
            origin.to_string(),
            is_private,
        ));
    true
}

fn revoke_origin(profile_dir: &Path, origin: &str, is_private: bool) {
    session_approvals()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .remove(&(
            profile_dir.to_string_lossy().into_owned(),
            origin.to_string(),
            is_private,
        ));
    if !is_private {
        let mut approvals = load_approvals(profile_dir);
        if approvals.remove(origin) {
            let _ = save_approvals(profile_dir, &approvals);
        }
    }
}

// ---------- طلبات معلّقة بانتظار موافقة المضيف ----------

#[derive(Debug, Clone)]
struct PendingWallet {
    id: u64,
    profile_dir: PathBuf,
    origin: String,
    browser_id: i64,
    page_request_ids: Vec<u64>,
    method: String,
    is_private: bool,
    created_unix: i64,
}

fn pending() -> &'static Mutex<Vec<PendingWallet>> {
    static PENDING: Mutex<Vec<PendingWallet>> = Mutex::new(Vec::new());
    &PENDING
}

fn next_pending_id() -> u64 {
    static NEXT: Mutex<u64> = Mutex::new(1);
    let mut guard = NEXT.lock().unwrap_or_else(|e| e.into_inner());
    let id = *guard;
    *guard += 1;
    id
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WalletHostOutcome {
    /// `respond` (js جاهز) / `prompt` (نافذة موافقة).
    pub action: &'static str,
    pub gate: CapabilityGate,
    pub reason: &'static str,
    pub origin: String,
    pub method: String,
    /// معرّف معلّق عند `prompt` وحده.
    pub pending_id: u64,
    pub browser_id: i64,
    /// سكربت رد يُنفَّذ في إطار الطلب؛ فارغ عند prompt.
    pub js: String,
}

fn respond(
    origin: String,
    method: &str,
    browser_id: i64,
    reason: &'static str,
    js: String,
) -> WalletHostOutcome {
    WalletHostOutcome {
        action: "respond",
        gate: CapabilityGate::ReadyLocal,
        reason,
        origin,
        method: method.to_string(),
        pending_id: 0,
        browser_id,
        js,
    }
}

fn accounts_js(page_id: u64, address: Option<&str>) -> String {
    let result = match address {
        Some(address) => serde_json::json!([address]).to_string(),
        None => "[]".to_string(),
    };
    wallet_response_js(page_id, &result).unwrap_or_default()
}

/// معالجة طلب مزوّد وصل المضيف. `address` من
/// محفظة مفتوحة فعلًا (يمررها المنادي من حالة
/// الخزنة) و`wallet_exists` يفرّق مقفلة عن غائبة.
/// فصلها عن حالة الخزنة يجعل منطق الموافقة قابلًا
/// لاختبار وحدة بلا مفاتيح حقيقية.
#[allow(clippy::too_many_arguments)]
pub fn wallet_host_request(
    profile_dir: &Path,
    url: &str,
    browser_id: i64,
    page_request_id: u64,
    method: &str,
    is_private: bool,
    address: Option<&str>,
    wallet_exists: bool,
) -> WalletHostOutcome {
    let origin = origin_of_url(url).unwrap_or_default();
    let error = |code: i32, message: &str, reason: &'static str| {
        respond(
            origin.clone(),
            method,
            browser_id,
            reason,
            wallet_error_js(page_request_id, code, message),
        )
    };
    if origin.is_empty() {
        return error(4100, "origin is not secure", "wallet-origin-not-secure");
    }
    if is_private {
        return error(
            4100,
            "wallet is not available in private browsing",
            "wallet-private-not-injected",
        );
    }
    let settings = gate_settings(profile_dir);
    if !settings.wallet_provider_enabled
        || settings.wallet_default_provider != crate::gates::WalletDefaultProvider::OnyxWallet
    {
        return error(
            4100,
            "ONYX RUST Wallet is disabled by setting",
            "wallet-provider-disabled-by-setting",
        );
    }
    // تصنيف TEAM10 حاكم: ممنوع/مجهول رفض فوري،
    // وparams لا تصلنا أصلًا فلا تحقق حجم هنا.
    let verdict = validate_wallet_request(&origin, method, None);
    match verdict.class {
        WalletMethodClass::Forbidden => {
            return error(4200, "method is forbidden", "wallet-method-forbidden")
        }
        WalletMethodClass::Unknown => {
            return error(-32601, "method not found", "wallet-method-unknown")
        }
        _ => {}
    }
    let approved = origin_approved(profile_dir, &origin, is_private);
    match method {
        "eth_chainId" => respond(
            origin,
            method,
            browser_id,
            "wallet-chain-id-local",
            wallet_response_js(page_request_id, &format!("\"{WALLET_CHAIN_ID_HEX}\""))
                .unwrap_or_default(),
        ),
        "net_version" => respond(
            origin,
            method,
            browser_id,
            "wallet-network-version-local",
            wallet_response_js(page_request_id, "\"1\"").unwrap_or_default(),
        ),
        "web3_clientVersion" => respond(
            origin,
            method,
            browser_id,
            "wallet-client-version-local",
            wallet_response_js(page_request_id, "\"ONYX RUST Wallet/1\"").unwrap_or_default(),
        ),
        "wallet_getCapabilities" => respond(
            origin,
            method,
            browser_id,
            "wallet-capabilities-local",
            wallet_response_js(page_request_id, "{}").unwrap_or_default(),
        ),
        "eth_accounts" => {
            // حساب يُكشف لأصل موافق عليه ومحفظة
            // مفتوحة معًا فقط؛ غير ذلك قائمة فارغة
            // كما EIP-1193، لا خطأ ولا تسريب وجود.
            let visible = if approved { address } else { None };
            respond(
                origin,
                method,
                browser_id,
                if visible.is_some() {
                    "wallet-accounts-approved"
                } else {
                    "wallet-accounts-none"
                },
                accounts_js(page_request_id, visible),
            )
        }
        "wallet_getPermissions" => {
            let result = if approved {
                match address {
                    Some(address) => serde_json::json!([{
                        "parentCapability": "eth_accounts",
                        "caveats": [{
                            "type": "restrictReturnedAccounts",
                            "value": [address]
                        }]
                    }])
                    .to_string(),
                    None => "[]".to_string(),
                }
            } else {
                "[]".to_string()
            };
            respond(
                origin,
                method,
                browser_id,
                "wallet-permissions-local",
                wallet_response_js(page_request_id, &result).unwrap_or_default(),
            )
        }
        "wallet_revokePermissions" => {
            // إلغاء يقلل الوصول وحده: بلا موافقة،
            // ويُعلم الصفحة بفراغ الحسابات فورًا.
            revoke_origin(profile_dir, &origin, is_private);
            let mut js = wallet_response_js(page_request_id, "null").unwrap_or_default();
            js.push_str("window.__onyxWalletEmit&&window.__onyxWalletEmit('accountsChanged',[]);");
            respond(origin, method, browser_id, "wallet-permissions-revoked", js)
        }
        "eth_requestAccounts" | "wallet_requestPermissions" => {
            // أصل موافق عليه ومحفظة موجودة مقفلة:
            // نافذة المضيف نفسها تفتحها بكلمة مرور،
            // فلا خطأ 4100 بلا طريق فتح (TEAM11).
            if approved && !(address.is_none() && wallet_exists) {
                return match address {
                    Some(address) => {
                        let js = if method == "wallet_requestPermissions" {
                            let result = serde_json::json!([{
                                "parentCapability": "eth_accounts",
                                "caveats": [{
                                    "type": "restrictReturnedAccounts",
                                    "value": [address]
                                }]
                            }])
                            .to_string();
                            wallet_response_js(page_request_id, &result).unwrap_or_default()
                        } else {
                            accounts_js(page_request_id, Some(address))
                        };
                        respond(origin, method, browser_id, "wallet-accounts-approved", js)
                    }
                    None => error(
                        4100,
                        if wallet_exists {
                            "wallet is locked; unlock ONYX RUST Wallet"
                        } else {
                            "no wallet yet; create one in ONYX RUST Wallet"
                        },
                        if wallet_exists {
                            "wallet-locked"
                        } else {
                            "wallet-missing"
                        },
                    ),
                };
            }
            // موافقة أصل صريحة: تعليق الطلب لنافذة
            // المضيف. تكرار نفس المتصفح/الأصل يلتحق
            // بالمعلّق نفسه فلا نوافذ متراكبة.
            let now = now_unix();
            let mut guard = pending().lock().unwrap_or_else(|e| e.into_inner());
            guard.retain(|p| now - p.created_unix <= PENDING_TTL_SECS);
            if let Some(existing) = guard.iter_mut().find(|p| {
                p.browser_id == browser_id && p.origin == origin && p.profile_dir == profile_dir
            }) {
                if !existing.page_request_ids.contains(&page_request_id) {
                    existing.page_request_ids.push(page_request_id);
                }
                return WalletHostOutcome {
                    action: "prompt",
                    gate: CapabilityGate::PendingHost,
                    reason: "wallet-origin-approval-pending",
                    origin,
                    method: method.to_string(),
                    pending_id: existing.id,
                    browser_id,
                    js: String::new(),
                };
            }
            if guard.len() >= MAX_PENDING {
                drop(guard);
                return error(
                    4001,
                    "too many pending wallet requests",
                    "wallet-pending-full",
                );
            }
            let id = next_pending_id();
            guard.push(PendingWallet {
                id,
                profile_dir: profile_dir.to_path_buf(),
                origin: origin.clone(),
                browser_id,
                page_request_ids: vec![page_request_id],
                method: method.to_string(),
                is_private,
                created_unix: now,
            });
            WalletHostOutcome {
                action: "prompt",
                gate: CapabilityGate::PendingHost,
                reason: "wallet-origin-approval-pending",
                origin,
                method: method.to_string(),
                pending_id: id,
                browser_id,
                js: String::new(),
            }
        }
        _ => {
            // قراءة RPC/توقيع/معاملة/تبديل سلسلة:
            // مصنفة معروفة لكن لا خدمة RPC مقابلنا
            // ولا سطح توقيع على params موثوقة بعد.
            // رفض صريح 4200، لا موافقة ثم فشل.
            let _ = classify_wallet_method(method);
            error(
                4200,
                "method is not available in ONYX RUST Wallet yet",
                "wallet-method-not-available-locally",
            )
        }
    }
}

/// حسم موافقة أصل من نافذة المضيف. `decision`:
/// `approve-once` / `approve-remember` / `reject`.
/// `address` بعد فتح المحفظة إن لزم (كلمة المرور
/// تُعالج عند المنادي ولا تصل هنا ولا تُسجَّل).
/// موافقة بلا عنوان (مقفلة/غائبة) لا تسجل أصلًا
/// وترفض 4100، فلا موافقة صامتة لحساب مستقبلي.
pub fn wallet_host_resolve(
    profile_dir: &Path,
    pending_id: u64,
    decision: &str,
    address: Option<&str>,
    wallet_exists: bool,
) -> WalletHostOutcome {
    let now = now_unix();
    let entry = {
        let mut guard = pending().lock().unwrap_or_else(|e| e.into_inner());
        guard.retain(|p| now - p.created_unix <= PENDING_TTL_SECS);
        let pos = guard
            .iter()
            .position(|p| p.id == pending_id && p.profile_dir == profile_dir);
        pos.map(|pos| guard.remove(pos))
    };
    let Some(entry) = entry else {
        return WalletHostOutcome {
            action: "respond",
            gate: CapabilityGate::BlockedByDecision,
            reason: "wallet-pending-unknown-or-expired",
            origin: String::new(),
            method: String::new(),
            pending_id: 0,
            browser_id: 0,
            js: String::new(),
        };
    };
    let resolve_all = |make: &dyn Fn(u64) -> String| -> String {
        entry
            .page_request_ids
            .iter()
            .map(|id| make(*id))
            .collect::<Vec<_>>()
            .join("")
    };
    if decision == "reject" {
        let js = resolve_all(&|id| wallet_error_js(id, 4001, "user rejected the request"));
        return respond(
            entry.origin,
            &entry.method,
            entry.browser_id,
            "wallet-origin-rejected-by-user",
            js,
        );
    }
    if decision != "approve-once" && decision != "approve-remember" {
        let js = resolve_all(&|id| wallet_error_js(id, 4001, "user rejected the request"));
        return respond(
            entry.origin,
            &entry.method,
            entry.browser_id,
            "wallet-decision-invalid",
            js,
        );
    }
    let Some(address) = address else {
        let js = resolve_all(&|id| {
            wallet_error_js(
                id,
                4100,
                if wallet_exists {
                    "wallet is locked; unlock ONYX RUST Wallet"
                } else {
                    "no wallet yet; create one in ONYX RUST Wallet"
                },
            )
        });
        return respond(
            entry.origin,
            &entry.method,
            entry.browser_id,
            if wallet_exists {
                "wallet-locked"
            } else {
                "wallet-missing"
            },
            js,
        );
    };
    if !approve_origin(
        profile_dir,
        &entry.origin,
        decision == "approve-remember",
        entry.is_private,
    ) {
        let js = resolve_all(&|id| wallet_error_js(id, 4100, "approval could not be saved"));
        return respond(
            entry.origin,
            &entry.method,
            entry.browser_id,
            "wallet-approval-save-failed",
            js,
        );
    }
    let mut js = resolve_all(&|id| {
        if entry.method == "wallet_requestPermissions" {
            let result = serde_json::json!([{
                "parentCapability": "eth_accounts",
                "caveats": [{
                    "type": "restrictReturnedAccounts",
                    "value": [address]
                }]
            }])
            .to_string();
            wallet_response_js(id, &result).unwrap_or_default()
        } else {
            accounts_js(id, Some(address))
        }
    });
    js.push_str(&format!(
        "window.__onyxWalletEmit&&window.__onyxWalletEmit('accountsChanged',{});",
        serde_json::json!([address])
    ));
    js.push_str(&format!(
        "window.__onyxWalletEmit&&window.__onyxWalletEmit('connect',{});",
        serde_json::json!({"chainId": WALLET_CHAIN_ID_HEX})
    ));
    respond(
        entry.origin,
        &entry.method,
        entry.browser_id,
        if decision == "approve-remember" {
            "wallet-origin-approved-remembered"
        } else {
            "wallet-origin-approved-once"
        },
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
/// وWidevine بفحص CDM محلي حقيقي + إعداد موافقة.
/// موجود وموافق عليه يبقى `PendingHost`: رؤوس CEF
/// الحالية بلا API تسجيل Widevine، ومحدّث مكوّنات
/// Chromium وجهته Google فلا يُستدعى (بند 25).
pub fn drm_boundary(profile_dir: &Path, origin: &str, key_system: &str) -> BoundaryOutcome {
    if key_system_gate(key_system) == CapabilityGate::BlockedByDecision {
        return boundary(
            "blocked",
            CapabilityGate::BlockedByDecision,
            "drm-key-system-unsupported",
            "defect-drm-key-system-unsupported",
            vec![("origin", origin.to_string())],
        );
    }
    let settings = gate_settings(profile_dir);
    let probe = probe_cdm(profile_dir, CdmPlatform::current());
    let (cdm_state, version) = match &probe {
        CdmProbe::PresentUnverified { version, .. } => ("present-unverified", version.clone()),
        CdmProbe::Absent { .. } => ("absent", String::new()),
        CdmProbe::Invalid { reason, .. } => (*reason, String::new()),
    };
    let fields = vec![
        ("origin", origin.to_string()),
        ("cdm", cdm_state.to_string()),
        ("cdm_version", version),
        (
            "widevine_opted_in",
            (settings.widevine_opted_in as i32).to_string(),
        ),
    ];
    if !settings.widevine_opted_in {
        return boundary(
            if settings.ask_widevine_install {
                "show-opt-in-prompt"
            } else {
                "blocked"
            },
            CapabilityGate::PendingHost,
            "drm-widevine-opt-in-required",
            "defect-cdm-fetch-license-service-missing",
            fields,
        );
    }
    match probe {
        CdmProbe::PresentUnverified { .. } => boundary(
            "play-pending-cdm-register",
            CapabilityGate::PendingHost,
            "cdm-present-not-registered-by-host",
            crate::gates::CDM_PRESENT_DEFECT,
            fields,
        ),
        CdmProbe::Absent { .. } => boundary(
            "needs-own-service",
            CapabilityGate::NeedsOwnService,
            "cdm-absent-fetch-needs-license-service",
            "defect-cdm-fetch-license-service-missing",
            fields,
        ),
        CdmProbe::Invalid { reason, .. } => boundary(
            "blocked",
            CapabilityGate::NeedsOwnService,
            reason,
            "defect-cdm-fetch-license-service-missing",
            fields,
        ),
    }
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
    let path_text = match path_text.strip_prefix("localhost") {
        Some(rest) if rest.starts_with('/') => rest,
        _ if path_text.starts_with('/') => path_text,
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
    let decoded = percent_decode_path(path_text);
    let path = Path::new(&decoded);
    let Ok(bytes) = std::fs::read(path) else {
        return boundary(
            "rejected",
            CapabilityGate::BlockedByDecision,
            "pdf-file-unreadable",
            "defect-bundled-pdf-engine-missing",
            vec![],
        );
    };
    if bytes.len() > 64 * 1024 * 1024 {
        return boundary(
            "rejected",
            CapabilityGate::BlockedByDecision,
            "pdf-file-oversize",
            "defect-bundled-pdf-engine-missing",
            vec![],
        );
    }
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

fn percent_decode_path(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).unwrap_or("");
            if let Ok(value) = u8::from_str_radix(hex, 16) {
                out.push(value);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// قائمة تهديد محلية من البروفايل إن وُجدت وسليمة؛
/// فاسدة = لا قائمة مع سبب، لا قائمة نصف مقروءة.
pub fn load_threat_list(profile_dir: &Path) -> (Option<LocalThreatList>, &'static str) {
    let Ok(text) = std::fs::read_to_string(profile_dir.join("threat-list.txt")) else {
        return (None, "threat-list-absent");
    };
    match LocalThreatList::parse(&text) {
        Ok(list) => (Some(list), "threat-list-loaded"),
        Err(reason) => (None, reason),
    }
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
    if !real.starts_with(&dir_real) {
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
    // محتوى بحد 64MiB للبصمة/السحر (حكم على خيط
    // واجهة المضيف فلا قراءة/بصمة غير محدودة)؛ أكبر منه حكم
    // بلا محتوى (مضيف/اسم) مع سبب صريح لا سماح.
    let content = match std::fs::metadata(&real) {
        Ok(meta) if meta.len() <= 64 * 1024 * 1024 => std::fs::read(&real).ok(),
        _ => None,
    };
    let (list, list_reason) = load_threat_list(profile_dir);
    let verdict = assess_local_threat(url, filename, content.as_deref(), list.as_ref(), now_unix());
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
            let quarantine = real.with_extension(format!(
                "{}.onyx-blocked",
                real.extension()
                    .map(|e| e.to_string_lossy().into_owned())
                    .unwrap_or_else(|| "bin".to_string())
            ));
            let quarantined = std::fs::rename(&real, &quarantine).is_ok();
            let mut fields = fields;
            fields.push((
                "quarantine",
                if quarantined {
                    quarantine.to_string_lossy().into_owned()
                } else {
                    String::new()
                },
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
/// `onyx.gates.update_endpoint` تُتحقق ولا تُجلب
/// شبكيًا) تمر بخط TEAM10 كاملًا وتثبّت فعلًا.
/// بلا ضبط = بوابة خدمة مقابلنا صريحة، لا وجهة
/// Brave/Google ولا نقل شبكي مخترع.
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
    let (Some(endpoint), Some(mirror)) = (endpoint, mirror) else {
        return boundary(
            "needs-own-service",
            CapabilityGate::NeedsOwnService,
            "no-own-service-endpoint-or-mirror",
            defect,
            vec![("kind", kind.label().to_string())],
        );
    };
    // مانيفست كل نوع بمسار ثابت تحت الوجهة المضبوطة.
    let manifest_url = format!("{}/{}.json", endpoint.trim_end_matches('/'), kind.label());
    let settings = gate_settings(profile_dir);
    let mut transport = crate::gates::LocalDirTransport {
        root: PathBuf::from(mirror),
    };
    let outcome = settings.fetch_update(
        kind,
        Some(&manifest_url),
        Some(&mut transport),
        profile_dir,
        now_unix(),
    );
    match outcome {
        UpdateOutcome::Installed {
            version,
            payload_sha256,
            gate,
            ..
        } => boundary(
            "installed-verified",
            gate,
            "installed-from-local-mirror",
            "defect-network-update-transport-missing",
            vec![
                ("kind", kind.label().to_string()),
                ("version", version),
                ("sha256", payload_sha256),
            ],
        ),
        UpdateOutcome::UpToDate { version, gate, .. } => boundary(
            "up-to-date-verified",
            gate,
            "up-to-date-from-local-mirror",
            "defect-network-update-transport-missing",
            vec![("kind", kind.label().to_string()), ("version", version)],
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
    let drm = drm_boundary(profile_dir, "", "com.widevine.alpha");
    let (list, list_reason) = load_threat_list(profile_dir);
    let threat_gate = if settings.download_protection_enabled() {
        CapabilityGate::ReadyLocal
    } else {
        CapabilityGate::BlockedByDecision
    };
    let wallet_on = settings.wallet_provider_enabled
        && settings.wallet_default_provider == crate::gates::WalletDefaultProvider::OnyxWallet;
    let pdf_renderer = crate::gates::find_system_pdf_renderer().is_some();
    let mirror = profile_value(profile_dir, "onyx.gates.update_mirror_dir").is_some()
        && profile_value(profile_dir, "onyx.gates.update_endpoint").is_some();
    let lines = [
        ("cdm-widevine", drm.gate, drm.reason, drm.defect),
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
            if mirror {
                CapabilityGate::ReadyLocal
            } else {
                CapabilityGate::NeedsOwnService
            },
            if mirror {
                "local-mirror-configured"
            } else {
                "no-own-service-endpoint-or-mirror"
            },
            if mirror {
                "defect-network-update-transport-missing"
            } else {
                "defect-lists-components-service-missing"
            },
        ),
        (
            "psst-update",
            if mirror && settings.psst_enabled {
                CapabilityGate::ReadyLocal
            } else if !settings.psst_enabled {
                CapabilityGate::BlockedByDecision
            } else {
                CapabilityGate::NeedsOwnService
            },
            if mirror {
                "local-mirror-configured"
            } else {
                "no-own-service-endpoint-or-mirror"
            },
            if mirror {
                "defect-network-update-transport-missing"
            } else {
                "defect-psst-update-service-missing"
            },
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
        assert_eq!(out.defect, "defect-cdm-fetch-license-service-missing");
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
}
