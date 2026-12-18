// Copyright (c) 2025 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! مراقب المتصفح الافتراضي — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1):
//! `components/misc_metrics/default_browser_monitor.{h,cc}`
//! بترتيب الأصل وفروعه، وانعكاس
//! `default_browser_monitor_unittest.cc` بحالاته الثلاث
//! بنفس البيانات والتوقعات والترتيب. فحص النظام الفعلي
//! (`Delegate::IsDefaultBrowser` على ThreadPool) والمؤقّت
//! حدود بأسماء الأصل؛ على Android لا Delegate ولا
//! مؤقّت في الأصل ويُستدعى
//! `OnDefaultBrowserStateReceived` من الخارج. وفق
//! SPEC-AR.md بنود 13–20؛ لا NOTREACHED/CHECK/DCHECK
//! في هذا الملف.

use crate::bounds::{ClockHandle, HistogramHandle, TimeDelta, TimerHandle};
use std::cell::RefCell;
use std::rc::Rc;

/// `kDefaultBrowserHistogramName`.
pub const K_DEFAULT_BROWSER_HISTOGRAM_NAME: &str = "Brave.Core.IsDefault";
/// `kDefaultBrowserDailyHistogramName`.
pub const K_DEFAULT_BROWSER_DAILY_HISTOGRAM_NAME: &str = "Brave.Core.IsDefaultDaily.2";

// خارج Android في الأصل:
/// `kRegularCheckInterval`.
const K_REGULAR_CHECK_INTERVAL: TimeDelta = TimeDelta::hours(3);
/// `kFirstRunDelay`.
const K_FIRST_RUN_DELAY: TimeDelta = TimeDelta::minutes(5);
/// `kSubsequentStartupDelay`.
const K_SUBSEQUENT_STARTUP_DELAY: TimeDelta = TimeDelta::seconds(10);

/// يقابل `DefaultBrowserMonitor::Observer`.
pub trait DefaultBrowserMonitorObserver {
    /// Called when the default browser status changes.
    fn on_default_browser_status_changed(&mut self, is_default: bool);
}

/// يقابل `DefaultBrowserMonitor::Delegate` (خارج Android
/// في الأصل).
pub trait DefaultBrowserMonitorDelegate {
    fn is_default_browser(&self) -> bool;
    fn is_first_run(&self) -> bool;
}

/// Periodically checks if the browser is the default
/// browser and reports the relevant metrics via P3A.
/// يقابل `DefaultBrowserMonitor`.
pub struct DefaultBrowserMonitor {
    delegate: Option<Box<dyn DefaultBrowserMonitorDelegate>>,
    timer: Option<TimerHandle>,
    clock: ClockHandle,
    histogram: HistogramHandle,
    is_android: bool,
    cached_default_status: Option<bool>,
    observers: Vec<Rc<RefCell<dyn DefaultBrowserMonitorObserver>>>,
}

impl DefaultBrowserMonitor {
    /// يقابل منشئ خارج Android
    /// `DefaultBrowserMonitor(std::unique_ptr<Delegate>)`.
    pub fn new(
        delegate: Box<dyn DefaultBrowserMonitorDelegate>,
        timer: TimerHandle,
        clock: ClockHandle,
        histogram: HistogramHandle,
    ) -> Self {
        DefaultBrowserMonitor {
            delegate: Some(delegate),
            timer: Some(timer),
            clock,
            histogram,
            is_android: false,
            cached_default_status: None,
            observers: Vec::new(),
        }
    }

    /// يقابل منشئ Android `DefaultBrowserMonitor()`.
    pub fn new_android(clock: ClockHandle, histogram: HistogramHandle) -> Self {
        DefaultBrowserMonitor {
            delegate: None,
            timer: None,
            clock,
            histogram,
            is_android: true,
            cached_default_status: None,
            observers: Vec::new(),
        }
    }

    /// يقابل `Start()` (خارج Android): جدولة أول فحص بعد
    /// تأخير أول تشغيل أو تأخير بدء لاحق كما الأصل.
    pub fn start(&self) {
        if self.is_android {
            return;
        }
        // المنشئان يجعلان غياب delegate مقترنًا دائمًا
        // بـAndroid؛ if let تلغي expect الذي لا مقابل
        // CHECK له في الأصل (R8-MISC-02، بندا 19/20).
        let Some(delegate) = self.delegate.as_ref() else {
            return;
        };
        let delay = if delegate.is_first_run() {
            K_FIRST_RUN_DELAY
        } else {
            K_SUBSEQUENT_STARTUP_DELAY
        };
        if let Some(timer) = &self.timer {
            timer.borrow_mut().start_at(self.clock.now() + delay);
        }
    }

