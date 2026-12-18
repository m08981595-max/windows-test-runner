// Copyright (c) 2026 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! Default containers list مكوّن containers — ترجمة حرفية إلى
//! Rust من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفات:
//! - `components/containers/core/browser/default_containers_list.h`
//! - `components/containers/core/browser/default_containers_list.cc`
//!
//! الأسماء المحلية (`l10n_util::GetStringUTF8(IDS_CONTAINERS_
//! DEFAULT_*_NAME)`) وألوان Nala من `ColorProvider`
//! (`kColorPrimitiveBlue60`/`Red60`/`Purple60`/`Green60`) حدود
//! ربط تصل مداخل بترتيب الأصل (عيب CONT-03)؛ غياب
//! color_provider هو `CHECK(color_provider)` في الأصل فيقابله
//! إيقاف فوري. اختبار `default_containers_list_unittest.cc`
//! منعكس بنفس البيانات والترتيب، وأجزاء `prefs_unittest.cc`
//! الخاصة بالافتراضيات هنا أيضًا.

use crate::bounds::SkColor;
use crate::mojom::{Container, Icon};

/// The default containers have fixed ids to work correctly
/// within the Sync chain. If a user renames/changes icon/color,
/// the underlying id will remain the same on all devices even if
/// the device is not Synced yet.
///
/// DO NOT CHANGE THESE IDs, only deprecate and add new ones if
/// necessary.
pub const DEFAULT_CONTAINER_IDS: [&str; 4] = [
    "0053d88e-7b26-4bfa-9175-783e1bfcba97",
    "2c2777a1-80b3-4b26-b629-ae1aefd9f272",
    "cfc3ee90-a163-4bd0-99ff-f0a472dda804",
    "f5d49086-1a5f-42b0-83fa-58682e5b8ba5",
];

/// ألوان Nala الأربع كما يطلبها الأصل بترتيب الاستعمال:
/// Blue60 للشخصي، Red60 للعمل، Purple60 للاجتماعي، Green60
/// للمدرسة. قيمها من ColorProvider حد ربط (CONT-03).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DefaultContainerColors {
    pub blue60: SkColor,
    pub red60: SkColor,
    pub purple60: SkColor,
    pub green60: SkColor,
}

