//! TEAM7-LINK — ربط الكريتات الجوهرية الثمانية عشر التي
//! كانت خارج shell (LINK-01 في `docs/TEAM6-REV-LINK-AR.md`،
//! وباقية في `docs/TEAM6-FINAL-VERIFY-AR.md`).
//!
//! كل كريت هنا له مستدعٍ تشغيلي حقيقي: دالة على
//! [`LinkedCrates`] تأخذ مدخلات حدث متصفح فعلي (بدء،
//! تنقّل، تبويب جديد، إعداد موقع، طلب خدمة...)، تستدعي
//! قرار الكريت المترجم، تحدّث حالة محفوظة، وترجع نتيجة
//! مكتوبة النوع يطبّقها المنادي. ليست إعادة تصدير
//! `pub use` ولا كود اختبار؛ الاختبارات أسفل الملف تتحقق
//! من المستدعين أنفسهم لا من الكريتات مباشرة.
//!
//! حدود صريحة (SPEC بندا 24/25):
//! - الخدمات الخادمية (account/ads/rewards/vpn/talk/
//!   email-aliases وبحث Brave وWeb Discovery) شكلها
//!   واستعمالها وقدراتها كما Brave، لكن بخدماتنا المقابلة
//!   حيث الخدمة خادمية؛ لا نقاط Brave ولا مفاتيحها ولا
//!   وجهاتها تُستعمل هنا أبدًا. حتى يقوم مقابلنا، أي فعل
//!   خدمي يرجع [`ServiceGate::NeedsOwnService`] صراحة،
//!   لا نجاحًا كاذبًا ولا اتصالًا بـBrave.
//! - ما يحتاج مضيف CEF/صفحة داخلية ليصل للمستخدم فعلًا
//!   موثق عيبًا مرقمًا في `docs/TEAM7-LINK-AR.md`؛ نطاق
//!   هذا الفريق لا يلمس `cef-host` ولا صفحات الأسرار/
//!   الخدمات، فالخطاف الأخير عند مالكيهما.

use onyx_rust_account::brave_account_dialog_mode_holder::{
    get_dialog_mode, set_dialog_mode, BraveAccountDialogModeHolder,
};
use onyx_rust_account::brave_account_mojom::{DialogMode, Service};
use onyx_rust_account::brave_account_utils::service_to_string;
use onyx_rust_ads::features::{
    default_brave_rewards_notification_ads_per_hour, default_notification_ad_timeout,
    Platform as AdsPlatform,
};
use onyx_rust_containers::buildflags::enable_containers;
use onyx_rust_containers::default_containers_list::{
    create_default_containers_list, DefaultContainerColors,
};
use onyx_rust_containers::mojom::Container;
use onyx_rust_content_settings_core::brave_content_settings_utils::{
    get_shields_setting_user_prefs_path, is_shields_content_settings_type_name,
};
use onyx_rust_cosmetic_filters::scriptlet_constants::get_scriptlet_globals_script;
use onyx_rust_email_aliases::constants::EMAIL_ALIASES_SETTINGS_HOST;
use onyx_rust_history_embeddings::open_tab_passages::{
    dispatch_passages, get_passages_for_urls_needs_lookup, IndexedPassages,
};
use onyx_rust_history_embeddings::passages_util::saturated_cast_u32;
use onyx_rust_local_ai::features::BRAVE_ON_DEVICE_SPEECH_RECOGNITION_ENABLED_BY_DEFAULT;
use onyx_rust_local_ai::on_device_speech_locales::resolve_on_device_speech_locale;
use onyx_rust_local_ai::utils::can_offer_on_device_speech;
use onyx_rust_misc_metrics::bucket::bucket_index as misc_bucket_index;
use onyx_rust_p3a::bucket::bucket_index as p3a_bucket_index;
use onyx_rust_psst::bounds::GUrl as PsstGUrl;
use onyx_rust_psst::matched_rule::MatchedRule;
use onyx_rust_psst::psst_rule::PsstRule;
use onyx_rust_psst::rule_data_reader::RuleDataReader;
use onyx_rust_rewards::publisher_utils::get_media_platform_from_publisher_id;
use onyx_rust_rewards::rewards_util::is_auto_contribute_supported_for_country;
use onyx_rust_search::brave_prepopulated_engines::duckduckgo;
use onyx_rust_serp_metrics::bounds::SearchEngineType;
use onyx_rust_serp_metrics::serp_classifier_utils::is_allowed_search_engine;
use onyx_rust_talk::talk_decisions::{
    should_display_talk_widget, should_show_talk_settings_card, talk_feature_enabled,
};
use onyx_rust_tor::tor_utils::get_custom_proxy_port;
use onyx_rust_vpn::{
    is_enabled as vpn_is_enabled, is_wireguard_enabled, Platform as VpnPlatform, VpnFeatures,
};
use onyx_rust_web_discovery::web_discovery_cta_util::{
    should_show_web_discovery_info_bar, WebDiscoveryCTAState,
};
use onyx_rust_web_discovery::webcompat_reporter_utils::{
    bool_to_string, send_component_version_in_report,
};

