//! P3A — مقابلنا الخاص: إحصاء مجهول اختياري بأسئلة
//! معلنة، تجميع محلي، ولا نشر رقم دون عتبة عينة. بلا
//! مقابل مجمّع مهيأ وموافقة صريحة يبقى مطفأً تمامًا.
//! التدلاء من كريت p3a الحالي عبر واجهته.

use crate::{Gate, ServiceConfig, ServiceId};
use std::collections::BTreeMap;

pub const MIN_SAMPLE_TO_RELEASE: u64 = 100;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Question {
    pub name: &'static str,
    pub description: &'static str,
    pub buckets: &'static [i32],
}

/// أسئلتنا القصيرة المعلنة للمستخدم بنصها.
pub const QUESTIONS: &[Question] = &[
    Question {
        name: "onyx.tabs.open_count",
        description: "عدد التبويبات المفتوحة في دلاء",
        buckets: &[1, 5, 10, 20, 50, 100],
    },
    Question {
        name: "onyx.sync.enabled",
        description: "هل المزامنة مفعلة",
        buckets: &[0, 1],
    },
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum P3aOutcome {
    RecordedLocally { bucket: i32 },
    Gated(Gate),
    UnknownQuestion,
}

pub struct P3aService {
    pub config: ServiceConfig,
    /// إطفاء كلي من الإعدادات يوقف كل شيء فورًا.
    pub enabled_in_settings: bool,
    counts: BTreeMap<(&'static str, i32), u64>,
    sent_log: Vec<String>,
}

impl Default for P3aService {
    fn default() -> Self {
        Self::new()
    }
}

impl P3aService {
    pub fn new() -> Self {
        Self {
            config: ServiceConfig::default(),
            enabled_in_settings: false,
            counts: BTreeMap::new(),
            sent_log: Vec::new(),
        }
    }

    /// تسجيل جواب محليًا فقط إن فعّل المستخدم ووافق
    /// وهُيئت وجهة مجمّعنا؛ غير ذلك بوابة ولا جمع عبثي.
    pub fn record(&mut self, question: &str, value: i32) -> P3aOutcome {
        if !self.enabled_in_settings {
            return P3aOutcome::Gated(Gate::DisabledByDecision);
        }
        if !self.config.may_call_server(ServiceId::P3a) {
            return P3aOutcome::Gated(self.config.gate(ServiceId::P3a));
        }
        let Some(q) = QUESTIONS.iter().find(|q| q.name == question) else {
            return P3aOutcome::UnknownQuestion;
        };
        let bucket = onyx_rust_p3a::bucket::bucket_index(q.buckets, value.max(0));
        *self.counts.entry((q.name, bucket)).or_default() += 1;
        P3aOutcome::RecordedLocally { bucket }
    }

    /// رسالة مجمعة لا تخرج دون عتبة عينة، ولا تحمل
    /// معرّفًا ولا IP. ترجع None قبل العتبة.
    pub fn aggregate_message(&mut self, question: &str) -> Option<Vec<u8>> {
        // إلغاء الموافقة/الوجهة بعد الجمع يمنع الإصدار.
        if !self.enabled_in_settings || !self.config.may_call_server(ServiceId::P3a) {
            return None;
        }
        let total: u64 = self
            .counts
            .iter()
            .filter(|((name, _), _)| *name == question)
            .map(|(_, c)| *c)
            .sum();
        if total < MIN_SAMPLE_TO_RELEASE {
            return None;
        }
        let parts: Vec<String> = self
            .counts
            .iter()
            .filter(|((name, _), _)| *name == question)
            .map(|((_, bucket), count)| format!("\"{bucket}\":{count}"))
            .collect();
        let body = format!(
            "{{\"question\":\"{question}\",\"buckets\":{{{}}}}}",
            parts.join(",")
        );
        self.sent_log.push(body.clone());
        // تصريف العدّادات: لا إصدار مكرر لنفس العينة.
        self.counts.retain(|(name, _), _| *name != question);
        Some(body.into_bytes())
    }

    /// سجل محلي يراه المستخدم: ماذا أُرسل.
    pub fn sent_log(&self) -> &[String] {
        &self.sent_log
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Endpoint;

    #[test]
    fn off_by_default_and_threshold_release() {
        let mut p = P3aService::new();
        assert!(matches!(
            p.record("onyx.tabs.open_count", 7),
            P3aOutcome::Gated(Gate::DisabledByDecision)
        ));
        p.enabled_in_settings = true;
        // بلا وجهة مجمّعنا: لا جمع.
        assert!(matches!(
            p.record("onyx.tabs.open_count", 7),
            P3aOutcome::Gated(_)
        ));
        p.config = ServiceConfig {
            endpoint: Some(Endpoint::parse("http://localhost:9000").unwrap()),
            enabled: true,
            consent: true,
        };
        for _ in 0..MIN_SAMPLE_TO_RELEASE {
            assert!(matches!(
                p.record("onyx.tabs.open_count", 7),
                P3aOutcome::RecordedLocally { .. }
            ));
        }
        let msg = String::from_utf8(p.aggregate_message("onyx.tabs.open_count").unwrap()).unwrap();
        assert!(msg.contains("onyx.tabs.open_count"));
        assert!(!msg.contains("device") && !msg.contains("ip"));
        assert_eq!(p.sent_log().len(), 1);
        assert!(p.aggregate_message("onyx.tabs.open_count").is_none());
    }
}
