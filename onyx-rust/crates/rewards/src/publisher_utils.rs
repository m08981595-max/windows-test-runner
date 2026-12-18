// Copyright (c) 2022 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! أدوات ناشر Rewards — ترجمة حرفية إلى Rust من brave-core
//! (MPL 2.0)، commit `94b90e57081f23ad4fed2e803cd5f06a5708a85b`
//! (1.104.1)، الملفات:
//! - `components/brave_rewards/core/publisher_utils.h`
//! - `components/brave_rewards/core/publisher_utils.cc`
//! - اختباراتها `publisher_utils_unittest.cc` (ثلاث حالات
//!   `TEST` منعكسة هنا بنفس البيانات والترتيب).
//!
//! ## حدود الربط (عيوب مطابقة صريحة، لا تمرير كأنها مطابقة)
//! - `GURL` (Chromium `url/gurl.h`، ليست في لقطة brave-core):
//!   التحليل والتطبيع والحكم على الصلاحية ليست هنا؛ المدخل
//!   [`UrlParts`] هو ما كان سيقرأه الأصل من `GURL`:
//!   `is_valid()` و`SchemeIsHTTPOrHTTPS()` والمضيف كما طبّعه
//!   `GURL`. أي اختلاف في تطبيع المضيف (حالة الأحرف، IDNA،
//!   النقطة الأخيرة) مسؤولية حد الربط، لا يُخترع هنا.
//! - `net::registry_controlled_domains` (Chromium، ليست في
//!   اللقطة، وبيانات قائمة اللواحق العامة معها): الدالتان
//!   `SameDomainOrHost` و`GetDomainAndRegistry` واجهة حد
//!   [`RegistryControlledDomainsBoundary`] بأسماء الأصل
//!   وترتيب وسائطه، بلا تنفيذ إنتاجي في هذه الوحدة. بديل
//!   الاختبار في أسفل الملف يغطي حالات اختبار الأصل فقط
//!   (منها `co.uk` كلاحقة تسجيل) ولا يدّعي أنه قائمة لواحق
//!   عامة؛ استعماله إنتاجيًا تقريب ممنوع ببند 15.
//! - `CHECK(prefix.length() > 1)` في الأصل انهيار دائم
//!   التفعيل (ليس `DCHECK`)، فيقابله `assert!` لا
//!   `debug_assert!` ولا قيمة هادئة (بند 19، قرار عبد الله
//!   2026-12-17 20:37 Cairo). الفرع مستحيل الحدوث لأن
//!   البادئات ثوابت مصدرية خاصة طولها 7/7/8/6/8 ولا مدخل
//!   يستطيع تقصيرها؛ واختبار `should_panic` أسفل الملف
//!   يؤكد أن الوصول إليه إيقاف فوري كما في الأصل.

/// ما يقرأه الأصل من `GURL`: الصلاحية، والمخطط، والمضيف
/// المطبّع. بناء هذا من نص رابط عمل حد الربط (`GURL`)،
/// لا هذه الوحدة.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct UrlParts<'a> {
    /// `url.is_valid()`
    pub is_valid: bool,
    /// المخطط كما طبّعه `GURL` (أحرف صغيرة في الأصل).
    pub scheme: &'a str,
    /// المضيف كما طبّعه `GURL`؛ فارغ إن لم يوجد مضيف.
    pub host: &'a str,
}

impl UrlParts<'_> {
    /// يقابل `url.SchemeIsHTTPOrHTTPS()`.
    pub fn scheme_is_http_or_https(&self) -> bool {
        self.scheme == "http" || self.scheme == "https"
    }
}

/// حد `net::registry_controlled_domains` في Chromium (ليس في
/// اللقطة): الدالتان اللتان يستعملهما الأصل، بترتيب وسائطهما.
/// `include_private_registries` يقابل
/// `INCLUDE_PRIVATE_REGISTRIES` الذي يمرره الأصل دائمًا؛
/// قيمة `EXCLUDE_PRIVATE_REGISTRIES` العددية في Chromium
/// غير موجودة في اللقطة فلا تُخترع هنا.
pub trait RegistryControlledDomainsBoundary {
    /// `SameDomainOrHost(url, other, INCLUDE_PRIVATE_REGISTRIES)`
    fn same_domain_or_host(
        &self,
        url: &UrlParts<'_>,
        other: &UrlParts<'_>,
        include_private_registries: bool,
    ) -> bool;

