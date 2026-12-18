// Copyright (c) 2024 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at http://mozilla.org/MPL/2.0/.

//! ترجمة حرفية من
//! `components/content_settings/core/browser/remote_list_provider.{h,cc}`
//! (commit `94b90e57081f23ad4fed2e803cd5f06a5708a85b`).
//!
//! خدمة `webcompat::WebcompatExceptionsService` حدّ خارجي: غيابها
//! (`GetInstance() == nullptr`) مدخل صريح `None`، وأنماطها لكل نوع
//! تُمرَّر كما هي. بندا 19/20: `DCHECK(CalledOnValidThread())`
//! يقابله `debug_assert!`؛ و`pattern_vector_.at(pattern_index_)`
//! في `Next()` يرمي `std::out_of_range` في الأصل عند التجاوز —
//! يقابله `panic!` صريح باختبار `should_panic`، لا قيمة افتراضية.

use std::collections::BTreeMap;

use crate::bounds::{
    content_setting_to_value, ContentSetting, ContentSettingConstraints, ContentSettingsPattern,
    ContentSettingsType, Gurl, Rule, RuleMetaData, Value,
};

/// يقابل `RemoteListIterator` المجهول في الأصل.
#[derive(Clone, Debug)]
pub struct RemoteListIterator {
    pattern_vector: Vec<ContentSettingsPattern>,
    pattern_index: usize,
    count: usize,
}

impl RemoteListIterator {
    pub fn new(pattern_vector: Vec<ContentSettingsPattern>) -> Self {
        let count = pattern_vector.len();
        RemoteListIterator {
            pattern_vector,
            pattern_index: 0,
            count,
        }
    }
    pub fn has_next(&self) -> bool {
        self.pattern_index < self.count
    }
    pub fn next(&mut self) -> Rule {
        // pattern_vector_.at(pattern_index_) — out_of_range في الأصل.
        let pattern = match self.pattern_vector.get(self.pattern_index) {
            Some(pattern) => pattern.clone(),
            None => panic!("std::out_of_range: pattern_vector_.at(pattern_index_)"),
        };
        self.pattern_index += 1;
        Rule::new(
            pattern,
            ContentSettingsPattern::wildcard(),
            content_setting_to_value(ContentSetting::Allow),
            RuleMetaData::default(),
        )
    }
}

/// RemoteListProvider provides webcompat exceptions rules from the remote list
/// to the HostContentSettingsMap. This allows remote rules to be overridden
/// by user-defined rules.
#[derive(Clone, Debug, Default)]
pub struct RemoteListProvider {
    /// `None` يقابل غياب خدمة الاستثناءات؛ `Some` أنماطها لكل نوع.
    patterns_by_type: Option<BTreeMap<ContentSettingsType, Vec<ContentSettingsPattern>>>,
    /// يقابل `CalledOnValidThread()` من `ObservableProvider`.
    called_on_valid_thread: bool,
    /// يقابل إزالة المراقبين في `RemoveAllObservers()`.
    observers_removed: bool,
}

