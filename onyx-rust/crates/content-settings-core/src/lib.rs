// Copyright (c) 2026 The ONYX RUST Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at http://mozilla.org/MPL/2.0/.

//! content_settings — الموجة 13 من ONYX RUST.
//!
//! ترجمة حرفية إلى Rust من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)، المكوّن
//! `components/content_settings/` (5,009 سطرًا في 23 ملفًا). خريطة
//! الملفات والعيوب المرقّمة CSET-01... وجدول مواضع الإيقاف الفوري
//! في `docs/WAVE13-CONTENT-SETTINGS-AR.md`.
//!
//! المترجم هنا وحدات نقية مكتملة وقرارات مختبرة قصاد اختبارات
//! الأصل منعكسة بنفس البيانات والترتيب:
//! - `brave_content_settings_utils`: أنواع Shields وأسماؤها وتحويل
//!   الأنماط ومسار prefs ونموذج الجلسة.
//! - `brave_content_settings_pref_provider`: الترحيلات كلها
//!   (ResourceIds وV1→V4 وبصمة وتجميل وRemember1P) وقواعد الكوكيز
//!   وأنواعها وقرارات الحفظ.
//! - `brave_content_settings_browsing_data_utils`: قرارات مسح بيانات
//!   التصفح بترتيبها وفرع iOS.
//! - `brave_global_value_map` و`content_settings_util` و
//!   `remote_list_provider`: وحداتها كاملة بقدر نقائها.
//! - `brave_content_settings_agent_impl`: قرارات renderer النقية.
//! - `bounds`: حدود Chromium بأنواع بأسماء الأصل وبدائل صريحة.
//!
//! ما ليس هنا صراحة: ربط Chromium الحقيقي (PrefService و
//! HostContentSettingsMap وسجلّات الإعدادات وBlink/mojo وخدمة
//! webcompat) واختبارات المتصفح — عيوب CSET في وثيقة الموجة، فلا
//! يُقال عن content_settings «كامل» ولا «توأم» بعد. صفر تبعيات.

#![forbid(unsafe_code)]
// بنية الفروع المتداخلة وأسماء ToString/Next حرفية من الأصل.
#![allow(clippy::collapsible_if)]
#![allow(clippy::too_many_arguments)]
#![allow(clippy::should_implement_trait)]
#![allow(clippy::inherent_to_string)]

pub mod bounds;
pub mod brave_content_settings_agent_impl;
pub mod brave_content_settings_browsing_data_utils;
pub mod brave_content_settings_pref_provider;
pub mod brave_content_settings_utils;
pub mod brave_global_value_map;
pub mod brave_shield_constants;
pub mod content_settings_util;
pub mod remote_list_provider;
