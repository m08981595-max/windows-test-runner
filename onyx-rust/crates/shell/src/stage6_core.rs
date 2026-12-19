//! مرحلة 6 — «متصفح يُعتمد عليه»: منطق نقي وقابل للاختبار
//! لتعليق التبويبات واسترداد الجلسة بعد انهيار وتقارير
//! الأعطال المحلية والاستيراد الرسمي والتحديث بجانب الحالي
//! والطباعة/PDF والوسائط/DRM وإمكانية الوصول/RTL.
//!
//! الدراسة من مصدر Brave (بند 23، التفاصيل والمسارات في
//! `docs/CORE-STAGE6-AR.md`): موفر الذاكرة وتعليق التبويبات
//! سلوك Chromium يرثه Brave (لا منطق Brave خاص به تقريبًا)،
//! استعادة الجلسة افتراضيًا «آخر جلسة» في
//! `browser/brave_profile_prefs.cc` ‏(`kRestoreOnStartup` =
//! `kPrefValueLast`)، Widevine إيقاف افتراضيًا
//! (`brave.widevine_opted_in=false` في
//! `browser/widevine/widevine_utils.cc`) ولا يُفعَّل إلا
//! بموافقة عند طلب DRM، استيراد كلمات مرور Brave من
//! `Login Data` المشفر لا يعمل على ويندوز أصلًا
//! (`browser/importer/brave_password_importer.h`) فلا كسر
//! تشفير عندنا: CSV تصدير رسمي فقط، وتقارير الأعطال في
//! Brave تطلب إذن إرسال (`crash_report_permission_ask_dialog`)
//! فعندنا محلية بلا إرسال أصلًا في هذه الشريحة.

use std::path::{Path, PathBuf};

use crate::data_stage4::{HistoryRecord, HistoryStore};
use crate::stage6::{
    decide_update, host_os_architecture, parse_update_manifest, valid_version, UpdateDecision,
};
use crate::wallet_stage5::sha256_hex;

// ---------- تعليق تبويبات مضبوط لجهاز 8GB ----------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MemorySaverMode {
    Off,
    /// افتراضي: تعليق بعد 30 دقيقة خمول، وتحت ضغط بعد 5.
    Moderate,
    /// أقصى: تعليق بعد 5 دقائق، وتحت ضغط بعد دقيقة.
    Maximum,
}

