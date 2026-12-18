// Copyright (c) 2026 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

// Based on Chromium code subject to the following license:
// Copyright 2024 The Chromium Authors
// Use of this source code is governed by a BSD-style license that can be
// found in the LICENSE file.

//! Service مكوّن history_embeddings — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)، الملفات:
//! - `components/history_embeddings/content/history_embeddings_service.h`
//! - `components/history_embeddings/content/history_embeddings_service.cc`
//! - اختباره `content/history_embeddings_service_unittest.cc`
//!
//! المترجم حرفيًا قرارات الخدمة النقية: `QueryFiltered` بقيمه،
//! و`GetScoreThreshold` بفروعها، وبناء `SearchParams` من
//! `FeatureParameters` بترتيب إسنادات `Search` وتحويلاتها،
//! و`QueryIsFiltered`، وتقدم معرف جلسة `base::Token` ببتات
//! تسلسله، وترشيح `OnSearchCompleted` بعتبتيه وحدّه وعدّادات
//! مقاييسه، وعدّ كلمات `ProcessAndStorePassages`، ودمج
//! `OnPassagesEmbeddingsComputed`، وتوسيع نتائج `Storage::
//! Search` وإزالة تكرارها، وقرار `HandleHistoryDeletions`،
//! وحالات أولوية/استعمال خدمة تضمينات الصفحة.
//!
//! حدود ربط Chromium بلا تنفيذ مخترع (عيب HEMB-02): KeyedService
//! وHistoryService وPageEmbeddingsService والمضمّن وOSCrypt
//! وSequenceBound والتخزين على تسلسل عامل والمهام وردود
//! النداء والمقاييس UMA و`base::Token` العشوائي وتحليله
//! النصي. لا سيرفر لهذا المكوّن في السورس؛ النموذج محلي عبر
//! passage_embeddings حد ربط.
//!
//! مواضع الإيقاف: CHECKات منشئ الخدمة و`OnQueryEmbeddingComputed`
//! و`ProcessAndStorePassages` و`OnPassagesEmbeddingsComputed`
//! بـ`assert!` واختبارات should_panic، و`optional::value()` في
//! توسيع النتائج بـ`assert!` موثق.

use std::collections::HashSet;

use crate::chromium_types::Embedding;
use crate::chromium_types::{is_string_ascii, EmbedderMetadata, Fingerprint32, UrlId, VisitId};
use crate::history_embeddings_features::FeatureParameters;
use crate::history_embeddings_search::{count_words, ScoredUrlRow};
use crate::vector_database::{
    erase_non_ascii_characters, erase_non_ascii_characters_in_place, split_query_to_terms,
    PassageEmbedding, ScoredUrl, SearchParams, UrlData,
};

/// `QueryFiltered`: يقابل تعداد مقياس UMA
/// `EmbeddingsQueryFiltered` في
/// tools/metrics/histograms/metadata/history/enums.xml. القيم
/// مسجلة في UMA فلا يعاد استعمالها أو تخطيها، وترتيبها لا
/// يحتاج زمنيًا لكن الهويات ثابتة (تعليق الأصل). الاستعمال
/// الحالي في `QueryIsFiltered` يقتصر على NOT_FILTERED و
/// FILTERED_NOT_ASCII؛ الباقي قيم تاريخية محفوظة.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QueryFiltered {
    NotFiltered = 0,
    FilteredNotAscii = 1,
    FilteredPhraseMatch = 2,
    FilteredTermMatch = 3,
    FilteredOneWordHashMatch = 4,
    FilteredTwoWordHashMatch = 5,
    EnumCount = 6,
}

/// اسم مقياس `RecordQueryFiltered`.
pub const QUERY_FILTERED_HISTOGRAM: &str = "History.Embeddings.QueryFiltered";

/// `GetScoreThreshold(embedder_metadata)`: عند ضبط
/// `kSearchScoreThreshold` ‏<0 تستعمل عتبة بيانات النموذج
/// الوصفية، وإن لم تحددها البيانات أيضًا (نماذج قديمة لا
/// تحدد) تستعمل 0.9. هكذا يمكن لFinch وسطر الأوامر تجاوز
/// العتبة عند اللزوم مع ضمان استعمال مستخدمين بنماذج مختلفة
/// عتبة نموذجهم الصحيحة. 0.9 كانت العتبة الصحيحة للنموذج
/// الأصلي قبل إضافة العتبة للبيانات الوصفية (تعليقات الأصل).
/// `feature_parameters` مدخل بدل قراءة الحالة العامة حتى
/// تكون القرارات قابلة للاختبار؛ المنادي يمرر
/// `get_feature_parameters()`.
pub fn get_score_threshold(
    feature_parameters: &FeatureParameters,
    embedder_metadata: Option<&EmbedderMetadata>,
) -> f32 {
    if feature_parameters.search_score_threshold >= 0.0 {
        return feature_parameters.search_score_threshold as f32;
    }
    if let Some(metadata) = embedder_metadata {
        if let Some(threshold) = metadata.search_score_threshold {
            return threshold as f32;
        }
    }
    0.9
}

