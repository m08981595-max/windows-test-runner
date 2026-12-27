//! UI strings. Copy rules (interface skills): every button says exactly
//! what it does, empty states say what happens next, unavailable data
//! says why in plain language with the technical code as a small detail
//! line — no raw English reason shown to an Arabic user, no claim
//! without a source.

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    Ar,
    En,
}

pub struct Strings {
    pub nav: [&'static str; 11],
    pub overview_sub: &'static str,
    pub cpu: &'static str,
    pub ram: &'static str,
    pub gpu: &'static str,
    pub network: &'static str,
    pub top_processes: &'static str,
    pub alerts: &'static str,
    pub no_alerts: &'static str,
    pub first_run: &'static str,
    pub search_hint: &'static str,
    pub end_task: &'static str,
    pub end_tree: &'static str,
    pub priority: &'static str,
    pub affinity: &'static str,
    pub suspend: &'static str,
    pub resume: &'static str,
    pub open_location: &'static str,
    pub properties: &'static str,
    pub copy_pid: &'static str,
    pub copy_path: &'static str,
    pub search_web: &'static str,
    pub launch: &'static str,
    pub tree: &'static str,
    pub confirm: &'static str,
    pub cancel: &'static str,
    pub unavailable: &'static str,
    pub source: &'static str,
    pub select_process: &'static str,
    pub no_results: &'static str,
}

pub fn strings(lang: Lang) -> Strings {
    match lang {
        Lang::Ar => Strings {
            nav: ["الرئيسية", "العمليات", "الأداء", "سجل التطبيقات", "بدء التشغيل",
                  "المستخدمون", "الخدمات", "نافذة الألعاب HUD", "القواعد والملفات",
                  "سجل المشاكل", "الإعدادات"],
            overview_sub: "حال الجهاز الآن — كل رقم بمصدره",
            cpu: "المعالج", ram: "الذاكرة", gpu: "بطاقة الرسوميات", network: "الشبكة",
            top_processes: "أكثر العمليات استهلاكًا للمعالج",
            alerts: "تنبيهات", no_alerts: "لا مشاكل مسجلة الآن",
            first_run: "دي نظرة حية على جهازك من غير أي إعداد. اختر «العمليات» عشان تشوف كل برنامج شغال واستهلاكه.",
            search_hint: "ابحث بالاسم أو PID أو المسار…",
            end_task: "إنهاء المهمة", end_tree: "إنهاء الشجرة كلها",
            priority: "تغيير الأولوية", affinity: "تحديد الأنوية",
            suspend: "تعليق", resume: "استئناف",
            open_location: "فتح موقع الملف", properties: "خصائص الملف",
            copy_pid: "نسخ PID", copy_path: "نسخ المسار", search_web: "بحث عن العملية",
            launch: "مسار برنامج لتشغيله…", tree: "شجرة العمليات",
            confirm: "تأكيد التنفيذ", cancel: "إلغاء",
            unavailable: "غير متاح", source: "المصدر",
            select_process: "اختر عملية من القائمة عشان تشوف تفاصيلها والإجراءات المتاحة عليها.",
            no_results: "لا نتائج لهذا البحث — امسح البحث أو جرّب اسمًا أقصر.",
        },
        Lang::En => Strings {
            nav: ["Overview", "Processes", "Performance", "App history", "Startup",
                  "Users", "Services", "Game HUD", "Rules & Profiles",
                  "Problem Log", "Settings"],
            overview_sub: "Your device right now — every number with its source",
            cpu: "CPU", ram: "Memory", gpu: "GPU", network: "Network",
            top_processes: "Top processes by CPU",
            alerts: "Alerts", no_alerts: "No problems recorded right now",
            first_run: "This is a live view of your device, no setup needed. Open Processes to see every running program and its usage.",
            search_hint: "Search by name, PID or path…",
            end_task: "End task", end_tree: "End whole tree",
            priority: "Change priority", affinity: "Set affinity",
            suspend: "Suspend", resume: "Resume",
            open_location: "Open file location", properties: "File properties",
            copy_pid: "Copy PID", copy_path: "Copy path", search_web: "Search this process",
            launch: "Program path to run…", tree: "Process tree",
            confirm: "Confirm", cancel: "Cancel",
            unavailable: "Unavailable", source: "Source",
            select_process: "Pick a process from the list to see its details and available actions.",
            no_results: "No results for this search — clear it or try a shorter name.",
        },
    }
}

/// Plain-language version of a raw platform reason, plus the raw text as
/// a small technical detail. Returns (headline, detail); detail is empty
/// when the headline already says everything.
pub fn humanize_reason(lang: Lang, raw: &str) -> (String, String) {
    let ar = lang == Lang::Ar;
    let lower = raw.to_ascii_lowercase();
    let headline: Option<&str> = if lower.contains("requires windows")
        || lower.contains("not running on windows")
        || lower.contains("only available on windows")
        || lower.contains("windows etw")
    {
        Some(if ar {
            "متاح على Windows فقط — هذه النسخة تعمل الآن على نظام آخر، فلا قراءة هنا."
        } else {
            "Available on Windows only — this build is running on another OS, so there is no reading here."
        })
    } else if lower.contains("not sampled yet") {
        Some(if ar {
            "جارٍ جمع أول قراءة…"
        } else {
            "Collecting the first reading…"
        })
    } else if lower.contains("permission")
        || lower.contains("access is denied")
        || lower.contains("access denied")
    {
        Some(if ar {
            "الصلاحيات الحالية لا تسمح بهذه القراءة أو الإجراء."
        } else {
            "Current permissions do not allow this reading or action."
        })
    } else if lower.contains("not found") || lower.contains("missing") {
        Some(if ar {
            "المكوّن المطلوب غير موجود على هذا الجهاز."
        } else {
            "The required component is not present on this device."
        })
    } else if lower.contains("not supported") || lower.contains("unsupported") {
        Some(if ar {
            "هذا الجهاز أو النظام لا يدعم هذه القراءة."
        } else {
            "This device or OS does not support this reading."
        })
    } else {
        None
    };
    match headline {
        Some(h) => (h.to_string(), raw.trim().to_string()),
        None => {
            if ar {
                // Never show a raw English sentence as the main text.
                (
                    "غير متاح على هذا الجهاز حاليًا.".to_string(),
                    raw.trim().to_string(),
                )
            } else {
                (raw.trim().to_string(), String::new())
            }
        }
    }
}

/// One-line form: headline, then the technical detail in parentheses on
/// its own small line (callers render the whole string; the detail line
/// is prefixed so it reads as detail, not as the message).
pub fn humanize_line(lang: Lang, raw: &str) -> String {
    let (head, detail) = humanize_reason(lang, raw);
    if detail.is_empty() || detail == head {
        head
    } else {
        format!("{head}\n({detail})")
    }
}

/// Wrap an LTR token (number+unit, path, mount) in bidi isolates so it
/// keeps its internal order inside an Arabic sentence.
pub fn ltr(s: &str) -> String {
    format!("\u{2066}{s}\u{2069}")
}

pub fn fmt_bytes(b: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut v = b as f64;
    let mut i = 0;
    while v >= 1024.0 && i < UNITS.len() - 1 {
        v /= 1024.0;
        i += 1;
    }
    let raw = if i == 0 {
        format!("{} {}", b, UNITS[0])
    } else {
        format!("{:.1} {}", v, UNITS[i])
    };
    ltr(&raw)
}

pub fn fmt_rate(b: u64) -> String {
    // fmt_bytes already isolates; keep the /s inside the isolate.
    let inner = fmt_bytes(b);
    let inner = inner
        .trim_start_matches('\u{2066}')
        .trim_end_matches('\u{2069}');
    ltr(&format!("{inner}/s"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_reason_is_plain_arabic_with_tech_detail() {
        let (head, detail) = humanize_reason(
            Lang::Ar,
            "list_gpus requires Windows; this build is not running on Windows",
        );
        assert!(head.contains("Windows فقط"));
        assert!(detail.contains("list_gpus"));
    }

    #[test]
    fn unknown_reason_never_raw_english_headline_in_arabic() {
        let (head, detail) = humanize_reason(Lang::Ar, "some driver quirk 0x1234");
        assert!(!head.contains("driver"));
        assert!(detail.contains("0x1234"));
    }

    #[test]
    fn bytes_are_bidi_isolated() {
        let s = fmt_bytes(1536);
        assert!(s.starts_with('\u{2066}') && s.ends_with('\u{2069}'));
        assert!(s.contains("1.5 KB"));
        assert!(fmt_rate(2048).contains("2.0 KB/s"));
    }
}
