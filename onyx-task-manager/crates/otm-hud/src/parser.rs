//! Parser for PresentMon console CSV output (`--output_stdout`).
//!
//! Columns are located **by header name**, never by fixed position:
//! PresentMon 1.x and 2.x emit different column sets/orders, and options
//! such as `--v1_metrics` change them again. The one column we require
//! is the frame time (`MsBetweenPresents`: time between this Present()
//! call and the previous one, in milliseconds, per the official console
//! README). `Application` and `ProcessID` are read when present.

/// One presented frame, as reported by PresentMon.
#[derive(Clone, Debug, PartialEq)]
pub struct FrameEvent {
    pub process_name: String,
    pub pid: Option<u32>,
    pub frame_time_ms: f64,
}

#[derive(Clone, Debug)]
pub struct PresentMonParser {
    application_idx: Option<usize>,
    process_id_idx: Option<usize>,
    frame_time_idx: usize,
    dropped_idx: Option<usize>,
    displayed_time_idx: Option<usize>,
    column_count: usize,
}

fn normalize_header(name: &str) -> String {
    name.trim()
        .trim_start_matches('\u{feff}')
        .trim_matches('"')
        .trim()
        .to_ascii_lowercase()
}

impl PresentMonParser {
    /// Build a parser from a PresentMon CSV header line. Returns `None`
    /// if the line is not a header carrying a frame-time column (so
    /// banner lines such as `**RECORDING**` are safely rejected).
    pub fn from_header(line: &str) -> Option<Self> {
        let columns: Vec<String> = line.split(',').map(normalize_header).collect();
        let find = |names: &[&str]| {
            columns
                .iter()
                .position(|c| names.contains(&c.as_str()))
        };
        // `MsBetweenPresents` is the documented name in both the 1.x and
        // 2.x console metric sets. `FrameTime` is accepted defensively
        // for layouts that rename it; it is not relied upon.
        let frame_time_idx = find(&["msbetweenpresents", "frametime", "msframetime"])?;
        Some(PresentMonParser {
            application_idx: find(&["application", "applicationname"]),
            process_id_idx: find(&["processid", "pid"]),
            frame_time_idx,
            dropped_idx: find(&["dropped"]),
            displayed_time_idx: find(&["displayedtime"]),
            column_count: columns.len(),
        })
    }

    /// True if `line` looks like a PresentMon CSV header.
    pub fn is_header(line: &str) -> bool {
        Self::from_header(line).is_some()
    }

