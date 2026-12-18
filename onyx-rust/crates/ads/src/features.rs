// Copyright (c) 2023 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Features خاصة بـAds — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1).
//! في الأصل لا ملف `features` واحد؛ كل feature في موضعه،
//! وجُمعت هنا بترتيب مساراتها مع بقاء كل قسم منسوبًا
//! لملفيه:
//! - `components/brave_ads/core/public/ad_units/new_tab_page_ad/new_tab_page_ad_feature.h`
//!     + `components/brave_ads/core/internal/ad_units/new_tab_page_ad/new_tab_page_ad_feature.cc`
//! - `components/brave_ads/core/public/ad_units/notification_ad/notification_ad_feature.h`
//!     + `components/brave_ads/core/internal/ad_units/notification_ad/notification_ad_feature.cc`
//!     + `components/brave_ads/core/public/ad_units/notification_ad/notification_ad_constants.h`
//!       (مفاتيح JSON العشرة وثابتا المنصة اللذان تعتمد عليهما
//!       افتراضيات البارامترات)
//! - `components/brave_ads/core/public/ads_internals/ads_internals_verbose_mode_feature.h`
//!     + `components/brave_ads/core/internal/ads_internals/ads_internals_verbose_mode_feature.cc`
//!       (حقوق هذا الملف 2026 في الأصل)
//! - `components/brave_ads/core/public/history/ad_history_feature.h`
//!     + `components/brave_ads/core/internal/history/ad_history_feature.cc`
//! - `components/brave_ads/core/public/user_attention/user_idle_detection/user_idle_detection_feature.h`
//!     + `components/brave_ads/core/internal/user_attention/user_idle_detection/user_idle_detection_feature.cc`
//!
//! لا اختبار أصلي لهذه الوحدات في اللقطة؛ اختبارات أسفل
//! الملف من عندنا على الافتراضيات وشروط المنصات كما هي.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `base::FeatureList` و`BASE_FEATURE` و`base::FeatureParam`
//!   (Chromium، ليست في اللقطة): القيم الحالية (field
//!   trials وتجاوزات سطر الأوامر) لا تُقرأ هنا؛ المترجم هو
//!   التعريفات وافتراضياتها وأسماء بارامتراتها الصريحة
//!   فقط، والقيمة الحالية تصل كمدخل عند حد الربط.
//! - الـfeatures الخمسة كلها معرّفة بصيغة `BASE_FEATURE`
//!   ذات الوسيطين، فأسماؤها النصية يولّدها ماكرو Chromium
//!   غير الموجود في اللقطة؛ لا تُخترع هنا (أسماء
//!   البارامترات الصريحة منقولة حرفيًا).
//! - شروط الأصل وقت الترجمة (`BUILDFLAG(IS_ANDROID)` و
//!   `IS_IOS`) ممثلة بمدخل [`Platform`] حتى تُختبر كل
//!   الفروع على أي مضيف؛ على بناء فعلي يمرر حد الربط
//!   منصة البناء الحقيقية.
//! - `base::TimeDelta` ممثلة بـ`std::time::Duration`
//!   بقيمتها الزمنية نفسها (`Minutes(1)` = 60 ثانية
//!   وهكذا)؛ دقة التمثيل الداخلي في Chromium خارج اللقطة.

use std::time::Duration;

/// المنصة بقدر ما تميزها شروط هذه الوحدة ووحدة `ads_util`:
/// Android وiOS وغيرهما. بقية المنصات لا يميزها أي شرط
/// في الوحدتين، فجمعها في `Other` مطابق سلوكيًا لا تقريب.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Platform {
    Android,
    Ios,
    Other,
}

impl Platform {
    pub const fn is_android(self) -> bool {
        matches!(self, Platform::Android)
    }
    pub const fn is_ios(self) -> bool {
        matches!(self, Platform::Ios)
    }
}

// --- kNewTabPageAdFeature (FEATURE_ENABLED_BY_DEFAULT) ---

/// افتراضي `kNewTabPageAdFeature` في الأصل.
pub const NEW_TAB_PAGE_AD_FEATURE_ENABLED_BY_DEFAULT: bool = true;

// Set to 0 to never cap.
/// `kMaximumNewTabPageAdsPerHour` — اسم البارامتر.
pub const MAXIMUM_NEW_TAB_PAGE_ADS_PER_HOUR_PARAM: &str = "maximum_ads_per_hour";
/// `kMaximumNewTabPageAdsPerHour` — الافتراضي (`size_t`).
pub const MAXIMUM_NEW_TAB_PAGE_ADS_PER_HOUR_DEFAULT: usize = 4;

