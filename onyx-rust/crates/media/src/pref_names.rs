// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! ثابتا pref اللذان تستعملهما وحدات Widevine المترجمة،
//! من `components/constants/pref_names.h` (سطرا 40–41) في
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1).
//! الملف الأصلي خارج مواضع هذا المسار الستة لكنه تبعية
//! مباشرة لها؛ تُترجم هنا الثوابت المستعملة فقط وبقية
//! الملف لمساراتها. الخطأ الإملائي في اسم `kAskEnableWidvine`
//! كما الأصل حرفيًا.

/// يقابل `kWidevineEnabled` = `"brave.widevine_opted_in"`:
/// موافقة المستخدم على Widevine، في local state (انظر
/// [`crate::widevine_utils`]).
pub const K_WIDEVINE_ENABLED: &str = "brave.widevine_opted_in";

/// يقابل `kAskEnableWidvine` = `"brave.ask_widevine_install"`
/// (الاسم بخطئه الإملائي كما الأصل): هل يُسأل المستخدم عن
/// تثبيت Widevine، في prefs الملف الشخصي.
pub const K_ASK_ENABLE_WIDVINE: &str = "brave.ask_widevine_install";

/// القيمة الافتراضية المسجلة لـ`kAskEnableWidvine`:
/// `registry->RegisterBooleanPref(kAskEnableWidvine, true)`
/// في `browser/brave_profile_prefs.cc` (خارج المواضع الستة؛
/// مراجعة 7، R7-MEDIA-11: غابت عن ترجمة الموجة العاشرة
/// ويفترضها `SanityCheck` في اختبار Android الأصلي).
/// تسجيلها الفعلي عند حد الربط (MEDIA-05).
pub const K_ASK_ENABLE_WIDVINE_DEFAULT: bool = true;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pref_names_are_literal() {
        assert_eq!(K_WIDEVINE_ENABLED, "brave.widevine_opted_in");
        assert_eq!(K_ASK_ENABLE_WIDVINE, "brave.ask_widevine_install");
        assert_eq!([K_ASK_ENABLE_WIDVINE_DEFAULT], [true]);
    }
}
