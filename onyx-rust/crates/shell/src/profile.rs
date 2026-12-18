//! مرحلة 2 — بروفايل وإعدادات وصفحة بداية (منطق نقي مختبر).
//!
//! الدراسة (بند 23، `docs/CORE-STUDY-AR.md` §2 و§4): NTP في
//! Brave جيلان؛ الجديد refresh بمكونات background/search/
//! top_sites/widgets/settings وودجت إحصاء يعرض adsBlocked
//! وbandwidthSavedBytes ووقتًا محفوظًا = adsBlocked*50ms
//! (`stats_widget.tsx`). الإعدادات: مفاتيح مربوطة بـprefs
//! تُكتب فورًا بلا زر حفظ، ومسارات Brave في `brave_routes.ts`.
//! إعادة بنائنا بأقل: سجل prefs واحد معلن هنا (اسم/افتراضي)،
//! تسلسل نصي بسيط قابل للترحيل، وخلفيات متدرجة بهويتنا
//! تدور بمنطق `crates/ui` المنسوخ (`ViewCounterModel`)
//! لا صور Brave ولا محتوى مموّل (اختلاف مقصود مصرّح).
//!
//! فريق C6-SHIELDS (2026-12-18): افتراضيات Shields العامة
//! هنا هي `SiteShields` نفسها من `shields_engine` (بصمة
//! Standard وتجميل ثلاثي الحالات كما Brave) لا حقول موازية،
//! وترحيلا `crates/settings` المترجمان (شريط العلامات وMRU)
//! وقائمة سماح الوضع الخاص يُستعملان عند فتح البروفايل،
//! وافتراضي إظهار خلفية NTP من تسجيل `crates/ui` المترجم.

use onyx_rust_settings::{
    bookmark_bar_state, get_brave_persistent_pref_names, migrate_bookmark_state,
    migrate_mru_cycling, set_bookmark_state_for_testing, BookmarkBarState,
    BookmarkBarVisibilityState, DeprecatedBookmarkPref, ALWAYS_SHOW_BOOKMARK_BAR_ON_NTP,
    CTRL_TAB_MRU, MRU_CYCLING_ENABLED,
};
use onyx_rust_ui::ntp_common::{prefs as ntp_prefs, register_profile_prefs, PrefDefault};
use onyx_rust_ui::view_counter_model::ViewCounterModel;

use crate::shields_engine::SiteShields;

/// لغة الواجهة؛ العربية RTL كما طلبت المرحلة.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Language {
    Arabic,
    English,
}
impl Language {
    pub fn code(self) -> &'static str {
        match self {
            Language::Arabic => "ar",
            Language::English => "en",
        }
    }
    pub fn from_code(s: &str) -> Self {
        if s == "ar" {
            Language::Arabic
        } else {
            Language::English
        }
    }
    pub fn is_rtl(self) -> bool {
        self == Language::Arabic
    }
    pub fn dir(self) -> &'static str {
        if self.is_rtl() {
            "rtl"
        } else {
            "ltr"
        }
    }
}

