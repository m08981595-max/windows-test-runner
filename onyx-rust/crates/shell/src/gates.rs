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
//!
//! TEAM12: نقل HTTP حقيقي بمقبس لكن **loopback
//! وحده** (`LoopbackHttpTransport`، بلا إعادة
//! توجيه/ترميز، بمهلات وسقف حجم أثناء القراءة)؛
//! HTTPS لخدمة مقابلنا ما زال غائبًا صراحة
//! (`defect-https-update-transport-missing`) فلا
//! خدمة سحابية مدّعاة. وقراءات الملفات في هذه
//! الحدود محدودة الحجم/ملف عادي/بصمة متدفقة،
//! وحكم تهديد برأس محتوى وحده للمفرط الحجم بلا
//! بصمة جزئية تُقرأ بصمة كاملة.
//!
//! TEAM12-DRM-THREAT (بند 36): خطة CDM بسلوك
//! Brave وافتراضاته (مطفأ/سؤال/Tor/منصة) وبوابة
//! ترخيص رسمي وVMP بلا بديل وهمي، وعميل قائمة
//! تهديد HTTPS موقّع Ed25519 من مصدر نظيرنا
//! القابل للإعداد بموافقة صريحة قبل أي طلب،
//! فشلًا مغلقًا (`docs/TEAM12-DRM-THREAT-AR.md`).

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

/// قراءة ملف عادي بسقف صارم قبل/أثناء القراءة:
/// الحجم من البيانات الوصفية أولًا ثم `take(cap+1)`
/// فملف ينمو أثناء القراءة أو FIFO/جهاز لا يعلّق
/// المضيف ولا يبتلع ذاكرة بلا حد (TEAM12).
/// `None` لأي تجاوز/غير عادي/خطأ — فشل مغلق.
pub fn read_regular_file_bounded(path: &Path, max_bytes: u64) -> Option<Vec<u8>> {
    use std::io::Read as _;
    let meta = std::fs::metadata(path).ok()?;
    if !meta.is_file() || meta.len() > max_bytes {
        return None;
    }
    let mut file = std::fs::File::open(path).ok()?;
    // الملف المفتوح نفسه عادي وبحجم ضمن السقف؛
    // تبديل المسار بين الفحص والفتح لا يمر صامتًا.
    let handle_meta = file.metadata().ok()?;
    if !handle_meta.is_file() || handle_meta.len() > max_bytes {
        return None;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt as _;
        if handle_meta.dev() != meta.dev() || handle_meta.ino() != meta.ino() {
            return None;
        }
    }
    let mut bytes = Vec::with_capacity(handle_meta.len() as usize);
    file.by_ref()
        .take(max_bytes + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.len() as u64 > max_bytes {
        return None;
    }
    Some(bytes)
}

/// نتيجة بصمة متدفقة: بصمة كاملة وحجم فعلي ورأس
/// محتوى محفوظ للشمّ، بلا حمل الملف كله في الذاكرة.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StreamedHash {
    pub sha256: String,
    pub size: u64,
    pub head: Vec<u8>,
}

