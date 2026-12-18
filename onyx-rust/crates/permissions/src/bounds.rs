// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! حدود Chromium المشتركة لوحدات هذه الحزمة — ليست ترجمة
//! لملف Brave واحد، بل أنواع وواجهات بأسماء الأصل للأنواع
//! التي تستدعيها وحدات `components/permissions` المترجمة
//! من Chromium (ليست في لقطة brave-core 1.104.1، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b`):
//! `base::Time`/`base::TimeDelta` (`base/time/time.h`)،
//! `GURL` (`url/gurl.h`)، `ContentSetting`/
//! `ContentSettingsType` (`components/content_settings/
//! core/common/`)، `base::Value`/`DictValue`/`ListValue`
//! (`base/values.h`)، `PrefService`/`PrefRegistrySyncable`
//! (`components/prefs/` و`components/pref_registry/`)،
//! `base::CommandLine`، `base::FeatureList`،
//! `PermissionRequest`/`RequestType`/`PermissionDecision`
//! (`components/permissions/`)، `HostContentSettingsMap`،
//! `ContentSettingsPattern`، `base::WallClockTimer`،
//! `base::UmaHistogramExactLinear`، و`l10n_util`.
//! لا تنفيذ مخترع لسلوك Chromium: المعلن فقط ما تستدعيه
//! الوحدات المترجمة، والتنفيذ الحقيقي عند حد الربط.
//! بدائل الاختبار أسفل الملف بقدر ما تستعمله اختبارات
//! الأصل المنعكسة فقط.
//!
//! عيوب صريحة في هذا الحد (انظر PERM-01.. في الوثيقة):
//! - `GURL` هنا يحفظ النص ويضيف `/` الختامية للأصل بلا
//!   مسار ويستخرج المضيف والمخطط فقط؛ تحليل URL الكامل
//!   وتطبيعه (ترميز، IDN، منافذ افتراضية) عند حد الربط.
//! - قيم `ContentSettingsType` العددية ترتيب محلي؛
//!   الأسماء المسجلة (`notifications` وغيرها) حرفية من
//!   اختبارات الأصل وسجل Brave في `chromium_src`، والسجل
//!   الكامل غير مترجم: اسم أي نوع خارج الجدول التساعي
//!   يمر من حد الربط عبر `WebsiteSettingsRegistry`،
//!   وغيابه `None` لا إنهاء (بند 20).
//! - `base::Time::Now()` عالمي في الأصل؛ هنا يمرَّر
//!   الوقت صراحة للدوال المستدعية له فتختلف توقيعاتها
//!   بوسيط الوقت فقط.
//! - `ScopedDictPrefUpdate` في الأصل RAII يُشعر المراقبين
//!   عند التدمير؛ هنا تعديل مباشر والإشعار عند حد الربط.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

/// يقابل `base::TimeDelta`: ميكروثوانٍ موقعة.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct TimeDelta {
    micros: i64,
}

impl TimeDelta {
    pub const ZERO: TimeDelta = TimeDelta { micros: 0 };
    pub const fn microseconds(n: i64) -> Self {
        TimeDelta { micros: n }
    }
    pub const fn seconds(n: i64) -> Self {
        TimeDelta {
            micros: n.saturating_mul(1_000_000),
        }
    }
    pub const fn hours(n: i64) -> Self {
        TimeDelta::seconds(n.saturating_mul(3600))
    }
    pub const fn days(n: i64) -> Self {
        TimeDelta::hours(n.saturating_mul(24))
    }
    pub fn in_microseconds(self) -> i64 {
        self.micros
    }
    pub fn in_seconds(self) -> i64 {
        self.micros / 1_000_000
    }
    pub fn is_zero(self) -> bool {
        self.micros == 0
    }
}

impl std::ops::Add for TimeDelta {
    type Output = TimeDelta;
    fn add(self, rhs: TimeDelta) -> TimeDelta {
        TimeDelta {
            micros: self.micros.saturating_add(rhs.micros),
        }
    }
}

/// يقابل `base::Time`: ميكروثوانٍ منذ Windows epoch
/// (1601-01-01) كما الأصل، فالصفر هو الفراغ `is_null`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Time {
    micros_since_windows_epoch: i64,
}

impl Time {
    pub const fn from_delta_since_windows_epoch(delta: TimeDelta) -> Self {
        Time {
            micros_since_windows_epoch: delta.micros,
        }
    }
    pub fn to_delta_since_windows_epoch(self) -> TimeDelta {
        TimeDelta {
            micros: self.micros_since_windows_epoch,
        }
    }
    /// يقابل `base::Time::Max()`.
    pub const fn max() -> Self {
        Time {
            micros_since_windows_epoch: i64::MAX,
        }
    }
    pub fn is_null(self) -> bool {
        self.micros_since_windows_epoch == 0
    }
}

impl std::ops::Add<TimeDelta> for Time {
    type Output = Time;
    fn add(self, rhs: TimeDelta) -> Time {
        Time {
            micros_since_windows_epoch: self.micros_since_windows_epoch.saturating_add(rhs.micros),
        }
    }
}

/// يقابل `GURL` بقدر ما تستعمله الوحدات (انظر الرأس).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Gurl {
    spec: String,
}

