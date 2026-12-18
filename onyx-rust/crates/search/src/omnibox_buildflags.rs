// Copyright (c) 2024 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! Buildflags الـomnibox — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملف: `components/omnibox/buildflags/buildflags.gni`.
//!
//! الأصل `declare_args` واحد:
//! `enable_strict_query_check_for_search_suggestions =
//! is_win || is_mac || is_linux`. شرط المنصة وقت الترجمة
//! ممثل بمدخل [`Platform`] حتى تُختبر الفروع على أي مضيف؛
//! على بناء فعلي يمرر حد الربط منصة البناء الحقيقية،
//! وفرض القيمة في نظام البناء عند حد الربط. فحص الاستعلام
//! الصارم نفسه (`query_check_utils`) لم يُترجم بعد في هذه
//! الموجة ويُسجَّل عيب مطابقة في وثيقة الموجة.
//!
//! لا اختبار أصلي لهذه الوحدة؛ اختبار أسفل الملف من عندنا
//! على شرط المنصة كما هو.

/// المنصة بقدر ما يميزها شرط هذه الوحدة: Windows وmacOS
/// وLinux وغيرها. بقية المنصات لا يميزها أي شرط هنا،
/// فجمعها في `Other` مطابق سلوكيًا لا تقريب.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Platform {
    /// `is_win` في GN.
    Win,
    /// `is_mac` في GN.
    Mac,
    /// `is_linux` في GN.
    Linux,
    /// غير الثلاثة.
    Other,
}

/// يقابل `enable_strict_query_check_for_search_suggestions`
/// في `buildflags.gni`: `is_win || is_mac || is_linux`.
pub const fn enable_strict_query_check_for_search_suggestions(platform: Platform) -> bool {
    matches!(platform, Platform::Win | Platform::Mac | Platform::Linux)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// لا اختبار أصلي؛ اختبارنا على شرط `is_win || is_mac
    /// || is_linux` كما هو.
    #[test]
    fn strict_query_check_platforms() {
        assert!(enable_strict_query_check_for_search_suggestions(
            Platform::Win
        ));
        assert!(enable_strict_query_check_for_search_suggestions(
            Platform::Mac
        ));
        assert!(enable_strict_query_check_for_search_suggestions(
            Platform::Linux
        ));
        assert!(!enable_strict_query_check_for_search_suggestions(
            Platform::Other
        ));
    }
}
