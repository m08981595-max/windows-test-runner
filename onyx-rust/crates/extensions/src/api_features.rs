// Copyright (c) 2017 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! تعريفات ميزات API الإضافات الخاصة بـBrave — ترجمة
//! حرفية إلى Rust من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفات:
//! - `common/extensions/api/_api_features.json`
//! - `common/extensions/api/_brave_talk_api_features.json`
//! - `common/extensions/api/_manifest_features.json` (فارغ `{}`)
//! - `common/extensions/api/_behavior_features.json` (فارغ `{}`)
//!
//! القيم والترتيب كما في JSON الأصل. تعليقات الأصل على
//! معرّفات allowlist محفوظة في التوثيق أسفله، ومنها أن
//! `A321D47A...` بصمة SHA1 لمعرّف إضافة Brave المدمجة.
//!
//! ## حدود وعيوب صريحة
//! - في الأصل تُولّد هذه الجداول أدوات Chromium
//!   (`GetBraveAPIFeatures()` في `api_features.h` المولّد،
//!   و`JSONFeatureProviderSource::LoadJSON`)؛ هنا البيانات
//!   نفسها ثابتة، وتسجيلها في `FeatureProvider` عند حد
//!   الربط. غياب مفتاح في JSON (مثل
//!   `component_extensions_auto_granted` في متغير webui)
//!   ممثل بـ`None` لا بقيمة مخترعة.
//! - مخططات API نفسها (`brave_theme.json` و
//!   `web_discovery.json` و`brave_talk.json` في المجلد
//!   نفسه) لم تُترجم بعد — عيب في وثيقة الموجة.

/// متغير ميزة واحد كما في JSON الأصل: مفاتيحه الحاضرة
/// فقط، والغائب `None`/فارغ.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ApiFeatureVariant {
    /// `"channel"`.
    pub channel: &'static str,
    /// `"component_extensions_auto_granted"` إن حضر.
    pub component_extensions_auto_granted: Option<bool>,
    /// `"contexts"`.
    pub contexts: &'static [&'static str],
    /// `"allowlist"` (بصمات SHA1 لمعرّفات الإضافات) إن
    /// حضرت؛ غيابها `None` لا قائمة فارغة (مراجعة 3).
    pub allowlist: Option<&'static [&'static str]>,
    /// `"matches"` إن حضرت؛ غيابها `None` لا قائمة
    /// فارغة (مراجعة 3).
    pub matches: Option<&'static [&'static str]>,
    /// `"dependencies"` إن حضرت.
    pub dependencies: Option<&'static [&'static str]>,
}

/// ميزة API باسمها ومتغيراتها بترتيب الأصل.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ApiFeature {
    pub name: &'static str,
    /// شكل القيمة في JSON الأصل: `true` إن كانت مصفوفة
    /// متغيرات (`braveTheme`) و`false` إن كانت كائنًا
    /// واحدًا (`webDiscovery` و`braveTalk`) — مراجعة 3.
    pub value_is_array: bool,
    pub variants: &'static [ApiFeatureVariant],
}

/// `_api_features.json` كاملًا بترتيبه: `braveTheme` ثم
/// `webDiscovery`.
pub const API_FEATURES: &[ApiFeature] = &[
    ApiFeature {
        name: "braveTheme",
        value_is_array: true,
        variants: &[
            ApiFeatureVariant {
                channel: "stable",
                component_extensions_auto_granted: Some(false),
                contexts: &["privileged_extension"],
                allowlist: Some(&[
                    // braveShields
                    "A321D47A2B4CA86898167A55CA8B2E02385EA7CD",
                    // braveRewards
                    "46E9817CBF915C0D1F6BCCF916C42CC666FF1D64",
                ]),
                matches: None,
                dependencies: None,
            },
            ApiFeatureVariant {
                channel: "stable",
                component_extensions_auto_granted: None,
                contexts: &["webui"],
                allowlist: None,
                matches: Some(&[
                    "chrome://settings/*",
                    "chrome://newtab/*",
                    "chrome://webcompat/*",
                    "chrome://wallet/*",
                    "chrome://wallet-panel.top-chrome/*",
                    "chrome://brave-shields.top-chrome/*",
                    "chrome://rewards-panel.top-chrome/*",
                    "chrome://playlist/*",
                ]),
                dependencies: None,
            },
        ],
    },
    ApiFeature {
        name: "webDiscovery",
        value_is_array: false,
        variants: &[ApiFeatureVariant {
            channel: "stable",
            component_extensions_auto_granted: Some(false),
            contexts: &["privileged_extension"],
            allowlist: Some(&[
                // Web Discovery / Brave Extension
                "A321D47A2B4CA86898167A55CA8B2E02385EA7CD",
                // Web Discovery - Dev Mode/Hot Reload
                "1C66772675E903A8ABF502F539095C4F778A3D31",
            ]),
            matches: None,
            dependencies: None,
        }],
    },
];

