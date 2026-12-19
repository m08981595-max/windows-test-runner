//! عميل تحديث ONYX RUST من GitHub Releases عبر HTTPS، قابل لنقل
//! الاستضافة (SPEC-AR.md بند 35-أ وبند 36). إعادة بناء من عندنا
//! لنظيرنا الخاص، ليست ترجمة حرفية ولا تستعمل endpoints أو
//! مفاتيح Brave. GitHub Releases بداية التوزيع فقط: عنوان
//! الأساس إعداد، وأي مضيف HTTPS يقدّم نفس التخطيط يصلح بديلًا
//! بلا تغيير كود. لا نشر فعلي هنا ولا أسرار: المفتاح العام
//! المثبّت يمرّره المتصل، ومفتاح التوقيع الخاص لا يدخل الكود.
//!
//! تخطيط المضيف (GitHub: `.../releases/latest/download/`):
//! - `manifest.json`: مانيفست JSON كما هو موقّع بايتًا ببايت.
//! - `manifest.json.sig`: توقيع Ed25519 منفصل، hex (128 حرفًا)،
//!   على بايتات `manifest.json` نفسها بلا أي إعادة تسلسل.
//! - ملف الحزمة باسم نسبي داخل نفس الأساس (لا URL مطلق في
//!   المانيفست، فلا يستطيع مانيفست مسرّب توجيه التنزيل لمضيف
//!   آخر؛ إعادة توجيه HTTPS من المضيف نفسه — كتحويل GitHub
//!   لأصوله — يتبعها النقل مع بقاء https_only).
//!
//! فشل مغلق في كل خطوة: توقيع/بصمة/حجم/إصدار/تسلسل/انتهاء/
//! قناة/منصة أيٌّ منها خطأ = رفض كامل، والنسخة الشغالة
//! ومؤشرها لا يُمسّان، ولا يُكتب مؤشر جديد إلا بعد تحقق
//! الحزمة كاملة وكتابتها ذريًا. rollback محلي فقط لنسخة سبق
//! التحقق منها وتثبيتها عندنا، أبدًا تنزيل إصدار أقدم من
//! الشبكة (منع هجوم الرجوع بإعادة مانيفست قديم موقّع).

use std::collections::HashMap;
use std::fmt;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Duration;

use ed25519_dalek::{Signature, VerifyingKey};
use serde_json::Value;
use sha2::{Digest, Sha256};

/// حد حجم المانيفست: أكبر من ذلك رفض قبل التوقيع والتحليل.
pub const MAX_MANIFEST_BYTES: u64 = 256 * 1024;
/// حد حجم ملف التوقيع المنفصل (hex + سطر جديد).
pub const MAX_SIGNATURE_BYTES: u64 = 1024;
/// اسم المانيفست داخل أساس الاستضافة.
pub const MANIFEST_NAME: &str = "manifest.json";
/// اسم التوقيع المنفصل داخل أساس الاستضافة.
pub const SIGNATURE_NAME: &str = "manifest.json.sig";
/// هوية المنتج الوحيدة المقبولة في المانيفست (هويتنا لا Brave).
pub const PRODUCT: &str = "onyx-rust";
/// نسخة مخطط المانيفست الوحيدة المقبولة حاليًا.
pub const MANIFEST_SCHEMA: u64 = 1;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReleaseError {
    /// عنوان أساس غير صالح أو غير HTTPS.
    InvalidBaseUrl(String),
    /// فشل نقل (شبكة/حالة HTTP/تجاوز حد الحجم).
    Transport(String),
    /// توقيع المانيفست مفقود الصيغة أو لا يطابق المفتاح المثبّت.
    BadSignature,
    /// مانيفست غير قابل للتحليل أو حقول ناقصة/زائدة القيم.
    BadManifest(String),
    /// المانيفست لمنتج أو قناة أو مخطط غير المطلوب.
    WrongTarget(String),
    /// إصدار المانيفست ليس أحدث من الشغال (لا رجوع من الشبكة).
    NotNewer { offered: String, current: String },
    /// تسلسل مانيفست لا يتقدم عن آخر تسلسل مقبول (إعادة تشغيل).
    Replay { sequence: u64, last_seen: u64 },
    /// المانيفست منتهي الصلاحية عند وقت الفحص.
    Expired { expires_at: u64, now: u64 },
    /// لا حزمة للمنصة/المعمارية المطلوبة في المانيفست.
    NoArtifact { platform: String, arch: String },
    /// حجم الحزمة المنزّلة لا يطابق المانيفست.
    SizeMismatch { expected: u64, actual: u64 },
    /// بصمة SHA-256 للحزمة لا تطابق المانيفست.
    HashMismatch,
    /// اسم ملف حزمة غير آمن (مسار/عبور/مطلق).
    UnsafeArtifactName(String),
    /// لا نسخة سابقة محلية للرجوع لها.
    NoRollbackTarget,
    /// النسخة السابقة المحلية تالفة البصمة: رفض بلا مساس بالحالية.
    RollbackCorrupt,
    /// خطأ قراءة/كتابة محلي.
    Io(String),
}

