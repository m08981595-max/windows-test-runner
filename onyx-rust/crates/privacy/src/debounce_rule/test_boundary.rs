// Copyright (c) 2021 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! بديل اختبار فقط (`cfg(test)`) لحدود Chromium في
//! [`super::ChromiumBoundary`] و[`crate::pref_service::PrefService`]،
//! حتى تعمل اختبارات `debounce_rule_unittest.cc` الأصلية
//! (brave-core 1.104.1، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b`) على منطق
//! الترجمة نفسه.
//!
//! هذا ليس ترجمة لأي حد وليس تنفيذًا إنتاجيًا ولا يُبنى خارج
//! الاختبارات: `GURL` و`URLPatternSet` وقائمة eTLD وRE2
//! وقارئ JSON وفك الترميز هنا نماذج مصغرة تغطي فقط ما
//! تفرضه حالات اختبار الأصل وتعليقاته (أنماط `*://host/*`
//! و`*.host`، regex بلا بدائل معقدة، JSON قياسي بلا تعليقات
//! Chromium extensions، eTLD+1 بآخر مقطعين). أي سلوك خارج
//! تلك الحالات غير مُتحقق ولا يُدّعى، والقدرات الكاملة لتلك
//! الحدود عيوب مطابقة صريحة في رأس `debounce_rule.rs` حتى
//! يقوم ربط Chromium الحقيقي — لا اختصار لأي قدرة بحجة
//! الخفة أو السرعة (SPEC-AR.md بند 18).

use std::cell::RefCell;

use super::{
    Base64UrlDecodePolicy, ChromiumBoundary, CompiledRegex, Gurl, JsonParseOptions, JsonValue,
    PrivateRegistryFilter, UnescapeRules, UrlPattern, UrlPatternSchemes, UrlPatternSet,
};
use crate::pref_service::{PrefService, Preference};

/// حد اختبار يسجل رسائل `VLOG(1)` بدل طباعتها.
#[derive(Default)]
pub struct TestBoundary {
    vlogs: RefCell<Vec<String>>,
}

impl TestBoundary {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn vlogs(&self) -> Vec<String> {
        self.vlogs.borrow().clone()
    }
}

/// بديل اختبار لسطح `TestingPrefServiceSimple` الذي يستعمله
/// اختبار الأصل: تسجيل pref منطقي وقراءته وتعديله.
#[derive(Default)]
pub struct TestingPrefServiceSimple {
    prefs: Vec<(String, bool)>,
}

impl TestingPrefServiceSimple {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_boolean_pref(&mut self, name: &str, default_value: bool) {
        self.prefs.push((name.to_string(), default_value));
    }

    pub fn set_boolean(&mut self, name: &str, value: bool) {
        if let Some((_, existing)) = self.prefs.iter_mut().find(|(n, _)| n == name) {
            *existing = value;
        } else {
            self.prefs.push((name.to_string(), value));
        }
    }
}

impl PrefService for TestingPrefServiceSimple {
    fn is_managed_preference(&self, _name: &str) -> bool {
        false
    }

    fn get_boolean(&self, name: &str) -> bool {
        self.prefs
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, value)| *value)
            .expect("registered pref")
    }

    fn find_preference(&self, name: &str) -> Option<Preference> {
        self.prefs
            .iter()
            .find(|(n, _)| n == name)
            .map(|(n, value)| Preference {
                name: n.clone(),
                bool_value: *value,
            })
    }
}

