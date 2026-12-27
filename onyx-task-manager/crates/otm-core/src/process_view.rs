//! Search / filter / sort / tree for the process table. Pure functions so
//! the 500-process case is unit-testable.
use crate::ProcessInfo;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SortKey {
    Name,
    Pid,
    Cpu,
    Memory,
    DiskRate,
}

pub fn filter_processes<'a>(procs: &'a [ProcessInfo], query: &str) -> Vec<&'a ProcessInfo> {
    let q = query.trim().to_ascii_lowercase();
    if q.is_empty() {
        return procs.iter().collect();
    }
    procs
        .iter()
        .filter(|p| {
            p.name.to_ascii_lowercase().contains(&q)
                || p.pid.to_string() == q
                || p.exe_path
                    .as_deref()
                    .map(|x| x.to_ascii_lowercase().contains(&q))
                    .unwrap_or(false)
                || p.user
                    .as_deref()
                    .map(|x| x.to_ascii_lowercase().contains(&q))
                    .unwrap_or(false)
        })
        .collect()
}

pub fn sort_processes(procs: &mut [&ProcessInfo], key: SortKey, ascending: bool) {
    let cmp = |a: &&ProcessInfo, b: &&ProcessInfo| match key {
        SortKey::Name => a
            .name
            .to_ascii_lowercase()
            .cmp(&b.name.to_ascii_lowercase()),
        SortKey::Pid => a.pid.cmp(&b.pid),
        SortKey::Cpu => a
            .cpu_percent
            .partial_cmp(&b.cpu_percent)
            .unwrap_or(std::cmp::Ordering::Equal),
        SortKey::Memory => a.memory_bytes.cmp(&b.memory_bytes),
        SortKey::DiskRate => {
            (a.disk_read_rate + a.disk_write_rate).cmp(&(b.disk_read_rate + b.disk_write_rate))
        }
    };
    procs.sort_by(|a, b| if ascending { cmp(a, b) } else { cmp(b, a) });
}

/// (process, depth) rows in tree order; orphans and roots at depth 0.
/// Cycle-safe: a pid is emitted once.
pub fn tree_rows(procs: &[ProcessInfo]) -> Vec<(&ProcessInfo, usize)> {
    use std::collections::{HashMap, HashSet};
    let by_pid: HashMap<u32, &ProcessInfo> = procs.iter().map(|p| (p.pid, p)).collect();
    let mut children: HashMap<u32, Vec<&ProcessInfo>> = HashMap::new();
    let mut roots: Vec<&ProcessInfo> = Vec::new();
    for p in procs {
        match p.parent_pid {
            Some(parent) if parent != p.pid && by_pid.contains_key(&parent) => {
                children.entry(parent).or_default().push(p);
            }
            _ => roots.push(p),
        }
    }
    roots.sort_by_key(|p| p.pid);
    for v in children.values_mut() {
        v.sort_by_key(|p| p.pid);
    }
    let mut out = Vec::with_capacity(procs.len());
    let mut seen: HashSet<u32> = HashSet::new();
    fn walk<'a>(
        p: &'a ProcessInfo,
        depth: usize,
        children: &HashMap<u32, Vec<&'a ProcessInfo>>,
        seen: &mut HashSet<u32>,
        out: &mut Vec<(&'a ProcessInfo, usize)>,
    ) {
        if !seen.insert(p.pid) {
            return;
        }
        out.push((p, depth));
        if let Some(kids) = children.get(&p.pid) {
            for k in kids {
                walk(k, depth + 1, children, seen, out);
            }
        }
    }
    for r in roots {
        walk(r, 0, &children, &mut seen, &mut out);
    }
    // Anything left (parent cycle) is appended flat rather than dropped.
    for p in procs {
        if !seen.contains(&p.pid) {
            out.push((p, 0));
        }
    }
    out
}

