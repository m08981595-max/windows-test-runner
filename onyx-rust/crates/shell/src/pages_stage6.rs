//! صفحات مرحلة 6 الداخلية وأفعالها — المنطق في Rust،
//! والمضيف يعرض HTML ويمرر الأفعال عبر FFI فقط، وكلها
//! خلف حارس S23-01 (لا وصول من محتوى ويب). الأسرار لا
//! تُسجَّل: سجل الفعل أعداد وأسماء فقط.
//! نموذج استيراد كلمات المرور (`master`) `method=post`
//! (C6-FIX-S67/REVSEC-01/LINK-08، بنمط مرحلتي 4/5):
//! السر في جسم الطلب لا في query الرابط، فلا يدخل شريط
//! العنوان ولا سجل التنقل ولا الجلسة. قناة query
//! (`handle_action`) ترفض فعل السر وأي بارامتر سر
//! رفضًا مغلقًا؛ التنفيذ عبر `handle_action_body` فقط.
//! عقد المضيف/FFI اللازم لربط الجسم موثق بدقة في
//! `docs/TEAM6-FIX-S67-AR.md`؛ حتى يُربط ترفض أفعال
//! السر ولا تتسرب عبر GET.

use std::path::Path;
use std::sync::Mutex;

use crate::data_stage4::BookmarkStore;
use crate::pages_stage45::{parse_query, url_decode, url_encode};
use crate::stage6::{import_chromium_bookmarks, import_passwords_csv};
use crate::stage6_core::{
    archive_current_package, current_installed_version, install_update_beside, list_crash_reports,
    rollback_update, InstallOutcome, MemorySaverMode,
};
use crate::vault::PasswordVault;

// S6-01 بنمط S7-06: إشعار لكل مجلد بيانات لا عالمي،
// فلا يظهر إشعار بروفايل/نافذة في آخر أو يُستهلك منه.
static NOTICE: std::sync::OnceLock<Mutex<std::collections::HashMap<String, String>>> =
    std::sync::OnceLock::new();
fn notice_map() -> &'static Mutex<std::collections::HashMap<String, String>> {
    NOTICE.get_or_init(|| Mutex::new(std::collections::HashMap::new()))
}
fn set_notice(dir: &Path, s: impl Into<String>) {
    let s = s.into();
    // MERGE-06: الإشعار لا يعيش في الذاكرة فقط؛ يُحفظ في
    // مجلد البروفايل نفسه حتى يراه المستخدم فعلًا ولو
    // أُغلق المتصفح قبل عرض الصفحة التالية. نص الإشعار
    // أعداد/حالات فقط بلا روابط أو أسرار، وأفعال الخاصة
    // مرفوضة قبل أي set_notice لفعل حقيقي (S6-04).
    // SOAKR-07: فشل كتابة القرص لا يُبتلع صامتًا؛
    // الإشعار يبقى ذاكرة ويُسجَّل الفشل صراحة.
    if let Err(e) =
        crate::stage6_core::write_atomic(&dir.join("notice.txt"), &s)
    {
        eprintln!("NOTICE_DISK_WRITE_FAILED {e}");
    }
    notice_map()
        .lock()
        .unwrap()
        .insert(dir.to_string_lossy().into_owned(), s);
}
fn take_notice(dir: &Path) -> String {
    let from_memory = notice_map()
        .lock()
        .unwrap()
        .remove(&dir.to_string_lossy().into_owned());
    let path = dir.join("notice.txt");
    let from_disk = std::fs::read_to_string(&path).unwrap_or_default();
    if !from_disk.is_empty() {
        let _ = std::fs::remove_file(&path);
    }
    from_memory.filter(|s| !s.is_empty()).unwrap_or(from_disk)
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}
fn read_file(dir: &Path, name: &str) -> String {
    std::fs::read_to_string(dir.join(name)).unwrap_or_default()
}
fn write_file(dir: &Path, name: &str, text: &str) {
    let _ = crate::stage6_core::write_atomic(&dir.join(name), text);
}
fn now_unix() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// لغة الواجهة من profile.txt ‏(مرآة المضيف)؛ عربي افتراضيًا.
fn lang_of(dir: &Path) -> String {
    for line in read_file(dir, "profile.txt").lines() {
        if let Some(v) = line.strip_prefix("language=") {
            return v.trim().to_string();
        }
    }
    "ar".to_string()
}