    /// يقابل `CheckDefaultBrowserState()` (خارج Android):
    /// في الأصل `ThreadPool::PostTaskAndReplyWithResult`
    /// بمهام `MayBlock/BEST_EFFORT/SKIP_ON_SHUTDOWN` ثم
    /// الرد إلى `OnDefaultBrowserStateReceived`؛ هنا الحد
    /// ينفذ الفحص والرد بنفس الترتيب، والخيط ربط إنتاجي
    /// (عيب MISC-01).
    pub fn check_default_browser_state(&mut self) {
        if self.is_android {
            return;
        }
        let Some(delegate) = self.delegate.as_ref() else {
            return;
        };
        let is_default = delegate.is_default_browser();
        self.on_default_browser_state_received(is_default);
    }

    /// Updates the default browser status, reports metrics,
    /// and notifies observers if the status changed. On
    /// desktop, this is called automatically by the monitor.
    /// On Android, this should be called when the status is
    /// determined. يقابل `OnDefaultBrowserStateReceived`.
    pub fn on_default_browser_state_received(&mut self, is_default: bool) {
        let status_changed = self.cached_default_status != Some(is_default);

        self.cached_default_status = Some(is_default);

        {
            let mut histogram = self.histogram.borrow_mut();
            histogram.uma_histogram_boolean(K_DEFAULT_BROWSER_HISTOGRAM_NAME, is_default);
            histogram.uma_histogram_boolean(K_DEFAULT_BROWSER_DAILY_HISTOGRAM_NAME, is_default);
        }

        if status_changed {
            for observer in &self.observers {
                observer
                    .borrow_mut()
                    .on_default_browser_status_changed(is_default);
            }
        }

        if !self.is_android {
            if let Some(timer) = &self.timer {
                timer
                    .borrow_mut()
                    .start_at(self.clock.now() + K_REGULAR_CHECK_INTERVAL);
            }
        }
    }

    /// Returns the cached default browser status. Returns
    /// nullopt if status hasn't been determined yet.
    /// يقابل `GetCachedDefaultStatus()`.
    pub fn get_cached_default_status(&self) -> Option<bool> {
        self.cached_default_status
    }

    /// يقابل `AddObserver(observer)`.
    pub fn add_observer(&mut self, observer: Rc<RefCell<dyn DefaultBrowserMonitorObserver>>) {
        self.observers.push(observer);
    }

