//! ONYX Task Manager — Windows platform layer.
//!
//! Every function here either performs the real Windows call or returns an
//! explicit error / `Availability::Unavailable(reason)`. There are no fake
//! numbers, no simulated successes, and no decorative buttons: if Windows
//! refuses (access denied, protected process, process already in another
//! job, …) the refusal is returned with a human-readable reason.
//!
//! On non-Windows targets the crate still compiles so the workspace can be
//! type-checked and the pure logic unit-tested anywhere; every OS operation
//! then fails with "requires Windows". The pure logic — process guard,
//! protected-service list, priority-class conversion — runs identically on
//! all platforms and is covered by unit tests.
//!
//! Safety rules enforced here (TM-07), before any handle is opened:
//! PID 0 and 4 and the critical process names from `otm-core`
//! (`CRITICAL_PROCESS_NAMES`) are refused for terminate / suspend / resume /
//! priority / affinity / job assignment. This layer never bypasses UAC or
//! PPL, never injects, and installs no driver; when Windows says no, the
//! caller gets the reason.

use std::fmt;

use otm_core::rules::PriorityClass;
use otm_core::{is_critical_name, is_critical_pid, Availability, GpuInfo};
use serde::{Deserialize, Serialize};

#[cfg(windows)]
mod win;

// ---------------------------------------------------------------------------
// Error type
// ---------------------------------------------------------------------------

/// A platform failure with a message meant to be shown to the user as-is
/// (the UI may wrap it in Arabic; the technical cause stays in the text).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlatformError(pub String);

impl fmt::Display for PlatformError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}
impl std::error::Error for PlatformError {}

pub type PResult<T> = Result<T, PlatformError>;

pub(crate) fn err<T>(msg: impl Into<String>) -> PResult<T> {
    Err(PlatformError(msg.into()))
}

#[allow(dead_code)] // only called from #[cfg(not(windows))] stubs
pub(crate) fn requires_windows<T>(what: &str) -> PResult<T> {
    err(format!(
        "{what} requires Windows; this build is not running on Windows, so nothing was done"
    ))
}

// ---------------------------------------------------------------------------
// Public data types (serde, so the UI / store can persist them verbatim)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServiceInfo {
    /// Service key name, e.g. "wuauserv".
    pub name: String,
    pub display_name: String,
    /// "running" / "stopped" / "start_pending" / … (see `service_state_str`).
    pub state: String,
    /// "automatic" / "manual" / "disabled" / "boot" / "system", or
    /// "unknown (…reason…)" when the config query was refused.
    pub start_type: String,
    /// PID of the hosting process when running; `None` when stopped or when
    /// Windows did not report one.
    pub pid: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StartupEntry {
    pub name: String,
    /// Command line (registry) or full shortcut/file path (Startup folder).
    pub command: String,
    /// Where the entry was found: "HKCU Run", "HKLM Run",
    /// "Startup folder (user)" or "Startup folder (all users)".
    pub source: String,
    /// From `StartupApproved\Run` / `StartupApproved\StartupFolder`
    /// (the switch Task Manager flips). `None` = the approved blob held
    /// an unrecognized switch byte, so the state is honestly unknown —
    /// never reported as a false enabled/disabled.
    pub enabled: Option<bool>,
    /// Why `enabled` is unknown, when it is.
    pub state_detail: Option<String>,
    /// Not read by this layer (no version-info parsing); always `None` for
    /// now, never guessed.
    pub publisher: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct UserSession {
    pub session_id: u32,
    /// Empty for sessions with no logged-on user (e.g. session 0 services).
    pub user_name: String,
    /// "active" / "connected" / "disconnected" / "idle" / … from WTS.
    pub state: String,
    pub is_current: bool,
}

/// Limits actually in force on a job, read back from Windows with
/// `QueryInformationJobObject`. This is the *applied* side of the
/// requested-vs-applied pair (TM-06): it can differ from what was asked
/// for, and the UI must show this, not the request.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct JobLimits {
    /// Hard CPU rate cap in percent of total CPU, if one is in force.
    pub cpu_rate_percent: Option<u32>,
    /// Per-process memory limit in bytes, if one is in force.
    pub memory_limit_bytes: Option<u64>,
}

/// RAII handle to a Windows Job Object. Closing it (drop) releases the job;
/// processes already assigned keep running (this layer never sets
/// kill-on-job-close, so dropping the handle cannot kill a user's app).
pub struct JobHandle {
    /// Raw `HANDLE` value; 0 on non-Windows (never constructed there).
    pub(crate) raw: isize,
}

// A job handle may be used from any thread (assign/query are thread-safe
// Win32 calls), so the handle is Send + Sync.
unsafe impl Send for JobHandle {}
unsafe impl Sync for JobHandle {}

