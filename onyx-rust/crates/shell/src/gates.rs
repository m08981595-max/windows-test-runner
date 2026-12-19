//! TEAM10-GATES — بوابات الأسطح الستة الباقية بعد
//! TEAM9-REVIEW: CDM/Widevine، مصدر حكم التهديد،
//! حقن مزوّد محفظة، رسم PDF نقطي، وجلب قوائم
//! الإضافات/المكوّنات وتحديث PSST.
//!
//! القاعدة (SPEC بنود 6/18/25): تنفيذ حقيقي حيث
//! يمكن محليًا بأمان وتراخيص سليمة، وبوابة صريحة
//! مختبرة حيث يتعذر خارجيًا — بلا ادعاء قدرة غير
//! قائمة وبلا وجهات/مفاتيح Brave أو Google.
//!
//! ما يعمل هنا فعلًا:
//! - CDM: اكتشاف/تحقق مكوّن Widevine موجود محليًا
//!   أصلًا في البروفايل (بنية/مانيفست/سحر ثنائي/
//!   بصمة/حصر روابط) بلا تحميله أو تنفيذه. جلب
//!   CDM نفسه ترخيص Google ويبقى بوابة صريحة.
//! - تهديد: حكم محلي حقيقي (قائمة محلية منتهية
//!   الصلاحية بصرامة، بصمات/مضيفون، سحر ملف مقابل
//!   امتداده). المحلي لا يصنع «آمن» من فراغ: غياب
//!   إشارة ليس سماحًا، والسماح المحلي وحده بقائمة
//!   طازجة وبصمة مسموحة صراحة.
//! - محفظة: سكربت حقن مزوّد EIP-1193/EIP-6963
//!   حقيقي (لا يدهس مزوّدًا قائمًا، لا مفاتيح في
//!   الصفحة، الطلبات للمضيف بمعرّف وحده في السجل)
//!   وتصنيف/تحقق طلبات في Rust. توصيله بحقن
//!   cef-host خطوة مضيف معلنة، خارج نطاقنا.
//! - PDF: فحص بنية حقيقي دائمًا، ورسم نقطي حقيقي
//!   بمحرّك نظامي موجود أصلًا (poppler `pdftoppm`)
//!   إن وُجد — استدعاء خارجي لا تضمين ولا ربط،
//!   فلا التزام GPL على ثنائينا؛ وغيابه بوابة صريحة
//!   حتى محرّك مضيف CEF/PDFium. لا رسم مخترع.
//! - جلب: خط تحديث موقّع بالبصمة كامل محليًا
//!   (تحقق وجهة/مانيفست/طزاجة/أحادية إصدار/حجم/
//!   SHA-256/تثبيت ذري/لا رجوع إصدار) فوق نقل
//!   محقون؛ بلا وجهة مقابلنا = `NeedsOwnService`
//!   صريحة، ونقل مجلد محلي يعمل فعلًا للمرآة/اختبار.
//!
//! ما ليس هنا: لا شبكة مخترعة ولا خدمة منشورة ولا
//! CDM مجلوب ولا حكم سحابي ولا توقيع محفظة في
//! صفحة ولا PDFium مضمّن. كل نتيجة تحمل بوابتها
//! بنوعها وسببها نصًا ثابتًا قابلًا للعرض/السجل.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use crate::stage6_core::write_atomic_bytes;
use crate::wallet_stage5::sha256_hex;

/// بوابة قدرة واحدة من الست: من يملك الخطوة التالية
/// فعلًا. `ReadyLocal` وحدها تعني أن الفعل تم محليًا؛
/// غيرها لا يُقرأ قدرة قائمة.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CapabilityGate {
    /// تم محليًا فعلًا (فحص/حكم/رسم/تثبيت) بدليل في النتيجة.
    ReadyLocal,
    /// القرار/السكربت جاهز؛ التطبيق عند مضيف CEF
    /// (حقن/تسجيل CDM) لم يحدث في هذه الوحدة.
    PendingHost,
    /// الخطوة خدمة مقابلنا/ترخيص خارجي لم يقم
    /// (جلب CDM، مصدر حكم سحابي، وجهة تحديث).
    NeedsOwnService,
    /// القرار نفسه يمنع الفعل؛ لا خطوة تالية.
    BlockedByDecision,
    /// قدرة محلية اختيارية غائبة على هذا الجهاز
    /// (محرّك PDF نظامي)؛ ليست عطلًا ولا ادعاء.
    UnavailableLocal,
}

impl CapabilityGate {
    pub fn label(self) -> &'static str {
        match self {
            CapabilityGate::ReadyLocal => "ReadyLocal",
            CapabilityGate::PendingHost => "PendingHost",
            CapabilityGate::NeedsOwnService => "NeedsOwnService",
            CapabilityGate::BlockedByDecision => "BlockedByDecision",
            CapabilityGate::UnavailableLocal => "UnavailableLocal",
        }
    }
    /// هل يجوز عرض القدرة للمستخدم كقائمة؟ المحلي
    /// المنجز وحده؛ الباقي بوابات تُعرض كما هي.
    pub fn capability_present(self) -> bool {
        matches!(self, CapabilityGate::ReadyLocal)
    }
}

/// مقارنة إصدار نقطي رقمي (`4.10.1` > `4.9.9`)؛
/// أي مكوّن غير رقمي يرفض الإصدار كله (`None`) فلا
/// مقارنة نصية تخدع أحادية التحديث.
pub fn parse_version(text: &str) -> Option<Vec<u64>> {
    let text = text.trim();
    if text.is_empty() || text.len() > 64 {
        return None;
    }
    let mut parts = Vec::new();
    for part in text.split('.') {
        if part.is_empty() || part.len() > 10 || !part.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        parts.push(part.parse::<u64>().ok()?);
    }
    Some(parts)
}

pub fn version_cmp(a: &str, b: &str) -> Option<std::cmp::Ordering> {
    let (a, b) = (parse_version(a)?, parse_version(b)?);
    for i in 0..a.len().max(b.len()) {
        let ord = a
            .get(i)
            .copied()
            .unwrap_or(0)
            .cmp(&b.get(i).copied().unwrap_or(0));
        if ord != std::cmp::Ordering::Equal {
            return Some(ord);
        }
    }
    Some(std::cmp::Ordering::Equal)
}

fn is_sha256_hex(text: &str) -> bool {
    text.len() == 64
        && text
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

// ---------- 1) CDM / Widevine: فحص محلي، جلب بوابة ----------

/// منصة مكوّن CDM كما بنية مجلد Chromium
/// (`_platform_specific/<platform>/`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CdmPlatform {
    LinuxX64,
    LinuxArm64,
    WindowsX64,
    WindowsArm64,
    MacX64,
    MacArm64,
}

impl CdmPlatform {
    pub fn current() -> Self {
        match (std::env::consts::OS, std::env::consts::ARCH) {
            ("windows", "aarch64") => CdmPlatform::WindowsArm64,
            ("windows", _) => CdmPlatform::WindowsX64,
            ("macos", "aarch64") => CdmPlatform::MacArm64,
            ("macos", _) => CdmPlatform::MacX64,
            (_, "aarch64") => CdmPlatform::LinuxArm64,
            _ => CdmPlatform::LinuxX64,
        }
    }
    fn dir_name(self) -> &'static str {
        match self {
            CdmPlatform::LinuxX64 => "linux_x64",
            CdmPlatform::LinuxArm64 => "linux_arm64",
            CdmPlatform::WindowsX64 => "win_x64",
            CdmPlatform::WindowsArm64 => "win_arm64",
            CdmPlatform::MacX64 => "mac_x64",
            CdmPlatform::MacArm64 => "mac_arm64",
        }
    }
    fn lib_name(self) -> &'static str {
        match self {
            CdmPlatform::WindowsX64 | CdmPlatform::WindowsArm64 => "widevinecdm.dll",
            CdmPlatform::MacX64 | CdmPlatform::MacArm64 => "libwidevinecdm.dylib",
            _ => "libwidevinecdm.so",
        }
    }
    /// سحر الثنائي المتوقع للمنصة: ELF/MZ/Mach-O.
    fn magic_ok(self, head: &[u8]) -> bool {
        match self {
            CdmPlatform::WindowsX64 | CdmPlatform::WindowsArm64 => head.starts_with(b"MZ"),
            CdmPlatform::MacX64 | CdmPlatform::MacArm64 => {
                head.starts_with(&[0xcf, 0xfa, 0xed, 0xfe])
                    || head.starts_with(&[0xca, 0xfe, 0xba, 0xbe])
            }
            _ => head.starts_with(&[0x7f, b'E', b'L', b'F']),
        }
    }
}

/// نظام مفاتيح EME الوحيد الذي نعرفه؛ غيره رفض
/// صريح لا وعد تشغيل (لا PlayReady/FairPlay عندنا).
pub fn key_system_gate(key_system: &str) -> CapabilityGate {
    match key_system {
        "com.widevine.alpha" => CapabilityGate::NeedsOwnService,
        _ => CapabilityGate::BlockedByDecision,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CdmProbe {
    /// مكوّن محلي سليم البنية وجد فعلًا؛ التسجيل/
    /// التحميل عند مضيف CEF (`PendingHost`) ولم
    /// يُحمَّل أو يُنفَّذ هنا، ولا ادعاء تشغيل DRM.
    PresentUnverified {
        version: String,
        lib_path: PathBuf,
        lib_size: u64,
        lib_sha256: String,
        gate: CapabilityGate,
    },
    /// لا مكوّن في البروفايل: جلبه ترخيص/خدمة
    /// خارجية (`NeedsOwnService`) لا يُخترع محليًا.
    Absent { gate: CapabilityGate },
    /// وُجد شيء لكنه فاسد/هارب برابط/غير مطابق:
    /// يُرفض بسبب ثابت ولا يُستعمل.
    Invalid {
        reason: &'static str,
        gate: CapabilityGate,
    },
}

impl CdmProbe {
    pub fn gate(&self) -> CapabilityGate {
        match self {
            CdmProbe::PresentUnverified { gate, .. }
            | CdmProbe::Absent { gate }
            | CdmProbe::Invalid { gate, .. } => *gate,
        }
    }
}

const CDM_MIN_LIB_BYTES: u64 = 4096;
const CDM_MAX_LIB_BYTES: u64 = 64 * 1024 * 1024;

/// فحص مكوّن Widevine موجود أصلًا تحت
/// `<profile>/WidevineCdm/<version>/`. قراءة فقط:
/// لا تحميل مكتبة ولا تنفيذ ولا شبكة. أعلى إصدار
/// سليم يفوز؛ رابط رمزي يهرب من البروفايل يرفض
/// المكوّن كله (لا نتبع مكتبة مزروعة من خارجه).
pub fn probe_cdm(profile_dir: &Path, platform: CdmPlatform) -> CdmProbe {
    let root = profile_dir.join("WidevineCdm");
    let Ok(entries) = std::fs::read_dir(&root) else {
        return CdmProbe::Absent {
            gate: CapabilityGate::NeedsOwnService,
        };
    };
    let mut versions: Vec<String> = entries
        .filter_map(|e| e.ok())
        .filter(|e| e.path().is_dir())
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|name| parse_version(name).is_some())
        .collect();
    if versions.is_empty() {
        return CdmProbe::Absent {
            gate: CapabilityGate::NeedsOwnService,
        };
    }
    versions.sort_by(|a, b| version_cmp(a, b).unwrap_or(std::cmp::Ordering::Equal));
    let version = versions.pop().unwrap();
    let invalid = |reason: &'static str| CdmProbe::Invalid {
        reason,
        gate: CapabilityGate::NeedsOwnService,
    };
    let version_dir = root.join(&version);
    // حصر الروابط للمانيفست ومجلد الإصدار أيضًا لا
    // للمكتبة وحدها (مراجعة TEAM10): مانيفست مربوط
    // من خارج البروفايل لا يُقرأ ولا يعرّف المكوّن.
    let Ok(profile_real) = std::fs::canonicalize(profile_dir) else {
        return invalid("cdm-profile-missing");
    };
    let (Ok(version_real), Ok(manifest_real)) = (
        std::fs::canonicalize(&version_dir),
        std::fs::canonicalize(version_dir.join("manifest.json")),
    ) else {
        return invalid("cdm-manifest-missing-or-oversize");
    };
    if !version_real.starts_with(&profile_real) || !manifest_real.starts_with(&profile_real) {
        return invalid("cdm-manifest-escapes-profile");
    }
    // مانيفست المكوّن: اسم Widevine وإصدار يطابق المجلد.
    let manifest_text = match std::fs::read_to_string(&manifest_real) {
        Ok(text) if text.len() <= 64 * 1024 => text,
        _ => return invalid("cdm-manifest-missing-or-oversize"),
    };
    let manifest: serde_json::Value = match serde_json::from_str(&manifest_text) {
        Ok(value) => value,
        Err(_) => return invalid("cdm-manifest-invalid-json"),
    };
    let name_ok = manifest
        .get("name")
        .and_then(|v| v.as_str())
        .map(|n| n.to_ascii_lowercase().contains("widevine"))
        .unwrap_or(false);
    let manifest_version = manifest
        .get("version")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    if !name_ok {
        return invalid("cdm-manifest-name-mismatch");
    }
    if version_cmp(manifest_version, &version) != Some(std::cmp::Ordering::Equal) {
        return invalid("cdm-manifest-version-mismatch");
    }
    let lib_path = version_dir
        .join("_platform_specific")
        .join(platform.dir_name())
        .join(platform.lib_name());
    // حصر الروابط: المكتبة الحقيقية داخل البروفايل.
    let Ok(lib_real) = std::fs::canonicalize(&lib_path) else {
        return invalid("cdm-library-missing");
    };
    if !lib_real.starts_with(&profile_real) {
        return invalid("cdm-library-escapes-profile");
    }
    // قراءة مربوطة بمقبض واحد (تخفيف TOCTOU بين
    // الفحص والقراءة): الحجم والبايتات من المقبض
    // نفسه، وعلى Unix يطابق dev/ino المسار المحصور.
    // البصمة الناتجة تصف الموجود فقط؛ مصدر مرجع
    // موثوق لمقارنتها غير قائم (عيب صريح في التقرير).
    use std::io::Read as _;
    let mut lib_file = match std::fs::File::open(&lib_real) {
        Ok(f) => f,
        Err(_) => return invalid("cdm-library-unreadable"),
    };
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt as _;
        let (Ok(handle_meta), Ok(path_meta)) = (lib_file.metadata(), std::fs::metadata(&lib_real))
        else {
            return invalid("cdm-library-unreadable");
        };
        if handle_meta.dev() != path_meta.dev() || handle_meta.ino() != path_meta.ino() {
            return invalid("cdm-library-swapped-during-probe");
        }
    }
    let size = lib_file.metadata().map(|m| m.len()).unwrap_or(0);
    if !(CDM_MIN_LIB_BYTES..=CDM_MAX_LIB_BYTES).contains(&size) {
        return invalid("cdm-library-size-out-of-range");
    }
    let mut bytes = Vec::with_capacity(size as usize);
    if lib_file
        .by_ref()
        .take(CDM_MAX_LIB_BYTES + 1)
        .read_to_end(&mut bytes)
        .is_err()
        || bytes.len() as u64 != size
    {
        return invalid("cdm-library-unreadable");
    }
    if !platform.magic_ok(&bytes) {
        return invalid("cdm-library-magic-mismatch");
    }
    CdmProbe::PresentUnverified {
        version,
        lib_path: lib_real,
        lib_size: size,
        lib_sha256: sha256_hex(&bytes),
        // موجود محليًا لكن تسجيله في CEF وتفعيله
        // خطوة مضيف؛ التشغيل غير مدّعى هنا.
        gate: CapabilityGate::PendingHost,
    }
}

// ---------- 2) حكم تهديد محلي: حقيقي، بلا «آمن» مخترع ----------

