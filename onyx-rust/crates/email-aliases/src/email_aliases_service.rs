// Copyright (c) 2025 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! خدمة مكوّن email_aliases — ترجمة حرفية إلى Rust من brave-core
//! (MPL 2.0)، commit `94b90e57081f23ad4fed2e803cd5f06a5708a85b`
//! (1.104.1)، الملفات:
//! - `components/email_aliases/email_aliases_service.h`
//! - `components/email_aliases/email_aliases_service.cc`
//! - `components/email_aliases/email_aliases_service_unittest.cc`
//!   (حالاته منعكسة أسفل الملف بنفس البيانات والترتيب قدر ما
//!   تسمح حدود الربط)
//!
//! The EmailAliasesService is responsible for managing the email
//! aliases for a user. It is used to request authentication,
//! generate aliases, update aliases, and delete aliases. Sign-in
//! state is observed via brave_account::mojom::Authentication. The
//! service is designed to be used in a multi-profile environment,
//! where each profile has its own EmailAliasesService instance. The
//! service is used by the EmailAliases UI to respond to user
//! actions. (تعليق الأصل حرفيًا.)
//!
//! حدود الربط (عيوب EALIAS-02..06 في
//! `docs/WAVE12-EMAIL-ALIASES-AR.md`): نقل mojo والـreceivers/
//! observers، و`endpoint_client::Client::Send` والشبكة وفك JSON،
//! و`SharedURLLoaderFactory`، و`KeyedService`، وطلب التوكن من
//! خدمة الحساب، وقيمة `BUILDFLAG(BRAVE_SERVICES_KEY)`. المترجم
//! هنا قرارات كل طريقة بترتيب فروع الأصل: ما يخرج طلبًا يوصف
//! بـ[`EndpointRequest`] (endpoint وترويسات وجسم ووسم حركة)، وما
//! يصل ردًا يعالج كما الأصل. سيرفر الأسماء المستعارة على نطاق
//! Brave يحتاج مقابلًا عندنا؛ النطاقات والمسارات حرفية.
//! مواضع `CHECK` الستة في هذا الملف (خمسة في المكوّن وسادس
//! `CHECK(!bearer_token.empty())` في
//! `endpoint_client::SetBearerToken` على مسار `MakeRequest`
//! المترجم هنا) إيقاف فوري كما الأصل (بندا 19/20)
//! ومختبرة `should_panic`؛ أخطاء السيرفر/التوكن/الرد العادية كما
//! الأصل بلا إيقاف.

use crate::bounds::{
    format_reported_error, PrefRegistrySimple, PrefService, PrefValue, TokenResult, UmaHistogram,
    WeeklyStorage, IDS_EMAIL_ALIASES_SERVICE_ERROR_INVALID_RESPONSE_BODY,
    IDS_EMAIL_ALIASES_SERVICE_ERROR_NO_RESPONSE_BODY,
    IDS_SETTINGS_EMAIL_ALIASES_INFO_ERROR_MESSAGE,
};
use crate::email_aliases_api::{
    AliasEditedResponse, AliasListResponse, DeleteAliasRequest, GenerateAliasResponse,
    UpdateAliasRequest,
};
use crate::email_aliases_endpoints::{self, BraveEndpoint, Method, Response};
use crate::email_aliases_metrics::EmailAliasesMetrics;
use crate::email_aliases_mojom::{
    Alias, AliasUpdateData, AliasesAccountUpdate, AliasesUpdate, EmailAliasesServiceObserver,
    K_DEFAULT_MAX_ALIASES,
};
use crate::email_aliases_notes::EmailAliasesNotes;
use crate::pref_names;

/// اسم `kTrafficAnnotation` في
/// `net::DefineNetworkTrafficAnnotation("brave_email_aliases_service",
/// ...)` من `email_aliases_service.cc`.
pub const TRAFFIC_ANNOTATION_NAME: &str = "brave_email_aliases_service";

/// نص `kTrafficAnnotation` الخام حرفيًا كما في الأصل (سلسلة
/// `R"(...)"` بأسطرها ومسافاتها).
pub const TRAFFIC_ANNOTATION: &str = r#"
      semantics {
        sender: "Email Aliases Service"
        description:
          "Call to Email Aliases Service API"
        trigger:
          "When the user communicates with Email Aliases"
        destination: BRAVE_OWNED_SERVICE
      }
      policy {
        cookies_allowed: YES
    }"#;

/// `kBraveServicesKeyHeader` من
/// `components/constants/network_constants.h`.
pub const BRAVE_SERVICES_KEY_HEADER: &str = "BraveServiceKey";

/// طلب endpoint كما يبنيه `MakeRequest` في الأصل: الـendpoint،
/// ووسم حركة الشبكة، والترويسات بترتيب ضبطها (Bearer ثم مفتاح
/// الخدمات)، والجسم. الإرسال نفسه حد `endpoint_client` (EALIAS-02).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EndpointRequest<Body> {
    pub prefix: &'static str,
    pub path: &'static str,
    pub method: Method,
    pub network_traffic_annotation_tag: &'static str,
    pub headers: Vec<(String, String)>,
    pub body: Body,
}

/// قرار `RefreshAliases`: إما لا مراقبين فيرجع فورًا، أو يطلب
/// التوكن ثم `RefreshAliasesWithToken`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RefreshDecision {
    NoObservers,
    RequestToken,
}

/// قرار `UpdateAlias` قبل التوكن.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpdateAliasDecision {
    /// Nothing to update, just return success. (تعليق الأصل)
    NothingToUpdate,
    RequestToken,
}

/// نتيجة `UpdateAliasWithToken` بقرارات الأصل: طلب تحديث الحالة
/// إن وجد، وهل ينعش القائمة، وهل يرد نجاحًا فورًا (الرد انتقل
/// لمعالج الرد إن وجد طلب، فلا رد فوري كما الأصل)، أو خطأ التوكن.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateWithTokenOutcome {
    pub request: Option<EndpointRequest<UpdateAliasRequest>>,
    pub refresh: Option<RefreshDecision>,
    pub immediate_success: bool,
    pub error: Option<String>,
}

/// جسم رد له حقل `message` كما يشترط قالب
/// `HandleEmailAliasesResponse` في الأصل.
pub trait ResponseMessage {
    fn message(&self) -> &str;
}

impl ResponseMessage for GenerateAliasResponse {
    fn message(&self) -> &str {
        &self.message
    }
}

impl ResponseMessage for AliasEditedResponse {
    fn message(&self) -> &str {
        &self.message
    }
}

/// `HandleEmailAliasesResponse(response, expected_message)` بفروع
/// الأصل وترتيبها: بلا جسم خطأ «لا رد»، وجسم خطأ يلف برسالة
/// السيرفر، ونجاح برسالة غير متوقعة خطأ «رد غير صالح»، وإلا
/// النجاح نفسه.
pub fn handle_email_aliases_response<SuccessBody: ResponseMessage>(
    response: Response<SuccessBody>,
    expected_message: &str,
) -> Result<SuccessBody, String> {
    let Some(body) = response.body else {
        return Err(IDS_EMAIL_ALIASES_SERVICE_ERROR_NO_RESPONSE_BODY.to_string());
    };
    match body {
        Err(error) => Err(format_reported_error(&error.message)),
        Ok(success) => {
            if !expected_message.is_empty() && success.message() != expected_message {
                return Err(IDS_EMAIL_ALIASES_SERVICE_ERROR_INVALID_RESPONSE_BODY.to_string());
            }
            Ok(success)
        }
    }
}

