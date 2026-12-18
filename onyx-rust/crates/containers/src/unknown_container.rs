// Copyright (c) 2026 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! Unknown container مكوّن containers — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفات:
//! - `components/containers/core/browser/unknown_container.h`
//! - `components/containers/core/browser/unknown_container.cc`
//!
//! لا اختبار أصلي مستقل؛ يُختبر عبر
//! `containers_service_unittest.cc`
//! (`MarkContainerUsed_PersistsUnknownWhenNotSynced`). لا CHECK
//! في هذه الوحدة كما الأصل.

use crate::bounds::{sk_color_set_rgb, SkColor};
use crate::mojom::{Container, Icon};

/// Background color to represent an unknown container
/// (`SkColorSetRGB(0xb7, 0x4d, 0x49)`).
pub const UNKNOWN_CONTAINER_BACKGROUND_COLOR: SkColor = sk_color_set_rgb(0xb7, 0x4d, 0x49);

/// Builds an "unknown" Container for the given `container_id`.
/// The unknown container is a placeholder for a container that
/// is not present in the synced and locally used lists. This
/// exists to handle unknown containers gracefully at runtime.
pub fn create_unknown_container(container_id: &str) -> Container {
    // Use first 8 characters of the container ID as the name.
    // الأصل `substr(0, 8)` على بايتات؛ المعرفات ASCII عمليًا
    // (UUID أو t-UUID) فتتطابق، وعند قطع حرف متعدد البايتات
    // يُستعمل فقدان UTF-8 بدل بايتات فاسدة (عيب CONT-05).
    let byte_len = container_id.len().min(8);
    let name = match container_id.get(..byte_len) {
        Some(prefix) => prefix.to_string(),
        None => String::from_utf8_lossy(container_id.as_bytes().get(..byte_len).unwrap_or(&[]))
            .into_owned(),
    };
    Container::new(
        container_id.to_string(),
        name,
        Icon::DEFAULT,
        UNKNOWN_CONTAINER_BACKGROUND_COLOR,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_container_values() {
        let container = create_unknown_container("unknown-id");
        assert_eq!(container.id, "unknown-id");
        assert_eq!(container.name, "unknown-");
        assert_eq!(container.icon, Icon::DEFAULT);
        assert_eq!(container.background_color, 0xFFB7_4D49);
        assert_eq!(create_unknown_container("abc").name, "abc");
        assert_eq!(create_unknown_container("").name, "");
    }
}
