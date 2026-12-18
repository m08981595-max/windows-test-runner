// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! تمثيل حدّي أدنى لـ`base::Value` / `base::DictValue` /
//! `base::ListValue` (Chromium) ولـ`mojo_base.mojom.Value` /
//! `DictionaryValue` المستعملة في
//! `components/cosmetic_filters/common/cosmetic_filters.mojom`
//! وملفات المكوّن، brave-core commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1).
//!
//! هذا ليس ترجمة لـ`base/values.h` (خارج طبقة Brave، والمحرك
//! Chromium يبقى تحت كما هو — SPEC بند 14): فقط الأنواع
//! والعمليات التي يستدعيها المكوّن حرفيًا (`Find` و`FindList`
//! و`FindBool` و`FindString` و`Set` و`Remove` و`is_string` و
//! `GetString` و`empty` و`size`)، بلا تنفيذ مخترع لما عداها.
//! عيوب صريحة: COSM-01 (لا نوع binary ولا دلالات ترتيب مفاتيح
//! `flat_map` ولا نسخ/نقل C++) في
//! `docs/WAVE11-COSMETIC-FILTERS-AR.md`.

/// مقابل `base::Value` بالأنواع التي يلمسها المكوّن فقط.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Null,
    Bool(bool),
    Int(i32),
    Double(f64),
    String(String),
    List(ListValue),
    Dict(DictValue),
}

impl Value {
    /// مقابل `base::Value::is_string()`.
    pub fn is_string(&self) -> bool {
        matches!(self, Value::String(_))
    }

    /// مقابل `base::Value::GetString()`. في Chromium يحرسها
    /// `DCHECK(is_string())` فقط، فيقابلها `debug_assert!`
    /// (SPEC بندا 19/20) لا إيقاف كامل؛ وفي release يعيد
    /// الأصل عضو السلسلة غير المهيأ لنوع آخر — هنا سلسلة
    /// فارغة، وهو تقريب موثق كعيب COSM-02 لا سلوك مخترع
    /// صامت. كل مواضع الاستدعاء في المكوّن إما محروسة
    /// بـ`is_string()` قبلها أو على قائمة إجراءات يفترض
    /// الأصل أنها سلاسل (انظر `resources`).
    pub fn get_string(&self) -> &str {
        debug_assert!(self.is_string(), "DCHECK failed: is_string()");
        match self {
            Value::String(s) => s,
            _ => "",
        }
    }

    /// مقابل `base::Value::GetIfDict()`.
    pub fn get_if_dict(&self) -> Option<&DictValue> {
        match self {
            Value::Dict(dict) => Some(dict),
            _ => None,
        }
    }
}

/// مقابل `base::ListValue`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ListValue(pub Vec<Value>);

impl ListValue {
    pub fn empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn size(&self) -> usize {
        self.0.len()
    }
}

/// مقابل `base::DictValue`. ترتيب الإدخال محفوظ هنا؛ ترتيب
/// مفاتيح الأصل (`flat_map`) عيب COSM-01، ولا يعتمد أي منطق
/// مترجم في هذا المكوّن على ترتيب المفاتيح.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DictValue(pub Vec<(String, Value)>);

impl DictValue {
    /// مقابل `base::DictValue::Find(key)`.
    pub fn find(&self, key: &str) -> Option<&Value> {
        self.0.iter().find(|(k, _)| k == key).map(|(_, v)| v)
    }

    /// مقابل `base::DictValue::FindList(key)`: `None` إن غاب
    /// المفتاح أو لم تكن قيمته قائمة، كما في الأصل.
    pub fn find_list(&self, key: &str) -> Option<&ListValue> {
        match self.find(key) {
            Some(Value::List(list)) => Some(list),
            _ => None,
        }
    }

    /// مقابل `base::DictValue::FindBool(key)`.
    pub fn find_bool(&self, key: &str) -> Option<bool> {
        match self.find(key) {
            Some(Value::Bool(b)) => Some(*b),
            _ => None,
        }
    }

    /// مقابل `base::DictValue::FindString(key)`.
    pub fn find_string(&self, key: &str) -> Option<&str> {
        match self.find(key) {
            Some(Value::String(s)) => Some(s),
            _ => None,
        }
    }

