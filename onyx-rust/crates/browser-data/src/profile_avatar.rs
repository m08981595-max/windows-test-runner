// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! أفاتار الملف الشخصي — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1):
//! - `browser/profiles/brave_profile_avatar_downloader.
//!   {h,cc}` (حقوق 2020): البدء يرد فورًا بصورة فارغة
//!   ومفتاح فارغ ومسار فارغ، ورد الأعلى صامت.
//! - `browser/profiles/profile_avatar_icon_util.cc`
//!   (حقوق 2026): أيقونة الضيف هي `kUserMenuGuestIcon`
//!   رمزيًا؛ رسمها عند حد الربط.
//!
//! قلب الأفاتار عند Chromium كما هو؛ هنا تخصيص Brave
//! فقط. لا اختبارات أصلية في اللقطة؛ اختبارات أسفل
//! الملف من عندنا.

/// نتيجة `BraveProfileAvatarDownloader::Start()` عند حد
/// الربط: `callback_.Run(gfx::Image(), "", FilePath())`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AvatarDownloadResult {
    /// هل الصورة فارغة (`gfx::Image()` الافتراضية)؟
    pub image_is_empty: bool,
    /// يقابل المفتاح `""`.
    pub key: String,
    /// يقابل المسار الفارغ `base::FilePath()`.
    pub image_path_is_empty: bool,
}

/// يقابل `BraveProfileAvatarDownloader`: المنشئ يمرر
/// `icon_index` و`DummyCallback` للأعلى ويحتفظ برد
/// المستدعي (`callback_`)، و`Start()` يستهلكه مرة
/// واحدة (`std::move(callback_).Run(...)`) بالفارغ كله.
#[derive(Debug, PartialEq, Eq)]
pub struct BraveProfileAvatarDownloader {
    /// يقابل `icon_index` الممرر للأعلى.
    pub icon_index: usize,
    callback_pending: bool,
}

impl BraveProfileAvatarDownloader {
    /// يقابل المنشئ `(icon_index, callback)`.
    pub fn new(icon_index: usize) -> Self {
        Self {
            icon_index,
            callback_pending: true,
        }
    }

    /// يقابل `Start()`: لا تنزيل فعلي؛ الرد الفوري
    /// بالفارغ كله مرة واحدة. استدعاء ثانٍ في الأصل
    /// يشغّل `OnceCallback` فارغًا فيوقف بـCHECK عند
    /// Chromium؛ هنا إيقاف فوري مثله (بند 19) وسببه
    /// استهلاك الرد في الاستدعاء الأول.
    pub fn start(&mut self) -> AvatarDownloadResult {
        assert!(
            self.callback_pending,
            "Start() called after callback_ was already consumed"
        );
        self.callback_pending = false;
        AvatarDownloadResult {
            image_is_empty: true,
            key: String::new(),
            image_path_is_empty: true,
        }
    }
}

/// يقابل `DummyCallback(image, key, image_path)` الصامت
/// الذي يمرر للأعلى بدل رد المستدعي حتى لا ينزّل
/// الأعلى شيئًا.
pub fn dummy_callback(_image_is_empty: bool, _key: &str, _image_path_is_empty: bool) {}

/// يقابل `profiles::GetBraveGuestAvatarIcon()` رمزيًا:
/// يعيد `kUserMenuGuestIcon`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuestAvatarIcon {
    /// يقابل `kUserMenuGuestIcon`.
    UserMenuGuestIcon,
}

/// يقابل `profiles::GetBraveGuestAvatarIcon()`.
pub fn get_brave_guest_avatar_icon() -> GuestAvatarIcon {
    GuestAvatarIcon::UserMenuGuestIcon
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn start_replies_immediately_with_empty_everything() {
        let mut downloader = BraveProfileAvatarDownloader::new(3);
        assert_eq!(downloader.icon_index, 3);
        assert_eq!(
            downloader.start(),
            AvatarDownloadResult {
                image_is_empty: true,
                key: String::new(),
                image_path_is_empty: true,
            }
        );
        dummy_callback(true, "", true);
    }

    #[test]
    #[should_panic(expected = "already consumed")]
    fn second_start_is_check_failure_like_original() {
        let mut downloader = BraveProfileAvatarDownloader::new(0);
        let _ = downloader.start();
        let _ = downloader.start();
    }

    #[test]
    fn guest_avatar_icon_is_user_menu_guest_icon() {
        assert_eq!(
            get_brave_guest_avatar_icon(),
            GuestAvatarIcon::UserMenuGuestIcon
        );
    }
}
