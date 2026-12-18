/* Copyright (c) 2024 The Brave Authors. All rights reserved.
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this file,
 * You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Utilities for Mime <-> File extension conversion.
//! These have more broader coverage than "net/base/mime_util.h" has as for the
//! media types.
//!
//! ترجمة حرفية إلى Rust من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفات:
//! - `components/playlist/content/browser/mime_util.h`
//! - `components/playlist/content/browser/mime_util.cc`
//!   (فضاء `playlist::mime_util`)
//!
//! اختبارات أسفل الملف تعكس
//! `content/browser/mime_util_unittest.cc` بحالاته الثلاث
//! (`GetFileExtensionForMimetype` و
//! `GetMimeTypeForFileExtension` و`BothMapsShouldBeInSync`)
//! بنفس البيانات والترتيب.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `base::FilePath::StringType` و`StringViewType`
//!   (Chromium `base/files/file_path.h`، ليست في اللقطة):
//!   على Windows سلسلة عريضة (`std::wstring`) وعلى غيرها
//!   `std::string`، و`FILE_PATH_LITERAL` يطابق ذلك. هنا
//!   الامتداد `&str`/`String` بقيمته الحرفية نفسها؛ التحويل
//!   إلى سلسلة المسار العريضة عند حد الربط بـChromium.
//! - `base::MakeFixedFlatMap` (`base/containers/
//!   fixed_flat_map.h`، ليست في اللقطة) يرتّب مداخله
//!   بالمفتاح وقت الترجمة، فتكرار `kMimeToExtensionMap` في
//!   `GetSupportedMimetypes` بترتيب المفاتيح المرتب لا
//!   بترتيب الكتابة في السورس. الخريطتان هنا بترتيب
//!   الكتابة حرفيًا للمراجعة ملفًا بملف، و
//!   [`get_supported_mimetypes`] يرتّب الناتج ليطابق تكرار
//!   الأصل؛ البحث نفسه لا يتأثر بالترتيب في الحالتين.

/// يقابل `kMimeToExtensionMap` في النطاق المجهول: المداخل
/// الـ23 بترتيب كتابتها في الأصل وقيمها حرفيًا، بتعليقات
/// التجميع نفسها.
///
/// References
/// * List of mimetypes registered to IANA
///   * Video:
///     https://www.iana.org/assignments/media-types/media-types.xhtml#video
///   * Audio:
///     https://www.iana.org/assignments/media-types/media-types.xhtml#audio
/// * Chromium media framework supports
///   * media/base/mime_util_internal.cc
/// * Mimetype to extension
///   * https://developer.mozilla.org/en-US/docs/Web/HTTP/Basics_of_HTTP/MIME_types/Common_types
const K_MIME_TO_EXTENSION_MAP: [(&str, &str); 23] = [
    // m3u8
    ("application/x-mpegurl", "m3u8"),
    ("application/vnd.apple.mpegurl", "m3u8"),
    ("audio/x-mpegurl", "m3u8"),
    ("audio/mpegurl", "m3u8"),
    // aac
    ("audio/aac", "aac"),
    // flac
    ("audio/flac", "flac"),
    // mp3
    ("audio/mp3", "mp3"),
    ("audio/x-mp3", "mp3"),
    ("audio/mpeg", "mp3"),
    // wav
    ("audio/wav", "wav"),
    ("audio/x-wav", "wav"),
    // webm
    ("audio/webm", "weba"),
    ("video/webm", "webm"),
    // m4a
    ("audio/x-m4a", "m4a"),
    // 3gp
    ("video/3gpp", "3gp"),
    // mp2t
    ("video/mp2t", "ts"),
    // mp4
    ("video/mp4", "mp4"),
    ("audio/mp4", "mp4"),
    // mpeg
    ("video/mpeg", "mpeg"),
    // ogg
    ("application/ogg", "ogx"),
    ("audio/ogg", "oga"),
    ("video/ogg", "ogv"),
    // m4v
    ("video/x-m4v", "m4v"),
];

/// يقابل `kExtensionToMimeMap` في النطاق المجهول: المداخل
/// الـ16 بترتيب كتابتها في الأصل وقيمها حرفيًا.
const K_EXTENSION_TO_MIME_MAP: [(&str, &str); 16] = [
    ("m3u8", "application/x-mpegurl"),
    ("aac", "audio/aac"),
    ("flac", "audio/flac"),
    ("mp3", "audio/mp3"),
    ("wav", "audio/wav"),
    ("weba", "audio/webm"),
    ("webm", "video/webm"),
    ("m4a", "audio/x-m4a"),
    ("3gp", "video/3gpp"),
    ("ts", "video/mp2t"),
    ("mp4", "video/mp4"),
    ("mpeg", "video/mpeg"),
    ("ogx", "application/ogg"),
    ("oga", "audio/ogg"),
    ("ogv", "video/ogg"),
    ("m4v", "video/x-m4v"),
];

/// يقابل `GetFileExtensionForMimetype`: بحث
/// `base::FindOrNull(kMimeToExtensionMap, mime_type)`،
/// وغياب المفتاح `std::nullopt` يقابله `None`.
pub fn get_file_extension_for_mimetype(mime_type: &str) -> Option<String> {
    K_MIME_TO_EXTENSION_MAP
        .iter()
        .find(|(mime, _)| *mime == mime_type)
        .map(|(_, extension)| extension.to_string())
}

/// يقابل `GetMimeTypeForFileExtension`: بحث
/// `base::FindOrNull(kExtensionToMimeMap, file_extension)`،
/// وغياب المفتاح `std::nullopt` يقابله `None`.
pub fn get_mime_type_for_file_extension(file_extension: &str) -> Option<String> {
    K_EXTENSION_TO_MIME_MAP
        .iter()
        .find(|(extension, _)| *extension == file_extension)
        .map(|(_, mime_type)| mime_type.to_string())
}

/// يقابل `GetSupportedMimetypes`: مفاتيح
/// `kMimeToExtensionMap` كلها. الترتيب مرتب بالمفتاح كما
/// يكرّر `base::fixed_flat_map` في الأصل (انظر حد الربط
/// أعلى الملف).
pub fn get_supported_mimetypes() -> Vec<String> {
    let mut supported_mimetypes: Vec<String> = K_MIME_TO_EXTENSION_MAP
        .iter()
        .map(|(mime_type, _)| mime_type.to_string())
        .collect();
    supported_mimetypes.sort();
    supported_mimetypes
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    /// انعكاس `TEST(PlaylistMimeUtilUnitTest,
    /// GetFileExtensionForMimetype)` بنفس البيانات والترتيب.
    #[test]
    fn get_file_extension_for_mimetype_test() {
        let compare_result = |mimetype: &str, extension: &str| {
            let result = get_file_extension_for_mimetype(mimetype);
            assert!(result.is_some(), "{mimetype}");
            assert_eq!(result.as_deref(), Some(extension));
        };

        compare_result("application/ogg", "ogx");
        compare_result("application/vnd.apple.mpegurl", "m3u8");
        compare_result("application/x-mpegurl", "m3u8");
        compare_result("audio/mpegurl", "m3u8");
        compare_result("audio/x-mpegurl", "m3u8");
        compare_result("audio/aac", "aac");
        compare_result("audio/flac", "flac");
        compare_result("audio/mp3", "mp3");
        compare_result("audio/x-mp3", "mp3");
        compare_result("audio/mpeg", "mp3");
        compare_result("audio/ogg", "oga");
        compare_result("audio/wav", "wav");
        compare_result("audio/x-wav", "wav");
        compare_result("video/webm", "webm");
        compare_result("audio/webm", "weba");
        compare_result("audio/x-m4a", "m4a");
        compare_result("video/3gpp", "3gp");
        compare_result("video/mp2t", "ts");
        compare_result("audio/mp4", "mp4");
        compare_result("video/mp4", "mp4");
        compare_result("video/mpeg", "mpeg");
        compare_result("video/ogg", "ogv");
        compare_result("video/x-m4v", "m4v");

        assert!(get_file_extension_for_mimetype("foo").is_none());
    }

    /// انعكاس `TEST(PlaylistMimeUtilUnitTest,
    /// GetMimeTypeForFileExtension)` بنفس البيانات والترتيب.
    #[test]
    fn get_mime_type_for_file_extension_test() {
        let compare_result = |extension: &str, mimetype: &str| {
            let result = get_mime_type_for_file_extension(extension);
            assert!(result.is_some(), "{extension}");
            assert_eq!(result.as_deref(), Some(mimetype));
        };

        compare_result("m3u8", "application/x-mpegurl");
        compare_result("aac", "audio/aac");
        compare_result("flac", "audio/flac");
        compare_result("mp3", "audio/mp3");
        compare_result("mp4", "video/mp4");
        compare_result("oga", "audio/ogg");
        compare_result("wav", "audio/wav");
        compare_result("weba", "audio/webm");
        compare_result("m4a", "audio/x-m4a");
        compare_result("3gp", "video/3gpp");
        compare_result("ts", "video/mp2t");
        compare_result("mpeg", "video/mpeg");
        compare_result("ogv", "video/ogg");
        compare_result("ogx", "application/ogg");
        compare_result("webm", "video/webm");
        compare_result("m4v", "video/x-m4v");

        assert!(get_mime_type_for_file_extension("foo").is_none());
    }

    /// انعكاس `TEST(PlaylistMimeUtilUnitTest,
    /// BothMapsShouldBeInSync)`: `base::flat_map` في الأصل
    /// يقابله `BTreeMap` بترتيب المفاتيح نفسه، و
    /// `EXPECT_THAT(mimes, Contains(...))` يقابله فحص
    /// الاحتواء نفسه.
    #[test]
    fn both_maps_should_be_in_sync() {
        let supported_mimetypes = get_supported_mimetypes();
        assert!(!supported_mimetypes.is_empty());

        let mut extension_to_mimes: BTreeMap<String, Vec<String>> = BTreeMap::new();

        for mimetype in &supported_mimetypes {
            let extension = get_file_extension_for_mimetype(mimetype);
            assert!(extension.is_some());
            extension_to_mimes
                .entry(extension.unwrap())
                .or_default()
                .push(mimetype.clone());
        }

        for (extension, mimes) in &extension_to_mimes {
            let mimetype = get_mime_type_for_file_extension(extension);
            assert!(mimetype.is_some());
            assert!(mimes.contains(&mimetype.unwrap()));
        }
    }

    /// من عندنا: عدد المدعومة 23 وترتيبها مرتب بالمفتاح كما
    /// يكرّر `fixed_flat_map` في الأصل، والمطابقة حساسة
    /// لحالة الأحرف كما بحث الخريطة في الأصل.
    #[test]
    fn supported_mimetypes_sorted_and_case_sensitive() {
        let supported = get_supported_mimetypes();
        assert_eq!(supported.len(), 23);
        let mut sorted = supported.clone();
        sorted.sort();
        assert_eq!(supported, sorted);
        assert_eq!(
            supported.first().map(String::as_str),
            Some("application/ogg")
        );

        assert!(get_file_extension_for_mimetype("Audio/AAC").is_none());
        assert!(get_mime_type_for_file_extension("MP3").is_none());
        assert!(get_file_extension_for_mimetype("").is_none());
        assert!(get_mime_type_for_file_extension("").is_none());
    }
}
