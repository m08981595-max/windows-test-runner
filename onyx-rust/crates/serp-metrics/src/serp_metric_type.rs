// Copyright (c) 2026 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! `SerpMetricType` — ترجمة حرفية إلى Rust من brave-core
//! (MPL 2.0)، commit `94b90e57081f23ad4fed2e803cd5f06a5708a85b`
//! (1.104.1)، الملف:
//! `components/serp_metrics/serp_metric_type.h:9-18`.
//!
//! القيم الأربع بترتيب الأصل؛ التمييزات الرقمية الضمنية في C++
//! (0..3) محفوظة كـ`repr(i32)` لأن ترتيب `flat_map` في
//! `serp_metrics.cc` يعتمد عليها. لا إيقاف فوري في هذا الملف.

/// `enum class SerpMetricType` (`serp_metric_type.h:11-16`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(i32)]
pub enum SerpMetricType {
    /// `SerpMetricType::kUndefined`.
    Undefined = 0,
    /// `SerpMetricType::kBrave`.
    Brave = 1,
    /// `SerpMetricType::kGoogle`.
    Google = 2,
    /// `SerpMetricType::kOther`.
    Other = 3,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// لا اختبار أصلي لهذا الملف؛ الترتيب والقيم كما في الأصل.
    #[test]
    fn metric_type_order_matches_original() {
        assert_eq!(SerpMetricType::Undefined as i32, 0);
        assert_eq!(SerpMetricType::Brave as i32, 1);
        assert_eq!(SerpMetricType::Google as i32, 2);
        assert_eq!(SerpMetricType::Other as i32, 3);
        assert!(SerpMetricType::Brave < SerpMetricType::Google);
        assert!(SerpMetricType::Google < SerpMetricType::Other);
    }
}
