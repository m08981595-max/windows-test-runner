//! TEAM8-HOST-SURFACES — أسطح قرار/حالة للجسور التي
//! بقيت بلا سطح مضيف/صفحة في `TEAM7-FINAL-VERIFY`
//! (و`TEAM7-INTEGRATION`): DRM/Widevine، معاينة PDF،
//! حكم التهديد، أصل المحفظة، عمر أذونات الموقع،
//! قائمة الإضافات الخبيثة، مجدول تحديث المكوّنات،
//! ثبات prefs الوضع الخاص، وتنفيذ PSST في الصفحة.
//!
//! ما هنا: [`HostSurfaces`] طبقة حالة واحدة فوق
//! [`LinkRuntime`] القائم (لا حالة بروفايل ثانية):
//! كل حدث مضيف/صفحة مستقبلي يدخل هنا فيُحسم بقرار
//! الجسر المترجم نفسه، تُحفظ حالته المعلّقة (طلب
//! موافقة، تحذير، إشعار، خطوة تنفيذ...) بلا تكرار،
//! ويرجع فعل مكتوب النوع وبوابة صريحة لما يجب أن
//! يفعله المضيف أو ما ينتظر خدمتنا المقابلة.
//!
//! ما ليس هنا صراحة: لا تنفيذ CEF ولا Windows ولا
//! صفحة داخلية ولا جلب خادمي ولا تفعيل CDM ولا رسم
//! PDF ولا تنفيذ سكربت في صفحة. كل نتيجة تقول ذلك
//! بنوعها (`PendingHost`/`NeedsOwnService`) بدل
//! ادعاء إتمام. ربط هذه الطبقة بـ`integration.rs`/
//! FFI/الصفحات خطاف مالكيها (خارج نطاق TEAM8)،
//! وهي جاهزة لهم بواجهة مختبرة أدناه.

use std::collections::BTreeMap;
use std::path::Path;

use onyx_rust_media::bounds::BuildFlags;

use crate::data_stage4::{
    lifetime_expired, lifetime_expiry, DrmOptInDecision, LifetimeExpiry, SitePermission,
    ASK_WIDEVINE_INSTALL_PREF, WIDEVINE_OPTED_IN_PREF,
};
use crate::link_bridges::{LinkRuntime, ThreatAction};
use crate::link_crates::PsstExecutionStep;

/// بوابة تنفيذ أي سطح: من يملك الخطوة التالية فعلًا.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HostGate {
    /// القرار والحالة جاهزان؛ على المضيف/الصفحة
    /// تطبيق الفعل المرجع (عرض/رسم/تنفيذ) — لم يحدث بعد.
    PendingHost,
    /// الخطوة التالية خدمة مقابلنا (جلب قائمة/مكوّن/
    /// CDM/مصدر حكم) لم تقم؛ لا نقطة Brave تُطلب.
    NeedsOwnService,
    /// القرار نفسه يمنع الفعل؛ لا خطوة تالية.
    BlockedByDecision,
}

/// معرّف حالة معلّقة داخل [`HostSurfaces`] وحده.
pub type PendingId = u64;

// ---------- DRM / Widevine ----------

/// فعل سطح DRM بعد قرار الجسر المترجم.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DrmAction {
    /// موافقة قائمة؛ تفعيل CDM الفعلي عند مقابلنا.
    PlayPendingCdmActivation,
    /// اعرض طلب الموافقة؛ مكرر الأصل نفسه يرجع
    /// المعرّف نفسه بلا طلب ثانٍ معلّق.
    ShowOptInPrompt { prompt_id: PendingId },
    /// لا تشغيل ولا عرض (Tor/رفض سابق/لم تطلب الصفحة).
    Blocked,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DrmOutcome {
    pub decision: DrmOptInDecision,
    pub action: DrmAction,
    pub gate: HostGate,
}

/// رد المستخدم على طلب موافقة Widevine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DrmPromptAnswer {
    Accept,
    Decline,
    DeclineDontAskAgain,
}

/// نتيجة حسم طلب موافقة: كتابات prefs بأسماء الجسر
/// المترجمة يطبّقها المضيف على سجل prefs، والفعل
/// التالي. الرفض العادي بلا كتابة pref (لا نخترع
/// دلالة رفض لم تثبت من الجسر).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DrmResolution {
    pub origin: String,
    pub pref_writes: Vec<(&'static str, bool)>,
    pub action: DrmAction,
    pub gate: HostGate,
}

// ---------- معاينة PDF ----------

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PdfPreviewAction {
    /// ارسم bitmap بهذا الحجم عند المضيف؛ لم يُرسم هنا.
    RenderBitmapPendingHost { width: i32, height: i32 },
    /// حجم صفحة غير صالح (غير موجب/غير منتهٍ) أو
    /// رابط فارغ: رفض صريح بلا حالة محفوظة.
    RejectedInvalidInput,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PdfPreviewOutcome {
    pub action: PdfPreviewAction,
    pub gate: HostGate,
}

// ---------- حكم التهديد ----------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThreatOutcome {
    pub action: ThreatAction,
    /// تحذير معلّق للعرض عند `Block`/`UnknownNeverSafe`؛
    /// `Allow` يمسح تحذير الموضوع نفسه ولا يخلق واحدًا.
    pub warning_id: Option<PendingId>,
    pub gate: HostGate,
}

// ---------- أصل المحفظة ----------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WalletAction {
    /// أصل مقبول: اعرض طلب المحفظة؛ مكرر الأصل
    /// نفسه يرجع المعرّف نفسه.
    ShowWalletPrompt { request_id: PendingId },
    /// أصل غير مقبول (منه حساب فارغ وحده): لا عرض.
    RejectOrigin,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WalletOutcome {
    pub accepted: bool,
    pub sanitized_account_count: usize,
    pub action: WalletAction,
    pub gate: HostGate,
}

// ---------- عمر أذونات الموقع ----------

/// ثبات انتهاء الإذن على القرص: عمود TSV رابع لم
/// يقم عند مالك التخزين، فالحالة ذاكرية صراحة.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PermissionPersistence {
    InMemoryOnlyTsvColumnMissing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PermissionGrantOutcome {
    pub expiry: LifetimeExpiry,
    pub persistence: PermissionPersistence,
}

// ---------- الإضافات الخبيثة ----------

/// إشعار إضافة عُطّلت بالمسح، معلّق حتى يعترف به
/// سطح الإضافات؛ سطح Brave API كما قرار الجسر.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtensionNotice {
    pub extension_id: String,
    pub brave_api_permissions: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MalwareOutcome {
    /// هل عمل المسح فعلًا (حارسا قاعدة Safe
    /// Browsing وخدمة الإضافات) أم توقف عند البوابة؟
    pub sweep_ran: bool,
    pub disabled_ids: Vec<String>,
    pub notices: Vec<ExtensionNotice>,
    pub gate: HostGate,
}

// ---------- مجدول تحديث المكوّنات ----------