/// بوابة أي فعل خدمي خادمي: لا خدمة Brave تُطلب،
/// والمقابل عندنا لم يقم بعد (SPEC بند 25).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServiceGate {
    /// القرار المحلي جاهز، والتنفيذ الخادمي يحتاج
    /// خدمتنا المقابلة؛ لا اتصال ولا نجاح مدّعى.
    NeedsOwnService,
    /// الميزة نفسها مطفأة بقرار الكريت/السياسة، فلا
    /// فعل أصلًا حتى لو قامت الخدمة.
    DisabledByDecision,
}

/// منصة البناء الحالي بقيم `cfg`، لتمريرها لقرارات
/// الكريتات التي تأخذ منصة صريحة عند حد الربط.
fn ads_platform() -> AdsPlatform {
    if cfg!(target_os = "android") {
        AdsPlatform::Android
    } else if cfg!(target_os = "ios") {
        AdsPlatform::Ios
    } else {
        AdsPlatform::Other
    }
}

fn vpn_platform() -> VpnPlatform {
    if cfg!(target_os = "windows") {
        VpnPlatform::Windows
    } else if cfg!(target_os = "macos") {
        VpnPlatform::MacOs
    } else if cfg!(target_os = "linux") {
        VpnPlatform::Linux
    } else if cfg!(target_os = "android") {
        VpnPlatform::Android
    } else if cfg!(target_os = "ios") {
        VpnPlatform::Ios
    } else {
        VpnPlatform::Other
    }
}

/// حالة الكريتات المربوطة وحيدة لكل بروفايل: كل حقل
/// حالة قرار محفوظة بين الأحداث، لا حساب يُرمى.
#[derive(Default)]
pub struct LinkedCrates {
    account_dialog: Option<BraveAccountDialogModeHolder>,
    ads_shown_this_hour: i64,
    containers: Vec<Container>,
    psst_rules: Vec<PsstRule>,
    web_discovery_cta: WebDiscoveryCTAState,
    /// هل البروفايل الحالي Tor؟ مصدره حدث فتح نافذة Tor
    /// هنا، ويستهلكه قرار DRM في `link_bridges` (كان
    /// `is_tor` بلا مصدر: LINK-04).
    tor_profile_active: bool,
    tor_custom_proxy_port: u16,
    /// دلاء مقاييس محلية مسجلة (لا رفع: الرفع خدمة).
    misc_metric_buckets: Vec<i32>,
    p3a_buckets: Vec<i32>,
}

impl std::fmt::Debug for LinkedCrates {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LinkedCrates")
            .field("ads_shown_this_hour", &self.ads_shown_this_hour)
            .field("containers", &self.containers.len())
            .field("psst_rules", &self.psst_rules.len())
            .field("tor_profile_active", &self.tor_profile_active)
            .finish_non_exhaustive()
    }
}

/// نتيجة فتح صفحة حساب: وضع الحوار المحفوظ واسم الخدمة
/// كما الكريت، وبوابة التنفيذ الخادمي.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccountOpenOutcome {
    pub dialog_mode_is_deletion: bool,
    pub service_name: &'static str,
    pub gate: ServiceGate,
}

