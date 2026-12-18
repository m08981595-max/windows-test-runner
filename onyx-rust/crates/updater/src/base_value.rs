// Copyright (c) 2025 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! حدّ ربط `base::Value` وJSON من Chromium — ليس ترجمة لمكوّن Brave.
//!
//! المرجع: brave-core 1.104.1، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b`، والاستعمالات التي
//! يفرضها الأصل في هذه الموجة:
//! - `components/update_client/privacy_preserving_protocol_serializer.cc`
//!   يستعمل `base::JSONReader::Read(.., JSON_PARSE_CHROMIUM_EXTENSIONS)`
//!   و`root->is_dict()` و`GetDict()` و`DictValue::FindDict/FindList/
//!   Remove/clear` و`base::WriteJson(*root)`.
//! - `components/brave_component_updater/browser/brave_component_installer.cc`
//!   يستعمل `JSONStringValueSerializer` مع `set_pretty_print(true)` على
//!   `base::DictValue` الـmanifest.
//!
//! `base/values.h` و`base/json/*` من Chromium وليست في لقطة
//! brave-core، والمحرك يبقى تحت كما هو (SPEC-AR.md بند 14)، فلا
//! يُعاد تنفيذها من الذاكرة ادّعاءً أنها الأصل (بند 15): هذا تمثيل
//! بأسماء الأصل ودلالات الاستدعاء الظاهرة في مواضعها فقط، وتنفيذه
//! الإنتاجي يمرّره حد الربط من Chromium الحقيقي. عيب مطابقة صريح
//! (UPD-01 في `docs/WAVE7-UPDATES-AR.md`) حتى يقوم الربط.
//!
//! حدود التمثيل الموثقة:
//! - `base::DictValue` في Chromium خريطة مرتبة بالمفتاح؛ هنا
//!   [`DictValue`] يحفظ الترتيب الأبجدي نفسه عند الإدخال، فيخرج
//!   `WriteJson` بالمفاتيح مرتبة كما يشهد regex اختبار الأصل في
//!   `components/update_client/test_util.cc`.
//! - الأعداد غير الصحيحة تُحفظ بنصّها الأصلي (lexeme) وتُكتب كما
//!   قُرئت؛ إعادة تنسيق Chromium للأعداد العشرية عند الكتابة ليست
//!   في اللقطة فلا تُخترع.
//! - إضافات Chromium في القراءة (`JSON_PARSE_CHROMIUM_EXTENSIONS`)
//!   ممثلة بما هو معروف من اسمها واستعمالها: تعليقات `//` و`/* */`
//!   وفواصل أخيرة زائدة. بقية تفاصيل المحلّل (حد العمق الدقيق،
//!   معالجة surrogates المنفردة) ليست في اللقطة.
//! - الطباعة الجميلة (pretty print) بمسافة بادئة ثلاث مسافات؛
//!   القيمة الدقيقة من Chromium وليست في اللقطة (عيب UPD-01).

/// مقابل `base::Value` بالقدر المستعمل في هذه الموجة.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Null,
    Bool(bool),
    /// عدد صحيح في نطاق `i64` (الأصل `int`/`int64_t` بحسب الموضع).
    Int(i64),
    /// عدد غير صحيح محفوظ بنصّه كما قُرئ (انظر حدود التمثيل أعلاه).
    Double(String),
    String(String),
    List(ListValue),
    Dict(DictValue),
}

/// مقابل `base::ListValue`.
pub type ListValue = Vec<Value>;

/// مقابل `base::DictValue`: أزواج مرتبة أبجديًا بالمفتاح، بلا تكرار.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DictValue(Vec<(String, Value)>);

impl DictValue {
    pub fn new() -> Self {
        Self(Vec::new())
    }

    /// مقابل `DictValue::Find(key)`.
    pub fn find(&self, key: &str) -> Option<&Value> {
        self.0.iter().find(|(k, _)| k == key).map(|(_, v)| v)
    }

    fn find_mut(&mut self, key: &str) -> Option<&mut Value> {
        self.0.iter_mut().find(|(k, _)| k == key).map(|(_, v)| v)
    }

    /// مقابل `DictValue::FindDict(key)`.
    pub fn find_dict(&self, key: &str) -> Option<&DictValue> {
        match self.find(key) {
            Some(Value::Dict(dict)) => Some(dict),
            _ => None,
        }
    }