impl Gurl {
    pub fn new(spec: &str) -> Self {
        let mut spec = spec.to_string();
        // أصل بلا مسار: Chromium يطبع `/` ختامية في spec.
        if let Some(pos) = spec.find("://") {
            let rest = &spec[pos + 3..];
            if !rest.contains('/') && !rest.contains('?') && !rest.contains('#') {
                spec.push('/');
            }
        }
        Gurl { spec }
    }
    pub fn spec(&self) -> &str {
        &self.spec
    }
    pub fn is_valid(&self) -> bool {
        // تقريب حدّي: مخطط صالح، وسلطة غير فارغة إن وُجد
        // `://` (فـ`https://` غير صالح في GURL الأصل).
        let Some((scheme, rest)) = self.spec.split_once(':') else {
            return false;
        };
        if scheme.is_empty()
            || !scheme
                .bytes()
                .next()
                .is_some_and(|b| b.is_ascii_alphabetic())
            || !scheme
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'-' | b'.'))
            || rest.is_empty()
        {
            return false;
        }
        match rest.strip_prefix("//") {
            Some(authority_and_path) => !authority_and_path
                .split(['/', '?', '#'])
                .next()
                .unwrap_or("")
                .is_empty(),
            None => true,
        }
    }
    pub fn is_empty(&self) -> bool {
        self.spec.is_empty()
    }
    pub fn scheme_is(&self, scheme: &str) -> bool {
        // بلا `:` لا مخطط في الأصل؛ النص وحده لا يساوي مخططًا.
        self.spec
            .split_once(':')
            .map(|(s, _)| s.eq_ignore_ascii_case(scheme))
            .unwrap_or(false)
    }
    /// يقابل `GURL::host()`: المضيف بلا منفذ، بأحرف صغيرة.
    pub fn host(&self) -> String {
        let rest = match self.spec.split_once("://") {
            Some((_, rest)) => rest,
            None => return String::new(),
        };
        let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
        let authority = authority.rsplit('@').next().unwrap_or(authority);
        // منفذ ختامي `:digits` يُحذف؛ ما عداه جزء من المضيف
        // (مضيفات حسابات المحفظة تحمل لاحقة بلا نقطتين).
        let host = match authority.rsplit_once(':') {
            Some((h, port)) if !port.is_empty() && port.bytes().all(|b| b.is_ascii_digit()) => h,
            _ => authority,
        };
        host.to_ascii_lowercase()
    }
}

impl std::fmt::Display for Gurl {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.spec)
    }
}

/// يقابل `ContentSetting` (`content_settings.h`): قيمة
/// عددية كما تُخزن في الـpref (`cs`)؛ المجهول يبقى كما
/// هو لأن الأصل `static_cast` بلا تحقق.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ContentSetting(pub i32);

impl ContentSetting {
    pub const CONTENT_SETTING_DEFAULT: ContentSetting = ContentSetting(0);
    pub const CONTENT_SETTING_ALLOW: ContentSetting = ContentSetting(1);
    pub const CONTENT_SETTING_BLOCK: ContentSetting = ContentSetting(2);
    pub const CONTENT_SETTING_ASK: ContentSetting = ContentSetting(3);
    pub const CONTENT_SETTING_SESSION_ONLY: ContentSetting = ContentSetting(4);
}

/// يقابل `ContentSettingsType`: الأنواع التي تسميها
/// الوحدات واختباراتها فقط، بأسمائها المسجلة حرفيًا.
/// القيم العددية ترتيب محلي (عيب حدّي في الرأس).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ContentSettingsType(pub i32);

impl ContentSettingsType {
    pub const DEFAULT: ContentSettingsType = ContentSettingsType(0);
    pub const GEOLOCATION: ContentSettingsType = ContentSettingsType(1);
    pub const NOTIFICATIONS: ContentSettingsType = ContentSettingsType(2);
    pub const BRAVE_ETHEREUM: ContentSettingsType = ContentSettingsType(3);
    pub const BRAVE_SOLANA: ContentSettingsType = ContentSettingsType(4);
    pub const BRAVE_CARDANO: ContentSettingsType = ContentSettingsType(5);
    pub const BRAVE_POLKADOT: ContentSettingsType = ContentSettingsType(6);
    pub const BRAVE_GOOGLE_SIGN_IN: ContentSettingsType = ContentSettingsType(7);
    pub const BRAVE_OPEN_AI_CHAT: ContentSettingsType = ContentSettingsType(8);
    pub const BRAVE_WALLET_ACCOUNTS: ContentSettingsType = ContentSettingsType(9);

    /// اسم التسجيل كما في `WebsiteSettingsInfo::name()`
    /// للأنواع أعلاه؛ `None` لما لا يعرفه هذا الحد.
    pub fn registered_name(self) -> Option<&'static str> {
        Some(match self {
            Self::GEOLOCATION => "geolocation",
            Self::NOTIFICATIONS => "notifications",
            Self::BRAVE_ETHEREUM => "brave_ethereum",
            Self::BRAVE_SOLANA => "brave_solana",
            Self::BRAVE_CARDANO => "brave_cardano",
            Self::BRAVE_POLKADOT => "brave_polkadot",
            Self::BRAVE_GOOGLE_SIGN_IN => "brave_google_sign_in",
            Self::BRAVE_OPEN_AI_CHAT => "brave_open_ai_chat",
            Self::BRAVE_WALLET_ACCOUNTS => "brave_wallet_accounts",
            _ => return None,
        })
    }

    /// يقابل `WebsiteSettingsRegistry::GetByName` بقدر
    /// الأنواع أعلاه؛ المجهول `None` كما الأصل.
    pub fn from_registered_name(name: &str) -> Option<Self> {
        [
            Self::GEOLOCATION,
            Self::NOTIFICATIONS,
            Self::BRAVE_ETHEREUM,
            Self::BRAVE_SOLANA,
            Self::BRAVE_CARDANO,
            Self::BRAVE_POLKADOT,
            Self::BRAVE_GOOGLE_SIGN_IN,
            Self::BRAVE_OPEN_AI_CHAT,
            Self::BRAVE_WALLET_ACCOUNTS,
        ]
        .into_iter()
        .find(|t| t.registered_name() == Some(name))
    }

    /// هل النوع مسجل في `ContentSettingsRegistry` (لا في
    /// `PermissionSettingsRegistry` وحده) بقدر ما يعرفه
    /// الحد. `BRAVE_WALLET_ACCOUNTS` مسجل في
    /// `WebsiteSettingsRegistry` فقط (قيمته قاموس)، فلا
    /// يعيده `ContentSettingsRegistry::Get` في الأصل
    /// (`chromium_src/.../content_settings_registry.cc`).
    pub fn is_in_content_settings_registry(self) -> bool {
        self != Self::BRAVE_WALLET_ACCOUNTS && self.registered_name().is_some()
    }
}