impl fmt::Display for ReleaseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}
impl std::error::Error for ReleaseError {}

type Result<T> = std::result::Result<T, ReleaseError>;

/// نقل HTTPS قابل للحقن للاختبار. التنفيذ الحقيقي
/// [`HttpsTransport`]؛ الاختبارات تحقن نقلًا ذاكريًا فلا شبكة
/// ولا نشر في الاختبارات.
pub trait Transport {
    /// يجلب `url` كاملًا بحد `max_bytes`؛ تجاوز الحد خطأ لا قصّ.
    fn get(&self, url: &str, max_bytes: u64) -> Result<Vec<u8>>;
}

/// نقل HTTPS حقيقي (ureq + rustls بجذور webpki): https_only
/// يشمل إعادة التوجيه فلا نزول لـHTTP، ومهلة شاملة، وحد حجم.
pub struct HttpsTransport {
    agent: ureq::Agent,
}

impl HttpsTransport {
    pub fn new(timeout: Duration) -> Self {
        // مزوّد ring مرة واحدة؛ إن سبق تثبيت مزوّد فلا خطأ.
        // ring مختار لخفته وبنائه offline؛ تحذير الإهمال سببه
        // غياب خوارزميات ما بعد الكم، مقبول هنا وموثق.
        #[allow(deprecated)]
        let _ = rustls::crypto::ring::default_provider().install_default();
        let config = ureq::Agent::config_builder()
            .https_only(true)
            .max_redirects(5)
            .timeout_global(Some(timeout))
            .build();
        Self {
            agent: ureq::Agent::new_with_config(config),
        }
    }
}

impl Transport for HttpsTransport {
    fn get(&self, url: &str, max_bytes: u64) -> Result<Vec<u8>> {
        validate_https_url(url)?;
        let mut response = self
            .agent
            .get(url)
            .call()
            .map_err(|e| ReleaseError::Transport(e.to_string()))?;
        if response.status().as_u16() != 200 {
            return Err(ReleaseError::Transport(format!(
                "HTTP {} for {url}",
                response.status().as_u16()
            )));
        }
        response
            .body_mut()
            .with_config()
            .limit(max_bytes)
            .read_to_vec()
            .map_err(|e| ReleaseError::Transport(e.to_string()))
    }
}

/// إعداد عميل التحديث. `base_url` هو قابلية نقل الاستضافة:
/// GitHub Releases بدايةً، وأي مضيف HTTPS بنفس التخطيط بعدها.
#[derive(Debug, Clone)]
pub struct ReleaseConfig {
    /// أساس HTTPS بلا استعلام/جزء/بيانات اعتماد، ينتهي بـ`/`
    /// أو لا (يُطبَّع). مثال GitHub من [`github_releases_base`].
    pub base_url: String,
    /// قناة الإصدار المطلوبة حرفيًا في المانيفست (stable...).
    pub channel: String,
    /// منصة الحزمة المطلوبة (windows/linux...).
    pub platform: String,
    /// معمارية الحزمة المطلوبة (x86_64/aarch64...).
    pub arch: String,
    /// المفتاح العام Ed25519 المثبّت للتحقق من المانيفست.
    /// عام لا سرّي؛ الخاص لا يوجد في الكود ولا المستودع.
    pub public_key: [u8; 32],
    /// حد حجم الحزمة المقبول قبل التنزيل.
    pub max_artifact_bytes: u64,
}

/// أساس GitHub Releases لأحدث إصدار: ملفات الأصول تُقدَّم من
/// `releases/latest/download/<name>`. owner/repo مقيدان بحروف
/// آمنة فلا حقن مسار في العنوان.
pub fn github_releases_base(owner: &str, repo: &str) -> Result<String> {
    for part in [owner, repo] {
        if part.is_empty()
            || !part
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
            || part.starts_with('.')
        {
            return Err(ReleaseError::InvalidBaseUrl(format!(
                "bad github owner/repo part: {part:?}"
            )));
        }
    }
    Ok(format!(
        "https://github.com/{owner}/{repo}/releases/latest/download/"
    ))
}

/// يتحقق أن العنوان HTTPS نظيف: لا بيانات اعتماد ولا استعلام
/// ولا جزء ولا مسافات/تحكم، ومضيف غير فارغ.
pub fn validate_https_url(url: &str) -> Result<()> {
    let rest = url
        .strip_prefix("https://")
        .ok_or_else(|| ReleaseError::InvalidBaseUrl(format!("not https: {url:?}")))?;
    if rest.is_empty()
        || url.chars().any(|c| c.is_control() || c == ' ')
        || rest.contains('@')
        || rest.contains('?')
        || rest.contains('#')
        || rest.contains('\\')
    {
        return Err(ReleaseError::InvalidBaseUrl(format!(
            "unclean https url: {url:?}"
        )));
    }
    let host = rest.split('/').next().unwrap_or("");
    if host.is_empty() || host.starts_with('.') || host.contains("..") {
        return Err(ReleaseError::InvalidBaseUrl(format!("bad host: {url:?}")));
    }
    Ok(())
}

