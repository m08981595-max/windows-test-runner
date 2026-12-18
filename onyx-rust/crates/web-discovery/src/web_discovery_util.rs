/* Copyright (c) 2024 The Brave Authors. All rights reserved.
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this file,
 * You can obtain one at https://mozilla.org/MPL/2.0/. */

//! أدوات Web Discovery — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفان بترتيب الأصل وقيمهما وفروعهما حرفيًا:
//! - `components/web_discovery/browser/util.h`
//!   (namespace `web_discovery`)
//! - `components/web_discovery/browser/util.cc`
//!
//! لا اختبار أصلي مباشر لهذه الوحدة في اللقطة؛ اختبارات
//! أسفل الملف من عندنا على الثوابت وكل الفروع.
//!
//! خدمة Web Discovery (collector/quorum/patterns) بسيرفر
//! ليست في السورس؛ المترجم هنا عميل فقط، وثوابت البادئات
//! والمفاتيح باقية حرفيًا، والخدمة تحتاج مقابلًا عندنا
//! ولا تُخترع (عيب صريح في وثيقة الموجة).
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `net::BackoffEntry::Policy` (Chromium
//!   `net/base/backoff_entry.h`) ممثل بـ[`BackoffPolicy`]
//!   بحقوله وترتيبها؛ منطق الـbackoff نفسه عند حد الربط.
//! - `base::CommandLine` switches و
//!   `brave_domains::GetServicesDomain` و`GURL` و
//!   `url::kHttpsScheme`/`kStandardSchemeSeparator`
//!   (Chromium/مكوّن آخر) عند حد الربط: قيمة الـswitch
//!   مدخل `Option`، ونطاق الخدمات حد trait
//!   [`ServicesDomain`]، والرابط `String` كما يبنيه
//!   الأصل قبل تمريره لـ`GURL`، و`"https"`/`"://"` قيمتا
//!   ثابتي Chromium كما يستعملهما الأصل.
//! - `network::ResourceRequest` ممثل بـ[`ResourceRequest`]
//!   بالحقلين اللذين يضبطهما الأصل فقط.
//! - `base::Time`/`UTCExplode` عند حد الربط: التاريخ
//!   المفكك UTC مداخل [`format_server_date`]، والصيغة
//!   `"%04d%02d%02d"` حرفيًا.
//! - `url::DecodeUrlEscapeSequences` بـ
//!   `kUtf8OrIsomorphic` و`url::ExtractQueryKeyValue`
//!   (Chromium `url/url_util.h`، ليست في اللقطة): فك
//!   `%XX` ثم UTF-8 أو isomorphic (latin-1) كما يسميه
//!   الأصل، واستخراج أزواج الاستعلام بفاصلَي `&` و`;`
//!   ومقارنة المفتاح خامًا كما في الأصل؛ التفاصيل الدقيقة
//!   لمكتبة Chromium عند حد الربط.
//! - `std::isalnum` بلا locale في الأصل؛ هنا ASCII
//!   alphanumeric فقط، وسلوك locale عند حد الربط.

/// يقابل `kMaxResponseSize`.
pub const K_MAX_RESPONSE_SIZE: usize = 16 * 1024;
/// يقابل `kCollectorHostSwitch`.
pub const K_COLLECTOR_HOST_SWITCH: &str = "wdp-collector-host";
/// يقابل `kPatternsURLSwitch`.
pub const K_PATTERNS_URL_SWITCH: &str = "wdp-patterns-url";
/// يقابل `kVersionHeader`.
pub const K_VERSION_HEADER: &str = "Version";
/// يقابل `kCurrentVersion`.
pub const K_CURRENT_VERSION: i32 = 1;

/// يقابل `net::BackoffEntry::Policy` بحقوله وترتيبها كما
/// يبنيها الأصل في `kBackoffPolicy`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BackoffPolicy {
    /// يقابل `num_errors_to_ignore`.
    pub num_errors_to_ignore: i32,
    /// يقابل `initial_delay_ms`.
    pub initial_delay_ms: i64,
    /// يقابل `multiply_factor`.
    pub multiply_factor: f64,
    /// يقابل `jitter_factor`.
    pub jitter_factor: f64,
    /// يقابل `maximum_backoff_ms`.
    pub maximum_backoff_ms: i64,
    /// يقابل `entry_lifetime_ms`.
    pub entry_lifetime_ms: i64,
    /// يقابل `always_use_initial_delay`.
    pub always_use_initial_delay: bool,
}

