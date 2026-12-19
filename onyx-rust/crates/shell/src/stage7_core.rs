//! مرحلة 7 — منطق نقي قابل للاختبار: Speedreader (استخراج
//! قراءة فعلي من HTML)، أخبار RSS/Atom من مصادر يختارها
//! المستخدم، Playlist محلية، ترجمة ومساعد ONYX RUST بحد
//! خدمة صريح (خدمتنا الخاصة حين تقوم أو خدمة يضبطها
//! المستخدم بنفسه؛ لا endpoint Brave ولا مفتاحها ولا
//! وجهتها — بند 25)، ومزامنة محلية مشفرة بملف.
//!
//! الدراسة من مصدر Brave (بند 23، التفاصيل في
//! `docs/CORE-STAGE7-AR.md`): Speedreader في
//! `components/speedreader` (تقطير في العارض + Rust FFI +
//! تفضيلات سمة/خط/عرض عمود/TTS)، الترجمة في
//! `components/translate` (واجهة Chromium وخدمة الترجمة
//! ليست في السورس)، الأخبار في
//! `components/brave_news` (قنوات وخلاصات مباشرة RSS
//! ومحرك ترتيب)، Playlist في `components/playlist`
//! (كشف وسائط في العارض وقوائم محلية وتنزيل/بث)، المساعد
//! في `components/ai_chat` (خدمة واشتراك ونماذج مخصصة
//! BYOM بـendpoint_url وmodel_request_name)،
//! والمزامنة في `components/brave_sync` (بذرة 32 بايت
//! وEd25519 وNaCl secretbox وكلمات BIP39 وخادم مزامنة
//! ليس في السورس). أعدنا بناء ما يمكن محليًا بصدق بطريقتنا
//! الأقل، وحدود الخدمة مكتوبة لا مخفية.
//!
//! ربط C6-S7 بالكريتات المترجمة (حيث يثبت التطابق فقط):
//! تلميح قابلية قراءة الرابط وأسماء prefs من `speedreader`،
//! خريطة mime↔امتداد ومعرّف القائمة الافتراضية من
//! `playlist`، قرار التفعيل الافتراضي حسب اللغة من `news`،
//! بوابة الترجمة التلقائية من `translate`، قرارا تفعيل
//! المساعد/سجله من `ai-chat`، ومحقق QR من `sync`. ما لا مقابل
//! له في الكريتات (استخراج HTML، تحليل RSS، BYOM، حزمة
//! الملف المشفرة) يبقى إعادة بناء محلية معلنة، ولا تُوصَل
//! ثوابت نطاقات Brave كوجهات خدمة (بندا 6 و25؛ وضبط
//! endpoint على نطاق Brave مرفوض في `validate_service_endpoint`). الاعتماديات
//! الست يضيفها المنسق إلى `crates/shell/Cargo.toml`
//! (ملكيته في هذه الموجة)؛ التفاصيل في
//! `docs/TEAM6-S7-AR.md`.

use onyx_rust_ai_chat::{
    default_build_flags, is_ai_chat_enabled, is_ai_chat_history_enabled, AiChatFeatures,
    Platform as AiChatPlatform,
};
use onyx_rust_news::is_user_in_default_enabled_locale;
use onyx_rust_playlist::{
    get_file_extension_for_mimetype, get_mime_type_for_file_extension, K_DEFAULT_PLAYLIST_ID,
};
use onyx_rust_speedreader::pref_names::{
    K_SPEEDREADER_PREF_COLUMN_WIDTH, K_SPEEDREADER_PREF_FONT_SIZE, K_SPEEDREADER_PREF_THEME,
};
use onyx_rust_speedreader::{is_url_looks_readable, Gurl};
use onyx_rust_sync::{
    validate_qr_data_json, QrCodeDataValidationResult, CURRENT_QR_CODE_DATA_VERSION,
};
use onyx_rust_translate::{should_auto_translate, TranslateFeatures};

use crate::vault::{
    decrypt_with_password_for, encrypt_with_password_for, sealed_needs_upgrade, PURPOSE_SYNC_BUNDLE,
};

// ---------- هروب حقول ملفات البروفايل ----------

#[must_use]
pub fn esc_field(v: &str) -> String {
    let mut out = String::with_capacity(v.len());
    for c in v.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            _ => out.push(c),
        }
    }
    out
}

#[must_use]
pub fn unesc_field(v: &str) -> String {
    let mut out = String::with_capacity(v.len());
    let mut chars = v.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('t') => out.push('\t'),
                Some('n') => out.push('\n'),
                Some('r') => out.push('\r'),
                Some('\\') => out.push('\\'),
                Some(other) => {
                    out.push('\\');
                    out.push(other);
                }
                None => out.push('\\'),
            }
        } else {
            out.push(c);
        }
    }
    out
}

// ---------- HTML: كيانات ونص ----------

