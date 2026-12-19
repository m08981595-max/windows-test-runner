//! صفحات مرحلة 7 الداخلية وأفعالها — المنطق في Rust
//! (`stage7_core`) والمضيف يعرض HTML ويمرر الأفعال عبر
//! FFI، وكلها خلف حارس S23-01 (لا وصول من محتوى ويب).
//! استخراج الصفحة الحالية (قراءة/وسائط/نص) يطلبه المستخدم
//! من قائمة المضيف فقط، ونتيجة الاستخراج لا تُقبل إلا
//! لطلب معلّق بمعرّف متصفحه. جلب RSS/خدمة الترجمة/المساعد
//! ينفذه المضيف عبر شبكة Chromium ‏(CefURLRequest) بمواصفة
//! من Rust، لخدمة/مصدر يختاره المستخدم فقط. الأسرار
//! (مفاتيح خدمة، كلمة سر مزامنة) لا تُسجَّل ولا تُعاد
//! عرضها؛ المفتاح يُكتب فقط (write-only) في ملف بروفايل.
//! نماذج الأسرار `method=post` (C6-FIX-S67/REVSEC-01/
//! LINK-08، بنمط مرحلتي 4/5): ضبط الترجمة والمساعد
//! (`key`) وتصدير/استيراد Sync (`passphrase`) في جسم
//! الطلب لا في query الرابط، فلا تدخل شريط العنوان ولا
//! سجل التنقل ولا الجلسة. قناة query (`handle_action`)
//! ترفض أفعال الأسرار وأي بارامتر سر رفضًا مغلقًا؛
//! التنفيذ عبر `handle_action_body` فقط. عقد المضيف/FFI
//! اللازم لربط الجسم موثق بدقة في
//! `docs/TEAM6-FIX-S67-AR.md`؛ حتى يُربط ترفض أفعال
//! الأسرار ولا تتسرب عبر GET.

use std::path::Path;
use std::sync::Mutex;

use crate::data_stage4::BookmarkStore;
use crate::pages_stage45::{parse_query, url_decode, url_encode};
use crate::stage7_core::{
    assistant_feature_enabled_by_default, assistant_history_enabled_by_default,
    auto_translate_enabled_by_default, build_chat_request, build_sync_payload,
    build_translate_fetch_spec, chunk_text, detect_language, detect_media, discover_feed_urls,
    discovered_url_allowed, esc_field, export_sync_bundle, extract_article, glossary_translate,
    html_to_text, http_url_is_well_formed, import_sync_bundle, local_tor_listening,
    merge_translate_chunks, news_default_enabled_for_locale, normalize_http_url_scheme,
    parse_chat_response, parse_feed, parse_locale_value, parse_sync_payload,
    parse_translate_response, percent_decode_bounded, sanitize_page_url, strip_secret_query_params,
    sync_bundle_needs_upgrade, translate_job_fingerprint, unesc_field, url_looks_readable_hint,
    validate_service_endpoint, validate_sync_qr_data, Article, ArticleBlock, BlockKind, NewsFeed,
    NewsItem, PlaylistItem, DEFAULT_PLAYLIST_ID, READER_PREF_COLUMN_WIDTH, READER_PREF_FONT_SIZE,
    READER_PREF_THEME, SYNC_QR_CURRENT_VERSION,
};

// S7-06: إشعار لكل مجلد بيانات (بروفايل/خاصة) لا عالمي،
// فلا يتسرب إشعار نافذة خاصة لعادية أو العكس.
static NOTICE: std::sync::OnceLock<Mutex<std::collections::HashMap<String, String>>> =
    std::sync::OnceLock::new();
fn notice_map() -> &'static Mutex<std::collections::HashMap<String, String>> {
    NOTICE.get_or_init(|| Mutex::new(std::collections::HashMap::new()))
}
fn set_notice(dir: &Path, s: impl Into<String>) {
    notice_map()
        .lock()
        .unwrap()
        .insert(dir.to_string_lossy().into_owned(), s.into());
}
fn take_notice(dir: &Path) -> String {
    notice_map()
        .lock()
        .unwrap()
        .remove(&dir.to_string_lossy().into_owned())
        .unwrap_or_default()
}
/// فحص شكل رابط http/https من النواة (منفذ/مضيف/
/// اعتماد)؛ لا يحجب عنوانًا داخليًا أضافه المستخدم
/// بيده لخدمته المحلية. حجب الداخلي على ما اكتُشف من
/// الويب أو ورد من حزمة: `discovered_url_allowed`.
fn valid_http_url(url: &str) -> bool {
    http_url_is_well_formed(url)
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

fn config_get(dir: &Path, key: &str) -> String {
    for line in read_file(dir, "stage7.txt").lines() {
        if let Some((k, v)) = line.split_once('=') {
            if k == key {
                return unesc_field(v);
            }
        }
    }
    String::new()
}
fn config_set(dir: &Path, key: &str, value: &str) {
    let mut lines: Vec<String> = read_file(dir, "stage7.txt")
        .lines()
        .filter(|l| !l.starts_with(&format!("{key}=")))
        .map(str::to_string)
        .collect();
    lines.push(format!("{key}={}", esc_field(value)));
    write_file(dir, "stage7.txt", &format!("{}\n", lines.join("\n")));
}
fn key_get(dir: &Path, key: &str) -> String {
    // C6-FIX2-SYNC: قراءة بلا اتباع رابط مزروع؛ وجهة رابط
    // تُرفض (فارغة) ولا تُقرأ ضحيتها كمفاتيح.
    let text = crate::vault::read_sealed_file(&dir.join("stage7-keys.txt")).unwrap_or_default();
    for line in text.lines() {
        if let Some((k, v)) = line.split_once('=') {
            if k == key {
                return unesc_field(v);
            }
        }
    }
    String::new()
}
fn key_set(dir: &Path, key: &str, value: &str) {
    // الأسطر القائمة من قراءة بلا اتباع رابط (أعلاه)، فلا
    // تُبتلع محتويات ضحية رابط مزروع في ملف المفاتيح.
    let existing = crate::vault::read_sealed_file(&dir.join("stage7-keys.txt")).unwrap_or_default();
    let mut lines: Vec<String> = existing
        .lines()
        .filter(|l| !l.starts_with(&format!("{key}=")))
        .map(str::to_string)
        .collect();
    if !value.is_empty() {
        lines.push(format!("{key}={}", esc_field(value)));
    }
    // S7-05 + C6-FIX2-SYNC: نفس كتابة الخزنة الآمنة
    // (`write_sealed_atomic`) لا مؤقت متوقع
    // `stage7-keys.txt.tmp`: مؤقت عشوائي `create_new`
    // بصلاحيات 0600 منذ الإنشاء، وrename يستبدل وجهة
    // رابط مزروع نفسها فلا يُكتب هدفها، على كل المنصات
    // (سابقًا غير Unix كان `fs::write` على المؤقت
    // المتوقع يتبع رابطًا مزروعًا فيه).
    let path = dir.join("stage7-keys.txt");
    let text = format!("{}\n", lines.join("\n"));
    let _ = crate::vault::write_sealed_atomic(&path, text.as_bytes());
}

const STYLE: &str = "<style>body{font-family:sans-serif;background:#0a0a0c;color:#f5f5f7;\
margin:0;padding:28px 36px}h1{font-size:26px}a{color:#ffd60a}table{width:100%;\
border-collapse:collapse}td,th{padding:8px;border-bottom:1px solid #2a2a30;text-align:right}\
input,select,textarea{background:#17171c;color:#fff;border:1px solid #333;border-radius:8px;\
padding:8px;min-width:280px}textarea{width:92%;min-height:110px}\
button{background:#fff;color:#000;border:0;border-radius:8px;padding:8px 16px;cursor:pointer;margin:4px}\
:focus-visible{outline:3px solid #ffd60a;outline-offset:2px}\
.card{background:#131318;border:1px solid #26262e;border-radius:14px;padding:16px;margin:12px 0}\
.muted{color:#b8b8c0}.notice{background:#1d2a1d;border:1px solid #2f5d2f;padding:10px;\
border-radius:10px}.warn{color:#ffb340}code{direction:ltr;unicode-bidi:embed}\
.bubble{border-radius:14px;padding:12px 16px;margin:10px 0;max-width:82%;white-space:pre-wrap}\
.user{background:#26262e;margin-inline-start:auto}.assistant{background:#17171c;border:1px solid #333}\
.system{background:#2a2113;border:1px solid #6b5518}.gate{display:inline-block;padding:2px 10px;border-radius:999px;border:1px solid #444;font-size:13px}.gate-ready{border-color:#2f5d2f;color:#9fe8a9}.gate-blocked{border-color:#6b5518;color:#ffb340}.chip{display:inline-block;padding:1px 8px;border-radius:999px;background:#26262e;color:#ffd60a;font-size:12px}</style>";

fn shell(dir: &Path, title: &str, private: bool, body: &str) -> String {
    let notice = take_notice(dir);
    let notice_html = if notice.is_empty() {
        String::new()
    } else {
        format!("<p class=notice role=status>{}</p>", esc(&notice))
    };
    let private_html = if private {
        "<p class=warn>نافذة خاصة: بيانات هذه الصفحة مؤقتة وتُمحى عند إغلاق النافذة، ولا تمس البروفايل العادي.</p>"
    } else {
        ""
    };
    format!(
        "<!doctype html><html lang=ar dir=rtl><head><meta charset=utf-8>\
         <title>{title} — ONYX RUST</title>{STYLE}</head><body>\
         <main aria-label=\"{title}\"><h1>{title}</h1>{notice_html}{private_html}{body}</main></body></html>"
    )
}

fn is_private(query: &str) -> bool {
    query_is_private(query)
}

// ---------- مخازن ----------

fn load_feeds(dir: &Path) -> Vec<NewsFeed> {
    load_feeds_file(dir, "news-feeds.txt")
}
fn load_feeds_file(dir: &Path, name: &str) -> Vec<NewsFeed> {
    read_file(dir, name)
        .lines()
        .filter_map(|l| {
            let mut p = l.split('\t');
            Some(NewsFeed {
                url: unesc_field(p.next()?),
                title: unesc_field(p.next().unwrap_or("")),
            })
        })
        // نفس فحص الإضافة: رابط ببيانات اعتماد أو مسافات
        // مزروع في ملف/حزمة مزامنة لا يُحمَّل ولا يُجلب.
        .filter(|f| valid_http_url(&f.url))
        .collect()
}
fn save_feeds(dir: &Path, feeds: &[NewsFeed]) {
    save_feeds_file(dir, "news-feeds.txt", feeds);
}
fn save_feeds_file(dir: &Path, name: &str, feeds: &[NewsFeed]) {
    let text: String = feeds
        .iter()
        .map(|f| format!("{}\t{}\n", esc_field(&f.url), esc_field(&f.title)))
        .collect();
    write_file(dir, name, &text);
}
fn load_items(dir: &Path) -> Vec<NewsItem> {
    read_file(dir, "news-items.txt")
        .lines()
        .filter_map(|l| {
            let p: Vec<&str> = l.split('\t').collect();
            if p.len() < 5 {
                return None;
            }
            Some(NewsItem {
                feed_url: unesc_field(p[0]),
                title: unesc_field(p[1]),
                link: unesc_field(p[2]),
                published: unesc_field(p[3]),
                summary: unesc_field(p[4]),
            })
        })
        // خبر محفوظ برابط داخلي من خلاصة عامة (زرع قديم
        // أو ملف معبث) لا يُعرض؛ رابط نفس مضيف خلاصة
        // محلية يبقى.
        .filter(|it| discovered_url_allowed(&it.feed_url, &it.link))
        .collect()
}
fn save_items(dir: &Path, items: &[NewsItem]) {
    let text: String = items
        .iter()
        .take(500)
        .map(|it| {
            format!(
                "{}\t{}\t{}\t{}\t{}\n",
                esc_field(&it.feed_url),
                esc_field(&it.title),
                esc_field(&it.link),
                esc_field(&it.published),
                esc_field(&it.summary)
            )
        })
        .collect();
    write_file(dir, "news-items.txt", &text);
}
fn merge_items(dir: &Path, new_items: Vec<NewsItem>) -> (usize, usize) {
    let mut items = load_items(dir);
    let mut added = 0;
    for it in new_items {
        if !items.iter().any(|x| x.link == it.link) {
            items.insert(0, it);
            added += 1;
        }
    }
    items.truncate(500);
    let total = items.len();
    save_items(dir, &items);
    (added, total)
}

fn load_playlist(dir: &Path) -> Vec<PlaylistItem> {
    load_playlist_file(dir, "playlist.txt")
}
fn load_playlist_file(dir: &Path, name: &str) -> Vec<PlaylistItem> {
    read_file(dir, name)
        .lines()
        .filter_map(|l| {
            let p: Vec<&str> = l.split('\t').collect();
            if p.len() < 5 {
                return None;
            }
            let url = unesc_field(p[1]);
            // نفس فحص الإضافة/الكشف عند التحميل أيضًا:
            // عنصر مزروع في ملف أو حزمة مزامنة برابط فيه
            // بيانات اعتماد/مسافات لا يُعرض ولا يُشغَّل،
            // ونوع غير معروف يُعاد اشتقاقه من الرابط أو
            // يُرفض، ورابط الصفحة بلا query/اعتماد.
            if !valid_http_url(&url) {
                return None;
            }
            let kind = unesc_field(p[2]);
            let kind = if matches!(kind.as_str(), "video" | "audio" | "stream") {
                kind
            } else {
                crate::stage7_core::media_kind_for(&url, "")?.to_string()
            };
            Some(PlaylistItem {
                title: unesc_field(p[0]),
                url,
                kind,
                page_url: sanitize_page_url(&unesc_field(p[3])),
                added_unix: p[4].parse().unwrap_or(0),
            })
        })
        .collect()
}
fn save_playlist(dir: &Path, items: &[PlaylistItem]) {
    save_playlist_file(dir, "playlist.txt", items);
}
fn save_playlist_file(dir: &Path, name: &str, items: &[PlaylistItem]) {
    let text: String = items
        .iter()
        .map(|it| {
            format!(
                "{}\t{}\t{}\t{}\t{}\n",
                esc_field(&it.title),
                esc_field(&it.url),
                esc_field(&it.kind),
                esc_field(&it.page_url),
                it.added_unix
            )
        })
        .collect();
    write_file(dir, name, &text);
}

fn load_chat(dir: &Path) -> Vec<(String, String)> {
    // TEAM12: إعداد تخزين السجل مطفأ = قاعدة السجل لا
    // تُفتح كما الأصل (`kBraveChatStorageEnabled`)؛
    // الملف القائم لا يُحذف ولا يُعرض.
    if config_get(dir, "onyx.ai_chat.storage_enabled") == "0" {
        return Vec::new();
    }
    read_file(dir, "leo-chat.txt")
        .lines()
        .filter_map(|l| {
            let (role, text) = l.split_once('\t')?;
            Some((role.to_string(), unesc_field(text)))
        })
        .collect()
}
fn save_chat(dir: &Path, chat: &[(String, String)]) {
    // بوابة سجل المساعد من كريت ai-chat بافتراضيات الأصل:
    // إن عُطّل السجل لا تُحفظ المحادثة على القرص.
    if !assistant_history_enabled_by_default() {
        write_file(dir, "leo-chat.txt", "");
        return;
    }
    // TEAM12: إعداد المستخدم لتخزين السجل مطفأ = لا
    // كتابة جديدة، والملف القائم يبقى كما هو (الأصل
    // لا يفتح القاعدة ولا يحذفها بإطفاء الإعداد)؛
    // الحذف الصريح بزر مسح المحادثة وحده. مسح صريح
    // بمحادثة فارغة يمرّ دائمًا.
    if !chat.is_empty() && config_get(dir, "onyx.ai_chat.storage_enabled") == "0" {
        return;
    }
    let start = chat.len().saturating_sub(200);
    let text: String = chat[start..]
        .iter()
        .map(|(r, t)| format!("{r}\t{}\n", esc_field(t)))
        .collect();
    write_file(dir, "leo-chat.txt", &text);
}

fn save_article(dir: &Path, a: &Article) {
    let mut text = format!(
        "{}\t{}\t{}\t{}\n",
        esc_field(&a.title),
        esc_field(&a.url),
        a.word_count,
        a.reading_minutes
    );
    for b in &a.blocks {
        let kind = match b.kind {
            BlockKind::Heading(n) => format!("h{n}"),
            BlockKind::Paragraph => "p".into(),
            BlockKind::ListItem => "li".into(),
            BlockKind::Quote => "q".into(),
            BlockKind::Pre => "pre".into(),
        };
        text += &format!("{kind}\t{}\n", esc_field(&b.text));
    }
    write_file(dir, "reader-article.txt", &text);
}
fn load_article(dir: &Path) -> Option<Article> {
    let raw = read_file(dir, "reader-article.txt");
    let mut lines = raw.lines();
    let head: Vec<&str> = lines.next()?.split('\t').collect();
    if head.len() < 4 {
        return None;
    }
    let blocks = lines
        .filter_map(|l| {
            let (kind, text) = l.split_once('\t')?;
            let kind = match kind {
                "h1" => BlockKind::Heading(1),
                "h2" => BlockKind::Heading(2),
                "h3" => BlockKind::Heading(3),
                "h4" => BlockKind::Heading(4),
                "h5" => BlockKind::Heading(5),
                "h6" => BlockKind::Heading(6),
                "li" => BlockKind::ListItem,
                "q" => BlockKind::Quote,
                "pre" => BlockKind::Pre,
                _ => BlockKind::Paragraph,
            };
            Some(ArticleBlock {
                kind,
                text: unesc_field(text),
            })
        })
        .collect();
    Some(Article {
        title: unesc_field(head[0]),
        url: unesc_field(head[1]),
        word_count: head[2].parse().unwrap_or(0),
        reading_minutes: head[3].parse().unwrap_or(1),
        blocks,
    })
}

// ---------- الصفحات ----------

pub fn render_page(page: &str, dir: &Path, query: &str) -> String {
    let private = is_private(query);
    match page {
        "reader" => reader_page(dir, private),
        "translate" => translate_page(dir, private),
        "news" => news_page(dir, private),
        "playlist" => playlist_page(dir, private, query),
        "leo" => leo_page(dir, private),
        "sync" => sync_page(dir, private),
        "tor" => tor_page(dir, private),
        "rewards" => rewards_page(dir, private),
        "services" => services_page(dir, private, query),
        "host-surfaces" => host_surfaces_page(dir, private),
        "search" => search_page(dir, private, query),
        _ => shell(dir, "مرحلة 7", private, "<p>صفحة غير معروفة.</p>"),
    }
}

/// قراءة تفضيل قراءة بمفتاح الأصل من كريت speedreader،
/// مع سقوط لمفتاح shell القديم حتى لا تضيع تفضيلات
/// محفوظة قبل الربط؛ الكتابة بالمفتاح الأصلي فقط.
fn reader_pref_get(dir: &Path, original_key: &str, legacy_key: &str) -> String {
    let value = config_get(dir, original_key);
    if value.is_empty() {
        config_get(dir, legacy_key)
    } else {
        value
    }
}

/// بحث ONYX (SPEC بندا 25/26): مقابلنا الخاص لا نقطة
/// Brave. خدمة البحث الشبكية عندنا غير منشورة بعد،
/// فالصفحة بوابة صريحة: نتائج محلية من سجل/إشارات هذا
/// المجلد وحده (خاصة لا ترى العادية)، ولا استعلام
/// يُرسل لأي جهة؛ المحركات الخارجية روابط اختيار
/// صريح ينقرها المستخدم بنفسه.
fn search_page(dir: &Path, private: bool, query: &str) -> String {
    let params = parse_query(query);
    let q = params.get("q").cloned().unwrap_or_default();
    let needle = q.trim().to_lowercase();
    let mut local = String::new();
    if !needle.is_empty() {
        let mut hits = 0;
        for line in read_file(dir, "history.txt").lines().rev() {
            let mut parts = line.splitn(3, '\t');
            let _ts = parts.next();
            let (Some(url), title) = (parts.next(), parts.next().unwrap_or("")) else {
                continue;
            };
            if url.to_lowercase().contains(&needle) || title.to_lowercase().contains(&needle) {
                local += &format!(
                    "<div class=row><a href=\"{}\">{}</a><br><span class=muted>{}</span></div>",
                    esc(url),
                    esc(if title.is_empty() { url } else { title }),
                    esc(url)
                );
                hits += 1;
                if hits >= 20 {
                    break;
                }
            }
        }
        for line in read_file(dir, "bookmarks.txt").lines() {
            let mut parts = line.split('\t');
            let (Some(title), Some(url)) = (parts.next(), parts.next()) else {
                continue;
            };
            if url.to_lowercase().contains(&needle) || title.to_lowercase().contains(&needle) {
                local += &format!(
                    "<div class=row>★ <a href=\"{}\">{}</a><br><span class=muted>{}</span></div>",
                    esc(url),
                    esc(title),
                    esc(url)
                );
                hits += 1;
                if hits >= 40 {
                    break;
                }
            }
        }
        if hits == 0 {
            local = "<p class=muted>لا نتائج محلية في السجل والإشارات.</p>".into();
        }
    }
    let enc = url_encode(&q);
    let body = format!(
        "<div class=card><form method=get action=\"onyx://search\">\
         <input name=q value=\"{}\" placeholder=\"ابحث في ONYX\"> <button>بحث</button></form>\
         <p class=warn>خدمة بحث ONYX الشبكية غير منشورة بعد؛ لم يُرسل استعلامك لأي جهة.\
         النتائج أدناه محلية من جهازك فقط.</p></div>{local}\
         <div class=card><p>ابحث خارجيًا باختيارك الصريح:</p>\
         <p><a href=\"https://duckduckgo.com/?q={enc}\">DuckDuckGo</a> · \
         <a href=\"https://www.google.com/search?q={enc}\">Google</a> · \
         <a href=\"https://www.bing.com/search?q={enc}\">Bing</a></p>\
         <p class=muted>غيّر المحرك الافتراضي من <a href=\"onyx://settings\">الإعدادات</a>.</p></div>",
        esc(&q)
    );
    shell(
        dir,
        "بحث ONYX",
        private,
        &format!(
            "{}{body}",
            dedicated_service_card(dir, onyx_rust_services::ServiceId::Search, private)
        ),
    )
}

fn reader_page(dir: &Path, private: bool) -> String {
    let font: u32 = reader_pref_get(dir, READER_PREF_FONT_SIZE, "reader_font")
        .parse()
        .unwrap_or(18);
    let font = font.clamp(14, 26);
    let width: u32 = reader_pref_get(dir, READER_PREF_COLUMN_WIDTH, "reader_width")
        .parse()
        .unwrap_or(760);
    let width = width.clamp(480, 1100);
    let theme = reader_pref_get(dir, READER_PREF_THEME, "reader_theme");
    let (bg, fg) = match theme.as_str() {
        "light" => ("#ffffff", "#111111"),
        "sepia" => ("#f4ecd8", "#433422"),
        _ => ("#111114", "#f5f5f7"),
    };
    let prefs = format!(
        "<div class=card><form method=get action=\"onyx://reader\">\
         <input type=hidden name=action value=set-prefs>\
         <label>حجم الخط <input name=font type=number min=14 max=26 value={font}></label> \
         <label>عرض العمود <input name=width type=number min=480 max=1100 step=20 value={width}></label> \
         <label>السمة <select name=theme>\
         <option value=dark{}>داكنة</option><option value=light{}>فاتحة</option>\
         <option value=sepia{}>ورقية</option></select></label> \
         <button>حفظ</button></form>\
         <p class=muted>افتح مقالًا ثم اختر «وضع القراءة» من القائمة الرئيسية؛ الاستخراج محلي من الصفحة نفسها بلا خادم.</p></div>",
        if theme == "dark" || theme.is_empty() { " selected" } else { "" },
        if theme == "light" { " selected" } else { "" },
        if theme == "sepia" { " selected" } else { "" },
    );
    let Some(a) = load_article(dir) else {
        return shell(
            dir,
            "وضع القراءة Speedreader",
            private,
            &format!("{prefs}<p>لا مقال مستخرج بعد.</p>"),
        );
    };
    let mut body = String::new();
    for b in &a.blocks {
        body += &match b.kind {
            // إزاحة مستوى واحد تحت عنوان الصفحة، بسقف h6.
            BlockKind::Heading(n) => {
                let tag = format!("h{}", (n + 1).min(6));
                format!("<{tag}>{}</{tag}>", esc(&b.text))
            }
            BlockKind::Paragraph => format!("<p>{}</p>", esc(&b.text)),
            BlockKind::ListItem => format!("<li>{}</li>", esc(&b.text)),
            BlockKind::Quote => format!("<blockquote>{}</blockquote>", esc(&b.text)),
            BlockKind::Pre => format!("<pre>{}</pre>", esc(&b.text)),
        };
    }
    let readable_note = if a.is_readable() {
        String::new()
    } else {
        "<p class=warn>تنبيه: نص هذه الصفحة قصير؛ قد لا تكون مقالًا قابلًا للقراءة.</p>".into()
    };
    // تلميح رابط الأصل (كريت speedreader) إشارة فقط؛
    // حكم النص المستخرج أعلاه هو المعروض للمستخدم.
    let hint_note = if url_looks_readable_hint(&a.url) {
        "<p class=muted>رابط الصفحة نفسه يبدو رابط مقال (تلميح Speedreader الأصلي).</p>"
    } else {
        ""
    };
    shell(
        dir,
        "وضع القراءة Speedreader",
        private,
        &format!(
            "{prefs}{readable_note}{hint_note}<article style=\"background:{bg};color:{fg};\
             max-width:{width}px;margin:0 auto;padding:28px;border-radius:16px;\
             font-size:{font}px;line-height:1.9\"><h2>{}</h2>\
             <p class=muted>{} كلمة · نحو {} دقيقة قراءة · <code>{}</code></p>{body}</article>",
            esc(&a.title),
            a.word_count,
            a.reading_minutes,
            esc(&a.url)
        ),
    )
}

/// قرارات الخدمات المحفوظة في بروفايل هذا المجلد
/// (TF-10): `service_<key>_enabled/consent` في
/// `stage7.txt`، وقيمة `"1"` وحدها نعم. غياب القرار =
/// مطفأة، ووجود وجهة لا يصنع تفعيلًا ولا موافقة.
/// استثناءا الأصل (TEAM12): P3A مفعّل افتراضيًا كما
/// Brave Browser فغيابه تفعيل و`"0"` وحدها إطفاء،
/// وSync/P3A بلا موافقة ثانية — مفتاح P3A وبدء
/// سلسلة Sync هما التحكم الوحيد كما الأصل.
fn service_decision(
    dir: &Path,
    id: onyx_rust_services::ServiceId,
) -> onyx_rust_services::shell_bridge::ServiceDecision {
    use onyx_rust_services::shell_bridge::{decision_config_key, decision_from_config_values_for};
    decision_from_config_values_for(
        id,
        &config_get(dir, &decision_config_key(id, false)),
        &config_get(dir, &decision_config_key(id, true)),
    )
}

/// نماذج صفحات الخدمات لبروفايل على القرص
/// (TEAM10-PAGEMODEL): التهيئة نفسها التي يقرأها
/// ملخص إقلاع المضيفين في `integration` (وجهات الست
/// عشرة + قرارات صريحة)، فبوابة الصفحة هي بوابة
/// الملخص لا مسارًا موازيًا.
fn page_models_for_dir(dir: &Path) -> Vec<onyx_rust_services::shell_bridge::PageModel> {
    crate::integration::page_models_for_dir(dir)
}

fn page_model_for(
    dir: &Path,
    id: onyx_rust_services::ServiceId,
) -> Option<onyx_rust_services::shell_bridge::PageModel> {
    page_models_for_dir(dir)
        .into_iter()
        .find(|m| m.service == id)
}

fn surface_ar(surface: onyx_rust_services::shell_bridge::Surface) -> &'static str {
    use onyx_rust_services::shell_bridge::Surface;
    match surface {
        Surface::Settings => "الإعدادات",
        Surface::Sidebar => "الشريط الجانبي",
        Surface::NewTab => "صفحة التبويب الجديد",
        Surface::Toolbar => "شريط الأدوات",
        Surface::AddressBar => "شريط العنوان",
    }
}

/// وجهة محفوظة صالحة الشكل للعرض: قيمة فاسدة أو
/// وجهة Brave مزروعة في الملف لا تُعاد طباعتها في
/// الصفحة (قد تحمل اعتمادًا) بل تُعلن مرفوضة.
fn display_endpoint(dir: &Path, id: onyx_rust_services::ServiceId) -> Option<String> {
    let raw = crate::integration::service_endpoint_for_dir(dir, id)?;
    onyx_rust_services::Endpoint::parse(&raw)
        .ok()
        .map(|ep| ep.origin().to_string())
}

fn has_rejected_endpoint(dir: &Path, id: onyx_rust_services::ServiceId) -> bool {
    match crate::integration::service_endpoint_for_dir(dir, id) {
        Some(raw) => onyx_rust_services::Endpoint::parse(&raw).is_err(),
        None => false,
    }
}

/// نماذج قرار التفعيل/الموافقة لخدمة (TF-10): كل
/// قرار وحده وبزر صريح، والخاصة عرض فقط.
fn decision_forms(dir: &Path, id: onyx_rust_services::ServiceId, private: bool) -> String {
    if private {
        return String::new();
    }
    let decision = service_decision(dir, id);
    let key = id.key();
    // Sync/P3A: تحكم واحد كما الأصل، بلا نموذج موافقة ثانية.
    let single_control = matches!(
        id,
        onyx_rust_services::ServiceId::Sync | onyx_rust_services::ServiceId::P3a
    );
    let toggle = if decision.enabled {
        format!(
            "<form method=get action=\"onyx://services\">\
             <input type=hidden name=action value=disable>\
             <input type=hidden name=service value={key}>\
             <button>تعطيل</button></form>"
        )
    } else {
        format!(
            "<form method=get action=\"onyx://services\">\
             <input type=hidden name=action value=enable>\
             <input type=hidden name=service value={key}>\
             <input type=hidden name=confirm value=1>\
             <button>تفعيل بقراري</button></form>"
        )
    };
    let consent = if single_control {
        String::new()
    } else if decision.consent {
        format!(
            "<form method=get action=\"onyx://services\">\
             <input type=hidden name=action value=revoke-consent>\
             <input type=hidden name=service value={key}>\
             <button>سحب الموافقة</button></form>"
        )
    } else {
        format!(
            "<form method=get action=\"onyx://services\">\
             <input type=hidden name=action value=consent>\
             <input type=hidden name=service value={key}>\
             <input type=hidden name=confirm value=1>\
             <button>أوافق صراحة على الإرسال لخدمتي المضبوطة</button></form>"
        )
    };
    format!("{toggle}{consent}")
}

