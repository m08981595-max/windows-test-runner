// Copyright (c) 2025 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! حد ربط `PrefService` من Chromium — ليس ترجمة لمكوّن Brave.
//!
//! المرجع: brave-core 1.104.1، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b`، والاستعمالات التي
//! يفرضها الأصل في هذه الموجة:
//! - `components/global_privacy_control/global_privacy_control_utils.cc`
//!   يستدعي `prefs->IsManagedPreference(name)` ثم
//!   `prefs->GetBoolean(name)` على `components/prefs/pref_service.h`.
//! - `components/debounce/core/browser/debounce_rule.cc` يستدعي
//!   `prefs->FindPreference(pref_)` ثم `pref->GetValue()->GetBool()`
//!   و`pref->name()`.
//!
//! `components/prefs/pref_service.h` نفسه من Chromium وليس في
//! لقطة brave-core، والمحرك يبقى تحت كما هو (SPEC-AR.md بند 14)،
//! فلا يُعاد تنفيذه هنا من الذاكرة ولا يُقرَّب (بند 15): هذا
//! trait بأسماء دوال الأصل ودلالات الاستدعاء الظاهرة في مواضعها
//! فقط، وتنفيذه الإنتاجي يمرّره حد الربط من Chromium الحقيقي.
//! عيب مطابقة صريح حتى يقوم الربط: لا تنفيذ إنتاجي في هذه
//! الحزمة، واختبارات الوحدتين تستعمل بديل اختبار موثقًا في
//! مكانه مبنيًا على حالات اختبار الأصل فقط.
//!
//! حدود التمثيل: [`Preference`] لقطة لما يقرأه الأصل فعلًا
//! (`name()` وقيمة `GetBool()`)؛ pref موجود بقيمة غير منطقية
//! لا تُمثَّل هنا، وسلوك `base::Value::GetBool()` عليها غير
//! موجود في اللقطة فلا يُخترع. تسجيل الـprefs وافتراضياتها
//! وقيم السياسة كلها خلف هذا الحد كما في الأصل.

/// لقطة `const PrefService::Preference*` كما يستهلكها
/// `DebounceRule::CheckPrefForRule` في الأصل: الاسم لرسالة
/// `VLOG(1)`، والقيمة المنطقية لقرار القبول/الرفض.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Preference {
    /// مقابل `pref->name()`.
    pub name: String,
    /// مقابل `pref->GetValue()->GetBool()`.
    pub bool_value: bool,
}

/// مقابل سطح `PrefService` الذي تستعمله وحدتا هذه الموجة،
/// بأسماء دوال الأصل نفسها بصيغة snake_case.
pub trait PrefService {
    /// مقابل `PrefService::IsManagedPreference(name)`: هل القيمة
    /// مفروضة بسياسة (managed)؟
    fn is_managed_preference(&self, name: &str) -> bool;
    /// مقابل `PrefService::GetBoolean(name)`.
    fn get_boolean(&self, name: &str) -> bool;
    /// مقابل `PrefService::FindPreference(name)`: `None` مقابل
    /// المؤشر الفارغ الذي يفحصه الأصل بـ`if (!pref)`.
    fn find_preference(&self, name: &str) -> Option<Preference>;
}