#[must_use]
pub fn decode_entities(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(pos) = rest.find('&') {
        out.push_str(&rest[..pos]);
        let tail = &rest[pos..];
        let Some(end) = tail.find(';').filter(|e| *e <= 12) else {
            out.push('&');
            rest = &tail[1..];
            continue;
        };
        let ent = &tail[1..end];
        let decoded: Option<String> = match ent {
            "amp" => Some("&".into()),
            "lt" => Some("<".into()),
            "gt" => Some(">".into()),
            "quot" => Some("\"".into()),
            "apos" | "#39" => Some("'".into()),
            "nbsp" => Some(" ".into()),
            "mdash" => Some("—".into()),
            "ndash" => Some("–".into()),
            "hellip" => Some("…".into()),
            "laquo" => Some("«".into()),
            "raquo" => Some("»".into()),
            _ => ent
                .strip_prefix("#x")
                .or_else(|| ent.strip_prefix("#X"))
                .and_then(|h| u32::from_str_radix(h, 16).ok())
                .or_else(|| ent.strip_prefix('#').and_then(|d| d.parse().ok()))
                .and_then(char::from_u32)
                .map(|c| c.to_string()),
        };
        match decoded {
            Some(d) => {
                out.push_str(&d);
                rest = &tail[end + 1..];
            }
            None => {
                out.push('&');
                rest = &tail[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

fn ascii_lower_bytes(s: &str) -> Vec<u8> {
    s.bytes().map(|b| b.to_ascii_lowercase()).collect()
}

/// حذف أقسام وسم كاملة (script/style/nav...) من HTML.
fn remove_sections(html: &str, tags: &[&str]) -> String {
    let mut current = html.to_string();
    for tag in tags {
        loop {
            let lower = ascii_lower_bytes(&current);
            let open_pat = format!("<{tag}");
            let Some(start) = find_bytes(&lower, open_pat.as_bytes(), 0) else {
                break;
            };
            // الوسم يجب أن ينتهي بمسافة أو > أو / حتى لا نمسح <navigation>
            let after = start + open_pat.len();
            if after < lower.len()
                && !(lower[after] == b'>'
                    || lower[after] == b'/'
                    || lower[after].is_ascii_whitespace())
            {
                break;
            }
            let close_pat = format!("</{tag}>");
            let end = find_bytes(&lower, close_pat.as_bytes(), after)
                .map(|i| i + close_pat.len())
                .unwrap_or(current.len());
            current.replace_range(start..end, " ");
        }
    }
    current
}

fn find_bytes(hay: &[u8], needle: &[u8], from: usize) -> Option<usize> {
    if needle.is_empty() || hay.len() < needle.len() || from > hay.len() - needle.len() {
        return None;
    }
    (from..=hay.len() - needle.len()).find(|&i| &hay[i..i + needle.len()] == needle)
}

/// نص HTML بلا وسوم، بفواصل أسطر عند حدود الكتل.
#[must_use]
pub fn html_to_text(html: &str) -> String {
    let mut out = String::with_capacity(html.len() / 2);
    let mut in_tag = false;
    let lower = ascii_lower_bytes(html);
    let bytes = html.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'<' {
            // تعليق
            if lower[i..].starts_with(b"<!--") {
                if let Some(end) = find_bytes(&lower, b"-->", i + 4) {
                    i = end + 3;
                    continue;
                }
                break;
            }
            in_tag = true;
            // حدود كتل = سطر جديد
            let rest = &lower[i..];
            for pat in [
                &b"</p>"[..],
                b"</div>",
                b"</li>",
                b"</h1>",
                b"</h2>",
                b"</h3>",
                b"</h4>",
                b"</blockquote>",
                b"<br",
                b"</tr>",
                b"</article>",
                b"</section>",
            ] {
                if rest.starts_with(pat) {
                    out.push('\n');
                    break;
                }
            }
            i += 1;
            continue;
        }
        if bytes[i] == b'>' {
            in_tag = false;
            i += 1;
            continue;
        }
        if !in_tag {
            // انسخ حرف UTF-8 كاملًا
            let ch_len = utf8_len(bytes[i]);
            let end = (i + ch_len).min(bytes.len());
            if let Ok(s) = std::str::from_utf8(&bytes[i..end]) {
                out.push_str(s);
            }
            i = end;
            continue;
        }
        i += 1;
    }
    let decoded = decode_entities(&out);
    normalize_ws_lines(&decoded)
}

fn utf8_len(b: u8) -> usize {
    if b < 0x80 {
        1
    } else if b >> 5 == 0b110 {
        2
    } else if b >> 4 == 0b1110 {
        3
    } else {
        4
    }
}

#[must_use]
pub fn normalize_ws_lines(s: &str) -> String {
    let mut lines: Vec<String> = Vec::new();
    for line in s.lines() {
        let collapsed = line.split_whitespace().collect::<Vec<_>>().join(" ");
        if !collapsed.is_empty() {
            lines.push(collapsed);
        }
    }
    lines.join("\n")
}

fn attr_value(tag_html: &str, attr: &str) -> Option<String> {
    let lower = ascii_lower_bytes(tag_html);
    let pat = format!("{attr}=");
    let mut from = 0;
    while let Some(pos) = find_bytes(&lower, pat.as_bytes(), from) {
        // قبل اسم السمة مسافة (لا data-src عند طلب src)
        if pos > 0 && !lower[pos - 1].is_ascii_whitespace() {
            from = pos + pat.len();
            continue;
        }
        let rest = &tag_html[pos + pat.len()..];
        let rest = rest.trim_start();
        if let Some(stripped) = rest.strip_prefix('"') {
            return stripped.split('"').next().map(str::to_string);
        }
        if let Some(stripped) = rest.strip_prefix('\'') {
            return stripped.split('\'').next().map(str::to_string);
        }
        return rest
            .split(|c: char| c.is_whitespace() || c == '>')
            .next()
            .map(str::to_string);
    }
    None
}

/// سلطة بلا بيانات اعتماد: `user:pass@host` تصبح `host`
/// حتى لا تتسرب كلمة سر في رابط وسائط/صفحة محفوظ أو
/// مُزامَن. يعيد `None` لمضيف فارغ.
fn authority_without_userinfo(authority: &str) -> Option<&str> {
    let host = authority.rsplit('@').next().unwrap_or("");
    if host.is_empty() {
        None
    } else {
        Some(host)
    }
}

/// رابط صفحة آمن للحفظ/المزامنة: http/https فقط، بلا
/// بيانات اعتماد وبلا query/fragment (قد تحمل رموز
/// جلسة). أي رابط آخر (داخلي/غير صالح) يصبح فارغًا.
#[must_use]
pub fn sanitize_page_url(url: &str) -> String {
    let url = url.trim();
    let Some((scheme, rest)) = url.split_once("://") else {
        return String::new();
    };
    let scheme = scheme.to_ascii_lowercase();
    if scheme != "http" && scheme != "https" {
        return String::new();
    }
    let authority_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let Some(authority) = authority_without_userinfo(&rest[..authority_end]) else {
        return String::new();
    };
    let path = rest[authority_end..].split(['?', '#']).next().unwrap_or("");
    format!("{scheme}://{authority}{path}")
}

#[must_use]
pub fn resolve_url(base: &str, href: &str) -> Option<String> {
    let href = decode_entities(href.trim());
    if href.is_empty()
        || href.starts_with('#')
        || href.chars().any(|c| c.is_whitespace() || c.is_control())
        || href.contains('\\')
    {
        return None;
    }
    // أي مخطط صريح غير http/https مرفوض (javascript:/data:/
    // blob:/file:/onyx:…)، والمخطط غير حساس لحالة الأحرف
    // فلا يتحول `HTTPS://…/v.mp4` لرابط نسبي مكسور.
    if let Some((scheme, rest)) = href.split_once("://") {
        let scheme = scheme.to_ascii_lowercase();
        if scheme != "http" && scheme != "https" {
            return None;
        }
        let authority_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
        let authority = authority_without_userinfo(&rest[..authority_end])?;
        return Some(format!("{scheme}://{authority}{}", &rest[authority_end..]));
    }
    if let Some((scheme, _)) = href.split_once(':') {
        let scheme_ok = !scheme.is_empty()
            && scheme
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'));
        if scheme_ok && !href.starts_with('/') {
            return None;
        }
    }
    let (scheme, rest) = base.split_once("://")?;
    let scheme = scheme.to_ascii_lowercase();
    if scheme != "http" && scheme != "https" {
        return None;
    }
    let raw_authority = rest.split(['/', '?', '#']).next()?;
    let authority = authority_without_userinfo(raw_authority)?;
    if let Some(stripped) = href.strip_prefix("//") {
        let authority_end = stripped.find(['/', '?', '#']).unwrap_or(stripped.len());
        let authority = authority_without_userinfo(&stripped[..authority_end])?;
        return Some(format!(
            "{scheme}://{authority}{}",
            &stripped[authority_end..]
        ));
    }
    if href.starts_with('/') {
        return Some(format!("{scheme}://{authority}{href}"));
    }
    // نسبي لمجلد الصفحة
    let path = rest[raw_authority.len()..]
        .split(['?', '#'])
        .next()
        .unwrap_or("/");
    let dir = path.rfind('/').map(|i| &path[..=i]).unwrap_or("/");
    Some(format!("{scheme}://{authority}{dir}{href}"))
}

// ---------- عناوين داخلية: ما اكتُشف من الويب لا يجلبها ----------

/// أجزاء رابط http/https بقدر ما تحتاجه فحوص هذا الملف:
/// (المخطط صغير الأحرف، المضيف بلا منفذ/أقواس، المسار).
/// `None` لأي رابط غير http/https أو بمضيف فارغ/مشفّر
/// بالنسبة المئوية (المضيف الحقيقي لا يحمل `%`؛ وجودها
/// محاولة إخفاء مضيف عن الفحص).
fn http_url_parts(url: &str) -> Option<(String, String, String)> {
    let url = url.trim();
    let (scheme, rest) = url.split_once("://")?;
    let scheme = scheme.to_ascii_lowercase();
    if scheme != "http" && scheme != "https" {
        return None;
    }
    let authority_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let authority = authority_without_userinfo(&rest[..authority_end])?;
    let host = if let Some(stripped) = authority.strip_prefix('[') {
        // IPv6 حرفي: [::1] أو [::1]:8080
        let (inside, after) = stripped.split_once(']')?;
        if !after.is_empty() && !after.starts_with(':') {
            return None;
        }
        inside.to_string()
    } else {
        authority
            .rsplit_once(':')
            .filter(|(_, port)| !port.is_empty() && port.bytes().all(|b| b.is_ascii_digit()))
            .map(|(host, _)| host)
            .unwrap_or(authority)
            .to_string()
    };
    if host.is_empty() || host.contains('%') || host.chars().any(char::is_whitespace) {
        return None;
    }
    let path = rest[authority_end..]
        .split(['?', '#'])
        .next()
        .unwrap_or("")
        .to_string();
    Some((scheme, host.to_ascii_lowercase(), path))
}

/// رابط http/https سليم الشكل للحفظ/الجلب: مخطط معروف،
/// مضيف غير فارغ بلا `%`/مسافات/تحكم، منفذ رقمي ضمن
/// النطاق إن وُجد، وبلا بيانات اعتماد وبلا fragment.
/// لا يحكم على خصوصية المضيف: إضافة المستخدم اليدوية
/// لخدمته المحلية مشروعة، والحجب على ما اكتُشف من الويب
/// أو ورد من حزمة خارجية (`discovered_url_allowed`).
#[must_use]
pub fn http_url_is_well_formed(url: &str) -> bool {
    let url = url.trim();
    if url.chars().any(|c| c.is_whitespace() || c.is_control())
        || url.contains('#')
        || url.contains('\\')
    {
        return false;
    }
    let Some((_, rest)) = url.split_once("://") else {
        return false;
    };
    let authority = rest.split(['/', '?']).next().unwrap_or("");
    if authority.is_empty() || authority.contains('@') {
        return false;
    }
    if let Some(stripped) = authority.strip_prefix('[') {
        let Some((inside, after)) = stripped.split_once(']') else {
            return false;
        };
        if inside.parse::<std::net::Ipv6Addr>().is_err() {
            return false;
        }
        return match after.strip_prefix(':') {
            None => after.is_empty(),
            Some(port) => port.parse::<u32>().is_ok_and(|p| (1..=65535).contains(&p)),
        };
    }
    let (host, port) = match authority.rsplit_once(':') {
        Some((host, port)) => (host, Some(port)),
        None => (authority, None),
    };
    if let Some(port) = port {
        if !port.parse::<u32>().is_ok_and(|p| (1..=65535).contains(&p)) {
            return false;
        }
    }
    !host.is_empty()
        && !host.contains('%')
        && !host.starts_with(['.', '-'])
        && !host.ends_with('-')
        && !host.contains("..")
        && host
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '.' | '-' | '_'))
        && http_url_parts(url).is_some()
}

/// تطبيع مخطط رابط http/https لأحرف صغيرة قبل الحفظ،
/// حتى لا يُرفض `HTTPS://…` اليدوي ولا يُحفظ بصيغتين.
#[must_use]
pub fn normalize_http_url_scheme(url: &str) -> String {
    let url = url.trim();
    match url.split_once("://") {
        Some((scheme, rest))
            if scheme.eq_ignore_ascii_case("http") || scheme.eq_ignore_ascii_case("https") =>
        {
            format!("{}://{rest}", scheme.to_ascii_lowercase())
        }
        _ => url.to_string(),
    }
}

/// تحليل IPv4 بصيغ `inet_aton` التي يقبلها Chromium
/// ويقنّنها قبل الاتصال: `127.1` و`2130706433` و
/// `0x7f000001` و`0177.0.0.1` كلها 127.0.0.1. فحص
/// النقطة العشرية وحدها يترك بابًا مفتوحًا لعنوان داخلي
/// متنكر. `None` لما ليس IPv4 بهذه الصيغ.
fn parse_ipv4_aton(host: &str) -> Option<u32> {
    let parts: Vec<&str> = host.split('.').collect();
    if parts.is_empty() || parts.len() > 4 {
        return None;
    }
    let mut values: Vec<u64> = Vec::with_capacity(parts.len());
    for part in &parts {
        if part.is_empty() {
            return None;
        }
        let value = if let Some(hex) = part.strip_prefix("0x").or_else(|| part.strip_prefix("0X")) {
            if hex.is_empty() {
                return None;
            }
            u64::from_str_radix(hex, 16).ok()?
        } else if part.len() > 1 && part.starts_with('0') {
            u64::from_str_radix(part, 8).ok()?
        } else {
            if !part.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            part.parse::<u64>().ok()?
        };
        values.push(value);
    }
    // دلالات inet_aton: كل جزء عدا الأخير بايت واحد،
    // والأخير يملأ البايتات الباقية.
    let last_max: u64 = match values.len() {
        1 => u32::MAX as u64,
        2 => 0x00FF_FFFF,
        3 => 0x0000_FFFF,
        _ => 0xFF,
    };
    if values[..values.len() - 1].iter().any(|v| *v > 0xFF) || *values.last().unwrap() > last_max {
        return None;
    }
    let mut addr: u32 = 0;
    for (i, value) in values.iter().enumerate() {
        if i + 1 == values.len() {
            addr |= *value as u32;
        } else {
            addr |= (*value as u32) << (24 - 8 * i);
        }
    }
    Some(addr)
}

fn ipv4_is_non_public(addr: u32) -> bool {
    let [a, b, _, _] = addr.to_be_bytes();
    matches!(a, 0 | 10 | 127)
        || (a == 100 && (64..=127).contains(&b)) // CGNAT 100.64/10
        || (a == 169 && b == 254) // link-local (ومنها بيانات السحابة)
        || (a == 172 && (16..=31).contains(&b))
        || (a == 192 && b == 168)
        || (a == 192 && b == 0) // 192.0.0/24 و192.0.2/24 توثيق
        || (a == 198 && (b == 18 || b == 19 || b == 51)) // قياس/توثيق
        || (a == 203 && b == 0) // 203.0.113/24 توثيق
        || a >= 224 // multicast ومحجوز وبث عام
}

fn ipv6_is_non_public(addr: std::net::Ipv6Addr) -> bool {
    let seg = addr.segments();
    if addr.is_loopback() || addr.is_unspecified() || addr.is_multicast() {
        return true;
    }
    // IPv4-mapped ‏::ffff:a.b.c.d يحكم عليه عنوانه الرباعي.
    if seg[..5] == [0, 0, 0, 0, 0] && seg[5] == 0xFFFF {
        return ipv4_is_non_public(((seg[6] as u32) << 16) | seg[7] as u32);
    }
    (seg[0] & 0xFFC0) == 0xFE80 // link-local fe80::/10
        || (seg[0] & 0xFE00) == 0xFC00 // unique-local fc00::/7
        || (seg[0] == 0x2001 && seg[1] == 0x0DB8) // توثيق
        || seg[0] == 0x0100 // discard-only 100::/64 تقريبًا ببادئته
}

/// هل مضيف الرابط عنوان داخلي/محلي/محجوز لا يجوز أن
/// تصل إليه صفحة ويب عبر اكتشافنا (REV3-05)؟ يشمل
/// صيغ IPv4 المتنكرة وIPv6 و`localhost` ونطاقات
/// mDNS/الداخلية وأسماء intranet بلا نقطة. اسم عام
/// يحلّ DNSيًا لعنوان داخلي (rebinding) لا يُكشف هنا؛
/// حدّه طبقة الشبكة في المضيف وموثق في وثيقة الفريق.
#[must_use]
pub fn url_host_is_non_public(url: &str) -> bool {
    let Some((_, host, _)) = http_url_parts(url) else {
        return true; // غير المفهوم لا يُجلب اكتشافًا
    };
    let host = host.trim_end_matches('.');
    if host == "localhost"
        || host.ends_with(".localhost")
        || host.ends_with(".local")
        || host.ends_with(".internal")
        || host.ends_with(".home.arpa")
        || !host.contains('.') && !host.contains(':')
    {
        return true;
    }
    if let Ok(v6) = host.parse::<std::net::Ipv6Addr>() {
        return ipv6_is_non_public(v6);
    }
    if let Some(v4) = parse_ipv4_aton(host) {
        return ipv4_is_non_public(v4);
    }
    // مضيف يبدو رقميًا ولا يُحلَّل: متنكر أو تالف، لا عام.
    host.chars()
        .all(|c| c.is_ascii_digit() || matches!(c, '.' | 'x' | 'X' | 'a'..='f' | 'A'..='F'))
        && host.chars().any(|c| c.is_ascii_digit())
}

/// هل يجوز قبول رابط اكتُشف من صفحة ويب (خلاصة/وسائط)
/// أو ورد في حزمة خارجية؟ العام يجوز؛ الداخلي يجوز فقط
/// إن كان من نفس مضيف الصفحة التي اكتُشف فيها (موقع
/// محلي يعرض وسائطه/خلاصته هو) — صفحة عامة تعلن
/// `127.0.0.1` أو عنوان LAN تُرفض ولو أكّد المستخدم
/// الإضافة الجماعية. `page_url` فارغ (حزمة مزامنة)
/// يعني العام فقط.
#[must_use]
pub fn discovered_url_allowed(page_url: &str, url: &str) -> bool {
    if !http_url_is_well_formed(url) {
        return false;
    }
    if !url_host_is_non_public(url) {
        return true;
    }
    let (Some((_, page_host, _)), Some((_, host, _))) =
        (http_url_parts(page_url), http_url_parts(url))
    else {
        return false;
    };
    page_host.trim_end_matches('.') == host.trim_end_matches('.')
}

/// أسماء بارامترات query تحمل سرًا عادة؛ تُنزع من روابط
/// الإشارات/السجل قبل دخول حزمة مزامنة أو خروجها منها،
/// فلا يسافر سر جلسة/مفتاح لبروفايل آخر ولو داخل حزمة
/// مشفرة. روابط الوسائط الموقّعة بـquery لا تمر هنا
/// لأن رمزها لازم للتشغيل (حد موثق).
const SECRET_QUERY_PARAMS: &[&str] = &[
    // كلمة مرور خزنة استيراد مرحلة 6 (C6-FIX-S67):
    // كانت غائبة فتمر في رابط إشارة/سجل داخل حزمة.
    "master",
    "passphrase",
    "password",
    "passwd",
    "pwd",
    "pass",
    "key",
    "api_key",
    "apikey",
    "access_token",
    "refresh_token",
    "id_token",
    "token",
    "secret",
    "auth",
    "authorization",
    "session",
    "sessionid",
    "session_id",
    "cookie",
    "private_key",
    "seed",
    "sync_code_hex",
];

/// فك ترميز النسبة المئوية بحدود: حتى 3 جولات، وكل
/// جولة على نص محدود الطول؛ لاكتشاف `onyx%3A%2F%2F`
/// و`passphrase%3D` المتنكرة في سطر مزامنة.
#[must_use]
pub fn percent_decode_bounded(s: &str) -> String {
    let mut current: String = s.chars().take(8192).collect();
    for _ in 0..3 {
        let bytes = current.as_bytes();
        let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
        let mut i = 0;
        let mut changed = false;
        while i < bytes.len() {
            if bytes[i] == b'%'
                && i + 2 < bytes.len()
                && (bytes[i + 1] as char).is_ascii_hexdigit()
                && (bytes[i + 2] as char).is_ascii_hexdigit()
            {
                let hex = &current[i + 1..i + 3];
                if let Ok(b) = u8::from_str_radix(hex, 16) {
                    out.push(b);
                    i += 3;
                    changed = true;
                    continue;
                }
            }
            out.push(bytes[i]);
            i += 1;
        }
        current = String::from_utf8_lossy(&out).into_owned();
        if !changed {
            break;
        }
    }
    current
}

/// نزع بيانات الاعتماد وبارامترات الأسرار والـfragment
/// من رابط قبل مزامنته؛ باقي الـquery يبقى كما هو.
#[must_use]
pub fn strip_secret_query_params(url: &str) -> String {
    let url = url.trim();
    let Some((scheme, rest)) = url.split_once("://") else {
        return url.to_string();
    };
    let scheme = scheme.to_ascii_lowercase();
    if scheme != "http" && scheme != "https" {
        return url.to_string();
    }
    let authority_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let Some(authority) = authority_without_userinfo(&rest[..authority_end]) else {
        return String::new();
    };
    let tail = &rest[authority_end..];
    let (path, query) = match tail.split_once('?') {
        Some((path, query)) => (path, Some(query.split('#').next().unwrap_or(""))),
        None => (tail.split('#').next().unwrap_or(""), None),
    };
    let kept: Vec<&str> = query
        .map(|q| {
            q.split('&')
                .filter(|pair| {
                    let name = pair.split('=').next().unwrap_or("");
                    let decoded = percent_decode_bounded(name).to_ascii_lowercase();
                    !SECRET_QUERY_PARAMS.contains(&decoded.as_str())
                })
                .collect()
        })
        .unwrap_or_default();
    if kept.is_empty() {
        format!("{scheme}://{authority}{path}")
    } else {
        format!("{scheme}://{authority}{path}?{}", kept.join("&"))
    }
}

// ---------- Speedreader: استخراج قراءة ----------

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BlockKind {
    Heading(u8),
    Paragraph,
    ListItem,
    Quote,
    Pre,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArticleBlock {
    pub kind: BlockKind,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Article {
    pub title: String,
    pub url: String,
    pub blocks: Vec<ArticleBlock>,
    pub word_count: usize,
    pub reading_minutes: usize,
}

/// مفاتيح تفضيلات القراءة بأسماء الأصل من كريت
/// `speedreader` المترجم، لا أسماء موازية من عندنا.
pub const READER_PREF_THEME: &str = K_SPEEDREADER_PREF_THEME;
pub const READER_PREF_FONT_SIZE: &str = K_SPEEDREADER_PREF_FONT_SIZE;
pub const READER_PREF_COLUMN_WIDTH: &str = K_SPEEDREADER_PREF_COLUMN_WIDTH;

/// تلميح الأصل من الرابط وحده (`IsURLLooksReadable` في
/// الكريت المترجم): هل يبدو الرابط مقالًا؟ إشارة عرض/
/// تسجيل فقط؛ استخراج المستخدم الصريح لا يُحجب بها،
/// وحكم النص المستخرج نفسه `Article::is_readable`.
#[must_use]
pub fn url_looks_readable_hint(url: &str) -> bool {
    let Some((_, host, path)) = http_url_parts(url) else {
        return false;
    };
    let gurl = Gurl::from_boundary_parts(true, !path.is_empty(), path, host);
    is_url_looks_readable(&gurl)
}

impl Article {
    /// قابل للقراءة بعتبة صريحة: نص كافٍ لا قائمة روابط.
    #[must_use]
    pub fn is_readable(&self) -> bool {
        let chars: usize = self.blocks.iter().map(|b| b.text.chars().count()).sum();
        chars >= 400 && self.blocks.len() >= 3
    }
    #[must_use]
    pub fn plain_text(&self) -> String {
        self.blocks
            .iter()
            .map(|b| b.text.as_str())
            .collect::<Vec<_>>()
            .join("\n\n")
    }
}

/// استخراج مقال من HTML الصفحة الفعلية: حذف ضجيج
/// (script/nav/header/footer/aside/form...) ثم كتل
/// العناوين والفقرات والقوائم والاقتباسات بترتيبها،
/// بلا تكرار وبلا فقرات قصيرة تافهة.
#[must_use]
pub fn extract_article(html: &str, url: &str) -> Article {
    let cleaned = remove_sections(
        html,
        &[
            "script", "style", "noscript", "svg", "nav", "header", "footer", "aside", "form",
            "button", "select", "textarea", "iframe", "object", "embed", "canvas",
        ],
    );
    let title = extract_tag_text(&cleaned, "title")
        .filter(|t| !t.is_empty())
        .or_else(|| extract_tag_text(&cleaned, "h1"))
        .unwrap_or_else(|| "بدون عنوان".to_string());
    let mut blocks: Vec<ArticleBlock> = Vec::new();
    let lower = ascii_lower_bytes(&cleaned);
    let mut i = 0usize;
    while i < cleaned.len() {
        if cleaned.as_bytes()[i] != b'<' {
            i += 1;
            continue;
        }
        let Some((tag, kind, min_len)) = block_tag_at(&lower, i) else {
            i += 1;
            continue;
        };
        let close_pat = format!("</{tag}>");
        let Some(close) = find_bytes(&lower, close_pat.as_bytes(), i) else {
            i += 1;
            continue;
        };
        let inner_start = cleaned[i..].find('>').map(|p| i + p + 1).unwrap_or(i);
        if inner_start > close {
            i = close + close_pat.len();
            continue;
        }
        if tag == "div"
            && (find_bytes(&lower, b"<p", inner_start).is_some_and(|p| p < close)
                || find_bytes(&lower, b"<div", inner_start).is_some_and(|p| p < close))
        {
            i += 1;
            continue;
        }
        let text = html_to_text(&cleaned[inner_start..close]);
        let text = normalize_ws_lines(&text).replace('\n', " ");
        let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
        if text.chars().count() >= min_len
            && !blocks.iter().any(|b: &ArticleBlock| b.text == text)
            && text != title
        {
            blocks.push(ArticleBlock { kind, text });
        }
        i = close + close_pat.len();
        if blocks.len() >= 400 {
            break;
        }
    }
    let word_count: usize = blocks
        .iter()
        .map(|b| b.text.split_whitespace().count())
        .sum();
    Article {
        title,
        // رابط المقال يُحفظ بلا query/اعتماد: قد تحمل
        // query الصفحة رمز جلسة، والمقال المحفوظ لا
        // يحتاجها (أسرار في URL لا تُحفظ عندنا).
        url: sanitize_page_url(url),
        blocks,
        word_count,
        reading_minutes: word_count.div_ceil(200).max(1),
    }
}

fn block_tag_at(lower: &[u8], i: usize) -> Option<(&'static str, BlockKind, usize)> {
    let rest = &lower[i..];
    let check = |pat: &[u8]| -> bool {
        rest.starts_with(pat)
            && rest
                .get(pat.len())
                .is_some_and(|b| *b == b'>' || *b == b'/' || b.is_ascii_whitespace())
    };
    if check(b"<h1") {
        Some(("h1", BlockKind::Heading(1), 3))
    } else if check(b"<h2") {
        Some(("h2", BlockKind::Heading(2), 3))
    } else if check(b"<h3") {
        Some(("h3", BlockKind::Heading(3), 3))
    } else if check(b"<h4") || check(b"<h5") || check(b"<h6") {
        // S7-09: مستوى العنوان محفوظ h5/h6 لا يُسحق إلى h4.
        let (tag, level) = if check(b"<h4") {
            ("h4", 4)
        } else if check(b"<h5") {
            ("h5", 5)
        } else {
            ("h6", 6)
        };
        Some((tag, BlockKind::Heading(level), 3))
    } else if check(b"<p") {
        Some(("p", BlockKind::Paragraph, 40))
    } else if check(b"<li") {
        Some(("li", BlockKind::ListItem, 20))
    } else if check(b"<blockquote") {
        Some(("blockquote", BlockKind::Quote, 20))
    } else if check(b"<pre") {
        Some(("pre", BlockKind::Pre, 10))
    } else if check(b"<div") {
        // S7-09: كتل div نصية طويلة بلا فقرات داخلية
        Some(("div", BlockKind::Paragraph, 120))
    } else {
        None
    }
}

fn extract_tag_text(html: &str, tag: &str) -> Option<String> {
    let lower = ascii_lower_bytes(html);
    let open = find_bytes(&lower, format!("<{tag}").as_bytes(), 0)?;
    let inner_start = html[open..].find('>').map(|p| open + p + 1)?;
    let close = find_bytes(&lower, format!("</{tag}>").as_bytes(), inner_start)?;
    let text = html_to_text(&html[inner_start..close]);
    Some(text.split_whitespace().collect::<Vec<_>>().join(" "))
}

// ---------- أخبار: RSS/Atom واكتشاف خلاصات ----------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewsFeed {
    pub url: String,
    pub title: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewsItem {
    pub feed_url: String,
    pub title: String,
    pub link: String,
    pub published: String,
    pub summary: String,
}

fn xml_tag_text(xml: &str, tag: &str) -> Option<String> {
    let lower = ascii_lower_bytes(xml);
    let open_pat = format!("<{tag}");
    let mut from = 0;
    loop {
        let open = find_bytes(&lower, open_pat.as_bytes(), from)?;
        let after = open + open_pat.len();
        if after < lower.len()
            && !(lower[after] == b'>' || lower[after] == b'/' || lower[after].is_ascii_whitespace())
        {
            from = after;
            continue;
        }
        let inner_start = xml[open..].find('>').map(|p| open + p + 1)?;
        if xml[open..inner_start].ends_with("/>") {
            return Some(String::new());
        }
        let close = find_bytes(&lower, format!("</{tag}>").as_bytes(), inner_start)?;
        let raw = &xml[inner_start..close];
        let raw = raw
            .trim()
            .strip_prefix("<![CDATA[")
            .and_then(|r| r.strip_suffix("]]>"))
            .unwrap_or(raw.trim());
        return Some(normalize_ws_lines(&html_to_text(raw)).replace('\n', " "));
    }
}

/// تحليل RSS 2.0 وAtom؛ روابط http/https فقط، بلا تكرار.
#[must_use]
pub fn parse_feed(xml: &str, feed_url: &str) -> Vec<NewsItem> {
    let mut items = Vec::new();
    let lower = ascii_lower_bytes(xml);
    for (open_pat, close_pat) in [("<item", "</item>"), ("<entry", "</entry>")] {
        let mut from = 0;
        while let Some(open) = find_bytes(&lower, open_pat.as_bytes(), from) {
            let Some(close) = find_bytes(&lower, close_pat.as_bytes(), open) else {
                break;
            };
            let chunk = &xml[open..close];
            from = close + close_pat.len();
            let title = xml_tag_text(chunk, "title").unwrap_or_default();
            let raw_link = xml_tag_text(chunk, "link")
                .filter(|l| !l.is_empty())
                .or_else(|| atom_link(chunk))
                .unwrap_or_default();
            // رابط الخبر يُحلّ على أساس رابط الخلاصة
            // (نسبي أو مطلق)، بلا بيانات اعتماد وبلا
            // بارامترات أسرار، ولا يدخل خبرٌ برابط داخلي
            // من خلاصة عامة (REV3-05): الخلاصة محتوى
            // ويب لا يوجّه متصفحنا لشبكة المستخدم.
            let Some(link) = resolve_url(feed_url, &raw_link)
                .map(|l| strip_secret_query_params(&l))
                .filter(|l| discovered_url_allowed(feed_url, l))
            else {
                continue;
            };
            if title.is_empty() {
                continue;
            }
            if items.iter().any(|it: &NewsItem| it.link == link) {
                continue;
            }
            let published = xml_tag_text(chunk, "pubdate")
                .or_else(|| xml_tag_text(chunk, "published"))
                .or_else(|| xml_tag_text(chunk, "updated"))
                .or_else(|| xml_tag_text(chunk, "dc:date"))
                .unwrap_or_default();
            let summary = xml_tag_text(chunk, "description")
                .or_else(|| xml_tag_text(chunk, "summary"))
                .or_else(|| xml_tag_text(chunk, "content:encoded"))
                .unwrap_or_default();
            let summary: String = summary.chars().take(400).collect();
            items.push(NewsItem {
                feed_url: feed_url.to_string(),
                title,
                link,
                published,
                summary,
            });
            if items.len() >= 100 {
                return items;
            }
        }
        if !items.is_empty() {
            break;
        }
    }
    items
}

fn atom_link(chunk: &str) -> Option<String> {
    let lower = ascii_lower_bytes(chunk);
    let mut from = 0;
    let mut fallback = None;
    while let Some(pos) = find_bytes(&lower, b"<link", from) {
        let end = chunk[pos..]
            .find('>')
            .map(|p| pos + p)
            .unwrap_or(chunk.len());
        let tag = &chunk[pos..end];
        if let Some(href) = attr_value(tag, "href") {
            let rel = attr_value(tag, "rel").unwrap_or_default();
            if rel.is_empty() || rel == "alternate" {
                return Some(decode_entities(&href));
            }
            fallback.get_or_insert(decode_entities(&href));
        }
        from = end + 1;
    }
    fallback
}

/// اكتشاف خلاصات معلنة في HTML الصفحة (link alternate).
#[must_use]
pub fn discover_feed_urls(html: &str, base_url: &str) -> Vec<String> {
    let lower = ascii_lower_bytes(html);
    let mut out: Vec<String> = Vec::new();
    let mut from = 0;
    while let Some(pos) = find_bytes(&lower, b"<link", from) {
        let end = html[pos..].find('>').map(|p| pos + p).unwrap_or(html.len());
        let tag = &html[pos..end];
        from = end + 1;
        let rel = attr_value(tag, "rel").unwrap_or_default().to_lowercase();
        let typ = attr_value(tag, "type").unwrap_or_default().to_lowercase();
        if rel.contains("alternate")
            && (typ.contains("rss") || typ.contains("atom") || typ.contains("xml"))
        {
            if let Some(href) = attr_value(tag, "href") {
                if let Some(url) = resolve_url(base_url, &href) {
                    // خلاصة داخلية تعلنها صفحة عامة لا
                    // تُعرض أصلًا للتأكيد (REV3-05).
                    if discovered_url_allowed(base_url, &url) && !out.contains(&url) {
                        out.push(url);
                    }
                }
            }
        }
        if out.len() >= 20 {
            break;
        }
    }
    out
}

// ---------- Playlist: كشف وسائط وقائمة محلية ----------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaylistItem {
    pub title: String,
    pub url: String,
    pub kind: String, // video|audio|stream
    pub page_url: String,
    pub added_unix: i64,
}

/// معرّف قائمة التشغيل الافتراضية من كريت `playlist`
/// المترجم (`kDefaultPlaylistId`)؛ قائمتنا المحلية
/// الواحدة هي هذه القائمة.
pub const DEFAULT_PLAYLIST_ID: &str = K_DEFAULT_PLAYLIST_ID;

/// نوع الوسائط من خريطة mime↔امتداد المترجمة في كريت
/// `playlist` (`mime_util` الأصل) أولًا: mime مدعوم
/// عند الأصل أو امتداد مدعوم عنده يحسم النوع، فلا
/// قوائم يدوية موازية حيث يثبت التطابق. بدائل shell
/// المعلنة بعدها لما لا مقابل له في خريطة الأصل ويشغّله
/// محركنا فعلًا (`.mov`/`.opus`/`.ogg` وmime عام
/// `video/*`/`audio/*` من وسم الصفحة نفسه).
#[must_use]
pub fn media_kind_for(url: &str, mime: &str) -> Option<&'static str> {
    let mime = mime
        .split(';')
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    if get_file_extension_for_mimetype(&mime).is_some() {
        return Some(if mime.contains("mpegurl") {
            "stream"
        } else if mime.starts_with("audio/") {
            "audio"
        } else {
            // video/* وapplication/ogg (ogx) عند الأصل.
            "video"
        });
    }
    let lower = url.to_ascii_lowercase();
    let path = lower.split(['?', '#']).next().unwrap_or(&lower);
    let extension = path.rsplit('.').next().unwrap_or("");
    if extension != path {
        if let Some(supported_mime) = get_mime_type_for_file_extension(extension) {
            return Some(if supported_mime.contains("mpegurl") {
                "stream"
            } else if supported_mime.starts_with("audio/") {
                "audio"
            } else {
                "video"
            });
        }
    }
    // بدائل shell خارج خريطة الأصل (معلنة لا مخفية).
    if mime.contains("mpegurl") || path.ends_with(".m3u8") {
        Some("stream")
    } else if path.ends_with(".mov") || mime.starts_with("video/") {
        Some("video")
    } else if path.ends_with(".opus") || path.ends_with(".ogg") || mime.starts_with("audio/") {
        Some("audio")
    } else {
        None
    }
}

/// كشف وسائط مباشرة في HTML: video/audio/source وog:video
/// وروابط ملفات وسائط. لا كشف شبكي ولا فك تشفير بث محمي.
#[must_use]
pub fn detect_media(html: &str, page_url: &str, page_title: &str) -> Vec<PlaylistItem> {
    let lower = ascii_lower_bytes(html);
    let mut out: Vec<PlaylistItem> = Vec::new();
    let push = |raw: &str, mime: &str, out: &mut Vec<PlaylistItem>| {
        if let Some(url) = resolve_url(page_url, raw) {
            // وسائط داخلية تعلنها صفحة عامة لا تُعرض
            // للتأكيد ولا تُشغَّل (REV3-05)؛ وسائط نفس
            // مضيف صفحة محلية تبقى مشروعة.
            if !discovered_url_allowed(page_url, &url) {
                return;
            }
            if let Some(kind) = media_kind_for(&url, mime) {
                if !out.iter().any(|it| it.url == url) {
                    out.push(PlaylistItem {
                        title: if page_title.is_empty() {
                            url.clone()
                        } else {
                            page_title.to_string()
                        },
                        url,
                        kind: kind.to_string(),
                        // لا query/بيانات اعتماد من رابط الصفحة
                        // في قائمة محفوظة تُزامَن لاحقًا.
                        page_url: sanitize_page_url(page_url),
                        added_unix: 0,
                    });
                }
            }
        }
    };
    for tag in ["video", "audio", "source", "a"] {
        let pat = format!("<{tag}");
        let mut from = 0;
        while let Some(pos) = find_bytes(&lower, pat.as_bytes(), from) {
            let end = html[pos..].find('>').map(|p| pos + p).unwrap_or(html.len());
            let tag_html = &html[pos..end];
            from = end + 1;
            let mime = attr_value(tag_html, "type").unwrap_or_default();
            for attr in ["src", "href"] {
                if let Some(v) = attr_value(tag_html, attr) {
                    push(&v, &mime, &mut out);
                }
            }
            if out.len() >= 50 {
                return out;
            }
        }
    }
    // og:video / og:audio
    let mut from = 0;
    while let Some(pos) = find_bytes(&lower, b"<meta", from) {
        let end = html[pos..].find('>').map(|p| pos + p).unwrap_or(html.len());
        let tag_html = &html[pos..end];
        from = end + 1;
        let prop = attr_value(tag_html, "property").unwrap_or_default();
        if prop.starts_with("og:video") || prop.starts_with("og:audio") {
            if let Some(v) = attr_value(tag_html, "content") {
                push(&v, "", &mut out);
            }
        }
    }
    out
}

// ---------- جسور قرارات الكريتات: أخبار/ترجمة/مساعد ----------

/// قرار الأصل من كريت `news` المترجم: هل تُفعَّل
/// الأخبار افتراضيًا للغة/بلد المستخدم؟ عندنا لا محتوى
/// افتراضي أصلًا (RSS يختاره المستخدم)، فالقرار للعرض
/// الصادق في الصفحة لا لبوابة جلب.
#[must_use]
pub fn news_default_enabled_for_locale(language_code: &str, country_code: &str) -> bool {
    is_user_in_default_enabled_locale(language_code, country_code)
}

/// تفكيك قيمة locale نظام (`ar_EG.UTF-8`، `en-US`،
/// `de_DE@euro`) إلى (لغة، بلد) بقدر ما يحتاجه قرار
/// الأصل؛ `C`/`POSIX`/الفارغ لا لغة لهما.
#[must_use]
pub fn parse_locale_value(value: &str) -> Option<(String, String)> {
    let value = value.trim();
    let value = value.split(['.', '@']).next().unwrap_or("");
    if value.is_empty() || value == "C" || value == "POSIX" {
        return None;
    }
    let mut parts = value.split(['_', '-']);
    let language = parts.next()?.to_ascii_lowercase();
    if language.len() < 2 || !language.bytes().all(|b| b.is_ascii_alphabetic()) {
        return None;
    }
    let country = parts.next().unwrap_or("").to_ascii_uppercase();
    Some((language, country))
}

/// بوابة الأصل من كريت `translate` المترجم بافتراضياته:
/// الترجمة التلقائية معطّلة، فاستخراج نص صفحة عندنا لا
/// يُرسل لخدمة أبدًا من نفسه؛ الإرسال فعل مستخدم صريح
/// لخدمته المضبوطة فقط. لا FeatureList عندنا بعد،
/// فالافتراضيات الحرفية هي المدخل المعلن.
#[must_use]
pub fn auto_translate_enabled_by_default() -> bool {
    let mut target = String::new();
    should_auto_translate(TranslateFeatures::DEFAULT, &mut target, |_| true)
}

fn ai_chat_platform() -> AiChatPlatform {
    #[cfg(target_os = "windows")]
    {
        AiChatPlatform::Windows
    }
    #[cfg(target_os = "macos")]
    {
        AiChatPlatform::MacOs
    }
    #[cfg(target_os = "linux")]
    {
        AiChatPlatform::Linux
    }
    #[cfg(target_os = "android")]
    {
        AiChatPlatform::Android
    }
    #[cfg(target_os = "ios")]
    {
        AiChatPlatform::Ios
    }
    #[cfg(not(any(
        target_os = "windows",
        target_os = "macos",
        target_os = "linux",
        target_os = "android",
        target_os = "ios"
    )))]
    {
        AiChatPlatform::Other
    }
}

