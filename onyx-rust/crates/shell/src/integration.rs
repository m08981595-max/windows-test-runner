//! TEAM7-INTEGRATION — وحدة التكامل الواحدة التي تغلق
//! TEAM7-HOST-01 وTEAM7-SVC-HOST-01
//! (`docs/TEAM7-INTEGRATION-AR.md`): تملك [`LinkRuntime`]
//! (جسور LINK-04 بمستدعين تشغيليين داخل shell) مع
//! [`OwnServices`] (مقابلات خدماتنا الست عشرة وبواباتها،
//! SPEC بندا 25/26)، ويستدعيها فعليًا:
//!
//! - المضيفان الحيان C++ (`stage6_host.cc`/`stage7_host.cc`)
//!   عبر FFI في `ffi.rs`: تنقّل/حقن، تبويب جديد، بوابة
//!   إتمام تنزيل مع تجريد IPTC محلي، قصّ احتفاظ التاريخ،
//!   وصفوف خدمات TSV لملخص إقلاع صريح البوابات.
//! - صفحة `onyx://services` في `pages_stage7.rs` تعرض
//!   `OwnServices::rows()` الستة عشر ببواباتها مهيأة من
//!   وجهتي الترجمة/المساعد في بروفايل المستخدم.
//! - صفحات التاريخ/الاستيراد/المزامنة تمر بـLinkRuntime
//!   مع قصّ الاحتفاظ بدل التحميل الخام (LINK-05 جانب
//!   الصفحات).
//!
//! تحذيرا عدم الكسر من خطة التكامل مطبقان هنا حرفيًا:
//! 1. فلاتر المستخدم `filters.txt` لا تضيع: كل تنقّل
//!    يزامنها بـ`LinkRuntime::set_custom_filters` (إعادة
//!    بناء bundled + `add_list` عند تغير النص فقط).
//! 2. موقع أُطفئت Shields له لا يُحقن فيه شيء إطلاقًا
//!    (ولا globals التجميل): المضيف يتخطى الحقن أصلًا،
//!    وهنا حارس ثانٍ يرجع حقنًا فارغًا صراحة.
//!
//! IPTC: لا إعلان إتمام صورة مدعومة قبل البوابة. عند
//! `BlockedStrippingStarted` يُجرَّد الملف محليًا هنا
//! (JPEG: مقاطع APP1/APP13؛ PNG: قطع النص/EXIF) ثم
//! يُرد بـ`on_iptc_stripped` ويُعاد فتح البوابة؛ فشل
//! التجريد أو غياب بيانات يكمّل التنزيل كما الأصل
//! («completed either way») مع إعلان صادق في رمز
//! النتيجة، فلا تعليق تنزيلات ولا ادعاء تجريد لم يحدث.
//!
//! ما لا يُدّعى: خدماتنا الخادمية لم تقم (لا خادم منشور
//! ولا نطاق ولا حساب مزود)؛ الصفوف تعرض المقابلات
//! المحلية وبواباتها الصريحة فقط. أحداث LinkRuntime بلا
//! سطح مضيف/صفحة بعد (DRM/PDF/تهديد/محفظة/عمر أذونات/
//! قائمة خبيثة/مكوّنات/ثبات prefs الخاص) مسماة في
//! وثيقة التكامل لا مخفية.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use onyx_rust_services::shell_bridge::{shell_gate, OwnServices, Surface, SurfaceRow};
use onyx_rust_services::{Gate, ServiceId};

use crate::data_stage4::{DownloadCompletion, DownloadRecord, DownloadState, HistoryStore};
use crate::link_bridges::{LinkRuntime, NavigationOutcome};
use crate::shields_engine::SiteSettings;

/// نتيجة بوابة إتمام تنزيل عند حد التكامل، برموز FFI
/// ثابتة يستهلكها المضيفان الحيان.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DownloadGateOutcome {
    /// جاهز للإتمام (غير صورة مدعومة، أو بوابة مفتوحة).
    Ready,
    /// جُرّدت بيانات وصفية فعلًا ثم فُتحت البوابة.
    ReadyAfterStripping,
    /// حاول التجريد ولم تُزل بيانات (لا بيانات/صيغة غير
    /// صالحة/حجم فوق الحد/خطأ قراءة)؛ الإتمام كما الأصل
    /// مع إعلان صريح لا ادعاء تجريد.
    ReadyStripNoopOrFailed,
    /// التجريد جارٍ أصلًا؛ لا إعلان إتمام بعد.
    BlockedStrippingInFlight,
    /// الأعلى (CEF) غير جاهز؛ لا إعلان إتمام.
    BlockedUpstreamNotReady,
}