// The default backoff policy to use for scheduling retry requests.

/// يقابل `kBackoffPolicy`.
pub const K_BACKOFF_POLICY: BackoffPolicy = BackoffPolicy {
    num_errors_to_ignore: 0,
    initial_delay_ms: 10 * 1000,
    multiply_factor: 2.0,
    jitter_factor: 0.1,
    maximum_backoff_ms: 10 * 60 * 1000,
    entry_lifetime_ms: -1,
    always_use_initial_delay: false,
};

// من الـanonymous namespace في util.cc بالترتيب نفسه:
const K_COLLECTOR_HOST_PREFIX: &str = "collector.wdp";
const K_QUORUM_HOST_PREFIX: &str = "quorum.wdp";
const K_PATTERNS_HOST_PREFIX: &str = "patterns.wdp";
const K_PATTERNS_PATH: &str = "patterns.gz";

/// حد `brave_domains::GetServicesDomain(prefix)` (مكوّن
/// آخر في brave-core): نطاق الخدمات الحالي عند حد الربط.
pub trait ServicesDomain {
    /// يقابل `GetServicesDomain(prefix)`.
    fn get_services_domain(&self, prefix: &str) -> String;
}

// Returns the non-proxied HPN host, used for acquiring anonymous credentials.

/// يقابل `GetDirectHPNHost`؛ `collector_host_switch` قيمة
/// `--wdp-collector-host` إن وجدت عند حد الربط.
pub fn get_direct_hpn_host(
    collector_host_switch: Option<&str>,
    domains: &dyn ServicesDomain,
) -> String {
    // TODO(djandries): Replace with non-proxied endpoint once available
    get_anonymous_hpn_host(collector_host_switch, domains)
}

// Returns the proxied HPN host, used for retrieving server config and page
// content submission.

/// يقابل `GetAnonymousHPNHost`.
pub fn get_anonymous_hpn_host(
    collector_host_switch: Option<&str>,
    domains: &dyn ServicesDomain,
) -> String {
    if let Some(switch_value) = collector_host_switch {
        return switch_value.to_string();
    }
    format!(
        "https://{}",
        domains.get_services_domain(K_COLLECTOR_HOST_PREFIX)
    )
}

// Returns the "quorum" host, used for location config and page event
// submission.

/// يقابل `GetQuorumHost`.
pub fn get_quorum_host(domains: &dyn ServicesDomain) -> String {
    format!(
        "https://{}",
        domains.get_services_domain(K_QUORUM_HOST_PREFIX)
    )
}

// Returns the full URL for the patterns config.

/// يقابل `GetPatternsEndpoint`؛ `patterns_url_switch` قيمة
/// `--wdp-patterns-url` إن وجدت، و`patterns_path_param`
/// قيمة `features::kPatternsPath.Get()` الحالية، وكلاهما
/// عند حد الربط. يرجع نص الرابط كما يبنيه الأصل قبل
/// `GURL(...)`.
pub fn get_patterns_endpoint(
    patterns_url_switch: Option<&str>,
    patterns_path_param: &str,
    domains: &dyn ServicesDomain,
) -> String {
    if let Some(switch_value) = patterns_url_switch {
        return switch_value.to_string();
    }
    let patterns_path = if patterns_path_param.is_empty() {
        K_PATTERNS_PATH
    } else {
        patterns_path_param
    };
    format!(
        "https://{}/{}",
        domains.get_services_domain(K_PATTERNS_HOST_PREFIX),
        patterns_path
    )
}

