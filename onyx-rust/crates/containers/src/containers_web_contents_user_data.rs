// Copyright (c) 2026 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! Containers WebContents user data مكوّن containers — ترجمة
//! حرفية إلى Rust من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفات:
//! - `components/containers/content/browser/containers_web_contents_user_data.h`
//! - `components/containers/content/browser/containers_web_contents_user_data.cc`
//!
//! `content::WebContentsUserData<T>` و`WEB_CONTENTS_USER_DATA_
//! KEY_IMPL` حدود ربط Chromium (عيب CONT-01)؛ هنا قرار النسخ
//! نفسه على حد `WebContents` في `bounds`. لا CHECK مباشر في
//! هذه الوحدة كما الأصل؛ `IsContainersStoragePartition`
//! المستدعاة تفحص الـfeature. لا اختبار أصلي مستقل؛ تُختبر
//! عبر `storage_partition_utils_unittest.cc`.

use crate::bounds::WebContents;
use crate::storage_partition_utils::is_containers_storage_partition;

/// Persists the container id on a WebContents when SiteInstance
/// does not yet reflect the Containers storage partition (e.g.
/// stub contents after discard).
pub struct ContainersWebContentsUserData {
    container_id: String,
}

impl ContainersWebContentsUserData {
    pub fn container_id(&self) -> &str {
        &self.container_id
    }

    /// `CreateForWebContents(web_contents, container_id)` من
    /// قاعدة WebContentsUserData: إلحاق المعرف بالمحتوى.
    pub fn create_for_web_contents(web_contents: &mut WebContents, container_id: String) {
        web_contents.user_data_container_id = Some(container_id);
    }

    /// Copies resolved container state from `old_contents` onto
    /// `new_contents` when the tab's WebContents was replaced
    /// (e.g. memory-saver discard).
    pub fn copy_container_state_for_discarded_contents(
        containers_feature_enabled: bool,
        old_contents: Option<&WebContents>,
        new_contents: Option<&mut WebContents>,
    ) {
        let (Some(old_contents), Some(new_contents)) = (old_contents, new_contents) else {
            return;
        };
        let mut container_id = String::new();
        let config = &old_contents.storage_partition_config;
        if is_containers_storage_partition(containers_feature_enabled, config) {
            container_id = config.partition_name().to_string();
        } else if let Some(old_user_data) = &old_contents.user_data_container_id {
            container_id = old_user_data.clone();
        }
        if container_id.is_empty() {
            return;
        }
        Self::create_for_web_contents(new_contents, container_id);
    }
}
