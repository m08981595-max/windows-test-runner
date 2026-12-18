// Copyright (c) 2019 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! أسماء prefs الخاصة بـRewards — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)، الملف:
//! - `components/brave_rewards/core/pref_names.h`
//!   (الثوابت الـ63 كلها بترتيب الأصل وقيمها حرفيًا، منها
//!   `kCurrentUserVersion` وقيمته `"2.5"` ليست اسم pref بل
//!   قيمة إصدار؛ التسجيل نفسه في `pref_registry.{h,cc}` خارج
//!   وحدات هذه الموجة ولم يُترجم بعد).
//!
//! علامة `DEPRECATED` في توثيق كل ثابت منقولة من تعليق الأصل
//! كما هي؛ الثوابت المهجورة باقية لأن الأصل يبقيها.

/// `kDisabledByPolicy`
/// Used to enable/disable Rewards via a policy.
pub const DISABLED_BY_POLICY: &str = "brave.rewards.disabled_by_policy";
/// `kUserVersion`
/// Stores the "Rewards version" in which the user's Rewards account was
/// created. This value is intended to be used to distinguish "legacy"
/// users when Rewards features are migrated. Note that if the user has
/// not yet created a Rewards account, this value will default to the
/// empty string.
pub const USER_VERSION: &str = "brave.rewards.user_version";
/// `kCurrentUserVersion`
pub const CURRENT_USER_VERSION: &str = "2.5";
/// `kHideButton` — DEPRECATED في الأصل.
pub const HIDE_BUTTON: &str = "brave.hide_brave_rewards_button";
/// `kShowButton` — DEPRECATED في الأصل.
pub const SHOW_BUTTON: &str = "brave.show_brave_rewards_button";
/// `kShowLocationBarButton`
pub const SHOW_LOCATION_BAR_BUTTON: &str =
    "brave.rewards.show_brave_rewards_button_in_location_bar";
