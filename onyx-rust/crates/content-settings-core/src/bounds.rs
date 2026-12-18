// Copyright (c) 2026 The ONYX RUST Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at http://mozilla.org/MPL/2.0/.

//! حدود Chromium التي يستعملها مكوّن `content_settings` في brave-core
//! (commit `94b90e57081f23ad4fed2e803cd5f06a5708a85b`)، بأنواع بأسماء
//! الأصل وبدائل صريحة لا تنفيذ مخترع: `base::Value`/`DictValue`/`Time`،
//! `GURL`، `ContentSettingsPattern`، `ContentSettingsType`،
//! `ContentSetting`، `Rule`/`RuleMetaData`، `ContentSettingConstraints`،
//! `SessionModel`، و`OriginValueMap`/`GlobalValueMap` المبسّطة.
//!
//! هذه ليست ترجمة لـChromium نفسه (بند 14: المحرك يبقى كما هو)؛ كل
//! تبسيط هنا عيب مطابقة موثّق CSET في `docs/WAVE13-CONTENT-SETTINGS-AR.md`:
//! تحليل GURL/الأنماط جزئي، قائمة مخططات
//! `IsNonWildcardDomainNonPortScheme` من الذاكرة الحدّية بلا مصدر في
//! اللقطة، ترتيب `OriginValueMap` تقريب بالأخصّية، ولا قائمة نطاقات
//! عامة (PSL) حقيقية.

use std::cmp::Ordering;
use std::collections::BTreeMap;

// ---------------------------------------------------------------------------
// base::Value / DictValue / ListValue
// ---------------------------------------------------------------------------

/// يقابل `base::Value`. الأنواع المستعملة في المكوّن فقط.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    None,
    Bool(bool),
    Int(i32),
    String(String),
    List(ListValue),
    Dict(DictValue),
}

impl Value {
    pub fn is_none(&self) -> bool {
        matches!(self, Value::None)
    }
    pub fn is_int(&self) -> bool {
        matches!(self, Value::Int(_))
    }
    pub fn is_dict(&self) -> bool {
        matches!(self, Value::Dict(_))
    }
    pub fn is_list(&self) -> bool {
        matches!(self, Value::List(_))
    }
    /// يقابل `base::Value::GetInt`: في الأصل `DCHECK(is_int())` ثم قراءة
    /// الحقل؛ هنا `debug_assert!` ونفس الرجوع الصفري عند المخالفة.
    pub fn get_int(&self) -> i32 {
        debug_assert!(self.is_int());
        match self {
            Value::Int(v) => *v,
            _ => 0,
        }
    }
    pub fn get_if_dict(&self) -> Option<&DictValue> {
        match self {
            Value::Dict(d) => Some(d),
            _ => None,
        }
    }
    pub fn get_if_list(&self) -> Option<&ListValue> {
        match self {
            Value::List(l) => Some(l),
            _ => None,
        }
    }
    /// يقابل `base::Value::GetDict`: `DCHECK` في الأصل؛ هنا
    /// `debug_assert!` وقاموس فارغ عند المخالفة بدل سلوك غير معرّف.
    pub fn get_dict(&self) -> DictValue {
        debug_assert!(self.is_dict());
        match self {
            Value::Dict(d) => d.clone(),
            _ => DictValue::default(),
        }
    }
}

impl From<i32> for Value {
    fn from(v: i32) -> Self {
        Value::Int(v)
    }
}
impl From<bool> for Value {
    fn from(v: bool) -> Self {
        Value::Bool(v)
    }
}
impl From<&str> for Value {
    fn from(v: &str) -> Self {
        Value::String(v.to_string())
    }
}
impl From<String> for Value {
    fn from(v: String) -> Self {
        Value::String(v)
    }
}
impl From<DictValue> for Value {
    fn from(v: DictValue) -> Self {
        Value::Dict(v)
    }
}

/// يقابل `base::DictValue`: مفاتيح مرتبة كما في حاوية الأصل المسطّحة.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DictValue {
    entries: BTreeMap<String, Value>,
}

