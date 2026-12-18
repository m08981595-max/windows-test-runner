// Copyright (c) 2026 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! حدود Chromium التي يستعملها مكوّن containers — أنواع بأسماء
//! الأصل وبدائل صريحة لا تنفيذ مخترع، من brave-core (MPL 2.0)،
//! commit `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1).
//! ليست ترجمة لمصدر Chromium نفسه: `base::Value`/`DictValue`/
//! `ListValue` و`PrefService` و`PrefRegistrySyncable` و`GURL`
//! و`SkColor` و`base::CommandLine` و`version_info::Channel`
//! و`content::StoragePartitionConfig` و`SerializedNavigationEntry`
//! و`WebContents` تصل من ربط Chromium لاحقًا (عيب CONT-01)؛ هنا
//! فقط السطح الذي تقرأه وحدات المكوّن المترجمة حرفيًا، بقيمه
//! وترتيبه: قاموس `base::DictValue` مرتب بالمفتاح (flat_map)
//! فيُنمذج `BTreeMap`، و`SkColor` عدد ARGB ‏32-bit كما في
//! `third_party/skia/include/core/SkColor.h`.

use std::collections::BTreeMap;

/// `SkColor` من Skia: لون ARGB في `u32` (الألفا في البايت
/// الأعلى). ثوابت `SK_Color*` المستعملة في اختبارات الأصل.
pub type SkColor = u32;
pub const SK_COLOR_TRANSPARENT: SkColor = 0x0000_0000;
pub const SK_COLOR_BLACK: SkColor = 0xFF00_0000;
pub const SK_COLOR_RED: SkColor = 0xFFFF_0000;
pub const SK_COLOR_GREEN: SkColor = 0xFF00_FF00;
pub const SK_COLOR_BLUE: SkColor = 0xFF00_00FF;
pub const SK_COLOR_MAGENTA: SkColor = 0xFFFF_00FF;
pub const SK_COLOR_WHITE: SkColor = 0xFFFF_FFFF;
/// `SK_AlphaOPAQUE`.
pub const SK_ALPHA_OPAQUE: u32 = 0xFF;

/// `SkColorGetA(color)`: بايت الألفا.
pub const fn sk_color_get_a(color: SkColor) -> u32 {
    color >> 24
}

/// `SkColorSetRGB(r, g, b)`: ألفا معتمة.
pub const fn sk_color_set_rgb(r: u32, g: u32, b: u32) -> SkColor {
    0xFF00_0000 | (r << 16) | (g << 8) | b
}

/// `SkColorSetA(color, a)`.
pub const fn sk_color_set_a(color: SkColor, a: u32) -> SkColor {
    (color & 0x00FF_FFFF) | (a << 24)
}

/// `base::Value` بالأنواع التي يستعملها المكوّن (قاموس وقائمة
/// ونص وعدد صحيح وbool).
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Bool(bool),
    Int(i32),
    String(String),
    List(ListValue),
    Dict(DictValue),
}

impl Value {
    pub fn is_dict(&self) -> bool {
        matches!(self, Value::Dict(_))
    }
    pub fn get_dict(&self) -> Option<&DictValue> {
        match self {
            Value::Dict(dict) => Some(dict),
            _ => None,
        }
    }
}

/// `base::ListValue`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ListValue(pub Vec<Value>);

