//! TEAM7-INTEGRATION — وحدة التكامل الواحدة التي تغلق
//! TEAM7-HOST-01 وTEAM7-SVC-HOST-01
//! (`docs/TEAM7-INTEGRATION-AR.md`): تملك [`LinkRuntime`]
//! (جسور LINK-04 بمستدعين تشغيليين داخل shell) مع
//! [`OwnServices`] (مقابلات خدماتنا الخمس عشرة وبواباتها،
//! SPEC بندا 25/26)، ويستدعيها فعليًا:
//!
//! - المضيفان الحيان C++ (`stage6_host.cc`/`stage7_host.cc`)
//!   عبر FFI في `ffi.rs`: تنقّل/حقن، تبويب جديد، بوابة
//!   إتمام تنزيل مع تجريد IPTC محلي، قصّ احتفاظ التاريخ،
//!   وصفوف خدمات TSV لملخص إقلاع صريح البوابات.
//! - صفحة `onyx://services` في `pages_stage7.rs` وملخص
//!   إقلاع المضيفين يقرآن التهيئة نفسها (TEAM10:
//!   وجهات الخمس عشرة + قرارات صريحة + `PageModel`)
//!   فبوابتاهما واحدة.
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
//! `BlockedStrippingStarted` يُجرَّد الملف محليًا
//! بالتنفيذ الآمن من الروابط في `stage7_core` (TF-07؛
//! JPEG: مقاطع APP1/APP13؛ PNG: قطع النص/EXIF) ثم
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

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::Path;

use onyx_rust_services::shell_bridge::{
    decision_config_key, endpoint_config_key, shell_gate, OwnServices, PageModel, Surface,
    SurfaceRow,
};
use onyx_rust_services::{Endpoint, Gate, ServiceId};

use crate::data_stage4::{
    DownloadCompletion, DownloadRecord, DownloadState, HistoryStore, LifetimeExpiry,
    PermissionStore, SitePermission, ASK_WIDEVINE_INSTALL_DEFAULT, ASK_WIDEVINE_INSTALL_PREF,
    WIDEVINE_OPTED_IN_PREF,
};
use crate::host_surfaces::{
    ComponentScheduleOutcome, ComponentTickOutcome, ComponentUpdateInputs, DrmOutcome,
    DrmPromptAnswer, HostGate, HostPendingCounts, HostSurfaces, MalwareOutcome, PdfPreviewOutcome,
    PrivatePrefOutcome, PsstPageOutcome, ThreatOutcome, WalletOutcome,
};
use crate::link_bridges::{LinkRuntime, NavigationOutcome, ThreatAction};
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

/// سقف شواهد إتمام التنزيلات (TF-08): بصمات مختصرة
/// فقط، بلا رابط/اسم/مسار يبقى في الذاكرة.
const MAX_COMPLETED_DOWNLOAD_TOMBSTONES: usize = 256;

/// وحدة التكامل الواحدة: LinkRuntime + OwnServices +
/// خريطة تنزيلات المضيف الحية إلى فهارس LinkRuntime.
pub struct Integration {
    link: LinkRuntime,
    services: OwnServices,
    /// TEAM9: أسطح المضيف التسعة (TEAM8) موصّلة هنا:
    /// أحداث المضيف/الصفحة تدخل عبر دوال `host_*`
    /// أدناه، وآثارها على القرص (prefs/إضافات/أذونات)
    /// تُطبَّق في الوحدة نفسها، وصفحة
    /// `onyx://host-surfaces` تقرأ لقطتها وتحسم
    /// المعلّق. بوابات الخدمة الخارجية تبقى صريحة
    /// (`NeedsOwnService`) بلا محاكاة.
    host: HostSurfaces,
    /// بصمة ملف قواعد PSST المحلي المحمّلة (حجم+mtime)
    /// حتى لا يُعاد تحميلها مع كل تنقّل ولا تبقى قديمة.
    psst_rules_stamp: Option<(u64, i64)>,
    /// (مجلد بروفايل، معرّف تنزيل المضيف) ← فهرس في
    /// مدير تنزيلات LinkRuntime. المجلد جزء المفتاح حتى
    /// لا تختلط تنزيلات خاصة بعادية بنفس المعرّف.
    download_index: HashMap<(String, u32), usize>,
    /// TF-08: بصمات (بروفايل+معرّف سجل فريد+رابط)
    /// لتنزيلات أُعلن إتمامها وحُذفت صفوفها من المدير،
    /// فإعلان CEF المكرر يرجع جاهزًا بلا إعادة تجريد/
    /// إعلان، وبلا بقاء بيانات التنزيل نفسها. الأقدم
    /// يخرج فوق السقف؛ معرّف سجل جديد لتنزيل جديد من
    /// الرابط نفسه لا يصطدم بشاهد قديم.
    completed_tombstones: HashSet<u64>,
    completed_order: VecDeque<u64>,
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
            host: HostSurfaces::new(),
            psst_rules_stamp: None,
            download_index: HashMap::new(),
            completed_tombstones: HashSet::new(),
            completed_order: VecDeque::new(),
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
        let mut outcome = self.link.on_navigation(host, url, gpc_policy, false);
        // TEAM9: جسر أحداث صفحة لأسطح المضيف يُلحق
        // بحقن التنقّل نفسه (موقع Shields مطفأة رجع
        // فارغًا أعلاه فلا جسر فيه إطلاقًا). يلفّ
        // `requestMediaKeySystemAccess` الحقيقي وطلب
        // حسابات `window.ethereum` إن وُجد مزوّد،
        // ويبلّغ المضيف عبر console بعلامة صريحة
        // يلتقطها `OnConsoleMessage`؛ لا يحجب النداء
        // الأصلي ولا يخترع مزوّد محفظة غير موجود.
        outcome.injection_js.push_str(HOST_EVENT_BRIDGE_JS);
        outcome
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

    /// بصمة شاهد إتمام (TF-08) بلا الاحتفاظ بالبيانات.
    fn completed_tombstone(profile_dir: &str, host_download_id: u32, url: &str) -> u64 {
        use std::collections::hash_map::DefaultHasher;
        use std::hash::{Hash, Hasher};
        let mut h = DefaultHasher::new();
        profile_dir.hash(&mut h);
        host_download_id.hash(&mut h);
        url.hash(&mut h);
        h.finish()
    }

