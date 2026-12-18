// Copyright (c) 2026 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! أنواع حدود Chromium التي يستعملها مكوّن history_embeddings —
//! ترجمة إلى Rust من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)، بحسب
//! استعمالها في `components/history_embeddings/` فقط.
//!
//! هذه الأنواع ليست في اللقطة (`components/history/core/browser/
//! history_types.h` و`url_row.h` و`components/passage_embeddings/
//! core/passage_embeddings_types.h` و`components/os_crypt/async/
//! common/encryptor.h` و`third_party/farmhash` و`third_party/zlib`
//! كلها Chromium/طرف ثالث خارج brave-core)، فلا تنفيذ مخترع لها
//! هنا: أسماء الأصل وحقول بقدر ما يستعمله المكوّن واختباراته،
//! والباقي عيوب HEMB-05/HEMB-06 في وثيقة الموجة. الاستثناءان
//! الموثقان أدناه: `Embedding::score_with`/`normalize` أعيد بناؤهما
//! ضربًا نقطيًا/تطبيعًا لأن اختبارات المكوّن تثبّت نتيجتهما
//! (متطابقان = 1.0، والأقرب أعلى)، و`Time` غلاف ترتيب فقط.

use std::cmp::Ordering;

/// `history::URLID` في `components/history/core/browser/
/// history_types.h`: معرف صف URL في قاعدة History، و0 يعني غير
/// معروف (انظر `open_tab_passages.cc`).
pub type UrlId = i64;

/// `history::VisitID`: معرف زيارة، و0 يعني لا زيارة (انظر
/// `sql_database.cc` في `GetUrlData`).
pub type VisitId = i64;

/// `base::Time`: لحظة زمنية. المكوّن يقارنها فقط (نطاقات زمنية
/// وانتهاء صلاحية) ولا يجري عليها حسابًا إلا في الاختبارات
/// (`now + base::Minutes(i)`)، فهي هنا عدّاد ميكروثانية معتم
/// للترتيب والمقارنة، بلا ادعاء حقبة Chromium أو دقتها.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Time {
    micros: i64,
}

impl Time {
    pub const fn from_micros(micros: i64) -> Self {
        Self { micros }
    }

    pub const fn micros(self) -> i64 {
        self.micros
    }

    /// يقابل `base::Time() + base::Minutes(n)` في اختبارات الأصل
    /// بقدر الترتيب النسبي فقط.
    pub const fn plus_minutes(self, minutes: i64) -> Self {
        // حساب base::Time في Chromium مشبع عند الحدود؛ التشبع
        // هنا يمنع موضع إنهاء صرف في Rust عند فيض i64.
        Self {
            micros: self
                .micros
                .saturating_add(minutes.saturating_mul(60 * 1_000_000)),
        }
    }

    /// يقابل `base::Time() + base::Seconds(n)` في اختبارات الأصل
    /// بقدر الترتيب النسبي فقط.
    pub const fn plus_seconds(self, seconds: i64) -> Self {
        Self {
            micros: self
                .micros
                .saturating_add(seconds.saturating_mul(1_000_000)),
        }
    }
}

/// `base::TimeDelta`: مدة. المكوّن يجمعها فقط
/// (`search_info.passage_scanning_time += timer.Elapsed()`)، فهي
/// هنا عدّاد ميكروثانية معتم للجمع، وقياس الزمن الفعلي
/// (`base::ElapsedTimer`) حد ربط Chromium (عيب HEMB-06).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TimeDelta {
    micros: i64,
}

impl TimeDelta {
    pub const fn from_micros(micros: i64) -> Self {
        Self { micros }
    }

    pub const fn micros(self) -> i64 {
        self.micros
    }

    pub const fn is_zero(self) -> bool {
        self.micros == 0
    }
}

impl std::ops::AddAssign for TimeDelta {
    fn add_assign(&mut self, rhs: Self) {
        self.micros = self.micros.saturating_add(rhs.micros);
    }
}

/// `history::URLRow` بقدر ما يستعمله المكوّن: `id()` و`url()` و
/// `title()` و`last_visit()` و`set_url`/`set_title`/
/// `set_last_visit` في `fake_history_embeddings_search.cc`، وملء
/// الصف من قاعدة History في `FinishSearchResultWithHistory`.
/// `url` نص `GURL::spec()` و`title` نص UTF-16 في الأصل
/// (`std::u16string`)؛ هنا `String` لأن تحويلات Chromium النصية
/// حد ربط (عيب HEMB-06).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct UrlRow {
    id: UrlId,
    url: String,
    title: String,
    last_visit: Time,
}

impl UrlRow {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn id(&self) -> UrlId {
        self.id
    }

    pub fn set_id(&mut self, id: UrlId) {
        self.id = id;
    }

