// Copyright (c) 2026 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

// Based on Chromium code subject to the following license:
// Copyright 2024 The Chromium Authors
// Use of this source code is governed by a BSD-style license that can be
// found in the LICENSE file.

//! Features مكوّن history_embeddings — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)، الملفات:
//! - `components/history_embeddings/core/history_embeddings_features.h`
//! - `components/history_embeddings/core/history_embeddings_features.cc`
//!
//! المترجم حرفيًا: تعريف `kHistoryEmbeddings` وافتراضيته
//! `FEATURE_DISABLED_BY_DEFAULT`، وبارامترات Finch الستة عشر
//! بأسمائها وافتراضياتها وترتيبها، وحقول `FeatureParameters`
//! بافتراضياتها وترتيبها (لاحظ اختلافًا مقصودًا في الأصل:
//! افتراضية الحقل `search_word_match_score_threshold` هي 0.2
//! وافتراضية بارامتر Finch هي 0.4)، ومنشئ التحميل من Finch
//! بترتيب إسناداته، والحالة العامة و`ScopedFeatureParametersForTesting`
//! بسلوكه كما هو بما فيه أن المنشئ الافتراضي لا يفحص ولا يزيد
//! عدّاد النسخ بينما المدمّر ينقصه دائمًا.
//!
//! حدود ربط: قيم
//! Finch الحالية تصل كمدخلات `FeatureParamValues` عند الربط،
//! و`GetFeatureParameters` ترجع نسخة لا مرجعًا لأن الحالة العامة
//! في Rust خلف قفل (عيب HEMB-06). لا اختبار أصلي لهذه الوحدة.

use std::sync::{Mutex, OnceLock};

/// `kHistoryEmbeddings` في `history_embeddings_features.cc`:
/// `BASE_FEATURE(kHistoryEmbeddings, base::FEATURE_DISABLED_BY_DEFAULT)`.
pub const HISTORY_EMBEDDINGS_ENABLED_BY_DEFAULT: bool = false;

/// اسم الـfeature كما يظهر في flag/CLI وFinch: `HistoryEmbeddings`
/// (README المكوّن: مستخدمون فعّلوا `HistoryEmbeddings`
/// قسرًا بـflag/CLI، ودراسة brave-variations تقرأ الاسم نفسه).
pub const HISTORY_EMBEDDINGS_FEATURE_NAME: &str = "HistoryEmbeddings";

/// يقابل `base::FeatureParam<T>`: اسم البارامتر كما في Finch
/// وقيمته الافتراضية. القيمة الحالية حد ربط Chromium.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FeatureParam<T> {
    pub name: &'static str,
    pub default: T,
}

const fn param<T>(name: &'static str, default: T) -> FeatureParam<T> {
    FeatureParam { name, default }
}

/// `kSearchQueryMinimumWordCount`.
pub const K_SEARCH_QUERY_MINIMUM_WORD_COUNT: FeatureParam<i32> =
    param("SearchQueryMinimumWordCount", 2);
/// `kSearchPassageMinimumWordCount`.
pub const K_SEARCH_PASSAGE_MINIMUM_WORD_COUNT: FeatureParam<i32> =
    param("SearchPassageMinimumWordCount", 5);
/// `kSearchScoreThreshold`؛ انظر تعليق `GetScoreThreshold` في
/// وحدة الخدمة.
pub const K_SEARCH_SCORE_THRESHOLD: FeatureParam<f64> = param("SearchScoreThreshold", -1.0);
/// `kSearchWordMatchScoreThreshold`: افتراضية Finch ‏0.4 تختلف
/// عن افتراضية حقل `FeatureParameters` ‏0.2 في الأصل نفسه.
pub const K_SEARCH_WORD_MATCH_SCORE_THRESHOLD: FeatureParam<f64> =
    param("SearchWordMatchScoreThreshold", 0.4);
/// `kDeleteEmbeddings`.
pub const K_DELETE_EMBEDDINGS: FeatureParam<bool> = param("DeleteEmbeddings", false);
/// `kRebuildEmbeddings`.
pub const K_REBUILD_EMBEDDINGS: FeatureParam<bool> = param("RebuildEmbeddings", true);
/// `kTrimAfterHostInResults`.
pub const K_TRIM_AFTER_HOST_IN_RESULTS: FeatureParam<bool> = param("TrimAfterHostInResults", true);
/// `kWordMatchMinEmbeddingScore`.
pub const K_WORD_MATCH_MIN_EMBEDDING_SCORE: FeatureParam<f64> =
    param("WordMatchMinEmbeddingScore", 0.7);