impl ListValue {
    pub fn append(&mut self, value: Value) {
        self.0.push(value);
    }
    pub fn empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// `base::DictValue`: مرتب بالمفتاح كما الأصل، والتكرار عليه
/// بترتيب المفاتيح.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DictValue(pub BTreeMap<String, Value>);

impl DictValue {
    pub fn set(mut self, key: &str, value: Value) -> Self {
        self.0.insert(key.to_string(), value);
        self
    }
    pub fn set_in_place(&mut self, key: &str, value: Value) {
        self.0.insert(key.to_string(), value);
    }
    pub fn remove(&mut self, key: &str) {
        self.0.remove(key);
    }
    pub fn contains(&self, key: &str) -> bool {
        self.0.contains_key(key)
    }
    pub fn empty(&self) -> bool {
        self.0.is_empty()
    }
    /// `FindString`: النص إن وُجد وكان نصًا.
    pub fn find_string(&self, key: &str) -> Option<&str> {
        match self.0.get(key) {
            Some(Value::String(s)) => Some(s),
            _ => None,
        }
    }
    /// `FindInt`: العدد إن وُجد وكان عددًا صحيحًا.
    pub fn find_int(&self, key: &str) -> Option<i32> {
        match self.0.get(key) {
            Some(Value::Int(i)) => Some(*i),
            _ => None,
        }
    }
    /// `FindBool`: القيمة إن وُجدت وكانت bool.
    pub fn find_bool(&self, key: &str) -> Option<bool> {
        match self.0.get(key) {
            Some(Value::Bool(b)) => Some(*b),
            _ => None,
        }
    }
    /// `FindDict`: القاموس الفرعي إن وُجد وكان قاموسًا.
    pub fn find_dict(&self, key: &str) -> Option<&DictValue> {
        self.0.get(key).and_then(Value::get_dict)
    }
}

/// `PrefService` بالسطح الذي يقرأه المكوّن: قيم مسجلة
/// بافتراضياتها، و`GetBoolean`/`GetList`/`GetDict` و`SetBoolean`/
/// `SetList`/`SetDict`. مراقبو تغيّر الـpref (`PrefChangeRegistrar`)
/// حد ربط: الوحدات تعرض `on_*_changed` صراحة (عيب CONT-01).
#[derive(Clone, Debug, Default)]
pub struct PrefService {
    values: BTreeMap<String, Value>,
}

impl PrefService {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn get_boolean(&self, name: &str) -> bool {
        match self.values.get(name) {
            Some(Value::Bool(b)) => *b,
            _ => false,
        }
    }
    pub fn set_boolean(&mut self, name: &str, value: bool) {
        self.values.insert(name.to_string(), Value::Bool(value));
    }
    pub fn get_list(&self, name: &str) -> ListValue {
        match self.values.get(name) {
            Some(Value::List(list)) => list.clone(),
            _ => ListValue::default(),
        }
    }
    pub fn set_list(&mut self, name: &str, value: ListValue) {
        self.values.insert(name.to_string(), Value::List(value));
    }
    pub fn get_dict(&self, name: &str) -> DictValue {
        match self.values.get(name) {
            Some(Value::Dict(dict)) => dict.clone(),
            _ => DictValue::default(),
        }
    }
    pub fn set_dict(&mut self, name: &str, value: DictValue) {
        self.values.insert(name.to_string(), Value::Dict(value));
    }
}

/// نوع تسجيل pref كما يظهر في `RegisterProfilePrefs`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PrefRegistrationKind {
    Boolean,
    List,
    Dictionary,
}

/// تسجيل واحد بترتيب حدوثه وعلم `SYNCABLE_PREF`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PrefRegistration {
    pub name: String,
    pub kind: PrefRegistrationKind,
    pub syncable: bool,
}

/// `user_prefs::PrefRegistrySyncable` بالسطح المستعمل: تسجيل
/// الافتراضيات في `PrefService` مرافق مع حفظ ترتيب التسجيل
/// وعلم المزامنة (`SYNCABLE_PREF`).
#[derive(Debug, Default)]
pub struct PrefRegistrySyncable {
    prefs: PrefService,
    registrations: Vec<PrefRegistration>,
}