/// حد `WebsiteSettingsRegistry` (`components/
/// content_settings/core/browser/website_settings_registry.h`،
/// خارج اللقطة): الأصل يفك `Get(content_type)->name()`
/// بلا فحص (`permission_expirations.cc:207`) لأن السجل
/// الكامل في Chromium يعرف كل نوع مسجل، و`GetByName`
/// يعيد `nullptr` للمجهول (`permission_expirations.cc:252`).
/// هنا الاسم يمر من حد الربط: التنفيذ الحقيقي سجل
/// Chromium الكامل، وبديل الحد أسفله يعرف الأنواع
/// التسعة أعلاه زائد ما يمرره حد الربط صراحة؛ النوع
/// الذي لا يعرفه الحد يعيد `None` بدل إنهاء العملية
/// (بند 20: لا إيقاف حيث يعمل الأصل بنوع مسجل).
pub trait WebsiteSettingsRegistry {
    /// يقابل `Get(content_type)->name()`؛ `None` يقابل
    /// غياب النوع عن سجل هذا الحد.
    fn get_name(&self, content_type: ContentSettingsType) -> Option<String>;
    /// يقابل `GetByName(name)->type()`؛ `None` يقابل
    /// `nullptr` في الأصل.
    fn get_by_name(&self, name: &str) -> Option<ContentSettingsType>;
}

/// مقبض مشترك يقابل مفردة `WebsiteSettingsRegistry::
/// GetInstance()` في الأصل.
pub type WebsiteSettingsRegistryHandle = Rc<dyn WebsiteSettingsRegistry>;

/// بديل حدّي للسجل: الأنواع التسعة المعروفة في هذا
/// الحد، زائد أزواج (نوع، اسم) يمررها حد الربط لأنواع
/// مسجلة في سجل Chromium الكامل خارج الجدول التساعي.
#[derive(Debug, Default, Clone)]
pub struct BoundaryWebsiteSettingsRegistry {
    additional: Vec<(ContentSettingsType, String)>,
}

impl BoundaryWebsiteSettingsRegistry {
    pub fn new(additional: Vec<(ContentSettingsType, String)>) -> Self {
        BoundaryWebsiteSettingsRegistry { additional }
    }
}

impl WebsiteSettingsRegistry for BoundaryWebsiteSettingsRegistry {
    fn get_name(&self, content_type: ContentSettingsType) -> Option<String> {
        self.additional
            .iter()
            .find(|(t, _)| *t == content_type)
            .map(|(_, name)| name.clone())
            .or_else(|| content_type.registered_name().map(str::to_string))
    }
    fn get_by_name(&self, name: &str) -> Option<ContentSettingsType> {
        self.additional
            .iter()
            .find(|(_, n)| n == name)
            .map(|(t, _)| *t)
            .or_else(|| ContentSettingsType::from_registered_name(name))
    }
}

/// يقابل `base::Value` بالأنواع المستعملة فقط.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Value {
    Int(i64),
    String(String),
    List(ListValue),
    Dict(DictValue),
}

impl Value {
    pub fn is_dict(&self) -> bool {
        matches!(self, Value::Dict(_))
    }
    pub fn is_list(&self) -> bool {
        matches!(self, Value::List(_))
    }
    /// يقابل `base::Value::GetDict()`: في Chromium
    /// يحرسها `DCHECK(is_dict())` فقط لا CHECK، فيقابلها
    /// `debug_assert!` (بندا 19/20) لا إيقاف كامل؛ وفي
    /// release سلوك الأصل غير معرف عند غير القاموس،
    /// وهنا قاموس فارغ (نمط p3a/cosmetic-filters).
    /// المستدعون في الأصل محروسون بـ`is_dict()`
    /// (`permission_expirations.cc:248,258`).
    pub fn get_dict(&self) -> &DictValue {
        debug_assert!(self.is_dict(), "GetDict on non-dict base::Value");
        match self {
            Value::Dict(d) => d,
            _ => {
                static EMPTY: std::sync::OnceLock<DictValue> = std::sync::OnceLock::new();
                EMPTY.get_or_init(DictValue::new)
            }
        }
    }
    /// يقابل `base::Value::GetList()`: `DCHECK(is_list())`
    /// فقط في Chromium، فيقابلها `debug_assert!` لا
    /// إيقاف كامل (بندا 19/20)؛ وفي release قائمة فارغة
    /// بدل السلوك غير المعرف. المستدعون محروسون
    /// بـ`is_list()` (`permission_expirations.cc:288,292`).
    pub fn get_list(&self) -> &ListValue {
        debug_assert!(self.is_list(), "GetList on non-list base::Value");
        match self {
            Value::List(l) => l,
            _ => {
                static EMPTY: std::sync::OnceLock<ListValue> = std::sync::OnceLock::new();
                EMPTY.get_or_init(ListValue::new)
            }
        }
    }
    pub fn get_if_dict(&self) -> Option<&DictValue> {
        match self {
            Value::Dict(d) => Some(d),
            _ => None,
        }
    }
}

/// يقابل `base::DictValue`: خريطة مرتبة بالمفتاح.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DictValue(pub BTreeMap<String, Value>);

