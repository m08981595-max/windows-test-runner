//! PSST — مقابلنا الخاص: قواعد مواقع موقعة بمفتاحنا
//! تُحدَّث عبر محدّث مكوناتنا، تنفيذ محلي بموافقة صريحة
//! ومعاينة خطوات وإلغاء، واستبعاد خاص/Tor، وسجل محلي.
//! بلا إبلاغ افتراضيًا. تحليل القواعد من كريت psst
//! الحالي عبر واجهته.

use crate::crypto::{ct_eq, framed_material, hex, hmac_sha256};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignedRules {
    pub version: u64,
    pub rules_text: String,
    pub signature_hex: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PsstError {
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
    key: Vec<u8>,
    installed_version: u64,
    rules: Vec<onyx_rust_psst::psst_rule::PsstRule>,
    pub state: RunState,
    log: Vec<String>,
}

impl PsstService {
    pub fn new(component_key: &[u8]) -> Self {
        Self {
            key: component_key.to_vec(),
            installed_version: 0,
            rules: Vec::new(),
            state: RunState::Offered,
            log: Vec::new(),
        }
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
}
