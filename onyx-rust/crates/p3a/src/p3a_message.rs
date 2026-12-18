/* Copyright (c) 2021 The Brave Authors. All rights reserved.
 * Copyright (c) 2020 The Brave Authors. All rights reserved.
 * Copyright (c) 2026 The Brave Authors. All rights reserved.
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this file,
 * You can obtain one at https://mozilla.org/MPL/2.0/. */

//! رسالة P3A — ترجمة حرفية إلى Rust من brave-core
//! (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفات بترتيب الأصل وقيمها وفروعها حرفيًا:
//! - `components/p3a/p3a_message.h`
//! - `components/p3a/p3a_message.cc` (الثوابت وقائمتا
//!   الدول بترتيب كتابتهما ودوال التهيئة والتجريد
//!   والتوليد بفروعها وترتيبها)
//! - انعكاس `components/p3a/p3a_message_unittest.cc`
//!   بحالتيه (`Basic` و`CustomAttributes`) بنفس
//!   البيانات والتوقعات والترتيب؛ وقت التثبيت
//!   `2020-01-01` وقناة `release` كما الأصل، والآن
//!   ثابت بعد أكثر من 31 يومًا فيبقى `dtoi|none` كما
//!   توقع الأصل.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - مدخلات التهيئة العالمية في الأصل وسيطات صريحة في
//!   [`MessageMetainfoInitInputs`]:
//!   `brave_stats::GetPlatformIdentifier()` و
//!   `GetGeneralPlatformIdentifier()` (مترجمتان في
//!   [`crate::brave_stats_updater_util`])، و
//!   `version_info::GetBraveVersionWithoutChromiumMajorVersion()`
//!   (مكوّن آخر لم يُترجم بعد)، و
//!   `base::CountryCodeForCurrentTimezone()` و
//!   `country_codes::GetCurrentCountryID()` (Chromium،
//!   ليستا في اللقطة). ترتيب التهيئة وفروعها كما
//!   الأصل.
//! - `PrefService* local_state_` لا يُحتفظ به مؤشرًا؛
//!   يمرَّر عند كل قراءة كما يقرأه الأصل حيًا، وغيابه
//!   `None` في `InitRef` كما فحص الأصل. شرط
//!   `BUILDFLAG(IS_IOS)` وسيط صريح `is_ios` بفرعيه
//!   (الإحالة وقراءة بلد المنطقة الزمنية).
//! - `base::Time::Now()` ساعة حد تمرَّر قيمتها صراحة
//!   لـ`Update` وتوليد الرسالة (فحص حد 31 يومًا).
//! - `base::ToUpperASCII` و`base::SplitString(...,
//!   TRIM_WHITESPACE, SPLIT_WANT_ALL)` و`base::JoinString`
//!   و`base::NumberToString` و`base::ToString(bool)`
//!   و`absl::StrFormat("%d-%02d-%02d")` (Chromium و
//!   abseil، ليستا في اللقطة): دلالاتها بقدر ما
//!   يستعمله الملف (تكبير ASCII، تقسيم على `.` مع
//!   تشذيب وإبقاء الفارغ، وصل بفاصل، أرقام عشرية،
//!   `true`/`false`، تاريخ بصيغة الأصل).
//! - `base::ValueToTime` عند حد [`crate::bounds`]
//!   لقيم قاموس تواريخ التفعيل.
//! - `VLOG(2)` في آخر `Init` تسجيل تشخيصي لا مقابل له.
//!
//! ## بند 19 — `DCHECK_GE(dtoi_exploded.year, 999)`
//! يقابله `debug_assert!` كما يطلب البند؛ لا إيقاف
//! فوري لأخطاء عادية في بقية الفروع.

use crate::bounds::{value_to_time, PrefService, Time, TimeDelta};
use crate::brave_stats_updater_util::{get_iso_week_number, get_last_monday_time};
use crate::metric_config::{MetricAttribute, MetricConfig, K_DEFAULT_METRIC_ATTRIBUTES};
use crate::pref_names::{K_ACTIVATION_DATES_DICT_PREF, K_CUSTOM_ATTRIBUTES_DICT_PREF};
use crate::region::{get_region_identifiers, RegionIdentifiers};
use crate::uploader::K_P3A_CREATIVE_UPLOAD_TYPE;

/// يقابل `kP3AMessageNebulaNameValueSeparator`.
pub const K_P3A_MESSAGE_NEBULA_NAME_VALUE_SEPARATOR: &str = "=";
/// يقابل `kP3AMessageConstellationKeyValueSeparator`.
pub const K_P3A_MESSAGE_CONSTELLATION_KEY_VALUE_SEPARATOR: &str = "|";
/// يقابل `kP3AMessageConstellationLayerSeparator`.
pub const K_P3A_MESSAGE_CONSTELLATION_LAYER_SEPARATOR: &str = ";";