impl DownloadGateOutcome {
    pub fn code(self) -> i32 {
        match self {
            DownloadGateOutcome::Ready => 0,
            DownloadGateOutcome::BlockedStrippingInFlight => 2,
            DownloadGateOutcome::BlockedUpstreamNotReady => 3,
            DownloadGateOutcome::ReadyAfterStripping => 5,
            DownloadGateOutcome::ReadyStripNoopOrFailed => 6,
        }
    }
    pub fn may_announce_complete(self) -> bool {
        matches!(
            self,
            DownloadGateOutcome::Ready
                | DownloadGateOutcome::ReadyAfterStripping
                | DownloadGateOutcome::ReadyStripNoopOrFailed
        )
    }
}

/// حد حجم ملف يُجرَّد متزامنًا عند إتمام التنزيل؛ فوقه
/// لا تجريد ويُعلن ذلك (لا تعليق ولا ادعاء).
pub const IPTC_STRIP_MAX_BYTES: u64 = 32 * 1024 * 1024;

/// وحدة التكامل الواحدة: LinkRuntime + OwnServices +
/// خريطة تنزيلات المضيف الحية إلى فهارس LinkRuntime.
pub struct Integration {
    link: LinkRuntime,
    services: OwnServices,
    /// (مجلد بروفايل، معرّف تنزيل المضيف) ← فهرس في
    /// مدير تنزيلات LinkRuntime. المجلد جزء المفتاح حتى
    /// لا تختلط تنزيلات خاصة بعادية بنفس المعرّف.
    download_index: HashMap<(String, u32), usize>,
}

impl Default for Integration {
    fn default() -> Self {
        Self::new()
    }
}

impl Integration {
    pub fn new() -> Self {
        Integration {
            link: LinkRuntime::new(),
            services: OwnServices::new(),
            download_index: HashMap::new(),
        }
    }

    pub fn link_mut(&mut self) -> &mut LinkRuntime {
        &mut self.link
    }
    pub fn services_mut(&mut self) -> &mut OwnServices {
        &mut self.services
    }

    /// مزامنة حالة المضيف قبل حدث تنقّل ثم قرار
    /// LinkRuntime نفسه. `site_fields` صيغة تسلسل Rust
    /// نفسها كما يكتبها `SaveProfile` في المضيف
    /// (`enabled;ads;cookies;https;cosmetic;fingerprint;
    /// noscript;auto_shred;reduce_language`) وتُقرأ بـ
    /// `SiteSettings::parse_into` (ومنها
    /// `SiteShields::from_serialized_fields`)، ومفتاح GPC
    /// في `profile_mut().gpc_enabled`، وفلاتر المستخدم
    /// تُزامن قبل الحقن حتى لا تضيع.
    ///
    /// موقع Shields مطفأة له: حقن فارغ تمامًا (تحذير عدم
    /// الكسر الثاني) وGPC غائب، مهما قال globals.
    #[allow(clippy::too_many_arguments)]
    pub fn navigation(
        &mut self,
        host: &str,
        url: &str,
        site_fields: &str,
        shields_default_enabled: bool,
        gpc_user_enabled: bool,
        gpc_policy: Option<bool>,
        custom_filters: &str,
    ) -> NavigationOutcome {
        self.link.set_custom_filters(custom_filters);
        self.link.profile_mut().gpc_enabled = gpc_user_enabled;
        // المضيف مصدر حقيقة البروفايل على القرص؛ إعادة
        // بناء مخزن الموقع من قيمه قبل كل حدث تمنع حالة
        // قديمة من بروفايل/نافذة أخرى أن تحكم هذا التنقّل.
        let mut settings = SiteSettings::default();
        settings.defaults.enabled = shields_default_enabled;
        settings.defaults.reduce_language = site_fields
            .split(';')
            .nth(8)
            .map(|v| v != "false")
            .unwrap_or(true);
        if !host.is_empty()
            && !host.contains([';', '\n', '\r', '='])
            && !site_fields.contains(['\n', '\r'])
        {
            settings.parse_into(&format!("site={host};{site_fields}\n"));
        }
        *self.link.site_settings_mut() = settings;
        let site = self.link.site_settings().for_host(host);
        if !site.enabled {
            return NavigationOutcome {
                injection_js: String::new(),
                gpc_header: None,
                domain_blocking: "None",
                psst_rules: Vec::new(),
            };
        }
        self.link.on_navigation(host, url, gpc_policy, false)
    }

    /// تبويب جديد: مزامنة عدّاد المضيف المحفوظ
    /// (`ntp_views`/`background_index`) إلى بروفايل
    /// LinkRuntime ثم `on_new_tab` بنموذج العداد
    /// المترجم بدل `ntp_views % 4` الموازي عند المضيف.
    /// يعيد (فهرس الخلفية، عدّاد المشاهدات الجديد)
    /// ليحفظهما المضيف كما الآن.
    pub fn new_tab(
        &mut self,
        host_ntp_views: u64,
        host_background_index: usize,
        now_micros: i64,
    ) -> (usize, u64) {
        {
            let profile = self.link.profile_mut();
            profile.ntp_views = host_ntp_views;
            profile.background_index = host_background_index;
            // المضيف لا pref إخفاء خلفية عنده؛ التدوير
            // كان يعمل دائمًا بـ% 4 فلا نطفئه هنا.
            profile.show_background_image = true;
        }
        let outcome = self.link.on_new_tab(now_micros);
        (outcome.background_index, self.link.profile().ntp_views)
    }

