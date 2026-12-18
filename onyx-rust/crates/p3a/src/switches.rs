/* Copyright (c) 2019 The Brave Authors. All rights reserved.
 * Copyright (c) 2020 The Brave Authors. All rights reserved.
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this file,
 * You can obtain one at https://mozilla.org/MPL/2.0/. */

//! مفاتيح سطر الأوامر الخاصة بـP3A وBrave Stats — ترجمة
//! حرفية إلى Rust من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفان بترتيب الأصل وقيمهما وتعليقاتهما حرفيًا:
//! - `components/p3a/switches.h` (namespace
//!   `p3a::switches`)
//! - `browser/brave_stats/switches.h` (namespace
//!   `brave_stats::switches`، آخر ثابت أسفل الملف)
//!
//! لا اختبار أصلي مباشر لهذين الملفين في اللقطة؛
//! اختبارات أسفل الملف من عندنا على القيم والترتيب.

/// Interval between sending two values.
/// يقابل `p3a::switches::kP3AUploadIntervalSeconds`.
pub const K_P3A_UPLOAD_INTERVAL_SECONDS: &str = "p3a-upload-interval-seconds";

/// Avoid upload interval randomization.
/// يقابل `p3a::switches::kP3ADoNotRandomizeUploadInterval`.
pub const K_P3A_DO_NOT_RANDOMIZE_UPLOAD_INTERVAL: &str = "p3a-do-not-randomize-upload-interval";

/// Interval between restarting the uploading process for all gathered values.
/// يقابل `p3a::switches::kP3ATypicalRotationIntervalSeconds`.
pub const K_P3A_TYPICAL_ROTATION_INTERVAL_SECONDS: &str = "p3a-rotation-interval-seconds";

/// Interval between restarting the uploading process for all gathered values.
/// يقابل `p3a::switches::kP3AExpressRotationIntervalSeconds`.
pub const K_P3A_EXPRESS_ROTATION_INTERVAL_SECONDS: &str = "p3a-express-rotation-interval-seconds";

/// Interval between restarting the uploading process for all gathered values.
/// يقابل `p3a::switches::kP3ASlowRotationIntervalSeconds`.
pub const K_P3A_SLOW_ROTATION_INTERVAL_SECONDS: &str = "p3a-slow-rotation-interval-seconds";

/// For specifying a fake STAR epoch, for the purpose of
/// triggering the transmission of encrypted measurements before they are
/// due to be sent, for testing purposes.
/// يقابل `p3a::switches::kP3AFakeTypicalStarEpoch`.
pub const K_P3A_FAKE_TYPICAL_STAR_EPOCH: &str = "p3a-fake-typical-star-epoch";
/// يقابل `p3a::switches::kP3AFakeSlowStarEpoch`.
pub const K_P3A_FAKE_SLOW_STAR_EPOCH: &str = "p3a-fake-slow-star-epoch";
/// يقابل `p3a::switches::kP3AFakeExpressStarEpoch`.
pub const K_P3A_FAKE_EXPRESS_STAR_EPOCH: &str = "p3a-fake-express-star-epoch";

/// P3A cloud backend URL. These switches are used for testing/debugging,
/// i.e. with localhost services
/// يقابل `p3a::switches::kP3AJsonUploadUrl`.
pub const K_P3A_JSON_UPLOAD_URL: &str = "p3a-json-upload-url";
/// يقابل `p3a::switches::kP3ACreativeUploadUrl`.
pub const K_P3A_CREATIVE_UPLOAD_URL: &str = "p3a-creative-upload-url";
/// يقابل `p3a::switches::kP3AConstellationUploadHost`.
pub const K_P3A_CONSTELLATION_UPLOAD_HOST: &str = "p3a-constellation-upload-host";

/// يقابل `p3a::switches::kP3ADisableStarAttestation`.
pub const K_P3A_DISABLE_STAR_ATTESTATION: &str = "p3a-disable-star-attestation";
/// Do not try to resent values even if a cloud returned an HTTP error, just
/// continue the normal process.
/// يقابل `p3a::switches::kP3AIgnoreServerErrors`.
pub const K_P3A_IGNORE_SERVER_ERRORS: &str = "p3a-ignore-server-errors";

/// يقابل `p3a::switches::kP3AStarRandomnessHost`.
pub const K_P3A_STAR_RANDOMNESS_HOST: &str = "p3a-star-randomness-host";

/// Allows setting the usage server to a custom host. Useful both for manual
/// testing against staging and for browser tests.
/// يقابل `brave_stats::switches::kBraveStatsUpdaterServer`.
pub const K_BRAVE_STATS_UPDATER_SERVER: &str = "brave-stats-updater-server";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_in_original_order() {
        assert_eq!(
            [
                K_P3A_UPLOAD_INTERVAL_SECONDS,
                K_P3A_DO_NOT_RANDOMIZE_UPLOAD_INTERVAL,
                K_P3A_TYPICAL_ROTATION_INTERVAL_SECONDS,
                K_P3A_EXPRESS_ROTATION_INTERVAL_SECONDS,
                K_P3A_SLOW_ROTATION_INTERVAL_SECONDS,
                K_P3A_FAKE_TYPICAL_STAR_EPOCH,
                K_P3A_FAKE_SLOW_STAR_EPOCH,
                K_P3A_FAKE_EXPRESS_STAR_EPOCH,
                K_P3A_JSON_UPLOAD_URL,
                K_P3A_CREATIVE_UPLOAD_URL,
                K_P3A_CONSTELLATION_UPLOAD_HOST,
                K_P3A_DISABLE_STAR_ATTESTATION,
                K_P3A_IGNORE_SERVER_ERRORS,
                K_P3A_STAR_RANDOMNESS_HOST,
                K_BRAVE_STATS_UPDATER_SERVER,
            ],
            [
                "p3a-upload-interval-seconds",
                "p3a-do-not-randomize-upload-interval",
                "p3a-rotation-interval-seconds",
                "p3a-express-rotation-interval-seconds",
                "p3a-slow-rotation-interval-seconds",
                "p3a-fake-typical-star-epoch",
                "p3a-fake-slow-star-epoch",
                "p3a-fake-express-star-epoch",
                "p3a-json-upload-url",
                "p3a-creative-upload-url",
                "p3a-constellation-upload-host",
                "p3a-disable-star-attestation",
                "p3a-ignore-server-errors",
                "p3a-star-randomness-host",
                "brave-stats-updater-server",
            ]
        );
    }
}
