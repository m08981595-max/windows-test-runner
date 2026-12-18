// Copyright (c) 2026 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! دعم اختبار time_period_storage وserp_metrics — ترجمة حرفية
//! إلى Rust من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفات:
//! - `components/serp_metrics/test/fake_serp_metrics_time_period_store.h:16-58`
//! - `components/serp_metrics/test/fake_serp_metrics_time_period_store.cc:13-33`
//! - `components/serp_metrics/test/timezone_test_util.h:15-40`
//! - `components/serp_metrics/time_period_storage/test/scoped_timezone_for_testing.h:15-37`
//!
//! المنطقة الزمنية هنا جدول إزاحات `bounds` لمناطق الاختبارات
//! فقط، لا libc/ICU بقاعدة IANA كاملة (عيب SERP-06). لا إيقاف
//! فوري في هذا الملف.

use crate::bounds::{set_local_timezone, ListValue};
use crate::time_period_storage::serp_metrics_time_period_store::SerpMetricsTimePeriodStore;
use crate::time_period_storage::serp_metrics_time_period_store_factory::SerpMetricsTimePeriodStoreFactory;

/// In-memory `SerpMetricsTimePeriodStore` for use in tests.
/// (`fake_serp_metrics_time_period_store.h:20-40`)
#[derive(Default)]
pub struct FakeSerpMetricsTimePeriodStore {
    list: ListValue,
}

impl FakeSerpMetricsTimePeriodStore {
    pub fn new() -> FakeSerpMetricsTimePeriodStore {
        FakeSerpMetricsTimePeriodStore::default()
    }
}

impl SerpMetricsTimePeriodStore for FakeSerpMetricsTimePeriodStore {
    /// `Get()` (`fake_serp_metrics_time_period_store.cc:15-17`):
    /// يعيد `&list_` في الأصل؛ هنا نسخة بنفس القيم.
    fn get(&self) -> Option<ListValue> {
        Some(self.list.clone())
    }

    /// `Set(base::ListValue list)`
    /// (`fake_serp_metrics_time_period_store.cc:19-21`).
    fn set(&mut self, list: ListValue) {
        self.list = list;
    }

    /// `Clear()` (`fake_serp_metrics_time_period_store.cc:23-25`):
    /// `list_.clear()` — القائمة تبقى موجودة فارغة، فـ`Get`
    /// يعيد قائمة فارغة لا `nullptr`.
    fn clear(&mut self) {
        self.list = ListValue::new();
    }
}

/// `SerpMetricsTimePeriodStoreFactory` that builds
/// `FakeSerpMetricsTimePeriodStore` instances.
/// (`fake_serp_metrics_time_period_store.h:42-58`)
#[derive(Default)]
pub struct FakeSerpMetricsTimePeriodStoreFactory;

impl FakeSerpMetricsTimePeriodStoreFactory {
    pub fn new() -> FakeSerpMetricsTimePeriodStoreFactory {
        FakeSerpMetricsTimePeriodStoreFactory
    }
}

impl SerpMetricsTimePeriodStoreFactory for FakeSerpMetricsTimePeriodStoreFactory {
    /// `Build(std::string_view /*pref_key*/) const`
    /// (`fake_serp_metrics_time_period_store.cc:27-31`).
    fn build(&self, _pref_key: &str) -> Box<dyn SerpMetricsTimePeriodStore> {
        Box::new(FakeSerpMetricsTimePeriodStore::new())
    }
}

/// Representative IANA time zone identifiers spanning the full UTC
/// offset range (UTC−11 to UTC+13), DST/no-DST, whole-hour, and
/// fractional-hour offsets. (`timezone_test_util.h:19-28`)
pub const K_TIMEZONES: [&str; 8] = [
    "Pacific/Pago_Pago", // UTC−11, no DST.
    "America/New_York",  // UTC−5/−4, DST, Northern Hemisphere.
    "America/St_Johns",  // UTC−3:30/−2:30, DST, fractional offset.
    "UTC",               // UTC±0, no DST.
    "Europe/Paris",      // UTC+1/+2, DST, Northern Hemisphere.
    "Asia/Kolkata",      // UTC+5:30, no DST, fractional offset.
    "Asia/Tokyo",        // UTC+9, no DST, whole-hour offset.
    "Pacific/Auckland",  // UTC+12/+13, DST, Southern Hemisphere.
];

/// Sanitizes an IANA time zone identifier into a valid GTest
/// parameter name. GTest requires names matching [a-zA-Z0-9_], so
/// '/' is removed; '_' is also removed for cleaner output (e.g.
/// "America/New_York" to "AmericaNewYork").
/// (`timezone_test_util.h:30-38`)
pub fn timezone_test_param_name(timezone_id: &str) -> String {
    timezone_id.replace(['/', '_'], "")
}

/// Overrides both the libc and ICU timezones for the duration of a
/// test scope. Chromium date operations use both, so setting only
/// one produces inconsistent results for callers of
/// `LocalMidnight()` and ICU date formatting functions.
/// (`scoped_timezone_for_testing.h:17-35`) هنا يضبط جدول إزاحات
/// `bounds` لهذا الخيط ويعيد السابق عند انتهاء النطاق.
pub struct ScopedTimezoneForTesting {
    timezone: String,
    previous: String,
}

impl ScopedTimezoneForTesting {
    pub fn new(timezone_id: &str) -> ScopedTimezoneForTesting {
        let previous = set_local_timezone(timezone_id);
        ScopedTimezoneForTesting {
            timezone: timezone_id.to_string(),
            previous,
        }
    }

    pub fn timezone(&self) -> &str {
        &self.timezone
    }
}

impl Drop for ScopedTimezoneForTesting {
    fn drop(&mut self) {
        set_local_timezone(&self.previous);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// لا اختبار أصلي مباشر؛ أسماء المعاملات كما في الأصل.
    #[test]
    fn timezone_param_names_match_original() {
        assert_eq!(
            timezone_test_param_name("America/New_York"),
            "AmericaNewYork"
        );
        assert_eq!(K_TIMEZONES.len(), 8);
    }
}
