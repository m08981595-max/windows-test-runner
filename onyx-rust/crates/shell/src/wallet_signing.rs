//! TEAM12-WALLET — توقيع وRPC وحقن إطارات فرعية آمن
//! لمزوّد ONYX RUST Wallet، من مرجع Brave حرفيًا قدر
//! الإمكان (`reference/brave-core` ‏1.104.1):
//!
//! - حقن الإطار الفرعي بقاعدة
//!   `BraveWalletRenderFrameObserver::CanCreateProviders`
//!   (`renderer/brave_wallet/brave_wallet_render_frame_observer.cc`):
//!   أصل صالح غير مبهم (`IsValidDappOrigin`: http/https
//!   غير opaque)، سياق آمن، ولا مزوّد لإطار فرعي عبر
//!   الأصل عن الإطار الرئيسي الأعلى
//!   (`IsCrossOriginToOutermostMainFrame`)؛ نفس الأصل
//!   وحده يُحقن. عندنا السياق الآمن أشد: https أو
//!   loopback http بمقياس `gates::secure_origin`
//!   القائم، والخاصة بلا حقن كما TEAM11، والأصل
//!   المبهم (sandbox بلا allow-same-origin) يرفضه
//!   المضيف بفحص `location.origin` في العارض.
//! - params تصل المضيف عبر قناة native منسوبة للإطار
//!   الطالب نفسه (رسالة عملية CEF من العارض، والأصل
//!   من إطار المتصفح لا نص صفحة) — مقابل Mojo عند
//!   Brave حيث الأصل من `RenderFrameHost`. صفحة تستطيع
//!   طلب التوقيع لنفسها فقط، وكل توقيع/معاملة بموافقة
//!   نافذة مضيف تعرض الأصل والملخص، كما لوحة Brave
//!   (`AddSignMessageRequest`/`AddUnapprovedEvmDappTransaction`
//!   ثم `ShowPanel(dapp_origin_)`).
//! - طرق تتطلب تفاعلًا (`kMethodsRequireInteraction`)
//!   تُرفض من تبويب غير نشط بـ`-32002` كما
//!   `CommonRequestOrSendAsync`؛ وحساب غير موافق عليه
//!   للأصل يُرفض `4100` كما
//!   `FindAuthenticatedAccountByAddress`؛ ورفض
//!   المستخدم `4001`، وغير المدعوم `4200`، وغير
//!   الصالح `-32602` (رموز `brave_wallet.mojom`).
//! - `personal_sign` بتحليل
//!   `ParsePersonalSignParams` نفسه (ترتيب معكوس،
//!   قبول الترتيب الخاطئ إن كان العنوان في الأول،
//!   تطبيع hex) وتوقيع EIP-191 على البايتات، ورفض
//!   بنية typed-data فيه كما الأصل. `eth_sign` يبقى
//!   ممنوعًا `4200` بقرار TEAM10 القائم رغم أن Brave
//!   يوقّعه بلوحة — عيب مطابقة صريح لا صامت.
//! - `eth_signTypedData_v4` ‏(EIP-712) ببصمة
//!   `0x1901‖domainSeparator‖hashStruct` ورفض نطاق
//!   سلسلة غير سلسلتنا؛ v3/v1 بوابة `4200` صريحة.
//! - RPC قراءة ومعاملة: لا وجهة Brave ولا مفتاحها
//!   (SPEC بند 25)؛ نقطة RPC واحدة يضبطها المستخدم
//!   في بروفايله (`onyx.wallet.rpc_url`، https أو
//!   loopback http، بلا اعتماد في الرابط) وينفذها
//!   المضيف بشبكة Chromium (TLS) بمواصفة من هنا،
//!   والرد يُتحقق منه هنا (حالة/معرّف/نتيجة أو خطأ)
//!   قبل أي عرض على الصفحة. بلا نقطة مضبوطة رفض
//!   `4200` صريح. طرق قراءة بقائمة سماح فقط؛ مجهول
//!   لا يُمرَّر أعمى كما يفعل Brave مع عقدته.
//! - `eth_sendTransaction`: موافقة نافذة على ملخص
//!   المعاملة أولًا، ثم تحقق سلسلة النقطة `0x1`
//!   وnonce وسعر غاز من RPC، وتوقيع legacy ‏EIP-155
//!   محليًا بالمفتاح المفتوح، ثم `eth_sendRawTransaction`
//!   وبصمة المعاملة للصفحة. سلسلة وحيدة اليوم
//!   (`0x1`)؛ تبديل لغيرها `4902` وإضافة سلسلة
//!   بوابة `4200` حتى سجل شبكات مقابلنا.
//!
//! لا مفاتيح ولا أسرار هنا: المفتاح في حالة خزنة
//! `pages_stage45` وحدها، وكلمة المرور تمر مرة
//! واحدة لفتحها ولا تُحفظ ولا تُسجَّل، وparams
//! والرسائل والتوقيعات ونقطة RPC لا تدخل سجلًا.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde_json::{json, Value};

use crate::gates::{secure_origin, wallet_error_js, wallet_response_js, CapabilityGate};
use crate::host_gates::{
    gate_settings, origin_of_url, wallet_injection, wallet_origin_approved, WalletInjection,
};
use crate::wallet_stage5::{keccak256, LegacyTx};

const MAX_PARAMS_BYTES: usize = 64 * 1024;
const MAX_RPC_RESPONSE_BYTES: usize = 1024 * 1024;
const MAX_RESULT_BYTES: usize = 256 * 1024;
const MAX_PENDING_SIGN: usize = 16;
const MAX_PENDING_RPC: usize = 32;
const PENDING_TTL_SECS: i64 = 180;
pub const RPC_URL_PROFILE_KEY: &str = "onyx.wallet.rpc_url";
pub const CHAIN_ID_PROFILE_KEY: &str = "onyx.wallet.chain_id";

fn now_unix() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

// ---------- حقن إطار فرعي (CanCreateProviders) ----------

/// غلاف قناة native يُلصق بعد سكربت المزوّد القائم
/// (TEAM11): يستبدل `request` وحده بطلب يحمل params
/// للمضيف عبر الدالة native المنسوبة للإطار، ويبقي
/// خريطة المعلّق ورد المضيف كما هما. معرّفات فوق
/// 2^40 حتى لا تصطدم بعدّاد المزوّد الأصلي. غياب
/// الدالة native = بقاء سلوك console القديم (طلب
/// بلا params يُرفض توقيعه عند المضيف، فشل مغلق).
const NATIVE_WRAPPER_JS: &str = r#";(function(){try{
 var p=window.__onyxWalletProvider;
 if(!p||typeof window.__onyxWalletNativeRequest!=='function')return;
 var nextId=1099511627776;
 p.request=function(args){
  if(!args||typeof args.method!=='string'||!args.method||args.method.length>64)
   return Promise.reject({code:-32602,message:'invalid request'});
  var id=nextId++;
  var paramsJson='null';
  try{paramsJson=JSON.stringify(args.params===undefined?null:args.params);}
  catch(e){return Promise.reject({code:-32602,message:'invalid params'});}
  if(paramsJson===undefined)paramsJson='null';
  return new Promise(function(resolve,reject){
   window.__onyxWalletPending.set(id,{resolve:resolve,reject:reject,method:args.method});
   try{window.__onyxWalletNativeRequest(String(id),args.method,paramsJson);}
   catch(e){window.__onyxWalletPending.delete(id);
    reject({code:-32603,message:'wallet channel unavailable'});}
  });
 };
}catch(e){}})();
"#;

/// قرار حقن TEAM12: قاعدة Brave للإطار الفرعي فوق
/// قرار TEAM11 القائم (إعداد مزوّد/خاصة/أصل آمن).
/// `main_frame_url` رابط الإطار الرئيسي الأعلى كما
/// يراه العارض؛ مجهول/غير آمن مع إطار فرعي = رفض
/// مغلق. `opaque_origin` من `location.origin` في
/// العارض (`"null"` لمبهم sandbox).
pub fn wallet_injection2(
    profile_dir: &Path,
    url: &str,
    is_main_frame: bool,
    main_frame_url: &str,
    is_private: bool,
    opaque_origin: bool,
) -> WalletInjection {
    let rejected = |reason: &'static str| WalletInjection {
        js: String::new(),
        gate: CapabilityGate::BlockedByDecision,
        reason,
        origin: String::new(),
    };
    if opaque_origin {
        return rejected("wallet-opaque-origin");
    }
    if !is_main_frame {
        // Brave: لا مزوّد لإطار فرعي عبر الأصل عن
        // الرئيسي الأعلى؛ نفس الأصل وحده يمر.
        let Some(frame_origin) = origin_of_url(url) else {
            return rejected("wallet-origin-not-secure");
        };
        let Some(main_origin) = origin_of_url(main_frame_url) else {
            return rejected("wallet-subframe-cross-origin");
        };
        if frame_origin != main_origin {
            return rejected("wallet-subframe-cross-origin");
        }
    }
    // Brave: لا حقن قبل إنشاء محفظة أصلًا
    // (`can_install_providers` في brave_renderer_updater).
    if !crate::pages_stage45::wallet_exists(profile_dir) {
        return rejected("wallet-not-created");
    }
    let mut outcome = wallet_injection(profile_dir, url, true, is_private);
    if !outcome.js.is_empty() {
        let chain_hex = chain_id_hex(selected_chain_id(profile_dir));
        outcome.js = outcome
            .js
            .replace("chainId:'0x1'", &format!("chainId:'{chain_hex}'"))
            .replace("parseInt('0x1',16)", &format!("parseInt('{chain_hex}',16)"));
        outcome.js.push_str(NATIVE_WRAPPER_JS);
        outcome.reason = if is_main_frame {
            "eip1193-6963-injected-by-host"
        } else {
            "eip1193-6963-injected-same-origin-subframe"
        };
    }
    outcome
}

// ---------- نتيجة موحدة للمضيف ----------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WalletSignOutcome {
    /// `respond` (js) / `prompt` (نافذة موافقة توقيع)
    /// / `rpc` (المضيف ينفذ POST بشبكة Chromium).
    pub action: &'static str,
    pub gate: CapabilityGate,
    pub reason: &'static str,
    pub origin: String,
    pub method: String,
    pub pending_id: u64,
    pub browser_id: i64,
    pub frame_id: String,
    /// js رد عند `respond`، جسم JSON-RPC عند `rpc`.
    pub payload: String,
    /// ملخص نافذة الموافقة عند `prompt` (نص عادي
    /// متعدد الأسطر؛ المضيف يعرضه ولا يسجّله).
    pub prompt_summary: String,
    /// نقطة RPC عند `rpc` وحده؛ لا تُسجَّل أبدًا
    /// (قد تحمل مفتاح خدمة المستخدم في مسارها).
    pub rpc_endpoint: String,
    pub rpc_id: u64,
}

#[allow(clippy::too_many_arguments)]
fn outcome(
    action: &'static str,
    reason: &'static str,
    origin: String,
    method: &str,
    browser_id: i64,
    frame_id: &str,
    payload: String,
) -> WalletSignOutcome {
    WalletSignOutcome {
        action,
        gate: if action == "respond" {
            CapabilityGate::ReadyLocal
        } else {
            CapabilityGate::PendingHost
        },
        reason,
        origin,
        method: method.to_string(),
        pending_id: 0,
        browser_id,
        frame_id: frame_id.to_string(),
        payload,
        prompt_summary: String::new(),
        rpc_endpoint: String::new(),
        rpc_id: 0,
    }
}