fn ai_chat_default_features() -> AiChatFeatures {
    let platform = ai_chat_platform();
    // لسنا بناء أصل بلا مساعد، فأعلام البناء الافتراضية
    // بمدخل `false` هذا.
    let flags = default_build_flags(platform, false);
    AiChatFeatures::defaults(platform, flags.enable_ai_chat_tab_management_tool)
}

/// قرار كريت `ai-chat` بافتراضياته: هل مساعد ONYX RUST
/// مفعّل؟ بوابة إرسال BYOM عندنا؛ بوابتنا السحابية لم تقم
/// بعد ولا تُدّعى (بندا 6 و25).
#[must_use]
pub fn assistant_feature_enabled_by_default() -> bool {
    is_ai_chat_enabled(ai_chat_default_features())
}

/// هل سجل محادثة المساعد مفعّل افتراضيًا؟
/// بوابة حفظ المحادثة محليًا عندنا.
#[must_use]
pub fn assistant_history_enabled_by_default() -> bool {
    is_ai_chat_history_enabled(ai_chat_default_features())
}

// ---------- ترجمة: كشف لغة وتقطيع ومسرد محلي وحد خدمة ----------

#[must_use]
pub fn detect_language(text: &str) -> &'static str {
    let mut counts = [0usize; 7]; // ar he ru zh ja ko latin
    for c in text.chars() {
        match c {
            '\u{0600}'..='\u{06FF}' => counts[0] += 1,
            '\u{0590}'..='\u{05FF}' => counts[1] += 1,
            '\u{0400}'..='\u{04FF}' => counts[2] += 1,
            '\u{4E00}'..='\u{9FFF}' => counts[3] += 1,
            '\u{3040}'..='\u{30FF}' => counts[4] += 1,
            '\u{AC00}'..='\u{D7AF}' => counts[5] += 1,
            'a'..='z' | 'A'..='Z' => counts[6] += 1,
            _ => {}
        }
    }
    let script_codes = ["ar", "he", "ru", "zh", "ja", "ko"];
    let (best, &best_n) = counts[..6]
        .iter()
        .enumerate()
        .max_by_key(|(_, n)| *n)
        .unwrap_or((0, &0));
    if best_n >= 4 && best_n * 2 >= counts[6] {
        return script_codes[best];
    }
    if counts[6] < 4 {
        return "und";
    }
    let lower = format!(" {} ", text.to_lowercase());
    let stopwords: [(&str, &[&str]); 6] = [
        ("en", &[" the ", " and ", " is ", " of ", " to ", " in "]),
        ("fr", &[" le ", " la ", " et ", " est ", " de ", " les "]),
        ("es", &[" el ", " la ", " y ", " es ", " de ", " los "]),
        (
            "de",
            &[" der ", " die ", " und ", " ist ", " das ", " den "],
        ),
        ("pt", &[" o ", " a ", " e ", " de ", " que ", " do "]),
        ("it", &[" il ", " la ", " e ", " di ", " che ", " del "]),
    ];
    // S7-10: بلا كلمة دالة لا نخترع "en"؛ "und" صريحة
    // والمستدعي يرسل "auto" للخدمة.
    let mut best_code = "und";
    let mut best_score = 0;
    for (code, words) in stopwords {
        let score: usize = words.iter().map(|w| lower.matches(w).count()).sum();
        if score > best_score {
            best_score = score;
            best_code = code;
        }
    }
    best_code
}

