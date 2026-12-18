//! تفسير ما يكتبه المستخدم في شريط العنوان (omnibox).
//!
//! قواعد الشريحة الأولى، بترتيب الفحص:
//! 1. فارغ → صفحة التبويب الجديد.
//! 2. صفحات داخلية `onyx://…` المعروفة، و`about:blank`.
//! 3. رابط كامل بـ`http://` أو `https://` كما هو.
//! 4. مضيف بلا مخطط (نطاق فيه نقطة، أو `localhost`، أو IP)
//!    → يُستكمل مخططه (`https`، و`http` لـlocalhost/IP المحلي).
//! 5. أي شيء آخر → Search.
//!
//! هذا تفسير عنوان فقط؛ جلب الصفحة وعرضها عمل محرك Chromium
//! الذي لم يُربط بعد، ولا يُدّعى هنا غير ذلك.

/// صفحات ONYX RUST الداخلية في الشريحة الأولى.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum InternalPage {
    NewTab,
    Settings,
    Bookmarks,
    Downloads,
    History,
    Passwords,
    Permissions,
    ClearData,
    Extensions,
    Wallet,
    Reliability,
    Import,
    Update,
    Accessibility,
    Recovery,
    Reader,
    Translate,
    News,
    Playlist,
    Leo,
    Sync,
    Tor,
    Vpn,
    Rewards,
    Version,
    Shortcuts,
}

impl InternalPage {
    /// عنوان الصفحة الداخلية كما يظهر في شريط العنوان.
    #[must_use]
    pub const fn url(self) -> &'static str {
        match self {
            Self::NewTab => "onyx://newtab",
            Self::Settings => "onyx://settings",
            Self::Bookmarks => "onyx://bookmarks",
            Self::Downloads => "onyx://downloads",
            Self::History => "onyx://history",
            Self::Passwords => "onyx://passwords",
            Self::Permissions => "onyx://permissions",
            Self::ClearData => "onyx://clear-data",
            Self::Extensions => "onyx://extensions",
            Self::Wallet => "onyx://wallet",
            Self::Reliability => "onyx://reliability",
            Self::Import => "onyx://import",
            Self::Update => "onyx://update",
            Self::Accessibility => "onyx://accessibility",
            Self::Recovery => "onyx://recovery",
            Self::Reader => "onyx://reader",
            Self::Translate => "onyx://translate",
            Self::News => "onyx://news",
            Self::Playlist => "onyx://playlist",
            Self::Leo => "onyx://leo",
            Self::Sync => "onyx://sync",
            Self::Tor => "onyx://tor",
            Self::Vpn => "onyx://vpn",
            Self::Rewards => "onyx://rewards",
            Self::Version => "onyx://version",
            Self::Shortcuts => "onyx://shortcuts",
        }
    }

    /// عنوان التبويب.
    #[must_use]
    pub const fn title(self) -> &'static str {
        match self {
            Self::NewTab => "New Tab",
            Self::Settings => "Settings",
            Self::Bookmarks => "Bookmarks",
            Self::Downloads => "Downloads",
            Self::History => "History",
            Self::Passwords => "Passwords",
            Self::Permissions => "Permissions",
            Self::ClearData => "Clear data",
            Self::Extensions => "Extensions",
            Self::Wallet => "Wallet",
            Self::Reliability => "Reliability",
            Self::Import => "Import",
            Self::Update => "Update",
            Self::Accessibility => "Accessibility",
            Self::Recovery => "Recovery",
            Self::Reader => "Speedreader",
            Self::Translate => "Translate",
            Self::News => "News",
            Self::Playlist => "Playlist",
            Self::Leo => "ONYX Assistant",
            Self::Sync => "Sync",
            Self::Tor => "Tor",
            Self::Vpn => "VPN",
            Self::Rewards => "Rewards",
            Self::Version => "Version",
            Self::Shortcuts => "Keyboard shortcuts",
        }
    }

    fn from_url(url: &str) -> Option<Self> {
        let url = url.split('?').next().unwrap_or(url);
        [
            Self::NewTab,
            Self::Settings,
            Self::Bookmarks,
            Self::Downloads,
            Self::History,
            Self::Passwords,
            Self::Permissions,
            Self::ClearData,
            Self::Extensions,
            Self::Wallet,
            Self::Reliability,
            Self::Import,
            Self::Update,
            Self::Accessibility,
            Self::Recovery,
            Self::Reader,
            Self::Translate,
            Self::News,
            Self::Playlist,
            Self::Leo,
            Self::Sync,
            Self::Tor,
            Self::Vpn,
            Self::Rewards,
            Self::Version,
            Self::Shortcuts,
        ]
        .into_iter()
        .find(|page| page.url().eq_ignore_ascii_case(url))
    }
}

/// وجهة تنقّل محسومة من نص شريط العنوان.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NavigationTarget {
    Internal(InternalPage),
    /// رابط ويب كامل جاهز للمحرك (غير المربوط بعد).
    Url(String),
    /// Search: الاستعلام الأصلي ورابط صفحة النتائج.
    Search {
        query: String,
        url: String,
    },
}