struct Ctx {
    dir: PathBuf,
    origin: String,
    browser_id: i64,
    frame_id: String,
    page_id: u64,
    method: String,
}

impl Ctx {
    fn error(&self, code: i32, message: &str, reason: &'static str) -> WalletSignOutcome {
        outcome(
            "respond",
            reason,
            self.origin.clone(),
            &self.method,
            self.browser_id,
            &self.frame_id,
            wallet_error_js(self.page_id, code, message),
        )
    }
    fn result(&self, result_json: &str, reason: &'static str) -> WalletSignOutcome {
        outcome(
            "respond",
            reason,
            self.origin.clone(),
            &self.method,
            self.browser_id,
            &self.frame_id,
            wallet_response_js(self.page_id, result_json).unwrap_or_default(),
        )
    }
}

// ---------- أدوات hex/كمية/عنوان ----------

fn hex_bytes(text: &str) -> Option<Vec<u8>> {
    let body = text
        .strip_prefix("0x")
        .or_else(|| text.strip_prefix("0X"))?;
    if body.len() % 2 != 0 || !body.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let mut out = Vec::with_capacity(body.len() / 2);
    let bytes = body.as_bytes();
    for pair in bytes.as_chunks::<2>().0 {
        out.push(u8::from_str_radix(std::str::from_utf8(pair).ok()?, 16).ok()?);
    }
    Some(out)
}

fn to_hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn is_valid_address(text: &str) -> bool {
    text.len() == 42 && text.starts_with("0x") && text[2..].bytes().all(|b| b.is_ascii_hexdigit())
}

/// كمية Ethereum ‏(`0x` + hex بلا صفر قائد إلا
/// الصفر نفسه) إلى u128؛ فوق ذلك رفض مغلق صريح
/// (حدّنا المعلن: قيمة/غاز فوق u128 لا يُوقَّع).
fn parse_quantity_u128(text: &str) -> Option<u128> {
    let body = text.strip_prefix("0x")?;
    if body.is_empty()
        || body.len() > 32
        || !body.bytes().all(|b| b.is_ascii_hexdigit())
        || (body.len() > 1 && body.starts_with('0'))
    {
        return None;
    }
    u128::from_str_radix(body, 16).ok()
}

fn parse_quantity_u64(text: &str) -> Option<u64> {
    let value = parse_quantity_u128(text)?;
    u64::try_from(value).ok()
}

fn sanitize_preview(text: &str, max_chars: usize) -> String {
    let mut out: String = text
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .take(max_chars)
        .collect();
    if text.chars().count() > max_chars {
        out.push('…');
    }
    out
}

fn message_preview(bytes: &[u8]) -> String {
    // TEAM13: اقتطاع العرض صريح دائمًا مع بصمة
    // الرسالة الكاملة، فلا موافقة على ما لم يُعرض
    // بلا علم (نافذة المضيف تعرض الملخص كما هو).
    let digest = to_hex(&keccak256(bytes));
    match std::str::from_utf8(bytes) {
        Ok(text)
            if !text
                .chars()
                .any(|c| c.is_control() && c != '\n' && c != '\t') =>
        {
            if text.chars().count() <= 640 {
                sanitize_preview(text, 640)
            } else {
                format!(
                    "{}\n[display truncated: {} bytes total, keccak256 0x{}]",
                    sanitize_preview(text, 640),
                    bytes.len(),
                    digest
                )
            }
        }
        _ if bytes.len() <= 48 => format!("0x{}", to_hex(bytes)),
        _ => format!(
            "0x{}…\n[display truncated: {} bytes total, keccak256 0x{}]",
            to_hex(&bytes[..48]),
            bytes.len(),
            digest
        ),
    }
}

// ---------- نقطة RPC مضبوطة من المستخدم ----------

/// قيمة مفتاح من `profile.txt` (آخر قيمة تفوز).
fn profile_value(profile_dir: &Path, key: &str) -> Option<String> {
    let text = std::fs::read_to_string(profile_dir.join("profile.txt")).ok()?;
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

/// سلسلة مختارة: افتراض Brave هو Ethereum mainnet
/// (`GetDefaultSelectedNetworks`)، والتبديل محفوظ
/// في البروفايل عندنا لا عند Brave.
pub fn selected_chain_id(profile_dir: &Path) -> u64 {
    profile_value(profile_dir, CHAIN_ID_PROFILE_KEY)
        .and_then(|value| value.parse::<u64>().ok())
        .filter(|chain| *chain > 0)
        .unwrap_or(1)
}

pub fn chain_id_hex(chain_id: u64) -> String {
    format!("0x{chain_id:x}")
}

/// تحقق نقطة RPC: https لأي مضيف، وhttp لـloopback
/// فقط، بلا userinfo ولا fragment ولا مسافة/تحكم.
/// لا افتراضي ولا وجهة Brave/Google عندنا أبدًا.
pub fn validate_rpc_endpoint(endpoint: &str) -> bool {
    if endpoint.len() > 2048
        || endpoint
            .chars()
            .any(|c| c.is_whitespace() || c.is_control())
        || endpoint.contains('#')
    {
        return false;
    }
    let Some((scheme, rest)) = endpoint.split_once("://") else {
        return false;
    };
    if scheme != "https" && scheme != "http" {
        return false;
    }
    let Some(authority) = rest.split(['/', '?']).next() else {
        return false;
    };
    // TEAM13: ‏% في السلطة قد يفكّه Chromium لمضيف
    // آخر غير المعروض؛ و\ يخلط المسار بالسلطة.
    if authority.is_empty()
        || authority.contains('@')
        || authority.contains('%')
        || authority.contains('\\')
    {
        return false;
    }
    secure_origin(&format!("{scheme}://{authority}"))
}

/// نقطة RPC لسلسلة: `onyx.wallet.rpc_url.<chain>`
/// أولًا، وللسلسلة 1 المفتاح العام
/// `onyx.wallet.rpc_url` أيضًا. تُعاد للمضيف وحده
/// ولا تُسجَّل (قد تحمل مفتاح خدمة المستخدم).
pub fn rpc_endpoint_for_chain(profile_dir: &Path, chain_id: u64) -> Option<String> {
    let endpoint = profile_value(profile_dir, &format!("{RPC_URL_PROFILE_KEY}.{chain_id}"))
        .or_else(|| {
            (chain_id == 1)
                .then(|| profile_value(profile_dir, RPC_URL_PROFILE_KEY))
                .flatten()
        })?;
    validate_rpc_endpoint(&endpoint).then_some(endpoint)
}

/// نقطة RPC للسلسلة المختارة حاليًا.
pub fn configured_rpc_endpoint(profile_dir: &Path) -> Option<String> {
    rpc_endpoint_for_chain(profile_dir, selected_chain_id(profile_dir))
}

/// كتابة مفاتيح بروفايل ذرية مع حفظ بقية الأسطر
/// (أسطر المضيف المجهولة عنده تُدمج عند حفظه).
fn set_profile_values(profile_dir: &Path, values: &[(&str, &str)]) -> bool {
    let path = profile_dir.join("profile.txt");
    let text = std::fs::read_to_string(&path).unwrap_or_default();
    let mut lines: Vec<String> = text
        .lines()
        .filter(|line| {
            let key = line.split('=').next().unwrap_or("").trim();
            !values.iter().any(|(k, _)| *k == key)
        })
        .map(str::to_string)
        .collect();
    for (key, value) in values {
        lines.push(format!("{key}={value}"));
    }
    let mut out = lines.join("\n");
    out.push('\n');
    crate::stage6_core::write_atomic_bytes(&path, out.as_bytes()).is_ok()
}

/// ضبط نقطة RPC لسلسلة (إعدادات المحفظة أو موافقة
/// `wallet_addEthereumChain`) وتبديل اختياري لها.
pub fn save_rpc_config(profile_dir: &Path, chain_id: u64, endpoint: &str, activate: bool) -> bool {
    if chain_id == 0 || !validate_rpc_endpoint(endpoint) {
        return false;
    }
    let key = format!("{RPC_URL_PROFILE_KEY}.{chain_id}");
    let chain_text = chain_id.to_string();
    let mut values: Vec<(&str, &str)> = vec![(&key, endpoint)];
    if chain_id == 1 {
        values.push((RPC_URL_PROFILE_KEY, endpoint));
    }
    if activate {
        values.push((CHAIN_ID_PROFILE_KEY, &chain_text));
    }
    set_profile_values(profile_dir, &values)
}

/// تبديل السلسلة المختارة: سلسلة 1 دائمًا، وغيرها
/// بنقطة RPC مضبوطة وحده (لا نقاط Brave عندنا).
pub fn set_selected_chain(profile_dir: &Path, chain_id: u64) -> bool {
    if chain_id == 0 || (chain_id != 1 && rpc_endpoint_for_chain(profile_dir, chain_id).is_none()) {
        return false;
    }
    set_profile_values(
        profile_dir,
        &[(CHAIN_ID_PROFILE_KEY, &chain_id.to_string())],
    )
}

// ---------- طلبات معلّقة ----------

#[derive(Debug, Clone)]
struct ParsedTx {
    /// سلسلة لحظة الموافقة: تبديل لاحق لا يعيد
    /// توجيه معاملة وافق عليها المستخدم لسلسلة أخرى
    /// (TEAM13: كان التوقيع يقرأ المختارة لحظته).
    chain_id: u64,
    from: String,
    to: String,
    value_wei: u128,
    gas_limit: u64,
    gas_price_wei: Option<u128>,
    data_hex: String,
    nonce: Option<u64>,
}

#[derive(Debug, Clone)]
enum SignKind {
    PersonalSign { address: String, message: Vec<u8> },
    TypedData { address: String, digest: [u8; 32] },
    SendTx { tx: ParsedTx },
    SwitchChain { chain_id: u64 },
    AddChain { chain_id: u64, rpc_url: String },
}

#[derive(Debug, Clone)]
struct PendingSign {
    id: u64,
    dir: PathBuf,
    origin: String,
    browser_id: i64,
    frame_id: String,
    page_id: u64,
    method: String,
    kind: SignKind,
    created_unix: i64,
}

#[derive(Debug, Clone)]
enum RpcState {
    ReadOnly,
    RawTx,
    TxChain { tx: ParsedTx },
    TxNonce { tx: ParsedTx },
    TxGasPrice { tx: ParsedTx, nonce: u64 },
    TxSend,
}

#[derive(Debug, Clone)]
struct PendingRpc {
    id: u64,
    dir: PathBuf,
    origin: String,
    browser_id: i64,
    frame_id: String,
    page_id: u64,
    method: String,
    state: RpcState,
    created_unix: i64,
}

fn pending_signs() -> &'static Mutex<Vec<PendingSign>> {
    static PENDING: Mutex<Vec<PendingSign>> = Mutex::new(Vec::new());
    &PENDING
}
fn pending_rpcs() -> &'static Mutex<Vec<PendingRpc>> {
    static PENDING: Mutex<Vec<PendingRpc>> = Mutex::new(Vec::new());
    &PENDING
}
fn next_id() -> u64 {
    static NEXT: Mutex<u64> = Mutex::new(1);
    let mut guard = NEXT.lock().unwrap_or_else(|e| e.into_inner());
    let id = *guard;
    *guard += 1;
    id
}

