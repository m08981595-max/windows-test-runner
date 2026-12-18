// Copyright (c) 2021 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! ترجمة حرفية من
//! `components/permissions/permission_origin_lifetime_monitor.h`
//! في brave-core 1.104.1، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b`.
//! الأصل واجهة مجردة بدالتين؛ التنفيذ الفعلي (مراقبة
//! أقسام التخزين) خارج هذا المكوّن في الأصل نفسه.

use crate::bounds::Gurl;

/// Helper to support an origin-based permission lifetime
/// logic.
/// يقابل `permissions::PermissionOriginLifetimeMonitor`.
pub trait PermissionOriginLifetimeMonitor {
    /// Set a callback to call when a permission origin is
    /// destroyed. Callback will receive a string returned
    /// by `SubscribeToPermissionOriginDestruction`.
    fn set_on_permission_origin_destroyed_callback(&mut self, callback: Box<dyn FnMut(&str)>);

    /// Subscribe to a permission origin destruction.
    /// Returns an ephemeral storage domain or an empty
    /// string if a storage partition for
    /// `requesting_origin` doesn't exist. Returned string
    /// will be used in a callback.
    fn subscribe_to_permission_origin_destruction(&mut self, requesting_origin: &Gurl) -> String;
}
