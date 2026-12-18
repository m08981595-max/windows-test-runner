// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Permissions — ترجمة جزئية حرفية إلى Rust من
//! `components/permissions` في brave-core (MPL 2.0)،
//! commit `94b90e57081f23ad4fed2e803cd5f06a5708a85b`
//! (1.104.1)، وفق SPEC-AR.md بنود 13–20: المحرك
//! Chromium يبقى تحت كما هو، وكل طبقة Brave تُترجم
//! مكوّنًا بمكوّن بلا تقريب ولا اختراع، وما لا يُترجم
//! حرفيًا يُسجَّل عيب مطابقة صريحًا، والنجاح الاحتفاظ
//! بكل قدرات Brave الأصلي بلا فقدان والسرعة مكسب
//! إضافي بعدها (بند 18)، وفروع NOTREACHED/CHECK
//! إيقاف فوري كما الأصل وDCHECK يقابله
//! `debug_assert!` (بندا 19 و20).
//!
//! المترجم حتى الآن (الموجة العاشرة) وحدات نقية
//! مكتملة من المكوّن:
//! - [`bounds`]: حدود Chromium المشتركة (وقت وGURL
//!   وإعدادات محتوى وقيم وprefs وسطر أوامر وطلبات
//!   وخريطة إعدادات ومؤقّت ومهام وhistograms).
//! - [`permission_lifetime_pref_names`] و
//!   [`permission_lifetime_options`] و
//!   [`permission_lifetime_utils`] و
//!   [`permission_origins`] و
//!   [`permission_expiration_key`] و
//!   [`permission_expirations`] (حاوية الانتهاءات
//!   ومزامنة الـpref كاملة) و
//!   [`permission_origin_lifetime_monitor`] و
//!   [`permission_lifetime_manager`] (قرار العمر
//!   والمؤقّت وإعادة الضبط) و
//!   [`permission_widevine_utils`].
//! - سياقات [`brave_google_sign_in_permission_context`]
//!   و[`brave_open_ai_chat_permission_context`] و
//!   [`brave_wallet_account_permission_context`] و
//!   [`brave_wallet_permission_context`].
//! - [`android_permission_dialog`]: حالة delegate
//!   وثوابت/قرارات model النقية.
//!
//! بقية المكوّن لم تُترجم بعد ولا يُدّعى غير ذلك:
//! بناء واجهة Android وترجماتها، تنفيذ
//! `PermissionsClient::CanBypassEmbeddingOriginCheck`
//! (خارج هذا الموضع في الأصل)، وربط Chromium الفعلي
//! كله. العيوب مرقّمة PERM-01.. في
//! `docs/WAVE10-PERMISSIONS-AR.md` مع خريطة ملفات
//! أصل←Rust كاملة للمراجعة المستقلة (بند 16).
//! ليست «كامل» ولا «توأم».

#![forbid(unsafe_code)]

pub mod android_permission_dialog;
pub mod bounds;
pub mod brave_google_sign_in_permission_context;
pub mod brave_open_ai_chat_permission_context;
pub mod brave_wallet_account_permission_context;
pub mod brave_wallet_permission_context;
pub mod permission_expiration_key;
pub mod permission_expirations;
pub mod permission_lifetime_manager;
pub mod permission_lifetime_options;
pub mod permission_lifetime_pref_names;
pub mod permission_lifetime_utils;
pub mod permission_origin_lifetime_monitor;
pub mod permission_origins;
pub mod permission_widevine_utils;

/// جسر دمج shell (فريق C6-WALLET، بند 22) — انظر رأس الوحدة.
pub mod shell_bridge;