    /// مقابل `DictValue::FindDict(key)` بصيغة قابلة للتعديل، كما
    /// يستعمله الأصل (`base::DictValue* request_dict = ...`).
    pub fn find_dict_mut(&mut self, key: &str) -> Option<&mut DictValue> {
        match self.find_mut(key) {
            Some(Value::Dict(dict)) => Some(dict),
            _ => None,
        }
    }

    /// مقابل `DictValue::FindList(key)` بصيغة قابلة للتعديل.
    pub fn find_list_mut(&mut self, key: &str) -> Option<&mut ListValue> {
        match self.find_mut(key) {
            Some(Value::List(list)) => Some(list),
            _ => None,
        }
    }

    /// مقابل `DictValue::Remove(key)`: يزيل المفتاح إن وُجد.
    pub fn remove(&mut self, key: &str) -> Option<Value> {
        let pos = self.0.iter().position(|(k, _)| k == key)?;
        Some(self.0.remove(pos).1)
    }

    /// مقابل `DictValue::clear()`.
    pub fn clear(&mut self) {
        self.0.clear();
    }

    /// مقابل `DictValue::Set(key, value)` مع حفظ الترتيب الأبجدي.
    pub fn set(&mut self, key: &str, value: Value) {
        match self.0.iter().position(|(k, _)| k.as_str() >= key) {
            Some(pos) if self.0[pos].0 == key => self.0[pos].1 = value,
            Some(pos) => self.0.insert(pos, (key.to_string(), value)),
            None => self.0.push((key.to_string(), value)),
        }
    }

