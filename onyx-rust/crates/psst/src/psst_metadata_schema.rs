/* Copyright (c) 2025 The Brave Authors. All rights reserved.
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this file,
 * You can obtain one at https://mozilla.org/MPL/2.0/. */

//! مخطط بيانات PSST الوصفية — ترجمة حرفية إلى Rust من brave-core
//! (MPL 2.0)، commit `94b90e57081f23ad4fed2e803cd5f06a5708a85b`
//! (1.104.1)، الملف:
//! `components/psst/core/common/psst_metadata_schema.idl`.
//!
//! الكود المولّد من الـIDL (`psst_metadata_schema.h/.cc`) ليس في
//! اللقطة؛ المترجم هنا الأنواع والحقول بترتيب الـIDL، وسلوك
//! `FromValue`/`ToValue`/`ToString` كما يفرضه مولّد Chromium
//! وكما تستعمله وحدات المكوّن واختباراته: `kNone = 0` قبل قيم
//! الـIDL الثلاث (يثبته `static_assert` في
//! `browser/ui/webui/psst/psst_internals_handler.cc` خارج المكوّن:
//! قيم mojom وIDL متطابقة عدديًا بما فيها `kNone` و`kMaxValue`)،
//! ونص `ToString` هو اسم القيمة كما كُتب في الـIDL. التحقق من
//! الكود المولّد نفسه عيب PSST-11 في `docs/WAVE12-PSST-AR.md`.
//! لا إيقاف فوري في هذا الملف: فشل التحليل `None` كما الأصل.

use crate::bounds::{DictValue, Value};

/// `enum ConsentStatus` في الـIDL: يمثل نوع السلوك بحسب قرار
/// موافقة المستخدم. `kNone` و`kMaxValue` من المولّد.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
#[repr(i32)]
pub enum ConsentStatus {
    #[default]
    KNone = 0,
    KAsk = 1,
    KAllow = 2,
    KBlock = 3,
}

impl ConsentStatus {
    /// `kMaxValue` المولّد: أكبر قيمة في الـenum.
    pub const K_MAX_VALUE: ConsentStatus = ConsentStatus::KBlock;
}

/// `ToString(ConsentStatus)` المولّد: اسم القيمة كما في الـIDL.
pub fn consent_status_to_string(status: ConsentStatus) -> &'static str {
    match status {
        ConsentStatus::KNone => "kNone",
        ConsentStatus::KAsk => "kAsk",
        ConsentStatus::KAllow => "kAllow",
        ConsentStatus::KBlock => "kBlock",
    }
}

/// تحليل قيمة الـenum من نصها كما يفعل المولّد في `FromValue`؛
/// النص غير المعروف يفشل التحليل.
pub fn consent_status_from_string(text: &str) -> Option<ConsentStatus> {
    match text {
        "kNone" => Some(ConsentStatus::KNone),
        "kAsk" => Some(ConsentStatus::KAsk),
        "kAllow" => Some(ConsentStatus::KAllow),
        "kBlock" => Some(ConsentStatus::KBlock),
        _ => None,
    }
}

/// `dictionary PsstWebsiteSettings` — بيانات PSST الوصفية للتدفق،
/// بالحقول بترتيب الـIDL.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PsstWebsiteSettings {
    /// قرار موافقة المستخدم.
    pub consent_status: ConsentStatus,
    /// إصدار السكربت الفعلي (`long`).
    pub script_version: i32,
    /// معرّف المستخدم الموقّع (`DOMString`).
    pub user_id: String,
    /// قائمة UIDs التي طبّق المستخدم إعدادات الخصوصية عليها.
    pub uids_to_perform: Vec<String>,
}

impl PsstWebsiteSettings {
    /// `PsstWebsiteSettings::FromValue(DictValue)` المولّد: كل
    /// الحقول مطلوبة بأنواعها، وأي نقص أو نوع خاطئ يفشل الكل.
    pub fn from_value(dict: &DictValue) -> Option<Self> {
        let consent_status = match dict.get("consent_status") {
            Some(Value::String(text)) => consent_status_from_string(text)?,
            _ => return None,
        };
        let script_version = match dict.get("script_version") {
            Some(Value::Int(value)) => *value,
            _ => return None,
        };
        let user_id = match dict.get("user_id") {
            Some(Value::String(text)) => text.clone(),
            _ => return None,
        };
        let uids_to_perform = match dict.get("uids_to_perform") {
            Some(Value::List(list)) => {
                let mut uids = Vec::with_capacity(list.len());
                for item in list {
                    match item {
                        Value::String(text) => uids.push(text.clone()),
                        _ => return None,
                    }
                }
                uids
            }
            _ => return None,
        };
        Some(Self {
            consent_status,
            script_version,
            user_id,
            uids_to_perform,
        })
    }

    /// `PsstWebsiteSettings::ToValue()` المولّد.
    pub fn to_value(&self) -> Value {
        let mut dict = DictValue::new();
        dict.insert(
            "consent_status".to_string(),
            Value::String(consent_status_to_string(self.consent_status).to_string()),
        );
        dict.insert(
            "script_version".to_string(),
            Value::Int(self.script_version),
        );
        dict.insert("user_id".to_string(), Value::String(self.user_id.clone()));
        dict.insert(
            "uids_to_perform".to_string(),
            Value::List(
                self.uids_to_perform
                    .iter()
                    .map(|uid| Value::String(uid.clone()))
                    .collect(),
            ),
        );
        Value::Dict(dict)
    }
}