const STYLE: &str = "<style>body{font-family:sans-serif;background:#0a0a0c;color:#f5f5f7;\
margin:0;padding:28px 36px}h1{font-size:26px}a{color:#ffd60a}table{width:100%;\
border-collapse:collapse}td,th{padding:8px;border-bottom:1px solid #2a2a30}\
input,select{background:#17171c;color:#fff;border:1px solid #333;border-radius:8px;padding:8px;min-width:320px}\
button{background:#fff;color:#000;border:0;border-radius:8px;padding:8px 16px;cursor:pointer}\
:focus-visible{outline:3px solid #ffd60a;outline-offset:2px}\
.card{background:#131318;border:1px solid #26262e;border-radius:14px;padding:16px;margin:12px 0}\
.muted{color:#b8b8c0}.notice{background:#1d2a1d;border:1px solid #2f5d2f;padding:10px;\
border-radius:10px}.warn{color:#ffb340}code{direction:ltr;unicode-bidi:embed}</style>";

fn shell(dir: &Path, title: &str, body: &str) -> String {
    shell_notice(dir, title, body, true)
}

/// `show_notice=false` لعرض الخاصة: لا يعرض إشعار
/// البروفايل العادي ولا يستهلكه من مكانه.
fn shell_notice(dir: &Path, title: &str, body: &str, show_notice: bool) -> String {
    let lang = lang_of(dir);
    let rtl =
        crate::stage6_core::direction_for_language(&lang) == crate::stage6_core::UiDirection::Rtl;
    let notice = if show_notice {
        take_notice(dir)
    } else {
        String::new()
    };
    let notice_html = if notice.is_empty() {
        String::new()
    } else {
        format!("<p class=notice role=status>{}</p>", esc(&notice))
    };
    format!(
        "<!doctype html><html lang={} dir={}><head><meta charset=utf-8>\
         <title>{title} — ONYX RUST</title>{STYLE}</head><body>\
         <main aria-label=\"{title}\"><h1>{title}</h1>{notice_html}{body}</main></body></html>",
        esc(&lang),
        if rtl { "rtl" } else { "ltr" }
    )
}

pub fn is_stage6_page(page: &str) -> bool {
    matches!(
        page,
        "reliability" | "import" | "update" | "accessibility" | "recovery"
    )
}

fn memory_mode(dir: &Path) -> MemorySaverMode {
    MemorySaverMode::from_key(read_file(dir, "memory-saver.txt").trim())
}