impl MemorySaverMode {
    /// قراءة ملف إعدادات قديم/تالف: الافتراضي المعتدل.
    pub fn from_key(s: &str) -> Self {
        Self::try_from_key(s).unwrap_or(Self::Moderate)
    }
    /// فعل واجهة صريح: قيمة غير صالحة تُرفض ولا تتحول
    /// صامتًا لوضع آخر (نفس درس S6-05 في مدى المسح).
    pub fn try_from_key(s: &str) -> Option<Self> {
        match s {
            "off" => Some(Self::Off),
            "moderate" => Some(Self::Moderate),
            "maximum" => Some(Self::Maximum),
            _ => None,
        }
    }
    pub fn key(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Moderate => "moderate",
            Self::Maximum => "maximum",
        }
    }
    pub fn idle_threshold_seconds(self, memory_pressure: bool) -> Option<u64> {
        match (self, memory_pressure) {
            (Self::Off, _) => None,
            (Self::Moderate, false) => Some(1800),
            (Self::Moderate, true) => Some(300),
            (Self::Maximum, false) => Some(300),
            (Self::Maximum, true) => Some(60),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SuspendCandidate {
    pub index: usize,
    pub idle_seconds: u64,
    pub pinned: bool,
    pub audible: bool,
    pub has_unsaved_form: bool,
    pub is_active: bool,
    pub is_internal: bool,
    pub already_suspended: bool,
    /// تقدير ذاكرة التبويب إن عُرف (MB)، وإلا 0.
    pub estimated_mb: u64,
}

/// هل يُعلَّق هذا التبويب؟ لا نشط/مثبت/صوتي/نموذج غير
/// محفوظ/داخلي/معلَّق أصلًا — كاستثناءات Memory Saver.
pub fn tab_should_suspend(
    tab: &SuspendCandidate,
    mode: MemorySaverMode,
    memory_pressure: bool,
) -> bool {
    if tab.is_active
        || tab.pinned
        || tab.audible
        || tab.has_unsaved_form
        || tab.is_internal
        || tab.already_suspended
    {
        return false;
    }
    match mode.idle_threshold_seconds(memory_pressure) {
        Some(t) => tab.idle_seconds >= t,
        None => false,
    }
}

/// اختيار المعلَّقين: الأقدم خمولًا أولًا، ولا نتجاوز ما
/// يلزم لبلوغ ميزانية ذاكرة التبويبات الخلفية (MB) إن
/// حُددت؛ بلا ميزانية كل المؤهلين. لجهاز 8GB الميزانية
/// المقترحة للخلفية 1536MB (تترك للنظام/النشط/GPU).
pub fn select_suspend_candidates(
    tabs: &[SuspendCandidate],
    mode: MemorySaverMode,
    memory_pressure: bool,
    background_budget_mb: Option<u64>,
) -> Vec<usize> {
    let mut eligible: Vec<&SuspendCandidate> = tabs
        .iter()
        .filter(|t| tab_should_suspend(t, mode, memory_pressure))
        .collect();
    eligible.sort_by_key(|t| std::cmp::Reverse(t.idle_seconds));
    let Some(budget) = background_budget_mb else {
        return eligible.iter().map(|t| t.index).collect();
    };
    let background_mb: u64 = tabs
        .iter()
        .filter(|t| !t.is_active && !t.already_suspended)
        .fold(0u64, |acc, t| acc.saturating_add(t.estimated_mb));
    if background_mb <= budget {
        return Vec::new();
    }
    let mut freed = 0u64;
    let mut out = Vec::new();
    for t in eligible {
        // saturating: تقدير 0 يُحسب 1 في freed فقد يتجاوز
        // background_mb مع تبويبات كثيرة — لا underflow أبدًا.
        if background_mb.saturating_sub(freed) <= budget {
            break;
        }
        freed = freed.saturating_add(t.estimated_mb.max(1));
        out.push(t.index);
    }
    out
}

/// ضغط ذاكرة على جهاز 8GB: المتاح أقل من 1.5GB أو
/// المستعمل فوق 80% من الكلي.
pub fn memory_pressure(total_mb: u64, available_mb: u64) -> bool {
    if total_mb == 0 {
        return false;
    }
    available_mb < 1536 || (available_mb as u128) * 5 < total_mb as u128
}

// ---------- جلسة واسترداد بعد انهيار ----------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionTab {
    pub url: String,
    pub title: String,
    pub pinned: bool,
    pub suspended: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SessionSnapshot {
    pub tabs: Vec<SessionTab>,
    pub active: usize,
    /// كُتبت عند إغلاق نظيف؛ غيابها مع تبويبات = انهيار.
    pub clean_exit: bool,
}

fn esc_field(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace('\t', "\\t")
        .replace('\n', "\\n")
        .replace('\r', "\\r")
}
fn unesc_field(s: &str) -> String {
    let mut out = String::new();
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('t') => out.push('\t'),
                Some('n') => out.push('\n'),
                Some('r') => out.push('\r'),
                Some(other) => out.push(other),
                None => out.push('\\'),
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// S6-07: رابط داخلي `onyx://` يُحفظ بلا query/fragment
/// أبدًا — أفعاله تحمل أسرارًا (master/show/confirm) ولا
/// يجوز أن تستقر في `session.txt` الصريح أو تُعاد عند
/// الاسترداد. روابط الويب تحتفظ بـqueryها (جزء من الصفحة
/// كما في Brave).
fn session_safe_url(url: &str) -> &str {
    if url.starts_with("onyx://") {
        url.split(['?', '#']).next().unwrap_or(url)
    } else {
        url
    }
}

/// صيغة جلسة v1: سطر رأس ثم تبويب في كل سطر. روابط
/// `data:` (صفحاتنا الداخلية مرسومة) لا تُحفظ أبدًا؛
/// الداخلية تُحفظ بصيغة `onyx://` فقط وبلا query.
pub fn serialize_session(s: &SessionSnapshot) -> String {
    // active يُعاد حسابه على التبويبات المحفوظة فعلًا:
    // تخطي data:/فارغ قبل النشط كان يزحزح المؤشر لتبويب
    // آخر عند الاسترداد (S6-07).
    let kept: Vec<&SessionTab> = s
        .tabs
        .iter()
        .filter(|t| !t.url.starts_with("data:") && !t.url.is_empty())
        .collect();
    let active_kept = s
        .tabs
        .iter()
        .take(s.active.min(s.tabs.len()))
        .filter(|t| !t.url.starts_with("data:") && !t.url.is_empty())
        .count()
        .min(kept.len().saturating_sub(1));
    let mut out = format!(
        "onyx-session-v1\tclean={}\tactive={}\n",
        if s.clean_exit { 1 } else { 0 },
        active_kept
    );
    for t in kept {
        out.push_str(&format!(
            "{}\t{}\t{}\t{}\n",
            esc_field(session_safe_url(&t.url)),
            esc_field(&t.title),
            if t.pinned { 1 } else { 0 },
            if t.suspended { 1 } else { 0 }
        ));
    }
    out
}

pub fn parse_session(text: &str) -> Option<SessionSnapshot> {
    let mut lines = text.lines();
    let head = lines.next()?;
    let mut snap = SessionSnapshot::default();
    if let Some(rest) = head.strip_prefix("onyx-session-v1") {
        for part in rest.split('\t').filter(|p| !p.is_empty()) {
            if let Some(v) = part.strip_prefix("clean=") {
                snap.clean_exit = v == "1";
            } else if let Some(v) = part.strip_prefix("active=") {
                snap.active = v.parse().unwrap_or(0);
            }
        }
    } else {
        // صيغة الشريحة الأولى: رابط في كل سطر، بلا علامة
        // إغلاق نظيف فتُعامل كجلسة قابلة للاسترداد.
        for line in std::iter::once(head).chain(lines) {
            let url = line.trim();
            if !url.is_empty() && !url.starts_with("data:") {
                snap.tabs.push(SessionTab {
                    url: session_safe_url(url).to_string(),
                    title: String::new(),
                    pinned: false,
                    suspended: false,
                });
            }
        }
        return Some(snap);
    }
    for line in lines.filter(|l| !l.is_empty()) {
        let f: Vec<&str> = line.split('\t').collect();
        if f.is_empty() {
            continue;
        }
        let url = unesc_field(f[0]);
        if url.is_empty() || url.starts_with("data:") {
            continue;
        }
        snap.tabs.push(SessionTab {
            // ملف جلسة قديم قد يحمل query فعل داخلي بسر:
            // يُجرَّد عند القراءة أيضًا لا عند الكتابة فقط.
            url: session_safe_url(&url).to_string(),
            title: f.get(1).map(|s| unesc_field(s)).unwrap_or_default(),
            pinned: f.get(2).map(|s| *s == "1").unwrap_or(false),
            suspended: f.get(3).map(|s| *s == "1").unwrap_or(false),
        });
    }
    if snap.active >= snap.tabs.len() {
        snap.active = snap.tabs.len().saturating_sub(1);
    }
    Some(snap)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StartupDecision {
    FreshStart,
    RestoreLastSession,
    /// إغلاق غير نظيف: استرداد + إشعار وتقرير عطل محلي.
    RecoverAfterCrash,
}

/// افتراضي Brave: استعادة آخر جلسة؛ الانهيار يُسترد مع
/// إشعار لا صمتًا، والإيقاف الصريح للمستخدم يُحترم.
pub fn startup_decision(prev: Option<&SessionSnapshot>, restore_enabled: bool) -> StartupDecision {
    let Some(prev) = prev else {
        return StartupDecision::FreshStart;
    };
    if prev.tabs.is_empty() || !restore_enabled {
        return StartupDecision::FreshStart;
    }
    if prev.clean_exit {
        StartupDecision::RestoreLastSession
    } else {
        StartupDecision::RecoverAfterCrash
    }
}

/// كتابة ذرية آمنة بإعادة استعمال كتابة الخزنة
/// (C6-FINAL-INT/REVSEC-03): مؤقت عشوائي الاسم
/// `create_new` بصلاحيات 0600 وfsync وrename ذري،
/// فلا رابط `.tmp` متوقع مزروع يُتبع ولا وجهة رابط
/// تُكتب من خلالها — النمط المحلي القديم
/// (`with_extension("tmp")` + `fs::write`) كان يتبعهما.
/// ملفات مرحلتي 6 و7 كلها 0600 الآن كملفات البروفايل.
pub fn write_atomic(path: &Path, text: &str) -> std::io::Result<()> {
    write_atomic_bytes(path, text.as_bytes())
}

pub fn write_atomic_bytes(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    crate::vault::write_sealed_atomic(path, bytes)
}

/// هل `dir` ابن مباشر فعلي لـ`root` بعد حل الروابط
/// الرمزية؟ فحص معجمي وحده لا يرى symlink مزروعًا.
fn dir_inside(dir: &Path, root: &Path) -> bool {
    // رفض صريح إن كان المجلد نفسه رابطًا (symlink/
    // reparse) قبل الحل: canonicalize وحده يعتمد على
    // حلّ المنصة للروابط، والفحص المباشر دفاع ثانٍ
    // لا يضعف شيئًا — مجلد إصدار شرعي ليس رابطًا أبدًا.
    if std::fs::symlink_metadata(dir)
        .map(|m| m.file_type().is_symlink())
        .unwrap_or(true)
        || std::fs::read_link(dir).is_ok()
    {
        return false;
    }
    match (std::fs::canonicalize(dir), std::fs::canonicalize(root)) {
        (Ok(d), Ok(r)) => d.parent() == Some(r.as_path()),
        _ => false,
    }
}

// ---------- تقارير أعطال محلية بلا إرسال ----------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CrashReport {
    pub at_unix: i64,
    pub version: String,
    pub tabs_open: usize,
    pub reason: String,
}

/// تنقية رابط لتقرير: المضيف فقط، لا مسار ولا query ولا
/// بيانات اعتماد — لا تسريب في تقرير محلي حتى.
pub fn sanitize_url_for_report(url: &str) -> String {
    // مخطط غير http/https (داخلي onyx:// أو غيره) لا مضيف
    // له في التقرير؛ والمخطط لا حساسية لحالة أحرفه —
    // `HTTPS://` كان يخرج مضيفًا زائفًا «HTTPS:».
    let lower = url.to_ascii_lowercase();
    let rest = if let Some(r) = lower.strip_prefix("https://") {
        &url[url.len() - r.len()..]
    } else if let Some(r) = lower.strip_prefix("http://") {
        &url[url.len() - r.len()..]
    } else {
        return "internal".to_string();
    };
    let host = rest
        .split(['/', '?', '#'])
        .next()
        .unwrap_or("")
        .rsplit('@')
        .next()
        .unwrap_or("");
    if host.is_empty() {
        "internal".to_string()
    } else {
        host.to_string()
    }
}

pub fn render_crash_report(r: &CrashReport, tab_urls: &[String]) -> String {
    let mut hosts: Vec<String> = tab_urls
        .iter()
        .map(|u| sanitize_url_for_report(u))
        .collect();
    hosts.sort();
    hosts.dedup();
    format!(
        "onyx-crash-report-v1\nat_unix={}\nversion={}\ntabs_open={}\nreason={}\nhosts={}\nsent=false\n",
        r.at_unix,
        r.version,
        r.tabs_open,
        r.reason.replace('\n', " "),
        hosts.join(",")
    )
}

/// حفظ تقرير في `crashes/` مع تدوير لآخر `keep`؛ لا أي
/// مسار شبكة هنا — الإرسال غير موجود في هذه الشريحة،
/// وموافقة المستخدم شرط أي إرسال مستقبلي (كحوار Brave).
pub fn save_crash_report(
    profile_dir: &Path,
    report: &CrashReport,
    tab_urls: &[String],
    keep: usize,
) -> std::io::Result<PathBuf> {
    let dir = profile_dir.join("crashes");
    std::fs::create_dir_all(&dir)?;
    // تقريران في نفس الثانية لا يكتب أحدهما فوق الآخر.
    let mut path = dir.join(format!("crash-{}.txt", report.at_unix));
    let mut n = 2;
    while path.exists() {
        path = dir.join(format!("crash-{}-{n}.txt", report.at_unix));
        n += 1;
    }
    write_atomic(&path, &render_crash_report(report, tab_urls))?;
    let mut files: Vec<PathBuf> = std::fs::read_dir(&dir)?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| {
            p.file_name()
                .map(|n| n.to_string_lossy().starts_with("crash-"))
                .unwrap_or(false)
        })
        .collect();
    // ترتيب رقمي بالطابع: المعجمي كان يحذف crash-100
    // قبل crash-99 فيدور الأحدث لا الأقدم.
    files.sort_by_key(|p| crash_sort_key(p));
    while files.len() > keep.max(1) {
        let old = files.remove(0);
        let _ = std::fs::remove_file(old);
    }
    Ok(path)
}

/// مفتاح ترتيب تقرير: (طابع رقمي، لاحقة نفس الثانية).
fn crash_sort_key(path: &Path) -> (i64, u64) {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let stem = name
        .strip_prefix("crash-")
        .and_then(|s| s.strip_suffix(".txt"))
        .unwrap_or("");
    let mut parts = stem.splitn(2, '-');
    let at: i64 = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    let seq: u64 = parts.next().and_then(|s| s.parse().ok()).unwrap_or(1);
    (at, seq)
}

pub fn list_crash_reports(profile_dir: &Path) -> Vec<String> {
    let dir = profile_dir.join("crashes");
    let mut names: Vec<String> = std::fs::read_dir(&dir)
        .map(|rd| {
            rd.filter_map(|e| e.ok())
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .filter(|n| n.starts_with("crash-"))
                .collect()
        })
        .unwrap_or_default();
    names.sort_by_key(|n| crash_sort_key(Path::new(n)));
    names
}

// ---------- استيراد سجل من Chromium/Brave ----------

/// استيراد مع قصّ احتفاظ الأصل فورًا (جسر browser-data
/// عبر `data_stage4`، TEAM6-DATA §2.1): `retention_days_pref`
/// قيمة pref ‏`brave.history.retention_days` من سجل prefs
/// عند المستدعي (افتراضي الجسر 90، و-1 للأبد)؛ يعيد
/// (المضاف، المقصوص) ليحفظ المستدعي الملف مقصوصًا.
/// الاستيراد وحده بلا قصّ باقٍ لمن لا يملك قيمة pref بعد،
/// فلا افتراض صامت يلغي اختيار «للأبد».
pub fn import_chromium_history_with_retention(
    history_sqlite_path: &Path,
    store: &mut HistoryStore,
    limit: usize,
    now_unix: i64,
    retention_days_pref: i32,
) -> Result<(usize, usize), String> {
    let added = import_chromium_history(history_sqlite_path, store, limit)?;
    let pruned = store.prune_expired(now_unix, retention_days_pref);
    Ok((added, pruned))
}

/// استيراد سجل من ملف `History` ‏(SQLite غير مشفر) بقراءة
/// نسخة منسوخة فقط — لا فتح للأصل (قد يكون مقفولًا)، ولا
/// لمس `Login Data` المشفر أبدًا. وقت Chromium: ميكروثانية
/// منذ 1601؛ التحويل لثواني Unix بطرح 11644473600.
pub fn import_chromium_history(
    history_sqlite_path: &Path,
    store: &mut HistoryStore,
    limit: usize,
) -> Result<usize, String> {
    // S6-09: مجلد مؤقت فريد غير متوقع، ونسخ -wal/-shm مع
    // الأصل حتى لا يضيع أحدث سجل لم يُدمج بعد في القاعدة.
    let uniq = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let tmp_dir =
        std::env::temp_dir().join(format!("onyx-history-import-{}-{uniq}", std::process::id()));
    std::fs::create_dir(&tmp_dir).map_err(|e| e.to_string())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&tmp_dir, std::fs::Permissions::from_mode(0o700));
    }
    let tmp = tmp_dir.join("History");
    let copy_result = (|| -> Result<(), String> {
        std::fs::copy(history_sqlite_path, &tmp).map_err(|e| e.to_string())?;
        for suffix in ["-wal", "-shm"] {
            let side = format!("{}{suffix}", history_sqlite_path.display());
            if std::path::Path::new(&side).exists() {
                let _ = std::fs::copy(&side, format!("{}{suffix}", tmp.display()));
            }
        }
        Ok(())
    })();
    if let Err(e) = copy_result {
        let _ = std::fs::remove_dir_all(&tmp_dir);
        return Err(e);
    }
    let result = (|| {
        let conn =
            rusqlite::Connection::open_with_flags(&tmp, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
                .map_err(|e| e.to_string())?;
        let mut stmt = conn
            .prepare(
                "SELECT url, title, last_visit_time FROM urls \
                 ORDER BY last_visit_time DESC LIMIT ?1",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([limit as i64], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1).unwrap_or_default(),
                    row.get::<_, i64>(2).unwrap_or(0),
                ))
            })
            .map_err(|e| e.to_string())?;
        let mut added = 0;
        for row in rows {
            let (url, title, chrome_us) = row.map_err(|e| e.to_string())?;
            if !(url.starts_with("http://") || url.starts_with("https://")) {
                continue;
            }
            if store.records.iter().any(|r| r.url == url) {
                continue;
            }
            let unix = (chrome_us / 1_000_000).saturating_sub(11_644_473_600);
            store.records.push(HistoryRecord {
                url,
                title,
                visited_unix: unix.max(0),
            });
            added += 1;
        }
        Ok(added)
    })();
    let _ = std::fs::remove_dir_all(&tmp_dir);
    result
}

