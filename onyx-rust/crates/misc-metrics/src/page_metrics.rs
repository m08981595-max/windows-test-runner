// Copyright (c) 2022 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! مقاييس الصفحات — ترجمة حرفية إلى Rust من brave-core
//! (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1):
//! `components/misc_metrics/page_metrics.{h,cc}` بترتيب
//! الأصل وفروعه، وانعكاس `page_metrics_unittest.cc`
//! بحالاته الثماني بنفس البيانات والتوقعات والترتيب.
//! حدود Chromium بأسماء الأصل: `HistoryService`
//! (تنوع النطاقات وعدّ السجل، غير متزامنة في الأصل
//! وتقابلها هنا نتائج حدّ متزامنة — عيب MISC-09)،
//! `BookmarkCounter`، إعداد ترقية HTTPS من Shields،
//! مراقبا `StatisticsRecorder` و`PrefChangeRegistrar`
//! (المستدعي ينادي الدوال نفسها عند الإشعار)، و
//! `WeeklyStorage`. وفق SPEC-AR.md بنود 13–20.
//!
//! ## بنود 19/20 — الإيقاف
//! `DCHECK(local_state)` و`DCHECK(history_service)` و
//! `DCHECK(template_url_service)` في المنشئ: مراجعة
//! R8-MISC-04 نمذجتها بالنوع (معاملات غير اختيارية)
//! فالغياب مستحيل بنيويًا ولا `expect` بعد DCHECK
//! يوسّع الإيقاف فوق الأصل في release. مخازن
//! `InitStorage` الأربعة تُهيَّأ قبل كل استعمال كما
//! الأصل، و`if let` يلغي `expect`اتها بلا مقابل
//! أصلي. بقية الفروع (OTR، مقام صغير، غياب حالة
//! افتراضية، نتيجة غير منتهية) أخطاء عادية كما الأصل
//! بلا إيقاف.

use crate::bounds::{
    ClockHandle, CustomAttributesHandle, HistogramHandle, PrefHandle, PrefRegistrySimple, Time,
    TimeDelta, TimerHandle, WeeklyStorageBoundary,
};
use crate::brave_search_metrics::{BraveSearchMetrics, TemplateUrlServiceBoundary};
use crate::bucket;
use crate::default_browser_monitor::DefaultBrowserMonitorObserver;
use crate::media_session_metrics::MediaSessionMetricsObserver;
use crate::navigation_source_metrics::NavigationSourceMetrics;
use crate::pref_names::{
    K_MISC_METRICS_COMBINED_SEARCH_STUDY_FRAME_START_TIME,
    K_MISC_METRICS_COMBINED_SEARCH_STUDY_MEDIA_TIME,
    K_MISC_METRICS_COMBINED_SEARCH_STUDY_SEARCH_MADE, K_MISC_METRICS_FAILED_HTTPS_UPGRADE_COUNT,
    K_MISC_METRICS_FAILED_HTTPS_UPGRADE_METRIC_ADDED_TIME,
    K_MISC_METRICS_INTERSTITIAL_ALLOW_DECISION_COUNT, K_MISC_METRICS_PAGES_LOADED_COUNT,
    K_MISC_METRICS_PAGES_RELOADED_COUNT,
};
use std::cell::RefCell;
use std::rc::Rc;

/// `kPagesLoadedNonRewardsHistogramName`.
pub const K_PAGES_LOADED_NON_REWARDS_HISTOGRAM_NAME: &str = "Brave.Core.PagesLoaded.NonRewards";
/// `kPagesLoadedRewardsHistogramName`.
pub const K_PAGES_LOADED_REWARDS_HISTOGRAM_NAME: &str = "Brave.Core.PagesLoaded.Rewards";
/// `kPagesLoadedRewardsWalletHistogramName`.
pub const K_PAGES_LOADED_REWARDS_WALLET_HISTOGRAM_NAME: &str =
    "Brave.Core.PagesLoaded.RewardsWallet";
/// `kPagesReloadedHistogramName`.
pub const K_PAGES_RELOADED_HISTOGRAM_NAME: &str = "Brave.Core.PagesReloaded";
/// `kDomainsLoadedDefaultHistogramName`.
pub const K_DOMAINS_LOADED_DEFAULT_HISTOGRAM_NAME: &str = "Brave.Core.DomainsLoaded.Default";
/// `kDomainsLoadedNonDefaultHistogramName`.
pub const K_DOMAINS_LOADED_NON_DEFAULT_HISTOGRAM_NAME: &str = "Brave.Core.DomainsLoaded.NonDefault";
/// `kFailedHTTPSUpgradesHistogramName`.
pub const K_FAILED_HTTPS_UPGRADES_HISTOGRAM_NAME: &str = "Brave.Core.FailedHTTPSUpgrades.2";
/// `kBookmarkCountHistogramName`.
pub const K_BOOKMARK_COUNT_HISTOGRAM_NAME: &str = "Brave.Core.BookmarkCount";
/// `kFirstPageLoadTimeHistogramName`.
pub const K_FIRST_PAGE_LOAD_TIME_HISTOGRAM_NAME: &str = "Brave.Core.FirstPageLoadTime";
/// `kSearchBraveDailyHistogramName` (معلن في الأصل ولا
/// يستعمله هذا الملف).
pub const K_SEARCH_BRAVE_DAILY_HISTOGRAM_NAME: &str = "Brave.Search.BraveDaily.2";
/// `kTorWindowUsedHistogramName` (معلن في الأصل ولا
/// يستعمله هذا الملف).
pub const K_TOR_WINDOW_USED_HISTOGRAM_NAME: &str = "Brave.Core.TorWindowUsed";
/// `kCombinedSearchStudyHistogramName`.
pub const K_COMBINED_SEARCH_STUDY_HISTOGRAM_NAME: &str = "Brave.Core.CombinedSearchStudy";
/// `kCombinedSearchStudySearchQueryAttributeName`.
pub const K_COMBINED_SEARCH_STUDY_SEARCH_QUERY_ATTRIBUTE_NAME: &str = "search_query";
/// `kCombinedSearchStudyMediaUsageAttributeName`.
pub const K_COMBINED_SEARCH_STUDY_MEDIA_USAGE_ATTRIBUTE_NAME: &str = "media_usage_min";
/// `kCombinedSearchStudyUniquePagesAttributeName`.
pub const K_COMBINED_SEARCH_STUDY_UNIQUE_PAGES_ATTRIBUTE_NAME: &str = "unique_pages";

/// حد `brave_rewards::prefs::kEnabled`
/// (`components/brave_rewards/core/pref_names.h`).
pub const K_REWARDS_ENABLED_PREF: &str = "brave.rewards.enabled";
/// حد `brave_rewards::prefs::kExternalWalletType`.
pub const K_REWARDS_EXTERNAL_WALLET_TYPE_PREF: &str = "brave.rewards.external_wallet_type";

/// `kPagesLoadedBuckets`.
const K_PAGES_LOADED_BUCKETS: [i32; 6] = [0, 10, 50, 100, 500, 1000];
/// `kDomainsLoadedBuckets`.
const K_DOMAINS_LOADED_BUCKETS: [i32; 6] = [0, 4, 10, 30, 50, 100];
/// `kFailedHTTPSUpgradeBuckets`.
const K_FAILED_HTTPS_UPGRADE_BUCKETS: [i32; 6] = [0, 25, 50, 100, 300, 700];
/// `kBookmarkCountBuckets`.
const K_BOOKMARK_COUNT_BUCKETS: [i32; 8] = [0, 5, 20, 100, 500, 1000, 5000, 10000];
/// `kFirstPageLoadTimeBuckets`.
const K_FIRST_PAGE_LOAD_TIME_BUCKETS: [i32; 5] = [5, 10, 60, 240, 1440];