    /// TF-08: بعد إعلان إتمام، احذف صفوف المنتهية فعليًا
    /// حين لا خريطة فهارس حية قد تنكسر، وسجّل شاهدًا
    /// مختصرًا حتى لا يعيد إعلان مكرر التجريد/الإعلان.
    fn finish_download(&mut self, key: &(String, u32), url: &str) {
        self.download_index.remove(key);
        if key.1 != 0 {
            let tomb = Self::completed_tombstone(&key.0, key.1, url);
            if self.completed_tombstones.insert(tomb) {
                self.completed_order.push_back(tomb);
                while self.completed_order.len() > MAX_COMPLETED_DOWNLOAD_TOMBSTONES {
                    if let Some(old) = self.completed_order.pop_front() {
                        self.completed_tombstones.remove(&old);
                    }
                }
            }
        }
        if self.download_index.is_empty() {
            self.link.prune_finished_downloads();
        }
    }

    /// بوابة إتمام تنزيل أعلن المضيف اكتماله في CEF:
    /// لا يمر الإعلان إلا عبر `on_download_complete`،
    /// وصورة مدعومة تُجرَّد محليًا عند
    /// `BlockedStrippingStarted` ثم يُرد بـ
    /// `on_iptc_stripped` قبل أي إعلان إتمام.
    /// TF-07: التجريد الحي بالتنفيذ الآمن من الروابط
    /// (`stage7_core::strip_image_metadata_file_safe`)؛
    /// `Stripped` وحده نجاح، والرفض/الفشل/غياب البيانات
    /// إتمام معلن بلا ادعاء تجريد كما كان.
    /// TF-08: إعلان مكرر لتنزيل أُعلن وحُذف صفه يرجع
    /// `Ready` خاملًا بشاهده، بلا سجل جديد ولا تجريد ثانٍ.
    pub fn download_complete(
        &mut self,
        profile_dir: &str,
        host_download_id: u32,
        url: &str,
        file_name: &str,
        full_path: &str,
    ) -> DownloadGateOutcome {
        let key = (profile_dir.to_string(), host_download_id);
        if host_download_id != 0
            && !self.download_index.contains_key(&key)
            && self
                .completed_tombstones
                .contains(&Self::completed_tombstone(
                    profile_dir,
                    host_download_id,
                    url,
                ))
        {
            return DownloadGateOutcome::Ready;
        }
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
                self.finish_download(&key, url);
                DownloadGateOutcome::Ready
            }
            Some(DownloadCompletion::BlockedStrippingStarted) => {
                let stripped = matches!(
                    crate::stage7_core::strip_image_metadata_file_safe(Path::new(full_path)),
                    crate::stage7_core::IptcStripOutcome::Stripped
                );
                match self.link.on_iptc_stripped(idx, stripped, true) {
                    Some(DownloadCompletion::Ready) => {
                        self.finish_download(&key, url);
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
                // None: سجل ليس جارٍ أو فهرس فاسد — لا
                // إعلان إتمام جديد هنا. الإعلان المكرر
                // الصحيح يلتقطه شاهد TF-08 أعلاه قبل إنشاء
                // أي سجل.
                DownloadGateOutcome::BlockedUpstreamNotReady
            }
        }
    }

    /// TF-08 خطاف حد البروفايل: عزل حالة التكامل
    /// العابرة عند إغلاق نافذة خاصة/تبديل بروفايل
    /// (يستدعيه المضيفان عبر FFI عند تدمير نافذة
    /// خاصة). حالة LinkRuntime وخريطة التنزيلات
    /// وتهيئة الخدمات ترجع لافتراضها؛ شواهد الإتمام
    /// المختصرة تبقى بسقفها حتى لا يُعاد تجريد تنزيل
    /// أُعلن قبل العزل. ما يحتاجه الحدث التالي يعاد
    /// مزامنته من المضيف/القرص كما تصميم التكامل
    /// (فلاتر/إعدادات موقع عند التنقّل، عدّادات عند
    /// تبويب جديد، قرارات خدمات من `stage7.txt`).
    pub fn reset_transient_state(&mut self) {
        self.link.reset_transient_state();
        self.download_index.clear();
        self.services = OwnServices::new();
        // TEAM9: أسطح المضيف عند حد البروفايل نفسه:
        // قيم prefs جلسة الخاصة تموت هنا، ومعلّق
        // أصل خاص لا يبقى لبروفايل لاحق. مجدول
        // المكوّنات يعاد جدولته من نبضة المضيف
        // التالية (`NotScheduled` عندها).
        let _ = self.host.on_private_session_close();
        self.host = HostSurfaces::new();
        self.psst_rules_stamp = None;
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
        // TF-08: تسلسل ومسح في نداء واحد فلا يبقى تاريخ
        // آخر قصّ (ومنه خاص) في ذاكرة العملية حتى قصّ تالٍ.
        let serialized = self.link.serialize_history_and_clear();
        let out = if serialized.is_empty() {
            String::new()
        } else {
            format!("{serialized}\n")
        };
        (out, pruned)
    }

