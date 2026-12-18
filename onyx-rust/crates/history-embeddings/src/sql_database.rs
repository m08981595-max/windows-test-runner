// Copyright (c) 2026 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

// Based on Chromium code subject to the following license:
// Copyright 2024 The Chromium Authors
// Use of this source code is governed by a BSD-style license that can be
// found in the LICENSE file.

//! SQL database مكوّن history_embeddings — ترجمة حرفية إلى
//! Rust من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)، الملفات:
//! - `components/history_embeddings/core/sql_database.h`
//! - `components/history_embeddings/core/sql_database.cc`
//! - اختباره `core/sql_database_unittest.cc`
//!
//! المترجم حرفيًا: اسم ملف القاعدة وإصداراتها، وعبارات SQL
//! كلها بنصها وترتيب تنفيذها قراراتٍ، وحالة التهيئة الكسولة
//! وفروعها، وقرار حذف التضمينات عند تغيّر النموذج/إصدار
//! البيانات، وبناء SQL مكرر الصفوف ببنوده الاختيارية، وتصنيف
//! صفوف التكرار وعدّادات تخطيها، وقرارات الحذف والإدراج
//! ونسب مقاييس ASCII. تنفيذ SQLite نفسه (`sql::Database` و
//! `sql::Statement` و`sql::MetaTable` و`sql::Transaction`)
//! حد ربط Chromium بأسماء الأصل بلا تنفيذ مخترع (عيب
//! HEMB-03): لا قاعدة على القرص هنا، فاختبارات الأصل على
//! القرص لا تنعكس إلا قراراتها النقية.
//!
//! مواضع الإيقاف: CHECKات `SetEmbedderMetadata` و`LazyInit`
//! و`AddUrlData` وباني مكرر الصفوف و`Next` و
//! `InsertOrReplaceEmbeddings` بـ`assert!` واختبارات
//! should_panic، و`DLOG(FATAL)` في `DatabaseErrorCallback`
//! بـ`debug_assert!` لأن DLOG لا يوقف إلا في debug، و
//! `DCHECK_CALLED_ON_VALID_SEQUENCE` بـ`debug_assert!` على
//! خيط الإنشاء. `DCHECK(db_.IsSQLValid(...))` تحقق SQL في
//! Chromium لا مقابل له هنا ويوثق عيبًا لا يدّعى.

use std::thread::ThreadId;

use crate::chromium_types::{is_string_ascii, EmbedderMetadata, Time, UrlId, VisitId};
use crate::proto::{EmbeddingsValue, PassagesValue};
use crate::vector_database::UrlData;

/// `kHistoryEmbeddingsName`: اسم ملف القاعدة داخل مجلد
/// التخزين (مجلد البروفايل عمومًا).
pub const HISTORY_EMBEDDINGS_NAME: &str = "HistoryEmbeddings";

/// `kLowestSupportedDatabaseVersion`: يجب أن تتدحرج إصدارات
/// القاعدة معًا ما لم تطوّر ترحيلات.
pub const LOWEST_SUPPORTED_DATABASE_VERSION: i32 = 1;
/// `kCurrentDatabaseVersion`.
pub const CURRENT_DATABASE_VERSION: i32 = 1;
/// `kEmbeddingsDataVersion`: تدحرجه يفرض إعادة حساب كل
/// التضمينات، مفيد عند تغيّر معالجة مقاطع المصدر. تدحرجه
/// مفضّل على `kCurrentDatabaseVersion` لأن مقاطع المصدر تحفظ
/// ويفرّغ جدول التضمينات فقط.
pub const EMBEDDINGS_DATA_VERSION: i32 = 1;

/// `kSqlCreateTablePassages` بنصها المجمّع حرفيًا.
pub const SQL_CREATE_TABLE_PASSAGES: &str = "CREATE TABLE IF NOT EXISTS passages(\
url_id INTEGER PRIMARY KEY NOT NULL,\
visit_id INTEGER NOT NULL,\
visit_time INTEGER NOT NULL,\
passages_blob BLOB NOT NULL);";
/// إنشاء فهرس visit_id للمقاطع بنصه حرفيًا.
pub const SQL_CREATE_INDEX_PASSAGES_VISIT_ID: &str =
    "CREATE INDEX IF NOT EXISTS index_passages_visit_id ON passages(visit_id)";
/// `kSqlCreateTableEmbeddings` بنصها المجمّع حرفيًا.
pub const SQL_CREATE_TABLE_EMBEDDINGS: &str = "CREATE TABLE IF NOT EXISTS embeddings(\
url_id INTEGER PRIMARY KEY NOT NULL,\
visit_id INTEGER NOT NULL,\
visit_time INTEGER NOT NULL,\
embeddings_blob BLOB NOT NULL);";
/// إنشاء فهرس visit_id للتضمينات بنصه حرفيًا.
pub const SQL_CREATE_INDEX_EMBEDDINGS_VISIT_ID: &str =
    "CREATE INDEX IF NOT EXISTS index_embeddings_visit_id ON embeddings(visit_id)";

/// ترتيب عبارات `InitSchema`: جدول مقاطع، فهرسه، جدول
/// تضمينات، فهرسه، وأي فشل يرجع خطأ فورًا. القرار هنا هو
/// الترتيب والفروع؛ التنفيذ حد ربط.
pub fn init_schema_statements() -> [&'static str; 4] {
    [
        SQL_CREATE_TABLE_PASSAGES,
        SQL_CREATE_INDEX_PASSAGES_VISIT_ID,
        SQL_CREATE_TABLE_EMBEDDINGS,
        SQL_CREATE_INDEX_EMBEDDINGS_VISIT_ID,
    ]
}

/// `kKeyModelVersion` في meta table.
pub const KEY_MODEL_VERSION: &str = "model_version";
/// `kKeyEmbeddingsDataVersion` في meta table.
pub const KEY_EMBEDDINGS_DATA_VERSION: &str = "embeddings_data_version";
/// `kSqlDeleteFromEmbeddings`.
pub const SQL_DELETE_FROM_EMBEDDINGS: &str = "DELETE FROM embeddings;";
/// `kSqlSelectPassages`.
pub const SQL_SELECT_PASSAGES: &str = "SELECT passages_blob FROM passages WHERE url_id = ?";
/// `kSqlSelectVisitIdAndPassages` بنصه المجمّع حرفيًا.
pub const SQL_SELECT_VISIT_ID_AND_PASSAGES: &str =
    "SELECT visit_id, visit_time, passages_blob FROM passages WHERE url_id = ?";
