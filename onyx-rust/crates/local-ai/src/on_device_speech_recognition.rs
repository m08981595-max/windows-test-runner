// Copyright (c) 2026 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! أنواع `on_device_speech_recognition.mojom` — ترجمة حرفية إلى
//! Rust من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)، الملف:
//! `components/local_ai/core/on_device_speech_recognition.mojom`
//! (`module local_ai.mojom`).
//!
//! المترجم هنا: `enum OnDeviceSpeechModel` بقيمتيه، وحقول
//! `struct OrtModelFiles` بترتيبها. غير المترجم صراحة (عيب
//! LOCALAI-02): واجهات mojo الثلاث `SpeechRecognitionFactory`
//! (`Init`/`CreateAsrStream`) و`SpeechRecognitionFactoryHost`
//! (`RegisterFactory`) و`AsrSession` (`Start`)، وأنواع حمولتها من
//! `services/on_device_model/public/mojom/on_device_model.mojom`
//! (`AsrStreamOptions`/`AsrStreamInput`/`AsrStreamResponder`)،
//! ونقل mojo نفسه وربط JS (`speech_recognition_mojom` في
//! `core/BUILD.gn` بـ`generate_legacy_js_bindings` و
//! `webui_module_path = "/"`). لا تنفيذ مخترع لها.
//!
//! `BigBuffer` حد ربط باسم الأصل (`mojo_base.mojom.BigBuffer` من
//! `mojo/public/mojom/base/big_buffer.mojom`): في الأصل تخزين
//! ذاكرة مشتركة للملفات >64KB (انظر `ReadFileToBigBuffer` في
//! `utils.h`)؛ هنا بايتات مملوكة فقط، والذاكرة المشتركة جزء من
//! عيب LOCALAI-02/09.

/// `mojo_base.mojom.BigBuffer` — حد ربط (انظر رأس الملف).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BigBuffer(pub Vec<u8>);

/// `enum OnDeviceSpeechModel` في الـmojom: نماذج التعرف على الكلام
/// على الجهاز. C++ يستعمله `local_ai::OnDeviceSpeechModel`، و
/// `prefs::kOnDeviceSpeechModel` يخزن هذه القيم وصفحة الإعدادات
/// تستعملها، فلا تتغير؛ الـpref يخزن 0 حين لا نموذج مفعّلًا.
///
/// التمثيل غلاف حول القيمة التحتية لا `enum` Rust مغلق، لأن
/// `enum class` في C++ يقبل قيمًا مصبوبة (`static_cast`) لا يقابلها
/// أي نموذج، ومواضع `NOTREACHED()` في الأصل
/// (`OnDeviceSpeechModelServesLocale` و`GetModelDirName` و
/// `GetDirs` و`GetComponentConfig` و`GetRegistrar`) هي حارسها
/// الوحيد؛ إغلاق النوع كان سيخفي تلك الفروع ويمنع اختبار إيقافها
/// الفوري (SPEC بندا 19/20). القيمتان الصالحتان فقط هما الثابتان
/// أدناه، وكل موضع يقرأ قيمة غيرهما يتصرف كما الأصل حرفيًا:
/// إيقاف فوري حيث `NOTREACHED`، و`nullopt` حيث يعالجها الأصل
/// (`GetEnabledOnDeviceSpeechModel`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct OnDeviceSpeechModel(pub i32);

impl OnDeviceSpeechModel {
    /// `kEnglish = 1` في الـmojom.
    pub const K_ENGLISH: Self = Self(1);
    /// `kMultilingual = 2` في الـmojom.
    pub const K_MULTILINGUAL: Self = Self(2);

    /// القيمة التحتية كما يخزنها `prefs::kOnDeviceSpeechModel`
    /// (`std::to_underlying` في `EnableOnDeviceSpeechModel`).
    pub const fn underlying(self) -> i32 {
        self.0
    }
}

/// `struct OrtModelFiles` في الـmojom: ملفات مصاحبة زائد أوزان
/// النموذج لباك إند Nemotron 0.6B عبر onnxruntime-web (ORT-Web).
/// الرسوم الصغيرة والتوكنات وبنك المرشحات وكتلتا الأوزان الخارجية
/// (`.onnx.data`) تصل كلها في نداء `Init` الواحد، والعامل يبني
/// جلسات الاستدلال من هذه البايتات مباشرة. صيغة `.onnx` +
/// `.onnx.data` (بيانات خارجية) وحدها مدعومة لأنها تتيح لـORT-Web
/// الإشارة للأوزان في مكانها بدل نسخة إضافية في ذاكرة WASM، فملفا
/// الأوزان الجانبيان مطلوبان لا اختياريان. الحقول بترتيب الأصل.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OrtModelFiles {
    /// `encoder`: رسم `encoder.onnx`.
    pub encoder: BigBuffer,
    /// `encoder_data`: أوزان `encoder.onnx.data`.
    pub encoder_data: BigBuffer,
    /// `decoder`: رسم `decoder_joint.onnx`.
    pub decoder: BigBuffer,
    /// `decoder_data`: أوزان `decoder_joint.onnx.data`.
    pub decoder_data: BigBuffer,
    /// `tokens`: ملف `tokens.txt`.
    pub tokens: BigBuffer,
    /// `mel_filters`: ملف `filterbank.bin` (128-mel).
    pub mel_filters: BigBuffer,
    /// `model`: نموذج هذه الملفات. النموذج متعدد اللغات ينسخ
    /// en-US أيضًا بموجّه خاص به، فلغة البث لا تخبر العامل أي
    /// نموذج يحمل.
    pub model: OnDeviceSpeechModel,
}

impl Default for OnDeviceSpeechModel {
    /// قيمة الـmojom الافتراضية لأول قيمة في الـenum هي `kEnglish`
    /// في كود mojo المولّد؛ تُستعمل هنا فقط لأن `OrtModelFiles`
    /// يحتاج `Default` في Rust، ولا قرار في المكوّن يقرأها.
    fn default() -> Self {
        Self::K_ENGLISH
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// لا اختبار أصلي لهذا الملف؛ القيمتان كما في الـmojom حرفيًا
    /// (لا تتغيران: الـpref وصفحة الإعدادات يعتمدان عليهما).
    #[test]
    fn model_values_match_mojom() {
        assert_eq!(OnDeviceSpeechModel::K_ENGLISH.underlying(), 1);
        assert_eq!(OnDeviceSpeechModel::K_MULTILINGUAL.underlying(), 2);
        assert_ne!(
            OnDeviceSpeechModel::K_ENGLISH,
            OnDeviceSpeechModel::K_MULTILINGUAL
        );
    }
}
