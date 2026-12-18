// Copyright (c) 2021 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at http://mozilla.org/MPL/2.0/.

//! نوافذ Tor الخاصة — ترجمة جزئية حرفية إلى Rust من brave-core
//! (MPL 2.0)، commit `94b90e57081f23ad4fed2e803cd5f06a5708a85b`
//! (1.104.1)، وفق SPEC-AR.md بنود 14 و15 و16 و17: المحرك
//! Chromium يبقى تحت كما هو، وكل طبقة Brave تُترجم مكوّنًا
//! بمكوّن بلا تقريب ولا اختراع، وما لا يُترجم حرفيًا يُسجَّل
//! عيب مطابقة صريحًا.
//!
//! المترجم حتى الآن من `components/tor/` (الموجة الرابعة):
//! - `tor_utils.{h,cc}` → [`tor_utils`]: التحقق من أسطر
//!   الجسور وتصفيتها، `BridgesConfig` بقوائمه المدمجة الثابتة
//!   وتحويلاته من/إلى قاموس الـprefs، قرار ترحيل بروفايل Tor
//!   القديم، وقرار البروكسي المخصص المحلي فقط — باختبارات
//!   تعكس `tor_utils_unittest.cc` (22 اختبارًا) بنفس البيانات.
//! - `pref_names.h` و`tor_constants.h` وخطة تسجيل الـprefs من
//!   `tor_profile_service.cc` → [`pref_names`].
//!
//! بقية المكوّن لم تُترجم بعد ولا يُدّعى غير ذلك: عملية Tor
//! وإطلاقها (`tor_launcher_factory` و`tor_control` وبروتوكول
//! التحكم)، محدّثا عميل Tor والنقل الإضافي
//! (`brave_tor_client_updater` و
//! `brave_tor_pluggable_transport_updater` وثوابت مفاتيحهما في
//! `constants.{h,cc}`)، خدمة البروفايل
//! (`tor_profile_service_impl`)، فاحص البروكسي المخصص
//! (`custom_proxy_checker`)، مخنقات التنقل وonion-location،
//! مراقب الملفات، وموارد internals. عميل Tor الخارجي وتوزيعه
//! وتحديثه وخدمة moat للجسور تحتاج مقابلات عندنا (بند 6)؛
//! حدود Chromium الشبكية موثقة كعيوب مطابقة في [`tor_utils`]
//! والتفصيل وخريطة الملفات في `docs/WAVE4-TOR-AR.md`.

#![forbid(unsafe_code)]

pub mod pref_names;
pub mod tor_utils;

pub use tor_utils::{
    filter_bridge_lines, filter_bridge_lines_owned, get_custom_proxy, get_custom_proxy_port,
    is_valid_bridge_line, migrate_last_used_profile_decision, parse_custom_proxy, BridgesConfig,
    BuiltinBridges, BuiltinType, CustomProxyEndpoint, DictValue, IpAddressSpace, NetBoundary,
    ParsedHostPort, Usage, Value, MAX_BRIDGE_LINES, MAX_BRIDGE_LINE_LENGTH,
};