impl RemoteListProvider {
    pub fn new(
        patterns_by_type: Option<BTreeMap<ContentSettingsType, Vec<ContentSettingsPattern>>>,
    ) -> Self {
        RemoteListProvider {
            patterns_by_type,
            called_on_valid_thread: true,
            observers_removed: false,
        }
    }
    pub fn set_called_on_valid_thread(&mut self, valid: bool) {
        self.called_on_valid_thread = valid;
    }
    pub fn observers_removed(&self) -> bool {
        self.observers_removed
    }
    pub fn get_rule_iterator(
        &self,
        content_type: ContentSettingsType,
        _off_the_record: bool,
    ) -> Option<RemoteListIterator> {
        let svc = self.patterns_by_type.as_ref()?;
        let pattern_vector = svc.get(&content_type).cloned().unwrap_or_default();
        Some(RemoteListIterator::new(pattern_vector))
    }
    pub fn get_rule(
        &self,
        primary_url: &Gurl,
        _secondary_url: &Gurl,
        content_type: ContentSettingsType,
        _off_the_record: bool,
    ) -> Option<Rule> {
        let svc = self.patterns_by_type.as_ref()?;
        let pattern_vector = svc.get(&content_type).cloned().unwrap_or_default();
        for pattern in pattern_vector {
            if pattern.matches(primary_url) {
                return Some(Rule::new(
                    pattern,
                    ContentSettingsPattern::wildcard(),
                    content_setting_to_value(ContentSetting::Allow),
                    RuleMetaData::default(),
                ));
            }
        }
        None
    }
    pub fn set_website_setting(
        &mut self,
        _primary_pattern: &ContentSettingsPattern,
        _secondary_pattern: &ContentSettingsPattern,
        _content_type: ContentSettingsType,
        _value: &Value,
        _constraints: &ContentSettingConstraints,
    ) -> bool {
        // RemoteListProvider is read-only.
        false
    }
    pub fn clear_all_content_settings_rules(&mut self, _content_type: ContentSettingsType) {
        // RemoteListProvider is read-only.
    }
    pub fn shutdown_on_ui_thread(&mut self) {
        debug_assert!(self.called_on_valid_thread);
        self.observers_removed = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn provider_with_patterns() -> RemoteListProvider {
        let mut map = BTreeMap::new();
        map.insert(
            ContentSettingsType::BraveWebcompatCanvas,
            vec![
                ContentSettingsPattern::from_string("*://example.com/*"),
                ContentSettingsPattern::from_string("*://brave.com/*"),
            ],
        );
        RemoteListProvider::new(Some(map))
    }

    #[test]
    fn no_service_means_no_iterator_no_rule() {
        let provider = RemoteListProvider::new(None);
        assert!(provider
            .get_rule_iterator(ContentSettingsType::BraveWebcompatCanvas, false)
            .is_none());
        assert!(provider
            .get_rule(
                &Gurl::new("https://example.com/"),
                &Gurl::empty_gurl(),
                ContentSettingsType::BraveWebcompatCanvas,
                false,
            )
            .is_none());
    }

    #[test]
    fn iterator_yields_allow_rules_in_order() {
        let provider = provider_with_patterns();
        let mut iterator = provider
            .get_rule_iterator(ContentSettingsType::BraveWebcompatCanvas, true)
            .unwrap();
        assert!(iterator.has_next());
        let first = iterator.next();
        assert_eq!(first.primary_pattern.to_string(), "example.com");
        assert_eq!(first.secondary_pattern, ContentSettingsPattern::wildcard());
        assert_eq!(first.value, content_setting_to_value(ContentSetting::Allow));
        assert!(iterator.has_next());
        assert_eq!(iterator.next().primary_pattern.to_string(), "brave.com");
        assert!(!iterator.has_next());
    }

    #[test]
    fn get_rule_first_match_only() {
        let provider = provider_with_patterns();
        let rule = provider
            .get_rule(
                &Gurl::new("https://brave.com/path"),
                &Gurl::new("https://other.example/"),
                ContentSettingsType::BraveWebcompatCanvas,
                false,
            )
            .unwrap();
        assert_eq!(rule.primary_pattern.to_string(), "brave.com");
        assert!(provider
            .get_rule(
                &Gurl::new("https://unrelated.example/"),
                &Gurl::empty_gurl(),
                ContentSettingsType::BraveWebcompatCanvas,
                false,
            )
            .is_none());
    }

    #[test]
    fn read_only_provider() {
        let mut provider = provider_with_patterns();
        assert!(!provider.set_website_setting(
            &ContentSettingsPattern::wildcard(),
            &ContentSettingsPattern::wildcard(),
            ContentSettingsType::BraveWebcompatCanvas,
            &content_setting_to_value(ContentSetting::Block),
            &ContentSettingConstraints::default(),
        ));
        provider.clear_all_content_settings_rules(ContentSettingsType::BraveWebcompatCanvas);
        provider.shutdown_on_ui_thread();
        assert!(provider.observers_removed());
    }

    // بند 19/20: pattern_vector_.at() في remote_list_provider.cc:35.
    #[test]
    #[should_panic(expected = "std::out_of_range: pattern_vector_.at(pattern_index_)")]
    fn iterator_next_past_end_panics() {
        let mut iterator = RemoteListIterator::new(vec![]);
        let _ = iterator.next();
    }
}
