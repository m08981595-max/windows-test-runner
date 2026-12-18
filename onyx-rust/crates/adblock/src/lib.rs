//! حجب الإعلانات والفلاتر التجميلية (داخل Shields في الأصل).
//!
//! المرجع في سورس brave-core (commit `94b90e57081f23ad4fed2e803cd5f06a5708a85b`، يُقرأ كنص فقط):
//! - `components/brave_shields/core/common/adblock/`
//! - `components/cosmetic_filters/`
//!
//! الحالة: هيكل مقابل فقط — لم يُترجم أي منطق من هذا المكوّن بعد،
//! ولا يُدّعى غير ذلك. الترجمة تتم مكوّنًا مكوّنًا باختبارات تعكس
//! اختبارات الأصل، وقرارات خفة/سرعة من أول مكوّن (انظر SPEC-AR.md).

/// مسارات المكوّن المقابل في سورس brave-core المرجعي.
pub const REFERENCE_PATHS: &[&str] = &[
    "components/brave_shields/core/common/adblock/",
    "components/cosmetic_filters/",
];

/// مجلدات فرعية حقيقية رُصدت في بنية المكوّن الأصلي عند الجرد الأول.
pub const REFERENCE_SUBDIRECTORIES: &[&str] = &[
    "resolver",
    "rs",
    "browser",
    "common",
    "renderer",
    "resources",
];

/// حالة الترجمة الحالية لهذا المكوّن.
pub const TRANSLATION_STATUS: &str = "not-started";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scaffold_points_at_real_reference() {
        assert!(!REFERENCE_PATHS.is_empty());
        assert!(REFERENCE_PATHS.iter().all(|p| !p.is_empty()));
        assert!(!REFERENCE_SUBDIRECTORIES.is_empty());
        assert_eq!(TRANSLATION_STATUS, "not-started");
    }
}
