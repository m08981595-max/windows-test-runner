// Copyright (c) 2019 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! أسماء prefs الخاصة بـAds — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملف:
//! - `components/brave_ads/core/public/prefs/pref_names.h`
//!   (الثوابت الـ30 كلها بترتيب الأصل وقيمها حرفيًا،
//!   بتعليقات تجميع الأصل؛ تحقق آلي بايتًا ببايت موثق في
//!   `docs/WAVE6-ADS-AR.md`. التسجيل نفسه في
//!   `public/prefs/pref_registry.h` وتنفيذه خارج وحدات هذه
//!   الموجة ولم يُترجم بعد — عيب مطابقة صريح.)
//!
//! تحذير الأصل منقول كما هو: الـprefs التي تحتاج مسحًا
//! تُسبق بـ`brave.brave_ads`، و`kSponsoredEnabled` هو
//! الاستثناء؛ يسجل اختيار مستخدم يجب أن يعيش بعد بيانات
//! Ads، فتستعيده `ClearAdsPrefs`.

// Ads prefs.
/// `kFirstRunAt`
pub const FIRST_RUN_AT: &str = "brave.brave_ads.first_run_at";

/// `kGracePeriod`
pub const GRACE_PERIOD: &str = "brave.brave_ads.grace_period";

/// `kDiagnosticId`
pub const DIAGNOSTIC_ID: &str = "brave.brave_ads.diagnostics.id";

/// `kNotificationsEnabled`
pub const NOTIFICATIONS_ENABLED: &str = "brave.brave_ads.notifications.enabled";
/// `kMaximumNotificationAdsPerHour`
pub const MAXIMUM_NOTIFICATION_ADS_PER_HOUR: &str = "brave.brave_ads.ads_per_hour";

/// `kSponsoredEnabled`
pub const SPONSORED_ENABLED: &str = "brave.brave_ads.sponsored.enabled";

/// `kShouldAllowSubdivisionTargeting`
pub const SHOULD_ALLOW_SUBDIVISION_TARGETING: &str =
    "brave.brave_ads.should_allow_ads_subdivision_targeting";
/// `kSubdivisionTargetingUserSelectedSubdivision`
pub const SUBDIVISION_TARGETING_USER_SELECTED_SUBDIVISION: &str =
    "brave.brave_ads.ads_subdivision_targeting_code";
/// `kSubdivisionTargetingAutoDetectedSubdivision`
pub const SUBDIVISION_TARGETING_AUTO_DETECTED_SUBDIVISION: &str =
    "brave.brave_ads.automatically_detected_ads_subdivision_targeting_code";

/// `kCatalogId`
pub const CATALOG_ID: &str = "brave.brave_ads.catalog_id";
/// `kCatalogVersion`
pub const CATALOG_VERSION: &str = "brave.brave_ads.catalog_version";
/// `kCatalogPing`
pub const CATALOG_PING: &str = "brave.brave_ads.catalog_ping";
/// `kCatalogLastUpdated`
pub const CATALOG_LAST_UPDATED: &str = "brave.brave_ads.catalog_last_updated";

/// `kOrderExtractionPatternsConfig`
pub const ORDER_EXTRACTION_PATTERNS_CONFIG: &str = "brave.brave_ads.conversions.config";

/// `kIssuerPing`
pub const ISSUER_PING: &str = "brave.brave_ads.issuer_ping";
/// `kIssuers`
pub const ISSUERS: &str = "brave.brave_ads.issuers";

/// `kNotificationAds`
pub const NOTIFICATION_ADS: &str = "brave.brave_ads.notification_ads";
/// `kServeAdAt`
pub const SERVE_AD_AT: &str = "brave.brave_ads.serve_ad_at";

/// `kNextPaymentTokenRedemptionAt`
pub const NEXT_PAYMENT_TOKEN_REDEMPTION_AT: &str =
    "brave.brave_ads.rewards.next_time_redemption_at";

/// `kAdReactions`
pub const AD_REACTIONS: &str = "brave.brave_ads.reactions.ads";
/// `kSegmentReactions`
pub const SEGMENT_REACTIONS: &str = "brave.brave_ads.reactions.segments";
/// `kSaveAds`
pub const SAVE_ADS: &str = "brave.brave_ads.reactions.saved_ads";
/// `kMarkedAsInappropriate`
pub const MARKED_AS_INAPPROPRIATE: &str = "brave.brave_ads.reactions.marked_as_inappropriate";