/// Creates a list of default containers with localized names and
/// Nala-driven icon background colors. `names` بترتيب
/// IDS_CONTAINERS_DEFAULT_PERSONAL/WORK/SOCIAL/SCHOOL_NAME،
/// و`color_provider` غيابه `CHECK(color_provider)` الأصلي.
pub fn create_default_containers_list(
    names: [String; 4],
    color_provider: Option<DefaultContainerColors>,
) -> Vec<Container> {
    let Some(color_provider) = color_provider else {
        panic!("CHECK failed: color_provider");
    };
    let [personal, work, social, school] = names;
    let default_containers = vec![
        Container::new(
            DEFAULT_CONTAINER_IDS[0].to_string(),
            personal,
            Icon::PERSONAL,
            color_provider.blue60,
        ),
        Container::new(
            DEFAULT_CONTAINER_IDS[1].to_string(),
            work,
            Icon::WORK,
            color_provider.red60,
        ),
        Container::new(
            DEFAULT_CONTAINER_IDS[2].to_string(),
            social,
            Icon::SOCIAL,
            color_provider.purple60,
        ),
        Container::new(
            DEFAULT_CONTAINER_IDS[3].to_string(),
            school,
            Icon::SCHOOL,
            color_provider.green60,
        ),
    ];
    // DCHECK_EQ(default_containers.size(), kDefaultContainerIds.size())
    debug_assert_eq!(default_containers.len(), DEFAULT_CONTAINER_IDS.len());
    default_containers
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::bounds::Channel;
    use crate::bounds::{PrefRegistrySyncable, SK_COLOR_TRANSPARENT};
    use crate::prefs::{get_containers_from_prefs, set_containers_to_prefs};
    use crate::prefs_registration::register_profile_prefs;

    /// ألوان حدّية للاختبار: مميزة وغير شفافة كما يشترط اختبار
    /// الأصل (`EXPECT_NE(background_color, SK_ColorTRANSPARENT)`)؛
    /// قيم Nala الحقيقية حد ربط لا تُدّعى.
    pub(crate) fn default_colors() -> DefaultContainerColors {
        DefaultContainerColors {
            blue60: 0xFF00_00FF,
            red60: 0xFFFF_0000,
            purple60: 0xFF80_0080,
            green60: 0xFF00_FF00,
        }
    }

    /// الأسماء الإنجليزية من `containers_strings.grdp` خارج
    /// المكوّن؛ هنا مدخل حدّي كما تصل من l10n.
    pub(crate) fn default_names() -> [String; 4] {
        [
            "Personal".to_string(),
            "Work".to_string(),
            "Social".to_string(),
            "School".to_string(),
        ]
    }

    fn expect_default_container(container: &Container, id: &str, icon: Icon) {
        assert_eq!(container.id, id);
        assert_eq!(container.icon, icon);
        assert!(!container.name.is_empty());
        assert_ne!(container.background_color, SK_COLOR_TRANSPARENT);
    }

    /// انعكاس `CreatesDefaultContainersList`.
    #[test]
    fn creates_default_containers_list() {
        let list = create_default_containers_list(default_names(), Some(default_colors()));
        assert_eq!(list.len(), 4);
        assert_eq!(DEFAULT_CONTAINER_IDS.len(), list.len());
        expect_default_container(
            &list[0],
            "0053d88e-7b26-4bfa-9175-783e1bfcba97",
            Icon::PERSONAL,
        );
        expect_default_container(&list[1], "2c2777a1-80b3-4b26-b629-ae1aefd9f272", Icon::WORK);
        expect_default_container(
            &list[2],
            "cfc3ee90-a163-4bd0-99ff-f0a472dda804",
            Icon::SOCIAL,
        );
        expect_default_container(
            &list[3],
            "f5d49086-1a5f-42b0-83fa-58682e5b8ba5",
            Icon::SCHOOL,
        );
    }

    /// انعكاس `RegisterStoresDefaultContainers` من prefs_unittest.
    #[test]
    fn register_stores_default_containers() {
        let mut registry = PrefRegistrySyncable::new();
        register_profile_prefs(
            &mut registry,
            Channel::Unknown,
            None,
            Some(default_colors()),
            default_names(),
        );
        let prefs = registry.into_prefs();
        let containers = get_containers_from_prefs(true, &prefs);
        assert_eq!(containers.len(), 4);
        expect_default_container(&containers[0], DEFAULT_CONTAINER_IDS[0], Icon::PERSONAL);
        expect_default_container(&containers[1], DEFAULT_CONTAINER_IDS[1], Icon::WORK);
        expect_default_container(&containers[2], DEFAULT_CONTAINER_IDS[2], Icon::SOCIAL);
        expect_default_container(&containers[3], DEFAULT_CONTAINER_IDS[3], Icon::SCHOOL);
    }

    /// انعكاس `ModifyDefaultContainers` من prefs_unittest.
    #[test]
    fn modify_default_containers() {
        let mut registry = PrefRegistrySyncable::new();
        register_profile_prefs(
            &mut registry,
            Channel::Unknown,
            None,
            Some(default_colors()),
            default_names(),
        );
        let mut prefs = registry.into_prefs();
        let mut containers = get_containers_from_prefs(true, &prefs);
        assert_eq!(containers.len(), 4);
        containers.remove(0);
        set_containers_to_prefs(true, &containers, &mut prefs);
        let containers = get_containers_from_prefs(true, &prefs);
        assert_eq!(containers.len(), 3);
        expect_default_container(&containers[0], DEFAULT_CONTAINER_IDS[1], Icon::WORK);
        expect_default_container(&containers[1], DEFAULT_CONTAINER_IDS[2], Icon::SOCIAL);
        expect_default_container(&containers[2], DEFAULT_CONTAINER_IDS[3], Icon::SCHOOL);
    }

    /// `CHECK(color_provider)` في default_containers_list.cc:
    /// مستحيل في التشغيل الصحيح لأن ColorProviderManager يعيد
    /// مزودًا دائمًا بعد التهيئة؛ إيقاف فوري كما بندا 19/20.
    #[test]
    #[should_panic(expected = "CHECK failed: color_provider")]
    fn check_color_provider() {
        let _ = create_default_containers_list(default_names(), None);
    }
}
