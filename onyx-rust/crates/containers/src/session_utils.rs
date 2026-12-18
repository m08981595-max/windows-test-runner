// Copyright (c) 2026 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! Session utils مكوّن containers — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفات:
//! - `components/containers/content/browser/session_utils.h`
//! - `components/containers/content/browser/session_utils.cc`
//!
//! ترميز مفتاح قسم التخزين في بادئة scheme افتراضية
//! (`containers+<uuid>:https://example.com`) كما يشرح رأس
//! الأصل، لاستعادة تبويب الحاوية إلى قسمه ومنع خلط تخزين
//! الحاوية بالتخزين الافتراضي عند تعطيل الميزة. موضعا CHECK
//! إيقاف فوري باختبار should_panic لكل موضع. تطبيق البادئة
//! على SerializedNavigationEntry وPageState في patches خارج
//! المكوّن (اختبارا builder/driver) عيب CONT-07. اختبارات
//! `session_utils_unittest.cc` منعكسة بنفس البيانات والترتيب.

use crate::bounds::Gurl;
use crate::storage_partition_utils::is_containers_storage_partition_key;

// The separator between the container-encoded scheme and a URL.
const URL_SCHEME_SEPARATOR: &str = ":";

// The separator between the partition domain and the partition
// name in the container-encoded scheme of a URL.
const STORAGE_PARTITION_KEY_SEPARATOR: &str = "+";

fn check_feature_enabled(containers_feature_enabled: bool) {
    if !containers_feature_enabled {
        panic!("CHECK failed: base::FeatureList::IsEnabled(features::kContainers)");
    }
}

/// Result of RestoreStoragePartitionKeyFromUrl(). Contains the
/// decoded original URL, the extracted storage partition key,
/// and the byte length of the prefix that was stripped from
/// the encoded URL.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RestoreStoragePartitionKeyResult {
    pub url: Gurl,
    pub storage_partition_key: (String, String),
    pub url_prefix_length: usize,
}

impl RestoreStoragePartitionKeyResult {
    pub fn new(
        url: Gurl,
        storage_partition_key: (String, String),
        url_prefix_length: usize,
    ) -> Self {
        Self {
            url,
            storage_partition_key,
            url_prefix_length,
        }
    }
}

/// Generates a URL prefix for encoding container storage
/// partition info. Given a storage partition key, returns a
/// URL prefix that can be prepended to URLs in
/// SerializedNavigationEntry and PageState during session
/// serialization.
pub fn storage_partition_key_to_url_prefix(
    containers_feature_enabled: bool,
    storage_partition_key: &(String, String),
) -> Option<String> {
    check_feature_enabled(containers_feature_enabled);
    // Only generate the prefix for container storage partitions.
    if !is_containers_storage_partition_key(
        containers_feature_enabled,
        &storage_partition_key.0,
        &storage_partition_key.1,
    ) {
        return None;
    }
    Some(format!(
        "{}{}{}{}",
        storage_partition_key.0,
        STORAGE_PARTITION_KEY_SEPARATOR,
        storage_partition_key.1,
        URL_SCHEME_SEPARATOR
    ))
}