/// محركات بحث النواة. الافتراضي بحث ONYX نفسه
/// (SPEC بند 25: خدماتنا المقابلة، لا نقاط Brave ولا
/// وجهاتها)؛ خدمة البحث الشبكية عندنا غير منشورة بعد
/// فالافتراضي صفحة داخلية بنتائج محلية وبوابة صريحة،
/// والمحركات الخارجية اختيار صريح من المستخدم فقط.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SearchEngine {
    Onyx,
    DuckDuckGo,
    Google,
    Bing,
}
impl SearchEngine {
    pub fn id(self) -> &'static str {
        match self {
            SearchEngine::Onyx => "onyx",
            SearchEngine::DuckDuckGo => "duckduckgo",
            SearchEngine::Google => "google",
            SearchEngine::Bing => "bing",
        }
    }
    pub fn from_id(s: &str) -> Self {
        match s {
            "duckduckgo" => SearchEngine::DuckDuckGo,
            "google" => SearchEngine::Google,
            "bing" => SearchEngine::Bing,
            // "brave" المحفوظة قديمًا تُرحَّل لبحث ONYX:
            // لا وجهة Brave تبقى قابلة للاختيار (بند 25).
            _ => SearchEngine::Onyx,
        }
    }
    pub fn search_url(self, query_encoded: &str) -> String {
        match self {
            SearchEngine::Onyx => {
                format!("onyx://search?q={query_encoded}")
            }
            SearchEngine::DuckDuckGo => {
                format!("https://duckduckgo.com/?q={query_encoded}")
            }
            SearchEngine::Google => {
                format!("https://www.google.com/search?q={query_encoded}")
            }
            SearchEngine::Bing => {
                format!("https://www.bing.com/search?q={query_encoded}")
            }
        }
    }
    pub const ALL: [SearchEngine; 4] = [
        SearchEngine::Onyx,
        SearchEngine::DuckDuckGo,
        SearchEngine::Google,
        SearchEngine::Bing,
    ];
}

/// اختصار موقع في NTP (top_sites عند Brave؛ عندنا قائمة
/// مستخدم قابلة للإضافة/الحذف/الترتيب محفوظة في البروفايل).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shortcut {
    pub title: String,
    pub url: String,
}

/// إحصاء Shields المعروض في NTP؛ أسماء prefs الأصل في
/// `brave_shields/core/common/pref_names.h`:
/// `brave.stats.ads_blocked` إلخ.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ShieldsStats {
    pub ads_blocked: u64,
    pub trackers_blocked: u64,
    pub https_upgrades: u64,
    pub bandwidth_saved_bytes: u64,
}
impl ShieldsStats {
    /// كما `getTimeSaved` في `stats_widget.tsx`: ‏50ms لكل محجوب.
    pub fn time_saved_ms(&self) -> u64 {
        self.ads_blocked * 50
    }
}

/// خلفيات NTP بهوية ONYX (تدرجات سوداء/بيضاء؛ لا أصول Brave).
pub const BACKGROUNDS: [(&str, &str); 4] = [
    (
        "onyx",
        "linear-gradient(160deg,#000 0%,#1a1a1a 55%,#333 100%)",
    ),
    (
        "graphite",
        "linear-gradient(200deg,#111 0%,#2b2b2b 60%,#000 100%)",
    ),
    (
        "mono",
        "radial-gradient(circle at 30% 20%,#3a3a3a,#000 70%)",
    ),
    ("paper", "linear-gradient(160deg,#f5f5f5 0%,#d9d9d9 100%)"),
];

/// بروفايل النواة المحفوظ. الإصدار للترحيل؛ الحقول هي سجل
/// prefs الواحد المعلن (دراسة §4.5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Profile {
    pub version: u32,
    pub language: Language,
    pub search_engine: SearchEngine,
    /// حالة رؤية شريط العلامات كما upstream بعد ترحيل
    /// `crates/settings` (افتراضيها OnlyShowOnNtp).
    pub bookmark_bar_visibility: BookmarkBarVisibilityState,
    /// `browser.ctrl_tab_mru` بعد ترحيل MRU المترجم.
    pub ctrl_tab_mru: bool,
    pub show_shields_stats: bool,
    pub show_clock: bool,
    /// `brave.new_tab_page.show_background_image` من تسجيل
    /// `crates/ui` المترجم (افتراضيه true).
    pub show_background_image: bool,
    pub background_index: usize,
    pub ntp_views: u64,
    pub shortcuts: Vec<Shortcut>,
    pub stats: ShieldsStats,
    /// افتراضيات Shields العامة — نفس نموذج `shields_engine`
    /// المحسوم بدوال `crates/shields` المترجمة، لا حقول موازية.
    pub shields_defaults: SiteShields,
    pub gpc_enabled: bool,
    /// ما يُفتح عند البدء: "ntp" أو "restore".
    pub startup: String,
    pub download_dir: String,
    /// أسطر مفاتيح مجهولة/مستقبلية تُحفظ كما هي (S23-03).
    pub unknown_lines: Vec<String>,
}