    pub fn iter(&self) -> impl Iterator<Item = (&String, &Value)> {
        self.0.iter().map(|(k, v)| (k, v))
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl Value {
    /// مقابل `base::Value::is_dict()`.
    pub fn is_dict(&self) -> bool {
        matches!(self, Value::Dict(_))
    }

    /// مقابل `base::Value::GetDict()` بصيغة قابلة للتعديل. الأصل
    /// يتحقق بـ`is_dict()` قبلها؛ هنا `None` إن لم تكن قاموسًا.
    pub fn get_dict_mut(&mut self) -> Option<&mut DictValue> {
        match self {
            Value::Dict(dict) => Some(dict),
            _ => None,
        }
    }
}

/// مقابل `base::JSONReader::Read(input, JSON_PARSE_CHROMIUM_EXTENSIONS)`:
/// `None` عند فشل القراءة كما يفحص الأصل `root.has_value()`.
pub fn json_read(input: &str) -> Option<Value> {
    let mut parser = Parser {
        bytes: input.as_bytes(),
        pos: 0,
        depth: 0,
    };
    let value = parser.parse_value()?;
    parser.skip_ws_and_comments()?;
    if parser.pos != parser.bytes.len() {
        return None;
    }
    Some(value)
}

/// مقابل `base::WriteJson(value)`: نص JSON مضغوط بالمفاتيح مرتبة.
/// الأصل يرجع `std::optional` ويستعمل المستدعي `value_or`؛
/// الكتابة هنا تفشل (`None`) عند عدد غير صحيح غير صالح أو غير
/// منتهٍ، كما يفشل كاتب Chromium مع قيمة double غير منتهية،
/// فلا يخرج JSON فاسد من [`Value::Double`] مبنية يدويًا
/// (تصحيح المراجعة R4).
pub fn write_json(value: &Value) -> Option<String> {
    let mut out = String::new();
    write_value(value, &mut out, None, 0)?;
    Some(out)
}

/// مقابل `JSONStringValueSerializer` مع `set_pretty_print(true)`؛
/// يفشل عند عدد غير صالح كما [`write_json`]، فيرجع
/// `GetManifestString` في الأصل نصًا فارغًا.
pub fn write_json_pretty(value: &Value) -> Option<String> {
    let mut out = String::new();
    write_value(value, &mut out, Some(3), 0)?;
    Some(out)
}

/// صلاحية نص عدد غير صحيح للكتابة: صيغة عدد JSON وقيمة منتهية.
fn double_lexeme_is_writable(lexeme: &str) -> bool {
    // إعادة استعمال محلل الأعداد نفسه: النص كله عدد واحد.
    let mut parser = Parser {
        bytes: lexeme.as_bytes(),
        pos: 0,
        depth: 0,
    };
    match parser.parse_number() {
        Some(Value::Double(parsed)) => {
            parsed == lexeme
                && parser.pos == lexeme.len()
                && lexeme.parse::<f64>().is_ok_and(f64::is_finite)
        }
        // عدد صحيح النص ليس double؛ قيمته تُكتب كما هي إن انتهى.
        Some(Value::Int(_)) => parser.pos == lexeme.len(),
        _ => false,
    }
}

fn write_value(
    value: &Value,
    out: &mut String,
    pretty_indent: Option<usize>,
    depth: usize,
) -> Option<()> {
    match value {
        Value::Null => out.push_str("null"),
        Value::Bool(true) => out.push_str("true"),
        Value::Bool(false) => out.push_str("false"),
        Value::Int(int) => out.push_str(&int.to_string()),
        Value::Double(lexeme) => {
            if !double_lexeme_is_writable(lexeme) {
                return None;
            }
            out.push_str(lexeme);
        }
        Value::String(string) => write_string(string, out),
        Value::List(list) => {
            if list.is_empty() {
                out.push_str("[]");
                return Some(());
            }
            out.push('[');
            for (index, item) in list.iter().enumerate() {
                if index > 0 {
                    out.push(',');
                }
                if let Some(indent) = pretty_indent {
                    out.push('\n');
                    out.push_str(&" ".repeat(indent * (depth + 1)));
                }
                write_value(item, out, pretty_indent, depth + 1)?;
            }
            if let Some(indent) = pretty_indent {
                out.push('\n');
                out.push_str(&" ".repeat(indent * depth));
            }
            out.push(']');
        }
        Value::Dict(dict) => {
            if dict.is_empty() {
                out.push_str("{}");
                return Some(());
            }
            out.push('{');
            for (index, (key, item)) in dict.iter().enumerate() {
                if index > 0 {
                    out.push(',');
                }
                if let Some(indent) = pretty_indent {
                    out.push('\n');
                    out.push_str(&" ".repeat(indent * (depth + 1)));
                }
                write_string(key, out);
                out.push(':');
                if pretty_indent.is_some() {
                    out.push(' ');
                }
                write_value(item, out, pretty_indent, depth + 1)?;
            }
            if let Some(indent) = pretty_indent {
                out.push('\n');
                out.push_str(&" ".repeat(indent * depth));
            }
            out.push('}');
        }
    }
    Some(())
}

fn write_string(string: &str, out: &mut String) {
    out.push('"');
    for ch in string.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{08}' => out.push_str("\\b"),
            '\u{0c}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            ch if (ch as u32) < 0x20 => {
                out.push_str(&format!("\\u{:04x}", ch as u32));
            }
            ch => out.push(ch),
        }
    }
    out.push('"');
}

// حدّ سلامة Rust ضد تعشيش عدائي؛ حدّ Chromium الدقيق ليس في
// اللقطة (عيب UPD-01).
const MAX_DEPTH: usize = 512;

struct Parser<'a> {
    bytes: &'a [u8],
    pos: usize,
    depth: usize,
}

