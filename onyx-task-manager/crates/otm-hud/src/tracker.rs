//! Feeds PresentMon stdout lines into `otm_core::fps::FrameStats` and
//! reports an explicit [`FpsState`] instead of a number when there is
//! nothing real to report.

use otm_core::fps::{FpsSummary, FrameStats};

use crate::parser::{FrameEvent, PresentMonParser};
use crate::FpsState;

/// Default rolling window: ~10 seconds at 60 FPS, ~4 seconds at 144 FPS.
pub const DEFAULT_FRAME_CAPACITY: usize = 600;

pub struct FpsTracker {
    parser: Option<PresentMonParser>,
    stats: FrameStats,
    /// Exe name to accept frames for (case-insensitive). `None` accepts
    /// every process PresentMon reports.
    target_process: Option<String>,
    /// Explicit state set by the runner layer (missing binary, denied
    /// permission, unsupported platform). Wins over the derived state
    /// until a real frame arrives.
    explicit_state: Option<FpsState>,
    frames_seen: u64,
}

impl FpsTracker {
    pub fn new(target_process: Option<String>) -> Self {
        Self::with_capacity(target_process, DEFAULT_FRAME_CAPACITY)
    }

    pub fn with_capacity(target_process: Option<String>, capacity: usize) -> Self {
        FpsTracker {
            parser: None,
            stats: FrameStats::new(capacity.max(1)),
            target_process,
            explicit_state: None,
            frames_seen: 0,
        }
    }

    pub fn target_process(&self) -> Option<&str> {
        self.target_process.as_deref()
    }

    /// Record a runner-level state (e.g. `PresentMonMissing`,
    /// `PermissionRequired`). Cleared automatically by the first real
    /// frame ingested afterwards.
    pub fn set_state(&mut self, state: FpsState) {
        self.explicit_state = Some(state);
    }

    /// Current state: explicit runner state if set, else `Active` once
    /// at least one frame has been ingested, else `GameNotDetected`.
    pub fn state(&self) -> FpsState {
        if let Some(state) = &self.explicit_state {
            return state.clone();
        }
        if self.frames_seen > 0 {
            FpsState::Active
        } else {
            FpsState::GameNotDetected
        }
    }

    pub fn frames_seen(&self) -> u64 {
        self.frames_seen
    }

    /// Ingest one line of PresentMon stdout. Header lines (re)configure
    /// the parser; banner/malformed/`NA` lines and frames for other
    /// processes are ignored. Returns the accepted frame, if any.
    pub fn ingest_line(&mut self, line: &str) -> Option<FrameEvent> {
        if let Some(parser) = PresentMonParser::from_header(line) {
            self.parser = Some(parser);
            return None;
        }
        let parser = self.parser.as_ref()?;
        let event = parser.parse_line(line)?;
        if let Some(target) = &self.target_process {
            if !event.process_name.eq_ignore_ascii_case(target) {
                return None;
            }
        }
        self.stats.push_frame_time_ms(event.frame_time_ms);
        self.frames_seen += 1;
        self.explicit_state = None;
        Some(event)
    }

    /// Ingest an already-parsed frame (e.g. from
    /// [`crate::PresentMonRunner`]'s channel). Same target filtering.
    pub fn ingest_event(&mut self, event: &FrameEvent) -> bool {
        if let Some(target) = &self.target_process {
            if !event.process_name.eq_ignore_ascii_case(target) {
                return false;
            }
        }
        self.stats.push_frame_time_ms(event.frame_time_ms);
        self.frames_seen += 1;
        self.explicit_state = None;
        true
    }

    /// FPS summary over the rolling window, or `None` when no frame has
    /// been measured yet — the UI shows [`FpsTracker::state`] then,
    /// never an invented number.
    pub fn summary(&self) -> Option<FpsSummary> {
        self.stats.summary()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // TEST FIXTURES ONLY — synthetic PresentMon-format lines; not
    // product data (see parser tests).
    const HEADER: &str = "Application,ProcessID,MsBetweenPresents";

    fn line(name: &str, frame_time_ms: f64) -> String {
        format!("{name},4242,{frame_time_ms}")
    }

    #[test]
    fn tracker_computes_fps_and_one_percent_low() {
        let mut tracker = FpsTracker::with_capacity(Some("game.exe".into()), 1000);
        assert_eq!(tracker.state(), FpsState::GameNotDetected);
        assert!(tracker.summary().is_none());

        tracker.ingest_line(HEADER);
        // 990 frames at 10 ms (100 FPS) + 10 stutter frames at 100 ms
        // (the slowest 1%): average stays high, 1% low must catch it.
        for _ in 0..990 {
            assert!(tracker.ingest_line(&line("game.exe", 10.0)).is_some());
        }
        for _ in 0..10 {
            assert!(tracker.ingest_line(&line("game.exe", 100.0)).is_some());
        }

        assert_eq!(tracker.state(), FpsState::Active);
        assert_eq!(tracker.frames_seen(), 1000);
        let s = tracker.summary().unwrap();
        assert_eq!(s.frames, 1000);
        assert!(s.fps_average > 90.0, "avg {}", s.fps_average);
        assert!(
            (s.fps_one_percent_low - 10.0).abs() < 0.1,
            "1% low {}",
            s.fps_one_percent_low
        );
        assert!((s.frame_time_ms - 100.0).abs() < 1e-9);
    }

    #[test]
    fn steady_rate_gives_matching_fps() {
        let mut tracker = FpsTracker::new(None);
        tracker.ingest_line(HEADER);
        for _ in 0..120 {
            tracker.ingest_line(&line("game.exe", 1000.0 / 60.0));
        }
        let s = tracker.summary().unwrap();
        assert!((s.fps_average - 60.0).abs() < 0.1);
        assert!((s.fps_current - 60.0).abs() < 0.1);
        assert!((s.fps_one_percent_low - 60.0).abs() < 0.1);
    }

    #[test]
    fn other_processes_and_garbage_are_ignored() {
        let mut tracker = FpsTracker::new(Some("game.exe".into()));
        // Data before any header: ignored, not guessed.
        assert!(tracker.ingest_line(&line("game.exe", 16.667)).is_none());
        tracker.ingest_line("**RECORDING**");
        tracker.ingest_line(HEADER);
        assert!(tracker.ingest_line(&line("browser.exe", 16.667)).is_none());
        assert!(tracker.ingest_line("game.exe,4242,NA").is_none());
        assert!(tracker.ingest_line("garbage").is_none());
        assert_eq!(tracker.state(), FpsState::GameNotDetected);
        assert!(tracker.summary().is_none());
        // Target match is case-insensitive (Windows exe names are).
        assert!(tracker.ingest_line(&line("GAME.EXE", 16.667)).is_some());
        assert_eq!(tracker.state(), FpsState::Active);
    }

    #[test]
    fn explicit_state_wins_until_first_real_frame() {
        let mut tracker = FpsTracker::new(Some("game.exe".into()));
        tracker.set_state(FpsState::PresentMonMissing);
        assert_eq!(tracker.state(), FpsState::PresentMonMissing);
        tracker.ingest_line(HEADER);
        assert_eq!(tracker.state(), FpsState::PresentMonMissing);
        tracker.ingest_line(&line("game.exe", 16.667));
        assert_eq!(tracker.state(), FpsState::Active);

        tracker.set_state(FpsState::PermissionRequired("access denied".into()));
        assert_eq!(tracker.state().as_str(), "permission_required");
    }
}
