// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Web Discovery وWebCompat وWebCompat Reporter — ترجمة
//! جزئية حرفية إلى Rust من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! وفق SPEC-AR.md بنود 13–19: المحرك Chromium يبقى تحت
//! كما هو، وكل طبقة Brave تُترجم مكوّنًا بمكوّن بلا
//! تقريب ولا اختراع، وما لا يُترجم حرفيًا يُسجَّل عيب
//! مطابقة صريحًا، والنجاح الاحتفاظ بكل قدرات Brave
//! الأصلي بلا فقدان والسرعة مكسب إضافي بعدها (بند 18)،
//! وفروع NOTREACHED/CHECK إيقاف فوري كما الأصل وDCHECK
//! يقابله `debug_assert!` (بند 19).
//!
//! خدمة Web Discovery (collector/quorum/patterns) وقائمة
//! استثناءات WebCompat من مكوّن Local Data ونقطة نهاية
//! إبلاغ WebCompat خدمات بسيرفرات ليست في السورس؛
//! المترجم هنا عميل فقط، وثوابت النطاقات والبادئات باقية
//! حرفيًا، والخدمات عيوب صريحة تحتاج مقابلات عندنا ولا
//! تُخترع.
//!
//! المترجم حتى الآن (الموجة التاسعة) وحدات نقية مكتملة
//! من خمسة مواضع:
//! - [`web_discovery_pref_names`][]: أسماء prefs من
//!   `components/web_discovery/browser/pref_names.h`.
//! - [`web_discovery_features`][]: feature وparam بشرط
//!   Android من `components/web_discovery/common/
//!   features.{h,cc}`.
//! - [`web_discovery_buildflags`][]: تعريفا
//!   `enable_web_discovery_native` و`enable_web_discovery`
//!   من `components/web_discovery/buildflags/buildflags.gni`.
//! - [`web_discovery_mojom`][]: أنواع وواجهة
//!   `DocumentExtractor` من `components/web_discovery/
//!   common/web_discovery.mojom`.
//! - [`web_discovery_util`][]: الثوابت وسياسة الـbackoff
//!   وبناء المضيفين ونقطة patterns وطلب المورد وتنسيق
//!   التاريخ وفك مكوّن الرابط واستخراج قيمة الاستعلام
//!   وتحويل الأبجدي الرقمي من `components/web_discovery/
//!   browser/util.{h,cc}`.
//! - [`web_discovery_cta_util`][]: حالة CTA وقرار إظهار
//!   الـinfobar باختبار الأصل منعكسًا من
//!   `browser/web_discovery/web_discovery_cta_util.{h,cc}`.
//! - [`webcompat_features`][]: feature خدمة الاستثناءات
//!   من `components/webcompat/core/common/features.{h,cc}`.
//! - [`webcompat_exceptions_service`][]: خريطة أسماء
//!   الاستثناءات العشرين وتحليل القواعد وتقديم الأنماط
//!   باختبار الأصل منعكسًا جزئيًا من `components/
//!   webcompat/content/browser/
//!   webcompat_exceptions_service.{h,cc}`.
//! - [`webcompat_reporter_pref_names`][]: اسما pref
//!   وتسجيلهما من `components/webcompat_reporter/common/
//!   pref_names.{h,cc}`.
//! - [`webcompat_reporter_buildflags`][]: نقطة نهاية
//!   الإبلاغ من `components/webcompat_reporter/buildflags/
//!   buildflags.gni`.
//! - [`webcompat_reporter_mojom`][]: أنواع وفئات وواجهة
//!   المُبلِّغ من `components/webcompat_reporter/common/
//!   webcompat_reporter.mojom`.
//! - [`webcompat_reporter_fields`][]: أسماء حقول التقرير
//!   ودالتا نص وضعَي الحظر بفرعَي NOTREACHED من
//!   `components/webcompat_reporter/browser/fields.{h,cc}`.
//! - [`webcompat_reporter_utils`][]: معرّفات المكوّنات
//!   المُبلَّغ عن إصدارها وقرارها وتحويل المنطقي لنص من
//!   `components/webcompat_reporter/browser/
//!   webcompat_reporter_utils.{h,cc}`.
//!
//! بقية المكونات الخمسة (خدمة Web Discovery وكاشط
//! المحتوى والاعتمادات المجهولة والتشفير، وخدمة
//! المُبلِّغ ورافع التقارير وواجهته) لم تُترجم بعد؛
//! العيوب مرقّمة WDISC-01.. في
//! `docs/WAVE9-WEB-DISCOVERY-AR.md`.

#![forbid(unsafe_code)]

pub mod web_discovery_buildflags;
pub mod web_discovery_cta_util;
pub mod web_discovery_features;
pub mod web_discovery_mojom;
pub mod web_discovery_pref_names;
pub mod web_discovery_util;
pub mod webcompat_exceptions_service;
pub mod webcompat_features;
pub mod webcompat_reporter_buildflags;
pub mod webcompat_reporter_fields;
pub mod webcompat_reporter_mojom;
pub mod webcompat_reporter_pref_names;
pub mod webcompat_reporter_utils;