/// `kAllPagesLoadedHistogramNames` بترتيب الأصل.
const K_ALL_PAGES_LOADED_HISTOGRAM_NAMES: [&str; 3] = [
    K_PAGES_LOADED_NON_REWARDS_HISTOGRAM_NAME,
    K_PAGES_LOADED_REWARDS_HISTOGRAM_NAME,
    K_PAGES_LOADED_REWARDS_WALLET_HISTOGRAM_NAME,
];

/// `kReportInterval`.
const K_REPORT_INTERVAL: TimeDelta = TimeDelta::minutes(30);
/// `kInitReportDelay`.
const K_INIT_REPORT_DELAY: TimeDelta = TimeDelta::seconds(30);

/// `kInterstitialDecisionHistogramName`.
pub const K_INTERSTITIAL_DECISION_HISTOGRAM_NAME: &str = "interstitial.https_first_mode.decision";

/// `kMinDenominatorForFailedHTTPReport`.
const K_MIN_DENOMINATOR_FOR_FAILED_HTTP_REPORT: u64 = 100;

/// `kCombinedSearchStudyReportInterval`.
const K_COMBINED_SEARCH_STUDY_REPORT_INTERVAL: TimeDelta = TimeDelta::days(1);

/// `kCombinedSearchStudyMediaUsageAttributeThresholds`.
const K_COMBINED_SEARCH_STUDY_MEDIA_USAGE_ATTRIBUTE_THRESHOLDS: [i32; 4] = [0, 5, 30, 120];
/// `kCombinedSearchStudyMediaUsageAttributeValues`.
const K_COMBINED_SEARCH_STUDY_MEDIA_USAGE_ATTRIBUTE_VALUES: [&str; 5] =
    ["0", "1-5", "6-30", "31-120", "121+"];

/// `kCombinedSearchStudyUniquePagesAttributeThresholds`.
const K_COMBINED_SEARCH_STUDY_UNIQUE_PAGES_ATTRIBUTE_THRESHOLDS: [i32; 4] = [0, 4, 49, 149];
/// `kCombinedSearchStudyUniquePagesAttributeValues`.
const K_COMBINED_SEARCH_STUDY_UNIQUE_PAGES_ATTRIBUTE_VALUES: [&str; 5] =
    ["0", "1-4", "5-49", "50-149", "150+"];

/// يقابل `brave_shields::ControlType` بقدر المقارنة مع
/// `ALLOW` في هذا الملف (قيمه في `crates/shields`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ControlType {
    Allow,
    Block,
    BlockThirdParty,
    Default,
}

/// حد `brave_shields::GetHttpsUpgradeControlType(map,
/// GURL())`.
pub trait HttpsUpgradeControlBoundary {
    fn get_https_upgrade_control_type(&self) -> ControlType;
}

/// حد `history::HistoryService` بقدر ما يستعمله الملف:
/// `GetDomainDiversity` (نتيجة `DomainDiversityResults`:
/// قائمة، أولها `seven_day_metric.count` إن وجد) و
/// `GetHistoryCount` (`HistoryCountResult{success,
/// count}`). غير متزامنة في الأصل (عيب MISC-09).
pub trait HistoryServiceBoundary {
    fn get_domain_diversity(&self) -> Vec<Option<i32>>;
    fn get_history_count(&self, frame_start: Time, now: Time) -> (bool, i32);
}

/// حد `browsing_data::BookmarkCounter`: `Restart()` ثم
/// نتيجة `FinishedResult::Value()` إن انتهت؛ `None`
/// يقابل نتيجة غائبة أو غير منتهية في الأصل.
pub trait BookmarkCounterBoundary {
    fn restart(&mut self) -> Option<i64>;
}

/// يقابل `security_interstitials::https_only_mode::Event`
/// بقدر قيمتيه المستعملتين هنا، رمزيًا بأسماء الأصل.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HttpsEvent {
    /// `kUpgradeFailed`.
    UpgradeFailed,
    /// `kUpgradeNetError`.
    UpgradeNetError,
    /// أي حدث آخر.
    Other,
}

/// يقابل `security_interstitials::MetricsHelper::Decision`
/// بقدر قيمة `PROCEED` المستعملة هنا.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InterstitialDecision {
    Proceed,
    Other,
}

/// مصنع مخازن الأسبوع عند حد الربط: في الأصل
/// `WeeklyStorage(local_state, pref_name)`.
pub type WeeklyStorageFactory = Box<dyn FnMut(&str) -> Box<dyn WeeklyStorageBoundary>>;

/// Manages browser page loading metrics, including page
/// load counts, failed HTTPS upgrades, and bookmarks.
/// يقابل `PageMetrics`.
pub struct PageMetrics {
    pages_loaded_storage: Option<Box<dyn WeeklyStorageBoundary>>,
    pages_reloaded_storage: Option<Box<dyn WeeklyStorageBoundary>>,
    interstitial_allow_decisions_storage: Option<Box<dyn WeeklyStorageBoundary>>,
    failed_https_upgrades_storage: Option<Box<dyn WeeklyStorageBoundary>>,
    storage_factory: WeeklyStorageFactory,

    periodic_report_timer: TimerHandle,
    init_timer: TimerHandle,

    bookmark_counter: Option<Box<dyn BookmarkCounterBoundary>>,

    local_state: PrefHandle,
    profile_prefs: PrefHandle,
    https_upgrade_control: Box<dyn HttpsUpgradeControlBoundary>,
    history_service: Box<dyn HistoryServiceBoundary>,
    clock: ClockHandle,
    histogram: HistogramHandle,
    custom_attributes: CustomAttributesHandle,
    #[allow(dead_code)]
    is_android: bool,

    first_run_time_callback: Box<dyn FnMut() -> Time>,
    first_run_time: Time,

    current_domain_count: Option<i32>,

    /// حالة المتصفح الافتراضي المخزنة عند حد الربط
    /// (`default_browser_monitor_->GetCachedDefaultStatus()`).
    cached_default_status: Rc<RefCell<Option<bool>>>,

    brave_search_metrics: BraveSearchMetrics,
    navigation_source_metrics: NavigationSourceMetrics,
}

