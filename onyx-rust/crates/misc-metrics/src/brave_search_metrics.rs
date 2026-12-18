// Copyright (c) 2026 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! مقاييس بحث Brave — ترجمة حرفية إلى Rust من brave-core
//! (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1):
//! `components/misc_metrics/brave_search_metrics.{h,cc}`
//! بترتيب الأصل وفروعه، وانعكاس
//! `brave_search_metrics_unittest.cc` بحالاته الاثنتي
//! عشرة بنفس البيانات والتوقعات والترتيب (حالتا
//! Android بـ`is_android = true` كما شرط
//! `BUILDFLAG(IS_ANDROID)` في الأصل). `TemplateURLService`
//! حدّ Chromium بأسماء الأصل. وفق SPEC-AR.md بنود
//! 13–20.
//!
//! ## بنود 19/20 — الإيقاف
//! `CHECK(registry)` في `RegisterPrefs`: غياب السجل
//! مستحيل بعقد التسجيل في الأصل؛ هنا `None` إيقاف فوري
//! كامل `panic!` كما الأصل، مختبر `should_panic` أسفل
//! الملف. غياب مزود افتراضي أو رابط غير بحثي أخطاء
//! عادية تعود بصمت كما الأصل بلا إيقاف.

use crate::bounds::{
    ClockHandle, Gurl, HistogramHandle, PrefHandle, PrefRegistrySimple, TimeDelta, Value,
};
use crate::bucket;
use crate::engine_ids::{prepopulated_engine_id_brave, SearchEngineType};
use crate::page_percentage_metrics::PagePercentageMetrics;
use crate::pref_names::{
    K_MISC_METRICS_BRAVE_SEARCH_QUERY_COUNTS, K_MISC_METRICS_BRAVE_SEARCH_REPORT_FRAME_START_TIME,
};

/// `kSearchDailyQueriesBraveDefaultHistogramName`.
pub const K_SEARCH_DAILY_QUERIES_BRAVE_DEFAULT_HISTOGRAM_NAME: &str =
    "Brave.Search.DailyQueries.BraveDefault.2";
/// `kSearchDailyQueriesGoogleDefaultHistogramName`.
pub const K_SEARCH_DAILY_QUERIES_GOOGLE_DEFAULT_HISTOGRAM_NAME: &str =
    "Brave.Search.DailyQueries.GoogleDefault.2";
/// `kSearchDailyQueriesDDGDefaultHistogramName`.
pub const K_SEARCH_DAILY_QUERIES_DDG_DEFAULT_HISTOGRAM_NAME: &str =
    "Brave.Search.DailyQueries.DDGDefault.2";
/// `kSearchDailyQueriesYahooDefaultHistogramName`.
pub const K_SEARCH_DAILY_QUERIES_YAHOO_DEFAULT_HISTOGRAM_NAME: &str =
    "Brave.Search.DailyQueries.YahooDefault.2";
/// `kSearchDailyQueriesOtherDefaultHistogramName`.
pub const K_SEARCH_DAILY_QUERIES_OTHER_DEFAULT_HISTOGRAM_NAME: &str =
    "Brave.Search.DailyQueries.OtherDefault.2";
/// `kSearchOmniboxTypedPercentHistogramName`.
pub const K_SEARCH_OMNIBOX_TYPED_PERCENT_HISTOGRAM_NAME: &str = "Brave.Search.OmniboxTypedPercent";
/// `kSearchOmniboxSuggestionPercentHistogramName`.
pub const K_SEARCH_OMNIBOX_SUGGESTION_PERCENT_HISTOGRAM_NAME: &str =
    "Brave.Search.OmniboxSuggestionPercent";
/// `kSearchNTPSearchPercentHistogramName`.
pub const K_SEARCH_NTP_SEARCH_PERCENT_HISTOGRAM_NAME: &str = "Brave.Search.NTPSearchPercent";
/// `kSearchQuickSearchPercentHistogramName` (Android فقط
/// في الأصل).
pub const K_SEARCH_QUICK_SEARCH_PERCENT_HISTOGRAM_NAME: &str = "Brave.Search.QuickSearchPercent";
/// `kSearchWidgetSearchPercentHistogramName` (Android فقط
/// في الأصل).
pub const K_SEARCH_WIDGET_SEARCH_PERCENT_HISTOGRAM_NAME: &str = "Brave.Search.WidgetSearchPercent";