/// بصمة SHA-256 متدفقة بسقف: تجاوز السقف أو خطأ
/// قراءة = `None` (لا بصمة جزئية أبدًا). الرأس
/// أول `head_bytes` بايتًا على الأكثر.
pub fn hash_reader_bounded(
    reader: &mut dyn std::io::Read,
    max_bytes: u64,
    head_bytes: usize,
) -> Option<StreamedHash> {
    use sha2::{Digest as _, Sha256};
    let mut hasher = Sha256::new();
    let mut head = Vec::with_capacity(head_bytes.min(8192));
    let mut size: u64 = 0;
    let mut buf = [0u8; 8192];
    loop {
        let n = reader.read(&mut buf).ok()?;
        if n == 0 {
            break;
        }
        size = size.checked_add(n as u64)?;
        if size > max_bytes {
            return None;
        }
        hasher.update(&buf[..n]);
        if head.len() < head_bytes {
            let take = (head_bytes - head.len()).min(n);
            head.extend_from_slice(&buf[..take]);
        }
    }
    Some(StreamedHash {
        sha256: hasher
            .finalize()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect(),
        size,
        head,
    })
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
    // قراءة محدودة/ملف عادي قبل التخصيص (TEAM12):
    // مانيفست عملاق أو FIFO لا يُقرأ بلا حد.
    let manifest_bytes = match read_regular_file_bounded(&manifest_real, 64 * 1024) {
        Some(bytes) => bytes,
        None => return invalid("cdm-manifest-missing-or-oversize"),
    };
    let manifest_text = match std::str::from_utf8(&manifest_bytes) {
        Ok(text) => text,
        Err(_) => return invalid("cdm-manifest-invalid-json"),
    };
    let manifest: serde_json::Value = match serde_json::from_str(manifest_text) {
        Ok(value) => value,
        Err(_) => return invalid("cdm-manifest-invalid-json"),
    };
    // اسم صارم لا احتواء: «NotWidevineEvil» لا يمر.
    let name_ok = manifest
        .get("name")
        .and_then(|v| v.as_str())
        .map(|n| {
            let n = n.trim().to_ascii_lowercase();
            n == "widevine content decryption module"
                || n == "widevinecdm"
                || n.starts_with("widevine ")
        })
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
    if !lib_file.metadata().map(|m| m.is_file()).unwrap_or(false)
        || !(CDM_MIN_LIB_BYTES..=CDM_MAX_LIB_BYTES).contains(&size)
    {
        return invalid("cdm-library-size-out-of-range");
    }
    // بصمة متدفقة (TEAM12): لا حمل مكتبة حتى
    // 64MiB في الذاكرة، والحجم الفعلي يطابق المعلن.
    let Some(streamed) = hash_reader_bounded(&mut lib_file, CDM_MAX_LIB_BYTES, 4) else {
        return invalid("cdm-library-unreadable");
    };
    if streamed.size != size {
        return invalid("cdm-library-unreadable");
    }
    if !platform.magic_ok(&streamed.head) {
        return invalid("cdm-library-magic-mismatch");
    }
    CdmProbe::PresentUnverified {
        version,
        lib_path: lib_real,
        lib_size: size,
        lib_sha256: streamed.sha256,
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
    /// محتوى أكبر من سقف البصمة: شمّ الرأس وحده
    /// جرى، ولا بصمة كاملة فلا سماح/لا «لا إشارة».
    ContentTooLargeToHash,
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
            ThreatReason::ContentTooLargeToHash => "content-too-large-to-hash",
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
    let sha256 = content.map(sha256_hex);
    assess_local_threat_inner(
        subject_url,
        filename,
        content,
        sha256,
        false,
        list,
        now_unix,
    )
}

/// حكم برأس محتوى وحده (ملف أكبر من سقف البصمة،
/// TEAM12): الشمّ والتمويه والمضيف يعملون، لكن
/// بصمة الرأس لا تُحسب ولا تُطابَق قوائم أبدًا —
/// `full_sha256` بصمة الملف كله من بصمة متدفقة
/// إن وُجدت، وغيابها يجعل الحكم مجهولًا صريحًا
/// (`ContentTooLargeToHash`) لا «لا إشارة» ولا
/// سماحًا، حتى مع قائمة طازجة.
pub fn assess_local_threat_head(
    subject_url: &str,
    filename: &str,
    head: Option<&[u8]>,
    full_sha256: Option<&str>,
    list: Option<&LocalThreatList>,
    now_unix: i64,
) -> LocalThreatVerdict {
    // بصمة مدّعاة غير صالحة الشكل تُهمل فشلًا
    // مغلقًا (مجهول) لا تُطابَق.
    let sha256 = full_sha256.filter(|h| is_sha256_hex(h)).map(str::to_string);
    let incomplete = sha256.is_none();
    assess_local_threat_inner(
        subject_url,
        filename,
        head,
        sha256,
        incomplete,
        list,
        now_unix,
    )
}

fn assess_local_threat_inner(
    subject_url: &str,
    filename: &str,
    content: Option<&[u8]>,
    sha256: Option<String>,
    content_incomplete: bool,
    list: Option<&LocalThreatList>,
    now_unix: i64,
) -> LocalThreatVerdict {
    let mut reasons = Vec::new();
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
    // محتوى ناقص (رأس وحده بلا بصمة كاملة): مجهول
    // صريح، لا يصل لسماح/لا-إشارة أدناه.
    if content_incomplete {
        reasons.push(ThreatReason::ContentTooLargeToHash);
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

// ---------- 2ب) TEAM12-DRM-THREAT: CDM مرخّص وعميل تهديد موقّع ----------
//
// السلوك والإعدادات والافتراضات كما Brave من مصدره
// (SPEC بند 36) بهوية ONYX ونظائرنا، بلا endpoints
// ولا مفاتيح ولا هوية Brave/Google في الكود:
// - Widevine مطفأ افتراضيًا (`widevine_opted_in=false`)
//   والسؤال عند طلب موقع مفعّل افتراضيًا
//   (`ask_widevine_install=true`)؛ قبول الطلب يفعّل
//   عالميًا ورفضه مع «لا تسأل مجددًا» يطفئ السؤال،
//   ونافذة Tor لا تعرض الطلب ولا تجلب المكوّن أبدًا،
//   وLinux غير x64 لا يعرض الطلب (المكوّن غير متاح
//   علنًا هناك في الأصل).
// - حماية التصفح Standard افتراضيًا (قائمة محلية)،
//   وEnhanced اختيار صريح، وOff إطفاء كامل؛ تقارير
//   Safe Browsing الموسعة/Scout والفحص العميق
//   مطفأة افتراضيًا في الأصل ولا تُفعَّل من عندنا.
// قيود الترخيص/الخادم موثقة في
// `docs/TEAM12-DRM-THREAT-AR.md`: لا CDM بلا ترخيص
// رسمي، ولا بيانات لأي مصدر تهديد قبل موافقة صريحة.

/// حالة ترخيص Widevine كما يثبتها بناء/إعداد
/// التوزيع، لا مفتاح مستخدم: اتفاقية ترخيص رسمية
/// مع Google وحدها تفتح مسار CDM، وعلى Windows/
/// macOS يلزم فوقها اعتماد VMP (Verified Media
/// Path) بتوقيع تقبله Widevine، وإلا رفضت خوادم
/// تراخيص الإنتاج العميل غير الموثّق. الافتراضي
/// عندنا `NotLicensed` حتى يقوم الترخيص فعلًا.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WidevineLicenseState {
    NotLicensed,
    /// مرخّص رسميًا بلا اعتماد VMP: يكفي حيث لا
    /// VMP أصلًا (Linux)، ولا يكفي Windows/macOS.
    LicensedWithoutVmp,
    LicensedWithVmp,
}

impl WidevineLicenseState {
    fn licensed(self) -> bool {
        !matches!(self, WidevineLicenseState::NotLicensed)
    }
    fn sufficient_for(self, platform: CdmPlatform) -> bool {
        match platform {
            CdmPlatform::WindowsX64
            | CdmPlatform::WindowsArm64
            | CdmPlatform::MacX64
            | CdmPlatform::MacArm64 => {
                matches!(self, WidevineLicenseState::LicensedWithVmp)
            }
            CdmPlatform::LinuxX64 | CdmPlatform::LinuxArm64 => self.licensed(),
        }
    }
}

/// خطة CDM التالية كما سلوك الأصل، بلا بديل وهمي:
/// كل خطة تقول من يملك الخطوة وبأي عيب صريح.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DrmCdmPlan {
    /// نافذة Tor: لا طلب ولا جلب مكوّن (الأصل).
    BlockedTorProfile,
    /// منصة بلا مكوّن علني (Linux غير x64): لا طلب.
    BlockedUnsupportedPlatform,
    /// اعرض طلب الموافقة كما الأصل قبل أي جلب.
    ShowOptInPrompt,
    /// رفض سابق مع «لا تسأل مجددًا»: حظر صامت.
    BlockedDontAskAgain,
    /// موافقة قائمة لكن لا ترخيص رسمي: لا جلب.
    NeedsOfficialLicense,
    /// مرخّص بلا VMP على Windows/macOS: لا تشغيل
    /// إنتاجي موثّق حتى اعتماد VMP.
    NeedsVmpCertification,
    /// موافقة وترخيص كافٍ والمكوّن غائب: الجلب من
    /// قناة مكوّنات CEF الرسمية وحدها عند المضيف.
    NeedsOfficialCdmInstall,
    /// مكوّن موجود محليًا: تسجيله/التحقق من حداثته
    /// عند مضيف CEF، ولا ادعاء تشغيل هنا.
    PendingHostRegistration,
    /// مكوّن فاسد: لا استعمال؛ الإصلاح بإعادة جلب
    /// رسمية وحدها إن سمحت الموافقة والترخيص.
    BlockedInvalidComponent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DrmCdmOutcome {
    pub plan: DrmCdmPlan,
    pub gate: CapabilityGate,
    pub reason: &'static str,
    pub defect: &'static str,
    /// هل يجوز لمحدّث مكوّنات CEF أن يعمل لجلب/
    /// تحديث CDM؟ CEF Alloy يجلب CDM بعد بدء
    /// التشغيل افتراضيًا، فقبل موافقة المستخدم
    /// وكفاية الترخيص يجب على المضيف إبقاء تحديث
    /// المكوّنات معطّلًا لهذا المكوّن، وإلا خالف
    /// افتراضي الأصل (مطفأ حتى الموافقة).
    pub component_update_may_run: bool,
    /// CDM المجلوب حديثًا يعمل بعد ثوانٍ على
    /// Windows، وبعد إعادة تشغيل على بقية المنصات
    /// (سلوك CEF والأصل على Linux).
    pub restart_required: bool,
}

/// خطة DRM كاملة من الإعدادات والترخيص وفحص
/// المكوّن المحلي. فشل مغلق: أي نقص موافقة/
/// ترخيص/VMP يمنع الجلب والتشغيل معًا، والمكوّن
/// الموجود وحده لا يصنع قدرة ولا يثبت ترخيصًا.
pub fn drm_cdm_plan(
    settings: &GateSettings,
    is_tor_profile: bool,
    platform: CdmPlatform,
    license: WidevineLicenseState,
    probe: &CdmProbe,
) -> DrmCdmOutcome {
    let outcome =
        |plan, gate, reason, defect, component_update_may_run, restart_required| DrmCdmOutcome {
            plan,
            gate,
            reason,
            defect,
            component_update_may_run,
            restart_required,
        };
    if is_tor_profile {
        return outcome(
            DrmCdmPlan::BlockedTorProfile,
            CapabilityGate::BlockedByDecision,
            "drm-tor-profile-blocked",
            "-",
            false,
            false,
        );
    }
    // Linux غير x64: الأصل لا يعرض الطلب أصلًا.
    let unsupported = matches!(platform, CdmPlatform::LinuxArm64);
    if !settings.widevine_opted_in {
        if unsupported {
            return outcome(
                DrmCdmPlan::BlockedUnsupportedPlatform,
                CapabilityGate::BlockedByDecision,
                "drm-platform-unsupported",
                "defect-cdm-platform-unavailable",
                false,
                false,
            );
        }
        if settings.ask_widevine_install {
            return outcome(
                DrmCdmPlan::ShowOptInPrompt,
                CapabilityGate::PendingHost,
                "drm-widevine-opt-in-required",
                "defect-cdm-fetch-license-service-missing",
                false,
                false,
            );
        }
        return outcome(
            DrmCdmPlan::BlockedDontAskAgain,
            CapabilityGate::BlockedByDecision,
            "drm-widevine-dont-ask-again",
            "-",
            false,
            false,
        );
    }
    if !license.licensed() {
        return outcome(
            DrmCdmPlan::NeedsOfficialLicense,
            CapabilityGate::NeedsOwnService,
            "drm-widevine-license-missing",
            "defect-cdm-license-missing",
            false,
            false,
        );
    }
    if !license.sufficient_for(platform) {
        return outcome(
            DrmCdmPlan::NeedsVmpCertification,
            CapabilityGate::NeedsOwnService,
            "drm-widevine-vmp-certification-missing",
            "defect-cdm-vmp-certification-missing",
            false,
            false,
        );
    }
    let restart_required = !matches!(
        platform,
        CdmPlatform::WindowsX64 | CdmPlatform::WindowsArm64
    );
    match probe {
        CdmProbe::Absent { .. } => outcome(
            DrmCdmPlan::NeedsOfficialCdmInstall,
            CapabilityGate::NeedsOwnService,
            "cdm-absent-official-install-required",
            "defect-cdm-fetch-license-service-missing",
            true,
            restart_required,
        ),
        CdmProbe::Invalid { .. } => outcome(
            DrmCdmPlan::BlockedInvalidComponent,
            CapabilityGate::BlockedByDecision,
            "cdm-component-invalid-official-reinstall",
            "defect-cdm-component-invalid",
            true,
            restart_required,
        ),
        CdmProbe::PresentUnverified { .. } => outcome(
            DrmCdmPlan::PendingHostRegistration,
            CapabilityGate::PendingHost,
            "cdm-present-not-registered-by-host",
            CDM_PRESENT_DEFECT,
            true,
            false,
        ),
    }
}

/// موافقة بيانات مصدر التهديد السحابي، صريحة
/// ومتدرجة (SPEC بند 35-د): الافتراضي لا موافقة،
/// فلا طلب شبكي أصلًا — حتى جلب قائمة بلا بيانات
/// مستخدم ينتظر موافقة، لأن الطلب نفسه يكشف
/// عنوان IP وتوقيته للمصدر. `EnhancedLookup`
/// وحدها تسمح ببناء استعلام بصمة مختصر، ولا
/// مستوى يسمح بإرسال رابط كامل أو اسم ملف أو
/// محتوى أو تقارير موسعة.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThreatCloudConsent {
    NotGranted,
    /// جلب قائمة تهديد موقّعة فقط (Standard).
    ListDownload,
    /// جلب قائمة + استعلام بادئة بصمة (Enhanced).
    EnhancedLookup,
}

impl ThreatCloudConsent {
    pub fn allows_list_download(self) -> bool {
        matches!(
            self,
            ThreatCloudConsent::ListDownload | ThreatCloudConsent::EnhancedLookup
        )
    }
    pub fn allows_enhanced_lookup(self) -> bool {
        matches!(self, ThreatCloudConsent::EnhancedLookup)
    }
}

/// إعداد مصدر تهديد نظيرنا: أساس HTTPS قابل
/// للتبديل بأي مضيف يقدّم نفس التخطيط
/// (`manifest.json` + `manifest.json.sig` +
/// `threat-list.txt`)، وقناة، ومفتاح عام Ed25519
/// مثبّت للتحقق. لا أساس افتراضي في الكود ولا
/// مفتاح إنتاجي مضمّن: غياب الإعداد بوابة خدمة
/// صريحة، والمفتاح الصفري مرفوض فشلًا مغلقًا.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThreatSourceConfig {
    pub base_url: String,
    pub channel: String,
    pub public_key: [u8; 32],
}

/// نقل جلب تهديد قابل للحقن: الحقيقي HTTPS
/// ([`HttpsThreatTransport`])، والاختبارات تحقن
/// نقلًا عدّادًا يثبت صفر طلبات قبل الموافقة.
pub trait ThreatTransport {
    fn get(&mut self, url: &str, max_bytes: u64) -> Result<Vec<u8>, &'static str>;
}