/// نموذج ضبط وجهة خدمة (TEAM10): أصل فقط
/// (`https://…` أو `http://localhost:…`) بلا مسار
/// ولا اعتماد ولا استعلام، ويُحفظ بعد تحقق
/// `Endpoint::parse` نفسه (وجهة Brave مرفوضة).
/// ضبط الوجهة لا يفعّل الخدمة ولا يمنح موافقة.
fn endpoint_form(dir: &Path, id: onyx_rust_services::ServiceId, private: bool) -> String {
    if private {
        return "<p class=muted>ضبط الوجهة من نافذة عادية لا خاصة.</p>".into();
    }
    let key = id.key();
    let current = display_endpoint(dir, id).unwrap_or_default();
    let rejected = if has_rejected_endpoint(dir, id) {
        "<p class=warn>قيمة وجهة محفوظة مرفوضة الشكل/الوجهة؛ لا تُستعمل ولا تُعرض. اضبط وجهة صالحة أو امسحها.</p>"
    } else {
        ""
    };
    let clear = if crate::integration::service_endpoint_for_dir(dir, id).is_some() {
        format!(
            "<form method=get action=\"onyx://services\">\
             <input type=hidden name=action value=clear-endpoint>\
             <input type=hidden name=service value={key}>\
             <input type=hidden name=confirm value=1>\
             <button>مسح الوجهة المضبوطة</button></form>"
        )
    } else {
        String::new()
    };
    format!(
        "{rejected}<form method=get action=\"onyx://services\">\
         <input type=hidden name=action value=set-endpoint>\
         <input type=hidden name=service value={key}>\
         <input type=hidden name=confirm value=1>\
         <label>وجهة خدمتنا (أصل فقط) <input name=endpoint dir=ltr value=\"{}\" \
         placeholder=\"https://… أو http://127.0.0.1:8443\"></label> \
         <button>حفظ الوجهة بقراري</button></form>{clear}\
         <p class=muted>حفظ الوجهة وحده لا يفعّل الخدمة ولا يمنح موافقة إرسال؛ \
         التفعيل والموافقة قراران منفصلان أعلاه. لا وجهة Brave ولا مفتاح هنا.</p>",
        esc(&current)
    )
}

/// بطاقة نموذج خدمة واحدة كما يرسمها `PageModel`
/// حرفيًا (TEAM10): بوابة وجاهزية خادم/محلي ووضع
/// محلي وعائق وفعل أساسي مفعّل فقط حين
/// `primary_enabled`، ورابط صفحة تفصيل الخدمة
/// الحية دائمًا. تستعملها قائمة الخدمات وصفحة
/// التفصيل وصفحات الخدمات المخصصة القائمة.
fn service_model_card(
    dir: &Path,
    model: &onyx_rust_services::shell_bridge::PageModel,
    private: bool,
    detail: bool,
) -> String {
    let decision = service_decision(dir, model.service);
    let key = model.service.key();
    let primary = match (model.primary_target, model.primary_enabled) {
        (Some(target), true) => format!(
            "<a href=\"{target}\"><button type=button>{}</button></a>",
            esc(model.primary_action)
        ),
        _ => {
            let reason = model.blocker_ar.unwrap_or(model.gate_label_ar);
            format!(
                "<button type=button disabled title=\"{}\">{}</button> \
                 <span class=muted>السبب: {}</span>",
                esc(reason),
                esc(model.primary_action),
                esc(reason)
            )
        }
    };
    let local_mode = model
        .local_mode_ar
        .map(|m| format!("<p>الوضع المحلي: {}</p>", esc(m)))
        .unwrap_or_default();
    let blocker = model
        .blocker_ar
        .map(|b| format!("<p class=warn>العائق الحالي: {}</p>", esc(b)))
        .unwrap_or_default();
    let endpoint_line = match display_endpoint(dir, model.service) {
        Some(ep) => format!("<p>الوجهة المضبوطة: <code>{}</code></p>", esc(&ep)),
        None if has_rejected_endpoint(dir, model.service) => {
            "<p class=warn>الوجهة المحفوظة مرفوضة ولا تُستعمل.</p>".into()
        }
        None => "<p class=muted>لا وجهة مضبوطة بعد.</p>".into(),
    };
    let detail_link = if detail {
        "<p><a href=\"onyx://services\">كل خدمات ONYX</a></p>".to_string()
    } else {
        format!("<p><a href=\"onyx://services?service={key}\">صفحة الخدمة وضبط وجهتها</a></p>")
    };
    let endpoint_section = if detail {
        endpoint_form(dir, model.service, private)
    } else {
        String::new()
    };
    format!(
        "<div class=card><h2>{}</h2><p>{}</p>\
         <p class=muted>موضع الظهور: {} · قرارك: التفعيل {}، الموافقة {}</p>\
         <p>البوابة: <span class='gate {}'>{}</span> <code>{}</code> <span class=chip>{key}</span></p>\
         <p>جاهزية الخادم: {} · الجاهزية المحلية: {}</p>\
         {local_mode}{blocker}{endpoint_line}\
         <p>{primary}</p>{}{endpoint_section}{detail_link}</div>",
        esc(model.title),
        esc(model.subtitle),
        surface_ar(model.surface),
        if decision.enabled {
            "مفعّل"
        } else {
            "مطفأ"
        },
        if decision.consent {
            "ممنوحة"
        } else {
            "غير ممنوحة"
        },
        if model.server_ready || model.local_ready {
            "gate-ready"
        } else {
            "gate-blocked"
        },
        esc(model.gate_label_ar),
        crate::integration::gate_label(model.gate),
        if model.server_ready {
            "يجوز محاولة فعل خادمي عبر وجهتك المضبوطة"
        } else {
            "غير جاهز — لا خدمة منشورة ولا محاولة إرسال"
        },
        if model.local_ready {
            "وضع محلي يعمل الآن"
        } else {
            "الوضع المحلي غير جاهز بعد"
        },
        decision_forms(dir, model.service, private),
    )
}

/// بطاقة نموذج الخدمة لصفحتها المخصصة القائمة
/// (مزامنة/ترجمة/مساعد/أخبار/بحث/Tor/مكافآت):
/// مستدعٍ حي لـ`PageModel` في كل صفحة، فلا تعرض
/// الصفحة حالة تخالف بوابة الخدمات.
fn dedicated_service_card(dir: &Path, id: onyx_rust_services::ServiceId, private: bool) -> String {
    match page_model_for(dir, id) {
        Some(model) => service_model_card(dir, &model, private, false),
        None => String::new(),
    }
}

/// نموذج مساعد محملًا بإعدادات البروفايل واتفاق أول
/// استعمال المحفوظين (TEAM12)؛ الاتفاق قرار منفصل
/// عن الإعدادات والتفعيل والموافقة والوجهة.
fn leo_from_dir(dir: &Path) -> onyx_rust_services::leo::Assistant {
    let mut assistant = onyx_rust_services::leo::Assistant::new();
    assistant.apply_config(&|key| config_get(dir, key));
    assistant.agreement_accepted = config_get(dir, "service_assistant_agreement") == "1";
    assistant
}

/// نموذج Ads محملًا بإعدادات البروفايل المحفوظة
/// (TEAM12-LEO-ADS): غياب/فساد = افتراضي تسجيل
/// الأصل. الانضمام ليس إعداد Ads فلا يُقرأ هنا.
fn ads_from_dir(dir: &Path) -> onyx_rust_services::ads::AdsService {
    let mut ads = onyx_rust_services::ads::AdsService::new();
    ads.apply_config(&|key| config_get(dir, key));
    ads
}

/// بطاقة إعدادات Ads الحية بهويتنا (TEAM12-LEO-ADS):
/// حقول تسجيل الأصل الخمسة وسقف الساعة ورمز
/// التقسيم بقيمها وافتراضياتها وأسماء prefs، وزر
/// قلب صريح بتأكيد، والخاصة عرض فقط. لا endpoint
/// ولا هوية Brave في البطاقة؛ ضبط إعداد لا ينضم
/// للمكافآت ولا يفعّل خدمة ولا يمنح موافقة ولا
/// يجلب كتالوجًا — تلك قرارات منفصلة أعلاه.
fn ads_settings_card(dir: &Path, private: bool) -> String {
    use onyx_rust_services::ads::AdsService;
    let ads = ads_from_dir(dir);
    let mut rows = String::new();
    for (key, pref, default, label) in AdsService::SETTINGS {
        let current = ads.get_setting(key).unwrap_or(*default);
        let control = if private {
            "<span class=muted>الضبط من نافذة عادية لا خاصة</span>".to_string()
        } else {
            format!(
                "<form method=get action=\"onyx://services\">\
                 <input type=hidden name=action value=set-ads-setting>\
                 <input type=hidden name=service value=ads>\
                 <input type=hidden name=setting value=\"{key}\">\
                 <input type=hidden name=value value={}>\
                 <input type=hidden name=confirm value=1>\
                 <button>{}</button></form>",
                u8::from(!current),
                if current { "إطفاء" } else { "تشغيل" }
            )
        };
        rows += &format!(
            "<tr><td>{}<br><code>{pref}</code></td>\
             <td>{} (افتراضي الأصل: {})</td><td>{control}</td></tr>",
            esc(label),
            if current { "مفعّل" } else { "مطفأ" },
            if *default { "مفعّل" } else { "مطفأ" },
        );
    }
    let (cap_key, cap_pref, cap_default) = AdsService::MAX_PER_HOUR_SETTING;
    let cap_control = if private {
        "<span class=muted>الضبط من نافذة عادية لا خاصة</span>".to_string()
    } else {
        format!(
            "<form method=get action=\"onyx://services\">\
             <input type=hidden name=action value=set-ads-setting>\
             <input type=hidden name=service value=ads>\
             <input type=hidden name=setting value=\"{cap_key}\">\
             <label>القيمة <input name=value dir=ltr size=4 value=\"{}\"></label> \
             <input type=hidden name=confirm value=1>\
             <button>حفظ السقف</button></form>",
            ads.max_notification_ads_per_hour
        )
    };
    rows += &format!(
        "<tr><td>الحد الأقصى لإعلانات الإشعارات في الساعة<br><code>{cap_pref}</code></td>\
         <td>{} (افتراضي الأصل: {cap_default} = الفعّال {})</td><td>{cap_control}</td></tr>",
        ads.max_notification_ads_per_hour,
        ads.effective_hourly_cap(),
    );
    let (code_key, code_pref, code_default) = AdsService::SUBDIVISION_CODE_SETTING;
    let code_control = if private {
        "<span class=muted>الضبط من نافذة عادية لا خاصة</span>".to_string()
    } else {
        format!(
            "<form method=get action=\"onyx://services\">\
             <input type=hidden name=action value=set-ads-setting>\
             <input type=hidden name=service value=ads>\
             <input type=hidden name=setting value=\"{code_key}\">\
             <label>الرمز <input name=value dir=ltr size=8 value=\"{}\"></label> \
             <input type=hidden name=confirm value=1>\
             <button>حفظ الرمز</button></form>",
            esc(&ads.subdivision_code)
        )
    };
    rows += &format!(
        "<tr><td>رمز التقسيم الفرعي المختار<br><code>{code_pref}</code></td>\
         <td>{} (افتراضي الأصل: {code_default})</td><td>{code_control}</td></tr>",
        esc(&ads.subdivision_code),
    );
    format!(
        "<div class=card><h2>إعدادات إعلانات ONYX كما تسجيل الأصل</h2>\
         <p class=muted>نظير ONYX بهويتنا: سلوك/إعدادات الأصل بلا أي \
         endpoint أو هوية Brave. إعلانات الإشعارات {} (تحتاج انضمام \
         المكافآت وإعداد الإشعارات معًا)؛ المموّلة {} وحدها بلا شرط \
         انضمام كما الأصل؛ سقف الساعة الفعّال {}. بلا كتالوج معلنين \
         مهيأ عندنا لا إعلان يظهر ولا تجريبي متنكر. ضبط أي إعداد وحده \
         لا ينضم ولا يفعّل ولا يوافق ولا يجلب كتالوجًا.</p>\
         <table>{rows}</table></div>",
        if ads.notification_ads_enabled() {
            "مفعّلة بقراريك"
        } else {
            "محجوبة"
        },
        if ads.sponsored_ads_enabled() {
            "مفعّلة"
        } else {
            "مطفأة"
        },
        ads.effective_hourly_cap(),
    )
}

/// فعل ضبط إعداد Ads واحد (TEAM12-LEO-ADS): تأكيد
/// صريح، خاصة محظورة، مفتاح من جدول النموذج وحده
/// (منطقي/سقف/رمز)، وكل رفض بلا أي كتابة. النجاح
/// يكتب مفتاح الإعداد وحده؛ الانضمام والتفعيل
/// والموافقة والوجهة لا تُمس.
fn ads_setting_action(
    dir: &Path,
    p: &std::collections::HashMap<String, String>,
    private: bool,
) -> String {
    use onyx_rust_services::ads::AdsService;
    if private {
        set_notice(dir, "إعدادات الإعلانات تُضبط من نافذة عادية لا خاصة.");
        return "ADS_SETTING_PRIVATE_BLOCKED".into();
    }
    if p.get("confirm").map(String::as_str) != Some("1") {
        set_notice(dir, "ضبط الإعداد يحتاج تأكيدك الصريح من زر الصفحة.");
        return "ADS_SETTING_NEEDS_CONFIRM".into();
    }
    let key = p.get("setting").map(String::as_str).unwrap_or("");
    let raw = p.get("value").map(String::as_str).unwrap_or("");
    let mut ads = ads_from_dir(dir);
    let accepted = if key == AdsService::MAX_PER_HOUR_SETTING.0 {
        raw.parse::<i64>()
            .map(|v| ads.set_max_per_hour(v))
            .unwrap_or(false)
    } else if key == AdsService::SUBDIVISION_CODE_SETTING.0 {
        ads.set_subdivision_code(raw)
    } else {
        match raw {
            "1" => ads.set_setting(key, true),
            "0" => ads.set_setting(key, false),
            _ => false,
        }
    };
    if !accepted {
        set_notice(
            dir,
            "إعداد إعلانات غير معروف أو قيمة غير صالحة؛ لم يتغير شيء.",
        );
        return "ADS_SETTING_REJECTED".into();
    }
    config_set(dir, key, raw);
    let decision = service_decision(dir, onyx_rust_services::ServiceId::Ads);
    set_notice(
        dir,
        format!(
            "حُفظ إعداد الإعلانات. التفعيل {} والموافقة {} كما هما؛ الإعداد وحده لا ينضم ولا يفعّل ولا يوافق ولا يضبط وجهة.",
            if decision.enabled { "مفعّل" } else { "مطفأ" },
            if decision.consent {
                "ممنوحة"
            } else {
                "غير ممنوحة"
            },
        ),
    );
    format!(
        "ADS_SETTING key={key} value={raw} enabled={} consent={}",
        u8::from(decision.enabled),
        u8::from(decision.consent),
    )
}

/// بطاقة إعدادات المساعد الحية (TEAM12): حقول TEAM11
/// الأحد عشر بقيمها وافتراضيات تسجيل الأصل وأسماء
/// prefs، وزر قلب صريح بتأكيد، والخاصة عرض فقط.
/// إن عطّلت الميزة أصلًا فالإعدادات غير مسجلة في
/// الأصل (`IsAIChatEnabled`) فتُعرض ولا تُضبط.
fn leo_settings_card(dir: &Path, private: bool) -> String {
    use onyx_rust_services::leo::{Assistant, EntryPoint};
    let assistant = leo_from_dir(dir);
    let feature_on = assistant_feature_enabled_by_default();
    let mut rows = String::new();
    for (key, pref, default, label) in Assistant::SETTINGS {
        let current = assistant.get_setting(key).unwrap_or(*default);
        let control = if private {
            "<span class=muted>الضبط من نافذة عادية لا خاصة</span>".to_string()
        } else if !feature_on {
            "<span class=muted>ميزة المساعد معطّلة؛ الإعداد غير مسجل في الأصل</span>".to_string()
        } else {
            format!(
                "<form method=get action=\"onyx://leo\">\
                 <input type=hidden name=action value=set-setting>\
                 <input type=hidden name=setting value=\"{key}\">\
                 <input type=hidden name=value value={}>\
                 <input type=hidden name=confirm value=1>\
                 <button>{}</button></form>",
                u8::from(!current),
                if current { "إطفاء" } else { "تشغيل" }
            )
        };
        rows += &format!(
            "<tr><td>{}<br><code>{pref}</code></td>\
             <td>{} (افتراضي الأصل: {})</td><td>{control}</td></tr>",
            esc(label),
            if current { "مفعّل" } else { "مطفأ" },
            if *default { "مفعّل" } else { "مطفأ" },
        );
    }
    format!(
        "<div class=card><h2>إعدادات المساعد كما تسجيل الأصل</h2>\
         <p class=muted>أولوية منخفضة: واجهة وإعدادات محفوظة بلا ادعاء \
         خدمة — لا خدمة مساعد ONYX ولا بوابة نماذج عندنا. ظهور المداخل بقرار الإعداد وحده: زر شريط \
         الأدوات {}، قائمة السياق {}، إكمال شريط العنوان {} — \
         الظهور قبل قبول اتفاق أول استعمال كما الأصل، والقبول \
         بوابة استعمال لا ظهور. إرسال محتوى الصفحة لتنظيم \
         التبويبات {} (opt-in مستقل + اتفاق + تنظيم مفعّل). \
         ضبط أي إعداد وحده لا يقبل اتفاقًا ولا يفعّل الخدمة ولا \
         يمنح موافقة إرسال ولا يضبط وجهة؛ تلك قرارات منفصلة، \
         ولا وجهة Brave أبدًا. إطفاء تخزين السجل يخفي السجل \
         القائم ويمنع كتابة جديد ولا يحذف القديم؛ الحذف بزر \
         مسح المحادثة الصريح وحده.</p><table>{rows}</table></div>",
        if assistant.entry_visible(EntryPoint::ToolbarButton) {
            "ظاهر"
        } else {
            "مخفي"
        },
        if assistant.entry_visible(EntryPoint::ContextMenu) {
            "ظاهرة"
        } else {
            "مخفية"
        },
        if assistant.entry_visible(EntryPoint::Omnibox) {
            "ظاهر"
        } else {
            "مخفي"
        },
        if assistant.tab_org_may_send_page_content() {
            "مسموح بقراراتك"
        } else {
            "محجوب"
        },
    )
}

/// إعدادات Sync المحفوظة (TEAM12): أنواع مختارة
/// و«مزامنة كل شيء»، غيابها مطفأ كما تسجيل الأصل.
fn sync_settings_from_dir(dir: &Path) -> onyx_rust_services::sync::SyncSettings {
    use onyx_rust_services::sync::{DataType, SyncSettings};
    SyncSettings {
        enabled: service_decision(dir, onyx_rust_services::ServiceId::Sync).enabled,
        sync_everything: config_get(dir, "sync_everything") == "1",
        selected: DataType::ALL
            .iter()
            .copied()
            .filter(|t| config_get(dir, &format!("sync_type_{}", t.key())) == "1")
            .collect(),
    }
}

/// بطاقة إعدادات Sync الحية (TEAM12) كما صفحة ضبط
/// الأصل: أجهزة/بدء/انضمام/أنواع/Reset/حذف حساب،
/// بهويتنا وبمقابلنا. مطفأة افتراضيًا ولا تبدأ إلا
/// بقرارك، والأنواع التسعة كما الأصل + نوعا ONYX،
/// ولا خادم منشور عندنا ولا وجهة Brave: ضبط وجهة
/// مقابلنا في بطاقة الخدمة أعلاه شرط أي إرسال.
fn sync_settings_card(dir: &Path, private: bool) -> String {
    use onyx_rust_services::sync::DataType;
    let settings = sync_settings_from_dir(dir);
    let mut rows = String::new();
    for t in DataType::ALL {
        let on = settings.selected.contains(&t);
        let control = if private {
            "<span class=muted>الضبط من نافذة عادية لا خاصة</span>".to_string()
        } else {
            format!(
                "<form method=get action=\"onyx://services\">\
                 <input type=hidden name=action value=set-sync-type>\
                 <input type=hidden name=service value=sync>\
                 <input type=hidden name=type value={}>\
                 <input type=hidden name=value value={}>\
                 <input type=hidden name=confirm value=1>\
                 <button>{}</button></form>",
                t.key(),
                u8::from(!on),
                if on { "إطفاء" } else { "تشغيل" }
            )
        };
        rows += &format!(
            "<tr><td>{} <code>{}</code></td><td>{} (افتراضي الأصل: مطفأ)</td><td>{control}</td></tr>",
            t.label_ar(),
            t.key(),
            if on { "مختار" } else { "غير مختار" }
        );
    }
    let everything_control = if private {
        String::new()
    } else {
        format!(
            "<form method=get action=\"onyx://services\">\
             <input type=hidden name=action value=set-sync-everything>\
             <input type=hidden name=service value=sync>\
             <input type=hidden name=value value={}>\
             <input type=hidden name=confirm value=1>\
             <button>{} مزامنة كل شيء</button></form>",
            u8::from(!settings.sync_everything),
            if settings.sync_everything {
                "إطفاء"
            } else {
                "تشغيل"
            }
        )
    };
    let delete_local = if private {
        String::new()
    } else {
        "<form method=get action=\"onyx://sync\">\
         <input type=hidden name=action value=delete-local>\
         <input type=hidden name=confirm value=1>\
         <button>Reset: مغادرة السلسلة وحذف إعدادات Sync المحلية</button></form>"
            .to_string()
    };
    format!(
        "<div class=card><h2>إعدادات المزامنة كما الأصل</h2>\
         <p>المزامنة {}؛ «مزامنة كل شيء» {}. لا تبدأ إلا ببدء سلسلة أو انضمام \
         بقرارك الصريح من بطاقة الخدمة، وبذرة السلسلة ومفاتيحها عندك لا عند \
         خادم، والكيانات مشفرة طرف-لطرف يراها الخادم صندوقًا أعمى. \
         لا خادم مزامنة منشور عندنا بعد ولا وجهة Brave أبدًا؛ بلا وجهة \
         مقابلنا مضبوطة لا إرسال ولو فعّلت واخترت الأنواع. \
         حذف الحساب نهائيًا فعل خادمي يحتاج سلسلة قائمة عند مقابلنا؛ \
         Reset أدناه يغادر محليًا ويمسح الإعدادات فقط ولا يدّعي حذفًا خادميًا. \
         تصدير/استيراد الحزمة المشفرة بكلمة سرك في <a href=\"onyx://sync\">صفحة المزامنة</a>.</p>\
         {everything_control}<table>{rows}</table>{delete_local}</div>",
        if settings.enabled {
            "مفعّلة بقرارك"
        } else {
            "مطفأة (افتراضي الأصل)"
        },
        if settings.sync_everything {
            "مفعّلة"
        } else {
            "مطفأة"
        },
    )
}

/// بطاقة جمع بيانات P3A الحية (TEAM12) كما صفحة
/// جمع بيانات الأصل: مفتاح P3A ومفتاح نبض إحصاء
/// الاستعمال، افتراضيهما مفعّل كما Brave Browser،
/// وإقرار الإشعار، والأسئلة المعلنة، وحذف/تصدير
/// المحلي. لا مجمّع منشور عندنا ولا وجهة Brave:
/// التفعيل الافتراضي لا يرسل شيئًا بلا وجهة مقابلنا.
fn p3a_settings_card(dir: &Path, private: bool) -> String {
    let decision = service_decision(dir, onyx_rust_services::ServiceId::P3a);
    let stats_ping = config_get(dir, "service_p3a_stats_ping") != "0";
    // إقرار الإشعار بافتراضي الأصل `first_run`: غياب
    // القيمة في بروفايل جديد = مقرّ به عبر الترحيب،
    // و"0" الصريحة وحدها غير مقرّ به (قدامى/بعد حذف).
    let notice_ack = config_get(dir, "service_p3a_notice_ack") != "0";
    let mut questions = String::new();
    for q in onyx_rust_services::p3a::QUESTIONS {
        questions += &format!(
            "<tr><td>{}</td><td><code>{}</code></td><td>{:?}</td></tr>",
            esc(q.description),
            q.name,
            q.buckets
        );
    }
    let controls = if private {
        "<p class=muted>الضبط من نافذة عادية لا خاصة.</p>".to_string()
    } else {
        format!(
            "<form method=get action=\"onyx://services\">\
             <input type=hidden name=action value=set-stats-ping>\
             <input type=hidden name=service value=p3a>\
             <input type=hidden name=value value={}>\
             <input type=hidden name=confirm value=1>\
             <button>{} نبض إحصاء الاستعمال</button></form>\
             <form method=get action=\"onyx://services\">\
             <input type=hidden name=action value=ack-p3a-notice>\
             <input type=hidden name=service value=p3a>\
             <input type=hidden name=confirm value=1>\
             <button>أقرّ بإشعار الإحصاء المجهول</button></form>\
             <form method=get action=\"onyx://services\">\
             <input type=hidden name=action value=delete-p3a-local>\
             <input type=hidden name=service value=p3a>\
             <input type=hidden name=confirm value=1>\
             <button>حذف بيانات P3A المحلية وإطفاؤه</button></form>",
            u8::from(!stats_ping),
            if stats_ping {
                "إطفاء"
            } else {
                "تشغيل"
            }
        )
    };
    format!(
        "<div class=card><h2>جمع البيانات كما الأصل</h2>\
         <p>الإحصاء المجهول (P3A) {} — افتراضي Brave Browser مفعّل، \
         ومفتاحه في بطاقة الخدمة أعلاه هو التحكم الوحيد بلا موافقة ثانية. \
         نبض إحصاء الاستعمال {} (افتراضي الأصل: مفعّل). إشعار P3A {}.</p>\
         <p class=warn>قيد خادم معلن: لا مجمّع منشور عندنا ولا وجهة أو مفتاح \
         Brave، فلا جمع يُرسل لأي جهة حتى تُضبط وجهة مقابلنا صراحة؛ \
         قبلها البوابة غير مهيأة. الأسئلة المعلنة بنصها ودلائها:</p>\
         <table>{questions}</table>{controls}\
         <p class=muted>تصدير المحلي: هذه البطاقة هي عرض إعداداتك وأسئلتك؛ \
         سجل الإرسال في نموذج الخدمة المحلي ولا يُحفظ في البروفايل بعد \
         (عيب صريح)، وحذفه مع العدّادات بزر الحذف في نموذج الخدمة.</p></div>",
        if decision.enabled {
            "مفعّل"
        } else {
            "مطفأ بقرارك"
        },
        if stats_ping {
            "مفعّل"
        } else {
            "مطفأ بقرارك"
        },
        if notice_ack {
            "مقرّ به"
        } else {
            "غير مقرّ به بعد"
        },
    )
}

/// فعل قلب إعداد مساعد واحد (TEAM12): تأكيد
/// صريح، خاصة محظورة، مفتاح من جدول النموذج وحده،
/// قيمة `"0"`/`"1"` فقط، وغير المسجل على المنصة/
/// الميزة المعطّلة مرفوض — وكل رفض بلا أي كتابة.
/// النجاح يكتب مفتاح الإعداد وحده؛ التفعيل والموافقة
/// والوجهة والاتفاق لا تُمس وتُعلن كما هي في السجل.
fn bool_setting_action(
    page: &str,
    dir: &Path,
    p: &std::collections::HashMap<String, String>,
    private: bool,
) -> String {
    use onyx_rust_services::ServiceId;
    let _ = page;
    let (id, tag) = (ServiceId::Leo, "LEO");
    if private {
        set_notice(dir, "إعدادات الخدمة تُضبط من نافذة عادية لا خاصة.");
        return format!("{tag}_SETTING_PRIVATE_BLOCKED");
    }
    if p.get("confirm").map(String::as_str) != Some("1") {
        set_notice(dir, "ضبط الإعداد يحتاج تأكيدك الصريح من زر الصفحة.");
        return format!("{tag}_SETTING_NEEDS_CONFIRM");
    }
    let key = p.get("setting").map(String::as_str).unwrap_or("");
    let value = match p.get("value").map(String::as_str) {
        Some("1") => true,
        Some("0") => false,
        _ => {
            set_notice(dir, "قيمة إعداد غير صالحة؛ لم يتغير شيء.");
            return format!("{tag}_SETTING_REJECTED");
        }
    };
    let accepted =
        assistant_feature_enabled_by_default() && leo_from_dir(dir).set_setting(key, value);
    if !accepted {
        set_notice(
            dir,
            "إعداد غير معروف أو غير مسجل على هذه المنصة/الميزة؛ لم يتغير شيء.",
        );
        return format!("{tag}_SETTING_REJECTED");
    }
    config_set(dir, key, if value { "1" } else { "0" });
    let decision = service_decision(dir, id);
    let gate = page_model_for(dir, id)
        .map(|m| crate::integration::gate_label(m.gate))
        .unwrap_or("NeedsOwnService");
    set_notice(
        dir,
        format!(
            "حُفظ الإعداد. التفعيل {} والموافقة {} كما هما؛ الإعداد وحده لا يفعّل ولا يوافق ولا يضبط وجهة.",
            if decision.enabled { "مفعّل" } else { "مطفأ" },
            if decision.consent {
                "ممنوحة"
            } else {
                "غير ممنوحة"
            },
        ),
    );
    format!(
        "{tag}_SETTING key={key} value={} enabled={} consent={} gate={gate}",
        u8::from(value),
        u8::from(decision.enabled),
        u8::from(decision.consent),
    )
}

