//! جسر shell: سطح جاهز يستدعيه مالك shell عبر واجهات
//! الخدمة الحالية دون أن يعدّل هذا الفريق `Cargo`/`lib`
//! في shell أو `cef-host` أو صفحات الأسرار. الصفوف بنفس
//! مواضع ظهور Brave (إعدادات/شريط جانبي/NTP/شريط أدوات)
//! وبهويتنا، والبوابة بمعنى `ServiceGate` الحالي في
//! `link_crates.rs` موسّعة بحالتي الجاهزية الصريحتين.
//!
//! الربط الحي تم في TEAM7-INTEGRATION (صفحة
//! `onyx://services` وملخص إقلاع المضيفين عبر FFI).
//! TF-10: التفعيل والموافقة قراران صريحان منفصلان
//! ([`ServiceDecision`]) لا يُستنتجان من وجود وجهة؛
//! بلا قرار محفوظ الخدمة مطفأة بقرار
//! (`DisabledByDecision`)، ومفعّلة بوجهة بلا موافقة
//! `NeedsConsent` — لا تفعيل جماعي صامت.

use crate::{Gate, Registry, ServiceId};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Surface {
    Settings,
    Sidebar,
    NewTab,
    Toolbar,
    AddressBar,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SurfaceRow {
    pub service: ServiceId,
    pub title: &'static str,
    pub subtitle: &'static str,
    pub surface: Surface,
    pub gate: Gate,
    /// فعل الواجهة الأساسي كما استعمال الأصل.
    pub primary_action: &'static str,
}

fn row_meta(id: ServiceId) -> (&'static str, &'static str, Surface, &'static str) {
    match id {
        ServiceId::Sync => (
            "المزامنة",
            "سلسلة أجهزة بلا حساب",
            Surface::Settings,
            "بدء سلسلة مزامنة",
        ),
        ServiceId::Translate => (
            "الترجمة",
            "ترجمة الصفحات",
            Surface::AddressBar,
            "ترجمة الصفحة",
        ),
        ServiceId::Leo => (
            "مساعد ONYX",
            "تلخيص وشرح وكتابة",
            Surface::Sidebar,
            "فتح المساعد",
        ),
        ServiceId::News => (
            "الأخبار",
            "خلاصة مخصصة محليًا",
            Surface::NewTab,
            "تخصيص الخلاصة",
        ),
        ServiceId::Search => (
            "البحث",
            "محرك بحث ONYX",
            Surface::Settings,
            "تعيين افتراضيًا",
        ),
        ServiceId::Account => (
            "الحساب",
            "حساب خدمات ONYX",
            Surface::Settings,
            "تسجيل الدخول",
        ),
        ServiceId::Talk => (
            "المكالمات",
            "غرف صوت وفيديو",
            Surface::Sidebar,
            "بدء مكالمة",
        ),
        ServiceId::Updates => (
            "التحديثات",
            "تحديث المتصفح والمكونات",
            Surface::Settings,
            "فحص التحديثات",
        ),
        ServiceId::P3a => (
            "إحصاء مجهول",
            "قياس مجهول بلا هوية — مفعّل افتراضيًا كما الأصل",
            Surface::Settings,
            "إدارة جمع البيانات",
        ),
        ServiceId::WebDiscovery => (
            "اكتشاف الويب",
            "مساهمة اختيارية في البحث",
            Surface::Settings,
            "إدارة المساهمة",
        ),
        ServiceId::Psst => (
            "ضبط خصوصية المواقع",
            "اقتراحات بموافقتك",
            Surface::AddressBar,
            "مراجعة الاقتراح",
        ),
        ServiceId::EmailAliases => (
            "أسماء بريد مستعارة",
            "حماية بريدك الحقيقي",
            Surface::Settings,
            "إنشاء اسم مستعار",
        ),
        ServiceId::Tor => (
            "نافذة Tor",
            "تصفح عبر شبكة Tor",
            Surface::Toolbar,
            "نافذة Tor جديدة",
        ),
        ServiceId::Rewards => (
            "المكافآت",
            "نقاط ومساهمة للمواقع",
            Surface::Toolbar,
            "فتح المكافآت",
        ),
        ServiceId::Ads => (
            "إعلانات اختيارية",
            "استهداف محلي فقط",
            Surface::Settings,
            "إدارة الإعلانات",
        ),
    }
}

/// كل صفوف الأسطح ببواباتها الحالية من سجل التهيئة.
pub fn surface_rows(registry: &Registry) -> Vec<SurfaceRow> {
    ServiceId::ALL
        .iter()
        .map(|id| {
            let (title, subtitle, surface, action) = row_meta(*id);
            SurfaceRow {
                service: *id,
                title,
                subtitle,
                surface,
                gate: registry.gate(*id),
                primary_action: action,
            }
        })
        .collect()
}

/// قرار مستخدم صريح لخدمة واحدة (TF-10): تفعيل
/// وموافقة منفصلان، والافتراضي كلاهما لا. وجود وجهة
/// مضبوطة لا يصنع أيًا منهما.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ServiceDecision {
    pub enabled: bool,
    pub consent: bool,
}