impl DictValue {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
    pub fn size(&self) -> usize {
        self.entries.len()
    }
    pub fn find(&self, key: &str) -> Option<&Value> {
        self.entries.get(key)
    }
    pub fn find_int(&self, key: &str) -> Option<i32> {
        match self.entries.get(key) {
            Some(Value::Int(v)) => Some(*v),
            _ => None,
        }
    }
    pub fn find_dict(&self, key: &str) -> Option<&DictValue> {
        self.entries.get(key).and_then(Value::get_if_dict)
    }
    pub fn find_list(&self, key: &str) -> Option<&ListValue> {
        self.entries.get(key).and_then(Value::get_if_list)
    }
    /// يقابل `FindDictByDottedPath` لمسار من مقطع واحد أو أكثر.
    pub fn find_dict_by_dotted_path(&self, path: &str) -> Option<&DictValue> {
        let mut current = self;
        for part in path.split('.') {
            current = current.find_dict(part)?;
        }
        Some(current)
    }
    pub fn set(&mut self, key: &str, value: Value) -> &mut Self {
        self.entries.insert(key.to_string(), value);
        self
    }
    /// يقابل `SetByDottedPath` (مقاطع مفصولة بنقطة).
    pub fn set_by_dotted_path(&mut self, path: &str, value: Value) {
        let parts: Vec<&str> = path.split('.').collect();
        let Some((last, parents)) = parts.split_last() else {
            return;
        };
        let mut current = self;
        for part in parents {
            let entry = current
                .entries
                .entry((*part).to_string())
                .or_insert_with(|| Value::Dict(DictValue::new()));
            if !matches!(entry, Value::Dict(_)) {
                *entry = Value::Dict(DictValue::new());
            }
            match entry {
                Value::Dict(d) => current = d,
                // أُعيد تعيينه قاموسًا أعلاه؛ لا موضع إنهاء Rust صرف.
                _ => return,
            }
        }
        current.set(last, value);
    }
    /// يقابل `EnsureDict`: يرجع القاموس الفرعي منشأً عند الحاجة.
    /// في الأصل قد يرجع `nullptr` إذا كان الموجود ليس قاموسًا؛ هنا
    /// `None` بنفس المعنى (موضع `DCHECK(shield_settings)` في الأصل).
    pub fn ensure_dict(&mut self, key: &str) -> Option<&mut DictValue> {
        let entry = self
            .entries
            .entry(key.to_string())
            .or_insert_with(|| Value::Dict(DictValue::new()));
        match entry {
            Value::Dict(d) => Some(d),
            _ => None,
        }
    }
    pub fn remove(&mut self, key: &str) -> Option<Value> {
        self.entries.remove(key)
    }
    pub fn iter(&self) -> impl Iterator<Item = (&String, &Value)> {
        self.entries.iter()
    }
    pub fn keys(&self) -> impl Iterator<Item = &String> {
        self.entries.keys()
    }
}

/// يقابل `base::ListValue`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ListValue {
    items: Vec<Value>,
}

impl ListValue {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn append(&mut self, value: Value) -> &mut Self {
        self.items.push(value);
        self
    }
    pub fn items(&self) -> &[Value] {
        &self.items
    }
    pub fn size(&self) -> usize {
        self.items.len()
    }
    /// يقابل `ListValue::EraseValue`: يحذف كل المطابقات ويرجع عددها.
    pub fn erase_value(&mut self, value: &Value) -> usize {
        let before = self.items.len();
        self.items.retain(|item| item != value);
        before - self.items.len()
    }
}

impl From<Vec<Value>> for ListValue {
    fn from(items: Vec<Value>) -> Self {
        ListValue { items }
    }
}

// ---------------------------------------------------------------------------
// base::Time
// ---------------------------------------------------------------------------

/// يقابل `base::Time`: ميكروثانية منذ حقبة ويندوز؛ الصفر هو الوقت الفارغ.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Time(pub i64);

impl Time {
    pub fn null() -> Self {
        Time(0)
    }
    pub fn is_null(&self) -> bool {
        self.0 == 0
    }
    pub fn to_delta_since_windows_epoch_in_microseconds(&self) -> i64 {
        self.0
    }
}

