// Copyright (c) 2026 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! Temporary container مكوّن containers — ترجمة حرفية إلى Rust
//! من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفات:
//! - `components/containers/core/browser/temporary_container.h`
//! - `components/containers/core/browser/temporary_container.cc`
//!
//! حدود الربط (عيب CONT-04): توليد UUID v4 (`base::Uuid::
//! GenerateRandomV4`) والعشوائية (`base::RandBytes`/
//! `base::RandomChoice`) وقائمة كلمات BIP39 ومكتبة
//! bip39wally (`bip39_mnemonic_from_bytes`) وألوان Nala من
//! ColorProvider كلها خارج المكوّن؛ تصل هنا مداخل صريحة
//! (`TemporaryContainerInputs`) بترتيب استعمال الأصل، وقرارات
//! المكوّن نفسها (البادئة، كلمتا الاسم وتكبير الأولى، قائمتا
//! الأيقونات والألوان بترتيبهما) مترجمة حرفيًا. مواضع CHECK
//! الأربعة إيقاف فوري باختبار should_panic لكل موضع.
//! اختبارات `temporary_container_unittest.cc` منعكسة بنفس
//! البيانات والترتيب.

use crate::bounds::SkColor;
use crate::mojom::{Container, Icon};

/// Prefix for temporary container ids.
pub const TEMPORARY_CONTAINER_ID_PREFIX: &str = "t-";

/// Checks if a given container id is a temporary container id.
pub fn is_temporary_container_id(container_id: &str) -> bool {
    // Temporary container ids are prefixed with "t-" and should
    // have the actual id after the prefix.
    container_id.len() > TEMPORARY_CONTAINER_ID_PREFIX.len()
        && container_id.starts_with(TEMPORARY_CONTAINER_ID_PREFIX)
}

/// نتيجة `bip39_mnemonic_from_bytes(nullptr, entropy, 16,
/// &words_cstr)` الحدّية: `Ok` يقابل `WALLY_OK` مع نص
/// الـmnemonic، و`Err(code)` أي رمز آخر.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MnemonicOutcome {
    Ok(String),
    Err(i32),
}

/// معرفات ألوان Nala الثمانية بترتيب `kBackgroundColorIds` في
/// الأصل (Keep in sync with brave/browser/resources/settings/
/// brave_content_page/background_colors.ts). قيمها من
/// ColorProvider حد ربط.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NalaColorId {
    PrimitiveRed60,
    PrimitiveOrange60,
    PrimitiveYellow60,
    PrimitiveGreen60,
    PrimitiveTeal60,
    PrimitiveBlue60,
    PrimitivePurple60,
    PrimitivePink60,
}

/// `kBackgroundColorIds` بترتيبه.
pub const BACKGROUND_COLOR_IDS: [NalaColorId; 8] = [
    NalaColorId::PrimitiveRed60,
    NalaColorId::PrimitiveOrange60,
    NalaColorId::PrimitiveYellow60,
    NalaColorId::PrimitiveGreen60,
    NalaColorId::PrimitiveTeal60,
    NalaColorId::PrimitiveBlue60,
    NalaColorId::PrimitivePurple60,
    NalaColorId::PrimitivePink60,
];

/// `kIconIds` في `PickTemporaryContainerIcon` بترتيبه.
pub const ICON_IDS: [Icon; 11] = [
    Icon::PERSONAL,
    Icon::WORK,
    Icon::SHOPPING,
    Icon::SOCIAL,
    Icon::EVENTS,
    Icon::BANKING,
    Icon::STAR,
    Icon::TRAVEL,
    Icon::SCHOOL,
    Icon::PRIVATE,
    Icon::MESSAGING,
];

/// مداخل حدود الربط بترتيب استعمال الأصل في
/// `CreateTemporaryContainer`: UUID، ثم mnemonic الاسم (عند
/// غياب اسم معطى)، ثم اختيار الأيقونة، ثم اختيار لون الخلفية
/// من ColorProvider (`None` يقابل غياب المزود في
/// `CHECK(color_provider)`). مؤشرا الاختيار يقابلان
/// `base::RandomChoice` المضمون داخل النطاق؛ يُختزلان
/// modulo طول القائمة فلا فهرسة منهِية بلا مقابل أصلي.
#[derive(Clone, Debug)]
pub struct TemporaryContainerInputs {
    pub uuid_lowercase: String,
    pub mnemonic: MnemonicOutcome,
    pub icon_choice: usize,
    pub background_choice: usize,
    pub color_provider: Option<[SkColor; 8]>,
}