// ---------- تحديث/مثبّت محلي قابل للاختبار ----------

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InstallOutcome {
    InstalledBeside { version: String },
    UpToDate,
    Rejected(String),
    RolledBack { version: String },
}

/// تثبيت بجانب الحالي في `root/versions/<version>/` مع
/// مؤشر `current.txt` ذري؛ البروفايل خارج `root` ولا
/// يُمس. حزمة ببصمة خاطئة تُرفض قبل أي كتابة. هذا تنفيذ
/// محلي قابل للاختبار لا مثبت ويندوز ولا نشر.
pub fn install_update_beside(
    root: &Path,
    current_version: &str,
    channel: &str,
    manifest_json: &str,
    package_bytes: &[u8],
) -> InstallOutcome {
    install_update_beside_for_arch(
        root,
        current_version,
        channel,
        manifest_json,
        package_bytes,
        host_os_architecture(),
    )
}

/// كما [`install_update_beside`] بمعمارية صريحة: قناة
/// البيان المطبّعة تُطابَق مع قناة البناء بقواعد جسر
/// updater (`release`+x86_64 يقبل `stable`، وarm64 يطلب
/// `stable-arm64`) لا مقارنة خام (TEAM6-DATA §2.6).
pub fn install_update_beside_for_arch(
    root: &Path,
    current_version: &str,
    channel: &str,
    manifest_json: &str,
    package_bytes: &[u8],
    os_architecture: &str,
) -> InstallOutcome {
    let manifest = match parse_update_manifest(manifest_json) {
        Ok(m) => m,
        Err(e) => return InstallOutcome::Rejected(format!("manifest: {e}")),
    };
    match decide_update(
        current_version,
        channel,
        os_architecture,
        &manifest,
        package_bytes,
    ) {
        UpdateDecision::UpToDate => InstallOutcome::UpToDate,
        UpdateDecision::RejectChecksum => InstallOutcome::Rejected("checksum-or-size".into()),
        UpdateDecision::RejectChannel => InstallOutcome::Rejected("channel".into()),
        UpdateDecision::InstallBeside { version } => {
            if !valid_version(&version) || !valid_version(current_version) {
                return InstallOutcome::Rejected("version-format".into());
            }
            let versions_root = root.join("versions");
            let dir = versions_root.join(&version);
            // حصر المسار داخل versions/ بعد التطبيع المعجمي
            if dir.parent() != Some(versions_root.as_path()) {
                return InstallOutcome::Rejected("version-path".into());
            }
            if dir.join("package.bin").exists() {
                let existing = std::fs::read(dir.join("package.bin")).unwrap_or_default();
                if existing != package_bytes {
                    return InstallOutcome::Rejected("version-exists-different".into());
                }
            }
            if std::fs::create_dir_all(&dir).is_err() {
                return InstallOutcome::Rejected("mkdir".into());
            }
            // S6-03: مجلد إصدار مزروع كرابط رمزي لخارج
            // versions/ يُرفض بعد الحل الفعلي للمسار، لا
            // بالفحص المعجمي وحده.
            if !dir_inside(&dir, &versions_root) {
                return InstallOutcome::Rejected("version-path".into());
            }
            // الحزمة تُكتب ذريًا (rename يستبدل أي رابط
            // رمزي مزروع باسم package.bin ولا يتبعه لخارج
            // المجلد) وتُعاد قراءتها وبصمتها قبل التبديل.
            let pkg = dir.join("package.bin");
            if write_atomic_bytes(&pkg, package_bytes).is_err() {
                return InstallOutcome::Rejected("write-package".into());
            }
            let reread = std::fs::read(&pkg).unwrap_or_default();
            if sha256_hex(&reread) != manifest.sha256_hex {
                // لا حذف لمجلد إصدار كان موجودًا قبلنا؛
                // نحذف حزمتنا فقط عندها.
                if dir.join("manifest.json").exists() {
                    let _ = std::fs::remove_file(&pkg);
                } else {
                    let _ = std::fs::remove_dir_all(&dir);
                }
                return InstallOutcome::Rejected("reread-checksum".into());
            }
            if write_atomic(&dir.join("manifest.json"), manifest_json).is_err() {
                return InstallOutcome::Rejected("write-manifest".into());
            }
            // السابق يُحفظ للتراجع حتى تنجح أول إقلاعة، مع
            // علامة وجود داخل versions/ يتحقق منها التراجع.
            let prev_dir = versions_root.join(current_version);
            let _ = std::fs::create_dir_all(&prev_dir);
            if !dir_inside(&prev_dir, &versions_root) {
                return InstallOutcome::Rejected("previous-path".into());
            }
            let _ = write_atomic(
                &prev_dir.join("previous.marker"),
                &format!("{current_version}\n"),
            );
            let _ = write_atomic(&root.join("previous.txt"), &format!("{current_version}\n"));
            if write_atomic(&root.join("current.txt"), &format!("{version}\n")).is_err() {
                return InstallOutcome::Rejected("switch-pointer".into());
            }
            InstallOutcome::InstalledBeside { version }
        }
    }
}