impl Drop for JobHandle {
    fn drop(&mut self) {
        #[cfg(windows)]
        win::close_job_handle(self.raw);
    }
}

impl fmt::Debug for JobHandle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "JobHandle({:#x})", self.raw)
    }
}

// ---------------------------------------------------------------------------
// Pure logic (all platforms, unit-tested)
// ---------------------------------------------------------------------------

/// Refuse operations on processes this app must never touch: PID 0 (Idle),
/// PID 4 (System) and the critical names from `otm-core`. Runs before any
/// Windows call, on every platform, so the refusal is identical everywhere.
pub fn guard_process(pid: u32, name: &str) -> PResult<()> {
    if is_critical_pid(pid) {
        return err(format!(
            "refused: PID {pid} is a core Windows process (Idle/System) and must never be modified"
        ));
    }
    if is_critical_name(name) {
        return err(format!(
            "refused: '{name}' is a critical Windows process; terminating, suspending or limiting it can crash or destabilise the system"
        ));
    }
    Ok(())
}

/// Services this app refuses to start/stop: security, RPC/session plumbing
/// and other services whose stoppage breaks Windows or its protection.
/// Compared case-insensitively against the service key name.
pub const PROTECTED_SERVICES: &[&str] = &[
    "WinDefend",             // Microsoft Defender Antivirus
    "WdNisSvc",              // Defender network inspection
    "Sense",                 // Defender for Endpoint sensor
    "MpsSvc",                // Windows Defender Firewall
    "BFE",                   // Base Filtering Engine (firewall core)
    "SecurityHealthService", // Windows Security centre
    "wuauserv",              // Windows Update
    "UsoSvc",                // Update Orchestrator
    "RpcSs",                 // Remote Procedure Call
    "RpcEptMapper",          // RPC endpoint mapper
    "DcomLaunch",            // DCOM server process launcher
    "LSM",                   // Local Session Manager
    "PlugPlay",              // Plug and Play
    "Power",                 // Power service
    "ProfSvc",               // User Profile Service
    "Schedule",              // Task Scheduler
    "EventLog",              // Windows Event Log
    "SamSs",                 // Security Accounts Manager
    "CryptSvc",              // Cryptographic Services (signature checks)
    "TrustedInstaller",      // Windows Modules Installer
    "sppsvc",                // Software Protection
    "Winmgmt",               // Windows Management Instrumentation
    "Dhcp",                  // DHCP client (network identity)
    "Dnscache",              // DNS client
    "nsi",                   // Network Store Interface
    "TermService",           // Remote Desktop Services
    "SessionEnv",            // Remote Desktop configuration
    "AudioEndpointBuilder",  // audio plumbing
    "Audiosrv",              // Windows Audio
];

pub fn is_protected_service(name: &str) -> bool {
    PROTECTED_SERVICES
        .iter()
        .any(|p| p.eq_ignore_ascii_case(name.trim()))
}

fn guard_service_change(name: &str, action: &str) -> PResult<()> {
    if name.trim().is_empty() {
        return err("refused: empty service name");
    }
    if is_protected_service(name) {
        return err(format!(
            "refused: '{name}' is a protected Windows service (security / core plumbing); this app will not {action} it"
        ));
    }
    Ok(())
}

/// Windows priority-class constants (`PROCESS_CREATION_FLAGS` values).
/// Pure conversion, kept separate from `cfg(windows)` so it is testable
/// anywhere.
pub fn priority_to_windows_value(p: PriorityClass) -> u32 {
    match p {
        PriorityClass::Idle => 0x0000_0040,        // IDLE_PRIORITY_CLASS
        PriorityClass::BelowNormal => 0x0000_4000, // BELOW_NORMAL_PRIORITY_CLASS
        PriorityClass::Normal => 0x0000_0020,      // NORMAL_PRIORITY_CLASS
        PriorityClass::AboveNormal => 0x0000_8000, // ABOVE_NORMAL_PRIORITY_CLASS
        PriorityClass::High => 0x0000_0080,        // HIGH_PRIORITY_CLASS
        PriorityClass::Realtime => 0x0000_0100,    // REALTIME_PRIORITY_CLASS
    }
}

pub fn windows_value_to_priority(v: u32) -> Option<PriorityClass> {
    match v {
        0x0000_0040 => Some(PriorityClass::Idle),
        0x0000_4000 => Some(PriorityClass::BelowNormal),
        0x0000_0020 => Some(PriorityClass::Normal),
        0x0000_8000 => Some(PriorityClass::AboveNormal),
        0x0000_0080 => Some(PriorityClass::High),
        0x0000_0100 => Some(PriorityClass::Realtime),
        _ => None,
    }
}