const K_METRIC_NAME_ATTRIBUTE_NAME: &str = "metric_name";
const K_METRIC_VALUE_ATTRIBUTE_NAME: &str = "metric_value";
const K_METRIC_NAME_AND_VALUE_ATTRIBUTE_NAME: &str = "metric_name_and_value";
const K_PLATFORM_ATTRIBUTE_NAME: &str = "platform";
const K_GENERAL_PLATFORM_ATTRIBUTE_NAME: &str = "general_platform";
const K_CHANNEL_ATTRIBUTE_NAME: &str = "channel";
const K_WOI_ATTRIBUTE_NAME: &str = "woi";
const K_YOI_ATTRIBUTE_NAME: &str = "yoi";
const K_DATE_OF_INSTALL_ATTRIBUTE_NAME: &str = "dtoi";
const K_WEEK_OF_ACTIVATION_ATTRIBUTE_NAME: &str = "woa";
const K_DATE_OF_ACTIVATION_ATTRIBUTE_NAME: &str = "dtoa";
const K_COUNTRY_CODE_ATTRIBUTE_NAME: &str = "country_code";
const K_VERSION_ATTRIBUTE_NAME: &str = "version";
const K_REGION_ATTRIBUTE_NAME: &str = "region";
const K_SUBREGION_ATTRIBUTE_NAME: &str = "subregion";
const K_REF_ATTRIBUTE_NAME: &str = "ref";
const K_IS_BROWSER_DEFAULT_ATTRIBUTE_NAME: &str = "is_default";

const K_CUSTOM_ATTRIBUTE_KEY_PREFIX: &str = "custom_";
const K_ORGANIC_REF_PREFIX: &str = "BRV";
const K_NONE: &str = "none";
const K_REF_OTHER: &str = "other";

/// يقابل `kReferralPromoCode` من
/// `components/brave_referrals/common/pref_names.h` كما
/// يستعمله هذا الملف فقط.
const K_REFERRAL_PROMO_CODE: &str = "brave.referral.promo_code";

/// يقابل `kLinuxCountries` بترتيب كتابة السورس.
const K_LINUX_COUNTRIES: [&str; 20] = [
    "US", "FR", "DE", "GB", "IN", "BR", "PL", "NL", "ES", "CA", "IT", "AU", "MX", "CH", "RU", "ZA",
    "SE", "BE", "JP", "AT",
];

/// يقابل `kNotableCountries` بترتيب كتابة السورس.
const K_NOTABLE_COUNTRIES: [&str; 41] = [
    "US", "FR", "PH", "GB", "IN", "DE", "BR", "CA", "IT", "ES", "NL", "MX", "AU", "RU", "JP", "PL",
    "ID", "KR", "AR", "AT", "BD", "CH", "CL", "CO", "DZ", "EC", "EG", "IE", "MA", "MY", "NP", "PE",
    "PK", "PT", "RO", "SA", "TH", "TR", "TW", "VN", "ZA",
];

/// يقابل `kDateOmissionThreshold = base::Days(31)`.
const K_DATE_OMISSION_THRESHOLD: TimeDelta = TimeDelta::days(31);

/// مدخلات تهيئة [`MessageMetainfo`] العالمية في الأصل
/// وسيطات صريحة (انظر رأس الملف).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MessageMetainfoInitInputs {
    /// يقابل `brave_stats::GetPlatformIdentifier()`.
    pub platform: String,
    /// يقابل `brave_stats::GetGeneralPlatformIdentifier()`.
    pub general_platform: String,
    /// يقابل
    /// `version_info::GetBraveVersionWithoutChromiumMajorVersion()`.
    pub full_version: String,
    /// يقابل `base::CountryCodeForCurrentTimezone()` قبل
    /// `base::ToUpperASCII` في الأصل.
    pub country_code_from_timezone: String,
    /// يقابل
    /// `country_codes::GetCurrentCountryID().CountryCode()`.
    pub country_code_from_locale: String,
    /// يقابل `BUILDFLAG(IS_IOS)`.
    pub is_ios: bool,
}

/// يقابل `class MessageMetainfo` بحقولها وترتيبها كما
/// في الأصل، عدا مؤشر خدمة الـprefs (انظر رأس الملف).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MessageMetainfo {
    platform: String,
    general_platform: String,
    version: String,
    channel: String,
    date_of_install: Time,
    date_of_survey: Time,
    woi: i32, // Week of install. Remove this occasionally and extract from above.
    country_code_from_timezone: String,
    country_code_from_timezone_raw: String,
    country_code_from_locale: String,
    country_code_from_locale_raw: String,
    region_identifiers: RegionIdentifiers,
    // May contain 'none', a 'BRV'-prefixed refcode, or 'other'.
    ref_code: String,
    is_browser_default: Option<bool>,
    // شرط BUILDFLAG(IS_IOS) محفوظ على النسخة لأن فروع
    // الأصل تقرأه في InitRef وGetCountryCodeForNormalMetrics؛
    // لا مقابل له في حقول الأصل.
    is_ios: bool,
}

impl Default for MessageMetainfo {
    /// يقابل `MessageMetainfo::MessageMetainfo() =
    /// default`: نصوص فارغة وأوقات فارغة و`woi` غير
    /// مهيأ في الأصل يقابله صفر هنا.
    fn default() -> Self {
        MessageMetainfo {
            platform: String::new(),
            general_platform: String::new(),
            version: String::new(),
            channel: String::new(),
            date_of_install: Time::NULL,
            date_of_survey: Time::NULL,
            woi: 0,
            country_code_from_timezone: String::new(),
            country_code_from_timezone_raw: String::new(),
            country_code_from_locale: String::new(),
            country_code_from_locale_raw: String::new(),
            region_identifiers: RegionIdentifiers {
                region: "",
                sub_region: "",
            },
            ref_code: String::new(),
            is_browser_default: None,
            is_ios: false,
        }
    }
}

