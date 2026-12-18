// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! حدود Chromium المشتركة لوحدات هذه الحزمة — ليست ترجمة
//! لملف Brave، بل أنواع وواجهات رمزية بأسماء الأصل للأنواع
//! التي تستدعيها الوحدات المترجمة من Chromium (ليست في
//! لقطة brave-core): `base::Feature` و`base::FeatureList`
//! (`base/feature_list.h`)، و`base::DictValue`/`base::Value`
//! (`base/values.h`)، و`PrefRegistrySimple`
//! (`components/prefs/pref_registry_simple.h`)، و`PrefService`
//! (`components/prefs/pref_service.h`)، و`ScopedDictPrefUpdate`
//! (`components/prefs/scoped_user_pref_update.h`).
//! لا تنفيذ مخترع لسلوك Chromium هنا: العمليات المعلنة هي
//! فقط ما تستدعيه الوحدات المترجمة، والتنفيذ الحقيقي
//! (field trials وتجاوزات سطر الأوامر، تخزين الـprefs
//! وإشعارات المراقبين والسياسات المُدارة) عند حد الربط
//! بـChromium. بديل الاختبار أسفل الملف يقابل
//! `TestingPrefServiceSimple` بقدر ما تستعمله اختبارات
//! الأصل المنعكسة فقط.
//!
//! عيوب مطابقة صريحة في هذا الحد:
//! - `base::Value` الكامل (null وint وdouble وlist وbinary
//!   وغيرها) غير ممثل؛ [`Value`] فيه فقط الأنواع التي
//!   تستعملها الوحدات المترجمة واختباراتها المنعكسة
//!   (bool وstring وdict).
//! - `base::DictValue` في الأصل خريطة مرتبة بالمفتاح؛
//!   [`DictValue`] هنا `BTreeMap` بنفس الترتيب المرئي
//!   والمساواة، بلا ادعاء تطابق التمثيل الداخلي.
//! - `ScopedDictPrefUpdate` في الأصل RAII يكتب ويُشعر
//!   المراقبين عند التدمير؛ [`PrefService::
//!   scoped_dict_pref_update`] يعيد مرجعًا قابلًا للتعديل
//!   فقط، والإشعار عند حد الربط.
//! - أسماء الـfeatures النصية يولّدها ماكرو `BASE_FEATURE`
//!   في Chromium غير الموجود في اللقطة؛ لا تُخترع هنا،
//!   والمحفوظ رمز الأصل في [`BaseFeature::symbol`] لتمييز
//!   الـfeature عند الحد لا كاسم نصي.

use std::collections::BTreeMap;

/// تعريف feature بقدر ما تقرأه الوحدات المترجمة من
/// `base::Feature`: رمز الأصل وافتراضي التفعيل.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BaseFeature {
    /// رمز الأصل كما في `BASE_FEATURE(...)` حرفيًا.
    pub symbol: &'static str,
    /// `base::FEATURE_ENABLED_BY_DEFAULT` يقابله `true` و
    /// `base::FEATURE_DISABLED_BY_DEFAULT` يقابله `false`.
    pub enabled_by_default: bool,
}

/// حد `base::FeatureList` بقدر ما تستدعيه الوحدات المترجمة.
pub trait FeatureList {
    /// يقابل `base::FeatureList::IsEnabled(feature)`.
    fn is_enabled(&self, feature: BaseFeature) -> bool;
}

/// قيمة `base::Value` بقدر الأنواع المستعملة في الوحدات
/// المترجمة واختباراتها المنعكسة فقط (انظر رأس الملف).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Value {
    Bool(bool),
    String(String),
    Dict(DictValue),
}

impl From<bool> for Value {
    fn from(value: bool) -> Self {
        Value::Bool(value)
    }
}

impl From<&str> for Value {
    fn from(value: &str) -> Self {
        Value::String(value.to_string())
    }
}

impl From<DictValue> for Value {
    fn from(value: DictValue) -> Self {
        Value::Dict(value)
    }
}

/// يقابل `base::DictValue` بقدر ما تستدعيه الوحدات
/// المترجمة: `Set` المتسلسل و`FindString` و`Clone`
/// والمساواة.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DictValue {
    entries: BTreeMap<String, Value>,
}

impl DictValue {
    /// يقابل `base::DictValue()` الفارغ.
    pub fn new() -> Self {
        DictValue::default()
    }

    /// يقابل `DictValue().Set(key, value)` على قيمة مؤقتة:
    /// يضع المدخل ويعيد القاموس ليتسلسل كما في الأصل.
    pub fn set(mut self, key: &str, value: impl Into<Value>) -> Self {
        self.entries.insert(key.to_string(), value.into());
        self
    }

    /// يقابل `dict.Set(key, value)` على قيمة قائمة (كما في
    /// `ScopedDictPrefUpdate::operator->()->Set(...)`).
    pub fn set_in_place(&mut self, key: &str, value: impl Into<Value>) {
        self.entries.insert(key.to_string(), value.into());
    }

    /// يقابل `FindString(key)`: `Some` إن وجد المفتاح
    /// وقيمته string، و`None` غير ذلك.
    pub fn find_string(&self, key: &str) -> Option<&str> {
        match self.entries.get(key) {
            Some(Value::String(value)) => Some(value),
            _ => None,
        }
    }

