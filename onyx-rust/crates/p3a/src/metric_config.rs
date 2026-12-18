/* Copyright (c) 2024 The Brave Authors. All rights reserved.
 * Copyright (c) 2025 The Brave Authors. All rights reserved.
 * Copyright (c) 2026 The Brave Authors. All rights reserved.
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this file,
 * You can obtain one at https://mozilla.org/MPL/2.0/. */

//! إعداد المقاييس — ترجمة حرفية إلى Rust من brave-core
//! (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفات بترتيب الأصل وقيمها وفروعها حرفيًا:
//! - `components/p3a/metric_config.h`
//! - `components/p3a/metric_config.cc` (جدول أسماء
//!   السمات بترتيب كتابة السورس ودوال القراءة وتسجيل
//!   المحول بترتيب الأصل)
//! - انعكاس `components/p3a/metric_config_unittest.cc`
//!   بحالاته الثلاث بنفس البيانات والتوقعات والترتيب.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `base::JSONValueConverter<T>` و`base::Value`
//!   (Chromium `base/json/json_value_converter.h` و
//!   `base/values.h`، ليستا في اللقطة): تسجيل الحقول
//!   هنا جدول [`REMOTE_METRIC_CONFIG_JSON_FIELDS`]
//!   بترتيب `RegisterJSONConverter` في الأصل، والتحويل
//!   [`convert_remote_metric_config`] يطبق دلالة المحول:
//!   حقل غائب يُتخطى بافتراضيه، وحقل حاضر تفشل قراءته
//!   يُفشل التحويل كله فورًا بترتيب التسجيل (في الأصل
//!   يرمي المستدعي الإعداد كله). بقية دلالة المحول
//!   (أنواع أخرى، أخطاء JSON النصي نفسه) عند حد الربط.
//! - `base::MakeFixedFlatMap` يرتب داخليًا؛ جدول أسماء
//!   السمات محفوظ بترتيب كتابة السورس والبحث عضوية فقط.

use crate::bounds::{DictValue, Value};
use crate::metric_log_type::{string_to_metric_log_type, MetricLogType};

/// يقابل `enum class MetricAttribute` بقيمه وترتيبه؛
/// `kMaxValue = kCustomAttribute` في الأصل يقابله
/// [`MetricAttribute::K_MAX_VALUE`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[allow(clippy::enum_variant_names)]
pub enum MetricAttribute {
    // Default attributes
    /// يقابل `MetricAttribute::kAnswerIndex`.
    KAnswerIndex,
    /// يقابل `MetricAttribute::kVersion`.
    KVersion,
    /// يقابل `MetricAttribute::kYoi`.
    KYoi,
    /// يقابل `MetricAttribute::kChannel`.
    KChannel,
    /// يقابل `MetricAttribute::kPlatform`.
    KPlatform,
    /// يقابل `MetricAttribute::kCountryCode`.
    KCountryCode,
    /// يقابل `MetricAttribute::kWoi`.
    KWoi,
    // Alternative attributes
    /// يقابل `MetricAttribute::kLocaleCountryCode`.
    KLocaleCountryCode,
    /// يقابل `MetricAttribute::kGeneralPlatform`.
    KGeneralPlatform,
    /// يقابل `MetricAttribute::kRegion`.
    KRegion,
    /// يقابل `MetricAttribute::kSubregion`.
    KSubregion,
    /// يقابل `MetricAttribute::kRef`.
    KRef,
    /// يقابل `MetricAttribute::kDateOfInstall`.
    KDateOfInstall,
    /// يقابل `MetricAttribute::kWeekOfActivation`.
    KWeekOfActivation,
    /// يقابل `MetricAttribute::kDateOfActivation`.
    KDateOfActivation,
    /// يقابل `MetricAttribute::kIsBrowserDefault`.
    KIsBrowserDefault,
    /// يقابل `MetricAttribute::kCustomAttribute`.
    KCustomAttribute,
}

impl MetricAttribute {
    /// يقابل `MetricAttribute::kMaxValue =
    /// kCustomAttribute`.
    pub const K_MAX_VALUE: MetricAttribute = MetricAttribute::KCustomAttribute;
}

