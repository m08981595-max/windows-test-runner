// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! Email Aliases — أسماء بريد مستعارة (الموجة 12).
//!
//! ترجمة حرفية إلى Rust من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)، المكوّن
//! `components/email_aliases/`. خريطة الملفات والعيوب المرقّمة
//! EALIAS-01... وجدول مواضع الإيقاف الفوري في
//! `docs/WAVE12-EMAIL-ALIASES-AR.md`.
//!
//! المترجم هنا وحدات نقية مكتملة وقرارات مختبرة قصاد اختبارات
//! الأصل منعكسة بنفس البيانات والترتيب قدر الإمكان:
//! - `buildflags`: اشتقاق `enable_email_aliases`.
//! - `features`: تعريف `kEmailAliases` وقرارا التفعيل.
//! - `constants`: رابط صفحة الإعدادات ومضيفها.
//! - `pref_names`: أسماء الـprefs الثمانية.
//! - `email_aliases_mojom`: الثابت والبنى والاتحاد والواجهات
//!   الخمس.
//! - `email_aliases_api`: قواميس JSON الثمانية من الـidl.
//! - `email_aliases_endpoints`: الـendpoints الأربعة ببادئتها
//!   ومساراتها وطرقها حرفيًا.
//! - `email_aliases_auth`: حالة المصادقة وقرارات التوكن والانفصال.
//! - `email_aliases_notes`: ملاحظات الأسماء في الـprefs.
//! - `email_aliases_metrics`: مقاييس النسخ والملاحظات وطريقة
//!   صفحة الإعدادات وحضور الأسماء.
//! - `email_aliases_service`: قرارات الخدمة كلها (إنشاء/تحديث/
//!   حذف/تحديث قائمة/تخزين/promo) بترتيب فروع الأصل.
//! - `test_utils`: رابط خدمة الاختبار.
//! - `bounds`: حدود Chromium والمكونات المجاورة بأسماء الأصل فقط.
//!
//! ما ليس هنا صراحة: واجهة WebUI في `resources/` (TypeScript/
//! React واختباراتها)، ونقل mojo، وربط Chromium كله (FeatureList
//! وPrefService الحقيقي والشبكة وendpoint_client)، وخدمة الحساب،
//! وسيرفر الأسماء المستعارة على نطاق Brave الذي يحتاج مقابلًا
//! عندنا — عيوب EALIAS-01... في وثيقة الموجة، فلا يُقال عن
//! email_aliases «كامل» ولا «توأم» بعد. صفر تبعيات خارجية.
//!
//! بندا 19/20: مواضع `CHECK` الثمانية في المكوّن وتاسع في
//! `endpoint_client::SetBearerToken` على مسار `MakeRequest`
//! المترجم إيقاف فوري كامل
//! (`assert!` مع `panic = "abort"` في release) في مواضعها فقط،
//! موثقة الاستحالة ومختبرة `should_panic`؛ لا `NOTREACHED` ولا
//! `DCHECK` في المكوّن نفسه (DCHECK الوحيد في `p3a_utils::bucket`
//! المجاور يقابله `debug_assert!`)؛ والأخطاء العادية (خطأ سيرفر،
//! لا جسم رد، خطأ توكن، ملاحظة غائبة) كما الأصل بلا إيقاف، ولا
//! مواضع إنهاء Rust صرفة بلا مقابل أصلي.

#![forbid(unsafe_code)]

pub mod bounds;
pub mod buildflags;
pub mod constants;
pub mod email_aliases_api;
pub mod email_aliases_auth;
pub mod email_aliases_endpoints;
pub mod email_aliases_metrics;
pub mod email_aliases_mojom;
pub mod email_aliases_notes;
pub mod email_aliases_service;
pub mod features;
pub mod pref_names;
pub mod test_utils;
