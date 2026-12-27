//! ONYX Task Manager — Slint desktop app (software renderer, explicit RTL
//! mirroring). Metrics are collected on a worker thread; the UI thread
//! only renders and dispatches actions. Every number comes from
//! otm-metrics / otm-platform, or is shown as unavailable with its reason.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod i18n;
mod pages;

use i18n::{fmt_bytes, fmt_rate, humanize_reason, ltr, strings, Lang};
use otm_core::diagnosis::{detect, diagnose};
use otm_core::process_view::{descendants, filter_processes, sort_processes, tree_rows, SortKey};
use otm_core::ring::RingBuffer;
use otm_core::rules::{AppliedChange, PriorityClass};
use otm_core::*;
use otm_hud::{FpsState, FpsTracker, HudConfig, PresentMonRunner};
use otm_metrics::MetricsEngine;
use otm_store::Store;
use slint::{ModelRc, Timer, TimerMode, VecModel};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

slint::include_modules!();

pub fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

#[derive(Clone)]
pub enum ConfirmKind {
    EndTask(u32, String),
    EndTree(u32, String),
    ServiceStart(String),
    ServiceStop(String),
    ClearHistory,
}

pub struct AppState {
    pub lang: Lang,
    pub store: Store,
    pub snapshot: Option<SystemSnapshot>,
    pub processes: Vec<ProcessInfo>,
    pub selected_pid: Option<u32>,
    pub search: String,
    pub tree_mode: bool,
    pub sort_key: SortKey,
    pub page: i32,
    pub page_selected: i32,
    pub page_input: String,
    pub page_input2: String,
    pub perf_tab: usize,
    pub status: String,
    pub ring: RingBuffer,
    pub cpu_history: Vec<f32>,
    pub thresholds: Thresholds,
    pub last_event_at: HashMap<String, i64>,
    pub pending_post: Vec<(i64, i64)>,
    pub prev_cpu_time: HashMap<u32, (String, u64)>,
    pub tick_count: u64,
    pub applied_rules: HashSet<(i64, u32)>,
    pub restore: Vec<(u32, String, String, String)>, // pid, name, field, before
    pub hud_config: HudConfig,
    pub hud_visible: bool,
    pub fps_tracker: FpsTracker,
    pub presentmon: Option<PresentMonRunner>,
    pub confirm: Option<ConfirmKind>,
    pub services_cache: Vec<otm_platform::ServiceInfo>,
    pub startup_cache: Vec<otm_platform::StartupEntry>,
    pub users_cache: Vec<otm_platform::UserSession>,
    pub gpu_cache: Availability<Vec<GpuInfo>>,
    pub export_preview: String,
    /// Collapsed process-group ids (-1 Apps, -2 Background, -3 System).
    pub collapsed_groups: HashSet<i32>,
}

impl AppState {
    pub fn t(&self) -> i18n::Strings {
        strings(self.lang)
    }
    pub fn ar(&self) -> bool {
        self.lang == Lang::Ar
    }
    pub fn log_action(
        &self,
        pid: u32,
        exe: &str,
        field: &str,
        before: &str,
        after: &str,
        requested: &str,
        applied: &str,
        reason: &str,
        result: &str,
    ) {
        let _ = self.store.log_action(&AppliedChange {
            at_unix_ms: now_ms(),
            pid,
            exe_name: exe.to_string(),
            field: field.to_string(),
            before: before.to_string(),
            after: after.to_string(),
            requested: requested.to_string(),
            applied: applied.to_string(),
            reason: reason.to_string(),
            result: result.to_string(),
        });
    }
}

/// Append one lifecycle line next to the database. The 2026-12-27
/// device trial lost the process after 9 minutes with no crash event
/// and no way to tell manual close from a silent exit — every start,
/// clean exit and panic now leaves a dated line here, and a session
/// marker in SQLite makes an unclean previous exit visible at the
/// next launch instead of a mystery.
pub fn lifecycle_log(event: &str) {
    let dir = db_path()
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."));
    let _ = std::fs::create_dir_all(&dir);
    let line = format!("{} pid={} {}\n", now_ms(), std::process::id(), event);
    use std::io::Write;
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join("otm-lifecycle.log"))
    {
        let _ = f.write_all(line.as_bytes());
    }
}

fn db_path() -> PathBuf {
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        return PathBuf::from(local).join("ONYXTaskManager").join("otm.db");
    }
    if let Ok(home) = std::env::var("HOME") {
        return PathBuf::from(home).join(".local/share/onyx-task-manager/otm.db");
    }
    PathBuf::from("otm.db")
}

/// Full process display name. Linux `comm` truncates to 15 chars
/// ("onyx-task-manag" — Rawy P0: clipped with no ellipsis), so prefer
/// the exe basename when it is longer; the details strip shows the
/// same full name plus the full path.
fn display_name(p: &ProcessInfo) -> String {
    if let Some(path) = &p.exe_path {
        let base = path.rsplit(['/', '\\']).next().unwrap_or(path);
        if base.len() > p.name.len() {
            return base.to_string();
        }
    }
    p.name.clone()
}

fn row(a: &str, b: &str, c: &str, d: &str, e: &str, f: &str, id: i32) -> Row {
    Row {
        a: a.into(),
        b: b.into(),
        c: c.into(),
        d: d.into(),
        e: e.into(),
        f: f.into(),
        id,
        warn: false,
        selected: false,
    }
}

