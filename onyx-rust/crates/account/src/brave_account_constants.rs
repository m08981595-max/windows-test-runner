/* Copyright (c) 2026 The Brave Authors. All rights reserved.
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this file,
 * You can obtain one at https://mozilla.org/MPL/2.0/. */

//! ثوابت Brave Account — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملف: `components/brave_account/brave_account_constants.h`.
//!
//! لا اختبار أصلي لهذه الوحدة في اللقطة؛ اختبار أسفل
//! الملف من عندنا على القيمة كما هي.

// Path the Brave Account WebUI serves the Settings rows at. Only used on
// Android/iOS, where Settings is native.
/// يقابل `kSettingsPath` في `brave_account`.
pub const K_SETTINGS_PATH: &str = "settings";

#[cfg(test)]
mod tests {
    use super::*;

    /// لا اختبار أصلي؛ اختبارنا على القيمة كما هي.
    #[test]
    fn settings_path_value() {
        assert_eq!(K_SETTINGS_PATH, "settings");
    }
}