/// Human-readable text for a Win32 error code. Pure; used for every
/// `GetLastError` this layer surfaces so "error 5" is never shown raw.
pub fn describe_win32_error(code: u32) -> String {
    let meaning = match code {
        0 => "success",
        2 => "file or path not found",
        3 => "path not found",
        5 => "access denied (the process is protected, owned by another user, or needs administrator rights)",
        6 => "invalid handle (the process may have already exited)",
        8 => "not enough memory",
        87 => "invalid parameter",
        1056 => "an instance of the service is already running",
        1060 => "the specified service does not exist",
        1062 => "the service has not been started",
        1053 => "the service did not respond to the start/control request in time",
        1058 => "the service is disabled or has no enabled devices associated with it",
        1075 => "the dependency service does not exist or is marked for deletion",
        1223 => "the operation was cancelled by the user (e.g. UAC prompt declined)",
        1314 => "a required privilege is not held by this process (administrator rights needed)",
        299 => "only part of a memory request was completed (process may be exiting)",
        _ => "Windows error",
    };
    format!("{meaning} (Win32 error {code})")
}

/// SERVICE_STATUS dwCurrentState → stable string.
pub fn service_state_str(state: u32) -> &'static str {
    match state {
        1 => "stopped",
        2 => "start_pending",
        3 => "stop_pending",
        4 => "running",
        5 => "continue_pending",
        6 => "pause_pending",
        7 => "paused",
        _ => "unknown",
    }
}

/// QUERY_SERVICE_CONFIG dwStartType → stable string.
pub fn service_start_type_str(start_type: u32) -> &'static str {
    match start_type {
        0 => "boot",
        1 => "system",
        2 => "automatic",
        3 => "manual",
        4 => "disabled",
        _ => "unknown",
    }
}

/// WTS_CONNECTSTATE_CLASS value → stable string.
pub fn session_state_str(state: i32) -> &'static str {
    match state {
        0 => "active",
        1 => "connected",
        2 => "connect_query",
        3 => "shadow",
        4 => "disconnected",
        5 => "idle",
        6 => "listen",
        7 => "reset",
        8 => "down",
        9 => "init",
        _ => "unknown",
    }
}

// ---------------------------------------------------------------------------
// Process actions
// ---------------------------------------------------------------------------

/// Terminate one process (`OpenProcess(PROCESS_TERMINATE)` +
/// `TerminateProcess`). The guard runs first. Note this is a hard kill:
/// the app gets no chance to save; prefer [`request_graceful_close`] first
/// in the UI flow.
pub fn terminate_process(pid: u32, name: &str) -> PResult<()> {
    guard_process(pid, name)?;
    #[cfg(windows)]
    {
        win::terminate_process(pid, name)
    }
    #[cfg(not(windows))]
    {
        let _ = pid;
        requires_windows("terminate_process")
    }
}

/// Terminate a set of processes (a tree the caller collected). Every entry
/// is attempted even if some fail; returns how many were terminated, or an
/// error listing each failure (including how many did succeed) so nothing
/// is silently half-done.
pub fn terminate_tree(pids: &[(u32, String)]) -> PResult<usize> {
    let mut done = 0usize;
    let mut failures: Vec<String> = Vec::new();
    for (pid, name) in pids {
        match terminate_process(*pid, name) {
            Ok(()) => done += 1,
            Err(e) => failures.push(format!("{name} (PID {pid}): {}", e.0)),
        }
    }
    if failures.is_empty() {
        Ok(done)
    } else {
        err(format!(
            "terminated {done} of {} processes; failures: {}",
            pids.len(),
            failures.join("; ")
        ))
    }
}

/// Ask a process to close by posting `WM_CLOSE` to its visible top-level
/// windows (the same request as clicking the X button; the app may prompt
/// to save or refuse). Returns how many windows were posted to; 0 means the
/// process has no visible window to ask (background/console process).
pub fn request_graceful_close(pid: u32) -> PResult<usize> {
    if is_critical_pid(pid) {
        return err(format!(
            "refused: PID {pid} is a core Windows process and must never be closed"
        ));
    }
    #[cfg(windows)]
    {
        win::request_graceful_close(pid)
    }
    #[cfg(not(windows))]
    {
        let _ = pid;
        requires_windows("request_graceful_close")
    }
}

/// Set priority class; returns the previous class as text
/// (`PriorityClass::as_str`, or "unknown (0x…)" if Windows reported a
/// value outside the six known classes) so the caller can log/restore it.
pub fn set_priority(pid: u32, name: &str, class: PriorityClass) -> PResult<String> {
    guard_process(pid, name)?;
    #[cfg(windows)]
    {
        win::set_priority(pid, name, class)
    }
    #[cfg(not(windows))]
    {
        let _ = (pid, class);
        requires_windows("set_priority")
    }
}