fn unescape(value: &str, replace_plus_with_space: bool) -> String {
    let bytes = value.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'%' if i + 2 < bytes.len()
                && (bytes[i + 1] as char).is_ascii_hexdigit()
                && (bytes[i + 2] as char).is_ascii_hexdigit() =>
            {
                let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).expect("hex digits");
                out.push(u8::from_str_radix(hex, 16).expect("hex digits"));
                i += 3;
            }
            b'+' if replace_plus_with_space => {
                out.push(b' ');
                i += 1;
            }
            byte => {
                out.push(byte);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn domain_and_registry(host: &str) -> String {
    let labels: Vec<&str> = host.split('.').collect();
    if labels.len() >= 2 && labels.iter().all(|label| !label.is_empty()) {
        format!("{}.{}", labels[labels.len() - 2], labels[labels.len() - 1])
    } else {
        String::new()
    }
}

fn glob_matches(pattern: &str, text: &str) -> bool {
    // نمط مسار URLPattern في حالات الاختبار: `*` يطابق أي تتابع.
    let mut parts = pattern.split('*');
    let Some(first) = parts.next() else {
        return pattern == text;
    };
    if !text.starts_with(first) {
        return false;
    }
    let mut rest = &text[first.len()..];
    let parts: Vec<&str> = parts.collect();
    for (index, part) in parts.iter().enumerate() {
        if index == parts.len() - 1 {
            return rest.ends_with(part) && rest.len() >= part.len();
        }
        match rest.find(part) {
            Some(position) => rest = &rest[position + part.len()..],
            None => return false,
        }
    }
    rest.is_empty()
}

impl ChromiumBoundary for TestBoundary {
    fn vlog1(&self, message: &str) {
        self.vlogs.borrow_mut().push(message.to_string());
    }

    fn parse_gurl(&self, spec: &str) -> Gurl {
        let invalid = || {
            Gurl::from_boundary_parts(
                spec.to_string(),
                false,
                false,
                String::new(),
                String::new(),
                String::new(),
            )
        };
        if spec.is_empty() || spec.chars().any(|c| c.is_control() || c == ' ') {
            // مسافة داخل الاستعلام يقنّنها GURL الحقيقي؛ حالات
            // الاختبار تصل هنا بعد فك الترميز بمسافة في
            // الاستعلام فقط، فتُقبل وتُقنّن أدناه.
            if !spec.contains('?') {
                return invalid();
            }
        }
        let Some((scheme_raw, rest)) = spec.split_once("://") else {
            return invalid();
        };
        let scheme = scheme_raw.to_ascii_lowercase();
        if scheme.is_empty()
            || !scheme
                .chars()
                .next()
                .expect("non-empty")
                .is_ascii_alphabetic()
            || !scheme
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
        {
            return invalid();
        }
        let authority_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
        let authority = &rest[..authority_end];
        let remainder = &rest[authority_end..];
        let (userinfo, host_port) = match authority.rsplit_once('@') {
            Some((user, host_port)) => (Some(user), host_port),
            None => (None, authority),
        };
        let (host_raw, port) = match host_port.rsplit_once(':') {
            Some((host, port)) if !port.is_empty() && port.chars().all(|c| c.is_ascii_digit()) => {
                (host, Some(port))
            }
            _ => (host_port, None),
        };
        let host = host_raw.to_ascii_lowercase();
        if host.is_empty()
            || !host
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '.' | '_'))
        {
            return invalid();
        }
        if let Some(port) = port {
            if port.parse::<u32>().map_or(true, |value| value > 65535) {
                return invalid();
            }
        }
        let (before_fragment, fragment) = match remainder.split_once('#') {
            Some((before, fragment)) => (before, Some(fragment)),
            None => (remainder, None),
        };
        let (path_raw, query) = match before_fragment.split_once('?') {
            Some((path, query)) => (path, Some(query)),
            None => (before_fragment, None),
        };
        let path = if path_raw.is_empty() {
            "/".to_string()
        } else {
            path_raw.replace(' ', "%20")
        };
        let mut canonical = format!("{scheme}://");
        if let Some(userinfo) = userinfo {
            canonical.push_str(userinfo);
            canonical.push('@');
        }
        canonical.push_str(&host);
        if let Some(port) = port {
            canonical.push(':');
            canonical.push_str(port);
        }
        canonical.push_str(&path);
        if let Some(query) = query {
            canonical.push('?');
            canonical.push_str(
                &query
                    .replace(' ', "+")
                    .replace('(', "%28")
                    .replace(')', "%29"),
            );
        }
        if let Some(fragment) = fragment {
            canonical.push('#');
            canonical.push_str(fragment);
        }
        let scheme_is_http_or_https = scheme == "http" || scheme == "https";
        Gurl::from_boundary_parts(canonical, true, scheme_is_http_or_https, scheme, host, path)
    }

    fn canonicalize_host_for_matching(&self, host: &str) -> String {
        host.to_ascii_lowercase()
            .strip_prefix("*.")
            .map(str::to_string)
            .unwrap_or_else(|| host.to_ascii_lowercase())
    }

    fn get_domain_and_registry(&self, host: &str, _filter: PrivateRegistryFilter) -> String {
        domain_and_registry(host)
    }

    fn same_domain_or_host(
        &self,
        url1: &Gurl,
        url2: &Gurl,
        _filter: PrivateRegistryFilter,
    ) -> bool {
        let domain1 = domain_and_registry(url1.host());
        let domain2 = domain_and_registry(url2.host());
        (!domain1.is_empty() && domain1 == domain2)
            || (!url1.host().is_empty() && url1.host() == url2.host())
    }

    fn populate_url_pattern_set(
        &self,
        result: &mut UrlPatternSet,
        list: &[JsonValue],
        valid_schemes: UrlPatternSchemes,
        _third_argument: bool,
        error: &mut String,
    ) -> bool {
        let mut patterns = Vec::new();
        for item in list {
            let JsonValue::String(raw) = item else {
                *error = "pattern is not a string".to_string();
                return false;
            };
            let Some((scheme, rest)) = raw.split_once("://") else {
                *error = format!("invalid pattern: {raw}");
                return false;
            };
            let scheme_ok = scheme == "*"
                || (scheme == "http" && valid_schemes.http)
                || (scheme == "https" && valid_schemes.https);
            let Some(slash) = rest.find('/') else {
                *error = format!("invalid pattern: {raw}");
                return false;
            };
            let host = &rest[..slash];
            if !scheme_ok || host.is_empty() {
                *error = format!("invalid pattern: {raw}");
                return false;
            }
            patterns.push(UrlPattern::from_boundary_parts(
                host.to_string(),
                raw.clone(),
            ));
        }
        *result = UrlPatternSet::from_boundary_patterns(patterns);
        true
    }

    fn url_pattern_set_matches_url(&self, set: &UrlPatternSet, url: &Gurl) -> bool {
        set.patterns().iter().any(|pattern| {
            let Some((scheme, rest)) = pattern.raw_pattern().split_once("://") else {
                return false;
            };
            let scheme_matches =
                scheme == "*" || (scheme == url.scheme() && url.scheme_is_http_or_https());
            if !scheme_matches {
                return false;
            }
            let Some(slash) = rest.find('/') else {
                return false;
            };
            let pattern_host = &rest[..slash];
            let pattern_path = &rest[slash..];
            let host_matches = if let Some(suffix) = pattern_host.strip_prefix("*.") {
                url.host()
                    .strip_suffix(suffix)
                    .is_some_and(|prefix| prefix.ends_with('.') && prefix.len() > 1)
            } else {
                pattern_host == url.host()
            };
            host_matches && glob_matches(pattern_path, url.path())
        })
    }

    fn json_reader_read_list(
        &self,
        contents: &str,
        _options: JsonParseOptions,
    ) -> Option<Vec<JsonValue>> {
        let mut parser = JsonParser {
            chars: contents.chars().collect(),
            pos: 0,
        };
        let value = parser.parse_value().ok()?;
        parser.skip_whitespace();
        if parser.pos != parser.chars.len() {
            return None;
        }
        match value {
            JsonValue::List(list) => Some(list),
            _ => None,
        }
    }

    fn compile_regex(&self, pattern: &str, _max_mem: i64) -> Box<dyn CompiledRegex> {
        Box::new(TestRegex::compile(pattern))
    }

    fn unescape_url_component(&self, value: &str, rules: UnescapeRules) -> String {
        unescape(value, rules.replace_plus_with_space)
    }

    fn get_value_for_key_in_query(&self, url: &Gurl, key: &str, out: &mut String) -> bool {
        let spec = url.spec();
        let Some((_, after_question)) = spec.split_once('?') else {
            return false;
        };
        let query = after_question.split('#').next().unwrap_or("");
        for pair in query.split('&') {
            let (pair_key, pair_value) = match pair.split_once('=') {
                Some((k, v)) => (k, v),
                None => (pair, ""),
            };
            if unescape(pair_key, true) == key {
                *out = unescape(pair_value, true);
                return true;
            }
        }
        false
    }

    fn base64_url_decode(
        &self,
        input: &str,
        _policy: Base64UrlDecodePolicy,
        out: &mut String,
    ) -> bool {
        let trimmed = input.trim_end_matches('=');
        if trimmed.len() % 4 == 1 {
            return false;
        }
        let mut buffer: u32 = 0;
        let mut bits = 0;
        let mut bytes = Vec::new();
        for byte in trimmed.bytes() {
            let value = match byte {
                b'A'..=b'Z' => byte - b'A',
                b'a'..=b'z' => byte - b'a' + 26,
                b'0'..=b'9' => byte - b'0' + 52,
                b'-' => 62,
                b'_' => 63,
                _ => return false,
            };
            buffer = (buffer << 6) | u32::from(value);
            bits += 6;
            if bits >= 8 {
                bits -= 8;
                bytes.push((buffer >> bits) as u8);
            }
        }
        match String::from_utf8(bytes) {
            Ok(decoded) => {
                *out = decoded;
                true
            }
            Err(_) => false,
        }
    }
}