/// `kWordMatchMinTermLength`.
pub const K_WORD_MATCH_MIN_TERM_LENGTH: FeatureParam<i32> = param("WordMatchMinTermLength", 0);
/// `kWordMatchScoreBoostFactor`.
pub const K_WORD_MATCH_SCORE_BOOST_FACTOR: FeatureParam<f64> =
    param("WordMatchScoreBoostFactor", 0.2);
/// `kWordMatchLimit`.
pub const K_WORD_MATCH_LIMIT: FeatureParam<i32> = param("WordMatchLimit", 5);
/// `kWordMatchSmoothingFactor`.
pub const K_WORD_MATCH_SMOOTHING_FACTOR: FeatureParam<i32> = param("WordMatchSmoothingFactor", 0);
/// `kWordMatchMaxTermCount`.
pub const K_WORD_MATCH_MAX_TERM_COUNT: FeatureParam<i32> = param("WordMatchMaxTermCount", 10);
/// `kWordMatchRequiredTermRatio`.
pub const K_WORD_MATCH_REQUIRED_TERM_RATIO: FeatureParam<f64> =
    param("WordMatchRequiredTermRatio", 1.0);
/// `kEraseNonAsciiCharacters`.
pub const K_ERASE_NON_ASCII_CHARACTERS: FeatureParam<bool> =
    param("EraseNonAsciiCharacters", false);
/// `kWordMatchSearchNonAsciiPassages`.
pub const K_WORD_MATCH_SEARCH_NON_ASCII_PASSAGES: FeatureParam<bool> =
    param("WordMatchSearchNonAsciiPassages", false);

/// قيم بارامترات Finch الحالية كما تصل من حد ربط Chromium عند
/// التحميل، بحقول وترتيب إسنادات منشئ `FeatureParameters`.
/// افتراضياتها هي افتراضيات البارامترات أعلاه.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FeatureParamValues {
    pub search_query_minimum_word_count: i32,
    pub search_passage_minimum_word_count: i32,
    pub search_score_threshold: f64,
    pub search_word_match_score_threshold: f64,
    pub delete_embeddings: bool,
    pub rebuild_embeddings: bool,
    pub trim_after_host_in_results: bool,
    pub word_match_min_embedding_score: f64,
    pub word_match_min_term_length: i32,
    pub word_match_score_boost_factor: f64,
    pub word_match_limit: i32,
    pub word_match_smoothing_factor: i32,
    pub word_match_max_term_count: i32,
    pub word_match_required_term_ratio: f64,
    pub erase_non_ascii_characters: bool,
    pub word_match_search_non_ascii_passages: bool,
}

impl Default for FeatureParamValues {
    fn default() -> Self {
        Self {
            search_query_minimum_word_count: K_SEARCH_QUERY_MINIMUM_WORD_COUNT.default,
            search_passage_minimum_word_count: K_SEARCH_PASSAGE_MINIMUM_WORD_COUNT.default,
            search_score_threshold: K_SEARCH_SCORE_THRESHOLD.default,
            search_word_match_score_threshold: K_SEARCH_WORD_MATCH_SCORE_THRESHOLD.default,
            delete_embeddings: K_DELETE_EMBEDDINGS.default,
            rebuild_embeddings: K_REBUILD_EMBEDDINGS.default,
            trim_after_host_in_results: K_TRIM_AFTER_HOST_IN_RESULTS.default,
            word_match_min_embedding_score: K_WORD_MATCH_MIN_EMBEDDING_SCORE.default,
            word_match_min_term_length: K_WORD_MATCH_MIN_TERM_LENGTH.default,
            word_match_score_boost_factor: K_WORD_MATCH_SCORE_BOOST_FACTOR.default,
            word_match_limit: K_WORD_MATCH_LIMIT.default,
            word_match_smoothing_factor: K_WORD_MATCH_SMOOTHING_FACTOR.default,
            word_match_max_term_count: K_WORD_MATCH_MAX_TERM_COUNT.default,
            word_match_required_term_ratio: K_WORD_MATCH_REQUIRED_TERM_RATIO.default,
            erase_non_ascii_characters: K_ERASE_NON_ASCII_CHARACTERS.default,
            word_match_search_non_ascii_passages: K_WORD_MATCH_SEARCH_NON_ASCII_PASSAGES.default,
        }
    }
}

