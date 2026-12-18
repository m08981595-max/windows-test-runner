// Copyright (c) 2026 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! `SerpMetricsService` — ترجمة حرفية إلى Rust من brave-core
//! (MPL 2.0)، commit `94b90e57081f23ad4fed2e803cd5f06a5708a85b`
//! (1.104.1)، الملفان:
//! - `components/serp_metrics/serp_metrics_service.h:18-42`
//! - `components/serp_metrics/serp_metrics_service.cc:14-31`
//!
//! قرار الخدمة مترجم حرفيًا: لا تُبنى `SerpMetrics` إلا
//! والـfeature مفعّلة، و`Get` يعيدها أو `nullptr`. وراثة
//! `KeyedService` وتسجيل الخدمة في البروفايل وربط
//! `FeatureList` خارج المكوّن (عيب SERP-05). لا إيقاف فوري
//! مباشر في هذا الملف؛ CHECK الـfeature في منشئ `SerpMetrics`.

use std::cell::RefCell;
use std::rc::Rc;

use crate::bounds::PrefService;
use crate::serp_metrics::SerpMetrics;
use crate::time_period_storage::serp_metrics_time_period_store_factory::SerpMetricsTimePeriodStoreFactory;

/// A keyed service that stores SERP metrics for a profile.
/// (`serp_metrics_service.h:21-38`)
pub struct SerpMetricsService {
    serp_metrics: Option<SerpMetrics>,
}

impl SerpMetricsService {
    /// `SerpMetricsService(PrefService& local_state, const
    /// SerpMetricsTimePeriodStoreFactory& time_period_store_factory)`
    /// (`serp_metrics_service.cc:16-23`). `feature_enabled`
    /// يقابل `base::FeatureList::IsEnabled(kSerpMetricsFeature)`
    /// و`time_period_in_days` يقابل
    /// `kSerpMetricsTimePeriodInDays.Get()` عند حد الربط.
    pub fn new(
        local_state: Rc<RefCell<dyn PrefService>>,
        time_period_store_factory: &dyn SerpMetricsTimePeriodStoreFactory,
        feature_enabled: bool,
        time_period_in_days: usize,
    ) -> SerpMetricsService {
        let serp_metrics = if feature_enabled {
            Some(SerpMetrics::new(
                local_state,
                time_period_store_factory,
                feature_enabled,
                time_period_in_days,
            ))
        } else {
            None
        };
        SerpMetricsService { serp_metrics }
    }

    /// `SerpMetrics* Get()` (`serp_metrics_service.h:34`,
    /// `.cc:27-29`): Returns `nullptr` if `SerpMetricsFeature`
    /// is disabled.
    pub fn get(&mut self) -> Option<&mut SerpMetrics> {
        self.serp_metrics.as_mut()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bounds::TestingPrefServiceSimple;
    use crate::serp_metric_type::SerpMetricType;
    use crate::serp_metrics_feature::{K_SERP_METRICS_FEATURE, K_SERP_METRICS_TIME_PERIOD_IN_DAYS};
    use crate::time_period_storage::test_support::FakeSerpMetricsTimePeriodStoreFactory;

    /// لا اختبار أصلي للخدمة؛ قرارها كما في الأصل: معطّلة
    /// تعيد nullptr ومفعّلة تبني SerpMetrics.
    #[test]
    fn service_get_reflects_feature_decision() {
        let local_state = Rc::new(RefCell::new(TestingPrefServiceSimple::new()));
        let prefs: Rc<RefCell<dyn PrefService>> = local_state;
        let factory = FakeSerpMetricsTimePeriodStoreFactory::new();

        let mut disabled = SerpMetricsService::new(
            prefs.clone(),
            &factory,
            false,
            K_SERP_METRICS_TIME_PERIOD_IN_DAYS.default_value,
        );
        assert!(disabled.get().is_none());

        let mut enabled = SerpMetricsService::new(
            prefs,
            &factory,
            K_SERP_METRICS_FEATURE.enabled_by_default,
            K_SERP_METRICS_TIME_PERIOD_IN_DAYS.default_value,
        );
        let metrics = enabled.get();
        assert!(metrics.is_some());
        if let Some(metrics) = metrics {
            metrics.record_search(SerpMetricType::Brave);
            assert_eq!(
                metrics.get_search_count_for_testing(SerpMetricType::Brave),
                1
            );
        }
    }
}
