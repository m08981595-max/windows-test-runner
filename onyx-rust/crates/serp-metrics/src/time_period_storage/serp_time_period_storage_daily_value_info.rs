// Copyright (c) 2026 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! `DailyValueInfo` — ترجمة حرفية إلى Rust من brave-core
//! (MPL 2.0)، commit `94b90e57081f23ad4fed2e803cd5f06a5708a85b`
//! (1.104.1)، الملف:
//! `components/serp_metrics/time_period_storage/serp_time_period_storage_daily_value_info.h:13-21`.
//! لا إيقاف فوري في هذا الملف.

use crate::bounds::Time;

/// A count observed on a particular calendar day.
/// (`serp_time_period_storage_daily_value_info.h:15-19`)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DailyValueInfo {
    pub time: Time,
    pub value: u64,
}

impl Default for DailyValueInfo {
    fn default() -> DailyValueInfo {
        DailyValueInfo {
            time: Time::NULL,
            value: 0,
        }
    }
}
