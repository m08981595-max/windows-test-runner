// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! الوسائط وDRM وPDF والطباعة — ترجمة جزئية حرفية إلى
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
//! ترخيص Widevine يمنع توزيع ثنائياته وملفات `.sig`
//! واتفاقه وخادم المكونات تحتاج مقابلات عندنا؛ المترجم
//! هنا عميل وقرارات فقط، ولا ثنائي ولا توقيع ولا خادم
//! مخترع، ولا طلب شبكة يخرج من هذه الحزمة.
//!
//! المترجم حتى الآن (الموجة العاشرة) وحدات نقية مكتملة
//! من ستة مواضع:
//! - [`bounds`][]: حدود Chromium المشتركة (prefs وقرارات
//!   إذن وحالات مكوّن وأحجام وbitmap وذاكرة مشتركة
//!   وأعلام بناء).
//! - [`brave_drm_mojom`][] من `components/brave_drm`.
//! - [`widevine_constants`][] من `components/widevine`.
//! - [`widevine_utils`][] و[`widevine_permission_request`][]
//!   و[`brave_drm_tab_helper`][] و[`widevine_signing`][]
//!   من `browser/widevine`، مع [`pref_names`][] و
//!   [`permission_widevine_utils`][] تبعيتين مباشرتين.
//! - [`youtube_picture_in_picture_host`][] من
//!   `browser/media` (ملفه الوحيد).
//! - [`brave_player`][] ثوابت `player.html` من
//!   `components/brave_player` (ملفه الوحيد).
//! - [`pdf_to_bitmap_converter_mojom`][] و
//!   [`pdf_to_bitmap_converter`][] من `services/printing`.
//!
//! بقية المواضع الستة لم تُترجم بعد ولا يُدّعى غير ذلك:
//! ربط Chromium وmojo والفقاعة والتبويب، وثنائي Widevine
//! وتوقيعه وخادم مكوناته، ومحرك PDF/Skia، وواجهة
//! المشغّل، وتنفيذ PiP على Android، والكودكات المرخصة.
//! العيوب مرقّمة MEDIA-01.. في
//! `docs/WAVE10-MEDIA-AR.md` مع خريطة ملفات أصل←Rust
//! كاملة للمراجعة المستقلة (بند 16). ليست «كامل» ولا
//! «توأم».

#![forbid(unsafe_code)]

pub mod bounds;
pub mod brave_drm_mojom;
pub mod brave_drm_tab_helper;
pub mod brave_player;
pub mod pdf_to_bitmap_converter;
pub mod pdf_to_bitmap_converter_mojom;
pub mod permission_widevine_utils;
pub mod pref_names;
/// جسر دمج shell (MERGE2): إعادة بناء من عندنا تفوّض
/// للوحدات المترجمة، ليست ترجمة حرفية.
pub mod shell_bridge;
pub mod widevine_constants;
pub mod widevine_permission_request;
pub mod widevine_signing;
pub mod widevine_utils;
pub mod youtube_picture_in_picture_host;
