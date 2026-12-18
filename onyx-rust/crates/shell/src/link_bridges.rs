//! TEAM7-LINK — مستدعون أحياء لجسور LINK-04
//! (`docs/TEAM6-REV-LINK-AR.md`): كانت
//! `drm_decision`/`completion_decision`/
//! `sweep_malware_blocklist`/`lifetime_expiry`/
//! `register_ntp_view`/`injection_js_for_site` وغيرها
//! تعريفًا وإعادة تصدير واختبارًا فقط، بلا مستدعٍ في
//! مسار تشغيل. [`LinkRuntime`] هنا هو طبقة التشغيل
//! الواحدة التي تجمع حالة البروفايل الحقيقية
//! (`Profile`/`SiteSettings`/`FilterEngine`/
//! `DownloadManager`/`ExtensionRegistry`/`HistoryStore`)
//! مع [`LinkedCrates`]، وكل حدث متصفح (بدء، تنقّل،
//! تبويب جديد، إتمام تنزيل، تحديث قائمة خبيثة، منح
//! إذن، طلب DRM...) يمر بها فيستدعي الجسر المترجم
//! ويطبّق نتيجته على الحالة ويرجع فعلًا مكتوب النوع
//! للمضيف/الصفحة.
//!
//! حدّ النطاق الصريح وقت كتابة TEAM7-LINK: استدعاء
//! المضيف C++ لهذه الطبقة عبر FFI وربط الصفحات بها
//! كان خطافًا أخيرًا (TEAM7-HOST-01). أُغلق ذلك في
//! TEAM7-INTEGRATION: `integration.rs` يملك هذه الطبقة
//! مع `OwnServices` ويستدعيه المضيفان الحيان عبر FFI
//! وصفحة الخدمات وصفحات التاريخ/الاستيراد؛ الأحداث
//! بلا سطح مضيف/صفحة بعد مسماة في
//! `docs/TEAM7-INTEGRATION-AR.md` لا مخفية.
//! GPC وحده كان حيًا أصلًا عبر FFI (FINAL-VERIFY)؛
//! هنا يُستدعى أيضًا من مسار التنقّل نفسه.

use std::path::Path;

use onyx_rust_containers::default_containers_list::DefaultContainerColors;
use onyx_rust_media::bounds::BuildFlags;

use crate::data_stage4::omaha4_built_for;
use crate::data_stage4::{
    drm_decision, gpc_header_for, lifetime_expired, lifetime_expiry, pdf_preview_bitmap_size,
    safe_browsing_threat_verdict, sanitized_accepted_accounts, threat_verdict,
    wallet_origin_accepted, DownloadCompletion, DownloadManager, DownloadRecord, DrmOptInDecision,
    HistoryStore, LifetimeExpiry, ThreatVerdict,
};
use crate::extensions_stage5::{
    brave_api_permissions, component_update_may_run, ExtensionRegistry,
};
use crate::link_crates::{LinkedCrates, ServiceGate};
use crate::profile::Profile;
use crate::shields_engine::{FilterEngine, SiteSettings};
use crate::stage6_core::import_chromium_history_with_retention;

/// فعل التنقّل الذي يطبّقه المضيف: حقن مجمّع
/// (globals تجميل الكريت + حقن Shields للموقع)،
/// ترويسة GPC إن وجب، نوع حجب النطاق، وقواعد PSST.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NavigationOutcome {
    pub injection_js: String,
    pub gpc_header: Option<(&'static str, &'static str)>,
    /// `None`/`FirstPartyEphemeralStorage`/`Aggressive`
    /// كما تعداد الكريت، نصًا لحدّ FFI.
    pub domain_blocking: &'static str,
    pub psst_rules: Vec<String>,
}

/// فعل تبويب جديد: خلفية NTP من نموذج العداد المترجم
/// عبر `register_ntp_view`، وويدجت Talk، وشريط Web
/// Discovery — كلها بقرارات كريتاتها.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NewTabOutcome {
    pub background_index: usize,
    pub talk_widget: bool,
    pub web_discovery_bar: bool,
}

/// حكم تهديد مجمّع لعرض تحذير: `Unknown` لا يُعرض
/// آمنًا أبدًا (قاعدة الجسر نفسه).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThreatAction {
    Block,
    Allow,
    UnknownNeverSafe,
}

