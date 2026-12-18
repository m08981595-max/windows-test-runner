// Copyright (c) 2021 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! ترجمة حرفية من
//! `components/permissions/permission_lifetime_options.h`
//! و`.cc` في brave-core 1.104.1، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b`.
//! الأصل بنية واحدة بمنشئ وناسخ/ناقل افتراضيين؛
//! `std::u16string` يقابلها `Vec<u16>` و`base::TimeDelta`
//! عند حد [`crate::bounds`].

use crate::bounds::TimeDelta;

/// يقابل `permissions::PermissionLifetimeOption`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PermissionLifetimeOption {
    /// Text visible to the user.
    pub label: Vec<u16>,
    /// If not set, lifetime will not be controlled (i.e.
    /// permanent). If set to `base::TimeDelta()`,
    /// permission should be alive until eTLD+1 is closed.
    pub lifetime: Option<TimeDelta>,
}

impl PermissionLifetimeOption {
    pub fn new(label: Vec<u16>, lifetime: Option<TimeDelta>) -> Self {
        PermissionLifetimeOption { label, lifetime }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn option_holds_label_and_lifetime() {
        let forever = PermissionLifetimeOption::new("Forever".encode_utf16().collect(), None);
        assert_eq!(forever.lifetime, None);
        let until_close = PermissionLifetimeOption::new(Vec::new(), Some(TimeDelta::ZERO));
        assert_eq!(until_close.lifetime, Some(TimeDelta::ZERO));
        assert_eq!(until_close.clone(), until_close);
    }
}