/// `FeatureParameters`: حالة إعداد الـfeature. يمكن ضبطها من
/// Finch أو تجاوزها للاختبار؛ فضّل هذه البنية على بارامترات
/// الـfeature مباشرة لتقليل الاعتماد على Finch (تعليق الأصل).
/// الحقول والافتراضيات والترتيب كما في الهيدر حرفيًا.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FeatureParameters {
    /// أقل عدد كلمات يجب أن يكون في استعلام أو مقطع ليدخل بحث
    /// التشابه.
    pub search_query_minimum_word_count: i32,
    pub search_passage_minimum_word_count: i32,
    /// عتبة نتيجة التشابه التي يجب أن تجتازها التضمينات لعرض
    /// نتائجها على المستخدم؛ للنتيجة العامة وإدراج النتائج.
    pub search_score_threshold: f64,
    /// أقل نتيجة مطابقة كلمات مطلوبة لإدراج نتيجة إضافية حين لا
    /// تبلغ النتيجة الكلية `search_score_threshold`.
    pub search_word_match_score_threshold: f64,
    /// يتحكمان في حذف قاعدة التضمينات وإعادة بنائها: إن كان
    /// `delete_embeddings` صحيحًا فُرّغ جدول التضمينات عند
    /// البدء محاكاةً لتغيّر إصدار النموذج، وإن كان
    /// `rebuild_embeddings` صحيحًا (الافتراضي) وُضعت صفوف
    /// المقاطع بلا صف تضمين مقابل (بمفتاح url_id) في طابور
    /// إعادة المعالجة بالمضمّن.
    pub delete_embeddings: bool,
    pub rebuild_embeddings: bool,
    /// هل تعرض نتائج تضمين السجل اسم مضيف URL النتيجة فقط.
    pub trim_after_host_in_results: bool,
    /// تتحكم في تعزيز النتيجة من مطابقة كلمات نص المقطع؛ انظر
    /// تعليقات `SearchParams` لتفاصيل كل قيمة.
    pub word_match_min_embedding_score: f64,
    pub word_match_min_term_length: i32,
    pub word_match_score_boost_factor: f64,
    pub word_match_limit: i32,
    pub word_match_smoothing_factor: i32,
    pub word_match_max_term_count: i32,
    pub word_match_required_term_ratio: f64,
    /// هل تُمحى الحروف غير ASCII من المقاطع قبل إرسالها إلى
    /// مضمّن ML. عند الخطأ تُضمّن المقاطع بلا تعديل ثم تُتخطى
    /// في البحث، وعند الصواب تُضمّن بعد إزالة غير ASCII ثم
    /// تدخل البحث.
    pub erase_non_ascii_characters: bool,
    /// هل يُستعمل بحث مطابقة الكلمات للمقاطع ذات حروف غير
    /// ASCII؛ انظر أيضًا `word_match_min_embedding_score` الذي
    /// يتجاوزه هذا. لا أثر له حين `erase_non_ascii_characters`
    /// صحيح.
    pub word_match_search_non_ascii_passages: bool,
}

impl Default for FeatureParameters {
    /// افتراضيات الحقول في الهيدر، وهي ما يبقى عند
    /// `FeatureParameters(false)`.
    fn default() -> Self {
        Self {
            search_query_minimum_word_count: 2,
            search_passage_minimum_word_count: 5,
            search_score_threshold: -1.0,
            search_word_match_score_threshold: 0.2,
            delete_embeddings: false,
            rebuild_embeddings: true,
            trim_after_host_in_results: true,
            word_match_min_embedding_score: 0.7,
            word_match_min_term_length: 0,
            word_match_score_boost_factor: 0.2,
            word_match_limit: 5,
            word_match_smoothing_factor: 0,
            word_match_max_term_count: 10,
            word_match_required_term_ratio: 1.0,
            erase_non_ascii_characters: false,
            word_match_search_non_ascii_passages: false,
        }
    }
}

