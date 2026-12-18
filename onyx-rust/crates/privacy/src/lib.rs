// Copyright (c) 2021 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! مكونات خصوصية منفصلة في الأصل جُمعت في حزمة واحدة عندنا:
//! debounce وquery_filter وGlobal Privacy Control والتخزين
//! المؤقت — ترجمة جزئية حرفية إلى Rust من brave-core
//! (MPL 2.0)، commit `94b90e57081f23ad4fed2e803cd5f06a5708a85b`
//! (1.104.1)، وفق SPEC-AR.md بنود 14 و15 و16 و17 و18:
//! المحرك Chromium يبقى تحت كما هو، وكل طبقة Brave تُترجم
//! مكوّنًا بمكوّن بلا تقريب ولا اختراع، وما لا يُترجم حرفيًا
//! عيب مطابقة صريح، ولا اختصار لأي قدرة بحجة الخفة أو
//! السرعة — النجاح الاحتفاظ بكل قدرات Brave الأصلي بلا
//! فقدان، والسرعة مكسب إضافي بعدها (بند 18).
//!
//! المترجم حتى الآن (الموجة الخامسة):
//! - `components/global_privacy_control/` كاملة →
//!   [`global_privacy_control`]: دالة التفعيل واسم الـpref،
//!   باختبارات الأصل الأربع. بقية ميزة GPC (ترويسة `Sec-GPC`
//!   و`navigator.globalPrivacyControl` والسياسة وتسجيل
//!   الـpref) في `browser/` و`chromium_src/` و`ios/` خارج
//!   هذا المكوّن ولم تُترجم بعد.
//! - `components/debounce/core/browser/debounce_rule.{h,cc}`
//!   → [`debounce_rule`]: منطق القاعدة كله بفروعه وقيمه
//!   ورسائل `VLOG(1)`، باختبارات الأصل الثلاثين. حدود
//!   Chromium التي يستدعيها (GURL وURLPatternSet وeTLD وRE2
//!   وقارئ JSON وفك الترميز وPrefService) واجهات بأسماء
//!   الأصل بلا تنفيذ إنتاجي حتى يقوم الربط — عيوب مطابقة
//!   صريحة في رأس الوحدة، لا قدرات محذوفة.
//! - حد `PrefService` المشترك → [`pref_service`].
//!
//! لم يُترجم بعد ولا يُدّعى غير ذلك: بقية `components/debounce/`
//! (الخدمة والمثبّت الذي يجلب قائمة القواعد من الشبكة ومخنق
//! التنقل و`core/common` وجسر iOS)، و`components/query_filter/`
//! كاملة، و`components/ephemeral_storage/` كاملة. قائمة قواعد
//! debounce نفسها ليست في سورس العميل وتحتاج مقابلًا عندنا
//! (بند 6)؛ ثوابتها ومفاتيحها هنا حرفية كما في الأصل.
//! التفصيل وخريطة الملفات والعيوب في
//! `docs/WAVE5-PRIVACY-AR.md`، ومراجعتها المستقلة في
//! `docs/REVIEW2-PRIVACY-AR.md`. لا ثوابت هيكل مخترعة هنا
//! (عيب-80 في المراجعة الثانية).

#![forbid(unsafe_code)]

pub mod debounce_rule;
pub mod global_privacy_control;
pub mod pref_service;

pub use debounce_rule::{
    ChromiumBoundary, CompiledRegex, DebounceAction, DebouncePrependScheme, DebounceRule, Gurl,
    JsonValue, UrlPattern, UrlPatternSet,
};
pub use global_privacy_control::is_global_privacy_control_enabled;
pub use global_privacy_control::pref_names::K_GLOBAL_PRIVACY_CONTROL_ENABLED;
pub use pref_service::{PrefService, Preference};

/// جسر دمج shell (فريق C6-WALLET، بند 22) — انظر رأس الوحدة.
pub mod shell_bridge;