impl DictValue {
    pub fn new() -> Self {
        DictValue(BTreeMap::new())
    }
    pub fn set(&mut self, key: &str, value: Value) {
        self.0.insert(key.to_string(), value);
    }
    pub fn find_string(&self, key: &str) -> Option<&str> {
        match self.0.get(key) {
            Some(Value::String(s)) => Some(s),
            _ => None,
        }
    }
    /// يقابل `DictValue::FindInt`: `None` إن غاب أو لم
    /// يكن عددًا أو خرج عن نطاق `int`.
    pub fn find_int(&self, key: &str) -> Option<i32> {
        match self.0.get(key) {
            Some(Value::Int(i)) => i32::try_from(*i).ok(),
            _ => None,
        }
    }
    pub fn find_dict(&mut self, key: &str) -> Option<&mut DictValue> {
        match self.0.get_mut(key) {
            Some(Value::Dict(d)) => Some(d),
            _ => None,
        }
    }
    /// يقابل `base::DictValue::EnsureDict(key)`
    /// (يستدعيه الأصل في `permission_expirations.cc:230`):
    /// دلالته في Chromium أن يعيد القاموس الموجود، وينشئ
    /// قاموسًا فارغًا عند الغياب، ويستبدل القيمة غير
    /// القاموسية بقاموس فارغ — لا إيقاف؛ قيمة pref
    /// تالفة/قديمة تحت اسم النوع تُستبدل هنا كما الأصل.
    /// صيغة الـclosure (سابقة misc-metrics) تلغي
    /// `unreachable!` الميت بالبناء الذي كان هنا: إرجاع
    /// `&mut` من variant مع الاستبدال عند الغياب يرفضه
    /// فاحص القروض الحالي (Polonius)، فلا عقد إيقاف
    /// متبقٍّ في هذا الموضع (مراجعة ABORT-FIXES1-C).
    pub fn ensure_dict_with<R>(&mut self, key: &str, f: impl FnOnce(&mut DictValue) -> R) -> R {
        match self.0.get_mut(key) {
            Some(Value::Dict(d)) => f(d),
            _ => {
                self.0
                    .insert(key.to_string(), Value::Dict(DictValue::new()));
                self.ensure_dict_with(key, f)
            }
        }
    }
    pub fn remove(&mut self, key: &str) {
        self.0.remove(key);
    }
    /// يقابل `RemoveByDottedPath`: النقاط تفصل مقاطع
    /// متداخلة، فاسم مشوّه مثل `a.b` يحذف `b` داخل
    /// قاموس `a` لا مفتاحًا حرفيًا بهذا الاسم.
    pub fn remove_by_dotted_path(&mut self, path: &str) {
        match path.split_once('.') {
            Some((head, rest)) => {
                if let Some(child) = self.find_dict(head) {
                    child.remove_by_dotted_path(rest);
                }
            }
            None => {
                self.0.remove(path);
            }
        }
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// يقابل `base::ListValue`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ListValue(pub Vec<Value>);

impl ListValue {
    pub fn new() -> Self {
        ListValue(Vec::new())
    }
    pub fn reserve(&mut self, n: usize) {
        self.0.reserve(n);
    }
    pub fn append(&mut self, value: Value) {
        self.0.push(value);
    }
    pub fn size(&self) -> usize {
        self.0.len()
    }
}

/// يقابل `PrefService` بقدر ما تستعمله الوحدات: قاموس
/// pref واحد مسجل. التخزين والسياسات عند حد الربط؛
/// هذا بديل اختبار يقابل `TestingPrefServiceSyncable`.
#[derive(Debug, Default)]
pub struct PrefService {
    dicts: BTreeMap<String, DictValue>,
}

impl PrefService {
    pub fn new() -> Self {
        PrefService::default()
    }
    pub fn get_dict(&self, name: &str) -> DictValue {
        self.dicts.get(name).cloned().unwrap_or_default()
    }
    pub fn set_dict(&mut self, name: &str, value: DictValue) {
        self.dicts.insert(name.to_string(), value);
    }
    /// يقابل `ScopedDictPrefUpdate(prefs, name)` بقدر
    /// التعديل؛ الإشعار عند حد الربط (رأس الملف).
    pub fn scoped_dict_pref_update(&mut self, name: &str) -> &mut DictValue {
        self.dicts.entry(name.to_string()).or_default()
    }
}

/// مقبض مشترك يقابل `PrefService*` الذي لا يملكه
/// المستدعي في الأصل.
pub type PrefServiceHandle = Rc<RefCell<PrefService>>;

/// يقابل `user_prefs::PrefRegistrySyncable` بقدر تسجيل
/// قاموس pref؛ يسجل الأسماء بترتيب التسجيل للاختبار.
#[derive(Debug, Default)]
pub struct PrefRegistrySyncable {
    pub registered_dictionary_prefs: Vec<String>,
}

impl PrefRegistrySyncable {
    pub fn register_dictionary_pref(&mut self, name: &str) {
        self.registered_dictionary_prefs.push(name.to_string());
    }
}

/// يقابل `base::CommandLine::GetSwitchValueASCII`.
#[derive(Debug, Default, Clone)]
pub struct CommandLine {
    switches: BTreeMap<String, String>,
}

impl CommandLine {
    pub fn new() -> Self {
        CommandLine::default()
    }
    pub fn with_switch(mut self, name: &str, value: &str) -> Self {
        self.switches.insert(name.to_string(), value.to_string());
        self
    }
    pub fn get_switch_value_ascii(&self, name: &str) -> String {
        self.switches.get(name).cloned().unwrap_or_default()
    }
}

/// يقابل `base::StringToInt`: نجاح فقط لنص عدد صحيح
/// كامل بلا فراغات.
pub fn string_to_int(s: &str) -> Option<i32> {
    if s.is_empty() {
        return None;
    }
    s.parse::<i32>().ok()
}

/// يقابل `base::StringToInt64`.
pub fn string_to_int64(s: &str) -> Option<i64> {
    if s.is_empty() {
        return None;
    }
    s.parse::<i64>().ok()
}

/// تعريف feature بقدر ما تقرأه الوحدات من `base::Feature`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BaseFeature {
    pub symbol: &'static str,
    pub enabled_by_default: bool,
}

/// حد `base::FeatureList::IsEnabled`.
pub trait FeatureList {
    fn is_enabled(&self, feature: &BaseFeature) -> bool;
}

/// بديل اختبار: قيمة ثابتة لكل الاستدعاءات.
#[derive(Debug, Clone, Copy)]
pub struct FixedFeatureList(pub bool);

impl FeatureList for FixedFeatureList {
    fn is_enabled(&self, _feature: &BaseFeature) -> bool {
        self.0
    }
}

/// يقابل `features::kPermissionLifetime`
/// (`chromium_src/components/permissions/features.cc`،
/// خارج نطاق هذا المسار): مفعّل افتراضيًا.
pub const K_PERMISSION_LIFETIME: BaseFeature = BaseFeature {
    symbol: "kPermissionLifetime",
    enabled_by_default: true,
};

/// يقابل `l10n_util::GetStringUTF16(id)`: النص المترجم
/// عند حد الربط؛ هنا معرّف الرسالة فقط.
pub trait L10nUtil {
    fn get_string_utf16(&self, message_id: &'static str) -> Vec<u16>;
}

/// بديل اختبار يعيد معرّف الرسالة نفسه نصًا.
#[derive(Debug, Default, Clone, Copy)]
pub struct MessageIdL10n;

impl L10nUtil for MessageIdL10n {
    fn get_string_utf16(&self, message_id: &'static str) -> Vec<u16> {
        message_id.encode_utf16().collect()
    }
}

/// يقابل `permissions::RequestType` بالأنواع المسماة في
/// الوحدات واختباراتها.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RequestType {
    KWidevine,
    KBraveOpenAiChat,
    KOther,
}

/// يقابل `permissions::PermissionDecision` بالقرارات
/// المسماة في الوحدات؛ `Other` بقية القرارات (منها
/// المؤقتة) التي يتجاهلها مدير العمر.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PermissionDecision {
    KAllow,
    KDeny,
    Other,
}

