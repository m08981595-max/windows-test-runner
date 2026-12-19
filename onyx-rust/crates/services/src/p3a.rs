//! P3A — كما Brave حرفيًا في السلوك والإعدادات
//! والافتراضات (قرار عبد الله 2026-12-19 06:27 Cairo،
//! يلغي انحراف «مطفأ افتراضيًا بموافقة صريحة» السابق):
//! في Brave Browser (غير نسخة Origin) ‏`kP3AEnabled`
//! مسجل بافتراضي `!IS_BRAVE_ORIGIN_BRANDED` أي **مفعّل**
//! (`components/p3a/p3a_service.cc:93-98`)، وإشعار P3A
//! يُقرّ به عند أول تشغيل (`kP3ANoticeAcknowledged`
//! بافتراضي `first_run`، ويظهر للمستخدمين القدامى
//! شريط تأكيد)، ومفتاح الإطفاء في صفحة جمع البيانات
//! (`brave_data_collection_page.html`: مفتاحا P3A
//! ونبض إحصاء الاستعمال، والأخير `kStatsReportingEnabled`
//! بافتراضي true في `browser/brave_local_state_prefs.cc`).
//! لا موافقة ثانية منفصلة عن مفتاح التفعيل في الأصل،
//! فلا نخترعها هنا.
//!
//! قيد الخادم المعلن (لا انحراف سلوكي): لا مجمّع
//! منشور عندنا ولا وجهة/مفتاح Brave، فالتفعيل
//! الافتراضي لا يرسل شيئًا حتى تُضبط وجهة مقابلنا
//! صراحة في التهيئة؛ قبلها البوابة `NotConfigured`
//! ولا جمع ولا إرسال. الأسئلة معلنة بنصها، والتجميع
//! محلي، ولا رقم يخرج دون عتبة عينة، ولا معرّف في
//! الرسالة. التدلاء من كريت p3a الحالي عبر واجهته.

use crate::{Gate, ServiceConfig, ServiceId};
use std::collections::BTreeMap;

pub const MIN_SAMPLE_TO_RELEASE: u64 = 100;

/// افتراضي الأصل في Brave Browser: مفعّل. نسخة
/// Origin وحدها افتراضيها مطفأ ومخفي الإعداد؛
/// ONYX RUST توأم Brave Browser لا Origin.
pub const DEFAULT_ENABLED: bool = true;
/// افتراضي نبض إحصاء الاستعمال في الأصل: مفعّل.
pub const DEFAULT_STATS_USAGE_PING_ENABLED: bool = true;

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
    /// مفتاح صفحة جمع البيانات كما الأصل: افتراضيه
    /// مفعّل، وإطفاؤه يوقف الجمع والإصدار فورًا.
    pub enabled_in_settings: bool,
    /// إقرار إشعار P3A: افتراضيه `first_run` كما
    /// تسجيل الأصل؛ القدامى بلا إقرار يرون التأكيد.
    pub notice_acknowledged: bool,
    /// نبض إحصاء الاستعمال: مفتاح مستقل بافتراضي
    /// مفعّل كما الأصل، ولا يرسل بلا وجهة مقابلنا.
    pub stats_usage_ping_enabled: bool,
    counts: BTreeMap<(&'static str, i32), u64>,
    sent_log: Vec<String>,
}

impl Default for P3aService {
    fn default() -> Self {
        Self::new()
    }
}

impl P3aService {
    /// بروفايل جديد (أول تشغيل): مفعّل، والإشعار
    /// مقرّ به عبر صفحة الترحيب كما الأصل.
    pub fn new() -> Self {
        Self::with_first_run(true)
    }

    pub fn with_first_run(first_run: bool) -> Self {
        Self {
            // تهيئة السجل تتبع مفتاح الأصل: مفعّلة
            // افتراضيًا وموافقتها تتبعها (لا موافقة
            // ثانية)، وبلا وجهة فالبوابة NotConfigured
            // لا DisabledByDecision.
            config: ServiceConfig {
                endpoint: None,
                enabled: DEFAULT_ENABLED,
                consent: DEFAULT_ENABLED,
            },
            enabled_in_settings: DEFAULT_ENABLED,
            notice_acknowledged: first_run,
            stats_usage_ping_enabled: DEFAULT_STATS_USAGE_PING_ENABLED,
            counts: BTreeMap::new(),
            sent_log: Vec::new(),
        }
    }

    /// هل يجوز الجمع الآن؟ مفتاح الإعدادات مفعّل
    /// (افتراضي الأصل) ووجهة مقابلنا مضبوطة ومفعّلة
    /// في التهيئة. لا موافقة ثانية: المفتاح هو التحكم
    /// الوحيد في الأصل. بلا وجهة: لا جمع ولا إرسال
    /// رغم التفعيل الافتراضي (قيد خادم معلن).
    fn collection_gate(&self) -> Option<Gate> {
        if !self.enabled_in_settings || !self.config.enabled {
            return Some(Gate::DisabledByDecision);
        }
        if self.config.endpoint.is_none() {
            return Some(Gate::NotConfigured);
        }
        None
    }

    pub fn may_collect(&self) -> bool {
        self.collection_gate().is_none()
    }

    /// تسجيل جواب محليًا فقط إن جاز الجمع؛ غير ذلك
    /// بوابة ولا جمع عبثي.
    pub fn record(&mut self, question: &str, value: i32) -> P3aOutcome {
        if let Some(gate) = self.collection_gate() {
            return P3aOutcome::Gated(gate);
        }
        let Some(q) = QUESTIONS.iter().find(|q| q.name == question) else {
            return P3aOutcome::UnknownQuestion;
        };
        let bucket = onyx_rust_p3a::bucket::bucket_index(q.buckets, value.max(0));
        *self.counts.entry((q.name, bucket)).or_default() += 1;
        P3aOutcome::RecordedLocally { bucket }
    }

