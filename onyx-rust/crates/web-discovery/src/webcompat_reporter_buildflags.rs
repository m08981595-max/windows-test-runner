// Copyright (c) 2023 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! Buildflags خاصة بـWebCompat Reporter — ترجمة حرفية إلى
//! Rust من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1):
//! - `components/webcompat_reporter/buildflags/
//!   buildflags.gni` بتعريف `declare_args()` حرفيًا.
//!
//! لا اختبار أصلي لهذه الوحدة؛ اختبار أسفل الملف من
//! عندنا على القيمة.
//!
//! نقطة نهاية الإبلاغ خدمة بسيرفر ليست في السورس؛ الثابت
//! باقٍ حرفيًا والخدمة تحتاج مقابلًا عندنا ولا تُخترع
//! (عيب صريح في وثيقة الموجة). تجاوز القيمة وقت البناء
//! عبر `declare_args` عند حد الربط.

/// يقابل `webcompat_report_api_endpoint`.
pub const WEBCOMPAT_REPORT_API_ENDPOINT: &str = "https://webcompat.brave.com/1/webcompat";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn api_endpoint_literal() {
        assert_eq!(
            WEBCOMPAT_REPORT_API_ENDPOINT,
            "https://webcompat.brave.com/1/webcompat"
        );
    }
}
