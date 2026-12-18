// Copyright (c) 2026 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! مقاييس البحث السريع — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1):
//! `components/misc_metrics/quick_search_metrics.{h,cc}`
//! بترتيب الأصل وفروعه، وانعكاس
//! `quick_search_metrics_unittest.cc` بحالتيه بنفس
//! البيانات والتوقعات والترتيب. `TemplateURLService`
//! و`WeeklyStorage` حدّان بأسماء الأصل. وفق SPEC-AR.md
//! بنود 13–20.
//!
//! ## بنود 19/20 — الإيقاف
//! `CHECK(registry)` في `RegisterPrefs` و`CHECK(storage)`
//! (موضعان) و`CHECK(key)` في `MaybeInitStorage`: كلها
//! ثوابت داخلية مستحيلة الغياب بعقود الأصل (السجل يمرر
//! دائمًا، وكل `Action` من 1 إلى 11 له مفتاح ومخزن
//! بعد التهيئة)؛ هنا `None` إيقاف فوري كامل `panic!`
//! كما الأصل، مختبر `should_panic` للسجل ولدالة الفحص
//! الداخلية. كلمة مفتاحية غريبة أو غياب نقرات أخطاء
//! عادية كما الأصل بلا إيقاف.

use crate::bounds::{
    ClockHandle, HistogramHandle, PrefHandle, PrefRegistrySimple, Time, TimeDelta, TimerHandle,
    WeeklyStorageBoundary,
};
use crate::brave_search_metrics::TemplateUrlServiceBoundary;
use crate::pref_names::{
    K_MISC_METRICS_QUICK_SEARCH_ACTION_STORAGE, K_MISC_METRICS_QUICK_SEARCH_LAST_CLICK_TIME,
};
use std::collections::BTreeMap;

/// `kQuickSearchMostUsedActionHistogramName`.
pub const K_QUICK_SEARCH_MOST_USED_ACTION_HISTOGRAM_NAME: &str = "Brave.Search.QuickMostUsedAction";

/// يقابل `enum class Action` بقيمه وترتيبه.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Action {
    /// `kLeo = 1`.
    Leo = 1,
    /// `kDefaultEngine = 2`.
    DefaultEngine = 2,
    /// `kGoogle = 3`.
    Google = 3,
    /// `kYouTube = 4`.
    YouTube = 4,
    /// `kBing = 5`.
    Bing = 5,
    /// `kEcosia = 6`.
    Ecosia = 6,
    /// `kDuckDuckGo = 7`.
    DuckDuckGo = 7,
    /// `kQwant = 8`.
    Qwant = 8,
    /// `kStartpage = 9`.
    Startpage = 9,
    /// `kBrave = 10`.
    Brave = 10,
    /// `kOther = 11` (`kMaxValue = kOther`).
    Other = 11,
}

impl Action {
    fn from_value(value: i32) -> Self {
        match value {
            1 => Action::Leo,
            2 => Action::DefaultEngine,
            3 => Action::Google,
            4 => Action::YouTube,
            5 => Action::Bing,
            6 => Action::Ecosia,
            7 => Action::DuckDuckGo,
            8 => Action::Qwant,
            9 => Action::Startpage,
            10 => Action::Brave,
            _ => Action::Other,
        }
    }
}

/// `kReportUpdateInterval`.
const K_REPORT_UPDATE_INTERVAL: TimeDelta = TimeDelta::days(1);

/// يقابل `kActionKeys` بترتيب الأصل.
const K_ACTION_KEYS: [(Action, &str); 11] = [
    (Action::Leo, "leo"),
    (Action::DefaultEngine, "default_engine"),
    (Action::Google, "google"),
    (Action::YouTube, "youtube"),
    (Action::Bing, "bing"),
    (Action::Ecosia, "ecosia"),
    (Action::DuckDuckGo, "duckduckgo"),
    (Action::Qwant, "qwant"),
    (Action::Startpage, "startpage"),
    (Action::Brave, "brave"),
    (Action::Other, "other"),
];