pub fn get_priority(pid: u32) -> PResult<PriorityClass> {
    #[cfg(windows)]
    {
        win::get_priority(pid)
    }
    #[cfg(not(windows))]
    {
        let _ = pid;
        requires_windows("get_priority")
    }
}

/// Set CPU affinity mask; returns the previous mask for log/restore.
/// `mask` must select at least one core.
pub fn set_affinity(pid: u32, name: &str, mask: u64) -> PResult<u64> {
    guard_process(pid, name)?;
    if mask == 0 {
        return err("refused: affinity mask 0 selects no cores; a process must keep at least one");
    }
    #[cfg(windows)]
    {
        win::set_affinity(pid, name, mask)
    }
    #[cfg(not(windows))]
    {
        let _ = (pid, mask);
        requires_windows("set_affinity")
    }
}

pub fn get_affinity(pid: u32) -> PResult<u64> {
    #[cfg(windows)]
    {
        win::get_affinity(pid)
    }
    #[cfg(not(windows))]
    {
        let _ = pid;
        requires_windows("get_affinity")
    }
}

/// Suspend all threads of a process via `NtSuspendProcess` (ntdll).
///
/// WARNING: a suspended process is frozen exactly where it stands — if it
/// holds locks other apps need, they will stall until it is resumed, and
/// suspending a process that owns visible windows leaves a dead window on
/// screen. The UI must warn and always offer resume. Guard runs first.
pub fn suspend_process(pid: u32, name: &str) -> PResult<()> {
    guard_process(pid, name)?;
    #[cfg(windows)]
    {
        win::suspend_process(pid, name)
    }
    #[cfg(not(windows))]
    {
        let _ = pid;
        requires_windows("suspend_process")
    }
}

/// Resume a process previously suspended with [`suspend_process`]
/// (`NtResumeProcess`). Guard runs first.
pub fn resume_process(pid: u32, name: &str) -> PResult<()> {
    guard_process(pid, name)?;
    #[cfg(windows)]
    {
        win::resume_process(pid, name)
    }
    #[cfg(not(windows))]
    {
        let _ = pid;
        requires_windows("resume_process")
    }
}

/// Open Explorer with `path` selected (`explorer /select,"path"` via
/// ShellExecuteW). The path must exist.
pub fn open_file_location(path: &str) -> PResult<()> {
    if path.trim().is_empty() {
        return err("refused: empty path");
    }
    #[cfg(windows)]
    {
        win::open_file_location(path)
    }
    #[cfg(not(windows))]
    {
        let _ = path;
        requires_windows("open_file_location")
    }
}

/// Open the Windows file-properties dialog for `path`
/// (`SHObjectProperties`, shell32).
pub fn open_file_properties(path: &str) -> PResult<()> {
    if path.trim().is_empty() {
        return err("refused: empty path");
    }
    #[cfg(windows)]
    {
        win::open_file_properties(path)
    }
    #[cfg(not(windows))]
    {
        let _ = path;
        requires_windows("open_file_properties")
    }
}

/// Launch a program with `CreateProcessW`; returns the new PID.
/// `args` is a raw argument string appended after the quoted program path
/// (the caller is responsible for quoting arguments containing spaces).
pub fn launch_program(path: &str, args: &str) -> PResult<u32> {
    if path.trim().is_empty() {
        return err("refused: empty program path");
    }
    #[cfg(windows)]
    {
        win::launch_program(path, args, None)
    }
    #[cfg(not(windows))]
    {
        let _ = (path, args);
        requires_windows("launch_program")
    }
}

// ---------------------------------------------------------------------------
// Job Objects (hard limits)
// ---------------------------------------------------------------------------

/// Create a Job Object with the requested hard limits applied:
/// CPU rate cap (percent of total CPU, 1..=100, `HardCap`) and/or
/// per-process memory limit in bytes. At least one limit is required —
/// an empty job would be a decorative limit, which this app does not do.
/// Read the result back with [`query_job_limits`] before claiming the
/// limit is in force.
pub fn create_job(
    cpu_rate_percent: Option<u32>,
    memory_limit_bytes: Option<u64>,
) -> PResult<JobHandle> {
    if cpu_rate_percent.is_none() && memory_limit_bytes.is_none() {
        return err("refused: create_job needs at least one limit (CPU rate or memory)");
    }
    if let Some(p) = cpu_rate_percent {
        if !(1..=100).contains(&p) {
            return err(format!("refused: cpu_rate_percent {p} is outside 1..=100"));
        }
    }
    if let Some(m) = memory_limit_bytes {
        if m < 16 * 1024 * 1024 {
            return err(
                "refused: memory_limit_bytes below 16 MiB would kill most apps on assignment",
            );
        }
    }
    #[cfg(windows)]
    {
        win::create_job(cpu_rate_percent, memory_limit_bytes)
    }
    #[cfg(not(windows))]
    {
        let _ = (cpu_rate_percent, memory_limit_bytes);
        requires_windows("create_job")
    }
}