/// `HistoryEmbeddingsService::kSessionIdSequenceBits`: عدد
/// بتات منخفضة الرتبة تستعمل في session_id لرقم التسلسل.
pub const SESSION_ID_SEQUENCE_BITS: u64 = 16;
/// `kSessionIdSequenceBitMask`.
pub const SESSION_ID_SEQUENCE_BIT_MASK: u64 = (1 << SESSION_ID_SEQUENCE_BITS) - 1;

/// `base::Token` بقدر استعمال معرف الجلسة: ‏128 بتًا في
/// نصفي high/low. الإنشاء العشوائي والتحليل النصي والتحويل
/// لنص حدود ربط Chromium (عيب HEMB-02)؛ تقدم التسلسل هنا.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Token {
    pub high: u64,
    pub low: u64,
}

impl Token {
    pub fn new(high: u64, low: u64) -> Self {
        Self { high, low }
    }
}

/// تقدم معرف جلسة في `Search`: يبدأ رقم تسلسل أقل 16 بتًا من
/// صفر في token عشوائي جديد؛ إن حضر بحث سابق وsession_id له
/// غير فارغ وحلّل بنجاح استعمل token السابق وزاد رقم
/// التسلسل سامحًا بفيضه للبتات الأعلى التالية. `random_token`
/// و`parsed_previous` مدخلا حد ربط (`base::Token::CreateRandom`
/// و`FromString`)، و`has_previous_session_id` يقابل فحص
/// `previous_search_result && !session_id.empty()`.
pub fn advance_session_token(
    random_token: Token,
    has_previous_session_id: bool,
    parsed_previous: Option<Token>,
) -> Token {
    let mut token = random_token;
    // ابدأ رقم تسلسل أقل 16 بتًا من صفر.
    token.low &= !SESSION_ID_SEQUENCE_BIT_MASK;
    if has_previous_session_id {
        if let Some(parsed) = parsed_previous {
            token = parsed;
            // زد رقم التسلسل سامحًا بفيضه للبتات الأعلى
            // التالية. wrapping_add يقابل فيض unsigned في
            // الأصل؛ += كان ينهي debug عند low = u64::MAX.
            token.low = token.low.wrapping_add(1);
        }
    }
    token
}

/// بناء `SearchParams` وتهيئة الاستعلام في `Search` بترتيب
/// الأصل: علما غير ASCII أولًا، محو غير ASCII من الاستعلام
/// إن طلب، ثم قيم مطابقة الكلمات بتحويلات `double` إلى
/// `float` و`int` إلى `size_t` كما إسنادات C++، ثم مرشح
/// المعرفات. يرجع البارامترات والاستعلام المعدّل؛ الاستعلام
/// الخام يبقى في `SearchResult.query` عند المنادي.
pub fn search_params_from_feature_parameters(
    feature_parameters: &FeatureParameters,
    query: &str,
    url_id_filter: Vec<UrlId>,
) -> (SearchParams, String) {
    // علما غير ASCII أولًا كما ترتيب إسنادات الأصل، ثم محو
    // غير ASCII من الاستعلام إن طلب، ثم بقية القيم.
    let erase_non_ascii_characters = feature_parameters.erase_non_ascii_characters;
    let word_match_search_non_ascii_passages =
        feature_parameters.word_match_search_non_ascii_passages;
    // TODO الأصل (brave-browser#61789): انقل هذا داخل تنفيذات
    // المضمّن حين لا تعود مغلفة في SchedulingEmbedder؛ إزالة
    // غير ASCII في المضمّن قد ترفض استعلامًا ذا حرف غير ASCII
    // في QueryIsFiltered أدناه مخفضة فرص نتيجة ذات معنى.
    let mut query = query.to_string();
    if erase_non_ascii_characters {
        erase_non_ascii_characters_in_place(&mut query);
    }
    let search_params = SearchParams {
        query_terms: Vec::new(),
        word_match_minimum_embedding_score: feature_parameters.word_match_min_embedding_score
            as f32,
        word_match_score_boost_factor: feature_parameters.word_match_score_boost_factor as f32,
        word_match_limit: feature_parameters.word_match_limit as usize,
        word_match_smoothing_factor: feature_parameters.word_match_smoothing_factor as usize,
        word_match_max_term_count: feature_parameters.word_match_max_term_count as usize,
        word_match_required_term_ratio: feature_parameters.word_match_required_term_ratio as f32,
        erase_non_ascii_characters,
        word_match_search_non_ascii_passages,
        url_id_filter,
    };
    (search_params, query)
}