    /// مقابل `base::DictValue::Set(key, value)`: يستبدل
    /// الموجود أو يضيف جديدًا. قاموس الأصل (`flat_map`) لا
    /// يحمل مفاتيح مكررة أصلًا؛ إن بُني التمثيل هنا بمكررات
    /// عبر الحقل العام تُطوى إلى أول موضع عند الكتابة حتى
    /// لا يبقى مفتاح شبح يقرأه `find` لاحقًا (مراجعة 8).
    pub fn set(&mut self, key: &str, value: Value) {
        if let Some(pos) = self.0.iter().position(|(k, _)| k == key) {
            self.0[pos].1 = value;
            let mut index = pos + 1;
            while index < self.0.len() {
                if self.0[index].0 == key {
                    self.0.remove(index);
                } else {
                    index += 1;
                }
            }
        } else {
            self.0.push((key.to_string(), value));
        }
    }

    /// مقابل `base::DictValue::Remove(key)`: يعيد هل وُجد
    /// المفتاح أصلًا، كما في الأصل. يزيل كل المكررات إن
    /// وُجدت في التمثيل (مستحيلة في قاموس الأصل).
    pub fn remove(&mut self, key: &str) -> bool {
        let before = self.0.len();
        self.0.retain(|(k, _)| k != key);
        self.0.len() != before
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dict() -> DictValue {
        DictValue(vec![
            ("generichide".to_string(), Value::Bool(true)),
            (
                "hide_selectors".to_string(),
                Value::List(ListValue(vec![Value::String(".ad".to_string())])),
            ),
            (
                "procedural_actions_script".to_string(),
                Value::String("script".to_string()),
            ),
        ])
    }

    #[test]
    fn find_variants_match_original_semantics() {
        let d = dict();
        assert_eq!(d.find_bool("generichide"), Some(true));
        assert_eq!(d.find_bool("hide_selectors"), None);
        assert_eq!(d.find_bool("missing"), None);
        assert_eq!(d.find_list("hide_selectors").map(|l| l.size()), Some(1));
        assert_eq!(d.find_list("generichide"), None);
        assert_eq!(d.find_string("procedural_actions_script"), Some("script"));
        assert_eq!(d.find_string("generichide"), None);
        assert!(d.find("missing").is_none());
    }

    #[test]
    fn set_replaces_and_remove_reports_presence() {
        let mut d = dict();
        d.set("generichide", Value::Bool(false));
        assert_eq!(d.find_bool("generichide"), Some(false));
        d.set("new_key", Value::Int(1));
        assert_eq!(d.find("new_key"), Some(&Value::Int(1)));
        assert!(d.remove("new_key"));
        assert!(!d.remove("new_key"));
        assert!(d.find("new_key").is_none());
    }

    #[test]
    fn duplicate_keys_collapse_on_set_and_remove() {
        // حالة لا يسمح بها flat_map الأصل؛ التمثيل العام قد
        // يحملها، والكتابة/الحذف يعيدان ثابت المفتاح الواحد.
        let mut d = DictValue(vec![
            ("k".to_string(), Value::Int(1)),
            ("other".to_string(), Value::Int(2)),
            ("k".to_string(), Value::Int(3)),
        ]);
        d.set("k", Value::Int(9));
        assert_eq!(d.find("k"), Some(&Value::Int(9)));
        assert_eq!(d.0.len(), 2);
        let mut d = DictValue(vec![
            ("k".to_string(), Value::Int(1)),
            ("k".to_string(), Value::Int(3)),
        ]);
        assert!(d.remove("k"));
        assert!(d.find("k").is_none());
        assert!(!d.remove("k"));
    }

    #[test]
    fn get_string_on_string() {
        assert_eq!(Value::String("x".to_string()).get_string(), "x");
        assert!(Value::String("x".to_string()).is_string());
        assert!(!Value::Null.is_string());
    }

    /// بندا 19/20: `DCHECK(is_string())` في `GetString`
    /// يقابله `debug_assert!` فقط — يوقف في debug ولا يوقف
    /// في release (يعيد فارغًا، عيب COSM-02).
    #[cfg(debug_assertions)]
    #[test]
    #[should_panic(expected = "DCHECK failed: is_string()")]
    fn get_string_non_string_debug_asserts() {
        let _ = Value::Int(1).get_string();
    }

    #[cfg(not(debug_assertions))]
    #[test]
    fn get_string_non_string_release_returns_empty() {
        assert_eq!(Value::Int(1).get_string(), "");
    }
}
