// Copyright (c) 2022 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at http://mozilla.org/MPL/2.0/.

//! ترجمة حرفية من
//! `components/content_settings/core/common/content_settings_util.{h,cc}`
//! (commit `94b90e57081f23ad4fed2e803cd5f06a5708a85b`).
//!
//! `DCHECK` في `CreateHostPattern`/`CreateDomainPattern` يقابله
//! `debug_assert!` فقط (بند 19/20). استخراج النطاق القابل للتسجيل
//! حدّي: `net::registry_controlled_domains::GetDomainAndRegistry`
//! بقائمة نطاقات عامة حقيقية غير موجود في اللقطة؛ البديل هنا
//! eTLD+1 مبسّط بقائمة لواحق ثنائية صريحة — عيب CSET موثّق.

use crate::bounds::{ContentSettingsPattern, Gurl};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShieldsCookiesPatterns {
    pub host_pattern: ContentSettingsPattern,
    pub domain_pattern: ContentSettingsPattern,
}

// To control cookies block mode on given |url| in brave shields we need:
//
//   |host_pattern| is *://url.host()/*
//   |domain_pattern| is *://[*.]host_pattern.host()/*
//
// 1. To allow all cookies:
//    Add cookies rule: [*, host_pattern] -> allow
//    * It allows all cookies from any sites on the given host
//
// 2. To block all cookies:
//    Add cookies rule: [*, host_pattern] -> block
//    * It blocks all cookies from any sites on the given host
//
// 3. To block 3p cookies:
//    Add two cookies rules:
//      a. [*, host_pattern] -> block
//      * It blocks all cookies from any sites on the given host
//
//      b. [domain_pattern, host_pattern] -> allow
//      * It allows all cookies from the same site on the given host
//
// Example:
//    For https://www.cnn.com we got:
//       |host_pattern| ==  *://www.cnn.com/*
//       |domain_pattern| == *://[*.]cnn.com/*
pub fn create_shields_cookies_patterns(url: &Gurl) -> ShieldsCookiesPatterns {
    let mut result = ShieldsCookiesPatterns {
        host_pattern: create_host_pattern(url),
        domain_pattern: ContentSettingsPattern::default(),
    };
    if result.host_pattern.get_host().is_empty() {
        result.domain_pattern = result.host_pattern.clone();
        return result;
    }
    result.domain_pattern = create_domain_pattern(url);
    result
}

/// Create "*://hostname/*" patern. (إملاء الأصل كما هو)
pub fn create_host_pattern(url: &Gurl) -> ContentSettingsPattern {
    debug_assert!(if url.is_empty() {
        url.possibly_invalid_spec() == ""
    } else {
        url.is_valid()
    });
    if url.is_empty() && url.possibly_invalid_spec() == "" {
        return ContentSettingsPattern::wildcard();
    }

    ContentSettingsPattern::from_string(&format!("*://{}/*", url.host()))
}

/// Create "*://[*.]etldp1_hostname/*" patern. (إملاء الأصل كما هو)
pub fn create_domain_pattern(url: &Gurl) -> ContentSettingsPattern {
    debug_assert!(if url.is_empty() {
        url.possibly_invalid_spec() == ""
    } else {
        url.is_valid()
    });
    if url.is_empty() && url.possibly_invalid_spec() == "" {
        return ContentSettingsPattern::wildcard();
    }

    let domain = get_domain_and_registry(url.host());
    if domain.is_empty() {
        // IP Address.
        return create_host_pattern(url);
    }

    ContentSettingsPattern::from_string(&format!("*://[*.]{}/*", domain))
}

/// بديل حدّي لـ`GetDomainAndRegistry(url, INCLUDE_PRIVATE_REGISTRIES)`:
/// فارغ لعناوين IP والمضيف أحادي التسمية، وإلا eTLD+1 مبسّط.
pub fn get_domain_and_registry(host: &str) -> String {
    // نقطة أخيرة في المضيف لا تغيّر النطاق القابل للتسجيل.
    let host = host.strip_suffix('.').unwrap_or(host);
    if host.is_empty() || host.starts_with('[') {
        return String::new();
    }
    let labels: Vec<&str> = host.split('.').collect();
    if labels.len() < 2 {
        return String::new();
    }
    if labels.iter().all(|l| l.chars().all(|c| c.is_ascii_digit())) {
        // IP Address.
        return String::new();
    }
    // لواحق عامة ثنائية شائعة؛ القائمة الكاملة عيب CSET موثّق.
    const TWO_LEVEL_SUFFIXES: &[&str] = &[
        "ac.uk",
        "co.jp",
        "co.kr",
        "co.nz",
        "co.uk",
        "co.za",
        "com.au",
        "com.br",
        "com.cn",
        "com.mx",
        "com.tr",
        "com.tw",
        "github.io",
        "gov.uk",
        "net.au",
        "org.au",
        "org.uk",
    ];
    let Some((last, rest)) = labels.split_last() else {
        return String::new();
    };
    let Some((second_last, before)) = rest.split_last() else {
        return String::new();
    };
    let last_two = format!("{second_last}.{last}");
    if TWO_LEVEL_SUFFIXES.contains(&last_two.as_str()) {
        // المضيف هو اللاحقة العامة نفسها: لا نطاق قابل للتسجيل.
        let Some((third_last, _)) = before.split_last() else {
            return String::new();
        };
        return format!("{third_last}.{last_two}");
    }
    last_two
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shields_cookies_patterns_cnn_example() {
        // مثال تعليق الأصل: https://www.cnn.com
        let patterns = create_shields_cookies_patterns(&Gurl::new("https://www.cnn.com"));
        assert_eq!(patterns.host_pattern.to_string(), "www.cnn.com");
        assert_eq!(patterns.domain_pattern.to_string(), "[*.]cnn.com");
    }

    #[test]
    fn empty_url_is_wildcard() {
        assert_eq!(
            create_host_pattern(&Gurl::empty_gurl()),
            ContentSettingsPattern::wildcard()
        );
        assert_eq!(
            create_domain_pattern(&Gurl::empty_gurl()),
            ContentSettingsPattern::wildcard()
        );
        let patterns = create_shields_cookies_patterns(&Gurl::empty_gurl());
        assert_eq!(patterns.host_pattern, patterns.domain_pattern);
    }

    #[test]
    fn domain_and_registry_trailing_dot_and_public_suffix_itself() {
        assert_eq!(get_domain_and_registry("www.cnn.com."), "cnn.com");
        assert_eq!(get_domain_and_registry("co.uk"), "");
        assert_eq!(
            get_domain_and_registry("www.example.co.uk"),
            "example.co.uk"
        );
        assert_eq!(get_domain_and_registry("github.io"), "");
    }

    #[test]
    fn ip_address_domain_falls_back_to_host() {
        let url = Gurl::new("http://127.0.0.1:8080/");
        assert_eq!(create_domain_pattern(&url), create_host_pattern(&url));
    }
}
