//! Pages 2..10 content and all actions. Every button either performs the
//! real action through otm-platform / otm-store or reports the exact
//! refusal. Requested vs applied is always shown for limits.
use crate::i18n::{fmt_bytes, fmt_rate, humanize_line, humanize_reason, ltr, Lang};
use crate::{
    copy_to_clipboard, descendants_of, now_ms, open_url, priority_cycle, refresh_processes,
    AppState, AppWindow, ChipItem, ConfirmKind, DetailRow, HudWindow, PerfItem, Row,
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
    // Detail card: full untruncated fields of the selected row, or a
    // real count summary prompting selection. Fills few-row pages.
    let detail = match rows.iter().find(|r| r.selected) {
        Some(r) => format!("{}\n{}\n{}\n{}\n{}\n{}", r.a, r.b, r.c, r.d, r.e, r.f),
        None if !rows.is_empty() => {
            // Real summary content: every row's key fields, so a
            // few-row page is filled with data, not a framed void.
            let ar = title
                .chars()
                .any(|c| ('\u{0600}'..='\u{06FF}').contains(&c));
            let mut s = format!(
                "{} {} — {}",
                rows.len(),
                if ar {
                    "صفًا. اختر صفًا لعرض حقوله كاملة هنا من غير قص."
                } else {
                    "rows. Select a row to see its full untruncated fields here."
                },
                title
            );
            for r in rows.iter().take(14) {
                s.push_str(&format!("\n{} — {} — {}", r.a, r.b, r.c));
            }
            s
        }
        None => String::new(),
    };
    ui.set_page_detail(detail.into());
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

fn set_headers(ui: &AppWindow, labels: [&str; 6]) {
    let v: Vec<slint::SharedString> = labels.into_iter().map(|a| a.into()).collect();
    ui.set_page_headers(ModelRc::from(Rc::new(VecModel::from(v))));
}

/// User-facing error text: plain sentence first, technical code as a
/// small detail line. Raw platform English never headlines in Arabic.
fn err_text(ar: bool, raw: &str) -> String {
    humanize_line(if ar { Lang::Ar } else { Lang::En }, raw)
}

fn localize_state(ar: bool, raw: &str) -> String {
    let lower = raw.to_ascii_lowercase();
    let ar_text = match lower.as_str() {
        "running" | "active" => "يعمل",
        "stopped" => "متوقف",
        "start_pending" => "جارٍ البدء",
        "stop_pending" => "جارٍ الإيقاف",
        "paused" => "موقوف مؤقتًا",
        "automatic" => "تلقائي",
        "manual" => "يدوي",
        "disabled" => "معطّل",
        "boot" => "عند الإقلاع",
        "system" => "نظام",
        "connected" => "متصل",
        "disconnected" => "غير متصل",
        "idle" => "خامل",
        "sleep" | "sleeping" => "نائم",
        "disk sleep" | "uninterruptible" => "نوم قرص",
        "zombie" => "منتهٍ بانتظار الأب",
        "tracing stop" | "stopped (tracing)" => "متوقف للتتبع",
        _ => return raw.to_string(),
    };
    if ar {
        ar_text.to_string()
    } else {
        raw.to_string()
    }
}

/// Short complete phrase for a one-line card subtitle: the full
/// humanized sentence elides to "..." in a 240px component card
/// (Rawy P0), so cards get a phrase that fits whole.
fn short_reason(lang: Lang, raw: &str) -> String {
    let ar = lang == Lang::Ar;
    let lower = raw.to_ascii_lowercase();
    if lower.contains("windows") {
        if ar {
            "متاح على Windows فقط".into()
        } else {
            "Windows only".into()
        }
    } else if lower.contains("permission") || lower.contains("denied") {
        if ar {
            "الصلاحيات لا تسمح".into()
        } else {
            "No permission".into()
        }
    } else if lower.contains("not sampled") {
        if ar {
            "جارٍ جمع أول قراءة".into()
        } else {
            "Collecting first reading".into()
        }
    } else if ar {
        "غير متاح على هذا الجهاز".into()
    } else {
        "Not available here".into()
    }
}

pub fn fps_line(st: &AppState) -> String {
    let ar = st.ar();
    match st.fps_tracker.summary() {
        Some(s) => format!(
            "FPS {:.0} (avg) • {:.1} ms • 1% low {:.0} • {}",
            s.fps_average,
            s.frame_time_ms,
            s.fps_one_percent_low,
            st.fps_tracker.target_process().unwrap_or("—")
        ),
        None => {
            let (head, code) = match st.fps_tracker.state() {
                FpsState::Active => (
                    if ar {
                        "القياس يعمل، بانتظار أول إطارات…"
                    } else {
                        "Measuring, waiting for the first frames…"
                    },
                    "active",
                ),
                FpsState::GameNotDetected => (
                    if ar {
                        "لا لعبة مكتشفة بعد — شغّل اللعبة أو اكتب اسم ملفها في صفحة HUD وابدأ القياس."
                    } else {
                        "No game detected yet — start the game, or type its exe name on the HUD page and start measuring."
                    },
                    "game_not_detected",
                ),
                FpsState::PresentMonMissing => (
                    if ar {
                        "أداة قياس FPS (PresentMon) غير موجودة بجانب التطبيق."
                    } else {
                        "The FPS measurement tool (PresentMon) is not beside the app."
                    },
                    "presentmon_missing",
                ),
                FpsState::PermissionRequired(_) => (
                    if ar {
                        "قياس FPS يحتاج صلاحيات أعلى (مسؤول أو مجموعة Performance Log Users)."
                    } else {
                        "FPS measurement needs higher permissions (administrator or Performance Log Users)."
                    },
                    "permission_required",
                ),
                FpsState::Unsupported(_) => (
                    if ar {
                        "قياس FPS غير مدعوم على هذا النظام أو مسار الرسوميات."
                    } else {
                        "FPS measurement is not supported on this OS or graphics path."
                    },
                    "unsupported",
                ),
            };
            // Rawy P0: the raw state code (game_not_detected etc.)
            // never reaches the user; the plain sentence says it all.
            let _ = code;
            format!("FPS: {head}")
        }
    }
}

thread_local! {
    static APP_HISTORY_PERIOD: std::cell::RefCell<i64> = const { std::cell::RefCell::new(0) };
    static STARTUP_PENDING_DISABLE: std::cell::RefCell<Option<String>> =
        const { std::cell::RefCell::new(None) };
}

fn fmt_ago(ar: bool, secs: i64) -> String {
    let secs = secs.max(0);
    if secs < 120 {
        if ar {
            "الآن".into()
        } else {
            "just now".into()
        }
    } else if secs < 3600 {
        format!("{} {}", secs / 60, if ar { "دقيقة" } else { "min ago" })
    } else if secs < 86400 {
        format!("{} {}", secs / 3600, if ar { "ساعة" } else { "h ago" })
    } else {
        format!("{} {}", secs / 86400, if ar { "يوم" } else { "d ago" })
    }
}

pub fn refresh_page(ui: &AppWindow, st: &mut AppState) {
    let ar = st.ar();
    let t = st.t();
    match st.page {
        2 => performance_page(ui, st),
        3 => {
            let period = APP_HISTORY_PERIOD.with(|v| *v.borrow());
            let query = st.page_input.trim().to_ascii_lowercase();
            let now_s = now_ms() / 1000;
            let history: Vec<_> = st
                .store
                .list_app_history()
                .unwrap_or_default()
                .into_iter()
                .filter(|h| query.is_empty() || h.exe_name.to_ascii_lowercase().contains(&query))
                .filter(|h| period == 0 || h.last_seen_unix >= now_s - period)
                .collect();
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
                        &format!(
                            "{} {}",
                            if ar { "آخر ظهور" } else { "last seen" },
                            fmt_ago(ar, now_s - h.last_seen_unix)
                        ),
                        &format!(
                            "{} {}",
                            if ar { "أول ظهور" } else { "first seen" },
                            fmt_ago(ar, now_s - h.first_seen_unix)
                        ),
                        i as i32,
                        st.page_selected == i as i32,
                        false,
                    )
                })
                .collect();
            set_headers(
                ui,
                if ar {
                    [
                        "التطبيق",
                        "زمن المعالج",
                        "مرات البدء",
                        "الشبكة",
                        "آخر ظهور",
                        "أول ظهور",
                    ]
                } else {
                    [
                        "App",
                        "CPU time",
                        "Launches",
                        "Network",
                        "Last seen",
                        "First seen",
                    ]
                },
            );
            set_page(
                ui,
                t.nav[3],
                if ar {
                    "سجل منذ أول تفعيل لهذه الميزة على هذا الجهاز — لا يشمل ما قبل تثبيت التطبيق. شبكة كل تطبيق لا تُجمع (تحتاج ETW بصلاحيات مرتفعة) فتظهر «غير مُجمعة» بدل رقم مخترع. الناشر غير مقروء من ملفات البرامج حاليًا."
                } else {
                    "History since this feature was first enabled on this device — it does not cover time before the app was installed. Per-app network is not collected (needs elevated ETW), shown as such instead of an invented number. Publisher is not read from program files yet."
                },
                "",
                rows,
                if history.is_empty() {
                    if ar {
                        "لا سجل مطابق — الجمع بدأ الآن وسيظهر هنا مع الاستخدام، أو امسح البحث/الفترة."
                    } else {
                        "No matching history — collection just started and will appear here, or clear the search/period."
                    }
                } else {
                    ""
                },
                vec![
                    if ar { "تحديث" } else { "Refresh" },
                    match (ar, period) {
                        (true, 0) => "الفترة: الكل",
                        (true, 86400) => "الفترة: آخر يوم",
                        (true, _) => "الفترة: آخر أسبوع",
                        (false, 0) => "Period: all",
                        (false, 86400) => "Period: last day",
                        (false, _) => "Period: last week",
                    },
                ],
                if ar {
                    "ابحث باسم التطبيق"
                } else {
                    "Search by app name"
                },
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
                            &err_text(ar, &e.0),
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
                        // ●/○/？ prefix: مفعّل and معطّل differ by one
                        // letter and were misread as all-disabled on the
                        // device screenshot (Rawy review).
                        match (e.enabled, ar) {
                            (Some(true), true) => "● مفعّل",
                            (Some(true), false) => "● Enabled",
                            (Some(false), true) => "○ معطّل",
                            (Some(false), false) => "○ Disabled",
                            (None, true) => "؟ غير مؤكد",
                            (None, false) => "? Unknown",
                        },
                        &e.source,
                        e.publisher.as_deref().unwrap_or(if ar {
                            "غير معروف"
                        } else {
                            "unknown"
                        }),
                        &e.command,
                        e.state_detail.as_deref().unwrap_or(if ar {
                            "غير مقاس"
                        } else {
                            "not measured"
                        }),
                        i as i32,
                        st.page_selected == i as i32,
                        e.enabled == Some(false),
                    )
                })
                .collect();
            set_headers(
                ui,
                if ar {
                    ["الاسم", "الحالة", "المصدر", "الناشر", "الأمر", "تأثير البدء"]
                } else {
                    [
                        "Name",
                        "State",
                        "Source",
                        "Publisher",
                        "Command",
                        "Startup impact",
                    ]
                },
            );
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
                            &err_text(ar, &e.0),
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
                        &localize_state(ar, &u.state),
                        &format!("{:.1}%", cpu),
                        &fmt_bytes(mem),
                        &format!("{} {}", mine.len(), if ar { "عملية" } else { "processes" }),
                        i as i32,
                        st.page_selected == i as i32,
                        false,
                    )
                })
                .collect();
            set_headers(
                ui,
                if ar {
                    [
                        "المستخدم",
                        "الجلسة",
                        "الحالة",
                        "المعالج",
                        "الذاكرة",
                        "العمليات",
                    ]
                } else {
                    ["User", "Session", "State", "CPU", "Memory", "Processes"]
                },
            );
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
                            &err_text(ar, &e.0),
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
            let svc_query = st.page_input.trim().to_ascii_lowercase();
            let rows: Vec<Row> = st
                .services_cache
                .iter()
                .enumerate()
                .filter(|(_, s)| {
                    svc_query.is_empty()
                        || s.name.to_ascii_lowercase().contains(&svc_query)
                        || s.display_name.to_ascii_lowercase().contains(&svc_query)
                })
                .map(|(i, s)| {
                    row(
                        &s.display_name,
                        &localize_state(ar, &s.state),
                        &localize_state(ar, &s.start_type),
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
            set_headers(
                ui,
                if ar {
                    [
                        "الاسم",
                        "الحالة",
                        "نوع البدء",
                        "اسم الخدمة",
                        "PID",
                        "الحماية",
                    ]
                } else {
                    [
                        "Name",
                        "State",
                        "Start type",
                        "Service name",
                        "PID",
                        "Protection",
                    ]
                },
            );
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
                if ar {
                    "ابحث باسم الخدمة"
                } else {
                    "Search services"
                },
                "",
            );
        }
        7 => {
            let cfg = &st.hud_config;
            let mark = |on: bool| if on { "✓" } else { "○" };
            let elements = format!(
                "{}: {} FPS • {} {} • {} {} • {} GPU • {} {} • {} {}",
                if ar {
                    "العناصر الظاهرة"
                } else {
                    "Shown elements"
                },
                mark(cfg.show_fps),
                mark(cfg.show_cpu),
                if ar { "معالج" } else { "CPU" },
                mark(cfg.show_ram),
                if ar { "ذاكرة" } else { "RAM" },
                mark(cfg.show_gpu),
                mark(cfg.show_network),
                if ar { "شبكة" } else { "Network" },
                mark(cfg.show_disk),
                if ar { "قرص" } else { "Disk" },
            );
            let _ = &elements;
            let body = format!(
                "{}\n{}",
                fps_line(st),
                if ar {
                    "قياس FPS من PresentMon (ETW) بدون حقن في اللعبة. بعض ألعاب Exclusive Fullscreen أو Anti-Cheat قد تمنع ظهور النافذة أو القياس — لن نحاول الالتفاف."
                } else {
                    "FPS comes from PresentMon (ETW), no injection into the game. Some Exclusive Fullscreen or anti-cheat titles may block the overlay or measurement — we do not work around that."
                }
            );
            ui.set_hud_preview_line(
                match st.fps_tracker.summary() {
                    Some(sample) => format!("FPS: {:.0}", sample.fps_average),
                    None => {
                        if ar {
                            "\u{2066}FPS\u{2069}: لا لعبة بعد".to_string()
                        } else {
                            "FPS: no game yet".to_string()
                        }
                    }
                }
                .into(),
            );
            ui.set_hud_preview_sub(
                format!(
                    "{}: {} • {} {}% • {} {}px",
                    if ar { "الهدف" } else { "Target" },
                    st.fps_tracker.target_process().unwrap_or("—"),
                    if ar { "الشفافية" } else { "Opacity" },
                    cfg.opacity_percent,
                    if ar { "الخط" } else { "Font" },
                    cfg.font_size_px
                )
                .into(),
            );
            // Lower HUD cards: live state, shortcut + state meanings,
            // recent sessions from the local action log (SQLite).
            ui.set_hud_live_lines(
                format!(
                    "{}\n{}: {}\n{}: {}\n{}: {}",
                    fps_line(st),
                    if ar { "نافذة HUD" } else { "Overlay" },
                    match (ar, st.hud_visible) {
                        (true, true) => "ظاهرة فوق النوافذ",
                        (true, false) => "مخفية — أظهرها بزر «إظهار HUD»",
                        (false, true) => "shown above windows",
                        (false, false) => "hidden — use the Show HUD button",
                    },
                    if ar { "النقرات" } else { "Mouse clicks" },
                    match (ar, cfg.click_through) {
                        (true, true) => "تمر إلى اللعبة (وضع اللعب)",
                        (true, false) => "تصل إلى HUD (وضع تفاعلي)",
                        (false, true) => "pass through to the game (play mode)",
                        (false, false) => "reach the HUD (interactive mode)",
                    },
                    if ar { "الهدف" } else { "Target" },
                    st.fps_tracker.target_process().unwrap_or("—"),
                )
                .into(),
            );
            ui.set_hud_guide_lines(
                if ar {
                    format!(
                        "{}: وضع اللعب/التفاعلي.\nيعمل: إطارات تصل. لا لعبة: لا إطارات.\nصلاحيات: مسؤول أو Performance Log Users.\nغير مدعوم: العرض يمنع القياس.",
                        cfg.toggle_hotkey
                    )
                } else {
                    format!(
                        "{}: play/interactive mode.\nActive: frames arriving. No game: none.\nPermission: admin or Performance Log Users.\nUnsupported: display blocks measurement.",
                        cfg.toggle_hotkey
                    )
                }
                .into(),
            );
            let sessions: Vec<String> = st
                .store
                .list_actions(60)
                .unwrap_or_default()
                .into_iter()
                .filter(|a| a.field.starts_with("hud"))
                .take(5)
                .map(|a| {
                    format!(
                        "{} • {} • {}",
                        fmt_ago(ar, (now_ms() - a.at_unix_ms) / 1000),
                        a.exe_name,
                        match (ar, a.field.as_str(), a.result.as_str()) {
                            (true, "hud_measure", "ok") => "بدأ القياس",
                            (true, "hud_measure", _) => "محاولة قياس",
                            (true, _, _) => "إجراء HUD",
                            (false, "hud_measure", "ok") => "measure started",
                            (false, "hud_measure", _) => "measure attempt",
                            (false, _, _) => "HUD action",
                        }
                    )
                })
                .collect();
            ui.set_hud_sessions_lines(
                if sessions.is_empty() {
                    if ar {
                        "لا جلسات بعد. اكتب اسم ملف اللعبة واضغط «بدء قياس FPS» وستظهر جلستك هنا من السجل المحلي."
                            .to_string()
                    } else {
                        "No sessions yet. Type the game exe name and press Start FPS measure; your session will appear here from the local log."
                            .to_string()
                    }
                } else {
                    sessions.join("\n")
                }
                .into(),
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
                    match (ar, cfg.font_size_px) {
                        (true, 12) => "حجم الخط: 12px",
                        (true, 16) => "حجم الخط: 16px",
                        (true, 18) => "حجم الخط: 18px",
                        (true, 20) => "حجم الخط: 20px",
                        (true, _) => "حجم الخط: 14px",
                        (false, 12) => "Font size: 12px",
                        (false, 16) => "Font size: 16px",
                        (false, 18) => "Font size: 18px",
                        (false, 20) => "Font size: 20px",
                        (false, _) => "Font size: 14px",
                    },
                    match (ar, cfg.show_cpu) {
                        (true, true) => "✓ إظهار المعالج",
                        (true, false) => "○ إظهار المعالج",
                        (false, true) => "✓ Show CPU",
                        (false, false) => "○ Show CPU",
                    },
                    match (ar, cfg.show_ram) {
                        (true, true) => "✓ إظهار الذاكرة",
                        (true, false) => "○ إظهار الذاكرة",
                        (false, true) => "✓ Show RAM",
                        (false, false) => "○ Show RAM",
                    },
                    match (ar, cfg.show_gpu) {
                        (true, true) => "✓ إظهار GPU",
                        (true, false) => "○ إظهار GPU",
                        (false, true) => "✓ Show GPU",
                        (false, false) => "○ Show GPU",
                    },
                    match (ar, cfg.show_network) {
                        (true, true) => "✓ إظهار الشبكة",
                        (true, false) => "○ إظهار الشبكة",
                        (false, true) => "✓ Show network",
                        (false, false) => "○ Show network",
                    },
                    match (ar, cfg.show_disk) {
                        (true, true) => "✓ إظهار القرص",
                        (true, false) => "○ إظهار القرص",
                        (false, true) => "✓ Show disk",
                        (false, false) => "○ Show disk",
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
            let prob_query = st.page_input.trim().to_ascii_lowercase();
            let events: Vec<_> = st
                .store
                .list_events(100)
                .unwrap_or_default()
                .into_iter()
                .filter(|e| {
                    prob_query.is_empty()
                        || e.kind.to_ascii_lowercase().contains(&prob_query)
                        || e.summary.to_ascii_lowercase().contains(&prob_query)
                        || e.component.to_ascii_lowercase().contains(&prob_query)
                })
                .collect();
            let rows: Vec<Row> = events
                .iter()
                .enumerate()
                .map(|(i, e)| {
                    row(
                        &e.kind,
                        match (ar, e.severity) {
                            (true, Severity::Info) => "معلومة",
                            (true, Severity::Warning) => "تحذير",
                            (true, Severity::Critical) => "حرج",
                            (false, Severity::Info) => "info",
                            (false, Severity::Warning) => "warning",
                            (false, Severity::Critical) => "critical",
                        },
                        &e.component,
                        e.related_name.as_deref().unwrap_or("—"),
                        &localized_event_summary(e, ar),
                        &e.source,
                        i as i32,
                        st.page_selected == i as i32,
                        e.severity != Severity::Info,
                    )
                })
                .collect();
            let detail = events.get(st.page_selected.max(0) as usize)
                .map(|e| {
                    format!(
                        "{}\n{}",
                        localized_event_summary(e, ar),
                        pretty_diagnosis(&e.evidence_json, ar)
                    )
                })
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
                    &st.export_preview[..st.export_preview.len().min(600)]
                )
            };
            set_headers(
                ui,
                if ar {
                    ["النوع", "الشدة", "المكوّن", "المرتبط", "الملخص", "المصدر"]
                } else {
                    [
                        "Kind",
                        "Severity",
                        "Component",
                        "Related",
                        "Summary",
                        "Source",
                    ]
                },
            );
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
                        "معاينة التصدير"
                    } else {
                        "Preview export"
                    },
                    if ar { "مسح السجل" } else { "Clear log" },
                    if ar { "تحديث" } else { "Refresh" },
                ],
                if ar {
                    "فلتر بالنوع أو المكوّن"
                } else {
                    "Filter by kind or component"
                },
                "",
            );
        }
        10 => settings_page(ui, st),
        _ => {}
    }
}

