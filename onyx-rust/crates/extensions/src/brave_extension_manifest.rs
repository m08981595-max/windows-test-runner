// Copyright (c) 2019 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! مانيفست إضافة Brave المدمجة — ترجمة حرفية إلى Rust
//! من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملف:
//! - `components/brave_extension/extension/brave_extension/manifest.json`
//!
//! القيم والترتيب كما في JSON الأصل. `name` في الأصل
//! `"Brave"` محفوظ هنا كقيمة مرجعية للمطابقة؛ اسم
//! المنتج عند التغليف اسمنا ONYX RUST وفق SPEC-AR.md
//! بند 2، وتغييره قرار تغليف لا ترجمة صامتة (عيب مسجل
//! في وثيقة الموجة). كذلك `key` مفتاح عام يحدد معرّف
//! الإضافة `mnojpmjdmbbfmejpflffifhffcmidifd`؛ مفتاح
//! توقيعنا عند التغليف قرار لاحق لا يُخترع هنا.
//!
//! ## ما لم يُترجم من هذا المكوّن (عيوب صريحة)
//! - كود الإضافة نفسه TypeScript (`background.ts` و
//!   `webstore.ts` و`background/`) وملفات `_locales`
//!   والأيقونات و`resources.grd` وBUILD: قدرات قائمة
//!   لم تُترجم بعد، في وثيقة الموجة.

/// `"version"`.
pub const VERSION: &str = "1.0.0";
/// `"name"` كما في الأصل (انظر رأس الوحدة).
pub const NAME: &str = "Brave";
/// `"manifest_version"`.
pub const MANIFEST_VERSION: u32 = 2;
/// `"description"`.
pub const DESCRIPTION: &str = "__MSG_appName__";
/// `"default_locale"`.
pub const DEFAULT_LOCALE: &str = "en_US";

/// `"icons"` بترتيب الأصل: (الحجم، المسار).
pub const ICONS: [(&str, &str); 6] = [
    ("16", "assets/img/icon-16.png"),
    ("32", "assets/img/icon-32.png"),
    ("48", "assets/img/icon-48.png"),
    ("64", "assets/img/icon-64.png"),
    ("128", "assets/img/icon-128.png"),
    ("256", "assets/img/icon-256.png"),
];

/// `"MAYBE_background"."scripts"`.
pub const MAYBE_BACKGROUND_SCRIPTS: [&str; 1] = ["out/brave_extension_background.bundle.js"];
/// `"MAYBE_background"."persistent"`.
pub const MAYBE_BACKGROUND_PERSISTENT: bool = true;

/// `"content_scripts"[0]."matches"` بترتيب الأصل.
pub const CONTENT_SCRIPT_MATCHES: [&str; 2] = [
    "https://chrome.google.com/webstore/*",
    "https://chromewebstore.google.com/*",
];
/// `"content_scripts"[0]."js"`.
pub const CONTENT_SCRIPT_JS: [&str; 1] = ["out/webstore.bundle.js"];
/// `"content_scripts"[0]."run_at"`.
pub const CONTENT_SCRIPT_RUN_AT: &str = "document_start";
/// `"content_scripts"[0]."all_frames"`.
pub const CONTENT_SCRIPT_ALL_FRAMES: bool = true;

/// `"permissions"` الثماني عشرة بترتيب الأصل حرفيًا.
pub const PERMISSIONS: [&str; 18] = [
    "activeTab",
    "alarms",
    "contentSettings",
    "contextMenus",
    "cookies",
    "history",
    "management",
    "settingsPrivate",
    "storage",
    "tabs",
    "webNavigation",
    "webRequest",
    "*://*/*",
    "chrome://favicon/*",
    "webDiscovery",
    "webRequestBlocking",
    "unlimitedStorage",
    "<all_urls>",
];

/// `"content_security_policy"` حرفيًا.
pub const CONTENT_SECURITY_POLICY: &str = "default-src 'self'; font-src 'self' data:; script-src 'self' 'wasm-eval'; style-src 'unsafe-inline'; img-src 'self' data: chrome://favicon/; connect-src * data: blob: filesystem:;";

/// `"incognito"`.
pub const INCOGNITO: &str = "split";

/// `"key"` (المفتاح العام) حرفيًا كما في الأصل.
pub const KEY: &str = "MIIBIjANBgkqhkiG9w0BAQEFAAOCAQ8AMIIBCgKCAQEAupOLMy5Fd4dCSOtjcApsAQOnuBdTs+OvBVt/3P93noIrf068x0xXkvxbn+fpigcqfNamiJ5CjGyfx9zAIs7zcHwbxjOw0Uih4SllfgtK+svNTeE0r5atMWE0xR489BvsqNuPSxYJUmW28JqhaSZ4SabYrRx114KcU6ko7hkjyPkjQa3P+chStJjIKYgu5tWBiMJp5QVLelKoM+xkY6S7efvJ8AfajxCViLGyDQPDviGr2D0VvIBob0D1ZmAoTvYOWafcNCaqaejPDybFtuLFX3pZBqfyOCyyzGhucyCmfBXJALKbhjRAqN5glNsUmGhhPK87TuGATQfVuZtenMvXMQIDAQAB";

#[cfg(test)]
mod tests {
    use super::*;

    // لا اختبار أصلي للمانيفست؛ الاختبارات من عندنا على
    // القيم والترتيب بايتًا ببايت.

    #[test]
    fn scalar_fields_literal() {
        assert_eq!(VERSION, "1.0.0");
        assert_eq!(NAME, "Brave");
        assert_eq!(MANIFEST_VERSION, 2);
        assert_eq!(DESCRIPTION, "__MSG_appName__");
        assert_eq!(DEFAULT_LOCALE, "en_US");
        assert_eq!(INCOGNITO, "split");
        const { assert!(MAYBE_BACKGROUND_PERSISTENT) };
        const { assert!(CONTENT_SCRIPT_ALL_FRAMES) };
        assert_eq!(CONTENT_SCRIPT_RUN_AT, "document_start");
    }

    #[test]
    fn lists_literal_and_ordered() {
        assert_eq!(ICONS.len(), 6);
        assert_eq!(ICONS[0], ("16", "assets/img/icon-16.png"));
        assert_eq!(ICONS[5], ("256", "assets/img/icon-256.png"));
        assert_eq!(
            MAYBE_BACKGROUND_SCRIPTS,
            ["out/brave_extension_background.bundle.js"]
        );
        assert_eq!(
            CONTENT_SCRIPT_MATCHES,
            [
                "https://chrome.google.com/webstore/*",
                "https://chromewebstore.google.com/*"
            ]
        );
        assert_eq!(CONTENT_SCRIPT_JS, ["out/webstore.bundle.js"]);
        assert_eq!(PERMISSIONS.len(), 18);
        assert_eq!(PERMISSIONS[0], "activeTab");
        assert_eq!(PERMISSIONS[14], "webDiscovery");
        assert_eq!(PERMISSIONS[17], "<all_urls>");
    }

    #[test]
    fn csp_and_key_literal() {
        assert_eq!(
            CONTENT_SECURITY_POLICY,
            "default-src 'self'; font-src 'self' data:; script-src 'self' 'wasm-eval'; style-src 'unsafe-inline'; img-src 'self' data: chrome://favicon/; connect-src * data: blob: filesystem:;"
        );
        assert!(KEY.starts_with("MIIBIjANBgkqhkiG9w0BAQEFAAOCAQ8AMIIBCgKCAQEA"));
        assert!(KEY.ends_with("IDAQAB"));
        assert_eq!(KEY.len(), 392);
    }
}
