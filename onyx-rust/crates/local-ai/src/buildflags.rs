// Copyright (c) 2026 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! Buildflags مكوّن local_ai — ترجمة حرفية إلى Rust من brave-core
//! (MPL 2.0)، commit `94b90e57081f23ad4fed2e803cd5f06a5708a85b`
//! (1.104.1)، الملفات:
//! - `components/local_ai/buildflags/buildflags.gni`
//! - `components/local_ai/buildflags/BUILD.gn`
//!
//! الأصل: `enable_local_ai = !is_android && !is_brave_origin_branded`
//! (قيمة `declare_args` الافتراضية)، ويولّد `BUILD.gn` الهيدر
//! `buildflags.h` بالعلم `ENABLE_LOCAL_AI=$enable_local_ai`.
//! `is_android` و`is_brave_origin_branded` (الأخير من
//! `components/brave_origin/buildflags/buildflags.gni`) مدخلا بناء
//! Chromium/GN؛ لا يُقرآن هنا. وملفات `core/BUILD.gn` و
//! `content/BUILD.gn` و`resources/BUILD.gn` فيها
//! `assert(enable_local_ai)` — فرضه في بناء Rust عيب LOCALAI-08
//! في `docs/WAVE11-LOCAL-AI-AR.md`، فالمترجم هنا هو الاشتقاق فقط.
//! لا اختبار أصلي لهذه الوحدة؛ اختبارات أسفل الملف من عندنا.

/// اشتقاق `enable_local_ai` الافتراضي في `buildflags.gni` حرفيًا:
/// `!is_android && !is_brave_origin_branded`. يقابله علم
/// `ENABLE_LOCAL_AI` المولّد في `buildflags.h`.
pub const fn enable_local_ai(is_android: bool, is_brave_origin_branded: bool) -> bool {
    !is_android && !is_brave_origin_branded
}

#[cfg(test)]
mod tests {
    use super::*;

    /// لا اختبار أصلي؛ جدول الحقيقة الكامل للاشتقاق كما هو.
    #[test]
    fn enable_local_ai_truth_table() {
        assert!(enable_local_ai(false, false));
        assert!(!enable_local_ai(true, false));
        assert!(!enable_local_ai(false, true));
        assert!(!enable_local_ai(true, true));
    }
}