/// طرق يعالجها هذا السطح؛ غيرها يبقى لمسار TEAM11
/// (`host_gates`) كما هو.
pub fn is_signing_or_rpc_method(method: &str) -> bool {
    matches!(
        method,
        "personal_sign"
            | "eth_signTypedData"
            | "eth_signTypedData_v3"
            | "eth_signTypedData_v4"
            | "eth_sendTransaction"
            | "eth_sendRawTransaction"
            | "eth_sign"
            | "eth_signTransaction"
            | "personal_ecRecover"
            | "wallet_switchEthereumChain"
            | "wallet_addEthereumChain"
            | "wallet_watchAsset"
            | "wallet_sendCalls"
            | "wallet_getCallsStatus"
            | "eth_blockNumber"
            | "eth_gasPrice"
            | "eth_maxPriorityFeePerGas"
            | "eth_getBalance"
            | "eth_getCode"
            | "eth_getTransactionCount"
            | "eth_getTransactionByHash"
            | "eth_getTransactionReceipt"
            | "eth_call"
            | "eth_estimateGas"
            | "eth_feeHistory"
            | "eth_getBlockByNumber"
            | "eth_getBlockByHash"
            | "eth_getLogs"
            | "eth_chainId"
            | "net_version"
    )
}

fn requires_interaction(method: &str) -> bool {
    // kMethodsRequireInteraction في Brave (+ تبديل/
    // إضافة سلسلة ومراقبة أصل عنده؛ sendCalls عندنا
    // بوابة على أي حال).
    matches!(
        method,
        "personal_sign"
            | "eth_signTypedData_v3"
            | "eth_signTypedData_v4"
            | "eth_sendTransaction"
            | "eth_sign"
            | "eth_signTransaction"
            | "personal_ecRecover"
            | "wallet_switchEthereumChain"
            | "wallet_addEthereumChain"
            | "wallet_watchAsset"
    )
}

fn parse_params(params_json: &str) -> Option<Vec<Value>> {
    if params_json.len() > MAX_PARAMS_BYTES {
        return None;
    }
    match serde_json::from_str::<Value>(params_json).ok()? {
        Value::Array(items) => Some(items),
        Value::Object(map) => Some(vec![Value::Object(map)]),
        Value::Null => Some(Vec::new()),
        _ => None,
    }
}

// ---------- personal_sign: ParsePersonalSignParams ----------

/// تحليل Brave نفسه: `[message, address]` وزيادة
/// مقبولة، وتبديل إن كان العنوان في الأول صالحًا
/// والثاني لا، وتطبيع رسالة hex/نص إلى بايتات.
/// بنية typed-data في الرسالة تُرفض `-32602` كما
/// `IsTypedDataStructure` عند الأصل (تقريب معلن:
/// كائن JSON فيه types وprimaryType).
fn parse_personal_sign(params: &[Value]) -> Result<(String, Vec<u8>), i32> {
    if params.len() < 2 {
        return Err(4200);
    }
    let (Some(message_str), Some(address_str)) = (params[0].as_str(), params[1].as_str()) else {
        return Err(4200);
    };
    let (message_str, address_str) =
        if !is_valid_address(address_str) && is_valid_address(message_str) {
            (address_str, message_str)
        } else {
            (message_str, address_str)
        };
    if !is_valid_address(address_str) {
        return Err(4200);
    }
    let message = if message_str != "0x" {
        match hex_bytes(message_str) {
            Some(bytes) => bytes,
            None => match hex_bytes(&format!("0x{message_str}")) {
                Some(bytes) if !message_str.is_empty() => bytes,
                _ => message_str.as_bytes().to_vec(),
            },
        }
    } else {
        // MetaMask يكتب 0x نصًا لا قيمة فارغة (Brave).
        b"0x".to_vec()
    };
    if let Ok(Value::Object(map)) = serde_json::from_slice::<Value>(&message) {
        if map.contains_key("types") && map.contains_key("primaryType") {
            return Err(-32602);
        }
    }
    Ok((address_str.to_string(), message))
}

// ---------- EIP-712 (eth_signTypedData_v4) ----------

type Types = BTreeMap<String, Vec<(String, String)>>;

fn collect_dependencies(primary: &str, types: &Types, found: &mut Vec<String>) {
    if found.iter().any(|name| name == primary) {
        return;
    }
    let Some(fields) = types.get(primary) else {
        return;
    };
    found.push(primary.to_string());
    for (_, field_type) in fields {
        let base =
            field_type.trim_end_matches(|c: char| c == ']' || c.is_ascii_digit() || c == '[');
        if types.contains_key(base) {
            collect_dependencies(base, types, found);
        }
    }
}

fn encode_type(primary: &str, types: &Types) -> Option<String> {
    let mut deps = Vec::new();
    collect_dependencies(primary, types, &mut deps);
    if deps.is_empty() || deps.len() > 64 {
        return None;
    }
    let head = deps.remove(0);
    deps.sort();
    let mut ordered = vec![head];
    ordered.extend(deps);
    let mut out = String::new();
    for name in ordered {
        let fields = types.get(&name)?;
        if fields.len() > 64 {
            return None;
        }
        out.push_str(&name);
        out.push('(');
        for (index, (field_name, field_type)) in fields.iter().enumerate() {
            if index > 0 {
                out.push(',');
            }
            out.push_str(field_type);
            out.push(' ');
            out.push_str(field_name);
        }
        out.push(')');
    }
    Some(out)
}

/// عدد صحيح عشري/hex إلى 32 بايت big-endian مع
/// فحص بتات النوع وإشارة intN (متمم ثنائي).
fn encode_integer(value: &Value, bits: u32, signed: bool) -> Option<[u8; 32]> {
    if bits == 0 || bits > 256 || !bits.is_multiple_of(8) {
        return None;
    }
    let text = match value {
        Value::Number(number) => {
            if let Some(unsigned) = number.as_u64() {
                unsigned.to_string()
            } else {
                number.as_i64()?.to_string()
            }
        }
        Value::String(text) => text.trim().to_string(),
        _ => return None,
    };
    let (negative, digits) = match text.strip_prefix('-') {
        Some(rest) => (true, rest.to_string()),
        None => (false, text.strip_prefix('+').unwrap_or(&text).to_string()),
    };
    if negative && !signed {
        return None;
    }
    // قيمة مطلقة في [u64;4] little-endian.
    let mut limbs = [0u64; 4];
    if let Some(hex) = digits.strip_prefix("0x") {
        if hex.is_empty() || hex.len() > 64 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        let padded = format!("{hex:0>64}");
        for i in 0..4 {
            limbs[3 - i] = u64::from_str_radix(&padded[i * 16..(i + 1) * 16], 16).ok()?;
        }
    } else {
        if digits.is_empty() || digits.len() > 78 || !digits.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        for digit in digits.bytes() {
            let mut carry = (digit - b'0') as u128;
            for limb in limbs.iter_mut() {
                let next = (*limb as u128) * 10 + carry;
                *limb = next as u64;
                carry = next >> 64;
            }
            if carry != 0 {
                return None;
            }
        }
    }
    // فحص المدى: unsigned < 2^bits؛ signed موجب
    // < 2^(bits-1) وسالب مطلقه <= 2^(bits-1).
    let limit_bits = if signed { bits - 1 } else { bits };
    let mut over = false;
    let mut exactly_limit = true;
    for i in 0..256u32 {
        let bit = (limbs[(i / 64) as usize] >> (i % 64)) & 1 == 1;
        if i >= limit_bits && bit {
            over = true;
        }
        let limit_bit = i == limit_bits;
        if bit != limit_bit {
            exactly_limit = false;
        }
    }
    if over && !(negative && exactly_limit) {
        return None;
    }
    if negative {
        // متمم ثنائي على 256 بت.
        let mut carry = 1u128;
        for limb in limbs.iter_mut() {
            let next = (!*limb) as u128 + carry;
            *limb = next as u64;
            carry = next >> 64;
        }
    }
    let mut out = [0u8; 32];
    for i in 0..4 {
        out[(3 - i) * 8..(4 - i) * 8].copy_from_slice(&limbs[i].to_be_bytes());
    }
    Some(out)
}

fn encode_value(field_type: &str, value: &Value, types: &Types, depth: usize) -> Option<[u8; 32]> {
    if depth > 8 {
        return None;
    }
    if let Some(open) = field_type.rfind('[') {
        if !field_type.ends_with(']') {
            return None;
        }
        let element_type = &field_type[..open];
        let size_text = &field_type[open + 1..field_type.len() - 1];
        let items = value.as_array()?;
        if items.len() > 1024 {
            return None;
        }
        if !size_text.is_empty() && size_text.parse::<usize>().ok()? != items.len() {
            return None;
        }
        let mut concat = Vec::with_capacity(items.len() * 32);
        for item in items {
            concat.extend_from_slice(&encode_value(element_type, item, types, depth + 1)?);
        }
        return Some(keccak256(&concat));
    }
    if types.contains_key(field_type) {
        return hash_struct(field_type, value, types, depth + 1);
    }
    match field_type {
        "string" => Some(keccak256(value.as_str()?.as_bytes())),
        "bytes" => Some(keccak256(&hex_bytes(value.as_str()?)?)),
        "address" => {
            let text = value.as_str()?;
            if !is_valid_address(text) {
                return None;
            }
            let bytes = hex_bytes(text)?;
            let mut out = [0u8; 32];
            out[12..].copy_from_slice(&bytes);
            Some(out)
        }
        "bool" => {
            let mut out = [0u8; 32];
            out[31] = value.as_bool()? as u8;
            Some(out)
        }
        _ => {
            if let Some(bits) = field_type.strip_prefix("uint") {
                let bits = if bits.is_empty() {
                    256
                } else {
                    bits.parse().ok()?
                };
                encode_integer(value, bits, false)
            } else if let Some(bits) = field_type.strip_prefix("int") {
                let bits = if bits.is_empty() {
                    256
                } else {
                    bits.parse().ok()?
                };
                encode_integer(value, bits, true)
            } else if let Some(size) = field_type.strip_prefix("bytes") {
                let size: usize = size.parse().ok()?;
                if size == 0 || size > 32 {
                    return None;
                }
                let bytes = hex_bytes(value.as_str()?)?;
                if bytes.len() != size {
                    return None;
                }
                let mut out = [0u8; 32];
                out[..size].copy_from_slice(&bytes);
                Some(out)
            } else {
                None
            }
        }
    }
}

fn hash_struct(primary: &str, value: &Value, types: &Types, depth: usize) -> Option<[u8; 32]> {
    if depth > 8 {
        return None;
    }
    let fields = types.get(primary)?;
    let object = value.as_object()?;
    let type_hash = keccak256(encode_type(primary, types)?.as_bytes());
    let mut concat = Vec::with_capacity(32 * (fields.len() + 1));
    concat.extend_from_slice(&type_hash);
    for (field_name, field_type) in fields {
        let field_value = object.get(field_name)?;
        concat.extend_from_slice(&encode_value(field_type, field_value, types, depth + 1)?);
    }
    Some(keccak256(&concat))
}