fn format_utc_date_from_exploded(exploded: &crate::bounds::Exploded) -> String {
    // absl::StrFormat("%d-%02d-%02d", year, month,
    // day_of_month)
    format!(
        "{}-{:02}-{:02}",
        exploded.year, exploded.month, exploded.day_of_month
    )
}

fn format_utc_date_from_time(time: Time) -> String {
    format_utc_date_from_exploded(&time.utc_explode())
}

fn should_include_date(time: Time, now: Time) -> bool {
    (now - time) < K_DATE_OMISSION_THRESHOLD
}

fn infer_activation_date(
    meta: &MessageMetainfo,
    local_state: &dyn PrefService,
    metric_config: Option<&MetricConfig>,
    metric_name: &str,
    truncate_to_week: bool,
    now: Time,
) -> String {
    let mut activation_metric_name = metric_name;
    if let Some(metric_config) = metric_config {
        if let Some(name) = metric_config.activation_metric_name {
            activation_metric_name = name;
        }
    }
    let activation_date = meta.get_activation_date(local_state, activation_metric_name);
    let Some(mut activation_date) = activation_date else {
        return K_NONE.to_string();
    };
    if !should_include_date(activation_date, now) {
        return K_NONE.to_string();
    }
    if truncate_to_week {
        activation_date = get_last_monday_time(activation_date);
    }
    format_utc_date_from_time(activation_date)
}

fn fetch_custom_attribute(
    meta: &MessageMetainfo,
    local_state: &dyn PrefService,
    metric_config: Option<&MetricConfig>,
    custom_attr_index: usize,
) -> Option<[String; 2]> {
    let metric_config = metric_config?;
    if custom_attr_index >= metric_config.custom_attributes.len() {
        return None;
    }
    let key = metric_config.custom_attributes[custom_attr_index]?;
    let value = meta.get_custom_attribute(local_state, key)?;
    Some([format!("{K_CUSTOM_ATTRIBUTE_KEY_PREFIX}{key}"), value])
}

#[allow(clippy::too_many_arguments)]
fn populate_constellation_attributes(
    metric_name: &str,
    metric_value: u64,
    meta: &MessageMetainfo,
    local_state: &dyn PrefService,
    metric_config: Option<&MetricConfig>,
    attributes_to_load: &[MetricAttribute],
    is_creative: bool,
    now: Time,
) -> Vec<[String; 2]> {
    let dtoi_exploded = meta.date_of_install.utc_explode();
    debug_assert!(dtoi_exploded.year >= 999);

    let mut attributes: Vec<[String; 2]> = if metric_config.is_some_and(|c| c.nebula) {
        vec![[
            K_METRIC_NAME_AND_VALUE_ATTRIBUTE_NAME.to_string(),
            // base::JoinString({metric_name,
            // NumberToString(metric_value)},
            // kP3AMessageNebulaNameValueSeparator)
            format!("{metric_name}{K_P3A_MESSAGE_NEBULA_NAME_VALUE_SEPARATOR}{metric_value}"),
        ]]
    } else {
        vec![[
            K_METRIC_NAME_ATTRIBUTE_NAME.to_string(),
            metric_name.to_string(),
        ]]
    };
    let mut attribute_value: String;
    let mut custom_attr_index = 0usize;

    for attribute in attributes_to_load {
        match attribute {
            MetricAttribute::KAnswerIndex => {
                if metric_config.is_some_and(|c| c.nebula) {
                    continue;
                }
                attributes.push([
                    K_METRIC_VALUE_ATTRIBUTE_NAME.to_string(),
                    metric_value.to_string(),
                ]);
            }
            MetricAttribute::KVersion => {
                if is_creative {
                    continue;
                }
                attributes.push([K_VERSION_ATTRIBUTE_NAME.to_string(), meta.version.clone()]);
            }
            MetricAttribute::KYoi => {
                if is_creative {
                    continue;
                }
                attributes.push([
                    K_YOI_ATTRIBUTE_NAME.to_string(),
                    dtoi_exploded.year.to_string(),
                ]);
            }
            MetricAttribute::KChannel => {
                attributes.push([K_CHANNEL_ATTRIBUTE_NAME.to_string(), meta.channel.clone()]);
            }
            MetricAttribute::KPlatform => {
                attributes.push([K_PLATFORM_ATTRIBUTE_NAME.to_string(), meta.platform.clone()]);
            }
            MetricAttribute::KCountryCode => {
                if is_creative {
                    attribute_value = meta.country_code_from_locale_raw.clone();
                } else {
                    attribute_value = meta
                        .get_country_code_for_normal_metrics(
                            metric_config.is_some_and(|c| c.disable_country_strip),
                            false,
                            meta.is_ios,
                        )
                        .to_string();
                }
                attributes.push([K_COUNTRY_CODE_ATTRIBUTE_NAME.to_string(), attribute_value]);
            }
            MetricAttribute::KLocaleCountryCode => {
                attribute_value = meta
                    .get_country_code_for_normal_metrics(
                        metric_config.is_some_and(|c| c.disable_country_strip),
                        true,
                        meta.is_ios,
                    )
                    .to_string();
                attributes.push([K_COUNTRY_CODE_ATTRIBUTE_NAME.to_string(), attribute_value]);
            }
            MetricAttribute::KWoi => {
                if is_creative {
                    continue;
                }
                attributes.push([K_WOI_ATTRIBUTE_NAME.to_string(), meta.woi.to_string()]);
            }
            MetricAttribute::KDateOfInstall => {
                attribute_value = K_NONE.to_string();
                if should_include_date(meta.date_of_install, now) {
                    attribute_value = format_utc_date_from_exploded(&dtoi_exploded);
                }
                attributes.push([
                    K_DATE_OF_INSTALL_ATTRIBUTE_NAME.to_string(),
                    attribute_value,
                ]);
            }
            MetricAttribute::KWeekOfActivation => {
                attribute_value =
                    infer_activation_date(meta, local_state, metric_config, metric_name, true, now);
                attributes.push([
                    K_WEEK_OF_ACTIVATION_ATTRIBUTE_NAME.to_string(),
                    attribute_value,
                ]);
            }
            MetricAttribute::KDateOfActivation => {
                attribute_value = infer_activation_date(
                    meta,
                    local_state,
                    metric_config,
                    metric_name,
                    false,
                    now,
                );
                attributes.push([
                    K_DATE_OF_ACTIVATION_ATTRIBUTE_NAME.to_string(),
                    attribute_value,
                ]);
            }
            MetricAttribute::KGeneralPlatform => {
                attributes.push([
                    K_GENERAL_PLATFORM_ATTRIBUTE_NAME.to_string(),
                    meta.general_platform.clone(),
                ]);
            }
            MetricAttribute::KRegion => {
                attributes.push([
                    K_REGION_ATTRIBUTE_NAME.to_string(),
                    meta.region_identifiers.region.to_string(),
                ]);
            }
            MetricAttribute::KSubregion => {
                attributes.push([
                    K_SUBREGION_ATTRIBUTE_NAME.to_string(),
                    meta.region_identifiers.sub_region.to_string(),
                ]);
            }
            MetricAttribute::KRef => {
                attributes.push([K_REF_ATTRIBUTE_NAME.to_string(), meta.ref_code.clone()]);
            }
            MetricAttribute::KIsBrowserDefault => {
                attributes.push([
                    K_IS_BROWSER_DEFAULT_ATTRIBUTE_NAME.to_string(),
                    // base::ToString(bool)
                    meta.is_browser_default.unwrap_or(false).to_string(),
                ]);
            }
            MetricAttribute::KCustomAttribute => {
                let index = custom_attr_index;
                custom_attr_index += 1;
                if let Some(attr) = fetch_custom_attribute(meta, local_state, metric_config, index)
                {
                    attributes.push(attr);
                }
            }
        }
    }
    attributes
}