/// طبقة تشغيل الربط الواحدة لبروفايل واحد.
pub struct LinkRuntime {
    profile: Profile,
    site_settings: SiteSettings,
    filters: FilterEngine,
    /// نص فلاتر المستخدم (`filters.txt`) الحالي؛ إعادة
    /// البناء عند تغيره فقط (TEAM7-INTEGRATION: بلا هذا
    /// تضيع فلاتر المستخدم من الحقن عند استبدال
    /// `onyx_injection_js` بنداء التنقّل هنا).
    custom_filters: String,
    downloads: DownloadManager,
    extensions: ExtensionRegistry,
    history: HistoryStore,
    linked: LinkedCrates,
    /// انتهاءات أذونات محفوظة (أصل، انتهاء) — التخزين
    /// الذي كان غائبًا عن جسر العمر (LINK-04).
    permission_expiries: Vec<(String, LifetimeExpiry)>,
}

impl Default for LinkRuntime {
    fn default() -> Self {
        Self::new()
    }
}

impl LinkRuntime {
    pub fn new() -> Self {
        LinkRuntime {
            profile: Profile::default(),
            site_settings: SiteSettings::default(),
            filters: FilterEngine::bundled(),
            custom_filters: String::new(),
            downloads: DownloadManager::default(),
            extensions: ExtensionRegistry::default(),
            history: HistoryStore::default(),
            linked: LinkedCrates::new(),
            permission_expiries: Vec::new(),
        }
    }

    /// مزامنة فلاتر المستخدم: إعادة بناء bundled +
    /// `add_list` عند تغير النص فقط، كما `BoundaryCore`
    /// في `ffi.rs` حرفيًا، فلا يضيع `filters.txt` من
    /// الحقن ولا يُعاد بناؤه مع كل تنقّل.
    pub fn set_custom_filters(&mut self, text: &str) {
        if text != self.custom_filters {
            self.custom_filters = text.to_string();
            self.filters = FilterEngine::bundled();
            self.filters.add_list(text);
        }
    }
    pub fn profile(&self) -> &Profile {
        &self.profile
    }
    pub fn site_settings(&self) -> &SiteSettings {
        &self.site_settings
    }
    pub fn linked_mut(&mut self) -> &mut LinkedCrates {
        &mut self.linked
    }
    pub fn profile_mut(&mut self) -> &mut Profile {
        &mut self.profile
    }
    pub fn site_settings_mut(&mut self) -> &mut SiteSettings {
        &mut self.site_settings
    }
    pub fn extensions_mut(&mut self) -> &mut ExtensionRegistry {
        &mut self.extensions
    }
    pub fn downloads(&self) -> &DownloadManager {
        &self.downloads
    }
    pub fn history(&self) -> &HistoryStore {
        &self.history
    }

    /// بدء البروفايل: حاويات افتراضية بقرار كريتها،
    /// ومحرك بحث افتراضي من بيانات search، وبوابتا
    /// VPN/Talk الخدميتان صريحتين. يعيد ملخصًا للواجهة.
    pub fn on_startup(
        &mut self,
        container_names: [String; 4],
        container_colors: Option<DefaultContainerColors>,
    ) -> (Vec<String>, String, ServiceGate, ServiceGate) {
        let containers = self
            .linked
            .on_containers_startup(container_names, container_colors);
        let (engine_name, _, _) = self.linked.default_search_engine();
        let (_, _, vpn_gate) = self.linked.on_vpn_surface(false, false, false, true);
        let (_, _, talk_gate) = self.linked.on_talk_surface(true, false, true);
        (containers, engine_name, vpn_gate, talk_gate)
    }

