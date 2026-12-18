// Copyright (c) 2022 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! Brave News في صفحة التبويب الجديد — ترجمة جزئية إلى Rust
//! من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1).
//!
//! المترجم حتى الآن من `components/brave_news/`:
//! - `common/locales_helper.{h,cc}` → [`locales_helper`]:
//!   لغات الناشرين، أصغر مجموعة لغات جشعة للقنوات والمشترك
//!   فيهم صراحة، وقرار التفعيل الافتراضي حسب لغة/بلد
//!   المستخدم، باختبارات تعكس `locales_helper_unittest.cc`.
//!
//! بقية المكوّن لم تُترجم بعد ولا يُدّعى غير ذلك: واجهة
//! React في `browser/resources/`، جلب/تحليل الخلاصات
//! والناشرين والقنوات، prefs وP3A وfeatures، وربط Mojo.
//! مصادر/خلاصات News تأتي من سيرفرات ليست في السورس أصلًا
//! (SPEC-AR.md بند 6)؛ العميل فقط هو ميدان الترجمة، ومحرك
//! Chromium يبقى تحت كما هو بقرار عبد الله (بند 14). حدود
//! ربط الوحدة المترجمة موثقة في [`locales_helper`]، والتفصيل
//! في `docs/WAVE3-NEWS-AR.md`.

#![forbid(unsafe_code)]

pub mod locales_helper;

pub use locales_helper::{
    get_minimal_locales_set, get_publisher_locales, is_user_in_default_enabled_locale,
    is_user_in_default_enabled_locale_with, Publisher, UserEnabled,
};
