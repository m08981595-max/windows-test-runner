//! منطق التكافؤ البصري والاستعمالي مع Brave — نقي ومختبر.
//!
//! السند: `SPEC-AR.md` بنود 18 و22 و23 وتنبيه عبد الله أن الشكل
//! المؤقت ليس النهائي. الدراسة من `reference/brave-core` 1.104.1:
//! أبعاد الكروم في `brave_layout.rs`، وترتيب أزرار شريط الأدوات
//! من `browser/ui/views/toolbar/brave_toolbar_view.cc` (زر التبويبات
//! العمودية يسار الرجوع، الإشارة قبل شريط العنوان، اللوحة الجانبية
//! والمحفظة وLeo قبل قائمة التطبيق)، وقائمة سياق التبويب من
//! `browser/ui/tabs/brave_tab_menu_model.cc` فوق قائمة Chromium
//! (جديد يمينه، إعادة تحميل، كتم، تثبيت، تجميع، إغلاق...)،
//! واقتراحات شريط العنوان سلوك Chromium الذي يرثه Brave
//! (`browser/ui/omnibox/brave_omnibox_client_impl.cc` يعدّل القبول
//! فقط). هنا القرارات فقط؛ الرسم في مضيف المحرك.

/// عملية إعادة ترتيب تبويبات: تُرجع الترتيب الجديد لمعرّفات
/// التبويبات بعد نقل عنصر، مع احترام منطقة المثبتة: المثبت لا
/// يخرج من مقدمة الشريط وغير المثبت لا يدخلها (سلوك Chromium).
#[must_use]
pub fn move_tab(order: &[usize], pinned_count: usize, from: usize, to: usize) -> Vec<usize> {
    let mut out = order.to_vec();
    if from >= out.len() || to >= out.len() || from == to {
        return out;
    }
    let (lo, hi) = if from < pinned_count {
        (0, pinned_count.saturating_sub(1))
    } else {
        (pinned_count, out.len() - 1)
    };
    let to = to.clamp(lo, hi);
    let item = out.remove(from);
    out.insert(to, item);
    out
}

/// مؤشر إدراج عند تثبيت/فك تثبيت: المثبت الجديد آخر المثبتة،
/// والمفكوك أول غير المثبتة (سلوك Chromium/Brave).
#[must_use]
pub fn pin_insert_index(pinned_count: usize, pinning: bool) -> usize {
    if pinning {
        pinned_count
    } else {
        pinned_count.saturating_sub(1)
    }
}

/// تجميع: التبويبات المتجاورة بنفس معرّف المجموعة (>0) تشكل
/// مقطعًا واحدًا له رأس؛ تُرجع (بداية، نهاية حصرية، معرّف).
#[must_use]
pub fn group_runs(groups: &[i32]) -> Vec<(usize, usize, i32)> {
    let mut runs = Vec::new();
    let mut i = 0;
    while i < groups.len() {
        if groups[i] > 0 {
            let start = i;
            while i < groups.len() && groups[i] == groups[start] {
                i += 1;
            }
            runs.push((start, i, groups[start]));
        } else {
            i += 1;
        }
    }
    runs
}

/// نوع اقتراح شريط العنوان.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SuggestionKind {
    /// ما كتبه المستخدم نفسه (بحث أو عنوان كما هو) — أول صف دائمًا.
    Typed,
    History,
    Bookmark,
    Internal,
    Search,
    /// تبويب مفتوح أصلًا: الاختيار يفعّله لا يفتح نسخة
    /// (سلوك Chromium/Brave «Switch to this tab»).
    OpenTab,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Suggestion {
    pub kind: SuggestionKind,
    pub title: String,
    pub url: String,
    /// فهرس التبويب المفتوح لاقتراح OpenTab، وإلا -1.
    pub tab_index: i32,
}

fn score(query_lc: &str, title_lc: &str, url_lc: &str) -> Option<i32> {
    if query_lc.is_empty() {
        return None;
    }
    // مطابقة متعددة الكلمات: كل كلمة مكتوبة يجب أن تظهر في
    // العنوان أو الرابط (بحث Chromium في السجل بالكلمات).
    let tokens: Vec<&str> = query_lc.split_whitespace().collect();
    if tokens.len() > 1
        && !tokens
            .iter()
            .all(|t| title_lc.contains(t) || url_lc.contains(t))
    {
        return None;
    }
    let host = url_lc
        .split("://")
        .nth(1)
        .unwrap_or(url_lc)
        .split('/')
        .next()
        .unwrap_or("");
    if host.starts_with(query_lc) || host.starts_with(&format!("www.{query_lc}")) {
        Some(100)
    } else if title_lc.starts_with(query_lc) {
        Some(80)
    } else if host.contains(query_lc) {
        Some(60)
    } else if title_lc.contains(query_lc) || url_lc.contains(query_lc) {
        Some(40)
    } else if tokens.len() > 1 {
        // كل الكلمات موجودة متفرقة: أضعف من العبارة الكاملة.
        Some(30)
    } else {
        None
    }
}

/// اقتراحات شريط العنوان بترتيب Brave/Chromium التقريبي:
/// المكتوب أولًا، ثم إشارات وسجل مرتبة بقوة المطابقة وحداثة
/// السجل (آخر السجل أحدث)، ثم بحث. بلا تكرار رابط، وبحد أقصى
/// 8 صفوف كما قائمة Chromium. الصفحات الداخلية تُقترح باسمها.
#[must_use]
pub fn omnibox_suggestions(
    query: &str,
    history: &[(String, String)],   // (url, title) الأقدم أولًا
    bookmarks: &[(String, String)], // (title, url)
    internal: &[(String, String)],  // (title, url)
) -> Vec<Suggestion> {
    omnibox_suggestions_with_tabs(query, history, bookmarks, internal, &[])
}

/// كالسابق مع تبويبات مفتوحة (title, url, index): اقتراح
/// «التبديل إلى هذا التبويب» يتقدم السجل عند تساوي المطابقة،
/// ولا يكرر رابطًا يظهر كتبويب مفتوح.
#[must_use]
pub fn omnibox_suggestions_with_tabs(
    query: &str,
    history: &[(String, String)],
    bookmarks: &[(String, String)],
    internal: &[(String, String)],
    open_tabs: &[(String, String, i32)],
) -> Vec<Suggestion> {
    let q = query.trim();
    if q.is_empty() {
        return Vec::new();
    }
    let qlc = q.to_lowercase();
    let mut out = vec![Suggestion {
        kind: SuggestionKind::Typed,
        title: q.to_string(),
        url: q.to_string(),
        tab_index: -1,
    }];
    let mut scored: Vec<(i32, usize, Suggestion)> = Vec::new();
    for (i, (title, url)) in bookmarks.iter().enumerate() {
        if let Some(s) = score(&qlc, &title.to_lowercase(), &url.to_lowercase()) {
            scored.push((
                s + 5, // الإشارة تتقدم السجل عند تساوي المطابقة
                i,
                Suggestion {
                    kind: SuggestionKind::Bookmark,
                    title: title.clone(),
                    url: url.clone(),
                    tab_index: -1,
                },
            ));
        }
    }
    for (i, (url, title)) in history.iter().enumerate() {
        if let Some(s) = score(&qlc, &title.to_lowercase(), &url.to_lowercase()) {
            // حداثة خفيفة: كل 50 عنصرًا أحدث نقطة، بلا قلب المطابقة.
            let recency = i32::try_from(i / 50).unwrap_or(0).min(9);
            scored.push((
                s + recency,
                10_000 + i,
                Suggestion {
                    kind: SuggestionKind::History,
                    title: if title.is_empty() {
                        url.clone()
                    } else {
                        title.clone()
                    },
                    url: url.clone(),
                    tab_index: -1,
                },
            ));
        }
    }
    for (i, (title, url)) in internal.iter().enumerate() {
        if let Some(s) = score(&qlc, &title.to_lowercase(), &url.to_lowercase()) {
            scored.push((
                s,
                20_000 + i,
                Suggestion {
                    kind: SuggestionKind::Internal,
                    title: title.clone(),
                    url: url.clone(),
                    tab_index: -1,
                },
            ));
        }
    }
    // تكرار الزيارة يرفع السجل (frecency خفيفة): كل زيارة
    // إضافية لنفس الرابط نقطتان بسقف 10.
    {
        let mut counts: Vec<(String, i32)> = Vec::new();
        for (url, _) in history {
            let key = url.to_lowercase();
            if let Some(e) = counts.iter_mut().find(|(k, _)| *k == key) {
                e.1 += 1;
            } else {
                counts.push((key, 1));
            }
        }
        for entry in &mut scored {
            if entry.2.kind == SuggestionKind::History {
                if let Some((_, n)) = counts
                    .iter()
                    .find(|(k, _)| *k == entry.2.url.to_lowercase())
                {
                    entry.0 += ((n - 1) * 2).min(10);
                }
            }
        }
    }
    for (i, (title, url, tab_index)) in open_tabs.iter().enumerate() {
        if let Some(s) = score(&qlc, &title.to_lowercase(), &url.to_lowercase()) {
            scored.push((
                s + 15, // التبديل لتبويب مفتوح قبل فتح نسخة
                5_000 + i,
                Suggestion {
                    kind: SuggestionKind::OpenTab,
                    title: title.clone(),
                    url: url.clone(),
                    tab_index: *tab_index,
                },
            ));
        }
    }
    scored.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    let mut seen: Vec<String> = vec![qlc.clone()];
    for (_, _, sug) in scored {
        let key = sug.url.to_lowercase();
        if seen.contains(&key) {
            continue;
        }
        seen.push(key);
        out.push(sug);
        if out.len() >= 7 {
            break;
        }
    }
    out.push(Suggestion {
        kind: SuggestionKind::Search,
        title: q.to_string(),
        url: q.to_string(),
        tab_index: -1,
    });
    out.truncate(8);
    out
}

