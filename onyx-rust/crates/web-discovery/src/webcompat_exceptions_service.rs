/* Copyright (c) 2024 The Brave Authors. All rights reserved.
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this file,
 * You can obtain one at https://mozilla.org/MPL/2.0/. */

//! خدمة استثناءات WebCompat — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفان بترتيب الأصل وقيمهما وفروعهما حرفيًا:
//! - `components/webcompat/content/browser/
//!   webcompat_exceptions_service.h` (namespace `webcompat`)
//! - `components/webcompat/content/browser/
//!   webcompat_exceptions_service.cc`
//!
//! اختبار الأصل `components/webcompat/content/test/
//! webcompat_exceptions_unittest.cc` منعكس جزئيًا أسفل
//! الملف: حالات `kTestCases` العشرون بنفس البيانات
//! والترتيب عبر `SetRulesForTesting` و`GetPatterns`؛
//! أجزاء `HostContentSettingsMap` و`brave_shields::
//! SetWebcompatEnabled`/`IsWebcompatEnabled` وملف
//! التعريف عند حدود Chromium/Shields غير المترجمة هنا
//! (عيب صريح).
//!
//! قائمة الاستثناءات تأتي من مكوّن Brave Local Data
//! بسيرفر/تحديث خارج السورس؛ المترجم هنا عميل فقط
//! (تحليل القواعد وتقديمها)، والقائمة تحتاج مقابلًا
//! عندنا ولا تُخترع (عيب صريح في وثيقة الموجة).
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `content_settings::mojom::ContentSettingsType`
//!   (Chromium) ممثل بـ[`ContentSettingsType`] بالمتغيرات
//!   العشرين التي يستعملها الأصل فقط وبأسمائها؛ قيمها
//!   الرقمية في Chromium عند حد الربط.
//! - `ContentSettingsPattern::FromString` (Chromium) عند
//!   حد الربط: النمط محفوظ نصه كما ورد في القائمة،
//!   وتحليله ومطابقته للعناوين عند الحد.
//! - `base::JSONReader::Read` بـ
//!   `JSON_PARSE_CHROMIUM_EXTENSIONS` و`base::Value`
//!   (Chromium، ليست في اللقطة) ممثلان بمحلل JSON صغير
//!   و[`Value`] داخل هذه الوحدة؛ امتدادات Chromium
//!   (تعليقات `//` و`/* */` وفواصل أخيرة زائدة) مقبولة
//!   كما في الأصل، والمفاتيح المكررة آخرها يغلب كما في
//!   `DictValue::Set`. حد عمق التعشيش دفاعي (512) ضد
//!   إجهاض المكدس؛ حد Chromium الدقيق ليس في اللقطة
//!   (عيب باقٍ). و`DLOG(ERROR)` رسائل تُجمع وتُهمل كما
//!   يهملها الأصل بعد تسجيلها.
//! - `LocalDataFilesService`/`LocalDataFilesObserver`
//!   و`base::ThreadPool` وقراءة ملف DAT
//!   (`GetDATFileAsString`) عند حد الربط؛ المترجم هو
//!   بناء مسار الملف وفروع التحليل والقفل والمفرد
//!   (singleton). دورة حياة المفرد في الأصل مؤشر خام
//!   لا يُحرَّر أبدًا، وهنا `OnceLock` بنفس المعنى.
//! - `base::flat_map` ممثل بـ`Vec` أزواج بترتيب الإدخال؛
//!   ترتيب مفاتيح flat_map عند حد الربط.
//!
//! ## بندا 19 و20 — فروع الإيقاف الفوري
//! - دوال `base::Value` ‏(`GetList`/`GetDict`/
//!   `GetString`) يحرسها `DCHECK` في Chromium لا
//!   `CHECK`، كما وثّقت وحدتا p3a وcosmetic-filters
//!   داخل المشروع؛ فلا إيقاف إنتاجي على نوع خاطئ.
//!   هنا يقابلها `debug_assert!` وقيمة فارغة في
//!   release (نمط p3a/cosmetic-filters)، لا `panic!`
//!   بدعوى CHECK غير موجود (بند 20). مواضع الأصل:
//!   `GetString` غير محروس على عناصر JSON في
//!   `webcompat_exceptions_service.cc:91` و`cc:94`
//!   و`cc:97` (عنصر غير نصي يقرأ فارغًا في release
//!   فيُسجَّل استثناءً غير معروف أو نمطًا فارغًا بحسب
//!   موضعه، بلا إنهاء)، و`GetList`/`GetDict` محروسة
//!   قبل النداء (`cc:88` قبل `cc:92`، و`cc:119` قبل
//!   `cc:124`، و`cc:125` قبل `cc:131`، و`cc:135` قبل
//!   `cc:136`) فلا تُبلغ بقيمة خاطئة عبر المسارات
//!   العامة هنا كما في الأصل. ولا يمتد أي إيقاف
//!   لأخطاء عادية أخرى (اسم استثناء غير معروف وقواعد
//!   مشوهة وأخطاء تحليل JSON تُسجَّل وتُتخطى كما الأصل).
//! - غياب مفتاح `exceptions` في قاعدة: الأصل يفك مؤشر
//!   `Find` الفارغ (`exceptions->is_list()`) وهو سلوك
//!   غير معرّف لا فرع `CHECK`/`NOTREACHED` مقصود؛ هنا
//!   يُعامل كقائمة مشوهة مسجلة (انحراف موثق، لا توسعة
//!   للإيقاف الفوري لأخطاء تشغيل عادية).

