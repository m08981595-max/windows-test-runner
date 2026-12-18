// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! الأمان وSafe Browsing والصفحات البينية والشهادات
//! وSafeBuiltins — ترجمة جزئية حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! وفق SPEC-AR.md بنود 13–20: المحرك Chromium يبقى تحت
//! كما هو، وكل طبقة Brave تُترجم مكوّنًا بمكوّن بلا
//! تقريب ولا اختراع، وما لا يُترجم حرفيًا يُسجَّل عيب
//! مطابقة صريحًا، والنجاح الاحتفاظ بكل قدرات Brave
//! الأصلي بلا فقدان والسرعة مكسب إضافي بعدها (بند 18)،
//! وفروع NOTREACHED/CHECK إيقاف فوري كما الأصل وDCHECK
//! يقابله `debug_assert!` (بندا 19 و20).
//!
//! خدمتا SafetyNet/Safe Browsing ونقطة
//! `safebrowsing.brave.com` ليستا في السورس؛ المترجم
//! هنا عميل فقط، والثوابت باقية حرفيًا، والخدمات عيوب
//! صريحة تحتاج مقابلات عندنا ولا تُخترع. لا طلب شبكة
//! يخرج من هذه الحزمة ولا مفتاح API مضمّن فيها.
//!
//! المترجم حتى الآن (الموجة العاشرة) وحدات نقية مكتملة
//! من ستة مواضع:
//! - [`bounds`][]: حدود Chromium وAndroid وGMS وV8
//!   المشتركة بأسماء الأصل.
//! - [`brave_safe_browsing_utils`][] و
//!   [`brave_safe_browsing_api_handler`][] من
//!   `components/safe_browsing` (Android Java).
//! - [`safebrowsing_buildflags`][] من
//!   `components/safebrowsing` (نقطة النهاية).
//! - [`brave_radio_button_group_safe_browsing_preference`][]
//!   و[`client_side_detection_service_factory_browsertest`][]
//!   من `browser/safe_browsing`.
//! - [`interstitial_common_css`][] من
//!   `components/security_interstitials` (الملف الوحيد
//!   في الموضع باللقطة).
//! - [`generate_root_cert_list`][] من `net/cert`
//!   (المولّد واختباره وهدف بنائه وpresubmit).
//! - [`safe_builtins`][] و[`safe_builtins_helpers`][]
//!   من `components/safe_builtins`.
//!
//! بقية المواضع الستة وما يتصل بها لم تُترجم بعد ولا
//! يُدّعى غير ذلك: ربط Chromium وGMS وV8 الفعلي،
//! وتجاوزات `chromium_src/` وpatches المتصلة بالأمان،
//! وبيانات شهادات Chromium. العيوب مرقّمة SEC-01.. في
//! `docs/WAVE10-SECURITY-AR.md` مع خريطة ملفات
//! أصل←Rust كاملة للمراجعة المستقلة (بند 16). ليست
//! «كامل» ولا «توأم».

#![forbid(unsafe_code)]

pub mod bounds;
pub mod brave_radio_button_group_safe_browsing_preference;
pub mod brave_safe_browsing_api_handler;
pub mod brave_safe_browsing_utils;
pub mod client_side_detection_service_factory_browsertest;
pub mod generate_root_cert_list;
pub mod interstitial_common_css;
pub mod safe_builtins;
pub mod safe_builtins_helpers;
pub mod safebrowsing_buildflags;

/// جسر دمج shell (فريق C6-WALLET، بند 22) — انظر رأس الوحدة.
pub mod shell_bridge;
