// Copyright (c) 2025 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! قياس نجاح التحديث (P3A) — ترجمة حرفية إلى Rust من brave-core
//! (MPL 2.0)، commit `94b90e57081f23ad4fed2e803cd5f06a5708a85b`
//! (1.104.1)، الملفات:
//! - `browser/updater/updater_p3a.h` + `browser/updater/updater_p3a.cc`
//!
//! الاختبارات أسفل الملف تعكس
//! `browser/updater/updater_p3a_unittest.cc` الأصلي بنفس الحالات
//! والبيانات والترتيب (12 حالة × قيمتي البارامتر false ثم true
//! كما في `INSTANTIATE_TEST_SUITE_P`)، وتضيف حالة موسومة بأنها
//! من عندنا.
//!
//! تعليق الأصل: نهاجر بآلية التحديث التلقائي إلى Omaha 4، ونقارن
//! معدلات نجاح Omaha 4 والآلية القديمة بالإبلاغ عن أحداث UMA عند
//! تحديث المتصفح أو عدم تحديثه.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `PrefService` و`PrefRegistrySimple` حدّ ربط في
//!   [`crate::pref_service`] (UPD-02).
//! - `UMA_HISTOGRAM_ENUMERATION` (Chromium): العيّنة تُرجع من
//!   [`report_launch`] بدل إرسالها، والإرسال الفعلي عند حد الربط.
//!   (UPD-06)
//! - `base::Time::Now()` يصل كمدخل `now_seconds`؛ الوقت الفارغ
//!   `None` كما في [`crate::pref_service`].
//! - `CHECK(prefs)` في الأصل: المؤشر الفارغ غير قابل للتمثيل في
//!   `&mut dyn PrefService` أصلًا، فالفحص مستحيل الحدوث بنيويًا
//!   ولا يحتاج إيقافًا وقت التشغيل — نفس الضمان بلا تكلفته
//!   (بند 19: لا توسعة ولا استبدال بافتراضي آمن).

use crate::pref_service::{PrefRegistrySimple, PrefService};

/// `kUpdateStatusHistogramName` في الأصل.
pub const UPDATE_STATUS_HISTOGRAM_NAME: &str = "Brave.Update.Status";

/// مقابل `brave_updater::UpdateStatus` في الأصل، بنفس القيم
/// والترتيب؛ `kMaxValue = kUpdatedWithOmaha4` في الأصل يقابله
/// [`UpdateStatus::MAX_VALUE`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum UpdateStatus {
    NoUpdateWithLegacy = 0,
    NoUpdateWithOmaha4 = 1,
    UpdatedWithLegacy = 2,
    UpdatedWithOmaha4 = 3,
}

impl UpdateStatus {
    /// مقابل `kMaxValue` في الأصل.
    pub const MAX_VALUE: UpdateStatus = UpdateStatus::UpdatedWithOmaha4;

    /// القيمة الرقمية للعيّنة كما تُرسل إلى الـhistogram.
    pub const fn sample_value(self) -> i32 {
        self as i32
    }
}

// مفاتيح الـprefs كما في updater_p3a.cc (file-local في الأصل،
// فتبقى خاصة هنا):
/// يتذكر هل استعمل آخر تشغيل Omaha 4 أم الآلية القديمة.
const LAST_LAUNCH_USED_OMAHA4_PREF: &str = "brave.updater_p3a.last_launch_used_omaha4";
/// يتذكر إصدار المتصفح في آخر تشغيل.
const LAST_LAUNCH_VERSION_PREF: &str = "brave.updater_p3a.last_launch_version";
/// يتذكر متى حُدّث المتصفح آخر مرة.
const LAST_UPDATE_TIME_PREF: &str = "brave.updater_p3a.last_update_time";
/// يتذكر هل كان آخر تحديث بـOmaha 4 أم بالآلية القديمة.
const LAST_UPDATE_USED_OMAHA4_PREF: &str = "brave.updater_p3a.last_update_used_omaha4";

/// مقابل `RegisterLocalStatePrefs` في الأصل، بنفس الترتيب
/// والافتراضيات.
pub fn register_local_state_prefs(registry: &mut dyn PrefRegistrySimple) {
    registry.register_string_pref(LAST_LAUNCH_VERSION_PREF, "");
    registry.register_boolean_pref(LAST_LAUNCH_USED_OMAHA4_PREF, false);
    registry.register_time_pref(LAST_UPDATE_TIME_PREF, None);
    registry.register_boolean_pref(LAST_UPDATE_USED_OMAHA4_PREF, false);
}

