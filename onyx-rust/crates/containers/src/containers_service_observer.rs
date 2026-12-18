// Copyright (c) 2026 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! Containers service observer مكوّن containers — ترجمة حرفية
//! إلى Rust من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)، الملف
//! `components/containers/core/browser/containers_service_observer.h`.
//! `base::CheckedObserver` حد ربط Chromium (عيب CONT-01)؛
//! التطبيق الافتراضي الفارغ كما الأصل. لا اختبار أصلي لهذه
//! الوحدة؛ تُختبر عبر `containers_service_unittest.cc`.

/// Observes `ContainersService` for changes to the user-editable
/// containers list (backed by prefs).
pub trait ContainersServiceObserver {
    /// Called when the synced containers list pref changes.
    fn on_containers_list_changed(&mut self) {}
}