/// `kSqlSelectEmbeddings` بنصه المجمّع حرفيًا.
pub const SQL_SELECT_EMBEDDINGS: &str = "SELECT embeddings_blob FROM embeddings WHERE visit_id = ?";
/// `kSqlSelectOrderedPassagesAndEmbeddingsWithinTimeRange`
/// بنصه المجمّع حرفيًا.
pub const SQL_SELECT_ORDERED_PASSAGES_AND_EMBEDDINGS_WITHIN_TIME_RANGE: &str =
    "SELECT passages.url_id, passages.visit_id, passages.visit_time, \
passages.passages_blob, embeddings.embeddings_blob \
FROM passages \
INNER JOIN embeddings ON passages.url_id = embeddings.url_id \
WHERE passages.visit_time >= ? AND passages.visit_time < ? \
ORDER BY passages.visit_time LIMIT ? OFFSET ?";
/// `kSqlSelectPassagesWithoutEmbeddings` بنصه المجمّع حرفيًا.
pub const SQL_SELECT_PASSAGES_WITHOUT_EMBEDDINGS: &str =
    "SELECT url_id, visit_id, visit_time, passages_blob \
FROM passages WHERE url_id NOT IN (SELECT url_id FROM embeddings);";
/// `kSqlSelectPassagesAndEmbeddings` بنصه المجمّع حرفيًا.
pub const SQL_SELECT_PASSAGES_AND_EMBEDDINGS: &str =
    "SELECT passages.url_id, passages.visit_id, passages.visit_time, \
passages.passages_blob, embeddings.embeddings_blob \
FROM passages \
INNER JOIN embeddings ON passages.url_id = embeddings.url_id";
/// `kSqlDeleteFromPassagesByUrl`.
pub const SQL_DELETE_FROM_PASSAGES_BY_URL: &str = "DELETE FROM passages WHERE url_id=?";
/// `kSqlDeleteFromEmbeddingsByUrl`.
pub const SQL_DELETE_FROM_EMBEDDINGS_BY_URL: &str = "DELETE FROM embeddings WHERE url_id=?";
/// `kSqlDeleteFromPassagesByVisit`.
pub const SQL_DELETE_FROM_PASSAGES_BY_VISIT: &str = "DELETE FROM passages WHERE visit_id=?";
/// `kSqlDeleteFromEmbeddingsByVisit`.
pub const SQL_DELETE_FROM_EMBEDDINGS_BY_VISIT: &str = "DELETE FROM embeddings WHERE visit_id=?";
/// حذف كل المقاطع في `DeleteAllData` بنصه حرفيًا.
pub const SQL_DELETE_FROM_PASSAGES: &str = "DELETE FROM passages;";
/// `kSqlDeleteExpiredPassages`.
pub const SQL_DELETE_EXPIRED_PASSAGES: &str = "DELETE FROM passages WHERE visit_time < ?;";
/// `kSqlDeleteExpiredEmbeddings`.
pub const SQL_DELETE_EXPIRED_EMBEDDINGS: &str = "DELETE FROM embeddings WHERE visit_time < ?;";
/// `kSqlInsertOrReplacePassages` بنصه المجمّع حرفيًا.
pub const SQL_INSERT_OR_REPLACE_PASSAGES: &str =
    "INSERT OR REPLACE INTO passages (url_id, visit_id, visit_time, passages_blob) VALUES (?,?,?,?)";
/// `kSqlInsertOrReplaceEmbeddings` بنصه المجمّع حرفيًا.
pub const SQL_INSERT_OR_REPLACE_EMBEDDINGS: &str =
    "INSERT OR REPLACE INTO embeddings (url_id, visit_id, visit_time, embeddings_blob) VALUES (?,?,?,?)";

/// `sql::InitStatus` بقدر استعمال المكوّن.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InitStatus {
    InitOk,
    InitFailure,
}

/// حالة `SqlDatabase` القرارية: ما يملكه المكوّن من حالة قبل
/// حد SQLite. الحقول بترتيب الهيدر بقدر ما يمكن: مجلد
/// التخزين وعلما اللقطة وبيانات المضمّن وحضور المشفّر وحالة
/// التهيئة. `db_` و`iteration_statement_` و`weak_ptr_factory_`
/// حدود ربط.
#[derive(Debug)]
pub struct SqlDatabaseState {
    /// مجلد تخزين القاعدة، عمومًا مجلد البروفايل.
    pub storage_dir: String,
    /// لقطة `GetFeatureParameters().erase_non_ascii_characters`
    /// لتأثير تهيئة القاعدة بلا سباق حالة عامة؛ البارامترات
    /// ثابتة إنتاجيًا وقابلة للتعديل اختباريًا فيتجنب الوصول
    /// خارج الخيط الرئيسي.
    pub erase_non_ascii_characters: bool,
    /// لقطة `GetFeatureParameters().delete_embeddings` للسبب
    /// نفسه.
    pub delete_embeddings: bool,
    /// بيانات نموذج التضمينات الوصفية.
    pub embedder_metadata: Option<EmbedderMetadata>,
    /// حضور `encryptor_`؛ المشفّر نفسه حد ربط.
    pub has_encryptor: bool,
    /// حالة تهيئة القاعدة؛ غير مضبوطة إن لم تحاول قط.
    pub db_init_status: Option<InitStatus>,
    /// هل توجد عبارة تكرار حية (`iteration_statement_`)؛ واحدة
    /// فقط في كل مرة.
    pub has_iteration_statement: bool,
    creator_thread: ThreadId,
}

impl SqlDatabaseState {
    /// منشئ `SqlDatabase(storage_dir, erase_non_ascii_characters,
    /// delete_embeddings)`؛ وسم `db_` في الأصل
    /// `"HistoryEmbeddings"` حد ربط.
    pub fn new(
        storage_dir: String,
        erase_non_ascii_characters: bool,
        delete_embeddings: bool,
    ) -> Self {
        Self {
            storage_dir,
            erase_non_ascii_characters,
            delete_embeddings,
            embedder_metadata: None,
            has_encryptor: false,
            db_init_status: None,
            has_iteration_statement: false,
            creator_thread: std::thread::current().id(),
        }
    }

