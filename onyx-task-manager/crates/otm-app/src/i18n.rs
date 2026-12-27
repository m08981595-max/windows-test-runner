//! UI strings. Copy rules (interface skills): every button says exactly
//! what it does, empty states say what happens next, unavailable data
//! says why — no claim without a source.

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
            launch: "تشغيل برنامج (اكتب مساره)", tree: "شجرة العمليات",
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
            launch: "Launch a program (type its path)", tree: "Process tree",
            confirm: "Confirm", cancel: "Cancel",
            unavailable: "Unavailable", source: "Source",
            select_process: "Pick a process from the list to see its details and available actions.",
            no_results: "No results for this search — clear it or try a shorter name.",
        },
    }
}

pub fn fmt_bytes(b: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut v = b as f64;
    let mut i = 0;
    while v >= 1024.0 && i < UNITS.len() - 1 {
        v /= 1024.0;
        i += 1;
    }
    if i == 0 {
        format!("{} {}", b, UNITS[0])
    } else {
        format!("{:.1} {}", v, UNITS[i])
    }
}

pub fn fmt_rate(b: u64) -> String {
    format!("{}/s", fmt_bytes(b))
}