    /// رسالة مجمعة لا تخرج دون عتبة عينة، ولا تحمل
    /// معرّفًا ولا IP. ترجع None قبل العتبة، وبعد
    /// إطفاء المفتاح أو مسح الوجهة ولو اكتملت العينة.
    pub fn aggregate_message(&mut self, question: &str) -> Option<Vec<u8>> {
        if self.collection_gate().is_some() {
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

    /// حذف بيانات P3A المحلية: العدّادات وسجل
    /// الإرسال معًا؛ الإعدادات نفسها لا تُمس (حذف
    /// البيانات غير إطفاء المفتاح كما الأصل).
    pub fn delete_local_data(&mut self) {
        self.counts.clear();
        self.sent_log.clear();
    }

    /// تصدير ما يراه المستخدم: الإعدادات والأسئلة
    /// المعلنة وسجل الإرسال، بلا معرّف ولا وجهة.
    pub fn export_local_data(&self) -> String {
        let mut out = format!(
            "p3a_enabled={}\nnotice_acknowledged={}\nstats_usage_ping_enabled={}\n",
            u8::from(self.enabled_in_settings),
            u8::from(self.notice_acknowledged),
            u8::from(self.stats_usage_ping_enabled),
        );
        for q in QUESTIONS {
            out += &format!("question={} buckets={:?}\n", q.name, q.buckets);
        }
        for entry in &self.sent_log {
            out += &format!("sent={entry}\n");
        }
        out
    }

    /// بوابة العرض في صفحات الخدمات لهذه الحالة.
    pub fn gate(&self) -> Gate {
        self.collection_gate().unwrap_or_else(|| {
            if self
                .config
                .endpoint
                .as_ref()
                .is_some_and(|ep| ep.is_local())
            {
                Gate::ReadyLocal
            } else {
                Gate::ReadyConfiguredUnverified
            }
        })
    }

    /// مرجع الخدمة في سجل التهيئة العام.
    pub const fn service_id() -> ServiceId {
        ServiceId::P3a
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Endpoint;

    fn configured(p: &mut P3aService) {
        p.config = ServiceConfig {
            endpoint: Some(Endpoint::parse("http://localhost:9000").unwrap()),
            enabled: true,
            // لا موافقة ثانية في الأصل: المفتاح وحده.
            consent: false,
        };
    }

    #[test]
    fn brave_defaults_on_but_no_server_no_send() {
        // افتراضي الأصل: مفعّل ونبض مفعّل وإقرار
        // أول تشغيل؛ القدامى بلا إقرار.
        let mut p = P3aService::new();
        assert!(p.enabled_in_settings && p.stats_usage_ping_enabled);
        assert!(p.notice_acknowledged);
        assert!(!P3aService::with_first_run(false).notice_acknowledged);
        // قيد الخادم: بلا وجهة مقابلنا لا جمع ولا
        // إرسال رغم التفعيل الافتراضي.
        assert_eq!(
            p.record("onyx.tabs.open_count", 7),
            P3aOutcome::Gated(Gate::NotConfigured)
        );
        assert!(p.aggregate_message("onyx.tabs.open_count").is_none());
        assert!(p.sent_log().is_empty());
        assert_eq!(p.gate(), Gate::NotConfigured);
    }

    #[test]
    fn toggle_off_blocks_and_threshold_release() {
        let mut p = P3aService::new();
        configured(&mut p);
        // مفتاح الإعدادات مطفأ: لا جمع ولو وجهة قائمة.
        p.enabled_in_settings = false;
        assert_eq!(
            p.record("onyx.tabs.open_count", 7),
            P3aOutcome::Gated(Gate::DisabledByDecision)
        );
        p.enabled_in_settings = true;
        for _ in 0..MIN_SAMPLE_TO_RELEASE {
            assert!(matches!(
                p.record("onyx.tabs.open_count", 7),
                P3aOutcome::RecordedLocally { .. }
            ));
        }
        // إطفاء بعد اكتمال العينة يمنع الإصدار.
        p.enabled_in_settings = false;
        assert!(p.aggregate_message("onyx.tabs.open_count").is_none());
        p.enabled_in_settings = true;
        let msg = String::from_utf8(p.aggregate_message("onyx.tabs.open_count").unwrap()).unwrap();
        assert!(msg.contains("onyx.tabs.open_count"));
        assert!(!msg.contains("device") && !msg.contains("ip"));
        assert_eq!(p.sent_log().len(), 1);
        assert!(p.aggregate_message("onyx.tabs.open_count").is_none());
        assert_eq!(p.gate(), Gate::ReadyLocal);
    }

    #[test]
    fn delete_and_export_local_data() {
        let mut p = P3aService::new();
        configured(&mut p);
        for _ in 0..MIN_SAMPLE_TO_RELEASE {
            p.record("onyx.sync.enabled", 1);
        }
        assert!(p.aggregate_message("onyx.sync.enabled").is_some());
        let exported = p.export_local_data();
        assert!(exported.contains("p3a_enabled=1"));
        assert!(exported.contains("question=onyx.sync.enabled"));
        assert!(exported.contains("sent="));
        assert!(!exported.contains("localhost"));
        p.delete_local_data();
        assert!(p.sent_log().is_empty());
        assert!(p.aggregate_message("onyx.sync.enabled").is_none());
        // الحذف لا يطفئ المفتاح.
        assert!(p.enabled_in_settings);
    }
}
