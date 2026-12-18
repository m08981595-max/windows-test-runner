//! History Embeddings — بحث دلالي في سجل التصفح بتضمينات
//! مقاطع الصفحات (الموجة 12).
//!
//! ترجمة حرفية إلى Rust من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)، المكوّن
//! `components/history_embeddings/` (30 ملفًا). خريطة الملفات
//! والعيوب المرقّمة HEMB-01... وجدول مواضع الإيقاف الفوري في
//! `docs/WAVE12-HISTORY-EMBEDDINGS-AR.md`.
//!
//! المترجم هنا وحدات نقية مكتملة وقرارات مختبرة قصاد اختبارات
//! الأصل منعكسة بنفس البيانات والترتيب قدر الإمكان:
//! - `history_embeddings_features`: تعريف الـfeature وبارامترات
//!   Finch الستة عشر وحقول `FeatureParameters` والحالة العامة
//!   ونطاق اختبارها.
//! - `proto`: الرسائل الست بحقولها وأرقامها وتسلسل/تحليل
//!   wire format proto3.
//! - `passages_util`: ضغط وتشفير المقاطع وفكهما بفروع الفشل
//!   وحارس الحجم، بحدي تشفير وضغط بأسماء الأصل.
//! - `vector_database`: الأنواع و`BestScoreWith` و`FindNearest`
//!   وقائمتا أولويته وذاكرة المتجهات وتقسيم الاستعلام ومحو
//!   غير ASCII.
//! - `history_embeddings_search`: `CountWords` و`ScoredUrlRow`
//!   و`SearchResult` وواجهة البحث.
//! - `sql_database`: عبارات SQL حرفيًا وقرارات التهيئة والحذف
//!   والإدراج والتكرار؛ تنفيذ SQLite حد ربط.
//! - `history_embeddings_service`: قرارات الخدمة النقية
//!   (عتبات وترشيح وجلسة ودمج وتوسيع).
//! - `open_tab_passages`: أخذ مقاطع التبويبات المفتوحة
//!   وتجميعها وإرسالها بترتيب المدخل قراريًا.
//! - `fake_history_embeddings_search`: وهمي اختبارات الأدوات.
//! - `chromium_types`: أنواع حدود Chromium بأسماء الأصل بقدر
//!   استعمال المكوّن فقط.
//!
//! ما ليس هنا صراحة: ربط Chromium كله (HistoryService و
//! PageEmbeddingsService والمضمّن وOSCrypt ومهام وتسلسلات
//! وWeakPtr ومقاييس UMA)، وتنفيذ SQLite على القرص، وخوارزمية
//! farmhash، وتشفير وضغط حقيقيان، ونموذج التضمين نفسه —
//! عيوب HEMB-01... في وثيقة الموجة، فلا يُقال عن
//! history_embeddings «كامل» ولا «توأم» بعد. حدود Chromium
//! traits/أنواع/مدخلات بأسماء الأصل بلا تنفيذ مخترع ولا
//! وجهة أو مفتاح منسوخ، ولا تبعيات خارجية إطلاقًا. لا سيرفر
//! لهذا المكوّن في السورس؛ النموذج محلي عبر
//! passage_embeddings حد ربط.
//!
//! بندا 19/20: `CHECK` في الأصل إيقاف فوري كامل (`assert!`
//! مع `panic = "abort"` في release) في مواضعه فقط، موثق
//! الاستحالة ومختبر `should_panic`؛ لا `NOTREACHED` في
//! المكوّن؛ `DCHECK` و`DLOG(FATAL)` بـ`debug_assert!`؛
//! والأخطاء العادية (blob تالف، قاعدة غير مهيأة، استعلام غير
//! ASCII، نتائج منخفضة) كما الأصل بلا إيقاف.

#![forbid(unsafe_code)]

pub mod chromium_types;
pub mod fake_history_embeddings_search;
pub mod history_embeddings_features;
pub mod history_embeddings_search;
pub mod history_embeddings_service;
pub mod open_tab_passages;
pub mod passages_util;
pub mod proto;
pub mod sql_database;
pub mod vector_database;

// Copyright (c) 2026 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.