use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

/// يقابل `content_settings::mojom::ContentSettingsType`
/// بالمتغيرات التي يستعملها الأصل في
/// `kWebcompatNamesToType` فقط وبترتيب ورودها.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ContentSettingsType {
    /// يقابل `BRAVE_FINGERPRINTING_V2`.
    BraveFingerprintingV2,
    /// يقابل `BRAVE_WEBCOMPAT_AUDIO`.
    BraveWebcompatAudio,
    /// يقابل `BRAVE_WEBCOMPAT_CANVAS`.
    BraveWebcompatCanvas,
    /// يقابل `BRAVE_WEBCOMPAT_DEVICE_MEMORY`.
    BraveWebcompatDeviceMemory,
    /// يقابل `BRAVE_WEBCOMPAT_EVENT_SOURCE_POOL`.
    BraveWebcompatEventSourcePool,
    /// يقابل `BRAVE_WEBCOMPAT_FONT`.
    BraveWebcompatFont,
    /// يقابل `BRAVE_WEBCOMPAT_HARDWARE_CONCURRENCY`.
    BraveWebcompatHardwareConcurrency,
    /// يقابل `BRAVE_WEBCOMPAT_KEYBOARD`.
    BraveWebcompatKeyboard,
    /// يقابل `BRAVE_WEBCOMPAT_LANGUAGE`.
    BraveWebcompatLanguage,
    /// يقابل `BRAVE_WEBCOMPAT_MEDIA_DEVICES`.
    BraveWebcompatMediaDevices,
    /// يقابل `BRAVE_WEBCOMPAT_PLUGINS`.
    BraveWebcompatPlugins,
    /// يقابل `BRAVE_REFERRERS`.
    BraveReferrers,
    /// يقابل `BRAVE_WEBCOMPAT_SCREEN`.
    BraveWebcompatScreen,
    /// يقابل `BRAVE_WEBCOMPAT_SPEECH_SYNTHESIS`.
    BraveWebcompatSpeechSynthesis,
    /// يقابل `BRAVE_WEBCOMPAT_USB_DEVICE_SERIAL_NUMBER`.
    BraveWebcompatUsbDeviceSerialNumber,
    /// يقابل `BRAVE_WEBCOMPAT_USER_AGENT`.
    BraveWebcompatUserAgent,
    /// يقابل `BRAVE_WEBCOMPAT_WEBGL`.
    BraveWebcompatWebgl,
    /// يقابل `BRAVE_WEBCOMPAT_WEBGL2`.
    BraveWebcompatWebgl2,
    /// يقابل `BRAVE_WEBCOMPAT_WEBGPU`.
    BraveWebcompatWebgpu,
    /// يقابل `BRAVE_WEBCOMPAT_WEB_SOCKETS_POOL`.
    BraveWebcompatWebSocketsPool,
}

/// يقابل `PatternsByWebcompatTypeMap`؛ النمط نصه كما ورد
/// (تحليل `ContentSettingsPattern` عند حد الربط).
pub type PatternsByWebcompatTypeMap = Vec<(ContentSettingsType, Vec<String>)>;

/// يقابل `#define WEBCOMPAT_EXCEPTIONS_JSON_FILE`.
pub const WEBCOMPAT_EXCEPTIONS_JSON_FILE: &str = "webcompat-exceptions.json";
/// يقابل `#define WEBCOMPAT_EXCEPTIONS_JSON_FILE_VERSION`.
pub const WEBCOMPAT_EXCEPTIONS_JSON_FILE_VERSION: &str = "1";

// WebcompatExceptionService keys
/// يقابل `kInclude`.
pub const K_INCLUDE: &str = "include";
/// يقابل `kExceptions`.
pub const K_EXCEPTIONS: &str = "exceptions";

