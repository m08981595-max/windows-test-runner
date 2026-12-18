// Copyright (c) 2026 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

// Based on Chromium code subject to the following license:
// Copyright 2024 The Chromium Authors
// Use of this source code is governed by a BSD-style license that can be
// found in the LICENSE file.

//! Proto مكوّن history_embeddings — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)، الملف:
//! - `components/history_embeddings/proto/history_embeddings.proto`
//!
//! المترجم: الرسائل الست بحقولها وأرقامها وأنواعها وترتيبها
//! (`syntax = "proto3"`، `option optimize_for = LITE_RUNTIME`،
//! `package history_embeddings.proto`)، وتسلسل/تحليل wire format
//! proto3 القياسي بقدر هذه الرسائل: الحقول المفردة ذات القيمة
//! الافتراضية لا تُكتب، و`repeated float` مدمجة packed كما
//! proto3، والتحليل يقبل packed وغير packed ويرفض البايتات
//! المبتورة وأنواع wire غير المعروفة والحقل الخاطئ النوع كما
//! يفشل `ParseFromString` في الأصل (يرجع خطأ لا إيقاف).
//! الكود المولّد من protoc (`history_embeddings.pb.h`) ليس في
//! اللقطة؛ سلوكياته الدقيقة خارج ما يثبّته المكوّن وبيانات
//! اختباره (حقول مجهولة تُحفظ، حدود حجم، UTF-8 صارم) عيب
//! HEMB-04. هنا الحقول المجهولة بكل أنواع wire المعروفة
//! (varint وfixed64 وlength-delimited وfixed32) تُتخطى ولا تُحفظ.

/// `PassagesValue.passages` رقم الحقل.
pub const PASSAGES_VALUE_PASSAGES_FIELD: u32 = 1;
/// `EmbeddingVector.floats` رقم الحقل.
pub const EMBEDDING_VECTOR_FLOATS_FIELD: u32 = 1;
/// `EmbeddingVector.passage_word_count` رقم الحقل.
pub const EMBEDDING_VECTOR_PASSAGE_WORD_COUNT_FIELD: u32 = 2;
/// `EmbeddingsValue.vectors` رقم الحقل.
pub const EMBEDDINGS_VALUE_VECTORS_FIELD: u32 = 1;
/// `WordMatchSearchParams.minimum_embedding_score` رقم الحقل.
pub const WORD_MATCH_SEARCH_PARAMS_MINIMUM_EMBEDDING_SCORE_FIELD: u32 = 1;
/// `WordMatchSearchParams.score_boost_factor` رقم الحقل.
pub const WORD_MATCH_SEARCH_PARAMS_SCORE_BOOST_FACTOR_FIELD: u32 = 2;
/// `WordMatchSearchParams.word_match_limit` رقم الحقل.
pub const WORD_MATCH_SEARCH_PARAMS_WORD_MATCH_LIMIT_FIELD: u32 = 3;
/// `WordMatchSearchParams.smoothing_factor` رقم الحقل.
pub const WORD_MATCH_SEARCH_PARAMS_SMOOTHING_FACTOR_FIELD: u32 = 4;
/// `WordMatchSearchParams.minimum_term_length` رقم الحقل.
pub const WORD_MATCH_SEARCH_PARAMS_MINIMUM_TERM_LENGTH_FIELD: u32 = 5;
/// `WordMatchSearchParams.max_term_count` رقم الحقل.
pub const WORD_MATCH_SEARCH_PARAMS_MAX_TERM_COUNT_FIELD: u32 = 6;
/// `WordMatchSearchParams.required_term_ratio` رقم الحقل.
pub const WORD_MATCH_SEARCH_PARAMS_REQUIRED_TERM_RATIO_FIELD: u32 = 7;
/// `WordMatchBoostTestCase.params` رقم الحقل.
pub const WORD_MATCH_BOOST_TEST_CASE_PARAMS_FIELD: u32 = 1;
/// `WordMatchBoostTestCase.query` رقم الحقل.
pub const WORD_MATCH_BOOST_TEST_CASE_QUERY_FIELD: u32 = 2;
/// `WordMatchBoostTestCase.passages` رقم الحقل.
pub const WORD_MATCH_BOOST_TEST_CASE_PASSAGES_FIELD: u32 = 3;
/// `WordMatchBoostTestCase.expected_score_boost` رقم الحقل.
pub const WORD_MATCH_BOOST_TEST_CASE_EXPECTED_SCORE_BOOST_FIELD: u32 = 4;
/// `WordMatchBoostTest.stop_words` رقم الحقل.
pub const WORD_MATCH_BOOST_TEST_STOP_WORDS_FIELD: u32 = 1;
/// `WordMatchBoostTest.cases` رقم الحقل.
pub const WORD_MATCH_BOOST_TEST_CASES_FIELD: u32 = 2;

