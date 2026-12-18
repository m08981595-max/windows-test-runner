// Copyright (c) 2026 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

// Based on Chromium code subject to the following license:
// Copyright 2026 The Chromium Authors
// Use of this source code is governed by a BSD-style license that can be
// found in the LICENSE file.

//! Search مكوّن history_embeddings — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)، الملفات:
//! - `components/history_embeddings/core/history_embeddings_search.h`
//! - `components/history_embeddings/core/history_embeddings_search.cc`
//! - اختبار CountWords في `content/history_embeddings_service_unittest.cc`
//!
//! المترجم حرفيًا: `CountWords` بفروعها، و`ScoredUrlRow`
//! ومنشئها و`GetBestPassage` بفحصيها و`GetBestScoreIndices`
//! بفرزها وحلقتها، و`SearchResult` و`Clone` الصريح و
//! `IsContinuationOf`، وواجهة `HistoryEmbeddingsSearch` بحد
//! رد النداء. مواضع الإيقاف: CHECK وCHECK_LT في
//! `GetBestPassage` بـ`assert!` واختبارا should_panic.

use crate::chromium_types::{compare_float_descending, Time, UrlId, UrlRow};
use crate::vector_database::{ScoredUrl, SearchParams, UrlData};

/// `CountWords(s)`: يعدّ حروف المسافة العادية `' '` في `s`
/// بمعنى عدّ الكلمات بفروع الأصل: فارغ صفر، وبدء بمسافة لا
/// يعدّ كلمة أولى، وكل انتقال من مسافة إلى غير مسافة كلمة.
pub fn count_words(s: &str) -> usize {
    if s.is_empty() {
        return 0;
    }
    let bytes = s.as_bytes();
    let mut word_count = if bytes.first() == Some(&b' ') { 0 } else { 1 };
    // نوافذ متجاورة تلغي الفهرسة دون تغيير فروع الأصل.
    for pair in bytes.windows(2) {
        if let [previous, current] = pair {
            if *current != b' ' && *previous == b' ' {
                word_count += 1;
            }
        }
    }
    word_count
}

/// `ScoredUrlRow`: عنصر واحد يشكل جزءًا من نتيجة بحث؛ يجمع
/// بيانات وصفية من قاعدة تضمينات السجل ومعلومات إضافية من
/// قاعدة السجل.
#[derive(Clone, Debug, PartialEq)]
pub struct ScoredUrlRow {
    /// بيانات التسجيل والسجل الأساسية لهذا URL.
    pub scored_url: ScoredUrl,
    pub row: UrlRow,
    pub is_url_known_to_sync: bool,
    /// كل مقاطع وتضمينات هذا URL (لا مجموعة جزئية).
    pub url_data: UrlData,
    /// كل النتائج قصاد الاستعلام لـ`url_data`.
    pub scores: Vec<f32>,
}

impl ScoredUrlRow {
    /// المنشئ من `ScoredUrl`: يبني `url_data` من معرفاتها
    /// ووقت زيارتها، و`row` افتراضي و`is_url_known_to_sync`
    /// خطأ كما الهيدر.
    pub fn new(scored_url: ScoredUrl) -> Self {
        let url_data = UrlData::new(
            scored_url.url_id,
            scored_url.visit_id,
            scored_url.visit_time,
        );
        Self {
            scored_url,
            row: UrlRow::new(),
            is_url_known_to_sync: false,
            url_data,
            scores: Vec::new(),
        }
    }

    /// `GetBestPassage()`: يرجع المقطع الأعلى نتيجة في
    /// `url_data`.
    pub fn get_best_passage(&self) -> String {
        // CHECK في الأصل: لا مقطع أفضل بلا مقاطع؛ كسر عقد
        // المنادي لا خطأ عادي.
        assert!(self.url_data.passages.passages_size() != 0);
        let indices = self.get_best_score_indices(1, 0);
        // الأصل يأخذ front() مباشرة؛ فراغ المؤشرات (كل
        // التضمينات غائبة) سلوك غير محدد هناك، وهنا سلسلة
        // فارغة بلا إنهاء صرف.
        let Some(best_index) = indices.first().copied() else {
            return String::new();
        };
        // CHECK_LT في الأصل.
        assert!(best_index < self.url_data.passages.passages_size());
        self.url_data
            .passages
            .passages
            .get(best_index)
            .cloned()
            .unwrap_or_default()
    }

