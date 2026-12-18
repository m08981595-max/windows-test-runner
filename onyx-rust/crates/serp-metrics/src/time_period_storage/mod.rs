// Copyright (c) 2026 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! `time_period_storage` — ترجمة حرفية إلى Rust من brave-core
//! (MPL 2.0)، commit `94b90e57081f23ad4fed2e803cd5f06a5708a85b`
//! (1.104.1)، `components/serp_metrics/time_period_storage/`.
//! خريطة الملفات والعيوب وجدول مواضع الإيقاف في
//! `docs/WAVE13-SERP-METRICS-AR.md`.

pub mod serp_metrics_pref_time_period_store;
pub mod serp_metrics_pref_time_period_store_factory;
pub mod serp_metrics_time_period_storage;
pub mod serp_metrics_time_period_store;
pub mod serp_metrics_time_period_store_factory;
pub mod serp_time_period_storage_daily_value_info;
#[cfg(any(test, feature = "test-support"))]
pub mod test_support;