/// فعل الحكم المحلي وحده. لا `Allow` عام: السماح
/// المحلي ببصمة مسموحة صراحة في قائمة طازجة فقط،
/// وغياب إشارة (`NoLocalSignal`) ليس سماحًا أبدًا.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LocalThreatAction {
    Block,
    Allowlisted,
    NoLocalSignal,
    UnknownNeverSafe,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThreatReason {
    ListedHash,
    ListedHost,
    AllowlistedHash,
    ExecutableMasqueradingAsDocument,
    ScriptMasqueradingAsDocument,
    DoubleExtension,
    DangerousExtensionWithExecutableContent,
    StaleOrMissingList,
    EncryptedOrUnreadableContent,
}

impl ThreatReason {
    pub fn label(self) -> &'static str {
        match self {
            ThreatReason::ListedHash => "listed-hash",
            ThreatReason::ListedHost => "listed-host",
            ThreatReason::AllowlistedHash => "allowlisted-hash",
            ThreatReason::ExecutableMasqueradingAsDocument => "executable-masquerade",
            ThreatReason::ScriptMasqueradingAsDocument => "script-masquerade",
            ThreatReason::DoubleExtension => "double-extension",
            ThreatReason::DangerousExtensionWithExecutableContent => {
                "dangerous-extension-executable"
            }
            ThreatReason::StaleOrMissingList => "stale-or-missing-list",
            ThreatReason::EncryptedOrUnreadableContent => "unreadable-content",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalThreatVerdict {
    pub action: LocalThreatAction,
    pub reasons: Vec<ThreatReason>,
    /// بصمة المحتوى إن قُدّم، للسجل/المطابقة.
    pub sha256: Option<String>,
    /// الحكم المحلي تم فعلًا (`ReadyLocal`)؛ مصدر
    /// الحكم السحابي وحده باقٍ بوابة خدمة عند الدمج.
    pub gate: CapabilityGate,
}

/// قائمة تهديد محلية بصيغتنا الصريحة:
/// ```text
/// # onyx-threat-list v1
/// version: 3
/// expires: 1893456000
/// sha256:<64 hex>
/// host:evil.example
/// allow-sha256:<64 hex>
/// ```
/// أي سطر مجهول/فاسد يرفض القائمة كلها: قائمة
/// نصف مقروءة أخطر من غيابها المعلن.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalThreatList {
    pub version: u64,
    pub expires_unix: i64,
    pub blocked_hashes: BTreeSet<String>,
    pub blocked_hosts: BTreeSet<String>,
    pub allowed_hashes: BTreeSet<String>,
}

impl LocalThreatList {
    pub fn parse(text: &str) -> Result<Self, &'static str> {
        if text.len() > 4 * 1024 * 1024 {
            return Err("threat-list-oversize");
        }
        let mut version = None;
        let mut expires = None;
        let mut list = LocalThreatList {
            version: 0,
            expires_unix: 0,
            blocked_hashes: BTreeSet::new(),
            blocked_hosts: BTreeSet::new(),
            allowed_hashes: BTreeSet::new(),
        };
        for raw in text.lines() {
            let line = raw.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if let Some(v) = line.strip_prefix("version:") {
                version = v.trim().parse::<u64>().ok();
                if version.is_none() {
                    return Err("threat-list-version-invalid");
                }
            } else if let Some(v) = line.strip_prefix("expires:") {
                expires = v.trim().parse::<i64>().ok();
                if expires.is_none() {
                    return Err("threat-list-expires-invalid");
                }
            } else if let Some(v) = line.strip_prefix("allow-sha256:") {
                let v = v.trim().to_ascii_lowercase();
                if !is_sha256_hex(&v) {
                    return Err("threat-list-hash-invalid");
                }
                list.allowed_hashes.insert(v);
            } else if let Some(v) = line.strip_prefix("sha256:") {
                let v = v.trim().to_ascii_lowercase();
                if !is_sha256_hex(&v) {
                    return Err("threat-list-hash-invalid");
                }
                list.blocked_hashes.insert(v);
            } else if let Some(v) = line.strip_prefix("host:") {
                let host = normalize_host(v.trim()).ok_or("threat-list-host-invalid")?;
                list.blocked_hosts.insert(host);
            } else {
                return Err("threat-list-unknown-line");
            }
        }
        list.version = version.ok_or("threat-list-version-missing")?;
        list.expires_unix = expires.ok_or("threat-list-expires-missing")?;
        // بصمة في القائمتين تناقض يرفض القائمة كلها.
        if list
            .blocked_hashes
            .intersection(&list.allowed_hashes)
            .next()
            .is_some()
        {
            return Err("threat-list-hash-both-listed");
        }
        Ok(list)
    }

    pub fn is_fresh(&self, now_unix: i64) -> bool {
        now_unix < self.expires_unix
    }
}

/// تطبيع مضيف للمطابقة: صغير، نقطة أخيرة واحدة
/// اختيارية، مقاطع DNS صارمة (1..=63، حرف/رقم/شرطة
/// داخلية). `%` وأي ترميز/حرف غير ASCII مرفوض:
/// مضيف مئوي الترميز (`brave.com%2eevil.com`) كان
/// يمر فحص النطاقات المحظورة قبل إصلاح مراجعة
/// TEAM10؛ الأسماء الدولية بصيغة punycode فقط.
pub fn normalize_host(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    let host = trimmed
        .strip_suffix('.')
        .unwrap_or(trimmed)
        .to_ascii_lowercase();
    if host.is_empty() || host.len() > 253 || !host.is_ascii() {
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
    // شكل IPv4 رقمي كامل يجب أن يكون صالحًا فعلًا،
    // لا `999.1.1.1` يتخفى كمضيف.
    let labels: Vec<&str> = host.split('.').collect();
    if labels.len() == 4
        && labels.iter().all(|l| l.bytes().all(|b| b.is_ascii_digit()))
        && labels
            .iter()
            .any(|l| (l.len() > 1 && l.starts_with('0')) || l.parse::<u8>().is_err())
    {
        return None;
    }
    Some(host)
}

fn valid_port(text: &str) -> bool {
    !text.is_empty()
        && text.len() <= 5
        && text.bytes().all(|b| b.is_ascii_digit())
        && text
            .parse::<u32>()
            .map(|p| (1..=65535).contains(&p))
            .unwrap_or(false)
}

/// مضيف رابط/أصل (`scheme://[user@]host[:port]/…`).
/// منفذ فاسد/خارج المدى يرفض الرابط كله (كان يُقبل
/// `example.com:notaport` قبل مراجعة TEAM10)، وIPv6
/// بأقواس يُحلَّل ويُطبَّع (`[::1]` → `::1`).
pub fn host_of_url(url: &str) -> Option<String> {
    if url
        .chars()
        .any(|c| c.is_whitespace() || c.is_control() || c == '\\')
    {
        return None;
    }
    let rest = url.split_once("://")?.1;
    let authority = rest.split(['/', '?', '#']).next()?;
    let authority = authority.rsplit('@').next()?;
    if authority.is_empty() {
        return None;
    }
    if let Some(inner) = authority.strip_prefix('[') {
        let (ip, tail) = inner.split_once(']')?;
        if !tail.is_empty() {
            let port = tail.strip_prefix(':')?;
            if !valid_port(port) {
                return None;
            }
        }
        return match ip.parse::<std::net::IpAddr>() {
            Ok(std::net::IpAddr::V6(v6)) => Some(v6.to_string()),
            _ => None,
        };
    }
    let host = match authority.split_once(':') {
        Some((host, port)) => {
            if !valid_port(port) {
                return None;
            }
            host
        }
        None => authority,
    };
    normalize_host(host)
}

fn host_listed(host: &str, blocked: &BTreeSet<String>) -> bool {
    // مطابقة لاحقة بحد نقطة: evil.example يحجب
    // sub.evil.example ولا يحجب notevevil.example.
    blocked
        .iter()
        .any(|entry| host == entry || host.ends_with(&format!(".{entry}")))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ContentKind {
    Executable,
    Script,
    Zip,
    Pdf,
    Other,
}

fn sniff_content(bytes: &[u8]) -> ContentKind {
    if bytes.starts_with(b"MZ")
        || bytes.starts_with(&[0x7f, b'E', b'L', b'F'])
        || bytes.starts_with(&[0xcf, 0xfa, 0xed, 0xfe])
        || bytes.starts_with(&[0xca, 0xfe, 0xba, 0xbe])
        || bytes.starts_with(&[0xd0, 0xcf, 0x11, 0xe0])
    // OLE (مثبتات/مستندات قديمة)
    {
        ContentKind::Executable
    } else if bytes.starts_with(b"#!") {
        ContentKind::Script
    } else if bytes.starts_with(b"PK\x03\x04") {
        ContentKind::Zip
    } else if bytes.starts_with(b"%PDF-") {
        ContentKind::Pdf
    } else {
        ContentKind::Other
    }
}

const DOCUMENT_EXTS: &[&str] = &[
    "pdf", "doc", "docx", "xls", "xlsx", "ppt", "pptx", "txt", "jpg", "jpeg", "png", "gif", "mp3",
    "mp4", "csv", "rtf", "odt",
];
const DANGEROUS_EXTS: &[&str] = &[
    "exe", "scr", "com", "pif", "bat", "cmd", "ps1", "vbs", "vbe", "js", "jse", "wsf", "wsh",
    "hta", "jar", "msi", "msp", "dll", "cpl", "reg", "lnk", "iso", "img",
];

fn extensions_of(filename: &str) -> Vec<String> {
    let base = filename.rsplit(['/', '\\']).next().unwrap_or(filename);
    let mut parts = base.split('.');
    let _stem = parts.next();
    parts.map(|p| p.to_ascii_lowercase()).collect()
}

/// حكم محلي لموضوع (رابط + اسم ملف + محتوى اختياري).
/// قواعد صارمة: حجب القائمة يعمل حتى لو قدُمت
/// (حجب قديم أأمن من سماح قديم)، والسماح بالبصمة
/// بقائمة طازجة فقط، وتمويه تنفيذي/سكربتي كمستند
/// حجب بلا قائمة أصلًا، وغياب كل إشارة مع قائمة
/// غائبة/قديمة = مجهول لا آمن.
pub fn assess_local_threat(
    subject_url: &str,
    filename: &str,
    content: Option<&[u8]>,
    list: Option<&LocalThreatList>,
    now_unix: i64,
) -> LocalThreatVerdict {
    let mut reasons = Vec::new();
    let sha256 = content.map(sha256_hex);
    let fresh = list.map(|l| l.is_fresh(now_unix)).unwrap_or(false);

    if let (Some(list), Some(hash)) = (list, sha256.as_deref()) {
        if list.blocked_hashes.contains(hash) {
            reasons.push(ThreatReason::ListedHash);
        }
    }
    if let (Some(list), Some(host)) = (list, host_of_url(subject_url)) {
        if host_listed(&host, &list.blocked_hosts) {
            reasons.push(ThreatReason::ListedHost);
        }
    }

    let exts = extensions_of(filename);
    let last_ext = exts.last().map(String::as_str).unwrap_or("");
    let kind = content.map(sniff_content);
    if exts.len() >= 2 {
        let prev = exts[exts.len() - 2].as_str();
        // invoice.pdf.exe و invoice.exe.pdf كلاهما تمويه كلاسيكي.
        if (DOCUMENT_EXTS.contains(&prev) && DANGEROUS_EXTS.contains(&last_ext))
            || (DANGEROUS_EXTS.contains(&prev) && DOCUMENT_EXTS.contains(&last_ext))
        {
            reasons.push(ThreatReason::DoubleExtension);
        }
    }
    match kind {
        Some(ContentKind::Executable) if DOCUMENT_EXTS.contains(&last_ext) => {
            reasons.push(ThreatReason::ExecutableMasqueradingAsDocument)
        }
        Some(ContentKind::Script) if DOCUMENT_EXTS.contains(&last_ext) => {
            reasons.push(ThreatReason::ScriptMasqueradingAsDocument)
        }
        Some(ContentKind::Executable | ContentKind::Script)
            if DANGEROUS_EXTS.contains(&last_ext) =>
        {
            reasons.push(ThreatReason::DangerousExtensionWithExecutableContent)
        }
        _ => {}
    }

    let hard_block = reasons.iter().any(|r| {
        matches!(
            r,
            ThreatReason::ListedHash
                | ThreatReason::ListedHost
                | ThreatReason::ExecutableMasqueradingAsDocument
                | ThreatReason::ScriptMasqueradingAsDocument
                | ThreatReason::DoubleExtension
        )
    });
    if hard_block {
        return LocalThreatVerdict {
            action: LocalThreatAction::Block,
            reasons,
            sha256,
            gate: CapabilityGate::ReadyLocal,
        };
    }
    // امتداد خطير بمحتوى تنفيذي وحده تحذير مجهول
    // لا حجب قاطع: مثبتات شرعية كثيرة هكذا، والحسم
    // لمصدر حكم/مستخدم لا تخمين محلي.
    if !reasons.is_empty() {
        return LocalThreatVerdict {
            action: LocalThreatAction::UnknownNeverSafe,
            reasons,
            sha256,
            gate: CapabilityGate::ReadyLocal,
        };
    }
    if fresh {
        if let (Some(list), Some(hash)) = (list, sha256.as_deref()) {
            if list.allowed_hashes.contains(hash) {
                return LocalThreatVerdict {
                    action: LocalThreatAction::Allowlisted,
                    reasons: vec![ThreatReason::AllowlistedHash],
                    sha256,
                    gate: CapabilityGate::ReadyLocal,
                };
            }
        }
        return LocalThreatVerdict {
            action: LocalThreatAction::NoLocalSignal,
            reasons,
            sha256,
            gate: CapabilityGate::ReadyLocal,
        };
    }
    LocalThreatVerdict {
        action: LocalThreatAction::UnknownNeverSafe,
        reasons: vec![ThreatReason::StaleOrMissingList],
        sha256,
        gate: CapabilityGate::ReadyLocal,
    }
}

/// دمج حكم محلي مع حكم مصدر خارجي (`ThreatAction`
/// الجسر): الحجب من أي طرف يفوز، والسماح يحتاج
/// سماح المصدر الخارجي وغياب حجب محلي — المحلي
/// وحده لا يحوّل مجهولًا خارجيًا إلى سماح.
pub fn merge_threat_actions(
    local: LocalThreatAction,
    remote: crate::link_bridges::ThreatAction,
) -> crate::link_bridges::ThreatAction {
    use crate::link_bridges::ThreatAction;
    if local == LocalThreatAction::Block || remote == ThreatAction::Block {
        ThreatAction::Block
    } else if remote == ThreatAction::Allow
        && matches!(
            local,
            LocalThreatAction::NoLocalSignal | LocalThreatAction::Allowlisted
        )
    {
        ThreatAction::Allow
    } else {
        ThreatAction::UnknownNeverSafe
    }
}

// ---------- 3) مزوّد محفظة: حقن EIP-1193 حقيقي، مفاتيح خارج الصفحة ----------

/// تصنيف طريقة JSON-RPC محفظة قبل أي عرض/تنفيذ.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WalletMethodClass {
    /// قراءة عامة بلا حساب ولا توقيع.
    ReadOnly,
    /// حساب/توقيع/معاملة/إعداد: موافقة مستخدم صريحة.
    NeedsApproval,
    /// خطرة بذاتها (`eth_sign` يوقّع بلا سياق): رفض دائم.
    Forbidden,
    /// غير معروفة: رفض افتراضي، لا تمرير أعمى لمزوّد.
    Unknown,
}

pub fn classify_wallet_method(method: &str) -> WalletMethodClass {
    match method {
        "eth_chainId"
        | "net_version"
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
        | "web3_clientVersion"
        | "wallet_getCapabilities" => WalletMethodClass::ReadOnly,
        // eth_accounts يكشف حسابًا موصولًا: موافقة، لا قراءة حرة.
        "eth_accounts"
        | "eth_requestAccounts"
        | "wallet_requestPermissions"
        | "wallet_getPermissions"
        | "wallet_revokePermissions"
        | "personal_sign"
        | "eth_signTypedData"
        | "eth_signTypedData_v3"
        | "eth_signTypedData_v4"
        | "eth_sendTransaction"
        | "eth_sendRawTransaction"
        | "wallet_switchEthereumChain"
        | "wallet_addEthereumChain"
        | "wallet_watchAsset"
        | "wallet_sendCalls"
        | "wallet_getCallsStatus" => WalletMethodClass::NeedsApproval,
        "eth_sign" | "eth_signTransaction" | "personal_ecRecover" => WalletMethodClass::Forbidden,
        _ => WalletMethodClass::Unknown,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WalletRequestVerdict {
    pub class: WalletMethodClass,
    pub gate: CapabilityGate,
    pub reason: &'static str,
}

const WALLET_MAX_PARAMS_BYTES: usize = 64 * 1024;

/// تحقق طلب محفظة وصل المضيف من الصفحة: أصل آمن
/// (https أو localhost)، طريقة مصنفة، وparams
/// JSON صالحة محدودة الحجم بصيغة EIP-1193
/// (مصفوفة/كائن/غياب). لا تنفيذ هنا ولا مفتاح.
pub fn validate_wallet_request(
    origin: &str,
    method: &str,
    params_json: Option<&str>,
) -> WalletRequestVerdict {
    let blocked = |class, reason| WalletRequestVerdict {
        class,
        gate: CapabilityGate::BlockedByDecision,
        reason,
    };
    let class = classify_wallet_method(method);
    if !secure_origin(origin) {
        return blocked(class, "wallet-origin-not-secure");
    }
    match class {
        WalletMethodClass::Forbidden => return blocked(class, "wallet-method-forbidden"),
        WalletMethodClass::Unknown => return blocked(class, "wallet-method-unknown"),
        _ => {}
    }
    if let Some(params) = params_json {
        if params.len() > WALLET_MAX_PARAMS_BYTES {
            return blocked(class, "wallet-params-oversize");
        }
        match serde_json::from_str::<serde_json::Value>(params) {
            Ok(serde_json::Value::Array(_))
            | Ok(serde_json::Value::Object(_))
            | Ok(serde_json::Value::Null) => {}
            _ => return blocked(class, "wallet-params-invalid"),
        }
    }
    WalletRequestVerdict {
        class,
        // الحسم/التوقيع عند سطح محفظة المضيف بعد
        // موافقة المستخدم؛ الصفحة لا ترى مفتاحًا.
        gate: CapabilityGate::PendingHost,
        reason: match class {
            WalletMethodClass::ReadOnly => "wallet-read-only-pending-host",
            _ => "wallet-needs-user-approval",
        },
    }
}

/// أصل آمن لحقن محفظة/DRM: أصل مُسلسَل صارم
/// (`scheme://host[:port]` وشرطة أخيرة اختيارية
/// وحدها) — لا مسار ولا استعلام ولا اعتماد ولا
/// منفذ فاسد (كانت كلها تُقبل قبل مراجعة TEAM10).
/// https لأي مضيف صالح، وhttp لـloopback فقط
/// (`localhost`/`127.0.0.0/8`/`::1`).
pub fn secure_origin(origin: &str) -> bool {
    let Some((scheme, rest)) = origin.split_once("://") else {
        return false;
    };
    let scheme = scheme.to_ascii_lowercase();
    if scheme != "https" && scheme != "http" {
        return false;
    }
    let authority = rest.strip_suffix('/').unwrap_or(rest);
    if authority.is_empty()
        || authority.contains(['/', '?', '#', '@', '\\'])
        || authority
            .chars()
            .any(|c| c.is_whitespace() || c.is_control())
    {
        return false;
    }
    let Some(host) = host_of_url(&format!("{scheme}://{authority}")) else {
        return false;
    };
    if scheme == "https" {
        return true;
    }
    host == "localhost"
        || host == "::1"
        || host
            .parse::<std::net::Ipv4Addr>()
            .map(|ip| ip.is_loopback())
            .unwrap_or(false)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WalletProviderPlan {
    pub injection_js: String,
    /// الحقن نفسه عند مضيف CEF (`PendingHost`)؛
    /// السكربت جاهز ومختبر هنا، ولا ادعاء أنه حُقن.
    pub gate: CapabilityGate,
}

fn valid_chain_id_hex(chain_id: &str) -> bool {
    chain_id.len() >= 3
        && chain_id.len() <= 18
        && chain_id.starts_with("0x")
        && chain_id[2..].bytes().all(|b| b.is_ascii_hexdigit())
        && !chain_id[2..].starts_with('0')
}

fn valid_uuid(text: &str) -> bool {
    text.len() == 36
        && text.bytes().enumerate().all(|(i, b)| {
            if matches!(i, 8 | 13 | 18 | 23) {
                b == b'-'
            } else {
                b.is_ascii_hexdigit()
            }
        })
}

/// أيقونة EIP-6963 بهوية ONYX (مربع أسود وحرف O
/// أبيض وصاعقة صفراء) كـSVG data URI مرسوم عندنا؛
/// EIP-6963 يشترط أيقونة، والفارغة تُرفض عند dapps.
pub const WALLET_ICON_DATA_URI: &str = "data:image/svg+xml,%3Csvg%20xmlns=%27http://www.w3.org/2000/svg%27%20viewBox=%270%200%2064%2064%27%3E%3Crect%20width=%2764%27%20height=%2764%27%20rx=%2712%27%20fill=%27%23000%27/%3E%3Ccircle%20cx=%2732%27%20cy=%2734%27%20r=%2716%27%20fill=%27none%27%20stroke=%27%23fff%27%20stroke-width=%277%27/%3E%3Cpath%20d=%27M36%204%20L24%2022%20h8%20L28%2034%20L44%2014%20h-9%20z%27%20fill=%27%23ffcc00%27/%3E%3C/svg%3E";

/// سكربت حقن مزوّد `window.ethereum` (EIP-1193 +
/// إعلان EIP-6963 بهويتنا). ضمانات مدمجة:
/// - مزوّد قائم لا يُدهس ولا يُلفّ: `window.ethereum`
///   يبقى له، وإعلان EIP-6963 عندنا يخرج على أي حال
///   (اكتشاف متعدد المحافظ هو غرض 6963 أصلًا).
/// - لا حساب مكشوف ابتداءً (`selectedAddress=null`)،
///   ولا مفتاح/بذرة في الصفحة إطلاقًا، ولا انتحال
///   MetaMask (`isMetaMask:false` صراحة).
/// - `request` يعلّق وعدًا وينادي المضيف عبر
///   console بمعرّف وطريقة فقط — params لا تغادر
///   الصفحة ولا تدخل سجل console، والمضيف لا يوقّع
///   ولا ينفّذ بناءً على params قابلة للعبث بها من
///   الصفحة (حد ثقة القناة في `host_gates`).
/// - الرد بسكربت [`wallet_response_js`] وحده.
pub fn wallet_provider_plan(
    origin: &str,
    chain_id_hex: &str,
    announce_uuid: &str,
) -> Option<WalletProviderPlan> {
    if !secure_origin(origin) || !valid_chain_id_hex(chain_id_hex) || !valid_uuid(announce_uuid) {
        return None;
    }
    // chain_id/uuid مُتحقق منهما حرفيًا أعلاه، فالتضمين آمن.
    let injection_js = format!(
        r#";(function(){{try{{
 if(window.__onyxWalletProvider)return;
 var pending=new Map();var listeners={{}};var nextId=1;
 var provider={{
  isOnyxRust:true,isMetaMask:false,chainId:'{chain_id_hex}',
  networkVersion:String(parseInt('{chain_id_hex}',16)),
  selectedAddress:null,
  isConnected:function(){{return true;}},
  request:function(args){{
   if(!args||typeof args.method!=='string'||!args.method||args.method.length>64)
     return Promise.reject({{code:-32602,message:'invalid request'}});
   var id=nextId++;
   return new Promise(function(resolve,reject){{
    pending.set(id,{{resolve:resolve,reject:reject,method:args.method}});
    try{{console.log('ONYX_WALLET_REQUEST\t'+id+'\t'+args.method);}}catch(e){{}}
   }});
  }},
  on:function(event,handler){{
   if(typeof handler!=='function')return provider;
   (listeners[event]=listeners[event]||[]).push(handler);return provider;}},
  removeListener:function(event,handler){{
   var list=listeners[event]||[];var i=list.indexOf(handler);
   if(i>=0)list.splice(i,1);return provider;}},
  enable:function(){{return provider.request({{method:'eth_requestAccounts'}});}}
 }};
 window.__onyxWalletPending=pending;
 window.__onyxWalletResolve=function(id,payload){{
  var entry=pending.get(id);if(!entry)return false;pending.delete(id);
  if(payload&&payload.__onyxError)entry.reject(payload.__onyxError);
  else entry.resolve(payload);return true;}};
 window.__onyxWalletEmit=function(event,data){{
  if(event==='chainChanged'&&typeof data==='string'){{provider.chainId=data;
   provider.networkVersion=String(parseInt(data,16));}}
  if(event==='accountsChanged')provider.selectedAddress=
   (Array.isArray(data)&&data.length)?data[0]:null;
  (listeners[event]||[]).slice().forEach(function(h){{try{{h(data);}}catch(e){{}}}});}};
 if(window.ethereum){{window.__onyxProviderSkipped=1;}}
 else{{
  try{{Object.defineProperty(window,'ethereum',{{value:provider,writable:false,configurable:true}});}}
  catch(e){{window.ethereum=provider;}}
 }}
 window.__onyxWalletProvider=provider;
 var info={{uuid:'{announce_uuid}',name:'ONYX RUST Wallet',
  icon:'{WALLET_ICON_DATA_URI}',rdns:'rust.onyx.wallet'}};
 var announce=function(){{try{{window.dispatchEvent(
   new CustomEvent('eip6963:announceProvider',{{detail:Object.freeze({{info:info,provider:provider}})}}));
  }}catch(e){{}}}};
 try{{window.addEventListener('eip6963:requestProvider',announce);}}catch(e){{}}
 announce();
}}catch(e){{}}}})();
"#
    );
    Some(WalletProviderPlan {
        injection_js,
        gate: CapabilityGate::PendingHost,
    })
}

