// Copyright (c) 2020 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at http://mozilla.org/MPL/2.0/.

//! أسماء prefs مكوّن Tor وثوابت البروفايل وخطة تسجيل الـprefs —
//! ترجمة حرفية إلى Rust من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)، الملفات:
//! - `components/tor/pref_names.h` (أسماء الـprefs الستة)
//! - `components/tor/tor_constants.h` (`kTorProfileDir` المهجور
//!   و`kTorProfileID`)
//! - `components/tor/tor_profile_service.cc` (تسجيل الـprefs
//!   بترتيب الأصل وافتراضياته، والـpref المهجور ومسحه في
//!   الترحيل؛ جسم الخدمة نفسه في `tor_profile_service_impl.cc`
//!   لم يُترجم بعد)
//!
//! حد الربط: `PrefRegistrySimple`/`PrefService` من Chromium يبقى
//! تحت كما هو (SPEC-AR.md بند 14)؛ هنا خطة التسجيل كبيانات
//! ثابتة بترتيب استدعاءات الأصل، وحد الربط هو من ينفّذها على
//! السجل الحقيقي. افتراضي pref الوقت في الأصل `base::Time()`
//! (وقت فارغ null، لا Unix epoch — تصحيح مراجعة مستقلة)
//! ويُمثَّل هنا بنوع التسجيل نفسه بلا قيمة مخترعة.

/// `tor::prefs::kTorDisabled` في الأصل.
pub const TOR_DISABLED: &str = "tor.tor_disabled";
/// `tor::prefs::kBridgesConfig` في الأصل.
pub const BRIDGES_CONFIG: &str = "tor.bridges";
/// `tor::prefs::kBuiltinBridgesRequestTime` في الأصل.
pub const BUILTIN_BRIDGES_REQUEST_TIME: &str = "tor.builtin_bridges_request_time";
/// `tor::prefs::kCustomProxyAddress` في الأصل: عنوان IP لبروكسي
/// Tor SOCKS الخاص بالمستخدم، تستعمله نوافذ Tor بدل عملية Tor
/// المضمّنة؛ العنوان الفارغ يعني Tor المضمّن (تعليق الأصل).
pub const CUSTOM_PROXY_ADDRESS: &str = "tor.custom_proxy.address";
/// `tor::prefs::kCustomProxyPort` في الأصل.
pub const CUSTOM_PROXY_PORT: &str = "tor.custom_proxy.port";
/// `tor::prefs::kAutoOnionRedirect` في الأصل: فتح موقع onion
/// المتاح أو نطاق .onion تلقائيًا في نافذة Tor (تعليق الأصل).
/// اكتشاف موثق: في الشجرة المبحوثة (`components/` و`browser/`
/// بـC++/TypeScript) لا قارئ لهذا الـpref سوى تسجيله وإعلانه؛
/// يُترجم كما هو ولا يُحذف من عندنا.
pub const AUTO_ONION_REDIRECT: &str = "tor.auto_onion_location";

/// `tor::kTorProfileDir` في الأصل، معلَّم «Deprecated» هناك
/// ويبقى لترحيل البروفايل القديم (انظر
/// `tor_utils::migrate_last_used_profile_decision`).
pub const TOR_PROFILE_DIR: &str = "Tor Profile";
/// `tor::kTorProfileID` في الأصل.
pub const TOR_PROFILE_ID: &str = "Tor::Profile";

/// الـpref المهجور في anonymous namespace داخل
/// `tor_profile_service.cc`: «Restricted .onion requests to Tor
/// windows. Removed 10/2026» (تعليق الأصل حرفيًا).
pub const OBSOLETE_ONION_ONLY_IN_TOR_WINDOWS: &str = "tor.onion_only_in_tor_windows";

/// تسجيل pref واحد كما يستدعيه الأصل على `PrefRegistrySimple`،
/// بالنوع والافتراضي نفسيهما. `Time` افتراضيه `base::Time()`
/// كما في الأصل، و`Dictionary` بلا افتراضي صريح كما في الأصل.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PrefRegistration {
    Boolean {
        name: &'static str,
        default: bool,
    },
    Dictionary {
        name: &'static str,
    },
    Time {
        name: &'static str,
    },
    String {
        name: &'static str,
        default: &'static str,
    },
    Integer {
        name: &'static str,
        default: i32,
    },
}

