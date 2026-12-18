// Copyright (c) 2021 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! أعلام بناء Playlist — ترجمة حرفية إلى Rust من brave-core
//! (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملف: `components/playlist/core/common/buildflags/
//! buildflags.gni`.
//!
//! في الأصل قيم `declare_args` وقت توليد البناء، وتستوردها
//! ملفات `features.h` و`pref_names.h` و`utils.h` عبر
//! `static_assert(BUILDFLAG(ENABLE_PLAYLIST))`؛ هنا دوال نقية
//! على مدخلات البناء نفسها حتى تُختبر كل الفروع، وقيم
//! المدخلات الفعلية عند حد الربط بالبناء.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `is_brave_origin_branded` من
//!   `components/brave_origin/buildflags/buildflags.gni`
//!   (في اللقطة، افتراضيه `false` وتأكيداه على Android/iOS
//!   من مكوّنه لا من هنا) و`toolkit_views` من
//!   `//build/config/ui.gni` (Chromium، ليست في اللقطة):
//!   مدخلان فقط، لا تُقرأ قيمتهما هنا.
//! - `declare_args` في الأصل يجعل القيمتين قابلتين
//!   للتجاوز من إعدادات البناء فوق الاشتقاق الافتراضي؛
//!   [`enable_playlist`] و[`enable_playlist_webui`] هما
//!   الاشتقاقان الافتراضيان فقط، والتجاوز ممثل في
//!   [`enable_playlist_arg`] و[`enable_playlist_webui_arg`]
//!   وقيمته الفعلية عند حد الربط بالبناء.
//! - تأكيدات الأصل `assert(enable_playlist)` في
//!   `core/common/BUILD.gn:8` (ونظيراه في `core/browser`
//!   و`content/browser`) و`assert(enable_playlist ||
//!   !is_android)` و`assert(enable_playlist || !is_ios)` في
//!   `buildflags.gni:17,19` تأكيدات GN وقت توليد البناء:
//!   فشلها يمنع البناء ولا يُنهي برنامجًا يعمل. ببند 20
//!   يقابلها فحص وقت ترجمة `const _: () = assert!(...)`
//!   على القيمة الافتراضية `enable_playlist(false)`
//!   (`is_brave_origin_branded` افتراضيه `false`) وعلى
//!   `cfg!(target_os)`، بلا دالة إنتاجية ولا إيقاف تشغيلي.
//! - توليد `buildflags.h` بماكروي `ENABLE_PLAYLIST` و
//!   `ENABLE_PLAYLIST_WEBUI` (`buildflags/BUILD.gn` عبر
//!   `buildflag_header` من Chromium) عند حد الربط بالبناء.

/// يقابل الاشتقاق الافتراضي داخل `declare_args`:
/// `enable_playlist = !is_brave_origin_branded`.
pub const fn enable_playlist(is_brave_origin_branded: bool) -> bool {
    !is_brave_origin_branded
}

/// يقابل `declare_args` نفسه: تجاوز إعدادات البناء إن وُجد
/// يسبق الاشتقاق الافتراضي، كما في GN.
pub const fn enable_playlist_arg(
    override_value: Option<bool>,
    is_brave_origin_branded: bool,
) -> bool {
    match override_value {
        Some(value) => value,
        None => enable_playlist(is_brave_origin_branded),
    }
}

/// يقابل الاشتقاق الافتراضي داخل `declare_args` الثاني:
/// `enable_playlist_webui = enable_playlist &&
/// toolkit_views`.
pub const fn enable_playlist_webui(enable_playlist: bool, toolkit_views: bool) -> bool {
    enable_playlist && toolkit_views
}

/// يقابل `declare_args` الثاني نفسه: تجاوز إعدادات البناء
/// إن وُجد يسبق الاشتقاق الافتراضي، ولو خالف اشتقاقه (لا
/// تأكيد في الأصل يربطهما).
pub const fn enable_playlist_webui_arg(
    override_value: Option<bool>,
    enable_playlist: bool,
    toolkit_views: bool,
) -> bool {
    match override_value {
        Some(value) => value,
        None => enable_playlist_webui(enable_playlist, toolkit_views),
    }
}

/// مقابل `assert(enable_playlist)` في
/// `core/common/BUILD.gn:8` (ونظيريه في `core/browser` و
/// `content/browser`): تأكيد GN وقت توليد البناء، فهنا فحص
/// وقت ترجمة على القيمة الافتراضية `enable_playlist(false)`
/// (`is_brave_origin_branded` افتراضيه `false`)، لا إيقاف
/// تشغيلي (بند 20).
const _: () = assert!(enable_playlist(false));

/// مقابل `assert(enable_playlist || !is_android, ...)` في
/// `buildflags.gni:17` وقت توليد البناء؛ فحص وقت ترجمة
/// على الافتراضي و`cfg!(target_os)`، والرسالة حرفية.
const _: () = assert!(
    enable_playlist(false) || !cfg!(target_os = "android"),
    "enable_playlist=false is not supported on Android"
);

/// مقابل `assert(enable_playlist || !is_ios, ...)` في
/// `buildflags.gni:19` وقت توليد البناء؛ فحص وقت ترجمة
/// على الافتراضي و`cfg!(target_os)`، والرسالة حرفية.
const _: () = assert!(
    enable_playlist(false) || !cfg!(target_os = "ios"),
    "enable_playlist=false is not supported on iOS"
);

#[cfg(test)]
mod tests {
    use super::*;

    /// لا اختبار أصلي؛ اختبارنا على فروع الأصل كما هي.
    #[test]
    fn buildflag_values() {
        assert!(enable_playlist(false));
        assert!(!enable_playlist(true));

        assert!(enable_playlist_webui(true, true));
        assert!(!enable_playlist_webui(true, false));
        assert!(!enable_playlist_webui(false, true));
        assert!(!enable_playlist_webui(false, false));

        // تأكيدات GN وقت توليد البناء (BUILD.gn:8 و
        // buildflags.gni:17,19) فحوص وقت ترجمة على
        // الافتراضي أعلاه؛ هنا تثبيت قيمتها لا إيقاف تشغيلي.
        const { assert!(enable_playlist(false)) };
        const { assert!(enable_playlist(false) || !cfg!(target_os = "android")) };
        const { assert!(enable_playlist(false) || !cfg!(target_os = "ios")) };
    }

    /// `declare_args`: التجاوز يسبق الاشتقاق الافتراضي في
    /// القيمتين، وغيابه يرجع للاشتقاق.
    #[test]
    fn declare_args_overrides() {
        assert!(enable_playlist_arg(None, false));
        assert!(!enable_playlist_arg(None, true));
        assert!(enable_playlist_arg(Some(true), true));
        assert!(!enable_playlist_arg(Some(false), false));

        assert!(enable_playlist_webui_arg(None, true, true));
        assert!(!enable_playlist_webui_arg(None, true, false));
        assert!(enable_playlist_webui_arg(Some(true), false, false));
        assert!(!enable_playlist_webui_arg(Some(false), true, true));
    }
}