/// يقابل `kDefaultMetricAttributes` بترتيب الأصل.
pub const K_DEFAULT_METRIC_ATTRIBUTES: [MetricAttribute; 7] = [
    MetricAttribute::KAnswerIndex,
    MetricAttribute::KVersion,
    MetricAttribute::KYoi,
    MetricAttribute::KChannel,
    MetricAttribute::KPlatform,
    MetricAttribute::KCountryCode,
    MetricAttribute::KWoi,
];

/// يقابل `using MetricAttributes =
/// std::array<std::optional<MetricAttribute>, 8>`.
pub type MetricAttributes = [Option<MetricAttribute>; 8];
/// يقابل `using MetricAttributesToAppend =
/// std::array<std::optional<MetricAttribute>, 2>`.
pub type MetricAttributesToAppend = [Option<MetricAttribute>; 2];
/// يقابل `using CustomAttributes =
/// std::array<std::optional<std::string_view>, 4>`.
pub type CustomAttributes = [Option<&'static str>; 4];
/// يقابل `using RemoteCustomAttributes =
/// std::array<std::optional<std::string>, 4>`.
pub type RemoteCustomAttributes = [Option<String>; 4];

/// يقابل `struct MetricConfig` بحقوله وترتيبها
/// وافتراضياتها كما في الأصل.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MetricConfig {
    // Once the metric value has been sent, the value will be removed from the log
    // store
    /// يقابل `ephemeral = false`.
    pub ephemeral: bool,
    // Should only be sent via Nebula
    /// يقابل `nebula = false`.
    pub nebula: bool,
    // Avoid reporting "other" for countries not included in the allowlist
    // and rely on STAR to provide k-anonymity
    /// يقابل `disable_country_strip = false`.
    pub disable_country_strip: bool,
    // Ordered attributes to be included with the metric
    /// يقابل `attributes` بلا افتراضي (فارغ).
    pub attributes: Option<MetricAttributes>,
    // Ordered attributes to be appended to the list of default attributes
    /// يقابل `append_attributes` بمصفوفة فارغة العناصر.
    pub append_attributes: MetricAttributesToAppend,
    // If true, the activation date will be recorded for this metric.
    // Only the first report of the metric will set the activation date
    // accordingly.
    /// يقابل `record_activation_date = false`.
    pub record_activation_date: bool,
    // If provided, the activation date recorded from another metric
    // will be reported.
    /// يقابل `activation_metric_name` بلا افتراضي (فارغ).
    pub activation_metric_name: Option<&'static str>,

    // If specified in a remote configuration, the cadence of the metric will be
    // overridden.
    /// يقابل `cadence` بلا افتراضي (فارغ).
    pub cadence: Option<MetricLogType>,

    // If true, the metric will be prepared and transmitted ahead of non-priority
    // metrics, at an accelerated interval, near the start of each epoch.
    /// يقابل `priority = false`.
    pub priority: bool,

    // Custom attribute key names to include with the metric. Each
    // kCustomAttribute in the attributes list is replaced in order with the next
    // key from this array.
    /// يقابل `custom_attributes` بمصفوفة فارغة العناصر.
    pub custom_attributes: CustomAttributes,
}

impl MetricConfig {
    /// يقابل `MetricConfig{}` بافتراضيات الأصل كلها.
    pub const DEFAULT: MetricConfig = MetricConfig {
        ephemeral: false,
        nebula: false,
        disable_country_strip: false,
        attributes: None,
        append_attributes: [None; 2],
        record_activation_date: false,
        activation_metric_name: None,
        cadence: None,
        priority: false,
        custom_attributes: [None; 4],
    };
}

impl Default for MetricConfig {
    fn default() -> Self {
        MetricConfig::DEFAULT
    }
}

/// This struct is used to store the remote configuration for a metric.
/// The remote configuration is provided by the component updater.
/// يقابل `struct RemoteMetricConfig` بحقوله وترتيبها
/// وافتراضياتها كما في الأصل.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteMetricConfig {
    /// يقابل `ephemeral = EnabledState::kUnspecified`.
    pub ephemeral: EnabledState,
    /// يقابل `nebula = EnabledState::kUnspecified`.
    pub nebula: EnabledState,
    /// يقابل `disable_country_strip =
    /// EnabledState::kUnspecified`.
    pub disable_country_strip: EnabledState,
    /// يقابل `attributes` بلا افتراضي (فارغ).
    pub attributes: Option<MetricAttributes>,
    /// يقابل `append_attributes` بلا افتراضي (فارغ).
    pub append_attributes: Option<MetricAttributesToAppend>,
    /// يقابل `record_activation_date =
    /// EnabledState::kUnspecified`.
    pub record_activation_date: EnabledState,
    /// يقابل `activation_metric_name` بلا افتراضي (فارغ).
    pub activation_metric_name: Option<String>,
    /// يقابل `cadence` بلا افتراضي (فارغ).
    pub cadence: Option<MetricLogType>,
    /// يقابل `custom_attributes` بلا افتراضي (فارغ).
    pub custom_attributes: Option<RemoteCustomAttributes>,
    /// يقابل `priority = EnabledState::kUnspecified`.
    pub priority: EnabledState,
}

