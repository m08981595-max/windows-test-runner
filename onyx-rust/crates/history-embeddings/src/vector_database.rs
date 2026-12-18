// Copyright (c) 2026 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

// Based on Chromium code subject to the following license:
// Copyright 2024 The Chromium Authors
// Use of this source code is governed by a BSD-style license that can be
// found in the LICENSE file.

//! Vector database مكوّن history_embeddings — ترجمة حرفية إلى
//! Rust من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)، الملفات:
//! - `components/history_embeddings/core/vector_database.h`
//! - `components/history_embeddings/core/vector_database.cc`
//! - اختباره `core/vector_database_unittest.cc`
//!
//! المترجم حرفيًا: الأنواع وافتراضياتها وترتيب حقولها، وعدّ
//! المصطلحات في المقاطع، و`BestScoreWith` بفروعها وصيغة
//! التعزيز، و`FindNearest` بقائمتي أولوية الأصل وترتيب
//! تصريفها وعكسها، و`VectorDatabaseInMemory` بمكررها وفحوصها،
//! و`SplitQueryToTerms`، و`EraseNonAsciiCharacters` بنسختيها.
//! قياس الزمن (`base::ElapsedTimer`) حد ربط: حقول زمن
//! `SearchInfo` تبقى صفرية هنا ولا تُدّعى مقاسة (عيب HEMB-06)،
//! و`HashString` حد ربط `Fingerprint32` (عيب HEMB-05).
//!
//! مواضع الإيقاف: CHECKان في `AddUrlData` بـ`assert!` واختبارا
//! should_panic، وDCHECKات `CountTermsInPassage` و`FindNearest`
//! بـ`debug_assert!`، كما جدول وثيقة الموجة. حالات سلوك غير
//! محدد في الأصل (مقاطع أقل من تضمينات، عدّ مصطلحات بمقاسات
//! غير متطابقة في release) لا إنهاء صرف لها هنا وتوثق في
//! مواضعها.

use std::collections::HashSet;

use crate::chromium_types::{
    is_string_ascii, to_lower_ascii, to_lower_ascii_char, Embedding, Fingerprint32, Time,
    TimeDelta, UrlId, VisitId,
};
use crate::history_embeddings_features::get_feature_parameters;
use crate::proto::PassagesValue;

/// `HashString(str)`: دالة هاش لترشيح الاستعلام، وهي
/// `util::Fingerprint32(str)` في الأصل. الخوارزمية حد ربط
/// لأن farmhash ليس في اللقطة (عيب HEMB-05).
pub fn hash_string(fingerprint: &dyn Fingerprint32, s: &str) -> u32 {
    fingerprint.fingerprint32(s)
}

/// `kTokenDelimiters`: هذه المحددات تفصل الاستعلامات والمقاطع
/// إلى رموز.
pub const TOKEN_DELIMITERS: &str = " .,;";

/// حروف تقليم `TrimTermView`.
const TRIM_TERM_CHARS: &str = ".?!,:;-()[]{}<>\"'/\\*&#~@^|%$`+=";

/// `TrimTermView(term_view)`: يقلّص `term_view` ويرجعه مقلّمًا
/// من حروف شائعة في البدء والنهاية (`base::TrimString` بـ
/// `TRIM_ALL`).
fn trim_term_view(term_view: &str) -> &str {
    term_view.trim_matches(|c| TRIM_TERM_CHARS.contains(c))
}

/// رموز `base::StringViewTokenizer` بمحددات `kTokenDelimiters`
/// بقدر استعمال المكوّن: تخطي المحددات ثم رمز حتى محدد تالٍ.
fn tokenize(text: &str) -> Vec<&str> {
    text.split(|c| TOKEN_DELIMITERS.contains(c))
        .filter(|token| !token.is_empty())
        .collect()
}

/// `CountTermsInPassage`: يزيد عدّات حدوث كل عنصر من
/// `query_terms` كما توجد في `passage`، من صفر إلى `max_count`
/// شاملًا. يعدّل `term_counts` أثناء العدّ مقابلًا 1:1
/// للمصطلحات، فيجب أن يطابق حجمه حجم `query_terms` تمامًا.
/// كل مصطلح ASCII مطويّ أصلًا و`passage` ASCII صرف فيُطوى
/// بكفاءة أثناء البحث (تعليق الأصل).
fn count_terms_in_passage(
    term_counts: &mut [usize],
    query_terms: &[String],
    passage: &str,
    max_count: usize,
) {
    debug_assert_eq!(term_counts.len(), query_terms.len());
    debug_assert!(is_string_ascii(passage));
    debug_assert!(query_terms.iter().all(|term| !term.is_empty()));
    debug_assert!(query_terms.iter().all(|term| is_string_ascii(term)));
    debug_assert!(query_terms.iter().all(|term| to_lower_ascii(term) == *term));

    for token in tokenize(passage) {
        let token = trim_term_view(token);
        // في الأصل الحلقة على query_terms كلها وتصل
        // term_counts[term_index]؛ اختلاف الحجمين في release
        // سلوك غير محدد هناك. هنا zip يقف عند الأقصر بلا
        // إنهاء صرف، وDCHECK أعلاه يثبت العقد في debug.
        for (term_count, query_term) in term_counts.iter_mut().zip(query_terms.iter()) {
            if *term_count >= max_count {
                continue;
            }
            if query_term.len() != token.len() {
                continue;
            }
            // مقارنة بايت ببايت بمكرر تلغي الفهرسة؛ تساوي
            // الطولين محروس أعلاه كما في الأصل، والرمز
            // الفارغ بعد التقليم يطابق مصطلحًا فارغًا فقط
            // كما حلقة char_index في الأصل.
            let matches = query_term
                .bytes()
                .zip(token.bytes())
                .all(|(query_byte, token_byte)| query_byte == to_lower_ascii_char(token_byte));
            if matches {
                *term_count += 1;
            }
        }
    }
}

/// `ScoredUrl`: بيانات URL/زيارة وجدت ونتيجتاها.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScoredUrl {
    /// البيانات الأساسية عن URL/الزيارة الموجودة.
    pub url_id: UrlId,
    pub visit_id: VisitId,
    pub visit_time: Time,
    /// مقياس قرب مطابقة الاستعلام للبيانات الموجودة؛ يشمل أفضل
    /// نتيجة تضمين مفردة زائد تعزيز مطابقة كلمات من بحث نصي في
    /// كل المقاطع.
    pub score: f32,
    /// نتيجة بحث مطابقة الكلمات النصي؛ داخلة في `score` الكلية
    /// ومحفوظة منفصلة لملء نتائج مطابقة الكلمات بفرصة ثانية.
    pub word_match_score: f32,
}

impl ScoredUrl {
    pub fn new(
        url_id: UrlId,
        visit_id: VisitId,
        visit_time: Time,
        score: f32,
        word_match_score: f32,
    ) -> Self {
        Self {
            url_id,
            visit_id,
            visit_time,
            score,
            word_match_score,
        }
    }
}

