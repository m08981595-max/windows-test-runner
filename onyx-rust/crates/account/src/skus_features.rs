/* Copyright (c) 2021 The Brave Authors. All rights reserved.
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this file,
 * You can obtain one at http://mozilla.org/MPL/2.0/. */

//! Features خاصة بـSKU — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفات:
//! - `components/skus/common/features.h`
//! - `components/skus/common/features.cc`
//!
//! لا اختبار أصلي لهذه الوحدة في اللقطة؛ اختبار أسفل
//! الملف من عندنا على الافتراضي كما هو.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `BASE_DECLARE_FEATURE`/`BASE_FEATURE` و
//!   `base::FeatureList` (Chromium `base/feature_list.h`،
//!   ليست في اللقطة): القيمة الحالية خلف حد
//!   [`crate::bounds::FeatureList`]، واسم الـfeature
//!   النصي يولّده الماكرو خارج اللقطة فلا يُخترع؛
//!   المحفوظ رمز الأصل `kSkusFeature` وافتراضيه المفعّل.
//!   تضمين `build/build_config.h` في `features.cc` بلا
//!   استعمال في الملف، فلا مقابل له.

use crate::bounds::BaseFeature;

// If enabled, this will expose JavaScript methods to domains to pages in a
// Brave curated allow-list. The first use-case is on `account.brave.com`
// where the browser can participate in the credentialing process. When the
// page calls the methods (from JavaScript), it'll invoke the browser's
// implementation which allows for safe credential interception.
/// يقابل `kSkusFeature` في `skus::features`:
/// `FEATURE_ENABLED_BY_DEFAULT`.
pub const K_SKUS_FEATURE: BaseFeature = BaseFeature {
    symbol: "kSkusFeature",
    enabled_by_default: true,
};

#[cfg(test)]
mod tests {
    use super::*;

    /// لا اختبار أصلي؛ اختبارنا على الافتراضي كما هو.
    #[test]
    fn skus_feature_default() {
        assert_eq!(K_SKUS_FEATURE.symbol, "kSkusFeature");
        const { assert!(K_SKUS_FEATURE.enabled_by_default) };
    }
}
