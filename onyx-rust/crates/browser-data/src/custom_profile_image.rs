// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! صورة الملف الشخصي المخصصة — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1):
//! - `browser/profiles/custom_profile_image/
//!   profile_image.h` (حقوق 2026): الثوابت و`Result`
//!   بترتيبه وتعليقات الدوال.
//! - `browser/profiles/custom_profile_image/
//!   profile_image.cc` (حقوق 2026): قرارات `Replace` و
//!   `Remove` و`Select` وفحص ترويسة PNG في
//!   `internal::IsUsablePicture` وخطافا الأعلى.
//! - `browser/profiles/custom_profile_image_disabled.cc`
//!   (حقوق 2026): تعريفا المنصات بلا الميزة.
//!
//! التخزين وفك PNG و`SkBitmap` عند Chromium وحد الربط
//! كما هي؛ هنا قرارات Brave وفحص الترويسة فقط، وفك
//! الترميز فعل ربط يمرر نتيجته. اسم ملف صورة GAIA
//! (`profiles::kGAIAPictureFileName`) عند Chromium فلا
//! تُخترع قيمته. اختبارات الأصل على تخزين كامل فلا
//! تنعكس حرفيًا؛ قراراتها مختبرة هنا.

/// The largest width and height of a stored image, in
/// pixels.
///
/// يقابل `custom_profile_image::kMaxImageSide`.
pub const K_MAX_IMAGE_SIDE: i32 = 512;

/// The largest stored file that is decoded.
///
/// يقابل `custom_profile_image::kMaxFileBytes`.
pub const K_MAX_FILE_BYTES: usize = 2 * 1024 * 1024;

/// يقابل `custom_profile_image::Result` بترتيب الأصل.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum Result {
    /// يقابل `Result::kSuccess`.
    Success = 0,
    /// يقابل `Result::kInvalidImage`.
    InvalidImage = 1,
    /// يقابل `Result::kFileError`.
    FileError = 2,
    /// يقابل `Result::kUnavailable`.
    Unavailable = 3,
}

/// بادئة رابط الصورة المحفوظة في الأصل:
/// `"brave-custom-profile-image:" +
/// base::Uuid::GenerateRandomV4().AsLowercaseString()`.
pub const SAVED_IMAGE_URL_PREFIX: &str = "brave-custom-profile-image:";

/// يقابل تركيب رابط الحفظ في `Replace` بتوكن عشوائي
/// صغير الأحرف يولّده حد الربط (UUID v4).
pub fn saved_image_url(uuid_lowercase: &str) -> String {
    format!("{SAVED_IMAGE_URL_PREFIX}{uuid_lowercase}")
}

/// يقابل `custom_profile_image::IsEnabled()`:
/// `base::FeatureList::IsEnabled(kBraveCustomProfileImage)`
/// وقراءته عند حد الربط.
pub fn is_enabled(feature_enabled: bool) -> bool {
    feature_enabled
}

/// يقابل `GetEntry(profile)` بقراره وقصر دائرته:
/// خارج السجل (`IsOffTheRecord`) لا مدخل، وغياب مدير
/// الملفات لا مدخل، وإلا بحث السمات بمسار الملف.
/// يُستدعى في الأصل قبل فحص `IsEnabled()` في
/// Replace/Remove/Select.
pub fn get_entry_decision(
    is_off_the_record: bool,
    profile_manager_present: bool,
    entry_found_for_path: impl FnOnce() -> bool,
) -> bool {
    if is_off_the_record {
        return false;
    }
    if !profile_manager_present {
        return false;
    }
    entry_found_for_path()
}

/// فعل واحد من أفعال `SetSelected` بترتيب الأصل؛
/// أسماء الـprefs عند Chromium فالأفعال رمزية.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SetSelectedAction {
    /// `prefs->SetBoolean(kProfileUsingDefaultAvatar, false)`.
    SetPrefUsingDefaultAvatarFalse,
    /// `entry.SetIsUsingDefaultAvatar(false)`.
    SetEntryUsingDefaultAvatarFalse,
    /// `prefs->SetBoolean(kProfileUsingGAIAAvatar, value)`.
    SetPrefUsingGaiaAvatar(bool),
    /// `entry.SetIsUsingGAIAPicture(value)`.
    SetEntryUsingGaiaPicture(bool),
}