/// تقطيع نص لقطع لا تتجاوز `max_chars` محرفًا أبدًا
/// (S7-02): تفضيل حدود الجمل ثم الكلمات، وكلمة واحدة
/// أطول من الحد تُقطع قطعًا صلبًا عند حد محرف حتى لا
/// تتجاوز قطعةٌ الحدَّ صامتًا. لا قطعة فارغة، وترتيب
/// المحتوى محفوظ كاملًا. `max_chars == 0` يعيد فارغًا.
#[must_use]
pub fn chunk_text(text: &str, max_chars: usize) -> Vec<String> {
    if max_chars == 0 {
        return Vec::new();
    }
    fn flush(chunks: &mut Vec<String>, current: &mut String, current_chars: &mut usize) {
        let trimmed = current.trim();
        if !trimmed.is_empty() {
            chunks.push(trimmed.to_string());
        }
        current.clear();
        *current_chars = 0;
    }
    let mut chunks = Vec::new();
    let mut current = String::new();
    let mut current_chars = 0usize;
    for sentence in text.split_inclusive(['.', '!', '?', '؟', '\n']) {
        let sentence_chars = sentence.chars().count();
        if current_chars + sentence_chars <= max_chars {
            current.push_str(sentence);
            current_chars += sentence_chars;
            continue;
        }
        flush(&mut chunks, &mut current, &mut current_chars);
        if sentence_chars <= max_chars {
            current.push_str(sentence);
            current_chars = sentence_chars;
            continue;
        }
        // جملة أطول من الحد: كلمات، وقطع صلب لكلمة أطول منه.
        for word in sentence.split_whitespace() {
            let word_chars = word.chars().count();
            if word_chars > max_chars {
                flush(&mut chunks, &mut current, &mut current_chars);
                let mut piece = String::new();
                let mut piece_chars = 0usize;
                for c in word.chars() {
                    if piece_chars == max_chars {
                        chunks.push(std::mem::take(&mut piece));
                        piece_chars = 0;
                    }
                    piece.push(c);
                    piece_chars += 1;
                }
                current = piece;
                current_chars = piece_chars;
                continue;
            }
            let separator = usize::from(!current.is_empty());
            if current_chars + separator + word_chars > max_chars {
                flush(&mut chunks, &mut current, &mut current_chars);
            }
            if !current.is_empty() {
                current.push(' ');
                current_chars += 1;
            }
            current.push_str(word);
            current_chars += word_chars;
        }
    }
    flush(&mut chunks, &mut current, &mut current_chars);
    chunks
}

/// مسرد محلي محدود جدًا (كلمات شائعة en↔ar) — ليس ترجمة
/// آلية ولا يُقدَّم على أنه كذلك؛ يعيد (النص، طابَق، الكل).
#[must_use]
pub fn glossary_translate(text: &str, target: &str) -> (String, usize, usize) {
    const EN_AR: &[(&str, &str)] = &[
        ("hello", "مرحبًا"),
        ("welcome", "أهلًا"),
        ("thanks", "شكرًا"),
        ("thank", "شكرًا"),
        ("yes", "نعم"),
        ("no", "لا"),
        ("home", "الرئيسية"),
        ("news", "أخبار"),
        ("today", "اليوم"),
        ("tomorrow", "غدًا"),
        ("yesterday", "أمس"),
        ("morning", "صباح"),
        ("night", "ليل"),
        ("good", "جيد"),
        ("new", "جديد"),
        ("world", "عالم"),
        ("book", "كتاب"),
        ("school", "مدرسة"),
        ("water", "ماء"),
        ("food", "طعام"),
        ("time", "وقت"),
        ("day", "يوم"),
        ("year", "سنة"),
        ("people", "الناس"),
        ("man", "رجل"),
        ("woman", "امرأة"),
        ("child", "طفل"),
        ("city", "مدينة"),
        ("country", "بلد"),
        ("language", "لغة"),
        ("computer", "حاسوب"),
        ("browser", "متصفح"),
        ("search", "بحث"),
        ("settings", "إعدادات"),
        ("download", "تنزيل"),
        ("history", "سجل"),
        ("bookmarks", "إشارات"),
        ("privacy", "خصوصية"),
        ("security", "أمان"),
        ("free", "مجاني"),
        ("open", "افتح"),
        ("close", "أغلق"),
        ("read", "اقرأ"),
        ("write", "اكتب"),
        ("learn", "تعلّم"),
        ("study", "ذاكر"),
        ("work", "عمل"),
        ("life", "حياة"),
        ("love", "حب"),
        ("peace", "سلام"),
    ];
    let mut matched = 0;
    let mut total = 0;
    let out: Vec<String> = text
        .split_whitespace()
        .map(|word| {
            total += 1;
            let core = word.trim_matches(|c: char| !c.is_alphanumeric());
            let found = if target == "ar" {
                EN_AR
                    .iter()
                    .find(|(en, _)| en.eq_ignore_ascii_case(core))
                    .map(|(_, ar)| *ar)
            } else if target == "en" {
                EN_AR.iter().find(|(_, ar)| *ar == core).map(|(en, _)| *en)
            } else {
                None
            };
            match found {
                Some(t) => {
                    matched += 1;
                    word.replace(core, t)
                }
                None => word.to_string(),
            }
        })
        .collect();
    (out.join(" "), matched, total)
}

// ---------- حد خدمة صريح: endpoint يضبطه المستخدم ----------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FetchSpec {
    pub method: String,
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: String,
}

impl FetchSpec {
    /// تسلسل للمضيف (حقول مهروبة بأسطر)؛ لا يُسجَّل أبدًا
    /// لأنه قد يحمل مفتاح المستخدم.
    #[must_use]
    pub fn serialize(&self) -> String {
        let mut out = format!("{}\t{}\n", esc_field(&self.method), esc_field(&self.url));
        for (k, v) in &self.headers {
            out += &format!("H\t{}\t{}\n", esc_field(k), esc_field(v));
        }
        out += &format!("B\t{}\n", esc_field(&self.body));
        out
    }
}

/// هل المضيف وجهة خدمة Brave (النطاق أو فرعي منه، بلا
/// حساسية حالة ونقطة أخيرة)؟ ضبط ترجمة/مساعد عليها مرفوض
/// صراحة (بند 25): لا نقاط Brave ولا مفاتيحها ولا وجهاتها
/// ولو كتبها المستخدم يدويًا أو زرعها ملف ضبط قديم، فلا
/// يصل مفتاح محفوظ إليها أبدًا.
#[must_use]
pub fn is_brave_service_host(host: &str) -> bool {
    let host = host.trim().trim_end_matches('.').to_ascii_lowercase();
    [
        "brave.com",
        "brave.app",
        "brave.software",
        "bravesoftware.com",
    ]
    .iter()
    .any(|domain| host == *domain || host.ends_with(&format!(".{domain}")))
}

/// endpoint خدمة صالح: https فقط، إلا http لخدمة محلية
/// على جهاز المستخدم نفسه (loopback بأي صيغة يقنّنها
/// المحرك). بلا userinfo وبلا query وبلا fragment:
/// query قد تحمل مفتاحًا يُحفظ نصيًا ويُعاد عرضه في
/// الصفحة (REV3-20)، والمفتاح مكانه حقل المفتاح
/// write-only. لا endpoint افتراضي عندنا، ووجهة Brave
/// مرفوضة دائمًا (بند 25)، وhttps لعنوان داخلي يبقى
/// اختيار مستخدم صريح لخدمته.
#[must_use]
pub fn validate_service_endpoint(url: &str) -> bool {
    let url = url.trim();
    if url.contains('?') || !http_url_is_well_formed(url) {
        return false;
    }
    let Some((scheme, host, _)) = http_url_parts(url) else {
        return false;
    };
    let host = host.trim_end_matches('.');
    if is_brave_service_host(host) {
        return false;
    }
    match scheme.as_str() {
        "https" => host.contains('.') || host.contains(':') || host == "localhost",
        "http" => {
            host == "localhost"
                || host.ends_with(".localhost")
                || host == "::1"
                || parse_ipv4_aton(host).is_some_and(|addr| addr >> 24 == 127)
        }
        _ => false,
    }
}

/// طلب ترجمة بصيغة LibreTranslate الشائعة
/// ‏{q, source, target} — صيغة يختارها المستخدم بخدمته،
/// لا خدمة Brave ولا Google عندنا.
#[must_use]
pub fn build_translate_request(
    endpoint: &str,
    api_key: &str,
    source: &str,
    target: &str,
    text: &str,
) -> Option<FetchSpec> {
    if !validate_service_endpoint(endpoint) || text.trim().is_empty() {
        return None;
    }
    let mut body = serde_json::json!({
        "q": text, "source": source, "target": target, "format": "text"
    });
    if !api_key.is_empty() {
        body["api_key"] = serde_json::Value::String(api_key.to_string());
    }
    Some(FetchSpec {
        method: "POST".into(),
        url: endpoint.trim().to_string(),
        headers: vec![("Content-Type".into(), "application/json".into())],
        body: body.to_string(),
    })
}

