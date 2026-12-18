// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! قرارات تنزيلات Android الصغيرة — ترجمة حرفية إلى Rust
//! من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1):
//! - `browser/download/android/java/src/org/chromium/chrome/
//!   browser/download/BraveMimeUtils.java` (حقوق 2020).
//! - `browser/download/internal/android/java/src/org/
//!   chromium/chrome/browser/download/
//!   BraveDownloadMessageUiControllerImpl.java` (حقوق 2023).
//! - `browser/download/internal/android/java/src/org/
//!   chromium/chrome/browser/download/home/search/
//!   BraveSearchBarCoordinator.java` (حقوق 2025): قرار
//!   الخلفية فقط؛ بناء العرض عند حد الربط.
//! - ثابتا المفاتيح من `android/java/org/chromium/base/
//!   BravePreferenceKeys.java` (الموضع الذي يعرّفهما).
//!
//! `MimeUtils.canAutoOpenMimeType` و`LegacyHelpers` عند
//! Chromium كما هما؛ هنا تخصيص Brave فقط ومداخلهما حدود
//! ربط. لا اختبارات أصلية لهذه الوحدات في اللقطة؛
//! اختبارات أسفل الملف من عندنا على الفروع.

/// يقابل `BravePreferenceKeys.
/// BRAVE_DOWNLOADS_AUTOMATICALLY_OPEN_WHEN_POSSIBLE`.
pub const BRAVE_DOWNLOADS_AUTOMATICALLY_OPEN_WHEN_POSSIBLE: &str =
    "org.chromium.chrome.browser.downloads.Automatically_Open_When_Possible";

/// يقابل `BravePreferenceKeys.
/// BRAVE_DOWNLOADS_DOWNLOAD_PROGRESS_NOTIFICATION_BUBBLE`.
pub const BRAVE_DOWNLOADS_DOWNLOAD_PROGRESS_NOTIFICATION_BUBBLE: &str =
    "org.chromium.chrome.browser.downloads.Download_Progress_Notification_Bubble";

/// افتراضي تفضيل الفتح التلقائي في الأصل (`true`).
pub const AUTOMATICALLY_OPEN_WHEN_POSSIBLE_DEFAULT: bool = true;

/// افتراضي تفضيل فقاعة تقدم التنزيل في الأصل (`true`).
pub const DOWNLOAD_PROGRESS_NOTIFICATION_BUBBLE_DEFAULT: bool = true;

/// قراءة تفضيل بافتراضيه الأصلي: الغائب يأخذ الافتراضي.
pub fn preference_or_default(stored: Option<bool>, default: bool) -> bool {
    stored.unwrap_or(default)
}

/// يقابل `BraveMimeUtils.canAutoOpenMimeType(mimeType)`:
/// إن كان تفضيل الفتح التلقائي مفعّلًا فُوض القرار
/// للأعلى بنفس `mimeType`، وإلا `false` بلا استدعاء
/// الأعلى. قراءة التفضيل عند حد الربط بافتراضي
/// [`AUTOMATICALLY_OPEN_WHEN_POSSIBLE_DEFAULT`].
pub fn can_auto_open_mime_type(
    mime_type: &str,
    automatically_open_when_possible: bool,
    upstream_can_auto_open: impl FnOnce(&str) -> bool,
) -> bool {
    if automatically_open_when_possible {
        return upstream_can_auto_open(mime_type);
    }
    false
}

/// حقول `OfflineItem` التي يقرأها قرار الرؤية في الأصل.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct OfflineItemVisibility {
    /// يقابل `offlineItem.isTransient`.
    pub is_transient: bool,
    /// يقابل `offlineItem.isSuggested`.
    pub is_suggested: bool,
    /// يقابل `offlineItem.isDangerous`.
    pub is_dangerous: bool,
}