    /// بوابة إتمام تنزيل أعلن المضيف اكتماله في CEF:
    /// لا يمر الإعلان إلا عبر `on_download_complete`،
    /// وصورة مدعومة تُجرَّد محليًا عند
    /// `BlockedStrippingStarted` ثم يُرد بـ
    /// `on_iptc_stripped` قبل أي إعلان إتمام.
    pub fn download_complete(
        &mut self,
        profile_dir: &str,
        host_download_id: u32,
        url: &str,
        file_name: &str,
        full_path: &str,
    ) -> DownloadGateOutcome {
        let key = (profile_dir.to_string(), host_download_id);
        let idx = match self.download_index.get(&key) {
            Some(idx) => *idx,
            None => {
                let idx = self.link.on_download_started(DownloadRecord {
                    id: host_download_id,
                    started_unix: 0,
                    url: url.to_string(),
                    file_name: file_name.to_string(),
                    received_bytes: 0,
                    total_bytes: 0,
                    state: DownloadState::InProgress,
                });
                self.download_index.insert(key.clone(), idx);
                idx
            }
        };
        let supported = is_supported_image_path(full_path)
            || (full_path.is_empty() && is_supported_image_path(file_name));
        match self.link.on_download_complete(idx, true, supported, true) {
            Some(DownloadCompletion::Ready) => {
                self.download_index.remove(&key);
                DownloadGateOutcome::Ready
            }
            Some(DownloadCompletion::BlockedStrippingStarted) => {
                let stripped = strip_image_metadata_file(Path::new(full_path));
                match self.link.on_iptc_stripped(idx, stripped, true) {
                    Some(DownloadCompletion::Ready) => {
                        self.download_index.remove(&key);
                        if stripped {
                            DownloadGateOutcome::ReadyAfterStripping
                        } else {
                            DownloadGateOutcome::ReadyStripNoopOrFailed
                        }
                    }
                    Some(DownloadCompletion::BlockedStrippingInFlight) => {
                        DownloadGateOutcome::BlockedStrippingInFlight
                    }
                    _ => DownloadGateOutcome::BlockedUpstreamNotReady,
                }
            }
            Some(DownloadCompletion::BlockedStrippingInFlight) => {
                DownloadGateOutcome::BlockedStrippingInFlight
            }
            Some(DownloadCompletion::BlockedUpstreamNotReady) | None => {
                // None: سجل ليس جارٍ (إعلان مكرر بعد إتمام
                // سابق أزال الخريطة فأُنشئ سجل جديد جارٍ؛
                // أو فهرس فاسد) — لا إعلان إتمام جديد هنا.
                DownloadGateOutcome::BlockedUpstreamNotReady
            }
        }
    }

    /// قصّ احتفاظ تاريخ بنص داخل/خارج عبر
    /// `LinkRuntime::on_history_load` نفسه (لا مرآة
    /// C++): يعيد (النص المقصوص بصيغة الأسطر نفسها
    /// `visited_unix<TAB>url<TAB>title` بسطر نهاية، عدد
    /// المقصوص).
    pub fn prune_history_text(
        &mut self,
        text: &str,
        now_unix: i64,
        retention_days_pref: i32,
    ) -> (String, usize) {
        let (_kept, pruned) = self
            .link
            .on_history_load(text, now_unix, retention_days_pref);
        let serialized = self.link.history().serialize();
        let out = if serialized.is_empty() {
            String::new()
        } else {
            format!("{serialized}\n")
        };
        (out, pruned)
    }

    /// تهيئة صفوف الخدمات من وجهتي بروفايل المستخدم
    /// (ترجمة/مساعد) ثم `OwnServices::rows()` الستة
    /// عشر. وجهة Brave أو غير صالحة الشكل يرفضها
    /// `Endpoint::parse` فتبقى البوابة `NotConfigured`
    /// صراحة، وبقية الخدمات `NotConfigured` حتى تقوم
    /// خدماتنا — لا نجاح كاذب (بندا 25/26). تفعيل الكل
    /// هنا يعني «السطح ظاهر وبوابته معلنة» لا «الخدمة
    /// تعمل»؛ الموافقة للترجمة/المساعد هي ضبط المستخدم
    /// وجهته بنفسه في إعداداتهما.
    pub fn configure_services(
        &mut self,
        translate_endpoint: &str,
        assistant_endpoint: &str,
    ) -> Vec<SurfaceRow> {
        for id in ServiceId::ALL {
            let endpoint = match id {
                ServiceId::Translate => Some(translate_endpoint),
                ServiceId::Leo => Some(assistant_endpoint),
                _ => None,
            };
            let endpoint = endpoint.map(str::trim).filter(|e| !e.is_empty());
            let consent = endpoint.is_some();
            if self
                .services
                .registry
                .configure(id, endpoint, true, consent)
                .is_err()
            {
                // وجهة مرفوضة (Brave/شكل فاسد): بوابة
                // NotConfigured صريحة لا وجهة مخفية.
                let _ = self.services.registry.configure(id, None, true, false);
            }
        }
        self.services.rows()
    }

