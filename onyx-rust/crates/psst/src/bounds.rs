// Copyright (c) 2026 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! حدود Chromium التي يستعملها مكوّن psst — أنواع وواجهات بأسماء
//! الأصل فقط، بلا تنفيذ مخترع لقدرات المحرك. ترجمة حرفية إلى Rust
//! من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)؛ الملفات
//! الأصلية المستعملة لهذه الأنواع في `components/psst/` (انظر خريطة
//! `docs/WAVE12-PSST-AR.md`).
//!
//! ما هنا بدائل حدّية صريحة لا ترجمة لمكتبات Chromium نفسها:
//! `GURL`/`url::Origin` (تحليل scheme/host/path فقط بالقدر الذي
//! تقرأه وحدات psst)، `base::Value`/`DictValue`/`ListValue`،
//! `base::JSONReader`/`JSONWriter` (بخيار
//! `JSON_PARSE_CHROMIUM_EXTENSIONS`: تعليقات وفواصل زائدة)،
//! `base::MatchPattern`، `base::Time`، و`crx_file::id_util::
//! GenerateIdFromHash`. فروقها عن الأصل عيب PSST-10 في وثيقة
//! الموجة، ولا يُقال عنها «مترجمة». لا إيقاف فوري في هذا الملف:
//! أخطاء التحليل قيم مرجعة كما في الأصل.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

/// `url::kHttpsScheme` من `url/url_constants.h` (Chromium).
pub const K_HTTPS_SCHEME: &str = "https";
/// `url::kStandardSchemeSeparator` من `url/url_constants.h`.
pub const K_STANDARD_SCHEME_SEPARATOR: &str = "://";

/// بديل حدّي لـ`GURL`: يحتفظ بالنص الأصلي ويستخرج scheme وhost
/// وpath كما يقرأها psst. الـscheme والـhost بأحرف صغيرة كما
/// يطبّعهما GURL، والـpath الافتراضي `/` للروابط ذات الـhost.
/// لا تحقق كامل من صحة الرابط (IDN، منافذ، ترميز) — عيب PSST-10.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GUrl {
    spec: String,
    scheme: String,
    host: String,
    path: String,
    is_valid: bool,
}

impl GUrl {
    /// `GURL(spec)`؛ النص الفارغ أو بلا scheme رابط غير صالح.
    pub fn new(spec: &str) -> Self {
        // مواضع الجرد (فئة ج): لا فهرسة شرائح إطلاقًا؛ كل تقسيم
        // بـsplit_once/get وقيمة فارغة عند الغياب، بلا تغيير
        // سلوك سليم. مخطط غير صالح الشكل أو host فارغ مع `//`
        // رابط غير صالح كما GURL، ومكوناته فارغة.
        let invalid = || Self {
            spec: spec.to_string(),
            ..Self::default()
        };
        let Some((scheme_raw, rest)) = spec.split_once(':') else {
            return invalid();
        };
        let scheme_ok = scheme_raw
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphabetic())
            && scheme_raw
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'));
        if !scheme_ok {
            return invalid();
        }
        let scheme = scheme_raw.to_ascii_lowercase();
        let (host, path) = if let Some(after) = rest.strip_prefix("//") {
            let host_end = after.find(['/', '?', '#']).unwrap_or(after.len());
            let authority = after.get(..host_end).unwrap_or("");
            // إسقاط userinfo والمنفذ كما يفعل GURL في host().
            let authority = match authority.rsplit_once('@') {
                Some((_, host_port)) => host_port,
                None => authority,
            };
            let host = if let Some(rest) = authority.strip_prefix('[') {
                match rest.split_once(']') {
                    Some((inside, _)) => inside,
                    None => authority,
                }
            } else {
                match authority.split_once(':') {
                    Some((before_port, _)) => before_port,
                    None => authority,
                }
            };
            if host.is_empty() {
                return invalid();
            }
            let tail = after.get(host_end..).unwrap_or("");
            let path = if tail.starts_with('/') {
                let end = tail.find(['?', '#']).unwrap_or(tail.len());
                tail.get(..end).unwrap_or("").to_string()
            } else {
                "/".to_string()
            };
            (host.to_ascii_lowercase(), path)
        } else {
            let end = rest.find(['?', '#']).unwrap_or(rest.len());
            (String::new(), rest.get(..end).unwrap_or("").to_string())
        };
        Self {
            spec: spec.to_string(),
            scheme,
            host,
            path,
            is_valid: true,
        }
    }

    /// `GURL::is_valid()`.
    pub fn is_valid(&self) -> bool {
        self.is_valid
    }

    /// `GURL::scheme()`.
    pub fn scheme(&self) -> &str {
        &self.scheme
    }

    /// `GURL::host()`.
    pub fn host(&self) -> &str {
        &self.host
    }

    /// `GURL::path()`.
    pub fn path(&self) -> &str {
        &self.path
    }

    /// `GURL::spec()`.
    pub fn spec(&self) -> &str {
        &self.spec
    }
}

