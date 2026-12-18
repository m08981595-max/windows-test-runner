/* Copyright (c) 2025 The Brave Authors. All rights reserved.
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this file,
 * You can obtain one at https://mozilla.org/MPL/2.0/. */

//! أدوات SKU المشتركة — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفات:
//! - `components/skus/common/skus_utils.h`
//! - `components/skus/common/skus_utils.cc`
//!
//! لا اختبار أصلي لهذه النسخة (خارج الـrenderer) في
//! اللقطة؛ اختبار الأصل لنسخة الـrenderer منعكس في
//! [`crate::skus_renderer_utils`]، واختبار أسفل هذا
//! الملف من عندنا على القائمة وحلقة الفحص كما هي.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `GURL` و`url::Origin::Create` و
//!   `url::Origin::IsSameOriginWith` (Chromium `url/`،
//!   ليست في اللقطة): حد [`Origin`] بالعمليتين
//!   المستدعاتين فقط. تحليل الرابط وتقنينه (المنفذ
//!   الافتراضي، حالة الأحرف، الأصول المعتمة) خلف الحد
//!   ولا يُخترع هنا؛ المدخل أصل مبني عند الحد كما كان
//!   `IsSameOriginWith(origin)` يستلم `GURL` في الأصل.
//! - قائمة الأصول الآمنة الثابتة `OriginList()` في
//!   الأصل `base::NoDestructor` تُبنى مرة من
//!   `kSafeOrigins` بترتيبها؛ هنا تُبنى عند كل استدعاء
//!   من نفس الثابت وبنفس الترتيب، فالنتيجة واحدة
//!   والتخزين المؤقت عند حد الربط.
//! - نطاقات Brave في `kSafeOrigins` باقية حرفيًا كما في
//!   الأصل؛ خدمة الحساب/الدفع على سيرفرات Brave ليست
//!   في السورس وتحتاج مقابلًا عندنا، ولا تُخترع خدمة.

/// NOTE: please open a security review when appending to this list.
/// يقابل `kSafeOrigins` في `skus` بمداخله الثلاثة بترتيب
/// الأصل وقيمها حرفيًا.
pub const K_SAFE_ORIGINS: [&str; 3] = [
    "https://account.brave.com",
    "https://account.bravesoftware.com",
    "https://account.brave.software",
];

/// حد `url::Origin` (ونسخة الـrenderer
/// `blink::WebSecurityOrigin`) بقدر ما تستدعيه وحدتا
/// `IsSafeOrigin`: الإنشاء من رابط نصي، وفحص نفس الأصل.
pub trait Origin: Sized {
    /// يقابل `url::Origin::Create(GURL(origin_string))`
    /// (وفي الـrenderer
    /// `blink::WebSecurityOrigin::Create(GURL(...))`).
    fn create(origin_string: &str) -> Self;
    /// يقابل `IsSameOriginWith(other)`.
    fn is_same_origin_with(&self, other: &Self) -> bool;
}

// This version is safe for use outside the renderer. The internal
// `IsSameOriginWith` check is different than the version in
// `//brave/components/skus/renderer/skus_utils.h`
//
// See //url/origin.cc
/// يقابل `IsSafeOrigin(const GURL& origin)` بحلقته
/// وفروعه كما في الأصل: أول أصل آمن يطابق يعيد `true`،
/// وغياب المطابقة يعيد `false`. المدخل أصل مبني عند حد
/// الربط (انظر رأس الملف).
pub fn is_safe_origin<O: Origin>(origin: &O) -> bool {
    // OriginList(): kSafeOrigins بترتيبها، كلٌّ عبر
    // Origin::Create(GURL(origin_string)).
    let safe_origins: Vec<O> = K_SAFE_ORIGINS.iter().map(|s| O::create(s)).collect();
    for safe_origin in &safe_origins {
        if safe_origin.is_same_origin_with(origin) {
            return true;
        }
    }
    false
}

/// بديل اختبار يقابل `url::Origin`/`blink::WebSecurityOrigin`
/// بقدر ما تحتاجه حالات اختبار الأصل المنعكسة فقط:
/// مخطط ومضيف ومنفذ كما في روابط الاختبار، والرابط
/// الفارغ أصل معتم لا يطابق شيئًا. مراجعة مستقلة:
/// البديل يطبّع حالة أحرف المخطط/المضيف والمنفذ
/// الافتراضي للمخطط كما يفعل تقنين Chromium، حتى لا
/// يكذب على حالات مثل `https://account.brave.com:443`.
/// تحليل Chromium الكامل (userinfo وblob والأصول
/// المعتمة وغيرها) خلف الحد ولا يدّعيه هذا البديل.
#[cfg(test)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TestOrigin {
    tuple: Option<(String, String, Option<String>)>,
}

#[cfg(test)]
impl Origin for TestOrigin {
    fn create(origin_string: &str) -> Self {
        let tuple = (|| {
            let (scheme, rest) = origin_string.split_once("://")?;
            let authority = rest.split('/').next()?;
            if scheme.is_empty() || authority.is_empty() {
                return None;
            }
            let (host, port) = match authority.rsplit_once(':') {
                Some((host, port))
                    if !port.is_empty() && port.bytes().all(|b| b.is_ascii_digit()) =>
                {
                    (host, Some(port.to_string()))
                }
                _ => (authority, None),
            };
            let scheme = scheme.to_ascii_lowercase();
            // المنفذ الافتراضي للمخطط يُحذف في تقنين
            // Chromium فلا يفرّق الأصل.
            let default_port = match scheme.as_str() {
                "http" | "ws" => Some("80"),
                "https" | "wss" => Some("443"),
                "ftp" => Some("21"),
                _ => None,
            };
            let port = port.filter(|port| Some(port.as_str()) != default_port);
            Some((scheme, host.to_ascii_lowercase(), port))
        })();
        TestOrigin { tuple }
    }

    fn is_same_origin_with(&self, other: &Self) -> bool {
        self.tuple.is_some() && self.tuple == other.tuple
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// لا اختبار أصلي لهذه النسخة؛ اختبارنا على القائمة
    /// بترتيبها وحلقة الفحص بفرعيها.
    #[test]
    fn safe_origins_in_order_and_loop_branches() {
        assert_eq!(
            K_SAFE_ORIGINS,
            [
                "https://account.brave.com",
                "https://account.bravesoftware.com",
                "https://account.brave.software",
            ]
        );
        for safe in K_SAFE_ORIGINS {
            assert!(is_safe_origin(&TestOrigin::create(safe)), "{safe}");
        }
        assert!(!is_safe_origin(&TestOrigin::create("https://brave.com")));
        // تقنين بديل الاختبار: المنفذ الافتراضي وحالة
        // الأحرف لا يفرّقان الأصل كما في Chromium، ومنفذ
        // غير افتراضي يفرّقه.
        assert!(is_safe_origin(&TestOrigin::create(
            "https://account.brave.com:443"
        )));
        assert!(is_safe_origin(&TestOrigin::create(
            "HTTPS://ACCOUNT.BRAVE.COM"
        )));
        assert!(!is_safe_origin(&TestOrigin::create(
            "https://account.brave.com:8443"
        )));
    }
}