// Set to 0 to never cap.
/// `kMaximumNewTabPageAdsPerDay` — اسم البارامتر.
pub const MAXIMUM_NEW_TAB_PAGE_ADS_PER_DAY_PARAM: &str = "maximum_ads_per_day";
/// `kMaximumNewTabPageAdsPerDay` — الافتراضي (`size_t`).
pub const MAXIMUM_NEW_TAB_PAGE_ADS_PER_DAY_DEFAULT: usize = 20;

// Set to 0 to never cap.
/// `kNewTabPageAdMinimumWaitTime` — اسم البارامتر.
pub const NEW_TAB_PAGE_AD_MINIMUM_WAIT_TIME_PARAM: &str = "minimum_wait_time";
/// `kNewTabPageAdMinimumWaitTime` — الافتراضي
/// `base::Minutes(1)`.
pub const NEW_TAB_PAGE_AD_MINIMUM_WAIT_TIME_DEFAULT: Duration = Duration::from_secs(60);

// --- notification_ad_constants.h ---

/// `kNotificationAdTypeKey`
pub const NOTIFICATION_AD_TYPE_KEY: &str = "type";
/// `kNotificationAdPlacementIdKey`
pub const NOTIFICATION_AD_PLACEMENT_ID_KEY: &str = "uuid";
/// `kNotificationAdCreativeInstanceIdKey`
pub const NOTIFICATION_AD_CREATIVE_INSTANCE_ID_KEY: &str = "creative_instance_id";
/// `kNotificationAdCreativeSetIdKey`
pub const NOTIFICATION_AD_CREATIVE_SET_ID_KEY: &str = "creative_set_id";
/// `kNotificationAdCampaignIdKey`
pub const NOTIFICATION_AD_CAMPAIGN_ID_KEY: &str = "campaign_id";
/// `kNotificationAdAdvertiserIdKey`
pub const NOTIFICATION_AD_ADVERTISER_ID_KEY: &str = "advertiser_id";
/// `kNotificationAdSegmentKey`
pub const NOTIFICATION_AD_SEGMENT_KEY: &str = "segment";
/// `kNotificationAdTitleKey`
pub const NOTIFICATION_AD_TITLE_KEY: &str = "title";
/// `kNotificationAdBodyKey`
pub const NOTIFICATION_AD_BODY_KEY: &str = "body";
/// `kNotificationAdTargetUrlKey`
pub const NOTIFICATION_AD_TARGET_URL_KEY: &str = "target_url";

/// `kDefaultBraveRewardsNotificationAdsPerHour`
/// (`int64_t` في الأصل): 10 في غير iOS و2 في iOS.
/// تعليق الأصل: Brave Ads per hour are user configurable
/// within the brave://rewards ads UI.
pub const fn default_brave_rewards_notification_ads_per_hour(platform: Platform) -> i64 {
    if platform.is_ios() {
        2
    } else {
        10
    }
}

/// `kDefaultNotificationAdTimeout`: دقيقتان في غير
/// Android/iOS و30 ثانية فيهما. تعليق الأصل: Default ad
/// notification timeout in seconds.
pub const fn default_notification_ad_timeout(platform: Platform) -> Duration {
    if platform.is_android() || platform.is_ios() {
        Duration::from_secs(30)
    } else {
        Duration::from_secs(2 * 60)
    }
}

// --- kNotificationAdFeature (FEATURE_ENABLED_BY_DEFAULT) ---

/// افتراضي `kNotificationAdFeature` في الأصل.
pub const NOTIFICATION_AD_FEATURE_ENABLED_BY_DEFAULT: bool = true;

// Ad notification timeout in seconds. Set to 0 to never time out
/// `kNotificationAdTimeout` — اسم البارامتر.
pub const NOTIFICATION_AD_TIMEOUT_PARAM: &str = "notification_ad_timeout";
/// `kNotificationAdTimeout` — الافتراضي
/// `kDefaultNotificationAdTimeout` بحسب المنصة.
pub const fn notification_ad_timeout_default(platform: Platform) -> Duration {
    default_notification_ad_timeout(platform)
}

/// `kDefaultNotificationAdsPerHour` — اسم البارامتر.
pub const DEFAULT_NOTIFICATION_ADS_PER_HOUR_PARAM: &str = "default_ads_per_hour";
/// `kDefaultNotificationAdsPerHour` — الافتراضي
/// `kDefaultBraveRewardsNotificationAdsPerHour` بحسب
/// المنصة. البارامتر `int` في الأصل والثابت المغذي
/// `int64_t`؛ نوع الافتراضي هنا `i32` كما نوع البارامتر
/// الأصلي، والقيمتان 10 و2 كما هما بلا تغيير.
pub const fn default_notification_ads_per_hour_default(platform: Platform) -> i32 {
    default_brave_rewards_notification_ads_per_hour(platform) as i32
}