    /// صفوف خدمات بروفايل على القرص: وجهتا
    /// `stage7.txt` (`translate_endpoint`/`leo_endpoint`)
    /// كما كتبتهما صفحتا الترجمة/المساعد.
    pub fn services_rows_for_dir(&mut self, dir: &Path) -> Vec<SurfaceRow> {
        let translate = stage7_config_get(dir, "translate_endpoint");
        let assistant = stage7_config_get(dir, "leo_endpoint");
        self.configure_services(&translate, &assistant)
    }
}

/// قراءة مفتاح من `stage7.txt` بصيغة صفحات مرحلة 7
/// نفسها (`esc_field`/`unesc_field`).
fn stage7_config_get(dir: &Path, key: &str) -> String {
    let text = std::fs::read_to_string(dir.join("stage7.txt")).unwrap_or_default();
    for line in text.lines() {
        if let Some((k, v)) = line.split_once('=') {
            if k == key {
                return crate::stage7_core::unesc_field(v);
            }
        }
    }
    String::new()
}

/// قيمة pref احتفاظ التاريخ من `profile.txt`
/// (`brave.history.retention_days`، افتراضي 90 و-1
/// للأبد) كما يقرأها المضيف؛ غياب/فساد = 90 صراحة
/// بمعنى الجسر نفسه (صفر/سالب غير -1 يرجع 90 هناك).
pub fn retention_pref_for_dir(dir: &Path) -> i32 {
    let text = std::fs::read_to_string(dir.join("profile.txt")).unwrap_or_default();
    for line in text.lines() {
        if let Some((k, v)) = line.split_once('=') {
            if k == "brave.history.retention_days" || k == "history_retention_days" {
                if let Ok(days) = v.trim().parse::<i32>() {
                    return days;
                }
            }
        }
    }
    90
}

fn now_unix() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// تحميل تاريخ صفحة داخلية عبر LinkRuntime مع قصّ
/// الاحتفاظ بقيمة pref البروفايل، بدل
/// `HistoryStore::parse` الخام (LINK-05 جانب الصفحات).
/// وحدة تكامل طازجة لكل نداء صفحة: حالة الصفحة على
/// القرص هي مصدر الحقيقة، فلا حالة عالمية تتسرب بين
/// بروفايل عادي وخاص.
pub fn load_history_retained(dir: &Path) -> HistoryStore {
    load_history_retained_at(dir, now_unix())
}

pub fn load_history_retained_at(dir: &Path, now: i64) -> HistoryStore {
    let text = std::fs::read_to_string(dir.join("history.txt")).unwrap_or_default();
    let mut integration = Integration::new();
    let _ = integration
        .link_mut()
        .on_history_load(&text, now, retention_pref_for_dir(dir));
    integration.link.history().clone()
}

/// قصّ نص تاريخ وارد (حزمة مزامنة) بنفس القاعدة قبل
/// دمجه، عبر LinkRuntime.
pub fn prune_history_records(text: &str, dir: &Path) -> Vec<crate::data_stage4::HistoryRecord> {
    let mut integration = Integration::new();
    let _ = integration
        .link_mut()
        .on_history_load(text, now_unix(), retention_pref_for_dir(dir));
    integration.link.history().records.clone()
}

/// استيراد تاريخ Chromium عبر LinkRuntime: تحميل حالي
/// مقصوص ثم `on_history_import` بقصّ نفسه، بدل
/// الاستيراد الخام بلا قصّ. يعيد (المخزن، مضاف، مقصوص
/// من الاستيراد) أو خطأ القراءة كما هو.
pub fn import_history_retained(
    dir: &Path,
    history_sqlite_path: &Path,
    limit: usize,
) -> Result<(HistoryStore, usize, usize), String> {
    let now = now_unix();
    let pref = retention_pref_for_dir(dir);
    let text = std::fs::read_to_string(dir.join("history.txt")).unwrap_or_default();
    let mut integration = Integration::new();
    let _ = integration.link_mut().on_history_load(&text, now, pref);
    let (added, pruned) =
        integration
            .link_mut()
            .on_history_import(history_sqlite_path, limit, now, pref)?;
    Ok((integration.link.history().clone(), added, pruned))
}