/// `kBrowserVersionNumber`
pub const BROWSER_VERSION_NUMBER: &str = "brave.brave_ads.browser_version_number";

// Ads service prefs.
/// `kShouldShowOnboardingNotification`
pub const SHOULD_SHOW_ONBOARDING_NOTIFICATION: &str =
    "brave.brave_ads.should_show_my_first_ad_notification";

// Brave stats prefs.
/// `kEnabledForLastProfile`
pub const ENABLED_FOR_LAST_PROFILE: &str = "brave.brave_ads.enabled_last_profile";
/// `kEverEnabledForAnyProfile`
pub const EVER_ENABLED_FOR_ANY_PROFILE: &str = "brave.brave_ads.ever_enabled_any_profile";

// OHTTP prefs.
/// `kObliviousHttpKeyConfig`
pub const OBLIVIOUS_HTTP_KEY_CONFIG: &str = "brave.brave_ads.ohttp.key_config.public_key";
/// `kObliviousHttpKeyConfigExpiresAt`
pub const OBLIVIOUS_HTTP_KEY_CONFIG_EXPIRES_AT: &str =
    "brave.brave_ads.ohttp.key_config.expires_at";

// We don't prefix `brave.brave_ads` to this pref path because we don't want
// them cleared if the user clears ads data or resets Brave Rewards.
/// `kShouldShowSearchResultAdClickedInfoBar` (تعليق الأصل
/// أعلاه منقول كما هو).
pub const SHOULD_SHOW_SEARCH_RESULT_AD_CLICKED_INFO_BAR: &str =
    "brave.search.search_result_ad.should_show_clicked_infobar";

#[cfg(test)]
mod tests {
    use super::*;

    /// كل الثوابت بترتيب الأصل؛ العدد والقيم يُتحقق منهما
    /// آليًا ضد الهيدر (انظر `docs/WAVE6-ADS-AR.md`)، وهنا
    /// تُثبَّت البادئة والاستثناء الموثقان في الأصل.
    const ALL: &[&str] = &[
        FIRST_RUN_AT,
        GRACE_PERIOD,
        DIAGNOSTIC_ID,
        NOTIFICATIONS_ENABLED,
        MAXIMUM_NOTIFICATION_ADS_PER_HOUR,
        SPONSORED_ENABLED,
        SHOULD_ALLOW_SUBDIVISION_TARGETING,
        SUBDIVISION_TARGETING_USER_SELECTED_SUBDIVISION,
        SUBDIVISION_TARGETING_AUTO_DETECTED_SUBDIVISION,
        CATALOG_ID,
        CATALOG_VERSION,
        CATALOG_PING,
        CATALOG_LAST_UPDATED,
        ORDER_EXTRACTION_PATTERNS_CONFIG,
        ISSUER_PING,
        ISSUERS,
        NOTIFICATION_ADS,
        SERVE_AD_AT,
        NEXT_PAYMENT_TOKEN_REDEMPTION_AT,
        AD_REACTIONS,
        SEGMENT_REACTIONS,
        SAVE_ADS,
        MARKED_AS_INAPPROPRIATE,
        BROWSER_VERSION_NUMBER,
        SHOULD_SHOW_ONBOARDING_NOTIFICATION,
        ENABLED_FOR_LAST_PROFILE,
        EVER_ENABLED_FOR_ANY_PROFILE,
        OBLIVIOUS_HTTP_KEY_CONFIG,
        OBLIVIOUS_HTTP_KEY_CONFIG_EXPIRES_AT,
        SHOULD_SHOW_SEARCH_RESULT_AD_CLICKED_INFO_BAR,
    ];

    #[test]
    fn thirty_prefs_in_original_order() {
        assert_eq!(ALL.len(), 30);
        assert_eq!(ALL[0], "brave.brave_ads.first_run_at");
        assert_eq!(
            ALL[29],
            "brave.search.search_result_ad.should_show_clicked_infobar"
        );
    }

    #[test]
    fn all_but_last_carry_brave_ads_prefix() {
        // قاعدة الأصل: المسح بالبادئة، والأخير وحده خارجها
        // قصدًا حتى لا يُمسح مع بيانات Ads.
        for name in &ALL[..29] {
            assert!(name.starts_with("brave.brave_ads."), "{name}");
        }
        assert!(!ALL[29].starts_with("brave.brave_ads."));
    }

    #[test]
    fn no_duplicate_pref_names() {
        for (i, a) in ALL.iter().enumerate() {
            for b in &ALL[i + 1..] {
                assert_ne!(a, b);
            }
        }
    }
}
