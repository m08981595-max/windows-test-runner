// Copyright (c) 2023 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! ثوابت توقيع Widevine وبناء `browser/widevine/BUILD.gn`
//! و`browser/widevine/README.md` من brave-core (MPL 2.0)،
//! commit `94b90e57081f23ad4fed2e803cd5f06a5708a85b`
//! (1.104.1).
//!
//! README كما الأصل باختصار أمين: Widevine لفك تشفير
//! محتوى DRM من خدمات بث كـNetflix، مدمج في Chromium
//! كمكوّن؛ خدمات البث لا تعطي جودة عالية إلا لعملاء
//! موثوقين، وملفات `.sig` تثبت لـWidevine أن المتصفح لم
//! يُعبث به ويجب توليدها وشحنها؛ اتفاق ترخيص Brave يمنع
//! توزيع ثنائيات Widevine، ومن الالتفافات
//! `SequentialUpdateChecker` الذي يضمن أن طلب فحص تحديث
//! واحدًا لا يستعلم إلا عن Widevine حتى يرد خادم تحديث
//! مكونات Brave بإعادة توجيه إلى خادم Google.
//!
//! لا كود توقيع ولا خادم ولا ثنائي مخترع هنا: التوقيع
//! واتفاق الترخيص وخادم المكونات عيوب صريحة تحتاج
//! مقابلات عندنا (MEDIA-01 وMEDIA-02 وMEDIA-03).
//!
//! `assert(enable_widevine)` في `browser/widevine/BUILD.gn:13`
//! تأكيد GN وقت توليد البناء: فشله يمنع البناء ولا يُنهي
//! برنامجًا يعمل. ببند 20 يقابله فحص وقت ترجمة على ثابت
//! علم البناء الافتراضي [`ENABLE_WIDEVINE_DEFAULT`]، بلا
//! دالة إنتاجية ولا إيقاف تشغيلي.

/// هدف توقيع في `browser/widevine/BUILD.gn`
/// (`brave_widevine_sign_file`، Windows فقط حين لا
/// `skip_signing`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WidevineSignFile {
    /// اسم هدف GN.
    pub target: &'static str,
    /// `file`: الثنائي قبل التوقيع.
    pub file: &'static str,
    /// `signature_file`: ملف `.sig` الناتج.
    pub signature_file: &'static str,
    /// `flags` كما في BUILD.gn حرفيًا.
    pub flags: &'static str,
    /// `deps` الهدف.
    pub deps: &'static str,
}

/// هدفا التوقيع في `browser/widevine/BUILD.gn` بترتيبهما
/// وقيمهما حرفيًا (`$root_out_dir` كما في GN).
pub const WIDEVINE_SIGN_FILES: [WidevineSignFile; 2] = [
    WidevineSignFile {
        target: "brave_exe_sig",
        file: "$root_out_dir/presigned_binaries/brave.exe",
        signature_file: "$root_out_dir/brave.exe.sig",
        flags: "1",
        deps: "//brave:signed_brave_exe",
    },
    WidevineSignFile {
        target: "chrome_dll_sig",
        file: "$root_out_dir/presigned_binaries/chrome.dll",
        signature_file: "$root_out_dir/chrome.dll.sig",
        flags: "0",
        deps: "//brave:signed_chrome_dll",
    },
];

/// مقابل وسيط GN `enable_widevine` المستورَد في
/// `browser/widevine/BUILD.gn` من
/// `//third_party/widevine/cdm/widevine.gni` (Chromium،
/// خارج اللقطة فلا قيمة افتراضية أصلية موثقة هنا).
/// الافتراضي عندنا `true` لأن هذه الوحدة لا تُضمَّن إلا
/// وWidevine مفعّل كما يفرض `assert(enable_widevine)` في
/// `BUILD.gn:13`؛ مفتاح بناء Rust لتجاوز GN arg لم يُبنَ
/// بعد، ومن يحتاج قيمة غير الافتراضية يمرّرها صراحة
/// لقرارات المستهلكين.
pub const ENABLE_WIDEVINE_DEFAULT: bool = true;

/// مقابل `assert(enable_widevine)` في
/// `browser/widevine/BUILD.gn:13`: تأكيد GN وقت توليد
/// البناء، فهنا فحص وقت ترجمة على الثابت الافتراضي، لا
/// إيقاف تشغيلي (بند 20).
const _: () = assert!(
    ENABLE_WIDEVINE_DEFAULT,
    "assert(enable_widevine) failed in browser/widevine/BUILD.gn"
);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sign_files_are_literal() {
        assert_eq!(WIDEVINE_SIGN_FILES.len(), 2);
        assert_eq!(WIDEVINE_SIGN_FILES[0].target, "brave_exe_sig");
        assert_eq!(
            WIDEVINE_SIGN_FILES[0].file,
            "$root_out_dir/presigned_binaries/brave.exe"
        );
        assert_eq!(
            WIDEVINE_SIGN_FILES[0].signature_file,
            "$root_out_dir/brave.exe.sig"
        );
        assert_eq!(WIDEVINE_SIGN_FILES[0].flags, "1");
        assert_eq!(WIDEVINE_SIGN_FILES[1].target, "chrome_dll_sig");
        assert_eq!(
            WIDEVINE_SIGN_FILES[1].signature_file,
            "$root_out_dir/chrome.dll.sig"
        );
        assert_eq!(WIDEVINE_SIGN_FILES[1].flags, "0");
    }

    // assert(enable_widevine) في BUILD.gn:13 وقت توليد
    // البناء؛ الفحص وقت ترجمة أعلاه، وهنا تثبيت الافتراضي
    // لا إيقاف تشغيلي.
    #[test]
    fn enable_widevine_default_is_enabled() {
        const { assert!(ENABLE_WIDEVINE_DEFAULT) };
    }
}