/// Headless `--self-test`: one real metrics collection (no GUI, no DB),
/// printed as JSON with sources and explicit unavailable reasons.
/// Exit 0 only when the core readings are sane; non-zero on real failure.
/// Used by CI on the Windows runner to prove the built exe actually runs
/// and measures, not merely links.
fn run_self_test() -> i32 {
    // Release builds use the Windows GUI subsystem, so there is no console
    // by default: attach to the parent's (terminal / CI) before printing.
    #[cfg(windows)]
    unsafe {
        extern "system" {
            fn AttachConsole(dw_process_id: u32) -> i32;
        }
        // ATTACH_PARENT_PROCESS; failure is fine when stdout is redirected
        // to a file/pipe, which needs no console.
        let _ = AttachConsole(0xFFFF_FFFF);
    }
    let mut failures: Vec<String> = Vec::new();
    let mut engine = MetricsEngine::new();
    // CPU % and rates are deltas: give sysinfo a real interval to measure.
    std::thread::sleep(Duration::from_millis(400));
    let (snap, procs) = engine.refresh();
    if snap.memory_total_bytes == 0 {
        failures.push("memory_total_bytes is 0".into());
    }
    if snap.cpu_threads_logical == 0 {
        failures.push("cpu_threads_logical is 0".into());
    }
    if procs.is_empty() {
        failures.push("no processes collected".into());
    }
    if !procs.iter().any(|p| p.pid == std::process::id()) {
        failures.push("own process not found in process list".into());
    }
    let mut top: Vec<&ProcessInfo> = procs.iter().collect();
    top.sort_by(|a, b| {
        b.cpu_percent
            .partial_cmp(&a.cpu_percent)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let services = match otm_platform::list_services() {
        Ok(list) => serde_json::json!({
            "available": true,
            "source": "Windows Service Control Manager (otm-platform)",
            "count": list.len(),
            "running": list.iter().filter(|s| s.state == "running").count(),
        }),
        Err(e) => serde_json::json!({ "available": false, "reason": e.0 }),
    };
    let users = match otm_platform::list_user_sessions() {
        Ok(list) => serde_json::json!({
            "available": true,
            "source": "Windows WTS (otm-platform)",
            "count": list.len(),
        }),
        Err(e) => serde_json::json!({ "available": false, "reason": e.0 }),
    };
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."));
    let presentmon = match otm_hud::locate_presentmon(&exe_dir) {
        Some(path) => serde_json::json!({ "found": true, "path": path.display().to_string() }),
        None => serde_json::json!({
            "found": false,
            "reason": otm_hud::PRESENTMON_MISSING_ERROR,
        }),
    };
    let passed = failures.is_empty();
    let report = serde_json::json!({
        "self_test": if passed { "pass" } else { "fail" },
        "failures": failures,
        "taken_at_unix_ms": snap.taken_at_unix_ms,
        "source": snap.source,
        "elevated": otm_platform::is_elevated(),
        "cpu": {
            "name": snap.cpu_name,
            "total_percent": snap.cpu_total_percent,
            "per_core_percent": snap.cpu_per_core_percent,
            "cores_physical": snap.cpu_cores_physical,
            "threads_logical": snap.cpu_threads_logical,
            "frequency_mhz": snap.cpu_frequency_mhz,
        },
        "memory": {
            "total_bytes": snap.memory_total_bytes,
            "used_bytes": snap.memory_used_bytes,
            "available_bytes": snap.memory_available_bytes,
            "swap_total_bytes": snap.swap_total_bytes,
            "swap_used_bytes": snap.swap_used_bytes,
            "committed_bytes": snap.committed_bytes,
        },
        "processes": {
            "count": procs.len(),
            "own_pid": std::process::id(),
            "top_by_cpu": top.iter().take(5).map(|p| serde_json::json!({
                "pid": p.pid, "name": p.name,
                "cpu_percent": p.cpu_percent, "memory_bytes": p.memory_bytes,
            })).collect::<Vec<_>>(),
        },
        "disks": snap.disks,
        "networks": snap.networks,
        // Two samples 1.1 s apart: PDH GPU Engine is a rate counter,
        // the first call only warms it up; the second is the reading
        // (or its exact unavailable reason) this report stands on.
        "gpus": {
            let _warm = otm_platform::list_gpus();
            std::thread::sleep(Duration::from_millis(1100));
            otm_platform::list_gpus()
        },
        "sensors": snap.sensors,
        "services": services,
        "user_sessions": users,
        "presentmon": presentmon,
        "hud_hotkey": match otm_platform::spawn_hotkey_listener("Ctrl+Shift+H") {
            Ok(_rx) => serde_json::json!({
                "registered": true,
                "hotkey": "Ctrl+Shift+H",
                "source": "RegisterHotKey (otm-platform)",
            }),
            Err(e) => serde_json::json!({
                "registered": false,
                "hotkey": "Ctrl+Shift+H",
                "reason": e.0,
            }),
        },
        "uptime_secs": snap.uptime_secs,
    });
    println!(
        "{}",
        serde_json::to_string_pretty(&report).unwrap_or_else(|_| "{}".into())
    );
    if passed {
        0
    } else {
        eprintln!("self-test FAILED (see failures in JSON above)");
        1
    }
}

fn main() {
    if std::env::args().any(|a| a == "--self-test") {
        std::process::exit(run_self_test());
    }
    // Panic hook first: a panic anywhere (including ui.run().expect)
    // records its message/location before unwinding.
    {
        let prev = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            lifecycle_log(&format!("panic: {info}"));
            prev(info);
        }));
    }
    let store = Store::open(&db_path()).expect("open local database");
    // Previous session marker: present = last run never reached the
    // clean-exit path (killed, crashed, or power loss). Say so in the
    // action log instead of leaving the disappearance unexplained.
    if let Ok(Some(prev)) = store.get_setting("session_running") {
        if !prev.is_empty() {
            lifecycle_log(&format!("previous session unclean exit: {prev}"));
            let _ = store.log_action(&AppliedChange {
                at_unix_ms: now_ms(),
                pid: 0,
                exe_name: "onyx-task-manager".into(),
                field: "lifecycle".into(),
                before: prev,
                after: "unclean exit (killed/crashed/power)".into(),
                requested: String::new(),
                applied: String::new(),
                reason: "session marker survived previous run".into(),
                result: "detected at startup".into(),
            });
        }
    }
    let _ = store.set_setting(
        "session_running",
        &format!("pid={} started_ms={}", std::process::id(), now_ms()),
    );
    lifecycle_log("start");
    let lang = match store.get_setting("language").ok().flatten().as_deref() {
        Some("en") => Lang::En,
        _ => Lang::Ar,
    };
    let refresh_ms: u64 = store
        .get_setting("refresh_ms")
        .ok()
        .flatten()
        .and_then(|v| v.parse().ok())
        .unwrap_or(1000);
    let first_run = store.get_setting("first_run_done").ok().flatten().is_none();
    let hud_config: HudConfig = store
        .get_setting("hud_config")
        .ok()
        .flatten()
        .and_then(|v| serde_json::from_str(&v).ok())
        .unwrap_or_default();

    let state = Rc::new(RefCell::new(AppState {
        lang,
        store,
        snapshot: None,
        processes: Vec::new(),
        selected_pid: None,
        search: String::new(),
        tree_mode: false,
        sort_key: SortKey::Cpu,
        page: 0,
        page_selected: -1,
        page_input: String::new(),
        page_input2: String::new(),
        perf_tab: 0,
        status: String::new(),
        ring: RingBuffer::five_minutes(),
        cpu_history: Vec::new(),
        thresholds: Thresholds::default(),
        last_event_at: HashMap::new(),
        pending_post: Vec::new(),
        prev_cpu_time: HashMap::new(),
        tick_count: 0,
        applied_rules: HashSet::new(),
        restore: Vec::new(),
        hud_config,
        hud_visible: false,
        fps_tracker: FpsTracker::new(None),
        presentmon: None,
        confirm: None,
        services_cache: Vec::new(),
        startup_cache: Vec::new(),
        users_cache: Vec::new(),
        gpu_cache: Availability::Unavailable("not sampled yet".into()),
        export_preview: String::new(),
        collapsed_groups: HashSet::new(),
    }));

    let ui = AppWindow::new().expect("create window");
    let hud = HudWindow::new().expect("create HUD window");
    hud.window()
        .set_position(slint::PhysicalPosition::new(60, 60));

    // Metrics worker thread — UI never blocks on collection.
    let interval = Arc::new(AtomicU64::new(refresh_ms.max(250)));
    let (tx, rx): (_, Receiver<(SystemSnapshot, Vec<ProcessInfo>)>) = channel();
    {
        let interval = interval.clone();
        std::thread::spawn(move || {
            let mut engine = MetricsEngine::new();
            loop {
                let (snap, procs) = engine.refresh();
                if tx.send((snap, procs)).is_err() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(interval.load(Ordering::Relaxed)));
            }
        });
    }

    apply_language(&ui, &state.borrow());
    // Screenshot/testing hooks (also useful for support): OTM_PAGE=0..10, OTM_LANG=ar|en
    if let Ok(p) = std::env::var("OTM_PAGE") {
        if let Ok(page) = p.parse::<i32>() {
            state.borrow_mut().page = page.clamp(0, 10);
            ui.set_page(state.borrow().page);
        }
    }
    if let Ok(l) = std::env::var("OTM_LANG") {
        state.borrow_mut().lang = if l == "en" { Lang::En } else { Lang::Ar };
        apply_language(&ui, &state.borrow());
    }
    if first_run {
        ui.set_first_run_hint(state.borrow().t().first_run.into());
    }

    // ---- callbacks
    {
        let (s, u) = (state.clone(), ui.as_weak());
        ui.on_nav_picked(move |page| {
            let mut st = s.borrow_mut();
            st.page = page;
            st.page_selected = -1;
            if let Some(ui) = u.upgrade() {
                ui.set_page(page);
                pages::refresh_page(&ui, &mut st);
            }
        });
    }
    {
        let (s, u) = (state.clone(), ui.as_weak());
        ui.on_dismiss_hint(move || {
            let st = s.borrow();
            let _ = st.store.set_setting("first_run_done", "1");
            if let Some(ui) = u.upgrade() {
                ui.set_first_run_hint("".into());
            }
        });
    }
    {
        let (s, u) = (state.clone(), ui.as_weak());
        ui.on_proc_search_changed(move |q| {
            s.borrow_mut().search = q.to_string();
            if let Some(ui) = u.upgrade() {
                refresh_processes(&ui, &s.borrow());
            }
        });
    }
    {
        let (s, u) = (state.clone(), ui.as_weak());
        ui.on_tree_toggled(move |on| {
            s.borrow_mut().tree_mode = on;
            if let Some(ui) = u.upgrade() {
                refresh_processes(&ui, &s.borrow());
            }
        });
    }
    {
        let (s, u) = (state.clone(), ui.as_weak());
        ui.on_proc_sort(move |k| {
            s.borrow_mut().sort_key = match k {
                0 => SortKey::Name,
                3 => SortKey::Memory,
                4 => SortKey::DiskRate,
                _ => SortKey::Cpu,
            };
            if let Some(ui) = u.upgrade() {
                refresh_processes(&ui, &s.borrow());
            }
        });
    }
    {
        let (s, u) = (state.clone(), ui.as_weak());
        ui.on_proc_picked(move |id| {
            let mut st = s.borrow_mut();
            if id < 0 {
                // Group header row: fold/unfold, never a PID.
                if !st.collapsed_groups.remove(&id) {
                    st.collapsed_groups.insert(id);
                }
                if let Some(ui) = u.upgrade() {
                    refresh_processes(&ui, &st);
                }
                return;
            }
            st.selected_pid = Some(id as u32);
            if st.page == 0 {
                st.page = 1;
            }
            if let Some(ui) = u.upgrade() {
                ui.set_page(st.page);
                refresh_processes(&ui, &st);
                pages::refresh_details_if_open(&ui, &st);
            }
        });
    }
    {
        let (s, u) = (state.clone(), ui.as_weak());
        ui.on_proc_action(move |action| {
            if let Some(ui) = u.upgrade() {
                pages::proc_action(&ui, &mut s.borrow_mut(), action.as_str());
            }
        });
    }
    {
        let (s, u) = (state.clone(), ui.as_weak());
        ui.on_page_picked(move |id| {
            let mut st = s.borrow_mut();
            st.page_selected = id;
            if let Some(ui) = u.upgrade() {
                pages::refresh_page(&ui, &mut st);
            }
        });
    }
    {
        let s = state.clone();
        ui.on_page_input_changed(move |a, b| {
            let mut st = s.borrow_mut();
            st.page_input = a.to_string();
            st.page_input2 = b.to_string();
        });
    }
    {
        let (s, u, h) = (state.clone(), ui.as_weak(), hud.as_weak());
        ui.on_page_action(move |idx| {
            if let Some(ui) = u.upgrade() {
                pages::page_action(&ui, h.upgrade().as_ref(), &mut s.borrow_mut(), idx);
            }
        });
    }
    {
        let (s, u, h, iv) = (state.clone(), ui.as_weak(), hud.as_weak(), interval.clone());
        ui.on_settings_action(move |action| {
            if let Some(ui) = u.upgrade() {
                pages::settings_action(
                    &ui,
                    h.upgrade().as_ref(),
                    &mut s.borrow_mut(),
                    action.as_str(),
                    &iv,
                );
            }
        });
    }
    {
        let (s, u) = (state.clone(), ui.as_weak());
        ui.on_confirm_yes(move || {
            if let Some(ui) = u.upgrade() {
                ui.set_confirm_visible(false);
                pages::confirm_yes(&ui, &mut s.borrow_mut());
            }
        });
    }
    {
        let (s, u) = (state.clone(), ui.as_weak());
        ui.on_confirm_no(move || {
            s.borrow_mut().confirm = None;
            if let Some(ui) = u.upgrade() {
                ui.set_confirm_visible(false);
            }
        });
    }

    // Global HUD hotkey (RegisterHotKey on Windows): toggles play /
    // interactive mode in game. Failure is surfaced in the status
    // line, never silent; off Windows it reports requires-Windows.
    let hotkey_rx = {
        let hotkey = state.borrow().hud_config.toggle_hotkey.clone();
        match otm_platform::spawn_hotkey_listener(&hotkey) {
            Ok(rx) => Some(rx),
            Err(e) => {
                let mut st = state.borrow_mut();
                // Human line first; the raw Win32 cause only where it
                // can actually happen (Windows combo already owned).
                #[cfg(windows)]
                {
                    st.status = if st.ar() {
                        format!("اختصار HUD ({hotkey}) غير مفعّل: {}", e.0)
                    } else {
                        format!("HUD hotkey ({hotkey}) not active: {}", e.0)
                    };
                }
                #[cfg(not(windows))]
                {
                    let _ = &e;
                    st.status = if st.ar() {
                        format!("اختصار HUD ({hotkey}) يعمل على Windows.")
                    } else {
                        format!("HUD hotkey ({hotkey}) works on Windows.")
                    };
                }
                None
            }
        }
    };

    // ---- 500 ms UI tick: drain latest snapshot, update visible page.
    let timer = Timer::default();
    {
        let (s, u, h) = (state.clone(), ui.as_weak(), hud.as_weak());
        timer.start(TimerMode::Repeated, Duration::from_millis(500), move || {
            let mut latest = None;
            while let Ok(item) = rx.try_recv() {
                latest = Some(item);
            }
            let Some(ui) = u.upgrade() else { return };
            let mut st = s.borrow_mut();
            if let Some(rx) = &hotkey_rx {
                let mut pressed = false;
                while rx.try_recv().is_ok() {
                    pressed = true;
                }
                if pressed {
                    let hud_ref = h.upgrade();
                    pages::hud_hotkey_toggle(hud_ref.as_ref(), &mut st);
                }
            }
            if let Some((snap, procs)) = latest {
                on_snapshot(&mut st, snap, procs);
            }
            // PresentMon frames
            if let Some(runner) = st.presentmon.as_mut() {
                let mut events = Vec::new();
                while let Ok(ev) = runner.events.try_recv() {
                    events.push(ev);
                }
                for ev in &events {
                    st.fps_tracker.ingest_event(ev);
                }
            }
            refresh_visible(&ui, &mut st);
            if st.hud_visible {
                if let Some(hud) = h.upgrade() {
                    refresh_hud(&hud, &st);
                }
            }
        });
    }

    let run_result = ui.run();
    // Clean-exit path: record why we are leaving and clear the
    // session marker so the next launch does not report this run
    // as an unclean exit.
    match &run_result {
        Ok(()) => lifecycle_log("exit: window closed (clean)"),
        Err(e) => lifecycle_log(&format!("exit: UI run error: {e}")),
    }
    // Persist HUD config on exit.
    let st = state.borrow();
    let _ = st.store.set_setting("session_running", "");
    drop(st);
    run_result.expect("run UI");
    let st = state.borrow();
    if let Ok(json) = serde_json::to_string(&st.hud_config) {
        let _ = st.store.set_setting("hud_config", &json);
    }
}

