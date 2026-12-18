// Copyright (c) 2020 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at http://mozilla.org/MPL/2.0/.

//! `browser/ntp_background_images_data.{h,cc}` — ترجمة حرفية إلى
//! Rust من brave-core 1.104.1، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (MPL 2.0)، وفق
//! SPEC-AR.md بنود 13–17.
//!
//! المترجم: `Background` و`NTPBackgroundImagesData` ببنّائيهما
//! و`IsValid` و`GetBackgroundAt`، بفروع الأصل وترتيب مفاتيح
//! القاموس الناتج كما في استدعاءات `Set` بالحرف. بيانات
//! الاختبار من `ntp_background_images_service_unittest.cc`
//! (`kTestBackgroundImages` و`kTestEmptyComponent` وحالة `{}` في
//! `InternalDataTest`).
//!
//! حدود Chromium (عيوب مطابقة صريحة):
//! - `base::JSONReader::ReadDict(JSON_PARSE_CHROMIUM_EXTENSIONS)`
//!   ليست في اللقطة؛ المحلّل أدناه إعادة تنفيذ من العقد الظاهر
//!   (JSON قياسي + تعليقات وفواصل أخيرة زائدة كما تسمح إضافات
//!   Chromium) وما خرج عن حالات الاختبار غير مُتحقق حرفيًا
//!   قصاد محلّل Chromium، ومنه حدّ عمق التعشيش وسلوك الأعداد
//!   خارج نطاق `int` والمفاتيح المكررة.
//! - `base::DictValue` تخزينها الداخلي في Chromium مرتب
//!   بالمفتاح (دليل اللقطة: تعليق Canonical JSON في
//!   `brave_vpn_region_data_parser.cc` ومراجعة 1 عيب-08/31)؛
//!   هنا الإدخال مرتب بالمفتاح كذلك لا بترتيب استدعاءات `Set`
//!   (أصلحته المراجعة المستقلة 2، عيب-60). التسلسل إلى JSON
//!   غير مترجم بعد.
//! - `base::FilePath::AppendASCII`/`BaseName`/`AsUTF8Unsafe`:
//!   المسارات هنا سلاسل UTF-8 بفاصل `/`؛ فاصل ويندوز وترميز
//!   المسار الأصلي حدّ غير مترجم. `content::kChromeUIScheme`
//!   قيمته `"chrome"` من
//!   `chromium_src/content/public/common/url_constants.h:14`.
//! - عيب في الأصل نفسه محفوظ كسلوك ببند 19 (قرار عبد الله
//!   2026-12-17 20:37: لا قيم هادئة مكان إيقاف الأصل): حلقة
//!   الصور تتحقق `if (!dict)` (القاموس الخارجي) بدل
//!   `image_dict`، فعنصر غير قاموسي في `images` يفكّ مؤشرًا
//!   فارغًا في C++ ويوقف العملية؛ هنا إيقاف فوري `panic!`
//!   موثق السبب ومختبر، لا تخطٍّ هادئ. الفرع مستحيل في
//!   `photo.json` السليم من المكوّن (كل عنصر قاموس صورة).
//! - `GetBackgroundAt` في الأصل `DCHECK(index < size)` فقط
//!   (`ntp_background_images_data.cc:131`) ثم
//!   `if (!IsValid()) return {}` في :133-135؛ ببند 20 يقابله
//!   `debug_assert!` لا إيقاف إنتاجي. عدم الصلاحية (فراغ)
//!   يرجع قاموسًا فارغًا كما الأصل؛ أما غير الفارغ خارج
//!   الحد فسلوك غير معرّف في الأصل release (IsValid يفحص
//!   الفراغ فقط) ويرجع هنا فارغًا بـ`get(index)` اختيارًا
//!   آمنًا مسجلًا اختلافًا، بلا توسعة إيقاف فوق DCHECK.

use crate::ntp_browser::{
    BACKGROUND_WALLPAPER_HOST, IMAGES_KEY, IMAGE_AUTHOR_KEY, IMAGE_LINK_KEY, IMAGE_SOURCE_KEY,
    IS_BACKGROUND_KEY, SCHEMA_VERSION_KEY, WALLPAPER_FILE_PATH_KEY, WALLPAPER_TYPE_KEY,
    WALLPAPER_URL_KEY,
};