/// بديل حدّي لـ`url::Origin`: scheme وhost من رابط الإنشاء،
/// و`GetURL()` يعيد رابط الـorigin. الأصول المعتمة (opaque)
/// غير ممثلة — عيب PSST-10.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Origin {
    scheme: String,
    host: String,
}

impl Origin {
    /// `url::Origin::Create(GURL)`.
    pub fn create(url: &GUrl) -> Self {
        Self {
            scheme: url.scheme().to_string(),
            host: url.host().to_string(),
        }
    }

    /// `url::Origin::scheme()`.
    pub fn scheme(&self) -> &str {
        &self.scheme
    }

    /// `url::Origin::host()`.
    pub fn host(&self) -> &str {
        &self.host
    }

    /// `url::Origin::GetURL()`.
    pub fn get_url(&self) -> GUrl {
        // host IPv6 مخزن بلا قوسين كما GURL::host()؛ GetURL
        // يعيدهما.
        if self.host.contains(':') {
            GUrl::new(&format!("{}://[{}]/", self.scheme, self.host))
        } else {
            GUrl::new(&format!("{}://{}/", self.scheme, self.host))
        }
    }
}

/// بديل حدّي لـ`base::Value`. الـdict مرتب بالمفتاح كما
/// `base::DictValue` (flat_map)، فيتطابق ترتيب التكرار وكتابة
/// JSON مع الأصل.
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

/// `base::ListValue`.
pub type ListValue = Vec<Value>;
/// `base::DictValue`.
pub type DictValue = BTreeMap<String, Value>;

impl Value {
    /// `base::Value::is_string()`.
    pub fn is_string(&self) -> bool {
        matches!(self, Value::String(_))
    }

    /// `base::Value::is_list()`.
    pub fn is_list(&self) -> bool {
        matches!(self, Value::List(_))
    }

    /// `base::Value::GetIfDict()`.
    pub fn get_if_dict(&self) -> Option<&DictValue> {
        match self {
            Value::Dict(dict) => Some(dict),
            _ => None,
        }
    }

    /// `base::Value::GetIfDict()` القابل للتعديل.
    pub fn get_if_dict_mut(&mut self) -> Option<&mut DictValue> {
        match self {
            Value::Dict(dict) => Some(dict),
            _ => None,
        }
    }
}

/// `base::DictValue::FindInt(key)`.
pub fn dict_find_int(dict: &DictValue, key: &str) -> Option<i32> {
    match dict.get(key) {
        Some(Value::Int(value)) => Some(*value),
        _ => None,
    }
}

/// `base::DictValue::FindDict(key)`.
pub fn dict_find_dict<'a>(dict: &'a DictValue, key: &str) -> Option<&'a DictValue> {
    dict.get(key).and_then(Value::get_if_dict)
}

/// بديل حدّي لـ`base::JSONReader::ReadList(contents,
/// JSON_PARSE_CHROMIUM_EXTENSIONS)`: يعيد القائمة إن كان الجذر
/// قائمة، وإلا `None`. يدعم التعليقات والفواصل الزائدة كما خيار
/// الأصل؛ حد العمق والتحقق الدقيق من الأعداد فروق PSST-10.
pub fn json_read_list(contents: &str) -> Option<ListValue> {
    match JsonParser::new(contents).parse_root()? {
        Value::List(list) => Some(list),
        _ => None,
    }
}

