// Copyright (c) 2025 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! Pref names مكوّن containers — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)، الملف
//! `components/containers/core/browser/pref_names.h`
//! (`containers::prefs`) بترتيبه. لا اختبار أصلي لهذه الوحدة.

/// `kContainersEnabled`: Controls whether Containers feature
/// (menus, management UI) is available; existing container tabs
/// are not affected when the pref is disabled.
pub const CONTAINERS_ENABLED: &str = "brave.containers.enabled";

/// `kContainersList`: Syncable list of containers.
pub const CONTAINERS_LIST: &str = "brave.containers.list";

/// `kLocallyUsedContainers`: Local-only dictionary of container
/// snapshots that are still referenced by this profile even if
/// they disappear from the synced containers list.
pub const LOCALLY_USED_CONTAINERS: &str = "brave.containers.used";

/// `kNewTabTarget`: Dict holding at most one of {container_id:
/// string, temporary_container: true, ask_each_time: true}: where
/// blank new tabs (Ctrl+T, the new-tab button) open. Empty means
/// no container. Local, like `kLocallyUsedContainers`.
pub const NEW_TAB_TARGET: &str = "brave.containers.new_tab_target";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pref_name_values() {
        assert_eq!(CONTAINERS_ENABLED, "brave.containers.enabled");
        assert_eq!(CONTAINERS_LIST, "brave.containers.list");
        assert_eq!(LOCALLY_USED_CONTAINERS, "brave.containers.used");
        assert_eq!(NEW_TAB_TARGET, "brave.containers.new_tab_target");
    }
}
