// Copyright (c) 2022 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! تلميحات قابلية القراءة من الرابط — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفات:
//! - `components/speedreader/common/url_readable_hints.h`
//! - `components/speedreader/common/url_readable_hints.cc`
//!
//! اختبارات أسفل الملف تعكس حالة `URLHasHints` الوحيدة في
//! `components/speedreader/speedreader_util_unittest.cc` بنفس
//! الروابط والترتيب والتوقعات (11 توقعًا)، مضافًا إليها حالات
//! فروع من عندنا موسومة بذلك.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `GURL` (Chromium `url/gurl.h`، ليست في اللقطة): التحليل
//!   والتقنين (أحرف المضيف الصغيرة، ترميز المسار) خلف الحد؛
//!   [`Gurl`] لقطة بالمكوّنات الأربعة التي يقرأها الأصل فقط
//!   (`SchemeIsHTTPOrHTTPS` و`has_path` و`path` و`host`)،
//!   يبنيها حد الربط من `GURL` حقيقي.
//! - `re2::RE2` (مكتبة خارجية): لا تبعية regex جديدة؛
//!   النمطان ثابتان حرفيًا أسفله والمطابقة الجزئية منفذة
//!   يدويًا بما يكافئهما على بايتات المسار: بدائل النمط الأول
//!   مقاطع ASCII بين شرطتين مائلتين بطيّ حالة ASCII (الأصل
//!   `(?i)` في RE2 يطوي أيضًا بعض أحرف Unicode غير ASCII؛
//!   مسار `GURL` المقنّن ASCII مرمّز بالنسبة المئوية فلا يظهر
//!   الفرق إلا على لقطة غير مقنّنة)، و`\d` في RE2 افتراضيًا
//!   `[0-9]` ASCII. تجميع RE2 و`DCHECK(...->ok())` و
//!   `base::NoDestructor` الثابتة لا مقابل لها هنا لأن
//!   النمطين ثابتان وقت الترجمة.

/// لقطة `GURL` كما يقرأها `IsURLLooksReadable` فعلًا فقط؛
/// لا تحليل ولا تقنين هنا (انظر حد الربط أعلى الملف).
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct Gurl {
    scheme_is_http_or_https: bool,
    has_path: bool,
    path: String,
    host: String,
}

impl Gurl {
    /// بناء لقطة من مكوّنات محللة عند حد الربط فقط.
    pub fn from_boundary_parts(
        scheme_is_http_or_https: bool,
        has_path: bool,
        path: impl Into<String>,
        host: impl Into<String>,
    ) -> Self {
        Gurl {
            scheme_is_http_or_https,
            has_path,
            path: path.into(),
            host: host.into(),
        }
    }

    /// يقابل `url.SchemeIsHTTPOrHTTPS()`.
    pub fn scheme_is_http_or_https(&self) -> bool {
        self.scheme_is_http_or_https
    }

    /// يقابل `url.has_path()`.
    pub fn has_path(&self) -> bool {
        self.has_path
    }

    /// يقابل `url.path()`.
    pub fn path(&self) -> &str {
        &self.path
    }

    /// يقابل `url.host()`.
    pub fn host(&self) -> &str {
        &self.host
    }
}

// Regex pattern for paths like /blog/, /article/, /post/, hinting the page
// is a blog entry, magazine entry, or news article.
// (تعليق الأصل حرفيًا؛ الثابت يقابل kReadablePathSingleComponentHints
// بعد دمج أجزاء السلسلة الثلاثة في الأصل.)
pub const K_READABLE_PATH_SINGLE_COMPONENT_HINTS: &str =
    "(?i)/(blogs?|news|story|entry|articles?|posts?|amp|technology|politics|business)/";

// Regex pattern for matching URL paths of the form /YYYY/MM/DD/, which is
// extremely common for news websites.
// (تعليق الأصل حرفيًا؛ الثابت يقابل kReadablePathMultiComponentHints.)
pub const K_READABLE_PATH_MULTI_COMPONENT_HINTS: &str = "/\\d\\d\\d\\d/\\d\\d/";

pub const K_READABLE_BLOG_SUBDOMAIN: &str = "blog.";

