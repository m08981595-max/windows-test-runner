/* Copyright (c) 2025 The Brave Authors. All rights reserved.
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this file,
 * You can obtain one at https://mozilla.org/MPL/2.0/. */

//! ثوابت خدمة Brave Account الزمنية — ترجمة حرفية إلى
//! Rust من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملف:
//! `components/brave_account/brave_account_service_constants.h`.
//! الثوابت الأربعة بترتيب الأصل وقيمها وتعليقاتها حرفيًا.
//!
//! لا اختبار أصلي لهذه الوحدة في اللقطة؛ اختبار أسفل
//! الملف من عندنا على القيم كما هي.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `base::TimeDelta` (Chromium `base/time/time.h`، ليست
//!   في اللقطة) يقابله `std::time::Duration` بنفس المدد:
//!   `base::Minutes(2)` و`base::Seconds(10)` و
//!   `base::Seconds(15)` و`base::Days(6) -
//!   base::Minutes(10)`. الخدمة التي تستهلكها (المؤقتات
//!   والاستطلاع) لم تُترجم بعد.

use std::time::Duration;

/// يقابل `kAuthValidatePollInterval = base::Minutes(2)`.
pub const K_AUTH_VALIDATE_POLL_INTERVAL: Duration = Duration::from_secs(2 * 60);

/// يقابل `kVerifyResendTimeout = base::Seconds(10)`.
pub const K_VERIFY_RESEND_TIMEOUT: Duration = Duration::from_secs(10);

// If a polling request (AuthValidate) doesn't complete within
// this interval, it will be canceled and retried to prevent hung requests from
// stopping the periodic polling indefinitely.
/// يقابل `kWatchdogInterval = base::Seconds(15)`.
pub const K_WATCHDOG_INTERVAL: Duration = Duration::from_secs(15);

// Service tokens are valid for 6 days.
// Use a threshold that ensures we always return a service token
// with at least 10 minutes remaining.
/// يقابل `kServiceTokenMaxAge = base::Days(6) -
/// base::Minutes(10)`.
pub const K_SERVICE_TOKEN_MAX_AGE: Duration = Duration::from_secs(6 * 24 * 60 * 60 - 10 * 60);

#[cfg(test)]
mod tests {
    use super::*;

    /// لا اختبار أصلي؛ اختبارنا على القيم بترتيب الأصل.
    #[test]
    fn service_constant_values_in_order() {
        assert_eq!(K_AUTH_VALIDATE_POLL_INTERVAL, Duration::from_secs(120));
        assert_eq!(K_VERIFY_RESEND_TIMEOUT, Duration::from_secs(10));
        assert_eq!(K_WATCHDOG_INTERVAL, Duration::from_secs(15));
        assert_eq!(
            K_SERVICE_TOKEN_MAX_AGE,
            Duration::from_secs(6 * 24 * 60 * 60 - 600)
        );
    }
}