/// يقابل `kWebcompatNamesToType` بترتيب كتابته حرفيًا.
pub const K_WEBCOMPAT_NAMES_TO_TYPE: [(&str, ContentSettingsType); 20] = [
    (
        "all-fingerprinting",
        ContentSettingsType::BraveFingerprintingV2,
    ),
    ("audio", ContentSettingsType::BraveWebcompatAudio),
    ("canvas", ContentSettingsType::BraveWebcompatCanvas),
    (
        "device-memory",
        ContentSettingsType::BraveWebcompatDeviceMemory,
    ),
    (
        "eventsource-pool",
        ContentSettingsType::BraveWebcompatEventSourcePool,
    ),
    ("font", ContentSettingsType::BraveWebcompatFont),
    (
        "hardware-concurrency",
        ContentSettingsType::BraveWebcompatHardwareConcurrency,
    ),
    ("keyboard", ContentSettingsType::BraveWebcompatKeyboard),
    ("language", ContentSettingsType::BraveWebcompatLanguage),
    (
        "media-devices",
        ContentSettingsType::BraveWebcompatMediaDevices,
    ),
    ("plugins", ContentSettingsType::BraveWebcompatPlugins),
    ("referrer", ContentSettingsType::BraveReferrers),
    ("screen", ContentSettingsType::BraveWebcompatScreen),
    (
        "speech-synthesis",
        ContentSettingsType::BraveWebcompatSpeechSynthesis,
    ),
    (
        "usb-device-serial-number",
        ContentSettingsType::BraveWebcompatUsbDeviceSerialNumber,
    ),
    ("user-agent", ContentSettingsType::BraveWebcompatUserAgent),
    ("webgl", ContentSettingsType::BraveWebcompatWebgl),
    ("webgl2", ContentSettingsType::BraveWebcompatWebgl2),
    ("webgpu", ContentSettingsType::BraveWebcompatWebgpu),
    (
        "websockets-pool",
        ContentSettingsType::BraveWebcompatWebSocketsPool,
    ),
];

/// قيمة `base::Value` بقدر ما يفحصه الأصل:
/// `is_list`/`is_dict`/`is_string` و`GetList`/`GetDict`/
/// `GetString` و`DictValue::Find`.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    /// يقابل قيمة فارغة.
    Null,
    /// يقابل قيمة منطقية.
    Bool(bool),
    /// يقابل قيمة عددية.
    Number(f64),
    /// يقابل قيمة نصية.
    String(String),
    /// يقابل `base::ListValue`.
    List(Vec<Value>),
    /// يقابل `base::DictValue` بأزواج مرتبة.
    Dict(Vec<(String, Value)>),
}

impl Value {
    fn is_list(&self) -> bool {
        matches!(self, Value::List(_))
    }

    fn is_dict(&self) -> bool {
        matches!(self, Value::Dict(_))
    }

    fn is_string(&self) -> bool {
        matches!(self, Value::String(_))
    }

    fn get_list(&self) -> &[Value] {
        // base::Value::GetList يحرسه DCHECK لا CHECK
        // (بند 20)؛ في release قيمة فارغة.
        debug_assert!(self.is_list(), "DCHECK(is_list)");
        match self {
            Value::List(list) => list,
            _ => &[],
        }
    }

    fn get_dict(&self) -> &[(String, Value)] {
        // base::Value::GetDict يحرسه DCHECK لا CHECK
        // (بند 20)؛ في release قيمة فارغة.
        debug_assert!(self.is_dict(), "DCHECK(is_dict)");
        match self {
            Value::Dict(dict) => dict,
            _ => &[],
        }
    }

    fn get_string(&self) -> &str {
        // base::Value::GetString يحرسه DCHECK لا CHECK
        // (بند 20)؛ في release قيمة فارغة.
        debug_assert!(self.is_string(), "DCHECK(is_string)");
        match self {
            Value::String(text) => text,
            _ => "",
        }
    }
}

fn dict_find<'a>(dict: &'a [(String, Value)], key: &str) -> Option<&'a Value> {
    dict.iter()
        .find(|(entry_key, _)| entry_key == key)
        .map(|(_, value)| value)
}

/// يقابل `AddRule` من الـanonymous namespace بفروعه
/// حرفيًا؛ `pattern` نص النمط (تحليله عند حد الربط).
fn add_rule(
    pattern: &str,
    exception_string: &str,
    patterns_by_webcompat_type: &mut PatternsByWebcompatTypeMap,
) -> bool {
    let webcompat_type = K_WEBCOMPAT_NAMES_TO_TYPE
        .iter()
        .find(|(name, _)| *name == exception_string)
        .map(|(_, webcompat_type)| *webcompat_type);
    if let Some(webcompat_type) = webcompat_type {
        // patterns_by_webcompat_type[webcompat_type].push_back(pattern)
        // في الأصل (cc:75-78): إدخال عند الغياب ثم دفع.
        if let Some((_, patterns)) = patterns_by_webcompat_type
            .iter_mut()
            .find(|(existing, _)| *existing == webcompat_type)
        {
            patterns.push(pattern.to_string());
        } else {
            patterns_by_webcompat_type.push((webcompat_type, vec![pattern.to_string()]));
        }
        return true;
    }
    false
}