/// بديل حدّي لـ`base::JSONReader::Read` بقيمة واحدة.
pub fn json_read(contents: &str) -> Option<Value> {
    JsonParser::new(contents).parse_root()
}

struct JsonParser<'a> {
    bytes: &'a [u8],
    pos: usize,
    depth: usize,
}

/// حد عمق تقريبي لمنع فيضان المكدس؛ الأصل يفرض حده الخاص.
const MAX_JSON_DEPTH: usize = 200;

impl<'a> JsonParser<'a> {
    fn new(contents: &'a str) -> Self {
        Self {
            bytes: contents.as_bytes(),
            pos: 0,
            depth: 0,
        }
    }

    fn parse_root(&mut self) -> Option<Value> {
        let value = self.parse_value()?;
        self.skip_ws_and_comments();
        if self.pos != self.bytes.len() {
            return None;
        }
        Some(value)
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    /// بقية البايتات من `pos`؛ فارغة عند تجاوز الحد بدل فهرسة
    /// منهية (مواضع الجرد فئة ج) — الأصل يرجع فشلًا اختياريًا.
    fn rest(&self) -> &'a [u8] {
        self.bytes.get(self.pos..).unwrap_or(&[])
    }

    fn skip_ws_and_comments(&mut self) {
        loop {
            while matches!(self.peek(), Some(b' ' | b'\t' | b'\n' | b'\r')) {
                self.pos += 1;
            }
            if self.rest().starts_with(b"//") {
                while let Some(byte) = self.peek() {
                    self.pos += 1;
                    if byte == b'\n' {
                        break;
                    }
                }
            } else if self.rest().starts_with(b"/*") {
                self.pos += 2;
                let mut closed = false;
                while self.pos + 1 < self.bytes.len() {
                    if self.bytes.get(self.pos..self.pos + 2) == Some(b"*/".as_slice()) {
                        self.pos += 2;
                        closed = true;
                        break;
                    }
                    self.pos += 1;
                }
                if !closed {
                    self.pos = self.bytes.len();
                }
            } else {
                return;
            }
        }
    }

    fn parse_value(&mut self) -> Option<Value> {
        self.skip_ws_and_comments();
        self.depth += 1;
        if self.depth > MAX_JSON_DEPTH {
            return None;
        }
        let value = match self.peek()? {
            b'{' => self.parse_dict(),
            b'[' => self.parse_list(),
            b'"' => self.parse_string().map(Value::String),
            b't' => self.parse_literal("true", Value::Bool(true)),
            b'f' => self.parse_literal("false", Value::Bool(false)),
            b'n' => self.parse_literal("null", Value::Null),
            _ => self.parse_number(),
        };
        self.depth -= 1;
        value
    }

    fn parse_literal(&mut self, literal: &str, value: Value) -> Option<Value> {
        if self.rest().starts_with(literal.as_bytes()) {
            self.pos += literal.len();
            Some(value)
        } else {
            None
        }
    }

