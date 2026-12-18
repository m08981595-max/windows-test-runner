/* Copyright (c) 2022 The Brave Authors. All rights reserved.
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this file,
 * You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Features خاصة بـP3A — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفان بترتيب الأصل وقيمهما وفروعهما حرفيًا:
//! - `components/p3a/features.h`
//! - `components/p3a/features.cc`
//!
//! لا اختبار أصلي مباشر لهذه الوحدة في اللقطة؛ اختبارات
//! أسفل الملف من عندنا على التعريف وفرع القرار.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `base::FeatureList` و`BASE_DECLARE_FEATURE` و
//!   `BASE_FEATURE` (Chromium `base/feature_list.h`، ليست
//!   في اللقطة): القيمة الحالية (field trials وتجاوزات
//!   سطر الأوامر) لا تُقرأ هنا؛ المترجم هو التعريف
//!   وافتراضيه فقط، والقيمة الحالية تصل عند حد
//!   [`crate::bounds::FeatureList`].

use crate::bounds::{BaseFeature, FeatureList};

// See https://github.com/brave/brave-browser/issues/31718 for more info.

/// Verify Constellation randomness server secure enclave certificate.
/// يقابل `BASE_FEATURE(kConstellationEnclaveAttestation,
/// "BraveP3AConstellationEnclaveAttestation",
/// base::FEATURE_DISABLED_BY_DEFAULT)`.
pub const K_CONSTELLATION_ENCLAVE_ATTESTATION: BaseFeature = BaseFeature {
    symbol: "kConstellationEnclaveAttestation",
    name: "BraveP3AConstellationEnclaveAttestation",
    enabled_by_default: false,
};

/// يقابل `p3a::features::IsConstellationEnclaveAttestationEnabled()`.
pub fn is_constellation_enclave_attestation_enabled(feature_list: &dyn FeatureList) -> bool {
    feature_list.is_enabled(&K_CONSTELLATION_ENCLAVE_ATTESTATION)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct FakeFeatureList(bool);

    impl FeatureList for FakeFeatureList {
        fn is_enabled(&self, feature: &BaseFeature) -> bool {
            assert_eq!(feature.symbol, "kConstellationEnclaveAttestation");
            self.0
        }
    }

    #[test]
    fn definition_and_decision() {
        const { assert!(!K_CONSTELLATION_ENCLAVE_ATTESTATION.enabled_by_default) };
        assert_eq!(
            K_CONSTELLATION_ENCLAVE_ATTESTATION.name,
            "BraveP3AConstellationEnclaveAttestation"
        );
        assert!(!is_constellation_enclave_attestation_enabled(
            &FakeFeatureList(false)
        ));
        assert!(is_constellation_enclave_attestation_enabled(
            &FakeFeatureList(true)
        ));
    }
}
