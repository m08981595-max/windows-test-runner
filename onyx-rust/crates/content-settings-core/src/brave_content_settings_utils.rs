// Copyright (c) 2020 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at http://mozilla.org/MPL/2.0/.

//! ترجمة حرفية من
//! `components/content_settings/core/browser/brave_content_settings_utils.{h,cc}`
//! واختبارها `brave_content_settings_utils_unittest.cc`
//! (commit `94b90e57081f23ad4fed2e803cd5f06a5708a85b`).
//!
//! بندا 19/20: `CHECK(name)` في `GetShieldsContentTypeName` إيقاف
//! فوري كما الأصل — الفرع مستحيل الحدوث لمن يمرّر نوعًا من مجموعة
//! Shields لأن كل نوع فيها له اسم في الخريطة (تحقق ثابت أدناه)،
//! ووقوعه خطأ برمجة لا خطأ تشغيل عادي؛ يقابله `panic!` باختبار
//! `should_panic`. `DCHECK(!pattern.GetHost().empty())` يقابله
//! `debug_assert!` فقط.

use crate::bounds::{
    ContentSettingsPattern, ContentSettingsType, DictValue, Gurl, SchemeType, SessionModel,
};
use crate::brave_shield_constants::{
    K_SHIELDS_CONTENT_SETTINGS_TYPES, K_SHIELDS_CONTENT_TYPE_NAMES,
};

fn can_pattern_be_converted_to_wildcard_scheme_and_port(pattern: &ContentSettingsPattern) -> bool {
    // 1. Wildcard is already in the desired state.
    // 2. Our firstParty placeholder shouldn't be converted.
    // 3. Patterns that have file:// scheme.
    // 4. We only want to convert patterns that have a specific host, so something
    // like "http://*:80/*" should be left alone.
    if *pattern == ContentSettingsPattern::wildcard()
        || *pattern == ContentSettingsPattern::from_string("https://firstParty/*")
        || *pattern.get_scheme_type() == SchemeType::File
        || pattern.matches_all_hosts()
        || pattern.get_host().is_empty()
    {
        return false;
    }
    // Check for the case when the scheme is wildcard, but the port isn't.
    if *pattern.get_scheme_type() == SchemeType::Wildcard {
        let check_for_port_url = Gurl::new(&format!("http://{}", pattern.to_string()));
        return check_for_port_url.has_port();
    }
    let url = Gurl::new(&pattern.to_string());
    if !url.is_valid() || url.is_empty() || !url.has_host() {
        return false;
    }
    if url.has_scheme() {
        return !ContentSettingsPattern::is_non_wildcard_domain_non_port_scheme(url.scheme());
    }
    url.has_port()
}

pub fn get_shields_content_settings_types() -> &'static [ContentSettingsType; 9] {
    &K_SHIELDS_CONTENT_SETTINGS_TYPES
}

pub fn get_shields_content_type_name(content_type: ContentSettingsType) -> &'static str {
    let name = if is_shields_content_settings_type(content_type) {
        K_SHIELDS_CONTENT_TYPE_NAMES
            .iter()
            .find(|(t, _)| *t == content_type)
            .map(|(_, name)| *name)
    } else {
        None
    };
    // CHECK(name) << "Content type isn't a shield content type."
    match name {
        Some(name) => name,
        None => panic!("CHECK failed: name. Content type isn't a shield content type."),
    }
}

pub fn is_shields_content_settings_type(content_type: ContentSettingsType) -> bool {
    get_shields_content_settings_types().contains(&content_type)
}

pub fn is_shields_content_settings_type_name(content_type_name: &str) -> bool {
    for content_type in get_shields_content_settings_types() {
        if get_shields_content_type_name(*content_type) == content_type_name {
            return true;
        }
    }
    false
}

pub fn convert_pattern_to_wildcard_scheme_and_port(
    pattern: &ContentSettingsPattern,
) -> Option<ContentSettingsPattern> {
    if !can_pattern_be_converted_to_wildcard_scheme_and_port(pattern) {
        return None;
    }
    debug_assert!(!pattern.get_host().is_empty());
    let new_pattern = ContentSettingsPattern::from_string(&format!("*://{}/*", pattern.get_host()));
    Some(new_pattern)
}

/// Returns the full path in the user preferences store to the Brave Shields
/// setting identified by it's name (i.e. |name|).
pub fn get_shields_setting_user_prefs_path(name: &str) -> String {
    let mut path = String::from("profile.content_settings.exceptions.");
    path.push_str(name);
    path
}

/// Extract a SessionModel from |dict[key]|. Will return
/// SessionModel::Durable if no model exists.
pub fn get_session_model_from_dictionary(dict: &DictValue, key: &str) -> SessionModel {
    let mut model_int = dict.find_int(key);
    if model_int.is_none() || model_int > Some(SessionModel::MAX_VALUE) || model_int < Some(0) {
        model_int = Some(0);
    }
    SessionModel::from_int(model_int.unwrap_or(0))
}

#[cfg(test)]
mod tests {
    use super::*;