/// يقابل `PermissionUtil::PermissionDecisionToContentSetting`
/// للقرارين اللذين يمرران إليه في الوحدات المترجمة
/// (`kAllow`/`kDeny` بحارس المدير)؛ فرع `Other` لا يصل
/// إليه مسار مترجم وقيمته غير موثقة من اللقطة (عيب حدّي).
pub fn permission_decision_to_content_setting(decision: PermissionDecision) -> ContentSetting {
    match decision {
        PermissionDecision::KAllow => ContentSetting::CONTENT_SETTING_ALLOW,
        PermissionDecision::KDeny => ContentSetting::CONTENT_SETTING_BLOCK,
        PermissionDecision::Other => ContentSetting::CONTENT_SETTING_ASK,
    }
}

/// يقابل `PermissionRequest` بقدر ما تقرأه الوحدات:
/// دعم العمر وقيمته ونوع الطلب وأصل الطلب ونوع إعداد
/// المحتوى. جدول `SupportsLifetime` حسب نوع الطلب في
/// Chromium عند حد الربط؛ هنا حقل يضبطه المستدعي.
#[derive(Debug, Clone)]
pub struct PermissionRequest {
    pub supports_lifetime: bool,
    lifetime: Option<TimeDelta>,
    pub request_type: RequestType,
    pub requesting_origin: Gurl,
    pub content_settings_type: ContentSettingsType,
}

impl PermissionRequest {
    pub fn new(
        supports_lifetime: bool,
        request_type: RequestType,
        requesting_origin: Gurl,
        content_settings_type: ContentSettingsType,
    ) -> Self {
        PermissionRequest {
            supports_lifetime,
            lifetime: None,
            request_type,
            requesting_origin,
            content_settings_type,
        }
    }
    pub fn supports_lifetime(&self) -> bool {
        self.supports_lifetime
    }
    pub fn get_lifetime(&self) -> Option<TimeDelta> {
        self.lifetime
    }
    pub fn set_lifetime(&mut self, lifetime: Option<TimeDelta>) {
        self.lifetime = lifetime;
    }
    pub fn request_type(&self) -> RequestType {
        self.request_type
    }
    pub fn get_content_settings_type(&self) -> ContentSettingsType {
        self.content_settings_type
    }
}

/// يقابل `PermissionPrompt::Delegate::Requests()`.
pub trait PermissionPromptDelegate {
    fn requests(&mut self) -> &mut [PermissionRequest];
}

/// يقابل `ContentSettingsPattern` بقدر ما تستعمله
/// الوحدات؛ دلالة المطابقة في Chromium عند حد الربط
/// وتُمرر هنا دالة مطابقة صريحة من المستدعي.
#[derive(Clone)]
pub struct ContentSettingsPattern {
    valid: bool,
    matches_single_origin: bool,
    representative_url: Gurl,
    string: String,
    matcher: Rc<dyn Fn(&Gurl) -> bool>,
}