// Set to 0 to never cap.
/// `kMaximumNotificationAdsPerDay` — اسم البارامتر.
pub const MAXIMUM_NOTIFICATION_ADS_PER_DAY_PARAM: &str = "maximum_ads_per_day";
/// `kMaximumNotificationAdsPerDay` — الافتراضي (`size_t`).
pub const MAXIMUM_NOTIFICATION_ADS_PER_DAY_DEFAULT: usize = 100;

// --- kAdsInternalsVerboseModeFeature
//     (FEATURE_DISABLED_BY_DEFAULT) ---

// Enables additional low-level debugging UI on brave://ads-internals.
// Off by default since it exposes ad-serving internals that are only useful for
// debugging.
/// افتراضي `kAdsInternalsVerboseModeFeature` في الأصل
/// (تعليقه أعلاه منقول كما هو)؛ لا بارامترات له.
pub const ADS_INTERNALS_VERBOSE_MODE_FEATURE_ENABLED_BY_DEFAULT: bool = false;

// --- kAdHistoryFeature (FEATURE_ENABLED_BY_DEFAULT) ---

/// افتراضي `kAdHistoryFeature` في الأصل.
pub const AD_HISTORY_FEATURE_ENABLED_BY_DEFAULT: bool = true;

/// `kAdHistoryRetentionPeriod` — اسم البارامتر.
pub const AD_HISTORY_RETENTION_PERIOD_PARAM: &str = "retention_period";
/// `kAdHistoryRetentionPeriod` — الافتراضي `base::Days(30)`.
pub const AD_HISTORY_RETENTION_PERIOD_DEFAULT: Duration = Duration::from_secs(30 * 24 * 60 * 60);

// --- kUserIdleDetectionFeature (FEATURE_ENABLED_BY_DEFAULT) ---

/// افتراضي `kUserIdleDetectionFeature` في الأصل.
pub const USER_IDLE_DETECTION_FEATURE_ENABLED_BY_DEFAULT: bool = true;

/// `kUserIdleDetectionThreshold` — اسم البارامتر.
pub const USER_IDLE_DETECTION_THRESHOLD_PARAM: &str = "idle_threshold";
/// `kUserIdleDetectionThreshold` — الافتراضي
/// `base::Seconds(5)`.
pub const USER_IDLE_DETECTION_THRESHOLD_DEFAULT: Duration = Duration::from_secs(5);

// Set to 0 for infinite idle time.
/// `kMaximumUserIdleDetectionTime` — اسم البارامتر.
pub const MAXIMUM_USER_IDLE_DETECTION_TIME_PARAM: &str = "maximum_idle_time";
/// `kMaximumUserIdleDetectionTime` — الافتراضي
/// `base::Seconds(0)`.
pub const MAXIMUM_USER_IDLE_DETECTION_TIME_DEFAULT: Duration = Duration::from_secs(0);

