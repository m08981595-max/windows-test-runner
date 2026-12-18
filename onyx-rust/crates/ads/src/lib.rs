// Copyright (c) 2023 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! إعلانات Ads — ترجمة جزئية حرفية إلى Rust من brave-core
//! (MPL 2.0)، commit `94b90e57081f23ad4fed2e803cd5f06a5708a85b`
//! (1.104.1)، وفق SPEC-AR.md بنود 14 و15 و16 و17 و18:
//! المحرك Chromium يبقى تحت كما هو، وكل طبقة Brave تُترجم
//! مكوّنًا بمكوّن بلا تقريب ولا اختراع، والنجاح الاحتفاظ
//! بكل قدرات الأصل والسرعة مكسب إضافي بعدها، وما لا
//! يُترجم حرفيًا يُسجَّل عيب مطابقة صريحًا.
//!
//! المترجم حتى الآن من `components/brave_ads/core/`
//! (الموجة السادسة)، وحدات صغيرة نقية الحدود اختيرت لأن
//! لها اختبارًا أصليًا أو ثوابت قابلة للتحقق الآلي:
//! - `public/ads_util.h` + `internal/ads_util.cc` →
//!   [`ads_util`]: بيئة staging ودعم المنطقة، باختبارات
//!   تعكس `ads_util_unittest.cc` بنفس البيانات والترتيب.
//! - تعداد `EnvironmentType` من `mojom/brave_ads.mojom` +
//!   `internal/command_line_switches/command_line_switches_constants.h`
//!     + `internal/command_line_switches/environment/environment_command_line_switch_parser_util.{h,cc}`
//!       → [`environment`].
//! - `public/ads_constants.h` → [`ads_constants`]: الثوابت
//!   الثلاثة حرفيًا.
//! - `public/prefs/pref_names.h` → [`pref_names`]: الثوابت
//!   الـ30 كلها بترتيب الأصل وقيمها حرفيًا.
//! - خمسة features من `public/` مع تعريفاتها في
//!   `internal/` وثوابت إعلانات الإشعارات → [`features`]:
//!   افتراضياتها وبارامتراتها وشروط منصاتها.
//! - `public/common/locale/locale_util.h` →
//!   [`locale_util`]: الثابتان وحدّ الدالتين.
//!
//! بقية المكوّن لم تُترجم بعد ولا يُدّعى غير ذلك: محرك
//! Ads كله (`internal/` عدا الوحدات أعلاه: الحساب
//! والتأكيدات والكتالوج والتقديم والاستهداف وقاعدة
//! البيانات وغيرها)، و`browser/` و`mojom` عدا تعداد
//! البيئة، وواجهة Ads. سيرفرات Ads (الكتالوج والمُصدِرون
//! والتأكيدات والدفعات) ليست في السورس وتحتاج مقابلًا
//! عندنا (بند 6)؛ حدود Chromium (`PrefService` و
//! `FeatureList` وسطر الأوامر) وحدّا `components/l10n`
//! و`Locale` موثقة كعيوب مطابقة صريحة في رؤوس الوحدات،
//! والتفصيل وخريطة الملفات في `docs/WAVE6-ADS-AR.md`.

#![forbid(unsafe_code)]

pub mod ads_constants;
pub mod ads_util;
pub mod environment;
pub mod features;
pub mod locale_util;
pub mod pref_names;

pub use ads_util::{is_staging_environment, is_supported_region, AdsUtilBoundary};
pub use environment::{
    default_environment_type, parse_environment_command_line_switch, EnvironmentType,
    RewardsEnvironment,
};
pub use features::Platform;
pub use locale_util::{current_country_code, current_language_code, LocaleBoundary};
