// Copyright (c) 2025 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! حدود ربط Chromium/المكونات المجاورة لمكوّن email_aliases —
//! أنواع وواجهات بأسماء الأصل فقط، بلا تنفيذ مخترع، من brave-core
//! (MPL 2.0)، commit `94b90e57081f23ad4fed2e803cd5f06a5708a85b`
//! (1.104.1). كل حد هنا عيب ربط صريح في
//! `docs/WAVE12-EMAIL-ALIASES-AR.md`:
//! - `PrefRegistrySimple`/`PrefService`/`base::DictValue`/
//!   `base::ListValue`/`ScopedDictPrefUpdate` من `components/prefs/`
//!   و`base/values.h`، و`PrefRegistrySyncable::SYNCABLE_PREF` من
//!   `components/pref_registry/pref_registry_syncable.h` (EALIAS-03).
//! - `base::Feature`/`base::FeatureList::IsEnabled` من
//!   `base/feature_list.h` (EALIAS-03).
//! - أنواع `brave_account::mojom` بقدر استعمال المكوّن: `Service`،
//!   `AccountState` وفرعاه، `GetServiceTokenResult` وخطأه، من
//!   `components/brave_account/mojom/brave_account.mojom` و
//!   `get_service_token.mojom` (EALIAS-04). خدمة الحساب وسيرفرها
//!   يحتاجان مقابلًا عندنا.
//! - `WeeklyStorage` من `components/time_period_storage/
//!   weekly_storage.h`، و`base::WallClockTimer`، و
//!   `PrefChangeRegistrar`، و`UMA_HISTOGRAM_ENUMERATION`/
//!   `base::UmaHistogramExactLinear` (EALIAS-03/EALIAS-05).
//! - `endpoint_client::Response` من
//!   `components/endpoint_client/response.h` وفك JSON الخاص به
//!   (EALIAS-02)، و`brave_domains::GetServicesOrigin` من
//!   `components/brave_domains/service_domains.h` (EALIAS-02).
//! - نصوص `l10n_util` الإنجليزية المصدر من
//!   `components/resources/email_aliases_strings.grdp`؛ الترجمة
//!   والربط بـgrit عيب EALIAS-06.
//!
//! [`TestingPrefServiceSimple`] و[`HistogramTester`] نظيرا اختبار
//! الأصل (`components/prefs/testing_pref_service.h` و
//! `base/test/metrics/histogram_tester.h`) بقدر ما تستعمله
//! اختبارات المكوّن المنعكسة؛ ليسا تنفيذ Chromium إنتاجيًا.

use std::collections::BTreeMap;

/// `user_prefs::PrefRegistrySyncable::SYNCABLE_PREF` بقدر تمييزه في
/// تسجيل pref الملاحظات: قابل للمزامنة.
pub const SYNCABLE_PREF: bool = true;

/// `base::DictValue`: قاموس مرتب بترتيب الإدخال كما يقرأه هذا
/// المكوّن (`FindDict`/`FindString`/`Set`/`Remove`/`EnsureDict`/
/// `size`/`empty` والتكرار في `GetTotalCount`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DictValue {
    entries: Vec<(String, PrefValue)>,
}

impl DictValue {
    pub fn new() -> Self {
        Self::default()
    }

    /// `base::DictValue::size()`.
    pub fn size(&self) -> usize {
        self.entries.len()
    }

    /// `base::DictValue::empty()`.
    pub fn empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// التكرار بترتيب الإدخال (`begin`/`end` في الأصل).
    pub fn iter(&self) -> impl Iterator<Item = (&String, &PrefValue)> {
        self.entries.iter().map(|(key, value)| (key, value))
    }

    /// `base::DictValue::Find(key)`.
    pub fn find(&self, key: &str) -> Option<&PrefValue> {
        self.entries
            .iter()
            .find(|(entry_key, _)| entry_key == key)
            .map(|(_, value)| value)
    }

    /// `base::DictValue::FindDict(key)`: `None` إن غاب المفتاح أو لم
    /// تكن قيمته قاموسًا، كما الأصل.
    pub fn find_dict(&self, key: &str) -> Option<&DictValue> {
        match self.find(key) {
            Some(PrefValue::Dict(dict)) => Some(dict),
            _ => None,
        }
    }