/// يقابل `base::ValueToTime`: نصّ رقمي بالميكروثانية؛ غيره `None`.
pub fn value_to_time(value: Option<&Value>) -> Option<Time> {
    match value {
        Some(Value::String(s)) => s.parse::<i64>().ok().map(Time),
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// GURL
// ---------------------------------------------------------------------------

/// يقابل `GURL` بتحليل جزئي صريح: مخطط ومضيف ومنفذ صريح ومسار واستعلام.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Gurl {
    spec: String,
    scheme: String,
    host: String,
    port: Option<u16>,
    path: String,
    query: String,
    valid: bool,
    empty: bool,
}

fn default_port(scheme: &str) -> Option<u16> {
    match scheme {
        "http" | "ws" => Some(80),
        "https" | "wss" => Some(443),
        "ftp" => Some(21),
        _ => None,
    }
}

impl Gurl {
    pub fn empty_gurl() -> Self {
        Gurl {
            empty: true,
            ..Default::default()
        }
    }
    pub fn new(spec: &str) -> Self {
        if spec.is_empty() {
            return Gurl::empty_gurl();
        }
        let mut url = Gurl {
            spec: spec.to_string(),
            valid: true,
            empty: false,
            ..Default::default()
        };
        let (scheme, rest) = match spec.split_once(':') {
            Some((s, r))
                if !s.is_empty()
                    && s.chars()
                        .all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c)) =>
            {
                (s.to_ascii_lowercase(), r)
            }
            _ => {
                url.valid = false;
                return url;
            }
        };
        url.scheme = scheme;
        let rest_no_fragment = rest.split('#').next().unwrap_or("");
        let (authority_and_path, query) = match rest_no_fragment.split_once('?') {
            Some((a, q)) => (a, q),
            None => (rest_no_fragment, ""),
        };
        url.query = query.to_string();
        if let Some(after_slashes) = authority_and_path.strip_prefix("//") {
            let (authority, path) = match after_slashes.find('/') {
                Some(i) => after_slashes
                    .split_at_checked(i)
                    .unwrap_or((after_slashes, "/")),
                // تطبيع GURL: رابط بسلطة وبلا مسار مساره "/" لا فارغ
                // (يؤثر في ShouldSkipResource في agent_impl).
                None => (after_slashes, "/"),
            };
            url.path = path.to_string();
            let host_port = match authority.rfind('@') {
                Some(i) => authority
                    .split_at_checked(i + 1)
                    .map(|(_, rest)| rest)
                    .unwrap_or(authority),
                None => authority,
            };
            if let Some(stripped) = host_port.strip_prefix('[') {
                // IPv6 literal: [::1] أو [::1]:8080
                if let Some(end) = stripped.find(']') {
                    let (inside, tail_with_bracket) =
                        stripped.split_at_checked(end).unwrap_or((stripped, ""));
                    url.host = format!("[{inside}]");
                    let tail = tail_with_bracket.strip_prefix(']').unwrap_or("");
                    if let Some(p) = tail.strip_prefix(':') {
                        url.port = p.parse().ok();
                    }
                } else {
                    url.valid = false;
                }
            } else if let Some((host, port)) = host_port.rsplit_once(':') {
                if !port.is_empty() && port.chars().all(|c| c.is_ascii_digit()) {
                    url.host = host.to_ascii_lowercase();
                    url.port = port.parse().ok();
                    if url.port.is_none() {
                        url.valid = false;
                    }
                } else if port.is_empty() {
                    url.host = host.to_ascii_lowercase();
                } else {
                    url.host = host_port.to_ascii_lowercase();
                }
            } else {
                url.host = host_port.to_ascii_lowercase();
            }
            if url.scheme != "file" && url.host.is_empty() {
                url.valid = false;
            }
        } else {
            // مخطط معتم مثل data: أو about:blank
            url.path = authority_and_path.to_string();
        }
        url
    }
    pub fn spec(&self) -> &str {
        &self.spec
    }
    pub fn possibly_invalid_spec(&self) -> &str {
        &self.spec
    }
    pub fn scheme(&self) -> &str {
        &self.scheme
    }
    pub fn host(&self) -> &str {
        &self.host
    }
    pub fn path(&self) -> &str {
        &self.path
    }
    pub fn query(&self) -> &str {
        &self.query
    }
    pub fn is_valid(&self) -> bool {
        self.valid
    }
    pub fn is_empty(&self) -> bool {
        self.empty
    }
    pub fn has_scheme(&self) -> bool {
        !self.scheme.is_empty()
    }
    pub fn has_host(&self) -> bool {
        !self.host.is_empty()
    }
    /// `GURL::has_port`: منفذ صريح غير الافتراضي للمخطط.
    pub fn has_port(&self) -> bool {
        match self.port {
            Some(p) => Some(p) != default_port(&self.scheme),
            None => false,
        }
    }
    pub fn explicit_port(&self) -> Option<u16> {
        self.port
    }
    pub fn effective_port(&self) -> Option<u16> {
        self.port.or_else(|| default_port(&self.scheme))
    }
    pub fn scheme_is(&self, scheme: &str) -> bool {
        self.scheme == scheme
    }
    pub fn scheme_is_http_or_https(&self) -> bool {
        self.scheme == "http" || self.scheme == "https"
    }
    /// يقابل `SchemeIsLocal` تقريبًا: file/filesystem/blob/data/about.
    pub fn scheme_is_local(&self) -> bool {
        matches!(
            self.scheme.as_str(),
            "file" | "filesystem" | "blob" | "data" | "about"
        )
    }
    pub fn has_query(&self) -> bool {
        !self.query.is_empty()
    }
}

// ---------------------------------------------------------------------------
// ContentSettingsType / ContentSetting / SessionModel
// ---------------------------------------------------------------------------

/// يقابل `ContentSettingsType` (Chromium + امتداد Brave في
/// `chromium_src/.../content_settings_types.mojom`). القيم الرقمية
/// المطلقة تعتمد إزاحة Chromium غير الموجودة في اللقطة، فلا تُدّعى؛
/// الترتيب هنا ترتيب الإعلان المستعمل للمقارنة فقط.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ContentSettingsType {
    Default,
    Cookies,
    Javascript,
    Autoplay,
    RevokedUnusedSitePermissions,
    BraveAds,
    BraveCosmeticFiltering,
    BraveTrackers,
    BraveHttpUpgradableResources,
    BraveFingerprintingV2,
    BraveShields,
    BraveReferrers,
    BraveCookies,
    BraveSpeedreader,
    BraveEthereum,
    BraveSolana,
    BraveGoogleSignIn,
    BraveHttpsUpgrade,
    BraveRemember1pStorage,
    BraveOpenAiChat,
    BraveAutoShred,
    BraveWebcompatNone,
    BraveWebcompatAudio,
    BraveWebcompatCanvas,
    BraveWebcompatDeviceMemory,
    BraveWebcompatEventSourcePool,
    BraveWebcompatFont,
    BraveWebcompatHardwareConcurrency,
    BraveWebcompatKeyboard,
    BraveWebcompatLanguage,
    BraveWebcompatMediaDevices,
    BraveWebcompatPlugins,
    BraveWebcompatScreen,
    BraveWebcompatSpeechSynthesis,
    BraveWebcompatUsbDeviceSerialNumber,
    BraveWebcompatUserAgent,
    BraveWebcompatWebgl,
    BraveWebcompatWebgl2,
    BraveWebcompatWebgpu,
    BraveWebcompatWebSocketsPool,
    BraveWebcompatAll,
    BraveShieldsMetadata,
    BraveCardano,
    BravePsst,
    BravePolkadot,
    BraveWalletAccounts,
}