/// `PassagesValue`: القيمة المعبأة التي تغلّف كل المقاطع.
/// المقاطع نص صريح؛ أي تشفير أو ضغط يطبق على رسالة proto
/// كلها لا على سلاسل المقاطع فرادى (تعليق الأصل).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PassagesValue {
    /// `repeated string passages = 1`.
    pub passages: Vec<String>,
}

impl PassagesValue {
    pub fn passages_size(&self) -> usize {
        self.passages.len()
    }

    pub fn add_passages(&mut self, passage: String) {
        self.passages.push(passage);
    }

    /// `SerializeAsString()`.
    pub fn serialize_as_string(&self) -> Vec<u8> {
        let mut out = Vec::new();
        for passage in &self.passages {
            write_length_delimited(&mut out, PASSAGES_VALUE_PASSAGES_FIELD, passage.as_bytes());
        }
        out
    }

    /// `ParseFromString()`: `None` عند الفشل كما `false` في
    /// الأصل.
    pub fn parse_from_string(bytes: &[u8]) -> Option<Self> {
        let mut value = Self::default();
        for field in read_fields(bytes)? {
            match field {
                Field::LengthDelimited(number, payload)
                    if number == PASSAGES_VALUE_PASSAGES_FIELD =>
                {
                    value.passages.push(parse_string(payload)?);
                }
                Field::LengthDelimited(_, _)
                | Field::Varint(_, _)
                | Field::Fixed32(_, _)
                | Field::Fixed64(_, _) => {}
            }
        }
        Some(value)
    }
}

/// `EmbeddingVector`: متجه تضمين واحد لمقطع واحد.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EmbeddingVector {
    /// `repeated float floats = 1`.
    pub floats: Vec<f32>,
    /// `uint32 passage_word_count = 2`: عدد كلمات مقطع المصدر
    /// لهذا التضمين، لازم لتجنب تحميل كل المقاطع وفك تشفيرها
    /// لبحث التضمينات (تعليق الأصل).
    pub passage_word_count: u32,
}

impl EmbeddingVector {
    fn serialize(&self) -> Vec<u8> {
        let mut out = Vec::new();
        if !self.floats.is_empty() {
            // proto3: repeated float مدمجة packed افتراضيًا.
            let mut packed = Vec::with_capacity(self.floats.len() * 4);
            for float in &self.floats {
                packed.extend_from_slice(&float.to_le_bytes());
            }
            write_length_delimited(&mut out, EMBEDDING_VECTOR_FLOATS_FIELD, &packed);
        }
        if self.passage_word_count != 0 {
            write_varint_field(
                &mut out,
                EMBEDDING_VECTOR_PASSAGE_WORD_COUNT_FIELD,
                u64::from(self.passage_word_count),
            );
        }
        out
    }

