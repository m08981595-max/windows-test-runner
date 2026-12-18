// Copyright (c) 2025 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! Buildflags مكوّن psst — ترجمة حرفية إلى Rust من brave-core
//! (MPL 2.0)، commit `94b90e57081f23ad4fed2e803cd5f06a5708a85b`
//! (1.104.1)، الملفات:
//! - `components/psst/buildflags/buildflags.gni`
//! - `components/psst/buildflags/BUILD.gn`
//!
//! الأصل: `enable_psst = !is_android && !is_ios &&
//! !is_brave_origin_branded` (قيمة `declare_args` الافتراضية)،
//! ويولّد `BUILD.gn` الهيدر `buildflags.h` بالعلمين
//! `ENABLE_PSST=$enable_psst` و`PSST_REPORT_ENDPOINT=
//! "$psst_report_api_endpoint"`. مداخل البناء الثلاثة حدود
//! Chromium/GN لا تُقرأ هنا.
//!
//! قيمة `psst_report_api_endpoint` الافتراضية في الأصل وجهة
//! سيرفر إبلاغ Brave؛ لا تُنسخ هنا صامتًا: التوأم يحتاج سيرفر
//! إبلاغ مقابلًا عندنا (SPEC بند 6)، فالوجهة مدخل بناء يصل إلى
//! `psst_report_uploader` من الخارج، وغياب المقابل عيب PSST-07
//! في `docs/WAVE12-PSST-AR.md`. لا اختبار أصلي لهذه الوحدة.

/// اشتقاق `enable_psst` الافتراضي في `buildflags.gni` حرفيًا:
/// `!is_android && !is_ios && !is_brave_origin_branded`.
/// يقابله علم `ENABLE_PSST` المولّد في `buildflags.h`.
pub const fn enable_psst(is_android: bool, is_ios: bool, is_brave_origin_branded: bool) -> bool {
    !is_android && !is_ios && !is_brave_origin_branded
}

#[cfg(test)]
mod tests {
    use super::*;

    /// لا اختبار أصلي؛ جدول الحقيقة الكامل للاشتقاق كما هو.
    #[test]
    fn enable_psst_truth_table() {
        assert!(enable_psst(false, false, false));
        assert!(!enable_psst(true, false, false));
        assert!(!enable_psst(false, true, false));
        assert!(!enable_psst(false, false, true));
        assert!(!enable_psst(true, true, true));
    }
}