/// `SearchParams`: بارامترات بحث، افتراضياتها كما الهيدر
/// حرفيًا (لاحظ اختلافها عن افتراضيات `FeatureParameters`:
/// `word_match_smoothing_factor` هنا 1 وهناك 0، و
/// `word_match_max_term_count` هنا 3 وهناك 10، و
/// `word_match_minimum_embedding_score` هنا 0 وهناك 0.7؛
/// الخدمة تملؤها من `FeatureParameters` عند البحث).
#[derive(Clone, Debug, PartialEq)]
pub struct SearchParams {
    /// أجزاء استعلام مخفضة الحروف تمثل مصطلحات صالحة لبحث
    /// نصي. سلاسل مالكة لا عروض داخل استعلام مالك لأن البنية
    /// قد تتحرك ولا تضمن مؤشرات العرض بعد تحرك المصدر (تعليق
    /// الأصل).
    pub query_terms: Vec<String>,
    /// نتيجة تشابه تضمين تحتها لا مطابقة كلمات.
    pub word_match_minimum_embedding_score: f32,
    /// تعزيز نتيجة خام يطبق لكل كلمة.
    pub word_match_score_boost_factor: f32,
    /// يقسم تعزيز مطابقة كلمة ويحدّه؛ إيجاد الكلمة أكثر من
    /// هذا العدد لا يزيد تعزيزها.
    pub word_match_limit: usize,
    /// حد في قسمة تعزيز النتيجة النهائية للتطبيع لاستعلامات
    /// طويلة.
    pub word_match_smoothing_factor: usize,
    /// أقصى عدد مصطلحات لاستعلام؛ عند تجاوزه لا بحث نصي
    /// للمصطلحات.
    pub word_match_max_term_count: usize,
    /// يجعل تعزيز مطابقة الكلمات الكلي صفرًا حين تقل نسبة
    /// المصطلحات المطابقة إلى كل مصطلحات الاستعلام عن هذه
    /// القيمة المطلوبة. المصطلح مطابق إن وجد مرة على الأقل
    /// في كل المقاطع، وكلمات الإيقاف ليست مصطلحات ولا تُعد.
    pub word_match_required_term_ratio: f32,
    /// إن صح مُحيت الحروف غير ASCII في الاستعلامات أو المقاطع
    /// بدل تجاهلها كليًا.
    pub erase_non_ascii_characters: bool,
    /// إن صح طُبّق بحث مطابقة الكلمات النصي على مقاطع ذات
    /// حروف غير ASCII أيضًا؛ كـ`erase_non_ascii_characters`
    /// لكن لبحث مطابقة الكلمات فقط.
    pub word_match_search_non_ascii_passages: bool,
    /// إن لم يفرغ قُصر البحث على صفوف UrlData التي `url_id`
    /// لها في المجموعة؛ الفراغ بلا قيد (مسح المجموعة كلها).
    /// تستعمله خلفيات التخزين لقصر مسح كامل حين يعرف المنادي
    /// URLIDs المرشحة (تبويبات مفتوحة أو مجلد علامات مثلًا).
    pub url_id_filter: Vec<UrlId>,
}

impl Default for SearchParams {
    fn default() -> Self {
        Self {
            query_terms: Vec::new(),
            word_match_minimum_embedding_score: 0.0,
            word_match_score_boost_factor: 0.2,
            word_match_limit: 5,
            word_match_smoothing_factor: 1,
            word_match_max_term_count: 3,
            word_match_required_term_ratio: 1.0,
            erase_non_ascii_characters: false,
            word_match_search_non_ascii_passages: false,
            url_id_filter: Vec::new(),
        }
    }
}

/// `SearchInfo`: نتيجة بحث وعدّاداته وأزمنته. الأصل
/// نقل فقط بلا نسخ، فلا `Clone` مشتقة هنا.
#[derive(Debug, Default, PartialEq)]
pub struct SearchInfo {
    /// نتيجة البحث: أفضل URLs نتيجة بالنتيجة الكلية.
    pub scored_urls: Vec<ScoredUrl>,
    /// نتائج ثانوية: أفضل URLs بنتيجة بحث مطابقة الكلمات
    /// النصي.
    pub word_match_scored_urls: Vec<ScoredUrl>,
    /// عدد URLs المبحوثة لإيجاد هذه النتيجة.
    pub searched_url_count: usize,
    /// عدد التضمينات المبحوثة لإيجاد هذه النتيجة.
    pub searched_embedding_count: usize,
    /// عدد التضمينات المسجلة صفرًا لاحتواء مقطع مصدرها حروفًا
    /// غير ASCII.
    pub skipped_nonascii_passage_count: usize,
    /// عدد مقاطع المصدر المعدّلة بمحو حروف غير ASCII.
    pub modified_nonascii_passage_count: usize,
    /// هل اكتمل البحث بلا مقاطعة؛ بدء بحث جديد قد يوقف بحثًا
    /// فيكون هذا خطأ.
    pub completed: bool,
    /// تفصيل زمني للمقاييس: الكلي أكبر من التسجيل أكبر من مسح
    /// المقاطع لأن كل قيمة تالية جزء من السابقة. القياس حد
    /// ربط فتبقى صفرية هنا (عيب HEMB-06).
    pub total_search_time: TimeDelta,
    pub scoring_time: TimeDelta,
    pub passage_scanning_time: TimeDelta,
}

/// `UrlScore`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct UrlScore {
    pub score: f32,
    pub word_match_score: f32,
}

/// `PassageEmbedding`: تضمين واحد وبياناته الوصفية.
#[derive(Clone, Debug, PartialEq)]
pub struct PassageEmbedding {
    pub embedding: Embedding,
    pub word_count: usize,
}

impl PassageEmbedding {
    pub fn new(embedding: Embedding, word_count: usize) -> Self {
        Self {
            embedding,
            word_count,
        }
    }
}

/// `UrlData`: مقاطع URL وتضميناتها.
#[derive(Clone, Debug, PartialEq)]
pub struct UrlData {
    pub url_id: UrlId,
    pub visit_id: VisitId,
    pub visit_time: Time,
    pub passages: PassagesValue,
    pub passage_embeddings: Vec<Option<PassageEmbedding>>,
}

impl UrlData {
    pub fn new(url_id: UrlId, visit_id: VisitId, visit_time: Time) -> Self {
        Self {
            url_id,
            visit_id,
            visit_time,
            passages: PassagesValue::default(),
            passage_embeddings: Vec::new(),
        }
    }