/// `class EmailAliasesService` بحقولها بقدر الترجمة: الـprefs،
/// والمقاييس، وبريد المصادقة وحضورها، والمراقبون، وحضور تسجيل
/// الخدمة التابعة والـreceivers. الـhistogram يمر مع الخدمة لأن
/// المقاييس في الأصل تسجل عبر UMA العام.
pub struct EmailAliasesService<P: PrefService, H: UmaHistogram, W: WeeklyStorage> {
    pref_service: P,
    histogram: H,
    metrics: EmailAliasesMetrics<W>,
    auth_email: String,
    auth_present: bool,
    observers: Vec<Box<dyn EmailAliasesServiceObserver>>,
    dependent_service_registration_present: bool,
    receivers_present: bool,
    brave_services_key: String,
}

impl<P: PrefService, H: UmaHistogram, W: WeeklyStorage> EmailAliasesService<P, H, W> {
    /// المنشئ بترتيب الأصل: تهيئة الأعضاء (ومنها `metrics_` التي
    /// تطلق `ReportAllMetrics`) ثم `CHECK` الـfeature ثم
    /// `CHECK(brave_account_auth)` ثم
    /// `CHECK(dependent_service_registrar)` ثم
    /// `CHECK(url_loader_factory_)`، ثم إنشاء `auth_` وتسجيل
    /// الخدمة التابعة `Service::kEmailAliases`.
    /// الاستحالة الموثقة: الخدمة لا تنشأ في الأصل إلا والـfeature
    /// مفعلة والـremotes مربوطة ومصنع التحميل موجود؛ غياب أيٍّ
    /// خطأ برمجي في الإنشاء لا حالة تشغيل، فالإيقاف كما الأصل
    /// (بندا 19/20). حضور المدخلات يمرر منطقيًا لأن نقل mojo
    /// ومصنع الشبكة حدا ربط (EALIAS-02/EALIAS-03)، وقيمة مفتاح
    /// الخدمات حد buildflag.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        feature_enabled: bool,
        brave_account_auth_present: bool,
        dependent_service_registrar_present: bool,
        url_loader_factory_present: bool,
        mut pref_service: P,
        mut histogram: H,
        clipboard_copy_storage: W,
        brave_services_key: String,
    ) -> Self {
        let metrics =
            EmailAliasesMetrics::new(&pref_service, &mut histogram, clipboard_copy_storage);
        assert!(
            feature_enabled,
            "CHECK(base::FeatureList::IsEnabled(kEmailAliases))"
        );
        assert!(brave_account_auth_present, "CHECK(brave_account_auth)");
        assert!(
            dependent_service_registrar_present,
            "CHECK(dependent_service_registrar)"
        );
        assert!(url_loader_factory_present, "CHECK(url_loader_factory_)");
        let _ = &mut pref_service;
        Self {
            pref_service,
            histogram,
            metrics,
            auth_email: String::new(),
            auth_present: true,
            observers: Vec::new(),
            dependent_service_registration_present: true,
            receivers_present: false,
            brave_services_key,
        }
    }

    /// `RegisterProfilePrefs(registry)` بترتيب الأصل وافتراضياته،
    /// وختمه بتسجيل المقاييس ثم الملاحظات.
    pub fn register_profile_prefs(registry: &mut dyn PrefRegistrySimple) {
        registry.register_boolean_pref(pref_names::EMAIL_ALIASES_ENABLED, true);
        registry.register_boolean_pref(pref_names::PROMO_SHOWN, false);
        registry.register_boolean_pref(
            pref_names::EMAIL_ALIASES_NEW_ALIAS_AUTOFILL_SUGGESTION_ENABLED,
            true,
        );
        registry.register_list_pref(pref_names::CACHED_ALIASES);
        EmailAliasesMetrics::<W>::register_profile_prefs(registry);
        EmailAliasesNotes::<P>::register_profile_prefs(registry);
    }

    /// `Shutdown()` بترتيب الأصل: إعادة ضبط تسجيل الخدمة التابعة،
    /// ومسح الـreceivers، ومسح المراقبين.
    pub fn shutdown(&mut self) {
        self.dependent_service_registration_present = false;
        self.receivers_present = false;
        self.observers.clear();
    }

    /// `BindInterface(receiver)`: إضافة receiver؛ نقله حد mojo.
    pub fn bind_interface(&mut self) {
        self.receivers_present = true;
    }

    /// `metrics()` في الأصل.
    pub fn metrics(&mut self) -> &mut EmailAliasesMetrics<W> {
        &mut self.metrics
    }

    /// وصول للـprefs والـhistogram لاختبارات الانعكاس وربط
    /// المقاييس؛ في الأصل ملكيتهما للبروفايل وUMA العام.
    pub fn pref_service(&self) -> &P {
        &self.pref_service
    }

    pub fn pref_service_mut(&mut self) -> &mut P {
        &mut self.pref_service
    }

    pub fn histogram(&self) -> &H {
        &self.histogram
    }

    pub fn histogram_mut(&mut self) -> &mut H {
        &mut self.histogram
    }

    /// `ShouldShowPromo()`: `!GetBoolean(kPromoShown)`.
    pub fn should_show_promo(&self) -> bool {
        !self.pref_service.get_boolean(pref_names::PROMO_SHOWN)
    }

    /// `MarkPromoShown()`: `SetBoolean(kPromoShown, true)`.
    pub fn mark_promo_shown(&mut self) {
        self.pref_service.set_boolean(pref_names::PROMO_SHOWN, true);
    }

    /// `GetAuthEmail()`: `auth_->GetAuthEmail()`.
    pub fn get_auth_email(&self) -> &str {
        &self.auth_email
    }

    /// `IsAuthenticated()`: `auth_->IsAuthenticated()`.
    pub fn is_authenticated(&self) -> bool {
        !self.auth_email.is_empty()
    }

    /// `GetCachedAliases()` بفروع الأصل: كل قيمة نصية في pref
    /// القائمة اسم مع ملاحظته، وغير النصية تتخطى.
    pub fn get_cached_aliases(&mut self) -> Vec<Alias> {
        let auth_email = self.auth_email.clone();
        let cached = self.pref_service.get_list(pref_names::CACHED_ALIASES);
        let notes = EmailAliasesNotes::new(&mut self.pref_service, &auth_email);
        let mut aliases = Vec::new();
        for value in &cached {
            let Some(email) = value.get_if_string() else {
                continue;
            };
            aliases.push(Alias {
                email: email.clone(),
                note: notes.get_note(email),
                domains: None,
            });
        }
        aliases
    }

    /// `OnAuthChanged()` بفروع الأصل: غير مصادق يمسح الأسماء
    /// المخزنة، ومصادق والـpromo لم تظهر يعلّمها ظاهرة، ثم
    /// `RefreshAliases()` في الحالين. بريد المصادقة الجديد يصل
    /// من `EmailAliasesAuth::OnAccountStateChanged`.
    pub fn on_auth_changed(&mut self, auth_email: &str) -> RefreshDecision {
        self.auth_email = auth_email.to_string();
        if !self.is_authenticated() {
            self.pref_service.clear_pref(pref_names::CACHED_ALIASES);
        } else if self.should_show_promo() {
            self.mark_promo_shown();
        }
        self.refresh_aliases()
    }

    /// `AddObserver(observer)`: إضافة المراقب ثم `RefreshAliases()`.
    pub fn add_observer(
        &mut self,
        observer: Box<dyn EmailAliasesServiceObserver>,
    ) -> RefreshDecision {
        self.observers.push(observer);
        self.refresh_aliases()
    }

    /// `RefreshAliases()`: `CHECK(auth_)` ثم بلا مراقبين رجوع
    /// فوري، وإلا طلب التوكن. الاستحالة الموثقة: `auth_` ينشأ في
    /// المنشئ ولا يزال أبدًا في الأصل.
    pub fn refresh_aliases(&self) -> RefreshDecision {
        assert!(self.auth_present, "CHECK(auth_)");
        if self.observers.is_empty() {
            return RefreshDecision::NoObservers;
        }
        RefreshDecision::RequestToken
    }

    /// `MakeRequest<WithHeaders<Endpoint::Request>>(bearer_token)`
    /// بترتيب الأصل: وسم الحركة، ثم `SetBearerToken`، ثم ترويسة
    /// `kBraveServicesKeyHeader` بقيمة `BUILDFLAG(BRAVE_SERVICES_KEY)`.
    /// `SetBearerToken` في `components/endpoint_client/with_headers.cc:15`
    /// يبدأ بـ`CHECK(!bearer_token.empty())`؛ الاستحالة الموثقة:
    /// التوكن يأتي من خدمة الحساب نتيجة نجاح، وفراغه خطأ برمجي/
    /// خدمة لا حالة تشغيل يعالجها الأصل، فالإيقاف الفوري كما
    /// الأصل (بندا 19/20) لا ترويسة `Bearer ` فارغة.
    fn make_request<Body, SuccessBody>(
        &self,
        endpoint: BraveEndpoint<Body, SuccessBody>,
        bearer_token: &str,
        body: Body,
    ) -> EndpointRequest<Body> {
        assert!(!bearer_token.is_empty(), "CHECK(!bearer_token.empty())");
        EndpointRequest {
            prefix: endpoint.prefix,
            path: endpoint.path,
            method: endpoint.method,
            network_traffic_annotation_tag: TRAFFIC_ANNOTATION,
            headers: vec![
                (
                    "Authorization".to_string(),
                    format!("Bearer {bearer_token}"),
                ),
                (
                    BRAVE_SERVICES_KEY_HEADER.to_string(),
                    self.brave_services_key.clone(),
                ),
            ],
            body,
        }
    }

    /// `RefreshAliasesWithToken(token)` بفرعي الأصل: توكن فيبنى
    /// طلب `AliasList` للإرسال، وخطأ توكن فيشعر المراقبون بخطأ
    /// `IDS_SETTINGS_EMAIL_ALIASES_INFO_ERROR_MESSAGE`.
    pub fn refresh_aliases_with_token(
        &mut self,
        token: TokenResult,
    ) -> Option<EndpointRequest<()>> {
        match token {
            Ok(token) => Some(self.make_request(
                email_aliases_endpoints::ALIAS_LIST,
                &token.service_token,
                (),
            )),
            Err(_) => {
                self.notify_observers_aliases_updated(AliasesUpdate::Error(
                    IDS_SETTINGS_EMAIL_ALIASES_INFO_ERROR_MESSAGE.to_string(),
                ));
                None
            }
        }
    }

    /// `GenerateAliasWithToken(callback, token)` بفرعي الأصل:
    /// توكن فيبنى طلب `GenerateAlias`، وخطأ فيرد
    /// `IDS_EMAIL_ALIASES_SERVICE_ERROR_NO_RESPONSE_BODY`.
    pub fn generate_alias_with_token(
        &self,
        token: TokenResult,
    ) -> Result<EndpointRequest<()>, String> {
        match token {
            Ok(token) => Ok(self.make_request(
                email_aliases_endpoints::GENERATE_ALIAS,
                &token.service_token,
                (),
            )),
            Err(_) => Err(IDS_EMAIL_ALIASES_SERVICE_ERROR_NO_RESPONSE_BODY.to_string()),
        }
    }

    /// `OnGenerateAliasResponse(callback, response)`:
    /// `HandleEmailAliasesResponse(response, "created")` ثم الاسم
    /// أو الخطأ، والنجاح يبلغ حضور اسم `true` قبل الرد.
    pub fn on_generate_alias_response(
        &mut self,
        response: Response<GenerateAliasResponse>,
    ) -> Result<String, String> {
        let parsed = handle_email_aliases_response(response, "created");
        let result = parsed.map(|success| success.alias);
        if result.is_ok() {
            self.metrics.report_email_alias_presence(
                &mut self.pref_service,
                &mut self.histogram,
                true,
            );
        }
        result
    }

    /// `UpdateAlias(alias_email, update_data, callback)` قبل
    /// التوكن: لا حقل حاضرًا فيرد نجاحًا فورًا، وإلا يطلب التوكن.
    /// لف الرد بـ`WrapCallbackWithDefaultInvokeIfNotRun` وافتراضيته
    /// نجاح `std::monostate` حد mojo (EALIAS-03).
    pub fn update_alias(&self, update_data: &AliasUpdateData) -> UpdateAliasDecision {
        if update_data.active.is_none()
            && update_data.note.is_none()
            && update_data.domains.is_none()
        {
            // Nothing to update, just return success.
            return UpdateAliasDecision::NothingToUpdate;
        }
        UpdateAliasDecision::RequestToken
    }

    /// `UpdateAliasWithToken(alias_email, update_data, callback,
    /// token)` بترتيب الأصل حرفيًا: خطأ توكن يرد «لا رد»؛ ونجاحه:
    /// حقل `active` يبني طلب `UpdateAlias` بحالة
    /// `"active"`/`"inactive"` ويوقف الإنعاش الفوري (يحدث في
    /// الرد)، وحقل `note` يكتب الملاحظة محليًا، و`domains` لا
    /// معالجة له في الأصل غير الإنعاش والرد، ثم الإنعاش إن بقي،
    /// ثم الرد الفوري إن لم ينتقل لمعالج الرد.
    pub fn update_alias_with_token(
        &mut self,
        alias_email: &str,
        update_data: &AliasUpdateData,
        token: TokenResult,
    ) -> UpdateWithTokenOutcome {
        let token = match token {
            Ok(token) => token,
            Err(_) => {
                return UpdateWithTokenOutcome {
                    request: None,
                    refresh: None,
                    immediate_success: false,
                    error: Some(IDS_EMAIL_ALIASES_SERVICE_ERROR_NO_RESPONSE_BODY.to_string()),
                };
            }
        };
        let mut refresh_aliases = true;
        let mut request = None;
        if let Some(active) = update_data.active {
            let body = UpdateAliasRequest {
                alias: alias_email.to_string(),
                status: if active { "active" } else { "inactive" }.to_string(),
            };
            request = Some(self.make_request(
                email_aliases_endpoints::UPDATE_ALIAS,
                &token.service_token,
                body,
            ));
            refresh_aliases = false; // will be updated in response.
        }
        if let Some(note) = &update_data.note {
            let auth_email = self.auth_email.clone();
            let mut notes = EmailAliasesNotes::new(&mut self.pref_service, &auth_email);
            notes.update_note(alias_email, note);
        }
        let refresh = if refresh_aliases {
            Some(self.refresh_aliases())
        } else {
            None
        };
        UpdateWithTokenOutcome {
            immediate_success: request.is_none(),
            request,
            refresh,
            error: None,
        }
    }

    /// `DeleteAliasWithToken(alias_email, callback, token)` بترتيب
    /// الأصل: خطأ توكن يرد «لا رد»؛ ونجاحه يبني طلب `DeleteAlias`
    /// ويحذف الملاحظة محليًا فورًا قبل وصول الرد.
    pub fn delete_alias_with_token(
        &mut self,
        alias_email: &str,
        token: TokenResult,
    ) -> Result<EndpointRequest<DeleteAliasRequest>, String> {
        let token = match token {
            Ok(token) => token,
            Err(_) => {
                return Err(IDS_EMAIL_ALIASES_SERVICE_ERROR_NO_RESPONSE_BODY.to_string());
            }
        };
        let request = self.make_request(
            email_aliases_endpoints::DELETE_ALIAS,
            &token.service_token,
            DeleteAliasRequest {
                alias: alias_email.to_string(),
            },
        );
        let auth_email = self.auth_email.clone();
        let mut notes = EmailAliasesNotes::new(&mut self.pref_service, &auth_email);
        notes.remove_note(alias_email);
        Ok(request)
    }

    /// `OnEditAliasResponse(callback, update_expected, response)`:
    /// الرسالة المتوقعة `"updated"` أو `"deleted"`، والنجاح ينعش
    /// القائمة قبل الرد.
    pub fn on_edit_alias_response(
        &mut self,
        update_expected: bool,
        response: Response<AliasEditedResponse>,
    ) -> (Result<(), String>, Option<RefreshDecision>) {
        let parsed = handle_email_aliases_response(
            response,
            if update_expected {
                "updated"
            } else {
                "deleted"
            },
        );
        let result = parsed.map(|_| ());
        let refresh = if result.is_ok() {
            Some(self.refresh_aliases())
        } else {
            None
        };
        (result, refresh)
    }

    /// `OnRefreshAliasesResponse(response)` بفروع الأصل وترتيبها:
    /// بلا جسم إشعار خطأ المعلومات، وجسم خطأ إشعار خطأ السيرفر
    /// الملفوف، ونجاح: حد أقصى موجب أو `kDefaultMaxAliases`
    /// وإشعار الحساب، وحذف ملاحظات المحذوفين، وبناء الأسماء
    /// بملاحظاتها وقائمة التخزين، وضبط pref التخزين، وإبلاغ
    /// الحضور، وإشعار المراقبين بالأسماء.
    pub fn on_refresh_aliases_response(&mut self, response: Response<AliasListResponse>) {
        let Some(body) = response.body else {
            self.notify_observers_aliases_updated(AliasesUpdate::Error(
                IDS_SETTINGS_EMAIL_ALIASES_INFO_ERROR_MESSAGE.to_string(),
            ));
            return;
        };
        let success = match body {
            Ok(success) => success,
            Err(error) => {
                self.notify_observers_aliases_updated(AliasesUpdate::Error(format_reported_error(
                    &error.message,
                )));
                return;
            }
        };

        let max_aliases_count: u32 = if success.info.max_aliases_count > 0 {
            success.info.max_aliases_count as u32
        } else {
            K_DEFAULT_MAX_ALIASES as u32
        };
        self.notify_observers_aliases_account_updated(AliasesAccountUpdate { max_aliases_count });

        let auth_email = self.auth_email.clone();
        let mut notes = EmailAliasesNotes::new(&mut self.pref_service, &auth_email);
        notes.remove_notes_for_deleted_aliases(&success.result);

        let mut aliases = Vec::new();
        let mut cached_aliases = Vec::new();
        for entry in &success.result {
            aliases.push(Alias {
                email: entry.alias.clone(),
                note: notes.get_note(&entry.alias),
                domains: None,
            });
            cached_aliases.push(PrefValue::String(entry.alias.clone()));
        }

        self.pref_service
            .set_list(pref_names::CACHED_ALIASES, cached_aliases);

        let is_present = !aliases.is_empty();
        self.metrics.report_email_alias_presence(
            &mut self.pref_service,
            &mut self.histogram,
            is_present,
        );
        self.notify_observers_aliases_updated(AliasesUpdate::Aliases(aliases));
    }

    /// `NotifyObserversAliasesUpdated(observers, update)`: نسخة
    /// لكل مراقب بترتيب الإضافة.
    fn notify_observers_aliases_updated(&mut self, update: AliasesUpdate) {
        for observer in &mut self.observers {
            observer.on_aliases_updated(update.clone());
        }
    }

    /// `NotifyObserversAliasesAccountUpdated(observers, update)`.
    fn notify_observers_aliases_account_updated(&mut self, update: AliasesAccountUpdate) {
        for observer in &mut self.observers {
            observer.on_aliases_account_updated(update);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bounds::{
        GetServiceTokenClientError, GetServiceTokenClientErrorCode, GetServiceTokenError,
        GetServiceTokenResult, HistogramTester, TestingPrefServiceSimple,
    };
    use crate::email_aliases_api::{AliasListEntry, AliasesAccountInfo, ErrorMessage};
    use std::cell::RefCell;
    use std::rc::Rc;

    #[derive(Default)]
    struct FakeWeeklyStorage {
        sum: u64,
    }

    impl WeeklyStorage for FakeWeeklyStorage {
        fn add_delta(&mut self, delta: u64) {
            self.sum += delta;
        }
        fn get_weekly_sum(&self) -> u64 {
            self.sum
        }
    }

    type TestService =
        EmailAliasesService<TestingPrefServiceSimple, HistogramTester, FakeWeeklyStorage>;

    /// نظير `AliasObserver` في اختبار الأصل.
    #[derive(Default)]
    struct AliasObserverState {
        alias_updates: usize,
        last_update: Option<AliasesUpdate>,
        last_account_update: Option<AliasesAccountUpdate>,
    }

    struct AliasObserver {
        state: Rc<RefCell<AliasObserverState>>,
    }

    impl EmailAliasesServiceObserver for AliasObserver {
        fn on_aliases_updated(&mut self, update: AliasesUpdate) {
            let mut state = self.state.borrow_mut();
            state.alias_updates += 1;
            state.last_update = Some(update);
        }

        fn on_aliases_account_updated(&mut self, update: AliasesAccountUpdate) {
            self.state.borrow_mut().last_account_update = Some(update);
        }
    }

    impl AliasObserverState {
        fn reset_for_testing(&mut self) {
            self.alias_updates = 0;
            self.last_update = None;
            self.last_account_update = None;
        }
    }

    fn ok_token() -> TokenResult {
        Ok(GetServiceTokenResult {
            service_token: "email-aliases-token".to_string(),
        })
    }

    fn err_token() -> TokenResult {
        Err(GetServiceTokenError::ClientError(
            GetServiceTokenClientError {
                error_code: GetServiceTokenClientErrorCode::Unexpected,
            },
        ))
    }

    /// `MakeRefreshBody(aliases, max_aliases_count)` بقيم الأصل:
    /// كل اسم ببريد `test@login.com` وحالة `active` وتاريخ
    /// `2025-01-01T00:00:00Z` و`last_used` فارغ.
    fn make_refresh_body(aliases: &[&str], max_aliases_count: i64) -> AliasListResponse {
        AliasListResponse {
            info: AliasesAccountInfo { max_aliases_count },
            result: aliases
                .iter()
                .map(|alias| AliasListEntry {
                    email: "test@login.com".to_string(),
                    alias: alias.to_string(),
                    created_at: "2025-01-01T00:00:00Z".to_string(),
                    last_used: String::new(),
                    status: "active".to_string(),
                })
                .collect(),
        }
    }

    /// نظير `EmailAliasesAPITest::SetUp`: تسجيل prefs، وإنشاء
    /// الخدمة، وتسجيل الدخول بـ`test@login.com`، وإضافة المراقب،
    /// ورد تحديث افتراضي فارغ (`max_aliases_count: 5`)، ثم تصفير
    /// المراقب. حدود mojo/الشبكة/التوكن محاكاة بقرارات الخدمة.
    struct EmailAliasesApiTest {
        service: TestService,
        observer: Rc<RefCell<AliasObserverState>>,
    }

    impl EmailAliasesApiTest {
        fn new() -> Self {
            let mut prefs = TestingPrefServiceSimple::new();
            TestService::register_profile_prefs(prefs.registry());
            let mut service = EmailAliasesService::new(
                true,
                true,
                true,
                true,
                prefs,
                HistogramTester::new(),
                FakeWeeklyStorage::default(),
                "test-brave-services-key".to_string(),
            );
            service.on_auth_changed("test@login.com");
            assert!(service.is_authenticated());

            let observer = Rc::new(RefCell::new(AliasObserverState::default()));
            let decision = service.add_observer(Box::new(AliasObserver {
                state: Rc::clone(&observer),
            }));
            assert_eq!(decision, RefreshDecision::RequestToken);
            let request = service.refresh_aliases_with_token(ok_token());
            assert!(request.is_some());
            service.on_refresh_aliases_response(Response::with_body(Some(Ok(make_refresh_body(
                &[],
                K_DEFAULT_MAX_ALIASES as i64,
            )))));
            assert_eq!(observer.borrow().alias_updates, 1);
            observer.borrow_mut().reset_for_testing();
            Self { service, observer }
        }

        /// `CallGenerateAliasWith(body)`: الجسم المفكوك كما يصل
        /// `OnGenerateAliasResponse`؛ `None` يقابل لا جسم/JSON غير
        /// صالح/حمولة ناقصة في حالات الأصل.
        fn call_generate_alias_with(
            &mut self,
            body: Option<Result<GenerateAliasResponse, ErrorMessage>>,
        ) -> Result<String, String> {
            let request = self.service.generate_alias_with_token(ok_token());
            assert!(request.is_ok());
            self.service
                .on_generate_alias_response(Response::with_body(body))
        }

        /// `CallUpdateAliasWith(alias_email, put_body, refresh_body,
        /// note, wait_for_update)` بقرارات الأصل: تحديث نشط مع
        /// ملاحظة اختيارية، ثم رد التحرير، ثم رد التحديث عند
        /// النجاح.
        fn call_update_alias_with(
            &mut self,
            alias_email: &str,
            put_body: Option<Result<AliasEditedResponse, ErrorMessage>>,
            refresh_body: Option<Result<AliasListResponse, ErrorMessage>>,
            note: Option<&str>,
            wait_for_update: bool,
        ) -> Result<(), String> {
            let updates_before = self.observer.borrow().alias_updates;
            let update_data = AliasUpdateData {
                active: Some(true),
                note: note.map(str::to_string),
                domains: None,
            };
            assert_eq!(
                self.service.update_alias(&update_data),
                UpdateAliasDecision::RequestToken
            );
            let outcome =
                self.service
                    .update_alias_with_token(alias_email, &update_data, ok_token());
            assert!(outcome.request.is_some());
            assert_eq!(outcome.error, None);
            let (result, refresh) = self
                .service
                .on_edit_alias_response(true, Response::with_body(put_body));
            if result.is_ok() {
                assert_eq!(refresh, Some(RefreshDecision::RequestToken));
                let request = self.service.refresh_aliases_with_token(ok_token());
                assert!(request.is_some());
                self.service
                    .on_refresh_aliases_response(Response::with_body(refresh_body));
                if wait_for_update {
                    // `WaitForAliasUpdateCount(1)` في الأصل تراكمي.
                    assert_eq!(self.observer.borrow().alias_updates, updates_before + 1);
                }
            }
            result
        }

        /// `CallDeleteAliasWith(alias_email, delete_body)`.
        fn call_delete_alias_with(
            &mut self,
            alias_email: &str,
            delete_body: Option<Result<AliasEditedResponse, ErrorMessage>>,
        ) -> Result<(), String> {
            let updates_before = self.observer.borrow().alias_updates;
            let request = self
                .service
                .delete_alias_with_token(alias_email, ok_token());
            assert!(request.is_ok());
            let (result, refresh) = self
                .service
                .on_edit_alias_response(false, Response::with_body(delete_body));
            if result.is_ok() {
                assert_eq!(refresh, Some(RefreshDecision::RequestToken));
                let request = self.service.refresh_aliases_with_token(ok_token());
                assert!(request.is_some());
                self.service
                    .on_refresh_aliases_response(Response::with_body(Some(Ok(make_refresh_body(
                        &[],
                        K_DEFAULT_MAX_ALIASES as i64,
                    )))));
                assert_eq!(self.observer.borrow().alias_updates, updates_before + 1);
            }
            result
        }
    }

    fn edited(message: &str) -> Option<Result<AliasEditedResponse, ErrorMessage>> {
        Some(Ok(AliasEditedResponse {
            message: message.to_string(),
        }))
    }

    fn backend_error<T>(message: &str) -> Option<Result<T, ErrorMessage>> {
        Some(Err(ErrorMessage {
            message: message.to_string(),
        }))
    }

    fn empty_refresh() -> Option<Result<AliasListResponse, ErrorMessage>> {
        Some(Ok(make_refresh_body(&[], K_DEFAULT_MAX_ALIASES as i64)))
    }

    // ================ GenerateAlias (parameterized) ================
    // حالات `EmailAliasesGenerateAlias` الخمس ببياناتها وترتيبها؛
    // مطابقة الخطأ بالاحتواء كما `MatchesExpected` في الأصل.

    #[test]
    fn generate_alias_success() {
        let mut test = EmailAliasesApiTest::new();
        // { "message": "created", "alias": "mock-1234@bravealias.com" }
        let result = test.call_generate_alias_with(Some(Ok(GenerateAliasResponse {
            message: "created".to_string(),
            alias: "mock-1234@bravealias.com".to_string(),
        })));
        assert_eq!(result.as_deref(), Ok("mock-1234@bravealias.com"));
    }

    #[test]
    fn generate_alias_backend_error() {
        let mut test = EmailAliasesApiTest::new();
        // { "message": "alias_unavailable_error" } بحالة غير ناجحة.
        let result = test.call_generate_alias_with(backend_error("alias_unavailable_error"));
        assert!(result
            .err()
            .map(|error| error.contains("alias_unavailable_error"))
            .unwrap_or(false));
    }

    #[test]
    fn generate_alias_no_body() {
        let mut test = EmailAliasesApiTest::new();
        let result = test.call_generate_alias_with(None);
        assert!(result
            .err()
            .map(|error| { error.contains(IDS_EMAIL_ALIASES_SERVICE_ERROR_NO_RESPONSE_BODY) })
            .unwrap_or(false));
    }

    #[test]
    fn generate_alias_invalid_json() {
        let mut test = EmailAliasesApiTest::new();
        // "not a json": فك الجسم يفشل فيصل بلا جسم.
        let result = test.call_generate_alias_with(None);
        assert!(result
            .err()
            .map(|error| { error.contains(IDS_EMAIL_ALIASES_SERVICE_ERROR_NO_RESPONSE_BODY) })
            .unwrap_or(false));
    }

    #[test]
    fn generate_alias_unexpected_payload() {
        let mut test = EmailAliasesApiTest::new();
        // { "message": "ok_but_no_alias" }: حقل alias مفقود فيفشل
        // فك الجسم ويصل بلا جسم.
        let result = test.call_generate_alias_with(None);
        assert!(result
            .err()
            .map(|error| { error.contains(IDS_EMAIL_ALIASES_SERVICE_ERROR_NO_RESPONSE_BODY) })
            .unwrap_or(false));
    }

    // ================= UpdateAlias (parameterized) =================

    #[test]
    fn update_alias_success() {
        let mut test = EmailAliasesApiTest::new();
        let result = test.call_update_alias_with(
            "alias@example.com",
            edited("updated"),
            empty_refresh(),
            None,
            true,
        );
        assert_eq!(result, Ok(()));
    }

    #[test]
    fn update_alias_backend_error() {
        let mut test = EmailAliasesApiTest::new();
        let result = test.call_update_alias_with(
            "alias@example.com",
            backend_error("backend_error"),
            empty_refresh(),
            None,
            true,
        );
        assert!(result
            .err()
            .map(|error| error.contains("backend_error"))
            .unwrap_or(false));
    }

    #[test]
    fn update_alias_non_updated_message() {
        let mut test = EmailAliasesApiTest::new();
        let result = test.call_update_alias_with(
            "alias@example.com",
            edited("not_updated"),
            empty_refresh(),
            None,
            true,
        );
        assert!(result
            .err()
            .map(|error| { error.contains(IDS_EMAIL_ALIASES_SERVICE_ERROR_INVALID_RESPONSE_BODY) })
            .unwrap_or(false));
    }

    #[test]
    fn update_alias_no_body() {
        let mut test = EmailAliasesApiTest::new();
        let result =
            test.call_update_alias_with("alias@example.com", None, empty_refresh(), None, true);
        assert!(result
            .err()
            .map(|error| { error.contains(IDS_EMAIL_ALIASES_SERVICE_ERROR_NO_RESPONSE_BODY) })
            .unwrap_or(false));
    }

    #[test]
    fn update_alias_invalid_json() {
        let mut test = EmailAliasesApiTest::new();
        let result =
            test.call_update_alias_with("alias@example.com", None, empty_refresh(), None, true);
        assert!(result
            .err()
            .map(|error| { error.contains(IDS_EMAIL_ALIASES_SERVICE_ERROR_NO_RESPONSE_BODY) })
            .unwrap_or(false));
    }

    // ================= DeleteAlias (parameterized) =================

    #[test]
    fn delete_alias_success() {
        let mut test = EmailAliasesApiTest::new();
        let result = test.call_delete_alias_with("alias@example.com", edited("deleted"));
        assert_eq!(result, Ok(()));
    }

    #[test]
    fn delete_alias_backend_error() {
        let mut test = EmailAliasesApiTest::new();
        let result =
            test.call_delete_alias_with("alias@example.com", backend_error("backend_error"));
        assert!(result
            .err()
            .map(|error| error.contains("backend_error"))
            .unwrap_or(false));
    }

    #[test]
    fn delete_alias_no_body() {
        let mut test = EmailAliasesApiTest::new();
        let result = test.call_delete_alias_with("alias@example.com", None);
        assert!(result
            .err()
            .map(|error| { error.contains(IDS_EMAIL_ALIASES_SERVICE_ERROR_NO_RESPONSE_BODY) })
            .unwrap_or(false));
    }

    #[test]
    fn delete_alias_invalid_json() {
        let mut test = EmailAliasesApiTest::new();
        let result = test.call_delete_alias_with("alias@example.com", None);
        assert!(result
            .err()
            .map(|error| { error.contains(IDS_EMAIL_ALIASES_SERVICE_ERROR_NO_RESPONSE_BODY) })
            .unwrap_or(false));
    }

    #[test]
    fn delete_alias_invalid_answer() {
        let mut test = EmailAliasesApiTest::new();
        let result = test.call_delete_alias_with("alias@example.com", edited("updated"));
        assert!(result
            .err()
            .map(|error| { error.contains(IDS_EMAIL_ALIASES_SERVICE_ERROR_INVALID_RESPONSE_BODY) })
            .unwrap_or(false));
    }

    /// `RefreshAliases_Notifies_OnValidResponse`.
    #[test]
    fn refresh_aliases_notifies_on_valid_response() {
        let mut test = EmailAliasesApiTest::new();
        let alias_email = "alias@example.com";
        let refresh = AliasListResponse {
            info: AliasesAccountInfo {
                max_aliases_count: 17,
            },
            result: vec![AliasListEntry {
                email: "dest@example.com".to_string(),
                alias: alias_email.to_string(),
                created_at: "2025-01-01T00:00:00Z".to_string(),
                last_used: String::new(),
                status: "active".to_string(),
            }],
        };
        let result = test.call_update_alias_with(
            alias_email,
            edited("updated"),
            Some(Ok(refresh)),
            Some("note"),
            true,
        );
        assert_eq!(result, Ok(()));
        let observer = test.observer.borrow();
        assert_eq!(
            observer
                .last_account_update
                .map(|update| update.max_aliases_count),
            Some(17)
        );
        let update = observer.last_update.as_ref();
        assert!(update.map(|update| update.is_aliases()).unwrap_or(false));
        let aliases = update.and_then(|update| update.get_aliases());
        assert!(aliases.map(|aliases| !aliases.is_empty()).unwrap_or(false));
        assert_eq!(
            aliases
                .and_then(|aliases| aliases.first())
                .map(|a| a.email.as_str()),
            Some(alias_email)
        );
        assert_eq!(
            aliases
                .and_then(|aliases| aliases.first())
                .and_then(|a| a.note.as_deref()),
            Some("note")
        );
    }

    /// `RefreshAliases_Notifies_OnNegativeMaxResponse`: الأصل يمرر
    /// خمسة نصوص كأسماء في `MakeRefreshBody` حرفيًا وحدًا أقصى
    /// -10 فيرجع الافتراضي 5.
    #[test]
    fn refresh_aliases_notifies_on_negative_max_response() {
        let mut test = EmailAliasesApiTest::new();
        let alias_email = "alias@example.com";
        let refresh = make_refresh_body(
            &[
                "dest@example.com",
                alias_email,
                "2025-01-01T00:00:00Z",
                "",
                "active",
            ],
            -10,
        );
        let result = test.call_update_alias_with(
            alias_email,
            edited("updated"),
            Some(Ok(refresh)),
            Some("note"),
            true,
        );
        assert_eq!(result, Ok(()));
        assert_eq!(
            test.observer
                .borrow()
                .last_account_update
                .map(|update| update.max_aliases_count),
            Some(K_DEFAULT_MAX_ALIASES as u32)
        );
    }

    /// `RefreshAliases_NotifiesWithError_OnErrorOrInvalidJson`.
    #[test]
    fn refresh_aliases_notifies_with_error_on_error_or_invalid_json() {
        let mut test = EmailAliasesApiTest::new();
        let result = test.call_update_alias_with(
            "alias@example.com",
            edited("updated"),
            backend_error("backend_error"),
            None,
            false,
        );
        assert_eq!(result, Ok(()));
        let observer = test.observer.borrow();
        assert_eq!(observer.alias_updates, 1);
        let update = observer.last_update.as_ref();
        assert!(update.map(|update| update.is_error()).unwrap_or(false));
        assert!(update
            .and_then(|update| update.get_error())
            .map(|error| !error.is_empty())
            .unwrap_or(false));
    }

    /// `ApiFetch_AttachesAuthTokenAndAPIKeyHeaders`: ترويسة
    /// Authorization بقيمة Bearer والتوكن، وترويسة مفتاح الخدمات
    /// بقيمة buildflag (حد ربط هنا).
    #[test]
    fn api_fetch_attaches_auth_token_and_api_key_headers() {
        let test = EmailAliasesApiTest::new();
        let request = test.service.generate_alias_with_token(ok_token());
        assert!(request.is_ok());
        let request = match request {
            Ok(request) => request,
            Err(_) => return,
        };
        let header = |name: &str| {
            request
                .headers
                .iter()
                .find(|(key, _)| key == name)
                .map(|(_, value)| value.clone())
        };
        assert_eq!(
            header("Authorization").as_deref(),
            Some("Bearer email-aliases-token")
        );
        assert_eq!(
            header(BRAVE_SERVICES_KEY_HEADER).as_deref(),
            Some("test-brave-services-key")
        );
    }

    /// `TEST_F(EmailAliasesAPITest, Notes)`.
    #[test]
    fn notes() {
        let mut test = EmailAliasesApiTest::new();
        let get_note = |test: &mut EmailAliasesApiTest| {
            let notes = EmailAliasesNotes::new(test.service.pref_service_mut(), "test@login.com");
            notes.get_note("alias1")
        };

        let _ = test.call_update_alias_with(
            "alias1",
            edited("updated"),
            Some(Ok(make_refresh_body(&["alias1"], 5))),
            Some("note1"),
            true,
        );
        assert_eq!(get_note(&mut test).as_deref(), Some("note1"));

        let _ = test.call_update_alias_with(
            "alias1",
            edited("updated"),
            Some(Ok(make_refresh_body(&["alias1"], 5))),
            Some("note1_update"),
            true,
        );
        assert_eq!(get_note(&mut test).as_deref(), Some("note1_update"));

        // alias1 no longer active - remove note
        test.observer.borrow_mut().reset_for_testing();
        let _ = test.call_update_alias_with(
            "alias1",
            edited("updated"),
            Some(Ok(make_refresh_body(&[], 5))),
            None,
            true,
        );
        assert_eq!(get_note(&mut test), None);

        test.observer.borrow_mut().reset_for_testing();
        let _ = test.call_update_alias_with(
            "alias1",
            edited("updated"),
            Some(Ok(make_refresh_body(&["alias1"], 5))),
            Some("note1"),
            true,
        );
        assert_eq!(get_note(&mut test).as_deref(), Some("note1"));

        test.observer.borrow_mut().reset_for_testing();
        let _ = test.call_delete_alias_with("alias1", edited("deleted"));
        assert_eq!(get_note(&mut test), None);
    }

    /// `CachedAliases_SetOnRefresh`.
    #[test]
    fn cached_aliases_set_on_refresh() {
        let mut test = EmailAliasesApiTest::new();
        assert!(test.service.get_cached_aliases().is_empty());

        let result = test.call_update_alias_with(
            "alias1@example.com",
            edited("updated"),
            Some(Ok(make_refresh_body(
                &["alias1@example.com", "alias2@example.com"],
                5,
            ))),
            Some("note1"),
            true,
        );
        assert_eq!(result, Ok(()));

        assert_eq!(
            test.service
                .pref_service()
                .get_list(pref_names::CACHED_ALIASES),
            vec![
                PrefValue::String("alias1@example.com".to_string()),
                PrefValue::String("alias2@example.com".to_string()),
            ]
        );

        let cached = test.service.get_cached_aliases();
        assert_eq!(cached.len(), 2);
        assert_eq!(cached[0].email, "alias1@example.com");
        assert_eq!(cached[0].note.as_deref(), Some("note1"));
        assert_eq!(cached[1].email, "alias2@example.com");
        assert_eq!(cached[1].note, None);
    }

    /// `CachedAliases_PreservedOnRefreshError`.
    #[test]
    fn cached_aliases_preserved_on_refresh_error() {
        let mut test = EmailAliasesApiTest::new();
        let result = test.call_update_alias_with(
            "alias1@example.com",
            edited("updated"),
            Some(Ok(make_refresh_body(
                &["alias1@example.com", "alias2@example.com"],
                5,
            ))),
            None,
            true,
        );
        assert_eq!(result, Ok(()));
        assert_eq!(test.service.get_cached_aliases().len(), 2);

        test.observer.borrow_mut().reset_for_testing();
        let result = test.call_update_alias_with(
            "alias1@example.com",
            edited("updated"),
            backend_error("backend_error"),
            None,
            false,
        );
        assert_eq!(result, Ok(()));
        let observer = test.observer.borrow();
        assert_eq!(observer.alias_updates, 1);
        assert!(observer
            .last_update
            .as_ref()
            .map(|update| update.is_error())
            .unwrap_or(false));
        drop(observer);

        assert_eq!(test.service.get_cached_aliases().len(), 2);
    }

    /// `CachedAliases_ClearedOnSignOut`.
    #[test]
    fn cached_aliases_cleared_on_sign_out() {
        let mut test = EmailAliasesApiTest::new();
        let result = test.call_update_alias_with(
            "alias1@example.com",
            edited("updated"),
            Some(Ok(make_refresh_body(&["alias1@example.com"], 5))),
            None,
            true,
        );
        assert_eq!(result, Ok(()));
        assert_eq!(test.service.get_cached_aliases().len(), 1);

        test.observer.borrow_mut().reset_for_testing();
        let decision = test.service.on_auth_changed("");
        assert!(!test.service.is_authenticated());
        assert_eq!(decision, RefreshDecision::RequestToken);
        // التوكن بعد الخروج خطأ كما ضبطه الأصل في هذا الاختبار.
        let request = test.service.refresh_aliases_with_token(err_token());
        assert!(request.is_none());
        assert_eq!(test.observer.borrow().alias_updates, 1);

        assert!(test
            .service
            .pref_service()
            .get_list(pref_names::CACHED_ALIASES)
            .is_empty());
        assert!(test.service.get_cached_aliases().is_empty());
    }

    /// من عندنا: ترتيب تسجيل prefs الخدمة وافتراضياته كما الأصل.
    #[test]
    fn register_profile_prefs_order_and_defaults() {
        let mut prefs = TestingPrefServiceSimple::new();
        TestService::register_profile_prefs(prefs.registry());
        let names: Vec<&str> = prefs
            .registrations
            .iter()
            .map(|(name, _, _)| name.as_str())
            .collect();
        assert_eq!(
            names,
            vec![
                pref_names::EMAIL_ALIASES_ENABLED,
                pref_names::PROMO_SHOWN,
                pref_names::EMAIL_ALIASES_NEW_ALIAS_AUTOFILL_SUGGESTION_ENABLED,
                pref_names::CACHED_ALIASES,
                pref_names::ALIASES_PRESENT,
                pref_names::CLIPBOARD_COPY_COUNT_STORAGE,
                pref_names::SETTINGS_PAGE_METHOD_REPORTED,
                pref_names::EMAIL_ALIASES_NOTES,
            ]
        );
        assert!(prefs.get_boolean(pref_names::EMAIL_ALIASES_ENABLED));
        assert!(!prefs.get_boolean(pref_names::PROMO_SHOWN));
        assert!(prefs.get_boolean(pref_names::EMAIL_ALIASES_NEW_ALIAS_AUTOFILL_SUGGESTION_ENABLED));
        assert!(!prefs.get_boolean(pref_names::ALIASES_PRESENT));
        assert!(!prefs.get_boolean(pref_names::SETTINGS_PAGE_METHOD_REPORTED));
    }

    /// من عندنا: تحديث بلا حقول نجاح فوري، وملاحظة فقط تنعش
    /// وترد فورًا، وحالة غير نشطة تبني جسم `"inactive"`.
    #[test]
    fn update_decisions_match_original_branches() {
        let mut test = EmailAliasesApiTest::new();
        assert_eq!(
            test.service.update_alias(&AliasUpdateData::default()),
            UpdateAliasDecision::NothingToUpdate
        );

        let note_only = AliasUpdateData {
            active: None,
            note: Some("note".to_string()),
            domains: None,
        };
        let outcome = test
            .service
            .update_alias_with_token("alias1", &note_only, ok_token());
        assert!(outcome.request.is_none());
        assert_eq!(outcome.refresh, Some(RefreshDecision::RequestToken));
        assert!(outcome.immediate_success);
        assert_eq!(outcome.error, None);

        let inactive = AliasUpdateData {
            active: Some(false),
            note: None,
            domains: None,
        };
        let outcome = test
            .service
            .update_alias_with_token("alias1", &inactive, ok_token());
        assert_eq!(
            outcome.request.map(|request| request.body.status),
            Some("inactive".to_string())
        );
        assert_eq!(outcome.refresh, None);
        assert!(!outcome.immediate_success);

        let outcome = test
            .service
            .update_alias_with_token("alias1", &inactive, err_token());
        assert_eq!(
            outcome.error.as_deref(),
            Some(IDS_EMAIL_ALIASES_SERVICE_ERROR_NO_RESPONSE_BODY)
        );
    }

    fn make_service(
        feature_enabled: bool,
        auth_present: bool,
        registrar_present: bool,
        loader_present: bool,
    ) -> TestService {
        let mut prefs = TestingPrefServiceSimple::new();
        TestService::register_profile_prefs(prefs.registry());
        EmailAliasesService::new(
            feature_enabled,
            auth_present,
            registrar_present,
            loader_present,
            prefs,
            HistogramTester::new(),
            FakeWeeklyStorage::default(),
            "test-brave-services-key".to_string(),
        )
    }

    /// من عندنا (مراجعة 9): وسم الحركة باسمه ونصه الخام حرفيًا.
    #[test]
    fn traffic_annotation_matches_original() {
        assert_eq!(TRAFFIC_ANNOTATION_NAME, "brave_email_aliases_service");
        assert_eq!(
            TRAFFIC_ANNOTATION,
            "\n      semantics {\n        sender: \"Email Aliases Service\"\n        description:\n          \"Call to Email Aliases Service API\"\n        trigger:\n          \"When the user communicates with Email Aliases\"\n        destination: BRAVE_OWNED_SERVICE\n      }\n      policy {\n        cookies_allowed: YES\n    }"
        );
    }

    /// CHECK(!bearer_token.empty()) في
    /// `endpoint_client::SetBearerToken` على مسار `MakeRequest`.
    #[test]
    #[should_panic(expected = "CHECK(!bearer_token.empty())")]
    fn check_bearer_token_not_empty() {
        let service = make_service(true, true, true, true);
        let _request = service.generate_alias_with_token(Ok(GetServiceTokenResult {
            service_token: String::new(),
        }));
    }

    /// CHECK(feature) في المنشئ.
    #[test]
    #[should_panic(expected = "CHECK(base::FeatureList::IsEnabled(kEmailAliases))")]
    fn check_feature_enabled() {
        let _service = make_service(false, true, true, true);
    }

    /// CHECK(brave_account_auth) في المنشئ.
    #[test]
    #[should_panic(expected = "CHECK(brave_account_auth)")]
    fn check_brave_account_auth_present() {
        let _service = make_service(true, false, true, true);
    }

    /// CHECK(dependent_service_registrar) في المنشئ.
    #[test]
    #[should_panic(expected = "CHECK(dependent_service_registrar)")]
    fn check_dependent_service_registrar_present() {
        let _service = make_service(true, true, false, true);
    }

    /// CHECK(url_loader_factory_) في المنشئ.
    #[test]
    #[should_panic(expected = "CHECK(url_loader_factory_)")]
    fn check_url_loader_factory_present() {
        let _service = make_service(true, true, true, false);
    }

    /// CHECK(auth_) في RefreshAliases.
    #[test]
    #[should_panic(expected = "CHECK(auth_)")]
    fn check_auth_present_on_refresh() {
        let mut service = make_service(true, true, true, true);
        service.auth_present = false;
        let _decision = service.refresh_aliases();
    }
}