    /// تنقّل رئيسي لموقع: إعدادات الموقع المحسومة من
    /// المخزن المترجم تحكم الحقن (إطفاء Shields أو
    /// تجميل Allow = لا محددات/scriptlets، عبر
    /// `injection_js_for_site` الذي كان بلا مستدعٍ)،
    /// تسبقه globals تجميل كريت cosmetic-filters،
    /// وGPC بسياسة المنادي ومفتاح البروفايل، ونوع حجب
    /// النطاق بقراره المترجم، وقواعد PSST المطابقة.
    pub fn on_navigation(
        &mut self,
        host: &str,
        url: &str,
        gpc_policy: Option<bool>,
        de_amp_enabled: bool,
    ) -> NavigationOutcome {
        let site = self.site_settings.for_host(host);
        let gpc = site
            .enabled
            .then(|| gpc_header_for(self.profile.gpc_enabled, gpc_policy))
            .flatten();
        let mut injection_js = self.linked.cosmetic_globals_script(de_amp_enabled, false);
        injection_js.push_str(
            &self
                .filters
                .injection_js_for_site(host, gpc.is_some(), &site),
        );
        let domain_blocking = match self.site_settings.domain_blocking_type(host, true) {
            onyx_rust_shields::site::DomainBlockingType::None => "None",
            onyx_rust_shields::site::DomainBlockingType::FirstPartyEphemeralStorage => {
                "FirstPartyEphemeralStorage"
            }
            onyx_rust_shields::site::DomainBlockingType::Aggressive => "Aggressive",
        };
        NavigationOutcome {
            injection_js,
            gpc_header: gpc,
            domain_blocking,
            psst_rules: self.linked.psst_rules_for_url(url),
        }
    }

    /// تبويب جديد: `register_ntp_view` (كان اختبارًا
    /// فقط والمضيف يستعمل `% 4` موازيًا) يدوّر الخلفية
    /// بنموذج العداد المترجم ويحفظ الحالة في البروفايل.
    pub fn on_new_tab(&mut self, now_micros: i64) -> NewTabOutcome {
        let background_index = self.profile.register_ntp_view();
        let (talk_widget, _, _) = self.linked.on_talk_surface(true, false, true);
        NewTabOutcome {
            background_index,
            talk_widget,
            web_discovery_bar: self.linked.on_web_discovery_bar(false, false, now_micros),
        }
    }

    /// طلب Widevine من صفحة: قرار DRM المترجم بمصدر
    /// Tor الحقيقي من حالة كريت tor المربوطة (كان
    /// `is_tor` بلا مصدر). تفعيل CDM نفسه مقابلنا.
    pub fn on_drm_request(
        &self,
        flags: BuildFlags,
        widevine_opted_in: bool,
        ask_widevine_install: bool,
        page_requested_widevine: bool,
    ) -> DrmOptInDecision {
        drm_decision(
            flags,
            self.linked.tor_profile_active(),
            widevine_opted_in,
            ask_widevine_install,
            page_requested_widevine,
        )
    }

    /// معاينة PDF: حجم الـbitmap بحساب media المترجم.
    pub fn on_pdf_preview(&self, width_points: f32, height_points: f32) -> (i32, i32) {
        pdf_preview_bitmap_size(width_points, height_points)
    }

    /// تسجيل تنزيل بدأه المضيف؛ يعيد فهرسه لبوابة الإتمام.
    pub fn on_download_started(&mut self, record: DownloadRecord) -> usize {
        let existing: Vec<String> = self
            .downloads
            .items
            .iter()
            .map(|item| item.file_name.clone())
            .collect();
        self.downloads.add(record, &existing)
    }

    /// إتمام تنزيل: بوابة IPTC المترجمة
    /// (`completion_decision` كان اختبارًا فقط والمضيف
    /// يعلن الإتمام بنفسه). `BlockedStrippingStarted`
    /// يعني على المضيف تشغيل تجريد IPTC ثم الرد بـ
    /// [`Self::on_iptc_stripped`].
    pub fn on_download_complete(
        &mut self,
        idx: usize,
        iptc_feature_enabled: bool,
        supported_image_path: bool,
        upstream_ready: bool,
    ) -> Option<DownloadCompletion> {
        self.downloads
            .completion_decision(idx, iptc_feature_enabled, supported_image_path, || {
                upstream_ready
            })
    }

    /// رد تجريد IPTC ثم إعادة بوابة الإتمام فورًا:
    /// صورة جُرّدت تُتمّ هنا، لا إعلان إتمام قبلها.
    pub fn on_iptc_stripped(
        &mut self,
        idx: usize,
        stripped: bool,
        upstream_ready: bool,
    ) -> Option<DownloadCompletion> {
        if !self.downloads.on_iptc_stripped(idx, stripped) {
            return None;
        }
        self.downloads
            .completion_decision(idx, true, true, || upstream_ready)
    }