// Buckets for DailyQueries. Answers 0 and 1 are reserved
// for the zero-query cases (no navigation and had
// navigation respectively), so two dummy leading values
// push real query counts to indices 2 and above.
/// `kDailyQueriesBuckets`.
const K_DAILY_QUERIES_BUCKETS: [i32; 4] = [0, 0, 3, 7];
const K_QUERIES_COUNT_KEY: &str = "queries";
const K_ANY_NAVIGATION_KEY: &str = "any_navigation";
const K_PRIMARY_QUERIES_COUNT_KEY: &str = "primary";
const K_OMNIBOX_TYPED_COUNT_KEY: &str = "omnibox_typed";
const K_OMNIBOX_SUGGESTION_COUNT_KEY: &str = "omnibox_suggestion";
const K_NTP_SEARCH_COUNT_KEY: &str = "ntp_search";
// Android فقط في الأصل:
const K_QUICK_SEARCH_COUNT_KEY: &str = "quick_search";
const K_QUICK_SEARCH_KEYWORD: &str = ":br";
const K_WIDGET_SEARCH_COUNT_KEY: &str = "widget_search";

/// يقابل `IsBraveSearchURL(url)`: مضيف ومسار رابط بحث
/// Brave المسبق (`TemplateURLPrepopulateData::brave_search.
/// search_url` = `https://search.brave.com/search?q=…`)
/// مع وجود query.
fn is_brave_search_url(url: &Gurl) -> bool {
    url.host() == "search.brave.com" && url.path() == "/search" && url.has_query()
}

/// يقابل `kDailyQueriesHistogramMap` وفرع الاحتياطي
/// `OtherDefault` عند غياب المفتاح.
fn daily_queries_histogram_name(engine_type: SearchEngineType) -> &'static str {
    match engine_type {
        SearchEngineType::Brave => K_SEARCH_DAILY_QUERIES_BRAVE_DEFAULT_HISTOGRAM_NAME,
        SearchEngineType::Google => K_SEARCH_DAILY_QUERIES_GOOGLE_DEFAULT_HISTOGRAM_NAME,
        SearchEngineType::Duckduckgo => K_SEARCH_DAILY_QUERIES_DDG_DEFAULT_HISTOGRAM_NAME,
        SearchEngineType::Yahoo => K_SEARCH_DAILY_QUERIES_YAHOO_DEFAULT_HISTOGRAM_NAME,
        SearchEngineType::Other => K_SEARCH_DAILY_QUERIES_OTHER_DEFAULT_HISTOGRAM_NAME,
    }
}

/// حد `TemplateURLService` بقدر ما يستعمله هذا المكوّن:
/// `GetDefaultSearchProvider()` ثم
/// `provider->GetEngineType(search_terms_data())` و
/// `provider->keyword()`. `None` يقابل `nullptr`.
pub trait TemplateUrlServiceBoundary {
    fn get_default_search_provider_engine_type(&self) -> Option<SearchEngineType>;
    fn get_default_search_provider_keyword(&self) -> Option<String>;
}

/// يقابل `BraveSearchMetrics` (يرث `PagePercentageMetrics`
/// في الأصل؛ هنا تركيبة بنفس الحدود).
pub struct BraveSearchMetrics {
    base: PagePercentageMetrics,
    histogram: HistogramHandle,
    template_url_service: Box<dyn TemplateUrlServiceBoundary>,
    is_android: bool,
    /// `last_intent_url_` (Android فقط في الأصل).
    last_intent_url: Option<String>,
}