    fn parse(bytes: &[u8]) -> Option<Self> {
        let mut value = Self::default();
        for field in read_fields(bytes)? {
            match field {
                Field::LengthDelimited(number, payload)
                    if number == EMBEDDING_VECTOR_FLOATS_FIELD =>
                {
                    if payload.len() % 4 != 0 {
                        return None;
                    }
                    for chunk in payload.as_chunks::<4>().0 {
                        value.floats.push(f32::from_le_bytes(*chunk));
                    }
                }
                Field::Fixed32(number, bits) if number == EMBEDDING_VECTOR_FLOATS_FIELD => {
                    value.floats.push(f32::from_bits(bits));
                }
                Field::Varint(number, varint)
                    if number == EMBEDDING_VECTOR_PASSAGE_WORD_COUNT_FIELD =>
                {
                    value.passage_word_count = varint as u32;
                }
                Field::LengthDelimited(_, _)
                | Field::Varint(_, _)
                | Field::Fixed32(_, _)
                | Field::Fixed64(_, _) => {}
            }
        }
        Some(value)
    }
}

/// `EmbeddingsValue`: القيمة القابلة للتخزين المعبأة التي
/// تغلّف كل متجهات تضمين كل مقاطع مصدر واحد.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EmbeddingsValue {
    /// `repeated EmbeddingVector vectors = 1`.
    pub vectors: Vec<EmbeddingVector>,
}

impl EmbeddingsValue {
    /// `SerializeAsString()`.
    pub fn serialize_as_string(&self) -> Vec<u8> {
        let mut out = Vec::new();
        for vector in &self.vectors {
            write_length_delimited(
                &mut out,
                EMBEDDINGS_VALUE_VECTORS_FIELD,
                &vector.serialize(),
            );
        }
        out
    }

    /// `ParseFromArray()`: `None` عند الفشل كما `false` في
    /// الأصل.
    pub fn parse_from_array(bytes: &[u8]) -> Option<Self> {
        let mut value = Self::default();
        for field in read_fields(bytes)? {
            match field {
                Field::LengthDelimited(number, payload)
                    if number == EMBEDDINGS_VALUE_VECTORS_FIELD =>
                {
                    value.vectors.push(EmbeddingVector::parse(payload)?);
                }
                Field::LengthDelimited(_, _)
                | Field::Varint(_, _)
                | Field::Fixed32(_, _)
                | Field::Fixed64(_, _) => {}
            }
        }
        Some(value)
    }
}

/// `WordMatchSearchParams`: بارامترات قابلة للضبط لتعزيز مطابقة
/// الكلمات. لاحظ أن `word_match_limit` و`smoothing_factor` و
/// `minimum_term_length` من نوع `float` هنا بينما هي `size_t`
/// في `SearchParams`؛ التحويل عند الاستعمال كما في اختبار
/// الأصل.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WordMatchSearchParams {
    /// `float minimum_embedding_score = 1`.
    pub minimum_embedding_score: f32,
    /// `float score_boost_factor = 2`.
    pub score_boost_factor: f32,
    /// `float word_match_limit = 3`.
    pub word_match_limit: f32,
    /// `float smoothing_factor = 4`.
    pub smoothing_factor: f32,
    /// `float minimum_term_length = 5`.
    pub minimum_term_length: f32,
    /// `uint32 max_term_count = 6`.
    pub max_term_count: u32,
    /// `float required_term_ratio = 7`.
    pub required_term_ratio: f32,
}

impl WordMatchSearchParams {
    fn serialize(&self) -> Vec<u8> {
        let mut out = Vec::new();
        write_float_field(
            &mut out,
            WORD_MATCH_SEARCH_PARAMS_MINIMUM_EMBEDDING_SCORE_FIELD,
            self.minimum_embedding_score,
        );
        write_float_field(
            &mut out,
            WORD_MATCH_SEARCH_PARAMS_SCORE_BOOST_FACTOR_FIELD,
            self.score_boost_factor,
        );
        write_float_field(
            &mut out,
            WORD_MATCH_SEARCH_PARAMS_WORD_MATCH_LIMIT_FIELD,
            self.word_match_limit,
        );
        write_float_field(
            &mut out,
            WORD_MATCH_SEARCH_PARAMS_SMOOTHING_FACTOR_FIELD,
            self.smoothing_factor,
        );
        write_float_field(
            &mut out,
            WORD_MATCH_SEARCH_PARAMS_MINIMUM_TERM_LENGTH_FIELD,
            self.minimum_term_length,
        );
        if self.max_term_count != 0 {
            write_varint_field(
                &mut out,
                WORD_MATCH_SEARCH_PARAMS_MAX_TERM_COUNT_FIELD,
                u64::from(self.max_term_count),
            );
        }
        write_float_field(
            &mut out,
            WORD_MATCH_SEARCH_PARAMS_REQUIRED_TERM_RATIO_FIELD,
            self.required_term_ratio,
        );
        out
    }

