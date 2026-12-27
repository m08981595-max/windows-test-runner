//! Local, evidence-based diagnosis. Correlation is labelled as correlation:
//! a process is only named a *likely contributor* when its load rose with
//! the problem window compared with the baseline before it, and the report
//! always carries alternatives, risks and how confidence was computed.
use crate::{MetricSample, Severity, Thresholds};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Diagnosis {
    pub abnormal_metric: String,
    pub severity: Severity,
    pub likely_contributors: Vec<Contributor>,
    pub alternatives: Vec<String>,
    pub suggested_actions: Vec<SuggestedAction>,
    /// 0.0..=1.0 with `confidence_reason` explaining the computation.
    pub confidence: f32,
    pub confidence_reason: String,
    pub evidence_sufficient: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Contributor {
    pub pid: u32,
    pub name: String,
    pub cpu_before_percent: f32,
    pub cpu_during_percent: f32,
    pub memory_bytes: u64,
    /// "rose with the problem" vs "was already high before it".
    pub temporal_link: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SuggestedAction {
    pub action: String,
    pub risk: String,
}

#[derive(Clone, Debug, PartialEq)]
pub enum DetectedKind {
    CpuSustained,
    MemoryPressure,
    DiskSaturated,
    GpuSaturated,
}
impl DetectedKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            DetectedKind::CpuSustained => "cpu_sustained",
            DetectedKind::MemoryPressure => "memory_pressure",
            DetectedKind::DiskSaturated => "disk_saturated",
            DetectedKind::GpuSaturated => "gpu_saturated",
        }
    }
}

/// Detect a threshold breach that is sustained, not a single spike.
pub fn detect(samples: &[MetricSample], t: &Thresholds) -> Option<DetectedKind> {
    if samples.len() < 3 {
        return None;
    }
    let last = samples.last().unwrap();
    let span_secs = ((last.at_unix_ms - samples.first().unwrap().at_unix_ms) / 1000).max(1) as u32;
    let cpu_hot = samples
        .iter()
        .filter(|s| s.cpu_percent >= t.cpu_percent)
        .count();
    if span_secs >= t.cpu_sustain_secs
        && cpu_hot as f32 / samples.len() as f32 >= 0.8
        && last.cpu_percent >= t.cpu_percent
    {
        return Some(DetectedKind::CpuSustained);
    }
    if last.memory_used_percent >= t.memory_percent {
        return Some(DetectedKind::MemoryPressure);
    }
    if last.disk_read_rate + last.disk_write_rate >= t.disk_rate_bytes {
        return Some(DetectedKind::DiskSaturated);
    }
    if let Some(g) = last.gpu_percent {
        if g >= t.gpu_percent {
            return Some(DetectedKind::GpuSaturated);
        }
    }
    None
}

