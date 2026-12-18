/* Copyright (c) 2019 The Brave Authors. All rights reserved.
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this file,
 * You can obtain one at https://mozilla.org/MPL/2.0/. */

//! مقاييس P3A الأساسية — ترجمة حرفية جزئية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفان بترتيب الأصل وقيمهما وفروعهما حرفيًا:
//! - `browser/p3a/p3a_core_metrics.h` (شرط سطح المكتب
//!   وواجهة `BraveWindowTracker` بقدر قراراتها)
//! - `browser/p3a/p3a_core_metrics.cc` (ثوابت الـprefs
//!   والفاصل وتعداد الدلاء وقرار اسم الـpref للملف
//!   الشخصي وقرارا `UpdateP3AValues` وتسجيل الـprefs)
//!
//! لا اختبار أصلي مباشر لهذه الوحدة في اللقطة؛ اختبارات
//! أسفل الملف من عندنا على القرارات وفرع `CHECK`.
//!
//! The class below can be used on desktop only
//! because BrowserCollectionObserver is available on desktop only
//! Brave.Core.LastTimeIncognitoUsed and
//! Brave.Core.TorEverUsed don't work on Android
//!
//! ## ما لم يُترجم (عيوب مطابقة صريحة)
//! - `BrowserCollectionObserver` و`GlobalBrowserCollection`
//!   و`BrowserWindowInterface` و`Profile` (Chromium،
//!   ليست في اللقطة): صفات الملف الشخصي الثلاث
//!   (incognito/enterprise isolated/Tor) مدخلات صريحة
//!   لقرار اسم الـpref، ومراقبة إنشاء النوافذ
//!   وتفعيلها عند حد الربط.
//! - `base::RepeatingTimer` بفاصل
//!   `kWindowUsageP3AIntervalMinutes` ونداء
//!   `UpdateP3AValues` الفوري في المنشئ عند حد الربط؛
//!   قيمة الفاصل حرفية هنا.
//! - `UMA_HISTOGRAM_ENUMERATION` و
//!   `UMA_HISTOGRAM_EXACT_LINEAR` حد الـhistogram في
//!   [`crate::bounds`] بالاسم والعينة والحد كما
//!   يمررها الأصل، ومنه حد `1` الحرفي لعينة Tor في
//!   الأصل كما هو.
//! - المفردة المسربة `g_brave_windows_tracker_instance`
//!   حالة صريحة في [`BraveWindowTrackerInstance`] بدل
//!   العالمية؛ الفروع نفسها.
//!
//! ## بند 19 — `CHECK` في `ClearInstance`
//! يفحص الأصل `CHECK(g_brave_windows_tracker_instance)`
//! قبل الحذف: مسح مفردة غير موجودة كسر استدعاء لا
//! خطأ عادي. محفوظ إيقافًا فوريًا `panic!` باختبار
//! `should_panic` أسفل الملف، ولا يمتد لأي خطأ عادي.

use crate::bounds::{
    Clock, PrefRegistrySimple, PrefService, Time, TimeDelta, UmaHistogramBoundary,
};

const K_LAST_TIME_INCOGNITO_USED: &str = "core_p3a_metrics.incognito_used_timestamp";
const K_TOR_USED: &str = "core_p3a_metrics.tor_used";

/// يقابل `kWindowUsageP3AIntervalMinutes`.
pub const K_WINDOW_USAGE_P3A_INTERVAL_MINUTES: usize = 10;

// Note: append-only enumeration! Never remove any existing values, as this enum
// is used to bucket a UMA histogram, and removing values breaks that.
// Each subsequent "bucket" doesn't include previous bucket (i.e. if the window
// was used 5 days ago, the proper bucket is |kUsedInLastWeek|, not
// |kUsedInLast28Days|.
/// يقابل `enum class WindowUsageStats` بقيمه وترتيبه؛
/// `kSize` يقابله [`WindowUsageStats::K_SIZE`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowUsageStats {
    /// يقابل `WindowUsageStats::kUsedIn24h`.
    KUsedIn24h,
    /// يقابل `WindowUsageStats::kUsedInLastWeek`.
    KUsedInLastWeek,
    /// يقابل `WindowUsageStats::kUsedInLast28Days`.
    KUsedInLast28Days,
    /// يقابل `WindowUsageStats::kEverUsed`.
    KEverUsed,
    /// يقابل `WindowUsageStats::kNeverUsed`.
    KNeverUsed,
}

impl WindowUsageStats {
    /// يقابل `WindowUsageStats::kSize`.
    pub const K_SIZE: i32 = 5;

