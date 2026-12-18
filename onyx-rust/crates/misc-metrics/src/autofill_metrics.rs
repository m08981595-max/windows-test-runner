// Copyright (c) 2024 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! مقاييس الملء التلقائي — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1):
//! `components/misc_metrics/autofill_metrics.{h,cc}`
//! بترتيب الأصل وفروعه. `PersonalDataManager` ومراقبته
//! (`ScopedObservation`) حدّا Chromium بأسماء الأصل؛
//! لا بيانات دفع حقيقية تُقرأ هنا، والحد يرجع فقط
//! «هل البيانات محمّلة» و«هل توجد بطاقات» كما يستعمله
//! الأصل. وفق SPEC-AR.md بنود 13–20.
//!
//! ## بنود 19/20 — الإيقاف
//! `CHECK(personal_data_manager)` في المنشئ: غياب
//! المدير مستحيل بعقد المنشئ في الأصل (المستدعي يمرر
//! مديرًا حيًا دائمًا)؛ هنا `None` إيقاف فوري كامل
//! `panic!` كما الأصل، مختبر `should_panic` أسفل
//! الملف. عدم تحميل البيانات خطأ عادي يعود بصمت كما
//! الأصل بلا إيقاف.

use crate::bounds::HistogramHandle;

/// `kPaymentMethodPresentHistogramName`.
pub const K_PAYMENT_METHOD_PRESENT_HISTOGRAM_NAME: &str = "Brave.Autofill.PaymentMethodPresent";

/// حد `autofill::PersonalDataManager` بقدر ما يستعمله
/// هذا الملف: `IsDataLoaded()` و
/// `payments_data_manager().GetCreditCards()` بقدر
/// فراغها فقط (`!cards.empty()` في الأصل).
pub trait PersonalDataManagerBoundary {
    fn is_data_loaded(&self) -> bool;
    fn credit_cards_empty(&self) -> bool;
}

/// Reports broad metrics regarding autofill settings.
/// Currently this reports a simple boolean metric
/// regarding whether a payment method is present.
/// يقابل `AutofillMetrics`.
pub struct AutofillMetrics {
    personal_data_manager: Box<dyn PersonalDataManagerBoundary>,
    histogram: HistogramHandle,
}

impl AutofillMetrics {
    /// يقابل المنشئ: `CHECK` ثم `observation_.Observe`
    /// (تسجيل المراقبة حدّ ربط، والمستدعي ينادي
    /// [`AutofillMetrics::on_personal_data_changed`] عند
    /// الإشعار) ثم `ReportMetric()`.
    pub fn new(
        personal_data_manager: Option<Box<dyn PersonalDataManagerBoundary>>,
        histogram: HistogramHandle,
    ) -> Self {
        let personal_data_manager = match personal_data_manager {
            Some(manager) => manager,
            // CHECK(personal_data_manager) — بندا 19/20.
            None => panic!("CHECK failed: personal_data_manager"),
        };
        let metrics = AutofillMetrics {
            personal_data_manager,
            histogram,
        };
        metrics.report_metric();
        metrics
    }

    /// يقابل `OnPersonalDataChanged()`.
    pub fn on_personal_data_changed(&self) {
        self.report_metric();
    }

    /// يقابل `ReportMetric()` بفرعه كما الأصل.
    fn report_metric(&self) {
        if !self.personal_data_manager.is_data_loaded() {
            return;
        }
        let present = !self.personal_data_manager.credit_cards_empty();
        self.histogram
            .borrow_mut()
            .uma_histogram_boolean(K_PAYMENT_METHOD_PRESENT_HISTOGRAM_NAME, present);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bounds::HistogramTester;
    use std::cell::RefCell;
    use std::rc::Rc;

    struct FakeManager {
        loaded: bool,
        cards_empty: bool,
    }

    impl PersonalDataManagerBoundary for FakeManager {
        fn is_data_loaded(&self) -> bool {
            self.loaded
        }
        fn credit_cards_empty(&self) -> bool {
            self.cards_empty
        }
    }

    fn make_tester() -> (HistogramHandle, Rc<RefCell<HistogramTester>>) {
        let tester = Rc::new(RefCell::new(HistogramTester::new()));
        (tester.clone() as HistogramHandle, tester)
    }

    #[test]
    fn reports_payment_method_present() {
        // من عندنا: لا اختبار أصل لهذا الملف؛ الفروع كما
        // الأصل (محمّلة وبطاقة موجودة -> true).
        let (histogram, tester) = make_tester();
        let _metrics = AutofillMetrics::new(
            Some(Box::new(FakeManager {
                loaded: true,
                cards_empty: false,
            })),
            histogram,
        );
        tester
            .borrow()
            .expect_unique_sample(K_PAYMENT_METHOD_PRESENT_HISTOGRAM_NAME, 1, 1);
    }

    #[test]
    fn reports_no_payment_method_and_skips_unloaded() {
        let (histogram, tester) = make_tester();
        let metrics = AutofillMetrics::new(
            Some(Box::new(FakeManager {
                loaded: true,
                cards_empty: true,
            })),
            histogram,
        );
        tester
            .borrow()
            .expect_unique_sample(K_PAYMENT_METHOD_PRESENT_HISTOGRAM_NAME, 0, 1);
        metrics.on_personal_data_changed();
        tester
            .borrow()
            .expect_unique_sample(K_PAYMENT_METHOD_PRESENT_HISTOGRAM_NAME, 0, 2);

        let (histogram, tester) = make_tester();
        let _metrics = AutofillMetrics::new(
            Some(Box::new(FakeManager {
                loaded: false,
                cards_empty: false,
            })),
            histogram,
        );
        tester
            .borrow()
            .expect_total_count(K_PAYMENT_METHOD_PRESENT_HISTOGRAM_NAME, 0);
    }

    /// بندا 19/20: `CHECK(personal_data_manager)` إيقاف
    /// فوري كما الأصل.
    #[test]
    #[should_panic(expected = "CHECK failed: personal_data_manager")]
    fn null_personal_data_manager_panics() {
        let (histogram, _tester) = make_tester();
        let _metrics = AutofillMetrics::new(None, histogram);
    }
}