#[must_use]
pub fn parse_translate_response(body: &str) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(body).ok()?;
    for key in ["translatedText", "translation", "translated_text", "text"] {
        if let Some(s) = v.get(key).and_then(|x| x.as_str()) {
            if !s.is_empty() {
                return Some(s.to_string());
            }
        }
    }
    let arr = v
        .get("translations")
        .and_then(|x| x.as_array())
        .or_else(|| {
            v.get("data")
                .and_then(|d| d.get("translations"))
                .and_then(|x| x.as_array())
        })?;
    arr.first()
        .and_then(|first| {
            first
                .as_str()
                .or_else(|| first.get("text").and_then(|t| t.as_str()))
                .or_else(|| first.get("translatedText").and_then(|t| t.as_str()))
        })
        .map(str::to_string)
}

/// حد محارف قطعة الترجمة الواحدة (S7-02): النص الأطول
/// يُرسل قطعًا متسلسلة كلها، لا يُقتطع عند أول قطعة.
pub const TRANSLATE_CHUNK_MAX_CHARS: usize = 4500;
/// حد بايتات مواصفة الجلب المسلسلة عبر FFI (S7-15):
/// بفر المضيف 1MiB شاملًا صفر النهاية، و`write_out`
/// يرفض ما لا يتسع بـ-2. تجاوز الحد خطأ صريح قبل أي
/// إرسال، لا مواصفة مقطوعة تبدو كاملة.
pub const FETCH_SPEC_MAX_BYTES: usize = (1 << 20) - 1;
/// فاصل مواصفات القطع المتعددة في مواصفة جلب واحدة؛
/// المضيف يفصل عند `\n===\n` وينفذ بالترتيب.
pub const FETCH_SPEC_SEPARATOR: &str = "===\n";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TranslateError {
    EmptyText,
    InvalidEndpoint,
    SpecTooLarge {
        bytes: usize,
        limit: usize,
    },
    ChunkFailed {
        chunk: usize,
        total: usize,
        reason: String,
    },
    BadChunkResponse {
        chunk: usize,
        total: usize,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TranslateMergeError {
    InvalidTotal,
    MissingChunk { chunk: usize, total: usize },
    DuplicateChunk { chunk: usize, total: usize },
    ChunkOutOfRange { chunk: usize, total: usize },
}

/// طلبات ترجمة كل قطع النص بترتيبها (S7-02): الكل أو
/// لا شيء — endpoint غير صالح أو نص فارغ خطأ صريح،
/// ولا قائمة جزئية تُرسل بعض القطع وتسقط الباقي.
pub fn build_translate_requests(
    endpoint: &str,
    api_key: &str,
    source: &str,
    target: &str,
    text: &str,
) -> Result<Vec<FetchSpec>, TranslateError> {
    if !validate_service_endpoint(endpoint) {
        return Err(TranslateError::InvalidEndpoint);
    }
    if text.trim().is_empty() {
        return Err(TranslateError::EmptyText);
    }
    let chunks = chunk_text(text, TRANSLATE_CHUNK_MAX_CHARS);
    if chunks.is_empty() {
        return Err(TranslateError::EmptyText);
    }
    let mut specs = Vec::with_capacity(chunks.len());
    for chunk in &chunks {
        let spec = build_translate_request(endpoint, api_key, source, target, chunk)
            .ok_or(TranslateError::InvalidEndpoint)?;
        specs.push(spec);
    }
    Ok(specs)
}

/// تسلسل مواصفات قطع متعددة للمضيف بفاصل
/// `FETCH_SPEC_SEPARATOR`، مع رفض صريح إن تجاوز
/// المجموع حد FFI بدل اقتطاعه صامتًا (S7-15).
/// قائمة فارغة تعني لا جلب وتسلسلها فارغ.
pub fn serialize_fetch_specs(specs: &[FetchSpec]) -> Result<String, TranslateError> {
    let joined = specs
        .iter()
        .map(FetchSpec::serialize)
        .collect::<Vec<_>>()
        .join(FETCH_SPEC_SEPARATOR);
    if joined.len() > FETCH_SPEC_MAX_BYTES {
        return Err(TranslateError::SpecTooLarge {
            bytes: joined.len(),
            limit: FETCH_SPEC_MAX_BYTES,
        });
    }
    Ok(joined)
}

/// مواصفة جلب ترجمة كاملة لكل القطع، أو خطأ صريح.
pub fn build_translate_fetch_spec(
    endpoint: &str,
    api_key: &str,
    source: &str,
    target: &str,
    text: &str,
) -> Result<String, TranslateError> {
    serialize_fetch_specs(&build_translate_requests(
        endpoint, api_key, source, target, text,
    )?)
}

/// دمج نتائج قطع الترجمة بترتيب فهارسها: لا نتيجة إلا
/// باكتمال كل قطعة مرة واحدة بالضبط؛ قطعة ناقصة أو
/// مكررة أو خارج النطاق خطأ صريح لا نص ناقص يبدو
/// كاملًا (S7-02).
pub fn merge_translate_chunks(
    total: usize,
    parts: &[(usize, String)],
) -> Result<String, TranslateMergeError> {
    // سقف صريح: `total` يأتي من meta المضيف، وقيمة عبثية
    // ضخمة لا تخصص ذاكرة بحجمها قبل أي تحقق.
    if total == 0 || total > 10_000 {
        return Err(TranslateMergeError::InvalidTotal);
    }
    let mut ordered: Vec<Option<&str>> = vec![None; total];
    for (index, text) in parts {
        if *index >= total {
            return Err(TranslateMergeError::ChunkOutOfRange {
                chunk: *index,
                total,
            });
        }
        if ordered[*index].is_some() {
            return Err(TranslateMergeError::DuplicateChunk {
                chunk: *index,
                total,
            });
        }
        ordered[*index] = Some(text);
    }
    let mut merged = Vec::with_capacity(total);
    for (index, part) in ordered.into_iter().enumerate() {
        match part {
            Some(text) => merged.push(text),
            None => {
                return Err(TranslateMergeError::MissingChunk {
                    chunk: index,
                    total,
                })
            }
        }
    }
    Ok(merged.join("\n"))
}

/// بصمة مهمة ترجمة (FNV-1a على النص وعدد القطع):
/// هوية محلية تربط قطع نتيجة بنصها، فلا تختلط قطع
/// مهمتين متداخلتين في نفس البروفايل (REV3-06).
/// ليست بصمة أمان؛ غرضها منع الخلط لا إثبات مصدر.
#[must_use]
pub fn translate_job_fingerprint(text: &str, total_chunks: usize) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in text.bytes().chain(total_chunks.to_le_bytes()) {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

/// ترجمة نص طويل جلبًا متسلسلًا قطعة قطعة عبر `fetch`
/// (المضيف ينفذ الجلب الفعلي بشبكة Chromium؛ هنا
/// المنطق النقي القابل للاختبار بوهمي محلي). حد FFI
/// يُفحص قبل إرسال أي قطعة، وأي فشل أو رد غير مفهوم
/// في قطعة وسطية يوقف الكل بخطأ صريح — لا تُرسل
/// القطع التالية ولا ترجع نتيجة ناقصة كأنها كاملة.
pub fn translate_long_text<F>(
    endpoint: &str,
    api_key: &str,
    source: &str,
    target: &str,
    text: &str,
    mut fetch: F,
) -> Result<String, TranslateError>
where
    F: FnMut(&FetchSpec) -> Result<String, String>,
{
    let specs = build_translate_requests(endpoint, api_key, source, target, text)?;
    serialize_fetch_specs(&specs)?;
    let total = specs.len();
    let mut parts: Vec<(usize, String)> = Vec::with_capacity(total);
    for (index, spec) in specs.iter().enumerate() {
        let body = fetch(spec).map_err(|reason| TranslateError::ChunkFailed {
            chunk: index,
            total,
            reason,
        })?;
        let translated =
            parse_translate_response(&body).ok_or(TranslateError::BadChunkResponse {
                chunk: index,
                total,
            })?;
        parts.push((index, translated));
    }
    merge_translate_chunks(total, &parts).map_err(|e| TranslateError::ChunkFailed {
        chunk: 0,
        total,
        reason: format!("دمج قطع الترجمة فشل: {e:?}"),
    })
}

/// طلب محادثة مساعدنا بصيغة OpenAI-compatible (BYOM كما
/// النماذج المخصصة في الأصل: endpoint + اسم نموذج يضبطهما
/// المستخدم، أو بوابتنا حين تقوم). بلا endpoint مضبوط لا
/// طلب ولا جواب مخترع، ووجهة Brave مرفوضة في التحقق.
#[must_use]
pub fn build_chat_request(
    endpoint: &str,
    model: &str,
    api_key: &str,
    messages: &[(String, String)],
) -> Option<FetchSpec> {
    // مفتاح فيه CR/LF/تحكم لا يدخل ترويسة Authorization
    // أبدًا (حقن ترويسة أو رفض غامض عند المضيف).
    if !validate_service_endpoint(endpoint)
        || model.trim().is_empty()
        || messages.is_empty()
        || api_key.chars().any(|c| c.is_control() || c.is_whitespace())
    {
        return None;
    }
    let msgs: Vec<serde_json::Value> = messages
        .iter()
        .map(|(role, content)| serde_json::json!({"role": role, "content": content}))
        .collect();
    let body = serde_json::json!({"model": model, "messages": msgs, "stream": false});
    let mut headers = vec![("Content-Type".into(), "application/json".into())];
    if !api_key.is_empty() {
        headers.push(("Authorization".into(), format!("Bearer {api_key}")));
    }
    Some(FetchSpec {
        method: "POST".into(),
        url: endpoint.trim().to_string(),
        headers,
        body: body.to_string(),
    })
}

#[must_use]
pub fn parse_chat_response(body: &str) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(body).ok()?;
    if let Some(err) = v.get("error") {
        let msg = err
            .get("message")
            .and_then(|m| m.as_str())
            .unwrap_or("خطأ خدمة");
        return Some(format!("خطأ من الخدمة: {msg}"));
    }
    v.get("choices")?
        .as_array()?
        .first()?
        .get("message")?
        .get("content")?
        .as_str()
        .map(str::to_string)
}

// ---------- مزامنة محلية مشفرة بملف (بلا خادم مخترع) ----------

pub const SYNC_HEADER: &str = "ONYX-SYNC-1";
/// حد حجم حزمة مزامنة مقروءة/مصدّرة: نفس حد ملف مختوم في
/// الخزنة (16MiB)، فحزمة مزروعة ضخمة لا تُحمَّل ولا تُفك
/// ولا نصدّر حزمة يرفض استيرادها حدّنا نفسه.
pub const MAX_SYNC_BUNDLE_BYTES: usize = 16 * 1024 * 1024;
/// أقسام تُزامَن؛ الخزنة والمحفظة والمفاتيح خارجها دائمًا.
pub const SYNC_SECTIONS: &[&str] = &["bookmarks", "history", "playlist", "news-feeds"];

#[must_use]
pub fn build_sync_payload(sections: &[(&str, &str)]) -> String {
    let mut out = String::new();
    for (name, content) in sections {
        if !SYNC_SECTIONS.contains(name) {
            continue;
        }
        out += &format!("section\t{name}\t{}\n", content.len());
        out += content;
        out.push('\n');
    }
    out
}

/// تحليل حمولة مزامنة بصرامة: قسم مقطوع أو مكرر أو
/// بطول كاذب أو محتوى غير UTF-8 خطأ صريح يرفض الحزمة
/// كلها، لا دمج جزئي يبدو ناجحًا (REV3-24). أقسام
/// خارج `SYNC_SECTIONS` تُرفض أيضًا لا تُتجاهل صامتًا،
/// فحزمة تحمل قسم خزنة مزروعًا لا تمر كأنها سليمة.
pub fn parse_sync_payload(payload: &str) -> Result<Vec<(String, String)>, String> {
    let mut out: Vec<(String, String)> = Vec::new();
    let bytes = payload.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let Some(nl) = payload[i..].find('\n') else {
            return Err("حمولة مزامنة مقطوعة عند ترويسة قسم".into());
        };
        let header = &payload[i..i + nl];
        let parts: Vec<&str> = header.split('\t').collect();
        if parts.len() != 3 || parts[0] != "section" {
            return Err("ترويسة قسم مزامنة غير صالحة".into());
        }
        if !SYNC_SECTIONS.contains(&parts[1]) {
            return Err(format!("قسم مزامنة غير مسموح: {}", parts[1]));
        }
        if out.iter().any(|(name, _)| name == parts[1]) {
            return Err(format!("قسم مزامنة مكرر: {}", parts[1]));
        }
        let len: usize = parts[2]
            .parse()
            .map_err(|_| "طول قسم مزامنة غير صالح".to_string())?;
        let start = i + nl + 1;
        let end = start
            .checked_add(len)
            .filter(|end| *end <= bytes.len())
            .ok_or("قسم مزامنة مقطوع: الطول يتجاوز الحمولة")?;
        let content = std::str::from_utf8(&bytes[start..end])
            .map_err(|_| "محتوى قسم مزامنة ليس UTF-8 صالحًا".to_string())?;
        out.push((parts[1].to_string(), content.to_string()));
        // فاصل سطر واحد بعد المحتوى كما يكتب الباني؛
        // غيابه عند نهاية الحمولة بالضبط مقبول فقط إن
        // كان هذا آخر بايت، وغيره ترويسة تالية تالفة.
        i = if end < bytes.len() {
            if bytes[end] != b'\n' {
                return Err("فاصل قسم مزامنة مفقود".into());
            }
            end + 1
        } else {
            end
        };
    }
    Ok(out)
}

/// إصدار QR الحالي من كريت `sync` المترجم، للعرض فقط.
pub const SYNC_QR_CURRENT_VERSION: i32 = CURRENT_QR_CODE_DATA_VERSION;

/// تحقق محلي من بيانات QR سلسلة مزامنة بمحقق الكريت
/// المترجم نفسه (`validate_qr_data_json`): يعيد
/// (رمز نتيجة ثابت للسجل، صالح؟). لا انضمام لسلسلة
/// ولا خادم هنا — التحقق من الصيغة/الإصدار/الانتهاء
/// فقط، والبذرة نفسها لا تُحفظ ولا تُسجَّل عندنا.
#[must_use]
pub fn validate_sync_qr_data(json: &str) -> (&'static str, bool) {
    match validate_qr_data_json(json) {
        QrCodeDataValidationResult::Valid => ("valid", true),
        QrCodeDataValidationResult::NotWellFormed => ("not-well-formed", false),
        QrCodeDataValidationResult::VersionNotRecognized => ("version-not-recognized", false),
        QrCodeDataValidationResult::VersionDeprecated => ("version-deprecated", false),
        QrCodeDataValidationResult::Expired => ("expired", false),
        QrCodeDataValidationResult::ValidForTooLong => ("valid-for-too-long", false),
    }
}

/// حزمة مزامنة مشفرة بكلمة سر المستخدم (PBKDF2+ChaCha
/// من خزنة مرحلة 4). ملف ينقله المستخدم بنفسه؛ أي خادم
/// مزامنة يحتاج قرار عبد الله وبنيته (موثق في الوثيقة).
pub fn export_sync_bundle(passphrase: &str, payload: &str) -> Result<String, String> {
    // نفس حد صفحة المزامنة (12) في النواة نفسها، فلا مسار
    // آخر يصدّر بكلمة أضعف مما تعلنه الواجهة.
    if passphrase.chars().count() < 12 {
        return Err("كلمة سر المزامنة قصيرة (12 محرفًا على الأقل)".into());
    }
    // ختم مربوط بغرض Sync في AAD (REVSEC-06): حزمة
    // Sync لا تُفك كخزنة/محفظة ولا العكس ولو تطابقت
    // كلمة السر؛ العام بلا غرض لم يعد يُستعمل هنا.
    let sealed = encrypt_with_password_for(PURPOSE_SYNC_BUNDLE, passphrase, payload.as_bytes())
        .map_err(|_| "تعذر التشفير".to_string())?;
    let bundle = format!("{SYNC_HEADER}\n{sealed}\n");
    if bundle.len() > MAX_SYNC_BUNDLE_BYTES {
        return Err("حزمة المزامنة أكبر من حد الاستيراد الآمن (16MiB)".into());
    }
    Ok(bundle)
}

pub fn import_sync_bundle(passphrase: &str, bundle: &str) -> Result<String, String> {
    if bundle.len() > MAX_SYNC_BUNDLE_BYTES {
        return Err("حزمة المزامنة أكبر من حد الاستيراد الآمن (16MiB)".into());
    }
    // صيغة صارمة: ترويسة ثم سطر مختوم واحد فقط؛ أي سطر
    // إضافي (عبث/إلحاق) يرفض الحزمة كلها لا يُتجاهل.
    let mut lines = bundle.lines();
    if lines.next().map(str::trim) != Some(SYNC_HEADER) {
        return Err("ليست حزمة مزامنة ONYX صالحة".into());
    }
    let sealed = lines.next().ok_or("حزمة ناقصة")?.trim();
    if lines.any(|line| !line.trim().is_empty()) {
        return Err("حزمة مزامنة فيها بيانات إضافية غير متوقعة".into());
    }
    // فك بغرض Sync نفسه؛ حزمة V1 قديمة (بلا AAD) تُقرأ
    // للترحيل فقط كما في الخزنة، وتصديرها التالي V2
    // مربوط الغرض — انظر `sync_bundle_needs_upgrade`.
    let plain = decrypt_with_password_for(PURPOSE_SYNC_BUNDLE, passphrase, sealed)
        .map_err(|_| "كلمة السر خاطئة أو الحزمة معبث بها".to_string())?;
    String::from_utf8(plain).map_err(|_| "محتوى الحزمة تالف".to_string())
}

/// هل حزمة Sync بصيغة قديمة تحتاج إعادة ختم (V1 بلا
/// AAD غرض أو دورات أقل من الحالية)؟ بعد استيراد
/// ناجح، `true` تعني أن إعادة تصديرها تختمها V2
/// مربوطة بـ`PURPOSE_SYNC_BUNDLE`؛ حتى ذلك يبقى
/// تبديل الغرض ممكنًا على الملف القديم وحده
/// (REVSEC-06). حزمة مشوّهة ترجع `true` أيضًا لكنها
/// لا تُستورد أصلًا.
#[must_use]
pub fn sync_bundle_needs_upgrade(bundle: &str) -> bool {
    let mut lines = bundle.lines();
    if lines.next().map(str::trim) != Some(SYNC_HEADER) {
        return true;
    }
    match lines.next() {
        Some(sealed) => sealed_needs_upgrade(sealed.trim()),
        None => true,
    }
}

/// فحص محلي فقط: هل شيء يستمع على منفذ Tor المحلي
/// المعتاد؟ تشخيص لا تصفح Tor ولا ادعاء إخفاء هوية.
#[must_use]
pub fn local_tor_listening() -> Option<u16> {
    use std::net::TcpStream;
    use std::time::Duration;
    for port in [9050u16, 9150] {
        let addr = std::net::SocketAddr::from(([127, 0, 0, 1], port));
        if TcpStream::connect_timeout(&addr, Duration::from_millis(300)).is_ok() {
            return Some(port);
        }
    }
    None
}

// ---------- TF-07: تجريد IPTC آمن من الروابط ----------

/// حد حجم ملف يُجرَّد متزامنًا؛ فوقه لا تجريد ويُعلن
/// ذلك في النتيجة (نفس حد `integration.rs` الحالي).
pub const IPTC_STRIP_MAX_BYTES: u64 = 32 * 1024 * 1024;

/// نتيجة تجريد آمن صريحة: لا نجاح صامت ولا ادعاء
/// تجريد لم يحدث.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IptcStripOutcome {
    /// أُزيلت بيانات وصفية فعلًا واستُبدل الملف ذريًا.
    Stripped,
    /// صيغة صالحة بلا بيانات تُزال؛ الملف لم يُمس.
    NoMetadata,
    /// رفض أمني/شكلي: رابط رمزي، غير ملف، فوق الحد،
    /// صيغة فاسدة/غير مدعومة، أو تبدّل الملف أثناء
    /// العمل. الملف وهدف أي رابط لم يُمسّا.
    Rejected,
    /// خطأ إدخال/إخراج أثناء الكتابة/الاستبدال؛
    /// المؤقت حُذف والأصل لم يُستبدل.
    Failed,
}

