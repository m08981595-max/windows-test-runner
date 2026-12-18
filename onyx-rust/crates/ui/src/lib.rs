// Copyright (c) 2020 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at http://mozilla.org/MPL/2.0/.

//! واجهة المستخدم وصفحة التبويب الجديد — ترجمة جزئية حرفية إلى
//! Rust من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)، وفق
//! SPEC-AR.md بنود 13–17: المحرك Chromium يبقى تحت كما هو
//! (بند 14)، والترجمة مكوّنًا بمكوّن بلا تقريب ولا اختراع
//! (بند 15)، وما لا يُترجم حرفيًا عيب مطابقة صريح.
//!
//! المترجم حتى الآن (الموجة الخامسة) من
//! `components/ntp_background_images/`:
//! - `common/` كاملة → [`ntp_common`]: الثوابت وأسماء الـprefs
//!   السبعة و`view_counter_pref_registry` بتسجيلاته وترحيله.
//! - ثوابت وقرارات `browser/` الصغيرة → [`ntp_browser`]:
//!   `features` و`switches` و`url_constants` و`ntp_p3a_util`
//!   و`component_ready_callback` وعلم بناء الخلفية المخصصة.
//! - `browser/ntp_background_images_data.{h,cc}` → [`ntp_data`].
//! - `browser/view_counter_model.{h,cc}` → [`view_counter_model`]
//!   باختبارات تعكس اختبارات الأصل التسعة.
//! - منطق قرارات `browser/ntp_background_images_service.{h,cc}`
//!   النقي → [`ntp_service`].
//! - `browser/wallpapers/` عدا مزوّد New Tab Takeover →
//!   [`ntp_wallpapers`]: المزوّدون الأربعة والـselector والـutil.
//!
//! بقية الواجهة لم تُترجم بعد ولا يُدّعى غير ذلك: بقية
//! `ntp_background_images` (المحتوى المموّل ومواقعه ومصادره،
//! `view_counter_service`، مثبّت المكوّن، خدمة الخلفية
//! المخصصة، الـmojom)، و`browser/ui/` و`ui/` كاملتين
//! (نوافذ وتبويبات وأشرطة أدوات ورسم). سيرفرات صور/مكوّنات
//! Brave ليست في السورس وتحتاج مقابلًا عندنا (بند 6)؛ حدود
//! Chromium وعيوب المطابقة الصريحة موثقة في رأس كل وحدة،
//! والتفصيل وخريطة الملفات في `docs/WAVE5-NTP-AR.md`.

#![forbid(unsafe_code)]

pub mod ntp_browser;
pub mod ntp_common;
pub mod ntp_data;
pub mod ntp_service;
pub mod ntp_wallpapers;
pub mod view_counter_model;