/// مقابل `ReportLaunch` في الأصل، بترتيب خطواته وفروعه نفسه.
/// يُستدعى عند تشغيل المتصفح: يتذكر الإصدار في pref، وعند اختلافه
/// عن آخر تشغيل يبلّغ أن المتصفح حُدّث، وعند غياب تحديث لأسبوع
/// يبلّغ بذلك أيضًا، مع ذكر آلية التحديث في الحالتين.
///
/// يرجع عيّنة الـhistogram التي كان الأصل سيرسلها إلى
/// `kUpdateStatusHistogramName`، أو `None` عند أول تشغيل (لا
/// إبلاغ في الأصل). `now_seconds` يقابل `base::Time::Now()`.
pub fn report_launch(
    current_version: &str,
    is_using_omaha4: bool,
    prefs: &mut dyn PrefService,
    now_seconds: i64,
) -> Option<UpdateStatus> {
    // CHECK(prefs) في الأصل مستحيل بنيويًا هنا (انظر رأس الملف).
    let now = now_seconds;
    let last_launch_version = prefs.get_string(LAST_LAUNCH_VERSION_PREF);
    prefs.set_string(LAST_LAUNCH_VERSION_PREF, current_version);

    let last_launch_used_omaha4 = prefs.get_boolean(LAST_LAUNCH_USED_OMAHA4_PREF);
    prefs.set_boolean(LAST_LAUNCH_USED_OMAHA4_PREF, is_using_omaha4);

    if last_launch_version.is_empty() {
        // This is the first launch. (تعليق الأصل)
        return None;
    }

    let last_update_time;
    let last_update_used_omaha4;

    if last_launch_version != current_version {
        last_update_time = Some(now);
        prefs.set_time(LAST_UPDATE_TIME_PREF, Some(now));

        last_update_used_omaha4 = last_launch_used_omaha4;
        // We remember the Omaha 4 state at the time of update because
        // it is controlled by a feature flag and can change between
        // launches. (تعليق الأصل)
        prefs.set_boolean(LAST_UPDATE_USED_OMAHA4_PREF, last_launch_used_omaha4);
    } else {
        last_update_time = prefs.get_time(LAST_UPDATE_TIME_PREF);
        last_update_used_omaha4 = prefs.get_boolean(LAST_UPDATE_USED_OMAHA4_PREF);
    }

    // (now - last_update_time).InDays() < 7 مع قطع نحو الصفر.
    let updated_in_past_7_days = match last_update_time {
        Some(last_update_time) => (now - last_update_time) / 86_400 < 7,
        None => false,
    };

    let status = if updated_in_past_7_days {
        if last_update_used_omaha4 {
            UpdateStatus::UpdatedWithOmaha4
        } else {
            UpdateStatus::UpdatedWithLegacy
        }
    } else if is_using_omaha4 {
        UpdateStatus::NoUpdateWithOmaha4
    } else {
        UpdateStatus::NoUpdateWithLegacy
    };

    // UMA_HISTOGRAM_ENUMERATION(kUpdateStatusHistogramName, status)
    // في الأصل؛ هنا تُرجع العيّنة لحد الربط (UPD-06).
    Some(status)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    // انعكاس updater_p3a_unittest.cc: الـfixture الأصلي يستعمل
    // TaskEnvironment بوقت وهمي (MOCK_TIME) وTestingPrefServiceSimple
    // وHistogramTester. هنا بديل اختبار موثق: خريطة prefs بساعة
    // أيام، وقائمة عيّنات. الحالات والبيانات والترتيب كما الأصل،
    // وكل حالة تعمل بقيمتي البارامتر false ثم true كما في
    // INSTANTIATE_TEST_SUITE_P (Legacy ثم Omaha4).

    #[derive(Default)]
    struct TestingPrefServiceSimple {
        strings: HashMap<String, String>,
        booleans: HashMap<String, bool>,
        times: HashMap<String, Option<i64>>,
    }

    impl PrefRegistrySimple for TestingPrefServiceSimple {
        fn register_string_pref(&mut self, name: &str, default_value: &str) {
            self.strings
                .insert(name.to_string(), default_value.to_string());
        }
        fn register_boolean_pref(&mut self, name: &str, default_value: bool) {
            self.booleans.insert(name.to_string(), default_value);
        }
        fn register_time_pref(&mut self, name: &str, default_value: Option<i64>) {
            self.times.insert(name.to_string(), default_value);
        }
    }

    impl PrefService for TestingPrefServiceSimple {
        fn get_string(&self, name: &str) -> String {
            self.strings.get(name).cloned().unwrap_or_default()
        }
        fn set_string(&mut self, name: &str, value: &str) {
            self.strings.insert(name.to_string(), value.to_string());
        }
        fn get_boolean(&self, name: &str) -> bool {
            self.booleans.get(name).copied().unwrap_or(false)
        }
        fn set_boolean(&mut self, name: &str, value: bool) {
            self.booleans.insert(name.to_string(), value);
        }
        fn get_time(&self, name: &str) -> Option<i64> {
            self.times.get(name).copied().flatten()
        }
        fn set_time(&mut self, name: &str, value: Option<i64>) {
            self.times.insert(name.to_string(), value);
        }
    }

    struct UpdaterP3ATest {
        is_using_omaha4: bool,
        local_state: TestingPrefServiceSimple,
        // عيّنات kUpdateStatusHistogramName منذ آخر ResetHistogramTester.
        samples: Vec<UpdateStatus>,
        // ساعة وهمية بالأيام كما AdvanceClock(base::Days(..)).
        now_days: i64,
    }

    impl UpdaterP3ATest {
        fn new(is_using_omaha4: bool) -> Self {
            let mut test = Self {
                is_using_omaha4,
                local_state: TestingPrefServiceSimple::default(),
                samples: Vec::new(),
                now_days: 0,
            };
            // SetUp في الأصل: ResetHistogramTester ثم
            // RegisterLocalStatePrefs(local_state_.registry()).
            test.reset_histogram_tester();
            register_local_state_prefs(&mut test.local_state);
            test
        }

        fn simulate_launch(&mut self, advance_by_days: i64, current_version: &str) {
            self.now_days += advance_by_days;
            if let Some(status) = report_launch(
                current_version,
                self.is_using_omaha4,
                &mut self.local_state,
                self.now_days * 86_400,
            ) {
                self.samples.push(status);
            }
        }

        fn reset_histogram_tester(&mut self) {
            self.samples.clear();
        }

        fn status_update(&self) -> UpdateStatus {
            if self.is_using_omaha4 {
                UpdateStatus::UpdatedWithOmaha4
            } else {
                UpdateStatus::UpdatedWithLegacy
            }
        }

        fn status_no_update(&self) -> UpdateStatus {
            if self.is_using_omaha4 {
                UpdateStatus::NoUpdateWithOmaha4
            } else {
                UpdateStatus::NoUpdateWithLegacy
            }
        }

        // ExpectTotalCount(kUpdateStatusHistogramName, count)
        fn expect_total_count(&self, count: usize) {
            assert_eq!(self.samples.len(), count);
        }

        // ExpectUniqueSample(kUpdateStatusHistogramName, status, count)
        fn expect_unique_sample(&self, status: UpdateStatus, count: usize) {
            assert_eq!(self.samples.len(), count);
            assert!(self.samples.iter().all(|sample| *sample == status));
        }
    }

    // كل حالة أصلية تعمل بقيمتي البارامتر بالترتيب نفسه.
    fn for_each_param(case: impl Fn(&mut UpdaterP3ATest)) {
        for is_using_omaha4 in [false, true] {
            case(&mut UpdaterP3ATest::new(is_using_omaha4));
        }
    }

    #[test]
    fn test_no_report_in_initial_launch() {
        for_each_param(|test| {
            test.simulate_launch(0, "1.0.0.0");
            test.expect_total_count(0);
        });
    }

    #[test]
    fn test_report_no_update_if_no_version_change() {
        for_each_param(|test| {
            test.simulate_launch(0, "1.0.0.0");
            test.simulate_launch(1, "1.0.0.0");
            test.expect_unique_sample(test.status_no_update(), 1);
        });
    }

    #[test]
    fn test_reports_update_if_patch_version_changes() {
        for_each_param(|test| {
            test.simulate_launch(0, "1.0.0.0");
            test.simulate_launch(1, "1.0.0.1");
            test.expect_unique_sample(test.status_update(), 1);
        });
    }

    #[test]
    fn test_reports_update_if_build_version_changes() {
        for_each_param(|test| {
            test.simulate_launch(0, "1.0.0.100");
            test.simulate_launch(1, "1.0.1.0");
            test.expect_unique_sample(test.status_update(), 1);
        });
    }

    #[test]
    fn test_reports_update_if_minor_version_changes() {
        for_each_param(|test| {
            test.simulate_launch(0, "2.0.100.0");
            test.simulate_launch(1, "2.1.0.0");
            test.expect_unique_sample(test.status_update(), 1);
        });
    }

    #[test]
    fn test_reports_update_if_major_version_changes() {
        for_each_param(|test| {
            test.simulate_launch(0, "2.100.0.0");
            test.simulate_launch(1, "3.0.0.0");
            test.expect_unique_sample(test.status_update(), 1);
        });
    }

    #[test]
    fn test_reports_update_if_version_downgrade() {
        for_each_param(|test| {
            test.simulate_launch(0, "2.0.0.0");
            test.simulate_launch(1, "1.0.0.0");
            test.expect_unique_sample(test.status_update(), 1);
        });
    }

    #[test]
    fn test_reports_update_if_version_change_same_day() {
        for_each_param(|test| {
            test.simulate_launch(0, "1.0.0.0");
            test.simulate_launch(0, "1.0.0.1");
            test.expect_unique_sample(test.status_update(), 1);
        });
    }

    #[test]
    fn test_reports_update_if_mulitple_version_changes() {
        // اسم الحالة في الأصل فيه خطأ إملائي (Mulitple)؛ أبقيناه.
        for_each_param(|test| {
            test.simulate_launch(0, "1.0.0.0");
            test.simulate_launch(1, "1.0.0.1");
            test.simulate_launch(2, "1.0.0.2");
            test.expect_unique_sample(test.status_update(), 2);
        });
    }

    #[test]
    fn test_reports_update_if_mulitple_version_change_same_day() {
        for_each_param(|test| {
            test.simulate_launch(0, "1.0.0.0");
            test.simulate_launch(0, "1.0.0.1");
            test.simulate_launch(0, "1.0.0.2");
            test.expect_unique_sample(test.status_update(), 2);
        });
    }

    #[test]
    fn test_reports_update_for_seven_days_if_version_changes() {
        for_each_param(|test| {
            test.simulate_launch(0, "1.0.0.0");
            for i in 1..=7 {
                test.simulate_launch(1, "2.0.0.0");
                test.expect_unique_sample(test.status_update(), i);
            }
        });
    }

    #[test]
    fn test_stop_reporting_after_seven_days() {
        for_each_param(|test| {
            test.simulate_launch(0, "1.0.0.0");
            // Report 1 day after first launch (تعليق الأصل)
            test.simulate_launch(1, "2.0.0.0");
            test.expect_unique_sample(test.status_update(), 1);

            test.reset_histogram_tester();
            // 1 + 7 days after first launch (تعليق الأصل)
            test.simulate_launch(7, "2.0.0.0");
            test.expect_unique_sample(test.status_no_update(), 1);
        });
    }

    // حالة من عندنا (لا أصل لها في الاختبار الأصلي): ترتيب تسجيل
    // الـprefs وافتراضياتها كما في RegisterLocalStatePrefs.
    #[test]
    fn register_local_state_prefs_order_and_defaults() {
        #[derive(Default)]
        struct RecordingRegistry {
            calls: Vec<String>,
        }
        impl PrefRegistrySimple for RecordingRegistry {
            fn register_string_pref(&mut self, name: &str, default_value: &str) {
                self.calls.push(format!("string {name} {default_value:?}"));
            }
            fn register_boolean_pref(&mut self, name: &str, default_value: bool) {
                self.calls.push(format!("bool {name} {default_value}"));
            }
            fn register_time_pref(&mut self, name: &str, default_value: Option<i64>) {
                self.calls.push(format!("time {name} {default_value:?}"));
            }
        }
        let mut registry = RecordingRegistry::default();
        register_local_state_prefs(&mut registry);
        assert_eq!(
            registry.calls,
            vec![
                "string brave.updater_p3a.last_launch_version \"\"".to_string(),
                "bool brave.updater_p3a.last_launch_used_omaha4 false".to_string(),
                "time brave.updater_p3a.last_update_time None".to_string(),
                "bool brave.updater_p3a.last_update_used_omaha4 false".to_string(),
            ]
        );
        assert_eq!(UpdateStatus::MAX_VALUE.sample_value(), 3);
    }
}