/// صفوف خدمات TSV لحد FFI/سجل الإقلاع:
/// `key<TAB>title<TAB>surface<TAB>gate<TAB>action` بسطر
/// لكل خدمة، والبوابة بمعنى `shell_gate` الصريح.
pub fn services_rows_tsv(rows: &[SurfaceRow]) -> String {
    let clean = |v: &str| v.replace(['\t', '\n'], " ");
    let mut out = String::new();
    for row in rows {
        let surface = match row.surface {
            Surface::Settings => "Settings",
            Surface::Sidebar => "Sidebar",
            Surface::NewTab => "NewTab",
            Surface::Toolbar => "Toolbar",
            Surface::AddressBar => "AddressBar",
        };
        out.push_str(&format!(
            "{}\t{}\t{}\t{}\t{}\n",
            row.service.key(),
            clean(row.title),
            surface,
            shell_gate(row.gate),
            clean(row.primary_action)
        ));
    }
    out
}

/// بوابة خدمة واحدة نصًا لصفحة الخدمات (نفس معنى
/// `shell_gate`، بلا ترجمة تخفي حالة).
pub fn gate_label(gate: Gate) -> &'static str {
    shell_gate(gate)
}

// ---------- تجريد IPTC محلي (JPEG/PNG) ----------

/// هل مسار صورة يدعمها تجريد IPTC عندنا؟ امتداد
/// jpg/jpeg/png فقط؛ التحقق من البايتات نفسها في
/// التجريد، فامتداد كاذب لا يُكتب فوقه شيء.
pub fn is_supported_image_path(path: &str) -> bool {
    let lower = path.to_ascii_lowercase();
    lower.ends_with(".jpg") || lower.ends_with(".jpeg") || lower.ends_with(".png")
}

/// تجريد ملف صورة في مكانه ذريًا (ملف مؤقت بجانبه ثم
/// إعادة تسمية، بصلاحيات الأصل على Unix). يعيد هل
/// أُزيلت بيانات فعلًا؛ أي فشل/لا بيانات/حجم فوق الحد
/// = `false` بلا مساس بالملف.
pub fn strip_image_metadata_file(path: &Path) -> bool {
    let Ok(meta) = std::fs::metadata(path) else {
        return false;
    };
    if !meta.is_file() || meta.len() > IPTC_STRIP_MAX_BYTES {
        return false;
    }
    let Ok(bytes) = std::fs::read(path) else {
        return false;
    };
    let Some((stripped, removed)) = strip_image_metadata(&bytes) else {
        return false;
    };
    if !removed {
        return false;
    }
    write_atomic_preserving_mode(path, &stripped, &meta).is_ok()
}

fn write_atomic_preserving_mode(
    path: &Path,
    bytes: &[u8],
    meta: &std::fs::Metadata,
) -> std::io::Result<()> {
    let dir = path.parent().unwrap_or_else(|| Path::new("."));
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "image".to_string());
    let tmp: PathBuf = dir.join(format!(".{name}.onyx-iptc-{}", std::process::id()));
    std::fs::write(&tmp, bytes)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(
            &tmp,
            std::fs::Permissions::from_mode(meta.permissions().mode()),
        );
    }
    #[cfg(not(unix))]
    let _ = meta;
    // نفس استبدال Windows المتسامح مع التنافس العابر
    // ككتابة الخزنة (vault::rename_replace).
    match crate::vault::rename_replace(&tmp, path) {
        Ok(()) => Ok(()),
        Err(e) => {
            let _ = std::fs::remove_file(&tmp);
            Err(e)
        }
    }
}

/// تجريد بايتات صورة: `Some((الناتج، أُزيل شيء))` لصيغة
/// صالحة، و`None` لصيغة فاسدة/غير مدعومة فلا يُكتب شيء.
pub fn strip_image_metadata(bytes: &[u8]) -> Option<(Vec<u8>, bool)> {
    if bytes.starts_with(&[0xFF, 0xD8]) {
        strip_jpeg_metadata(bytes)
    } else if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        strip_png_metadata(bytes)
    } else {
        None
    }
}