fn join_url(base: &str, name: &str) -> Result<String> {
    validate_https_url(base)?;
    let url = format!("{}/{name}", base.trim_end_matches('/'));
    validate_https_url(&url)?;
    Ok(url)
}

/// إصدار رقمي منقط (1.2.3): مقارنة عددية، ورفض أي صيغة أخرى
/// (لا لواحق قبل-إصدار في قناة التحديث هذه).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version(pub Vec<u64>);

impl Version {
    pub fn parse(text: &str) -> Result<Self> {
        if text.is_empty() || text.len() > 64 {
            return Err(ReleaseError::BadManifest(format!("bad version: {text:?}")));
        }
        let mut parts = Vec::new();
        for part in text.split('.') {
            if part.is_empty()
                || part.len() > 10
                || !part.bytes().all(|b| b.is_ascii_digit())
                || (part.len() > 1 && part.starts_with('0'))
            {
                return Err(ReleaseError::BadManifest(format!("bad version: {text:?}")));
            }
            parts.push(
                part.parse::<u64>()
                    .map_err(|_| ReleaseError::BadManifest(format!("bad version: {text:?}")))?,
            );
        }
        if parts.len() < 2 || parts.len() > 4 {
            return Err(ReleaseError::BadManifest(format!("bad version: {text:?}")));
        }
        Ok(Self(parts))
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let parts: Vec<String> = self.0.iter().map(u64::to_string).collect();
        write!(f, "{}", parts.join("."))
    }
}

/// حزمة واحدة في المانيفست.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Artifact {
    pub platform: String,
    pub arch: String,
    /// اسم ملف نسبي آمن داخل أساس الاستضافة فقط.
    pub file_name: String,
    /// بصمة SHA-256 hex صغيرة الحروف.
    pub sha256_hex: String,
    pub size: u64,
}

/// مانيفست موقّع بعد التحقق من توقيعه وحقوله.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Manifest {
    pub product: String,
    pub channel: String,
    pub version: Version,
    /// تسلسل متزايد أبدًا عبر الإصدارات (منع إعادة التشغيل).
    pub sequence: u64,
    /// انتهاء صلاحية المانيفست (unix seconds).
    pub expires_at: u64,
    pub artifacts: Vec<Artifact>,
}

fn hex_decode(text: &str) -> Option<Vec<u8>> {
    let text = text.trim();
    if !text.len().is_multiple_of(2) || !text.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    (0..text.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&text[i..i + 2], 16).ok())
        .collect()
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

/// اسم حزمة آمن: مكوّن واحد بلا مسار ولا عبور ولا مخفي.
fn validate_artifact_name(name: &str) -> Result<()> {
    if name.is_empty()
        || name.len() > 255
        || name.starts_with('.')
        || name.contains('/')
        || name.contains('\\')
        || name.contains("..")
        || name
            .chars()
            .any(|c| c.is_control() || c == ' ' || c == '?' || c == '#')
    {
        return Err(ReleaseError::UnsafeArtifactName(name.to_string()));
    }
    Ok(())
}

fn get_str<'a>(obj: &'a Value, key: &str) -> Result<&'a str> {
    obj.get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| ReleaseError::BadManifest(format!("missing string field {key}")))
}

fn get_u64(obj: &Value, key: &str) -> Result<u64> {
    obj.get(key)
        .and_then(Value::as_u64)
        .ok_or_else(|| ReleaseError::BadManifest(format!("missing u64 field {key}")))
}