    // انعكاس حرفي لاختبار الأصل
    // BraveContentSettingsUtilsTest.TestConvertPatternToWildcardSchemeAndPort
    // بنفس البيانات والترتيب (TestingProfile في الأصل لا يؤثر في
    // الدالة النقية).
    #[test]
    fn test_convert_pattern_to_wildcard_scheme_and_port() {
        // Full wildcard pattern.
        assert_eq!(
            None,
            convert_pattern_to_wildcard_scheme_and_port(&ContentSettingsPattern::wildcard())
        );

        // Brave first party placeholder pattern.
        assert_eq!(
            None,
            convert_pattern_to_wildcard_scheme_and_port(&ContentSettingsPattern::from_string(
                "https://firstParty/*"
            ))
        );

        // file:// scheme pattern.
        assert_eq!(
            None,
            convert_pattern_to_wildcard_scheme_and_port(&ContentSettingsPattern::from_string(
                "file:///a/b/c.zip"
            ))
        );

        // Wildcard host pattern.
        assert_eq!(
            None,
            convert_pattern_to_wildcard_scheme_and_port(&ContentSettingsPattern::from_string(
                "http://*:8080/*"
            ))
        );

        // Wildcard scheme, no port.
        assert_eq!(
            None,
            convert_pattern_to_wildcard_scheme_and_port(&ContentSettingsPattern::from_string(
                "*://brave.com/*"
            ))
        );
        assert_eq!(
            None,
            convert_pattern_to_wildcard_scheme_and_port(&ContentSettingsPattern::from_string(
                "*://brave.com:*/"
            ))
        );

        // Wildcard scheme, has port.
        let mut pattern = convert_pattern_to_wildcard_scheme_and_port(
            &ContentSettingsPattern::from_string("*://brave.com:8080/*"),
        );
        assert!(pattern.is_some());
        assert_eq!(pattern.as_ref().unwrap().to_string(), "brave.com");
        assert!(pattern
            .as_ref()
            .unwrap()
            .matches(&Gurl::new("http://brave.com:80/path1")));
        assert!(pattern
            .as_ref()
            .unwrap()
            .matches(&Gurl::new("https://brave.com/path2")));
        assert!(!pattern
            .as_ref()
            .unwrap()
            .matches(&Gurl::new("http://brave2.com:8080")));
        pattern = None;
        assert!(pattern.is_none());

        // Scheme, no port.
        pattern = convert_pattern_to_wildcard_scheme_and_port(
            &ContentSettingsPattern::from_string("http://brave.com/"),
        );
        assert!(pattern.is_some());
        assert_eq!(pattern.as_ref().unwrap().to_string(), "brave.com");
        assert!(pattern
            .as_ref()
            .unwrap()
            .matches(&Gurl::new("ftp://brave.com:80/path1")));
        assert!(pattern
            .as_ref()
            .unwrap()
            .matches(&Gurl::new("https://brave.com/path2")));
        assert!(!pattern
            .as_ref()
            .unwrap()
            .matches(&Gurl::new("http://brave2.com:8080")));
        pattern = None;
        assert!(pattern.is_none());

        // Scheme and port.
        pattern = convert_pattern_to_wildcard_scheme_and_port(
            &ContentSettingsPattern::from_string("https://brave.com:56558/"),
        );
        assert!(pattern.is_some());
        assert_eq!(pattern.as_ref().unwrap().to_string(), "brave.com");
        assert!(pattern
            .as_ref()
            .unwrap()
            .matches(&Gurl::new("wss://brave.com:80/path1")));
        assert!(pattern
            .as_ref()
            .unwrap()
            .matches(&Gurl::new("https://brave.com/path2")));
        assert!(!pattern
            .as_ref()
            .unwrap()
            .matches(&Gurl::new("http://brave2.com:8080")));
    }

    #[test]
    fn shields_type_names_round_trip() {
        for content_type in get_shields_content_settings_types() {
            let name = get_shields_content_type_name(*content_type);
            assert!(is_shields_content_settings_type_name(name));
        }
        assert!(!is_shields_content_settings_type_name("unknown_setting"));
        // الخريطة أوسع من المجموعة: الاسم موجود لكن النوع ليس Shields.
        assert!(!is_shields_content_settings_type(
            ContentSettingsType::Javascript
        ));
        assert!(!is_shields_content_settings_type_name("javascript"));
        assert_eq!(
            get_shields_setting_user_prefs_path("shieldsAds"),
            "profile.content_settings.exceptions.shieldsAds"
        );
    }

    // بند 19/20: CHECK(name) في utils.cc:62 — نوع ليس Shields.
    #[test]
    #[should_panic(expected = "CHECK failed: name. Content type isn't a shield content type.")]
    fn check_name_panics_for_non_shields_type() {
        let _ = get_shields_content_type_name(ContentSettingsType::Cookies);
    }

    // نفس الموضع: نوع له اسم في الخريطة لكنه خارج المجموعة.
    #[test]
    #[should_panic(expected = "CHECK failed: name. Content type isn't a shield content type.")]
    fn check_name_panics_for_named_but_not_in_set_type() {
        let _ = get_shields_content_type_name(ContentSettingsType::Javascript);
    }

    #[test]
    fn session_model_from_dictionary_bounds() {
        let mut dict = DictValue::new();
        assert_eq!(
            get_session_model_from_dictionary(&dict, "model"),
            SessionModel::Durable
        );
        dict.set("model", 1.into());
        assert_eq!(
            get_session_model_from_dictionary(&dict, "model"),
            SessionModel::SessionOnly
        );
        dict.set("model", 99.into());
        assert_eq!(
            get_session_model_from_dictionary(&dict, "model"),
            SessionModel::Durable
        );
        dict.set("model", (-1).into());
        assert_eq!(
            get_session_model_from_dictionary(&dict, "model"),
            SessionModel::Durable
        );
    }
}
