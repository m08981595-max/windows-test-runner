// Copyright (c) 2026 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! Containers — حاويات تبويبات بهويات منفصلة داخل نفس البروفايل
//! (الموجة 13).
//!
//! ترجمة حرفية إلى Rust من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)، المكوّن
//! `components/containers/` (52 ملفًا، 5,059 سطرًا). خريطة
//! الملفات والعيوب المرقّمة CONT-01... وجدول مواضع الإيقاف
//! الفوري في `docs/WAVE13-CONTAINERS-AR.md`.
//!
//! المترجم هنا وحدات نقية مكتملة وقرارات مختبرة قصاد اختبارات
//! الأصل منعكسة بنفس البيانات والترتيب:
//! - `buildflags`: اشتقاق `enable_containers`.
//! - `features` و`switches`: تعريف `kContainers` المفعّل
//!   افتراضيًا ومفتاحا سطر الأوامر.
//! - `pref_names` و`prefs` و`prefs_registration`: أسماء
//!   الـprefs الأربعة وقراءة/كتابة القائمة والمستعمل محليًا
//!   وهدف التبويب الجديد، والتسجيل بترتيبه وافتراضية القناة
//!   وتجاوز Finch.
//! - `mojom`: قيم Icon وContainer وNewTabTarget و
//!   ContainerOperationError بترتيبها.
//! - `default_containers_list`: المعرفات الثابتة الأربعة
//!   وترتيب الأيقونات والألوان.
//! - `temporary_container` و`unknown_container`: بادئة `t-`
//!   واسم BIP39 كلمتين وقائمتا الأيقونات والألوان، والحاوية
//!   المجهولة بلونها واسم أول 8 أحرف.
//! - `command_line_container` و`container_specifier`: قرار
//!   مفتاحي `--container`/`--temporary-container`.
//! - `containers_service` و`containers_service_observer`:
//!   الحاويات وقت التشغيل والحصر وتنظيف اليتامى ومسح هدف
//!   التبويب الجديد والمراقبون.
//! - `containers_settings_handler`: CRUD وإعادة الترتيب
//!   والتحقق (اسم/أيقونة/لون) وهدف التبويب الجديد.
//! - `storage_partition_utils` و`session_utils` و
//!   `tab_restore_utils` و`containers_web_contents_user_data`:
//!   مفتاح قسم التخزين وترميز البادئة في الرابط واستعادة
//!   التبويب ونسخ حالة المهمل.
//! - `bounds`: حدود Chromium (Value وPrefService وGURL و
//!   SkColor وغيرها) بأنواع بأسماء الأصل وبدائل صريحة لا
//!   تنفيذ مخترع.
//!
//! ما ليس هنا صراحة: ربط Chromium كله (FeatureList و
//! PrefService الحقيقي وPrefChangeRegistrar وKeyedService و
//! WebContents/SiteInstance وColorProvider وl10n وUUID و
//! BIP39)، نقل mojo، واجهة الإعدادات، وتطبيق بادئة الجلسة في
//! patches خارج المكوّن — عيوب CONT-01... في وثيقة الموجة،
//! فلا يُقال عن containers «كامل» ولا «توأم» بعد. صفر
//! تبعيات خارجية.

#![forbid(unsafe_code)]

pub mod bounds;
pub mod buildflags;
pub mod command_line_container;
pub mod container_specifier;
pub mod containers_service;
pub mod containers_service_observer;
pub mod containers_settings_handler;
pub mod containers_web_contents_user_data;
pub mod default_containers_list;
pub mod features;
pub mod mojom;
pub mod pref_names;
pub mod prefs;
pub mod prefs_registration;
pub mod session_utils;
pub mod storage_partition_utils;
pub mod switches;
pub mod tab_restore_utils;
pub mod temporary_container;
pub mod unknown_container;

#[cfg(test)]
mod containers_test_utils;
