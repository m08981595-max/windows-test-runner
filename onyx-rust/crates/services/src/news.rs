//! News — مقابلنا الخاص: كتالوج ناشرين/قنوات وخلاصة
//! مجمعة من خدمتنا عند تهيئتها، وبناء الخلاصة وترتيبها
//! وإشارات التخصيص محليًا كما الأصل، وخلاصات مباشرة
//! RSS من مصدرها وOPML بلا خادمنا. العروض (deals) بلا
//! مصدر خاص تبقى غائبة صراحة لا محتوى مخترعًا. قرار
//! اللغات/الافتراضي من كريت news الحالي.

use std::collections::BTreeMap;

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
        Self {
            opted_in: false,
            show_on_ntp: true,
            open_in_new_tab: false,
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

    /// تحميل كتالوج خدمتنا (أو كتالوج محلي للاختبار).
    pub fn load_catalog(&mut self, publishers: Vec<Publisher>, articles: Vec<Article>) {
        self.publishers = publishers;
        self.articles = articles;
    }

    pub fn set_publisher(&mut self, id: &str, pref: UserEnabled) {
        self.publisher_pref.insert(id.into(), pref);
    }
    pub fn set_channel(&mut self, channel: &str, subscribed: bool) {
        self.channel_sub.insert(channel.into(), subscribed);
    }
    pub fn record_visit(&mut self, publisher_id: &str) {
        *self.visit_signal.entry(publisher_id.into()).or_default() += 1;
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
        if !self.opted_in {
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
                    sub + visits + a.popularity as i64 + a.published_at / 86_400,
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
        self.articles
            .iter()
            .filter(|a| a.channels.iter().any(|c| c == channel))
            .take(limit)
            .cloned()
            .collect()
    }

    /// خلاصة مباشرة من المستخدم: رفض تكرار، وإزالة.
    pub fn add_direct_feed(&mut self, url: &str) -> bool {
        if self.direct_feeds.iter().any(|u| u == url) {
            return false;
        }
        self.direct_feeds.push(url.into());
        true
    }
    pub fn remove_direct_feed(&mut self, url: &str) -> bool {
        let before = self.direct_feeds.len();
        self.direct_feeds.retain(|u| u != url);
        self.direct_feeds.len() != before
    }

    /// تحليل RSS/Atom بسيط محليًا (عناوين وروابط فقط).
    pub fn parse_rss(xml: &str, publisher_id: &str) -> Vec<Article> {
        let mut out = Vec::new();
        for item in xml.split("<item>").skip(1) {
            let grab = |tag: &str| -> String {
                item.split(&format!("<{tag}>"))
                    .nth(1)
                    .and_then(|r| r.split(&format!("</{tag}>")).next())
                    .unwrap_or("")
                    .trim()
                    .trim_start_matches("<![CDATA[")
                    .trim_end_matches("]]>")
                    .to_string()
            };
            let (title, url) = (grab("title"), grab("link"));
            if !title.is_empty() && !url.is_empty() {
                out.push(Article {
                    title,
                    description: grab("description"),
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
                url.replace('"', "&quot;")
            ));
        }
        out.push_str("</body></opml>\n");
        out
    }

    pub fn import_opml(&mut self, opml: &str) -> usize {
        let mut added = 0;
        for part in opml.split("xmlUrl=\"").skip(1) {
            if let Some(url) = part.split('"').next() {
                if self.add_direct_feed(url) {
                    added += 1;
                }
            }
        }
        added
    }

    /// لقطة اشتراكات للمزامنة عبر Sync عندنا.
    pub fn subscriptions_snapshot(&self) -> String {
        let mut lines: Vec<String> = self
            .channel_sub
            .iter()
            .map(|(c, on)| format!("channel\t{c}\t{}", if *on { 1 } else { 0 }))
            .collect();
        lines.extend(self.direct_feeds.iter().map(|u| format!("feed\t{u}")));
        lines.join("\n")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> NewsService {
        let mut n = NewsService::new();
        n.opted_in = true;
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
}