/// بصمة EIP-712 وملخص عرض. نطاق بسلسلة غير 1
/// رفض (Brave: domain mismatched)؛ أنواع/قيم غير
/// مدعومة رفض مغلق لا تقريب.
fn typed_data_digest(data: &Value, selected_chain: u64) -> Option<([u8; 32], String)> {
    let object = data.as_object()?;
    let primary = object.get("primaryType")?.as_str()?;
    let domain = object.get("domain")?.clone();
    let message = object.get("message")?.clone();
    let mut types: Types = BTreeMap::new();
    for (name, fields) in object.get("types")?.as_object()? {
        if types.len() >= 64 {
            return None;
        }
        let mut parsed = Vec::new();
        for field in fields.as_array()? {
            parsed.push((
                field.get("name")?.as_str()?.to_string(),
                field.get("type")?.as_str()?.to_string(),
            ));
        }
        types.insert(name.clone(), parsed);
    }
    if !types.contains_key(primary) || primary == "EIP712Domain" {
        return None;
    }
    let domain_object = domain.as_object()?;
    if let Some(chain_id) = domain_object.get("chainId") {
        let chain = encode_integer(chain_id, 256, false)?;
        let mut expected = [0u8; 32];
        expected[24..].copy_from_slice(&selected_chain.to_be_bytes());
        if chain != expected {
            return None;
        }
    }
    // نوع النطاق من الحقول الحاضرة بترتيب EIP-712.
    let domain_fields: Vec<(String, String)> = [
        ("name", "string"),
        ("version", "string"),
        ("chainId", "uint256"),
        ("verifyingContract", "address"),
        ("salt", "bytes32"),
    ]
    .iter()
    .filter(|(name, _)| domain_object.contains_key(*name))
    .map(|(name, kind)| (name.to_string(), kind.to_string()))
    .collect();
    if domain_fields.is_empty() {
        return None;
    }
    if let Some(declared) = types.get("EIP712Domain") {
        if *declared != domain_fields {
            return None;
        }
    }
    types.insert("EIP712Domain".to_string(), domain_fields);
    let domain_separator = hash_struct("EIP712Domain", &domain, &types, 0)?;
    let message_hash = hash_struct(primary, &message, &types, 0)?;
    let mut preimage = Vec::with_capacity(66);
    preimage.extend_from_slice(b"\x19\x01");
    preimage.extend_from_slice(&domain_separator);
    preimage.extend_from_slice(&message_hash);
    let digest = keccak256(&preimage);
    let domain_name = domain_object
        .get("name")
        .and_then(Value::as_str)
        .unwrap_or("-");
    let contract = domain_object
        .get("verifyingContract")
        .and_then(Value::as_str)
        .unwrap_or("-");
    let summary = format!(
        "type: {}\ndomain: {}\ncontract: {}\nmessage: {}",
        sanitize_preview(primary, 80),
        sanitize_preview(domain_name, 120),
        sanitize_preview(contract, 60),
        {
            let text = message.to_string();
            if text.chars().count() > 400 {
                format!(
                    "{}\n[display truncated: {} chars total]",
                    sanitize_preview(&text, 400),
                    text.chars().count()
                )
            } else {
                sanitize_preview(&text, 400)
            }
        }
    );
    Some((digest, summary))
}

// ---------- eth_sendTransaction: تحليل صارم ----------

fn parse_send_tx(params: &[Value], selected_chain: u64) -> Option<ParsedTx> {
    let object = params.first()?.as_object()?;
    // TEAM13: حقول لا نوقّعها (accessList/type:2/
    // مجهول) تُرفض لا تُسقط صامتًا؛ توقيع legacy
    // يجب أن يكون المعاملة المطلوبة نفسها.
    const TX_KEYS: [&str; 11] = [
        "from", "to", "value", "gas", "gasLimit", "gasPrice", "data", "input", "nonce", "chainId",
        "type",
    ];
    if object.keys().any(|key| !TX_KEYS.contains(&key.as_str())) {
        return None;
    }
    if let Some(kind) = object.get("type") {
        let legacy =
            matches!(kind.as_str(), Some("0x0") | Some("0x00")) || kind.as_u64() == Some(0);
        if !legacy {
            return None;
        }
    }
    let from = object.get("from")?.as_str()?.to_string();
    let to = object.get("to")?.as_str()?.to_string();
    if !is_valid_address(&from) || !is_valid_address(&to) {
        return None;
    }
    let value_wei = match object.get("value") {
        Some(Value::String(text)) => parse_quantity_u128(text)?,
        None => 0,
        _ => return None,
    };
    let gas_limit = match object.get("gas").or_else(|| object.get("gasLimit")) {
        Some(Value::String(text)) => parse_quantity_u64(text)?,
        None => 21_000,
        _ => return None,
    };
    if gas_limit == 0 || gas_limit > 30_000_000 {
        return None;
    }
    let gas_price_wei = match object.get("gasPrice") {
        Some(Value::String(text)) => Some(parse_quantity_u128(text)?),
        None => None,
        _ => return None,
    };
    // EIP-1559 fields: legacy signing would silently
    // drop them, so refuse instead of approximating.
    if object.contains_key("maxFeePerGas") || object.contains_key("maxPriorityFeePerGas") {
        return None;
    }
    if let Some(chain) = object.get("chainId") {
        let text = chain.as_str()?;
        if parse_quantity_u64(text)? != selected_chain {
            return None;
        }
    }
    let data_hex = match object.get("data").or_else(|| object.get("input")) {
        Some(Value::String(text)) => {
            let bytes = hex_bytes(text)?;
            if bytes.len() > 32 * 1024 {
                return None;
            }
            to_hex(&bytes)
        }
        None => String::new(),
        _ => return None,
    };
    let nonce = match object.get("nonce") {
        Some(Value::String(text)) => Some(parse_quantity_u64(text)?),
        None => None,
        _ => return None,
    };
    Some(ParsedTx {
        chain_id: selected_chain,
        from,
        to,
        value_wei,
        gas_limit,
        gas_price_wei,
        data_hex,
        nonce,
    })
}

fn eth_decimal(wei: u128) -> String {
    let whole = wei / 1_000_000_000_000_000_000;
    let frac = wei % 1_000_000_000_000_000_000;
    if frac == 0 {
        format!("{whole}")
    } else {
        format!("{whole}.{}", format!("{frac:018}").trim_end_matches('0'))
    }
}

fn tx_summary(tx: &ParsedTx, chain_id: u64) -> String {
    let data_bytes = tx.data_hex.len() / 2;
    let selector = if data_bytes >= 4 {
        format!("0x{}", &tx.data_hex[..8])
    } else {
        "-".to_string()
    };
    format!(
        "from: {}\nto: {}\nvalue: {} ETH ({} wei)\ngas limit: {}\ngas price: {}\ndata: {} bytes, selector {}\nchain: {}",
        tx.from,
        tx.to,
        eth_decimal(tx.value_wei),
        tx.value_wei,
        tx.gas_limit,
        tx.gas_price_wei
            .map(|price| format!("{price} wei"))
            .unwrap_or_else(|| "from RPC".to_string()),
        data_bytes,
        selector,
        chain_id
    )
}

// ---------- بدء RPC عند المضيف ----------

fn start_rpc(
    ctx: &Ctx,
    endpoint: String,
    rpc_method: &str,
    rpc_params: Value,
    state: RpcState,
    reason: &'static str,
) -> WalletSignOutcome {
    let now = now_unix();
    let mut guard = pending_rpcs().lock().unwrap_or_else(|e| e.into_inner());
    guard.retain(|p| now - p.created_unix <= PENDING_TTL_SECS);
    if guard.len() >= MAX_PENDING_RPC {
        drop(guard);
        return ctx.error(
            -32002,
            "too many pending wallet RPC requests",
            "wallet-rpc-pending-full",
        );
    }
    let id = next_id();
    guard.push(PendingRpc {
        id,
        dir: ctx.dir.clone(),
        origin: ctx.origin.clone(),
        browser_id: ctx.browser_id,
        frame_id: ctx.frame_id.clone(),
        page_id: ctx.page_id,
        method: ctx.method.clone(),
        state,
        created_unix: now,
    });
    drop(guard);
    let body = json!({
        "jsonrpc": "2.0",
        "id": id,
        "method": rpc_method,
        "params": rpc_params,
    })
    .to_string();
    let mut out = outcome(
        "rpc",
        reason,
        ctx.origin.clone(),
        &ctx.method,
        ctx.browser_id,
        &ctx.frame_id,
        body,
    );
    out.rpc_endpoint = endpoint;
    out.rpc_id = id;
    out
}

fn queue_sign_prompt(ctx: &Ctx, kind: SignKind, summary: String) -> WalletSignOutcome {
    let now = now_unix();
    let mut guard = pending_signs().lock().unwrap_or_else(|e| e.into_inner());
    guard.retain(|p| now - p.created_unix <= PENDING_TTL_SECS);
    if guard
        .iter()
        .any(|p| p.browser_id == ctx.browser_id && p.origin == ctx.origin && p.dir == ctx.dir)
    {
        drop(guard);
        return ctx.error(
            -32002,
            "a wallet approval is already in progress for this site",
            "wallet-approval-in-progress",
        );
    }
    if guard.len() >= MAX_PENDING_SIGN {
        drop(guard);
        return ctx.error(
            4001,
            "too many pending wallet requests",
            "wallet-pending-full",
        );
    }
    let id = next_id();
    guard.push(PendingSign {
        id,
        dir: ctx.dir.clone(),
        origin: ctx.origin.clone(),
        browser_id: ctx.browser_id,
        frame_id: ctx.frame_id.clone(),
        page_id: ctx.page_id,
        method: ctx.method.clone(),
        kind,
        created_unix: now,
    });
    drop(guard);
    let mut out = outcome(
        "prompt",
        "wallet-sign-approval-pending",
        ctx.origin.clone(),
        &ctx.method,
        ctx.browser_id,
        &ctx.frame_id,
        String::new(),
    );
    out.pending_id = id;
    out.prompt_summary = summary;
    out
}

// ---------- طلب مزوّد بقناة native ----------