fn escape_js_json(json: &str) -> String {
    // منع كسر وسم script وفواصل JS الخطرة داخل JSON المضمّن.
    json.replace("</", "<\\/")
        .replace('\u{2028}', "\\u2028")
        .replace('\u{2029}', "\\u2029")
}

/// سكربت رد المضيف على طلب معلّق: نتيجة JSON
/// مُتحقق منها، أو خطأ EIP-1193 برمز/رسالة.
pub fn wallet_response_js(request_id: u64, result_json: &str) -> Option<String> {
    let value: serde_json::Value = serde_json::from_str(result_json).ok()?;
    let canonical = serde_json::to_string(&value).ok()?;
    Some(format!(
        "window.__onyxWalletResolve&&window.__onyxWalletResolve({request_id},{});",
        escape_js_json(&canonical)
    ))
}

pub fn wallet_error_js(request_id: u64, code: i32, message: &str) -> String {
    let payload = serde_json::json!({"__onyxError": {"code": code, "message": message}});
    format!(
        "window.__onyxWalletResolve&&window.__onyxWalletResolve({request_id},{});",
        escape_js_json(&payload.to_string())
    )
}

// ---------- 4) PDF: فحص بنية دائمًا، رسم بمحرّك نظامي إن وُجد ----------

#[derive(Debug, Clone, PartialEq)]
pub struct PdfInfo {
    pub version: String,
    /// تقدير صفحات من علامات `/Type /Page` (لا
    /// `/Pages`)؛ الحسم النهائي لمحرّك الرسم نفسه.
    pub page_count_estimate: usize,
    /// أول MediaBox بالنقاط إن وُجد مقروءًا.
    pub media_box_points: Option<(f32, f32)>,
    pub encrypted: bool,
}

const PDF_MAX_BYTES: usize = 64 * 1024 * 1024;