pub fn render_page(page: &str, dir: &Path, query: &str) -> String {
    if query_is_private(query) {
        return shell_notice(
            dir,
            "نافذة خاصة",
            "<p>صفحات البيانات الداخلية لا تعرض بروفايل النافذة العادية في الوضع الخاص.</p>",
            false,
        );
    }
    let params = parse_query(query);
    match page {
        "reliability" => {
            let mode = memory_mode(dir);
            let crashes = list_crash_reports(dir);
            let crash_rows: String = crashes
                .iter()
                .map(|n| format!("<tr><td><code>{}</code></td></tr>", esc(n)))
                .collect();
            shell(dir, "الاعتمادية والذاكرة", &format!(
                "<section class=card aria-label=\"موفر الذاكرة\"><h2>موفر الذاكرة (جهاز 8GB)</h2>\
                 <p>الوضع الحالي: <b>{}</b>. التبويبات الخاملة تُعلَّق وتُستأنف فورًا عند تفعيلها؛ \
                 النشط والمثبت والداخلي لا يُعلَّق أبدًا. الصوت والنموذج غير المحفوظ يُقاسان قبل التعليق وحالة مفقودة/قديمة تؤجّله؛ حماية النموذج مثبتة تشغيلًا وحماية المسموع لم تُثبت تشغيلًا بعد، وميزانية ذاكرة الخلفية غير موصولة بالمضيف.</p>\
                 <p><a href=\"onyx://reliability?action=memory-mode&mode=moderate\">معتدل (30 دقيقة)</a> · \
                 <a href=\"onyx://reliability?action=memory-mode&mode=maximum\">أقصى (5 دقائق)</a> · \
                 <a href=\"onyx://reliability?action=memory-mode&mode=off\">إيقاف</a></p>\
                 <p><a href=\"onyx://reliability?action=suspend-inactive\">علّق التبويبات الخاملة الآن</a></p></section>\
                 <section class=card aria-label=\"تقارير الأعطال\"><h2>تقارير أعطال محلية</h2>\
                 <p>تُحفظ على جهازك فقط ولا تُرسل أبدًا دون موافقتك الصريحة. العدد: {}</p>\
                 <table>{}</table>\
                 <p><a href=\"onyx://reliability?action=crashes-delete&confirm=1\">حذف كل التقارير</a></p></section>\
                 <section class=card><h2>استرداد الجلسة</h2><p>عند إغلاق غير نظيف تُسترد تبويباتك \
                 عند الإقلاع التالي مع إشعار وتقرير محلي.</p></section>",
                mode.key(),
                crashes.len(),
                crash_rows
            ))
        }
        "recovery" => {
            let tabs = params.get("tabs").cloned().unwrap_or_default();
            shell(dir, "استرداد بعد إغلاق غير نظيف", &format!(
                "<p class=warn>أُغلق المتصفح بشكل غير نظيف في المرة السابقة؛ استُردت جلسة فيها {} تبويبًا. \
                 كُتب تقرير عطل محلي بلا إرسال.</p><p><a href=\"onyx://reliability\">الاعتمادية وتقارير الأعطال</a></p>",
                esc(&tabs)
            ))
        }
        "import" => shell(dir, "استيراد من Brave / Chrome", 
            "<p>بالطرق الرسمية فقط: إشارات من ملف <code>Bookmarks</code>، سجل من ملف \
             <code>History</code> (نسخة مقروءة فقط)، كلمات مرور من CSV تصدير رسمي إلى الخزنة المشفرة. \
             لا نفك تشفير <code>Login Data</code> أبدًا.</p>\
             <section class=card><h2>إشارات</h2><form action=\"onyx://import\" method=get>\
             <input type=hidden name=action value=bookmarks>\
             <label>مسار ملف Bookmarks <input name=path aria-label=\"مسار ملف الإشارات\"></label>\
             <button>استيراد الإشارات</button></form></section>\
             <section class=card><h2>سجل</h2><form action=\"onyx://import\" method=get>\
             <input type=hidden name=action value=history>\
             <label>مسار ملف History <input name=path aria-label=\"مسار ملف السجل\"></label>\
             <button>استيراد السجل</button></form></section>\
             <section class=card><h2>كلمات مرور (CSV رسمي)</h2><form action=\"onyx://import\" method=post>\
             <input type=hidden name=action value=passwords><input type=hidden name=confirm value=1>\
             <label>مسار CSV <input name=path aria-label=\"مسار ملف كلمات المرور\"></label>\
             <label>كلمة مرور الخزنة <input type=password name=master autocomplete=off aria-label=\"كلمة مرور الخزنة\"></label>\
             <button>استيراد إلى الخزنة</button></form>\
             <p class=warn>احذف ملف CSV بنفسك بعد الاستيراد؛ فيه كلمات مرور صريحة.</p></section>"),
        "update" => {
            let root = dir.join("update");
            let current = current_installed_version(&root, "0.1.0");
            shell(dir, "التحديث", &format!(
                "<p>الإصدار الحالي: <b>{}</b>. التحديث يُثبَّت بجانب الحالي بعد فحص بصمة SHA-256، \
                 والبروفايل لا يُمس، والتراجع متاح حتى تنجح أول إقلاعة.</p>\
                 <section class=card><form action=\"onyx://update\" method=get>\
                 <input type=hidden name=action value=install><input type=hidden name=confirm value=1>\
                 <label>مسار البيان <input name=manifest aria-label=\"مسار بيان التحديث\"></label>\
                 <label>مسار الحزمة <input name=package aria-label=\"مسار حزمة التحديث\"></label>\
                 <button>فحص وتثبيت بجانب الحالي</button></form>\
                 <p><a href=\"onyx://update?action=rollback&confirm=1\">تراجع للإصدار السابق</a></p></section>\
                 <p class=muted>لا نشر ولا إرسال هنا؛ التثبيت المحلي قابل للاختبار وبوابة ويندوز لاحقة بأمر عبد الله.</p>",
                esc(&current)
            ))
        }
        "accessibility" => {
            let lang = lang_of(dir);
            let dirn = crate::stage6_core::direction_for_language(&lang);
            let order = crate::stage6_core::chrome_focus_order(dirn).join(" ← ");
            shell(dir, "إمكانية الوصول واللغة والوسائط", &format!(
                "<section class=card><h2>الاتجاه والتركيز</h2>\
                 <p>اللغة: <b>{}</b>، الاتجاه: <b>{}</b>. ترتيب تركيز لوحة المفاتيح في الكروم: {}</p>\
                 <p>كل صفحة داخلية بلغة واتجاه صحيحين، أسماء وصول عربية، وإطار تركيز ظاهر، \
                 وتباين نص فوق حد WCAG ‏4.5.</p></section>\
                 <section class=card><h2>طباعة وPDF</h2><p>Ctrl+P للطباعة، وحفظ PDF من القائمة؛ \
                 A4 بهوامش مضبوطة واسم ملف آمن في مجلد التنزيلات.</p></section>\
                 <section class=card><h2>وسائط وDRM</h2><p>التشغيل المحلي يعمل بحسب كودكات المحرك؛ \
                 Widevine/DRM موقوف افتراضيًا كـBrave ولا يُفعَّل إلا بموافقتك عند طلب موقع له، \
                 ولا تثبيت صامت أبدًا.</p></section>",
                esc(&lang),
                if dirn == crate::stage6_core::UiDirection::Rtl { "RTL" } else { "LTR" },
                esc(&order)
            ))
        }
        _ => shell(dir, "ONYX RUST", "<p>صفحة غير معروفة.</p>"),
    }
}