/// Assign an already-running process to a job. This can legitimately fail:
/// a process already in another job (common for apps launched by some
/// launchers/browsers), a protected process, or insufficient rights. The
/// error says which; the limit is then NOT in force and must not be
/// reported as applied. Guard runs first.
pub fn assign_process(job: &JobHandle, pid: u32, name: &str) -> PResult<()> {
    guard_process(pid, name)?;
    #[cfg(windows)]
    {
        win::assign_process(job, pid, name)
    }
    #[cfg(not(windows))]
    {
        let _ = (job, pid);
        requires_windows("assign_process")
    }
}

/// Launch a program directly under a job: created suspended, assigned,
/// then resumed — so the limit is in force from its first instruction.
/// If assignment fails the suspended child is terminated and the error
/// returned; it is never left running unlimited by accident.
pub fn launch_under_job(path: &str, args: &str, job: &JobHandle) -> PResult<u32> {
    if path.trim().is_empty() {
        return err("refused: empty program path");
    }
    #[cfg(windows)]
    {
        win::launch_program(path, args, Some(job))
    }
    #[cfg(not(windows))]
    {
        let _ = (path, args, job);
        requires_windows("launch_under_job")
    }
}

/// Read back the limits actually in force on the job
/// (`QueryInformationJobObject`) — the applied side of requested-vs-applied.
pub fn query_job_limits(job: &JobHandle) -> PResult<JobLimits> {
    #[cfg(windows)]
    {
        win::query_job_limits(job)
    }
    #[cfg(not(windows))]
    {
        let _ = job;
        requires_windows("query_job_limits")
    }
}

// ---------------------------------------------------------------------------
// Services
// ---------------------------------------------------------------------------

/// List Win32 services with state, start type and hosting PID
/// (`EnumServicesStatusExW` + per-service config query).
pub fn list_services() -> PResult<Vec<ServiceInfo>> {
    #[cfg(windows)]
    {
        win::list_services()
    }
    #[cfg(not(windows))]
    {
        requires_windows("list_services")
    }
}

/// Start a service. Protected services are refused (see
/// [`PROTECTED_SERVICES`]). Starting usually needs administrator rights;
/// without them Windows refuses and that refusal is returned verbatim.
pub fn start_service(name: &str) -> PResult<()> {
    guard_service_change(name, "start")?;
    #[cfg(windows)]
    {
        win::start_service(name)
    }
    #[cfg(not(windows))]
    {
        let _ = name;
        requires_windows("start_service")
    }
}

/// Stop a service (`SERVICE_CONTROL_STOP`). Protected services are
/// refused. Note dependents: Windows refuses to stop a service others
/// depend on unless they are stopped too; that refusal is returned.
pub fn stop_service(name: &str) -> PResult<()> {
    guard_service_change(name, "stop")?;
    #[cfg(windows)]
    {
        win::stop_service(name)
    }
    #[cfg(not(windows))]
    {
        let _ = name;
        requires_windows("stop_service")
    }
}

// ---------------------------------------------------------------------------
// Startup entries
// ---------------------------------------------------------------------------

/// StartupApproved switch byte → state. 0x02/0x06 = enabled,
/// 0x03/0x07 = disabled (folder entries use the 0x06/0x07 pair);
/// anything else is unknown, not a guess.
pub fn approved_byte_state(byte: u8) -> Option<bool> {
    match byte {
        0x02 | 0x06 => Some(true),
        0x03 | 0x07 => Some(false),
        _ => None,
    }
}

/// List startup entries from HKCU/HKLM `Run` keys and the user/all-users
/// Startup folders. `enabled` reflects the StartupApproved switch Task
/// Manager flips; no approved value = enabled (Windows default).
pub fn list_startup_entries() -> PResult<Vec<StartupEntry>> {
    #[cfg(windows)]
    {
        win::list_startup_entries()
    }
    #[cfg(not(windows))]
    {
        requires_windows("list_startup_entries")
    }
}