    /// `DCHECK_CALLED_ON_VALID_SEQUENCE(sequence_checker_)`:
    /// تسلسل Chromium أدق من خيط، فهذا تقريب موثق بلا ادعاء
    /// (عيب HEMB-03)، يوقف في debug فقط كما DCHECK.
    pub fn dcheck_called_on_valid_sequence(&self) {
        debug_assert_eq!(std::thread::current().id(), self.creator_thread);
    }

    /// `SetEmbedderMetadata`: يوفر بيانات المضمّن الوصفية
    /// للقاعدة؛ لا يمكن تهيئتها حتى توفر بيانات صالحة. ترتيب
    /// الأصل: إسناد البيانات ثم CHECK غياب مشفّر سابق ثم إسناد
    /// المشفّر.
    pub fn set_embedder_metadata(&mut self, embedder_metadata: EmbedderMetadata) {
        self.embedder_metadata = Some(embedder_metadata);
        // CHECK(!encryptor_) في الأصل: نداء ثانٍ كسر عقد.
        assert!(
            !self.has_encryptor,
            "Cannot call SetEmbedderMetadata twice."
        );
        self.has_encryptor = true;
    }

    /// `LazyInit(force_init_for_deletion)`: يهيئ القاعدة إن لم
    /// تهيأ؛ يرجع صوابًا إن نجحت التهيئة أو نجحت سابقًا. إن
    /// كان الفرض صحيحًا تجاوزت بعض متطلبات التهيئة فلا تضمن
    /// توافق التضمينات عند تغيّر إصدار النموذج، فيجب إغلاق
    /// القاعدة فور اكتمال الحذف ثم تهيئة كاملة عادية لاحقًا.
    /// `init_internal` حد تنفيذ SQLite يرجع `InitStatus`،
    /// و`record_initialized_histogram` مقابل
    /// `UmaHistogramBoolean("History.Embeddings.DatabaseInitialized", ...)`.
    pub fn lazy_init(
        &mut self,
        force_init_for_deletion: bool,
        init_internal: impl FnOnce(&mut Self, bool) -> InitStatus,
        record_initialized_histogram: impl FnOnce(bool),
    ) -> bool {
        // استعمل فرض الحذف فقط إن فشلت التهيئة الكاملة العادية
        // وطلب حذف يطبق؛ لا تستعمله أبدًا إن نجحت العادية:
        // CHECK في الأصل.
        assert!(!force_init_for_deletion || self.db_init_status.is_none());

        if self.db_init_status.is_none() {
            // لا تحاول التهيئة حتى الجاهزية، إلا فرضًا لتدفق
            // حذف البيانات.
            if self.embedder_metadata.is_none() && !force_init_for_deletion {
                return false;
            }

            let status = init_internal(self, force_init_for_deletion);
            self.db_init_status = Some(status);
            record_initialized_histogram(status == InitStatus::InitOk);
        }

        self.db_init_status == Some(InitStatus::InitOk)
    }

    /// `Close()`: يغلق القاعدة ويعيد حالة التهيئة الكسولة
    /// لتعمل `LazyInit` عاديًا بتهيئة كاملة في المرة التالية؛
    /// لا حاجة لندائه استباقيًا إلا بعد فرض حذف. إغلاق SQLite
    /// وإعادة رد خطئه حد ربط.
    pub fn close(&mut self) {
        self.dcheck_called_on_valid_sequence();
        self.db_init_status = None;
    }

    /// `GetEmbeddingDimensions()`: `embedder_metadata_->output_size`
    /// في الأصل؛ فك optional غير مضبوط سلوك غير محدد هناك،
    /// وهنا صفر بلا إنهاء صرف.
    pub fn get_embedding_dimensions(&self) -> usize {
        self.embedder_metadata
            .map(|metadata| metadata.output_size)
            .unwrap_or(0)
    }

    /// فحص `AddUrlData` قبل المعاملة: CHECK تطابق حجم المقاطع
    /// والتضمينات بعد نجاح `LazyInit` في الأصل. يرجع قرار
    /// المتابعة للمعاملة؛ تنفيذها حد ربط.
    pub fn check_add_url_data(&self, url_data: &UrlData) {
        self.dcheck_called_on_valid_sequence();
        assert_eq!(
            url_data.passages.passages_size(),
            url_data.passage_embeddings.len()
        );
    }

    /// باني `RowDataIterator`: CHECK غياب عبارة تكرار حية، ثم
    /// بناء SQL. يرجع SQL المبني وعدد بارامترات الربط بترتيب
    /// الأصل (وقت البدء أولًا ثم معرفات URL).
    pub fn begin_row_data_iterator(
        &mut self,
        time_range_start: Option<Time>,
        url_id_filter: &[UrlId],
    ) -> (String, usize) {
        self.dcheck_called_on_valid_sequence();
        // CHECK(!sql_database->iteration_statement_) في الأصل:
        // مكرر واحد فقط في كل مرة عقد استعمال.
        assert!(!self.has_iteration_statement);
        self.has_iteration_statement = true;
        build_row_data_iterator_sql(time_range_start, url_id_filter)
    }

    /// `CHECK(statement)` في `RowDataIterator::Next`: عبارة
    /// التكرار تنشأ في الباني ولا تعاد إلا في المدمّر، فغيابها
    /// أثناء التكرار كسر عقد لا خطأ عادي.
    pub fn check_iteration_statement(&self) {
        assert!(self.has_iteration_statement);
    }

    /// مدمّر `RowDataIterator`: إعادة عبارة التكرار إن بقيت
    /// القاعدة حية؛ مقاييس التخطي ترجع للمنادي لتسجيلها حد
    /// ربط.
    pub fn end_row_data_iterator(&mut self) {
        self.has_iteration_statement = false;
    }
}

