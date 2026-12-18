/* Copyright (c) 2022 The Brave Authors. All rights reserved.
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this file,
 * You can obtain one at https://mozilla.org/MPL/2.0/. */

//! نوع سجل المقاييس — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفان بترتيب الأصل وقيمهما وفروعهما حرفيًا:
//! - `components/p3a/metric_log_type.h`
//! - `components/p3a/metric_log_type.cc`
//!
//! لا اختبار أصلي مباشر لهذه الوحدة في اللقطة؛ اختبارات
//! أسفل الملف من عندنا على القيم والفروع.
//!
//! ## بند 19 — `NOTREACHED()` في `MetricLogTypeToString`
//! يقع `NOTREACHED()` بعد `switch` يغطي قيم
//! `MetricLogType` الثلاث كلها، فبلوغه مستحيل لقيمة
//! تعداد صحيحة (في C++ يحتاج قيمة مصبوبة خارج التعداد،
//! وهو سلوك غير معرف أصلًا قبل الوصول). في Rust التعداد
//! مغلق فالفرع غير قابل للبلوغ بالنوع، ولا يوجد مدخل
//! مشروع لاختبار `should_panic` بلا اختراع واجهة غير
//! موجودة في الأصل؛ لذلك لا اختبار مختلق هنا، والفرع
//! موثق الاستحالة كما يطلب البند. لا يُستبدل بقيمة
//! افتراضية آمنة ولا يمتد الإيقاف لأخطاء عادية:
//! `StringToMetricLogType` يعيد `None` للنص غير المعروف
//! كما الأصل.

/// يقابل `kCreativeMetricPrefix`.
pub const K_CREATIVE_METRIC_PREFIX: &str = "creativeInstanceId.";
/// يقابل `kCampaignMetricPrefix`.
pub const K_CAMPAIGN_METRIC_PREFIX: &str = "campaignId.";

/// يقابل `enum class MetricLogType` بقيمه وترتيبه.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[allow(clippy::enum_variant_names)]
pub enum MetricLogType {
    // Slow metrics are currently sent once per month.
    /// يقابل `MetricLogType::kSlow`.
    KSlow,
    // Typical metrics are currently sent once per week.
    /// يقابل `MetricLogType::kTypical`.
    KTypical,
    // Express metrics are currently sent once per day.
    /// يقابل `MetricLogType::kExpress`.
    KExpress,
}

/// يقابل `kAllMetricLogTypes` بترتيب الأصل.
pub const K_ALL_METRIC_LOG_TYPES: [MetricLogType; 3] = [
    MetricLogType::KSlow,
    MetricLogType::KTypical,
    MetricLogType::KExpress,
];

const K_SLOW_STR: &str = "slow";
const K_TYPICAL_STR: &str = "typical";
const K_EXPRESS_STR: &str = "express";

/// يقابل `MetricLogTypeToString(log_type)` بفروعه الثلاثة
/// بترتيب الأصل؛ فرع `NOTREACHED()` بعده مستحيل البلوغ
/// بالنوع (انظر رأس الملف، بند 19).
pub fn metric_log_type_to_string(log_type: MetricLogType) -> &'static str {
    match log_type {
        MetricLogType::KSlow => K_SLOW_STR,
        MetricLogType::KTypical => K_TYPICAL_STR,
        MetricLogType::KExpress => K_EXPRESS_STR,
    }
}

/// يقابل `StringToMetricLogType(log_type_str)` بفروعه
/// بترتيب الأصل؛ النص غير المعروف يعيد `None`
/// (`std::nullopt`) كما الأصل.
pub fn string_to_metric_log_type(log_type_str: &str) -> Option<MetricLogType> {
    if log_type_str == K_SLOW_STR {
        Some(MetricLogType::KSlow)
    } else if log_type_str == K_TYPICAL_STR {
        Some(MetricLogType::KTypical)
    } else if log_type_str == K_EXPRESS_STR {
        Some(MetricLogType::KExpress)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefixes_and_all_types_order() {
        assert_eq!(K_CREATIVE_METRIC_PREFIX, "creativeInstanceId.");
        assert_eq!(K_CAMPAIGN_METRIC_PREFIX, "campaignId.");
        assert_eq!(
            K_ALL_METRIC_LOG_TYPES,
            [
                MetricLogType::KSlow,
                MetricLogType::KTypical,
                MetricLogType::KExpress
            ]
        );
    }

    #[test]
    fn to_string_branches() {
        assert_eq!(metric_log_type_to_string(MetricLogType::KSlow), "slow");
        assert_eq!(
            metric_log_type_to_string(MetricLogType::KTypical),
            "typical"
        );
        assert_eq!(
            metric_log_type_to_string(MetricLogType::KExpress),
            "express"
        );
    }

    #[test]
    fn from_string_branches_and_unknown() {
        assert_eq!(
            string_to_metric_log_type("slow"),
            Some(MetricLogType::KSlow)
        );
        assert_eq!(
            string_to_metric_log_type("typical"),
            Some(MetricLogType::KTypical)
        );
        assert_eq!(
            string_to_metric_log_type("express"),
            Some(MetricLogType::KExpress)
        );
        assert_eq!(string_to_metric_log_type(""), None);
        assert_eq!(string_to_metric_log_type("Slow"), None);
        assert_eq!(string_to_metric_log_type("daily"), None);
    }
}
