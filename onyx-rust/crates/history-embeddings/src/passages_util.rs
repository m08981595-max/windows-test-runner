// Copyright (c) 2026 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

// Based on Chromium code subject to the following license:
// Copyright 2024 The Chromium Authors
// Use of this source code is governed by a BSD-style license that can be
// found in the LICENSE file.

//! Passages util مكوّن history_embeddings — ترجمة حرفية إلى
//! Rust من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)، الملفات:
//! - `components/history_embeddings/core/passages_util.h`
//! - `components/history_embeddings/core/passages_util.cc`
//! - اختباره `core/passages_util_unittest.cc`
//!
//! المترجم حرفيًا: ترتيب الخطوات والفروع وقيم الفشل في
//! `PassagesProtoToBlob` (تسلسل، فارغ يرجع فارغًا، ضغط gzip،
//! تشفير، وكل فشل يرجع فارغًا) و`PassagesBlobToProto` (فارغ
//! يرجع لا شيء، فك تشفير، حارس حجم 16MB والذاكرة المتاحة، فك
//! ضغط، تحليل proto، وكل فشل يرجع لا شيء). حدود ربط بأسماء
//! الأصل: `Encryptor` و`GzipCompression` في `chromium_types`،
//! والذاكرة المتاحة مدخل لأن `base::SysInfo::
//! AmountOfAvailablePhysicalMemory` وفرع Fuchsia في Chromium
//! (عيب HEMB-06). لا مواضع إيقاف في الأصل هنا: كل الأخطاء
//! عادية معالجة بقيم مرجعة.

use crate::chromium_types::{Encryptor, GzipCompression};
use crate::proto::PassagesValue;

/// `kMaxUncompressedSize` في `PassagesBlobToProto`: ‏16 MB.
pub const MAX_UNCOMPRESSED_SIZE: u32 = 16 * 1024 * 1024;

/// `base::saturated_cast<uint32_t>` لبايتات الذاكرة المتاحة:
/// تشبع عند `u32::MAX` بدل الالتفاف.
pub fn saturated_cast_u32(value: u64) -> u32 {
    u32::try_from(value).unwrap_or(u32::MAX)
}

/// `PassagesProtoToBlob`: يضغط `passages_value` ويشفّره إلى
/// blob بايتات صالح لتخزين قاعدة البيانات. يرجع متجهًا فارغًا
/// عند الخطأ (تعليق الهيدر).
pub fn passages_proto_to_blob(
    passages_value: &PassagesValue,
    encryptor: &dyn Encryptor,
    compression: &dyn GzipCompression,
) -> Vec<u8> {
    // TODO الأصل (brave-browser#61789): مقاييس لتحديد هل يحتاج
    // تسلسلًا منفصلًا؛ العملية كلها لـ1.2MB تأخذ نحو 68ms على
    // سطح مكتب.
    let serialized_proto = passages_value.serialize_as_string();
    if serialized_proto.is_empty() {
        return Vec::new();
    }

    // zlib هنا لأنه مستعمل في Chromium كله ونسب ضغطه أفضل من
    // snappy، ويُتوقع أثر كبير في مساحة قرص المستخدم فالنسبة
    // الأعلى مهمة (تعليق الأصل).
    let Some(compressed_proto) = compression.gzip_compress(&serialized_proto) else {
        return Vec::new();
    };

    let Some(encrypted_compressed_proto) = encryptor.encrypt_string(&compressed_proto) else {
        return Vec::new();
    };

    encrypted_compressed_proto
}