/// يقابل `ContentSetting` بقيمه في Chromium.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ContentSetting {
    Default = 0,
    Allow = 1,
    Block = 2,
    Ask = 3,
}

impl ContentSetting {
    pub fn from_int(v: i32) -> Option<Self> {
        match v {
            0 => Some(ContentSetting::Default),
            1 => Some(ContentSetting::Allow),
            2 => Some(ContentSetting::Block),
            3 => Some(ContentSetting::Ask),
            _ => None,
        }
    }
}

/// يقابل `content_settings::mojom::SessionModel`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SessionModel {
    Durable = 0,
    SessionOnly = 1,
    OneTime = 2,
}

impl SessionModel {
    pub const MAX_VALUE: i32 = 2;
    pub fn from_int(v: i32) -> Self {
        match v {
            1 => SessionModel::SessionOnly,
            2 => SessionModel::OneTime,
            _ => SessionModel::Durable,
        }
    }
}

/// يقابل `content_settings::ValueToContentSetting`.
pub fn value_to_content_setting(value: &Value) -> ContentSetting {
    match value {
        Value::Int(v) => ContentSetting::from_int(*v).unwrap_or(ContentSetting::Default),
        _ => ContentSetting::Default,
    }
}

/// يقابل `content_settings::ContentSettingToValue`.
pub fn content_setting_to_value(setting: ContentSetting) -> Value {
    Value::Int(setting as i32)
}

// ---------------------------------------------------------------------------
// ContentSettingsPattern
// ---------------------------------------------------------------------------

/// يقابل `ContentSettingsPattern::SchemeType`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SchemeType {
    Wildcard,
    File,
    Specific(String),
}

/// يقابل `ContentSettingsPattern::CompareResult`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CompareResult {
    Identity,
    Successor,
    Predecessor,
    Unrelated,
}

/// يقابل `ContentSettingsPattern` بتحليل جزئي صريح لصيغة Chromium:
/// `[scheme://][[*.]]host[:port][/path]` أو `*`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContentSettingsPattern {
    valid: bool,
    scheme: SchemeType,
    /// المضيف كما خزّنه الأصل: `*` أو `[*.]domain` أو مضيف محدد أو فارغ.
    host: String,
    /// `None` = منفذ شامل؛ `Some(None)` = `:*`؛ `Some(Some(p))` محدد.
    port: Option<Option<u16>>,
    path: String,
}

impl Default for ContentSettingsPattern {
    fn default() -> Self {
        ContentSettingsPattern {
            valid: false,
            scheme: SchemeType::Wildcard,
            host: String::new(),
            port: None,
            path: String::new(),
        }
    }
}