/// `QueryIsFiltered(raw_query, search_params)`: يرجع صوابًا إن
/// وجب ترشيح الاستعلام؛ إن خطأ ضُبطت مصطلحات
/// `search_params`. يرجع أيضًا حالة `QueryFiltered` المسجلة
/// مقياسًا في الأصل. مجموعة كلمات الإيقاف فارغة في الإنتاج
/// كما الأصل، وهاشها حد ربط.
pub fn query_is_filtered(
    fingerprint: &dyn Fingerprint32,
    feature_parameters: &FeatureParameters,
    raw_query: &str,
    search_params: &mut SearchParams,
) -> (bool, QueryFiltered) {
    if !is_string_ascii(raw_query) {
        return (true, QueryFiltered::FilteredNotAscii);
    }
    let min_term_length = feature_parameters.word_match_min_term_length as usize;
    let query_terms =
        split_query_to_terms(fingerprint, &HashSet::new(), raw_query, min_term_length);
    search_params.query_terms = query_terms;
    (false, QueryFiltered::NotFiltered)
}

/// عدّادات مقاييس `OnSearchCompleted` القرارية.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SearchCompletionMetrics {
    /// `History.Embeddings.NumUrlsDiscardedForLowScore`.
    pub num_urls_discarded_for_low_score: usize,
    /// `History.Embeddings.NumUrlsAddedByWordMatch`.
    pub num_urls_added_by_word_match: usize,
    /// `History.Embeddings.NumUrlsKeptByWordMatch`.
    pub num_urls_kept_by_word_match: usize,
    /// `History.Embeddings.NumUrlsMatched`.
    pub num_urls_matched: usize,
}

/// ترشيح `OnSearchCompleted` حرفيًا: إبقاء صف إن تجاوزت نتيجته
/// الكلية عتبة النتيجة أو تجاوزت نتيجة مطابقة كلماته عتبة
/// مطابقة الكلمات (تجاوز صارم `>` في الحالين)، عدّ المضاف
/// بمطابقة الكلمات قبل الحد، قصّ النهاية حتى `count`، عدّ
/// المبقى بمطابقة الكلمات بعد الحد، وكفاية أفضل نتيجة تضمين
/// لكل صف مبقى لمقياس `EmbeddingScoreSufficient`. الأصل
/// يستعمل `std::ranges::max(row.scores)`؛ فراغ scores سلوك
/// غير محدد هناك وهنا غير كافٍ بلا إنهاء صرف.
pub fn filter_scored_url_rows(
    scored_url_rows: Vec<ScoredUrlRow>,
    count: usize,
    score_threshold: f32,
    word_match_score_threshold: f32,
) -> (Vec<ScoredUrlRow>, SearchCompletionMetrics, Vec<bool>) {
    let total = scored_url_rows.len();
    let mut filtered: Vec<ScoredUrlRow> = Vec::with_capacity(total);
    for scored_url_row in scored_url_rows {
        // score هي كلية URL شاملة أفضل نتيجة تضمين زائد تعزيز
        // مطابقة كلمات شامل؛ word_match_score جزء التعزيز فقط،
        // وقد يدخل عنصر نتيجة بعد النتائج الأساسية إن تجاوز
        // عتبة مختلفة لمطابقة الكلمات.
        if scored_url_row.scored_url.score > score_threshold
            || scored_url_row.scored_url.word_match_score > word_match_score_threshold
        {
            filtered.push(scored_url_row);
        }
    }

    // !(score > threshold) في الأصل؛ partial_cmp يحفظ دلالة
    // NaN نفسها (ليس أكبر فيعد مبقى بمطابقة الكلمات).
    let is_kept_by_word_match = |row: &ScoredUrlRow| {
        row.scored_url.score.partial_cmp(&score_threshold) != Some(std::cmp::Ordering::Greater)
    };
    // مقياس المحذوف لانخفاض النتيجة يحسب قبل القصّ كما
    // الأصل (scored_url_rows.size() - filtered.size() قبل
    // حلقة pop_back)؛ حسابه بعد القصّ كان يعدّ المقصوص
    // محذوفًا لانخفاض النتيجة خطأ.
    let num_urls_discarded_for_low_score = total - filtered.len();
    let num_added_by_word_match = filtered
        .iter()
        .filter(|row| is_kept_by_word_match(row))
        .count();

    // قصّ مجموعة النتائج النهائية حتى لا تتجاوز count
    // المطلوب.
    while filtered.len() > count {
        filtered.pop();
    }

    let num_kept_by_word_match = filtered
        .iter()
        .filter(|row| is_kept_by_word_match(row))
        .count();

    // نتيجة الترشيح scored_url.score قد تتجاوز أقصى نتيجة
    // تضمين بتعزيز مطابقة كلمات عبر كل المقاطع؛ اكشف وسجّل
    // حالات كانت سترشح لولا بحث النص.
    let embedding_score_sufficient: Vec<bool> = filtered
        .iter()
        .map(|row| {
            row.scores
                .iter()
                .copied()
                .fold(None::<f32>, |best, score| {
                    // std::ranges::max في الأصل يقارن بـ<:
                    // NaN أول يبقى الأقصى وNaN لاحق يتجاهل،
                    // بخلاف f32::max الذي يتجاهل NaN دائمًا.
                    Some(match best {
                        Some(best) => {
                            if best < score {
                                score
                            } else {
                                best
                            }
                        }
                        None => score,
                    })
                })
                .map(|best| best > score_threshold)
                .unwrap_or(false)
        })
        .collect();

    let metrics = SearchCompletionMetrics {
        num_urls_discarded_for_low_score,
        num_urls_added_by_word_match: num_added_by_word_match,
        num_urls_kept_by_word_match: num_kept_by_word_match,
        num_urls_matched: filtered.len(),
    };
    (filtered, metrics, embedding_score_sufficient)
}