    /// `base::DictValue::FindString(key)`: `None` إن غاب المفتاح أو
    /// لم تكن قيمته نصًا، كما الأصل.
    pub fn find_string(&self, key: &str) -> Option<&String> {
        match self.find(key) {
            Some(PrefValue::String(value)) => Some(value),
            _ => None,
        }
    }

    /// `FindDict` القابل للتعديل بقدر استعمال المكوّن.
    pub fn find_dict_mut(&mut self, key: &str) -> Option<&mut DictValue> {
        self.entries
            .iter_mut()
            .find(|(entry_key, _)| entry_key == key)
            .and_then(|(_, value)| match value {
                PrefValue::Dict(dict) => Some(dict),
                _ => None,
            })
    }

    /// `base::DictValue::Set(key, value)`: يستبدل الموجود في مكانه
    /// أو يضيف في النهاية.
    pub fn set(&mut self, key: impl Into<String>, value: PrefValue) {
        let key = key.into();
        if let Some((_, existing)) = self
            .entries
            .iter_mut()
            .find(|(entry_key, _)| *entry_key == key)
        {
            *existing = value;
        } else {
            self.entries.push((key, value));
        }
    }

    /// `base::DictValue::Remove(key)`.
    pub fn remove(&mut self, key: &str) -> bool {
        if let Some(position) = self
            .entries
            .iter()
            .position(|(entry_key, _)| entry_key == key)
        {
            self.entries.remove(position);
            true
        } else {
            false
        }
    }

    /// `base::DictValue::EnsureDict(key)`: يضمن قاموسًا عند
    /// المفتاح (موجودًا أو فارغًا جديدًا يستبدل غير القاموسي كما
    /// الأصل)؛ الوصول إليه بعدها بـ[`DictValue::find_dict_mut`].
    pub fn ensure_dict(&mut self, key: &str) {
        if self.find_dict(key).is_none() {
            self.set(key, PrefValue::Dict(DictValue::new()));
        }
    }
}

/// `base::Value` بقدر ما يميّزه هذا المكوّن: منطقي، نص، قائمة،
/// قاموس، أو غير ذلك (`is_dict`/`GetIfString` في الأصل).
#[derive(Debug, Clone, PartialEq)]
pub enum PrefValue {
    Boolean(bool),
    String(String),
    List(Vec<PrefValue>),
    Dict(DictValue),
    Other,
}

impl PrefValue {
    /// `base::Value::is_dict()`.
    pub fn is_dict(&self) -> bool {
        matches!(self, PrefValue::Dict(_))
    }

    /// `base::Value::GetDict()` — لا يُنادى في الأصل إلا بعد
    /// `is_dict()`.
    pub fn get_dict(&self) -> Option<&DictValue> {
        match self {
            PrefValue::Dict(dict) => Some(dict),
            _ => None,
        }
    }

    /// `base::Value::GetIfString()`.
    pub fn get_if_string(&self) -> Option<&String> {
        match self {
            PrefValue::String(value) => Some(value),
            _ => None,
        }
    }
}

impl From<&str> for PrefValue {
    fn from(value: &str) -> Self {
        PrefValue::String(value.to_string())
    }
}

impl From<String> for PrefValue {
    fn from(value: String) -> Self {
        PrefValue::String(value)
    }
}

impl From<DictValue> for PrefValue {
    fn from(value: DictValue) -> Self {
        PrefValue::Dict(value)
    }
}

/// حد ربط `PrefRegistrySimple`
/// (`components/prefs/pref_registry_simple.h`) بالطرق التي
/// يستعملها هذا المكوّن فقط، بأسماء الأصل.
pub trait PrefRegistrySimple {
    /// `RegisterBooleanPref(path, default_value)`.
    fn register_boolean_pref(&mut self, path: &str, default_value: bool);
    /// `RegisterListPref(path)` — افتراضيته قائمة فارغة.
    fn register_list_pref(&mut self, path: &str);
    /// `RegisterDictionaryPref(path, flags)` — افتراضيته قاموس
    /// فارغ؛ `syncable` يقابل `SYNCABLE_PREF`.
    fn register_dictionary_pref(&mut self, path: &str, syncable: bool);
}