/// أفعال تحمل سرًا (كلمة مرور خزنة الاستيراد): لا تُنفذ
/// من query رابط أبدًا (REVSEC-01/LINK-08).
fn is_secret_action(page: &str, action: &str) -> bool {
    matches!((page, action), ("import", "passwords"))
}

/// أسماء بارامترات سر معروفة؛ وجود أيٍّ منها في query
/// (ولو مرمّزًا، إذ `parse_query` يفك الترميز، وولو مع
/// فعل آخر أو فعل مكرر يخفي فعل السر) يرفض التنفيذ من
/// قناة GET رفضًا مغلقًا، بنمط مرحلتي 4/5.
const SECRET_PARAM_NAMES: &[&str] = &[
    "master",
    "password",
    "passwd",
    "pwd",
    "passphrase",
    "key",
    "api_key",
    "apikey",
    "private_key",
    "seed",
    "sync_code_hex",
];

/// مفتاح بارامتر مطبّعًا للمقارنة الأمنية: فك ترميز ثم
/// خفض ASCII، فتنكرات `Private`/`MASTER`/`%70rivate`
/// لا تتجاوز فحوص السر/الخاصة وإن لم ينفّذها `parse_query`
/// بمفتاحها الحرفي أصلًا (فشل مغلق).
fn normalized_param_key(pair: &str) -> String {
    url_decode(pair.split('=').next().unwrap_or("")).to_ascii_lowercase()
}

/// هل في الطلب بارامتر سر بأي تنكر (مرمّز/حالة/عاري بلا
/// `=`)؟ قناة GET ترفضه كله: السر في رابط يدخل السجل
/// والجلسة مهما كان الفعل المرافق.
fn has_secret_param(raw: &str) -> bool {
    raw.split('&')
        .filter(|p| !p.is_empty())
        .any(|pair| SECRET_PARAM_NAMES.contains(&normalized_param_key(pair).as_str()))
}

/// هل العرض خاص؟ `private=1` صريحة، أو `private` عارية،
/// أو ازدواج `private` ملتبس بأي قيم/ترتيب/تنكر: العرض
/// يفشل مغلقًا كخاصة فلا تظهر بيانات عادية بآخر-قيمة-تكسب.
fn query_is_private(raw: &str) -> bool {
    let mut seen = false;
    for pair in raw.split('&').filter(|p| !p.is_empty()) {
        if normalized_param_key(pair) != "private" {
            continue;
        }
        if seen {
            return true;
        }
        seen = true;
        match pair.split_once('=') {
            None => return true,
            Some((_, value)) if url_decode(value) == "1" => return true,
            _ => {}
        }
    }
    false
}

/// تكرار ملتبس لمفتاح حاكم (`action`/`private`/
/// `confirm`/بارامتر سر) بعد فك الترميز: `parse_query`
/// آخر قيمة تكسب، فازدواج مثل `private=1&private=0`
/// أو `master=a&master=b` لا يُحسم بتخمين، بل يُرفض
/// (دفاع في العمق فوق حذف FFI لبارامتر `private`).
fn has_ambiguous_duplicate(raw: &str) -> bool {
    let mut seen: Vec<String> = Vec::new();
    for pair in raw.split('&').filter(|p| !p.is_empty()) {
        let key = normalized_param_key(pair);
        if matches!(key.as_str(), "action" | "private" | "confirm")
            || SECRET_PARAM_NAMES.contains(&key.as_str())
        {
            // عارٍ بلا `=` أو بتنكر حالة (`Private`/`MASTER`)
            // ملتبس بذاته: نماذجنا لا تنتجه و`parse_query`
            // لا ينفذه بمفتاحه، فلا يُحسم معناه تخمينًا.
            let decoded = url_decode(pair.split('=').next().unwrap_or(""));
            if !pair.contains('=') || decoded != key || seen.contains(&key) {
                return true;
            }
            seen.push(key);
        }
    }
    false
}

/// تنفيذ فعل من query رابط؛ يعيد سطر سجل آمنًا (بلا
/// أسرار أبدًا). فعل السر وأي بارامتر سر مرفوضان هنا
/// رفضًا مغلقًا حتى لو كتب المستخدم الرابط يدويًا في
/// شريط العنوان: السر في query يدخل السجل والجلسة.
pub fn handle_action(page: &str, dir: &Path, query: &str) -> String {
    handle_action_channel(page, dir, query, false)
}

/// تنفيذ فعل من جسم POST (`application/x-www-form-
/// urlencoded` كما يرسله نموذج `method=post`): القناة
/// الوحيدة لفعل استيراد كلمات المرور. على المضيف/FFI
/// قراءة جسم الطلب وتمريره هنا دون تسجيله، وحذف أي
/// زوج `private` من الجسم ثم إلحاق `private=1` من
/// عنده إن كانت النافذة خاصة (لا من النموذج)، وإهمال
/// query الرابط تمامًا. العقد الدقيق (توقيع FFI المقترح
/// وحد الجسم ورفض الصفحات) في `docs/TEAM6-FIX-S67-AR.md`.
pub fn handle_action_body(page: &str, dir: &Path, body: &str) -> String {
    handle_action_channel(page, dir, body, true)
}