/// Enable/disable a startup entry; returns the previous enabled state so
/// the change can be logged and restored (TM-15).
///
/// Only HKCU `Run` entries are changed (via `StartupApproved\Run`, the
/// per-user switch Task Manager uses — the Run value itself is left
/// intact). HKLM entries are refused: changing them needs administrator
/// rights and affects every user. Folder entries are refused here too
/// (disabling one means moving the shortcut, a file operation the UI
/// should do explicitly, not silently).
pub fn set_startup_enabled(entry: &StartupEntry, enabled: bool) -> PResult<bool> {
    match entry.source.as_str() {
        "HKCU Run" => {}
        "HKLM Run" => {
            return err(format!(
                "refused: '{}' is an HKLM (all-users) startup entry; changing it needs administrator rights and affects every user, so this app leaves it alone",
                entry.name
            ));
        }
        other => {
            return err(format!(
                "refused: startup entries from '{other}' are not toggled by this layer (only HKCU Run entries are)"
            ));
        }
    }
    #[cfg(windows)]
    {
        win::set_startup_enabled(entry, enabled)
    }
    #[cfg(not(windows))]
    {
        let _ = enabled;
        requires_windows("set_startup_enabled")
    }
}

// ---------------------------------------------------------------------------
// Sessions, signature, GPU, misc
// ---------------------------------------------------------------------------

/// List logon sessions (`WTSEnumerateSessionsW` + user name per session).
/// No sensitive data: session id, user name, state, current flag only.
pub fn list_user_sessions() -> PResult<Vec<UserSession>> {
    #[cfg(windows)]
    {
        win::list_user_sessions()
    }
    #[cfg(not(windows))]
    {
        requires_windows("list_user_sessions")
    }
}

/// Verify a file's Authenticode signature with `WinVerifyTrust`.
/// `Available("signed: …")` when the chain verifies,
/// `Available("unsigned: …")` when the file simply has no signature
/// (a measured fact, not an error), and `Unavailable(reason)` when
/// verification itself could not be performed. Publisher name extraction
/// is not done in this layer, so it is never guessed.
pub fn verify_signature(path: &str) -> Availability<String> {
    if path.trim().is_empty() {
        return Availability::Unavailable("empty path".into());
    }
    #[cfg(windows)]
    {
        win::verify_signature(path)
    }
    #[cfg(not(windows))]
    {
        let _ = path;
        Availability::Unavailable(
            "verify_signature requires Windows; this build is not running on Windows".into(),
        )
    }
}

/// Enumerate GPUs via DXGI (`CreateDXGIFactory1` + `EnumAdapters1`):
/// adapter name, dedicated video memory and shared system memory are real
/// readings. Utilization / used memory / temperature / driver version are
/// `Unavailable` with the reason — DXGI alone does not provide them and
/// this layer does not invent them.
pub fn list_gpus() -> Availability<Vec<GpuInfo>> {
    #[cfg(windows)]
    {
        win::list_gpus()
    }
    #[cfg(not(windows))]
    {
        Availability::Unavailable(
            "list_gpus requires Windows; this build is not running on Windows".into(),
        )
    }
}

/// `(handle_count, thread_count)` for a process; each is `None` when
/// Windows would not provide it (protected process, already exited, …).
/// Never zero-filled.
pub fn process_handles_threads(pid: u32) -> (Option<u32>, Option<u32>) {
    #[cfg(windows)]
    {
        win::process_handles_threads(pid)
    }
    #[cfg(not(windows))]
    {
        let _ = pid;
        (None, None)
    }
}

/// Make a window click-through (or restore interactivity) by toggling
/// `WS_EX_TRANSPARENT | WS_EX_LAYERED` in its extended style (TM-10 HUD).
/// `hwnd_isize` is the raw `HWND` value from the UI framework.
pub fn set_hud_click_through(hwnd_isize: isize, enabled: bool) -> PResult<()> {
    if hwnd_isize == 0 {
        return err("refused: null window handle");
    }
    #[cfg(windows)]
    {
        win::set_hud_click_through(hwnd_isize, enabled)
    }
    #[cfg(not(windows))]
    {
        let _ = enabled;
        requires_windows("set_hud_click_through")
    }
}

/// Pin/unpin a window always-on-top (`SetWindowPos` HWND_TOPMOST /
/// HWND_NOTOPMOST, without moving, resizing or activating it).
pub fn set_always_on_top(hwnd_isize: isize, enabled: bool) -> PResult<()> {
    if hwnd_isize == 0 {
        return err("refused: null window handle");
    }
    #[cfg(windows)]
    {
        win::set_always_on_top(hwnd_isize, enabled)
    }
    #[cfg(not(windows))]
    {
        let _ = enabled;
        requires_windows("set_always_on_top")
    }
}