/// معالجة طلب توقيع/RPC وصل بقناة native منسوبة
/// للإطار. الأصل من رابط الإطار عند المضيف، و
/// `tab_active` من المضيف (قاعدة تفاعل Brave).
#[allow(clippy::too_many_arguments)]
pub fn wallet_sign_request(
    profile_dir: &Path,
    url: &str,
    browser_id: i64,
    frame_id: &str,
    page_id: u64,
    method: &str,
    params_json: &str,
    is_private: bool,
    tab_active: bool,
) -> WalletSignOutcome {
    let ctx = Ctx {
        dir: profile_dir.to_path_buf(),
        origin: origin_of_url(url).unwrap_or_default(),
        browser_id,
        frame_id: frame_id.to_string(),
        page_id,
        method: method.to_string(),
    };
    if ctx.origin.is_empty() {
        return ctx.error(4100, "origin is not secure", "wallet-origin-not-secure");
    }
    if is_private {
        return ctx.error(
            4100,
            "wallet is not available in private browsing",
            "wallet-private-not-injected",
        );
    }
    let settings = gate_settings(profile_dir);
    if !settings.wallet_provider_enabled
        || settings.wallet_default_provider != crate::gates::WalletDefaultProvider::OnyxWallet
    {
        return ctx.error(
            4100,
            "ONYX RUST Wallet is disabled by setting",
            "wallet-provider-disabled-by-setting",
        );
    }
    if requires_interaction(method) && !tab_active {
        return ctx.error(
            -32002,
            "wallet request requires the active tab",
            "wallet-tab-not-active",
        );
    }
    let Some(params) = parse_params(params_json) else {
        return ctx.error(-32602, "invalid params", "wallet-params-invalid");
    };
    match method {
        "eth_sign" | "eth_signTransaction" | "personal_ecRecover" => {
            ctx.error(4200, "method is forbidden", "wallet-method-forbidden")
        }
        "eth_signTypedData"
        | "eth_signTypedData_v3"
        | "wallet_watchAsset"
        | "wallet_sendCalls"
        | "wallet_getCallsStatus" => ctx.error(
            4200,
            "method is not available in ONYX RUST Wallet yet",
            "wallet-method-not-available-locally",
        ),
        "eth_chainId" => ctx.result(
            &json!(chain_id_hex(selected_chain_id(profile_dir))).to_string(),
            "wallet-chain-id-local",
        ),
        "net_version" => ctx.result(
            &json!(selected_chain_id(profile_dir).to_string()).to_string(),
            "wallet-network-version-local",
        ),
        "wallet_switchEthereumChain" => {
            // Brave: طلب تبديل بلوحة موافقة؛ عندنا
            // سلسلة بنقطة RPC مضبوطة من المستخدم
            // وحده، وغير المعروفة 4902 (EIP-3326).
            let chain = params
                .first()
                .and_then(|value| value.get("chainId"))
                .and_then(Value::as_str)
                .and_then(parse_quantity_u64);
            match chain {
                Some(chain_id) if chain_id == selected_chain_id(profile_dir) => {
                    ctx.result("null", "wallet-chain-already-active")
                }
                Some(chain_id)
                    if chain_id == 1 || rpc_endpoint_for_chain(profile_dir, chain_id).is_some() =>
                {
                    queue_sign_prompt(
                        &ctx,
                        SignKind::SwitchChain { chain_id },
                        format!(
                            "switch network to chain {} ({})\nRPC: configured by you\nlocal wallet, no Brave endpoint",
                            chain_id,
                            chain_id_hex(chain_id)
                        ),
                    )
                }
                Some(_) => ctx.error(
                    4902,
                    "unrecognized chain; add it with your own RPC endpoint first",
                    "wallet-chain-unrecognized",
                ),
                None => ctx.error(-32602, "invalid params", "wallet-params-invalid"),
            }
        }
        "wallet_addEthereumChain" => {
            // EIP-3085 كما Brave: تحليل ثم لوحة
            // موافقة؛ النقطة من الطلب بعد عرض مضيفها
            // وحده، ولا وجهة Brave عندنا.
            let parsed = (|| {
                let object = params.first()?.as_object()?;
                let chain_id = parse_quantity_u64(object.get("chainId")?.as_str()?)?;
                if chain_id == 0 {
                    return None;
                }
                let name = object
                    .get("chainName")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .trim()
                    .to_string();
                if name.is_empty() || name.chars().count() > 64 {
                    return None;
                }
                let rpc_url = object
                    .get("rpcUrls")?
                    .as_array()?
                    .first()?
                    .as_str()?
                    .trim()
                    .to_string();
                validate_rpc_endpoint(&rpc_url).then_some((chain_id, name, rpc_url))
            })();
            match parsed {
                Some((chain_id, _, _))
                    if chain_id == selected_chain_id(profile_dir)
                        && rpc_endpoint_for_chain(profile_dir, chain_id).is_some() =>
                {
                    ctx.result("null", "wallet-chain-already-active")
                }
                Some((chain_id, name, rpc_url)) => {
                    let host = rpc_url
                        .split("://")
                        .nth(1)
                        .and_then(|rest| rest.split(['/', '?']).next())
                        .unwrap_or("-")
                        .to_string();
                    queue_sign_prompt(
                        &ctx,
                        SignKind::AddChain { chain_id, rpc_url },
                        format!(
                            "add network {} ({})\nname: {}\nRPC host: {}",
                            chain_id,
                            chain_id_hex(chain_id),
                            sanitize_preview(&name, 64),
                            sanitize_preview(&host, 80)
                        ),
                    )
                }
                None => ctx.error(-32602, "invalid params", "wallet-params-invalid"),
            }
        }
        "personal_sign" | "eth_signTypedData_v4" | "eth_sendTransaction" => {
            sign_request(&ctx, method, &params)
        }
        "eth_sendRawTransaction" => {
            // TEAM13: بث معاملة موقعة عبر نقطة RPC
            // المستخدم فعل حالة لا قراءة؛ أصل غير
            // موافق عليه لا يستعملها (4100 كما التوقيع).
            if !wallet_origin_approved(profile_dir, &ctx.origin, false) {
                return ctx.error(
                    4100,
                    "account is not authorized for this site; connect first",
                    "wallet-account-not-authorized",
                );
            }
            let Some(raw) = params.first().and_then(Value::as_str) else {
                return ctx.error(4200, "unsupported method params", "wallet-params-invalid");
            };
            match hex_bytes(raw) {
                Some(bytes) if !bytes.is_empty() && bytes.len() <= 32 * 1024 => {}
                _ => return ctx.error(4200, "unsupported method params", "wallet-params-invalid"),
            }
            let Some(endpoint) = configured_rpc_endpoint(profile_dir) else {
                return ctx.error(
                    4200,
                    "no RPC endpoint configured in ONYX RUST Wallet",
                    "wallet-rpc-not-configured",
                );
            };
            start_rpc(
                &ctx,
                endpoint,
                "eth_sendRawTransaction",
                json!([raw]),
                RpcState::RawTx,
                "wallet-rpc-raw-tx",
            )
        }
        // قراءة RPC بقائمة سماح صريحة هنا نفسها لا
        // بثقة في مرشح FFI وحده (TEAM13: مجهول كان
        // يمر أعمى لنقطة المستخدم لو وصل هذا السطح).
        "eth_blockNumber"
        | "eth_gasPrice"
        | "eth_maxPriorityFeePerGas"
        | "eth_getBalance"
        | "eth_getCode"
        | "eth_getTransactionCount"
        | "eth_getTransactionByHash"
        | "eth_getTransactionReceipt"
        | "eth_call"
        | "eth_estimateGas"
        | "eth_feeHistory"
        | "eth_getBlockByNumber"
        | "eth_getBlockByHash"
        | "eth_getLogs" => {
            let Some(endpoint) = configured_rpc_endpoint(profile_dir) else {
                return ctx.error(
                    4200,
                    "no RPC endpoint configured in ONYX RUST Wallet",
                    "wallet-rpc-not-configured",
                );
            };
            start_rpc(
                &ctx,
                endpoint,
                method,
                Value::Array(params),
                RpcState::ReadOnly,
                "wallet-rpc-read",
            )
        }
        _ => ctx.error(
            4200,
            "method is not available in ONYX RUST Wallet yet",
            "wallet-method-not-available-locally",
        ),
    }
}

fn sign_request(ctx: &Ctx, method: &str, params: &[Value]) -> WalletSignOutcome {
    // تحليل أولًا (رموز Brave)، ثم أصل موافق عليه،
    // ثم نافذة؛ لا نافذة لطلب فاسد أو أصل غريب.
    let (kind, address, summary) = match method {
        "personal_sign" => match parse_personal_sign(params) {
            Ok((address, message)) => {
                let summary = format!(
                    "address: {address}\nmessage ({} bytes):\n{}",
                    message.len(),
                    message_preview(&message)
                );
                (
                    SignKind::PersonalSign {
                        address: address.clone(),
                        message,
                    },
                    address,
                    summary,
                )
            }
            Err(code) => {
                return ctx.error(
                    code,
                    if code == -32602 {
                        "typed data must use eth_signTypedData"
                    } else {
                        "unsupported method params"
                    },
                    "wallet-params-invalid",
                )
            }
        },
        "eth_signTypedData_v4" => {
            let parsed = (|| {
                if params.len() != 2 {
                    return None;
                }
                let address = params[0].as_str()?;
                if !is_valid_address(address) {
                    return None;
                }
                let data = match &params[1] {
                    Value::String(text) => serde_json::from_str::<Value>(text).ok()?,
                    Value::Object(_) => params[1].clone(),
                    _ => return None,
                };
                let (digest, summary) = typed_data_digest(&data, selected_chain_id(&ctx.dir))?;
                Some((address.to_string(), digest, summary))
            })();
            match parsed {
                Some((address, digest, summary)) => (
                    SignKind::TypedData {
                        address: address.clone(),
                        digest,
                    },
                    address.clone(),
                    format!("address: {address}\n{summary}"),
                ),
                None => {
                    return ctx.error(
                        4200,
                        "unsupported typed data params",
                        "wallet-params-invalid",
                    )
                }
            }
        }
        _ => match parse_send_tx(params, selected_chain_id(&ctx.dir)) {
            Some(tx) => {
                if configured_rpc_endpoint(&ctx.dir).is_none() {
                    return ctx.error(
                        4200,
                        "no RPC endpoint configured in ONYX RUST Wallet",
                        "wallet-rpc-not-configured",
                    );
                }
                let address = tx.from.clone();
                let summary = tx_summary(&tx, selected_chain_id(&ctx.dir));
                (SignKind::SendTx { tx }, address, summary)
            }
            None => {
                return ctx.error(
                    -32603,
                    "internal JSON-RPC error: invalid transaction params",
                    "wallet-tx-params-invalid",
                )
            }
        },
    };
    if !wallet_origin_approved(&ctx.dir, &ctx.origin, false) {
        return ctx.error(
            4100,
            "account is not authorized for this site; connect first",
            "wallet-account-not-authorized",
        );
    }
    if !crate::pages_stage45::wallet_exists(&ctx.dir) {
        return ctx.error(
            4100,
            "no wallet yet; create one in ONYX RUST Wallet",
            "wallet-missing",
        );
    }
    if let Some(unlocked) = crate::pages_stage45::unlocked_wallet_address(&ctx.dir) {
        if !unlocked.eq_ignore_ascii_case(&address) {
            return ctx.error(
                4100,
                "requested account does not match the unlocked wallet",
                "wallet-account-mismatch",
            );
        }
    }
    queue_sign_prompt(ctx, kind, summary)
}

// ---------- حسم موافقة توقيع ----------

