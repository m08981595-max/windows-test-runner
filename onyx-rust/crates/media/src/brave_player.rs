// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! ثوابت `components/brave_player/browser/resources/
//! player.html` من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1) —
//! الملف الوحيد في `components/brave_player` باللقطة.
//! الصفحة هيكل: خطوط وCSS من `chrome://resources/brave/`،
//! وسكربت `/player.bundle.js`، وخلفية SVG مموّهة، وعنصر
//! `#root` تُركَّب فيه واجهة المشغّل.
//!
//! حزمة الواجهة نفسها (`player.bundle.js` ومصدرها) ليست
//! في هذا الموضع فعيب صريح لا واجهة مخترعة (MEDIA-10).
//! عنوان الصفحة «Brave Player» كما الأصل حرفيًا هنا؛
//! تغيير الهوية إلى اسمنا عند ربط الواجهة وفق SPEC-AR.md
//! بند 2 يُعرض ولا يُنسخ صامتًا ولا يُغيَّر صامتًا
//! (MEDIA-10).

/// `lang` عنصر html في `player.html`.
pub const PLAYER_HTML_LANG: &str = "en";
/// `<meta charset>` في `player.html`.
pub const PLAYER_HTML_CHARSET: &str = "UTF-8";
/// محتوى `<meta name="viewport">` في `player.html`.
pub const PLAYER_HTML_VIEWPORT: &str = "width=device-width, initial-scale=1.0";
/// `<title>` في `player.html` حرفيًا (انظر رأس الملف عن
/// الهوية).
pub const PLAYER_HTML_TITLE: &str = "Brave Player";
/// روابط CSS في `player.html` بترتيبها: خطا Poppins
/// وInter ثم Nala.
pub const PLAYER_HTML_STYLESHEETS: [&str; 3] = [
    "chrome://resources/brave/fonts/poppins.css",
    "chrome://resources/brave/fonts/inter.css",
    "chrome://resources/brave/css/nala.css",
];
/// سكربت الواجهة في `player.html`.
pub const PLAYER_HTML_SCRIPT: &str = "/player.bundle.js";
/// معرّف عنصر التركيب في `player.html`.
pub const PLAYER_ROOT_ID: &str = "root";
/// قاعدة `#root` في `player.html`: `position: fixed;
/// width: 100vw; height: 100vh`.
pub const PLAYER_ROOT_CSS: &str = "position: fixed; width: 100vw; height: 100vh;";
/// قاعدة `svg` في `player.html`: ثابت بملء الشاشة
/// وتمويه `blur(150px)`.
pub const PLAYER_SVG_CSS: &str =
    "position: fixed; width: 100vw; height: 100vh; filter: blur(150px);";
/// قاعدة `body` في `player.html`: بلا هامش وخلفية
/// `var(--leo-color-primitive-primary-5)`.
pub const PLAYER_BODY_CSS: &str =
    "margin: 0; background-color: var(--leo-color-primitive-primary-5);";
/// `viewBox` خلفية SVG في `player.html`.
pub const PLAYER_SVG_VIEW_BOX: &str = "0 0 1432 930";
/// `rel` روابط CSS في `player.html`.
pub const PLAYER_HTML_STYLESHEET_REL: &str = "stylesheet";
/// `name` وسم viewport في `player.html`.
pub const PLAYER_HTML_VIEWPORT_NAME: &str = "viewport";
/// `fill` عنصر svg الجذري في `player.html`.
pub const PLAYER_SVG_FILL: &str = "none";
/// `xmlns` عنصر svg الجذري في `player.html`.
pub const PLAYER_SVG_XMLNS: &str = "http://www.w3.org/2000/svg";
/// عتامة مجموعة خلفية SVG (`opacity=".5"`) في
/// `player.html`.
pub const PLAYER_SVG_GROUP_OPACITY: &str = ".5";
/// `clip-path` مجموعة خلفية SVG في `player.html`.
pub const PLAYER_SVG_GROUP_CLIP_PATH: &str = "url(#a)";
/// `d` مستطيل خلفية SVG ومسار قصّه في `player.html`.
pub const PLAYER_SVG_BACKGROUND_PATH_D: &str = "M0 0h1432v930H0z";
/// `id` مسار قصّ خلفية SVG في `player.html`.
pub const PLAYER_SVG_CLIP_PATH_ID: &str = "a";
/// `fill` مسار قصّ خلفية SVG في `player.html`.
pub const PLAYER_SVG_CLIP_PATH_FILL: &str = "#fff";
/// لون مستطيل خلفية SVG (`fill="#161065"`،
/// `M0 0h1432v930H0z`) في `player.html`.
pub const PLAYER_SVG_BACKGROUND_FILL: &str = "#161065";
/// انحراف تمويه مرشحات خلفية SVG الثلاثة
/// (`feGaussianBlur stdDeviation="150"`) في `player.html`.
pub const PLAYER_SVG_BLUR_STD_DEVIATION: u32 = 150;

