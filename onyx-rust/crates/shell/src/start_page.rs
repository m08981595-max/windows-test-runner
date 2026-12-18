//! صفحة البداية (تبويب جديد) بهوية ONYX RUST السوداء والبيضاء.
//!
//! تُرسم اليوم رسمًا أصليًا في نافذة الهيكل، وتُولَّد هنا أيضًا
//! HTML كاملة لتكون جاهزة لعرضها داخل Chromium عند ربطه
//! (نفس المحتوى والهوية في الحالين). الاختصارات بيانات نقية
//! يستهلكها العرضان.

use crate::theme;

/// اختصار في صفحة البداية وشريط الإشارات.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shortcut {
    pub title: &'static str,
    pub url: &'static str,
}

/// اختصارات افتراضية للشريحة الأولى؛ التخصيص والتزامن لاحقًا.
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

/// HTML صفحة البداية كاملة بذاتها (بلا أي مورد خارجي):
/// أسود وأبيض، بحث، وشبكة اختصارات. جاهزة لمحرك Chromium
/// عند الربط، وقابلة للفحص اليوم بأمر `--dump-start-page`.
#[must_use]
pub fn render_start_page_html(shortcuts: &[Shortcut]) -> String {
    let mut cards = String::new();
    for shortcut in shortcuts {
        cards.push_str(&format!(
            "<a class=\"card\" href=\"{}\"><span class=\"initial\">{}</span>{}</a>",
            escape_html(shortcut.url),
            escape_html(&shortcut.title.chars().take(1).collect::<String>()),
            escape_html(shortcut.title),
        ));
    }
    format!(
        r#"<!DOCTYPE html>
<html lang="ar" dir="rtl">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{name} — تبويب جديد</title>
<style>
  * {{ box-sizing: border-box; }}
  body {{ margin: 0; min-height: 100vh; background: {bg}; color: {text};
         font-family: system-ui, sans-serif; display: flex;
         flex-direction: column; align-items: center; padding: 12vh 24px 48px; }}
  .logo {{ font-size: 56px; font-weight: 800; letter-spacing: 6px; }}
  .logo .rust {{ background: {text}; color: {bg}; padding: 0 14px; border-radius: 10px; }}
  .tagline {{ color: {muted}; margin: 14px 0 36px; font-size: 16px; }}
  form {{ width: min(640px, 100%); display: flex; gap: 10px; }}
  input {{ flex: 1; background: {surface}; color: {text}; border: 1px solid {border};
           border-radius: 999px; padding: 14px 22px; font-size: 17px; outline: none; }}
  input:focus {{ border-color: {text}; }}
  button {{ background: {text}; color: {bg}; border: 0; border-radius: 999px;
            padding: 14px 28px; font-size: 16px; font-weight: 700; cursor: pointer; }}
  .grid {{ margin-top: 44px; display: grid; gap: 14px;
           grid-template-columns: repeat(auto-fit, minmax(120px, 1fr));
           width: min(760px, 100%); }}
  .card {{ background: {surface}; color: {text}; border: 1px solid {border};
           border-radius: 16px; padding: 22px 12px; text-align: center;
           text-decoration: none; font-size: 15px; display: flex;
           flex-direction: column; align-items: center; gap: 12px; }}
  .card:hover {{ background: {hover}; border-color: {text}; }}
  .initial {{ width: 44px; height: 44px; border-radius: 50%; background: {text};
              color: {bg}; display: grid; place-items: center;
              font-size: 20px; font-weight: 800; }}
</style>
</head>
<body>
  <div class="logo">ONYX <span class="rust">RUST</span></div>
  <div class="tagline">متصفحك — بهويتك السوداء والبيضاء</div>
  <form action="onyx://search" method="get">
    <input name="q" type="search" placeholder="ابحث أو اكتب عنوانًا" autofocus>
    <button type="submit">بحث</button>
  </form>
  <nav class="grid">{cards}</nav>
</body>
</html>
"#,
        name = theme::PRODUCT_NAME,
        bg = theme::BACKGROUND.css(),
        text = theme::TEXT.css(),
        muted = theme::TEXT_MUTED.css(),
        surface = theme::SURFACE.css(),
        hover = theme::SURFACE_HOVER.css(),
        border = theme::BORDER.css(),
        cards = cards,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn start_page_is_self_contained_black_and_white() {
        let html = render_start_page_html(&DEFAULT_SHORTCUTS);
        assert!(html.contains("ONYX"));
        assert!(html.contains("RUST"));
        assert!(html.contains("#0a0a0a"));
        assert!(html.contains("#ffffff"));
        // لا ادعاء سرعة/خفة قبل قياس جنب Brave (بندا 10 و18).
        assert!(!html.contains("أسرع"));
        assert!(!html.contains("أخف"));
        // لا موارد خارجية: لا سكربتات ولا ملفات أنماط/صور محملة.
        assert!(!html.contains("<script"));
        assert!(!html.contains("<link"));
        assert!(!html.contains("<img"));
        for shortcut in DEFAULT_SHORTCUTS {
            assert!(html.contains(shortcut.url), "{}", shortcut.url);
            assert!(html.contains(shortcut.title), "{}", shortcut.title);
        }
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