// --- قارئ JSON قياسي مصغر لبديل الاختبار فقط ---

struct JsonParser {
    chars: Vec<char>,
    pos: usize,
}

impl JsonParser {
    fn skip_whitespace(&mut self) {
        while self.pos < self.chars.len()
            && matches!(self.chars[self.pos], ' ' | '\t' | '\n' | '\r')
        {
            self.pos += 1;
        }
    }

    fn peek(&mut self) -> Option<char> {
        self.skip_whitespace();
        self.chars.get(self.pos).copied()
    }

    fn expect(&mut self, expected: char) -> Result<(), ()> {
        if self.peek() == Some(expected) {
            self.pos += 1;
            Ok(())
        } else {
            Err(())
        }
    }

    fn parse_value(&mut self) -> Result<JsonValue, ()> {
        match self.peek().ok_or(())? {
            '{' => {
                self.pos += 1;
                let mut dict = Vec::new();
                if self.peek() == Some('}') {
                    self.pos += 1;
                    return Ok(JsonValue::Dict(dict));
                }
                loop {
                    let JsonValue::String(key) = self.parse_value()? else {
                        return Err(());
                    };
                    self.expect(':')?;
                    let value = self.parse_value()?;
                    dict.push((key, value));
                    match self.peek().ok_or(())? {
                        ',' => self.pos += 1,
                        '}' => {
                            self.pos += 1;
                            return Ok(JsonValue::Dict(dict));
                        }
                        _ => return Err(()),
                    }
                }
            }
            '[' => {
                self.pos += 1;
                let mut list = Vec::new();
                if self.peek() == Some(']') {
                    self.pos += 1;
                    return Ok(JsonValue::List(list));
                }
                loop {
                    list.push(self.parse_value()?);
                    match self.peek().ok_or(())? {
                        ',' => self.pos += 1,
                        ']' => {
                            self.pos += 1;
                            return Ok(JsonValue::List(list));
                        }
                        _ => return Err(()),
                    }
                }
            }
            '"' => Ok(JsonValue::String(self.parse_string()?)),
            't' => self.parse_literal("true"),
            'f' => self.parse_literal("false"),
            'n' => self.parse_literal("null"),
            '-' | '0'..='9' => self.parse_number(),
            _ => Err(()),
        }
    }

