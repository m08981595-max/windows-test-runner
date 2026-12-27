//! Pages 2..10 content and all actions. Every button either performs the
//! real action through otm-platform / otm-store or reports the exact
//! refusal. Requested vs applied is always shown for limits.
use crate::i18n::{fmt_bytes, fmt_rate, Lang};
use crate::{
    copy_to_clipboard, descendants_of, fps_state_text, now_ms, open_url, priority_cycle,
    refresh_processes, AppState, AppWindow, ConfirmKind, HudWindow, Row,
};
use otm_core::rules::{PriorityClass, ProfileKind, Rule};
use otm_core::*;
use otm_hud::{FpsState, PresentMonRunner};
use slint::{ComponentHandle, ModelRc, VecModel};
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};

fn row(
    a: &str,
    b: &str,
    c: &str,
    d: &str,
    e: &str,
    f: &str,
    id: i32,
    selected: bool,
    warn: bool,
) -> Row {
    Row {
        a: a.into(),
        b: b.into(),
        c: c.into(),
        d: d.into(),
        e: e.into(),
        f: f.into(),
        id,
        warn,
        selected,
    }
}

fn set_page(
    ui: &AppWindow,
    title: &str,
    intro: &str,
    body: &str,
    rows: Vec<Row>,
    empty: &str,
    actions: Vec<&str>,
    input_label: &str,
    input2_label: &str,
) {
    ui.set_page_title(title.into());
    ui.set_page_intro(intro.into());
    ui.set_page_body(body.into());
    ui.set_page_rows(ModelRc::from(Rc::new(VecModel::from(rows))));
    ui.set_page_empty(empty.into());
    let acts: Vec<slint::SharedString> = actions.into_iter().map(|a| a.into()).collect();
    ui.set_page_actions(ModelRc::from(Rc::new(VecModel::from(acts))));
    ui.set_page_input_label(input_label.into());
    ui.set_page_input2_label(input2_label.into());
}

pub fn fps_line(st: &AppState) -> String {
    match st.fps_tracker.summary() {
        Some(s) => format!(
            "FPS {:.0} (avg) • {:.1} ms • 1% low {:.0} • {}",
            s.fps_average,
            s.frame_time_ms,
            s.fps_one_percent_low,
            st.fps_tracker.target_process().unwrap_or("—")
        ),
        None => format!("FPS: {}", fps_state_text(&st.fps_tracker.state())),
    }
}

