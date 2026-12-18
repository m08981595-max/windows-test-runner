/* Copyright (c) 2022 The Brave Authors. All rights reserved.
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this file,
 * You can obtain one at https://mozilla.org/MPL/2.0/. */

//! أدوات SKU في الـrenderer — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفات:
//! - `components/skus/renderer/skus_utils.h`
//! - `components/skus/renderer/skus_utils.cc`
//!
//! اختبار أسفل الملف يعكس
//! `components/skus/renderer/skus_utils_unittest.cc`
//! بحالاته التسع بنفس البيانات والترتيب.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `blink::WebSecurityOrigin::Create` و
//!   `IsSameOriginWith` و`GURL` (Chromium/Blink، ليست في
//!   اللقطة): حد [`Origin`] المشترك مع نسخة common؛
//!   التحليل والتقنين والأصول المعتمة خلف الحد. تنبيه
//!   الأصل أن إنشاء `blink::WebString` خارج سياق Blink
//!   يثير DCHECK/CHECK سلوك حد الربط، لا هذه الوحدة.
//! - قائمة `WebSecurityOriginList()` الثابتة
//!   (`base::NoDestructor`) تُبنى هنا عند كل استدعاء من
//!   نفس `kSafeOrigins` وبنفس الترتيب؛ النتيجة واحدة
//!   والتخزين المؤقت عند حد الربط.
//! - نطاقات Brave باقية حرفيًا؛ خدمة الحساب على سيرفرات
//!   Brave تحتاج مقابلًا عندنا ولا تُخترع.

use crate::skus_common_utils::{Origin, K_SAFE_ORIGINS};

// This version is used in a renderer process where blink is initialized.
// For example, if you are in a render frame observer where you get the origin
// via `render_frame()->GetWebFrame()->GetSecurityOrigin()`.
//
// NOTE: You'll get DCHECK/CHECK errors for trying to create a
// `blink::WebString` if you're not in a blink context (tests are fine).
//
// For use in a non-renderer context, please see:
// `//brave/components/skus/common/skus_utils.h`
//
// See //third_party/blink/renderer/platform/weborigin/security_origin.cc
/// يقابل `IsSafeOrigin(const blink::WebSecurityOrigin&
/// origin)` بحلقته وفروعه كما في الأصل، مكررة عن نسخة
/// common كما يكررها الأصل.
pub fn is_safe_origin<O: Origin>(origin: &O) -> bool {
    // WebSecurityOriginList(): kSafeOrigins بترتيبها، كلٌّ
    // عبر WebSecurityOrigin::Create(GURL(origin_string)).
    let safe_origins: Vec<O> = K_SAFE_ORIGINS.iter().map(|s| O::create(s)).collect();
    for safe_origin in &safe_origins {
        if safe_origin.is_same_origin_with(origin) {
            return true;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::skus_common_utils::TestOrigin;

    /// انعكاس `TEST(SkusUtilsUnitTest, IsSafeOrigin)`
    /// بحالاته التسع بنفس البيانات والترتيب: ثلاث صادقة
    /// ثم ست كاذبة، و`GURL()` الفارغ في الأصل يقابله
    /// إنشاء من سلسلة فارغة في بديل الاختبار.
    #[test]
    fn is_safe_origin_reflects_original_cases() {
        assert!(is_safe_origin(&TestOrigin::create(
            "https://account.brave.com"
        )));
        assert!(is_safe_origin(&TestOrigin::create(
            "https://account.bravesoftware.com"
        )));
        assert!(is_safe_origin(&TestOrigin::create(
            "https://account.brave.software"
        )));

        assert!(!is_safe_origin(&TestOrigin::create(
            "https://a.account.brave.software"
        )));
        assert!(!is_safe_origin(&TestOrigin::create(
            "https://vpm.brave.com"
        )));
        assert!(!is_safe_origin(&TestOrigin::create("")));
        assert!(!is_safe_origin(&TestOrigin::create(
            "http://account.brave.com"
        )));
        assert!(!is_safe_origin(&TestOrigin::create("https://brave.com")));
        assert!(!is_safe_origin(&TestOrigin::create("file://brave.com")));
    }
}