impl BraveSearchMetrics {
    /// يقابل المنشئ: قاعدة بفاصل 24 ساعة الافتراضي ثم
    /// `ReportAllMetrics()`.
    pub fn new(
        local_state: PrefHandle,
        clock: ClockHandle,
        histogram: HistogramHandle,
        template_url_service: Box<dyn TemplateUrlServiceBoundary>,
        is_android: bool,
    ) -> Self {
        let base = PagePercentageMetrics::new(
            local_state,
            clock,
            histogram.clone(),
            K_MISC_METRICS_BRAVE_SEARCH_QUERY_COUNTS,
            K_MISC_METRICS_BRAVE_SEARCH_REPORT_FRAME_START_TIME,
            TimeDelta::hours(24),
        );
        let mut metrics = BraveSearchMetrics {
            base,
            histogram,
            template_url_service,
            is_android,
            last_intent_url: None,
        };
        metrics.report_all_metrics();
        metrics
    }

    /// يقابل `RegisterPrefs(registry)` بترتيب الأصل.
    pub fn register_prefs(registry: Option<&mut dyn PrefRegistrySimple>) {
        let registry = match registry {
            Some(registry) => registry,
            // CHECK(registry) — بندا 19/20.
            None => panic!("CHECK failed: registry"),
        };
        registry.register_time_pref(
            K_MISC_METRICS_BRAVE_SEARCH_REPORT_FRAME_START_TIME,
            crate::bounds::Time::NULL,
        );
        registry.register_dictionary_pref(K_MISC_METRICS_BRAVE_SEARCH_QUERY_COUNTS);
    }

    /// يقابل `MaybeRecordBraveQuery(previous_url, current_url)`.
    pub fn maybe_record_brave_query(&self, previous_url: &Gurl, current_url: &Gurl) {
        {
            let mut local_state = self.base.local_state.borrow_mut();
            let mut update = local_state.get_dict(K_MISC_METRICS_BRAVE_SEARCH_QUERY_COUNTS);
            update.set(K_ANY_NAVIGATION_KEY, Value::Bool(true));
            local_state.set_dict(K_MISC_METRICS_BRAVE_SEARCH_QUERY_COUNTS, update);
        }

        if !is_brave_search_url(current_url) {
            return;
        }

        self.base.increment_dict_count(K_QUERIES_COUNT_KEY);

        // Determine if this is a primary query (previous page
        // was NOT a Brave Search results page)
        let is_primary = !is_brave_search_url(previous_url);
        if is_primary {
            self.base.increment_dict_count(K_PRIMARY_QUERIES_COUNT_KEY);
        }
    }

    /// يقابل `MaybeRecordOmniboxQuery(destination_url,
    /// is_suggestion)`.
    pub fn maybe_record_omnibox_query(&self, destination_url: &Gurl, is_suggestion: bool) {
        if !is_brave_search_url(destination_url) {
            return;
        }

        let key = if is_suggestion {
            K_OMNIBOX_SUGGESTION_COUNT_KEY
        } else {
            K_OMNIBOX_TYPED_COUNT_KEY
        };
        self.base.increment_dict_count(key);
    }

    /// يقابل `ClearQueryCounts()`.
    pub fn clear_query_counts(&self) {
        self.base
            .local_state
            .borrow_mut()
            .set_dict(K_MISC_METRICS_BRAVE_SEARCH_QUERY_COUNTS, Default::default());
    }

    /// يقابل `MaybeRecordNTPSearch(engine_prepopulate_id)`.
    pub fn maybe_record_ntp_search(&self, engine_prepopulate_id: i64) {
        if engine_prepopulate_id != prepopulated_engine_id_brave(self.is_android) {
            return;
        }
        self.base.increment_dict_count(K_NTP_SEARCH_COUNT_KEY);
    }

    /// يقابل `MaybeRecordQuickSearch(is_leo, keyword)`
    /// (Android فقط في الأصل؛ خارجها لا وجود للدالة
    /// فتعود بصمت عند `is_android = false`).
    pub fn maybe_record_quick_search(&self, is_leo: bool, keyword: &str) {
        if !self.is_android {
            return;
        }
        if is_leo || keyword != K_QUICK_SEARCH_KEYWORD {
            return;
        }
        self.base.increment_dict_count(K_QUICK_SEARCH_COUNT_KEY);
    }

