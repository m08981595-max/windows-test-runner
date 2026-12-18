/* Copyright (c) 2026 The Brave Authors. All rights reserved.
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this file,
 * You can obtain one at https://mozilla.org/MPL/2.0/. */

//! ثوابت Playlist المشتركة — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملف: `components/playlist/core/common/constants.h`.
//!
//! لا اختبار أصلي لهذه الوحدة في اللقطة؛ اختبارات أسفل الملف
//! من عندنا على القيم والترتيب كما هي.

/// يقابل `kPlaylistExclusionsComponentName`.
pub const K_PLAYLIST_EXCLUSIONS_COMPONENT_NAME: &str = "Playlist Page Source Exclusions";

/// يقابل `kPlaylistExclusionsComponentId`.
pub const K_PLAYLIST_EXCLUSIONS_COMPONENT_ID: &str = "kajcioihdfnnkdjfpciidnmhckaeclmj";

// يقابل `static_assert(sizeof(kPlaylistExclusionsComponentId)
// == 33u, "Component id must be 32 characters plus NUL")`:
// طول السلسلة في Rust بلا NUL، فالمقابل 32 حرفًا.
const _: () = assert!(
    K_PLAYLIST_EXCLUSIONS_COMPONENT_ID.len() == 32,
    "Component id must be 32 characters plus NUL"
);

/// يقابل `kPlaylistExclusionsJsonFile`.
pub const K_PLAYLIST_EXCLUSIONS_JSON_FILE: &str = "playlist_exclusions.json";

#[cfg(test)]
mod tests {
    use super::*;

    /// لا اختبار أصلي؛ اختبارنا على قيم الأصل حرفيًا.
    #[test]
    fn constant_values() {
        assert_eq!(
            K_PLAYLIST_EXCLUSIONS_COMPONENT_NAME,
            "Playlist Page Source Exclusions"
        );
        assert_eq!(
            K_PLAYLIST_EXCLUSIONS_COMPONENT_ID,
            "kajcioihdfnnkdjfpciidnmhckaeclmj"
        );
        assert_eq!(K_PLAYLIST_EXCLUSIONS_COMPONENT_ID.len(), 32);
        assert_eq!(K_PLAYLIST_EXCLUSIONS_JSON_FILE, "playlist_exclusions.json");
    }
}