/// فحص بنية PDF بلا محرّك: ترويسة/نهاية/تشفير/
/// صفحات/MediaBox. `None` لغير PDF أو مقطوع.
pub fn inspect_pdf(bytes: &[u8]) -> Option<PdfInfo> {
    if bytes.len() < 32 || bytes.len() > PDF_MAX_BYTES {
        return None;
    }
    // الترويسة قد تسبقها بايتات قليلة بمواصفة PDF.
    let head = &bytes[..bytes.len().min(1024)];
    let header_at = head.windows(5).position(|w| w == b"%PDF-")?;
    let version_bytes = &head[header_at + 5..(header_at + 8).min(head.len())];
    let version = std::str::from_utf8(version_bytes).ok()?.to_string();
    if !version.bytes().all(|b| b.is_ascii_digit() || b == b'.') {
        return None;
    }
    let tail = &bytes[bytes.len().saturating_sub(2048)..];
    if !tail.windows(5).any(|w| w == b"%%EOF") {
        return None;
    }
    let text = String::from_utf8_lossy(bytes);
    let mut page_count = 0usize;
    let mut search = text.as_ref();
    while let Some(at) = search.find("/Type") {
        let rest = search[at + 5..].trim_start();
        if let Some(after) = rest.strip_prefix("/Page") {
            if !after.starts_with('s') {
                page_count += 1;
            }
        }
        search = &search[at + 5..];
    }
    let media_box_points = text.find("/MediaBox").and_then(|at| {
        let slice = &text[at..(at + 128).min(text.len())];
        let open = slice.find('[')?;
        let close = slice.find(']')?;
        let nums: Vec<f32> = slice[open + 1..close]
            .split_whitespace()
            .filter_map(|n| n.parse::<f32>().ok())
            .collect();
        if nums.len() == 4 {
            let (w, h) = (nums[2] - nums[0], nums[3] - nums[1]);
            if w > 0.0 && h > 0.0 && w.is_finite() && h.is_finite() {
                return Some((w, h));
            }
        }
        None
    });
    Some(PdfInfo {
        version,
        page_count_estimate: page_count,
        media_box_points,
        encrypted: text.contains("/Encrypt"),
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PdfRasterOutcome {
    /// رسم حقيقي تم: RGB خام بأبعاد مُتحقق منها
    /// من ترويسة PPM وطول البكسلات معًا.
    Rendered {
        width: u32,
        height: u32,
        rgb: Vec<u8>,
        renderer: &'static str,
        gate: CapabilityGate,
    },
    /// لا محرّك نظامي على هذا الجهاز: بوابة صريحة
    /// حتى محرّك مضيف CEF/PDFium، لا صورة مخترعة.
    RendererUnavailable { gate: CapabilityGate },
    /// مدخل فاسد/مشفّر/خارج الحدود: رفض بسبب ثابت.
    Rejected {
        reason: &'static str,
        gate: CapabilityGate,
    },
}

impl PdfRasterOutcome {
    pub fn gate(&self) -> CapabilityGate {
        match self {
            PdfRasterOutcome::Rendered { gate, .. }
            | PdfRasterOutcome::RendererUnavailable { gate }
            | PdfRasterOutcome::Rejected { gate, .. } => *gate,
        }
    }
}

/// العثور على أداة نظامية موثوقة في PATH: مجلدات
/// مطلقة فقط (لا نسبي/فارغ يلتقط من مجلد العمل)،
/// ومسار قانوني، وعلى Unix لا ملف/مجلد قابل لكتابة
/// العالم — PATH مختطف لا يزرع محرّكًا (مراجعة TEAM10).
fn find_trusted_system_tool(name: &str) -> Option<PathBuf> {
    let path_var = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path_var) {
        if !dir.is_absolute() {
            continue;
        }
        let candidate = dir.join(name);
        if !candidate.is_file() {
            continue;
        }
        let Ok(real) = std::fs::canonicalize(&candidate) else {
            continue;
        };
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            let world_writable = |path: &Path| {
                std::fs::metadata(path)
                    .map(|m| m.permissions().mode() & 0o002 != 0)
                    .unwrap_or(true)
            };
            if world_writable(&real) || real.parent().map(world_writable).unwrap_or(true) {
                continue;
            }
        }
        return Some(real);
    }
    None
}

/// العثور على `pdftoppm` (poppler) النظامي الموثوق
/// وحده — لا تنزيل ولا تضمين ولا مسار من صفحة.
pub fn find_system_pdf_renderer() -> Option<PathBuf> {
    find_trusted_system_tool(if cfg!(windows) {
        "pdftoppm.exe"
    } else {
        "pdftoppm"
    })
}

const PDF_MAX_PIXELS: u64 = 40_000_000;
const PDF_RENDER_TIMEOUT_SECS: u64 = 20;

/// رسم صفحة PDF واحدة نقطيًا بمحرّك نظامي موجود.
/// حدود صارمة: حجم/صفحة/DPI/بكسلات/مهلة قتل،
/// وسائط مصفوفة بلا shell، وملفات مؤقتة بأسماء
/// مضبوطة في مجلد يمرره المنادي وتُنظَّف دائمًا.
/// poppler GPL: استدعاء ثنائي نظامي قائم وحده،
/// لا يُضمَّن ولا يُوزَّع معنا. عزل (مراجعة TEAM10):
/// على Linux لا رسم إلا داخل bubblewrap
/// (`--unshare-all`: لا شبكة/مستخدم/عمليات، /usr
/// قراءة فقط، مجلد العمل وحده قابل كتابة، بيئة
/// فارغة)؛ غياب bwrap أو منصة بلا عزل معروف =
/// بوابة `UnavailableLocal` فشلًا مغلقًا، لا رسم
/// غير معزول لملف خبيث محتمل.
pub fn rasterize_pdf_page(
    pdf_bytes: &[u8],
    page_index: u32,
    dpi: u32,
    work_dir: &Path,
) -> PdfRasterOutcome {
    let rejected = |reason: &'static str| PdfRasterOutcome::Rejected {
        reason,
        gate: CapabilityGate::BlockedByDecision,
    };
    if !(36..=300).contains(&dpi) || page_index > 10_000 {
        return rejected("pdf-render-out-of-range");
    }
    let Some(info) = inspect_pdf(pdf_bytes) else {
        return rejected("pdf-invalid-structure");
    };
    if info.encrypted {
        return rejected("pdf-encrypted");
    }
    if info.page_count_estimate > 0 && page_index as usize >= info.page_count_estimate {
        return rejected("pdf-page-out-of-range");
    }
    if let Some((w_pt, h_pt)) = info.media_box_points {
        let pixels = (w_pt / 72.0 * dpi as f32) as u64 * (h_pt / 72.0 * dpi as f32) as u64;
        if pixels > PDF_MAX_PIXELS {
            return rejected("pdf-render-too-large");
        }
    }
    let Some(renderer) = find_system_pdf_renderer() else {
        return PdfRasterOutcome::RendererUnavailable {
            gate: CapabilityGate::UnavailableLocal,
        };
    };
    // عزل إلزامي: bwrap موثوق على Linux وحده الآن.
    let sandbox = if cfg!(target_os = "linux") {
        find_trusted_system_tool("bwrap")
    } else {
        None
    };
    let Some(sandbox) = sandbox else {
        return PdfRasterOutcome::RendererUnavailable {
            gate: CapabilityGate::UnavailableLocal,
        };
    };
    if std::fs::create_dir_all(work_dir).is_err() {
        return rejected("pdf-workdir-unavailable");
    }
    let Ok(work_real) = std::fs::canonicalize(work_dir) else {
        return rejected("pdf-workdir-unavailable");
    };
    let work_dir = work_real.as_path();
    let stamp = format!("onyx-pdf-{}-{}", std::process::id(), page_index);
    let input = work_dir.join(format!("{stamp}.pdf"));
    let output_prefix = work_dir.join(format!("{stamp}-out"));
    let output = work_dir.join(format!("{stamp}-out.ppm"));
    let cleanup = |input: &Path, output: &Path| {
        let _ = std::fs::remove_file(input);
        let _ = std::fs::remove_file(output);
    };
    if write_atomic_bytes(&input, pdf_bytes).is_err() {
        cleanup(&input, &output);
        return rejected("pdf-workdir-unavailable");
    }
    // مخرج مزروع/رابط سابق لا يُقرأ كنتيجة رسم.
    let _ = std::fs::remove_file(&output);
    let page = (page_index + 1).to_string();
    let work_str = work_dir.to_string_lossy().into_owned();
    let mut child = match std::process::Command::new(&sandbox)
        .args([
            "--die-with-parent",
            "--unshare-all",
            "--new-session",
            "--clearenv",
            "--setenv",
            "HOME",
            &work_str,
            "--setenv",
            "TMPDIR",
            &work_str,
            "--setenv",
            "PATH",
            "/usr/bin:/bin",
            "--ro-bind",
            "/usr",
            "/usr",
            "--symlink",
            "usr/lib",
            "/lib",
            "--symlink",
            "usr/lib64",
            "/lib64",
            "--symlink",
            "usr/bin",
            "/bin",
            "--dev",
            "/dev",
            "--bind",
            &work_str,
            &work_str,
            "--chdir",
            &work_str,
        ])
        .arg(&renderer)
        .args([
            "-f",
            &page,
            "-l",
            &page,
            "-r",
            &dpi.to_string(),
            "-singlefile",
        ])
        .arg(&input)
        .arg(&output_prefix)
        .env_clear()
        .current_dir(work_dir)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
    {
        Ok(child) => child,
        Err(_) => {
            cleanup(&input, &output);
            return PdfRasterOutcome::RendererUnavailable {
                gate: CapabilityGate::UnavailableLocal,
            };
        }
    };
    let deadline =
        std::time::Instant::now() + std::time::Duration::from_secs(PDF_RENDER_TIMEOUT_SECS);
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Some(status),
            Ok(None) if std::time::Instant::now() < deadline => {
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                break None;
            }
        }
    };
    let result = (|| {
        let status = status?;
        if !status.success() {
            return None;
        }
        // النتيجة ملف عادي لا رابط رمزي زُرع أثناء الرسم.
        if !std::fs::symlink_metadata(&output)
            .map(|m| m.file_type().is_file())
            .unwrap_or(false)
        {
            return None;
        }
        let ppm = std::fs::read(&output).ok()?;
        if ppm.len() > (PDF_MAX_PIXELS as usize) * 3 + 4096 {
            return None;
        }
        parse_ppm_p6(&ppm)
    })();
    cleanup(&input, &output);
    match result {
        Some((width, height, rgb)) => PdfRasterOutcome::Rendered {
            width,
            height,
            rgb,
            renderer: "system-poppler-pdftoppm-bwrap-sandboxed",
            gate: CapabilityGate::ReadyLocal,
        },
        None => rejected("pdf-render-failed"),
    }
}

/// تحليل PPM ثنائي (P6، maxval 255) بتحقق كامل:
/// أبعاد موجبة، سقف بكسلات، وطول RGB مطابق تمامًا.
pub fn parse_ppm_p6(bytes: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    let mut idx = 0usize;
    let mut tokens: Vec<String> = Vec::new();
    while tokens.len() < 4 {
        // تخطي فراغات وتعليقات PPM.
        while idx < bytes.len() && bytes[idx].is_ascii_whitespace() {
            idx += 1;
        }
        if idx < bytes.len() && bytes[idx] == b'#' {
            while idx < bytes.len() && bytes[idx] != b'\n' {
                idx += 1;
            }
            continue;
        }
        let start = idx;
        while idx < bytes.len() && !bytes[idx].is_ascii_whitespace() {
            idx += 1;
        }
        if start == idx {
            return None;
        }
        tokens.push(std::str::from_utf8(&bytes[start..idx]).ok()?.to_string());
    }
    // فاصل واحد بعد maxval قبل البكسلات بمواصفة PPM.
    idx += 1;
    if tokens[0] != "P6" || tokens[3] != "255" {
        return None;
    }
    let width: u32 = tokens[1].parse().ok()?;
    let height: u32 = tokens[2].parse().ok()?;
    if width == 0 || height == 0 || width as u64 * height as u64 > PDF_MAX_PIXELS {
        return None;
    }
    let rgb = bytes.get(idx..)?;
    if rgb.len() != width as usize * height as usize * 3 {
        return None;
    }
    Some((width, height, rgb.to_vec()))
}

// ---------- 5/6) جلب موقّع بالبصمة: قوائم/مكوّنات/PSST ----------

/// نوع تحديث يُجلب من مقابلنا وحده.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpdateKind {
    ExtensionBlocklist,
    Component,
    PsstComponent,
}

impl UpdateKind {
    pub fn label(self) -> &'static str {
        match self {
            UpdateKind::ExtensionBlocklist => "extension-blocklist",
            UpdateKind::Component => "component",
            UpdateKind::PsstComponent => "psst-component",
        }
    }
    fn max_payload_bytes(self) -> usize {
        match self {
            UpdateKind::ExtensionBlocklist => 1024 * 1024,
            UpdateKind::PsstComponent => 8 * 1024 * 1024,
            UpdateKind::Component => 64 * 1024 * 1024,
        }
    }
    fn sidecar_name(self) -> &'static str {
        match self {
            UpdateKind::ExtensionBlocklist => "extension-blocklist.version",
            UpdateKind::Component => "component.version",
            UpdateKind::PsstComponent => "psst-component.version",
        }
    }
}

/// تحقق وجهة تحديث مقابلنا: https فقط (http
/// loopback للمرآة المحلية وحده)، بلا بيانات
/// اعتماد/جزء، ولا وجهات Brave/Google/Chromium
/// إطلاقًا (SPEC بند 25) حتى لو مرّرها إعداد فاسد.
pub fn validate_update_endpoint(url: &str) -> Result<(), &'static str> {
    if url.len() > 2048
        || url.contains('#')
        || url
            .chars()
            .any(|c| c.is_whitespace() || c.is_control() || c == '\\')
    {
        return Err("update-endpoint-invalid");
    }
    let (scheme, rest) = url.split_once("://").ok_or("update-endpoint-invalid")?;
    let scheme = scheme.to_ascii_lowercase();
    let authority = rest.split('/').next().unwrap_or("");
    if authority.contains('@') || authority.is_empty() {
        return Err("update-endpoint-invalid");
    }
    // host_of_url يرفض المنفذ الفاسد والمضيف المئوي
    // الترميز وIPv6 غير المقوّس (مراجعة TEAM10).
    let host = host_of_url(url).ok_or("update-endpoint-invalid")?;
    let forbidden = [
        "brave.com",
        "brave.software",
        "google.com",
        "googleapis.com",
        "chromium.org",
        "gvt1.com",
        "gvt2.com",
    ];
    if forbidden
        .iter()
        .any(|d| host == *d || host.ends_with(&format!(".{d}")))
    {
        return Err("update-endpoint-forbidden-destination");
    }
    let loopback = host == "localhost"
        || host == "::1"
        || host
            .parse::<std::net::Ipv4Addr>()
            .map(|ip| ip.is_loopback())
            .unwrap_or(false);
    match scheme.as_str() {
        "https" => Ok(()),
        "http" if loopback => Ok(()),
        _ => Err("update-endpoint-not-secure"),
    }
}

/// مانيفست تحديث مقابلنا. الحمولة تُطلب بمسار
/// نسبي من مجلد المانيفست وحده؛ بصمتها وحجمها
/// وإصدارها وطزاجتها شروط تثبيت لا زينة.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateManifest {
    pub kind: UpdateKind,
    pub version: String,
    pub issued_unix: i64,
    pub expires_unix: i64,
    pub payload_path: String,
    pub payload_sha256: String,
    pub payload_size: usize,
    /// اسم مكوّن عام عند `Component` وحده.
    pub component_name: Option<String>,
}

impl UpdateManifest {
    pub fn parse(text: &str, expected: UpdateKind) -> Result<Self, &'static str> {
        if text.len() > 64 * 1024 {
            return Err("update-manifest-oversize");
        }
        let value: serde_json::Value =
            serde_json::from_str(text).map_err(|_| "update-manifest-invalid-json")?;
        let get_str = |key: &str| value.get(key).and_then(|v| v.as_str());
        let kind = match get_str("kind") {
            Some("extension-blocklist") => UpdateKind::ExtensionBlocklist,
            Some("component") => UpdateKind::Component,
            Some("psst-component") => UpdateKind::PsstComponent,
            _ => return Err("update-manifest-kind-invalid"),
        };
        if kind != expected {
            return Err("update-manifest-kind-mismatch");
        }
        let version = get_str("version").unwrap_or("").to_string();
        if parse_version(&version).is_none() {
            return Err("update-manifest-version-invalid");
        }
        let issued_unix = value
            .get("issued_unix")
            .and_then(|v| v.as_i64())
            .ok_or("update-manifest-issued-invalid")?;
        let expires_unix = value
            .get("expires_unix")
            .and_then(|v| v.as_i64())
            .ok_or("update-manifest-expires-invalid")?;
        if expires_unix <= issued_unix {
            return Err("update-manifest-window-invalid");
        }
        let payload_path = get_str("payload_path").unwrap_or("").to_string();
        if payload_path.is_empty()
            || payload_path.len() > 256
            || payload_path.starts_with('/')
            || payload_path.contains("://")
            || payload_path.contains('\\')
            || payload_path.split('/').any(|p| p == ".." || p.is_empty())
        {
            return Err("update-manifest-payload-path-invalid");
        }
        let payload_sha256 = get_str("payload_sha256").unwrap_or("").to_ascii_lowercase();
        if !is_sha256_hex(&payload_sha256) {
            return Err("update-manifest-sha256-invalid");
        }
        let payload_size = value
            .get("payload_size")
            .and_then(|v| v.as_u64())
            .ok_or("update-manifest-size-invalid")? as usize;
        if payload_size == 0 || payload_size > kind.max_payload_bytes() {
            return Err("update-manifest-size-out-of-range");
        }
        let component_name = match kind {
            UpdateKind::Component => {
                let name = get_str("component_name").unwrap_or("").to_string();
                if name.is_empty()
                    || name.len() > 64
                    || !name
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
                {
                    return Err("update-manifest-component-name-invalid");
                }
                Some(name)
            }
            _ => None,
        };
        Ok(UpdateManifest {
            kind,
            version,
            issued_unix,
            expires_unix,
            payload_path,
            payload_sha256,
            payload_size,
            component_name,
        })
    }
}

/// نقل جلب محقون: الشبكة الحقيقية عند مضيف/خدمة
/// مقابلنا، وهنا العقد وحده ومرآة مجلد محلي عاملة.
/// لا نقل افتراضي مخترع: غيابه بوابة صريحة.
pub trait UpdateTransport {
    fn fetch(&mut self, url: &str, max_bytes: usize) -> Result<Vec<u8>, &'static str>;
}

/// مرآة محلية: مسار الرابط تحت جذر مجلد، بهروب
/// روابط محصور. للاختبار/مرآة جهاز محلي حقيقية،
/// لا ادعاء خدمة منشورة.
pub struct LocalDirTransport {
    pub root: PathBuf,
}