    /// يقابل `MaybeRecordWidgetSearch(url)` (Android فقط
    /// في الأصل).
    pub fn maybe_record_widget_search(&mut self, url: &Gurl) {
        if !self.is_android {
            return;
        }
        if !is_brave_search_url(url) {
            return;
        }
        if self.last_intent_url.as_deref() == Some(url.spec()) {
            return;
        }
        self.last_intent_url = Some(url.spec().to_string());
        self.base.increment_dict_count(K_WIDGET_SEARCH_COUNT_KEY);
    }

    /// يقابل `ReportAllMetrics()` بفروعه وترتيبه كما
    /// الأصل.
    pub fn report_all_metrics(&mut self) {
        if !self.base.has_report_interval_elapsed() {
            return;
        }

        let Some(engine_type) = self
            .template_url_service
            .get_default_search_provider_engine_type()
        else {
            return;
        };

        let counts = self
            .base
            .local_state
            .borrow()
            .get_dict(K_MISC_METRICS_BRAVE_SEARCH_QUERY_COUNTS);
        let sum = counts.find_int(K_QUERIES_COUNT_KEY).unwrap_or(0);
        let any_navigation = counts.find_bool(K_ANY_NAVIGATION_KEY).unwrap_or(false);

        let histogram_name = daily_queries_histogram_name(engine_type);

        if sum == 0 {
            self.histogram.borrow_mut().uma_histogram_exact_linear(
                histogram_name,
                i32::from(any_navigation),
                K_DAILY_QUERIES_BUCKETS.len() as i32 + 1,
            );
        } else {
            bucket::record_to_histogram_bucket(
                &mut *self.histogram.borrow_mut(),
                histogram_name,
                &K_DAILY_QUERIES_BUCKETS,
                sum,
            );
        }

        let primary_queries = counts.find_int(K_PRIMARY_QUERIES_COUNT_KEY).unwrap_or(0);
        if primary_queries > 0 {
            self.base.record_percentage_histogram(
                &counts,
                primary_queries,
                K_OMNIBOX_TYPED_COUNT_KEY,
                K_SEARCH_OMNIBOX_TYPED_PERCENT_HISTOGRAM_NAME,
                false,
            );
            self.base.record_percentage_histogram(
                &counts,
                primary_queries,
                K_OMNIBOX_SUGGESTION_COUNT_KEY,
                K_SEARCH_OMNIBOX_SUGGESTION_PERCENT_HISTOGRAM_NAME,
                false,
            );
            self.base.record_percentage_histogram(
                &counts,
                primary_queries,
                K_NTP_SEARCH_COUNT_KEY,
                K_SEARCH_NTP_SEARCH_PERCENT_HISTOGRAM_NAME,
                false,
            );
            if self.is_android {
                self.base.record_percentage_histogram(
                    &counts,
                    primary_queries,
                    K_QUICK_SEARCH_COUNT_KEY,
                    K_SEARCH_QUICK_SEARCH_PERCENT_HISTOGRAM_NAME,
                    false,
                );
                self.base.record_percentage_histogram(
                    &counts,
                    primary_queries,
                    K_WIDGET_SEARCH_COUNT_KEY,
                    K_SEARCH_WIDGET_SEARCH_PERCENT_HISTOGRAM_NAME,
                    false,
                );
            }
        }

        self.base.reset_counts();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bounds::{FakeClock, HistogramTester, TestingPrefService, Time};
    use crate::engine_ids::PREPOPULATED_ENGINE_ID_GOOGLE;
    use std::cell::RefCell;
    use std::rc::Rc;

    struct FakeTemplateUrlService {
        engine_type: Rc<RefCell<Option<SearchEngineType>>>,
    }

    impl TemplateUrlServiceBoundary for FakeTemplateUrlService {
        fn get_default_search_provider_engine_type(&self) -> Option<SearchEngineType> {
            *self.engine_type.borrow()
        }
        fn get_default_search_provider_keyword(&self) -> Option<String> {
            None
        }
    }

    // يقابل BraveSearchMetricsUnitTest: ساعة وهمية
    // (MOCK_TIME)، تسجيل prefs، منشئ، وBrave افتراضي.
    struct Fixture {
        clock: FakeClock,
        tester: Rc<RefCell<HistogramTester>>,
        engine_type: Rc<RefCell<Option<SearchEngineType>>>,
        metrics: BraveSearchMetrics,
        brave_search_url: Gurl,
        empty_url: Gurl,
    }

    impl Fixture {
        fn new(is_android: bool) -> Self {
            let clock = FakeClock::new(Time::from_micros_since_unix_epoch(1_700_000_000_000_000));
            let tester = Rc::new(RefCell::new(HistogramTester::new()));
            let engine_type = Rc::new(RefCell::new(Some(SearchEngineType::Brave)));
            let local_state = Rc::new(RefCell::new(TestingPrefService::new()));
            BraveSearchMetrics::register_prefs(Some(&mut *local_state.borrow_mut()));
            let local_state: PrefHandle = local_state;
            let metrics = BraveSearchMetrics::new(
                local_state,
                Rc::new(clock.clone()) as ClockHandle,
                tester.clone() as HistogramHandle,
                Box::new(FakeTemplateUrlService {
                    engine_type: engine_type.clone(),
                }),
                is_android,
            );
            Fixture {
                clock,
                tester,
                engine_type,
                metrics,
                brave_search_url: Gurl::new("https://search.brave.com/search?q=test"),
                empty_url: Gurl::default(),
            }
        }

        fn fast_forward_and_report(&mut self, delta: TimeDelta) {
            self.clock.advance(delta);
            self.metrics.report_all_metrics();
        }
    }

    // انعكاس TEST_F(BraveSearchMetricsUnitTest, DailyQueriesBuckets).
    #[test]
    fn daily_queries_buckets() {
        let mut f = Fixture::new(false);
        for _ in 0..3 {
            f.metrics
                .maybe_record_brave_query(&f.empty_url, &f.brave_search_url);
        }
        f.tester
            .borrow()
            .expect_total_count(K_SEARCH_DAILY_QUERIES_BRAVE_DEFAULT_HISTOGRAM_NAME, 0);
        f.fast_forward_and_report(TimeDelta::days(1));
        f.tester.borrow().expect_unique_sample(
            K_SEARCH_DAILY_QUERIES_BRAVE_DEFAULT_HISTOGRAM_NAME,
            2,
            1,
        );
        f.tester
            .borrow()
            .expect_total_count(K_SEARCH_DAILY_QUERIES_GOOGLE_DEFAULT_HISTOGRAM_NAME, 0);
        f.tester
            .borrow()
            .expect_total_count(K_SEARCH_DAILY_QUERIES_OTHER_DEFAULT_HISTOGRAM_NAME, 0);

        for _ in 0..7 {
            f.metrics
                .maybe_record_brave_query(&f.empty_url, &f.brave_search_url);
        }
        f.fast_forward_and_report(TimeDelta::days(1));
        f.tester.borrow().expect_bucket_count(
            K_SEARCH_DAILY_QUERIES_BRAVE_DEFAULT_HISTOGRAM_NAME,
            3,
            1,
        );

        for _ in 0..8 {
            f.metrics
                .maybe_record_brave_query(&f.empty_url, &f.brave_search_url);
        }
        f.fast_forward_and_report(TimeDelta::days(1));
        f.tester.borrow().expect_bucket_count(
            K_SEARCH_DAILY_QUERIES_BRAVE_DEFAULT_HISTOGRAM_NAME,
            4,
            1,
        );
        f.tester
            .borrow()
            .expect_total_count(K_SEARCH_DAILY_QUERIES_BRAVE_DEFAULT_HISTOGRAM_NAME, 3);
        f.tester
            .borrow()
            .expect_total_count(K_SEARCH_DAILY_QUERIES_GOOGLE_DEFAULT_HISTOGRAM_NAME, 0);
        f.tester
            .borrow()
            .expect_total_count(K_SEARCH_DAILY_QUERIES_OTHER_DEFAULT_HISTOGRAM_NAME, 0);
    }

    // انعكاس DailyQueriesEngineSwitch (Bing يقابل Other).
    #[test]
    fn daily_queries_engine_switch() {
        let mut f = Fixture::new(false);
        *f.engine_type.borrow_mut() = Some(SearchEngineType::Google);
        for _ in 0..3 {
            f.metrics
                .maybe_record_brave_query(&f.empty_url, &f.brave_search_url);
        }
        f.fast_forward_and_report(TimeDelta::days(1));
        f.tester.borrow().expect_unique_sample(
            K_SEARCH_DAILY_QUERIES_GOOGLE_DEFAULT_HISTOGRAM_NAME,
            2,
            1,
        );
        f.tester
            .borrow()
            .expect_total_count(K_SEARCH_DAILY_QUERIES_BRAVE_DEFAULT_HISTOGRAM_NAME, 0);
        f.tester
            .borrow()
            .expect_total_count(K_SEARCH_DAILY_QUERIES_DDG_DEFAULT_HISTOGRAM_NAME, 0);
        f.tester
            .borrow()
            .expect_total_count(K_SEARCH_DAILY_QUERIES_YAHOO_DEFAULT_HISTOGRAM_NAME, 0);
        f.tester
            .borrow()
            .expect_total_count(K_SEARCH_DAILY_QUERIES_OTHER_DEFAULT_HISTOGRAM_NAME, 0);

        *f.engine_type.borrow_mut() = Some(SearchEngineType::Other);
        for _ in 0..5 {
            f.metrics
                .maybe_record_brave_query(&f.empty_url, &f.brave_search_url);
        }
        f.fast_forward_and_report(TimeDelta::days(1));
        f.tester.borrow().expect_unique_sample(
            K_SEARCH_DAILY_QUERIES_OTHER_DEFAULT_HISTOGRAM_NAME,
            3,
            1,
        );
        f.tester
            .borrow()
            .expect_total_count(K_SEARCH_DAILY_QUERIES_BRAVE_DEFAULT_HISTOGRAM_NAME, 0);
        f.tester.borrow().expect_unique_sample(
            K_SEARCH_DAILY_QUERIES_GOOGLE_DEFAULT_HISTOGRAM_NAME,
            2,
            1,
        );
        f.tester
            .borrow()
            .expect_total_count(K_SEARCH_DAILY_QUERIES_DDG_DEFAULT_HISTOGRAM_NAME, 0);
        f.tester
            .borrow()
            .expect_total_count(K_SEARCH_DAILY_QUERIES_YAHOO_DEFAULT_HISTOGRAM_NAME, 0);

        *f.engine_type.borrow_mut() = Some(SearchEngineType::Brave);
        for _ in 0..8 {
            f.metrics
                .maybe_record_brave_query(&f.empty_url, &f.brave_search_url);
        }
        f.fast_forward_and_report(TimeDelta::days(1));
        f.tester.borrow().expect_unique_sample(
            K_SEARCH_DAILY_QUERIES_BRAVE_DEFAULT_HISTOGRAM_NAME,
            4,
            1,
        );
        f.tester.borrow().expect_unique_sample(
            K_SEARCH_DAILY_QUERIES_OTHER_DEFAULT_HISTOGRAM_NAME,
            3,
            1,
        );
        f.tester.borrow().expect_unique_sample(
            K_SEARCH_DAILY_QUERIES_GOOGLE_DEFAULT_HISTOGRAM_NAME,
            2,
            1,
        );
        f.tester
            .borrow()
            .expect_total_count(K_SEARCH_DAILY_QUERIES_DDG_DEFAULT_HISTOGRAM_NAME, 0);
        f.tester
            .borrow()
            .expect_total_count(K_SEARCH_DAILY_QUERIES_YAHOO_DEFAULT_HISTOGRAM_NAME, 0);
    }

    // انعكاس CountsClearedAfterReport.
    #[test]
    fn counts_cleared_after_report() {
        let mut f = Fixture::new(false);
        f.metrics
            .maybe_record_brave_query(&f.empty_url, &f.brave_search_url);
        f.fast_forward_and_report(TimeDelta::days(1));
        f.tester.borrow().expect_bucket_count(
            K_SEARCH_DAILY_QUERIES_BRAVE_DEFAULT_HISTOGRAM_NAME,
            2,
            1,
        );
        f.metrics
            .maybe_record_brave_query(&f.empty_url, &f.brave_search_url);
        f.fast_forward_and_report(TimeDelta::days(1));
        f.tester.borrow().expect_bucket_count(
            K_SEARCH_DAILY_QUERIES_BRAVE_DEFAULT_HISTOGRAM_NAME,
            2,
            2,
        );
    }

    // انعكاس ClearQueryCounts.
    #[test]
    fn clear_query_counts() {
        let mut f = Fixture::new(false);
        for _ in 0..5 {
            f.metrics
                .maybe_record_brave_query(&f.empty_url, &f.brave_search_url);
        }
        f.metrics.clear_query_counts();
        f.tester
            .borrow()
            .expect_total_count(K_SEARCH_DAILY_QUERIES_BRAVE_DEFAULT_HISTOGRAM_NAME, 0);
        f.fast_forward_and_report(TimeDelta::days(1));
        f.tester.borrow().expect_unique_sample(
            K_SEARCH_DAILY_QUERIES_BRAVE_DEFAULT_HISTOGRAM_NAME,
            0,
            1,
        );
    }

    // انعكاس DailyQueriesNoNavigationReportsZero.
    #[test]
    fn daily_queries_no_navigation_reports_zero() {
        let mut f = Fixture::new(false);
        f.fast_forward_and_report(TimeDelta::days(1));
        f.tester.borrow().expect_unique_sample(
            K_SEARCH_DAILY_QUERIES_BRAVE_DEFAULT_HISTOGRAM_NAME,
            0,
            1,
        );
        f.fast_forward_and_report(TimeDelta::days(1));
        f.tester.borrow().expect_bucket_count(
            K_SEARCH_DAILY_QUERIES_BRAVE_DEFAULT_HISTOGRAM_NAME,
            0,
            2,
        );
    }

    // انعكاس DailyQueriesNavigationButNoSearchReportsOne.
    #[test]
    fn daily_queries_navigation_but_no_search_reports_one() {
        let mut f = Fixture::new(false);
        let non_search_url = Gurl::new("https://example.com");
        f.metrics
            .maybe_record_brave_query(&f.empty_url, &non_search_url);
        f.fast_forward_and_report(TimeDelta::days(1));
        f.tester.borrow().expect_unique_sample(
            K_SEARCH_DAILY_QUERIES_BRAVE_DEFAULT_HISTOGRAM_NAME,
            1,
            1,
        );
    }

    // انعكاس NoReportBeforeFrameExpires.
    #[test]
    fn no_report_before_frame_expires() {
        let mut f = Fixture::new(false);
        for _ in 0..5 {
            f.metrics
                .maybe_record_brave_query(&f.empty_url, &f.brave_search_url);
        }
        f.fast_forward_and_report(TimeDelta::hours(12));
        f.tester
            .borrow()
            .expect_total_count(K_SEARCH_DAILY_QUERIES_BRAVE_DEFAULT_HISTOGRAM_NAME, 0);
    }

    // انعكاس OmniboxEntryPercentages.
    #[test]
    fn omnibox_entry_percentages() {
        let mut f = Fixture::new(false);
        for _ in 0..100 {
            f.metrics
                .maybe_record_brave_query(&f.empty_url, &f.brave_search_url);
        }
        for _ in 0..90 {
            f.metrics
                .maybe_record_omnibox_query(&f.brave_search_url, false);
        }
        for _ in 0..10 {
            f.metrics
                .maybe_record_omnibox_query(&f.brave_search_url, true);
        }
        f.fast_forward_and_report(TimeDelta::days(1));
        f.tester
            .borrow()
            .expect_unique_sample(K_SEARCH_OMNIBOX_TYPED_PERCENT_HISTOGRAM_NAME, 4, 1);
        f.tester.borrow().expect_unique_sample(
            K_SEARCH_OMNIBOX_SUGGESTION_PERCENT_HISTOGRAM_NAME,
            2,
            1,
        );
    }

    // انعكاس NTPSearchPercentage.
    #[test]
    fn ntp_search_percentage() {
        let mut f = Fixture::new(false);
        for _ in 0..100 {
            f.metrics
                .maybe_record_brave_query(&f.empty_url, &f.brave_search_url);
        }
        for _ in 0..25 {
            f.metrics
                .maybe_record_ntp_search(prepopulated_engine_id_brave(false));
        }
        f.fast_forward_and_report(TimeDelta::days(1));
        f.tester
            .borrow()
            .expect_unique_sample(K_SEARCH_NTP_SEARCH_PERCENT_HISTOGRAM_NAME, 3, 1);
    }

    // انعكاس NTPSearchNonBraveEngineIgnored.
    #[test]
    fn ntp_search_non_brave_engine_ignored() {
        let mut f = Fixture::new(false);
        for _ in 0..100 {
            f.metrics
                .maybe_record_brave_query(&f.empty_url, &f.brave_search_url);
        }
        for _ in 0..50 {
            f.metrics
                .maybe_record_ntp_search(PREPOPULATED_ENGINE_ID_GOOGLE);
        }
        for _ in 0..10 {
            f.metrics
                .maybe_record_ntp_search(prepopulated_engine_id_brave(false));
        }
        f.fast_forward_and_report(TimeDelta::days(1));
        f.tester
            .borrow()
            .expect_unique_sample(K_SEARCH_NTP_SEARCH_PERCENT_HISTOGRAM_NAME, 2, 1);
    }

    // انعكاس WidgetSearchPercentage (Android).
    #[test]
    fn widget_search_percentage() {
        let mut f = Fixture::new(true);
        let non_brave_url = Gurl::new("https://google.com/search?q=test");
        for _ in 0..100 {
            f.metrics
                .maybe_record_brave_query(&f.empty_url, &f.brave_search_url);
        }
        f.metrics.maybe_record_widget_search(&non_brave_url);
        f.fast_forward_and_report(TimeDelta::days(1));
        f.tester
            .borrow()
            .expect_total_count(K_SEARCH_WIDGET_SEARCH_PERCENT_HISTOGRAM_NAME, 0);

        for _ in 0..100 {
            f.metrics
                .maybe_record_brave_query(&f.empty_url, &f.brave_search_url);
        }
        for _ in 0..25 {
            let url = f.brave_search_url.clone();
            f.metrics.maybe_record_widget_search(&url);
        }
        f.fast_forward_and_report(TimeDelta::days(1));
        f.tester
            .borrow()
            .expect_unique_sample(K_SEARCH_WIDGET_SEARCH_PERCENT_HISTOGRAM_NAME, 1, 1);

        for _ in 0..100 {
            f.metrics
                .maybe_record_brave_query(&f.empty_url, &f.brave_search_url);
        }
        for i in 0..25 {
            let url = Gurl::new(&format!("{}{i}", f.brave_search_url.spec()));
            f.metrics.maybe_record_widget_search(&url);
        }
        f.fast_forward_and_report(TimeDelta::days(1));
        f.tester
            .borrow()
            .expect_bucket_count(K_SEARCH_WIDGET_SEARCH_PERCENT_HISTOGRAM_NAME, 3, 1);
    }

    // انعكاس QuickSearchPercentage (Android).
    #[test]
    fn quick_search_percentage() {
        let mut f = Fixture::new(true);
        for _ in 0..100 {
            f.metrics
                .maybe_record_brave_query(&f.empty_url, &f.brave_search_url);
        }
        f.metrics.maybe_record_quick_search(true, "");
        f.metrics.maybe_record_quick_search(false, ":go");
        f.fast_forward_and_report(TimeDelta::days(1));
        f.tester
            .borrow()
            .expect_total_count(K_SEARCH_QUICK_SEARCH_PERCENT_HISTOGRAM_NAME, 0);

        for _ in 0..100 {
            f.metrics
                .maybe_record_brave_query(&f.empty_url, &f.brave_search_url);
        }
        for _ in 0..25 {
            f.metrics.maybe_record_quick_search(false, ":br");
        }
        f.fast_forward_and_report(TimeDelta::days(1));
        f.tester
            .borrow()
            .expect_unique_sample(K_SEARCH_QUICK_SEARCH_PERCENT_HISTOGRAM_NAME, 3, 1);
    }

    /// بندا 19/20: `CHECK(registry)` إيقاف فوري كما الأصل.
    #[test]
    #[should_panic(expected = "CHECK failed: registry")]
    fn null_registry_panics() {
        BraveSearchMetrics::register_prefs(None);
    }
}