impl MessageMetainfo {
    /// يقابل `MessageMetainfo()` الافتراضي.
    pub fn new() -> Self {
        MessageMetainfo::default()
    }

    /// يقابل `Init(local_state, brave_channel,
    /// first_run_time)` بترتيب خطوات الأصل؛ المدخلات
    /// العالمية والساعة وسيطات صريحة (انظر رأس الملف).
    pub fn init(
        &mut self,
        local_state: Option<&dyn PrefService>,
        brave_channel: String,
        first_run_time: Time,
        inputs: MessageMetainfoInitInputs,
        now: Time,
    ) {
        self.is_ios = inputs.is_ios;
        self.platform = inputs.platform;
        self.general_platform = inputs.general_platform;
        self.channel = brave_channel;
        self.init_version(&inputs.full_version);
        self.init_ref(local_state);

        self.date_of_install = first_run_time;
        self.woi = get_iso_week_number(self.date_of_install);

        // base::ToUpperASCII(CountryCodeForCurrentTimezone())
        self.country_code_from_timezone_raw =
            inputs.country_code_from_timezone.to_ascii_uppercase();
        self.country_code_from_locale_raw = inputs.country_code_from_locale;
        self.country_code_from_timezone = self.country_code_from_timezone_raw.clone();
        self.country_code_from_locale = self.country_code_from_locale_raw.clone();

        self.region_identifiers = get_region_identifiers(self.get_country_code_for_normal_metrics(
            true,
            false,
            self.is_ios,
        ));

        self.maybe_strip_country();

        self.update(local_state, now);
    }

    /// يقابل `Update()`؛ الساعة وخدمة الـprefs وسيطان
    /// صريحان (انظر رأس الملف).
    pub fn update(&mut self, local_state: Option<&dyn PrefService>, now: Time) {
        self.date_of_survey = now;
        self.init_ref(local_state);
    }

    // Used to report major/minor version numbers to reduce amount of
    // Constellation tags
    fn init_version(&mut self, full_version: &str) {
        // base::SplitString(full_version, ".",
        // TRIM_WHITESPACE, SPLIT_WANT_ALL)
        // TRIM_WHITESPACE في الأصل مسافات ASCII فقط،
        // لا تشذيب Unicode.
        let version_numbers: Vec<&str> = full_version
            .split('.')
            .map(|piece| piece.trim_matches(|c| matches!(c, ' ' | '\t' | '\r' | '\n')))
            .collect();
        if version_numbers.len() <= 2 {
            self.version = full_version.to_string();
        } else {
            self.version = format!("{}.{}", version_numbers[0], version_numbers[1]);
        }
    }