/// Find a top-level window by exact title (used to locate our own HUD
/// window for click-through styling). Returns the raw HWND value.
pub fn find_window_by_title(title: &str) -> PResult<isize> {
    #[cfg(windows)]
    {
        win::find_window_by_title(title)
    }
    #[cfg(not(windows))]
    {
        let _ = title;
        requires_windows("find_window_by_title")
    }
}

/// Whether this process runs elevated (administrator token). `false` on
/// non-Windows (there is no Windows token to ask).
pub fn is_elevated() -> bool {
    #[cfg(windows)]
    {
        win::is_elevated()
    }
    #[cfg(not(windows))]
    {
        false
    }
}

/// Parse a hotkey like "Ctrl+Shift+H" into Win32 modifier flags and a
/// virtual-key code. Pure logic, unit-tested on every platform.
/// MOD_ALT=1, MOD_CONTROL=2, MOD_SHIFT=4, MOD_WIN=8, MOD_NOREPEAT=0x4000.
pub fn parse_hotkey(text: &str) -> PResult<(u32, u32)> {
    let mut modifiers = 0x4000u32; // MOD_NOREPEAT: one event per press
    let mut vk: Option<u32> = None;
    for part in text.split('+').map(|p| p.trim()).filter(|p| !p.is_empty()) {
        match part.to_ascii_lowercase().as_str() {
            "ctrl" | "control" => modifiers |= 0x0002,
            "alt" => modifiers |= 0x0001,
            "shift" => modifiers |= 0x0004,
            "win" | "windows" | "meta" => modifiers |= 0x0008,
            key => {
                if vk.is_some() {
                    return err(format!("hotkey {text:?} names more than one key"));
                }
                let upper = key.to_ascii_uppercase();
                vk = Some(match upper.as_str() {
                    k if k.len() == 1 && k.chars().next().unwrap().is_ascii_alphanumeric() => {
                        k.chars().next().unwrap() as u32
                    }
                    "F1" => 0x70,
                    "F2" => 0x71,
                    "F3" => 0x72,
                    "F4" => 0x73,
                    "F5" => 0x74,
                    "F6" => 0x75,
                    "F7" => 0x76,
                    "F8" => 0x77,
                    "F9" => 0x78,
                    "F10" => 0x79,
                    "F11" => 0x7A,
                    "F12" => 0x7B,
                    "SPACE" => 0x20,
                    "TAB" => 0x09,
                    "HOME" => 0x24,
                    "END" => 0x23,
                    "INSERT" => 0x2D,
                    "DELETE" => 0x2E,
                    _ => return err(format!("unsupported hotkey key {part:?} in {text:?}")),
                });
            }
        }
    }
    match vk {
        Some(vk) => Ok((modifiers, vk)),
        None => err(format!("hotkey {text:?} has no key, only modifiers")),
    }
}

/// Register a system-wide hotkey (RegisterHotKey) on a dedicated
/// message thread; each press sends one `()` on the returned channel.
/// This is how the HUD interactive mode is toggled while a game has
/// focus (TM-10). Registration failure (another app owns the combo)
/// is returned with its Win32 cause — never silently ignored.
pub fn spawn_hotkey_listener(hotkey: &str) -> PResult<std::sync::mpsc::Receiver<()>> {
    let (modifiers, vk) = parse_hotkey(hotkey)?;
    #[cfg(windows)]
    {
        win::spawn_hotkey_listener(modifiers, vk)
    }
    #[cfg(not(windows))]
    {
        let _ = (modifiers, vk);
        requires_windows("global hotkey")
    }
}