    /// تهيئة مقابلات الخدمات من بروفايل على القرص
    /// (TEAM10-PAGEMODEL): وجهة كل خدمة من الخمس عشرة
    /// (`service_<key>_endpoint`، أصل فقط بلا مسار/
    /// اعتماد/استعلام) مع سقوط لأصل وجهتي الجلب
    /// القديمتين للترجمة/المساعد حتى لا تنكسر بوابة
    /// بروفايل قائم، وقرارات صريحة
    /// (`service_<key>_enabled/consent`، `"1"` وحدها
    /// نعم) عبر `rows_with_endpoints` — باستثناء
    /// افتراضيات الأصل لSync/P3A (TEAM12: P3A مفعّل
    /// بغياب القيمة و`"0"` وحدها إطفاء، وSync مطفأ
    /// حتى بدء/انضمام، وبلا موافقة ثانية لأيٍّ
    /// منهما). لا تفعيل جماعي ولا موافقة مستنتجة من
    /// وجهة لغيرهما: وجهة بلا قرار =
    /// `DisabledByDecision`، وتفعيل بلا موافقة =
    /// `NeedsConsent`، ووجهة Brave/فاسدة تسقط لغير
    /// مهيأة صراحة ولو مع القرارين. حالة محلية
    /// قابلة للحسم من المستخدم تُرطَّب من قراراتها
    /// الصريحة المحفوظة فقط: اشتراك أخبار محلي
    /// (`service_news_local_opt_in=1` أو مصادر RSS
    /// أضافها المستخدم بنفسه) واتفاق أول استعمال
    /// للمساعد (`service_assistant_agreement=1`)؛
    /// لا يُستنتج أيٌّ منهما من التفعيل/الموافقة
    /// الخادمية. بقية العوائق المحلية (إنتروبيا حساب/
    /// مكالمات، مفتاح PSST، عميل Tor)
    /// تبقى كما في `PageModel` صراحة.
    fn configure_services_for_dir(&mut self, dir: &Path) {
        self.services
            .rows_with_endpoints(&|id| service_endpoint_for_dir(dir, id), &|id| {
                // TEAM12: افتراضيات الأصل لSync/P3A
                // (P3A مفعّل بغياب القيمة، بلا موافقة
                // ثانية لأيٍّ منهما) من مساعد الجسر وحده.
                onyx_rust_services::shell_bridge::decision_from_config_values_for(
                    id,
                    &stage7_config_get(dir, &decision_config_key(id, false)),
                    &stage7_config_get(dir, &decision_config_key(id, true)),
                )
            });
        let feeds = std::fs::read_to_string(dir.join("news-feeds.txt")).unwrap_or_default();
        self.services.news.opted_in = stage7_config_get(dir, "service_news_local_opt_in") == "1"
            || feeds.lines().any(|l| !l.trim().is_empty());
        self.services.assistant.agreement_accepted =
            stage7_config_get(dir, "service_assistant_agreement") == "1";
    }

    /// صفوف خدمات بروفايل لملخص إقلاع المضيفين:
    /// التهيئة نفسها التي تقرأها صفحة `onyx://services`
    /// فبوابة الملخص هي بوابة الصفحة لا مسارًا موازيًا.
    pub fn services_rows_for_dir(&mut self, dir: &Path) -> Vec<SurfaceRow> {
        self.configure_services_for_dir(dir);
        self.services.rows()
    }

    /// نماذج صفحات الخمس عشرة لبروفايل على القرص
    /// (TEAM10): ما ترسمه صفحة الخدمات وصفحات
    /// الخدمات المخصصة حرفيًا، ببوابة وجاهزية خادم/
    /// محلي وعائق صريح لكل خدمة.
    pub fn page_models_for_dir(&mut self, dir: &Path) -> Vec<PageModel> {
        self.configure_services_for_dir(dir);
        self.services.page_models()
    }
    // ---------- TEAM9: أسطح المضيف التسعة حية ----------

    pub fn host_pending_counts(&self) -> HostPendingCounts {
        self.host.pending_counts()
    }

    /// لقطة المعلّق لصفحة `onyx://host-surfaces`.
    pub fn host_snapshot(&self) -> HostSnapshot {
        HostSnapshot {
            counts: self.host.pending_counts(),
            drm_prompts: self.host.pending_drm_prompts(),
            wallet_requests: self.host.pending_wallet_requests(),
            threat_warnings: self.host.pending_threat_warnings(),
            extension_notices: self.host.pending_extension_notices(),
            permissions: self.host.active_permissions(),
            pdf_previews: self.host.pdf_previews(),
            psst_pending: self.host.pending_psst_steps(),
            session_pref_names: self.host.private_session_pref_names(),
        }
    }

    /// حدث DRM من صفحة (جسر `requestMediaKeySystemAccess`
    /// في حقن التنقّل): prefs الموافقة تُقرأ من
    /// `profile.txt` بأسماء الجسر المترجمة وافتراضاتها،
    /// والقرار من `HostSurfaces`. تفعيل CDM نفسه بوابة
    /// مقابلنا (`NeedsOwnService`) لا محاكاة تشغيل.
    pub fn host_drm_request(&mut self, dir: &Path, origin: &str) -> DrmOutcome {
        let opted_in = profile_pref_bool(dir, WIDEVINE_OPTED_IN_PREF, false);
        let ask = profile_pref_bool(dir, ASK_WIDEVINE_INSTALL_PREF, ASK_WIDEVINE_INSTALL_DEFAULT);
        self.host.on_drm_request(
            &self.link,
            origin,
            onyx_rust_media::bounds::BuildFlags {
                is_linux: cfg!(target_os = "linux"),
                is_android: false,
                arch_cpu_x86_64: cfg!(target_arch = "x86_64"),
                enable_widevine_cdm_component: true,
                bundle_widevine_cdm: false,
            },
            opted_in,
            ask,
            true,
        )
    }

    /// حسم طلب موافقة DRM من صفحة المضيف: كتابات prefs
    /// تُطبَّق على `profile.txt` فعلًا (بقية الأسطر
    /// محفوظة)، ويُرجع عدد الكتابات المطبقة.
    pub fn host_resolve_drm(
        &mut self,
        dir: &Path,
        prompt_id: u64,
        answer: DrmPromptAnswer,
    ) -> Option<(String, HostGate, usize)> {
        let resolution = self.host.resolve_drm_prompt(prompt_id, answer)?;
        let writes: Vec<(String, String)> = resolution
            .pref_writes
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        let applied = profile_pref_set_many(dir, &writes);
        Some((resolution.origin, resolution.gate, applied))
    }

    /// معاينة PDF: المضيف يطلبها عند تنقّل لملف PDF أو
    /// من قائمة الطباعة؛ الحجم بحساب media المترجم
    /// والرسم النقطي بوابة مضيف صريحة في النتيجة.
    pub fn host_pdf_preview(&mut self, url: &str, w: f32, h: f32) -> PdfPreviewOutcome {
        self.host.on_pdf_preview(&self.link, url, w, h)
    }

    /// حكم تهديد وصل المضيف (تنزيل خطير الامتداد اليوم
    /// بلا مصدر حكم = `Unknown` تحذير لا آمن؛ مصدر
    /// الحكم خدمة مقابلنا لم تقم).
    pub fn host_threat_report(
        &mut self,
        subject: &str,
        safety_net_threats: &[i32],
        safe_browsing_threat_type: i32,
    ) -> ThreatOutcome {
        self.host.on_threat_report(
            &self.link,
            subject,
            safety_net_threats,
            safe_browsing_threat_type,
        )
    }
    pub fn host_ack_threat(&mut self, warning_id: u64) -> bool {
        self.host.acknowledge_threat_warning(warning_id)
    }

