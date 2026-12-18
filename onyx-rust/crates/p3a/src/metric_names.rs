/* Copyright (c) 2022 The Brave Authors. All rights reserved.
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this file,
 * You can obtain one at https://mozilla.org/MPL/2.0/. */

//! أسماء المقاييس المجموعة — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملف بترتيب الأصل وقيمه حرفيًا:
//! - `components/p3a/metric_names.h` (الجداول الثلاثة
//!   كاملة بترتيب مفاتيحها المرتب كما تخزنها
//!   `MakeFixedFlatMap` في الأصل وكل `MetricConfig`
//!   بحقوله كما وردت؛ `{}` في الأصل قيمة
//!   `std::optional` فارغة يقابلها `None`، و
//!   `MetricConfig{}` يقابله `Some` بالافتراضيات)
//! - انعكاس `components/p3a/metric_names_unittest.cc`
//!   بحالتيه (`Searchable` و`Enumerable`) بنفس البيانات
//!   والتوقعات والترتيب.
//!
//! Allowlist for histograms that we collect.
//! A metric must be listed here to be reported.
//!
//! Please keep them properly sorted within their categories.
//!
//! Could be replaced with something built dynamically,
//! although so far we've found it a useful review point.
//!
//! TODO(iefremov) Clean up obsolete metrics.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `base::MakeFixedFlatMap` (Chromium
//!   `base/containers/fixed_flat_map.h`، ليست في اللقطة)
//!   يرتب داخليًا بالمفتاح، فالمرور في الأصل بترتيب
//!   المفاتيح المرتب لا بترتيب كتابة السورس (typical
//!   وexpress غير مرتبين في الكتابة). الجداول هنا
//!   مرتبة بالمفتاح كما تخزين الأصل ومروره، وقيم كل
//!   مدخل حرفية؛ مراجعة 6 صححت ترتيب كتابة السورس
//!   الذي حفظته الموجة التاسعة.

use crate::metric_config::{MetricAttribute, MetricConfig};

/// بحث عضوية يقابل `map.contains(name)` في الأصل.
pub fn contains(histograms: &[(&str, Option<MetricConfig>)], name: &str) -> bool {
    histograms.iter().any(|(key, _)| *key == name)
}

/// بحث يقابل `map.find(name)` في الأصل: `Some` بقيمة
/// المدخل (وقد تكون `None` كما `{}` في الأصل) إن وجد
/// الاسم، و`None` الخارجية إن لم يوجد.
pub fn find<'a>(
    histograms: &'a [(&str, Option<MetricConfig>)],
    name: &str,
) -> Option<&'a Option<MetricConfig>> {
    histograms
        .iter()
        .find(|(key, _)| *key == name)
        .map(|(_, value)| value)
}

