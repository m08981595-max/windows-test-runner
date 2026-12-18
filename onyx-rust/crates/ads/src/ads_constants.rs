// Copyright (c) 2022 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! ثوابت Ads العامة — ترجمة حرفية إلى Rust من brave-core
//! (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملف:
//! - `components/brave_ads/core/public/ads_constants.h`
//!   (الثوابت الثلاثة كلها بترتيب الأصل وقيمها حرفيًا؛
//!   تحقق آلي بايتًا ببايت موثق في `docs/WAVE6-ADS-AR.md`)
//!
//! لا اختبار أصلي لهذه الوحدة في اللقطة؛ اختبار أسفل
//! الملف من عندنا على القيم كما هي. `static_assert(
//! BUILDFLAG(ENABLE_BRAVE_ADS))` في الأصل شرط بناء لا
//! سلوك وقت تشغيل، فلا مقابل له هنا.

/// `kTraceEventCategory`
pub const TRACE_EVENT_CATEGORY: &str = "brave.ads";

/// `kDatabaseFilename`
pub const DATABASE_FILENAME: &str = "database.sqlite";

// TODO(https://github.com/brave/brave-browser/issues/39795): Transition away
// from using JSON state to a more efficient data approach.
/// `kClientJsonFilename` (تعليق TODO أعلاه منقول من الأصل
/// كما هو).
pub const CLIENT_JSON_FILENAME: &str = "client.json";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_match_original() {
        assert_eq!(TRACE_EVENT_CATEGORY, "brave.ads");
        assert_eq!(DATABASE_FILENAME, "database.sqlite");
        assert_eq!(CLIENT_JSON_FILENAME, "client.json");
    }
}
