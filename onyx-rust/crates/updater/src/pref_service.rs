// Copyright (c) 2025 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! حدّ ربط `PrefService` و`PrefRegistrySimple` من Chromium — ليس
//! ترجمة لمكوّن Brave.
//!
//! المرجع: brave-core 1.104.1، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b`، والاستعمالات التي
//! يفرضها الأصل في هذه الموجة:
//! - `browser/updater/updater_p3a.cc`: `GetString/SetString` و
//!   `GetBoolean/SetBoolean` و`GetTime/SetTime` على `PrefService`،
//!   و`RegisterStringPref/RegisterBooleanPref/RegisterTimePref` على
//!   `PrefRegistrySimple`.
//! - `components/brave_component_updater/browser/brave_component.h`:
//!   `Delegate::local_state()` يرجع `PrefService*`.
//! - `browser/component_updater/brave_component_updater_configurator.cc`:
//!   `GetPrefService()` يرجع `PrefService*` المحفوظ.
//!
//! `components/prefs/pref_service.h` من Chromium وليس في لقطة
//! brave-core، والمحرك يبقى تحت كما هو (SPEC-AR.md بند 14)، فهذا
//! trait بأسماء دوال الأصل ودلالات الاستدعاء الظاهرة في مواضعها
//! فقط، وتنفيذه الإنتاجي يمرّره حد الربط من Chromium الحقيقي.
//! عيب مطابقة صريح (UPD-02) حتى يقوم الربط.
//!
//! تمثيل الوقت: `base::Time` قيمة مطلقة، و`{}` في الأصل وقت فارغ
//! (null) يفحصه `is_null()`. هنا الوقت ثوانٍ منذ epoch في
//! `Option<i64>`، و`None` يقابل الوقت الفارغ. دقة ما دون الثانية
//! في `base::Time` خارج اللقطة؛ المستعمل في هذه الموجة هو
//! `(now - last).InDays()` فقط، ويُحسب بقطع نحو الصفر كما في
//! الأصل.

/// مقابل سطح `PrefService` الذي تستعمله وحدات هذه الموجة، بأسماء
/// دوال الأصل نفسها بصيغة snake_case.
pub trait PrefService {
    /// مقابل `PrefService::GetString(name)`.
    fn get_string(&self, name: &str) -> String;
    /// مقابل `PrefService::SetString(name, value)`.
    fn set_string(&mut self, name: &str, value: &str);
    /// مقابل `PrefService::GetBoolean(name)`.
    fn get_boolean(&self, name: &str) -> bool;
    /// مقابل `PrefService::SetBoolean(name, value)`.
    fn set_boolean(&mut self, name: &str, value: bool);
    /// مقابل `PrefService::GetTime(name)`؛ `None` وقت فارغ.
    fn get_time(&self, name: &str) -> Option<i64>;
    /// مقابل `PrefService::SetTime(name, value)`.
    fn set_time(&mut self, name: &str, value: Option<i64>);
}

/// مقابل سطح `PrefRegistrySimple` الذي يستعمله
/// `RegisterLocalStatePrefs` في الأصل.
pub trait PrefRegistrySimple {
    /// مقابل `RegisterStringPref(name, default_value)`.
    fn register_string_pref(&mut self, name: &str, default_value: &str);
    /// مقابل `RegisterBooleanPref(name, default_value)`.
    fn register_boolean_pref(&mut self, name: &str, default_value: bool);
    /// مقابل `RegisterTimePref(name, default_value)`؛ الافتراضي
    /// `{}` في الأصل يقابله `None`.
    fn register_time_pref(&mut self, name: &str, default_value: Option<i64>);
}