/// يقابل `SetSelected(profile, entry, value)` بترتيبه:
/// عند الاختيار يُلغى الافتراضي prefًا ومدخلًا أولًا،
/// ثم يُضبط GAIA prefًا ومدخلًا بالقيمة.
pub fn set_selected_actions(value: bool) -> Vec<SetSelectedAction> {
    use SetSelectedAction::*;
    let mut actions = Vec::new();
    if value {
        actions.push(SetPrefUsingDefaultAvatarFalse);
        actions.push(SetEntryUsingDefaultAvatarFalse);
    }
    actions.push(SetPrefUsingGaiaAvatar(value));
    actions.push(SetEntryUsingGaiaPicture(value));
    actions
}

/// حقول مدخل الملف الشخصي التي تقرأها القرارات، عند حد
/// الربط (`ProfileAttributesEntry` عند Chromium).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ProfileImageEntry {
    /// يقابل `HasGAIAPictureFile()`.
    pub has_gaia_picture_file: bool,
    /// يقابل `IsUsingGAIAPicture()`.
    pub is_using_gaia_picture: bool,
    /// يقابل `IsGAIAPictureLoaded()`.
    pub is_gaia_picture_loaded: bool,
    /// يقابل كون `GetGAIAPicture()` غير فارغة.
    pub has_gaia_picture: bool,
}

/// Saved, selected or not. Stays true if the file later
/// proves unreadable.
///
/// يقابل `custom_profile_image::HasSavedImage(entry)`.
pub fn has_saved_image(entry: &ProfileImageEntry) -> bool {
    entry.has_gaia_picture_file
}

/// يقابل `custom_profile_image::IsSelected(entry)` كما
/// في التنفيذ: `entry.IsUsingGAIAPicture()` فقط.
pub fn is_selected(entry: &ProfileImageEntry) -> bool {
    entry.is_using_gaia_picture
}

/// The storage read the saved file and found it missing or
/// unusable.
///
/// يقابل `custom_profile_image::LoadFailed(entry)`:
/// التخزين يخبئ القراءة الفاشلة صورة فارغة.
pub fn load_failed(entry: &ProfileImageEntry) -> bool {
    has_saved_image(entry) && entry.is_gaia_picture_loaded && !entry.has_gaia_picture
}

/// قرار `Replace` قبل أفعال التخزين.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReplaceDecision {
    /// الرد المؤجل بهذه النتيجة بلا تخزين.
    Reply(Result),
    /// على حد الربط: نسخ N32 واختيار الصورة وحفظها
    /// برابط `brave-custom-profile-image:<uuid>` ثم الرد
    /// بـ`kSuccess`.
    StoreAndSelect,
}

/// يقابل قرار `Replace(profile, bitmap, callback)`
/// بترتيب شروطه: الميزة والمدخل، ثم صلاحية الصورة
/// (مربعة لا تتجاوز الحد ولا ترسم لا شيء)، ثم نجاح
/// النسخ. «Callbacks always run asynchronously. All
/// return kUnavailable when the feature is off or the
/// profile has no profile entry.»
pub fn replace_decision(
    feature_enabled: bool,
    has_entry: bool,
    bitmap_draws_nothing: bool,
    bitmap_width: i32,
    bitmap_height: i32,
    alloc_pixels_succeeded: bool,
    read_pixels_succeeded: impl FnOnce() -> bool,
) -> ReplaceDecision {
    if !feature_enabled || !has_entry {
        return ReplaceDecision::Reply(Result::Unavailable);
    }
    if bitmap_draws_nothing || bitmap_width != bitmap_height || bitmap_width > K_MAX_IMAGE_SIDE {
        return ReplaceDecision::Reply(Result::InvalidImage);
    }
    // قصر الدائرة كما الأصل: `!tryAllocPixels(...) ||
    // !readPixels(...)` — القراءة لا تجري إن فشل الحجز.
    if !alloc_pixels_succeeded || !read_pixels_succeeded() {
        return ReplaceDecision::Reply(Result::InvalidImage);
    }
    ReplaceDecision::StoreAndSelect
}