/// يتحقق من توقيع المانيفست ثم يحلّله. التوقيع على البايتات
/// كما وصلت؛ أي تعديل بايت واحد يفشل مغلقًا قبل التحليل.
pub fn verify_and_parse_manifest(
    manifest_bytes: &[u8],
    signature_hex: &[u8],
    public_key: &[u8; 32],
) -> Result<Manifest> {
    if manifest_bytes.len() as u64 > MAX_MANIFEST_BYTES {
        return Err(ReleaseError::BadManifest("manifest too large".into()));
    }
    let sig_text = std::str::from_utf8(signature_hex).map_err(|_| ReleaseError::BadSignature)?;
    let sig_bytes = hex_decode(sig_text).ok_or(ReleaseError::BadSignature)?;
    let sig_array: [u8; 64] = sig_bytes
        .try_into()
        .map_err(|_| ReleaseError::BadSignature)?;
    let verifying_key =
        VerifyingKey::from_bytes(public_key).map_err(|_| ReleaseError::BadSignature)?;
    verifying_key
        .verify_strict(manifest_bytes, &Signature::from_bytes(&sig_array))
        .map_err(|_| ReleaseError::BadSignature)?;

    let value: Value = serde_json::from_slice(manifest_bytes)
        .map_err(|e| ReleaseError::BadManifest(e.to_string()))?;
    if get_u64(&value, "schema")? != MANIFEST_SCHEMA {
        return Err(ReleaseError::WrongTarget(format!(
            "schema {}",
            get_u64(&value, "schema")?
        )));
    }
    let product = get_str(&value, "product")?.to_string();
    if product != PRODUCT {
        return Err(ReleaseError::WrongTarget(format!("product {product}")));
    }
    let channel = get_str(&value, "channel")?.to_string();
    if channel.is_empty() || channel.len() > 64 {
        return Err(ReleaseError::BadManifest("bad channel".into()));
    }
    let version = Version::parse(get_str(&value, "version")?)?;
    let sequence = get_u64(&value, "sequence")?;
    let expires_at = get_u64(&value, "expires_at")?;
    let raw_artifacts = value
        .get("artifacts")
        .and_then(Value::as_array)
        .ok_or_else(|| ReleaseError::BadManifest("missing artifacts".into()))?;
    if raw_artifacts.is_empty() || raw_artifacts.len() > 64 {
        return Err(ReleaseError::BadManifest("bad artifacts count".into()));
    }
    let mut artifacts = Vec::new();
    for raw in raw_artifacts {
        let file_name = get_str(raw, "file_name")?.to_string();
        validate_artifact_name(&file_name)?;
        let sha256_hex = get_str(raw, "sha256")?.to_string();
        if sha256_hex.len() != 64
            || !sha256_hex
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        {
            return Err(ReleaseError::BadManifest("bad sha256".into()));
        }
        let size = get_u64(raw, "size")?;
        if size == 0 {
            return Err(ReleaseError::BadManifest("zero artifact size".into()));
        }
        artifacts.push(Artifact {
            platform: get_str(raw, "platform")?.to_string(),
            arch: get_str(raw, "arch")?.to_string(),
            file_name,
            sha256_hex,
            size,
        });
    }
    Ok(Manifest {
        product,
        channel,
        version,
        sequence,
        expires_at,
        artifacts,
    })
}

/// حالة التثبيت المحلية: النسخة الحالية والسابقة وبصمتاهما
/// وآخر تسلسل مانيفست مقبول. تُكتب ذريًا (مؤقت + rename).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstallState {
    pub current_version: String,
    pub current_sha256_hex: String,
    pub previous_version: Option<String>,
    pub previous_sha256_hex: Option<String>,
    pub last_sequence: u64,
}

impl InstallState {
    fn to_json(&self) -> String {
        serde_json::json!({
            "current_version": self.current_version,
            "current_sha256": self.current_sha256_hex,
            "previous_version": self.previous_version,
            "previous_sha256": self.previous_sha256_hex,
            "last_sequence": self.last_sequence,
        })
        .to_string()
    }

    fn from_json(bytes: &[u8]) -> Result<Self> {
        let value: Value = serde_json::from_slice(bytes)
            .map_err(|e| ReleaseError::Io(format!("corrupt install state: {e}")))?;
        let opt_str = |key: &str| -> Option<String> {
            value.get(key).and_then(Value::as_str).map(str::to_string)
        };
        Ok(Self {
            current_version: opt_str("current_version")
                .ok_or_else(|| ReleaseError::Io("state missing current_version".into()))?,
            current_sha256_hex: opt_str("current_sha256")
                .ok_or_else(|| ReleaseError::Io("state missing current_sha256".into()))?,
            previous_version: opt_str("previous_version"),
            previous_sha256_hex: opt_str("previous_sha256"),
            last_sequence: value
                .get("last_sequence")
                .and_then(Value::as_u64)
                .ok_or_else(|| ReleaseError::Io("state missing last_sequence".into()))?,
        })
    }
}

/// نتيجة فحص تحديث بلا تثبيت.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateCheck {
    UpToDate {
        current: String,
    },
    Available {
        manifest: Manifest,
        artifact: Artifact,
    },
}

/// عميل تحديث على مجلد تثبيت محلي:
/// `<root>/versions/<version>/<file>` + `<root>/state.json`.
/// الحزمة المثبتة تبقى كما نُزّلت؛ فكّها/تشغيلها مسؤولية
/// المثبّت لا عميل التحديث، فلا تنفيذ لما نُزّل هنا.
pub struct ReleaseClient<T: Transport> {
    config: ReleaseConfig,
    transport: T,
    root: PathBuf,
}

impl<T: Transport> ReleaseClient<T> {
    pub fn new(config: ReleaseConfig, transport: T, root: PathBuf) -> Result<Self> {
        validate_https_url(&config.base_url)?;
        if config.max_artifact_bytes == 0 {
            return Err(ReleaseError::BadManifest(
                "max_artifact_bytes is zero".into(),
            ));
        }
        Ok(Self {
            config,
            transport,
            root,
        })
    }

    fn state_path(&self) -> PathBuf {
        self.root.join("state.json")
    }