/// Localized one-line summary of a stored problem event, rebuilt from
/// its structured fields (kind/component/related process and the
/// diagnosis confidence inside evidence_json) — never the raw stored
/// English summary, which read as a log dump in the Arabic UI
/// (ONYX review, final round).
pub fn localized_event_summary(e: &ProblemEvent, ar: bool) -> String {
    let what = match (ar, e.component.as_str(), e.kind.as_str()) {
        (true, "cpu", _) | (true, _, "cpu_sustained") => "المعالج تحت ضغط مستمر",
        (true, "memory", _) | (true, _, "memory_pressure") => "ضغط على الذاكرة",
        (true, "disk", _) | (true, _, "disk_saturated") => "ضغط على القرص",
        (true, "gpu", _) | (true, _, "gpu_saturated") => "ضغط على بطاقة الرسوميات",
        (true, _, _) => "مشكلة أداء مسجلة",
        (false, "cpu", _) | (false, _, "cpu_sustained") => "CPU under sustained load",
        (false, "memory", _) | (false, _, "memory_pressure") => "Memory pressure",
        (false, "disk", _) | (false, _, "disk_saturated") => "Disk under heavy load",
        (false, "gpu", _) | (false, _, "gpu_saturated") => "GPU under heavy load",
        (false, _, _) => "Recorded performance problem",
    };
    let confidence = serde_json::from_str::<serde_json::Value>(&e.evidence_json)
        .ok()
        .and_then(|v| v["confidence"].as_f64());
    let mut out = what.to_string();
    if let Some(c) = confidence {
        out.push_str(&if ar {
            format!(
                " — ثقة التشخيص {:.0}% (ارتباط زمني، ليس سببًا مثبتًا)",
                c * 100.0
            )
        } else {
            format!(
                " — diagnosis confidence {:.0}% (time correlation, not a proven cause)",
                c * 100.0
            )
        });
    }
    if let Some(name) = e.related_name.as_deref().filter(|n| !n.is_empty()) {
        out.push_str(&if ar {
            format!(" • الأقرب زمنيًا: {name}")
        } else {
            format!(" • closest in time: {name}")
        });
    }
    out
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

fn chart_commands(values: &[f32], max: f32) -> String {
    if values.len() < 2 || max <= 0.0 {
        return String::new();
    }
    let mut out = String::new();
    let n = values.len();
    for (i, v) in values.iter().enumerate() {
        // Right-aligned 60-second window: newest point at x=100.
        let x = 100.0 - (n - 1 - i) as f32 * (100.0 / 59.0);
        let y = 39.0 - (v.clamp(0.0, max) / max) * 37.0;
        out.push_str(&format!(
            "{} {:.1} {:.1} ",
            if i == 0 { "M" } else { "L" },
            x,
            y
        ));
    }
    // Open polyline: the fill closes itself; stroking a closed path
    // drew a rectangle border around flat series.
    out
}

fn performance_page(ui: &AppWindow, st: &mut AppState) {
    let ar = st.ar();
    let t = st.t();
    ui.set_page_title(t.nav[2].into());
    ui.set_page_intro(
        if ar {
            "اختر مكوّنًا من القائمة. كل قراءة بمصدرها، والغائب يظهر بسبب غيابه — لا تقدير للحرارة أبدًا."
        } else {
            "Pick a component from the list. Every reading names its source; missing data shows why — temperatures are never estimated."
        }
        .into(),
    );
    let Some(snap) = &st.snapshot else {
        ui.set_perf_title("…".into());
        return;
    };
    // Last-60-seconds history from the ring buffer (real samples).
    let samples: Vec<_> = st.ring.iter().cloned().collect();
    let last60: Vec<_> = samples.iter().rev().take(60).rev().collect();
    let series =
        |f: &dyn Fn(&MetricSample) -> f32| -> Vec<f32> { last60.iter().map(|s| f(s)).collect() };
    let cpu_series = series(&|s| s.cpu_percent);
    let mem_series = series(&|s| s.memory_used_percent);
    let disk_series = series(&|s| (s.disk_read_rate + s.disk_write_rate) as f32);
    let net_series = series(&|s| (s.network_down_rate + s.network_up_rate) as f32);
    let gpu_series = series(&|s| s.gpu_percent.unwrap_or(0.0));
    let max_of = |v: &[f32]| v.iter().cloned().fold(1.0f32, f32::max);

    let ram_pct = if snap.memory_total_bytes > 0 {
        snap.memory_used_bytes as f64 / snap.memory_total_bytes as f64 * 100.0
    } else {
        0.0
    };
    let disk_rate: u64 = st
        .processes
        .iter()
        .map(|p| p.disk_read_rate + p.disk_write_rate)
        .sum();
    let net_down: u64 = snap.networks.iter().map(|n| n.received_rate).sum();
    let net_up: u64 = snap.networks.iter().map(|n| n.transmitted_rate).sum();
    let (gpu_value, gpu_sub, gpu_available) = match &snap.gpus {
        Availability::Available(gs) if !gs.is_empty() => {
            let g = &gs[0];
            (
                match &g.utilization_percent {
                    Availability::Available(v) => format!("{:.0}%", v),
                    Availability::Unavailable(_) => t.unavailable.to_string(),
                },
                g.name.clone(),
                true,
            )
        }
        Availability::Available(_) => (
            t.unavailable.to_string(),
            if ar {
                "لا بطاقة مكتشفة".into()
            } else {
                "no adapter found".into()
            },
            false,
        ),
        Availability::Unavailable(r) => {
            (t.unavailable.to_string(), short_reason(st.lang, r), false)
        }
    };
    let (sensor_value, sensor_sub, sensor_available) = match &snap.sensors {
        Availability::Available(list) if !list.is_empty() => (
            list[0]
                .temperature_c
                .map(|v| format!("{:.0}°C", v))
                .unwrap_or_else(|| t.unavailable.to_string()),
            list[0].label.clone(),
            true,
        ),
        Availability::Available(_) => (
            t.unavailable.to_string(),
            if ar {
                "لا حساسات".into()
            } else {
                "no sensors".into()
            },
            false,
        ),
        Availability::Unavailable(r) => {
            (t.unavailable.to_string(), short_reason(st.lang, r), false)
        }
    };

    let tab = st.perf_tab.min(5);
    let items = vec![
        PerfItem {
            label: t.cpu.into(),
            value: format!("{:.0}%", snap.cpu_total_percent).into(),
            sub: match &snap.cpu_frequency_mhz {
                Availability::Available(f) => format!("{:.2} GHz", *f as f64 / 1000.0),
                Availability::Unavailable(_) => snap.cpu_name.clone(),
            }
            .into(),
            spark: chart_commands(&cpu_series, 100.0).into(),
            selected: tab == 0,
            idx: 0,
            available: true,
        },
        PerfItem {
            label: t.ram.into(),
            value: format!(
                "{} / {}",
                fmt_bytes(snap.memory_used_bytes),
                fmt_bytes(snap.memory_total_bytes)
            )
            .into(),
            sub: format!("{:.0}%", ram_pct).into(),
            spark: chart_commands(&mem_series, 100.0).into(),
            selected: tab == 1,
            idx: 1,
            available: true,
        },
        PerfItem {
            label: t.gpu.into(),
            value: gpu_value.clone().into(),
            sub: gpu_sub.clone().into(),
            spark: if gpu_available {
                chart_commands(&gpu_series, 100.0)
            } else {
                String::new()
            }
            .into(),
            selected: tab == 2,
            idx: 2,
            available: gpu_available,
        },
        PerfItem {
            label: if ar { "القرص" } else { "Disk" }.into(),
            value: fmt_rate(disk_rate).into(),
            sub: snap
                .disks
                .first()
                .map(|d| format!("{} {}", d.mount, fmt_bytes(d.total_bytes)))
                .unwrap_or_default()
                .into(),
            spark: chart_commands(&disk_series, max_of(&disk_series)).into(),
            selected: tab == 3,
            idx: 3,
            available: true,
        },
        PerfItem {
            label: t.network.into(),
            value: format!("↓ {} ↑ {}", fmt_rate(net_down), fmt_rate(net_up)).into(),
            sub: format!(
                "{} {}",
                snap.networks.len(),
                if ar { "واجهة" } else { "interfaces" }
            )
            .into(),
            spark: chart_commands(&net_series, max_of(&net_series)).into(),
            selected: tab == 4,
            idx: 4,
            available: true,
        },
        PerfItem {
            label: if ar { "حساسات" } else { "Sensors" }.into(),
            value: sensor_value.clone().into(),
            sub: sensor_sub.clone().into(),
            spark: "".into(),
            selected: tab == 5,
            idx: 5,
            available: sensor_available,
        },
    ];
    ui.set_perf_items(ModelRc::from(Rc::new(VecModel::from(items))));

    let stats_pct = |v: &[f32], cur: f32| -> String {
        let min = v.iter().cloned().fold(f32::MAX, f32::min);
        let max = v.iter().cloned().fold(0.0f32, f32::max);
        // Name the real window: a 5-sample history is labelled 5s,
        // not dressed up as a full minute.
        let window = v.len().max(1);
        if v.is_empty() {
            format!("{:.0}%", cur)
        } else if ar {
            format!(
                "الآن {} • الأدنى {} • الأعلى {} • آخر {}",
                ltr(&format!("{:.0}%", cur)),
                ltr(&format!("{:.0}%", min)),
                ltr(&format!("{:.0}%", max)),
                ltr(&format!("{window} ثانية"))
            )
        } else {
            format!(
                "now {:.0}% • min {:.0}% • max {:.0}% • last {}s",
                cur, min, max, window
            )
        }
    };
    let uptime = format!(
        "{}:{:02}:{:02}",
        snap.uptime_secs / 3600,
        (snap.uptime_secs % 3600) / 60,
        snap.uptime_secs % 60
    );
    let threads: u64 = st
        .processes
        .iter()
        .filter_map(|p| p.threads)
        .map(|v| v as u64)
        .sum();
    let handles: u64 = st
        .processes
        .iter()
        .filter_map(|p| p.handles)
        .map(|v| v as u64)
        .sum();

    let (title, subtitle, chart, chart_stats, empty, empty_detail, details, rows, headers): (
        String,
        String,
        String,
        String,
        String,
        String,
        Vec<String>,
        Vec<Row>,
        [&str; 6],
    ) = match tab {
        0 => (
            t.cpu.to_string(),
            snap.cpu_name.clone(),
            chart_commands(&cpu_series, 100.0),
            stats_pct(&cpu_series, snap.cpu_total_percent),
            String::new(),
            String::new(),
            vec![
                format!(
                    "{}: {:.0}%",
                    if ar {
                        "الاستخدام"
                    } else {
                        "Utilization"
                    },
                    snap.cpu_total_percent
                ),
                format!(
                    "{}: {}",
                    if ar { "التردد" } else { "Speed" },
                    match &snap.cpu_frequency_mhz {
                        Availability::Available(f) => format!("{:.2} GHz", *f as f64 / 1000.0),
                        Availability::Unavailable(r) => humanize_reason(st.lang, r).0,
                    }
                ),
                format!(
                    "{}: {}",
                    if ar { "العمليات" } else { "Processes" },
                    snap.process_count
                ),
                format!(
                    "{}: {}",
                    if ar { "الخيوط" } else { "Threads" },
                    if threads > 0 {
                        threads.to_string()
                    } else {
                        "—".into()
                    }
                ),
                format!(
                    "{}: {}",
                    if ar { "المقابض" } else { "Handles" },
                    if handles > 0 {
                        handles.to_string()
                    } else {
                        "—".into()
                    }
                ),
                format!(
                    "{}: {}",
                    if ar {
                        "مدة التشغيل"
                    } else {
                        "Up time"
                    },
                    ltr(&uptime)
                ),
                format!(
                    "{}: {} / {}",
                    if ar {
                        "أنوية / خيوط"
                    } else {
                        "Cores / threads"
                    },
                    snap.cpu_cores_physical
                        .map(|c| c.to_string())
                        .unwrap_or_else(|| "?".into()),
                    snap.cpu_threads_logical
                ),
                format!("{}: {}", t.source, snap.source),
            ],
            snap.cpu_per_core_percent
                .iter()
                .enumerate()
                .map(|(i, v)| {
                    row(
                        &format!("{} {}", if ar { "نواة" } else { "Core" }, i),
                        &format!("{:.1}%", v),
                        "",
                        "",
                        "",
                        "",
                        i as i32,
                        false,
                        *v > 90.0,
                    )
                })
                .collect(),
            if ar {
                ["النواة", "الاستخدام", "", "", "", ""]
            } else {
                ["Core", "Utilization", "", "", "", ""]
            },
        ),
        1 => {
            let mut sorted: Vec<&ProcessInfo> = st.processes.iter().collect();
            sorted.sort_by(|a, b| b.memory_bytes.cmp(&a.memory_bytes));
            (
                t.ram.to_string(),
                format!(
                    "{} / {}",
                    fmt_bytes(snap.memory_used_bytes),
                    fmt_bytes(snap.memory_total_bytes)
                ),
                chart_commands(&mem_series, 100.0),
                stats_pct(&mem_series, ram_pct as f32),
                String::new(),
                String::new(),
                vec![
                    format!(
                        "{}: {}",
                        if ar { "المستخدم" } else { "Used" },
                        fmt_bytes(snap.memory_used_bytes)
                    ),
                    format!(
                        "{}: {}",
                        if ar { "المتاح" } else { "Available" },
                        fmt_bytes(snap.memory_available_bytes)
                    ),
                    format!(
                        "{}: {}",
                        if ar { "الكلي" } else { "Total" },
                        fmt_bytes(snap.memory_total_bytes)
                    ),
                    format!("{}: {:.0}%", if ar { "النسبة" } else { "Percent" }, ram_pct),
                    format!(
                        "swap: {} / {}",
                        fmt_bytes(snap.swap_used_bytes),
                        fmt_bytes(snap.swap_total_bytes)
                    ),
                    format!(
                        "{}: {}",
                        if ar { "الملتزم" } else { "Committed" },
                        match &snap.committed_bytes {
                            Availability::Available(v) => fmt_bytes(*v),
                            Availability::Unavailable(r) => humanize_reason(st.lang, r).0,
                        }
                    ),
                    format!(
                        "{}: {}",
                        if ar { "العمليات" } else { "Processes" },
                        snap.process_count
                    ),
                    format!("{}: {}", t.source, snap.source),
                ],
                sorted
                    .iter()
                    .take(30)
                    .enumerate()
                    .map(|(i, p)| {
                        row(
                            &p.name,
                            &p.pid.to_string(),
                            &fmt_bytes(p.memory_bytes),
                            &fmt_bytes(p.virtual_memory_bytes),
                            &fmt_rate(p.disk_read_rate + p.disk_write_rate),
                            p.user.as_deref().unwrap_or("—"),
                            i as i32,
                            false,
                            false,
                        )
                    })
                    .collect(),
                if ar {
                    ["العملية", "PID", "الذاكرة", "افتراضية", "القرص", "المستخدم"]
                } else {
                    ["Process", "PID", "Memory", "Virtual", "Disk", "User"]
                },
            )
        }
        2 => match &snap.gpus {
            Availability::Available(gs) if !gs.is_empty() => {
                let g = &gs[0];
                (
                    t.gpu.to_string(),
                    g.name.clone(),
                    chart_commands(&gpu_series, 100.0),
                    stats_pct(
                        &gpu_series,
                        match &g.utilization_percent {
                            Availability::Available(v) => *v,
                            Availability::Unavailable(_) => 0.0,
                        },
                    ),
                    String::new(),
                    String::new(),
                    vec![
                        format!(
                            "{}: {}",
                            if ar {
                                "الاستخدام"
                            } else {
                                "Utilization"
                            },
                            match &g.utilization_percent {
                                Availability::Available(v) => format!("{:.0}%", v),
                                Availability::Unavailable(r) => humanize_reason(st.lang, r).0,
                            }
                        ),
                        format!(
                            "VRAM: {}",
                            match &g.dedicated_memory_bytes {
                                Availability::Available(v) => fmt_bytes(*v),
                                Availability::Unavailable(r) => humanize_reason(st.lang, r).0,
                            }
                        ),
                        format!(
                            "{}: {}",
                            if ar {
                                "ذاكرة مشتركة"
                            } else {
                                "Shared memory"
                            },
                            match &g.shared_memory_bytes {
                                Availability::Available(v) => fmt_bytes(*v),
                                Availability::Unavailable(r) => humanize_reason(st.lang, r).0,
                            }
                        ),
                        format!(
                            "{}: {}",
                            if ar { "الحرارة" } else { "Temperature" },
                            match &g.temperature_c {
                                Availability::Available(v) => format!("{:.0}°C", v),
                                Availability::Unavailable(r) => humanize_reason(st.lang, r).0,
                            }
                        ),
                        format!(
                            "{}: {}",
                            if ar { "التعريف" } else { "Driver" },
                            match &g.driver {
                                Availability::Available(d) => d.clone(),
                                Availability::Unavailable(r) => humanize_reason(st.lang, r).0,
                            }
                        ),
                        format!("{}: {}", if ar { "البطاقات" } else { "Adapters" }, gs.len()),
                        format!("{}: {}", t.source, snap.source),
                        String::new(),
                    ],
                    gs.iter()
                        .enumerate()
                        .map(|(i, g)| {
                            row(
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
                                i as i32,
                                false,
                                false,
                            )
                        })
                        .collect(),
                    if ar {
                        [
                            "البطاقة",
                            "الاستخدام",
                            "VRAM",
                            "مشتركة",
                            "الحرارة",
                            "التعريف",
                        ]
                    } else {
                        ["Adapter", "Utilization", "VRAM", "Shared", "Temp", "Driver"]
                    },
                )
            }
            Availability::Available(_) => (
                t.gpu.to_string(),
                String::new(),
                String::new(),
                String::new(),
                if ar {
                    "لا بطاقة رسوميات مكتشفة على هذا الجهاز.".into()
                } else {
                    "No GPU adapter found on this device.".into()
                },
                String::new(),
                vec![],
                vec![],
                ["", "", "", "", "", ""],
            ),
            Availability::Unavailable(r) => {
                let (head, detail) = humanize_reason(st.lang, r);
                (
                    t.gpu.to_string(),
                    String::new(),
                    String::new(),
                    String::new(),
                    head,
                    detail,
                    vec![],
                    vec![],
                    ["", "", "", "", "", ""],
                )
            }
        },
        3 => (
            if ar {
                "القرص".into()
            } else {
                "Disk".into()
            },
            if ar {
                "الأقسام المنطقية؛ معدل القرص الفيزيائي من عدّادات Windows عند توفرها".into()
            } else {
                "Logical volumes; physical throughput from Windows counters where available".into()
            },
            chart_commands(&disk_series, max_of(&disk_series)),
            format!(
                "{} {} • {} {}",
                if ar { "الآن" } else { "now" },
                fmt_rate(disk_rate),
                if ar { "الأعلى" } else { "max" },
                fmt_rate(max_of(&disk_series) as u64)
            ),
            String::new(),
            String::new(),
            snap.disks
                .iter()
                .take(4)
                .flat_map(|d| {
                    [
                        format!(
                            "{}: {} / {}",
                            ltr(&d.mount),
                            fmt_bytes(d.total_bytes.saturating_sub(d.available_bytes)),
                            fmt_bytes(d.total_bytes)
                        ),
                        format!(
                            "{} {}",
                            d.file_system,
                            if d.removable {
                                if ar {
                                    "• قابل للإزالة"
                                } else {
                                    "• removable"
                                }
                            } else {
                                ""
                            }
                        ),
                    ]
                })
                .collect(),
            snap.disks
                .iter()
                .enumerate()
                .map(|(i, d)| {
                    row(
                        &ltr(&d.mount),
                        &d.file_system,
                        &format!(
                            "{} / {}",
                            fmt_bytes(d.total_bytes.saturating_sub(d.available_bytes)),
                            fmt_bytes(d.total_bytes)
                        ),
                        &match &d.read_rate {
                            Availability::Available(v) => fmt_rate(*v),
                            Availability::Unavailable(_) => t.unavailable.to_string(),
                        },
                        &match &d.response_ms {
                            Availability::Available(v) => format!("{:.1} ms", v),
                            Availability::Unavailable(_) => "—".into(),
                        },
                        if d.removable {
                            if ar {
                                "قابل للإزالة"
                            } else {
                                "removable"
                            }
                        } else {
                            ""
                        },
                        i as i32,
                        false,
                        false,
                    )
                })
                .collect(),
            if ar {
                [
                    "القسم",
                    "النظام",
                    "المستخدم / الكلي",
                    "القراءة",
                    "الاستجابة",
                    "النوع",
                ]
            } else {
                [
                    "Volume",
                    "File system",
                    "Used / total",
                    "Read",
                    "Response",
                    "Type",
                ]
            },
        ),
        4 => (
            t.network.to_string(),
            if ar {
                "معدلات الواجهات حقيقية؛ إسناد الشبكة لكل عملية غير مُجمع بدون ETW مرتفع".into()
            } else {
                "Real interface rates; per-process attribution needs elevated ETW".into()
            },
            chart_commands(&net_series, max_of(&net_series)),
            format!(
                "↓ {} ↑ {} • {} {}",
                fmt_rate(net_down),
                fmt_rate(net_up),
                if ar { "الأعلى" } else { "max" },
                fmt_rate(max_of(&net_series) as u64)
            ),
            String::new(),
            String::new(),
            vec![
                format!(
                    "{}: ↓ {}",
                    if ar { "الاستقبال" } else { "Receive" },
                    fmt_rate(net_down)
                ),
                format!(
                    "{}: ↑ {}",
                    if ar { "الإرسال" } else { "Send" },
                    fmt_rate(net_up)
                ),
                format!(
                    "{}: {}",
                    if ar { "الواجهات" } else { "Interfaces" },
                    snap.networks.len()
                ),
                format!("{}: {}", t.source, snap.source),
            ],
            snap.networks
                .iter()
                .enumerate()
                .map(|(i, n)| {
                    row(
                        &n.name,
                        &format!("↓ {}", fmt_rate(n.received_rate)),
                        &format!("↑ {}", fmt_rate(n.transmitted_rate)),
                        &format!(
                            "Σ ↓{} ↑{}",
                            fmt_bytes(n.received_total_session),
                            fmt_bytes(n.transmitted_total_session)
                        ),
                        n.mac.as_deref().unwrap_or("—"),
                        "",
                        i as i32,
                        false,
                        false,
                    )
                })
                .collect(),
            if ar {
                ["الواجهة", "استقبال", "إرسال", "مجموع الجلسة", "MAC", ""]
            } else {
                ["Interface", "Receive", "Send", "Session total", "MAC", ""]
            },
        ),
        _ => match &snap.sensors {
            Availability::Available(list) if !list.is_empty() => (
                if ar {
                    "حساسات".into()
                } else {
                    "Sensors".into()
                },
                String::new(),
                String::new(),
                String::new(),
                if ar {
                    "لا تاريخ رسم للحساسات بعد — القيم الحالية في الجدول.".into()
                } else {
                    "No sensor history chart yet — current values are in the table.".into()
                },
                String::new(),
                vec![],
                list.iter()
                    .enumerate()
                    .map(|(i, s)| {
                        row(
                            &s.label,
                            &s.temperature_c
                                .map(|v| format!("{:.1}°C", v))
                                .unwrap_or_else(|| t.unavailable.to_string()),
                            "",
                            "",
                            "",
                            "",
                            i as i32,
                            false,
                            false,
                        )
                    })
                    .collect(),
                if ar {
                    ["الحساس", "الحرارة", "", "", "", ""]
                } else {
                    ["Sensor", "Temperature", "", "", "", ""]
                },
            ),
            Availability::Available(_) => (
                if ar {
                    "حساسات".into()
                } else {
                    "Sensors".into()
                },
                String::new(),
                String::new(),
                String::new(),
                if ar {
                    "لا حساسات حرارة على هذا الجهاز.".into()
                } else {
                    "No temperature sensors on this device.".into()
                },
                String::new(),
                vec![],
                vec![],
                ["", "", "", "", "", ""],
            ),
            Availability::Unavailable(r) => {
                let (head, detail) = humanize_reason(st.lang, r);
                (
                    if ar {
                        "حساسات".into()
                    } else {
                        "Sensors".into()
                    },
                    String::new(),
                    String::new(),
                    String::new(),
                    head,
                    detail,
                    vec![],
                    vec![],
                    ["", "", "", "", "", ""],
                )
            }
        },
    };

    ui.set_perf_title(title.into());
    ui.set_perf_subtitle(subtitle.into());
    ui.set_perf_chart(chart.into());
    ui.set_perf_chart_stats(chart_stats.into());
    ui.set_perf_empty(empty.into());
    ui.set_perf_empty_detail(empty_detail.into());
    let details: Vec<slint::SharedString> = details.into_iter().map(|d| d.into()).collect();
    ui.set_perf_details(ModelRc::from(Rc::new(VecModel::from(details))));
    ui.set_perf_compact(tab == 0);
    ui.set_perf_rows(ModelRc::from(Rc::new(VecModel::from(rows))));
    let headers: Vec<slint::SharedString> = headers.into_iter().map(|h| h.into()).collect();
    ui.set_perf_headers(ModelRc::from(Rc::new(VecModel::from(headers))));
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
    set_headers(
        ui,
        if ar {
            [
                "البرنامج",
                "الحالة",
                "حد المعالج",
                "حد الذاكرة",
                "الأولوية",
                "نوع الحد",
            ]
        } else {
            [
                "Program",
                "State",
                "CPU limit",
                "Memory limit",
                "Priority",
                "Limit kind",
            ]
        },
    );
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
                "تفعيل/إيقاف"
            } else {
                "Toggle"
            },
            if ar { "حذف" } else { "Delete" },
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
            if ar {
                "اختبار جاف"
            } else {
                "Dry test"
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
        "{}\n{}: {} • {}: {} • {}: {}\n{}: {} • {}: {}\n{}",
        if ar {
            "إعدادات محلية فقط على هذا الجهاز."
        } else {
            "Local settings on this device only."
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
        if ar {
            "يعمل كمسؤول"
        } else {
            "Running elevated"
        },
        if otm_platform::is_elevated() {
            if ar {
                "نعم"
            } else {
                "yes"
            }
        } else if ar {
            "لا — وهو الوضع الآمن الافتراضي"
        } else {
            "no — the safe default"
        },
        if ar {
            "كل خيار أسفل بسطر شرح، ولا يُطبق تغيير خطر بلا تأكيد."
        } else {
            "Every option below explains itself; nothing risky applies without confirmation."
        }
    );
    ui.set_page_title(t.nav[10].into());
    ui.set_settings_body(body.into());
    let ms: u64 = st
        .store
        .get_setting("refresh_ms")
        .ok()
        .flatten()
        .and_then(|v| v.parse().ok())
        .unwrap_or(1000);
    ui.set_refresh_label(
        match (ar, ms) {
            (true, 2000) => "كل ثانيتين",
            (true, 5000) => "كل 5 ثوانٍ",
            (true, _) => "كل ثانية",
            (false, 2000) => "Every 2s",
            (false, 5000) => "Every 5s",
            (false, _) => "Every 1s",
        }
        .into(),
    );
}

// ---------------------------------------------------------------- actions

// ---------------------------------------------------------------- Details
// Full-width Details view inside the Processes page (segmented tab, so
// the 11-page navigation of the Rawy spec stays intact). State lives
// here because AppState is owned by main.rs; the UI thread is the only
// caller. Columns are selectable (default 8 of 13 — paradox of choice),
// sorting is by header click, CSV export writes a real file through
// otm_core::process_view::to_csv and shows its path.

#[derive(Clone, Copy, PartialEq, Eq)]
enum DetCol {
    Name,
    Pid,
    Parent,
    User,
    Status,
    Cpu,
    Memory,
    Virtual,
    DiskRead,
    DiskWrite,
    Threads,
    Handles,
    Path,
}

const DET_COLS: [(DetCol, &str, &str); 13] = [
    (DetCol::Name, "الاسم", "Name"),
    (DetCol::Pid, "PID", "PID"),
    (DetCol::Parent, "الأب PID", "Parent PID"),
    (DetCol::User, "المستخدم", "User"),
    (DetCol::Status, "الحالة", "Status"),
    (DetCol::Cpu, "المعالج", "CPU"),
    (DetCol::Memory, "الذاكرة", "Memory"),
    (DetCol::Virtual, "افتراضية", "Virtual"),
    (DetCol::DiskRead, "قراءة القرص", "Disk read"),
    (DetCol::DiskWrite, "كتابة القرص", "Disk write"),
    (DetCol::Threads, "الخيوط", "Threads"),
    (DetCol::Handles, "المقابض", "Handles"),
    (DetCol::Path, "المسار", "Path"),
];

struct DetailsState {
    visible: Vec<DetCol>,
    sort: DetCol,
    asc: bool,
    status: String,
}

thread_local! {
    static DETAILS: std::cell::RefCell<DetailsState> = const {
        std::cell::RefCell::new(DetailsState {
            visible: Vec::new(),
            sort: DetCol::Cpu,
            asc: false,
            status: String::new(),
        })
    };
}

fn details_default_visible() -> Vec<DetCol> {
    vec![
        DetCol::Name,
        DetCol::Pid,
        DetCol::User,
        DetCol::Status,
        DetCol::Cpu,
        DetCol::Memory,
        DetCol::Threads,
        DetCol::Path,
    ]
}

fn det_cell(col: DetCol, p: &ProcessInfo, ar: bool) -> String {
    match col {
        DetCol::Name => p.name.clone(),
        DetCol::Pid => p.pid.to_string(),
        DetCol::Parent => p
            .parent_pid
            .map(|v| v.to_string())
            .unwrap_or_else(|| "—".into()),
        DetCol::User => p.user.clone().unwrap_or_else(|| "—".into()),
        DetCol::Status => localize_state(ar, &p.status),
        DetCol::Cpu => format!("{:.1}%", p.cpu_percent),
        DetCol::Memory => fmt_bytes(p.memory_bytes),
        DetCol::Virtual => fmt_bytes(p.virtual_memory_bytes),
        DetCol::DiskRead => fmt_rate(p.disk_read_rate),
        DetCol::DiskWrite => fmt_rate(p.disk_write_rate),
        DetCol::Threads => p
            .threads
            .map(|v| v.to_string())
            .unwrap_or_else(|| "—".into()),
        DetCol::Handles => p
            .handles
            .map(|v| v.to_string())
            .unwrap_or_else(|| "—".into()),
        DetCol::Path => p.exe_path.as_deref().map(ltr).unwrap_or_else(|| "—".into()),
    }
}

fn det_sort(procs: &mut Vec<&ProcessInfo>, col: DetCol, asc: bool) {
    use std::cmp::Ordering;
    let cmp = |a: &&ProcessInfo, b: &&ProcessInfo| -> Ordering {
        match col {
            DetCol::Name => a
                .name
                .to_ascii_lowercase()
                .cmp(&b.name.to_ascii_lowercase()),
            DetCol::Pid => a.pid.cmp(&b.pid),
            DetCol::Parent => a.parent_pid.cmp(&b.parent_pid),
            DetCol::User => a.user.cmp(&b.user),
            DetCol::Status => a.status.cmp(&b.status),
            DetCol::Cpu => a
                .cpu_percent
                .partial_cmp(&b.cpu_percent)
                .unwrap_or(Ordering::Equal),
            DetCol::Memory => a.memory_bytes.cmp(&b.memory_bytes),
            DetCol::Virtual => a.virtual_memory_bytes.cmp(&b.virtual_memory_bytes),
            DetCol::DiskRead => a.disk_read_rate.cmp(&b.disk_read_rate),
            DetCol::DiskWrite => a.disk_write_rate.cmp(&b.disk_write_rate),
            DetCol::Threads => a.threads.cmp(&b.threads),
            DetCol::Handles => a.handles.cmp(&b.handles),
            DetCol::Path => a.exe_path.cmp(&b.exe_path),
        }
    };
    procs.sort_by(|a, b| if asc { cmp(a, b) } else { cmp(b, a) });
}

/// Live-refresh Details from the UI tick while it is open, so its
/// rows/values/selection never freeze at the moment it was opened.
pub fn refresh_details_if_open(ui: &AppWindow, st: &AppState) {
    if ui.get_details_mode() {
        details_refresh(ui, st);
    }
}

fn details_refresh(ui: &AppWindow, st: &AppState) {
    let ar = st.ar();
    DETAILS.with(|cell| {
        let mut d = cell.borrow_mut();
        if d.visible.is_empty() {
            d.visible = details_default_visible();
        }
        let visible = d.visible.clone();
        let mut procs: Vec<&ProcessInfo> = st.processes.iter().collect();
        det_sort(&mut procs, d.sort, d.asc);
        let cpu_slot = visible
            .iter()
            .position(|c| *c == DetCol::Cpu)
            .map(|v| v as i32)
            .unwrap_or(-1);
        let mem_slot = visible
            .iter()
            .position(|c| *c == DetCol::Memory)
            .map(|v| v as i32)
            .unwrap_or(-1);
        let rows: Vec<DetailRow> = procs
            .iter()
            .map(|p| {
                let mut cells: [String; 10] = Default::default();
                for (i, col) in visible.iter().take(10).enumerate() {
                    cells[i] = det_cell(*col, p, ar);
                }
                let mem_mb = p.memory_bytes as f32 / 1048576.0;
                DetailRow {
                    c0: cells[0].clone().into(),
                    c1: cells[1].clone().into(),
                    c2: cells[2].clone().into(),
                    c3: cells[3].clone().into(),
                    c4: cells[4].clone().into(),
                    c5: cells[5].clone().into(),
                    c6: cells[6].clone().into(),
                    c7: cells[7].clone().into(),
                    c8: cells[8].clone().into(),
                    c9: cells[9].clone().into(),
                    id: p.pid as i32,
                    selected: st.selected_pid == Some(p.pid),
                    warn: p.protected,
                    cpu_heat: p.cpu_percent,
                    mem_heat: if mem_mb >= 600.0 {
                        35.0
                    } else if mem_mb >= 150.0 {
                        20.0
                    } else if mem_mb >= 25.0 {
                        5.0
                    } else {
                        0.0
                    },
                    cpu_slot,
                    mem_slot,
                }
            })
            .collect();
        ui.set_details_rows(ModelRc::from(Rc::new(VecModel::from(rows))));
        let headers: Vec<slint::SharedString> = visible
            .iter()
            .take(10)
            .map(|col| {
                DET_COLS
                    .iter()
                    .find(|(c, _, _)| c == col)
                    .map(|(_, a, e)| if ar { *a } else { *e })
                    .unwrap_or("")
                    .into()
            })
            .collect();
        ui.set_details_headers(ModelRc::from(Rc::new(VecModel::from(headers))));
        let chips: Vec<ChipItem> = DET_COLS
            .iter()
            .enumerate()
            .map(|(i, (col, a, e))| ChipItem {
                label: if ar { *a } else { *e }.into(),
                on: visible.contains(col),
                idx: i as i32,
            })
            .collect();
        let (chips1, chips2) = chips.split_at(7.min(chips.len()));
        ui.set_details_columns(ModelRc::from(Rc::new(VecModel::from(chips1.to_vec()))));
        ui.set_details_columns_2(ModelRc::from(Rc::new(VecModel::from(chips2.to_vec()))));
        ui.set_details_col_count(visible.len().min(10) as i32);
        ui.set_details_sort_slot(
            visible
                .iter()
                .position(|c| *c == d.sort)
                .map(|v| v as i32)
                .unwrap_or(-1),
        );
        ui.set_details_sort_asc(d.asc);
        ui.set_details_status(d.status.clone().into());
        ui.set_details_count(
            format!("{} {}", procs.len(), if ar { "عملية" } else { "processes" }).into(),
        );
    });
}

fn details_export(ui: &AppWindow, st: &mut AppState) {
    let ar = st.ar();
    let (sort, asc) = DETAILS.with(|cell| {
        let d = cell.borrow();
        (d.sort, d.asc)
    });
    let mut procs: Vec<&ProcessInfo> = st.processes.iter().collect();
    det_sort(&mut procs, sort, asc);
    let csv = otm_core::process_view::to_csv(&procs);
    let home = std::env::var("USERPROFILE")
        .or_else(|_| std::env::var("HOME"))
        .unwrap_or_else(|_| ".".into());
    let downloads = std::path::Path::new(&home).join("Downloads");
    let dir = if downloads.is_dir() {
        downloads
    } else {
        std::path::PathBuf::from(&home)
    };
    let path = dir.join(format!("onyx-processes-{}.csv", now_ms() / 1000));
    let msg = match std::fs::write(&path, &csv) {
        Ok(()) => {
            if ar {
                format!(
                    "تم تصدير {} عملية إلى {}",
                    procs.len(),
                    ltr(&path.display().to_string())
                )
            } else {
                format!("Exported {} processes to {}", procs.len(), path.display())
            }
        }
        Err(e) => err_text(ar, &format!("CSV export failed: {e}")),
    };
    DETAILS.with(|cell| cell.borrow_mut().status = msg.clone());
    st.status = msg;
    details_refresh(ui, st);
}

/// Returns true when the action was a Details action (handled here).
fn details_action(ui: &AppWindow, st: &mut AppState, action: &str) -> bool {
    let ar = st.ar();
    match action {
        "details-open" => {
            ui.set_details_mode(true);
            details_refresh(ui, st);
            true
        }
        "details-close" => {
            ui.set_details_mode(false);
            refresh_processes(ui, st);
            true
        }
        "details-export" => {
            details_export(ui, st);
            true
        }
        _ if action.starts_with("details-col:") => {
            if let Ok(idx) = action["details-col:".len()..].parse::<usize>() {
                if let Some((col, _, _)) = DET_COLS.get(idx) {
                    DETAILS.with(|cell| {
                        let mut d = cell.borrow_mut();
                        if d.visible.is_empty() {
                            d.visible = details_default_visible();
                        }
                        if let Some(pos) = d.visible.iter().position(|c| c == col) {
                            if d.visible.len() <= 3 {
                                d.status = if ar {
                                    "لازم 3 أعمدة على الأقل عشان الجدول يفضل مقروء.".into()
                                } else {
                                    "Keep at least 3 columns so the table stays readable.".into()
                                };
                            } else {
                                d.visible.remove(pos);
                            }
                        } else if d.visible.len() >= 10 {
                            d.status = if ar {
                                "الحد الأقصى 10 أعمدة ظاهرة — أخفِ عمودًا أولًا.".into()
                            } else {
                                "At most 10 visible columns — hide one first.".into()
                            };
                        } else {
                            // Keep canonical column order regardless of click order.
                            let order = |c: &DetCol| {
                                DET_COLS.iter().position(|(x, _, _)| x == c).unwrap_or(99)
                            };
                            d.visible.push(*col);
                            d.visible.sort_by_key(|c| order(c));
                        }
                    });
                }
            }
            details_refresh(ui, st);
            true
        }
        _ if action.starts_with("details-sort:") => {
            if let Ok(slot) = action["details-sort:".len()..].parse::<usize>() {
                DETAILS.with(|cell| {
                    let mut d = cell.borrow_mut();
                    if d.visible.is_empty() {
                        d.visible = details_default_visible();
                    }
                    if let Some(col) = d.visible.get(slot).copied() {
                        if d.sort == col {
                            d.asc = !d.asc;
                        } else {
                            d.sort = col;
                            d.asc = matches!(
                                col,
                                DetCol::Name | DetCol::User | DetCol::Status | DetCol::Path
                            );
                        }
                    }
                });
            }
            details_refresh(ui, st);
            true
        }
        _ => false,
    }
}

pub fn proc_action(ui: &AppWindow, st: &mut AppState, action: &str) {
    let ar = st.ar();
    if details_action(ui, st, action) {
        return;
    }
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
            Err(e) => err_text(ar, &e.0),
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
                Err(e) => err_text(ar, &e.0),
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
                Err(e) => err_text(ar, &e.0),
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
                Err(e) => err_text(ar, &e.0),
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
                        Err(e) => err_text(ar, &e.0),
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
                            err_text(ar, &e.0)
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
                Err(e) => err_text(ar, &e.0),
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
                Err(e) => err_text(ar, &e.0),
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
                Err(e) => err_text(ar, &e.0),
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
        3 => {
            if idx == 1 {
                APP_HISTORY_PERIOD.with(|v| {
                    let mut v = v.borrow_mut();
                    *v = match *v {
                        0 => 86400,
                        86400 => 7 * 86400,
                        _ => 0,
                    };
                });
            }
        }
        4 => {
            if idx == 2 {
                st.startup_cache.clear();
            }
            if (idx == 0 || idx == 1) && st.page_selected >= 0 {
                if let Some(entry) = st.startup_cache.get(st.page_selected as usize).cloned() {
                    let enable = idx == 0;
                    if !enable && entry.enabled == Some(true) {
                        let pending = STARTUP_PENDING_DISABLE.with(|v| v.borrow().clone());
                        if pending.as_deref() != Some(entry.name.as_str()) {
                            STARTUP_PENDING_DISABLE
                                .with(|v| *v.borrow_mut() = Some(entry.name.clone()));
                            st.status = if ar {
                                format!(
                                    "تعطيل «{}» يعني أنه لن يعمل تلقائيًا عند بدء التشغيل. اضغط «تعطيل المحدد» مرة أخرى للتأكيد.",
                                    entry.name
                                )
                            } else {
                                format!(
                                    "Disabling \u{201c}{}\u{201d} means it will not run automatically at startup. Press Disable selected again to confirm.",
                                    entry.name
                                )
                            };
                            refresh_page(ui, st);
                            return;
                        }
                        STARTUP_PENDING_DISABLE.with(|v| *v.borrow_mut() = None);
                    }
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
                        Err(e) => err_text(ar, &e.0),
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

/// Global-hotkey press (TM-10): while the HUD is shown it switches
/// between play mode (clicks pass to the game) and interactive mode
/// (clicks reach the HUD); while hidden it shows the HUD.
pub fn hud_hotkey_toggle(hud: Option<&HudWindow>, st: &mut AppState) {
    let ar = st.ar();
    if !st.hud_visible {
        hud_action(hud, st, 0);
        return;
    }
    st.hud_config.click_through = !st.hud_config.click_through;
    apply_click_through(st);
    if st.status.is_empty() || !st.status.contains("Windows") {
        st.status = match (ar, st.hud_config.click_through) {
            (true, true) => "وضع اللعب: النقرات تمر إلى اللعبة.".into(),
            (true, false) => "الوضع التفاعلي: النقرات تصل إلى HUD.".into(),
            (false, true) => "Play mode: clicks pass through to the game.".into(),
            (false, false) => "Interactive mode: clicks reach the HUD.".into(),
        };
    }
    if let Ok(json) = serde_json::to_string(&st.hud_config) {
        let _ = st.store.set_setting("hud_config", &json);
    }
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
                    st.status = err_text(ar, &e);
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
            st.status = format!(
                "{}: {}",
                if ar {
                    "مرور النقرات للعبة"
                } else {
                    "Click-through"
                },
                if st.hud_config.click_through {
                    if ar {
                        "مفعّل"
                    } else {
                        "on"
                    }
                } else if ar {
                    "موقوف"
                } else {
                    "off"
                }
            );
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
        5 => {
            st.hud_config.font_size_px = match st.hud_config.font_size_px {
                14 => 16,
                16 => 18,
                18 => 20,
                20 => 12,
                _ => 14,
            };
            st.status = format!(
                "{} {}px",
                if ar {
                    "حجم خط HUD"
                } else {
                    "HUD font size"
                },
                st.hud_config.font_size_px
            );
        }
        6..=10 => {
            // Element toggles. Refuse to hide the last shown metric:
            // an empty HUD is a config error, said out loud.
            let cfg = &mut st.hud_config;
            let shown = [
                cfg.show_fps,
                cfg.show_cpu,
                cfg.show_ram,
                cfg.show_gpu,
                cfg.show_network,
                cfg.show_disk,
            ]
            .iter()
            .filter(|on| **on)
            .count();
            let slot = match idx {
                6 => &mut cfg.show_cpu,
                7 => &mut cfg.show_ram,
                8 => &mut cfg.show_gpu,
                9 => &mut cfg.show_network,
                _ => &mut cfg.show_disk,
            };
            if *slot && shown <= 1 {
                st.status = if ar {
                    "لازم عنصر واحد على الأقل يفضل ظاهر في HUD.".into()
                } else {
                    "At least one HUD element must stay visible.".into()
                };
            } else {
                *slot = !*slot;
                let on = *slot;
                st.status = format!(
                    "{}: {}",
                    if ar { "عنصر HUD" } else { "HUD element" },
                    if on {
                        if ar {
                            "ظاهر"
                        } else {
                            "shown"
                        }
                    } else if ar {
                        "مخفي"
                    } else {
                        "hidden"
                    }
                );
            }
        }
        _ => {}
    }
    // Settings save immediately, not only on exit.
    if let Ok(json) = serde_json::to_string(&st.hud_config) {
        let _ = st.store.set_setting("hud_config", &json);
    }
}

/// Click-through needs the HUD window handle. On Windows we find it by its
/// title and set WS_EX_TRANSPARENT through the platform layer; elsewhere
/// the state is reported honestly instead of pretending.
pub fn apply_click_through(st: &mut AppState) {
    let ar = st.ar();
    #[cfg(windows)]
    {
        match otm_platform::find_window_by_title("ONYX HUD") {
            Ok(hwnd) => {
                if let Err(e) =
                    otm_platform::set_hud_click_through(hwnd, st.hud_config.click_through)
                {
                    st.status = err_text(ar, &e.0);
                }
            }
            Err(e) => st.status = err_text(ar, &e.0),
        }
    }
    #[cfg(not(windows))]
    {
        st.status = if ar {
            format!(
                "مرور النقرات للعبة: {} — يُطبق على Windows؛ هذه النسخة لا تستطيع ضبطه هنا.",
                if st.hud_config.click_through {
                    "مفعّل"
                } else {
                    "موقوف"
                }
            )
        } else {
            format!(
                "Click-through: {} — applies on Windows; this build cannot set it here.",
                if st.hud_config.click_through {
                    "on"
                } else {
                    "off"
                }
            )
        };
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
                    Err(e) => err_text(ar, &e.0),
                },
                Err(e) => err_text(ar, &e.0),
            };
        }
        5 => {
            // Dry test: report what the selected (or typed) rule would
            // match right now, without applying anything.
            let typed = st.page_input.trim().to_ascii_lowercase();
            let target = if !typed.is_empty() {
                typed
            } else {
                rules
                    .get(st.page_selected.max(0) as usize)
                    .map(|r| r.exe_name.to_ascii_lowercase())
                    .unwrap_or_default()
            };
            if target.is_empty() {
                st.status = if ar {
                    "اختر قاعدة أو اكتب اسم ملف أولًا للاختبار الجاف.".into()
                } else {
                    "Pick a rule or type an exe name first for the dry test.".into()
                };
            } else {
                let matched: Vec<&ProcessInfo> = st
                    .processes
                    .iter()
                    .filter(|p| p.name.to_ascii_lowercase() == target)
                    .collect();
                let cpu: f32 = matched.iter().map(|p| p.cpu_percent).sum();
                let mem: u64 = matched.iter().map(|p| p.memory_bytes).sum();
                st.status = if ar {
                    format!(
                        "اختبار جاف: {} عملية مطابقة لـ{} الآن (معالج {:.1}%، ذاكرة {}). لم يُطبق أي تغيير.",
                        matched.len(),
                        target,
                        cpu,
                        fmt_bytes(mem)
                    )
                } else {
                    format!(
                        "Dry test: {} processes match {} now (CPU {:.1}%, memory {}). Nothing was applied.",
                        matched.len(),
                        target,
                        cpu,
                        fmt_bytes(mem)
                    )
                };
            }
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
            ui.set_refresh_label(
                match (ar, next) {
                    (true, 1000) => "كل ثانية",
                    (true, 2000) => "كل ثانيتين",
                    (true, _) => "كل 5 ثوانٍ",
                    (false, 1000) => "Every 1s",
                    (false, 2000) => "Every 2s",
                    (false, _) => "Every 5s",
                }
                .into(),
            );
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