impl PrefRegistrySyncable {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn register_boolean_pref(&mut self, name: &str, default_value: bool) {
        self.registrations.push(PrefRegistration {
            name: name.to_string(),
            kind: PrefRegistrationKind::Boolean,
            syncable: false,
        });
        self.prefs.set_boolean(name, default_value);
    }
    pub fn register_list_pref(&mut self, name: &str, default_value: ListValue, syncable: bool) {
        self.registrations.push(PrefRegistration {
            name: name.to_string(),
            kind: PrefRegistrationKind::List,
            syncable,
        });
        self.prefs.set_list(name, default_value);
    }
    pub fn register_dictionary_pref(&mut self, name: &str) {
        self.registrations.push(PrefRegistration {
            name: name.to_string(),
            kind: PrefRegistrationKind::Dictionary,
            syncable: false,
        });
        self.prefs.set_dict(name, DictValue::default());
    }
    pub fn registrations(&self) -> &[PrefRegistration] {
        &self.registrations
    }
    pub fn prefs(&self) -> &PrefService {
        &self.prefs
    }
    pub fn into_prefs(self) -> PrefService {
        self.prefs
    }
}

/// `version_info::Channel` بالقيم التي يميزها المكوّن
/// (`STABLE` مقابل غيرها، والافتراضي `UNKNOWN`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Channel {
    #[default]
    Unknown,
    Canary,
    Dev,
    Beta,
    Stable,
}

/// `GURL` بالسطح المستعمل: `spec()` و`scheme()`. التطبيع
/// القانوني الكامل لروابط Chromium حد ربط (عيب CONT-01)؛ هنا
/// النص كما أُعطي، والـscheme ما قبل أول `:` إن كان scheme
/// صالحًا (`[a-zA-Z][a-zA-Z0-9+.-]*`) بأحرف صغيرة كما يطبعها
/// Chromium، وإلا فارغ.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Gurl {
    spec: String,
}

impl Gurl {
    pub fn new(spec: &str) -> Self {
        Self {
            spec: spec.to_string(),
        }
    }
    pub fn spec(&self) -> &str {
        &self.spec
    }
    pub fn scheme(&self) -> String {
        let Some(colon) = self.spec.find(':') else {
            return String::new();
        };
        let candidate = self.spec.get(..colon).unwrap_or("");
        let mut chars = candidate.chars();
        let valid = match chars.next() {
            Some(first) => {
                first.is_ascii_alphabetic()
                    && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
            }
            None => false,
        };
        if valid {
            candidate.to_ascii_lowercase()
        } else {
            String::new()
        }
    }
}

/// `base::CommandLine` بالسطح المستعمل: `HasSwitch` و
/// `GetSwitchValueUTF8` (فارغ عند الغياب أو بلا قيمة) و
/// `AppendSwitch`/`AppendSwitchASCII` للاختبارات.
#[derive(Clone, Debug, Default)]
pub struct CommandLine {
    switches: BTreeMap<String, String>,
}

impl CommandLine {
    /// `base::CommandLine::NO_PROGRAM`.
    pub fn no_program() -> Self {
        Self::default()
    }
    pub fn append_switch(&mut self, name: &str) {
        self.switches.insert(name.to_string(), String::new());
    }
    pub fn append_switch_ascii(&mut self, name: &str, value: &str) {
        self.switches.insert(name.to_string(), value.to_string());
    }
    pub fn has_switch(&self, name: &str) -> bool {
        self.switches.contains_key(name)
    }
    pub fn get_switch_value_utf8(&self, name: &str) -> String {
        self.switches.get(name).cloned().unwrap_or_default()
    }
}

/// `content::StoragePartitionConfig` بالسطح المستعمل:
/// `partition_domain()` و`partition_name()` و`in_memory()`
/// (يقابل `browser_context->IsOffTheRecord()` عند الإنشاء في
/// `tab_restore_utils.cc`). مؤشر BrowserContext نفسه حد ربط.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoragePartitionConfig {
    partition_domain: String,
    partition_name: String,
    in_memory: bool,
}

impl StoragePartitionConfig {
    /// `StoragePartitionConfig::Create(browser_context, domain,
    /// name, in_memory)`.
    pub fn create(partition_domain: &str, partition_name: &str, in_memory: bool) -> Self {
        Self {
            partition_domain: partition_domain.to_string(),
            partition_name: partition_name.to_string(),
            in_memory,
        }
    }
    pub fn partition_domain(&self) -> &str {
        &self.partition_domain
    }
    pub fn partition_name(&self) -> &str {
        &self.partition_name
    }
    pub fn in_memory(&self) -> bool {
        self.in_memory
    }
}