/// يقابل `AddRules` بفروعه حرفيًا؛ رسائل `DLOG(ERROR)`
/// تُجمع في `errors` ويهملها المستدعي كما الأصل.
fn add_rules(
    include_strings: &[Value],
    rule_dict: &[(String, Value)],
    patterns_by_webcompat_type: &mut PatternsByWebcompatTypeMap,
    errors: &mut Vec<String>,
) {
    let exceptions = dict_find(rule_dict, K_EXCEPTIONS);
    if let Some(exceptions) = exceptions.filter(|value| value.is_list()) {
        for include_string in include_strings {
            // ContentSettingsPattern::FromString(include_string.GetString())
            let pattern = include_string.get_string().to_string();
            for exception in exceptions.get_list() {
                let success =
                    add_rule(&pattern, exception.get_string(), patterns_by_webcompat_type);
                if !success {
                    errors.push(format!(
                        "Unrecognized webcompat exception {}",
                        exception.get_string()
                    ));
                }
            }
        }
    } else {
        errors.push(format!(
            "Malformed exceptions list in {WEBCOMPAT_EXCEPTIONS_JSON_FILE}"
        ));
    }
}

/// يقابل `ParseJsonRules` بفروعه وترتيبها حرفيًا.
fn parse_json_rules(
    contents: &str,
    patterns_by_webcompat_type: &mut PatternsByWebcompatTypeMap,
    errors: &mut Vec<String>,
) {
    if contents.is_empty() {
        // We don't have the file yet.
        return;
    }
    let json_root = parse_json(contents);
    let Some(json_root) = json_root else {
        errors.push(format!("Failed to parse {WEBCOMPAT_EXCEPTIONS_JSON_FILE}"));
        return;
    };
    if !json_root.is_list() {
        errors.push(format!(
            "Didn't find expected list in {WEBCOMPAT_EXCEPTIONS_JSON_FILE}"
        ));
        return;
    }
    for rule in json_root.get_list() {
        if !rule.is_dict() {
            // Something is wrong with the rule definition; skip it.
            errors.push(format!(
                "Found a malformed rule in {WEBCOMPAT_EXCEPTIONS_JSON_FILE}"
            ));
            continue;
        }
        let rule_dict = rule.get_dict();
        let include = dict_find(rule_dict, K_INCLUDE);
        match include {
            None => errors.push("No include parameter found".to_string()),
            Some(include) if include.is_list() => {
                add_rules(
                    include.get_list(),
                    rule_dict,
                    patterns_by_webcompat_type,
                    errors,
                );
            }
            Some(include) if include.is_string() => {
                errors.push("Not implemented yet".to_string());
            }
            Some(_) => {
                errors.push(format!(
                    "Malformed include attribute in {WEBCOMPAT_EXCEPTIONS_JSON_FILE}"
                ));
            }
        }
    }
}

/// محلل JSON صغير بديل حد عن `base::JSONReader` بـ
/// `JSON_PARSE_CHROMIUM_EXTENSIONS`: تعليقات وفواصل أخيرة
/// زائدة مقبولة كما في الأصل. JSON المشوه خطأ عادي يرجع
/// `None` فيسجله المستدعي ويتخطاه، بلا إيقاف فوري
/// (بند 19).
fn parse_json(contents: &str) -> Option<Value> {
    let bytes = contents.as_bytes();
    let mut parser = JsonParser {
        bytes,
        pos: 0,
        depth: 0,
    };
    parser.skip_whitespace_and_comments()?;
    let value = parser.parse_value()?;
    parser.skip_whitespace_and_comments()?;
    if parser.pos == bytes.len() {
        Some(value)
    } else {
        None
    }
}

// حد سلامة Rust ضد تعشيش عدائي يجهض المكدس؛ حد Chromium
// الدقيق ليس في اللقطة (عيب موثق في رأس الملف).
const MAX_DEPTH: usize = 512;

struct JsonParser<'a> {
    bytes: &'a [u8],
    pos: usize,
    depth: usize,
}