    /// `BestScoreWith`: يجد نتيجة التضمين الأقرب للاستعلام مع
    /// مراعاة المقاطع إذ يجب تخطي بعضها. المقاطع تقابل
    /// التضمينات 1:1 بالمؤشر. `search_minimum_word_count` في
    /// الهيدر و`min_passage_word_count` في التنفيذ.
    pub fn best_score_with(
        &self,
        search_info: &mut SearchInfo,
        search_params: &SearchParams,
        query_embedding: &Embedding,
        min_passage_word_count: usize,
    ) -> UrlScore {
        const MAX_FLOAT: f32 = f32::MAX;
        let mut word_match_required_score = search_params.word_match_minimum_embedding_score;
        let mut term_counts: Vec<usize> = Vec::new();
        if search_params.query_terms.len() > search_params.word_match_max_term_count {
            // عطّل تعزيز مطابقة الكلمات لهذا الاستعلام الطويل.
            word_match_required_score = MAX_FLOAT;
        } else {
            // جهّز عدّ المصطلحات بتهيئة كل العدّات صفرًا؛ ستزيد
            // لكل مقطع حتى مجموع مجموعة مقاطع URL الكاملة.
            term_counts = vec![0; search_params.query_terms.len()];
        }

        let mut best = 0.0f32;
        for (i, passage_embedding) in self.passage_embeddings.iter().enumerate() {
            // الأصل يصل passages.passages(i) مباشرة؛ مقاطع أقل
            // من تضمينات سلوك غير محدد هناك، وهنا مقطع فارغ
            // بلا إنهاء صرف. Cow يقابل مؤشر passage الذي يبدل
            // بين الأصل وmodified_passage في الأصل.
            let empty_passage = String::new();
            let mut passage: std::borrow::Cow<'_, str> =
                std::borrow::Cow::Borrowed(self.passages.passages.get(i).unwrap_or(&empty_passage));

            // تخطَّ السلاسل غير ASCII تجنبًا لمشاكل تسجيل مع
            // النموذج. إن كان erase_non_ascii_characters صحيحًا
            // أعيد حساب التضمينات باستبعاد غير ASCII من مقاطع
            // المصدر فتصلح للبحث، ويمكن حينها تعديل المقطع لبحث
            // المصطلحات أيضًا.
            let mut skip_similarity_scoring = false;
            if !is_string_ascii(&passage) {
                if search_params.erase_non_ascii_characters
                    || search_params.word_match_search_non_ascii_passages
                {
                    search_info.modified_nonascii_passage_count += 1;
                    if word_match_required_score != MAX_FLOAT {
                        // انسخ المقطع وعدّله باستبعاد غير ASCII؛
                        // للكفاءة لا يحدث إلا حين سيستعمل المعدّل
                        // فعلًا لعدّ المصطلحات أدناه.
                        let mut modified_passage = passage.into_owned();
                        erase_non_ascii_characters_in_place(&mut modified_passage);
                        passage = std::borrow::Cow::Owned(modified_passage);
                        if !search_params.erase_non_ascii_characters {
                            // تضمين هذا المقطع غير صالح، لكن يمكن
                            // بحثه نصيًا بمطابقة الكلمات.
                            skip_similarity_scoring = true;
                        }
                    }
                } else {
                    search_info.skipped_nonascii_passage_count += 1;
                    continue;
                }
            }

            let score = if skip_similarity_scoring
                || passage_embedding.is_none()
                || passage_embedding
                    .as_ref()
                    .map(|embedding| embedding.word_count)
                    .unwrap_or(0)
                    < min_passage_word_count
            {
                0.0
            } else {
                match passage_embedding {
                    Some(embedding) => query_embedding.score_with(&embedding.embedding),
                    None => 0.0,
                }
            };

            if score >= word_match_required_score || skip_similarity_scoring {
                // فحص ASCII أعلاه عالج سلسلة المقطع كلها فهي
                // غالبًا جاهزة في ذاكرة CPU؛ امسح النص مجددًا
                // لعدّ مصطلحات المقطع. قياس زمن المسح حد ربط.
                count_terms_in_passage(
                    &mut term_counts,
                    &search_params.query_terms,
                    &passage,
                    search_params.word_match_limit,
                );
            }

            best = best.max(score);
        }

        // احسب التعزيز الكلي من عدّات المصطلحات في كل
        // المقاطع.
        let mut word_match_boost = 0.0f32;
        if !term_counts.is_empty() {
            let mut terms_found = 0usize;
            for term_count in &term_counts {
                let term_boost = search_params.word_match_score_boost_factor * *term_count as f32
                    / search_params.word_match_limit as f32;
                // يطبق عامل التعزيز لكل مصطلح فتعزز
                // الاستعلامات الأطول أكثر.
                word_match_boost += term_boost;
                if *term_count > 0 {
                    terms_found += 1;
                }
            }
            if terms_found as f32 / (term_counts.len() as f32)
                < search_params.word_match_required_term_ratio
            {
                // لا تعزيز إطلاقًا حين لا توجد مصطلحات استعلام
                // كافية.
                word_match_boost = 0.0;
            } else {
                // طبّع تجنبًا لفرط تعزيز استعلامات طويلة كثيرة
                // الكلمات.
                word_match_boost /= 1usize.max(
                    search_params.query_terms.len() + search_params.word_match_smoothing_factor,
                ) as f32;
            }
        }

        UrlScore {
            score: best + word_match_boost,
            word_match_score: word_match_boost,
        }
    }
}

/// قائمة أولوية `std::priority_queue` بمقارن الأصل
/// (`a.score > b.score` أو `a.word_match_score >
/// b.word_match_score`)، أي أصغر نتيجة في القمة لتُطرد عند
/// تجاوز العدد. خوارزمية heap مكتبة C++ القياسية
/// (`push_heap`/`pop_heap`/`adjust_heap`) منسوخة بترتيبها حتى
/// يطابق ترتيب تصريف النتائج المتساوية ترتيب الأصل المشاهد
/// في اختباراته؛ `BinaryHeap` في Rust لا يضمنه. تنبيه
/// مراجعة 9: الخوارزمية المنسوخة هي heap مكتبة libstdc++
/// (`__push_heap`/`__adjust_heap`)؛ مكتبة C++ القياسية ليست
/// في اللقطة، وترتيب التعادل في libc++ قد يختلف، فلا يُدّعى
/// تطابق تصريف المتساويات مع كل بناء Chromium.
struct ScoredUrlPriorityQueue {
    data: Vec<ScoredUrl>,
    by_word_match_score: bool,
}

impl ScoredUrlPriorityQueue {
    fn new(by_word_match_score: bool) -> Self {
        Self {
            data: Vec::new(),
            by_word_match_score,
        }
    }

    fn key(&self, scored_url: &ScoredUrl) -> f32 {
        if self.by_word_match_score {
            scored_url.word_match_score
        } else {
            scored_url.score
        }
    }

    /// مقارن الأصل `comp(a, b)`.
    fn comp(&self, a: &ScoredUrl, b: &ScoredUrl) -> bool {
        self.key(a) > self.key(b)
    }

    fn len(&self) -> usize {
        self.data.len()
    }

