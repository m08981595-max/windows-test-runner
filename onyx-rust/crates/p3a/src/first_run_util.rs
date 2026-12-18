/* Copyright (c) 2022 The Brave Authors. All rights reserved.
 * Copyright (c) 2019 The Brave Authors. All rights reserved.
 * Copyright (c) 2024 The Brave Authors. All rights reserved.
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this file,
 * You can obtain one at https://mozilla.org/MPL/2.0/. */

//! أدوات أول تشغيل — ترجمة حرفية إلى Rust من brave-core
//! (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفان بترتيب الأصل وفروعهما حرفيًا:
//! - `browser/brave_stats/first_run_util.h`
//! - `browser/brave_stats/first_run_util.cc` (فرعا
//!   Android وغيره كما وردا بشرط البناء)
//! - انعكاس `browser/brave_stats/first_run_util_unittest.cc`
//!   بحالتي Android بنفس البيانات والتوقعات والترتيب؛
//!   في الأصل الحالتان تحت `BUILDFLAG(IS_ANDROID)` فقط.
//! - ثابت pref من `components/constants/pref_names.h`
//!   كما يستعمله هذا الملف فقط.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - المتغير العالمي `g_is_first_run` في فرع Android
//!   حقل في [`AndroidFirstRunState`] هنا بدل العالمية؛
//!   الفروع نفسها.
//! - `first_run::GetFirstRunSentinelCreationTime()` و
//!   `first_run::IsChromeFirstRun()` (Chromium
//!   `chrome/browser/first_run/first_run.h`، ليست في
//!   اللقطة) حد [`FirstRunSentinel`] بالعمليتين
//!   المستدعاتين؛ `base::ScopedAllowBlockingForTesting`
//!   وملف الـsentinel عند حد الربط.
//! - `base::Time::Now()` ساعة حد تمرَّر قيمتها صراحة.
//!
//! ## بند 19 — `CHECK(local_state)` في فرع Android
//! يفحص الأصل `CHECK(local_state)` في
//! `GetFirstRunTime` على Android: المستدعون يمررون
//! خدمة prefs حية، فالفراغ كسر استدعاء لا خطأ عادي.
//! محفوظ إيقافًا فوريًا `panic!` بأخذ `Option` واختبار
//! `should_panic` أسفل الملف، ولا يمتد لأي خطأ عادي.

use crate::bounds::{PrefService, Time};

/// يقابل `kReferralAndroidFirstRunTimestamp` من
/// `components/constants/pref_names.h`.
pub const K_REFERRAL_ANDROID_FIRST_RUN_TIMESTAMP: &str =
    "brave.referral_android_first_run_timestamp";

/// حد `first_run::` في Chromium لفرع غير Android
/// (انظر رأس الملف).
pub trait FirstRunSentinel {
    /// يقابل `first_run::GetFirstRunSentinelCreationTime()`.
    fn get_first_run_sentinel_creation_time(&self) -> Time;
    /// يقابل `first_run::IsChromeFirstRun()`.
    fn is_chrome_first_run(&self) -> bool;
}

/// حالة فرع Android: يقابل المتغير العالمي
/// `g_is_first_run` في النطاق المجهول (انظر رأس الملف).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct AndroidFirstRunState {
    is_first_run: bool,
}

impl AndroidFirstRunState {
    /// يقابل `ResetAndroidFirstRunStateForTesting()`.
    pub fn reset_android_first_run_state_for_testing(&mut self) {
        self.is_first_run = false;
    }

    fn get_android_first_run_time_pref_value(&self, local_state: &dyn PrefService) -> Time {
        local_state.get_time(K_REFERRAL_ANDROID_FIRST_RUN_TIMESTAMP)
    }

    fn init_android_first_run_time(&mut self, local_state: &mut dyn PrefService, now: Time) {
        if self
            .get_android_first_run_time_pref_value(local_state)
            .is_null()
        {
            local_state.set_time(K_REFERRAL_ANDROID_FIRST_RUN_TIMESTAMP, now);
            self.is_first_run = true;
        }
    }