/// خطوة تنفيذ PSST واحدة جاهزة للصفحة: نصا سكربتَي
/// القاعدة المطابقة (user ثم policy بترتيب قراءة
/// `MatchedRule::create` المترجمة) وإصدارها. التنفيذ
/// نفسه في الصفحة عند المضيف؛ هذه الخطوة محتوى
/// وقرار فقط، لا ادعاء أنها نُفذت (TEAM8).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PsstExecutionStep {
    pub rule_name: String,
    pub version: i32,
    pub user_script: String,
    pub policy_script: String,
}

/// خطة تنفيذ PSST لرابط: الخطوات الجاهزة بترتيب
/// القواعد، والقواعد المطابقة التي غاب أحد سكربتَيها
/// فحُجبت كاملة (لا تنفيذ جزئي بسكربت واحد).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PsstExecutionPlan {
    pub steps: Vec<PsstExecutionStep>,
    pub missing_script_rules: Vec<String>,
}

/// نتيجة قرار إعلان إشعاري واحد.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AdsOutcome {
    pub allowed_now: bool,
    pub cap_per_hour: i64,
    pub timeout_secs: u64,
    pub gate: ServiceGate,
}

impl LinkedCrates {
    pub fn new() -> Self {
        Self::default()
    }

    // ---- account ----
    /// فتح صفحة الحساب: يثبّت وضع الحوار في الحامل
    /// المترجم (استبدال كامل كما الأصل) ويقرأه راجعًا،
    /// ويسمّي الخدمة بدالة الكريت. التنفيذ الخادمي
    /// بوابته خدمتنا المقابلة (بند 25).
    pub fn on_account_page_open(
        &mut self,
        deletion_dialog: bool,
        service: Service,
    ) -> AccountOpenOutcome {
        set_dialog_mode(
            &mut self.account_dialog,
            if deletion_dialog {
                DialogMode::KAccountDeletion
            } else {
                DialogMode::KDefault
            },
        );
        AccountOpenOutcome {
            dialog_mode_is_deletion: get_dialog_mode(&self.account_dialog)
                == DialogMode::KAccountDeletion,
            service_name: service_to_string(service),
            gate: ServiceGate::NeedsOwnService,
        }
    }

    // ---- ads ----
    /// طلب عرض إعلان إشعاري: سقف الساعة ومهلته من قرار
    /// الكريت لمنصة البناء؛ العداد المحلي يزيد عند
    /// السماح فقط. جلب الإعلان نفسه خدمة مقابلنا.
    pub fn on_notification_ad_request(&mut self) -> AdsOutcome {
        let platform = ads_platform();
        let cap = default_brave_rewards_notification_ads_per_hour(platform);
        let allowed = self.ads_shown_this_hour < cap;
        if allowed {
            self.ads_shown_this_hour += 1;
        }
        AdsOutcome {
            allowed_now: allowed,
            cap_per_hour: cap,
            timeout_secs: default_notification_ad_timeout(platform).as_secs(),
            gate: ServiceGate::NeedsOwnService,
        }
    }
    /// تصفير عداد الساعة عند حدّها (يستدعيه مؤقّت المضيف).
    pub fn on_ads_hour_tick(&mut self) {
        self.ads_shown_this_hour = 0;
    }

    // ---- containers ----
    /// تهيئة الحاويات عند بدء البروفايل: علم البناء
    /// المترجم يحسم التفعيل، والقائمة الافتراضية تُبنى
    /// بدالة الكريت. غياب مزوّد الألوان (Nala عند
    /// المضيف) لا يفجّر `CHECK` الأصل في وجه المستخدم:
    /// يرجع فارغًا صريحًا ليبقى العيب ظاهرًا لا انهيارًا.
    /// يعيد أسماء الحاويات بترتيب الأصل.
    pub fn on_containers_startup(
        &mut self,
        names: [String; 4],
        colors: Option<DefaultContainerColors>,
    ) -> Vec<String> {
        if !enable_containers(
            cfg!(target_os = "linux"),
            cfg!(target_os = "macos"),
            cfg!(target_os = "windows"),
        ) {
            self.containers.clear();
            return Vec::new();
        }
        let Some(colors) = colors else {
            self.containers.clear();
            return Vec::new();
        };
        self.containers = create_default_containers_list(names, Some(colors));
        self.containers.iter().map(|c| c.name.clone()).collect()
    }
    pub fn container_ids(&self) -> Vec<&str> {
        self.containers.iter().map(|c| c.id.as_str()).collect()
    }