/// `kShouldDetectScreenWasLocked` — اسم البارامتر.
pub const SHOULD_DETECT_SCREEN_WAS_LOCKED_PARAM: &str = "should_detect_screen_was_locked";
/// `kShouldDetectScreenWasLocked` — الافتراضي.
pub const SHOULD_DETECT_SCREEN_WAS_LOCKED_DEFAULT: bool = false;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn feature_defaults_match_original() {
        const { assert!(NEW_TAB_PAGE_AD_FEATURE_ENABLED_BY_DEFAULT) };
        const { assert!(NOTIFICATION_AD_FEATURE_ENABLED_BY_DEFAULT) };
        const { assert!(!ADS_INTERNALS_VERBOSE_MODE_FEATURE_ENABLED_BY_DEFAULT) };
        const { assert!(AD_HISTORY_FEATURE_ENABLED_BY_DEFAULT) };
        const { assert!(USER_IDLE_DETECTION_FEATURE_ENABLED_BY_DEFAULT) };
    }

    #[test]
    fn new_tab_page_ad_params_match_original() {
        assert_eq!(
            MAXIMUM_NEW_TAB_PAGE_ADS_PER_HOUR_PARAM,
            "maximum_ads_per_hour"
        );
        assert_eq!(MAXIMUM_NEW_TAB_PAGE_ADS_PER_HOUR_DEFAULT, 4);
        assert_eq!(
            MAXIMUM_NEW_TAB_PAGE_ADS_PER_DAY_PARAM,
            "maximum_ads_per_day"
        );
        assert_eq!(MAXIMUM_NEW_TAB_PAGE_ADS_PER_DAY_DEFAULT, 20);
        assert_eq!(NEW_TAB_PAGE_AD_MINIMUM_WAIT_TIME_PARAM, "minimum_wait_time");
        assert_eq!(
            NEW_TAB_PAGE_AD_MINIMUM_WAIT_TIME_DEFAULT,
            Duration::from_secs(60)
        );
    }

    #[test]
    fn notification_ad_keys_in_original_order() {
        let keys = [
            NOTIFICATION_AD_TYPE_KEY,
            NOTIFICATION_AD_PLACEMENT_ID_KEY,
            NOTIFICATION_AD_CREATIVE_INSTANCE_ID_KEY,
            NOTIFICATION_AD_CREATIVE_SET_ID_KEY,
            NOTIFICATION_AD_CAMPAIGN_ID_KEY,
            NOTIFICATION_AD_ADVERTISER_ID_KEY,
            NOTIFICATION_AD_SEGMENT_KEY,
            NOTIFICATION_AD_TITLE_KEY,
            NOTIFICATION_AD_BODY_KEY,
            NOTIFICATION_AD_TARGET_URL_KEY,
        ];
        assert_eq!(
            keys,
            [
                "type",
                "uuid",
                "creative_instance_id",
                "creative_set_id",
                "campaign_id",
                "advertiser_id",
                "segment",
                "title",
                "body",
                "target_url"
            ]
        );
    }

    #[test]
    fn notification_ads_per_hour_platform_branches() {
        // `!IS_IOS` يعني 10، وiOS يعني 2 — Android مع غير
        // iOS في هذا الثابت تحديدًا.
        assert_eq!(
            default_brave_rewards_notification_ads_per_hour(Platform::Other),
            10
        );
        assert_eq!(
            default_brave_rewards_notification_ads_per_hour(Platform::Android),
            10
        );
        assert_eq!(
            default_brave_rewards_notification_ads_per_hour(Platform::Ios),
            2
        );
        assert_eq!(
            DEFAULT_NOTIFICATION_ADS_PER_HOUR_PARAM,
            "default_ads_per_hour"
        );
        // نوع افتراضي البارامتر `int` في الأصل لا `int64_t`
        // الثابت المغذي.
        let default: i32 = default_notification_ads_per_hour_default(Platform::Other);
        assert_eq!(default, 10);
        assert_eq!(
            default_notification_ads_per_hour_default(Platform::Android),
            10
        );
        assert_eq!(default_notification_ads_per_hour_default(Platform::Ios), 2);
    }

    #[test]
    fn notification_ad_timeout_platform_branches() {
        assert_eq!(
            default_notification_ad_timeout(Platform::Other),
            Duration::from_secs(120)
        );
        assert_eq!(
            default_notification_ad_timeout(Platform::Android),
            Duration::from_secs(30)
        );
        assert_eq!(
            default_notification_ad_timeout(Platform::Ios),
            Duration::from_secs(30)
        );
        assert_eq!(NOTIFICATION_AD_TIMEOUT_PARAM, "notification_ad_timeout");
        assert_eq!(
            notification_ad_timeout_default(Platform::Other),
            Duration::from_secs(120)
        );
        assert_eq!(
            MAXIMUM_NOTIFICATION_ADS_PER_DAY_PARAM,
            "maximum_ads_per_day"
        );
        assert_eq!(MAXIMUM_NOTIFICATION_ADS_PER_DAY_DEFAULT, 100);
    }

    #[test]
    fn ad_history_and_idle_params_match_original() {
        assert_eq!(AD_HISTORY_RETENTION_PERIOD_PARAM, "retention_period");
        assert_eq!(
            AD_HISTORY_RETENTION_PERIOD_DEFAULT,
            Duration::from_secs(30 * 24 * 60 * 60)
        );
        assert_eq!(USER_IDLE_DETECTION_THRESHOLD_PARAM, "idle_threshold");
        assert_eq!(
            USER_IDLE_DETECTION_THRESHOLD_DEFAULT,
            Duration::from_secs(5)
        );
        assert_eq!(MAXIMUM_USER_IDLE_DETECTION_TIME_PARAM, "maximum_idle_time");
        assert_eq!(MAXIMUM_USER_IDLE_DETECTION_TIME_DEFAULT, Duration::ZERO);
        assert_eq!(
            SHOULD_DETECT_SCREEN_WAS_LOCKED_PARAM,
            "should_detect_screen_was_locked"
        );
        const { assert!(!SHOULD_DETECT_SCREEN_WAS_LOCKED_DEFAULT) };
    }
}