    /// القيمة العددية كما يمررها
    /// `UMA_HISTOGRAM_ENUMERATION` في الأصل.
    pub const fn as_sample(self) -> i32 {
        match self {
            WindowUsageStats::KUsedIn24h => 0,
            WindowUsageStats::KUsedInLastWeek => 1,
            WindowUsageStats::KUsedInLast28Days => 2,
            WindowUsageStats::KEverUsed => 3,
            WindowUsageStats::KNeverUsed => 4,
        }
    }
}

/// صفات الملف الشخصي كما يقرأها
/// `GetPrefNameForProfile` في الأصل؛ كائن `Profile`
/// نفسه عند حد الربط (انظر رأس الملف).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProfileTraits {
    /// يقابل `profile->IsIncognitoProfile()`.
    pub is_incognito_profile: bool,
    /// يقابل `profile->IsEnterpriseIsolatedModeProfile()`.
    pub is_enterprise_isolated_mode_profile: bool,
    /// يقابل `profile->IsTor()`.
    pub is_tor: bool,
}

/// يقابل `GetPrefNameForProfile(profile)` في النطاق
/// المجهول بفرعه كما الأصل؛ `nullptr` يقابله `None`.
pub fn get_pref_name_for_profile(profile: ProfileTraits) -> Option<&'static str> {
    if (profile.is_incognito_profile || profile.is_enterprise_isolated_mode_profile)
        && !profile.is_tor
    {
        return Some(K_LAST_TIME_INCOGNITO_USED);
    }
    None
}

/// يقابل قرار الدلو في `UpdateP3AValues` بفروعه بترتيب
/// الأصل.
pub fn window_usage_bucket(time: Time, now: Time) -> WindowUsageStats {
    if time.is_null() {
        WindowUsageStats::KNeverUsed
    } else if now - time < TimeDelta::hours(24) {
        WindowUsageStats::KUsedIn24h
    } else if now - time < TimeDelta::days(7) {
        WindowUsageStats::KUsedInLastWeek
    } else if now - time < TimeDelta::days(28) {
        WindowUsageStats::KUsedInLast28Days
    } else {
        WindowUsageStats::KEverUsed
    }
}

/// يقابل `BraveWindowTracker::RegisterPrefs(registry)`
/// بترتيب تسجيل الأصل.
pub fn register_prefs(registry: &mut dyn PrefRegistrySimple) {
    registry.register_time_pref(K_LAST_TIME_INCOGNITO_USED, Time::NULL);
    registry.register_boolean_pref(K_TOR_USED, false);
}

/// يقابل قراري `OnBrowserCreated` و`OnBrowserActivated`
/// بقدر كتابات الـprefs؛ مراقبة النوافذ والساعة حدا
/// ربط (انظر رأس الملف).
pub fn on_browser_created(
    clock: &dyn Clock,
    local_state: &mut dyn PrefService,
    profile: ProfileTraits,
) {
    if profile.is_tor {
        local_state.set_boolean(K_TOR_USED, true);
        return;
    }
    if let Some(pref) = get_pref_name_for_profile(profile) {
        local_state.set_time(pref, clock.now());
    }
}

/// يقابل `OnBrowserActivated(browser)` بقدر كتابة
/// الـpref؛ مراقبة النوافذ والساعة حدا ربط.
pub fn on_browser_activated(
    clock: &dyn Clock,
    local_state: &mut dyn PrefService,
    profile: ProfileTraits,
) {
    if let Some(pref) = get_pref_name_for_profile(profile) {
        local_state.set_time(pref, clock.now());
    }
}

/// يقابل `UpdateP3AValues()` بترتيب تسجيل الأصل؛
/// الساعة وحد الـhistogram وسيطان صريحان.
pub fn update_p3a_values(
    clock: &dyn Clock,
    histogram: &mut dyn UmaHistogramBoundary,
    local_state: &dyn PrefService,
) {
    // Deal with the incognito window.
    let time = local_state.get_time(K_LAST_TIME_INCOGNITO_USED);
    let now = clock.now();
    let bucket = window_usage_bucket(time, now);

    histogram.uma_histogram_exact_linear(
        "Brave.Core.LastTimeIncognitoUsed",
        bucket.as_sample(),
        WindowUsageStats::K_SIZE,
    );

    // Record if the TOR window was ever used.
    // 0 -> Yes; 1 -> No.
    let tor_used = !local_state.get_boolean(K_TOR_USED);
    histogram.uma_histogram_exact_linear("Brave.Core.TorEverUsed", i32::from(tor_used), 1);
}

/// حالة المفردة المسربة `g_brave_windows_tracker_instance`
/// صراحة بدل العالمية (انظر رأس الملف).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct BraveWindowTrackerInstance {
    has_instance: bool,
}