/// حسم نافذة توقيع: `approve`/`reject` وكلمة مرور
/// اختيارية لفتح محفظة مقفلة (تمر مرة ولا تُحفظ).
/// موافقة بلا فتح/عنوان مطابق = رفض `4100` بلا
/// توقيع؛ إغلاق النافذة يصل `reject` من المضيف.
pub fn wallet_sign_resolve(
    profile_dir: &Path,
    pending_id: u64,
    decision: &str,
    password: &str,
) -> WalletSignOutcome {
    let now = now_unix();
    let entry = {
        let mut guard = pending_signs().lock().unwrap_or_else(|e| e.into_inner());
        // TEAM13: منتهٍ يُحسم برد للصفحة (4001) لا
        // يُحذف صامتًا فيعلق وعدها بلا رد أبدًا.
        let pos = guard
            .iter()
            .position(|p| p.id == pending_id && p.dir == profile_dir);
        let found = pos.map(|pos| guard.remove(pos));
        guard.retain(|p| now - p.created_unix <= PENDING_TTL_SECS);
        found
    };
    let Some(entry) = entry else {
        return outcome(
            "respond",
            "wallet-pending-unknown-or-expired",
            String::new(),
            "",
            0,
            "",
            String::new(),
        );
    };
    let ctx = Ctx {
        dir: entry.dir.clone(),
        origin: entry.origin.clone(),
        browser_id: entry.browser_id,
        frame_id: entry.frame_id.clone(),
        page_id: entry.page_id,
        method: entry.method.clone(),
    };
    if now - entry.created_unix > PENDING_TTL_SECS {
        return ctx.error(
            4001,
            "wallet approval expired; request again",
            "wallet-pending-expired",
        );
    }
    if decision != "approve" {
        return ctx.error(
            4001,
            "user rejected the request",
            "wallet-sign-rejected-by-user",
        );
    }
    // تبديل/إضافة سلسلة: موافقة النافذة وحدها،
    // بلا فتح محفظة ولا توقيع (كما لوحة Brave).
    match &entry.kind {
        SignKind::SwitchChain { chain_id } => {
            let chain_id = *chain_id;
            if !set_selected_chain(&ctx.dir, chain_id) {
                return ctx.error(4902, "unrecognized chain", "wallet-chain-unrecognized");
            }
            let mut out = ctx.result("null", "wallet-chain-switched");
            out.payload.push_str(&format!(
                "window.__onyxWalletEmit&&window.__onyxWalletEmit('chainChanged',{});",
                json!(chain_id_hex(chain_id))
            ));
            return out;
        }
        SignKind::AddChain {
            chain_id, rpc_url, ..
        } => {
            let (chain_id, rpc_url) = (*chain_id, rpc_url.clone());
            if !save_rpc_config(&ctx.dir, chain_id, &rpc_url, true) {
                return ctx.error(-32602, "invalid RPC endpoint", "wallet-params-invalid");
            }
            let mut out = ctx.result("null", "wallet-chain-added");
            out.payload.push_str(&format!(
                "window.__onyxWalletEmit&&window.__onyxWalletEmit('chainChanged',{});",
                json!(chain_id_hex(chain_id))
            ));
            return out;
        }
        _ => {}
    }
    let address = match &entry.kind {
        SignKind::PersonalSign { address, .. } => address.clone(),
        SignKind::TypedData { address, .. } => address.clone(),
        SignKind::SendTx { tx } => tx.from.clone(),
        SignKind::SwitchChain { .. } | SignKind::AddChain { .. } => unreachable!(),
    };
    if crate::pages_stage45::unlocked_wallet_address(&ctx.dir).is_none() && !password.is_empty() {
        let _ = crate::pages_stage45::unlock_wallet(&ctx.dir, password);
    }
    match crate::pages_stage45::unlocked_wallet_address(&ctx.dir) {
        Some(unlocked) if unlocked.eq_ignore_ascii_case(&address) => {}
        Some(_) => {
            return ctx.error(
                4100,
                "requested account does not match the unlocked wallet",
                "wallet-account-mismatch",
            )
        }
        None => {
            return ctx.error(
                4100,
                "wallet is locked; unlock ONYX RUST Wallet",
                "wallet-locked",
            )
        }
    }
    match entry.kind {
        SignKind::PersonalSign { address, message } => {
            match crate::pages_stage45::unlocked_wallet_sign_message_bytes(
                &ctx.dir, &address, &message,
            ) {
                Some(signature) => ctx.result(
                    &json!(signature).to_string(),
                    "wallet-personal-sign-approved",
                ),
                None => ctx.error(-32603, "signing failed", "wallet-sign-failed"),
            }
        }
        SignKind::TypedData { address, digest } => {
            match crate::pages_stage45::unlocked_wallet_sign_digest(&ctx.dir, &address, &digest) {
                Some(signature) => {
                    ctx.result(&json!(signature).to_string(), "wallet-typed-data-approved")
                }
                None => ctx.error(-32603, "signing failed", "wallet-sign-failed"),
            }
        }
        SignKind::SwitchChain { .. } | SignKind::AddChain { .. } => {
            ctx.error(-32603, "internal wallet error", "wallet-sign-failed")
        }
        SignKind::SendTx { tx } => {
            let Some(endpoint) = rpc_endpoint_for_chain(&ctx.dir, tx.chain_id) else {
                return ctx.error(
                    4200,
                    "no RPC endpoint configured in ONYX RUST Wallet",
                    "wallet-rpc-not-configured",
                );
            };
            // تحقق سلسلة النقطة قبل أي توقيع.
            start_rpc(
                &ctx,
                endpoint,
                "eth_chainId",
                json!([]),
                RpcState::TxChain { tx },
                "wallet-rpc-tx-chain-check",
            )
        }
    }
}

// ---------- نتيجة RPC من المضيف ----------

/// رد RPC نفذه المضيف بشبكة Chromium؛ التحقق هنا
/// قبل أي نتيجة للصفحة أو خطوة تالية. جسم فوق
/// السقف/مقتطع/معرّف غريب/حالة فاشلة = خطأ مغلق.
pub fn wallet_rpc_result(
    profile_dir: &Path,
    rpc_id: u64,
    http_status: i64,
    body: &str,
    truncated: bool,
) -> WalletSignOutcome {
    let now = now_unix();
    let entry = {
        let mut guard = pending_rpcs().lock().unwrap_or_else(|e| e.into_inner());
        let pos = guard
            .iter()
            .position(|p| p.id == rpc_id && p.dir == profile_dir);
        let found = pos.map(|pos| guard.remove(pos));
        guard.retain(|p| now - p.created_unix <= PENDING_TTL_SECS);
        found
    };
    let Some(entry) = entry else {
        return outcome(
            "respond",
            "wallet-rpc-unknown-or-expired",
            String::new(),
            "",
            0,
            "",
            String::new(),
        );
    };
    let ctx = Ctx {
        dir: entry.dir.clone(),
        origin: entry.origin.clone(),
        browser_id: entry.browser_id,
        frame_id: entry.frame_id.clone(),
        page_id: entry.page_id,
        method: entry.method.clone(),
    };
    if now - entry.created_unix > PENDING_TTL_SECS {
        return ctx.error(
            -32603,
            "wallet RPC request expired; request again",
            "wallet-rpc-expired",
        );
    }
    if truncated || body.len() > MAX_RPC_RESPONSE_BYTES {
        return ctx.error(
            -32603,
            "RPC response too large",
            "wallet-rpc-response-oversize",
        );
    }
    if !(200..300).contains(&http_status) {
        return ctx.error(
            -32603,
            "RPC endpoint returned an error status",
            "wallet-rpc-http-error",
        );
    }
    let parsed: Value = match serde_json::from_str(body) {
        Ok(value) => value,
        Err(_) => {
            return ctx.error(
                -32603,
                "invalid RPC response",
                "wallet-rpc-response-invalid",
            )
        }
    };
    let id_matches = match parsed.get("id") {
        Some(Value::Number(number)) => number.as_u64() == Some(rpc_id),
        Some(Value::String(text)) => text.parse::<u64>().ok() == Some(rpc_id),
        _ => false,
    };
    if !id_matches {
        return ctx.error(
            -32603,
            "invalid RPC response",
            "wallet-rpc-response-invalid",
        );
    }
    if let Some(error) = parsed.get("error") {
        if !error.is_null() {
            let code = error
                .get("code")
                .and_then(Value::as_i64)
                .filter(|code| (-32768..=4999).contains(code))
                .unwrap_or(-32603) as i32;
            let message = error
                .get("message")
                .and_then(Value::as_str)
                .map(|text| sanitize_preview(text, 200))
                .unwrap_or_else(|| "RPC error".to_string());
            return ctx.error(code, &message, "wallet-rpc-error");
        }
    }
    let Some(result) = parsed.get("result") else {
        return ctx.error(
            -32603,
            "invalid RPC response",
            "wallet-rpc-response-invalid",
        );
    };
    let result_json = result.to_string();
    if result_json.len() > MAX_RESULT_BYTES {
        return ctx.error(
            -32603,
            "RPC result too large",
            "wallet-rpc-response-oversize",
        );
    }
    let quantity = |value: &Value| value.as_str().and_then(parse_quantity_u128);
    match entry.state {
        RpcState::ReadOnly => ctx.result(&result_json, "wallet-rpc-read-result"),
        RpcState::RawTx | RpcState::TxSend => {
            let valid_hash = result
                .as_str()
                .map(|text| {
                    text.len() == 66
                        && hex_bytes(text)
                            .map(|bytes| bytes.len() == 32)
                            .unwrap_or(false)
                })
                .unwrap_or(false);
            if valid_hash {
                ctx.result(&result_json, "wallet-rpc-tx-sent")
            } else {
                ctx.error(
                    -32603,
                    "invalid transaction hash from RPC",
                    "wallet-rpc-response-invalid",
                )
            }
        }
        RpcState::TxChain { tx } => {
            if result.as_str() != Some(chain_id_hex(tx.chain_id).as_str()) {
                return ctx.error(
                    -32603,
                    "RPC endpoint is not on the selected chain; transaction not signed",
                    "wallet-rpc-chain-mismatch",
                );
            }
            let Some(endpoint) = rpc_endpoint_for_chain(&ctx.dir, tx.chain_id) else {
                return ctx.error(
                    4200,
                    "no RPC endpoint configured",
                    "wallet-rpc-not-configured",
                );
            };
            if let Some(nonce) = tx.nonce {
                return advance_tx(&ctx, endpoint, tx, nonce);
            }
            start_rpc(
                &ctx,
                endpoint,
                "eth_getTransactionCount",
                json!([tx.from, "pending"]),
                RpcState::TxNonce { tx },
                "wallet-rpc-tx-nonce",
            )
        }
        RpcState::TxNonce { tx } => {
            let Some(nonce) = quantity(result).and_then(|value| u64::try_from(value).ok()) else {
                return ctx.error(
                    -32603,
                    "invalid nonce from RPC",
                    "wallet-rpc-response-invalid",
                );
            };
            let Some(endpoint) = rpc_endpoint_for_chain(&ctx.dir, tx.chain_id) else {
                return ctx.error(
                    4200,
                    "no RPC endpoint configured",
                    "wallet-rpc-not-configured",
                );
            };
            advance_tx(&ctx, endpoint, tx, nonce)
        }
        RpcState::TxGasPrice { tx, nonce } => {
            let Some(gas_price) = quantity(result) else {
                return ctx.error(
                    -32603,
                    "invalid gas price from RPC",
                    "wallet-rpc-response-invalid",
                );
            };
            sign_and_send_tx(&ctx, tx, nonce, gas_price)
        }
    }
}

fn advance_tx(ctx: &Ctx, endpoint: String, tx: ParsedTx, nonce: u64) -> WalletSignOutcome {
    match tx.gas_price_wei {
        Some(gas_price) => sign_and_send_tx(ctx, tx, nonce, gas_price),
        None => start_rpc(
            ctx,
            endpoint,
            "eth_gasPrice",
            json!([]),
            RpcState::TxGasPrice { tx, nonce },
            "wallet-rpc-tx-gas-price",
        ),
    }
}