/// أرشفة حزمة الإصدار الحالي (الثنائي الشغال نفسه) قبل
/// أول تحديث حتى يعمل أول تراجع (CORE-HARDENING §10-18):
/// بلا أرشفة كان previous.marker وحده ويرفضه التراجع
/// بصراحة. لا نضعف فحص VIS-08؛ نوفّر الحزمة الحقيقية
/// ببيان وبصمة. إن وُجدت حزمة صالحة أصلًا لا تُستبدل.
pub fn archive_current_package(root: &Path, current_version: &str, self_path: &Path) -> bool {
    if !valid_version(current_version) {
        return false;
    }
    let versions_root = root.join("versions");
    let dir = versions_root.join(current_version);
    // MERGE-05: أرشفة موجودة لا تُقبل بوجود الملفين وحده؛
    // تُفحص بصمتها وحجمها وإصدار بيانها كما يفحصها
    // التراجع، والتالفة تُعاد أرشفتها من الثنائي الشغال
    // بدل تمريرها حتى لحظة التراجع.
    let existing_ok = (|| {
        let manifest_text = std::fs::read_to_string(dir.join("manifest.json")).ok()?;
        let manifest = parse_update_manifest(&manifest_text).ok()?;
        if manifest.version != current_version {
            return None;
        }
        let pkg = std::fs::read(dir.join("package.bin")).ok()?;
        (!pkg.is_empty()
            && pkg.len() as u64 == manifest.size_bytes
            && sha256_hex(&pkg) == manifest.sha256_hex)
            .then_some(())
    })()
    .is_some();
    if existing_ok {
        return true; // مؤرشفة صالحة من تثبيتها الأصلي
    }
    let Ok(bytes) = std::fs::read(self_path) else {
        return false;
    };
    if bytes.is_empty() || std::fs::create_dir_all(&dir).is_err() {
        return false;
    }
    if !dir_inside(&dir, &versions_root) {
        return false;
    }
    if write_atomic_bytes(&dir.join("package.bin"), &bytes).is_err() {
        return false;
    }
    let manifest = format!(
        "{{\"version\":\"{current_version}\",\"sha256\":\"{}\",\"size\":{},\"channel\":\"stable\"}}",
        sha256_hex(&bytes),
        bytes.len()
    );
    write_atomic(&dir.join("manifest.json"), &manifest).is_ok()
}

/// تراجع: إعادة المؤشر للسابق إن وُجدت نسخته؛ البروفايل
/// لا يُمس في الحالين.
pub fn rollback_update(root: &Path) -> InstallOutcome {
    let prev = std::fs::read_to_string(root.join("previous.txt"))
        .unwrap_or_default()
        .trim()
        .to_string();
    if prev.is_empty() || !valid_version(&prev) {
        return InstallOutcome::Rejected("previous-format".into());
    }
    // S6-03/VIS-08: لا تراجع أعمى ولا بعلامة نصية وحدها؛
    // النسخة السابقة موجودة فعلًا داخل versions/ بحزمة
    // وبيان وبصمة مطابقة. علامة previous.marker وحدها
    // (قابلة للزرع محليًا) لا تكفي أبدًا.
    let prev_dir = root.join("versions").join(&prev);
    if !prev_dir.is_dir() || !dir_inside(&prev_dir, &root.join("versions")) {
        return InstallOutcome::Rejected("previous-missing".into());
    }
    let package_ok = (|| {
        let manifest_text = std::fs::read_to_string(prev_dir.join("manifest.json")).ok()?;
        let manifest = parse_update_manifest(&manifest_text).ok()?;
        if manifest.version != prev {
            return None;
        }
        let pkg = std::fs::read(prev_dir.join("package.bin")).ok()?;
        // الحجم المعلن جزء من التحقق لا البصمة وحدها:
        // بيان متناقض داخليًا لا يصلح سند تراجع.
        (pkg.len() as u64 == manifest.size_bytes && sha256_hex(&pkg) == manifest.sha256_hex)
            .then_some(())
    })()
    .is_some();
    if !package_ok {
        return InstallOutcome::Rejected("previous-unverified".into());
    }
    if write_atomic(&root.join("current.txt"), &format!("{prev}\n")).is_err() {
        return InstallOutcome::Rejected("switch-pointer".into());
    }
    InstallOutcome::RolledBack { version: prev }
}

pub fn current_installed_version(root: &Path, fallback: &str) -> String {
    std::fs::read_to_string(root.join("current.txt"))
        .map(|s| s.trim().to_string())
        .ok()
        .filter(|s| valid_version(s))
        .unwrap_or_else(|| fallback.to_string())
}

// ---------- PDF وطباعة ----------

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PrintSettings {
    pub landscape: bool,
    pub print_background: bool,
    pub scale: f64,
    pub margin_top_mm: f64,
    pub margin_bottom_mm: f64,
    pub margin_left_mm: f64,
    pub margin_right_mm: f64,
}

impl Default for PrintSettings {
    fn default() -> Self {
        // A4 بهوامش Chromium الافتراضية تقريبًا (10مم).
        Self {
            landscape: false,
            print_background: false,
            scale: 1.0,
            margin_top_mm: 10.0,
            margin_bottom_mm: 10.0,
            margin_left_mm: 10.0,
            margin_right_mm: 10.0,
        }
    }
}

impl PrintSettings {
    pub fn validated(mut self) -> Self {
        // NaN/لانهاية لا تمر عبر clamp (تخرج NaN كما هي)
        // فتُستبدل بالافتراضي قبل الحصر.
        if !self.scale.is_finite() {
            self.scale = 1.0;
        }
        self.scale = self.scale.clamp(0.25, 2.0);
        for m in [
            &mut self.margin_top_mm,
            &mut self.margin_bottom_mm,
            &mut self.margin_left_mm,
            &mut self.margin_right_mm,
        ] {
            if !m.is_finite() {
                *m = 10.0;
            }
            *m = m.clamp(0.0, 50.0);
        }
        self
    }
    /// أبعاد A4 بالمليمتر بحسب الاتجاه.
    pub fn page_mm(&self) -> (f64, f64) {
        if self.landscape {
            (297.0, 210.0)
        } else {
            (210.0, 297.0)
        }
    }
}

