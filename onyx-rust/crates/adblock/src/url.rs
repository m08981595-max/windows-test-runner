//! أدوات مضيف/رابط نقية لمحرك الحجب (PSL مدمجة مختصرة
//! في [`crate::psl`] — أوسع من آخر مقطعين، ليست كاملة).

/// مضيف رابط (بلا منفذ/مسار/userinfo)، حروف صغيرة.
pub fn host_of(url: &str) -> String {
    let after = url.split("://").nth(1).unwrap_or(url);
    let authority = after.split(['/', '?', '#']).next().unwrap_or("");
    let hostport = authority.rsplit('@').next().unwrap_or("");
    if let Some(rest) = hostport.strip_prefix('[') {
        return rest.split(']').next().unwrap_or("").to_lowercase();
    }
    hostport
        .split(':')
        .next()
        .unwrap_or("")
        .trim_end_matches('.')
        .to_lowercase()
}

pub fn is_ip_host(host: &str) -> bool {
    host.contains(':')
        || (!host.is_empty()
            && host
                .split('.')
                .all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit())))
}

/// اللاحقة العامة لمضيف بقواعد PSL المدمجة المختصرة
/// ([`crate::psl`]): `co.uk`/`github.io` إلخ، وبدائل/
/// استثناءات، وافتراضي `*` لغير المغطى.
pub fn public_suffix(host: &str) -> String {
    crate::psl::public_suffix(host)
}

/// نطاق قابل للتسجيل: لاحقة عامة (PSL مدمجة) + مقطع.
/// IP/localhost/اسم بلا نقطة طرف بذاته. حدّ صريح: قائمة
/// PSL هنا مختصرة لا كاملة — لاحقة نادرة غير مدمجة
/// تسقط لافتراضي آخر مقطعين كما قبل TEAM9.
pub fn registrable(host: &str) -> String {
    let host = host.trim_end_matches('.');
    if is_ip_host(host) || host == "localhost" || !host.contains('.') {
        return host.to_string();
    }
    crate::psl::registrable_domain(host)
}

pub fn is_third_party(request_url: &str, first_party_url: &str) -> bool {
    let a = registrable(&host_of(request_url));
    let b = registrable(&host_of(first_party_url));
    !a.is_empty() && !b.is_empty() && a != b
}

/// `host` هو `domain` أو نطاق فرعي منه.
pub fn host_matches(host: &str, domain: &str) -> bool {
    let host = host.trim_end_matches('.');
    let domain = domain.trim_end_matches('.');
    host == domain || host.ends_with(&format!(".{domain}"))
}

/// تطبيع مضيف قادم من حلّال CNAME أو قائمة: صغير، بلا نقطة
/// أخيرة/مسافات. `None` لما ليس مضيفًا صالح الشكل.
pub fn normalize_host(raw: &str) -> Option<String> {
    let host = raw.trim().trim_end_matches('.').to_lowercase();
    if host.is_empty() || host.len() > 253 || is_ip_host(&host) {
        return None;
    }
    let valid = host.split('.').all(|label| {
        !label.is_empty()
            && label.len() <= 63
            && !label.starts_with('-')
            && !label.ends_with('-')
            && label
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    });
    valid.then_some(host)
}

/// استبدال مضيف رابط بمضيف آخر مع إبقاء المخطط والمسار
/// والاستعلام (لإعادة فحص الهدف بعد فك CNAME). المنفذ
/// وuserinfo يُسقطان عمدًا: الفحص على المضيف الكنسي وحده.
pub fn replace_host(url: &str, new_host: &str) -> String {
    let (scheme, rest) = match url.split_once("://") {
        Some((s, r)) => (s, r),
        None => ("https", url),
    };
    let tail_start = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    format!("{scheme}://{new_host}{}", &rest[tail_start..])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn host_extraction() {
        assert_eq!(
            host_of("https://User@Sub.Example.COM:8443/a?b"),
            "sub.example.com"
        );
        assert_eq!(host_of("http://[::1]:8080/a"), "::1");
        assert_eq!(host_of("https://example.com./a"), "example.com");
    }

    #[test]
    fn registrable_and_third_party() {
        assert_eq!(registrable("a.b.example.com"), "example.com");
        assert_eq!(registrable("www.bbc.co.uk"), "bbc.co.uk");
        assert_eq!(registrable("alice.github.io"), "alice.github.io");
        assert!(!is_third_party(
            "https://cdn.bbc.co.uk/x",
            "https://www.bbc.co.uk/"
        ));
        assert!(is_third_party(
            "https://alice.github.io/x",
            "https://bob.github.io/"
        ));
        assert_eq!(registrable("127.0.0.1"), "127.0.0.1");
        assert!(!is_third_party(
            "https://cdn.site.example/x",
            "https://site.example/"
        ));
        assert!(is_third_party(
            "https://tracker.example/x",
            "https://site.example/"
        ));
        assert!(is_third_party(
            "http://localhost:1/x",
            "http://127.0.0.1:1/"
        ));
    }

    #[test]
    fn normalize_and_replace() {
        assert_eq!(
            normalize_host(" Tracker.Example. ").as_deref(),
            Some("tracker.example")
        );
        assert_eq!(normalize_host("bad host!"), None);
        assert_eq!(normalize_host("1.2.3.4"), None);
        assert_eq!(normalize_host("-bad.example"), None);
        assert_eq!(
            replace_host("https://cdn.site.example:443/t.js?v=1", "tracker.example"),
            "https://tracker.example/t.js?v=1"
        );
    }
}