    fn init_ref(&mut self, local_state: Option<&dyn PrefService>) {
        let mut referral_code = String::new();
        if !self.is_ios {
            if let Some(local_state) = local_state {
                if local_state.has_pref_path(K_REFERRAL_PROMO_CODE) {
                    referral_code = local_state.get_string(K_REFERRAL_PROMO_CODE);
                }
            }
        }
        if referral_code.is_empty() {
            self.ref_code = K_NONE.to_string();
        } else if referral_code.starts_with(K_ORGANIC_REF_PREFIX) {
            self.ref_code = referral_code;
        } else {
            self.ref_code = K_REF_OTHER.to_string();
        }
    }

    // Ensures that country represent the big enough cohort to
    // maximize STAR recovery rate for the country code & week of install
    // attributes.
    fn maybe_strip_country(&mut self) {
        const K_COUNTRY_OTHER: &str = "other";

        if self.platform == "linux-bc" {
            // If we have more than 3/0.05 = 60 users in a country for
            // a week of install, we can send country.
            if !K_LINUX_COUNTRIES.contains(&self.country_code_from_timezone.as_str()) {
                self.country_code_from_timezone = K_COUNTRY_OTHER.to_string();
            }
        } else {
            // Now the minimum platform is MacOS at ~3%, so cut off for a group under
            // here becomes 3/(0.05*0.03) = 2000.
            if !K_NOTABLE_COUNTRIES.contains(&self.country_code_from_timezone.as_str()) {
                self.country_code_from_timezone = K_COUNTRY_OTHER.to_string();
            }
            if !K_NOTABLE_COUNTRIES.contains(&self.country_code_from_locale.as_str()) {
                self.country_code_from_locale = K_COUNTRY_OTHER.to_string();
            }
        }
    }

    /// يقابل `GetCountryCodeForNormalMetrics(raw,
    /// is_locale)` بفرعي شرط iOS كما الأصل؛ الشرط وسيط
    /// صريح (انظر رأس الملف).
    pub fn get_country_code_for_normal_metrics(
        &self,
        raw: bool,
        is_locale: bool,
        is_ios: bool,
    ) -> &str {
        if is_locale {
            if raw {
                return &self.country_code_from_locale_raw;
            }
            return &self.country_code_from_locale;
        }

        if is_ios {
            if raw {
                &self.country_code_from_locale_raw
            } else {
                &self.country_code_from_locale
            }
        } else if raw {
            &self.country_code_from_timezone_raw
        } else {
            &self.country_code_from_timezone
        }
    }

    /// يقابل `SetIsBrowserDefault(is_default)`.
    pub fn set_is_browser_default(&mut self, is_default: bool) {
        self.is_browser_default = Some(is_default);
    }

    /// يقابل `is_browser_default()`.
    pub fn is_browser_default(&self) -> Option<bool> {
        self.is_browser_default
    }

    /// يقابل `GetActivationDate(histogram_name)` بفرعه
    /// كما الأصل؛ خدمة الـprefs وسيط صريح.
    pub fn get_activation_date(
        &self,
        local_state: &dyn PrefService,
        histogram_name: &str,
    ) -> Option<Time> {
        let activation_dates = local_state.get_dict(K_ACTIVATION_DATES_DICT_PREF);

        let time_val = activation_dates.find(histogram_name)?;
        value_to_time(time_val)
    }

    /// يقابل `GetCustomAttribute(attribute_name)` بفرعه
    /// كما الأصل؛ خدمة الـprefs وسيط صريح.
    pub fn get_custom_attribute(
        &self,
        local_state: &dyn PrefService,
        attribute_name: &str,
    ) -> Option<String> {
        let value = local_state
            .get_dict(K_CUSTOM_ATTRIBUTES_DICT_PREF)
            .find_string(attribute_name);
        match value {
            Some(value) if !value.is_empty() => Some(value.to_string()),
            _ => None,
        }
    }

    /// يقابل `platform()`.
    pub fn platform(&self) -> &str {
        &self.platform
    }

    /// يقابل `general_platform()`.
    pub fn general_platform(&self) -> &str {
        &self.general_platform
    }

    /// يقابل `channel()`.
    pub fn channel(&self) -> &str {
        &self.channel
    }

    /// يقابل `version()`.
    pub fn version(&self) -> &str {
        &self.version
    }

    /// يقابل `country_code_from_locale_raw()`.
    pub fn country_code_from_locale_raw(&self) -> &str {
        &self.country_code_from_locale_raw
    }

    /// يقابل `ref()`.
    pub fn ref_code(&self) -> &str {
        &self.ref_code
    }

    /// يقابل `region_identifiers()`.
    pub fn region_identifiers(&self) -> RegionIdentifiers {
        self.region_identifiers
    }

    /// يقابل `date_of_install()`.
    pub fn date_of_install(&self) -> Time {
        self.date_of_install
    }

    /// يقابل `date_of_survey()`.
    pub fn date_of_survey(&self) -> Time {
        self.date_of_survey
    }

    /// يقابل `woi()`.
    pub fn woi(&self) -> i32 {
        self.woi
    }
}