    /// طلب محفظة من موقع: الأصل والحسابات المقبولة
    /// بقراري الجسر؛ المقبول يعلَّق لصفحة المضيف.
    /// مزوّد `window.ethereum` غير محقون بعد (بوابة
    /// صريحة في الصفحة)، فمصدر الحدث اليوم جسر الصفحة
    /// إن وُجد مزوّد ونموذج صفحة المضيف اليدوي.
    pub fn host_wallet_request(&mut self, origin: &str, accounts: &[String]) -> WalletOutcome {
        self.host
            .on_wallet_origin_request(&self.link, origin, accounts)
    }
    pub fn host_resolve_wallet(
        &mut self,
        request_id: u64,
        approved: bool,
    ) -> Option<(String, bool)> {
        self.host.resolve_wallet_request(request_id, approved)
    }

    /// منح إذن بعمر من نافذة إذن المضيف (سماح مرة =
    /// خيار 0 حتى إغلاق الصفحة، سماح وحفظ = 3 للأبد).
    pub fn host_permission_grant(
        &mut self,
        origin: &str,
        permission_key: &str,
        lifetime_option_index: usize,
        now_unix: i64,
    ) -> Option<LifetimeExpiry> {
        let permission = SitePermission::from_key(permission_key)?;
        let origin = crate::data_stage4::normalize_permission_origin(origin);
        self.host
            .on_permission_grant(&origin, permission, lifetime_option_index, now_unix)
            .map(|o| o.expiry)
    }

    /// مسح أذونات منتهية بوقتها وإزالة قواعدها من
    /// `permissions.txt` فعلًا حتى لا تعود عند قرار
    /// تالٍ. الثبات على القرص لانتهاءات مؤقتة يبقى
    /// ذاكريًا (عمود TSV رابع غائب) كما TEAM8.
    pub fn host_permission_sweep(
        &mut self,
        dir: &Path,
        now_unix: i64,
    ) -> Vec<(String, SitePermission)> {
        let removed = self.host.sweep_expired_permissions(now_unix);
        if !removed.is_empty() {
            let text = std::fs::read_to_string(dir.join("permissions.txt")).unwrap_or_default();
            let mut store = PermissionStore::parse(&text);
            store
                .rules
                .retain(|(origin, perm, _)| !removed.iter().any(|(o, p)| o == origin && p == perm));
            let _ =
                crate::stage6_core::write_atomic(&dir.join("permissions.txt"), &store.serialize());
        }
        removed
    }

    /// إغلاق تبويب/صفحة: أذونات `PageClose` لأصلها تموت.
    pub fn host_page_close(&mut self, origin: &str) -> usize {
        let origin = crate::data_stage4::normalize_permission_origin(origin);
        self.host.on_page_close(&origin)
    }

    /// قائمة إضافات خبيثة محلية (`extension-blocklist.txt`
    /// في مجلد البروفايل، معرّف بسطر): غيابها بوابة
    /// خدمة مقابلنا بلا مسح ولا لمس؛ حضورها مسح مترجم
    /// فوق سجل إضافات القرص نفسه وكتابة التعطيل في
    /// `extensions.txt` فعلًا وإشعارات معلّقة للصفحة.
    pub fn host_extension_blocklist(&mut self, dir: &Path, channel: &str) -> MalwareOutcome {
        let list_path = dir.join("extension-blocklist.txt");
        let Ok(text) = std::fs::read_to_string(&list_path) else {
            return self.host.on_extension_blocklist_update(
                &mut self.link,
                false,
                true,
                &[],
                channel,
            );
        };
        let ids: Vec<String> = text
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
            .map(str::to_string)
            .collect();
        *self.link.extensions_mut() = crate::pages_stage45::load_extensions(dir);
        let outcome =
            self.host
                .on_extension_blocklist_update(&mut self.link, true, true, &ids, channel);
        if !outcome.disabled_ids.is_empty() {
            let serialized = self.link.extensions_mut().serialize();
            let text = if serialized.is_empty() {
                String::new()
            } else {
                format!("{serialized}\n")
            };
            let _ = crate::stage6_core::write_atomic(&dir.join("extensions.txt"), &text);
        }
        outcome
    }
    pub fn host_ack_extension_notice(&mut self, extension_id: &str) -> bool {
        self.host.acknowledge_extension_notice(extension_id)
    }

    /// جدولة مكوّنات من مؤقّت المضيف؛ الفترة من
    /// المضيف (عندنا) والجلب عند الاستحقاق مقابلنا.
    pub fn host_component_schedule(
        &mut self,
        now_unix: i64,
        interval_secs: i64,
        inputs: ComponentUpdateInputs,
    ) -> ComponentScheduleOutcome {
        self.host
            .schedule_component_update(&self.link, now_unix, interval_secs, inputs)
    }
    pub fn host_component_tick(
        &mut self,
        now_unix: i64,
        inputs: ComponentUpdateInputs,
    ) -> ComponentTickOutcome {
        self.host
            .on_component_update_tick(&self.link, now_unix, inputs)
    }

    /// كتابة pref من نافذة خاصة: الثابت بقائمة الكريت
    /// يُصرَّف ويُكتب في `profile.txt` البروفايل
    /// العادية فعلًا، وغيره قيمة جلسة ذاكرية تموت
    /// بإغلاق الخاصة. يُرجع (النتيجة، كتابات مطبقة).
    pub fn host_private_pref_write(
        &mut self,
        normal_dir: &Path,
        pref_name: &str,
        value: &str,
    ) -> (PrivatePrefOutcome, usize) {
        let outcome = self
            .host
            .on_private_pref_write(&self.link, pref_name, value);
        let drained = self.host.drain_persistent_pref_writes();
        let applied = if drained.is_empty() {
            0
        } else {
            profile_pref_set_many(normal_dir, &drained)
        };
        (outcome, applied)
    }