/// `dictionary PsstWebsiteSettingsExtended` — بيانات PSST
/// الوصفية مع تفاصيل تشخيصية إضافية، بالحقول بترتيب الـIDL.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PsstWebsiteSettingsExtended {
    pub infobar_shown_counter: i32,
    pub infobar_decline_counter: i32,
    pub infobar_review_sugg_counter: i32,
    pub website_settings: Vec<PsstWebsiteSettings>,
}

impl PsstWebsiteSettingsExtended {
    /// `PsstWebsiteSettingsExtended::FromValue(DictValue)`
    /// المولّد: الحقول الأربعة مطلوبة بأنواعها (كان غائبًا،
    /// عيب R9-PSST-03 ضمن حدود PSST-11).
    pub fn from_value(dict: &DictValue) -> Option<Self> {
        let int_field = |key: &str| match dict.get(key) {
            Some(Value::Int(value)) => Some(*value),
            _ => None,
        };
        let website_settings = match dict.get("website_settings") {
            Some(Value::List(list)) => {
                let mut settings = Vec::with_capacity(list.len());
                for item in list {
                    settings.push(PsstWebsiteSettings::from_value(item.get_if_dict()?)?);
                }
                settings
            }
            _ => return None,
        };
        Some(Self {
            infobar_shown_counter: int_field("infobar_shown_counter")?,
            infobar_decline_counter: int_field("infobar_decline_counter")?,
            infobar_review_sugg_counter: int_field("infobar_review_sugg_counter")?,
            website_settings,
        })
    }

    /// `PsstWebsiteSettingsExtended::ToValue()` المولّد.
    pub fn to_value(&self) -> Value {
        let mut dict = DictValue::new();
        dict.insert(
            "infobar_shown_counter".to_string(),
            Value::Int(self.infobar_shown_counter),
        );
        dict.insert(
            "infobar_decline_counter".to_string(),
            Value::Int(self.infobar_decline_counter),
        );
        dict.insert(
            "infobar_review_sugg_counter".to_string(),
            Value::Int(self.infobar_review_sugg_counter),
        );
        dict.insert(
            "website_settings".to_string(),
            Value::List(
                self.website_settings
                    .iter()
                    .map(PsstWebsiteSettings::to_value)
                    .collect(),
            ),
        );
        Value::Dict(dict)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// لا اختبار أصلي لهذه الوحدة وحدها؛ البيانات من اختبار
    /// `psst_settings_service_unittest.cc` (kAllow، 1، user123).
    #[test]
    fn from_value_round_trip() {
        let mut dict = DictValue::new();
        dict.insert("user_id".to_string(), Value::String("user123".into()));
        dict.insert("consent_status".to_string(), Value::String("kAllow".into()));
        dict.insert("script_version".to_string(), Value::Int(1));
        dict.insert("uids_to_perform".to_string(), Value::List(vec![]));
        let settings = PsstWebsiteSettings::from_value(&dict);
        assert_eq!(
            settings,
            Some(PsstWebsiteSettings {
                consent_status: ConsentStatus::KAllow,
                script_version: 1,
                user_id: "user123".to_string(),
                uids_to_perform: vec![],
            })
        );
        assert_eq!(settings.map(|s| s.to_value()), Some(Value::Dict(dict)));
    }

    #[test]
    fn from_value_rejects_missing_and_wrong_types() {
        assert_eq!(PsstWebsiteSettings::from_value(&DictValue::new()), None);
        let mut dict = DictValue::new();
        dict.insert("consent_status".to_string(), Value::String("bogus".into()));
        dict.insert("script_version".to_string(), Value::Int(1));
        dict.insert("user_id".to_string(), Value::String("user123".into()));
        dict.insert("uids_to_perform".to_string(), Value::List(vec![]));
        assert_eq!(PsstWebsiteSettings::from_value(&dict), None);
    }

    #[test]
    fn extended_from_value_round_trip() {
        let extended = PsstWebsiteSettingsExtended {
            infobar_shown_counter: 2,
            infobar_decline_counter: 1,
            infobar_review_sugg_counter: 3,
            website_settings: vec![PsstWebsiteSettings {
                consent_status: ConsentStatus::KAllow,
                script_version: 1,
                user_id: "user123".to_string(),
                uids_to_perform: vec!["1".to_string()],
            }],
        };
        let value = extended.to_value();
        let dict = value.get_if_dict().expect("dict");
        assert_eq!(
            PsstWebsiteSettingsExtended::from_value(dict),
            Some(extended)
        );
        assert_eq!(
            PsstWebsiteSettingsExtended::from_value(&DictValue::new()),
            None
        );
    }

    #[test]
    fn consent_status_values_match_mojom() {
        assert_eq!(ConsentStatus::KNone as i32, 0);
        assert_eq!(ConsentStatus::KAsk as i32, 1);
        assert_eq!(ConsentStatus::KAllow as i32, 2);
        assert_eq!(ConsentStatus::KBlock as i32, 3);
        assert_eq!(ConsentStatus::K_MAX_VALUE, ConsentStatus::KBlock);
    }
}