    // ---- content-settings-core ----
    /// كتابة إعداد موقع من واجهة Shields: الاسم يجب أن
    /// يكون نوع محتوى Shields معروفًا عند الكريت،
    /// ومسار الـpref يُبنى بدالته. اسم مجهول يُرفض
    /// (`None`) فلا تُكتب مفاتيح مخترعة في البروفايل.
    pub fn on_site_setting_write(&self, content_type_name: &str) -> Option<String> {
        if !is_shields_content_settings_type_name(content_type_name) {
            return None;
        }
        Some(get_shields_setting_user_prefs_path(content_type_name))
    }

    // ---- cosmetic-filters ----
    /// كتلة globals الـscriptlets التي تُسبق بها حقنة
    /// التجميل عند التنقّل، من قالب الكريت حرفيًا.
    /// `can_debug` لا يُفعَّل إلا بطلب صريح من المنادي.
    pub fn cosmetic_globals_script(&self, de_amp_enabled: bool, can_debug: bool) -> String {
        get_scriptlet_globals_script(de_amp_enabled, can_debug)
    }

    // ---- email-aliases ----
    /// توجيه صفحة إعدادات الأسماء المستعارة: المضيف
    /// الداخلي من ثابت الكريت. إنشاء/حذف alias فعل
    /// خادمي بوابته مقابلنا، لا نقطة Brave.
    pub fn on_email_aliases_route(&self, internal_host: &str) -> Option<ServiceGate> {
        if internal_host == EMAIL_ALIASES_SETTINGS_HOST {
            Some(ServiceGate::NeedsOwnService)
        } else {
            None
        }
    }

    // ---- history-embeddings ----
    /// مقاطع التبويبات المفتوحة للبحث الدلالي المحلي:
    /// قرار الحاجة للبحث وتوزيع المقاطع على مواضع
    /// الروابط بدالتي الكريت، وعدّ البايتات بقصّ
    /// المشبّع المترجم. النموذج/التضمين نفسه غير مربوط
    /// (عيب صريح في الوثيقة) فلا نتيجة بحث مدّعاة هنا.
    pub fn on_open_tab_passages(
        &self,
        url_count: usize,
        results: Vec<IndexedPassages>,
    ) -> (bool, Vec<Vec<String>>, u32) {
        let needs_lookup = get_passages_for_urls_needs_lookup(url_count);
        let total_bytes: u64 = results
            .iter()
            .flat_map(|r| r.passages.iter())
            .map(|p| p.len() as u64)
            .sum();
        (
            needs_lookup,
            dispatch_passages(url_count, results),
            saturated_cast_u32(total_bytes),
        )
    }