/// بناء SQL مكرر الصفوف في باني `RowDataIterator` حرفيًا:
/// يبدأ بـ`WHERE TRUE` ليُلحق كل بند اختياري بـ`" AND
/// <condition>"` بلا تتبع كونه الأول، و`url_id_filter` يضيف
/// `?` لكل معرف لتجلب كل الصفوف المطابقة بعبارة واحدة.
/// يرجع SQL وعدد بارامترات الربط.
pub fn build_row_data_iterator_sql(
    time_range_start: Option<Time>,
    url_id_filter: &[UrlId],
) -> (String, usize) {
    let mut sql = SQL_SELECT_PASSAGES_AND_EMBEDDINGS.to_string();
    sql.push_str(" WHERE TRUE");
    let mut param_count = 0usize;
    if time_range_start.is_some() {
        sql.push_str(" AND passages.visit_time >= ?");
        param_count += 1;
    }
    if !url_id_filter.is_empty() {
        sql.push_str(" AND passages.url_id IN (?");
        for _ in 1..url_id_filter.len() {
            sql.push_str(",?");
        }
        sql.push(')');
        param_count += url_id_filter.len();
    }
    (sql, param_count)
}

/// قرار حذف التضمينات في `InitInternal` بعد انتهاء الصلاحية:
/// قد يصل بلا بيانات مضمّن عند فرض حذف فلا يفحص meta table
/// ولا يغيّره. عند حضور البيانات: حذف إن اختلف إصدار
/// النموذج المخزن عن الحالي أو طلب العلم، ويضاف اختلاف
/// إصدار بيانات التضمينات فقط تحت حارس
/// `erase_non_ascii_characters` (TODO الأصل إزالة الحارسين
/// لمعالجة إصدار بيانات أكمل). يرجع هل يحذف، وهل يكتب إصدار
/// البيانات عند الحذف (فقط إن كان المحو صحيحًا ليؤدي الحذف
/// لإعادة بناء بالتغييرات غير ASCII).
pub fn init_delete_embeddings_decision(
    has_embedder_metadata: bool,
    stored_model_version: i32,
    embedder_model_version: i64,
    delete_embeddings_flag: bool,
    erase_non_ascii_characters: bool,
    stored_embeddings_data_version: i32,
) -> Option<(bool, bool)> {
    if !has_embedder_metadata {
        return None;
    }
    let mut delete_embeddings =
        i64::from(stored_model_version) != embedder_model_version || delete_embeddings_flag;
    if erase_non_ascii_characters {
        delete_embeddings |= stored_embeddings_data_version != EMBEDDINGS_DATA_VERSION;
    }
    Some((delete_embeddings, erase_non_ascii_characters))
}

/// قرار `GetUrlData` بعد قراءة المقاطع: لا مقاطع أو
/// `visit_id == 0` يرجع لا شيء؛ فشل تحليل blob التضمينات
/// يرجع بيانات URL بالمقاطع وبلا تضمينات؛ نجاحه يملؤها
/// بترتيب المتجهات. التنفيذ هنا على قيم مقروءة حد ربط.
pub fn assemble_url_data(
    url_id: UrlId,
    visit_id: VisitId,
    visit_time: Time,
    passages: Option<PassagesValue>,
    embeddings_blob: Option<&[u8]>,
) -> Option<UrlData> {
    let passages = passages?;
    if visit_id == 0 {
        return None;
    }
    let mut url_data = UrlData::new(url_id, visit_id, visit_time);
    url_data.passages = passages;
    if let Some(blob) = embeddings_blob {
        let Some(value) = EmbeddingsValue::parse_from_array(blob) else {
            return Some(url_data);
        };
        for vector in value.vectors {
            url_data
                .passage_embeddings
                .push(Some(crate::vector_database::PassageEmbedding {
                    embedding: crate::chromium_types::Embedding::new(vector.floats),
                    word_count: vector.passage_word_count as usize,
                }));
        }
    }
    Some(url_data)
}

/// تجميع صف واحد في `GetUrlDataInTimeRange` (مراجعة 9: كان
/// غائبًا): الصف يدخل دائمًا، المقاطع تملأ إن فكّت بنجاح
/// وإلا تبقى فارغة، والتضمينات تملأ إن حلّل blob بنجاح
/// وإلا تبقى فارغة، بترتيب فروع الأصل. ربط limit/offset
/// بـ`BindInt(static_cast<int>(...))` حد تنفيذ.
pub fn assemble_time_range_row(
    url_id: UrlId,
    visit_id: VisitId,
    visit_time: Time,
    passages: Option<PassagesValue>,
    embeddings_blob: &[u8],
) -> UrlData {
    let mut url_data = UrlData::new(url_id, visit_id, visit_time);
    if let Some(passages) = passages {
        url_data.passages = passages;
    }
    if let Some(value) = EmbeddingsValue::parse_from_array(embeddings_blob) {
        for vector in value.vectors {
            url_data
                .passage_embeddings
                .push(Some(crate::vector_database::PassageEmbedding {
                    embedding: crate::chromium_types::Embedding::new(vector.floats),
                    word_count: vector.passage_word_count as usize,
                }));
        }
    }
    url_data
}

/// تجميع صف واحد في `GetUrlPassagesWithoutEmbeddings`
/// (مراجعة 9: كان غائبًا): لا يدخل إلا إن فكّت المقاطع
/// بنجاح، وبلا تضمينات.
pub fn assemble_passages_without_embeddings_row(
    url_id: UrlId,
    visit_id: VisitId,
    visit_time: Time,
    passages: Option<PassagesValue>,
) -> Option<UrlData> {
    let passages = passages?;
    let mut url_data = UrlData::new(url_id, visit_id, visit_time);
    url_data.passages = passages;
    Some(url_data)
}

/// قرار `AddAnyUrlDataForTesting` (مراجعة 9: كان غائبًا):
/// كـ`AddUrlData` لكن يقبل مقاطع وتضمينات غير متطابقة،
/// فبلا CHECK تطابق وبلا معاملة؛ فشل `LazyInit` خطأ، وإلا
/// إدراج مقاطع ثم تضمينات بقصر دائرة `&&`.
pub fn add_any_url_data_for_testing_decision(
    lazy_init_succeeded: bool,
    mut insert_passages: impl FnMut() -> bool,
    mut insert_embeddings: impl FnMut() -> bool,
) -> bool {
    if !lazy_init_succeeded {
        return false;
    }
    insert_passages() && insert_embeddings()
}