/// تجريد بيانات صورة في مكانها بلا اتباع روابط
/// (TF-07؛ بديل آمن عن كتابة قديمة بملف مؤقت متوقع
/// الاسم يتبع رابطًا مزروعًا، و`metadata`/`read`
/// يتبعان رابط الملف نفسه):
///
/// - الهدف رابط رمزي أو غير ملف عادي = [`IptcStripOutcome::Rejected`]
///   قبل أي قراءة/كتابة، فلا تُقرأ ضحية رابط ولا تُكتب.
/// - الفتح على Unix بـ`O_NOFOLLOW` والقراءة من المقبض
///   نفسه بسقف الحجم، فلا سباق فحص/قراءة.
/// - المؤقت بجانب الهدف باسم غير متوقع ويُنشأ
///   `O_CREAT|O_EXCL` (وعلى Unix `O_NOFOLLOW` وصلاحية
///   0600 أولًا)؛ رابط مزروع بأي اسم متوقع قديم لا
///   يُتبع ولا يُكتب فوق هدفه، وتصادم الاسم يعيد
///   المحاولة باسم آخر لا الكتابة فوق القائم.
/// - قبل الاستبدال يُتحقق أن مسار الهدف ما زال نفس
///   الملف المفتوح (dev+inode على Unix)؛ تبدّله =
///   رفض وحذف المؤقت. الاستبدال `rename` ذري ويحفظ
///   صلاحيات الأصل، ثم `fsync` للمجلد على Unix.
///
/// الربط الحي (TEAM8-TF456): `integration.rs::
/// download_complete` يستدعي هذه الدالة وحدها؛
/// التنفيذ القديم بملف مؤقت متوقع حُذف.
pub fn strip_image_metadata_file_safe(path: &std::path::Path) -> IptcStripOutcome {
    use std::io::Read;
    let Ok(link_meta) = std::fs::symlink_metadata(path) else {
        return IptcStripOutcome::Rejected;
    };
    if link_meta.file_type().is_symlink() || !link_meta.is_file() {
        return IptcStripOutcome::Rejected;
    }
    let mut options = std::fs::OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(libc_o_nofollow());
    }
    let Ok(mut file) = options.open(path) else {
        return IptcStripOutcome::Rejected;
    };
    let Ok(meta) = file.metadata() else {
        return IptcStripOutcome::Rejected;
    };
    if !meta.is_file() || meta.len() > IPTC_STRIP_MAX_BYTES {
        return IptcStripOutcome::Rejected;
    }
    let mut bytes = Vec::with_capacity(meta.len() as usize);
    if file
        .by_ref()
        .take(IPTC_STRIP_MAX_BYTES + 1)
        .read_to_end(&mut bytes)
        .is_err()
        || bytes.len() as u64 > IPTC_STRIP_MAX_BYTES
    {
        return IptcStripOutcome::Rejected;
    }
    let Some((stripped, removed)) = crate::integration::strip_image_metadata(&bytes) else {
        return IptcStripOutcome::Rejected;
    };
    if !removed {
        return IptcStripOutcome::NoMetadata;
    }
    match write_temp_exclusive_then_rename(path, &stripped, &meta) {
        Ok(()) => IptcStripOutcome::Stripped,
        Err(TempWriteError::TargetChanged) => IptcStripOutcome::Rejected,
        Err(TempWriteError::Io) => IptcStripOutcome::Failed,
    }
}

/// `O_NOFOLLOW` بلا اعتماد libc: القيمة ثابتة على
/// Linux/Android (0400000) وmacOS/BSD (0x0100).
#[cfg(unix)]
const fn libc_o_nofollow() -> i32 {
    #[cfg(any(target_os = "macos", target_os = "ios", target_os = "freebsd"))]
    {
        0x0100
    }
    #[cfg(not(any(target_os = "macos", target_os = "ios", target_os = "freebsd")))]
    {
        0o400000
    }
}

enum TempWriteError {
    TargetChanged,
    Io,
}

