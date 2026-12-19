//! PSST — مقابلنا الخاص: قواعد مواقع موقعة بمفتاحنا
//! تُحدَّث عبر محدّث مكوناتنا، تنفيذ محلي بموافقة صريحة
//! ومعاينة خطوات وإلغاء، واستبعاد خاص/Tor، وسجل محلي.
//! بلا إبلاغ افتراضيًا. تحليل القواعد من كريت psst
//! الحالي عبر واجهته.

use crate::crypto::{ct_eq, framed_material, hex, hmac_sha256};
use std::collections::BTreeMap;

/// `kMaxPsstInfobarShownCounter` في الأصل
/// (`browser/psst/psst_ui_delegate_impl.cc:16`).
pub const MAX_INFOBAR_SHOWN_COUNTER: i32 = 2;
/// `kInfobarDismissalSuppression` في الأصل: 30 يومًا
/// (`psst_settings_service.cc:21`)، بالثواني هنا.
pub const INFOBAR_DISMISSAL_SUPPRESSION_SECS: i64 = 30 * 86_400;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignedRules {
    pub version: u64,
    pub rules_text: String,
    pub signature_hex: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PsstError {
    /// `kEnablePsst` مطفأة (افتراضي الأصل): لا تثبيت
    /// قواعد ولا تشغيل، كما بوابة المثبّت/المراقب.
    FeatureDisabled,
    /// إعداد `kPsstEnabled` مطفأ من المستخدم/السياسة.
    DisabledBySetting,
    BadSignature,
    StaleVersion,
    BadRules,
    PrivateOrTorExcluded,
    ConsentRequired,
    UnknownRule,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunState {
    Offered,
    Previewed,
    Running,
    Cancelled,
    Done,
}

pub struct PsstService {
    /// `kEnablePsst` في الأصل
    /// `FEATURE_DISABLED_BY_DEFAULT`
    /// (`components/psst/core/common/features.cc:10`).
    pub feature_enabled: bool,
    /// `kPsstEnabled` مسجل true
    /// (`core/browser/pref_names.cc:14`).
    pub enabled: bool,
    /// `kPsstInfobarEnabled` مسجل true (سطر 17)؛
    /// مسجل في الأصل بلا قارئ آخر في اللقطة، فلا
    /// يُخترع منه بوابة عرض (قرار العرض أدناه حرفي
    /// من المندوب ولا يقرؤه).
    pub infobar_enabled: bool,
    infobar_shown: BTreeMap<String, i32>,
    infobar_declined: BTreeMap<String, i32>,
    infobar_reviewed: BTreeMap<String, i32>,
    /// `kPsstInfobarLastDismissedTime` مسجل وقتًا
    /// فارغًا (سطرا 18-19): None هنا.
    infobar_last_dismissed_unix_secs: Option<i64>,
    key: Vec<u8>,
    installed_version: u64,
    rules: Vec<onyx_rust_psst::psst_rule::PsstRule>,
    pub state: RunState,
    log: Vec<String>,
}

impl PsstService {
    pub fn new(component_key: &[u8]) -> Self {
        Self {
            feature_enabled: false,
            enabled: true,
            infobar_enabled: true,
            infobar_shown: BTreeMap::new(),
            infobar_declined: BTreeMap::new(),
            infobar_reviewed: BTreeMap::new(),
            infobar_last_dismissed_unix_secs: None,
            key: component_key.to_vec(),
            installed_version: 0,
            rules: Vec::new(),
            state: RunState::Offered,
            log: Vec::new(),
        }
    }

    /// إعداد البروفايل وحده كما
    /// `PsstSettingsService::IsPsstEnabled`
    /// (`psst_settings_service.cc:277-279`)؛ الميزة
    /// بوابة منفصلة عند المثبّت/المراقب في الأصل.
    pub fn is_enabled(&self) -> bool {
        self.enabled
    }

    pub fn infobar_shown_count(&self, origin: &str) -> i32 {
        self.infobar_shown.get(origin).copied().unwrap_or(0)
    }
    pub fn infobar_declined_count(&self, origin: &str) -> i32 {
        self.infobar_declined.get(origin).copied().unwrap_or(0)
    }
    pub fn infobar_reviewed_count(&self, origin: &str) -> i32 {
        self.infobar_reviewed.get(origin).copied().unwrap_or(0)
    }
    pub fn increment_infobar_shown(&mut self, origin: &str) {
        *self.infobar_shown.entry(origin.into()).or_default() += 1;
    }
    pub fn increment_infobar_declined(&mut self, origin: &str) {
        *self.infobar_declined.entry(origin.into()).or_default() += 1;
    }
    pub fn increment_infobar_reviewed(&mut self, origin: &str) {
        *self.infobar_reviewed.entry(origin.into()).or_default() += 1;
    }
    /// `RecordInfobarDismissed`: وقت الرفض الآن
    /// (يُمرَّر صراحة هنا بدل ساعة خفية).
    pub fn record_infobar_dismissed(&mut self, now_unix_secs: i64) {
        self.infobar_last_dismissed_unix_secs = Some(now_unix_secs);
    }
    /// `IsInfobarDismissalSuppressed` حرفيًا: وقت
    /// مسجل والفرق أقل من 30 يومًا (سطرا 263-267).
    pub fn infobar_dismissal_suppressed(&self, now_unix_secs: i64) -> bool {
        match self.infobar_last_dismissed_unix_secs {
            Some(last) => now_unix_secs - last < INFOBAR_DISMISSAL_SUPPRESSION_SECS,
            None => false,
        }
    }
    /// قرار عرض الشريط حرفيًا من المندوب
    /// (`psst_ui_delegate_impl.cc:77-79`): مفعّل
    /// بالإعداد، عُرض أقل من مرتين لهذا الأصل، لم
    /// يُراجَع له، ولا كبت رفض حديث. لا يقرأ
    /// `infobar_enabled` كما الأصل تمامًا.
    pub fn should_show_infobar(&self, origin: &str, now_unix_secs: i64) -> bool {
        self.is_enabled()
            && self.infobar_shown_count(origin) < MAX_INFOBAR_SHOWN_COUNTER
            && self.infobar_reviewed_count(origin) == 0
            && !self.infobar_dismissal_suppressed(now_unix_secs)
    }

    pub fn sign_rules(key: &[u8], version: u64, rules_text: &str) -> SignedRules {
        SignedRules {
            version,
            rules_text: rules_text.into(),
            signature_hex: hex(&hmac_sha256(
                key,
                &framed_material(
                    "onyx-psst/rules/v1",
                    &[&version.to_be_bytes(), rules_text.as_bytes()],
                ),
            )),
        }
    }

    /// تثبيت حزمة قواعدنا: توقيع خاطئ أو إصدار أقدم يُرفض
    /// وتبقى القواعد الحالية سليمة (تراجع فوري بطبيعته).
    pub fn install(&mut self, bundle: &SignedRules) -> Result<usize, PsstError> {
        // مثبّت المكوّن في الأصل يرجع بلا عمل والميزة
        // مطفأة (`psst_component_installer.cc:127`).
        if !self.feature_enabled {
            return Err(PsstError::FeatureDisabled);
        }
        let expected = hex(&hmac_sha256(
            &self.key,
            &framed_material(
                "onyx-psst/rules/v1",
                &[&bundle.version.to_be_bytes(), bundle.rules_text.as_bytes()],
            ),
        ));
        if !ct_eq(expected.as_bytes(), bundle.signature_hex.as_bytes()) {
            return Err(PsstError::BadSignature);
        }
        if bundle.version <= self.installed_version {
            return Err(PsstError::StaleVersion);
        }
        // فشل التحليل لا يثبّت فارغًا ولا يرفع الإصدار
        // (كان يمحو القواعد صامتًا قبل TEAM8). النص
        // الفارغ وحده حزمة صفر قواعد صريحة.
        let parsed = if bundle.rules_text.is_empty() {
            Vec::new()
        } else {
            onyx_rust_psst::psst_rule::PsstRule::parse_rules(&bundle.rules_text)
                .ok_or(PsstError::BadRules)?
        };
        self.rules = parsed;
        self.installed_version = bundle.version;
        self.log.push(format!(
            "installed rules v{} ({})",
            bundle.version,
            self.rules.len()
        ));
        Ok(self.rules.len())
    }

    pub fn rules_for_url(&self, url: &str) -> Vec<String> {
        let gurl = onyx_rust_psst::bounds::GUrl::new(url);
        self.rules
            .iter()
            .filter(|r| r.should_insert_script(&gurl))
            .map(|r| r.name().to_string())
            .collect()
    }

    /// بدء تشغيل بموافقة: خاص/Tor مستبعد، وبلا موافقة
    /// لا خطوة. المعاينة قبل التنفيذ كما الأصل.
    pub fn begin(
        &mut self,
        url: &str,
        consent: bool,
        private_window: bool,
        tor_window: bool,
    ) -> Result<Vec<String>, PsstError> {
        if !self.feature_enabled {
            return Err(PsstError::FeatureDisabled);
        }
        if !self.enabled {
            return Err(PsstError::DisabledBySetting);
        }
        if private_window || tor_window {
            return Err(PsstError::PrivateOrTorExcluded);
        }
        if !consent {
            return Err(PsstError::ConsentRequired);
        }
        let names = self.rules_for_url(url);
        if names.is_empty() {
            return Err(PsstError::UnknownRule);
        }
        self.state = RunState::Previewed;
        Ok(names)
    }

    pub fn confirm_run(&mut self) {
        if self.state == RunState::Previewed {
            self.state = RunState::Running;
        }
    }
    pub fn cancel(&mut self) {
        self.state = RunState::Cancelled;
        self.log.push("cancelled by user".into());
    }
    pub fn finish(&mut self) {
        if self.state == RunState::Running {
            self.state = RunState::Done;
            self.log.push("done".into());
        }
    }
    pub fn log(&self) -> &[String] {
        &self.log
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signed_rules_consent_and_exclusions() {
        let key = b"our-component-key";
        let mut svc = PsstService::new(key);
        // افتراضي الأصل: الميزة مطفأة فلا تثبيت.
        assert_eq!(
            svc.install(&PsstService::sign_rules(key, 1, "")),
            Err(PsstError::FeatureDisabled)
        );
        svc.feature_enabled = true;
        // نص قواعد فارغ صالح الشكل عند الكريت (صفر قواعد).
        let bundle = PsstService::sign_rules(key, 1, "");
        assert_eq!(svc.install(&bundle).unwrap(), 0);
        let mut bad = PsstService::sign_rules(key, 2, "");
        bad.signature_hex = "00".repeat(32);
        assert_eq!(svc.install(&bad), Err(PsstError::BadSignature));
        let garbage = PsstService::sign_rules(key, 2, "not json at all");
        assert_eq!(svc.install(&garbage), Err(PsstError::BadRules));
        assert_eq!(
            svc.begin("https://example.com", true, true, false),
            Err(PsstError::PrivateOrTorExcluded)
        );
        assert_eq!(
            svc.begin("https://example.com", false, false, false),
            Err(PsstError::ConsentRequired)
        );
    }
    #[test]
    fn team13_registration_defaults_infobar_and_setting_gate() {
        let mut svc = PsstService::new(b"k");
        // تسجيل الأصل: enabled/infobar true، عدّادات
        // صفر، لا وقت رفض، والميزة مطفأة افتراضيًا.
        assert!(svc.enabled && svc.infobar_enabled && !svc.feature_enabled);
        assert_eq!(svc.infobar_shown_count("https://a.example"), 0);
        assert!(svc.should_show_infobar("https://a.example", 1_000_000));
        svc.increment_infobar_shown("https://a.example");
        assert!(svc.should_show_infobar("https://a.example", 1_000_000));
        svc.increment_infobar_shown("https://a.example");
        assert!(!svc.should_show_infobar("https://a.example", 1_000_000));
        assert!(svc.should_show_infobar("https://b.example", 1_000_000));
        // مراجعة الأصل توقف شريطه وحده.
        svc.increment_infobar_reviewed("https://b.example");
        assert!(!svc.should_show_infobar("https://b.example", 1_000_000));
        // رفض حديث يكبت الكل أقل من 30 يومًا لا عندها.
        svc.record_infobar_dismissed(1_000_000);
        assert!(svc.infobar_dismissal_suppressed(1_000_000 + 29 * 86_400));
        assert!(!svc.infobar_dismissal_suppressed(1_000_000 + INFOBAR_DISMISSAL_SUPPRESSION_SECS));
        // إطفاء الإعداد يوقف العرض والتشغيل ولو الميزة مفعلة.
        svc.feature_enabled = true;
        svc.enabled = false;
        assert!(!svc.should_show_infobar(
            "https://c.example",
            1_000_000 + INFOBAR_DISMISSAL_SUPPRESSION_SECS
        ));
        assert_eq!(
            svc.begin("https://example.com", true, false, false),
            Err(PsstError::DisabledBySetting)
        );
    }
}
