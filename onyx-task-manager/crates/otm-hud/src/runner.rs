//! Locating and running the PresentMon console application as a
//! companion process.
//!
//! Verified against the official console README
//! (`README-ConsoleApplication.md`, GameTechDev/PresentMon):
//! - `--process_name <name>` — only record that exe name.
//! - `--output_stdout` — write CSV to stdout (we read it line by line).
//! - `--stop_existing_session` — stop an existing trace session of the
//!   same name before starting.
//! - `--session_name <name>` — we pass our own name so
//!   `--stop_existing_session` can only ever stop *our* previous
//!   session, never a PresentMon/CapFrameX session the user started.
//! - `--no_console_stats` — keep stdout pure CSV.
//!
//! PresentMon reads ETW presentation events externally: no injection,
//! no hooking, nothing loaded into the game. Starting the ETW trace
//! session needs administrator privilege or membership in the
//! "Performance Log Users" group; without it PresentMon fails with an
//! access-denied error, which the caller maps to
//! [`crate::FpsState::PermissionRequired`] using [`PresentMonRunner::stderr_tail`].

use std::ffi::OsStr;
#[allow(unused_imports)] // only the Windows spawn path reads the pipes
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
#[allow(unused_imports)]
use std::process::{Child, Command, Stdio};
#[allow(unused_imports)]
use std::sync::mpsc::{channel, Receiver};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

#[allow(unused_imports)]
use crate::parser::{FrameEvent, PresentMonParser};

/// Error returned when no PresentMon executable is found. Callers map
/// this to [`crate::FpsState::PresentMonMissing`].
pub const PRESENTMON_MISSING_ERROR: &str =
    "PresentMonMissing: PresentMon.exe not found beside the application or on PATH";

const CANDIDATE_NAMES: &[&str] = &["PresentMon.exe", "PresentMon-x64.exe", "presentmon"];
#[allow(dead_code)] // only the Windows spawn path starts a session
const SESSION_NAME: &str = "ONYXTaskManager";

/// Find PresentMon beside the application first, then on `PATH`.
/// Returns `None` when absent — the caller shows the explicit
/// `PresentMonMissing` state; there is no fallback measurement.
pub fn locate_presentmon(exe_dir: &Path) -> Option<PathBuf> {
    locate_in(exe_dir, std::env::var_os("PATH").as_deref())
}

fn locate_in(exe_dir: &Path, path_var: Option<&OsStr>) -> Option<PathBuf> {
    for name in CANDIDATE_NAMES {
        let candidate = exe_dir.join(name);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    if let Some(path_var) = path_var {
        for dir in std::env::split_paths(path_var) {
            for name in CANDIDATE_NAMES {
                let candidate = dir.join(name);
                if candidate.is_file() {
                    return Some(candidate);
                }
            }
        }
    }
    None
}

/// A running PresentMon companion process. Dropping it (or calling
/// [`PresentMonRunner::stop`]) terminates **only this companion** —
/// never the game, never any other process.
pub struct PresentMonRunner {
    child: Option<Child>,
    reader: Option<JoinHandle<()>>,
    stderr_tail: Arc<Mutex<Vec<String>>>,
    /// Parsed frames from the companion's stdout.
    pub events: Receiver<FrameEvent>,
}

impl PresentMonRunner {
    /// Spawn PresentMon (located beside the current executable, then on
    /// PATH) targeting `target_process_name` (exe name, e.g.
    /// "game.exe").
    ///
    /// Errors: [`PRESENTMON_MISSING_ERROR`] when the binary is absent;
    /// on non-Windows always an explicit error, because PresentMon
    /// capture is Windows ETW only.
    pub fn spawn(target_process_name: &str) -> Result<Self, String> {
        #[cfg(not(windows))]
        {
            let _ = target_process_name;
            Err("PresentMon requires Windows ETW: frame capture is only \
                 available on Windows"
                .to_string())
        }
        #[cfg(windows)]
        {
            let exe_dir = std::env::current_exe()
                .ok()
                .and_then(|p| p.parent().map(Path::to_path_buf))
                .unwrap_or_else(|| PathBuf::from("."));
            let exe = locate_presentmon(&exe_dir)
                .ok_or_else(|| PRESENTMON_MISSING_ERROR.to_string())?;
            Self::spawn_at(&exe, target_process_name)
        }
    }

    /// Spawn a specific PresentMon executable. Same Windows-only rule.
    pub fn spawn_at(exe: &Path, target_process_name: &str) -> Result<Self, String> {
        #[cfg(not(windows))]
        {
            let _ = (exe, target_process_name);
            Err("PresentMon requires Windows ETW: frame capture is only \
                 available on Windows"
                .to_string())
        }
        #[cfg(windows)]
        {
            if !exe.is_file() {
                return Err(PRESENTMON_MISSING_ERROR.to_string());
            }
            if target_process_name.trim().is_empty() {
                return Err("target process name must not be empty".to_string());
            }
            let mut command = Command::new(exe);
            command
                .arg("--process_name")
                .arg(target_process_name)
                .arg("--output_stdout")
                .arg("--no_console_stats")
                .arg("--session_name")
                .arg(SESSION_NAME)
                .arg("--stop_existing_session")
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped());
            // No console window for the companion: the HUD must never
            // flash a CMD window at the user.
            {
                use std::os::windows::process::CommandExt;
                const CREATE_NO_WINDOW: u32 = 0x0800_0000;
                command.creation_flags(CREATE_NO_WINDOW);
            }
            let mut child = command
                .spawn()
                .map_err(|e| format!("failed to start PresentMon ({}): {e}", exe.display()))?;

            let stdout = child
                .stdout
                .take()
                .ok_or_else(|| "PresentMon stdout was not piped".to_string())?;
            let stderr_tail = Arc::new(Mutex::new(Vec::<String>::new()));
            if let Some(stderr) = child.stderr.take() {
                let tail = Arc::clone(&stderr_tail);
                std::thread::spawn(move || {
                    for line in BufReader::new(stderr).lines().map_while(Result::ok) {
                        if let Ok(mut buf) = tail.lock() {
                            buf.push(line);
                            if buf.len() > 20 {
                                buf.remove(0);
                            }
                        }
                    }
                });
            }

            let (tx, rx) = channel::<FrameEvent>();
            let reader = std::thread::spawn(move || {
                let mut parser: Option<PresentMonParser> = None;
                for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                    if let Some(p) = PresentMonParser::from_header(&line) {
                        parser = Some(p);
                        continue;
                    }
                    if let Some(event) = parser.as_ref().and_then(|p| p.parse_line(&line)) {
                        // Unbounded channel: sending never blocks the
                        // reader, so PresentMon's stdout pipe is always
                        // drained even if the UI is busy.
                        if tx.send(event).is_err() {
                            break;
                        }
                    }
                }
            });

            Ok(PresentMonRunner {
                child: Some(child),
                reader: Some(reader),
                stderr_tail,
                events: rx,
            })
        }
    }

    /// Last stderr lines from the companion (e.g. the ETW
    /// access-denied message), for mapping to `PermissionRequired`
    /// and for honest diagnostics.
    pub fn stderr_tail(&self) -> Vec<String> {
        self.stderr_tail
            .lock()
            .map(|buf| buf.clone())
            .unwrap_or_default()
    }

    pub fn is_running(&mut self) -> bool {
        match self.child.as_mut() {
            Some(child) => matches!(child.try_wait(), Ok(None)),
            None => false,
        }
    }

    /// Terminate the companion process only and join the reader thread.
    pub fn stop(&mut self) {
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        if let Some(reader) = self.reader.take() {
            let _ = reader.join();
        }
    }
}