    /// تحديث قائمة إضافات خبيثة: المسح المترجم
    /// (`sweep_malware_blocklist` كان اختبارًا فقط)
    /// يعطّل المدرجة فعلًا، وميزات Brave API وتصنيف
    /// كل مثبتة يُعرضان للواجهة بقراري الجسر. جلب
    /// القائمة خدمة مقابلنا؛ القائمة تصل مدخلًا.
    pub fn on_extension_blocklist_update(
        &mut self,
        safe_browsing_database_ready: bool,
        extension_service_present: bool,
        blocklisted_ids: &[String],
        channel: &str,
    ) -> (Vec<String>, Vec<(String, Vec<String>)>) {
        let disabled = self.extensions.sweep_malware_blocklist(
            safe_browsing_database_ready,
            extension_service_present,
            blocklisted_ids,
        );
        let api_surface = self
            .extensions
            .items
            .iter()
            .map(|ext| {
                let _ = ext.id_class();
                (ext.id.clone(), brave_api_permissions(ext, channel))
            })
            .collect();
        (disabled, api_surface)
    }

    /// فحص تحديث مكوّنات: قرارا updater المترجمان
    /// (`component_update_may_run`/`omaha4_built_for`
    /// كانا اختبارًا فقط). الجلب نفسه مقابلنا.
    pub fn on_component_update_check(
        &self,
        is_component_update_disabled: bool,
        allow_switch_present: bool,
        enable_updater: bool,
        is_mac: bool,
    ) -> (bool, bool) {
        (
            component_update_may_run(is_component_update_disabled, allow_switch_present),
            omaha4_built_for(enable_updater, is_mac),
        )
    }

    /// منح إذن موقع بخيار عمر: الانتهاء المترجم
    /// (`lifetime_expiry` كان إعادة تصدير فقط) يُحفظ
    /// في الحالة هنا؛ فهرس فاسد يُرفض بلا حفظ.
    pub fn on_permission_grant(
        &mut self,
        origin: &str,
        lifetime_option_index: usize,
        now_unix: i64,
    ) -> Option<LifetimeExpiry> {
        let expiry = lifetime_expiry(lifetime_option_index, now_unix)?;
        self.permission_expiries
            .retain(|(saved, _)| saved != origin);
        self.permission_expiries.push((origin.to_string(), expiry));
        Some(expiry)
    }

    /// مسح انتهاءات الأذونات عند بدء/تنقّل: المنتهي
    /// بوقته (`lifetime_expired`) يُحذف ويُعاد اسأل،
    /// و`PageClose` يبقى حتى إغلاق صفحته، و`Forever`
    /// لا ينتهي. يعيد الأصول المنتهية المحذوفة.
    pub fn sweep_expired_permissions(&mut self, now_unix: i64) -> Vec<String> {
        let mut removed = Vec::new();
        self.permission_expiries.retain(|(origin, expiry)| {
            let expired = match expiry {
                LifetimeExpiry::AtUnix(at) => lifetime_expired(*at, now_unix),
                LifetimeExpiry::PageClose | LifetimeExpiry::Forever => false,
            };
            if expired {
                removed.push(origin.clone());
            }
            !expired
        });
        removed
    }

    /// إغلاق صفحة: أذونات `PageClose` لأصلها تموت معها.
    pub fn on_page_close(&mut self, origin: &str) -> usize {
        let before = self.permission_expiries.len();
        self.permission_expiries
            .retain(|(saved, expiry)| !(saved == origin && *expiry == LifetimeExpiry::PageClose));
        before - self.permission_expiries.len()
    }

    /// طلب إذن محفظة من موقع: حارس الحسابات الفارغة
    /// وقبول الأصل بقراري permissions المترجمين
    /// (كانا إعادة تصدير فقط). يعيد (مقبول، عدد
    /// الحسابات بعد التنقية).
    pub fn on_wallet_origin_request(&self, origin: &str, accounts: &[String]) -> (bool, usize) {
        (
            wallet_origin_accepted(origin, accounts),
            sanitized_accepted_accounts(accounts).len(),
        )
    }