    fn parse(bytes: &[u8]) -> Option<Self> {
        let mut value = Self::default();
        for field in read_fields(bytes)? {
            match field {
                Field::Fixed32(number, bits) => {
                    let float = f32::from_bits(bits);
                    match number {
                        WORD_MATCH_SEARCH_PARAMS_MINIMUM_EMBEDDING_SCORE_FIELD => {
                            value.minimum_embedding_score = float;
                        }
                        WORD_MATCH_SEARCH_PARAMS_SCORE_BOOST_FACTOR_FIELD => {
                            value.score_boost_factor = float;
                        }
                        WORD_MATCH_SEARCH_PARAMS_WORD_MATCH_LIMIT_FIELD => {
                            value.word_match_limit = float;
                        }
                        WORD_MATCH_SEARCH_PARAMS_SMOOTHING_FACTOR_FIELD => {
                            value.smoothing_factor = float;
                        }
                        WORD_MATCH_SEARCH_PARAMS_MINIMUM_TERM_LENGTH_FIELD => {
                            value.minimum_term_length = float;
                        }
                        WORD_MATCH_SEARCH_PARAMS_REQUIRED_TERM_RATIO_FIELD => {
                            value.required_term_ratio = float;
                        }
                        _ => {}
                    }
                }
                Field::Varint(number, varint)
                    if number == WORD_MATCH_SEARCH_PARAMS_MAX_TERM_COUNT_FIELD =>
                {
                    value.max_term_count = varint as u32;
                }
                Field::LengthDelimited(_, _) | Field::Varint(_, _) | Field::Fixed64(_, _) => {}
            }
        }
        Some(value)
    }
}

/// `WordMatchBoostTestCase`: حالة اختبار واحدة لتعزيز مطابقة
/// الكلمات.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WordMatchBoostTestCase {
    /// `WordMatchSearchParams params = 1`: إعداد خوارزمية
    /// تعزيز مطابقة الكلمات وصيغتها.
    pub params: WordMatchSearchParams,
    /// `string query = 2`: نص الاستعلام الخام.
    pub query: String,
    /// `PassagesValue passages = 3`: مجموعة مقاطع صفحة
    /// افتراضية كاملة.
    pub passages: PassagesValue,
    /// `float expected_score_boost = 4`: حد التعزيز فقط، بلا
    /// أفضل نتيجة تضمين.
    pub expected_score_boost: f32,
}

impl WordMatchBoostTestCase {
    fn serialize(&self) -> Vec<u8> {
        let mut out = Vec::new();
        // رسالة مضمّنة حاضرة دائمًا في بنيتنا؛ الأصل يكتبها إن
        // ضُبطت. بيانات اختبار الأصل تضبطها، فالناتج مطابق
        // لبياناته. غيابها مقابل حضور فارغ عيب HEMB-04.
        write_length_delimited(
            &mut out,
            WORD_MATCH_BOOST_TEST_CASE_PARAMS_FIELD,
            &self.params.serialize(),
        );
        if !self.query.is_empty() {
            write_length_delimited(
                &mut out,
                WORD_MATCH_BOOST_TEST_CASE_QUERY_FIELD,
                self.query.as_bytes(),
            );
        }
        write_length_delimited(
            &mut out,
            WORD_MATCH_BOOST_TEST_CASE_PASSAGES_FIELD,
            &self.passages.serialize_as_string(),
        );
        write_float_field(
            &mut out,
            WORD_MATCH_BOOST_TEST_CASE_EXPECTED_SCORE_BOOST_FIELD,
            self.expected_score_boost,
        );
        out
    }