    /// صفحة وصلت: قواعد PSST من ملف محلي
    /// (`psst-rules.json`) وسكربتات مكوّن محلي
    /// (`psst-component/`) في مجلد البروفايل؛ غياب
    /// القواعد بوابة خدمة مقابلنا صريحة (تحديث
    /// المكوّن لم يقم) لا «لا قواعد» صامتة. الخطوات
    /// الجديدة ينفذها المضيف في الصفحة ثم يعترف.
    pub fn host_psst_page(&mut self, dir: &Path, url: &str) -> PsstPageOutcome {
        let rules_path = dir.join("psst-rules.json");
        let stamp = std::fs::metadata(&rules_path).ok().map(|m| {
            let mtime = m
                .modified()
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_secs() as i64)
                .unwrap_or(0);
            (m.len(), mtime)
        });
        match stamp {
            None => {
                if self.psst_rules_stamp.is_some() {
                    self.link.linked_mut().on_psst_rules_loaded("");
                    self.psst_rules_stamp = None;
                }
                let mut outcome =
                    self.host
                        .on_psst_page(&mut self.link, url, &dir.join("psst-component"));
                outcome.gate = HostGate::NeedsOwnService;
                outcome
            }
            Some(stamp) => {
                if self.psst_rules_stamp != Some(stamp) {
                    let text = std::fs::read_to_string(&rules_path).unwrap_or_default();
                    self.link.linked_mut().on_psst_rules_loaded(&text);
                    self.psst_rules_stamp = Some(stamp);
                }
                self.host
                    .on_psst_page(&mut self.link, url, &dir.join("psst-component"))
            }
        }
    }
    pub fn host_ack_psst(&mut self, url: &str, rule_name: &str, version: i32) -> bool {
        self.host
            .acknowledge_psst_execution(url, rule_name, version)
    }
}

/// لقطة أسطح المضيف لصفحتها الداخلية.
pub struct HostSnapshot {
    pub counts: HostPendingCounts,
    pub drm_prompts: Vec<(u64, String)>,
    pub wallet_requests: Vec<(u64, String)>,
    pub threat_warnings: Vec<(u64, String, ThreatAction)>,
    pub extension_notices: Vec<crate::host_surfaces::ExtensionNotice>,
    pub permissions: Vec<(String, SitePermission, LifetimeExpiry)>,
    pub pdf_previews: Vec<(String, (i32, i32))>,
    pub psst_pending: Vec<(String, String, i32)>,
    pub session_pref_names: Vec<String>,
}

/// اسم بوابة سطح مضيف ثابت لFFI/سجل/صفحة.
pub fn host_gate_label(gate: HostGate) -> &'static str {
    match gate {
        HostGate::PendingHost => "PendingHost",
        HostGate::NeedsOwnService => "NeedsOwnService",
        HostGate::BlockedByDecision => "BlockedByDecision",
    }
}

/// قراءة pref بوليانية من `profile.txt`؛ غياب/فساد =
/// الافتراضي الممرر (افتراض الجسر نفسه عند المستدعي).
fn profile_pref_bool(dir: &Path, key: &str, default: bool) -> bool {
    let text = std::fs::read_to_string(dir.join("profile.txt")).unwrap_or_default();
    for line in text.lines() {
        if let Some((k, v)) = line.split_once('=') {
            if k == key {
                return match v.trim() {
                    "true" => true,
                    "false" => false,
                    _ => default,
                };
            }
        }
    }
    default
}

/// كتابة prefs في `profile.txt` مع حفظ بقية الأسطر
/// حرفيًا (المضيف يحفظ الأسطر المجهولة عند حفظه،
/// فلا تضيع كتاباتنا ولا نمسح إعداداته). مفتاح/قيمة
/// بسطر أو تاب تُرفض. يُرجع عدد الكتابات المطبقة.
fn profile_pref_set_many(dir: &Path, writes: &[(String, String)]) -> usize {
    let valid: Vec<&(String, String)> = writes
        .iter()
        .filter(|(k, v)| {
            !k.is_empty() && !k.contains(['=', '\n', '\r', '\t']) && !v.contains(['\n', '\r', '\t'])
        })
        .collect();
    if valid.is_empty() || dir.as_os_str().is_empty() {
        return 0;
    }
    let path = dir.join("profile.txt");
    let text = std::fs::read_to_string(&path).unwrap_or_default();
    let mut lines: Vec<String> = text
        .lines()
        .filter(|line| {
            let key = line.split('=').next().unwrap_or("");
            !valid.iter().any(|(k, _)| k == key)
        })
        .map(str::to_string)
        .collect();
    for (k, v) in &valid {
        lines.push(format!("{k}={v}"));
    }
    let out = format!("{}\n", lines.join("\n"));
    if crate::stage6_core::write_atomic(&path, &out).is_ok() {
        valid.len()
    } else {
        0
    }
}

/// جسر أحداث صفحة أسطح المضيف (TEAM9): يلفّ نداءات
/// حقيقية ويبلّغ عبر console بعلامة `ONYX_HOST_EVENT`
/// يلتقطها مضيف stage7 في `OnConsoleMessage` ويمررها
/// لFFI. لا حجب للنداء الأصلي، ولا مزوّد محفظة
/// مخترع، والأصل وحده يُبلَّغ (لا محتوى صفحة).
pub const HOST_EVENT_BRIDGE_JS: &str = r#"
;(function(){try{
 if(window.__onyxHostBridge)return;window.__onyxHostBridge=1;
 var report=function(kind,detail){try{console.log('ONYX_HOST_EVENT\t'+kind+'\t'+
  String(detail||'').replace(/[^a-z0-9.]/g,'').slice(0,64))}catch(e){}};
 if(navigator&&navigator.requestMediaKeySystemAccess&&!navigator.__onyxDrmWrapped){
  var orig=navigator.requestMediaKeySystemAccess.bind(navigator);
  navigator.requestMediaKeySystemAccess=function(keySystem,configs){
   report('drm',String(keySystem).toLowerCase());
   return orig(keySystem,configs);};
  navigator.__onyxDrmWrapped=1;}
 var wrapWallet=function(){try{
  // TEAM11: مزوّدنا المحقون يبلّغ المضيف بنفسه؛
  // اللف هنا لمزوّد إضافة/غيره وحده فلا ازدواج.
  if(window.ethereum&&window.ethereum.request&&!window.ethereum.isOnyxRust&&
     !window.ethereum.__onyxWrapped){
   var oreq=window.ethereum.request.bind(window.ethereum);
   window.ethereum.request=function(args){
    if(args&&(args.method==='eth_requestAccounts'||args.method==='wallet_requestPermissions'))report('wallet');
    return oreq(args);};
   window.ethereum.__onyxWrapped=1;}}catch(e){}};
 wrapWallet();setTimeout(wrapWallet,1000);
}catch(e){}})();
"#;