impl Default for Profile {
    fn default() -> Self {
        Profile {
            version: 1,
            language: Language::Arabic,
            search_engine: SearchEngine::Onyx,
            bookmark_bar_visibility: BookmarkBarVisibilityState::OnlyShowOnNtp,
            ctrl_tab_mru: false,
            show_shields_stats: true,
            show_clock: true,
            show_background_image: register_profile_prefs()
                .iter()
                .find(|r| r.name == ntp_prefs::NEW_TAB_PAGE_SHOW_BACKGROUND_IMAGE)
                .map(|r| r.default == PrefDefault::Boolean(true))
                .unwrap_or(true),
            background_index: 0,
            ntp_views: 0,
            shortcuts: vec![
                Shortcut {
                    title: "YouTube".into(),
                    url: "https://www.youtube.com".into(),
                },
                Shortcut {
                    title: "GitHub".into(),
                    url: "https://github.com".into(),
                },
                Shortcut {
                    title: "Wikipedia".into(),
                    url: "https://www.wikipedia.org".into(),
                },
                Shortcut {
                    title: "X".into(),
                    url: "https://x.com".into(),
                },
            ],
            stats: ShieldsStats::default(),
            shields_defaults: SiteShields::default(),
            gpc_enabled: true,
            startup: "ntp".into(),
            download_dir: String::new(),
            unknown_lines: Vec::new(),
        }
    }
}

fn esc(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace('\n', "\\n")
        .replace('\t', "\\t")
        .replace('=', "\\=")
}
fn unesc(s: &str) -> String {
    let mut out = String::new();
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                Some(other) => out.push(other),
                None => out.push('\\'),
            }
        } else {
            out.push(c);
        }
    }
    out
}

fn parse_bool(v: &str) -> Option<bool> {
    match v {
        "true" => Some(true),
        "false" => Some(false),
        _ => None, // قيمة فاسدة: الافتراضي يبقى (S23-03)
    }
}

impl Profile {
    /// تسلسل `key=value` سطرًا لكل pref؛ اختصار لكل سطر
    /// `shortcut=title<TAB>url`. صيغة مقصودة البساطة والفحص.
    pub fn serialize(&self) -> String {
        let mut s = String::new();
        s += &format!("version={}\n", self.version);
        s += &format!("language={}\n", self.language.code());
        s += &format!("search_engine={}\n", self.search_engine.id());
        // مفتاح قديم لقارئ المضيف الحالي؛ الحقيقة في الحالة بعده.
        s += &format!(
            "bookmarks_bar={}\n",
            self.bookmark_bar_visibility == BookmarkBarVisibilityState::OnlyShowOnNtp
        );
        s += &format!(
            "bookmark_bar_visibility={}\n",
            match self.bookmark_bar_visibility {
                BookmarkBarVisibilityState::AlwaysShow => "always_show",
                BookmarkBarVisibilityState::OnlyShowOnNtp => "only_ntp",
                BookmarkBarVisibilityState::AlwaysHide => "always_hide",
            }
        );
        s += &format!("ctrl_tab_mru={}\n", self.ctrl_tab_mru);
        s += &format!("show_shields_stats={}\n", self.show_shields_stats);
        s += &format!("show_clock={}\n", self.show_clock);
        s += &format!("show_background_image={}\n", self.show_background_image);
        s += &format!("background_index={}\n", self.background_index);
        s += &format!("ntp_views={}\n", self.ntp_views);
        s += &format!("ads_blocked={}\n", self.stats.ads_blocked);
        s += &format!("trackers_blocked={}\n", self.stats.trackers_blocked);
        s += &format!("https_upgrades={}\n", self.stats.https_upgrades);
        s += &format!(
            "bandwidth_saved_bytes={}\n",
            self.stats.bandwidth_saved_bytes
        );
        // مفتاح قديم لقارئ المضيف؛ الحقيقة في shields_defaults.
        s += &format!(
            "shields_enabled_default={}\n",
            self.shields_defaults.enabled
        );
        s += &format!(
            "shields_defaults={}\n",
            self.shields_defaults.to_serialized_fields()
        );
        s += &format!("gpc_enabled={}\n", self.gpc_enabled);
        s += &format!("startup={}\n", esc(&self.startup));
        s += &format!("download_dir={}\n", esc(&self.download_dir));
        for sc in &self.shortcuts {
            s += &format!("shortcut={}\t{}\n", esc(&sc.title), esc(&sc.url));
        }
        for line in &self.unknown_lines {
            s += line;
            s += "\n";
        }
        s
    }