/// بوابة إرسال المساعد (TEAM12، فشل مغلق): اتفاق
/// أول استعمال + تفعيل صريح + موافقة صريحة + وجهة
/// نموذج صالحة غير Brave + اسم نموذج — كلها قرارات
/// منفصلة، ونقص أيٍّ منها يمنع الإرسال والجلب معًا.
/// يعيد سطر الرفض أو `None` إن جاز الإرسال.
fn leo_send_blocker(dir: &Path) -> Option<&'static str> {
    if !assistant_feature_enabled_by_default() {
        return Some("LEO_SEND_DISABLED");
    }
    if config_get(dir, "service_assistant_agreement") != "1" {
        return Some("LEO_SEND_AGREEMENT_REQUIRED");
    }
    let decision = service_decision(dir, onyx_rust_services::ServiceId::Leo);
    if !decision.enabled {
        return Some("LEO_SEND_NOT_ENABLED");
    }
    if !decision.consent {
        return Some("LEO_SEND_NEEDS_CONSENT");
    }
    let endpoint = config_get(dir, "leo_endpoint");
    if !validate_service_endpoint(&endpoint) || config_get(dir, "leo_model").is_empty() {
        return Some("LEO_SEND_NO_ENDPOINT");
    }
    None
}

/// فعل قرار خدمة من صفحة الخدمات (TF-10): تفعيل/
/// تعطيل/موافقة صريحة/سحب موافقة، كلٌّ وحده. التفعيل
/// والموافقة يشترطان `confirm=1` من زر الصفحة الصريح،
/// والخاصة لا تكتب قرارات بروفايل، ومفتاح خدمة غريب
/// يُرفض. يعيد سطر حالة ببوابة الخدمة بعد القرار.
fn services_decision_action(
    dir: &Path,
    p: &std::collections::HashMap<String, String>,
    private: bool,
    action: &str,
) -> String {
    use onyx_rust_services::shell_bridge::{decision_config_key, service_from_key};
    if private {
        set_notice(dir, "قرارات الخدمات تُضبط من نافذة عادية لا خاصة.");
        return "SERVICES_PRIVATE_BLOCKED".into();
    }
    let Some(id) = p.get("service").and_then(|k| service_from_key(k)) else {
        set_notice(dir, "خدمة غير معروفة؛ لم يتغير شيء.");
        return "SERVICES_UNKNOWN_SERVICE".into();
    };
    if matches!(action, "enable" | "consent") && p.get("confirm").map(String::as_str) != Some("1") {
        set_notice(dir, "التفعيل والموافقة يحتاجان تأكيدك الصريح من زر الصفحة.");
        return "SERVICES_NEEDS_CONFIRM".into();
    }
    match action {
        "enable" => config_set(dir, &decision_config_key(id, false), "1"),
        "disable" => config_set(dir, &decision_config_key(id, false), "0"),
        "consent" => config_set(dir, &decision_config_key(id, true), "1"),
        "revoke-consent" => config_set(dir, &decision_config_key(id, true), "0"),
        _ => return "SERVICES_UNKNOWN_ACTION".into(),
    }
    let decision = service_decision(dir, id);
    let gate = page_model_for(dir, id)
        .map(|m| crate::integration::gate_label(m.gate))
        .unwrap_or("NeedsOwnService");
    set_notice(
        dir,
        format!(
            "حُفظ قرارك: التفعيل {}، الموافقة {}. البوابة الآن {gate}.",
            if decision.enabled {
                "مفعّل"
            } else {
                "مطفأ"
            },
            if decision.consent {
                "ممنوحة"
            } else {
                "غير ممنوحة"
            },
        ),
    );
    format!(
        "SERVICES_DECISION service={} enabled={} consent={} gate={gate}",
        id.key(),
        u8::from(decision.enabled),
        u8::from(decision.consent),
    )
}

/// أفعال تهيئة خدمة من صفحتها الحية (TEAM10):
/// ضبط/مسح وجهة أي خدمة من الخمس عشرة، واشتراك
/// أخبار محلي واتفاق مساعد صريحان يحسمان عائق
/// `PageModel` المحلي. كلها بتأكيد صريح، والخاصة
/// محظورة، ووجهة Brave/فاسدة/بمسار/باعتماد تُرفض
/// بلا كتابة فوق القيمة القائمة وبلا طباعة القيمة
/// في السجل. ضبط الوجهة لا يمس التفعيل/الموافقة.
fn services_config_action(
    dir: &Path,
    p: &std::collections::HashMap<String, String>,
    private: bool,
    action: &str,
) -> String {
    use onyx_rust_services::shell_bridge::{endpoint_config_key, service_from_key};
    use onyx_rust_services::ServiceId;
    if private {
        set_notice(dir, "تهيئة الخدمات تُضبط من نافذة عادية لا خاصة.");
        return "SERVICES_PRIVATE_BLOCKED".into();
    }
    let Some(id) = p.get("service").and_then(|k| service_from_key(k)) else {
        set_notice(dir, "خدمة غير معروفة؛ لم يتغير شيء.");
        return "SERVICES_UNKNOWN_SERVICE".into();
    };
    if p.get("confirm").map(String::as_str) != Some("1") {
        set_notice(dir, "تهيئة الخدمة تحتاج تأكيدك الصريح من زر الصفحة.");
        return "SERVICES_NEEDS_CONFIRM".into();
    }
    match action {
        "set-endpoint" => {
            let raw = p.get("endpoint").map(|v| v.trim()).unwrap_or("");
            let Ok(endpoint) = onyx_rust_services::Endpoint::parse(raw) else {
                set_notice(
                    dir,
                    "وجهة مرفوضة: أصل https فقط (أو http لمحلي على جهازك) بلا مسار ولا اعتماد ولا استعلام، ولا وجهة Brave. لم يتغير شيء.",
                );
                return format!("SERVICES_ENDPOINT_REJECTED service={}", id.key());
            };
            config_set(dir, &endpoint_config_key(id), endpoint.origin());
        }
        "clear-endpoint" => {
            config_set(dir, &endpoint_config_key(id), "");
            // وجهة الجلب القديمة للترجمة/المساعد هي
            // السقوط نفسه؛ مسح الوجهة يمسحها حتى لا
            // تعود البوابة مهيأة من خلف المسح.
            match id {
                ServiceId::Translate => config_set(dir, "translate_endpoint", ""),
                ServiceId::Leo => config_set(dir, "leo_endpoint", ""),
                _ => {}
            }
        }
        "local-opt-in" if id == ServiceId::News => {
            config_set(dir, "service_news_local_opt_in", "1");
        }
        "local-opt-out" if id == ServiceId::News => {
            config_set(dir, "service_news_local_opt_in", "0");
        }
        "accept-agreement" if id == ServiceId::Leo => {
            config_set(dir, "service_assistant_agreement", "1");
        }
        "revoke-agreement" if id == ServiceId::Leo => {
            config_set(dir, "service_assistant_agreement", "0");
        }
        // TEAM12 Sync/P3A كما الأصل: أنواع و«كل شيء»
        // ونبض استعمال وإقرار إشعار وحذف محلي، كلها
        // بتأكيد وخاصة محظورة وقيم "0"/"1" وحدها.
        "set-sync-type" if id == ServiceId::Sync => {
            let Some(t) = p
                .get("type")
                .and_then(|k| onyx_rust_services::sync::DataType::from_key(k))
            else {
                set_notice(dir, "نوع مزامنة غير معروف؛ لم يتغير شيء.");
                return "SERVICES_UNKNOWN_ACTION".into();
            };
            match p.get("value").map(String::as_str) {
                Some(v @ ("0" | "1")) => config_set(dir, &format!("sync_type_{}", t.key()), v),
                _ => {
                    set_notice(dir, "قيمة إعداد غير صالحة؛ لم يتغير شيء.");
                    return "SERVICES_UNKNOWN_ACTION".into();
                }
            }
        }
        "set-sync-everything" if id == ServiceId::Sync => {
            match p.get("value").map(String::as_str) {
                Some(v @ ("0" | "1")) => config_set(dir, "sync_everything", v),
                _ => {
                    set_notice(dir, "قيمة إعداد غير صالحة؛ لم يتغير شيء.");
                    return "SERVICES_UNKNOWN_ACTION".into();
                }
            }
        }
        "set-stats-ping" if id == ServiceId::P3a => match p.get("value").map(String::as_str) {
            Some(v @ ("0" | "1")) => config_set(dir, "service_p3a_stats_ping", v),
            _ => {
                set_notice(dir, "قيمة إعداد غير صالحة؛ لم يتغير شيء.");
                return "SERVICES_UNKNOWN_ACTION".into();
            }
        },
        "ack-p3a-notice" if id == ServiceId::P3a => {
            config_set(dir, "service_p3a_notice_ack", "1");
        }
        "delete-p3a-local" if id == ServiceId::P3a => {
            // حذف محلي + إطفاء صريح: بلا "0" يعود
            // افتراضي الأصل مفعّلًا، فالحذف وحده لا
            // يكفي لإيقاف الجمع كما ينتظر المستخدم.
            config_set(dir, "service_p3a_enabled", "0");
            config_set(dir, "service_p3a_stats_ping", "0");
            // "0" صريحة لا غياب: الغياب افتراضي
            // first_run المقرّ به، فلا يعود الإقرار
            // صامتًا بعد الحذف.
            config_set(dir, "service_p3a_notice_ack", "0");
        }
        _ => return "SERVICES_UNKNOWN_ACTION".into(),
    }
    let model = page_model_for(dir, id);
    let gate = model
        .as_ref()
        .map(|m| crate::integration::gate_label(m.gate))
        .unwrap_or("NeedsOwnService");
    let decision = service_decision(dir, id);
    set_notice(
        dir,
        format!(
            "حُفظت التهيئة. البوابة الآن {gate}؛ التفعيل {} والموافقة {} كما هما — التهيئة وحدها لا تفعّل ولا توافق.",
            if decision.enabled { "مفعّل" } else { "مطفأ" },
            if decision.consent {
                "ممنوحة"
            } else {
                "غير ممنوحة"
            },
        ),
    );
    format!(
        "SERVICES_CONFIG service={} action={action} gate={gate} enabled={} consent={}",
        id.key(),
        u8::from(decision.enabled),
        u8::from(decision.consent),
    )
}

/// نطاق إعدادات الخدمة كما استعمال الأصل (SPEC
/// بند 32: الوظائف والإعدادات مثل Brave أولًا،
/// والواجهة بهويتنا قريبة لا نسخ حرفي): ما هو
/// قابل للضبط هنا فعلًا الآن، وما يبقى خلف بوابة
/// خدمتنا/المضيف صراحة بلا إعداد وهمي.
fn service_settings_note(id: onyx_rust_services::ServiceId) -> &'static str {
    use onyx_rust_services::ServiceId;
    match id {
        ServiceId::Sync => "إعدادات المزامنة: بدء/انضمام سلسلة، أنواع البيانات، أجهزة، Reset وحذف حساب — مطفأة افتراضيًا كما الأصل، والسلسلة والخادم الأعمى محليان الآن، والنشر قرار تشغيل.",
        ServiceId::Translate => "إعدادات الترجمة: اللغة الهدف، الترجمة التلقائية، لغات لا تُترجم — المسرد المحلي وضبط خدمتك يعملان الآن، والمحرك الكامل خلف وجهتنا.",
        ServiceId::Leo => "المساعد أولوية منخفضة: واجهة وإعدادات فقط بلا ادعاء خدمة — لا خدمة مساعد ONYX ولا بوابة نماذج عندنا ولا وعد بها؛ نموذجك الخاص والتلخيص المحلي المحدود فقط، وإعدادات الأصل المدروسة محفوظة.",
        ServiceId::News => "إعدادات الأخبار: المصادر والقنوات والتخصيص — خلاصة محلية وRSS مباشر باشتراكك الصريح الآن، وكتالوج قنواتنا قرار تشغيل.",
        ServiceId::Search => "إعدادات البحث: المحرك الافتراضي والاقتراحات — فهرس واقتراحات محلية الآن، ومحرك بحثنا الشبكي غير منشور.",
        ServiceId::Account => "إعدادات الحساب: تسجيل الدخول والبريد والدفع — حساب محلي مختبر، والتهيئة تحتاج إنتروبيا مضيف والبريد/الدفع قرار تشغيل.",
        ServiceId::Talk => "إعدادات المكالمات: الغرف والكاميرا والميكروفون — غرف وإشارات محلية، وSFU/TURN قرار تشغيل.",
        ServiceId::Updates => "إعدادات التحديثات: الفحص والتراجع والمكونات — بيان موقع وتثبيت ذري محليان، والاستضافة قرار تشغيل.",
        ServiceId::P3a => "إعدادات جمع البيانات: مفتاحا P3A ونبض الاستعمال مفعّلان افتراضيًا كما الأصل، والأسئلة معلنة — ولا إرسال بلا وجهة مقابلنا، فالمجمّع غير منشور.",
        ServiceId::WebDiscovery => "إعدادات اكتشاف الويب: المساهمة ومعاينتها الحرفية — معاينة محلية الآن، والغرض والمجمّع قرار عبد الله.",
        ServiceId::Psst => "إعدادات ضبط خصوصية المواقع: مراجعة الاقتراحات وقبولها — قواعد موقعة محليًا بموافقتك، ومفتاح المكونات عند المضيف.",
        ServiceId::EmailAliases => "إعدادات الأسماء المستعارة: إنشاء وحذف وتوجيه — توليد على نطاق مهيأ، والبريد الفعلي ونطاقه قرار تشغيل.",
        ServiceId::Tor => "إعدادات Tor: الجسور والأمان والهوية — خطة إطلاق محلية معزولة، وعميل Tor عند المضيف بعد.",
        ServiceId::Rewards => "إعدادات المكافآت: النقاط والمساهمة التلقائية — نقاط داخلية بلا قيمة معلنة، والتمويل قرار عبد الله.",
        ServiceId::Ads => "إعلانات ONYX بهويتنا: إعدادات/سلوك الأصل (إشعارات ومموّلة وسقف ساعة وتقسيم فرعي) بلا endpoint أو هوية Brave — استهداف محلي فقط، والمعلنون والتمويل قرار عبد الله.",
    }
}

/// صفحة خدمات ONYX الحية (TEAM10): قائمة الست
/// عشرة بنماذج `PageModel` حرفيًا، وصفحة تفصيل
/// لكل خدمة عبر `?service=<key>` داخل الصفحة
/// الداخلية نفسها التي يوجّهها المضيف أصلًا
/// (لا أسماء صفحات جديدة عند المضيف في هذه
/// الجولة) فيها ضبط وجهتها وقراراتها. لا خادم
/// منشور ولا وجهة Brave ولا موافقة مستنتجة من
/// وجهة (بندا 25/26).
fn services_page(dir: &Path, private: bool, query: &str) -> String {
    use onyx_rust_services::shell_bridge::service_from_key;
    use onyx_rust_services::ServiceId;
    let params = parse_query(query);
    if let Some(key) = params.get("service") {
        let Some(id) = service_from_key(key) else {
            return shell(
                dir,
                "خدمات ONYX",
                private,
                "<div class=card><p class=warn>خدمة غير معروفة؛ لم يتغير شيء.</p>\
                 <p><a href=\"onyx://services\">كل خدمات ONYX</a></p></div>",
            );
        };
        let Some(model) = page_model_for(dir, id) else {
            return shell(dir, "خدمات ONYX", private, "<p>خدمة غير معروفة.</p>");
        };
        let mut body = service_model_card(dir, &model, private, true);
        body += &format!(
            "<div class=card><h2>إعدادات الخدمة</h2><p>{}</p>             <p class=muted>الوظائف والإعدادات كما استعمال الأصل أولًا؛              الشكل بهوية ONYX RUST قريب وجميل لا نسخ حرفي (SPEC بند 32).              الجوهر والإعدادات والخدمات وكل قدرة هي هي بالحرف؛ اختلاف الواجهة المحسنة لا يخفف خدمة أو قدرة، وأي نقص وظيفي أو خدمي عيب مطابقة صريح حتى يُغلق بدليل ومراجعة (SPEC بند 33). ما لا يعمل بعد مكتوب ببوابته أعلاه بلا إعداد وهمي.</p></div>",
            esc(service_settings_note(id))
        );
        // TEAM12: إعدادات المساعد الحية نفسها في
        // صفحة تفصيل الخدمة كما صفحته المخصصة.
        match id {
            ServiceId::Leo => body += &leo_settings_card(dir, private),
            ServiceId::Ads => body += &ads_settings_card(dir, private),
            ServiceId::Sync => body += &sync_settings_card(dir, private),
            ServiceId::P3a => body += &p3a_settings_card(dir, private),
            _ => {}
        }
        // أسطح مرتبطة قائمة فعلًا لخدمات بلا صفحة
        // مخصصة بعد؛ ما لا سطح له يُقال صراحة.
        let related = match id {
            ServiceId::Updates => {
                "<p>سطح مرتبط: <a href=\"onyx://update\">صفحة التحديث</a> (فحص/تراجع محليان؛ الاستضافة قرار تشغيل).</p>"
            }
            ServiceId::Psst => {
                "<p>سطح مرتبط: <a href=\"onyx://host-surfaces\">أسطح المضيف</a> (خطوات PSST المعلّقة وحسمها).</p>"
            }
            ServiceId::Account
            | ServiceId::Talk
            | ServiceId::WebDiscovery
            | ServiceId::EmailAliases => {
                "<p class=muted>لا صفحة مخصصة لهذه الخدمة بعد؛ صفحة التفصيل هذه هي سطحها الحي الآن، والفعل الأساسي معطّل بسببه الصريح أعلاه حتى يقوم مقابلها/يُحسم عائقها.</p>"
            }
            _ => "",
        };
        if !related.is_empty() {
            body += &format!("<div class=card>{related}</div>");
        }
        // عائقان محليان يحسمهما المستخدم صراحة هنا.
        if !private && id == ServiceId::News {
            let opted = config_get(dir, "service_news_local_opt_in") == "1";
            body += &if opted {
                "<div class=card><p>اشتراك الأخبار المحلي مفعّل بقرارك.</p>\
                 <form method=get action=\"onyx://services\">\
                 <input type=hidden name=action value=local-opt-out>\
                 <input type=hidden name=service value=news>\
                 <input type=hidden name=confirm value=1>\
                 <button>إيقاف اشتراك الأخبار المحلي</button></form></div>"
                    .to_string()
            } else {
                "<div class=card><p>الخلاصة المحلية وRSS المباشر يحتاجان اشتراكك الصريح؛ لا قنوات افتراضية ولا خادم ترتيب.</p>\
                 <form method=get action=\"onyx://services\">\
                 <input type=hidden name=action value=local-opt-in>\
                 <input type=hidden name=service value=news>\
                 <input type=hidden name=confirm value=1>\
                 <button>أشترك صراحة في الأخبار المحلية</button></form></div>"
                    .to_string()
            };
        }
        if !private && id == ServiceId::Leo {
            let accepted = config_get(dir, "service_assistant_agreement") == "1";
            body += &if accepted {
                "<div class=card><p>اتفاق أول استعمال للمساعد مقبول بقرارك.</p>\
                 <form method=get action=\"onyx://services\">\
                 <input type=hidden name=action value=revoke-agreement>\
                 <input type=hidden name=service value=assistant>\
                 <input type=hidden name=confirm value=1>\
                 <button>سحب قبول الاتفاق</button></form></div>"
                    .to_string()
            } else {
                "<div class=card><p>المساعد المحلي/بنموذجك يحتاج قبول اتفاق أول استعمال صراحة؛ القبول لا يرسل شيئًا ولا يمنح موافقة خادمية.</p>\
                 <form method=get action=\"onyx://services\">\
                 <input type=hidden name=action value=accept-agreement>\
                 <input type=hidden name=service value=assistant>\
                 <input type=hidden name=confirm value=1>\
                 <button>أقبل اتفاق أول استعمال</button></form></div>"
                    .to_string()
            };
        }
        return shell(dir, model.title, private, &body);
    }
    let models = page_models_for_dir(dir);
    let mut body = String::from(
        "<div class=card><p>خدمات ONYX بشكل Brave واستعمالها وقدراتها، \
         بخدماتنا المقابلة الخاصة حيث الخدمة خادمية. لا خادم منشور \
         بعد لأي خدمة هنا، فالبوابة الصريحة لكل صف هي الحقيقة: \
         غير المهيأة لا تعمل خادميًا ولا تُخفى خلف نجاح كاذب، \
         والوضع المحلي العامل ظاهر كما هو. التفعيل والموافقة \
         وضبط الوجهة قرارات صريحة منفصلة منك؛ أيٌّ منها وحده \
         لا يصنع الآخرين.</p></div>",
    );
    if private {
        body += "<div class=card><p class=warn>أنت في نافذة خاصة: \
                 قرارات الخدمات وتهيئتها تُضبط من نافذة عادية، وهذه الصفحة \
                 للعرض فقط هنا.</p></div>";
    }
    for model in &models {
        body += &service_model_card(dir, model, private, false);
    }
    shell(dir, "خدمات ONYX", private, &body)
}

/// صفحة أسطح المضيف التسعة (TEAM9): المعلّق الحي من
/// وحدة التكامل العالمية نفسها التي يغذّيها المضيف
/// عبر FFI، وحسمه من هنا (DRM/محفظة/تهديد/إضافات)،
/// وبوابة صريحة لكل سطح — ما يحتاج خدمة مقابلنا
/// مكتوب كما هو بلا محاكاة نجاح.
fn host_surfaces_page(dir: &Path, private: bool) -> String {
    let snap = crate::integration::with_global_integration(|i| i.host_snapshot());
    let c = snap.counts;
    let mut body = String::from(
        "<div class=card><p>أسطح مضيف حية موصّلة بأحداث المتصفح وصفحة داخلية واحدة. \
         البوابة الصريحة لكل سطح هي الحقيقة: ما يحتاج خدمة مقابلنا لا يعمل خادميًا بعد \
         ولا يُخفى خلف نجاح كاذب.</p></div>",
    );
    // DRM
    body += "<div class=card><h2>DRM / Widevine</h2>";
    if snap.drm_prompts.is_empty() {
        body += "<p class=muted>لا طلب موافقة معلّق. طلب صفحة لـWidevine يظهر هنا.</p>";
    }
    for (id, origin) in &snap.drm_prompts {
        body += &format!(
            "<div class=row><p>طلب تفعيل Widevine من <code>{}</code></p>\
             <form method=get action=\"onyx://host-surfaces\">\
             <input type=hidden name=action value=drm-accept>\
             <input type=hidden name=id value={id}><button>أوافق على التفعيل</button></form>\
             <form method=get action=\"onyx://host-surfaces\">\
             <input type=hidden name=action value=drm-decline>\
             <input type=hidden name=id value={id}><button>رفض</button></form>\
             <form method=get action=\"onyx://host-surfaces\">\
             <input type=hidden name=action value=drm-decline-never>\
             <input type=hidden name=id value={id}><button>رفض ولا تسأل مجددًا</button></form></div>",
            esc(origin)
        );
    }
    body += "<p>البوابة: تفعيل CDM عند مقابلنا <code>NeedsOwnService</code>؛ الموافقة تُحفظ في البروفايل فعلًا.</p></div>";
    // PDF
    body += "<div class=card><h2>معاينة PDF</h2>";
    if snap.pdf_previews.is_empty() {
        body += "<p class=muted>لا معاينة مطلوبة بعد. فتح ملف PDF أو «معاينة PDF» من القائمة يطلبها.</p>";
    }
    for (url, (w, h)) in &snap.pdf_previews {
        body += &format!(
            "<div class=row><code>{}</code> — حجم bitmap محسوب {w}×{h}</div>",
            esc(url)
        );
    }
    body += "<p>البوابة: الرسم النقطي عند المضيف <code>PendingHost</code>؛ الحجم بحساب media المترجم.</p></div>";
    // تهديد
    body += "<div class=card><h2>حكم التهديد</h2>";
    if snap.threat_warnings.is_empty() {
        body += "<p class=muted>لا تحذير معلّق.</p>";
    }
    for (id, subject, action) in &snap.threat_warnings {
        let label = match action {
            crate::link_bridges::ThreatAction::Block => "محجوب بحكم تهديد",
            crate::link_bridges::ThreatAction::UnknownNeverSafe => "مجهول الحكم — لا يُعرض آمنًا أبدًا",
            crate::link_bridges::ThreatAction::Allow => "مسموح",
        };
        body += &format!(
            "<div class=row><p>{label}: <code>{}</code></p>\
             <form method=get action=\"onyx://host-surfaces\">\
             <input type=hidden name=action value=ack-threat>\
             <input type=hidden name=id value={id}><button>رأيت التحذير</button></form></div>",
            esc(subject)
        );
    }
    body += "<p>البوابة: مصدر الحكم خدمة مقابلنا <code>NeedsOwnService</code>؛ الاعتراف يزيل التحذير ولا يسمح بالمحجوب.</p></div>";
    // محفظة
    body += "<div class=card><h2>طلبات المحفظة من المواقع</h2>";
    if snap.wallet_requests.is_empty() {
        body += "<p class=muted>لا طلب معلّق.</p>";
    }
    for (id, origin) in &snap.wallet_requests {
        body += &format!(
            "<div class=row><p>طلب اتصال محفظة من <code>{}</code></p>\
             <form method=get action=\"onyx://host-surfaces\">\
             <input type=hidden name=action value=wallet-approve>\
             <input type=hidden name=id value={id}><button>موافقة</button></form>\
             <form method=get action=\"onyx://host-surfaces\">\
             <input type=hidden name=action value=wallet-reject>\
             <input type=hidden name=id value={id}><button>رفض</button></form></div>",
            esc(origin)
        );
    }
    body += "<form method=get action=\"onyx://host-surfaces\">\
             <input type=hidden name=action value=wallet-request>\
             <label>أصل موقع يطلب الاتصال <input name=origin placeholder=\"https://example.com\"></label>\
             <label>حسابات مقبولة (نطاقات مفصولة بفاصلة) <input name=accounts placeholder=\"example.com\"></label>\
             <button>إرسال طلب اتصال</button></form>\
             <p>البوابة: مزوّد <code>window.ethereum</code> غير محقون في الصفحات بعد \
             <code>NeedsOwnService</code>؛ قرار قبول الأصل وحسم الطلب يعملان هنا فعليًا.</p></div>";
    // أذونات
    body += "<div class=card><h2>عمر أذونات المواقع</h2>";
    if snap.permissions.is_empty() {
        body += "<p class=muted>لا إذن بعمر مسجل في هذه الجلسة. «سماح هذه المرة» من نافذة الإذن يسجّله حتى إغلاق الصفحة.</p>";
    }
    for (origin, perm, expiry) in &snap.permissions {
        let label = match expiry {
            crate::data_stage4::LifetimeExpiry::PageClose => "حتى إغلاق الصفحة".to_string(),
            crate::data_stage4::LifetimeExpiry::Forever => "للأبد".to_string(),
            crate::data_stage4::LifetimeExpiry::AtUnix(at) => format!("ينتهي عند {at}"),
        };
        body += &format!(
            "<div class=row><code>{}</code> — {} — {label}</div>",
            esc(origin),
            perm.key()
        );
    }
    body += "<p>البوابة: انتهاءات مؤقتة ذاكرية <code>InMemoryOnlyTsvColumnMissing</code> حتى عمود تخزين رابع؛ المسح يزيل القاعدة المنتهية من ملف الأذونات فعلًا.</p></div>";
    // إضافات خبيثة
    body += "<div class=card><h2>الإضافات الخبيثة</h2>";
    if snap.extension_notices.is_empty() {
        body += "<p class=muted>لا إشعار تعطيل معلّق.</p>";
    }
    for notice in &snap.extension_notices {
        body += &format!(
            "<div class=row><p>عُطّلت إضافة مدرجة خبيثة: <code>{}</code></p>\
             <form method=get action=\"onyx://host-surfaces\">\
             <input type=hidden name=action value=ack-extension>\
             <input type=hidden name=id value=\"{}\"><button>رأيت الإشعار</button></form></div>",
            esc(&notice.extension_id),
            esc(&notice.extension_id)
        );
    }
    body += "<form method=get action=\"onyx://host-surfaces\">\
             <input type=hidden name=action value=blocklist-check>\
             <button>فحص القائمة المحلية الآن</button></form>\
             <p>البوابة: جلب القائمة خدمة مقابلنا <code>NeedsOwnService</code>؛ قائمة محلية \
             <code>extension-blocklist.txt</code> في البروفايل تُمسح فوق الإضافات فعلًا ويُكتب التعطيل.</p></div>";
    // مكوّنات
    let due = c
        .component_next_due_unix
        .map(|d| d.to_string())
        .unwrap_or_else(|| "غير مجدول بعد".to_string());
    body += &format!(
        "<div class=card><h2>مجدول تحديث المكوّنات</h2>\
         <p>الفحص التالي: {due} (Unix). مؤقّت المضيف ينبض كل دقيقة.</p>\
         <p>البوابة: الجلب عند الاستحقاق خدمة مقابلنا <code>NeedsOwnService</code>.</p></div>"
    );
    // prefs خاصة
    body += "<div class=card><h2>ثبات تفضيلات الوضع الخاص</h2>";
    if snap.session_pref_names.is_empty() {
        body += "<p class=muted>لا قيم جلسة خاصة حالية.</p>";
    } else {
        body += &format!(
            "<p>قيم جلسة ذاكرية (أسماء فقط، لا قيم): {}</p>",
            esc(&snap.session_pref_names.join("، "))
        );
    }
    body += "<p>الثابت بقائمة الكريت يُكتب في البروفايل العادية فعلًا؛ غيره يموت بإغلاق الخاصة. البوابة: <code>PendingHost</code> مطبقة عند الكتابة.</p></div>";
    // PSST
    body += "<div class=card><h2>تنفيذ PSST في الصفحة</h2>";
    if snap.psst_pending.is_empty() {
        body += "<p class=muted>لا خطوات معلّقة؛ خطوات مطابقة تُنفَّذ في الصفحة عند تحميلها ثم يُعترف بها.</p>";
    }
    for (url, rule, version) in &snap.psst_pending {
        body += &format!(
            "<div class=row><code>{}</code> — قاعدة {} إصدار {version} معلّقة</div>",
            esc(url),
            esc(rule)
        );
    }
    body += "<p>البوابة: قواعد/سكربتات مكوّن محلي في البروفايل تُنفَّذ فعلًا؛ غيابها تحديث مكوّن مقابلنا <code>NeedsOwnService</code>.</p></div>";
    let _ = dir;
    shell(dir, "أسطح المضيف", private, &body)
}