/// وحدة التكامل العالمية الواحدة لحد FFI والصفحة
/// الداخلية معًا (TEAM9: كانت في ffi.rs وحده فلا
/// تراها صفحة host-surfaces؛ الآن مصدر حالة واحد).
pub fn with_global_integration<R>(f: impl FnOnce(&mut Integration) -> R) -> R {
    static GLOBAL: std::sync::Mutex<Option<Integration>> = std::sync::Mutex::new(None);
    let mut guard = GLOBAL.lock().unwrap_or_else(|e| e.into_inner());
    let integration = guard.get_or_insert_with(Integration::new);
    f(integration)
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

/// أصل رابط خدمة (`scheme://authority`) إن كان صالحًا
/// كوجهة خدمتنا: يمر بـ`Endpoint::parse` نفسه فلا
/// وجهة Brave ولا اعتماد/استعلام ولا http بعيد.
/// مسار رابط الجلب القديم (ترجمة/مساعد) يُسقَط هنا
/// لأن وجهة الخدمة أصل فقط والمسار من طلب الخدمة.
pub fn endpoint_origin(url: &str) -> Option<String> {
    let url = url.trim();
    let (scheme, rest) = url.split_once("://")?;
    let authority = rest.split('/').next().unwrap_or("");
    if authority.is_empty() {
        return None;
    }
    Endpoint::parse(&format!("{scheme}://{authority}"))
        .ok()
        .map(|ep| ep.origin().to_string())
}

/// وجهة خدمة محفوظة في بروفايل (TEAM10): مفتاح
/// `service_<key>_endpoint` أولًا، وللترجمة/المساعد
/// سقوط لأصل وجهة الجلب القديمة
/// (`translate_endpoint`/`leo_endpoint`) إن لم يُضبط
/// المفتاح الجديد بعد. قيمة فاسدة/وجهة Brave ترجع
/// كما هي نصًا فيرفضها سجل التهيئة صراحة
/// (`NotConfigured`) ولا تُخفى؛ العرض في الصفحة
/// لا يعيد طباعة قيمة غير صالحة الشكل.
pub fn service_endpoint_for_dir(dir: &Path, id: ServiceId) -> Option<String> {
    let configured = stage7_config_get(dir, &endpoint_config_key(id));
    let configured = configured.trim();
    if !configured.is_empty() {
        return Some(configured.to_string());
    }
    let legacy = match id {
        ServiceId::Translate => stage7_config_get(dir, "translate_endpoint"),
        ServiceId::Leo => stage7_config_get(dir, "leo_endpoint"),
        _ => return None,
    };
    endpoint_origin(&legacy)
}

/// نماذج صفحات بروفايل بوحدة تكامل طازجة لكل نداء
/// صفحة: حالة القرص مصدر الحقيقة فلا حالة عالمية
/// تتسرب بين بروفايل عادي وخاص (كنمط
/// `load_history_retained`).
pub fn page_models_for_dir(dir: &Path) -> Vec<PageModel> {
    Integration::new().page_models_for_dir(dir)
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

        // TF-08: تاريخ آخر قصّ لا يبقى في الذاكرة بعده.
        assert!(integration.link.history().records.is_empty());

        // TF-10 ملخص الإقلاع: قرارات stage7.txt الصريحة
        // نفسها كما الصفحة. وجهة وحدها لا تفعّل ولا تصنع
        // موافقة، وتفعيل بلا موافقة NeedsConsent،
        // وموافقة فوقه ReadyLocal، وBrave مرفوضة ولو مع
        // القرارين.
        let dir = std::env::temp_dir().join(format!("onyx-tf10-boot-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let write_cfg = |text: &str| std::fs::write(dir.join("stage7.txt"), text).unwrap();
        write_cfg("translate_endpoint=http://localhost:9\nleo_endpoint=http://localhost:9\n");
        let rows = integration.services_rows_for_dir(&dir);
        assert_eq!(rows.len(), 15);
        // P3A وحده مفعّل افتراضيًا كما الأصل (بند 36):
        // بلا وجهة مقابلنا بوابته NotConfigured لا إرسال.
        assert!(rows
            .iter()
            .filter(|r| r.service != ServiceId::P3a)
            .all(|r| r.gate == Gate::DisabledByDecision));
        assert_eq!(
            rows.iter()
                .find(|r| r.service == ServiceId::P3a)
                .unwrap()
                .gate,
            Gate::NotConfigured
        );
        write_cfg("translate_endpoint=http://localhost:9\nservice_translate_enabled=1\n");
        let rows = integration.services_rows_for_dir(&dir);
        let translate = rows
            .iter()
            .find(|r| r.service == ServiceId::Translate)
            .unwrap();
        assert_eq!(translate.gate, Gate::NeedsConsent);
        write_cfg(
            "translate_endpoint=http://localhost:9\nservice_translate_enabled=1\nservice_translate_consent=1\nleo_endpoint=https://leo-ai.brave.app\nservice_assistant_enabled=1\nservice_assistant_consent=1\n",
        );
        let rows = integration.services_rows_for_dir(&dir);
        let translate = rows
            .iter()
            .find(|r| r.service == ServiceId::Translate)
            .unwrap();
        assert_eq!(translate.gate, Gate::ReadyLocal);
        let leo = rows.iter().find(|r| r.service == ServiceId::Leo).unwrap();
        assert_eq!(leo.gate, Gate::NotConfigured);
        let tsv = services_rows_tsv(&rows);
        assert_eq!(tsv.lines().count(), 15);
        assert!(tsv.contains("DisabledByDecision"));
        assert!(tsv.contains("ReadyLocal"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn team10_fifteen_endpoints_and_page_models_for_dir() {
        // TEAM10: وجهة كل خدمة من الخمس عشرة من
        // stage7.txt تصل صفوف الإقلاع ونماذج الصفحات
        // معًا؛ وجهة وحدها مطفأة بقرار، والقراران
        // الصريحان فوقها ReadyLocal، وBrave مرفوضة،
        // وأصل وجهة جلب الترجمة القديمة سقوط قائم.
        let dir = std::env::temp_dir().join(format!("onyx-team10-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut cfg = String::new();
        for id in ServiceId::ALL {
            cfg += &format!("{}=http://127.0.0.1:8443\n", endpoint_config_key(id));
        }
        std::fs::write(dir.join("stage7.txt"), &cfg).unwrap();
        let mut integration = Integration::new();
        let rows = integration.services_rows_for_dir(&dir);
        // وجهة وحدها لا تفعّل — إلا P3A المفعّل افتراضيًا
        // كما الأصل فوجهته الصالحة تجعله ReadyLocal.
        assert!(rows
            .iter()
            .filter(|r| r.service != ServiceId::P3a)
            .all(|r| r.gate == Gate::DisabledByDecision));
        assert_eq!(
            rows.iter()
                .find(|r| r.service == ServiceId::P3a)
                .unwrap()
                .gate,
            Gate::ReadyLocal
        );
        for id in ServiceId::ALL {
            cfg += &format!(
                "{}=1\n{}=1\n",
                decision_config_key(id, false),
                decision_config_key(id, true)
            );
        }
        std::fs::write(dir.join("stage7.txt"), &cfg).unwrap();
        let models = integration.page_models_for_dir(&dir);
        assert_eq!(models.len(), 15);
        assert!(models
            .iter()
            .all(|m| m.gate == Gate::ReadyLocal && m.server_ready));
        let rows = integration.services_rows_for_dir(&dir);
        assert!(rows.iter().all(|r| r.gate == Gate::ReadyLocal));
        // Brave لأي خدمة تسقط وحدها لغير مهيأة.
        let cfg = cfg.replace(
            "service_talk_endpoint=http://127.0.0.1:8443",
            "service_talk_endpoint=https://talk.brave.com",
        );
        std::fs::write(dir.join("stage7.txt"), &cfg).unwrap();
        let models = page_models_for_dir(&dir);
        let talk = models
            .iter()
            .find(|m| m.service == ServiceId::Talk)
            .unwrap();
        assert_eq!(talk.gate, Gate::NotConfigured);
        assert!(!talk.server_ready);
        // سقوط أصل وجهة الجلب القديمة بمسارها.
        std::fs::write(
            dir.join("stage7.txt"),
            "translate_endpoint=http://127.0.0.1:5000/translate\n\
             service_translate_enabled=1\nservice_translate_consent=1\n",
        )
        .unwrap();
        assert_eq!(
            service_endpoint_for_dir(&dir, ServiceId::Translate).as_deref(),
            Some("http://127.0.0.1:5000")
        );
        let models = page_models_for_dir(&dir);
        let translate = models
            .iter()
            .find(|m| m.service == ServiceId::Translate)
            .unwrap();
        assert_eq!(translate.gate, Gate::ReadyLocal);
        assert_eq!(endpoint_origin("https://sync.brave.com/x"), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn tf07_tf08_live_download_symlink_duplicate_and_reset() {
        let dir = std::env::temp_dir().join(format!("onyx-tf78-live-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut integration = Integration::new();
        // TF-07 حي: هدف رابط رمزي لا يُتبع ولا تُجرَّد
        // ضحيته؛ الإتمام معلن بلا ادعاء تجريد.
        #[cfg(unix)]
        {
            let victim = dir.join("victim.jpg");
            std::fs::write(&victim, jpeg_with_iptc()).unwrap();
            let link = dir.join("link.jpg");
            std::os::unix::fs::symlink(&victim, &link).unwrap();
            let outcome = integration.download_complete(
                dir.to_str().unwrap(),
                41,
                "https://example.com/link.jpg",
                "link.jpg",
                link.to_str().unwrap(),
            );
            assert_eq!(outcome, DownloadGateOutcome::ReadyStripNoopOrFailed);
            assert!(std::fs::read(&victim)
                .unwrap()
                .windows(4)
                .any(|w| w == b"Exif"));
        }
        // TF-08: بعد الإتمام حُذف الصف فعليًا (خريطة
        // الفهارس فارغة)، وإعلان مكرر يرجع Ready بلا
        // سجل جديد ولا تجريد ثانٍ حتى لو عادت البيانات
        // للملف بين الإعلانين.
        assert!(integration.link.downloads().items.is_empty());
        let photo = dir.join("photo.jpg");
        std::fs::write(&photo, jpeg_with_iptc()).unwrap();
        assert_eq!(
            integration.download_complete(
                dir.to_str().unwrap(),
                42,
                "https://example.com/photo.jpg",
                "photo.jpg",
                photo.to_str().unwrap(),
            ),
            DownloadGateOutcome::ReadyAfterStripping
        );
        assert!(integration.link.downloads().items.is_empty());
        std::fs::write(&photo, jpeg_with_iptc()).unwrap();
        assert_eq!(
            integration.download_complete(
                dir.to_str().unwrap(),
                42,
                "https://example.com/photo.jpg",
                "photo.jpg",
                photo.to_str().unwrap(),
            ),
            DownloadGateOutcome::Ready
        );
        assert!(std::fs::read(&photo)
            .unwrap()
            .windows(4)
            .any(|w| w == b"Exif"));
        assert!(integration.link.downloads().items.is_empty());
        // تنزيل جديد بمعرّف سجل جديد من الرابط نفسه
        // يُجرَّد فعلًا، فالشاهد لا يحجب عملًا جديدًا.
        assert_eq!(
            integration.download_complete(
                dir.to_str().unwrap(),
                43,
                "https://example.com/photo.jpg",
                "photo.jpg",
                photo.to_str().unwrap(),
            ),
            DownloadGateOutcome::ReadyAfterStripping
        );
        // TF-08 عزل: إعادة الضبط تمسح حالة عابرة
        // (فلاتر/تاريخ) والتنقّل التالي يعيد المزامنة.
        let nav = integration.navigation(
            "example.com",
            "https://example.com/",
            "true;1;0;1;2;3;false;0;true",
            true,
            true,
            None,
            "example.com##.user-promo\n",
        );
        assert!(nav.injection_js.contains(".user-promo"));
        integration.reset_transient_state();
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
        let _ = std::fs::remove_dir_all(&dir);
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
    #[test]
    fn team9_host_surfaces_live_wiring() {
        use crate::host_surfaces::{ComponentUpdateInputs, DrmAction, DrmPromptAnswer, HostGate};
        let dir = std::env::temp_dir().join(format!("onyx-team9-host-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("profile.txt"), "language=ar\n").unwrap();
        let mut integration = Integration::new();

        // DRM: طلب صفحة يعلّق، والحسم يكتب pref فعلًا
        // مع حفظ بقية profile.txt.
        let out = integration.host_drm_request(&dir, "https://video.test");
        let DrmAction::ShowOptInPrompt { prompt_id } = out.action else {
            panic!("expected drm prompt, got {:?}", out.action);
        };
        let (origin, gate, applied) = integration
            .host_resolve_drm(&dir, prompt_id, DrmPromptAnswer::Accept)
            .unwrap();
        assert_eq!(origin, "https://video.test");
        assert_eq!(gate, HostGate::NeedsOwnService);
        assert_eq!(applied, 1);
        let profile = std::fs::read_to_string(dir.join("profile.txt")).unwrap();
        assert!(profile.contains("language=ar"), "{profile}");
        assert!(
            profile.contains("brave.widevine_opted_in=true"),
            "{profile}"
        );
        // موافقة قائمة: الطلب التالي تشغيل ببوابة CDM.
        let out = integration.host_drm_request(&dir, "https://video.test");
        assert_eq!(out.action, DrmAction::PlayPendingCdmActivation);

        // PDF/تهديد/محفظة معلّقة في اللقطة.
        assert!(matches!(
            integration
                .host_pdf_preview("https://a.test/d.pdf", 72.0, 72.0)
                .action,
            crate::host_surfaces::PdfPreviewAction::RenderBitmapPendingHost {
                width: 300,
                height: 300
            }
        ));
        let threat = integration.host_threat_report("https://a.test/x.exe", &[], 999);
        assert_eq!(threat.action, ThreatAction::UnknownNeverSafe);
        assert!(
            integration
                .host_wallet_request("https://example.com", &["example.com".to_string()])
                .accepted
        );
        let snap = integration.host_snapshot();
        assert_eq!(snap.counts.threat_warnings, 1);
        assert_eq!(snap.counts.wallet_requests, 1);
        assert_eq!(snap.pdf_previews.len(), 1);

        // عمر إذن: سماح مرة يموت بإغلاق الصفحة، ومؤقّت
        // منتهٍ يُمسح من permissions.txt فعلًا.
        assert_eq!(
            integration.host_permission_grant("https://a.test", "camera", 0, 100),
            Some(LifetimeExpiry::PageClose)
        );
        assert_eq!(integration.host_page_close("https://a.test"), 1);
        std::fs::write(
            dir.join("permissions.txt"),
            "https://b.test\tcamera\tallow\nhttps://c.test\tcamera\tallow\n",
        )
        .unwrap();
        let timed = integration
            .host_permission_grant("https://b.test", "camera", 1, 100)
            .unwrap();
        let LifetimeExpiry::AtUnix(at) = timed else {
            panic!("timed expiry expected");
        };
        let removed = integration.host_permission_sweep(&dir, at);
        assert_eq!(removed.len(), 1);
        let perms = std::fs::read_to_string(dir.join("permissions.txt")).unwrap();
        assert!(!perms.contains("b.test"), "{perms}");
        assert!(perms.contains("c.test"), "{perms}");

        // قائمة خبيثة غائبة = بوابة خدمة بلا مسح؛
        // حاضرة بلا إضافات = مسح جرى بلا تعطيل.
        let out = integration.host_extension_blocklist(&dir, "stable");
        assert!(!out.sweep_ran);
        assert_eq!(out.gate, HostGate::NeedsOwnService);
        std::fs::write(
            dir.join("extension-blocklist.txt"),
            "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\n",
        )
        .unwrap();
        let out = integration.host_extension_blocklist(&dir, "stable");
        assert!(out.sweep_ran);
        assert!(out.disabled_ids.is_empty());

        // مجدول مكوّنات + prefs خاصة ثابت/جلسة.
        let inputs = ComponentUpdateInputs {
            is_component_update_disabled: false,
            allow_switch_present: false,
            enable_updater: true,
            is_mac: false,
        };
        assert_eq!(
            integration
                .host_component_schedule(1_000, 60, inputs)
                .next_due_unix,
            Some(1_060)
        );
        let persistent = crate::profile::Profile::incognito_persistent_pref_names()[0];
        let (out, applied) = integration.host_private_pref_write(&dir, persistent, "true");
        assert!(out.persists_to_disk);
        assert_eq!(applied, 1);
        let profile = std::fs::read_to_string(dir.join("profile.txt")).unwrap();
        assert!(profile.contains(&format!("{persistent}=true")), "{profile}");
        let (out, applied) = integration.host_private_pref_write(&dir, "onyx.session.only", "1");
        assert!(!out.persists_to_disk);
        assert_eq!(applied, 0);
        assert_eq!(integration.host_snapshot().session_pref_names.len(), 1);
        integration.reset_transient_state();
        assert_eq!(integration.host_pending_counts().drm_prompts, 0);
        assert!(integration.host_snapshot().session_pref_names.is_empty());

        // PSST: غياب قواعد = بوابة خدمة؛ قواعد+مكوّن
        // محلي = خطوة جديدة ثم اعتراف يزيلها.
        let out = integration.host_psst_page(&dir, "https://sub.example.com/");
        assert_eq!(out.gate, HostGate::NeedsOwnService);
        std::fs::write(
            dir.join("psst-rules.json"),
            r#"[{"include":["https://*.example.com/*"],"name":"r1","user_script":"user.js","policy_script":"policy.js","version":3}]"#,
        )
        .unwrap();
        let scripts = dir.join("psst-component/scripts/r1");
        std::fs::create_dir_all(&scripts).unwrap();
        std::fs::write(scripts.join("user.js"), "window.__psst=1;").unwrap();
        std::fs::write(scripts.join("policy.js"), "window.__psstPolicy=1;").unwrap();
        let out = integration.host_psst_page(&dir, "https://sub.example.com/");
        assert_eq!(out.new_steps.len(), 1, "{out:?}");
        assert!(integration.host_ack_psst("https://sub.example.com/", "r1", 3));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn team9_navigation_bridge_js_and_disabled_site() {
        let mut integration = Integration::new();
        let nav = integration.navigation(
            "example.com",
            "https://example.com/",
            "true;1;0;1;2;3;false;0;true",
            true,
            true,
            None,
            "",
        );
        assert!(nav.injection_js.contains("ONYX_HOST_EVENT"));
        assert!(nav.injection_js.contains("requestMediaKeySystemAccess"));
        // موقع Shields مطفأة: لا حقن ولا جسر إطلاقًا.
        let nav = integration.navigation(
            "example.com",
            "https://example.com/",
            "false;1;0;1;2;3;false;0;true",
            true,
            true,
            None,
            "",
        );
        assert!(nav.injection_js.is_empty());
    }
}