    /// تحليل متسامح: مفاتيح مجهولة تُتجاهل (ترحيل أمامي)،
    /// وقيم فاسدة تعود للافتراضي، وإصدار أقدم يُرحَّل لـ1.
    pub fn parse(text: &str) -> Profile {
        let mut p = Profile::default();
        let mut shortcuts: Vec<Shortcut> = Vec::new();
        let mut saw_shortcut = false;
        // مدخلات ترحيل crates/settings المترجمة: prefs مهجورة
        // صريحة القيمة تُرحَّل وتُمسح، لا تُحفظ unknown.
        let mut legacy_bookmarks_bar: Option<bool> = None;
        let mut deprecated_always_ntp: Option<bool> = None;
        let mut deprecated_mru: Option<bool> = None;
        let mut saw_visibility = false;
        for line in text.lines() {
            let Some((k, v)) = line.split_once('=') else {
                continue;
            };
            match k {
                "version" => p.version = v.parse().unwrap_or(1),
                "language" => {
                    if v == "ar" || v == "en" {
                        p.language = Language::from_code(v);
                    }
                }
                "search_engine" => p.search_engine = SearchEngine::from_id(v),
                "bookmarks_bar" => legacy_bookmarks_bar = parse_bool(v),
                "bookmark_bar_visibility" => {
                    saw_visibility = true;
                    p.bookmark_bar_visibility = match v {
                        "always_show" => BookmarkBarVisibilityState::AlwaysShow,
                        "always_hide" => BookmarkBarVisibilityState::AlwaysHide,
                        _ => BookmarkBarVisibilityState::OnlyShowOnNtp,
                    };
                }
                "ctrl_tab_mru" => {
                    if let Some(b) = parse_bool(v) {
                        p.ctrl_tab_mru = b;
                    }
                }
                k if k == CTRL_TAB_MRU => {
                    if let Some(b) = parse_bool(v) {
                        p.ctrl_tab_mru = b;
                    }
                }
                k if k == MRU_CYCLING_ENABLED => deprecated_mru = parse_bool(v),
                k if k == ALWAYS_SHOW_BOOKMARK_BAR_ON_NTP => deprecated_always_ntp = parse_bool(v),
                "show_background_image" => {
                    if let Some(b) = parse_bool(v) {
                        p.show_background_image = b;
                    }
                }
                k if k == ntp_prefs::NEW_TAB_PAGE_SHOW_BACKGROUND_IMAGE => {
                    if let Some(b) = parse_bool(v) {
                        p.show_background_image = b;
                    }
                }
                "show_shields_stats" => {
                    if let Some(b) = parse_bool(v) {
                        p.show_shields_stats = b;
                    }
                }
                "show_clock" => {
                    if let Some(b) = parse_bool(v) {
                        p.show_clock = b;
                    }
                }
                "background_index" => {
                    p.background_index = v.parse::<usize>().unwrap_or(0) % BACKGROUNDS.len()
                }
                "ntp_views" => p.ntp_views = v.parse().unwrap_or(0),
                "ads_blocked" => p.stats.ads_blocked = v.parse().unwrap_or(0),
                "trackers_blocked" => p.stats.trackers_blocked = v.parse().unwrap_or(0),
                "https_upgrades" => p.stats.https_upgrades = v.parse().unwrap_or(0),
                "bandwidth_saved_bytes" => p.stats.bandwidth_saved_bytes = v.parse().unwrap_or(0),
                "shields_enabled_default" => {
                    if let Some(b) = parse_bool(v) {
                        p.shields_defaults.enabled = b;
                    }
                }
                "shields_defaults" => {
                    let f: Vec<&str> = v.split(';').collect();
                    if let Some(defaults) = SiteShields::from_serialized_fields(&f) {
                        p.shields_defaults = defaults;
                    }
                }
                "gpc_enabled" => {
                    if let Some(b) = parse_bool(v) {
                        p.gpc_enabled = b;
                    }
                }
                "startup" => p.startup = unesc(v),
                "download_dir" => p.download_dir = unesc(v),
                "shortcut" => {
                    saw_shortcut = true;
                    if let Some((t, u)) = v.split_once('\t') {
                        shortcuts.push(Shortcut {
                            title: unesc(t),
                            url: unesc(u),
                        });
                    }
                }
                _ => p.unknown_lines.push(line.to_string()),
            }
        }
        if saw_shortcut {
            p.shortcuts = shortcuts;
        }
        // ترحيل شريط العلامات المترجم: pref مهجور صريح يغلب،
        // ومفتاحنا القديم bookmarks_bar يعامَل كقيمته الصريحة
        // إن لم توجد حالة رؤية جديدة (صيغتنا القديمة لم تخزّن
        // kShowBookmarkBar أصلًا فمدخله false). لا نمرر Absent
        // أبدًا — فرعها CHECK في الأصل.
        let deprecated = deprecated_always_ntp.or(if saw_visibility {
            None
        } else {
            legacy_bookmarks_bar
        });
        if let Some(value) = deprecated {
            let plan = migrate_bookmark_state(false, DeprecatedBookmarkPref::Explicit(value));
            if let Some(visibility) = plan.set_visibility_state {
                p.bookmark_bar_visibility = visibility;
            }
        }
        // ترحيل MRU المترجم: قيمة مهجورة صريحة تُنسخ فوق
        // ctrl_tab_mru ثم تُمسح (لا تبقى في unknown_lines).
        if let Some(value) = deprecated_mru {
            let plan = migrate_mru_cycling(Some(value));
            if let Some(ctrl_tab_mru) = plan.set_ctrl_tab_mru {
                p.ctrl_tab_mru = ctrl_tab_mru;
            }
        }
        if p.version < 1 {
            p.version = 1; // ترحيل v0: الحقول الجديدة بافتراضياتها
        }
        p
    }