/// يقابل `RemoteMetricConfig::EnabledState` بقيمه
/// وترتيبه.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnabledState {
    /// يقابل `EnabledState::kUnspecified`.
    KUnspecified,
    /// يقابل `EnabledState::kFalse`.
    KFalse,
    /// يقابل `EnabledState::kTrue`.
    KTrue,
}

impl Default for RemoteMetricConfig {
    /// يقابل `RemoteMetricConfig::RemoteMetricConfig() =
    /// default` بافتراضيات الحقول في الأصل.
    fn default() -> Self {
        RemoteMetricConfig {
            ephemeral: EnabledState::KUnspecified,
            nebula: EnabledState::KUnspecified,
            disable_country_strip: EnabledState::KUnspecified,
            attributes: None,
            append_attributes: None,
            record_activation_date: EnabledState::KUnspecified,
            activation_metric_name: None,
            cadence: None,
            custom_attributes: None,
            priority: EnabledState::KUnspecified,
        }
    }
}

/// يقابل `kMetricAttributeMap` في النطاق المجهول بترتيب
/// كتابة السورس.
const K_METRIC_ATTRIBUTE_MAP: &[(&str, MetricAttribute)] = &[
    ("answer_index", MetricAttribute::KAnswerIndex),
    ("version", MetricAttribute::KVersion),
    ("yoi", MetricAttribute::KYoi),
    ("channel", MetricAttribute::KChannel),
    ("platform", MetricAttribute::KPlatform),
    ("country_code", MetricAttribute::KCountryCode),
    ("locale_country_code", MetricAttribute::KLocaleCountryCode),
    ("woi", MetricAttribute::KWoi),
    ("general_platform", MetricAttribute::KGeneralPlatform),
    ("region", MetricAttribute::KRegion),
    ("subregion", MetricAttribute::KSubregion),
    ("ref", MetricAttribute::KRef),
    ("dtoi", MetricAttribute::KDateOfInstall),
    ("dtoa", MetricAttribute::KDateOfActivation),
    ("woa", MetricAttribute::KWeekOfActivation),
    ("is_browser_default", MetricAttribute::KIsBrowserDefault),
    ("custom_attribute", MetricAttribute::KCustomAttribute),
];

/// يقابل `GetMetricAttribute(value, field)` في النطاق
/// المجهول بفروعه بترتيب الأصل.
fn get_metric_attribute(value: Option<&Value>, field: &mut Option<MetricAttribute>) -> bool {
    let Some(value) = value else {
        return false;
    };
    if !value.is_string() {
        return false;
    }

    let str_value = value.get_string();
    let attribute = K_METRIC_ATTRIBUTE_MAP
        .iter()
        .find(|(name, _)| *name == str_value)
        .map(|(_, attribute)| attribute);
    let Some(attribute) = attribute else {
        return false;
    };
    *field = Some(*attribute);
    true
}

/// يقابل `GetMetricLogType(value, field)` في النطاق
/// المجهول بفروعه بترتيب الأصل.
fn get_metric_log_type(value: Option<&Value>, field: &mut Option<MetricLogType>) -> bool {
    let Some(value) = value else {
        return false;
    };
    if !value.is_string() {
        return false;
    }

    let log_type = string_to_metric_log_type(value.get_string());
    let Some(log_type) = log_type else {
        return false;
    };
    *field = Some(log_type);
    true
}