    fn parse_literal(&mut self, literal: &str) -> Result<JsonValue, ()> {
        for expected in literal.chars() {
            if self.chars.get(self.pos) != Some(&expected) {
                return Err(());
            }
            self.pos += 1;
        }
        Ok(JsonValue::Other)
    }

    fn parse_number(&mut self) -> Result<JsonValue, ()> {
        let start = self.pos;
        while self.pos < self.chars.len()
            && matches!(
                self.chars[self.pos],
                '-' | '+' | '.' | 'e' | 'E' | '0'..='9'
            )
        {
            self.pos += 1;
        }
        if self.pos == start {
            Err(())
        } else {
            Ok(JsonValue::Other)
        }
    }

    fn parse_string(&mut self) -> Result<String, ()> {
        self.expect('"')?;
        let mut out = String::new();
        loop {
            let c = *self.chars.get(self.pos).ok_or(())?;
            self.pos += 1;
            match c {
                '"' => return Ok(out),
                '\\' => {
                    let escape = *self.chars.get(self.pos).ok_or(())?;
                    self.pos += 1;
                    match escape {
                        '"' => out.push('"'),
                        '\\' => out.push('\\'),
                        '/' => out.push('/'),
                        'b' => out.push('\u{0008}'),
                        'f' => out.push('\u{000C}'),
                        'n' => out.push('\n'),
                        'r' => out.push('\r'),
                        't' => out.push('\t'),
                        'u' => {
                            let mut code = 0u32;
                            for _ in 0..4 {
                                let digit = *self.chars.get(self.pos).ok_or(())?;
                                self.pos += 1;
                                code = code * 16 + digit.to_digit(16).ok_or(())?;
                            }
                            out.push(char::from_u32(code).unwrap_or('\u{FFFD}'));
                        }
                        // هروب غير صالح في JSON (مثل \d في اختبار
                        // الأصل) يفشل القراءة كلها.
                        _ => return Err(()),
                    }
                }
                c if (c as u32) < 0x20 => return Err(()),
                c => out.push(c),
            }
        }
    }
}

