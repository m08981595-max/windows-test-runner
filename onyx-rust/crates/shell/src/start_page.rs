//! صفحة البداية (تبويب جديد) بهوية ONYX RUST السوداء/
//! الذهبية (SPEC بندا 32/33، الهدف المعتمد TEAM12).
//!
//! تُرسم اليوم رسمًا أصليًا في نافذة الهيكل، وتُولَّد هنا
//! HTML كاملة بلا أي مورد خارجي/سكربت لعرضها داخل
//! المحرك: علامة ONYX RUST عند بداية الاتجاه، ساعة
//! كبيرة بعلامة ص/م صغيرة وتحية، بحث Brave ‏540px،
//! بلاطات اختصارات 72×107، وwidgets إحصاء الحجب
//! وشرائح التخصيص في زوايا منطقية متقابلة تتكدس عند
//! الضيق (`visual_parity::ntp_layout`). القيم الوظيفية
//! (ساعة/إحصاء) يمدها المستدعي؛ بلا ساعة لا تُخترع
//! ساعة وهمية بل يختفي widget الساعة. لا widgets
//! Leo/محفظة هنا — لفرقها (بند 33: نقصها عيب
//! مطابقة صريح لا يبرره اختلاف الواجهة).

use crate::theme;

/// اختصار في صفحة البداية وشريط الإشارات.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shortcut {
    pub title: &'static str,
    pub url: &'static str,
}

/// اختصارات افتراضية؛ التخصيص والتزامن لاحقًا.
pub const DEFAULT_SHORTCUTS: [Shortcut; 6] = [
    Shortcut {
        title: "Search",
        url: "onyx://search",
    },
    Shortcut {
        title: "YouTube",
        url: "https://www.youtube.com",
    },
    Shortcut {
        title: "Wikipedia",
        url: "https://ar.wikipedia.org",
    },
    Shortcut {
        title: "GitHub",
        url: "https://github.com",
    },
    Shortcut {
        title: "Settings",
        url: "onyx://settings",
    },
    Shortcut {
        title: "Bookmarks",
        url: "onyx://bookmarks",
    },
];

/// ظهور widgets صفحة البداية (تخصيص Brave: ساعة/
/// اختصارات/إحصاء/تخصيص تُطفأ وتُشعل؛ الخلفية ثابتة
/// داكنة بهويتنا فلا دوران لفاتح كما قبل TEAM11).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NtpWidgets {
    pub clock: bool,
    pub shortcuts: bool,
    pub stats: bool,
    pub customize: bool,
}

impl Default for NtpWidgets {
    fn default() -> Self {
        Self {
            clock: true,
            shortcuts: true,
            stats: true,
            customize: true,
        }
    }
}

/// بيانات عرض NTP يمدها المضيف/الهيكل بقيم حقيقية.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct NtpView<'a> {
    /// مثل `08:54`؛ فارغة = لا widget ساعة (لا وهم).
    pub clock: &'a str,
    /// `ص` أو `م`.
    pub period: &'a str,
    pub greeting: &'a str,
    /// (إعلان/متعقّب محجوب، في هذه الجلسة، ثوانٍ موفرة)
    pub stats: (u64, u64, u64),
    pub widgets: NtpWidgets,
}

fn escape_html(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(c),
        }
    }
    out
}

/// HTML صفحة البداية بلا بيانات حية: widgets ظاهرة
/// وإحصاء صفر حقيقي وساعة مخفية حتى يمدها المضيف.
#[must_use]
pub fn render_start_page_html(shortcuts: &[Shortcut]) -> String {
    render_start_page_html_with(shortcuts, &NtpView::default())
}