impl BraveWindowTrackerInstance {
    /// يقابل `CreateInstance(local_state)` بقدر وجود
    /// المفردة؛ بناء المتعقب ومراقبته ومؤقته عند حد
    /// الربط، وفرع `local_state` الفارغ في المنشئ
    /// («Can happen in tests») يبقي المفردة موجودة بلا
    /// مراقبة كما الأصل.
    pub fn create_instance(&mut self) {
        self.has_instance = true;
    }

    /// يقابل `HasInstance()`.
    pub fn has_instance(&self) -> bool {
        self.has_instance
    }

    /// يقابل `ClearInstance()` بفحصه كما الأصل؛ بند 19
    /// في رأس الملف.
    pub fn clear_instance(&mut self) {
        assert!(
            self.has_instance,
            "CHECK failed: g_brave_windows_tracker_instance"
        );
        self.has_instance = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bounds::{Exploded, FakeClock, HistogramTester, TestingPrefServiceSimple};

    fn fixed_now() -> Time {
        Time::from_utc_exploded(&Exploded {
            year: 2020,
            month: 3,
            day_of_month: 31,
            ..Exploded::default()
        })
        .unwrap()
    }

    fn traits(incognito: bool, enterprise: bool, tor: bool) -> ProfileTraits {
        ProfileTraits {
            is_incognito_profile: incognito,
            is_enterprise_isolated_mode_profile: enterprise,
            is_tor: tor,
        }
    }

    #[test]
    fn pref_name_for_profile_branches() {
        assert_eq!(
            get_pref_name_for_profile(traits(true, false, false)),
            Some("core_p3a_metrics.incognito_used_timestamp")
        );
        assert_eq!(
            get_pref_name_for_profile(traits(false, true, false)),
            Some("core_p3a_metrics.incognito_used_timestamp")
        );
        assert_eq!(get_pref_name_for_profile(traits(true, false, true)), None);
        assert_eq!(get_pref_name_for_profile(traits(false, false, false)), None);
        assert_eq!(K_WINDOW_USAGE_P3A_INTERVAL_MINUTES, 10);
    }

    #[test]
    fn window_usage_bucket_branches() {
        let now = fixed_now();
        assert_eq!(
            window_usage_bucket(Time::NULL, now),
            WindowUsageStats::KNeverUsed
        );
        assert_eq!(
            window_usage_bucket(now - TimeDelta::hours(23), now),
            WindowUsageStats::KUsedIn24h
        );
        assert_eq!(
            window_usage_bucket(now - TimeDelta::hours(24), now),
            WindowUsageStats::KUsedInLastWeek
        );
        assert_eq!(
            window_usage_bucket(now - TimeDelta::days(7), now),
            WindowUsageStats::KUsedInLast28Days
        );
        assert_eq!(
            window_usage_bucket(now - TimeDelta::days(28), now),
            WindowUsageStats::KEverUsed
        );
    }

    #[test]
    fn browser_events_and_update_values() {
        let now = fixed_now();
        let clock = FakeClock { now };
        let mut local_state = TestingPrefServiceSimple::new();
        register_prefs(local_state.registry());
        let mut histogram = HistogramTester::new();

        update_p3a_values(&clock, &mut histogram, &local_state);
        histogram.expect_bucket_count("Brave.Core.LastTimeIncognitoUsed", 4, 1);
        histogram.expect_bucket_count("Brave.Core.TorEverUsed", 1, 1);

        on_browser_created(&clock, &mut local_state, traits(true, false, false));
        on_browser_created(&clock, &mut local_state, traits(false, false, true));
        update_p3a_values(&clock, &mut histogram, &local_state);
        histogram.expect_bucket_count("Brave.Core.LastTimeIncognitoUsed", 0, 1);
        histogram.expect_bucket_count("Brave.Core.TorEverUsed", 0, 1);

        on_browser_activated(&clock, &mut local_state, traits(false, false, false));
        assert_eq!(local_state.get_time(K_LAST_TIME_INCOGNITO_USED), now);
    }

    #[test]
    #[should_panic]
    fn clear_instance_without_instance_panics() {
        // بند 19: CHECK(g_brave_windows_tracker_instance)
        // إيقاف فوري.
        let mut instance = BraveWindowTrackerInstance::default();
        assert!(!instance.has_instance());
        instance.clear_instance();
    }

    #[test]
    fn create_and_clear_instance() {
        let mut instance = BraveWindowTrackerInstance::default();
        instance.create_instance();
        assert!(instance.has_instance());
        instance.clear_instance();
        assert!(!instance.has_instance());
    }
}