impl NavigationTarget {
    /// ما يُعرض في شريط العنوان بعد التنقّل.
    #[must_use]
    pub fn display_url(&self) -> &str {
        match self {
            Self::Internal(page) => page.url(),
            Self::Url(url) => url,
            Self::Search { url, .. } => url,
        }
    }

    /// عنوان تبويب مبدئي قبل أن يرد المحرك بعنوان الصفحة الحقيقي.
    #[must_use]
    pub fn provisional_title(&self) -> String {
        match self {
            Self::Internal(page) => page.title().to_owned(),
            Self::Url(url) => host_of(url).unwrap_or(url).to_owned(),
            Self::Search { query, .. } => format!("{query} — Search"),
        }
    }
}

/// بحث ONYX الافتراضي (SPEC بند 25): صفحة داخلية
/// بنتائج محلية وبوابة خدمة صريحة، لا نقطة Brave.
pub const SEARCH_URL_PREFIX: &str = "onyx://search?q=";

/// حسم نص شريط العنوان إلى وجهة تنقّل.
#[must_use]
pub fn resolve_input(input: &str) -> NavigationTarget {
    let text = input.trim();
    if text.is_empty() {
        return NavigationTarget::Internal(InternalPage::NewTab);
    }
    if let Some(page) = InternalPage::from_url(text) {
        // query فعل/عرض لا تُرمى (S45-03/04).
        if text.contains('?') {
            return NavigationTarget::Url(text.to_owned());
        }
        return NavigationTarget::Internal(page);
    }
    // أي onyx:// لا يذهب بحثًا خارجيًا أبدًا (S45-04):
    // رابط فعل ملصوق فيه سر لا يصل محرك بحث.
    if text.to_ascii_lowercase().starts_with("onyx://") {
        return NavigationTarget::Url(text.to_owned());
    }
    if text.eq_ignore_ascii_case("about:blank") {
        return NavigationTarget::Url("about:blank".to_owned());
    }
    let lower = text.to_ascii_lowercase();
    if lower.starts_with("https://") || lower.starts_with("http://") {
        // المخطط يُطبَّع صغيرًا كما تفعل المتصفحات، والباقي كما هو.
        let scheme_len = if lower.starts_with("https://") { 8 } else { 7 };
        return NavigationTarget::Url(format!("{}{}", &lower[..scheme_len], &text[scheme_len..]));
    }
    if let Some(url) = complete_host(text) {
        return NavigationTarget::Url(url);
    }
    NavigationTarget::Search {
        query: text.to_owned(),
        url: format!("{SEARCH_URL_PREFIX}{}", percent_encode_query(text)),
    }
}

/// استكمال مضيف بلا مخطط، أو `None` إن لم يكن مضيفًا مقنعًا.
fn complete_host(text: &str) -> Option<String> {
    if text.contains(char::is_whitespace) {
        return None;
    }
    let authority = text.split(['/', '?', '#']).next()?;
    // بيانات مستخدم اختيارية قبل `@`؛ المضيف ما بعد آخر `@`.
    let host_port = authority.rsplit('@').next()?;
    // IPv6 بين قوسين، بمنفذ اختياري صالح بعدهما.
    if let Some(rest) = host_port.strip_prefix('[') {
        let (inside, after) = rest.split_once(']')?;
        if inside.contains(':')
            && inside
                .chars()
                .all(|c| c.is_ascii_hexdigit() || c == ':' || c == '.')
            && valid_port_suffix(after)
        {
            return Some(format!("http://{text}"));
        }
        return None;
    }
    let (host, port_suffix) = match host_port.split_once(':') {
        Some((host, port)) => (host, Some(port)),
        None => (host_port, None),
    };
    // منفذ حاضر يجب أن يكون رقمًا داخل 0..=65535، وإلا فليس مضيفًا.
    if let Some(port) = port_suffix {
        if port.is_empty() || port.parse::<u16>().is_err() {
            return None;
        }
    }
    if host.eq_ignore_ascii_case("localhost") || is_ipv4(host) {
        return Some(format!("http://{text}"));
    }
    // نطاق: نقطة واحدة على الأقل، وكل جزء حروف/أرقام/شرطة،
    // والجزء الأخير حرفي طوله حرفان فأكثر (لا رقمًا خالصًا).
    // نقطة أخيرة واحدة (جذر DNS) مقبولة كما في المتصفحات.
    let host = host.strip_suffix('.').unwrap_or(host);
    let labels: Vec<&str> = host.split('.').collect();
    if labels.len() < 2 {
        return None;
    }
    let valid_label = |label: &str| {
        !label.is_empty()
            && !label.starts_with('-')
            && !label.ends_with('-')
            && label.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
    };
    let tld = labels[labels.len() - 1];
    if labels.iter().all(|l| valid_label(l))
        && tld.len() >= 2
        && tld.chars().all(|c| c.is_ascii_alphabetic())
    {
        return Some(format!("https://{text}"));
    }
    None
}