    /// `GetDomainAndRegistry(url, INCLUDE_PRIVATE_REGISTRIES)`:
    /// النطاق القابل للتسجيل مع لاحقته، أو نص فارغ إن لم يوجد.
    fn get_domain_and_registry(
        &self,
        url: &UrlParts<'_>,
        include_private_registries: bool,
    ) -> String;
}

/// `kMediaPlatformDomains` بترتيب الأصل.
const MEDIA_PLATFORM_DOMAINS: [&str; 6] = [
    "reddit.com",
    "twitch.tv",
    "twitter.com",
    "vimeo.com",
    "x.com",
    "youtube.com",
];

/// `kMediaPlatformPrefixes` بترتيب الأصل. لاحظ: لا بادئة
/// `x#` رغم وجود `x.com` في قائمة النطاقات — كما في الأصل
/// بالحرف، فمعرّف `x#...` لا يعطي منصة.
const MEDIA_PLATFORM_PREFIXES: [&str; 5] = ["reddit#", "twitch#", "twitter#", "vimeo#", "youtube#"];

/// Returns a value indicating whether the specified URL is a
/// social media platform that can host Rewards publisher
/// content. (`IsMediaPlatformURL`)
pub fn is_media_platform_url(
    boundary: &dyn RegistryControlledDomainsBoundary,
    url: &UrlParts<'_>,
) -> bool {
    if !url.is_valid || !url.scheme_is_http_or_https() {
        return false;
    }
    MEDIA_PLATFORM_DOMAINS.iter().any(|domain| {
        // الأصل يبني `GURL("https://" + domain)` لكل نطاق.
        let other = UrlParts {
            is_valid: true,
            scheme: "https",
            host: domain,
        };
        boundary.same_domain_or_host(url, &other, true)
    })
}

/// Returns the media platform associated with the specified
/// publisher ID. (`GetMediaPlatformFromPublisherId`)
/// `CHECK(prefix.length() > 1)` — إيقاف فوري دائم التفعيل
/// كما في الأصل (بند 19)، لا قيمة افتراضية آمنة. مستحيل
/// الحدوث عمليًا: البادئات ثوابت خاصة في هذا الملف وكلها
/// أطول من 1، ولا مدخل يغيّرها.
fn check_prefix_length(prefix: &str) {
    assert!(prefix.len() > 1);
}

pub fn get_media_platform_from_publisher_id(publisher_id: &str) -> Option<String> {
    for prefix in MEDIA_PLATFORM_PREFIXES {
        check_prefix_length(prefix);
        if publisher_id.starts_with(prefix) {
            return Some(publisher_id[..prefix.len() - 1].to_string());
        }
    }
    None
}

/// Returns the publisher ID associated with the specified URL,
/// or `None` if the publisher ID cannot be statically
/// determined from the URL. For example, a `None` will be
/// returned if the URL points to a configured social media
/// platform where multiple publishers can be registered.
/// (`GetPublisherIdFromURL`)
pub fn get_publisher_id_from_url(
    boundary: &dyn RegistryControlledDomainsBoundary,
    url: &UrlParts<'_>,
) -> Option<String> {
    if is_media_platform_url(boundary, url) {
        return None;
    }
    get_publisher_domain_from_url(boundary, url)
}

