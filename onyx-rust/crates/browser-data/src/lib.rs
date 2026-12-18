// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! التنزيلات والإشارات والتاريخ والجلسات والملفات
//! الشخصية — ترجمة جزئية حرفية إلى Rust من brave-core
//! (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! وفق SPEC-AR.md بنود 13–19: المحرك Chromium يبقى تحت
//! كما هو وقلب التنزيلات والتاريخ والجلسات فيه، وكل
//! طبقة Brave تُترجم مكوّنًا بمكوّن بلا تقريب ولا
//! اختراع، وما لا يُترجم حرفيًا يُسجَّل عيب مطابقة
//! صريحًا، والنجاح الاحتفاظ بكل قدرات Brave الأصلي
//! بلا فقدان والسرعة مكسب إضافي بعدها (بند 18)، وفروع
//! NOTREACHED/CHECK إيقاف فوري كما الأصل وDCHECK
//! و`assert` في Java يقابلهما `debug_assert!` فقط،
//! بلا تعميم على أخطاء عادية (بندا 19 و20؛ جرد
//! مواضع الإيقاف في ملحق بند 20 بوثيقة المراجعة 6).
//!
//! المترجم حتى الآن (الموجة التاسعة) وحدات نقية مكتملة
//! من ستة مواضع:
//! - [`download_manager_delegate`]: قرار إتمام التنزيل
//!   مع تجريد IPTC من `browser/download`.
//! - [`download_android`]: قرارات تنزيلات Android.
//! - [`bookmarks_android`]: إشارات Android المرجعية.
//! - [`history_sync_controllers`] و[`history_retention`]:
//!   متحكما مزامنة التاريخ واحتفاظه وعدد مواقع القمة.
//! - [`session_keys`] و[`serialized_navigation`]: مفاتيح
//!   الجلسة وتخصيص تنقّلها المسلسل.
//! - [`profile_util`] و[`profile_manager`] و
//!   [`custom_profile_image`] و[`profile_avatar`] و
//!   [`renderer_updater_factory`]: الملفات الشخصية.
//!
//! خريطة الملفات والعيوب المرقمة BDATA في
//! `docs/WAVE9-BROWSER-DATA-AR.md`.

#![forbid(unsafe_code)]

pub mod bookmarks_android;
pub mod custom_profile_image;
pub mod download_android;
pub mod download_manager_delegate;
pub mod history_retention;
pub mod history_sync_controllers;
pub mod profile_avatar;
pub mod profile_manager;
pub mod profile_util;
pub mod renderer_updater_factory;
pub mod serialized_navigation;
pub mod session_keys;
/// جسر دمج shell (MERGE2): إعادة بناء من عندنا تفوّض
/// للوحدات المترجمة، ليست ترجمة حرفية.
pub mod shell_bridge;