    pub fn url(&self) -> &str {
        &self.url
    }

    pub fn set_url(&mut self, url: String) {
        self.url = url;
    }

    pub fn title(&self) -> &str {
        &self.title
    }

    pub fn set_title(&mut self, title: String) {
        self.title = title;
    }

    pub fn last_visit(&self) -> Time {
        self.last_visit
    }

    pub fn set_last_visit(&mut self, last_visit: Time) {
        self.last_visit = last_visit;
    }
}

/// `passage_embeddings::Embedding`: متجه تضمين واحد. الأصل خارج
/// اللقطة؛ المترجم هو ما يستعمله المكوّن: الإنشاء من `Vec<f32>`،
/// و`GetData()`، و`ScoreWith`، و`Normalize` الثابتة التي ترجع
/// `std::optional` (انظر `DeterministicEmbedding` في اختبار
/// vector_database: `Embedding::Normalize({1.0f, value, 0.0f})
/// .value()`).
///
/// إعادة بناء موثقة لا ادعاء حرفية: `score_with` ضرب نقطي
/// و`normalize` قسمة على المقدار الإقليدي، لأن اختبارات المكوّن
/// تثبّت أن متجهين وحدويين متطابقين نتيجتهما 1.0 وأن الأقرب
/// اتجاهًا أعلى نتيجة، وهو ما يحققه الضرب النقطي للمطبّعة.
/// سلوك الأصل عند اختلاف الأبعاد أو متجه صفري غير موجود في
/// اللقطة: هنا الضرب يقف عند الأقصر (`zip`) والتطبيع الصفري
/// يرجع `None`، وكلاهما عيب HEMB-05 لا سلوك مدّعى.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Embedding {
    data: Vec<f32>,
}

impl Embedding {
    pub fn new(data: Vec<f32>) -> Self {
        Self { data }
    }

    /// `Embedding::GetData()`.
    pub fn get_data(&self) -> &[f32] {
        &self.data
    }

    /// `Embedding::ScoreWith(other)`: انظر إعادة البناء الموثقة
    /// في توثيق النوع.
    pub fn score_with(&self, other: &Embedding) -> f32 {
        self.data
            .iter()
            .zip(other.data.iter())
            .map(|(a, b)| a * b)
            .sum()
    }

    /// `Embedding::Normalize(data)`: انظر إعادة البناء الموثقة
    /// في توثيق النوع.
    pub fn normalize(data: Vec<f32>) -> Option<Vec<f32>> {
        let magnitude = data.iter().map(|v| v * v).sum::<f32>().sqrt();
        if magnitude == 0.0 {
            return None;
        }
        Some(data.iter().map(|v| v / magnitude).collect())
    }
}

/// `passage_embeddings::EmbedderMetadata` بقدر حقولها المستعملة:
/// ترتيب الإنشاء في اختبار sql_database هو `{kEmbeddingsVersion,
/// kEmbeddingsSize, kInputWindowSize}` أي `model_version` ثم
/// `output_size` ثم `input_window_size`، و`search_score_threshold`
/// اختياري يضبطه اختبار الخدمة لاحقًا. أنواع الحقول من
/// استعمالاتها: `model_version` يقارن بـ`int` من meta table،
/// و`output_size` يرجع `size_t` من `GetEmbeddingDimensions`،
/// و`search_score_threshold` يرجع `float` من `GetScoreThreshold`
/// بعد مقارنته بلا قيمة.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EmbedderMetadata {
    pub model_version: i64,
    pub output_size: usize,
    pub input_window_size: u32,
    pub search_score_threshold: Option<f64>,
}

impl EmbedderMetadata {
    pub fn new(model_version: i64, output_size: usize, input_window_size: u32) -> Self {
        Self {
            model_version,
            output_size,
            input_window_size,
            search_score_threshold: None,
        }
    }
}

/// `os_crypt_async::Encryptor` بقدر استعمال `passages_util.cc`:
/// `EncryptString`/`DecryptString` ترجعان `bool` وتكتبان الناتج
/// في مخرج. هنا `Option<Vec<u8>>` بنفس دلالة النجاح/الفشل،
/// والتشفير نفسه (مفتاح المنصة) حد ربط Chromium لا يُنسخ ولا
/// يُخترع (عيب HEMB-06).
pub trait Encryptor {
    fn encrypt_string(&self, plaintext: &[u8]) -> Option<Vec<u8>>;
    fn decrypt_string(&self, ciphertext: &[u8]) -> Option<Vec<u8>>;
}