    /// Parse one CSV data line. Returns `None` for malformed lines,
    /// `NA`/empty/non-positive frame times, and frames PresentMon says
    /// never reached the screen (`Dropped=1` in 1.x metrics, or
    /// `DisplayedTime=NA` in 2.x metrics) — the HUD reports displayed
    /// frames, and the next displayed frame's `MsBetweenPresents`
    /// already spans the dropped interval.
    pub fn parse_line(&self, line: &str) -> Option<FrameEvent> {
        let line = line.trim();
        if line.is_empty() {
            return None;
        }
        let fields: Vec<&str> = line.split(',').collect();
        if fields.len() < self.column_count.min(self.frame_time_idx + 1) {
            return None;
        }
        let field = |idx: Option<usize>| -> Option<&str> {
            idx.and_then(|i| fields.get(i)).map(|s| s.trim().trim_matches('"').trim())
        };

        if let Some(dropped) = field(self.dropped_idx) {
            if dropped == "1" {
                return None;
            }
        }
        if let Some(displayed) = field(self.displayed_time_idx) {
            if displayed.eq_ignore_ascii_case("NA") {
                return None;
            }
        }

        let raw = field(Some(self.frame_time_idx))?;
        if raw.is_empty() || raw.eq_ignore_ascii_case("NA") {
            return None;
        }
        let frame_time_ms: f64 = raw.parse().ok()?;
        if !frame_time_ms.is_finite() || frame_time_ms <= 0.0 {
            return None;
        }

        Some(FrameEvent {
            process_name: field(self.application_idx).unwrap_or("").to_string(),
            pid: field(self.process_id_idx).and_then(|s| s.parse::<u32>().ok()),
            frame_time_ms,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // TEST FIXTURES ONLY — sample lines in the documented PresentMon CSV
    // format, used to exercise the parser. They are not product data and
    // no number derived from them is ever shown to a user.
    //
    // 1.x-style header (documented columns, classic order):
    const HEADER_V1: &str = "Application,ProcessID,SwapChainAddress,Runtime,SyncInterval,\
        PresentFlags,AllowsTearing,PresentMode,Dropped,TimeInSeconds,MsBetweenPresents,\
        MsBetweenDisplayChange,MsInPresentAPI,MsUntilRenderComplete,MsUntilDisplayed";
    // 2.x-style header (default metrics from the official console README):
    const HEADER_V2: &str = "Application,ProcessID,SwapChainAddress,PresentRuntime,\
        SyncInterval,PresentFlags,AllowsTearing,PresentMode,FrameType,CPUStartTime,\
        MsCPUBusy,MsCPUWait,MsGPULatency,MsGPUTime,MsGPUBusy,MsGPUWait,DisplayLatency,\
        DisplayedTime,MsAnimationError,AnimationTime,MsBetweenPresents,MsInPresentAPI,\
        MsBetweenDisplayChange,MsUntilDisplayed,MsRenderPresentLatency";

    #[test]
    fn parses_v1_header_and_line_by_name() {
        let parser = PresentMonParser::from_header(HEADER_V1).unwrap();
        let ev = parser
            .parse_line(
                "game.exe,4242,0x0000000000000001,DXGI,0,0,1,Hardware: Independent Flip,\
                 0,1.500,16.667,16.667,0.120,8.000,9.000",
            )
            .unwrap();
        assert_eq!(ev.process_name, "game.exe");
        assert_eq!(ev.pid, Some(4242));
        assert!((ev.frame_time_ms - 16.667).abs() < 1e-9);
    }

    #[test]
    fn parses_v2_header_and_line_by_name() {
        let parser = PresentMonParser::from_header(HEADER_V2).unwrap();
        let ev = parser
            .parse_line(
                "game.exe,4242,0x1,DXGI,0,0,1,Hardware: Independent Flip,Application,\
                 1.500,4.0,12.667,1.0,8.0,7.5,0.5,20.0,16.667,0.1,1.500,16.667,0.120,\
                 16.667,9.000,8.000",
            )
            .unwrap();
        assert_eq!(ev.process_name, "game.exe");
        assert_eq!(ev.pid, Some(4242));
        assert!((ev.frame_time_ms - 16.667).abs() < 1e-9);
    }

    #[test]
    fn column_order_does_not_matter() {
        let parser =
            PresentMonParser::from_header("MsBetweenPresents,ProcessID,Application").unwrap();
        let ev = parser.parse_line("8.333,777,other.exe").unwrap();
        assert_eq!(ev.process_name, "other.exe");
        assert_eq!(ev.pid, Some(777));
        assert!((ev.frame_time_ms - 8.333).abs() < 1e-9);
    }

    #[test]
    fn rejects_banner_and_headerless_lines() {
        assert!(PresentMonParser::from_header("**RECORDING**").is_none());
        assert!(PresentMonParser::from_header("Application,ProcessID").is_none());
        assert!(!PresentMonParser::is_header("game.exe,4242,16.667"));
    }

    #[test]
    fn ignores_na_and_malformed_lines() {
        let parser = PresentMonParser::from_header(HEADER_V1).unwrap();
        // NA frame time.
        assert!(parser
            .parse_line(
                "game.exe,4242,0x1,DXGI,0,0,1,Composed: Flip,0,1.5,NA,NA,0,0,0"
            )
            .is_none());
        // Empty / garbage / zero / negative frame time.
        for bad in ["", "not,a,csv,line", "game.exe,4242", "x"] {
            assert!(parser.parse_line(bad).is_none(), "line: {bad:?}");
        }
        let minimal = PresentMonParser::from_header("Application,ProcessID,MsBetweenPresents")
            .unwrap();
        assert!(minimal.parse_line("game.exe,1,0").is_none());
        assert!(minimal.parse_line("game.exe,1,-4.2").is_none());
        assert!(minimal.parse_line("game.exe,1,abc").is_none());
        assert!(minimal.parse_line("game.exe,1,NaN").is_none());
    }

    #[test]
    fn ignores_dropped_and_undisplayed_frames() {
        let v1 = PresentMonParser::from_header(HEADER_V1).unwrap();
        assert!(v1
            .parse_line(
                "game.exe,4242,0x1,DXGI,0,0,1,Composed: Flip,1,1.5,16.667,0,0.1,8,0"
            )
            .is_none());
        let v2 = PresentMonParser::from_header(HEADER_V2).unwrap();
        assert!(v2
            .parse_line(
                "game.exe,4242,0x1,DXGI,0,0,1,Composed: Flip,Application,1.5,4,12,1,8,\
                 7.5,0.5,20,NA,0.1,1.5,16.667,0.12,16.667,9,8"
            )
            .is_none());
    }

    #[test]
    fn missing_pid_is_none_not_zero() {
        let parser =
            PresentMonParser::from_header("Application,ProcessID,MsBetweenPresents").unwrap();
        let ev = parser.parse_line("<unknown>,,16.667").unwrap();
        assert_eq!(ev.process_name, "<unknown>");
        assert_eq!(ev.pid, None);
    }
}
