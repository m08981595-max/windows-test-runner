// Copyright (c) 2021 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! أسماء prefs الخاصة بـPlaylist — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملف: `components/playlist/core/common/pref_names.h`.
//! الثوابت العشرة كلها بترتيب الأصل وقيمها وتعليقاتها
//! حرفيًا.
//!
//! لا اختبار أصلي لهذه الوحدة في اللقطة؛ اختبارات أسفل الملف
//! من عندنا على الأسماء والترتيب كما هي.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `static_assert(BUILDFLAG(ENABLE_PLAYLIST))` في رأس
//!   الأصل: شرطه في وحدة [`crate::buildflags`]، وفرضه وقت
//!   البناء عند حد الربط. تسجيل الـprefs وقراءتها عند حدود
//!   `PrefService` في الوحدات المستدعية، لا هنا.

/// A boolean preference indicates whether playlist feature is enabled or not by
/// the user.
///
/// يقابل `kPlaylistEnabledPref`.
pub const K_PLAYLIST_ENABLED_PREF: &str = "brave.playlist.enabled";

/// Set of playlists. Each playlist has ids of its items
/// so that playlists can share same item efficiently
/// Currently, List type preference always has to be updated entirely but there
/// are many cases where we only need update small part of it.
/// Thus, in order to update playlists efficiently, this pref is in Dictionary
///
/// e.g. {
///        "list1": {name: "playlist1", items: [id1, id2, id3]},
///        "list2": {name: "playlist2", items: [id1, id4, id5] }
///      }                                       ^ same item
///
/// يقابل `kPlaylistsPref`.
pub const K_PLAYLISTS_PREF: &str = "brave.playlist.lists";

/// Stores order of playlists.
/// ["id1", "id2" ... ]
///
/// يقابل `kPlaylistOrderPref`.
pub const K_PLAYLIST_ORDER_PREF: &str = "brave.playlist.lists_order";

/// Stores playlist item key-value pairs in a dict. Each item has unique key and
/// it's metadata(such as, title, media file path and etc..).
///
/// يقابل `kPlaylistItemsPref`.
pub const K_PLAYLIST_ITEMS_PREF: &str = "brave.playlist.items";

/// Boolean pref indicates that we should cache media file when adding items.
///
/// يقابل `kPlaylistCacheByDefault`.
pub const K_PLAYLIST_CACHE_BY_DEFAULT: &str = "brave.playlist.cache";

/// A string indicates to which playlist items should be added by default.
///
/// يقابل `kPlaylistDefaultSaveTargetListID`.
pub const K_PLAYLIST_DEFAULT_SAVE_TARGET_LIST_ID: &str =
    "brave.playlist.default_save_target_list_id";

/// Timestamp indicating first usage of playlist
///
/// يقابل `kPlaylistFirstUsageTime`.
pub const K_PLAYLIST_FIRST_USAGE_TIME: &str = "brave.playlist.first_usage_time";

/// Timestamp indicating last usage of playlist
///
/// يقابل `kPlaylistLastUsageTime`.
pub const K_PLAYLIST_LAST_USAGE_TIME: &str = "brave.playlist.last_usage_time";

/// Boolean indicating if playlist was used on second day
/// on first week of usage
///
/// يقابل `kPlaylistUsedSecondDay`.
pub const K_PLAYLIST_USED_SECOND_DAY: &str = "brave.playlist.used_second_day";

/// Weekly storage event list counting usages of playlist
///
/// يقابل `kPlaylistUsageWeeklyStorage`.
pub const K_PLAYLIST_USAGE_WEEKLY_STORAGE: &str = "brave.playlist.usage_weekly_storage";

#[cfg(test)]
mod tests {
    use super::*;

    /// لا اختبار أصلي؛ اختبارنا على القيم العشر بترتيب الأصل.
    #[test]
    fn pref_name_values_in_order() {
        let names = [
            K_PLAYLIST_ENABLED_PREF,
            K_PLAYLISTS_PREF,
            K_PLAYLIST_ORDER_PREF,
            K_PLAYLIST_ITEMS_PREF,
            K_PLAYLIST_CACHE_BY_DEFAULT,
            K_PLAYLIST_DEFAULT_SAVE_TARGET_LIST_ID,
            K_PLAYLIST_FIRST_USAGE_TIME,
            K_PLAYLIST_LAST_USAGE_TIME,
            K_PLAYLIST_USED_SECOND_DAY,
            K_PLAYLIST_USAGE_WEEKLY_STORAGE,
        ];
        assert_eq!(
            names,
            [
                "brave.playlist.enabled",
                "brave.playlist.lists",
                "brave.playlist.lists_order",
                "brave.playlist.items",
                "brave.playlist.cache",
                "brave.playlist.default_save_target_list_id",
                "brave.playlist.first_usage_time",
                "brave.playlist.last_usage_time",
                "brave.playlist.used_second_day",
                "brave.playlist.usage_weekly_storage",
            ]
        );
    }
}
