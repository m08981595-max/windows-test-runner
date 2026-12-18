// Copyright (c) 2026 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! SERP metrics (الموجة 13).
//!
//! ترجمة حرفية إلى Rust من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)، المكوّن
//! `components/serp_metrics/` (5,319 سطرًا بكل ملفاته). خريطة
//! الملفات والعيوب المرقّمة SERP-01... وجدول مواضع الإيقاف
//! الفوري في `docs/WAVE13-SERP-METRICS-AR.md`.
//!
//! المترجم هنا وحدات نقية مكتملة وقرارات مختبرة قصاد اختبارات
//! الأصل منعكسة بنفس البيانات والترتيب (139 اختبارًا أصليًا):
//! - `pref_names`: أسماء الـprefs الثلاثة.
//! - `serp_metrics_feature`: تعريف الـfeature وparamيها
//!   وافتراضياتهما.
//! - `serp_metric_type`: قيم الأنواع الأربعة بترتيبها.
//! - `serp_classifier_utils`: قائمة السماح الثمانية وقاعدة
//!   Google web search (tbm/udm).
//! - `serp_classifier`: قرارات التصنيف وترتيب البحث وfallback
//!   Startpage وAsk Brave Search والتطبيع، بحدود بيانات
//!   المحركات وقوالبها.
//! - `serp_metrics_migration`: حد الهجرة من `kLastCheckYMD`.
//! - `time_period_storage`: التخزين اليومي المتدحرج وهجرة
//!   دلاء منتصف الليل المحلي إلى UTC ودمجها، ومخزن الـprefs
//!   ومصنعه، ودعم الاختبار (fake store ومناطق زمنية).
//! - `serp_metrics` و`serp_metrics_service`: عدّادات أمس
//!   والفترة القديمة بقطع آخر إبلاغ، وقرار بناء الخدمة بحسب
//!   الـfeature.
//! - `bounds`: حدود Chromium (Time وValue وPrefService وGURL و
//!   SearchEngineType وTemplateURL) بأنواع بأسماء الأصل
//!   وبدائل صريحة لا تنفيذ مخترع.
//!
//! ما ليس هنا صراحة: ربط Chromium كله (FeatureList وPrefService
//! الحقيقي على القرص وTemplateURL ومطابقته وبيانات المحركات
//! المعبأة مسبقًا وقاعدة IANA الكاملة وKeyedService)، ومستهلكو
//! المكوّن خارجه (P3A ودورة الإبلاغ وتسجيل الـprefs والخدمة في
//! البروفايل) — عيوب SERP-01... في وثيقة الموجة، فلا يُقال عن
//! serp_metrics «كامل» ولا «توأم» بعد. صفر تبعيات خارجية.

#![forbid(unsafe_code)]

pub mod bounds;
pub mod pref_names;
pub mod serp_classifier;
pub mod serp_classifier_utils;
pub mod serp_metric_type;
pub mod serp_metrics;
pub mod serp_metrics_feature;
pub mod serp_metrics_migration;
pub mod serp_metrics_service;
pub mod time_period_storage;
