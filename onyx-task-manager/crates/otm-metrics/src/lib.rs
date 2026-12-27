//! Real measurements via `sysinfo` (CPU, memory, processes, disks,
//! networks, temperature components where the OS exposes them).
//! GPU / per-process network / disk response time are NOT invented here:
//! they come from the Windows platform layer or stay Unavailable(reason).
use otm_core::*;
use std::collections::HashMap;
use std::time::{Instant, SystemTime, UNIX_EPOCH};
use sysinfo::{
    Components, Disks, Networks, Pid, ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind,
};

pub struct MetricsEngine {
    system: System,
    disks: Disks,
    networks: Networks,
    components: Components,
    last_refresh: Instant,
    session_net: HashMap<String, (u64, u64)>,
    prev_proc_disk: HashMap<u32, (u64, u64)>,
    own_pid: u32,
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

impl Default for MetricsEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl MetricsEngine {
    pub fn new() -> Self {
        let mut system = System::new_all();
        system.refresh_all();
        MetricsEngine {
            system,
            disks: Disks::new_with_refreshed_list(),
            networks: Networks::new_with_refreshed_list(),
            components: Components::new_with_refreshed_list(),
            last_refresh: Instant::now(),
            session_net: HashMap::new(),
            prev_proc_disk: HashMap::new(),
            own_pid: std::process::id(),
        }
    }

    /// Refresh everything and return (snapshot, processes). Callers run
    /// this on a worker thread, never on the UI thread. CPU percentages
    /// need two refreshes spaced in time; the first call after start may
    /// report 0 for CPU, which the UI labels as "warming up" via source.
    pub fn refresh(&mut self) -> (SystemSnapshot, Vec<ProcessInfo>) {
        let elapsed = self.last_refresh.elapsed().as_secs_f64().max(0.001);
        self.last_refresh = Instant::now();
        self.system.refresh_cpu_all();
        self.system.refresh_memory();
        self.system.refresh_processes_specifics(
            ProcessesToUpdate::All,
            true,
            ProcessRefreshKind::nothing()
                .with_cpu()
                .with_memory()
                .with_disk_usage()
                .with_exe(UpdateKind::OnlyIfNotSet)
                .with_user(UpdateKind::OnlyIfNotSet)
                .with_cmd(UpdateKind::Never),
        );
        self.disks.refresh(true);
        self.networks.refresh(true);
        self.components.refresh(true);

        let users = sysinfo::Users::new_with_refreshed_list();
        let user_name = |uid: Option<&sysinfo::Uid>| -> Option<String> {
            uid.and_then(|u| users.get_user_by_id(u))
                .map(|u| u.name().to_string())
        };

        let mut processes: Vec<ProcessInfo> = Vec::with_capacity(self.system.processes().len());
        let mut new_prev: HashMap<u32, (u64, u64)> = HashMap::new();
        for (pid, p) in self.system.processes() {
            let pid_u = pid.as_u32();
            let du = p.disk_usage();
            let (prev_r, prev_w) = self
                .prev_proc_disk
                .get(&pid_u)
                .copied()
                .unwrap_or((du.total_read_bytes, du.total_written_bytes));
            let read_rate = ((du.total_read_bytes.saturating_sub(prev_r)) as f64 / elapsed) as u64;
            let write_rate =
                ((du.total_written_bytes.saturating_sub(prev_w)) as f64 / elapsed) as u64;
            new_prev.insert(pid_u, (du.total_read_bytes, du.total_written_bytes));
            let name = p.name().to_string_lossy().to_string();
            let critical = is_critical_pid(pid_u) || is_critical_name(&name);
            processes.push(ProcessInfo {
                pid: pid_u,
                parent_pid: p.parent().map(|x| x.as_u32()),
                name: name.clone(),
                exe_path: p.exe().map(|x| x.to_string_lossy().to_string()),
                user: user_name(p.user_id()),
                status: format!("{:?}", p.status()),
                cpu_percent: p.cpu_usage(),
                cpu_time_secs: p.accumulated_cpu_time() / 1000,
                memory_bytes: p.memory(),
                virtual_memory_bytes: p.virtual_memory(),
                disk_read_bytes: du.total_read_bytes,
                disk_write_bytes: du.total_written_bytes,
                disk_read_rate: read_rate,
                disk_write_rate: write_rate,
                start_time_unix: p.start_time(),
                run_time_secs: p.run_time(),
                threads: None, // filled by platform layer on Windows when available
                handles: None,
                gpu_percent: Availability::Unavailable(
                    "GPU engine counters come from the Windows platform layer".into(),
                ),
                gpu_memory_bytes: Availability::Unavailable(
                    "GPU memory per process comes from the Windows platform layer".into(),
                ),
                network_rate: Availability::Unavailable(
                    "per-process network needs ETW with elevation; not collected".into(),
                ),
                protected: critical,
                protection_reason: if critical {
                    Some("critical system process; this app never ends/suspends/limits it".into())
                } else {
                    None
                },
            });
        }
        self.prev_proc_disk = new_prev;

        let disks: Vec<DiskInfo> = self
            .disks
            .iter()
            .map(|d| DiskInfo {
                name: d.name().to_string_lossy().to_string(),
                mount: d.mount_point().to_string_lossy().to_string(),
                file_system: d.file_system().to_string_lossy().to_string(),
                total_bytes: d.total_space(),
                available_bytes: d.available_space(),
                read_rate: Availability::Unavailable(
                    "physical disk throughput comes from Windows PDH counters".into(),
                ),
                write_rate: Availability::Unavailable(
                    "physical disk throughput comes from Windows PDH counters".into(),
                ),
                response_ms: Availability::Unavailable(
                    "disk response time comes from Windows PDH counters".into(),
                ),
                removable: d.is_removable(),
            })
            .collect();

        let mut networks: Vec<NetworkInfo> = Vec::new();
        for (name, data) in self.networks.iter() {
            let entry = self.session_net.entry(name.clone()).or_insert((0, 0));
            entry.0 += data.received();
            entry.1 += data.transmitted();
            networks.push(NetworkInfo {
                name: name.clone(),
                received_rate: (data.received() as f64 / elapsed) as u64,
                transmitted_rate: (data.transmitted() as f64 / elapsed) as u64,
                received_total_session: entry.0,
                transmitted_total_session: entry.1,
                mac: Some(data.mac_address().to_string()),
            });
        }
        networks.sort_by(|a, b| a.name.cmp(&b.name));

        let sensors: Vec<SensorInfo> = self
            .components
            .iter()
            .map(|c| SensorInfo {
                label: c.label().to_string(),
                temperature_c: c.temperature(),
            })
            .collect();
        let sensors = if sensors.iter().any(|s| s.temperature_c.is_some()) {
            Availability::Available(sensors)
        } else {
            Availability::Unavailable(
                "no temperature sensor exposed by this OS/driver; values are never estimated"
                    .into(),
            )
        };

        let cpus = self.system.cpus();
        let snapshot = SystemSnapshot {
            taken_at_unix_ms: now_ms(),
            source: "sysinfo".into(),
            cpu_total_percent: self.system.global_cpu_usage(),
            cpu_per_core_percent: cpus.iter().map(|c| c.cpu_usage()).collect(),
            cpu_name: cpus
                .first()
                .map(|c| c.brand().to_string())
                .unwrap_or_default(),
            cpu_cores_physical: System::physical_core_count(),
            cpu_threads_logical: cpus.len(),
            cpu_frequency_mhz: cpus
                .first()
                .map(|c| c.frequency())
                .filter(|f| *f > 0)
                .map(Availability::Available)
                .unwrap_or_else(|| Availability::Unavailable("frequency not reported".into())),
            memory_total_bytes: self.system.total_memory(),
            memory_used_bytes: self.system.used_memory(),
            memory_available_bytes: self.system.available_memory(),
            swap_total_bytes: self.system.total_swap(),
            swap_used_bytes: self.system.used_swap(),
            committed_bytes: Availability::Unavailable(
                "committed bytes come from Windows performance counters".into(),
            ),
            disks,
            networks,
            gpus: Availability::Unavailable("GPU adapters come from the Windows DXGI layer".into()),
            sensors,
            uptime_secs: System::uptime(),
            process_count: processes.len(),
        };
        (snapshot, processes)
    }