/// نقل HTTPS حقيقي فوق نقل تحديث نظيرنا القائم
/// (ureq + rustls بجذور webpki، https_only يشمل
/// إعادة التوجيه، مهلة شاملة، حد حجم). حدّ صريح:
/// وجهة إعادة التوجيه لا تُفحص ضد قائمة المضيفين
/// الممنوعين في هذا النقل، فيبقى عيبًا معلنًا في
/// نتيجة التثبيت حتى نقل بلا إعادة توجيه عند
/// المضيف؛ التوقيع يجعل المحتوى موثوقًا رغم ذلك.
pub struct HttpsThreatTransport {
    inner: onyx_rust_updater::releases::HttpsTransport,
}

impl HttpsThreatTransport {
    pub fn new(timeout: std::time::Duration) -> Self {
        HttpsThreatTransport {
            inner: onyx_rust_updater::releases::HttpsTransport::new(timeout),
        }
    }
}

impl ThreatTransport for HttpsThreatTransport {
    fn get(&mut self, url: &str, max_bytes: u64) -> Result<Vec<u8>, &'static str> {
        use onyx_rust_updater::releases::Transport as _;
        // سبب ثابت واحد: نص خطأ النقل قد يحمل الرابط
        // أو رد الخادم فلا يدخل سجلًا/واجهة.
        self.inner
            .get(url, max_bytes)
            .map_err(|_| "threat-fetch-failed")
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThreatUpdateOutcome {
    /// `installed`/`up-to-date`/`needs-consent`/
    /// `needs-own-service`/`rejected`.
    pub action: &'static str,
    pub gate: CapabilityGate,
    pub reason: &'static str,
    pub defect: &'static str,
    pub version: Option<String>,
    pub sequence: Option<u64>,
    pub list_version: Option<u64>,
}

fn threat_outcome(
    action: &'static str,
    gate: CapabilityGate,
    reason: &'static str,
    defect: &'static str,
) -> ThreatUpdateOutcome {
    ThreatUpdateOutcome {
        action,
        gate,
        reason,
        defect,
        version: None,
        sequence: None,
        list_version: None,
    }
}

/// حالة قائمة التهديد المثبتة: تسلسل آخر مانيفست
/// مقبول وبصمة حمولته، لمنع إعادة تشغيل مانيفست
/// قديم موقّع (رجوع إصدار من الشبكة ممنوع).
fn installed_threat_state(profile_dir: &Path) -> Option<(u64, String)> {
    let bytes = read_regular_file_bounded(&profile_dir.join("threat-list.version"), 4096)?;
    let text = String::from_utf8(bytes).ok()?;
    let mut lines = text.lines();
    let sequence = lines.next()?.trim().parse::<u64>().ok()?;
    let sha = lines.next()?.trim().to_string();
    if is_sha256_hex(&sha) {
        Some((sequence, sha))
    } else {
        None
    }
}

fn installed_threat_list(profile_dir: &Path) -> Option<LocalThreatList> {
    let bytes = read_regular_file_bounded(&profile_dir.join("threat-list.txt"), 4 * 1024 * 1024)?;
    let text = String::from_utf8(bytes).ok()?;
    LocalThreatList::parse(&text).ok()
}

/// تحديث قائمة تهديد من مصدر نظيرنا الموقّع.
/// ترتيب الفشل المغلق مقصود: إعداد الحماية
/// والموافقة والإعداد تُفحص كلها قبل أي طلب
/// شبكي، فبلا موافقة صريحة صفر بايتات تخرج.
/// المانيفست يُتحقق توقيعه Ed25519 قبل تحليله
/// (عقد تحديث نظيرنا القائم)، والقناة والانتهاء
/// والتسلسل الأحادية وبصمة الحمولة وحجمها
/// وصرامة تحليل القائمة وطزاجتها شروط تثبيت،
/// والتثبيت ذري فوق `threat-list.txt` الذي يقرأه
/// حكم التهديد المحلي فعلًا. أي فشل يترك القائمة
/// المثبتة كما هي.
pub fn update_threat_list(
    settings: &GateSettings,
    config: Option<&ThreatSourceConfig>,
    transport: Option<&mut dyn ThreatTransport>,
    profile_dir: &Path,
    now_unix: i64,
) -> ThreatUpdateOutcome {
    if settings.safe_browsing_mode == SafeBrowsingMode::Off {
        return threat_outcome(
            "rejected",
            CapabilityGate::BlockedByDecision,
            "threat-protection-off-by-setting",
            "-",
        );
    }
    if !settings.threat_cloud_consent.allows_list_download() {
        return threat_outcome(
            "needs-consent",
            CapabilityGate::BlockedByDecision,
            "threat-cloud-consent-required",
            "defect-threat-source-consent-pending",
        );
    }
    let (Some(config), Some(transport)) = (config, transport) else {
        return threat_outcome(
            "needs-own-service",
            CapabilityGate::NeedsOwnService,
            "threat-source-not-configured",
            "defect-remote-threat-source-missing",
        );
    };
    let rejected = |reason: &'static str| {
        threat_outcome(
            "rejected",
            CapabilityGate::BlockedByDecision,
            reason,
            "defect-remote-threat-source-missing",
        )
    };
    // أساس نظيرنا وحده: https، بلا بيانات اعتماد/
    // استعلام/جزء، ولا مضيف Brave/Google/Chromium
    // حتى لو مرّره إعداد فاسد (تحقق وجهة التحديث
    // القائم + رفض الاستعلام هنا).
    if config.base_url.contains('?')
        || validate_update_endpoint(&config.base_url).is_err()
        || !config.base_url.to_ascii_lowercase().starts_with("https://")
    {
        return rejected("threat-source-endpoint-invalid");
    }
    if config.channel.is_empty()
        || config.channel.len() > 64
        || !config
            .channel
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    {
        return rejected("threat-source-channel-invalid");
    }
    if config.public_key == [0u8; 32] {
        return rejected("threat-source-key-not-configured");
    }
    let base = config.base_url.trim_end_matches('/');
    let manifest_bytes = match transport.get(
        &format!("{base}/manifest.json"),
        onyx_rust_updater::releases::MAX_MANIFEST_BYTES,
    ) {
        Ok(bytes) => bytes,
        Err(reason) => return rejected(reason),
    };
    let signature_bytes = match transport.get(
        &format!("{base}/manifest.json.sig"),
        onyx_rust_updater::releases::MAX_SIGNATURE_BYTES,
    ) {
        Ok(bytes) => bytes,
        Err(reason) => return rejected(reason),
    };
    let manifest = match onyx_rust_updater::releases::verify_and_parse_manifest(
        &manifest_bytes,
        &signature_bytes,
        &config.public_key,
    ) {
        Ok(manifest) => manifest,
        Err(onyx_rust_updater::releases::ReleaseError::BadSignature) => {
            return rejected("threat-manifest-bad-signature")
        }
        Err(_) => return rejected("threat-manifest-invalid"),
    };
    if manifest.channel != config.channel {
        return rejected("threat-manifest-channel-mismatch");
    }
    if now_unix < 0 || manifest.expires_at <= now_unix as u64 {
        return rejected("threat-manifest-expired");
    }
    // حمولة واحدة معروفة الاسم والمنصة: مانيفست
    // موقّع لمنتج آخر لا يوجّه الجلب لملف آخر.
    let artifacts: Vec<_> = manifest
        .artifacts
        .iter()
        .filter(|a| a.platform == "threat-list" && a.arch == "any")
        .collect();
    if artifacts.len() != 1 || artifacts[0].file_name != "threat-list.txt" {
        return rejected("threat-manifest-artifact-invalid");
    }
    let artifact = artifacts[0];
    if artifact.size == 0 || artifact.size > 4 * 1024 * 1024 {
        return rejected("threat-payload-size-out-of-range");
    }
    // أحادية التسلسل وإصدار القائمة معًا: إعادة
    // مانيفست قديم موقّع لا ترجع بالقائمة، وتكرار
    // الحالي نفسه ببصمته «محدّث» بلا جلب حمولة.
    let installed_list = installed_threat_list(profile_dir);
    if let Some((last_sequence, last_sha)) = installed_threat_state(profile_dir) {
        if manifest.sequence < last_sequence {
            return rejected("threat-manifest-replay-rejected");
        }
        if manifest.sequence == last_sequence {
            if artifact.sha256_hex == last_sha {
                let mut out = threat_outcome(
                    "up-to-date",
                    CapabilityGate::ReadyLocal,
                    "threat-list-up-to-date",
                    "-",
                );
                out.version = Some(manifest.version.to_string());
                out.sequence = Some(manifest.sequence);
                out.list_version = installed_list.map(|l| l.version);
                return out;
            }
            return rejected("threat-manifest-same-sequence-different-payload");
        }
    }
    let payload = match transport.get(&format!("{base}/threat-list.txt"), artifact.size) {
        Ok(bytes) => bytes,
        Err(reason) => return rejected(reason),
    };
    if payload.len() as u64 != artifact.size {
        return rejected("threat-payload-size-mismatch");
    }
    if sha256_hex(&payload) != artifact.sha256_hex {
        return rejected("threat-payload-sha256-mismatch");
    }
    let Ok(payload_text) = std::str::from_utf8(&payload) else {
        return rejected("threat-list-not-utf8");
    };
    let list = match LocalThreatList::parse(payload_text) {
        Ok(list) => list,
        Err(reason) => return rejected(reason),
    };
    if !list.is_fresh(now_unix) {
        return rejected("threat-list-expired");
    }
    // إصدار المانيفست `<list_version>.0` حرفيًا:
    // مانيفست وقائمة من إصدارين مختلفين لا يركّبان.
    if manifest.version.to_string() != format!("{}.0", list.version) {
        return rejected("threat-manifest-list-version-mismatch");
    }
    if let Some(installed) = &installed_list {
        if list.version < installed.version {
            return rejected("threat-list-downgrade-rejected");
        }
        if list.version == installed.version
            && sha256_hex(&payload)
                != installed_threat_state(profile_dir)
                    .map(|(_, sha)| sha)
                    .unwrap_or_default()
        {
            return rejected("threat-list-same-version-different-payload");
        }
    }
    if std::fs::create_dir_all(profile_dir).is_err() {
        return rejected("threat-install-write-failed");
    }
    if write_atomic_bytes(&profile_dir.join("threat-list.txt"), &payload).is_err() {
        return rejected("threat-install-write-failed");
    }
    // حالة التسلسل بعد القائمة: فشلها يبقي قائمة
    // موقّعة طازجة مثبتة ويُعلن، وأحادية إصدار
    // القائمة أعلاه تمنع الرجوع رغم ذلك.
    let state = format!("{}\n{}\n", manifest.sequence, artifact.sha256_hex);
    if write_atomic_bytes(&profile_dir.join("threat-list.version"), state.as_bytes()).is_err() {
        let mut out = rejected("threat-state-write-failed");
        out.version = Some(manifest.version.to_string());
        out.sequence = Some(manifest.sequence);
        out.list_version = Some(list.version);
        return out;
    }
    let mut out = threat_outcome(
        "installed",
        CapabilityGate::ReadyLocal,
        "threat-list-installed-from-signed-source",
        "defect-threat-https-redirect-host-unchecked",
    );
    out.version = Some(manifest.version.to_string());
    out.sequence = Some(manifest.sequence);
    out.list_version = Some(list.version);
    out
}

