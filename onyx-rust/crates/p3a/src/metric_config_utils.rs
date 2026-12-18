// Copyright (c) 2025 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! أدوات إعداد المقاييس — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفان بترتيب الأصل وفروعهما حرفيًا:
//! - `components/p3a/metric_config_utils.h`
//! - `components/p3a/metric_config_utils.cc`
//!
//! لا اختبار أصلي مباشر لهذه الوحدة في اللقطة؛ اختبارات
//! أسفل الملف من عندنا على الفروع ببيانات الجداول
//! المترجمة نفسها.
//!
//! ملاحظة ترتيب بحث الأصل محفوظة كما هي وإن اختلفت بين
//! الدالتين: `GetBaseMetricConfig` يبحث typical ثم slow
//! ثم express، و`GetBaseLogTypeForHistogram` يبحث
//! express ثم slow ثم typical.

use crate::metric_config::MetricConfig;
use crate::metric_log_type::MetricLogType;
use crate::metric_names::{
    contains, find, K_COLLECTED_EXPRESS_HISTOGRAMS, K_COLLECTED_SLOW_HISTOGRAMS,
    K_COLLECTED_TYPICAL_HISTOGRAMS,
};

// Returns the base configuration for a metric from the built-in metric arrays
// (kCollectedExpressHistograms, kCollectedTypicalHistograms,
// kCollectedSlowHistograms)
/// يقابل `GetBaseMetricConfig(histogram_name)` بفروعه
/// وترتيب بحثه في الأصل؛ `nullptr` يقابله `None`، ومنه
/// مدخل موجود بقيمة `{}` الفارغة.
pub fn get_base_metric_config(histogram_name: &str) -> Option<&'static MetricConfig> {
    let mut metric_config: Option<&'static Option<MetricConfig>> = None;

    if let Some(found) = find(K_COLLECTED_TYPICAL_HISTOGRAMS, histogram_name) {
        metric_config = Some(found);
    } else if let Some(found) = find(K_COLLECTED_SLOW_HISTOGRAMS, histogram_name) {
        metric_config = Some(found);
    } else if let Some(found) = find(K_COLLECTED_EXPRESS_HISTOGRAMS, histogram_name) {
        metric_config = Some(found);
    }
    if let Some(Some(config)) = metric_config {
        return Some(config);
    }
    None
}

// Returns the log type for a histogram from the built-in metric arrays
/// يقابل `GetBaseLogTypeForHistogram(histogram_name)`
/// بفروعه وترتيب بحثه في الأصل.
pub fn get_base_log_type_for_histogram(histogram_name: &str) -> Option<MetricLogType> {
    if contains(K_COLLECTED_EXPRESS_HISTOGRAMS, histogram_name) {
        Some(MetricLogType::KExpress)
    } else if contains(K_COLLECTED_SLOW_HISTOGRAMS, histogram_name) {
        Some(MetricLogType::KSlow)
    } else if contains(K_COLLECTED_TYPICAL_HISTOGRAMS, histogram_name) {
        Some(MetricLogType::KTypical)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base_metric_config_branches() {
        // مدخل typical بإعداد صريح.
        let config = get_base_metric_config("Brave.AIChat.ChatCount.Nebula").unwrap();
        assert!(config.ephemeral);
        assert!(config.nebula);
        // مدخل typical بقيمة {} الفارغة يعيد None.
        assert!(get_base_metric_config("Brave.Core.BookmarkCount").is_none());
        // مدخل slow بإعداد MetricConfig{} الصريح يعيد
        // الافتراضيات.
        let config = get_base_metric_config("Brave.Core.PrimaryLang").unwrap();
        assert_eq!(*config, MetricConfig::DEFAULT);
        // مدخل express بإعداد صريح.
        let config = get_base_metric_config("Brave.Search.SERPBrave").unwrap();
        assert!(config.ephemeral);
        assert!(config.priority);
        // اسم غير موجود.
        assert!(get_base_metric_config("Not.A.Brave.Metric").is_none());
    }

    #[test]
    fn base_log_type_branches() {
        assert_eq!(
            get_base_log_type_for_histogram("Brave.Core.UsageDaily"),
            Some(MetricLogType::KExpress)
        );
        assert_eq!(
            get_base_log_type_for_histogram("Brave.Core.UsageMonthly"),
            Some(MetricLogType::KSlow)
        );
        assert_eq!(
            get_base_log_type_for_histogram("Brave.Core.IsDefault"),
            Some(MetricLogType::KTypical)
        );
        assert_eq!(get_base_log_type_for_histogram("antimetric"), None);
    }
}