impl ContentSettingsPattern {
    pub fn new(
        valid: bool,
        matches_single_origin: bool,
        representative_url: Gurl,
        string: String,
        matcher: Rc<dyn Fn(&Gurl) -> bool>,
    ) -> Self {
        ContentSettingsPattern {
            valid,
            matches_single_origin,
            representative_url,
            string,
            matcher,
        }
    }
    /// نمط أصل واحد صالح يطابق ذلك الأصل فقط (بديل
    /// اختبار لاختبارات الأصل المنعكسة).
    pub fn single_origin(origin: &Gurl) -> Self {
        let spec = origin.spec().to_string();
        let expected = origin.clone();
        ContentSettingsPattern::new(
            true,
            true,
            origin.clone(),
            spec,
            Rc::new(move |url| *url == expected),
        )
    }
    pub fn is_valid(&self) -> bool {
        self.valid
    }
    pub fn matches(&self, url: &Gurl) -> bool {
        (self.matcher)(url)
    }
    pub fn matches_single_origin(&self) -> bool {
        self.matches_single_origin
    }
    pub fn to_representative_url(&self) -> Gurl {
        self.representative_url.clone()
    }
    #[allow(clippy::inherent_to_string)]
    pub fn to_string(&self) -> String {
        self.string.clone()
    }
}

/// يقابل `ContentSettingPatternSource` بقدر ما تقرأه
/// وحدة سياق المحفظة.
#[derive(Clone)]
pub struct ContentSettingPatternSource {
    pub primary_pattern: ContentSettingsPattern,
    pub content_setting: ContentSetting,
}

impl ContentSettingPatternSource {
    pub fn get_content_setting(&self) -> ContentSetting {
        self.content_setting
    }
}

/// حد `HostContentSettingsMap` بالعمليات التي تستدعيها
/// الوحدات المترجمة فقط.
pub trait HostContentSettingsMap {
    fn get_content_setting(
        &self,
        requesting_origin: &Gurl,
        embedding_origin: &Gurl,
        content_type: ContentSettingsType,
    ) -> ContentSetting;
    /// يقابل `SetPermissionSettingDefaultScope`؛ `None`
    /// حذف/إعادة ضبط كما الأصل.
    fn set_permission_setting_default_scope(
        &mut self,
        requesting_origin: &Gurl,
        embedding_origin: &Gurl,
        content_type: ContentSettingsType,
        setting: Option<ContentSetting>,
    );
    fn set_content_setting_default_scope(
        &mut self,
        requesting_origin: &Gurl,
        embedding_origin: &Gurl,
        content_type: ContentSettingsType,
        setting: ContentSetting,
    );
    fn get_settings_for_one_type(
        &self,
        content_type: ContentSettingsType,
    ) -> Vec<ContentSettingPatternSource>;
    fn clear_settings_for_one_type(&mut self, content_type: ContentSettingsType);
    fn clear_settings_for_one_type_with_predicate(
        &mut self,
        content_type: ContentSettingsType,
        predicate: &dyn Fn(&ContentSettingPatternSource) -> bool,
    );
}

/// بديل اختبار يقابل خريطة إعدادات في الذاكرة بقدر
/// اختبارات الأصل المنعكسة: مفتاح (نوع، طالب، مضمّن)،
/// والافتراضي `CONTENT_SETTING_ASK` ما لم يُضبط.
#[derive(Default)]
pub struct InMemoryHostContentSettingsMap {
    settings: BTreeMap<(i32, String, String), ContentSetting>,
    defaults: BTreeMap<i32, ContentSetting>,
    pub cleared_types: Vec<ContentSettingsType>,
}

impl InMemoryHostContentSettingsMap {
    pub fn new() -> Self {
        InMemoryHostContentSettingsMap::default()
    }
    pub fn set_default(&mut self, content_type: ContentSettingsType, setting: ContentSetting) {
        self.defaults.insert(content_type.0, setting);
    }
    pub fn get_default_content_setting(&self, content_type: ContentSettingsType) -> ContentSetting {
        self.defaults
            .get(&content_type.0)
            .copied()
            .unwrap_or(ContentSetting::CONTENT_SETTING_ASK)
    }
}

impl HostContentSettingsMap for InMemoryHostContentSettingsMap {
    fn get_content_setting(
        &self,
        requesting_origin: &Gurl,
        embedding_origin: &Gurl,
        content_type: ContentSettingsType,
    ) -> ContentSetting {
        self.settings
            .get(&(
                content_type.0,
                requesting_origin.spec().to_string(),
                embedding_origin.spec().to_string(),
            ))
            .copied()
            .unwrap_or_else(|| self.get_default_content_setting(content_type))
    }
    fn set_permission_setting_default_scope(
        &mut self,
        requesting_origin: &Gurl,
        embedding_origin: &Gurl,
        content_type: ContentSettingsType,
        setting: Option<ContentSetting>,
    ) {
        let key = (
            content_type.0,
            requesting_origin.spec().to_string(),
            embedding_origin.spec().to_string(),
        );
        match setting {
            Some(s) => {
                self.settings.insert(key, s);
            }
            None => {
                self.settings.remove(&key);
            }
        }
    }
    fn set_content_setting_default_scope(
        &mut self,
        requesting_origin: &Gurl,
        embedding_origin: &Gurl,
        content_type: ContentSettingsType,
        setting: ContentSetting,
    ) {
        self.set_permission_setting_default_scope(
            requesting_origin,
            embedding_origin,
            content_type,
            Some(setting),
        );
    }
    fn get_settings_for_one_type(
        &self,
        content_type: ContentSettingsType,
    ) -> Vec<ContentSettingPatternSource> {
        self.settings
            .iter()
            .filter(|((t, _, _), _)| *t == content_type.0)
            .map(
                |((_, requesting, _), setting)| ContentSettingPatternSource {
                    primary_pattern: ContentSettingsPattern::single_origin(&Gurl::new(requesting)),
                    content_setting: *setting,
                },
            )
            .collect()
    }
    fn clear_settings_for_one_type(&mut self, content_type: ContentSettingsType) {
        self.cleared_types.push(content_type);
        self.settings.retain(|(t, _, _), _| *t != content_type.0);
    }
    fn clear_settings_for_one_type_with_predicate(
        &mut self,
        content_type: ContentSettingsType,
        predicate: &dyn Fn(&ContentSettingPatternSource) -> bool,
    ) {
        let keys: Vec<_> = self
            .settings
            .iter()
            .filter(|((t, _, _), _)| *t == content_type.0)
            .filter(|((_, requesting, _), setting)| {
                predicate(&ContentSettingPatternSource {
                    primary_pattern: ContentSettingsPattern::single_origin(&Gurl::new(requesting)),
                    content_setting: **setting,
                })
            })
            .map(|(k, _)| k.clone())
            .collect();
        for k in keys {
            self.settings.remove(&k);
        }
    }
}

