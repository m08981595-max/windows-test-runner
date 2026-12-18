// Copyright (c) 2026 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! ترجمة حرفية لواجهة Java في `browser/media/android/java/
//! src/org/chromium/chrome/browser/media/
//! YouTubePictureInPictureHost.java` من brave-core
//! (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! وهدف `android_library("java")` في
//! `browser/media/android/BUILD.gn` (سورسه هذا الملف،
//! وتبعيتاه `//build/android:build_java` و
//! `//content/public/android:content_java`). الحزمة
//! الأصلية `org.chromium.chrome.browser.media` والواجهة
//! `@NullMarked`.
//!
//! هذا هو الملف الوحيد في `browser/media` باللقطة: منفّذ
//! الواجهة (Activity مالكة جلسات PiP) وجلسة PiP نفسها
//! خارج هذا الموضع، وربط Android/JNI عند حد الربط
//! (MEDIA-11 وMEDIA-12). تعليقات Java كما الأصل مترجمة
//! في توثيق كل دالة.

/// يقابل `org.chromium.content_public.browser.WebContents`
/// بقدر ما يمرّ في الواجهة: مرجع محتويات الويب التي
/// يشغّل فيها فيديو YouTube. نوعه الحقيقي عند حد ربط
/// Android/Chromium.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct WebContents {
    /// معرّف حدّي للمحتويات عند الربط؛ لا دلالة له في
    /// الواجهة الأصلية.
    pub id: u64,
}

/// يقابل واجهة Java `YouTubePictureInPictureHost`:
/// «Implemented by an Activity that owns Brave-managed
/// YouTube picture-in-picture sessions, so callers can
/// drive a session without depending on BraveActivity.»
pub trait YouTubePictureInPictureHost {
    /// «Called before entering PiP for a YouTube video
    /// playing in webContents.»
    fn on_youtube_picture_in_picture_requested(&mut self, web_contents: WebContents);

    /// «Called when the PiP entry requested via
    /// onYouTubePictureInPictureRequested fails.»
    fn on_youtube_picture_in_picture_enter_failed(&mut self);

    /// «Returns true from
    /// onYouTubePictureInPictureRequested until the session
    /// ends (PiP exit, entry failure or activity destroy),
    /// including while it is paused by a screen-lock
    /// interruption and no PiP window is showing.»
    fn is_youtube_picture_in_picture_active(&self) -> bool;

    /// «Called when the session's video leaves fullscreen
    /// while the screen is off or locked.»
    fn on_youtube_picture_in_picture_fullscreen_interrupted(&mut self);

    /// «Called when a new tab is opened while the session
    /// is in PiP.»
    fn on_youtube_picture_in_picture_new_tab(&mut self);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// منفّذ اختبار يتبع دلالة التعليقات: نشط من الطلب
    /// حتى فشل الدخول.
    #[derive(Default)]
    struct FakeHost {
        active: bool,
        requested_for: Option<WebContents>,
        interruptions: usize,
        new_tabs: usize,
    }

    impl YouTubePictureInPictureHost for FakeHost {
        fn on_youtube_picture_in_picture_requested(&mut self, web_contents: WebContents) {
            self.active = true;
            self.requested_for = Some(web_contents);
        }

        fn on_youtube_picture_in_picture_enter_failed(&mut self) {
            self.active = false;
        }

        fn is_youtube_picture_in_picture_active(&self) -> bool {
            self.active
        }

        fn on_youtube_picture_in_picture_fullscreen_interrupted(&mut self) {
            self.interruptions += 1;
        }

        fn on_youtube_picture_in_picture_new_tab(&mut self) {
            self.new_tabs += 1;
        }
    }

    #[test]
    fn interface_drives_a_session() {
        let mut host = FakeHost::default();
        assert!(!host.is_youtube_picture_in_picture_active());

        host.on_youtube_picture_in_picture_requested(WebContents { id: 7 });
        assert!(host.is_youtube_picture_in_picture_active());
        assert_eq!(host.requested_for, Some(WebContents { id: 7 }));

        host.on_youtube_picture_in_picture_fullscreen_interrupted();
        host.on_youtube_picture_in_picture_new_tab();
        assert_eq!(host.interruptions, 1);
        assert_eq!(host.new_tabs, 1);
        // المقاطعة وفتح تبويب لا ينهيان الجلسة بحسب
        // التعليقات.
        assert!(host.is_youtube_picture_in_picture_active());

        host.on_youtube_picture_in_picture_enter_failed();
        assert!(!host.is_youtube_picture_in_picture_active());
    }
}
