//! Frame-time statistics. FPS here means frames presented by the game,
//! never the display refresh rate. 1% low = average FPS of the slowest 1%
//! of frames in the window (standard definition).
use std::collections::VecDeque;

pub struct FrameStats {
    frame_times_ms: VecDeque<f64>,
    capacity: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FpsSummary {
    pub fps_current: f64,
    pub fps_average: f64,
    pub fps_one_percent_low: f64,
    pub frame_time_ms: f64,
    pub frames: usize,
}

impl FrameStats {
    pub fn new(capacity: usize) -> Self {
        FrameStats {
            frame_times_ms: VecDeque::new(),
            capacity,
        }
    }
    pub fn push_frame_time_ms(&mut self, ms: f64) {
        // NaN rejected explicitly: it is neither <= 0 nor > 10_000.
        if ms.is_nan() || ms <= 0.0 || ms > 10_000.0 {
            return;
        }
        if self.frame_times_ms.len() >= self.capacity {
            self.frame_times_ms.pop_front();
        }
        self.frame_times_ms.push_back(ms);
    }
    pub fn summary(&self) -> Option<FpsSummary> {
        if self.frame_times_ms.is_empty() {
            return None;
        }
        let n = self.frame_times_ms.len();
        let total: f64 = self.frame_times_ms.iter().sum();
        let avg_ms = total / n as f64;
        let last = *self.frame_times_ms.back().unwrap();
        let mut sorted: Vec<f64> = self.frame_times_ms.iter().copied().collect();
        sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let slow_count = (((n as f64) * 0.01).ceil().max(1.0) as usize).min(n);
        // Slowest frames are the largest frame times: the tail of the
        // ascending sort.
        let slow_avg = sorted[n - slow_count..].iter().sum::<f64>() / slow_count as f64;
        Some(FpsSummary {
            fps_current: 1000.0 / last,
            fps_average: 1000.0 / avg_ms,
            fps_one_percent_low: 1000.0 / slow_avg,
            frame_time_ms: last,
            frames: n,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn steady_60fps() {
        let mut f = FrameStats::new(600);
        for _ in 0..100 {
            f.push_frame_time_ms(1000.0 / 60.0);
        }
        let s = f.summary().unwrap();
        assert!((s.fps_average - 60.0).abs() < 0.1);
        assert!((s.fps_one_percent_low - 60.0).abs() < 0.1);
    }
    #[test]
    fn one_percent_low_catches_stutter() {
        let mut f = FrameStats::new(1000);
        for _ in 0..990 {
            f.push_frame_time_ms(10.0);
        } // 100 fps
        for _ in 0..10 {
            f.push_frame_time_ms(100.0);
        } // 10 fps stutters = slowest 1%
        let s = f.summary().unwrap();
        assert!(
            (s.fps_one_percent_low - 10.0).abs() < 0.1,
            "got {}",
            s.fps_one_percent_low
        );
        assert!(s.fps_average > 90.0);
    }
    #[test]
    fn rejects_garbage() {
        let mut f = FrameStats::new(10);
        f.push_frame_time_ms(0.0);
        f.push_frame_time_ms(-5.0);
        f.push_frame_time_ms(f64::NAN);
        assert!(f.summary().is_none());
    }
}