/// فحص منشئ الخدمة: `history_service` لا يكون فارغًا أبدًا
/// ويجب أن يعيش أطول من الخدمة، حتى اختبارات الوحدة توفره:
/// CHECK في الأصل.
pub fn check_history_service_present(history_service_present: bool) {
    assert!(history_service_present);
}

/// فحص `OnQueryEmbeddingComputed` بعد نجاح الحالة وتطابق
/// معرف المهمة: CHECK_EQ حجم تضمينات الاستعلام واحد.
pub fn check_query_embeddings_size(query_embeddings_size: usize) {
    assert_eq!(query_embeddings_size, 1);
}

/// قرار تجاهل نتيجة تضمين استعلام في
/// `OnQueryEmbeddingComputed` بترتيب الأصل: مهمة حالية
/// بمعرف مختلف تعني استعلامًا أحدث قُدّم للمضمّن فيتجاهل
/// السابق؛ فشل الحالة يتجاهل أيضًا. يرجع هل يتجاهل.
pub fn query_embedding_result_ignored(
    current_job_id: Option<u64>,
    job_id: u64,
    succeeded: bool,
) -> bool {
    if let Some(current_job_id) = current_job_id {
        if current_job_id != job_id {
            return true;
        }
    }
    !succeeded
}

/// عدّ كلمات `Storage::ProcessAndStorePassages`: CHECK تطابق
/// حجم المقاطع والتضمينات، ثم ضبط `word_count` لكل تضمين
/// حاضر بعدّ كلمات مقطعه بترتيب المؤشرات. الحفظ في قاعدة
/// المتجهات ثم SQL حد ربط عند المنادي.
pub fn assign_passage_word_counts(url_data: &mut UrlData) {
    // CHECK_EQ في الأصل.
    assert_eq!(
        url_data.passages.passages_size(),
        url_data.passage_embeddings.len()
    );
    // zip يلغي الفهرسة؛ CHECK أعلاه يثبت التساوي 1:1 كما
    // حلقة مؤشرات الأصل.
    for (passage, passage_embedding) in url_data
        .passages
        .passages
        .iter()
        .zip(url_data.passage_embeddings.iter_mut())
    {
        if let Some(passage_embedding) = passage_embedding {
            passage_embedding.word_count = count_words(passage);
        }
    }
}

/// دمج `OnPassagesEmbeddingsComputed`: ملء التضمينات الغائبة
/// بالتضمينات المحسوبة الجديدة بترتيبها وعدد كلمات صفر، ثم
/// CHECK_EQ استهلاكها كلها. فشل الحالة وإزالة مهمة إعادة
/// البناء عند المنادي كما الأصل قبل الدمج.
pub fn merge_computed_embeddings(url_passages: &mut UrlData, embeddings: Vec<Embedding>) {
    let embeddings_len = embeddings.len();
    let mut embeddings = embeddings.into_iter();
    let mut embeddings_index = 0usize;
    for passage_embedding in &mut url_passages.passage_embeddings {
        if passage_embedding.is_none() {
            // الأصل يصل embeddings[embeddings_index++] مباشرة؛
            // نقصها عن الغائبة سلوك غير محدد هناك قبل CHECK
            // (وصول خارج النطاق ينهي عمليًا)، وعقد المضمّن
            // تضمين لكل مقطع غائب. assert هنا يحفظ الإيقاف
            // المقصود بدل ترك غائب يمر CHECK الاستهلاك
            // خطأ كما كان (index == len عند النقص).
            let embedding = embeddings.next();
            assert!(
                embedding.is_some(),
                "computed embeddings must cover every absent passage embedding"
            );
            if let Some(embedding) = embedding {
                *passage_embedding = Some(PassageEmbedding {
                    embedding,
                    word_count: 0,
                });
                embeddings_index += 1;
            }
        }
    }
    // تأكد أن كل التضمينات الجديدة محسوبة: CHECK_EQ في
    // الأصل.
    assert_eq!(embeddings_index, embeddings_len);
}