    fn parse(bytes: &[u8]) -> Option<Self> {
        let mut value = Self::default();
        for field in read_fields(bytes)? {
            match field {
                Field::LengthDelimited(number, payload) => match number {
                    WORD_MATCH_BOOST_TEST_CASE_PARAMS_FIELD => {
                        value.params = WordMatchSearchParams::parse(payload)?;
                    }
                    WORD_MATCH_BOOST_TEST_CASE_QUERY_FIELD => {
                        value.query = parse_string(payload)?;
                    }
                    WORD_MATCH_BOOST_TEST_CASE_PASSAGES_FIELD => {
                        value.passages = PassagesValue::parse_from_string(payload)?;
                    }
                    _ => {}
                },
                Field::Fixed32(number, bits)
                    if number == WORD_MATCH_BOOST_TEST_CASE_EXPECTED_SCORE_BOOST_FIELD =>
                {
                    value.expected_score_boost = f32::from_bits(bits);
                }
                Field::Varint(_, _) | Field::Fixed32(_, _) | Field::Fixed64(_, _) => {}
            }
        }
        Some(value)
    }
}

/// `WordMatchBoostTest`: مركّب حالات اختبار كثيرة لتعزيز
/// مطابقة الكلمات.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WordMatchBoostTest {
    /// `repeated string stop_words = 1`.
    pub stop_words: Vec<String>,
    /// `repeated WordMatchBoostTestCase cases = 2`.
    pub cases: Vec<WordMatchBoostTestCase>,
}

impl WordMatchBoostTest {
    /// `SerializeAsString()`.
    pub fn serialize_as_string(&self) -> Vec<u8> {
        let mut out = Vec::new();
        for stop_word in &self.stop_words {
            write_length_delimited(
                &mut out,
                WORD_MATCH_BOOST_TEST_STOP_WORDS_FIELD,
                stop_word.as_bytes(),
            );
        }
        for case in &self.cases {
            write_length_delimited(
                &mut out,
                WORD_MATCH_BOOST_TEST_CASES_FIELD,
                &case.serialize(),
            );
        }
        out
    }

    /// `ParseFromString()`: `None` عند الفشل كما `false` في
    /// الأصل.
    pub fn parse_from_string(bytes: &[u8]) -> Option<Self> {
        let mut value = Self::default();
        for field in read_fields(bytes)? {
            match field {
                Field::LengthDelimited(number, payload) => match number {
                    WORD_MATCH_BOOST_TEST_STOP_WORDS_FIELD => {
                        value.stop_words.push(parse_string(payload)?);
                    }
                    WORD_MATCH_BOOST_TEST_CASES_FIELD => {
                        value.cases.push(WordMatchBoostTestCase::parse(payload)?);
                    }
                    _ => {}
                },
                Field::Varint(_, _) | Field::Fixed32(_, _) | Field::Fixed64(_, _) => {}
            }
        }
        Some(value)
    }
}

enum Field<'a> {
    Varint(u32, u64),
    // نوع wire ‏1 محفوظ لاكتمال التحليل وإن لم تستعمله رسائل
    // المكوّن؛ الحقول المجهولة تتخطى.
    #[allow(dead_code)]
    Fixed64(u32, u64),
    LengthDelimited(u32, &'a [u8]),
    Fixed32(u32, u32),
}

fn read_varint(bytes: &[u8], offset: &mut usize) -> Option<u64> {
    let mut result: u64 = 0;
    let mut shift = 0;
    loop {
        let byte = *bytes.get(*offset)?;
        *offset += 1;
        if shift == 63 && byte > 1 {
            // varint أطول من 64 بت: فشل تحليل كما في الأصل.
            return None;
        }
        result |= u64::from(byte & 0x7f) << shift;
        if byte & 0x80 == 0 {
            return Some(result);
        }
        shift += 7;
        if shift >= 70 {
            return None;
        }
    }
}

