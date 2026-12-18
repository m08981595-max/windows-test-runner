/* Copyright (c) 2025 The Brave Authors. All rights reserved.
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this file,
 * You can obtain one at https://mozilla.org/MPL/2.0/. */

//! أسماء prefs الخاصة بـBrave Account — ترجمة حرفية إلى
//! Rust من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملف: `components/brave_account/pref_names.h`.
//! الثوابت كلها بترتيب الأصل وقيمها وتعليق مخطط الحالة
//! حرفيًا، ونطاقا `keys` و`state_kinds` وحدتان فرعيتان
//! كما في الأصل.
//!
//! لا اختبار أصلي لهذه الوحدة في اللقطة؛ اختبار أسفل
//! الملف من عندنا على القيم والترتيب كما هي.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - تسجيل الـpref وقراءته عند حدود `PrefService` في
//!   الوحدات المستدعية، لا هنا. القيم المخزنة (توكنات
//!   مشفرة وبريد) لا ينتجها هذا الملف؛ خدمة الحساب
//!   وسيرفرها لم يُترجما (انظر وثيقة الموجة).

// This preference stores the entire account state as a single dictionary,
// keyed by "kind" ("logged-out" or "logged-in"). All state transitions write
// the whole dictionary in one shot, so observers see one consistent state per
// notification.
//
// First launch, no Brave Account ever used — equivalent to logged-out:
// The "account" dict in Preferences doesn't exist.
//
// Registration in progress — logged-out, with verification:
// "account": {
//   "state": {
//     "kind": "logged-out",
//     "verification": {
//       "intent": 0,
//       "token": "..."
//     }
//   }
// },
//
// Email verified, or returning user logged in — logged-in,
// optionally including service tokens:
// "account": {
//   "state": {
//     "authentication_token": "...",
//     "email": "...",
//     "kind": "logged-in",
//     "service_tokens": {
//       "email-aliases": {
//         "last_fetched": "13422130435353472",
//         "service_token": "..."
//       }
//     }
//   }
// },
//
// Password change in progress — logged-in, with verification:
// "account": {
//   "state": {
//     "authentication_token": "...",
//     "email": "...",
//     "kind": "logged-in"
//     "verification": {
//       "intent": 0,
//       "token": "..."
//     }
//   }
// },
//
// Password change, email verified — logged-in, with verification carrying
// the verified email:
// "account": {
//   "state": {
//     "authentication_token": "...",
//     "email": "...",
//     "kind": "logged-in"
//     "verification": {
//       "intent": 0,
//       "token": "...",
//       "verified_email": "..."
//     }
//   }
// },
//
// Logged out — logged-out:
// "account": {
//   "state": {
//     "kind": "logged-out"
//   }
// },
//
// Password reset in progress — logged-out, with verification:
// "account": {
//   "state": {
//     "kind": "logged-out",
//     "verification": {
//       "intent": 1,
//       "token": "..."
//     }
//   }
// },
//
// Password reset, email verified — logged-out, with verification carrying
// the verified email:
// "account": {
//   "state": {
//     "kind": "logged-out",
//     "verification": {
//       "intent": 1,
//       "token": "...",
//       "verified_email": "..."
//     }
//   }
// },
/// يقابل `kBraveAccountState` في `brave_account::prefs`.
pub const K_BRAVE_ACCOUNT_STATE: &str = "brave.account.state";

/// يقابل نطاق `brave_account::prefs::keys`.
pub mod keys {
    // Top-level dictionary keys used within kBraveAccountState.
    /// يقابل `keys::kAuthenticationToken`.
    pub const K_AUTHENTICATION_TOKEN: &str = "authentication_token";
    /// يقابل `keys::kEmail`.
    pub const K_EMAIL: &str = "email";
    /// يقابل `keys::kKind`.
    pub const K_KIND: &str = "kind";
    /// يقابل `keys::kServiceTokens`.
    pub const K_SERVICE_TOKENS: &str = "service_tokens";
    /// يقابل `keys::kVerification`.
    pub const K_VERIFICATION: &str = "verification";

    // Dictionary keys used within the "verification" sub-dict of
    // kBraveAccountState.
    /// يقابل `keys::kVerificationIntent`.
    pub const K_VERIFICATION_INTENT: &str = "intent";
    /// يقابل `keys::kVerificationToken`.
    pub const K_VERIFICATION_TOKEN: &str = "token";
    /// يقابل `keys::kVerificationVerifiedEmail`.
    pub const K_VERIFICATION_VERIFIED_EMAIL: &str = "verified_email";

    // Dictionary keys used within entries of the "service_tokens" sub-dict of
    // kBraveAccountState.
    /// يقابل `keys::kLastFetched`.
    pub const K_LAST_FETCHED: &str = "last_fetched";
    /// يقابل `keys::kServiceToken`.
    pub const K_SERVICE_TOKEN: &str = "service_token";
}

/// يقابل نطاق `brave_account::prefs::state_kinds`.
pub mod state_kinds {
    // Values for the kKind field within kBraveAccountState.
    /// يقابل `state_kinds::kLoggedIn`.
    pub const K_LOGGED_IN: &str = "logged-in";
    /// يقابل `state_kinds::kLoggedOut`.
    pub const K_LOGGED_OUT: &str = "logged-out";
}

#[cfg(test)]
mod tests {
    use super::*;

    /// لا اختبار أصلي؛ اختبارنا على القيم كلها بترتيب
    /// الأصل.
    #[test]
    fn pref_name_values_in_order() {
        assert_eq!(K_BRAVE_ACCOUNT_STATE, "brave.account.state");
        assert_eq!(
            [
                keys::K_AUTHENTICATION_TOKEN,
                keys::K_EMAIL,
                keys::K_KIND,
                keys::K_SERVICE_TOKENS,
                keys::K_VERIFICATION,
                keys::K_VERIFICATION_INTENT,
                keys::K_VERIFICATION_TOKEN,
                keys::K_VERIFICATION_VERIFIED_EMAIL,
                keys::K_LAST_FETCHED,
                keys::K_SERVICE_TOKEN,
            ],
            [
                "authentication_token",
                "email",
                "kind",
                "service_tokens",
                "verification",
                "intent",
                "token",
                "verified_email",
                "last_fetched",
                "service_token",
            ]
        );
        assert_eq!(
            [state_kinds::K_LOGGED_IN, state_kinds::K_LOGGED_OUT],
            ["logged-in", "logged-out"]
        );
    }
}
