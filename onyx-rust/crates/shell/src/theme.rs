//! هوية ONYX RUST: أسود وأبيض مع لمسة ذهبية من صاعقة
//! الأيقونة الرسمية (SPEC-AR.md بنود 11 و32 و33: الواجهة
//! المحسنة بهويتنا قريبة من Brave وجميلة، لا نسخ حرفي).
//! الذهبي لمسة تمييز فقط (حافة التبويب النشط، Shields،
//! تركيز بحث NTP) لا خلفيات واسعة.

/// اسم المنتج كما اختاره عبد الله.
pub const PRODUCT_NAME: &str = "ONYX RUST";

/// لون RGB بسيط مستقل عن أي مكتبة رسم.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rgb(pub u8, pub u8, pub u8);

impl Rgb {
    /// تمثيل CSS سداسي مثل `#0a0a0a`.
    #[must_use]
    pub fn css(self) -> String {
        format!("#{:02x}{:02x}{:02x}", self.0, self.1, self.2)
    }

    /// هل اللون رمادي/محايد (لا صبغة لونية)؟ شرط الهوية.
    #[must_use]
    pub const fn is_neutral(self) -> bool {
        self.0 == self.1 && self.1 == self.2
    }
}

pub const BLACK: Rgb = Rgb(0, 0, 0);
pub const WHITE: Rgb = Rgb(255, 255, 255);
/// خلفية النافذة وصفحة البداية.
pub const BACKGROUND: Rgb = Rgb(10, 10, 10);
/// أسطح مرتفعة (بطاقات، شريط عنوان).
pub const SURFACE: Rgb = Rgb(26, 26, 26);
pub const SURFACE_HOVER: Rgb = Rgb(42, 42, 42);
pub const BORDER: Rgb = Rgb(64, 64, 64);
pub const TEXT: Rgb = WHITE;
pub const TEXT_MUTED: Rgb = Rgb(168, 168, 168);
/// ذهبي الهوية (صاعقة الأيقونة): لمسة تمييز فقط.
pub const ACCENT: Rgb = Rgb(255, 204, 0);
/// التبويب النشط كما المرجع المحسن المعتمد (بند 33):
/// حبة داكنة مرتفعة بنص أبيض وحافة ذهبية سفلية، لا
/// مستطيل أبيض يبتلع الشريط. غير النشط يذوب في الشريط.
pub const TAB_ACTIVE_BG: Rgb = SURFACE_HOVER;
pub const TAB_ACTIVE_TEXT: Rgb = WHITE;
pub const TAB_ACTIVE_ACCENT: Rgb = ACCENT;
/// شريطا التبويبات والإشارات داكنان متسقان مع شريط
/// العنوان، لا فاتحان أبيضان بعناوين باهتة (CLOSE-02).
pub const TAB_STRIP_BG: Rgb = BACKGROUND;
pub const BOOKMARK_BAR_BG: Rgb = BACKGROUND;
/// تبويب غير نشط ومروره: سطح مرتفع ونص مقروء بتباين
/// مقاس في الاختبارات (WCAG ‏4.5:1 على الأقل).
pub const TAB_INACTIVE_BG: Rgb = BACKGROUND;
pub const TAB_INACTIVE_TEXT: Rgb = TEXT_MUTED;
pub const TAB_HOVER_BG: Rgb = SURFACE;
pub const TAB_HOVER_TEXT: Rgb = WHITE;
/// حد حبة التبويب النشط الذهبي الكامل (TEAM12): الهدف
/// المعتمد حبة بحد ذهبي حولها لا خط سفلي وحده؛ غير
/// النشط بلا حد وفاصله BORDER عند الحاجة.
pub const TAB_ACTIVE_BORDER: Rgb = ACCENT;
pub const TAB_SEPARATOR: Rgb = BORDER;
/// قائمة داكنة بهوية ONYX (TEAM12) بدل قائمة CEF
/// البيضاء في Alloy/Linux: سطح مرتفع قليلًا عن الخلفية،
/// مرور أفتح، حد محايد وخط ذهبي علوي عند المضيف/HTML.
pub const MENU_BG: Rgb = Rgb(20, 20, 20);
pub const MENU_HOVER_BG: Rgb = SURFACE_HOVER;
pub const MENU_BORDER: Rgb = Rgb(58, 58, 58);
pub const MENU_TEXT: Rgb = WHITE;
pub const MENU_SHORTCUT: Rgb = TEXT_MUTED;
pub const MENU_SEPARATOR: Rgb = Rgb(44, 44, 44);
pub const MENU_DISABLED_TEXT: Rgb = Rgb(110, 110, 110);
/// بطاقة widget في NTP: زجاج داكن فوق الخلفية السوداء؛
/// حدها الذهبي الشفاف في CSS، والسطح هنا أساسها الصلب.
pub const NTP_WIDGET_BG: Rgb = SURFACE;
pub const NTP_WIDGET_BORDER: Rgb = MENU_BORDER;

