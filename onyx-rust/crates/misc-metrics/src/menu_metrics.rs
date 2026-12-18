// Copyright (c) 2022 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! مقاييس القائمة — ترجمة حرفية إلى Rust من brave-core
//! (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1):
//! `components/misc_metrics/menu_metrics.{h,cc}` بترتيب
//! الأصل وفروعه، وانعكاس `menu_metrics_unittest.cc`
//! بحالاته الأربع بنفس البيانات والتوقعات والترتيب.
//! `WeeklyStorage` حدّ بأسماء الأصل. وفق SPEC-AR.md
//! بنود 13–20.
//!
//! ## بنود 19/20 — الإيقاف
//! `NOTREACHED()` في نهاية `GetMenuGroupPrefKey` بعد
//! `switch` شامل لقيم `MenuGroup` الثلاث: لا يُبلغ إلا
//! بقيمة تعداد خارجها (cast غير صالح في C++)؛ هنا قيمة
//! خام خارج الثلاث إيقاف فوري كامل `unreachable!` كما
//! الأصل، مختبر `should_panic` أسفل الملف. قاموس فارغ
//! أو مفتاح غريب في `RecordMenuGroupAction` يعود بصمت
//! كما الأصل بلا إيقاف. كسر تعادل `max_element` في
//! الأصل بترتيب خريطة `DictValue` غير المضمون؛ هنا
//! ترتيب مفاتيح `BTreeMap` (عيب MISC-02) ولا يظهر في
//! اختبارات الأصل.

use crate::bounds::{
    ClockHandle, HistogramHandle, PrefHandle, PrefRegistrySimple, TimeDelta, TimerHandle, Value,
    WeeklyStorageBoundary,
};
use crate::bucket;
use crate::pref_names::{
    K_MISC_METRICS_MENU_DISMISS_STORAGE, K_MISC_METRICS_MENU_GROUP_ACTION_COUNTS,
    K_MISC_METRICS_MENU_SHOWN_STORAGE,
};

/// يقابل `enum class MenuGroup` بترتيب الأصل.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuGroup {
    /// `kTabWindow`.
    TabWindow,
    /// `kBraveFeatures`.
    BraveFeatures,
    /// `kBrowserViews`.
    BrowserViews,
}

impl MenuGroup {
    /// تحويل قيمة التعداد الخام كما تصل من حد الربط؛
    /// قيمة خارج الثلاث تبلغ `NOTREACHED()` في
    /// `GetMenuGroupPrefKey` — إيقاف فوري كما الأصل
    /// (بندا 19/20).
    pub fn from_raw(value: i32) -> Self {
        match value {
            0 => MenuGroup::TabWindow,
            1 => MenuGroup::BraveFeatures,
            2 => MenuGroup::BrowserViews,
            _ => unreachable!("NOTREACHED in GetMenuGroupPrefKey"),
        }
    }
}

/// `kFrequentMenuGroupHistogramName`.
pub const K_FREQUENT_MENU_GROUP_HISTOGRAM_NAME: &str = "Brave.Toolbar.FrequentMenuGroup";
/// `kMenuDismissRateHistogramName`.
pub const K_MENU_DISMISS_RATE_HISTOGRAM_NAME: &str = "Brave.Toolbar.MenuDismissRate";
/// `kMenuOpensHistogramName`.
pub const K_MENU_OPENS_HISTOGRAM_NAME: &str = "Brave.Toolbar.MenuOpens";

const K_TAB_WINDOW_PREF_KEY: &str = "tab_window";
const K_BRAVE_FEATURES_PREF_KEY: &str = "brave_features";
const K_BROWSER_VIEWS_PREF_KEY: &str = "browser_views";

/// `kUpdateInterval`.
const K_UPDATE_INTERVAL: TimeDelta = TimeDelta::days(1);

/// `kMenuOpenBuckets`.
const K_MENU_OPEN_BUCKETS: [i32; 5] = [0, 5, 15, 29, 49];

/// يقابل `GetMenuGroupPrefKey(group)`؛ `NOTREACHED()`
/// بعده لقيمة خارج الثلاث في [`MenuGroup::from_raw`].
fn get_menu_group_pref_key(group: MenuGroup) -> &'static str {
    match group {
        MenuGroup::TabWindow => K_TAB_WINDOW_PREF_KEY,
        MenuGroup::BraveFeatures => K_BRAVE_FEATURES_PREF_KEY,
        MenuGroup::BrowserViews => K_BROWSER_VIEWS_PREF_KEY,
    }
}

