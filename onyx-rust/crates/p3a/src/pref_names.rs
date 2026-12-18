/* Copyright (c) 2019 The Brave Authors. All rights reserved.
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this file,
 * You can obtain one at https://mozilla.org/MPL/2.0/. */

//! أسماء prefs الخاصة بـP3A — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملف بترتيب الأصل وقيمه وتعليقاته حرفيًا:
//! - `components/p3a/pref_names.h`
//!
//! لا اختبار أصلي مباشر لهذا الملف في اللقطة؛ اختبارات
//! أسفل الملف من عندنا على القيم والترتيب.
//!
//! تسجيل هذه الـprefs وقيمها الافتراضية في
//! `components/p3a/p3a_service.cc` ومواضع أخرى لم تُترجم
//! بعد (عيب مطابقة صريح في وثيقة الموجة).

/// يقابل `kP3AEnabled`.
pub const K_P3A_ENABLED: &str = "brave.p3a.enabled";
/// يقابل `kP3ANoticeAcknowledged`.
pub const K_P3A_NOTICE_ACKNOWLEDGED: &str = "brave.p3a.notice_acknowledged";
/// يقابل `kActivationDatesDictPref`.
pub const K_ACTIVATION_DATES_DICT_PREF: &str = "p3a.activation_dates";

// Metric log store preference names

/// يقابل `kTypicalJsonLogPrefName` // DEPRECATED
pub const K_TYPICAL_JSON_LOG_PREF_NAME: &str = "p3a.logs";
/// يقابل `kSlowJsonLogPrefName` // DEPRECATED
pub const K_SLOW_JSON_LOG_PREF_NAME: &str = "p3a.logs_slow";
/// يقابل `kExpressJsonLogPrefName` // DEPRECATED
pub const K_EXPRESS_JSON_LOG_PREF_NAME: &str = "p3a.logs_express";
/// يقابل `kTypicalConstellationPrepPrefName`.
pub const K_TYPICAL_CONSTELLATION_PREP_PREF_NAME: &str = "p3a.logs_constellation_prep";
/// يقابل `kSlowConstellationPrepPrefName`.
pub const K_SLOW_CONSTELLATION_PREP_PREF_NAME: &str = "p3a.logs_constellation_prep_slow";
/// يقابل `kExpressConstellationPrepPrefName`.
pub const K_EXPRESS_CONSTELLATION_PREP_PREF_NAME: &str = "p3a.logs_constellation_prep_express";

// Rotation scheduler preference names

/// يقابل `kLastSlowJsonRotationTimeStampPref` // DEPRECATED
pub const K_LAST_SLOW_JSON_ROTATION_TIME_STAMP_PREF: &str = "p3a.last_slow_rotation_timestamp";
/// يقابل `kLastTypicalJsonRotationTimeStampPref` // DEPRECATED
pub const K_LAST_TYPICAL_JSON_ROTATION_TIME_STAMP_PREF: &str = "p3a.last_rotation_timestamp";
/// يقابل `kLastExpressJsonRotationTimeStampPref` // DEPRECATED
pub const K_LAST_EXPRESS_JSON_ROTATION_TIME_STAMP_PREF: &str =
    "p3a.last_express_rotation_timestamp";
/// يقابل `kLastTypicalConstellationRotationTimeStampPref`.
pub const K_LAST_TYPICAL_CONSTELLATION_ROTATION_TIME_STAMP_PREF: &str =
    "p3a.last_constellation_rotation_timestamp";
/// يقابل `kLastSlowConstellationRotationTimeStampPref`.
pub const K_LAST_SLOW_CONSTELLATION_ROTATION_TIME_STAMP_PREF: &str =
    "p3a.last_slow_constellation_rotation_timestamp";
/// يقابل `kLastExpressConstellationRotationTimeStampPref`.
pub const K_LAST_EXPRESS_CONSTELLATION_ROTATION_TIME_STAMP_PREF: &str =
    "p3a.last_express_constellation_rotation_timestamp";

// P3A service preference names

