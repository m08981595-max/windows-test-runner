/* Copyright (c) 2024 The Brave Authors. All rights reserved.
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this file,
 * You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Features خاصة بـBrave Stats — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفان بترتيب الأصل وقيمهما وفروعهما حرفيًا:
//! - `browser/brave_stats/features.h`
//! - `browser/brave_stats/features.cc`
//!
//! لا اختبار أصلي مباشر لهذه الوحدة في اللقطة؛ اختبارات
//! أسفل الملف من عندنا على التعريف وفرع القرار.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `base::FeatureList` و`BASE_DECLARE_FEATURE` و
//!   `BASE_FEATURE` (Chromium `base/feature_list.h`، ليست
//!   في اللقطة): القيمة الحالية لا تُقرأ هنا؛ المترجم هو
//!   التعريف وافتراضيه فقط، والقيمة الحالية تصل عند حد
//!   [`crate::bounds::FeatureList`].

use crate::bounds::{BaseFeature, FeatureList};

// See https://github.com/brave/brave-browser/issues/42111 for more info.

/// Report a special refcode (`HED001`) if a headless or automation
/// modes are enabled. If feature is disabled, the usage ping will not
/// be sent for these clients.
/// يقابل `BASE_FEATURE(kHeadlessRefcode,
/// "BraveStatsHeadlessRefcode",
/// base::FEATURE_ENABLED_BY_DEFAULT)`.
pub const K_HEADLESS_REFCODE_FEATURE: BaseFeature = BaseFeature {
    symbol: "kHeadlessRefcode",
    name: "BraveStatsHeadlessRefcode",
    enabled_by_default: true,
};

/// يقابل `brave_stats::features::IsHeadlessClientRefcodeEnabled()`.
pub fn is_headless_client_refcode_enabled(feature_list: &dyn FeatureList) -> bool {
    feature_list.is_enabled(&K_HEADLESS_REFCODE_FEATURE)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct FakeFeatureList(bool);

    impl FeatureList for FakeFeatureList {
        fn is_enabled(&self, feature: &BaseFeature) -> bool {
            assert_eq!(feature.symbol, "kHeadlessRefcode");
            self.0
        }
    }

    #[test]
    fn definition_and_decision() {
        const { assert!(K_HEADLESS_REFCODE_FEATURE.enabled_by_default) };
        assert_eq!(K_HEADLESS_REFCODE_FEATURE.name, "BraveStatsHeadlessRefcode");
        assert!(is_headless_client_refcode_enabled(&FakeFeatureList(true)));
        assert!(!is_headless_client_refcode_enabled(&FakeFeatureList(false)));
    }
}
