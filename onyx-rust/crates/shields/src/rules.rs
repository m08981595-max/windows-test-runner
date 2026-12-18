//! مسح قواعد Shields وعدّاداتها — ترجمة وفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)، الملفات:
//! - `components/brave_shields/core/common/brave_shield_utils.h/.cc`
//!   (المنطق الأساسي كاملًا)
//! - `components/brave_shields/core/common/shields_settings.mojom`
//!   (قيم `ContentSettingSource` وترتيبها)
//!
//! لا اختبار أصلي مباشر لهذه الوحدة في السورس (تُفحص عبر
//! `brave_shields_utils_unittest.cc` وخدمة الإعدادات)؛ الاختبارات
//! هنا مشتقة من قراءة الكود حالة بحالة وتغطي حدوده.
//!
//! ## حد الترجمة
//! القواعد في الأصل `ContentSettingsForOneType` من طبقة Chromium
//! مرتبة بأولوية الخريطة؛ هنا شريحة مقترضة بنفس الترتيب، وأول
//! قاعدة مطابقة تفوز كما في الأصل بالضبط. مطابقة النمط هي جزء
//! Shields المترجم في `site` (scheme ومضيف، مسار/port wildcard).

// Copyright (c) 2020 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

use crate::site::{ContentPattern, ContentSetting, HostPattern, SiteUrl};
use crate::{ControlType, CosmeticFilteringSetting, ShieldsSetting};

/// يقابل `mojom::ContentSettingSource` — معرّف في جذر الحزمة
/// مع بقية `shields_settings.mojom` ويُعاد تصديره هنا حيث
/// يُستهلك في `convert_settings_source`.
pub use crate::ContentSettingSource;

/// قاعدة محتوى واحدة كما يقرأها Shields من
/// `ContentSettingPatternSource`: نمطان وقيمة محسومة.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ContentSettingRule<'a> {
    pub primary_pattern: ContentPattern<'a>,
    pub secondary_pattern: ContentPattern<'a>,
    pub setting: ContentSetting,
}

/// نمط القاعدة المتوازنة الداخلية التي يتخطاها مسح البصمة:
/// `ContentSettingsPattern::FromString("https://balanced")` في الأصل.
pub const BALANCED_RULE_PATTERN: ContentPattern<'static> = ContentPattern {
    scheme: "https",
    host: HostPattern::Host("balanced"),
};

/// يقابل `GetBraveFPContentSettingFromRules`: أول قاعدة يطابق
/// نمطها الأساسي الرابط تفوز، مع تخطي قاعدة `https://balanced`
/// الثانوية دائمًا، ولا مطابقة تعني `Default`.
pub fn fp_content_setting_from_rules(
    rules: &[ContentSettingRule<'_>],
    primary_url: SiteUrl<'_>,
) -> ContentSetting {
    for rule in rules {
        if rule.secondary_pattern == BALANCED_RULE_PATTERN {
            continue;
        }
        if rule.primary_pattern.matches(primary_url) {
            return rule.setting;
        }
    }
    ContentSetting::Default
}

/// يقابل `GetBraveWebcompatContentSettingFromRules` فوق قواعد نوع
/// واحد: feature خدمة استثناءات webcompat معطلة أو لا قواعد للنوع
/// يعني `Default`، وغير ذلك أول مطابقة تفوز. بحث الخريطة عن النوع
/// عمل المستدعي؛ `None` يقابل غياب النوع من الخريطة في الأصل.
pub fn webcompat_content_setting_from_rules(
    exceptions_service_feature_enabled: bool,
    rules: Option<&[ContentSettingRule<'_>]>,
    primary_url: SiteUrl<'_>,
) -> ContentSetting {
    if !exceptions_service_feature_enabled {
        return ContentSetting::Default;
    }
    let Some(rules) = rules else {
        return ContentSetting::Default;
    };
    for rule in rules {
        if rule.primary_pattern.matches(primary_url) {
            return rule.setting;
        }
    }
    ContentSetting::Default
}

/// يقابل `ShieldsSettingCounts`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct ShieldsSettingCounts {
    pub allow: i32,
    pub standard: i32,
    pub aggressive: i32,
}

/// يقابل `GetSettingCountFromRules`: قواعد wildcard (الافتراضي
/// العام) لا تُعد، و`Allow` سماح و`Block` عدواني وكل ما عداهما
/// قياسي.
pub fn setting_count_from_rules(rules: &[ContentSettingRule<'_>]) -> ShieldsSettingCounts {
    let mut result = ShieldsSettingCounts::default();
    for rule in rules {
        if rule.primary_pattern.matches_all_hosts() {
            continue;
        }
        match rule.setting {
            ContentSetting::Allow => result.allow += 1,
            ContentSetting::Block => result.aggressive += 1,
            ContentSetting::Default | ContentSetting::Ask => result.standard += 1,
        }
    }
    result
}

/// قاعدة تصفية تجميلية: نمط أساسي وقيمة website setting مخزنة
/// كما يقرأها `CosmeticFilteringSetting::FromValue`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CosmeticFilteringRule<'a> {
    pub primary_pattern: ContentPattern<'a>,
    pub stored: Option<&'a [(&'a str, Option<i32>)]>,
}

