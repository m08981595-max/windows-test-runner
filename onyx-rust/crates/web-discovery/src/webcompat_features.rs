// Copyright (c) 2024 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! Features خاصة بـWebCompat — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفان بترتيب الأصل وقيمهما حرفيًا:
//! - `components/webcompat/core/common/features.h`
//!   (namespace `webcompat::features`)
//! - `components/webcompat/core/common/features.cc`
//!
//! لا اختبار أصلي مباشر لهذه الوحدة في اللقطة؛ اختبار
//! أسفل الملف من عندنا على التعريف. تفعيل الـfeature في
//! اختبار الأصل `webcompat_exceptions_unittest.cc` عبر
//! `ScopedFeatureList` حد ربط لا يُنعكس هنا.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `BASE_DECLARE_FEATURE`/`BASE_FEATURE` (Chromium
//!   `base/feature_list.h`، ليست في اللقطة): القيمة
//!   الحالية عند حد الربط، والمترجم هو التعريف
//!   وافتراضيه فقط. الاسم النصي يولّده ماكرو Chromium
//!   فلا يُخترع ([`BaseFeature::name`] يساوي `None`).

use crate::web_discovery_features::BaseFeature;

// This flag enables the webcompat exceptions service, which allows
// a remote list to control site-specific exceptions to Brave features
// when required for web compatibility.

/// يقابل `kBraveWebcompatExceptionsService` بـ
/// `base::FEATURE_ENABLED_BY_DEFAULT`.
pub const K_BRAVE_WEBCOMPAT_EXCEPTIONS_SERVICE: BaseFeature = BaseFeature {
    symbol: "kBraveWebcompatExceptionsService",
    name: None,
    enabled_by_default: true,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exceptions_service_feature_enabled_by_default() {
        assert_eq!(
            K_BRAVE_WEBCOMPAT_EXCEPTIONS_SERVICE.symbol,
            "kBraveWebcompatExceptionsService"
        );
        assert_eq!(K_BRAVE_WEBCOMPAT_EXCEPTIONS_SERVICE.name, None);
        assert_eq!(
            K_BRAVE_WEBCOMPAT_EXCEPTIONS_SERVICE,
            BaseFeature {
                symbol: "kBraveWebcompatExceptionsService",
                name: None,
                enabled_by_default: true,
            }
        );
    }
}
