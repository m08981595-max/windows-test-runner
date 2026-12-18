// Copyright (c) 2019 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at http://mozilla.org/MPL/2.0/.

//! الثوابت المستعملة من
//! `components/brave_shields/core/common/brave_shield_constants.h`
//! (commit `94b90e57081f23ad4fed2e803cd5f06a5708a85b`) بنفس القيم
//! والترتيب. بقية الملف (UUIDs ومفاتيح المكونات) ملك مسار shields
//! ولا تُنسخ هنا؛ صفر تبعيات على crate قائم بأمر المهمة.

use crate::bounds::ContentSettingsType;

// Content/Web settings:
pub const K_ADS: &str = "shieldsAds";
pub const K_COSMETIC_FILTERING: &str = "cosmeticFilteringV2";
pub const K_TRACKERS: &str = "trackers";
pub const K_HTTP_UPGRADABLE_RESOURCES: &str = "httpUpgradableResources";
pub const K_HTTPS_UPGRADES: &str = "httpsUpgrades";
pub const K_JAVASCRIPT: &str = "javascript";
pub const K_FINGERPRINTING_V2: &str = "fingerprintingV2";
pub const K_BRAVE_SHIELDS: &str = "braveShields";
pub const K_BRAVE_SHIELDS_METADATA: &str = "braveShieldsMetadata";
pub const K_REFERRERS: &str = "referrers";
pub const K_COOKIES: &str = "shieldsCookiesV3";
pub const K_BRAVE_AUTO_SHRED: &str = "braveAutoShred";

/// يقابل `kShieldsContentSettingsTypes` بنفس الترتيب.
pub const K_SHIELDS_CONTENT_SETTINGS_TYPES: [ContentSettingsType; 9] = [
    ContentSettingsType::BraveAds,
    ContentSettingsType::BraveCosmeticFiltering,
    ContentSettingsType::BraveTrackers,
    ContentSettingsType::BraveHttpUpgradableResources,
    ContentSettingsType::BraveFingerprintingV2,
    ContentSettingsType::BraveShields,
    ContentSettingsType::BraveReferrers,
    ContentSettingsType::BraveCookies,
    ContentSettingsType::BraveAutoShred,
];

/// يقابل `kShieldsContentTypeNames` بنفس الترتيب. لاحظ أن الخريطة
/// أوسع من المجموعة أعلاه (HTTPS upgrade وJavaScript والبيانات
/// الوصفية ليست في المجموعة) — سلوك الأصل كما هو.
pub const K_SHIELDS_CONTENT_TYPE_NAMES: [(ContentSettingsType, &str); 12] = [
    (ContentSettingsType::BraveAds, K_ADS),
    (
        ContentSettingsType::BraveCosmeticFiltering,
        K_COSMETIC_FILTERING,
    ),
    (ContentSettingsType::BraveTrackers, K_TRACKERS),
    (
        ContentSettingsType::BraveHttpUpgradableResources,
        K_HTTP_UPGRADABLE_RESOURCES,
    ),
    (ContentSettingsType::BraveHttpsUpgrade, K_HTTPS_UPGRADES),
    (ContentSettingsType::Javascript, K_JAVASCRIPT),
    (
        ContentSettingsType::BraveFingerprintingV2,
        K_FINGERPRINTING_V2,
    ),
    (ContentSettingsType::BraveShields, K_BRAVE_SHIELDS),
    (
        ContentSettingsType::BraveShieldsMetadata,
        K_BRAVE_SHIELDS_METADATA,
    ),
    (ContentSettingsType::BraveReferrers, K_REFERRERS),
    (ContentSettingsType::BraveCookies, K_COOKIES),
    (ContentSettingsType::BraveAutoShred, K_BRAVE_AUTO_SHRED),
];

// Values used before the migration away from ResourceIdentifier, kept
// around for migration purposes only.
pub const K_OBSOLETE_ADS: &str = "ads";
pub const K_OBSOLETE_COOKIES: &str = "cookies";
pub const K_OBSOLETE_SHIELDS_COOKIES: &str = "shieldsCookies";
pub const K_OBSOLETE_COSMETIC_FILTERING: &str = "cosmeticFiltering";

// Some users were not properly migrated from fingerprinting V1.
pub const K_OBSOLETE_FINGERPRINTING: &str = "fingerprinting";
