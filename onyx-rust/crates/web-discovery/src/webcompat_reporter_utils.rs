// Copyright (c) 2024 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! أدوات WebCompat Reporter — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفان بترتيب الأصل وقيمهما وفروعهما حرفيًا:
//! - `components/webcompat_reporter/browser/
//!   webcompat_reporter_utils.h` (namespace
//!   `webcompat_reporter`)
//! - `components/webcompat_reporter/browser/
//!   webcompat_reporter_utils.cc`
//!   وثابت التجزئة الذي يستعمله الأصل من
//!   `components/brave_shields/core/common/
//!   brave_shield_constants.h`
//!   (`kAdBlockResourceComponentPublicKeySHA256`).
//!
//! لا اختبار أصلي مباشر لهذه الوحدة في اللقطة؛ اختبارات
//! أسفل الملف من عندنا على القائمة والقرار والتحويل.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `base::MakeFixedFlatSet<std::string_view>` (Chromium)
//!   ممثل بمصفوفة بترتيب كتابة الأصل وبحث خطي؛ ترتيب
//!   المجموعة المفرزة عند حد الربط.
//! - `crx_file::id_util::GenerateIdFromHash` (Chromium
//!   `components/crx_file/id_util.h`، ليست في اللقطة):
//!   معرّف المكوّن أول 16 بايتًا من التجزئة، كل نصف بايت
//!   حرفًا من `a` إلى `p`؛ خوارزمية Chromium نفسها عند
//!   حد الربط للتحقق الحرفي منها.

/// يقابل `kAdBlockResourceComponentPublicKeySHA256` من
/// `brave_shield_constants.h` بقيمه حرفيًا.
pub const K_AD_BLOCK_RESOURCE_COMPONENT_PUBLIC_KEY_SHA256: [u8; 32] = [
    0xc5, 0x33, 0x81, 0xc1, 0xbc, 0x12, 0x2f, 0x03, 0x5d, 0x36, 0x0a, 0x8e, 0xfc, 0xc7, 0x41, 0xef,
    0xc6, 0x97, 0x1a, 0x07, 0x29, 0x1c, 0x97, 0x2c, 0x18, 0x2e, 0x1a, 0xd5, 0x76, 0xa6, 0x59, 0xfc,
];

// These IDs are hardcoded rather than derived from a hash because their filter
// lists' public keys arrive at runtime from the filter-list catalog, not as a
// compile-time constant in this codebase.

/// يقابل `kComponentIdsToReport` بترتيب كتابته وتعليقاته
/// حرفيًا.
pub const K_COMPONENT_IDS_TO_REPORT: [&str; 6] = [
    "adcocjohghhfpidemphmcmlmhnfgikei", // Brave Ad Block First Party
    // Filters (plaintext)
    "bfpgedeaaibpoidldhjcknekahbikncb", // Fanboy's Mobile Notifications
    // (plaintext)
    "cdbbhgbmjhfnhnmgeddbliobbofkgdhe", // EasyList Cookie (plaintext)
    "gkboaolpopklhgplhaaiboijnklogmbc", // Regional Catalog
    "iodkpdagapdfkphljnddpjlldadblomo", // Brave Ad Block Updater
    // (plaintext)
    "jcfckfokjmopfomnoebdkdhbhcgjfnbi", // Brave Experimental Adblock
                                        // Rules (plaintext)
];

/// يقابل `crx_file::id_util::GenerateIdFromHash(hash)` عند
/// حد الربط: أول 16 بايتًا، كل نصف بايت `a` + قيمته.
fn generate_id_from_hash(hash: &[u8; 32]) -> String {
    let mut id = String::with_capacity(32);
    for byte in &hash[..16] {
        id.push((b'a' + (byte >> 4)) as char);
        id.push((b'a' + (byte & 0x0f)) as char);
    }
    id
}

/// يقابل `SendComponentVersionInReport(std::string_view
/// component_id)` بفرعَي الأصل وترتيبهما حرفيًا.
pub fn send_component_version_in_report(component_id: &str) -> bool {
    // Brave Ad Block Updater (Resources). Computed from the pinned hash
    // rather than duplicated as a literal, since the hash is the only source
    // of truth for this component's identity.
    K_COMPONENT_IDS_TO_REPORT.contains(&component_id)
        || component_id == generate_id_from_hash(&K_AD_BLOCK_RESOURCE_COMPONENT_PUBLIC_KEY_SHA256)
}

/// يقابل `BoolToString(bool value)`.
pub fn bool_to_string(value: bool) -> String {
    if value {
        "true".to_string()
    } else {
        "false".to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hardcoded_component_ids_report() {
        for component_id in K_COMPONENT_IDS_TO_REPORT {
            assert!(
                send_component_version_in_report(component_id),
                "{component_id}"
            );
        }
    }

    #[test]
    fn resource_component_id_from_hash_reports() {
        // First 16 hash bytes, each nibble mapped to a..p.
        assert_eq!(
            generate_id_from_hash(&K_AD_BLOCK_RESOURCE_COMPONENT_PUBLIC_KEY_SHA256),
            "mfddibmblmbccpadfndgakiopmmhebop"
        );
        assert!(send_component_version_in_report(
            "mfddibmblmbccpadfndgakiopmmhebop"
        ));
    }

    #[test]
    fn unknown_component_ids_do_not_report() {
        assert!(!send_component_version_in_report(""));
        assert!(!send_component_version_in_report(
            "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
        ));
    }

    #[test]
    fn bool_to_string_values() {
        assert_eq!(bool_to_string(true), "true");
        assert_eq!(bool_to_string(false), "false");
    }
}