    pub fn add_shortcut(&mut self, title: &str, url: &str) -> bool {
        if title.trim().is_empty() || url.trim().is_empty() {
            return false;
        }
        if self.shortcuts.iter().any(|s| s.url == url) {
            return false;
        }
        self.shortcuts.push(Shortcut {
            title: title.into(),
            url: url.into(),
        });
        true
    }
    pub fn remove_shortcut(&mut self, url: &str) -> bool {
        let before = self.shortcuts.len();
        self.shortcuts.retain(|s| s.url != url);
        self.shortcuts.len() != before
    }
    pub fn move_shortcut(&mut self, from: usize, to: usize) -> bool {
        if from >= self.shortcuts.len() || to >= self.shortcuts.len() {
            return false;
        }
        let item = self.shortcuts.remove(from);
        self.shortcuts.insert(to, item);
        true
    }

    /// مشاهدة NTP: نموذج `crates/ui` المترجم يقرر التدوير
    /// بنداء واحد (كان يُعاد إنشاؤه وإعادة تشغيل المشاهدات
    /// %64 — التفاف أزاله C6). لا محتوى مموّل عندنا فلا
    /// حملات NTT، وإظهار الخلفية من pref المترجم أعلاه.
    /// بقاء النموذج حيًا بين المشاهدات مسؤولية مالك النافذة
    /// خارج هذا الملف؛ الحالة المحفوظة هنا index/views.
    pub fn register_ntp_view(&mut self) -> usize {
        self.ntp_views += 1;
        if !self.show_background_image {
            return self.background_index % BACKGROUNDS.len();
        }
        let mut model = ViewCounterModel::new(true);
        model.set_total_image_count(BACKGROUNDS.len() as i32);
        model.set_show_wallpaper(self.show_background_image);
        model.set_show_new_tab_takeover_wallpaper(false);
        model.register_page_view();
        let idx = model.current_wallpaper_image_index();
        if idx >= 0 {
            self.background_index = (idx as usize) % BACKGROUNDS.len();
        }
        self.background_index
    }
    pub fn background_css(&self) -> &'static str {
        BACKGROUNDS[self.background_index % BACKGROUNDS.len()].1
    }

    /// حالة شريط العلامات المهجورة بدالتي `crates/settings`
    /// المترجمتين: كتابات الحالة ثم `GetBookmarkBarState`.
    pub fn bookmark_bar_state(&self) -> BookmarkBarState {
        let state = match self.bookmark_bar_visibility {
            BookmarkBarVisibilityState::AlwaysShow => BookmarkBarState::Always,
            BookmarkBarVisibilityState::OnlyShowOnNtp => BookmarkBarState::Ntp,
            BookmarkBarVisibilityState::AlwaysHide => BookmarkBarState::Never,
        };
        let writes = set_bookmark_state_for_testing(state);
        bookmark_bar_state(
            writes.show_bookmark_bar,
            writes.always_show_bookmark_bar_on_ntp,
        )
    }
    pub fn bookmark_bar_visible(&self, is_new_tab_page: bool) -> bool {
        match self.bookmark_bar_visibility {
            BookmarkBarVisibilityState::AlwaysShow => true,
            BookmarkBarVisibilityState::OnlyShowOnNtp => is_new_tab_page,
            BookmarkBarVisibilityState::AlwaysHide => false,
        }
    }

    /// أسماء prefs الثابتة على ملف الوضع الخاص من قائمة
    /// `crates/settings` المترجمة لبناءنا الحالي.
    pub fn incognito_persistent_pref_names() -> &'static [&'static str] {
        get_brave_persistent_pref_names()
    }
    pub fn is_persistent_in_incognito(pref_name: &str) -> bool {
        Self::incognito_persistent_pref_names().contains(&pref_name)
    }
}