/// `kEnabled`
pub const ENABLED: &str = "brave.rewards.enabled";
/// `kDeclaredGeo`
pub const DECLARED_GEO: &str = "brave.rewards.declared_geo";
/// `kNotifications`
pub const NOTIFICATIONS: &str = "brave.rewards.notifications";
/// `kNotificationTimerInterval`
pub const NOTIFICATION_TIMER_INTERVAL: &str = "brave.rewards.notification_timer_interval";
/// `kBackupNotificationInterval` — DEPRECATED في الأصل.
pub const BACKUP_NOTIFICATION_INTERVAL: &str = "brave.rewards.backup_notification_interval";
/// `kBackupSucceeded` — DEPRECATED في الأصل.
pub const BACKUP_SUCCEEDED: &str = "brave.rewards.backup_succeeded";
/// `kUserHasFunded` — DEPRECATED في الأصل.
pub const USER_HAS_FUNDED: &str = "brave.rewards.user_has_funded";
/// `kUserHasClaimedGrant` — DEPRECATED في الأصل.
pub const USER_HAS_CLAIMED_GRANT: &str = "brave.rewards.user_has_claimed_grant";
/// `kAddFundsNotification` — DEPRECATED في الأصل.
pub const ADD_FUNDS_NOTIFICATION: &str = "brave.rewards.add_funds_notification";
/// `kNotificationStartupDelay`
pub const NOTIFICATION_STARTUP_DELAY: &str = "brave.rewards.notification_startup_delay";
/// `kExternalWallets` — DEPRECATED في الأصل.
pub const EXTERNAL_WALLETS: &str = "brave.rewards.external_wallets";
// Defined in core (تعليق الأصل قبل هذا الثابت).
/// `kServerPublisherListStamp`
pub const SERVER_PUBLISHER_LIST_STAMP: &str = "brave.rewards.publisher_prefix_list_stamp";
/// `kUpholdAnonAddress` — DEPRECATED في الأصل.
pub const UPHOLD_ANON_ADDRESS: &str = "brave.rewards.uphold_anon_address";
/// `kBadgeText`
pub const BADGE_TEXT: &str = "brave.rewards.badge_text";
/// `kUseRewardsStagingServer`
pub const USE_REWARDS_STAGING_SERVER: &str = "brave.rewards.use_staging_server";
/// `kExternalWalletType`
pub const EXTERNAL_WALLET_TYPE: &str = "brave.rewards.external_wallet_type";
/// `kSelfCustodyAvailable`
pub const SELF_CUSTODY_AVAILABLE: &str = "brave.rewards.self_custody_available";
/// `kSelfCustodyInviteDismissed`
pub const SELF_CUSTODY_INVITE_DISMISSED: &str = "brave.rewards.self_custody_invite_dismissed";
/// `kP3APanelTriggerCount`
pub const P3A_PANEL_TRIGGER_COUNT: &str = "brave.rewards.p3a_panel_trigger_count";
/// `kP3AOfferClickCount`
pub const P3A_OFFER_CLICK_COUNT: &str = "brave.rewards.p3a_offer_click_count";
/// `kPromotionLastFetchStamp` — DEPRECATED في الأصل.
pub const PROMOTION_LAST_FETCH_STAMP: &str = "brave.rewards.promotion_last_fetch_stamp";
/// `kPromotionCorruptedMigrated` — DEPRECATED في الأصل.
pub const PROMOTION_CORRUPTED_MIGRATED: &str = "brave.rewards.promotion_corrupted_migrated2";
/// `kAnonTransferChecked`
pub const ANON_TRANSFER_CHECKED: &str = "brave.rewards.anon_transfer_checked";
/// `kVersion`
pub const VERSION: &str = "brave.rewards.version";
/// `kMinVisitTime`
pub const MIN_VISIT_TIME: &str = "brave.rewards.ac.min_visit_time";
/// `kMinVisits`
pub const MIN_VISITS: &str = "brave.rewards.ac.min_visits";
/// `kAllowNonVerified` — DEPRECATED في الأصل.
pub const ALLOW_NON_VERIFIED: &str = "brave.rewards.ac.allow_non_verified";
/// `kAllowVideoContribution` — DEPRECATED في الأصل.
pub const ALLOW_VIDEO_CONTRIBUTION: &str = "brave.rewards.ac.allow_video_contributions";
/// `kScoreA`
pub const SCORE_A: &str = "brave.rewards.ac.score.a";
/// `kScoreB`
pub const SCORE_B: &str = "brave.rewards.ac.score.b";
/// `kAutoContributeEnabled`
pub const AUTO_CONTRIBUTE_ENABLED: &str = "brave.rewards.ac.enabled";
/// `kAutoContributeAmount`
pub const AUTO_CONTRIBUTE_AMOUNT: &str = "brave.rewards.ac.amount";
/// `kNextReconcileStamp`
pub const NEXT_RECONCILE_STAMP: &str = "brave.rewards.ac.next_reconcile_stamp";
/// `kCreationStamp`
pub const CREATION_STAMP: &str = "brave.rewards.creation_stamp";
/// `kRecoverySeed` — DEPRECATED في الأصل.
pub const RECOVERY_SEED: &str = "brave.rewards.wallet.seed";
/// `kPaymentId` — DEPRECATED في الأصل.
pub const PAYMENT_ID: &str = "brave.rewards.wallet.payment_id";
/// `kInlineTipButtonsEnabled` — DEPRECATED في الأصل.
pub const INLINE_TIP_BUTTONS_ENABLED: &str = "brave.rewards.inline_tip_buttons_enabled";
/// `kInlineTipRedditEnabled` — DEPRECATED في الأصل.
pub const INLINE_TIP_REDDIT_ENABLED: &str = "brave.rewards.inline_tip.reddit";
/// `kInlineTipTwitterEnabled` — DEPRECATED في الأصل.
pub const INLINE_TIP_TWITTER_ENABLED: &str = "brave.rewards.inline_tip.twitter";
/// `kInlineTipGithubEnabled` — DEPRECATED في الأصل.
pub const INLINE_TIP_GITHUB_ENABLED: &str = "brave.rewards.inline_tip.github";
/// `kParameters`
pub const PARAMETERS: &str = "brave.rewards.parameters";
/// `kFetchOldBalance` — DEPRECATED في الأصل.
pub const FETCH_OLD_BALANCE: &str = "brave.rewards.fetch_old_balance";
/// `kEmptyBalanceChecked` — DEPRECATED في الأصل.
pub const EMPTY_BALANCE_CHECKED: &str = "brave.rewards.empty_balance_checked";
/// `kWalletBrave`
pub const WALLET_BRAVE: &str = "brave.rewards.wallets.brave";
/// `kWalletUphold`
pub const WALLET_UPHOLD: &str = "brave.rewards.wallets.uphold";
/// `kWalletBitflyer`
pub const WALLET_BITFLYER: &str = "brave.rewards.wallets.bitflyer";
/// `kWalletGemini`
pub const WALLET_GEMINI: &str = "brave.rewards.wallets.gemini";
/// `kWalletZebPay`
pub const WALLET_ZEB_PAY: &str = "brave.rewards.wallets.zebpay";
/// `kWalletSolana`
pub const WALLET_SOLANA: &str = "brave.rewards.wallets.solana";
/// `kWalletCreationEnvironment`
pub const WALLET_CREATION_ENVIRONMENT: &str = "brave.rewards.wallet_creation_environment";
/// `kTosVersion`
pub const TOS_VERSION: &str = "brave.rewards.tos_version";