/// قطع ناقص واحد في خلفية SVG بـ`player.html` بسماته
/// حرفيًا.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlayerSvgEllipse {
    /// `cx`.
    pub cx: &'static str,
    /// `cy`.
    pub cy: &'static str,
    /// `rx`.
    pub rx: &'static str,
    /// `ry`.
    pub ry: &'static str,
    /// `transform`.
    pub transform: &'static str,
    /// `fill`.
    pub fill: &'static str,
    /// مرشح المجموعة الحاوية (`filter="url(#b)"` إلخ).
    pub filter: &'static str,
}

/// القطوع الناقصة الثلاثة في خلفية SVG بـ`player.html`
/// بترتيبها وقيمها حرفيًا.
pub const PLAYER_SVG_ELLIPSES: [PlayerSvgEllipse; 3] = [
    PlayerSvgEllipse {
        cx: "374.247",
        cy: "536.436",
        rx: "374.247",
        ry: "536.436",
        transform: "matrix(.246 .96927 -.97832 .2071 907.992 -168.972)",
        fill: "#2D2307",
        filter: "url(#b)",
    },
    PlayerSvgEllipse {
        cx: "654.862",
        cy: "710.413",
        rx: "654.862",
        ry: "710.413",
        transform: "matrix(.246 .96927 -.97832 .2071 944.006 244.755)",
        fill: "#5E0E36",
        filter: "url(#c)",
    },
    PlayerSvgEllipse {
        cx: "749.407",
        cy: "339.648",
        rx: "749.407",
        ry: "339.648",
        transform: "matrix(.246 .96927 -.97832 .2071 152.43 -433.213)",
        fill: "#460A10",
        filter: "url(#d)",
    },
];

/// مرشح تمويه واحد في `<defs>` خلفية SVG بـ`player.html`
/// بسماته حرفيًا، مع عناصر `feFlood` و`feBlend` و
/// `feGaussianBlur` المشتركة بين المرشحات الثلاثة.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlayerSvgFilter {
    /// `id`.
    pub id: &'static str,
    /// `x`.
    pub x: &'static str,
    /// `y`.
    pub y: &'static str,
    /// `width`.
    pub width: &'static str,
    /// `height`.
    pub height: &'static str,
}

/// `filterUnits` مرشحات خلفية SVG في `player.html`.
pub const PLAYER_SVG_FILTER_UNITS: &str = "userSpaceOnUse";
/// `color-interpolation-filters` مرشحات خلفية SVG.
pub const PLAYER_SVG_COLOR_INTERPOLATION_FILTERS: &str = "sRGB";
/// `flood-opacity` عنصر `feFlood` في كل مرشح.
pub const PLAYER_SVG_FLOOD_OPACITY: &str = "0";
/// `result` عنصر `feFlood` في كل مرشح.
pub const PLAYER_SVG_FLOOD_RESULT: &str = "BackgroundImageFix";
/// `in` عنصر `feBlend` في كل مرشح.
pub const PLAYER_SVG_BLEND_IN: &str = "SourceGraphic";
/// `in2` عنصر `feBlend` في كل مرشح.
pub const PLAYER_SVG_BLEND_IN2: &str = "BackgroundImageFix";
/// `result` عنصر `feBlend` في كل مرشح.
pub const PLAYER_SVG_BLEND_RESULT: &str = "shape";
/// `result` عنصر `feGaussianBlur` في كل مرشح.
pub const PLAYER_SVG_BLUR_RESULT: &str = "effect1_foregroundBlur_829_4366";

