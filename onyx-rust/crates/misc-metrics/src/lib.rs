// Copyright (c) 2026 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! مقاييس متنوعة `misc_metrics` — ترجمة جزئية حرفية إلى
//! Rust من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! وفق SPEC-AR.md بنود 13–20: المحرك Chromium يبقى تحت
//! كما هو، وكل طبقة Brave تُترجم مكوّنًا بمكوّن بلا
//! تقريب ولا اختراع، وما لا يُترجم حرفيًا يُسجَّل عيب
//! مطابقة صريحًا، والنجاح الاحتفاظ بكل قدرات Brave
//! الأصلي بلا فقدان والسرعة مكسب إضافي بعدها (بند 18)،
//! وفروع NOTREACHED/CHECK إيقاف فوري كامل في مواضع
//! الأصل فقط وDCHECK يقابله `debug_assert!` (بندا
//! 19/20).
//!
//! إرسال المقاييس إلى P3A/UMA خدمة ليست في سورس هذا
//! المكوّن؛ المترجم هنا منطق العدّ والتقرير فقط، وحدود
//! Chromium/P3A واجهات بأسماء الأصل بلا تنفيذ مخترع
//! ولا وجهة إرسال منسوخة صامتًا. لا طلب شبكة يخرج من
//! هذه الحزمة.
//!
//! المترجم حتى الآن (الموجة الحادية عشرة) وحدات نقية
//! مكتملة من `components/misc_metrics`:
//! [`features`] و[`pref_names`] و
//! [`page_percentage_metrics`] و[`brave_search_metrics`]
//! و[`default_browser_monitor`] و
//! [`general_browser_usage`] و[`autofill_metrics`] و
//! [`image_metadata_stripper_metrics`] و
//! [`language_metrics`] و[`menu_metrics`] و
//! [`navigation_source_metrics`] و[`new_tab_metrics`] و
//! [`page_metrics`] و[`privacy_hub_metrics`] و
//! [`quick_search_metrics`] و[`split_view_metrics`] و
//! [`tab_metrics`] و[`web3_metrics`] و
//! [`media_session_metrics`] و[`uptime_monitor`] و
//! [`misc_metrics_mojom`] و[`renderer`].
//!
//! غير المترجم عيوب صريحة مرقّمة MISC-01.. في
//! `docs/WAVE11-MISC-METRICS-AR.md` مع خريطة ملفات
//! أصل←Rust وجدول مواضع الإيقاف للمراجعة المستقلة
//! (بند 16). ليست «كامل» ولا «توأم».

#![forbid(unsafe_code)]

pub mod autofill_metrics;
pub mod bounds;
pub mod brave_search_metrics;
pub mod bucket;
pub mod default_browser_monitor;
pub mod engine_ids;
pub mod features;
pub mod general_browser_usage;
pub mod image_metadata_stripper_metrics;
pub mod language_metrics;
pub mod media_session_metrics;
pub mod menu_metrics;
pub mod misc_metrics_mojom;
pub mod navigation_source_metrics;
pub mod new_tab_metrics;
pub mod page_metrics;
pub mod page_percentage_metrics;
pub mod pref_names;
pub mod privacy_hub_metrics;
pub mod quick_search_metrics;
pub mod renderer;
pub mod split_view_metrics;
pub mod tab_metrics;
pub mod uptime_monitor;
pub mod web3_metrics;
