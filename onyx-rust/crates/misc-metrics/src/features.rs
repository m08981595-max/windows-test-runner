// Copyright (c) 2026 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! Features المكوّن — ترجمة حرفية إلى Rust من brave-core
//! (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1):
//! `components/misc_metrics/features.{h,cc}` بترتيب
//! الأصل. `BASE_FEATURE`/`base::FeatureParam` حدود
//! Chromium؛ هنا الاسم والحالة الافتراضية واسم الـparam
//! وقيمته حرفيًا، وقراءة التجاوزات من سطر الأوامر/
//! التجارب ربط إنتاجي (عيب MISC-01). مستهلكا الـfeature
//! (بصمة الإدخال وcaptcha) خارج هذا المكوّن ولم يُترجما
//! هنا (عيب MISC-04). وفق SPEC-AR.md بنود 13–20؛
//! لا إيقاف فوري في هذا الملف.

use crate::bounds::TimeDelta;

/// يقابل `base::Feature` بقدر ما يعلنه هذا الملف: الاسم
/// كما يولّده `BASE_FEATURE(kFingerprintInputMetrics, …)`
/// (حذف البادئة `k`) والحالة الافتراضية.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BaseFeature {
    pub name: &'static str,
    pub enabled_by_default: bool,
}

/// Enables periodic collection and reporting of browser
/// fingerprint input stability metrics.
/// `BASE_FEATURE(kFingerprintInputMetrics,
/// base::FEATURE_DISABLED_BY_DEFAULT)`.
pub const K_FINGERPRINT_INPUT_METRICS: BaseFeature = BaseFeature {
    name: "FingerprintInputMetrics",
    enabled_by_default: false,
};

/// Enables daily collection of captcha related metrics.
/// `BASE_FEATURE(kCaptchaMetricsCollection,
/// base::FEATURE_DISABLED_BY_DEFAULT)`.
pub const K_CAPTCHA_METRICS_COLLECTION: BaseFeature = BaseFeature {
    name: "CaptchaMetricsCollection",
    enabled_by_default: false,
};

/// يقابل `base::FeatureParam<base::TimeDelta>` بقدر
/// إعلانه هنا: الـfeature المالكة واسم الـparam وقيمته
/// الافتراضية.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FeatureParamTimeDelta {
    pub feature: BaseFeature,
    pub param_name: &'static str,
    pub default_value: TimeDelta,
}

/// The interval between executions of the fingerprint
/// stability script in the renderer.
/// `kFingerprintInputRendererInterval{&kFingerprintInputMetrics,
/// "renderer_interval", base::Hours(5)}`.
pub const K_FINGERPRINT_INPUT_RENDERER_INTERVAL: FeatureParamTimeDelta = FeatureParamTimeDelta {
    feature: K_FINGERPRINT_INPUT_METRICS,
    param_name: "renderer_interval",
    default_value: TimeDelta::hours(5),
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[allow(clippy::assertions_on_constants)]
    fn features_match_original() {
        // من عندنا: لا اختبار أصل لهذا الملف؛ القيم حرفية.
        assert_eq!(K_FINGERPRINT_INPUT_METRICS.name, "FingerprintInputMetrics");
        assert!(!K_FINGERPRINT_INPUT_METRICS.enabled_by_default);
        assert_eq!(
            K_CAPTCHA_METRICS_COLLECTION.name,
            "CaptchaMetricsCollection"
        );
        assert!(!K_CAPTCHA_METRICS_COLLECTION.enabled_by_default);
        assert_eq!(
            K_FINGERPRINT_INPUT_RENDERER_INTERVAL.param_name,
            "renderer_interval"
        );
        assert_eq!(
            K_FINGERPRINT_INPUT_RENDERER_INTERVAL.default_value,
            TimeDelta::hours(5)
        );
    }
}