/// `kRewardsPageViewCount`
pub const REWARDS_PAGE_VIEW_COUNT: &str = "brave.rewards.p3a_page_view_count";
/// `kRewardsDesktopPanelViewCount`
pub const REWARDS_DESKTOP_PANEL_VIEW_COUNT: &str = "brave.rewards.p3a_desktop_panel_view_count";
// deprecated p3a prefs (تعليق الأصل قبل هذا الثابت).
/// `kAdsWereDisabled`
pub const ADS_WERE_DISABLED: &str = "brave.brave_ads.were_disabled";
/// `kHasAdsP3AState`
pub const HAS_ADS_P3A_STATE: &str = "brave.brave_ads.has_p3a_state";
/// `kAdsEnabledTimeDelta`
pub const ADS_ENABLED_TIME_DELTA: &str = "brave.rewards.ads_enabled_time_delta";
/// `kAdsEnabledTimestamp`
pub const ADS_ENABLED_TIMESTAMP: &str = "brave.rewards.ads_enabled_timestamp";

#[cfg(test)]
mod tests {
    use super::*;

    /// الجدول الكامل بترتيب الأصل؛ أي حذف أو إعادة ترتيب أو
    /// تغيير قيمة يكسر هذا الاختبار.
    const ALL: &[&str] = &[
        DISABLED_BY_POLICY,
        USER_VERSION,
        CURRENT_USER_VERSION,
        HIDE_BUTTON,
        SHOW_BUTTON,
        SHOW_LOCATION_BAR_BUTTON,
        ENABLED,
        DECLARED_GEO,
        NOTIFICATIONS,
        NOTIFICATION_TIMER_INTERVAL,
        BACKUP_NOTIFICATION_INTERVAL,
        BACKUP_SUCCEEDED,
        USER_HAS_FUNDED,
        USER_HAS_CLAIMED_GRANT,
        ADD_FUNDS_NOTIFICATION,
        NOTIFICATION_STARTUP_DELAY,
        EXTERNAL_WALLETS,
        SERVER_PUBLISHER_LIST_STAMP,
        UPHOLD_ANON_ADDRESS,
        BADGE_TEXT,
        USE_REWARDS_STAGING_SERVER,
        EXTERNAL_WALLET_TYPE,
        SELF_CUSTODY_AVAILABLE,
        SELF_CUSTODY_INVITE_DISMISSED,
        P3A_PANEL_TRIGGER_COUNT,
        P3A_OFFER_CLICK_COUNT,
        PROMOTION_LAST_FETCH_STAMP,
        PROMOTION_CORRUPTED_MIGRATED,
        ANON_TRANSFER_CHECKED,
        VERSION,
        MIN_VISIT_TIME,
        MIN_VISITS,
        ALLOW_NON_VERIFIED,
        ALLOW_VIDEO_CONTRIBUTION,
        SCORE_A,
        SCORE_B,
        AUTO_CONTRIBUTE_ENABLED,
        AUTO_CONTRIBUTE_AMOUNT,
        NEXT_RECONCILE_STAMP,
        CREATION_STAMP,
        RECOVERY_SEED,
        PAYMENT_ID,
        INLINE_TIP_BUTTONS_ENABLED,
        INLINE_TIP_REDDIT_ENABLED,
        INLINE_TIP_TWITTER_ENABLED,
        INLINE_TIP_GITHUB_ENABLED,
        PARAMETERS,
        FETCH_OLD_BALANCE,
        EMPTY_BALANCE_CHECKED,
        WALLET_BRAVE,
        WALLET_UPHOLD,
        WALLET_BITFLYER,
        WALLET_GEMINI,
        WALLET_ZEB_PAY,
        WALLET_SOLANA,
        WALLET_CREATION_ENVIRONMENT,
        TOS_VERSION,
        REWARDS_PAGE_VIEW_COUNT,
        REWARDS_DESKTOP_PANEL_VIEW_COUNT,
        ADS_WERE_DISABLED,
        HAS_ADS_P3A_STATE,
        ADS_ENABLED_TIME_DELTA,
        ADS_ENABLED_TIMESTAMP,
    ];