/// JPEG: إزالة مقاطع APP1 (Exif/XMP) وAPP13 (Photoshop
/// IRB الحامل IPTC) والإبقاء على بقية المقاطع وبيانات
/// المسح بعد SOS حرفيًا. مقطع فاسد الطول = `None`.
fn strip_jpeg_metadata(bytes: &[u8]) -> Option<(Vec<u8>, bool)> {
    if bytes.len() < 4 || bytes[0] != 0xFF || bytes[1] != 0xD8 {
        return None;
    }
    let mut out = vec![0xFF, 0xD8];
    let mut removed = false;
    let mut i = 2usize;
    loop {
        // علامة: FF ثم بايت غير FF وغير 00 (حشو/هروب).
        if i + 1 >= bytes.len() || bytes[i] != 0xFF {
            return None;
        }
        let mut j = i + 1;
        while j < bytes.len() && bytes[j] == 0xFF {
            j += 1;
        }
        if j >= bytes.len() {
            return None;
        }
        let marker = bytes[j];
        if marker == 0x00 {
            return None;
        }
        if marker == 0xD9 {
            // EOI: نهاية الصورة؛ ما بعده يُحفظ حرفيًا.
            out.extend_from_slice(&bytes[i..]);
            return Some((out, removed));
        }
        if marker == 0x01 || (0xD0..=0xD7).contains(&marker) {
            // علامات مستقلة بلا طول.
            out.extend_from_slice(&bytes[i..=j]);
            i = j + 1;
            continue;
        }
        if j + 2 >= bytes.len() {
            return None;
        }
        let len = u16::from_be_bytes([bytes[j + 1], bytes[j + 2]]) as usize;
        if len < 2 || j + 1 + len > bytes.len() {
            return None;
        }
        let segment = &bytes[i..j + 1 + len];
        if marker == 0xDA {
            // SOS: ترويسة المسح وبياناته حتى النهاية حرفيًا
            // (قد تحوي FF00 مهربة وعلامات إعادة بدء).
            out.extend_from_slice(&bytes[i..]);
            return Some((out, removed));
        }
        if marker == 0xE1 || marker == 0xED {
            removed = true;
        } else {
            out.extend_from_slice(segment);
        }
        i = j + 1 + len;
    }
}