impl JsonParser<'_> {
    fn skip_whitespace_and_comments(&mut self) -> Option<()> {
        loop {
            while self.pos < self.bytes.len()
                && matches!(self.bytes[self.pos], b' ' | b'\t' | b'\n' | b'\r')
            {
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
                    .position(|window| window == b"*/")?;
                self.pos += 2 + end + 2;
            } else {
                return Some(());
            }
        }
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn parse_value(&mut self) -> Option<Value> {
        self.skip_whitespace_and_comments()?;
        self.depth += 1;
        if self.depth > MAX_DEPTH {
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
        if self.bytes[self.pos..].starts_with(literal.as_bytes()) {
            self.pos += literal.len();
            Some(value)
        } else {
            None
        }
    }

    fn parse_number(&mut self) -> Option<Value> {
        // قواعد عدد JSON كما يقبلها JSONReader: لا `+` أولي
        // ولا صفر بادئ ولا نقطة بلا أرقام بعدها.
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
        if self.peek() == Some(b'.') {
            self.pos += 1;
            if !matches!(self.peek(), Some(b'0'..=b'9')) {
                return None;
            }
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
        }
        if matches!(self.peek(), Some(b'e' | b'E')) {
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
        std::str::from_utf8(&self.bytes[start..self.pos])
            .ok()?
            .parse::<f64>()
            .ok()
            .map(Value::Number)
    }

    fn parse_string(&mut self) -> Option<String> {
        if self.peek()? != b'"' {
            return None;
        }
        self.pos += 1;
        let mut text = String::new();
        loop {
            let byte = self.peek()?;
            self.pos += 1;
            match byte {
                b'"' => return Some(text),
                b'\\' => {
                    let escape = self.peek()?;
                    self.pos += 1;
                    match escape {
                        b'"' => text.push('"'),
                        b'\\' => text.push('\\'),
                        b'/' => text.push('/'),
                        b'b' => text.push('\u{0008}'),
                        b'f' => text.push('\u{000C}'),
                        b'n' => text.push('\n'),
                        b'r' => text.push('\r'),
                        b't' => text.push('\t'),
                        b'u' => {
                            let code = self.parse_hex4()?;
                            if (0xD800..0xDC00).contains(&code) {
                                // Surrogate pair: الثاني يجب أن
                                // يكون low surrogate، وإلا فهو
                                // JSON مشوه (خطأ عادي لا إيقاف).
                                if self.bytes[self.pos..].starts_with(b"\\u") {
                                    self.pos += 2;
                                    let low = self.parse_hex4()?;
                                    if (0xDC00..0xE000).contains(&low) {
                                        let combined =
                                            0x10000 + ((code - 0xD800) << 10) + (low - 0xDC00);
                                        text.push(char::from_u32(combined)?);
                                        continue;
                                    }
                                }
                                return None;
                            }
                            text.push(char::from_u32(code)?);
                        }
                        _ => return None,
                    }
                }
                // حروف تحكم خام داخل نص JSON مشوهة.
                _ if byte < 0x20 => return None,
                _ => {
                    // Copy the full UTF-8 sequence.
                    let start = self.pos - 1;
                    let width = utf8_width(byte)?;
                    let end = start + width;
                    text.push_str(std::str::from_utf8(self.bytes.get(start..end)?).ok()?);
                    self.pos = end;
                }
            }
        }
    }

    fn parse_hex4(&mut self) -> Option<u32> {
        let slice = self.bytes.get(self.pos..self.pos + 4)?;
        let text = std::str::from_utf8(slice).ok()?;
        let value = u32::from_str_radix(text, 16).ok()?;
        self.pos += 4;
        Some(value)
    }

    fn parse_list(&mut self) -> Option<Value> {
        self.pos += 1; // '['
        let mut list = Vec::new();
        self.skip_whitespace_and_comments()?;
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Some(Value::List(list));
        }
        loop {
            list.push(self.parse_value()?);
            self.skip_whitespace_and_comments()?;
            match self.peek()? {
                b',' => {
                    self.pos += 1;
                    self.skip_whitespace_and_comments()?;
                    // فاصلة أخيرة زائدة: من امتدادات Chromium.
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

    fn parse_dict(&mut self) -> Option<Value> {
        self.pos += 1; // '{'
        let mut dict: Vec<(String, Value)> = Vec::new();
        self.skip_whitespace_and_comments()?;
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Some(Value::Dict(dict));
        }
        loop {
            self.skip_whitespace_and_comments()?;
            let key = self.parse_string()?;
            self.skip_whitespace_and_comments()?;
            if self.peek()? != b':' {
                return None;
            }
            self.pos += 1;
            let value = self.parse_value()?;
            // مفتاح مكرر: آخر قيمة تغلب كما في
            // DictValue::Set عند JSONReader.
            if let Some(existing) = dict.iter_mut().find(|(entry_key, _)| *entry_key == key) {
                existing.1 = value;
            } else {
                dict.push((key, value));
            }
            self.skip_whitespace_and_comments()?;
            match self.peek()? {
                b',' => {
                    self.pos += 1;
                    self.skip_whitespace_and_comments()?;
                    // فاصلة أخيرة زائدة: من امتدادات Chromium.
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
}

const fn utf8_width(first: u8) -> Option<usize> {
    if first < 0x80 {
        Some(1)
    } else if first >> 5 == 0b110 {
        Some(2)
    } else if first >> 4 == 0b1110 {
        Some(3)
    } else if first >> 3 == 0b11110 {
        Some(4)
    } else {
        None
    }
}

// The WebcompatExceptionsService loads a list of site-specific webcompat
// exceptions from the Brave Local Data component and provides these exceptions
// as needed. GetPatterns can be called by any thread, because
// HostContentSettingsMap requires it.

/// يقابل `class WebcompatExceptionsService`؛ وراثة
/// `LocalDataFilesObserver` و`LocalDataFilesService*`
/// عند حد الربط.
#[derive(Debug, Default)]
pub struct WebcompatExceptionsService {
    // Use around accesses to |patterns_by_webcompat_type_| to guarantee
    // thread safety.
    patterns_by_webcompat_type: Mutex<PatternsByWebcompatTypeMap>,
}

static SINGLETON: OnceLock<WebcompatExceptionsService> = OnceLock::new();

impl WebcompatExceptionsService {
    /// يقابل المنشئ؛ `local_data_files_service` عند حد
    /// الربط.
    pub fn new() -> Self {
        Self::default()
    }

    /// يقابل `LoadWebcompatExceptions` في بناء المسار:
    /// `install_dir/WEBCOMPAT_EXCEPTIONS_JSON_FILE_VERSION/
    /// WEBCOMPAT_EXCEPTIONS_JSON_FILE`. النشر على
    /// `ThreadPool` وقراءة الملف عند حد الربط.
    pub fn exceptions_file_path(install_dir: &Path) -> PathBuf {
        install_dir
            .join(WEBCOMPAT_EXCEPTIONS_JSON_FILE_VERSION)
            .join(WEBCOMPAT_EXCEPTIONS_JSON_FILE)
    }

    // Callable from any thread; needed for functions like
    // HostContentSettingsMap::GetContentSetting(...)

    /// يقابل `GetPatterns(ContentSettingsType
    /// webcompat_type)`: نسخة من الأنماط أو قائمة فارغة.
    pub fn get_patterns(&self, webcompat_type: ContentSettingsType) -> Vec<String> {
        let patterns_by_webcompat_type = lock_unpoisoned(&self.patterns_by_webcompat_type);
        patterns_by_webcompat_type
            .iter()
            .find(|(existing, _)| *existing == webcompat_type)
            .map(|(_, patterns)| patterns.clone())
            .unwrap_or_default()
    }

    /// يقابل `SetRules` تحت القفل.
    fn set_rules(&self, patterns_by_webcompat_type: PatternsByWebcompatTypeMap) {
        *lock_unpoisoned(&self.patterns_by_webcompat_type) = patterns_by_webcompat_type;
    }

    /// يقابل `SetRulesForTesting(const std::string&
    /// json_string)`.
    pub fn set_rules_for_testing(&self, json_string: &str) {
        let mut patterns_by_webcompat_type = Vec::new();
        let mut errors = Vec::new();
        parse_json_rules(json_string, &mut patterns_by_webcompat_type, &mut errors);
        self.set_rules(patterns_by_webcompat_type);
    }

    // implementation of LocalDataFilesObserver

    /// يقابل `OnComponentReady` في بناء مسار الملف؛
    /// التحميل الفعلي عند حد الربط. `component_id` و
    /// `manifest` لا يستعملهما الأصل.
    pub fn on_component_ready(
        &self,
        _component_id: &str,
        install_dir: &Path,
        _manifest: &str,
    ) -> PathBuf {
        Self::exceptions_file_path(install_dir)
    }

    /// يقابل `CreateInstance`؛ `local_data_files_service`
    /// عند حد الربط، والمفرد لا يُحرَّر كما الأصل.
    pub fn create_instance() -> &'static WebcompatExceptionsService {
        SINGLETON.get_or_init(WebcompatExceptionsService::new)
    }

    /// يقابل `GetInstance()`: `None` يقابل `nullptr` قبل
    /// الإنشاء.
    pub fn get_instance() -> Option<&'static WebcompatExceptionsService> {
        SINGLETON.get()
    }
}

/// قفل بلا إيقاف على التسمم: قفل الأصل
/// (`base::Lock` حول `patterns_by_webcompat_type_`) لا
/// يعرف التسمم، فتسمم قفل Rust (لا يحدث إلا بعد
/// `panic!` أثناء حمل القفل) ليس موضع إيقاف في الأصل
/// ولا يُوسَّع إليه (بند 20)؛ يُسترد الحارس كما هو.
fn lock_unpoisoned<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;

    // انعكاس جزئي لـRemoteSettingsTest من
    // webcompat_exceptions_unittest.cc: حالات kTestCases
    // العشرون بنفس البيانات والترتيب، كل حالة بقاعدة
    // include ‏"*://a.test/*" واستثناء واحد، والتحقق أن
    // النمط صار عند نوعها. أجزاء HostContentSettingsMap
    // وShields عند حدود غير مترجمة (عيب موثق أعلاه).
    #[test]
    fn remote_settings_test_cases() {
        const K_TEST_CASES: [(&str, ContentSettingsType); 20] = [
            (
                "all-fingerprinting",
                ContentSettingsType::BraveFingerprintingV2,
            ),
            ("audio", ContentSettingsType::BraveWebcompatAudio),
            ("canvas", ContentSettingsType::BraveWebcompatCanvas),
            (
                "device-memory",
                ContentSettingsType::BraveWebcompatDeviceMemory,
            ),
            (
                "eventsource-pool",
                ContentSettingsType::BraveWebcompatEventSourcePool,
            ),
            ("font", ContentSettingsType::BraveWebcompatFont),
            (
                "hardware-concurrency",
                ContentSettingsType::BraveWebcompatHardwareConcurrency,
            ),
            ("keyboard", ContentSettingsType::BraveWebcompatKeyboard),
            ("language", ContentSettingsType::BraveWebcompatLanguage),
            (
                "media-devices",
                ContentSettingsType::BraveWebcompatMediaDevices,
            ),
            ("plugins", ContentSettingsType::BraveWebcompatPlugins),
            ("referrer", ContentSettingsType::BraveReferrers),
            ("screen", ContentSettingsType::BraveWebcompatScreen),
            (
                "speech-synthesis",
                ContentSettingsType::BraveWebcompatSpeechSynthesis,
            ),
            (
                "usb-device-serial-number",
                ContentSettingsType::BraveWebcompatUsbDeviceSerialNumber,
            ),
            ("user-agent", ContentSettingsType::BraveWebcompatUserAgent),
            ("webgl", ContentSettingsType::BraveWebcompatWebgl),
            ("webgl2", ContentSettingsType::BraveWebcompatWebgl2),
            ("webgpu", ContentSettingsType::BraveWebcompatWebgpu),
            (
                "websockets-pool",
                ContentSettingsType::BraveWebcompatWebSocketsPool,
            ),
        ];
        let service = WebcompatExceptionsService::new();
        for (name, webcompat_type) in K_TEST_CASES {
            // Check the default: no patterns yet for this type
            // from a fresh rule set.
            let json_string = format!(
                "[{{\n      \"include\": [\n        \"*://a.test/*\"\n      ],\n      \
                 \"exceptions\": [\n        \"{name}\"\n      ],\n      \"issue\": \"test\"\n    }}]"
            );
            service.set_rules_for_testing(&json_string);
            assert_eq!(
                service.get_patterns(webcompat_type),
                vec!["*://a.test/*".to_string()],
                "case {name}"
            );
        }
    }

    #[test]
    fn parse_json_rules_error_branches() {
        let service = WebcompatExceptionsService::new();
        // Empty contents: we don't have the file yet.
        service.set_rules_for_testing("");
        assert!(service
            .get_patterns(ContentSettingsType::BraveWebcompatWebgl)
            .is_empty());
        // Unparseable and non-list roots leave no rules.
        service.set_rules_for_testing("not json");
        service.set_rules_for_testing("{}");
        assert!(service
            .get_patterns(ContentSettingsType::BraveWebcompatWebgl)
            .is_empty());
        // Malformed rule, missing include, string include,
        // malformed include, malformed exceptions, missing
        // exceptions key (ordinary error here; null deref
        // UB in the original, not a CHECK branch) and an
        // unrecognized exception are all skipped; the one
        // valid rule still lands.
        service.set_rules_for_testing(
            r#"[
              "malformed",
              {"exceptions": ["webgl"]},
              {"include": "*://a.test/*", "exceptions": ["webgl"]},
              {"include": 42, "exceptions": ["webgl"]},
              {"include": ["*://a.test/*"], "exceptions": "webgl"},
              {"include": ["*://b.test/*"]},
              {"include": ["*://a.test/*"], "exceptions": ["nope", "webgl"]}
            ]"#,
        );
        assert_eq!(
            service.get_patterns(ContentSettingsType::BraveWebcompatWebgl),
            vec!["*://a.test/*".to_string()]
        );
    }

    #[test]
    fn exceptions_file_path_joins_version_and_file() {
        assert_eq!(
            WebcompatExceptionsService::exceptions_file_path(Path::new("/install")),
            PathBuf::from("/install/1/webcompat-exceptions.json")
        );
    }

    #[test]
    fn chromium_extensions_comments_and_trailing_commas() {
        // JSON_PARSE_CHROMIUM_EXTENSIONS في الأصل يقبل
        // التعليقات والفواصل الأخيرة الزائدة.
        let service = WebcompatExceptionsService::new();
        service.set_rules_for_testing(
            "// comment\n[{\"include\": [\"*://a.test/*\",], /* c */ \
             \"exceptions\": [\"webgl\",],},]",
        );
        assert_eq!(
            service.get_patterns(ContentSettingsType::BraveWebcompatWebgl),
            vec!["*://a.test/*".to_string()]
        );
    }

    #[test]
    fn duplicate_keys_last_value_wins() {
        let service = WebcompatExceptionsService::new();
        service.set_rules_for_testing(
            r#"[{"include": "*://a.test/*", "include": ["*://a.test/*"],
                "exceptions": ["webgl"]}]"#,
        );
        assert_eq!(
            service.get_patterns(ContentSettingsType::BraveWebcompatWebgl),
            vec!["*://a.test/*".to_string()]
        );
        service.set_rules_for_testing(
            r#"[{"include": ["*://a.test/*"], "include": "*://a.test/*",
                "exceptions": ["webgl"]}]"#,
        );
        assert!(service
            .get_patterns(ContentSettingsType::BraveWebcompatWebgl)
            .is_empty());
    }

    #[test]
    fn malformed_json_is_ordinary_error_not_panic() {
        // أخطاء تشغيل عادية: تُسجَّل وتُتخطى كما الأصل،
        // بلا توسعة للإيقاف الفوري (بند 19).
        let service = WebcompatExceptionsService::new();
        for contents in [
            // high surrogate بلا low surrogate صالح.
            r#"[{"include": ["*://a.test/*"], "exceptions": ["\ud800A"]}]"#,
            // صفر بادئ في عدد.
            r#"[{"include": ["*://a.test/*"], "exceptions": ["webgl"], "issue": 01}]"#,
            // + أولي في عدد.
            r#"[{"include": ["*://a.test/*"], "exceptions": ["webgl"], "issue": +1}]"#,
            // حرف تحكم خام داخل نص.
            "[{\"include\": [\"*://a.test/*\"], \"exceptions\": [\"web\u{0001}gl\"]}]",
        ] {
            service.set_rules_for_testing(contents);
            assert!(
                service
                    .get_patterns(ContentSettingsType::BraveWebcompatWebgl)
                    .is_empty(),
                "{contents}"
            );
        }
        // تعشيش عميق: فشل تحليل لا إجهاض مكدس.
        let deep = format!("{}{}", "[".repeat(600), "]".repeat(600));
        service.set_rules_for_testing(&deep);
        assert!(service
            .get_patterns(ContentSettingsType::BraveWebcompatWebgl)
            .is_empty());
        // زوج surrogate صالح ما زال يُفك.
        service.set_rules_for_testing(
            r#"[{"include": ["*://a.test/*"], "exceptions": ["webgl"], "issue": "\ud83d\ude00"}]"#,
        );
        assert_eq!(
            service.get_patterns(ContentSettingsType::BraveWebcompatWebgl),
            vec!["*://a.test/*".to_string()]
        );
    }

    // بند 20: GetString يحرسه DCHECK لا CHECK؛ إيقاف
    // في debug فقط، وفي release قيمة فارغة بلا إنهاء.
    #[cfg(debug_assertions)]
    #[test]
    #[should_panic(expected = "DCHECK(is_string)")]
    fn non_string_include_entry_dcheck_panics_in_debug() {
        let service = WebcompatExceptionsService::new();
        service.set_rules_for_testing(r#"[{"include": [42], "exceptions": ["webgl"]}]"#);
    }

    #[cfg(not(debug_assertions))]
    #[test]
    fn non_string_include_entry_reads_empty_in_release() {
        // cc:91 في الأصل: include_string.GetString()
        // بلا حارس؛ فارغ في release فيُسجَّل نمطًا فارغًا.
        let service = WebcompatExceptionsService::new();
        service.set_rules_for_testing(r#"[{"include": [42], "exceptions": ["webgl"]}]"#);
        assert_eq!(
            service.get_patterns(ContentSettingsType::BraveWebcompatWebgl),
            vec![String::new()]
        );
    }

    #[cfg(debug_assertions)]
    #[test]
    #[should_panic(expected = "DCHECK(is_string)")]
    fn non_string_exception_entry_dcheck_panics_in_debug() {
        // cc:94 في الأصل: exception.GetString() بلا حارس.
        let service = WebcompatExceptionsService::new();
        service.set_rules_for_testing(r#"[{"include": ["*://a.test/*"], "exceptions": [42]}]"#);
    }

    #[cfg(not(debug_assertions))]
    #[test]
    fn non_string_exception_entry_reads_empty_in_release() {
        // فارغ في release: استثناء غير معروف يُسجَّل
        // ويُتخطى (cc:95-98) بلا إنهاء.
        let service = WebcompatExceptionsService::new();
        service.set_rules_for_testing(r#"[{"include": ["*://a.test/*"], "exceptions": [42]}]"#);
        assert!(service
            .get_patterns(ContentSettingsType::BraveWebcompatWebgl)
            .is_empty());
    }

    #[cfg(debug_assertions)]
    #[test]
    #[should_panic(expected = "DCHECK(is_list)")]
    fn get_list_on_non_list_dcheck_panics_in_debug() {
        // فرع مستحيل عبر المسارات العامة (حرّاس is_list
        // في الأصل وهنا)؛ الاختبار مباشر على الدالة.
        let _ = Value::Number(42.0).get_list();
    }

    #[cfg(not(debug_assertions))]
    #[test]
    fn get_list_on_non_list_reads_empty_in_release() {
        assert!(Value::Number(42.0).get_list().is_empty());
    }

    #[cfg(debug_assertions)]
    #[test]
    #[should_panic(expected = "DCHECK(is_dict)")]
    fn get_dict_on_non_dict_dcheck_panics_in_debug() {
        // فرع مستحيل عبر المسارات العامة (حارس is_dict
        // في الأصل وهنا)؛ الاختبار مباشر على الدالة.
        let _ = Value::Number(42.0).get_dict();
    }

    #[cfg(not(debug_assertions))]
    #[test]
    fn get_dict_on_non_dict_reads_empty_in_release() {
        assert!(Value::Number(42.0).get_dict().is_empty());
        assert_eq!(Value::Number(42.0).get_string(), "");
    }

    #[test]
    fn poisoned_lock_is_recovered_not_a_stop() {
        // تسمم القفل ليس موضع إيقاف في الأصل فلا يُوسَّع
        // إليه الإيقاف (بند 20).
        let mutex = Mutex::new(vec!["*://a.test/*".to_string()]);
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _guard = mutex.lock().unwrap_or_else(|p| p.into_inner());
            panic!("poison the lock");
        }));
        assert_eq!(lock_unpoisoned(&mutex).len(), 1);
    }
}
