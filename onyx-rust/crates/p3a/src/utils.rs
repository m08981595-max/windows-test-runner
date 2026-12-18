/* Copyright (c) 2020 The Brave Authors. All rights reserved.
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this file,
 * You can obtain one at https://mozilla.org/MPL/2.0/. */

//! أدوات P3A — ترجمة حرفية إلى Rust من brave-core
//! (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملف بترتيب الأصل وفروعه حرفيًا:
//! - `components/p3a/utils.h`
//!
//! لا اختبار أصلي مباشر لهذه الوحدة في اللقطة؛ اختبارات
//! أسفل الملف من عندنا على الفروع.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - قالب `Enumeration` في الأصل تعداد فيه `kSize`؛
//!   هنا القيمة وحجم التعداد عددان كما يقرأهما الأصل
//!   (`static_cast<int>(value)` و
//!   `static_cast<int>(Enumeration::kSize)`)، وربط
//!   التعدادات الفعلية عند المستدعين.
//! - `PrefService*` قد يكون فارغًا في اختبارات الأصل
//!   (`May be null in tests`)؛ هنا `Option` صريح والفرع
//!   نفسه: عودة بصمت بلا تسجيل ولا كتابة.

use crate::bounds::{PrefService, UmaHistogramBoundary};

/// يقابل قالب `RecordValueIfGreater(value, hist_name,
/// pref_name, local_state)` بفروعه بترتيب الأصل؛
/// `enumeration_size` هو `Enumeration::kSize`.
pub fn record_value_if_greater(
    histogram: &mut dyn UmaHistogramBoundary,
    value: i32,
    enumeration_size: i32,
    hist_name: &str,
    pref_name: &str,
    local_state: Option<&mut dyn PrefService>,
) {
    // May be null in tests.
    let Some(local_state) = local_state else {
        return;
    };
    let usage_int = value;
    let last_value = local_state.get_integer(pref_name);
    if last_value < usage_int {
        histogram.uma_histogram_exact_linear(hist_name, usage_int, enumeration_size);
        local_state.set_integer(pref_name, usage_int);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bounds::{HistogramTester, PrefRegistrySimple, TestingPrefServiceSimple};

    #[test]
    fn records_only_when_greater() {
        let mut histogram = HistogramTester::new();
        let mut local_state = TestingPrefServiceSimple::new();
        local_state.registry().register_integer_pref("test.pref", 0);

        record_value_if_greater(
            &mut histogram,
            2,
            5,
            "Brave.Test.Value",
            "test.pref",
            Some(&mut local_state),
        );
        histogram.expect_bucket_count("Brave.Test.Value", 2, 1);
        assert_eq!(local_state.get_integer("test.pref"), 2);

        // قيمة مساوية أو أصغر لا تسجل ولا تكتب.
        record_value_if_greater(
            &mut histogram,
            2,
            5,
            "Brave.Test.Value",
            "test.pref",
            Some(&mut local_state),
        );
        record_value_if_greater(
            &mut histogram,
            1,
            5,
            "Brave.Test.Value",
            "test.pref",
            Some(&mut local_state),
        );
        histogram.expect_total_count("Brave.Test.Value", 1);
        assert_eq!(local_state.get_integer("test.pref"), 2);

        record_value_if_greater(
            &mut histogram,
            4,
            5,
            "Brave.Test.Value",
            "test.pref",
            Some(&mut local_state),
        );
        histogram.expect_bucket_count("Brave.Test.Value", 4, 1);
        assert_eq!(local_state.get_integer("test.pref"), 4);
    }

    #[test]
    fn null_local_state_returns_silently() {
        let mut histogram = HistogramTester::new();
        record_value_if_greater(&mut histogram, 3, 5, "Brave.Test.Value", "test.pref", None);
        histogram.expect_total_count("Brave.Test.Value", 0);
    }
}
