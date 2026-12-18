/* Copyright (c) 2024 The Brave Authors. All rights reserved.
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this file,
 * You can obtain one at https://mozilla.org/MPL/2.0/. */

//! أسماء prefs الخاصة بـWeb Discovery — ترجمة حرفية إلى
//! Rust من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1):
//! - `components/web_discovery/browser/pref_names.h`
//!   (namespace `web_discovery`) بقيمه وترتيبه وتعليقاته
//!   حرفيًا.
//!
//! لا اختبار أصلي مباشر لهذه الوحدة في اللقطة؛ اختبارات
//! أسفل الملف من عندنا على القيم والترتيب.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `base::StrongAlias<class QueuePrefNameTag, std::string_view>`
//!   (Chromium `base/types/strong_alias.h`، ليست في اللقطة)
//!   ممثل بـ[`RequestQueuePrefName`] newtype حول `&str`؛
//!   عمليات StrongAlias الكاملة عند حد الربط.
//! - تسجيل الـprefs وقراءتها عند حدود `PrefService` في
//!   الوحدات المستدعية، لا هنا.

/// يقابل `using RequestQueuePrefName =
/// base::StrongAlias<class QueuePrefNameTag, std::string_view>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct RequestQueuePrefName(pub &'static str);

impl RequestQueuePrefName {
    /// القيمة النصية كما في الأصل حرفيًا.
    pub const fn as_str(self) -> &'static str {
        self.0
    }
}

// Profile prefs

/// يقابل `kWebDiscoveryEnabled`.
pub const K_WEB_DISCOVERY_ENABLED: &str = "brave.web_discovery_enabled";

// The following pref values are used for generating
// anonymous signatures for user submissions.
// Since they are not used for encrypting sensitive data,
// they do not require secure storage.

/// يقابل `kCredentialRSAPrivateKey`.
pub const K_CREDENTIAL_RSA_PRIVATE_KEY: &str = "brave.web_discovery.rsa_priv_key";
/// يقابل `kAnonymousCredentialsDict`.
pub const K_ANONYMOUS_CREDENTIALS_DICT: &str = "brave.web_discovery.anon_creds";

/// يقابل `kScheduledDoubleFetches`.
pub const K_SCHEDULED_DOUBLE_FETCHES: RequestQueuePrefName =
    RequestQueuePrefName("brave.web_discovery.scheduled_double_fetches");
/// يقابل `kScheduledReports`.
pub const K_SCHEDULED_REPORTS: RequestQueuePrefName =
    RequestQueuePrefName("brave.web_discovery.scheduled_reports");
/// يقابل `kUsedBasenameCounts`.
pub const K_USED_BASENAME_COUNTS: &str = "brave.web_discovery.used_basename_counts";
/// يقابل `kPageCounts`.
pub const K_PAGE_COUNTS: &str = "brave.web_discovery.page_counts";

// Local state

// Stores the last retrieval time of patterns.json from the
// Web Discovery server, in order to schedule the next retrieval/update.

/// يقابل `kPatternsRetrievalTime`.
pub const K_PATTERNS_RETRIEVAL_TIME: &str = "brave.web_discovery.patterns_retrieval_time";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pref_names_in_original_order() {
        assert_eq!(
            [
                K_WEB_DISCOVERY_ENABLED,
                K_CREDENTIAL_RSA_PRIVATE_KEY,
                K_ANONYMOUS_CREDENTIALS_DICT,
                K_SCHEDULED_DOUBLE_FETCHES.as_str(),
                K_SCHEDULED_REPORTS.as_str(),
                K_USED_BASENAME_COUNTS,
                K_PAGE_COUNTS,
                K_PATTERNS_RETRIEVAL_TIME,
            ],
            [
                "brave.web_discovery_enabled",
                "brave.web_discovery.rsa_priv_key",
                "brave.web_discovery.anon_creds",
                "brave.web_discovery.scheduled_double_fetches",
                "brave.web_discovery.scheduled_reports",
                "brave.web_discovery.used_basename_counts",
                "brave.web_discovery.page_counts",
                "brave.web_discovery.patterns_retrieval_time",
            ]
        );
    }
}
