// Copyright (c) 2022 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! استخدام المتصفح العام — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1):
//! `components/misc_metrics/general_browser_usage.{h,cc}`
//! بترتيب الأصل وفروعه، وانعكاس
//! `general_browser_usage_unittest.cc` بحالاته الأربع
//! بنفس البيانات والتوقعات والترتيب (مؤقّت 10 دقائق في
//! الأصل يقابله استدعاء `Update` مرة كل يوم في
//! الاختبار؛ حارس `last_report` يجعل عدّات DayZero
//! اليومية مطابقة، وعدّات WeeklyUsage في الأصل حدود
//! دنيا لا قيم دقيقة). `ISOWeeklyStorage` و
//! `SetCustomAttribute` حدّان بأسماء الأصل. وفق
//! SPEC-AR.md بنود 13–20؛ لا NOTREACHED/CHECK/DCHECK
//! في هذا الملف، وخارج نافذة 30 يومًا أو متغير فارغ
//! أخطاء عادية كما الأصل بلا إيقاف.

use crate::bounds::{
    ClockHandle, CustomAttributesHandle, HistogramHandle, IsoWeeklyStorageBoundary, PrefHandle,
    PrefRegistrySimple, Time, TimeDelta, TimerHandle,
};
use crate::bucket;
use crate::pref_names::{
    K_MISC_METRICS_BROWSER_USAGE_LIST, K_MISC_METRICS_DAY_ZERO_VARIANT_AT_INSTALL,
    K_MISC_METRICS_LAST_DAY_ZERO_REPORT,
};

/// `kWeeklyUseHistogramName`.
pub const K_WEEKLY_USE_HISTOGRAM_NAME: &str = "Brave.Core.WeeklyUsage";
/// `kProfileCountHistogramName`.
pub const K_PROFILE_COUNT_HISTOGRAM_NAME: &str = "Brave.Core.ProfileCount";
/// `kDayZeroVariantHistogramName`.
pub const K_DAY_ZERO_VARIANT_HISTOGRAM_NAME: &str = "Brave.DayZero.Variant";
/// `kDayZeroAttributeName`.
pub const K_DAY_ZERO_ATTRIBUTE_NAME: &str = "day_zero";
// TODO(djandries): remove this metric when Nebula experiment is over
/// `kWeeklyUseNebulaHistogramName`.
pub const K_WEEKLY_USE_NEBULA_HISTOGRAM_NAME: &str = "Brave.Core.WeeklyUsage.Nebula";

/// `kReportInterval`.
const K_REPORT_INTERVAL: TimeDelta = TimeDelta::minutes(10);
// خارج Android في الأصل:
/// `kProfileCountBuckets`.
const K_PROFILE_COUNT_BUCKETS: [i32; 5] = [0, 1, 2, 3, 5];

/// يقابل `GeneralBrowserUsage`.
pub struct GeneralBrowserUsage {
    local_state: PrefHandle,
    clock: ClockHandle,
    histogram: HistogramHandle,
    custom_attributes: CustomAttributesHandle,
    timer: TimerHandle,
    is_android: bool,
    first_run_time: Time,
    usage_storage: Box<dyn IsoWeeklyStorageBoundary>,
}

