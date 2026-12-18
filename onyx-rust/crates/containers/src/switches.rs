// Copyright (c) 2026 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! Switches مكوّن containers — ترجمة حرفية إلى Rust من brave-core
//! (MPL 2.0)، commit `94b90e57081f23ad4fed2e803cd5f06a5708a85b`
//! (1.104.1)، الملف `components/containers/core/common/switches.h`
//! (`containers::switches`). لا اختبار أصلي لهذه الوحدة؛ تُختبر
//! عبر `command_line_container_unittest.cc`.

/// `kContainer`: Specifies the container to use for the tabs
/// passed on the command line. On its own it resolves an existing
/// container by name; with `kTemporaryContainer` it names the
/// temporary container instead.
pub const CONTAINER: &str = "container";

/// `kTemporaryContainer`: Opens the tabs passed on the command
/// line in a temporary container.
pub const TEMPORARY_CONTAINER: &str = "temporary-container";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn switch_values() {
        assert_eq!(CONTAINER, "container");
        assert_eq!(TEMPORARY_CONTAINER, "temporary-container");
    }
}