/// يقابل `network::mojom::CredentialsMode` بقدر ما يستعمله
/// الأصل.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CredentialsMode {
    /// يقابل `kOmit`.
    Omit,
}

/// يقابل `network::ResourceRequest` بالحقلين اللذين
/// يضبطهما الأصل فقط.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResourceRequest {
    /// يقابل `url`.
    pub url: String,
    /// يقابل `credentials_mode`.
    pub credentials_mode: CredentialsMode,
}

// Creates a new ResourceRequest with the given URL and credentials omitted.

/// يقابل `CreateResourceRequest(GURL url)`.
pub fn create_resource_request(url: String) -> ResourceRequest {
    ResourceRequest {
        url,
        credentials_mode: CredentialsMode::Omit,
    }
}

// Formats a given date as a string in the format "YYYYMMDD", in the UTC
// timezone.

/// يقابل `FormatServerDate(const base::Time& date)`؛
/// `year`/`month`/`day_of_month` حقول `UTCExplode` عند حد
/// الربط، والصيغة `"%04d%02d%02d"` حرفيًا.
pub fn format_server_date(year: i32, month: i32, day_of_month: i32) -> String {
    format!("{year:04}{month:02}{day_of_month:02}")
}

// Decodes URL-encoded components, converting escape sequences to their
// corresponding characters.

/// يقابل `DecodeURLComponent` عبر
/// `url::DecodeUrlEscapeSequences(value,
/// url::DecodeUrlMode::kUtf8OrIsomorphic)`.
pub fn decode_url_component(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut decoded: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let escape = if bytes[i] == b'%' && i + 2 < bytes.len() {
            match (hex_value(bytes[i + 1]), hex_value(bytes[i + 2])) {
                (Some(high), Some(low)) => Some((high << 4) | low),
                _ => None,
            }
        } else {
            None
        };
        if let Some(byte) = escape {
            decoded.push(byte);
            i += 3;
        } else {
            decoded.push(bytes[i]);
            i += 1;
        }
    }
    match String::from_utf8(decoded.clone()) {
        Ok(text) => text,
        // kUtf8OrIsomorphic: isomorphic decoding maps each
        // byte to the same code point.
        Err(_) => decoded.iter().map(|&byte| byte as char).collect(),
    }
}