    pub fn load_state(&self) -> Result<Option<InstallState>> {
        match fs::read(self.state_path()) {
            Ok(bytes) => Ok(Some(InstallState::from_json(&bytes)?)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(ReleaseError::Io(e.to_string())),
        }
    }

    fn save_state(&self, state: &InstallState) -> Result<()> {
        fs::create_dir_all(&self.root).map_err(|e| ReleaseError::Io(e.to_string()))?;
        atomic_write(&self.state_path(), state.to_json().as_bytes())
    }

    fn version_dir(&self, version: &str) -> PathBuf {
        self.root.join("versions").join(version)
    }

    /// يجلب المانيفست وتوقيعه ويتحقق منهما ومن القناة
    /// والانتهاء والتسلسل والحداثة، بلا تنزيل حزمة وبلا
    /// أي كتابة محلية. `now_unix` يُحقن للاختبار الحتمي.
    pub fn check(&self, now_unix: u64) -> Result<UpdateCheck> {
        let state = self.load_state()?;
        let current = match &state {
            Some(s) => Version::parse(&s.current_version)?,
            None => Version(vec![0, 0, 0]),
        };
        let manifest_bytes = self.transport.get(
            &join_url(&self.config.base_url, MANIFEST_NAME)?,
            MAX_MANIFEST_BYTES,
        )?;
        let signature = self.transport.get(
            &join_url(&self.config.base_url, SIGNATURE_NAME)?,
            MAX_SIGNATURE_BYTES,
        )?;
        let manifest =
            verify_and_parse_manifest(&manifest_bytes, &signature, &self.config.public_key)?;
        if manifest.channel != self.config.channel {
            return Err(ReleaseError::WrongTarget(format!(
                "channel {} != {}",
                manifest.channel, self.config.channel
            )));
        }
        if manifest.expires_at <= now_unix {
            return Err(ReleaseError::Expired {
                expires_at: manifest.expires_at,
                now: now_unix,
            });
        }
        let last_seen = state.as_ref().map_or(0, |s| s.last_sequence);
        if manifest.sequence <= last_seen {
            // مانيفست بنفس تسلسل المثبت وإصداره = لا جديد؛
            // أما تسلسل أقدم أو نفس التسلسل بإصدار مختلف
            // فإعادة تشغيل/تلاعب: رفض مغلق.
            if manifest.sequence == last_seen && manifest.version == current {
                return Ok(UpdateCheck::UpToDate {
                    current: current.to_string(),
                });
            }
            return Err(ReleaseError::Replay {
                sequence: manifest.sequence,
                last_seen,
            });
        }
        if manifest.version <= current {
            return Err(ReleaseError::NotNewer {
                offered: manifest.version.to_string(),
                current: current.to_string(),
            });
        }
        let artifact = manifest
            .artifacts
            .iter()
            .find(|a| a.platform == self.config.platform && a.arch == self.config.arch)
            .cloned()
            .ok_or_else(|| ReleaseError::NoArtifact {
                platform: self.config.platform.clone(),
                arch: self.config.arch.clone(),
            })?;
        if artifact.size > self.config.max_artifact_bytes {
            return Err(ReleaseError::SizeMismatch {
                expected: artifact.size,
                actual: self.config.max_artifact_bytes,
            });
        }
        Ok(UpdateCheck::Available { manifest, artifact })
    }

    /// فحص + تنزيل + تحقق حجم وبصمة + تثبيت ذري. أي فشل قبل
    /// كتابة الحالة يترك النسخة الحالية ومؤشرها كما هما
    /// ويحذف ملف التحضير. يرجع الإصدار المثبت أو الحالي إن
    /// لا تحديث.
    pub fn update(&self, now_unix: u64) -> Result<String> {
        let (manifest, artifact) = match self.check(now_unix)? {
            UpdateCheck::UpToDate { current } => return Ok(current),
            UpdateCheck::Available { manifest, artifact } => (manifest, artifact),
        };
        let url = join_url(&self.config.base_url, &artifact.file_name)?;
        let bytes = self.transport.get(&url, artifact.size)?;
        if bytes.len() as u64 != artifact.size {
            return Err(ReleaseError::SizeMismatch {
                expected: artifact.size,
                actual: bytes.len() as u64,
            });
        }
        if sha256_hex(&bytes) != artifact.sha256_hex {
            return Err(ReleaseError::HashMismatch);
        }
        // كل التحقق تم قبل أي كتابة: من هنا كتابة ذرية فقط.
        let dir = self.version_dir(&manifest.version.to_string());
        fs::create_dir_all(&dir).map_err(|e| ReleaseError::Io(e.to_string()))?;
        atomic_write(&dir.join(&artifact.file_name), &bytes)?;
        let old = self.load_state()?;
        let state = InstallState {
            current_version: manifest.version.to_string(),
            current_sha256_hex: artifact.sha256_hex.clone(),
            previous_version: old.as_ref().map(|s| s.current_version.clone()),
            previous_sha256_hex: old.as_ref().map(|s| s.current_sha256_hex.clone()),
            last_sequence: manifest.sequence,
        };
        self.save_state(&state)?;
        Ok(state.current_version)
    }

    /// رجوع محلي للنسخة السابقة المثبتة عندنا بعد إعادة
    /// التحقق من بصمة ملفها على القرص. تالفة = رفض والحالية
    /// كما هي. لا شبكة هنا إطلاقًا.
    pub fn rollback(&self) -> Result<String> {
        let state = self.load_state()?.ok_or(ReleaseError::NoRollbackTarget)?;
        let (prev_version, prev_hash) = match (&state.previous_version, &state.previous_sha256_hex)
        {
            (Some(v), Some(h)) => (v.clone(), h.clone()),
            _ => return Err(ReleaseError::NoRollbackTarget),
        };
        // ملف النسخة السابقة: الاسم الوحيد داخل مجلدها.
        let dir = self.version_dir(&prev_version);
        let mut files: Vec<PathBuf> = fs::read_dir(&dir)
            .map_err(|_| ReleaseError::RollbackCorrupt)?
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.is_file())
            .collect();
        files.sort();
        if files.len() != 1 {
            return Err(ReleaseError::RollbackCorrupt);
        }
        let bytes = fs::read(&files[0]).map_err(|_| ReleaseError::RollbackCorrupt)?;
        if sha256_hex(&bytes) != prev_hash {
            return Err(ReleaseError::RollbackCorrupt);
        }
        let rolled = InstallState {
            current_version: prev_version.clone(),
            current_sha256_hex: prev_hash,
            previous_version: Some(state.current_version),
            previous_sha256_hex: Some(state.current_sha256_hex),
            // التسلسل لا يرجع: مانيفست التحديث الذي رجعنا عنه
            // لا يُعاد قبوله تلقائيًا بنفس التسلسل.
            last_sequence: state.last_sequence,
        };
        self.save_state(&rolled)?;
        Ok(prev_version)
    }
}