impl FeatureParameters {
    /// `FeatureParameters(bool load_finch)`: عند خطأ `load_finch`
    /// تبقى افتراضيات الحقول، وعند صوابه تُسند قيم Finch
    /// بالترتيب نفسه في `.cc`. قيم Finch مدخل حد ربط هنا.
    pub fn new(load_finch: bool, finch_values: FeatureParamValues) -> Self {
        let mut parameters = Self::default();
        if !load_finch {
            return parameters;
        }
        parameters.search_query_minimum_word_count = finch_values.search_query_minimum_word_count;
        parameters.search_passage_minimum_word_count =
            finch_values.search_passage_minimum_word_count;
        parameters.search_score_threshold = finch_values.search_score_threshold;
        parameters.search_word_match_score_threshold =
            finch_values.search_word_match_score_threshold;
        parameters.delete_embeddings = finch_values.delete_embeddings;
        parameters.rebuild_embeddings = finch_values.rebuild_embeddings;
        parameters.trim_after_host_in_results = finch_values.trim_after_host_in_results;
        parameters.word_match_min_embedding_score = finch_values.word_match_min_embedding_score;
        parameters.word_match_min_term_length = finch_values.word_match_min_term_length;
        parameters.word_match_score_boost_factor = finch_values.word_match_score_boost_factor;
        parameters.word_match_limit = finch_values.word_match_limit;
        parameters.word_match_smoothing_factor = finch_values.word_match_smoothing_factor;
        parameters.word_match_max_term_count = finch_values.word_match_max_term_count;
        parameters.word_match_required_term_ratio = finch_values.word_match_required_term_ratio;
        parameters.erase_non_ascii_characters = finch_values.erase_non_ascii_characters;
        parameters.word_match_search_non_ascii_passages =
            finch_values.word_match_search_non_ascii_passages;
        parameters
    }
}

/// الحالة العامة الوحيدة خلف `GetFeatureParametersMutable`:
/// في الأصل `static FeatureParameters parameters(true)`، أي
/// محمّلة من Finch عند أول استعمال. هنا تُهيأ بافتراضيات
/// البارامترات لأن قيم Finch الحالية حد ربط لم يصل بعد
/// (عيب HEMB-06)؛ لاحظ أن هذا يجعل
/// `search_word_match_score_threshold` العامة 0.4 لا 0.2 كما
/// في الأصل عند غياب تجاوز Finch.
fn feature_parameters_mutable() -> &'static Mutex<FeatureParameters> {
    static PARAMETERS: OnceLock<Mutex<FeatureParameters>> = OnceLock::new();
    PARAMETERS
        .get_or_init(|| Mutex::new(FeatureParameters::new(true, FeatureParamValues::default())))
}

/// عدّاد نسخ `ScopedFeatureParametersForTesting::instance_count_`.
fn instance_count() -> &'static Mutex<i32> {
    static COUNT: OnceLock<Mutex<i32>> = OnceLock::new();
    COUNT.get_or_init(|| Mutex::new(0))
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    // تسمّم القفل لا مقابل له في الأصل (لا أقفال أصلًا)؛ استرجاع
    // الحارس يبقي السلوك بلا موضع إنهاء صرف في Rust.
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// `GetFeatureParameters()`: إعداد بارامترات الـfeature، ثابت
/// أثناء تشغيل المتصفح. ترجع نسخة لا مرجعًا (حد ربط موثق في
/// رأس الملف).
pub fn get_feature_parameters() -> FeatureParameters {
    *lock(feature_parameters_mutable())
}

/// `SetFeatureParametersForTesting(parameters)`: لا يجوز إلا في
/// الاختبارات.
pub fn set_feature_parameters_for_testing(parameters: FeatureParameters) {
    *lock(feature_parameters_mutable()) = parameters;
}