/// قسم إعدادات كما مسارات Brave (مظهر/بحث/Shields/خصوصية/
/// بدء/تنزيلات/لغات) بعناوين عربية وإنجليزية للبحث فيها.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SettingsSection {
    pub id: &'static str,
    pub title_ar: &'static str,
    pub title_en: &'static str,
    pub keywords: &'static str,
}
pub const SETTINGS_SECTIONS: [SettingsSection; 7] = [
    SettingsSection {
        id: "appearance",
        title_ar: "المظهر",
        title_en: "Appearance",
        keywords: "theme dark background bookmarks bar مظهر خلفية شريط إشارات",
    },
    SettingsSection {
        id: "search",
        title_ar: "محرك البحث",
        title_en: "Search engine",
        keywords: "search engine brave google بحث محرك",
    },
    SettingsSection {
        id: "shields",
        title_ar: "الحماية Shields",
        title_en: "Shields",
        keywords: "ads trackers cookies fingerprint https حماية إعلانات كوكيز",
    },
    SettingsSection {
        id: "privacy",
        title_ar: "الخصوصية",
        title_en: "Privacy",
        keywords: "gpc global privacy control cookies history خصوصية تتبع",
    },
    SettingsSection {
        id: "startup",
        title_ar: "عند بدء التشغيل",
        title_en: "On startup",
        keywords: "startup restore session بدء جلسة استعادة",
    },
    SettingsSection {
        id: "downloads",
        title_ar: "التنزيلات",
        title_en: "Downloads",
        keywords: "downloads folder تنزيلات مجلد",
    },
    SettingsSection {
        id: "languages",
        title_ar: "اللغات",
        title_en: "Languages",
        keywords: "language arabic rtl لغة عربي اتجاه",
    },
];