impl PageMetrics {
    /// يقابل المنشئ بفروعه بترتيب الأصل. تسجيل مراقبة
    /// المتصفح الافتراضي والوسائط و`StatisticsRecorder`
    /// و`PrefChangeRegistrar` عند حد الربط؛ المستدعي
    /// ينادي الدوال المقابلة عند الإشعار.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        local_state: PrefHandle,
        profile_prefs: PrefHandle,
        https_upgrade_control: Box<dyn HttpsUpgradeControlBoundary>,
        history_service: Box<dyn HistoryServiceBoundary>,
        bookmark_counter: Option<Box<dyn BookmarkCounterBoundary>>,
        cached_default_status: Rc<RefCell<Option<bool>>>,
        template_url_service: Box<dyn TemplateUrlServiceBoundary>,
        first_run_time_callback: Box<dyn FnMut() -> Time>,
        clock: ClockHandle,
        histogram: HistogramHandle,
        custom_attributes: CustomAttributesHandle,
        periodic_report_timer: TimerHandle,
        init_timer: TimerHandle,
        storage_factory: WeeklyStorageFactory,
        is_android: bool,
    ) -> Self {
        // DCHECK(local_state/history_service/
        // template_url_service) في الأصل: الغياب مستحيل
        // هنا بالنوع (R8-MISC-04).

        let brave_search_metrics = BraveSearchMetrics::new(
            local_state.clone(),
            clock.clone(),
            histogram.clone(),
            template_url_service,
            is_android,
        );
        let navigation_source_metrics = NavigationSourceMetrics::new(
            local_state.clone(),
            clock.clone(),
            histogram.clone(),
            is_android,
        );

        let metrics = PageMetrics {
            pages_loaded_storage: None,
            pages_reloaded_storage: None,
            interstitial_allow_decisions_storage: None,
            failed_https_upgrades_storage: None,
            storage_factory,
            periodic_report_timer,
            init_timer,
            bookmark_counter,
            local_state,
            profile_prefs,
            https_upgrade_control,
            history_service,
            clock,
            histogram,
            custom_attributes,
            is_android,
            first_run_time_callback,
            first_run_time: Time::NULL,
            current_domain_count: None,
            cached_default_status,
            brave_search_metrics,
            navigation_source_metrics,
        };

        if metrics
            .local_state
            .borrow()
            .get_time(K_MISC_METRICS_COMBINED_SEARCH_STUDY_FRAME_START_TIME)
            .is_null()
        {
            metrics.local_state.borrow_mut().set_time(
                K_MISC_METRICS_COMBINED_SEARCH_STUDY_FRAME_START_TIME,
                metrics.clock.now(),
            );
        }

        metrics
            .init_timer
            .borrow_mut()
            .start_at(metrics.clock.now() + K_INIT_REPORT_DELAY);

        // https_navigation_event_observer_ /
        // interstitial_decision_observer_ عند حد الربط.

        if !metrics
            .local_state
            .borrow()
            .has_pref_path(K_MISC_METRICS_FAILED_HTTPS_UPGRADE_METRIC_ADDED_TIME)
        {
            let midnight = metrics.clock.now().local_midnight();
            metrics.local_state.borrow_mut().set_time(
                K_MISC_METRICS_FAILED_HTTPS_UPGRADE_METRIC_ADDED_TIME,
                midnight,
            );
        }

        // bookmark_counter_->InitWithoutPref عند حد الربط.
        // pref_change_registrar_ على kEnabled و
        // kExternalWalletType عند حد الربط.

        metrics
    }

    /// يقابل `RegisterPrefs(registry)` بترتيب الأصل،
    /// بما فيه تسجيلا البحث والتنقل في آخره.
    pub fn register_prefs(registry: &mut dyn PrefRegistrySimple) {
        registry.register_list_pref(K_MISC_METRICS_PAGES_LOADED_COUNT);
        registry.register_list_pref(K_MISC_METRICS_PAGES_RELOADED_COUNT);
        registry.register_list_pref(K_MISC_METRICS_INTERSTITIAL_ALLOW_DECISION_COUNT);
        registry.register_list_pref(K_MISC_METRICS_FAILED_HTTPS_UPGRADE_COUNT);
        registry.register_time_pref(
            K_MISC_METRICS_FAILED_HTTPS_UPGRADE_METRIC_ADDED_TIME,
            Time::NULL,
        );
        registry.register_time_pref(
            K_MISC_METRICS_COMBINED_SEARCH_STUDY_FRAME_START_TIME,
            Time::NULL,
        );
        registry.register_boolean_pref(K_MISC_METRICS_COMBINED_SEARCH_STUDY_SEARCH_MADE, false);
        registry.register_time_delta_pref(
            K_MISC_METRICS_COMBINED_SEARCH_STUDY_MEDIA_TIME,
            TimeDelta::ZERO,
        );
        BraveSearchMetrics::register_prefs(Some(registry));
        NavigationSourceMetrics::register_prefs(registry);
    }

    /// يقابل `brave_search_metrics()`.
    pub fn brave_search_metrics(&mut self) -> &mut BraveSearchMetrics {
        &mut self.brave_search_metrics
    }

    /// يقابل `navigation_source_metrics()`.
    pub fn navigation_source_metrics(&mut self) -> &mut NavigationSourceMetrics {
        &mut self.navigation_source_metrics
    }

    /// يقابل `IncrementPagesLoadedCount(is_reload, is_otr)`
    /// بفروعه بترتيب الأصل.
    pub fn increment_pages_loaded_count(&mut self, is_reload: bool, is_otr: bool) {
        // VLOG(2) << "PageMetricsService: increment page load count"
        if !is_reload {
            self.navigation_source_metrics
                .increment_pages_loaded_count();
        }
        // Navigation source metrics count OTR pages, but
        // page load storage does not.
        if is_otr {
            return;
        }
        self.init_storage();
        if is_reload {
            if let Some(storage) = self.pages_reloaded_storage.as_mut() {
                storage.add_delta(1);
            }
        } else {
            if self.first_run_time.is_null() {
                self.first_run_time = (self.first_run_time_callback)();
            }
            if self.first_run_time + TimeDelta::days(7) > self.clock.now()
                && self
                    .pages_loaded_storage
                    .as_ref()
                    .is_some_and(|storage| storage.get_weekly_sum() == 0)
            {
                self.report_first_page_load_time();
            }
            if let Some(storage) = self.pages_loaded_storage.as_mut() {
                storage.add_delta(1);
            }
        }
    }

    /// Called when the user makes a typed omnibox search
    /// query. Used by the combined search study metric.
    /// يقابل `RecordOmniboxQuery()`.
    pub fn record_omnibox_query(&self) {
        self.local_state
            .borrow_mut()
            .set_boolean(K_MISC_METRICS_COMBINED_SEARCH_STUDY_SEARCH_MADE, true);
    }

    /// يقابل `OnHttpsNavigationEvent(histogram_name,
    /// name_hash, sample)` بفروعه بترتيب الأصل.
    pub fn on_https_navigation_event(&mut self, event: HttpsEvent) {
        if event != HttpsEvent::UpgradeFailed && event != HttpsEvent::UpgradeNetError {
            return;
        }
        self.init_storage();
        if event == HttpsEvent::UpgradeFailed {
            // VLOG(2) << "PageMetrics: record failed https upgrade";
            if let Some(storage) = self.failed_https_upgrades_storage.as_mut() {
                storage.add_delta(1);
            }
        } else {
            // If the upgrade failed due to a network error,
            // don't consider it in our metrics.
            // kUpgradeFailed will be reported by at the
            // same time, so we need to subtract to
            // compensate. This will only happen if both the
            // HTTPS and HTTP site variants are unavailable.
            // VLOG(2) << "PageMetrics: cancel record failed https upgrade";
            if let Some(storage) = self.failed_https_upgrades_storage.as_mut() {
                storage.sub_delta(1);
            }
        }
    }

    /// يقابل `OnInterstitialDecisionEvent(histogram_name,
    /// name_hash, sample)`.
    pub fn on_interstitial_decision_event(&mut self, decision: InterstitialDecision) {
        if decision != InterstitialDecision::Proceed {
            return;
        }
        self.init_storage();
        if let Some(storage) = self.interstitial_allow_decisions_storage.as_mut() {
            storage.add_delta(1);
        }
    }

    /// يقابل `InitStorage()` بترتيب الأصل.
    fn init_storage(&mut self) {
        if self.pages_reloaded_storage.is_none() {
            self.pages_reloaded_storage =
                Some((self.storage_factory)(K_MISC_METRICS_PAGES_RELOADED_COUNT));
        }
        if self.pages_loaded_storage.is_none() {
            self.pages_loaded_storage =
                Some((self.storage_factory)(K_MISC_METRICS_PAGES_LOADED_COUNT));
        }
        if self.interstitial_allow_decisions_storage.is_none() {
            self.interstitial_allow_decisions_storage = Some((self.storage_factory)(
                K_MISC_METRICS_INTERSTITIAL_ALLOW_DECISION_COUNT,
            ));
        }
        if self.failed_https_upgrades_storage.is_none() {
            self.failed_https_upgrades_storage = Some((self.storage_factory)(
                K_MISC_METRICS_FAILED_HTTPS_UPGRADE_COUNT,
            ));
        }
    }

    /// يقابل `ReportAllMetrics()` بترتيب الأصل؛ عامة لأن
    /// تنفيذ المؤقّتين حدّ ربط والاختبارات تستدعيها كما
    /// يطلقهما المؤقّت.
    pub fn report_all_metrics(&mut self) {
        self.init_storage();
        self.report_domains_loaded();
        self.report_pages_loaded();
        self.report_failed_https_upgrades();
        self.report_bookmark_count();
        self.brave_search_metrics.report_all_metrics();
        self.navigation_source_metrics.report_all_metrics();
        self.report_combined_search_study();
        self.periodic_report_timer
            .borrow_mut()
            .start_at(self.clock.now() + K_REPORT_INTERVAL);
    }

    /// يقابل `ReportDomainsLoaded()` ثم رد
    /// `OnDomainDiversityResult` عند حد الربط المتزامن.
    fn report_domains_loaded(&mut self) {
        // Derived from current profile history. Mutiple
        // profiles will result in metric overwrites which
        // is okay.
        let metrics = self.history_service.get_domain_diversity();
        self.on_domain_diversity_result(metrics);
    }

    /// يقابل `OnDomainDiversityResult(metrics)`.
    fn on_domain_diversity_result(&mut self, metrics: Vec<Option<i32>>) {
        let Some(first) = metrics.first() else {
            return;
        };
        let Some(count) = first else {
            return;
        };
        self.current_domain_count = Some(*count);
        self.report_domains_loaded_with_status();
    }

    /// يقابل `ReportDomainsLoadedWithStatus()`.
    fn report_domains_loaded_with_status(&self) {
        let Some(count) = self.current_domain_count else {
            return;
        };

        let is_default = *self.cached_default_status.borrow();
        let Some(is_default) = is_default else {
            return;
        };

        let (active_metric_name, inactive_metric_name) = if is_default {
            (
                K_DOMAINS_LOADED_DEFAULT_HISTOGRAM_NAME,
                K_DOMAINS_LOADED_NON_DEFAULT_HISTOGRAM_NAME,
            )
        } else {
            (
                K_DOMAINS_LOADED_NON_DEFAULT_HISTOGRAM_NAME,
                K_DOMAINS_LOADED_DEFAULT_HISTOGRAM_NAME,
            )
        };

        bucket::record_to_histogram_bucket(
            &mut *self.histogram.borrow_mut(),
            active_metric_name,
            &K_DOMAINS_LOADED_BUCKETS,
            count,
        );
        self.histogram.borrow_mut().uma_histogram_exact_linear(
            inactive_metric_name,
            i32::MAX - 1,
            7,
        );

        // VLOG(2) << "PageMetrics: domains loaded report"
    }

    /// يقابل `ReportPagesLoaded()` بفروعه بترتيب الأصل؛
    /// عامة لأن `PrefChangeRegistrar` حدّ ربط يناديها
    /// عند تغير prefَي Rewards.
    pub fn report_pages_loaded(&self) {
        let (Some(pages_loaded_storage), Some(pages_reloaded_storage)) =
            (&self.pages_loaded_storage, &self.pages_reloaded_storage)
        else {
            return;
        };
        // Stores a global count in local state to capture
        // page loads across all profiles.
        let pages_loaded_count = pages_loaded_storage.get_weekly_sum();
        let pages_reloaded_count = pages_reloaded_storage.get_weekly_sum();

        // Report based on Rewards status
        let pages_loaded_histogram_name = if self
            .profile_prefs
            .borrow()
            .get_boolean(K_REWARDS_ENABLED_PREF)
        {
            if self
                .profile_prefs
                .borrow()
                .get_string(K_REWARDS_EXTERNAL_WALLET_TYPE_PREF)
                .is_empty()
            {
                K_PAGES_LOADED_REWARDS_HISTOGRAM_NAME
            } else {
                K_PAGES_LOADED_REWARDS_WALLET_HISTOGRAM_NAME
            }
        } else {
            K_PAGES_LOADED_NON_REWARDS_HISTOGRAM_NAME
        };

        for histogram_name in K_ALL_PAGES_LOADED_HISTOGRAM_NAMES {
            if pages_loaded_histogram_name == histogram_name {
                bucket::record_to_histogram_bucket(
                    &mut *self.histogram.borrow_mut(),
                    histogram_name,
                    &K_PAGES_LOADED_BUCKETS,
                    pages_loaded_count as i32,
                );
            } else {
                self.histogram.borrow_mut().uma_histogram_exact_linear(
                    histogram_name,
                    i32::MAX - 1,
                    7,
                );
            }
        }

        // Report reloaded pages
        bucket::record_to_histogram_bucket(
            &mut *self.histogram.borrow_mut(),
            K_PAGES_RELOADED_HISTOGRAM_NAME,
            &K_PAGES_LOADED_BUCKETS,
            pages_reloaded_count as i32,
        );
        // VLOG(2) << "PageMetricsService: pages loaded report"
    }

    /// يقابل `ReportFailedHTTPSUpgrades()` بفروعه بترتيب
    /// الأصل.
    fn report_failed_https_upgrades(&mut self) {
        let https_upgrade_settings = self.https_upgrade_control.get_https_upgrade_control_type();
        if https_upgrade_settings == ControlType::Allow {
            if self
                .local_state
                .borrow()
                .has_pref_path(K_MISC_METRICS_FAILED_HTTPS_UPGRADE_METRIC_ADDED_TIME)
            {
                // If the metric was recorded in the past,
                // but HTTPS-First or HTTPS-Only mode is not
                // enabled, clear all prefs to save on
                // storage.
                self.interstitial_allow_decisions_storage = None;
                self.failed_https_upgrades_storage = None;
                let mut local_state = self.local_state.borrow_mut();
                local_state.clear_pref(K_MISC_METRICS_FAILED_HTTPS_UPGRADE_METRIC_ADDED_TIME);
                local_state.clear_pref(K_MISC_METRICS_FAILED_HTTPS_UPGRADE_COUNT);
                local_state.clear_pref(K_MISC_METRICS_INTERSTITIAL_ALLOW_DECISION_COUNT);
                drop(local_state);
                self.init_storage();
            }
            // Don't report metric if HTTPS-First or
            // HTTPS-Only mode is not enabled.
            return;
        }

        if !self
            .local_state
            .borrow()
            .has_pref_path(K_MISC_METRICS_FAILED_HTTPS_UPGRADE_METRIC_ADDED_TIME)
        {
            let midnight = self.clock.now().local_midnight();
            self.local_state.borrow_mut().set_time(
                K_MISC_METRICS_FAILED_HTTPS_UPGRADE_METRIC_ADDED_TIME,
                midnight,
            );
        }

        let metric_added_time = self
            .local_state
            .borrow()
            .get_time(K_MISC_METRICS_FAILED_HTTPS_UPGRADE_METRIC_ADDED_TIME);

        // InitStorage في ReportAllMetrics قبل هذا
        // التقرير كما الأصل؛ الغياب فرع مستحيل.
        let (Some(pages_loaded_storage), Some(pages_reloaded_storage)) = (
            self.pages_loaded_storage.as_ref(),
            self.pages_reloaded_storage.as_ref(),
        ) else {
            return;
        };
        let pages_loaded = if (self.clock.now() - metric_added_time) < TimeDelta::days(7) {
            let now = self.clock.now().local_midnight();
            pages_loaded_storage.get_period_sum_in_time_range(metric_added_time, now)
                + pages_reloaded_storage.get_period_sum_in_time_range(metric_added_time, now)
        } else {
            pages_loaded_storage.get_weekly_sum() + pages_reloaded_storage.get_weekly_sum()
        };

        let (Some(interstitial_storage), Some(failed_storage)) = (
            self.interstitial_allow_decisions_storage.as_ref(),
            self.failed_https_upgrades_storage.as_ref(),
        ) else {
            return;
        };
        let interstitial_allow_decisions = interstitial_storage.get_weekly_sum();
        let failed_https_upgrades = failed_storage.get_weekly_sum();

        // We want to exclude interstitial allow decisions
        // (applicable to strict mode) from the denominator.
        // When the user clicks "continue", this triggers a
        // page reload. We want to subtract these types of
        // reloads from the denominator, so we can prevent
        // skewing.
        // `interstitial_allow_decisions <= pages_loaded
        // ? pages_loaded - interstitial_allow_decisions : 0`
        let denominator = pages_loaded.saturating_sub(interstitial_allow_decisions);

        if denominator < K_MIN_DENOMINATOR_FOR_FAILED_HTTP_REPORT {
            // VLOG(2) << "PageMetrics: too low for failed https report"
            return;
        }

        let percentage = failed_https_upgrades as f64 / denominator as f64 * 100.0;
        // VLOG(2) << "PageMetrics: failed https upgrade report"
        bucket::record_to_histogram_bucket(
            &mut *self.histogram.borrow_mut(),
            K_FAILED_HTTPS_UPGRADES_HISTOGRAM_NAME,
            &K_FAILED_HTTPS_UPGRADE_BUCKETS,
            (percentage * 100.0) as i32,
        );
    }

    /// يقابل `ReportFirstPageLoadTime()`.
    fn report_first_page_load_time(&self) {
        let minutes_since_load = (self.clock.now() - self.first_run_time).in_minutes();
        bucket::record_to_histogram_bucket(
            &mut *self.histogram.borrow_mut(),
            K_FIRST_PAGE_LOAD_TIME_HISTOGRAM_NAME,
            &K_FIRST_PAGE_LOAD_TIME_BUCKETS,
            minutes_since_load as i32,
        );
    }

    /// يقابل `ReportBookmarkCount()` ثم رد
    /// `OnBookmarkCountResult` عند حد الربط المتزامن.
    fn report_bookmark_count(&mut self) {
        let Some(bookmark_counter) = &mut self.bookmark_counter else {
            return;
        };
        let result = bookmark_counter.restart();
        self.on_bookmark_count_result(result);
    }

    /// يقابل `OnBookmarkCountResult(result)`.
    fn on_bookmark_count_result(&self, result: Option<i64>) {
        let Some(value) = result else {
            return;
        };
        bucket::record_to_histogram_bucket(
            &mut *self.histogram.borrow_mut(),
            K_BOOKMARK_COUNT_HISTOGRAM_NAME,
            &K_BOOKMARK_COUNT_BUCKETS,
            value as i32,
        );
    }

    /// يقابل `ReportCombinedSearchStudy()` ثم رد
    /// `OnCombinedSearchStudyHistoryCountResult` عند حد
    /// الربط المتزامن.
    fn report_combined_search_study(&mut self) {
        let now = self.clock.now();
        let frame_start = self
            .local_state
            .borrow()
            .get_time(K_MISC_METRICS_COMBINED_SEARCH_STUDY_FRAME_START_TIME);
        if (now - frame_start) < K_COMBINED_SEARCH_STUDY_REPORT_INTERVAL {
            return;
        }
        let result = self.history_service.get_history_count(frame_start, now);
        self.on_combined_search_study_history_count_result(result);
    }

    /// يقابل `OnCombinedSearchStudyHistoryCountResult(result)`
    /// بترتيب الأصل.
    fn on_combined_search_study_history_count_result(&mut self, result: (bool, i32)) {
        let (success, count) = result;
        let unique_pages = if success { count } else { 0 };

        let search_made = self
            .local_state
            .borrow()
            .get_boolean(K_MISC_METRICS_COMBINED_SEARCH_STUDY_SEARCH_MADE);
        let media_time = self
            .local_state
            .borrow()
            .get_time_delta(K_MISC_METRICS_COMBINED_SEARCH_STUDY_MEDIA_TIME);
        let media_minutes = media_time.in_minutes() as i32;

        {
            let mut attributes = self.custom_attributes.borrow_mut();
            attributes.set_custom_attribute(
                K_COMBINED_SEARCH_STUDY_SEARCH_QUERY_ATTRIBUTE_NAME,
                Some(if search_made { "true" } else { "false" }),
            );
            attributes.set_custom_attribute(
                K_COMBINED_SEARCH_STUDY_MEDIA_USAGE_ATTRIBUTE_NAME,
                Some(
                    K_COMBINED_SEARCH_STUDY_MEDIA_USAGE_ATTRIBUTE_VALUES[bucket::bucket_index(
                        &K_COMBINED_SEARCH_STUDY_MEDIA_USAGE_ATTRIBUTE_THRESHOLDS,
                        media_minutes,
                    )
                        as usize],
                ),
            );
            attributes.set_custom_attribute(
                K_COMBINED_SEARCH_STUDY_UNIQUE_PAGES_ATTRIBUTE_NAME,
                Some(
                    K_COMBINED_SEARCH_STUDY_UNIQUE_PAGES_ATTRIBUTE_VALUES[bucket::bucket_index(
                        &K_COMBINED_SEARCH_STUDY_UNIQUE_PAGES_ATTRIBUTE_THRESHOLDS,
                        unique_pages,
                    )
                        as usize],
                ),
            );
        }

        self.histogram
            .borrow_mut()
            .uma_histogram_boolean(K_COMBINED_SEARCH_STUDY_HISTOGRAM_NAME, false);

        let mut local_state = self.local_state.borrow_mut();
        local_state.set_time(
            K_MISC_METRICS_COMBINED_SEARCH_STUDY_FRAME_START_TIME,
            self.clock.now(),
        );
        local_state.set_boolean(K_MISC_METRICS_COMBINED_SEARCH_STUDY_SEARCH_MADE, false);
        local_state.set_time_delta(
            K_MISC_METRICS_COMBINED_SEARCH_STUDY_MEDIA_TIME,
            TimeDelta::ZERO,
        );
    }
}

