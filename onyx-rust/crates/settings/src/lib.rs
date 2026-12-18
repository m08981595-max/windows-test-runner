// Copyright (c) 2023 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.
//
//! إعدادات ONYX RUST وتفضيلات المتصفح (Prefs/Settings، الموجة
//! الثالثة).
//!
//! ترجمة وفية إلى Rust من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1). المترجم
//! حتى الآن من `browser/prefs/` وما يتصل به مباشرة:
//! - [`incognito_allowlist`]: قائمة سماح prefs الوضع الخاص
//!   (`brave_pref_service_incognito_allowlist.{h,cc}`) — أسماء
//!   الـprefs التي تبقى ثابتة على ملف الوضع الخاص، بعضويتها
//!   وترتيبها وشروط بنائها الثلاثة حرفيًا.
//! - [`browser_prefs_migration`]: ترحيلا الـprefs المهجورة اللذان
//!   يختبرهما `browser/prefs/brave_browser_prefs_unittest.cc`
//!   فعلًا (شريط العلامات وتدوير MRU)، من
//!   `browser/ui/bookmark/bookmark_helper.{h,cc}` وكتلة MRU في
//!   `browser/ui/tabs/brave_tab_prefs.cc`.
//!
//! ما ليس هنا صراحة: خدمة `PrefService` بتاعة Chromium نفسها
//! (تسجيل/قراءة/كتابة/مسح) وقائمة Chromium الأصلية
//! `kPersistentPrefNames` طبقة محرك تبقى كما هي (SPEC-AR.md
//! بند 14)؛ الوحدتان طبقة القائمة والقرار النقية وحدود ربطها
//! موثقة في رأس كل وحدة. وواجهة الإعدادات نفسها
//! (`browser/ui/webui/settings/` و
//! `browser/ui/webui/brave_settings_ui.cc`) لم تُترجم بعد ولا
//! يُدّعى غير ذلك. التفاصيل في `docs/WAVE3-PREFS-AR.md`.

#![forbid(unsafe_code)]

pub mod browser_prefs_migration;
pub mod incognito_allowlist;

pub use browser_prefs_migration::{
    bookmark_bar_state, migrate_bookmark_state, migrate_mru_cycling,
    set_bookmark_state_for_testing, BookmarkBarState, BookmarkBarVisibilityState,
    BookmarkMigrationPlan, BookmarkStateWrites, DeprecatedBookmarkPref, MruMigrationPlan,
    ALWAYS_SHOW_BOOKMARK_BAR_ON_NTP, CTRL_TAB_MRU, MRU_CYCLING_ENABLED,
};
pub use incognito_allowlist::{
    get_brave_persistent_pref_names, PersistentPrefConfig, PersistentPrefNames,
    BRAVE_PERSISTENT_PREF_NAMES, BUILD_CONFIG, STANDARD_DESKTOP_PREF_NAMES,
};