/// حد ربط `PrefService` (`components/prefs/pref_service.h`) بالطرق
/// التي يستعملها هذا المكوّن فقط، بأسماء الأصل.
/// `scoped_dict_pref_update` يقابل `ScopedDictPrefUpdate`
/// (`components/prefs/scoped_user_pref_update.h`): تعديل القاموس في
/// مكانه ثم إشعار المراقبين عند الخروج من النطاق — الإشعار نفسه
/// ربط Chromium (EALIAS-03)، والمترجم هو التعديل.
pub trait PrefService {
    /// `GetBoolean(path)`.
    fn get_boolean(&self, path: &str) -> bool;
    /// `SetBoolean(path, value)`.
    fn set_boolean(&mut self, path: &str, value: bool);
    /// `GetDict(path)`.
    fn get_dict(&self, path: &str) -> DictValue;
    /// `SetDict(path, value)`.
    fn set_dict(&mut self, path: &str, value: DictValue);
    /// `GetList(path)`.
    fn get_list(&self, path: &str) -> Vec<PrefValue>;
    /// `SetList(path, value)`.
    fn set_list(&mut self, path: &str, value: Vec<PrefValue>);
    /// `ClearPref(path)`: يعود بالقيمة إلى افتراضية التسجيل.
    fn clear_pref(&mut self, path: &str);
    /// `ScopedDictPrefUpdate(service, path)` — تعديل القاموس ثم
    /// كتابته وإشعار المراقبين عند الخروج من النطاق.
    fn scoped_dict_pref_update(&mut self, path: &str) -> ScopedDictPrefUpdate<'_, Self>
    where
        Self: Sized;
}

/// `ScopedDictPrefUpdate` (`components/prefs/
/// scoped_user_pref_update.h`): يملك نسخة القاموس القابلة
/// للتعديل ويكتبها في الـpref عند الخروج من النطاق؛ إشعار
/// المراقبين ربط Chromium (EALIAS-03).
pub struct ScopedDictPrefUpdate<'a, P: PrefService> {
    pref_service: &'a mut P,
    path: String,
    dict: DictValue,
}

impl<'a, P: PrefService> ScopedDictPrefUpdate<'a, P> {
    pub fn new(pref_service: &'a mut P, path: &str) -> Self {
        let dict = pref_service.get_dict(path);
        Self {
            pref_service,
            path: path.to_string(),
            dict,
        }
    }

    /// `update.Get()` في الأصل.
    pub fn get_mut(&mut self) -> &mut DictValue {
        &mut self.dict
    }
}

impl<'a, P: PrefService> std::ops::Deref for ScopedDictPrefUpdate<'a, P> {
    type Target = DictValue;

    fn deref(&self) -> &DictValue {
        &self.dict
    }
}

impl<'a, P: PrefService> std::ops::DerefMut for ScopedDictPrefUpdate<'a, P> {
    fn deref_mut(&mut self) -> &mut DictValue {
        &mut self.dict
    }
}

impl<'a, P: PrefService> Drop for ScopedDictPrefUpdate<'a, P> {
    fn drop(&mut self) {
        let dict = std::mem::take(&mut self.dict);
        self.pref_service.set_dict(&self.path, dict);
    }
}

/// نظير `TestingPrefServiceSimple` بقدر اختبارات المكوّن: سجل
/// افتراضيات وقيم حالية في الذاكرة. قراءة pref غير مسجل ترجع
/// القيمة الصفرية لنوعه هنا؛ في Chromium ذلك خطأ برمجي يوقفه
/// `PrefService` نفسه، وهو خارج هذا المكوّن (EALIAS-03) فلا
/// نضيف إيقافًا من عندنا.
#[derive(Debug, Default)]
pub struct TestingPrefServiceSimple {
    defaults: BTreeMap<String, PrefValue>,
    values: BTreeMap<String, PrefValue>,
    /// ترتيب التسجيل كما حدث، لاختبارات ترتيب الأصل.
    pub registrations: Vec<(String, PrefValue, Option<bool>)>,
}

impl TestingPrefServiceSimple {
    pub fn new() -> Self {
        Self::default()
    }

    /// `registry()` في نظير الاختبار الأصلي: نفس الكائن يقوم بدور
    /// السجل عبر trait [`PrefRegistrySimple`].
    pub fn registry(&mut self) -> &mut Self {
        self
    }

