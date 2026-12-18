// Copyright (c) 2024 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! Buildflags خاصة بـWeb Discovery — ترجمة حرفية إلى Rust
//! من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1):
//! - `components/web_discovery/buildflags/buildflags.gni`
//!   بتعريفي `declare_args()` وترتيبهما حرفيًا.
//!
//! لا اختبار أصلي لهذه الوحدة؛ اختبارات أسفل الملف من
//! عندنا على شرطي المنصة والعلامة.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - متغيرات GN (`is_win`/`is_mac`/`is_linux`/`is_android`)
//!   و`is_brave_origin_branded` من
//!   `components/brave_origin/buildflags/buildflags.gni`
//!   و`enable_extensions` من
//!   `//extensions/buildflags/buildflags.gni` (Chromium،
//!   ليست في اللقطة) مداخل عند حد الربط؛ المترجم هو
//!   التعبيران المنطقيان كما في الأصل.

/// يقابل `enable_web_discovery_native =
/// (is_win || is_mac || is_linux || is_android) &&
/// !is_brave_origin_branded`.
pub const fn enable_web_discovery_native(
    is_win: bool,
    is_mac: bool,
    is_linux: bool,
    is_android: bool,
    is_brave_origin_branded: bool,
) -> bool {
    (is_win || is_mac || is_linux || is_android) && !is_brave_origin_branded
}

/// يقابل `enable_web_discovery = (enable_web_discovery_native
/// || enable_extensions) && !is_brave_origin_branded`.
pub const fn enable_web_discovery(
    enable_web_discovery_native: bool,
    enable_extensions: bool,
    is_brave_origin_branded: bool,
) -> bool {
    (enable_web_discovery_native || enable_extensions) && !is_brave_origin_branded
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_platforms_and_branding() {
        assert!(enable_web_discovery_native(
            true, false, false, false, false
        ));
        assert!(enable_web_discovery_native(
            false, true, false, false, false
        ));
        assert!(enable_web_discovery_native(
            false, false, true, false, false
        ));
        assert!(enable_web_discovery_native(
            false, false, false, true, false
        ));
        assert!(!enable_web_discovery_native(
            false, false, false, false, false
        ));
        assert!(!enable_web_discovery_native(
            true, false, false, false, true
        ));
    }

    #[test]
    fn discovery_via_native_or_extensions() {
        assert!(enable_web_discovery(true, false, false));
        assert!(enable_web_discovery(false, true, false));
        assert!(!enable_web_discovery(false, false, false));
        assert!(!enable_web_discovery(true, true, true));
    }
}