fn write_temp_exclusive_then_rename(
    path: &std::path::Path,
    bytes: &[u8],
    original: &std::fs::Metadata,
) -> Result<(), TempWriteError> {
    use std::io::Write;
    let dir = path.parent().unwrap_or_else(|| std::path::Path::new("."));
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "image".to_string());
    static COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let mut tmp_path = None;
    let mut tmp_file = None;
    for _ in 0..16 {
        let seq = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0);
        // خلط بسيط: الاسم غير متوقع، والأمان الفعلي من
        // O_EXCL لا من سرية الاسم.
        let token = nanos
            ^ (std::process::id() as u64).rotate_left(21)
            ^ seq.wrapping_mul(0x9E37_79B9_7F4A_7C15);
        let candidate = dir.join(format!(".{name}.onyx-iptc-{token:016x}"));
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600).custom_flags(libc_o_nofollow());
        }
        match options.open(&candidate) {
            Ok(f) => {
                tmp_path = Some(candidate);
                tmp_file = Some(f);
                break;
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(_) => return Err(TempWriteError::Io),
        }
    }
    let (Some(tmp_path), Some(mut tmp_file)) = (tmp_path, tmp_file) else {
        return Err(TempWriteError::Io);
    };
    let cleanup = |tmp: &std::path::Path| {
        let _ = std::fs::remove_file(tmp);
    };
    if tmp_file.write_all(bytes).is_err() || tmp_file.sync_all().is_err() {
        drop(tmp_file);
        cleanup(&tmp_path);
        return Err(TempWriteError::Io);
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if tmp_file
            .set_permissions(std::fs::Permissions::from_mode(
                original.permissions().mode(),
            ))
            .is_err()
        {
            drop(tmp_file);
            cleanup(&tmp_path);
            return Err(TempWriteError::Io);
        }
    }
    drop(tmp_file);
    // الهدف ما زال نفس الملف الذي قرأناه؟ تبديله برابط
    // أو ملف آخر أثناء الكتابة = رفض بلا استبدال.
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let same = std::fs::symlink_metadata(path)
            .map(|m| {
                !m.file_type().is_symlink()
                    && m.dev() == original.dev()
                    && m.ino() == original.ino()
            })
            .unwrap_or(false);
        if !same {
            cleanup(&tmp_path);
            return Err(TempWriteError::TargetChanged);
        }
    }
    #[cfg(not(unix))]
    {
        // بلا dev/ino على Windows: نفس الحجم ووقت التعديل
        // كالملف الذي قُرئ، وإلا رفض (أضعف من Unix، معلن).
        let same = std::fs::symlink_metadata(path)
            .map(|m| {
                !m.file_type().is_symlink()
                    && m.is_file()
                    && m.len() == original.len()
                    && m.modified().ok() == original.modified().ok()
            })
            .unwrap_or(false);
        if !same {
            cleanup(&tmp_path);
            return Err(TempWriteError::TargetChanged);
        }
    }
    if std::fs::rename(&tmp_path, path).is_err() {
        cleanup(&tmp_path);
        return Err(TempWriteError::Io);
    }
    #[cfg(unix)]
    {
        if let Ok(dir_file) = std::fs::File::open(dir) {
            let _ = dir_file.sync_all();
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const ARTICLE_HTML: &str = r#"<html><head><title>عنوان المقال &amp; أكثر</title>
    <script>var x="نص سكربت طويل لا يجب أن يظهر في المقال أبدًا هنا";</script></head>
    <body><nav><p>روابط تنقل طويلة لا يجب أن تظهر في نص المقال المستخرج هنا</p></nav>
    <header><p>ترويسة الموقع الطويلة التي يجب أن تحذف من الاستخراج تمامًا هنا</p></header>
    <article><h1>عنوان المقال</h1>
    <p>هذه فقرة أولى طويلة بما يكفي لتكون جزءًا حقيقيًا من المقال المستخرج للقراءة الهادئة دون ضجيج.</p>
    <p>وهذه فقرة ثانية تشرح الفكرة بمزيد من التفاصيل والأمثلة حتى يكتمل المعنى عند القارئ تمامًا.</p>
    <h2>قسم فرعي</h2>
    <p>فقرة ثالثة في القسم الفرعي تضيف معلومة جديدة مهمة وتختم المقال بخلاصة واضحة ومفيدة للقارئ.</p>
    <ul><li>نقطة قائمة طويلة بما يكفي للظهور في وضع القراءة هنا</li></ul>
    <blockquote>اقتباس مهم من المقال يلخص الفكرة الأساسية كلها</blockquote>
    </article><footer><p>تذييل الموقع الطويل الذي يجب حذفه من الاستخراج أيضًا هنا</p></footer>
    </body></html>"#;

    #[test]
    fn speedreader_extracts_article_without_noise() {
        let a = extract_article(ARTICLE_HTML, "https://example.com/a");
        assert_eq!(a.title, "عنوان المقال & أكثر");
        let text = a.plain_text();
        assert!(text.contains("فقرة أولى"));
        assert!(text.contains("قسم فرعي"));
        assert!(!text.contains("سكربت"));
        assert!(!text.contains("تنقل"));
        assert!(!text.contains("ترويسة"));
        assert!(!text.contains("تذييل"));
        assert!(a.word_count > 30);
        assert!(a.reading_minutes >= 1);
    }

    #[test]
    fn speedreader_preserves_h5_h6_levels() {
        let html = "<html><title>t</title><body><article>\
            <h5>عنوان خامس طويل بما يكفي للظهور</h5>\
            <h6>عنوان سادس طويل بما يكفي للظهور</h6>\
            <p>فقرة طويلة بما يكفي لتكون جزءًا حقيقيًا من المقال المستخرج للقراءة.</p>\
            </article></body></html>";
        let a = extract_article(html, "https://example.com/");
        let levels: Vec<u8> = a
            .blocks
            .iter()
            .filter_map(|b| match b.kind {
                BlockKind::Heading(n) => Some(n),
                _ => None,
            })
            .collect();
        assert_eq!(levels, vec![5, 6]);
    }

    #[test]
    fn speedreader_rejects_link_list_page() {
        let html = "<html><title>روابط</title><body><p>قصير</p><a href=/x>رابط</a></body></html>";
        let a = extract_article(html, "https://example.com/");
        assert!(!a.is_readable());
    }

    #[test]
    fn feed_rss_and_atom_parse() {
        let rss = r#"<?xml version="1.0"?><rss><channel><title>قناة</title>
        <item><title><![CDATA[خبر أول]]></title><link>https://example.com/1</link>
        <pubDate>Fri, 18 Dec 2026 07:00:00 GMT</pubDate>
        <description>&lt;p&gt;ملخص &amp; تفاصيل&lt;/p&gt;</description></item>
        <item><title>خبر ثانٍ</title><link>https://example.com/1</link></item>
        <item><title>سيئ</title><link>javascript:alert(1)</link></item>
        </channel></rss>"#;
        let items = parse_feed(rss, "https://example.com/feed.xml");
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].title, "خبر أول");
        assert!(items[0].summary.contains("ملخص & تفاصيل"));
        let atom = r#"<feed><entry><title>Atom خبر</title>
        <link rel="alternate" href="https://example.com/a1"/>
        <updated>2026-12-18T07:00:00Z</updated><summary>ملخص</summary></entry></feed>"#;
        let items = parse_feed(atom, "https://example.com/atom");
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].link, "https://example.com/a1");
    }

    #[test]
    fn discover_feeds_and_media() {
        let html = r#"<link rel="alternate" type="application/rss+xml" href="/feed.xml">
        <link rel="stylesheet" href="/x.css">
        <video src="/v.mp4"></video><audio><source src="https://cdn.example/a.mp3" type="audio/mpeg"></audio>
        <a href="/stream.m3u8">بث</a><meta property="og:video" content="https://cdn.example/og.webm">"#;
        assert_eq!(
            discover_feed_urls(html, "https://example.com/news/page"),
            vec!["https://example.com/feed.xml".to_string()]
        );
        let media = detect_media(html, "https://example.com/watch", "عنوان");
        assert_eq!(media.len(), 4);
        assert!(media.iter().any(|m| m.kind == "stream"));
        assert!(media.iter().any(|m| m.url == "https://example.com/v.mp4"));
    }

    #[test]
    fn language_chunk_glossary() {
        assert_eq!(detect_language("هذا نص عربي طويل للاختبار والكشف"), "ar");
        assert_eq!(
            detect_language("the quick brown fox and the dog is here"),
            "en"
        );
        assert_eq!(detect_language("le chat et la maison est grande"), "fr");
        assert_eq!(detect_language("zxqw vbnm kjhg fdsa"), "und");
        let chunks = chunk_text("جملة أولى هنا. جملة ثانية أطول قليلًا! ثالثة؟", 20);
        assert!(chunks.len() >= 2);
        let (out, matched, total) = glossary_translate("hello world xyz", "ar");
        assert_eq!(matched, 2);
        assert_eq!(total, 3);
        assert!(out.contains("مرحبًا"));
        assert!(out.contains("xyz"));
    }

    #[test]
    fn service_boundary_validation_and_shapes() {
        assert!(validate_service_endpoint(
            "https://translate.example.com/translate"
        ));
        assert!(validate_service_endpoint("http://127.0.0.1:5000/translate"));
        assert!(!validate_service_endpoint("http://translate.example.com/"));
        assert!(!validate_service_endpoint("https://user:pass@example.com/"));
        assert!(!validate_service_endpoint(""));
        let spec =
            build_translate_request("http://127.0.0.1:5000/translate", "", "en", "ar", "hello")
                .unwrap();
        assert!(spec.body.contains("\"q\":\"hello\""));
        assert_eq!(
            parse_translate_response(r#"{"translatedText":"مرحبًا"}"#).as_deref(),
            Some("مرحبًا")
        );
        assert_eq!(
            parse_translate_response(r#"{"data":{"translations":[{"translatedText":"x"}]}}"#)
                .as_deref(),
            Some("x")
        );
        let chat = build_chat_request(
            "https://api.example.com/v1/chat/completions",
            "model-x",
            "k",
            &[("user".into(), "hi".into())],
        )
        .unwrap();
        assert!(chat
            .headers
            .iter()
            .any(|(k, v)| k == "Authorization" && v == "Bearer k"));
        assert!(build_chat_request("", "m", "", &[("user".into(), "hi".into())]).is_none());
        assert_eq!(
            parse_chat_response(
                r#"{"choices":[{"message":{"role":"assistant","content":"أهلًا"}}]}"#
            )
            .as_deref(),
            Some("أهلًا")
        );
    }

    #[test]
    fn sync_bundle_roundtrip_and_tamper() {
        let payload = build_sync_payload(&[
            ("bookmarks", "عنوان\thttps://example.com\t\t1\n"),
            ("history", "https://example.com\tعنوان\t1\n"),
            ("vault", "سر لا يجب أن يدخل"),
        ]);
        assert!(!payload.contains("سر لا يجب"));
        let bundle = export_sync_bundle("passphrase-123", &payload).unwrap();
        assert!(!bundle.contains("example.com"));
        let back = import_sync_bundle("passphrase-123", &bundle).unwrap();
        let sections = parse_sync_payload(&back).unwrap();
        assert_eq!(sections.len(), 2);
        assert!(import_sync_bundle("wrong-passphrase", &bundle).is_err());
        assert!(export_sync_bundle("short", &payload).is_err());
    }

    fn long_text(sentences: usize) -> String {
        (0..sentences)
            .map(|i| format!("sentence{i} alpha beta gamma delta epsilon zeta eta theta. "))
            .collect()
    }

    #[test]
    fn chunk_text_never_exceeds_limit_and_preserves_content() {
        // أطول من حالة المراجعة (16889 محرفًا) بكثير
        let text = long_text(600);
        assert!(text.chars().count() > 16889, "{}", text.chars().count());
        let chunks = chunk_text(&text, TRANSLATE_CHUNK_MAX_CHARS);
        assert!(chunks.len() >= 4, "chunks={}", chunks.len());
        for chunk in &chunks {
            assert!(!chunk.is_empty());
            assert!(
                chunk.chars().count() <= TRANSLATE_CHUNK_MAX_CHARS,
                "chunk chars={}",
                chunk.chars().count()
            );
        }
        let original_words: Vec<&str> = text.split_whitespace().collect();
        let chunk_words: Vec<&str> = chunks.iter().flat_map(|c| c.split_whitespace()).collect();
        assert_eq!(chunk_words, original_words);
        // كلمة واحدة أطول من الحد: قطع صلب لا تجاوز صامت
        let word = "س".repeat(10_000);
        let chunks = chunk_text(&word, TRANSLATE_CHUNK_MAX_CHARS);
        assert_eq!(
            chunks.iter().map(|c| c.chars().count()).collect::<Vec<_>>(),
            vec![4500, 4500, 1000]
        );
        assert_eq!(chunks.concat(), word);
        assert!(chunk_text("نص", 0).is_empty());
    }

    #[test]
    fn translate_long_text_sends_every_chunk_and_merges_in_order() {
        for text in [long_text(120), long_text(600)] {
            assert!(text.chars().count() > TRANSLATE_CHUNK_MAX_CHARS);
            let mut sent: Vec<String> = Vec::new();
            let result = translate_long_text(
                "http://127.0.0.1:5000/translate",
                "",
                "en",
                "ar",
                &text,
                |spec| {
                    let body: serde_json::Value =
                        serde_json::from_str(&spec.body).map_err(|e| e.to_string())?;
                    let q = body["q"].as_str().unwrap_or_default().to_string();
                    let index = sent.len();
                    sent.push(q);
                    Ok(format!("{{\"translatedText\":\"جزء{index}\"}}"))
                },
            )
            .unwrap();
            let expected_chunks = chunk_text(&text, TRANSLATE_CHUNK_MAX_CHARS);
            assert_eq!(sent, expected_chunks, "كل القطع أُرسلت بترتيبها");
            assert!(sent.len() >= 2);
            for q in &sent {
                assert!(q.chars().count() <= TRANSLATE_CHUNK_MAX_CHARS);
            }
            let sent_words: Vec<&str> = sent.iter().flat_map(|q| q.split_whitespace()).collect();
            let original_words: Vec<&str> = text.split_whitespace().collect();
            assert_eq!(sent_words, original_words, "لا محرف سقط صامتًا");
            let expected: Vec<String> = (0..sent.len()).map(|i| format!("جزء{i}")).collect();
            assert_eq!(result, expected.join("\n"));
        }
        // مواصفة الجلب المسلسلة تحمل كل القطع بفواصلها
        let text = long_text(600);
        assert!(text.chars().count() > 16889);
        let spec =
            build_translate_fetch_spec("http://127.0.0.1:5000/translate", "", "en", "ar", &text)
                .unwrap();
        let chunks = chunk_text(&text, TRANSLATE_CHUNK_MAX_CHARS).len();
        assert_eq!(spec.matches(FETCH_SPEC_SEPARATOR).count(), chunks - 1);
        assert!(spec.len() <= FETCH_SPEC_MAX_BYTES);
    }

    #[test]
    fn translate_middle_chunk_failure_is_explicit_not_partial() {
        let text = long_text(600);
        let total = chunk_text(&text, TRANSLATE_CHUNK_MAX_CHARS).len();
        assert!(total >= 3);
        let mut calls = 0usize;
        let result = translate_long_text(
            "http://127.0.0.1:5000/translate",
            "",
            "en",
            "ar",
            &text,
            |_spec| {
                calls += 1;
                if calls == 2 {
                    Err("خدمة وهمية: فشل وسطي".to_string())
                } else {
                    Ok("{\"translatedText\":\"جزء\"}".to_string())
                }
            },
        );
        assert_eq!(
            result,
            Err(TranslateError::ChunkFailed {
                chunk: 1,
                total,
                reason: "خدمة وهمية: فشل وسطي".into(),
            })
        );
        assert_eq!(calls, 2, "القطع بعد الفشل لا تُرسل");
        // رد غير مفهوم في قطعة وسطية: خطأ صريح أيضًا
        let mut calls = 0usize;
        let result = translate_long_text(
            "http://127.0.0.1:5000/translate",
            "",
            "en",
            "ar",
            &text,
            |_spec| {
                calls += 1;
                if calls == 2 {
                    Ok("{\"unexpected\":true}".to_string())
                } else {
                    Ok("{\"translatedText\":\"جزء\"}".to_string())
                }
            },
        );
        assert_eq!(
            result,
            Err(TranslateError::BadChunkResponse { chunk: 1, total })
        );
        assert_eq!(calls, 2);
    }

    #[test]
    fn merge_translate_chunks_requires_every_chunk_once() {
        let parts = vec![
            (2usize, "ثالث".to_string()),
            (0, "أول".to_string()),
            (1, "ثانٍ".to_string()),
        ];
        assert_eq!(merge_translate_chunks(3, &parts).unwrap(), "أول\nثانٍ\nثالث");
        assert_eq!(
            merge_translate_chunks(3, &[(0, "أ".into()), (2, "ج".into())]),
            Err(TranslateMergeError::MissingChunk { chunk: 1, total: 3 })
        );
        assert_eq!(
            merge_translate_chunks(2, &[(0, "أ".into()), (0, "ب".into())]),
            Err(TranslateMergeError::DuplicateChunk { chunk: 0, total: 2 })
        );
        assert_eq!(
            merge_translate_chunks(2, &[(0, "أ".into()), (5, "و".into())]),
            Err(TranslateMergeError::ChunkOutOfRange { chunk: 5, total: 2 })
        );
        assert_eq!(
            merge_translate_chunks(0, &[]),
            Err(TranslateMergeError::InvalidTotal)
        );
    }

    #[test]
    fn translate_spec_over_ffi_limit_rejected_before_any_fetch() {
        // نص ضخم تتجاوز مواصفته المسلسلة حد FFI (S7-15)
        let text = "word ".repeat(300_000);
        let err =
            build_translate_fetch_spec("http://127.0.0.1:5000/translate", "", "en", "ar", &text)
                .unwrap_err();
        match err {
            TranslateError::SpecTooLarge { bytes, limit } => {
                assert!(bytes > limit);
                assert_eq!(limit, FETCH_SPEC_MAX_BYTES);
            }
            other => panic!("expected SpecTooLarge, got {other:?}"),
        }
        let mut calls = 0usize;
        let result = translate_long_text(
            "http://127.0.0.1:5000/translate",
            "",
            "en",
            "ar",
            &text,
            |_spec| {
                calls += 1;
                Ok("{\"translatedText\":\"جزء\"}".to_string())
            },
        );
        assert!(matches!(result, Err(TranslateError::SpecTooLarge { .. })));
        assert_eq!(calls, 0, "لا إرسال جزئي قبل رفض تجاوز الحد");
        assert_eq!(
            build_translate_requests("", "", "en", "ar", "hello"),
            Err(TranslateError::InvalidEndpoint)
        );
        assert_eq!(
            build_translate_requests("http://127.0.0.1:5000/translate", "", "en", "ar", "  "),
            Err(TranslateError::EmptyText)
        );
    }

    #[test]
    fn conf3_playlist_resolve_and_page_url_no_credential_leak() {
        // مخطط كبير الأحرف رابط مطلق لا نسبي مكسور،
        // وبيانات الاعتماد لا تدخل الرابط المحفوظ أبدًا.
        assert_eq!(
            resolve_url(
                "https://example.com/watch?token=secret",
                "HTTPS://user:pass@cdn.example.com/v.mp4"
            )
            .as_deref(),
            Some("https://cdn.example.com/v.mp4")
        );
        assert_eq!(
            resolve_url(
                "https://user:pass@example.com/a/b",
                "//u:p@cdn.example.com/a.mp3"
            )
            .as_deref(),
            Some("https://cdn.example.com/a.mp3")
        );
        assert_eq!(
            resolve_url("https://user:pass@example.com/a/b", "v.webm").as_deref(),
            Some("https://example.com/a/v.webm")
        );
        assert!(resolve_url("https://example.com/", "javascript:alert(1)/x.mp4").is_none());
        assert!(resolve_url("https://example.com/", "file:///etc/passwd.mp4").is_none());
        assert!(resolve_url("https://example.com/", "https://exa mple.com/v.mp4").is_none());
        let items = detect_media(
            "<video src=\"HTTPS://cdn.example.com/v.mp4\"></video>",
            "https://user:pass@example.com/watch?session=secret#t=3",
            "t",
        );
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].url, "https://cdn.example.com/v.mp4");
        assert_eq!(items[0].page_url, "https://example.com/watch");
        assert_eq!(sanitize_page_url("onyx://sync?passphrase=x"), "");
        // مجموع قطع عبثي ضخم مرفوض قبل أي تخصيص بحجمه.
        assert_eq!(
            merge_translate_chunks(usize::MAX, &[]),
            Err(TranslateMergeError::InvalidTotal)
        );
        // حد كلمة سر التصدير في النواة = حد الواجهة.
        assert!(export_sync_bundle("12345678", "x").is_err());
        assert!(export_sync_bundle("12345678901", "x").is_err());
    }

    #[test]
    fn c6s7_discovered_internal_urls_blocked_including_disguises() {
        // REV3-05: صفحة عامة تعلن عنوانًا داخليًا بأي
        // صيغة يقنّنها المحرك لا تصل للاكتشاف أصلًا.
        for internal in [
            "http://127.0.0.1:8080/feed.xml",
            "http://127.1/feed.xml",
            "http://2130706433/feed.xml",
            "http://0x7f000001/feed.xml",
            "http://0177.0.0.1/feed.xml",
            "http://[::1]/feed.xml",
            "http://[::ffff:127.0.0.1]/feed.xml",
            "http://[fe80::1]/feed.xml",
            "http://[fd00::1]/feed.xml",
            "http://169.254.169.254/latest/meta-data/",
            "http://192.168.1.1/feed.xml",
            "http://10.0.0.5/feed.xml",
            "http://172.16.0.9/feed.xml",
            "http://100.64.0.1/feed.xml",
            "http://localhost:5000/feed.xml",
            "http://api.localhost/feed.xml",
            "http://router.local/feed.xml",
            "http://intranet/feed.xml",
            "http://0.0.0.0/feed.xml",
        ] {
            assert!(url_host_is_non_public(internal), "{internal}");
            assert!(
                !discovered_url_allowed("https://example.com/page", internal),
                "{internal}"
            );
            assert!(!discovered_url_allowed("", internal), "{internal}");
        }
        for public in [
            "https://example.com/feed.xml",
            "https://8.8.8.8/feed.xml",
            "https://[2606:4700:4700::1111]/feed.xml",
        ] {
            assert!(!url_host_is_non_public(public), "{public}");
            assert!(discovered_url_allowed("https://example.com/", public));
            assert!(discovered_url_allowed("", public));
        }
        // موقع محلي يعرض خلاصته/وسائطه من نفس مضيفه مشروع.
        assert!(discovered_url_allowed(
            "http://127.0.0.1:8080/blog",
            "http://127.0.0.1:8080/feed.xml"
        ));
        assert!(!discovered_url_allowed(
            "http://127.0.0.1:8080/blog",
            "http://192.168.1.1/feed.xml"
        ));
        // الاكتشاف نفسه يصفّي، لا التأكيد وحده.
        let html = r#"<link rel="alternate" type="application/rss+xml" href="http://127.0.0.1:9/feed.xml">
        <link rel="alternate" type="application/atom+xml" href="/atom.xml">
        <video src="http://169.254.169.254/v.mp4"></video>
        <video src="/ok.mp4"></video>"#;
        assert_eq!(
            discover_feed_urls(html, "https://example.com/news"),
            vec!["https://example.com/atom.xml".to_string()]
        );
        let media = detect_media(html, "https://example.com/watch", "t");
        assert_eq!(media.len(), 1);
        assert_eq!(media[0].url, "https://example.com/ok.mp4");
        // خبر برابط داخلي من خلاصة عامة يسقط، والنسبي يُحلّ.
        let rss = r#"<rss><channel>
        <item><title>داخلي</title><link>http://127.0.0.1/admin</link></item>
        <item><title>نسبي</title><link>/news/2?token=secret&amp;x=1</link></item>
        </channel></rss>"#;
        let items = parse_feed(rss, "https://example.com/feed.xml");
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].link, "https://example.com/news/2?x=1");
    }

    #[test]
    fn c6s7_crate_bridges_match_translated_logic() {
        // Speedreader: تلميح الأصل من الرابط.
        assert!(url_looks_readable_hint(
            "https://example.com/2026/12/18/story.html"
        ));
        assert!(url_looks_readable_hint("https://blog.example.com/post"));
        assert!(!url_looks_readable_hint("https://example.com/"));
        assert_eq!(READER_PREF_THEME, "brave.speedreader.theme");
        // Playlist: خريطة mime الأصل تحسم ما لم تعرفه
        // قوائمنا اليدوية، وبدائل shell تبقى معلنة.
        assert_eq!(DEFAULT_PLAYLIST_ID, "default");
        assert_eq!(
            media_kind_for("https://x.example/a", "audio/mpeg"),
            Some("audio")
        );
        assert_eq!(media_kind_for("https://x.example/a.aac", ""), Some("audio"));
        assert_eq!(media_kind_for("https://x.example/a.ts", ""), Some("video"));
        assert_eq!(media_kind_for("https://x.example/a.oga", ""), Some("audio"));
        assert_eq!(
            media_kind_for("https://x.example/a", "application/vnd.apple.mpegurl"),
            Some("stream")
        );
        assert_eq!(media_kind_for("https://x.example/a.mov", ""), Some("video"));
        assert_eq!(
            media_kind_for("https://x.example/a.opus", ""),
            Some("audio")
        );
        assert_eq!(media_kind_for("https://x.example/a.txt", ""), None);
        // News: قرار التفعيل الافتراضي الأصلي.
        assert!(news_default_enabled_for_locale("en", "US"));
        assert!(news_default_enabled_for_locale("de", "DE"));
        assert!(!news_default_enabled_for_locale("ar", "EG"));
        assert_eq!(
            parse_locale_value("ar_EG.UTF-8"),
            Some(("ar".into(), "EG".into()))
        );
        assert_eq!(parse_locale_value("C"), None);
        // الترجمة/المساعد: افتراضيات الأصل بلا خدمة مخترعة.
        assert!(!auto_translate_enabled_by_default());
        assert!(assistant_feature_enabled_by_default());
        assert!(assistant_history_enabled_by_default());
        // Sync QR: محقق الكريت نفسه، بلا حفظ بذرة.
        let not_after = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs()
            + 600;
        let seed = "ab".repeat(32);
        let json = format!(
            "{{\"version\":\"2\",\"sync_code_hex\":\"{seed}\",\"not_after\":\"{not_after}\"}}"
        );
        assert_eq!(validate_sync_qr_data(&json), ("valid", true));
        assert_eq!(validate_sync_qr_data("garbage"), ("not-well-formed", false));
        assert_eq!(SYNC_QR_CURRENT_VERSION, 2);
    }

    #[test]
    fn c6s7_sync_payload_strict_and_secret_stripping() {
        // قسم مقطوع/مكرر/غير مسموح يرفض الحمولة كلها.
        assert!(parse_sync_payload("section\tbookmarks\t100\nshort").is_err());
        let dup = build_sync_payload(&[("bookmarks", "a\n"), ("bookmarks", "b\n")]);
        assert!(parse_sync_payload(&dup).is_err());
        assert!(parse_sync_payload("section\tvault\t3\nabc\n").is_err());
        assert!(parse_sync_payload("garbage").is_err());
        assert_eq!(parse_sync_payload("").unwrap().len(), 0);
        // أسرار query تُنزع وباقي الرابط يبقى.
        assert_eq!(
            strip_secret_query_params(
                "https://user:pass@example.com/p?token=abc&x=1&API_KEY=k#frag"
            ),
            "https://example.com/p?x=1"
        );
        // master خزنة مرحلة 6 وpassphrase مزامنة مرحلة 7
        // يُنزعان ولو مرمّز اسماهما (C6-FIX-S67).
        assert_eq!(
            strip_secret_query_params("https://example.com/p?master=m&%70assphrase=s&key=k&x=1"),
            "https://example.com/p?x=1"
        );
        assert_eq!(
            strip_secret_query_params("https://example.com/p?passphrase%3Dhidden&y=2"),
            "https://example.com/p?passphrase%3Dhidden&y=2"
        );
        assert_eq!(
            percent_decode_bounded("onyx%253A%252F%252Fsync"),
            "onyx://sync"
        );
        // endpoint: IPv6 loopback يعمل، وquery/منفذ فاسد لا.
        assert!(validate_service_endpoint("http://[::1]:5000/translate"));
        assert!(validate_service_endpoint("http://127.5.0.9:5000/translate"));
        assert!(!validate_service_endpoint(
            "https://api.example.com/v1?api_key=secret"
        ));
        assert!(!validate_service_endpoint("https://a..b/v1"));
        assert!(!validate_service_endpoint("https://example.com:99999/v1"));
        // صيغة loopback المتنكرة تُقنَّن ل127.0.0.1 عند المحرك.
        assert!(validate_service_endpoint("http://2130706433:5000/v1"));
        // مفتاح المساعد بحقن ترويسة مرفوض قبل أي طلب.
        assert!(build_chat_request(
            "https://api.example.com/v1",
            "m",
            "k\r\nInjected: x",
            &[("user".into(), "hi".into())]
        )
        .is_none());
    }

    #[test]
    fn field_escape_roundtrip() {
        let s = "أ\tب\nج\\د";
        assert_eq!(unesc_field(&esc_field(s)), s);
    }

    #[test]
    fn c6_final_int_sync_bundle_purpose_bound_and_upgrade_flag() {
        // REVSEC-06: حزمة Sync مختومة بغرضها في AAD —
        // فكها بغرض خزنة/محفظة/عام بنفس كلمة السر يفشل
        // مصادقةً، وفكها بغرض Sync ينجح، ولا تحتاج
        // ترقية؛ حزمة V1 الشكل تُعلَّم للترقية.
        use crate::vault::{
            decrypt_with_password, decrypt_with_password_for, PURPOSE_EVM_WALLET,
            PURPOSE_PASSWORD_VAULT,
        };
        let payload = build_sync_payload(&[("bookmarks", "عنوان\thttps://example.com\t\t1\n")]);
        let bundle = export_sync_bundle("passphrase-123", &payload).unwrap();
        assert!(!sync_bundle_needs_upgrade(&bundle));
        assert_eq!(
            import_sync_bundle("passphrase-123", &bundle).unwrap(),
            payload
        );
        let sealed = bundle.lines().nth(1).unwrap();
        assert!(decrypt_with_password_for(PURPOSE_SYNC_BUNDLE, "passphrase-123", sealed).is_ok());
        for wrong in [PURPOSE_PASSWORD_VAULT, PURPOSE_EVM_WALLET] {
            assert!(decrypt_with_password_for(wrong, "passphrase-123", sealed).is_err());
        }
        assert!(decrypt_with_password("passphrase-123", sealed).is_err());
        assert!(sync_bundle_needs_upgrade(
            "ONYX-SYNC-1\nONYX-VAULT-1 310000 aa bb cc\n"
        ));
        assert!(sync_bundle_needs_upgrade("not a bundle"));
    }

    #[test]
    fn team7_secfix_brave_service_hosts_and_strict_bundle() {
        for url in [
            "https://translate.brave.com/translate",
            "https://leo-ai.brave.app/v1/chat/completions",
            "https://api.brave.software/v1",
            "https://search.bravesoftware.com/v1",
            "https://BRAVE.COM./v1",
        ] {
            assert!(!validate_service_endpoint(url), "{url}");
            assert!(build_chat_request(url, "m", "k", &[("user".into(), "hi".into())]).is_none());
        }
        for url in [
            "https://example.com/v1",
            "https://notbrave.com/v1",
            "https://brave.example.com/v1",
        ] {
            assert!(validate_service_endpoint(url), "{url}");
        }
        // حزمة بسطر إضافي ملحق مرفوضة كلها.
        let payload = build_sync_payload(&[("bookmarks", "a\n")]);
        let bundle = export_sync_bundle("passphrase-123", &payload).unwrap();
        assert!(import_sync_bundle("passphrase-123", &format!("{bundle}extra\n")).is_err());
        assert!(import_sync_bundle("passphrase-123", &bundle).is_ok());
    }

    #[cfg(unix)]
    #[test]
    fn tf07_iptc_strip_never_follows_planted_symlinks() {
        use std::os::unix::fs::{symlink, PermissionsExt};
        let dir = std::env::temp_dir().join(format!("onyx-tf07-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        // JPEG: SOI + APP1(Exif) + APP0(JFIF) + EOI.
        let mut jpeg = vec![0xFF, 0xD8];
        jpeg.extend_from_slice(&[0xFF, 0xE1, 0x00, 0x08]);
        jpeg.extend_from_slice(b"Exif\0\0");
        jpeg.extend_from_slice(&[0xFF, 0xE0, 0x00, 0x10]);
        jpeg.extend_from_slice(b"JFIF\0\x01\x01\0\0\x01\0\x01\0\0");
        jpeg.extend_from_slice(&[0xFF, 0xD9]);

        // 1) رابط مزروع بالاسم المتوقع القديم نحو ضحية:
        // التجريد ينجح بملف حصري والضحية لا تُمس.
        let victim = dir.join("victim.txt");
        std::fs::write(&victim, "VICTIM").unwrap();
        let photo = dir.join("photo.jpg");
        std::fs::write(&photo, &jpeg).unwrap();
        std::fs::set_permissions(&photo, std::fs::Permissions::from_mode(0o640)).unwrap();
        symlink(
            &victim,
            dir.join(format!(".photo.jpg.onyx-iptc-{}", std::process::id())),
        )
        .unwrap();
        assert_eq!(
            strip_image_metadata_file_safe(&photo),
            IptcStripOutcome::Stripped
        );
        assert_eq!(std::fs::read_to_string(&victim).unwrap(), "VICTIM");
        let stripped = std::fs::read(&photo).unwrap();
        assert!(!stripped.windows(4).any(|w| w == b"Exif"));
        assert!(stripped.windows(4).any(|w| w == b"JFIF"));
        assert_eq!(
            std::fs::metadata(&photo).unwrap().permissions().mode() & 0o777,
            0o640
        );
        // بلا بيانات الآن: لا مساس ولا ادعاء.
        assert_eq!(
            strip_image_metadata_file_safe(&photo),
            IptcStripOutcome::NoMetadata
        );

        // 2) الهدف نفسه رابط نحو صورة حقيقية: رفض،
        // والهدف الحقيقي لا يُقرأ ولا يُكتب عبر الرابط.
        let real = dir.join("real.jpg");
        std::fs::write(&real, &jpeg).unwrap();
        let link = dir.join("link.jpg");
        symlink(&real, &link).unwrap();
        assert_eq!(
            strip_image_metadata_file_safe(&link),
            IptcStripOutcome::Rejected
        );
        assert_eq!(std::fs::read(&real).unwrap(), jpeg);
        assert!(std::fs::symlink_metadata(&link)
            .unwrap()
            .file_type()
            .is_symlink());

        // 3) صيغة فاسدة ومجلد: رفض بلا كتابة.
        let bad = dir.join("bad.jpg");
        std::fs::write(&bad, b"not a jpeg at all").unwrap();
        assert_eq!(
            strip_image_metadata_file_safe(&bad),
            IptcStripOutcome::Rejected
        );
        assert_eq!(std::fs::read(&bad).unwrap(), b"not a jpeg at all");
        assert_eq!(
            strip_image_metadata_file_safe(&dir),
            IptcStripOutcome::Rejected
        );
        // لا مؤقتات متبقية منا (المزروع وحده باقٍ).
        let leftovers: Vec<String> = std::fs::read_dir(&dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| n.contains(".onyx-iptc-") && !n.ends_with(&std::process::id().to_string()))
            .collect();
        assert!(leftovers.is_empty(), "{leftovers:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