    /// القيم الـ63 حرفيًا بترتيب `pref_names.h` (مراجعة
    /// مستقلة 2، عيب-45: الاختبار السابق لم يثبّت إلا أربع
    /// قيم رغم ادعاء تعليقه أن أي تغيير قيمة يكسره).
    const EXPECTED: &[&str] = &[
        "brave.rewards.disabled_by_policy",
        "brave.rewards.user_version",
        "2.5",
        "brave.hide_brave_rewards_button",
        "brave.show_brave_rewards_button",
        "brave.rewards.show_brave_rewards_button_in_location_bar",
        "brave.rewards.enabled",
        "brave.rewards.declared_geo",
        "brave.rewards.notifications",
        "brave.rewards.notification_timer_interval",
        "brave.rewards.backup_notification_interval",
        "brave.rewards.backup_succeeded",
        "brave.rewards.user_has_funded",
        "brave.rewards.user_has_claimed_grant",
        "brave.rewards.add_funds_notification",
        "brave.rewards.notification_startup_delay",
        "brave.rewards.external_wallets",
        "brave.rewards.publisher_prefix_list_stamp",
        "brave.rewards.uphold_anon_address",
        "brave.rewards.badge_text",
        "brave.rewards.use_staging_server",
        "brave.rewards.external_wallet_type",
        "brave.rewards.self_custody_available",
        "brave.rewards.self_custody_invite_dismissed",
        "brave.rewards.p3a_panel_trigger_count",
        "brave.rewards.p3a_offer_click_count",
        "brave.rewards.promotion_last_fetch_stamp",
        "brave.rewards.promotion_corrupted_migrated2",
        "brave.rewards.anon_transfer_checked",
        "brave.rewards.version",
        "brave.rewards.ac.min_visit_time",
        "brave.rewards.ac.min_visits",
        "brave.rewards.ac.allow_non_verified",
        "brave.rewards.ac.allow_video_contributions",
        "brave.rewards.ac.score.a",
        "brave.rewards.ac.score.b",
        "brave.rewards.ac.enabled",
        "brave.rewards.ac.amount",
        "brave.rewards.ac.next_reconcile_stamp",
        "brave.rewards.creation_stamp",
        "brave.rewards.wallet.seed",
        "brave.rewards.wallet.payment_id",
        "brave.rewards.inline_tip_buttons_enabled",
        "brave.rewards.inline_tip.reddit",
        "brave.rewards.inline_tip.twitter",
        "brave.rewards.inline_tip.github",
        "brave.rewards.parameters",
        "brave.rewards.fetch_old_balance",
        "brave.rewards.empty_balance_checked",
        "brave.rewards.wallets.brave",
        "brave.rewards.wallets.uphold",
        "brave.rewards.wallets.bitflyer",
        "brave.rewards.wallets.gemini",
        "brave.rewards.wallets.zebpay",
        "brave.rewards.wallets.solana",
        "brave.rewards.wallet_creation_environment",
        "brave.rewards.tos_version",
        "brave.rewards.p3a_page_view_count",
        "brave.rewards.p3a_desktop_panel_view_count",
        "brave.brave_ads.were_disabled",
        "brave.brave_ads.has_p3a_state",
        "brave.rewards.ads_enabled_time_delta",
        "brave.rewards.ads_enabled_timestamp",
    ];

    #[test]
    fn all_63_constants_in_original_order() {
        assert_eq!(ALL.len(), 63);
        assert_eq!(ALL, EXPECTED);
        assert_eq!(CURRENT_USER_VERSION, "2.5");
        // لا قيم مكررة في الأصل.
        for (i, a) in ALL.iter().enumerate() {
            assert!(!ALL[i + 1..].contains(a), "duplicate value: {a}");
        }
    }
}