/// `content::kChromeUIScheme` (`chromium_src/content/public/
/// common/url_constants.h:14`).
pub const CHROME_UI_SCHEME: &str = "chrome";

/// قيمة قاموس — مقابل `base::Value` بأنواعه السبعة
/// (null/bool/int/double/string/list/dict) بالقدر المستعمل هنا.
/// أضافت المراجعة 2 نوعي `Null` و`Double` الغائبين (عيب-66).
#[derive(Clone, Debug, PartialEq)]
pub enum DictValue {
    Null,
    Bool(bool),
    Int(i32),
    Double(f64),
    String(String),
    List(Vec<DictValue>),
    Dict(Vec<(String, DictValue)>),
}

/// قاموس مرتب بالمفتاح — مقابل `base::DictValue` الذي تخزينه
/// الداخلي مرتب بالمفتاح، فترتيب التجوال/التسلسل أبجدي لا
/// ترتيب استدعاءات `Set` (عيب-60 في المراجعة 2). `Set` على
/// مفتاح موجود يستبدل قيمته والأخير يفوز كما في الأصل.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct OrderedDict {
    entries: Vec<(String, DictValue)>,
}

impl OrderedDict {
    pub fn new() -> Self {
        Self::default()
    }

    /// `base::DictValue::Set(key, value)` بسلسلة الاستدعاءات.
    pub fn set(mut self, key: &str, value: DictValue) -> Self {
        self.set_in_place(key, value);
        self
    }

    /// `Set` في الموضع (للمزودين الذين يعدّلون قاموسًا قائمًا)،
    /// بإدخال مرتب بالمفتاح كما تخزين `base::DictValue`.
    pub fn set_in_place(&mut self, key: &str, value: DictValue) {
        match self.entries.binary_search_by(|(k, _)| k.as_str().cmp(key)) {
            Ok(pos) => self.entries[pos].1 = value,
            Err(pos) => self.entries.insert(pos, (key.to_string(), value)),
        }
    }

    pub fn get(&self, key: &str) -> Option<&DictValue> {
        self.entries
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, value)| value)
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn entries(&self) -> &[(String, DictValue)] {
        &self.entries
    }
}

impl From<bool> for DictValue {
    fn from(value: bool) -> Self {
        DictValue::Bool(value)
    }
}

impl From<&str> for DictValue {
    fn from(value: &str) -> Self {
        DictValue::String(value.to_string())
    }
}

impl From<String> for DictValue {
    fn from(value: String) -> Self {
        DictValue::String(value)
    }
}

/// `struct Background` (`ntp_background_images_data.h`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Background {
    pub file_path: String,
    pub author: String,
    pub link: String,
}

impl Background {
    /// البنّاء الافتراضي.
    pub fn new() -> Self {
        Self::default()
    }

    /// "For unit test." — البنّاء بثلاثة وسائط في الأصل.
    pub fn for_unit_test(file_path: &str, author: &str, link: &str) -> Self {
        Background {
            file_path: file_path.to_string(),
            author: author.to_string(),
            link: link.to_string(),
        }
    }
}

/// `kExpectedSchemaVersion` (namespace مجهولة في `.cc`).
const EXPECTED_SCHEMA_VERSION: i32 = 1;

/// `struct NTPBackgroundImagesData` (`ntp_background_images_data.h`).
#[derive(Clone, Debug, PartialEq)]
pub struct NtpBackgroundImagesData {
    pub backgrounds: Vec<Background>,
    pub url_prefix: String,
}

impl Default for NtpBackgroundImagesData {
    /// البنّاء الافتراضي: `url_prefix` من
    /// `absl::StrFormat("%s://%s/", kChromeUIScheme,
    /// kBackgroundWallpaperHost)`.
    fn default() -> Self {
        NtpBackgroundImagesData {
            backgrounds: Vec::new(),
            url_prefix: format!("{CHROME_UI_SCHEME}://{BACKGROUND_WALLPAPER_HOST}/"),
        }
    }
}

