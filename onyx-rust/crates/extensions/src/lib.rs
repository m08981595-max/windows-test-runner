// Copyright (c) 2019 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! تخصيص Brave لنظام الإضافات — ترجمة جزئية حرفية إلى
//! Rust من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! وفق SPEC-AR.md بنود 13–19: قلب نظام الإضافات MV3 في
//! محرك Chromium يبقى كما هو تحت بلا ترجمة ولا استبدال
//! (بند 14)، وهنا تخصيص Brave وحده مكوّنًا بمكوّن بلا
//! تقريب ولا اختراع (بند 15)، والنجاح الاحتفاظ بكل
//! قدرات Brave والسرعة مكسب إضافي بعدها (بند 18)،
//! وفروع `NOTREACHED`/`CHECK` تحتفظ بالإيقاف الفوري كما
//! الأصل بلا قيم افتراضية آمنة (بند 19). ما لم يُترجم
//! عيب مطابقة صريح مرقّم في `docs/WAVE6-EXTENSIONS-AR.md`،
//! لا قدرة محذوفة صامتًا. ليست «كامل» ولا «توأم».
//!
//! المترجم حتى الآن (الموجة السادسة):
//! - وحدة [`extension_ids`]: `chromium_src/extensions/common/
//!   constants.{h,cc}` — معرّفات الإضافات وخرائط MV2
//!   وفحوصها وقت الترجمة.
//! - وحدة [`brave_extensions_client`]:
//!   `common/extensions/brave_extensions_client.{h,cc}`.
//! - وحدة [`api_features`]: ملفات
//!   `common/extensions/api/_*_features.json` الأربعة.
//! - وحدة [`brave_extensions_api_provider`]:
//!   `common/extensions/brave_extensions_api_provider.*`
//!   باختبارها الأصلي منعكسًا.
//! - وحدة [`brave_extensions_api_client`]:
//!   `browser/extensions/api/brave_extensions_api_client.*`
//!   باختبارها الأصلي منعكسًا.
//! - وحدة [`brave_theme_api`]:
//!   `browser/extensions/api/brave_theme_api.*` باختبارها
//!   الأصلي منعكسًا.
//! - وحدة [`brave_extension_provider`]:
//!   `browser/extensions/brave_extension_provider.{h,cc}`.
//! - وحدة [`brave_component_loader`]: منطق قرار
//!   `browser/extensions/brave_component_loader.{h,cc}`.
//! - وحدة [`extension_malware_blocklist_enforcer`]: قرار مسح
//!   `browser/extensions/extension_malware_blocklist_enforcer.{h,cc}`.
//! - وحدة [`updater`]: `browser/extensions/updater/features.*`
//!   وقرارات `brave_update_client_config.*`.
//! - وحدة [`brave_extension_manifest`]:
//!   `components/brave_extension/extension/brave_extension/manifest.json`.
//!
//! حدود Chromium في كل وحدة واجهات trait بأسماء الأصل
//! بلا تنفيذ إنتاجي مخترع، وصفر تبعيات خارجية.

#![forbid(unsafe_code)]

pub mod api_features;
pub mod brave_component_loader;
pub mod brave_extension_manifest;
pub mod brave_extension_provider;
pub mod brave_extensions_api_client;
pub mod brave_extensions_api_provider;
pub mod brave_extensions_client;
pub mod brave_theme_api;
pub mod extension_ids;
pub mod extension_malware_blocklist_enforcer;
/// جسر دمج shell (MERGE2): إعادة بناء من عندنا تفوّض
/// للوحدات المترجمة، ليست ترجمة حرفية.
pub mod shell_bridge;
pub mod updater;