/// خطة `TorProfileService::RegisterLocalStatePrefs` بترتيب
/// استدعاءات الأصل حرفيًا.
pub const LOCAL_STATE_PREF_REGISTRATIONS: &[PrefRegistration] = &[
    PrefRegistration::Boolean {
        name: TOR_DISABLED,
        default: false,
    },
    PrefRegistration::Dictionary {
        name: BRIDGES_CONFIG,
    },
    PrefRegistration::Time {
        name: BUILTIN_BRIDGES_REQUEST_TIME,
    },
    PrefRegistration::String {
        name: CUSTOM_PROXY_ADDRESS,
        default: "",
    },
    PrefRegistration::Integer {
        name: CUSTOM_PROXY_PORT,
        default: 0,
    },
];

/// خطة `TorProfileService::RegisterProfilePrefs` كما في الأصل.
pub const PROFILE_PREF_REGISTRATIONS: &[PrefRegistration] = &[PrefRegistration::Boolean {
    name: AUTO_ONION_REDIRECT,
    default: false,
}];

/// خطة `TorProfileService::RegisterProfilePrefsForMigration`
/// كما في الأصل (تعليقه: «Added 10/2026»).
pub const PROFILE_PREF_REGISTRATIONS_FOR_MIGRATION: &[PrefRegistration] =
    &[PrefRegistration::Boolean {
        name: OBSOLETE_ONION_ONLY_IN_TOR_WINDOWS,
        default: true,
    }];

/// ما يمسحه `TorProfileService::MigrateObsoleteProfilePrefs`
/// بـ`ClearPref`، بترتيب الأصل (عنصر واحد).
pub const MIGRATE_OBSOLETE_PROFILE_PREFS_CLEAR: &[&str] = &[OBSOLETE_ONION_ONLY_IN_TOR_WINDOWS];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pref_names_are_literal() {
        assert_eq!(TOR_DISABLED, "tor.tor_disabled");
        assert_eq!(BRIDGES_CONFIG, "tor.bridges");
        assert_eq!(
            BUILTIN_BRIDGES_REQUEST_TIME,
            "tor.builtin_bridges_request_time"
        );
        assert_eq!(CUSTOM_PROXY_ADDRESS, "tor.custom_proxy.address");
        assert_eq!(CUSTOM_PROXY_PORT, "tor.custom_proxy.port");
        assert_eq!(AUTO_ONION_REDIRECT, "tor.auto_onion_location");
        assert_eq!(TOR_PROFILE_DIR, "Tor Profile");
        assert_eq!(TOR_PROFILE_ID, "Tor::Profile");
        assert_eq!(
            OBSOLETE_ONION_ONLY_IN_TOR_WINDOWS,
            "tor.onion_only_in_tor_windows"
        );
    }

    #[test]
    fn registration_plans_match_original_order_and_defaults() {
        assert_eq!(LOCAL_STATE_PREF_REGISTRATIONS.len(), 5);
        assert_eq!(
            LOCAL_STATE_PREF_REGISTRATIONS[0],
            PrefRegistration::Boolean {
                name: "tor.tor_disabled",
                default: false
            }
        );
        assert_eq!(
            LOCAL_STATE_PREF_REGISTRATIONS[4],
            PrefRegistration::Integer {
                name: "tor.custom_proxy.port",
                default: 0
            }
        );
        assert_eq!(PROFILE_PREF_REGISTRATIONS.len(), 1);
        assert_eq!(
            PROFILE_PREF_REGISTRATIONS_FOR_MIGRATION[0],
            PrefRegistration::Boolean {
                name: "tor.onion_only_in_tor_windows",
                default: true
            }
        );
        assert_eq!(
            MIGRATE_OBSOLETE_PROFILE_PREFS_CLEAR,
            &["tor.onion_only_in_tor_windows"]
        );
    }
}