/// يقابل `GetSettingCountFromCosmeticFilteringRules`: تخطي wildcard
/// قبل قراءة القيمة (كما في الأصل)، و`Allow` سماح و`Block`
/// عدواني وكل ما عداهما (`BlockThirdParty` و`Default`) قياسي.
pub fn setting_count_from_cosmetic_filtering_rules(
    rules: &[CosmeticFilteringRule<'_>],
) -> ShieldsSettingCounts {
    let mut result = ShieldsSettingCounts::default();
    for rule in rules {
        if rule.primary_pattern.matches_all_hosts() {
            continue;
        }
        match CosmeticFilteringSetting::from_stored(rule.stored) {
            ControlType::Allow => result.allow += 1,
            ControlType::Block => result.aggressive += 1,
            ControlType::BlockThirdParty | ControlType::Default => result.standard += 1,
        }
    }
    result
}

/// يقابل `content_settings::SettingSource` في طبقة Chromium رمزيًا؛
/// قيمه الرقمية ليست في brave-core فلا تُدَّعى هنا.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SettingSource {
    User,
    Extension,
    Policy,
    Supervised,
    InstalledWebApp,
    None,
    AllowList,
    RemoteList,
    OsJavascriptOptimizer,
    Test,
}

/// يقابل `ConvertSettingsSource`. الـ`NOTREACHED` الختامي في الأصل
/// لقيمة خارج التعداد غير قابل للتمثيل في enum Rust.
pub const fn convert_settings_source(source: SettingSource) -> ContentSettingSource {
    match source {
        SettingSource::User => ContentSettingSource::User,
        SettingSource::Extension => ContentSettingSource::Extension,
        SettingSource::Policy => ContentSettingSource::Policy,
        SettingSource::Supervised => ContentSettingSource::Supervised,
        SettingSource::InstalledWebApp => ContentSettingSource::InstalledWebApp,
        SettingSource::None => ContentSettingSource::None,
        SettingSource::AllowList => ContentSettingSource::AllowList,
        SettingSource::RemoteList => ContentSettingSource::RemoteList,
        SettingSource::OsJavascriptOptimizer => ContentSettingSource::OsJavascriptOptimizer,
        SettingSource::Test => ContentSettingSource::Test,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::site::pattern_from_url;

    fn rule<'a>(
        primary: ContentPattern<'a>,
        secondary: ContentPattern<'a>,
        setting: ContentSetting,
    ) -> ContentSettingRule<'a> {
        ContentSettingRule {
            primary_pattern: primary,
            secondary_pattern: secondary,
            setting,
        }
    }

    fn host_pattern(host: &'static str) -> ContentPattern<'static> {
        pattern_from_url(SiteUrl::valid("https", host))
    }

    #[test]
    fn fp_rules_first_match_wins_and_balanced_skipped() {
        let url = SiteUrl::valid("https", "brave.com");
        // لا قواعد: Default.
        assert_eq!(
            fp_content_setting_from_rules(&[], url),
            ContentSetting::Default
        );
        // أول مطابقة تفوز بترتيب القواعد كما أعطتها الخريطة.
        let rules = [
            rule(
                host_pattern("other.com"),
                ContentPattern::WILDCARD,
                ContentSetting::Allow,
            ),
            rule(
                host_pattern("brave.com"),
                ContentPattern::WILDCARD,
                ContentSetting::Block,
            ),
            rule(
                ContentPattern::WILDCARD,
                ContentPattern::WILDCARD,
                ContentSetting::Allow,
            ),
        ];
        assert_eq!(
            fp_content_setting_from_rules(&rules, url),
            ContentSetting::Block
        );
        // قاعدة balanced الثانوية تُتخطى حتى لو طابقت الأساسية.
        let rules = [
            rule(
                host_pattern("brave.com"),
                BALANCED_RULE_PATTERN,
                ContentSetting::Ask,
            ),
            rule(
                host_pattern("brave.com"),
                ContentPattern::WILDCARD,
                ContentSetting::Allow,
            ),
        ];
        assert_eq!(
            fp_content_setting_from_rules(&rules, url),
            ContentSetting::Allow
        );
        // balanced وحدها: لا مطابقة.
        let rules = [rule(
            ContentPattern::WILDCARD,
            BALANCED_RULE_PATTERN,
            ContentSetting::Ask,
        )];
        assert_eq!(
            fp_content_setting_from_rules(&rules, url),
            ContentSetting::Default
        );
        // نمط ثانوي آخر لا يؤثر: الأصل لا يفحصه إلا ضد balanced.
        let rules = [rule(
            host_pattern("brave.com"),
            host_pattern("tracker.example"),
            ContentSetting::Block,
        )];
        assert_eq!(
            fp_content_setting_from_rules(&rules, url),
            ContentSetting::Block
        );
        // scheme النمط الأساسي يدخل المطابقة إن كان دقيقًا.
        let https_only = ContentPattern {
            scheme: "https",
            host: HostPattern::Host("brave.com"),
        };
        let rules = [rule(
            https_only,
            ContentPattern::WILDCARD,
            ContentSetting::Block,
        )];
        assert_eq!(
            fp_content_setting_from_rules(&rules, SiteUrl::valid("http", "brave.com")),
            ContentSetting::Default
        );
        assert_eq!(
            fp_content_setting_from_rules(&rules, url),
            ContentSetting::Block
        );
    }

    #[test]
    fn webcompat_rules_feature_and_presence() {
        let url = SiteUrl::valid("https", "brave.com");
        let rules = [rule(
            host_pattern("brave.com"),
            ContentPattern::WILDCARD,
            ContentSetting::Allow,
        )];
        assert_eq!(
            webcompat_content_setting_from_rules(false, Some(&rules), url),
            ContentSetting::Default
        );
        assert_eq!(
            webcompat_content_setting_from_rules(true, None, url),
            ContentSetting::Default
        );
        assert_eq!(
            webcompat_content_setting_from_rules(true, Some(&rules), url),
            ContentSetting::Allow
        );
        assert_eq!(
            webcompat_content_setting_from_rules(true, Some(&[]), url),
            ContentSetting::Default
        );
        // لا تخطي balanced هنا: الأصل لا يفحص النمط الثانوي أصلًا.
        let rules = [rule(
            host_pattern("brave.com"),
            BALANCED_RULE_PATTERN,
            ContentSetting::Allow,
        )];
        assert_eq!(
            webcompat_content_setting_from_rules(true, Some(&rules), url),
            ContentSetting::Allow
        );
    }

    #[test]
    fn setting_counts_skip_wildcard() {
        let rules = [
            rule(
                ContentPattern::WILDCARD,
                ContentPattern::WILDCARD,
                ContentSetting::Block,
            ),
            rule(
                host_pattern("a.com"),
                ContentPattern::WILDCARD,
                ContentSetting::Allow,
            ),
            rule(
                host_pattern("b.com"),
                ContentPattern::WILDCARD,
                ContentSetting::Block,
            ),
            rule(
                host_pattern("c.com"),
                ContentPattern::WILDCARD,
                ContentSetting::Ask,
            ),
            rule(
                host_pattern("d.com"),
                ContentPattern::WILDCARD,
                ContentSetting::Default,
            ),
            rule(
                host_pattern("e.com"),
                ContentPattern::WILDCARD,
                ContentSetting::Block,
            ),
        ];
        assert_eq!(
            setting_count_from_rules(&rules),
            ShieldsSettingCounts {
                allow: 1,
                standard: 2,
                aggressive: 2
            }
        );
        assert_eq!(
            setting_count_from_rules(&[]),
            ShieldsSettingCounts::default()
        );
    }

    #[test]
    fn cosmetic_setting_counts_skip_wildcard_before_reading() {
        let allow: &[(&str, Option<i32>)] = &[("cosmeticFilteringV2", Some(0))];
        let block: &[(&str, Option<i32>)] = &[("cosmeticFilteringV2", Some(1))];
        let third_party: &[(&str, Option<i32>)] = &[("cosmeticFilteringV2", Some(2))];
        let default: &[(&str, Option<i32>)] = &[("cosmeticFilteringV2", Some(3))];
        let rules = [
            // wildcard تُتخطى قبل قراءة القيمة: بنية غير صالحة هنا
            // لا تنهار في debug لأن الأصل لا يقرأها أصلًا.
            CosmeticFilteringRule {
                primary_pattern: ContentPattern::WILDCARD,
                stored: None,
            },
            CosmeticFilteringRule {
                primary_pattern: host_pattern("a.com"),
                stored: Some(allow),
            },
            CosmeticFilteringRule {
                primary_pattern: host_pattern("b.com"),
                stored: Some(block),
            },
            CosmeticFilteringRule {
                primary_pattern: host_pattern("c.com"),
                stored: Some(third_party),
            },
            CosmeticFilteringRule {
                primary_pattern: host_pattern("d.com"),
                stored: Some(default),
            },
        ];
        assert_eq!(
            setting_count_from_cosmetic_filtering_rules(&rules),
            ShieldsSettingCounts {
                allow: 1,
                standard: 2,
                aggressive: 1
            }
        );
        assert_eq!(
            setting_count_from_cosmetic_filtering_rules(&[]),
            ShieldsSettingCounts::default()
        );
    }

    #[test]
    fn convert_settings_source_all_values() {
        let cases = [
            (SettingSource::User, ContentSettingSource::User, 3),
            (SettingSource::Extension, ContentSettingSource::Extension, 2),
            (SettingSource::Policy, ContentSettingSource::Policy, 1),
            (
                SettingSource::Supervised,
                ContentSettingSource::Supervised,
                6,
            ),
            (
                SettingSource::InstalledWebApp,
                ContentSettingSource::InstalledWebApp,
                7,
            ),
            (SettingSource::None, ContentSettingSource::None, 0),
            (SettingSource::AllowList, ContentSettingSource::AllowList, 4),
            (
                SettingSource::RemoteList,
                ContentSettingSource::RemoteList,
                5,
            ),
            (
                SettingSource::OsJavascriptOptimizer,
                ContentSettingSource::OsJavascriptOptimizer,
                8,
            ),
            (SettingSource::Test, ContentSettingSource::Test, 9),
        ];
        for (source, expected, value) in cases {
            assert_eq!(convert_settings_source(source), expected);
            assert_eq!(expected as i32, value);
        }
    }
}