/// يقابل قالب `GetMetricAttributes<N>(value, field)` في
/// النطاق المجهول بفروعه بترتيب الأصل، ومنها تجاهل
/// السمات غير المعروفة بلا تقدم في المؤشر والوقوف عند
/// امتلاء المصفوفة.
fn get_metric_attributes<const N: usize>(
    value: Option<&Value>,
    field: &mut Option<[Option<MetricAttribute>; N]>,
) -> bool {
    let Some(value) = value else {
        return false;
    };
    if !value.is_list() {
        return false;
    }

    let mut attributes = [None; N];
    let mut attr_idx = 0usize;
    for item in value.get_list().iter() {
        if attr_idx >= N {
            break;
        }
        if !get_metric_attribute(Some(item), &mut attributes[attr_idx]) {
            // Gracefully ignore unknown attributes.
            // Do not increment attr_idx++, otherwise we'll have a nullopt
            // in the middle of the array.
            continue;
        }
        attr_idx += 1;
    }

    *field = Some(attributes);
    true
}

/// يقابل `GetOptionalString(value, field)` في النطاق
/// المجهول بفروعه بترتيب الأصل.
fn get_optional_string(value: Option<&Value>, field: &mut Option<String>) -> bool {
    let Some(value) = value else {
        return false;
    };
    if !value.is_string() {
        return false;
    }

    *field = Some(value.get_string().to_string());
    true
}

/// يقابل `GetEnabledState(value, field)` في النطاق
/// المجهول بفروعه بترتيب الأصل.
fn get_enabled_state(value: Option<&Value>, field: &mut EnabledState) -> bool {
    let Some(value) = value else {
        return false;
    };
    if !value.is_bool() {
        return false;
    }
    *field = if value.get_bool() {
        EnabledState::KTrue
    } else {
        EnabledState::KFalse
    };
    true
}

/// يقابل `GetCustomAttributes(value, field)` في النطاق
/// المجهول بفروعه بترتيب الأصل، ومنها فشل القراءة كلها
/// عند عنصر غير نصي داخل الحد والوقوف عند أربعة عناصر.
fn get_custom_attributes(
    value: Option<&Value>,
    field: &mut Option<RemoteCustomAttributes>,
) -> bool {
    let Some(value) = value else {
        return false;
    };
    if !value.is_list() {
        return false;
    }

    let list = value.get_list();

    let mut attributes: RemoteCustomAttributes = [None, None, None, None];

    // الأصل محروس بحلقة i < list.size() && i < 4
    // (metric_config.cc:122-126)؛ التكرار هنا بنفس
    // السلوك: وقوف عند أربعة، وfalse عند غير نصي
    // داخل الحد، بلا فهرسة منهية (بند 20).
    for (slot, item) in attributes.iter_mut().zip(list.iter().take(4)) {
        if !item.is_string() {
            return false;
        }
        *slot = Some(item.get_string().to_string());
    }

    *field = Some(attributes);
    true
}

/// أسماء حقول JSON بترتيب تسجيلها في
/// `RemoteMetricConfig::RegisterJSONConverter` في الأصل
/// (انظر رأس الملف لحد المحول).
pub const REMOTE_METRIC_CONFIG_JSON_FIELDS: [&str; 10] = [
    "ephemeral",
    "nebula",
    "disable_country_strip",
    "attributes",
    "append_attributes",
    "record_activation_date",
    "activation_metric_name",
    "cadence",
    "custom_attributes",
    "priority",
];