/// `ScopedFeatureParametersForTesting`: طبّق تغييرات للاختبار
/// فقط أثناء حياة نسخة. لا تنشئ نسخًا متعددة فقد تسرّب آثارًا
/// جانبية؛ فضّل إبقاء التغييرات محلية في نطاقات كتل (تعليق
/// الأصل).
///
/// سلوك الأصل حرفيًا بما فيه خلله: المنشئ الافتراضي لا يفحص
/// `instance_count_` ولا يزيده، ومنشئ اللامبدا يفحصه بـCHECK ثم
/// يزيده، والمدمّر يعيد الأصل وينقص العدّاد دائمًا. `Get` في
/// الأصل ترجع مرجعًا قابلًا للتعديل للحالة العامة؛ هنا
/// `get` ترجع نسخة و`set` تكتبها لأن المرجع خلف قفل لا يعيش
/// (عيب HEMB-06)، واختبار الخدمة المستعمل لها
/// (`params.Get().search_score_threshold = 0.9`) يقابله
/// تعديل النسخة ثم `set`.
pub struct ScopedFeatureParametersForTesting {
    original_parameters: FeatureParameters,
}

impl ScopedFeatureParametersForTesting {
    /// المنشئ الافتراضي: يحفظ الأصل فقط، بلا فحص ولا زيادة
    /// عدّاد كما في الأصل.
    pub fn new() -> Self {
        Self {
            original_parameters: get_feature_parameters(),
        }
    }

    /// منشئ اللامبدا: `CHECK_EQ(instance_count_, 0)` ثم زيادة
    /// العدّاد ثم تطبيق التغيير على نسخة من الأصل وكتابتها في
    /// الحالة العامة، بالترتيب نفسه.
    pub fn with_change(change_parameters: impl FnOnce(&mut FeatureParameters)) -> Self {
        let original_parameters = get_feature_parameters();
        // CHECK_EQ(instance_count_, 0) في الأصل: نسخة واحدة في
        // كل مرة تجنبًا لآثار A,B,~A,~B الجانبية؛ وصول ثانية
        // كسر عقد اختبار لا خطأ تشغيل عادي، فالإيقاف الفوري
        // كما الأصل (بندا 19/20).
        assert_eq!(
            *lock(instance_count()),
            0,
            "Use only one instance at a time to avoid possibility of A,B,~A,~B side effects."
        );
        *lock(instance_count()) += 1;

        let mut changed = original_parameters;
        change_parameters(&mut changed);
        *lock(feature_parameters_mutable()) = changed;
        Self {
            original_parameters,
        }
    }

    /// `Get()` بقدر ما يسمح حد القفل: نسخة من الحالة العامة
    /// الحالية.
    pub fn get(&self) -> FeatureParameters {
        get_feature_parameters()
    }

    /// كتابة نسخة معدّلة في الحالة العامة، مقابل تعديل مرجع
    /// `Get()` في الأصل.
    pub fn set(&self, parameters: FeatureParameters) {
        *lock(feature_parameters_mutable()) = parameters;
    }
}