/// يقابل `BraveDownloadMessageUiControllerImpl.
/// isVisibleToUser(offlineItem)` بترتيب فروعه: العابر أو
/// المقترح أو الخطير مخفي، والقديم بلا مسار ملف مخفي،
/// وإلا تفضيل فقاعة تقدم التنزيل (افتراضيه `true` في
/// الأصل، وقراءته عند حد الربط تمرر
/// `progress_notification_bubble`).
pub fn is_visible_to_user(
    item: &OfflineItemVisibility,
    is_legacy_download: impl FnOnce() -> bool,
    file_path_is_empty: impl FnOnce() -> bool,
    progress_notification_bubble: bool,
) -> bool {
    if item.is_transient || item.is_suggested || item.is_dangerous {
        return false;
    }

    // قصر الدائرة كما الأصل: `TextUtils.isEmpty` لا
    // يُستدعى إلا إن كان التنزيل قديمًا.
    if is_legacy_download() && file_path_is_empty() {
        return false;
    }

    progress_notification_bubble
}

/// يقابل قرار منشئ `BraveSearchBarCoordinator`: «When
/// dynamic colors are disabled, use a background without
/// color_primary to avoid orange tint on light theme» —
/// يعيد هل تُضبط خلفية
/// `R.drawable.no_dynamic_download_search_bar_background`
/// (شكل مستطيل بلون `@color/toolbar_text_box_bg_color`
/// وزوايا `@dimen/home_surface_search_box_background_radius`
/// كما في drawable الأصل).
pub fn use_no_dynamic_search_bar_background(dynamic_colors_enabled: bool) -> bool {
    !dynamic_colors_enabled
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preference_keys_are_literal() {
        assert_eq!(
            BRAVE_DOWNLOADS_AUTOMATICALLY_OPEN_WHEN_POSSIBLE,
            "org.chromium.chrome.browser.downloads.Automatically_Open_When_Possible"
        );
        assert_eq!(
            BRAVE_DOWNLOADS_DOWNLOAD_PROGRESS_NOTIFICATION_BUBBLE,
            "org.chromium.chrome.browser.downloads.Download_Progress_Notification_Bubble"
        );
    }

    #[test]
    fn auto_open_delegates_only_when_preference_enabled() {
        assert!(can_auto_open_mime_type("image/png", true, |mime| {
            assert_eq!(mime, "image/png");
            true
        }));
        assert!(!can_auto_open_mime_type("image/png", true, |_| false));
        assert!(!can_auto_open_mime_type("image/png", false, |_| {
            panic!("upstream must not be called when preference is off")
        }));
        assert!(preference_or_default(
            None,
            AUTOMATICALLY_OPEN_WHEN_POSSIBLE_DEFAULT
        ));
        assert!(preference_or_default(
            None,
            DOWNLOAD_PROGRESS_NOTIFICATION_BUBBLE_DEFAULT
        ));
        assert!(!preference_or_default(Some(false), true));
    }

    #[test]
    fn visibility_branches_in_original_order() {
        let base = OfflineItemVisibility::default();
        assert!(is_visible_to_user(&base, || false, || false, true));
        assert!(!is_visible_to_user(&base, || false, || false, false));
        for item in [
            OfflineItemVisibility {
                is_transient: true,
                ..base
            },
            OfflineItemVisibility {
                is_suggested: true,
                ..base
            },
            OfflineItemVisibility {
                is_dangerous: true,
                ..base
            },
        ] {
            // الفرع الأول يقصر: لا يُستدعى فحص القديم.
            assert!(!is_visible_to_user(
                &item,
                || panic!("legacy check must not run after first branch"),
                || panic!("empty check must not run after first branch"),
                true
            ));
        }
        // Legacy without a path is hidden.
        assert!(!is_visible_to_user(&base, || true, || true, true));
        // Legacy with a path, and non-legacy without one, fall through;
        // the empty check is short-circuited for non-legacy.
        assert!(is_visible_to_user(&base, || true, || false, true));
        assert!(is_visible_to_user(
            &base,
            || false,
            || panic!("empty check must not run for non-legacy"),
            true
        ));
    }

    #[test]
    fn search_bar_background_only_without_dynamic_colors() {
        assert!(use_no_dynamic_search_bar_background(false));
        assert!(!use_no_dynamic_search_bar_background(true));
    }
}