/// يقابل `GenerateP3AConstellationMessage(metric_name,
/// metric_value, meta, upload_type, metric_config)`
/// بفروعه وترتيبه كما الأصل؛ خدمة الـprefs والساعة
/// وسيطان صريحان (انظر رأس الملف).
pub fn generate_p3a_constellation_message(
    metric_name: &str,
    metric_value: u64,
    meta: &MessageMetainfo,
    local_state: &dyn PrefService,
    upload_type: &str,
    metric_config: Option<&MetricConfig>,
    now: Time,
) -> String {
    let mut attributes_to_load: Vec<MetricAttribute> = Vec::new();
    if let Some(attributes) = metric_config.and_then(|config| config.attributes) {
        for attr in attributes.into_iter().flatten() {
            attributes_to_load.push(attr);
        }
    } else {
        attributes_to_load.extend_from_slice(&K_DEFAULT_METRIC_ATTRIBUTES);
        if let Some(metric_config) = metric_config {
            if !metric_config.append_attributes.is_empty() {
                for attr in metric_config.append_attributes.into_iter().flatten() {
                    attributes_to_load.push(attr);
                }
            }
        }
    }

    let attributes = populate_constellation_attributes(
        metric_name,
        metric_value,
        meta,
        local_state,
        metric_config,
        &attributes_to_load,
        upload_type == K_P3A_CREATIVE_UPLOAD_TYPE,
        now,
    );

    let serialized_attributes: Vec<String> = attributes
        .iter()
        .map(|attr| {
            // base::JoinString(attr,
            // kP3AMessageConstellationKeyValueSeparator)
            format!(
                "{}{K_P3A_MESSAGE_CONSTELLATION_KEY_VALUE_SEPARATOR}{}",
                attr[0], attr[1]
            )
        })
        .collect();

    // base::JoinString(serialized_attributes,
    // kP3AMessageConstellationLayerSeparator)
    serialized_attributes.join(K_P3A_MESSAGE_CONSTELLATION_LAYER_SEPARATOR)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bounds::{
        time_to_value, DictValue, Exploded, PrefRegistrySimple, TestingPrefServiceSimple,
    };
    use crate::uploader::K_P3A_UPLOAD_TYPE;

    const K_TEST_METRIC_NAME: &str = "Brave.Test.Message";
    const K_TEST_METRIC_VALUE: u64 = 3;

    fn time_from_utc(year: i32, month: i32, day: i32) -> Time {
        Time::from_utc_exploded(&Exploded {
            year,
            month,
            day_of_month: day,
            ..Exploded::default()
        })
        .unwrap()
    }

    // يقابل P3AMessageTest::SetUp: تسجيل قاموسي
    // التفعيل والسمات وكود الإحالة، وتهيئة meta بقناة
    // release ووقت تثبيت 2020-01-01. مدخلات المنصة
    // والإصدار والبلد بدائل حد لا تؤثر في توقعات
    // الحالتين، والآن بعد أكثر من 31 يومًا من التثبيت.
    struct P3AMessageTest {
        local_state: TestingPrefServiceSimple,
        meta: MessageMetainfo,
        now: Time,
    }

    impl P3AMessageTest {
        fn new() -> Self {
            let mut local_state = TestingPrefServiceSimple::new();
            local_state
                .registry()
                .register_dictionary_pref(K_ACTIVATION_DATES_DICT_PREF, DictValue::new());
            local_state
                .registry()
                .register_dictionary_pref(K_CUSTOM_ATTRIBUTES_DICT_PREF, DictValue::new());
            local_state
                .registry()
                .register_string_pref(K_REFERRAL_PROMO_CODE, "");

            let install_time = time_from_utc(2020, 1, 1);
            let now = time_from_utc(2020, 3, 1);
            let mut meta = MessageMetainfo::new();
            meta.init(
                Some(&local_state),
                "release".to_string(),
                install_time,
                MessageMetainfoInitInputs {
                    platform: "linux-bc".to_string(),
                    general_platform: "linux".to_string(),
                    full_version: "1.104.1".to_string(),
                    country_code_from_timezone: "US".to_string(),
                    country_code_from_locale: "US".to_string(),
                    is_ios: false,
                },
                now,
            );
            P3AMessageTest {
                local_state,
                meta,
                now,
            }
        }
    }

    // Verifies GenerateP3AConstellationMessage serializes metric name, value, and
    // channel correctly using fully deterministic attributes.
    // انعكاس TEST_F(P3AMessageTest, Basic).
    #[test]
    fn basic() {
        let test = P3AMessageTest::new();
        let config = MetricConfig {
            attributes: Some([
                Some(MetricAttribute::KAnswerIndex),
                Some(MetricAttribute::KChannel),
                Some(MetricAttribute::KDateOfInstall),
                None,
                None,
                None,
                None,
                None,
            ]),
            ..MetricConfig::DEFAULT
        };

        let message = generate_p3a_constellation_message(
            K_TEST_METRIC_NAME,
            K_TEST_METRIC_VALUE,
            &test.meta,
            &test.local_state,
            K_P3A_UPLOAD_TYPE,
            Some(&config),
            test.now,
        );

        assert_eq!(
            message,
            "metric_name|Brave.Test.Message\
             ;metric_value|3\
             ;channel|release\
             ;dtoi|none"
        );

        let null_attr_config = MetricConfig {
            attributes: Some([
                Some(MetricAttribute::KAnswerIndex),
                None,
                Some(MetricAttribute::KChannel),
                Some(MetricAttribute::KDateOfInstall),
                None,
                None,
                None,
                None,
            ]),
            ..MetricConfig::DEFAULT
        };

        let message_null_attr = generate_p3a_constellation_message(
            K_TEST_METRIC_NAME,
            K_TEST_METRIC_VALUE,
            &test.meta,
            &test.local_state,
            K_P3A_UPLOAD_TYPE,
            Some(&null_attr_config),
            test.now,
        );

        assert_eq!(
            message_null_attr,
            "metric_name|Brave.Test.Message\
             ;metric_value|3\
             ;channel|release\
             ;dtoi|none"
        );
    }

    // Verifies that custom attributes are included with the "custom_" prefix, and
    // that missing attributes are not included in the message.
    // انعكاس TEST_F(P3AMessageTest, CustomAttributes).
    #[test]
    fn custom_attributes() {
        let mut test = P3AMessageTest::new();
        {
            let update = test
                .local_state
                .scoped_dict_pref_update(K_CUSTOM_ATTRIBUTES_DICT_PREF);
            update.set_in_place("color", "blue");
            update.set_in_place("size", "large");
        }

        let config = MetricConfig {
            attributes: Some([
                Some(MetricAttribute::KAnswerIndex),
                Some(MetricAttribute::KCustomAttribute),
                Some(MetricAttribute::KCustomAttribute),
                Some(MetricAttribute::KDateOfInstall),
                None,
                None,
                None,
                None,
            ]),
            custom_attributes: [Some("color"), Some("size"), None, None],
            ..MetricConfig::DEFAULT
        };

        let message = generate_p3a_constellation_message(
            K_TEST_METRIC_NAME,
            K_TEST_METRIC_VALUE,
            &test.meta,
            &test.local_state,
            K_P3A_UPLOAD_TYPE,
            Some(&config),
            test.now,
        );

        assert_eq!(
            message,
            "metric_name|Brave.Test.Message\
             ;metric_value|3\
             ;custom_color|blue\
             ;custom_size|large\
             ;dtoi|none"
        );

        let missing_first_config = MetricConfig {
            attributes: Some([
                Some(MetricAttribute::KAnswerIndex),
                Some(MetricAttribute::KCustomAttribute),
                Some(MetricAttribute::KCustomAttribute),
                Some(MetricAttribute::KDateOfInstall),
                None,
                None,
                None,
                None,
            ]),
            custom_attributes: [Some("nonexistent"), Some("color"), None, None],
            ..MetricConfig::DEFAULT
        };

        let message_missing_first = generate_p3a_constellation_message(
            K_TEST_METRIC_NAME,
            K_TEST_METRIC_VALUE,
            &test.meta,
            &test.local_state,
            K_P3A_UPLOAD_TYPE,
            Some(&missing_first_config),
            test.now,
        );

        assert_eq!(
            message_missing_first,
            "metric_name|Brave.Test.Message\
             ;metric_value|3\
             ;custom_color|blue\
             ;dtoi|none"
        );

        let all_missing_config = MetricConfig {
            attributes: Some([
                Some(MetricAttribute::KAnswerIndex),
                Some(MetricAttribute::KCustomAttribute),
                Some(MetricAttribute::KDateOfInstall),
                None,
                None,
                None,
                None,
                None,
            ]),
            custom_attributes: [Some("nonexistent"), None, None, None],
            ..MetricConfig::DEFAULT
        };

        let message_all_missing = generate_p3a_constellation_message(
            K_TEST_METRIC_NAME,
            K_TEST_METRIC_VALUE,
            &test.meta,
            &test.local_state,
            K_P3A_UPLOAD_TYPE,
            Some(&all_missing_config),
            test.now,
        );

        assert_eq!(
            message_all_missing,
            "metric_name|Brave.Test.Message\
             ;metric_value|3\
             ;dtoi|none"
        );
    }

    #[test]
    fn separators_and_default_attributes() {
        // من عندنا: الفواصل حرفية والسمات الافتراضية
        // بترتيب الأصل بلا إعداد.
        assert_eq!(K_P3A_MESSAGE_NEBULA_NAME_VALUE_SEPARATOR, "=");
        assert_eq!(K_P3A_MESSAGE_CONSTELLATION_KEY_VALUE_SEPARATOR, "|");
        assert_eq!(K_P3A_MESSAGE_CONSTELLATION_LAYER_SEPARATOR, ";");
        let test = P3AMessageTest::new();
        let message = generate_p3a_constellation_message(
            K_TEST_METRIC_NAME,
            K_TEST_METRIC_VALUE,
            &test.meta,
            &test.local_state,
            K_P3A_UPLOAD_TYPE,
            None,
            test.now,
        );
        // woi لأسبوع 2020-01-01 هو 1، والبلد US في قائمة
        // linux فلا يُجرَّد، والإصدار 1.104 من 1.104.1.
        assert_eq!(
            message,
            "metric_name|Brave.Test.Message\
             ;metric_value|3\
             ;version|1.104\
             ;yoi|2020\
             ;channel|release\
             ;platform|linux-bc\
             ;country_code|US\
             ;woi|1"
        );
    }

    #[test]
    fn nebula_and_creative_branches() {
        // من عندنا: Nebula يدمج الاسم والقيمة ويحذف
        // metric_value، وcreative يحذف version/yoi/woi
        // ويأخذ بلد locale الخام.
        let test = P3AMessageTest::new();
        let nebula_config = MetricConfig {
            nebula: true,
            attributes: Some([
                Some(MetricAttribute::KAnswerIndex),
                Some(MetricAttribute::KChannel),
                None,
                None,
                None,
                None,
                None,
                None,
            ]),
            ..MetricConfig::DEFAULT
        };
        let message = generate_p3a_constellation_message(
            K_TEST_METRIC_NAME,
            K_TEST_METRIC_VALUE,
            &test.meta,
            &test.local_state,
            K_P3A_UPLOAD_TYPE,
            Some(&nebula_config),
            test.now,
        );
        assert_eq!(
            message,
            "metric_name_and_value|Brave.Test.Message=3;channel|release"
        );

        let creative_config = MetricConfig {
            attributes: Some([
                Some(MetricAttribute::KAnswerIndex),
                Some(MetricAttribute::KVersion),
                Some(MetricAttribute::KYoi),
                Some(MetricAttribute::KWoi),
                Some(MetricAttribute::KCountryCode),
                None,
                None,
                None,
            ]),
            ..MetricConfig::DEFAULT
        };
        let message = generate_p3a_constellation_message(
            K_TEST_METRIC_NAME,
            K_TEST_METRIC_VALUE,
            &test.meta,
            &test.local_state,
            K_P3A_CREATIVE_UPLOAD_TYPE,
            Some(&creative_config),
            test.now,
        );
        assert_eq!(
            message,
            "metric_name|Brave.Test.Message;metric_value|3;country_code|US"
        );
    }

    #[test]
    fn country_strip_and_ref_branches() {
        // من عندنا: بلد خارج قائمة linux يُجرَّد إلى
        // other والخام يبقى، وكود إحالة BRV يبقى وغيره
        // other والفارغ none.
        let mut local_state = TestingPrefServiceSimple::new();
        local_state
            .registry()
            .register_string_pref(K_REFERRAL_PROMO_CODE, "");
        local_state.set_string(K_REFERRAL_PROMO_CODE, "BRV123");
        let now = time_from_utc(2020, 3, 1);
        let mut meta = MessageMetainfo::new();
        meta.init(
            Some(&local_state),
            "release".to_string(),
            time_from_utc(2020, 1, 1),
            MessageMetainfoInitInputs {
                platform: "linux-bc".to_string(),
                general_platform: "linux".to_string(),
                full_version: "1.104".to_string(),
                country_code_from_timezone: "eg".to_string(),
                country_code_from_locale: "EG".to_string(),
                is_ios: false,
            },
            now,
        );
        assert_eq!(meta.version(), "1.104");
        assert_eq!(meta.ref_code(), "BRV123");
        assert_eq!(
            meta.get_country_code_for_normal_metrics(false, false, false),
            "other"
        );
        assert_eq!(
            meta.get_country_code_for_normal_metrics(true, false, false),
            "EG"
        );
        // المنطقة من البلد الخام قبل التجريد.
        assert_eq!(meta.region_identifiers().region, "africa");
        assert_eq!(meta.region_identifiers().sub_region, "northern-africa");

        local_state.set_string(K_REFERRAL_PROMO_CODE, "XYZ");
        meta.update(Some(&local_state), now);
        assert_eq!(meta.ref_code(), "other");

        local_state.set_string(K_REFERRAL_PROMO_CODE, "");
        meta.update(Some(&local_state), now);
        assert_eq!(meta.ref_code(), "none");
    }

    #[test]
    fn activation_date_attributes() {
        // من عندنا: dtoa/woa من قاموس التفعيل داخل حد
        // 31 يومًا، وnone خارجه أو عند الغياب.
        let mut test = P3AMessageTest::new();
        let activation = time_from_utc(2020, 2, 26); // أربعاء
        {
            let update = test
                .local_state
                .scoped_dict_pref_update(K_ACTIVATION_DATES_DICT_PREF);
            update.set_in_place(K_TEST_METRIC_NAME, time_to_value(activation));
        }
        let config = MetricConfig {
            attributes: Some([
                Some(MetricAttribute::KDateOfActivation),
                Some(MetricAttribute::KWeekOfActivation),
                None,
                None,
                None,
                None,
                None,
                None,
            ]),
            record_activation_date: true,
            ..MetricConfig::DEFAULT
        };
        let message = generate_p3a_constellation_message(
            K_TEST_METRIC_NAME,
            K_TEST_METRIC_VALUE,
            &test.meta,
            &test.local_state,
            K_P3A_UPLOAD_TYPE,
            Some(&config),
            test.now,
        );
        assert_eq!(
            message,
            "metric_name|Brave.Test.Message;dtoa|2020-02-26;woa|2020-02-24"
        );
    }

    #[test]
    #[cfg(debug_assertions)]
    #[should_panic]
    fn dtoi_year_before_999_debug_assert() {
        // بند 20: DCHECK_GE(dtoi_exploded.year, 999) في
        // p3a_message.cc:138 يقابله debug_assert فقط؛
        // سنة التثبيت 998 تبلغه في debug ولا إيقاف في
        // release كما الأصل.
        let mut test = P3AMessageTest::new();
        test.meta.date_of_install = time_from_utc(998, 1, 1);
        generate_p3a_constellation_message(
            K_TEST_METRIC_NAME,
            K_TEST_METRIC_VALUE,
            &test.meta,
            &test.local_state,
            K_P3A_UPLOAD_TYPE,
            None,
            test.now,
        );
    }
}
