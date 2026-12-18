// Copyright (c) 2026 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! Prefs registration مكوّن containers — ترجمة حرفية إلى Rust
//! من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفات:
//! - `components/containers/core/browser/prefs_registration.h`
//! - `components/containers/core/browser/prefs_registration.cc`
//!
//! `base::GetFieldTrialParamByFeatureAsBool(features::kContainers,
//! "enabled_by_default", enabled_by_default)` حد ربط يصل
//! `Option<bool>` (عيب CONT-01): `None` يعني غياب التجاوز
//! فيُستعمل الافتراضي المشتق من القناة. أسماء/ألوان
//! الافتراضيات حدود `default_containers_list`. اختبارات
//! التسجيل من `prefs_unittest.cc` منعكسة بنفس البيانات
//! والترتيب. لا CHECK في هذه الوحدة كما الأصل.

use crate::bounds::{Channel, PrefRegistrySyncable};
use crate::default_containers_list::{create_default_containers_list, DefaultContainerColors};
use crate::pref_names;
use crate::prefs::convert_containers_to_list_value;

fn get_containers_enabled_pref_default(channel: Channel, finch_override: Option<bool>) -> bool {
    let enabled_by_default = channel != Channel::Stable;
    finch_override.unwrap_or(enabled_by_default)
}

/// Registers container-related preferences with the profile's
/// preference system. `channel` افتراضيه في الأصل
/// `version_info::Channel::UNKNOWN`.
pub fn register_profile_prefs(
    registry: &mut PrefRegistrySyncable,
    channel: Channel,
    finch_enabled_by_default: Option<bool>,
    color_provider: Option<DefaultContainerColors>,
    default_names: [String; 4],
) {
    registry.register_boolean_pref(
        pref_names::CONTAINERS_ENABLED,
        get_containers_enabled_pref_default(channel, finch_enabled_by_default),
    );
    registry.register_list_pref(
        pref_names::CONTAINERS_LIST,
        convert_containers_to_list_value(&create_default_containers_list(
            default_names,
            color_provider,
        )),
        true,
    );
    registry.register_dictionary_pref(pref_names::LOCALLY_USED_CONTAINERS);
    registry.register_dictionary_pref(pref_names::NEW_TAB_TARGET);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bounds::PrefRegistrationKind;
    use crate::default_containers_list::tests::{default_colors, default_names};

    fn registered(channel: Channel, finch: Option<bool>) -> PrefRegistrySyncable {
        let mut registry = PrefRegistrySyncable::new();
        register_profile_prefs(
            &mut registry,
            channel,
            finch,
            Some(default_colors()),
            default_names(),
        );
        registry
    }

    /// ترتيب التسجيل وعلم SYNCABLE_PREF كما الأصل.
    #[test]
    fn registration_order() {
        let registry = registered(Channel::Unknown, None);
        let names: Vec<(&str, PrefRegistrationKind, bool)> = registry
            .registrations()
            .iter()
            .map(|r| (r.name.as_str(), r.kind, r.syncable))
            .collect();
        assert_eq!(
            names,
            vec![
                (
                    "brave.containers.enabled",
                    PrefRegistrationKind::Boolean,
                    false
                ),
                ("brave.containers.list", PrefRegistrationKind::List, true),
                (
                    "brave.containers.used",
                    PrefRegistrationKind::Dictionary,
                    false
                ),
                (
                    "brave.containers.new_tab_target",
                    PrefRegistrationKind::Dictionary,
                    false
                ),
            ]
        );
    }

    /// انعكاس `ContainersEnabledDefaultsToTrue`.
    #[test]
    fn containers_enabled_defaults_to_true() {
        let registry = registered(Channel::Unknown, None);
        let mut prefs = registry.into_prefs();
        assert!(prefs.get_boolean(pref_names::CONTAINERS_ENABLED));
        prefs.set_boolean(pref_names::CONTAINERS_ENABLED, false);
        assert!(!prefs.get_boolean(pref_names::CONTAINERS_ENABLED));
    }

    /// انعكاس `ContainersEnabledDefaultsToFalseOnStable`.
    #[test]
    fn containers_enabled_defaults_to_false_on_stable() {
        let registry = registered(Channel::Stable, None);
        assert!(!registry.prefs().get_boolean(pref_names::CONTAINERS_ENABLED));
    }

    /// انعكاس `ContainersEnabledPrefDefaultFinchOverride`
    /// (`enabled_by_default=true` على STABLE).
    #[test]
    fn containers_enabled_pref_default_finch_override() {
        let registry = registered(Channel::Stable, Some(true));
        assert!(registry.prefs().get_boolean(pref_names::CONTAINERS_ENABLED));
    }

    /// انعكاس `ContainersEnabledPrefDefaultFinchOverrideOnUnknown`
    /// (`enabled_by_default=false` على UNKNOWN).
    #[test]
    fn containers_enabled_pref_default_finch_override_on_unknown() {
        let registry = registered(Channel::Unknown, Some(false));
        assert!(!registry.prefs().get_boolean(pref_names::CONTAINERS_ENABLED));
    }
}