impl GeneralBrowserUsage {
    /// يقابل المنشئ بفروعه بترتيب الأصل ثم `Update()`.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        local_state: PrefHandle,
        clock: ClockHandle,
        histogram: HistogramHandle,
        custom_attributes: CustomAttributesHandle,
        timer: TimerHandle,
        is_android: bool,
        usage_storage: Box<dyn IsoWeeklyStorageBoundary>,
        day_zero_experiment_variant: Option<String>,
        is_first_run: bool,
        first_run_time: Time,
    ) -> Self {
        let mut usage = GeneralBrowserUsage {
            local_state,
            clock,
            histogram,
            custom_attributes,
            timer,
            is_android,
            first_run_time,
            usage_storage,
        };
        if is_first_run {
            if let Some(variant) = day_zero_experiment_variant {
                usage
                    .local_state
                    .borrow_mut()
                    .set_string(K_MISC_METRICS_DAY_ZERO_VARIANT_AT_INSTALL, &variant);
            }
        }
        if usage.first_run_time.is_null() {
            usage.first_run_time = usage.clock.now();
        }
        usage.update();
        usage
    }

    /// يقابل `RegisterPrefs(registry)` بترتيب الأصل.
    pub fn register_prefs(registry: &mut dyn PrefRegistrySimple) {
        registry.register_list_pref(K_MISC_METRICS_BROWSER_USAGE_LIST);
        registry.register_string_pref(K_MISC_METRICS_DAY_ZERO_VARIANT_AT_INSTALL, "");
        registry.register_time_pref(K_MISC_METRICS_LAST_DAY_ZERO_REPORT, Time::NULL);
    }

    /// يقابل `ReportWeeklyUse()`.
    fn report_weekly_use(&mut self) {
        self.usage_storage.replace_todays_value_if_greater(1);
        let sum = self.usage_storage.get_last_iso_week_sum() as i32;
        self.histogram
            .borrow_mut()
            .uma_histogram_exact_linear(K_WEEKLY_USE_HISTOGRAM_NAME, sum, 8);

        // TODO(djandries): remove the following report when
        // Nebula experiment is over
        self.histogram.borrow_mut().uma_histogram_exact_linear(
            K_WEEKLY_USE_NEBULA_HISTOGRAM_NAME,
            sum,
            8,
        );
    }

    /// يقابل `ReportInstallTime()` بفروعه بترتيب الأصل.
    fn report_install_time(&mut self) {
        let now = self.clock.now();
        let days_since_install = (now - self.first_run_time).in_days_floored();
        if !(0..=30).contains(&days_since_install) {
            self.custom_attributes
                .borrow_mut()
                .set_custom_attribute(K_DAY_ZERO_ATTRIBUTE_NAME, None);
            return;
        }
        let start_of_report_day = self.first_run_time + TimeDelta::days(days_since_install);
        let last_report = self
            .local_state
            .borrow()
            .get_time(K_MISC_METRICS_LAST_DAY_ZERO_REPORT);
        if last_report >= start_of_report_day {
            return;
        }
        let day_zero_variant = self
            .local_state
            .borrow()
            .get_string(K_MISC_METRICS_DAY_ZERO_VARIANT_AT_INSTALL);
        if day_zero_variant.is_empty() {
            self.custom_attributes
                .borrow_mut()
                .set_custom_attribute(K_DAY_ZERO_ATTRIBUTE_NAME, None);
            return;
        }
        // `base::ToLowerASCII`.
        let day_zero_variant_lower = day_zero_variant.to_ascii_lowercase();
        // Get index of first char (0-25 for a-z)
        let variant_index = i32::from(day_zero_variant_lower.as_bytes()[0]) - i32::from(b'a');
        if variant_index < 0 {
            return;
        }
        self.local_state
            .borrow_mut()
            .set_time(K_MISC_METRICS_LAST_DAY_ZERO_REPORT, now);
        self.histogram.borrow_mut().uma_histogram_exact_linear(
            K_DAY_ZERO_VARIANT_HISTOGRAM_NAME,
            variant_index,
            31,
        );
        self.custom_attributes
            .borrow_mut()
            .set_custom_attribute(K_DAY_ZERO_ATTRIBUTE_NAME, Some(&day_zero_variant_lower));
    }

    /// يقابل `ReportProfileCount(count)` (خارج Android في
    /// الأصل؛ على Android جسم فارغ).
    pub fn report_profile_count(&self, count: usize) {
        if self.is_android {
            return;
        }
        bucket::record_to_histogram_bucket(
            &mut *self.histogram.borrow_mut(),
            K_PROFILE_COUNT_HISTOGRAM_NAME,
            &K_PROFILE_COUNT_BUCKETS,
            count as i32,
        );
    }

    /// يقابل `SetUpUpdateTimer()`.
    fn set_up_update_timer(&self) {
        self.timer
            .borrow_mut()
            .start_at(self.clock.now() + K_REPORT_INTERVAL);
    }

    /// يقابل `Update()`؛ عامة هنا لأن تنفيذ المؤقّت حدّ
    /// ربط والاختبارات تستدعيها كما يطلقها المؤقّت في
    /// الأصل.
    pub fn update(&mut self) {
        self.report_weekly_use();
        self.report_install_time();

        self.set_up_update_timer();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bounds::{
        Clock, FakeClock, FakeIsoWeeklyStorage, FakeWallClockTimer, HistogramTester,
        TestEventRelayObserver, TestingPrefService,
    };
    use std::cell::RefCell;
    use std::rc::Rc;

    // يقابل GeneralBrowserUsageUnitTest: يبدأ الاختبار
    // يوم اثنين (SetUp في الأصل يتقدم لأقرب اثنين).
    // 2023-11-13 اثنين UTC.
    const MONDAY: i64 = 1_699_833_600_000_000;

    struct Fixture {
        clock: FakeClock,
        local_state: Rc<RefCell<TestingPrefService>>,
        tester: Rc<RefCell<HistogramTester>>,
        relay: Rc<RefCell<TestEventRelayObserver>>,
        usage: Option<GeneralBrowserUsage>,
    }

    impl Fixture {
        fn new() -> Self {
            let local_state = Rc::new(RefCell::new(TestingPrefService::new()));
            GeneralBrowserUsage::register_prefs(&mut *local_state.borrow_mut());
            Fixture {
                clock: FakeClock::new(Time::from_micros_since_unix_epoch(MONDAY)),
                local_state,
                tester: Rc::new(RefCell::new(HistogramTester::new())),
                relay: Rc::new(RefCell::new(TestEventRelayObserver::new())),
                usage: None,
            }
        }

        fn set_up_usage(
            &mut self,
            day_zero_variant: Option<&str>,
            is_first_run: bool,
            first_run_time: Time,
        ) {
            let clock_handle: ClockHandle = Rc::new(self.clock.clone());
            let storage = Box::new(FakeIsoWeeklyStorage::new(
                clock_handle.clone(),
                K_MISC_METRICS_BROWSER_USAGE_LIST,
            ));
            self.usage = Some(GeneralBrowserUsage::new(
                self.local_state.clone() as PrefHandle,
                clock_handle,
                self.tester.clone() as HistogramHandle,
                self.relay.clone() as CustomAttributesHandle,
                Rc::new(RefCell::new(FakeWallClockTimer::new())) as TimerHandle,
                false,
                storage,
                day_zero_variant.map(str::to_string),
                is_first_run,
                first_run_time,
            ));
        }

        /// تقدم أيام مع إطلاق Update مرة كل يوم (مؤقّت
        /// الأصل كل 10 دقائق؛ حارس التقرير اليومي يجعل
        /// النتيجة نفسها).
        fn fast_forward_days(&mut self, days: i64) {
            for _ in 0..days {
                self.clock.advance(TimeDelta::days(1));
                if let Some(usage) = &mut self.usage {
                    usage.update();
                }
            }
        }
    }

    // انعكاس WeeklyUsage.
    #[test]
    fn weekly_usage() {
        let mut f = Fixture::new();
        let now = f.clock.now();
        f.set_up_usage(None, true, now);

        f.tester
            .borrow()
            .expect_unique_sample(K_WEEKLY_USE_HISTOGRAM_NAME, 0, 1);

        f.fast_forward_days(1);
        let last_bucket_count = f
            .tester
            .borrow()
            .get_bucket_count(K_WEEKLY_USE_HISTOGRAM_NAME, 0);
        assert!(last_bucket_count >= 1);

        f.fast_forward_days(3);
        assert!(
            f.tester
                .borrow()
                .get_bucket_count(K_WEEKLY_USE_HISTOGRAM_NAME, 0)
                > last_bucket_count
        );
        f.tester
            .borrow()
            .expect_bucket_count(K_WEEKLY_USE_HISTOGRAM_NAME, 7, 0);

        f.fast_forward_days(3);
        assert!(
            f.tester
                .borrow()
                .get_bucket_count(K_WEEKLY_USE_HISTOGRAM_NAME, 7)
                >= 1
        );
    }

    // انعكاس ProfileCount (خارج Android).
    #[test]
    fn profile_count() {
        let mut f = Fixture::new();
        let now = f.clock.now();
        f.set_up_usage(None, true, now);

        f.tester
            .borrow()
            .expect_total_count(K_PROFILE_COUNT_HISTOGRAM_NAME, 0);

        f.usage.as_ref().unwrap().report_profile_count(1);
        f.tester
            .borrow()
            .expect_unique_sample(K_PROFILE_COUNT_HISTOGRAM_NAME, 1, 1);

        f.usage.as_ref().unwrap().report_profile_count(2);
        f.tester
            .borrow()
            .expect_bucket_count(K_PROFILE_COUNT_HISTOGRAM_NAME, 2, 1);
    }

    // انعكاس InstallTimeVariantSwitch. ملاحظة: إعادة
    // SetUpUsage في الأصل تنشئ مخزنًا جديدًا فوق نفس
    // الـprefs؛ هنا كذلك، وقيم DayZero من الـprefs.
    #[test]
    fn install_time_variant_switch() {
        let mut f = Fixture::new();
        let install_time = f.clock.now();
        f.set_up_usage(Some("B"), true, install_time);

        f.tester
            .borrow()
            .expect_unique_sample(K_DAY_ZERO_VARIANT_HISTOGRAM_NAME, 1, 1);
        assert_eq!(
            f.relay
                .borrow()
                .get_custom_attribute(K_DAY_ZERO_ATTRIBUTE_NAME),
            Some("b")
        );

        f.fast_forward_days(15);
        f.tester
            .borrow()
            .expect_unique_sample(K_DAY_ZERO_VARIANT_HISTOGRAM_NAME, 1, 16);
        assert_eq!(
            f.relay
                .borrow()
                .get_custom_attribute(K_DAY_ZERO_ATTRIBUTE_NAME),
            Some("b")
        );

        f.set_up_usage(Some("A"), false, install_time);
        f.tester
            .borrow()
            .expect_unique_sample(K_DAY_ZERO_VARIANT_HISTOGRAM_NAME, 1, 16);
        assert_eq!(
            f.relay
                .borrow()
                .get_custom_attribute(K_DAY_ZERO_ATTRIBUTE_NAME),
            Some("b")
        );

        f.fast_forward_days(16);
        f.tester
            .borrow()
            .expect_unique_sample(K_DAY_ZERO_VARIANT_HISTOGRAM_NAME, 1, 31);
        assert_eq!(
            f.relay
                .borrow()
                .get_custom_attribute(K_DAY_ZERO_ATTRIBUTE_NAME),
            None
        );

        // ResetHistogramTester في الأصل: عدّات جديدة صفر.
        f.tester = Rc::new(RefCell::new(HistogramTester::new()));
        // الـusage الحالي ما زال يمسك المختبر القديم؛ نعيد
        // إنشاءه فوق نفس الـprefs كما يفعل الأصل ضمنيًا
        // باستمرار المؤقّت على نفس الكائن — الفرق أن
        // مختبرنا الجديد يحتاج ربطًا، فنشئ كائنًا جديدًا
        // بنفس الحالة (ليس أول تشغيل).
        f.set_up_usage(Some("A"), false, install_time);
        f.fast_forward_days(5);
        f.tester
            .borrow()
            .expect_total_count(K_DAY_ZERO_VARIANT_HISTOGRAM_NAME, 0);
        assert_eq!(
            f.relay
                .borrow()
                .get_custom_attribute(K_DAY_ZERO_ATTRIBUTE_NAME),
            None
        );
    }

    // انعكاس InstallTimeBasic.
    #[test]
    fn install_time_basic() {
        let mut f = Fixture::new();
        let install_time = f.clock.now();
        f.set_up_usage(Some("A"), true, install_time);

        f.tester
            .borrow()
            .expect_unique_sample(K_DAY_ZERO_VARIANT_HISTOGRAM_NAME, 0, 1);
        assert_eq!(
            f.relay
                .borrow()
                .get_custom_attribute(K_DAY_ZERO_ATTRIBUTE_NAME),
            Some("a")
        );

        f.fast_forward_days(15);
        f.tester
            .borrow()
            .expect_unique_sample(K_DAY_ZERO_VARIANT_HISTOGRAM_NAME, 0, 16);
        assert_eq!(
            f.relay
                .borrow()
                .get_custom_attribute(K_DAY_ZERO_ATTRIBUTE_NAME),
            Some("a")
        );

        f.fast_forward_days(15);
        f.tester
            .borrow()
            .expect_unique_sample(K_DAY_ZERO_VARIANT_HISTOGRAM_NAME, 0, 31);

        f.fast_forward_days(15);
        f.tester
            .borrow()
            .expect_unique_sample(K_DAY_ZERO_VARIANT_HISTOGRAM_NAME, 0, 31);
        assert_eq!(
            f.relay
                .borrow()
                .get_custom_attribute(K_DAY_ZERO_ATTRIBUTE_NAME),
            None
        );
    }
}