// --- محرك regex مصغر لبديل الاختبار فقط ---
// يغطي ما في أنماط اختبار الأصل: تثبيت ^ و$، نقطة، أصناف
// حروف بمديات ونفي، مجموعات التقاط، ومكمّمات * و+ و? و{n,m}،
// وبدائل |. ليس RE2 ولا يُقدَّم كذلك.

#[derive(Clone, Debug)]
enum ClassItem {
    Char(char),
    Range(char, char),
    Digit,
    Word,
    Space,
    NotDigit,
    NotWord,
    NotSpace,
}

impl ClassItem {
    fn matches(&self, c: char) -> bool {
        match self {
            ClassItem::Char(expected) => c == *expected,
            ClassItem::Range(low, high) => *low <= c && c <= *high,
            ClassItem::Digit => c.is_ascii_digit(),
            ClassItem::Word => c.is_ascii_alphanumeric() || c == '_',
            ClassItem::Space => matches!(c, ' ' | '\t' | '\n' | '\r' | '\u{000B}' | '\u{000C}'),
            ClassItem::NotDigit => !c.is_ascii_digit(),
            ClassItem::NotWord => !(c.is_ascii_alphanumeric() || c == '_'),
            ClassItem::NotSpace => !matches!(c, ' ' | '\t' | '\n' | '\r' | '\u{000B}' | '\u{000C}'),
        }
    }
}