/// لاحقة منفذ بعد قوس IPv6: فارغة أو `:رقم` داخل 0..=65535.
fn valid_port_suffix(after: &str) -> bool {
    after.is_empty()
        || after
            .strip_prefix(':')
            .is_some_and(|port| !port.is_empty() && port.parse::<u16>().is_ok())
}

fn is_ipv4(host: &str) -> bool {
    let parts: Vec<&str> = host.split('.').collect();
    parts.len() == 4
        && parts
            .iter()
            .all(|p| !p.is_empty() && p.parse::<u8>().is_ok())
}

/// مضيف رابط كامل (لعرضه عنوانًا مبدئيًا)، بلا منفذ.
#[must_use]
pub fn host_of(url: &str) -> Option<&str> {
    let rest = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))?;
    let authority = rest.split(['/', '?', '#']).next()?;
    let host_port = authority.rsplit('@').next()?;
    if let Some(inside) = host_port.strip_prefix('[') {
        let host = inside.split(']').next()?;
        return (!host.is_empty()).then_some(host);
    }
    let host = host_port.split(':').next()?;
    (!host.is_empty()).then_some(host)
}

/// ترميز استعلام Search: غير المحجوز يمر، والمسافة `+`، والباقي `%XX`.
#[must_use]
pub fn percent_encode_query(query: &str) -> String {
    let mut out = String::with_capacity(query.len());
    for byte in query.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char);
            }
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_and_internal_pages() {
        assert_eq!(
            resolve_input("  "),
            NavigationTarget::Internal(InternalPage::NewTab)
        );
        assert_eq!(
            resolve_input("onyx://settings"),
            NavigationTarget::Internal(InternalPage::Settings)
        );
        assert_eq!(
            resolve_input("onyx://unknown?action=x&master=secret"),
            NavigationTarget::Url("onyx://unknown?action=x&master=secret".to_owned())
        );
    }

    #[test]
    fn full_urls_pass_through() {
        assert_eq!(
            resolve_input("https://example.com/a?b=c"),
            NavigationTarget::Url("https://example.com/a?b=c".to_owned())
        );
        assert_eq!(
            resolve_input("about:blank"),
            NavigationTarget::Url("about:blank".to_owned())
        );
    }

    #[test]
    fn bare_hosts_get_a_scheme() {
        assert_eq!(
            resolve_input("example.com/path"),
            NavigationTarget::Url("https://example.com/path".to_owned())
        );
        assert_eq!(
            resolve_input("sub.example.co.uk"),
            NavigationTarget::Url("https://sub.example.co.uk".to_owned())
        );
        assert_eq!(
            resolve_input("localhost:8080/x"),
            NavigationTarget::Url("http://localhost:8080/x".to_owned())
        );
        assert_eq!(
            resolve_input("192.168.1.1"),
            NavigationTarget::Url("http://192.168.1.1".to_owned())
        );
    }

    #[test]
    fn everything_else_is_search() {
        for input in ["hello world", "example", "1.5", "what is rust?"] {
            assert!(
                matches!(resolve_input(input), NavigationTarget::Search { .. }),
                "{input} should be a search"
            );
        }
        assert_eq!(percent_encode_query("a b&c"), "a+b%26c");
        // العربية تُرمَّز بايتات UTF-8.
        assert_eq!(percent_encode_query("سلام"), "%D8%B3%D9%84%D8%A7%D9%85");
    }

    #[test]
    fn scheme_case_ports_and_ipv6() {
        // مخطط بأحرف كبيرة يُطبَّع، لا يتحول لبحث.
        assert_eq!(
            resolve_input("HTTPS://Example.com/x"),
            NavigationTarget::Url("https://Example.com/x".to_owned())
        );
        assert_eq!(
            resolve_input("ONYX://Settings"),
            NavigationTarget::Internal(InternalPage::Settings)
        );
        // منفذ غير صالح ليس مضيفًا.
        for input in ["example.com:99999", "example.com:abc", "example.com:"] {
            assert!(
                matches!(resolve_input(input), NavigationTarget::Search { .. }),
                "{input} should be a search"
            );
        }
        assert_eq!(
            resolve_input("example.com:8443/x"),
            NavigationTarget::Url("https://example.com:8443/x".to_owned())
        );
        // IPv6 ونقطة جذر أخيرة وبيانات مستخدم.
        assert_eq!(
            resolve_input("[::1]:8080/x"),
            NavigationTarget::Url("http://[::1]:8080/x".to_owned())
        );
        assert_eq!(
            resolve_input("example.com./x"),
            NavigationTarget::Url("https://example.com./x".to_owned())
        );
        assert_eq!(host_of("https://user@example.com/x"), Some("example.com"));
        assert_eq!(host_of("http://[::1]:8080/x"), Some("::1"));
    }

    #[test]
    fn titles_and_hosts() {
        assert_eq!(host_of("https://example.com:8443/x"), Some("example.com"));
        assert_eq!(host_of("onyx://newtab"), None);
        assert_eq!(
            resolve_input("example.com").provisional_title(),
            "example.com"
        );
        assert_eq!(
            resolve_input("onyx://downloads").provisional_title(),
            "Downloads"
        );
    }
}