/// Descendant pids of `pid` (excluding itself), for end-tree confirmation.
pub fn descendants(procs: &[ProcessInfo], pid: u32) -> Vec<u32> {
    let rows = tree_rows(procs);
    let mut out = Vec::new();
    let mut in_subtree = false;
    let mut root_depth = 0usize;
    for (p, depth) in rows {
        if p.pid == pid {
            in_subtree = true;
            root_depth = depth;
            continue;
        }
        if in_subtree {
            if depth > root_depth {
                out.push(p.pid);
            } else {
                break;
            }
        }
    }
    out
}

/// CSV export for the Details page. Values are quoted per RFC 4180.
pub fn to_csv(procs: &[&ProcessInfo]) -> String {
    fn q(s: &str) -> String {
        if s.contains([',', '"', '\n']) {
            format!("\"{}\"", s.replace('"', "\"\""))
        } else {
            s.to_string()
        }
    }
    let mut out = String::from(
        "name,pid,parent_pid,user,status,cpu_percent,memory_bytes,virtual_memory_bytes,\
         disk_read_rate,disk_write_rate,start_time_unix,run_time_secs,threads,handles,exe_path\n",
    );
    for p in procs {
        out.push_str(&format!(
            "{},{},{},{},{},{:.2},{},{},{},{},{},{},{},{},{}\n",
            q(&p.name),
            p.pid,
            p.parent_pid.map(|v| v.to_string()).unwrap_or_default(),
            q(p.user.as_deref().unwrap_or("")),
            q(&p.status),
            p.cpu_percent,
            p.memory_bytes,
            p.virtual_memory_bytes,
            p.disk_read_rate,
            p.disk_write_rate,
            p.start_time_unix,
            p.run_time_secs,
            p.threads.map(|v| v.to_string()).unwrap_or_default(),
            p.handles.map(|v| v.to_string()).unwrap_or_default(),
            q(p.exe_path.as_deref().unwrap_or(""))
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Availability;
    fn proc(pid: u32, parent: Option<u32>, name: &str, cpu: f32) -> ProcessInfo {
        ProcessInfo {
            pid,
            parent_pid: parent,
            name: name.into(),
            exe_path: None,
            user: None,
            status: "running".into(),
            cpu_percent: cpu,
            cpu_time_secs: 0,
            memory_bytes: pid as u64 * 1000,
            virtual_memory_bytes: 0,
            disk_read_bytes: 0,
            disk_write_bytes: 0,
            disk_read_rate: 0,
            disk_write_rate: 0,
            start_time_unix: 0,
            run_time_secs: 0,
            threads: None,
            handles: None,
            gpu_percent: Availability::Unavailable("test".into()),
            gpu_memory_bytes: Availability::Unavailable("test".into()),
            network_rate: Availability::Unavailable("test".into()),
            protected: false,
            protection_reason: None,
        }
    }
    #[test]
    fn filter_and_sort_500() {
        let procs: Vec<_> = (0..500)
            .map(|i| proc(i, None, &format!("app{}.exe", i), i as f32))
            .collect();
        let mut found = filter_processes(&procs, "app42");
        assert!(!found.is_empty());
        sort_processes(&mut found, SortKey::Cpu, false);
        assert!(found[0].cpu_percent >= found[found.len() - 1].cpu_percent);
    }
    #[test]
    fn tree_and_descendants() {
        let procs = vec![
            proc(1, None, "a", 0.0),
            proc(2, Some(1), "b", 0.0),
            proc(3, Some(2), "c", 0.0),
            proc(4, None, "d", 0.0),
        ];
        let rows = tree_rows(&procs);
        assert_eq!(rows.len(), 4);
        assert_eq!(descendants(&procs, 1), vec![2, 3]);
        assert!(descendants(&procs, 4).is_empty());
    }
    #[test]
    fn csv_quotes_commas() {
        let procs = vec![proc(1, None, "a,b.exe", 1.5)];
        let refs: Vec<_> = procs.iter().collect();
        let csv = to_csv(&refs);
        assert!(csv.contains("\"a,b.exe\""));
        assert_eq!(csv.lines().count(), 2);
    }
}