pub fn refresh_page(ui: &AppWindow, st: &mut AppState) {
    let ar = st.ar();
    let t = st.t();
    match st.page {
        2 => performance_page(ui, st),
        3 => {
            let history = st.store.list_app_history().unwrap_or_default();
            let rows: Vec<Row> = history
                .iter()
                .enumerate()
                .map(|(i, h)| {
                    row(
                        &h.exe_name,
                        &format!("{}s", h.total_cpu_time_secs),
                        &format!("{}", h.launches),
                        if ar {
                            "غير مُجمعة"
                        } else {
                            "not collected"
                        },
                        "",
                        "",
                        i as i32,
                        st.page_selected == i as i32,
                        false,
                    )
                })
                .collect();
            set_page(
                ui,
                t.nav[3],
                if ar {
                    "سجل منذ أول تفعيل لهذه الميزة على هذا الجهاز — لا يشمل ما قبل تثبيت التطبيق. شبكة كل تطبيق لا تُجمع (تحتاج ETW بصلاحيات مرتفعة) فتظهر «غير مُجمعة» بدل رقم مخترع."
                } else {
                    "History since this feature was first enabled on this device — it does not cover time before the app was installed. Per-app network is not collected (needs elevated ETW), shown as such instead of an invented number."
                },
                "",
                rows,
                if history.is_empty() {
                    if ar {
                        "لسه مفيش سجل — الجمع بدأ الآن وسيظهر هنا مع الاستخدام."
                    } else {
                        "No history yet — collection just started and will appear here as you use apps."
                    }
                } else {
                    ""
                },
                vec![if ar { "تحديث" } else { "Refresh" }],
                "",
                "",
            );
        }
        4 => {
            if st.startup_cache.is_empty() || st.tick_count % 20 == 0 {
                match otm_platform::list_startup_entries() {
                    Ok(list) => st.startup_cache = list,
                    Err(e) => {
                        set_page(
                            ui,
                            t.nav[4],
                            "",
                            &e.0,
                            vec![],
                            "",
                            vec![if ar {
                                "إعادة المحاولة"
                            } else {
                                "Retry"
                            }],
                            "",
                            "",
                        );
                        return;
                    }
                }
            }
            let rows: Vec<Row> = st
                .startup_cache
                .iter()
                .enumerate()
                .map(|(i, e)| {
                    row(
                        &e.name,
                        if e.enabled {
                            if ar {
                                "مفعّل"
                            } else {
                                "Enabled"
                            }
                        } else if ar {
                            "معطّل"
                        } else {
                            "Disabled"
                        },
                        &e.source,
                        e.publisher.as_deref().unwrap_or("—"),
                        &e.command,
                        "",
                        i as i32,
                        st.page_selected == i as i32,
                        !e.enabled,
                    )
                })
                .collect();
            set_page(
                ui,
                t.nav[4],
                if ar {
                    "اختر إدخالًا ثم فعّله أو عطّله. التغيير لإدخالات حسابك فقط، والحالة السابقة تُحفظ في السجل. لا تُحذف ملفات أي برنامج."
                } else {
                    "Pick an entry, then enable or disable it. Only your account's entries can change; the previous state is logged. No program files are deleted."
                },
                "",
                rows,
                if st.startup_cache.is_empty() {
                    if ar {
                        "لا برامج بدء تشغيل مسجلة."
                    } else {
                        "No startup programs registered."
                    }
                } else {
                    ""
                },
                vec![
                    if ar {
                        "تفعيل المحدد"
                    } else {
                        "Enable selected"
                    },
                    if ar {
                        "تعطيل المحدد"
                    } else {
                        "Disable selected"
                    },
                    if ar { "تحديث" } else { "Refresh" },
                ],
                "",
                "",
            );
        }
        5 => {
            if st.users_cache.is_empty() || st.tick_count % 20 == 0 {
                match otm_platform::list_user_sessions() {
                    Ok(list) => st.users_cache = list,
                    Err(e) => {
                        set_page(
                            ui,
                            t.nav[5],
                            "",
                            &e.0,
                            vec![],
                            "",
                            vec![if ar {
                                "إعادة المحاولة"
                            } else {
                                "Retry"
                            }],
                            "",
                            "",
                        );
                        return;
                    }
                }
            }
            let rows: Vec<Row> = st
                .users_cache
                .iter()
                .enumerate()
                .map(|(i, u)| {
                    let mine: Vec<&ProcessInfo> = st
                        .processes
                        .iter()
                        .filter(|p| p.user.as_deref() == Some(u.user_name.as_str()))
                        .collect();
                    let cpu: f32 = mine.iter().map(|p| p.cpu_percent).sum();
                    let mem: u64 = mine.iter().map(|p| p.memory_bytes).sum();
                    row(
                        if u.user_name.is_empty() {
                            "—"
                        } else {
                            &u.user_name
                        },
                        &u.session_id.to_string(),
                        &u.state,
                        &format!("{:.1}%", cpu),
                        &fmt_bytes(mem),
                        &format!("{} {}", mine.len(), if ar { "عملية" } else { "processes" }),
                        i as i32,
                        st.page_selected == i as i32,
                        false,
                    )
                })
                .collect();
            set_page(
                ui,
                t.nav[5],
                if ar {
                    "جلسات المستخدمين واستهلاك عمليات كل جلسة كما تسمح الصلاحيات. لا بيانات حساسة ولا دخول لجلسة غيرك."
                } else {
                    "User sessions and their processes' usage as permissions allow. No sensitive data, no entering another session."
                },
                "",
                rows,
                "",
                vec![if ar { "تحديث" } else { "Refresh" }],
                "",
                "",
            );
        }
        6 => {
            if st.services_cache.is_empty() || st.tick_count % 20 == 0 {
                match otm_platform::list_services() {
                    Ok(list) => st.services_cache = list,
                    Err(e) => {
                        set_page(
                            ui,
                            t.nav[6],
                            "",
                            &e.0,
                            vec![],
                            "",
                            vec![if ar {
                                "إعادة المحاولة"
                            } else {
                                "Retry"
                            }],
                            "",
                            "",
                        );
                        return;
                    }
                }
            }
            let rows: Vec<Row> = st
                .services_cache
                .iter()
                .enumerate()
                .map(|(i, s)| {
                    row(
                        &s.display_name,
                        &s.state,
                        &s.start_type,
                        &s.name,
                        &s.pid.map(|p| p.to_string()).unwrap_or_else(|| "—".into()),
                        if otm_platform::is_protected_service(&s.name) {
                            if ar {
                                "محمية"
                            } else {
                                "protected"
                            }
                        } else {
                            ""
                        },
                        i as i32,
                        st.page_selected == i as i32,
                        otm_platform::is_protected_service(&s.name),
                    )
                })
                .collect();
            set_page(
                ui,
                t.nav[6],
                if ar {
                    "عرض فقط افتراضيًا. بدء/إيقاف خدمة يحتاج صلاحيات ويؤثر على برامج تعتمد عليها — سيظهر تأكيد قبل التنفيذ. خدمات Windows الأساسية والأمنية محمية من التغيير هنا."
                } else {
                    "View-only by default. Starting/stopping a service needs permission and affects programs that depend on it — you will confirm first. Core Windows and security services are protected here."
                },
                &format!(
                    "{} {}",
                    st.services_cache.len(),
                    if ar { "خدمة" } else { "services" }
                ),
                rows,
                "",
                vec![
                    if ar {
                        "بدء المحددة"
                    } else {
                        "Start selected"
                    },
                    if ar {
                        "إيقاف المحددة"
                    } else {
                        "Stop selected"
                    },
                    if ar { "تحديث" } else { "Refresh" },
                ],
                "",
                "",
            );
        }
        7 => {
            let cfg = &st.hud_config;
            let body = format!(
                "{}\n{}: {} • {}: {}% • {}: {}px • click-through: {}\n{}",
                fps_line(st),
                if ar {
                    "اللعبة/العملية"
                } else {
                    "Target"
                },
                st.fps_tracker.target_process().unwrap_or("—"),
                if ar { "الشفافية" } else { "Opacity" },
                cfg.opacity_percent,
                if ar { "الخط" } else { "Font" },
                cfg.font_size_px,
                cfg.click_through,
                if ar {
                    "قياس FPS من PresentMon (ETW) بدون حقن في اللعبة. بعض ألعاب Exclusive Fullscreen أو Anti-Cheat قد تمنع ظهور النافذة أو القياس — لن نحاول الالتفاف."
                } else {
                    "FPS comes from PresentMon (ETW), no injection into the game. Some Exclusive Fullscreen or anti-cheat titles may block the overlay or measurement — we do not work around that."
                }
            );
            set_page(
                ui,
                t.nav[7],
                if ar {
                    "نافذة عائمة شفافة فوق اللعبة. اكتب اسم ملف اللعبة (مثل game.exe) ثم ابدأ القياس."
                } else {
                    "A transparent overlay above your game. Type the game's exe name (e.g. game.exe), then start measuring."
                },
                &body,
                vec![],
                "",
                vec![
                    if st.hud_visible {
                        if ar {
                            "إخفاء HUD"
                        } else {
                            "Hide HUD"
                        }
                    } else if ar {
                        "إظهار HUD"
                    } else {
                        "Show HUD"
                    },
                    if ar {
                        "بدء قياس FPS"
                    } else {
                        "Start FPS measure"
                    },
                    if ar {
                        "إيقاف القياس"
                    } else {
                        "Stop measure"
                    },
                    if ar {
                        "نقرات تمر للعبة: تبديل"
                    } else {
                        "Toggle click-through"
                    },
                    if ar {
                        "شفافية +/−"
                    } else {
                        "Opacity +/-"
                    },
                ],
                if ar {
                    "اسم ملف اللعبة"
                } else {
                    "Game exe name"
                },
                "",
            );
        }
        8 => rules_page(ui, st),
        9 => {
            let events = st.store.list_events(100).unwrap_or_default();
            let rows: Vec<Row> = events
                .iter()
                .enumerate()
                .map(|(i, e)| {
                    row(
                        &e.kind,
                        &e.severity.as_str(),
                        &e.component,
                        e.related_name.as_deref().unwrap_or("—"),
                        &e.summary,
                        &e.source,
                        i as i32,
                        st.page_selected == i as i32,
                        e.severity != Severity::Info,
                    )
                })
                .collect();
            let detail = events.get(st.page_selected.max(0) as usize)
                .map(|e| format!("{}\n{}", e.summary, pretty_diagnosis(&e.evidence_json, ar)))
                .unwrap_or_else(|| if ar {
                    "نراقب المعالج والذاكرة والقرص والبطاقة. عند تجاوز حد لفترة، يُحفظ ما قبل المشكلة (٥ دقائق) وما بعدها (دقيقتان) مع تشخيص بالأدلة."
                } else {
                    "We watch CPU, memory, disk and GPU. When a threshold is crossed for a while, the 5 minutes before and 2 minutes after are saved with an evidence-based diagnosis."
                }.to_string());
            let preview = if st.export_preview.is_empty() {
                String::new()
            } else {
                format!(
                    "\n--- {} ---\n{}",
                    if ar {
                        "معاينة التصدير"
                    } else {
                        "Export preview"
                    },
                    &st.export_preview[..st.export_preview.len().min(1500)]
                )
            };
            set_page(
                ui,
                t.nav[9],
                if ar {
                    "التشخيص يفرّق بين الارتباط الزمني والسبب المثبت، ويعرض البدائل والمخاطر وطريقة حساب الثقة."
                } else {
                    "Diagnosis separates time correlation from proven cause, with alternatives, risks and how confidence was computed."
                },
                &format!("{}{}", detail, preview),
                rows,
                if events.is_empty() {
                    if ar {
                        "لا أحداث بعد — وده خبر كويس."
                    } else {
                        "No events yet — that is good news."
                    }
                } else {
                    ""
                },
                vec![
                    if ar {
                        "معاينة تقرير التصدير"
                    } else {
                        "Preview export report"
                    },
                    if ar { "مسح السجل" } else { "Clear log" },
                    if ar { "تحديث" } else { "Refresh" },
                ],
                "",
                "",
            );
        }
        10 => settings_page(ui, st),
        _ => {}
    }
}