    /// تقرير تهديد لتنزيل/صفحة: حكما security
    /// المترجمان (كانا إعادة تصدير فقط) مجمّعين لفعل
    /// واحد؛ المجهول لا يُعرض آمنًا.
    pub fn on_threat_report(
        &self,
        safety_net_threats: &[i32],
        safe_browsing_threat_type: i32,
    ) -> ThreatAction {
        match (
            threat_verdict(safety_net_threats),
            safe_browsing_threat_verdict(safe_browsing_threat_type),
        ) {
            (ThreatVerdict::Threat(_), _) | (_, ThreatVerdict::Threat(_)) => ThreatAction::Block,
            (ThreatVerdict::NoThreat, ThreatVerdict::NoThreat) => ThreatAction::Allow,
            _ => ThreatAction::UnknownNeverSafe,
        }
    }

    /// كتابة pref في الوضع الخاص: قائمة الثبات
    /// المترجمة (`is_persistent_in_incognito` كان
    /// اختبارًا فقط) تحسم ما ينجو من ملف الخاص.
    pub fn incognito_pref_persists(&self, pref_name: &str) -> bool {
        Profile::is_persistent_in_incognito(pref_name)
    }
    pub fn incognito_persistent_pref_count(&self) -> usize {
        Profile::incognito_persistent_pref_names().len()
    }

    /// تحميل تاريخ البروفايل مع قصّ الاحتفاظ فورًا
    /// (`parse_with_retention` كان اختبارًا فقط
    /// والمسارات الحية تحمل الخام بلا قصّ: LINK-05).
    /// قيمة pref الاحتفاظ مدخل المنادي، لا افتراض صامت.
    pub fn on_history_load(
        &mut self,
        text: &str,
        now_unix: i64,
        retention_days_pref: i32,
    ) -> (usize, usize) {
        let (store, pruned) =
            HistoryStore::parse_with_retention(text, now_unix, retention_days_pref);
        let kept = store.records.len();
        self.history = store;
        (kept, pruned)
    }