fn read_fields(bytes: &[u8]) -> Option<Vec<Field<'_>>> {
    let mut fields = Vec::new();
    let mut offset = 0;
    while offset < bytes.len() {
        let key = read_varint(bytes, &mut offset)?;
        let number = (key >> 3) as u32;
        if number == 0 {
            return None;
        }
        match key & 0x7 {
            0 => {
                let value = read_varint(bytes, &mut offset)?;
                fields.push(Field::Varint(number, value));
            }
            1 => {
                let payload = bytes.get(offset..offset.checked_add(8)?)?;
                let mut bits = [0u8; 8];
                bits.copy_from_slice(payload);
                offset += 8;
                fields.push(Field::Fixed64(number, u64::from_le_bytes(bits)));
            }
            2 => {
                let length = usize::try_from(read_varint(bytes, &mut offset)?).ok()?;
                // طول فاسد ضخم: checked_add يرجع فشل تحليل
                // بدل فيض offset + length المنهي في debug؛
                // blob تالف خطأ عادي كما الأصل.
                let end = offset.checked_add(length)?;
                let payload = bytes.get(offset..end)?;
                offset = end;
                fields.push(Field::LengthDelimited(number, payload));
            }
            5 => {
                let payload = bytes.get(offset..offset.checked_add(4)?)?;
                let mut bits = [0u8; 4];
                bits.copy_from_slice(payload);
                offset += 4;
                fields.push(Field::Fixed32(number, u32::from_le_bytes(bits)));
            }
            // أنواع wire للمجموعات (3/4) وغير المعروفة (6/7):
            // فشل تحليل كما في الأصل.
            _ => return None,
        }
    }
    Some(fields)
}

fn parse_string(payload: &[u8]) -> Option<String> {
    String::from_utf8(payload.to_vec()).ok()
}

fn write_varint(out: &mut Vec<u8>, mut value: u64) {
    loop {
        let byte = (value & 0x7f) as u8;
        value >>= 7;
        if value == 0 {
            out.push(byte);
            return;
        }
        out.push(byte | 0x80);
    }
}

fn write_key(out: &mut Vec<u8>, field: u32, wire_type: u64) {
    write_varint(out, (u64::from(field) << 3) | wire_type);
}

fn write_length_delimited(out: &mut Vec<u8>, field: u32, payload: &[u8]) {
    write_key(out, field, 2);
    write_varint(out, payload.len() as u64);
    out.extend_from_slice(payload);
}

fn write_varint_field(out: &mut Vec<u8>, field: u32, value: u64) {
    write_key(out, field, 0);
    write_varint(out, value);
}