/// مفتاح حفظ القرار في ملف إعدادات البروفايل
/// (`service_<key>_enabled`/`service_<key>_consent`)؛
/// قيمة `"1"` وحدها تعني نعم، وغياب المفتاح = لا.
pub fn decision_config_key(id: ServiceId, consent: bool) -> String {
    format!(
        "service_{}_{}",
        id.key(),
        if consent { "consent" } else { "enabled" }
    )
}

/// خدمة من مفتاحها الثابت؛ مفتاح غريب = `None` فيُرفض
/// الفعل ولا يُخمَّن.
pub fn service_from_key(key: &str) -> Option<ServiceId> {
    ServiceId::ALL.iter().copied().find(|id| id.key() == key)
}

/// صفحة داخلية يفتحها الفعل الأساسي للصف حين توجد
/// صفحة عندنا؛ `None` يعني لا سطح صفحة بعد فيُعرض
/// الفعل معطّلًا ببوابته لا رابطًا ميتًا.
pub fn primary_action_target(id: ServiceId) -> Option<&'static str> {
    match id {
        ServiceId::Sync => Some("onyx://sync"),
        ServiceId::Translate => Some("onyx://translate"),
        ServiceId::Leo => Some("onyx://leo"),
        ServiceId::News => Some("onyx://news"),
        ServiceId::Search => Some("onyx://search"),
        ServiceId::Tor => Some("onyx://tor"),
        ServiceId::Rewards => Some("onyx://rewards"),
        ServiceId::Account
        | ServiceId::Talk
        | ServiceId::Updates
        | ServiceId::P3a
        | ServiceId::WebDiscovery
        | ServiceId::Psst
        | ServiceId::EmailAliases
        | ServiceId::Ads => None,
    }
}

/// تهيئة الصفوف الخمسة عشر من قرارات صريحة ووجهتي
/// الترجمة/المساعد المضبوطتين في البروفايل (TF-10):
/// لا تفعيل جماعي ولا موافقة مستنتجة من وجهة. وجهة
/// مرفوضة (Brave/شكل فاسد) تسقط لغير مهيأة صراحة
/// مع بقاء قرار التفعيل/الموافقة كما هو، فالبوابة
/// `NotConfigured` لا نجاح مخفي.
pub fn configure_from_decisions(
    services: &mut OwnServices,
    translate_endpoint: &str,
    assistant_endpoint: &str,
    decisions: &dyn Fn(ServiceId) -> ServiceDecision,
) -> Vec<SurfaceRow> {
    configure_from_decisions_with_endpoints(
        services,
        &|id| match id {
            ServiceId::Translate => Some(translate_endpoint.to_string()),
            ServiceId::Leo => Some(assistant_endpoint.to_string()),
            _ => None,
        },
        decisions,
    )
}

/// مفتاح حفظ وجهة أي خدمة في إعدادات البروفايل
/// (`service_<key>_endpoint`)؛ صفحات shell تستعمله
/// للست عشرة كلها لا للترجمة/المساعد فقط.
pub fn endpoint_config_key(id: ServiceId) -> String {
    format!("service_{}_endpoint", id.key())
}