impl UpdateTransport for LocalDirTransport {
    fn fetch(&mut self, url: &str, max_bytes: usize) -> Result<Vec<u8>, &'static str> {
        let rest = url.split_once("://").map(|(_, r)| r).unwrap_or(url);
        let path_part = rest.split_once('/').map(|(_, p)| p).unwrap_or("");
        if path_part.split('/').any(|p| p == "..") {
            return Err("update-fetch-path-escape");
        }
        let candidate = self.root.join(path_part);
        let (Ok(real), Ok(root_real)) = (
            std::fs::canonicalize(&candidate),
            std::fs::canonicalize(&self.root),
        ) else {
            return Err("update-fetch-not-found");
        };
        if !real.starts_with(&root_real) {
            return Err("update-fetch-path-escape");
        }
        let bytes = std::fs::read(&real).map_err(|_| "update-fetch-unreadable")?;
        if bytes.len() > max_bytes {
            return Err("update-fetch-oversize");
        }
        Ok(bytes)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateOutcome {
    /// جُلب وتُحقق وثُبّت فعلًا على القرص.
    Installed {
        kind: UpdateKind,
        version: String,
        payload_sha256: String,
        gate: CapabilityGate,
    },
    /// المثبت الحالي أحدث/مساوٍ بالبصمة نفسها: لا كتابة.
    UpToDate {
        kind: UpdateKind,
        version: String,
        gate: CapabilityGate,
    },
    /// لا وجهة/نقل مقابلنا: بوابة خدمة صريحة،
    /// والمثبت الحالي لم يُلمس.
    NeedsOwnService {
        kind: UpdateKind,
        gate: CapabilityGate,
    },
    /// رفض بسبب ثابت (وجهة/طزاجة/رجوع/بصمة/حمولة)؛
    /// المثبت الحالي لم يُلمس.
    Rejected {
        kind: UpdateKind,
        reason: &'static str,
        gate: CapabilityGate,
    },
}

impl UpdateOutcome {
    pub fn gate(&self) -> CapabilityGate {
        match self {
            UpdateOutcome::Installed { gate, .. }
            | UpdateOutcome::UpToDate { gate, .. }
            | UpdateOutcome::NeedsOwnService { gate, .. }
            | UpdateOutcome::Rejected { gate, .. } => *gate,
        }
    }
}

fn installed_version(profile_dir: &Path, kind: UpdateKind) -> Option<(String, String)> {
    let text = std::fs::read_to_string(profile_dir.join(kind.sidecar_name())).ok()?;
    let mut lines = text.lines();
    let version = lines.next()?.trim().to_string();
    let sha = lines.next()?.trim().to_string();
    if parse_version(&version).is_some() && is_sha256_hex(&sha) {
        Some((version, sha))
    } else {
        None
    }
}

fn write_sidecar(
    profile_dir: &Path,
    kind: UpdateKind,
    manifest: &UpdateManifest,
) -> Result<(), &'static str> {
    write_atomic_bytes(
        &profile_dir.join(kind.sidecar_name()),
        format!("{}\n{}\n", manifest.version, manifest.payload_sha256).as_bytes(),
    )
    .map_err(|_| "update-install-write-failed")
}

/// تثبيت قائمة إضافات خبيثة: معرّفات Chromium
/// (32 حرفًا a–p) وحده، مكرر يزال، وترتيب ثابت،
/// وكتابة ذرية فوق `extension-blocklist.txt` الذي
/// يقرأه مسح TEAM9 فعلًا.
fn install_blocklist(profile_dir: &Path, payload: &[u8]) -> Result<(), &'static str> {
    let text = std::str::from_utf8(payload).map_err(|_| "blocklist-payload-not-utf8")?;
    let mut ids = BTreeSet::new();
    for line in text.lines() {
        let id = line.trim();
        if id.is_empty() || id.starts_with('#') {
            continue;
        }
        if id.len() != 32 || !id.bytes().all(|b| (b'a'..=b'p').contains(&b)) {
            return Err("blocklist-payload-id-invalid");
        }
        ids.insert(id.to_string());
    }
    if ids.is_empty() || ids.len() > 100_000 {
        return Err("blocklist-payload-empty-or-oversize");
    }
    let body = ids.iter().cloned().collect::<Vec<_>>().join("\n") + "\n";
    write_atomic_bytes(
        &profile_dir.join("extension-blocklist.txt"),
        body.as_bytes(),
    )
    .map_err(|_| "update-install-write-failed")
}

/// تثبيت حزمة PSST: JSON `{rules, scripts:{name:js}}`
/// إلى `psst-rules.json` + `psst-component/scripts/
/// <name>/user.js` (البنية التي يقرأها TEAM9)،
/// بمرحلة تجهيز وتبديل مجلد فلا نصف مكوّن حي.
fn install_psst(profile_dir: &Path, payload: &[u8]) -> Result<(), &'static str> {
    let value: serde_json::Value =
        serde_json::from_slice(payload).map_err(|_| "psst-payload-invalid-json")?;
    let rules = value.get("rules").ok_or("psst-payload-rules-missing")?;
    if !rules.is_object() && !rules.is_array() {
        return Err("psst-payload-rules-invalid");
    }
    let scripts = value
        .get("scripts")
        .and_then(|v| v.as_object())
        .ok_or("psst-payload-scripts-missing")?;
    if scripts.is_empty() || scripts.len() > 512 {
        return Err("psst-payload-scripts-out-of-range");
    }
    for (name, source) in scripts {
        if name.is_empty()
            || name.len() > 64
            || !name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        {
            return Err("psst-payload-script-name-invalid");
        }
        let source = source.as_str().ok_or("psst-payload-script-invalid")?;
        if source.is_empty() || source.len() > 512 * 1024 {
            return Err("psst-payload-script-size-out-of-range");
        }
    }
    let staging = profile_dir.join(format!("psst-component.staging-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&staging);
    let build = (|| -> Result<(), &'static str> {
        for (name, source) in scripts {
            let dir = staging.join("scripts").join(name);
            std::fs::create_dir_all(&dir).map_err(|_| "update-install-write-failed")?;
            write_atomic_bytes(
                &dir.join("user.js"),
                source.as_str().unwrap_or_default().as_bytes(),
            )
            .map_err(|_| "update-install-write-failed")?;
        }
        Ok(())
    })();
    if let Err(reason) = build {
        let _ = std::fs::remove_dir_all(&staging);
        return Err(reason);
    }
    // تبديل: القديم جانبًا، الجديد مكانه، ثم حذف القديم.
    let live = profile_dir.join("psst-component");
    let old = profile_dir.join(format!("psst-component.old-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&old);
    if live.exists() && std::fs::rename(&live, &old).is_err() {
        let _ = std::fs::remove_dir_all(&staging);
        return Err("update-install-write-failed");
    }
    if std::fs::rename(&staging, &live).is_err() {
        let _ = std::fs::rename(&old, &live);
        let _ = std::fs::remove_dir_all(&staging);
        return Err("update-install-write-failed");
    }
    let _ = std::fs::remove_dir_all(&old);
    let rules_text = serde_json::to_string(rules).map_err(|_| "psst-payload-rules-invalid")?;
    write_atomic_bytes(&profile_dir.join("psst-rules.json"), rules_text.as_bytes())
        .map_err(|_| "update-install-write-failed")
}

/// تثبيت مكوّن عام: حمولة معتمة تحت
/// `components/<name>/payload.bin` بلا تنفيذها هنا؛
/// تشغيل أي مكوّن قرار مضيف/خدمة لاحق صريح.
fn install_component(
    profile_dir: &Path,
    manifest: &UpdateManifest,
    payload: &[u8],
) -> Result<(), &'static str> {
    let name = manifest
        .component_name
        .as_deref()
        .ok_or("update-manifest-component-name-invalid")?;
    let dir = profile_dir.join("components").join(name);
    std::fs::create_dir_all(&dir).map_err(|_| "update-install-write-failed")?;
    write_atomic_bytes(&dir.join("payload.bin"), payload)
        .map_err(|_| "update-install-write-failed")?;
    let sidecar = serde_json::json!({
        "name": name,
        "version": manifest.version,
        "sha256": manifest.payload_sha256,
        "size": manifest.payload_size,
    });
    write_atomic_bytes(&dir.join("manifest.json"), sidecar.to_string().as_bytes())
        .map_err(|_| "update-install-write-failed")
}

/// خط الجلب الكامل لنوع واحد: وجهة ← مانيفست ←
/// طزاجة/أحادية ← حمولة ← حجم/بصمة ← تثبيت ذري.
/// أي فشل قبل التثبيت يترك المثبت الحالي كما هو.
pub fn fetch_and_install_update(
    kind: UpdateKind,
    endpoint: Option<&str>,
    transport: Option<&mut dyn UpdateTransport>,
    profile_dir: &Path,
    now_unix: i64,
) -> UpdateOutcome {
    let rejected = |reason: &'static str| UpdateOutcome::Rejected {
        kind,
        reason,
        gate: CapabilityGate::BlockedByDecision,
    };
    let (Some(endpoint), Some(transport)) = (endpoint, transport) else {
        return UpdateOutcome::NeedsOwnService {
            kind,
            gate: CapabilityGate::NeedsOwnService,
        };
    };
    if let Err(reason) = validate_update_endpoint(endpoint) {
        return rejected(reason);
    }
    let manifest_bytes = match transport.fetch(endpoint, 64 * 1024) {
        Ok(bytes) => bytes,
        Err(reason) => return rejected(reason),
    };
    let manifest_text = match std::str::from_utf8(&manifest_bytes) {
        Ok(text) => text,
        Err(_) => return rejected("update-manifest-not-utf8"),
    };
    let manifest = match UpdateManifest::parse(manifest_text, kind) {
        Ok(manifest) => manifest,
        Err(reason) => return rejected(reason),
    };
    // طزاجة صارمة مع سماح انحراف ساعة ساعة واحدة للإصدار.
    if now_unix >= manifest.expires_unix {
        return rejected("update-manifest-expired");
    }
    if manifest.issued_unix > now_unix + 3600 {
        return rejected("update-manifest-from-future");
    }
    if let Some((current_version, current_sha)) = installed_version(profile_dir, kind) {
        match version_cmp(&manifest.version, &current_version) {
            Some(std::cmp::Ordering::Less) => return rejected("update-downgrade-rejected"),
            Some(std::cmp::Ordering::Equal) => {
                if manifest.payload_sha256 == current_sha {
                    return UpdateOutcome::UpToDate {
                        kind,
                        version: current_version,
                        gate: CapabilityGate::ReadyLocal,
                    };
                }
                // إصدار نفسه ببصمة مختلفة: استبدال صامت ممنوع.
                return rejected("update-same-version-different-payload");
            }
            _ => {}
        }
    }
    let payload_url = match endpoint.rfind('/') {
        Some(at) => format!("{}/{}", &endpoint[..at], manifest.payload_path),
        None => return rejected("update-endpoint-invalid"),
    };
    if let Err(reason) = validate_update_endpoint(&payload_url) {
        return rejected(reason);
    }
    let payload = match transport.fetch(&payload_url, kind.max_payload_bytes()) {
        Ok(bytes) => bytes,
        Err(reason) => return rejected(reason),
    };
    if payload.len() != manifest.payload_size {
        return rejected("update-payload-size-mismatch");
    }
    if sha256_hex(&payload) != manifest.payload_sha256 {
        return rejected("update-payload-sha256-mismatch");
    }
    if std::fs::create_dir_all(profile_dir).is_err() {
        return rejected("update-install-write-failed");
    }
    let installed = match kind {
        UpdateKind::ExtensionBlocklist => install_blocklist(profile_dir, &payload),
        UpdateKind::PsstComponent => install_psst(profile_dir, &payload),
        UpdateKind::Component => install_component(profile_dir, &manifest, &payload),
    };
    if let Err(reason) = installed {
        return rejected(reason);
    }
    if let Err(reason) = write_sidecar(profile_dir, kind, &manifest) {
        return rejected(reason);
    }
    UpdateOutcome::Installed {
        kind,
        version: manifest.version.clone(),
        payload_sha256: manifest.payload_sha256.clone(),
        gate: CapabilityGate::ReadyLocal,
    }
}

// ---------- تقرير البوابات الست لصفحة/سجل المضيف ----------

/// سطر بوابة واحد: اسم ثابت وبوابة وسبب ثابت،
/// بلا نص حر من صفحة/خادم يدخل السجل.
/// عيب PDF المرسوم بمحرك نظامي: عيبان صريحان معًا
/// (بند 33) — لا محرك مضمّن، والمحرك الخارجي يعتمد
/// poppler+bwrap نظاميين (معزول الآن بفشل مغلق عند
/// غيابهما، مراجعة TEAM10) لا قدرة مضيف كالأصل.
/// عيب CDM الموجود محليًا: غير مسجل عند المضيف،
/// وبصمته محسوبة من الموجود بلا مصدر مرجع موثوق
/// موقّع يقارن به — SHA-256 يثبت التطابق مع مرجع
/// لا موثوقية المرجع (مراجعة TEAM10/Sol).
pub const CDM_PRESENT_DEFECT: &str = concat!(
    "defect-cdm-not-registered-by-host",
    "+",
    "defect-cdm-fingerprint-source-untrusted"
);

pub const PDF_RENDERED_DEFECT: &str = concat!(
    "defect-bundled-pdf-engine-missing",
    "+",
    "defect-external-system-pdf-renderer"
);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GateLine {
    pub name: &'static str,
    pub gate: CapabilityGate,
    pub reason: &'static str,
    /// عيب مطابقة صريح باقٍ (SPEC بند 33): اختلاف
    /// الواجهة/تحسينها لا يخفف قدرة، فأي نقص عن
    /// جوهر الأصل يبقى مسجلًا هنا حتى يُغلق بدليل
    /// ومراجعة. `None` وحده يعني لا نقص معروفًا.
    pub defect: Option<&'static str>,
}

/// حالة الست في نظرة واحدة من نتائج حقيقية مرّت
/// بالوحدة، لا من افتراضات. أي سطر غير `ReadyLocal`
/// يُعرض بوابةً كما هو ولا يُقرأ قدرة.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GateReport {
    pub lines: [GateLine; 6],
}

impl GateReport {
    pub fn render_tsv(&self) -> String {
        self.lines
            .iter()
            .map(|line| {
                format!(
                    "{}\t{}\t{}\t{}",
                    line.name,
                    line.gate.label(),
                    line.reason,
                    line.defect.unwrap_or("-")
                )
            })
            .collect::<Vec<_>>()
            .join("\n")
            + "\n"
    }
    /// عدد القدرات القائمة فعلًا محليًا من الست.
    /// عيوب مطابقة مفتوحة بأسماء ثابتة (بند 33).
    pub fn open_defects(&self) -> Vec<&'static str> {
        self.lines.iter().filter_map(|line| line.defect).collect()
    }
    pub fn present_count(&self) -> usize {
        self.lines
            .iter()
            .filter(|line| line.gate.capability_present())
            .count()
    }
}

