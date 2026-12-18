/* Copyright (c) 2025 The Brave Authors. All rights reserved.
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this file,
 * You can obtain one at https://mozilla.org/MPL/2.0/. */

//! مخطط ردود سكربتات PSST — ترجمة حرفية إلى Rust من brave-core
//! (MPL 2.0)، commit `94b90e57081f23ad4fed2e803cd5f06a5708a85b`
//! (1.104.1)، الملف:
//! `components/psst/core/common/psst_script_responses.idl`.
//!
//! الكود المولّد من الـIDL ليس في اللقطة؛ المترجم هنا القواميس
//! الخمسة بحقولها بترتيب الـIDL، وسلوك `FromValue`/`ToValue` كما
//! يفرضه مولّد Chromium: الحقول غير الاختيارية مطلوبة بأنواعها،
//! والاختيارية (`boolean?`/`DOMString?`) غيابها أو `null` يقابل
//! `None`. التحقق من الكود المولّد نفسه عيب PSST-11 في
//! `docs/WAVE12-PSST-AR.md`. لا إيقاف فوري في هذا الملف.

use crate::bounds::{DictValue, Value};

fn required_string(dict: &DictValue, key: &str) -> Option<String> {
    match dict.get(key) {
        Some(Value::String(text)) => Some(text.clone()),
        _ => None,
    }
}

fn optional_string(dict: &DictValue, key: &str) -> Option<Option<String>> {
    match dict.get(key) {
        None | Some(Value::Null) => Some(None),
        Some(Value::String(text)) => Some(Some(text.clone())),
        _ => None,
    }
}

fn optional_bool(dict: &DictValue, key: &str) -> Option<Option<bool>> {
    match dict.get(key) {
        None | Some(Value::Null) => Some(None),
        Some(Value::Bool(value)) => Some(Some(*value)),
        _ => None,
    }
}

/// `dictionary UserScriptTask` بحقول الـIDL بترتيبها.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct UserScriptTask {
    pub uid: String,
    pub url: String,
    pub description: String,
}

impl UserScriptTask {
    /// `UserScriptTask::FromValue(DictValue)` المولّد.
    pub fn from_value(dict: &DictValue) -> Option<Self> {
        Some(Self {
            uid: required_string(dict, "uid")?,
            url: required_string(dict, "url")?,
            description: required_string(dict, "description")?,
        })
    }

    /// `UserScriptTask::ToValue()` المولّد.
    pub fn to_value(&self) -> Value {
        let mut dict = DictValue::new();
        dict.insert("uid".to_string(), Value::String(self.uid.clone()));
        dict.insert("url".to_string(), Value::String(self.url.clone()));
        dict.insert(
            "description".to_string(),
            Value::String(self.description.clone()),
        );
        Value::Dict(dict)
    }
}

/// `dictionary UserScriptResult` بحقول الـIDL بترتيبها.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct UserScriptResult {
    pub user_id: String,
    pub site_name: String,
    pub tasks: Vec<UserScriptTask>,
    pub initial_execution: Option<bool>,
    pub unexpected_step: Option<bool>,
}

impl UserScriptResult {
    /// `UserScriptResult::FromValue(DictValue)` المولّد.
    pub fn from_value(dict: &DictValue) -> Option<Self> {
        let tasks = match dict.get("tasks") {
            Some(Value::List(list)) => {
                let mut tasks = Vec::with_capacity(list.len());
                for item in list {
                    tasks.push(UserScriptTask::from_value(item.get_if_dict()?)?);
                }
                tasks
            }
            _ => return None,
        };
        Some(Self {
            user_id: required_string(dict, "user_id")?,
            site_name: required_string(dict, "site_name")?,
            tasks,
            initial_execution: optional_bool(dict, "initial_execution")?,
            unexpected_step: optional_bool(dict, "unexpected_step")?,
        })
    }

    /// `UserScriptResult::ToValue()` المولّد: الاختياري الغائب
    /// لا يُكتب.
    pub fn to_value(&self) -> Value {
        let mut dict = DictValue::new();
        dict.insert("user_id".to_string(), Value::String(self.user_id.clone()));
        dict.insert(
            "site_name".to_string(),
            Value::String(self.site_name.clone()),
        );
        dict.insert(
            "tasks".to_string(),
            Value::List(self.tasks.iter().map(UserScriptTask::to_value).collect()),
        );
        if let Some(value) = self.initial_execution {
            dict.insert("initial_execution".to_string(), Value::Bool(value));
        }
        if let Some(value) = self.unexpected_step {
            dict.insert("unexpected_step".to_string(), Value::Bool(value));
        }
        Value::Dict(dict)
    }
}

/// `dictionary PolicyTask` بحقول الـIDL بترتيبها.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PolicyTask {
    pub uid: String,
    pub url: String,
    pub description: String,
    pub error_description: Option<String>,
}

