// Copyright (c) 2026 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! Container specifier مكوّن containers — ترجمة حرفية إلى Rust
//! من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)، الملف
//! `components/containers/core/browser/container_specifier.h`.
//! لا اختبار أصلي لهذه الوحدة.

/// Strong alias for container id (`base::StrongAlias<...,
/// std::string>`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContainerId(pub String);

impl ContainerId {
    pub fn value(&self) -> &str {
        &self.0
    }
}

/// Strong alias for container name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContainerName(pub String);

impl ContainerName {
    pub fn value(&self) -> &str {
        &self.0
    }
}

/// A variant of container id or name used to represent a
/// container (`std::variant<std::monostate, ContainerId,
/// ContainerName>` بترتيبه؛ `Monostate` هي القيمة الافتراضية
/// `ContainerSpecifier{}`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum ContainerSpecifier {
    #[default]
    Monostate,
    Id(ContainerId),
    Name(ContainerName),
}
