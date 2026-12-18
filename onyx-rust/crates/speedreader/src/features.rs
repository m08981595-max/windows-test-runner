// Copyright (c) 2020 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Features خاصة بـSpeedreader — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفات:
//! - `components/speedreader/common/features.h`
//! - `components/speedreader/common/features.cc`
//!
//! لا اختبار أصلي لهذه الوحدة في اللقطة؛ اختبارات أسفل الملف
//! من عندنا على الاسم والافتراضيات كما هي.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `base::FeatureList` و`BASE_FEATURE` و`base::FeatureParam`
//!   (Chromium، ليست في اللقطة): القيم الحالية (field trials
//!   وتجاوزات سطر الأوامر) لا تُقرأ هنا؛ المترجم هو التعريف
//!   والبارامترات الأربعة بأسمائها وافتراضياتها فقط، والقيمة
//!   الحالية تصل كمدخل عند حد الربط.
//! - شرط التفعيل وقت البناء `enable_speedreader`
//!   (`common/buildflags/buildflags.gni`: `!is_ios &&
//!   !is_android && !is_brave_origin_branded`) ليس في هذين
//!   الملفين؛ يُسجَّل في وثيقة الموجة ولا يُنفَّذ هنا.

/// اسم `kSpeedreaderFeature` الصريح في `features.cc`.
pub const SPEEDREADER_FEATURE_NAME: &str = "Speedreader";

/// افتراضية `kSpeedreaderFeature`:
/// `base::FEATURE_ENABLED_BY_DEFAULT`.
pub const SPEEDREADER_FEATURE_ENABLED_BY_DEFAULT: bool = true;

/// اسم بارامتر `kSpeedreaderMinOutLengthParam`.
pub const SPEEDREADER_MIN_OUT_LENGTH_PARAM_NAME: &str = "min_out_length";
/// افتراضية `kSpeedreaderMinOutLengthParam`.
pub const SPEEDREADER_MIN_OUT_LENGTH_PARAM_DEFAULT: i32 = 1000;

/// اسم بارامتر `kSpeedreaderTTS`.
pub const SPEEDREADER_TTS_PARAM_NAME: &str = "tts";
/// افتراضية `kSpeedreaderTTS`.
pub const SPEEDREADER_TTS_PARAM_DEFAULT: bool = true;

/// اسم بارامتر `kSpeedreaderDebugView`.
pub const SPEEDREADER_DEBUG_VIEW_PARAM_NAME: &str = "debug_view";
/// افتراضية `kSpeedreaderDebugView`.
pub const SPEEDREADER_DEBUG_VIEW_PARAM_DEFAULT: bool = false;

/// اسم بارامتر `kSpeedreaderExplicitPref`.
pub const SPEEDREADER_EXPLICIT_PREF_PARAM_NAME: &str = "explicit_pref";
/// افتراضية `kSpeedreaderExplicitPref`.
pub const SPEEDREADER_EXPLICIT_PREF_PARAM_DEFAULT: bool = true;

/// بارامترات `kSpeedreaderFeature` الأربعة بترتيب `features.cc`
/// نفسه. الحقول قيم افتراضية لا قيم حالية؛ القيمة الحالية عند
/// حد `FeatureList`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SpeedreaderFeatureParams {
    /// `kSpeedreaderMinOutLengthParam` (`"min_out_length"`).
    pub min_out_length: i32,
    /// `kSpeedreaderTTS` (`"tts"`).
    pub tts: bool,
    /// `kSpeedreaderDebugView` (`"debug_view"`).
    pub debug_view: bool,
    /// `kSpeedreaderExplicitPref` (`"explicit_pref"`).
    pub explicit_pref: bool,
}

impl SpeedreaderFeatureParams {
    /// الافتراضيات كما في `features.cc` حرفيًا.
    pub const fn defaults() -> Self {
        SpeedreaderFeatureParams {
            min_out_length: SPEEDREADER_MIN_OUT_LENGTH_PARAM_DEFAULT,
            tts: SPEEDREADER_TTS_PARAM_DEFAULT,
            debug_view: SPEEDREADER_DEBUG_VIEW_PARAM_DEFAULT,
            explicit_pref: SPEEDREADER_EXPLICIT_PREF_PARAM_DEFAULT,
        }
    }
}

impl Default for SpeedreaderFeatureParams {
    fn default() -> Self {
        Self::defaults()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// لا اختبار أصلي؛ اختبارنا على افتراضيات الأصل.
    #[test]
    fn feature_and_param_defaults() {
        assert_eq!(SPEEDREADER_FEATURE_NAME, "Speedreader");
        const { assert!(SPEEDREADER_FEATURE_ENABLED_BY_DEFAULT) };
        let params = SpeedreaderFeatureParams::defaults();
        assert_eq!(params.min_out_length, 1000);
        assert!(params.tts);
        assert!(!params.debug_view);
        assert!(params.explicit_pref);
        assert_eq!(SPEEDREADER_MIN_OUT_LENGTH_PARAM_NAME, "min_out_length");
        assert_eq!(SPEEDREADER_TTS_PARAM_NAME, "tts");
        assert_eq!(SPEEDREADER_DEBUG_VIEW_PARAM_NAME, "debug_view");
        assert_eq!(SPEEDREADER_EXPLICIT_PREF_PARAM_NAME, "explicit_pref");
    }
}