/// يقابل `kCollectedTypicalHistograms` كاملًا بترتيب المفاتيح المرتب كما الأصل (160 مدخلًا).
pub const K_COLLECTED_TYPICAL_HISTOGRAMS: &[(&str, Option<MetricConfig>)] = &[
    (
        "Brave.AIChat.AcquisitionSource",
        Some(MetricConfig {
            ephemeral: true,
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.AIChat.AvgPromptCount",
        Some(MetricConfig {
            ephemeral: true,
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.AIChat.ChatCount",
        Some(MetricConfig {
            ephemeral: true,
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.AIChat.ChatCount.Nebula",
        Some(MetricConfig {
            ephemeral: true,
            nebula: true,
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.AIChat.ChatHistoryUsage",
        Some(MetricConfig {
            ephemeral: true,
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.AIChat.ContextLimits",
        Some(MetricConfig {
            ephemeral: true,
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.AIChat.ContextMenu.FreeUsages",
        Some(MetricConfig {
            ephemeral: true,
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.AIChat.ContextMenu.MostUsedAction",
        Some(MetricConfig {
            ephemeral: true,
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.AIChat.ContextMenu.PremiumUsages",
        Some(MetricConfig {
            ephemeral: true,
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.AIChat.ConversationCount",
        Some(MetricConfig {
            ephemeral: true,
            ..MetricConfig::DEFAULT
        }),
    ),
    ("Brave.AIChat.Enabled.2", None),
    (
        "Brave.AIChat.FirstChatPrompts",
        Some(MetricConfig {
            ephemeral: true,
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.AIChat.FullPageSwitches",
        Some(MetricConfig {
            ephemeral: true,
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.AIChat.MaxChatDuration",
        Some(MetricConfig {
            ephemeral: true,
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.AIChat.MostUsedContextSource",
        Some(MetricConfig {
            ephemeral: true,
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.AIChat.MostUsedEntryPoint",
        Some(MetricConfig {
            ephemeral: true,
            attributes: Some([
                Some(MetricAttribute::KCustomAttribute),
                Some(MetricAttribute::KAnswerIndex),
                Some(MetricAttribute::KYoi),
                Some(MetricAttribute::KChannel),
                Some(MetricAttribute::KPlatform),
                Some(MetricAttribute::KCountryCode),
                Some(MetricAttribute::KWoi),
                None,
            ]),
            custom_attributes: [Some("day_zero"), None, None, None],
            ..MetricConfig::DEFAULT
        }),
    ),
    ("Brave.AIChat.NewUserReturning", None),
    (
        "Brave.AIChat.OmniboxOpens",
        Some(MetricConfig {
            ephemeral: true,
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.AIChat.OmniboxWeekCompare",
        Some(MetricConfig {
            ephemeral: true,
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.AIChat.PercentChatsWithSkill",
        Some(MetricConfig {
            ephemeral: true,
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.AIChat.RateLimitStops",
        Some(MetricConfig {
            ephemeral: true,
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.AIChat.SessionDurationWithSkill",
        Some(MetricConfig {
            ephemeral: true,
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.AIChat.SkillAvgPrompts",
        Some(MetricConfig {
            ephemeral: true,
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.AIChat.SkillMonthlyPrompts",
        Some(MetricConfig {
            ephemeral: true,
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.AIChat.SkillsCount",
        Some(MetricConfig {
            ephemeral: true,
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.AIChat.SkillsEntryPoint",
        Some(MetricConfig {
            ephemeral: true,
            ..MetricConfig::DEFAULT
        }),
    ),
    ("Brave.AIChat.SkillsLastEngagementTime", None),
    (
        "Brave.AIChat.SkillsUsed",
        Some(MetricConfig {
            ephemeral: true,
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.AIChat.SkillsWeeklySessions",
        Some(MetricConfig {
            ephemeral: true,
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.AIChat.TabFocus.AvgTabCount",
        Some(MetricConfig {
            ephemeral: true,
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.AIChat.TabFocus.Enabled",
        Some(MetricConfig {
            ephemeral: true,
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.AIChat.TabFocus.LastUsageTime",
        Some(MetricConfig {
            ephemeral: true,
            nebula: true,
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.AIChat.TabFocus.MaxTabCount",
        Some(MetricConfig {
            ephemeral: true,
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.AIChat.TabFocus.SessionCount",
        Some(MetricConfig {
            ephemeral: true,
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.AIChat.UsageWeekly",
        Some(MetricConfig {
            ephemeral: true,
            ..MetricConfig::DEFAULT
        }),
    ),
    ("Brave.AIChat.UsedConversationStarter", None),
    (
        "Brave.Ads.ClearData",
        Some(MetricConfig {
            ephemeral: true,
            ..MetricConfig::DEFAULT
        }),
    ),
    ("Brave.Core.BookmarkCount", None),
    ("Brave.Core.CrashReportsEnabled", None),
    ("Brave.Core.DomainsLoaded.Default", None),
    ("Brave.Core.DomainsLoaded.NonDefault", None),
    (
        "Brave.Core.FailedHTTPSUpgrades.2",
        Some(MetricConfig {
            ephemeral: true,
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.Core.FirstPageLoadTime",
        Some(MetricConfig {
            ephemeral: true,
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.Core.IsDefault",
        Some(MetricConfig {
            attributes: Some([
                Some(MetricAttribute::KAnswerIndex),
                Some(MetricAttribute::KChannel),
                Some(MetricAttribute::KGeneralPlatform),
                Some(MetricAttribute::KYoi),
                Some(MetricAttribute::KSubregion),
                Some(MetricAttribute::KVersion),
                Some(MetricAttribute::KWoi),
                None,
            ]),
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.Core.MediaSessionUsage.2",
        Some(MetricConfig {
            ephemeral: true,
            attributes: Some([
                Some(MetricAttribute::KIsBrowserDefault),
                Some(MetricAttribute::KAnswerIndex),
                Some(MetricAttribute::KCountryCode),
                Some(MetricAttribute::KPlatform),
                Some(MetricAttribute::KYoi),
                None,
                None,
                None,
            ]),
            ..MetricConfig::DEFAULT
        }),
    ),
    ("Brave.Core.NumberOfExtensions", None),
    ("Brave.Core.PagesLoaded.NonRewards", None),
    ("Brave.Core.PagesLoaded.Rewards", None),
    ("Brave.Core.PagesLoaded.RewardsWallet", None),
    ("Brave.Core.PagesReloaded", None),
    ("Brave.Core.TabCount", None),
    ("Brave.Core.WeeklyUsage", None),
    (
        "Brave.Core.WeeklyUsage.Nebula",
        Some(MetricConfig {
            nebula: true,
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.Core.WidevineEnabled",
        Some(MetricConfig {
            attributes: Some([
                Some(MetricAttribute::KIsBrowserDefault),
                Some(MetricAttribute::KAnswerIndex),
                Some(MetricAttribute::KWoi),
                Some(MetricAttribute::KWeekOfActivation),
                Some(MetricAttribute::KPlatform),
                Some(MetricAttribute::KCountryCode),
                None,
                None,
            ]),
            record_activation_date: true,
            ..MetricConfig::DEFAULT
        }),
    ),
    ("Brave.Core.WindowCount.2", None),
    (
        "Brave.DNS.AutoSecureRequests.2",
        Some(MetricConfig {
            ephemeral: true,
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.DNS.AutoSecureRequests.Cloudflare.2",
        Some(MetricConfig {
            ephemeral: true,
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.DNS.AutoSecureRequests.Quad9.2",
        Some(MetricConfig {
            ephemeral: true,
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.DNS.AutoSecureRequests.Wikimedia.2",
        Some(MetricConfig {
            ephemeral: true,
            ..MetricConfig::DEFAULT
        }),
    ),
    ("Brave.DNS.SecureSetting", None),
    (
        "Brave.EmailAliases.ClipboardCopyCount",
        Some(MetricConfig {
            ephemeral: true,
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.EmailAliases.NotesCount",
        Some(MetricConfig {
            ephemeral: true,
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.EmailAliases.SettingsPageMethod",
        Some(MetricConfig {
            ephemeral: true,
            ..MetricConfig::DEFAULT
        }),
    ),
    ("Brave.Extensions.AdBlock", None),
    ("Brave.Extensions.SelectManifestV2", None),
    (
        "Brave.IOS.IsLikelyDefault",
        Some(MetricConfig {
            attributes: Some([
                Some(MetricAttribute::KAnswerIndex),
                Some(MetricAttribute::KChannel),
                Some(MetricAttribute::KYoi),
                Some(MetricAttribute::KWoi),
                Some(MetricAttribute::KWeekOfActivation),
                Some(MetricAttribute::KSubregion),
                Some(MetricAttribute::KVersion),
                None,
            ]),
            record_activation_date: true,
            ..MetricConfig::DEFAULT
        }),
    ),
    ("Brave.Importer.ImporterSource.2", None),
    ("Brave.NTP.CustomizeUsageStatus.2", None),
    ("Brave.NTP.DefaultPage", None),
    (
        "Brave.NTP.OpeningScreenSwitch",
        Some(MetricConfig {
            ephemeral: true,
            ..MetricConfig::DEFAULT
        }),
    ),
    ("Brave.NTP.SponsoredMediaType", None),
    ("Brave.Omnibox.SearchCount.NonRewards", None),
    ("Brave.Omnibox.SearchCount.Rewards", None),
    ("Brave.Omnibox.SearchCount.RewardsWallet", None),
    ("Brave.P3A.SentAnswersCount", None),
    (
        "Brave.PermissionLifetime.7Days",
        Some(MetricConfig {
            ephemeral: true,
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.Playlist.FirstTimeOffset",
        Some(MetricConfig {
            ephemeral: true,
            ..MetricConfig::DEFAULT
        }),
    ),
    ("Brave.Playlist.NewUserReturning", None),
    (
        "Brave.Playlist.UsageDaysInWeek",
        Some(MetricConfig {
            ephemeral: true,
            ..MetricConfig::DEFAULT
        }),
    ),
    ("Brave.Rewards.AdTypesEnabled", None),
    (
        "Brave.Rewards.DesktopPanelCount.2",
        Some(MetricConfig {
            ephemeral: true,
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.Rewards.EnabledSource",
        Some(MetricConfig {
            ephemeral: true,
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.Rewards.MobileConversion",
        Some(MetricConfig {
            ephemeral: true,
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.Rewards.MobilePanelCount.2",
        Some(MetricConfig {
            ephemeral: true,
            ..MetricConfig::DEFAULT
        }),
    ),
    ("Brave.Rewards.NonBraveSearchWalletConnected", None),
    (
        "Brave.Rewards.OfferClicks",
        Some(MetricConfig {
            ephemeral: true,
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.Rewards.OffersViewed",
        Some(MetricConfig {
            ephemeral: true,
            ..MetricConfig::DEFAULT
        }),
    ),
    ("Brave.Rewards.TipsState.2", None),
    (
        "Brave.Rewards.ToolbarButtonTrigger",
        Some(MetricConfig {
            ephemeral: true,
            ..MetricConfig::DEFAULT
        }),
    ),
    ("Brave.Rewards.WalletBalance.3", None),
    ("Brave.Rewards.WalletState", None),
    ("Brave.Search.DefaultEngine.NonRewards", None),
    ("Brave.Search.DefaultEngine.Rewards", None),
    (
        "Brave.Search.GoogleWidgetUsage",
        Some(MetricConfig {
            ephemeral: true,
            ..MetricConfig::DEFAULT
        }),
    ),
    ("Brave.Search.Promo.BannerB", None),
    ("Brave.Search.Promo.BannerC", None),
    ("Brave.Search.Promo.BannerD", None),
    ("Brave.Search.Promo.Button", None),
    ("Brave.Search.Promo.DDGBannerA", None),
    ("Brave.Search.Promo.DDGBannerB", None),
    ("Brave.Search.Promo.DDGBannerC", None),
    ("Brave.Search.Promo.DDGBannerD", None),
    ("Brave.Search.Promo.NewTabPage", None),
    (
        "Brave.Search.QueriesBeforeChurn",
        Some(MetricConfig {
            ephemeral: true,
            ..MetricConfig::DEFAULT
        }),
    ),
    ("Brave.Search.QuickMostUsedAction", None),
    ("Brave.Search.WebDiscoveryAndAds", None),
    ("Brave.Search.WebDiscoveryDefaultEngine", None),
    ("Brave.Search.WidgetDefault", None),
    (
        "Brave.Search.WidgetUsage",
        Some(MetricConfig {
            ephemeral: true,
            ..MetricConfig::DEFAULT
        }),
    ),
    ("Brave.Shields.AdBlockSetting", None),
    ("Brave.Shields.AutoShredSettings", None),
    ("Brave.Shields.DevModeEnabled", None),
    ("Brave.Shields.DomainAdsSettingsAboveGlobal", None),
    ("Brave.Shields.DomainAdsSettingsBelowGlobal", None),
    (
        "Brave.Shields.DownloadFBMDStripped",
        Some(MetricConfig {
            ephemeral: true,
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.Shields.FPInput.Canvas.2",
        Some(MetricConfig {
            ephemeral: true,
            attributes: Some([
                Some(MetricAttribute::KAnswerIndex),
                Some(MetricAttribute::KPlatform),
                Some(MetricAttribute::KRegion),
                Some(MetricAttribute::KSubregion),
                Some(MetricAttribute::KCountryCode),
                None,
                None,
                None,
            ]),
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.Shields.FPInput.Combined.2",
        Some(MetricConfig {
            ephemeral: true,
            attributes: Some([
                Some(MetricAttribute::KAnswerIndex),
                Some(MetricAttribute::KPlatform),
                Some(MetricAttribute::KRegion),
                Some(MetricAttribute::KSubregion),
                Some(MetricAttribute::KCountryCode),
                None,
                None,
                None,
            ]),
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.Shields.FPInput.DeviceMemory.2",
        Some(MetricConfig {
            ephemeral: true,
            attributes: Some([
                Some(MetricAttribute::KAnswerIndex),
                Some(MetricAttribute::KPlatform),
                Some(MetricAttribute::KRegion),
                Some(MetricAttribute::KSubregion),
                Some(MetricAttribute::KCountryCode),
                None,
                None,
                None,
            ]),
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.Shields.FPInput.DevicePixelRatio.2",
        Some(MetricConfig {
            ephemeral: true,
            attributes: Some([
                Some(MetricAttribute::KAnswerIndex),
                Some(MetricAttribute::KPlatform),
                Some(MetricAttribute::KRegion),
                Some(MetricAttribute::KSubregion),
                Some(MetricAttribute::KCountryCode),
                None,
                None,
                None,
            ]),
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.Shields.FPInput.Fonts.2",
        Some(MetricConfig {
            ephemeral: true,
            attributes: Some([
                Some(MetricAttribute::KAnswerIndex),
                Some(MetricAttribute::KPlatform),
                Some(MetricAttribute::KRegion),
                Some(MetricAttribute::KSubregion),
                Some(MetricAttribute::KCountryCode),
                None,
                None,
                None,
            ]),
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.Shields.FPInput.HardwareConcurrency.2",
        Some(MetricConfig {
            ephemeral: true,
            attributes: Some([
                Some(MetricAttribute::KAnswerIndex),
                Some(MetricAttribute::KPlatform),
                Some(MetricAttribute::KRegion),
                Some(MetricAttribute::KSubregion),
                Some(MetricAttribute::KCountryCode),
                None,
                None,
                None,
            ]),
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.Shields.FPInput.Languages.2",
        Some(MetricConfig {
            ephemeral: true,
            attributes: Some([
                Some(MetricAttribute::KAnswerIndex),
                Some(MetricAttribute::KPlatform),
                Some(MetricAttribute::KRegion),
                Some(MetricAttribute::KSubregion),
                Some(MetricAttribute::KCountryCode),
                None,
                None,
                None,
            ]),
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.Shields.FPInput.ScreenAvailSize.2",
        Some(MetricConfig {
            ephemeral: true,
            attributes: Some([
                Some(MetricAttribute::KAnswerIndex),
                Some(MetricAttribute::KPlatform),
                Some(MetricAttribute::KRegion),
                Some(MetricAttribute::KSubregion),
                Some(MetricAttribute::KCountryCode),
                None,
                None,
                None,
            ]),
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.Shields.FPInput.ScreenPixelDepth.2",
        Some(MetricConfig {
            ephemeral: true,
            attributes: Some([
                Some(MetricAttribute::KAnswerIndex),
                Some(MetricAttribute::KPlatform),
                Some(MetricAttribute::KRegion),
                Some(MetricAttribute::KSubregion),
                Some(MetricAttribute::KCountryCode),
                None,
                None,
                None,
            ]),
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.Shields.FPInput.ScreenSize.2",
        Some(MetricConfig {
            ephemeral: true,
            attributes: Some([
                Some(MetricAttribute::KAnswerIndex),
                Some(MetricAttribute::KPlatform),
                Some(MetricAttribute::KRegion),
                Some(MetricAttribute::KSubregion),
                Some(MetricAttribute::KCountryCode),
                None,
                None,
                None,
            ]),
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.Shields.FPInput.Timezone.2",
        Some(MetricConfig {
            ephemeral: true,
            attributes: Some([
                Some(MetricAttribute::KAnswerIndex),
                Some(MetricAttribute::KPlatform),
                Some(MetricAttribute::KRegion),
                Some(MetricAttribute::KSubregion),
                Some(MetricAttribute::KCountryCode),
                None,
                None,
                None,
            ]),
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.Shields.FPInput.UserAgent.2",
        Some(MetricConfig {
            ephemeral: true,
            attributes: Some([
                Some(MetricAttribute::KAnswerIndex),
                Some(MetricAttribute::KPlatform),
                Some(MetricAttribute::KRegion),
                Some(MetricAttribute::KSubregion),
                Some(MetricAttribute::KCountryCode),
                None,
                None,
                None,
            ]),
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.Shields.FPInput.WebAudio.2",
        Some(MetricConfig {
            ephemeral: true,
            attributes: Some([
                Some(MetricAttribute::KAnswerIndex),
                Some(MetricAttribute::KPlatform),
                Some(MetricAttribute::KRegion),
                Some(MetricAttribute::KSubregion),
                Some(MetricAttribute::KCountryCode),
                None,
                None,
                None,
            ]),
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.Shields.FPInput.WebGLExtensions.2",
        Some(MetricConfig {
            ephemeral: true,
            attributes: Some([
                Some(MetricAttribute::KAnswerIndex),
                Some(MetricAttribute::KPlatform),
                Some(MetricAttribute::KRegion),
                Some(MetricAttribute::KSubregion),
                Some(MetricAttribute::KCountryCode),
                None,
                None,
                None,
            ]),
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.Shields.FPInput.WebGLRenderer.2",
        Some(MetricConfig {
            ephemeral: true,
            attributes: Some([
                Some(MetricAttribute::KAnswerIndex),
                Some(MetricAttribute::KPlatform),
                Some(MetricAttribute::KRegion),
                Some(MetricAttribute::KSubregion),
                Some(MetricAttribute::KCountryCode),
                None,
                None,
                None,
            ]),
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.Shields.FPInput.WebGLVendor.2",
        Some(MetricConfig {
            ephemeral: true,
            attributes: Some([
                Some(MetricAttribute::KAnswerIndex),
                Some(MetricAttribute::KPlatform),
                Some(MetricAttribute::KRegion),
                Some(MetricAttribute::KSubregion),
                Some(MetricAttribute::KCountryCode),
                None,
                None,
                None,
            ]),
            ..MetricConfig::DEFAULT
        }),
    ),
    ("Brave.Shields.FilterLists.2", None),
    ("Brave.Shields.FingerprintBlockSetting", None),
    ("Brave.Shields.ManualShred", None),
    ("Brave.Shields.UpgradeHTTPSGlobal", None),
    ("Brave.Shields.UpgradeHTTPSPerSite.2", None),
    (
        "Brave.Shields.UploadFBMDStripped",
        Some(MetricConfig {
            ephemeral: true,
            ..MetricConfig::DEFAULT
        }),
    ),
    ("Brave.Shields.UsageStatus", None),
    ("Brave.Sidebar.Enabled", None),
    (
        "Brave.Sync.JoinType",
        Some(MetricConfig {
            ephemeral: true,
            ..MetricConfig::DEFAULT
        }),
    ),
    ("Brave.Sync.Status.2", None),
    (
        "Brave.Today.ClickCardDepth",
        Some(MetricConfig {
            ephemeral: true,
            ..MetricConfig::DEFAULT
        }),
    ),
    ("Brave.Today.LastUsageTime", None),
    ("Brave.Today.NewUserReturning", None),
    (
        "Brave.Today.SidebarFilterUsages",
        Some(MetricConfig {
            ephemeral: true,
            ..MetricConfig::DEFAULT
        }),
    ),
    ("Brave.Today.WeeklySessionCount", None),
    (
        "Brave.Today.WeeklyTotalCardClicks",
        Some(MetricConfig {
            ephemeral: true,
            ..MetricConfig::DEFAULT
        }),
    ),
    ("Brave.Today.WeeklyTotalCardViews", None),
    ("Brave.Update.Status", None),
    (
        "Brave.VPN.ConnectedDuration",
        Some(MetricConfig {
            ephemeral: true,
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.VPN.HideWidget",
        Some(MetricConfig {
            ephemeral: true,
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.VPN.LastUsageTime",
        Some(MetricConfig {
            record_activation_date: true,
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.VPN.NewUserReturning",
        Some(MetricConfig {
            attributes: Some([
                Some(MetricAttribute::KAnswerIndex),
                Some(MetricAttribute::KDateOfActivation),
                Some(MetricAttribute::KDateOfInstall),
                Some(MetricAttribute::KVersion),
                Some(MetricAttribute::KChannel),
                Some(MetricAttribute::KPlatform),
                Some(MetricAttribute::KCountryCode),
                None,
            ]),
            activation_metric_name: Some("Brave.VPN.LastUsageTime"),
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.VPN.SystemServicesInstalled",
        Some(MetricConfig {
            ephemeral: true,
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.VPN.WidgetUsage",
        Some(MetricConfig {
            ephemeral: true,
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.VerticalTabs.GroupTabs",
        Some(MetricConfig {
            ephemeral: true,
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.VerticalTabs.OpenTabs",
        Some(MetricConfig {
            ephemeral: true,
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.VerticalTabs.PinnedTabs",
        Some(MetricConfig {
            ephemeral: true,
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.Wallet.UsageWeekly",
        Some(MetricConfig {
            ephemeral: true,
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.Web3.DappVisited",
        Some(MetricConfig {
            ephemeral: true,
            ..MetricConfig::DEFAULT
        }),
    ),
];

/// يقابل `kCollectedSlowHistograms` كاملًا بترتيب المفاتيح المرتب كما الأصل (24 مدخلًا).
pub const K_COLLECTED_SLOW_HISTOGRAMS: &[(&str, Option<MetricConfig>)] = &[
    (
        "Brave.AIChat.ContextMenu.LastUsageTime",
        Some(MetricConfig {
            ephemeral: true,
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.AIChat.LastUsageTime",
        Some(MetricConfig {
            ephemeral: true,
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.AIChat.UsageMonthly",
        Some(MetricConfig {
            ephemeral: true,
            ..MetricConfig::DEFAULT
        }),
    ),
    ("Brave.Core.PrimaryLang", Some(MetricConfig::DEFAULT)),
    ("Brave.Core.ProfileCount", None),
    ("Brave.Core.UsageMonthly", None),
    ("Brave.Extensions.ManifestV2", None),
    ("Brave.P3A.TestSlowMetric", None),
    ("Brave.Playlist.LastUsageTime", None),
    (
        "Brave.Rewards.PageViewCount",
        Some(MetricConfig {
            ephemeral: true,
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.Rewards.RecurringTip",
        Some(MetricConfig {
            ephemeral: true,
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.Rewards.TipsSent.2",
        Some(MetricConfig {
            ephemeral: true,
            ..MetricConfig::DEFAULT
        }),
    ),
    ("Brave.Search.SearchSuggest", None),
    ("Brave.Shields.ForgetFirstParty", None),
    ("Brave.Speedreader.EnabledSites", None),
    (
        "Brave.Speedreader.PageViews",
        Some(MetricConfig {
            ephemeral: true,
            ..MetricConfig::DEFAULT
        }),
    ),
    ("Brave.SplitView.UsageMonthly", None),
    ("Brave.Sync.EnabledTypes", None),
    ("Brave.Sync.SyncedObjectsCount.2", None),
    (
        "Brave.Today.ChannelCount.2",
        Some(MetricConfig {
            ephemeral: true,
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.Today.DirectFeedsTotal.3",
        Some(MetricConfig {
            ephemeral: true,
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.Today.PublisherCount.2",
        Some(MetricConfig {
            ephemeral: true,
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.Today.UsageMonthly",
        Some(MetricConfig {
            ephemeral: true,
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.Wallet.UsageMonthly",
        Some(MetricConfig {
            ephemeral: true,
            ..MetricConfig::DEFAULT
        }),
    ),
];

/// يقابل `kCollectedExpressHistograms` كاملًا بترتيب المفاتيح المرتب كما الأصل (53 مدخلًا).
pub const K_COLLECTED_EXPRESS_HISTOGRAMS: &[(&str, Option<MetricConfig>)] = &[
    (
        "Brave.AIChat.UsageDaily.2",
        Some(MetricConfig {
            ephemeral: true,
            attributes: Some([
                Some(MetricAttribute::KAnswerIndex),
                Some(MetricAttribute::KDateOfActivation),
                Some(MetricAttribute::KVersion),
                Some(MetricAttribute::KYoi),
                Some(MetricAttribute::KChannel),
                Some(MetricAttribute::KPlatform),
                Some(MetricAttribute::KCountryCode),
                Some(MetricAttribute::KWoi),
            ]),
            record_activation_date: true,
            ..MetricConfig::DEFAULT
        }),
    ),
    ("Brave.Ads.SponsoredEnabled", None),
    (
        "Brave.CaptchaCount.Cloudflare",
        Some(MetricConfig {
            ephemeral: true,
            attributes: Some([
                Some(MetricAttribute::KAnswerIndex),
                Some(MetricAttribute::KCustomAttribute),
                Some(MetricAttribute::KChannel),
                Some(MetricAttribute::KPlatform),
                Some(MetricAttribute::KCountryCode),
                None,
                None,
                None,
            ]),
            custom_attributes: [Some("likely_bot"), None, None, None],
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.CaptchaCount.Cloudflare.UserActivated",
        Some(MetricConfig {
            ephemeral: true,
            attributes: Some([
                Some(MetricAttribute::KAnswerIndex),
                Some(MetricAttribute::KCustomAttribute),
                Some(MetricAttribute::KChannel),
                Some(MetricAttribute::KPlatform),
                Some(MetricAttribute::KCountryCode),
                None,
                None,
                None,
            ]),
            custom_attributes: [Some("likely_bot"), None, None, None],
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.CaptchaCount.Google",
        Some(MetricConfig {
            ephemeral: true,
            attributes: Some([
                Some(MetricAttribute::KAnswerIndex),
                Some(MetricAttribute::KCustomAttribute),
                Some(MetricAttribute::KChannel),
                Some(MetricAttribute::KPlatform),
                Some(MetricAttribute::KCountryCode),
                None,
                None,
                None,
            ]),
            custom_attributes: [Some("likely_bot"), None, None, None],
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.CaptchaCount.Google.UserActivated",
        Some(MetricConfig {
            ephemeral: true,
            attributes: Some([
                Some(MetricAttribute::KAnswerIndex),
                Some(MetricAttribute::KCustomAttribute),
                Some(MetricAttribute::KChannel),
                Some(MetricAttribute::KPlatform),
                Some(MetricAttribute::KCountryCode),
                None,
                None,
                None,
            ]),
            custom_attributes: [Some("likely_bot"), None, None, None],
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.CaptchaCount.Total",
        Some(MetricConfig {
            ephemeral: true,
            attributes: Some([
                Some(MetricAttribute::KAnswerIndex),
                Some(MetricAttribute::KCustomAttribute),
                Some(MetricAttribute::KChannel),
                Some(MetricAttribute::KPlatform),
                Some(MetricAttribute::KCountryCode),
                None,
                None,
                None,
            ]),
            custom_attributes: [Some("likely_bot"), None, None, None],
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.CaptchaCount.Total.UserActivated",
        Some(MetricConfig {
            ephemeral: true,
            attributes: Some([
                Some(MetricAttribute::KAnswerIndex),
                Some(MetricAttribute::KCustomAttribute),
                Some(MetricAttribute::KChannel),
                Some(MetricAttribute::KPlatform),
                Some(MetricAttribute::KCountryCode),
                None,
                None,
                None,
            ]),
            custom_attributes: [Some("likely_bot"), None, None, None],
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.CaptchaCount.hCaptcha",
        Some(MetricConfig {
            ephemeral: true,
            attributes: Some([
                Some(MetricAttribute::KAnswerIndex),
                Some(MetricAttribute::KCustomAttribute),
                Some(MetricAttribute::KChannel),
                Some(MetricAttribute::KPlatform),
                Some(MetricAttribute::KCountryCode),
                None,
                None,
                None,
            ]),
            custom_attributes: [Some("likely_bot"), None, None, None],
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.CaptchaCount.hCaptcha.UserActivated",
        Some(MetricConfig {
            ephemeral: true,
            attributes: Some([
                Some(MetricAttribute::KAnswerIndex),
                Some(MetricAttribute::KCustomAttribute),
                Some(MetricAttribute::KChannel),
                Some(MetricAttribute::KPlatform),
                Some(MetricAttribute::KCountryCode),
                None,
                None,
                None,
            ]),
            custom_attributes: [Some("likely_bot"), None, None, None],
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.Core.BookmarksSourcePercent",
        Some(MetricConfig {
            ephemeral: true,
            attributes: Some([
                Some(MetricAttribute::KIsBrowserDefault),
                Some(MetricAttribute::KAnswerIndex),
                Some(MetricAttribute::KCountryCode),
                Some(MetricAttribute::KPlatform),
                Some(MetricAttribute::KYoi),
                None,
                None,
                None,
            ]),
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.Core.CombinedSearchStudy",
        Some(MetricConfig {
            ephemeral: true,
            attributes: Some([
                Some(MetricAttribute::KAnswerIndex),
                Some(MetricAttribute::KIsBrowserDefault),
                Some(MetricAttribute::KCustomAttribute),
                Some(MetricAttribute::KCustomAttribute),
                Some(MetricAttribute::KCustomAttribute),
                Some(MetricAttribute::KCustomAttribute),
                Some(MetricAttribute::KCountryCode),
                Some(MetricAttribute::KPlatform),
            ]),
            custom_attributes: [
                Some("search_query"),
                Some("media_usage_min"),
                Some("unique_pages"),
                Some("search_default"),
            ],
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.Core.CustomTopSitesSourcePercent",
        Some(MetricConfig {
            ephemeral: true,
            attributes: Some([
                Some(MetricAttribute::KIsBrowserDefault),
                Some(MetricAttribute::KAnswerIndex),
                Some(MetricAttribute::KCountryCode),
                Some(MetricAttribute::KPlatform),
                Some(MetricAttribute::KYoi),
                None,
                None,
                None,
            ]),
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.Core.DirectURLSourcePercent",
        Some(MetricConfig {
            ephemeral: true,
            attributes: Some([
                Some(MetricAttribute::KIsBrowserDefault),
                Some(MetricAttribute::KAnswerIndex),
                Some(MetricAttribute::KCountryCode),
                Some(MetricAttribute::KPlatform),
                Some(MetricAttribute::KYoi),
                None,
                None,
                None,
            ]),
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.Core.ExternalNavigationSourcePercent",
        Some(MetricConfig {
            ephemeral: true,
            attributes: Some([
                Some(MetricAttribute::KIsBrowserDefault),
                Some(MetricAttribute::KAnswerIndex),
                Some(MetricAttribute::KCountryCode),
                Some(MetricAttribute::KPlatform),
                Some(MetricAttribute::KYoi),
                None,
                None,
                None,
            ]),
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.Core.FrequentTopSitesSourcePercent",
        Some(MetricConfig {
            ephemeral: true,
            attributes: Some([
                Some(MetricAttribute::KIsBrowserDefault),
                Some(MetricAttribute::KAnswerIndex),
                Some(MetricAttribute::KCountryCode),
                Some(MetricAttribute::KPlatform),
                Some(MetricAttribute::KYoi),
                None,
                None,
                None,
            ]),
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.Core.HistorySourcePercent",
        Some(MetricConfig {
            ephemeral: true,
            attributes: Some([
                Some(MetricAttribute::KIsBrowserDefault),
                Some(MetricAttribute::KAnswerIndex),
                Some(MetricAttribute::KCountryCode),
                Some(MetricAttribute::KPlatform),
                Some(MetricAttribute::KYoi),
                None,
                None,
                None,
            ]),
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.Core.IsDefaultDaily.2",
        Some(MetricConfig {
            attributes: Some([
                Some(MetricAttribute::KAnswerIndex),
                Some(MetricAttribute::KChannel),
                Some(MetricAttribute::KDateOfInstall),
                Some(MetricAttribute::KDateOfActivation),
                Some(MetricAttribute::KGeneralPlatform),
                Some(MetricAttribute::KSubregion),
                Some(MetricAttribute::KVersion),
                None,
            ]),
            record_activation_date: true,
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.Core.Navigated",
        Some(MetricConfig {
            ephemeral: true,
            attributes: Some([
                Some(MetricAttribute::KIsBrowserDefault),
                Some(MetricAttribute::KAnswerIndex),
                Some(MetricAttribute::KCountryCode),
                Some(MetricAttribute::KPlatform),
                Some(MetricAttribute::KYoi),
                None,
                None,
                None,
            ]),
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.Core.PWASourcePercent",
        Some(MetricConfig {
            ephemeral: true,
            attributes: Some([
                Some(MetricAttribute::KIsBrowserDefault),
                Some(MetricAttribute::KAnswerIndex),
                Some(MetricAttribute::KCountryCode),
                Some(MetricAttribute::KPlatform),
                Some(MetricAttribute::KYoi),
                None,
                None,
                None,
            ]),
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.Core.PrivateWindowUsed",
        Some(MetricConfig {
            ephemeral: true,
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.Core.TorWindowUsed",
        Some(MetricConfig {
            ephemeral: true,
            ..MetricConfig::DEFAULT
        }),
    ),
    ("Brave.Core.UsageDaily", None),
    (
        "Brave.DayZero.Variant",
        Some(MetricConfig {
            ephemeral: true,
            attributes: Some([
                Some(MetricAttribute::KAnswerIndex),
                Some(MetricAttribute::KDateOfInstall),
                Some(MetricAttribute::KVersion),
                Some(MetricAttribute::KChannel),
                Some(MetricAttribute::KPlatform),
                Some(MetricAttribute::KCountryCode),
                Some(MetricAttribute::KRef),
                None,
            ]),
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.NTP.NewTabsCreatedDaily",
        Some(MetricConfig {
            ephemeral: true,
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.PermissionLifetime.24Hours",
        Some(MetricConfig {
            ephemeral: true,
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.Rewards.EnabledInstallationTime",
        Some(MetricConfig {
            ephemeral: true,
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.Search.BackupResultsFailures.2",
        Some(MetricConfig {
            ephemeral: true,
            attributes: Some([
                Some(MetricAttribute::KAnswerIndex),
                Some(MetricAttribute::KVersion),
                Some(MetricAttribute::KChannel),
                Some(MetricAttribute::KPlatform),
                Some(MetricAttribute::KCountryCode),
                None,
                None,
                None,
            ]),
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.Search.DailyQueries.BraveDefault.2",
        Some(MetricConfig {
            ephemeral: true,
            attributes: Some([
                Some(MetricAttribute::KIsBrowserDefault),
                Some(MetricAttribute::KAnswerIndex),
                Some(MetricAttribute::KCustomAttribute),
                Some(MetricAttribute::KCountryCode),
                Some(MetricAttribute::KPlatform),
                Some(MetricAttribute::KYoi),
                None,
                None,
            ]),
            custom_attributes: [Some("media_session_usage"), None, None, None],
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.Search.DailyQueries.DDGDefault.2",
        Some(MetricConfig {
            ephemeral: true,
            attributes: Some([
                Some(MetricAttribute::KIsBrowserDefault),
                Some(MetricAttribute::KAnswerIndex),
                Some(MetricAttribute::KCustomAttribute),
                Some(MetricAttribute::KCountryCode),
                Some(MetricAttribute::KPlatform),
                Some(MetricAttribute::KYoi),
                None,
                None,
            ]),
            custom_attributes: [Some("media_session_usage"), None, None, None],
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.Search.DailyQueries.GoogleDefault.2",
        Some(MetricConfig {
            ephemeral: true,
            attributes: Some([
                Some(MetricAttribute::KIsBrowserDefault),
                Some(MetricAttribute::KAnswerIndex),
                Some(MetricAttribute::KCustomAttribute),
                Some(MetricAttribute::KCountryCode),
                Some(MetricAttribute::KPlatform),
                Some(MetricAttribute::KYoi),
                None,
                None,
            ]),
            custom_attributes: [Some("media_session_usage"), None, None, None],
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.Search.DailyQueries.OtherDefault.2",
        Some(MetricConfig {
            ephemeral: true,
            attributes: Some([
                Some(MetricAttribute::KIsBrowserDefault),
                Some(MetricAttribute::KAnswerIndex),
                Some(MetricAttribute::KCustomAttribute),
                Some(MetricAttribute::KCountryCode),
                Some(MetricAttribute::KPlatform),
                Some(MetricAttribute::KYoi),
                None,
                None,
            ]),
            custom_attributes: [Some("media_session_usage"), None, None, None],
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.Search.DailyQueries.YahooDefault.2",
        Some(MetricConfig {
            ephemeral: true,
            attributes: Some([
                Some(MetricAttribute::KIsBrowserDefault),
                Some(MetricAttribute::KAnswerIndex),
                Some(MetricAttribute::KCustomAttribute),
                Some(MetricAttribute::KCountryCode),
                Some(MetricAttribute::KPlatform),
                Some(MetricAttribute::KYoi),
                None,
                None,
            ]),
            custom_attributes: [Some("media_session_usage"), None, None, None],
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.Search.DefaultEngine.4",
        Some(MetricConfig {
            attributes: Some([
                Some(MetricAttribute::KAnswerIndex),
                Some(MetricAttribute::KChannel),
                Some(MetricAttribute::KPlatform),
                Some(MetricAttribute::KDateOfInstall),
                Some(MetricAttribute::KVersion),
                Some(MetricAttribute::KLocaleCountryCode),
                None,
                None,
            ]),
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.Search.NTPSearchPercent",
        Some(MetricConfig {
            ephemeral: true,
            attributes: Some([
                Some(MetricAttribute::KIsBrowserDefault),
                Some(MetricAttribute::KAnswerIndex),
                Some(MetricAttribute::KCountryCode),
                Some(MetricAttribute::KPlatform),
                Some(MetricAttribute::KYoi),
                None,
                None,
                None,
            ]),
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.Search.OmniboxSuggestionPercent",
        Some(MetricConfig {
            ephemeral: true,
            attributes: Some([
                Some(MetricAttribute::KIsBrowserDefault),
                Some(MetricAttribute::KAnswerIndex),
                Some(MetricAttribute::KCountryCode),
                Some(MetricAttribute::KPlatform),
                Some(MetricAttribute::KYoi),
                None,
                None,
                None,
            ]),
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.Search.OmniboxTypedPercent",
        Some(MetricConfig {
            ephemeral: true,
            attributes: Some([
                Some(MetricAttribute::KIsBrowserDefault),
                Some(MetricAttribute::KAnswerIndex),
                Some(MetricAttribute::KCountryCode),
                Some(MetricAttribute::KPlatform),
                Some(MetricAttribute::KYoi),
                None,
                None,
                None,
            ]),
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.Search.QuickSearchPercent",
        Some(MetricConfig {
            ephemeral: true,
            attributes: Some([
                Some(MetricAttribute::KIsBrowserDefault),
                Some(MetricAttribute::KAnswerIndex),
                Some(MetricAttribute::KCountryCode),
                Some(MetricAttribute::KPlatform),
                Some(MetricAttribute::KYoi),
                None,
                None,
                None,
            ]),
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.Search.SERPBrave",
        Some(MetricConfig {
            ephemeral: true,
            attributes: Some([
                Some(MetricAttribute::KAnswerIndex),
                Some(MetricAttribute::KPlatform),
                None,
                None,
                None,
                None,
                None,
                None,
            ]),
            priority: true,
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.Search.SERPGoogle",
        Some(MetricConfig {
            ephemeral: true,
            attributes: Some([
                Some(MetricAttribute::KAnswerIndex),
                Some(MetricAttribute::KPlatform),
                None,
                None,
                None,
                None,
                None,
                None,
            ]),
            priority: true,
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.Search.SERPOther",
        Some(MetricConfig {
            ephemeral: true,
            attributes: Some([
                Some(MetricAttribute::KAnswerIndex),
                Some(MetricAttribute::KPlatform),
                None,
                None,
                None,
                None,
                None,
                None,
            ]),
            priority: true,
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.Search.SERPStale",
        Some(MetricConfig {
            ephemeral: true,
            attributes: Some([
                Some(MetricAttribute::KAnswerIndex),
                Some(MetricAttribute::KPlatform),
                None,
                None,
                None,
                None,
                None,
                None,
            ]),
            priority: true,
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.Search.SwitchEngine.2",
        Some(MetricConfig {
            attributes: Some([
                Some(MetricAttribute::KAnswerIndex),
                Some(MetricAttribute::KChannel),
                Some(MetricAttribute::KPlatform),
                Some(MetricAttribute::KDateOfInstall),
                Some(MetricAttribute::KVersion),
                Some(MetricAttribute::KLocaleCountryCode),
                None,
                None,
            ]),
            ..MetricConfig::DEFAULT
        }),
    ),
    ("Brave.Search.WebDiscoveryEnabled", None),
    (
        "Brave.Search.WidgetSearchPercent",
        Some(MetricConfig {
            ephemeral: true,
            attributes: Some([
                Some(MetricAttribute::KIsBrowserDefault),
                Some(MetricAttribute::KAnswerIndex),
                Some(MetricAttribute::KCountryCode),
                Some(MetricAttribute::KPlatform),
                Some(MetricAttribute::KYoi),
                None,
                None,
                None,
            ]),
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.Shields.AdBlockOnlyModeEnabled",
        Some(MetricConfig {
            ephemeral: true,
            attributes: Some([
                Some(MetricAttribute::KAnswerIndex),
                Some(MetricAttribute::KChannel),
                Some(MetricAttribute::KPlatform),
                Some(MetricAttribute::KCountryCode),
                Some(MetricAttribute::KDateOfActivation),
                None,
                None,
                None,
            ]),
            record_activation_date: true,
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.Today.EnabledSetting",
        Some(MetricConfig {
            attributes: Some([
                Some(MetricAttribute::KAnswerIndex),
                Some(MetricAttribute::KDateOfActivation),
                Some(MetricAttribute::KDateOfInstall),
                Some(MetricAttribute::KVersion),
                Some(MetricAttribute::KChannel),
                Some(MetricAttribute::KPlatform),
                Some(MetricAttribute::KCountryCode),
                None,
            ]),
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.Today.IsEnabled",
        Some(MetricConfig {
            ephemeral: true,
            attributes: Some([
                Some(MetricAttribute::KAnswerIndex),
                Some(MetricAttribute::KDateOfActivation),
                Some(MetricAttribute::KDateOfInstall),
                Some(MetricAttribute::KVersion),
                Some(MetricAttribute::KChannel),
                Some(MetricAttribute::KPlatform),
                Some(MetricAttribute::KCountryCode),
                None,
            ]),
            activation_metric_name: Some("Brave.Today.UsageDaily"),
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.Today.UsageDaily",
        Some(MetricConfig {
            ephemeral: true,
            attributes: Some([
                Some(MetricAttribute::KAnswerIndex),
                Some(MetricAttribute::KDateOfActivation),
                Some(MetricAttribute::KVersion),
                Some(MetricAttribute::KYoi),
                Some(MetricAttribute::KChannel),
                Some(MetricAttribute::KPlatform),
                Some(MetricAttribute::KCountryCode),
                Some(MetricAttribute::KWoi),
            ]),
            record_activation_date: true,
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.Uptime.BrowserOpenTime.2",
        Some(MetricConfig {
            ephemeral: true,
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.Wallet.UsageDaily",
        Some(MetricConfig {
            ephemeral: true,
            ..MetricConfig::DEFAULT
        }),
    ),
    (
        "Brave.Welcome.InteractionStatus.2",
        Some(MetricConfig {
            attributes: Some([
                Some(MetricAttribute::KAnswerIndex),
                Some(MetricAttribute::KChannel),
                Some(MetricAttribute::KPlatform),
                Some(MetricAttribute::KDateOfInstall),
                Some(MetricAttribute::KSubregion),
                Some(MetricAttribute::KVersion),
                None,
                None,
            ]),
            ..MetricConfig::DEFAULT
        }),
    ),
    ("creativeInstanceId.total.count", None),
];

#[cfg(test)]
mod tests {
    use super::*;

    // انعكاس TEST(P3AMetrics, Searchable).
    #[test]
    fn searchable() {
        // Check that some expected elements made it into the set.
        // This set was chosen as likely to be long-lived; it will need
        // to be updated if any of them are retired.
        assert!(contains(
            K_COLLECTED_TYPICAL_HISTOGRAMS,
            "Brave.Core.IsDefault"
        ));
        assert!(contains(
            K_COLLECTED_TYPICAL_HISTOGRAMS,
            "Brave.P3A.SentAnswersCount"
        ));
        // Verify set membership testing isn't returning true unconditionally.
        assert!(!contains(
            K_COLLECTED_TYPICAL_HISTOGRAMS,
            "Not.A.Brave.Metric"
        ));
        assert!(!contains(K_COLLECTED_TYPICAL_HISTOGRAMS, "antimetric"));
    }

    // انعكاس TEST(P3AMetrics, Enumerable)؛ ترتيب المرور
    // ترتيب المفاتيح المرتب كما الأصل (انظر رأس الملف).
    #[test]
    fn enumerable() {
        let size = K_COLLECTED_TYPICAL_HISTOGRAMS.len();
        let mut count = 0usize;
        let mut last = "";

        // Check that we can loop through the set members.
        for item in K_COLLECTED_TYPICAL_HISTOGRAMS {
            // Each item should be a set member.
            assert!(contains(K_COLLECTED_TYPICAL_HISTOGRAMS, item.0));
            // Each item should be different from the previous one.
            assert_ne!(item.0, last);
            last = item.0;
            // Count the number of items.
            count += 1;
        }

        // Verify we saw all of the members.
        assert_eq!(count, size);
        assert_eq!(size, K_COLLECTED_TYPICAL_HISTOGRAMS.len());
    }

    #[test]
    fn table_sizes_and_no_duplicate_names() {
        // من عندنا: أحجام الجداول كما في الأصل ولا تكرار
        // اسم داخل الجدول الواحد.
        assert_eq!(K_COLLECTED_TYPICAL_HISTOGRAMS.len(), 160);
        assert_eq!(K_COLLECTED_SLOW_HISTOGRAMS.len(), 24);
        assert_eq!(K_COLLECTED_EXPRESS_HISTOGRAMS.len(), 53);
        for table in [
            K_COLLECTED_TYPICAL_HISTOGRAMS,
            K_COLLECTED_SLOW_HISTOGRAMS,
            K_COLLECTED_EXPRESS_HISTOGRAMS,
        ] {
            // مراجعة 6: ترتيب المفاتيح المرتب كما تخزين
            // MakeFixedFlatMap ومروره في الأصل.
            assert!(table.windows(2).all(|pair| pair[0].0 < pair[1].0));
            for (index, (name, _)) in table.iter().enumerate() {
                assert!(
                    !table[..index].iter().any(|(other, _)| other == name),
                    "duplicate metric name {name}"
                );
            }
        }
    }
}