/// يقابل `kCustomAttributesDictPref`.
pub const K_CUSTOM_ATTRIBUTES_DICT_PREF: &str = "p3a.custom_attributes";
/// يقابل `kDynamicMetricsDictPref`.
pub const K_DYNAMIC_METRICS_DICT_PREF: &str = "p3a.dynamic_metrics";

// Star randomness meta preference names

/// يقابل `kApprovedCertFPPrefName`.
pub const K_APPROVED_CERT_FP_PREF_NAME: &str = "brave.p3a.approved_cert_fp";
/// يقابل `kRandomnessMetaDictPrefName`.
pub const K_RANDOMNESS_META_DICT_PREF_NAME: &str = "brave.p3a.randomness_meta";

// Constellation log store preference names

/// يقابل `kTypicalConstellationLogsPrefName`.
pub const K_TYPICAL_CONSTELLATION_LOGS_PREF_NAME: &str = "p3a.constellation_logs";
/// يقابل `kSlowConstellationLogsPrefName`.
pub const K_SLOW_CONSTELLATION_LOGS_PREF_NAME: &str = "p3a.constellation_logs_slow";
/// يقابل `kExpressV2ConstellationLogsPrefName`.
pub const K_EXPRESS_V2_CONSTELLATION_LOGS_PREF_NAME: &str = "p3a.constellation_logs_express_v2";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_in_original_order() {
        assert_eq!(
            [
                K_P3A_ENABLED,
                K_P3A_NOTICE_ACKNOWLEDGED,
                K_ACTIVATION_DATES_DICT_PREF,
                K_TYPICAL_JSON_LOG_PREF_NAME,
                K_SLOW_JSON_LOG_PREF_NAME,
                K_EXPRESS_JSON_LOG_PREF_NAME,
                K_TYPICAL_CONSTELLATION_PREP_PREF_NAME,
                K_SLOW_CONSTELLATION_PREP_PREF_NAME,
                K_EXPRESS_CONSTELLATION_PREP_PREF_NAME,
                K_LAST_SLOW_JSON_ROTATION_TIME_STAMP_PREF,
                K_LAST_TYPICAL_JSON_ROTATION_TIME_STAMP_PREF,
                K_LAST_EXPRESS_JSON_ROTATION_TIME_STAMP_PREF,
                K_LAST_TYPICAL_CONSTELLATION_ROTATION_TIME_STAMP_PREF,
                K_LAST_SLOW_CONSTELLATION_ROTATION_TIME_STAMP_PREF,
                K_LAST_EXPRESS_CONSTELLATION_ROTATION_TIME_STAMP_PREF,
                K_CUSTOM_ATTRIBUTES_DICT_PREF,
                K_DYNAMIC_METRICS_DICT_PREF,
                K_APPROVED_CERT_FP_PREF_NAME,
                K_RANDOMNESS_META_DICT_PREF_NAME,
                K_TYPICAL_CONSTELLATION_LOGS_PREF_NAME,
                K_SLOW_CONSTELLATION_LOGS_PREF_NAME,
                K_EXPRESS_V2_CONSTELLATION_LOGS_PREF_NAME,
            ],
            [
                "brave.p3a.enabled",
                "brave.p3a.notice_acknowledged",
                "p3a.activation_dates",
                "p3a.logs",
                "p3a.logs_slow",
                "p3a.logs_express",
                "p3a.logs_constellation_prep",
                "p3a.logs_constellation_prep_slow",
                "p3a.logs_constellation_prep_express",
                "p3a.last_slow_rotation_timestamp",
                "p3a.last_rotation_timestamp",
                "p3a.last_express_rotation_timestamp",
                "p3a.last_constellation_rotation_timestamp",
                "p3a.last_slow_constellation_rotation_timestamp",
                "p3a.last_express_constellation_rotation_timestamp",
                "p3a.custom_attributes",
                "p3a.dynamic_metrics",
                "brave.p3a.approved_cert_fp",
                "brave.p3a.randomness_meta",
                "p3a.constellation_logs",
                "p3a.constellation_logs_slow",
                "p3a.constellation_logs_express_v2",
            ]
        );
    }
}