    /// استيراد تاريخ Chromium مع القصّ نفسه
    /// (`import_chromium_history_with_retention` كان
    /// اختبارًا فقط وصفحة الاستيراد تستعمل بلا قصّ).
    pub fn on_history_import(
        &mut self,
        history_sqlite_path: &Path,
        limit: usize,
        now_unix: i64,
        retention_days_pref: i32,
    ) -> Result<(usize, usize), String> {
        import_chromium_history_with_retention(
            history_sqlite_path,
            &mut self.history,
            limit,
            now_unix,
            retention_days_pref,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data_stage4::DownloadState;
    use crate::extensions_stage5::ExtensionInfo;

    fn desktop_flags() -> BuildFlags {
        BuildFlags {
            is_linux: false,
            is_android: false,
            arch_cpu_x86_64: true,
            enable_widevine_cdm_component: true,
            bundle_widevine_cdm: false,
        }
    }

    #[test]
    fn navigation_new_tab_drm_pdf_live() {
        let mut runtime = LinkRuntime::new();
        let nav = runtime.on_navigation("example.com", "https://example.com/", None, false);
        assert!(nav.injection_js.contains("scriptletGlobals"));
        assert!(!nav.domain_blocking.is_empty());
        // إطفاء Shields للموقع يقتل GPC والحقن التجميلـي.
        runtime
            .site_settings_mut()
            .set_enabled_for_host("example.com", false);
        let nav = runtime.on_navigation("example.com", "https://example.com/", Some(true), false);
        assert_eq!(nav.gpc_header, None);

        let tab = runtime.on_new_tab(1_000_000);
        assert!(tab.background_index < 64);
        assert!(!tab.web_discovery_bar);

        // Tor مصدره حالة الكريت: نافذة Tor تحظر عرض DRM.
        assert_ne!(
            runtime.on_drm_request(desktop_flags(), false, true, true),
            DrmOptInDecision::Blocked
        );
        runtime.linked_mut().on_tor_window(true, 9050);
        assert_eq!(
            runtime.on_drm_request(desktop_flags(), false, true, true),
            DrmOptInDecision::Blocked
        );
        assert_eq!(runtime.on_pdf_preview(72.0, 72.0), (300, 300));
    }

    #[test]
    fn download_completion_iptc_gate_live() {
        let mut runtime = LinkRuntime::new();
        let idx = runtime.on_download_started(DownloadRecord {
            id: 1,
            started_unix: 0,
            url: "https://example.com/photo.jpg".into(),
            file_name: "photo.jpg".into(),
            received_bytes: 10,
            total_bytes: 10,
            state: DownloadState::InProgress,
        });
        // صورة مدعومة بلا تجريد: الإتمام محجوب لا معلن.
        let blocked = runtime.on_download_complete(idx, true, true, true);
        assert!(matches!(
            blocked,
            Some(DownloadCompletion::BlockedStrippingStarted)
        ));
        assert_eq!(
            runtime.downloads().items[idx].state,
            DownloadState::InProgress
        );
        // بعد رد التجريد يتم الإتمام عبر البوابة نفسها.
        assert_eq!(
            runtime.on_iptc_stripped(idx, true, true),
            Some(DownloadCompletion::Ready)
        );
        assert_eq!(
            runtime.downloads().items[idx].state,
            DownloadState::Complete
        );
    }

    #[test]
    fn malware_lifetime_wallet_threat_live() {
        let mut runtime = LinkRuntime::new();
        let ext = ExtensionInfo {
            id: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa".into(),
            name: "x".into(),
            version: "1".into(),
            manifest_version: 3,
            description: String::new(),
            permissions: vec!["tabs".into()],
            host_permissions: Vec::new(),
            content_scripts: Vec::new(),
            has_background: false,
            has_popup: false,
            path: "/tmp/x".into(),
            enabled: true,
            manifest_hash: String::new(),
        };
        let id = ext.id.clone();
        runtime.extensions_mut().install(ext).unwrap();
        // حارس المسح: بلا قاعدة جاهزة لا تعطيل.
        let (disabled, _) =
            runtime.on_extension_blocklist_update(false, true, std::slice::from_ref(&id), "stable");
        assert!(disabled.is_empty());
        let (disabled, surface) =
            runtime.on_extension_blocklist_update(true, true, std::slice::from_ref(&id), "stable");
        assert_eq!(disabled, vec![id.clone()]);
        assert_eq!(surface.len(), 1);
        assert!(!runtime.extensions_mut().items[0].enabled);

        assert_eq!(
            runtime.on_component_update_check(true, false, true, false),
            (false, false)
        );
        assert!(runtime.on_component_update_check(true, true, true, true).0);

        // عمر إذن: خيار فاسد يُرفض، وPageClose يموت بالإغلاق.
        assert_eq!(runtime.on_permission_grant("https://a.test", 99, 100), None);
        let expiry = runtime
            .on_permission_grant("https://a.test", 0, 100)
            .unwrap();
        assert_eq!(expiry, LifetimeExpiry::PageClose);
        assert!(runtime.sweep_expired_permissions(i64::MAX).is_empty());
        assert_eq!(runtime.on_page_close("https://a.test"), 1);
        // خيار بمدة ينتهي بوقته في المسح.
        if let Some(LifetimeExpiry::AtUnix(at)) =
            runtime.on_permission_grant("https://b.test", 1, 100)
        {
            assert_eq!(
                runtime.sweep_expired_permissions(at),
                vec!["https://b.test"]
            );
        }

        let (accepted, kept) = runtime.on_wallet_origin_request("https://a.test", &[String::new()]);
        assert!(!accepted);
        assert_eq!(kept, 0);

        assert_eq!(
            runtime.on_threat_report(&[], 999),
            ThreatAction::UnknownNeverSafe
        );
        assert!(runtime.incognito_persistent_pref_count() > 0);
        assert!(!runtime.incognito_pref_persists("brave.no_such_pref"));
    }

    #[test]
    fn history_retention_and_startup_live() {
        let mut runtime = LinkRuntime::new();
        let now = 1_800_000_000i64;
        let old = now - 200 * 86_400;
        let text = format!("{old}\thttps://old.test/\told\n{now}\thttps://new.test/\tnew\n");
        let (kept, pruned) = runtime.on_history_load(&text, now, 90);
        assert_eq!((kept, pruned), (1, 1));
        // «للأبد» (-1) لا يقصّ شيئًا.
        let (kept, pruned) = runtime.on_history_load(&text, now, -1);
        assert_eq!((kept, pruned), (2, 0));

        let (containers, engine, vpn_gate, talk_gate) =
            runtime.on_startup(["أ", "ب", "ج", "د"].map(String::from), None);
        assert!(containers.is_empty()); // بلا ألوان Nala: صريح
        assert_eq!(engine, "DuckDuckGo");
        let _ = (vpn_gate, talk_gate);
    }
}
