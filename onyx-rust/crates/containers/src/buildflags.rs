// Copyright (c) 2025 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! Buildflags مكوّن containers — ترجمة حرفية إلى Rust من brave-core
//! (MPL 2.0)، commit `94b90e57081f23ad4fed2e803cd5f06a5708a85b`
//! (1.104.1)، الملفات:
//! - `components/containers/buildflags/buildflags.gni`
//! - `components/containers/buildflags/BUILD.gn`
//!
//! الأصل: `enable_containers = is_linux || is_mac || is_win` (قيمة
//! `declare_args` الافتراضية)، ويولّد `BUILD.gn` الهيدر
//! `buildflags.h` بالعلم `ENABLE_CONTAINERS=$enable_containers`.
//! مداخل البناء الثلاثة حدود Chromium/GN لا تُقرأ هنا. لا اختبار
//! أصلي لهذه الوحدة.

/// اشتقاق `enable_containers` الافتراضي في `buildflags.gni`
/// حرفيًا: `is_linux || is_mac || is_win`. يقابله علم
/// `ENABLE_CONTAINERS` المولّد في `buildflags.h`.
pub const fn enable_containers(is_linux: bool, is_mac: bool, is_win: bool) -> bool {
    is_linux || is_mac || is_win
}

#[cfg(test)]
mod tests {
    use super::*;

    /// لا اختبار أصلي؛ جدول الحقيقة الكامل للاشتقاق كما هو.
    #[test]
    fn enable_containers_truth_table() {
        assert!(!enable_containers(false, false, false));
        assert!(enable_containers(true, false, false));
        assert!(enable_containers(false, true, false));
        assert!(enable_containers(false, false, true));
        assert!(enable_containers(true, true, true));
    }
}