    fn value_or_default(&self, path: &str) -> Option<&PrefValue> {
        self.values.get(path).or_else(|| self.defaults.get(path))
    }
}

impl PrefRegistrySimple for TestingPrefServiceSimple {
    fn register_boolean_pref(&mut self, path: &str, default_value: bool) {
        self.defaults
            .insert(path.to_string(), PrefValue::Boolean(default_value));
        self.registrations
            .push((path.to_string(), PrefValue::Boolean(default_value), None));
    }

    fn register_list_pref(&mut self, path: &str) {
        self.defaults
            .insert(path.to_string(), PrefValue::List(Vec::new()));
        self.registrations
            .push((path.to_string(), PrefValue::List(Vec::new()), None));
    }

    fn register_dictionary_pref(&mut self, path: &str, syncable: bool) {
        self.defaults
            .insert(path.to_string(), PrefValue::Dict(DictValue::new()));
        self.registrations.push((
            path.to_string(),
            PrefValue::Dict(DictValue::new()),
            Some(syncable),
        ));
    }
}

impl PrefService for TestingPrefServiceSimple {
    fn get_boolean(&self, path: &str) -> bool {
        match self.value_or_default(path) {
            Some(PrefValue::Boolean(value)) => *value,
            _ => false,
        }
    }

    fn set_boolean(&mut self, path: &str, value: bool) {
        self.values
            .insert(path.to_string(), PrefValue::Boolean(value));
    }

    fn get_dict(&self, path: &str) -> DictValue {
        match self.value_or_default(path) {
            Some(PrefValue::Dict(dict)) => dict.clone(),
            _ => DictValue::new(),
        }
    }

    fn set_dict(&mut self, path: &str, value: DictValue) {
        self.values.insert(path.to_string(), PrefValue::Dict(value));
    }

    fn get_list(&self, path: &str) -> Vec<PrefValue> {
        match self.value_or_default(path) {
            Some(PrefValue::List(list)) => list.clone(),
            _ => Vec::new(),
        }
    }

    fn set_list(&mut self, path: &str, value: Vec<PrefValue>) {
        self.values.insert(path.to_string(), PrefValue::List(value));
    }

    fn clear_pref(&mut self, path: &str) {
        self.values.remove(path);
    }

    fn scoped_dict_pref_update(&mut self, path: &str) -> ScopedDictPrefUpdate<'_, Self> {
        ScopedDictPrefUpdate::new(self, path)
    }
}

/// `base::Feature` بقدر ما تعلنه وحدات هذا المكوّن: الاسم كما
/// يولّده `BASE_FEATURE(kEmailAliases, …)` (حذف البادئة `k`)
/// والحالة الافتراضية.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BaseFeature {
    pub name: &'static str,
    pub enabled_by_default: bool,
}

/// حد ربط `base::FeatureList::IsEnabled(feature)`
/// (`base/feature_list.h`): قراءة التجاوزات من سطر الأوامر/
/// التجارب ربط إنتاجي (EALIAS-03).
pub trait FeatureList {
    fn is_enabled(&self, feature: BaseFeature) -> bool;
}

/// `brave_account::mojom::Service` بترتيب الأصل
/// (`brave_account.mojom`): لا قيم صريحة، و`kMaxValue` في الأصل
/// للتحقق من معالجة كل الخدمات.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum Service {
    /// `kAccounts`.
    Accounts = 0,
    /// `kEmailAliases`.
    EmailAliases = 1,
    /// `kPremium`.
    Premium = 2,
    /// `kSync`.
    Sync = 3,
}

impl Service {
    /// `kMaxValue = kSync` كما يولّده mojom للتحقق من معالجة كل
    /// الخدمات (تعليق الأصل).
    pub const MAX_VALUE: Self = Self::Sync;
}

/// `brave_account::mojom::LoggedOutState`: `verification` اختياري؛
/// تفاصيله خارج استعمال هذا المكوّن (لا يقرأه إلا فرع الخروج).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LoggedOutState {
    pub has_verification: bool,
}

/// `brave_account::mojom::LoggedInState`: `email` وحده ما يقرأه
/// هذا المكوّن؛ `verification` اختياري خارج استعماله.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LoggedInState {
    pub email: String,
    pub has_verification: bool,
}