impl DefaultBrowserMonitorObserver for PageMetrics {
    /// يقابل `OnDefaultBrowserStatusChanged(is_default)`.
    fn on_default_browser_status_changed(&mut self, _is_default: bool) {
        self.report_domains_loaded_with_status();
    }
}

impl MediaSessionMetricsObserver for PageMetrics {
    /// يقابل `OnMediaPlaybackTick(tick_duration)`.
    fn on_media_playback_tick(&mut self, tick_duration: TimeDelta) {
        let current = self
            .local_state
            .borrow()
            .get_time_delta(K_MISC_METRICS_COMBINED_SEARCH_STUDY_MEDIA_TIME);
        self.local_state.borrow_mut().set_time_delta(
            K_MISC_METRICS_COMBINED_SEARCH_STUDY_MEDIA_TIME,
            current + tick_duration,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bounds::PrefService;
    use crate::bounds::{
        FakeClock, FakeWallClockTimer, FakeWeeklyStorage, HistogramTester, TestEventRelayObserver,
        TestingPrefService,
    };
    use crate::engine_ids::SearchEngineType;
    use std::cell::Cell;

    struct FakeHttpsUpgradeControl;
    impl HttpsUpgradeControlBoundary for FakeHttpsUpgradeControl {
        fn get_https_upgrade_control_type(&self) -> ControlType {
            // الإعداد الافتراضي في اختبار الأصل: ترقية
            // HTTPS مسموحة (ALLOW) فلا تقرير فشل.
            ControlType::Allow
        }
    }

    struct FakeHistoryService {
        domain_count: Rc<Cell<i32>>,
        history_count: Rc<Cell<i32>>,
    }
    impl HistoryServiceBoundary for FakeHistoryService {
        fn get_domain_diversity(&self) -> Vec<Option<i32>> {
            vec![Some(self.domain_count.get())]
        }
        fn get_history_count(&self, _frame_start: Time, _now: Time) -> (bool, i32) {
            (true, self.history_count.get())
        }
    }

    struct FakeBookmarkCounter {
        count: Rc<Cell<i64>>,
    }
    impl BookmarkCounterBoundary for FakeBookmarkCounter {
        fn restart(&mut self) -> Option<i64> {
            Some(self.count.get())
        }
    }

    struct FakeTemplateUrlService;
    impl TemplateUrlServiceBoundary for FakeTemplateUrlService {
        fn get_default_search_provider_engine_type(&self) -> Option<SearchEngineType> {
            Some(SearchEngineType::Brave)
        }
        fn get_default_search_provider_keyword(&self) -> Option<String> {
            Some(":br".to_string())
        }
    }

    // يقابل PageMetricsUnitTest: first_run_time عند
    // البدء، ثم تقدم 5 دقائق قبل إنشاء PageMetrics،
    // وحالة افتراضية false مبلغة.
    struct Fixture {
        clock: FakeClock,
        profile_prefs: Rc<RefCell<TestingPrefService>>,
        tester: Rc<RefCell<HistogramTester>>,
        relay: Rc<RefCell<TestEventRelayObserver>>,
        domain_count: Rc<Cell<i32>>,
        history_count: Rc<Cell<i32>>,
        bookmark_count: Rc<Cell<i64>>,
        cached_default_status: Rc<RefCell<Option<bool>>>,
        metrics: PageMetrics,
    }

    impl Fixture {
        fn new() -> Self {
            let start = Time::from_micros_since_unix_epoch(1_700_000_000_000_000);
            let clock = FakeClock::new(start);
            let local_state = Rc::new(RefCell::new(TestingPrefService::new()));
            let profile_prefs = Rc::new(RefCell::new(TestingPrefService::new()));
            profile_prefs
                .borrow_mut()
                .register_boolean_pref(K_REWARDS_ENABLED_PREF, false);
            profile_prefs
                .borrow_mut()
                .register_string_pref(K_REWARDS_EXTERNAL_WALLET_TYPE_PREF, "");
            PageMetrics::register_prefs(&mut *local_state.borrow_mut());

            let tester = Rc::new(RefCell::new(HistogramTester::new()));
            let relay = Rc::new(RefCell::new(TestEventRelayObserver::new()));
            let domain_count = Rc::new(Cell::new(0));
            let history_count = Rc::new(Cell::new(0));
            let bookmark_count = Rc::new(Cell::new(0));
            let cached_default_status = Rc::new(RefCell::new(Some(false)));

            // FastForwardBy(base::Minutes(5)) قبل الإنشاء.
            clock.advance(TimeDelta::minutes(5));

            let clock_handle: ClockHandle = Rc::new(clock.clone());
            let factory_clock = clock_handle.clone();
            let metrics = PageMetrics::new(
                local_state as PrefHandle,
                profile_prefs.clone() as PrefHandle,
                Box::new(FakeHttpsUpgradeControl),
                Box::new(FakeHistoryService {
                    domain_count: domain_count.clone(),
                    history_count: history_count.clone(),
                }),
                Some(Box::new(FakeBookmarkCounter {
                    count: bookmark_count.clone(),
                })),
                cached_default_status.clone(),
                Box::new(FakeTemplateUrlService),
                Box::new(move || start),
                clock_handle,
                tester.clone() as HistogramHandle,
                relay.clone() as CustomAttributesHandle,
                Rc::new(RefCell::new(FakeWallClockTimer::new())) as TimerHandle,
                Rc::new(RefCell::new(FakeWallClockTimer::new())) as TimerHandle,
                Box::new(move |pref_name: &str| {
                    Box::new(FakeWeeklyStorage::new(factory_clock.clone(), pref_name))
                        as Box<dyn WeeklyStorageBoundary>
                }),
                false,
            );
            Fixture {
                clock,
                profile_prefs,
                tester,
                relay,
                domain_count,
                history_count,
                bookmark_count,
                cached_default_status,
                metrics,
            }
        }

        /// تقدم زمني مع إطلاق ReportAllMetrics مرة كما
        /// مؤقّت الأصل (30 ثانية أولًا ثم كل 30 دقيقة؛
        /// عدّات الأصل الدقيقة في PagesLoadedCount تقابل
        /// إطلاقًا واحدًا كل تقدم كما في التعليقات).
        fn fast_forward_and_report(&mut self, delta: TimeDelta) {
            self.clock.advance(delta);
            self.metrics.report_all_metrics();
        }

        fn set_mocked_default_browser_status(&mut self, is_default: bool) {
            *self.cached_default_status.borrow_mut() = Some(is_default);
            self.metrics.on_default_browser_status_changed(is_default);
        }
    }

    // انعكاس DomainsLoadedCount. صفحات الأصل الخمس على
    // 4 نطاقات ثم صفحتان على نطاقين جديدين؛ حد السجل
    // يرجع العدد نفسه، وانتهاء 7 أيام يقابله عدد صفر.
    #[test]
    fn domains_loaded_count() {
        let mut f = Fixture::new();
        f.tester
            .borrow()
            .expect_total_count(K_DOMAINS_LOADED_NON_DEFAULT_HISTOGRAM_NAME, 0);
        f.tester
            .borrow()
            .expect_total_count(K_DOMAINS_LOADED_DEFAULT_HISTOGRAM_NAME, 0);

        f.fast_forward_and_report(TimeDelta::seconds(30));
        f.tester
            .borrow()
            .expect_unique_sample(K_DOMAINS_LOADED_NON_DEFAULT_HISTOGRAM_NAME, 0, 1);
        f.tester.borrow().expect_unique_sample(
            K_DOMAINS_LOADED_DEFAULT_HISTOGRAM_NAME,
            i32::MAX - 1,
            1,
        );

        f.domain_count.set(4);
        f.tester
            .borrow()
            .expect_bucket_count(K_DOMAINS_LOADED_NON_DEFAULT_HISTOGRAM_NAME, 1, 0);
        f.fast_forward_and_report(TimeDelta::days(1));
        assert!(
            f.tester
                .borrow()
                .get_bucket_count(K_DOMAINS_LOADED_NON_DEFAULT_HISTOGRAM_NAME, 1)
                >= 1
        );
        assert!(
            f.tester
                .borrow()
                .get_bucket_count(K_DOMAINS_LOADED_DEFAULT_HISTOGRAM_NAME, i32::MAX - 1)
                >= 2
        );

        f.set_mocked_default_browser_status(true);
        f.domain_count.set(6);
        f.tester
            .borrow()
            .expect_bucket_count(K_DOMAINS_LOADED_DEFAULT_HISTOGRAM_NAME, 2, 0);
        f.fast_forward_and_report(TimeDelta::days(1));
        assert!(
            f.tester
                .borrow()
                .get_bucket_count(K_DOMAINS_LOADED_DEFAULT_HISTOGRAM_NAME, 2)
                >= 1
        );
        assert!(
            f.tester
                .borrow()
                .get_bucket_count(K_DOMAINS_LOADED_NON_DEFAULT_HISTOGRAM_NAME, i32::MAX - 1)
                >= 1
        );

        let init_zero_count = f
            .tester
            .borrow()
            .get_bucket_count(K_DOMAINS_LOADED_DEFAULT_HISTOGRAM_NAME, 0);
        f.domain_count.set(0);
        f.fast_forward_and_report(TimeDelta::days(7));
        assert!(
            f.tester
                .borrow()
                .get_bucket_count(K_DOMAINS_LOADED_DEFAULT_HISTOGRAM_NAME, 0)
                > init_zero_count
        );
    }

    // انعكاس PagesLoadedCount. تغير prefَي Rewards يطلق
    // ReportPagesLoaded عبر PrefChangeRegistrar في
    // الأصل؛ هنا نستدعيها بعد التعيين بنفس الترتيب.
    #[test]
    fn pages_loaded_count() {
        let mut f = Fixture::new();
        f.profile_prefs
            .borrow_mut()
            .set_boolean(K_REWARDS_ENABLED_PREF, false);

        f.fast_forward_and_report(TimeDelta::seconds(30));
        f.tester
            .borrow()
            .expect_unique_sample(K_PAGES_LOADED_NON_REWARDS_HISTOGRAM_NAME, 0, 1);
        f.tester
            .borrow()
            .expect_unique_sample(K_PAGES_RELOADED_HISTOGRAM_NAME, 0, 1);

        for _ in 0..6 {
            f.metrics.increment_pages_loaded_count(false, false);
        }
        f.fast_forward_and_report(TimeDelta::minutes(30));
        f.tester
            .borrow()
            .expect_bucket_count(K_PAGES_LOADED_NON_REWARDS_HISTOGRAM_NAME, 1, 1);
        f.tester
            .borrow()
            .expect_unique_sample(K_PAGES_RELOADED_HISTOGRAM_NAME, 0, 2);

        for _ in 0..30 {
            f.metrics.increment_pages_loaded_count(false, false);
        }
        for _ in 0..9 {
            f.metrics.increment_pages_loaded_count(true, false);
        }
        f.fast_forward_and_report(TimeDelta::minutes(30));
        f.tester
            .borrow()
            .expect_bucket_count(K_PAGES_LOADED_NON_REWARDS_HISTOGRAM_NAME, 2, 1);
        f.tester
            .borrow()
            .expect_bucket_count(K_PAGES_RELOADED_HISTOGRAM_NAME, 1, 1);

        f.profile_prefs
            .borrow_mut()
            .set_boolean(K_REWARDS_ENABLED_PREF, true);
        f.metrics.report_pages_loaded();
        f.tester.borrow().expect_bucket_count(
            K_PAGES_LOADED_NON_REWARDS_HISTOGRAM_NAME,
            i32::MAX - 1,
            1,
        );
        f.tester
            .borrow()
            .expect_bucket_count(K_PAGES_LOADED_REWARDS_HISTOGRAM_NAME, 2, 1);

        f.fast_forward_and_report(TimeDelta::minutes(30));
        f.tester
            .borrow()
            .expect_bucket_count(K_PAGES_LOADED_REWARDS_HISTOGRAM_NAME, 2, 2);
        f.tester
            .borrow()
            .expect_bucket_count(K_PAGES_RELOADED_HISTOGRAM_NAME, 1, 3);

        f.profile_prefs
            .borrow_mut()
            .set_string(K_REWARDS_EXTERNAL_WALLET_TYPE_PREF, "uphold");
        f.metrics.report_pages_loaded();

        for _ in 0..30 {
            f.metrics.increment_pages_loaded_count(false, false);
        }
        f.fast_forward_and_report(TimeDelta::minutes(30));
        f.tester
            .borrow()
            .expect_bucket_count(K_PAGES_LOADED_REWARDS_WALLET_HISTOGRAM_NAME, 3, 1);
        f.tester
            .borrow()
            .expect_bucket_count(K_PAGES_RELOADED_HISTOGRAM_NAME, 1, 5);

        f.tester
            .borrow()
            .expect_total_count(K_PAGES_LOADED_NON_REWARDS_HISTOGRAM_NAME, 7);
        f.tester
            .borrow()
            .expect_total_count(K_PAGES_LOADED_REWARDS_HISTOGRAM_NAME, 7);
        f.tester
            .borrow()
            .expect_total_count(K_PAGES_LOADED_REWARDS_WALLET_HISTOGRAM_NAME, 7);
        f.tester
            .borrow()
            .expect_total_count(K_PAGES_RELOADED_HISTOGRAM_NAME, 7);

        // مؤقّت الأصل يطلق كل 30 دقيقة طوال 7 أيام؛
        // إطلاق يومي هنا يكفي لتجاوز عدّات الأصل الدنيا.
        for _ in 0..7 {
            f.fast_forward_and_report(TimeDelta::days(1));
        }
        assert!(
            f.tester
                .borrow()
                .get_bucket_count(K_PAGES_LOADED_REWARDS_WALLET_HISTOGRAM_NAME, 0)
                > 1
        );
        assert!(
            f.tester
                .borrow()
                .get_bucket_count(K_PAGES_RELOADED_HISTOGRAM_NAME, 0)
                > 1
        );
    }

    // انعكاس BookmarkCount.
    #[test]
    fn bookmark_count() {
        let mut f = Fixture::new();
        f.fast_forward_and_report(TimeDelta::seconds(30));
        f.tester
            .borrow()
            .expect_unique_sample(K_BOOKMARK_COUNT_HISTOGRAM_NAME, 0, 1);

        f.bookmark_count.set(1);
        f.fast_forward_and_report(TimeDelta::minutes(30));
        f.tester
            .borrow()
            .expect_bucket_count(K_BOOKMARK_COUNT_HISTOGRAM_NAME, 1, 1);

        f.bookmark_count.set(6);
        f.fast_forward_and_report(TimeDelta::minutes(30));
        f.tester
            .borrow()
            .expect_bucket_count(K_BOOKMARK_COUNT_HISTOGRAM_NAME, 2, 1);
        f.tester
            .borrow()
            .expect_total_count(K_BOOKMARK_COUNT_HISTOGRAM_NAME, 3);
    }

    // انعكاس FirstPageLoadTimeImmediate.
    #[test]
    fn first_page_load_time_immediate() {
        let mut f = Fixture::new();
        f.clock.advance(TimeDelta::minutes(1));
        f.tester
            .borrow()
            .expect_total_count(K_FIRST_PAGE_LOAD_TIME_HISTOGRAM_NAME, 0);

        f.metrics.increment_pages_loaded_count(false, false);
        f.tester
            .borrow()
            .expect_unique_sample(K_FIRST_PAGE_LOAD_TIME_HISTOGRAM_NAME, 1, 1);

        f.clock.advance(TimeDelta::hours(2));
        f.metrics.increment_pages_loaded_count(false, false);
        f.tester
            .borrow()
            .expect_unique_sample(K_FIRST_PAGE_LOAD_TIME_HISTOGRAM_NAME, 1, 1);
    }

    // انعكاس FirstPageLoadTimeLater.
    #[test]
    fn first_page_load_time_later() {
        let mut f = Fixture::new();
        f.clock.advance(TimeDelta::minutes(30));
        f.tester
            .borrow()
            .expect_total_count(K_FIRST_PAGE_LOAD_TIME_HISTOGRAM_NAME, 0);

        f.metrics.increment_pages_loaded_count(false, false);
        f.tester
            .borrow()
            .expect_unique_sample(K_FIRST_PAGE_LOAD_TIME_HISTOGRAM_NAME, 2, 1);

        f.clock.advance(TimeDelta::days(2));
        f.metrics.increment_pages_loaded_count(false, false);
        f.tester
            .borrow()
            .expect_unique_sample(K_FIRST_PAGE_LOAD_TIME_HISTOGRAM_NAME, 2, 1);

        f.clock.advance(TimeDelta::days(8));
        f.metrics.increment_pages_loaded_count(false, false);
        f.tester
            .borrow()
            .expect_unique_sample(K_FIRST_PAGE_LOAD_TIME_HISTOGRAM_NAME, 2, 1);
    }

    // انعكاس FirstPageLoadTimeTooLate.
    #[test]
    fn first_page_load_time_too_late() {
        let mut f = Fixture::new();
        f.clock.advance(TimeDelta::days(7));
        f.tester
            .borrow()
            .expect_total_count(K_FIRST_PAGE_LOAD_TIME_HISTOGRAM_NAME, 0);

        f.metrics.increment_pages_loaded_count(false, false);
        f.tester
            .borrow()
            .expect_total_count(K_FIRST_PAGE_LOAD_TIME_HISTOGRAM_NAME, 0);
    }

    // انعكاس CombinedSearchStudyNotReportedTooEarly.
    #[test]
    fn combined_search_study_not_reported_too_early() {
        let mut f = Fixture::new();
        f.metrics.record_omnibox_query();

        f.fast_forward_and_report(TimeDelta::hours(23));
        f.tester
            .borrow()
            .expect_total_count(K_COMBINED_SEARCH_STUDY_HISTOGRAM_NAME, 0);
        assert_eq!(
            f.relay
                .borrow()
                .get_custom_attribute(K_COMBINED_SEARCH_STUDY_SEARCH_QUERY_ATTRIBUTE_NAME),
            None
        );
        assert_eq!(
            f.relay
                .borrow()
                .get_custom_attribute(K_COMBINED_SEARCH_STUDY_MEDIA_USAGE_ATTRIBUTE_NAME),
            None
        );
        assert_eq!(
            f.relay
                .borrow()
                .get_custom_attribute(K_COMBINED_SEARCH_STUDY_UNIQUE_PAGES_ATTRIBUTE_NAME),
            None
        );

        f.fast_forward_and_report(TimeDelta::hours(2));
        f.tester
            .borrow()
            .expect_unique_sample(K_COMBINED_SEARCH_STUDY_HISTOGRAM_NAME, 0, 1);
        assert_eq!(
            f.relay
                .borrow()
                .get_custom_attribute(K_COMBINED_SEARCH_STUDY_SEARCH_QUERY_ATTRIBUTE_NAME),
            Some("true")
        );
        assert_eq!(
            f.relay
                .borrow()
                .get_custom_attribute(K_COMBINED_SEARCH_STUDY_MEDIA_USAGE_ATTRIBUTE_NAME),
            Some("0")
        );
        assert_eq!(
            f.relay
                .borrow()
                .get_custom_attribute(K_COMBINED_SEARCH_STUDY_UNIQUE_PAGES_ATTRIBUTE_NAME),
            Some("0")
        );
    }

    // انعكاس CombinedSearchStudyAttributes.
    #[test]
    fn combined_search_study_attributes() {
        let mut f = Fixture::new();
        f.history_count.set(1);
        f.metrics.on_media_playback_tick(TimeDelta::minutes(10));
        f.metrics.record_omnibox_query();

        f.fast_forward_and_report(TimeDelta::days(1) + TimeDelta::minutes(1));
        f.tester
            .borrow()
            .expect_unique_sample(K_COMBINED_SEARCH_STUDY_HISTOGRAM_NAME, 0, 1);
        assert_eq!(
            f.relay
                .borrow()
                .get_custom_attribute(K_COMBINED_SEARCH_STUDY_SEARCH_QUERY_ATTRIBUTE_NAME),
            Some("true")
        );
        assert_eq!(
            f.relay
                .borrow()
                .get_custom_attribute(K_COMBINED_SEARCH_STUDY_MEDIA_USAGE_ATTRIBUTE_NAME),
            Some("6-30")
        );
        assert_eq!(
            f.relay
                .borrow()
                .get_custom_attribute(K_COMBINED_SEARCH_STUDY_UNIQUE_PAGES_ATTRIBUTE_NAME),
            Some("1-4")
        );

        f.history_count.set(0);
        f.fast_forward_and_report(TimeDelta::days(1) + TimeDelta::minutes(1));
        f.tester
            .borrow()
            .expect_unique_sample(K_COMBINED_SEARCH_STUDY_HISTOGRAM_NAME, 0, 2);
        assert_eq!(
            f.relay
                .borrow()
                .get_custom_attribute(K_COMBINED_SEARCH_STUDY_SEARCH_QUERY_ATTRIBUTE_NAME),
            Some("false")
        );
        assert_eq!(
            f.relay
                .borrow()
                .get_custom_attribute(K_COMBINED_SEARCH_STUDY_MEDIA_USAGE_ATTRIBUTE_NAME),
            Some("0")
        );
        assert_eq!(
            f.relay
                .borrow()
                .get_custom_attribute(K_COMBINED_SEARCH_STUDY_UNIQUE_PAGES_ATTRIBUTE_NAME),
            Some("0")
        );
    }
}