/// مدخلات قرار تحديث المكوّنات كما يمررها المضيف
/// من أعلامه/سياسته؛ القرار نفسه مترجم في الجسر.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ComponentUpdateInputs {
    pub is_component_update_disabled: bool,
    pub allow_switch_present: bool,
    pub enable_updater: bool,
    pub is_mac: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ComponentScheduleAction {
    /// مجدول؛ الجلب عند الاستحقاق خدمة مقابلنا.
    Scheduled,
    /// قرار الجسر يمنع التشغيل: لا جدولة قائمة.
    DisabledByDecision,
    /// فترة غير موجبة: رفض صريح بلا تغيير جدولة.
    RejectedInvalidInterval,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ComponentScheduleOutcome {
    pub may_run: bool,
    pub omaha4_built_for: bool,
    pub next_due_unix: Option<i64>,
    pub action: ComponentScheduleAction,
    pub gate: HostGate,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ComponentTickAction {
    /// استحق الآن؛ أُعيدت جدولته من الآن (لا دفعة
    /// تعويض عن فترات فائتة) والجلب عند مقابلنا.
    DuePendingOwnServiceFetch,
    NotDue {
        next_due_unix: i64,
    },
    /// لا جدولة قائمة أصلًا.
    NotScheduled,
    /// صار القرار مانعًا فأُلغيت الجدولة.
    DisabledByDecision,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ComponentTickOutcome {
    pub action: ComponentTickAction,
    pub gate: HostGate,
}

// ---------- prefs الوضع الخاص ----------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrivatePrefAction {
    /// pref ثابت في الخاص بقائمة الكريت: كتابة
    /// معلّقة يصرّفها كاتب ملف المضيف.
    PersistPendingHost,
    /// غير ثابت: قيمة جلسة ذاكرية تموت بإغلاق الخاص.
    SessionOnly,
    /// اسم فارغ: رفض بلا حالة.
    RejectedEmptyName,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PrivatePrefOutcome {
    pub persists_to_disk: bool,
    pub action: PrivatePrefAction,
    pub gate: HostGate,
}

// ---------- تنفيذ PSST في الصفحة ----------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PsstPageAction {
    /// خطوات جديدة معلّقة لتنفيذ المضيف في الصفحة.
    ExecuteInPagePendingHost,
    /// كل الخطوات المطابقة معلّقة أصلًا بلا تكرار.
    AlreadyPending,
    /// قواعد مطابقة حُجبت لغياب سكربتاتها.
    MissingScriptsBlocked,
    NoMatchingRules,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PsstPageOutcome {
    /// الخطوات الجديدة فقط؛ المعلّقة سابقًا لا تُعاد.
    pub new_steps: Vec<PsstExecutionStep>,
    pub already_pending: usize,
    pub missing_script_rules: Vec<String>,
    pub action: PsstPageAction,
    pub gate: HostGate,
}

/// عدّادات المعلّق لشارة/صفحة المضيف في نظرة واحدة.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct HostPendingCounts {
    pub drm_prompts: usize,
    pub threat_warnings: usize,
    pub wallet_requests: usize,
    pub extension_notices: usize,
    pub psst_steps: usize,
    pub persistent_pref_writes: usize,
    pub component_next_due_unix: Option<i64>,
}

struct ComponentSchedule {
    interval_secs: i64,
    next_due_unix: i64,
}

/// حالة الأسطح المعلّقة لبروفايل واحد. القرارات
/// نفسها من جسور [`LinkRuntime`]/الكريتات؛ هنا
/// دورة حياة العرض/الاعتراف/الجدولة فقط.
#[derive(Default)]
pub struct HostSurfaces {
    next_id: PendingId,
    drm_prompts: Vec<(PendingId, String)>,
    threat_warnings: Vec<(PendingId, String, ThreatAction)>,
    wallet_requests: Vec<(PendingId, String)>,
    /// (أصل، إذن، انتهاء): مفتاح مركّب هنا، بخلاف
    /// مخزن `LinkRuntime` الأصلي وحده؛ هذا السجل هو
    /// ما يقرأه سطح الأذونات حتى يقوم عمود TSV.
    permission_expiries: Vec<(String, SitePermission, LifetimeExpiry)>,
    extension_notices: Vec<ExtensionNotice>,
    component_schedule: Option<ComponentSchedule>,
    session_prefs: BTreeMap<String, String>,
    persistent_pref_writes: Vec<(String, String)>,
    pdf_previews: Vec<(String, (i32, i32))>,
    /// (رابط، قاعدة، إصدار) خطوات PSST المعلّقة.
    psst_pending: Vec<(String, String, i32)>,
}

impl HostSurfaces {
    pub fn new() -> Self {
        Self::default()
    }

    fn alloc_id(&mut self) -> PendingId {
        self.next_id += 1;
        self.next_id
    }

    // ---- DRM / Widevine ----
    /// طلب Widevine من صفحة: قرار الجسر بمصدر Tor من
    /// حالة الكريت المربوطة. طلب العرض يُعلَّق مرة
    /// واحدة لكل أصل؛ أصل فارغ يُحظر بلا طلب.
    pub fn on_drm_request(
        &mut self,
        runtime: &LinkRuntime,
        origin: &str,
        flags: BuildFlags,
        widevine_opted_in: bool,
        ask_widevine_install: bool,
        page_requested_widevine: bool,
    ) -> DrmOutcome {
        // EME سياق آمن وحده (TEAM12): أصل فارغ/http
        // بعيد/فاسد يُحظر بلا prompt معلّق، كما حد
        // المضيف الحي `host_gates::drm_boundary`.
        if !crate::gates::secure_origin(origin) {
            return DrmOutcome {
                decision: DrmOptInDecision::Blocked,
                action: DrmAction::Blocked,
                gate: HostGate::BlockedByDecision,
            };
        }
        let decision = runtime.on_drm_request(
            flags,
            widevine_opted_in,
            ask_widevine_install,
            page_requested_widevine,
        );
        match decision {
            DrmOptInDecision::PlayWithWidevine => {
                self.drm_prompts.retain(|(_, o)| o != origin);
                DrmOutcome {
                    decision,
                    action: DrmAction::PlayPendingCdmActivation,
                    gate: HostGate::NeedsOwnService,
                }
            }
            DrmOptInDecision::AskUserToEnable => {
                // سقف معلّق (TEAM12): أصول جديدة بلا
                // حد لا تنمّي حالة المضيف؛ القائم يلتحق.
                if self.drm_prompts.len() >= 64
                    && !self.drm_prompts.iter().any(|(_, o)| o == origin)
                {
                    return DrmOutcome {
                        decision: DrmOptInDecision::Blocked,
                        action: DrmAction::Blocked,
                        gate: HostGate::BlockedByDecision,
                    };
                }
                let prompt_id = match self.drm_prompts.iter().find(|(_, o)| o == origin) {
                    Some((id, _)) => *id,
                    None => {
                        let id = self.alloc_id();
                        self.drm_prompts.push((id, origin.to_string()));
                        id
                    }
                };
                DrmOutcome {
                    decision,
                    action: DrmAction::ShowOptInPrompt { prompt_id },
                    gate: HostGate::PendingHost,
                }
            }
            DrmOptInDecision::Blocked => {
                self.drm_prompts.retain(|(_, o)| o != origin);
                DrmOutcome {
                    decision,
                    action: DrmAction::Blocked,
                    gate: HostGate::BlockedByDecision,
                }
            }
        }
    }

    /// حسم طلب موافقة معلّق مرة واحدة؛ معرّف مجهول
    /// أو محسوم سابقًا يرجع `None` بلا كتابات.
    pub fn resolve_drm_prompt(
        &mut self,
        prompt_id: PendingId,
        answer: DrmPromptAnswer,
    ) -> Option<DrmResolution> {
        let pos = self
            .drm_prompts
            .iter()
            .position(|(id, _)| *id == prompt_id)?;
        let (_, origin) = self.drm_prompts.remove(pos);
        Some(match answer {
            DrmPromptAnswer::Accept => DrmResolution {
                origin,
                pref_writes: vec![(WIDEVINE_OPTED_IN_PREF, true)],
                action: DrmAction::PlayPendingCdmActivation,
                gate: HostGate::NeedsOwnService,
            },
            DrmPromptAnswer::Decline => DrmResolution {
                origin,
                pref_writes: Vec::new(),
                action: DrmAction::Blocked,
                gate: HostGate::BlockedByDecision,
            },
            DrmPromptAnswer::DeclineDontAskAgain => DrmResolution {
                origin,
                pref_writes: vec![(ASK_WIDEVINE_INSTALL_PREF, false)],
                action: DrmAction::Blocked,
                gate: HostGate::BlockedByDecision,
            },
        })
    }

    // ---- معاينة PDF ----
    /// طلب معاينة PDF: حجم bitmap بحساب media
    /// المترجم، محفوظ آخر حجم لكل رابط. الرسم عند
    /// المضيف؛ مدخل فاسد يُرفض بلا حالة.
    pub fn on_pdf_preview(
        &mut self,
        runtime: &LinkRuntime,
        url: &str,
        width_points: f32,
        height_points: f32,
    ) -> PdfPreviewOutcome {
        // مخطط معاينة معروف وحجم صفحة ضمن حد PDF
        // (14400pt) ورابط محدود (TEAM12): لا حالة
        // محفوظة لـdata:/javascript:/عملاق.
        let scheme_ok = ["file://", "https://", "http://"]
            .iter()
            .any(|s| url.to_ascii_lowercase().starts_with(s));
        if url.is_empty()
            || url.len() > 8192
            || !scheme_ok
            || url.chars().any(|c| c.is_whitespace() || c.is_control())
            || !width_points.is_finite()
            || !height_points.is_finite()
            || width_points <= 0.0
            || height_points <= 0.0
            || width_points > 14_400.0
            || height_points > 14_400.0
        {
            return PdfPreviewOutcome {
                action: PdfPreviewAction::RejectedInvalidInput,
                gate: HostGate::BlockedByDecision,
            };
        }
        let (width, height) = runtime.on_pdf_preview(width_points, height_points);
        if width <= 0 || height <= 0 {
            return PdfPreviewOutcome {
                action: PdfPreviewAction::RejectedInvalidInput,
                gate: HostGate::BlockedByDecision,
            };
        }
        self.pdf_previews.retain(|(u, _)| u != url);
        self.pdf_previews.push((url.to_string(), (width, height)));
        if self.pdf_previews.len() > 64 {
            self.pdf_previews.remove(0);
        }
        PdfPreviewOutcome {
            action: PdfPreviewAction::RenderBitmapPendingHost { width, height },
            gate: HostGate::PendingHost,
        }
    }
    pub fn pdf_preview_size_for(&self, url: &str) -> Option<(i32, i32)> {
        self.pdf_previews
            .iter()
            .find(|(u, _)| u == url)
            .map(|(_, size)| *size)
    }

    // ---- حكم التهديد ----
    /// تقرير تهديد لموضوع (رابط/تنزيل): حكما الجسر
    /// مجمّعين؛ المجهول تحذير معلّق لا آمن أبدًا،
    /// و`Allow` وحده يمسح تحذير الموضوع.
    pub fn on_threat_report(
        &mut self,
        runtime: &LinkRuntime,
        subject: &str,
        safety_net_threats: &[i32],
        safe_browsing_threat_type: i32,
    ) -> ThreatOutcome {
        let action = runtime.on_threat_report(safety_net_threats, safe_browsing_threat_type);
        self.register_threat_action(subject, action)
    }

    /// TEAM10-GATES: تقرير تهديد بحكم محلي حقيقي
    /// (`gates::assess_local_threat`) مدموج مع حكم
    /// مصدر خارجي إن وُجد؛ الحجب من أي طرف يفوز
    /// والمحلي وحده لا يصنع سماحًا. دورة التحذير
    /// المعلّق نفسها، والحكم المحلي يرجع بدليله.
    pub fn on_threat_report_local(
        &mut self,
        subject: &str,
        filename: &str,
        content: Option<&[u8]>,
        list: Option<&crate::gates::LocalThreatList>,
        now_unix: i64,
        remote: ThreatAction,
    ) -> (ThreatOutcome, crate::gates::LocalThreatVerdict) {
        let local = crate::gates::assess_local_threat(subject, filename, content, list, now_unix);
        let merged = crate::gates::merge_threat_actions(local.action, remote);
        (self.register_threat_action(subject, merged), local)
    }

    fn register_threat_action(&mut self, subject: &str, action: ThreatAction) -> ThreatOutcome {
        match action {
            ThreatAction::Allow => {
                self.threat_warnings.retain(|(_, s, _)| s != subject);
                ThreatOutcome {
                    action,
                    warning_id: None,
                    gate: HostGate::PendingHost,
                }
            }
            ThreatAction::Block | ThreatAction::UnknownNeverSafe => {
                // سقف معلّق (TEAM12): موضوع جديد فوق
                // السقف يرجع فعله بلا معرّف تحذير محفوظ
                // (المضيف يرى Block/Unknown في النتيجة
                // نفسها) ولا تنمو الحالة بلا حد.
                let at_cap = self.threat_warnings.len() >= 256 || subject.len() > 8192;
                let existing = self
                    .threat_warnings
                    .iter_mut()
                    .find(|(_, s, _)| s == subject);
                let warning_id = match existing {
                    Some((id, _, saved)) => {
                        *saved = action;
                        Some(*id)
                    }
                    None if at_cap => None,
                    None => {
                        let id = self.alloc_id();
                        self.threat_warnings.push((id, subject.to_string(), action));
                        Some(id)
                    }
                };
                ThreatOutcome {
                    action,
                    warning_id,
                    // مصدر الحكم نفسه خدمة مقابلنا؛
                    // العرض عند المضيف بعد وصوله.
                    gate: HostGate::PendingHost,
                }
            }
        }
    }
    /// اعتراف بعرض التحذير يزيله من المعلّق فقط؛
    /// لا يحوّل `Block`/`Unknown` إلى سماح.
    pub fn acknowledge_threat_warning(&mut self, warning_id: PendingId) -> bool {
        let before = self.threat_warnings.len();
        self.threat_warnings.retain(|(id, _, _)| *id != warning_id);
        self.threat_warnings.len() != before
    }
    pub fn pending_threat_warnings(&self) -> Vec<(PendingId, String, ThreatAction)> {
        self.threat_warnings.clone()
    }

    // ---- أصل المحفظة ----
    /// طلب محفظة من موقع: قبول الأصل وحارس الحساب
    /// الفارغ بقراري الجسر؛ المقبول وحده يُعلَّق
    /// للعرض، مرة واحدة لكل أصل.
    pub fn on_wallet_origin_request(
        &mut self,
        runtime: &LinkRuntime,
        origin: &str,
        accounts: &[String],
    ) -> WalletOutcome {
        let (accepted, sanitized_account_count) =
            runtime.on_wallet_origin_request(origin, accounts);
        if !accepted || origin.is_empty() {
            self.wallet_requests.retain(|(_, o)| o != origin);
            return WalletOutcome {
                accepted: false,
                sanitized_account_count,
                action: WalletAction::RejectOrigin,
                gate: HostGate::BlockedByDecision,
            };
        }
        let request_id = match self.wallet_requests.iter().find(|(_, o)| o == origin) {
            Some((id, _)) => *id,
            None => {
                let id = self.alloc_id();
                self.wallet_requests.push((id, origin.to_string()));
                id
            }
        };
        WalletOutcome {
            accepted: true,
            sanitized_account_count,
            action: WalletAction::ShowWalletPrompt { request_id },
            gate: HostGate::PendingHost,
        }
    }
    /// حسم طلب محفظة معلّق؛ يرجع (الأصل، موافقة
    /// المستخدم). مجهول/محسوم سابقًا `None`.
    pub fn resolve_wallet_request(
        &mut self,
        request_id: PendingId,
        approved: bool,
    ) -> Option<(String, bool)> {
        let pos = self
            .wallet_requests
            .iter()
            .position(|(id, _)| *id == request_id)?;
        let (_, origin) = self.wallet_requests.remove(pos);
        Some((origin, approved))
    }

    // ---- عمر أذونات الموقع ----
    /// منح إذن بخيار عمر من واجهة الإذن: الانتهاء
    /// المترجم يُحفظ بمفتاح (أصل، إذن) فلا يدهس
    /// إذنٌ آخر للأصل نفسه. خيار فاسد أو اسم فارغ
    /// يُرفض بلا حفظ.
    pub fn on_permission_grant(
        &mut self,
        origin: &str,
        permission: SitePermission,
        lifetime_option_index: usize,
        now_unix: i64,
    ) -> Option<PermissionGrantOutcome> {
        if origin.is_empty() {
            return None;
        }
        let expiry = lifetime_expiry(lifetime_option_index, now_unix)?;
        self.permission_expiries
            .retain(|(o, p, _)| !(o == origin && *p == permission));
        self.permission_expiries
            .push((origin.to_string(), permission, expiry));
        Some(PermissionGrantOutcome {
            expiry,
            persistence: PermissionPersistence::InMemoryOnlyTsvColumnMissing,
        })
    }
    pub fn permission_expiry(
        &self,
        origin: &str,
        permission: SitePermission,
    ) -> Option<LifetimeExpiry> {
        self.permission_expiries
            .iter()
            .find(|(o, p, _)| o == origin && *p == permission)
            .map(|(_, _, expiry)| *expiry)
    }
    /// مسح المنتهي بوقته؛ `PageClose`/`Forever` يبقيان.
    pub fn sweep_expired_permissions(&mut self, now_unix: i64) -> Vec<(String, SitePermission)> {
        let mut removed = Vec::new();
        self.permission_expiries
            .retain(|(origin, permission, expiry)| {
                let expired = match expiry {
                    LifetimeExpiry::AtUnix(at) => lifetime_expired(*at, now_unix),
                    LifetimeExpiry::PageClose | LifetimeExpiry::Forever => false,
                };
                if expired {
                    removed.push((origin.clone(), *permission));
                }
                !expired
            });
        removed
    }
    /// إغلاق صفحة: أذونات `PageClose` لأصلها تموت معها.
    pub fn on_page_close(&mut self, origin: &str) -> usize {
        let before = self.permission_expiries.len();
        self.permission_expiries
            .retain(|(o, _, expiry)| !(o == origin && *expiry == LifetimeExpiry::PageClose));
        before - self.permission_expiries.len()
    }
    pub fn active_permissions(&self) -> Vec<(String, SitePermission, LifetimeExpiry)> {
        self.permission_expiries.clone()
    }

    // ---- الإضافات الخبيثة ----
    /// تحديث قائمة خبيثة وصل مدخلًا (جلبها مقابلنا):
    /// المسح المترجم يعطّل المدرجة فعلًا عند تحقق
    /// حارسيه، والمعطّلة تصير إشعارات معلّقة بلا
    /// تكرار. حارس ناقص = لا مسح ولا إشعار ولا لمس
    /// للإضافات، وبوابته صريحة.
    pub fn on_extension_blocklist_update(
        &mut self,
        runtime: &mut LinkRuntime,
        safe_browsing_database_ready: bool,
        extension_service_present: bool,
        blocklisted_ids: &[String],
        channel: &str,
    ) -> MalwareOutcome {
        let sweep_ran = safe_browsing_database_ready && extension_service_present;
        let (disabled_ids, api_surface) = runtime.on_extension_blocklist_update(
            safe_browsing_database_ready,
            extension_service_present,
            blocklisted_ids,
            channel,
        );
        let mut notices = Vec::new();
        if sweep_ran {
            for id in &disabled_ids {
                let notice = ExtensionNotice {
                    extension_id: id.clone(),
                    brave_api_permissions: api_surface
                        .iter()
                        .find(|(ext_id, _)| ext_id == id)
                        .map(|(_, perms)| perms.clone())
                        .unwrap_or_default(),
                };
                if !self
                    .extension_notices
                    .iter()
                    .any(|n| n.extension_id == notice.extension_id)
                {
                    self.extension_notices.push(notice.clone());
                }
                notices.push(notice);
            }
        }
        MalwareOutcome {
            sweep_ran,
            disabled_ids,
            notices,
            gate: if sweep_ran {
                HostGate::PendingHost
            } else {
                HostGate::NeedsOwnService
            },
        }
    }
    pub fn acknowledge_extension_notice(&mut self, extension_id: &str) -> bool {
        let before = self.extension_notices.len();
        self.extension_notices
            .retain(|n| n.extension_id != extension_id);
        self.extension_notices.len() != before
    }
    pub fn pending_extension_notices(&self) -> Vec<ExtensionNotice> {
        self.extension_notices.clone()
    }

    // ---- مجدول تحديث المكوّنات ----
    /// جدولة فحص مكوّنات بفترة يمررها المنادي (لا
    /// فترة Brave مخترعة هنا): قرارا updater
    /// المترجمان يحسمان الجواز وOmaha4، والمانع
    /// يلغي أي جدولة قائمة.
    pub fn schedule_component_update(
        &mut self,
        runtime: &LinkRuntime,
        now_unix: i64,
        interval_secs: i64,
        inputs: ComponentUpdateInputs,
    ) -> ComponentScheduleOutcome {
        let (may_run, omaha4_built_for) = runtime.on_component_update_check(
            inputs.is_component_update_disabled,
            inputs.allow_switch_present,
            inputs.enable_updater,
            inputs.is_mac,
        );
        if interval_secs <= 0 {
            return ComponentScheduleOutcome {
                may_run,
                omaha4_built_for,
                next_due_unix: self.component_schedule.as_ref().map(|s| s.next_due_unix),
                action: ComponentScheduleAction::RejectedInvalidInterval,
                gate: HostGate::BlockedByDecision,
            };
        }
        if !may_run {
            self.component_schedule = None;
            return ComponentScheduleOutcome {
                may_run,
                omaha4_built_for,
                next_due_unix: None,
                action: ComponentScheduleAction::DisabledByDecision,
                gate: HostGate::BlockedByDecision,
            };
        }
        let next_due_unix = now_unix.saturating_add(interval_secs);
        self.component_schedule = Some(ComponentSchedule {
            interval_secs,
            next_due_unix,
        });
        ComponentScheduleOutcome {
            may_run,
            omaha4_built_for,
            next_due_unix: Some(next_due_unix),
            action: ComponentScheduleAction::Scheduled,
            gate: HostGate::NeedsOwnService,
        }
    }
    /// نبضة مجدول المضيف: عند الاستحقاق يُعاد
    /// الجدولة من الآن والجلب عند مقابلنا؛ قرار
    /// مانع جديد يلغي الجدولة فورًا.
    pub fn on_component_update_tick(
        &mut self,
        runtime: &LinkRuntime,
        now_unix: i64,
        inputs: ComponentUpdateInputs,
    ) -> ComponentTickOutcome {
        let (may_run, _) = runtime.on_component_update_check(
            inputs.is_component_update_disabled,
            inputs.allow_switch_present,
            inputs.enable_updater,
            inputs.is_mac,
        );
        if !may_run {
            self.component_schedule = None;
            return ComponentTickOutcome {
                action: ComponentTickAction::DisabledByDecision,
                gate: HostGate::BlockedByDecision,
            };
        }
        let Some(schedule) = &mut self.component_schedule else {
            return ComponentTickOutcome {
                action: ComponentTickAction::NotScheduled,
                gate: HostGate::BlockedByDecision,
            };
        };
        if now_unix < schedule.next_due_unix {
            return ComponentTickOutcome {
                action: ComponentTickAction::NotDue {
                    next_due_unix: schedule.next_due_unix,
                },
                gate: HostGate::NeedsOwnService,
            };
        }
        schedule.next_due_unix = now_unix.saturating_add(schedule.interval_secs);
        ComponentTickOutcome {
            action: ComponentTickAction::DuePendingOwnServiceFetch,
            gate: HostGate::NeedsOwnService,
        }
    }
    pub fn component_next_due_unix(&self) -> Option<i64> {
        self.component_schedule.as_ref().map(|s| s.next_due_unix)
    }

    // ---- prefs الوضع الخاص ----
    /// كتابة pref من نافذة خاصة: قائمة ثبات الكريت
    /// تحسم مصيرها — ثابتة تُعلَّق لكاتب ملف المضيف،
    /// وغيرها قيمة جلسة ذاكرية فقط. القيم لا تُسجَّل
    /// في أي سجل هنا.
    pub fn on_private_pref_write(
        &mut self,
        runtime: &LinkRuntime,
        pref_name: &str,
        value: &str,
    ) -> PrivatePrefOutcome {
        if pref_name.is_empty() {
            return PrivatePrefOutcome {
                persists_to_disk: false,
                action: PrivatePrefAction::RejectedEmptyName,
                gate: HostGate::BlockedByDecision,
            };
        }
        if runtime.incognito_pref_persists(pref_name) {
            self.session_prefs.remove(pref_name);
            self.persistent_pref_writes
                .retain(|(name, _)| name != pref_name);
            self.persistent_pref_writes
                .push((pref_name.to_string(), value.to_string()));
            PrivatePrefOutcome {
                persists_to_disk: true,
                action: PrivatePrefAction::PersistPendingHost,
                gate: HostGate::PendingHost,
            }
        } else {
            self.persistent_pref_writes
                .retain(|(name, _)| name != pref_name);
            self.session_prefs
                .insert(pref_name.to_string(), value.to_string());
            PrivatePrefOutcome {
                persists_to_disk: false,
                action: PrivatePrefAction::SessionOnly,
                gate: HostGate::PendingHost,
            }
        }
    }
    pub fn private_session_pref(&self, pref_name: &str) -> Option<&str> {
        self.session_prefs.get(pref_name).map(String::as_str)
    }
    /// تصريف كتابات الثابت المعلّقة لكاتب ملف المضيف.
    pub fn drain_persistent_pref_writes(&mut self) -> Vec<(String, String)> {
        std::mem::take(&mut self.persistent_pref_writes)
    }
    /// إغلاق الجلسة الخاصة: قيم الجلسة تموت هنا
    /// ويُعاد عددها؛ كتابات الثابت المعلّقة تبقى
    /// لتصريف المضيف ولا تسقط صامتًا.
    pub fn on_private_session_close(&mut self) -> usize {
        let cleared = self.session_prefs.len();
        self.session_prefs.clear();
        cleared
    }

    // ---- تنفيذ PSST في الصفحة ----
    /// صفحة وصلت: خطة PSST من الكريت المربوط
    /// (سكربتات مقروءة من مكوّن محلي) تُعلَّق خطواتها
    /// الجديدة بمفتاح (رابط، قاعدة، إصدار) بلا
    /// إعادة تنفيذ معلّق. التنفيذ نفسه عند المضيف.
    pub fn on_psst_page(
        &mut self,
        runtime: &mut LinkRuntime,
        url: &str,
        component_path: &Path,
    ) -> PsstPageOutcome {
        if url.is_empty() {
            return PsstPageOutcome {
                new_steps: Vec::new(),
                already_pending: 0,
                missing_script_rules: Vec::new(),
                action: PsstPageAction::NoMatchingRules,
                gate: HostGate::BlockedByDecision,
            };
        }
        let plan = runtime
            .linked_mut()
            .psst_execution_plan(url, component_path);
        let mut new_steps = Vec::new();
        let mut already_pending = 0;
        for step in plan.steps {
            let key = (url.to_string(), step.rule_name.clone(), step.version);
            if self.psst_pending.contains(&key) {
                already_pending += 1;
            } else {
                self.psst_pending.push(key);
                new_steps.push(step);
            }
        }
        let action = if !new_steps.is_empty() {
            PsstPageAction::ExecuteInPagePendingHost
        } else if already_pending > 0 {
            PsstPageAction::AlreadyPending
        } else if !plan.missing_script_rules.is_empty() {
            PsstPageAction::MissingScriptsBlocked
        } else {
            PsstPageAction::NoMatchingRules
        };
        PsstPageOutcome {
            new_steps,
            already_pending,
            missing_script_rules: plan.missing_script_rules,
            action,
            gate: match action {
                PsstPageAction::ExecuteInPagePendingHost | PsstPageAction::AlreadyPending => {
                    HostGate::PendingHost
                }
                PsstPageAction::MissingScriptsBlocked => HostGate::NeedsOwnService,
                PsstPageAction::NoMatchingRules => HostGate::BlockedByDecision,
            },
        }
    }
    /// اعتراف المضيف بتنفيذ خطوة معلّقة يزيلها؛
    /// مجهولة ترجع `false` بلا تغيير.
    pub fn acknowledge_psst_execution(&mut self, url: &str, rule_name: &str, version: i32) -> bool {
        let before = self.psst_pending.len();
        self.psst_pending
            .retain(|(u, r, v)| !(u == url && r == rule_name && *v == version));
        self.psst_pending.len() != before
    }
    pub fn pending_psst_steps(&self) -> Vec<(String, String, i32)> {
        self.psst_pending.clone()
    }

    /// TEAM9: قوائم المعلّق لصفحة المضيف الحية
    /// (`onyx://host-surfaces`) — قراءة فقط، الحسم
    /// بدوال الحسم نفسها أعلاه لا من الصفحة مباشرة.
    pub fn pending_drm_prompts(&self) -> Vec<(PendingId, String)> {
        self.drm_prompts.clone()
    }
    pub fn pending_wallet_requests(&self) -> Vec<(PendingId, String)> {
        self.wallet_requests.clone()
    }
    pub fn pdf_previews(&self) -> Vec<(String, (i32, i32))> {
        self.pdf_previews.clone()
    }
    pub fn private_session_pref_names(&self) -> Vec<String> {
        self.session_prefs.keys().cloned().collect()
    }

    // ---- TEAM10-GATES: بوابات الست من سطح القرار ----
    /// فحص CDM محلي موجود أصلًا؛ جلبه/تسجيله بوابتا
    /// خدمة/مضيف صريحتان في النتيجة (`gates::probe_cdm`).
    pub fn cdm_gate(
        &self,
        profile_dir: &Path,
        platform: crate::gates::CdmPlatform,
    ) -> crate::gates::CdmProbe {
        crate::gates::probe_cdm(profile_dir, platform)
    }
    /// خطة حقن مزوّد محفظة EIP-1193 بهوية ONYX
    /// (بند 32) محترمة لإعدادات البوابات؛ الحقن
    /// نفسه عند مضيف CEF.
    pub fn wallet_provider_gate(
        &self,
        settings: &crate::gates::GateSettings,
        origin: &str,
        chain_id_hex: &str,
        announce_uuid: &str,
    ) -> Option<crate::gates::WalletProviderPlan> {
        settings.wallet_plan(origin, chain_id_hex, announce_uuid)
    }
    /// رسم PDF نقطي محترم للإعداد؛ محرّك نظامي
    /// موجود وحده يرسم، وغيابه بوابة صريحة.
    pub fn pdf_raster_gate(
        &self,
        settings: &crate::gates::GateSettings,
        pdf_bytes: &[u8],
        page_index: u32,
        dpi: u32,
        work_dir: &Path,
    ) -> crate::gates::PdfRasterOutcome {
        settings.rasterize_pdf(pdf_bytes, page_index, dpi, work_dir)
    }
    /// جلب قائمة/مكوّن/PSST موقّع بالبصمة محترم
    /// للإعدادات؛ بلا وجهة مقابلنا بوابة خدمة صريحة.
    pub fn fetch_update_gate(
        &self,
        settings: &crate::gates::GateSettings,
        kind: crate::gates::UpdateKind,
        endpoint: Option<&str>,
        transport: Option<&mut dyn crate::gates::UpdateTransport>,
        profile_dir: &Path,
        now_unix: i64,
    ) -> crate::gates::UpdateOutcome {
        settings.fetch_update(kind, endpoint, transport, profile_dir, now_unix)
    }
    /// TEAM12-DRM-THREAT: خطة CDM مرخّصة بسلوك
    /// الأصل لعرض المضيف؛ `component_update_may_run`
    /// فيها هو إذن المضيف الوحيد لتشغيل محدّث
    /// مكوّنات CEF لجلب CDM، وقبلها يبقى معطّلًا
    /// فلا جلب قبل موافقة وترخيص كافٍ.
    pub fn drm_cdm_plan_gate(
        &self,
        settings: &crate::gates::GateSettings,
        is_tor_profile: bool,
        platform: crate::gates::CdmPlatform,
        license: crate::gates::WidevineLicenseState,
        probe: &crate::gates::CdmProbe,
    ) -> crate::gates::DrmCdmOutcome {
        crate::gates::drm_cdm_plan(settings, is_tor_profile, platform, license, probe)
    }
    /// TEAM12-DRM-THREAT: تحديث قائمة تهديد موقّعة
    /// من مصدر نظيرنا القابل للإعداد، بموافقة
    /// صريحة في الإعدادات قبل أي طلب شبكي. تثبيت
    /// قائمة جديدة لا يمسح تحذيرات معلّقة: إعادة
    /// تقييم الموضوعات بالحكم المحلي وحده تمسح،
    /// فلا «آمن» يُخترع من مجرد تحديث قائمة.
    pub fn threat_list_update_gate(
        &self,
        settings: &crate::gates::GateSettings,
        config: Option<&crate::gates::ThreatSourceConfig>,
        transport: Option<&mut dyn crate::gates::ThreatTransport>,
        profile_dir: &Path,
        now_unix: i64,
    ) -> crate::gates::ThreatUpdateOutcome {
        settings.update_threat_list(config, transport, profile_dir, now_unix)
    }
    /// TEAM12-DRM-THREAT: استعلام Enhanced ببادئة
    /// بصمة وحدها بعد وضع وموافقة صريحين؛ بناؤه
    /// محلي وإرساله لخدمة نظيرنا عيب صريح باقٍ.
    pub fn enhanced_threat_query_gate(
        &self,
        settings: &crate::gates::GateSettings,
        subject_url: Option<&str>,
        file_sha256: Option<&str>,
    ) -> Result<crate::gates::EnhancedThreatQuery, &'static str> {
        crate::gates::enhanced_threat_query(settings, subject_url, file_sha256)
    }

    /// عدّادات كل المعلّق لشارة/صفحة المضيف.
    pub fn pending_counts(&self) -> HostPendingCounts {
        HostPendingCounts {
            drm_prompts: self.drm_prompts.len(),
            threat_warnings: self.threat_warnings.len(),
            wallet_requests: self.wallet_requests.len(),
            extension_notices: self.extension_notices.len(),
            psst_steps: self.psst_pending.len(),
            persistent_pref_writes: self.persistent_pref_writes.len(),
            component_next_due_unix: self.component_next_due_unix(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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
    fn drm_prompt_dedup_resolve_and_tor_block() {
        let mut runtime = LinkRuntime::new();
        let mut surfaces = HostSurfaces::new();
        let out = surfaces.on_drm_request(
            &runtime,
            "https://video.test",
            desktop_flags(),
            false,
            true,
            true,
        );
        let DrmAction::ShowOptInPrompt { prompt_id } = out.action else {
            panic!("expected prompt, got {:?}", out.action);
        };
        assert_eq!(out.gate, HostGate::PendingHost);
        // مكرر الأصل نفسه: المعرّف نفسه بلا طلب ثانٍ.
        let again = surfaces.on_drm_request(
            &runtime,
            "https://video.test",
            desktop_flags(),
            false,
            true,
            true,
        );
        assert_eq!(again.action, DrmAction::ShowOptInPrompt { prompt_id });
        assert_eq!(surfaces.pending_counts().drm_prompts, 1);

        let resolved = surfaces
            .resolve_drm_prompt(prompt_id, DrmPromptAnswer::Accept)
            .unwrap();
        assert_eq!(resolved.pref_writes, vec![(WIDEVINE_OPTED_IN_PREF, true)]);
        assert_eq!(resolved.gate, HostGate::NeedsOwnService);
        // محسوم سابقًا لا يُحسم ثانية.
        assert!(surfaces
            .resolve_drm_prompt(prompt_id, DrmPromptAnswer::Accept)
            .is_none());

        // رفض مع عدم السؤال يكتب pref السؤال وحده.
        let out = surfaces.on_drm_request(
            &runtime,
            "https://other.test",
            desktop_flags(),
            false,
            true,
            true,
        );
        let DrmAction::ShowOptInPrompt { prompt_id } = out.action else {
            panic!("expected prompt");
        };
        let resolved = surfaces
            .resolve_drm_prompt(prompt_id, DrmPromptAnswer::DeclineDontAskAgain)
            .unwrap();
        assert_eq!(
            resolved.pref_writes,
            vec![(ASK_WIDEVINE_INSTALL_PREF, false)]
        );

        // Tor يحظر العرض، وأصل فارغ يحظر بلا حالة.
        runtime.linked_mut().on_tor_window(true, 9050);
        let out = surfaces.on_drm_request(
            &runtime,
            "https://video.test",
            desktop_flags(),
            false,
            true,
            true,
        );
        assert_eq!(out.action, DrmAction::Blocked);
        let out = surfaces.on_drm_request(&runtime, "", desktop_flags(), false, true, true);
        assert_eq!(out.action, DrmAction::Blocked);
        assert_eq!(surfaces.pending_counts().drm_prompts, 0);
        // طلب معلّق ثم موافقة قائمة من الإعدادات: يلغى المعلّق.
        runtime.linked_mut().on_tor_window(false, 0);
        let out = surfaces.on_drm_request(
            &runtime,
            "https://v.test",
            desktop_flags(),
            false,
            true,
            true,
        );
        assert!(matches!(out.action, DrmAction::ShowOptInPrompt { .. }));
        let out = surfaces.on_drm_request(
            &runtime,
            "https://v.test",
            desktop_flags(),
            true,
            true,
            true,
        );
        assert_eq!(out.action, DrmAction::PlayPendingCdmActivation);
        assert_eq!(surfaces.pending_counts().drm_prompts, 0);
    }

    #[test]
    fn pdf_preview_size_state_and_invalid_input() {
        let runtime = LinkRuntime::new();
        let mut surfaces = HostSurfaces::new();
        let out = surfaces.on_pdf_preview(&runtime, "https://a.test/doc.pdf", 72.0, 72.0);
        assert_eq!(
            out.action,
            PdfPreviewAction::RenderBitmapPendingHost {
                width: 300,
                height: 300
            }
        );
        assert_eq!(
            surfaces.pdf_preview_size_for("https://a.test/doc.pdf"),
            Some((300, 300))
        );
        for (url, w, h) in [
            ("", 72.0, 72.0),
            ("https://a.test/x.pdf", 0.0, 72.0),
            ("https://a.test/x.pdf", f32::NAN, 72.0),
            ("https://a.test/x.pdf", 72.0, f32::INFINITY),
        ] {
            let out = surfaces.on_pdf_preview(&runtime, url, w, h);
            assert_eq!(out.action, PdfPreviewAction::RejectedInvalidInput);
        }
        assert_eq!(surfaces.pdf_preview_size_for("https://a.test/x.pdf"), None);
    }

    #[test]
    fn threat_warning_lifecycle_unknown_never_safe() {
        let runtime = LinkRuntime::new();
        let mut surfaces = HostSurfaces::new();
        let out = surfaces.on_threat_report(&runtime, "https://a.test/file", &[], 999);
        assert_eq!(out.action, ThreatAction::UnknownNeverSafe);
        let warning_id = out.warning_id.unwrap();
        // تكرار التقرير نفسه لا يكدّس تحذيرًا ثانيًا.
        let again = surfaces.on_threat_report(&runtime, "https://a.test/file", &[], 999);
        assert_eq!(again.warning_id, Some(warning_id));
        assert_eq!(surfaces.pending_counts().threat_warnings, 1);
        // الاعتراف يزيل المعلّق فقط، وAllow وحده يمسح.
        assert!(surfaces.acknowledge_threat_warning(warning_id));
        assert!(!surfaces.acknowledge_threat_warning(warning_id));
        let out = surfaces.on_threat_report(&runtime, "https://a.test/file", &[], 999);
        assert!(out.warning_id.is_some());
        // حكم لا-تهديد صريح من المصدرين يمسح التحذير:
        // CSD_ALLOWLIST=16 في SafetyNet وNO_THREAT=0 في
        // Safe Browsing، بقيم الجسر المترجمة نفسها.
        let out = surfaces.on_threat_report(&runtime, "https://a.test/file", &[16], 0);
        assert_eq!(out.action, ThreatAction::Allow);
        assert_eq!(out.warning_id, None);
        assert_eq!(surfaces.pending_counts().threat_warnings, 0);
        // تهديد معروف (SOCIAL_ENGINEERING) يحجب بتحذير.
        let out = surfaces.on_threat_report(&runtime, "https://a.test/file", &[5], 0);
        assert_eq!(out.action, ThreatAction::Block);
        let block_id = out.warning_id.unwrap();
        // حكم أحدث للموضوع نفسه يحدّث التحذير في مكانه.
        let out = surfaces.on_threat_report(&runtime, "https://a.test/file", &[], 999);
        assert_eq!(out.warning_id, Some(block_id));
        assert_eq!(surfaces.pending_counts().threat_warnings, 1);
        assert_eq!(
            surfaces.pending_threat_warnings()[0].2,
            ThreatAction::UnknownNeverSafe
        );
    }

    #[test]
    fn wallet_origin_accept_reject_and_resolve() {
        let runtime = LinkRuntime::new();
        let mut surfaces = HostSurfaces::new();
        // حساب فارغ وحده لا يقبل أي أصل (REV4-15).
        let out =
            surfaces.on_wallet_origin_request(&runtime, "https://evil.test", &[String::new()]);
        assert_eq!(out.action, WalletAction::RejectOrigin);
        assert_eq!(surfaces.pending_counts().wallet_requests, 0);

        let accounts = vec![String::new(), "example.com".to_string()];
        let out = surfaces.on_wallet_origin_request(&runtime, "https://example.com", &accounts);
        assert!(out.accepted);
        assert_eq!(out.sanitized_account_count, 1);
        let WalletAction::ShowWalletPrompt { request_id } = out.action else {
            panic!("expected wallet prompt");
        };
        let again = surfaces.on_wallet_origin_request(&runtime, "https://example.com", &accounts);
        assert_eq!(again.action, WalletAction::ShowWalletPrompt { request_id });
        assert_eq!(
            surfaces.resolve_wallet_request(request_id, true),
            Some(("https://example.com".to_string(), true))
        );
        assert!(surfaces.resolve_wallet_request(request_id, true).is_none());
    }

    #[test]
    fn permission_lifetime_keyed_by_origin_and_permission() {
        let mut surfaces = HostSurfaces::new();
        assert!(surfaces
            .on_permission_grant("https://a.test", SitePermission::Camera, 99, 100)
            .is_none());
        assert!(surfaces
            .on_permission_grant("", SitePermission::Camera, 0, 100)
            .is_none());
        let cam = surfaces
            .on_permission_grant("https://a.test", SitePermission::Camera, 0, 100)
            .unwrap();
        assert_eq!(cam.expiry, LifetimeExpiry::PageClose);
        assert_eq!(
            cam.persistence,
            PermissionPersistence::InMemoryOnlyTsvColumnMissing
        );
        // إذن ثانٍ للأصل نفسه لا يدهس الأول.
        let mic = surfaces
            .on_permission_grant("https://a.test", SitePermission::Microphone, 3, 100)
            .unwrap();
        assert_eq!(mic.expiry, LifetimeExpiry::Forever);
        assert_eq!(surfaces.active_permissions().len(), 2);
        // مؤقّت ينتهي بمسحه وحده.
        let timed = surfaces
            .on_permission_grant("https://b.test", SitePermission::Camera, 1, 100)
            .unwrap();
        let LifetimeExpiry::AtUnix(at) = timed.expiry else {
            panic!("expected timed expiry");
        };
        assert!(surfaces.sweep_expired_permissions(at - 1).is_empty());
        assert_eq!(
            surfaces.sweep_expired_permissions(at),
            vec![("https://b.test".to_string(), SitePermission::Camera)]
        );
        // إغلاق الصفحة يقتل PageClose ويبقي Forever.
        assert_eq!(surfaces.on_page_close("https://a.test"), 1);
        assert_eq!(
            surfaces.permission_expiry("https://a.test", SitePermission::Microphone),
            Some(LifetimeExpiry::Forever)
        );
    }

    #[test]
    fn malware_sweep_notices_and_guard_gate() {
        let mut runtime = LinkRuntime::new();
        let mut surfaces = HostSurfaces::new();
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

        // حارس ناقص: لا مسح، لا تعطيل، بوابة خدمة صريحة.
        let out = surfaces.on_extension_blocklist_update(
            &mut runtime,
            false,
            true,
            std::slice::from_ref(&id),
            "stable",
        );
        assert!(!out.sweep_ran);
        assert_eq!(out.gate, HostGate::NeedsOwnService);
        assert!(runtime.extensions_mut().items[0].enabled);
        assert_eq!(surfaces.pending_counts().extension_notices, 0);

        let out = surfaces.on_extension_blocklist_update(
            &mut runtime,
            true,
            true,
            std::slice::from_ref(&id),
            "stable",
        );
        assert!(out.sweep_ran);
        assert_eq!(out.disabled_ids, vec![id.clone()]);
        assert_eq!(out.notices.len(), 1);
        assert!(!runtime.extensions_mut().items[0].enabled);
        assert_eq!(surfaces.pending_counts().extension_notices, 1);
        assert!(surfaces.acknowledge_extension_notice(&id));
        assert!(!surfaces.acknowledge_extension_notice(&id));
    }

    #[test]
    fn component_scheduler_due_reschedule_and_disable() {
        let runtime = LinkRuntime::new();
        let mut surfaces = HostSurfaces::new();
        let allowed = ComponentUpdateInputs {
            is_component_update_disabled: false,
            allow_switch_present: false,
            enable_updater: true,
            is_mac: false,
        };
        let disabled = ComponentUpdateInputs {
            is_component_update_disabled: true,
            ..allowed
        };
        // فترة فاسدة تُرفض بلا جدولة.
        let out = surfaces.schedule_component_update(&runtime, 1_000, 0, allowed);
        assert_eq!(out.action, ComponentScheduleAction::RejectedInvalidInterval);
        assert_eq!(surfaces.component_next_due_unix(), None);
        // تعطيل بلا switch سماح يمنع الجدولة.
        let out = surfaces.schedule_component_update(&runtime, 1_000, 60, disabled);
        assert_eq!(out.action, ComponentScheduleAction::DisabledByDecision);
        assert_eq!(surfaces.component_next_due_unix(), None);

        let tick = surfaces.on_component_update_tick(&runtime, 1_000, allowed);
        assert_eq!(tick.action, ComponentTickAction::NotScheduled);
        let out = surfaces.schedule_component_update(&runtime, 1_000, 60, allowed);
        assert_eq!(out.action, ComponentScheduleAction::Scheduled);
        assert_eq!(out.next_due_unix, Some(1_060));
        assert_eq!(out.gate, HostGate::NeedsOwnService);

        let tick = surfaces.on_component_update_tick(&runtime, 1_059, allowed);
        assert_eq!(
            tick.action,
            ComponentTickAction::NotDue {
                next_due_unix: 1_060
            }
        );
        // استحقاق متأخر: إعادة جدولة من الآن بلا تعويض.
        let tick = surfaces.on_component_update_tick(&runtime, 5_000, allowed);
        assert_eq!(tick.action, ComponentTickAction::DuePendingOwnServiceFetch);
        assert_eq!(surfaces.component_next_due_unix(), Some(5_060));
        // قرار مانع جديد يلغي الجدولة فورًا.
        let tick = surfaces.on_component_update_tick(&runtime, 5_060, disabled);
        assert_eq!(tick.action, ComponentTickAction::DisabledByDecision);
        assert_eq!(surfaces.component_next_due_unix(), None);
    }

    #[test]
    fn private_prefs_session_vs_persistent_and_close() {
        let runtime = LinkRuntime::new();
        let mut surfaces = HostSurfaces::new();
        let persistent_name = crate::profile::Profile::incognito_persistent_pref_names()[0];
        let out = surfaces.on_private_pref_write(&runtime, persistent_name, "1");
        assert!(out.persists_to_disk);
        assert_eq!(out.action, PrivatePrefAction::PersistPendingHost);
        // كتابة ثانية للاسم نفسه تستبدل المعلّقة لا تكدّسها.
        surfaces.on_private_pref_write(&runtime, persistent_name, "2");
        assert_eq!(surfaces.pending_counts().persistent_pref_writes, 1);

        let out = surfaces.on_private_pref_write(&runtime, "brave.no_such_pref", "x");
        assert!(!out.persists_to_disk);
        assert_eq!(out.action, PrivatePrefAction::SessionOnly);
        assert_eq!(
            surfaces.private_session_pref("brave.no_such_pref"),
            Some("x")
        );
        let out = surfaces.on_private_pref_write(&runtime, "", "x");
        assert_eq!(out.action, PrivatePrefAction::RejectedEmptyName);

        // إغلاق الخاص يقتل قيم الجلسة ويبقي الثابت معلّقًا.
        assert_eq!(surfaces.on_private_session_close(), 1);
        assert_eq!(surfaces.private_session_pref("brave.no_such_pref"), None);
        assert_eq!(
            surfaces.drain_persistent_pref_writes(),
            vec![(persistent_name.to_string(), "2".to_string())]
        );
        assert!(surfaces.drain_persistent_pref_writes().is_empty());
    }

    #[test]
    fn psst_page_steps_pending_ack_and_missing() {
        let mut runtime = LinkRuntime::new();
        let mut surfaces = HostSurfaces::new();
        let rules = r#"[
            {"include":["https://*.example.com/*"],"name":"r1",
             "user_script":"user.js","policy_script":"policy.js","version":3},
            {"include":["https://*.example.com/*"],"name":"gone",
             "user_script":"user.js","policy_script":"policy.js","version":1}
        ]"#;
        assert_eq!(runtime.linked_mut().on_psst_rules_loaded(rules), 2);
        let component =
            std::env::temp_dir().join(format!("onyx-team8-host-psst-{}", std::process::id()));
        let scripts = component.join("scripts").join("r1");
        std::fs::create_dir_all(&scripts).unwrap();
        std::fs::write(scripts.join("user.js"), "user();").unwrap();
        std::fs::write(scripts.join("policy.js"), "policy();").unwrap();

        let out = surfaces.on_psst_page(&mut runtime, "https://sub.example.com/", &component);
        assert_eq!(out.action, PsstPageAction::ExecuteInPagePendingHost);
        assert_eq!(out.new_steps.len(), 1);
        assert_eq!(out.new_steps[0].user_script, "user();");
        assert_eq!(out.missing_script_rules, vec!["gone".to_string()]);
        assert_eq!(surfaces.pending_counts().psst_steps, 1);

        // إعادة الصفحة نفسها لا تعيد تنفيذ المعلّق.
        let out = surfaces.on_psst_page(&mut runtime, "https://sub.example.com/", &component);
        assert_eq!(out.action, PsstPageAction::AlreadyPending);
        assert!(out.new_steps.is_empty());
        assert_eq!(out.already_pending, 1);

        assert!(surfaces.acknowledge_psst_execution("https://sub.example.com/", "r1", 3));
        assert!(!surfaces.acknowledge_psst_execution("https://sub.example.com/", "r1", 3));
        // بعد الاعتراف تعود الخطوة قابلة للتعليق من جديد.
        let out = surfaces.on_psst_page(&mut runtime, "https://sub.example.com/", &component);
        assert_eq!(out.new_steps.len(), 1);
        // رابط بلا قواعد مطابقة صريح.
        let out = surfaces.on_psst_page(&mut runtime, "https://other.test/", &component);
        assert_eq!(out.action, PsstPageAction::NoMatchingRules);
        let _ = std::fs::remove_dir_all(&component);
    }

    #[test]
    fn team12_drm_pdf_threat_surfaces_fail_closed_and_bounded() {
        let runtime = LinkRuntime::new();
        let mut surfaces = HostSurfaces::new();
        // DRM أصل غير آمن: حظر بلا prompt معلّق.
        let out = surfaces.on_drm_request(
            &runtime,
            "http://video.test",
            desktop_flags(),
            false,
            true,
            true,
        );
        assert_eq!(out.action, DrmAction::Blocked);
        assert_eq!(surfaces.pending_counts().drm_prompts, 0);
        // معاينة PDF مخطط غريب/صفحة عملاقة: رفض بلا حالة.
        for (url, w, h) in [
            ("data:application/pdf;base64,AAAA", 72.0, 72.0),
            ("javascript:alert(1)", 72.0, 72.0),
            ("https://a.test/x.pdf", 20_000.0, 72.0),
        ] {
            let out = surfaces.on_pdf_preview(&runtime, url, w, h);
            assert_eq!(out.action, PdfPreviewAction::RejectedInvalidInput, "{url}");
            assert_eq!(surfaces.pdf_preview_size_for(url), None);
        }
        // تحذيرات تهديد بسقف: الفعل يبقى Block ظاهرًا
        // للمضيف ولو لم يُحفظ تحذير جديد فوق السقف.
        let mut last = None;
        for i in 0..257 {
            let (out, verdict) = surfaces.on_threat_report_local(
                &format!("https://files.example/{i}/invoice.pdf"),
                "invoice.pdf",
                Some(b"MZ executable"),
                None,
                1_000,
                ThreatAction::UnknownNeverSafe,
            );
            assert_eq!(verdict.action, crate::gates::LocalThreatAction::Block);
            last = Some(out);
        }
        let last = last.unwrap();
        assert_eq!(last.action, ThreatAction::Block);
        assert_eq!(last.warning_id, None);
        assert_eq!(surfaces.pending_counts().threat_warnings, 256);
    }

    #[test]
    fn team12_drm_threat_gates_consent_and_license_fail_closed() {
        use crate::gates::{
            CapabilityGate, CdmPlatform, CdmProbe, DrmCdmPlan, GateSettings, WidevineLicenseState,
        };
        let surfaces = HostSurfaces::new();
        let absent = CdmProbe::Absent {
            gate: CapabilityGate::NeedsOwnService,
        };
        // افتراضي الأصل من سطح المضيف: طلب موافقة،
        // ومحدّث مكوّنات CEF ممنوع قبلها.
        let plan = surfaces.drm_cdm_plan_gate(
            &GateSettings::default(),
            false,
            CdmPlatform::WindowsX64,
            WidevineLicenseState::LicensedWithVmp,
            &absent,
        );
        assert_eq!(plan.plan, DrmCdmPlan::ShowOptInPrompt);
        assert!(!plan.component_update_may_run);
        // موافقة بلا ترخيص: لا جلب من سطح المضيف أيضًا.
        let opted = GateSettings {
            widevine_opted_in: true,
            ..GateSettings::default()
        };
        let plan = surfaces.drm_cdm_plan_gate(
            &opted,
            false,
            CdmPlatform::WindowsX64,
            WidevineLicenseState::NotLicensed,
            &absent,
        );
        assert_eq!(plan.plan, DrmCdmPlan::NeedsOfficialLicense);
        assert!(!plan.component_update_may_run);
        // تهديد بلا موافقة/مصدر: بوابة صريحة بلا نقل.
        let profile =
            std::env::temp_dir().join(format!("onyx-host-drm-threat-{}", std::process::id()));
        let out =
            surfaces.threat_list_update_gate(&GateSettings::default(), None, None, &profile, 1_000);
        assert_eq!(out.action, "needs-consent");
        // استعلام Enhanced بلا وضع/موافقة: رفض صريح.
        assert_eq!(
            surfaces.enhanced_threat_query_gate(
                &GateSettings::default(),
                Some("https://evil.example/path"),
                None
            ),
            Err("threat-enhanced-not-selected")
        );
    }
}
