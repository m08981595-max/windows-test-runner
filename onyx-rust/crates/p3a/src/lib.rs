// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! P3A وBrave Stats وMetrics — ترجمة جزئية حرفية إلى
//! Rust من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! وفق SPEC-AR.md بنود 13–19: المحرك Chromium يبقى تحت
//! كما هو، وكل طبقة Brave تُترجم مكوّنًا بمكوّن بلا
//! تقريب ولا اختراع، وما لا يُترجم حرفيًا يُسجَّل عيب
//! مطابقة صريحًا، والنجاح الاحتفاظ بكل قدرات Brave
//! الأصلي بلا فقدان والسرعة مكسب إضافي بعدها (بند 18)،
//! وفروع NOTREACHED/CHECK إيقاف فوري كما الأصل وDCHECK
//! يقابله `debug_assert!` (بند 19).
//!
//! إرسال P3A وusage ping لخدمات سيرفر ليست في السورس؛
//! المترجم هنا عميل فقط، وثوابت النطاقات والمسارات
//! والترويسات باقية حرفيًا، والخدمات عيوب صريحة تحتاج
//! مقابلات عندنا ولا تُخترع ولا تُنسخ وجهة صامتًا في
//! التنفيذ. لا طلب شبكة يخرج من هذه الحزمة.
//!
//! المترجم حتى الآن (الموجة التاسعة) وحدات نقية مكتملة
//! من سبعة مواضع:
//! - [`bounds`][]: حدود Chromium المشتركة (features
//!   وvalues وprefs وسطر أوامر ووقت وhistograms).
//! - [`p3a_features`][] و[`pref_names`][] و[`switches`][]
//!   و[`metric_log_type`][] و[`region`][] (248 دولة)
//!   و[`metric_config`][] بمحوّل JSON و[`metric_names`][]
//!   (237 مقياسًا بجداولها الثلاثة) و
//!   [`metric_config_utils`][] و[`network_annotations`][]
//!   و[`utils`][] و[`p3a_config`][] و[`uploader`][]
//!   (ثوابت وقرار ما قبل الإرسال) و[`p3a_message`][]
//!   و[`histograms_braveizer`][] من `components/p3a`.
//! - [`bucket`][] و[`custom_attributes`][] و
//!   [`event_relay`][] و[`feature_usage`][] من
//!   `components/p3a_utils`.
//! - [`p3a_core_metrics`][] من `browser/p3a`.
//! - [`brave_stats_updater_util`][] من
//!   `components/brave_stats`.
//! - [`brave_stats_features`][] و
//!   [`brave_stats_updater_params`][] و
//!   [`first_run_util`][] و[`brave_stats_updater`][]
//!   (ثوابت وتعليق ومراقب) من `browser/brave_stats`.
//! - [`metrics_reporting_util`][] من `browser/metrics`؛
//!   `components/metrics` لا يحمل إلا `sources.gni`
//!   بتبعية واحدة في اللقطة.
//!
//! بقية المواضع السبعة لم تُترجم بعد ولا يُدّعى غير
//! ذلك: خدمة P3A ومدير الرسائل ومخازن السجلات
//! والمجدولات وConstellation/STAR والتشفير وNitro
//! والتهيئة البعيدة ومثبّت المكونات، وجسم محدّث Brave
//! Stats وطلبه الشبكي، وربط Chromium الفعلي كله.
//! العيوب مرقّمة P3A-01.. في `docs/WAVE9-P3A-AR.md`
//! مع خريطة ملفات أصل←Rust كاملة للمراجعة المستقلة
//! (بند 16). ليست «كامل» ولا «توأم».

#![forbid(unsafe_code)]

pub mod bounds;
pub mod brave_stats_features;
pub mod brave_stats_updater;
pub mod brave_stats_updater_params;
pub mod brave_stats_updater_util;
pub mod bucket;
pub mod custom_attributes;
pub mod event_relay;
pub mod feature_usage;
pub mod first_run_util;
pub mod histograms_braveizer;
pub mod metric_config;
pub mod metric_config_utils;
pub mod metric_log_type;
pub mod metric_names;
pub mod metrics_reporting_util;
pub mod network_annotations;
pub mod p3a_config;
pub mod p3a_core_metrics;
pub mod p3a_features;
pub mod p3a_message;
pub mod pref_names;
pub mod region;
pub mod switches;
pub mod uploader;
pub mod utils;