    /// This app's own CPU/RAM, for Settings/Diagnostics (honest self-cost).
    pub fn own_usage(&mut self) -> Option<(f32, u64)> {
        let pid = Pid::from_u32(self.own_pid);
        self.system.refresh_processes_specifics(
            ProcessesToUpdate::Some(&[pid]),
            true,
            ProcessRefreshKind::nothing().with_cpu().with_memory(),
        );
        self.system
            .process(pid)
            .map(|p| (p.cpu_usage(), p.memory()))
    }

    pub fn sample_from(snapshot: &SystemSnapshot, processes: &[ProcessInfo]) -> MetricSample {
        let mut sorted: Vec<&ProcessInfo> = processes.iter().collect();
        sorted.sort_by(|a, b| {
            b.cpu_percent
                .partial_cmp(&a.cpu_percent)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        let top = sorted
            .iter()
            .take(8)
            .map(|p| TopProcess {
                pid: p.pid,
                name: p.name.clone(),
                cpu_percent: p.cpu_percent,
                memory_bytes: p.memory_bytes,
            })
            .collect();
        MetricSample {
            at_unix_ms: snapshot.taken_at_unix_ms,
            cpu_percent: snapshot.cpu_total_percent,
            memory_used_percent: if snapshot.memory_total_bytes > 0 {
                snapshot.memory_used_bytes as f32 / snapshot.memory_total_bytes as f32 * 100.0
            } else {
                0.0
            },
            disk_read_rate: processes.iter().map(|p| p.disk_read_rate).sum(),
            disk_write_rate: processes.iter().map(|p| p.disk_write_rate).sum(),
            network_down_rate: snapshot.networks.iter().map(|n| n.received_rate).sum(),
            network_up_rate: snapshot.networks.iter().map(|n| n.transmitted_rate).sum(),
            gpu_percent: match &snapshot.gpus {
                Availability::Available(gs) => gs
                    .iter()
                    .filter_map(|g| match &g.utilization_percent {
                        Availability::Available(v) => Some(*v),
                        _ => None,
                    })
                    .reduce(f32::max),
                Availability::Unavailable(_) => None,
            },
            top,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn snapshot_is_real_and_sane() {
        let mut e = MetricsEngine::new();
        std::thread::sleep(std::time::Duration::from_millis(300));
        let (snap, procs) = e.refresh();
        assert!(snap.memory_total_bytes > 0);
        assert!(snap.cpu_threads_logical >= 1);
        assert!(!procs.is_empty(), "at least this test process exists");
        assert!(procs.iter().any(|p| p.pid == std::process::id()));
        // Unavailable fields carry reasons, not zeros dressed as data.
        assert!(matches!(snap.gpus, Availability::Unavailable(_)));
        let sample = MetricsEngine::sample_from(&snap, &procs);
        assert!(sample.memory_used_percent >= 0.0 && sample.memory_used_percent <= 100.0);
    }
}
