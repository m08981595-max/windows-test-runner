/* Copyright (c) 2026 The Brave Authors. All rights reserved.
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this file,
 * You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Fake search مكوّن history_embeddings — ترجمة حرفية إلى
//! Rust من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)، الملفات:
//! - `components/history_embeddings/test/fake_history_embeddings_search.h`
//! - `components/history_embeddings/test/fake_history_embeddings_search.cc`
//!
//! المترجم حرفيًا: `MakeRow` بقيمها، و`SetScoredRows`، وحفظ
//! وسائط أحدث `Search`، وبناء نتيجتها وإرجاع جذعية فارغة.
//! حدود ربط: WeakPtr وإبطاله ونشر رد النداء على تسلسل مهام
//! Chromium؛ هنا `alive` علم يقابل حياة WeakPtr ورد النداء
//! ينادى متزامنًا عند الربط (عيب HEMB-02). فضاء الاسم في
//! الأصل `ai_chat` لا `history_embeddings`.

use crate::chromium_types::{Time, UrlId};
use crate::history_embeddings_search::{
    HistoryEmbeddingsSearch, ScoredUrlRow, SearchResult, SearchResultCallback,
};
use crate::vector_database::ScoredUrl;

/// `ai_chat::FakeHistoryEmbeddingsSearch`: بحث وهمي لاختبارات
/// الأدوات؛ يسجل وسائط أحدث نداء `Search` ويطلق قائمة
/// `ScoredUrlRow` مضبوطة من المنادي غير متزامنًا في الأصل،
/// فلا تحتاج الاختبارات إقامة خدمة حقيقية.
/// الأصل يحذف النسخ صراحة، فلا `Clone` هنا؛ و`Default`
/// المشتقة كانت تعطي `alive = false` خلاف منشئ الأصل.
#[derive(Debug)]
pub struct FakeHistoryEmbeddingsSearch {
    scored_rows: Vec<ScoredUrlRow>,
    last_query: String,
    last_time_range_start: Option<Time>,
    last_count: usize,
    last_url_id_filter: Vec<UrlId>,
    /// حياة WeakPtr: الإبطال يبقي الكائن حيًا لكن المؤشرات
    /// المعطاة قبلًا تكف عن الحل، كإغلاق الخدمة.
    alive: bool,
}

impl FakeHistoryEmbeddingsSearch {
    pub fn new() -> Self {
        Self {
            scored_rows: Vec::new(),
            last_query: String::new(),
            last_time_range_start: None,
            last_count: 0,
            last_url_id_filter: Vec::new(),
            alive: true,
        }
    }

    /// `MakeRow(url_id, url, title, last_visit, score)`: يبني
    /// `ScoredUrlRow` صالحًا لـ`SetScoredRows`؛ راحة لاختبارات
    /// تحتاج ملء الحقول الأساسية بلا لمس تفاصيل التضمينات.
    /// قيم الأصل: visit_id ‏1 ووقت زيارة الآن ونتيجة مطابقة
    /// كلمات 0. `now` مدخل حد ربط مقابل `base::Time::Now()`،
    /// و`url` نص GURL و`title` نص UTF-16 في الأصل.
    pub fn make_row(
        url_id: UrlId,
        url: String,
        title: String,
        last_visit: Time,
        score: f32,
        now: Time,
    ) -> ScoredUrlRow {
        let scored_url = ScoredUrl::new(url_id, 1, now, score, 0.0);
        let mut row = ScoredUrlRow::new(scored_url);
        row.row.set_url(url);
        row.row.set_title(title);
        row.row.set_last_visit(last_visit);
        row
    }

    /// `SetScoredRows(rows)`: يضبط الصفوف التي ترجعها نداءات
    /// `Search` التالية.
    pub fn set_scored_rows(&mut self, rows: Vec<ScoredUrlRow>) {
        self.scored_rows = rows;
    }

    /// هل WeakPtr المعطى حي؛ يقابل حل `GetWeakPtr` في الأصل
    /// كما يحمله منادو الإنتاج عبر عمل غير متزامن.
    pub fn is_alive(&self) -> bool {
        self.alive
    }

    /// `InvalidateWeakPtrs()`: يقابل ما يفعله إغلاق الخدمة؛
    /// الكائن يبقى حيًا لكن المؤشرات المعطاة قبلًا تكف عن
    /// الحل.
    pub fn invalidate_weak_ptrs(&mut self) {
        self.alive = false;
    }

    /// وسائط أحدث نداء `Search` المحفوظة.
    pub fn last_query(&self) -> &str {
        &self.last_query
    }

    pub fn last_time_range_start(&self) -> Option<Time> {
        self.last_time_range_start
    }

    pub fn last_count(&self) -> usize {
        self.last_count
    }

    pub fn last_url_id_filter(&self) -> &[UrlId] {
        &self.last_url_id_filter
    }
}

impl Default for FakeHistoryEmbeddingsSearch {
    /// المنشئ الافتراضي في الأصل: WeakPtr حي.
    fn default() -> Self {
        Self::new()
    }
}

impl HistoryEmbeddingsSearch for FakeHistoryEmbeddingsSearch {
    /// `Search` الوهمي: يحفظ الوسائط بترتيب الأصل، يبني نتيجة
    /// باستعلامها وصفوفه المضبوطة، ينشرها لرد النداء (متزامنًا
    /// هنا حد ربط)، ويرجع `SearchResult` فارغة جذعية.
    /// `previous_search_result` لا يستعمل كما الأصل.
    fn search(
        &mut self,
        _previous_search_result: Option<&SearchResult>,
        query: String,
        time_range_start: Option<Time>,
        count: usize,
        url_id_filter: Vec<UrlId>,
        callback: &mut dyn SearchResultCallback,
    ) -> SearchResult {
        self.last_query = query.clone();
        self.last_time_range_start = time_range_start;
        self.last_count = count;
        self.last_url_id_filter = url_id_filter;

        let result = SearchResult {
            query,
            scored_url_rows: self.scored_rows.clone(),
            ..SearchResult::default()
        };

        callback.run(result);
        SearchResult::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// لا اختبار أصلي لهذا الوهمي في المكوّن؛ اختباراتنا على
    /// سلوكه كما ملفاته.
    #[test]
    fn make_row_and_search_records_args() {
        let now = Time::from_micros(2_000_000);
        let last_visit = Time::from_micros(1_000_000);
        let row = FakeHistoryEmbeddingsSearch::make_row(
            7,
            "http://test.com/".to_string(),
            "title".to_string(),
            last_visit,
            0.75,
            now,
        );
        assert_eq!(row.scored_url.url_id, 7);
        assert_eq!(row.scored_url.visit_id, 1);
        assert_eq!(row.scored_url.visit_time, now);
        assert_eq!(row.scored_url.score, 0.75);
        assert_eq!(row.scored_url.word_match_score, 0.0);
        assert_eq!(row.row.url(), "http://test.com/");
        assert_eq!(row.row.title(), "title");
        assert_eq!(row.row.last_visit(), last_visit);

        let mut fake = FakeHistoryEmbeddingsSearch::new();
        fake.set_scored_rows(vec![row]);
        let mut received: Vec<SearchResult> = Vec::new();
        let stub = fake.search(
            None,
            "query".to_string(),
            Some(last_visit),
            3,
            vec![7, 8],
            &mut |result: SearchResult| received.push(result),
        );
        assert!(stub.session_id.is_empty());
        assert_eq!(fake.last_query(), "query");
        assert_eq!(fake.last_time_range_start(), Some(last_visit));
        assert_eq!(fake.last_count(), 3);
        assert_eq!(fake.last_url_id_filter(), &[7, 8]);
        assert_eq!(received.len(), 1);
        assert_eq!(received[0].query, "query");
        assert_eq!(received[0].scored_url_rows.len(), 1);
        assert_eq!(received[0].scored_url_rows[0].scored_url.url_id, 7);
    }

    #[test]
    fn invalidate_weak_ptrs_keeps_object() {
        let mut fake = FakeHistoryEmbeddingsSearch::new();
        assert!(fake.is_alive());
        fake.invalidate_weak_ptrs();
        assert!(!fake.is_alive());
        // الكائن حي وقابل للاستعمال المباشر كما الأصل.
        fake.set_scored_rows(Vec::new());
    }
}
