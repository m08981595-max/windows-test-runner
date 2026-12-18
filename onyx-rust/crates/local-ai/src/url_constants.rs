// Copyright (c) 2026 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! ثوابت URL لمكوّن local_ai — ترجمة حرفية إلى Rust من brave-core
//! (MPL 2.0)، commit `94b90e57081f23ad4fed2e803cd5f06a5708a85b`
//! (1.104.1)، الملف: `components/local_ai/core/url_constants.h`
//! كاملًا (ثابتان). لا اختبار أصلي لهذه الوحدة؛ استعمالها مختبر
//! في `no_network_connection_allowlist_throttle` كما في الأصل.

/// `kOnDeviceSpeechRecognitionWorkerHost`: عامل معزول cross-origin
/// يستضيف باك إند التعرف على الكلام Nemotron 0.6B عبر
/// onnxruntime-web (ORT-Web)، على origin خاص به حتى تبقى عزلة
/// COOP/COEP التي يحتاجها ORT-Web لـWASM متعدد الخيوط محصورة فيه.
pub const ON_DEVICE_SPEECH_RECOGNITION_WORKER_HOST: &str = "on-device-speech-recognition-worker";

/// `kOnDeviceSpeechRecognitionWorkerURL`.
pub const ON_DEVICE_SPEECH_RECOGNITION_WORKER_URL: &str =
    "chrome-untrusted://on-device-speech-recognition-worker/";

#[cfg(test)]
mod tests {
    use super::*;

    /// لا اختبار أصلي؛ اتساق الثابتين كما يقرأهما الأصل (الـhost
    /// داخل الـURL بنفس الإملاء).
    #[test]
    fn worker_url_contains_worker_host() {
        assert_eq!(
            ON_DEVICE_SPEECH_RECOGNITION_WORKER_URL,
            format!(
                "chrome-untrusted://{}/",
                ON_DEVICE_SPEECH_RECOGNITION_WORKER_HOST
            )
        );
    }
}