/// كتابة ذرية: ملف مؤقت في نفس المجلد + fsync + rename،
/// فلا يظهر ملف نصف مكتوب مكان الهدف أبدًا.
fn atomic_write(path: &Path, bytes: &[u8]) -> Result<()> {
    let parent = path
        .parent()
        .ok_or_else(|| ReleaseError::Io(format!("no parent for {path:?}")))?;
    fs::create_dir_all(parent).map_err(|e| ReleaseError::Io(e.to_string()))?;
    let tmp = parent.join(format!(
        ".tmp-{}-{}",
        std::process::id(),
        path.file_name().and_then(|n| n.to_str()).unwrap_or("file")
    ));
    let write_result = (|| -> std::io::Result<()> {
        let mut file = fs::File::create(&tmp)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&tmp, path)
    })();
    if let Err(e) = write_result {
        let _ = fs::remove_file(&tmp);
        return Err(ReleaseError::Io(e.to_string()));
    }
    Ok(())
}

/// نقل ذاكري للاختبارات ولأي مضيف محلي في التطوير: خريطة
/// URL كامل ← بايتات، بحد حجم مفروض كما النقل الحقيقي.
#[derive(Debug, Default, Clone)]
pub struct MemoryTransport {
    pub files: HashMap<String, Vec<u8>>,
}