impl NtpBackgroundImagesData {
    /// `NTPBackgroundImagesData(json_string, installed_dir)`:
    /// فروع الأصل بترتيبها — JSON غير صالح أو `schemaVersion`
    /// غير 1 يتركان `backgrounds` فارغة؛ كل صورة بلا
    /// `source`/`author`/`link` نصية تُتخطى.
    pub fn from_json(json_string: &str, installed_dir: &str) -> Self {
        let mut data = Self::default();
        let Some(dict) = json::read_dict(json_string) else {
            // DVLOG(2) << "Read json data failed. Invalid JSON data";
            return data;
        };
        if json::find_int(&dict, SCHEMA_VERSION_KEY) != Some(EXPECTED_SCHEMA_VERSION) {
            return data;
        }
        if let Some(list) = json::find_list(&dict, IMAGES_KEY) {
            for value in list {
                // الأصل يتحقق `if (!dict)` هنا خطأً بدل
                // `image_dict` فيفكّ مؤشرًا فارغًا عند عنصر غير
                // قاموسي؛ ببند 19 الإيقاف الفوري محفوظ لا
                // التخطي الهادئ (انظر رأس الملف).
                let Some(image_dict) = json::as_dict(value) else {
                    panic!(
                        "ntp_background_images_data.cc: image_dict is null \
                         (original checks if (!dict) instead of image_dict)"
                    );
                };
                let Some(image_source) = json::find_string(image_dict, IMAGE_SOURCE_KEY) else {
                    continue;
                };
                let Some(image_author) = json::find_string(image_dict, IMAGE_AUTHOR_KEY) else {
                    continue;
                };
                let Some(image_link) = json::find_string(image_dict, IMAGE_LINK_KEY) else {
                    continue;
                };
                data.backgrounds.push(Background {
                    file_path: append_ascii(installed_dir, image_source),
                    author: image_author.to_string(),
                    link: image_link.to_string(),
                });
            }
        }
        data
    }

    /// `IsValid()`: `return !backgrounds.empty();`
    pub fn is_valid(&self) -> bool {
        !self.backgrounds.is_empty()
    }

    /// `GetBackgroundAt(index)`: مفاتيح القاموس وقيمها كما في
    /// الأصل، وترتيبها مرتب بالمفتاح كتخزين `DictValue`.
    /// `DCHECK(index < backgrounds.size())` في الأصل
    /// (`ntp_background_images_data.cc:131`) فحص debug فقط،
    /// ثم `if (!IsValid()) return {}` في :133-135 و`IsValid`
    /// يفحص الفراغ فقط (:126-128)؛ ببند 20 يقابل DCHECK
    /// ‏`debug_assert!`. اختلاف مسجل: بيانات غير فارغة
    /// وindex خارج الحد سلوك غير معرّف في الأصل release
    /// (فهرسة :139-143 بلا حارس حد)، وهنا يرجع قاموسًا
    /// فارغًا بـ`get(index)` — اختيار آمن لا معالجة أصل،
    /// لأن Rust الآمن لا يقابل UB ولا إيقاف إنتاجي بلا
    /// مقابل CHECK (عيب مطابقة موثق في مراجعة الإصلاحات).
    pub fn get_background_at(&self, index: usize) -> OrderedDict {
        debug_assert!(
            index < self.backgrounds.len(),
            "DCHECK(index < backgrounds.size())"
        );
        if !self.is_valid() {
            return OrderedDict::new();
        }
        let Some(background) = self.backgrounds.get(index) else {
            return OrderedDict::new();
        };
        OrderedDict::new()
            .set(
                WALLPAPER_URL_KEY,
                DictValue::String(format!(
                    "{}{}",
                    self.url_prefix,
                    base_name(&background.file_path)
                )),
            )
            .set(
                WALLPAPER_FILE_PATH_KEY,
                DictValue::String(background.file_path.clone()),
            )
            .set(IS_BACKGROUND_KEY, DictValue::Bool(true))
            .set(
                IMAGE_AUTHOR_KEY,
                DictValue::String(background.author.clone()),
            )
            .set(IMAGE_LINK_KEY, DictValue::String(background.link.clone()))
            .set(WALLPAPER_TYPE_KEY, DictValue::String("brave".to_string()))
    }
}

/// `base::FilePath::AppendASCII` بالقدر المستعمل: ضمّ بفاصل `/`
/// واحد. مسار فارغ يرجع المكوّن نفسه.
pub fn append_ascii(dir: &str, component: &str) -> String {
    if dir.is_empty() {
        component.to_string()
    } else if dir.ends_with('/') {
        format!("{dir}{component}")
    } else {
        format!("{dir}/{component}")
    }
}

