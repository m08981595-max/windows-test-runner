// Copyright (c) 2026 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! `SerpMetricsPrefTimePeriodStore` — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفان:
//! - `components/serp_metrics/time_period_storage/serp_metrics_pref_time_period_store.h:21-48`
//! - `components/serp_metrics/time_period_storage/serp_metrics_pref_time_period_store.cc:15-47`
//!
//! `PrefService` حد في `bounds`؛ المشاركة بـ`Rc<RefCell<...>>`
//! تقابل `raw_ptr<PrefService>` في الأصل. موضعا الإيقاف الفوري
//! (CHECK في `.cc:22,23`) بـ`assert!` كما SPEC بندا 19/20، ولكل
//! منهما اختبار `should_panic` هنا.

use std::cell::RefCell;
use std::rc::Rc;

use crate::bounds::{ListValue, PrefService, Value};
use crate::time_period_storage::serp_metrics_time_period_store::SerpMetricsTimePeriodStore;

/// Persists the rolling time period window in a `PrefService`
/// dictionary. (`serp_metrics_pref_time_period_store.h:23-46`)
pub struct SerpMetricsPrefTimePeriodStore {
    prefs: Rc<RefCell<dyn PrefService>>,
    pref_name: String,
    pref_key: String,
}

impl SerpMetricsPrefTimePeriodStore {
    /// `SerpMetricsPrefTimePeriodStore(PrefService* prefs,
    /// std::string_view pref_name, std::string_view pref_key)`
    /// (`serp_metrics_pref_time_period_store.cc:17-24`).
    pub fn new(
        prefs: Rc<RefCell<dyn PrefService>>,
        pref_name: &str,
        pref_key: &str,
    ) -> SerpMetricsPrefTimePeriodStore {
        // CHECK(!pref_name.empty()) — `.cc:22`. مستحيل في
        // الاستعمال الصحيح: الاسم ثابت مسجل في الأصل
        // (`kDeprecatedSerpMetricsTimePeriodStorage` أو أسماء
        // اختبارات غير فارغة).
        assert!(!pref_name.is_empty(), "CHECK(!pref_name.empty())");
        // CHECK(!pref_key.empty()) — `.cc:23`. مستحيل في
        // الاستعمال الصحيح: المفاتيح ثوابت المحركات الثلاثة في
        // `serp_metrics.cc` (`brave_search_engine` إلخ).
        assert!(!pref_key.is_empty(), "CHECK(!pref_key.empty())");
        SerpMetricsPrefTimePeriodStore {
            prefs,
            pref_name: pref_name.to_string(),
            pref_key: pref_key.to_string(),
        }
    }
}

impl SerpMetricsTimePeriodStore for SerpMetricsPrefTimePeriodStore {
    /// `Get()` (`serp_metrics_pref_time_period_store.cc:28-35`).
    fn get(&self) -> Option<ListValue> {
        let prefs = self.prefs.borrow();
        let pref_value = prefs.get_value(&self.pref_name);
        let dict = pref_value.get_if_dict()?;
        dict.find_list(&self.pref_key)
    }

    /// `Set(base::ListValue list)`
    /// (`serp_metrics_pref_time_period_store.cc:37-40`):
    /// `ScopedDictPrefUpdate update(prefs_.get(), pref_name_);
    /// update->Set(pref_key_, std::move(list));`
    fn set(&mut self, list: ListValue) {
        self.prefs.borrow_mut().scoped_dict_pref_update_set(
            &self.pref_name,
            &self.pref_key,
            Value::List(list),
        );
    }