impl Rgb {
    /// إضاءة نسبية WCAG ‏2.x.
    #[must_use]
    pub fn relative_luminance(self) -> f64 {
        fn channel(c: u8) -> f64 {
            let v = f64::from(c) / 255.0;
            if v <= 0.04045 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        }
        0.2126 * channel(self.0) + 0.7152 * channel(self.1) + 0.0722 * channel(self.2)
    }

    /// نسبة تباين WCAG بين لونين (1..=21).
    #[must_use]
    pub fn contrast_ratio(self, other: Self) -> f64 {
        let (a, b) = (self.relative_luminance(), other.relative_luminance());
        let (hi, lo) = if a >= b { (a, b) } else { (b, a) };
        (hi + 0.05) / (lo + 0.05)
    }
}

/// كل ألوان الهوية، لاختبار حيادها دفعة واحدة.
pub const PALETTE: [Rgb; 29] = [
    BLACK,
    WHITE,
    BACKGROUND,
    SURFACE,
    SURFACE_HOVER,
    BORDER,
    TEXT,
    TEXT_MUTED,
    TAB_ACTIVE_BG,
    TAB_ACTIVE_TEXT,
    TAB_STRIP_BG,
    BOOKMARK_BAR_BG,
    TAB_INACTIVE_BG,
    TAB_INACTIVE_TEXT,
    TAB_HOVER_BG,
    TAB_HOVER_TEXT,
    ACCENT,
    TAB_ACTIVE_ACCENT,
    TAB_ACTIVE_BORDER,
    TAB_SEPARATOR,
    MENU_BG,
    MENU_HOVER_BG,
    MENU_BORDER,
    MENU_TEXT,
    MENU_SHORTCUT,
    MENU_SEPARATOR,
    MENU_DISABLED_TEXT,
    NTP_WIDGET_BG,
    NTP_WIDGET_BORDER,
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn palette_is_black_white_and_neutral_grays_only() {
        // بند 33: الذهبي وحده غير محايد، وهو لمسة الهوية.
        assert!(PALETTE.iter().all(|c| c.is_neutral() || *c == ACCENT));
        assert_eq!(ACCENT.css(), "#ffcc00");
        assert_eq!(BLACK.css(), "#000000");
        assert_eq!(WHITE.css(), "#ffffff");
        assert_eq!(BACKGROUND.css(), "#0a0a0a");
    }

    #[test]
    fn chrome_text_pairs_meet_wcag_contrast() {
        // VIS-01/CLOSE-02: كل زوج نص/خلفية في الكروم
        // 4.5:1 على الأقل، والنشط أقصى تباين.
        for (fg, bg) in [
            (TAB_ACTIVE_TEXT, TAB_ACTIVE_BG),
            (TAB_INACTIVE_TEXT, TAB_INACTIVE_BG),
            (TAB_HOVER_TEXT, TAB_HOVER_BG),
            (TEXT, BACKGROUND),
            (TEXT_MUTED, BACKGROUND),
            (TEXT_MUTED, SURFACE),
            (ACCENT, BACKGROUND),
            (BLACK, ACCENT),
            // TEAM12: قائمة داكنة وwidgets NTP مقروءة أيضًا.
            (MENU_TEXT, MENU_BG),
            (MENU_TEXT, MENU_HOVER_BG),
            (MENU_SHORTCUT, MENU_BG),
            (TEXT, NTP_WIDGET_BG),
            (TEXT_MUTED, NTP_WIDGET_BG),
        ] {
            assert!(
                fg.contrast_ratio(bg) >= 4.5,
                "{fg:?} on {bg:?} = {}",
                fg.contrast_ratio(bg)
            );
        }
        assert!((BLACK.contrast_ratio(WHITE) - 21.0).abs() < 0.01);
        // تأكيدات Sol (الدالة قائمة أصلًا بنفس الصيغة):
        assert!(ACCENT.contrast_ratio(BLACK) > 7.0);
        assert!(WHITE.contrast_ratio(TAB_ACTIVE_BG) > 10.0);
        assert_eq!(ACCENT.contrast_ratio(BLACK), BLACK.contrast_ratio(ACCENT));
        assert_eq!(TAB_STRIP_BG, BOOKMARK_BAR_BG);
    }
}