pub fn apply_language(ui: &AppWindow, st: &AppState) {
    let t = st.t();
    ui.set_rtl(st.ar());
    let nav: Vec<NavItem> = t
        .nav
        .iter()
        .enumerate()
        .map(|(i, label)| NavItem {
            label: (*label).into(),
            page: i as i32,
        })
        .collect();
    ui.set_nav(ModelRc::from(Rc::new(VecModel::from(nav))));
    ui.set_lbl_overview(t.overview_sub.into());
    ui.set_lbl_cpu(t.cpu.into());
    ui.set_lbl_ram(t.ram.into());
    ui.set_lbl_gpu(t.gpu.into());
    ui.set_lbl_network(t.network.into());
    ui.set_lbl_top(t.top_processes.into());
    ui.set_lbl_alerts(t.alerts.into());
    ui.set_lbl_search(t.search_hint.into());
    ui.set_lbl_end_task(t.end_task.into());
    ui.set_lbl_end_tree(t.end_tree.into());
    ui.set_lbl_priority(t.priority.into());
    ui.set_lbl_affinity(t.affinity.into());
    ui.set_lbl_suspend(t.suspend.into());
    ui.set_lbl_resume(t.resume.into());
    ui.set_lbl_open_location(t.open_location.into());
    ui.set_lbl_properties(t.properties.into());
    ui.set_lbl_copy_pid(t.copy_pid.into());
    ui.set_lbl_copy_path(t.copy_path.into());
    ui.set_lbl_search_web(t.search_web.into());
    ui.set_lbl_launch(t.launch.into());
    ui.set_lbl_tree(t.tree.into());
    ui.set_lbl_confirm(t.confirm.into());
    ui.set_lbl_cancel(t.cancel.into());
}