    /// `Clear()` (`serp_metrics_pref_time_period_store.cc:42-45`):
    /// `ScopedDictPrefUpdate update(prefs_.get(), pref_name_);
    /// update->Remove(pref_key_);`
    fn clear(&mut self) {
        self.prefs
            .borrow_mut()
            .scoped_dict_pref_update_remove(&self.pref_name, &self.pref_key);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bounds::{TestingPrefServiceSimple, Value};

    // اختبارات الأصل في
    // `serp_metrics_pref_time_period_store_unittest.cc` منعكسة
    // بنفس البيانات والترتيب (7 اختبارات): kPrefName="baz"،
    // kFooPrefKey="foo"، kBarPrefKey="bar".
    const K_PREF_NAME: &str = "baz";
    const K_FOO_PREF_KEY: &str = "foo";
    const K_BAR_PREF_KEY: &str = "bar";

    fn pref_service() -> Rc<RefCell<TestingPrefServiceSimple>> {
        let service = Rc::new(RefCell::new(TestingPrefServiceSimple::new()));
        service.borrow_mut().register_dictionary_pref(K_PREF_NAME);
        service
    }

    fn make_store(
        service: &Rc<RefCell<TestingPrefServiceSimple>>,
        pref_key: &str,
    ) -> SerpMetricsPrefTimePeriodStore {
        let prefs: Rc<RefCell<dyn PrefService>> = service.clone();
        SerpMetricsPrefTimePeriodStore::new(prefs, K_PREF_NAME, pref_key)
    }

    #[test]
    fn set_store() {
        let service = pref_service();
        let mut store = make_store(&service, K_FOO_PREF_KEY);
        store.set(ListValue::new().append(1));
        assert!(store.get().is_some());
        assert_eq!(store.get(), Some(ListValue::new().append(1)));
    }

    #[test]
    fn update_store() {
        let service = pref_service();
        let mut store = make_store(&service, K_FOO_PREF_KEY);
        store.set(ListValue::new().append(1));
        store.set(ListValue::new().append(2).append(3));
        assert!(store.get().is_some());
        assert_eq!(store.get(), Some(ListValue::new().append(2).append(3)));
    }

    #[test]
    fn clear_store() {
        let service = pref_service();
        let mut store = make_store(&service, K_FOO_PREF_KEY);
        store.set(ListValue::new().append(1));
        store.clear();
        assert_eq!(store.get(), None);
    }

    #[test]
    fn get_uninitialized_store() {
        let service = pref_service();
        let store = make_store(&service, K_FOO_PREF_KEY);
        assert_eq!(store.get(), None);
    }

    #[test]
    fn stores_with_different_keys_are_independent() {
        let service = pref_service();
        let mut store = make_store(&service, K_FOO_PREF_KEY);
        let mut other_store = make_store(&service, K_BAR_PREF_KEY);
        store.set(ListValue::new().append(1));
        other_store.set(ListValue::new().append(2).append(3));
        assert!(store.get().is_some());
        assert!(other_store.get().is_some());
        assert_eq!(store.get(), Some(ListValue::new().append(1)));
        assert_eq!(
            other_store.get(),
            Some(ListValue::new().append(2).append(3))
        );
    }

    #[test]
    fn clear_uninitialized_store() {
        let service = pref_service();
        let mut store = make_store(&service, K_FOO_PREF_KEY);
        store.clear();
        assert_eq!(store.get(), None);
    }

    #[test]
    fn clear_store_does_not_affect_other_keys() {
        let service = pref_service();
        let mut store = make_store(&service, K_FOO_PREF_KEY);
        let mut other_store = make_store(&service, K_BAR_PREF_KEY);
        store.set(ListValue::new().append(1));
        other_store.set(ListValue::new().append(2).append(3));
        store.clear();
        assert_eq!(store.get(), None);
        assert!(other_store.get().is_some());
        assert_eq!(
            other_store.get(),
            Some(ListValue::new().append(2).append(3))
        );
    }

    /// موضع إيقاف `.cc:22` CHECK(!pref_name.empty()).
    #[test]
    #[should_panic(expected = "CHECK(!pref_name.empty())")]
    fn check_empty_pref_name_panics() {
        let service = pref_service();
        let prefs: Rc<RefCell<dyn PrefService>> = service;
        let _store = SerpMetricsPrefTimePeriodStore::new(prefs, "", K_FOO_PREF_KEY);
    }

    /// موضع إيقاف `.cc:23` CHECK(!pref_key.empty()).
    #[test]
    #[should_panic(expected = "CHECK(!pref_key.empty())")]
    fn check_empty_pref_key_panics() {
        let service = pref_service();
        let prefs: Rc<RefCell<dyn PrefService>> = service;
        let _store = SerpMetricsPrefTimePeriodStore::new(prefs, K_PREF_NAME, "");
    }

    // قيمة Value مستعملة في التأكيدات أعلاه عبر ListValue.
    #[allow(dead_code)]
    fn value_marker() -> Value {
        Value::Int(1)
    }
}