    /// `GetBestScoreIndices(min_count, min_word_count)`: يجد
    /// مؤشرات أعلى النتائج مرتبة تنازليًا بالنتيجة. حجم
    /// المتجه المرجع على الأقل `min_count` إن توفرت بيانات
    /// كافية، و`min_word_count` يضمن أن مجموع أعداد كلمات
    /// مقاطع المؤشرات المرجعة يبلغ هذا الحد على الأقل.
    pub fn get_best_score_indices(&self, min_count: usize, min_word_count: usize) -> Vec<usize> {
        // tuple الأصل: (score, word_count, index).
        let mut data: Vec<(f32, usize, usize)> = Vec::with_capacity(self.scores.len());
        for (i, score) in self.scores.iter().enumerate() {
            // عدد الكلمات يمكن حسابه من المقطع مباشرة، لكنه
            // محسوب قبلًا فيستعمل المخزن مع التضمين للكفاءة.
            // الأصل يصل passage_embeddings[i] مباشرة؛ قصرها عن
            // scores سلوك غير محدد هناك، وهنا تخطٍّ بلا إنهاء.
            if let Some(Some(passage_embedding)) = self.url_data.passage_embeddings.get(i) {
                data.push((*score, passage_embedding.word_count, i));
            }
        }

        // رتّب tuples طبيعيًا تنازليًا فتأتي أعلى النتائج أولًا؛
        // عند تساوي النتائج تمامًا يفضّل المقطع الأطول، والمؤشر
        // أخيرًا لكسر أي تعادل باقٍ (تعليق الأصل).
        data.sort_by(|a, b| {
            compare_float_descending(a.0, b.0)
                .then_with(|| b.1.cmp(&a.1))
                .then_with(|| b.2.cmp(&a.2))
        });

        let mut word_sum = 0usize;
        let mut indices: Vec<usize> = Vec::with_capacity(min_count);
        for item in &data {
            if indices.len() >= min_count && word_sum >= min_word_count {
                break;
            }
            indices.push(item.2);
            word_sum += item.1;
        }
        indices
    }
}

/// `SearchResult`. النسخ صريح فقط بـ`clone_result` كما
/// `Clone()` في الأصل، فلا `Clone` مشتقة هنا.
#[derive(Debug, Default, PartialEq)]
pub struct SearchResult {
    /// معرف جلسة لربط الاستعلامات المستمرة.
    pub session_id: String,
    /// سياق بارامترات البحث المطلوبة لتسهيل التسجيل.
    pub query: String,
    pub time_range_start: Option<Time>,
    pub count: usize,
    pub search_params: SearchParams,
    /// بيانات نتيجة البحث الفعلية؛ حجم هذا المتجه لا يطابق
    /// بالضرورة `count` المطلوب أعلاه.
    pub scored_url_rows: Vec<ScoredUrlRow>,
}

impl SearchResult {
    pub fn new() -> Self {
        Self::default()
    }

    /// `Clone()`: نسخ صريح فقط، بترتيب إسنادات الأصل.
    pub fn clone_result(&self) -> SearchResult {
        let mut clone = SearchResult::default();
        clone.session_id = self.session_id.clone();
        clone.query = self.query.clone();
        clone.time_range_start = self.time_range_start;
        clone.count = self.count;
        clone.search_params = self.search_params.clone();
        clone.scored_url_rows = self.scored_url_rows.clone();
        clone
    }

    /// `IsContinuationOf(other)`: هل نتيجة البحث هذه مرتبطة
    /// بـ`other` المرجعة من `HistoryEmbeddingsService::Search`
    /// (الجلسة/الاستعلام نفسهما).
    pub fn is_continuation_of(&self, other: &SearchResult) -> bool {
        self.session_id == other.session_id && self.query == other.query
    }
}

/// `SearchResultCallback`: `base::RepeatingCallback<void(
/// SearchResult)>` في الأصل؛ هنا حد رد نداء متكرر بلا تنفيذ
/// مهام Chromium (عيب HEMB-06).
pub trait SearchResultCallback {
    fn run(&mut self, result: SearchResult);
}

impl<F: FnMut(SearchResult)> SearchResultCallback for F {
    fn run(&mut self, result: SearchResult) {
        self(result);
    }
}

/// `HistoryEmbeddingsSearch`: واجهة البحث.
pub trait HistoryEmbeddingsSearch {
    /// يجد أعلى `count` مدخلات معلومات زيارة URL قرب `query`
    /// ويمرر النتائج إلى `callback` عند اكتمال البحث ناجحًا
    /// أو لا. يضيّق البحث لنطاق زمني إن أعطي
    /// `time_range_start`، بدايته شاملة ونهايته غير محدودة
    /// ([start, now) عمليًا وnow غير ثابتة).
    /// `previous_search_result` قد يكون لا شيء إشارة لبدء
    /// جلسة بحث جديدة كليًا؛ إن حضر وضُبط session_id ضُبط
    /// الجديد بناء على السابق إشارة لجلسة مستمرة. عند عدم
    /// فراغ `url_id_filter` يقتصر البحث على صفوف UrlData التي
    /// `url_id` لها في المجموعة؛ تستعمله خلفيات التخزين لقصر
    /// مسح مجموعة كاملة حين يعرف المنادي URLIDs المرشحة.
    /// يرجع نتيجة جذعية تكشف هل نسخة SearchResult منشورة
    /// لاحقًا مرتبطة بهذا البحث (تعليق الهيدر).
    fn search(
        &mut self,
        previous_search_result: Option<&SearchResult>,
        query: String,
        time_range_start: Option<Time>,
        count: usize,
        url_id_filter: Vec<UrlId>,
        callback: &mut dyn SearchResultCallback,
    ) -> SearchResult;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chromium_types::Embedding;
    use crate::vector_database::PassageEmbedding;