/// ترتيب عناصر الكروم في RTL: مرآة كاملة للترتيب المنطقي
/// (بداية الشريط يمينًا). تُرجع فهارس العرض من اليسار لليمين.
#[must_use]
pub fn chrome_order(count: usize, rtl: bool) -> Vec<usize> {
    if rtl {
        (0..count).rev().collect()
    } else {
        (0..count).collect()
    }
}

/// سهم الرجوع يشير لبداية الاتجاه: في RTL لليمين.
#[must_use]
pub const fn back_arrow_points_right(rtl: bool) -> bool {
    rtl
}

/// لون مجموعة بفهرس لوحة صريح (اختيار المستخدم من محرر
/// المجموعة كما Brave)؛ الفهرس يلتف على الثمانية.
/// ترتيب اللوحة كما تعداد الأصل `TabGroupColorId` في
/// مرجع brave-core (`browser/ai_chat/tools/
/// tab_management_tool.cc`: ‏kGrey ثم kBlue ثم kRed ثم
/// kYellow ثم kGreen ثم kPink ثم kPurple ثم kCyan ثم
/// kOrange تاسعًا؛ قيمة البرتقالي تقريب عندنا لا من
/// المصدر). يُرجع (خلفية RGB، نص أسود؟)
/// بحسب إضاءة الخلفية.
#[must_use]
pub fn group_color_by_index(index: i32) -> ((u8, u8, u8), bool) {
    const PALETTE: [(u8, u8, u8); 9] = [
        (0x5f, 0x63, 0x68), // رمادي
        (0x8a, 0xb4, 0xf8), // أزرق
        (0xf2, 0x8b, 0x82), // أحمر
        (0xfd, 0xd6, 0x63), // أصفر
        (0x81, 0xc9, 0x95), // أخضر
        (0xff, 0x8b, 0xc5), // وردي
        (0xc5, 0x8a, 0xf9), // بنفسجي
        (0x78, 0xd9, 0xec), // سماوي
        (0xf9, 0xab, 0x78), // برتقالي kOrange (قيمة عندنا)
    ];
    let idx = index.rem_euclid(PALETTE.len() as i32) as usize;
    let bg = PALETTE[idx];
    // إضاءة تقريبية: الرمادي وحده يحتاج نصًا أبيض.
    let lum = 0.2126 * f32::from(bg.0) + 0.7152 * f32::from(bg.1) + 0.0722 * f32::from(bg.2);
    (bg, lum > 110.0)
}

/// لون افتراضي حتمي من معرّف المجموعة إن لم يختر المستخدم.
/// المعرّفات تبدأ من 1 عند المضيف، فأول مجموعة فهرسها 0
/// = ‏kGrey كما الأصل: الرمادي أول التعداد وهو لون
/// المجموعة غير المحدد اللون افتراضيًا، والأزرق فهرس 1
/// (ثاني مجموعة/اختيار صريح) لا لون الأولى. حسم
/// C6-FIX-LINK لتناقض REV-BUILD: الكود والاختباران على
/// هذه الدلالة معًا؛ «الرمادي شبه خفي» (HARD-13) ملاحظة
/// شكل لا سند لها في مرجع Brave لتغيير الافتراضي.
#[must_use]
pub fn group_color(group_id: i32) -> ((u8, u8, u8), bool) {
    group_color_by_index((group_id - 1).max(0))
}

/// مؤشر إدراج سحب تبويب بالماوس: من مواضع مراكز التبويبات
/// (بترتيب العرض) وموضع المؤشر، المؤشر المنطقي الذي سيهبط
/// عنده التبويب المسحوب. RTL يعكس اتجاه العرض. نقي ومختبر؛
/// المضيف يغذيه إن أتاح المحرك أحداث ماوس/حالات أزرار.
#[must_use]
pub fn drag_insert_index(centers: &[i32], pointer_x: i32, rtl: bool) -> usize {
    if centers.is_empty() {
        return 0;
    }
    let mut idx = 0;
    for &c in centers {
        let past = if rtl { pointer_x < c } else { pointer_x > c };
        if past {
            idx += 1;
        }
    }
    idx.min(centers.len() - 1)
}

// ---------- favicons حقيقية من الصفحات ----------

/// اختيار رابط أيقونة موقع من قائمة المحرك
/// (`OnFaviconURLChange`): PNG/JPEG أولًا لأن CEF Views
/// يفكّهما (`CefImage::AddPNG/AddJPEG`)، ثم ICO (PNG مضمّن
/// أو BMP يُفك)، ثم SVG (يُرسم عندنا إلى PNG). GIF/WebP
/// بلا مفكك فيُرجع None ليطلب المضيف `/favicon.ico`.
/// http/https وdata:image/png|jpeg|svg فقط، بلا userinfo.
#[must_use]
pub fn choose_favicon_url(urls: &[String]) -> Option<String> {
    fn rank(u: &str) -> Option<u8> {
        let lower = u.to_ascii_lowercase();
        if lower.starts_with("data:image/png") || lower.starts_with("data:image/jpeg") {
            return Some(0);
        }
        if lower.starts_with("data:image/svg") {
            return Some(3);
        }
        if !(lower.starts_with("http://") || lower.starts_with("https://")) {
            return None;
        }
        let after = lower.split("://").nth(1).unwrap_or("");
        let authority = after.split('/').next().unwrap_or("");
        if authority.contains('@') || authority.is_empty() {
            return None;
        }
        let path = lower.split(['?', '#']).next().unwrap_or("");
        if path.ends_with(".png") {
            Some(0)
        } else if path.ends_with(".jpg") || path.ends_with(".jpeg") {
            Some(1)
        } else if path.ends_with(".ico") {
            Some(2)
        } else if path.ends_with(".svg") {
            Some(3) // يُرسم عندنا (favicon_raster) إلى PNG
        } else if path.ends_with(".gif") || path.ends_with(".webp") {
            None // لا مفكك عندنا؛ المضيف يجرب /favicon.ico
        } else {
            Some(4) // بلا امتداد: قد يكون PNG فعليًا، يُفحص بالبايتات
        }
    }
    urls.iter()
        .filter_map(|u| rank(u).map(|r| (r, u.clone())))
        .min_by_key(|(r, _)| *r)
        .map(|(_, u)| u)
}

/// رابط أيقونة افتراضي لأصل الصفحة إن لم تعلن أيقونة قابلة.
#[must_use]
pub fn default_favicon_url(page_url: &str) -> Option<String> {
    let (scheme, rest) = page_url.split_once("://")?;
    if scheme != "http" && scheme != "https" {
        return None;
    }
    let authority = rest.split('/').next().unwrap_or("");
    if authority.is_empty() || authority.contains('@') {
        return None;
    }
    Some(format!("{scheme}://{authority}/favicon.ico"))
}

