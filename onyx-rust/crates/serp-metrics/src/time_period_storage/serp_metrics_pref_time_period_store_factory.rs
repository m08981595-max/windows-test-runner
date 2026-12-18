// Copyright (c) 2026 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! `SerpMetricsPrefTimePeriodStoreFactory` — ترجمة حرفية إلى
//! Rust من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفان:
//! - `components/serp_metrics/time_period_storage/serp_metrics_pref_time_period_store_factory.h:18-43`
//! - `components/serp_metrics/time_period_storage/serp_metrics_pref_time_period_store_factory.cc:14-26`
//!
//! لا إيقاف فوري في هذا الملف نفسه؛ CHECKا الاسم/المفتاح في
//! منشئ المخزن المبني (انظر ملفه).

use std::cell::RefCell;
use std::rc::Rc;

use crate::bounds::PrefService;
use crate::time_period_storage::serp_metrics_pref_time_period_store::SerpMetricsPrefTimePeriodStore;
use crate::time_period_storage::serp_metrics_time_period_store::SerpMetricsTimePeriodStore;
use crate::time_period_storage::serp_metrics_time_period_store_factory::SerpMetricsTimePeriodStoreFactory;

/// A factory that creates `SerpMetricsPrefTimePeriodStore` which
/// uses `PrefService` for storage.
/// (`serp_metrics_pref_time_period_store_factory.h:22-43`)
pub struct SerpMetricsPrefTimePeriodStoreFactory {
    prefs: Rc<RefCell<dyn PrefService>>,
    pref_name: String,
}

impl SerpMetricsPrefTimePeriodStoreFactory {
    /// `SerpMetricsPrefTimePeriodStoreFactory(PrefService* prefs,
    /// std::string_view pref_name)`
    /// (`serp_metrics_pref_time_period_store_factory.cc:16-19`).
    pub fn new(
        prefs: Rc<RefCell<dyn PrefService>>,
        pref_name: &str,
    ) -> SerpMetricsPrefTimePeriodStoreFactory {
        SerpMetricsPrefTimePeriodStoreFactory {
            prefs,
            pref_name: pref_name.to_string(),
        }
    }
}

impl SerpMetricsTimePeriodStoreFactory for SerpMetricsPrefTimePeriodStoreFactory {
    /// `Build(std::string_view pref_key) const`
    /// (`serp_metrics_pref_time_period_store_factory.cc:21-25`).
    fn build(&self, pref_key: &str) -> Box<dyn SerpMetricsTimePeriodStore> {
        Box::new(SerpMetricsPrefTimePeriodStore::new(
            self.prefs.clone(),
            &self.pref_name,
            pref_key,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bounds::TestingPrefServiceSimple;

    // اختبارات الأصل في
    // `serp_metrics_pref_time_period_store_factory_unittest.cc`
    // منعكسة بنفس البيانات والترتيب (اختباران):
    // kPrefName="baz"، kFooPrefKey="foo"، kBarPrefKey="bar".
    const K_PREF_NAME: &str = "baz";
    const K_FOO_PREF_KEY: &str = "foo";
    const K_BAR_PREF_KEY: &str = "bar";

    fn factory() -> SerpMetricsPrefTimePeriodStoreFactory {
        let service = Rc::new(RefCell::new(TestingPrefServiceSimple::new()));
        service.borrow_mut().register_dictionary_pref(K_PREF_NAME);
        let prefs: Rc<RefCell<dyn PrefService>> = service;
        SerpMetricsPrefTimePeriodStoreFactory::new(prefs, K_PREF_NAME)
    }

    #[test]
    fn build_returns_non_null_store() {
        let factory = factory();
        // `EXPECT_TRUE(factory.Build(kFooPrefKey))` في الأصل:
        // unique_ptr غير فارغ؛ هنا Box موجود دائمًا ويعمل.
        let mut store = factory.build(K_FOO_PREF_KEY);
        assert_eq!(store.get(), None);
        store.set(crate::bounds::ListValue::new().append(1));
        assert!(store.get().is_some());
    }

    #[test]
    fn build_with_different_pref_keys_returns_different_instances() {
        let factory = factory();
        let foo_store = factory.build(K_FOO_PREF_KEY);
        let bar_store = factory.build(K_BAR_PREF_KEY);
        // `EXPECT_NE(foo_store, bar_store)` في الأصل مقارنة
        // مؤشرين؛ هنا عنوانا الكائنين المعبأين مختلفان.
        assert_ne!(
            &*foo_store as *const dyn SerpMetricsTimePeriodStore as *const (),
            &*bar_store as *const dyn SerpMetricsTimePeriodStore as *const ()
        );
    }
}
