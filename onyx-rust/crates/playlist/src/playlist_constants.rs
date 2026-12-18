/* Copyright (c) 2021 The Brave Authors. All rights reserved.
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this file,
 * You can obtain one at https://mozilla.org/MPL/2.0/. */

//! ثوابت Playlist في طبقة المحتوى — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملف: `components/playlist/content/browser/
//! playlist_constants.h`.
//!
//! لا اختبار أصلي لهذه الوحدة في اللقطة؛ اختبار أسفل الملف
//! من عندنا على القيمة كما هي.

/// يقابل `kDefaultPlaylistID`.
pub const K_DEFAULT_PLAYLIST_ID: &str = "default";

#[cfg(test)]
mod tests {
    use super::*;

    /// لا اختبار أصلي؛ اختبارنا على قيمة الأصل حرفيًا.
    #[test]
    fn default_playlist_id() {
        assert_eq!(K_DEFAULT_PLAYLIST_ID, "default");
    }
}