/// يقابل تطبيق `base::JSONValueConverter<
/// RemoteMetricConfig>` المسجل بـ`RegisterJSONConverter`
/// على قاموس، بترتيب التسجيل في الأصل ودوال القراءة
/// نفسها؛ الحقل الغائب أو الفاشلة قراءته يبقى كما هو
/// (انظر رأس الملف لحد المحول).
pub fn convert_remote_metric_config(dict: &DictValue, config: &mut RemoteMetricConfig) -> bool {
    // دلالة `JSONValueConverter::Convert`: حقل غائب
    // يُتخطى، وحقل حاضر تفشل قراءته يُفشل التحويل كله
    // فورًا (المستدعي في الأصل يرمي الإعداد كله)،
    // والحقول السابقة له بترتيب التسجيل تبقى مطبقة.
    if dict.find("ephemeral").is_some()
        && !get_enabled_state(dict.find("ephemeral"), &mut config.ephemeral)
    {
        return false;
    }
    if dict.find("nebula").is_some() && !get_enabled_state(dict.find("nebula"), &mut config.nebula)
    {
        return false;
    }
    if dict.find("disable_country_strip").is_some()
        && !get_enabled_state(
            dict.find("disable_country_strip"),
            &mut config.disable_country_strip,
        )
    {
        return false;
    }
    if dict.find("attributes").is_some()
        && !get_metric_attributes(dict.find("attributes"), &mut config.attributes)
    {
        return false;
    }
    if dict.find("append_attributes").is_some()
        && !get_metric_attributes(
            dict.find("append_attributes"),
            &mut config.append_attributes,
        )
    {
        return false;
    }
    if dict.find("record_activation_date").is_some()
        && !get_enabled_state(
            dict.find("record_activation_date"),
            &mut config.record_activation_date,
        )
    {
        return false;
    }
    if dict.find("activation_metric_name").is_some()
        && !get_optional_string(
            dict.find("activation_metric_name"),
            &mut config.activation_metric_name,
        )
    {
        return false;
    }
    if dict.find("cadence").is_some()
        && !get_metric_log_type(dict.find("cadence"), &mut config.cadence)
    {
        return false;
    }
    if dict.find("custom_attributes").is_some()
        && !get_custom_attributes(
            dict.find("custom_attributes"),
            &mut config.custom_attributes,
        )
    {
        return false;
    }
    if dict.find("priority").is_some()
        && !get_enabled_state(dict.find("priority"), &mut config.priority)
    {
        return false;
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bounds::ListValue;

    // يقابل ConvertFromDict في النطاق المجهول من اختبار
    // الأصل.
    fn convert_from_dict(dict: DictValue) -> RemoteMetricConfig {
        let mut config = RemoteMetricConfig::default();
        convert_remote_metric_config(&dict, &mut config);
        config
    }

    // انعكاس TEST(P3AMetricConfigTest, CustomAttributesValidList).
    #[test]
    fn custom_attributes_valid_list() {
        let dict = DictValue::new().set(
            "custom_attributes",
            ListValue::new().append("attr_a").append("attr_b"),
        );
        let config = convert_from_dict(dict);
        assert!(config.custom_attributes.is_some());
        let custom_attributes = config.custom_attributes.unwrap();
        assert_eq!(custom_attributes[0].as_deref(), Some("attr_a"));
        assert_eq!(custom_attributes[1].as_deref(), Some("attr_b"));
    }

    // انعكاس TEST(P3AMetricConfigTest, CustomAttributesNonList).
    #[test]
    fn custom_attributes_non_list() {
        // custom_attributes must be a list; a non-list value should leave the field
        // unset.
        let dict = DictValue::new().set("custom_attributes", "not_a_list");
        let config = convert_from_dict(dict);
        assert!(config.custom_attributes.is_none());
    }

    // انعكاس TEST(P3AMetricConfigTest,
    // CustomAttributesListWithNonStringElement).
    #[test]
    fn custom_attributes_list_with_non_string_element() {
        // A list element that is not a string should cause parsing to fail and leave
        // the field unset.
        let dict = DictValue::new().set(
            "custom_attributes",
            ListValue::new().append("valid_attr").append(42),
        );
        let config = convert_from_dict(dict);
        assert!(config.custom_attributes.is_none());
    }

    // من عندنا (مراجعة إصلاحات assert): حالات يميّزها
    // zip/take(4) ولا تغطيها اختبارات الأصل الثلاثة —
    // قائمة فارغة، وأكثر من 4 آخرها غير نصي (الأصل
    // metric_config.cc:122 لا يفحص بعد الرابع).
    #[test]
    fn custom_attributes_empty_and_over_four() {
        let dict = DictValue::new().set("custom_attributes", ListValue::new());
        let config = convert_from_dict(dict);
        assert_eq!(config.custom_attributes, Some([None, None, None, None]));

        let dict = DictValue::new().set(
            "custom_attributes",
            ListValue::new()
                .append("a")
                .append("b")
                .append("c")
                .append("d")
                .append(42),
        );
        let config = convert_from_dict(dict);
        let custom_attributes = config.custom_attributes.unwrap();
        assert_eq!(custom_attributes[0].as_deref(), Some("a"));
        assert_eq!(custom_attributes[1].as_deref(), Some("b"));
        assert_eq!(custom_attributes[2].as_deref(), Some("c"));
        assert_eq!(custom_attributes[3].as_deref(), Some("d"));
    }

    #[test]
    fn defaults_and_attribute_map() {
        // من عندنا: افتراضيات الأصل وجدول الأسماء كاملًا.
        assert_eq!(MetricConfig::default(), MetricConfig::DEFAULT);
        const { assert!(!MetricConfig::DEFAULT.ephemeral) };
        assert_eq!(
            K_DEFAULT_METRIC_ATTRIBUTES,
            [
                MetricAttribute::KAnswerIndex,
                MetricAttribute::KVersion,
                MetricAttribute::KYoi,
                MetricAttribute::KChannel,
                MetricAttribute::KPlatform,
                MetricAttribute::KCountryCode,
                MetricAttribute::KWoi,
            ]
        );
        assert_eq!(
            MetricAttribute::K_MAX_VALUE,
            MetricAttribute::KCustomAttribute
        );
        assert_eq!(K_METRIC_ATTRIBUTE_MAP.len(), 17);
        assert_eq!(REMOTE_METRIC_CONFIG_JSON_FIELDS.len(), 10);
    }

    #[test]
    fn convert_all_field_kinds() {
        // من عندنا: فروع دوال القراءة التي لا يغطيها
        // اختبار الأصل، بنفس قيم الأصل.
        let dict = DictValue::new()
            .set("ephemeral", true)
            .set("nebula", false)
            .set("disable_country_strip", true)
            .set(
                "attributes",
                ListValue::new()
                    .append("answer_index")
                    .append("unknown_attribute")
                    .append("dtoi")
                    .append(42),
            )
            .set(
                "append_attributes",
                ListValue::new()
                    .append("region")
                    .append("ref")
                    .append("woi"),
            )
            .set("record_activation_date", true)
            .set("activation_metric_name", "Brave.Test")
            .set("cadence", "express")
            .set("priority", true);
        let config = convert_from_dict(dict);
        assert_eq!(config.ephemeral, EnabledState::KTrue);
        assert_eq!(config.nebula, EnabledState::KFalse);
        assert_eq!(config.disable_country_strip, EnabledState::KTrue);
        let attributes = config.attributes.unwrap();
        assert_eq!(attributes[0], Some(MetricAttribute::KAnswerIndex));
        // السمة غير المعروفة والعنصر غير النصي يُتجاهلان
        // بلا فجوة.
        assert_eq!(attributes[1], Some(MetricAttribute::KDateOfInstall));
        assert_eq!(attributes[2], None);
        let append_attributes = config.append_attributes.unwrap();
        assert_eq!(append_attributes[0], Some(MetricAttribute::KRegion));
        assert_eq!(append_attributes[1], Some(MetricAttribute::KRef));
        assert_eq!(config.record_activation_date, EnabledState::KTrue);
        assert_eq!(config.activation_metric_name.as_deref(), Some("Brave.Test"));
        assert_eq!(config.cadence, Some(MetricLogType::KExpress));
        assert_eq!(config.priority, EnabledState::KTrue);
    }

    #[test]
    fn convert_rejects_bad_cadence_and_name() {
        // من عندنا: cadence غير معروفة واسم غير نصي
        // يتركان الحقلين كما هما.
        let dict = DictValue::new()
            .set("cadence", "daily")
            .set("activation_metric_name", 42);
        let config = convert_from_dict(dict);
        assert_eq!(config.cadence, None);
        assert_eq!(config.activation_metric_name, None);
    }
    #[test]
    fn convert_failure_is_overall_and_early() {
        // مراجعة 6: فشل حقل حاضر يُفشل Convert كله كما
        // JSONValueConverter في الأصل، والحقول بعده
        // بترتيب التسجيل لا تُطبق.
        let dict = DictValue::new()
            .set("ephemeral", true)
            .set("cadence", "daily")
            .set("priority", true);
        let mut config = RemoteMetricConfig::default();
        assert!(!convert_remote_metric_config(&dict, &mut config));
        assert_eq!(config.ephemeral, EnabledState::KTrue);
        assert_eq!(config.cadence, None);
        assert_eq!(config.priority, EnabledState::KUnspecified);

        let dict = DictValue::new().set("unknown_field", 42);
        let mut config = RemoteMetricConfig::default();
        assert!(convert_remote_metric_config(&dict, &mut config));
    }
}