impl ContentSettingsPattern {
    pub fn wildcard() -> Self {
        ContentSettingsPattern {
            valid: true,
            scheme: SchemeType::Wildcard,
            host: "*".to_string(),
            port: None,
            path: "/*".to_string(),
        }
    }
    pub fn is_valid(&self) -> bool {
        self.valid
    }
    pub fn get_scheme_type(&self) -> &SchemeType {
        &self.scheme
    }
    pub fn get_host(&self) -> &str {
        &self.host
    }
    pub fn matches_all_hosts(&self) -> bool {
        self.host == "*"
    }
    pub fn has_domain_wildcard(&self) -> bool {
        self.host.starts_with("[*.]")
    }
    /// يقابل `IsNonWildcardDomainNonPortScheme`. القائمة حدّية من
    /// Chromium غير الموجود في اللقطة — عيب CSET موثّق.
    pub fn is_non_wildcard_domain_non_port_scheme(scheme: &str) -> bool {
        matches!(
            scheme,
            "about"
                | "blob"
                | "chrome"
                | "chrome-extension"
                | "chrome-untrusted"
                | "data"
                | "devtools"
                | "file"
                | "filesystem"
                | "isolated-app"
                | "view-source"
        )
    }
    pub fn from_string(pattern: &str) -> Self {
        if pattern == "*" {
            return Self::wildcard();
        }
        if pattern.is_empty() {
            return ContentSettingsPattern::default();
        }
        let mut result = ContentSettingsPattern {
            valid: true,
            scheme: SchemeType::Wildcard,
            host: String::new(),
            port: None,
            path: "/*".to_string(),
        };
        let mut rest = pattern;
        if let Some((scheme, after)) = pattern.split_once("://") {
            result.scheme = if scheme == "*" {
                SchemeType::Wildcard
            } else if scheme == "file" {
                SchemeType::File
            } else {
                SchemeType::Specific(scheme.to_ascii_lowercase())
            };
            rest = after;
        }
        let (host_port, path) = match rest.find('/') {
            Some(i) => rest.split_at_checked(i).unwrap_or((rest, "/*")),
            None => (rest, "/*"),
        };
        result.path = path.to_string();
        if result.scheme == SchemeType::File {
            // file:///a/b/c.zip: مضيف فارغ ومسار كامل.
            result.host = host_port.to_ascii_lowercase();
            return result;
        }
        let (host, port) = if let Some(stripped) = host_port.strip_prefix('[') {
            if let Some(end) = stripped.find(']') {
                // [*.]domain أو IPv6
                let (inside, tail_with_bracket) =
                    stripped.split_at_checked(end).unwrap_or((stripped, ""));
                let after = tail_with_bracket.strip_prefix(']').unwrap_or("");
                if stripped.starts_with("*.") {
                    // الصيغة [*.]domain: النقطة داخل القوسين في الأصل
                    // تُكتب [*.] ثم النطاق بعد القوس؛ نعالج الصيغتين.
                    (format!("[*.]{}", after), None)
                } else {
                    let host = format!("[{inside}]");
                    let port = after.strip_prefix(':').map(|p| {
                        if p == "*" {
                            None
                        } else {
                            p.parse::<u16>().ok()
                        }
                    });
                    (host, port)
                }
            } else {
                result.valid = false;
                (host_port.to_string(), None)
            }
        } else if let Some((host, port)) = host_port.rsplit_once(':') {
            if port == "*" {
                (host.to_string(), Some(None))
            } else if !port.is_empty() && port.chars().all(|c| c.is_ascii_digit()) {
                (host.to_string(), Some(port.parse::<u16>().ok()))
            } else {
                (host_port.to_string(), None)
            }
        } else {
            (host_port.to_string(), None)
        };
        // منفذ بعد [*.]domain:port
        let (host, port) = if host.starts_with("[*.]") && port.is_none() {
            match host.rsplit_once(':') {
                Some((h, "*")) => (h.to_string(), Some(None)),
                Some((h, p)) if !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()) => {
                    (h.to_string(), Some(p.parse::<u16>().ok()))
                }
                _ => (host, port),
            }
        } else {
            (host, port)
        };
        result.host = host.to_ascii_lowercase();
        result.port = port;
        if result.host.is_empty() && result.scheme != SchemeType::File {
            result.valid = false;
        }
        result
    }
    /// يقابل `ContentSettingsPattern::FromURL`.
    pub fn from_url(url: &Gurl) -> Self {
        if !url.is_valid() || url.host().is_empty() {
            return ContentSettingsPattern::default();
        }
        let mut pattern = ContentSettingsPattern {
            valid: true,
            scheme: if url.scheme() == "file" {
                SchemeType::File
            } else {
                SchemeType::Specific(url.scheme().to_string())
            },
            host: url.host().to_string(),
            port: url.explicit_port().map(Some),
            path: "/*".to_string(),
        };
        if pattern.port == Some(default_port(url.scheme())) {
            pattern.port = None;
        }
        pattern
    }
    /// يقابل `ToString`: الشامل مخططًا ومنفذًا يُختصر إلى المضيف وحده،
    /// والمسار `/*` يُحذف.
    pub fn to_string(&self) -> String {
        if !self.valid {
            return String::new();
        }
        if self.host == "*" && self.scheme == SchemeType::Wildcard && self.port.is_none() {
            return "*".to_string();
        }
        let path_suffix = if self.path == "/*" || self.path.is_empty() {
            String::new()
        } else {
            self.path.clone()
        };
        match &self.scheme {
            SchemeType::Wildcard if self.port.is_none() => {
                format!("{}{}", self.host, path_suffix)
            }
            SchemeType::Wildcard => {
                // المخطط الشامل يُحذف من ToString حتى مع منفذ محدد:
                // "brave.com:8080" — عليه يعتمد فحص المنفذ في الأصل.
                let port = match self.port {
                    Some(Some(p)) => format!(":{p}"),
                    Some(None) => ":*".to_string(),
                    None => String::new(),
                };
                format!("{}{}{}", self.host, port, path_suffix)
            }
            SchemeType::File => format!("file://{}{}", self.host, self.path),
            SchemeType::Specific(scheme) => {
                let port = match self.port {
                    Some(Some(p)) => format!(":{p}"),
                    Some(None) => ":*".to_string(),
                    None => String::new(),
                };
                format!("{}://{}{}{}", scheme, self.host, port, path_suffix)
            }
        }
    }
    fn scheme_matches(&self, url: &Gurl) -> bool {
        match &self.scheme {
            SchemeType::Wildcard => {
                matches!(url.scheme(), "http" | "https" | "ws" | "wss" | "ftp")
            }
            SchemeType::File => url.scheme() == "file",
            SchemeType::Specific(s) => url.scheme() == s,
        }
    }
    fn host_matches(&self, url: &Gurl) -> bool {
        if self.host == "*" {
            return true;
        }
        if let Some(domain) = self.host.strip_prefix("[*.]") {
            return url.host() == domain
                || url
                    .host()
                    .strip_suffix(domain)
                    .map(|prefix| prefix.ends_with('.'))
                    .unwrap_or(false);
        }
        self.host == url.host()
    }
    fn port_matches(&self, url: &Gurl) -> bool {
        match self.port {
            None | Some(None) => true,
            Some(Some(p)) => url.effective_port() == Some(p),
        }
    }
    fn path_matches(&self, url: &Gurl) -> bool {
        if self.path.is_empty() || self.path == "/*" {
            return true;
        }
        if let Some(prefix) = self.path.strip_suffix('*') {
            let url_path = if url.path().is_empty() {
                "/"
            } else {
                url.path()
            };
            return url_path.starts_with(prefix);
        }
        url.path() == self.path
    }
    /// يقابل `Matches`.
    pub fn matches(&self, url: &Gurl) -> bool {
        if !self.valid {
            return false;
        }
        if url.is_empty() {
            // النمط الشامل وحده يطابق الرابط الفارغ (يفرضه اختبار
            // balanced في الأصل: ثانوي فارغ لا يطابق نمطًا محددًا).
            return self.host == "*" && self.scheme == SchemeType::Wildcard;
        }
        self.scheme_matches(url)
            && self.host_matches(url)
            && self.port_matches(url)
            && self.path_matches(url)
    }
    fn specificity(&self) -> (u8, u8, u8, usize) {
        let host_score = if self.host == "*" {
            0
        } else if self.has_domain_wildcard() {
            1
        } else {
            2
        };
        let scheme_score = if self.scheme == SchemeType::Wildcard {
            0
        } else {
            1
        };
        let port_score = match self.port {
            Some(Some(_)) => 1,
            _ => 0,
        };
        (host_score, scheme_score, port_score, self.path.len())
    }
    /// يقابل `Compare` تقريبًا بالأخصّية والاحتواء — عيب CSET موثّق.
    pub fn compare(&self, other: &ContentSettingsPattern) -> CompareResult {
        if self == other {
            return CompareResult::Identity;
        }
        let self_subset = self.host_subset_of(other)
            && self.scheme_subset_of(other)
            && self.port_subset_of(other);
        let other_subset = other.host_subset_of(self)
            && other.scheme_subset_of(self)
            && other.port_subset_of(self);
        match (self_subset, other_subset) {
            (true, false) => CompareResult::Successor,
            (false, true) => CompareResult::Predecessor,
            _ => {
                // ترتيب Compare حدّي: المضيف الفرعي أخصّ من نطاقه
                // الأب حتى مع اختلاف المنفذ (يفرضه اختبار V2toV4).
                if self.host_subset_of(other)
                    && !other.host_subset_of(self)
                    && self.scheme_subset_of(other)
                {
                    CompareResult::Successor
                } else if other.host_subset_of(self)
                    && !self.host_subset_of(other)
                    && other.scheme_subset_of(self)
                {
                    CompareResult::Predecessor
                } else {
                    CompareResult::Unrelated
                }
            }
        }
    }
    fn host_subset_of(&self, other: &ContentSettingsPattern) -> bool {
        if other.host == "*" {
            return true;
        }
        if self.host == "*" {
            return false;
        }
        // [*.]domain يشمل النطاق وفروعه، فهو ليس جزءًا من مضيف
        // محدد واحد ولو ساوى النطاق؛ والمحدد جزء من الشامل لنطاقه.
        if self.has_domain_wildcard() && !other.has_domain_wildcard() {
            return false;
        }
        let other_domain = other.host.strip_prefix("[*.]").unwrap_or(&other.host);
        let self_host = self.host.strip_prefix("[*.]").unwrap_or(&self.host);
        // Compare في الأصل يرتّب المضيف الفرعي أخصّ من نطاقه الأب
        // (يفرضه اختبار V2toV4 في IsActive).
        self_host == other_domain
            || self_host
                .strip_suffix(other_domain)
                .map(|p| p.ends_with('.'))
                .unwrap_or(false)
    }
    fn scheme_subset_of(&self, other: &ContentSettingsPattern) -> bool {
        match (&self.scheme, &other.scheme) {
            (_, SchemeType::Wildcard) => true,
            (SchemeType::Wildcard, _) => false,
            (a, b) => a == b,
        }
    }
    fn port_subset_of(&self, other: &ContentSettingsPattern) -> bool {
        match (self.port, other.port) {
            (_, None) | (_, Some(None)) => true,
            (Some(Some(a)), Some(Some(b))) => a == b,
            _ => false,
        }
    }
    /// يقابل `ToDomainWildcardPattern`.
    pub fn to_domain_wildcard_pattern(pattern: &ContentSettingsPattern) -> Self {
        if !pattern.valid || pattern.host == "*" || pattern.host.is_empty() {
            return ContentSettingsPattern::default();
        }
        if pattern.has_domain_wildcard() {
            return pattern.clone();
        }
        let mut result = pattern.clone();
        result.host = format!("[*.]{}", pattern.host);
        result
    }
}

