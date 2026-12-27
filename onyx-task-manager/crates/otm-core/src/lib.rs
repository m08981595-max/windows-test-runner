//! ONYX Task Manager — shared types and pure logic.
//! No platform calls, no fake data: every reading carries its source, and
//! anything unavailable is `Availability::Unavailable(reason)`, never a
//! made-up number.

pub mod diagnosis;
pub mod fps;
pub mod process_view;
pub mod ring;
pub mod rules;

use serde::{Deserialize, Serialize};

/// A measured value, or an explicit reason it could not be measured.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Availability<T> {
    Available(T),
    Unavailable(String),
}
impl<T> Availability<T> {
    pub fn as_ref(&self) -> Availability<&T> {
        match self {
            Availability::Available(v) => Availability::Available(v),
            Availability::Unavailable(r) => Availability::Unavailable(r.clone()),
        }
    }
    pub fn is_available(&self) -> bool {
        matches!(self, Availability::Available(_))
    }
}

/// One process as read from the OS. `None` = the OS/permissions did not
/// provide the field for this process (shown as "—" with the reason kept in
/// `notes`), never zero-filled.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ProcessInfo {
    pub pid: u32,
    pub parent_pid: Option<u32>,
    pub name: String,
    pub exe_path: Option<String>,
    pub user: Option<String>,
    pub status: String,
    pub cpu_percent: f32,
    pub cpu_time_secs: u64,
    pub memory_bytes: u64,
    pub virtual_memory_bytes: u64,
    pub disk_read_bytes: u64,
    pub disk_write_bytes: u64,
    pub disk_read_rate: u64,
    pub disk_write_rate: u64,
    pub start_time_unix: u64,
    pub run_time_secs: u64,
    pub threads: Option<u32>,
    pub handles: Option<u32>,
    pub gpu_percent: Availability<f32>,
    pub gpu_memory_bytes: Availability<u64>,
    pub network_rate: Availability<u64>,
    pub protected: bool,
    pub protection_reason: Option<String>,
}

/// System-wide snapshot. Rates are bytes/sec computed from counter deltas by
/// the metrics crate; `source` names where the numbers came from.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SystemSnapshot {
    pub taken_at_unix_ms: i64,
    pub source: String,
    pub cpu_total_percent: f32,
    pub cpu_per_core_percent: Vec<f32>,
    pub cpu_name: String,
    pub cpu_cores_physical: Option<usize>,
    pub cpu_threads_logical: usize,
    pub cpu_frequency_mhz: Availability<u64>,
    pub memory_total_bytes: u64,
    pub memory_used_bytes: u64,
    pub memory_available_bytes: u64,
    pub swap_total_bytes: u64,
    pub swap_used_bytes: u64,
    pub committed_bytes: Availability<u64>,
    pub disks: Vec<DiskInfo>,
    pub networks: Vec<NetworkInfo>,
    pub gpus: Availability<Vec<GpuInfo>>,
    pub sensors: Availability<Vec<SensorInfo>>,
    pub uptime_secs: u64,
    pub process_count: usize,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DiskInfo {
    pub name: String,
    pub mount: String,
    pub file_system: String,
    pub total_bytes: u64,
    pub available_bytes: u64,
    pub read_rate: Availability<u64>,
    pub write_rate: Availability<u64>,
    pub response_ms: Availability<f32>,
    pub removable: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct NetworkInfo {
    pub name: String,
    pub received_rate: u64,
    pub transmitted_rate: u64,
    pub received_total_session: u64,
    pub transmitted_total_session: u64,
    pub mac: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct GpuInfo {
    pub name: String,
    pub driver: Availability<String>,
    pub utilization_percent: Availability<f32>,
    pub dedicated_memory_bytes: Availability<u64>,
    pub dedicated_used_bytes: Availability<u64>,
    pub shared_memory_bytes: Availability<u64>,
    pub temperature_c: Availability<f32>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SensorInfo {
    pub label: String,
    pub temperature_c: Option<f32>,
}

/// Severity of a problem-log event.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Severity {
    Info,
    Warning,
    Critical,
}
impl Severity {
    pub fn as_str(&self) -> &'static str {
        match self {
            Severity::Info => "info",
            Severity::Warning => "warning",
            Severity::Critical => "critical",
        }
    }
}

/// One sample kept in the in-memory ring buffer (default: last 5 minutes).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MetricSample {
    pub at_unix_ms: i64,
    pub cpu_percent: f32,
    pub memory_used_percent: f32,
    pub disk_read_rate: u64,
    pub disk_write_rate: u64,
    pub network_down_rate: u64,
    pub network_up_rate: u64,
    pub gpu_percent: Option<f32>,
    /// Top processes at this instant (pid, name, cpu%, memory bytes).
    pub top: Vec<TopProcess>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TopProcess {
    pub pid: u32,
    pub name: String,
    pub cpu_percent: f32,
    pub memory_bytes: u64,
}

/// A problem-log event with its evidence window summary.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ProblemEvent {
    pub id: i64,
    pub at_unix_ms: i64,
    pub kind: String,
    pub severity: Severity,
    pub component: String,
    pub related_pid: Option<u32>,
    pub related_name: Option<String>,
    pub summary: String,
    pub evidence_json: String,
    pub source: String,
}

/// Thresholds that turn samples into problem events. User-configurable.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Thresholds {
    pub cpu_percent: f32,
    pub cpu_sustain_secs: u32,
    pub memory_percent: f32,
    pub disk_rate_bytes: u64,
    pub gpu_percent: f32,
}
impl Default for Thresholds {
    fn default() -> Self {
        Thresholds {
            cpu_percent: 90.0,
            cpu_sustain_secs: 30,
            memory_percent: 92.0,
            disk_rate_bytes: 200 * 1024 * 1024,
            gpu_percent: 95.0,
        }
    }
}

/// Process names that must never be terminated/suspended/limited by this
/// app, in addition to PID 0/4 and anything the OS marks protected.
/// Name alone is never the only check (see platform crate: session, path
/// under System32, and OS protection are checked too).
pub const CRITICAL_PROCESS_NAMES: &[&str] = &[
    "system",
    "registry",
    "smss.exe",
    "csrss.exe",
    "wininit.exe",
    "winlogon.exe",
    "services.exe",
    "lsass.exe",
    "svchost.exe",
    "dwm.exe",
    "fontdrvhost.exe",
    "sihost.exe",
    "spoolsv.exe",
    "searchindexer.exe",
    "memory compression",
    "secure system",
    "idle",
];

pub fn is_critical_pid(pid: u32) -> bool {
    pid == 0 || pid == 4
}

pub fn is_critical_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    CRITICAL_PROCESS_NAMES.contains(&lower.as_str())
}
