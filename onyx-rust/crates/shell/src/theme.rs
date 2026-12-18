//! هوية ONYX RUST: أسود وأبيض فقط (SPEC-AR.md بند 11).
//! لا ألوان علامة أخرى في الهيكل؛ التدرجات رمادية بينهما حصرًا.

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
/// التبويب النشط: أبيض على أسود (انعكاس الهوية نفسه).
pub const TAB_ACTIVE_BG: Rgb = WHITE;
pub const TAB_ACTIVE_TEXT: Rgb = BLACK;

/// كل ألوان الهوية، لاختبار حيادها دفعة واحدة.
pub const PALETTE: [Rgb; 10] = [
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
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn palette_is_black_white_and_neutral_grays_only() {
        assert!(PALETTE.iter().all(|c| c.is_neutral()));
        assert_eq!(BLACK.css(), "#000000");
        assert_eq!(WHITE.css(), "#ffffff");
        assert_eq!(BACKGROUND.css(), "#0a0a0a");
    }
}
