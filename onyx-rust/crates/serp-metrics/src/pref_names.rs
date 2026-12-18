// Copyright (c) 2026 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! أسماء prefs مكوّن serp_metrics — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)، الملف:
//! `components/serp_metrics/pref_names.h:11-29`.
//!
//! الثوابت الثلاثة بترتيب الأصل وقيمها حرفيًا. تسجيلها في
//! `PrefRegistrySimple` خارج هذا الملف في الأصل (لا دالة تسجيل
//! هنا)، فلا يُخترع. لا إيقاف فوري في هذا الملف.

/// `serp_metrics::prefs::kDeprecatedSerpMetricsTimePeriodStorage`
/// (`pref_names.h:16-17`). Deprecated in 2026-03. When removing
/// the preference, also remove the
/// `MaybeMigrateSerpMetricsToProfileAttributes` function.
pub const K_DEPRECATED_SERP_METRICS_TIME_PERIOD_STORAGE: &str = "brave.stats.serp_metrics";

/// `serp_metrics::prefs::kLastReportedAt` (`pref_names.h:19-20`).
pub const K_LAST_REPORTED_AT: &str = "brave.serp_metrics.last_reported_at";

/// `serp_metrics::prefs::kP3ALastReportedAtDict`
/// (`pref_names.h:26-27`). Updated by `SerpMetricsP3A` whenever a
/// P3A SERP metric is cycled (i.e. its value has been sent). Each
/// metric has its own last-reported time stored as a dict entry
/// keyed by the histogram name. Used as the stale-window cutoff
/// for the `SERPStale` P3A metric.
pub const K_P3A_LAST_REPORTED_AT_DICT: &str = "brave.serp_metrics.p3a_last_reported_at";

#[cfg(test)]
mod tests {
    use super::*;

    /// لا اختبار أصلي لهذا الملف؛ القيم حرفية بترتيب الأصل.
    #[test]
    fn pref_names_match_original() {
        assert_eq!(
            K_DEPRECATED_SERP_METRICS_TIME_PERIOD_STORAGE,
            "brave.stats.serp_metrics"
        );
        assert_eq!(K_LAST_REPORTED_AT, "brave.serp_metrics.last_reported_at");
        assert_eq!(
            K_P3A_LAST_REPORTED_AT_DICT,
            "brave.serp_metrics.p3a_last_reported_at"
        );
    }
}
