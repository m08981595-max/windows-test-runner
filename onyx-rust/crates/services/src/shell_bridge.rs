//! جسر shell: سطح جاهز يستدعيه مالك shell عبر واجهات
//! الخدمة الحالية دون أن يعدّل هذا الفريق `Cargo`/`lib`
//! في shell أو `cef-host` أو صفحات الأسرار. الصفوف بنفس
//! مواضع ظهور Brave (إعدادات/شريط جانبي/NTP/شريط أدوات)
//! وبهويتنا، والبوابة بمعنى `ServiceGate` الحالي في
//! `link_crates.rs` موسّعة بحالتي الجاهزية الصريحتين.
//!
//! خطاف المالك الباقي صراحة (عيب TEAM7-SVC-HOST-01):
//! إضافة اعتماد `onyx-rust-services` إلى shell واستدعاء
//! [`surface_rows`] من صفحاته؛ حتى يحدث لا يتغير سلوك
//! المتصفح الحي ولا يُدّعى غير ذلك.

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
            "قياس اختياري بلا هوية",
            Surface::Settings,
            "إدارة الموافقة",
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
        ServiceId::Vpn => ("VPN", "اتصال خاص بمناطقنا", Surface::Toolbar, "اتصال"),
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
    pub vpn: crate::vpn::VpnService,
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
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sixteen_rows_fail_closed_by_default() {
        let services = OwnServices::new();
        let rows = services.rows();
        assert_eq!(rows.len(), 16);
        assert!(rows.iter().all(|r| r.gate == Gate::DisabledByDecision));
        assert!(rows.iter().all(|r| !r.title.contains("Brave")));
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
}