/// استعلام Enhanced مختصر البيانات: بادئة بصمة
/// 4 بايتات وحدها (مضيف الرابط أو بصمة ملف)، بلا
/// رابط كامل ولا مسار ولا اسم ملف ولا محتوى ولا
/// تقارير موسعة/فحص عميق. البناء محلي؛ إرساله
/// لخدمة نظيرنا لم يقم بعد فيبقى عيبًا صريحًا
/// عند المضيف، ولا يُبنى أصلًا بلا وضع Enhanced
/// وموافقة `EnhancedLookup` معًا.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnhancedThreatQueryKind {
    HostHashPrefix,
    FileHashPrefix,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnhancedThreatQuery {
    pub kind: EnhancedThreatQueryKind,
    pub hash_prefix_hex: String,
}

pub fn enhanced_threat_query(
    settings: &GateSettings,
    subject_url: Option<&str>,
    file_sha256: Option<&str>,
) -> Result<EnhancedThreatQuery, &'static str> {
    if settings.safe_browsing_mode != SafeBrowsingMode::Enhanced {
        return Err("threat-enhanced-not-selected");
    }
    if !settings.threat_cloud_consent.allows_enhanced_lookup() {
        return Err("threat-cloud-consent-required");
    }
    if let Some(hash) = file_sha256 {
        if !is_sha256_hex(hash) {
            return Err("threat-file-hash-invalid");
        }
        return Ok(EnhancedThreatQuery {
            kind: EnhancedThreatQueryKind::FileHashPrefix,
            hash_prefix_hex: hash[..8].to_string(),
        });
    }
    let host = subject_url
        .and_then(host_of_url)
        .ok_or("threat-subject-host-invalid")?;
    Ok(EnhancedThreatQuery {
        kind: EnhancedThreatQueryKind::HostHashPrefix,
        hash_prefix_hex: sha256_hex(host.as_bytes())[..8].to_string(),
    })
}

#[cfg(test)]
mod drm_threat_tests {
    use super::*;
    use std::collections::HashMap;

    // مفتاح اختبار حتمي فقط (نفس مفتاح اختبارات
    // عميل تحديث نظيرنا)، لا مفتاح إنتاج ولا
    // مفتاح Brave/Google؛ المانيفستات موقّعة به
    // مسبقًا لأن توقيع Ed25519 ليس تبعية مباشرة
    // لهذا الكريت، والتحقق نفسه حقيقي كامل.
    const TEST_PUBKEY_HEX: &str =
        "ea4a6c63e29c520abef5507b132ec5f9954776aebebe7b92421eea691446d22c";
    const GOOD_MANIFEST: &str = "{\"schema\":1,\"product\":\"onyx-rust\",\"channel\":\"threat-list\",\"version\":\"3.0\",\"sequence\":10,\"expires_at\":2000000000,\"artifacts\":[{\"platform\":\"threat-list\",\"arch\":\"any\",\"file_name\":\"threat-list.txt\",\"sha256\":\"29f8224e7282d8147ef807712f36aef5fb93fb45ebb8900be2bb86ac5d2d6aa0\",\"size\":143}]}";
    const GOOD_SIG: &str = "9083346488290a2b1bfff735d7bdfdc71bc5086849dc52f040fc07eabc5a42b5a39283a480cd0def1afc1a74f610b1bc6ba2b6077ed92cd3f17ccf60dfbef400";
    const REPLAY_MANIFEST: &str = "{\"schema\":1,\"product\":\"onyx-rust\",\"channel\":\"threat-list\",\"version\":\"2.0\",\"sequence\":9,\"expires_at\":2000000000,\"artifacts\":[{\"platform\":\"threat-list\",\"arch\":\"any\",\"file_name\":\"threat-list.txt\",\"sha256\":\"db664d2adba6237627d914ecaaa2e088830c35580c6c22101f812e30f443e0a4\",\"size\":125}]}";
    const REPLAY_SIG: &str = "31c23f0799b4bab449897c68712ebea22bc720a60854ed80008a9ae4c7bf55b3eb2a8b9a41990d793581a2d3ce0f4408419bfac5c0e619f8cb8c0312ecacfa07";
    const EXPIRED_MANIFEST: &str = "{\"schema\":1,\"product\":\"onyx-rust\",\"channel\":\"threat-list\",\"version\":\"3.0\",\"sequence\":11,\"expires_at\":1000,\"artifacts\":[{\"platform\":\"threat-list\",\"arch\":\"any\",\"file_name\":\"threat-list.txt\",\"sha256\":\"29f8224e7282d8147ef807712f36aef5fb93fb45ebb8900be2bb86ac5d2d6aa0\",\"size\":143}]}";
    const EXPIRED_SIG: &str = "4291155cfc9efab994d43e3a774e984bab2f1e6ac44df42d2948b3189fb45d9eeb77c8652e1fcd3675aa2ee12611e8682af0984e3b8a5e4bcce273cf2381e600";
    const WRONG_CHANNEL_MANIFEST: &str = "{\"schema\":1,\"product\":\"onyx-rust\",\"channel\":\"other\",\"version\":\"3.0\",\"sequence\":12,\"expires_at\":2000000000,\"artifacts\":[{\"platform\":\"threat-list\",\"arch\":\"any\",\"file_name\":\"threat-list.txt\",\"sha256\":\"29f8224e7282d8147ef807712f36aef5fb93fb45ebb8900be2bb86ac5d2d6aa0\",\"size\":143}]}";
    const WRONG_CHANNEL_SIG: &str = "67fb44dace5331ec57881a3cbeb3b9c2c8c6f83b46f4d87eca458c61a5f28706b877760f7f1ca06e44937eb5ee82ca9bf7b0bd6ce56c5f42adef0223b24e080b";

    fn list3() -> String {
        format!(
            "# onyx-threat-list v1\nversion: 3\nexpires: 2000000000\nsha256:{}\nhost:evil.example\n",
            "a".repeat(64)
        )
    }

    fn test_pubkey() -> [u8; 32] {
        let mut key = [0u8; 32];
        for (i, byte) in key.iter_mut().enumerate() {
            *byte = u8::from_str_radix(&TEST_PUBKEY_HEX[i * 2..i * 2 + 2], 16).unwrap();
        }
        key
    }

    fn config() -> ThreatSourceConfig {
        ThreatSourceConfig {
            base_url: "https://threat.onyx.example/".to_string(),
            channel: "threat-list".to_string(),
            public_key: test_pubkey(),
        }
    }

    #[derive(Default)]
    struct CountingTransport {
        files: HashMap<String, Vec<u8>>,
        calls: Vec<String>,
    }

    impl CountingTransport {
        fn serving(manifest: &str, sig: &str, payload: &[u8]) -> Self {
            let base = "https://threat.onyx.example";
            let mut files = HashMap::new();
            files.insert(
                format!("{base}/manifest.json"),
                manifest.as_bytes().to_vec(),
            );
            files.insert(
                format!("{base}/manifest.json.sig"),
                format!("{sig}\n").into_bytes(),
            );
            files.insert(format!("{base}/threat-list.txt"), payload.to_vec());
            CountingTransport {
                files,
                calls: Vec::new(),
            }
        }
    }