fn sign_and_send_tx(ctx: &Ctx, tx: ParsedTx, nonce: u64, gas_price_wei: u128) -> WalletSignOutcome {
    let legacy = LegacyTx {
        nonce,
        gas_price_wei,
        gas_limit: tx.gas_limit,
        to: tx.to.clone(),
        value_wei: tx.value_wei,
        data_hex: tx.data_hex.clone(),
        chain_id: tx.chain_id,
    };
    let Some(signed) =
        crate::pages_stage45::unlocked_wallet_sign_legacy_tx(&ctx.dir, &tx.from, &legacy)
    else {
        return ctx.error(
            -32603,
            "wallet locked or account changed before signing",
            "wallet-sign-failed",
        );
    };
    let Some(endpoint) = rpc_endpoint_for_chain(&ctx.dir, tx.chain_id) else {
        return ctx.error(
            4200,
            "no RPC endpoint configured",
            "wallet-rpc-not-configured",
        );
    };
    start_rpc(
        ctx,
        endpoint,
        "eth_sendRawTransaction",
        json!([signed]),
        RpcState::TxSend,
        "wallet-rpc-tx-send",
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wallet_stage5::EvmWallet;

    const ADDRESS: &str = "0x7E5F4552091A69125d5DfCb7b8C2659029395Bdf";
    const PASSWORD: &str = "team12-test-pass";

    fn temp_profile(name: &str, port: u16, with_rpc: bool) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "onyx-team12-{name}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let mut profile = String::new();
        if with_rpc {
            profile.push_str(&format!("{RPC_URL_PROFILE_KEY}=http://127.0.0.1:9/rpc\n"));
        }
        std::fs::write(dir.join("profile.txt"), profile).unwrap();
        // محفظة اختبار مفتاح 1 المعروف علنًا، مختومة
        // بصيغة الخزنة نفسها؛ لا مال حقيقي.
        let wallet = EvmWallet::import_hex(
            "0000000000000000000000000000000000000000000000000000000000000001",
        )
        .unwrap();
        std::fs::write(dir.join("wallet.vault"), wallet.seal(PASSWORD).unwrap()).unwrap();
        std::fs::write(
            dir.join("wallet-origins.txt"),
            format!("http://127.0.0.1:{port}\t{}\n", now_unix()),
        )
        .unwrap();
        dir
    }

    fn request(
        dir: &Path,
        port: u16,
        method: &str,
        params: Value,
        tab_active: bool,
    ) -> WalletSignOutcome {
        wallet_sign_request(
            dir,
            &format!("http://127.0.0.1:{port}/dapp"),
            7,
            "frame-1",
            42,
            method,
            &params.to_string(),
            false,
            tab_active,
        )
    }

    #[test]
    fn subframe_injection_brave_rule_matrix() {
        let dir = temp_profile("subframe", 18001, false);
        let main = "http://127.0.0.1:18001/page";
        // رئيسي ونفس-أصل فرعي: حقن + غلاف native.
        for (is_main, url) in [(true, main), (false, "http://127.0.0.1:18001/frame")] {
            let out = wallet_injection2(&dir, url, is_main, main, false, false);
            assert!(!out.js.is_empty(), "{url}");
            assert!(out.js.contains("__onyxWalletNativeRequest"));
            assert!(out.js.contains("isOnyxRust"));
        }
        // عبر الأصل (localhost مقابل 127.0.0.1 ومنفذ
        // آخر) ومبهم وخاصة وغير آمن: لا حقن.
        for (url, main_url, private, opaque, reason) in [
            (
                "http://localhost:18001/frame",
                main,
                false,
                false,
                "wallet-subframe-cross-origin",
            ),
            (
                "http://127.0.0.1:18002/frame",
                main,
                false,
                false,
                "wallet-subframe-cross-origin",
            ),
            (main, main, false, true, "wallet-opaque-origin"),
            (main, main, true, false, "wallet-private-not-injected"),
            (
                "http://example.com/frame",
                "http://example.com/",
                false,
                false,
                "wallet-origin-not-secure",
            ),
        ] {
            let out = wallet_injection2(&dir, url, false, main_url, private, opaque);
            assert!(out.js.is_empty(), "{url}");
            assert_eq!(out.reason, reason, "{url}");
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn personal_sign_brave_params_and_approval_flow() {
        let dir = temp_profile("personal", 18011, false);
        let url_port = 18011;
        // تبويب غير نشط: -32002 بلا نافذة (Brave).
        let out = request(
            &dir,
            url_port,
            "personal_sign",
            json!(["hello", ADDRESS]),
            false,
        );
        assert_eq!(out.action, "respond");
        assert!(out.payload.contains("-32002"), "{}", out.payload);
        // أصل موافق + محفظة مقفلة: نافذة بملخص، ورفض
        // يعيد 4001 بلا توقيع.
        let out = request(
            &dir,
            url_port,
            "personal_sign",
            json!(["hello", ADDRESS]),
            true,
        );
        assert_eq!(out.action, "prompt");
        assert!(out.prompt_summary.contains("hello"));
        let rejected = wallet_sign_resolve(&dir, out.pending_id, "reject", "");
        assert!(rejected.payload.contains("4001"), "{}", rejected.payload);
        // موافقة بلا كلمة مرور ومقفلة: 4100 لا توقيع.
        let out = request(
            &dir,
            url_port,
            "personal_sign",
            json!(["hello", ADDRESS]),
            true,
        );
        let locked = wallet_sign_resolve(&dir, out.pending_id, "approve", "");
        assert!(locked.payload.contains("4100"), "{}", locked.payload);
        // موافقة بكلمة مرور خاطئة: 4100.
        let out = request(
            &dir,
            url_port,
            "personal_sign",
            json!(["hello", ADDRESS]),
            true,
        );
        let wrong = wallet_sign_resolve(&dir, out.pending_id, "approve", "wrong-pass");
        assert!(wrong.payload.contains("4100"), "{}", wrong.payload);
        // موافقة صحيحة (ترتيب Brave معكوس hex): توقيع
        // 65 بايت يطابق توقيع المحفظة المباشر.
        let out = request(
            &dir,
            url_port,
            "personal_sign",
            json!(["0x68656c6c6f", ADDRESS]),
            true,
        );
        assert_eq!(out.action, "prompt");
        let signed = wallet_sign_resolve(&dir, out.pending_id, "approve", PASSWORD);
        let direct = EvmWallet::import_hex(
            "0000000000000000000000000000000000000000000000000000000000000001",
        )
        .unwrap()
        .sign_message("hello", true)
        .unwrap();
        assert!(signed.payload.contains(&direct), "{}", signed.payload);
        assert_eq!(signed.reason, "wallet-personal-sign-approved");
        // ترتيب خاطئ مقبول كما Brave، وعنوان غريب 4100
        // قبل أي نافذة، وtyped-data هنا -32602.
        let swapped = request(
            &dir,
            url_port,
            "personal_sign",
            json!([ADDRESS, "hello"]),
            true,
        );
        assert_eq!(swapped.action, "prompt");
        let _ = wallet_sign_resolve(&dir, swapped.pending_id, "reject", "");
        let mismatch = request(
            &dir,
            url_port,
            "personal_sign",
            json!(["hello", "0x0000000000000000000000000000000000000001"]),
            true,
        );
        assert_eq!(mismatch.action, "respond");
        assert!(mismatch.payload.contains("4100"));
        let typed = request(
            &dir,
            url_port,
            "personal_sign",
            json!([r#"{"types":{},"primaryType":"Mail"}"#, ADDRESS]),
            true,
        );
        assert!(typed.payload.contains("-32602"), "{}", typed.payload);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn unapproved_origin_cannot_sign() {
        let dir = temp_profile("unapproved", 18021, false);
        // منفذ آخر = أصل غير موافق عليه.
        let out = request(
            &dir,
            18022,
            "personal_sign",
            json!(["hello", ADDRESS]),
            true,
        );
        assert_eq!(out.action, "respond");
        assert!(out.payload.contains("4100"));
        assert_eq!(out.reason, "wallet-account-not-authorized");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn typed_data_v4_brave_vector_and_chain_guard() {
        // متجه EIP-712 كما في اختبار Brave نفسه
        // (eth_request_helper_unittest.cc): بصمة
        // الرسالة be609aee… لبيانات Ether Mail.
        let data = json!({
            "types": {
                "EIP712Domain": [
                    {"name": "name", "type": "string"},
                    {"name": "version", "type": "string"},
                    {"name": "chainId", "type": "uint256"},
                    {"name": "verifyingContract", "type": "address"}
                ],
                "Mail": [
                    {"name": "from", "type": "Person"},
                    {"name": "to", "type": "Person"},
                    {"name": "contents", "type": "string"}
                ],
                "Person": [
                    {"name": "name", "type": "string"},
                    {"name": "wallet", "type": "address"}
                ]
            },
            "primaryType": "Mail",
            "domain": {
                "name": "Ether Mail",
                "version": "1",
                "chainId": 1,
                "verifyingContract": "0xCcCCccccCCCCcCCCCCCcCcCccCcCCCcCcccccccC"
            },
            "message": {
                "from": {"name": "Cow", "wallet": "0xCD2a3d9F938E13CD947Ec05AbC7FE734Df8DD826"},
                "to": {"name": "Bob", "wallet": "0xbBbBBBBbbBBBbbbBbbBbbbbBBbBbbbbBbBbbBBbB"},
                "contents": "Hello, Bob!"
            }
        });
        let (digest, summary) = typed_data_digest(&data, 1).unwrap();
        assert_eq!(
            to_hex(&digest),
            "be609aee343fb3c4b28e1df9e632fca64fcfaede20f02e86244efddf30957bd2"
        );
        assert!(summary.contains("Ether Mail"));
        // سلسلة نطاق غريبة ونوع مجهول: رفض مغلق.
        let mut wrong_chain = data.clone();
        wrong_chain["domain"]["chainId"] = json!(137);
        assert!(typed_data_digest(&wrong_chain, 1).is_none());
        let mut bad_type = data.clone();
        bad_type["types"]["Mail"][2]["type"] = json!("uint7");
        assert!(typed_data_digest(&bad_type, 1).is_none());
        // مصفوفات وint سالب وbytesN تعمل، وفائض مدى لا.
        let array_data = json!({
            "types": {
                "EIP712Domain": [{"name": "name", "type": "string"}],
                "Batch": [
                    {"name": "values", "type": "int8[]"},
                    {"name": "tag", "type": "bytes4"}
                ]
            },
            "primaryType": "Batch",
            "domain": {"name": "Test"},
            "message": {"values": [-128, 0, 127], "tag": "0xdeadbeef"}
        });
        assert!(typed_data_digest(&array_data, 1).is_some());
        let mut overflow = array_data.clone();
        overflow["message"]["values"] = json!([128]);
        assert!(typed_data_digest(&overflow, 1).is_none());
    }

    #[test]
    fn rpc_endpoint_validation_and_read_flow() {
        let dir = temp_profile("rpc", 18031, true);
        assert_eq!(
            configured_rpc_endpoint(&dir).as_deref(),
            Some("http://127.0.0.1:9/rpc")
        );
        for bad in [
            "http://example.com/rpc",
            "https://user:pass@example.com/rpc",
            "ftp://127.0.0.1/rpc",
            "https://example.com/rpc#frag",
        ] {
            std::fs::write(
                dir.join("profile.txt"),
                format!("{RPC_URL_PROFILE_KEY}={bad}\n"),
            )
            .unwrap();
            assert!(configured_rpc_endpoint(&dir).is_none(), "{bad}");
        }
        std::fs::write(
            dir.join("profile.txt"),
            format!("{RPC_URL_PROFILE_KEY}=https://rpc.example/v1/key\n"),
        )
        .unwrap();
        assert!(configured_rpc_endpoint(&dir).is_some());
        std::fs::write(
            dir.join("profile.txt"),
            format!("{RPC_URL_PROFILE_KEY}=http://127.0.0.1:9/rpc\n"),
        )
        .unwrap();
        // قراءة: مواصفة RPC للمضيف، ورد متحقق منه.
        let out = request(
            &dir,
            18031,
            "eth_call",
            json!([{"to": ADDRESS}, "latest"]),
            true,
        );
        assert_eq!(out.action, "rpc");
        assert_eq!(out.rpc_endpoint, "http://127.0.0.1:9/rpc");
        assert!(out.payload.contains("\"eth_call\""));
        let body = json!({"jsonrpc": "2.0", "id": out.rpc_id, "result": "0x1234"}).to_string();
        let done = wallet_rpc_result(&dir, out.rpc_id, 200, &body, false);
        assert_eq!(done.action, "respond");
        assert!(done.payload.contains("0x1234"), "{}", done.payload);
        // معرّف غريب وحالة فاشلة وخطأ RPC: فشل مغلق.
        let out = request(&dir, 18031, "eth_blockNumber", json!([]), true);
        let wrong_id = json!({"jsonrpc": "2.0", "id": 999999, "result": "0x1"}).to_string();
        let done = wallet_rpc_result(&dir, out.rpc_id, 200, &wrong_id, false);
        assert!(done.payload.contains("-32603"));
        let out = request(&dir, 18031, "eth_blockNumber", json!([]), true);
        let done = wallet_rpc_result(&dir, out.rpc_id, 500, "{}", false);
        assert!(done.payload.contains("-32603"));
        let out = request(&dir, 18031, "eth_blockNumber", json!([]), true);
        let err_body = json!({
            "jsonrpc": "2.0", "id": out.rpc_id,
            "error": {"code": -32602, "message": "bad params"}
        })
        .to_string();
        let done = wallet_rpc_result(&dir, out.rpc_id, 200, &err_body, false);
        assert!(done.payload.contains("-32602"), "{}", done.payload);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn send_transaction_full_rpc_sequence() {
        let dir = temp_profile("sendtx", 18041, true);
        let tx = json!([{
            "from": ADDRESS,
            "to": "0x3535353535353535353535353535353535353535",
            "value": "0xde0b6b3a7640000",
            "gas": "0x5208",
            "data": "0x"
        }]);
        // EIP-1559 fields ترفض لا تُسقط صامتًا.
        let mut eip1559 = tx.clone();
        eip1559[0]["maxFeePerGas"] = json!("0x1");
        let out = request(&dir, 18041, "eth_sendTransaction", eip1559, true);
        assert_eq!(out.action, "respond");
        assert!(out.payload.contains("-32603"));
        // موافقة نافذة بملخص قيمة/عنوان.
        let out = request(&dir, 18041, "eth_sendTransaction", tx, true);
        assert_eq!(out.action, "prompt");
        assert!(
            out.prompt_summary.contains("1 ETH"),
            "{}",
            out.prompt_summary
        );
        let step = wallet_sign_resolve(&dir, out.pending_id, "approve", PASSWORD);
        assert_eq!(step.action, "rpc");
        assert!(step.payload.contains("eth_chainId"));
        // سلسلة نقطة غريبة: لا توقيع ولا إرسال.
        let body = json!({"jsonrpc": "2.0", "id": step.rpc_id, "result": "0x89"}).to_string();
        let aborted = wallet_rpc_result(&dir, step.rpc_id, 200, &body, false);
        assert_eq!(aborted.reason, "wallet-rpc-chain-mismatch");
        // تسلسل كامل: chain -> nonce -> gasPrice ->
        // توقيع محلي -> sendRaw -> بصمة.
        let out = request(
            &dir,
            18041,
            "eth_sendTransaction",
            json!([{
                "from": ADDRESS,
                "to": "0x3535353535353535353535353535353535353535",
                "value": "0x0",
                "gas": "0x5208"
            }]),
            true,
        );
        let step = wallet_sign_resolve(&dir, out.pending_id, "approve", "");
        let body = json!({"jsonrpc": "2.0", "id": step.rpc_id, "result": "0x1"}).to_string();
        let step = wallet_rpc_result(&dir, step.rpc_id, 200, &body, false);
        assert!(
            step.payload.contains("eth_getTransactionCount"),
            "{}",
            step.payload
        );
        let body = json!({"jsonrpc": "2.0", "id": step.rpc_id, "result": "0x9"}).to_string();
        let step = wallet_rpc_result(&dir, step.rpc_id, 200, &body, false);
        assert!(step.payload.contains("eth_gasPrice"), "{}", step.payload);
        let body =
            json!({"jsonrpc": "2.0", "id": step.rpc_id, "result": "0x4a817c800"}).to_string();
        let step = wallet_rpc_result(&dir, step.rpc_id, 200, &body, false);
        assert!(
            step.payload.contains("eth_sendRawTransaction"),
            "{}",
            step.payload
        );
        // المعاملة الموقعة في الجسم تحمل v ‏EIP-155
        // ‏(0x25/0x26) ولا مفتاح خاصًا.
        assert!(!step.payload.contains(&"0".repeat(63)));
        let hash = format!("0x{}", "ab".repeat(32));
        let body = json!({"jsonrpc": "2.0", "id": step.rpc_id, "result": hash}).to_string();
        let done = wallet_rpc_result(&dir, step.rpc_id, 200, &body, false);
        assert_eq!(done.reason, "wallet-rpc-tx-sent");
        assert!(done.payload.contains(&hash));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn switch_chain_and_forbidden_methods() {
        let dir = temp_profile("switch", 18051, false);
        let out = request(
            &dir,
            18051,
            "wallet_switchEthereumChain",
            json!([{"chainId": "0x1"}]),
            true,
        );
        assert!(out.payload.contains("null"), "{}", out.payload);
        let out = request(
            &dir,
            18051,
            "wallet_switchEthereumChain",
            json!([{"chainId": "0x89"}]),
            true,
        );
        assert!(out.payload.contains("4902"), "{}", out.payload);
        // إضافة سلسلة بنقطة مستخدم: موافقة ثم تبديل.
        let out = request(
            &dir,
            18051,
            "wallet_addEthereumChain",
            json!([{"chainId":"0x89","chainName":"Test Chain","rpcUrls":["http://127.0.0.1:9/rpc"]}]),
            true,
        );
        assert_eq!(out.action, "prompt", "{}", out.payload);
        let out = wallet_sign_resolve(&dir, out.pending_id, "approve", "");
        assert_eq!(out.action, "respond");
        assert_eq!(selected_chain_id(&dir), 137);
        assert!(out.payload.contains("chainChanged"));
        let out = request(&dir, 18051, "eth_chainId", json!([]), true);
        assert!(out.payload.contains("0x89"), "{}", out.payload);
        // عودة للسلسلة 1 بموافقة نافذة.
        let out = request(
            &dir,
            18051,
            "wallet_switchEthereumChain",
            json!([{"chainId":"0x1"}]),
            true,
        );
        assert_eq!(out.action, "prompt");
        let out = wallet_sign_resolve(&dir, out.pending_id, "approve", "");
        assert_eq!(out.action, "respond");
        assert_eq!(selected_chain_id(&dir), 1);
        for method in ["eth_sign", "eth_signTransaction", "personal_ecRecover"] {
            let out = request(&dir, 18051, method, json!([]), true);
            assert!(out.payload.contains("4200"), "{method}");
        }
        // بلا نقطة RPC: قراءة 4200 صريحة لا اختراع.
        let out = request(&dir, 18051, "eth_call", json!([{}, "latest"]), true);
        assert_eq!(out.reason, "wallet-rpc-not-configured");
        assert!(out.payload.contains("4200"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn team13_unknown_method_raw_tx_and_tx_fields_fail_closed() {
        let dir = temp_profile("team13", 18061, true);
        // طريقة مجهولة لا تمر لنقطة RPC المستخدم أعمى.
        for method in ["debug_traceTransaction", "eth_subscribe", "admin_peers"] {
            let out = request(&dir, 18061, method, json!([]), true);
            assert_eq!(out.action, "respond", "{method}");
            assert!(out.payload.contains("4200"), "{method}");
        }
        // بث خام من أصل غير موافق عليه: 4100؛ ومن
        // موافق عليه يمر لنقطة المستخدم.
        let raw = format!("0x{}", "11".repeat(40));
        let out = request(&dir, 18062, "eth_sendRawTransaction", json!([raw]), true);
        assert_eq!(out.action, "respond");
        assert!(out.payload.contains("4100"), "{}", out.payload);
        let out = request(&dir, 18061, "eth_sendRawTransaction", json!([raw]), true);
        assert_eq!(out.action, "rpc");
        // حقول معاملة لا نوقّعها لا تُسقط صامتًا.
        for extra in [
            json!({"accessList": []}),
            json!({"type": "0x2"}),
            json!({"unknownField": 1}),
        ] {
            let mut tx = json!([{
                "from": ADDRESS,
                "to": "0x3535353535353535353535353535353535353535",
                "value": "0x0", "gas": "0x5208"
            }]);
            tx[0]
                .as_object_mut()
                .unwrap()
                .extend(extra.as_object().unwrap().clone());
            let out = request(&dir, 18061, "eth_sendTransaction", tx, true);
            assert_eq!(out.action, "respond", "{extra}");
            assert!(out.payload.contains("-32603"), "{extra}");
        }
        // نقطة RPC بسلطة مئوية التشفير مرفوضة.
        assert!(!validate_rpc_endpoint("https://%65xample.com/rpc"));
        assert!(!validate_rpc_endpoint(
            "https://example.com\\@evil.example/rpc"
        ));
        // رسالة طويلة: اقتطاع عرض صريح مع بصمة كاملة.
        let long = "hello world! ".repeat(80);
        let out = request(&dir, 18061, "personal_sign", json!([long, ADDRESS]), true);
        assert_eq!(out.action, "prompt");
        assert!(
            out.prompt_summary.contains("display truncated: 1040 bytes"),
            "{}",
            out.prompt_summary
        );
        assert!(out.prompt_summary.contains("keccak256 0x"));
        let _ = wallet_sign_resolve(&dir, out.pending_id, "reject", "");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn team13_expired_pending_responds_and_tx_chain_is_captured() {
        let dir = temp_profile("team13tx", 18071, true);
        assert!(save_rpc_config(&dir, 137, "http://127.0.0.1:10/rpc", false));
        // معلّق منتهٍ: رد 4001 للصفحة لا تعليق أبدي.
        let out = request(
            &dir,
            18071,
            "personal_sign",
            json!(["hello", ADDRESS]),
            true,
        );
        assert_eq!(out.action, "prompt");
        {
            let mut guard = pending_signs().lock().unwrap();
            for entry in guard.iter_mut() {
                if entry.id == out.pending_id {
                    entry.created_unix -= PENDING_TTL_SECS + 10;
                }
            }
        }
        let expired = wallet_sign_resolve(&dir, out.pending_id, "approve", PASSWORD);
        assert_eq!(expired.action, "respond");
        assert_eq!(expired.reason, "wallet-pending-expired");
        assert!(expired.payload.contains("4001"), "{}", expired.payload);
        // معاملة وُوفق عليها على سلسلة 1 ثم بُدّلت
        // المختارة أثناء RPC: لا إعادة توجيه لسلسلة
        // 137؛ نقطة وتوقيع سلسلة الموافقة وحدهما.
        let out = request(
            &dir,
            18071,
            "eth_sendTransaction",
            json!([{
                "from": ADDRESS,
                "to": "0x3535353535353535353535353535353535353535",
                "value": "0x0", "gas": "0x5208",
                "nonce": "0x9", "gasPrice": "0x1"
            }]),
            true,
        );
        assert_eq!(out.action, "prompt");
        let step = wallet_sign_resolve(&dir, out.pending_id, "approve", PASSWORD);
        assert_eq!(step.action, "rpc");
        assert_eq!(step.rpc_endpoint, "http://127.0.0.1:9/rpc");
        assert!(set_selected_chain(&dir, 137));
        assert_eq!(selected_chain_id(&dir), 137);
        let body = json!({"jsonrpc": "2.0", "id": step.rpc_id, "result": "0x1"}).to_string();
        let step = wallet_rpc_result(&dir, step.rpc_id, 200, &body, false);
        assert_eq!(step.action, "rpc", "{}", step.payload);
        assert!(step.payload.contains("eth_sendRawTransaction"));
        assert_eq!(step.rpc_endpoint, "http://127.0.0.1:9/rpc");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