/// قرار `Remove` قبل أفعال التخزين.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RemoveDecision {
    /// الرد المؤجل بـ`kUnavailable`.
    ReplyUnavailable,
    /// مسح الصورة المحفوظة ثم إلغاء الاختيار والرد
    /// بـ`kSuccess`؛ `clear_saved` يقابل شرط
    /// `HasSavedImage` قبل المسح.
    RemoveAndDeselect { clear_saved: bool },
}

/// يقابل قرار `Remove(profile, callback)`: «Deletes the
/// saved image and selects the stored preset» ومسح خانة
/// فارغة يُتجنب لأنه ينبّه المراقبين بلا تغيير ويصدم
/// بـDCHECK عند قراءة متأخرة.
pub fn remove_decision(
    feature_enabled: bool,
    has_entry: bool,
    entry: &ProfileImageEntry,
) -> RemoveDecision {
    if !feature_enabled || !has_entry {
        return RemoveDecision::ReplyUnavailable;
    }
    RemoveDecision::RemoveAndDeselect {
        clear_saved: has_saved_image(entry),
    }
}

/// يقابل قرار `Select(profile, callback)` بنتيجته:
/// «Selects the saved image again. Returns kFileError if
/// the storage already found it unreadable, and
/// kUnavailable if nothing is saved.» و`Success` يعني
/// على حد الربط اختيارها ثم الرد.
pub fn select_decision(
    feature_enabled: bool,
    has_entry: bool,
    entry: &ProfileImageEntry,
) -> Result {
    if !feature_enabled || !has_entry || !has_saved_image(entry) {
        return Result::Unavailable;
    }
    if load_failed(entry) {
        return Result::FileError;
    }
    Result::Success
}

/// يقابل `BraveIsUsingGAIAPicture(entry, selected)` في
/// بناء الميزة: يخفي الصورة والميزة معطلة، ويسقط
/// تفضيل الأعلى لصورة GAIA على الأفاتار الافتراضي.
pub fn brave_is_using_gaia_picture(
    feature_enabled: bool,
    entry: &ProfileImageEntry,
    selected: bool,
) -> Option<bool> {
    Some(feature_enabled && selected && has_saved_image(entry) && !load_failed(entry))
}

/// يقابل `BraveIsUsingGAIAPicture` في
/// `custom_profile_image_disabled.cc`: «Keep upstream
/// behavior on platforms without custom profile images.»
pub fn brave_is_using_gaia_picture_disabled() -> Option<bool> {
    None
}

/// يقابل `BraveIsUsableAvatarPicture(image_path,
/// image_data)` بقراره: غير ملف صورة GAIA يبقى بسلوك
/// الأعلى (`true`)، وملفها يمر بفحص الصورة القابلة
/// للاستعمال. كون الاسم الأساسي هو اسم ملف GAIA عند
/// حد الربط لأن قيمته عند Chromium.
pub fn brave_is_usable_avatar_picture(
    is_gaia_picture_file_name: bool,
    image_data: &[u8],
    decode_png: impl FnOnce(&[u8]) -> Option<(u32, u32)>,
) -> bool {
    if !is_gaia_picture_file_name {
        return true;
    }
    is_usable_picture(image_data, decode_png)
}

/// يقابل `BraveIsUsableAvatarPicture` في البناء المعطل:
/// دائمًا `true`.
pub fn brave_is_usable_avatar_picture_disabled() -> bool {
    true
}