/// `PassagesBlobToProto`: يفك تشفير `passages_blob` ثم ضغطه
/// إلى proto الأصلي. قد يفشل لمدخلات غير صالحة فيرجع لا شيء
/// (تعليق الهيدر). `available_physical_memory_bytes` مدخل حد
/// ربط مقابل `base::SysInfo::AmountOfAvailablePhysicalMemory
/// ().InBytes()`؛ على Fuchsia يمرر الربط قيمة تجعل الحد
/// `MAX_UNCOMPRESSED_SIZE` وحده كما فرع الأصل.
pub fn passages_blob_to_proto(
    passages_blob: &[u8],
    encryptor: &dyn Encryptor,
    compression: &dyn GzipCompression,
    available_physical_memory_bytes: u64,
) -> Option<PassagesValue> {
    if passages_blob.is_empty() {
        return None;
    }

    // TODO الأصل (brave-browser#61789): مقاييس لتحديد هل يحتاج
    // تسلسلًا منفصلًا.
    let compressed_proto = encryptor.decrypt_string(passages_blob)?;

    // لمنع انهيار نفاد ذاكرة من تذييل gzip تالف يخصص سلسلة
    // ضخمة، تحقق أن الحجم غير المضغوط معقول (16 MB). وهو ما
    // زال تخصيصًا مفردًا كبيرًا محتملًا فاحرس أيضًا بالذاكرة
    // المتاحة للأنظمة الداعمة؛ هكذا تتدهور قدرة الـfeature
    // برشاقة بدل انهيار المتصفح بنفاد ذاكرة (تعليق الأصل).
    let uncompressed_size = compression.get_uncompressed_size(&compressed_proto);
    let available_size = saturated_cast_u32(available_physical_memory_bytes);
    if uncompressed_size > MAX_UNCOMPRESSED_SIZE.min(available_size) {
        return None;
    }

    let serialized_proto = compression.gzip_uncompress(&compressed_proto)?;

    PassagesValue::parse_from_string(&serialized_proto)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    /// بديل اختبار لحدي التشفير والضغط: تحويل قابل للعكس
    /// بعلامة، يثبت ترتيب الخطوات وفروع الفشل دون ادعاء تشفير
    /// أو zlib حقيقيين (عيب HEMB-06). اختبار الأصل
    /// ProtoToBlobAndBack يستعمل مشفّر اختبار Chromium الحقيقي
    /// وضغطًا حقيقيًا على 50 مقطعًا عشوائيًا من Lorem ipsum؛
    /// المنعكس هنا هو بنية الاختبار وبياناته بقدر الحدين.
    struct FakeEncryptor {
        fail_encrypt: bool,
        fail_decrypt: bool,
    }

    impl Encryptor for FakeEncryptor {
        fn encrypt_string(&self, plaintext: &[u8]) -> Option<Vec<u8>> {
            if self.fail_encrypt {
                return None;
            }
            let mut out = vec![0xE1];
            out.extend(plaintext.iter().map(|b| b ^ 0x5A));
            Some(out)
        }

        fn decrypt_string(&self, ciphertext: &[u8]) -> Option<Vec<u8>> {
            if self.fail_decrypt || ciphertext.first() != Some(&0xE1) {
                return None;
            }
            Some(ciphertext[1..].iter().map(|b| b ^ 0x5A).collect())
        }
    }

    struct FakeCompression {
        fail_compress: bool,
        fail_uncompress: bool,
        uncompressed_size_override: Cell<Option<u32>>,
    }

    impl FakeCompression {
        fn new() -> Self {
            Self {
                fail_compress: false,
                fail_uncompress: false,
                uncompressed_size_override: Cell::new(None),
            }
        }
    }

    impl GzipCompression for FakeCompression {
        fn gzip_compress(&self, input: &[u8]) -> Option<Vec<u8>> {
            if self.fail_compress {
                return None;
            }
            let mut out = Vec::new();
            out.extend_from_slice(&(input.len() as u32).to_le_bytes());
            out.extend_from_slice(input);
            Some(out)
        }

        fn gzip_uncompress(&self, input: &[u8]) -> Option<Vec<u8>> {
            if self.fail_uncompress || input.len() < 4 {
                return None;
            }
            Some(input[4..].to_vec())
        }

        fn get_uncompressed_size(&self, compressed: &[u8]) -> u32 {
            if let Some(size) = self.uncompressed_size_override.get() {
                return size;
            }
            if compressed.len() < 4 {
                return 0;
            }
            u32::from_le_bytes([compressed[0], compressed[1], compressed[2], compressed[3]])
        }
    }

    fn encryptor() -> FakeEncryptor {
        FakeEncryptor {
            fail_encrypt: false,
            fail_decrypt: false,
        }
    }

    /// انعكاس ProtoToBlobAndBack: ‏50 مقطعًا، blob غير فارغ،
    /// وكل مقطع مستعاد كما هو بالترتيب. مقاطع الأصل عشوائية
    /// 200 كلمة من Lorem ipsum؛ هنا مقاطع حتمية بنفس العدد
    /// لأن العشوائية والمشفّر الحقيقي حدا ربط.
    #[test]
    fn proto_to_blob_and_back() {
        const PASSAGE_COUNT: usize = 50;
        let mut original_proto = PassagesValue::default();
        for i in 0..PASSAGE_COUNT {
            original_proto.add_passages(format!(
                "Lorem ipsum dolor sit amet passage {i} consectetur adipiscing elit"
            ));
        }
        assert_eq!(original_proto.passages_size(), PASSAGE_COUNT);

        let blob = passages_proto_to_blob(&original_proto, &encryptor(), &FakeCompression::new());
        assert!(!blob.is_empty());

        let read_proto = passages_blob_to_proto(
            &blob,
            &encryptor(),
            &FakeCompression::new(),
            u64::from(u32::MAX),
        );
        let read_proto = match read_proto {
            Some(proto) => proto,
            None => panic!("read_proto must have value"),
        };
        assert_eq!(read_proto.passages_size(), PASSAGE_COUNT);
        for i in 0..PASSAGE_COUNT {
            assert_eq!(read_proto.passages[i], original_proto.passages[i]);
        }
    }

    /// فروع الفشل العادية كلها بلا إيقاف كما الأصل.
    #[test]
    fn failure_branches_return_empty_or_none() {
        // proto فارغ يسلسل فارغًا فيرجع فارغًا قبل الضغط.
        assert!(passages_proto_to_blob(
            &PassagesValue::default(),
            &encryptor(),
            &FakeCompression::new()
        )
        .is_empty());

        let mut value = PassagesValue::default();
        value.add_passages("passage".to_string());

        let mut compression = FakeCompression::new();
        compression.fail_compress = true;
        assert!(passages_proto_to_blob(&value, &encryptor(), &compression).is_empty());

        let failing_encryptor = FakeEncryptor {
            fail_encrypt: true,
            fail_decrypt: false,
        };
        assert!(
            passages_proto_to_blob(&value, &failing_encryptor, &FakeCompression::new()).is_empty()
        );

        // blob فارغ، وفك تشفير فاشل، وفك ضغط فاشل: لا شيء.
        assert_eq!(
            passages_blob_to_proto(&[], &encryptor(), &FakeCompression::new(), u64::MAX),
            None
        );
        let blob = passages_proto_to_blob(&value, &encryptor(), &FakeCompression::new());
        let failing_decryptor = FakeEncryptor {
            fail_encrypt: false,
            fail_decrypt: true,
        };
        assert_eq!(
            passages_blob_to_proto(&blob, &failing_decryptor, &FakeCompression::new(), u64::MAX),
            None
        );
        let mut compression = FakeCompression::new();
        compression.fail_uncompress = true;
        assert_eq!(
            passages_blob_to_proto(&blob, &encryptor(), &compression, u64::MAX),
            None
        );
    }

    /// حارس الحجم: أكبر من min(16MB, المتاح) يرفض قبل فك
    /// الضغط، والمساواة تمر كما `>` في الأصل.
    #[test]
    fn uncompressed_size_guard() {
        let mut value = PassagesValue::default();
        value.add_passages("passage".to_string());
        let blob = passages_proto_to_blob(&value, &encryptor(), &FakeCompression::new());

        let compression = FakeCompression::new();
        compression
            .uncompressed_size_override
            .set(Some(MAX_UNCOMPRESSED_SIZE + 1));
        assert_eq!(
            passages_blob_to_proto(&blob, &encryptor(), &compression, u64::MAX),
            None
        );

        compression
            .uncompressed_size_override
            .set(Some(MAX_UNCOMPRESSED_SIZE));
        assert!(passages_blob_to_proto(&blob, &encryptor(), &compression, u64::MAX).is_some());

        // ذاكرة متاحة أصغر من الحجم ترفض ولو دون 16MB.
        compression.uncompressed_size_override.set(Some(1024));
        assert_eq!(
            passages_blob_to_proto(&blob, &encryptor(), &compression, 512),
            None
        );
        assert_eq!(saturated_cast_u32(u64::MAX), u32::MAX);
        assert_eq!(saturated_cast_u32(7), 7);
    }
}