/// مقبض مشترك لخريطة إعدادات يقابل `HostContentSettingsMap&`.
pub type HostContentSettingsMapHandle = Rc<RefCell<dyn HostContentSettingsMap>>;

impl HostContentSettingsMap for Rc<RefCell<InMemoryHostContentSettingsMap>> {
    fn get_content_setting(&self, r: &Gurl, e: &Gurl, t: ContentSettingsType) -> ContentSetting {
        self.borrow().get_content_setting(r, e, t)
    }
    fn set_permission_setting_default_scope(
        &mut self,
        r: &Gurl,
        e: &Gurl,
        t: ContentSettingsType,
        s: Option<ContentSetting>,
    ) {
        self.borrow_mut()
            .set_permission_setting_default_scope(r, e, t, s);
    }
    fn set_content_setting_default_scope(
        &mut self,
        r: &Gurl,
        e: &Gurl,
        t: ContentSettingsType,
        s: ContentSetting,
    ) {
        self.borrow_mut()
            .set_content_setting_default_scope(r, e, t, s);
    }
    fn get_settings_for_one_type(
        &self,
        t: ContentSettingsType,
    ) -> Vec<ContentSettingPatternSource> {
        self.borrow().get_settings_for_one_type(t)
    }
    fn clear_settings_for_one_type(&mut self, t: ContentSettingsType) {
        self.borrow_mut().clear_settings_for_one_type(t);
    }
    fn clear_settings_for_one_type_with_predicate(
        &mut self,
        t: ContentSettingsType,
        p: &dyn Fn(&ContentSettingPatternSource) -> bool,
    ) {
        self.borrow_mut()
            .clear_settings_for_one_type_with_predicate(t, p);
    }
}

/// حد `base::WallClockTimer`.
pub trait WallClockTimer {
    fn start(&mut self, expiration: Time, callback: Box<dyn FnOnce()>);
    fn stop(&mut self);
    fn is_running(&self) -> bool;
}

/// بديل اختبار: مؤقّت يدوي يطلق ردّه عند `fire`.
#[derive(Default)]
pub struct ManualWallClockTimer {
    pub scheduled: Option<Time>,
    callback: Option<Box<dyn FnOnce()>>,
}

impl ManualWallClockTimer {
    pub fn new() -> Self {
        ManualWallClockTimer::default()
    }
    pub fn fire(&mut self) {
        self.scheduled = None;
        if let Some(cb) = self.callback.take() {
            cb();
        }
    }
    /// يخرج الرد لتشغيله بلا إمساك قرض الخلية (الرد
    /// قد يعيد تشغيل المؤقّت).
    pub fn take_callback(&mut self) -> Option<Box<dyn FnOnce()>> {
        self.scheduled = None;
        self.callback.take()
    }
}

impl WallClockTimer for ManualWallClockTimer {
    fn start(&mut self, expiration: Time, callback: Box<dyn FnOnce()>) {
        self.scheduled = Some(expiration);
        self.callback = Some(callback);
    }
    fn stop(&mut self) {
        self.scheduled = None;
        self.callback = None;
    }
    fn is_running(&self) -> bool {
        self.callback.is_some()
    }
}

impl WallClockTimer for Rc<RefCell<ManualWallClockTimer>> {
    fn start(&mut self, expiration: Time, callback: Box<dyn FnOnce()>) {
        self.borrow_mut().start(expiration, callback);
    }
    fn stop(&mut self) {
        self.borrow_mut().stop();
    }
    fn is_running(&self) -> bool {
        self.borrow().is_running()
    }
}

/// حد `base::SequencedTaskRunner::PostTask`.
pub trait TaskRunner {
    fn post_task(&mut self, task: Box<dyn FnOnce()>);
}

/// بديل اختبار يجمع المهام ويشغّلها عند الطلب.
#[derive(Default)]
pub struct ManualTaskRunner {
    tasks: Vec<Box<dyn FnOnce()>>,
}

impl ManualTaskRunner {
    pub fn run_all(&mut self) {
        // حلقة مهام: ما يُنشر أثناء التشغيل يعمل في
        // الدورة نفسها كما حلقة رسائل الأصل.
        while !self.tasks.is_empty() {
            for task in std::mem::take(&mut self.tasks) {
                task();
            }
        }
    }
    pub fn pending(&self) -> usize {
        self.tasks.len()
    }
}

impl TaskRunner for ManualTaskRunner {
    fn post_task(&mut self, task: Box<dyn FnOnce()>) {
        self.tasks.push(task);
    }
}

impl TaskRunner for Rc<RefCell<ManualTaskRunner>> {
    fn post_task(&mut self, task: Box<dyn FnOnce()>) {
        self.borrow_mut().post_task(task);
    }
}

/// حد `base::UmaHistogramExactLinear`.
pub trait UmaHistogram {
    fn uma_histogram_exact_linear(&mut self, name: &str, sample: i32, boundary: i32);
}

/// بديل اختبار يسجل العينات.
#[derive(Default)]
pub struct RecordingUmaHistogram {
    pub samples: Vec<(String, i32, i32)>,
}