impl Parser<'_> {
    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn skip_ws_and_comments(&mut self) -> Option<()> {
        loop {
            while matches!(self.peek(), Some(b' ' | b'\t' | b'\n' | b'\r')) {
                self.pos += 1;
            }
            if self.bytes[self.pos..].starts_with(b"//") {
                while let Some(byte) = self.peek() {
                    self.pos += 1;
                    if byte == b'\n' {
                        break;
                    }
                }
            } else if self.bytes[self.pos..].starts_with(b"/*") {
                let end = self.bytes[self.pos + 2..]
                    .windows(2)
                    .position(|w| w == b"*/")?;
                self.pos += 2 + end + 2;
            } else {
                return Some(());
            }
        }
    }

    fn expect(&mut self, byte: u8) -> Option<()> {
        self.skip_ws_and_comments()?;
        if self.peek() == Some(byte) {
            self.pos += 1;
            Some(())
        } else {
            None
        }
    }

    fn parse_value(&mut self) -> Option<Value> {
        self.skip_ws_and_comments()?;
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return None;
        }
        let value = match self.peek()? {
            b'{' => self.parse_dict(),
            b'[' => self.parse_list(),
            b'"' => self.parse_string().map(Value::String),
            b't' => self.parse_literal(b"true", Value::Bool(true)),
            b'f' => self.parse_literal(b"false", Value::Bool(false)),
            b'n' => self.parse_literal(b"null", Value::Null),
            b'-' | b'0'..=b'9' => self.parse_number(),
            _ => None,
        };
        self.depth -= 1;
        value
    }

    fn parse_literal(&mut self, literal: &[u8], value: Value) -> Option<Value> {
        if self.bytes[self.pos..].starts_with(literal) {
            self.pos += literal.len();
            Some(value)
        } else {
            None
        }
    }

    fn parse_dict(&mut self) -> Option<Value> {
        self.expect(b'{')?;
        let mut dict = DictValue::new();
        self.skip_ws_and_comments()?;
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Some(Value::Dict(dict));
        }
        loop {
            self.skip_ws_and_comments()?;
            let key = self.parse_string()?;
            self.expect(b':')?;
            let value = self.parse_value()?;
            dict.set(&key, value);
            self.skip_ws_and_comments()?;
            match self.peek()? {
                b',' => {
                    self.pos += 1;
                    self.skip_ws_and_comments()?;
                    // فاصلة أخيرة زائدة: من إضافات Chromium.
                    if self.peek() == Some(b'}') {
                        self.pos += 1;
                        return Some(Value::Dict(dict));
                    }
                }
                b'}' => {
                    self.pos += 1;
                    return Some(Value::Dict(dict));
                }
                _ => return None,
            }
        }
    }

    fn parse_list(&mut self) -> Option<Value> {
        self.expect(b'[')?;
        let mut list = Vec::new();
        self.skip_ws_and_comments()?;
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Some(Value::List(list));
        }
        loop {
            list.push(self.parse_value()?);
            self.skip_ws_and_comments()?;
            match self.peek()? {
                b',' => {
                    self.pos += 1;
                    self.skip_ws_and_comments()?;
                    if self.peek() == Some(b']') {
                        self.pos += 1;
                        return Some(Value::List(list));
                    }
                }
                b']' => {
                    self.pos += 1;
                    return Some(Value::List(list));
                }
                _ => return None,
            }
        }
    }

    fn parse_string(&mut self) -> Option<String> {
        self.skip_ws_and_comments()?;
        if self.peek()? != b'"' {
            return None;
        }
        self.pos += 1;
        let mut out = String::new();
        loop {
            let byte = self.peek()?;
            match byte {
                b'"' => {
                    self.pos += 1;
                    return Some(out);
                }
                b'\\' => {
                    self.pos += 1;
                    let escape = self.peek()?;
                    self.pos += 1;
                    match escape {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/' => out.push('/'),
                        b'b' => out.push('\u{08}'),
                        b'f' => out.push('\u{0c}'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'u' => out.push(self.parse_unicode_escape()?),
                        _ => return None,
                    }
                }
                _ if byte < 0x20 => return None,
                _ => {
                    // حرف UTF-8 كامل من المدخل.
                    let rest = std::str::from_utf8(&self.bytes[self.pos..]).ok()?;
                    let ch = rest.chars().next()?;
                    out.push(ch);
                    self.pos += ch.len_utf8();
                }
            }
        }
    }

    fn parse_unicode_escape(&mut self) -> Option<char> {
        let first = self.parse_hex4()?;
        if (0xD800..0xDC00).contains(&first) {
            // زوج surrogates: \uXXXX\uXXXX
            if self.bytes[self.pos..].starts_with(b"\\u") {
                self.pos += 2;
                let second = self.parse_hex4()?;
                if (0xDC00..0xE000).contains(&second) {
                    let code = 0x10000 + ((first - 0xD800) << 10) + (second - 0xDC00);
                    return char::from_u32(code);
                }
            }
            return None;
        }
        char::from_u32(first)
    }

    fn parse_hex4(&mut self) -> Option<u32> {
        let mut value: u32 = 0;
        for _ in 0..4 {
            let byte = self.peek()?;
            self.pos += 1;
            value = value * 16
                + match byte {
                    b'0'..=b'9' => u32::from(byte - b'0'),
                    b'a'..=b'f' => u32::from(byte - b'a' + 10),
                    b'A'..=b'F' => u32::from(byte - b'A' + 10),
                    _ => return None,
                };
        }
        Some(value)
    }

    fn parse_number(&mut self) -> Option<Value> {
        let start = self.pos;
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }
        match self.peek()? {
            b'0' => self.pos += 1,
            b'1'..=b'9' => {
                while matches!(self.peek(), Some(b'0'..=b'9')) {
                    self.pos += 1;
                }
            }
            _ => return None,
        }
        let mut is_double = false;
        if self.peek() == Some(b'.') {
            is_double = true;
            self.pos += 1;
            if !matches!(self.peek(), Some(b'0'..=b'9')) {
                return None;
            }
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
        }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            is_double = true;
            self.pos += 1;
            if matches!(self.peek(), Some(b'+' | b'-')) {
                self.pos += 1;
            }
            if !matches!(self.peek(), Some(b'0'..=b'9')) {
                return None;
            }
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
        }
        let lexeme = std::str::from_utf8(&self.bytes[start..self.pos]).ok()?;
        if !is_double {
            if let Ok(int) = lexeme.parse::<i64>() {
                return Some(Value::Int(int));
            }
        }
        Some(Value::Double(lexeme.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // لا اختبار أصلي لهذا الحد (Chromium خارج اللقطة)؛ هذه
    // اختباراتنا على الدلالات الظاهرة في مواضع الاستعمال.

    #[test]
    fn write_json_sorts_dict_keys() {
        let value = json_read(r#"{"b":1,"a":2}"#).unwrap();
        assert_eq!(write_json(&value).unwrap(), r#"{"a":2,"b":1}"#);
    }

    #[test]
    fn chromium_extensions_comments_and_trailing_commas() {
        let value = json_read("{ // تعليق\n \"a\": [1, 2,], /*x*/ }").unwrap();
        assert_eq!(write_json(&value).unwrap(), r#"{"a":[1,2]}"#);
    }

    #[test]
    fn invalid_json_is_none() {
        assert_eq!(json_read("{"), None);
        assert_eq!(json_read(""), None);
        assert_eq!(json_read("{} garbage"), None);
    }

    #[test]
    fn dict_remove_and_clear() {
        let mut value = json_read(r#"{"request":{"hw":{"arch":"x"},"apps":[]}}"#).unwrap();
        let root = value.get_dict_mut().unwrap();
        let request = root.find_dict_mut("request").unwrap();
        request.find_dict_mut("hw").unwrap().clear();
        assert_eq!(request.remove("apps"), Some(Value::List(vec![])));
        assert_eq!(request.remove("missing"), None);
        assert_eq!(write_json(&value).unwrap(), r#"{"request":{"hw":{}}}"#);
    }

    #[test]
    fn string_escapes_round_trip() {
        let value = json_read(r#""a\"b\\c\ndA""#).unwrap();
        assert_eq!(value, Value::String("a\"b\\c\ndA".to_string()));
        assert_eq!(write_json(&value).unwrap(), r#""a\"b\\c\ndA""#);
    }

    #[test]
    fn invalid_double_lexeme_fails_write() {
        // كاتب Chromium يفشل مع double غير منتهٍ؛ لا JSON فاسد
        // من قيمة مبنية يدويًا (مراجعة R4).
        assert_eq!(write_json(&Value::Double("NaN".to_string())), None);
        assert_eq!(write_json(&Value::Double("Infinity".to_string())), None);
        assert_eq!(write_json(&Value::Double("1e999".to_string())), None);
        assert_eq!(write_json(&Value::Double("garbage".to_string())), None);
        assert_eq!(write_json_pretty(&Value::Double("NaN".to_string())), None);
        assert_eq!(
            write_json(&Value::Double("1.5".to_string())).unwrap(),
            "1.5"
        );
    }

    #[test]
    fn numbers_keep_int_and_double_lexeme() {
        let value = json_read("[9965,-1,1.5,2e3]").unwrap();
        assert_eq!(write_json(&value).unwrap(), "[9965,-1,1.5,2e3]");
    }
}