/// قرار من قيمتي إعدادات خام: `"1"` وحدها نعم.
pub fn decision_from_config_values(enabled: &str, consent: &str) -> ServiceDecision {
    ServiceDecision {
        enabled: enabled == "1",
        consent: consent == "1",
    }
}

/// قرار خدمة من قيم إعداداتها الخام بافتراضيات
/// الأصل (TEAM12): P3A مفعّل افتراضيًا في Brave
/// Browser فغياب القيمة = مفعّل و`"0"` الصريحة
/// وحدها إطفاء؛ وSync مطفأ افتراضيًا ولا يبدأ إلا
/// ببدء/انضمام سلسلة. لا موافقة ثانية لأيٍّ منهما
/// في الأصل: مفتاح P3A وبدء سلسلة Sync هما التحكم
/// الوحيد، فالموافقة تتبع التفعيل ولا تُخترع بوابة
/// إضافية. بقية الخدمات بقرارين صريحين كما كانت.
pub fn decision_from_config_values_for(
    id: ServiceId,
    enabled: &str,
    consent: &str,
) -> ServiceDecision {
    match id {
        ServiceId::P3a => {
            let on = enabled != "0";
            ServiceDecision {
                enabled: on,
                consent: on,
            }
        }
        ServiceId::Sync => {
            let on = enabled == "1";
            ServiceDecision {
                enabled: on,
                consent: on,
            }
        }
        _ => decision_from_config_values(enabled, consent),
    }
}

/// تهيئة الخمس عشرة من قرارات صريحة ووجهة لكل خدمة
/// (تعميم TEAM9): وجهة مرفوضة تسقط لغير مهيأة صراحة
/// مع بقاء القرار، فلا نجاح مخفي ولا موافقة مستنتجة.
pub fn configure_from_decisions_with_endpoints(
    services: &mut OwnServices,
    endpoints: &dyn Fn(ServiceId) -> Option<String>,
    decisions: &dyn Fn(ServiceId) -> ServiceDecision,
) -> Vec<SurfaceRow> {
    for id in ServiceId::ALL {
        let endpoint = endpoints(id);
        let endpoint = endpoint.as_deref().map(str::trim).filter(|e| !e.is_empty());
        let decision = decisions(id);
        // Sync/P3A بلا موافقة ثانية كما الأصل (انظر
        // `decision_from_config_values_for`): أي قرار
        // وارد من أي مستدعٍ تُشتق موافقته من تفعيله.
        let consent = if matches!(id, ServiceId::Sync | ServiceId::P3a) {
            decision.enabled
        } else {
            decision.consent
        };
        if services
            .registry
            .configure(id, endpoint, decision.enabled, consent)
            .is_err()
        {
            let _ = services
                .registry
                .configure(id, None, decision.enabled, consent);
        }
    }
    services.rows()
}

/// ترجمة بوابتنا لمعنى بوابة shell الحالية عند حد الربط:
/// الجاهز محليًا/مهيأً فقط يمر، والباقي يحتاج خدمتنا أو
/// مطفأ بقرار — لا نجاح كاذب.
pub fn shell_gate(gate: Gate) -> &'static str {
    match gate {
        Gate::DisabledByDecision => "DisabledByDecision",
        Gate::NotConfigured | Gate::NeedsConsent => "NeedsOwnService",
        Gate::ReadyLocal => "ReadyLocal",
        Gate::ReadyConfiguredUnverified => "ReadyConfiguredUnverified",
    }
}

/// وصف بوابة عربي جاهز للعرض في صفحات shell.
pub fn gate_label_ar(gate: Gate) -> &'static str {
    match gate {
        Gate::DisabledByDecision => "مطفأة بقرار",
        Gate::NotConfigured => "غير مهيأة بعد — لا خدمة منشورة",
        Gate::NeedsConsent => "تحتاج موافقتك الصريحة",
        Gate::ReadyLocal => "جاهزة محليًا على وجهتك المحلية",
        Gate::ReadyConfiguredUnverified => "وجهة مهيأة صالحة الشكل — لم تُتحقق حيًا ولا يُدّعى نشرها",
    }
}