/// `compression::GzipCompress`/`GzipUncompress`/
/// `GetUncompressedSize` من `third_party/zlib/google/
/// compression_utils.h` بقدر استعمال `passages_util.cc`. التنفيذ
/// (zlib) حد ربط، ولا ضغط مخترع هنا (عيب HEMB-06).
pub trait GzipCompression {
    fn gzip_compress(&self, input: &[u8]) -> Option<Vec<u8>>;
    fn gzip_uncompress(&self, input: &[u8]) -> Option<Vec<u8>>;
    fn get_uncompressed_size(&self, compressed: &[u8]) -> u32;
}

/// `util::Fingerprint32` من `third_party/farmhash/src/src/
/// farmhash.h`، المستعملة في `HashString`. الخوارزمية ليست في
/// اللقطة، فهي حد ربط بهذا الاسم ولا تنفيذ مخترع: إعادة بناء
/// CityHash32 من الذاكرة طابقت متجهي اختبار الأصل بطول 7 و11
/// ولم تطابق متجه 19 بايتًا، فلا تُدّعى (عيب HEMB-05). الإنتاج
/// الحالي يمرر مجموعة كلمات إيقاف فارغة أصلًا
/// (`QueryIsFiltered`)، فلا يعتمد البحث عليها اليوم.
pub trait Fingerprint32 {
    fn fingerprint32(&self, s: &str) -> u32;
}

/// مقارنة `float` بترتيب `std::greater` على tuple في
/// `GetBestScoreIndices` بقدر ما يمكن بلا إنهاء: NaN في الأصل
/// سلوك غير محدد في `std::sort`، وهنا يعامل مساويًا لما يقارن
/// به حتى لا يوجد موضع إنهاء صرف في Rust (عيب HEMB-05).
pub fn compare_float_descending(a: f32, b: f32) -> Ordering {
    b.partial_cmp(&a).unwrap_or(Ordering::Equal)
}

/// `base::IsStringASCII`: كل البايتات أقل من 0x80.
pub fn is_string_ascii(s: &str) -> bool {
    s.bytes().all(|b| b < 0x80)
}

/// `base::ToLowerASCII` لحرف واحد: يحوّل A-Z فقط ويترك الباقي.
pub fn to_lower_ascii_char(c: u8) -> u8 {
    c.to_ascii_lowercase()
}

/// `base::ToLowerASCII` لنص: يحوّل A-Z فقط ويترك الباقي كما هو،
/// بما فيه بايتات UTF-8 غير ASCII.
pub fn to_lower_ascii(s: &str) -> String {
    s.to_ascii_lowercase()
}

/// `base::TruncateUTF8ToByteSize` بقدر ما يثبّته اختبار
/// open_tab_passages: اقطع عند حد البايتات دون كسر حرف UTF-8،
/// فيرجع أطول بادئة صالحة لا تتجاوز الحد. الأصل يعمل على
/// `std::string` قد يحمل بايتات غير صالحة؛ `String` هنا صالحة
/// دائمًا (عيب HEMB-06).
pub fn truncate_utf8_to_byte_size(s: &str, max_bytes: usize) -> &str {
    if s.len() <= max_bytes {
        return s;
    }
    let mut end = max_bytes;
    while end > 0 && !s.is_char_boundary(end) {
        end -= 1;
    }
    // end حد حرف وأصغر من الطول بالحارس أعلاه؛ get يلغي
    // الفهرسة القابلة للانهيار دون تغيير سلوك صالح.
    s.get(..end).unwrap_or("")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// لا اختبار أصلي لهذه الوحدة؛ اختباراتنا على حدودها بقدر
    /// ما تثبّته اختبارات المكوّن.
    #[test]
    fn embedding_score_with_identical_unit_vectors_is_one() {
        // من EmbeddingOperations في اختبار vector_database.
        let a = Embedding::new(vec![1.0, 0.0, 0.0]);
        let b = Embedding::new(vec![1.0, 0.0, 0.0]);
        assert_eq!(a.score_with(&b), 1.0);
    }

    #[test]
    fn truncate_utf8_preserves_boundaries() {
        // من TruncationPreservesUtf8Boundaries: ستة حروف بثلاثة
        // بايتات وحد 16 بايتًا يبقي خمسة حروف.
        assert_eq!(truncate_utf8_to_byte_size("日本語日本語", 16), "日本語日本");
        assert_eq!(truncate_utf8_to_byte_size("hello", 16), "hello");
        assert_eq!(truncate_utf8_to_byte_size("hello", 0), "");
    }

    #[test]
    fn ascii_helpers_match_base_semantics() {
        assert!(is_string_ascii("plain ascii 123"));
        assert!(!is_string_ascii("non-ascii ∅"));
        assert_eq!(to_lower_ascii("AbC∅Z"), "abc∅z");
        assert_eq!(to_lower_ascii_char(b'Q'), b'q');
        assert_eq!(to_lower_ascii_char(b'5'), b'5');
    }
}