/// Diagnose `kind` from baseline (before) vs problem (during) samples.
pub fn diagnose(
    kind: &DetectedKind,
    before: &[MetricSample],
    during: &[MetricSample],
) -> Diagnosis {
    let (metric, severity) = match kind {
        DetectedKind::CpuSustained => ("cpu", Severity::Warning),
        DetectedKind::MemoryPressure => ("memory", Severity::Critical),
        DetectedKind::DiskSaturated => ("disk", Severity::Warning),
        DetectedKind::GpuSaturated => ("gpu", Severity::Warning),
    };
    // Average per-process CPU before vs during.
    #[derive(Default)]
    struct Agg {
        cpu_before_sum: f32,
        before_count: usize,
        cpu_during_sum: f32,
        during_count: usize,
        memory_bytes_max: u64,
    }
    let mut agg: HashMap<(u32, String), Agg> = HashMap::new();
    for s in before {
        for p in &s.top {
            let e = agg.entry((p.pid, p.name.clone())).or_default();
            e.cpu_before_sum += p.cpu_percent;
            e.before_count += 1;
        }
    }
    for s in during {
        for p in &s.top {
            let e = agg.entry((p.pid, p.name.clone())).or_default();
            e.cpu_during_sum += p.cpu_percent;
            e.during_count += 1;
            e.memory_bytes_max = e.memory_bytes_max.max(p.memory_bytes);
        }
    }
    let mut contributors: Vec<Contributor> = agg
        .into_iter()
        .filter(|(_, v)| v.during_count > 0)
        .map(|((pid, name), v)| {
            let before_avg = if v.before_count > 0 {
                v.cpu_before_sum / v.before_count as f32
            } else {
                0.0
            };
            let during_avg = v.cpu_during_sum / v.during_count as f32;
            let link = if during_avg > before_avg * 1.5 + 5.0 {
                "rose_with_problem"
            } else if before_avg > 20.0 {
                "already_high_before"
            } else {
                "present_during"
            };
            Contributor {
                pid,
                name,
                cpu_before_percent: before_avg,
                cpu_during_percent: during_avg,
                memory_bytes: v.memory_bytes_max,
                temporal_link: link.to_string(),
            }
        })
        .filter(|c| c.cpu_during_percent >= 5.0)
        .collect();
    contributors.sort_by(|a, b| {
        b.cpu_during_percent
            .partial_cmp(&a.cpu_during_percent)
            .unwrap()
    });
    contributors.truncate(5);

    let rose = contributors
        .iter()
        .filter(|c| c.temporal_link == "rose_with_problem")
        .count();
    let evidence_sufficient = before.len() >= 5 && during.len() >= 3;
    let confidence = if !evidence_sufficient {
        0.3
    } else if rose > 0 {
        0.75
    } else if !contributors.is_empty() {
        0.5
    } else {
        0.35
    };
    let confidence_reason = format!(
        "baseline_samples={} problem_samples={} contributors_rising_with_problem={}; \
         confidence is high only when a process rose with the window vs its own baseline. \
         This shows correlation in time, not proven causation.",
        before.len(),
        during.len(),
        rose
    );

    let mut alternatives = vec![
        "driver_or_system_activity_not_attributed_to_a_process".to_string(),
        "thermal_throttling_or_power_limit".to_string(),
    ];
    if kind == &DetectedKind::MemoryPressure {
        alternatives.push("memory_leak_in_a_long_running_process".to_string());
    }
    let suggested_actions = vec![
        SuggestedAction {
            action: "watch_the_named_process_in_processes_page".into(),
            risk: "none".into(),
        },
        SuggestedAction {
            action: "lower_priority_or_apply_a_rule_instead_of_ending_it".into(),
            risk: "the app may become slower; reversible".into(),
        },
        SuggestedAction {
            action: "end_task_only_if_you_recognise_it_and_saved_your_work".into(),
            risk: "unsaved work in that app is lost".into(),
        },
    ];
    Diagnosis {
        abnormal_metric: metric.to_string(),
        severity,
        likely_contributors: contributors,
        alternatives,
        suggested_actions,
        confidence,
        confidence_reason,
        evidence_sufficient,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::TopProcess;
    fn s(at: i64, cpu: f32, top: Vec<TopProcess>) -> MetricSample {
        MetricSample {
            at_unix_ms: at,
            cpu_percent: cpu,
            memory_used_percent: 50.0,
            disk_read_rate: 0,
            disk_write_rate: 0,
            network_down_rate: 0,
            network_up_rate: 0,
            gpu_percent: None,
            top,
        }
    }
    fn p(pid: u32, name: &str, cpu: f32) -> TopProcess {
        TopProcess {
            pid,
            name: name.into(),
            cpu_percent: cpu,
            memory_bytes: 1000,
        }
    }
    #[test]
    fn spike_is_not_sustained() {
        let t = Thresholds::default();
        let samples = vec![
            s(0, 99.0, vec![]),
            s(1000, 99.0, vec![]),
            s(2000, 99.0, vec![]),
        ];
        assert_eq!(detect(&samples, &t), None);
    }
    #[test]
    fn sustained_cpu_detected() {
        let t = Thresholds::default();
        let samples: Vec<_> = (0..40).map(|i| s(i * 1000, 95.0, vec![])).collect();
        assert_eq!(detect(&samples, &t), Some(DetectedKind::CpuSustained));
    }
    #[test]
    fn contributor_must_rise_with_problem() {
        let before: Vec<_> = (0..10)
            .map(|i| {
                s(
                    i * 1000,
                    30.0,
                    vec![p(7, "game.exe", 10.0), p(9, "bg.exe", 25.0)],
                )
            })
            .collect();
        let during: Vec<_> = (0..5)
            .map(|i| {
                s(
                    20_000 + i * 1000,
                    95.0,
                    vec![p(7, "game.exe", 80.0), p(9, "bg.exe", 26.0)],
                )
            })
            .collect();
        let d = diagnose(&DetectedKind::CpuSustained, &before, &during);
        let game = d.likely_contributors.iter().find(|c| c.pid == 7).unwrap();
        assert_eq!(game.temporal_link, "rose_with_problem");
        let bg = d.likely_contributors.iter().find(|c| c.pid == 9).unwrap();
        assert_eq!(bg.temporal_link, "already_high_before");
        assert!(d.confidence >= 0.7 && d.evidence_sufficient);
    }
    #[test]
    fn thin_evidence_lowers_confidence() {
        let d = diagnose(&DetectedKind::MemoryPressure, &[], &[s(0, 10.0, vec![])]);
        assert!(!d.evidence_sufficient && d.confidence <= 0.3);
    }
}