impl Drop for PresentMonRunner {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn empty_temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "otm-hud-test-{}-{}",
            std::process::id(),
            tag
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn locate_in_empty_dir_with_empty_path_is_none() {
        let dir = empty_temp_dir("empty");
        // Empty PATH keeps the test deterministic on machines that do
        // have PresentMon installed; the search logic is identical.
        assert_eq!(locate_in(&dir, Some(OsStr::new(""))), None);
        assert_eq!(locate_in(&dir, None), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn locate_prefers_beside_the_app_then_path() {
        let app_dir = empty_temp_dir("app");
        let path_dir = empty_temp_dir("path");
        std::fs::write(path_dir.join("PresentMon-x64.exe"), b"test fixture").unwrap();
        // Found via PATH when not beside the app.
        assert_eq!(
            locate_in(&app_dir, Some(path_dir.as_os_str())),
            Some(path_dir.join("PresentMon-x64.exe"))
        );
        // Beside the app wins over PATH.
        std::fs::write(app_dir.join("PresentMon.exe"), b"test fixture").unwrap();
        assert_eq!(
            locate_in(&app_dir, Some(path_dir.as_os_str())),
            Some(app_dir.join("PresentMon.exe"))
        );
        let _ = std::fs::remove_dir_all(&app_dir);
        let _ = std::fs::remove_dir_all(&path_dir);
    }

    #[test]
    fn missing_error_matches_presentmon_missing_state() {
        assert!(PRESENTMON_MISSING_ERROR.starts_with("PresentMonMissing"));
        assert_eq!(
            crate::FpsState::PresentMonMissing.as_str(),
            "presentmon_missing"
        );
    }

    #[cfg(not(windows))]
    #[test]
    fn spawn_off_windows_is_an_explicit_error() {
        // PresentMonRunner is not Debug, so match instead of unwrap_err.
        match PresentMonRunner::spawn("game.exe") {
            Ok(_) => panic!("spawn must fail off Windows"),
            Err(e) => assert!(e.contains("PresentMon requires Windows ETW"), "got: {e}"),
        }
        match PresentMonRunner::spawn_at(Path::new("PresentMon.exe"), "game.exe") {
            Ok(_) => panic!("spawn_at must fail off Windows"),
            Err(e) => assert!(e.contains("PresentMon requires Windows ETW"), "got: {e}"),
        }
    }
}