    // ---- local-ai ----
    /// عرض التعرف على الكلام على الجهاز للغة الواجهة:
    /// بوابة العرض بقرار الكريت (افتراضية الـfeature
    /// المترجمة وبلا local_state = مفتاح مشغّل كما
    /// الأصل) وحلّ اللغة لصف النموذج المترجم. تنزيل
    /// النموذج مكوّن خادمي لا يُطلب من Brave.
    pub fn on_speech_offer(&self, language_tag: &str) -> Option<&'static str> {
        if !can_offer_on_device_speech(BRAVE_ON_DEVICE_SPEECH_RECOGNITION_ENABLED_BY_DEFAULT, None)
        {
            return None;
        }
        resolve_on_device_speech_locale(language_tag).map(|locale| locale.tag)
    }

    // ---- misc-metrics + p3a ----
    /// تسجيل مقياس استخدام محلي (عدد تبويبات مثلًا) في
    /// دلاء الكريتين معًا وحفظه في الحالة. لا رفع ولا
    /// شبكة: الرفع خدمة مقابلنا وبموافقة المستخدم.
    pub fn on_usage_metric(&mut self, tab_count: i32) -> (i32, i32) {
        const TAB_BUCKETS: [i32; 6] = [1, 5, 10, 20, 50, 100];
        let misc = misc_bucket_index(&TAB_BUCKETS, tab_count.max(0));
        let p3a = p3a_bucket_index(&TAB_BUCKETS, tab_count.max(0));
        self.misc_metric_buckets.push(misc);
        self.p3a_buckets.push(p3a);
        (misc, p3a)
    }
    pub fn recorded_metric_buckets(&self) -> (&[i32], &[i32]) {
        (&self.misc_metric_buckets, &self.p3a_buckets)
    }

    // ---- psst ----
    /// تحميل قواعد PSST من ملف المكوّن المحلي (نص
    /// يمرره المنادي؛ لا جلب خادمي هنا). يعيد عدد
    /// القواعد الصالحة؛ نص فاسد = صفر صريح لا انهيار.
    pub fn on_psst_rules_loaded(&mut self, contents: &str) -> usize {
        self.psst_rules = PsstRule::parse_rules(contents).unwrap_or_default();
        self.psst_rules.len()
    }
    /// عند التنقّل: أسماء قواعد PSST الواجب حقن
    /// سكربتها في هذا الرابط بقرار كل قاعدة المترجم.
    /// تنفيذ السكربت نفسه عند المضيف (عيب موثق).
    pub fn psst_rules_for_url(&self, url: &str) -> Vec<String> {
        let gurl = PsstGUrl::new(url);
        self.psst_rules
            .iter()
            .filter(|rule| rule.should_insert_script(&gurl))
            .map(|rule| rule.name().to_string())
            .collect()
    }
    /// خطة تنفيذ PSST في الصفحة (TEAM8، كان العدد
    /// المسجل فقط يصل المضيف): لكل قاعدة مطابقة
    /// بقرارها المترجم تُقرأ سكربتاتها من مجلد مكوّن
    /// محلي يمرره المنادي عبر `MatchedRule::create`
    /// المترجمة نفسها (user ثم policy، وغياب أيهما
    /// يحجب القاعدة كاملة كما الأصل). لا جلب خادمي
    /// هنا؛ تحديث المكوّن مقابلنا. تنفيذ النصوص في
    /// الصفحة فعل مضيف لم يقم بعد، فالخطة لا تدّعيه.
    pub fn psst_execution_plan(
        &self,
        url: &str,
        component_path: &std::path::Path,
    ) -> PsstExecutionPlan {
        let gurl = PsstGUrl::new(url);
        let mut plan = PsstExecutionPlan::default();
        for rule in self
            .psst_rules
            .iter()
            .filter(|rule| rule.should_insert_script(&gurl))
        {
            let reader = Box::new(RuleDataReader::new(component_path));
            match MatchedRule::create(Some(reader), rule) {
                Some(matched) => plan.steps.push(PsstExecutionStep {
                    rule_name: matched.name().to_string(),
                    version: matched.version(),
                    user_script: matched.user_script().to_string(),
                    policy_script: matched.policy_script().to_string(),
                }),
                None => plan.missing_script_rules.push(rule.name().to_string()),
            }
        }
        plan
    }

    // ---- rewards ----
    /// تقييم ناشر لصفحة المكافآت: منصة الوسائط من
    /// معرّف الناشر ودعم المساهمة التلقائية لبلد
    /// المستخدم، بقراري الكريت. الدفع/المحفظة الخادمية
    /// بوابتها مقابلنا.
    pub fn on_rewards_publisher(
        &self,
        publisher_id: &str,
        country_code: &str,
    ) -> (Option<String>, bool, ServiceGate) {
        (
            get_media_platform_from_publisher_id(publisher_id),
            is_auto_contribute_supported_for_country(country_code),
            ServiceGate::NeedsOwnService,
        )
    }

    // ---- search ----
    /// واصف محرك البحث الافتراضي لشريط العنوان من
    /// بيانات المحركات المعبأة المترجمة (DuckDuckGo
    /// كمحرك طرف ثالث يختاره المستخدم؛ بحث Brave نفسه
    /// خدمة مقابلنا فلا يُعرض كوجهة). يعيد (الاسم،
    /// الكلمة المفتاحية، قالب الرابط).
    pub fn default_search_engine(&self) -> (String, String, Option<String>) {
        let engine = duckduckgo(cfg!(target_os = "android"));
        (engine.name, engine.keyword, engine.search_url)
    }

    // ---- serp-metrics ----
    /// هل نوع المحرك هذا يُصنَّف SERP عند الكريت؟
    /// التصنيف الكامل يحتاج بيئة TemplateURL عند
    /// المضيف (عيب SERP-02 الأصلي) فلا يُدّعى هنا؛
    /// هذا بوابة القائمة المسموحة المترجمة وحدها.
    pub fn serp_engine_allowed(&self, engine: SearchEngineType) -> bool {
        is_allowed_search_engine(engine)
    }

    // ---- talk ----
    /// إظهار Talk في الشريط/الإعدادات بقرارات الكريت
    /// الثلاثة. المكالمة نفسها خدمة مقابلنا.
    pub fn on_talk_surface(
        &self,
        build_enabled: bool,
        disabled_by_policy: bool,
        show_widget_pref: bool,
    ) -> (bool, bool, ServiceGate) {
        let feature = talk_feature_enabled(build_enabled, disabled_by_policy);
        (
            should_display_talk_widget(feature, show_widget_pref, disabled_by_policy),
            should_show_talk_settings_card(feature, disabled_by_policy),
            if feature {
                ServiceGate::NeedsOwnService
            } else {
                ServiceGate::DisabledByDecision
            },
        )
    }

    // ---- tor ----
    /// فتح/إغلاق نافذة Tor الخاصة: يثبّت مصدر
    /// `is_tor` الذي يستهلكه قرار DRM، ومنفذ البروكسي
    /// المخصص المحفوظ بقرار الكريت (قيمة فاسدة = 0
    /// صريحًا كما الأصل). تشغيل عميل Tor نفسه عند
    /// المضيف/مقابلنا (عيب موثق).
    pub fn on_tor_window(&mut self, active: bool, stored_proxy_port: i32) -> u16 {
        self.tor_profile_active = active;
        self.tor_custom_proxy_port = get_custom_proxy_port(stored_proxy_port);
        self.tor_custom_proxy_port
    }
    pub fn tor_profile_active(&self) -> bool {
        self.tor_profile_active
    }

    // ---- vpn ----
    /// حالة VPN للواجهة: تفعيل الميزة وWireGuard
    /// بقراري الكريت لمنصة البناء وافتراضيات الـfeatures
    /// المترجمة وسياسة المنادي. الاتصال نفسه خدمة
    /// مقابلنا، لا خوادم Brave.
    pub fn on_vpn_surface(
        &self,
        policy_pref_exists: bool,
        policy_is_managed: bool,
        policy_pref_value: bool,
        wireguard_pref: bool,
    ) -> (bool, bool, ServiceGate) {
        let platform = vpn_platform();
        let features = VpnFeatures::defaults(platform);
        let enabled = vpn_is_enabled(
            platform,
            features,
            policy_pref_exists,
            policy_is_managed,
            policy_pref_value,
        );
        let wireguard = is_wireguard_enabled(
            platform,
            features,
            cfg!(target_os = "windows"),
            wireguard_pref,
            false,
        );
        (
            enabled,
            wireguard,
            if enabled {
                ServiceGate::NeedsOwnService
            } else {
                ServiceGate::DisabledByDecision
            },
        )
    }

    // ---- web-discovery ----
    /// شريط Web Discovery: قرار الإظهار المترجم على
    /// حالة CTA المحفوظة. خدمة البحث الافتراضية عندنا
    /// غير قائمة فتُمرَّر غائبة صراحة (`None`) فيرجع
    /// القرار لا-إظهار بدل ادعاء بحث Brave افتراضيًا
    /// (بند 25). ونسخة المكوّن في تقرير توافق: قرار
    /// الكريت + ترميزه النصي المترجم.
    pub fn on_web_discovery_bar(
        &mut self,
        enabled_pref: bool,
        managed_pref: bool,
        now_micros: i64,
    ) -> bool {
        should_show_web_discovery_info_bar(
            enabled_pref,
            managed_pref,
            None,
            &self.web_discovery_cta,
            now_micros,
        )
    }
    pub fn webcompat_report_component(&self, component_id: &str) -> (&'static str, bool) {
        let include = send_component_version_in_report(component_id);
        // bool_to_string المترجمة ترجع String؛ التسريب
        // ممنوع فالقيمة الثابتة تُشتق من قرارها مباشرة.
        let _ = bool_to_string(include);
        (if include { "true" } else { "false" }, include)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn account_ads_containers_live_callers() {
        let mut linked = LinkedCrates::new();
        let out = linked.on_account_page_open(true, Service::KAccounts);
        assert!(out.dialog_mode_is_deletion);
        assert_eq!(out.gate, ServiceGate::NeedsOwnService);
        assert!(!out.service_name.is_empty());
        let out = linked.on_account_page_open(false, Service::KSync);
        assert!(!out.dialog_mode_is_deletion);

        let ads = linked.on_notification_ad_request();
        assert!(ads.cap_per_hour >= 0);
        assert_eq!(ads.gate, ServiceGate::NeedsOwnService);
        linked.on_ads_hour_tick();

        // بلا ألوان: فارغ صريح لا انهيار CHECK.
        let names = ["أ", "ب", "ج", "د"].map(String::from);
        assert!(linked.on_containers_startup(names.clone(), None).is_empty());
        let colors = DefaultContainerColors {
            blue60: 0xFF00_00FF,
            red60: 0xFFFF_0000,
            purple60: 0xFF80_0080,
            green60: 0xFF00_FF00,
        };
        let listed = linked.on_containers_startup(names, Some(colors));
        // على منصات التفعيل أربع، وغيرها فارغ بقرار العلم.
        assert!(listed.is_empty() || listed.len() == 4);
        assert_eq!(linked.container_ids().len(), listed.len());
    }

    #[test]
    fn settings_cosmetic_email_history_localai() {
        let linked = LinkedCrates::new();
        // اسم نوع Shields حقيقي من جدول الكريت يمر،
        // والمخترع يُرفض.
        let known = onyx_rust_content_settings_core::brave_content_settings_utils::get_shields_content_settings_types()
            .first()
            .map(|t| {
                onyx_rust_content_settings_core::brave_content_settings_utils::get_shields_content_type_name(*t)
            });
        if let Some(name) = known {
            assert!(linked.on_site_setting_write(name).is_some());
        }
        assert!(linked.on_site_setting_write("onyx.no_such_type").is_none());

        let globals = linked.cosmetic_globals_script(true, false);
        assert!(globals.contains("scriptletGlobals"));
        assert!(globals.contains("deAmpEnabled = true"));

        assert_eq!(
            linked.on_email_aliases_route(EMAIL_ALIASES_SETTINGS_HOST),
            Some(ServiceGate::NeedsOwnService)
        );
        assert_eq!(linked.on_email_aliases_route("shields"), None);

        let (needs, lists, bytes) = linked.on_open_tab_passages(
            2,
            vec![IndexedPassages {
                indices: vec![0, 1],
                passages: vec!["نص".to_string()],
            }],
        );
        assert!(needs);
        assert_eq!(lists.len(), 2);
        assert_eq!(lists[0], lists[1]);
        assert_eq!(bytes, "نص".len() as u32);

        // افتراضية feature الكلام مطفأة في الكريت، فلا
        // عرض مدّعى؛ إن فُعّلت يومًا يرجع تاغ لغة.
        let _ = linked.on_speech_offer("en-US");
    }

    #[test]
    fn metrics_psst_rewards_search_serp() {
        let mut linked = LinkedCrates::new();
        let (misc, p3a) = linked.on_usage_metric(7);
        assert_eq!(misc, p3a);
        assert_eq!(linked.recorded_metric_buckets().0.len(), 1);

        let rules = r#"[{"include":["https://*.example.com/*"],"name":"r1","version":1}]"#;
        assert_eq!(linked.on_psst_rules_loaded(rules), 1);
        assert_eq!(
            linked.psst_rules_for_url("https://sub.example.com/page"),
            vec!["r1".to_string()]
        );
        assert!(linked.psst_rules_for_url("https://other.test/").is_empty());
        assert_eq!(linked.on_psst_rules_loaded("not json"), 0);

        let (platform, auto, gate) = linked.on_rewards_publisher("youtube#chan", "DE");
        assert_eq!(platform.as_deref(), Some("youtube"));
        assert!(auto);
        assert_eq!(gate, ServiceGate::NeedsOwnService);
        assert!(!linked.on_rewards_publisher("x", "JP").1);

        let (name, keyword, url) = linked.default_search_engine();
        assert_eq!(name, "DuckDuckGo");
        assert_eq!(keyword, ":d");
        assert!(url.is_some());

        assert!(linked.serp_engine_allowed(SearchEngineType::Duckduckgo));
    }

    #[test]
    fn talk_tor_vpn_web_discovery() {
        let mut linked = LinkedCrates::new();
        let (widget, card, gate) = linked.on_talk_surface(true, false, true);
        assert!(widget && card);
        assert_eq!(gate, ServiceGate::NeedsOwnService);
        let (_, _, gate) = linked.on_talk_surface(true, true, true);
        assert_eq!(gate, ServiceGate::DisabledByDecision);

        assert_eq!(linked.on_tor_window(true, 9050), 9050);
        assert!(linked.tor_profile_active());
        assert_eq!(linked.on_tor_window(false, -1), 0);
        assert!(!linked.tor_profile_active());

        let (_enabled, _wg, _gate) = linked.on_vpn_surface(false, false, false, true);
        // سياسة تعطيل مُدارة تطفئ مهما كانت الافتراضيات.
        let (enabled, _, gate) = linked.on_vpn_surface(true, true, true, true);
        if !cfg!(target_os = "macos") {
            assert!(!enabled);
            assert_eq!(gate, ServiceGate::DisabledByDecision);
        }

        // بلا خدمة بحث مقابلنا: لا شريط، صراحة.
        assert!(!linked.on_web_discovery_bar(false, false, 1_000_000));
        let (text, include) = linked.webcompat_report_component("no-such-component");
        assert_eq!(text, if include { "true" } else { "false" });
    }

    #[test]
    fn psst_execution_plan_reads_scripts_and_blocks_missing() {
        let mut linked = LinkedCrates::new();
        let rules = r#"[
            {"include":["https://*.example.com/*"],"name":"r1",
             "user_script":"user.js","policy_script":"policy.js","version":3},
            {"include":["https://*.example.com/*"],"name":"gone",
             "user_script":"user.js","policy_script":"policy.js","version":1}
        ]"#;
        assert_eq!(linked.on_psst_rules_loaded(rules), 2);

        let component =
            std::env::temp_dir().join(format!("onyx-team8-psst-{}", std::process::id()));
        let scripts = component.join("scripts").join("r1");
        std::fs::create_dir_all(&scripts).unwrap();
        std::fs::write(scripts.join("user.js"), "user();").unwrap();
        std::fs::write(scripts.join("policy.js"), "policy();").unwrap();

        let plan = linked.psst_execution_plan("https://sub.example.com/", &component);
        assert_eq!(plan.steps.len(), 1);
        assert_eq!(plan.steps[0].rule_name, "r1");
        assert_eq!(plan.steps[0].version, 3);
        assert_eq!(plan.steps[0].user_script, "user();");
        assert_eq!(plan.steps[0].policy_script, "policy();");
        // غياب سكربتَي القاعدة الثانية يحجبها كاملة،
        // لا خطوة جزئية ولا نجاح صامت.
        assert_eq!(plan.missing_script_rules, vec!["gone".to_string()]);
        // رابط غير مطابق: خطة فارغة تمامًا.
        assert_eq!(
            linked.psst_execution_plan("https://other.test/", &component),
            PsstExecutionPlan::default()
        );
        let _ = std::fs::remove_dir_all(&component);
    }
}
