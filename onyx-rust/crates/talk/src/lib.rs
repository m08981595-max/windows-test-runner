//! Talk — أسماء prefs وbuildflag وقرارات تفعيل نقية (الموجة السابعة).
//!
//! ترجمة حرفية إلى Rust من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1). المكوّن
//! نفسه صغير: `components/brave_talk/` فيه `pref_names.h` و
//! `buildflags/` فقط (و`BUILD.gn`). بقية منطق Talk النقي متناثر
//! في مستهلكين خارج المكوّن، تُرجم النقي منه هنا بقرارات صريحة
//! مع مرجع كل قرار:
//! - `buildflags`: `components/brave_talk/buildflags/buildflags.gni`
//!   و`BUILD.gn` (اشتقاق `enable_brave_talk` و`ENABLE_BRAVE_TALK`).
//! - `pref_names`: `components/brave_talk/pref_names.h` كاملًا،
//!   وافتراضيات التسجيل من `browser/brave_profile_prefs.cc`.
//! - `talk_decisions`: قرارات التفعيل/الإخفاء النقية من
//!   `components/sidebar/browser/` و`browser/ui/commands/` و
//!   `browser/ui/brave_browser_command_controller.cc` و
//!   `browser/ui/webui/brave_new_tab_page_refresh/` و
//!   `browser/ui/webui/new_tab_page/` و`browser/policy/` و
//!   `browser/extensions/api/settings_private/brave_prefs_util.cc` و
//!   `browser/brave_origin/brave_origin_service_factory.cc`.
//! - `brave_talk_api`: `browser/extensions/api/brave_talk_api.h/.cc`
//!   و`common/extensions/api/brave_talk.json` (قرار `isSupported`).
//!
//! ما ليس هنا صراحة: خدمة المكالمات نفسها. Talk في الأصل واجهة
//! ويب على سيرفر Brave (`talk.brave.com`)؛ كود السيرفر وحساباته
//! ليسا في السورس، والتوأم يحتاج مقابلًا عندنا (SPEC-AR.md
//! بند 6) — لا يُخترع هنا ولا يُدّعى. الثوابت تحمل نطاق Brave
//! حرفيًا كما في الأصل لأن بديلنا الخادمي غير موجود بعد؛ تغييرها
//! لنطاق مخترع الآن يكسر الأمانة السلوكية، وتُستبدل حين يقوم
//! مقابلنا. لذلك لا يُقال عن Talk كقدرة «كامل» ولا «توأم»:
//! المترجم هنا هو منطق العميل النقي فقط، والخدمة غائبة (عيب
//! TALK-01 في `docs/WAVE7-TALK-AR.md`).
//!
//! حدود Chromium (PrefService/Profile/GURL/ExtensionFunction)
//! traits/أنواع بأسماء الأصل؛ تنفيذها طبقة Chromium تحت كما هو
//! (بند 14) ولم يُترجم هنا. لا تبعيات خارجية إطلاقًا.

#![forbid(unsafe_code)]

pub mod brave_talk_api;
pub mod buildflags;
pub mod pref_names;
pub mod talk_decisions;

// Copyright (c) 2025 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.
