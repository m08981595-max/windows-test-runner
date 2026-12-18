/* Copyright (c) 2019 The Brave Authors. All rights reserved.
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this file,
 * You can obtain one at https://mozilla.org/MPL/2.0/. */

//! تحويل histograms Chromium إلى مقاييس Brave — ترجمة
//! حرفية جزئية إلى Rust من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفان بترتيب الأصل وقيمهما وفروعهما حرفيًا:
//! - `components/p3a/histograms_braveizer.h` (الواجهة
//!   بقدر قرار التحويل)
//! - `components/p3a/histograms_braveizer.cc` (قائمة
//!   الأسماء بترتيبها وفروع `DoHistogramBravetization`
//!   بحدودها وأسماء مقاييسها وحدودها كما وردت، ومنها
//!   إملاء الأصل في التعليقات)
//!
//! لا اختبار أصلي مباشر لهذه الوحدة في اللقطة؛ اختبارات
//! أسفل الملف من عندنا على حدود الفروع كلها.
//!
//! ## ما لم يُترجم (عيوب مطابقة صريحة)
//! - `base::StatisticsRecorder::ScopedHistogramSampleObserver`
//!   و`base::RefCountedThreadSafe` و`Create`/`InitCallbacks`
//!   (Chromium، ليست في اللقطة): تسجيل رد النداء على
//!   histograms Chromium الموجودة عند حد الربط؛ المترجم
//!   قائمة الأسماء وقرار التحويل نفسه.
//! - `UMA_HISTOGRAM_EXACT_LINEAR` حد الـhistogram في
//!   [`crate::bounds`] بالاسم والعينة والحد كما يمررها
//!   الأصل.
//! - وسيط `name_hash` في الأصل غير مستعمل في جسم
//!   الدالة؛ محفوظ في التوقيع كما هو.

use crate::bounds::UmaHistogramBoundary;

// Please keep this list sorted and synced with |DoHistogramBravezation|.
/// يقابل `kBravezationHistograms` بترتيب الأصل.
pub const K_BRAVEZATION_HISTOGRAMS: [&str; 4] = [
    "Extensions.LoadExtension",
    "Tabs.TabCount",
    "Tabs.TabCountPerLoad",
    "Tabs.WindowCount",
];

// TODO(iefremov): Replace a bunch of 'if's with something more elegant.
// Records the given sample using the proper Brave way.
/// يقابل `DoHistogramBravetization(histogram_name,
/// name_hash, sample)` بفروعه بترتيب الأصل وحدوده كما
/// وردت؛ حد الـhistogram وسيط صريح (انظر رأس الملف).
pub fn do_histogram_bravetization(
    histogram: &mut dyn UmaHistogramBoundary,
    histogram_name: &str,
    name_hash: u64,
    sample: i32,
) {
    let _ = name_hash;
    if "Extensions.LoadExtension" == histogram_name {
        let mut answer = 0;
        if sample == 1 {
            answer = 1;
        } else if (2..=4).contains(&sample) {
            answer = 2;
        } else if sample >= 5 {
            answer = 3;
        }

        histogram.uma_histogram_exact_linear("Brave.Core.NumberOfExtensions", answer, 3);
        return;
    }

    if "Tabs.TabCount" == histogram_name || "Tabs.TabCountPerLoad" == histogram_name {
        let answer = if (0..=1).contains(&sample) {
            0
        } else if (2..=5).contains(&sample) {
            1
        } else if (6..=10).contains(&sample) {
            2
        } else if (11..=50).contains(&sample) {
            3
        } else {
            4
        };

        histogram.uma_histogram_exact_linear("Brave.Core.TabCount", answer, 4);
        return;
    }

    if "Tabs.WindowCount" == histogram_name {
        let answer = if sample <= 0 {
            0
        } else if sample == 1 {
            1
        } else if (2..=5).contains(&sample) {
            2
        } else {
            3
        };

        histogram.uma_histogram_exact_linear("Brave.Core.WindowCount.2", answer, 3);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bounds::HistogramTester;

    #[test]
    fn histogram_list_in_original_order() {
        assert_eq!(
            K_BRAVEZATION_HISTOGRAMS,
            [
                "Extensions.LoadExtension",
                "Tabs.TabCount",
                "Tabs.TabCountPerLoad",
                "Tabs.WindowCount",
            ]
        );
    }

    #[test]
    fn load_extension_boundaries() {
        let mut histogram = HistogramTester::new();
        for sample in [0, 1, 2, 4, 5, 100] {
            do_histogram_bravetization(&mut histogram, "Extensions.LoadExtension", 0, sample);
        }
        histogram.expect_bucket_count("Brave.Core.NumberOfExtensions", 0, 1);
        histogram.expect_bucket_count("Brave.Core.NumberOfExtensions", 1, 1);
        histogram.expect_bucket_count("Brave.Core.NumberOfExtensions", 2, 2);
        histogram.expect_bucket_count("Brave.Core.NumberOfExtensions", 3, 2);
        histogram.expect_total_count("Brave.Core.NumberOfExtensions", 6);
    }

    #[test]
    fn tab_count_boundaries() {
        let mut histogram = HistogramTester::new();
        for sample in [0, 1, 2, 5, 6, 10, 11, 50, 51] {
            do_histogram_bravetization(&mut histogram, "Tabs.TabCount", 0, sample);
        }
        do_histogram_bravetization(&mut histogram, "Tabs.TabCountPerLoad", 0, 3);
        histogram.expect_bucket_count("Brave.Core.TabCount", 0, 2);
        histogram.expect_bucket_count("Brave.Core.TabCount", 1, 3);
        histogram.expect_bucket_count("Brave.Core.TabCount", 2, 2);
        histogram.expect_bucket_count("Brave.Core.TabCount", 3, 2);
        histogram.expect_bucket_count("Brave.Core.TabCount", 4, 1);
        histogram.expect_total_count("Brave.Core.TabCount", 10);
    }

    #[test]
    fn window_count_boundaries_and_unknown_name() {
        let mut histogram = HistogramTester::new();
        for sample in [-1, 0, 1, 2, 5, 6] {
            do_histogram_bravetization(&mut histogram, "Tabs.WindowCount", 0, sample);
        }
        histogram.expect_bucket_count("Brave.Core.WindowCount.2", 0, 2);
        histogram.expect_bucket_count("Brave.Core.WindowCount.2", 1, 1);
        histogram.expect_bucket_count("Brave.Core.WindowCount.2", 2, 2);
        histogram.expect_bucket_count("Brave.Core.WindowCount.2", 3, 1);
        histogram.expect_total_count("Brave.Core.WindowCount.2", 6);

        // اسم غير معروف لا يسجل شيئًا كما الأصل.
        do_histogram_bravetization(&mut histogram, "Tabs.Unknown", 0, 1);
        histogram.expect_total_count("Brave.Core.WindowCount.2", 6);
    }
}