/// HTML كاملة بذاتها (بلا سكربت/رابط/صورة خارجية).
/// الاتجاه RTL بخصائص منطقية فقط: العلامة والإحصاء
/// عند بداية الاتجاه، وشرائح التخصيص عند نهايته،
/// وتتكدس الزوايا تحت 900px بدل التصادم.
#[must_use]
pub fn render_start_page_html_with(shortcuts: &[Shortcut], view: &NtpView<'_>) -> String {
    use crate::brave_layout::{
        NTP_CLOCK_FONT_SIZE, NTP_CORNERS_MIN_WIDTH, NTP_PERIOD_FONT_SIZE, NTP_SEARCH_HEIGHT,
        NTP_SEARCH_MAX_WIDTH, NTP_SEARCH_RADIUS, NTP_STATS_MIN_WIDTH, NTP_TILE_GAP,
        NTP_TILE_HEIGHT, NTP_TILE_ICON_RADIUS, NTP_TILE_ICON_SIZE, NTP_TILE_WIDTH,
        NTP_WIDGET_RADIUS,
    };
    let mut tiles = String::new();
    if view.widgets.shortcuts {
        for shortcut in shortcuts {
            tiles.push_str(&format!(
                "<a class=\"tile\" href=\"{}\"><span class=\"icon\">{}</span>\
                 <span class=\"tile-title\">{}</span></a>",
                escape_html(shortcut.url),
                escape_html(&shortcut.title.chars().take(1).collect::<String>()),
                escape_html(shortcut.title),
            ));
        }
        tiles.push_str(
            "<a class=\"tile\" href=\"onyx://customize-shortcuts\">\
             <span class=\"icon\">+</span>\
             <span class=\"tile-title\">إضافة اختصار</span></a>",
        );
    }
    let clock = if view.widgets.clock && !view.clock.is_empty() {
        format!(
            "<section class=\"clock\" aria-label=\"الساعة\">\
             <div class=\"time\"><span class=\"digits\" dir=\"ltr\">{}</span>\
             <span class=\"period\">{}</span></div>\
             <div class=\"greeting\">{}</div><div class=\"rule\"></div></section>",
            escape_html(view.clock),
            escape_html(view.period),
            escape_html(view.greeting),
        )
    } else {
        String::new()
    };
    let (blocked, session, seconds) = view.stats;
    let stats = if view.widgets.stats {
        format!(
            "<section class=\"widget stats\" aria-label=\"إحصاء الحجب\">\
             <div><strong>{blocked}</strong><span>إعلان/متعقّب محجوب</span></div>\
             <div><strong>{session}</strong><span>في هذه الجلسة</span></div>\
             <div><strong dir=\"ltr\">{seconds}s</strong>\
             <span>وقت محفوظ تقريبي</span></div></section>"
        )
    } else {
        String::new()
    };
    let customize = if view.widgets.customize {
        "<nav class=\"widget chips\" aria-label=\"تخصيص صفحة البداية\">\
         <a href=\"onyx://customize\">◆ تخصيص</a>\
         <a href=\"onyx://customize-shortcuts\">الاختصارات</a>\
         <a href=\"onyx://customize-stats\">إحصاء الحجب</a>\
         <a href=\"onyx://customize-background\">خلفية ثابتة</a></nav>"
            .to_owned()
    } else {
        String::new()
    };
    format!(
        r#"<!DOCTYPE html>
<html lang="ar" dir="rtl">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{name} — تبويب جديد</title>
<style>
  * {{ box-sizing: border-box; }}
  body {{ margin: 0; min-height: 100vh; color: {text};
         font-family: system-ui, 'Noto Sans Arabic', sans-serif;
         background:
           radial-gradient(900px 520px at 78% 88%, rgba(255,204,0,.13), transparent 62%),
           radial-gradient(760px 460px at 12% 8%, rgba(255,255,255,.07), transparent 60%),
           {bg};
         display: flex; flex-direction: column; align-items: center;
         padding: 72px 24px 120px; position: relative; overflow-x: hidden; }}
  .brand {{ position: absolute; top: 22px; inset-inline-start: 28px;
            font-weight: 800; letter-spacing: 3px; font-size: 17px; }}
  .brand .diamond {{ color: {gold}; margin-right: 8px; }}
  .brand .rust {{ background: {gold}; color: #000; padding: 1px 9px;
                  border-radius: 6px; margin-left: 6px; }}
  .clock {{ text-align: center; margin-top: 4vh; }}
  .time {{ display: flex; align-items: baseline; justify-content: center; gap: 14px; }}
  .digits {{ font-size: {clock_size}px; font-weight: 300; line-height: 1; }}
  .period {{ font-size: {period_size}px; color: {text}; }}
  .greeting {{ color: {muted}; font-size: 17px; margin-top: 10px; }}
  .rule {{ width: 34px; height: 2px; background: {gold};
           margin: 12px auto 0; border-radius: 2px; }}
  form {{ width: min({search_w}px, 100%); margin-top: 34px; }}
  .search {{ display: flex; align-items: center; gap: 10px;
             height: {search_h}px; padding: 0 18px;
             background: rgba(26,26,26,.82); border: 1px solid rgba(255,204,0,.55);
             border-radius: {search_r}px;
             box-shadow: 0 0 26px rgba(255,204,0,.14); }}
  .search:focus-within {{ border-color: {gold};
             box-shadow: 0 0 34px rgba(255,204,0,.28); }}
  .search .lens {{ color: {muted}; flex: none; }}
  input {{ flex: 1; min-width: 0; background: transparent; color: {text};
           border: 0; outline: none; font-size: 16px; font-family: inherit; }}
  input::placeholder {{ color: {muted}; }}
  .tiles {{ margin-top: 30px; display: flex; flex-wrap: wrap;
            justify-content: center; gap: {tile_gap}px; max-width: 760px; }}
  .tile {{ width: {tile_w}px; height: {tile_h}px; color: {text};
           text-decoration: none; display: flex; flex-direction: column;
           align-items: center; gap: 9px; font-size: 13px; }}
  .tile .icon {{ width: {icon}px; height: {icon}px; display: grid;
           place-items: center; font-size: 24px; font-weight: 700;
           background: linear-gradient(160deg, {hover}, {surface});
           border: 1px solid {widget_border}; border-radius: {icon_r}px; }}
  .tile:hover .icon {{ border-color: {gold}; }}
  .tile-title {{ max-width: {tile_w}px; white-space: nowrap;
           overflow: hidden; text-overflow: ellipsis; }}
  .widget {{ position: absolute; bottom: 24px; }}
  .stats {{ inset-inline-start: 24px; min-width: min({stats_w}px, calc(100vw - 48px));
           display: flex; gap: 0; padding: 14px 20px;
           background: rgba(20,20,20,.88); border: 1px solid {widget_border};
           border-top: 2px solid {gold}; border-radius: {widget_r}px; }}
  .stats div {{ flex: 1; text-align: center; padding: 0 14px; }}
  .stats div + div {{ border-inline-start: 1px solid {widget_border}; }}
  .stats strong {{ display: block; font-size: 24px; }}
  .stats span {{ color: {muted}; font-size: 12px; white-space: nowrap; }}
  .chips {{ inset-inline-end: 24px; display: flex; flex-wrap: wrap;
           justify-content: flex-end; gap: 8px; max-width: 46vw; }}
  .chips a {{ color: {text}; text-decoration: none; font-size: 13px;
           padding: 9px 16px; border: 1px solid {widget_border};
           border-radius: 999px; background: rgba(20,20,20,.82); }}
  .chips a:hover {{ border-color: {gold}; }}
  @media (max-width: {corners_bp}px) {{
    body {{ padding-bottom: 40px; }}
    .widget {{ position: static; margin-top: 26px; }}
    .chips {{ justify-content: center; max-width: 100%; }}
    .stats {{ width: 100%; }}
  }}
</style>
</head>
<body>
  <div class="brand"><span dir="ltr"><span class="diamond">◆</span>ONYX<span class="rust">RUST</span></span></div>
  {clock}
  <form action="onyx://search" method="get" role="search">
    <div class="search"><svg class="lens" width="18" height="18" viewBox="0 0 24 24" fill="none" aria-hidden="true"><circle cx="10.5" cy="10.5" r="6.5" stroke="currentColor" stroke-width="2"/><path d="M15.5 15.5 L21 21" stroke="currentColor" stroke-width="2" stroke-linecap="round"/></svg>
    <input name="q" type="search" placeholder="ابحث أو اكتب عنوانًا" autofocus
           aria-label="ابحث أو اكتب عنوانًا"></div>
  </form>
  <nav class="tiles" aria-label="اختصارات">{tiles}</nav>
  {stats}
  {customize}
</body>
</html>
"#,
        name = theme::PRODUCT_NAME,
        bg = theme::BACKGROUND.css(),
        text = theme::TEXT.css(),
        muted = theme::TEXT_MUTED.css(),
        surface = theme::SURFACE.css(),
        hover = theme::SURFACE_HOVER.css(),
        gold = theme::ACCENT.css(),
        widget_border = theme::NTP_WIDGET_BORDER.css(),
        clock_size = NTP_CLOCK_FONT_SIZE,
        period_size = NTP_PERIOD_FONT_SIZE,
        search_w = NTP_SEARCH_MAX_WIDTH,
        search_h = NTP_SEARCH_HEIGHT,
        search_r = NTP_SEARCH_RADIUS,
        tile_w = NTP_TILE_WIDTH,
        tile_h = NTP_TILE_HEIGHT,
        tile_gap = NTP_TILE_GAP,
        icon = NTP_TILE_ICON_SIZE,
        icon_r = NTP_TILE_ICON_RADIUS,
        widget_r = NTP_WIDGET_RADIUS,
        stats_w = NTP_STATS_MIN_WIDTH,
        corners_bp = NTP_CORNERS_MIN_WIDTH - 1,
        clock = clock,
        tiles = tiles,
        stats = stats,
        customize = customize,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn start_page_is_self_contained_black_and_gold() {
        let html = render_start_page_html(&DEFAULT_SHORTCUTS);
        assert!(html.contains("ONYX") && html.contains("RUST"));
        assert!(html.contains("#0a0a0a") && html.contains("#ffcc00"));
        // قيم Brave: بحث 540 وبلاطة 72×107.
        assert!(html.contains("min(540px, 100%)"));
        assert!(html.contains("width: 72px; height: 107px"));
        // widgets إحصاء/تخصيص حاضرة، وساعة بلا بيانات غائبة.
        assert!(html.contains("إحصاء الحجب") && html.contains("تخصيص"));
        assert!(!html.contains("class=\"clock\""));
        // لا ادعاء سرعة/خفة قبل قياس جنب Brave (بندا 10 و18).
        assert!(!html.contains("أسرع") && !html.contains("أخف"));
        // لا موارد خارجية.
        assert!(!html.contains("<script"));
        assert!(!html.contains("<link"));
        assert!(!html.contains("<img"));
        for shortcut in DEFAULT_SHORTCUTS {
            assert!(html.contains(shortcut.url), "{}", shortcut.url);
            assert!(html.contains(shortcut.title), "{}", shortcut.title);
        }
    }

    #[test]
    fn widgets_toggle_and_clock_from_host() {
        let view = NtpView {
            clock: "08:54",
            period: "م",
            greeting: "مساء الخير",
            stats: (12, 3, 45),
            widgets: NtpWidgets::default(),
        };
        let html = render_start_page_html_with(&DEFAULT_SHORTCUTS, &view);
        assert!(html.contains("08:54") && html.contains("مساء الخير"));
        assert!(html.contains("<strong>12</strong>"));
        assert!(html.contains("45s"));
        let off = NtpView {
            widgets: NtpWidgets {
                clock: false,
                shortcuts: false,
                stats: false,
                customize: false,
            },
            ..view
        };
        let html = render_start_page_html_with(&DEFAULT_SHORTCUTS, &off);
        assert!(!html.contains("class=\"clock\""));
        assert!(!html.contains("إحصاء الحجب"));
        assert!(!html.contains("إضافة اختصار"));
        // زوايا منطقية وتكديس ضيق، لا left/right صلبة.
        assert!(html.contains("inset-inline-start"));
        assert!(html.contains("@media (max-width: 899px)"));
    }

    #[test]
    fn shortcut_text_is_escaped() {
        let evil = [Shortcut {
            title: "<b>&\"x\"",
            url: "https://example.com/?a=1&b=2",
        }];
        let html = render_start_page_html(&evil);
        assert!(!html.contains("<b>&\"x\""));
        assert!(html.contains("&lt;b&gt;&amp;&quot;x&quot;"));
        assert!(html.contains("a=1&amp;b=2"));
    }
}