/// `brave_account::mojom::AccountState` بفرعيه بترتيب الأصل:
/// `logged_out` ثم `logged_in`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AccountState {
    LoggedOut(LoggedOutState),
    LoggedIn(LoggedInState),
}

impl AccountState {
    /// `state->is_logged_in()`.
    pub fn is_logged_in(&self) -> bool {
        matches!(self, AccountState::LoggedIn(_))
    }

    /// `state->get_logged_in()` — لا يُنادى في الأصل إلا بعد
    /// `is_logged_in()`.
    pub fn get_logged_in(&self) -> Option<&LoggedInState> {
        match self {
            AccountState::LoggedIn(state) => Some(state),
            AccountState::LoggedOut(_) => None,
        }
    }
}

/// `brave_account::mojom::GetServiceTokenResult`
/// (`get_service_token.mojom`): `serviceToken`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GetServiceTokenResult {
    pub service_token: String,
}

/// `brave_account::mojom::GetServiceTokenClientErrorCode` بترتيب
/// الأصل.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum GetServiceTokenClientErrorCode {
    /// `kCalledInWrongState`.
    CalledInWrongState = 0,
    /// `kUnexpected`.
    Unexpected = 1,
    /// `kAuthenticationTokenDecryptionFailed`.
    AuthenticationTokenDecryptionFailed = 2,
    /// `kServiceTokenEncryptionFailed`.
    ServiceTokenEncryptionFailed = 3,
}

/// `brave_account::mojom::GetServiceTokenClientError`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GetServiceTokenClientError {
    pub error_code: GetServiceTokenClientErrorCode,
}

/// `brave_account::mojom::GetServiceTokenServerErrorCode` بقيم
/// الأصل الصريحة كلها (`get_service_token.mojom:26-40`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum GetServiceTokenServerErrorCode {
    /// `kInvalidResponse`.
    InvalidResponse = -1,
    /// `kNull`.
    Null = 0,
    /// `kUnknown`.
    Unknown = 1,
    /// `kEmailDomainNotSupported` (internal).
    EmailDomainNotSupported = 13006,
    /// `kIncorrectCredentials` (internal).
    IncorrectCredentials = 14004,
    /// `kInvalidTokenAudience` (internal).
    InvalidTokenAudience = 14007,
}

/// `brave_account::mojom::GetServiceTokenServerError`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GetServiceTokenServerError {
    pub net_error_or_http_status: i32,
    pub error_code: GetServiceTokenServerErrorCode,
}

/// `brave_account::mojom::GetServiceTokenError` بفرعيه بترتيب
/// الأصل: `client_error` ثم `server_error`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GetServiceTokenError {
    ClientError(GetServiceTokenClientError),
    ServerError(GetServiceTokenServerError),
}

/// نتيجة طلب التوكن كما في `TokenResult` بخدمة الأصل:
/// `base::expected<GetServiceTokenResultPtr, GetServiceTokenErrorPtr>`.
pub type TokenResult = Result<GetServiceTokenResult, GetServiceTokenError>;

/// حد ربط `WeeklyStorage`
/// (`components/time_period_storage/weekly_storage.h`) بالطريقتين
/// اللتين يستعملهما هذا المكوّن: `AddDelta` و`GetWeeklySum`
/// (سبعة أيام في الأصل). التخزين الفعلي في pref والتوقيت ربط
/// المكوّن المجاور (EALIAS-05).
pub trait WeeklyStorage {
    /// `AddDelta(delta)`.
    fn add_delta(&mut self, delta: u64);
    /// `GetWeeklySum()`.
    fn get_weekly_sum(&self) -> u64;
}

/// حد ربط تسجيل UMA: `UMA_HISTOGRAM_ENUMERATION(name, sample)` و
/// `base::UmaHistogramExactLinear(name, sample, boundary)`.
/// الإرسال إلى P3A/UMA خدمة ليست في سورس هذا المكوّن (EALIAS-05)؛
/// لا وجهة إرسال منسوخة هنا.
pub trait UmaHistogram {
    fn uma_histogram_enumeration(&mut self, name: &str, sample: i32);
    fn uma_histogram_exact_linear(&mut self, name: &str, sample: i32, boundary: i32);
}

