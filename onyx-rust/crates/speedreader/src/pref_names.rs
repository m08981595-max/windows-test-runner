/* Copyright (c) 2020 The Brave Authors. All rights reserved.
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at http://mozilla.org/MPL/2.0/. */

//! أسماء prefs خاصة بـSpeedreader — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملف: `components/speedreader/speedreader_pref_names.h`.
//!
//! الثوابت الـ13 كلها بترتيب الأصل وقيمها حرفيًا. لا اختبار
//! أصلي لهذه الوحدة في اللقطة؛ اختبار أسفل الملف من عندنا.
//! ملحوظة محفوظة كما في الأصل: تعليق الثابت الأول يقول إن
//! الترحيل إلى `kSpeedreaderPrefFeatureEnabled` بينما اسم
//! الثابت الفعلي في الملف نفسه `kSpeedreaderEnabled`؛ لم
//! يُصحَّح التعليق من عندنا.

/// Deprecated - migrated to kSpeedreaderPrefFeatureEnabled and
/// kSpeedreaderAllowedForAllReadableSites (08/2025)
/// java_cpp_string.py doesn't work when the variable is constexpr
/// (تعليق الأصل حرفيًا.)
pub const K_SPEEDREADER_PREF_ENABLED_DEPRECATED: &str = "brave.speedreader.enabled";

/// Set if Speedreader was enabled at least once
pub const K_SPEEDREADER_PREF_EVER_ENABLED: &str = "brave.speedreader.ever_enabled";

/// Number of times the user has toggled Speedreader
pub const K_SPEEDREADER_PREF_TOGGLE_COUNT: &str = "brave.speedreader.toggle_count";

/// Number of times the "Enable Speedreader" button was shown
/// automatically
pub const K_SPEEDREADER_PREF_PROMPT_COUNT: &str = "brave.speedreader.prompt_count";

/// The theme selected by the user. If it has a default value
/// then system theme should be used.
pub const K_SPEEDREADER_PREF_THEME: &str = "brave.speedreader.theme";

pub const K_SPEEDREADER_PREF_FONT_SIZE: &str = "brave.speedreader.font_size";

pub const K_SPEEDREADER_PREF_FONT_FAMILY: &str = "brave.speedreader.font_family";

pub const K_SPEEDREADER_PREF_COLUMN_WIDTH: &str = "brave.speedreader.column_width";

pub const K_SPEEDREADER_PREF_TTS_VOICE: &str = "brave.speedreader.tts_voice";

pub const K_SPEEDREADER_PREF_TTS_SPEED: &str = "brave.speedreader.tts_speed";

pub const K_SPEEDREADER_PAGE_VIEWS_STORAGE_PREF: &str = "brave.speedreader.page_views";

/// Top-level feature toggle for Speedreader (named
/// feature_enabled to distinguish from the legacy "enabled"
/// pref which actually controls all-sites behavior)
pub const K_SPEEDREADER_ENABLED: &str = "brave.speedreader.feature_enabled";

/// Whether Speedreader should be enabled for all sites
pub const K_SPEEDREADER_ALLOWED_FOR_ALL_READABLE_SITES: &str =
    "brave.speedreader.enabled_for_all_sites";

#[cfg(test)]
mod tests {
    use super::*;

    /// لا اختبار أصلي؛ اختبارنا على القيم بترتيب الأصل.
    #[test]
    fn pref_names_in_original_order() {
        let all = [
            K_SPEEDREADER_PREF_ENABLED_DEPRECATED,
            K_SPEEDREADER_PREF_EVER_ENABLED,
            K_SPEEDREADER_PREF_TOGGLE_COUNT,
            K_SPEEDREADER_PREF_PROMPT_COUNT,
            K_SPEEDREADER_PREF_THEME,
            K_SPEEDREADER_PREF_FONT_SIZE,
            K_SPEEDREADER_PREF_FONT_FAMILY,
            K_SPEEDREADER_PREF_COLUMN_WIDTH,
            K_SPEEDREADER_PREF_TTS_VOICE,
            K_SPEEDREADER_PREF_TTS_SPEED,
            K_SPEEDREADER_PAGE_VIEWS_STORAGE_PREF,
            K_SPEEDREADER_ENABLED,
            K_SPEEDREADER_ALLOWED_FOR_ALL_READABLE_SITES,
        ];
        assert_eq!(
            all,
            [
                "brave.speedreader.enabled",
                "brave.speedreader.ever_enabled",
                "brave.speedreader.toggle_count",
                "brave.speedreader.prompt_count",
                "brave.speedreader.theme",
                "brave.speedreader.font_size",
                "brave.speedreader.font_family",
                "brave.speedreader.column_width",
                "brave.speedreader.tts_voice",
                "brave.speedreader.tts_speed",
                "brave.speedreader.page_views",
                "brave.speedreader.feature_enabled",
                "brave.speedreader.enabled_for_all_sites",
            ]
        );
    }
}