/// نموذج صفحة/صف كامل جاهز لصفحات shell (TEAM9):
/// يفرّق صراحة بين جاهزية الخادم والوضع المحلي
/// والعائق الحالي، حتى لا تعرض الصفحة زرًا مفعّلًا
/// لخدمة لا تعمل ولا تخفي وضعًا محليًا يعمل فعلًا.
/// مالك shell يرسمه فقط؛ لا منطق خدمة في الصفحة.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageModel {
    pub service: ServiceId,
    pub title: &'static str,
    pub subtitle: &'static str,
    pub surface: Surface,
    pub gate: Gate,
    pub gate_label_ar: &'static str,
    pub primary_action: &'static str,
    pub primary_target: Option<&'static str>,
    /// يجوز محاولة فعل خادمي عبر النقل المحقون.
    pub server_ready: bool,
    /// وضع محلي يعمل الآن بلا خادم منشور.
    pub local_ready: bool,
    /// وصف الوضع المحلي إن وجد.
    pub local_mode_ar: Option<&'static str>,
    /// العائق الحالي الصريح إن وجد (قرار/تهيئة/مضيف).
    pub blocker_ar: Option<&'static str>,
    /// زر الفعل الأساسي مفعّل: هدف موجود و(خادم أو
    /// محلي جاهز) والخدمة ليست مطفأة بقرار.
    pub primary_enabled: bool,
}

/// نماذج الصفحات الخمس عشرة من حالة المقابلات الحالية.
pub fn page_models(services: &OwnServices) -> Vec<PageModel> {
    ServiceId::ALL
        .iter()
        .map(|id| {
            let (title, subtitle, surface, action) = row_meta(*id);
            let gate = services.registry.gate(*id);
            let server_ready = services.registry.config(*id).may_call_server(*id);
            let (local_ready, local_mode_ar, blocker_ar): (
                bool,
                Option<&'static str>,
                Option<&'static str>,
            ) = match id {
                ServiceId::Sync => (
                    true,
                    Some("سلسلة بلا حساب وخادم صندوق أعمى محليان؛ مطفأة حتى بدء/انضمام صريح، والنشر قرار تشغيل"),
                    None,
                ),
                ServiceId::Translate => (
                    true,
                    Some("مسرد محلي محدود؛ المحرك الكامل خلف وجهتنا"),
                    None,
                ),
                ServiceId::Leo => (
                    services.assistant.agreement_accepted,
                    Some("تلخيص استخلاصي محلي أو نموذجك الخاص"),
                    if services.assistant.agreement_accepted {
                        None
                    } else {
                        Some("اتفاق أول استعمال لم يُقبل بعد")
                    },
                ),
                ServiceId::News => (
                    services.news.opted_in,
                    Some("خلاصة محلية وRSS مباشر بلا خادمنا"),
                    if services.news.opted_in {
                        None
                    } else {
                        Some("الأخبار غير مفعّلة من المستخدم بعد")
                    },
                ),
                ServiceId::Search => (true, Some("فهرس محلي واقتراحات من سجلك فقط"), None),
                ServiceId::Account => (
                    services.account.is_some(),
                    Some("حساب محلي مختبر؛ البريد والدفع قرار تشغيل"),
                    if services.account.is_some() {
                        None
                    } else {
                        Some("يحتاج إنتروبيا خادم من المضيف للتهيئة")
                    },
                ),
                ServiceId::Talk => (
                    services.talk.is_some(),
                    Some("غرف وإشارات محلية؛ SFU/TURN قرار تشغيل"),
                    if services.talk.is_some() {
                        None
                    } else {
                        Some("يحتاج إنتروبيا خادم من المضيف للتهيئة")
                    },
                ),
                ServiceId::Updates => (
                    true,
                    Some("بيان موقع وتثبيت ذري محليان؛ الاستضافة قرار تشغيل"),
                    None,
                ),
                ServiceId::P3a => (
                    true,
                    Some("أسئلة معلنة وتدلاء محلي؛ مفعّل افتراضيًا كما الأصل ولا إرسال بلا وجهة مقابلنا"),
                    None,
                ),
                ServiceId::WebDiscovery => (
                    true,
                    Some("معاينة حرفية محلية؛ الغرض والمجمّع قرار عبد الله"),
                    None,
                ),
                ServiceId::Psst => (
                    services.psst.is_some(),
                    Some("قواعد موقعة محليًا بموافقتك ومعاينتك"),
                    if services.psst.is_some() {
                        None
                    } else {
                        Some("يحتاج مفتاح مكونات من المضيف للتهيئة")
                    },
                ),
                ServiceId::EmailAliases => (
                    true,
                    Some("توليد على نطاق مهيأ؛ البريد الفعلي قرار تشغيل"),
                    None,
                ),
                ServiceId::Tor => (
                    services.tor.binary_path.is_some(),
                    Some("خطة إطلاق محلية ببروفايل معزول وSOCKS محلي"),
                    if services.tor.binary_path.is_some() {
                        None
                    } else {
                        Some("عميل Tor غير مهيأ عند المضيف بعد")
                    },
                ),
                ServiceId::Rewards => (
                    true,
                    Some("نقاط داخلية بلا قيمة معلنة؛ التمويل قرار عبد الله"),
                    None,
                ),
                ServiceId::Ads => (
                    true,
                    Some("استهداف محلي فقط؛ المعلنون والتمويل قرار عبد الله"),
                    None,
                ),
            };
            let primary_target = primary_action_target(*id);
            PageModel {
                service: *id,
                title,
                subtitle,
                surface,
                gate,
                gate_label_ar: gate_label_ar(gate),
                primary_action: action,
                primary_target,
                server_ready,
                local_ready,
                local_mode_ar,
                blocker_ar,
                primary_enabled: primary_target.is_some()
                    && gate != Gate::DisabledByDecision
                    && (server_ready || local_ready),
            }
        })
        .collect()
}

