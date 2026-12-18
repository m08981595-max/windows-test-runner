// Copyright (c) 2019 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! `BraveExtensionsAPIClient::ShouldHideBrowserNetworkRequest`
//! — ترجمة حرفية إلى Rust من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفات:
//! - `browser/extensions/api/brave_extensions_api_client.h`
//! - `browser/extensions/api/brave_extensions_api_client.cc`
//! - `browser/extensions/api/brave_extensions_api_client_unittest.cc`
//!   (حالة `IsBraveProtectedUrlUphold` منعكسة أسفله بنفس
//!   الروابط الستة وترتيبها)
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `content::BrowserContext` و`WebRequestInfo` و`GURL`
//!   و`url::Origin::Create(request.url)` (Chromium): يصل
//!   هنا `host` الأصل و`path` الرابط مستخرجين عند حد
//!   الربط؛ تحليل الرابط وتطبيع المضيف (حالة الأحرف
//!   والترميز) عمل المحرك كما في الأصل.
//! - `url::Origin::DomainIs` دلالتها من Chromium وليست في
//!   اللقطة؛ المنفذ هنا مضيف يساوي النطاق أو نطاق فرعي
//!   منه بفاصل نقطة، ويُتحقق عند الربط بالمحرك.
//! - القاعدة `ChromeExtensionsAPIClient` واجهة
//!   [`ChromeExtensionsApiClientBase`] بلا تنفيذ إنتاجي.

/// حد قاعدة Chromium `ChromeExtensionsAPIClient` بقدر ما
/// تستدعيه هذه الوحدة.
pub trait ChromeExtensionsApiClientBase {
    fn should_hide_browser_network_request(&self, host: &str, path: &str) -> bool;
}

/// `url::Origin::DomainIs(domain)` بقدر استعمالها هنا:
/// المضيف هو النطاق أو نطاق فرعي منه.
fn domain_is(host: &str, domain: &str) -> bool {
    if host == domain {
        return true;
    }
    host.len() > domain.len()
        && host.ends_with(domain)
        && host.as_bytes()[host.len() - domain.len() - 1] == b'.'
}

/// `base::StartsWith(path, prefix, CompareCase::INSENSITIVE_ASCII)`.
fn starts_with_insensitive_ascii(path: &str, prefix: &str) -> bool {
    path.len() >= prefix.len()
        && path.as_bytes()[..prefix.len()].eq_ignore_ascii_case(prefix.as_bytes())
}

/// `class BraveExtensionsAPIClient : public ChromeExtensionsAPIClient`.
#[derive(Debug, Default)]
pub struct BraveExtensionsApiClient;

impl BraveExtensionsApiClient {
    /// `ShouldHideBrowserNetworkRequest(context, request)`:
    /// روابط Uphold المحمية تُخفى عن إضافات `webRequest`،
    /// وغيرها يمر إلى القاعدة. بنية الشرط وأولوياته كما
    /// في الأصل حرفيًا.
    pub fn should_hide_browser_network_request(
        &self,
        host: &str,
        path: &str,
        base: &dyn ChromeExtensionsApiClientBase,
    ) -> bool {
        if ((domain_is(host, "wallet-sandbox.uphold.com") || domain_is(host, "uphold.com"))
            && starts_with_insensitive_ascii(path, "/authorize/"))
            || (domain_is(host, "api.uphold.com")
                && starts_with_insensitive_ascii(path, "/oauth2/token"))
        {
            return true; // protected URL
        }

        base.should_hide_browser_network_request(host, path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct BaseFalse;
    impl ChromeExtensionsApiClientBase for BaseFalse {
        fn should_hide_browser_network_request(&self, _host: &str, _path: &str) -> bool {
            false
        }
    }

    // انعكاس IsBraveProtectedUrlUphold: نفس الروابط الستة
    // وترتيبها؛ المضيف والمسار مستخرجان كما يفعل حد
    // الربط من GURL في الأصل. القاعدة في اختبار الأصل
    // تعيد false لهذه الروابط.
    #[test]
    fn is_brave_protected_url_uphold() {
        let client = BraveExtensionsApiClient;
        // https://uphold.com/authorize/1234
        assert!(client.should_hide_browser_network_request(
            "uphold.com",
            "/authorize/1234",
            &BaseFalse
        ));
        // https://wallet-sandbox.uphold.com/authorize/1234?state=abcd
        assert!(client.should_hide_browser_network_request(
            "wallet-sandbox.uphold.com",
            "/authorize/1234",
            &BaseFalse
        ));
        // https://api.uphold.com/oauth2/token
        assert!(client.should_hide_browser_network_request(
            "api.uphold.com",
            "/oauth2/token",
            &BaseFalse
        ));

        // https://uphold.com/
        assert!(!client.should_hide_browser_network_request("uphold.com", "/", &BaseFalse));
        // https://www.uphold.com/
        assert!(!client.should_hide_browser_network_request("www.uphold.com", "/", &BaseFalse));
        // https://brave.com/
        assert!(!client.should_hide_browser_network_request("brave.com", "/", &BaseFalse));
    }

    // حالات من عندنا على فروع الشرط وحدوده.
    #[test]
    fn branch_boundaries() {
        let client = BraveExtensionsApiClient;
        // نطاق فرعي من uphold.com بمسار authorize: محمي
        // بدلالة DomainIs.
        assert!(client.should_hide_browser_network_request(
            "www.uphold.com",
            "/authorize/1234",
            &BaseFalse
        ));
        // المسار غير حساس لحالة ASCII.
        assert!(client.should_hide_browser_network_request(
            "uphold.com",
            "/AUTHORIZE/1234",
            &BaseFalse
        ));
        assert!(client.should_hide_browser_network_request(
            "api.uphold.com",
            "/OAuth2/Token",
            &BaseFalse
        ));
        // بلا الشرطة الأخيرة لا مطابقة.
        assert!(!client.should_hide_browser_network_request(
            "uphold.com",
            "/authorize",
            &BaseFalse
        ));
        // /oauth2/token على uphold.com نفسه ليس الفرع الثاني.
        assert!(!client.should_hide_browser_network_request(
            "uphold.com",
            "/oauth2/token",
            &BaseFalse
        ));
        // مضيف يشارك اللاحقة بلا فاصل نقطة، أو نطاقنا
        // نطاق فرعي من غيره: لا مطابقة.
        assert!(!client.should_hide_browser_network_request(
            "evil-uphold.com",
            "/authorize/1234",
            &BaseFalse
        ));
        assert!(!client.should_hide_browser_network_request(
            "uphold.com.evil.com",
            "/authorize/1234",
            &BaseFalse
        ));
        // غير المحمي يمر إلى القاعدة وحكمها يمر كما هو.
        struct BaseTrue;
        impl ChromeExtensionsApiClientBase for BaseTrue {
            fn should_hide_browser_network_request(&self, _host: &str, _path: &str) -> bool {
                true
            }
        }
        assert!(client.should_hide_browser_network_request("brave.com", "/", &BaseTrue));
    }
}