/// Extracts container storage partition info from an encoded
/// URL. This is the inverse of
/// `StoragePartitionKeyToUrlPrefix()`. Given a URL with an
/// encoded container prefix, extracts the storage partition
/// key (partition_domain, partition_name) and the original URL
/// (https://example.com).
pub fn restore_storage_partition_key_from_url(
    containers_feature_enabled: bool,
    url: &Gurl,
) -> Option<RestoreStoragePartitionKeyResult> {
    check_feature_enabled(containers_feature_enabled);
    // Parse the URL scheme to check if it's an encoded
    // container URL. We split on '+' to separate the partition
    // domain and partition name (UUID).
    // base::SplitStringPiece(scheme, "+", KEEP_WHITESPACE,
    // SPLIT_WANT_ALL)
    let scheme = url.scheme();
    let parts: Vec<&str> = scheme.split(STORAGE_PARTITION_KEY_SEPARATOR).collect();
    // The container scheme must have exactly 2 parts:
    // "containers" + UUID.
    if parts.len() != 2 {
        return None;
    }
    let part_0 = parts.first().copied().unwrap_or("");
    let part_1 = parts.get(1).copied().unwrap_or("");
    // Check that this is a container storage partition key.
    if !is_containers_storage_partition_key(containers_feature_enabled, part_0, part_1) {
        return None;
    }
    // Calculate the exact length of the prefix.
    let url_prefix_length = part_0.len()
        + STORAGE_PARTITION_KEY_SEPARATOR.len()
        + part_1.len()
        + URL_SCHEME_SEPARATOR.len();
    let original = url.spec().get(url_prefix_length..).unwrap_or("");
    Some(RestoreStoragePartitionKeyResult::new(
        Gurl::new(original),
        (part_0.to_string(), part_1.to_string()),
        url_prefix_length,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(domain: &str, name: &str) -> (String, String) {
        (domain.to_string(), name.to_string())
    }

    /// انعكاس `StoragePartitionKeyToUrlPrefix` بنفس الحالات.
    #[test]
    fn storage_partition_key_to_url_prefix_cases() {
        let cases: [((String, String), Option<&str>); 4] = [
            (
                key("containers", "550e8400-e29b-41d4-a716-446655440000"),
                Some("containers+550e8400-e29b-41d4-a716-446655440000:"),
            ),
            (key("extensions", "some-extension-id"), None),
            (key("containers", ""), None),
            (
                key("not-containers", "550e8400-e29b-41d4-a716-446655440000"),
                None,
            ),
        ];
        for (key, expected) in cases {
            assert_eq!(
                storage_partition_key_to_url_prefix(true, &key).as_deref(),
                expected,
                "{}+{}",
                key.0,
                key.1
            );
        }
    }

    /// انعكاس `RestoreStoragePartitionKeyFromUrl` بنفس الحالات.
    #[test]
    fn restore_storage_partition_key_from_url_cases() {
        type Case = (&'static str, Option<&'static str>, (String, String), usize);
        let cases: [Case; 4] = [
            (
                "containers+550e8400-e29b-41d4-a716-446655440000:https://example.com",
                Some("https://example.com"),
                key("containers", "550e8400-e29b-41d4-a716-446655440000"),
                48,
            ),
            (
                "extensions+some-extension-id:https://example.com",
                None,
                key("", ""),
                0,
            ),
            ("containers+:https://example.com", None, key("", ""), 0),
            (
                "not-containers+550e8400-e29b-41d4-a716-446655440000:https://example.com",
                None,
                key("", ""),
                0,
            ),
        ];
        for (encoded, expected_url, expected_key, expected_prefix_length) in cases {
            let result = restore_storage_partition_key_from_url(true, &Gurl::new(encoded));
            assert_eq!(result.is_some(), expected_url.is_some(), "{encoded}");
            if let (Some(result), Some(expected_url)) = (result, expected_url) {
                assert_eq!(result.url, Gurl::new(expected_url));
                assert_eq!(result.storage_partition_key, expected_key);
                assert_eq!(result.url_prefix_length, expected_prefix_length);
            }
        }
    }

    /// انعكاس `GetAndRestore`.
    #[test]
    fn get_and_restore() {
        let original_key = key("containers", "550e8400-e29b-41d4-a716-446655440000");
        let original_url = Gurl::new("https://example.com");
        let prefix = storage_partition_key_to_url_prefix(true, &original_key).expect("prefix");
        let encoded_url = Gurl::new(&format!("{prefix}{}", original_url.spec()));
        let result = restore_storage_partition_key_from_url(true, &encoded_url).expect("result");
        assert_eq!(original_url, result.url);
        assert_eq!(original_key, result.storage_partition_key);
    }

    /// انعكاس `GetAndRestoreWithVirtualScheme`.
    #[test]
    fn get_and_restore_with_virtual_scheme() {
        let original_key = key("containers", "550e8400-e29b-41d4-a716-446655440000");
        for spec in [
            "view-source:https://example.com",
            "view-source:http://example.com/path?query=1#fragment",
        ] {
            let original_url = Gurl::new(spec);
            let prefix = storage_partition_key_to_url_prefix(true, &original_key).expect("prefix");
            assert!(!prefix.is_empty());
            let encoded_url = Gurl::new(&format!("{prefix}{}", original_url.spec()));
            let result =
                restore_storage_partition_key_from_url(true, &encoded_url).expect("result");
            assert_eq!(original_url, result.url);
            assert_eq!(original_key, result.storage_partition_key);
        }
    }

    // موضعا CHECK في session_utils.cc.
    #[test]
    #[should_panic(expected = "CHECK failed: base::FeatureList::IsEnabled(features::kContainers)")]
    fn check_feature_to_url_prefix() {
        let _ = storage_partition_key_to_url_prefix(
            false,
            &key("containers", "550e8400-e29b-41d4-a716-446655440000"),
        );
    }
    #[test]
    #[should_panic(expected = "CHECK failed: base::FeatureList::IsEnabled(features::kContainers)")]
    fn check_feature_restore_from_url() {
        let _ = restore_storage_partition_key_from_url(
            false,
            &Gurl::new("containers+550e8400-e29b-41d4-a716-446655440000:https://example.com"),
        );
    }
}
