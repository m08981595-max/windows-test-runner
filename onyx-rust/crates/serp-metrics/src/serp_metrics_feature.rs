// Copyright (c) 2026 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! Feature مكوّن serp_metrics — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفان:
//! - `components/serp_metrics/serp_metrics_feature.h:14-26`
//! - `components/serp_metrics/serp_metrics_feature.cc:8-12`
//!
//! `BASE_FEATURE`/`base::FeatureParam` حدود Chromium: هنا الاسم
//! كما يولّده الماكرو (حذف البادئة `k`) والحالة الافتراضية واسم
//! كل param وقيمته الافتراضية حرفيًا. القيمة الحالية (field
//! trials وتجاوزات سطر الأوامر) تصل كمدخلات عند مواضع القرار في
//! `serp_metrics`/`serp_metrics_service`؛ ربط `FeatureList`
//! الحقيقي لم يُترجم (عيب SERP-05). لا إيقاف فوري في هذا الملف.

/// يقابل `base::Feature` بقدر ما يعلنه هذا الملف: الاسم
/// والحالة الافتراضية.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BaseFeature {
    pub name: &'static str,
    pub enabled_by_default: bool,
}

/// `BASE_DECLARE_FEATURE(kSerpMetricsFeature)`
/// (`serp_metrics_feature.h:16`) و
/// `BASE_FEATURE(kSerpMetricsFeature, base::FEATURE_ENABLED_BY_DEFAULT)`
/// (`serp_metrics_feature.cc:10`).
pub const K_SERP_METRICS_FEATURE: BaseFeature = BaseFeature {
    name: "SerpMetricsFeature",
    enabled_by_default: true,
};

/// يقابل `base::FeatureParam<size_t>` بقدر إعلانه هنا.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FeatureParamUsize {
    pub feature: BaseFeature,
    pub param_name: &'static str,
    pub default_value: usize,
}

/// يقابل `base::FeatureParam<bool>` بقدر إعلانه هنا.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FeatureParamBool {
    pub feature: BaseFeature,
    pub param_name: &'static str,
    pub default_value: bool,
}

// Ideally this would be `base::FeatureParam<base::TimeDelta>`, but
// that type is not currently supported for `TimePeriodStorage`.
/// `kSerpMetricsTimePeriodInDays{&kSerpMetricsFeature,
/// "time_period_in_days", 28}` (`serp_metrics_feature.h:20-21`).
pub const K_SERP_METRICS_TIME_PERIOD_IN_DAYS: FeatureParamUsize = FeatureParamUsize {
    feature: K_SERP_METRICS_FEATURE,
    param_name: "time_period_in_days",
    default_value: 28,
};

/// `kSerpMetricsP3A{&kSerpMetricsFeature, "p3a", true}`
/// (`serp_metrics_feature.h:23-24`).
pub const K_SERP_METRICS_P3A: FeatureParamBool = FeatureParamBool {
    feature: K_SERP_METRICS_FEATURE,
    param_name: "p3a",
    default_value: true,
};

#[cfg(test)]
mod tests {
    use super::*;

    /// لا اختبار أصلي لهذا الملف؛ اختبارات الأصل تفعّل الـfeature
    /// بـ`ScopedFeatureList` مع `time_period_in_days=7`، وهو ما
    /// يقابله تمرير القيم عند مواضع القرار.
    #[test]
    fn feature_and_params_match_original() {
        assert_eq!(K_SERP_METRICS_FEATURE.name, "SerpMetricsFeature");
        const { assert!(K_SERP_METRICS_FEATURE.enabled_by_default) };
        assert_eq!(
            K_SERP_METRICS_TIME_PERIOD_IN_DAYS.param_name,
            "time_period_in_days"
        );
        assert_eq!(K_SERP_METRICS_TIME_PERIOD_IN_DAYS.default_value, 28);
        assert_eq!(K_SERP_METRICS_P3A.param_name, "p3a");
        const { assert!(K_SERP_METRICS_P3A.default_value) };
    }
}