/// `base::FilePath::BaseName` بالقدر المستعمل: آخر مكوّن بعد
/// تجاهل الفواصل الأخيرة.
pub fn base_name(path: &str) -> &str {
    let trimmed = path.trim_end_matches('/');
    match trimmed.rfind('/') {
        Some(pos) => &trimmed[pos + 1..],
        None => trimmed,
    }
}

/// محلّل JSON بحدّ Chromium الموثق في رأس الملف: JSON قياسي +
/// تعليقات `//` و`/* */` وفواصل أخيرة زائدة
/// (`JSON_PARSE_CHROMIUM_EXTENSIONS`).
mod json {
    #[derive(Clone, Debug, PartialEq)]
    pub enum Value {
        Null,
        Bool(bool),
        Int(i64),
        Double,
        String(String),
        List(Vec<Value>),
        Dict(Vec<(String, Value)>),
    }

    /// `base::JSONReader::ReadDict`: قاموس فقط أو فشل.
    pub fn read_dict(input: &str) -> Option<Vec<(String, Value)>> {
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
        match value {
            Value::Dict(dict) => Some(dict),
            _ => None,
        }
    }

    /// `DictValue::FindInt`: قيمة صحيحة في نطاق `int` فقط.
    pub fn find_int(dict: &[(String, Value)], key: &str) -> Option<i32> {
        match find(dict, key) {
            Some(Value::Int(value)) => i32::try_from(*value).ok(),
            _ => None,
        }
    }