/// نظير `base::HistogramTester` بقدر اختبارات المكوّن: يسجل
/// العينات بترتيبها ويعدّها كما `ExpectUniqueSample`/
/// `ExpectBucketCount`/`ExpectTotalCount`.
#[derive(Debug, Default)]
pub struct HistogramTester {
    samples: Vec<(String, i32)>,
}

impl HistogramTester {
    pub fn new() -> Self {
        Self::default()
    }

    /// `ExpectTotalCount(name, count)` بقدر العدد.
    pub fn get_total_count(&self, name: &str) -> usize {
        self.samples.iter().filter(|(n, _)| n == name).count()
    }

    /// `ExpectBucketCount(name, bucket, count)` بقدر العدد.
    pub fn get_bucket_count(&self, name: &str, bucket: i32) -> usize {
        self.samples
            .iter()
            .filter(|(n, sample)| n == name && *sample == bucket)
            .count()
    }

    /// كل عينات الاسم بترتيب تسجيلها.
    pub fn samples(&self, name: &str) -> Vec<i32> {
        self.samples
            .iter()
            .filter(|(n, _)| n == name)
            .map(|(_, sample)| *sample)
            .collect()
    }
}

impl UmaHistogram for HistogramTester {
    fn uma_histogram_enumeration(&mut self, name: &str, sample: i32) {
        self.samples.push((name.to_string(), sample));
    }

    fn uma_histogram_exact_linear(&mut self, name: &str, sample: i32, _boundary: i32) {
        self.samples.push((name.to_string(), sample));
    }
}

/// `endpoint_client::Response<SuccessBody, ErrorBody>`
/// (`components/endpoint_client/response.h`) بحقوله بترتيب الأصل:
/// `net_error` (افتراضيته `net::ERR_IO_PENDING`)، `status_code`،
/// `body` المفكوك JSON. فك الجسم نفسه (`Deserialize`) والشبكة
/// ربط `endpoint_client`/Chromium (EALIAS-02)؛ المترجم هنا شكل
/// الرد وقرارات المكوّن عليه.
#[derive(Debug, Clone, PartialEq)]
pub struct EndpointResponse<SuccessBody, ErrorBody> {
    pub net_error: i32,
    pub status_code: Option<i32>,
    pub body: Option<Result<SuccessBody, ErrorBody>>,
}

impl<SuccessBody, ErrorBody> EndpointResponse<SuccessBody, ErrorBody> {
    /// رد بجسم مفكوك كما يصل `On*Response` في الأصل.
    pub fn with_body(body: Option<Result<SuccessBody, ErrorBody>>) -> Self {
        Self {
            net_error: NET_ERR_IO_PENDING,
            status_code: None,
            body,
        }
    }
}

/// `net::ERR_IO_PENDING` من `net/base/net_errors.h`.
pub const NET_ERR_IO_PENDING: i32 = -1;

/// `brave_domains::ServicesEnvironment` بترتيب الأصل
/// (`service_domains.h`): `DEV, STAGING, PROD`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum ServicesEnvironment {
    Dev = 0,
    Staging = 1,
    Prod = 2,
}

/// حد ربط `brave_domains::GetServicesOrigin(prefix, env)`:
/// النطاق الفعلي من buildflags الخدمات ومتغيرات البيئة في الأصل،
/// وسيرفر الأسماء المستعارة على نطاق Brave يحتاج مقابلًا عندنا
/// (EALIAS-02). النطاقات الحرفية في وثائق الأصل كما هي في
/// [`crate::email_aliases_api`].
pub trait BraveDomains {
    /// `GetServicesOrigin(prefix, env)` يعيد origin نصيًا هنا بقدر
    /// ما يبني `MakeBraveServiceURL` الرابط.
    fn get_services_origin(&self, prefix: &str, env: ServicesEnvironment) -> String;
}

/// `IDS_EMAIL_ALIASES_SERVICE_ERROR_NO_RESPONSE_BODY` بنصه
/// الإنجليزي المصدر من `email_aliases_strings.grdp`.
pub const IDS_EMAIL_ALIASES_SERVICE_ERROR_NO_RESPONSE_BODY: &str =
    "No response from Email Aliases service";