/// بدائل النمط الأول بعد فك `?`، بترتيب النمط نفسه:
/// `blogs?` ثم `news` ثم `story` ثم `entry` ثم `articles?`
/// ثم `posts?` ثم `amp` ثم `technology` ثم `politics` ثم
/// `business`. المطابقة الجزئية وجودية فترتيب المحاولة لا
/// يغيّر النتيجة، لكنه محفوظ كما في النمط.
const SINGLE_COMPONENT_ALTERNATIVES: &[&[u8]] = &[
    b"blog",
    b"blogs",
    b"news",
    b"story",
    b"entry",
    b"article",
    b"articles",
    b"post",
    b"posts",
    b"amp",
    b"technology",
    b"politics",
    b"business",
];

/// يقابل `re2::RE2::PartialMatch(path,
/// kReadablePathSingleComponentHints)`: وجود `/بديل/` في أي
/// موضع، بطيّ حالة ASCII كما في حد الربط أعلى الملف.
fn partial_match_single_component_hints(path: &str) -> bool {
    let bytes = path.as_bytes();
    for start in 0..bytes.len() {
        if bytes[start] != b'/' {
            continue;
        }
        for alternative in SINGLE_COMPONENT_ALTERNATIVES {
            let end = start + 1 + alternative.len();
            if end < bytes.len()
                && bytes[end] == b'/'
                && bytes[start + 1..end].eq_ignore_ascii_case(alternative)
            {
                return true;
            }
        }
    }
    false
}

/// يقابل `re2::RE2::PartialMatch(path,
/// kReadablePathMultiComponentHints)`: وجود
/// `/أربعة أرقام/رقمان/` في أي موضع.
fn partial_match_multi_component_hints(path: &str) -> bool {
    let bytes = path.as_bytes();
    // طول النمط: '/' + 4 أرقام + '/' + رقمان + '/' = 9.
    if bytes.len() < 9 {
        return false;
    }
    for start in 0..=bytes.len() - 9 {
        let w = &bytes[start..start + 9];
        if w[0] == b'/'
            && w[1].is_ascii_digit()
            && w[2].is_ascii_digit()
            && w[3].is_ascii_digit()
            && w[4].is_ascii_digit()
            && w[5] == b'/'
            && w[6].is_ascii_digit()
            && w[7].is_ascii_digit()
            && w[8] == b'/'
        {
            return true;
        }
    }
    false
}

/// يقابل `IsURLLooksReadable` في `url_readable_hints.cc`
/// بفروعه وترتيبه حرفيًا.
pub fn is_url_looks_readable(url: &Gurl) -> bool {
    // Only HTTP is readable.
    if !url.scheme_is_http_or_https() {
        return false;
    }

    // @pes research has shown basically no landing pages are readable.
    if !url.has_path() || url.path() == "/" {
        return false;
    }

    if url.host().starts_with(K_READABLE_BLOG_SUBDOMAIN) {
        return true;
    }

    // Look for single components such as /blog/, /news/, /article/ and for
    // multi-path components like /YYYY/MM/DD
    if partial_match_single_component_hints(url.path())
        || partial_match_multi_component_hints(url.path())
    {
        return true;
    }

    false
}

#[cfg(test)]
mod tests {
    use super::*;

    /// مساعد اختبار فقط: يفك رابطًا مكتوبًا إلى لقطة [`Gurl`]
    /// كما كان `GURL` سيفعل بهذه الروابط البسيطة (مخطط ومضيف
    /// ومسار بلا تقنين إضافي)؛ ليس تنفيذًا إنتاجيًا لتحليل
    /// الروابط.
    fn gurl(spec: &str) -> Gurl {
        let (scheme, rest) = spec.split_once("://").expect("test URL has scheme");
        let (host, path_and_query) = match rest.find('/') {
            Some(i) => (&rest[..i], &rest[i..]),
            None => (rest, ""),
        };
        let path = path_and_query
            .split(['?', '#'])
            .next()
            .expect("split always yields first part");
        Gurl::from_boundary_parts(
            scheme == "http" || scheme == "https",
            !path.is_empty(),
            path,
            host,
        )
    }

