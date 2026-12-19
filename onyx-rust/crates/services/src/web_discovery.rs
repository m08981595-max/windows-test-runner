//! WebDiscovery — مقابلنا الخاص: مساهمة اختيارية
//! باستخراج محلي وحارس خصوصية ومعاينة قبل الإرسال،
//! ومجمّع بعتبة قبول. بلا غرض معلن ووجهة مهيأة وموافقة
//! تبقى معطلة بصدق (قرار SVC-STUDY3). قرار شريط CTA من
//! كريت web-discovery الحالي.

use crate::{Gate, ServiceConfig, ServiceId};
use std::collections::BTreeMap;

pub const QUORUM_THRESHOLD: u64 = 5;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Contribution {
    pub engine_host: String,
    pub result_hosts: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiscoveryOutcome {
    /// معاينة حرفية لما سيُرسل؛ لا إرسال قبل تأكيد.
    Preview(Contribution),
    Gated(Gate),
    SensitiveQuery,
}

pub struct WebDiscoveryService {
    pub config: ServiceConfig,
    pub opted_in: bool,
    collector: BTreeMap<String, u64>,
}

impl Default for WebDiscoveryService {
    fn default() -> Self {
        Self::new()
    }
}

impl WebDiscoveryService {
    pub fn new() -> Self {
        Self {
            config: ServiceConfig::default(),
            opted_in: false,
            collector: BTreeMap::new(),
        }
    }

    /// قرار إظهار شريط CTA بقرار الكريت الحالي؛ خدمة
    /// بحثنا غائبة افتراضيًا فيرجع لا-إظهار صراحة.
    pub fn should_show_cta(&self, now_micros: i64) -> bool {
        let state =
            onyx_rust_web_discovery::web_discovery_cta_util::WebDiscoveryCTAState::default();
        onyx_rust_web_discovery::web_discovery_cta_util::should_show_web_discovery_info_bar(
            self.opted_in,
            false,
            None,
            &state,
            now_micros,
        )
    }

    /// حارس خصوصية: استعلام حساس (بريد/أرقام/رابط) لا
    /// يغادر أبدًا، وما يغادر مضيفو نتائج فقط بلا استعلام.
    pub fn prepare(
        &self,
        query: &str,
        engine_host: &str,
        result_urls: &[&str],
    ) -> DiscoveryOutcome {
        if !self.opted_in {
            return DiscoveryOutcome::Gated(Gate::DisabledByDecision);
        }
        if !self.config.may_call_server(ServiceId::WebDiscovery) {
            return DiscoveryOutcome::Gated(self.config.gate(ServiceId::WebDiscovery));
        }
        if query.contains('@')
            || query.contains("://")
            || query.chars().filter(|c| c.is_ascii_digit()).count() >= 7
        {
            return DiscoveryOutcome::SensitiveQuery;
        }
        let hosts: Vec<String> = result_urls
            .iter()
            .filter_map(|u| {
                u.split("://")
                    .nth(1)
                    .map(|r| r.split(['/', '?', '#']).next().unwrap_or("").to_string())
            })
            .filter(|h| !h.is_empty())
            .collect();
        DiscoveryOutcome::Preview(Contribution {
            engine_host: engine_host.into(),
            result_hosts: hosts,
        })
    }

    /// مجمّع مقابلنا (محلي): لا يُستعمل مضيف قبل عتبة
    /// مساهمات مستقلة (quorum).
    pub fn submit(&mut self, contribution: &Contribution) -> Vec<String> {
        if !self.opted_in || !self.config.may_call_server(ServiceId::WebDiscovery) {
            return Vec::new();
        }
        // مضيف واحد مرة واحدة لكل مساهمة (لا quorum ذاتي
        // بتكرار نفس المضيف)، وبشكل مضيف صالح فقط.
        let mut unique: Vec<&String> = Vec::new();
        for host in &contribution.result_hosts {
            if crate::validate_host(host).is_ok() && !unique.contains(&host) {
                unique.push(host);
            }
        }
        for host in unique {
            *self.collector.entry(host.clone()).or_default() += 1;
        }
        self.collector
            .iter()
            .filter(|(_, count)| **count >= QUORUM_THRESHOLD)
            .map(|(host, _)| host.clone())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Endpoint;

    #[test]
    fn gated_preview_sensitive_and_quorum() {
        let mut s = WebDiscoveryService::new();
        assert!(matches!(
            s.prepare(
                "rust browser",
                "search.example.com",
                &["https://a.com/x?q=secret"]
            ),
            DiscoveryOutcome::Gated(_)
        ));
        s.opted_in = true;
        s.config = ServiceConfig {
            endpoint: Some(Endpoint::parse("http://localhost:9001").unwrap()),
            enabled: true,
            consent: true,
        };
        assert!(matches!(
            s.prepare("user@example.com", "e", &[]),
            DiscoveryOutcome::SensitiveQuery
        ));
        let preview = match s.prepare(
            "rust browser",
            "search.example.com",
            &["https://a.com/x?q=secret"],
        ) {
            DiscoveryOutcome::Preview(c) => c,
            other => panic!("{other:?}"),
        };
        // المضيف فقط؛ لا استعلام ولا مسار في المعاينة.
        assert_eq!(preview.result_hosts, vec!["a.com".to_string()]);
        for _ in 0..QUORUM_THRESHOLD - 1 {
            assert!(s.submit(&preview).is_empty());
        }
        assert_eq!(s.submit(&preview), vec!["a.com".to_string()]);
        // تكرار المضيف داخل مساهمة واحدة لا يصنع quorum.
        let dup = Contribution {
            engine_host: "search.example.com".into(),
            result_hosts: vec!["b.com".into(); 10],
        };
        assert!(!s.submit(&dup).contains(&"b.com".to_string()));
    }
}
