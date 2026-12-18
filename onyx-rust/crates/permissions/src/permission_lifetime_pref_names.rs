// Copyright (c) 2021 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! ترجمة حرفية من
//! `components/permissions/permission_lifetime_pref_names.h`
//! في brave-core 1.104.1، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b`.
//! الأصل `permissions::prefs` بثابتين.

/// General pref for all permission lifetime logic.
/// يقابل `kPermissionLifetimeRoot`.
pub const K_PERMISSION_LIFETIME_ROOT: &str = "permission_lifetime";
/// Expiration pref to store currently expiring permissions.
/// يقابل `kPermissionLifetimeExpirations`.
pub const K_PERMISSION_LIFETIME_EXPIRATIONS: &str = "permission_lifetime.expirations";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pref_names_literal() {
        assert_eq!(K_PERMISSION_LIFETIME_ROOT, "permission_lifetime");
        assert_eq!(
            K_PERMISSION_LIFETIME_EXPIRATIONS,
            "permission_lifetime.expirations"
        );
    }
}