#[derive(Clone, Debug)]
enum Atom {
    Char(char),
    AnyChar,
    Class {
        negated: bool,
        items: Vec<ClassItem>,
    },
    Group {
        index: Option<usize>,
        branches: Vec<Vec<Node>>,
    },
    AnchorStart,
    AnchorEnd,
}

#[derive(Clone, Debug)]
struct Node {
    atom: Atom,
    min: usize,
    max: Option<usize>,
}

struct RegexParser {
    chars: Vec<char>,
    pos: usize,
    groups: usize,
}

impl RegexParser {
    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }

    fn parse_branches(&mut self) -> Result<Vec<Vec<Node>>, ()> {
        let mut branches = vec![self.parse_sequence()?];
        while self.peek() == Some('|') {
            self.pos += 1;
            branches.push(self.parse_sequence()?);
        }
        Ok(branches)
    }

    fn parse_sequence(&mut self) -> Result<Vec<Node>, ()> {
        let mut nodes = Vec::new();
        while let Some(c) = self.peek() {
            if c == '|' || c == ')' {
                break;
            }
            let atom = self.parse_atom()?;
            let (min, max) = self.parse_quantifier()?;
            nodes.push(Node { atom, min, max });
        }
        Ok(nodes)
    }

    fn parse_quantifier(&mut self) -> Result<(usize, Option<usize>), ()> {
        let result = match self.peek() {
            Some('*') => {
                self.pos += 1;
                (0, None)
            }
            Some('+') => {
                self.pos += 1;
                (1, None)
            }
            Some('?') => {
                self.pos += 1;
                (0, Some(1))
            }
            Some('{') => {
                let saved = self.pos;
                self.pos += 1;
                let min = self.parse_count()?;
                let max = match self.peek() {
                    Some('}') => {
                        self.pos += 1;
                        Some(min)
                    }
                    Some(',') => {
                        self.pos += 1;
                        if self.peek() == Some('}') {
                            self.pos += 1;
                            None
                        } else {
                            let max = self.parse_count()?;
                            if self.peek() != Some('}') {
                                return Err(());
                            }
                            self.pos += 1;
                            Some(max)
                        }
                    }
                    _ => {
                        self.pos = saved;
                        return Ok((1, Some(1)));
                    }
                };
                if max.is_some_and(|max| max < min) {
                    return Err(());
                }
                (min, max)
            }
            _ => (1, Some(1)),
        };
        // علامة الكسل في RE2؛ النموذج جشع دائمًا (حالات
        // الاختبار لا تستعملها).
        if self.peek() == Some('?') && result != (1, Some(1)) {
            self.pos += 1;
        }
        Ok(result)
    }

    fn parse_count(&mut self) -> Result<usize, ()> {
        let start = self.pos;
        let mut value = 0usize;
        while let Some(c) = self.peek() {
            let Some(digit) = c.to_digit(10) else {
                break;
            };
            value = value * 10 + digit as usize;
            self.pos += 1;
        }
        if self.pos == start {
            Err(())
        } else {
            Ok(value)
        }
    }

    fn parse_atom(&mut self) -> Result<Atom, ()> {
        let c = self.peek().ok_or(())?;
        self.pos += 1;
        match c {
            '.' => Ok(Atom::AnyChar),
            '^' => Ok(Atom::AnchorStart),
            '$' => Ok(Atom::AnchorEnd),
            '*' | '+' | '?' => Err(()),
            '(' => {
                let index = if self.peek() == Some('?') {
                    self.pos += 1;
                    if self.peek() != Some(':') {
                        return Err(());
                    }
                    self.pos += 1;
                    None
                } else {
                    self.groups += 1;
                    Some(self.groups)
                };
                let branches = self.parse_branches()?;
                if self.peek() != Some(')') {
                    return Err(());
                }
                self.pos += 1;
                Ok(Atom::Group { index, branches })
            }
            '[' => self.parse_class(),
            '\\' => {
                let escape = self.peek().ok_or(())?;
                self.pos += 1;
                match escape {
                    'd' => Ok(Atom::Class {
                        negated: false,
                        items: vec![ClassItem::Digit],
                    }),
                    'w' => Ok(Atom::Class {
                        negated: false,
                        items: vec![ClassItem::Word],
                    }),
                    's' => Ok(Atom::Class {
                        negated: false,
                        items: vec![ClassItem::Space],
                    }),
                    'D' => Ok(Atom::Class {
                        negated: false,
                        items: vec![ClassItem::NotDigit],
                    }),
                    'W' => Ok(Atom::Class {
                        negated: false,
                        items: vec![ClassItem::NotWord],
                    }),
                    'S' => Ok(Atom::Class {
                        negated: false,
                        items: vec![ClassItem::NotSpace],
                    }),
                    'n' => Ok(Atom::Char('\n')),
                    'r' => Ok(Atom::Char('\r')),
                    't' => Ok(Atom::Char('\t')),
                    c if !c.is_ascii_alphanumeric() => Ok(Atom::Char(c)),
                    _ => Err(()),
                }
            }
            c => Ok(Atom::Char(c)),
        }
    }

    fn parse_class(&mut self) -> Result<Atom, ()> {
        let negated = if self.peek() == Some('^') {
            self.pos += 1;
            true
        } else {
            false
        };
        let mut items = Vec::new();
        let mut first = true;
        loop {
            let c = self.peek().ok_or(())?;
            if c == ']' && !first {
                self.pos += 1;
                break;
            }
            first = false;
            self.pos += 1;
            let low = match c {
                '\\' => {
                    let escape = self.peek().ok_or(())?;
                    self.pos += 1;
                    match escape {
                        'd' => {
                            items.push(ClassItem::Digit);
                            continue;
                        }
                        'w' => {
                            items.push(ClassItem::Word);
                            continue;
                        }
                        's' => {
                            items.push(ClassItem::Space);
                            continue;
                        }
                        'D' => {
                            items.push(ClassItem::NotDigit);
                            continue;
                        }
                        'W' => {
                            items.push(ClassItem::NotWord);
                            continue;
                        }
                        'S' => {
                            items.push(ClassItem::NotSpace);
                            continue;
                        }
                        'n' => '\n',
                        'r' => '\r',
                        't' => '\t',
                        c if !c.is_ascii_alphanumeric() => c,
                        _ => return Err(()),
                    }
                }
                c => c,
            };
            if self.peek() == Some('-')
                && self
                    .chars
                    .get(self.pos + 1)
                    .is_some_and(|next| *next != ']')
            {
                self.pos += 1;
                let high = self.peek().ok_or(())?;
                self.pos += 1;
                if high < low {
                    return Err(());
                }
                items.push(ClassItem::Range(low, high));
            } else {
                items.push(ClassItem::Char(low));
            }
        }
        if items.is_empty() {
            return Err(());
        }
        Ok(Atom::Class { negated, items })
    }
}