/// اسم ملف PDF آمن داخل مجلد التنزيلات فقط: لا مسارات
/// ولا `..` ولا امتداد غير pdf.
pub fn safe_pdf_file_name(title: &str) -> String {
    let mut name: String = title
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '-' || c == '_' || c == ' ' {
                c
            } else {
                '_'
            }
        })
        .collect();
    name = name.trim().trim_matches(['.', ' ']).to_string();
    if name.is_empty() {
        name = "page".to_string();
    }
    // قص على حد حرف لا بايت: truncate(80) كان يذعر
    // (panic) مع عنوان عربي طويل يقطع حرفًا متعدد البايتات.
    if name.len() > 80 {
        let mut cut = 80;
        while !name.is_char_boundary(cut) {
            cut -= 1;
        }
        name.truncate(cut);
        name = name.trim_end_matches(['.', ' ']).to_string();
        if name.is_empty() {
            name = "page".to_string();
        }
    }
    // أسماء ويندوز المحجوزة (S6-09: CON.pdf) تُسبق بشرطة.
    let stem = name.split('.').next().unwrap_or("").to_ascii_uppercase();
    if matches!(
        stem.as_str(),
        "CON"
            | "PRN"
            | "AUX"
            | "NUL"
            | "COM1"
            | "COM2"
            | "COM3"
            | "COM4"
            | "COM5"
            | "COM6"
            | "COM7"
            | "COM8"
            | "COM9"
            | "LPT1"
            | "LPT2"
            | "LPT3"
            | "LPT4"
            | "LPT5"
            | "LPT6"
            | "LPT7"
            | "LPT8"
            | "LPT9"
    ) {
        name = format!("_{name}");
    }
    format!("{name}.pdf")
}

// ---------- وسائط وDRM ----------

/// قرار Widevine بفروع الأصل كاملة عبر جسر media
/// المربوط في `data_stage4` (TEAM6-DATA §2.4)، بدل
/// القرار المحلي الثلاثي السابق الذي كان يعرض التفعيل
/// في ملف Tor وعلى Linux غير x64 وقبل أن تطلب الصفحة
/// Widevine أصلًا: `drm_decision(flags, is_tor_profile,
/// widevine_opted_in, ask_widevine_install,
/// page_requested_widevine)`. أسماء prefَي الموافقة/
/// السؤال وافتراضي السؤال من الجسر نفسه
/// (`WIDEVINE_OPTED_IN_PREF`/`ASK_WIDEVINE_INSTALL_PREF`/
/// `ASK_WIDEVINE_INSTALL_DEFAULT` في `data_stage4`)؛
/// سجل prefs وقراءته عند مالكه، وثنائي Widevine وتفعيل
/// CDM يحتاجان مقابلًا عندنا (SPEC بند 6) فلا تثبيت صامت.
pub use crate::data_stage4::{drm_decision, DrmOptInDecision};
/// أعلام بناء المنصة التي يطلبها الجسر؛ `data_stage4`
/// لا يعيد تصديرها فتأتي من حزمة media المعتمدة مباشرة.
pub use onyx_rust_media::bounds::BuildFlags;

/// أعلام بناء هذا الهدف: المنصة والمعمارية من هدف
/// الترجمة، ومكوّن Widevine مفعّل بلا حزمة مضمّنة كما
/// إعداد مكوّن الأصل (`BRAVE_COMPONENT_CONFIG` في
/// media) — افتراض بناء صريح يراجعه مالك المضيف عند
/// تثبيت أعلام منصته الفعلية، لا حقيقة جهاز مقاسة.
#[must_use]
pub fn host_build_flags() -> BuildFlags {
    BuildFlags {
        is_linux: cfg!(target_os = "linux"),
        is_android: cfg!(target_os = "android"),
        arch_cpu_x86_64: cfg!(target_arch = "x86_64"),
        ..BuildFlags::BRAVE_COMPONENT_CONFIG
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MediaCapabilities {
    pub h264: bool,
    pub aac: bool,
    pub vp9: bool,
    pub av1: bool,
    pub opus: bool,
    pub widevine_eme: bool,
}

impl MediaCapabilities {
    /// من نتائج `canPlayType`/`requestMediaKeySystemAccess`
    /// في الصفحة (نصوص فارغة = غير مدعوم).
    pub fn from_probe(h264: &str, aac: &str, vp9: &str, av1: &str, opus: &str, eme: bool) -> Self {
        let ok = |s: &str| s == "probably" || s == "maybe";
        Self {
            h264: ok(h264),
            aac: ok(aac),
            vp9: ok(vp9),
            av1: ok(av1),
            opus: ok(opus),
            widevine_eme: eme,
        }
    }
    pub fn summary_ar(&self) -> String {
        let yn = |b: bool| if b { "يعمل" } else { "لا يعمل" };
        format!(
            "H.264 {}، AAC {}، VP9 {}، AV1 {}، Opus {}، Widevine/DRM {}",
            yn(self.h264),
            yn(self.aac),
            yn(self.vp9),
            yn(self.av1),
            yn(self.opus),
            yn(self.widevine_eme)
        )
    }
}

// ---------- إمكانية وصول وRTL ----------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UiDirection {
    Rtl,
    Ltr,
}

pub fn direction_for_language(lang: &str) -> UiDirection {
    let base = lang.split(['-', '_']).next().unwrap_or("");
    match base {
        "ar" | "he" | "fa" | "ur" => UiDirection::Rtl,
        _ => UiDirection::Ltr,
    }
}

/// ترتيب تركيز لوحة المفاتيح في الكروم: في RTL يبدأ من
/// اليمين (قائمة/أزرار نافذة) ثم التبويبات ثم العنوان،
/// مرآة LTR — لا ترتيب بصري يخالف ترتيب التركيز.
pub fn chrome_focus_order(dir: UiDirection) -> Vec<&'static str> {
    match dir {
        UiDirection::Ltr => vec![
            "tabs",
            "new-tab",
            "back",
            "forward",
            "reload",
            "omnibox",
            "shields",
            "menu",
            "window-controls",
        ],
        UiDirection::Rtl => vec![
            "window-controls",
            "menu",
            "shields",
            "omnibox",
            "reload",
            "forward",
            "back",
            "new-tab",
            "tabs",
        ],
    }
}

pub fn aria_label(key: &str, lang: &str) -> &'static str {
    let ar = direction_for_language(lang) == UiDirection::Rtl;
    match (key, ar) {
        ("back", true) => "رجوع",
        ("back", false) => "Back",
        ("forward", true) => "تقدم",
        ("forward", false) => "Forward",
        ("reload", true) => "إعادة تحميل",
        ("reload", false) => "Reload",
        ("omnibox", true) => "شريط العنوان والبحث",
        ("omnibox", false) => "Address and search bar",
        ("shields", true) => "درع الحماية",
        ("shields", false) => "Shields",
        ("menu", true) => "القائمة الرئيسية",
        ("menu", false) => "Main menu",
        ("new-tab", true) => "تبويب جديد",
        ("new-tab", false) => "New tab",
        ("close-tab", true) => "إغلاق التبويب",
        ("close-tab", false) => "Close tab",
        ("suspended", true) => "تبويب معلَّق (إغلاق عرض بلا وعد تحرير ذاكرة)، فعّله للاستئناف",
        ("suspended", false) => {
            "Suspended tab (view closed, no memory-freeing promise), activate to resume"
        }
        _ => "",
    }
}

