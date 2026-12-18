// Copyright (c) 2025 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! أسماء prefs مكوّن Global Privacy Control — ترجمة حرفية من
//! brave-core 1.104.1، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b`، الملف:
//! `components/global_privacy_control/pref_names.h` (الملف كله:
//! ثابت واحد في namespace `global_privacy_control`).
//!
//! تسجيل هذا الـpref بافتراضي `true` ليس في هذا المكوّن في
//! الأصل؛ هو في `browser/brave_profile_prefs.cc` (وiOS في
//! `ios/browser/shared/prefs/browser_prefs_impl.mm`)، خارج
//! ملكية هذه الموجة، فلا يُترجم هنا ولا يُدّعى. ربطه بالسياسة
//! `BraveGlobalPrivacyControlEnabled` في
//! `browser/policy/brave_simple_policy_map.h` خارج المكوّن
//! أيضًا.

/// مقابل `global_privacy_control::kGlobalPrivacyControlEnabled`
/// في الأصل، بالقيمة النصية نفسها حرفيًا.
pub const K_GLOBAL_PRIVACY_CONTROL_ENABLED: &str = "brave.global_privacy_control_enabled";