fn translate_page(dir: &Path, private: bool) -> String {
    let endpoint = config_get(dir, "translate_endpoint");
    let target = {
        let t = config_get(dir, "translate_target");
        if t.is_empty() {
            "ar".to_string()
        } else {
            t
        }
    };
    let has_key = !key_get(dir, "translate_key").is_empty();
    let pending = read_file(dir, "translate-pending.txt");
    let result = read_file(dir, "translate-result.txt");
    let detected = if pending.is_empty() {
        String::new()
    } else {
        format!(
            "<p class=muted>اللغة المكتشفة للنص الحالي: <code>{}</code> · {} قطعة عند الإرسال لخدمة.</p>",
            detect_language(&pending),
            chunk_text(&pending, 4500).len()
        )
    };
    let result_html = if result.is_empty() {
        String::new()
    } else {
        format!(
            "<div class=card><h2>النتيجة</h2><p style=\"white-space:pre-wrap\">{}</p></div>",
            esc(&result)
        )
    };
    let auto_state = if auto_translate_enabled_by_default() {
        "مفعّلة"
    } else {
        "معطّلة"
    };
    shell(
        dir, "ترجمة الصفحة",
        private,
        &format!(
            "{}<div class=card><p><strong>ترجمة ONYX RUST:</strong> نفس شكل ترجمة \
             الصفحات واستعمالها، بخدمتنا الخاصة حين تقوم على نطاقنا — لا وجهة \
             Brave ولا مفتاحها أبدًا. حتى تقوم، الترجمة الكاملة بخدمة تضبطها \
             أنت (صيغة LibreTranslate: <code>POST {{q, source, target}}</code>)، \
             أو مسرد محلي محدود للكلمات الشائعة فقط وليس ترجمة آلية. نص الصفحة \
             لا يغادر جهازك إلا بفعلك الصريح لخدمتك المضبوطة.</p>{detected}\
             <form method=post action=\"onyx://translate\">\
             <input type=hidden name=action value=save-config>\
             <label>رابط خدمتك <input name=endpoint dir=ltr value=\"{}\" \
             placeholder=\"https://… أو http://127.0.0.1:5000/translate\"></label><br>\
             <label>اللغة الهدف <input name=target value=\"{}\" size=6></label> \
             <label>مفتاح الخدمة (يُكتب فقط ولا يُعرض) \
             <input name=key type=password autocomplete=off placeholder=\"{}\"></label> \
             <button>حفظ الضبط</button></form>\
             <p><a href=\"onyx://leo?action=clear-key&amp;confirm=1\">حذف مفتاح مساعد ONYX المحفوظ</a></p>\
             <p><a href=\"onyx://translate?action=clear-key&amp;confirm=1\">حذف مفتاح الترجمة المحفوظ</a></p></div>\
             <div class=card><form method=get action=\"onyx://translate\">\
             <label>النص<textarea name=text maxlength=12000>{}</textarea></label><br>\
             <button name=action value=glossary>مسرد محلي محدود</button>\
             <button name=action value=service>ترجمة بخدمتي</button></form>\
             <p class=muted>حد الإدخال اليدوي في الخانة 12000 محرف؛ نص صفحة مستخرج حتى 20000 محرف يُرسل كاملًا بقطع متسلسلة ولو عرضت الخانة أوله فقط.</p>\\
             <p class=muted>لترجمة صفحة كاملة: افتحها واختر «ترجمة الصفحة» من القائمة؛ يُستخرج نصها هنا أولًا، ولا يُرسل من نفسه أبدًا (الترجمة التلقائية بافتراضيات الأصل: {auto_state}).</p>\
             <p><a href=\"onyx://translate?action=cancel-service\">إلغاء ترجمة جارية (تُرفض قطعها المتأخرة)</a></p></div>{result_html}",
            dedicated_service_card(dir, onyx_rust_services::ServiceId::Translate, private),
            esc(&endpoint),
            esc(&target),
            if has_key { "محفوظ — اتركه فارغًا للإبقاء" } else { "غير محفوظ" },
            esc(&pending.chars().take(4000).collect::<String>()),
        ),
    )
}

fn news_page(dir: &Path, private: bool) -> String {
    let feeds = load_feeds(dir);
    let pending_feeds = load_feeds_file(dir, "news-pending.txt");
    let pending_html = if pending_feeds.is_empty() {
        String::new()
    } else {
        let rows: String = pending_feeds
            .iter()
            .map(|f| format!("<li><code>{}</code></li>", esc(&f.url)))
            .collect();
        format!(
            "<div class=card><h2>خلاصات مكتشفة بانتظار تأكيدك</h2><ul>{rows}</ul>\
             <a href=\"onyx://news?action=confirm-discovered\">إضافة المؤكدة</a> · \
             <a href=\"onyx://news?action=discard-discovered\">تجاهل</a></div>"
        )
    };
    let items = load_items(dir);
    let mut feed_rows = String::new();
    for f in &feeds {
        feed_rows += &format!(
            "<tr><td>{}<br><code>{}</code></td>\
             <td><a href=\"onyx://news?action=refresh&amp;feed={}\">تحديث</a> · \
             <a href=\"onyx://news?action=remove-feed&amp;feed={}&amp;confirm=1\">حذف</a></td></tr>",
            esc(if f.title.is_empty() { &f.url } else { &f.title }),
            esc(&f.url),
            url_encode(&f.url),
            url_encode(&f.url),
        );
    }
    if feeds.is_empty() {
        feed_rows = "<tr><td>لا مصادر بعد. أضف رابط RSS/Atom تختاره أنت.</td></tr>".into();
    }
    let mut cards = String::new();
    for it in items.iter().take(60) {
        cards += &format!(
            "<div class=card><h3><a href=\"{}\">{}</a></h3>\
             <p class=muted>{} · <code>{}</code></p><p>{}</p></div>",
            esc(&it.link),
            esc(&it.title),
            esc(&it.published),
            esc(&it.feed_url),
            esc(&it.summary),
        );
    }
    if items.is_empty() {
        cards = "<p>لا أخبار محفوظة بعد؛ حدّث مصدرًا أو استورد ملف خلاصة.</p>".into();
    }
    // قرار التفعيل الافتراضي من كريت news المترجم حسب
    // لغة النظام، للعرض الصادق فقط: لا محتوى افتراضي
    // عندنا أصلًا، والمصادر اختيارك وحدك.
    let locale_note = std::env::var("LC_ALL")
        .ok()
        .filter(|v| !v.trim().is_empty())
        .or_else(|| std::env::var("LANG").ok())
        .and_then(|v| parse_locale_value(&v))
        .map(|(language, country)| {
            format!(
                "<p class=muted>لغة نظامك {language}_{country}: أخبار Brave الافتراضية {} لها في الأصل؛ هنا لا محتوى افتراضيًا بأي حال.</p>",
                if news_default_enabled_for_locale(&language, &country) {
                    "مفعّلة افتراضيًا"
                } else {
                    "غير مفعّلة افتراضيًا"
                }
            )
        })
        .unwrap_or_default();
    shell(
        dir, "الأخبار",
        private,
        &format!(
            "{}{pending_html}{locale_note}<div class=card><p>أخبار محلية من مصادر RSS/Atom تختارها أنت فقط؛ \
             لا قنوات Brave ولا خادم ترتيب ولا تتبع قراءة. لاكتشاف خلاصة موقع: \
             افتحه واختر «اكتشاف خلاصات الصفحة» من القائمة.</p>\
             <form method=get action=\"onyx://news\"><input type=hidden name=action value=add-feed>\
             <label>رابط الخلاصة <input name=url dir=ltr placeholder=\"https://example.com/feed.xml\"></label> \
             <label>اسم <input name=title></label> <button>إضافة مصدر</button></form>\
             <form method=get action=\"onyx://news\"><input type=hidden name=action value=import-file>\
             <label>أو استيراد ملف خلاصة محلي <input name=path dir=ltr></label> \
             <button>استيراد</button></form>\
             <table>{feed_rows}</table></div>{cards}",
            dedicated_service_card(dir, onyx_rust_services::ServiceId::News, private)
        ),
    )
}

fn playlist_page(dir: &Path, private: bool, query: &str) -> String {
    let items = load_playlist(dir);
    let pending = load_playlist_file(dir, "playlist-pending.txt");
    let pending_html = if pending.is_empty() {
        String::new()
    } else {
        let rows: String = pending
            .iter()
            .map(|it| {
                format!(
                    "<li>{} — <code>{}</code></li>",
                    esc(&it.title),
                    esc(&it.url)
                )
            })
            .collect();
        format!(
            "<div class=card><h2>وسائط مكتشفة بانتظار تأكيدك</h2><ul>{rows}</ul>\
             <a href=\"onyx://playlist?action=confirm-detected\">إضافة المؤكدة</a> · \
             <a href=\"onyx://playlist?action=discard-detected\">تجاهل</a></div>"
        )
    };
    let params = parse_query(query);
    let play: Option<usize> = params.get("play").and_then(|v| v.parse().ok());
    // S7-01: Chromium يحجب autoplay بصوت بلا إيماءة حتى في
    // صفحة المشغل المحلية، ورفع الصوت بعد بدء صامت يوقفه
    // (مثبت بالتجربة). المستخدم ضغط «تشغيل» صراحة، فالصفحة
    // تبلغ المضيف بإحداثيات زر التشغيل في العنوان والمضيف
    // ينقرها نقرة موثوقة داخل المشغل فقط، بلا فتح autoplay
    // لصفحات الويب.
    let play_script = "<script>(function(){var m=document.getElementById('onyx-player');if(!m)return;var n=0;function report(){if(!m.paused||n>=6)return;var r=m.getBoundingClientRect();if(r.width<10)return;var x=m.tagName=='VIDEO'?r.left+r.width/2:r.left+24;var y=r.top+r.height/2;document.title='ONYX_PLAYER_CLICK '+Math.round(x)+' '+Math.round(y)+' '+(++n);}function arm(){setTimeout(report,600);var iv=setInterval(function(){if(!m.paused||n>=6){clearInterval(iv);return;}report();},1800);}if(m.readyState>=3)arm();else m.addEventListener('canplay',arm,{once:true});setTimeout(function(){if(m.paused&&n==0)arm();},4000);})();</script>";
    let mut player = String::new();
    if let Some(i) = play {
        if let Some(it) = items.get(i) {
            player = if it.kind == "audio" {
                format!(
                    "<div class=card><h2>{}</h2><audio id=onyx-player controls autoplay preload=auto src=\"{}\" style=\"width:100%\"></audio>{}</div>",
                    esc(&it.title),
                    esc(&it.url),
                    play_script
                )
            } else {
                format!(
                    "<div class=card><h2>{}</h2><video id=onyx-player controls autoplay preload=auto playsinline src=\"{}\" \
                     style=\"width:100%;max-height:520px;background:#000\"></video>{}{}</div>",
                    esc(&it.title),
                    esc(&it.url),
                    if it.kind == "stream" {
                        "<p class=warn>بث HLS ‏(m3u8): قد لا يشغّله المحرك مباشرة؛ الرابط محفوظ كما هو.</p>"
                    } else {
                        ""
                    },
                    play_script
                )
            };
        }
    }
    let mut rows = String::new();
    for (i, it) in items.iter().enumerate() {
        rows += &format!(
            "<tr><td>{}<br><code>{}</code></td><td>{}</td>\
             <td><a href=\"onyx://playlist?play={i}\">تشغيل</a> · \
             <a href=\"onyx://playlist?action=move&amp;idx={i}&amp;dir=up\">↑</a> \
             <a href=\"onyx://playlist?action=move&amp;idx={i}&amp;dir=down\">↓</a> · \
             <a href=\"onyx://playlist?action=remove&amp;idx={i}&amp;confirm=1\">حذف</a></td></tr>",
            esc(&it.title),
            esc(&it.url),
            esc(&it.kind),
        );
    }
    if items.is_empty() {
        rows = "<tr><td>القائمة فارغة. افتح صفحة فيها وسائط واختر «إضافة وسائط الصفحة» من القائمة، أو أضف رابط ملف مباشر.</td></tr>".into();
    }
    shell(
        dir, "قائمة التشغيل Playlist",
        private,
        &format!(
            "{player}{pending_html}<div class=card><p>قائمة محلية لوسائط مباشرة مكتشفة في الصفحات \
             (القائمة الافتراضية <code>{DEFAULT_PLAYLIST_ID}</code> بمعرّف الأصل)؛ \
             لا تنزيل/تخزين مؤقت ولا فك بث محمي بـDRM في هذه الشريحة.</p>\
             <form method=get action=\"onyx://playlist\"><input type=hidden name=action value=add>\
             <label>رابط وسائط مباشر <input name=url dir=ltr placeholder=\"https://…/file.mp4\"></label> \
             <label>عنوان <input name=title></label> <button>إضافة</button></form>\
             <table>{rows}</table>\
             <p><a href=\"onyx://playlist?action=clear&amp;confirm=1\">مسح القائمة كلها</a></p></div>"
        ),
    )
}

fn leo_page(dir: &Path, private: bool) -> String {
    let endpoint = config_get(dir, "leo_endpoint");
    let model = config_get(dir, "leo_model");
    let has_key = !key_get(dir, "leo_key").is_empty();
    let context = read_file(dir, "leo-context.txt");
    let chat = load_chat(dir);
    let mut bubbles = String::new();
    for (role, text) in &chat {
        let (class, label) = match role.as_str() {
            "user" => ("user", "أنت"),
            "assistant" => ("assistant", "المساعد"),
            _ => ("system", "تنبيه"),
        };
        bubbles += &format!(
            "<div class=\"bubble {class}\"><strong>{label}</strong><br>{}</div>",
            esc(text)
        );
    }
    if chat.is_empty() {
        bubbles = "<p class=muted>لا محادثة بعد.</p>".into();
    }
    shell(
        dir, "مساعد ONYX RUST",
        private,
        &format!(
            "{}<div class=card><p><strong>مساعد ONYX RUST — أولوية منخفضة:</strong> \
             واجهة وإعدادات فقط بلا ادعاء خدمة: لا خدمة مساعد ONYX ولا بوابة \
             نماذج عندنا ولا وعد بها، ولا خدمة Brave ولا مفتاحها ولا \
             اشتراكها أبدًا. يعمل فقط بنموذج تضبطه أنت (BYOM: endpoint متوافق مع OpenAI \
             ‏<code>/chat/completions</code> + اسم نموذج + مفتاحك إن لزم، أو نموذج \
             محلي). بلا ضبط، لن يُخترع أي جواب.</p>\
             <form method=post action=\"onyx://leo\"><input type=hidden name=action value=save-config>\
             <label>رابط الخدمة <input name=endpoint dir=ltr value=\"{}\" \
             placeholder=\"https://…/v1/chat/completions\"></label><br>\
             <label>اسم النموذج <input name=model dir=ltr value=\"{}\"></label> \
             <label>المفتاح (يُكتب فقط) <input name=key type=password autocomplete=off \
             placeholder=\"{}\"></label> <button>حفظ الضبط</button></form>\
             <p class=muted>سياق صفحة محفوظ: {} محرف (يُمسح بعد إرسال ناجح؛ وتُرسل آخر 20 رسالة لخدمتك). لالتقاط سياق الصفحة الحالية اختر «مساعد ONYX: سياق الصفحة» من القائمة.</p></div>\
             {bubbles}\
             <div class=card><form method=get action=\"onyx://leo\">\
             <label>رسالتك<textarea name=text maxlength=8000></textarea></label><br>\
             <label><input type=checkbox name=use_context value=1 style=\"min-width:auto\"> إرفاق سياق الصفحة المحفوظ</label> \
             <button name=action value=send>إرسال</button></form>\
             <p><a href=\"onyx://leo?action=clear&amp;confirm=1\">مسح المحادثة</a></p></div>",
            format_args!(
                "{}{}",
                dedicated_service_card(dir, onyx_rust_services::ServiceId::Leo, private),
                leo_settings_card(dir, private)
            ),
            esc(&endpoint),
            esc(&model),
            if has_key { "محفوظ — اتركه فارغًا للإبقاء" } else { "غير محفوظ" },
            context.chars().count(),
        ),
    )
}

fn sync_page(dir: &Path, private: bool) -> String {
    shell(
        dir, "المزامنة المحلية المشفرة",
        private,
        &format!(
            "{}<div class=card><p>مزامنة بملف مشفر تنقله بنفسك بين أجهزتك (USB/ملف): \
         إشارات وسجل وقائمة تشغيل ومصادر أخبار، مشفرة بكلمة سرك \
         ‏(PBKDF2 + ChaCha20-Poly1305). <strong>لا خادم مزامنة عندنا</strong> \
         ولا نستعمل خادم Brave؛ الخزنة والمحفظة ومفاتيح الخدمات خارج الحزمة دائمًا. \
         مزامنة تلقائية بين أجهزة تحتاج خادمًا يقرره عبد الله ويملكه (موثق في وثيقة المرحلة).</p>\
         <form method=post action=\"onyx://sync\"><input type=hidden name=action value=export>\
         <label>مسار ملف التصدير <input name=path dir=ltr placeholder=\"/path/onyx-sync.txt\"></label> \
         <label>كلمة سر المزامنة <input name=passphrase type=password autocomplete=off></label> \
         <label><input type=checkbox name=confirm value=1 style=\"min-width:auto\"> تأكيد التصدير</label> \
         <label><input type=checkbox name=overwrite value=1 style=\"min-width:auto\"> الكتابة فوق ملف موجود</label> \
         <button>تصدير مشفر</button></form>\
         <form method=post action=\"onyx://sync\"><input type=hidden name=action value=import>\
         <label>مسار ملف الاستيراد <input name=path dir=ltr></label> \
         <label>كلمة السر <input name=passphrase type=password autocomplete=off></label> \
         <label><input type=checkbox name=confirm value=1 style=\"min-width:auto\"> تأكيد الدمج في هذا البروفايل</label> \
         <button>استيراد ودمج</button></form>\
         <form method=get action=\"onyx://sync\"><input type=hidden name=action value=validate-qr>\
         <label>تحقق محلي من ملف بيانات QR سلسلة مزامنة (إصدار {SYNC_QR_CURRENT_VERSION}؛ \
         تحقق صيغة/انتهاء فقط بمحقق الأصل، بلا انضمام وبلا خادم، والبذرة لا تُحفظ ولا تُعرض) \
         <input name=path dir=ltr></label> <button>تحقق</button></form></div>",
            format_args!(
                "{}{}",
                dedicated_service_card(dir, onyx_rust_services::ServiceId::Sync, private),
                sync_settings_card(dir, private)
            )
        ),
    )
}

fn tor_page(dir: &Path, private: bool) -> String {
    shell(
        dir, "Tor",
        private,
        &format!("{}<div class=card><p><strong>غير متاح كمتصفح Tor في هذه الشريحة، ولا نحاكيه.</strong> \
         Brave Tor يحتاج عميل Tor نفسه (مكوّن يُنزَّل ويُحدَّث بتوقيع)، ونافذة ببروفايل \
         معزول ووكيل SOCKS وسياسات بصمة/تسريب DNS بعمق المحرك — وCEF Alloy عندنا لا يعرض \
         وكيلًا لكل سياق طلب. فتح نافذة عادية وتسميتها Tor كذبٌ على المستخدم فلا نفعل.</p>\
         <p>القرار المطلوب من عبد الله: (1) اعتماد توزيع عميل Tor الرسمي وتحديثه الموقّع \
         معنا، و(2) مسار المحرك الذي يسمح بوكيل لكل نافذة (WebView2/ويندوز أو عملية \
         منفصلة بوكيل)، و(3) قبول حدود البصمة مقارنة بمتصفح Tor الرسمي.</p>\
         <p><a href=\"onyx://tor?action=check-local\">فحص تشخيصي: هل Tor محلي يستمع على 9050/9150؟</a> \
         (تشخيص فقط، لا يفعّل تصفح Tor).</p></div>", dedicated_service_card(dir, onyx_rust_services::ServiceId::Tor, private))
    )
}

fn rewards_page(dir: &Path, private: bool) -> String {
    shell(
        dir,
        "Rewards",
        private,
        &format!(
            "{}<div class=card><p><strong>غير متاح، ولا رصيد مخترع.</strong> Brave Rewards \
         منظومة منتج كاملة: خادم إعلانات وقياس انتباه، رمز BAT، محافظ وصاية \
         ‏(Uphold/Gemini وغيرهما)، مكافحة احتيال، واعتبارات قانونية/ضريبية حسب البلد.</p>\
         <p>القرار المطلوب من عبد الله قرار منتج لا كود: هل نبني منظومة مكافآت خاصة \
         بنا أصلًا (خادم وتمويل وشركاء دفع وامتثال) أم تبقى خارج ONYX RUST؟ \
         حتى القرار لا إعلانات مدفوعة ولا نقاط وهمية.</p></div>",
            dedicated_service_card(dir, onyx_rust_services::ServiceId::Rewards, private)
        ),
    )
}

// ---------- الأفعال ----------

// ---------- مهمة ترجمة واحدة بهوية (REV3-06) ----------

/// مهمة ترجمة جارية في بروفايل واحد. المضيف يمرر
/// chunk/total فقط بلا هوية مهمة، فالهوية عندنا:
/// مهمة واحدة نشطة لكل مجلد بيانات، قطعها تُقبل
/// بتسلسلها المتوقع فقط، وأي قطعة من مهمة سابقة/
/// متداخلة تُرفض بلا مساس بالمهمة الحالية ولا نتيجتها.
/// بدء مهمة ثانية أثناء الأولى يُرفض صراحة (BUSY)
/// ولا يكتب فوق النص المعلّق ولا قطع الأولى.
#[derive(Debug, Clone, PartialEq, Eq)]
struct TranslateJob {
    id: u64,
    fingerprint: u64,
    total: usize,
    next: usize,
    dispatched: bool,
    updated_unix: i64,
}

/// مهلة خمول المهمة: قطعة لم تصل خلالها تعني مهمة
/// ميتة (طابور مضيف عالق مثلًا) فلا تحجز الترجمة
/// للأبد؛ تُحدَّث المهلة مع كل قطعة مقبولة.
const TRANSLATE_JOB_IDLE_LIMIT_SECS: i64 = 600;

fn load_translate_job(dir: &Path) -> Option<TranslateJob> {
    let raw = read_file(dir, "translate-job.txt");
    let fields: Vec<&str> = raw.trim().split('\t').collect();
    if fields.len() != 6 {
        return None;
    }
    let job = TranslateJob {
        id: fields[0].parse().ok()?,
        fingerprint: fields[1].parse().ok()?,
        total: fields[2].parse().ok()?,
        next: fields[3].parse().ok()?,
        dispatched: fields[4] == "1",
        updated_unix: fields[5].parse().ok()?,
    };
    if job.total == 0 || job.total > 10_000 || job.next >= job.total {
        return None;
    }
    if now_unix() - job.updated_unix > TRANSLATE_JOB_IDLE_LIMIT_SECS {
        // مهمة ميتة: تُنظَّف قطعها حتى لا تختلط بتالية.
        write_file(dir, "translate-job.txt", "");
        write_file(dir, "translate-parts.txt", "");
        return None;
    }
    Some(job)
}

fn save_translate_job(dir: &Path, job: &TranslateJob) {
    write_file(
        dir,
        "translate-job.txt",
        &format!(
            "{}\t{}\t{}\t{}\t{}\t{}\n",
            job.id,
            job.fingerprint,
            job.total,
            job.next,
            u8::from(job.dispatched),
            job.updated_unix
        ),
    );
}

fn clear_translate_job(dir: &Path) {
    write_file(dir, "translate-job.txt", "");
    write_file(dir, "translate-parts.txt", "");
}

/// بدء مهمة للنص؛ `Err` بالمهمة النشطة إن وُجدت.
fn start_translate_job(dir: &Path, text: &str) -> Result<TranslateJob, TranslateJob> {
    if let Some(active) = load_translate_job(dir) {
        return Err(active);
    }
    static COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let total = chunk_text(text, 4500).len().max(1);
    let fingerprint = translate_job_fingerprint(text, total);
    let id = fingerprint
        ^ ((now_unix() as u64) << 17)
        ^ (u64::from(std::process::id()) << 33)
        ^ COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let job = TranslateJob {
        id,
        fingerprint,
        total,
        next: 0,
        dispatched: false,
        updated_unix: now_unix(),
    };
    write_file(dir, "translate-parts.txt", "");
    save_translate_job(dir, &job);
    Ok(job)
}

/// النص الفعلي للترجمة: خانة النص تعرض أول 4000 محرف
/// من نص صفحة مستخرج أطول (حتى 20000). إن أُرسلت
/// المعاينة كما هي بالضبط فالمقصود النص الكامل المحفوظ
/// (S7-02)؛ أي تعديل من المستخدم يجعل نص الخانة هو
/// المقصود ويُحفظ بدل القديم — لا استبدال صامت لما
/// عدّله، ولا اقتطاع لما لم يعدّله.
/// نفس الحكم بلا كتابة: طلب ترجمة يُرفض لانشغال مهمة
/// سابقة لا يجوز أن يكتب فوق النص المعلّق أولًا.
fn peek_effective_translate_text(dir: &Path, form_text: &str) -> String {
    let pending = read_file(dir, "translate-pending.txt");
    let preview: String = pending.chars().take(4000).collect();
    if pending.chars().count() > 4000 && form_text == preview {
        pending
    } else {
        form_text.to_string()
    }
}

fn effective_translate_text(dir: &Path, form_text: &str) -> String {
    let text = peek_effective_translate_text(dir, form_text);
    if text != read_file(dir, "translate-pending.txt") {
        write_file(dir, "translate-pending.txt", &text);
    }
    text
}

