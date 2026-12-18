// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! ترجمة حرفية لتعريفات
//! `components/cosmetic_filters/common/cosmetic_filters.mojom`
//! (brave-core commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b`، 1.104.1،
//! `module cosmetic_filters.mojom`): البنية والواجهات الثلاث
//! بأسماء الأصل وترتيب الحقول والوسائط والردود كما هي.
//! نقل Mojo نفسه (قنوات، تسلسل، `[Sync]`) حدّ Chromium لا
//! يُنفَّذ هنا ولا يُخترع — عيب COSM-03. أنواع الرد
//! `mojo_base.mojom.DictionaryValue`/`Value` يقابلها تمثيل
//! [`crate::value`] الحدّي.

use crate::value::{DictValue, Value};

/// مقابل `struct ElementPickerLocalization` بحقولها الستة
/// بترتيب الأصل.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ElementPickerLocalization {
    pub create_enabled_text: String,
    pub create_disabled_text: String,
    pub manage_text: String,
    pub show_rules_text: String,
    pub hide_rules_text: String,
    pub quit_text: String,
}

/// مقابل `interface CosmeticFiltersResources`. في الأصل
/// الردود callbacks عبر Mojo؛ هنا قيم مرجعة بنفس الترتيب
/// والمحتوى، و`UrlCosmeticResources` موسومة `[Sync]` في
/// الأصل (تُستدعى متزامنة من الـrenderer).
pub trait CosmeticFiltersResources {
    /// يستقبل سلسلة إدخال هي كائن JSON، ويرد
    /// `DictionaryValue`.
    fn hidden_class_id_selectors(&mut self, input: &str, exceptions: &[String]) -> DictValue;

    /// `[Sync]` في الأصل: يرد `Value`.
    fn url_cosmetic_resources(&mut self, url: &str, aggressive_blocking: bool) -> Value;
}

/// مقابل `interface CosmeticFiltersHandler`.
pub trait CosmeticFiltersHandler {
    /// يضيف قاعدة cosmetic للمستخدم للموقع الحالي (حاليًا
    /// من ميزة content picker — تعليق الأصل).
    fn add_site_cosmetic_filter(&mut self, filter: &str);

    /// يفتح قسم الفلاتر المخصصة في إعدادات Shields.
    fn manage_custom_filters(&mut self);

    /// يرد `(is_dark_mode_enabled, background_color)` حيث
    /// الثاني `int32` في الأصل.
    fn get_element_picker_theme_info(&mut self) -> (bool, i32);

    /// يرد `ElementPickerLocalization`.
    fn get_element_picker_localized_texts(&mut self) -> ElementPickerLocalization;
}

/// مقابل `interface CosmeticFiltersAgent`: واجهة إلى وكيل
/// إطار العرض `CosmeticFiltersJSHandler` للتحكم في ميزات
/// الفلاتر التجميلية.
pub trait CosmeticFiltersAgent {
    /// يحقن سكربت content picker لتمكين المستخدم من اختيار
    /// عناصر DOM غير المرغوبة.
    fn launch_content_picker(&mut self);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn localization_field_order_and_defaults() {
        let loc = ElementPickerLocalization {
            create_enabled_text: "enabled".to_string(),
            create_disabled_text: "disabled".to_string(),
            manage_text: "manage".to_string(),
            show_rules_text: "show".to_string(),
            hide_rules_text: "hide".to_string(),
            quit_text: "quit".to_string(),
        };
        assert_eq!(loc.create_enabled_text, "enabled");
        assert_eq!(loc.create_disabled_text, "disabled");
        assert_eq!(loc.quit_text, "quit");
        assert_eq!(ElementPickerLocalization::default().manage_text, "");
    }
}