#[derive(Clone)]
enum Cont<'a> {
    Seq(&'a [Node], usize),
    EndGroup(usize, usize),
    Repeat {
        node: &'a Node,
        count: usize,
        last_pos: Option<usize>,
    },
}

fn run(
    text: &[char],
    mut stack: Vec<Cont<'_>>,
    pos: usize,
    mut caps: Vec<Option<String>>,
) -> Option<(usize, Vec<Option<String>>)> {
    let Some(frame) = stack.pop() else {
        return Some((pos, caps));
    };
    match frame {
        Cont::EndGroup(index, start) => {
            caps[index] = Some(text[start..pos].iter().collect());
            run(text, stack, pos, caps)
        }
        Cont::Seq(nodes, index) => {
            if index >= nodes.len() {
                run(text, stack, pos, caps)
            } else {
                stack.push(Cont::Seq(nodes, index + 1));
                stack.push(Cont::Repeat {
                    node: &nodes[index],
                    count: 0,
                    last_pos: None,
                });
                run(text, stack, pos, caps)
            }
        }
        Cont::Repeat {
            node,
            count,
            last_pos,
        } => {
            let below_max = node.max.is_none_or(|max| count < max);
            let empty_loop = count >= node.min && last_pos == Some(pos);
            if below_max && !empty_loop {
                let mut stack_more = stack.clone();
                stack_more.push(Cont::Repeat {
                    node,
                    count: count + 1,
                    last_pos: Some(pos),
                });
                if let Some(result) =
                    match_atom_once(&node.atom, text, pos, caps.clone(), stack_more)
                {
                    return Some(result);
                }
            }
            if count >= node.min {
                run(text, stack, pos, caps)
            } else {
                None
            }
        }
    }
}