fn title_case_first_word(word: &str) -> String {
    // CHECK(!word_0.empty()) في الأصل؛ مستحيل بعد
    // SPLIT_WANT_NONEMPTY لكنه موضع إيقاف أصلي فيبقى.
    if word.is_empty() {
        panic!("CHECK failed: !word_0.empty()");
    }
    let mut chars = word.chars();
    match chars.next() {
        Some(first) => {
            let mut titled = String::new();
            titled.push(first.to_ascii_uppercase());
            titled.push_str(chars.as_str());
            titled
        }
        None => String::new(),
    }
}

/// Generates a random temporary container name using first two
/// BIP39 mnemonic words generated from random entropy. The
/// first word is title cased. توليد الـentropy والـmnemonic
/// نفسه حد ربط (CONT-04)؛ هنا قرارا CHECK والتقسيم والتكبير.
pub fn generate_temporary_container_name(mnemonic: &MnemonicOutcome) -> String {
    let mnemonic = match mnemonic {
        MnemonicOutcome::Ok(words) => words,
        // CHECK_EQ(bip39_mnemonic_from_bytes(...), WALLY_OK)
        MnemonicOutcome::Err(code) => {
            panic!("CHECK failed: bip39_mnemonic_from_bytes == WALLY_OK (got {code})")
        }
    };
    // base::SplitStringPiece(mnemonic, " ", TRIM_WHITESPACE,
    // SPLIT_WANT_NONEMPTY)
    let words: Vec<&str> = mnemonic
        .split(' ')
        .map(|piece| piece.trim_matches(|c: char| c.is_ascii_whitespace()))
        .filter(|piece| !piece.is_empty())
        .collect();
    // CHECK_GE(words.size(), 2u)
    if words.len() < 2 {
        panic!("CHECK failed: words.size() >= 2");
    }
    let word_0 = words.first().copied().unwrap_or("");
    let word_1 = words.get(1).copied().unwrap_or("");
    format!("{} {}", title_case_first_word(word_0), word_1)
}

/// Picks a random container icon from the available icons.
pub fn pick_temporary_container_icon(random_choice: usize) -> Icon {
    ICON_IDS
        .get(random_choice % ICON_IDS.len())
        .copied()
        .unwrap_or(Icon::DEFAULT)
}

/// Picks a random container background color from the available
/// colors. غياب المزود `CHECK(color_provider)` الأصلي.
pub fn pick_temporary_container_background(
    color_provider: Option<[SkColor; 8]>,
    random_choice: usize,
) -> SkColor {
    let Some(color_provider) = color_provider else {
        panic!("CHECK failed: color_provider");
    };
    color_provider
        .get(random_choice % BACKGROUND_COLOR_IDS.len())
        .copied()
        .unwrap_or(0)
}