/// يقابل `MenuMetrics`.
pub struct MenuMetrics {
    current_max_group: Option<(MenuGroup, i32)>,
    local_state: PrefHandle,
    clock: ClockHandle,
    histogram: HistogramHandle,
    timer: TimerHandle,
    menu_shown_storage: Box<dyn WeeklyStorageBoundary>,
    menu_dismiss_storage: Box<dyn WeeklyStorageBoundary>,
}

impl MenuMetrics {
    /// يقابل المنشئ ثم `Update()`.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        local_state: PrefHandle,
        clock: ClockHandle,
        histogram: HistogramHandle,
        timer: TimerHandle,
        menu_shown_storage: Box<dyn WeeklyStorageBoundary>,
        menu_dismiss_storage: Box<dyn WeeklyStorageBoundary>,
    ) -> Self {
        let mut metrics = MenuMetrics {
            current_max_group: None,
            local_state,
            clock,
            histogram,
            timer,
            menu_shown_storage,
            menu_dismiss_storage,
        };
        metrics.update();
        metrics
    }

    /// يقابل `RegisterPrefs(registry)` بترتيب الأصل.
    pub fn register_prefs(registry: &mut dyn PrefRegistrySimple) {
        registry.register_dictionary_pref(K_MISC_METRICS_MENU_GROUP_ACTION_COUNTS);
        registry.register_list_pref(K_MISC_METRICS_MENU_SHOWN_STORAGE);
        registry.register_list_pref(K_MISC_METRICS_MENU_DISMISS_STORAGE);
    }

    /// Records a usage of the relevant menu group, and
    /// records an answer for the following P3A question:
    /// What menu functionality group do you use the most?
    /// (0: Tab & window actions، 1: Brave features،
    /// 2: Browser views) يقابل `RecordMenuGroupAction(group)`
    /// بفروعه بترتيب الأصل.
    pub fn record_menu_group_action(&mut self, group: MenuGroup) {
        let group_pref_key = get_menu_group_pref_key(group);

        // VLOG(2) << "MenuMetrics: recorded " << group_pref_key;

        let mut local_state = self.local_state.borrow_mut();
        let mut update_dict = local_state.get_dict(K_MISC_METRICS_MENU_GROUP_ACTION_COUNTS);
        let next = update_dict.find_double(group_pref_key).unwrap_or(0.0) + 1.0;
        update_dict.set(group_pref_key, Value::Double(next));

        let histogram_value;
        if let Some((max_group, max_value)) = self.current_max_group {
            if max_group == group {
                // No need to check for max element if we
                // added to the last known max group.
                histogram_value = max_value;
                local_state.set_dict(K_MISC_METRICS_MENU_GROUP_ACTION_COUNTS, update_dict);
                self.histogram.borrow_mut().uma_histogram_exact_linear(
                    K_FREQUENT_MENU_GROUP_HISTOGRAM_NAME,
                    histogram_value,
                    3,
                );
                return;
            }
        }
        // std::ranges::max_element على قيم القاموس؛
        // التعادل يبقي أول عنصر كما الأصل.
        let mut result: Option<(&String, f64)> = None;
        for (key, value) in update_dict.iter() {
            let value = match value {
                Value::Double(v) => *v,
                Value::Int(v) => *v as f64,
                _ => continue,
            };
            if result.is_none_or(|(_, best)| best < value) {
                result = Some((key, value));
            }
        }
        let Some((result_key, _)) = result else {
            local_state.set_dict(K_MISC_METRICS_MENU_GROUP_ACTION_COUNTS, update_dict);
            return;
        };
        let result_key = result_key.clone();
        if result_key == K_TAB_WINDOW_PREF_KEY {
            histogram_value = 0;
            self.current_max_group = Some((MenuGroup::TabWindow, 0));
        } else if result_key == K_BRAVE_FEATURES_PREF_KEY {
            histogram_value = 1;
            self.current_max_group = Some((MenuGroup::BraveFeatures, 1));
        } else if result_key == K_BROWSER_VIEWS_PREF_KEY {
            histogram_value = 2;
            self.current_max_group = Some((MenuGroup::BrowserViews, 2));
        } else {
            local_state.set_dict(K_MISC_METRICS_MENU_GROUP_ACTION_COUNTS, update_dict);
            return;
        }
        local_state.set_dict(K_MISC_METRICS_MENU_GROUP_ACTION_COUNTS, update_dict);

        self.histogram.borrow_mut().uma_histogram_exact_linear(
            K_FREQUENT_MENU_GROUP_HISTOGRAM_NAME,
            histogram_value,
            3,
        );
    }

    /// Increments weekly count of menu appearances in
    /// order to calculate the menu dismiss rate P3A
    /// question. يقابل `RecordMenuShown()`.
    pub fn record_menu_shown(&mut self) {
        // VLOG(2) << "MenuMetrics: menu shown";
        self.menu_shown_storage.add_delta(1);
        self.record_menu_dismiss_rate();
        self.record_menu_opens();
    }

    /// Increments weekly count of menu dismisses, and
    /// records an answer for the following P3A question:
    /// How often is the menu triggered and dismissed
    /// without an action taken in the past week?
    /// (0: not opened، 1: <25%، 2: 25-50%، 3: 50-75%،
    /// 4: >75%) يقابل `RecordMenuDismiss()`.
    pub fn record_menu_dismiss(&mut self) {
        // VLOG(2) << "MenuMetrics: menu dismiss";
        self.menu_dismiss_storage.add_delta(1);
        self.record_menu_dismiss_rate();
    }

    /// يقابل `RecordMenuDismissRate()` بفروعه بترتيب
    /// الأصل.
    fn record_menu_dismiss_rate(&self) {
        let shown_sum = self.menu_shown_storage.get_weekly_sum() as f64;
        let dismiss_sum = self.menu_dismiss_storage.get_weekly_sum() as f64;

        let mut answer = 0;
        if shown_sum != 0.0 {
            let rate = dismiss_sum / shown_sum;

            // VLOG(2) << "MenuMetrics: menu dismiss rate: " << rate;

            if rate < 0.25 {
                answer = 1;
            } else if (0.25..0.5).contains(&rate) {
                answer = 2;
            } else if (0.5..0.75).contains(&rate) {
                answer = 3;
            } else if rate >= 0.75 {
                answer = 4;
            }
        }

        self.histogram.borrow_mut().uma_histogram_exact_linear(
            K_MENU_DISMISS_RATE_HISTOGRAM_NAME,
            answer,
            5,
        );
    }

    /// يقابل `RecordMenuOpens()`.
    fn record_menu_opens(&self) {
        bucket::record_to_histogram_bucket(
            &mut *self.histogram.borrow_mut(),
            K_MENU_OPENS_HISTOGRAM_NAME,
            &K_MENU_OPEN_BUCKETS,
            self.menu_shown_storage.get_weekly_sum() as i32,
        );
    }

    /// يقابل `Update()`؛ عامة لأن تنفيذ المؤقّت حدّ ربط
    /// والاختبارات تستدعيها كما يطلقها المؤقّت اليومي.
    pub fn update(&mut self) {
        self.record_menu_dismiss_rate();
        self.record_menu_opens();
        self.timer
            .borrow_mut()
            .start_at(self.clock.now() + K_UPDATE_INTERVAL);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bounds::{
        FakeClock, FakeWallClockTimer, FakeWeeklyStorage, HistogramTester, TestingPrefService, Time,
    };
    use crate::pref_names::{
        K_MISC_METRICS_MENU_DISMISS_STORAGE, K_MISC_METRICS_MENU_SHOWN_STORAGE,
    };
    use std::cell::RefCell;
    use std::rc::Rc;

    // يقابل MenuMetricsUnitTest.
    struct Fixture {
        clock: FakeClock,
        local_state: Rc<RefCell<TestingPrefService>>,
        tester: Rc<RefCell<HistogramTester>>,
        metrics: MenuMetrics,
    }

    impl Fixture {
        fn new() -> Self {
            let clock = FakeClock::new(Time::from_micros_since_unix_epoch(1_700_000_000_000_000));
            let local_state = Rc::new(RefCell::new(TestingPrefService::new()));
            MenuMetrics::register_prefs(&mut *local_state.borrow_mut());
            let tester = Rc::new(RefCell::new(HistogramTester::new()));
            let metrics = Self::create(&clock, &local_state, &tester);
            Fixture {
                clock,
                local_state,
                tester,
                metrics,
            }
        }

        fn create(
            clock: &FakeClock,
            local_state: &Rc<RefCell<TestingPrefService>>,
            tester: &Rc<RefCell<HistogramTester>>,
        ) -> MenuMetrics {
            let clock_handle: ClockHandle = Rc::new(clock.clone());
            MenuMetrics::new(
                local_state.clone() as PrefHandle,
                clock_handle.clone(),
                tester.clone() as HistogramHandle,
                Rc::new(RefCell::new(FakeWallClockTimer::new())) as TimerHandle,
                Box::new(FakeWeeklyStorage::new(
                    clock_handle.clone(),
                    K_MISC_METRICS_MENU_SHOWN_STORAGE,
                )),
                Box::new(FakeWeeklyStorage::new(
                    clock_handle,
                    K_MISC_METRICS_MENU_DISMISS_STORAGE,
                )),
            )
        }

        fn reset(&mut self) {
            self.metrics = Self::create(&self.clock, &self.local_state, &self.tester);
        }

        /// تقدم أيام مع إطلاق Update اليومي كما مؤقّت
        /// الأصل.
        fn fast_forward_days(&mut self, days: i64) {
            for _ in 0..days {
                self.clock.advance(TimeDelta::days(1));
                self.metrics.update();
            }
        }
    }

    // انعكاس MostFrequent.
    #[test]
    fn most_frequent() {
        let mut f = Fixture::new();
        f.tester
            .borrow()
            .expect_total_count(K_FREQUENT_MENU_GROUP_HISTOGRAM_NAME, 0);

        for _ in 0..3 {
            f.metrics.record_menu_group_action(MenuGroup::TabWindow);
        }
        f.tester
            .borrow()
            .expect_unique_sample(K_FREQUENT_MENU_GROUP_HISTOGRAM_NAME, 0, 3);

        for _ in 0..2 {
            f.metrics.record_menu_group_action(MenuGroup::BraveFeatures);
        }
        f.tester
            .borrow()
            .expect_unique_sample(K_FREQUENT_MENU_GROUP_HISTOGRAM_NAME, 0, 5);

        for _ in 0..2 {
            f.metrics.record_menu_group_action(MenuGroup::BraveFeatures);
        }
        f.tester
            .borrow()
            .expect_bucket_count(K_FREQUENT_MENU_GROUP_HISTOGRAM_NAME, 1, 2);

        for _ in 0..3 {
            f.metrics.record_menu_group_action(MenuGroup::BrowserViews);
        }
        f.tester
            .borrow()
            .expect_bucket_count(K_FREQUENT_MENU_GROUP_HISTOGRAM_NAME, 1, 5);

        for _ in 0..2 {
            f.metrics.record_menu_group_action(MenuGroup::BrowserViews);
        }
        f.tester
            .borrow()
            .expect_bucket_count(K_FREQUENT_MENU_GROUP_HISTOGRAM_NAME, 1, 6);
        f.tester
            .borrow()
            .expect_bucket_count(K_FREQUENT_MENU_GROUP_HISTOGRAM_NAME, 2, 1);

        for _ in 0..2 {
            f.metrics.record_menu_group_action(MenuGroup::BraveFeatures);
        }
        f.tester
            .borrow()
            .expect_bucket_count(K_FREQUENT_MENU_GROUP_HISTOGRAM_NAME, 2, 1);
        f.tester
            .borrow()
            .expect_bucket_count(K_FREQUENT_MENU_GROUP_HISTOGRAM_NAME, 1, 8);
    }

    // انعكاس MostFrequentWithReset. ملاحظة: Reset في
    // الأصل ينشئ MenuMetrics جديدًا فوق نفس الـprefs
    // فتبقى العدّات ويضيع current_max_group؛ مخزنا
    // الأسبوع هنا جديدان أيضًا ولا يؤثران في هذه الحالة.
    #[test]
    fn most_frequent_with_reset() {
        let mut f = Fixture::new();
        for _ in 0..2 {
            f.metrics.record_menu_group_action(MenuGroup::TabWindow);
        }
        for _ in 0..3 {
            f.metrics.record_menu_group_action(MenuGroup::BraveFeatures);
        }
        f.tester
            .borrow()
            .expect_bucket_count(K_FREQUENT_MENU_GROUP_HISTOGRAM_NAME, 1, 2);

        f.reset();

        f.metrics.record_menu_group_action(MenuGroup::BrowserViews);
        f.tester
            .borrow()
            .expect_bucket_count(K_FREQUENT_MENU_GROUP_HISTOGRAM_NAME, 1, 3);

        for _ in 0..3 {
            f.metrics.record_menu_group_action(MenuGroup::BrowserViews);
        }
        f.tester
            .borrow()
            .expect_bucket_count(K_FREQUENT_MENU_GROUP_HISTOGRAM_NAME, 2, 1);
    }

    // انعكاس DismissRate.
    #[test]
    fn dismiss_rate() {
        let mut f = Fixture::new();
        f.tester
            .borrow()
            .expect_unique_sample(K_MENU_DISMISS_RATE_HISTOGRAM_NAME, 0, 1);

        for _ in 0..10 {
            f.metrics.record_menu_shown();
        }
        f.tester
            .borrow()
            .expect_bucket_count(K_MENU_DISMISS_RATE_HISTOGRAM_NAME, 1, 10);

        for _ in 0..2 {
            f.metrics.record_menu_dismiss();
        }
        f.tester
            .borrow()
            .expect_bucket_count(K_MENU_DISMISS_RATE_HISTOGRAM_NAME, 1, 12);

        f.metrics.record_menu_dismiss();
        f.tester
            .borrow()
            .expect_bucket_count(K_MENU_DISMISS_RATE_HISTOGRAM_NAME, 2, 1);

        for _ in 0..2 {
            f.metrics.record_menu_dismiss();
        }
        f.tester
            .borrow()
            .expect_bucket_count(K_MENU_DISMISS_RATE_HISTOGRAM_NAME, 3, 1);

        for _ in 0..3 {
            f.metrics.record_menu_dismiss();
        }
        f.tester
            .borrow()
            .expect_bucket_count(K_MENU_DISMISS_RATE_HISTOGRAM_NAME, 4, 1);

        f.fast_forward_days(4);
        f.tester
            .borrow()
            .expect_bucket_count(K_MENU_DISMISS_RATE_HISTOGRAM_NAME, 4, 5);

        f.fast_forward_days(3);
        f.tester
            .borrow()
            .expect_bucket_count(K_MENU_DISMISS_RATE_HISTOGRAM_NAME, 4, 7);
        f.tester
            .borrow()
            .expect_bucket_count(K_MENU_DISMISS_RATE_HISTOGRAM_NAME, 0, 2);
    }

    // انعكاس OpenCount.
    #[test]
    fn open_count() {
        let mut f = Fixture::new();
        f.tester
            .borrow()
            .expect_unique_sample(K_MENU_OPENS_HISTOGRAM_NAME, 0, 1);

        for _ in 0..3 {
            f.metrics.record_menu_shown();
        }
        f.tester
            .borrow()
            .expect_bucket_count(K_MENU_OPENS_HISTOGRAM_NAME, 1, 3);

        for _ in 0..4 {
            f.metrics.record_menu_shown();
        }
        f.tester
            .borrow()
            .expect_bucket_count(K_MENU_OPENS_HISTOGRAM_NAME, 1, 5);
        f.tester
            .borrow()
            .expect_bucket_count(K_MENU_OPENS_HISTOGRAM_NAME, 2, 2);

        f.fast_forward_days(4);
        f.tester
            .borrow()
            .expect_bucket_count(K_MENU_OPENS_HISTOGRAM_NAME, 2, 6);
        f.tester
            .borrow()
            .expect_bucket_count(K_MENU_OPENS_HISTOGRAM_NAME, 0, 1);

        f.fast_forward_days(3);
        f.tester
            .borrow()
            .expect_bucket_count(K_MENU_OPENS_HISTOGRAM_NAME, 2, 8);
        f.tester
            .borrow()
            .expect_bucket_count(K_MENU_OPENS_HISTOGRAM_NAME, 0, 2);
    }

    /// بندا 19/20: `NOTREACHED()` لقيمة MenuGroup خارج
    /// الثلاث إيقاف فوري كما الأصل.
    #[test]
    #[should_panic(expected = "NOTREACHED in GetMenuGroupPrefKey")]
    fn invalid_menu_group_panics() {
        let _group = MenuGroup::from_raw(3);
    }
}