fn match_atom_once(
    atom: &Atom,
    text: &[char],
    pos: usize,
    caps: Vec<Option<String>>,
    stack: Vec<Cont<'_>>,
) -> Option<(usize, Vec<Option<String>>)> {
    match atom {
        Atom::Char(expected) => {
            if text.get(pos) == Some(expected) {
                run(text, stack, pos + 1, caps)
            } else {
                None
            }
        }
        Atom::AnyChar => {
            if text.get(pos).is_some_and(|c| *c != '\n') {
                run(text, stack, pos + 1, caps)
            } else {
                None
            }
        }
        Atom::Class { negated, items } => {
            let c = text.get(pos)?;
            if items.iter().any(|item| item.matches(*c)) != *negated {
                run(text, stack, pos + 1, caps)
            } else {
                None
            }
        }
        Atom::AnchorStart => {
            if pos == 0 {
                run(text, stack, pos, caps)
            } else {
                None
            }
        }
        Atom::AnchorEnd => {
            if pos == text.len() {
                run(text, stack, pos, caps)
            } else {
                None
            }
        }
        Atom::Group { index, branches } => {
            for branch in branches {
                let mut stack_branch = stack.clone();
                if let Some(index) = index {
                    stack_branch.push(Cont::EndGroup(*index, pos));
                }
                stack_branch.push(Cont::Seq(branch, 0));
                if let Some(result) = run(text, stack_branch, pos, caps.clone()) {
                    return Some(result);
                }
            }
            None
        }
    }
}

struct TestRegex {
    ok: bool,
    groups: i32,
    branches: Vec<Vec<Node>>,
}

impl TestRegex {
    fn compile(pattern: &str) -> Self {
        let mut parser = RegexParser {
            chars: pattern.chars().collect(),
            pos: 0,
            groups: 0,
        };
        match parser.parse_branches() {
            Ok(branches) if parser.pos == parser.chars.len() => Self {
                ok: true,
                groups: parser.groups as i32,
                branches,
            },
            _ => Self {
                ok: false,
                groups: 0,
                branches: Vec::new(),
            },
        }
    }
}

impl CompiledRegex for TestRegex {
    fn ok(&self) -> bool {
        self.ok
    }

    fn number_of_capturing_groups(&self) -> i32 {
        self.groups
    }

    fn match_unanchored(&self, path: &str, match_results: &mut [String]) -> bool {
        if !self.ok {
            return false;
        }
        let text: Vec<char> = path.chars().collect();
        for start in 0..=text.len() {
            for branch in &self.branches {
                let caps = vec![None; self.groups as usize + 1];
                if let Some((end, caps)) = run(&text, vec![Cont::Seq(branch, 0)], start, caps) {
                    if match_results.is_empty() {
                        return true;
                    }
                    match_results[0] = text[start..end].iter().collect();
                    for (index, result) in match_results.iter_mut().enumerate().skip(1) {
                        *result = caps.get(index).cloned().flatten().unwrap_or_default();
                    }
                    return true;
                }
            }
        }
        false
    }
}