impl Transport for MemoryTransport {
    fn get(&self, url: &str, max_bytes: u64) -> Result<Vec<u8>> {
        validate_https_url(url)?;
        let bytes = self
            .files
            .get(url)
            .ok_or_else(|| ReleaseError::Transport(format!("404 {url}")))?;
        if bytes.len() as u64 > max_bytes {
            return Err(ReleaseError::Transport(format!(
                "body exceeds limit {max_bytes} for {url}"
            )));
        }
        Ok(bytes.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};

    // مفتاح اختبار حتمي فقط، لا يُستعمل في أي إصدار حقيقي.
    fn test_signing_key() -> SigningKey {
        SigningKey::from_bytes(&[7u8; 32])
    }

    fn manifest_json(version: &str, sequence: u64, artifact: &[u8]) -> Vec<u8> {
        serde_json::json!({
            "schema": 1,
            "product": "onyx-rust",
            "channel": "stable",
            "version": version,
            "sequence": sequence,
            "expires_at": 2_000_000_000u64,
            "artifacts": [{
                "platform": "windows",
                "arch": "x86_64",
                "file_name": format!("onyx-rust-{version}-windows-x86_64.zip"),
                "sha256": sha256_hex(artifact),
                "size": artifact.len(),
            }],
        })
        .to_string()
        .into_bytes()
    }

    fn signed_transport(
        base: &str,
        manifest: &[u8],
        artifact_name: &str,
        artifact: &[u8],
    ) -> MemoryTransport {
        let signature = test_signing_key().sign(manifest);
        let sig_hex: String = signature
            .to_bytes()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        let mut files = HashMap::new();
        files.insert(format!("{base}{MANIFEST_NAME}"), manifest.to_vec());
        files.insert(
            format!("{base}{SIGNATURE_NAME}"),
            format!("{sig_hex}\n").into_bytes(),
        );
        files.insert(format!("{base}{artifact_name}"), artifact.to_vec());
        MemoryTransport { files }
    }

    fn client(transport: MemoryTransport, root: PathBuf) -> ReleaseClient<MemoryTransport> {
        ReleaseClient::new(
            ReleaseConfig {
                base_url: "https://github.com/example/onyx-rust/releases/latest/download/".into(),
                channel: "stable".into(),
                platform: "windows".into(),
                arch: "x86_64".into(),
                public_key: test_signing_key().verifying_key().to_bytes(),
                max_artifact_bytes: 1024 * 1024,
            },
            transport,
            root,
        )
        .unwrap()
    }

    fn temp_root(tag: &str) -> PathBuf {
        let root =
            std::env::temp_dir().join(format!("onyx-releases-test-{}-{tag}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        root
    }

    const BASE: &str = "https://github.com/example/onyx-rust/releases/latest/download/";
    const NOW: u64 = 1_900_000_000;

    #[test]
    fn github_base_and_https_validation() {
        assert_eq!(
            github_releases_base("m08981595-max", "onyx-rust").unwrap(),
            "https://github.com/m08981595-max/onyx-rust/releases/latest/download/"
        );
        assert!(github_releases_base("../evil", "x").is_err());
        assert!(validate_https_url("http://github.com/x/").is_err());
        assert!(validate_https_url("https://user@github.com/x/").is_err());
        assert!(validate_https_url("https://github.com/x/?q=1").is_err());
        // قابلية نقل الاستضافة: أي مضيف HTTPS بنفس التخطيط.
        assert!(validate_https_url("https://releases.example.org/onyx/").is_ok());
    }

    #[test]
    fn update_installs_verified_artifact_then_up_to_date() {
        let root = temp_root("happy");
        let artifact = b"fake-installer-bytes-v1";
        let manifest = manifest_json("1.0.0", 1, artifact);
        let c = client(
            signed_transport(
                BASE,
                &manifest,
                "onyx-rust-1.0.0-windows-x86_64.zip",
                artifact,
            ),
            root.clone(),
        );
        assert_eq!(c.update(NOW).unwrap(), "1.0.0");
        let installed = root.join("versions/1.0.0/onyx-rust-1.0.0-windows-x86_64.zip");
        assert_eq!(fs::read(&installed).unwrap(), artifact);
        // نفس المانيفست ثانية: لا جديد، بلا إعادة تثبيت.
        assert_eq!(c.update(NOW).unwrap(), "1.0.0");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn tampered_manifest_fails_closed() {
        let root = temp_root("tamper-manifest");
        let artifact = b"bytes";
        let mut manifest = manifest_json("1.0.0", 1, artifact);
        let transport = signed_transport(
            BASE,
            &manifest,
            "onyx-rust-1.0.0-windows-x86_64.zip",
            artifact,
        );
        manifest[20] ^= 1; // تعديل بعد التوقيع
        let mut files = transport.files.clone();
        files.insert(format!("{BASE}{MANIFEST_NAME}"), manifest);
        let c = client(MemoryTransport { files }, root.clone());
        assert_eq!(c.update(NOW), Err(ReleaseError::BadSignature));
        assert!(c.load_state().unwrap().is_none());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn tampered_artifact_hash_fails_closed_and_keeps_current() {
        let root = temp_root("tamper-artifact");
        let v1 = b"v1-bytes";
        let c1 = client(
            signed_transport(
                BASE,
                &manifest_json("1.0.0", 1, v1),
                "onyx-rust-1.0.0-windows-x86_64.zip",
                v1,
            ),
            root.clone(),
        );
        assert_eq!(c1.update(NOW).unwrap(), "1.0.0");
        // مانيفست v2 موقّع صحيح لكن الحزمة المنزلة معدّلة.
        let v2 = b"v2-bytes";
        let mut transport = signed_transport(
            BASE,
            &manifest_json("2.0.0", 2, v2),
            "onyx-rust-2.0.0-windows-x86_64.zip",
            b"v2-BYTES",
        );
        transport.files.insert(
            format!("{BASE}onyx-rust-2.0.0-windows-x86_64.zip"),
            b"v2-BYTES".to_vec(),
        );
        let c2 = client(transport, root.clone());
        assert_eq!(c2.update(NOW), Err(ReleaseError::HashMismatch));
        assert_eq!(c2.load_state().unwrap().unwrap().current_version, "1.0.0");
        assert!(!root.join("versions/2.0.0").exists());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn downgrade_and_replay_and_expiry_rejected() {
        let root = temp_root("downgrade");
        let v2 = b"v2";
        let c = client(
            signed_transport(
                BASE,
                &manifest_json("2.0.0", 5, v2),
                "onyx-rust-2.0.0-windows-x86_64.zip",
                v2,
            ),
            root.clone(),
        );
        assert_eq!(c.update(NOW).unwrap(), "2.0.0");
        // إصدار أقدم بتسلسل أحدث: لا رجوع من الشبكة.
        let v1 = b"v1";
        let c = client(
            signed_transport(
                BASE,
                &manifest_json("1.0.0", 6, v1),
                "onyx-rust-1.0.0-windows-x86_64.zip",
                v1,
            ),
            root.clone(),
        );
        assert!(matches!(c.update(NOW), Err(ReleaseError::NotNewer { .. })));
        // إعادة مانيفست قديم موقّع بتسلسل أقدم: رفض.
        let c = client(
            signed_transport(
                BASE,
                &manifest_json("3.0.0", 4, v1),
                "onyx-rust-3.0.0-windows-x86_64.zip",
                v1,
            ),
            root.clone(),
        );
        assert!(matches!(c.update(NOW), Err(ReleaseError::Replay { .. })));
        // منتهي الصلاحية.
        let c = client(
            signed_transport(
                BASE,
                &manifest_json("3.0.0", 7, v1),
                "onyx-rust-3.0.0-windows-x86_64.zip",
                v1,
            ),
            root.clone(),
        );
        assert!(matches!(
            c.update(2_000_000_001),
            Err(ReleaseError::Expired { .. })
        ));
        assert_eq!(c.load_state().unwrap().unwrap().current_version, "2.0.0");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn rollback_to_previous_verified_and_corrupt_previous_refused() {
        let root = temp_root("rollback");
        let v1 = b"v1-bytes";
        let c = client(
            signed_transport(
                BASE,
                &manifest_json("1.0.0", 1, v1),
                "onyx-rust-1.0.0-windows-x86_64.zip",
                v1,
            ),
            root.clone(),
        );
        assert_eq!(c.rollback(), Err(ReleaseError::NoRollbackTarget));
        c.update(NOW).unwrap();
        let v2 = b"v2-bytes";
        let c = client(
            signed_transport(
                BASE,
                &manifest_json("2.0.0", 2, v2),
                "onyx-rust-2.0.0-windows-x86_64.zip",
                v2,
            ),
            root.clone(),
        );
        c.update(NOW).unwrap();
        assert_eq!(c.rollback().unwrap(), "1.0.0");
        assert_eq!(c.load_state().unwrap().unwrap().current_version, "1.0.0");
        // إفساد ملف النسخة التي صارت "سابقة" (2.0.0): رفض مغلق.
        fs::write(
            root.join("versions/2.0.0/onyx-rust-2.0.0-windows-x86_64.zip"),
            b"corrupted!",
        )
        .unwrap();
        assert_eq!(c.rollback(), Err(ReleaseError::RollbackCorrupt));
        assert_eq!(c.load_state().unwrap().unwrap().current_version, "1.0.0");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn unsafe_artifact_name_and_wrong_channel_rejected() {
        let key = test_signing_key();
        let bad_name = serde_json::json!({
            "schema": 1, "product": "onyx-rust", "channel": "stable",
            "version": "1.0.0", "sequence": 1, "expires_at": 2_000_000_000u64,
            "artifacts": [{"platform": "windows", "arch": "x86_64",
                "file_name": "../evil.zip",
                "sha256": sha256_hex(b"x"), "size": 1}],
        })
        .to_string()
        .into_bytes();
        let sig: String = key
            .sign(&bad_name)
            .to_bytes()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        assert!(matches!(
            verify_and_parse_manifest(&bad_name, sig.as_bytes(), &key.verifying_key().to_bytes()),
            Err(ReleaseError::UnsafeArtifactName(_))
        ));
        // قناة أخرى موقّعة صحيحة: ليست لنا.
        let root = temp_root("channel");
        let artifact = b"bytes";
        let mut manifest: Value =
            serde_json::from_slice(&manifest_json("1.0.0", 1, artifact)).unwrap();
        manifest["channel"] = Value::String("beta".into());
        let c = client(
            signed_transport(
                BASE,
                manifest.to_string().as_bytes(),
                "onyx-rust-1.0.0-windows-x86_64.zip",
                artifact,
            ),
            root.clone(),
        );
        assert!(matches!(c.update(NOW), Err(ReleaseError::WrongTarget(_))));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn portable_host_same_layout_works() {
        // نفس العميل على مضيف غير GitHub بتغيير الأساس فقط.
        let root = temp_root("portable");
        let base = "https://releases.example.org/onyx/stable/";
        let artifact = b"portable-bytes";
        let transport = signed_transport(
            base,
            &manifest_json("1.0.0", 1, artifact),
            "onyx-rust-1.0.0-windows-x86_64.zip",
            artifact,
        );
        let c = ReleaseClient::new(
            ReleaseConfig {
                base_url: base.into(),
                channel: "stable".into(),
                platform: "windows".into(),
                arch: "x86_64".into(),
                public_key: test_signing_key().verifying_key().to_bytes(),
                max_artifact_bytes: 1024 * 1024,
            },
            transport,
            root.clone(),
        )
        .unwrap();
        assert_eq!(c.update(NOW).unwrap(), "1.0.0");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn version_ordering_is_numeric() {
        assert!(Version::parse("1.10.0").unwrap() > Version::parse("1.9.9").unwrap());
        assert!(Version::parse("1.0").is_ok());
        assert!(Version::parse("1.0.0-beta").is_err());
        assert!(Version::parse("01.0.0").is_err());
    }
}