    /// يقابل `FindDict(key)` بقدر ما تحتاجه الاختبارات.
    pub fn find_dict(&self, key: &str) -> Option<&DictValue> {
        match self.entries.get(key) {
            Some(Value::Dict(value)) => Some(value),
            _ => None,
        }
    }
}

/// حد `PrefRegistrySimple` بقدر ما تستدعيه الوحدات
/// المترجمة.
pub trait PrefRegistrySimple {
    /// يقابل `RegisterDictionaryPref(path, default_value)`.
    /// الصيغة بلا وسيط افتراضي في الأصل
    /// (`RegisterDictionaryPref(path)`) افتراضيها قاموس
    /// فارغ في Chromium، فيمرَّر `DictValue::new()` صراحة.
    fn register_dictionary_pref(&mut self, path: &str, default_value: DictValue);
    /// يقابل `RegisterBooleanPref(path, default_value)`.
    fn register_boolean_pref(&mut self, path: &str, default_value: bool);
}

/// حد `PrefService` بقدر ما تستدعيه الوحدات المترجمة.
pub trait PrefService {
    /// يقابل `GetDict(path)`.
    fn get_dict(&self, path: &str) -> &DictValue;
    /// يقابل `SetDict(path, value)`.
    fn set_dict(&mut self, path: &str, value: DictValue);
    /// يقابل `GetBoolean(path)`.
    fn get_boolean(&self, path: &str) -> bool;
    /// يقابل `SetBoolean(path, value)`.
    fn set_boolean(&mut self, path: &str, value: bool);
    /// يقابل `HasPrefPath(path)`: صادقة إن وجدت قيمة
    /// مستخدم مضبوطة، لا لمجرد التسجيل بافتراضي.
    fn has_pref_path(&self, path: &str) -> bool;
    /// يقابل `ClearPref(path)`.
    fn clear_pref(&mut self, path: &str);
    /// يقابل `ScopedDictPrefUpdate(prefs, path)` ثم
    /// `operator->()`: مرجع قابل للتعديل لقاموس الـpref،
    /// يُنشأ من الافتراضي المسجل إن لم توجد قيمة مستخدم.
    /// إشعار المراقبين عند تدمير الـRAII في الأصل عند حد
    /// الربط (انظر رأس الملف).
    fn scoped_dict_pref_update(&mut self, path: &str) -> &mut DictValue;
}

/// بديل اختبار يقابل `TestingPrefServiceSimple` بقدر ما
/// تستعمله اختبارات الأصل المنعكسة في هذه الحزمة: تسجيل
/// dict/boolean بافتراضي، وقيم مستخدم، و`HasPrefPath`
/// بقيمة المستخدم فقط، و`ClearPref` يزيل قيمة المستخدم
/// فيعود الافتراضي المسجل مرئيًا.
#[cfg(test)]
#[derive(Default)]
pub(crate) struct TestingPrefServiceSimple {
    registered_dicts: BTreeMap<String, DictValue>,
    registered_booleans: BTreeMap<String, bool>,
    user_dicts: BTreeMap<String, DictValue>,
    user_booleans: BTreeMap<String, bool>,
    empty_dict: DictValue,
}

#[cfg(test)]
impl TestingPrefServiceSimple {
    pub(crate) fn new() -> Self {
        TestingPrefServiceSimple::default()
    }
}

#[cfg(test)]
impl PrefRegistrySimple for TestingPrefServiceSimple {
    fn register_dictionary_pref(&mut self, path: &str, default_value: DictValue) {
        self.registered_dicts
            .insert(path.to_string(), default_value);
    }

    fn register_boolean_pref(&mut self, path: &str, default_value: bool) {
        self.registered_booleans
            .insert(path.to_string(), default_value);
    }
}

#[cfg(test)]
impl PrefService for TestingPrefServiceSimple {
    fn get_dict(&self, path: &str) -> &DictValue {
        self.user_dicts
            .get(path)
            .or_else(|| self.registered_dicts.get(path))
            .unwrap_or(&self.empty_dict)
    }

    fn set_dict(&mut self, path: &str, value: DictValue) {
        self.user_dicts.insert(path.to_string(), value);
    }

    fn get_boolean(&self, path: &str) -> bool {
        self.user_booleans
            .get(path)
            .or_else(|| self.registered_booleans.get(path))
            .copied()
            .unwrap_or(false)
    }

    fn set_boolean(&mut self, path: &str, value: bool) {
        self.user_booleans.insert(path.to_string(), value);
    }

    fn has_pref_path(&self, path: &str) -> bool {
        self.user_dicts.contains_key(path) || self.user_booleans.contains_key(path)
    }

    fn clear_pref(&mut self, path: &str) {
        self.user_dicts.remove(path);
        self.user_booleans.remove(path);
    }

    fn scoped_dict_pref_update(&mut self, path: &str) -> &mut DictValue {
        if !self.user_dicts.contains_key(path) {
            let default = self.registered_dicts.get(path).cloned().unwrap_or_default();
            self.user_dicts.insert(path.to_string(), default);
        }
        self.user_dicts.get_mut(path).expect("inserted above")
    }
}
