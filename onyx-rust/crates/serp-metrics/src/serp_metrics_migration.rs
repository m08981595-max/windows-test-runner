// Copyright (c) 2026 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! هجرة serp_metrics — ترجمة حرفية إلى Rust من brave-core
//! (MPL 2.0)، commit `94b90e57081f23ad4fed2e803cd5f06a5708a85b`
//! (1.104.1)، الملفان:
//! - `components/serp_metrics/serp_metrics_migration.h:15-27`
//! - `components/serp_metrics/serp_metrics_migration.cc:14-42`
//!
//! `PrefService` و`base::Time` حدود في `bounds`. لا إيقاف فوري
//! في هذا الملف: فشل تحليل التاريخ في الأصل يعيد `Time::Now()`
//! ولا يوقف، وهنا كذلك.

use crate::bounds::{PrefService, Time};

/// `kLastCheckYMD` من `components/constants/pref_names.h:22`
/// (خارج المكوّن، يستورده `serp_metrics_migration.cc:11`).
pub const K_LAST_CHECK_YMD: &str = "brave.stats.last_check_ymd";

/// `GetMigrationStaleBoundaryFromLastCheckYMD(const PrefService&
/// local_state)` (`serp_metrics_migration.h:17-25`,
/// `.cc:16-40`): Called during migration to derive the
/// stale-period boundary from `kLastCheckYMD` when
/// `kLastReportedAt` has not yet been written. The day boundary
/// approximation may cause under counting on the first reporting
/// cycle after migration. Returns `base::Time::Now()` on parse
/// failure to avoid double reporting. This suppresses accumulated
/// metrics for corrupt pref data; returning `{}` would instead
/// overreport all prior history.
pub fn get_migration_stale_boundary_from_last_check_ymd(local_state: &dyn PrefService) -> Time {
    let last_check_ymd = local_state.get_string(K_LAST_CHECK_YMD);
    if last_check_ymd.is_empty() {
        // If never checked, assume the full time period.
        return Time::NULL;
    }

    // `kLastCheckYMD` was written as a local calendar date, so for
    // UTC+N clients who ping before UTC midnight the stale
    // boundary may be one UTC day late. This is a one-time
    // migration artefact; once `kLastReportedAt` is written after
    // the first ping under the new scheme this path is never
    // taken again.
    let Some(last_checked_at) = Time::from_utc_string(&last_check_ymd) else {
        // If we can't parse the last check date, return the
        // current time to avoid double reporting of previous
        // searches.
        return Time::now();
    };

    // Searches recorded on the day of `kLastCheckYMD` have not yet
    // been reported, so the stale period begins at UTC midnight
    // of that day.
    last_checked_at.utc_midnight()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bounds::{set_mock_now, TestingPrefServiceSimple};

    /// لا اختبار أصلي مباشر لهذه الدالة؛ تُختبر عبر
    /// `serp_metrics_unittest.cc` و
    /// `serp_metrics_last_reported_at_pref_migration_unittest.cc`
    /// منعكسة في `serp_metrics`. هنا فروعها الثلاثة صراحة.
    #[test]
    fn migration_boundary_branches() {
        let mut local_state = TestingPrefServiceSimple::new();
        local_state.register_string_pref(K_LAST_CHECK_YMD, "");
        // فارغ: الفترة كاملة (وقت فارغ).
        assert_eq!(
            get_migration_stale_boundary_from_last_check_ymd(&local_state),
            Time::NULL
        );
        // تاريخ صالح: منتصف ليله UTC.
        local_state.set_string(K_LAST_CHECK_YMD, "2050-01-04");
        assert_eq!(
            get_migration_stale_boundary_from_last_check_ymd(&local_state),
            Time::from_utc_string("2050-01-04 00:00:00").unwrap_or(Time::NULL)
        );
        // غير قابل للتحليل: الآن.
        let now = Time::from_utc_string("2050-01-04 12:35:56").unwrap_or(Time::NULL);
        set_mock_now(Some(now));
        local_state.set_string(K_LAST_CHECK_YMD, "invalid");
        assert_eq!(
            get_migration_stale_boundary_from_last_check_ymd(&local_state),
            now
        );
        set_mock_now(None);
    }
}