fn on_snapshot(st: &mut AppState, mut snap: SystemSnapshot, procs: Vec<ProcessInfo>) {
    st.tick_count += 1;
    // GPU adapters from the platform layer (DXGI on Windows), cached.
    if st.tick_count % 5 == 1 {
        st.gpu_cache = otm_platform::list_gpus();
    }
    snap.gpus = st.gpu_cache.clone();
    let sample = MetricsEngine::sample_from(&snap, &procs);
    st.cpu_history.push(snap.cpu_total_percent);
    if st.cpu_history.len() > 60 {
        st.cpu_history.remove(0);
    }
    st.ring.push(sample);

    // Problem detection with 5-minute cooldown per kind.
    let recent: Vec<MetricSample> = st.ring.iter().cloned().collect();
    if let Some(kind) = detect(&recent, &st.thresholds) {
        let key = kind.as_str().to_string();
        let last = st.last_event_at.get(&key).copied().unwrap_or(0);
        if now_ms() - last > 5 * 60 * 1000 {
            st.last_event_at.insert(key.clone(), now_ms());
            let split = recent.len().saturating_sub(30);
            let diag = diagnose(&kind, &recent[..split], &recent[split..]);
            let top = diag.likely_contributors.first();
            let event = ProblemEvent {
                id: 0,
                at_unix_ms: now_ms(),
                kind: key.clone(),
                severity: diag.severity,
                component: diag.abnormal_metric.clone(),
                related_pid: top.map(|c| c.pid),
                related_name: top.map(|c| c.name.clone()),
                summary: format!(
                    "{} — confidence {:.0}% (correlation, not proven cause)",
                    diag.abnormal_metric,
                    diag.confidence * 100.0
                ),
                evidence_json: serde_json::to_string(&diag).unwrap_or_default(),
                source: snap.source.clone(),
            };
            if let Ok(id) = st.store.insert_event(&event) {
                let window = serde_json::json!({
                    "pre_and_during": recent.iter().rev().take(300).collect::<Vec<_>>(),
                });
                let _ = st.store.insert_sample_summary(id, &window.to_string());
                st.pending_post.push((id, now_ms() + 2 * 60 * 1000));
            }
        }
    }
    // Post-event windows (2 minutes after).
    let due: Vec<i64> = st
        .pending_post
        .iter()
        .filter(|(_, at)| now_ms() >= *at)
        .map(|(id, _)| *id)
        .collect();
    if !due.is_empty() {
        st.pending_post.retain(|(_, at)| now_ms() < *at);
        let post: Vec<MetricSample> = st.ring.iter().cloned().collect();
        for id in due {
            let _ = st
                .store
                .insert_sample_summary(id, &serde_json::json!({ "post": post }).to_string());
        }
    }

    // App history: CPU-time deltas per executable (network per app is not
    // collected — shown as unavailable in the UI, never invented).
    if st.tick_count % 10 == 0 {
        let mut new_prev = HashMap::new();
        for p in &procs {
            if let Some((_, prev)) = st.prev_cpu_time.get(&p.pid) {
                let delta = p.cpu_time_secs.saturating_sub(*prev);
                if delta > 0 {
                    let _ = st
                        .store
                        .record_app_usage(&p.name, delta, 0, now_ms() / 1000);
                }
            }
            new_prev.insert(p.pid, (p.name.clone(), p.cpu_time_secs));
        }
        st.prev_cpu_time = new_prev;
        let _ = st.store.enforce_retention(2000, 30);
    }

    pages::apply_rules_and_profiles(st, &procs);
    st.snapshot = Some(snap);
    st.processes = procs;
}

fn refresh_visible(ui: &AppWindow, st: &mut AppState) {
    ui.set_status_line(st.status.clone().into());
    match st.page {
        0 => refresh_overview(ui, st),
        1 => {
            refresh_processes(ui, st);
            // Details stays live every tick while it is open.
            pages::refresh_details_if_open(ui, st);
        }
        _ => pages::refresh_page(ui, st),
    }
}

/// 60-second window commands (100x40 viewbox), newest point pinned to
/// the right edge so a short history occupies only its real share of
/// the axis instead of stretching to look like a full minute.
/// Honest 0-100 series for the axis chart: 100% at the top gridline,
/// 0% on the bottom gridline, no relative rescaling.
fn axis_commands(history: &[f32]) -> String {
    if history.len() < 2 {
        return String::new();
    }
    let n = history.len().min(60);
    let values = &history[history.len() - n..];
    let mut out = String::new();
    for (i, v) in values.iter().enumerate() {
        let x = 100.0 - (n - 1 - i) as f32 * (100.0 / 59.0);
        let y = 39.0 - v.clamp(0.0, 100.0) * 0.37;
        out.push_str(&format!(
            "{} {:.1} {:.1} ",
            if i == 0 { "M" } else { "L" },
            x,
            y
        ));
    }
    // Open polyline (fill auto-closes); no rectangle border on flat data.
    out
}