    impl ThreatTransport for CountingTransport {
        fn get(&mut self, url: &str, max_bytes: u64) -> Result<Vec<u8>, &'static str> {
            self.calls.push(url.to_string());
            match self.files.get(url) {
                Some(bytes) if bytes.len() as u64 <= max_bytes => Ok(bytes.clone()),
                Some(_) => Err("threat-fetch-oversize"),
                None => Err("threat-fetch-failed"),
            }
        }
    }

    fn temp_profile(tag: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("onyx-drm-threat-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn consented() -> GateSettings {
        GateSettings {
            threat_cloud_consent: ThreatCloudConsent::ListDownload,
            ..GateSettings::default()
        }
    }

    #[test]
    fn drm_plan_brave_defaults_tor_platform_and_license_gates() {
        let absent = CdmProbe::Absent {
            gate: CapabilityGate::NeedsOwnService,
        };
        let defaults = GateSettings::default();
        // افتراضي الأصل: مطفأ + سؤال، فطلب بلا جلب.
        let out = drm_cdm_plan(
            &defaults,
            false,
            CdmPlatform::WindowsX64,
            WidevineLicenseState::LicensedWithVmp,
            &absent,
        );
        assert_eq!(out.plan, DrmCdmPlan::ShowOptInPrompt);
        assert!(!out.component_update_may_run);
        // «لا تسأل مجددًا» وTor وLinux غير x64: لا طلب.
        let dont_ask = GateSettings {
            ask_widevine_install: false,
            ..defaults
        };
        assert_eq!(
            drm_cdm_plan(
                &dont_ask,
                false,
                CdmPlatform::WindowsX64,
                WidevineLicenseState::LicensedWithVmp,
                &absent
            )
            .plan,
            DrmCdmPlan::BlockedDontAskAgain
        );
        let opted = GateSettings {
            widevine_opted_in: true,
            ..defaults
        };
        assert_eq!(
            drm_cdm_plan(
                &opted,
                true,
                CdmPlatform::WindowsX64,
                WidevineLicenseState::LicensedWithVmp,
                &absent
            )
            .plan,
            DrmCdmPlan::BlockedTorProfile
        );
        assert_eq!(
            drm_cdm_plan(
                &defaults,
                false,
                CdmPlatform::LinuxArm64,
                WidevineLicenseState::LicensedWithoutVmp,
                &absent
            )
            .plan,
            DrmCdmPlan::BlockedUnsupportedPlatform
        );
        // موافقة بلا ترخيص رسمي: لا جلب ولا بديل.
        let out = drm_cdm_plan(
            &opted,
            false,
            CdmPlatform::WindowsX64,
            WidevineLicenseState::NotLicensed,
            &absent,
        );
        assert_eq!(out.plan, DrmCdmPlan::NeedsOfficialLicense);
        assert!(!out.component_update_may_run);
        // Windows بلا VMP لا يكفي، وLinux بلا VMP يكفي.
        assert_eq!(
            drm_cdm_plan(
                &opted,
                false,
                CdmPlatform::WindowsX64,
                WidevineLicenseState::LicensedWithoutVmp,
                &absent
            )
            .plan,
            DrmCdmPlan::NeedsVmpCertification
        );
        let out = drm_cdm_plan(
            &opted,
            false,
            CdmPlatform::LinuxX64,
            WidevineLicenseState::LicensedWithoutVmp,
            &absent,
        );
        assert_eq!(out.plan, DrmCdmPlan::NeedsOfficialCdmInstall);
        assert!(out.component_update_may_run && out.restart_required);
        let out = drm_cdm_plan(
            &opted,
            false,
            CdmPlatform::WindowsX64,
            WidevineLicenseState::LicensedWithVmp,
            &absent,
        );
        assert!(out.component_update_may_run && !out.restart_required);
        // موجود محليًا وحده لا يصنع تشغيلًا مدّعى.
        let present = CdmProbe::PresentUnverified {
            version: "4.10.0.0".to_string(),
            lib_path: PathBuf::from("/profile/WidevineCdm/lib"),
            lib_size: 8192,
            lib_sha256: "b".repeat(64),
            gate: CapabilityGate::PendingHost,
        };
        let out = drm_cdm_plan(
            &opted,
            false,
            CdmPlatform::WindowsX64,
            WidevineLicenseState::LicensedWithVmp,
            &present,
        );
        assert_eq!(out.plan, DrmCdmPlan::PendingHostRegistration);
        assert_eq!(out.defect, CDM_PRESENT_DEFECT);
    }

    #[test]
    fn threat_update_zero_requests_before_consent_or_valid_source() {
        let profile = temp_profile("consent");
        let payload = list3();
        // بلا موافقة: صفر طلبات رغم مصدر سليم.
        let mut transport = CountingTransport::serving(GOOD_MANIFEST, GOOD_SIG, payload.as_bytes());
        let out = update_threat_list(
            &GateSettings::default(),
            Some(&config()),
            Some(&mut transport),
            &profile,
            1_000,
        );
        assert_eq!(out.action, "needs-consent");
        assert!(transport.calls.is_empty());
        // حماية مطفأة بالإعداد: صفر طلبات ولو وافقت.
        let off = GateSettings {
            safe_browsing_mode: SafeBrowsingMode::Off,
            ..consented()
        };
        let out = update_threat_list(&off, Some(&config()), Some(&mut transport), &profile, 1_000);
        assert_eq!(out.reason, "threat-protection-off-by-setting");
        assert!(transport.calls.is_empty());
        // بلا مصدر مضبوط: بوابة خدمة، لا وجهة مخترعة.
        let out = update_threat_list(&consented(), None, Some(&mut transport), &profile, 1_000);
        assert_eq!(out.action, "needs-own-service");
        assert!(transport.calls.is_empty());
        // مضيف ممنوع ومفتاح صفري: رفض قبل أي طلب.
        let mut bad = config();
        bad.base_url = "https://sub.brave.com/".to_string();
        let out = update_threat_list(
            &consented(),
            Some(&bad),
            Some(&mut transport),
            &profile,
            1_000,
        );
        assert_eq!(out.reason, "threat-source-endpoint-invalid");
        let mut bad = config();
        bad.public_key = [0u8; 32];
        let out = update_threat_list(
            &consented(),
            Some(&bad),
            Some(&mut transport),
            &profile,
            1_000,
        );
        assert_eq!(out.reason, "threat-source-key-not-configured");
        assert!(transport.calls.is_empty());
        let _ = std::fs::remove_dir_all(&profile);
    }

    #[test]
    fn threat_update_installs_signed_and_rejects_replay_tamper_expiry_channel() {
        let profile = temp_profile("install");
        let payload = list3();
        let mut transport = CountingTransport::serving(GOOD_MANIFEST, GOOD_SIG, payload.as_bytes());
        let out = update_threat_list(
            &consented(),
            Some(&config()),
            Some(&mut transport),
            &profile,
            1_000,
        );
        assert_eq!(out.action, "installed", "{out:?}");
        assert_eq!(out.sequence, Some(10));
        assert_eq!(out.list_version, Some(3));
        assert_eq!(
            std::fs::read_to_string(profile.join("threat-list.txt")).unwrap(),
            payload
        );
        // تكرار الحالي: محدّث بلا جلب حمولة.
        transport.calls.clear();
        let out = update_threat_list(
            &consented(),
            Some(&config()),
            Some(&mut transport),
            &profile,
            1_000,
        );
        assert_eq!(out.action, "up-to-date");
        assert_eq!(transport.calls.len(), 2);
        // إعادة مانيفست أقدم موقّع: رفض والقائمة كما هي.
        let list2 = format!(
            "# onyx-threat-list v1\nversion: 2\nexpires: 2000000000\nsha256:{}\n",
            "a".repeat(64)
        );
        let mut replay = CountingTransport::serving(REPLAY_MANIFEST, REPLAY_SIG, list2.as_bytes());
        let out = update_threat_list(
            &consented(),
            Some(&config()),
            Some(&mut replay),
            &profile,
            1_000,
        );
        assert_eq!(out.reason, "threat-manifest-replay-rejected");
        assert_eq!(
            std::fs::read_to_string(profile.join("threat-list.txt")).unwrap(),
            payload
        );
        // عبث بايت في المانيفست: توقيع فاسد.
        let tampered = GOOD_MANIFEST.replacen("\"sequence\":10", "\"sequence\":19", 1);
        let mut bad = CountingTransport::serving(&tampered, GOOD_SIG, payload.as_bytes());
        let out = update_threat_list(
            &consented(),
            Some(&config()),
            Some(&mut bad),
            &profile,
            1_000,
        );
        assert_eq!(out.reason, "threat-manifest-bad-signature");
        // منتهٍ وقناة غلط: رفض رغم صحة التوقيع.
        let mut expired =
            CountingTransport::serving(EXPIRED_MANIFEST, EXPIRED_SIG, payload.as_bytes());
        let out = update_threat_list(
            &consented(),
            Some(&config()),
            Some(&mut expired),
            &profile,
            1_000,
        );
        assert_eq!(out.reason, "threat-manifest-expired");
        let mut wrong = CountingTransport::serving(
            WRONG_CHANNEL_MANIFEST,
            WRONG_CHANNEL_SIG,
            payload.as_bytes(),
        );
        let out = update_threat_list(
            &consented(),
            Some(&config()),
            Some(&mut wrong),
            &profile,
            1_000,
        );
        assert_eq!(out.reason, "threat-manifest-channel-mismatch");
        let _ = std::fs::remove_dir_all(&profile);

        // حمولة معبوثة بنفس الحجم في بروفايل جديد: بصمة.
        let profile = temp_profile("payload");
        let evil = payload.replacen("evil.example", "evil.examplf", 1);
        assert_eq!(evil.len(), payload.len());
        let mut transport = CountingTransport::serving(GOOD_MANIFEST, GOOD_SIG, evil.as_bytes());
        let out = update_threat_list(
            &consented(),
            Some(&config()),
            Some(&mut transport),
            &profile,
            1_000,
        );
        assert_eq!(out.reason, "threat-payload-sha256-mismatch");
        assert!(!profile.join("threat-list.txt").exists());
        let _ = std::fs::remove_dir_all(&profile);
    }

    #[test]
    fn enhanced_query_needs_mode_and_consent_and_minimizes_data() {
        let defaults = GateSettings::default();
        assert_eq!(
            defaults.threat_cloud_consent,
            ThreatCloudConsent::NotGranted
        );
        assert!(!defaults.safe_browsing_extended_reporting);
        assert!(!defaults.safe_browsing_deep_scanning);
        // حتى بروفايل يطلب تقارير موسعة لا يفعّلها.
        let parsed = GateSettings::parse_profile(
            "onyx.gates.safe_browsing=enhanced\n\
             onyx.gates.threat_cloud_consent=enhanced\n\
             onyx.gates.safe_browsing_extended_reporting=true\n",
        );
        assert!(parsed.safe_browsing_extended_reporting);
        assert!(!parsed.extended_reporting_effective());
        assert_eq!(
            enhanced_threat_query(&defaults, Some("https://evil.example/path?q=1"), None),
            Err("threat-enhanced-not-selected")
        );
        let list_only = GateSettings {
            safe_browsing_mode: SafeBrowsingMode::Enhanced,
            threat_cloud_consent: ThreatCloudConsent::ListDownload,
            ..defaults
        };
        assert_eq!(
            enhanced_threat_query(&list_only, Some("https://evil.example/path"), None),
            Err("threat-cloud-consent-required")
        );
        // بادئة 4 بايتات وحدها: لا مضيف ولا مسار فيها.
        let query =
            enhanced_threat_query(&parsed, Some("https://evil.example/path?q=secret"), None)
                .unwrap();
        assert_eq!(query.kind, EnhancedThreatQueryKind::HostHashPrefix);
        assert_eq!(query.hash_prefix_hex.len(), 8);
        assert!(!query.hash_prefix_hex.contains("evil"));
        let hash = "c".repeat(64);
        let query = enhanced_threat_query(&parsed, None, Some(&hash)).unwrap();
        assert_eq!(query.hash_prefix_hex, "cccccccc");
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
    // إصدار صارم `رقم.رقم` كاملًا داخل الترويسة:
    // `...`/`1..`/مقطوع عند حد 1024 لا يمر (TEAM12).
    let version_bytes = head.get(header_at + 5..header_at + 8)?;
    if !(version_bytes[0].is_ascii_digit()
        && version_bytes[1] == b'.'
        && version_bytes[2].is_ascii_digit())
    {
        return None;
    }
    let version = std::str::from_utf8(version_bytes).ok()?.to_string();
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
            || payload_path.contains(['\\', ':', '%', '?', '#'])
            || payload_path
                .split('/')
                .any(|p| p == ".." || p == "." || p.is_empty())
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
        // قراءة محدودة/ملف عادي (TEAM12): مرآة فيها
        // ملف عملاق لا تُقرأ كاملة قبل رفض الحجم.
        match read_regular_file_bounded(&real, max_bytes as u64) {
            Some(bytes) => Ok(bytes),
            None => {
                if std::fs::metadata(&real)
                    .map(|m| m.is_file() && m.len() > max_bytes as u64)
                    .unwrap_or(false)
                {
                    Err("update-fetch-oversize")
                } else {
                    Err("update-fetch-unreadable")
                }
            }
        }
    }
}