/// نسبة تباين WCAG بين لونين RGB؛ النص العادي يحتاج 4.5.
pub fn contrast_ratio(fg: (u8, u8, u8), bg: (u8, u8, u8)) -> f64 {
    fn lum(c: (u8, u8, u8)) -> f64 {
        let f = |v: u8| {
            let s = v as f64 / 255.0;
            if s <= 0.03928 {
                s / 12.92
            } else {
                ((s + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * f(c.0) + 0.7152 * f(c.1) + 0.0722 * f(c.2)
    }
    let (a, b) = (lum(fg), lum(bg));
    let (hi, lo) = if a > b { (a, b) } else { (b, a) };
    (hi + 0.05) / (lo + 0.05)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cand(index: usize, idle: u64) -> SuspendCandidate {
        SuspendCandidate {
            index,
            idle_seconds: idle,
            pinned: false,
            audible: false,
            has_unsaved_form: false,
            is_active: false,
            is_internal: false,
            already_suspended: false,
            estimated_mb: 200,
        }
    }

    #[test]
    fn memory_saver_policy_and_budget() {
        assert!(!tab_should_suspend(
            &cand(0, 3600),
            MemorySaverMode::Off,
            true
        ));
        assert!(tab_should_suspend(
            &cand(0, 1800),
            MemorySaverMode::Moderate,
            false
        ));
        assert!(!tab_should_suspend(
            &cand(0, 1799),
            MemorySaverMode::Moderate,
            false
        ));
        assert!(tab_should_suspend(
            &cand(0, 300),
            MemorySaverMode::Moderate,
            true
        ));
        let mut pinned = cand(1, 9999);
        pinned.pinned = true;
        assert!(!tab_should_suspend(&pinned, MemorySaverMode::Maximum, true));
        let tabs: Vec<_> = (0..10).map(|i| cand(i, 3600 + i as u64)).collect();
        // خلفية 2000MB وميزانية 1536: تعليق الأقدم حتى تحتها.
        let sel = select_suspend_candidates(&tabs, MemorySaverMode::Moderate, false, Some(1536));
        assert_eq!(sel, vec![9, 8, 7]);
        assert!(memory_pressure(8192, 1000));
        assert!(!memory_pressure(8192, 4000));
    }

    #[test]
    fn audible_and_unsaved_form_never_suspend() {
        // TEAM11: حماية الصوت/النموذج لا تسقط عند أقصى
        // خمول ولا ضغط ذاكرة ولا وضع أقصى (وعد الواجهة:
        // صوت/نموذج مقاسان لا يُعلَّقان، وغير المقاس يبقى
        // مفتوحًا عند المضيف — صيغة الواجهة مشروطة بذلك).
        for mode in [MemorySaverMode::Moderate, MemorySaverMode::Maximum] {
            for pressure in [false, true] {
                let mut audible = cand(1, 999_999);
                audible.audible = true;
                assert!(!tab_should_suspend(&audible, mode, pressure));
                let mut form = cand(2, 999_999);
                form.has_unsaved_form = true;
                assert!(!tab_should_suspend(&form, mode, pressure));
                let mut both = cand(3, 999_999);
                both.audible = true;
                both.has_unsaved_form = true;
                assert!(!tab_should_suspend(&both, mode, pressure));
            }
        }
        // اختيار المرشحين يستبعد المحميين ويأخذ العادي فقط
        // حتى لو كان المحمي أقدم خمولًا وأكبر ذاكرة.
        let mut audible = cand(1, 999_999);
        audible.audible = true;
        audible.estimated_mb = 900;
        let mut form = cand(2, 888_888);
        form.has_unsaved_form = true;
        form.estimated_mb = 900;
        let plain = cand(3, 3600);
        let sel = select_suspend_candidates(
            &[audible, form, plain],
            MemorySaverMode::Maximum,
            true,
            None,
        );
        assert_eq!(sel, vec![3]);
    }

    #[test]
    fn session_roundtrip_and_crash_decision() {
        let snap = SessionSnapshot {
            tabs: vec![
                SessionTab {
                    url: "https://example.com/?a=1".into(),
                    title: "عنوان\tفيه تبويب".into(),
                    pinned: true,
                    suspended: false,
                },
                SessionTab {
                    url: "onyx://settings".into(),
                    title: "Settings".into(),
                    pinned: false,
                    suspended: true,
                },
                SessionTab {
                    url: "data:text/html,secret".into(),
                    title: "x".into(),
                    pinned: false,
                    suspended: false,
                },
            ],
            active: 1,
            clean_exit: false,
        };
        let text = serialize_session(&snap);
        assert!(!text.contains("secret"));
        let back = parse_session(&text).unwrap();
        assert_eq!(back.tabs.len(), 2);
        assert_eq!(back.tabs[0].title, "عنوان\tفيه تبويب");
        assert!(back.tabs[0].pinned && back.tabs[1].suspended);
        assert_eq!(
            startup_decision(Some(&back), true),
            StartupDecision::RecoverAfterCrash
        );
        let clean = SessionSnapshot {
            clean_exit: true,
            ..back.clone()
        };
        assert_eq!(
            startup_decision(Some(&clean), true),
            StartupDecision::RestoreLastSession
        );
        assert_eq!(
            startup_decision(Some(&clean), false),
            StartupDecision::FreshStart
        );
        assert_eq!(startup_decision(None, true), StartupDecision::FreshStart);
        let legacy = parse_session("https://a.example\nhttps://b.example\n").unwrap();
        assert_eq!(legacy.tabs.len(), 2);
        assert_eq!(
            startup_decision(Some(&legacy), true),
            StartupDecision::RecoverAfterCrash
        );
    }

    #[test]
    fn crash_report_sanitized_and_rotated() {
        assert_eq!(
            sanitize_url_for_report("https://user:pass@bank.example/login?token=x"),
            "bank.example"
        );
        let dir = std::env::temp_dir().join(format!("onyx-s6-crash-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for i in 0..5 {
            save_crash_report(
                &dir,
                &CrashReport {
                    at_unix: 100 + i,
                    version: "0.1.0".into(),
                    tabs_open: 3,
                    reason: "unclean-exit".into(),
                },
                &["https://example.com/private?x=1".into()],
                3,
            )
            .unwrap();
        }
        let names = list_crash_reports(&dir);
        assert_eq!(names.len(), 3);
        let body = std::fs::read_to_string(dir.join("crashes").join(&names[0])).unwrap();
        assert!(body.contains("sent=false"));
        assert!(!body.contains("private"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn history_import_from_sqlite_copy() {
        let dir = std::env::temp_dir().join(format!("onyx-s6-hist-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let db = dir.join("History");
        {
            let conn = rusqlite::Connection::open(&db).unwrap();
            conn.execute_batch(
                "CREATE TABLE urls(id INTEGER PRIMARY KEY, url TEXT, title TEXT, \
                 last_visit_time INTEGER);\
                 INSERT INTO urls VALUES(1,'https://a.example/','A',13350000000000000);\
                 INSERT INTO urls VALUES(2,'chrome://settings','S',13350000000000000);",
            )
            .unwrap();
        }
        let mut store = HistoryStore::default();
        assert_eq!(import_chromium_history(&db, &mut store, 100).unwrap(), 1);
        assert_eq!(store.records[0].url, "https://a.example/");
        assert!(store.records[0].visited_unix > 1_700_000_000);
        assert_eq!(import_chromium_history(&db, &mut store, 100).unwrap(), 0);
        // احتفاظ الجسر: بعد 91 يومًا بقيمة pref ‏90 يُقصّ
        // المستورد فورًا، وبقيمة «للأبد» (-1) يبقى.
        let visited = store.records[0].visited_unix;
        let now = visited + 91 * 86_400;
        let mut pruned_store = HistoryStore::default();
        assert_eq!(
            import_chromium_history_with_retention(&db, &mut pruned_store, 100, now, 90).unwrap(),
            (1, 1)
        );
        assert!(pruned_store.records.is_empty());
        let mut kept_store = HistoryStore::default();
        assert_eq!(
            import_chromium_history_with_retention(&db, &mut kept_store, 100, now, -1).unwrap(),
            (1, 0)
        );
        assert_eq!(kept_store.records.len(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn history_import_reads_uncheckpointed_wal() {
        // S6-09: صف في WAL فقط (بلا checkpoint/إغلاق) يجب
        // أن يصل الاستيراد عبر نسخ -wal مع الأصل.
        let dir = std::env::temp_dir().join(format!("onyx-s6-wal-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let db = dir.join("History");
        let conn = rusqlite::Connection::open(&db).unwrap();
        conn.execute_batch(
            "PRAGMA journal_mode=WAL; PRAGMA wal_autocheckpoint=0;\
             CREATE TABLE urls(id INTEGER PRIMARY KEY, url TEXT, title TEXT,\
             last_visit_time INTEGER);",
        )
        .unwrap();
        conn.execute(
            "INSERT INTO urls VALUES(1,'https://wal.example/','W',13350000000000000)",
            [],
        )
        .unwrap();
        assert!(dir.join("History-wal").exists());
        let mut store = HistoryStore::default();
        assert_eq!(import_chromium_history(&db, &mut store, 100).unwrap(), 1);
        assert_eq!(store.records[0].url, "https://wal.example/");
        drop(conn);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn update_install_beside_and_rollback() {
        let root = std::env::temp_dir().join(format!("onyx-s6-upd-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let pkg = b"onyx-package-v2";
        let manifest = format!(
            "{{\"version\":\"0.2.0\",\"sha256\":\"{}\",\"size\":{},\"channel\":\"stable\"}}",
            sha256_hex(pkg),
            pkg.len()
        );
        // قناة الجسر: بيان stable لا يصلح لبناء release على
        // arm64 (يطلب stable-arm64) فيُرفض قبل أي كتابة،
        // ويصلح لبناء release على x86_64.
        assert_eq!(
            install_update_beside_for_arch(&root, "0.1.0", "release", &manifest, pkg, "arm64"),
            InstallOutcome::Rejected("channel".into())
        );
        assert!(!root.join("versions/0.2.0/package.bin").exists());
        assert_eq!(
            install_update_beside_for_arch(&root, "0.1.0", "release", &manifest, pkg, "x86_64"),
            InstallOutcome::InstalledBeside {
                version: "0.2.0".into()
            }
        );
        assert_eq!(current_installed_version(&root, "0.1.0"), "0.2.0");
        assert!(root.join("versions/0.2.0/package.bin").exists());
        // عبث بحزمة أحدث: رفض بلا تبديل مؤشر.
        let manifest3 = manifest.replace("0.2.0", "0.3.0");
        assert!(matches!(
            install_update_beside_for_arch(
                &root,
                "0.2.0",
                "stable",
                &manifest3,
                b"tampered-pkg!!!",
                "x86_64"
            ),
            InstallOutcome::Rejected(_)
        ));
        assert_eq!(current_installed_version(&root, "0.1.0"), "0.2.0");
        // VIS-08: علامة وحدها بلا حزمة لا تكفي للتراجع.
        assert!(matches!(
            rollback_update(&root),
            InstallOutcome::Rejected(_)
        ));
        assert_eq!(current_installed_version(&root, "9.9.9"), "0.2.0");
        // حزمة سابقة صالحة ببيان وبصمة: التراجع ينجح.
        let prev_dir = root.join("versions/0.1.0");
        let prev_pkg = b"onyx-package-v1";
        std::fs::write(prev_dir.join("package.bin"), prev_pkg).unwrap();
        std::fs::write(
            prev_dir.join("manifest.json"),
            format!(
                "{{\"version\":\"0.1.0\",\"sha256\":\"{}\",\"size\":{},\"channel\":\"stable\"}}",
                sha256_hex(prev_pkg),
                prev_pkg.len()
            ),
        )
        .unwrap();
        assert_eq!(
            rollback_update(&root),
            InstallOutcome::RolledBack {
                version: "0.1.0".into()
            }
        );
        assert_eq!(current_installed_version(&root, "9.9.9"), "0.1.0");
        // S6-03: إصدار متجاوز وتراجع أعمى مرفوضان بلا كتابة خارج
        let evil_manifest = format!(
            "{{\"version\":\"999.0/../../evil\",\"sha256\":\"{}\",\"size\":{},\"channel\":\"stable\"}}",
            sha256_hex(pkg),
            pkg.len()
        );
        assert!(matches!(
            install_update_beside_for_arch(&root, "0.1.0", "stable", &evil_manifest, pkg, "x86_64"),
            InstallOutcome::Rejected(_)
        ));
        assert!(!root.join("evil").exists());
        std::fs::write(root.join("previous.txt"), "../../nowhere\n").unwrap();
        assert!(matches!(
            rollback_update(&root),
            InstallOutcome::Rejected(_)
        ));
        assert_eq!(current_installed_version(&root, "9.9.9"), "0.1.0");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn first_rollback_works_after_archiving_current() {
        let root = std::env::temp_dir().join(format!("onyx-s6-arch-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let self_path = root.join("onyx-self.bin");
        std::fs::write(&self_path, b"current-binary-v1").unwrap();
        assert!(archive_current_package(&root, "0.1.0", &self_path));
        let pkg = b"onyx-package-v2";
        let manifest = format!(
            "{{\"version\":\"0.2.0\",\"sha256\":\"{}\",\"size\":{},\"channel\":\"stable\"}}",
            sha256_hex(pkg),
            pkg.len()
        );
        assert!(matches!(
            install_update_beside_for_arch(&root, "0.1.0", "stable", &manifest, pkg, "x86_64"),
            InstallOutcome::InstalledBeside { .. }
        ));
        // أول تراجع ينجح الآن بحزمة حقيقية مؤرشفة.
        assert_eq!(
            rollback_update(&root),
            InstallOutcome::RolledBack {
                version: "0.1.0".into()
            }
        );
        assert_eq!(
            std::fs::read(root.join("versions/0.1.0/package.bin")).unwrap(),
            b"current-binary-v1"
        );
        // أرشفة ثانية لا تستبدل الصالحة، ومسار غائب يفشل بصراحة.
        std::fs::write(&self_path, b"different").unwrap();
        assert!(archive_current_package(&root, "0.1.0", &self_path));
        assert_eq!(
            std::fs::read(root.join("versions/0.1.0/package.bin")).unwrap(),
            b"current-binary-v1"
        );
        assert!(!archive_current_package(
            &root,
            "0.9.0",
            &root.join("missing.bin")
        ));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn merge05_corrupt_existing_archive_is_verified_and_repaired() {
        let root = std::env::temp_dir().join(format!("onyx-merge05-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let dir = root.join("versions/0.1.0");
        std::fs::create_dir_all(&dir).unwrap();
        // أرشيف تالف: ملفان موجودان وبصمة البيان لا تطابق.
        std::fs::write(dir.join("package.bin"), b"corrupt-bytes").unwrap();
        std::fs::write(
            dir.join("manifest.json"),
            format!(
                "{{\"version\":\"0.1.0\",\"sha256\":\"{}\",\"size\":{},\"channel\":\"stable\"}}",
                sha256_hex(b"other-bytes"),
                13
            ),
        )
        .unwrap();
        // بلا ثنائي شغال لا قبول صامت للأرشيف التالف.
        assert!(!archive_current_package(
            &root,
            "0.1.0",
            &root.join("missing.bin")
        ));
        // ومع الثنائي الشغال يُصلح الأرشيف وتطابق بصمته.
        let self_path = root.join("onyx-self.bin");
        std::fs::write(&self_path, b"current-binary-v1").unwrap();
        assert!(archive_current_package(&root, "0.1.0", &self_path));
        assert_eq!(
            std::fs::read(dir.join("package.bin")).unwrap(),
            b"current-binary-v1"
        );
        let manifest =
            parse_update_manifest(&std::fs::read_to_string(dir.join("manifest.json")).unwrap())
                .unwrap();
        assert_eq!(manifest.sha256_hex, sha256_hex(b"current-binary-v1"));
        assert_eq!(manifest.size_bytes, 17);
        // بيان بإصدار مختلف لا يُقبل ولو طابقت بصمته ملفه.
        std::fs::write(
            dir.join("manifest.json"),
            format!(
                "{{\"version\":\"0.9.0\",\"sha256\":\"{}\",\"size\":{},\"channel\":\"stable\"}}",
                sha256_hex(b"current-binary-v1"),
                17
            ),
        )
        .unwrap();
        assert!(!archive_current_package(
            &root,
            "0.1.0",
            &root.join("missing.bin")
        ));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn conf2_session_secrets_active_crash_pdf_budget() {
        // S6-07: query فعل داخلي بسر لا يُحفظ، وactive
        // يُحسب على المحفوظ بعد تخطي data:.
        let snap = SessionSnapshot {
            tabs: vec![
                SessionTab {
                    url: "data:text/html,x".into(),
                    title: String::new(),
                    pinned: false,
                    suspended: false,
                },
                SessionTab {
                    url: "onyx://passwords?master=secret&show=origin".into(),
                    title: "Passwords".into(),
                    pinned: false,
                    suspended: false,
                },
                SessionTab {
                    url: "https://example.com/?q=1".into(),
                    title: "E".into(),
                    pinned: false,
                    suspended: false,
                },
            ],
            active: 2,
            clean_exit: false,
        };
        let text = serialize_session(&snap);
        assert!(!text.contains("secret"), "{text}");
        let back = parse_session(&text).unwrap();
        assert_eq!(back.active, 1);
        assert_eq!(back.tabs[0].url, "onyx://passwords");
        assert_eq!(back.tabs[1].url, "https://example.com/?q=1");
        // ملف قديم بسر داخلي يُجرَّد عند القراءة أيضًا.
        let old = parse_session(
            "onyx-session-v1\tclean=0\tactive=0\nonyx://wallet?master=secret\tW\t0\t0\n",
        )
        .unwrap();
        assert_eq!(old.tabs[0].url, "onyx://wallet");
        // تنقية تقرير: مخطط كبير وداخلي.
        assert_eq!(
            sanitize_url_for_report("HTTPS://user:pass@bank.example/x?t=1"),
            "bank.example"
        );
        assert_eq!(sanitize_url_for_report("onyx://settings"), "internal");
        // تدوير أعطال رقمي ونفس الثانية بلا كتابة فوق.
        let dir = std::env::temp_dir().join(format!("onyx-conf2-crash-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for at in [98i64, 99, 100] {
            save_crash_report(
                &dir,
                &CrashReport {
                    at_unix: at,
                    version: "0.1.0".into(),
                    tabs_open: 1,
                    reason: "x".into(),
                },
                &[],
                2,
            )
            .unwrap();
        }
        assert_eq!(
            list_crash_reports(&dir),
            vec!["crash-99.txt", "crash-100.txt"]
        );
        save_crash_report(
            &dir,
            &CrashReport {
                at_unix: 100,
                version: "0.1.0".into(),
                tabs_open: 1,
                reason: "y".into(),
            },
            &[],
            10,
        )
        .unwrap();
        assert!(list_crash_reports(&dir).contains(&"crash-100-2.txt".to_string()));
        let _ = std::fs::remove_dir_all(&dir);
        // PDF: عربي طويل بلا panic، ومحجوز ويندوز.
        let ar = safe_pdf_file_name(&"ع".repeat(100));
        assert!(ar.ends_with(".pdf") && ar.len() <= 84, "{ar}");
        assert_eq!(safe_pdf_file_name("CON"), "_CON.pdf");
        assert_eq!(safe_pdf_file_name("lpt1"), "_lpt1.pdf");
        let nan = PrintSettings {
            scale: f64::NAN,
            margin_top_mm: f64::INFINITY,
            ..Default::default()
        }
        .validated();
        assert_eq!(nan.scale, 1.0);
        assert_eq!(nan.margin_top_mm, 10.0);
        // ميزانية بتقدير صفر لتبويبات كثيرة: لا underflow.
        let mut tabs = vec![cand(0, 9999)];
        tabs[0].pinned = true;
        tabs[0].estimated_mb = 2000;
        for i in 1..3000 {
            let mut t = cand(i, 3600);
            t.estimated_mb = 0;
            tabs.push(t);
        }
        let sel = select_suspend_candidates(&tabs, MemorySaverMode::Moderate, false, Some(1536));
        assert_eq!(sel.len(), 464);
        // بلا overflow: ربع المتاح ليس ضغطًا، وعُشره ضغط.
        assert!(!memory_pressure(u64::MAX, u64::MAX / 4));
        assert!(memory_pressure(u64::MAX, u64::MAX / 10));
        assert_eq!(MemorySaverMode::try_from_key("hourr"), None);
    }

    #[test]
    fn conf2_update_symlink_and_rollback_size() {
        let root = std::env::temp_dir().join(format!("onyx-conf2-upd-{}", std::process::id()));
        let outside = std::env::temp_dir().join(format!("onyx-conf2-out-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_dir_all(&outside);
        std::fs::create_dir_all(root.join("versions")).unwrap();
        std::fs::create_dir_all(&outside).unwrap();
        #[cfg(unix)]
        let link_created =
            std::os::unix::fs::symlink(&outside, root.join("versions/0.2.0")).is_ok();
        #[cfg(windows)]
        let link_created =
            std::os::windows::fs::symlink_dir(&outside, root.join("versions/0.2.0")).is_ok();
        // Windows بلا صلاحية symlink: يُتخطى قسم الرابط فقط،
        // وقسم التراجع أدناه يعمل دائمًا؛ Unix صارم.
        assert!(link_created || cfg!(windows), "symlink creation failed");
        if link_created {
            let pkg = b"pkg-v2";
            let manifest = format!(
                "{{\"version\":\"0.2.0\",\"sha256\":\"{}\",\"size\":{},\"channel\":\"stable\"}}",
                sha256_hex(pkg),
                pkg.len()
            );
            assert!(matches!(
                install_update_beside_for_arch(&root, "0.1.0", "stable", &manifest, pkg, "x86_64"),
                InstallOutcome::Rejected(_)
            ));
            assert!(!outside.join("package.bin").exists());
        }
        // تراجع ببيان حجمه متناقض رغم بصمة صحيحة: مرفوض.
        let prev = root.join("versions/0.1.0");
        std::fs::create_dir_all(&prev).unwrap();
        std::fs::write(prev.join("package.bin"), b"pkg-v1").unwrap();
        std::fs::write(
            prev.join("manifest.json"),
            format!(
                "{{\"version\":\"0.1.0\",\"sha256\":\"{}\",\"size\":999,\"channel\":\"stable\"}}",
                sha256_hex(b"pkg-v1")
            ),
        )
        .unwrap();
        std::fs::write(root.join("previous.txt"), "0.1.0\n").unwrap();
        std::fs::write(root.join("current.txt"), "0.2.0\n").unwrap();
        assert!(matches!(
            rollback_update(&root),
            InstallOutcome::Rejected(_)
        ));
        assert_eq!(current_installed_version(&root, "9.9.9"), "0.2.0");
        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_dir_all(&outside);
    }

    #[test]
    fn print_media_drm_a11y_rtl() {
        let s = PrintSettings {
            scale: 9.0,
            margin_top_mm: -5.0,
            landscape: true,
            ..Default::default()
        }
        .validated();
        assert_eq!(s.scale, 2.0);
        assert_eq!(s.margin_top_mm, 0.0);
        assert_eq!(s.page_mm(), (297.0, 210.0));
        assert_eq!(
            safe_pdf_file_name("../../etc/passwd"),
            "______etc_passwd.pdf"
        );
        assert_eq!(safe_pdf_file_name(""), "page.pdf");
        // قرار الجسر بفروع الأصل: عرض عادي عند طلب الصفحة،
        // ولا عرض في Tor أو بلا طلب صفحة أو مع إيقاف
        // السؤال، وتشغيل عند موافقة قائمة مهما كان الباقي.
        let flags = BuildFlags::BRAVE_COMPONENT_CONFIG;
        assert_eq!(
            drm_decision(flags, false, false, true, true),
            DrmOptInDecision::AskUserToEnable
        );
        assert_eq!(
            drm_decision(flags, true, false, true, true),
            DrmOptInDecision::Blocked
        );
        assert_eq!(
            drm_decision(flags, false, false, true, false),
            DrmOptInDecision::Blocked
        );
        assert_eq!(
            drm_decision(flags, false, false, false, true),
            DrmOptInDecision::Blocked
        );
        assert_eq!(
            drm_decision(flags, true, true, false, false),
            DrmOptInDecision::PlayWithWidevine
        );
        // Linux غير x64 لا عرض (فرع لم يكن في القرار المحلي).
        let linux_arm = BuildFlags {
            is_linux: true,
            arch_cpu_x86_64: false,
            ..flags
        };
        assert_eq!(
            drm_decision(linux_arm, false, false, true, true),
            DrmOptInDecision::Blocked
        );
        let host = host_build_flags();
        assert_eq!(host.arch_cpu_x86_64, cfg!(target_arch = "x86_64"));
        assert!(host.enable_widevine_cdm_component && !host.bundle_widevine_cdm);
        let caps = MediaCapabilities::from_probe("", "", "probably", "maybe", "probably", false);
        assert!(!caps.h264 && caps.vp9 && caps.av1 && !caps.widevine_eme);
        assert_eq!(direction_for_language("ar-EG"), UiDirection::Rtl);
        assert_eq!(direction_for_language("en-US"), UiDirection::Ltr);
        assert_eq!(chrome_focus_order(UiDirection::Rtl)[0], "window-controls");
        assert_eq!(aria_label("omnibox", "ar"), "شريط العنوان والبحث");
        // أبيض على أسودنا: تباين عالٍ فوق 4.5.
        assert!(contrast_ratio((255, 255, 255), (10, 10, 10)) > 15.0);
        // رمادي باهت على أسود يفشل للنص العادي.
        assert!(contrast_ratio((90, 90, 90), (10, 10, 10)) < 4.5);
    }

    #[cfg(unix)]
    #[test]
    fn c6_final_int_write_atomic_ignores_planted_symlinks() {
        // REVSEC-03: write_atomic يعيد استعمال كتابة
        // الخزنة الآمنة — رابط مؤقت متوقع (`session.tmp`)
        // ورابط وجهة مزروعان نحو ضحية لا يُتبعان،
        // والوجهة ملف حقيقي 0600 بالمحتوى الجديد.
        use std::os::unix::fs::{symlink, PermissionsExt};
        let dir =
            std::env::temp_dir().join(format!("onyx-stage6-final-int-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let victim = dir.join("victim.txt");
        std::fs::write(&victim, "VICTIM-ORIGINAL").unwrap();
        symlink(&victim, dir.join("session.tmp")).unwrap();
        let dest = dir.join("session.txt");
        symlink(&victim, &dest).unwrap();
        write_atomic(&dest, "session-data").unwrap();
        assert_eq!(std::fs::read_to_string(&victim).unwrap(), "VICTIM-ORIGINAL");
        assert_eq!(std::fs::read_to_string(&dest).unwrap(), "session-data");
        let meta = std::fs::symlink_metadata(&dest).unwrap();
        assert!(meta.is_file());
        assert_eq!(meta.permissions().mode() & 0o777, 0o600);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