/// ترتيب الأخصّية تنازليًا كما يقدّم `RuleIterator` في الأصل تقريبًا:
/// الأساسي الأخصّ أولًا ثم الثانوي الأخصّ.
pub fn pattern_specificity_cmp(a: &ContentSettingsPattern, b: &ContentSettingsPattern) -> Ordering {
    b.specificity().cmp(&a.specificity())
}

// ---------------------------------------------------------------------------
// Rule / RuleMetaData / ContentSettingConstraints
// ---------------------------------------------------------------------------

/// يقابل `content_settings::RuleMetaData`.
#[derive(Clone, Debug, PartialEq)]
pub struct RuleMetaData {
    last_modified: Time,
    last_visited: Time,
    expiration: Time,
    lifetime_microseconds: i64,
    session_model: SessionModel,
}

impl Default for RuleMetaData {
    fn default() -> Self {
        RuleMetaData {
            last_modified: Time::null(),
            last_visited: Time::null(),
            expiration: Time::null(),
            lifetime_microseconds: 0,
            session_model: SessionModel::Durable,
        }
    }
}

impl RuleMetaData {
    pub fn set_last_modified(&mut self, time: Time) {
        self.last_modified = time;
    }
    pub fn last_modified(&self) -> Time {
        self.last_modified
    }
    pub fn set_last_visited(&mut self, time: Time) {
        self.last_visited = time;
    }
    pub fn last_visited(&self) -> Time {
        self.last_visited
    }
    pub fn set_expiration_and_lifetime(&mut self, expiration: Time, lifetime_microseconds: i64) {
        self.expiration = expiration;
        self.lifetime_microseconds = lifetime_microseconds;
    }
    pub fn expiration(&self) -> Time {
        self.expiration
    }
    pub fn lifetime_microseconds(&self) -> i64 {
        self.lifetime_microseconds
    }
    pub fn set_session_model(&mut self, model: SessionModel) {
        self.session_model = model;
    }
    pub fn session_model(&self) -> SessionModel {
        self.session_model
    }
}