/// اسم ملف تخزين أيقونة أصلٍ ما: بصمة FNV-1a للأصل
/// (scheme+host+port) — لا اسم مضيف خام في المسار، وثابت
/// عبر الجلسات. التخزين داخل مجلد بيانات النافذة فقط
/// (خاصة لا تكتب في بروفايل العادية).
#[must_use]
pub fn favicon_cache_name(page_url: &str) -> Option<String> {
    let (scheme, rest) = page_url.split_once("://")?;
    if scheme != "http" && scheme != "https" {
        return None;
    }
    let authority = rest.split('/').next().unwrap_or("").to_ascii_lowercase();
    if authority.is_empty() || authority.contains('@') {
        return None;
    }
    let origin = format!("{scheme}://{authority}");
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for b in origin.bytes() {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    Some(format!("{hash:016x}.img"))
}

fn png_dimensions(bytes: &[u8]) -> Option<(u32, u32)> {
    const SIG: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];
    if bytes.len() < 24 || bytes[..8] != SIG || &bytes[12..16] != b"IHDR" {
        return None;
    }
    let w = u32::from_be_bytes(bytes[16..20].try_into().ok()?);
    let h = u32::from_be_bytes(bytes[20..24].try_into().ok()?);
    Some((w, h))
}

fn is_jpeg(bytes: &[u8]) -> bool {
    bytes.len() > 3 && bytes[0] == 0xff && bytes[1] == 0xd8 && bytes[2] == 0xff
}

/// أبعاد JPEG من مقطع SOF0/1/2 (HARD-05: حد أبعاد كPNG).
fn jpeg_dimensions(bytes: &[u8]) -> Option<(u32, u32)> {
    if !is_jpeg(bytes) {
        return None;
    }
    let mut i = 2usize;
    while i + 4 <= bytes.len() {
        if bytes[i] != 0xff {
            return None;
        }
        let marker = bytes[i + 1];
        if marker == 0xd9 || marker == 0xda {
            return None;
        }
        let len = usize::from(u16::from_be_bytes([bytes[i + 2], bytes[i + 3]]));
        if len < 2 || i + 2 + len > bytes.len() {
            return None;
        }
        if matches!(marker, 0xc0..=0xc2) && len >= 7 {
            let h = u32::from(u16::from_be_bytes([bytes[i + 5], bytes[i + 6]]));
            let w = u32::from(u16::from_be_bytes([bytes[i + 7], bytes[i + 8]]));
            return Some((w, h));
        }
        i += 2 + len;
    }
    None
}

/// تطبيع بايتات أيقونة مجلوبة إلى PNG/JPEG يقبله CEF:
/// PNG/JPEG كما هما بعد فحص أبعاد PNG (≤512)، وICO يُستخرج
/// منه أكبر PNG مضمّن (مداخل BMP القديمة تُرفض بصراحة —
/// بلاطة الحرف تبقى)، وdata: URL بترميز base64 يُفك.
/// حد حجم 256KB. None = لا أيقونة حقيقية، لا اختراع.
#[must_use]
pub fn normalize_favicon(bytes: &[u8]) -> Option<Vec<u8>> {
    const MAX: usize = 256 * 1024;
    if bytes.is_empty() || bytes.len() > MAX {
        return None;
    }
    if let Some((w, h)) = png_dimensions(bytes) {
        return (w >= 1 && h >= 1 && w <= 512 && h <= 512).then(|| bytes.to_vec());
    }
    if is_jpeg(bytes) {
        let (w, h) = jpeg_dimensions(bytes)?;
        return (w >= 1 && h >= 1 && w <= 512 && h <= 512).then(|| bytes.to_vec());
    }
    // SVG نصي: يُرسم إلى PNG 64×64 بمجموعتنا الفرعية
    // الصريحة؛ ما خارجها None وبلاطة الحرف تبقى.
    {
        let head = &bytes[..bytes.len().min(512)];
        let head_text = String::from_utf8_lossy(head).to_ascii_lowercase();
        if head_text.contains("<svg") {
            return crate::favicon_raster::svg_to_png(bytes);
        }
    }
    // ICO: ترويسة 0,1,count ثم مداخل 16 بايت.
    if bytes.len() >= 6 && bytes[0] == 0 && bytes[1] == 0 && bytes[2] == 1 && bytes[3] == 0 {
        let count = usize::from(u16::from_le_bytes([bytes[4], bytes[5]]));
        let mut best: Option<&[u8]> = None;
        for i in 0..count {
            let e = 6 + i * 16;
            if e + 16 > bytes.len() {
                break;
            }
            let size = u32::from_le_bytes(bytes[e + 8..e + 12].try_into().ok()?) as usize;
            let off = u32::from_le_bytes(bytes[e + 12..e + 16].try_into().ok()?) as usize;
            if off.checked_add(size).is_none_or(|end| end > bytes.len()) || size == 0 {
                continue;
            }
            let payload = &bytes[off..off + size];
            if let Some((w, h)) = png_dimensions(payload) {
                if w <= 512 && h <= 512 && best.is_none_or(|b| payload.len() > b.len()) {
                    best = Some(payload);
                }
            }
        }
        if let Some(png) = best {
            return Some(png.to_vec());
        }
        // لا PNG مضمّن: مداخل BMP القديمة تُفك إلى PNG.
        return crate::favicon_raster::ico_bmp_to_png(bytes);
    }
    None
}

/// فك data:image/png|jpeg;base64 إلى بايتات ثم تطبيعها.
#[must_use]
pub fn normalize_favicon_data_url(url: &str) -> Option<Vec<u8>> {
    let lower = url.to_ascii_lowercase();
    if lower.starts_with("data:image/svg+xml") {
        // base64 أو نص مرمّز بالنسبة المئوية.
        let (meta, data) = url.split_once(',')?;
        if meta.to_ascii_lowercase().contains("base64") {
            let decoded = decode_base64(data)?;
            return normalize_favicon(&decoded);
        }
        let mut bytes = Vec::with_capacity(data.len());
        let raw = data.as_bytes();
        let mut i = 0;
        while i < raw.len() {
            if raw[i] == b'%' && i + 2 < raw.len() {
                let hex = std::str::from_utf8(&raw[i + 1..i + 3]).ok()?;
                bytes.push(u8::from_str_radix(hex, 16).ok()?);
                i += 3;
            } else {
                bytes.push(raw[i]);
                i += 1;
            }
        }
        return normalize_favicon(&bytes);
    }
    if !(lower.starts_with("data:image/png;base64,")
        || lower.starts_with("data:image/jpeg;base64,"))
    {
        return None;
    }
    let b64 = url.split_once(',')?.1;
    normalize_favicon(&decode_base64(b64)?)
}

fn decode_base64(b64: &str) -> Option<Vec<u8>> {
    if b64.len() > 400_000 {
        return None;
    }
    fn val(c: u8) -> Option<u8> {
        match c {
            b'A'..=b'Z' => Some(c - b'A'),
            b'a'..=b'z' => Some(c - b'a' + 26),
            b'0'..=b'9' => Some(c - b'0' + 52),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    }
    let clean: Vec<u8> = b64.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
    let mut out = Vec::with_capacity(clean.len() * 3 / 4);
    for chunk in clean.chunks(4) {
        if chunk.len() < 2 {
            return None;
        }
        let mut acc = [0u8; 4];
        let mut n = 0;
        for (i, &c) in chunk.iter().enumerate() {
            if c == b'=' {
                break;
            }
            acc[i] = val(c)?;
            n += 1;
        }
        if n < 2 {
            return None;
        }
        out.push((acc[0] << 2) | (acc[1] >> 4));
        if n > 2 {
            out.push(((acc[1] & 0xf) << 4) | (acc[2] >> 2));
        }
        if n > 3 {
            out.push(((acc[2] & 0x3) << 6) | acc[3]);
        }
    }
    Some(out)
}

// ---------- حبة التبويب والسحب والخاصة (VIS-01/02/12) ----------

/// أسلوب حبة تبويب: خلفية ممتلئة ونص ونصف قطر، من
/// `theme.rs` و`brave_layout::TAB_PILL_RADIUS`. المضيف
/// يرسم الخلفية كاملة؛ خط حافة وحده لا يحقق هذا الأسلوب.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TabPillStyle {
    pub bg: crate::theme::Rgb,
    pub text: crate::theme::Rgb,
    pub radius: i32,
    /// النشط مميز (حبة مرتفعة + حافة ذهبية عند المضيف).
    pub filled_active: bool,
    /// حد الحبة الكامل (TEAM12): ذهبي للنشط كما الهدف
    /// المعتمد، ولا حد لغير النشط/المرور حتى لا يزدحم
    /// الشريط بإطارات متجاورة. خط سفلي وحده لا يكفي.
    pub border: Option<crate::theme::Rgb>,
    /// فاصل رأسي بين غير النشطة المتجاورة (16px من
    /// brave_layout)؛ يختفي بجوار النشط/المرور كما
    /// Chromium حتى لا يقطع الحبة.
    pub separator_visible: bool,
}

