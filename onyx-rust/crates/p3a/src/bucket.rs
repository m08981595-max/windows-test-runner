// Copyright (c) 2022 The Brave Authors. All rights reserved.
// Copyright (c) 2026 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! تجميع القيم في دلاء histograms — ترجمة حرفية إلى Rust
//! من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملف بترتيب الأصل وفروعه حرفيًا:
//! - `components/p3a_utils/bucket.h`
//! - انعكاس `components/p3a_utils/bucket_unittest.cc`
//!   بحالته الواحدة وفحوصها بنفس البيانات والتوقعات
//!   والترتيب (`HistogramTester` يقابله بديل الحد في
//!   [`crate::bounds`]).
//!
//! نسخة جزئية من هذه الدوال موجودة أصلًا داخل
//! `crates/playlist` كتبعية لوحدتها؛ هذه هي الترجمة
//! القانونية لمكوّن p3a_utils، وتوحيد النسختين عمل
//! لاحق لا يلمس حزمة قائمة في هذه الموجة.
//!
//! ## بند 19 — `DCHECK`
//! `DCHECK_GE(value, 0)` يقابله `debug_assert!` كما
//! يطلب البند. `DCHECK(histogram_name)` فحص مؤشر غير
//! فارغ لا مقابل له لأن الاسم هنا `&str` غير فارغ
//! بالنوع. لا إيقاف فوري لأخطاء عادية: مقام غير موجب
//! في `RecordPercentageHistogram` يعود بصمت كما الأصل.

use crate::bounds::UmaHistogramBoundary;

/// يقابل قالب `BucketIndex(buckets, value)`:
/// `std::lower_bound` أول عنصر لا يقل عن القيمة،
/// ومؤشره هو الناتج (طول المصفوفة إن فاقت الكل).
pub fn bucket_index(buckets: &[i32], value: i32) -> i32 {
    debug_assert!(value >= 0);
    buckets.partition_point(|bucket| *bucket < value) as i32
}

/// يقابل قالب `RecordToHistogramBucket(histogram_name,
/// buckets, value)` بحد الـhistogram في
/// [`crate::bounds`].
pub fn record_to_histogram_bucket(
    histogram: &mut dyn UmaHistogramBoundary,
    histogram_name: &str,
    buckets: &[i32],
    value: i32,
) {
    histogram.uma_histogram_exact_linear(
        histogram_name,
        bucket_index(buckets, value),
        buckets.len() as i32 + 1,
    );
}

/// يقابل قالب `RecordPercentageHistogram(histogram_name,
/// buckets, numerator, denominator)` بفروعه بترتيب
/// الأصل.
pub fn record_percentage_histogram(
    histogram: &mut dyn UmaHistogramBoundary,
    histogram_name: &str,
    buckets: &[i32],
    numerator: i32,
    denominator: i32,
) {
    if denominator <= 0 {
        return;
    }
    // Don't round down to 0% if the numerator is nonzero.
    let percentage = if numerator > 0 {
        // ضرب ملتف كما حساب int في الأصل بلا ذعر فيض
        // في debug (الأصل سلوك غير معرف عند الفيض).
        std::cmp::max(1, numerator.wrapping_mul(100) / denominator)
    } else {
        0
    };
    record_to_histogram_bucket(histogram, histogram_name, buckets, percentage);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bounds::HistogramTester;

    // انعكاس TEST(P3AUtilsBucketTest, RecordPercentageHistogram).
    #[test]
    fn record_percentage_histogram_original_test() {
        const K_HISTOGRAM_NAME: &str = "Brave.P3AUtils.Percentage";
        const K_BUCKETS: [i32; 5] = [0, 1, 20, 80, 100];
        let mut histogram_tester = HistogramTester::new();

        record_percentage_histogram(&mut histogram_tester, K_HISTOGRAM_NAME, &K_BUCKETS, 1, 200);
        record_percentage_histogram(&mut histogram_tester, K_HISTOGRAM_NAME, &K_BUCKETS, 50, 100);
        record_percentage_histogram(&mut histogram_tester, K_HISTOGRAM_NAME, &K_BUCKETS, 1, 0);

        histogram_tester.expect_bucket_count(K_HISTOGRAM_NAME, 1, 1);
        histogram_tester.expect_bucket_count(K_HISTOGRAM_NAME, 3, 1);
        histogram_tester.expect_total_count(K_HISTOGRAM_NAME, 2);
    }

    #[test]
    fn bucket_index_boundaries() {
        // من عندنا: حدود lower_bound كما في الأصل.
        const K_BUCKETS: [i32; 5] = [0, 1, 20, 80, 100];
        assert_eq!(bucket_index(&K_BUCKETS, 0), 0);
        assert_eq!(bucket_index(&K_BUCKETS, 1), 1);
        assert_eq!(bucket_index(&K_BUCKETS, 19), 2);
        assert_eq!(bucket_index(&K_BUCKETS, 20), 2);
        assert_eq!(bucket_index(&K_BUCKETS, 100), 4);
        assert_eq!(bucket_index(&K_BUCKETS, 101), 5);
    }

    #[test]
    #[cfg(debug_assertions)]
    #[should_panic]
    fn bucket_index_negative_value_debug_assert() {
        // بند 19: DCHECK_GE(value, 0) يقابله debug_assert!
        // فيبنى الاختبار في debug فقط كما سلوك الأصل.
        bucket_index(&[0, 1], -1);
    }
    #[test]
    fn percentage_huge_numerator_does_not_panic() {
        // مراجعة 6: numerator * 100 عند الحد الأقصى لا
        // يذعر في debug.
        let mut histogram_tester = HistogramTester::new();
        record_percentage_histogram(
            &mut histogram_tester,
            "Brave.P3AUtils.Percentage",
            &[0, 1, 20, 80, 100],
            i32::MAX,
            1,
        );
        histogram_tester.expect_total_count("Brave.P3AUtils.Percentage", 1);
    }
}
