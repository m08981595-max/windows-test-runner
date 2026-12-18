// Copyright (c) 2026 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! Storage partition utils مكوّن containers — ترجمة حرفية إلى
//! Rust من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفات:
//! - `components/containers/content/browser/storage_partition_utils.h`
//! - `components/containers/content/browser/storage_partition_utils.cc`
//!
//! كل دالة تبدأ `CHECK(base::FeatureList::IsEnabled(features::
//! kContainers))` في الأصل؛ قيمة FeatureList حد ربط تصل
//! `bool` (عيب CONT-01) والفشل إيقاف فوري باختبار
//! should_panic لكل موضع من الستة. `WebContents` و
//! `StoragePartitionConfig` حدود في `bounds`.
//! اختبارات `storage_partition_utils_unittest.cc` منعكسة بنفس
//! البيانات والترتيب (بما فيها اختبارات WebContents ونسخ
//! حالة التبويب المهمل).

use crate::bounds::{StoragePartitionConfig, WebContents};

/// The partition domain identifier used for all containers
/// storage partitions.
pub const CONTAINERS_STORAGE_PARTITION_DOMAIN: &str = "containers";

fn check_feature_enabled(containers_feature_enabled: bool) {
    if !containers_feature_enabled {
        panic!("CHECK failed: base::FeatureList::IsEnabled(features::kContainers)");
    }
}

/// Checks whether a given StoragePartitionConfig belongs to
/// Containers.
pub fn is_containers_storage_partition(
    containers_feature_enabled: bool,
    partition_config: &StoragePartitionConfig,
) -> bool {
    check_feature_enabled(containers_feature_enabled);
    is_containers_storage_partition_key(
        containers_feature_enabled,
        partition_config.partition_domain(),
        partition_config.partition_name(),
    )
}

/// Checks whether a given StoragePartitionConfig partition
/// domain and name belongs to Containers.
pub fn is_containers_storage_partition_key(
    containers_feature_enabled: bool,
    partition_domain: &str,
    partition_name: &str,
) -> bool {
    check_feature_enabled(containers_feature_enabled);
    partition_domain == CONTAINERS_STORAGE_PARTITION_DOMAIN
        && is_valid_storage_partition_key_component(containers_feature_enabled, partition_name)
}

/// Checks whether a storage partition key component is not
/// empty and contains only valid characters for Containers
/// storage partitions. Valid characters are ASCII alphanumeric
/// characters and '-'.
pub fn is_valid_storage_partition_key_component(
    containers_feature_enabled: bool,
    component: &str,
) -> bool {
    check_feature_enabled(containers_feature_enabled);
    !component.is_empty()
        && component
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-')
}

/// Returns the StoragePartitionConfig if it is a Containers
/// storage partition, otherwise returns nullopt. Used to
/// conditionally inherit StoragePartitionConfig when creating
/// a new SiteInstance.
pub fn maybe_inherit_storage_partition(
    containers_feature_enabled: bool,
    storage_partition_config: Option<&StoragePartitionConfig>,
) -> Option<StoragePartitionConfig> {
    check_feature_enabled(containers_feature_enabled);
    if let Some(config) = storage_partition_config {
        if is_containers_storage_partition(containers_feature_enabled, config) {
            return Some(config.clone());
        }
    }
    None
}

/// Returns partition_name() when `partition_config` is a
/// Containers storage partition; otherwise an empty view.
pub fn get_container_id_from_storage_partition_config(
    containers_feature_enabled: bool,
    partition_config: &StoragePartitionConfig,
) -> &str {
    check_feature_enabled(containers_feature_enabled);
    if !is_containers_storage_partition(containers_feature_enabled, partition_config) {
        return "";
    }
    partition_config.partition_name()
}

