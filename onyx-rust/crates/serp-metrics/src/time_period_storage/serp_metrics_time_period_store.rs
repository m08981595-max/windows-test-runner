// Copyright (c) 2026 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! واجهة `SerpMetricsTimePeriodStore` — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملف:
//! `components/serp_metrics/time_period_storage/serp_metrics_time_period_store.h:13-32`.
//! لا إيقاف فوري في هذا الملف.

use crate::bounds::ListValue;

/// An interface for classes that store list of time period values
/// for a `SerpMetricsTimePeriodStorage`.
/// (`serp_metrics_time_period_store.h:15-30`)
pub trait SerpMetricsTimePeriodStore {
    /// Returns a pointer to a list of time period values. Returned
    /// pointer shouldn't be cached because it may be invalidated
    /// by the time it's used. هنا نسخة مملوكة بنفس القيم بدل
    /// المؤشر، و`None` يقابل `nullptr`.
    fn get(&self) -> Option<ListValue>;

    /// Sets a list of time period values.
    fn set(&mut self, list: ListValue);

    /// Clears the list of time period values.
    fn clear(&mut self);
}