    /// `DictValue::FindList`.
    pub fn find_list<'a>(dict: &'a [(String, Value)], key: &str) -> Option<&'a [Value]> {
        match find(dict, key) {
            Some(Value::List(list)) => Some(list),
            _ => None,
        }
    }

    /// `Value::GetIfDict`.
    pub fn as_dict(value: &Value) -> Option<&[(String, Value)]> {
        match value {
            Value::Dict(dict) => Some(dict),
            _ => None,
        }
    }

    /// `DictValue::FindString`.
    pub fn find_string<'a>(dict: &'a [(String, Value)], key: &str) -> Option<&'a str> {
        match find(dict, key) {
            Some(Value::String(value)) => Some(value),
            _ => None,
        }
    }

    fn find<'a>(dict: &'a [(String, Value)], key: &str) -> Option<&'a Value> {
        dict.iter().find(|(k, _)| k == key).map(|(_, v)| v)
    }

    // حدّ سلامة Rust ضد تعشيش عدائي؛ حدّ Chromium الدقيق ليس في
    // اللقطة (عيب موثق في رأس الملف).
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
            let mut dict: Vec<(String, Value)> = Vec::new();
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
                // مفتاح مكرر: الاستبدال في الموضع كما `Set`.
                if let Some(entry) = dict.iter_mut().find(|(k, _)| *k == key) {
                    entry.1 = value;
                } else {
                    dict.push((key, value));
                }
                self.skip_ws_and_comments()?;
                match self.peek()? {
                    b',' => {
                        self.pos += 1;
                        self.skip_ws_and_comments()?;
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
                            b'b' => out.push('\u{0008}'),
                            b'f' => out.push('\u{000C}'),
                            b'n' => out.push('\n'),
                            b'r' => out.push('\r'),
                            b't' => out.push('\t'),
                            b'u' => out.push(self.parse_unicode_escape()?),
                            _ => return None,
                        }
                    }
                    0x00..=0x1F => return None,
                    _ => {
                        // نسخ حرف UTF-8 كاملًا من المدخل النصي.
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
                // زوج بديل: \uXXXX\uXXXX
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
            let text = std::str::from_utf8(self.bytes.get(self.pos..self.pos + 4)?).ok()?;
            let value = u32::from_str_radix(text, 16).ok()?;
            self.pos += 4;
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
            if is_double {
                return Some(Value::Double);
            }
            let text = std::str::from_utf8(&self.bytes[start..self.pos]).ok()?;
            match text.parse::<i64>() {
                Ok(value) => Some(Value::Int(value)),
                // خارج i64: Chromium يقرأه double؛ FindInt يفشل.
                Err(_) => Some(Value::Double),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // `kTestBackgroundImages` من
    // `ntp_background_images_service_unittest.cc` حرفيًا.
    const TEST_BACKGROUND_IMAGES: &str = r#"{
      "schemaVersion": 1,
      "images": [
        {
          "name": "ntp-2020/2021-1",
          "source": "background-image-source.webp",
          "author": "Brave Software",
          "link": "https://brave.com/",
          "originalUrl": "Contributor sent the hi-res version through email",
          "license": "https://brave.com/about/"
        },
        {
          "name": "ntp-2020/2021-2",
          "source": "background-image-source.avif",
          "author": "Brave Software",
          "link": "https://brave.com/",
          "originalUrl": "Contributor sent the hi-res version through email",
          "license": "https://brave.com/about/"
        }
      ]
    }"#;

    // `kTestEmptyComponent` من نفس ملف الاختبار حرفيًا.
    const TEST_EMPTY_COMPONENT: &str = r#"{
        "schemaVersion": 2
    }"#;

    #[test]
    fn default_data_has_chrome_background_wallpaper_prefix() {
        let data = NtpBackgroundImagesData::default();
        assert_eq!(data.url_prefix, "chrome://background-wallpaper/");
        assert!(!data.is_valid());
    }

    // بند 20: DCHECK الأصل (ntp_background_images_data.cc:131)
    // يوقف في debug فقط؛ في release لا إيقاف ويرجع قاموسًا
    // فارغًا كما `if (!IsValid()) return {}` في :133-135.
    // الاختبار ينجح في البناءين: should_panic مشروط
    // بـdebug_assertions، وبلا debug_assertions يصل لتأكيد
    // الفراغ.
    #[test]
    #[cfg_attr(
        debug_assertions,
        should_panic(expected = "DCHECK(index < backgrounds.size())")
    )]
    fn get_background_at_out_of_range_debug_stops_release_returns_empty() {
        let data = NtpBackgroundImagesData::default();
        let dict = data.get_background_at(0);
        assert!(dict.is_empty());
    }

    // غير فارغ وخارج الحد: الأصل release سلوك غير معرّف
    // (IsValid يفحص الفراغ فقط)؛ السلوك المختار هنا فارغ
    // بلا إنهاء، مثبّت صراحة لا مدّعى أنه سلوك الأصل.
    #[test]
    #[cfg_attr(
        debug_assertions,
        should_panic(expected = "DCHECK(index < backgrounds.size())")
    )]
    fn get_background_at_nonempty_out_of_range_chosen_empty() {
        let mut data = NtpBackgroundImagesData::default();
        data.backgrounds
            .push(Background::for_unit_test("a.webp", "author", "link"));
        let dict = data.get_background_at(1);
        assert!(dict.is_empty());
    }

    #[test]
    fn empty_object_and_wrong_schema_are_invalid() {
        // حالتا InternalDataTest: "{}" وkTestEmptyComponent.
        for json in ["{}", TEST_EMPTY_COMPONENT] {
            let data = NtpBackgroundImagesData::from_json(json, "/installed");
            assert!(!data.is_valid(), "json: {json}");
            assert!(data.backgrounds.is_empty());
            assert_eq!(data.url_prefix, "chrome://background-wallpaper/");
        }
    }

    #[test]
    fn invalid_json_is_invalid() {
        for json in [
            "",
            "not json",
            "[1,2]",
            "{\"schemaVersion\":1",
            "{\"schemaVersion\":1} x",
        ] {
            let data = NtpBackgroundImagesData::from_json(json, "/installed");
            assert!(!data.is_valid(), "json: {json}");
        }
    }

    #[test]
    fn test_background_images_parse_like_original() {
        let data = NtpBackgroundImagesData::from_json(TEST_BACKGROUND_IMAGES, "/installed/dir");
        assert!(data.is_valid());
        assert_eq!(
            data.backgrounds,
            [
                Background {
                    file_path: "/installed/dir/background-image-source.webp".to_string(),
                    author: "Brave Software".to_string(),
                    link: "https://brave.com/".to_string(),
                },
                Background {
                    file_path: "/installed/dir/background-image-source.avif".to_string(),
                    author: "Brave Software".to_string(),
                    link: "https://brave.com/".to_string(),
                },
            ]
        );
    }

    #[test]
    fn get_background_at_keys_sorted_like_dict_value_storage() {
        // عيب-60: تخزين base::DictValue مرتب بالمفتاح، فالترتيب
        // أبجدي لا ترتيب استدعاءات Set في الأصل.
        let data = NtpBackgroundImagesData::from_json(TEST_BACKGROUND_IMAGES, "/installed/dir");
        let dict = data.get_background_at(1);
        assert_eq!(
            dict.entries(),
            [
                (
                    "author".to_string(),
                    DictValue::String("Brave Software".to_string()),
                ),
                ("isBackground".to_string(), DictValue::Bool(true)),
                (
                    "link".to_string(),
                    DictValue::String("https://brave.com/".to_string()),
                ),
                ("type".to_string(), DictValue::String("brave".to_string())),
                (
                    "wallpaperImagePath".to_string(),
                    DictValue::String("/installed/dir/background-image-source.avif".to_string()),
                ),
                (
                    "wallpaperImageUrl".to_string(),
                    DictValue::String(
                        "chrome://background-wallpaper/background-image-source.avif".to_string()
                    ),
                ),
            ]
        );
    }

    #[test]
    fn images_missing_required_string_fields_are_skipped() {
        let json = r#"{"schemaVersion": 1, "images": [
            {"author": "a", "link": "l"},
            {"source": "s.png", "link": "l"},
            {"source": "s.png", "author": "a"},
            {"source": 3, "author": "a", "link": "l"},
            {"source": "ok.png", "author": "a", "link": "l"}
        ]}"#;
        let data = NtpBackgroundImagesData::from_json(json, "/dir");
        assert_eq!(data.backgrounds.len(), 1);
        assert_eq!(data.backgrounds[0].file_path, "/dir/ok.png");
    }

    #[test]
    #[should_panic(expected = "image_dict is null")]
    fn non_dict_image_element_stops_like_original_null_deref() {
        // عيب الأصل if (!dict) بدل image_dict: عنصر غير قاموسي
        // يوقف العملية في C++؛ ببند 19 لا تخطي هادئ هنا.
        let json = r#"{"schemaVersion": 1, "images": ["not-a-dict"]}"#;
        let _ = NtpBackgroundImagesData::from_json(json, "/dir");
    }

    #[test]
    fn schema_version_must_be_int_one() {
        for json in [
            r#"{"schemaVersion": "1", "images": []}"#,
            r#"{"schemaVersion": 1.0, "images": []}"#,
            r#"{"images": []}"#,
        ] {
            let data = NtpBackgroundImagesData::from_json(json, "/dir");
            assert!(!data.is_valid(), "json: {json}");
        }
        // بلا قائمة images أصلًا: لا صور، بلا انهيار.
        let data = NtpBackgroundImagesData::from_json(r#"{"schemaVersion": 1}"#, "/dir");
        assert!(!data.is_valid());
    }

    #[test]
    fn chromium_extensions_comments_and_trailing_commas() {
        let json = "{\n// comment\n\"schemaVersion\": 1,\n\"images\": [\n{\"source\": \"a.png\", \"author\": \"x\", \"link\": \"y\",},\n],\n}";
        let data = NtpBackgroundImagesData::from_json(json, "/dir/");
        assert_eq!(data.backgrounds.len(), 1);
        assert_eq!(data.backgrounds[0].file_path, "/dir/a.png");
    }

    #[test]
    fn append_ascii_and_base_name() {
        assert_eq!(append_ascii("", "a.png"), "a.png");
        assert_eq!(append_ascii("/dir", "a.png"), "/dir/a.png");
        assert_eq!(append_ascii("/dir/", "a.png"), "/dir/a.png");
        assert_eq!(base_name("/dir/sub/a.png"), "a.png");
        assert_eq!(base_name("a.png"), "a.png");
        assert_eq!(base_name("/dir/"), "dir");
    }

    #[test]
    fn ordered_dict_set_replaces_and_sorts_by_key() {
        let dict = OrderedDict::new()
            .set("b", DictValue::Bool(false))
            .set("a", DictValue::Bool(true))
            .set("a", DictValue::Bool(false));
        assert_eq!(
            dict.entries(),
            [
                ("a".to_string(), DictValue::Bool(false)),
                ("b".to_string(), DictValue::Bool(false)),
            ]
        );
    }

    #[test]
    fn dict_value_has_null_and_double_like_base_value() {
        let dict = OrderedDict::new()
            .set("n", DictValue::Null)
            .set("d", DictValue::Double(1.5));
        assert_eq!(dict.get("n"), Some(&DictValue::Null));
        assert_eq!(dict.get("d"), Some(&DictValue::Double(1.5)));
    }
}
