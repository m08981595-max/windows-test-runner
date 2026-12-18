// Copyright (c) 2025 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! Features مكوّن local_ai — ترجمة حرفية إلى Rust من brave-core
//! (MPL 2.0)، commit `94b90e57081f23ad4fed2e803cd5f06a5708a85b`
//! (1.104.1)، الملفات:
//! - `components/local_ai/core/features.h`
//! - `components/local_ai/core/features.cc`
//!
//! الأصل تعريفان فقط بـ`BASE_FEATURE` بلا اسم صريح ولا بارامترات،
//! كلاهما `base::FEATURE_DISABLED_BY_DEFAULT`. اسم الـfeature
//! المشتق من المعرف عمل ماكرو Chromium (`base/feature_list.h`)
//! وليس في اللقطة، فلا يُدّعى هنا؛ المترجم هو المعرف والافتراضية
//! وترتيبهما وتعليق الثاني. القيمة الحالية (field trials وتجاوزات
//! سطر الأوامر عبر `base::FeatureList::IsEnabled`) حد ربط Chromium
//! تصل كمدخل `bool` عند مواضع القرار في `utils` ومسجّلات
//! المكونات (عيب LOCALAI-05). لا اختبار أصلي لهذه الوحدة.

/// `kBraveOnDeviceSpeechRecognition` في `features.cc`:
/// `base::FEATURE_DISABLED_BY_DEFAULT`.
pub const BRAVE_ON_DEVICE_SPEECH_RECOGNITION_ENABLED_BY_DEFAULT: bool = false;

/// `kBraveOnDeviceSpeechMultilingual` في `features.cc`:
/// `base::FEATURE_DISABLED_BY_DEFAULT`. تعليق الأصل: يخدم لغات غير
/// الإنجليزية بالنموذج متعدد اللغات، ولا يعمل إلا مع تفعيل
/// `kBraveOnDeviceSpeechRecognition`.
pub const BRAVE_ON_DEVICE_SPEECH_MULTILINGUAL_ENABLED_BY_DEFAULT: bool = false;

#[cfg(test)]
mod tests {
    use super::*;

    /// لا اختبار أصلي؛ اختبارنا على الافتراضيتين كما في الأصل.
    #[test]
    fn both_features_disabled_by_default() {
        const { assert!(!BRAVE_ON_DEVICE_SPEECH_RECOGNITION_ENABLED_BY_DEFAULT) };
        const { assert!(!BRAVE_ON_DEVICE_SPEECH_MULTILINGUAL_ENABLED_BY_DEFAULT) };
    }
}