    fn parse_dict(&mut self) -> Option<Value> {
        self.pos += 1; // '{'
        let mut dict = DictValue::new();
        self.skip_ws_and_comments();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Some(Value::Dict(dict));
        }
        loop {
            self.skip_ws_and_comments();
            let key = self.parse_string()?;
            self.skip_ws_and_comments();
            if self.peek() != Some(b':') {
                return None;
            }
            self.pos += 1;
            let value = self.parse_value()?;
            // DictValue::Set يستبدل المفتاح المكرر.
            dict.insert(key, value);
            self.skip_ws_and_comments();
            match self.peek()? {
                b',' => {
                    self.pos += 1;
                    self.skip_ws_and_comments();
                    // فاصلة زائدة قبل '}' يقبلها خيار الأصل.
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
        self.pos += 1; // '['
        let mut list = ListValue::new();
        self.skip_ws_and_comments();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Some(Value::List(list));
        }
        loop {
            let value = self.parse_value()?;
            list.push(value);
            self.skip_ws_and_comments();
            match self.peek()? {
                b',' => {
                    self.pos += 1;
                    self.skip_ws_and_comments();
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
        if self.peek() != Some(b'"') {
            return None;
        }
        self.pos += 1;
        let mut out = String::new();
        loop {
            let byte = self.peek()?;
            self.pos += 1;
            match byte {
                b'"' => return Some(out),
                b'\\' => {
                    let escape = self.peek()?;
                    self.pos += 1;
                    match escape {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/' => out.push('/'),
                        b'b' => out.push('\u{0008}'),
                        b'f' => out.push('\u{000C}'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'u' => {
                            let first = self.parse_hex4()?;
                            if (0xD800..0xDC00).contains(&first) {
                                // زوج بديل (surrogate pair).
                                if self.rest().starts_with(b"\\u") {
                                    self.pos += 2;
                                    let second = self.parse_hex4()?;
                                    if (0xDC00..0xE000).contains(&second) {
                                        let code =
                                            0x10000 + ((first - 0xD800) << 10) + (second - 0xDC00);
                                        out.push(char::from_u32(code)?);
                                    } else {
                                        return None;
                                    }
                                } else {
                                    return None;
                                }
                            } else {
                                out.push(char::from_u32(first)?);
                            }
                        }
                        _ => return None,
                    }
                }
                _ => {
                    // إعادة تجميع حرف UTF-8 كامل من البايت الأول.
                    let start = self.pos - 1;
                    let width = utf8_width(byte)?;
                    let end = start + width;
                    if end > self.bytes.len() {
                        return None;
                    }
                    out.push_str(std::str::from_utf8(self.bytes.get(start..end)?).ok()?);
                    self.pos = end;
                }
            }
        }
    }

    fn parse_hex4(&mut self) -> Option<u32> {
        if self.pos + 4 > self.bytes.len() {
            return None;
        }
        let text = std::str::from_utf8(self.bytes.get(self.pos..self.pos + 4)?).ok()?;
        self.pos += 4;
        u32::from_str_radix(text, 16).ok()
    }

    fn parse_number(&mut self) -> Option<Value> {
        let start = self.pos;
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }
        let mut is_double = false;
        while let Some(byte) = self.peek() {
            match byte {
                b'0'..=b'9' => self.pos += 1,
                b'.' | b'e' | b'E' | b'+' | b'-' => {
                    if byte != b'+' && byte != b'-' {
                        is_double = true;
                    }
                    self.pos += 1;
                }
                _ => break,
            }
        }
        if self.pos == start {
            return None;
        }
        let text = std::str::from_utf8(self.bytes.get(start..self.pos)?).ok()?;
        if !is_double {
            if let Ok(int) = text.parse::<i32>() {
                return Some(Value::Int(int));
            }
        }
        text.parse::<f64>().ok().map(Value::Double)
    }
}

fn utf8_width(first: u8) -> Option<usize> {
    match first {
        0x00..=0x7F => Some(1),
        0xC0..=0xDF => Some(2),
        0xE0..=0xEF => Some(3),
        0xF0..=0xF4 => Some(4),
        _ => None,
    }
}

/// بديل حدّي لـ`base::WriteJson`/`base::JSONWriter::Write`:
/// مفاتيح مرتبة (DictValue)، بلا مسافات. هروب الأحرف غير
/// ASCII فرق محتمل عن الأصل — عيب PSST-10.
pub fn write_json(value: &Value) -> String {
    let mut out = String::new();
    write_json_into(value, &mut out);
    out
}

fn write_json_into(value: &Value, out: &mut String) {
    match value {
        Value::Null => out.push_str("null"),
        Value::Bool(true) => out.push_str("true"),
        Value::Bool(false) => out.push_str("false"),
        Value::Int(int) => out.push_str(&int.to_string()),
        Value::Double(double) => {
            if double.fract() == 0.0 && double.is_finite() {
                out.push_str(&format!("{double:.1}"));
            } else {
                out.push_str(&double.to_string());
            }
        }
        Value::String(text) => write_json_string(text, out),
        Value::List(list) => {
            out.push('[');
            for (index, item) in list.iter().enumerate() {
                if index > 0 {
                    out.push(',');
                }
                write_json_into(item, out);
            }
            out.push(']');
        }
        Value::Dict(dict) => {
            out.push('{');
            for (index, (key, item)) in dict.iter().enumerate() {
                if index > 0 {
                    out.push(',');
                }
                write_json_string(key, out);
                out.push(':');
                write_json_into(item, out);
            }
            out.push('}');
        }
    }
}

fn write_json_string(text: &str, out: &mut String) {
    out.push('"');
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{0008}' => out.push_str("\\b"),
            '\u{000C}' => out.push_str("\\f"),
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

/// بديل حدّي لـ`base::MatchPattern(string, pattern)` من
/// `base/strings/pattern.h`: `*` أي تتابع (بما فيه الفارغ)،
/// و`?` حرف واحد.
pub fn match_pattern(string: &str, pattern: &str) -> bool {
    // تنفيذ تكراري بلا recursion: النمط يأتي من psst.json،
    // والتكرار على كل `*` كان يفيض المكدس/ينفجر زمنيًا بنمط
    // كثير النجوم (عيب R9-PSST-01) — إيقاف Rust صرف لا مقابل
    // له. خوارزمية النجمة الأخيرة المتراجعة بنفس دلالات
    // `*`/`?`، وبلا فهرسة منهية (مواضع الجرد فئة ج).
    let text: Vec<char> = string.chars().collect();
    let pat: Vec<char> = pattern.chars().collect();
    let (mut ti, mut pi) = (0usize, 0usize);
    let mut star: Option<usize> = None;
    let mut star_text = 0usize;
    while ti < text.len() {
        match pat.get(pi) {
            Some('*') => {
                star = Some(pi);
                star_text = ti;
                pi += 1;
            }
            Some('?') => {
                ti += 1;
                pi += 1;
            }
            Some(ch) if text.get(ti) == Some(ch) => {
                ti += 1;
                pi += 1;
            }
            _ => match star {
                Some(star_pi) => {
                    pi = star_pi + 1;
                    star_text += 1;
                    ti = star_text;
                }
                None => return false,
            },
        }
    }
    while pat.get(pi) == Some(&'*') {
        pi += 1;
    }
    pi == pat.len()
}

/// بديل حدّي لـ`base::FilePath`: مسار نظام ملفات. `Append`
/// بمكوّن مطلق يستبدل كما `PathBuf::push`؛ فروق ترميز Windows
/// (UTF-16) عيب PSST-10.
pub type FilePath = PathBuf;

/// بديل حدّي لـ`base::Time`: ميكروثانية منذ Unix epoch،
/// و`None` يقابل `base::Time()` الفارغة (`is_null()`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Time(pub Option<i64>);

impl Time {
    /// `base::Time()` الفارغة.
    pub const NULL: Time = Time(None);

    /// `base::Time::Now()`.
    pub fn now() -> Self {
        match SystemTime::now().duration_since(UNIX_EPOCH) {
            Ok(delta) => Time(Some(delta.as_micros() as i64)),
            Err(error) => Time(Some(-(error.duration().as_micros() as i64))),
        }
    }

    /// `base::Time::is_null()`.
    pub fn is_null(&self) -> bool {
        self.0.is_none()
    }

    /// `base::Time::InMillisecondsFSinceUnixEpochIgnoringNull()`.
    pub fn in_milliseconds_f_since_unix_epoch_ignoring_null(&self) -> f64 {
        self.0.unwrap_or(0) as f64 / 1000.0
    }
}

/// بديل حدّي لـ`base::TimeDelta` بالميكروثانية.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct TimeDelta(pub i64);

/// `base::Days(n)`.
pub const fn days(count: i64) -> TimeDelta {
    TimeDelta(count * 24 * 60 * 60 * 1_000_000)
}

impl std::ops::Sub for Time {
    type Output = TimeDelta;

    /// `base::Time - base::Time`.
    fn sub(self, rhs: Time) -> TimeDelta {
        TimeDelta(self.0.unwrap_or(0) - rhs.0.unwrap_or(0))
    }
}

/// بديل حدّي لـ`crx_file::id_util::GenerateIdFromHash`: أول
/// 16 بايتًا من الهاش، كل nibble يُرسم على `a`..=`p`، فينتج
/// معرّف المكوّن من 32 حرفًا. يتحقق منه اختبار مقابل معرّف
/// مكوّن PSST الموثق في README الأصل.
pub fn generate_id_from_hash(hash: &[u8; 32]) -> String {
    let mut id = String::with_capacity(32);
    for byte in hash.get(..16).unwrap_or(&[]) {
        id.push((b'a' + (byte >> 4)) as char);
        id.push((b'a' + (byte & 0x0F)) as char);
    }
    id
}

#[cfg(test)]
mod tests {
    use super::*;

    /// لا اختبارات أصلية لهذه الحدود في المكوّن؛ اختباراتنا على
    /// القدر الذي تقرأه وحدات psst فقط.
    #[test]
    fn gurl_scheme_host_path() {
        let url = GUrl::new("https://a.test");
        assert!(url.is_valid());
        assert_eq!(url.scheme(), "https");
        assert_eq!(url.host(), "a.test");
        assert_eq!(url.path(), "/");
        let url = GUrl::new("https://deep.sub.example.co.uk/a/b?c=d");
        assert_eq!(url.host(), "deep.sub.example.co.uk");
        assert_eq!(url.path(), "/a/b");
        assert_eq!(GUrl::new("http://127.0.0.1:8080/x").host(), "127.0.0.1");
        assert!(!GUrl::new("").is_valid());
    }

    #[test]
    fn json_read_list_chromium_extensions() {
        let list = json_read_list("[{\"a\": 1,}, // comment\n {\"b\": \"x\"}]")
            .expect("قائمة صالحة بخيار الأصل");
        assert_eq!(list.len(), 2);
        assert_eq!(json_read_list("{}"), None);
        assert_eq!(json_read_list("fdsa"), None);
        assert_eq!(json_read_list(""), None);
    }

    #[test]
    fn write_json_sorted_keys() {
        let mut dict = DictValue::new();
        dict.insert("b".to_string(), Value::Int(2));
        dict.insert("a".to_string(), Value::String("x".to_string()));
        assert_eq!(write_json(&Value::Dict(dict)), "{\"a\":\"x\",\"b\":2}");
    }

    /// حدود مواضع الجرد (فئة ج) بعد إزالة الفهرسة: مداخل
    /// مقطوعة/متعددة البايتات قيم مرجعة لا إيقاف.
    #[test]
    fn gurl_and_json_boundaries_do_not_terminate() {
        assert!(!GUrl::new("https://").is_valid());
        assert!(!GUrl::new("1https://a.test/").is_valid());
        assert!(!GUrl::new("ht tp://a.test/").is_valid());
        assert_eq!(GUrl::new("https://user@a.test:443/x").host(), "a.test");
        assert_eq!(GUrl::new("https://[::1]:443/x").host(), "::1");
        assert_eq!(
            Origin::create(&GUrl::new("https://[::1]/x"))
                .get_url()
                .host(),
            "::1"
        );
        assert_eq!(GUrl::new("https://مثال.test/مسار").path(), "/مسار");
        assert_eq!(json_read_list("[1, /* مقطوع"), None);
        assert_eq!(json_read_list("[\"\\u12\"]"), None);
        assert_eq!(json_read_list("[\"\\ud800\"]"), None);
        assert_eq!(json_read_list("[1"), None);
        assert_eq!(
            json_read("// تعليق\n[true]"),
            Some(Value::List(vec![Value::Bool(true)]))
        );
        assert_eq!(
            json_read_list("[1] // تعليق أخير").map(|l| l.len()),
            Some(1)
        );
    }

    #[test]
    fn match_pattern_glob() {
        assert!(match_pattern("/page.html", "/*"));
        assert!(match_pattern("/exclude/page.html", "/exclude/*"));
        assert!(!match_pattern("/blah/exclude/page.html", "/exclude/*"));
        assert!(match_pattern("/a", "/?"));
        assert!(!match_pattern("/ab", "/?"));
        // R9-PSST-01: نجوم كثيرة لا تفيض مكدسًا ولا تنفجر.
        let many_stars = "*a".repeat(200);
        assert!(!match_pattern(&"a".repeat(50), &many_stars));
        assert!(match_pattern(&"a".repeat(200), &many_stars));
        assert!(match_pattern("", "***"));
        assert!(!match_pattern("", "*?"));
        assert!(match_pattern("abc", "a*c"));
        assert!(!match_pattern("abc", "a*d"));
        assert!(match_pattern("مسار", "م*ر"));
    }
}
