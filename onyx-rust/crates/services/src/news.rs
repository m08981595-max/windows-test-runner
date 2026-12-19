//! News — مقابلنا الخاص: كتالوج ناشرين/قنوات وخلاصة
//! مجمعة من خدمتنا عند تهيئتها، وبناء الخلاصة وترتيبها
//! وإشارات التخصيص محليًا كما الأصل، وخلاصات مباشرة
//! RSS من مصدرها وOPML بلا خادمنا. العروض (deals) بلا
//! مصدر خاص تبقى غائبة صراحة لا محتوى مخترعًا. قرار
//! اللغات/الافتراضي من كريت news الحالي.

use crate::{bounded_text, valid_web_url};
use std::collections::BTreeMap;

/// حدود كتالوج/خلاصة محلية: مدخل خدمة أو RSS مخترق لا
/// يغرق الذاكرة ولا الواجهة.
pub const MAX_PUBLISHERS: usize = 2_000;
pub const MAX_ARTICLES: usize = 10_000;
pub const MAX_DIRECT_FEEDS: usize = 500;
pub const MAX_FEED_LIMIT: usize = 200;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UserEnabled {
    ExplicitOn,
    ExplicitOff,
    Unmodified,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Publisher {
    pub id: String,
    pub name: String,
    pub category: String,
    pub locales: Vec<String>,
    pub channels: Vec<String>,
    pub rank: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Article {
    pub title: String,
    pub description: String,
    pub url: String,
    pub publisher_id: String,
    pub channels: Vec<String>,
    pub published_at: i64,
    pub popularity: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FeedState {
    Loading,
    Ready,
    NoArticles,
    NoFeeds,
    ConnectionError,
    CaughtUp,
}

pub struct NewsService {
    pub opted_in: bool,
    pub show_on_ntp: bool,
    pub open_in_new_tab: bool,
    /// `kShouldShowToolbarButton` افتراضيه true في الأصل.
    pub show_toolbar_button: bool,
    /// `kBraveNewsOptInTrial` مسجل false
    /// (`pref_names.cc:102`).
    pub opt_in_trial: bool,
    /// `kBraveNewsDisabledByPolicy` مسجل false
    /// (سطر 107)؛ لا يعمل إلا وهو مُدار بالسياسة.
    pub disabled_by_policy: bool,
    /// هل قيمة التعطيل مُدارة فعلًا
    /// (`IsManagedPreference` في قرار الأصل).
    pub disabled_by_policy_managed: bool,
    publishers: Vec<Publisher>,
    articles: Vec<Article>,
    publisher_pref: BTreeMap<String, UserEnabled>,
    channel_sub: BTreeMap<String, bool>,
    visit_signal: BTreeMap<String, u32>,
    direct_feeds: Vec<String>,
}

impl Default for NewsService {
    fn default() -> Self {
        Self::new()
    }
}

impl NewsService {
    pub fn new() -> Self {
        // بلا لغة/بلد معلومين لا يُدَّعى تفعيل افتراضي:
        // الأصل يسجّل `kNewTabPageShowToday` بقيمة
        // `IsUserInDefaultEnabledLocale()` لا `true` مطلقة
        // (`components/brave_news/common/pref_names.cc`).
        Self::new_for_locale("", "")
    }

    /// افتراضات التسجيل كما الأصل: `kBraveNewsOptedIn`
    /// ‏false، و`kNewTabPageShowToday` من اللغة/البلد،
    /// و`kBraveNewsOpenArticlesInNewTab` ‏true.
    pub fn new_for_locale(language: &str, country: &str) -> Self {
        Self {
            opted_in: false,
            show_on_ntp: Self::default_enabled_for_locale(language, country),
            open_in_new_tab: true,
            show_toolbar_button: true,
            opt_in_trial: false,
            disabled_by_policy: false,
            disabled_by_policy_managed: false,
            publishers: Vec::new(),
            articles: Vec::new(),
            publisher_pref: BTreeMap::new(),
            channel_sub: BTreeMap::new(),
            visit_signal: BTreeMap::new(),
            direct_feeds: Vec::new(),
        }
    }

    /// افتراضي اللغة/البلد بقرار كريت news المترجم.
    pub fn default_enabled_for_locale(language: &str, country: &str) -> bool {
        onyx_rust_news::is_user_in_default_enabled_locale(language, country)
    }

    /// `brave_news::IsEnabled` حرفيًا
    /// (`common/pref_names.cc:122-129`): تعطيل سياسة
    /// مُدار وtrue يطفئ، وإلا يلزم إظهار اليوم
    /// والانضمام معًا — لا الانضمام وحده.
    pub fn is_enabled(&self) -> bool {
        if self.disabled_by_policy_managed && self.disabled_by_policy {
            return false;
        }
        self.show_on_ntp && self.opted_in
    }

    /// تحميل كتالوج خدمتنا (أو كتالوج محلي للاختبار).
    /// يصفّي الفاسد بدل قبوله للواجهة: معرّف مكرر/فارغ،
    /// رابط مقال غير ويب (`javascript:` إلخ)، مقال لناشر
    /// غير موجود، وتجاوز الحدود. يرجع (ناشرون، مقالات)
    /// مقبولين حتى لا يختفي الرفض صامتًا عن المنادي.
    pub fn load_catalog(
        &mut self,
        publishers: Vec<Publisher>,
        articles: Vec<Article>,
    ) -> (usize, usize) {
        let mut seen_publishers = std::collections::BTreeSet::new();
        self.publishers = publishers
            .into_iter()
            .filter(|p| {
                bounded_text(&p.id, 128, false)
                    && !p.id.trim().is_empty()
                    && bounded_text(&p.name, 256, false)
                    && seen_publishers.insert(p.id.clone())
            })
            .take(MAX_PUBLISHERS)
            .collect();
        let known: std::collections::BTreeSet<&str> =
            self.publishers.iter().map(|p| p.id.as_str()).collect();
        let mut seen_urls = std::collections::BTreeSet::new();
        self.articles = articles
            .into_iter()
            .filter(|a| {
                known.contains(a.publisher_id.as_str())
                    && valid_web_url(&a.url)
                    && bounded_text(&a.title, 512, false)
                    && !a.title.trim().is_empty()
                    && bounded_text(&a.description, 4096, true)
                    && seen_urls.insert(a.url.clone())
            })
            .take(MAX_ARTICLES)
            .collect();
        (self.publishers.len(), self.articles.len())
    }

    pub fn set_publisher(&mut self, id: &str, pref: UserEnabled) {
        if bounded_text(id, 128, false) && !id.trim().is_empty() {
            self.publisher_pref.insert(id.into(), pref);
        }
    }
    pub fn set_channel(&mut self, channel: &str, subscribed: bool) {
        if bounded_text(channel, 128, false) && !channel.trim().is_empty() {
            self.channel_sub.insert(channel.into(), subscribed);
        }
    }
    pub fn record_visit(&mut self, publisher_id: &str) {
        if bounded_text(publisher_id, 128, false) {
            let slot = self.visit_signal.entry(publisher_id.into()).or_default();
            // تشبّع لا فيض: إشارة ترتيب لا تستحق ذعرًا/التفافًا.
            *slot = slot.saturating_add(1);
        }
    }

    fn publisher_visible(&self, p: &Publisher) -> bool {
        match self.publisher_pref.get(&p.id) {
            Some(UserEnabled::ExplicitOff) => false,
            Some(UserEnabled::ExplicitOn) => true,
            _ => {
                // غير معدَّل: يظهر إن اشترك المستخدم في قناة له
                // أو لم يخصص شيئًا بعد (خلاصة اكتشاف).
                self.channel_sub.is_empty()
                    || p.channels
                        .iter()
                        .any(|c| self.channel_sub.get(c).copied().unwrap_or(false))
            }
        }
    }

    /// خلاصة «المتابَع» مرتبة محليًا: إشارة اشتراك + زيارة
    /// + شعبية + حداثة. بلا opt-in لا خلاصة.
    pub fn following_feed(&self, limit: usize) -> (FeedState, Vec<Article>) {
        if !self.is_enabled() {
            return (FeedState::NoFeeds, Vec::new());
        }
        if self.publishers.is_empty() && self.direct_feeds.is_empty() {
            return (FeedState::ConnectionError, Vec::new());
        }
        let visible: Vec<&str> = self
            .publishers
            .iter()
            .filter(|p| self.publisher_visible(p))
            .map(|p| p.id.as_str())
            .collect();
        let limit = limit.min(MAX_FEED_LIMIT);
        let mut scored: Vec<(i64, &Article)> = self
            .articles
            .iter()
            .filter(|a| visible.contains(&a.publisher_id.as_str()))
            .map(|a| {
                let sub = matches!(
                    self.publisher_pref.get(&a.publisher_id),
                    Some(UserEnabled::ExplicitOn)
                ) as i64
                    * 100;
                let visits =
                    self.visit_signal.get(&a.publisher_id).copied().unwrap_or(0) as i64 * 10;
                (
                    sub.saturating_add(visits)
                        .saturating_add(a.popularity as i64)
                        .saturating_add(a.published_at / 86_400),
                    a,
                )
            })
            .collect();
        scored.sort_by_key(|a| std::cmp::Reverse(a.0));
        let out: Vec<Article> = scored
            .into_iter()
            .take(limit)
            .map(|(_, a)| a.clone())
            .collect();
        if out.is_empty() {
            (FeedState::NoArticles, out)
        } else {
            (FeedState::Ready, out)
        }
    }

    pub fn channel_feed(&self, channel: &str, limit: usize) -> Vec<Article> {
        // نفس بوابات خلاصة المتابَع: بلا تفعيل كامل
        // (إظهار+انضمام بلا تعطيل سياسة) أو ناشر مطفأ
        // صراحة لا مقالات.
        if !self.is_enabled() {
            return Vec::new();
        }
        let visible: std::collections::BTreeSet<&str> = self
            .publishers
            .iter()
            .filter(|p| self.publisher_visible(p))
            .map(|p| p.id.as_str())
            .collect();
        self.articles
            .iter()
            .filter(|a| {
                visible.contains(a.publisher_id.as_str()) && a.channels.iter().any(|c| c == channel)
            })
            .take(limit.min(MAX_FEED_LIMIT))
            .cloned()
            .collect()
    }

    /// خلاصة مباشرة من المستخدم: رفض تكرار، وإزالة.
    pub fn add_direct_feed(&mut self, url: &str) -> bool {
        let url = url.trim();
        if !valid_web_url(url)
            || self.direct_feeds.len() >= MAX_DIRECT_FEEDS
            || self.direct_feeds.iter().any(|u| u == url)
        {
            return false;
        }
        self.direct_feeds.push(url.into());
        true
    }
    pub fn direct_feeds(&self) -> &[String] {
        &self.direct_feeds
    }
    pub fn remove_direct_feed(&mut self, url: &str) -> bool {
        let before = self.direct_feeds.len();
        self.direct_feeds.retain(|u| u != url);
        self.direct_feeds.len() != before
    }

    /// تحليل RSS/Atom بسيط محليًا (عناوين وروابط فقط).
    /// حدود صريحة: مدخل >2MiB يُرفض كله، مقالات بحد
    /// [`MAX_ARTICLES`]، روابط ويب فقط، كيانات XML تُفكّ
    /// (`&amp;` إلخ)، ووسوم HTML في الوصف تُجرَّد حتى لا
    /// تصل صفحات shell كمحتوى قابل للحقن.
    pub fn parse_rss(xml: &str, publisher_id: &str) -> Vec<Article> {
        if xml.len() > 2 * 1024 * 1024 || !bounded_text(publisher_id, 128, false) {
            return Vec::new();
        }
        fn decode_entities(text: &str) -> String {
            text.replace("&lt;", "<")
                .replace("&gt;", ">")
                .replace("&quot;", "\"")
                .replace("&apos;", "'")
                .replace("&#39;", "'")
                .replace("&amp;", "&")
        }
        fn strip_tags(text: &str) -> String {
            let mut out = String::with_capacity(text.len());
            let mut in_tag = false;
            for c in text.chars() {
                match c {
                    '<' => in_tag = true,
                    '>' => in_tag = false,
                    _ if !in_tag => out.push(c),
                    _ => {}
                }
            }
            out
        }
        let mut out = Vec::new();
        // RSS ‏<item> وAtom ‏<entry> معًا.
        let items: Vec<&str> = xml
            .split("<item>")
            .skip(1)
            .chain(xml.split("<entry>").skip(1))
            .collect();
        for item in items {
            if out.len() >= MAX_ARTICLES {
                break;
            }
            // حدّ العنصر عند إغلاقه: بلا هذا يلتقط تحليل
            // Atom رابط العنصر التالي في نفس المستند.
            let item = item
                .split("</item>")
                .next()
                .unwrap_or("")
                .split("</entry>")
                .next()
                .unwrap_or("");
            let grab = |tag: &str| -> String {
                item.split(&format!("<{tag}>"))
                    .nth(1)
                    .and_then(|r| r.split(&format!("</{tag}>")).next())
                    .unwrap_or("")
                    .trim()
                    .trim_start_matches("<![CDATA[")
                    .trim_end_matches("]]>")
                    .trim()
                    .to_string()
            };
            let title = decode_entities(&strip_tags(&grab("title")));
            let mut url = decode_entities(&grab("link"));
            if url.is_empty() {
                // Atom: ‏<link href="..."/> بلا نص داخلي.
                if let Some(rest) = item.split("href=\"").nth(1) {
                    url = decode_entities(rest.split('"').next().unwrap_or(""));
                }
            }
            if !title.trim().is_empty() && valid_web_url(&url) {
                let description = decode_entities(&strip_tags(&grab("description")));
                out.push(Article {
                    title: title.chars().take(512).collect(),
                    description: description.chars().take(4096).collect(),
                    url,
                    publisher_id: publisher_id.into(),
                    channels: Vec::new(),
                    published_at: 0,
                    popularity: 0,
                });
            }
        }
        out
    }

    pub fn export_opml(&self) -> String {
        let mut out = String::from(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<opml version=\"2.0\"><body>\n",
        );
        for url in &self.direct_feeds {
            out.push_str(&format!(
                "<outline type=\"rss\" xmlUrl=\"{}\"/>\n",
                url.replace('&', "&amp;")
                    .replace('<', "&lt;")
                    .replace('>', "&gt;")
                    .replace('"', "&quot;")
            ));
        }
        out.push_str("</body></opml>\n");
        out
    }

    pub fn import_opml(&mut self, opml: &str) -> usize {
        if opml.len() > 2 * 1024 * 1024 {
            return 0;
        }
        let mut added = 0;
        for part in opml.split("xmlUrl=\"").skip(1) {
            if let Some(raw) = part.split('"').next() {
                // فك كيانات OPML قبل التحقق (رابط بـ&amp;).
                let url = raw
                    .replace("&quot;", "\"")
                    .replace("&lt;", "<")
                    .replace("&gt;", ">")
                    .replace("&amp;", "&");
                if self.add_direct_feed(&url) {
                    added += 1;
                }
            }
        }
        added
    }

    /// لقطة اشتراكات للمزامنة عبر Sync عندنا. الحقول
    /// مهربّة (`\\`/`\t`/`\n` حرفية) فاسم قناة فيه تاب
    /// أو سطر لا يكسر بنية اللقطة ولا يحقن سجلًا آخر.
    pub fn subscriptions_snapshot(&self) -> String {
        fn esc(text: &str) -> String {
            text.replace('\\', "\\\\")
                .replace('\t', "\\t")
                .replace('\n', "\\n")
                .replace('\r', "\\r")
        }
        let mut lines: Vec<String> = self
            .channel_sub
            .iter()
            .map(|(c, on)| format!("channel\t{}\t{}", esc(c), if *on { 1 } else { 0 }))
            .collect();
        lines.extend(self.publisher_pref.iter().map(|(id, pref)| {
            let code = match pref {
                UserEnabled::ExplicitOn => "on",
                UserEnabled::ExplicitOff => "off",
                UserEnabled::Unmodified => "unmodified",
            };
            format!("publisher\t{}\t{code}", esc(id))
        }));
        lines.extend(
            self.direct_feeds
                .iter()
                .map(|u| format!("feed\t{}", esc(u))),
        );
        lines.join("\n")
    }

    /// استرجاع لقطة اشتراكات (مقابل [`Self::subscriptions_snapshot`]):
    /// سطر فاسد يُتخطى لا يفسد الباقي، وروابط الخلاصات
    /// تمرّ بتحقق الويب نفسه. يرجع عدد السجلات المقبولة.
    pub fn restore_subscriptions(&mut self, snapshot: &str) -> usize {
        fn unesc(text: &str) -> String {
            let mut out = String::with_capacity(text.len());
            let mut chars = text.chars();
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
        let mut accepted = 0;
        for line in snapshot.lines().take(MAX_DIRECT_FEEDS + MAX_PUBLISHERS) {
            let parts: Vec<&str> = line.split('\t').collect();
            match parts.as_slice() {
                ["channel", name, flag] => {
                    self.set_channel(&unesc(name), *flag == "1");
                    accepted += 1;
                }
                ["publisher", id, code] => {
                    let pref = match *code {
                        "on" => UserEnabled::ExplicitOn,
                        "off" => UserEnabled::ExplicitOff,
                        _ => UserEnabled::Unmodified,
                    };
                    self.set_publisher(&unesc(id), pref);
                    accepted += 1;
                }
                ["feed", url] if self.add_direct_feed(&unesc(url)) => {
                    accepted += 1;
                }
                _ => {}
            }
        }
        accepted
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> NewsService {
        let mut n = NewsService::new();
        n.opted_in = true;
        n.show_on_ntp = true;
        n.load_catalog(
            vec![
                Publisher {
                    id: "p1".into(),
                    name: "One".into(),
                    category: "tech".into(),
                    locales: vec!["en_US".into()],
                    channels: vec!["tech".into()],
                    rank: 1,
                },
                Publisher {
                    id: "p2".into(),
                    name: "Two".into(),
                    category: "sport".into(),
                    locales: vec!["en_US".into()],
                    channels: vec!["sport".into()],
                    rank: 2,
                },
            ],
            vec![
                Article {
                    title: "Tech story".into(),
                    description: String::new(),
                    url: "https://example.com/1".into(),
                    publisher_id: "p1".into(),
                    channels: vec!["tech".into()],
                    published_at: 86_400,
                    popularity: 5,
                },
                Article {
                    title: "Sport story".into(),
                    description: String::new(),
                    url: "https://example.com/2".into(),
                    publisher_id: "p2".into(),
                    channels: vec!["sport".into()],
                    published_at: 86_400,
                    popularity: 50,
                },
            ],
        );
        n
    }

    #[test]
    fn feed_personalization_and_optout() {
        let mut n = fixture();
        n.set_channel("tech", true);
        n.set_publisher("p2", UserEnabled::ExplicitOff);
        let (state, feed) = n.following_feed(10);
        assert_eq!(state, FeedState::Ready);
        assert_eq!(feed.len(), 1);
        assert_eq!(feed[0].title, "Tech story");
        n.opted_in = false;
        assert_eq!(n.following_feed(10).0, FeedState::NoFeeds);
    }

    #[test]
    fn rss_opml_direct_feeds() {
        let xml = "<rss><channel><item><title>A</title><link>https://e.com/a</link>\
                   <description>d</description></item></channel></rss>";
        let arts = NewsService::parse_rss(xml, "direct");
        assert_eq!(arts.len(), 1);
        let mut n = NewsService::new();
        assert!(n.add_direct_feed("https://e.com/feed"));
        assert!(!n.add_direct_feed("https://e.com/feed"));
        let opml = n.export_opml();
        let mut m = NewsService::new();
        assert_eq!(m.import_opml(&opml), 1);
    }
    #[test]
    fn channel_feed_respects_optout_and_catalog_filters_bad_urls() {
        let mut n = fixture();
        // بلا opt-in لا قناة، وناشر مطفأ لا يظهر بقناته.
        n.opted_in = false;
        assert!(n.channel_feed("tech", 10).is_empty());
        n.opted_in = true;
        n.set_publisher("p1", UserEnabled::ExplicitOff);
        assert!(n.channel_feed("tech", 10).is_empty());
        // كتالوج فيه رابط سكربت ومقال لناشر مجهول ومكرر.
        let (pubs, arts) = n.load_catalog(
            vec![Publisher {
                id: "p1".into(),
                name: "One".into(),
                category: "tech".into(),
                locales: vec![],
                channels: vec!["tech".into()],
                rank: 1,
            }],
            vec![
                Article {
                    title: "evil".into(),
                    description: String::new(),
                    url: "javascript:alert(1)".into(),
                    publisher_id: "p1".into(),
                    channels: vec!["tech".into()],
                    published_at: 0,
                    popularity: 0,
                },
                Article {
                    title: "ghost".into(),
                    description: String::new(),
                    url: "https://example.com/g".into(),
                    publisher_id: "nope".into(),
                    channels: vec![],
                    published_at: 0,
                    popularity: 0,
                },
                Article {
                    title: "ok".into(),
                    description: String::new(),
                    url: "https://example.com/ok".into(),
                    publisher_id: "p1".into(),
                    channels: vec!["tech".into()],
                    published_at: 0,
                    popularity: 0,
                },
            ],
        );
        assert_eq!((pubs, arts), (1, 1));
    }

    #[test]
    fn rss_entities_atom_and_snapshot_roundtrip() {
        let xml = "<feed><entry><title>Fish &amp; Chips</title>                   <link href=\"https://e.com/a?x=1&amp;y=2\"/></entry>                   <item><title>Bad</title><link>javascript:alert(1)</link></item></feed>";
        let arts = NewsService::parse_rss(xml, "direct");
        assert_eq!(arts.len(), 1);
        assert_eq!(arts[0].title, "Fish & Chips");
        assert_eq!(arts[0].url, "https://e.com/a?x=1&y=2");

        let mut n = NewsService::new();
        n.set_channel("tech\\news", true);
        n.set_publisher("p1", UserEnabled::ExplicitOff);
        assert!(n.add_direct_feed("https://e.com/feed?a=1&b=2"));
        assert!(!n.add_direct_feed("file:///etc/passwd"));
        let snap = n.subscriptions_snapshot();
        let mut m = NewsService::new();
        assert_eq!(m.restore_subscriptions(&snap), 3);
        assert_eq!(m.direct_feeds(), ["https://e.com/feed?a=1&b=2"]);
        // OPML برابط فيه & يعود كما هو.
        let mut o = NewsService::new();
        assert_eq!(o.import_opml(&n.export_opml()), 1);
        assert_eq!(o.direct_feeds(), n.direct_feeds());
    }

    #[test]
    fn team11_registration_defaults_match_reference() {
        // pref_names.cc: opted-in false، فتح المقالات في
        // تبويب جديد true، وإظهار NTP من اللغة/البلد.
        let n = NewsService::new();
        assert!(!n.opted_in && n.open_in_new_tab && !n.show_on_ntp);
        assert!(n.show_toolbar_button);
        assert!(NewsService::new_for_locale("en", "US").show_on_ntp);
        assert!(NewsService::new_for_locale("ja", "JP").show_on_ntp);
        assert!(!NewsService::new_for_locale("ar", "EG").show_on_ntp);
    }
    #[test]
    fn team13_is_enabled_policy_and_show_today_gate() {
        let mut n = fixture();
        assert!(n.is_enabled());
        assert!(!n.opt_in_trial && !n.disabled_by_policy);
        // انضمام بلا إظهار اليوم لا خلاصة كما الأصل.
        n.show_on_ntp = false;
        assert!(!n.is_enabled());
        assert_eq!(n.following_feed(10).0, FeedState::NoFeeds);
        assert!(n.channel_feed("tech", 10).is_empty());
        n.show_on_ntp = true;
        // قيمة تعطيل غير مُدارة لا تطفئ؛ المُدارة تطفئ.
        n.disabled_by_policy = true;
        assert!(n.is_enabled());
        n.disabled_by_policy_managed = true;
        assert!(!n.is_enabled());
        assert_eq!(n.following_feed(10).0, FeedState::NoFeeds);
        n.disabled_by_policy = false;
        assert!(n.is_enabled());
    }
}