    /// `push_heap` من hole إلى top بقيمة value. الوصول
    /// بـget/get_mut يلغي الفهرسة القابلة للانهيار؛ ثوابت
    /// heap تضمن حضور المواضع في كل نداء صالح، وغيابها
    /// يوقف الحلقة بلا إنهاء صرف بدل سلوك غير محدد.
    fn push_heap(&mut self, mut hole: usize, top: usize, value: ScoredUrl) {
        let mut parent = hole.saturating_sub(1) / 2;
        while hole > top {
            let Some(parent_value) = self.data.get(parent).copied() else {
                break;
            };
            if !self.comp(&parent_value, &value) {
                break;
            }
            if let Some(slot) = self.data.get_mut(hole) {
                *slot = parent_value;
            }
            hole = parent;
            parent = hole.saturating_sub(1) / 2;
        }
        if let Some(slot) = self.data.get_mut(hole) {
            *slot = value;
        }
    }

    fn push(&mut self, value: ScoredUrl) {
        self.data.push(value);
        let hole = self.data.len() - 1;
        self.push_heap(hole, 0, value);
    }

    /// `pop_heap` ثم إزالة القمة: يرجع عنصر القمة السابق.
    fn pop(&mut self) -> Option<ScoredUrl> {
        if self.data.is_empty() {
            return None;
        }
        let top = self.data.first().copied()?;
        let value = self.data.pop()?;
        if self.data.is_empty() {
            return Some(top);
        }
        // adjust_heap على [0, len) بقيمة value في الحفرة 0.
        let len = self.data.len();
        let mut hole = 0usize;
        let mut second = 2 * hole + 2;
        while second < len {
            // second يبدأ 2 ويتضاعف فsecond - 1 صالح
            // دائمًا بشرط الحلقة؛ get يلغي الفهرسة.
            let (Some(second_value), Some(previous_value)) = (
                self.data.get(second).copied(),
                self.data.get(second - 1).copied(),
            ) else {
                break;
            };
            let mut chosen = second;
            let mut chosen_value = second_value;
            if self.comp(&second_value, &previous_value) {
                chosen = second - 1;
                chosen_value = previous_value;
            }
            if let Some(slot) = self.data.get_mut(hole) {
                *slot = chosen_value;
            }
            hole = chosen;
            second = 2 * (chosen + 1);
        }
        if second == len {
            if let (Some(last_value), Some(slot)) =
                (self.data.get(len - 1).copied(), self.data.get_mut(hole))
            {
                *slot = last_value;
            }
            hole = len - 1;
        }
        self.push_heap(hole, 0, value);
        Some(top)
    }
}

/// `VectorDatabase`: قاعدة تفصل كلاسات التخزين وتعكس الاعتماد
/// لتعمل قاعدة متجهات مع SQLite أو تخزين ذاكرة بسيط أو ملفات
/// مسطحة أو أي تخزين فعال (تعليق الهيدر).
pub trait VectorDatabase {
    /// مكرر بيانات URL: يرجع لا شيء إن لم يبقَ شيء، وإلا
    /// يتقدم ويرجع التالي. في Rust يرجع نسخة مالكة لأن ملكية
    /// المكرر الأصلية (مؤشر لبيانات يملكها المكرر) حد ربط.
    type UrlDataIterator: Iterator<Item = UrlData>;

    /// يرجع عدد أبعاد تضمين المتوقع.
    fn get_embedding_dimensions(&self) -> usize;

    /// إدراج أو تحديث كل تضمينات مجموعة مقاطع URL الكاملة؛
    /// يرجع صوابًا عند النجاح.
    fn add_url_data(&mut self, url_data: UrlData) -> bool;

    /// إنشاء مكرر يخطو في عناصر قاعدة البيانات؛ قد يرجع لا
    /// شيء إن لم يوجد شيء. عند عدم فراغ `url_id_filter` يعطي
    /// المكرر الصفوف التي `url_id` لها في المجموعة فقط.
    fn make_url_data_iterator(
        &mut self,
        time_range_start: Option<Time>,
        url_id_filter: &[UrlId],
    ) -> Option<Self::UrlDataIterator>;

    /// `FindNearest`: يبحث قاعدة البيانات عن تضمينات قرب
    /// `query_embedding` ويرجع معلومات أين وجدت وكم قربت من
    /// الاستعلام. ترجمة حرفية من تنفيذ القاعدة الأساسية في
    /// الأصل؛ قياس الزمن والسجل VLOG حدا ربط.
    fn find_nearest(
        &mut self,
        time_range_start: Option<Time>,
        count: usize,
        search_params: &SearchParams,
        query_embedding: &Embedding,
        is_search_halted: &mut dyn FnMut() -> bool,
    ) -> SearchInfo {
        if count == 0 {
            return SearchInfo::default();
        }

        let Some(iterator) =
            self.make_url_data_iterator(time_range_start, &search_params.url_id_filter)
        else {
            return SearchInfo::default();
        };

        // الأبعاد متساوية دائمًا.
        debug_assert_eq!(
            query_embedding.get_data().len(),
            self.get_embedding_dimensions()
        );

        // يجب أن يكون لمقاطع مصدر التضمينات هذا العدد من
        // الكلمات على الأقل لتدخل البحث؛ الأقل تسجل صفرًا قصاد
        // تضمين الاستعلام.
        let min_passage_word_count =
            get_feature_parameters().search_passage_minimum_word_count as usize;

        let mut top_by_score = ScoredUrlPriorityQueue::new(false);
        let mut top_by_word_match_score = ScoredUrlPriorityQueue::new(true);

        let mut search_info = SearchInfo {
            completed: true,
            ..SearchInfo::default()
        };
        for url_data in iterator {
            if is_search_halted() {
                search_info.completed = false;
                break;
            }
            search_info.searched_url_count += 1;
            search_info.searched_embedding_count += url_data.passage_embeddings.len();

            let url_score = url_data.best_score_with(
                &mut search_info,
                search_params,
                query_embedding,
                min_passage_word_count,
            );

            top_by_score.push(ScoredUrl::new(
                url_data.url_id,
                url_data.visit_id,
                url_data.visit_time,
                url_score.score,
                url_score.word_match_score,
            ));
            while top_by_score.len() > count {
                top_by_score.pop();
            }

            top_by_word_match_score.push(ScoredUrl::new(
                url_data.url_id,
                url_data.visit_id,
                url_data.visit_time,
                url_score.score,
                url_score.word_match_score,
            ));
            while top_by_word_match_score.len() > count {
                top_by_word_match_score.pop();
            }
        }

        // أفرغ القائمتين في متجهين وارجع النتائج مرتبة تنازليًا
        // بالنتيجة.
        while let Some(scored_url) = top_by_score.pop() {
            search_info.scored_urls.push(scored_url);
        }
        while let Some(scored_url) = top_by_word_match_score.pop() {
            search_info.word_match_scored_urls.push(scored_url);
        }
        search_info.scored_urls.reverse();
        search_info.word_match_scored_urls.reverse();
        search_info
    }
}

/// مكرر `VectorDatabaseInMemory::MakeUrlDataIterator` البسيط:
/// يتخطى ما قبل `time_range_start` وما ليس في `url_id_filter`
/// غير الفارغ، بالترتيب نفسه.
pub struct InMemoryUrlDataIterator {
    data: std::vec::IntoIter<UrlData>,
    time_range_start: Option<Time>,
    url_id_filter: Vec<UrlId>,
}