impl PolicyTask {
    /// `PolicyTask::FromValue(DictValue)` المولّد.
    pub fn from_value(dict: &DictValue) -> Option<Self> {
        Some(Self {
            uid: required_string(dict, "uid")?,
            url: required_string(dict, "url")?,
            description: required_string(dict, "description")?,
            error_description: optional_string(dict, "error_description")?,
        })
    }

    /// `PolicyTask::ToValue()` المولّد: الاختياري الغائب لا يُكتب.
    pub fn to_value(&self) -> Value {
        let mut dict = DictValue::new();
        dict.insert("uid".to_string(), Value::String(self.uid.clone()));
        dict.insert("url".to_string(), Value::String(self.url.clone()));
        dict.insert(
            "description".to_string(),
            Value::String(self.description.clone()),
        );
        if let Some(error_description) = &self.error_description {
            dict.insert(
                "error_description".to_string(),
                Value::String(error_description.clone()),
            );
        }
        Value::Dict(dict)
    }

    /// `PolicyTask::Clone()` المولّد.
    pub fn clone_task(&self) -> Self {
        self.clone()
    }
}

/// `dictionary PsstData` بحقول الـIDL بترتيبها.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PsstData {
    /// `long progress`.
    pub progress: i32,
    pub applied_tasks: Vec<PolicyTask>,
}

impl PsstData {
    /// `PsstData::FromValue(DictValue)` المولّد.
    pub fn from_value(dict: &DictValue) -> Option<Self> {
        let progress = match dict.get("progress") {
            Some(Value::Int(value)) => *value,
            _ => return None,
        };
        let applied_tasks = match dict.get("applied_tasks") {
            Some(Value::List(list)) => {
                let mut tasks = Vec::with_capacity(list.len());
                for item in list {
                    tasks.push(PolicyTask::from_value(item.get_if_dict()?)?);
                }
                tasks
            }
            _ => return None,
        };
        Some(Self {
            progress,
            applied_tasks,
        })
    }

    /// `PsstData::ToValue()` المولّد.
    pub fn to_value(&self) -> Value {
        let mut dict = DictValue::new();
        dict.insert("progress".to_string(), Value::Int(self.progress));
        dict.insert(
            "applied_tasks".to_string(),
            Value::List(
                self.applied_tasks
                    .iter()
                    .map(PolicyTask::to_value)
                    .collect(),
            ),
        );
        Value::Dict(dict)
    }
}

/// `dictionary PolicyScriptResult` بحقول الـIDL بترتيبها.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PolicyScriptResult {
    pub next_url: Option<String>,
    pub psst: PsstData,
}

impl PolicyScriptResult {
    /// `PolicyScriptResult::FromValue(DictValue)` المولّد.
    pub fn from_value(dict: &DictValue) -> Option<Self> {
        Some(Self {
            next_url: optional_string(dict, "next_url")?,
            psst: PsstData::from_value(dict.get("psst")?.get_if_dict()?)?,
        })
    }

    /// `PolicyScriptResult::ToValue()` المولّد.
    pub fn to_value(&self) -> Value {
        let mut dict = DictValue::new();
        if let Some(next_url) = &self.next_url {
            dict.insert("next_url".to_string(), Value::String(next_url.clone()));
        }
        dict.insert("psst".to_string(), self.psst.to_value());
        Value::Dict(dict)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bounds::json_read;

    /// لا اختبار أصلي لهذه الوحدة وحدها؛ البيانات من مثالَي
    /// README الأصل لنتيجتَي user.js وpolicy.js.
    #[test]
    fn user_script_result_from_readme_example() {
        let value = json_read(
            r#"{"user_id":"user1","site_name":"site name","tasks":[
                {"uid":"1","url":"https://a.test/settings/privacy_setting_1",
                 "description":"privacy setting #1"}]}"#,
        );
        let result = value
            .as_ref()
            .and_then(Value::get_if_dict)
            .and_then(UserScriptResult::from_value);
        assert_eq!(
            result,
            Some(UserScriptResult {
                user_id: "user1".to_string(),
                site_name: "site name".to_string(),
                tasks: vec![UserScriptTask {
                    uid: "1".to_string(),
                    url: "https://a.test/settings/privacy_setting_1".to_string(),
                    description: "privacy setting #1".to_string(),
                }],
                initial_execution: None,
                unexpected_step: None,
            })
        );
    }

    #[test]
    fn policy_script_result_from_readme_example() {
        let value = json_read(
            r#"{"next_url":"https://x.com/settings/ads_preferences",
                "psst":{"progress":50,"applied_tasks":[
                  {"uid":"1","description":"Ads Preferences",
                   "url":"https://x.com/settings/ads_preferences"}]}}"#,
        );
        let result = value
            .as_ref()
            .and_then(Value::get_if_dict)
            .and_then(PolicyScriptResult::from_value);
        assert_eq!(result.as_ref().map(|r| r.psst.progress), Some(50));
        assert_eq!(
            result.and_then(|r| r.next_url),
            Some("https://x.com/settings/ads_preferences".to_string())
        );
    }
}
