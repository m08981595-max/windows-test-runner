// Copyright (c) 2022 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! ثوابت Speedreader المشتركة — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملف: `components/speedreader/common/constants.h`.
//!
//! لا اختبار أصلي لهذه الوحدة في اللقطة؛ اختبارات أسفل الملف
//! من عندنا على الأسماء والترتيب كما هي.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `webui::LocalizedString` (Chromium `ui/base/webui/
//!   web_ui_util.h`، ليست في اللقطة) بنيته `{const char* name;
//!   int id;}`؛ المترجم هنا الاسم حرفيًا، أما `id` فهو ثابت
//!   `IDS_*` مولّد من grit (`components/grit/
//!   brave_components_strings.h` غير موجود في اللقطة، مولّد وقت
//!   البناء) فقيمته الرقمية غير متاحة للقراءة؛ حُفظ اسم الرمز
//!   حرفيًا في [`LocalizedString::id_name`] بدل اختراع رقم،
//!   وتحويله إلى الرقم عند حد الربط بموارد النصوص.

/// يقابل `webui::LocalizedString` بقدر ما يقرأه هذا الملف:
/// اسم السلسلة المحلية واسم رمز معرّف الرسالة `IDS_*` (انظر
/// حد الربط أعلى الملف لقيمة الرقم الغائبة).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct LocalizedString {
    /// الاسم كما في الأصل حرفيًا.
    pub name: &'static str,
    /// اسم رمز `IDS_*` كما في الأصل حرفيًا.
    pub id_name: &'static str,
}

/// يقابل `kLocalizedStrings` في `constants.h`: الـ25 مدخلًا
/// بالترتيب نفسه والقيم نفسها.
pub const K_LOCALIZED_STRINGS: &[LocalizedString] = &[
    LocalizedString {
        name: "braveReaderModeCaption",
        id_name: "IDS_READER_MODE_CAPTION",
    },
    LocalizedString {
        name: "braveReaderModeClose",
        id_name: "IDS_READER_MODE_CLOSE",
    },
    LocalizedString {
        name: "braveReaderModeExit",
        id_name: "IDS_READER_MODE_EXIT",
    },
    LocalizedString {
        name: "braveReaderModeVoice",
        id_name: "IDS_READER_MODE_VOICE",
    },
    LocalizedString {
        name: "braveReaderModeTune",
        id_name: "IDS_READER_MODE_TUNE",
    },
    LocalizedString {
        name: "braveReaderModeAppearance",
        id_name: "IDS_READER_MODE_APPEARANCE",
    },
    LocalizedString {
        name: "braveReaderModeAppearanceThemeLight",
        id_name: "IDS_READER_MODE_APPEARANCE_THEME_LIGHT",
    },
    LocalizedString {
        name: "braveReaderModeAppearanceThemeSepia",
        id_name: "IDS_READER_MODE_APPEARANCE_THEME_SEPIA",
    },
    LocalizedString {
        name: "braveReaderModeAppearanceThemeDark",
        id_name: "IDS_READER_MODE_APPEARANCE_THEME_DARK",
    },
    LocalizedString {
        name: "braveReaderModeAppearanceThemeSystem",
        id_name: "IDS_READER_MODE_APPEARANCE_THEME_SYSTEM",
    },
    LocalizedString {
        name: "braveReaderModeAppearanceFontSans",
        id_name: "IDS_READER_MODE_APPEARANCE_FONT_SANS",
    },
    LocalizedString {
        name: "braveReaderModeAppearanceFontSerif",
        id_name: "IDS_READER_MODE_APPEARANCE_FONT_SERIF",
    },
    LocalizedString {
        name: "braveReaderModeAppearanceFontMono",
        id_name: "IDS_READER_MODE_APPEARANCE_FONT_MONO",
    },
    LocalizedString {
        name: "braveReaderModeAppearanceFontDyslexic",
        id_name: "IDS_READER_MODE_APPEARANCE_FONT_DYSLEXIC",
    },
    LocalizedString {
        name: "braveReaderModeAppearanceColumnWidthNarrow",
        id_name: "IDS_READER_MODE_APPEARANCE_COLUMN_WIDTH_NARROW",
    },
    LocalizedString {
        name: "braveReaderModeAppearanceColumnWidthWide",
        id_name: "IDS_READER_MODE_APPEARANCE_COLUMN_WIDTH_WIDE",
    },
    LocalizedString {
        name: "braveReaderModeTextToSpeech",
        id_name: "IDS_READER_MODE_TEXT_TO_SPEECH",
    },
    LocalizedString {
        name: "braveReaderModeAI",
        id_name: "IDS_READER_MODE_AI",
    },
    LocalizedString {
        name: "braveReaderModeFontSizeDecrease",
        id_name: "IDS_READER_MODE_APPEARANCE_FONT_SIZE_DECREASE",
    },
    LocalizedString {
        name: "braveReaderModeFontSizeIncrease",
        id_name: "IDS_READER_MODE_APPEARANCE_FONT_SIZE_INCREASE",
    },
    LocalizedString {
        name: "braveReaderModeTtsRewind",
        id_name: "IDS_READER_MODE_TEXT_TO_SPEECH_REWIND",
    },
    LocalizedString {
        name: "braveReaderModeTtsPlayPause",
        id_name: "IDS_READER_MODE_TEXT_TO_SPEECH_PLAY_PAUSE",
    },
    LocalizedString {
        name: "braveReaderModeTtsForward",
        id_name: "IDS_READER_MODE_TEXT_TO_SPEECH_FORWARD",
    },
    LocalizedString {
        name: "braveReaderModeTtsSpeedDecrease",
        id_name: "IDS_READER_MODE_TEXT_TO_SPEECH_SPEED_DECREASE",
    },
    LocalizedString {
        name: "braveReaderModeTtsSpeedIncrease",
        id_name: "IDS_READER_MODE_TEXT_TO_SPEECH_SPEED_INCREASE",
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    /// لا اختبار أصلي؛ اختبارنا على العدد والطرفين والترتيب.
    #[test]
    fn localized_strings_count_and_order() {
        assert_eq!(K_LOCALIZED_STRINGS.len(), 25);
        assert_eq!(K_LOCALIZED_STRINGS[0].name, "braveReaderModeCaption");
        assert_eq!(K_LOCALIZED_STRINGS[0].id_name, "IDS_READER_MODE_CAPTION");
        assert_eq!(
            K_LOCALIZED_STRINGS[24].name,
            "braveReaderModeTtsSpeedIncrease"
        );
        assert_eq!(
            K_LOCALIZED_STRINGS[24].id_name,
            "IDS_READER_MODE_TEXT_TO_SPEECH_SPEED_INCREASE"
        );
        // لا تكرار في الأسماء كما في الأصل.
        for (i, a) in K_LOCALIZED_STRINGS.iter().enumerate() {
            for b in &K_LOCALIZED_STRINGS[i + 1..] {
                assert_ne!(a.name, b.name);
                assert_ne!(a.id_name, b.id_name);
            }
        }
    }
}