/// قرار `InsertOrReplacePassages` قبل/بعد التنفيذ (مراجعة
/// 9): blob فارغ يرجع خطأ قبل الربط، ومقاييس ASCII تسجل
/// فقط عند نجاح الإدراج. يرجع هل يدرج، وعدّات المقاييس
/// عند النجاح.
pub fn insert_or_replace_passages_decision(
    blob_is_empty: bool,
    passages: &PassagesValue,
    statement_succeeded: bool,
) -> (bool, Option<(usize, usize, usize)>) {
    if blob_is_empty {
        return (false, None);
    }
    if statement_succeeded {
        (true, Some(stored_passages_ascii_counts(passages)))
    } else {
        (false, None)
    }
}

/// إحصاءات مكرر الصفوف في `RowDataIterator`: تخطي مقاطع
/// وتضمينات وعدم تطابق ويعطى، تسجل مقاييس في المدمّر حد ربط.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RowDataIteratorStats {
    pub skipped_passages: i32,
    pub skipped_embeddings: i32,
    pub skipped_mismatches: i32,
    pub yielded: i32,
}

/// تصنيف صف واحد في `RowDataIterator::Next`: لا تتوقع بيانات
/// كاملة؛ خطوة حتى بيانات صالحة. غياب مقاطع صالحة تخطي
/// مقاطع، فشل تحليل تضمينات تخطي تضمينات، تضمينات فارغة أو
/// غير 1:1 مع المقاطع تخطي عدم تطابق، وإلا يعطى الصف.
/// يحدّث الإحصاءات بترتيب فروع الأصل ويرجع البيانات عند
/// الإعطاء.
pub fn classify_iterator_row(
    stats: &mut RowDataIteratorStats,
    url_id: UrlId,
    visit_id: VisitId,
    visit_time: Time,
    passages: Option<PassagesValue>,
    embeddings_blob: &[u8],
) -> Option<UrlData> {
    let mut data = UrlData::new(url_id, visit_id, visit_time);
    let Some(passages_value) = passages else {
        stats.skipped_passages += 1;
        return None;
    };
    data.passages = passages_value;

    let Some(value) = EmbeddingsValue::parse_from_array(embeddings_blob) else {
        stats.skipped_embeddings += 1;
        return None;
    };
    for vector in value.vectors {
        data.passage_embeddings
            .push(Some(crate::vector_database::PassageEmbedding {
                embedding: crate::chromium_types::Embedding::new(vector.floats),
                word_count: vector.passage_word_count as usize,
            }));
    }

    // أكّد أن التضمينات والمقاطع 1:1.
    if data.passage_embeddings.is_empty()
        || data.passage_embeddings.len() != data.passages.passages_size()
    {
        stats.skipped_mismatches += 1;
        return None;
    }

    stats.yielded += 1;
    Some(data)
}

/// قرار حذف بفرض التهيئة المشترك بين `DeleteDataForUrlId` و
/// `DeleteDataForVisitId` و`DeleteAllData`: إن لم تهيأ القاعدة
/// كليًا حاول فرض فتحها للحذف فقط ثم أغلق لتهيأ عاديًا
/// لاحقًا؛ فشل الفرض يرجع خطأ بلا حذف. يرجع هل يجب الإغلاق
/// بعد الحذف، أو لا شيء عند الفشل. `lazy_init` حد تنفيذ
/// يمرر علم الفرض.
pub fn delete_with_forced_init_decision(mut lazy_init: impl FnMut(bool) -> bool) -> Option<bool> {
    if lazy_init(false) {
        return Some(false);
    }
    if !lazy_init(true) {
        return None;
    }
    Some(true)
}

/// نتيجة `DeleteAllData` القرارية: نجاح حذف المقاطع
/// (`!delete_passages || Execute`) ونجاح حذف التضمينات
/// بالمثل، بقصر دائرة الأصل وترتيبه؛ التنفيذ حد ربط يمرر
/// نتيجتي التنفيذ عند الطلب فقط.
pub fn delete_all_data_result(
    delete_passages: bool,
    delete_embeddings: bool,
    mut execute: impl FnMut(&str) -> bool,
) -> bool {
    let delete_passages_success = !delete_passages || execute(SQL_DELETE_FROM_PASSAGES);
    let delete_embeddings_success = !delete_embeddings || execute(SQL_DELETE_FROM_EMBEDDINGS);
    delete_passages_success && delete_embeddings_success
}

/// `DatabaseErrorCallback`: TODO الأصل معالجة حرق القاعدة
/// عند خطأ كارثي. المعالجة الافتراضية تأكيد في debug وتجاهل
/// في release لأن أخطاء قاعدة البيانات تحدث في البرية لعتاد
/// معيب أو عابرة ويراد لChrome المضي إن أمكن. `DLOG(FATAL)`
/// يقابله `debug_assert!` هنا؛ `IsExpectedSqliteError` ورسالة
/// الخطأ حدا ربط يصلان مدخلين.
pub fn database_error_callback(is_expected_sqlite_error: bool) {
    if !is_expected_sqlite_error {
        debug_assert!(
            is_expected_sqlite_error,
            "unexpected sqlite error (DLOG(FATAL) in original)"
        );
    }
}

/// عدّا مقاطع ASCII وغير ASCII ونسبتها لمقاييس
/// `InsertOrReplacePassages` بعد نجاح الإدراج:
/// `100 * non_ascii / (ascii + non_ascii)` بقسمة صحيحة كما
/// الأصل. مجموع صفر لا يصل هنا في الأصل لأن blob الفارغ
/// يرجع خطأ قبل الإدراج؛ هنا نسبة صفر بلا إنهاء صرف.
pub fn stored_passages_ascii_counts(passages: &PassagesValue) -> (usize, usize, usize) {
    let mut ascii_passages_count = 0usize;
    let mut non_ascii_passages_count = 0usize;
    for passage in &passages.passages {
        if is_string_ascii(passage) {
            ascii_passages_count += 1;
        } else {
            non_ascii_passages_count += 1;
        }
    }
    let total = ascii_passages_count + non_ascii_passages_count;
    let percentage = (100 * non_ascii_passages_count)
        .checked_div(total)
        .unwrap_or(0);
    (ascii_passages_count, non_ascii_passages_count, percentage)
}

