// Copyright (c) 2026 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! معرّفات محركات البحث المسبقة بقدر ما يستعمله هذا
//! المكوّن — ترجمة حرفية إلى Rust من brave-core
//! (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1):
//! `components/search_engines/brave_prepopulated_engines.h`
//! (`enum BravePrepopulatedEngineID`) و`SearchEngineType`
//! (Chromium) بقدر قيمه المستعملة هنا. الترجمة الكاملة
//! للمحركات في `crates/search`؛ هذه النسخة الجزئية
//! لازمة لأن الحزمة صفر تبعيات، وتوحيدهما عمل لاحق
//! (عيب MISC-05). وجود `DUCKDUCKGO_LITE` على Android
//! وحده يزيح ما بعده بمقدار واحد كما الأصل، فيأخذ كل
//! معرّف `is_android` صراحة. وفق SPEC-AR.md بنود
//! 13–20؛ لا إيقاف فوري في هذا الملف.

/// يقابل `SearchEngineType` (Chromium) بقدر القيم
/// المستعملة في `brave_search_metrics.cc`، رمزية بأسماء
/// الأصل؛ أي نوع آخر يقع في فرع `OtherDefault` كما
/// خريطة الأصل.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SearchEngineType {
    /// `SEARCH_ENGINE_BRAVE`.
    Brave,
    /// `SEARCH_ENGINE_GOOGLE`.
    Google,
    /// `SEARCH_ENGINE_DUCKDUCKGO`.
    Duckduckgo,
    /// `SEARCH_ENGINE_YAHOO`.
    Yahoo,
    /// أي نوع آخر (منه `SEARCH_ENGINE_BING` في اختبار
    /// الأصل) — لا مفتاح له في `kDailyQueriesHistogramMap`.
    Other,
}

/// `PREPOPULATED_ENGINE_ID_GOOGLE`.
pub const PREPOPULATED_ENGINE_ID_GOOGLE: i64 = 1;
/// `PREPOPULATED_ENGINE_ID_BING`.
pub const PREPOPULATED_ENGINE_ID_BING: i64 = 3;
/// `PREPOPULATED_ENGINE_ID_ECOSIA`.
pub const PREPOPULATED_ENGINE_ID_ECOSIA: i64 = 101;
/// `PREPOPULATED_ENGINE_ID_DUCKDUCKGO` (قبل موضع Lite
/// الشرطي فلا يزيحه Android).
pub const PREPOPULATED_ENGINE_ID_DUCKDUCKGO: i64 = 501;

/// `PREPOPULATED_ENGINE_ID_QWANT`.
pub const fn prepopulated_engine_id_qwant(is_android: bool) -> i64 {
    if is_android {
        507
    } else {
        506
    }
}

/// `PREPOPULATED_ENGINE_ID_STARTPAGE`.
pub const fn prepopulated_engine_id_startpage(is_android: bool) -> i64 {
    if is_android {
        511
    } else {
        510
    }
}

/// `PREPOPULATED_ENGINE_ID_DUCKDUCKGO_DE`.
pub const fn prepopulated_engine_id_duckduckgo_de(is_android: bool) -> i64 {
    if is_android {
        516
    } else {
        515
    }
}

/// `PREPOPULATED_ENGINE_ID_DUCKDUCKGO_AU_NZ_IE`.
pub const fn prepopulated_engine_id_duckduckgo_au_nz_ie(is_android: bool) -> i64 {
    if is_android {
        517
    } else {
        516
    }
}

/// `PREPOPULATED_ENGINE_ID_BRAVE`.
pub const fn prepopulated_engine_id_brave(is_android: bool) -> i64 {
    if is_android {
        551
    } else {
        550
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn engine_ids_match_original_enum() {
        // من عندنا: قيم التعداد كما يحسبها الأصل بتتابعه
        // وإزاحة Lite على Android.
        assert_eq!(PREPOPULATED_ENGINE_ID_GOOGLE, 1);
        assert_eq!(PREPOPULATED_ENGINE_ID_BING, 3);
        assert_eq!(PREPOPULATED_ENGINE_ID_ECOSIA, 101);
        assert_eq!(PREPOPULATED_ENGINE_ID_DUCKDUCKGO, 501);
        assert_eq!(prepopulated_engine_id_qwant(false), 506);
        assert_eq!(prepopulated_engine_id_qwant(true), 507);
        assert_eq!(prepopulated_engine_id_startpage(false), 510);
        assert_eq!(prepopulated_engine_id_duckduckgo_de(false), 515);
        assert_eq!(prepopulated_engine_id_duckduckgo_au_nz_ie(false), 516);
        assert_eq!(prepopulated_engine_id_brave(false), 550);
        assert_eq!(prepopulated_engine_id_brave(true), 551);
    }
}
