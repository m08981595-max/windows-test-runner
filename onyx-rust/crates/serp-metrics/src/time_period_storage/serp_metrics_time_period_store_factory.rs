// Copyright (c) 2026 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! واجهة `SerpMetricsTimePeriodStoreFactory` — ترجمة حرفية إلى
//! Rust من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملف:
//! `components/serp_metrics/time_period_storage/serp_metrics_time_period_store_factory.h:12-26`.
//! لا إيقاف فوري في هذا الملف.

use crate::time_period_storage::serp_metrics_time_period_store::SerpMetricsTimePeriodStore;

/// Factory which abstracts the creation of
/// `SerpMetricsTimePeriodStore` instances.
/// (`serp_metrics_time_period_store_factory.h:16-24`)
pub trait SerpMetricsTimePeriodStoreFactory {
    /// `Build(std::string_view pref_key) const`.
    fn build(&self, pref_key: &str) -> Box<dyn SerpMetricsTimePeriodStore>;
}