/// `_brave_talk_api_features.json` كاملًا: `braveTalk`.
pub const BRAVE_TALK_API_FEATURES: &[ApiFeature] = &[ApiFeature {
    name: "braveTalk",
    value_is_array: false,
    variants: &[ApiFeatureVariant {
        channel: "stable",
        component_extensions_auto_granted: None,
        contexts: &["webui"],
        allowlist: None,
        matches: Some(&["chrome://newtab/*"]),
        dependencies: Some(&[]),
    }],
}];

/// جدول `GetBraveAPIFeatures()` المولّد عند تفعيل
/// `enable_brave_talk`: مصادر `json_features` في
/// `common/extensions/api/BUILD.gn` هي `_api_features.json`
/// ثم `_brave_talk_api_features.json` شرطيًا، فالجدول
/// braveTheme ثم webDiscovery ثم braveTalk بترتيب
/// المصادر (مراجعة 3؛ ترتيب الجدول المولّد نفسه عند
/// حد الربط). بلا التفعيل الجدول [`API_FEATURES`] وحده.
pub const API_FEATURES_WITH_BRAVE_TALK: &[ApiFeature] =
    &[API_FEATURES[0], API_FEATURES[1], BRAVE_TALK_API_FEATURES[0]];

/// `_manifest_features.json`: `{}` في الأصل.
pub const MANIFEST_FEATURES: &[ApiFeature] = &[];

/// `_behavior_features.json`: `{}` في الأصل.
pub const BEHAVIOR_FEATURES: &[ApiFeature] = &[];

#[cfg(test)]
mod tests {
    use super::*;

    // لا اختبار أصلي لملفات JSON هذه؛ الاختبارات من عندنا
    // على القيم والترتيب. اختبار المزوّد الأصلي الذي
    // يتحقق من تسجيل braveTheme وwebDiscovery منعكس في
    // brave_extensions_api_provider.

    #[test]
    fn api_features_literal() {
        assert_eq!(API_FEATURES.len(), 2);
        assert_eq!(API_FEATURES[0].name, "braveTheme");
        assert_eq!(API_FEATURES[0].variants.len(), 2);
        assert_eq!(
            API_FEATURES[0].variants[0].allowlist,
            Some(
                &[
                    "A321D47A2B4CA86898167A55CA8B2E02385EA7CD",
                    "46E9817CBF915C0D1F6BCCF916C42CC666FF1D64"
                ][..]
            )
        );
        // غياب المفتاح None لا قائمة فارغة، وشكل القيمة
        // مصفوفة/كائن كما في JSON (مراجعة 3).
        assert_eq!(API_FEATURES[0].variants[0].matches, None);
        assert_eq!(API_FEATURES[0].variants[1].allowlist, None);
        assert!(API_FEATURES[0].value_is_array);
        assert!(!API_FEATURES[1].value_is_array);
        assert_eq!(
            API_FEATURES[0].variants[0].component_extensions_auto_granted,
            Some(false)
        );
        assert_eq!(API_FEATURES[0].variants[1].contexts, ["webui"]);
        assert_eq!(API_FEATURES[0].variants[1].matches.unwrap().len(), 8);
        assert_eq!(
            API_FEATURES[0].variants[1].matches.unwrap()[0],
            "chrome://settings/*"
        );
        assert_eq!(
            API_FEATURES[0].variants[1].matches.unwrap()[7],
            "chrome://playlist/*"
        );
        assert_eq!(API_FEATURES[1].name, "webDiscovery");
        assert_eq!(API_FEATURES[1].variants.len(), 1);
        assert_eq!(
            API_FEATURES[1].variants[0].allowlist,
            Some(
                &[
                    "A321D47A2B4CA86898167A55CA8B2E02385EA7CD",
                    "1C66772675E903A8ABF502F539095C4F778A3D31"
                ][..]
            )
        );
        for feature in API_FEATURES {
            for variant in feature.variants {
                assert_eq!(variant.channel, "stable");
            }
        }
    }

    #[test]
    fn brave_talk_and_empty_tables_literal() {
        assert_eq!(BRAVE_TALK_API_FEATURES.len(), 1);
        assert_eq!(BRAVE_TALK_API_FEATURES[0].name, "braveTalk");
        let variant = BRAVE_TALK_API_FEATURES[0].variants[0];
        assert_eq!(variant.channel, "stable");
        assert_eq!(variant.contexts, ["webui"]);
        assert_eq!(variant.matches, Some(&["chrome://newtab/*"][..]));
        assert_eq!(variant.allowlist, None);
        assert!(!BRAVE_TALK_API_FEATURES[0].value_is_array);
        assert_eq!(variant.dependencies, Some(&[][..]));
        assert!(MANIFEST_FEATURES.is_empty());
        assert!(BEHAVIOR_FEATURES.is_empty());
        // جدول enable_brave_talk: braveTalk ثالثًا.
        assert_eq!(API_FEATURES_WITH_BRAVE_TALK.len(), 3);
        assert_eq!(API_FEATURES_WITH_BRAVE_TALK[2].name, "braveTalk");
    }
}