impl Iterator for InMemoryUrlDataIterator {
    type Item = UrlData;

    fn next(&mut self) -> Option<UrlData> {
        for url_data in self.data.by_ref() {
            if let Some(start) = self.time_range_start {
                if url_data.visit_time < start {
                    continue;
                }
            }
            if !self.url_id_filter.is_empty() && !self.url_id_filter.contains(&url_data.url_id) {
                continue;
            }
            return Some(url_data);
        }
        None
    }
}

/// `VectorDatabaseInMemory`: مخزن متجهات في الذاكرة يدعم
/// البحث والحفظ في مخزن دائم آخر.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct VectorDatabaseInMemory {
    data: Vec<UrlData>,
}

impl VectorDatabaseInMemory {
    pub fn new() -> Self {
        Self::default()
    }

    /// `SaveTo(database)`: يحفظ بيانات هذا المخزن في مخزن آخر
    /// معطى؛ أغلب التنفيذات لا تحتاجه لكنه مفيد لمخزن ذاكرة
    /// يعمل مع قاعدة خلفية منفصلة على تسلسل عامل. الأصل ينقل
    /// كل عنصر ثم يفرّغ؛ هنا التكرار على نسخ لأن `add_url_data`
    /// في Rust تأخذ ملكية، والنتيجة المرئية نفسها.
    pub fn save_to<D: VectorDatabase>(&mut self, database: &mut D) {
        for url_data in self.data.drain(..) {
            database.add_url_data(url_data);
        }
    }
}

impl VectorDatabase for VectorDatabaseInMemory {
    type UrlDataIterator = InMemoryUrlDataIterator;

    fn get_embedding_dimensions(&self) -> usize {
        // قصر دائرة الأصل نفسه: فارغ أو أول تضمين غائب
        // يرجع صفرًا؛ first يلغي الفهرسة القابلة للانهيار.
        self.data
            .first()
            .and_then(|first| first.passage_embeddings.first())
            .and_then(|first_embedding| first_embedding.as_ref())
            .map(|passage_embedding| passage_embedding.embedding.get_data().len())
            .unwrap_or(0)
    }

    fn add_url_data(&mut self, url_data: UrlData) -> bool {
        // CHECK_EQ في الأصل: المقاطع والتضمينات 1:1 عقد منشئ
        // البيانات، كسره ليس خطأ تشغيل عاديًا.
        assert_eq!(
            url_data.passages.passages_size(),
            url_data.passage_embeddings.len()
        );
        if !self.data.is_empty() {
            for passage_embedding in &url_data.passage_embeddings {
                let Some(passage_embedding) = passage_embedding else {
                    continue;
                };
                // كل تضمينات قاعدة البيانات يجب أن تتساوى
                // أبعادها: CHECK_EQ في الأصل.
                assert_eq!(
                    passage_embedding.embedding.get_data().len(),
                    self.get_embedding_dimensions()
                );
            }
        }

        self.data.push(url_data);
        true
    }

    fn make_url_data_iterator(
        &mut self,
        time_range_start: Option<Time>,
        url_id_filter: &[UrlId],
    ) -> Option<InMemoryUrlDataIterator> {
        if self.data.is_empty() {
            return None;
        }
        Some(InMemoryUrlDataIterator {
            data: self.data.clone().into_iter(),
            time_range_start,
            url_id_filter: url_id_filter.to_vec(),
        })
    }
}

/// `SplitQueryToTerms`: أداة تقسيم استعلام إلى مصطلحات بحث
/// منفصلة. `stop_words_hashes` في الأصل `absl::flat_hash_set`
/// وهاش المصطلح حد ربط `Fingerprint32` (عيب HEMB-05)؛
/// الإنتاج يمرر مجموعة فارغة.
pub fn split_query_to_terms(
    fingerprint: &dyn Fingerprint32,
    stop_words_hashes: &HashSet<u32>,
    raw_query: &str,
    min_term_length: usize,
) -> Vec<String> {
    // قد يسمح الإعداد بمصطلحات صفرية الطول، لكن السلاسل
    // الفارغة لا تنفع في البحث أبدًا فالحد الفعال حينها واحد.
    let min_term_length = if min_term_length > 0 {
        min_term_length
    } else {
        1
    };
    let query = to_lower_ascii(raw_query);
    let mut query_terms = Vec::new();

    for token in tokenize(&query) {
        let term_view = trim_term_view(token);
        if term_view.len() >= min_term_length
            && !stop_words_hashes.contains(&hash_string(fingerprint, term_view))
        {
            query_terms.push(term_view.to_string());
        }
    }

    query_terms
}

/// `IsCharNonAscii(c)`.
fn is_char_non_ascii(byte: u8) -> bool {
    byte & 0x80 != 0
}

/// `EraseNonAsciiCharacters(std::string&)`: يزيل الحروف غير
/// ASCII تدميريًا من مقطع واحد.
pub fn erase_non_ascii_characters_in_place(passage: &mut String) {
    let mut bytes = passage.as_bytes().to_vec();
    // حقن مسافات تجنبًا لجسر المصطلحات؛ حتى إن فصل ما كان
    // مصطلحًا واحدًا بتحويلات حروف مثالية فلن يخلق بقعة عمياء
    // للبحث لأن الاستعلام يحوّل بالطريقة نفسها تمامًا فتطابق
    // المصطلحات المنفصلة. بلا المسافات قد تُجسر المصطلحات
    // وتصعب إيجاده (تعليق الأصل).
    // get/get_mut يلغيان الفهرسة القابلة للانهيار دون
    // تغيير مرور حقن المسافات في الأصل.
    let mut i = 1;
    while i < bytes.len() {
        let current_is_non_ascii = bytes.get(i).copied().is_some_and(is_char_non_ascii);
        let previous_is_non_ascii = bytes.get(i - 1).copied().is_some_and(is_char_non_ascii);
        if current_is_non_ascii && !previous_is_non_ascii {
            // لا يغيّر هذا حرفًا غير ASCII عند المؤشر 0 أبدًا
            // لأنه غير لازم؛ حرف المؤشر 1 إما ASCII فيصير
            // الأول الجديد أو غير ASCII فيزال مع الأول.
            if let Some(byte) = bytes.get_mut(i) {
                *byte = b' ';
            }

            // تخطَّ بايتات غير ASCII التالية مباشرة؛ تزال أدناه
            // بعد مرور حقن المسافات.
            while bytes.get(i + 1).copied().is_some_and(is_char_non_ascii) {
                i += 1;
            }
        }
        i += 1;
    }

    // امحُ كل حروف غير ASCII الباقية.
    bytes.retain(|byte| !is_char_non_ascii(*byte));
    // الباقي ASCII صرف من نص صالح فهو UTF-8 صالح دائمًا؛
    // الفراغ عند الاستحالة بلا موضع إنهاء صرف.
    *passage = String::from_utf8(bytes).unwrap_or_default();
}