#[must_use]
pub fn tab_pill_style(active: bool, hovered: bool) -> TabPillStyle {
    let (bg, text) = if active {
        (crate::theme::TAB_ACTIVE_BG, crate::theme::TAB_ACTIVE_TEXT)
    } else if hovered {
        (crate::theme::TAB_HOVER_BG, crate::theme::TAB_HOVER_TEXT)
    } else {
        (
            crate::theme::TAB_INACTIVE_BG,
            crate::theme::TAB_INACTIVE_TEXT,
        )
    };
    TabPillStyle {
        bg,
        text,
        radius: crate::brave_layout::TAB_PILL_RADIUS,
        filled_active: active,
        border: active.then_some(crate::theme::TAB_ACTIVE_BORDER),
        separator_visible: !active && !hovered,
    }
}

/// هندسة شريط تبويبات كاملة بلا قصّ/ازدحام (TEAM12):
/// مواضع حبوب بترتيب منطقي (الأول أولًا) وإحداثيات
/// عرض فعلية، وزر بحث وزر جديد، وعلم فيض عند بلوغ
/// الحد الأدنى. الاحتياطي من brave_layout (بحث+جديد+
/// نافذة) والحدان 48/240 **عندنا معلنان** لأن ثوابت
/// Chromium غير مجلوبة (كما `tab_width`). في RTL أول
/// تبويب عند اليمين وزر البحث عند حافة بداية الاتجاه
/// كاملًا بهامش، لا مقصوصًا كما لقطات قبل TEAM11.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TabStripLayout {
    pub tab_width: i32,
    /// ‏x يسار كل حبة بترتيب منطقي.
    pub pill_x: Vec<i32>,
    pub pill_y: i32,
    pub pill_height: i32,
    pub search_x: i32,
    pub new_tab_x: i32,
    pub overflow: bool,
}

#[must_use]
pub fn tab_strip_layout(window_width: i32, tab_count: usize, rtl: bool) -> TabStripLayout {
    use crate::brave_layout::{
        tab_width, TAB_GAP, TAB_HEIGHT, TAB_STRIP_RESERVE, TAB_VERTICAL_SPACING,
    };
    const MIN_TAB: i32 = 48; // عندنا معلن
    const MAX_TAB: i32 = 240; // عندنا معلن
    const EDGE: i32 = 8; // هامش حافة عندنا (حارس TEAM11)
    const BTN: i32 = 32; // بحث/جديد
    let available = (window_width - TAB_STRIP_RESERVE).max(0);
    let width = tab_width(available, tab_count, MIN_TAB, MAX_TAB);
    let used = if tab_count == 0 {
        0
    } else {
        width * tab_count as i32 + TAB_GAP * (tab_count as i32 - 1)
    };
    let overflow = used > available && tab_count > 0;
    // بداية منطقية: بعد زر البحث عند حافة بداية الاتجاه.
    let start = EDGE + BTN + TAB_GAP;
    let mut pill_x = Vec::with_capacity(tab_count);
    for i in 0..tab_count {
        let logical = start + i as i32 * (width + TAB_GAP);
        pill_x.push(if rtl {
            window_width - logical - width
        } else {
            logical
        });
    }
    let after_tabs = start + used + TAB_GAP;
    let (search_x, new_tab_x) = if rtl {
        (window_width - EDGE - BTN, window_width - after_tabs - BTN)
    } else {
        (EDGE, after_tabs)
    };
    TabStripLayout {
        tab_width: width,
        pill_x,
        pill_y: TAB_VERTICAL_SPACING,
        pill_height: TAB_HEIGHT,
        search_x,
        new_tab_x,
        overflow,
    }
}

/// عتبة بدء سحب تبويب بالبكسل: **عندنا** لا من مصدر
/// Brave؛ تحتها نقرة تفعيل لا إعادة ترتيب (CLOSE-07).
pub const DRAG_THRESHOLD_PX: i32 = 4;

/// حالة سحب تبويب بالماوس نقية: ضغط، حركة، إفلات/إلغاء.
/// نقرة بلا تجاوز العتبة لا تنقل شيئًا مهما مرّ المؤشر
/// فوق تبويب آخر بعدها؛ النقل يحدث عند إفلات بعد سحب
/// فعلي فقط، وEsc يلغي. المضيف يغذّي أحداث ماوس حقيقية
/// إن أتاحها المحرك؛ بلا أحداث يبقى هذا منطقًا مختبرًا
/// لا ادعاء سحب يعمل (VIS-02).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DragSession {
    pub from: usize,
    start_x: i32,
    pub dragging: bool,
    pub insert_index: usize,
}

impl DragSession {
    #[must_use]
    pub fn press(from: usize, x: i32) -> Self {
        Self {
            from,
            start_x: x,
            dragging: false,
            insert_index: from,
        }
    }

    /// حركة مؤشر: تبدأ السحب بعد العتبة وتحدّث موضع الهبوط.
    pub fn on_move(&mut self, x: i32, centers: &[i32], rtl: bool) {
        if !self.dragging && (x - self.start_x).abs() < DRAG_THRESHOLD_PX {
            return;
        }
        self.dragging = true;
        self.insert_index = drag_insert_index(centers, x, rtl);
    }

    /// إفلات: Some(ترتيب جديد) إن كان سحبًا فعليًا، وNone
    /// لنقرة (المضيف يفعّل التبويب كالمعتاد).
    #[must_use]
    pub fn release(self, order: &[usize], pinned_count: usize) -> Option<Vec<usize>> {
        self.dragging
            .then(|| move_tab(order, pinned_count, self.from, self.insert_index))
    }

    /// إلغاء (Esc/خروج المؤشر): لا نقل أبدًا.
    #[must_use]
    pub fn cancel(self) -> Option<Vec<usize>> {
        None
    }
}

/// اقتراحات نافذة خاصة (VIS-12): لا سجل ولا إشارات
/// **بنيويًا** — الدالة لا تستقبلهما أصلًا، فلا تسرب
/// بقراءة كود فقط؛ صفحات داخلية وتبويبات النافذة نفسها
/// وبحث أخير. المضيف الخاص يجب أن ينادي هذه لا العامة.
#[must_use]
pub fn omnibox_suggestions_private(
    query: &str,
    internal: &[(String, String)],
    open_tabs: &[(String, String, i32)],
) -> Vec<Suggestion> {
    omnibox_suggestions_with_tabs(query, &[], &[], internal, open_tabs)
}

/// عرض رقاقة مجموعة (CLOSE-02): الاسم كاملًا ما أمكن
/// ضمن حد أقصى، وحشو أفقي عندنا 8 لكل جهة؛ يُرجع
/// (العرض، يُقصّ الاسم بنقاط حذف؟) ليُظهر المضيف الاسم
/// الكامل عند التمرير عند القصّ بدل قصّ صامت.
#[must_use]
pub fn group_chip_layout(name_width_px: i32, max_width_px: i32) -> (i32, bool) {
    const CHIP_PADDING_H: i32 = 8; // عندنا
    let wanted = name_width_px.max(0) + CHIP_PADDING_H * 2;
    if wanted <= max_width_px {
        (wanted, false)
    } else {
        (max_width_px.max(CHIP_PADDING_H * 2), true)
    }
}

/// حداثة كاش favicon (CLOSE-08): صالح 7 أيام من آخر
/// جلب في مسارَي تغيّر الأصل وتغيّر رابط الأيقونة معًا؛
/// ساعة متراجعة أو غياب طابع = غير صالح فيُعاد الجلب.
pub const FAVICON_CACHE_TTL_SECS: i64 = 7 * 24 * 3600;

