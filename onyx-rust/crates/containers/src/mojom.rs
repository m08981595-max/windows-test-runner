// Copyright (c) 2025 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! قيم mojom مكوّن containers — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)، الملف
//! `components/containers/core/mojom/containers.mojom`
//! (`containers.mojom`) بقيمه وترتيبه. نقل mojo نفسه (تسلسل
//! وواجهات `ContainersSettingsHandler`/`ContainersSettingsUI`
//! عبر pending_remote/callbacks) حد ربط لم يُترجم (عيب CONT-02)؛
//! قرارات المعالج في `containers_settings_handler` ترجع القيم
//! التي كانت تمررها الـcallbacks. لا اختبار أصلي لهذه الوحدة؛
//! تُختبر عبر prefs/settings_handler.

use crate::bounds::SkColor;

/// `enum Icon`: Represents the icons that can be used for
/// containers... IMPORTANT: The values of these icons are stored
/// in preferences, so they should not be changed or reordered.
/// If a new icon is added, it should be appended to the end of
/// the enum. When removing an icon, it should be suffixed with
/// "_DEPRECATED" to maintain compatibility with existing
/// preferences.
///
/// غلاف `i32` لا enum مغلق لأن الأصل يحوّل من الـprefs بـ
/// `static_cast<mojom::Icon>(*icon)` فيحمل قيمًا خارج النطاق
/// يرفضها التحقق لاحقًا (`kMinValue`/`kMaxValue` المولّدان).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Icon(pub i32);

impl Icon {
    pub const PERSONAL: Icon = Icon(0);
    pub const WORK: Icon = Icon(1);
    pub const SHOPPING: Icon = Icon(2);
    pub const SOCIAL: Icon = Icon(3);
    pub const EVENTS: Icon = Icon(4);
    pub const BANKING: Icon = Icon(5);
    pub const STAR: Icon = Icon(6);
    pub const TRAVEL: Icon = Icon(7);
    pub const SCHOOL: Icon = Icon(8);
    pub const PRIVATE: Icon = Icon(9);
    pub const MESSAGING: Icon = Icon(10);
    /// `kDefault = kPersonal`: Default icon used when no specific
    /// icon is set.
    pub const DEFAULT: Icon = Icon::PERSONAL;
    /// `kMinValue` المولّد من mojom.
    pub const MIN_VALUE: Icon = Icon::PERSONAL;
    /// `kMaxValue` المولّد من mojom.
    pub const MAX_VALUE: Icon = Icon::MESSAGING;
}

/// `struct Container`: Represents a container that holds a
/// separate browsing context/identity... بحقوله بترتيبها:
/// `id` و`name` و`icon` و`background_color`
/// (`skia.mojom.SkColor`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Container {
    /// Unique identifier for the container.
    pub id: String,
    /// User-friendly name for the container.
    pub name: String,
    /// User-friendly icon for the container.
    pub icon: Icon,
    /// Background color for the container icon.
    pub background_color: SkColor,
}

impl Container {
    /// `mojom::Container::New(id, name, icon, background_color)`.
    pub fn new(id: String, name: String, icon: Icon, background_color: SkColor) -> Self {
        Self {
            id,
            name,
            icon,
            background_color,
        }
    }
}

/// `union NewTabTarget`: Where blank new tabs (Ctrl+T, the
/// new-tab button) open. A null NewTabTarget means no container
/// (the default). غياب الهدف `Option<NewTabTarget>` في مواضع
/// الاستعمال كما `NewTabTargetPtr` الفارغ في الأصل.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NewTabTarget {
    /// Open new tabs in the container with this id.
    ContainerId(String),
    /// Each new tab gets a fresh temporary container. The value
    /// is ignored.
    TemporaryContainer(bool),
    /// The new-tab button shows the container menu instead of
    /// opening a tab. Keyboard shortcuts open a plain tab in this
    /// mode. The value is ignored.
    AskEachTime(bool),
}

impl NewTabTarget {
    pub fn is_container_id(&self) -> bool {
        matches!(self, NewTabTarget::ContainerId(_))
    }
    pub fn is_temporary_container(&self) -> bool {
        matches!(self, NewTabTarget::TemporaryContainer(_))
    }
    pub fn is_ask_each_time(&self) -> bool {
        matches!(self, NewTabTarget::AskEachTime(_))
    }
    /// `get_container_id()` بلا إيقاف: مولّد mojom في الأصل
    /// يفحص الوسم، والمكوّن لا يستدعيه إلا بعد `is_container_id`
    /// فلا موضع إيقاف أصلي داخل المكوّن يُنسخ هنا.
    pub fn container_id(&self) -> Option<&str> {
        match self {
            NewTabTarget::ContainerId(id) => Some(id),
            _ => None,
        }
    }
}

/// `enum ContainerOperationError`: Represents an error that
/// occurred during a container CRUD operation. بقيمه بترتيبها
/// بدءًا من 1.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum ContainerOperationError {
    /// The container ID is set, but the operation expects it to
    /// be empty.
    IdShouldBeEmpty = 1,
    /// The container ID is not set, but the operation expects it
    /// to be non-empty.
    IdShouldBeSet = 2,
    /// The container name is invalid.
    InvalidName = 3,
    /// The container icon is invalid.
    InvalidIcon = 4,
    /// The container background color is invalid.
    InvalidBackgroundColor = 5,
    /// The container was not found.
    NotFound = 6,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mojom_values() {
        assert_eq!(Icon::PERSONAL.0, 0);
        assert_eq!(Icon::WORK.0, 1);
        assert_eq!(Icon::SHOPPING.0, 2);
        assert_eq!(Icon::SOCIAL.0, 3);
        assert_eq!(Icon::EVENTS.0, 4);
        assert_eq!(Icon::BANKING.0, 5);
        assert_eq!(Icon::STAR.0, 6);
        assert_eq!(Icon::TRAVEL.0, 7);
        assert_eq!(Icon::SCHOOL.0, 8);
        assert_eq!(Icon::PRIVATE.0, 9);
        assert_eq!(Icon::MESSAGING.0, 10);
        assert_eq!(Icon::DEFAULT, Icon::PERSONAL);
        assert_eq!(ContainerOperationError::IdShouldBeEmpty as i32, 1);
        assert_eq!(ContainerOperationError::IdShouldBeSet as i32, 2);
        assert_eq!(ContainerOperationError::InvalidName as i32, 3);
        assert_eq!(ContainerOperationError::InvalidIcon as i32, 4);
        assert_eq!(ContainerOperationError::InvalidBackgroundColor as i32, 5);
        assert_eq!(ContainerOperationError::NotFound as i32, 6);
    }
}