    /// يقابل فرع Android من `GetFirstRunTime(local_state)`
    /// بفحصه وترتيبه؛ الساعة وسيط صريح (انظر الرأس).
    pub fn get_first_run_time_android(
        &mut self,
        local_state: Option<&mut dyn PrefService>,
        now: Time,
    ) -> Time {
        // CHECK(local_state) — بند 19 (انظر رأس الملف).
        let local_state = local_state.expect("CHECK failed: local_state");
        // Android doesn't use a sentinel to track first run, so we use a
        // preference instead. kReferralAndroidFirstRunTimestamp is used because
        // previously only referrals needed to know the first run value.
        self.init_android_first_run_time(local_state, now);
        self.get_android_first_run_time_pref_value(local_state)
    }

    /// يقابل فرع Android من `IsFirstRun(local_state)`
    /// بفروعه بترتيب الأصل؛ الساعة وسيط صريح.
    pub fn is_first_run_android(&mut self, local_state: &mut dyn PrefService, now: Time) -> bool {
        if self.is_first_run {
            return true;
        }
        self.init_android_first_run_time(local_state, now);
        self.is_first_run
    }
}

/// يقابل فرع غير Android من `GetFirstRunTime(local_state)`:
/// وسيط الخدمة غير مستعمل كما `[[maybe_unused]]` في
/// الأصل، والقيمة من حد الـsentinel.
pub fn get_first_run_time(sentinel: &dyn FirstRunSentinel) -> Time {
    // CreateSentinelIfNeeded() is called in chrome_browser_main.cc, making this a
    // non-blocking read of the cached sentinel value when running from production
    // code. However tests will never create the sentinel file due to being run
    // with the switches:kNoFirstRun flag, so we need to allow blocking for that.
    sentinel.get_first_run_sentinel_creation_time()
}

/// يقابل فرع غير Android من `IsFirstRun(local_state)`:
/// وسيط الخدمة غير مستعمل كما `[[maybe_unused]]` في
/// الأصل.
pub fn is_first_run(sentinel: &dyn FirstRunSentinel) -> bool {
    sentinel.is_chrome_first_run()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bounds::{Exploded, PrefRegistrySimple, TestingPrefServiceSimple};

    // يقابل FirstRunUtilTest: تسجيل pref الوقت في SetUp.
    fn registered_prefs() -> TestingPrefServiceSimple {
        let mut local_state = TestingPrefServiceSimple::new();
        local_state
            .registry()
            .register_time_pref(K_REFERRAL_ANDROID_FIRST_RUN_TIMESTAMP, Time::NULL);
        local_state
    }

    fn fixed_now() -> Time {
        Time::from_utc_exploded(&Exploded {
            year: 2024,
            month: 1,
            day_of_month: 1,
            ..Exploded::default()
        })
        .unwrap()
    }

    // انعكاس TEST_F(FirstRunUtilTest, IsFirstRunAndroid).
    #[test]
    fn is_first_run_android() {
        let mut local_state = registered_prefs();
        let mut state = AndroidFirstRunState::default();
        let now = fixed_now();
        assert!(state.is_first_run_android(&mut local_state, now));
        // Subsequent calls should succeed
        assert!(state.is_first_run_android(&mut local_state, now));

        // Mocking the start of a new process
        state.reset_android_first_run_state_for_testing();
        assert!(!state.is_first_run_android(&mut local_state, now));
        assert!(!state.is_first_run_android(&mut local_state, now));
    }

    // انعكاس TEST_F(FirstRunUtilTest, GetFirstRunTimeAndroid).
    #[test]
    fn get_first_run_time_android() {
        let mut local_state = registered_prefs();
        let mut state = AndroidFirstRunState::default();
        let now = fixed_now();
        let first_run_time = state.get_first_run_time_android(Some(&mut local_state), now);
        assert!(first_run_time >= now);

        assert_eq!(
            state.get_first_run_time_android(Some(&mut local_state), now),
            first_run_time
        );
    }

    #[test]
    #[should_panic]
    fn get_first_run_time_android_null_local_state_panics() {
        // بند 19: CHECK(local_state) إيقاف فوري.
        let mut state = AndroidFirstRunState::default();
        state.get_first_run_time_android(None, fixed_now());
    }
}
