// Copyright (c) 2023 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! ترجمة حرفية من
//! `components/permissions/permission_widevine_utils.h`
//! و`.cc` في brave-core 1.104.1، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b`.

use crate::bounds::{PermissionRequest, RequestType};

/// يقابل `HasWidevinePermissionRequest`.
#[allow(clippy::needless_bool)] // بنية الأصل حرفيًا
pub fn has_widevine_permission_request(requests: &[PermissionRequest]) -> bool {
    // When widevine permission is requested, |requests| only
    // includes Widevine permission because it is not a
    // candidate for grouping.
    if requests.len() == 1 && requests[0].request_type() == RequestType::KWidevine {
        return true;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bounds::{ContentSettingsType, Gurl};

    fn request(t: RequestType) -> PermissionRequest {
        PermissionRequest::new(
            false,
            t,
            Gurl::new("https://example.com"),
            ContentSettingsType::DEFAULT,
        )
    }

    #[test]
    fn single_widevine_only() {
        assert!(has_widevine_permission_request(&[request(
            RequestType::KWidevine
        )]));
        assert!(!has_widevine_permission_request(&[]));
        assert!(!has_widevine_permission_request(&[request(
            RequestType::KOther
        )]));
        assert!(!has_widevine_permission_request(&[
            request(RequestType::KWidevine),
            request(RequestType::KOther)
        ]));
    }
}