fn write_float_field(out: &mut Vec<u8>, field: u32, value: f32) {
    // proto3: الحقل المفرد ذو القيمة الافتراضية لا يُكتب.
    if value != 0.0 {
        write_key(out, field, 5);
        out.extend_from_slice(&value.to_le_bytes());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// لا اختبار أصلي مباشر للـproto؛ اختباراتنا على القيم
    /// والبايتات كما يفرضها `.proto` وبيانات اختبار الأصل.
    #[test]
    fn passages_value_round_trip_and_empty_serializes_empty() {
        // passages_util يعتمد على أن القيمة الفارغة تسلسل فارغًا.
        assert!(PassagesValue::default().serialize_as_string().is_empty());
        let mut value = PassagesValue::default();
        value.add_passages("fake passage 1".to_string());
        value.add_passages(String::new());
        let bytes = value.serialize_as_string();
        // حقل 1 بطول: 0x0a، طول 14، النص؛ ثم 0x0a 0x00.
        assert_eq!(bytes[0], 0x0a);
        assert_eq!(bytes[1], 14);
        assert_eq!(&bytes[bytes.len() - 2..], &[0x0a, 0x00]);
        assert_eq!(PassagesValue::parse_from_string(&bytes), Some(value));
    }

    #[test]
    fn embeddings_value_packed_floats_round_trip() {
        let value = EmbeddingsValue {
            vectors: vec![
                EmbeddingVector {
                    floats: vec![1.0, 0.0, 0.0],
                    passage_word_count: 10,
                },
                EmbeddingVector {
                    floats: vec![0.0, 1.0, 0.0],
                    passage_word_count: 0,
                },
            ],
        };
        let bytes = value.serialize_as_string();
        assert_eq!(EmbeddingsValue::parse_from_array(&bytes), Some(value));
        // floats مدمجة: مفتاح حقل 1 نوع 2 ثم طول 12.
        assert_eq!(&bytes[2..4], &[0x0a, 12]);
    }

    #[test]
    fn parse_rejects_truncated_and_bad_wire_types() {
        assert_eq!(PassagesValue::parse_from_string(&[0x0a, 5, b'a']), None);
        assert_eq!(PassagesValue::parse_from_string(&[0x0b]), None);
        assert_eq!(PassagesValue::parse_from_string(&[0x00]), None);
        assert_eq!(EmbeddingsValue::parse_from_array(&[0x0a, 3, 1, 2]), None);
    }

    #[test]
    fn word_match_boost_test_data_values_round_trip() {
        // قيم ملف بيانات اختبار الأصل
        // components/test/data/history_embeddings/
        // word_match_boost_test_data كما فُكّت من بايتاته:
        // حالة واحدة، بلا كلمات إيقاف، وحقول params الغائبة
        // افتراضيات proto3 صفرية.
        let test = WordMatchBoostTest {
            stop_words: Vec::new(),
            cases: vec![WordMatchBoostTestCase {
                params: WordMatchSearchParams {
                    minimum_embedding_score: 0.0,
                    score_boost_factor: 0.2,
                    word_match_limit: 5.0,
                    smoothing_factor: 1.0,
                    minimum_term_length: 0.0,
                    max_term_count: 3,
                    required_term_ratio: 1.0,
                },
                query: "example test query".to_string(),
                passages: PassagesValue {
                    passages: vec![
                        "this is an example passage".to_string(),
                        "this example passage matches the test query term 'query'".to_string(),
                        "all of this test data is for test, test, testing!".to_string(),
                    ],
                },
                expected_score_boost: 0.080_000_04, // 0.080000043 في بيانات الأصل
            }],
        };
        let bytes = test.serialize_as_string();
        assert_eq!(bytes.len(), 192);
        assert_eq!(WordMatchBoostTest::parse_from_string(&bytes), Some(test));
    }

    /// مراجعة 9: طول length-delimited فاسد ضخم فشل تحليل
    /// بلا فيض منهِ، وحقل مجهول fixed64 يتخطى كغيره.
    #[test]
    fn parse_rejects_huge_length_and_skips_unknown_fixed64() {
        // حقل 1 بطول u64::MAX varint.
        let mut huge = vec![0x0a];
        huge.extend_from_slice(&[0xff; 9]);
        huge.push(0x01);
        assert_eq!(PassagesValue::parse_from_string(&huge), None);
        // حقل مجهول 99 نوع wire 1 (fixed64) ثم مقطع صالح.
        let mut bytes = vec![0x99, 0x06];
        bytes.extend_from_slice(&[1, 2, 3, 4, 5, 6, 7, 8]);
        bytes.extend_from_slice(&[0x0a, 0x01, b'a']);
        let parsed = PassagesValue::parse_from_string(&bytes);
        assert_eq!(
            parsed.map(|value| value.passages),
            Some(vec!["a".to_string()])
        );
        // وحقل fixed64 مجهول في EmbeddingsValue وWordMatchBoostTest.
        let mut bytes = vec![0x99, 0x06];
        bytes.extend_from_slice(&[0; 8]);
        assert_eq!(
            EmbeddingsValue::parse_from_array(&bytes),
            Some(EmbeddingsValue::default())
        );
        assert_eq!(
            WordMatchBoostTest::parse_from_string(&bytes),
            Some(WordMatchBoostTest::default())
        );
    }
}
