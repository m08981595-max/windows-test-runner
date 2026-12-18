// Copyright (c) 2026 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! مقاييس Web3 — ترجمة حرفية إلى Rust من brave-core
//! (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1):
//! `components/misc_metrics/web3_metrics.{h,cc}` بترتيب
//! الأصل. واجهة Mojo (`mojom::Web3Metrics` و`BindReceiver`)
//! حدّ ربط؛ الدالة نفسها مترجمة. وفق SPEC-AR.md بنود
//! 13–20؛ لا NOTREACHED/CHECK/DCHECK في هذا الملف.

use crate::bounds::HistogramHandle;

/// `kWeb3DappVisitHistogramName`.
pub const K_WEB3_DAPP_VISIT_HISTOGRAM_NAME: &str = "Brave.Web3.DappVisited";

/// يقابل `Web3Metrics`.
pub struct Web3Metrics {
    histogram: HistogramHandle,
}

impl Web3Metrics {
    pub fn new(histogram: HistogramHandle) -> Self {
        Web3Metrics { histogram }
    }

    /// يقابل `RecordDappVisit()`.
    pub fn record_dapp_visit(&self) {
        self.histogram
            .borrow_mut()
            .uma_histogram_boolean(K_WEB3_DAPP_VISIT_HISTOGRAM_NAME, true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bounds::HistogramTester;
    use std::cell::RefCell;
    use std::rc::Rc;

    #[test]
    fn record_dapp_visit_reports_true() {
        // من عندنا: لا اختبار أصل لهذا الملف.
        let tester = Rc::new(RefCell::new(HistogramTester::new()));
        let metrics = Web3Metrics::new(tester.clone() as HistogramHandle);
        metrics.record_dapp_visit();
        tester
            .borrow()
            .expect_unique_sample(K_WEB3_DAPP_VISIT_HISTOGRAM_NAME, 1, 1);
    }
}