/// بناء التقرير من نتائج فعلية: فحص CDM، حكم
/// محلي، خطة مزوّد، رسم PDF، ونتيجتا جلب
/// (قوائم/مكوّنات وPSST منفصلتين كما المهمة).
pub fn gate_report(
    cdm: &CdmProbe,
    threat: &LocalThreatVerdict,
    wallet: Option<&WalletProviderPlan>,
    pdf: &PdfRasterOutcome,
    lists_components: &UpdateOutcome,
    psst: &UpdateOutcome,
) -> GateReport {
    let update_reason = |outcome: &UpdateOutcome| match outcome {
        UpdateOutcome::Installed { .. } => "installed-verified",
        UpdateOutcome::UpToDate { .. } => "up-to-date-verified",
        UpdateOutcome::NeedsOwnService { .. } => "no-own-service-endpoint",
        UpdateOutcome::Rejected { reason, .. } => reason,
    };
    GateReport {
        lines: [
            GateLine {
                name: "cdm-widevine",
                gate: cdm.gate(),
                reason: match cdm {
                    CdmProbe::PresentUnverified { .. } => "present-local-pending-host-register",
                    CdmProbe::Absent { .. } => "absent-fetch-needs-license-service",
                    CdmProbe::Invalid { reason, .. } => reason,
                },
                defect: Some(match cdm {
                    CdmProbe::PresentUnverified { .. } => CDM_PRESENT_DEFECT,
                    _ => "defect-cdm-fetch-license-service-missing",
                }),
            },
            GateLine {
                name: "threat-verdict",
                gate: threat.gate,
                reason: match threat.action {
                    LocalThreatAction::Block => "local-block",
                    LocalThreatAction::Allowlisted => "local-allowlisted",
                    LocalThreatAction::NoLocalSignal => "local-no-signal-not-safe",
                    LocalThreatAction::UnknownNeverSafe => "local-unknown-never-safe",
                },
                // الحكم المحلي حقيقي لكنه ليس مصدر
                // حكم الأصل السحابي: عيب باقٍ صريح.
                defect: Some("defect-remote-threat-source-missing"),
            },
            GateLine {
                name: "wallet-provider-injection",
                gate: wallet
                    .map(|w| w.gate)
                    .unwrap_or(CapabilityGate::BlockedByDecision),
                reason: if wallet.is_some() {
                    "eip1193-script-ready-pending-host-inject"
                } else {
                    "wallet-plan-invalid-origin-or-chain"
                },
                defect: Some("defect-wallet-provider-not-injected-by-host"),
            },
            GateLine {
                name: "pdf-raster",
                gate: pdf.gate(),
                reason: match pdf {
                    PdfRasterOutcome::Rendered { .. } => "rendered-system-renderer",
                    PdfRasterOutcome::RendererUnavailable { .. } => {
                        "no-system-renderer-pending-host-engine"
                    }
                    PdfRasterOutcome::Rejected { reason, .. } => reason,
                },
                defect: Some(match pdf {
                    PdfRasterOutcome::Rendered { .. } => PDF_RENDERED_DEFECT,
                    _ => "defect-pdf-raster-unavailable",
                }),
            },
            GateLine {
                name: "extension-lists-components-fetch",
                gate: lists_components.gate(),
                reason: update_reason(lists_components),
                defect: match lists_components {
                    UpdateOutcome::Installed { .. } | UpdateOutcome::UpToDate { .. } => None,
                    _ => Some("defect-lists-components-service-missing"),
                },
            },
            GateLine {
                name: "psst-update",
                gate: psst.gate(),
                reason: update_reason(psst),
                defect: match psst {
                    UpdateOutcome::Installed { .. } | UpdateOutcome::UpToDate { .. } => None,
                    _ => Some("defect-psst-update-service-missing"),
                },
            },
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::link_bridges::ThreatAction;

    fn temp_dir(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("onyx-team10-gates-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn version_compare_is_numeric_not_lexical() {
        assert_eq!(
            version_cmp("4.10.1", "4.9.9"),
            Some(std::cmp::Ordering::Greater)
        );
        assert_eq!(version_cmp("1.0", "1.0.0"), Some(std::cmp::Ordering::Equal));
        assert_eq!(version_cmp("1.x", "1.0"), None);
        assert_eq!(version_cmp("", "1"), None);
    }

    fn write_cdm(profile: &Path, version: &str, lib_bytes: &[u8]) {
        let dir = profile.join("WidevineCdm").join(version);
        let lib_dir = dir.join("_platform_specific").join("linux_x64");
        std::fs::create_dir_all(&lib_dir).unwrap();
        std::fs::write(
            dir.join("manifest.json"),
            format!(
                "{{\"name\":\"Widevine Content Decryption Module\",\"version\":\"{version}\"}}"
            ),
        )
        .unwrap();
        std::fs::write(lib_dir.join("libwidevinecdm.so"), lib_bytes).unwrap();
    }

    #[test]
    fn cdm_probe_absent_present_and_invalid() {
        let profile = temp_dir("cdm");
        // غائب: بوابة خدمة/ترخيص صريحة لا قدرة.
        let probe = probe_cdm(&profile, CdmPlatform::LinuxX64);
        assert_eq!(probe.gate(), CapabilityGate::NeedsOwnService);
        assert!(!probe.gate().capability_present());

        // موجود سليم البنية: بصمة وحجم، وتسجيل عند المضيف.
        let mut lib = vec![0u8; 8192];
        lib[..4].copy_from_slice(&[0x7f, b'E', b'L', b'F']);
        write_cdm(&profile, "4.10.2830.0", &lib);
        write_cdm(&profile, "4.9.0.0", &lib);
        match probe_cdm(&profile, CdmPlatform::LinuxX64) {
            CdmProbe::PresentUnverified {
                version,
                lib_size,
                lib_sha256,
                gate,
                ..
            } => {
                assert_eq!(version, "4.10.2830.0");
                assert_eq!(lib_size, 8192);
                assert_eq!(lib_sha256, sha256_hex(&lib));
                assert_eq!(gate, CapabilityGate::PendingHost);
            }
            other => panic!("expected present, got {other:?}"),
        }

        // سحر فاسد في الأعلى إصدارًا: رفض بسبب ثابت.
        write_cdm(&profile, "5.0.0.0", &vec![b'X'; 8192]);
        match probe_cdm(&profile, CdmPlatform::LinuxX64) {
            CdmProbe::Invalid { reason, gate } => {
                assert_eq!(reason, "cdm-library-magic-mismatch");
                assert_eq!(gate, CapabilityGate::NeedsOwnService);
            }
            other => panic!("expected invalid, got {other:?}"),
        }
        assert_eq!(
            key_system_gate("com.widevine.alpha"),
            CapabilityGate::NeedsOwnService
        );
        assert_eq!(
            key_system_gate("com.microsoft.playready"),
            CapabilityGate::BlockedByDecision
        );
        let _ = std::fs::remove_dir_all(&profile);
    }

    #[cfg(unix)]
    #[test]
    fn cdm_probe_rejects_library_symlink_escaping_profile() {
        let profile = temp_dir("cdm-link");
        let outside = temp_dir("cdm-outside");
        let mut lib = vec![0u8; 8192];
        lib[..4].copy_from_slice(&[0x7f, b'E', b'L', b'F']);
        std::fs::write(outside.join("libwidevinecdm.so"), &lib).unwrap();
        write_cdm(&profile, "4.10.0.0", &lib);
        let lib_path =
            profile.join("WidevineCdm/4.10.0.0/_platform_specific/linux_x64/libwidevinecdm.so");
        std::fs::remove_file(&lib_path).unwrap();
        std::os::unix::fs::symlink(outside.join("libwidevinecdm.so"), &lib_path).unwrap();
        match probe_cdm(&profile, CdmPlatform::LinuxX64) {
            CdmProbe::Invalid { reason, .. } => {
                assert_eq!(reason, "cdm-library-escapes-profile")
            }
            other => panic!("expected escape rejection, got {other:?}"),
        }
        let _ = std::fs::remove_dir_all(&profile);
        let _ = std::fs::remove_dir_all(&outside);
    }

    fn threat_list(expires: i64) -> LocalThreatList {
        let bad = sha256_hex(b"bad-bytes");
        let good = sha256_hex(b"good-bytes");
        LocalThreatList::parse(&format!(
            "# onyx-threat-list v1\nversion: 3\nexpires: {expires}\n\
             sha256:{bad}\nhost:evil.example\nallow-sha256:{good}\n"
        ))
        .unwrap()
    }

    #[test]
    fn threat_list_parse_is_strict() {
        assert!(LocalThreatList::parse("version: 1\n").is_err());
        assert!(LocalThreatList::parse("version: 1\nexpires: 9\nunknown: x\n").is_err());
        assert!(LocalThreatList::parse("version: 1\nexpires: 9\nsha256:xyz\n").is_err());
        let hash = sha256_hex(b"x");
        assert!(LocalThreatList::parse(&format!(
            "version: 1\nexpires: 9\nsha256:{hash}\nallow-sha256:{hash}\n"
        ))
        .is_err());
    }

    #[test]
    fn local_threat_blocks_lists_and_masquerades_never_invents_safe() {
        let list = threat_list(2_000);
        // بصمة مدرجة ومضيف مدرج (بحد نقطة) يحجبان.
        let v = assess_local_threat(
            "https://cdn.test/f.bin",
            "f.bin",
            Some(b"bad-bytes"),
            Some(&list),
            1_000,
        );
        assert_eq!(v.action, LocalThreatAction::Block);
        let v = assess_local_threat("https://sub.evil.example/f", "f", None, Some(&list), 1_000);
        assert_eq!(v.action, LocalThreatAction::Block);
        // مضيف مشابه بلا حد نقطة لا يُحجب بالقائمة.
        let v = assess_local_threat(
            "https://notevil.example/f",
            "f",
            Some(b"plain"),
            Some(&list),
            1_000,
        );
        assert_eq!(v.action, LocalThreatAction::NoLocalSignal);
        // تمويه تنفيذي كمستند وامتداد مزدوج: حجب بلا قائمة.
        let v = assess_local_threat(
            "https://a.test/invoice.pdf",
            "invoice.pdf",
            Some(b"MZ...."),
            None,
            1_000,
        );
        assert_eq!(v.action, LocalThreatAction::Block);
        assert!(v
            .reasons
            .contains(&ThreatReason::ExecutableMasqueradingAsDocument));
        let v = assess_local_threat(
            "https://a.test/invoice.pdf.exe",
            "invoice.pdf.exe",
            Some(b"MZ...."),
            None,
            1_000,
        );
        assert_eq!(v.action, LocalThreatAction::Block);
        // مثبت تنفيذي صريح: مجهول تحذيري لا حجب قاطع.
        let v = assess_local_threat(
            "https://a.test/setup.exe",
            "setup.exe",
            Some(b"MZ...."),
            Some(&list),
            1_000,
        );
        assert_eq!(v.action, LocalThreatAction::UnknownNeverSafe);
        // سماح ببصمة مسموحة وقائمة طازجة فقط؛ قديمة = مجهول.
        let v = assess_local_threat(
            "https://a.test/tool.bin",
            "tool.bin",
            Some(b"good-bytes"),
            Some(&list),
            1_000,
        );
        assert_eq!(v.action, LocalThreatAction::Allowlisted);
        let v = assess_local_threat(
            "https://a.test/tool.bin",
            "tool.bin",
            Some(b"good-bytes"),
            Some(&list),
            3_000,
        );
        assert_eq!(v.action, LocalThreatAction::UnknownNeverSafe);
        // بلا قائمة وبلا إشارة: مجهول لا آمن أبدًا.
        let v = assess_local_threat("https://a.test/f.txt", "f.txt", Some(b"hi"), None, 1_000);
        assert_eq!(v.action, LocalThreatAction::UnknownNeverSafe);
    }

    #[test]
    fn threat_merge_block_wins_allow_needs_remote() {
        use LocalThreatAction as L;
        assert_eq!(
            merge_threat_actions(L::Block, ThreatAction::Allow),
            ThreatAction::Block
        );
        assert_eq!(
            merge_threat_actions(L::NoLocalSignal, ThreatAction::Allow),
            ThreatAction::Allow
        );
        assert_eq!(
            merge_threat_actions(L::Allowlisted, ThreatAction::UnknownNeverSafe),
            ThreatAction::UnknownNeverSafe
        );
        assert_eq!(
            merge_threat_actions(L::UnknownNeverSafe, ThreatAction::Allow),
            ThreatAction::UnknownNeverSafe
        );
    }

    #[test]
    fn wallet_plan_script_and_request_validation() {
        let plan = wallet_provider_plan(
            "https://dapp.example",
            "0x1",
            "123e4567-e89b-12d3-a456-426614174000",
        )
        .unwrap();
        assert_eq!(plan.gate, CapabilityGate::PendingHost);
        for needle in [
            "window.ethereum",
            "__onyxProviderSkipped",
            "ONYX_WALLET_REQUEST",
            "eip6963:announceProvider",
            "ONYX RUST Wallet",
            "selectedAddress:null",
            "__onyxWalletResolve",
        ] {
            assert!(plan.injection_js.contains(needle), "missing {needle}");
        }
        // أيقونة 6963 بلا اقتباس مفرد يكسر سلسلة JS
        // (عيب أثبته الاختبار الحي TEAM11).
        assert!(!WALLET_ICON_DATA_URI.contains('\''));
        assert!(plan.injection_js.contains(WALLET_ICON_DATA_URI));
        // params لا تدخل سطر console: السطر معرّف وطريقة فقط.
        assert!(!plan.injection_js.contains("args.params);}}catch"));
        // أصل غير آمن/سلسلة فاسدة/uuid فاسد: لا خطة.
        assert!(wallet_provider_plan(
            "http://dapp.example",
            "0x1",
            "123e4567-e89b-12d3-a456-426614174000"
        )
        .is_none());
        assert!(wallet_provider_plan(
            "https://dapp.example",
            "1",
            "123e4567-e89b-12d3-a456-426614174000"
        )
        .is_none());
        assert!(wallet_provider_plan("https://dapp.example", "0x1", "nope").is_none());
        assert!(wallet_provider_plan(
            "http://localhost:8545",
            "0xaa36a7",
            "123e4567-e89b-12d3-a456-426614174000"
        )
        .is_some());

        assert_eq!(
            classify_wallet_method("eth_chainId"),
            WalletMethodClass::ReadOnly
        );
        assert_eq!(
            classify_wallet_method("eth_requestAccounts"),
            WalletMethodClass::NeedsApproval
        );
        assert_eq!(
            classify_wallet_method("eth_sign"),
            WalletMethodClass::Forbidden
        );
        let v = validate_wallet_request("https://dapp.example", "eth_sign", Some("[]"));
        assert_eq!(v.gate, CapabilityGate::BlockedByDecision);
        let v = validate_wallet_request("https://dapp.example", "eth_evil", Some("[]"));
        assert_eq!(v.reason, "wallet-method-unknown");
        let v = validate_wallet_request(
            "https://dapp.example",
            "personal_sign",
            Some("[\"0x00\",\"0xabc\"]"),
        );
        assert_eq!(v.class, WalletMethodClass::NeedsApproval);
        assert_eq!(v.gate, CapabilityGate::PendingHost);
        let v = validate_wallet_request("https://dapp.example", "eth_call", Some("\"scalar\""));
        assert_eq!(v.reason, "wallet-params-invalid");

        // رد المضيف: JSON مُتحقق ومُهرب من كسر script.
        let js = wallet_response_js(7, "{\"x\":\"</script>\"}").unwrap();
        assert!(js.contains("<\\/script>"), "{js}");
        assert!(wallet_response_js(7, "not json").is_none());
        let err = wallet_error_js(7, 4001, "user rejected");
        assert!(err.contains("4001") && err.contains("__onyxError"));
    }

    fn minimal_pdf() -> Vec<u8> {
        // PDF صفحة واحدة بمستطيل أسود، xref تقريبي
        // يقبله poppler بإعادة البناء.
        let content = "0 0 0 rg 10 10 80 80 re f\n";
        format!(
            "%PDF-1.4\n\
             1 0 obj<</Type/Catalog/Pages 2 0 R>>endobj\n\
             2 0 obj<</Type/Pages/Kids[3 0 R]/Count 1>>endobj\n\
             3 0 obj<</Type/Page/Parent 2 0 R/MediaBox[0 0 100 100]/Contents 4 0 R>>endobj\n\
             4 0 obj<</Length {}>>stream\n{content}endstream endobj\n\
             trailer<</Root 1 0 R>>\n%%EOF\n",
            content.len()
        )
        .into_bytes()
    }

    #[test]
    fn pdf_inspect_and_raster_gate_or_real_render() {
        let pdf = minimal_pdf();
        let info = inspect_pdf(&pdf).unwrap();
        assert_eq!(info.version, "1.4");
        assert_eq!(info.page_count_estimate, 1);
        assert_eq!(info.media_box_points, Some((100.0, 100.0)));
        assert!(!info.encrypted);
        assert!(inspect_pdf(b"not a pdf at all, long enough to pass size").is_none());
        assert!(inspect_pdf(&pdf[..pdf.len() - 10]).is_none());

        let dir = temp_dir("pdf");
        match rasterize_pdf_page(&pdf, 0, 72, &dir) {
            PdfRasterOutcome::Rendered {
                width,
                height,
                rgb,
                renderer,
                gate,
            } => {
                // رسم حقيقي معزول فقط (مراجعة TEAM10).
                assert_eq!(renderer, "system-poppler-pdftoppm-bwrap-sandboxed");
                assert_eq!((width, height), (100, 100));
                assert_eq!(rgb.len(), 100 * 100 * 3);
                assert_eq!(gate, CapabilityGate::ReadyLocal);
                // المستطيل الأسود في المنتصف أغمق من الخلفية.
                let center = (50 * 100 + 50) * 3;
                assert!(rgb[center] < 64, "center pixel {}", rgb[center]);
            }
            PdfRasterOutcome::RendererUnavailable { gate } => {
                // جهاز بلا محرّك: بوابة صريحة مقبولة لا فشل مخفي.
                assert_eq!(gate, CapabilityGate::UnavailableLocal);
            }
            other => panic!("unexpected raster outcome {other:?}"),
        }
        // حدود ومدخل فاسد رفض ثابت بلا محرّك أصلًا.
        assert_eq!(
            rasterize_pdf_page(&pdf, 0, 10, &dir).gate(),
            CapabilityGate::BlockedByDecision
        );
        assert_eq!(
            rasterize_pdf_page(b"junk junk junk junk junk junk junk", 0, 72, &dir).gate(),
            CapabilityGate::BlockedByDecision
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn ppm_parser_validates_dimensions_and_length() {
        let mut ppm = b"P6\n# comment\n2 1\n255\n".to_vec();
        ppm.extend_from_slice(&[255, 0, 0, 0, 255, 0]);
        assert_eq!(parse_ppm_p6(&ppm).unwrap().0, 2);
        ppm.pop();
        assert!(parse_ppm_p6(&ppm).is_none());
        assert!(parse_ppm_p6(b"P3\n1 1\n255\n0 0 0").is_none());
    }
}

#[cfg(test)]
mod update_tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("onyx-team10-upd-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// كتابة مرآة محلية: مانيفست + حمولة ببصمة صحيحة.
    fn write_mirror(
        root: &Path,
        kind: UpdateKind,
        version: &str,
        payload: &[u8],
        component_name: Option<&str>,
    ) -> String {
        let manifest = serde_json::json!({
            "kind": kind.label(),
            "version": version,
            "issued_unix": 1_000,
            "expires_unix": 9_999_999,
            "payload_path": "payload.bin",
            "payload_sha256": sha256_hex(payload),
            "payload_size": payload.len(),
            "component_name": component_name,
        });
        std::fs::write(root.join("manifest.json"), manifest.to_string()).unwrap();
        std::fs::write(root.join("payload.bin"), payload).unwrap();
        "http://127.0.0.1:9/manifest.json".to_string()
    }

    #[test]
    fn endpoint_validation_rejects_brave_google_and_plain_http() {
        assert!(validate_update_endpoint("https://updates.onyx.example/m.json").is_ok());
        assert!(validate_update_endpoint("http://127.0.0.1:8080/m.json").is_ok());
        for bad in [
            "https://updates.brave.com/m.json",
            "https://brave.com/m.json",
            "https://clients2.google.com/m.json",
            "https://storage.googleapis.com/m.json",
            "http://updates.onyx.example/m.json",
            "https://user@updates.onyx.example/m.json",
            "https://updates.onyx.example/m.json#frag",
            "ftp://updates.onyx.example/m.json",
        ] {
            assert!(validate_update_endpoint(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn no_endpoint_or_transport_is_explicit_own_service_gate() {
        let profile = temp_dir("gate");
        let out = fetch_and_install_update(UpdateKind::PsstComponent, None, None, &profile, 2_000);
        assert_eq!(out.gate(), CapabilityGate::NeedsOwnService);
        assert!(!out.gate().capability_present());
        let _ = std::fs::remove_dir_all(&profile);
    }

    #[test]
    fn blocklist_fetch_install_up_to_date_and_downgrade_rejected() {
        let mirror = temp_dir("mirror-list");
        let profile = temp_dir("profile-list");
        let id_a = "a".repeat(32);
        let id_b = "b".repeat(32);
        // مكرر وتعليق: التثبيت ينقّي ويرتّب.
        let payload = format!("# list\n{id_b}\n{id_a}\n{id_b}\n").into_bytes();
        let endpoint = write_mirror(
            &mirror,
            UpdateKind::ExtensionBlocklist,
            "2.0.0",
            &payload,
            None,
        );
        let mut transport = LocalDirTransport {
            root: mirror.clone(),
        };
        let out = fetch_and_install_update(
            UpdateKind::ExtensionBlocklist,
            Some(&endpoint),
            Some(&mut transport),
            &profile,
            2_000,
        );
        match out {
            UpdateOutcome::Installed { version, gate, .. } => {
                assert_eq!(version, "2.0.0");
                assert_eq!(gate, CapabilityGate::ReadyLocal);
            }
            other => panic!("expected installed, got {other:?}"),
        }
        let installed = std::fs::read_to_string(profile.join("extension-blocklist.txt")).unwrap();
        assert_eq!(installed, format!("{id_a}\n{id_b}\n"));

        // نفسه ثانية: محدّث بلا كتابة.
        let out = fetch_and_install_update(
            UpdateKind::ExtensionBlocklist,
            Some(&endpoint),
            Some(&mut transport),
            &profile,
            2_000,
        );
        assert!(matches!(out, UpdateOutcome::UpToDate { .. }), "{out:?}");

        // رجوع إصدار: رفض والمثبت لم يُلمس.
        let endpoint = write_mirror(
            &mirror,
            UpdateKind::ExtensionBlocklist,
            "1.0.0",
            format!("{id_a}\n").as_bytes(),
            None,
        );
        let out = fetch_and_install_update(
            UpdateKind::ExtensionBlocklist,
            Some(&endpoint),
            Some(&mut transport),
            &profile,
            2_000,
        );
        match out {
            UpdateOutcome::Rejected { reason, .. } => {
                assert_eq!(reason, "update-downgrade-rejected")
            }
            other => panic!("expected downgrade rejection, got {other:?}"),
        }
        assert_eq!(
            std::fs::read_to_string(profile.join("extension-blocklist.txt")).unwrap(),
            installed
        );
        let _ = std::fs::remove_dir_all(&mirror);
        let _ = std::fs::remove_dir_all(&profile);
    }

    #[test]
    fn psst_and_component_install_and_hash_mismatch_keeps_old() {
        let mirror = temp_dir("mirror-psst");
        let profile = temp_dir("profile-psst");
        let bundle = serde_json::json!({
            "rules": {"example.com": {"version": 1}},
            "scripts": {"deny-notifications": "void 0;"}
        })
        .to_string()
        .into_bytes();
        let endpoint = write_mirror(&mirror, UpdateKind::PsstComponent, "1.2.0", &bundle, None);
        let mut transport = LocalDirTransport {
            root: mirror.clone(),
        };
        let out = fetch_and_install_update(
            UpdateKind::PsstComponent,
            Some(&endpoint),
            Some(&mut transport),
            &profile,
            2_000,
        );
        assert!(matches!(out, UpdateOutcome::Installed { .. }), "{out:?}");
        assert!(profile.join("psst-rules.json").is_file());
        assert_eq!(
            std::fs::read_to_string(
                profile.join("psst-component/scripts/deny-notifications/user.js")
            )
            .unwrap(),
            "void 0;"
        );

        // حمولة مبدّلة بعد المانيفست: بصمة ترفض والقديم باقٍ.
        let endpoint = write_mirror(&mirror, UpdateKind::PsstComponent, "1.3.0", &bundle, None);
        std::fs::write(mirror.join("payload.bin"), b"tampered").unwrap();
        let out = fetch_and_install_update(
            UpdateKind::PsstComponent,
            Some(&endpoint),
            Some(&mut transport),
            &profile,
            2_000,
        );
        match out {
            UpdateOutcome::Rejected { reason, .. } => {
                assert!(
                    reason == "update-payload-size-mismatch"
                        || reason == "update-payload-sha256-mismatch",
                    "{reason}"
                )
            }
            other => panic!("expected hash rejection, got {other:?}"),
        }
        assert!(profile
            .join("psst-component/scripts/deny-notifications/user.js")
            .is_file());

        // مكوّن عام: حمولة معتمة + مانيفست جانبي، بلا تنفيذ.
        let endpoint = write_mirror(
            &mirror,
            UpdateKind::Component,
            "3.0.0",
            b"component-bytes",
            Some("spellcheck-dict"),
        );
        let out = fetch_and_install_update(
            UpdateKind::Component,
            Some(&endpoint),
            Some(&mut transport),
            &profile,
            2_000,
        );
        assert!(matches!(out, UpdateOutcome::Installed { .. }), "{out:?}");
        assert_eq!(
            std::fs::read(profile.join("components/spellcheck-dict/payload.bin")).unwrap(),
            b"component-bytes"
        );
        let _ = std::fs::remove_dir_all(&mirror);
        let _ = std::fs::remove_dir_all(&profile);
    }

    #[test]
    fn manifest_rejects_traversal_expired_and_kind_mismatch() {
        let payload = b"x".repeat(10);
        let base = serde_json::json!({
            "kind": "psst-component", "version": "1.0.0",
            "issued_unix": 1_000, "expires_unix": 9_999_999,
            "payload_path": "../escape.bin",
            "payload_sha256": sha256_hex(&payload), "payload_size": payload.len(),
        });
        assert_eq!(
            UpdateManifest::parse(&base.to_string(), UpdateKind::PsstComponent),
            Err("update-manifest-payload-path-invalid")
        );
        assert_eq!(
            UpdateManifest::parse(&base.to_string(), UpdateKind::Component),
            Err("update-manifest-kind-mismatch")
        );

        // منتهي الصلاحية عند الجلب: رفض قبل الحمولة.
        let mirror = temp_dir("mirror-expired");
        let profile = temp_dir("profile-expired");
        let endpoint = write_mirror(
            &mirror,
            UpdateKind::ExtensionBlocklist,
            "1.0.0",
            format!("{}\n", "a".repeat(32)).as_bytes(),
            None,
        );
        let mut transport = LocalDirTransport {
            root: mirror.clone(),
        };
        let out = fetch_and_install_update(
            UpdateKind::ExtensionBlocklist,
            Some(&endpoint),
            Some(&mut transport),
            &profile,
            99_999_999,
        );
        match out {
            UpdateOutcome::Rejected { reason, .. } => {
                assert_eq!(reason, "update-manifest-expired")
            }
            other => panic!("expected expired rejection, got {other:?}"),
        }
        assert!(!profile.join("extension-blocklist.txt").exists());
        let _ = std::fs::remove_dir_all(&mirror);
        let _ = std::fs::remove_dir_all(&profile);
    }

    #[test]
    fn gate_report_counts_only_ready_local_as_present() {
        let profile = temp_dir("report");
        let cdm = probe_cdm(&profile, CdmPlatform::LinuxX64);
        let threat = assess_local_threat("https://a.test/f.txt", "f.txt", Some(b"hi"), None, 1_000);
        let wallet = wallet_provider_plan(
            "https://dapp.example",
            "0x1",
            "123e4567-e89b-12d3-a456-426614174000",
        );
        let pdf = PdfRasterOutcome::RendererUnavailable {
            gate: CapabilityGate::UnavailableLocal,
        };
        let lists =
            fetch_and_install_update(UpdateKind::ExtensionBlocklist, None, None, &profile, 1_000);
        let psst = fetch_and_install_update(UpdateKind::PsstComponent, None, None, &profile, 1_000);
        let report = gate_report(&cdm, &threat, wallet.as_ref(), &pdf, &lists, &psst);
        // الحكم المحلي وحده منجز؛ الباقي بوابات معلنة.
        assert_eq!(report.present_count(), 1);
        // بند 33: كل نقص عيب صريح، حتى الحكم المحلي
        // المنجز (مصدره السحابي غائب) والرسم النظامي.
        assert_eq!(report.open_defects().len(), 6);
        assert!(report
            .open_defects()
            .contains(&"defect-remote-threat-source-missing"));
        let tsv = report.render_tsv();
        for needle in [
            "cdm-widevine\tNeedsOwnService",
            "threat-verdict\tReadyLocal",
            "wallet-provider-injection\tPendingHost",
            "pdf-raster\tUnavailableLocal",
            "extension-lists-components-fetch\tNeedsOwnService",
            "psst-update\tNeedsOwnService",
        ] {
            assert!(tsv.contains(needle), "missing {needle} in {tsv}");
        }
        let _ = std::fs::remove_dir_all(&profile);
    }
}

// ---------- إعدادات البوابات (SPEC بند 32) ----------

/// إعدادات الأسطح الستة بمعاني Brave الوظيفية
/// كاملة (بند 32: الوظائف والإعدادات كالأصل)،
/// بأسماء/هوية ONYX عندنا لا نسخ واجهة. الافتراضات
/// كما سلوك الأصل: سؤال Widevine قبل التثبيت،
/// حماية تنزيل قائمة، مزوّد محفظة قائم، عارض PDF
/// قائم، تحديث مكوّنات/قوائم تلقائي، وPSST قائم.
/// إطفاء أي إعداد بوابة قرار صريحة في نتيجته،
/// لا اختفاء صامت للقدرة.
/// وضع حماية التصفح/التنزيل بمعاني الأصل الثلاثة.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SafeBrowsingMode {
    Standard,
    Enhanced,
    Off,
}

/// مزوّد المحفظة الافتراضي بمعاني إعداد الأصل:
/// محفظتنا، أو إضافة، أو لا مزوّد محقون.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WalletDefaultProvider {
    OnyxWallet,
    Extension,
    None,
}

/// سلوك فتح PDF بمعاني إعداد الأصل.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PdfOpenBehavior {
    OpenInBrowser,
    Download,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GateSettings {
    pub widevine_opted_in: bool,
    pub ask_widevine_install: bool,
    pub safe_browsing_mode: SafeBrowsingMode,
    pub wallet_provider_enabled: bool,
    pub wallet_default_provider: WalletDefaultProvider,
    pub pdf_viewer_enabled: bool,
    pub pdf_open_behavior: PdfOpenBehavior,
    pub component_updates_enabled: bool,
    pub psst_enabled: bool,
}

impl Default for GateSettings {
    fn default() -> Self {
        GateSettings {
            widevine_opted_in: false,
            ask_widevine_install: true,
            safe_browsing_mode: SafeBrowsingMode::Standard,
            wallet_provider_enabled: true,
            wallet_default_provider: WalletDefaultProvider::OnyxWallet,
            pdf_viewer_enabled: true,
            pdf_open_behavior: PdfOpenBehavior::OpenInBrowser,
            component_updates_enabled: true,
            psst_enabled: true,
        }
    }
}

impl GateSettings {
    /// قراءة من نص `profile.txt` (`key=value` بسطر):
    /// مفاتيح Widevine بأسماء الجسر المترجمة نفسها
    /// حتى لا تنقسم الحقيقة، وبقية المفاتيح بهويتنا
    /// `onyx.gates.*`. قيمة فاسدة = الافتراضي،
    /// ومفتاح مجهول يُتجاهل (ملف بروفايل مشترك).
    pub fn parse_profile(text: &str) -> Self {
        let mut settings = GateSettings::default();
        for line in text.lines() {
            if let Some((key, value)) = line.split_once('=') {
                match (key.trim(), value.trim()) {
                    ("onyx.gates.safe_browsing", "standard") => {
                        settings.safe_browsing_mode = SafeBrowsingMode::Standard
                    }
                    ("onyx.gates.safe_browsing", "enhanced") => {
                        settings.safe_browsing_mode = SafeBrowsingMode::Enhanced
                    }
                    ("onyx.gates.safe_browsing", "off") => {
                        settings.safe_browsing_mode = SafeBrowsingMode::Off
                    }
                    ("onyx.gates.wallet_default_provider", "onyx") => {
                        settings.wallet_default_provider = WalletDefaultProvider::OnyxWallet
                    }
                    ("onyx.gates.wallet_default_provider", "extension") => {
                        settings.wallet_default_provider = WalletDefaultProvider::Extension
                    }
                    ("onyx.gates.wallet_default_provider", "none") => {
                        settings.wallet_default_provider = WalletDefaultProvider::None
                    }
                    ("onyx.gates.pdf_open_behavior", "open") => {
                        settings.pdf_open_behavior = PdfOpenBehavior::OpenInBrowser
                    }
                    ("onyx.gates.pdf_open_behavior", "download") => {
                        settings.pdf_open_behavior = PdfOpenBehavior::Download
                    }
                    _ => {}
                }
            }
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            let parsed = match value.trim() {
                "true" => Some(true),
                "false" => Some(false),
                _ => None,
            };
            let Some(parsed) = parsed else { continue };
            match key.trim() {
                crate::data_stage4::WIDEVINE_OPTED_IN_PREF => settings.widevine_opted_in = parsed,
                crate::data_stage4::ASK_WIDEVINE_INSTALL_PREF => {
                    settings.ask_widevine_install = parsed
                }
                "onyx.gates.download_protection" => {
                    settings.safe_browsing_mode = if parsed {
                        SafeBrowsingMode::Standard
                    } else {
                        SafeBrowsingMode::Off
                    }
                }
                "onyx.gates.wallet_provider" => settings.wallet_provider_enabled = parsed,
                "onyx.gates.pdf_viewer" => settings.pdf_viewer_enabled = parsed,
                "onyx.gates.component_updates" => settings.component_updates_enabled = parsed,
                "onyx.gates.psst" => settings.psst_enabled = parsed,
                _ => {}
            }
        }
        settings
    }

    pub fn download_protection_enabled(&self) -> bool {
        self.safe_browsing_mode != SafeBrowsingMode::Off
    }

    /// خطة مزوّد محفظة محترمة للإعداد: مطفأ = لا
    /// خطة أصلًا (لا حقن ضد إعداد المستخدم).
    pub fn wallet_plan(
        &self,
        origin: &str,
        chain_id_hex: &str,
        announce_uuid: &str,
    ) -> Option<WalletProviderPlan> {
        if !self.wallet_provider_enabled
            || self.wallet_default_provider != WalletDefaultProvider::OnyxWallet
        {
            return None;
        }
        wallet_provider_plan(origin, chain_id_hex, announce_uuid)
    }

    /// رسم PDF محترم للإعداد: مطفأ = رفض قرار صريح.
    pub fn rasterize_pdf(
        &self,
        pdf_bytes: &[u8],
        page_index: u32,
        dpi: u32,
        work_dir: &Path,
    ) -> PdfRasterOutcome {
        if !self.pdf_viewer_enabled || self.pdf_open_behavior == PdfOpenBehavior::Download {
            return PdfRasterOutcome::Rejected {
                reason: if self.pdf_viewer_enabled {
                    "pdf-download-by-setting"
                } else {
                    "pdf-viewer-disabled-by-setting"
                },
                gate: CapabilityGate::BlockedByDecision,
            };
        }
        rasterize_pdf_page(pdf_bytes, page_index, dpi, work_dir)
    }

    /// جلب تحديث محترم للإعدادات: تحديث مكوّنات
    /// مطفأ يمنع الكل، وPSST مطفأ يمنع نوعه وحده.
    pub fn fetch_update(
        &self,
        kind: UpdateKind,
        endpoint: Option<&str>,
        transport: Option<&mut dyn UpdateTransport>,
        profile_dir: &Path,
        now_unix: i64,
    ) -> UpdateOutcome {
        if !self.component_updates_enabled
            || (kind == UpdateKind::PsstComponent && !self.psst_enabled)
        {
            return UpdateOutcome::Rejected {
                kind,
                reason: "update-disabled-by-setting",
                gate: CapabilityGate::BlockedByDecision,
            };
        }
        fetch_and_install_update(kind, endpoint, transport, profile_dir, now_unix)
    }
}

#[cfg(test)]
mod settings_tests {
    use super::*;

    #[test]
    fn gate_settings_defaults_match_original_function_and_parse_profile() {
        let defaults = GateSettings::default();
        assert!(!defaults.widevine_opted_in && defaults.ask_widevine_install);
        assert!(defaults.download_protection_enabled());
        assert_eq!(defaults.safe_browsing_mode, SafeBrowsingMode::Standard);
        assert_eq!(
            defaults.wallet_default_provider,
            WalletDefaultProvider::OnyxWallet
        );
        assert_eq!(defaults.pdf_open_behavior, PdfOpenBehavior::OpenInBrowser);
        assert!(defaults.wallet_provider_enabled && defaults.pdf_viewer_enabled);
        assert!(defaults.component_updates_enabled && defaults.psst_enabled);

        let parsed = GateSettings::parse_profile(
            "brave.widevine_opted_in=true\n\
             onyx.gates.wallet_provider=false\n\
             onyx.gates.pdf_viewer=banana\n\
             onyx.gates.safe_browsing=enhanced\n\
             onyx.gates.wallet_default_provider=extension\n\
             unknown.key=false\n",
        );
        assert!(parsed.widevine_opted_in);
        assert!(!parsed.wallet_provider_enabled);
        // قيمة فاسدة تبقى على الافتراضي لا تنقلب صامتًا.
        assert!(parsed.pdf_viewer_enabled);
        assert_eq!(parsed.safe_browsing_mode, SafeBrowsingMode::Enhanced);
        assert_eq!(
            parsed.wallet_default_provider,
            WalletDefaultProvider::Extension
        );

        // مطفأ بالإعداد: لا خطة محفظة ولا رسم ولا جلب.
        assert!(parsed
            .wallet_plan(
                "https://dapp.example",
                "0x1",
                "123e4567-e89b-12d3-a456-426614174000"
            )
            .is_none());
        let off = GateSettings {
            pdf_viewer_enabled: false,
            component_updates_enabled: false,
            ..GateSettings::default()
        };
        match off.rasterize_pdf(b"junk", 0, 72, Path::new("/tmp")) {
            PdfRasterOutcome::Rejected { reason, gate } => {
                assert_eq!(reason, "pdf-viewer-disabled-by-setting");
                assert_eq!(gate, CapabilityGate::BlockedByDecision);
            }
            other => panic!("expected setting rejection, got {other:?}"),
        }
        let out = off.fetch_update(
            UpdateKind::Component,
            Some("https://updates.onyx.example/m.json"),
            None,
            Path::new("/tmp"),
            1_000,
        );
        match out {
            UpdateOutcome::Rejected { reason, .. } => {
                assert_eq!(reason, "update-disabled-by-setting")
            }
            other => panic!("expected setting rejection, got {other:?}"),
        }
    }
    #[test]
    fn pdf_rendered_defect_reports_both_external_engine_limits() {
        // وحدة Sol بمراجعة Muse: العيبان معًا، بلا ادعاء عزل.
        let defects: Vec<&str> = PDF_RENDERED_DEFECT.split('+').collect();
        assert_eq!(
            defects,
            vec![
                "defect-bundled-pdf-engine-missing",
                "defect-external-system-pdf-renderer",
            ]
        );
        assert!(defects.iter().all(|d| d.starts_with("defect-")));
    }

    // اختبارات عدائية كتبها DeepSeek TokenRouter مفتاح أول deepseek/deepseek-v4.1-flash-1214-free، تحقق Muse حرفيًا
    // وشغّلها قبل الدمج (docs/DEEPSEEK-ONYX-RUST-AR.md).
    #[test]
    fn ds_r1_parse_version_and_compare_boundaries() {
        assert_eq!(parse_version(" 1.2.3 "), Some(vec![1, 2, 3]));
        assert_eq!(parse_version(""), None);
        assert_eq!(parse_version("   "), None);
        assert_eq!(parse_version("1..2"), None);
        assert_eq!(parse_version("1."), None);
        assert_eq!(parse_version(".1"), None);
        assert_eq!(parse_version("1.2.a"), None);

        assert_eq!(parse_version("01.002"), Some(vec![1, 2]));
        assert_eq!(parse_version("9999999999"), Some(vec![9_999_999_999]));
        assert_eq!(parse_version("99999999999"), None);

        let exactly_65 = "1234567890.".repeat(5) + "1234567890";
        assert_eq!(exactly_65.len(), 65);
        assert_eq!(parse_version(&exactly_65), None);

        assert_eq!(version_cmp("1.0", "1"), Some(std::cmp::Ordering::Equal));
        assert_eq!(
            version_cmp("1.2", "1.2.0.0"),
            Some(std::cmp::Ordering::Equal)
        );
        assert_eq!(version_cmp("1", "1.0.1"), Some(std::cmp::Ordering::Less));
        assert_eq!(
            version_cmp("1.10", "1.2"),
            Some(std::cmp::Ordering::Greater)
        );
        assert_eq!(version_cmp("01.02", "1.2"), Some(std::cmp::Ordering::Equal));
        assert_eq!(version_cmp("1.2", "bad"), None);
    }

    #[test]
    fn ds_r1_normalize_host_and_host_of_url_boundaries() {
        assert_eq!(
            normalize_host(" Example.COM. "),
            Some("example.com".to_string())
        );
        assert_eq!(normalize_host("example..com"), None);
        assert_eq!(normalize_host(".example.com"), None);
        assert_eq!(normalize_host("example.com:443"), None);
        assert_eq!(normalize_host("user@example.com"), None);
        assert_eq!(normalize_host("exa_mple.com"), None);
        assert_eq!(normalize_host(""), None);

        // 253 صالحًا بمقاطع ≤63؛ مقطع واحد 253 مرفوض
        // (حد مقطع DNS، مراجعة TEAM10/Sol على ds_r1).
        let h253 = format!(
            "{}.{}.{}.{}",
            "a".repeat(63),
            "b".repeat(63),
            "c".repeat(63),
            "d".repeat(61)
        );
        assert_eq!(h253.len(), 253);
        assert_eq!(normalize_host(&h253), Some(h253.clone()));
        assert_eq!(normalize_host(&"a".repeat(253)), None);
        assert_eq!(normalize_host(&format!("{h253}x")), None);

        assert_eq!(
            host_of_url("HTTPS://Example.COM.:443/path?q#frag"),
            Some("example.com".to_string())
        );
        assert_eq!(
            host_of_url("https://user:pass@host.example:8443/p"),
            Some("host.example".to_string())
        );
        assert_eq!(
            host_of_url("https://evil.com@brave.com/path"),
            Some("brave.com".to_string())
        );
        assert_eq!(
            host_of_url("https://example.com?x=1"),
            Some("example.com".to_string())
        );
        assert_eq!(
            host_of_url("https://example.com#frag"),
            Some("example.com".to_string())
        );
        assert_eq!(host_of_url("https:///path"), None);
        assert_eq!(host_of_url("no-scheme.example"), None);
    }

    #[test]
    fn ds_r1_secure_origin_and_update_endpoint_boundaries() {
        assert!(secure_origin("https://example.com"));
        assert!(secure_origin("https://example.com/"));
        // أصل صارم بعد مراجعة TEAM10: مسار ليس أصلًا.
        assert!(!secure_origin("https://example.com/path"));
        assert!(secure_origin("https://EXAMPLE.com."));
        assert!(!secure_origin("https://"));
        assert!(!secure_origin("http://example.com"));
        assert!(!secure_origin("ftp://example.com"));
        assert!(!secure_origin("http://localhost.evil.com"));
        assert!(secure_origin("http://localhost"));
        assert!(secure_origin("http://LOCALHOST.:8080"));
        assert!(!secure_origin("http://127.0.0.1.:3000/path"));
        assert!(secure_origin("http://127.0.0.1:3000"));
        assert!(secure_origin("http://[::1]:8080"));
        assert!(!secure_origin("http://localhost@evil.com"));

        assert_eq!(
            validate_update_endpoint("https://example.com/update"),
            Ok(())
        );
        assert_eq!(validate_update_endpoint("https://notbrave.com"), Ok(()));
        assert_eq!(
            validate_update_endpoint("https://brave.com.evil.com"),
            Ok(())
        );
        assert_eq!(
            validate_update_endpoint("https://evil.com/path@brave.com"),
            Ok(())
        );
        assert_eq!(
            validate_update_endpoint("https://brave.com"),
            Err("update-endpoint-forbidden-destination")
        );
        assert_eq!(
            validate_update_endpoint("https://sub.brave.com"),
            Err("update-endpoint-forbidden-destination")
        );
        assert_eq!(
            validate_update_endpoint("https://BRAVE.COM."),
            Err("update-endpoint-forbidden-destination")
        );
        assert_eq!(
            validate_update_endpoint("https://brave.com:443"),
            Err("update-endpoint-forbidden-destination")
        );
        assert_eq!(
            validate_update_endpoint("https://user@example.com"),
            Err("update-endpoint-invalid")
        );
        assert_eq!(
            validate_update_endpoint("https://example.com#frag"),
            Err("update-endpoint-invalid")
        );

        let too_long = format!("https://example.com/{}", "a".repeat(2048));
        assert_eq!(
            validate_update_endpoint(&too_long),
            Err("update-endpoint-invalid")
        );

        assert_eq!(validate_update_endpoint("http://localhost"), Ok(()));
        assert_eq!(
            validate_update_endpoint("http://LOCALHOST.:8080/update"),
            Ok(())
        );
        assert_eq!(validate_update_endpoint("http://127.0.0.1:8080"), Ok(()));
        assert_eq!(
            validate_update_endpoint("http://example.com"),
            Err("update-endpoint-not-secure")
        );
        assert_eq!(
            validate_update_endpoint("http://localhost.evil.com"),
            Err("update-endpoint-not-secure")
        );
        assert_eq!(
            validate_update_endpoint("ftp://example.com"),
            Err("update-endpoint-not-secure")
        );
    }
    #[test]
    fn team10_review_gates_holes_closed() {
        // منفذ تحديث فاسد و% مضيف وsecure_origin وIPv6:
        // ثغرات DeepSeek/Sol المؤكدة في مراجعة TEAM10.
        for bad in [
            "https://example.com:notaport/update",
            "https://example.com:0/update",
            "https://example.com:65536/update",
            "https://brave.com%2eevil.com/update",
            "https://example.com%2e/update",
            "https://exam ple.com/update",
        ] {
            assert!(validate_update_endpoint(bad).is_err(), "{bad}");
        }
        assert_eq!(validate_update_endpoint("http://[::1]:8080/m.json"), Ok(()));
        assert_eq!(
            validate_update_endpoint("HTTPS://updates.onyx.example/m.json"),
            Ok(())
        );
        assert_eq!(normalize_host("brave.com%2eevil.com"), None);
        assert_eq!(normalize_host("example.com.."), None);
        assert_eq!(normalize_host("-bad.example"), None);
        assert_eq!(normalize_host("bad-.example"), None);
        assert_eq!(normalize_host("999.1.1.1"), None);
        assert_eq!(
            host_of_url("https://[2001:db8::1]:8443/p"),
            Some("2001:db8::1".to_string())
        );
        assert_eq!(host_of_url("https://example.com:notaport/p"), None);
        for bad in [
            "https://user@example.com",
            "https://example.com:notaport",
            "https://example.com/path",
            "https://example.com?q=1",
            "https://example.com#frag",
            "http://[::2]",
        ] {
            assert!(!secure_origin(bad), "{bad}");
        }
        assert!(secure_origin("HTTPS://EXAMPLE.com:8443"));
        // عيب CDM يحمل مصدر البصمة غير الموثوق صراحة.
        assert!(CDM_PRESENT_DEFECT.contains("defect-cdm-fingerprint-source-untrusted"));
    }

    #[test]
    fn sol_wallet_method_classification_boundaries() {
        // وحدة Sol بمراجعة Muse وتقوية تأكيداتها لأسباب دقيقة.
        for (m, want) in [
            ("eth_chainId", WalletMethodClass::ReadOnly),
            ("eth_call", WalletMethodClass::ReadOnly),
            ("eth_accounts", WalletMethodClass::NeedsApproval),
            ("personal_sign", WalletMethodClass::NeedsApproval),
            ("eth_signTypedData_v4", WalletMethodClass::NeedsApproval),
            ("eth_sign", WalletMethodClass::Forbidden),
            ("ETH_SIGN", WalletMethodClass::Unknown),
            (" eth_chainId ", WalletMethodClass::Unknown),
            ("", WalletMethodClass::Unknown),
        ] {
            assert_eq!(classify_wallet_method(m), want, "{m}");
        }
        let v = validate_wallet_request("http://localhost:8545", "eth_chainId", None);
        assert_eq!(v.reason, "wallet-read-only-pending-host");
        let v = validate_wallet_request("http://example.com", "eth_sign", Some("{"));
        assert_eq!(v.reason, "wallet-origin-not-secure");
        let v = validate_wallet_request("https://example.com", "eth_sign", None);
        assert_eq!(v.reason, "wallet-method-forbidden");
        let v = validate_wallet_request("https://example.com", "ETH_SIGN", None);
        assert_eq!(v.reason, "wallet-method-unknown");
        for bad in ["{", "7", "\"text\""] {
            let v = validate_wallet_request("https://example.com", "eth_call", Some(bad));
            assert_eq!(v.reason, "wallet-params-invalid", "{bad}");
        }
        for ok in ["[]", "{}", "null"] {
            let v = validate_wallet_request("https://example.com", "eth_call", Some(ok));
            assert_eq!(v.reason, "wallet-read-only-pending-host", "{ok}");
        }
        let big = format!("[\"{}\"]", "x".repeat(70_000));
        let v = validate_wallet_request("https://example.com", "eth_call", Some(&big));
        assert_eq!(v.reason, "wallet-params-oversize");
    }
}