/// `IDS_EMAIL_ALIASES_SERVICE_ERROR_INVALID_RESPONSE_BODY`.
pub const IDS_EMAIL_ALIASES_SERVICE_ERROR_INVALID_RESPONSE_BODY: &str =
    "Invalid response from Email Aliases service";

/// `IDS_EMAIL_ALIASES_SERVICE_REPORTED_ERROR` بقالبها؛ `$1` موضع
/// رسالة خطأ السيرفر كما في الأصل.
pub const IDS_EMAIL_ALIASES_SERVICE_REPORTED_ERROR: &str = "Email Aliases service error: $1";

/// `IDS_SETTINGS_EMAIL_ALIASES_INFO_ERROR_MESSAGE`.
pub const IDS_SETTINGS_EMAIL_ALIASES_INFO_ERROR_MESSAGE: &str =
    "Error retrieving email aliases from our servers. Please check your internet connection.";

/// `l10n_util::GetStringFUTF8(IDS_EMAIL_ALIASES_SERVICE_REPORTED_ERROR,
/// UTF8ToUTF16(error.message))` بقدر استبدال `$1`.
pub fn format_reported_error(error_message: &str) -> String {
    IDS_EMAIL_ALIASES_SERVICE_REPORTED_ERROR.replacen("$1", error_message, 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// من عندنا (مراجعة 9): قيم enums الحدود حرفيًا من أصولها
    /// المجاورة، بما فيها قيم خادم التوكن الصريحة كلها.
    #[test]
    fn bound_enum_values_match_originals() {
        assert_eq!(Service::Accounts as i32, 0);
        assert_eq!(Service::EmailAliases as i32, 1);
        assert_eq!(Service::Premium as i32, 2);
        assert_eq!(Service::Sync as i32, 3);
        assert_eq!(Service::MAX_VALUE, Service::Sync);
        assert_eq!(GetServiceTokenClientErrorCode::CalledInWrongState as i32, 0);
        assert_eq!(GetServiceTokenClientErrorCode::Unexpected as i32, 1);
        assert_eq!(
            GetServiceTokenClientErrorCode::AuthenticationTokenDecryptionFailed as i32,
            2
        );
        assert_eq!(
            GetServiceTokenClientErrorCode::ServiceTokenEncryptionFailed as i32,
            3
        );
        assert_eq!(GetServiceTokenServerErrorCode::InvalidResponse as i32, -1);
        assert_eq!(GetServiceTokenServerErrorCode::Null as i32, 0);
        assert_eq!(GetServiceTokenServerErrorCode::Unknown as i32, 1);
        assert_eq!(
            GetServiceTokenServerErrorCode::EmailDomainNotSupported as i32,
            13006
        );
        assert_eq!(
            GetServiceTokenServerErrorCode::IncorrectCredentials as i32,
            14004
        );
        assert_eq!(
            GetServiceTokenServerErrorCode::InvalidTokenAudience as i32,
            14007
        );
        assert_eq!(ServicesEnvironment::Dev as i32, 0);
        assert_eq!(ServicesEnvironment::Staging as i32, 1);
        assert_eq!(ServicesEnvironment::Prod as i32, 2);
        assert_eq!(NET_ERR_IO_PENDING, -1);
    }

    /// من عندنا (مراجعة 9): نصوص l10n الأربعة حرفيًا من
    /// `email_aliases_strings.grdp` واستبدال `$1` في قالب الخطأ.
    #[test]
    fn l10n_source_strings_match_grdp() {
        assert_eq!(
            IDS_EMAIL_ALIASES_SERVICE_ERROR_NO_RESPONSE_BODY,
            "No response from Email Aliases service"
        );
        assert_eq!(
            IDS_EMAIL_ALIASES_SERVICE_ERROR_INVALID_RESPONSE_BODY,
            "Invalid response from Email Aliases service"
        );
        assert_eq!(
            IDS_EMAIL_ALIASES_SERVICE_REPORTED_ERROR,
            "Email Aliases service error: $1"
        );
        assert_eq!(
            IDS_SETTINGS_EMAIL_ALIASES_INFO_ERROR_MESSAGE,
            "Error retrieving email aliases from our servers. Please check your internet connection."
        );
        assert_eq!(
            format_reported_error("backend_error"),
            "Email Aliases service error: backend_error"
        );
    }
}