/// `EraseNonAsciiCharacters(std::vector<std::string>&)`: يزيل
/// الحروف غير ASCII تدميريًا من مقاطع كثيرة.
pub fn erase_non_ascii_characters(passages: &mut [String]) {
    for passage in passages {
        erase_non_ascii_characters_in_place(passage);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `DeterministicEmbedding(value)` في اختبار الأصل:
    /// تطبيع {1, value, 0} وعدد كلمات 10. الأصل يستعمل
    /// `.value()` على optional التطبيع؛ هنا match بلا إنهاء
    /// صرف في الاختبار إلا فشل تأكيد.
    fn deterministic_embedding(value: f32) -> PassageEmbedding {
        let normalized = match Embedding::normalize(vec![1.0, value, 0.0]) {
            Some(normalized) => normalized,
            None => panic!("normalize of non-zero vector"),
        };
        PassageEmbedding {
            embedding: Embedding::new(normalized),
            word_count: 10,
        }
    }

    fn no_halt() -> impl FnMut() -> bool {
        || false
    }

    /// انعكاس Constructs.
    #[test]
    fn constructs() {
        let _database = VectorDatabaseInMemory::new();
    }

    /// انعكاس EraseNonAsciiCharacters ببياناته وترتيبه.
    /// الحرف غير ASCII في الأصل مسافة عريضة (U+2003) مكررة
    /// و∅؛ منسوخة كما هي.
    #[test]
    fn erase_non_ascii_characters_cases() {
        {
            let mut s = "passage with non-ASCII∅character".to_string();
            erase_non_ascii_characters_in_place(&mut s);
            assert_eq!(s, "passage with non-ASCII character");
        }
        {
            let mut s = "passage with consecutive non-ASCII\u{2003}\u{2003}\u{2003}\u{2003}spaces"
                .to_string();
            erase_non_ascii_characters_in_place(&mut s);
            assert_eq!(s, "passage with consecutive non-ASCII spaces");
        }
        {
            // مسافات غير ASCII فقط تصير فراغًا.
            let mut s = "\u{2003}\u{2003}\u{2003}\u{2003}".to_string();
            erase_non_ascii_characters_in_place(&mut s);
            assert_eq!(s, "");
        }
        {
            let mut s = "a\u{2003}\u{2003}\u{2003}\u{2003}".to_string();
            erase_non_ascii_characters_in_place(&mut s);
            assert_eq!(s, "a ");
        }
        {
            let mut s = "\u{2003}\u{2003}\u{2003}\u{2003}a".to_string();
            erase_non_ascii_characters_in_place(&mut s);
            assert_eq!(s, "a");
        }
        {
            let mut s = "\u{2003}\u{2003}a\u{2003}\u{2003}".to_string();
            erase_non_ascii_characters_in_place(&mut s);
            assert_eq!(s, "a ");
        }
    }

    /// انعكاس EmbeddingOperations.
    #[test]
    fn embedding_operations() {
        let a = Embedding::new(vec![1.0, 0.0, 0.0]);
        let b = Embedding::new(vec![1.0, 0.0, 0.0]);
        assert_eq!(a.score_with(&b), 1.0);

        // تحقق أن التضمينات الأكثر تشابهًا نتائجها أعلى.
        assert!(
            deterministic_embedding(5.0)
                .embedding
                .score_with(&deterministic_embedding(4.0).embedding)
                > deterministic_embedding(5.0)
                    .embedding
                    .score_with(&deterministic_embedding(3.0).embedding)
        );
        assert!(
            deterministic_embedding(5.0)
                .embedding
                .score_with(&deterministic_embedding(6.0).embedding)
                > deterministic_embedding(5.0)
                    .embedding
                    .score_with(&deterministic_embedding(7.0).embedding)
        );
    }

    /// انعكاس BestScoreWith ببياناته وترتيبه.
    #[test]
    fn best_score_with_cases() {
        let mut search_info = SearchInfo::default();
        let mut search_params = SearchParams {
            word_match_required_term_ratio: 0.0,
            ..SearchParams::default()
        };

        let mut url_data = UrlData::new(1, 1, Time::from_micros(1_000_000));
        url_data
            .passages
            .add_passages("some deterministic passage".to_string());
        url_data
            .passages
            .add_passages("more text in another passage".to_string());
        url_data
            .passages
            .add_passages("some deterministic passage with non-ASCII ∅ character".to_string());
        url_data
            .passage_embeddings
            .push(Some(deterministic_embedding(0.0)));
        url_data
            .passage_embeddings
            .push(Some(deterministic_embedding(1.0)));
        url_data
            .passage_embeddings
            .push(Some(deterministic_embedding(2.0)));

        let query_embedding = deterministic_embedding(0.0).embedding;
        let url_score =
            url_data.best_score_with(&mut search_info, &search_params, &query_embedding, 0);
        assert_eq!(search_info.skipped_nonascii_passage_count, 1);
        assert_eq!(url_score.score, 1.0);
        assert_eq!(url_score.word_match_score, 0.0);

        // خصائص تعزيز النتيجة الأساسية، منها انتشار مصطلحات
        // الاستعلام عبر مقاطع منفصلة متعددة.
        search_params.query_terms = vec![
            "some".to_string(),
            "passage".to_string(),
            "absent".to_string(),
        ];
        let boosted_score =
            url_data.best_score_with(&mut search_info, &search_params, &query_embedding, 0);
        assert!(url_score.score < boosted_score.score);
        assert_eq!(
            url_score.score,
            boosted_score.score - boosted_score.word_match_score
        );

        search_params.word_match_max_term_count = 5;
        search_params.query_terms = vec![
            "some".to_string(),
            "passage".to_string(),
            "more".to_string(),
            "another".to_string(),
            "absent".to_string(),
        ];
        let across_score =
            url_data.best_score_with(&mut search_info, &search_params, &query_embedding, 0);
        assert!(boosted_score.score < across_score.score);
    }

    /// انعكاس FindNearest ببياناته وترتيبه.
    #[test]
    fn find_nearest_cases() {
        let mut database = VectorDatabaseInMemory::new();
        for i in 0..10usize {
            let mut url_data = UrlData::new(
                i as UrlId + 1,
                i as VisitId + 1,
                Time::from_micros(1_000_000),
            );
            url_data
                .passages
                .add_passages("some deterministic passage".to_string());
            url_data
                .passage_embeddings
                .push(Some(deterministic_embedding(i as f32)));
            database.add_url_data(url_data);
        }
        let search_params = SearchParams::default();
        {
            let scored_urls = database
                .find_nearest(
                    None,
                    3,
                    &search_params,
                    &deterministic_embedding(0.0).embedding,
                    &mut no_halt(),
                )
                .scored_urls;
            let url_ids: Vec<UrlId> = scored_urls.iter().map(|url| url.url_id).collect();
            assert_eq!(url_ids, vec![1, 2, 3]);
        }
        {
            let scored_urls = database
                .find_nearest(
                    None,
                    3,
                    &search_params,
                    &deterministic_embedding(20.0).embedding,
                    &mut no_halt(),
                )
                .scored_urls;
            let url_ids: Vec<UrlId> = scored_urls.iter().map(|url| url.url_id).collect();
            assert_eq!(url_ids, vec![10, 9, 8]);
        }
    }

    /// انعكاس FindNearestWordMatchBoosting ببياناته وترتيبه
    /// وقيمه الحرفية.
    #[test]
    fn find_nearest_word_match_boosting() {
        let mut database = VectorDatabaseInMemory::new();

        let mut url_data1 = UrlData::new(1, 1, Time::from_micros(1_000_000));
        url_data1
            .passages
            .add_passages("some deterministic passage".to_string());
        url_data1
            .passage_embeddings
            .push(Some(deterministic_embedding(0.0)));
        database.add_url_data(url_data1);

        let mut url_data2 = UrlData::new(2, 2, Time::from_micros(1_000_000));
        url_data2
            .passages
            .add_passages("hello hello world world world world world".to_string());
        url_data2
            .passage_embeddings
            .push(Some(deterministic_embedding(0.0)));
        database.add_url_data(url_data2);

        // مقطع غير ASCII لإظهار CHECKات داخلية آمنة.
        let mut url_data3 = UrlData::new(3, 3, Time::from_micros(1_000_000));
        url_data3.passages.add_passages(
            "this is some deterministic non-ASCII passage, scores ∅, gets skipped".to_string(),
        );
        url_data3
            .passage_embeddings
            .push(Some(deterministic_embedding(0.0)));
        database.add_url_data(url_data3);

        let mut search_params = SearchParams {
            word_match_minimum_embedding_score: 0.0,
            word_match_limit: 4,
            word_match_score_boost_factor: 0.1,
            word_match_max_term_count: 8,
            word_match_required_term_ratio: 0.0,
            query_terms: vec!["gets".to_string(), "skipped".to_string()],
            ..SearchParams::default()
        };

        // بحث تضمين أساسي بلا مصطلحات استعلام يعطي نتيجة تضمين
        // مسطحة.
        let query_embedding = deterministic_embedding(0.0).embedding;
        let mut scored_urls = database
            .find_nearest(None, 3, &search_params, &query_embedding, &mut no_halt())
            .scored_urls;
        assert_eq!(scored_urls.len(), 3);
        assert_eq!(scored_urls[0].score, 1.0);
        assert_eq!(scored_urls[1].score, 1.0);
        assert_eq!(scored_urls[2].score, 0.0);
        assert_eq!(scored_urls[2].word_match_score, 0.0);

        // حتى بنتيجة تشابه تضمين صفرية يمكن تطبيق بحث مطابقة
        // الكلمات النصي عند تفعيله.
        search_params.word_match_search_non_ascii_passages = true;
        scored_urls = database
            .find_nearest(None, 3, &search_params, &query_embedding, &mut no_halt())
            .scored_urls;
        assert_eq!(scored_urls[0].score, 1.0);
        assert_eq!(scored_urls[1].score, 1.0);
        assert!(scored_urls[2].score > 0.0);
        assert!(scored_urls[2].word_match_score > 0.0);
        search_params.word_match_search_non_ascii_passages = false;

        // (0.1 * 1 / 4) * 3 مصطلحات = 0.075، مطبعة بالقسمة
        // على (smooth + طول مصطلحات الاستعلام) = 0.075 / 9.
        search_params.query_terms = [
            "some",
            "deterministic",
            "passage",
            "and",
            "other",
            "nonboosting",
            "query",
            "terms",
        ]
        .iter()
        .map(|term| term.to_string())
        .collect();
        scored_urls = database
            .find_nearest(None, 3, &search_params, &query_embedding, &mut no_halt())
            .scored_urls;
        assert_eq!(scored_urls[0].url_id, 1);
        assert_eq!(scored_urls[1].url_id, 2);
        assert_eq!(scored_urls[2].url_id, 3);
        assert_eq!(scored_urls[0].score, 1.008_333_3_f32); // 1.008333333f في الأصل
        assert_eq!(scored_urls[1].score, 1.0);
        assert_eq!(scored_urls[2].score, 0.0);

        // مصطلح واحد زائد فلا تعزيز إطلاقًا.
        search_params.query_terms = [
            "some",
            "deterministic",
            "passage",
            "and",
            "other",
            "nonboosting",
            "query",
            "terms",
            "extra",
        ]
        .iter()
        .map(|term| term.to_string())
        .collect();
        scored_urls = database
            .find_nearest(None, 3, &search_params, &query_embedding, &mut no_halt())
            .scored_urls;
        assert_eq!(scored_urls[0].url_id, 1);
        assert_eq!(scored_urls[1].url_id, 2);
        assert_eq!(scored_urls[2].url_id, 3);
        assert_eq!(scored_urls[0].score, 1.0);
        assert_eq!(scored_urls[1].score, 1.0);
        assert_eq!(scored_urls[2].score, 0.0);

        // (0.1 * 2 / 4) + (0.1 * 4 / 4) رغم ظهور world خمس
        // مرات لأن العدّ محدد بالمقام، مقسومًا للتطبيع:
        // 0.15 / (1 + 2) = 0.05.
        search_params.query_terms = vec!["hello".to_string(), "world".to_string()];
        scored_urls = database
            .find_nearest(None, 3, &search_params, &query_embedding, &mut no_halt())
            .scored_urls;
        assert_eq!(scored_urls[0].url_id, 2);
        assert_eq!(scored_urls[1].url_id, 1);
        assert_eq!(scored_urls[2].url_id, 3);
        assert_eq!(scored_urls[0].score, 1.05f32);
        assert_eq!(scored_urls[1].score, 1.0);
        assert_eq!(scored_urls[2].score, 0.0);
    }

    /// انعكاس SearchCanBeHaltedEarly.
    #[test]
    fn search_can_be_halted_early() {
        let mut database = VectorDatabaseInMemory::new();
        for i in 0..3usize {
            let mut url_data = UrlData::new(
                i as UrlId + 1,
                i as VisitId + 1,
                Time::from_micros(1_000_000),
            );
            for j in 0..3usize {
                url_data
                    .passages
                    .add_passages("a deterministic passage".to_string());
                url_data
                    .passage_embeddings
                    .push(Some(deterministic_embedding((i * 3 + j) as f32)));
            }
            database.add_url_data(url_data);
        }
        let query = deterministic_embedding(0.0).embedding;
        let search_params = SearchParams::default();

        // بحث عادي بنتائج كاملة.
        {
            let scored_urls = database
                .find_nearest(None, 3, &search_params, &query, &mut no_halt())
                .scored_urls;
            assert_eq!(scored_urls.len(), 3);
        }

        // بحث موقوف بنتائج أقل: العدّاد يزيد كل فحص ويوقف بعد
        // تجاوز 2 كما lambda الأصل.
        {
            let mut counter = 0usize;
            let mut halt = || {
                counter += 1;
                counter > 2
            };
            let scored_urls = database
                .find_nearest(None, 3, &search_params, &query, &mut halt)
                .scored_urls;
            assert_eq!(scored_urls.len(), 2);
        }
    }

    /// انعكاس TimeRangeNarrowsSearchResult ببياناته وترتيبه.
    #[test]
    fn time_range_narrows_search_result() {
        let now = Time::from_micros(1_000_000_000);
        let mut database = VectorDatabaseInMemory::new();
        for i in 0..3i64 {
            let mut url_data = UrlData::new(i + 1, i + 1, now.plus_minutes(i));
            for j in 0..3i64 {
                url_data
                    .passages
                    .add_passages("some deterministic passage".to_string());
                url_data
                    .passage_embeddings
                    .push(Some(deterministic_embedding((i * 3 + j) as f32)));
            }
            database.add_url_data(url_data);
        }
        let query = deterministic_embedding(0.0).embedding;
        let search_params = SearchParams::default();

        let count_at = |database: &mut VectorDatabaseInMemory, start: Option<Time>| {
            database
                .find_nearest(start, 3, &search_params, &query, &mut no_halt())
                .scored_urls
                .len()
        };
        assert_eq!(count_at(&mut database, None), 3);
        assert_eq!(count_at(&mut database, Some(now)), 3);
        assert_eq!(count_at(&mut database, Some(now.plus_seconds(30))), 2);
        assert_eq!(count_at(&mut database, Some(now.plus_seconds(90))), 1);
        assert_eq!(count_at(&mut database, Some(now.plus_minutes(2))), 1);
        assert_eq!(count_at(&mut database, Some(now.plus_seconds(121))), 0);
    }

    /// انعكاس WordMatchBoostProtoDataTest بقيم ملف بيانات
    /// الأصل: حالة واحدة بلا كلمات إيقاف. قراءة الملف وتحليله
    /// في وحدة proto، وهنا قيمه كما فُكّت من بايتاته.
    /// `HashString` حد ربط فبديل اختبار يعيد صفرًا؛ مجموعة
    /// الإيقاف فارغة فلا يؤثر.
    #[test]
    fn word_match_boost_proto_data_test() {
        struct ZeroFingerprint;
        impl Fingerprint32 for ZeroFingerprint {
            fn fingerprint32(&self, _s: &str) -> u32 {
                0
            }
        }

        // params الحالة: minimum_embedding_score غائب = 0،
        // score_boost_factor ‏0.2، word_match_limit ‏5،
        // smoothing_factor ‏1، minimum_term_length غائب = 0،
        // max_term_count ‏3، required_term_ratio ‏1.
        let mut database = VectorDatabaseInMemory::new();
        let mut search_params = SearchParams {
            word_match_minimum_embedding_score: 0.0,
            word_match_limit: 5.0f32 as usize,
            word_match_score_boost_factor: 0.2,
            word_match_smoothing_factor: 1.0f32 as usize,
            word_match_max_term_count: 3,
            word_match_required_term_ratio: 1.0,
            ..SearchParams::default()
        };
        let passages = [
            "this is an example passage",
            "this example passage matches the test query term 'query'",
            "all of this test data is for test, test, testing!",
        ];
        let mut url_data = UrlData::new(1, 1, Time::from_micros(1_000_000));
        for passage in passages {
            url_data.passages.add_passages(passage.to_string());
            url_data
                .passage_embeddings
                .push(Some(deterministic_embedding(0.0)));
        }
        database.add_url_data(url_data);

        // بحث تضمين أساسي بلا مصطلحات يعطي 1.0.
        let query_embedding = deterministic_embedding(0.0).embedding;
        let mut scored_urls = database
            .find_nearest(
                None,
                1,
                &SearchParams::default(),
                &query_embedding,
                &mut no_halt(),
            )
            .scored_urls;
        assert_eq!(scored_urls.len(), 1);
        assert_eq!(scored_urls[0].score, 1.0);

        search_params.query_terms = split_query_to_terms(
            &ZeroFingerprint,
            &HashSet::new(),
            "example test query",
            0.0f32 as usize,
        );
        scored_urls = database
            .find_nearest(None, 1, &search_params, &query_embedding, &mut no_halt())
            .scored_urls;
        assert_eq!(scored_urls.len(), 1);
        // نتيجة التضمين بلا تعزيز 1.0؛ اطرحها لتحديد التعزيز.
        let word_match_boost = scored_urls[0].score - 1.0;
        assert_eq!(word_match_boost, 0.080_000_04_f32); // 0.080000043 في بيانات الأصل
    }

    /// CHECK_EQ حجم المقاطع والتضمينات في AddUrlData.
    #[test]
    #[should_panic]
    fn add_url_data_checks_passages_embeddings_size() {
        let mut database = VectorDatabaseInMemory::new();
        let mut url_data = UrlData::new(1, 1, Time::from_micros(0));
        url_data.passages.add_passages("passage".to_string());
        database.add_url_data(url_data);
    }

    /// CHECK_EQ أبعاد التضمينات في AddUrlData عند وجود بيانات
    /// سابقة.
    #[test]
    #[should_panic]
    fn add_url_data_checks_embedding_dimensions() {
        let mut database = VectorDatabaseInMemory::new();
        let mut first = UrlData::new(1, 1, Time::from_micros(0));
        first.passages.add_passages("passage".to_string());
        first
            .passage_embeddings
            .push(Some(deterministic_embedding(0.0)));
        database.add_url_data(first);

        let mut second = UrlData::new(2, 2, Time::from_micros(0));
        second.passages.add_passages("passage".to_string());
        second.passage_embeddings.push(Some(PassageEmbedding {
            embedding: Embedding::new(vec![1.0, 0.0]),
            word_count: 10,
        }));
        database.add_url_data(second);
    }

    /// لا اختبار أصلي مباشر؛ تقسيم الاستعلام وترشيح كلمات
    /// الإيقاف وحد الطول الأدنى كما فروع الأصل.
    #[test]
    fn split_query_to_terms_cases() {
        struct LengthFingerprint;
        impl Fingerprint32 for LengthFingerprint {
            fn fingerprint32(&self, s: &str) -> u32 {
                s.len() as u32
            }
        }
        // تخفيض، محددات، تقليم، وحد طول صفر يصير واحدًا.
        assert_eq!(
            split_query_to_terms(
                &LengthFingerprint,
                &HashSet::new(),
                "Hello, (WORLD); test.",
                0
            ),
            vec!["hello".to_string(), "world".to_string(), "test".to_string()]
        );
        assert_eq!(
            split_query_to_terms(&LengthFingerprint, &HashSet::new(), "a bb ccc", 2),
            vec!["bb".to_string(), "ccc".to_string()]
        );
        // كلمة إيقاف بهاش طولها 2 تحذف bb.
        let mut stop_words_hashes = HashSet::new();
        stop_words_hashes.insert(2u32);
        assert_eq!(
            split_query_to_terms(&LengthFingerprint, &stop_words_hashes, "a bb ccc", 1),
            vec!["a".to_string(), "ccc".to_string()]
        );
    }
}