    /// يقابل `RemoveObserver(observer)`.
    pub fn remove_observer(&mut self, observer: &Rc<RefCell<dyn DefaultBrowserMonitorObserver>>) {
        self.observers.retain(|o| !Rc::ptr_eq(o, observer));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bounds::{FakeClock, FakeWallClockTimer, HistogramTester, Time};
    use std::cell::Cell;

    struct TestDelegate {
        is_default: Rc<Cell<bool>>,
    }

    impl DefaultBrowserMonitorDelegate for TestDelegate {
        fn is_default_browser(&self) -> bool {
            self.is_default.get()
        }
        fn is_first_run(&self) -> bool {
            false
        }
    }

    // يقابل DefaultBrowserMonitorUnitTest خارج Android:
    // CreateMonitor يبدأ ثم يتقدم 5 دقائق فيطلق الفحص
    // الأول؛ هنا نستدعي الفحص نفسه بعد Start بنفس
    // الترتيب، وكل تقدم 4 ساعات في الأصل يقابله فحص
    // واحد (المؤقّت كل 3 ساعات).
    struct Fixture {
        mocked_is_default: Rc<Cell<bool>>,
        tester: Rc<RefCell<HistogramTester>>,
        monitor: Option<DefaultBrowserMonitor>,
    }

    impl Fixture {
        fn new() -> Self {
            Fixture {
                mocked_is_default: Rc::new(Cell::new(false)),
                tester: Rc::new(RefCell::new(HistogramTester::new())),
                monitor: None,
            }
        }
        fn create_monitor(&mut self) {
            let clock = FakeClock::new(Time::from_micros_since_unix_epoch(1_700_000_000_000_000));
            let timer: TimerHandle = Rc::new(RefCell::new(FakeWallClockTimer::new()));
            let mut monitor = DefaultBrowserMonitor::new(
                Box::new(TestDelegate {
                    is_default: self.mocked_is_default.clone(),
                }),
                timer,
                Rc::new(clock) as ClockHandle,
                self.tester.clone() as HistogramHandle,
            );
            monitor.start();
            monitor.check_default_browser_state();
            self.monitor = Some(monitor);
        }
        fn set_mocked_default_browser_status(&mut self, is_default: bool) {
            self.mocked_is_default.set(is_default);
        }
        fn fast_forward_next_check(&mut self) {
            self.monitor
                .as_mut()
                .expect("monitor created")
                .check_default_browser_state();
        }
    }

    // انعكاس ReportsIsNotDefaultState.
    #[test]
    fn reports_is_not_default_state() {
        let mut f = Fixture::new();
        f.set_mocked_default_browser_status(false);
        f.create_monitor();
        f.tester
            .borrow()
            .expect_unique_sample(K_DEFAULT_BROWSER_HISTOGRAM_NAME, 0, 1);
        f.tester
            .borrow()
            .expect_unique_sample(K_DEFAULT_BROWSER_DAILY_HISTOGRAM_NAME, 0, 1);
    }

    // انعكاس ReportsIsDefaultState.
    #[test]
    fn reports_is_default_state() {
        let mut f = Fixture::new();
        f.set_mocked_default_browser_status(true);
        f.create_monitor();
        f.tester
            .borrow()
            .expect_unique_sample(K_DEFAULT_BROWSER_HISTOGRAM_NAME, 1, 1);
        f.tester
            .borrow()
            .expect_unique_sample(K_DEFAULT_BROWSER_DAILY_HISTOGRAM_NAME, 1, 1);
    }

    // انعكاس SwitchingBetweenNoAndYesStates.
    #[test]
    fn switching_between_no_and_yes_states() {
        let mut f = Fixture::new();
        f.set_mocked_default_browser_status(false);
        f.create_monitor();
        f.tester
            .borrow()
            .expect_unique_sample(K_DEFAULT_BROWSER_HISTOGRAM_NAME, 0, 1);
        f.tester
            .borrow()
            .expect_unique_sample(K_DEFAULT_BROWSER_DAILY_HISTOGRAM_NAME, 0, 1);

        f.set_mocked_default_browser_status(true);
        f.fast_forward_next_check();
        f.tester
            .borrow()
            .expect_bucket_count(K_DEFAULT_BROWSER_HISTOGRAM_NAME, 1, 1);
        f.tester
            .borrow()
            .expect_bucket_count(K_DEFAULT_BROWSER_DAILY_HISTOGRAM_NAME, 1, 1);

        f.set_mocked_default_browser_status(false);
        f.fast_forward_next_check();
        f.tester
            .borrow()
            .expect_bucket_count(K_DEFAULT_BROWSER_HISTOGRAM_NAME, 0, 2);
        f.tester
            .borrow()
            .expect_bucket_count(K_DEFAULT_BROWSER_DAILY_HISTOGRAM_NAME, 0, 2);
        f.tester
            .borrow()
            .expect_total_count(K_DEFAULT_BROWSER_HISTOGRAM_NAME, 3);
        f.tester
            .borrow()
            .expect_total_count(K_DEFAULT_BROWSER_DAILY_HISTOGRAM_NAME, 3);
    }

    #[test]
    fn observer_notified_only_on_change() {
        // من عندنا: إشعار المراقبين عند التغير فقط كما
        // فرع الأصل، وحالة Android بلا مؤقّت.
        #[derive(Default)]
        struct Recorder {
            seen: Vec<bool>,
        }
        impl DefaultBrowserMonitorObserver for Recorder {
            fn on_default_browser_status_changed(&mut self, is_default: bool) {
                self.seen.push(is_default);
            }
        }
        let clock = FakeClock::new(Time::from_micros_since_unix_epoch(1_700_000_000_000_000));
        let tester = Rc::new(RefCell::new(HistogramTester::new()));
        let mut monitor = DefaultBrowserMonitor::new_android(
            Rc::new(clock) as ClockHandle,
            tester.clone() as HistogramHandle,
        );
        assert_eq!(monitor.get_cached_default_status(), None);
        let recorder = Rc::new(RefCell::new(Recorder::default()));
        monitor.add_observer(recorder.clone());
        monitor.on_default_browser_state_received(true);
        monitor.on_default_browser_state_received(true);
        monitor.on_default_browser_state_received(false);
        assert_eq!(recorder.borrow().seen, vec![true, false]);
        assert_eq!(monitor.get_cached_default_status(), Some(false));
        monitor
            .remove_observer(&(recorder.clone() as Rc<RefCell<dyn DefaultBrowserMonitorObserver>>));
        monitor.on_default_browser_state_received(true);
        assert_eq!(recorder.borrow().seen, vec![true, false]);
    }

    // مراجعة R8-MISC-02: على Android لا Start ولا فحص
    // في الأصل، وغياب delegate لا يوقف العملية.
    #[test]
    fn android_start_and_check_are_noops() {
        let clock = FakeClock::new(Time::from_micros_since_unix_epoch(1_700_000_000_000_000));
        let tester = Rc::new(RefCell::new(HistogramTester::new()));
        let mut monitor = DefaultBrowserMonitor::new_android(
            Rc::new(clock) as ClockHandle,
            tester.clone() as HistogramHandle,
        );
        monitor.start();
        monitor.check_default_browser_state();
        tester
            .borrow()
            .expect_total_count(K_DEFAULT_BROWSER_HISTOGRAM_NAME, 0);
    }
}