fn pretty_diagnosis(json: &str, ar: bool) -> String {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(json) else {
        return json.to_string();
    };
    let mut out = String::new();
    if let Some(list) = v["likely_contributors"].as_array() {
        for c in list {
            out.push_str(&format!(
                "• {} (PID {}) CPU {:.0}% → {:.0}% [{}]\n",
                c["name"].as_str().unwrap_or("?"),
                c["pid"],
                c["cpu_before_percent"].as_f64().unwrap_or(0.0),
                c["cpu_during_percent"].as_f64().unwrap_or(0.0),
                c["temporal_link"].as_str().unwrap_or("")
            ));
        }
    }
    out.push_str(&format!(
        "{}: {:.0}% — {}\n",
        if ar { "الثقة" } else { "Confidence" },
        v["confidence"].as_f64().unwrap_or(0.0) * 100.0,
        v["confidence_reason"].as_str().unwrap_or("")
    ));
    if let Some(alts) = v["alternatives"].as_array() {
        out.push_str(&format!(
            "{}: {}\n",
            if ar { "بدائل" } else { "Alternatives" },
            alts.iter()
                .filter_map(|a| a.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    out
}

fn performance_page(ui: &AppWindow, st: &mut AppState) {
    let ar = st.ar();
    let t = st.t();
    let tabs = [
        "CPU",
        "RAM",
        "GPU",
        "Disk",
        "Network",
        if ar { "حساسات" } else { "Sensors" },
    ];
    let Some(snap) = &st.snapshot else {
        set_page(ui, t.nav[2], "", "…", vec![], "", tabs.to_vec(), "", "");
        return;
    };
    let (body, rows) = match st.perf_tab {
        0 => (format!("{}\n{} {} / {} {} • {} {}",
                snap.cpu_name,
                snap.cpu_cores_physical.map(|c| c.to_string()).unwrap_or_else(|| "?".into()),
                if ar { "نواة" } else { "cores" }, snap.cpu_threads_logical,
                if ar { "خيط" } else { "threads" },
                if ar { "التردد" } else { "Frequency" },
                match &snap.cpu_frequency_mhz {
                    Availability::Available(f) => format!("{} MHz", f),
                    Availability::Unavailable(r) => format!("{} ({})", t.unavailable, r),
                }),
            snap.cpu_per_core_percent.iter().enumerate().map(|(i, v)| row(
                &format!("{} {}", if ar { "نواة" } else { "Core" }, i),
                &format!("{:.1}%", v), "", "", "", "", i as i32, false, *v > 90.0)).collect()),
        1 => {
            let mut sorted: Vec<&ProcessInfo> = st.processes.iter().collect();
            sorted.sort_by(|a, b| b.memory_bytes.cmp(&a.memory_bytes));
            (format!("{} {} / {} • {} {} • swap {} / {} • committed: {}",
                if ar { "المستخدم" } else { "Used" }, fmt_bytes(snap.memory_used_bytes),
                fmt_bytes(snap.memory_total_bytes),
                if ar { "متاح" } else { "available" }, fmt_bytes(snap.memory_available_bytes),
                fmt_bytes(snap.swap_used_bytes), fmt_bytes(snap.swap_total_bytes),
                match &snap.committed_bytes {
                    Availability::Available(v) => fmt_bytes(*v),
                    Availability::Unavailable(r) => format!("{} ({})", t.unavailable, r),
                }),
            sorted.iter().take(30).enumerate().map(|(i, p)| row(
                &p.name, &p.pid.to_string(), &fmt_bytes(p.memory_bytes),
                &fmt_bytes(p.virtual_memory_bytes), "", "", i as i32, false, false)).collect())
        }
        2 => match &snap.gpus {
            Availability::Available(gs) => (String::new(), gs.iter().enumerate().map(|(i, g)| row(
                &g.name,
                &match &g.utilization_percent {
                    Availability::Available(v) => format!("{:.0}%", v),
                    Availability::Unavailable(_) => t.unavailable.to_string(),
                },
                &match &g.dedicated_memory_bytes {
                    Availability::Available(v) => fmt_bytes(*v),
                    Availability::Unavailable(_) => "—".into(),
                },
                &match &g.shared_memory_bytes {
                    Availability::Available(v) => fmt_bytes(*v),
                    Availability::Unavailable(_) => "—".into(),
                },
                &match &g.temperature_c {
                    Availability::Available(v) => format!("{:.0}°C", v),
                    Availability::Unavailable(_) => "—".into(),
                },
                &match &g.driver {
                    Availability::Available(d) => d.clone(),
                    Availability::Unavailable(_) => "—".into(),
                },
                i as i32, false, false)).collect()),
            Availability::Unavailable(r) => (format!("GPU: {} — {}", t.unavailable, r), vec![]),
        },
        3 => (if ar { "الأقسام المنطقية من sysinfo؛ معدل القرص الفيزيائي وزمن الاستجابة من عدّادات Windows PDH عند توفرها." }
              else { "Logical volumes from sysinfo; physical disk throughput/response come from Windows PDH counters where available." }.to_string(),
            snap.disks.iter().enumerate().map(|(i, d)| row(
                &d.mount, &d.file_system,
                &format!("{} / {}", fmt_bytes(d.total_bytes.saturating_sub(d.available_bytes)),
                         fmt_bytes(d.total_bytes)),
                &match &d.read_rate {
                    Availability::Available(v) => fmt_rate(*v),
                    Availability::Unavailable(_) => t.unavailable.to_string(),
                },
                &match &d.response_ms {
                    Availability::Available(v) => format!("{:.1} ms", v),
                    Availability::Unavailable(_) => "—".into(),
                },
                if d.removable { "removable" } else { "" },
                i as i32, false, false)).collect()),
        4 => (if ar { "معدلات الواجهات حقيقية من عدّادات النظام. إسناد الشبكة لكل عملية غير مُجمع بدون ETW مرتفع الصلاحية." }
              else { "Interface rates are real OS counters. Per-process network attribution is not collected without elevated ETW." }.to_string(),
            snap.networks.iter().enumerate().map(|(i, n)| row(
                &n.name, &format!("↓ {}", fmt_rate(n.received_rate)),
                &format!("↑ {}", fmt_rate(n.transmitted_rate)),
                &format!("Σ ↓{} ↑{}", fmt_bytes(n.received_total_session),
                         fmt_bytes(n.transmitted_total_session)),
                n.mac.as_deref().unwrap_or("—"), "", i as i32, false, false)).collect()),
        _ => match &snap.sensors {
            Availability::Available(list) => (String::new(), list.iter().enumerate().map(|(i, s)| row(
                &s.label,
                &s.temperature_c.map(|v| format!("{:.1}°C", v))
                    .unwrap_or_else(|| t.unavailable.to_string()),
                "", "", "", "", i as i32, false, false)).collect()),
            Availability::Unavailable(r) => (format!("{} — {}", t.unavailable, r), vec![]),
        },
    };
    set_page(
        ui,
        t.nav[2],
        if ar {
            "اختر مكوّنًا. كل قراءة بمصدرها، والغائب يظهر بسبب غيابه — لا تقدير للحرارة أبدًا."
        } else {
            "Pick a component. Every reading names its source; missing data shows why — temperatures are never estimated."
        },
        &body,
        rows,
        "",
        tabs.to_vec(),
        "",
        "",
    );
}

fn rules_page(ui: &AppWindow, st: &mut AppState) {
    let ar = st.ar();
    let t = st.t();
    let profiles = st.store.list_profiles().unwrap_or_default();
    let rules = st.store.list_rules().unwrap_or_default();
    let profile_line = profiles
        .iter()
        .map(|p| format!("{}{}", if p.active { "● " } else { "○ " }, p.name))
        .collect::<Vec<_>>()
        .join("   ");
    let actions_log = st.store.list_actions(5).unwrap_or_default();
    let log_line = actions_log
        .iter()
        .map(|a| {
            format!(
                "{} {}: {} → {} [{}]",
                a.exe_name, a.field, a.before, a.after, a.result
            )
        })
        .collect::<Vec<_>>()
        .join("\n");
    let rows: Vec<Row> = rules
        .iter()
        .enumerate()
        .map(|(i, r)| {
            row(
                &r.exe_name,
                if r.enabled {
                    if ar {
                        "مفعّلة"
                    } else {
                        "on"
                    }
                } else if ar {
                    "موقوفة"
                } else {
                    "off"
                },
                &r.cpu_rate_percent
                    .map(|v| format!("CPU ≤ {}%", v))
                    .unwrap_or_default(),
                &r.memory_limit_bytes
                    .map(|v| format!("RAM ≤ {}", fmt_bytes(v)))
                    .unwrap_or_default(),
                &r.priority
                    .map(|p| p.as_str().to_string())
                    .unwrap_or_default(),
                &r.limit_kinds()
                    .iter()
                    .map(|k| k.as_str())
                    .collect::<Vec<_>>()
                    .join("+"),
                i as i32,
                st.page_selected == i as i32,
                !r.enabled,
            )
        })
        .collect();
    set_page(
        ui,
        t.nav[8],
        if ar {
            "الملف النشط يطبق قواعده على البرامج المطابقة. حدود Job Objects صلبة فقط حيث تسمح Windows فعلًا؛ المطلوب مقابل المطبق يظهر في السجل أسفل. Balanced لا يغير شيئًا بنفسه، وGaming/Quiet يعملان بقواعدك فقط — لا قتل عمليات ولا لمس خدمات أو Defender."
        } else {
            "The active profile applies its rules to matching programs. Job Object limits are hard only where Windows truly allows them; requested vs applied is logged below. Balanced changes nothing by itself; Gaming/Quiet act only through your rules — no killing processes, no touching services or Defender."
        },
        &format!("{}\n{}", profile_line, log_line),
        rows,
        if rules.is_empty() {
            if ar {
                "لا قواعد بعد — اكتب اسم ملف برنامج وحدًا ثم «إضافة قاعدة»."
            } else {
                "No rules yet — type a program exe name and a limit, then Add rule."
            }
        } else {
            ""
        },
        vec![
            if ar {
                "إضافة قاعدة"
            } else {
                "Add rule"
            },
            if ar {
                "تفعيل/إيقاف المحددة"
            } else {
                "Toggle selected"
            },
            if ar {
                "حذف المحددة"
            } else {
                "Delete selected"
            },
            if ar {
                "الملف التالي"
            } else {
                "Next profile"
            },
            if ar {
                "تشغيل تحت Job"
            } else {
                "Launch under Job"
            },
        ],
        if ar {
            "اسم الملف (game.exe)"
        } else {
            "Exe name (game.exe)"
        },
        if ar {
            "حد المعالج % , حد الذاكرة MB"
        } else {
            "CPU limit % , memory MB"
        },
    );
}

fn settings_page(ui: &AppWindow, st: &mut AppState) {
    let ar = st.ar();
    let t = st.t();
    let own = st.processes.iter().find(|p| p.pid == std::process::id());
    let body = format!(
        "{}\n{}: {} • {}: {} • {}: {}\n{}: {} • elevated: {}\n{}",
        if ar {
            "اللغة / Language — معدل التحديث — تصدير تقرير بمعاينة — إظهار HUD — مسح السجل (بتأكيد)."
        } else {
            "Language — refresh rate — export report with preview — show HUD — clear history (with confirmation)."
        },
        if ar {
            "استهلاك التطبيق نفسه"
        } else {
            "This app itself"
        },
        own.map(|p| format!(
            "CPU {:.1}% • RAM {}",
            p.cpu_percent,
            fmt_bytes(p.memory_bytes)
        ))
        .unwrap_or_else(|| t.unavailable.to_string()),
        if ar {
            "حجم قاعدة البيانات"
        } else {
            "Database size"
        },
        fmt_bytes(st.store.db_size_bytes()),
        if ar { "الاحتفاظ" } else { "Retention" },
        if ar {
            "٢٠٠٠ حدث / ٣٠ يومًا"
        } else {
            "2000 events / 30 days"
        },
        if ar { "الخصوصية" } else { "Privacy" },
        if ar {
            "كل شيء محلي في SQLite، لا رفع لأي خادم، وسطر الأوامر لا يُسجل"
        } else {
            "everything local in SQLite, nothing uploaded, command lines are not recorded"
        },
        otm_platform::is_elevated(),
        if ar {
            "الأزرار أسفل: لغة، تحديث، معاينة تصدير، HUD، مسح."
        } else {
            "Buttons below: language, refresh, export preview, HUD, clear."
        }
    );
    ui.set_page_title(t.nav[10].into());
    ui.set_settings_body(body.into());
}

// ---------------------------------------------------------------- actions

pub fn proc_action(ui: &AppWindow, st: &mut AppState, action: &str) {
    let ar = st.ar();
    if action == "launch" {
        let path = ui.get_launch_path().to_string();
        if path.trim().is_empty() {
            st.status = if ar {
                "اكتب مسار البرنامج أولًا."
            } else {
                "Type the program path first."
            }
            .into();
            return;
        }
        st.status = match otm_platform::launch_program(path.trim(), "") {
            Ok(pid) => {
                st.log_action(
                    pid,
                    path.trim(),
                    "launch",
                    "",
                    &pid.to_string(),
                    "launch",
                    "launched",
                    "user request",
                    "ok",
                );
                format!(
                    "{} PID {}",
                    if ar {
                        "تم التشغيل"
                    } else {
                        "Launched"
                    },
                    pid
                )
            }
            Err(e) => e.0,
        };
        return;
    }
    let Some(pid) = st.selected_pid else { return };
    let Some(proc_) = st.processes.iter().find(|p| p.pid == pid).cloned() else {
        st.status = if ar {
            "العملية انتهت بالفعل."
        } else {
            "That process already ended."
        }
        .into();
        return;
    };
    match action {
        "end" | "end-tree" => {
            let kids = if action == "end-tree" {
                descendants_of(st, pid)
            } else {
                vec![]
            };
            st.confirm = Some(if action == "end-tree" {
                ConfirmKind::EndTree(pid, proc_.name.clone())
            } else {
                ConfirmKind::EndTask(pid, proc_.name.clone())
            });
            ui.set_confirm_title(
                format!(
                    "{} {} (PID {})?",
                    if ar { "إنهاء" } else { "End" },
                    proc_.name,
                    pid
                )
                .into(),
            );
            ui.set_confirm_body(if kids.is_empty() {
                if ar { "سنطلب الإغلاق الطبيعي أولًا إن كان للبرنامج نافذة، ثم ننهيه بعد مهلة قصيرة إن لم يستجب. أي عمل غير محفوظ داخل البرنامج سيضيع." }
                else { "We first ask the program to close normally if it has a window, then end it after a short wait if it does not respond. Unsaved work inside it will be lost." }
                .to_string()
            } else {
                format!("{}: {}", if ar { "سيُنهى أيضًا" } else { "These will also end" },
                    kids.iter().map(|(id, n)| format!("{} ({})", n, id))
                        .collect::<Vec<_>>().join(", "))
            }.into());
            ui.set_confirm_visible(true);
        }
        "priority" => {
            let current = otm_platform::get_priority(pid).unwrap_or(PriorityClass::Normal);
            let next = priority_cycle(current);
            st.status = match otm_platform::set_priority(pid, &proc_.name, next) {
                Ok(before) => {
                    st.restore
                        .push((pid, proc_.name.clone(), "priority".into(), before.clone()));
                    st.log_action(
                        pid,
                        &proc_.name,
                        "priority",
                        &before,
                        next.as_str(),
                        next.as_str(),
                        next.as_str(),
                        "user request",
                        "ok",
                    );
                    format!("{}: {} → {}", proc_.name, before, next.as_str())
                }
                Err(e) => e.0,
            };
        }
        "affinity" => {
            // Toggle between all cores and first half — explicit, reversible,
            // previous mask logged and restorable.
            let cores = st
                .snapshot
                .as_ref()
                .map(|s| s.cpu_threads_logical)
                .unwrap_or(1);
            let all: u64 = if cores >= 64 {
                u64::MAX
            } else {
                (1u64 << cores) - 1
            };
            let half: u64 = if cores <= 1 {
                1
            } else {
                (1u64 << (cores / 2)) - 1
            };
            let current = otm_platform::get_affinity(pid).unwrap_or(all);
            let next = if current == all { half } else { all };
            st.status = match otm_platform::set_affinity(pid, &proc_.name, next) {
                Ok(before) => {
                    st.restore.push((
                        pid,
                        proc_.name.clone(),
                        "affinity".into(),
                        format!("{:#x}", before),
                    ));
                    st.log_action(
                        pid,
                        &proc_.name,
                        "affinity",
                        &format!("{:#x}", before),
                        &format!("{:#x}", next),
                        &format!("{:#x}", next),
                        &format!("{:#x}", next),
                        "user request",
                        "ok",
                    );
                    format!("{} affinity {:#x} → {:#x}", proc_.name, before, next)
                }
                Err(e) => e.0,
            };
        }
        "suspend" | "resume" => {
            let result = if action == "suspend" {
                otm_platform::suspend_process(pid, &proc_.name)
            } else {
                otm_platform::resume_process(pid, &proc_.name)
            };
            st.status = match result {
                Ok(()) => {
                    st.log_action(
                        pid,
                        &proc_.name,
                        action,
                        "",
                        "",
                        action,
                        action,
                        "user request",
                        "ok",
                    );
                    format!(
                        "{} {}",
                        proc_.name,
                        if action == "suspend" {
                            if ar {
                                "تم تعليقها — لن تعمل حتى تستأنفها"
                            } else {
                                "suspended — it will not run until resumed"
                            }
                        } else if ar {
                            "تم استئنافها"
                        } else {
                            "resumed"
                        }
                    )
                }
                Err(e) => e.0,
            };
        }
        "location" | "properties" => {
            st.status = match &proc_.exe_path {
                Some(path) => {
                    let r = if action == "location" {
                        otm_platform::open_file_location(path)
                    } else {
                        otm_platform::open_file_properties(path)
                    };
                    match r {
                        Ok(()) => path.clone(),
                        Err(e) => e.0,
                    }
                }
                None => if ar {
                    "مسار الملف غير متاح لهذه العملية (صلاحيات)."
                } else {
                    "File path unavailable for this process (permissions)."
                }
                .into(),
            };
        }
        "copy-pid" => {
            st.status = match copy_to_clipboard(&pid.to_string()) {
                Ok(()) => format!("PID {} {}", pid, if ar { "نُسخ" } else { "copied" }),
                Err(e) => e,
            };
        }
        "copy-path" => {
            st.status = match &proc_.exe_path {
                Some(path) => match copy_to_clipboard(path) {
                    Ok(()) => if ar {
                        "نُسخ المسار"
                    } else {
                        "Path copied"
                    }
                    .into(),
                    Err(e) => e,
                },
                None => if ar {
                    "لا مسار متاح للنسخ."
                } else {
                    "No path available to copy."
                }
                .into(),
            };
        }
        "search-web" => {
            let q = proc_.name.replace(' ', "+");
            st.status = match open_url(&format!("https://www.google.com/search?q={}+process", q)) {
                Ok(()) => if ar {
                    "فتحنا البحث في متصفحك."
                } else {
                    "Opened search in your browser."
                }
                .into(),
                Err(e) => e,
            };
        }
        _ => {}
    }
    refresh_processes(ui, st);
}

pub fn confirm_yes(ui: &AppWindow, st: &mut AppState) {
    let ar = st.ar();
    let Some(kind) = st.confirm.take() else {
        return;
    };
    match kind {
        ConfirmKind::EndTask(pid, name) => {
            // Graceful first when the program has a window; force after a
            // short wait only if it is still alive.
            match otm_platform::request_graceful_close(pid) {
                Ok(windows) if windows > 0 => {
                    st.status = format!("{} {}…", if ar { "طلبنا إغلاق" } else { "Asked" }, name);
                    st.log_action(
                        pid,
                        &name,
                        "end_task",
                        "running",
                        "close_requested",
                        "end",
                        "graceful_request",
                        "user confirmed",
                        "pending",
                    );
                    let name2 = name.clone();
                    std::thread::spawn(move || {
                        std::thread::sleep(std::time::Duration::from_secs(3));
                        if otm_platform::get_priority(pid).is_ok() {
                            let _ = otm_platform::terminate_process(pid, &name2);
                        }
                    });
                }
                _ => {
                    st.status = match otm_platform::terminate_process(pid, &name) {
                        Ok(()) => {
                            st.log_action(
                                pid,
                                &name,
                                "end_task",
                                "running",
                                "ended",
                                "end",
                                "terminated",
                                "user confirmed",
                                "ok",
                            );
                            format!("{} {}", name, if ar { "انتهت" } else { "ended" })
                        }
                        Err(e) => {
                            st.log_action(
                                pid,
                                &name,
                                "end_task",
                                "running",
                                "running",
                                "end",
                                "refused",
                                "user confirmed",
                                &e.0,
                            );
                            e.0
                        }
                    };
                }
            }
        }
        ConfirmKind::EndTree(pid, name) => {
            let mut targets = descendants_of(st, pid);
            targets.push((pid, name.clone()));
            st.status = match otm_platform::terminate_tree(&targets) {
                Ok(n) => {
                    st.log_action(
                        pid,
                        &name,
                        "end_tree",
                        "running",
                        "ended",
                        &format!("{} processes", targets.len()),
                        &format!("{} ended", n),
                        "user confirmed",
                        "ok",
                    );
                    format!(
                        "{} {} {}",
                        if ar { "انتهت" } else { "Ended" },
                        n,
                        if ar { "عملية" } else { "processes" }
                    )
                }
                Err(e) => e.0,
            };
        }
        ConfirmKind::ServiceStart(name) => {
            st.status = match otm_platform::start_service(&name) {
                Ok(()) => {
                    st.log_action(
                        0,
                        &name,
                        "service_start",
                        "stopped",
                        "running",
                        "start",
                        "started",
                        "user confirmed",
                        "ok",
                    );
                    st.services_cache.clear();
                    format!("{} {}", name, if ar { "بدأت" } else { "started" })
                }
                Err(e) => e.0,
            };
        }
        ConfirmKind::ServiceStop(name) => {
            st.status = match otm_platform::stop_service(&name) {
                Ok(()) => {
                    st.log_action(
                        0,
                        &name,
                        "service_stop",
                        "running",
                        "stopped",
                        "stop",
                        "stopped",
                        "user confirmed",
                        "ok",
                    );
                    st.services_cache.clear();
                    format!("{} {}", name, if ar { "توقفت" } else { "stopped" })
                }
                Err(e) => e.0,
            };
        }
        ConfirmKind::ClearHistory => {
            st.status = match st.store.clear_history() {
                Ok(()) => if ar {
                    "تم مسح السجل. الإعدادات والقواعد والملفات باقية."
                } else {
                    "History cleared. Settings, rules and profiles kept."
                }
                .into(),
                Err(e) => e.to_string(),
            };
        }
    }
    refresh_page(ui, st);
}

pub fn page_action(ui: &AppWindow, hud: Option<&HudWindow>, st: &mut AppState, idx: i32) {
    let ar = st.ar();
    match st.page {
        2 => {
            st.perf_tab = idx.max(0) as usize;
        }
        4 => {
            if idx == 2 {
                st.startup_cache.clear();
            }
            if (idx == 0 || idx == 1) && st.page_selected >= 0 {
                if let Some(entry) = st.startup_cache.get(st.page_selected as usize).cloned() {
                    let enable = idx == 0;
                    st.status = match otm_platform::set_startup_enabled(&entry, enable) {
                        Ok(before) => {
                            st.log_action(
                                0,
                                &entry.name,
                                "startup",
                                &before.to_string(),
                                &enable.to_string(),
                                &enable.to_string(),
                                &enable.to_string(),
                                "user request",
                                "ok",
                            );
                            st.startup_cache.clear();
                            format!(
                                "{} → {}",
                                entry.name,
                                if enable {
                                    if ar {
                                        "مفعّل"
                                    } else {
                                        "enabled"
                                    }
                                } else if ar {
                                    "معطّل"
                                } else {
                                    "disabled"
                                }
                            )
                        }
                        Err(e) => e.0,
                    };
                }
            }
        }
        6 => {
            if idx == 2 {
                st.services_cache.clear();
            }
            if (idx == 0 || idx == 1) && st.page_selected >= 0 {
                if let Some(svc) = st.services_cache.get(st.page_selected as usize).cloned() {
                    if otm_platform::is_protected_service(&svc.name) {
                        st.status = if ar {
                            "خدمة أساسية/أمنية محمية — لا نغيرها من هنا."
                        } else {
                            "Core/security service is protected — not changed from here."
                        }
                        .into();
                    } else {
                        st.confirm = Some(if idx == 0 {
                            ConfirmKind::ServiceStart(svc.name.clone())
                        } else {
                            ConfirmKind::ServiceStop(svc.name.clone())
                        });
                        ui.set_confirm_title(
                            format!(
                                "{} {}?",
                                if idx == 0 {
                                    if ar {
                                        "بدء"
                                    } else {
                                        "Start"
                                    }
                                } else if ar {
                                    "إيقاف"
                                } else {
                                    "Stop"
                                },
                                svc.display_name
                            )
                            .into(),
                        );
                        ui.set_confirm_body(if ar {
                            "قد تتأثر برامج تعتمد على هذه الخدمة، وقد تحتاج صلاحيات مسؤول. سنسجل الحالة السابقة."
                        } else {
                            "Programs depending on this service may be affected, and administrator rights may be required. The previous state is logged."
                        }.into());
                        ui.set_confirm_visible(true);
                    }
                }
            }
        }
        7 => hud_action(hud, st, idx),
        8 => rules_action(st, idx),
        9 => match idx {
            0 => {
                st.export_preview = st.store.export_report_json(false);
                st.status = if ar {
                    "دي معاينة ما سيُصدَّر — لم يُكتب أي ملف بعد."
                } else {
                    "This is a preview of the export — no file written yet."
                }
                .into();
            }
            1 => {
                st.confirm = Some(ConfirmKind::ClearHistory);
                ui.set_confirm_title(
                    if ar {
                        "مسح سجل المشاكل والتطبيقات؟"
                    } else {
                        "Clear problem and app history?"
                    }
                    .into(),
                );
                ui.set_confirm_body(
                    if ar {
                        "لا يمكن التراجع. الإعدادات والقواعد والملفات لن تُمس."
                    } else {
                        "This cannot be undone. Settings, rules and profiles stay."
                    }
                    .into(),
                );
                ui.set_confirm_visible(true);
            }
            _ => {}
        },
        _ => {}
    }
    refresh_page(ui, st);
}

fn hud_action(hud: Option<&HudWindow>, st: &mut AppState, idx: i32) {
    let ar = st.ar();
    match idx {
        0 => {
            st.hud_visible = !st.hud_visible;
            if let Some(hud) = hud {
                if st.hud_visible {
                    let _ = hud.show();
                    apply_click_through(st);
                } else {
                    let _ = hud.hide();
                }
            }
            st.status = if st.hud_visible {
                if ar {
                    "HUD ظاهر فوق النوافذ."
                } else {
                    "HUD shown above windows."
                }
                .into()
            } else if ar {
                "HUD مخفي."
            } else {
                "HUD hidden."
            }
            .into();
        }
        1 => {
            let target = st.page_input.trim().to_string();
            if target.is_empty() {
                st.status = if ar {
                    "اكتب اسم ملف اللعبة أولًا (مثل game.exe)."
                } else {
                    "Type the game exe name first (e.g. game.exe)."
                }
                .into();
                return;
            }
            if let Some(mut old) = st.presentmon.take() {
                old.stop();
            }
            st.fps_tracker = otm_hud::FpsTracker::new(Some(target.clone()));
            match PresentMonRunner::spawn(&target) {
                Ok(runner) => {
                    st.presentmon = Some(runner);
                    st.fps_tracker.set_state(FpsState::Active);
                    st.status = format!(
                        "{} {}",
                        if ar {
                            "القياس يعمل على"
                        } else {
                            "Measuring"
                        },
                        target
                    );
                    st.log_action(
                        0,
                        &target,
                        "hud_measure",
                        "",
                        "active",
                        "measure",
                        "active",
                        "user request",
                        "ok",
                    );
                }
                Err(e) => {
                    st.fps_tracker
                        .set_state(if e.contains("not found") || e.contains("missing") {
                            FpsState::PresentMonMissing
                        } else if e.to_lowercase().contains("access")
                            || e.to_lowercase().contains("permission")
                        {
                            FpsState::PermissionRequired(e.clone())
                        } else {
                            FpsState::Unsupported(e.clone())
                        });
                    st.status = e;
                }
            }
        }
        2 => {
            if let Some(mut runner) = st.presentmon.take() {
                runner.stop();
            }
            st.fps_tracker.set_state(FpsState::GameNotDetected);
            st.status = if ar {
                "توقف القياس."
            } else {
                "Measurement stopped."
            }
            .into();
        }
        3 => {
            st.hud_config.click_through = !st.hud_config.click_through;
            apply_click_through(st);
            st.status = format!("click-through: {}", st.hud_config.click_through);
        }
        4 => {
            st.hud_config.opacity_percent = match st.hud_config.opacity_percent {
                90 => 70,
                70 => 50,
                50 => 100,
                _ => 90,
            };
            st.status = format!(
                "{} {}%",
                if ar { "الشفافية" } else { "Opacity" },
                st.hud_config.opacity_percent
            );
        }
        _ => {}
    }
}

/// Click-through needs the HUD window handle. On Windows we find it by its
/// title and set WS_EX_TRANSPARENT through the platform layer; elsewhere
/// the state is reported honestly instead of pretending.
fn apply_click_through(st: &mut AppState) {
    #[cfg(windows)]
    {
        match otm_platform::find_window_by_title("ONYX HUD") {
            Ok(hwnd) => {
                if let Err(e) =
                    otm_platform::set_hud_click_through(hwnd, st.hud_config.click_through)
                {
                    st.status = e.0;
                }
            }
            Err(e) => st.status = e.0,
        }
    }
    #[cfg(not(windows))]
    {
        st.status = format!(
            "click-through={} (applies on Windows; this build cannot set it here)",
            st.hud_config.click_through
        );
    }
}

fn rules_action(st: &mut AppState, idx: i32) {
    let ar = st.ar();
    let rules = st.store.list_rules().unwrap_or_default();
    match idx {
        0 => {
            let exe = st.page_input.trim().to_lowercase();
            let mut parts = st.page_input2.split(',').map(|s| s.trim().to_string());
            let cpu: Option<u32> = parts.next().and_then(|v| v.parse().ok());
            let mem_mb: Option<u64> = parts.next().and_then(|v| v.parse().ok());
            let active = st
                .store
                .list_profiles()
                .unwrap_or_default()
                .into_iter()
                .find(|p| p.active);
            let rule = Rule {
                id: 0,
                exe_name: exe.clone(),
                enabled: true,
                priority: None,
                affinity_mask: None,
                cpu_rate_percent: cpu,
                memory_limit_bytes: mem_mb.map(|mb| mb * 1024 * 1024),
                profile_id: active.map(|p| p.id),
            };
            st.status = match rule.validate() {
                Ok(()) => match st.store.upsert_rule(&rule) {
                    Ok(id) => format!(
                        "{} #{} {}",
                        if ar {
                            "أُضيفت قاعدة"
                        } else {
                            "Rule added"
                        },
                        id,
                        exe
                    ),
                    Err(e) => e.to_string(),
                },
                Err(e) => e,
            };
        }
        1 => {
            if let Some(rule) = rules.get(st.page_selected.max(0) as usize) {
                let _ = st.store.set_rule_enabled(rule.id, !rule.enabled);
                st.applied_rules.retain(|(rid, _)| *rid != rule.id);
                st.status = format!("{} → {}", rule.exe_name, !rule.enabled);
            }
        }
        2 => {
            if let Some(rule) = rules.get(st.page_selected.max(0) as usize) {
                let _ = st.store.delete_rule(rule.id);
                st.status = format!(
                    "{} {}",
                    if ar {
                        "حُذفت قاعدة"
                    } else {
                        "Deleted rule"
                    },
                    rule.exe_name
                );
            }
        }
        3 => {
            let profiles = st.store.list_profiles().unwrap_or_default();
            if !profiles.is_empty() {
                let current = profiles.iter().position(|p| p.active).unwrap_or(0);
                let next = &profiles[(current + 1) % profiles.len()];
                let _ = st.store.set_active_profile(next.id);
                st.applied_rules.clear();
                st.log_action(
                    0,
                    &next.name,
                    "profile",
                    "",
                    &next.name,
                    &next.name,
                    &next.name,
                    "user request",
                    "ok",
                );
                st.status = format!(
                    "{}: {}",
                    if ar {
                        "الملف النشط"
                    } else {
                        "Active profile"
                    },
                    next.name
                );
            }
        }
        4 => {
            // Launch the exe named in the input under a Job with the limits
            // typed in input2 — the reliable path for hard limits.
            let exe = st.page_input.trim().to_string();
            let mut parts = st.page_input2.split(',').map(|s| s.trim().to_string());
            let cpu: Option<u32> = parts.next().and_then(|v| v.parse().ok());
            let mem_mb: Option<u64> = parts.next().and_then(|v| v.parse().ok());
            st.status = match otm_platform::create_job(cpu, mem_mb.map(|mb| mb * 1024 * 1024)) {
                Ok(job) => match otm_platform::launch_under_job(&exe, "", &job) {
                    Ok(pid) => {
                        let applied = otm_platform::query_job_limits(&job)
                            .map(|l| {
                                format!(
                                    "CPU {:?} RAM {:?}",
                                    l.cpu_rate_percent, l.memory_limit_bytes
                                )
                            })
                            .unwrap_or_else(|e| e.0);
                        st.log_action(
                            pid,
                            &exe,
                            "job_launch",
                            "",
                            &applied,
                            &format!("CPU {:?} RAM {:?}MB", cpu, mem_mb),
                            &applied,
                            "user request",
                            "ok",
                        );
                        // Keep the job alive for the app's lifetime by leaking
                        // the handle intentionally: dropping it would not kill
                        // the process, but limits must stay enforceable.
                        std::mem::forget(job);
                        format!(
                            "{} PID {} — {}: {}",
                            if ar {
                                "تم التشغيل تحت Job"
                            } else {
                                "Launched under Job"
                            },
                            pid,
                            if ar {
                                "المطبق فعلًا"
                            } else {
                                "actually applied"
                            },
                            applied
                        )
                    }
                    Err(e) => e.0,
                },
                Err(e) => e.0,
            };
        }
        _ => {}
    }
}

pub fn settings_action(
    ui: &AppWindow,
    hud: Option<&HudWindow>,
    st: &mut AppState,
    action: &str,
    interval: &AtomicU64,
) {
    let ar = st.ar();
    match action {
        "language" => {
            st.lang = if ar { Lang::En } else { Lang::Ar };
            let _ = st
                .store
                .set_setting("language", if st.ar() { "ar" } else { "en" });
            crate::apply_language(ui, st);
        }
        "refresh" => {
            let next = match interval.load(Ordering::Relaxed) {
                1000 => 2000,
                2000 => 5000,
                _ => 1000,
            };
            interval.store(next, Ordering::Relaxed);
            let _ = st.store.set_setting("refresh_ms", &next.to_string());
            st.status = format!(
                "{} {}ms",
                if ar {
                    "معدل التحديث"
                } else {
                    "Refresh"
                },
                next
            );
        }
        "export" => {
            st.export_preview = st.store.export_report_json(false);
            st.page = 9;
            ui.set_page(9);
            st.status = if ar {
                "معاينة التصدير في صفحة سجل المشاكل — لا ملف كُتب بعد."
            } else {
                "Export preview is on the Problem Log page — no file written yet."
            }
            .into();
        }
        "hud" => {
            st.page = 7;
            ui.set_page(7);
            let _ = hud;
        }
        "clear-history" => {
            st.confirm = Some(ConfirmKind::ClearHistory);
            ui.set_confirm_title(
                if ar {
                    "مسح السجل كله؟"
                } else {
                    "Clear all history?"
                }
                .into(),
            );
            ui.set_confirm_body(
                if ar {
                    "أحداث وسجل تطبيقات وإجراءات. الإعدادات والقواعد باقية."
                } else {
                    "Events, app history and actions. Settings and rules stay."
                }
                .into(),
            );
            ui.set_confirm_visible(true);
        }
        _ => {}
    }
    refresh_page(ui, st);
}

/// Apply enabled rules of the active profile to matching processes, and
/// auto-activate a profile whose trigger exe appeared. Every application
/// is logged requested-vs-applied; failures keep their Windows reason.
pub fn apply_rules_and_profiles(st: &mut AppState, procs: &[ProcessInfo]) {
    // Profile trigger
    let profiles = st.store.list_profiles().unwrap_or_default();
    for profile in &profiles {
        if profile.active {
            continue;
        }
        if let Some(trigger) = &profile.trigger_exe {
            if procs.iter().any(|p| p.name.eq_ignore_ascii_case(trigger)) {
                let _ = st.store.set_active_profile(profile.id);
                st.applied_rules.clear();
                st.log_action(
                    0,
                    trigger,
                    "profile_auto",
                    "",
                    &profile.name,
                    &profile.name,
                    &profile.name,
                    "trigger process started",
                    "ok",
                );
                st.status = format!("{}: {}", profile.name, trigger);
                break;
            }
        }
    }
    let active_id = profiles.iter().find(|p| p.active).map(|p| p.id);
    let active_kind = profiles.iter().find(|p| p.active).map(|p| p.kind);
    if active_kind == Some(ProfileKind::Balanced) {
        return; // Balanced changes nothing by itself.
    }
    let rules = st.store.list_rules().unwrap_or_default();
    for rule in rules
        .iter()
        .filter(|r| r.enabled && (r.profile_id.is_none() || r.profile_id == active_id))
    {
        for proc_ in procs.iter().filter(|p| rule.matches(&p.name)) {
            if proc_.protected || st.applied_rules.contains(&(rule.id, proc_.pid)) {
                continue;
            }
            st.applied_rules.insert((rule.id, proc_.pid));
            if let Some(priority) = rule.priority {
                match otm_platform::set_priority(proc_.pid, &proc_.name, priority) {
                    Ok(before) => {
                        st.restore.push((
                            proc_.pid,
                            proc_.name.clone(),
                            "priority".into(),
                            before.clone(),
                        ));
                        st.log_action(
                            proc_.pid,
                            &proc_.name,
                            "priority",
                            &before,
                            priority.as_str(),
                            priority.as_str(),
                            priority.as_str(),
                            "rule",
                            "ok",
                        );
                    }
                    Err(e) => st.log_action(
                        proc_.pid,
                        &proc_.name,
                        "priority",
                        "",
                        "",
                        priority.as_str(),
                        "refused",
                        "rule",
                        &e.0,
                    ),
                }
            }
            if let Some(mask) = rule.affinity_mask {
                match otm_platform::set_affinity(proc_.pid, &proc_.name, mask) {
                    Ok(before) => {
                        st.restore.push((
                            proc_.pid,
                            proc_.name.clone(),
                            "affinity".into(),
                            format!("{:#x}", before),
                        ));
                        st.log_action(
                            proc_.pid,
                            &proc_.name,
                            "affinity",
                            &format!("{:#x}", before),
                            &format!("{:#x}", mask),
                            &format!("{:#x}", mask),
                            &format!("{:#x}", mask),
                            "rule",
                            "ok",
                        );
                    }
                    Err(e) => st.log_action(
                        proc_.pid,
                        &proc_.name,
                        "affinity",
                        "",
                        "",
                        &format!("{:#x}", mask),
                        "refused",
                        "rule",
                        &e.0,
                    ),
                }
            }
            if rule.cpu_rate_percent.is_some() || rule.memory_limit_bytes.is_some() {
                // Hard limits on an already-running process only work if
                // Windows lets us assign it to a job. Report honestly.
                let requested = format!(
                    "CPU {:?}% RAM {:?}",
                    rule.cpu_rate_percent, rule.memory_limit_bytes
                );
                match otm_platform::create_job(rule.cpu_rate_percent, rule.memory_limit_bytes) {
                    Ok(job) => match otm_platform::assign_process(&job, proc_.pid, &proc_.name) {
                        Ok(()) => {
                            let applied = otm_platform::query_job_limits(&job)
                                .map(|l| {
                                    format!(
                                        "CPU {:?}% RAM {:?}",
                                        l.cpu_rate_percent, l.memory_limit_bytes
                                    )
                                })
                                .unwrap_or_else(|e| e.0);
                            st.log_action(
                                proc_.pid,
                                &proc_.name,
                                "job_limit",
                                "",
                                &applied,
                                &requested,
                                &applied,
                                "rule",
                                "ok",
                            );
                            std::mem::forget(job);
                        }
                        Err(e) => st.log_action(
                            proc_.pid,
                            &proc_.name,
                            "job_limit",
                            "",
                            "",
                            &requested,
                            "not applied — relaunch under Job from Rules page",
                            "rule",
                            &e.0,
                        ),
                    },
                    Err(e) => st.log_action(
                        proc_.pid,
                        &proc_.name,
                        "job_limit",
                        "",
                        "",
                        &requested,
                        "not applied",
                        "rule",
                        &e.0,
                    ),
                }
            }
        }
    }
    let _ = now_ms();
}
