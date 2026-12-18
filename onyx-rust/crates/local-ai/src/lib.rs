//! Local AI — نماذج محلية وتعرف على كلام على الجهاز (الموجة 11).
//!
//! ترجمة حرفية إلى Rust من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)، المكوّن
//! `components/local_ai/` (46 ملفًا). خريطة الملفات والعيوب
//! المرقّمة LOCALAI-01... وجدول مواضع الإيقاف الفوري في
//! `docs/WAVE11-LOCAL-AI-AR.md`.
//!
//! المترجم هنا وحدات نقية مكتملة وقرارات مختبرة قصاد اختبارات
//! الأصل منعكسة بنفس البيانات والترتيب:
//! - `buildflags`: اشتقاق `enable_local_ai`.
//! - `features`: تعريفا `kBraveOnDeviceSpeechRecognition` و
//!   `kBraveOnDeviceSpeechMultilingual` وافتراضيتاهما.
//! - `pref_names`: أسماء الـprefs الخمسة وتسجيلها وترحيل المهمل،
//!   وحدا `PrefRegistrySimple`/`PrefService` بأسماء الأصل.
//! - `url_constants`: ثابتا origin عامل الكلام.
//! - `on_device_speech_recognition`: قيمتا `OnDeviceSpeechModel`
//!   وحقول `OrtModelFiles` من الـmojom.
//! - `on_device_speech_models_state`: حالة مجلدات النموذجين
//!   ومراقبوها و`GetModelDirName`.
//! - `on_device_speech_locales`: جدول اللغات الـ18 وحلّ التاغ
//!   وقرار خدمة النموذج للغة.
//! - `utils`: قرارات العرض/التفعيل/التثبيت/التنزيل وقراءة ملف
//!   إلى BigBuffer.
//! - `local_models_updater`: سياسة وحالة وقرارات مسجّل مكوّن
//!   النماذج المحلية (EmbeddingGemma) وتسجيل البروفايلات.
//! - `on_device_speech_models_component_installer`: إعدادا
//!   مكوّني نموذجي الكلام وسياستهما وقرارات مسجّليهما.
//! - `no_network_connection_allowlist_throttle`: قرارا إنشاء
//!   الـthrottle ومعالجة الرد.
//! - `update_client`: أنواع حد ربط Chromium بأسماء الأصل فقط.
//!
//! ما ليس هنا صراحة: عامل الكلام ORT-Web في
//! `resources/speech_worker/` (TypeScript/WASM، أكبر قدرة في
//! المكوّن)، واجهات mojo ونقلها، وربط Chromium كله (FeatureList
//! وPrefService الحقيقي وComponentUpdateService والمثبّتات
//! والـSingletonات ومهام الردود) — عيوب LOCALAI-01... في وثيقة
//! الموجة، فلا يُقال عن local_ai «كامل» ولا «توأم» بعد. حدود
//! Chromium traits/أنواع/مدخلات بأسماء الأصل بلا تنفيذ مخترع،
//! ولا تبعيات خارجية إطلاقًا.
//!
//! بندا 19/20: `NOTREACHED`/`CHECK` في الأصل إيقاف فوري كامل
//! (`unreachable!`/`assert!` مع `panic = "abort"` في release)
//! في مواضعه فقط، موثق الاستحالة ومختبر `should_panic`؛
//! `DCHECK` بـ`debug_assert!`؛ والأخطاء العادية (قيمة pref لا
//! نموذج لها، ملف مفقود/فارغ، طلب مرفوض) كما الأصل بلا إيقاف.

#![forbid(unsafe_code)]

pub mod buildflags;
pub mod features;
pub mod local_models_updater;
pub mod no_network_connection_allowlist_throttle;
pub mod on_device_speech_locales;
pub mod on_device_speech_models_component_installer;
pub mod on_device_speech_models_state;
pub mod on_device_speech_recognition;
pub mod pref_names;
pub mod update_client;
pub mod url_constants;
pub mod utils;

// Copyright (c) 2026 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.