/// يقابل `custom_profile_image::internal::IsUsablePicture
/// (bytes)`: «Whether `bytes` are a PNG that decodes to a
/// square of at most kMaxImageSide px. Checks the header
/// before decoding, so a damaged or replaced file cannot
/// make the browser allocate a large bitmap.» فك PNG عند
/// حد الربط يمرر أبعاد الصورة المفكوكة أو `None`.
pub fn is_usable_picture(
    bytes: &[u8],
    decode_png: impl FnOnce(&[u8]) -> Option<(u32, u32)>,
) -> bool {
    const SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', b'\r', b'\n', 0x1a, b'\n'];
    const HEADER_CHUNK: [u8; 8] = [0, 0, 0, 13, b'I', b'H', b'D', b'R'];
    // Not a PNG, or too large to read: an 8-byte signature
    // followed by the IHDR chunk, whose width and height
    // are at bytes 16-23.
    if bytes.len() < 24
        || bytes.len() > K_MAX_FILE_BYTES
        || bytes[..8] != SIGNATURE
        || bytes[8..16] != HEADER_CHUNK
    {
        return false;
    }
    let width = u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
    let height = u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);
    // Brave only stores square images, so reject anything
    // else before decoding.
    if width == 0 || width != height || width > K_MAX_IMAGE_SIDE as u32 {
        return false;
    }
    match decode_png(bytes) {
        Some((decoded_width, decoded_height)) => decoded_width == width && decoded_height == height,
        None => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry() -> ProfileImageEntry {
        ProfileImageEntry {
            has_gaia_picture_file: true,
            is_using_gaia_picture: true,
            is_gaia_picture_loaded: true,
            has_gaia_picture: true,
        }
    }

    fn png_header(width: u32, height: u32) -> Vec<u8> {
        let mut bytes = vec![0x89, b'P', b'N', b'G', b'\r', b'\n', 0x1a, b'\n'];
        bytes.extend_from_slice(&[0, 0, 0, 13, b'I', b'H', b'D', b'R']);
        bytes.extend_from_slice(&width.to_be_bytes());
        bytes.extend_from_slice(&height.to_be_bytes());
        bytes
    }

    #[test]
    fn constants_and_result_order_are_literal() {
        assert_eq!(K_MAX_IMAGE_SIDE, 512);
        assert_eq!(K_MAX_FILE_BYTES, 2 * 1024 * 1024);
        assert_eq!(Result::Success as i32, 0);
        assert_eq!(Result::InvalidImage as i32, 1);
        assert_eq!(Result::FileError as i32, 2);
        assert_eq!(Result::Unavailable as i32, 3);
        assert_eq!(
            saved_image_url("550e8400-e29b-41d4-a716-446655440000"),
            "brave-custom-profile-image:550e8400-e29b-41d4-a716-446655440000"
        );
    }

    #[test]
    fn get_entry_and_set_selected_order() {
        assert!(!get_entry_decision(true, true, || panic!(
            "lookup must not run off the record"
        )));
        assert!(!get_entry_decision(false, false, || panic!(
            "lookup must not run without a manager"
        )));
        assert!(get_entry_decision(false, true, || true));
        assert!(!get_entry_decision(false, true, || false));
        use SetSelectedAction::*;
        assert_eq!(
            set_selected_actions(true),
            vec![
                SetPrefUsingDefaultAvatarFalse,
                SetEntryUsingDefaultAvatarFalse,
                SetPrefUsingGaiaAvatar(true),
                SetEntryUsingGaiaPicture(true)
            ]
        );
        assert_eq!(
            set_selected_actions(false),
            vec![
                SetPrefUsingGaiaAvatar(false),
                SetEntryUsingGaiaPicture(false)
            ]
        );
        assert!(is_enabled(true));
        assert!(!is_enabled(false));
    }

    #[test]
    fn saved_selected_and_load_failed() {
        let e = entry();
        assert!(has_saved_image(&e));
        assert!(is_selected(&e));
        assert!(!load_failed(&e));
        let failed = ProfileImageEntry {
            has_gaia_picture: false,
            ..e
        };
        assert!(load_failed(&failed));
        let not_loaded = ProfileImageEntry {
            is_gaia_picture_loaded: false,
            has_gaia_picture: false,
            ..e
        };
        assert!(!load_failed(&not_loaded));
    }

    #[test]
    fn replace_decision_branches_in_order() {
        assert_eq!(
            replace_decision(false, true, false, 8, 8, true, || true),
            ReplaceDecision::Reply(Result::Unavailable)
        );
        assert_eq!(
            replace_decision(true, false, false, 8, 8, true, || true),
            ReplaceDecision::Reply(Result::Unavailable)
        );
        assert_eq!(
            replace_decision(true, true, true, 8, 8, true, || true),
            ReplaceDecision::Reply(Result::InvalidImage)
        );
        assert_eq!(
            replace_decision(true, true, false, 8, 4, true, || true),
            ReplaceDecision::Reply(Result::InvalidImage)
        );
        assert_eq!(
            replace_decision(true, true, false, 513, 513, true, || true),
            ReplaceDecision::Reply(Result::InvalidImage)
        );
        assert_eq!(
            replace_decision(true, true, false, 512, 512, false, || {
                panic!("readPixels must not run after alloc failure")
            }),
            ReplaceDecision::Reply(Result::InvalidImage)
        );
        assert_eq!(
            replace_decision(true, true, false, 512, 512, true, || false),
            ReplaceDecision::Reply(Result::InvalidImage)
        );
        assert_eq!(
            replace_decision(true, true, false, 512, 512, true, || true),
            ReplaceDecision::StoreAndSelect
        );
    }

    #[test]
    fn remove_and_select_decisions() {
        let e = entry();
        assert_eq!(
            remove_decision(false, true, &e),
            RemoveDecision::ReplyUnavailable
        );
        assert_eq!(
            remove_decision(true, true, &e),
            RemoveDecision::RemoveAndDeselect { clear_saved: true }
        );
        let empty = ProfileImageEntry::default();
        assert_eq!(
            remove_decision(true, true, &empty),
            RemoveDecision::RemoveAndDeselect { clear_saved: false }
        );

        assert_eq!(select_decision(true, true, &e), Result::Success);
        assert_eq!(select_decision(false, true, &e), Result::Unavailable);
        assert_eq!(select_decision(true, true, &empty), Result::Unavailable);
        let failed = ProfileImageEntry {
            has_gaia_picture: false,
            ..e
        };
        assert_eq!(select_decision(true, true, &failed), Result::FileError);
    }

    #[test]
    fn gaia_picture_hooks_enabled_and_disabled() {
        let e = entry();
        assert_eq!(brave_is_using_gaia_picture(true, &e, true), Some(true));
        assert_eq!(brave_is_using_gaia_picture(false, &e, true), Some(false));
        assert_eq!(brave_is_using_gaia_picture(true, &e, false), Some(false));
        assert_eq!(brave_is_using_gaia_picture_disabled(), None);
        assert!(brave_is_usable_avatar_picture_disabled());
        assert!(brave_is_usable_avatar_picture(false, b"junk", |_| {
            panic!("decode must not run for other avatar files")
        }));
    }

    #[test]
    fn usable_picture_header_checks_before_decode() {
        let good = png_header(8, 8);
        assert!(is_usable_picture(&good, |_| Some((8, 8))));
        assert!(!is_usable_picture(&good, |_| Some((4, 4))));
        assert!(!is_usable_picture(&good, |_| None));
        for bad in [
            png_header(0, 0),
            png_header(8, 4),
            png_header(513, 513),
            b"not a png at all........".to_vec(),
            png_header(8, 8)[..20].to_vec(),
        ] {
            assert!(!is_usable_picture(&bad, |_| {
                panic!("decode must not run after header rejection")
            }));
        }
        let mut too_large = png_header(8, 8);
        too_large.resize(K_MAX_FILE_BYTES + 1, 0);
        assert!(!is_usable_picture(&too_large, |_| {
            panic!("decode must not run for oversized files")
        }));
    }
}