impl UmaHistogram for RecordingUmaHistogram {
    fn uma_histogram_exact_linear(&mut self, name: &str, sample: i32, boundary: i32) {
        self.samples.push((name.to_string(), sample, boundary));
    }
}

impl UmaHistogram for Rc<RefCell<RecordingUmaHistogram>> {
    fn uma_histogram_exact_linear(&mut self, name: &str, sample: i32, boundary: i32) {
        self.borrow_mut()
            .uma_histogram_exact_linear(name, sample, boundary);
    }
}

/// يقابل `brave_domains::GetServicesDomain("search")`
/// بقدر ما تستعمله وحدة سياق AI Chat؛ نطاق الخدمة
/// الفعلي عند حد الربط (خدمة سيرفر، بند 6).
pub fn get_services_domain_search() -> &'static str {
    "search.brave.com"
}

/// يقابل `url::kHttpsScheme`.
pub const K_HTTPS_SCHEME: &str = "https";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[cfg(debug_assertions)]
    #[should_panic]
    fn get_dict_on_non_dict_debug_asserts_like_chromium_dcheck() {
        // بند 20: GetDict محروس بـDCHECK لا CHECK؛
        // debug_assert في debug فقط، بلا إيقاف في release.
        let _ = Value::Int(1).get_dict();
    }

    #[test]
    #[cfg(not(debug_assertions))]
    fn get_dict_on_non_dict_is_empty_in_release() {
        assert!(Value::Int(1).get_dict().is_empty());
    }

    #[test]
    #[cfg(debug_assertions)]
    #[should_panic]
    fn get_list_on_non_list_debug_asserts_like_chromium_dcheck() {
        // بند 20: GetList محروس بـDCHECK لا CHECK.
        let _ = Value::Int(1).get_list();
    }

    #[test]
    #[cfg(not(debug_assertions))]
    fn get_list_on_non_list_is_empty_in_release() {
        assert_eq!(Value::Int(1).get_list().size(), 0);
    }

    #[test]
    fn wallet_accounts_not_in_content_settings_registry() {
        // مراجعة 7: مسجل في WebsiteSettingsRegistry فقط.
        assert!(!ContentSettingsType::BRAVE_WALLET_ACCOUNTS.is_in_content_settings_registry());
        assert!(ContentSettingsType::BRAVE_WALLET_ACCOUNTS
            .registered_name()
            .is_some());
        assert!(ContentSettingsType::BRAVE_ETHEREUM.is_in_content_settings_registry());
        assert!(!ContentSettingsType::DEFAULT.is_in_content_settings_registry());
    }

    #[test]
    fn gurl_validity_and_scheme_edges() {
        assert!(Gurl::new("https://example.com").is_valid());
        assert!(!Gurl::new("https://").is_valid());
        assert!(!Gurl::new("example.com").is_valid());
        assert!(!Gurl::new("not a url").is_valid());
        assert!(Gurl::new("https://example.com").scheme_is("https"));
        assert!(!Gurl::new("https").scheme_is("https"));
    }

    #[test]
    fn remove_by_dotted_path_is_nested() {
        let mut dict = DictValue::new();
        dict.ensure_dict_with("a", |d| d.set("b", Value::Int(1)));
        dict.set("a.b", Value::Int(2));
        dict.remove_by_dotted_path("a.b");
        assert_eq!(dict.find_int("a.b"), Some(2));
        assert_eq!(dict.0["a"].get_dict().find_int("b"), None);
    }

    #[test]
    fn find_int_out_of_range_is_none() {
        let mut dict = DictValue::new();
        dict.set("cs", Value::Int(i64::from(i32::MAX) + 1));
        assert_eq!(dict.find_int("cs"), None);
    }

    #[test]
    fn ensure_dict_replaces_non_dict_like_chromium() {
        // بند 20: EnsureDict يستبدل غير القاموس بقاموس
        // فارغ كما Chromium، لا ينهي العملية؛ والقاموس
        // الموجود يبقى بمحتواه.
        let mut dict = DictValue::new();
        dict.set("k", Value::Int(1));
        dict.ensure_dict_with("k", |d| d.set("x", Value::Int(2)));
        assert_eq!(dict.0["k"].get_dict().find_int("x"), Some(2));
        dict.ensure_dict_with("k", |d| d.set("y", Value::Int(3)));
        assert_eq!(dict.0["k"].get_dict().find_int("x"), Some(2));
        assert_eq!(dict.0["k"].get_dict().find_int("y"), Some(3));
        dict.ensure_dict_with("absent", |d| d.set("z", Value::Int(4)));
        assert_eq!(dict.0["absent"].get_dict().find_int("z"), Some(4));
    }

    #[test]
    fn boundary_registry_passes_names_from_binding() {
        // بند 20: نوع خارج الجدول التساعي يعمل باسمه
        // الممرر من حد الربط، وبدونه None لا إنهاء.
        let unknown = ContentSettingsType(999);
        let empty = BoundaryWebsiteSettingsRegistry::default();
        assert_eq!(empty.get_name(unknown), None);
        assert_eq!(
            empty.get_name(ContentSettingsType::NOTIFICATIONS),
            Some("notifications".to_string())
        );
        let registry =
            BoundaryWebsiteSettingsRegistry::new(vec![(unknown, "boundary_type".to_string())]);
        assert_eq!(
            registry.get_name(unknown),
            Some("boundary_type".to_string())
        );
        assert_eq!(registry.get_by_name("boundary_type"), Some(unknown));
        assert_eq!(
            registry.get_by_name("notifications"),
            Some(ContentSettingsType::NOTIFICATIONS)
        );
        assert_eq!(registry.get_by_name("nope"), None);
    }
}
