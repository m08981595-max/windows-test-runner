// Copyright (c) 2020 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at http://mozilla.org/MPL/2.0/.

//! ترجمة حرفية من
//! `components/content_settings/core/browser/brave_global_value_map.{h,cc}`
//! (commit `94b90e57081f23ad4fed2e803cd5f06a5708a85b`).
//! الأساس `GlobalValueMap` حدّ Chromium في `bounds`؛ لا مواضع
//! إيقاف فوري في الملف الأصلي.

use crate::bounds::{ContentSettingsType, GlobalValueMap, PermissionSetting, Rule};
use crate::brave_content_settings_utils::is_shields_content_settings_type;

#[derive(Clone, Debug, Default)]
pub struct BraveGlobalValueMap {
    base: GlobalValueMap,
}

impl BraveGlobalValueMap {
    pub fn new() -> Self {
        BraveGlobalValueMap {
            base: GlobalValueMap::new(),
        }
    }
    /// وصول للأساس الحدّي لزرع القواعد في الاختبارات والربط لاحقًا.
    pub fn base_mut(&mut self) -> &mut GlobalValueMap {
        &mut self.base
    }
    /// Returns nullptr to indicate the RuleIterator is empty.
    pub fn get_rule_iterator(&self, content_type: ContentSettingsType) -> Option<Vec<Rule>> {
        if is_shields_content_settings_type(content_type) {
            return None;
        }
        self.base.get_rule_iterator(content_type)
    }
    pub fn set_permission_setting(
        &mut self,
        content_type: ContentSettingsType,
        setting: Option<PermissionSetting>,
    ) {
        self.base.set_permission_setting(content_type, setting)
    }
    pub fn get_permission_setting(
        &self,
        content_type: ContentSettingsType,
    ) -> Option<PermissionSetting> {
        self.base.get_permission_setting(content_type)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bounds::{
        content_setting_to_value, ContentSetting, ContentSettingsPattern, RuleMetaData,
    };

    #[test]
    fn shields_types_have_no_rule_iterator() {
        let mut map = BraveGlobalValueMap::new();
        let rule = Rule::new(
            ContentSettingsPattern::wildcard(),
            ContentSettingsPattern::wildcard(),
            content_setting_to_value(ContentSetting::Allow),
            RuleMetaData::default(),
        );
        map.base_mut()
            .set_rule(ContentSettingsType::BraveShields, rule.clone());
        map.base_mut().set_rule(ContentSettingsType::Cookies, rule);
        assert_eq!(
            map.get_rule_iterator(ContentSettingsType::BraveShields),
            None
        );
        assert_eq!(
            map.get_rule_iterator(ContentSettingsType::Cookies)
                .map(|rules| rules.len()),
            Some(1)
        );
    }

    #[test]
    fn permission_setting_delegates_to_base() {
        let mut map = BraveGlobalValueMap::new();
        assert_eq!(
            map.get_permission_setting(ContentSettingsType::Cookies),
            None
        );
        map.set_permission_setting(
            ContentSettingsType::Cookies,
            Some(PermissionSetting {
                setting: ContentSetting::Block,
            }),
        );
        assert_eq!(
            map.get_permission_setting(ContentSettingsType::Cookies),
            Some(PermissionSetting {
                setting: ContentSetting::Block
            })
        );
        map.set_permission_setting(ContentSettingsType::Cookies, None);
        assert_eq!(
            map.get_permission_setting(ContentSettingsType::Cookies),
            None
        );
    }
}