/// Returns the container ID for `web_contents`: first from
/// SiteInstance when it identifies a Containers storage
/// partition; otherwise from WebContentsUserData attached after
/// tab discard when the stub WebContents does not yet have the
/// correct SiteInstance. Returns an empty string if
/// `web_contents` is null, or if neither source yields a valid
/// Containers partition.
pub fn get_container_id_for_web_contents(
    containers_feature_enabled: bool,
    web_contents: Option<&WebContents>,
) -> String {
    check_feature_enabled(containers_feature_enabled);
    let Some(web_contents) = web_contents else {
        return String::new();
    };
    let config = &web_contents.storage_partition_config;
    let id = get_container_id_from_storage_partition_config(containers_feature_enabled, config);
    if !id.is_empty() {
        return id.to_string();
    }
    if let Some(user_data_id) = &web_contents.user_data_container_id {
        if is_valid_storage_partition_key_component(containers_feature_enabled, user_data_id) {
            return user_data_id.clone();
        }
    }
    String::new()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::containers_web_contents_user_data::ContainersWebContentsUserData;

    const CASES: [(&str, &str, bool); 10] = [
        (CONTAINERS_STORAGE_PARTITION_DOMAIN, "test-container", true),
        (
            CONTAINERS_STORAGE_PARTITION_DOMAIN,
            "123-test-container",
            true,
        ),
        ("", "", false),
        (CONTAINERS_STORAGE_PARTITION_DOMAIN, "", false),
        ("wrong-domain", "test-container", false),
        (CONTAINERS_STORAGE_PARTITION_DOMAIN, "test_container", false),
        (CONTAINERS_STORAGE_PARTITION_DOMAIN, "test container", false),
        (
            CONTAINERS_STORAGE_PARTITION_DOMAIN,
            "test_container-",
            false,
        ),
        (
            CONTAINERS_STORAGE_PARTITION_DOMAIN,
            "-test_container",
            false,
        ),
        (
            CONTAINERS_STORAGE_PARTITION_DOMAIN,
            "123-test_container",
            false,
        ),
    ];

    /// انعكاس `IsContainersStoragePartition` (بفرعي in_memory).
    #[test]
    fn is_containers_storage_partition_cases() {
        for in_memory in [false, true] {
            for (domain, name, expected) in CASES {
                let config = StoragePartitionConfig::create(domain, name, in_memory);
                assert_eq!(
                    is_containers_storage_partition(true, &config),
                    expected,
                    "{domain}+{name}"
                );
                if expected {
                    assert_eq!(
                        get_container_id_from_storage_partition_config(true, &config),
                        name
                    );
                } else {
                    assert!(
                        get_container_id_from_storage_partition_config(true, &config).is_empty()
                    );
                }
            }
        }
    }

    /// انعكاس `IsContainersStoragePartitionKey`.
    #[test]
    fn is_containers_storage_partition_key_cases() {
        for (domain, name, expected) in CASES {
            assert_eq!(
                is_containers_storage_partition_key(true, domain, name),
                expected,
                "{domain}+{name}"
            );
        }
    }

    /// انعكاس `IsValidStoragePartitionKeyComponent`.
    #[test]
    fn is_valid_storage_partition_key_component_cases() {
        let cases: [(&str, bool); 9] = [
            ("container", true),
            ("test-container", true),
            ("123-test-container", true),
            ("", false),
            ("test_container", false),
            ("test container", false),
            ("test_container-", false),
            ("-test_container", false),
            ("123-test_container", false),
        ];
        for (name, expected) in cases {
            assert_eq!(
                is_valid_storage_partition_key_component(true, name),
                expected,
                "{name}"
            );
        }
    }

    /// انعكاس اختبارات `MaybeInheritStoragePartition` الثلاثة.
    #[test]
    fn maybe_inherit_storage_partition_cases() {
        let config = StoragePartitionConfig::create(
            CONTAINERS_STORAGE_PARTITION_DOMAIN,
            "test-container",
            false,
        );
        assert_eq!(
            maybe_inherit_storage_partition(true, Some(&config)),
            Some(config)
        );
        assert_eq!(maybe_inherit_storage_partition(true, None), None);
        let invalid = StoragePartitionConfig::create("wrong-domain", "test-container", false);
        assert_eq!(maybe_inherit_storage_partition(true, Some(&invalid)), None);
    }

    fn contents(domain: &str, name: &str) -> WebContents {
        WebContents::new(StoragePartitionConfig::create(domain, name, false))
    }

    /// انعكاس `GetContainerIdForWebContents_
    /// FromContainersSiteInstance`.
    #[test]
    fn get_container_id_for_web_contents_from_site_instance() {
        let contents = contents(
            CONTAINERS_STORAGE_PARTITION_DOMAIN,
            "site-instance-container",
        );
        assert_eq!(
            get_container_id_for_web_contents(true, Some(&contents)),
            "site-instance-container"
        );
    }

    /// انعكاس `GetContainerIdForWebContents_
    /// FromUserDataWhenStubSiteInstance`.
    #[test]
    fn get_container_id_for_web_contents_from_user_data() {
        let mut contents = contents("", "");
        ContainersWebContentsUserData::create_for_web_contents(
            &mut contents,
            "stub-user-data-id".to_string(),
        );
        assert_eq!(
            get_container_id_for_web_contents(true, Some(&contents)),
            "stub-user-data-id"
        );
    }

    /// انعكاس `GetContainerIdForWebContents_
    /// SiteInstancePrecedesUserData`.
    #[test]
    fn get_container_id_for_web_contents_site_instance_precedes() {
        let mut contents = contents(CONTAINERS_STORAGE_PARTITION_DOMAIN, "site-wins");
        ContainersWebContentsUserData::create_for_web_contents(
            &mut contents,
            "user-data-stale".to_string(),
        );
        assert_eq!(
            get_container_id_for_web_contents(true, Some(&contents)),
            "site-wins"
        );
    }

    /// انعكاس `CopyContainerStateForDiscardedContents_
    /// FromSiteInstance`.
    #[test]
    fn copy_container_state_from_site_instance() {
        let old_contents = contents(CONTAINERS_STORAGE_PARTITION_DOMAIN, "discarded-copy");
        let mut new_contents = contents("", "");
        ContainersWebContentsUserData::copy_container_state_for_discarded_contents(
            true,
            Some(&old_contents),
            Some(&mut new_contents),
        );
        assert_eq!(
            get_container_id_for_web_contents(true, Some(&new_contents)),
            "discarded-copy"
        );
    }

    /// انعكاس `CopyContainerStateForDiscardedContents_
    /// FromOldUserData`.
    #[test]
    fn copy_container_state_from_old_user_data() {
        let mut old_contents = contents("", "");
        ContainersWebContentsUserData::create_for_web_contents(
            &mut old_contents,
            "chained-user-data".to_string(),
        );
        let mut new_contents = contents("", "");
        ContainersWebContentsUserData::copy_container_state_for_discarded_contents(
            true,
            Some(&old_contents),
            Some(&mut new_contents),
        );
        assert_eq!(
            get_container_id_for_web_contents(true, Some(&new_contents)),
            "chained-user-data"
        );
    }

    // مواضع CHECK الستة في storage_partition_utils.cc.
    #[test]
    #[should_panic(expected = "CHECK failed: base::FeatureList::IsEnabled(features::kContainers)")]
    fn check_feature_is_containers_storage_partition() {
        let config = StoragePartitionConfig::create("containers", "test-container", false);
        let _ = is_containers_storage_partition(false, &config);
    }
    #[test]
    #[should_panic(expected = "CHECK failed: base::FeatureList::IsEnabled(features::kContainers)")]
    fn check_feature_is_containers_storage_partition_key() {
        let _ = is_containers_storage_partition_key(false, "containers", "test-container");
    }
    #[test]
    #[should_panic(expected = "CHECK failed: base::FeatureList::IsEnabled(features::kContainers)")]
    fn check_feature_is_valid_component() {
        let _ = is_valid_storage_partition_key_component(false, "test-container");
    }
    #[test]
    #[should_panic(expected = "CHECK failed: base::FeatureList::IsEnabled(features::kContainers)")]
    fn check_feature_maybe_inherit() {
        let _ = maybe_inherit_storage_partition(false, None);
    }
    #[test]
    #[should_panic(expected = "CHECK failed: base::FeatureList::IsEnabled(features::kContainers)")]
    fn check_feature_get_container_id_from_config() {
        let config = StoragePartitionConfig::create("containers", "test-container", false);
        let _ = get_container_id_from_storage_partition_config(false, &config);
    }
    #[test]
    #[should_panic(expected = "CHECK failed: base::FeatureList::IsEnabled(features::kContainers)")]
    fn check_feature_get_container_id_for_web_contents() {
        let _ = get_container_id_for_web_contents(false, None);
    }
}