impl Default for ScopedFeatureParametersForTesting {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for ScopedFeatureParametersForTesting {
    /// المدمّر: يعيد الحالة العامة إلى الأصل وينقص العدّاد
    /// دائمًا، حتى للمنشئ الافتراضي الذي لم يزده، كما في
    /// الأصل حرفيًا.
    fn drop(&mut self) {
        *lock(feature_parameters_mutable()) = self.original_parameters;
        *lock(instance_count()) -= 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// تسلسل اختباري الحالة العامة حتى لا يتسابقا على العدّاد
    /// والحالة المشتركة.
    fn test_lock() -> std::sync::MutexGuard<'static, ()> {
        static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
        let mutex = LOCK.get_or_init(|| Mutex::new(()));
        mutex
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// لا اختبار أصلي؛ اختباراتنا على القيم والترتيب والسلوك
    /// كما في الأصل. اختبار الحالة العامة واحد متسلسل حتى لا
    /// تتسابق الاختبارات المتوازية على الحالة المشتركة، ولا
    /// يغيّر إلا حقلًا لا تستعمله وحدات أخرى أثناءه.
    #[test]
    fn feature_disabled_by_default_and_param_defaults() {
        const { assert!(!HISTORY_EMBEDDINGS_ENABLED_BY_DEFAULT) };
        assert_eq!(
            K_SEARCH_QUERY_MINIMUM_WORD_COUNT.name,
            "SearchQueryMinimumWordCount"
        );
        assert_eq!(K_SEARCH_QUERY_MINIMUM_WORD_COUNT.default, 2);
        assert_eq!(K_SEARCH_PASSAGE_MINIMUM_WORD_COUNT.default, 5);
        assert_eq!(K_SEARCH_SCORE_THRESHOLD.default, -1.0);
        // اختلاف الأصل المقصود: Finch ‏0.4 وحقل البنية 0.2.
        assert_eq!(K_SEARCH_WORD_MATCH_SCORE_THRESHOLD.default, 0.4);
        assert_eq!(
            FeatureParameters::default().search_word_match_score_threshold,
            0.2
        );
        const {
            assert!(!K_DELETE_EMBEDDINGS.default);
            assert!(K_REBUILD_EMBEDDINGS.default);
            assert!(K_TRIM_AFTER_HOST_IN_RESULTS.default);
            assert!(K_WORD_MATCH_MIN_EMBEDDING_SCORE.default == 0.7);
            assert!(K_WORD_MATCH_MIN_TERM_LENGTH.default == 0);
            assert!(K_WORD_MATCH_SCORE_BOOST_FACTOR.default == 0.2);
            assert!(K_WORD_MATCH_LIMIT.default == 5);
            assert!(K_WORD_MATCH_SMOOTHING_FACTOR.default == 0);
            assert!(K_WORD_MATCH_MAX_TERM_COUNT.default == 10);
            assert!(K_WORD_MATCH_REQUIRED_TERM_RATIO.default == 1.0);
            assert!(!K_ERASE_NON_ASCII_CHARACTERS.default);
            assert!(!K_WORD_MATCH_SEARCH_NON_ASCII_PASSAGES.default);
        }
    }

    #[test]
    fn load_finch_false_keeps_field_defaults_true_loads_values() {
        let values = FeatureParamValues {
            search_query_minimum_word_count: 7,
            search_word_match_score_threshold: 0.4,
            ..FeatureParamValues::default()
        };
        let unloaded = FeatureParameters::new(false, values);
        assert_eq!(unloaded.search_query_minimum_word_count, 2);
        assert_eq!(unloaded.search_word_match_score_threshold, 0.2);
        let loaded = FeatureParameters::new(true, values);
        assert_eq!(loaded.search_query_minimum_word_count, 7);
        assert_eq!(loaded.search_word_match_score_threshold, 0.4);
    }

    #[test]
    fn global_state_and_scoped_testing_restore() {
        let _guard = test_lock();
        *lock(instance_count()) = 0;
        let before = get_feature_parameters();
        {
            let scoped = ScopedFeatureParametersForTesting::with_change(|parameters| {
                parameters.search_query_minimum_word_count = 42;
            });
            assert_eq!(get_feature_parameters().search_query_minimum_word_count, 42);
            assert_eq!(scoped.get().search_query_minimum_word_count, 42);
        }
        assert_eq!(get_feature_parameters(), before);
        // المنشئ الافتراضي + التعديل عبر get/set كما في اختبار
        // الخدمة، والمدمّر يعيد الأصل.
        {
            let scoped = ScopedFeatureParametersForTesting::new();
            let mut parameters = scoped.get();
            parameters.search_query_minimum_word_count = 43;
            scoped.set(parameters);
            assert_eq!(get_feature_parameters().search_query_minimum_word_count, 43);
        }
        assert_eq!(get_feature_parameters(), before);
        // المدمّر نقص العدّاد مرتين بلا زيادة مقابلة في المنشئ
        // الافتراضي مرة، فالعدّاد الآن -1 كما في الأصل؛ أعد
        // ضبطه حتى لا يلوث اختبار CHECK التالي في نفس العملية.
        assert_eq!(*lock(instance_count()), -1);
        *lock(instance_count()) = 0;
    }

    /// CHECK_EQ(instance_count_, 0) في منشئ اللامبدا: نسخة
    /// ثانية أثناء حياة الأولى إيقاف فوري كما الأصل.
    #[test]
    #[should_panic(expected = "Use only one instance at a time")]
    fn scoped_with_change_checks_single_instance() {
        let _guard = test_lock();
        *lock(instance_count()) = 0;
        let _first = ScopedFeatureParametersForTesting::with_change(|_| {});
        let _second = ScopedFeatureParametersForTesting::with_change(|_| {});
    }
}