/// مرشحات خلفية SVG الثلاثة في `player.html` بترتيبها
/// وقيمها حرفيًا.
pub const PLAYER_SVG_FILTERS: [PlayerSvgFilter; 3] = [
    PlayerSvgFilter {
        id: "b",
        x: "-357.654",
        y: "-374.606",
        width: "1665.82",
        height: "1358.96",
    },
    PlayerSvgFilter {
        id: "c",
        x: "-603.501",
        y: "74.91",
        width: "2027.19",
        height: "1903.42",
    },
    PlayerSvgFilter {
        id: "d",
        x: "-675.566",
        y: "-666.32",
        width: "1360.14",
        height: "2059.65",
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn player_html_constants_are_literal() {
        assert_eq!(PLAYER_HTML_LANG, "en");
        assert_eq!(PLAYER_HTML_CHARSET, "UTF-8");
        assert_eq!(
            PLAYER_HTML_VIEWPORT,
            "width=device-width, initial-scale=1.0"
        );
        assert_eq!(PLAYER_HTML_TITLE, "Brave Player");
        assert_eq!(
            PLAYER_HTML_STYLESHEETS,
            [
                "chrome://resources/brave/fonts/poppins.css",
                "chrome://resources/brave/fonts/inter.css",
                "chrome://resources/brave/css/nala.css",
            ]
        );
        assert_eq!(PLAYER_HTML_SCRIPT, "/player.bundle.js");
        assert_eq!(PLAYER_ROOT_ID, "root");
        assert_eq!(PLAYER_SVG_VIEW_BOX, "0 0 1432 930");
        assert_eq!(PLAYER_SVG_BACKGROUND_FILL, "#161065");
        assert_eq!(PLAYER_SVG_BLUR_STD_DEVIATION, 150);
        assert_eq!(PLAYER_SVG_ELLIPSES.len(), 3);
        assert_eq!(PLAYER_SVG_ELLIPSES[0].fill, "#2D2307");
        assert_eq!(PLAYER_SVG_ELLIPSES[1].fill, "#5E0E36");
        assert_eq!(PLAYER_SVG_ELLIPSES[2].fill, "#460A10");
        assert_eq!(
            PLAYER_SVG_ELLIPSES[2].transform,
            "matrix(.246 .96927 -.97832 .2071 152.43 -433.213)"
        );
    }

    #[test]
    fn player_svg_defs_constants_are_literal() {
        // مراجعة 7 (R7-MEDIA-01): قيم <defs> والقصّ والجذر
        // التي غابت عن ترجمة الموجة العاشرة.
        assert_eq!(PLAYER_HTML_STYLESHEET_REL, "stylesheet");
        assert_eq!(PLAYER_HTML_VIEWPORT_NAME, "viewport");
        assert_eq!(PLAYER_SVG_FILL, "none");
        assert_eq!(PLAYER_SVG_XMLNS, "http://www.w3.org/2000/svg");
        assert_eq!(PLAYER_SVG_GROUP_CLIP_PATH, "url(#a)");
        assert_eq!(PLAYER_SVG_BACKGROUND_PATH_D, "M0 0h1432v930H0z");
        assert_eq!(PLAYER_SVG_CLIP_PATH_ID, "a");
        assert_eq!(PLAYER_SVG_CLIP_PATH_FILL, "#fff");
        assert_eq!(PLAYER_SVG_FILTER_UNITS, "userSpaceOnUse");
        assert_eq!(PLAYER_SVG_COLOR_INTERPOLATION_FILTERS, "sRGB");
        assert_eq!(PLAYER_SVG_FLOOD_OPACITY, "0");
        assert_eq!(PLAYER_SVG_FLOOD_RESULT, "BackgroundImageFix");
        assert_eq!(PLAYER_SVG_BLEND_IN, "SourceGraphic");
        assert_eq!(PLAYER_SVG_BLEND_IN2, "BackgroundImageFix");
        assert_eq!(PLAYER_SVG_BLEND_RESULT, "shape");
        assert_eq!(PLAYER_SVG_BLUR_RESULT, "effect1_foregroundBlur_829_4366");
        assert_eq!(
            PLAYER_SVG_FILTERS,
            [
                PlayerSvgFilter {
                    id: "b",
                    x: "-357.654",
                    y: "-374.606",
                    width: "1665.82",
                    height: "1358.96",
                },
                PlayerSvgFilter {
                    id: "c",
                    x: "-603.501",
                    y: "74.91",
                    width: "2027.19",
                    height: "1903.42",
                },
                PlayerSvgFilter {
                    id: "d",
                    x: "-675.566",
                    y: "-666.32",
                    width: "1360.14",
                    height: "2059.65",
                },
            ]
        );
        // مرشح كل قطع ناقص يقابل مرشح defs بترتيبه.
        for (ellipse, filter) in PLAYER_SVG_ELLIPSES.iter().zip(PLAYER_SVG_FILTERS.iter()) {
            assert_eq!(ellipse.filter, format!("url(#{})", filter.id));
        }
    }
}
