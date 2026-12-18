// Copyright (c) 2026 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! Tab restore utils مكوّن containers — ترجمة حرفية إلى Rust
//! من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفات:
//! - `components/containers/content/browser/tab_restore_utils.h`
//! - `components/containers/content/browser/tab_restore_utils.cc`
//!
//! بخلاف بقية الوحدات لا CHECK هنا: تعطيل الـfeature يعيد
//! nullopt كما الأصل صراحة. `browser_context->
//! IsOffTheRecord()` يصل `bool` حدّيًا (عيب CONT-01).
//! اختبارات `tab_restore_utils_unittest.cc` منعكسة بنفس
//! البيانات والترتيب بما فيها فرعا التعطيل.

use crate::bounds::{SerializedNavigationEntry, StoragePartitionConfig};
use crate::storage_partition_utils::is_containers_storage_partition_key;

/// Returns the StoragePartitionConfig to use when restoring a
/// tab from session data. Examines the selected navigation
/// entry for container storage partition info and, if found,
/// creates the corresponding StoragePartitionConfig. Returns
/// nullopt if the Containers feature is disabled, navigations
/// are empty, the selected index is out of range, or the
/// navigation doesn't belong to a container.
pub fn get_storage_partition_config_to_restore(
    containers_feature_enabled: bool,
    browser_context_is_off_the_record: bool,
    navigations: &[SerializedNavigationEntry],
    selected_navigation: i32,
) -> Option<StoragePartitionConfig> {
    if !containers_feature_enabled {
        return None;
    }
    if navigations.is_empty() {
        return None;
    }
    if selected_navigation < 0 || selected_navigation as usize >= navigations.len() {
        return None;
    }
    let navigation = navigations.get(selected_navigation as usize)?;
    if let Some(storage_partition_key) = &navigation.storage_partition_key {
        if is_containers_storage_partition_key(
            containers_feature_enabled,
            &storage_partition_key.0,
            &storage_partition_key.1,
        ) {
            return Some(StoragePartitionConfig::create(
                &storage_partition_key.0,
                &storage_partition_key.1,
                browser_context_is_off_the_record,
            ));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bounds::Gurl;
    use crate::storage_partition_utils::CONTAINERS_STORAGE_PARTITION_DOMAIN;

    fn navigation(domain: &str, name: &str) -> SerializedNavigationEntry {
        SerializedNavigationEntry {
            index: 0,
            virtual_url: Gurl::new("https://example.com"),
            storage_partition_key: Some((domain.to_string(), name.to_string())),
        }
    }

    fn navigation_without_partition() -> SerializedNavigationEntry {
        SerializedNavigationEntry {
            index: 0,
            virtual_url: Gurl::new("https://example.com"),
            storage_partition_key: None,
        }
    }

    const UUID: &str = "550e8400-e29b-41d4-a716-446655440000";

    #[test]
    fn valid_container_navigation() {
        let navigations = vec![navigation(CONTAINERS_STORAGE_PARTITION_DOMAIN, UUID)];
        let result =
            get_storage_partition_config_to_restore(true, false, &navigations, 0).expect("config");
        assert_eq!(
            result.partition_domain(),
            CONTAINERS_STORAGE_PARTITION_DOMAIN
        );
        assert_eq!(result.partition_name(), UUID);
    }

    #[test]
    fn non_container_navigation() {
        let navigations = vec![navigation_without_partition()];
        assert!(get_storage_partition_config_to_restore(true, false, &navigations, 0).is_none());
    }

    #[test]
    fn wrong_partition_domain() {
        let navigations = vec![navigation("extensions", "some-extension-id")];
        assert!(get_storage_partition_config_to_restore(true, false, &navigations, 0).is_none());
    }

    #[test]
    fn empty_navigations() {
        assert!(get_storage_partition_config_to_restore(true, false, &[], 0).is_none());
    }

    #[test]
    fn negative_selected_navigation() {
        let navigations = vec![navigation(CONTAINERS_STORAGE_PARTITION_DOMAIN, UUID)];
        assert!(get_storage_partition_config_to_restore(true, false, &navigations, -1).is_none());
    }

    #[test]
    fn out_of_range_selected_navigation() {
        let navigations = vec![navigation(CONTAINERS_STORAGE_PARTITION_DOMAIN, UUID)];
        assert!(get_storage_partition_config_to_restore(true, false, &navigations, 1).is_none());
    }

    #[test]
    fn selects_correct_navigation() {
        let navigations = vec![
            navigation_without_partition(),
            navigation(CONTAINERS_STORAGE_PARTITION_DOMAIN, UUID),
            navigation_without_partition(),
        ];
        assert!(get_storage_partition_config_to_restore(true, false, &navigations, 0).is_none());
        let result =
            get_storage_partition_config_to_restore(true, false, &navigations, 1).expect("config");
        assert_eq!(
            result.partition_domain(),
            CONTAINERS_STORAGE_PARTITION_DOMAIN
        );
        assert_eq!(result.partition_name(), UUID);
        assert!(get_storage_partition_config_to_restore(true, false, &navigations, 2).is_none());
    }

    #[test]
    fn off_the_record_context() {
        let navigations = vec![navigation(CONTAINERS_STORAGE_PARTITION_DOMAIN, UUID)];
        let result =
            get_storage_partition_config_to_restore(true, true, &navigations, 0).expect("config");
        assert_eq!(
            result.partition_domain(),
            CONTAINERS_STORAGE_PARTITION_DOMAIN
        );
        assert_eq!(result.partition_name(), UUID);
        assert!(result.in_memory());
    }

    /// فرعا التعطيل: `ReturnsNulloptWhenDisabled` و
    /// `ReturnsNulloptWhenDisabledWithContainerKey`.
    #[test]
    fn returns_nullopt_when_disabled() {
        let navigations = vec![navigation_without_partition()];
        assert!(get_storage_partition_config_to_restore(false, false, &navigations, 0).is_none());
        let navigations = vec![navigation(CONTAINERS_STORAGE_PARTITION_DOMAIN, UUID)];
        assert!(get_storage_partition_config_to_restore(false, false, &navigations, 0).is_none());
    }
}
