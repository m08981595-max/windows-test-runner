// Copyright (c) 2025 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! أسماء prefs مكوّن psst وتسجيلها — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفات:
//! - `components/psst/core/browser/pref_names.h`
//! - `components/psst/core/browser/pref_names.cc`
//!
//! الثوابت الخمسة بترتيب الأصل وقيمها حرفيًا بما فيها المهملة
//! المعلّمة `Deprecated 11/2026`، و`RegisterProfilePrefs` بنفس
//! ترتيب التسجيل والافتراضيات. `PrefRegistrySimple` و`PrefService`
//! حدا ربط Chromium بواجهتين بأسماء الأصل بلا تنفيذ مخترع
//! (عيب PSST-09). لا إيقاف فوري في هذا الملف.

use crate::bounds::Time;

/// `prefs::kPsstEnabled`
pub const K_PSST_ENABLED: &str = "brave.psst.settings.enable_psst";
/// `prefs::kPsstInfobarShownCounter` — Deprecated 11/2026.
pub const K_PSST_INFOBAR_SHOWN_COUNTER: &str = "brave.psst.settings.infobar_shown_counter";
/// `prefs::kPsstInfobarDeclineCounter` — Deprecated 11/2026.
pub const K_PSST_INFOBAR_DECLINE_COUNTER: &str = "brave.psst.settings.infobar_decline_counter";
/// `prefs::kPsstInfobarEnabled` — Deprecated 11/2026.
pub const K_PSST_INFOBAR_ENABLED: &str = "brave.psst.settings.infobar_enabled";
/// `prefs::kPsstInfobarLastDismissedTime`
pub const K_PSST_INFOBAR_LAST_DISMISSED_TIME: &str =
    "brave.psst.settings.infobar_last_dismissed_time";

/// حد ربط Chromium: `PrefRegistrySimple` بالدوال الثلاث التي
/// يستعملها `RegisterProfilePrefs` فقط، بأسماء الأصل.
pub trait PrefRegistrySimple {
    /// `RegisterBooleanPref(path, default_value)`.
    fn register_boolean_pref(&mut self, path: &str, default_value: bool);
    /// `RegisterIntegerPref(path, default_value)`.
    fn register_integer_pref(&mut self, path: &str, default_value: i32);
    /// `RegisterTimePref(path, default_value)`.
    fn register_time_pref(&mut self, path: &str, default_value: Time);
}

/// حد ربط Chromium: `PrefService` بالدوال التي يستعملها مكوّن
/// psst فقط، بأسماء الأصل.
pub trait PrefService {
    /// `GetBoolean(path)`.
    fn get_boolean(&self, path: &str) -> bool;
    /// `SetBoolean(path, value)`.
    fn set_boolean(&mut self, path: &str, value: bool);
    /// `GetTime(path)`.
    fn get_time(&self, path: &str) -> Time;
    /// `SetTime(path, value)`.
    fn set_time(&mut self, path: &str, value: Time);
}

/// `RegisterProfilePrefs(PrefRegistrySimple* registry)` في
/// `pref_names.cc` بنفس الترتيب والافتراضيات: boolean `true`،
/// integer `0`، integer `0`، boolean `true`، time `base::Time()`
/// الفارغة.
pub fn register_profile_prefs(registry: &mut dyn PrefRegistrySimple) {
    registry.register_boolean_pref(K_PSST_ENABLED, true);
    registry.register_integer_pref(K_PSST_INFOBAR_SHOWN_COUNTER, 0);
    registry.register_integer_pref(K_PSST_INFOBAR_DECLINE_COUNTER, 0);
    registry.register_boolean_pref(K_PSST_INFOBAR_ENABLED, true);
    registry.register_time_pref(K_PSST_INFOBAR_LAST_DISMISSED_TIME, Time::NULL);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct RecordingRegistry {
        calls: Vec<String>,
    }

    impl PrefRegistrySimple for RecordingRegistry {
        fn register_boolean_pref(&mut self, path: &str, default_value: bool) {
            self.calls.push(format!("bool {path} {default_value}"));
        }
        fn register_integer_pref(&mut self, path: &str, default_value: i32) {
            self.calls.push(format!("int {path} {default_value}"));
        }
        fn register_time_pref(&mut self, path: &str, default_value: Time) {
            self.calls
                .push(format!("time {path} null={}", default_value.is_null()));
        }
    }

    /// لا اختبار أصلي؛ ترتيب التسجيل والافتراضيات كما `pref_names.cc`.
    #[test]
    fn register_profile_prefs_order_and_defaults() {
        let mut registry = RecordingRegistry::default();
        register_profile_prefs(&mut registry);
        assert_eq!(
            registry.calls,
            vec![
                "bool brave.psst.settings.enable_psst true",
                "int brave.psst.settings.infobar_shown_counter 0",
                "int brave.psst.settings.infobar_decline_counter 0",
                "bool brave.psst.settings.infobar_enabled true",
                "time brave.psst.settings.infobar_last_dismissed_time null=true",
            ]
        );
    }
}