/// `sessions::SerializedNavigationEntry` بالسطح المستعمل في
/// `tab_restore_utils`: `storage_partition_key()` فقط (و
/// `index`/`virtual_url` كما يضبطهما اختبار الأصل).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SerializedNavigationEntry {
    pub index: i32,
    pub virtual_url: Gurl,
    pub storage_partition_key: Option<(String, String)>,
}

/// `content::WebContents` بالسطح المستعمل: إعداد قسم التخزين
/// من SiteInstance وبيانات `ContainersWebContentsUserData`
/// الملحقة. الربط الحقيقي بـWebContents عيب CONT-01.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WebContents {
    pub storage_partition_config: StoragePartitionConfig,
    pub user_data_container_id: Option<String>,
}

impl WebContents {
    pub fn new(storage_partition_config: StoragePartitionConfig) -> Self {
        Self {
            storage_partition_config,
            user_data_container_id: None,
        }
    }
}

/// `LOG(ERROR)`/`LOG(WARNING)` من `base/logging.h` بالسطح
/// المستعمل: سطر إلى stderr بنفس نص الأصل. الكتابة الفاشلة
/// تُتجاهل كما في الأصل؛ `eprintln!` كان سينهي العملية عند
/// فشل stderr وهو موضع إنهاء Rust صرف بلا مقابل أصلي
/// (مراجعة R10-CONT-01).
pub fn log_line(message: &str) {
    write_log_line(&mut std::io::stderr(), message);
}

fn write_log_line(writer: &mut impl std::io::Write, message: &str) {
    let _ = writeln!(writer, "{message}");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sk_color_helpers() {
        assert_eq!(sk_color_set_rgb(0xb7, 0x4d, 0x49), 0xFFB7_4D49);
        assert_eq!(sk_color_get_a(SK_COLOR_WHITE), SK_ALPHA_OPAQUE);
        assert_eq!(sk_color_set_a(SK_COLOR_WHITE, 0), 0x00FF_FFFF);
        assert_eq!(SK_COLOR_BLACK.wrapping_sub(1), 0xFEFF_FFFF);
        assert_eq!(SK_COLOR_WHITE.wrapping_add(1), SK_COLOR_TRANSPARENT);
    }

    #[test]
    fn gurl_scheme() {
        assert_eq!(Gurl::new("https://example.com").scheme(), "https");
        assert_eq!(
            Gurl::new("containers+550e8400-e29b-41d4-a716-446655440000:https://example.com")
                .scheme(),
            "containers+550e8400-e29b-41d4-a716-446655440000"
        );
        assert_eq!(
            Gurl::new("view-source:https://example.com").scheme(),
            "view-source"
        );
        assert_eq!(Gurl::new("example.com").scheme(), "");
        assert_eq!(Gurl::new("1http://example.com").scheme(), "");
    }

    /// R10-CONT-01: فشل كتابة سجل LOG لا ينهي العملية.
    #[test]
    fn log_line_ignores_write_failure() {
        struct FailingWriter;
        impl std::io::Write for FailingWriter {
            fn write(&mut self, _buf: &[u8]) -> std::io::Result<usize> {
                Err(std::io::Error::new(
                    std::io::ErrorKind::BrokenPipe,
                    "closed",
                ))
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Err(std::io::Error::new(
                    std::io::ErrorKind::BrokenPipe,
                    "closed",
                ))
            }
        }
        write_log_line(&mut FailingWriter, "Container is not a dictionary");
        let mut buffer: Vec<u8> = Vec::new();
        write_log_line(&mut buffer, "Container is not a dictionary");
        assert_eq!(buffer, b"Container is not a dictionary\n");
    }
}