const fn hex_value(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

// Extracts the value associated with a given key from a URL query string.

/// يقابل `ExtractValueFromQueryString` بترتيب فروع الأصل:
/// يمشي أزواج `url::ExtractQueryKeyValue`، يتخطى ما لا
/// يطابق مفتاحه الخام `key`، ويرجع أول قيمة مطابقة مفكوكة
/// بـ[`decode_url_component`]، و`None` عند غياب المفتاح.
pub fn extract_value_from_query_string(query_string: &str, key: &str) -> Option<String> {
    for pair in query_string.split(['&', ';']) {
        if pair.is_empty() {
            continue;
        }
        let (pair_key, pair_value) = match pair.split_once('=') {
            Some((pair_key, pair_value)) => (pair_key, pair_value),
            None => (pair, ""),
        };
        if pair_key != key {
            continue;
        }
        return Some(decode_url_component(pair_value));
    }
    None
}

// Strips non-alphanumeric characters from string

/// يقابل `TransformToAlphanumeric(std::string& str)`:
/// `std::erase_if(str, [](char c) { return !std::isalnum(c); })`.
pub fn transform_to_alphanumeric(text: &mut String) {
    text.retain(|c| c.is_ascii_alphanumeric());
}

#[cfg(test)]
mod tests {
    use super::*;

    struct FakeDomains;
    impl ServicesDomain for FakeDomains {
        fn get_services_domain(&self, prefix: &str) -> String {
            format!("{prefix}.example.com")
        }
    }

    #[test]
    fn constants_and_backoff_policy() {
        assert_eq!(K_MAX_RESPONSE_SIZE, 16384);
        assert_eq!(K_COLLECTOR_HOST_SWITCH, "wdp-collector-host");
        assert_eq!(K_PATTERNS_URL_SWITCH, "wdp-patterns-url");
        assert_eq!(K_VERSION_HEADER, "Version");
        assert_eq!(K_CURRENT_VERSION, 1);
        assert_eq!(K_BACKOFF_POLICY.num_errors_to_ignore, 0);
        assert_eq!(K_BACKOFF_POLICY.initial_delay_ms, 10000);
        assert_eq!(K_BACKOFF_POLICY.multiply_factor, 2.0);
        assert_eq!(K_BACKOFF_POLICY.jitter_factor, 0.1);
        assert_eq!(K_BACKOFF_POLICY.maximum_backoff_ms, 600000);
        assert_eq!(K_BACKOFF_POLICY.entry_lifetime_ms, -1);
        assert_eq!(
            K_BACKOFF_POLICY,
            BackoffPolicy {
                num_errors_to_ignore: 0,
                initial_delay_ms: 10000,
                multiply_factor: 2.0,
                jitter_factor: 0.1,
                maximum_backoff_ms: 600000,
                entry_lifetime_ms: -1,
                always_use_initial_delay: false,
            }
        );
    }

    #[test]
    fn hosts_switch_and_default_branches() {
        assert_eq!(
            get_anonymous_hpn_host(Some("https://override.example"), &FakeDomains),
            "https://override.example"
        );
        assert_eq!(
            get_anonymous_hpn_host(None, &FakeDomains),
            "https://collector.wdp.example.com"
        );
        assert_eq!(
            get_direct_hpn_host(None, &FakeDomains),
            "https://collector.wdp.example.com"
        );
        assert_eq!(
            get_quorum_host(&FakeDomains),
            "https://quorum.wdp.example.com"
        );
    }

    #[test]
    fn patterns_endpoint_branches() {
        assert_eq!(
            get_patterns_endpoint(Some("https://override.example/p.gz"), "", &FakeDomains),
            "https://override.example/p.gz"
        );
        assert_eq!(
            get_patterns_endpoint(None, "", &FakeDomains),
            "https://patterns.wdp.example.com/patterns.gz"
        );
        assert_eq!(
            get_patterns_endpoint(None, "patterns-android.gz", &FakeDomains),
            "https://patterns.wdp.example.com/patterns-android.gz"
        );
    }

    #[test]
    fn resource_request_omits_credentials() {
        let request = create_resource_request("https://example.com/".to_string());
        assert_eq!(request.url, "https://example.com/");
        assert_eq!(request.credentials_mode, CredentialsMode::Omit);
    }

    #[test]
    fn format_server_date_pads() {
        assert_eq!(format_server_date(2026, 12, 17), "20261217");
        assert_eq!(format_server_date(2026, 1, 5), "20260105");
    }

    #[test]
    fn decode_url_component_branches() {
        assert_eq!(decode_url_component("a%20b%2Fc"), "a b/c");
        assert_eq!(decode_url_component("100%"), "100%");
        assert_eq!(decode_url_component("%zz"), "%zz");
        assert_eq!(decode_url_component("a+b"), "a+b");
        // UTF-8 sequence decodes as UTF-8; a lone high byte
        // falls back to isomorphic (latin-1).
        assert_eq!(decode_url_component("%C3%A9"), "é");
        assert_eq!(decode_url_component("%E9"), "é");
    }

    #[test]
    fn extract_value_from_query_string_branches() {
        assert_eq!(
            extract_value_from_query_string("a=1&b=two%20words&c=3", "b"),
            Some("two words".to_string())
        );
        assert_eq!(extract_value_from_query_string("a=1", "missing"), None);
        assert_eq!(
            extract_value_from_query_string("flag&a=1", "flag"),
            Some(String::new())
        );
        assert_eq!(
            extract_value_from_query_string("a=first&a=second", "a"),
            Some("first".to_string())
        );
    }

    #[test]
    fn transform_to_alphanumeric_strips() {
        let mut text = "a-b_c!d9 e".to_string();
        transform_to_alphanumeric(&mut text);
        assert_eq!(text, "abcd9e");
    }
}