/// يقابل `kKeywordToAction` بترتيب الأصل.
const K_KEYWORD_TO_ACTION: [(&str, Action); 9] = [
    (":g", Action::Google),
    (":yt", Action::YouTube),
    (":b", Action::Bing),
    (":e", Action::Ecosia),
    (":d", Action::DuckDuckGo),
    (":dl", Action::DuckDuckGo),
    (":q", Action::Qwant),
    (":sp", Action::Startpage),
    (":br", Action::Brave),
];

/// فحص `CHECK(x)` الداخلي: غياب القيمة إيقاف فوري كما
/// الأصل (بندا 19/20).
fn check<T>(value: Option<T>, name: &str) -> T {
    match value {
        Some(value) => value,
        None => panic!("CHECK failed: {name}"),
    }
}

/// مصنع مخازن الأفعال عند حد الربط: في الأصل
/// `WeeklyStorage(local_state, kMiscMetricsQuickSearchActionStorage, key)`.
pub type ActionStorageFactory = Box<dyn FnMut(&str) -> Box<dyn WeeklyStorageBoundary>>;

/// Reports metrics for the Android quick search feature.
/// يقابل `QuickSearchMetrics`.
pub struct QuickSearchMetrics {
    local_state: PrefHandle,
    clock: ClockHandle,
    histogram: HistogramHandle,
    timer: TimerHandle,
    template_url_service: Option<Box<dyn TemplateUrlServiceBoundary>>,
    action_storages: BTreeMap<Action, Box<dyn WeeklyStorageBoundary>>,
    storage_factory: ActionStorageFactory,
}