/// بحث في الإعدادات (بوابة مرحلة 2: ≤200ms محليًا؛ هنا خطي
/// على 7 أقسام فهو أسرع من أن يُقاس بمعنى).
pub fn search_settings(query: &str) -> Vec<&'static SettingsSection> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return SETTINGS_SECTIONS.iter().collect();
    }
    SETTINGS_SECTIONS
        .iter()
        .filter(|s| {
            s.title_ar.contains(&q)
                || s.title_en.to_lowercase().contains(&q)
                || s.keywords.to_lowercase().contains(&q)
                || s.id.contains(&q)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profile_roundtrip_preserves_everything() {
        let mut p = Profile {
            language: Language::English,
            search_engine: SearchEngine::DuckDuckGo,
            stats: ShieldsStats {
                ads_blocked: 1234,
                ..Default::default()
            },
            ..Default::default()
        };
        p.add_shortcut("موقع=تجريبي", "https://example.com/?a=b");
        let q = Profile::parse(&p.serialize());
        assert_eq!(p, q);
    }

    #[test]
    fn parse_tolerates_unknown_and_broken_and_migrates_v0() {
        let p = Profile::parse("version=0\nunknown_key=x\nads_blocked=zz\nlanguage=ar\n");
        assert_eq!(p.version, 1);
        assert_eq!(p.stats.ads_blocked, 0);
        assert_eq!(p.language, Language::Arabic);
        assert!(p.language.is_rtl());
        assert_eq!(p.language.dir(), "rtl");
    }

    #[test]
    fn shortcuts_add_remove_move_no_duplicates() {
        let mut p = Profile::default();
        assert!(p.add_shortcut("A", "https://a.example"));
        assert!(!p.add_shortcut("A2", "https://a.example"));
        assert!(!p.add_shortcut("", "https://b.example"));
        let n = p.shortcuts.len();
        assert!(p.move_shortcut(n - 1, 0));
        assert_eq!(p.shortcuts[0].url, "https://a.example");
        assert!(p.remove_shortcut("https://a.example"));
        assert!(!p.remove_shortcut("https://a.example"));
    }

    #[test]
    fn stats_time_saved_matches_brave_formula() {
        let s = ShieldsStats {
            ads_blocked: 100,
            ..Default::default()
        };
        assert_eq!(s.time_saved_ms(), 5000);
    }

    #[test]
    fn ntp_view_rotates_background_within_range() {
        let mut p = Profile::default();
        for _ in 0..20 {
            let i = p.register_ntp_view();
            assert!(i < BACKGROUNDS.len());
        }
        assert_eq!(p.ntp_views, 20);
        assert!(!p.background_css().is_empty());
    }

    #[test]
    fn settings_search_arabic_and_english() {
        assert_eq!(search_settings("").len(), 7);
        assert_eq!(search_settings("كوكيز")[0].id, "shields");
        assert_eq!(search_settings("downloads")[0].id, "downloads");
        assert!(search_settings("zzzz").is_empty());
    }

    #[test]
    fn search_engine_urls() {
        // بند 25: الافتراضي بحث ONYX الداخلي، ولا محرك
        // يبني وجهة Brave، والقيمة القديمة تُرحَّل.
        assert_eq!(Profile::default().search_engine, SearchEngine::Onyx);
        assert_eq!(SearchEngine::Onyx.search_url("x"), "onyx://search?q=x");
        for e in SearchEngine::ALL {
            assert!(!e.search_url("x").contains("brave.com"), "{e:?}");
        }
        assert_eq!(SearchEngine::from_id("brave"), SearchEngine::Onyx);
        assert_eq!(SearchEngine::from_id("nope"), SearchEngine::Onyx);
    }

    #[test]
    fn c6_shields_defaults_are_brave_standard() {
        let p = Profile::default();
        assert_eq!(p.shields_defaults, SiteShields::default());
        assert_eq!(
            p.shields_defaults.fingerprint,
            onyx_rust_shields::ControlType::Default
        );
        assert_eq!(
            p.shields_defaults.cosmetic,
            onyx_rust_shields::ControlType::BlockThirdParty
        );
        assert!(p.show_background_image);
        let q = Profile::parse(&p.serialize());
        assert_eq!(p, q);
    }

    #[test]
    fn c6_settings_migrations_run_on_parse() {
        // prefs مهجورة صريحة تُرحَّل بدوال crates/settings
        // المترجمة وتُمسح لا تُحفظ unknown.
        let p = Profile::parse(
            "brave.always_show_bookmark_bar_on_ntp=false\n\
             brave.mru_cycling_enabled=true\nbrowser.ctrl_tab_mru=false\n",
        );
        assert_eq!(
            p.bookmark_bar_visibility,
            BookmarkBarVisibilityState::AlwaysHide
        );
        assert!(p.ctrl_tab_mru);
        assert!(p.unknown_lines.is_empty(), "{:?}", p.unknown_lines);
        assert!(!p.bookmark_bar_visible(true));
        assert_eq!(p.bookmark_bar_state(), BookmarkBarState::Never);
        // مفتاحنا القديم وحده يرحَّل، والحالة الجديدة تغلبه.
        let p = Profile::parse("bookmarks_bar=false\n");
        assert_eq!(
            p.bookmark_bar_visibility,
            BookmarkBarVisibilityState::AlwaysHide
        );
        let p = Profile::parse("bookmarks_bar=false\nbookmark_bar_visibility=always_show\n");
        assert_eq!(
            p.bookmark_bar_visibility,
            BookmarkBarVisibilityState::AlwaysShow
        );
        assert!(p.bookmark_bar_visible(false));
        assert_eq!(p.bookmark_bar_state(), BookmarkBarState::Always);
        // بلا أي مفتاح: افتراضي upstream OnlyShowOnNtp.
        let p = Profile::default();
        assert!(p.bookmark_bar_visible(true));
        assert!(!p.bookmark_bar_visible(false));
        assert_eq!(p.bookmark_bar_state(), BookmarkBarState::Ntp);
    }

    #[test]
    fn c6_incognito_allowlist_from_settings_crate() {
        let names = Profile::incognito_persistent_pref_names();
        assert!(!names.is_empty());
        // أول القائمة دائمًا بلا شرط بناء في المترجمة.
        assert!(Profile::is_persistent_in_incognito(
            "brave.autofill_private_windows"
        ));
        assert!(!Profile::is_persistent_in_incognito("brave.no_such_pref"));
    }

    #[test]
    fn c6_background_image_pref_gates_rotation() {
        let mut p = Profile {
            show_background_image: false,
            background_index: 2,
            ..Default::default()
        };
        assert_eq!(p.register_ntp_view(), 2);
        assert_eq!(p.ntp_views, 1);
        // الاسم الكامل للـpref المترجم يُقرأ أيضًا.
        let q = Profile::parse("brave.new_tab_page.show_background_image=false\n");
        assert!(!q.show_background_image);
        assert!(q.unknown_lines.is_empty());
    }
}