/// Returns the publisher domain for the specified URL. For
/// social media platforms, the site domain will be returned
/// (e.g "twitter.com"). (`GetPublisherDomainFromURL`)
///
/// لاحظ فرق الأصل: هنا لا فحص `is_valid()`، المخطط فقط —
/// بخلاف [`is_media_platform_url`]. محفوظ كما هو.
pub fn get_publisher_domain_from_url(
    boundary: &dyn RegistryControlledDomainsBoundary,
    url: &UrlParts<'_>,
) -> Option<String> {
    if !url.scheme_is_http_or_https() {
        return None;
    }

    let domain = boundary.get_domain_and_registry(url, true);

    if domain.is_empty() {
        return None;
    }
    Some(domain)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// بديل اختبار لحد Chromium، يغطي حالات اختبار الأصل
    /// فقط: `co.uk` لاحقة تسجيل، وما عداها آخر مقطعين من
    /// المضيف. ليس قائمة لواحق عامة ولا يصلح إنتاجيًا —
    /// التنفيذ الإنتاجي عند حد الربط بـChromium (عيب مطابقة
    /// صريح في رأس الملف).
    struct TestBoundary;

    impl TestBoundary {
        fn domain_and_registry(host: &str) -> String {
            if host.is_empty() {
                return String::new();
            }
            let labels: Vec<&str> = host.split('.').collect();
            let take = if host.ends_with(".co.uk") || host == "co.uk" {
                3
            } else {
                2
            };
            if labels.len() <= take {
                return host.to_string();
            }
            labels[labels.len() - take..].join(".")
        }
    }

    impl RegistryControlledDomainsBoundary for TestBoundary {
        fn same_domain_or_host(
            &self,
            url: &UrlParts<'_>,
            other: &UrlParts<'_>,
            include_private_registries: bool,
        ) -> bool {
            // الأصل يمرر INCLUDE_PRIVATE_REGISTRIES دائمًا.
            assert!(include_private_registries);
            if url.host.is_empty() || other.host.is_empty() {
                return false;
            }
            url.host == other.host
                || Self::domain_and_registry(url.host) == Self::domain_and_registry(other.host)
        }

        fn get_domain_and_registry(
            &self,
            url: &UrlParts<'_>,
            include_private_registries: bool,
        ) -> String {
            assert!(include_private_registries);
            Self::domain_and_registry(url.host)
        }
    }

    /// يحاكي ما يعيده `GURL` لمدخلات اختبار الأصل فقط:
    /// بلا `://` رابط غير صالح، والمضيف حتى أول `/`.
    fn gurl(url: &str) -> UrlParts<'_> {
        match url.split_once("://") {
            Some((scheme, rest)) => UrlParts {
                is_valid: true,
                scheme,
                host: rest.split('/').next().unwrap_or(""),
            },
            None => UrlParts {
                is_valid: false,
                scheme: "",
                host: "",
            },
        }
    }

    fn get_publisher_id(url: &str) -> Option<String> {
        get_publisher_id_from_url(&TestBoundary, &gurl(url))
    }

    /// يعكس `TEST(RewardsPublisherUtilsTest, IsMediaPlatformURL)`
    /// بنفس البيانات والترتيب.
    #[test]
    fn is_media_platform_url_matches_original_test() {
        let b = &TestBoundary;
        assert!(!is_media_platform_url(b, &gurl("https://brave.com")));
        assert!(!is_media_platform_url(b, &gurl("http://brave.com")));
        assert!(!is_media_platform_url(b, &gurl("https://search.brave.com")));

        assert!(!is_media_platform_url(b, &gurl("https://brave.co.uk")));
        assert!(!is_media_platform_url(b, &gurl("https://www.brave.co.uk")));

        assert!(!is_media_platform_url(b, &gurl("file:///a/b/c/")));
        assert!(!is_media_platform_url(b, &gurl("invalid-url")));
        assert!(!is_media_platform_url(b, &gurl("abc://twitter.com/foo")));

        assert!(is_media_platform_url(b, &gurl("https://twitter.com/foo")));
        assert!(is_media_platform_url(
            b,
            &gurl("https://www.twitter.com/foo")
        ));
        assert!(is_media_platform_url(b, &gurl("https://x.com/foo")));
        assert!(is_media_platform_url(b, &gurl("https://www.x.com/foo")));
        assert!(is_media_platform_url(b, &gurl("https://reddit.com/foo")));
        assert!(is_media_platform_url(b, &gurl("https://youtube.com/foo")));
        assert!(is_media_platform_url(b, &gurl("https://vimeo.com/foo")));
        assert!(is_media_platform_url(b, &gurl("https://twitch.tv/foo")));

        assert!(!is_media_platform_url(b, &gurl("https://github.com/foo")));
    }

    /// بند 19: فرع `CHECK` إيقاف فوري كما في الأصل، وهو
    /// مستحيل عبر الواجهة العامة لأن البادئات ثوابت أطول
    /// من 1 (أطوالها مثبتة هنا).
    #[test]
    #[should_panic]
    fn check_prefix_length_panics_like_original_check() {
        check_prefix_length("x");
    }

    #[test]
    fn media_platform_prefixes_all_longer_than_one() {
        let lengths: Vec<usize> = MEDIA_PLATFORM_PREFIXES.iter().map(|p| p.len()).collect();
        assert_eq!(lengths, [7, 7, 8, 6, 8]);
    }

    /// يعكس `TEST(RewardsPublisherUtilsTest,
    /// GetMediaPlatformFromPublisherId)` بنفس البيانات والترتيب.
    #[test]
    fn get_media_platform_from_publisher_id_matches_original_test() {
        assert_eq!(
            get_media_platform_from_publisher_id("youtube#channel:123").as_deref(),
            Some("youtube")
        );
        assert_eq!(
            get_media_platform_from_publisher_id("reddit#channel:123").as_deref(),
            Some("reddit")
        );
        assert_eq!(
            get_media_platform_from_publisher_id("twitch#author:123").as_deref(),
            Some("twitch")
        );
        assert_eq!(
            get_media_platform_from_publisher_id("vimeo#channel:123").as_deref(),
            Some("vimeo")
        );
        assert_eq!(
            get_media_platform_from_publisher_id("twitter#channel:123").as_deref(),
            Some("twitter")
        );
        assert_eq!(get_media_platform_from_publisher_id("example.com"), None);
        assert_eq!(
            get_media_platform_from_publisher_id("github#channel:123"),
            None
        );
    }

    /// يعكس `TEST(RewardsPublisherUtilsTest, GetPublisherIdFromURL)`
    /// بنفس البيانات والترتيب.
    #[test]
    fn get_publisher_id_from_url_matches_original_test() {
        assert_eq!(
            get_publisher_id("https://brave.com").as_deref(),
            Some("brave.com")
        );
        assert_eq!(
            get_publisher_id("http://brave.com").as_deref(),
            Some("brave.com")
        );
        assert_eq!(
            get_publisher_id("https://search.brave.com").as_deref(),
            Some("brave.com")
        );
        assert_eq!(
            get_publisher_id("http://search.brave.com").as_deref(),
            Some("brave.com")
        );

        assert_eq!(
            get_publisher_id("https://brave.co.uk").as_deref(),
            Some("brave.co.uk")
        );
        assert_eq!(
            get_publisher_id("https://www.brave.co.uk").as_deref(),
            Some("brave.co.uk")
        );
        assert_eq!(
            get_publisher_id("https://github.com/foo").as_deref(),
            Some("github.com")
        );

        assert_eq!(get_publisher_id("file:///a/b/c/"), None);
        assert_eq!(get_publisher_id("invalid-url"), None);

        assert_eq!(get_publisher_id("https://twitter.com/foo"), None);
        assert_eq!(get_publisher_id("https://reddit.com/foo"), None);
        assert_eq!(get_publisher_id("https://youtube.com/foo"), None);
        assert_eq!(get_publisher_id("https://vimeo.com/foo"), None);
        assert_eq!(get_publisher_id("https://twitch.tv/foo"), None);
    }

    /// إضافاتنا (ليست في اختبار الأصل): غياب بادئة `x#`،
    /// و`GetPublisherDomainFromURL` لمنصة اجتماعية كما في
    /// تعليق الهيدر، وفرع النطاق الفارغ.
    #[test]
    fn extra_cases_beyond_original_test() {
        assert_eq!(get_media_platform_from_publisher_id("x#channel:123"), None);
        assert_eq!(get_media_platform_from_publisher_id("youtube"), None);
        assert_eq!(get_media_platform_from_publisher_id(""), None);

        let b = &TestBoundary;
        assert_eq!(
            get_publisher_domain_from_url(b, &gurl("https://www.twitter.com/foo")).as_deref(),
            Some("twitter.com")
        );
        assert_eq!(
            get_publisher_domain_from_url(b, &gurl("file:///a/b/c/")),
            None
        );
        // مخطط http بمضيف فارغ: الحد يعيد فارغًا فالنتيجة None.
        assert_eq!(
            get_publisher_domain_from_url(b, &gurl("https:///foo")),
            None
        );

        // فرق الأصل المحفوظ (مراجعة 2، عيب-48): رابط غير
        // صالح بمخطط https ومضيف منصة — IsMediaPlatformURL
        // يفحص is_valid فيرفض، وGetPublisherDomainFromURL
        // لا يفحصه فيعيد النطاق، وGetPublisherIdFromURL
        // يرث ذلك فيعيد نطاق المنصة نفسه.
        let invalid = UrlParts {
            is_valid: false,
            scheme: "https",
            host: "www.twitter.com",
        };
        assert!(!is_media_platform_url(b, &invalid));
        assert_eq!(
            get_publisher_domain_from_url(b, &invalid).as_deref(),
            Some("twitter.com")
        );
        assert_eq!(
            get_publisher_id_from_url(b, &invalid).as_deref(),
            Some("twitter.com")
        );
    }
}