/// توسيع نتائج `Storage::Search`: نتائج النتيجة الكلية أولًا
/// ثم نتائج مطابقة الكلمات غير المكررة بمعرف URL، بترتيب
/// الأصل. `expand` حد ربط يجلب بيانات URL ونتائج مقاطعه؛
/// غياب البيانات يقابل `.value()` على optional في الأصل
/// الذي ينهي العملية في بناء بلا استثناءات، فيقابله assert
/// موثق هنا لأن البيانات وجدت توًا فيجب أن توجد.
pub fn expand_scored_urls(
    scored_urls: Vec<ScoredUrl>,
    word_match_scored_urls: Vec<ScoredUrl>,
    mut expand: impl FnMut(ScoredUrl) -> Option<ScoredUrlRow>,
) -> Vec<ScoredUrlRow> {
    let mut scored_url_rows: Vec<ScoredUrlRow> =
        Vec::with_capacity(scored_urls.len() + word_match_scored_urls.len());
    for scored_url in scored_urls {
        let row = expand(scored_url);
        assert!(row.is_some(), "url data must exist for scored url");
        if let Some(row) = row {
            scored_url_rows.push(row);
        }
    }
    for scored_url in word_match_scored_urls {
        if !scored_url_rows
            .iter()
            .any(|row| row.scored_url.url_id == scored_url.url_id)
        {
            let row = expand(scored_url);
            assert!(row.is_some(), "url data must exist for scored url");
            if let Some(row) = row {
                scored_url_rows.push(row);
            }
        }
    }
    scored_url_rows
}

/// قرار `Storage::HandleHistoryDeletions`: كل السجل يحذف كل
/// البيانات ويعود؛ وإلا حذف بمعرفات URL ثم بمعرفات الزيارة
/// بترتيب الأصل. التنفيذ حد ربط.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HistoryDeletionsDecision {
    DeleteAllData,
    DeleteByIds {
        url_ids: Vec<UrlId>,
        visit_ids: Vec<VisitId>,
    },
}

pub fn handle_history_deletions_decision(
    for_all_history: bool,
    deleted_url_ids: Vec<UrlId>,
    deleted_visit_ids: Vec<VisitId>,
) -> HistoryDeletionsDecision {
    if for_all_history {
        return HistoryDeletionsDecision::DeleteAllData;
    }
    HistoryDeletionsDecision::DeleteByIds {
        url_ids: deleted_url_ids,
        visit_ids: deleted_visit_ids,
    }
}

/// تجهيز إعادة بناء مقطع واحد في `RebuildAbsentEmbeddings`:
/// حجز مكان تضمينات غائبة بعدد المقاطع، ومحو غير ASCII من
/// نسخ المقاطع إن طلبت البارامترات، بترتيب الأصل. إدراج
/// مهمة المضمّن حد ربط.
pub fn prepare_rebuild_passages(
    feature_parameters: &FeatureParameters,
    url_passages: &mut UrlData,
) -> Vec<String> {
    let mut passages: Vec<String> = url_passages.passages.passages.clone();
    // احجز مكانًا للتضمينات لتملأ عند حسابها.
    url_passages.passage_embeddings = vec![None; url_passages.passages.passages_size()];
    if feature_parameters.erase_non_ascii_characters {
        erase_non_ascii_characters(&mut passages);
    }
    passages
}

/// `GetDefaultPriority`: أولوية خلفية لخدمة تضمينات الصفحة.
pub const PAGE_EMBEDDINGS_DEFAULT_PRIORITY: &str = "kBackground";
/// `GetUsageMode`: وضع استعمال مستمر.
pub const PAGE_EMBEDDINGS_USAGE_MODE: &str = "kContinuous";

