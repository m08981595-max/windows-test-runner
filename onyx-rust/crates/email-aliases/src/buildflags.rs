// Copyright (c) 2026 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! Buildflags مكوّن email_aliases — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)، الملفات:
//! - `components/email_aliases/buildflags/buildflags.gni`
//! - `components/email_aliases/buildflags/BUILD.gn`
//!
//! الأصل: `enable_email_aliases = !is_ios && !is_brave_origin_branded`
//! ويولّد `BUILD.gn` الهيدر `buildflags.h` بالعلم
//! `ENABLE_EMAIL_ALIASES=$enable_email_aliases`. `is_ios` و
//! `is_brave_origin_branded` (الأخير من
//! `components/brave_origin/buildflags/buildflags.gni`، افتراضيته
//! false) مدخلا بناء Chromium/GN؛ لا يُقرآن هنا. فرض العلم في بناء
//! Rust عيب EALIAS-08 في `docs/WAVE12-EMAIL-ALIASES-AR.md`، فالمترجم
//! هنا هو الاشتقاق فقط. لا اختبار أصلي لهذه الوحدة؛ اختبار أسفل
//! الملف من عندنا.

/// اشتقاق `enable_email_aliases` في `buildflags.gni` حرفيًا:
/// `!is_ios && !is_brave_origin_branded`. يقابله علم
/// `ENABLE_EMAIL_ALIASES` المولّد في `buildflags.h`.
pub const fn enable_email_aliases(is_ios: bool, is_brave_origin_branded: bool) -> bool {
    !is_ios && !is_brave_origin_branded
}

#[cfg(test)]
mod tests {
    use super::*;

    /// لا اختبار أصلي؛ جدول الحقيقة الكامل للاشتقاق كما هو.
    #[test]
    fn enable_email_aliases_truth_table() {
        assert!(enable_email_aliases(false, false));
        assert!(!enable_email_aliases(true, false));
        assert!(!enable_email_aliases(false, true));
        assert!(!enable_email_aliases(true, true));
    }
}
