//! Buildflag الخاص بـTalk — ترجمة حرفية إلى Rust من brave-core
//! (MPL 2.0)، commit `94b90e57081f23ad4fed2e803cd5f06a5708a85b`
//! (1.104.1)، الملفات:
//! - `components/brave_talk/buildflags/buildflags.gni`:
//!   `enable_brave_talk = !is_brave_origin_branded` داخل
//!   `declare_args()` (قيمة افتراضية قابلة للتجاوز من GN args).
//! - `components/brave_talk/buildflags/BUILD.gn`:
//!   `buildflag_header` يولّد `ENABLE_BRAVE_TALK=$enable_brave_talk`.
//! - `components/brave_talk/BUILD.gn`: `assert(enable_brave_talk)`
//!   قبل تعريف target الـ`brave_talk`.
//! - `components/brave_origin/buildflags/buildflags.gni`:
//!   `is_brave_origin_branded = false` افتراضيًا (مصدر المدخل).
//!
//! لا اختبار أصلي لهذه الوحدة في اللقطة؛ اختبارات أسفل الملف
//! من عندنا على الاشتقاق الحرفي.
//!
//! فرق بنيوي موثق: في الأصل `enable_brave_talk` وسيط GN يمكن
//! تجاوز افتراضيه من سطر البناء، و`ENABLE_BRAVE_TALK` ثابت
//! ترجمة يبوّب تضمين الكود بـ`#if`. هنا الاشتقاق دالة نقية
//! [`enable_brave_talk_default`] والثابت [`ENABLE_BRAVE_TALK`]
//! على الافتراضي (براندنج غير Origin)؛ مفتاح بناء Rust مكافئ
//! لتجاوز GN وبوابات `#if` في المستهلكين لم يُبنَ بعد (عيب
//! TALK-05). القرارات في [`crate::talk_decisions`] تأخذ قيمة
//! البوابة مدخلًا صريحًا حتى لا تضيع فروع «غير مدمج».

/// اشتقاق الأصل حرفيًا: `enable_brave_talk = !is_brave_origin_branded`
/// (`components/brave_talk/buildflags/buildflags.gni`).
pub const fn enable_brave_talk_default(is_brave_origin_branded: bool) -> bool {
    !is_brave_origin_branded
}

/// `is_brave_origin_branded` افتراضيًا `false`
/// (`components/brave_origin/buildflags/buildflags.gni`)، فيكون
/// `ENABLE_BRAVE_TALK` المولّد `true` في البناء الافتراضي.
pub const IS_BRAVE_ORIGIN_BRANDED_DEFAULT: bool = false;

/// `ENABLE_BRAVE_TALK` كما يولّده `buildflag_header` من القيمة
/// الافتراضية أعلاه. تجاوز GN arg غير ممثّل بمفتاح بناء بعد
/// (TALK-05)؛ من يحتاج قيمة غير الافتراضية يمرّرها للقرارات.
pub const ENABLE_BRAVE_TALK: bool = enable_brave_talk_default(IS_BRAVE_ORIGIN_BRANDED_DEFAULT);

/// مقابل `assert(enable_brave_talk)` في
/// `components/brave_talk/BUILD.gn` و`static_assert` في
/// `pref_names.h`: تضمين وحدة Talk حين Talk غير مفعّل خطأ بناء
/// في الأصل، لا حالة تشغيل. هنا فحص ثابت وقت الترجمة على
/// الثابت الافتراضي؛ الرسالة حرفية من `pref_names.h`.
const _: () = assert!(
    ENABLE_BRAVE_TALK,
    "brave_talk/pref_names.h should not be included when ENABLE_BRAVE_TALK is false"
);

#[cfg(test)]
mod tests {
    use super::*;

    /// لا اختبار أصلي؛ اشتقاق `!is_brave_origin_branded` بفرعيه.
    #[test]
    fn enable_brave_talk_default_negates_origin_branding() {
        assert!(enable_brave_talk_default(false));
        assert!(!enable_brave_talk_default(true));
    }

    #[test]
    fn default_buildflag_is_enabled() {
        const { assert!(!IS_BRAVE_ORIGIN_BRANDED_DEFAULT) };
        const { assert!(ENABLE_BRAVE_TALK) };
    }
}

// Copyright (c) 2025 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.