fn spark_commands(history: &[f32]) -> String {
    if history.len() < 2 {
        return String::new();
    }
    let n = history.len().min(60);
    let values = &history[history.len() - n..];
    let mut out = String::new();
    for (i, v) in values.iter().enumerate() {
        let x = 100.0 - (n - 1 - i) as f32 * (100.0 / 59.0);
        // Padded plot area (y 6..34 of 40): line and fill stay clear
        // of the strip edges instead of gluing to the bottom.
        let y = 34.0 - v.clamp(0.0, 100.0) * 0.28;
        out.push_str(&format!(
            "{} {:.1} {:.1} ",
            if i == 0 { "M" } else { "L" },
            x,
            y
        ));
    }
    // Open polyline (fill auto-closes); no rectangle border on flat data.
    out
}

/// Short display name for a CPU brand string: first three words
/// ("AMD EPYC", "Intel Core i7-3720QM") so the KPI card never elides.
fn short_cpu_name(name: &str) -> String {
    let words: Vec<&str> = name.split_whitespace().take(3).collect();
    if words.is_empty() {
        "CPU".to_string()
    } else {
        words.join(" ")
    }
}

fn refresh_overview(ui: &AppWindow, st: &AppState) {
    let t = st.t();
    ui.set_page_title(t.nav[0].into());
    let Some(snap) = &st.snapshot else {
        ui.set_ov_cpu_value("…".into());
        return;
    };
    ui.set_ov_cpu_value(format!("{:.0}%", snap.cpu_total_percent).into());
    ui.set_ov_cpu_detail(
        format!(
            "{}\n{} {} • {} {} • {}",
            ltr(&short_cpu_name(&snap.cpu_name)),
            snap.cpu_cores_physical
                .map(|c| c.to_string())
                .unwrap_or_else(|| "?".into()),
            if st.ar() { "نواة" } else { "cores" },
            snap.cpu_threads_logical,
            if st.ar() { "خيط" } else { "threads" },
            ltr(&snap.source)
        )
        .into(),
    );
    let ram_pct = if snap.memory_total_bytes > 0 {
        snap.memory_used_bytes as f64 / snap.memory_total_bytes as f64 * 100.0
    } else {
        0.0
    };
    ui.set_ov_ram_value(format!("{:.0}%", ram_pct).into());
    ui.set_ov_ram_detail(
        format!(
            "{} / {}\n{} {}",
            fmt_bytes(snap.memory_used_bytes),
            fmt_bytes(snap.memory_total_bytes),
            if st.ar() { "متاح" } else { "available" },
            fmt_bytes(snap.memory_available_bytes)
        )
        .into(),
    );
    match &snap.gpus {
        Availability::Available(gs) if !gs.is_empty() => {
            let g = &gs[0];
            ui.set_ov_gpu_value(
                match &g.utilization_percent {
                    Availability::Available(v) => format!("{:.0}%", v),
                    Availability::Unavailable(_) => t.unavailable.into(),
                }
                .into(),
            );
            ui.set_ov_gpu_detail(
                format!(
                    "{}\nVRAM {}",
                    ltr(&g.name),
                    match &g.dedicated_memory_bytes {
                        Availability::Available(v) => fmt_bytes(*v),
                        Availability::Unavailable(_) => t.unavailable.to_string(),
                    }
                )
                .into(),
            );
        }
        Availability::Available(_) => {
            ui.set_ov_gpu_value(t.unavailable.into());
            ui.set_ov_gpu_detail(
                if st.ar() {
                    "لا بطاقة مكتشفة\nعلى هذا الجهاز"
                } else {
                    "No adapter found\non this device"
                }
                .into(),
            );
        }
        Availability::Unavailable(reason) => {
            ui.set_ov_gpu_value(t.unavailable.into());
            let lower = reason.to_ascii_lowercase();
            let short = if lower.contains("windows") {
                if st.ar() {
                    "متاح على Windows فقط\nلا قراءة على هذا النظام".to_string()
                } else {
                    "Windows only\nno reading on this OS".to_string()
                }
            } else {
                humanize_reason(st.lang, reason).0
            };
            ui.set_ov_gpu_detail(short.into());
        }
    }
    let down: u64 = snap.networks.iter().map(|n| n.received_rate).sum();
    let up: u64 = snap.networks.iter().map(|n| n.transmitted_rate).sum();
    ui.set_ov_net_value(format!("↓{}", fmt_rate(down).replace(" ", "")).into());
    ui.set_ov_net_detail(
        format!(
            "↑ {}\n{} {}",
            fmt_rate(up),
            snap.networks.len(),
            if st.ar() { "واجهة" } else { "interfaces" }
        )
        .into(),
    );
    // Disk KPI: the system volume's used/total as the value, the rest
    // as a short second line — never one long elided string.
    let primary_disk = snap
        .disks
        .iter()
        .find(|d| d.mount == "/" || d.mount.eq_ignore_ascii_case("C:\\"))
        .or_else(|| snap.disks.iter().max_by_key(|d| d.total_bytes));
    match primary_disk {
        Some(d) => {
            ui.set_ov_disk_value(
                format!(
                    "{} / {}",
                    fmt_bytes(d.total_bytes.saturating_sub(d.available_bytes)),
                    fmt_bytes(d.total_bytes)
                )
                .into(),
            );
            let others = snap.disks.len().saturating_sub(1);
            ui.set_ov_disk_detail(
                if others > 0 {
                    format!(
                        "{} • +{} {}",
                        ltr(&d.mount),
                        others,
                        if st.ar() {
                            "أقسام أخرى"
                        } else {
                            "more volumes"
                        }
                    )
                } else {
                    format!("{} • {}", ltr(&d.mount), ltr(&d.file_system))
                }
                .into(),
            );
        }
        None => {
            ui.set_ov_disk_value(t.unavailable.into());
            ui.set_ov_disk_detail(
                if st.ar() {
                    "لا أقراص مكتشفة"
                } else {
                    "No disks found"
                }
                .into(),
            );
        }
    }
    ui.set_ov_fps_detail(pages::fps_line(st).into());
    // CPU + RAM history from the same ring samples so the two lines
    // share one honest time axis; stats name the real window length.
    let samples: Vec<_> = st.ring.iter().collect();
    let last60: Vec<_> = samples.iter().rev().take(60).rev().collect();
    let cpu_series: Vec<f32> = last60.iter().map(|s| s.cpu_percent).collect();
    let ram_series: Vec<f32> = last60.iter().map(|s| s.memory_used_percent).collect();
    let scaled_pct = |vals: &[f32]| -> String {
        // Relative mini-chart: scale to the window peak with a 10%
        // floor, baseline lifted so the shape reads at a glance.
        let peak = vals.iter().cloned().fold(10.0f32, f32::max);
        spark_commands(
            &vals
                .iter()
                .map(|v| 18.0 + v / peak * 74.0)
                .collect::<Vec<_>>(),
        )
    };
    ui.set_spark_cpu(scaled_pct(&cpu_series).into());
    ui.set_spark_ram(scaled_pct(&ram_series).into());
    ui.set_chart_cpu(axis_commands(&cpu_series).into());
    ui.set_chart_ram(axis_commands(&ram_series).into());
    let scaled = |vals: Vec<f32>| -> String {
        let max = vals.iter().cloned().fold(1.0f32, f32::max);
        spark_commands(
            &vals
                .iter()
                .map(|v| 18.0 + v / max * 74.0)
                .collect::<Vec<_>>(),
        )
    };
    ui.set_ov_net_spark(
        scaled(
            last60
                .iter()
                .map(|s| (s.network_down_rate + s.network_up_rate) as f32)
                .collect(),
        )
        .into(),
    );
    ui.set_ov_disk_spark(
        scaled(
            last60
                .iter()
                .map(|s| (s.disk_read_rate + s.disk_write_rate) as f32)
                .collect(),
        )
        .into(),
    );
    // No GPU reading -> no chart at all, never a flat fake line.
    ui.set_ov_gpu_spark(
        if last60.iter().any(|s| s.gpu_percent.is_some()) {
            scaled_pct(
                &last60
                    .iter()
                    .map(|s| s.gpu_percent.unwrap_or(0.0))
                    .collect::<Vec<_>>(),
            )
        } else {
            String::new()
        }
        .into(),
    );
    ui.set_spark_stats(
        format!(
            "{} {} • {} {} • {} {}",
            if st.ar() { "معالج" } else { "CPU" },
            ltr(&format!("{:.0}%", snap.cpu_total_percent)),
            if st.ar() { "ذاكرة" } else { "RAM" },
            ltr(&format!("{ram_pct:.0}%")),
            if st.ar() { "آخر" } else { "last" },
            ltr(&format!(
                "{} {}",
                last60.len().max(1),
                if st.ar() { "ثانية" } else { "s" }
            ))
        )
        .into(),
    );

    let mut sorted: Vec<&ProcessInfo> = st.processes.iter().collect();
    sorted.sort_by(|a, b| {
        b.cpu_percent
            .partial_cmp(&a.cpu_percent)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let rows: Vec<Row> = sorted
        .iter()
        .take(6)
        .map(|p| {
            row(
                &display_name(p),
                &p.pid.to_string(),
                &format!("{:.1}%", p.cpu_percent),
                &fmt_bytes(p.memory_bytes),
                &fmt_rate(p.disk_read_rate + p.disk_write_rate),
                p.user.as_deref().unwrap_or("—"),
                p.pid as i32,
            )
        })
        .collect();
    ui.set_ov_top_rows(ModelRc::from(Rc::new(VecModel::from(rows))));

    let events = st.store.list_events(1).unwrap_or_default();
    ui.set_ov_alerts(
        if events.is_empty() {
            t.no_alerts.to_string()
        } else {
            events
                .iter()
                .map(|e| pages::localized_event_summary(e, st.ar()))
                .collect::<Vec<_>>()
                .join("  •  ")
        }
        .into(),
    );
}

/// Process groups, Windows Task Manager style. Ids are the negative
/// group-header row ids the UI renders as foldable section bands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ProcGroup {
    Apps,
    Background,
    System,
}
impl ProcGroup {
    fn header_id(self) -> i32 {
        match self {
            ProcGroup::Apps => -1,
            ProcGroup::Background => -2,
            ProcGroup::System => -3,
        }
    }
}

/// PIDs owning a visible, unowned, titled top-level window — the
/// Windows "Apps" test. Raw user32 declarations (no extra dependency;
/// otm-app has no `windows` crate), same pattern as AttachConsole in
/// the self-test. Empty set off Windows.
#[cfg(windows)]
fn visible_window_pids() -> HashSet<u32> {
    use std::ffi::c_void;
    type Hwnd = *mut c_void;
    #[link(name = "user32")]
    extern "system" {
        fn EnumWindows(
            callback: unsafe extern "system" fn(Hwnd, isize) -> i32,
            lparam: isize,
        ) -> i32;
        fn IsWindowVisible(hwnd: Hwnd) -> i32;
        fn GetWindowThreadProcessId(hwnd: Hwnd, pid: *mut u32) -> u32;
        fn GetWindow(hwnd: Hwnd, cmd: u32) -> Hwnd;
        fn GetWindowTextLengthW(hwnd: Hwnd) -> i32;
    }
    unsafe extern "system" fn collect(hwnd: Hwnd, lparam: isize) -> i32 {
        let set = &mut *(lparam as *mut HashSet<u32>);
        const GW_OWNER: u32 = 4;
        if IsWindowVisible(hwnd) != 0
            && GetWindow(hwnd, GW_OWNER).is_null()
            && GetWindowTextLengthW(hwnd) > 0
        {
            let mut pid: u32 = 0;
            GetWindowThreadProcessId(hwnd, &mut pid);
            if pid != 0 {
                set.insert(pid);
            }
        }
        1 // keep enumerating
    }
    let mut set: HashSet<u32> = HashSet::new();
    unsafe {
        EnumWindows(collect, &mut set as *mut HashSet<u32> as isize);
    }
    set
}

#[cfg(not(windows))]
fn visible_window_pids() -> HashSet<u32> {
    HashSet::new()
}

/// Classify one process. `windows` selects the rule set so both are
/// unit-testable on any host:
/// - Windows: protected/critical or a system account (SYSTEM / LOCAL
///   SERVICE / NETWORK SERVICE) → Windows processes; a visible
///   top-level window → Apps; an exe under \Windows\ → Windows
///   processes; anything else → Background.
/// - Linux (honest approximation, labelled as such in the UI): a
///   kernel thread (no exe path) → System & kernel; the session
///   user's processes → Apps; services and other users → Background.
fn classify_process(
    p: &ProcessInfo,
    has_visible_window: bool,
    current_user: Option<&str>,
    windows: bool,
) -> ProcGroup {
    if windows {
        let user_leaf = p
            .user
            .as_deref()
            .unwrap_or("")
            .rsplit('\\')
            .next()
            .unwrap_or("")
            .to_ascii_uppercase();
        if p.protected
            || is_critical_name(&p.name)
            || matches!(
                user_leaf.as_str(),
                "SYSTEM" | "LOCAL SERVICE" | "NETWORK SERVICE"
            )
        {
            return ProcGroup::System;
        }
        if has_visible_window {
            return ProcGroup::Apps;
        }
        if p.exe_path
            .as_deref()
            .map(|path| {
                path.to_ascii_lowercase()
                    .replace('/', "\\")
                    .contains("\\windows\\")
            })
            .unwrap_or(false)
        {
            return ProcGroup::System;
        }
        ProcGroup::Background
    } else if p.exe_path.is_none() {
        ProcGroup::System
    } else if match (p.user.as_deref(), current_user) {
        (Some(user), Some(current)) => user == current,
        (Some(user), None) => user != "root",
        _ => false,
    } {
        ProcGroup::Apps
    } else {
        ProcGroup::Background
    }
}

fn group_title(group: ProcGroup, ar: bool, windows: bool) -> (&'static str, &'static str) {
    // (title, honest one-line explanation of the rule on this OS)
    match (group, ar, windows) {
        (ProcGroup::Apps, true, true) => ("تطبيقات", "برامج لها نافذة ظاهرة الآن"),
        (ProcGroup::Apps, false, true) => ("Apps", "visible window"),
        (ProcGroup::Apps, true, false) => ("تطبيقات", "برامج حسابك في هذه الجلسة"),
        (ProcGroup::Apps, false, false) => ("Apps", "user session — Linux approximation"),
        (ProcGroup::Background, true, true) => ("عمليات خلفية", "بلا نافذة مرئية"),
        (ProcGroup::Background, false, true) => ("Background processes", "no visible window"),
        (ProcGroup::Background, true, false) => {
            ("عمليات خلفية", "خدمات وحسابات أخرى تعمل في الخلفية")
        }
        (ProcGroup::Background, false, false) => {
            ("Background processes", "services and other users")
        }
        (ProcGroup::System, true, true) => ("عمليات Windows", "نظام وحسابات نظام"),
        (ProcGroup::System, false, true) => ("Windows processes", "system and system accounts"),
        (ProcGroup::System, true, false) => ("النظام والنواة", "خيوط نواة النظام نفسه"),
        (ProcGroup::System, false, false) => ("System & kernel", "kernel threads, no exe"),
    }
}

pub fn refresh_processes(ui: &AppWindow, st: &AppState) {
    let t = st.t();
    ui.set_page_title(t.nav[1].into());
    ui.set_proc_header(
        if st.ar() {
            "الاسم | PID | المعالج | الذاكرة | القرص | المستخدم"
        } else {
            "Name | PID | CPU | Memory | Disk | User"
        }
        .into(),
    );
    let filtered = filter_processes(&st.processes, &st.search);
    ui.set_proc_count(
        format!(
            "{} / {} {}",
            filtered.len(),
            st.processes.len(),
            if st.ar() { "عملية" } else { "processes" }
        )
        .into(),
    );
    ui.set_proc_empty(
        if filtered.is_empty() {
            t.no_results.to_string()
        } else {
            String::new()
        }
        .into(),
    );

    // Header totals: system CPU/memory from the snapshot, disk as the
    // summed per-process rate (the only disk rate we really measure).
    let disk_total: u64 = st
        .processes
        .iter()
        .map(|p| p.disk_read_rate + p.disk_write_rate)
        .sum();
    match &st.snapshot {
        Some(snap) => {
            ui.set_proc_total_cpu(format!("{:.0}%", snap.cpu_total_percent).into());
            let mem_pct = if snap.memory_total_bytes > 0 {
                snap.memory_used_bytes as f64 / snap.memory_total_bytes as f64 * 100.0
            } else {
                0.0
            };
            ui.set_proc_total_mem(format!("{mem_pct:.0}%").into());
        }
        None => {
            ui.set_proc_total_cpu("…".into());
            ui.set_proc_total_mem("…".into());
        }
    }
    ui.set_proc_total_disk(fmt_rate(disk_total).into());

    let proc_row = |p: &ProcessInfo, indent: &str| -> Row {
        let mut r = row(
            &format!("{indent}{}", display_name(p)),
            &p.pid.to_string(),
            &format!("{:.1}%", p.cpu_percent),
            &fmt_bytes(p.memory_bytes),
            &fmt_rate(p.disk_read_rate + p.disk_write_rate),
            p.user.as_deref().unwrap_or("—"),
            p.pid as i32,
        );
        r.selected = st.selected_pid == Some(p.pid);
        r.warn = p.protected;
        r
    };

    let mut rows: Vec<Row> = Vec::new();
    if st.tree_mode {
        let all: Vec<ProcessInfo> = filtered.iter().map(|p| (*p).clone()).collect();
        for (p, depth) in tree_rows(&all) {
            rows.push(proc_row(&p, &"    ".repeat(depth)));
        }
    } else {
        // Grouped: Apps / Background / System with foldable headers.
        // An active search force-expands every group so matches are
        // never hidden inside a folded section.
        let windows = cfg!(windows);
        let visible = visible_window_pids();
        let current_user = std::env::var("USER")
            .or_else(|_| std::env::var("USERNAME"))
            .ok();
        let mut list = filtered;
        sort_processes(&mut list, st.sort_key, false);
        for group in [ProcGroup::Apps, ProcGroup::Background, ProcGroup::System] {
            let members: Vec<&&ProcessInfo> = list
                .iter()
                .filter(|p| {
                    classify_process(
                        p,
                        visible.contains(&p.pid),
                        current_user.as_deref(),
                        windows,
                    ) == group
                })
                .collect();
            if members.is_empty() {
                continue;
            }
            let header_id = group.header_id();
            let collapsed = st.search.trim().is_empty() && st.collapsed_groups.contains(&header_id);
            let (title, explain) = group_title(group, st.ar(), windows);
            let cpu_sum: f32 = members.iter().map(|p| p.cpu_percent).sum();
            let mem_sum: u64 = members.iter().map(|p| p.memory_bytes).sum();
            let arrow = if collapsed {
                if st.ar() {
                    "◂"
                } else {
                    "▸"
                }
            } else {
                "▾"
            };
            rows.push(row(
                &format!("{arrow} {title} ({})", members.len()),
                &format!(
                    "{} {} • {} {} — {explain}",
                    if st.ar() { "معالج" } else { "CPU" },
                    ltr(&format!("{cpu_sum:.1}%")),
                    if st.ar() { "ذاكرة" } else { "RAM" },
                    fmt_bytes(mem_sum),
                ),
                "",
                "",
                "",
                "",
                header_id,
            ));
            if !collapsed {
                for p in members.iter().take(800) {
                    rows.push(proc_row(p, ""));
                }
            }
        }
    }
    ui.set_proc_rows(ModelRc::from(Rc::new(VecModel::from(rows))));

    match st
        .selected_pid
        .and_then(|pid| st.processes.iter().find(|p| p.pid == pid))
    {
        Some(p) => {
            ui.set_has_selection(true);
            ui.set_selection_protected(p.protected);
            let (handles, threads) = otm_platform::process_handles_threads(p.pid);
            let sig = p
                .exe_path
                .as_deref()
                .map(|path| match otm_platform::verify_signature(path) {
                    Availability::Available(s) => s,
                    Availability::Unavailable(r) => format!("{} ({})", t.unavailable, r),
                })
                .unwrap_or_else(|| t.unavailable.to_string());
            ui.set_proc_details(format!(
                "{} (PID {}) — {} {:.1}% • {} {} • {} {} • {} {}s • threads {} • handles {}\n{}: {}\n{}: {}{}",
                display_name(p), p.pid, t.cpu, p.cpu_percent, t.ram, fmt_bytes(p.memory_bytes),
                if st.ar() { "افتراضية" } else { "virtual" }, fmt_bytes(p.virtual_memory_bytes),
                if st.ar() { "يعمل منذ" } else { "running for" }, p.run_time_secs,
                threads.map(|v| v.to_string()).unwrap_or_else(|| "—".into()),
                handles.map(|v| v.to_string()).unwrap_or_else(|| "—".into()),
                if st.ar() { "المسار" } else { "Path" },
                p.exe_path.as_deref().unwrap_or(t.unavailable),
                if st.ar() { "التوقيع" } else { "Signature" }, sig,
                p.protection_reason.as_deref().map(|r| format!("\n⚠ {}", r)).unwrap_or_default(),
            ).into());
        }
        None => {
            ui.set_has_selection(false);
            ui.set_selection_protected(false);
            ui.set_proc_details(t.select_process.into());
        }
    }
}

fn refresh_hud(hud: &HudWindow, st: &AppState) {
    let cfg = &st.hud_config;
    hud.set_opacity_frac(cfg.opacity_percent as f32 / 100.0);
    hud.set_font_px(cfg.font_size_px as f32);
    let fps = match st.fps_tracker.summary() {
        Some(s) if cfg.show_fps => format!(
            "FPS {:.0}  •  {:.1} ms  •  1% low {:.0}",
            s.fps_average, s.frame_time_ms, s.fps_one_percent_low
        ),
        _ => pages::fps_line(st),
    };
    hud.set_line1(fps.into());
    let mut parts = Vec::new();
    if let Some(snap) = &st.snapshot {
        if cfg.show_cpu {
            parts.push(format!("CPU {:.0}%", snap.cpu_total_percent));
        }
        if cfg.show_ram {
            parts.push(format!(
                "RAM {} / {}",
                fmt_bytes(snap.memory_used_bytes),
                fmt_bytes(snap.memory_total_bytes)
            ));
        }
        if cfg.show_gpu {
            parts.push(match &snap.gpus {
                Availability::Available(gs) if !gs.is_empty() => match &gs[0].utilization_percent {
                    Availability::Available(v) => format!("GPU {v:.0}%"),
                    Availability::Unavailable(_) => "GPU —".to_string(),
                },
                _ => "GPU —".to_string(),
            });
        }
        if cfg.show_network {
            let down: u64 = snap.networks.iter().map(|n| n.received_rate).sum();
            parts.push(format!("↓ {}", fmt_rate(down)));
        }
        if cfg.show_disk {
            let r: u64 = st.processes.iter().map(|p| p.disk_read_rate).sum();
            let w: u64 = st.processes.iter().map(|p| p.disk_write_rate).sum();
            parts.push(format!("Disk ↓{} ↑{}", fmt_rate(r), fmt_rate(w)));
        }
    }
    hud.set_line2(parts.join("  •  ").into());
    hud.set_line3(
        format!(
            "{} • {}",
            st.fps_tracker.target_process().unwrap_or("—"),
            st.fps_tracker.state().as_str()
        )
        .into(),
    );
}

pub fn copy_to_clipboard(text: &str) -> Result<(), String> {
    use std::io::Write;
    #[cfg(windows)]
    let mut cmd = std::process::Command::new("clip");
    #[cfg(not(windows))]
    let mut cmd = std::process::Command::new("xclip");
    #[cfg(not(windows))]
    cmd.args(["-selection", "clipboard"]);
    let mut child = cmd
        .stdin(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| format!("clipboard tool unavailable: {e}"))?;
    child
        .stdin
        .take()
        .unwrap()
        .write_all(text.as_bytes())
        .map_err(|e| e.to_string())?;
    child.wait().map_err(|e| e.to_string())?;
    Ok(())
}

pub fn open_url(url: &str) -> Result<(), String> {
    #[cfg(windows)]
    let mut cmd = std::process::Command::new("rundll32");
    #[cfg(windows)]
    cmd.args(["url.dll,FileProtocolHandler", url]);
    #[cfg(not(windows))]
    let mut cmd = std::process::Command::new("xdg-open");
    #[cfg(not(windows))]
    cmd.arg(url);
    cmd.spawn().map(|_| ()).map_err(|e| e.to_string())
}

pub fn priority_cycle(current: PriorityClass) -> PriorityClass {
    match current {
        PriorityClass::Idle => PriorityClass::BelowNormal,
        PriorityClass::BelowNormal => PriorityClass::Normal,
        PriorityClass::Normal => PriorityClass::AboveNormal,
        PriorityClass::AboveNormal => PriorityClass::High,
        PriorityClass::High => PriorityClass::Normal,
        PriorityClass::Realtime => PriorityClass::High,
    }
}

pub fn descendants_of(st: &AppState, pid: u32) -> Vec<(u32, String)> {
    descendants(&st.processes, pid)
        .into_iter()
        .filter_map(|id| {
            st.processes
                .iter()
                .find(|p| p.pid == id)
                .map(|p| (p.pid, p.name.clone()))
        })
        .collect()
}

pub fn fps_state_text(state: &FpsState) -> String {
    match state.detail() {
        Some(d) => format!("{} — {}", state.as_str(), d),
        None => state.as_str().to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn proc(name: &str, user: Option<&str>, exe: Option<&str>, protected: bool) -> ProcessInfo {
        ProcessInfo {
            pid: 100,
            parent_pid: None,
            name: name.to_string(),
            exe_path: exe.map(|s| s.to_string()),
            user: user.map(|s| s.to_string()),
            status: "Run".to_string(),
            cpu_percent: 0.0,
            cpu_time_secs: 0,
            memory_bytes: 0,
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
            protected,
            protection_reason: None,
        }
    }

    #[test]
    fn windows_classification() {
        // Visible window -> Apps, even from a normal install path.
        let app = proc(
            "game.exe",
            Some("PC\\abdullah"),
            Some("C:\\Games\\game.exe"),
            false,
        );
        assert_eq!(classify_process(&app, true, None, true), ProcGroup::Apps);
        // No window, user path -> Background.
        assert_eq!(
            classify_process(&app, false, None, true),
            ProcGroup::Background
        );
        // System account -> Windows processes even with a window.
        let svc = proc(
            "svchost.exe",
            Some("NT AUTHORITY\\SYSTEM"),
            Some("C:\\Windows\\System32\\svchost.exe"),
            false,
        );
        assert_eq!(classify_process(&svc, true, None, true), ProcGroup::System);
        // Protected/critical -> Windows processes.
        let dwm = proc(
            "dwm.exe",
            Some("Window Manager\\DWM-1"),
            Some("C:\\Windows\\System32\\dwm.exe"),
            true,
        );
        assert_eq!(classify_process(&dwm, true, None, true), ProcGroup::System);
        // No window but exe under \Windows\ -> Windows processes.
        let conhost = proc(
            "conhost.exe",
            Some("PC\\abdullah"),
            Some("C:\\Windows\\System32\\conhost.exe"),
            false,
        );
        assert_eq!(
            classify_process(&conhost, false, None, true),
            ProcGroup::System
        );
    }

    #[test]
    fn linux_classification_is_the_declared_approximation() {
        let kernel = proc("kworker/0:1", Some("root"), None, false);
        assert_eq!(
            classify_process(&kernel, false, Some("user"), false),
            ProcGroup::System
        );
        let session = proc(
            "onyx-task-manag",
            Some("user"),
            Some("/data/otm/app"),
            false,
        );
        assert_eq!(
            classify_process(&session, false, Some("user"), false),
            ProcGroup::Apps
        );
        let service = proc("dockerd", Some("root"), Some("/usr/bin/dockerd"), false);
        assert_eq!(
            classify_process(&service, false, Some("user"), false),
            ProcGroup::Background
        );
        let other = proc(
            "postgres",
            Some("postgres"),
            Some("/usr/lib/postgres"),
            false,
        );
        assert_eq!(
            classify_process(&other, false, Some("user"), false),
            ProcGroup::Background
        );
    }

    #[test]
    fn spark_window_is_right_aligned_open_and_padded() {
        let few = spark_commands(&[10.0, 20.0]);
        assert!(
            few.starts_with("M 98.3"),
            "short history must not stretch: {few}"
        );
        // Open polyline: stroking a closed path drew a rectangle
        // border around flat series; the fill closes itself.
        assert!(!few.contains('Z'), "sparkline must stay open: {few}");
        // Padded plot area: no point touches the strip edges (y 6..34
        // of the 40-unit viewbox), even at 0% and 100%.
        for v in [0.0f32, 100.0] {
            let cmd = spark_commands(&[v, v]);
            for tok in cmd.split_whitespace() {
                if let Ok(y) = tok.parse::<f32>() {
                    assert!(y <= 100.0);
                }
            }
            assert!(cmd.contains("34.0") || cmd.contains("6.0"), "{cmd}");
        }
        assert_eq!(spark_commands(&[5.0]), "");
        assert_eq!(
            short_cpu_name("AMD EPYC 7763 64-Core Processor"),
            "AMD EPYC 7763"
        );
    }
}
