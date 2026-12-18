// Copyright (c) 2026 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! Containers test utils — ترجمة حرفية إلى Rust من brave-core
//! (MPL 2.0)، commit `94b90e57081f23ad4fed2e803cd5f06a5708a85b`
//! (1.104.1)، الملفات:
//! - `components/containers/core/browser/containers_test_utils.h`
//! - `components/containers/core/browser/containers_test_utils.cc`
//!
//! وحدة اختبار فقط (`#[cfg(test)]`) كما `test_support` في
//! الأصل. الـcallbacks المؤجلة في الأصل تُشغَّل مباشرة؛ هنا
//! تعيد `run_deferred_*` القيم ليمررها الاختبار إلى
//! `on_referenced_container_ids_ready`/
//! `on_container_storage_deleted` في الخدمة (حد نموذج
//! الـcallback، عيب CONT-06)، وموضعا CHECK فيها كما الأصل.

use std::collections::{BTreeMap, BTreeSet};

use crate::bounds::{PrefService, SkColor, SK_COLOR_BLUE};
use crate::containers_service::ContainersServiceDelegate;
use crate::mojom::{Container, Icon};
use crate::pref_names;

/// `MockContainersServiceDelegate` بسلوكه الافتراضي في الأصل:
/// يعيد المعرفات المرجعية المضبوطة ونتيجة الحذف المضبوطة، أو
/// يؤجل الـcallback عند ضبط التأجيل.
#[derive(Debug)]
pub(crate) struct MockContainersServiceDelegate {
    referenced_container_ids: BTreeSet<String>,
    delete_result: bool,
    defer_referenced_container_ids_callback: bool,
    defer_delete_container_storage_callback: bool,
    deferred_referenced_container_ids_callback: bool,
    deferred_delete_container_storage_callbacks: BTreeMap<String, ()>,
    delete_requests: Vec<String>,
}

impl Default for MockContainersServiceDelegate {
    fn default() -> Self {
        Self {
            referenced_container_ids: BTreeSet::new(),
            delete_result: true,
            defer_referenced_container_ids_callback: false,
            defer_delete_container_storage_callback: false,
            deferred_referenced_container_ids_callback: false,
            deferred_delete_container_storage_callbacks: BTreeMap::new(),
            delete_requests: Vec::new(),
        }
    }
}

impl MockContainersServiceDelegate {
    pub(crate) fn set_referenced_containers_ids(&mut self, ids: BTreeSet<String>) {
        self.referenced_container_ids = ids;
    }
    pub(crate) fn set_delete_result(&mut self, delete_result: bool) {
        self.delete_result = delete_result;
    }
    pub(crate) fn set_defer_referenced_container_ids_callback(&mut self, defer: bool) {
        self.defer_referenced_container_ids_callback = defer;
    }
    pub(crate) fn set_defer_delete_container_storage_callback(&mut self, defer: bool) {
        self.defer_delete_container_storage_callback = defer;
    }
    /// `RunDeferredReferencedContainerIdsCallback`:
    /// `CHECK(deferred_referenced_container_ids_callback_)`.
    pub(crate) fn run_deferred_referenced_container_ids_callback(&mut self) -> BTreeSet<String> {
        if !self.deferred_referenced_container_ids_callback {
            panic!("CHECK failed: deferred_referenced_container_ids_callback_");
        }
        self.deferred_referenced_container_ids_callback = false;
        self.referenced_container_ids.clone()
    }
    /// `RunDeferredDeleteContainerStorageCallback(id)`:
    /// `CHECK(deferred_delete_container_storage_callbacks_
    /// .contains(id))` ثم التشغيل بنتيجة الحذف المضبوطة.
    pub(crate) fn run_deferred_delete_container_storage_callback(&mut self, id: &str) -> bool {
        if !self
            .deferred_delete_container_storage_callbacks
            .contains_key(id)
        {
            panic!("CHECK failed: deferred_delete_container_storage_callbacks_.contains(id)");
        }
        self.deferred_delete_container_storage_callbacks.remove(id);
        self.delete_result
    }
    pub(crate) fn delete_requests(&self) -> &[String] {
        &self.delete_requests
    }
}

impl ContainersServiceDelegate for MockContainersServiceDelegate {
    fn get_referenced_container_ids(&mut self) -> Option<BTreeSet<String>> {
        if self.defer_referenced_container_ids_callback {
            self.deferred_referenced_container_ids_callback = true;
            return None;
        }
        Some(self.referenced_container_ids.clone())
    }
    fn delete_container_storage(&mut self, id: &str) -> Option<bool> {
        self.delete_requests.push(id.to_string());
        if self.defer_delete_container_storage_callback {
            self.deferred_delete_container_storage_callbacks
                .insert(id.to_string(), ());
            return None;
        }
        Some(self.delete_result)
    }
}

/// `MakeContainer(id, name, icon = kDefault, color = SK_ColorBLUE)`.
pub(crate) fn make_container(id: &str, name: &str) -> Container {
    make_container_with(id, name, Icon::DEFAULT, SK_COLOR_BLUE)
}

pub(crate) fn make_container_with(id: &str, name: &str, icon: Icon, color: SkColor) -> Container {
    Container::new(id.to_string(), name.to_string(), icon, color)
}

/// `ExpectContainer(container, id, name, icon = kDefault,
/// color = SK_ColorBLUE)`: `ASSERT_TRUE(container)` ثم
/// `FieldsAre(id, name, icon, color)`.
pub(crate) fn expect_container(container: Option<&Container>, id: &str, name: &str) {
    expect_container_with(container, id, name, Icon::DEFAULT, SK_COLOR_BLUE);
}

pub(crate) fn expect_container_with(
    container: Option<&Container>,
    id: &str,
    name: &str,
    icon: Icon,
    color: SkColor,
) {
    let container = container.expect("ASSERT_TRUE(container)");
    assert_eq!(container.id, id);
    assert_eq!(container.name, name);
    assert_eq!(container.icon, icon);
    assert_eq!(container.background_color, color);
}

/// `SetContainersEnabled(enabled, prefs)`.
pub(crate) fn set_containers_enabled(enabled: bool, prefs: &mut PrefService) {
    prefs.set_boolean(pref_names::CONTAINERS_ENABLED, enabled);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// موضعا CHECK في containers_test_utils.h.
    #[test]
    #[should_panic(expected = "CHECK failed: deferred_referenced_container_ids_callback_")]
    fn check_deferred_referenced_callback() {
        let mut delegate = MockContainersServiceDelegate::default();
        let _ = delegate.run_deferred_referenced_container_ids_callback();
    }
    #[test]
    #[should_panic(
        expected = "CHECK failed: deferred_delete_container_storage_callbacks_.contains(id)"
    )]
    fn check_deferred_delete_callback() {
        let mut delegate = MockContainersServiceDelegate::default();
        let _ = delegate.run_deferred_delete_container_storage_callback("missing-id");
    }
}