// ---------------------------------------------------------------------------
// Tests — pure logic only; Windows calls are proven on the Windows runner /
// device, not faked here.
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guard_refuses_pid_0_and_4() {
        assert!(guard_process(0, "anything.exe").is_err());
        assert!(guard_process(4, "anything.exe").is_err());
    }

    #[test]
    fn guard_refuses_critical_names_case_insensitively() {
        for name in [
            "lsass.exe",
            "LSASS.EXE",
            "csrss.exe",
            "System",
            "svchost.exe",
        ] {
            assert!(guard_process(1234, name).is_err(), "{name} must be refused");
        }
    }

    #[test]
    fn guard_allows_ordinary_process() {
        assert!(guard_process(1234, "notepad.exe").is_ok());
        assert!(guard_process(1234, "game.exe").is_ok());
    }

    #[test]
    fn protected_services_refused() {
        for name in [
            "WinDefend",
            "windefend",
            "MpsSvc",
            "SecurityHealthService",
            "wuauserv",
            "RpcSs",
            "DcomLaunch",
            "LSM",
            "PlugPlay",
            "Power",
            "ProfSvc",
            "Schedule",
            "EventLog",
        ] {
            assert!(is_protected_service(name), "{name} must be protected");
            assert!(start_service(name).is_err());
            assert!(stop_service(name).is_err());
        }
    }

    #[test]
    fn ordinary_service_not_protected() {
        assert!(!is_protected_service("Spooler"));
        assert!(!is_protected_service("BITS"));
        assert!(!is_protected_service(""));
    }

    #[test]
    fn priority_conversion_round_trips() {
        for p in [
            PriorityClass::Idle,
            PriorityClass::BelowNormal,
            PriorityClass::Normal,
            PriorityClass::AboveNormal,
            PriorityClass::High,
            PriorityClass::Realtime,
        ] {
            let v = priority_to_windows_value(p);
            assert_eq!(windows_value_to_priority(v), Some(p));
        }
        // Known Win32 constants, pinned so a typo cannot slip through.
        assert_eq!(priority_to_windows_value(PriorityClass::Normal), 0x20);
        assert_eq!(priority_to_windows_value(PriorityClass::High), 0x80);
        assert_eq!(priority_to_windows_value(PriorityClass::Realtime), 0x100);
        assert_eq!(windows_value_to_priority(0), None);
        assert_eq!(windows_value_to_priority(0x1234), None);
    }

    #[test]
    fn error_descriptions_are_human() {
        assert!(describe_win32_error(5).contains("access denied"));
        assert!(describe_win32_error(5).contains('5'));
        assert!(describe_win32_error(9999).contains("9999"));
    }

    #[test]
    fn state_strings() {
        assert_eq!(service_state_str(4), "running");
        assert_eq!(service_state_str(1), "stopped");
        assert_eq!(service_start_type_str(2), "automatic");
        assert_eq!(service_start_type_str(4), "disabled");
        assert_eq!(session_state_str(0), "active");
        assert_eq!(session_state_str(4), "disconnected");
    }

    #[test]
    fn create_job_validates_limits_before_any_os_call() {
        assert!(create_job(None, None).is_err());
        assert!(create_job(Some(0), None).is_err());
        assert!(create_job(Some(101), None).is_err());
        assert!(create_job(None, Some(1024)).is_err());
    }

    #[test]
    fn set_affinity_refuses_zero_mask() {
        assert!(set_affinity(1234, "game.exe", 0).is_err());
    }

    #[test]
    fn startup_toggle_refuses_hklm_and_folder() {
        let hklm = StartupEntry {
            name: "X".into(),
            command: "x.exe".into(),
            source: "HKLM Run".into(),
            enabled: Some(true),
            state_detail: None,
            publisher: None,
        };
        assert!(set_startup_enabled(&hklm, false).is_err());
        let folder = StartupEntry {
            source: "Startup folder (user)".into(),
            ..hklm.clone()
        };
        assert!(set_startup_enabled(&folder, false).is_err());
    }

    #[test]
    fn approved_byte_state_known_and_unknown() {
        assert_eq!(approved_byte_state(0x02), Some(true));
        assert_eq!(approved_byte_state(0x06), Some(true));
        assert_eq!(approved_byte_state(0x03), Some(false));
        assert_eq!(approved_byte_state(0x07), Some(false));
        assert_eq!(approved_byte_state(0x00), None);
        assert_eq!(approved_byte_state(0xFF), None);
    }

    #[test]
    fn parse_hotkey_ctrl_shift_h() {
        let (mods, vk) = parse_hotkey("Ctrl+Shift+H").unwrap();
        assert_eq!(vk, 'H' as u32);
        assert_eq!(mods & 0x0002, 0x0002); // MOD_CONTROL
        assert_eq!(mods & 0x0004, 0x0004); // MOD_SHIFT
        assert_eq!(mods & 0x4000, 0x4000); // MOD_NOREPEAT
        assert!(parse_hotkey("Ctrl+Shift").is_err());
        assert!(parse_hotkey("Ctrl+Banana").is_err());
        assert!(parse_hotkey("Alt+F9").is_ok());
    }

    #[cfg(not(windows))]
    #[test]
    fn non_windows_os_calls_fail_explicitly() {
        // No fake success off Windows: explicit reason, every time.
        let e = terminate_process(1234, "game.exe").unwrap_err();
        assert!(e.0.contains("requires Windows"), "{}", e.0);
        assert!(list_services().is_err());
        assert!(list_user_sessions().is_err());
        assert!(matches!(list_gpus(), Availability::Unavailable(_)));
        assert!(matches!(
            verify_signature("C:\\x.exe"),
            Availability::Unavailable(_)
        ));
        assert_eq!(process_handles_threads(1234), (None, None));
        assert!(!is_elevated());
    }
}