/// PNG: إزالة قطع النص (tEXt/iTXt/zTXt) وeXIf والإبقاء
/// على بقية القطع ببايتاتها وCRC كما هي. قطعة فاسدة
/// الحدود = `None`.
fn strip_png_metadata(bytes: &[u8]) -> Option<(Vec<u8>, bool)> {
    const SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";
    if !bytes.starts_with(SIGNATURE) {
        return None;
    }
    let mut out = SIGNATURE.to_vec();
    let mut removed = false;
    let mut i = SIGNATURE.len();
    loop {
        if i + 8 > bytes.len() {
            return None;
        }
        let len = u32::from_be_bytes([bytes[i], bytes[i + 1], bytes[i + 2], bytes[i + 3]]) as usize;
        let kind = &bytes[i + 4..i + 8];
        let end = i.checked_add(8 + len + 4)?;
        if end > bytes.len() {
            return None;
        }
        if matches!(kind, b"tEXt" | b"iTXt" | b"zTXt" | b"eXIf") {
            removed = true;
        } else {
            out.extend_from_slice(&bytes[i..end]);
        }
        i = end;
        if kind == b"IEND" {
            // ما بعد IEND يُحفظ حرفيًا إن وُجد.
            out.extend_from_slice(&bytes[i..]);
            return Some((out, removed));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn jpeg_with_iptc() -> Vec<u8> {
        let mut v = vec![0xFF, 0xD8];
        // APP0 JFIF (يبقى)
        v.extend_from_slice(&[0xFF, 0xE0, 0x00, 0x10]);
        v.extend_from_slice(b"JFIF\0\x01\x01\0\0\x01\0\x01\0\0");
        // APP1 Exif (يُزال)
        v.extend_from_slice(&[0xFF, 0xE1, 0x00, 0x0A]);
        v.extend_from_slice(b"Exif\0\0AB");
        // APP13 Photoshop IRB/IPTC (يُزال)
        v.extend_from_slice(&[0xFF, 0xED, 0x00, 0x10]);
        v.extend_from_slice(b"Photoshop 3.0\0");
        // SOS + بيانات مسح فيها FF00 مهربة + EOI
        v.extend_from_slice(&[0xFF, 0xDA, 0x00, 0x08, 0x01, 0x01, 0x00, 0x00, 0x3F, 0x00]);
        v.extend_from_slice(&[0x11, 0xFF, 0x00, 0x22, 0xFF, 0xD9]);
        v
    }

    fn png_chunk(kind: &[u8; 4], data: &[u8]) -> Vec<u8> {
        let mut v = (data.len() as u32).to_be_bytes().to_vec();
        v.extend_from_slice(kind);
        v.extend_from_slice(data);
        v.extend_from_slice(&[0, 0, 0, 0]); // CRC شكلي؛ لا نعيد حسابه للباقي
        v
    }

    fn png_with_text() -> Vec<u8> {
        let mut v = b"\x89PNG\r\n\x1a\n".to_vec();
        v.extend(png_chunk(b"IHDR", &[0; 13]));
        v.extend(png_chunk(b"tEXt", b"IPTC\0secret-meta"));
        v.extend(png_chunk(b"eXIf", b"II*\0"));
        v.extend(png_chunk(b"IDAT", &[1, 2, 3]));
        v.extend(png_chunk(b"IEND", &[]));
        v
    }

    #[test]
    fn integration_navigation_custom_filters_and_disabled_site() {
        let mut integration = Integration::new();
        // فلاتر مستخدم تجميلية تصل الحقن (تحذير filters.txt).
        let custom = "example.com##.user-promo\n";
        let nav = integration.navigation(
            "example.com",
            "https://example.com/",
            "true;1;0;1;2;3;false;0;true",
            true,
            true,
            None,
            custom,
        );
        assert!(
            nav.injection_js.contains(".user-promo"),
            "{}",
            nav.injection_js
        );
        assert!(nav.injection_js.contains("scriptletGlobals"));
        assert!(nav.gpc_header.is_some());
        // إزالة فلاتر المستخدم من النص تزيلها من الحقن
        // (إعادة بناء عند التغير، لا بقاء قديم).
        let nav = integration.navigation(
            "example.com",
            "https://example.com/",
            "true;1;0;1;2;3;false;0;true",
            true,
            true,
            None,
            "",
        );
        assert!(!nav.injection_js.contains(".user-promo"));
        // موقع Shields مطفأة: لا حقن إطلاقًا ولا globals
        // ولا GPC (تحذير عدم الكسر الثاني).
        let nav = integration.navigation(
            "example.com",
            "https://example.com/",
            "false;1;0;1;2;3;false;0;true",
            true,
            true,
            Some(true),
            custom,
        );
        assert_eq!(nav.injection_js, "");
        assert_eq!(nav.gpc_header, None);
        // تجميل Allow: لا محددات مستخدم رغم تفعيل Shields.
        let nav = integration.navigation(
            "example.com",
            "https://example.com/",
            "true;2;0;1;0;3;false;0;true",
            true,
            false,
            None,
            custom,
        );
        assert!(!nav.injection_js.contains(".user-promo"));
        assert_eq!(nav.gpc_header, None);
    }

    #[test]
    fn integration_navigation_large_custom_filters_beyond_64k() {
        // TF-05 جانب التكامل: حقن فلاتر كبيرة يتجاوز
        // بفر المضيف القديم 64KiB أصلًا في هذا المستوى،
        // فالخرج الديناميكي عند FFI هو ما يحمله كاملًا.
        let mut custom = String::new();
        for i in 0..4000 {
            custom.push_str(&format!("example.com##.promo-{i:04}\n"));
        }
        let mut integration = Integration::new();
        let nav = integration.navigation(
            "example.com",
            "https://example.com/",
            "true;1;0;1;2;3;false;0;true",
            true,
            true,
            None,
            &custom,
        );
        assert!(
            nav.injection_js.len() > 65_536,
            "{}",
            nav.injection_js.len()
        );
        assert!(nav.injection_js.contains(".promo-3999"));
    }

    #[test]
    fn integration_history_bare_urls_expand_beyond_old_margin() {
        // TF-06 جانب التكامل: تطبيع أسطر الرابط-وحده
        // يمدد الخرج بأكثر من هامش بفر المضيف القديم
        // (الداخل+1024)، والقصّ نفسه لا يفقد سطرًا مع
        // pref للأبد ولا يبقي قديمًا مع pref 90.
        let mut text = String::new();
        for i in 0..500 {
            text.push_str(&format!("https://bare-{i}.test/\n"));
        }
        let now = 1_800_000_000i64;
        let mut integration = Integration::new();
        let (out, pruned) = integration.prune_history_text(&text, now, -1);
        assert_eq!(pruned, 0);
        assert!(
            out.len() > text.len() + 1024,
            "{} vs {}",
            out.len(),
            text.len()
        );
        assert_eq!(out.lines().count(), 500);
        // رابط-وحده بلا وقت = قديم عند الاحتفاظ المحدود.
        let (out, pruned) = integration.prune_history_text(&text, now, 90);
        assert_eq!(pruned, 500);
        assert!(out.is_empty());
    }

    #[test]
    fn integration_new_tab_syncs_host_counter() {
        let mut integration = Integration::new();
        let (bg, views) = integration.new_tab(41, 3, 1_000_000);
        assert!(bg < 4);
        assert_eq!(views, 42);
        let (_bg, views) = integration.new_tab(views, bg, 2_000_000);
        assert_eq!(views, 43);
    }

    #[test]
    fn integration_download_iptc_gate_strips_then_ready() {
        let dir = std::env::temp_dir().join(format!("onyx-team7-int-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let photo = dir.join("photo.jpg");
        std::fs::write(&photo, jpeg_with_iptc()).unwrap();
        let mut integration = Integration::new();
        let outcome = integration.download_complete(
            dir.to_str().unwrap(),
            7,
            "https://example.com/photo.jpg",
            "photo.jpg",
            photo.to_str().unwrap(),
        );
        assert_eq!(outcome, DownloadGateOutcome::ReadyAfterStripping);
        assert!(outcome.may_announce_complete());
        let bytes = std::fs::read(&photo).unwrap();
        assert!(!bytes.windows(4).any(|w| w == b"Exif"));
        assert!(!bytes.windows(9).any(|w| w == b"Photoshop"));
        assert!(bytes.windows(4).any(|w| w == b"JFIF"));
        assert!(bytes.ends_with(&[0xFF, 0xD9]));
        // غير صورة: بوابة جاهزة بلا تجريد ولا مساس.
        let doc = dir.join("doc.pdf");
        std::fs::write(&doc, b"%PDF-fake").unwrap();
        assert_eq!(
            integration.download_complete(
                dir.to_str().unwrap(),
                8,
                "https://example.com/doc.pdf",
                "doc.pdf",
                doc.to_str().unwrap(),
            ),
            DownloadGateOutcome::Ready
        );
        assert_eq!(std::fs::read(&doc).unwrap(), b"%PDF-fake");
        // صورة بلا بيانات: إتمام معلن بلا ادعاء تجريد.
        let clean = dir.join("clean.png");
        let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
        png.extend(png_chunk(b"IHDR", &[0; 13]));
        png.extend(png_chunk(b"IEND", &[]));
        std::fs::write(&clean, &png).unwrap();
        assert_eq!(
            integration.download_complete(
                dir.to_str().unwrap(),
                9,
                "https://example.com/clean.png",
                "clean.png",
                clean.to_str().unwrap(),
            ),
            DownloadGateOutcome::ReadyStripNoopOrFailed
        );
        assert_eq!(std::fs::read(&clean).unwrap(), png);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn integration_strip_jpeg_png_and_malformed() {
        let (out, removed) = strip_image_metadata(&jpeg_with_iptc()).unwrap();
        assert!(removed);
        assert!(!out.windows(4).any(|w| w == b"Exif"));
        let (out, removed) = strip_image_metadata(&png_with_text()).unwrap();
        assert!(removed);
        assert!(!out.windows(11).any(|w| w == b"secret-meta"));
        assert!(out.windows(4).any(|w| w == b"IDAT"));
        // فاسد/غير صورة: لا ناتج فلا كتابة فوق الملف.
        assert_eq!(strip_image_metadata(b"not an image"), None);
        assert_eq!(strip_image_metadata(&[0xFF, 0xD8, 0xFF, 0xE1, 0x00]), None);
        assert_eq!(strip_image_metadata(b"\x89PNG\r\n\x1a\n\x00\x00"), None);
        assert!(is_supported_image_path("A.JPG"));
        assert!(!is_supported_image_path("a.jpg.exe"));
    }

    #[test]
    fn integration_history_prune_and_services_rows() {
        let mut integration = Integration::new();
        let now = 1_800_000_000i64;
        let old = now - 200 * 86_400;
        let text = format!("{old}\thttps://old.test/\told\n{now}\thttps://new.test/\tnew\n");
        let (out, pruned) = integration.prune_history_text(&text, now, 90);
        assert_eq!(pruned, 1);
        assert!(out.contains("new.test") && !out.contains("old.test"));
        assert!(out.ends_with('\n'));
        let (out, pruned) = integration.prune_history_text(&text, now, -1);
        assert_eq!(pruned, 0);
        assert!(out.contains("old.test"));

        // خدمات: 16 صفًا، الافتراضي NotConfigured صراحة،
        // ووجهة Brave مرفوضة تبقى NotConfigured، ووجهة
        // محلية صالحة ReadyLocal بلا ادعاء نشر.
        let rows = integration.configure_services("", "");
        assert_eq!(rows.len(), 16);
        assert!(rows.iter().all(|r| r.gate == Gate::NotConfigured));
        let rows =
            integration.configure_services("https://translate.brave.com", "http://localhost:9");
        let translate = rows
            .iter()
            .find(|r| r.service == ServiceId::Translate)
            .unwrap();
        assert_eq!(translate.gate, Gate::NotConfigured);
        let leo = rows.iter().find(|r| r.service == ServiceId::Leo).unwrap();
        assert_eq!(leo.gate, Gate::ReadyLocal);
        let tsv = services_rows_tsv(&rows);
        assert_eq!(tsv.lines().count(), 16);
        assert!(tsv.contains("NeedsOwnService"));
    }

    #[test]
    fn integration_retained_history_pages_helpers() {
        let dir = std::env::temp_dir().join(format!("onyx-team7-hist-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let now = now_unix();
        let old = now - 200 * 86_400;
        std::fs::write(
            dir.join("history.txt"),
            format!("{old}\thttps://old.test/\told\n{now}\thttps://new.test/\tnew\n"),
        )
        .unwrap();
        std::fs::write(dir.join("profile.txt"), "brave.history.retention_days=90\n").unwrap();
        let store = load_history_retained(&dir);
        assert_eq!(store.records.len(), 1);
        assert_eq!(store.records[0].url, "https://new.test/");
        // «للأبد» من pref البروفايل لا يقصّ.
        std::fs::write(dir.join("profile.txt"), "brave.history.retention_days=-1\n").unwrap();
        assert_eq!(load_history_retained(&dir).records.len(), 2);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