/// `VisitMetadata`: بيانات زيارة سجل حالية لتنقل.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VisitMetadata {
    pub url_id: UrlId,
    pub visit_id: VisitId,
    pub visit_time: crate::chromium_types::Time,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chromium_types::Time;
    use crate::vector_database::PassageEmbedding;

    struct ZeroFingerprint;
    impl Fingerprint32 for ZeroFingerprint {
        fn fingerprint32(&self, _s: &str) -> u32 {
            0
        }
    }

    fn scored_row(visit_id: VisitId, score: f32, word_match_score: f32) -> ScoredUrlRow {
        // من create_scored_url_row في SearchUsesCorrectThresholds.
        let mut row = ScoredUrlRow::new(ScoredUrl::new(
            1,
            visit_id,
            Time::default(),
            score,
            word_match_score,
        ));
        row.url_data.passages.add_passages("passage".to_string());
        row.url_data.passage_embeddings.push(Some(PassageEmbedding {
            embedding: Embedding::new(vec![1.0, 0.0, 0.0]),
            word_count: 5,
        }));
        row.scores.push(score);
        row
    }

    /// انعكاس قرار SearchUsesCorrectThresholds ببياناته
    /// وترتيبه: افتراضي 0.9، ثم بيانات وصفية 0.7، ثم بارامتر
    /// feature ‏0.5 ولو حضرت البيانات.
    #[test]
    fn search_uses_correct_thresholds() {
        let rows = || {
            vec![
                scored_row(1, 1.0, 0.0),
                scored_row(2, 0.8, 0.0),
                scored_row(3, 0.6, 0.0),
                scored_row(4, 0.4, 0.0),
            ]
        };
        let mut feature_parameters = FeatureParameters {
            search_passage_minimum_word_count: 3,
            word_match_min_embedding_score: 0.0,
            ..FeatureParameters::default()
        };
        // عتبة كلمات افتراضية للحقل 0.2 وكل نتائج كلماتها صفر
        // فلا تدخل بها.
        let threshold = get_score_threshold(&feature_parameters, None);
        assert_eq!(threshold, 0.9);
        let (filtered, _, _) = filter_scored_url_rows(
            rows(),
            3,
            threshold,
            feature_parameters.search_word_match_score_threshold as f32,
        );
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0].scored_url.visit_id, 1);

        let mut metadata = EmbedderMetadata::new(1, 3, 512);
        metadata.search_score_threshold = Some(0.7);
        let threshold = get_score_threshold(&feature_parameters, Some(&metadata));
        assert_eq!(threshold, 0.7f32);
        let (filtered, _, _) = filter_scored_url_rows(
            rows(),
            3,
            threshold,
            feature_parameters.search_word_match_score_threshold as f32,
        );
        assert_eq!(filtered.len(), 2);
        assert_eq!(filtered[0].scored_url.visit_id, 1);
        assert_eq!(filtered[1].scored_url.visit_id, 2);

        feature_parameters.search_score_threshold = 0.5;
        let threshold = get_score_threshold(&feature_parameters, Some(&metadata));
        assert_eq!(threshold, 0.5);
        let (filtered, _, _) = filter_scored_url_rows(
            rows(),
            3,
            threshold,
            feature_parameters.search_word_match_score_threshold as f32,
        );
        assert_eq!(filtered.len(), 3);
        assert_eq!(filtered[0].scored_url.visit_id, 1);
        assert_eq!(filtered[1].scored_url.visit_id, 2);
        assert_eq!(filtered[2].scored_url.visit_id, 3);
    }

    /// انعكاس عدّادات WordMatchBoostAddsLowScoredResultItems:
    /// مضاف بمطابقة كلمات 2 ومبقى بعد حد 2 واحد، بعتبة نتيجة
    /// 0.9 وعتبة كلمات 0.01.
    #[test]
    fn word_match_boost_adds_low_scored_result_items() {
        // صف ناجح بالتضمين وصفان منخفضان تعززهما الكلمات،
        // بترتيب توسع الأصل (كلية ثم كلمات).
        let rows = vec![
            scored_row(1, 1.0, 0.05),
            scored_row(2, 0.1, 0.05),
            scored_row(3, 0.1, 0.05),
        ];
        let (filtered, metrics, sufficient) = filter_scored_url_rows(rows, 2, 0.9, 0.01);
        assert_eq!(filtered.len(), 2);
        assert!(filtered[0].scored_url.score > 0.9);
        assert!(filtered[1].scored_url.score < 0.9);
        assert!(filtered[1].scored_url.word_match_score > 0.01);
        // لا صف رُشّح لانخفاض النتيجة؛ المقصوص لحد count
        // لا يعد محذوفًا (مقياس الأصل قبل القصّ).
        assert_eq!(metrics.num_urls_discarded_for_low_score, 0);
        assert_eq!(metrics.num_urls_added_by_word_match, 2);
        assert_eq!(metrics.num_urls_kept_by_word_match, 1);
        assert_eq!(metrics.num_urls_matched, 2);
        assert_eq!(sufficient, vec![true, false]);
    }

    /// انعكاس تقدم SearchIncrementsSessionIdSequenceNumber:
    /// جديد تسلسله صفر، وحفظ البتات العشوائية مع الزيادة حتى
    /// القناع، وفيض إضافي للبتات الأعلى.
    #[test]
    fn search_increments_session_id_sequence_number() {
        let random = Token::new(0x1234, 0xABCD_0000_0000_FFFF);
        // لا سابق: تسلسل صفر وhigh غير صفري كما الأصل.
        let mut token = advance_session_token(random, false, None);
        assert_ne!(token.high, 0);
        assert_eq!(token.low & SESSION_ID_SEQUENCE_BIT_MASK, 0);
        // سابق فارغ المعرف: جديد أيضًا.
        token = advance_session_token(random, false, Some(Token::default()));
        assert_eq!(token.low & SESSION_ID_SEQUENCE_BIT_MASK, 0);

        // بتات عشوائية محفوظة والتسلسل يزيد 1..=5 ثم يقفز
        // كما اختصار الأصل إلى قرب القناع.
        let base = token;
        for i in 1..=5u64 {
            token = advance_session_token(random, true, Some(token));
            assert_eq!(token.high, base.high);
            assert_eq!(
                token.low & !SESSION_ID_SEQUENCE_BIT_MASK,
                base.low & !SESSION_ID_SEQUENCE_BIT_MASK
            );
            assert_eq!(token.low & SESSION_ID_SEQUENCE_BIT_MASK, i);
        }
        // قفزة الأصل: i يصير القناع - 4 بعد 5.
        let jumped = SESSION_ID_SEQUENCE_BIT_MASK - 4;
        token.low = (token.low & !SESSION_ID_SEQUENCE_BIT_MASK) | jumped;
        for i in jumped + 1..=SESSION_ID_SEQUENCE_BIT_MASK {
            token = advance_session_token(random, true, Some(token));
            assert_eq!(token.low & SESSION_ID_SEQUENCE_BIT_MASK, i);
        }
        // زيادات إضافية تفيض ببساطة للبتات الأعلى التالية:
        // التسلسل يعود صفرًا والبت الذي فوقه يزيد.
        let before_overflow = token;
        token = advance_session_token(random, true, Some(token));
        assert_eq!(token.low, before_overflow.low + 1);
        assert_eq!(token.low & SESSION_ID_SEQUENCE_BIT_MASK, 0);
        token = advance_session_token(random, true, Some(token));
        assert_eq!(token.low & SESSION_ID_SEQUENCE_BIT_MASK, 1);
    }

    #[test]
    fn query_is_filtered_cases() {
        let feature_parameters = FeatureParameters::default();
        let mut search_params = SearchParams::default();
        let (filtered, status) = query_is_filtered(
            &ZeroFingerprint,
            &feature_parameters,
            "Hello, World",
            &mut search_params,
        );
        assert!(!filtered);
        assert_eq!(status, QueryFiltered::NotFiltered);
        assert_eq!(
            search_params.query_terms,
            vec!["hello".to_string(), "world".to_string()]
        );

        let (filtered, status) = query_is_filtered(
            &ZeroFingerprint,
            &feature_parameters,
            "non-ascii ∅ query",
            &mut search_params,
        );
        assert!(filtered);
        assert_eq!(status, QueryFiltered::FilteredNotAscii);
        // قيم التعداد التاريخية محفوظة بأرقامها.
        assert_eq!(QueryFiltered::FilteredPhraseMatch as i32, 2);
        assert_eq!(QueryFiltered::EnumCount as i32, 6);
    }

    #[test]
    fn search_params_from_feature_parameters_conversions() {
        let feature_parameters = FeatureParameters {
            erase_non_ascii_characters: true,
            word_match_limit: 7,
            word_match_smoothing_factor: 2,
            ..FeatureParameters::default()
        };
        let (search_params, query) =
            search_params_from_feature_parameters(&feature_parameters, "hello∅world", vec![3, 4]);
        assert!(search_params.erase_non_ascii_characters);
        assert_eq!(query, "hello world");
        assert_eq!(search_params.word_match_limit, 7);
        assert_eq!(search_params.word_match_smoothing_factor, 2);
        assert_eq!(search_params.url_id_filter, vec![3, 4]);
        assert_eq!(search_params.word_match_minimum_embedding_score, 0.7f32);
    }

    #[test]
    fn assign_word_counts_and_merge_embeddings() {
        let mut url_data = UrlData::new(1, 1, Time::default());
        url_data.passages.add_passages("test passage 1".to_string());
        url_data.passages.add_passages("test passage 2".to_string());
        url_data.passage_embeddings = vec![None, None];
        merge_computed_embeddings(
            &mut url_data,
            vec![
                Embedding::new(vec![1.0, 0.0, 0.0]),
                Embedding::new(vec![1.0, 0.0, 0.0]),
            ],
        );
        assign_passage_word_counts(&mut url_data);
        for embedding in &url_data.passage_embeddings {
            match embedding {
                Some(embedding) => assert_eq!(embedding.word_count, 3),
                None => panic!("embedding present"),
            }
        }
    }

    /// CHECK تطابق ProcessAndStorePassages.
    #[test]
    #[should_panic]
    fn assign_word_counts_checks_sizes() {
        let mut url_data = UrlData::new(1, 1, Time::default());
        url_data.passages.add_passages("passage".to_string());
        assign_passage_word_counts(&mut url_data);
    }

    /// CHECK_EQ استهلاك التضمينات في الدمج.
    #[test]
    #[should_panic]
    fn merge_embeddings_checks_all_consumed() {
        let mut url_data = UrlData::new(1, 1, Time::default());
        url_data.passages.add_passages("passage".to_string());
        url_data.passage_embeddings = vec![None];
        merge_computed_embeddings(
            &mut url_data,
            vec![Embedding::new(vec![1.0]), Embedding::new(vec![0.0])],
        );
    }

    /// CHECK حضور history_service في المنشئ.
    #[test]
    #[should_panic]
    fn constructor_checks_history_service() {
        check_history_service_present(false);
    }

    /// CHECK_EQ تضمين استعلام واحد.
    #[test]
    #[should_panic]
    fn query_embedding_checks_single() {
        check_query_embeddings_size(2);
    }

    #[test]
    fn expand_dedupes_word_match_rows() {
        let expand = |scored_url: ScoredUrl| Some(ScoredUrlRow::new(scored_url));
        let rows = expand_scored_urls(
            vec![
                ScoredUrl::new(1, 1, Time::default(), 1.0, 0.0),
                ScoredUrl::new(2, 2, Time::default(), 0.9, 0.0),
            ],
            vec![
                ScoredUrl::new(2, 2, Time::default(), 0.9, 0.5),
                ScoredUrl::new(3, 3, Time::default(), 0.1, 0.5),
            ],
            expand,
        );
        let url_ids: Vec<UrlId> = rows.iter().map(|row| row.scored_url.url_id).collect();
        assert_eq!(url_ids, vec![1, 2, 3]);
    }

    /// optional::value() في التوسيع عند غياب بيانات URL.
    #[test]
    #[should_panic(expected = "url data must exist")]
    fn expand_checks_url_data_exists() {
        expand_scored_urls(
            vec![ScoredUrl::new(1, 1, Time::default(), 1.0, 0.0)],
            Vec::new(),
            |_| None,
        );
    }

    #[test]
    fn deletions_and_rebuild_decisions() {
        assert_eq!(
            handle_history_deletions_decision(true, vec![1], vec![2]),
            HistoryDeletionsDecision::DeleteAllData
        );
        assert_eq!(
            handle_history_deletions_decision(false, vec![1], vec![2]),
            HistoryDeletionsDecision::DeleteByIds {
                url_ids: vec![1],
                visit_ids: vec![2]
            }
        );

        let feature_parameters = FeatureParameters {
            erase_non_ascii_characters: true,
            ..FeatureParameters::default()
        };
        let mut url_data = UrlData::new(1, 1, Time::default());
        url_data.passages.add_passages("hello∅world".to_string());
        let passages = prepare_rebuild_passages(&feature_parameters, &mut url_data);
        assert_eq!(passages, vec!["hello world".to_string()]);
        assert_eq!(url_data.passage_embeddings, vec![None]);
    }

    #[test]
    fn query_embedding_ignored_decisions() {
        assert!(query_embedding_result_ignored(Some(2), 1, true));
        assert!(!query_embedding_result_ignored(Some(1), 1, true));
        assert!(query_embedding_result_ignored(Some(1), 1, false));
        assert!(query_embedding_result_ignored(None, 1, false));
        assert!(!query_embedding_result_ignored(None, 1, true));
    }

    /// مراجعة 9: محذوف لانخفاض النتيجة قبل قصّ count،
    /// وNaN أول في scores يبقى أقصى ranges::max فلا كفاية.
    #[test]
    fn filter_discarded_counted_before_trim_and_nan_max() {
        let mut nan_row = scored_row(1, 1.0, 0.0);
        nan_row.scores = vec![f32::NAN, 1.0];
        let rows = vec![
            nan_row,
            scored_row(2, 0.8, 0.5),
            scored_row(3, 0.1, 0.0),
            scored_row(4, 0.1, 0.0),
        ];
        let (filtered, metrics, sufficient) = filter_scored_url_rows(rows, 1, 0.9, 0.2);
        assert_eq!(filtered.len(), 1);
        // صفان دون العتبتين محذوفان؛ صف 0.8 مقصوص لا محذوف.
        assert_eq!(metrics.num_urls_discarded_for_low_score, 2);
        assert_eq!(sufficient, vec![false]);
    }

    /// مراجعة 9: low عند u64::MAX يلتف كما unsigned الأصل
    /// بلا إنهاء debug.
    #[test]
    fn session_token_low_wraps() {
        let parsed = Token::new(7, u64::MAX);
        let advanced = advance_session_token(Token::new(1, 0), true, Some(parsed));
        assert_eq!(advanced, Token::new(7, 0));
    }

    /// مراجعة 9: تضمينات محسوبة أقل من الغائبة إيقاف عقد
    /// موثق، لا مرور صامت بـCHECK الاستهلاك.
    #[test]
    #[should_panic(expected = "must cover every absent")]
    fn merge_embeddings_checks_sufficient() {
        let mut url_data = UrlData::new(1, 1, Time::default());
        url_data.passage_embeddings = vec![None, None];
        merge_computed_embeddings(&mut url_data, vec![Embedding::new(vec![1.0])]);
    }

    /// optional::value() في حلقة مطابقة الكلمات الثانية
    /// من التوسيع أيضًا.
    #[test]
    #[should_panic(expected = "url data must exist")]
    fn expand_word_match_checks_url_data_exists() {
        expand_scored_urls(
            Vec::new(),
            vec![ScoredUrl::new(1, 1, Time::default(), 0.1, 0.5)],
            |_| None,
        );
    }
}
