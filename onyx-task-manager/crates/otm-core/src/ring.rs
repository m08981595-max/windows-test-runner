//! Time-bounded ring buffer for metric samples (pre/post problem windows).
use crate::MetricSample;
use std::collections::VecDeque;

pub struct RingBuffer {
    samples: VecDeque<MetricSample>,
    window_ms: i64,
    max_samples: usize,
}

impl RingBuffer {
    pub fn new(window_ms: i64, max_samples: usize) -> Self {
        RingBuffer {
            samples: VecDeque::new(),
            window_ms,
            max_samples,
        }
    }
    /// Default: last 5 minutes, hard cap so memory stays bounded.
    pub fn five_minutes() -> Self {
        Self::new(5 * 60 * 1000, 3600)
    }
    pub fn push(&mut self, sample: MetricSample) {
        let cutoff = sample.at_unix_ms - self.window_ms;
        while let Some(front) = self.samples.front() {
            if front.at_unix_ms < cutoff || self.samples.len() >= self.max_samples {
                self.samples.pop_front();
            } else {
                break;
            }
        }
        self.samples.push_back(sample);
    }
    pub fn len(&self) -> usize {
        self.samples.len()
    }
    pub fn is_empty(&self) -> bool {
        self.samples.is_empty()
    }
    pub fn iter(&self) -> impl Iterator<Item = &MetricSample> {
        self.samples.iter()
    }
    /// Samples in [from_ms, to_ms], oldest first.
    pub fn window(&self, from_ms: i64, to_ms: i64) -> Vec<MetricSample> {
        self.samples
            .iter()
            .filter(|s| s.at_unix_ms >= from_ms && s.at_unix_ms <= to_ms)
            .cloned()
            .collect()
    }
    pub fn latest(&self) -> Option<&MetricSample> {
        self.samples.back()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sample(at: i64, cpu: f32) -> MetricSample {
        MetricSample {
            at_unix_ms: at,
            cpu_percent: cpu,
            memory_used_percent: 50.0,
            disk_read_rate: 0,
            disk_write_rate: 0,
            network_down_rate: 0,
            network_up_rate: 0,
            gpu_percent: None,
            top: vec![],
        }
    }
    #[test]
    fn evicts_older_than_window() {
        let mut r = RingBuffer::new(300_000, 3600);
        r.push(sample(0, 10.0));
        r.push(sample(200_000, 20.0));
        r.push(sample(400_000, 30.0));
        assert_eq!(r.len(), 2);
        assert_eq!(r.latest().unwrap().cpu_percent, 30.0);
    }
    #[test]
    fn hard_cap_bounds_memory() {
        let mut r = RingBuffer::new(i64::MAX / 2, 10);
        for i in 0..100 {
            r.push(sample(i, i as f32));
        }
        assert_eq!(r.len(), 10);
    }
    #[test]
    fn window_returns_pre_and_post() {
        let mut r = RingBuffer::five_minutes();
        for i in 0..10 {
            r.push(sample(i * 1000, i as f32));
        }
        let w = r.window(2000, 5000);
        assert_eq!(w.len(), 4);
        assert_eq!(w[0].at_unix_ms, 2000);
    }
}