/// يقابل `content_settings::Rule`.
#[derive(Clone, Debug, PartialEq)]
pub struct Rule {
    pub primary_pattern: ContentSettingsPattern,
    pub secondary_pattern: ContentSettingsPattern,
    pub value: Value,
    pub metadata: RuleMetaData,
}

impl Rule {
    pub fn new(
        primary_pattern: ContentSettingsPattern,
        secondary_pattern: ContentSettingsPattern,
        value: Value,
        metadata: RuleMetaData,
    ) -> Self {
        Rule {
            primary_pattern,
            secondary_pattern,
            value,
            metadata,
        }
    }
    /// يقابل `Rule::GetContentSetting` في قواعد renderer.
    pub fn get_content_setting(&self) -> ContentSetting {
        value_to_content_setting(&self.value)
    }
}

/// يقابل `ContentSettingConstraints` بالحقول المستعملة في المكوّن.
#[derive(Clone, Debug, PartialEq)]
pub struct ContentSettingConstraints {
    session_model: SessionModel,
    expiration: Time,
    track_last_visit_for_autoexpiration: bool,
}

impl Default for ContentSettingConstraints {
    fn default() -> Self {
        ContentSettingConstraints {
            session_model: SessionModel::Durable,
            expiration: Time::null(),
            track_last_visit_for_autoexpiration: false,
        }
    }
}

impl ContentSettingConstraints {
    pub fn set_session_model(&mut self, model: SessionModel) {
        self.session_model = model;
    }
    pub fn session_model(&self) -> SessionModel {
        self.session_model
    }
    pub fn set_expiration(&mut self, expiration: Time) {
        self.expiration = expiration;
    }
    pub fn expiration(&self) -> Time {
        self.expiration
    }
    pub fn set_track_last_visit_for_autoexpiration(&mut self, track: bool) {
        self.track_last_visit_for_autoexpiration = track;
    }
    pub fn track_last_visit_for_autoexpiration(&self) -> bool {
        self.track_last_visit_for_autoexpiration
    }
}

// ---------------------------------------------------------------------------
// OriginValueMap / GlobalValueMap (حدّية مبسّطة)
// ---------------------------------------------------------------------------

/// يقابل `OriginValueMap`: قواعد COOKIES المجمّعة؛ `SetValue` بنفس
/// النمطين يستبدل، و`GetRule` يختار الأخصّ المطابق تقريبًا.
#[derive(Clone, Debug, Default)]
pub struct OriginValueMap {
    rules: Vec<Rule>,
}