/// تجميع كل المقابلات المحلية في حزمة واحدة يملكها
/// البروفايل عند مالك shell.
#[derive(Default)]
pub struct OwnServices {
    pub registry: Registry,
    pub sync_server: crate::sync::SyncServer,
    pub translate: crate::translate::TranslateService,
    pub assistant: crate::leo::Assistant,
    pub news: crate::news::NewsService,
    pub search: crate::search::SearchService,
    pub talk: Option<crate::talk::TalkService>,
    pub components: crate::updates::ComponentStore,
    pub p3a: crate::p3a::P3aService,
    pub web_discovery: crate::web_discovery::WebDiscoveryService,
    pub email_aliases: crate::email_aliases::EmailAliasesService,
    pub tor: crate::tor::TorService,
    pub rewards: crate::rewards::RewardsService,
    pub ads: crate::ads::AdsService,
    /// يحتاجان إنتروبيا/مفتاح مكونات من المضيف فلا
    /// يُبنيان افتراضيًا بسر مخترع.
    pub account: Option<crate::account::AccountService>,
    pub psst: Option<crate::psst::PsstService>,
}

impl OwnServices {
    pub fn new() -> Self {
        Self {
            registry: Registry::new(),
            ..Self::default()
        }
    }
    pub fn init_account(&mut self, server_entropy: &[u8]) {
        self.account = Some(crate::account::AccountService::new(server_entropy));
    }
    pub fn init_talk(&mut self, server_entropy: &[u8]) {
        self.talk = Some(crate::talk::TalkService::new(server_entropy));
    }
    pub fn init_psst(&mut self, component_key: &[u8]) {
        self.psst = Some(crate::psst::PsstService::new(component_key));
    }
    pub fn rows(&self) -> Vec<SurfaceRow> {
        surface_rows(&self.registry)
    }
    /// نماذج صفحات جاهزة للرسم عند مالك shell.
    pub fn page_models(&self) -> Vec<PageModel> {
        page_models(self)
    }
    /// تهيئة بقرارات ووجهة لكل خدمة (انظر
    /// [`configure_from_decisions_with_endpoints`]).
    pub fn rows_with_endpoints(
        &mut self,
        endpoints: &dyn Fn(ServiceId) -> Option<String>,
        decisions: &dyn Fn(ServiceId) -> ServiceDecision,
    ) -> Vec<SurfaceRow> {
        configure_from_decisions_with_endpoints(self, endpoints, decisions)
    }
    /// TF-10: صفوف بقرارات صريحة (انظر
    /// [`configure_from_decisions`]).
    pub fn rows_with_decisions(
        &mut self,
        translate_endpoint: &str,
        assistant_endpoint: &str,
        decisions: &dyn Fn(ServiceId) -> ServiceDecision,
    ) -> Vec<SurfaceRow> {
        configure_from_decisions(self, translate_endpoint, assistant_endpoint, decisions)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fifteen_rows_fail_closed_by_default() {
        let services = OwnServices::new();
        let rows = services.rows();
        assert_eq!(rows.len(), 15);
        assert!(rows.iter().all(|r| r.gate == Gate::DisabledByDecision));
        assert!(rows.iter().all(|r| !r.title.contains("Brave")));
    }

    #[test]
    fn tf10_decisions_are_explicit_never_inferred_from_endpoint() {
        let mut services = OwnServices::new();
        // وجهة محلية مضبوطة بلا أي قرار: مطفأة بقرار،
        // لا موافقة مستنتجة ولا تفعيل جماعي.
        let rows =
            services.rows_with_decisions("http://localhost:9", "", &|_| ServiceDecision::default());
        assert!(rows.iter().all(|r| r.gate == Gate::DisabledByDecision));
        // مفعّلة صراحة بلا موافقة: NeedsConsent ظاهرة.
        let rows = services.rows_with_decisions("http://localhost:9", "", &|id| ServiceDecision {
            enabled: id == ServiceId::Translate,
            consent: false,
        });
        let translate = rows
            .iter()
            .find(|r| r.service == ServiceId::Translate)
            .unwrap();
        assert_eq!(translate.gate, Gate::NeedsConsent);
        assert_eq!(shell_gate(translate.gate), "NeedsOwnService");
        // موافقة صريحة فوق التفعيل: جاهزة محليًا فقط.
        let rows = services.rows_with_decisions("http://localhost:9", "", &|id| ServiceDecision {
            enabled: id == ServiceId::Translate,
            consent: id == ServiceId::Translate,
        });
        let translate = rows
            .iter()
            .find(|r| r.service == ServiceId::Translate)
            .unwrap();
        assert_eq!(translate.gate, Gate::ReadyLocal);
        // وجهة Brave مرفوضة ولو مع تفعيل وموافقة.
        let rows =
            services.rows_with_decisions("https://translate.brave.com", "", &|_| ServiceDecision {
                enabled: true,
                consent: true,
            });
        let translate = rows
            .iter()
            .find(|r| r.service == ServiceId::Translate)
            .unwrap();
        assert_eq!(translate.gate, Gate::NotConfigured);
        // مفاتيح القرار/الخدمة ثابتة ومجهولها مرفوض.
        assert_eq!(
            decision_config_key(ServiceId::Leo, true),
            "service_assistant_consent"
        );
        assert_eq!(service_from_key("assistant"), Some(ServiceId::Leo));
        assert_eq!(service_from_key("brave-leo"), None);
        assert_eq!(
            primary_action_target(ServiceId::Translate),
            Some("onyx://translate")
        );
        assert_eq!(primary_action_target(ServiceId::Account), None);
    }

    #[test]
    fn team12_sync_p3a_brave_default_decisions() {
        // P3A: غياب القيمة = مفعّل كما الأصل، و"0"
        // الصريحة وحدها إطفاء؛ لا موافقة ثانية.
        assert_eq!(
            decision_from_config_values_for(ServiceId::P3a, "", ""),
            ServiceDecision {
                enabled: true,
                consent: true
            }
        );
        assert_eq!(
            decision_from_config_values_for(ServiceId::P3a, "0", "1"),
            ServiceDecision {
                enabled: false,
                consent: false
            }
        );
        // Sync: مطفأ حتى opt-in صريح.
        assert_eq!(
            decision_from_config_values_for(ServiceId::Sync, "", "1"),
            ServiceDecision {
                enabled: false,
                consent: false
            }
        );
        assert_eq!(
            decision_from_config_values_for(ServiceId::Sync, "1", ""),
            ServiceDecision {
                enabled: true,
                consent: true
            }
        );
        // وجهة P3A مضبوطة + افتراضي الأصل = جاهز؛
        // وبلا وجهة = غير مهيأ لا إرسال.
        let mut services = OwnServices::new();
        services.rows_with_endpoints(
            &|id| (id == ServiceId::P3a).then(|| "http://localhost:8443".to_string()),
            &|id| decision_from_config_values_for(id, "", ""),
        );
        assert_eq!(services.registry.gate(ServiceId::P3a), Gate::ReadyLocal);
        assert_eq!(
            services.registry.gate(ServiceId::Sync),
            Gate::DisabledByDecision
        );
        assert!(services.p3a.enabled_in_settings);
    }

    #[test]
    fn configured_local_service_row_becomes_ready() {
        let mut services = OwnServices::new();
        services
            .registry
            .configure(ServiceId::Sync, Some("http://localhost:8443"), true, true)
            .unwrap();
        let row = services
            .rows()
            .into_iter()
            .find(|r| r.service == ServiceId::Sync)
            .unwrap();
        assert_eq!(row.gate, Gate::ReadyLocal);
        assert_eq!(shell_gate(row.gate), "ReadyLocal");
    }
    #[test]
    fn page_models_distinguish_local_server_and_blockers() {
        let mut services = OwnServices::new();
        // افتراضيًا مطفأة بقرار: لا زر مفعّل ولو محلي جاهز.
        let models = services.page_models();
        assert_eq!(models.len(), 15);
        assert!(models.iter().all(|m| !m.primary_enabled));
        assert!(models.iter().all(|m| !m.server_ready));
        let tor = models.iter().find(|m| m.service == ServiceId::Tor).unwrap();
        assert!(!tor.local_ready);
        assert!(tor.blocker_ar.is_some());
        let search = models
            .iter()
            .find(|m| m.service == ServiceId::Search)
            .unwrap();
        assert!(search.local_ready && search.local_mode_ar.is_some());

        // تفعيل صريح بلا وجهة: المحلي يفتح الزر، الخادم لا.
        services.rows_with_endpoints(&|_| None, &|id| ServiceDecision {
            enabled: id == ServiceId::Search,
            consent: false,
        });
        let models = services.page_models();
        let search = models
            .iter()
            .find(|m| m.service == ServiceId::Search)
            .unwrap();
        assert_eq!(search.gate, Gate::NotConfigured);
        assert!(!search.server_ready && search.primary_enabled);

        // وجهة لكل خدمة + موافقة: خادم محلي جاهز، ووجهة
        // Brave لأي خدمة تسقط لغير مهيأة.
        services.rows_with_endpoints(
            &|id| {
                Some(if id == ServiceId::Talk {
                    "https://talk.brave.com".to_string()
                } else {
                    "http://localhost:8443".to_string()
                })
            },
            &|_| ServiceDecision {
                enabled: true,
                consent: true,
            },
        );
        let models = services.page_models();
        let sync = models
            .iter()
            .find(|m| m.service == ServiceId::Sync)
            .unwrap();
        assert!(sync.server_ready && sync.primary_enabled);
        let talk = models
            .iter()
            .find(|m| m.service == ServiceId::Talk)
            .unwrap();
        assert_eq!(talk.gate, Gate::NotConfigured);
        assert!(!talk.server_ready);
        assert_eq!(
            endpoint_config_key(ServiceId::Talk),
            "service_talk_endpoint"
        );
        assert!(ServiceId::from_key("vpn").is_none());
        assert!(ServiceId::from_code(13).is_none());
        assert_eq!(
            decision_from_config_values("1", "yes"),
            ServiceDecision {
                enabled: true,
                consent: false
            }
        );
        assert_eq!(gate_label_ar(Gate::NeedsConsent), "تحتاج موافقتك الصريحة");
    }
}