#[must_use]
pub fn favicon_cache_fresh(fetched_unix: i64, now_unix: i64) -> bool {
    fetched_unix > 0
        && now_unix >= fetched_unix
        && now_unix - fetched_unix <= FAVICON_CACHE_TTL_SECS
}

// ---------- قائمة داكنة بدل CEF البيضاء (TEAM12) ----------

/// صف قائمة تطبيق/سياق: تسمية واختصار وقائمة فرعية
/// وحالة. النموذج والرسم HTML هنا في shell؛ ربطه
/// بمضيف CEF (استبدال قائمة Alloy البيضاء بسطح HTML/
/// Views داكن) عمل فريق المضيف — لا ادعاء أن قائمة
/// المضيف الحالية صارت داكنة بهذا وحده.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuItem {
    pub label: String,
    pub shortcut: String,
    pub submenu: bool,
    pub separator: bool,
    pub enabled: bool,
    pub checked: bool,
}

impl MenuItem {
    #[must_use]
    pub fn new(label: &str, shortcut: &str) -> Self {
        Self {
            label: label.to_owned(),
            shortcut: shortcut.to_owned(),
            submenu: false,
            separator: false,
            enabled: true,
            checked: false,
        }
    }
    #[must_use]
    pub fn submenu(label: &str) -> Self {
        Self {
            submenu: true,
            ..Self::new(label, "")
        }
    }
    #[must_use]
    pub const fn separator() -> Self {
        Self {
            label: String::new(),
            shortcut: String::new(),
            submenu: false,
            separator: true,
            enabled: false,
            checked: false,
        }
    }
}