/// قرار `InsertOrReplaceEmbeddings` قبل الربط: تضمينات فارغة
/// ترجع خطأ، وكل تضمين يجب أن يحضر (CHECK) وأن تطابق أبعاده
/// أبعاد المضمّن (CHECK_EQ)، بترتيب الحلقة. يبني
/// `EmbeddingsValue` الجاهز للتسلسل والربط حد تنفيذ.
pub fn build_embeddings_value(
    url_embeddings: &UrlData,
    embedding_dimensions: usize,
) -> Option<EmbeddingsValue> {
    if url_embeddings.passage_embeddings.is_empty() {
        return None;
    }
    let mut value = EmbeddingsValue::default();
    for passage_embedding in &url_embeddings.passage_embeddings {
        // CHECK(passage_embedding.has_value()) في الأصل.
        assert!(passage_embedding.is_some());
        let passage_embedding = passage_embedding.as_ref()?;
        // CHECK_EQ(GetEmbeddingDimensions(), حجم البيانات).
        assert_eq!(
            embedding_dimensions,
            passage_embedding.embedding.get_data().len()
        );
        value.vectors.push(crate::proto::EmbeddingVector {
            floats: passage_embedding.embedding.get_data().to_vec(),
            passage_word_count: passage_embedding.word_count as u32,
        });
    }
    Some(value)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chromium_types::Embedding;
    use crate::vector_database::PassageEmbedding;

    fn state() -> SqlDatabaseState {
        SqlDatabaseState::new("/profile".to_string(), false, false)
    }

    fn metadata() -> EmbedderMetadata {
        // قيم اختبار الأصل: إصدار 1 وحجم 3 ونافذة إدخال 512.
        EmbedderMetadata::new(1, 3, 512)
    }

    /// لا انعكاس قرصي لاختبارات الأصل (حد SQLite)؛ اختباراتنا
    /// على الثوابت والقرارات والفروع كما الأصل.
    #[test]
    fn constants_and_schema_order() {
        assert_eq!(HISTORY_EMBEDDINGS_NAME, "HistoryEmbeddings");
        assert_eq!(LOWEST_SUPPORTED_DATABASE_VERSION, 1);
        assert_eq!(CURRENT_DATABASE_VERSION, 1);
        assert_eq!(EMBEDDINGS_DATA_VERSION, 1);
        assert_eq!(
            init_schema_statements(),
            [
                SQL_CREATE_TABLE_PASSAGES,
                SQL_CREATE_INDEX_PASSAGES_VISIT_ID,
                SQL_CREATE_TABLE_EMBEDDINGS,
                SQL_CREATE_INDEX_EMBEDDINGS_VISIT_ID
            ]
        );
        assert!(SQL_CREATE_TABLE_PASSAGES.contains("passages_blob BLOB NOT NULL);"));
        assert!(SQL_SELECT_ORDERED_PASSAGES_AND_EMBEDDINGS_WITHIN_TIME_RANGE
            .ends_with("ORDER BY passages.visit_time LIMIT ? OFFSET ?"));
    }

    #[test]
    fn lazy_init_branches() {
        // بلا بيانات مضمّن وبلا فرض: لا محاولة ولا مقياس.
        let mut db = state();
        let mut histogram = None;
        assert!(!db.lazy_init(
            false,
            |_, _| InitStatus::InitOk,
            |value| histogram = Some(value)
        ));
        assert_eq!(db.db_init_status, None);
        assert_eq!(histogram, None);

        // فرض حذف بلا بيانات: تهيئة ومقياس نجاح.
        assert!(db.lazy_init(
            true,
            |_, force| {
                assert!(force);
                InitStatus::InitOk
            },
            |value| histogram = Some(value)
        ));
        assert_eq!(histogram, Some(true));
        // نجاح سابق يبقى بلا إعادة تهيئة.
        assert!(db.lazy_init(
            false,
            |_, _| InitStatus::InitFailure,
            |_| panic!("histogram only on attempt")
        ));
        db.close();
        assert_eq!(db.db_init_status, None);

        // فشل يثبت ولا يعاد إلا بعد إغلاق.
        db.set_embedder_metadata(metadata());
        assert!(!db.lazy_init(false, |_, _| InitStatus::InitFailure, |_| {}));
        assert!(!db.lazy_init(false, |_, _| InitStatus::InitOk, |_| {}));
    }

    /// CHECK عدم نداء SetEmbedderMetadata مرتين.
    #[test]
    #[should_panic(expected = "Cannot call SetEmbedderMetadata twice.")]
    fn set_embedder_metadata_checks_once() {
        let mut db = state();
        db.set_embedder_metadata(metadata());
        db.set_embedder_metadata(metadata());
    }

    /// CHECK فرض الحذف بعد حالة تهيئة موجودة.
    #[test]
    #[should_panic]
    fn lazy_init_checks_force_only_before_status() {
        let mut db = state();
        db.set_embedder_metadata(metadata());
        assert!(db.lazy_init(false, |_, _| InitStatus::InitOk, |_| {}));
        db.lazy_init(true, |_, _| InitStatus::InitOk, |_| {});
    }

    #[test]
    fn init_delete_embeddings_decisions() {
        // فرض حذف بلا بيانات: لا فحص meta.
        assert_eq!(
            init_delete_embeddings_decision(false, 0, 1, true, true, 0),
            None
        );
        // إصدار نموذج مختلف يحذف؛ كتابة إصدار البيانات تحت
        // حارس المحو فقط.
        assert_eq!(
            init_delete_embeddings_decision(true, 0, 1, false, false, 0),
            Some((true, false))
        );
        assert_eq!(
            init_delete_embeddings_decision(true, 0, 1, false, true, 1),
            Some((true, true))
        );
        // علم الحذف وحده.
        assert_eq!(
            init_delete_embeddings_decision(true, 1, 1, true, false, 1),
            Some((true, false))
        );
        // لا اختلاف ولا علم وبلا محو: اختلاف إصدار البيانات
        // لا يؤثر.
        assert_eq!(
            init_delete_embeddings_decision(true, 1, 1, false, false, 0),
            Some((false, false))
        );
        // مع المحو اختلاف إصدار البيانات يحذف.
        assert_eq!(
            init_delete_embeddings_decision(true, 1, 1, false, true, 0),
            Some((true, true))
        );
        // كل شيء مطابق مع المحو: لا حذف.
        assert_eq!(
            init_delete_embeddings_decision(true, 1, 1, false, true, 1),
            Some((false, true))
        );
    }

    #[test]
    fn row_data_iterator_sql_building() {
        let (sql, params) = build_row_data_iterator_sql(None, &[]);
        assert_eq!(
            sql,
            format!("{SQL_SELECT_PASSAGES_AND_EMBEDDINGS} WHERE TRUE")
        );
        assert_eq!(params, 0);

        let (sql, params) = build_row_data_iterator_sql(Some(Time::from_micros(5)), &[]);
        assert!(sql.ends_with("WHERE TRUE AND passages.visit_time >= ?"));
        assert_eq!(params, 1);

        let (sql, params) = build_row_data_iterator_sql(None, &[7]);
        assert!(sql.ends_with("WHERE TRUE AND passages.url_id IN (?)"));
        assert_eq!(params, 1);

        // انعكاس قرار اختبارات مرشح url_id: معرفات متعددة
        // بعلامات استفهام مفصولة بفواصل بلا مسافات.
        let (sql, params) = build_row_data_iterator_sql(Some(Time::from_micros(5)), &[7, 8, 9]);
        assert!(
            sql.ends_with("WHERE TRUE AND passages.visit_time >= ? AND passages.url_id IN (?,?,?)")
        );
        assert_eq!(params, 4);
    }

    /// CHECK عبارة تكرار واحدة في باني المكرر.
    #[test]
    #[should_panic]
    fn row_data_iterator_checks_single_statement() {
        let mut db = state();
        db.begin_row_data_iterator(None, &[]);
        db.begin_row_data_iterator(None, &[]);
    }

    #[test]
    fn assemble_url_data_branches() {
        let mut passages = PassagesValue::default();
        passages.add_passages("fake passage 1".to_string());
        // لا مقاطع أو زيارة صفر: لا شيء.
        assert_eq!(
            assemble_url_data(1, 10, Time::from_micros(0), None, None),
            None
        );
        assert_eq!(
            assemble_url_data(1, 0, Time::from_micros(0), Some(passages.clone()), None),
            None
        );
        // فشل تحليل تضمينات: مقاطع بلا تضمينات.
        let assembled = assemble_url_data(
            1,
            10,
            Time::from_micros(0),
            Some(passages.clone()),
            Some(&[0x0a, 3, 1]),
        );
        match assembled {
            Some(data) => assert!(data.passage_embeddings.is_empty()),
            None => panic!("passages present"),
        }
        // نجاح: تضمين بعدد كلماته.
        let blob = EmbeddingsValue {
            vectors: vec![crate::proto::EmbeddingVector {
                floats: vec![1.0, 0.0, 0.0],
                passage_word_count: 10,
            }],
        }
        .serialize_as_string();
        let assembled = assemble_url_data(1, 10, Time::from_micros(0), Some(passages), Some(&blob));
        match assembled {
            Some(data) => {
                assert_eq!(data.passage_embeddings.len(), 1);
                match &data.passage_embeddings[0] {
                    Some(embedding) => assert_eq!(embedding.word_count, 10),
                    None => panic!("embedding present"),
                }
            }
            None => panic!("passages present"),
        }
    }

    /// CHECK عبارة التكرار في Next.
    #[test]
    #[should_panic]
    fn row_data_iterator_next_checks_statement() {
        let db = state();
        db.check_iteration_statement();
    }

    /// انعكاس قرار IterationSkipsAndReportsMismatches.
    #[test]
    fn classify_iterator_row_skips_and_counts() {
        let mut stats = RowDataIteratorStats::default();
        let mut passages = PassagesValue::default();
        passages.add_passages("fake passage 1".to_string());
        passages.add_passages("fake passage 2".to_string());
        let two_vectors = EmbeddingsValue {
            vectors: vec![
                crate::proto::EmbeddingVector {
                    floats: vec![1.0, 0.0, 0.0],
                    passage_word_count: 10,
                },
                crate::proto::EmbeddingVector {
                    floats: vec![1.0, 0.0, 0.0],
                    passage_word_count: 10,
                },
            ],
        }
        .serialize_as_string();

        // مقاطع غير صالحة.
        assert_eq!(
            classify_iterator_row(&mut stats, 1, 10, Time::from_micros(0), None, &two_vectors),
            None
        );
        // تضمينات غير قابلة للتحليل.
        assert_eq!(
            classify_iterator_row(
                &mut stats,
                1,
                10,
                Time::from_micros(0),
                Some(passages.clone()),
                &[0x0a, 3, 1]
            ),
            None
        );
        // عدم تطابق: متجه واحد لمقطعين.
        let one_vector = EmbeddingsValue {
            vectors: vec![crate::proto::EmbeddingVector {
                floats: vec![1.0, 0.0, 0.0],
                passage_word_count: 10,
            }],
        }
        .serialize_as_string();
        assert_eq!(
            classify_iterator_row(
                &mut stats,
                1,
                10,
                Time::from_micros(0),
                Some(passages.clone()),
                &one_vector
            ),
            None
        );
        // فارغ التضمينات عدم تطابق أيضًا.
        assert_eq!(
            classify_iterator_row(
                &mut stats,
                1,
                10,
                Time::from_micros(0),
                Some(passages.clone()),
                &[]
            ),
            None
        );
        // صالح يعطى.
        assert!(classify_iterator_row(
            &mut stats,
            1,
            10,
            Time::from_micros(0),
            Some(passages),
            &two_vectors
        )
        .is_some());
        assert_eq!(
            stats,
            RowDataIteratorStats {
                skipped_passages: 1,
                skipped_embeddings: 1,
                skipped_mismatches: 2,
                yielded: 1,
            }
        );
    }

    /// انعكاس قرار DeleteDataWithoutEmbedderMetadata وحذف
    /// عادي: فرض ثم إغلاق، وفشل فرض بلا حذف.
    #[test]
    fn delete_forced_init_decisions() {
        // تهيئة عادية ناجحة: لا إغلاق.
        assert_eq!(
            delete_with_forced_init_decision(|force| !force),
            Some(false)
        );
        // عادية فاشلة وفرض ناجح: إغلاق بعد الحذف.
        assert_eq!(delete_with_forced_init_decision(|force| force), Some(true));
        // كلاهما فاشل: لا حذف.
        assert_eq!(delete_with_forced_init_decision(|_| false), None);
    }

    #[test]
    fn delete_all_data_short_circuit() {
        let mut executed: Vec<String> = Vec::new();
        assert!(delete_all_data_result(false, false, |sql| {
            executed.push(sql.to_string());
            true
        }));
        assert!(executed.is_empty());

        assert!(delete_all_data_result(true, true, |sql| {
            executed.push(sql.to_string());
            true
        }));
        assert_eq!(
            executed,
            vec![
                SQL_DELETE_FROM_PASSAGES.to_string(),
                SQL_DELETE_FROM_EMBEDDINGS.to_string()
            ]
        );

        // فشل أول لا يمنع تنفيذ الثاني في الأصل، والنتيجة
        // خطأ.
        assert!(!delete_all_data_result(true, true, |sql| {
            sql == SQL_DELETE_FROM_EMBEDDINGS
        }));
    }

    #[test]
    fn stored_passages_ascii_counts_cases() {
        let mut passages = PassagesValue::default();
        passages.add_passages("ascii passage".to_string());
        passages.add_passages("non-ascii ∅ passage".to_string());
        passages.add_passages("another ascii".to_string());
        assert_eq!(stored_passages_ascii_counts(&passages), (2, 1, 33));
        assert_eq!(
            stored_passages_ascii_counts(&PassagesValue::default()),
            (0, 0, 0)
        );
    }

    fn url_data_with_embeddings(embeddings: Vec<Option<PassageEmbedding>>) -> UrlData {
        let mut url_data = UrlData::new(1, 10, Time::from_micros(0));
        for _ in &embeddings {
            url_data.passages.add_passages("fake passage".to_string());
        }
        url_data.passage_embeddings = embeddings;
        url_data
    }

    #[test]
    fn build_embeddings_value_branches() {
        // فارغ يرجع لا شيء كما false في الأصل.
        assert_eq!(
            build_embeddings_value(&url_data_with_embeddings(vec![]), 3),
            None
        );
        let value = build_embeddings_value(
            &url_data_with_embeddings(vec![Some(PassageEmbedding {
                embedding: Embedding::new(vec![1.0, 0.0, 0.0]),
                word_count: 10,
            })]),
            3,
        );
        match value {
            Some(value) => {
                assert_eq!(value.vectors.len(), 1);
                assert_eq!(value.vectors[0].passage_word_count, 10);
            }
            None => panic!("embeddings present"),
        }
    }

    /// CHECK حضور كل تضمين في InsertOrReplaceEmbeddings.
    #[test]
    #[should_panic]
    fn build_embeddings_value_checks_present() {
        build_embeddings_value(&url_data_with_embeddings(vec![None]), 3);
    }

    /// CHECK_EQ أبعاد في InsertOrReplaceEmbeddings.
    #[test]
    #[should_panic]
    fn build_embeddings_value_checks_dimensions() {
        build_embeddings_value(
            &url_data_with_embeddings(vec![Some(PassageEmbedding {
                embedding: Embedding::new(vec![1.0, 0.0]),
                word_count: 10,
            })]),
            3,
        );
    }

    /// CHECK تطابق AddUrlData في SqlDatabase.
    #[test]
    #[should_panic]
    fn check_add_url_data_checks_sizes() {
        let db = state();
        let mut url_data = UrlData::new(1, 10, Time::from_micros(0));
        url_data.passages.add_passages("fake passage".to_string());
        db.check_add_url_data(&url_data);
    }

    /// DLOG(FATAL) يوقف في debug فقط؛ في release يمر كما
    /// الأصل.
    #[cfg(debug_assertions)]
    #[test]
    #[should_panic]
    fn database_error_callback_fatal_in_debug() {
        database_error_callback(false);
    }

    #[cfg(not(debug_assertions))]
    #[test]
    fn database_error_callback_ignored_in_release() {
        database_error_callback(false);
        database_error_callback(true);
    }

    /// مراجعة 9: صفوف نطاق زمني وبلا تضمينات وقرارا
    /// AddAny/InsertPassages بفروع الأصل.
    #[test]
    fn time_range_and_without_embeddings_rows() {
        // مقاطع فاشلة وتضمينات فاشلة: الصف يدخل فارغًا.
        let row = assemble_time_range_row(1, 10, Time::from_micros(0), None, &[0x0a, 3, 1]);
        assert_eq!(row.passages.passages_size(), 0);
        assert!(row.passage_embeddings.is_empty());
        // نجاحان يملآن بترتيب المتجهات.
        let mut passages = PassagesValue::default();
        passages.add_passages("fake passage 1".to_string());
        let blob = EmbeddingsValue {
            vectors: vec![crate::proto::EmbeddingVector {
                floats: vec![1.0, 0.0, 0.0],
                passage_word_count: 10,
            }],
        }
        .serialize_as_string();
        let row =
            assemble_time_range_row(1, 10, Time::from_micros(0), Some(passages.clone()), &blob);
        assert_eq!(row.passages.passages_size(), 1);
        assert_eq!(row.passage_embeddings.len(), 1);
        // بلا تضمينات: فشل المقاطع يستبعد الصف.
        assert_eq!(
            assemble_passages_without_embeddings_row(1, 10, Time::from_micros(0), None),
            None
        );
        let row = assemble_passages_without_embeddings_row(
            1,
            10,
            Time::from_micros(0),
            Some(passages.clone()),
        );
        match row {
            Some(row) => assert!(row.passage_embeddings.is_empty()),
            None => panic!("passages present"),
        }
        // AddAny: قصر دائرة وبلا فحص تطابق.
        assert!(!add_any_url_data_for_testing_decision(
            false,
            || panic!("no insert without init"),
            || panic!("no insert without init")
        ));
        assert!(!add_any_url_data_for_testing_decision(
            true,
            || false,
            || panic!("short circuit")
        ));
        assert!(add_any_url_data_for_testing_decision(
            true,
            || true,
            || true
        ));
        // InsertPassages: blob فارغ خطأ، ومقاييس عند النجاح فقط.
        assert_eq!(
            insert_or_replace_passages_decision(true, &passages, true),
            (false, None)
        );
        assert_eq!(
            insert_or_replace_passages_decision(false, &passages, false),
            (false, None)
        );
        assert_eq!(
            insert_or_replace_passages_decision(false, &passages, true),
            (true, Some((1, 0, 0)))
        );
    }
}