fn handle_action_channel(page: &str, dir: &Path, query: &str, secret_channel: bool) -> String {
    let params = parse_query(query);
    let action = params.get("action").cloned().unwrap_or_default();
    if !secret_channel && (is_secret_action(page, &action) || has_secret_param(query)) {
        set_notice(
            dir,
            "رفض: أفعال الأسرار لا تعمل من رابط؛ استعمل نموذج الصفحة.",
        );
        return "SECRET_ACTION_REQUIRES_POST".into();
    }
    if has_ambiguous_duplicate(query) {
        set_notice(dir, "رفض: بارامترات مكررة ملتبسة في طلب الفعل.");
        return "STAGE6_AMBIGUOUS_PARAMS_REJECTED".into();
    }
    // S6-04: العرض كان يحجب الخاصة والفعل لا؛ فعل مرحلة 6
    // من نافذة خاصة لا ينفذ على أي مجلد (استيراد/تحديث/
    // حذف تقارير ليست أفعال خاصة).
    if query_is_private(query) {
        return "STAGE6_PRIVATE_REJECTED".into();
    }
    let destructive = matches!(
        (page, action.as_str()),
        ("reliability", "crashes-delete")
            | ("import", "passwords")
            | ("update", "install" | "rollback")
    );
    if destructive && params.get("confirm").map(|v| v != "1").unwrap_or(true) {
        set_notice(dir, "رفض: فعل يحتاج تأكيدًا صريحًا من الواجهة.");
        return "STAGE6_DESTRUCTIVE_REJECTED_NO_CONFIRM".into();
    }
    let get = |k: &str| params.get(k).cloned().unwrap_or_default();
    match (page, action.as_str()) {
        ("reliability", "memory-mode") => {
            // قيمة غير صالحة رفض صريح بلا كتابة فوق الوضع
            // الحالي (لا تحويل صامت لمعتدل — درس S6-05).
            let Some(mode) = MemorySaverMode::try_from_key(&get("mode")) else {
                set_notice(dir, "رفض: وضع موفر ذاكرة غير معروف.");
                return "MEMORY_MODE_REJECTED".into();
            };
            write_file(dir, "memory-saver.txt", mode.key());
            set_notice(dir, format!("وضع موفر الذاكرة: {}", mode.key()));
            format!("MEMORY_MODE {}", mode.key())
        }
        // التعليق الفعلي عند المضيف (يملك التبويبات)؛ هنا سجل فقط.
        ("reliability", "suspend-inactive") => "SUSPEND_INACTIVE_REQUESTED".into(),
        ("reliability", "crashes-delete") => {
            let crashes = dir.join("crashes");
            let mut n = 0;
            if let Ok(rd) = std::fs::read_dir(&crashes) {
                for e in rd.flatten() {
                    if std::fs::remove_file(e.path()).is_ok() {
                        n += 1;
                    }
                }
            }
            set_notice(dir, format!("حُذف {n} تقرير عطل محلي."));
            format!("CRASH_REPORTS_DELETED {n}")
        }
        ("import", "bookmarks") => {
            let text = std::fs::read_to_string(get("path")).unwrap_or_default();
            let mut store = BookmarkStore::parse(&read_file(dir, "bookmarks.txt"));
            match import_chromium_bookmarks(&text, &mut store, now_unix()) {
                Ok(n) => {
                    write_file(dir, "bookmarks.txt", &store.serialize());
                    set_notice(dir, format!("استُوردت {n} إشارة."));
                    format!("IMPORT_BOOKMARKS {n}")
                }
                Err(_) => {
                    set_notice(dir, "تعذر قراءة ملف Bookmarks.");
                    "IMPORT_BOOKMARKS_FAILED".into()
                }
            }
        }
        ("import", "history") => {
            // TEAM7-INTEGRATION: استيراد عبر LinkRuntime
            // مع قصّ احتفاظ البروفايل، لا خام بلا قصّ.
            match crate::integration::import_history_retained(dir, Path::new(&get("path")), 10000) {
                Ok((store, n, pruned)) => {
                    write_file(dir, "history.txt", &store.serialize());
                    // CLOSE-01/MERGE-06: قصّ الاحتفاظ لا
                    // يبتلع صامتًا، والصياغة صافية صريحة:
                    // المقروء يشمل المقصوص، والصافي المحفوظ
                    // من هذا الاستيراد = المقروء − المقصوص.
                    let net = n.saturating_sub(pruned);
                    set_notice(
                        dir,
                        if pruned > 0 {
                            format!(
                                "قُرئ {n} سجل تاريخ من الاستيراد؛ قُصّ {pruned} أقدم من مدة الاحتفاظ، والصافي المحفوظ {net}."
                            )
                        } else {
                            format!("استُورد وحُفظ {net} سجل تاريخ.")
                        },
                    );
                    format!("IMPORT_HISTORY {n} pruned={pruned} net={net}")
                }
                Err(_) => {
                    set_notice(dir, "تعذر قراءة ملف History.");
                    "IMPORT_HISTORY_FAILED".into()
                }
            }
        }
        ("import", "passwords") => {
            let csv = std::fs::read_to_string(get("path")).unwrap_or_default();
            let master = get("master");
            let sealed = read_file(dir, "passwords.vault");
            let mut vault = if sealed.is_empty() {
                PasswordVault::default()
            } else {
                match PasswordVault::unseal(&master, &sealed) {
                    Ok(v) => v,
                    Err(_) => {
                        set_notice(dir, "كلمة مرور خزنة خاطئة؛ لم يُستورد شيء.");
                        return "IMPORT_PASSWORDS_VAULT_LOCKED".into();
                    }
                }
            };
            match import_passwords_csv(&csv, &mut vault, now_unix()) {
                Ok(n) => match vault.seal(&master) {
                    Ok(sealed) => {
                        write_file(dir, "passwords.vault", &sealed);
                        set_notice(
                            dir,
                            format!(
                                "استُوردت {n} كلمة مرور إلى الخزنة المشفرة. احذف ملف CSV بنفسك."
                            ),
                        );
                        format!("IMPORT_PASSWORDS {n}")
                    }
                    Err(_) => "IMPORT_PASSWORDS_SEAL_FAILED".into(),
                },
                Err(_) => {
                    set_notice(dir, "صيغة CSV غير متوقعة؛ لم يُستورد شيء.");
                    "IMPORT_PASSWORDS_FAILED".into()
                }
            }
        }
        ("update", "install") => {
            let root = dir.join("update");
            let manifest = std::fs::read_to_string(get("manifest")).unwrap_or_default();
            let package = std::fs::read(get("package")).unwrap_or_default();
            let current = current_installed_version(&root, "0.1.0");
            // أرشف الثنائي الشغال قبل التبديل حتى يعمل أول
            // تراجع بحزمة حقيقية (لا إضعاف لفحص VIS-08).
            // CLOSE-06: فشل الأرشفة خطأ معلن يوقف التثبيت؛
            // لا تثبيت بلا رجوع أول مضمون ولا ابتلاع صامت.
            match std::env::var("ONYX_SELF_PATH") {
                Ok(self_path)
                    if archive_current_package(
                        &root,
                        &current,
                        std::path::Path::new(&self_path),
                    ) => {}
                _ => {
                    set_notice(
                        dir,
                        "تعذّرت أرشفة النسخة الحالية؛ أُوقف التحديث حتى لا يضيع الرجوع.",
                    );
                    return "UPDATE_ARCHIVE_FAILED".into();
                }
            }
            match install_update_beside(&root, &current, "stable", &manifest, &package) {
                InstallOutcome::InstalledBeside { version } => {
                    set_notice(dir, format!("ثُبّت {version} بجانب الحالي وبصمته سليمة."));
                    format!("UPDATE_INSTALLED_BESIDE {version}")
                }
                InstallOutcome::UpToDate => {
                    set_notice(dir, "لا تحديث أحدث على القناة المستقرة.");
                    "UPDATE_UP_TO_DATE".into()
                }
                InstallOutcome::Rejected(why) => {
                    set_notice(dir, format!("رُفض التحديث: {why}"));
                    format!("UPDATE_REJECTED {why}")
                }
                InstallOutcome::RolledBack { version } => {
                    format!("UPDATE_ROLLED_BACK {version}")
                }
            }
        }
        ("update", "rollback") => match rollback_update(&dir.join("update")) {
            InstallOutcome::RolledBack { version } => {
                set_notice(dir, format!("رجعنا للإصدار {version}؛ البروفايل لم يُمس."));
                format!("UPDATE_ROLLED_BACK {version}")
            }
            _ => {
                set_notice(dir, "لا إصدار سابق للتراجع إليه.");
                "UPDATE_ROLLBACK_NONE".into()
            }
        },
        _ => "STAGE6_UNKNOWN_ACTION".into(),
    }
}