impl QuickSearchMetrics {
    /// يقابل المنشئ ثم `UpdateMetrics()`.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        local_state: PrefHandle,
        clock: ClockHandle,
        histogram: HistogramHandle,
        timer: TimerHandle,
        template_url_service: Option<Box<dyn TemplateUrlServiceBoundary>>,
        storage_factory: ActionStorageFactory,
    ) -> Self {
        let mut metrics = QuickSearchMetrics {
            local_state,
            clock,
            histogram,
            timer,
            template_url_service,
            action_storages: BTreeMap::new(),
            storage_factory,
        };
        metrics.update_metrics();
        metrics
    }

    /// يقابل `RegisterPrefs(registry)` بترتيب الأصل.
    pub fn register_prefs(registry: Option<&mut dyn PrefRegistrySimple>) {
        let registry = check(registry, "registry");
        registry.register_dictionary_pref(K_MISC_METRICS_QUICK_SEARCH_ACTION_STORAGE);
        registry.register_time_pref(K_MISC_METRICS_QUICK_SEARCH_LAST_CLICK_TIME, Time::NULL);
    }

    /// يقابل `RecordQuickSearch(is_leo, keyword)`.
    pub fn record_quick_search(&mut self, is_leo: bool, keyword: &str) {
        self.maybe_init_storage();
        self.local_state.borrow_mut().set_time(
            K_MISC_METRICS_QUICK_SEARCH_LAST_CLICK_TIME,
            self.clock.now(),
        );
        let action = self.resolve_action(is_leo, keyword);
        let storage = check(self.action_storages.get_mut(&action), "storage");
        storage.add_delta(1);
        self.report_most_used_action();
    }

    /// يقابل `ResolveAction(is_leo, keyword)` بفروعه
    /// بترتيب الأصل.
    fn resolve_action(&self, is_leo: bool, keyword: &str) -> Action {
        if is_leo {
            return Action::Leo;
        }

        if !keyword.is_empty() {
            if let Some(service) = &self.template_url_service {
                if let Some(default_keyword) = service.get_default_search_provider_keyword() {
                    if default_keyword == keyword {
                        return Action::DefaultEngine;
                    }
                }
            }
        }

        if let Some((_, action)) = K_KEYWORD_TO_ACTION
            .iter()
            .find(|(known, _)| *known == keyword)
        {
            return *action;
        }

        Action::Other
    }

    /// يقابل `MaybeInitStorage()`.
    fn maybe_init_storage(&mut self) {
        for i in 1..=Action::Other as i32 {
            let action = Action::from_value(i);
            if self.action_storages.contains_key(&action) {
                continue;
            }
            let key = check(
                K_ACTION_KEYS
                    .iter()
                    .find(|(known, _)| *known == action)
                    .map(|(_, key)| *key),
                "key",
            );
            let storage = (self.storage_factory)(key);
            self.action_storages.insert(action, storage);
        }
    }

    /// يقابل `ReportMostUsedAction()` بفروعه بترتيب
    /// الأصل.
    fn report_most_used_action(&mut self) {
        let last_click = self
            .local_state
            .borrow()
            .get_time(K_MISC_METRICS_QUICK_SEARCH_LAST_CLICK_TIME);
        if last_click.is_null() || (self.clock.now() - last_click) > TimeDelta::days(7) {
            return;
        }

        self.maybe_init_storage();

        let mut max_count: u64 = 0;
        let mut most_used: Option<Action> = None;

        // Iterate through enum values in order to ensure
        // deterministic behavior
        for i in 1..=Action::Other as i32 {
            let action = Action::from_value(i);
            let storage = check(self.action_storages.get(&action), "storage");
            let sum = storage.get_weekly_sum();
            if sum > max_count {
                max_count = sum;
                most_used = Some(action);
            }
        }

        if let Some(most_used) = most_used {
            // UMA_HISTOGRAM_ENUMERATION بحد kMaxValue + 1.
            self.histogram.borrow_mut().uma_histogram_enumeration(
                K_QUICK_SEARCH_MOST_USED_ACTION_HISTOGRAM_NAME,
                most_used as i32,
                Action::Other as i32 + 1,
            );
        }
    }

    /// يقابل `UpdateMetrics()`؛ عامة لأن تنفيذ المؤقّت
    /// حدّ ربط والاختبارات تستدعيها كما يطلقها المؤقّت
    /// اليومي.
    pub fn update_metrics(&mut self) {
        self.report_most_used_action();
        self.set_up_timer();
    }

    /// يقابل `SetUpTimer()`.
    fn set_up_timer(&self) {
        self.timer
            .borrow_mut()
            .start_at(self.clock.now() + K_REPORT_UPDATE_INTERVAL);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bounds::{
        FakeClock, FakeWallClockTimer, FakeWeeklyStorage, HistogramTester, TestingPrefService,
    };
    use crate::engine_ids::SearchEngineType;
    use std::cell::RefCell;
    use std::rc::Rc;

    struct FakeTemplateUrlService;

    impl TemplateUrlServiceBoundary for FakeTemplateUrlService {
        fn get_default_search_provider_engine_type(&self) -> Option<SearchEngineType> {
            Some(SearchEngineType::Brave)
        }
        fn get_default_search_provider_keyword(&self) -> Option<String> {
            // المزود الافتراضي في اختبار الأصل: Brave
            // Search بكلمة ":br".
            Some(":br".to_string())
        }
    }

    // يقابل QuickSearchMetricsTest.
    struct Fixture {
        clock: FakeClock,
        tester: Rc<RefCell<HistogramTester>>,
        metrics: QuickSearchMetrics,
    }

    impl Fixture {
        fn new() -> Self {
            let clock = FakeClock::new(Time::from_micros_since_unix_epoch(1_700_000_000_000_000));
            let local_state = Rc::new(RefCell::new(TestingPrefService::new()));
            QuickSearchMetrics::register_prefs(Some(&mut *local_state.borrow_mut()));
            let tester = Rc::new(RefCell::new(HistogramTester::new()));
            let clock_handle: ClockHandle = Rc::new(clock.clone());
            let factory_clock = clock_handle.clone();
            let metrics = QuickSearchMetrics::new(
                local_state as PrefHandle,
                clock_handle,
                tester.clone() as HistogramHandle,
                Rc::new(RefCell::new(FakeWallClockTimer::new())) as TimerHandle,
                Some(Box::new(FakeTemplateUrlService)),
                Box::new(move |key: &str| {
                    Box::new(FakeWeeklyStorage::with_dict_key(
                        factory_clock.clone(),
                        K_MISC_METRICS_QUICK_SEARCH_ACTION_STORAGE,
                        key,
                    )) as Box<dyn WeeklyStorageBoundary>
                }),
            );
            Fixture {
                clock,
                tester,
                metrics,
            }
        }

        fn fast_forward_days(&mut self, days: i64) {
            for _ in 0..days {
                self.clock.advance(TimeDelta::days(1));
                self.metrics.update_metrics();
            }
        }
    }

    // انعكاس Basic.
    #[test]
    fn basic() {
        let mut f = Fixture::new();
        // No clicks yet — nothing reported.
        f.tester
            .borrow()
            .expect_total_count(K_QUICK_SEARCH_MOST_USED_ACTION_HISTOGRAM_NAME, 0);

        // Record clicks in enum order: Leo, DefaultEngine,
        // Google, DuckDuckGo
        f.metrics.record_quick_search(true, "");
        f.tester.borrow().expect_unique_sample(
            K_QUICK_SEARCH_MOST_USED_ACTION_HISTOGRAM_NAME,
            Action::Leo as i32,
            1,
        );

        f.metrics.record_quick_search(false, ":br");
        f.metrics.record_quick_search(false, ":br");
        f.tester.borrow().expect_bucket_count(
            K_QUICK_SEARCH_MOST_USED_ACTION_HISTOGRAM_NAME,
            Action::DefaultEngine as i32,
            1,
        );

        for _ in 0..3 {
            f.metrics.record_quick_search(false, ":g");
        }
        f.tester.borrow().expect_bucket_count(
            K_QUICK_SEARCH_MOST_USED_ACTION_HISTOGRAM_NAME,
            Action::Google as i32,
            1,
        );

        for _ in 0..4 {
            f.metrics.record_quick_search(false, ":d");
        }
        f.tester.borrow().expect_bucket_count(
            K_QUICK_SEARCH_MOST_USED_ACTION_HISTOGRAM_NAME,
            Action::DuckDuckGo as i32,
            1,
        );

        f.tester
            .borrow()
            .expect_total_count(K_QUICK_SEARCH_MOST_USED_ACTION_HISTOGRAM_NAME, 10);
    }

    // انعكاس DailyReport.
    #[test]
    fn daily_report() {
        let mut f = Fixture::new();
        f.metrics.record_quick_search(false, ":yt");

        // Daily timer re-reports for 6 days (6 more
        // samples), for a total of 7.
        f.fast_forward_days(6);
        f.tester.borrow().expect_bucket_count(
            K_QUICK_SEARCH_MOST_USED_ACTION_HISTOGRAM_NAME,
            Action::YouTube as i32,
            7,
        );

        f.fast_forward_days(7);
        f.tester.borrow().expect_unique_sample(
            K_QUICK_SEARCH_MOST_USED_ACTION_HISTOGRAM_NAME,
            Action::YouTube as i32,
            7,
        );
    }

    /// بندا 19/20: `CHECK(registry)` إيقاف فوري كما
    /// الأصل.
    #[test]
    #[should_panic(expected = "CHECK failed: registry")]
    fn null_registry_panics() {
        QuickSearchMetrics::register_prefs(None);
    }

    /// بندا 19/20: `CHECK(storage)`/`CHECK(key)` إيقاف
    /// فوري كما الأصل (ثوابت داخلية لا تُبلغ من الواجهة
    /// العامة، فتُختبر دالة الفحص نفسها).
    #[test]
    #[should_panic(expected = "CHECK failed: storage")]
    fn missing_storage_panics() {
        let _storage: &mut Box<dyn WeeklyStorageBoundary> = check(None, "storage");
    }
}