fn esc_html(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// قائمة التطبيق العربية كما لقطة TEAM11 (نفس العناصر/
/// الترتيب المعروض) لعرضها داكنة؛ لا عناصر مخترعة
/// فوق المعروض، ولا VPN/Leo/محفظة هنا (فرقها).
#[must_use]
pub fn app_menu_items_ar() -> Vec<MenuItem> {
    vec![
        MenuItem::new("تبويب جديد", "Ctrl+T"),
        MenuItem::new("نافذة جديدة", "Ctrl+N"),
        MenuItem::new("نافذة خاصة جديدة", "Ctrl+Shift+N"),
        MenuItem::separator(),
        MenuItem::new("السجل", ""),
        MenuItem::new("التنزيلات", ""),
        MenuItem::submenu("الإشارات"),
        MenuItem::separator(),
        MenuItem::submenu("تكبير"),
        MenuItem::submenu("طباعة وPDF"),
        MenuItem::new("بحث في الصفحة", "Ctrl+F"),
        MenuItem::separator(),
        MenuItem::submenu("منتجات ONYX"),
        MenuItem::separator(),
        MenuItem::new("إظهار التبويبات العمودية", ""),
        MenuItem::new("إظهار الشريط الجانبي", ""),
        MenuItem::submenu("أدوات أخرى"),
        MenuItem::new("كلمات المرور والملء التلقائي", ""),
        MenuItem::new("أسطح المضيف", ""),
        MenuItem::new("الإعدادات", ""),
        MenuItem::submenu("مساعدة"),
        MenuItem::separator(),
        MenuItem::new("خروج", ""),
    ]
}

/// HTML/CSS قائمة داكنة كاملة بذاتها: أسود/ذهبي،
/// تسمية عند بداية الاتجاه واختصار عند نهايته (منطقي
/// RTL/LTR بلا أرقام جهة)، سهم فرعية يشير لنهاية
/// الاتجاه، تمرير داخلي عند تجاوز ارتفاع النافذة
/// (`menu_fit`) بدل قصّ آخر عنصر. بلا سكربت/موارد.
#[must_use]
pub fn render_dark_menu_html(items: &[MenuItem], rtl: bool, window_height: i32) -> String {
    use crate::brave_layout::{
        menu_content_height, menu_fit, MENU_ITEM_HEIGHT, MENU_PADDING, MENU_RADIUS,
        MENU_SEPARATOR_HEIGHT, MENU_WIDTH,
    };
    let separators = items.iter().filter(|i| i.separator).count();
    let rows = items.len() - separators;
    let content = menu_content_height(rows, separators);
    let (height, scroll) = menu_fit(window_height, 80, content, 8);
    let mut body = String::new();
    for item in items {
        if item.separator {
            body.push_str("<div class=\"sep\" role=\"separator\"></div>");
            continue;
        }
        let arrow = if item.submenu {
            "<span class=\"arrow\" aria-hidden=\"true\">›</span>"
        } else {
            ""
        };
        let check = if item.checked { "✓ " } else { "" };
        let disabled = if item.enabled {
            ""
        } else {
            " aria-disabled=\"true\""
        };
        body.push_str(&format!(
            "<div class=\"item{}\" role=\"menuitem\"{disabled}>\
             <span class=\"label\">{check}{}</span>\
             <span class=\"shortcut\">{}</span>{arrow}</div>",
            if item.enabled { "" } else { " disabled" },
            esc_html(&item.label),
            esc_html(&item.shortcut),
        ));
    }
    let (dir, lang) = if rtl { ("rtl", "ar") } else { ("ltr", "en") };
    // سهم الفرعية: في RTL يشير يسارًا (نهاية الاتجاه).
    let arrow_transform = if rtl { "transform:scaleX(-1);" } else { "" };
    format!(
        "<!DOCTYPE html><html lang=\"{lang}\" dir=\"{dir}\"><head><meta charset=\"utf-8\">\
         <title>ONYX RUST — قائمة</title><style>\
         *{{box-sizing:border-box}}body{{margin:0;background:{bg};\
         font-family:system-ui,'Noto Sans Arabic',sans-serif}}\
         .menu{{width:{MENU_WIDTH}px;height:{height}px;overflow-y:{overflow};\
         background:{menu_bg};color:{text};border:1px solid {border};\
         border-top:2px solid {gold};border-radius:{MENU_RADIUS}px;\
         padding:{MENU_PADDING}px;box-shadow:0 18px 48px rgba(0,0,0,.55)}}\
         .item{{display:flex;align-items:center;gap:16px;\
         min-height:{MENU_ITEM_HEIGHT}px;padding:0 12px;border-radius:8px;\
         font-size:14px;cursor:pointer}}\
         .item:hover{{background:{hover}}}\
         .item.disabled{{color:{disabled};cursor:default}}\
         .label{{flex:1;text-align:start;white-space:nowrap;\
         overflow:hidden;text-overflow:ellipsis}}\
         .shortcut{{color:{shortcut};font-size:12px;direction:ltr;\
         unicode-bidi:embed}}\
         .arrow{{color:{shortcut};display:inline-block;{arrow_transform}}}\
         .sep{{height:1px;background:{sep};margin:{sep_margin}px 8px}}\
         </style></head><body><nav class=\"menu\" role=\"menu\" \
         aria-label=\"قائمة التطبيق\">{body}</nav></body></html>",
        bg = crate::theme::BACKGROUND.css(),
        menu_bg = crate::theme::MENU_BG.css(),
        text = crate::theme::MENU_TEXT.css(),
        border = crate::theme::MENU_BORDER.css(),
        gold = crate::theme::ACCENT.css(),
        hover = crate::theme::MENU_HOVER_BG.css(),
        disabled = crate::theme::MENU_DISABLED_TEXT.css(),
        shortcut = crate::theme::MENU_SHORTCUT.css(),
        sep = crate::theme::MENU_SEPARATOR.css(),
        overflow = if scroll { "auto" } else { "hidden" },
        sep_margin = (MENU_SEPARATOR_HEIGHT - 1) / 2,
    )
}

/// موضع قائمة سياق داكنة عند نقطة النقر (TEAM13):
/// في RTL تنفتح القائمة يسارًا من النقر (نهايتها عند
/// النقر) وفي LTR يمينًا، ثم تُحبس داخل النافذة بهامش
/// 8. رأسيًا تحت النقر، وتنقلب فوقه إن لم تتسع تحت،
/// وتُحبس أخيرًا داخل النافذة فلا يُقصّ أولها/آخرها.
/// الإحداثيات إحداثيات نافذة المضيف الحي نفسه.
#[must_use]
pub fn menu_anchor(
    window_width: i32,
    window_height: i32,
    menu_width: i32,
    menu_height: i32,
    click_x: i32,
    click_y: i32,
    rtl: bool,
) -> (i32, i32) {
    const MARGIN: i32 = 8; // هامش حافة عندنا معلن
    let max_x = (window_width - menu_width - MARGIN).max(MARGIN);
    let x = if rtl { click_x - menu_width } else { click_x }.clamp(MARGIN, max_x);
    let below = click_y;
    let y = if below + menu_height <= window_height - MARGIN {
        below
    } else {
        // انقلب فوق النقر كما قوائم Chromium عند قاع
        // النافذة، بدل قصّ آخر عنصر.
        click_y - menu_height
    };
    let max_y = (window_height - menu_height - MARGIN).max(MARGIN);
    (x, y.clamp(MARGIN, max_y))
}

/// ارتفاع صف القائمة الداكنة عند ضيق النافذة
/// (TEAM13): يبدأ من `MENU_ITEM_HEIGHT` وينكمش
/// خطوتين حتى يظهر كل صف وفاصل داخل المتاح، بحد
/// أدنى 24 (عندنا معلن) — انكماش معلن لا قصّ صامت
/// لآخر أمر كما لقطة TEAM12. `chrome` مجموع الخط
/// الذهبي والحشو الرأسي حول الصفوف.
#[must_use]
pub fn menu_row_height(rows: usize, separators: usize, available: i32, chrome: i32) -> i32 {
    use crate::brave_layout::{MENU_ITEM_HEIGHT, MENU_SEPARATOR_HEIGHT};
    let mut row_h = MENU_ITEM_HEIGHT;
    while row_h > 24
        && chrome + rows as i32 * row_h + separators as i32 * MENU_SEPARATOR_HEIGHT > available
    {
        row_h -= 2;
    }
    row_h
}

// ---------- تخطيط widgets NTP وازدحامها (TEAM12) ----------

/// أين تسكن بطاقة الإحصاء وشرائح التخصيص: زوايا منطقية
/// متقابلة عند الاتساع، وتكديس أسفل المحتوى عند الضيق
/// حتى لا تتصادم مع البلاطات/بعضها في RTL أو LTR.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NtpCorners {
    Opposite,
    Stacked,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NtpLayout {
    pub search_width: i32,
    pub tiles_per_row: usize,
    pub corners: NtpCorners,
}

#[must_use]
pub fn ntp_layout(window_width: i32, tile_count: usize) -> NtpLayout {
    use crate::brave_layout::{
        NTP_CORNERS_MIN_WIDTH, NTP_SEARCH_MAX_WIDTH, NTP_TILE_GAP, NTP_TILE_WIDTH,
    };
    let inner = (window_width - 32).max(0);
    let per_row = ((inner + NTP_TILE_GAP) / (NTP_TILE_WIDTH + NTP_TILE_GAP)).max(1) as usize;
    NtpLayout {
        search_width: NTP_SEARCH_MAX_WIDTH.min(inner),
        tiles_per_row: per_row.min(tile_count.max(1)),
        corners: if window_width >= NTP_CORNERS_MIN_WIDTH {
            NtpCorners::Opposite
        } else {
            NtpCorners::Stacked
        },
    }
}

/// HTML شريط تبويبات تجريبي من هندسة `tab_strip_layout`
/// نفسها (حبة نشطة بحد ذهبي، غير نشطة ذائبة، بحث/جديد
/// بلا قصّ) للقطة فحص؛ الرسم الحي عند المضيف/egui.
#[must_use]
pub fn render_tab_strip_html(titles: &[&str], active: usize, rtl: bool, width: i32) -> String {
    let layout = tab_strip_layout(width, titles.len(), rtl);
    let mut pills = String::new();
    for (i, title) in titles.iter().enumerate() {
        let style = tab_pill_style(i == active, false);
        let border = style.border.map_or_else(
            || {
                if style.separator_visible {
                    format!(
                        "1px solid transparent;border-inline-end:1px solid {}",
                        crate::theme::MENU_SEPARATOR.css()
                    )
                } else {
                    "1px solid transparent".to_owned()
                }
            },
            |c| format!("1px solid {}", c.css()),
        );
        pills.push_str(&format!(
            "<div class=\"pill\" style=\"inset-inline-start:{}px;width:{}px;\
             background:{};color:{};border:{border}\">\
             <span class=\"diamond\">◆</span><span class=\"t\">{}</span>\
             <span class=\"x\">×</span></div>",
            // موضع منطقي من بداية الاتجاه ليعمل CSS وحده.
            if rtl {
                width - layout.pill_x[i] - layout.tab_width
            } else {
                layout.pill_x[i]
            },
            layout.tab_width,
            style.bg.css(),
            style.text.css(),
            esc_html(title),
        ));
    }
    let (dir, lang) = if rtl { ("rtl", "ar") } else { ("ltr", "en") };
    format!(
        "<!DOCTYPE html><html lang=\"{lang}\" dir=\"{dir}\"><head><meta charset=\"utf-8\">\
         <title>ONYX RUST — تبويبات</title><style>\
         *{{box-sizing:border-box}}body{{margin:0;background:{bg};\
         font-family:system-ui,'Noto Sans Arabic',sans-serif}}\
         .strip{{position:relative;width:{width}px;height:{strip_h}px;\
         background:{bg}}}\
         .pill{{position:absolute;top:{y}px;height:{h}px;\
         border-radius:{radius}px;display:flex;align-items:center;\
         gap:8px;padding:0 {pad}px;font-size:13px}}\
         .pill .t{{flex:1;text-align:start;white-space:nowrap;\
         overflow:hidden;text-overflow:ellipsis}}\
         .diamond{{color:{gold};font-size:11px}}\
         .x{{color:{muted}}}\
         .btn{{position:absolute;top:{y}px;width:32px;height:{h}px;\
         display:grid;place-items:center;color:{text};font-size:16px}}\
         </style></head><body><div class=\"strip\">\
         <div class=\"btn\" style=\"inset-inline-start:8px\"><svg width=\"16\" height=\"16\" viewBox=\"0 0 24 24\" fill=\"none\" aria-hidden=\"true\"><path d=\"M5 9l7 7 7-7\" stroke=\"currentColor\" stroke-width=\"2\" stroke-linecap=\"round\"/></svg></div>\
         {pills}\
         <div class=\"btn\" style=\"inset-inline-start:{new_logical}px\">+</div>\
         </div></body></html>",
        bg = crate::theme::TAB_STRIP_BG.css(),
        gold = crate::theme::ACCENT.css(),
        muted = crate::theme::TEXT_MUTED.css(),
        text = crate::theme::TEXT.css(),
        strip_h = crate::brave_layout::TAB_STRIP_HEIGHT,
        y = layout.pill_y,
        h = layout.pill_height,
        radius = crate::brave_layout::TAB_PILL_RADIUS,
        pad = crate::brave_layout::TAB_PADDING,
        new_logical = if rtl {
            width - layout.new_tab_x - 32
        } else {
            layout.new_tab_x
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn move_tab_respects_pinned_region() {
        let order = vec![10, 11, 12, 13, 14];
        // مثبتان في المقدمة: نقل غير مثبت لا يدخل منطقتهما.
        assert_eq!(move_tab(&order, 2, 4, 0), vec![10, 11, 14, 12, 13]);
        // ومثبت لا يخرج منها.
        assert_eq!(move_tab(&order, 2, 0, 4), vec![11, 10, 12, 13, 14]);
        assert_eq!(move_tab(&order, 2, 2, 4), vec![10, 11, 13, 14, 12]);
        assert_eq!(move_tab(&order, 0, 9, 0), order);
    }

    #[test]
    fn pin_insert_and_group_runs() {
        assert_eq!(pin_insert_index(2, true), 2);
        assert_eq!(pin_insert_index(3, false), 2);
        assert_eq!(
            group_runs(&[0, 1, 1, 0, 2, 2, 2, 0]),
            vec![(1, 3, 1), (4, 7, 2)]
        );
        assert!(group_runs(&[0, 0]).is_empty());
    }

    #[test]
    fn suggestions_rank_and_dedupe() {
        let history = vec![
            ("https://example.com/git".into(), "Git guide".into()),
            ("https://github.com/".into(), "GitHub".into()),
            ("https://github.com/".into(), "GitHub again".into()),
        ];
        let bookmarks = vec![("GitLab".into(), "https://gitlab.com/".into())];
        let internal = vec![("Settings".into(), "onyx://settings".into())];
        let s = omnibox_suggestions("git", &history, &bookmarks, &internal);
        assert_eq!(s[0].kind, SuggestionKind::Typed);
        assert_eq!(s.last().unwrap().kind, SuggestionKind::Search);
        // مضيف يبدأ بالمكتوب يتقدم، ولا تكرار لرابط github.
        assert_eq!(
            s.iter().filter(|x| x.url == "https://github.com/").count(),
            1
        );
        assert!(s.iter().any(|x| x.kind == SuggestionKind::Bookmark));
        assert!(s.len() <= 8);
        let s2 = omnibox_suggestions("sett", &[], &[], &internal);
        assert!(s2.iter().any(|x| x.kind == SuggestionKind::Internal));
        assert!(omnibox_suggestions("  ", &history, &bookmarks, &internal).is_empty());
    }

    #[test]
    fn rtl_mirrors_chrome() {
        assert_eq!(chrome_order(4, false), vec![0, 1, 2, 3]);
        assert_eq!(chrome_order(4, true), vec![3, 2, 1, 0]);
        assert!(back_arrow_points_right(true));
        assert!(!back_arrow_points_right(false));
    }

    #[test]
    fn group_colors_cycle_and_contrast() {
        // أول مجموعة (معرّف 1) رمادية kGrey كما الأصل،
        // والثانية زرقاء kBlue؛ لا إزاحة تجعل الأولى زرقاء.
        assert_eq!(group_color(1), ((0x5f, 0x63, 0x68), false));
        assert_eq!(group_color(2), ((0x8a, 0xb4, 0xf8), true));
        assert!(group_color(4).1); // أصفر: نص أسود
        assert_eq!(group_color(9), ((0xf9, 0xab, 0x78), true)); // kOrange تاسع
        assert_eq!(group_color(10), group_color(1));
        assert_eq!(group_color(0), group_color(1));
    }

    #[test]
    fn drag_insert_respects_direction() {
        let centers = [100, 300, 500];
        assert_eq!(drag_insert_index(&centers, 50, false), 0);
        assert_eq!(drag_insert_index(&centers, 350, false), 2);
        assert_eq!(drag_insert_index(&centers, 900, false), 2);
        // RTL: العرض من اليمين، المؤشر يسار مركزين = ثالث منطقيًا.
        assert_eq!(drag_insert_index(&[500, 300, 100], 250, true), 2);
        assert_eq!(drag_insert_index(&[], 10, false), 0);
    }

    fn fake_png(w: u32, h: u32) -> Vec<u8> {
        let mut v = vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];
        v.extend_from_slice(&13u32.to_be_bytes());
        v.extend_from_slice(b"IHDR");
        v.extend_from_slice(&w.to_be_bytes());
        v.extend_from_slice(&h.to_be_bytes());
        v.extend_from_slice(&[8, 6, 0, 0, 0, 0, 0, 0, 0]);
        v
    }

    #[test]
    fn favicon_choice_and_cache_name() {
        let urls = vec![
            "https://x.example/icon.svg".to_string(),
            "https://x.example/favicon.ico".to_string(),
            "https://x.example/icon.png".to_string(),
        ];
        assert_eq!(choose_favicon_url(&urls).unwrap(), urls[2]);
        assert_eq!(
            choose_favicon_url(&["https://x.example/i.svg".into()]).unwrap(),
            "https://x.example/i.svg"
        );
        assert!(choose_favicon_url(&["https://x.example/i.gif".into()]).is_none());
        assert!(choose_favicon_url(&["javascript:alert(1)".into()]).is_none());
        assert!(choose_favicon_url(&["https://user@x.example/i.png".into()]).is_none());
        assert_eq!(
            default_favicon_url("https://x.example:8443/a?b=1").unwrap(),
            "https://x.example:8443/favicon.ico"
        );
        assert!(default_favicon_url("onyx://newtab").is_none());
        let a = favicon_cache_name("https://X.example/page").unwrap();
        assert_eq!(a, favicon_cache_name("https://x.example/other").unwrap());
        assert_ne!(a, favicon_cache_name("http://x.example/").unwrap());
        assert!(a.ends_with(".img") && !a.contains("x.example"));
    }

    #[test]
    fn favicon_normalize_png_ico_and_rejects() {
        let png = fake_png(32, 32);
        assert_eq!(normalize_favicon(&png).unwrap(), png);
        assert!(normalize_favicon(&fake_png(1024, 32)).is_none());
        assert!(normalize_favicon(b"<svg xmlns='x'></svg>").is_none()); // فارغ: لا رسم
        let svg_png = normalize_favicon(
            br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><rect width="10" height="10" fill="#f00"/></svg>"##,
        )
        .unwrap();
        assert_eq!(png_dimensions(&svg_png), Some((64, 64)));
        assert!(normalize_favicon(&[]).is_none());
        // ICO بمدخل PNG مضمّن ومدخل BMP: يُستخرج PNG.
        let mut ico = vec![0, 0, 1, 0, 2, 0];
        let bmp_off = 6 + 32;
        let png_off = bmp_off + 4;
        ico.extend_from_slice(&[16, 16, 0, 0, 1, 0, 32, 0]);
        ico.extend_from_slice(&4u32.to_le_bytes());
        ico.extend_from_slice(&(bmp_off as u32).to_le_bytes());
        ico.extend_from_slice(&[32, 32, 0, 0, 1, 0, 32, 0]);
        ico.extend_from_slice(&(png.len() as u32).to_le_bytes());
        ico.extend_from_slice(&(png_off as u32).to_le_bytes());
        ico.extend_from_slice(b"BMP!");
        ico.extend_from_slice(&png);
        assert_eq!(normalize_favicon(&ico).unwrap(), png);
        // data URL: PNG صغير معروف الترميز (1x1 شفاف حقيقي).
        let data = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8Xw8AAwMCAO+ip1sAAAAASUVORK5CYII=";
        let decoded = normalize_favicon_data_url(data).unwrap();
        assert_eq!(png_dimensions(&decoded), Some((1, 1)));
        assert!(normalize_favicon_data_url("data:text/html;base64,PHNjcmlwdD4=").is_none());
    }

    #[test]
    fn suggestions_open_tab_multitoken_and_frequency() {
        let history = vec![
            ("https://example.com/rust-book".into(), "Rust Book".into()),
            ("https://example.com/rust-book".into(), "Rust Book".into()),
            ("https://example.com/rust-book".into(), "Rust Book".into()),
            ("https://other.example/rust".into(), "Rust".into()),
        ];
        let tabs = vec![("GitHub".to_string(), "https://github.com/".to_string(), 3)];
        let s = omnibox_suggestions_with_tabs("git", &history, &[], &[], &tabs);
        let tab = s
            .iter()
            .find(|x| x.kind == SuggestionKind::OpenTab)
            .unwrap();
        assert_eq!(tab.tab_index, 3);
        // كلمتان متفرقتان في العنوان/الرابط تطابقان، وغياب
        // كلمة يرفض.
        let s2 = omnibox_suggestions("book rust", &history, &[], &[]);
        assert!(s2.iter().any(|x| x.url.contains("rust-book")));
        let s3 = omnibox_suggestions("book python", &history, &[], &[]);
        assert!(!s3.iter().any(|x| x.kind == SuggestionKind::History));
        // لا تكرار لرابط السجل رغم ثلاث زيارات.
        assert_eq!(s2.iter().filter(|x| x.url.contains("rust-book")).count(), 1);
    }

    #[test]
    fn group_color_index_choice() {
        assert_eq!(group_color_by_index(0), group_color(1));
        assert_eq!(group_color_by_index(9), group_color_by_index(0));
        assert_eq!(group_color_by_index(-1), group_color_by_index(8)); // التفاف للبرتقالي
        assert_ne!(group_color_by_index(1), group_color_by_index(2));
    }
    #[test]
    fn tab_pill_filled_active_and_hover() {
        let a = tab_pill_style(true, false);
        assert!(a.filled_active && a.radius == 8);
        // بند 33: نشط داكن مرتفع بنص أبيض كما المرجع
        // المحسن، لا أبيض ممتلئ.
        assert_eq!(a.bg, crate::theme::SURFACE_HOVER);
        assert_eq!(a.text, crate::theme::WHITE);
        assert_ne!(
            tab_pill_style(false, true).bg,
            tab_pill_style(false, false).bg
        );
        assert!(!tab_pill_style(false, true).filled_active);
        // TEAM12: حد ذهبي كامل للنشط وحده، وفاصل لغير
        // النشطة غير الممرورة فقط.
        assert_eq!(a.border, Some(crate::theme::ACCENT));
        assert!(!a.separator_visible);
        assert_eq!(tab_pill_style(false, false).border, None);
        assert!(tab_pill_style(false, false).separator_visible);
        assert!(!tab_pill_style(false, true).separator_visible);
    }

    #[test]
    fn team12_tab_strip_rtl_no_clip_no_overlap() {
        for rtl in [true, false] {
            let l = tab_strip_layout(1280, 4, rtl);
            assert_eq!(l.tab_width, 240);
            assert!(!l.overflow);
            assert_eq!((l.pill_y, l.pill_height), (4, 32));
            // كل حبة داخل النافذة وبلا تداخل، وبحث/جديد
            // كاملان داخل الحواف.
            let mut spans: Vec<(i32, i32)> =
                l.pill_x.iter().map(|&x| (x, x + l.tab_width)).collect();
            spans.sort_unstable();
            for w in spans.windows(2) {
                assert!(w[0].1 < w[1].0, "overlap {spans:?}");
            }
            assert!(spans[0].0 >= 0 && spans[3].1 <= 1280);
            assert!(l.search_x >= 0 && l.search_x + 32 <= 1280);
            assert!(l.new_tab_x >= 0 && l.new_tab_x + 32 <= 1280);
        }
        // RTL: أول تبويب أقصى اليمين وبحث عند الحافة اليمنى.
        let rtl = tab_strip_layout(1280, 4, true);
        assert!(rtl.pill_x[0] > rtl.pill_x[3]);
        assert_eq!(rtl.search_x, 1280 - 40);
        // ازدحام: 20 تبويبًا عند 1280 فيض معلن لا قصّ صامت.
        let crowded = tab_strip_layout(1280, 20, true);
        assert_eq!(crowded.tab_width, 48);
        assert!(crowded.overflow);
        let html = render_tab_strip_html(&["تبويب جديد", "Wikipedia"], 0, true, 1280);
        assert!(html.contains("dir=\"rtl\"") && html.contains("#ffcc00"));
        assert!(!html.contains("<script"));
    }

    #[test]
    fn team12_dark_menu_rtl_and_scroll() {
        let items = app_menu_items_ar();
        let html = render_dark_menu_html(&items, true, 800);
        // داكنة بهوية ONYX لا بيضاء CEF.
        assert!(html.contains(crate::theme::MENU_BG.css().as_str()));
        assert!(html.contains("#ffcc00"));
        assert!(!html.contains("background:#ffffff"));
        assert!(html.contains("dir=\"rtl\""));
        assert!(html.contains("تبويب جديد") && html.contains("Ctrl+T"));
        assert!(html.contains("scaleX(-1)")); // سهم فرعية RTL
        assert!(!html.contains("<script") && !html.contains("<link"));
        // نافذة قصيرة: تمرير داخلي بدل قصّ «خروج».
        let short = render_dark_menu_html(&items, true, 480);
        assert!(short.contains("overflow-y:auto"));
        assert!(short.contains("خروج"));
        // هروب HTML في التسميات.
        let evil = render_dark_menu_html(&[MenuItem::new("<b>x</b>", "")], false, 800);
        assert!(!evil.contains("<b>x</b>"));
    }

    #[test]
    fn team13_context_menu_anchor_rtl_ltr_and_flip() {
        // RTL: تنفتح يسارًا من النقر، نهايتها عند النقر.
        assert_eq!(menu_anchor(1280, 800, 320, 400, 900, 200, true), (580, 200));
        // LTR: تنفتح يمينًا من النقر.
        assert_eq!(
            menu_anchor(1280, 800, 320, 400, 900, 200, false),
            (900, 200)
        );
        // حبس عند الحواف بهامش 8 في الاتجاهين.
        assert_eq!(menu_anchor(1280, 800, 320, 400, 100, 200, true).0, 8);
        assert_eq!(menu_anchor(1280, 800, 320, 400, 1200, 200, false).0, 952);
        // قرب القاع: تنقلب فوق النقر فلا يُقصّ آخرها.
        assert_eq!(menu_anchor(1280, 800, 320, 400, 900, 700, true), (580, 300));
        // قائمة أطول من النافذة: تُحبس عند الأعلى.
        assert_eq!(menu_anchor(1280, 800, 320, 900, 900, 700, false).1, 8);
    }

    #[test]
    fn team13_menu_row_height_shrinks_not_clips() {
        // متسعة: الارتفاع الكامل 36.
        assert_eq!(menu_row_height(10, 2, 708, 14), 36);
        // قائمة التطبيق (21 صفًا/5 فواصل) عند 800:
        // تنكمش حتى يدخل الكل في المتاح.
        let h = menu_row_height(21, 5, 708, 14);
        assert!((24..36).contains(&h), "h={h}");
        assert!(14 + 21 * h + 5 * 9 <= 708);
        // ضيق شديد: حد أدنى معلن 24 لا صفر/قصّ.
        assert_eq!(menu_row_height(40, 5, 300, 14), 24);
    }

    #[test]
    fn team12_ntp_layout_crowding() {
        let wide = ntp_layout(1280, 6);
        assert_eq!(wide.search_width, 540); // قيمة Brave
        assert_eq!(wide.corners, NtpCorners::Opposite);
        assert_eq!(wide.tiles_per_row, 6);
        let narrow = ntp_layout(480, 6);
        assert_eq!(narrow.corners, NtpCorners::Stacked);
        assert!(narrow.search_width <= 448);
        assert!(narrow.tiles_per_row < 6);
        assert_eq!(ntp_layout(360, 0).tiles_per_row, 1);
    }

    #[test]
    fn drag_click_is_not_reorder() {
        let order = vec![10, 11, 12, 13];
        let centers = [50, 150, 250, 350];
        // نقرة: حركة 2px ثم إفلات فوق موضع آخر = لا نقل.
        let mut d = DragSession::press(0, 50);
        d.on_move(52, &centers, false);
        assert!(!d.dragging);
        assert_eq!(d.release(&order, 0), None);
        // سحب فعلي لليمين ثم إفلات = نقل لموضع الهبوط.
        let mut d = DragSession::press(0, 50);
        d.on_move(210, &centers, false);
        assert!(d.dragging);
        assert_eq!(d.release(&order, 0), Some(vec![11, 12, 10, 13]));
        // إلغاء بعد سحب = لا نقل.
        let mut d = DragSession::press(3, 350);
        d.on_move(60, &centers, false);
        assert_eq!(d.cancel(), None);
        // مثبت مسحوب لا يخرج من منطقة المثبتة.
        let mut d = DragSession::press(0, 50);
        d.on_move(340, &centers, false);
        assert_eq!(d.release(&order, 2), Some(vec![11, 10, 12, 13]));
    }

    #[test]
    fn private_suggestions_have_no_history_or_bookmarks() {
        // VIS-12: حتى لو وُجد سجل في النافذة العادية،
        // دالة الخاصة لا تستقبله فلا يظهر؛ داخلي/تبويب فقط.
        let internal = vec![("الإعدادات".into(), "onyx://settings".into())];
        let s = omnibox_suggestions_private("git", &internal, &[]);
        assert!(s
            .iter()
            .all(|x| matches!(x.kind, SuggestionKind::Typed | SuggestionKind::Search)));
        let s = omnibox_suggestions_private("الإعدادات", &internal, &[]);
        assert!(s.iter().any(|x| x.kind == SuggestionKind::Internal));
    }

    #[test]
    fn group_chip_and_favicon_freshness() {
        assert_eq!(group_chip_layout(40, 120), (56, false));
        assert_eq!(group_chip_layout(200, 120), (120, true));
        assert!(favicon_cache_fresh(1_000, 1_000 + FAVICON_CACHE_TTL_SECS));
        assert!(!favicon_cache_fresh(
            1_000,
            1_000 + FAVICON_CACHE_TTL_SECS + 1
        ));
        assert!(!favicon_cache_fresh(0, 1_000));
        assert!(!favicon_cache_fresh(2_000, 1_000));
    }
}