/// أفعال تحمل سرًا (مفتاح الترجمة/المساعد، كلمة سر Sync
/// تصديرًا واستيرادًا): لا تُنفذ من query رابط أبدًا
/// (REVSEC-01/LINK-08). ضبط الخدمة كله POST ولو ترك
/// المستخدم خانة المفتاح فارغة للإبقاء على المحفوظ.
fn is_secret_action(page: &str, action: &str) -> bool {
    matches!(
        (page, action),
        ("translate", "save-config") | ("leo", "save-config") | ("sync", "export" | "import")
    )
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
/// أو `key=a&key=b` لا يُحسم بتخمين، بل يُرفض (دفاع
/// في العمق فوق حذف FFI لبارامتر `private`).
fn has_ambiguous_duplicate(raw: &str) -> bool {
    let mut seen: Vec<String> = Vec::new();
    for pair in raw.split('&').filter(|p| !p.is_empty()) {
        let key = normalized_param_key(pair);
        if matches!(key.as_str(), "action" | "private" | "confirm" | "service")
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
/// أسرار أبدًا). أفعال الأسرار وأي بارامتر سر مرفوضة
/// هنا رفضًا مغلقًا حتى لو كتب المستخدم الرابط يدويًا
/// في شريط العنوان: السر في query يدخل السجل والجلسة.
pub fn handle_action(page: &str, dir: &Path, query: &str) -> String {
    handle_action_channel(page, dir, query, false)
}

/// تنفيذ فعل من جسم POST (`application/x-www-form-
/// urlencoded` كما يرسله نموذج `method=post`): القناة
/// الوحيدة لأفعال الأسرار. على المضيف/FFI قراءة جسم
/// الطلب وتمريره هنا دون تسجيله، وحذف أي زوج
/// `private` من الجسم ثم إلحاق `private=1` من عنده إن
/// كانت النافذة خاصة (لا من النموذج)، وإهمال query
/// الرابط تمامًا، وعدم استدعاء `fetch_spec` بجسم أو
/// query فعل سر (لا جلب بعد ضبط/مزامنة). العقد الدقيق
/// (توقيع FFI المقترح وحد الجسم ورفض الصفحات) في
/// `docs/TEAM6-FIX-S67-AR.md`.
pub fn handle_action_body(page: &str, dir: &Path, body: &str) -> String {
    handle_action_channel(page, dir, body, true)
}

fn handle_action_channel(page: &str, dir: &Path, query: &str, secret_channel: bool) -> String {
    let p = parse_query(query);
    let action = p.get("action").map(String::as_str).unwrap_or("");
    if !secret_channel && (is_secret_action(page, action) || has_secret_param(query)) {
        set_notice(
            dir,
            "رفض: أفعال الأسرار لا تعمل من رابط؛ استعمل نموذج الصفحة.",
        );
        return "SECRET_ACTION_REQUIRES_POST".into();
    }
    if has_ambiguous_duplicate(query) {
        set_notice(dir, "رفض: بارامترات مكررة ملتبسة في طلب الفعل.");
        return "STAGE7_AMBIGUOUS_PARAMS_REJECTED".into();
    }
    let private = query_is_private(query);
    match (page, action) {
        // TEAM9: حسم أسطح المضيف من صفحتها الحية.
        (
            "host-surfaces",
            "drm-accept" | "drm-decline" | "drm-decline-never" | "ack-threat" | "wallet-approve"
            | "wallet-reject" | "wallet-request" | "ack-extension" | "blocklist-check",
        ) => {
            use crate::host_surfaces::DrmPromptAnswer;
            let id: u64 = p.get("id").and_then(|v| v.parse().ok()).unwrap_or(0);
            let result = crate::integration::with_global_integration(|integration| match action {
                "drm-accept" | "drm-decline" | "drm-decline-never" => {
                    let answer = match action {
                        "drm-accept" => DrmPromptAnswer::Accept,
                        "drm-decline-never" => DrmPromptAnswer::DeclineDontAskAgain,
                        _ => DrmPromptAnswer::Decline,
                    };
                    match integration.host_resolve_drm(dir, id, answer) {
                        Some((origin, gate, applied)) => format!(
                            "HOST_DRM_RESOLVED origin={origin} gate={} pref_writes={applied}",
                            crate::integration::host_gate_label(gate)
                        ),
                        None => "HOST_DRM_UNKNOWN_PROMPT".to_string(),
                    }
                }
                "ack-threat" => format!("HOST_THREAT_ACK ok={}", integration.host_ack_threat(id)),
                "wallet-approve" | "wallet-reject" => {
                    match integration.host_resolve_wallet(id, action == "wallet-approve") {
                        Some((origin, approved)) => {
                            format!("HOST_WALLET_RESOLVED origin={origin} approved={approved}")
                        }
                        None => "HOST_WALLET_UNKNOWN_REQUEST".to_string(),
                    }
                }
                "wallet-request" => {
                    let origin = p.get("origin").cloned().unwrap_or_default();
                    let accounts: Vec<String> = p
                        .get("accounts")
                        .cloned()
                        .unwrap_or_default()
                        .split(',')
                        .map(|a| a.trim().to_string())
                        .collect();
                    let o = integration.host_wallet_request(origin.trim(), &accounts);
                    format!(
                        "HOST_WALLET_REQUEST accepted={} gate={}",
                        o.accepted,
                        crate::integration::host_gate_label(o.gate)
                    )
                }
                "ack-extension" => {
                    let ext = p.get("id").cloned().unwrap_or_default();
                    format!(
                        "HOST_EXTENSION_ACK ok={}",
                        integration.host_ack_extension_notice(&ext)
                    )
                }
                "blocklist-check" => {
                    let o = integration.host_extension_blocklist(dir, "stable");
                    format!(
                        "HOST_BLOCKLIST sweep_ran={} disabled={} gate={}",
                        o.sweep_ran,
                        o.disabled_ids.len(),
                        crate::integration::host_gate_label(o.gate)
                    )
                }
                _ => "HOST_UNKNOWN_ACTION".to_string(),
            });
            set_notice(dir, result.clone());
            result
        }
        // TF-10: قرارات خدمات صريحة من صفحة الخدمات.
        ("services", "enable" | "disable" | "consent" | "revoke-consent") => {
            services_decision_action(dir, &p, private, action)
        }
        // TEAM12: قلب إعداد مساعد واحد من صفحته الحية.
        ("leo", "set-setting") => bool_setting_action(page, dir, &p, private),
        // TEAM12-LEO-ADS: ضبط إعداد Ads من صفحة تفصيله.
        ("services", "set-ads-setting") => ads_setting_action(dir, &p, private),
        // TEAM10: تهيئة وجهات الخمس عشرة وعائقا
        // الأخبار/المساعد المحليان من صفحة التفصيل.
        (
            "services",
            "set-endpoint"
            | "clear-endpoint"
            | "local-opt-in"
            | "local-opt-out"
            | "accept-agreement"
            | "revoke-agreement"
            | "set-sync-type"
            | "set-sync-everything"
            | "set-stats-ping"
            | "ack-p3a-notice"
            | "delete-p3a-local",
        ) => services_config_action(dir, &p, private, action),
        ("reader", "set-prefs") => {
            if let Some(v) = p.get("font") {
                config_set(dir, READER_PREF_FONT_SIZE, v);
            }
            if let Some(v) = p.get("width") {
                config_set(dir, READER_PREF_COLUMN_WIDTH, v);
            }
            if let Some(v) = p.get("theme") {
                config_set(dir, READER_PREF_THEME, v);
            }
            set_notice(dir, "حُفظت تفضيلات القراءة.");
            "READER_PREFS_SAVED".into()
        }
        ("translate", "save-config") => {
            let endpoint = p.get("endpoint").cloned().unwrap_or_default();
            if !endpoint.is_empty() && !validate_service_endpoint(&endpoint) {
                set_notice(dir, "رابط خدمة غير صالح: https فقط (أو http لخدمة محلية على جهازك)، بلا بيانات مستخدم في الرابط.");
                return "TRANSLATE_CONFIG_REJECTED".into();
            }
            if let Some(t) = p.get("target") {
                let t = t.trim();
                let valid =
                    (2..=3).contains(&t.len()) && t.chars().all(|c| c.is_ascii_alphabetic());
                if !valid {
                    set_notice(
                        dir,
                        "لغة هدف غير صالحة: رمز لغة من حرفين أو ثلاثة (ar/en/fr…).",
                    );
                    return "TRANSLATE_CONFIG_REJECTED".into();
                }
            }
            config_set(dir, "translate_endpoint", endpoint.trim());
            // TEAM10: مرآة أصل وجهة الجلب في مفتاح وجهة
            // الخدمة حتى تتفق صفحة الخدمات مع هذه
            // الصفحة؛ مسح الجلب يمسح المرآة.
            config_set(
                dir,
                &onyx_rust_services::shell_bridge::endpoint_config_key(
                    onyx_rust_services::ServiceId::Translate,
                ),
                &crate::integration::endpoint_origin(endpoint.trim()).unwrap_or_default(),
            );
            if let Some(t) = p.get("target") {
                config_set(dir, "translate_target", t.trim());
            }
            if let Some(k) = p.get("key") {
                if !k.is_empty() {
                    key_set(dir, "translate_key", k);
                }
            }
            set_notice(dir, "حُفظ ضبط خدمة الترجمة (المفتاح لا يُعرض).");
            "TRANSLATE_CONFIG_SAVED".into()
        }
        ("translate", "clear-key") => {
            if p.get("confirm").map(String::as_str) != Some("1") {
                return "TRANSLATE_CLEAR_KEY_NEEDS_CONFIRM".into();
            }
            key_set(dir, "translate_key", "");
            set_notice(dir, "حُذف مفتاح خدمة الترجمة.");
            "TRANSLATE_KEY_CLEARED".into()
        }
        ("translate", "glossary") => {
            // مسرد محلي فعل جديد صريح: مهمة خدمة جارية
            // تُلغى حتى لا تكتب نتيجتها فوق المسرد لاحقًا.
            clear_translate_job(dir);
            let text = p.get("text").cloned().unwrap_or_default();
            let target = {
                let t = config_get(dir, "translate_target");
                if t.is_empty() {
                    "ar".into()
                } else {
                    t
                }
            };
            let text = effective_translate_text(dir, &text);
            let (out, matched, total) = glossary_translate(&text, &target);
            write_file(
                dir,
                "translate-result.txt",
                &format!("{out}\n\n[مسرد محلي محدود: طابَق {matched} من {total} كلمة؛ الباقي كما هو. ليست ترجمة آلية.]"),
            );
            set_notice(dir, format!("مسرد محلي: طابَق {matched} من {total} كلمة."));
            format!("TRANSLATE_GLOSSARY matched={matched} total={total}")
        }
        ("translate", "service") => {
            let text = p.get("text").cloned().unwrap_or_default();
            if text.trim().is_empty() {
                set_notice(dir, "لا نص للترجمة.");
                return "TRANSLATE_SERVICE_EMPTY".into();
            }
            let endpoint = config_get(dir, "translate_endpoint");
            if !validate_service_endpoint(&endpoint) {
                set_notice(
                    dir,
                    "لا خدمة ترجمة مضبوطة. اضبط خدمتك أولًا؛ لا خدمة افتراضية عندنا.",
                );
                return "TRANSLATE_SERVICE_NO_ENDPOINT".into();
            }
            // نص صفحة مستخرج أطول من خانة النص (تعرض أوله فقط)
            // لا يُستبدل بالمقتطع: القطع كلها تُرسل (S7-02).
            // مهمة واحدة نشطة بهوية (REV3-06): بدء ثانية
            // أثناء الأولى يُرفض ولا يكتب فوق معلّقها/قطعها.
            let text = peek_effective_translate_text(dir, &text);
            match start_translate_job(dir, &text) {
                Ok(job) => {
                    write_file(dir, "translate-pending.txt", &text);
                    set_notice(dir, "جارٍ إرسال النص لخدمتك المضبوطة…");
                    format!(
                        "TRANSLATE_SERVICE_START chars={} lang={} chunks={}",
                        text.chars().count(),
                        detect_language(&text),
                        job.total
                    )
                }
                Err(active) => {
                    set_notice(
                        dir,
                        format!(
                            "ترجمة سابقة ما زالت جارية (القطعة {} من {})؛ انتظرها أو ألغِها أولًا. لم يُرسل النص الجديد ولم يختلط بها.",
                            active.next + 1,
                            active.total
                        ),
                    );
                    format!(
                        "TRANSLATE_SERVICE_BUSY next={} total={}",
                        active.next, active.total
                    )
                }
            }
        }
        ("translate", "cancel-service") => {
            clear_translate_job(dir);
            set_notice(dir, "أُلغيت الترجمة الجارية؛ أي قطع متأخرة منها ستُرفض.");
            "TRANSLATE_SERVICE_CANCELLED".into()
        }
        ("news", "add-feed") => {
            let url = p.get("url").cloned().unwrap_or_default();
            let url = normalize_http_url_scheme(&url);
            if !valid_http_url(&url) {
                set_notice(
                    dir,
                    "رابط خلاصة غير صالح (http/https فقط، بلا بيانات مستخدم وبلا مسافات).",
                );
                return "NEWS_FEED_REJECTED".into();
            }
            let mut feeds = load_feeds(dir);
            if feeds.iter().any(|f| f.url == url) {
                set_notice(dir, "المصدر موجود أصلًا.");
                return "NEWS_FEED_EXISTS".into();
            }
            feeds.push(NewsFeed {
                url,
                title: p.get("title").cloned().unwrap_or_default(),
            });
            let n = feeds.len();
            save_feeds(dir, &feeds);
            set_notice(dir, "أُضيف المصدر. حدّثه لجلب أخباره.");
            format!("NEWS_FEED_ADDED feeds={n}")
        }
        ("news", "confirm-discovered") => {
            let pending = load_feeds_file(dir, "news-pending.txt");
            // مصدر الاكتشاف محفوظ مع المعلّق: إعادة فحص
            // الداخلي عند التأكيد الجماعي نفسه (REV3-05)،
            // فمعلّق مزروع/قديم لا يمر بضغطة واحدة.
            let source = read_file(dir, "news-pending-source.txt");
            let mut feeds = load_feeds(dir);
            let mut added = 0;
            let mut rejected = 0;
            for f in pending {
                if discovered_url_allowed(source.trim(), &f.url)
                    && !feeds.iter().any(|x| x.url == f.url)
                {
                    feeds.push(f);
                    added += 1;
                } else if !feeds.iter().any(|x| x.url == f.url) {
                    rejected += 1;
                }
            }
            save_feeds(dir, &feeds);
            save_feeds_file(dir, "news-pending.txt", &[]);
            write_file(dir, "news-pending-source.txt", "");
            set_notice(
                dir,
                if rejected > 0 {
                    format!("أُضيفت {added} مصادر مؤكدة، ورُفضت {rejected} بعناوين داخلية/غير صالحة.")
                } else {
                    format!("أُضيفت {added} مصادر مؤكدة.")
                },
            );
            format!(
                "NEWS_CONFIRMED added={added} rejected={rejected} feeds={}",
                feeds.len()
            )
        }
        ("news", "discard-discovered") => {
            save_feeds_file(dir, "news-pending.txt", &[]);
            write_file(dir, "news-pending-source.txt", "");
            set_notice(dir, "تجاهلت الخلاصات المكتشفة.");
            "NEWS_PENDING_DISCARDED".into()
        }
        ("news", "remove-feed") => {
            if p.get("confirm").map(String::as_str) != Some("1") {
                return "NEWS_REMOVE_NEEDS_CONFIRM".into();
            }
            let url = p.get("feed").cloned().unwrap_or_default();
            let mut feeds = load_feeds(dir);
            feeds.retain(|f| f.url != url);
            save_feeds(dir, &feeds);
            let mut items = load_items(dir);
            items.retain(|it| it.feed_url != url);
            save_items(dir, &items);
            set_notice(dir, "حُذف المصدر وأخباره المحفوظة.");
            "NEWS_FEED_REMOVED".into()
        }
        ("news", "refresh") => {
            let url = p.get("feed").cloned().unwrap_or_default();
            if !load_feeds(dir).iter().any(|f| f.url == url) {
                set_notice(dir, "مصدر غير معروف.");
                return "NEWS_REFRESH_UNKNOWN_FEED".into();
            }
            set_notice(dir, "جارٍ جلب الخلاصة من مصدرك…");
            "NEWS_REFRESH_START".into()
        }
        ("news", "import-file") => {
            let path = p.get("path").cloned().unwrap_or_default();
            match std::fs::read_to_string(path.trim()) {
                Ok(xml) => {
                    let items = parse_feed(&xml, &format!("file://{}", path.trim()));
                    let (added, total) = merge_items(dir, items);
                    set_notice(
                        dir,
                        format!("استُوردت {added} أخبار جديدة (المجموع {total})."),
                    );
                    format!("NEWS_IMPORTED added={added} total={total}")
                }
                Err(_) => {
                    set_notice(dir, "تعذر قراءة ملف الخلاصة.");
                    "NEWS_IMPORT_FAILED".into()
                }
            }
        }
        ("playlist", "add") => {
            let url = p.get("url").cloned().unwrap_or_default();
            let url = normalize_http_url_scheme(&url);
            if !valid_http_url(&url) {
                set_notice(dir, "رابط وسائط غير صالح: http/https فقط.");
                return "PLAYLIST_ADD_REJECTED".into();
            }
            let Some(kind) = crate::stage7_core::media_kind_for(&url, "") else {
                set_notice(
                    dir,
                    "الرابط ليس ملف وسائط مباشرًا معروفًا (mp4/webm/mp3/m3u8…).",
                );
                return "PLAYLIST_ADD_REJECTED".into();
            };
            let mut items = load_playlist(dir);
            if items.iter().any(|it| it.url == url) {
                set_notice(dir, "العنصر موجود في القائمة.");
                return "PLAYLIST_EXISTS".into();
            }
            let title = p.get("title").cloned().unwrap_or_default();
            items.push(PlaylistItem {
                title: if title.is_empty() { url.clone() } else { title },
                url,
                kind: kind.to_string(),
                page_url: String::new(),
                added_unix: now_unix(),
            });
            let n = items.len();
            save_playlist(dir, &items);
            set_notice(dir, "أُضيف إلى قائمة التشغيل.");
            format!("PLAYLIST_ADDED total={n}")
        }
        ("playlist", "confirm-detected") => {
            let pending = load_playlist_file(dir, "playlist-pending.txt");
            let mut items = load_playlist(dir);
            let mut added = 0;
            let mut rejected = 0;
            for it in pending {
                // إعادة فحص بمصدر الاكتشاف (رابط الصفحة
                // المحفوظ مع العنصر) عند التأكيد نفسه.
                if discovered_url_allowed(&it.page_url, &it.url)
                    && !items.iter().any(|x| x.url == it.url)
                {
                    items.push(it);
                    added += 1;
                } else if !items.iter().any(|x| x.url == it.url) {
                    rejected += 1;
                }
            }
            save_playlist(dir, &items);
            save_playlist_file(dir, "playlist-pending.txt", &[]);
            set_notice(
                dir,
                if rejected > 0 {
                    format!("أُضيفت {added} وسائط مؤكدة، ورُفضت {rejected} بعناوين داخلية/غير صالحة.")
                } else {
                    format!("أُضيفت {added} وسائط مؤكدة.")
                },
            );
            format!(
                "PLAYLIST_CONFIRMED added={added} rejected={rejected} total={}",
                items.len()
            )
        }
        ("playlist", "discard-detected") => {
            save_playlist_file(dir, "playlist-pending.txt", &[]);
            set_notice(dir, "تجاهلت الوسائط المكتشفة.");
            "PLAYLIST_PENDING_DISCARDED".into()
        }
        ("playlist", "remove") => {
            if p.get("confirm").map(String::as_str) != Some("1") {
                return "PLAYLIST_REMOVE_NEEDS_CONFIRM".into();
            }
            let idx: usize = p
                .get("idx")
                .and_then(|v| v.parse().ok())
                .unwrap_or(usize::MAX);
            let mut items = load_playlist(dir);
            if idx < items.len() {
                items.remove(idx);
                save_playlist(dir, &items);
                set_notice(dir, "حُذف العنصر.");
                "PLAYLIST_REMOVED".into()
            } else {
                "PLAYLIST_REMOVE_BAD_IDX".into()
            }
        }
        ("playlist", "move") => {
            let idx: usize = p
                .get("idx")
                .and_then(|v| v.parse().ok())
                .unwrap_or(usize::MAX);
            let mut items = load_playlist(dir);
            let swap = match p.get("dir").map(String::as_str) {
                Some("up") if idx > 0 && idx < items.len() => Some(idx - 1),
                Some("down") if idx + 1 < items.len() => Some(idx + 1),
                _ => None,
            };
            if let Some(other) = swap {
                items.swap(idx, other);
                save_playlist(dir, &items);
                "PLAYLIST_MOVED".into()
            } else {
                "PLAYLIST_MOVE_NOOP".into()
            }
        }
        ("playlist", "clear") => {
            if p.get("confirm").map(String::as_str) != Some("1") {
                return "PLAYLIST_CLEAR_NEEDS_CONFIRM".into();
            }
            save_playlist(dir, &[]);
            set_notice(dir, "مُسحت قائمة التشغيل.");
            "PLAYLIST_CLEARED".into()
        }
        ("leo", "save-config") => {
            let endpoint = p.get("endpoint").cloned().unwrap_or_default();
            if !endpoint.is_empty() && !validate_service_endpoint(&endpoint) {
                set_notice(
                    dir,
                    "رابط خدمة غير صالح: https فقط (أو http لخدمة محلية على جهازك).",
                );
                return "LEO_CONFIG_REJECTED".into();
            }
            config_set(dir, "leo_endpoint", endpoint.trim());
            config_set(
                dir,
                &onyx_rust_services::shell_bridge::endpoint_config_key(
                    onyx_rust_services::ServiceId::Leo,
                ),
                &crate::integration::endpoint_origin(endpoint.trim()).unwrap_or_default(),
            );
            if let Some(m) = p.get("model") {
                config_set(dir, "leo_model", m.trim());
            }
            if let Some(k) = p.get("key") {
                if !k.is_empty() {
                    key_set(dir, "leo_key", k);
                }
            }
            set_notice(dir, "حُفظ ضبط النموذج (المفتاح لا يُعرض).");
            "LEO_CONFIG_SAVED".into()
        }
        ("leo", "clear-key") => {
            if p.get("confirm").map(String::as_str) != Some("1") {
                return "LEO_CLEAR_KEY_NEEDS_CONFIRM".into();
            }
            key_set(dir, "leo_key", "");
            set_notice(dir, "حُذف مفتاح النموذج.");
            "LEO_KEY_CLEARED".into()
        }
        ("leo", "send") => {
            let text = p.get("text").cloned().unwrap_or_default();
            if text.trim().is_empty() {
                return "LEO_SEND_EMPTY".into();
            }
            // TEAM12 فشل مغلق: اتفاق + تفعيل + موافقة +
            // وجهة صالحة غير Brave، كلها منفصلة؛ نقص
            // أيٍّ منها لا إرسال ولا جواب مخترع.
            if let Some(blocker) = leo_send_blocker(dir) {
                let mut chat = load_chat(dir);
                chat.push(("user".into(), text.trim().to_string()));
                chat.push((
                    "system".into(),
                    "لا إرسال بعد: يلزم قبول اتفاق أول استعمال، وتفعيل الخدمة، وموافقتك الصريحة على الإرسال، وضبط وجهة نموذجك واسم النموذج — كلٌّ بقراره المنفصل من صفحة المساعد/الخدمات. لا بوابة مساعد عندنا بعد ولا جواب مخترع.".into(),
                ));
                save_chat(dir, &chat);
                set_notice(dir, "الإرسال محجوب بقرار ناقص — لم يُخترع جواب.");
                return blocker.into();
            }
            let mut chat = load_chat(dir);
            chat.push(("user".into(), text.trim().to_string()));
            save_chat(dir, &chat);
            set_notice(dir, "جارٍ الإرسال لخدمتك المضبوطة…");
            "LEO_SEND_START".into()
        }
        ("leo", "clear") => {
            if p.get("confirm").map(String::as_str) != Some("1") {
                return "LEO_CLEAR_NEEDS_CONFIRM".into();
            }
            save_chat(dir, &[]);
            write_file(dir, "leo-context.txt", "");
            set_notice(dir, "مُسحت المحادثة والسياق.");
            "LEO_CLEARED".into()
        }
        ("sync", "delete-local") => {
            // Reset كما الأصل: مغادرة محلية ومسح
            // إعدادات Sync؛ حذف الحساب الخادمي فعل
            // منفصل يحتاج سلسلة عند مقابلنا (لا خادم
            // منشور ولا بذرة محفوظة هنا) فلا يُدّعى.
            if private {
                set_notice(dir, "المزامنة محظورة من النافذة الخاصة.");
                return "SYNC_PRIVATE_BLOCKED".into();
            }
            if p.get("confirm").map(String::as_str) != Some("1") {
                set_notice(dir, "أكّد مغادرة السلسلة وحذف الإعدادات المحلية أولًا.");
                return "SYNC_DELETE_LOCAL_NEEDS_CONFIRM".into();
            }
            for key in [
                "service_sync_enabled",
                "service_sync_consent",
                "service_sync_endpoint",
                "sync_everything",
            ] {
                config_set(dir, key, "");
            }
            for t in onyx_rust_services::sync::DataType::ALL {
                config_set(dir, &format!("sync_type_{}", t.key()), "");
            }
            set_notice(
                dir,
                "غادرت السلسلة محليًا وحُذفت إعدادات Sync؛ لم يُحذف حساب خادمي (لا خادم منشور عندنا).",
            );
            "SYNC_LOCAL_DELETED".into()
        }
        ("sync", "export") => {
            if private {
                set_notice(dir, "المزامنة محظورة من النافذة الخاصة.");
                return "SYNC_PRIVATE_BLOCKED".into();
            }
            if p.get("confirm").map(String::as_str) != Some("1") {
                set_notice(dir, "أكّد التصدير أولًا.");
                return "SYNC_EXPORT_NEEDS_CONFIRM".into();
            }
            let path = p.get("path").cloned().unwrap_or_default();
            let passphrase = p.get("passphrase").cloned().unwrap_or_default();
            if path.trim().is_empty() {
                set_notice(dir, "حدد مسار ملف التصدير.");
                return "SYNC_EXPORT_NO_PATH".into();
            }
            if passphrase.chars().count() < 12 {
                set_notice(dir, "كلمة سر المزامنة قصيرة: 12 محرفًا على الأقل.");
                return "SYNC_EXPORT_WEAK_PASSPHRASE".into();
            }
            // C6-FIX2-SYNC: الوجود بـlstat لا باتباع رابط؛
            // رابط متدلٍّ مزروع «موجود» فيحتاج overwrite
            // صريحًا، ولا يُستبدل صامتًا.
            if std::fs::symlink_metadata(path.trim()).is_ok()
                && p.get("overwrite").map(String::as_str) != Some("1")
            {
                set_notice(
                    dir,
                    "الملف موجود أصلًا؛ علّم «الكتابة فوق الموجود» إن قصدت استبداله.",
                );
                return "SYNC_EXPORT_EXISTS".into();
            }
            let bookmarks =
                sanitize_sync_section("bookmarks", &read_file(dir, "bookmarks.txt"), false);
            let history = sanitize_sync_section("history", &read_file(dir, "history.txt"), false);
            let playlist =
                sanitize_sync_section("playlist", &read_file(dir, "playlist.txt"), false);
            let feeds =
                sanitize_sync_section("news-feeds", &read_file(dir, "news-feeds.txt"), false);
            let payload = build_sync_payload(&[
                ("bookmarks", &bookmarks),
                ("history", &history),
                ("playlist", &playlist),
                ("news-feeds", &feeds),
            ]);
            match export_sync_bundle(&passphrase, &payload) {
                Ok(bundle) => {
                    let target = Path::new(path.trim());
                    // C6-FIX2-SYNC: لا `fs::write` يتبع رابطًا
                    // مزروعًا في هدف التصدير (هجوم
                    // TEAM6-FINAL-VERIFY: ضحية مُسحت). نفس
                    // كتابة الخزنة: مؤقت عشوائي `create_new`
                    // 0600 في مجلد الهدف ثم rename يستبدل
                    // الرابط نفسه ولا يمس هدفه؛ مجلد أب
                    // جديد يُنشأ 0700، والقائم لا تُغيَّر
                    // صلاحياته.
                    match crate::vault::write_sealed_atomic(target, bundle.as_bytes()) {
                        Ok(()) => {
                            set_notice(dir, "صُدّرت حزمة مزامنة مشفرة. انقلها بنفسك لجهازك الآخر.");
                            format!("SYNC_EXPORTED bytes={}", bundle.len())
                        }
                        Err(_) => {
                            set_notice(dir, "تعذرت كتابة ملف التصدير.");
                            "SYNC_EXPORT_WRITE_FAILED".into()
                        }
                    }
                }
                Err(e) => {
                    set_notice(dir, e);
                    "SYNC_EXPORT_REJECTED".into()
                }
            }
        }
        ("sync", "import") => {
            if private {
                set_notice(dir, "المزامنة محظورة من النافذة الخاصة.");
                return "SYNC_PRIVATE_BLOCKED".into();
            }
            if p.get("confirm").map(String::as_str) != Some("1") {
                set_notice(dir, "أكّد الدمج أولًا.");
                return "SYNC_IMPORT_NEEDS_CONFIRM".into();
            }
            let path = p.get("path").cloned().unwrap_or_default();
            let passphrase = p.get("passphrase").cloned().unwrap_or_default();
            // قراءة آمنة كالخزنة: رابط مزروع أو ملف غير عادي
            // أو فوق 16MiB يُرفض ولا يُتبع لضحيته، مع فحص
            // inode عند الفتح (REVSEC-03 بنمط التصدير).
            let Ok(bundle) = crate::vault::read_sealed_file(Path::new(path.trim())) else {
                set_notice(
                    dir,
                    "تعذر قراءة ملف الحزمة بأمان (رابط/غير عادي/أكبر من 16MiB مرفوض).",
                );
                return "SYNC_IMPORT_READ_FAILED".into();
            };
            match import_sync_bundle(&passphrase, &bundle) {
                Ok(payload) => match merge_sync_payload(dir, &payload) {
                    Ok(counts) => {
                        // حزمة V1 (بلا AAD غرض) أو دورات قديمة:
                        // بعد دمج ناجح تُعاد كتابة الملف نفسه
                        // مختومًا V2 مربوطًا بغرض Sync فورًا
                        // (REVSEC-06)، بنفس الحمولة وكلمة السر،
                        // كتابة ذرية آمنة لا تتبع رابطًا. فشل
                        // إعادة الكتابة يُعلن ولا يُدّعى ترقية.
                        let mut upgrade_note = "";
                        let mut upgrade_log = "";
                        if sync_bundle_needs_upgrade(&bundle) {
                            let rewritten = export_sync_bundle(&passphrase, &payload)
                                .ok()
                                .and_then(|new_bundle| {
                                    crate::vault::write_sealed_atomic(
                                        Path::new(path.trim()),
                                        new_bundle.as_bytes(),
                                    )
                                    .ok()
                                });
                            if rewritten.is_some() {
                                upgrade_note = " وأُعيد ختم ملف الحزمة بالصيغة الحالية V2.";
                                upgrade_log = " upgraded=1";
                            } else {
                                upgrade_note = " تنبيه: تعذرت إعادة ختم ملف الحزمة                                                 بالصيغة الحالية؛ ما زال بالصيغة القديمة.";
                                upgrade_log = " upgraded=0";
                            }
                        }
                        set_notice(
                            dir,
                            format!(
                                "دُمجت الحزمة: إشارات +{}، سجل +{}، قائمة +{}، مصادر +{}.{upgrade_note}",
                                counts.0, counts.1, counts.2, counts.3
                            ),
                        );
                        format!(
                            "SYNC_IMPORTED bookmarks={} history={} playlist={} feeds={}{upgrade_log}",
                            counts.0, counts.1, counts.2, counts.3
                        )
                    }
                    Err(e) => {
                        set_notice(dir, format!("رُفضت الحزمة ولم يُدمج منها شيء: {e}"));
                        "SYNC_IMPORT_REJECTED".into()
                    }
                },
                Err(e) => {
                    set_notice(dir, e);
                    "SYNC_IMPORT_REJECTED".into()
                }
            }
        }
        ("sync", "validate-qr") => {
            if private {
                set_notice(dir, "المزامنة محظورة من النافذة الخاصة.");
                return "SYNC_PRIVATE_BLOCKED".into();
            }
            // البذرة في ملف يختاره المستخدم، لا في رابط
            // فعل أبدًا؛ تُقرأ للتحقق فقط ولا تُحفظ/تُعرض.
            let path = p.get("path").cloned().unwrap_or_default();
            // قراءة بلا اتباع رابط (بذرة سلسلة في الملف):
            // lstat+inode كالخزنة، وحد 64KiB على المقروء
            // نفسه لا على metadata منفصلة تسبق القراءة.
            let Ok(json) = crate::vault::read_sealed_file(Path::new(path.trim())) else {
                set_notice(dir, "تعذر قراءة ملف بيانات QR بأمان.");
                return "SYNC_QR_READ_FAILED".into();
            };
            if json.len() > 64 * 1024 {
                set_notice(dir, "ملف بيانات QR أكبر من حد التحقق (64KiB).");
                return "SYNC_QR_TOO_LARGE".into();
            }
            let (code, valid) = validate_sync_qr_data(json.trim());
            set_notice(
                dir,
                if valid {
                    "بيانات QR صالحة الصيغة والإصدار وغير منتهية. هذا تحقق محلي فقط: لا انضمام لسلسلة ولا خادم مزامنة عندنا بعد."
                } else {
                    "بيانات QR غير صالحة للانضمام (صيغة/إصدار/انتهاء). لم يُحفظ منها شيء."
                },
            );
            format!("SYNC_QR_VALIDATED result={code} valid={}", u8::from(valid))
        }
        ("tor", "check-local") => match local_tor_listening() {
            Some(port) => {
                set_notice(dir, format!(
                    "تشخيص فقط: شيء يستمع على 127.0.0.1:{port} (قد يكون Tor المحلي). هذا لا يفعّل تصفح Tor في ONYX RUST."
                ));
                format!("TOR_LOCAL_LISTENING port={port}")
            }
            None => {
                set_notice(
                    dir,
                    "تشخيص فقط: لا شيء يستمع على 9050/9150. تصفح Tor غير متاح هنا أصلًا.",
                );
                "TOR_LOCAL_NOT_LISTENING".into()
            }
        },
        _ => format!("STAGE7_UNKNOWN_ACTION page={page} action={action}"),
    }
}

/// سطر يحمل رابط فعل داخلي (بأي تنكر ترميز) لا يدخل
/// حزمة مزامنة ولا يخرج منها: رابط فعل قد يحمل كلمة
/// سر مزامنة/مفتاح خدمة/نصًا في query، والحزمة
/// المشفرة لا مبرر لنقل سر لبروفايل آخر ولا لإعادة
/// حفظه أصلًا. الفحص بعد فك ترميز محدود متكرر حتى
/// لا يمر `onyx%253A%252F%252Fsync%253Fpassphrase%253D`.
fn line_has_internal_secret(line: &str) -> bool {
    percent_decode_bounded(line)
        .to_ascii_lowercase()
        .contains("onyx://")
}

/// تنقية قسم مزامنة قبل التصدير وبعد فك الاستيراد:
/// أسطر الأفعال الداخلية تُحذف، روابط الإشارات/السجل
/// http/https فقط بلا اعتماد وبلا بارامترات أسرار،
/// وروابط Playlist/الأخبار بفحص الإضافة ورابط صفحة
/// بلا query. `external` (استيراد حزمة من خارج هذا
/// البروفايل) يضيف حجب العناوين الداخلية لما سيُجلب/
/// يُشغَّل (REV3-23)؛ تصدير المستخدم لعنصره المحلي
/// اليدوي يبقى ممكنًا لكن استيراده في بروفايل آخر
/// سيرفضه، وهذا معلن في وثيقة الفريق.
fn sanitize_sync_section(name: &str, content: &str, external: bool) -> String {
    let mut out: Vec<String> = Vec::new();
    for line in content.lines() {
        if line.is_empty() || line_has_internal_secret(line) {
            continue;
        }
        match name {
            "playlist" => {
                let p: Vec<&str> = line.split('\t').collect();
                if p.len() < 5 {
                    continue;
                }
                let url = unesc_field(p[1]);
                if !valid_http_url(&url) || (external && !discovered_url_allowed("", &url)) {
                    continue;
                }
                let kind = unesc_field(p[2]);
                let kind = if matches!(kind.as_str(), "video" | "audio" | "stream") {
                    kind
                } else if let Some(k) = crate::stage7_core::media_kind_for(&url, "") {
                    k.to_string()
                } else {
                    continue;
                };
                out.push(format!(
                    "{}\t{}\t{}\t{}\t{}",
                    p[0],
                    p[1],
                    esc_field(&kind),
                    esc_field(&sanitize_page_url(&unesc_field(p[3]))),
                    p[4]
                ));
            }
            "news-feeds" => {
                let url = unesc_field(line.split('\t').next().unwrap_or(""));
                if valid_http_url(&url) && (!external || discovered_url_allowed("", &url)) {
                    out.push(line.to_string());
                }
            }
            "bookmarks" => {
                // صيغة الإشارات: عنوان \t رابط \t مجلد \t وقت
                let p: Vec<&str> = line.split('\t').collect();
                if p.len() < 2 {
                    continue;
                }
                let url = strip_secret_query_params(&normalize_http_url_scheme(p[1]));
                if valid_http_url(&url) {
                    let mut fields: Vec<String> = p.iter().map(|f| f.to_string()).collect();
                    fields[1] = url;
                    out.push(fields.join("\t"));
                }
            }
            "history" => {
                // صيغة السجل: رابط \t عنوان \t وقت (أو
                // وقت \t رابط \t عنوان في ملفات قديمة؛
                // الرابط هو الحقل http/https أينما كان).
                let p: Vec<&str> = line.split('\t').collect();
                let Some(url_idx) = p.iter().position(|f| {
                    let lower = f.to_ascii_lowercase();
                    lower.starts_with("http://") || lower.starts_with("https://")
                }) else {
                    continue;
                };
                let url = strip_secret_query_params(&normalize_http_url_scheme(p[url_idx]));
                if valid_http_url(&url) {
                    let mut fields: Vec<String> = p.iter().map(|f| f.to_string()).collect();
                    fields[url_idx] = url;
                    out.push(fields.join("\t"));
                }
            }
            _ => {}
        }
    }
    if out.is_empty() {
        String::new()
    } else {
        format!("{}\n", out.join("\n"))
    }
}

fn merge_sync_payload(dir: &Path, payload: &str) -> Result<(usize, usize, usize, usize), String> {
    let mut counts = (0, 0, 0, 0);
    // حمولة مقطوعة/مكررة/بقسم غير مسموح ترفض كلها
    // قبل أي دمج، لا دمج جزئي يبدو ناجحًا.
    for (name, content) in parse_sync_payload(payload)? {
        let content = sanitize_sync_section(&name, &content, true);
        match name.as_str() {
            "bookmarks" => {
                let mut store = BookmarkStore::parse(&read_file(dir, "bookmarks.txt"));
                for b in BookmarkStore::parse(&content).items {
                    if store.add(b) {
                        counts.0 += 1;
                    }
                }
                write_file(dir, "bookmarks.txt", &store.serialize());
            }
            "history" => {
                // TEAM7-INTEGRATION: تحميل حالي ووارد مقصوصان
                // باحتفاظ البروفايل عبر LinkRuntime، لا خام.
                let mut store = crate::integration::load_history_retained(dir);
                for r in crate::integration::prune_history_records(&content, dir) {
                    if !store
                        .records
                        .iter()
                        .any(|x| x.url == r.url && x.visited_unix == r.visited_unix)
                    {
                        store.records.push(r);
                        counts.1 += 1;
                    }
                }
                store.records.sort_by_key(|r| r.visited_unix);
                write_file(dir, "history.txt", &store.serialize());
            }
            "playlist" => {
                let mut items = load_playlist(dir);
                // محتوى القسم بصيغة playlist.txt نفسها
                let tmp_items: Vec<PlaylistItem> = content
                    .lines()
                    .filter_map(|l| {
                        let p: Vec<&str> = l.split('\t').collect();
                        if p.len() < 5 {
                            return None;
                        }
                        Some(PlaylistItem {
                            title: unesc_field(p[0]),
                            url: unesc_field(p[1]),
                            kind: unesc_field(p[2]),
                            page_url: unesc_field(p[3]),
                            added_unix: p[4].parse().unwrap_or(0),
                        })
                    })
                    .collect();
                for it in tmp_items {
                    if discovered_url_allowed("", &it.url) && !items.iter().any(|x| x.url == it.url)
                    {
                        items.push(it);
                        counts.2 += 1;
                    }
                }
                save_playlist(dir, &items);
            }
            "news-feeds" => {
                let mut feeds = load_feeds(dir);
                for line in content.lines() {
                    let mut p = line.split('\t');
                    let url = unesc_field(p.next().unwrap_or(""));
                    let title = unesc_field(p.next().unwrap_or(""));
                    if discovered_url_allowed("", &url) && !feeds.iter().any(|f| f.url == url) {
                        feeds.push(NewsFeed { url, title });
                        counts.3 += 1;
                    }
                }
                save_feeds(dir, &feeds);
            }
            _ => {}
        }
    }
    Ok(counts)
}

// ---------- مواصفة جلب للمضيف ----------

/// مواصفة طلب شبكة للمضيف أو فارغ إن لا طلب. لا تُسجَّل.
pub fn fetch_spec(page: &str, dir: &Path, query: &str) -> String {
    // ازدواج حاكم/سر أو بارامتر سر في query الجلب: لا طلب
    // شبكة أصلًا، فلا يُرسل مفتاح محفوظ بفعل ملتبس.
    if has_ambiguous_duplicate(query) || has_secret_param(query) {
        return String::new();
    }
    let p = parse_query(query);
    let action = p.get("action").map(String::as_str).unwrap_or("");
    let spec =
        match (page, action) {
            ("news", "refresh") => {
                let url = p.get("feed").cloned().unwrap_or_default();
                // مصدر في القائمة فقط؛ عنوان داخلي هنا
                // إما أضافه المستخدم بيده لخدمته المحلية
                // أو مرّ بفحص الاكتشاف بمصدره. إعادة
                // التوجيه لعنوان داخلي حدّ مضيف موثق.
                if !load_feeds(dir).iter().any(|f| f.url == url) {
                    None
                } else {
                    Some(crate::stage7_core::FetchSpec {
                        method: "GET".into(),
                        url,
                        headers: vec![
                        (
                            "Accept".into(),
                            "application/rss+xml, application/atom+xml, application/xml, text/xml"
                                .into(),
                        ),
                        ("User-Agent".into(), "ONYX-RUST/0.1 (local RSS reader)".into()),
                    ],
                        body: String::new(),
                    })
                }
            }
            ("translate", "service") => {
                let text = read_file(dir, "translate-pending.txt");
                if text.trim().is_empty() {
                    return String::new();
                }
                // هوية المهمة (REV3-06): مواصفة تُبنى مرة
                // واحدة لمهمة واحدة؛ استدعاء ثانٍ (نافذة
                // أخرى/ضغطة مكررة) لا يعيد إرسال القطع،
                // ونص معلّق تغيّر أثناء مهمة لا يُرسل فوقها.
                let total = chunk_text(&text, 4500).len().max(1);
                let fingerprint = translate_job_fingerprint(&text, total);
                let mut job = match load_translate_job(dir) {
                    Some(job) => job,
                    None => match start_translate_job(dir, &text) {
                        Ok(job) => job,
                        Err(_) => return String::new(),
                    },
                };
                if job.fingerprint != fingerprint || job.total != total {
                    set_notice(dir, "ترجمة سابقة ما زالت جارية؛ لم يُرسل النص الجديد فوقها.");
                    return String::new();
                }
                if job.dispatched {
                    return String::new();
                }
                let target = {
                    let t = config_get(dir, "translate_target");
                    if t.is_empty() {
                        "ar".into()
                    } else {
                        t
                    }
                };
                let detected = detect_language(&text);
                let source = if detected == "und" { "auto" } else { detected };
                // S7-02/S7-15: منطق النواة نفسه — كل القطع
                // متسلسلة، وتجاوز حد مواصفة FFI خطأ معلن
                // للمستخدم لا مواصفة مقطوعة ولا صمت.
                match build_translate_fetch_spec(
                    &config_get(dir, "translate_endpoint"),
                    &key_get(dir, "translate_key"),
                    source,
                    &target,
                    &text,
                ) {
                    Ok(spec) => {
                        job.dispatched = true;
                        job.updated_unix = now_unix();
                        save_translate_job(dir, &job);
                        return spec;
                    }
                    Err(e) => {
                        clear_translate_job(dir);
                        set_notice(
                            dir,
                            format!("تعذر تجهيز طلب الترجمة كاملًا ({e:?})؛ لم يُرسل نص ناقص."),
                        );
                        None
                    }
                }
            }
            ("leo", "send") => {
                // نفس بوابة الفعل (TEAM12): جلب بلا اتفاق/
                // تفعيل/موافقة/وجهة صالحة = لا مواصفة أصلًا.
                if leo_send_blocker(dir).is_some() {
                    return String::new();
                }
                let mut messages: Vec<(String, String)> = vec![(
                    "system".into(),
                    "أنت مساعد داخل متصفح ONYX RUST. أجب بلغة المستخدم وبوضوح.".into(),
                )];
                if p.get("use_context").map(String::as_str) == Some("1") {
                    let context = read_file(dir, "leo-context.txt");
                    if !context.is_empty() {
                        messages.push((
                            "system".into(),
                            format!(
                                "سياق صفحة يتصفحها المستخدم:\n{}",
                                context.chars().take(12000).collect::<String>()
                            ),
                        ));
                    }
                }
                let chat = load_chat(dir);
                let start = chat.len().saturating_sub(20);
                for (role, text) in &chat[start..] {
                    if role == "user" || role == "assistant" {
                        messages.push((role.clone(), text.clone()));
                    }
                }
                build_chat_request(
                    &config_get(dir, "leo_endpoint"),
                    &config_get(dir, "leo_model"),
                    &key_get(dir, "leo_key"),
                    &messages,
                )
            }
            _ => None,
        };
    spec.map(|s| s.serialize()).unwrap_or_default()
}

// ---------- استقبال نتائج استخراج/جلب من المضيف ----------

/// `kind`: reader|playlist-detect|translate-page|leo-context|
/// news-discover|news-feed|translate-service|leo-service.
/// `meta` query فيها url/title/feed/status. السجل أعداد فقط.
pub fn ingest(kind: &str, dir: &Path, meta: &str, body: &str) -> String {
    let p = parse_query(meta);
    let url = p.get("url").cloned().unwrap_or_default();
    let title = p.get("title").cloned().unwrap_or_default();
    let status: i64 = p.get("status").and_then(|v| v.parse().ok()).unwrap_or(0);
    if p.get("truncated").map(String::as_str) == Some("1")
        && matches!(kind, "news-feed" | "translate-service" | "leo-service")
    {
        if kind == "translate-service" {
            // اقتطاع قطعة متأخرة من مهمة ملغاة لا يقتل
            // المهمة الحالية؛ اقتطاع قطعتها المتوقعة
            // ينهيها صراحة بلا نتيجة ناقصة.
            let chunk: usize = p
                .get("chunk")
                .and_then(|v| v.parse().ok())
                .unwrap_or(usize::MAX);
            let total: usize = p.get("total").and_then(|v| v.parse().ok()).unwrap_or(0);
            match load_translate_job(dir) {
                Some(job) if job.total == total && job.next == chunk => {
                    clear_translate_job(dir);
                }
                _ => {
                    return format!(
                        "TRANSLATE_SERVICE_STALE chunk={chunk} total={total} truncated=1"
                    );
                }
            }
        }
        set_notice(dir, "رد الخدمة تجاوز حد الجلب وقُطع؛ لم يُحلَّل جزئيًا.");
        return format!("STAGE7_FETCH_TRUNCATED kind={kind}");
    }
    match kind {
        "reader" => {
            let article = extract_article(body, &url);
            let readable = article.is_readable();
            let log = format!(
                "READER_EXTRACTED blocks={} words={} readable={} hint={}",
                article.blocks.len(),
                article.word_count,
                readable as u8,
                url_looks_readable_hint(&url) as u8
            );
            save_article(dir, &article);
            set_notice(
                dir,
                if readable {
                    "استُخرج المقال لوضع القراءة."
                } else {
                    "استُخرج نص الصفحة لكنه قصير؛ قد لا يكون مقالًا."
                },
            );
            log
        }
        "playlist-detect" => {
            // S7-08: المكتشف بانتظار تأكيد المستخدم في الصفحة،
            // لا إضافة تلقائية.
            let found = detect_media(body, &url, &title);
            let items = load_playlist(dir);
            let mut pending: Vec<PlaylistItem> = Vec::new();
            for mut it in found {
                if discovered_url_allowed(&url, &it.url)
                    && !items.iter().any(|x| x.url == it.url)
                    && !pending.iter().any(|x: &PlaylistItem| x.url == it.url)
                {
                    it.added_unix = now_unix();
                    pending.push(it);
                }
            }
            let n = pending.len();
            save_playlist_file(dir, "playlist-pending.txt", &pending);
            set_notice(
                dir,
                format!("وُجدت {n} وسائط بانتظار تأكيدك في صفحة Playlist؛ لم تُضف بعد."),
            );
            format!("PLAYLIST_DETECTED pending={n}")
        }
        "translate-page" => {
            let article = extract_article(body, &url);
            let text = if article.blocks.is_empty() {
                html_to_text(body)
            } else {
                article.plain_text()
            };
            let total_chars = text.chars().count();
            let text: String = text.chars().take(20000).collect();
            // نص جديد يلغي مهمة جارية حتى لا تكتب
            // نتيجتها فوقه، ولا إرسال تلقائي أبدًا
            // (بوابة كريت translate بافتراضيات الأصل).
            clear_translate_job(dir);
            let log = format!(
                "TRANSLATE_PAGE_TEXT chars={} total={total_chars} lang={} auto={}",
                text.chars().count(),
                detect_language(&text),
                auto_translate_enabled_by_default() as u8
            );
            write_file(dir, "translate-pending.txt", &text);
            set_notice(
                dir,
                if total_chars > 20000 {
                    format!("استُخرج نص الصفحة للترجمة مع حد معلن: أول 20000 من {total_chars} محرف.")
                } else {
                    "استُخرج نص الصفحة للترجمة.".into()
                },
            );
            log
        }
        "leo-context" => {
            let article = extract_article(body, &url);
            let text = if article.blocks.is_empty() {
                html_to_text(body)
            } else {
                format!("{}\n{}", article.title, article.plain_text())
            };
            let text: String = text.chars().take(12000).collect();
            let log = format!("LEO_CONTEXT chars={}", text.chars().count());
            write_file(dir, "leo-context.txt", &text);
            set_notice(
                dir,
                "حُفظ سياق الصفحة للمساعد (محليًا؛ لا يُرسل إلا بطلبك لخدمتك).",
            );
            log
        }
        "news-discover" => {
            // S7-08: تأكيد قبل الإضافة؛ وروابط داخلية/غير صالحة تُرفض.
            let found = discover_feed_urls(body, &url);
            let feeds = load_feeds(dir);
            let mut pending: Vec<NewsFeed> = Vec::new();
            for feed_url in found {
                if discovered_url_allowed(&url, &feed_url)
                    && !feeds.iter().any(|f| f.url == feed_url)
                    && !pending.iter().any(|f: &NewsFeed| f.url == feed_url)
                {
                    pending.push(NewsFeed {
                        url: feed_url,
                        title: title.clone(),
                    });
                }
            }
            let n = pending.len();
            save_feeds_file(dir, "news-pending.txt", &pending);
            // مصدر الاكتشاف (بلا query/اعتماد) لإعادة
            // فحص الداخلي عند التأكيد الجماعي.
            write_file(dir, "news-pending-source.txt", &sanitize_page_url(&url));
            set_notice(
                dir,
                format!("اكتُشفت {n} خلاصات بانتظار تأكيدك في صفحة الأخبار؛ لم تُضف بعد."),
            );
            format!("NEWS_DISCOVERED pending={n}")
        }
        "news-feed" => {
            let feed_url = p.get("feed").cloned().unwrap_or_default();
            if !(200..300).contains(&status) {
                set_notice(dir, format!("فشل جلب الخلاصة (حالة {status})."));
                return format!("NEWS_FETCH_FAILED status={status}");
            }
            let items = parse_feed(body, &feed_url);
            let parsed = items.len();
            let (added, total) = merge_items(dir, items);
            set_notice(
                dir,
                format!("حُدّث المصدر: {parsed} خبرًا في الخلاصة، {added} جديد (المجموع {total})."),
            );
            format!("NEWS_FETCHED parsed={parsed} added={added} total={total} status={status}")
        }
        "translate-service" => {
            let chunk: usize = p
                .get("chunk")
                .and_then(|v| v.parse().ok())
                .unwrap_or(usize::MAX);
            let total: usize = p.get("total").and_then(|v| v.parse().ok()).unwrap_or(0);
            // هوية المهمة أولًا (REV3-06): قطعة بلا مهمة
            // نشطة، أو بمجموع/فهرس لا يطابق المتوقع
            // التالي، قطعة متأخرة/مختلطة تُرفض بلا مساس
            // بالمهمة الحالية ولا قطعها ولا نتيجتها.
            let Some(mut job) = load_translate_job(dir) else {
                return format!("TRANSLATE_SERVICE_STALE chunk={chunk} total={total}");
            };
            if job.total != total || job.next != chunk {
                return format!(
                    "TRANSLATE_SERVICE_STALE chunk={chunk} total={total} expected={} job_total={}",
                    job.next, job.total
                );
            }
            if !(200..300).contains(&status) {
                set_notice(dir, format!("فشلت خدمة الترجمة (حالة {status}) في القطعة {} من {total}؛ لم تُعرض نتيجة ناقصة كاملة.", chunk + 1));
                clear_translate_job(dir);
                return format!(
                    "TRANSLATE_SERVICE_FAILED status={status} chunk={chunk} total={total}"
                );
            }
            match parse_translate_response(body) {
                Some(text) => {
                    // القطع المحفوظة بهوية مهمتها؛ قطع
                    // مهمة أخرى/صيغة قديمة لا تُعدّ أبدًا.
                    let mut parts: Vec<(usize, String)> = read_file(dir, "translate-parts.txt")
                        .lines()
                        .filter_map(|l| {
                            let mut fields = l.splitn(3, '\t');
                            let part_job: u64 = fields.next()?.parse().ok()?;
                            if part_job != job.id {
                                return None;
                            }
                            Some((fields.next()?.parse().ok()?, unesc_field(fields.next()?)))
                        })
                        .collect();
                    parts.push((chunk, text));
                    if chunk + 1 < total {
                        parts.sort_by_key(|(i, _)| *i);
                        let saved: String = parts
                            .iter()
                            .map(|(i, t)| format!("{}\t{i}\t{}\n", job.id, esc_field(t)))
                            .collect();
                        write_file(dir, "translate-parts.txt", &saved);
                        job.next = chunk + 1;
                        job.updated_unix = now_unix();
                        save_translate_job(dir, &job);
                        return format!(
                            "TRANSLATE_SERVICE_CHUNK got={} total={total}",
                            parts.len()
                        );
                    }
                    match merge_translate_chunks(total, &parts) {
                        Ok(joined) => {
                            let log = format!(
                                "TRANSLATE_SERVICE ok=1 chars={} chunks={total}",
                                joined.chars().count()
                            );
                            write_file(dir, "translate-result.txt", &joined);
                            clear_translate_job(dir);
                            set_notice(
                                dir,
                                if total > 1 {
                                    format!("وصلت الترجمة كاملة من خدمتك ({total} قطع).")
                                } else {
                                    "وصلت الترجمة من خدمتك.".into()
                                },
                            );
                            log
                        }
                        Err(e) => {
                            clear_translate_job(dir);
                            set_notice(dir, "قطع الترجمة غير متسقة؛ لم تُعرض نتيجة ناقصة كاملة.");
                            format!(
                                "TRANSLATE_SERVICE_BAD_CHUNK chunk={chunk} total={total} err={e:?}"
                            )
                        }
                    }
                }
                None => {
                    clear_translate_job(dir);
                    set_notice(dir, "رد خدمة الترجمة بصيغة غير مفهومة.");
                    "TRANSLATE_SERVICE_BAD_RESPONSE".into()
                }
            }
        }
        "leo-service" => {
            if !(200..300).contains(&status) {
                let mut chat = load_chat(dir);
                chat.push((
                    "system".into(),
                    format!("فشل الاتصال بخدمتك (حالة {status}). لم يُخترع جواب."),
                ));
                save_chat(dir, &chat);
                return format!("LEO_SERVICE_FAILED status={status}");
            }
            match parse_chat_response(body) {
                Some(text) => {
                    let log = format!("LEO_SERVICE ok=1 chars={}", text.chars().count());
                    let mut chat = load_chat(dir);
                    chat.push(("assistant".into(), text));
                    save_chat(dir, &chat);
                    write_file(dir, "leo-context.txt", "");
                    set_notice(dir, "وصل جواب خدمتك؛ ومُسح سياق الصفحة المحفوظ بعد الإرسال.");
                    log
                }
                None => {
                    let mut chat = load_chat(dir);
                    chat.push((
                        "system".into(),
                        "رد خدمتك بصيغة غير مفهومة (ليست OpenAI-compatible).".into(),
                    ));
                    save_chat(dir, &chat);
                    "LEO_SERVICE_BAD_RESPONSE".into()
                }
            }
        }
        _ => format!("STAGE7_INGEST_UNKNOWN kind={kind}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmpdir(name: &str) -> std::path::PathBuf {
        let dir =
            std::env::temp_dir().join(format!("onyx-stage7-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn services_page_shows_sixteen_explicit_gates() {
        // TF-10: بلا قرارات صريحة الكل مطفأ بقرار ولو
        // ضُبطت وجهة؛ التفعيل وحده بلا موافقة =
        // NeedsConsent؛ والموافقة الصريحة فوقهما =
        // ReadyLocal لوجهة محلية. وجهة Brave مرفوضة.
        let dir = tmpdir("services");
        let html = render_page("services", &dir, "");
        assert_eq!(html.matches("البوابة:").count(), 15);
        assert!(html.contains("مطفأة بقرار"));
        assert!(html.contains("لا خادم منشور"));
        assert!(html.contains("تفعيل بقراري"));
        assert!(html.contains("أوافق صراحة"));
        assert!(!html.contains("ReadyLocal"));
        config_set(&dir, "translate_endpoint", "https://translate.brave.com");
        config_set(&dir, "leo_endpoint", "http://localhost:9");
        // وجهة وحدها لا تفعّل ولا توافق.
        let html = render_page("services", &dir, "");
        assert!(!html.contains("ReadyLocal"), "{html}");
        assert_eq!(
            handle_action("services", &dir, "action=enable&service=assistant"),
            "SERVICES_NEEDS_CONFIRM"
        );
        assert_eq!(
            handle_action(
                "services",
                &dir,
                "action=enable&service=assistant&confirm=1"
            ),
            "SERVICES_DECISION service=assistant enabled=1 consent=0 gate=NeedsOwnService"
        );
        let html = render_page("services", &dir, "");
        assert!(html.contains("تحتاج موافقتك الصريحة"), "{html}");
        assert!(!html.contains("ReadyLocal"));
        assert_eq!(
            handle_action(
                "services",
                &dir,
                "action=consent&service=assistant&confirm=1"
            ),
            "SERVICES_DECISION service=assistant enabled=1 consent=1 gate=ReadyLocal"
        );
        let html = render_page("services", &dir, "");
        assert!(html.contains("ReadyLocal"));
        assert!(html.contains("سحب الموافقة"));
        // سحب الموافقة يرجع NeedsConsent، والتعطيل يطفئ.
        assert!(
            handle_action("services", &dir, "action=revoke-consent&service=assistant")
                .contains("consent=0")
        );
        assert!(render_page("services", &dir, "").contains("تحتاج موافقتك الصريحة"));
        assert!(
            handle_action("services", &dir, "action=disable&service=assistant")
                .contains("enabled=0")
        );
        assert!(!render_page("services", &dir, "").contains("ReadyLocal"));
        // مفتاح غريب وخاصة مرفوضان بلا كتابة قرار.
        assert_eq!(
            handle_action("services", &dir, "action=enable&service=nope&confirm=1"),
            "SERVICES_UNKNOWN_SERVICE"
        );
        assert_eq!(
            handle_action(
                "services",
                &dir,
                "action=enable&service=sync&confirm=1&private=1"
            ),
            "SERVICES_PRIVATE_BLOCKED"
        );
        assert_eq!(config_get(&dir, "service_sync_enabled"), "");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn team12_sync_p3a_brave_defaults_live_pages() {
        // TEAM12 (تصحيح 06:27): Sync مطفأ افتراضيًا
        // ولا يبدأ إلا بقرار، وP3A مفعّل افتراضيًا
        // كما Brave Browser بلا موافقة ثانية، ولا
        // إرسال لأيٍّ منهما بلا وجهة مقابلنا.
        let dir = tmpdir("team12-sync-p3a");
        let sync = render_page("services", &dir, "service=sync");
        assert!(sync.contains("إعدادات المزامنة كما الأصل"), "{sync}");
        assert!(sync.contains("مطفأة (افتراضي الأصل)"));
        assert!(sync.contains("sync_type_") || sync.contains("value=bookmarks"));
        assert!(sync.contains("لا خادم مزامنة منشور"));
        assert!(!sync.contains("أوافق صراحة على الإرسال"));
        let p3a = render_page("services", &dir, "service=p3a");
        assert!(p3a.contains("جمع البيانات كما الأصل"), "{p3a}");
        assert!(p3a.contains("افتراضي Brave Browser مفعّل"));
        assert!(p3a.contains("onyx.tabs.open_count"));
        assert!(p3a.contains("لا مجمّع منشور"));
        // بروفايل جديد: إقرار الإشعار بافتراضي
        // first_run كما الأصل، لا «غير مقرّ به».
        assert!(p3a.contains("إشعار P3A مقرّ به"), "{p3a}");
        assert!(!p3a.contains("أوافق صراحة على الإرسال"));
        // بوابة النموذج: P3A مفعّل بلا وجهة = غير
        // مهيأ لا مطفأ؛ Sync مطفأ بقرار.
        let models = crate::integration::page_models_for_dir(&dir);
        let gate = |key: &str| models.iter().find(|m| m.service.key() == key).unwrap().gate;
        assert_eq!(gate("p3a"), onyx_rust_services::Gate::NotConfigured);
        assert_eq!(gate("sync"), onyx_rust_services::Gate::DisabledByDecision);
        // أنواع Sync و«كل شيء» بتأكيد، وخاصة/فاسد مرفوضة.
        let log = handle_action(
            "services",
            &dir,
            "action=set-sync-type&service=sync&type=bookmarks&value=1&confirm=1",
        );
        assert!(log.contains("SERVICES_CONFIG"), "{log}");
        assert_eq!(config_get(&dir, "sync_type_bookmarks"), "1");
        assert_eq!(
            handle_action(
                "services",
                &dir,
                "action=set-sync-type&service=sync&type=nope&value=1&confirm=1"
            ),
            "SERVICES_UNKNOWN_ACTION"
        );
        assert_eq!(
            handle_action(
                "services",
                &dir,
                "action=set-sync-everything&service=sync&value=1&confirm=1&private=1"
            ),
            "SERVICES_PRIVATE_BLOCKED"
        );
        assert_eq!(config_get(&dir, "sync_everything"), "");
        // نبض الاستعمال وإقرار الإشعار وحذف P3A المحلي.
        handle_action(
            "services",
            &dir,
            "action=set-stats-ping&service=p3a&value=0&confirm=1",
        );
        assert_eq!(config_get(&dir, "service_p3a_stats_ping"), "0");
        handle_action(
            "services",
            &dir,
            "action=ack-p3a-notice&service=p3a&confirm=1",
        );
        assert_eq!(config_get(&dir, "service_p3a_notice_ack"), "1");
        let log = handle_action(
            "services",
            &dir,
            "action=delete-p3a-local&service=p3a&confirm=1",
        );
        assert!(log.contains("enabled=0"), "{log}");
        assert_eq!(config_get(&dir, "service_p3a_enabled"), "0");
        // الحذف يكتب إقرارًا "0" صريحًا فلا يعود
        // افتراضي first_run صامتًا.
        assert_eq!(config_get(&dir, "service_p3a_notice_ack"), "0");
        // Reset Sync المحلي يمسح التفعيل والأنواع والوجهة.
        handle_action("services", &dir, "action=enable&service=sync&confirm=1");
        assert_eq!(
            handle_action("sync", &dir, "action=delete-local"),
            "SYNC_DELETE_LOCAL_NEEDS_CONFIRM"
        );
        assert_eq!(
            handle_action("sync", &dir, "action=delete-local&confirm=1"),
            "SYNC_LOCAL_DELETED"
        );
        assert_eq!(config_get(&dir, "service_sync_enabled"), "");
        assert_eq!(config_get(&dir, "sync_type_bookmarks"), "");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn team10_page_model_and_sixteen_endpoints_live_pages() {
        // TEAM10: PageModel ووجهات الخمس عشرة موصلة
        // بصفحات shell الحية: قائمة + تفصيل لكل خدمة
        // داخل onyx://services + بطاقة نموذج في كل
        // صفحة مخصصة قائمة. ضبط وجهة لا يفعّل ولا
        // يوافق، وBrave/فاسد/خاصة/مجهول مرفوضة.
        let dir = tmpdir("team10-pagemodel");
        let keys = [
            "sync",
            "translate",
            "assistant",
            "news",
            "search",
            "account",
            "talk",
            "updates",
            "p3a",
            "web-discovery",
            "psst",
            "email-aliases",
            "tor",
            "rewards",
            "ads",
        ];
        let html = render_page("services", &dir, "");
        assert_eq!(html.matches("البوابة:").count(), 15);
        for key in keys {
            assert!(
                html.contains(&format!("onyx://services?service={key}")),
                "detail link {key}"
            );
            let detail = render_page("services", &dir, &format!("service={key}"));
            assert!(
                detail.contains("name=endpoint"),
                "endpoint form {key}: {detail}"
            );
            assert!(detail.contains("حفظ الوجهة بقراري"), "{key}");
            assert!(detail.contains("جاهزية الخادم:"), "{key}");
            assert!(detail.contains("الوضع المحلي:"), "{key}");
            assert!(detail.contains("إعدادات الخدمة"), "{key}");
            assert!(detail.contains("class='gate "), "{key}");
            // ضبط وجهة محلية لكل خدمة بتأكيد صريح:
            // تُحفظ ولا تصنع تفعيلًا ولا موافقة.
            let log = handle_action(
                "services",
                &dir,
                &format!(
                    "action=set-endpoint&service={key}&confirm=1&endpoint=http%3A%2F%2F127.0.0.1%3A8443"
                ),
            );
            // TEAM12: P3A مفعّل افتراضيًا كما الأصل،
            // فوجّهة مضبوطة صراحة تجعله ReadyLocal
            // بلا موافقة ثانية؛ البقية مطفأة بلا قرار.
            if key == "p3a" {
                assert!(
                    log.contains("gate=ReadyLocal") && log.contains("enabled=1 consent=1"),
                    "{key}: {log}"
                );
            } else {
                assert!(
                    log.contains("gate=DisabledByDecision") && log.contains("enabled=0 consent=0"),
                    "{key}: {log}"
                );
            }
            assert_eq!(
                config_get(
                    &dir,
                    &onyx_rust_services::shell_bridge::endpoint_config_key(
                        onyx_rust_services::shell_bridge::service_from_key(key).unwrap()
                    )
                ),
                "http://127.0.0.1:8443",
                "{key}"
            );
        }
        // تفعيل+موافقة صريحان فوق الوجهة = ReadyLocal
        // في التفصيل والقائمة وملخص التكامل معًا.
        // Sync/P3A بلا موافقة ثانية كما الأصل:
        // التفعيل وحده يكفي فوق الوجهة.
        for key in keys {
            let log = handle_action(
                "services",
                &dir,
                &format!("action=enable&service={key}&confirm=1"),
            );
            let log = if matches!(key, "sync" | "p3a") {
                log
            } else {
                handle_action(
                    "services",
                    &dir,
                    &format!("action=consent&service={key}&confirm=1"),
                )
            };
            assert!(log.contains("gate=ReadyLocal"), "{key}: {log}");
        }
        let models = crate::integration::page_models_for_dir(&dir);
        assert_eq!(models.len(), 15);
        assert!(models.iter().all(|m| m.server_ready));
        // فعل أساسي مفعّل فقط حيث هدف + جاهزية:
        // البحث له صفحة، والحساب بلا هدف يبقى معطّلًا
        // بسببه رغم جاهزية الخادم.
        let search = models
            .iter()
            .find(|m| m.service == onyx_rust_services::ServiceId::Search)
            .unwrap();
        assert!(search.primary_enabled);
        let account = models
            .iter()
            .find(|m| m.service == onyx_rust_services::ServiceId::Account)
            .unwrap();
        assert!(!account.primary_enabled && account.blocker_ar.is_some());
        let detail = render_page("services", &dir, "service=account");
        assert!(detail.contains("لا صفحة مخصصة لهذه الخدمة بعد"), "{detail}");
        // وجهة Brave/بمسار/باعتماد/بلا تأكيد/خاصة/
        // مجهولة: رفض بلا كتابة فوق القائمة.
        for (query, want) in [
            (
                "action=set-endpoint&service=sync&confirm=1&endpoint=https%3A%2F%2Fsync.brave.com",
                "SERVICES_ENDPOINT_REJECTED",
            ),
            (
                "action=set-endpoint&service=sync&confirm=1&endpoint=https%3A%2F%2Fexample.com%2Fpath",
                "SERVICES_ENDPOINT_REJECTED",
            ),
            (
                "action=set-endpoint&service=sync&confirm=1&endpoint=https%3A%2F%2Fuser%3Apass%40example.com",
                "SERVICES_ENDPOINT_REJECTED",
            ),
            (
                "action=set-endpoint&service=sync&endpoint=https%3A%2F%2Fexample.com",
                "SERVICES_NEEDS_CONFIRM",
            ),
            (
                "action=set-endpoint&service=sync&confirm=1&private=1&endpoint=https%3A%2F%2Fexample.com",
                "SERVICES_PRIVATE_BLOCKED",
            ),
            (
                "action=set-endpoint&service=nope&confirm=1&endpoint=https%3A%2F%2Fexample.com",
                "SERVICES_UNKNOWN_SERVICE",
            ),
        ] {
            assert!(handle_action("services", &dir, query).contains(want), "{query}");
            assert_eq!(config_get(&dir, "service_sync_endpoint"), "http://127.0.0.1:8443");
        }
        // قيمة مزروعة فاسدة لا تُعاد طباعتها في الصفحة.
        config_set(
            &dir,
            "service_ads_endpoint",
            "https://user:planted-secret@example.com",
        );
        let detail = render_page("services", &dir, "service=ads");
        assert!(!detail.contains("planted-secret"), "{detail}");
        assert!(detail.contains("مرفوضة"), "{detail}");
        // مسح الوجهة يرجع غير مهيأة ولو القراران قائمان.
        let log = handle_action(
            "services",
            &dir,
            "action=clear-endpoint&service=ads&confirm=1",
        );
        assert!(log.contains("gate=NeedsOwnService"), "{log}");
        assert_eq!(config_get(&dir, "service_ads_endpoint"), "");
        // عائقا الأخبار/المساعد المحليان يُحسمان
        // بقرار صريح من صفحة التفصيل لا بالاستنتاج.
        let news = page_model_for(&dir, onyx_rust_services::ServiceId::News).unwrap();
        assert!(!news.local_ready && news.blocker_ar.is_some());
        assert!(handle_action(
            "services",
            &dir,
            "action=local-opt-in&service=news&confirm=1"
        )
        .starts_with("SERVICES_CONFIG"));
        assert!(
            page_model_for(&dir, onyx_rust_services::ServiceId::News)
                .unwrap()
                .local_ready
        );
        let leo = page_model_for(&dir, onyx_rust_services::ServiceId::Leo).unwrap();
        assert!(!leo.local_ready && leo.blocker_ar.is_some());
        handle_action(
            "services",
            &dir,
            "action=accept-agreement&service=assistant&confirm=1",
        );
        assert!(
            page_model_for(&dir, onyx_rust_services::ServiceId::Leo)
                .unwrap()
                .local_ready
        );
        // بطاقة النموذج حية في الصفحات المخصصة السبع.
        for page in [
            "sync",
            "translate",
            "leo",
            "news",
            "search",
            "tor",
            "rewards",
        ] {
            let html = render_page(page, &dir, "");
            assert!(html.contains("البوابة:"), "{page}");
            assert!(html.contains("onyx://services?service="), "{page}: {html}");
        }
        // مجهول التفصيل صريح بلا نموذج تهيئة.
        let html = render_page("services", &dir, "service=nope");
        assert!(html.contains("خدمة غير معروفة") && !html.contains("name=endpoint"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn news_playlist_leo_local_flow() {
        let dir = tmpdir("flow");
        assert!(handle_action(
            "news",
            &dir,
            "action=add-feed&url=https%3A%2F%2Fexample.com%2Ffeed.xml&title=x"
        )
        .starts_with("NEWS_FEED_ADDED"));
        let log = ingest(
            "news-feed",
            &dir,
            "feed=https%3A%2F%2Fexample.com%2Ffeed.xml&status=200",
            "<rss><channel><item><title>خبر</title><link>https://example.com/1</link></item></channel></rss>",
        );
        assert!(log.contains("added=1"), "{log}");
        assert!(render_page("news", &dir, "").contains("خبر"));
        // المساعد بلا قرارات: بوابة مغلقة، لا جواب مخترع
        // (TEAM12: اتفاق أولًا، ثم بعد القرارات كلها
        // تظهر بوابة الوجهة).
        let log = handle_action("leo", &dir, "action=send&text=hello");
        assert_eq!(log, "LEO_SEND_AGREEMENT_REQUIRED");
        config_set(&dir, "service_assistant_agreement", "1");
        config_set(&dir, "service_assistant_enabled", "1");
        config_set(&dir, "service_assistant_consent", "1");
        let log = handle_action("leo", &dir, "action=send&text=hello");
        assert_eq!(log, "LEO_SEND_NO_ENDPOINT");
        assert!(fetch_spec("leo", &dir, "action=send").is_empty());
        assert!(render_page("leo", &dir, "").contains("لا جواب"));
        // Playlist
        assert!(handle_action(
            "playlist",
            &dir,
            "action=add&url=https%3A%2F%2Fexample.com%2Fv.mp4&title=v"
        )
        .starts_with("PLAYLIST_ADDED"));
        assert!(render_page("playlist", &dir, "play=0").contains("<video"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn sync_export_import_merge_and_private_block() {
        let a = tmpdir("sync-a");
        let b = tmpdir("sync-b");
        write_file(&a, "bookmarks.txt", "موقع\thttps://example.com\t\t1\n");
        let bundle_path = a.join("bundle.txt");
        let q = format!(
            "action=export&confirm=1&path={}&passphrase=passphrase-123",
            url_encode(&bundle_path.to_string_lossy())
        );
        assert!(handle_action_body("sync", &a, &q).starts_with("SYNC_EXPORTED"));
        let bundle = std::fs::read_to_string(&bundle_path).unwrap();
        assert!(!bundle.contains("example.com"));
        let q = format!(
            "action=import&confirm=1&path={}&passphrase=passphrase-123",
            url_encode(&bundle_path.to_string_lossy())
        );
        assert!(handle_action_body("sync", &b, &q).contains("bookmarks=1"));
        assert!(read_file(&b, "bookmarks.txt").contains("example.com"));
        assert_eq!(
            handle_action_body("sync", &b, "action=export&confirm=1&private=1"),
            "SYNC_PRIVATE_BLOCKED"
        );
        let _ = std::fs::remove_dir_all(&a);
        let _ = std::fs::remove_dir_all(&b);
    }

    /// هجوم C6-FIX2-SYNC (إعادة هجوم TEAM6-FINAL-VERIFY):
    /// هدف تصدير رابط مزروع لضحية مع `overwrite=1` كان
    /// يمسح الضحية بـ`fs::write`، وملف المفاتيح كان
    /// بمؤقت متوقع. الآن: الضحايا سليمة حرفيًا، الوجهات
    /// ملفات حقيقية 0600، والمؤقت المتوقع لا يُلمس.
    #[cfg(unix)]
    #[test]
    fn fix2_sync_export_and_keys_planted_symlink_attack() {
        use std::os::unix::fs::{symlink, PermissionsExt};
        let dir = tmpdir("fix2-sync");
        let outside = tmpdir("fix2-sync-outside");
        let mode = |p: &Path| std::fs::symlink_metadata(p).unwrap().permissions().mode() & 0o777;
        let export_q = |target: &Path, overwrite: bool| {
            format!(
                "action=export&confirm=1&path={}&passphrase=passphrase-123{}",
                url_encode(&target.to_string_lossy()),
                if overwrite { "&overwrite=1" } else { "" }
            )
        };

        // 1) هدف رابط لضحية قائمة: بلا overwrite رفض
        // والرابط والضحية كما هما؛ معه تصدير يستبدل
        // الرابط نفسه ولا يمس الضحية.
        let victim = outside.join("victim.txt");
        std::fs::write(&victim, "VICTIM-ORIGINAL").unwrap();
        let target = dir.join("bundle.txt");
        symlink(&victim, &target).unwrap();
        assert_eq!(
            handle_action_body("sync", &dir, &export_q(&target, false)),
            "SYNC_EXPORT_EXISTS"
        );
        assert!(std::fs::symlink_metadata(&target)
            .unwrap()
            .file_type()
            .is_symlink());
        let log = handle_action_body("sync", &dir, &export_q(&target, true));
        assert!(log.starts_with("SYNC_EXPORTED"), "{log}");
        assert_eq!(std::fs::read_to_string(&victim).unwrap(), "VICTIM-ORIGINAL");
        let meta = std::fs::symlink_metadata(&target).unwrap();
        assert!(meta.is_file() && !meta.file_type().is_symlink());
        assert_eq!(mode(&target), 0o600);
        assert!(std::fs::read_to_string(&target)
            .unwrap()
            .starts_with("ONYX-SYNC-1"));

        // 2) رابط متدلٍّ: موجود بـlstat فلا استبدال صامت
        // بلا overwrite.
        let dangling = dir.join("dangling.txt");
        symlink(outside.join("no-such-victim.txt"), &dangling).unwrap();
        assert_eq!(
            handle_action_body("sync", &dir, &export_q(&dangling, false)),
            "SYNC_EXPORT_EXISTS"
        );
        assert!(std::fs::symlink_metadata(&dangling)
            .unwrap()
            .file_type()
            .is_symlink());
        assert!(!outside.join("no-such-victim.txt").exists());

        // 3) مجلد أب جديد: يُنشأ 0700 والملف 0600.
        let nested = dir.join("new-parent").join("bundle.txt");
        let log = handle_action_body("sync", &dir, &export_q(&nested, false));
        assert!(log.starts_with("SYNC_EXPORTED"), "{log}");
        assert_eq!(mode(&dir.join("new-parent")), 0o700);
        assert_eq!(mode(&nested), 0o600);

        // 4) مفاتيح: رابطان مزروعان في الوجهة والمؤقت
        // المتوقع القديم معًا؛ الضحيتان سليمتان، الوجهة
        // ملف حقيقي 0600 بالمفتاح فقط، والمؤقت المتوقع
        // لم يُستعمل ولا حُذف.
        let keys_victim = outside.join("keys-victim.txt");
        let tmp_victim = outside.join("tmp-victim.txt");
        std::fs::write(&keys_victim, "leo_key=victim-key\nVICTIM-ORIGINAL\n").unwrap();
        std::fs::write(&tmp_victim, "VICTIM-ORIGINAL").unwrap();
        symlink(&keys_victim, dir.join("stage7-keys.txt")).unwrap();
        symlink(&tmp_victim, dir.join("stage7-keys.txt.tmp")).unwrap();
        // القراءة نفسها لا تتبع الرابط: لا مفتاح من الضحية.
        assert!(key_get(&dir, "leo_key").is_empty());
        key_set(&dir, "leo_key", "secret-xyz");
        assert_eq!(
            std::fs::read_to_string(&keys_victim).unwrap(),
            "leo_key=victim-key\nVICTIM-ORIGINAL\n"
        );
        assert_eq!(
            std::fs::read_to_string(&tmp_victim).unwrap(),
            "VICTIM-ORIGINAL"
        );
        let keys_path = dir.join("stage7-keys.txt");
        let meta = std::fs::symlink_metadata(&keys_path).unwrap();
        assert!(meta.is_file() && !meta.file_type().is_symlink());
        assert_eq!(mode(&keys_path), 0o600);
        assert_eq!(key_get(&dir, "leo_key"), "secret-xyz");
        assert!(!std::fs::read_to_string(&keys_path)
            .unwrap()
            .contains("VICTIM"));
        assert!(std::fs::symlink_metadata(dir.join("stage7-keys.txt.tmp"))
            .unwrap()
            .file_type()
            .is_symlink());

        // 5) لا بقايا مؤقت عشوائي بعد النجاح.
        for entry in std::fs::read_dir(&dir).unwrap() {
            let name = entry.unwrap().file_name().to_string_lossy().into_owned();
            assert!(!name.contains(".tmp-"), "leftover temp {name}");
        }
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&outside);
    }

    #[test]
    fn s7_fixes_chunk_pending_notice_key_sync() {
        let dir = tmpdir("s7fix");
        let other = tmpdir("s7fix-other");
        // ترجمة طويلة: مواصفات متعددة لا اقتطاع (S7-02)
        handle_action_body(
            "translate",
            &dir,
            "action=save-config&endpoint=http%3A%2F%2F127.0.0.1%3A5000%2Ftranslate&target=ar&key=secret-key-1",
        );
        let long = "word ".repeat(4000);
        write_file(&dir, "translate-pending.txt", &long);
        let spec = fetch_spec("translate", &dir, "action=service");
        let total = spec.matches("===\n").count() + 1;
        assert!(total >= 3, "chunks in spec: {total}");
        // إعادة طلب المواصفة لا تعيد إرسال المهمة نفسها.
        assert!(fetch_spec("translate", &dir, "action=service").is_empty());
        // دمج قطع مرتبة بهوية المهمة وعددها الفعلي
        for i in 0..total {
            let log = ingest(
                "translate-service",
                &dir,
                &format!("status=200&chunk={i}&total={total}"),
                &format!("{{\"translatedText\":\"part{i}\"}}"),
            );
            if i + 1 < total {
                assert!(log.contains("CHUNK"), "{log}");
            } else {
                assert!(log.contains(&format!("chunks={total}")), "{log}");
            }
        }
        let result = read_file(&dir, "translate-result.txt");
        assert!(result.contains("part0") && result.contains(&format!("part{}", total - 1)));
        // اكتشاف بانتظار تأكيد (S7-08)
        let log = ingest(
            "playlist-detect",
            &dir,
            "url=https%3A%2F%2Fexample.com%2Fp&title=p",
            "<video src=\"https://example.com/v.mp4\"></video>",
        );
        assert!(log.contains("pending=1"), "{log}");
        assert!(load_playlist(&dir).is_empty());
        assert!(render_page("playlist", &dir, "").contains("بانتظار تأكيدك"));
        assert!(handle_action("playlist", &dir, "action=confirm-detected").contains("added=1"));
        assert_eq!(load_playlist(&dir).len(), 1);
        // javascript media rejected
        assert_eq!(
            handle_action(
                "playlist",
                &dir,
                "action=add&url=javascript%3Aalert(1)%2F%2Fx.mp4"
            ),
            "PLAYLIST_ADD_REJECTED"
        );
        // NOTICE معزول لكل مجلد (S7-06)
        set_notice(&dir, "notice-for-dir-only");
        assert!(!render_page("news", &other, "").contains("notice-for-dir-only"));
        assert!(render_page("news", &dir, "").contains("notice-for-dir-only"));
        // حذف مفتاح + صلاحيات (S7-05)
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(dir.join("stage7-keys.txt"))
                .unwrap()
                .permissions()
                .mode()
                & 0o777;
            assert_eq!(mode, 0o600);
        }
        assert_eq!(
            handle_action("translate", &dir, "action=clear-key&confirm=1"),
            "TRANSLATE_KEY_CLEARED"
        );
        assert!(key_get(&dir, "translate_key").is_empty());
        // مزامنة: كلمة قصيرة وكتابة فوق موجود (S7-11)
        let bundle = dir.join("b.txt");
        std::fs::write(&bundle, "old").unwrap();
        let q = format!(
            "action=export&confirm=1&path={}&passphrase=short",
            url_encode(&bundle.to_string_lossy())
        );
        assert_eq!(
            handle_action_body("sync", &dir, &q),
            "SYNC_EXPORT_WEAK_PASSPHRASE"
        );
        let q = format!(
            "action=export&confirm=1&path={}&passphrase=passphrase-123",
            url_encode(&bundle.to_string_lossy())
        );
        assert_eq!(handle_action_body("sync", &dir, &q), "SYNC_EXPORT_EXISTS");
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&other);
    }

    #[test]
    fn reader_ingest_and_translate_glossary() {
        let dir = tmpdir("reader");
        let html = "<html><title>مقال</title><body><article>\
            <p>فقرة طويلة أولى في المقال تشرح الفكرة الأساسية بوضوح كافٍ للقارئ هنا اليوم وتضيف سياقًا مهمًا يساعد على فهم الموضوع من جوانبه المختلفة كلها دون إطالة مملة أو حشو زائد.</p>\
            <p>فقرة طويلة ثانية تضيف تفاصيل وأمثلة عملية تدعم الفكرة وتوضحها أكثر للقارئ وتربطها بتجارب يومية يعرفها جيدًا حتى تصبح المعلومة قريبة وسهلة التطبيق في حياته.</p>\
            <p>فقرة طويلة ثالثة تختم المقال بخلاصة عملية يمكن تطبيقها مباشرة بعد القراءة وتترك القارئ بصورة كاملة وواضحة عن الفكرة وخطوات تنفيذها بهدوء وثقة.</p>\
            </article></body></html>";
        let log = ingest("reader", &dir, "url=https%3A%2F%2Fexample.com%2Fa", html);
        assert!(log.contains("readable=1"), "{log}");
        assert!(render_page("reader", &dir, "").contains("فقرة طويلة أولى"));
        let log = handle_action("translate", &dir, "action=glossary&text=hello+world");
        assert!(log.contains("matched=2"), "{log}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn conf3_translate_merge_sync_and_playlist_leaks() {
        let dir = tmpdir("conf3");
        // S7-02/REV3-06: قطعة بلا مهمة نشطة أو خارج
        // تسلسلها لا تصنع نتيجة كاملة ولا تمس القديمة،
        // وإلغاء المهمة يمسح قطعها.
        write_file(&dir, "translate-result.txt", "old-result");
        let log = ingest(
            "translate-service",
            &dir,
            "status=200&chunk=5&total=2",
            "{\"translatedText\":\"part5\"}",
        );
        assert!(log.contains("STALE"), "{log}");
        assert_eq!(read_file(&dir, "translate-result.txt"), "old-result");
        handle_action_body(
            "translate",
            &dir,
            "action=save-config&endpoint=http%3A%2F%2F127.0.0.1%3A9%2Ft&target=ar",
        );
        let long = "word ".repeat(2000);
        write_file(&dir, "translate-pending.txt", &long);
        let spec = fetch_spec("translate", &dir, "action=service");
        let total = spec.matches("===\n").count() + 1;
        assert!(total >= 2, "chunks: {total}");
        let log = ingest(
            "translate-service",
            &dir,
            &format!("status=200&chunk=0&total={total}"),
            "{\"translatedText\":\"part0\"}",
        );
        assert!(log.contains("CHUNK got=1"), "{log}");
        // بدء ثانية أثناء الأولى مرفوض بانشغال صريح.
        let log = handle_action("translate", &dir, "action=service&text=hello");
        assert!(log.contains("TRANSLATE_SERVICE_BUSY"), "{log}");
        assert_eq!(read_file(&dir, "translate-pending.txt"), long);
        // إلغاء يمسح القطع، وقطعة متأخرة بعده تُرفض.
        assert_eq!(
            handle_action("translate", &dir, "action=cancel-service"),
            "TRANSLATE_SERVICE_CANCELLED"
        );
        assert!(read_file(&dir, "translate-parts.txt").is_empty());
        let log = ingest(
            "translate-service",
            &dir,
            &format!("status=200&chunk=1&total={total}"),
            "{\"translatedText\":\"late\"}",
        );
        assert!(log.contains("STALE"), "{log}");
        assert_eq!(read_file(&dir, "translate-result.txt"), "old-result");
        let log = handle_action("translate", &dir, "action=service&text=hello");
        assert!(log.contains("TRANSLATE_SERVICE_START"), "{log}");
        assert!(read_file(&dir, "translate-parts.txt").is_empty());
        handle_action("translate", &dir, "action=cancel-service");
        // معاينة 4000 كما هي تعني النص الكامل، وأي تعديل
        // يعني نص الخانة فقط.
        let long = "word ".repeat(2000);
        write_file(&dir, "translate-pending.txt", &long);
        let preview: String = long.chars().take(4000).collect();
        assert_eq!(effective_translate_text(&dir, &preview), long);
        assert_eq!(effective_translate_text(&dir, "edited"), "edited");
        assert_eq!(read_file(&dir, "translate-pending.txt"), "edited");
        // Playlist/أخبار مزروعة ببيانات اعتماد لا تُحمَّل.
        write_file(
            &dir,
            "playlist.txt",
            "bad\thttps://user:pass@example.com/v.mp4\tvideo\thttps://example.com/w?token=s\t1\n\
             good\thttps://example.com/a.mp3\tbogus\thttps://u:p@example.com/w?token=s\t2\n",
        );
        let items = load_playlist(&dir);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].kind, "audio");
        assert_eq!(items[0].page_url, "https://example.com/w");
        assert!(!render_page("playlist", &dir, "play=0").contains("pass"));
        write_file(
            &dir,
            "news-feeds.txt",
            "https://user:pass@example.com/feed.xml\tbad\nhttps://example.com/feed.xml\tgood\n",
        );
        assert_eq!(load_feeds(&dir).len(), 1);
        // مزامنة: سر فعل داخلي في السجل وروابط اعتماد في
        // Playlist لا يدخلان الحزمة ولا يخرجان منها.
        // طوابع حديثة: سجل 1970 يُقصّ باحتفاظ 90 يومًا
        // عند استيراد المزامنة (TEAM7-INTEGRATION).
        write_file(
            &dir,
            "history.txt",
            &format!(
                "{0}\thttps://example.com\tموقع\n{0}\tonyx://sync?action=export&passphrase=topsecret12\tمزامنة\n",
                now_unix()
            ),
        );
        write_file(&dir, "bookmarks.txt", "موقع\thttps://example.com\t\t1\n");
        let bundle_path = dir.join("bundle.txt");
        let q = format!(
            "action=export&confirm=1&path={}&passphrase=passphrase-123",
            url_encode(&bundle_path.to_string_lossy())
        );
        assert!(handle_action_body("sync", &dir, &q).starts_with("SYNC_EXPORTED"));
        let other = tmpdir("conf3-other");
        let q = format!(
            "action=import&confirm=1&path={}&passphrase=passphrase-123",
            url_encode(&bundle_path.to_string_lossy())
        );
        assert!(handle_action_body("sync", &other, &q).starts_with("SYNC_IMPORTED"));
        assert!(!read_file(&other, "history.txt").contains("topsecret12"));
        assert!(!read_file(&other, "playlist.txt").contains("pass"));
        assert!(read_file(&other, "history.txt").contains("example.com"));
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&other);
    }

    #[test]
    fn c6s7_discovered_internal_sync_secrets_and_qr() {
        let dir = tmpdir("c6s7");
        // اكتشاف من صفحة عامة: داخلي لا يُعرض للتأكيد،
        // وعام يُعرض؛ وتأكيد جماعي لمعلّق مزروع يرفضه.
        let log = ingest(
            "news-discover",
            &dir,
            "url=https%3A%2F%2Fexample.com%2Fnews&title=n",
            "<link rel=\"alternate\" type=\"application/rss+xml\" href=\"http://127.0.0.1:9/feed.xml\">\
             <link rel=\"alternate\" type=\"application/atom+xml\" href=\"/atom.xml\">",
        );
        assert!(log.contains("pending=1"), "{log}");
        assert!(!render_page("news", &dir, "").contains("127.0.0.1"));
        write_file(
            &dir,
            "news-pending.txt",
            "http://192.168.1.1/feed.xml\tplanted\nhttps://example.com/atom.xml\tok\n",
        );
        let log = handle_action("news", &dir, "action=confirm-discovered");
        assert!(
            log.contains("added=1") && log.contains("rejected=1"),
            "{log}"
        );
        assert_eq!(load_feeds(&dir).len(), 1);
        let log = ingest(
            "playlist-detect",
            &dir,
            "url=https%3A%2F%2Fexample.com%2Fwatch&title=w",
            "<video src=\"http://169.254.169.254/v.mp4\"></video><video src=\"/ok.mp4\"></video>",
        );
        assert!(log.contains("pending=1"), "{log}");
        // إضافة يدوية محلية تبقى مشروعة (خدمة المستخدم).
        assert!(handle_action(
            "playlist",
            &dir,
            "action=add&url=http%3A%2F%2F127.0.0.1%3A9%2Flocal.mp4&title=local"
        )
        .starts_with("PLAYLIST_ADDED"));
        // مزامنة: سر متنكر الترميز وبارامترات أسرار
        // وعناوين داخلية خارجية لا تعبر الاستيراد.
        write_file(
            &dir,
            "history.txt",
            &format!(
                "{0}\thttps://example.com/a?token=secret&x=1\tموقع\n{0}\tonyx%253A%252F%252Fsync%253Faction%253Dexport%2526passphrase%253Dtopsecret12\tمزامنة\n",
                now_unix()
            ),
        );
        write_file(
            &dir,
            "bookmarks.txt",
            "موقع\thttps://example.com/b?api_key=secret&y=2\t\t1\n",
        );
        write_file(
            &dir,
            "playlist.txt",
            "bad\thttp://127.0.0.1:9/v.mp4\tvideo\thttps://example.com/w\t1\n\
             good\thttps://example.com/a.mp3\taudio\thttps://example.com/w\t2\n",
        );
        write_file(
            &dir,
            "news-feeds.txt",
            "http://10.0.0.5/feed.xml\tbad\nhttps://example.com/feed.xml\tgood\n",
        );
        let bundle_path = dir.join("bundle.txt");
        let q = format!(
            "action=export&confirm=1&path={}&passphrase=passphrase-123",
            url_encode(&bundle_path.to_string_lossy())
        );
        let log = handle_action_body("sync", &dir, &q);
        assert!(log.starts_with("SYNC_EXPORTED"), "{log}");
        assert!(!log.contains("passphrase-123"));
        let other = tmpdir("c6s7-other");
        let q = format!(
            "action=import&confirm=1&path={}&passphrase=passphrase-123",
            url_encode(&bundle_path.to_string_lossy())
        );
        let log = handle_action_body("sync", &other, &q);
        assert!(log.starts_with("SYNC_IMPORTED"), "{log}");
        let history = read_file(&other, "history.txt");
        assert!(history.contains("example.com/a?x=1"), "{history}");
        assert!(!history.contains("secret") && !history.contains("topsecret12"));
        let bookmarks = read_file(&other, "bookmarks.txt");
        assert!(bookmarks.contains("example.com/b?y=2"), "{bookmarks}");
        assert!(!bookmarks.contains("secret"));
        let playlist = read_file(&other, "playlist.txt");
        assert!(!playlist.contains("127.0.0.1") && playlist.contains("a.mp3"));
        let feeds = read_file(&other, "news-feeds.txt");
        assert!(!feeds.contains("10.0.0.5") && feeds.contains("example.com/feed.xml"));
        // تحقق QR بمسار ملف: بذرة لا تظهر في سجل/صفحة.
        let not_after = now_unix() + 600;
        let seed = "cd".repeat(32);
        let qr_path = dir.join("qr.json");
        std::fs::write(
            &qr_path,
            format!(
                "{{\"version\":\"2\",\"sync_code_hex\":\"{seed}\",\"not_after\":\"{not_after}\"}}"
            ),
        )
        .unwrap();
        let q = format!(
            "action=validate-qr&path={}",
            url_encode(&qr_path.to_string_lossy())
        );
        let log = handle_action("sync", &dir, &q);
        assert!(log.contains("result=valid"), "{log}");
        assert!(!log.contains(&seed));
        assert!(!render_page("sync", &dir, "").contains(&seed));
        // تفضيلات قراءة قديمة تُقرأ، والجديدة بمفتاح الأصل.
        write_file(&dir, "stage7.txt", "reader_font=22\n");
        assert!(render_page("reader", &dir, "").contains("value=22"));
        handle_action(
            "reader",
            &dir,
            "action=set-prefs&font=20&width=800&theme=light",
        );
        let config = read_file(&dir, "stage7.txt");
        assert!(
            config.contains("brave.speedreader.font_size=20"),
            "{config}"
        );
        assert!(config.contains("brave.speedreader.theme=light"), "{config}");
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&other);
    }

    #[test]
    fn s7_01_03_player_markup_and_secrets_not_rendered() {
        let dir = tmpdir("s70103");
        // S7-01: مشغل صوت وفيديو بـautoplay/preload ورابط
        // وسائط http كما هو (المضيف يعرضه من أصل file:).
        handle_action(
            "playlist",
            &dir,
            "action=add&url=http%3A%2F%2F127.0.0.1%3A9%2Fv.webm&title=v",
        );
        handle_action(
            "playlist",
            &dir,
            "action=add&url=http%3A%2F%2F127.0.0.1%3A9%2Fa.mp3&title=a",
        );
        let page = render_page("playlist", &dir, "play=0");
        assert!(page.contains("<video id=onyx-player controls autoplay preload=auto"));
        assert!(page.contains("src=\"http://127.0.0.1:9/v.webm\""));
        let page = render_page("playlist", &dir, "play=1");
        assert!(page.contains("<audio id=onyx-player controls autoplay preload=auto"));
        assert!(page.contains("src=\"http://127.0.0.1:9/a.mp3\""));
        // S7-03: مفاتيح محفوظة لا تُرسم في أي صفحة أبدًا،
        // وسجل الفعل لا يحمل السر.
        let log = handle_action_body(
            "leo",
            &dir,
            "action=save-config&endpoint=http%3A%2F%2F127.0.0.1%3A9%2Fv1&model=m&key=leo-secret-xyz",
        );
        assert!(!log.contains("leo-secret-xyz"), "{log}");
        assert!(!render_page("leo", &dir, "").contains("leo-secret-xyz"));
        let log = handle_action_body(
            "translate",
            &dir,
            "action=save-config&endpoint=http%3A%2F%2F127.0.0.1%3A9%2Ft&target=ar&key=tr-secret-xyz",
        );
        assert!(!log.contains("tr-secret-xyz"), "{log}");
        assert!(!render_page("translate", &dir, "").contains("tr-secret-xyz"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn c6_fix_s67_secret_forms_post_only() {
        let dir = tmpdir("fix-s67");
        // النماذج: ضبط الترجمة/المساعد وتصدير/استيراد Sync
        // POST؛ النص/الرسالة/تحقق QR بلا سر اعتماد GET.
        let html = render_page("translate", &dir, "");
        assert_eq!(html.matches("method=post").count(), 1, "{html}");
        assert!(html.contains("<form method=post action=\"onyx://translate\">"));
        let html = render_page("leo", &dir, "");
        assert_eq!(html.matches("method=post").count(), 1, "{html}");
        assert!(html.contains("<form method=post action=\"onyx://leo\">"));
        let html = render_page("sync", &dir, "");
        assert_eq!(html.matches("method=post").count(), 2, "{html}");
        // SOAKR-08 + TEAM12: نماذج GET بلا سر: تفعيل
        // خدمة، «كل شيء»، أنواع المزامنة الأحد عشر،
        // Reset، وتحقق QR؛ أي نموذج GET يحمل حقل سر
        // (passphrase/key) فشل أمني (الحلقة أدناه).
        assert_eq!(html.matches("method=get").count(), 15, "{html}");
        for form in html.split("<form").skip(1) {
            if form.contains("method=get") {
                let body = form.split("</form>").next().unwrap_or("");
                assert!(
                    !body.contains("name=passphrase") && !body.contains("name=key"),
                    "GET form carries secret field: {body}"
                );
            }
        }
        // GET بكل التنكرات: مفتاح/فعل مرمّز، ازدواج فعل،
        // سر مع فعل آخر، وضبط بلا مفتاح أصلًا — رفض مغلق
        // ولا مفتاح يُحفظ ولا ضبط يُكتب ولا حزمة تُصدَّر.
        let bundle = dir.join("bundle.txt");
        let bundle_q = url_encode(&bundle.to_string_lossy());
        for (page, q) in [
            (
                "leo",
                "action=save-config&endpoint=http%3A%2F%2F127.0.0.1%3A9%2Fv1&model=m&key=leo-secret-1"
                    .to_string(),
            ),
            (
                "leo",
                "action=save-config&endpoint=http%3A%2F%2F127.0.0.1%3A9%2Fv1&model=m&%6bey=leo-secret-1"
                    .to_string(),
            ),
            (
                "translate",
                "action=save-config&endpoint=http%3A%2F%2F127.0.0.1%3A9%2Ft&target=ar&key=tr-secret-1"
                    .to_string(),
            ),
            (
                "translate",
                "action=save-config&endpoint=http%3A%2F%2F127.0.0.1%3A9%2Ft&target=ar"
                    .to_string(),
            ),
            (
                "translate",
                "action=glossary&action=save-config&key=tr-secret-1".to_string(),
            ),
            ("leo", "action=send&text=hi&key=leo-secret-1".to_string()),
            (
                "sync",
                format!(
                    "action=export&confirm=1&path={bundle_q}&passphrase=passphrase-123"
                ),
            ),
            (
                "sync",
                format!(
                    "action=import&confirm=1&path={bundle_q}&%70assphrase=passphrase-123"
                ),
            ),
            ("sync", "action=export&confirm=1&private=1".to_string()),
        ] {
            assert_eq!(
                handle_action(page, &dir, &q),
                "SECRET_ACTION_REQUIRES_POST",
                "{page} {q}"
            );
        }
        assert!(key_get(&dir, "leo_key").is_empty());
        assert!(key_get(&dir, "translate_key").is_empty());
        assert!(config_get(&dir, "leo_endpoint").is_empty());
        assert!(config_get(&dir, "translate_endpoint").is_empty());
        assert!(!bundle.exists());
        // ازدواج ملتبس في الجسم وخاصة Sync مزوّرة
        // بالازدواج: رفض قبل أي تنفيذ/حفظ.
        assert_eq!(
            handle_action_body(
                "leo",
                &dir,
                "action=save-config&endpoint=http%3A%2F%2F127.0.0.1%3A9%2Fv1&model=m&key=a&key=leo-secret-1"
            ),
            "STAGE7_AMBIGUOUS_PARAMS_REJECTED"
        );
        assert_eq!(
            handle_action_body(
                "sync",
                &dir,
                &format!(
                    "action=export&confirm=1&path={bundle_q}&passphrase=passphrase-123&private=1&private=0"
                )
            ),
            "STAGE7_AMBIGUOUS_PARAMS_REJECTED"
        );
        assert!(key_get(&dir, "leo_key").is_empty());
        assert!(!bundle.exists());
        // خاصة بعلم المضيف في الجسم: Sync محظورة كما كانت.
        assert_eq!(
            handle_action_body(
                "sync",
                &dir,
                &format!(
                    "action=export&confirm=1&path={bundle_q}&passphrase=passphrase-123&private=1"
                )
            ),
            "SYNC_PRIVATE_BLOCKED"
        );
        assert!(!bundle.exists());
        // الجسم وحده ينفذ الضبط والتصدير، بلا سر في
        // سجل أو عرض.
        let log = handle_action_body(
            "leo",
            &dir,
            "action=save-config&endpoint=http%3A%2F%2F127.0.0.1%3A9%2Fv1&model=m&key=leo-secret-1",
        );
        assert_eq!(log, "LEO_CONFIG_SAVED");
        assert_eq!(key_get(&dir, "leo_key"), "leo-secret-1");
        assert!(!render_page("leo", &dir, "").contains("leo-secret-1"));
        let log = handle_action_body(
            "translate",
            &dir,
            "action=save-config&endpoint=http%3A%2F%2F127.0.0.1%3A9%2Ft&target=ar&key=tr-secret-1",
        );
        assert_eq!(log, "TRANSLATE_CONFIG_SAVED");
        assert_eq!(key_get(&dir, "translate_key"), "tr-secret-1");
        assert!(!render_page("translate", &dir, "").contains("tr-secret-1"));
        let log = handle_action_body(
            "sync",
            &dir,
            &format!("action=export&confirm=1&path={bundle_q}&passphrase=passphrase-123"),
        );
        assert!(log.starts_with("SYNC_EXPORTED"), "{log}");
        assert!(!log.contains("passphrase-123"));
        assert!(bundle.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn team7_secfix_duplicate_secret_private_and_brave_endpoint() {
        let dir = tmpdir("team7-dup7");
        for body in [
            "action=save-config&endpoint=https%3A%2F%2Fexample.com%2Fv1&model=m&key=a&key=b",
            "action=save-config&endpoint=https%3A%2F%2Fexample.com%2Fv1&model=m&KEY=b",
            "action=save-config&key",
            "action=export&confirm=1&path=%2Ftmp%2Fx&passphrase=a&passphrase=passphrase-123",
            "action=export&confirm=1&private=1&Private=0&passphrase=passphrase-123",
        ] {
            let page = if body.contains("export") {
                "sync"
            } else {
                "leo"
            };
            assert_eq!(
                handle_action_body(page, &dir, body),
                "STAGE7_AMBIGUOUS_PARAMS_REJECTED",
                "{body}"
            );
        }
        assert!(key_get(&dir, "leo_key").is_empty());
        // سر في GET بتنكر حالة، وجلب بفعل مزدوج/سر: لا طلب.
        assert_eq!(
            handle_action("leo", &dir, "action=send&text=hi&KEY=secret-1"),
            "SECRET_ACTION_REQUIRES_POST"
        );
        assert!(fetch_spec("leo", &dir, "action=send&action=send").is_empty());
        assert!(fetch_spec("leo", &dir, "action=send&key=secret-1").is_empty());
        // عرض private الملتبس خاص مغلق.
        for query in ["private=1&private=0", "private", "Private=1"] {
            assert!(
                render_page("sync", &dir, query).contains("نافذة خاصة"),
                "{query}"
            );
        }
        // وجهة Brave مضبوطة يدويًا مرفوضة للترجمة والمساعد،
        // ولا يُحفظ مفتاح معها (بند 25).
        for (page, body) in [
            ("translate", "action=save-config&endpoint=https%3A%2F%2Ftranslate.brave.com%2Ftranslate&target=ar&key=secret-1"),
            ("leo", "action=save-config&endpoint=https%3A%2F%2Fleo-ai.brave.app%2Fv1&model=m&key=secret-1"),
        ] {
            let log = handle_action_body(page, &dir, body);
            assert!(log.contains("CONFIG_REJECTED"), "{page}: {log}");
        }
        assert!(key_get(&dir, "translate_key").is_empty());
        assert!(key_get(&dir, "leo_key").is_empty());
        // هوية الصفحات: مساعد/ترجمة ONYX بلا وجهة Brave.
        let leo = render_page("leo", &dir, "");
        assert!(leo.contains("مساعد ONYX RUST"), "{leo}");
        assert!(!leo.contains("Leo —"), "{leo}");
        let translate = render_page("translate", &dir, "");
        assert!(translate.contains("ترجمة ONYX RUST"), "{translate}");
        assert!(!translate.contains("translate.brave.com"), "{translate}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    // بلا cfg(unix): لا شيء خاص بـUnix هنا، فتعمل على Windows
    // بنفس التغطية.
    #[test]
    fn close03_onyx_search_local_gate_no_brave_endpoint() {
        let dir = std::env::temp_dir().join(format!("onyx-search-close03-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("history.txt"),
            "1700000000\thttps://rust.example/doc\tRust doc\n",
        )
        .unwrap();
        let html = render_page("search", &dir, "q=rust");
        assert!(html.contains("بحث ONYX"), "{html}");
        assert!(html.contains("rust.example"), "{html}");
        assert!(html.contains("غير منشورة بعد"), "{html}");
        assert!(!html.contains("brave.com"), "{html}");
        // مجلد خاصة فارغ لا يرى سجل العادية.
        let priv_dir = dir.join("priv");
        std::fs::create_dir_all(&priv_dir).unwrap();
        let html = render_page("search", &priv_dir, "q=rust&private=1");
        assert!(!html.contains("rust.example"), "{html}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn team7_secfix_sync_import_symlink_rejected_and_v1_rewritten() {
        #[cfg(unix)]
        use std::os::unix::fs::symlink;
        #[cfg(windows)]
        use std::os::windows::fs::symlink_file as symlink;
        let dir = tmpdir("team7-sync-safe");
        let other = tmpdir("team7-sync-safe-other");
        // حزمة شرعية في ملف عادي، ورابط مزروع يشير إليها:
        // الاستيراد عبر الرابط مرفوض ولا دمج.
        write_file(&dir, "bookmarks.txt", "عنوان\thttps://example.com\t\t1\n");
        let bundle_path = dir.join("bundle.txt");
        let log = handle_action_body(
            "sync",
            &dir,
            &format!(
                "action=export&confirm=1&path={}&passphrase=passphrase-123",
                url_encode(&bundle_path.to_string_lossy())
            ),
        );
        assert!(log.starts_with("SYNC_EXPORTED"), "{log}");
        let link = dir.join("bundle-link.txt");
        // إنشاء symlink على Windows يحتاج صلاحية/وضع مطور؛
        // غيابها يتخطى قسم الرابط فقط (قسم V1 أدناه يعمل
        // دائمًا)، أما على Unix ففشل الإنشاء فشل اختبار.
        let link_created = symlink(&bundle_path, &link).is_ok();
        assert!(link_created || cfg!(windows), "symlink creation failed");
        if link_created {
            let log = handle_action_body(
                "sync",
                &other,
                &format!(
                    "action=import&confirm=1&path={}&passphrase=passphrase-123",
                    url_encode(&link.to_string_lossy())
                ),
            );
            assert_eq!(log, "SYNC_IMPORT_READ_FAILED");
            assert!(!read_file(&other, "bookmarks.txt").contains("example.com"));
            // QR عبر رابط مرفوض كذلك ولو هدفه صالح الشكل.
            let qr = dir.join("qr.json");
            std::fs::write(&qr, "{}").unwrap();
            let qr_link = dir.join("qr-link.json");
            symlink(&qr, &qr_link).unwrap();
            assert_eq!(
                handle_action(
                    "sync",
                    &dir,
                    &format!(
                        "action=validate-qr&path={}",
                        url_encode(&qr_link.to_string_lossy())
                    )
                ),
                "SYNC_QR_READ_FAILED"
            );
        }
        // حزمة V1 قديمة: تُدمج ثم يُعاد ختم ملفها V2 فورًا.
        let payload = build_sync_payload(&[("bookmarks", "قديم\thttps://old.example\t\t1\n")]);
        let sealed_v1 =
            crate::vault::encrypt_legacy_v1_for_test("passphrase-123", payload.as_bytes(), 1000)
                .unwrap();
        let v1_path = dir.join("bundle-v1.txt");
        std::fs::write(&v1_path, format!("ONYX-SYNC-1\n{sealed_v1}\n")).unwrap();
        let log = handle_action_body(
            "sync",
            &other,
            &format!(
                "action=import&confirm=1&path={}&passphrase=passphrase-123",
                url_encode(&v1_path.to_string_lossy())
            ),
        );
        assert!(log.contains("SYNC_IMPORTED"), "{log}");
        assert!(log.contains("upgraded=1"), "{log}");
        assert!(read_file(&other, "bookmarks.txt").contains("old.example"));
        let rewritten = std::fs::read_to_string(&v1_path).unwrap();
        assert!(rewritten.contains("ONYX-VAULT-2"), "{rewritten}");
        assert!(!rewritten.contains("ONYX-VAULT-1"), "{rewritten}");
        assert!(!crate::stage7_core::sync_bundle_needs_upgrade(&rewritten));
        // والمُعاد ختمها تُستورد ثانية بنفس كلمة السر.
        let third = tmpdir("team7-sync-safe-third");
        let log = handle_action_body(
            "sync",
            &third,
            &format!(
                "action=import&confirm=1&path={}&passphrase=passphrase-123",
                url_encode(&v1_path.to_string_lossy())
            ),
        );
        assert!(log.contains("SYNC_IMPORTED"), "{log}");
        assert!(!log.contains("upgraded="), "{log}");
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&other);
        let _ = std::fs::remove_dir_all(&third);
    }
    #[test]
    fn team9_host_surfaces_page_gates_and_resolve() {
        let dir = tmpdir("team9-host-surfaces");
        crate::integration::with_global_integration(|i| {
            i.reset_transient_state();
            i.host_drm_request(&dir, "https://video.test");
            i.host_threat_report("https://a.test/x.exe", &[], 999);
        });
        let html = render_page("host-surfaces", &dir, "");
        for needle in [
            "DRM / Widevine",
            "معاينة PDF",
            "حكم التهديد",
            "طلبات المحفظة",
            "عمر أذونات المواقع",
            "الإضافات الخبيثة",
            "مجدول تحديث المكوّنات",
            "ثبات تفضيلات الوضع الخاص",
            "تنفيذ PSST",
            "NeedsOwnService",
            "video.test",
            "لا يُعرض آمنًا أبدًا",
        ] {
            assert!(html.contains(needle), "missing {needle}");
        }
        // حسم DRM من فعل الصفحة يكتب pref في البروفايل.
        let id =
            crate::integration::with_global_integration(|i| i.host_snapshot().drm_prompts[0].0);
        let log = handle_action(
            "host-surfaces",
            &dir,
            &format!("action=drm-decline-never&id={id}"),
        );
        assert!(log.contains("HOST_DRM_RESOLVED"), "{log}");
        let profile = read_file(&dir, "profile.txt");
        assert!(
            profile.contains("brave.ask_widevine_install=false"),
            "{profile}"
        );
        // طلب محفظة من نموذج الصفحة يعلّق ثم يُرفض.
        let log = handle_action(
            "host-surfaces",
            &dir,
            "action=wallet-request&origin=https%3A%2F%2Fexample.com&accounts=example.com",
        );
        assert!(log.contains("accepted=true"), "{log}");
        let wid =
            crate::integration::with_global_integration(|i| i.host_snapshot().wallet_requests[0].0);
        let log = handle_action(
            "host-surfaces",
            &dir,
            &format!("action=wallet-reject&id={wid}"),
        );
        assert!(log.contains("approved=false"), "{log}");
        crate::integration::with_global_integration(|i| i.reset_transient_state());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn team12_no_vpn_leo_settings_live_pages_separate_decisions() {
        let dir = tmpdir("team12-no-vpn-leo");
        // بند 38: لا VPN إطلاقًا — لا صفحة ولا خدمة
        // ولا تفصيل ولا فعل ضبط.
        assert!(render_page("vpn", &dir, "").contains("صفحة غير معروفة"));
        assert!(!render_page("services", &dir, "").contains("onyx://vpn"));
        assert!(render_page("services", &dir, "service=vpn").contains("خدمة غير معروفة"));
        assert_eq!(
            handle_action(
                "vpn",
                &dir,
                "action=set-setting&setting=vpn_show_button&value=0&confirm=1"
            ),
            "STAGE7_UNKNOWN_ACTION page=vpn action=set-setting"
        );
        let leo_html = render_page("leo", &dir, "");
        for needle in [
            "brave.ai_chat.storage_enabled",
            "brave.ai_chat.context_menu_enabled",
            "brave.ai_chat.show_toolbar_button",
            "brave.ai_chat.tab_organization_send_page_content",
            "brave.ai_chat.ollama_fetch_enabled",
            "إعدادات المساعد كما تسجيل الأصل",
        ] {
            assert!(leo_html.contains(needle), "leo missing {needle}");
        }
        assert!(render_page("services", &dir, "service=assistant")
            .contains("brave.ai_chat.storage_enabled"));
        // قلب إعداد صالح يكتب مفتاحه وحده: لا تفعيل ولا
        // موافقة ولا وجهة تُصنع من الإعداد.
        let log = handle_action(
            "leo",
            &dir,
            "action=set-setting&setting=onyx.ai_chat.show_toolbar_button&value=0&confirm=1",
        );
        assert!(log.starts_with("LEO_SETTING"), "{log}");
        assert!(log.contains("enabled=0 consent=0"), "{log}");
        assert_eq!(config_get(&dir, "onyx.ai_chat.show_toolbar_button"), "0");
        assert_eq!(config_get(&dir, "service_assistant_enabled"), "");
        assert_eq!(config_get(&dir, "service_assistant_consent"), "");
        assert_eq!(config_get(&dir, "service_assistant_endpoint"), "");
        // رفض مغلق بلا كتابة: بلا تأكيد، قيمة فاسدة،
        // مفتاح غريب، ونافذة خاصة.
        for (page, q, want) in [
            (
                "leo",
                "action=set-setting&setting=onyx.ai_chat.show_toolbar_button&value=1",
                "LEO_SETTING_NEEDS_CONFIRM",
            ),
            (
                "leo",
                "action=set-setting&setting=onyx.ai_chat.show_toolbar_button&value=yes&confirm=1",
                "LEO_SETTING_REJECTED",
            ),
            (
                "leo",
                "action=set-setting&setting=onyx.ai_chat.unknown&value=1&confirm=1",
                "LEO_SETTING_REJECTED",
            ),
            (
                "leo",
                "action=set-setting&setting=onyx.ai_chat.storage_enabled&value=0&confirm=1&private=1",
                "LEO_SETTING_PRIVATE_BLOCKED",
            ),
        ] {
            assert_eq!(handle_action(page, &dir, q), want, "{q}");
        }
        assert_eq!(config_get(&dir, "onyx.ai_chat.show_toolbar_button"), "0");
        assert_eq!(config_get(&dir, "onyx.ai_chat.storage_enabled"), "");
        // إعداد تخزين السجل يعمل فعلًا: إطفاؤه يخفي
        // السجل القائم ولا يحذفه ولا يكتب جديدًا.
        write_file(&dir, "leo-chat.txt", "user\tسر قديم\n");
        let log = handle_action(
            "leo",
            &dir,
            "action=set-setting&setting=onyx.ai_chat.storage_enabled&value=0&confirm=1",
        );
        assert!(log.starts_with("LEO_SETTING"), "{log}");
        assert!(load_chat(&dir).is_empty());
        save_chat(&dir, &[("user".into(), "جديد".into())]);
        assert_eq!(read_file(&dir, "leo-chat.txt"), "user\tسر قديم\n");
        // بوابة إرسال مغلقة بقرارات منفصلة، ووجهة Brave
        // لا تفتحها ولو اكتملت القرارات.
        assert_eq!(
            handle_action("leo", &dir, "action=send&text=hi"),
            "LEO_SEND_AGREEMENT_REQUIRED"
        );
        config_set(&dir, "service_assistant_agreement", "1");
        assert_eq!(
            handle_action("leo", &dir, "action=send&text=hi"),
            "LEO_SEND_NOT_ENABLED"
        );
        config_set(&dir, "service_assistant_enabled", "1");
        assert_eq!(
            handle_action("leo", &dir, "action=send&text=hi"),
            "LEO_SEND_NEEDS_CONSENT"
        );
        config_set(&dir, "service_assistant_consent", "1");
        config_set(&dir, "leo_endpoint", "https://leo-ai.brave.app/v1");
        config_set(&dir, "leo_model", "m");
        assert_eq!(
            handle_action("leo", &dir, "action=send&text=hi"),
            "LEO_SEND_NO_ENDPOINT"
        );
        assert!(fetch_spec("leo", &dir, "action=send").is_empty());
        config_set(&dir, "leo_endpoint", "http://127.0.0.1:9/v1");
        assert_eq!(
            handle_action("leo", &dir, "action=send&text=hi"),
            "LEO_SEND_START"
        );
        assert!(!fetch_spec("leo", &dir, "action=send").is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }
    #[test]
    fn team12_leo_low_priority_ads_settings_live_page() {
        let dir = tmpdir("team12-leo-ads");
        // Leo: واجهة/إعدادات محفوظة، بلا ادعاء خدمة.
        let leo = render_page("leo", &dir, "");
        assert!(leo.contains("أولوية منخفضة"), "{leo}");
        assert!(leo.contains("لا خدمة مساعد ONYX"), "{leo}");
        assert!(!leo.contains("بوابة نماذجنا"), "{leo}");
        assert!(leo.contains("brave.ai_chat.storage_enabled"), "{leo}");
        assert!(render_page("services", &dir, "service=assistant").contains("بلا ادعاء خدمة"));
        // Ads: بطاقة حية في صفحة التفصيل بأسماء prefs
        // الأصل وافتراضياتها، بهويتنا وبلا endpoint.
        let ads = render_page("services", &dir, "service=ads");
        for needle in [
            "إعدادات إعلانات ONYX كما تسجيل الأصل",
            "brave.brave_ads.notifications.enabled",
            "brave.brave_ads.sponsored.enabled",
            "brave.brave_ads.ads_per_hour",
            "brave.brave_ads.should_allow_ads_subdivision_targeting",
            "brave.search.search_result_ad.should_show_clicked_infobar",
            "بلا أي",
        ] {
            assert!(ads.contains(needle), "ads missing {needle}");
        }
        assert!(!ads.contains("brave.com"), "{ads}");
        // ضبط صالح يكتب مفتاحه وحده.
        let log = handle_action(
            "services",
            &dir,
            "action=set-ads-setting&service=ads&setting=onyx.ads.sponsored_enabled&value=0&confirm=1",
        );
        assert!(log.starts_with("ADS_SETTING"), "{log}");
        assert!(log.contains("enabled=0 consent=0"), "{log}");
        assert_eq!(config_get(&dir, "onyx.ads.sponsored_enabled"), "0");
        assert_eq!(config_get(&dir, "service_ads_enabled"), "");
        assert_eq!(config_get(&dir, "service_ads_consent"), "");
        assert_eq!(config_get(&dir, "service_ads_endpoint"), "");
        assert!(render_page("services", &dir, "service=ads").contains("المموّلة مطفأة"));
        // سقف ورمز صالحان، ورفض مغلق بلا كتابة لغيرهما.
        assert!(handle_action(
            "services",
            &dir,
            "action=set-ads-setting&setting=onyx.ads.ads_per_hour&value=3&confirm=1"
        )
        .starts_with("ADS_SETTING"));
        assert!(render_page("services", &dir, "service=ads").contains("سقف الساعة الفعّال 3"));
        for (q, want) in [
            (
                "action=set-ads-setting&setting=onyx.ads.ads_per_hour&value=0&confirm=1",
                "ADS_SETTING_REJECTED",
            ),
            (
                "action=set-ads-setting&setting=onyx.ads.unknown&value=1&confirm=1",
                "ADS_SETTING_REJECTED",
            ),
            (
                "action=set-ads-setting&setting=onyx.ads.notifications_enabled&value=1",
                "ADS_SETTING_NEEDS_CONFIRM",
            ),
            (
                "action=set-ads-setting&setting=onyx.ads.notifications_enabled&value=1&confirm=1&private=1",
                "ADS_SETTING_PRIVATE_BLOCKED",
            ),
        ] {
            assert_eq!(handle_action("services", &dir, q), want, "{q}");
        }
        assert_eq!(config_get(&dir, "onyx.ads.ads_per_hour"), "3");
        assert_eq!(config_get(&dir, "onyx.ads.notifications_enabled"), "");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