/// رابط داخلي آمن لصفحة مرحلة 6 (للاختبارات والمضيف).
pub fn internal_url(page: &str, query: &str) -> String {
    if query.is_empty() {
        format!("onyx://{page}")
    } else {
        format!(
            "onyx://{page}?{}",
            url_encode(query).replace("%3D", "=").replace("%26", "&")
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("onyx-s6-page-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn pages_rtl_aria_and_actions() {
        let dir = temp_dir("pages");
        std::fs::write(dir.join("profile.txt"), "language=ar\n").unwrap();
        for page in ["reliability", "import", "update", "accessibility"] {
            let html = render_page(page, &dir, "");
            assert!(html.contains("lang=ar dir=rtl"), "{page}");
            assert!(html.contains("aria-label"), "{page}");
            assert!(html.contains(":focus-visible"), "{page}");
        }
        assert_eq!(
            handle_action("reliability", &dir, "action=memory-mode&mode=maximum"),
            "MEMORY_MODE maximum"
        );
        // استيراد إشارات من ملف فعلي
        let bm = dir.join("Bookmarks");
        std::fs::write(
            &bm,
            r#"{"roots":{"bookmark_bar":{"type":"folder","name":"bar","children":[{"type":"url","name":"A","url":"https://a.example"}]}}}"#,
        )
        .unwrap();
        let log = handle_action(
            "import",
            &dir,
            &format!(
                "action=bookmarks&path={}",
                url_encode(&bm.to_string_lossy())
            ),
        );
        assert_eq!(log, "IMPORT_BOOKMARKS 1");
        assert!(read_file(&dir, "bookmarks.txt").contains("a.example"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn close06_archive_failure_aborts_update_install() {
        let dir = temp_dir("close06");
        std::env::set_var("ONYX_SELF_PATH", dir.join("no-such-binary"));
        let log = handle_action(
            "update",
            &dir,
            "action=install&confirm=1&manifest=/nonexistent&package=/nonexistent",
        );
        std::env::remove_var("ONYX_SELF_PATH");
        assert_eq!(log, "UPDATE_ARCHIVE_FAILED");
        assert!(!dir.join("update/current.txt").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn merge06_notice_persists_on_disk_until_seen() {
        let dir = temp_dir("merge06");
        set_notice(&dir, "قُرئ 2 سجل تاريخ؛ قُصّ 1، والصافي المحفوظ 1.");
        // محاكاة إعادة إقلاع: ذاكرة فارغة والملف باقٍ.
        notice_map()
            .lock()
            .unwrap()
            .remove(&dir.to_string_lossy().into_owned());
        // عرض خاصة لا يعرضه ولا يستهلكه من القرص.
        assert!(!render_page("import", &dir, "private=1").contains("الصافي المحفوظ"));
        assert!(dir.join("notice.txt").exists());
        // أول عرض عادي يعرضه مرة واحدة ثم يُحذف.
        assert!(render_page("import", &dir, "").contains("الصافي المحفوظ 1"));
        assert!(!dir.join("notice.txt").exists());
        assert!(!render_page("import", &dir, "").contains("الصافي المحفوظ"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn conf2_notice_per_profile_private_and_strict_mode() {
        let a = temp_dir("conf2-a");
        let b = temp_dir("conf2-b");
        // إشعار A لا يظهر في B ولا يُستهلك منه (S6-01).
        assert_eq!(
            handle_action("reliability", &a, "action=memory-mode&mode=maximum"),
            "MEMORY_MODE maximum"
        );
        assert!(!render_page("reliability", &b, "").contains("وضع موفر الذاكرة: maximum"));
        // عرض خاصة بنفس المجلد لا يعرض الإشعار ولا يستهلكه.
        assert!(!render_page("reliability", &a, "private=1").contains("وضع موفر الذاكرة: maximum"));
        assert!(render_page("reliability", &a, "").contains("وضع موفر الذاكرة: maximum"));
        // وضع غير صالح: رفض بلا كتابة فوق الحالي.
        assert_eq!(
            handle_action("reliability", &a, "action=memory-mode&mode=hourr"),
            "MEMORY_MODE_REJECTED"
        );
        assert_eq!(read_file(&a, "memory-saver.txt"), "maximum");
        // فعل من خاصة لا ينفذ (S6-04) حتى مع confirm.
        assert_eq!(
            handle_action(
                "reliability",
                &a,
                "action=crashes-delete&confirm=1&private=1"
            ),
            "STAGE6_PRIVATE_REJECTED"
        );
        assert_eq!(
            handle_action("update", &a, "action=rollback&confirm=1&private=1"),
            "STAGE6_PRIVATE_REJECTED"
        );
        let _ = std::fs::remove_dir_all(&a);
        let _ = std::fs::remove_dir_all(&b);
    }

    #[test]
    fn c6_fix_s67_import_master_post_only() {
        let dir = temp_dir("fix-s67");
        let csv = dir.join("passwords.csv");
        std::fs::write(
            &csv,
            "name,url,username,password\nA,https://a.example,u,p1\n",
        )
        .unwrap();
        let path = url_encode(&csv.to_string_lossy());
        // النموذج وحده POST؛ نموذجا الإشارات/السجل GET كما هما.
        let html = render_page("import", &dir, "");
        assert_eq!(html.matches("method=post").count(), 1, "{html}");
        assert!(html.contains("<form action=\"onyx://import\" method=post>"));
        assert!(html.contains("name=master autocomplete=off"));
        // GET بكل التنكرات: فعل/مفتاح مرمّز، ازدواج فعل
        // بالاتجاهين، حالة أحرف، وسر مع فعل آخر — كلها
        // رفض مغلق ولا خزنة تُختم بكلمة من رابط.
        for q in [
            format!("action=passwords&confirm=1&path={path}&master=master-pass-1"),
            format!("action=passwords&confirm=1&path={path}&%6daster=master-pass-1"),
            format!("action=%70asswords&confirm=1&path={path}&master=master-pass-1"),
            format!("action=passwords&action=bookmarks&confirm=1&path={path}&master=master-pass-1"),
            format!("action=bookmarks&action=passwords&confirm=1&path={path}&master=master-pass-1"),
            format!("ACTION=passwords&confirm=1&path={path}&master=master-pass-1"),
            format!("action=bookmarks&path={path}&master=master-pass-1"),
            format!("action=passwords&confirm=1&path={path}"),
        ] {
            assert_eq!(
                handle_action("import", &dir, &q),
                "SECRET_ACTION_REQUIRES_POST",
                "{q}"
            );
            assert!(!dir.join("passwords.vault").exists(), "{q}");
        }
        // فاصلة منقوطة لا تُنفذ أصلًا.
        assert_eq!(
            handle_action(
                "import",
                &dir,
                &format!("action=passwords;master=master-pass-1&confirm=1&path={path}")
            ),
            "STAGE6_UNKNOWN_ACTION"
        );
        assert!(!dir.join("passwords.vault").exists());
        // ازدواج ملتبس في الجسم وخاصة مزوّرة بالازدواج:
        // رفض قبل أي تنفيذ.
        assert_eq!(
            handle_action_body(
                "import",
                &dir,
                &format!("action=passwords&confirm=1&path={path}&master=a&master=master-pass-1")
            ),
            "STAGE6_AMBIGUOUS_PARAMS_REJECTED"
        );
        assert_eq!(
            handle_action_body(
                "import",
                &dir,
                &format!(
                    "action=passwords&confirm=1&path={path}&master=master-pass-1&private=1&private=0"
                )
            ),
            "STAGE6_AMBIGUOUS_PARAMS_REJECTED"
        );
        assert!(!dir.join("passwords.vault").exists());
        // خاصة بعلم المضيف في الجسم: لا استيراد (S6-04).
        assert_eq!(
            handle_action_body(
                "import",
                &dir,
                &format!("action=passwords&confirm=1&path={path}&master=master-pass-1&private=1")
            ),
            "STAGE6_PRIVATE_REJECTED"
        );
        assert!(!dir.join("passwords.vault").exists());
        // الجسم وحده ينفذ، والسجل/العرض بلا السر.
        let log = handle_action_body(
            "import",
            &dir,
            &format!("action=passwords&confirm=1&path={path}&master=master-pass-1"),
        );
        assert_eq!(log, "IMPORT_PASSWORDS 1");
        assert!(dir.join("passwords.vault").exists());
        assert!(!log.contains("master-pass-1"));
        assert!(!render_page("import", &dir, "").contains("master-pass-1"));
        assert!(!read_file(&dir, "passwords.vault").contains("master-pass-1"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn team7_secfix_duplicate_secret_and_private_disguises_rejected() {
        let dir = temp_dir("team7-dup6");
        let csv = dir.join("passwords.csv");
        std::fs::write(
            &csv,
            "name,url,username,password\nA,https://a.example,u,p1\n",
        )
        .unwrap();
        let path = url_encode(&csv.to_string_lossy());
        for body in [
            format!("action=passwords&confirm=1&path={path}&master=a&MASTER=master-pass-1"),
            format!("action=passwords&confirm=1&path={path}&master"),
            format!("action=passwords&confirm=1&path={path}&master=master-pass-1&private"),
            format!(
                "action=passwords&confirm=1&path={path}&master=master-pass-1&Private=1&private=0"
            ),
        ] {
            assert_eq!(
                handle_action_body("import", &dir, &body),
                "STAGE6_AMBIGUOUS_PARAMS_REJECTED",
                "{body}"
            );
            assert!(!dir.join("passwords.vault").exists(), "{body}");
        }
        assert_eq!(
            handle_action(
                "import",
                &dir,
                &format!("action=bookmarks&path={path}&MASTER=x")
            ),
            "SECRET_ACTION_REQUIRES_POST"
        );
        for query in ["private=1&private=0", "private", "Private=1"] {
            assert!(
                render_page("import", &dir, query).contains("نافذة خاصة"),
                "{query}"
            );
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