/// هل الوجهة HTTP على loopback وحده (النقل الشبكي
/// الوحيد المنفذ محليًا الآن)؟ تحقق الوجهة الكامل
/// أولًا فلا وجهة Brave/Google ولا http بعيد.
pub fn is_loopback_http_endpoint(url: &str) -> bool {
    if validate_update_endpoint(url).is_err() {
        return false;
    }
    let Some((scheme, _)) = url.split_once("://") else {
        return false;
    };
    if !scheme.eq_ignore_ascii_case("http") {
        return false;
    }
    // validate يرفض http لغير loopback أصلًا؛ هذا
    // تأكيد ثانٍ صريح على المضيف المحلَّل نصيًا.
    match host_of_url(url) {
        Some(host) => {
            host == "localhost"
                || host == "::1"
                || host
                    .parse::<std::net::Ipv4Addr>()
                    .map(|ip| ip.is_loopback())
                    .unwrap_or(false)
        }
        None => false,
    }
}

/// نقل تحديث شبكي حقيقي بمقبس TCP لكن **loopback
/// وحده** (TEAM12): لمرآة/خدمة محلية على الجهاز
/// نفسه واختبار خط الجلب كاملًا على سلك فعلي.
/// HTTPS لخدمة مقابلنا المنشورة ما زال غائبًا
/// (`update-transport-https-not-implemented`) فلا
/// ادعاء مصدر سحابي. فشل مغلق صارم:
/// - حل الاسم يجب أن يعطي عناوين loopback كلها
///   (لا DNS rebinding لعنوان خارجي)، والاتصال
///   بالعنوان المحلَّل مباشرة.
/// - لا إعادة توجيه (غير 200 رفض)، لا chunked،
///   لا ترميز محتوى، `Content-Length` واحد إلزامي
///   ضمن السقف قبل قراءة الجسم، وترويسات بسقف.
/// - مهلات اتصال/قراءة/كتابة، ومسار بلا ترميز
///   مئوي هارب (`%2e/%2f/%5c/%00`).
#[derive(Debug, Clone, Copy)]
pub struct LoopbackHttpTransport {
    pub connect_timeout: std::time::Duration,
    pub io_timeout: std::time::Duration,
}

impl Default for LoopbackHttpTransport {
    fn default() -> Self {
        LoopbackHttpTransport {
            connect_timeout: std::time::Duration::from_secs(5),
            io_timeout: std::time::Duration::from_secs(10),
        }
    }
}

const UPDATE_HTTP_HEADER_MAX_BYTES: usize = 16 * 1024;

impl UpdateTransport for LoopbackHttpTransport {
    fn fetch(&mut self, url: &str, max_bytes: usize) -> Result<Vec<u8>, &'static str> {
        use std::io::{Read as _, Write as _};
        validate_update_endpoint(url)?;
        let (scheme, rest) = url.split_once("://").ok_or("update-endpoint-invalid")?;
        if scheme.eq_ignore_ascii_case("https") {
            return Err("update-transport-https-not-implemented");
        }
        if !is_loopback_http_endpoint(url) {
            return Err("update-transport-loopback-only");
        }
        let (authority, path) = match rest.split_once('/') {
            Some((authority, tail)) => (authority, format!("/{tail}")),
            None => (rest, "/".to_string()),
        };
        if authority.is_empty()
            || path.contains(['\\', '#'])
            || path.chars().any(|c| c.is_whitespace() || c.is_control())
        {
            return Err("update-endpoint-invalid");
        }
        // ترميز مئوي: صالح الشكل وحده، ولا هروب
        // نقطة/شرطة/صفر يبدّل المسار عند الخادم.
        let path_bytes = path.as_bytes();
        let mut i = 0;
        while i < path_bytes.len() {
            if path_bytes[i] == b'%' {
                let hex = path.get(i + 1..i + 3).ok_or("update-endpoint-invalid")?;
                let value = u8::from_str_radix(hex, 16).map_err(|_| "update-endpoint-invalid")?;
                if matches!(value, 0x00 | b'.' | b'/' | b'\\') {
                    return Err("update-endpoint-invalid");
                }
                i += 3;
            } else {
                i += 1;
            }
        }
        let host = host_of_url(url).ok_or("update-endpoint-invalid")?;
        let port: u16 = {
            // منفذ صريح من authority (IPv6 بأقواس).
            let tail = if let Some(inner) = authority.strip_prefix('[') {
                inner.split_once(']').map(|(_, t)| t).unwrap_or("")
            } else {
                authority
                    .rsplit_once(':')
                    .map(|(_, p)| p)
                    .map(|p| {
                        // لا منفذ إن كان ما بعد النقطتين
                        // جزءًا من مضيف بلا منفذ أصلًا:
                        // host_of_url تحقق من الشكل.
                        if authority.matches(':').count() == 1 {
                            p
                        } else {
                            ""
                        }
                    })
                    .unwrap_or("")
            };
            let tail = tail.strip_prefix(':').unwrap_or(tail);
            if tail.is_empty() {
                80
            } else {
                tail.parse::<u16>().map_err(|_| "update-endpoint-invalid")?
            }
        };
        // حلّ محصور: كل العناوين loopback وإلا رفض،
        // فاسم محلي مُعاد ربطه لخارج الجهاز لا يمر.
        let addrs: Vec<std::net::SocketAddr> = (host.as_str(), port)
            .to_socket_addrs_wrap()
            .ok_or("update-fetch-connect-failed")?;
        if addrs.is_empty() || !addrs.iter().all(|a| a.ip().is_loopback()) {
            return Err("update-transport-loopback-only");
        }
        let mut stream = None;
        for addr in &addrs {
            if let Ok(s) = std::net::TcpStream::connect_timeout(addr, self.connect_timeout) {
                stream = Some(s);
                break;
            }
        }
        let mut stream = stream.ok_or("update-fetch-connect-failed")?;
        stream
            .set_read_timeout(Some(self.io_timeout))
            .map_err(|_| "update-fetch-connect-failed")?;
        stream
            .set_write_timeout(Some(self.io_timeout))
            .map_err(|_| "update-fetch-connect-failed")?;
        let request = format!(
            "GET {path} HTTP/1.1\r\nHost: {authority}\r\n\
             User-Agent: ONYX-RUST-update/1\r\nAccept: */*\r\n\
             Connection: close\r\n\r\n"
        );
        stream
            .write_all(request.as_bytes())
            .map_err(|_| "update-fetch-io-failed")?;
        // ترويسات بسقف، بايتًا حتى نهاية CRLFCRLF.
        let mut raw = Vec::with_capacity(4096);
        let mut byte = [0u8; 1];
        let header_end = loop {
            if raw.len() > UPDATE_HTTP_HEADER_MAX_BYTES {
                return Err("update-fetch-headers-oversize");
            }
            let n = stream
                .read(&mut byte)
                .map_err(|_| "update-fetch-io-failed")?;
            if n == 0 {
                return Err("update-fetch-io-failed");
            }
            raw.push(byte[0]);
            if raw.ends_with(b"\r\n\r\n") {
                break raw.len();
            }
        };
        let header_text =
            std::str::from_utf8(&raw[..header_end]).map_err(|_| "update-fetch-http-invalid")?;
        let mut lines = header_text.lines();
        let status_line = lines.next().ok_or("update-fetch-http-invalid")?;
        let mut status_parts = status_line.split_whitespace();
        let version = status_parts.next().unwrap_or("");
        let status: u32 = status_parts
            .next()
            .and_then(|s| s.parse().ok())
            .ok_or("update-fetch-http-invalid")?;
        if version != "HTTP/1.1" && version != "HTTP/1.0" {
            return Err("update-fetch-http-invalid");
        }
        if status != 200 {
            // تحويل أو خطأ: لا اتباع، لا جسم يُقرأ.
            return Err("update-fetch-http-status");
        }
        let mut content_length: Option<usize> = None;
        for line in lines {
            if line.is_empty() {
                continue;
            }
            let (name, value) = line.split_once(':').ok_or("update-fetch-http-invalid")?;
            let name = name.trim().to_ascii_lowercase();
            let value = value.trim();
            match name.as_str() {
                "content-length" => {
                    let parsed: usize = value.parse().map_err(|_| "update-fetch-http-invalid")?;
                    if content_length.is_some_and(|prev| prev != parsed) {
                        return Err("update-fetch-http-invalid");
                    }
                    content_length = Some(parsed);
                }
                "transfer-encoding" => return Err("update-fetch-chunked-unsupported"),
                "content-encoding" if !value.eq_ignore_ascii_case("identity") => {
                    return Err("update-fetch-encoding-unsupported")
                }
                "location" => return Err("update-fetch-redirect-rejected"),
                _ => {}
            }
        }
        let content_length = content_length.ok_or("update-fetch-http-invalid")?;
        if content_length > max_bytes {
            return Err("update-fetch-oversize");
        }
        let mut body = vec![0u8; content_length];
        stream
            .read_exact(&mut body)
            .map_err(|_| "update-fetch-io-failed")?;
        // بايتات زائدة بعد الجسم المعلن: رد ملتبس يرفض.
        let mut extra = [0u8; 1];
        match stream.read(&mut extra) {
            Ok(0) => Ok(body),
            Ok(_) => Err("update-fetch-http-invalid"),
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => Ok(body),
            Err(_) => Err("update-fetch-io-failed"),
        }
    }
}