    /// انعكاس CountWords من اختبار الخدمة ببياناته وترتيبه.
    #[test]
    fn count_words_cases() {
        assert_eq!(count_words(""), 0);
        assert_eq!(count_words(" "), 0);
        assert_eq!(count_words("a"), 1);
        assert_eq!(count_words(" a"), 1);
        assert_eq!(count_words("a "), 1);
        assert_eq!(count_words(" a "), 1);
        assert_eq!(count_words("  a  "), 1);
        assert_eq!(count_words("  a  b"), 2);
        assert_eq!(count_words("  a  b "), 2);
        assert_eq!(count_words("a  bc"), 2);
        assert_eq!(count_words("a  bc d"), 3);
        assert_eq!(count_words("a  bc  def "), 3);
    }

    fn row_with_scores() -> ScoredUrlRow {
        let mut row = ScoredUrlRow::new(ScoredUrl::new(1, 1, Time::from_micros(0), 0.9, 0.0));
        for (passage, word_count) in [
            ("first passage", 2usize),
            ("second longer passage", 3),
            ("third", 1),
        ] {
            row.url_data.passages.add_passages(passage.to_string());
            row.url_data.passage_embeddings.push(Some(PassageEmbedding {
                embedding: Embedding::new(vec![1.0, 0.0, 0.0]),
                word_count,
            }));
        }
        row.scores = vec![0.5, 0.9, 0.9];
        row
    }

    /// لا اختبار أصلي مباشر؛ أفضل مقطع ومؤشرات بفرز الأصل:
    /// تساوي 0.9 يفضّل الأطول (مؤشر 1) ثم مؤشر 2.
    #[test]
    fn best_passage_and_indices() {
        let row = row_with_scores();
        assert_eq!(row.get_best_passage(), "second longer passage");
        assert_eq!(row.get_best_score_indices(1, 0), vec![1]);
        assert_eq!(row.get_best_score_indices(2, 0), vec![1, 2]);
        // حد كلمات 4 يمدد بعد min_count حتى يبلغ المجموع.
        assert_eq!(row.get_best_score_indices(1, 4), vec![1, 2]);
        assert_eq!(row.get_best_score_indices(1, 3), vec![1]);
        // كل البيانات عند طلب أكثر مما يوجد.
        assert_eq!(row.get_best_score_indices(10, 100), vec![1, 2, 0]);
    }

    /// CHECK مقاطع غير فارغة في GetBestPassage.
    #[test]
    #[should_panic]
    fn get_best_passage_checks_nonempty_passages() {
        let row = ScoredUrlRow::new(ScoredUrl::new(1, 1, Time::from_micros(0), 0.0, 0.0));
        row.get_best_passage();
    }

    /// CHECK_LT المؤشر الأفضل في GetBestPassage: نتيجة لمقطع
    /// غير موجود في passages.
    #[test]
    #[should_panic]
    fn get_best_passage_checks_best_index_in_range() {
        let mut row = ScoredUrlRow::new(ScoredUrl::new(1, 1, Time::from_micros(0), 0.0, 0.0));
        row.url_data.passages.add_passages("only".to_string());
        row.url_data.passage_embeddings.push(Some(PassageEmbedding {
            embedding: Embedding::new(vec![1.0]),
            word_count: 1,
        }));
        row.url_data.passage_embeddings.push(Some(PassageEmbedding {
            embedding: Embedding::new(vec![1.0]),
            word_count: 1,
        }));
        row.scores = vec![0.1, 0.9];
        row.get_best_passage();
    }

    /// لا اختبار أصلي مباشر؛ Clone وIsContinuationOf.
    #[test]
    fn search_result_clone_and_continuation() {
        let mut result = SearchResult::new();
        result.session_id = "session".to_string();
        result.query = "query".to_string();
        result.count = 3;
        let clone = result.clone_result();
        assert_eq!(clone, result);
        assert!(clone.is_continuation_of(&result));
        let mut other = result.clone_result();
        other.query = "other".to_string();
        assert!(!other.is_continuation_of(&result));
        // نتيجة منشأة اعتباطيًا بلا معرف كما اختبار الخدمة.
        assert!(SearchResult::new().session_id.is_empty());
    }
}