impl OriginValueMap {
    pub fn clear(&mut self) {
        self.rules.clear();
    }
    pub fn set_value(
        &mut self,
        primary_pattern: ContentSettingsPattern,
        secondary_pattern: ContentSettingsPattern,
        _content_type: ContentSettingsType,
        value: Value,
        metadata: RuleMetaData,
    ) {
        let rule = Rule::new(primary_pattern, secondary_pattern, value, metadata);
        if let Some(existing) = self.rules.iter_mut().find(|r| {
            r.primary_pattern == rule.primary_pattern
                && r.secondary_pattern == rule.secondary_pattern
        }) {
            *existing = rule;
        } else {
            self.rules.push(rule);
        }
    }
    pub fn get_rule(
        &self,
        primary_url: &Gurl,
        secondary_url: &Gurl,
        _content_type: ContentSettingsType,
    ) -> Option<Rule> {
        let mut best: Option<&Rule> = None;
        for rule in &self.rules {
            // حدّ OriginValueMap: ثانوي فارغ (لا تضمين) لا يستبعد أي
            // قاعدة كوكيز — تفرضه اختبارات الأصل (قاعدة إيقاف Shields
            // تُطابَق بثانوي فارغ). عيب CSET موثّق.
            let secondary_matches =
                secondary_url.is_empty() || rule.secondary_pattern.matches(secondary_url);
            if !rule.primary_pattern.matches(primary_url) || !secondary_matches {
                continue;
            }
            best = match best {
                None => Some(rule),
                Some(current) => {
                    let candidate = (
                        rule.primary_pattern.specificity(),
                        rule.secondary_pattern.specificity(),
                    );
                    let incumbent = (
                        current.primary_pattern.specificity(),
                        current.secondary_pattern.specificity(),
                    );
                    // الأخصّ يفوز، والأخير عند التساوي (قواعد إيقاف
                    // Shields تُضاف أخيرًا لتتجاوز قواعد الكوكيز).
                    if candidate >= incumbent {
                        Some(rule)
                    } else {
                        Some(current)
                    }
                }
            };
        }
        best.cloned()
    }
    pub fn get_rule_iterator(&self, _content_type: ContentSettingsType) -> Vec<Option<Rule>> {
        let mut rules: Vec<Rule> = self.rules.clone();
        sort_rules_by_specificity(&mut rules);
        rules.into_iter().map(Some).collect()
    }
    pub fn rules(&self) -> &[Rule] {
        &self.rules
    }
}

/// ترتيب قواعد المكرّر: الأساسي الأخصّ ثم الثانوي الأخصّ، ثابت عند التساوي.
pub fn sort_rules_by_specificity(rules: &mut [Rule]) {
    rules.sort_by(|a, b| {
        pattern_specificity_cmp(&a.primary_pattern, &b.primary_pattern)
            .then_with(|| {
                a.primary_pattern
                    .to_string()
                    .cmp(&b.primary_pattern.to_string())
            })
            .then_with(|| pattern_specificity_cmp(&a.secondary_pattern, &b.secondary_pattern))
            .then_with(|| {
                a.secondary_pattern
                    .to_string()
                    .cmp(&b.secondary_pattern.to_string())
            })
    });
}

/// يقابل `PermissionSetting` حدّيًا بالقيمة فقط.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PermissionSetting {
    pub setting: ContentSetting,
}

/// يقابل `content_settings::GlobalValueMap` الأساسي حدّيًا.
#[derive(Clone, Debug, Default)]
pub struct GlobalValueMap {
    rules: BTreeMap<ContentSettingsType, Vec<Rule>>,
    permission_settings: BTreeMap<ContentSettingsType, PermissionSetting>,
}

impl GlobalValueMap {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn set_rule(&mut self, content_type: ContentSettingsType, rule: Rule) {
        self.rules.entry(content_type).or_default().push(rule);
    }
    /// `None` يعني مكرّرًا فارغًا كما في تعليق الأصل.
    pub fn get_rule_iterator(&self, content_type: ContentSettingsType) -> Option<Vec<Rule>> {
        self.rules.get(&content_type).cloned()
    }
    pub fn set_permission_setting(
        &mut self,
        content_type: ContentSettingsType,
        setting: Option<PermissionSetting>,
    ) {
        match setting {
            Some(setting) => {
                self.permission_settings.insert(content_type, setting);
            }
            None => {
                self.permission_settings.remove(&content_type);
            }
        }
    }
    pub fn get_permission_setting(
        &self,
        content_type: ContentSettingsType,
    ) -> Option<PermissionSetting> {
        self.permission_settings.get(&content_type).copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // مراجعة R10: GURL بسلطة وبلا مسار مساره "/" كما التطبيع الأصلي.
    #[test]
    fn gurl_authority_without_path_has_root_path() {
        assert_eq!(Gurl::new("https://example.com").path(), "/");
        assert_eq!(Gurl::new("https://example.com?x=1").path(), "/");
        assert_eq!(Gurl::new("https://example.com/a").path(), "/a");
    }

    // مراجعة R10: [*.]domain أعمّ من المضيف المحدد لنفس النطاق.
    #[test]
    fn compare_domain_wildcard_is_predecessor_of_exact_host() {
        let wildcard = ContentSettingsPattern::from_string("*://[*.]example.com/*");
        let exact = ContentSettingsPattern::from_string("*://example.com/*");
        assert_eq!(exact.compare(&wildcard), CompareResult::Successor);
        assert_eq!(wildcard.compare(&exact), CompareResult::Predecessor);
        let sub = ContentSettingsPattern::from_string("*://sub.example.com/*");
        assert_eq!(sub.compare(&wildcard), CompareResult::Successor);
    }
}