/// Builds a temporary container (`t-` prefixed container id,
/// random icon, random background color). Uses `name` when
/// given, otherwise generates a BIP-39 two-word name.
pub fn create_temporary_container(
    name: Option<&str>,
    inputs: &TemporaryContainerInputs,
) -> Container {
    Container::new(
        format!("{TEMPORARY_CONTAINER_ID_PREFIX}{}", inputs.uuid_lowercase),
        match name {
            Some(name) => name.to_string(),
            None => generate_temporary_container_name(&inputs.mnemonic),
        },
        pick_temporary_container_icon(inputs.icon_choice),
        pick_temporary_container_background(inputs.color_provider, inputs.background_choice),
    )
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// مداخل حدّية للاختبار: mnemonic كلمتين فأكثر كما يعيد
    /// BIP39 من 16 بايت entropy (12 كلمة)، وألوان مميزة غير
    /// شفافة؛ القيم الحقيقية حدود ربط لا تُدّعى.
    pub(crate) fn inputs(uuid: &str) -> TemporaryContainerInputs {
        TemporaryContainerInputs {
            uuid_lowercase: uuid.to_string(),
            mnemonic: MnemonicOutcome::Ok(
                "abandon ability able about above absent absorb abstract absurd abuse access accident"
                    .to_string(),
            ),
            icon_choice: 0,
            background_choice: 0,
            color_provider: Some([
                0xFFFF_0000, 0xFFFF_8000, 0xFFFF_FF00, 0xFF00_FF00, 0xFF00_8080, 0xFF00_00FF,
                0xFF80_0080, 0xFFFF_C0CB,
            ]),
        }
    }

    /// انعكاس `IsTemporaryContainerId` بنفس البيانات والترتيب.
    #[test]
    fn is_temporary_container_id_cases() {
        assert!(is_temporary_container_id("t-container-id"));
        assert!(is_temporary_container_id("t-a"));
        assert!(!is_temporary_container_id(""));
        assert!(!is_temporary_container_id("t"));
        assert!(!is_temporary_container_id("t-"));
        assert!(!is_temporary_container_id("T"));
        assert!(!is_temporary_container_id("T-"));
        assert!(!is_temporary_container_id("T-a"));
        assert!(!is_temporary_container_id("container-id"));
        assert!(!is_temporary_container_id("T-container-id"));
        assert!(!is_temporary_container_id("tt-container-id"));
    }

    /// انعكاس `CreateTemporaryContainer`: معرف مؤقت، اسم
    /// كلمتين أولاهما مكبرة، أيقونة داخل النطاق، خلفية من
    /// القائمة الثمانية.
    #[test]
    fn create_temporary_container_cases() {
        let inputs = inputs("550e8400-e29b-41d4-a716-446655440000");
        let container = create_temporary_container(None, &inputs);
        assert!(is_temporary_container_id(&container.id));
        assert!(container.id.len() > TEMPORARY_CONTAINER_ID_PREFIX.len());
        let name_parts: Vec<&str> = container
            .name
            .split(' ')
            .filter(|part| !part.is_empty())
            .collect();
        assert_eq!(name_parts.len(), 2);
        assert!(name_parts[0].starts_with(|c: char| c.is_ascii_alphabetic()));
        assert!(name_parts[1].starts_with(|c: char| c.is_ascii_alphabetic()));
        let first = name_parts[0].chars().next().unwrap_or(' ');
        assert_eq!(first, first.to_ascii_uppercase());
        assert!(container.icon >= Icon::MIN_VALUE);
        assert!(container.icon <= Icon::MAX_VALUE);
        let expected_backgrounds = inputs.color_provider.expect("colors");
        assert!(expected_backgrounds.contains(&container.background_color));
        // كل اختيار أيقونة/خلفية يبقى داخل قائمته بترتيبها.
        for (index, icon) in ICON_IDS.iter().enumerate() {
            assert_eq!(pick_temporary_container_icon(index), *icon);
        }
        for (index, color) in expected_backgrounds.iter().enumerate() {
            assert_eq!(
                pick_temporary_container_background(inputs.color_provider, index),
                *color
            );
        }
    }

    /// انعكاس `CreateTemporaryContainerWithName`: الاسم كما هو
    /// والمعرفات فريدة عند تكرار الاسم (UUID حدّي مختلف).
    #[test]
    fn create_temporary_container_with_name() {
        let container = create_temporary_container(
            Some("Command Line Container"),
            &inputs("550e8400-e29b-41d4-a716-446655440000"),
        );
        assert!(is_temporary_container_id(&container.id));
        assert_eq!(container.name, "Command Line Container");
        let other = create_temporary_container(
            Some("Command Line Container"),
            &inputs("550e8400-e29b-41d4-a716-446655440001"),
        );
        assert_ne!(container.id, other.id);
    }

    // مواضع CHECK الأربعة في temporary_container.cc.
    #[test]
    #[should_panic(expected = "CHECK failed: bip39_mnemonic_from_bytes == WALLY_OK")]
    fn check_bip39_result() {
        let _ = generate_temporary_container_name(&MnemonicOutcome::Err(-1));
    }
    #[test]
    #[should_panic(expected = "CHECK failed: words.size() >= 2")]
    fn check_words_at_least_two() {
        let _ = generate_temporary_container_name(&MnemonicOutcome::Ok("abandon".to_string()));
    }
    #[test]
    #[should_panic(expected = "CHECK failed: !word_0.empty()")]
    fn check_word_0_not_empty() {
        let _ = title_case_first_word("");
    }
    #[test]
    #[should_panic(expected = "CHECK failed: color_provider")]
    fn check_color_provider() {
        let _ = pick_temporary_container_background(None, 0);
    }
}