/// غلاف صغير لحل الأسماء حتى يبقى خطأ الحل سببًا
/// ثابتًا واحدًا عند المنادي.
trait ToSocketAddrsWrap {
    fn to_socket_addrs_wrap(&self) -> Option<Vec<std::net::SocketAddr>>;
}

impl ToSocketAddrsWrap for (&str, u16) {
    fn to_socket_addrs_wrap(&self) -> Option<Vec<std::net::SocketAddr>> {
        use std::net::ToSocketAddrs as _;
        self.to_socket_addrs().ok().map(|it| it.collect())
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
    let bytes = read_regular_file_bounded(&profile_dir.join(kind.sidecar_name()), 4096)?;
    let text = String::from_utf8(bytes).ok()?;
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
    // مجلد مكوّن مزروع كرابط لخارج البروفايل لا
    // تُكتب الحمولة عبره (TEAM12).
    let (Ok(dir_real), Ok(profile_real)) = (
        std::fs::canonicalize(&dir),
        std::fs::canonicalize(profile_dir),
    ) else {
        return Err("update-install-write-failed");
    };
    if !dir_real.starts_with(&profile_real) {
        return Err("update-install-path-escape");
    }
    let dir = dir_real;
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
    // حمولة شقيقة المانيفست: مسار الوجهة يجب أن
    // يحمل ملف مانيفست فعلًا؛ وجهة جذر بلا مسار
    // (`https://host`) لا تخترع `https:/payload`.
    let payload_url = {
        let Some((scheme, rest)) = endpoint.split_once("://") else {
            return rejected("update-endpoint-invalid");
        };
        let Some((authority, path)) = rest.split_once('/') else {
            return rejected("update-endpoint-invalid");
        };
        if authority.is_empty() || path.is_empty() || path.ends_with('/') {
            return rejected("update-endpoint-invalid");
        }
        match path.rfind('/') {
            Some(at) => format!(
                "{scheme}://{authority}/{}/{}",
                &path[..at],
                manifest.payload_path
            ),
            None => format!("{scheme}://{authority}/{}", manifest.payload_path),
        }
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

#[cfg(test)]
mod team12_tests {
    use super::*;
    use std::io::{Read as _, Write as _};

    fn temp_dir(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("onyx-team12-gates-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn http_response(status: &str, headers: &[(&str, String)], body: &[u8]) -> Vec<u8> {
        let mut out = format!("HTTP/1.1 {status}\r\n").into_bytes();
        for (name, value) in headers {
            out.extend_from_slice(format!("{name}: {value}\r\n").as_bytes());
        }
        out.extend_from_slice(b"Connection: close\r\n\r\n");
        out.extend_from_slice(body);
        out
    }

    fn http_ok(body: &[u8]) -> Vec<u8> {
        http_response(
            "200 OK",
            &[("Content-Length", body.len().to_string())],
            body,
        )
    }

    /// خادم loopback حقيقي بعدد اتصالات معلوم:
    /// يرد بمسار الطلب ويسجل المسارات المطلوبة.
    fn loopback_server(
        routes: Vec<(&'static str, Vec<u8>)>,
        connections: usize,
    ) -> (u16, std::thread::JoinHandle<Vec<String>>) {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let handle = std::thread::spawn(move || {
            let mut paths = Vec::new();
            for _ in 0..connections {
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
                let path = text
                    .lines()
                    .next()
                    .and_then(|line| line.split_whitespace().nth(1))
                    .unwrap_or("")
                    .to_string();
                paths.push(path.clone());
                let response = routes
                    .iter()
                    .find(|(route, _)| *route == path)
                    .map(|(_, response)| response.clone())
                    .unwrap_or_else(|| {
                        http_response("404 Not Found", &[("Content-Length", "0".into())], b"")
                    });
                stream.write_all(&response).unwrap();
            }
            paths
        });
        (port, handle)
    }

    #[test]
    fn loopback_http_installs_verified_blocklist_over_real_socket() {
        let profile = temp_dir("loopback-profile");
        let payload = format!("{}\n", "a".repeat(32));
        let manifest = serde_json::json!({
            "kind": "extension-blocklist",
            "version": "1.0.0",
            "issued_unix": 1_000,
            "expires_unix": 9_999_999,
            "payload_path": "blocklist.txt",
            "payload_sha256": sha256_hex(payload.as_bytes()),
            "payload_size": payload.len(),
        })
        .to_string();
        let (port, server) = loopback_server(
            vec![
                ("/extension-blocklist.json", http_ok(manifest.as_bytes())),
                ("/blocklist.txt", http_ok(payload.as_bytes())),
            ],
            2,
        );
        let endpoint = format!("http://127.0.0.1:{port}/extension-blocklist.json");
        let mut transport = LoopbackHttpTransport::default();
        let out = fetch_and_install_update(
            UpdateKind::ExtensionBlocklist,
            Some(&endpoint),
            Some(&mut transport),
            &profile,
            2_000,
        );
        assert!(matches!(out, UpdateOutcome::Installed { .. }), "{out:?}");
        assert_eq!(
            std::fs::read_to_string(profile.join("extension-blocklist.txt")).unwrap(),
            payload
        );
        assert_eq!(
            server.join().unwrap(),
            vec!["/extension-blocklist.json", "/blocklist.txt"]
        );
        let _ = std::fs::remove_dir_all(&profile);
    }

    #[test]
    fn loopback_http_fails_closed_on_redirect_chunked_oversize_https() {
        let (port, server) = loopback_server(
            vec![
                (
                    "/redirect.json",
                    http_response(
                        "302 Found",
                        &[
                            ("Location", "https://brave.com/x".to_string()),
                            ("Content-Length", "0".to_string()),
                        ],
                        b"",
                    ),
                ),
                (
                    "/chunked.json",
                    http_response(
                        "200 OK",
                        &[("Transfer-Encoding", "chunked".to_string())],
                        b"0\r\n\r\n",
                    ),
                ),
                (
                    "/oversize.json",
                    http_response("200 OK", &[("Content-Length", "999999".to_string())], b""),
                ),
            ],
            3,
        );
        let mut transport = LoopbackHttpTransport::default();
        for (path, want) in [
            ("redirect.json", "update-fetch-http-status"),
            ("chunked.json", "update-fetch-chunked-unsupported"),
            ("oversize.json", "update-fetch-oversize"),
        ] {
            let url = format!("http://127.0.0.1:{port}/{path}");
            assert_eq!(transport.fetch(&url, 1024), Err(want), "{path}");
        }
        server.join().unwrap();
        // بلا مقبس أصلًا: HTTPS غير منفذ، http بعيد
        // ووجهة Brave ومسار هارب مرفوضة قبل الاتصال.
        assert_eq!(
            transport.fetch("https://updates.onyx.example/m.json", 1024),
            Err("update-transport-https-not-implemented")
        );
        assert_eq!(
            transport.fetch("http://example.com/m.json", 1024),
            Err("update-endpoint-not-secure")
        );
        assert_eq!(
            transport.fetch("https://brave.com/m.json", 1024),
            Err("update-endpoint-forbidden-destination")
        );
        assert_eq!(
            transport.fetch(&format!("http://127.0.0.1:{port}/%2e%2e/m.json"), 1024),
            Err("update-endpoint-invalid")
        );
        assert!(is_loopback_http_endpoint(&format!(
            "http://localhost:{port}/m.json"
        )));
        assert!(!is_loopback_http_endpoint(
            "https://updates.onyx.example/m.json"
        ));
    }

    #[test]
    fn threat_head_without_full_hash_never_allows_or_clears() {
        let content = b"full file content for allowlist";
        let list = LocalThreatList::parse(&format!(
            "version: 1\nexpires: 9999999\nallow-sha256:{}\n",
            sha256_hex(content)
        ))
        .unwrap();
        // رأس وحده: لا سماح بقائمة طازجة ولا لا-إشارة.
        let verdict = assess_local_threat_head(
            "https://files.example/doc.txt",
            "doc.txt",
            Some(&content[..8]),
            None,
            Some(&list),
            1_000,
        );
        assert_eq!(verdict.action, LocalThreatAction::UnknownNeverSafe);
        assert!(verdict
            .reasons
            .contains(&ThreatReason::ContentTooLargeToHash));
        assert_eq!(verdict.sha256, None);
        // بصمة كاملة صالحة من تدفق: السماح يعمل.
        let verdict = assess_local_threat_head(
            "https://files.example/doc.txt",
            "doc.txt",
            Some(&content[..8]),
            Some(&sha256_hex(content)),
            Some(&list),
            1_000,
        );
        assert_eq!(verdict.action, LocalThreatAction::Allowlisted);
        // بصمة مدّعاة فاسدة الشكل: مجهول لا مطابقة.
        let verdict = assess_local_threat_head(
            "https://files.example/doc.txt",
            "doc.txt",
            Some(&content[..8]),
            Some("not-a-hash"),
            Some(&list),
            1_000,
        );
        assert_eq!(verdict.action, LocalThreatAction::UnknownNeverSafe);
        // تمويه تنفيذي بالرأس وحده: حجب رغم النقص.
        let verdict = assess_local_threat_head(
            "https://files.example/invoice.pdf",
            "invoice.pdf",
            Some(b"MZ executable head"),
            None,
            Some(&list),
            1_000,
        );
        assert_eq!(verdict.action, LocalThreatAction::Block);
    }

    #[test]
    fn bounded_read_and_streamed_hash_reject_oversize() {
        let dir = temp_dir("bounded");
        let file = dir.join("data.bin");
        std::fs::write(&file, vec![7u8; 4096]).unwrap();
        assert_eq!(
            read_regular_file_bounded(&file, 4096).map(|b| b.len()),
            Some(4096)
        );
        assert_eq!(read_regular_file_bounded(&file, 4095), None);
        assert_eq!(read_regular_file_bounded(&dir, 4096), None);
        let data = vec![9u8; 10_000];
        let mut cursor = std::io::Cursor::new(data.clone());
        let streamed = hash_reader_bounded(&mut cursor, 10_000, 16).unwrap();
        assert_eq!(streamed.sha256, sha256_hex(&data));
        assert_eq!(streamed.size, 10_000);
        assert_eq!(streamed.head, vec![9u8; 16]);
        let mut cursor = std::io::Cursor::new(data);
        assert_eq!(hash_reader_bounded(&mut cursor, 9_999, 16), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn pdf_version_and_manifest_payload_path_are_strict() {
        for (header, ok) in [
            ("%PDF-1.7", true),
            ("%PDF-...", false),
            ("%PDF-1..", false),
            ("%PDF-x.y", false),
        ] {
            let mut bytes = format!("{header}\n").into_bytes();
            bytes.resize(64, b' ');
            bytes.extend_from_slice(b"%%EOF");
            assert_eq!(inspect_pdf(&bytes).is_some(), ok, "{header}");
        }
        for payload_path in [
            "%2e%2e/escape.bin",
            "C:/escape.bin",
            "./x.bin",
            "x.bin?y",
            "a//b",
        ] {
            let manifest = serde_json::json!({
                "kind": "component", "version": "1.0.0",
                "issued_unix": 1_000, "expires_unix": 9_999_999,
                "payload_path": payload_path,
                "payload_sha256": "a".repeat(64), "payload_size": 10,
                "component_name": "dict",
            });
            assert_eq!(
                UpdateManifest::parse(&manifest.to_string(), UpdateKind::Component),
                Err("update-manifest-payload-path-invalid"),
                "{payload_path}"
            );
        }
    }

    #[test]
    fn cdm_manifest_name_strict_and_oversize_rejected() {
        let profile = temp_dir("cdm-strict");
        let dir = profile.join("WidevineCdm").join("1.0.0");
        let lib_dir = dir.join("_platform_specific").join("linux_x64");
        std::fs::create_dir_all(&lib_dir).unwrap();
        let mut lib = vec![0u8; 8192];
        lib[..4].copy_from_slice(&[0x7f, b'E', b'L', b'F']);
        std::fs::write(lib_dir.join("libwidevinecdm.so"), &lib).unwrap();
        std::fs::write(
            dir.join("manifest.json"),
            "{\"name\":\"NotWidevineEvil\",\"version\":\"1.0.0\"}",
        )
        .unwrap();
        match probe_cdm(&profile, CdmPlatform::LinuxX64) {
            CdmProbe::Invalid { reason, .. } => {
                assert_eq!(reason, "cdm-manifest-name-mismatch")
            }
            other => panic!("expected invalid name, got {other:?}"),
        }
        std::fs::write(dir.join("manifest.json"), vec![b'x'; 70 * 1024]).unwrap();
        match probe_cdm(&profile, CdmPlatform::LinuxX64) {
            CdmProbe::Invalid { reason, .. } => {
                assert_eq!(reason, "cdm-manifest-missing-or-oversize")
            }
            other => panic!("expected oversize manifest, got {other:?}"),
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
    /// موافقة بيانات مصدر التهديد (TEAM12): لا
    /// موافقة افتراضيًا فلا طلب شبكي قبل صريحها.
    pub threat_cloud_consent: ThreatCloudConsent,
    /// تقارير Safe Browsing الموسعة/Scout: مطفأة
    /// افتراضيًا كما الأصل، وفعلها الفعلي مطفأ
    /// دائمًا عندنا (الأصل يمنع خيار تفعيلها).
    pub safe_browsing_extended_reporting: bool,
    /// الفحص العميق للتنزيلات: مطفأ افتراضيًا كما
    /// الأصل، ولا محتوى ملف يُرسل عندنا بأي حال.
    pub safe_browsing_deep_scanning: bool,
    pub wallet_provider_enabled: bool,
    pub wallet_default_provider: WalletDefaultProvider,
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
            threat_cloud_consent: ThreatCloudConsent::NotGranted,
            safe_browsing_extended_reporting: false,
            safe_browsing_deep_scanning: false,
            wallet_provider_enabled: true,
            wallet_default_provider: WalletDefaultProvider::OnyxWallet,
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
                    ("onyx.gates.threat_cloud_consent", "none") => {
                        settings.threat_cloud_consent = ThreatCloudConsent::NotGranted
                    }
                    ("onyx.gates.threat_cloud_consent", "list") => {
                        settings.threat_cloud_consent = ThreatCloudConsent::ListDownload
                    }
                    ("onyx.gates.threat_cloud_consent", "enhanced") => {
                        settings.threat_cloud_consent = ThreatCloudConsent::EnhancedLookup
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
                "onyx.gates.safe_browsing_extended_reporting" => {
                    settings.safe_browsing_extended_reporting = parsed
                }
                "onyx.gates.safe_browsing_deep_scanning" => {
                    settings.safe_browsing_deep_scanning = parsed
                }
                "onyx.gates.wallet_provider" => settings.wallet_provider_enabled = parsed,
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

    /// التقارير الموسعة فعليًا: مطفأة دائمًا كما
    /// الأصل (خيار تفعيلها ممنوع وتقاريرها محجوبة)،
    /// فحتى قيمة بروفايل `true` لا ترسل شيئًا.
    pub fn extended_reporting_effective(&self) -> bool {
        false
    }

    /// تحديث قائمة التهديد محترمًا للإعدادات
    /// والموافقة: بلا موافقة/مصدر لا طلب شبكي.
    pub fn update_threat_list(
        &self,
        config: Option<&ThreatSourceConfig>,
        transport: Option<&mut dyn ThreatTransport>,
        profile_dir: &Path,
        now_unix: i64,
    ) -> ThreatUpdateOutcome {
        update_threat_list(self, config, transport, profile_dir, now_unix)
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
        if self.pdf_open_behavior == PdfOpenBehavior::Download {
            return PdfRasterOutcome::Rejected {
                reason: "pdf-download-by-setting",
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
        assert!(defaults.wallet_provider_enabled);
        assert!(defaults.component_updates_enabled && defaults.psst_enabled);

        let parsed = GateSettings::parse_profile(
            "brave.widevine_opted_in=true\n\
             onyx.gates.wallet_provider=false\n\
             onyx.gates.pdf_open_behavior=banana\n\
             onyx.gates.safe_browsing=enhanced\n\
             onyx.gates.wallet_default_provider=extension\n\
             unknown.key=false\n",
        );
        assert!(parsed.widevine_opted_in);
        assert!(!parsed.wallet_provider_enabled);
        // قيمة فاسدة تبقى على افتراضي الأصل (فتح) لا تنقلب صامتًا.
        assert_eq!(parsed.pdf_open_behavior, PdfOpenBehavior::OpenInBrowser);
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
            pdf_open_behavior: PdfOpenBehavior::Download,
            component_updates_enabled: false,
            ..GateSettings::default()
        };
        match off.rasterize_pdf(b"junk", 0, 72, Path::new("/tmp")) {
            PdfRasterOutcome::Rejected { reason, gate } => {
                assert_eq!(reason, "pdf-download-by-setting");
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