    /// انعكاس `TEST(SpeedreaderUtilTest, URLHasHints)` في
    /// `speedreader_util_unittest.cc` بنفس الروابط والترتيب.
    #[test]
    fn url_has_hints() {
        assert!(!is_url_looks_readable(&gurl(
            "https://github.com/brave/brave-core"
        )));

        // URL has date in path
        assert!(is_url_looks_readable(&gurl(
            "https://www.nytimes.com/2021/05/13/science/virus-origins-lab-leak-scientists.html"
        )));

        // URL has "post" in path
        assert!(is_url_looks_readable(&gurl(
            "https://ethan.katzenberg.co.uk/posts/saying-difficult-things/"
        )));

        // URL has "article" in path
        assert!(is_url_looks_readable(&gurl(
            "https://www.nature.com/articles/d41586-021-01332-0"
        )));

        // Has "story" in path
        assert!(is_url_looks_readable(&gurl(
            "https://www.architecturaldigest.com/story/new-york-city-approved-floating-pool-east-river"
        )));

        // Has "entry" in path
        assert!(is_url_looks_readable(&gurl(
            "https://www.huffpost.com/entry/asap-rocky-rihanna-relationship_n_60a53b3ce4b09092480b8249"
        )));

        // Ignore case on article
        assert!(is_url_looks_readable(&gurl(
            "https://lwn.net/Articles/414618/"
        )));

        // Has the blog subdomain
        assert!(is_url_looks_readable(&gurl(
            "https://blog.twitter.com/engineering/en_us/topics/open-source/2021/dropping-cache-didnt-drop-cache.html"
        )));

        // Has politics in component
        assert!(is_url_looks_readable(&gurl(
            "https://abcnews.go.com/Politics/state-dept-ends-policy-denying-us-citizenship-children/story?id=77743483&cid=clicksource_4380645_5_film_strip_icymi_hed"
        )));

        // 'b' follows "story"
        assert!(!is_url_looks_readable(&gurl("https://fake.com/storyboard")));

        // Has news in component, but is trailing entry
        assert!(!is_url_looks_readable(&gurl(
            "https://search.brave.com/news?q=stuff&source=web"
        )));
    }

    /// نصا النمطين حرفيًا كما في الأصل.
    #[test]
    fn pattern_constants_verbatim() {
        assert_eq!(
            K_READABLE_PATH_SINGLE_COMPONENT_HINTS,
            "(?i)/(blogs?|news|story|entry|articles?|posts?|amp|technology|politics|business)/"
        );
        assert_eq!(
            K_READABLE_PATH_MULTI_COMPONENT_HINTS,
            "/\\d\\d\\d\\d/\\d\\d/"
        );
        assert_eq!(K_READABLE_BLOG_SUBDOMAIN, "blog.");
    }

    /// حالات فروع من عندنا (لا في اختبار الأصل): ترتيب
    /// الحواجز كما في الأصل.
    #[test]
    fn guard_order_branches() {
        // مخطط غير HTTP/HTTPS يرفض حتى مع تلميح مسار ومضيف blog.
        assert!(!is_url_looks_readable(&Gurl::from_boundary_parts(
            false,
            true,
            "/blog/post",
            "blog.example.com"
        )));
        // لا مسار أصلًا.
        assert!(!is_url_looks_readable(&Gurl::from_boundary_parts(
            true,
            false,
            "",
            "blog.example.com"
        )));
        // مسار الجذر يرفض قبل فحص مضيف blog (ترتيب الأصل).
        assert!(!is_url_looks_readable(&gurl("https://blog.example.com/")));
        // مضيف blog بمسار غير جذري يقبل بلا تلميح مسار.
        assert!(is_url_looks_readable(&gurl(
            "https://blog.example.com/anything"
        )));
        // "blog." ليست بادئة مضيف هنا (في الوسط).
        assert!(!is_url_looks_readable(&gurl(
            "https://www.blog.example.com/anything"
        )));
    }

    /// حالات نمط من عندنا: بقية البدائل وحدود التاريخ.
    #[test]
    fn pattern_branches() {
        for path in [
            "/blog/x",
            "/blogs/x",
            "/news/x",
            "/amp/x",
            "/technology/x",
            "/business/x",
            "/POST/x",
            "/2021/05/x",
        ] {
            assert!(
                is_url_looks_readable(&Gurl::from_boundary_parts(true, true, path, "example.com")),
                "{path}"
            );
        }
        for path in [
            "/blog",
            "/blogx/",
            "/xblog/",
            "/2021/5/x",
            "/202/05/x",
            "/20211/05/x",
            "/2021/05",
            "/abcd/ef/",
        ] {
            assert!(
                !is_url_looks_readable(&Gurl::from_boundary_parts(true, true, path, "example.com")),
                "{path}"
            );
        }
        // التاريخ في وسط المسار لا في أوله (مطابقة جزئية).
        assert!(is_url_looks_readable(&Gurl::from_boundary_parts(
            true,
            true,
            "/section/2021/05/13/x",
            "example.com"
        )));
    }
}
