// Copyright (c) 2025 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! Endpoints مكوّن email_aliases — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)، الملف:
//! `components/email_aliases/email_aliases_endpoints.h`
//! (`namespace email_aliases::endpoints`). كل endpoint في الأصل
//! `endpoint_client::BraveEndpoint<Prefix, Path, Request, Response>`
//! من `components/endpoint_client/brave_endpoint.h`، وطريقته من
//! `request_types.h` (`Get`/`Post<>`/`Put<Body>`/`Delete<Body>`)،
//! ورده `Response<Success, ErrorMessage>` من `response.h`.
//! `BraveEndpoint::URL()` في الأصل
//! `internal::MakeBraveServiceURL(Prefix, Path)` أي
//! `brave_domains::GetServicesOrigin(prefix, STAGING).Resolve(path)`
//! (`brave_endpoint.cc`)؛ حل النطاق حد ربط في [`crate::bounds`]
//! وسيرفر الأسماء المستعارة على نطاق Brave يحتاج مقابلًا عندنا
//! (EALIAS-02 في `docs/WAVE12-EMAIL-ALIASES-AR.md`). البادئة
//! والمسارات حرفية كما الأصل. لا اختبار أصلي؛ اختبارات أسفل
//! الملف من عندنا.

use std::marker::PhantomData;

use crate::bounds::{BraveDomains, EndpointResponse, ServicesEnvironment};
use crate::email_aliases_api::{
    AliasEditedResponse, AliasListResponse, DeleteAliasRequest, ErrorMessage,
    GenerateAliasResponse, UpdateAliasRequest,
};

/// طريقة الطلب كما في `endpoint_client::internal::Method` بقدر
/// استعمال هذا المكوّن (`request_types.h`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    /// `endpoint_client::Get`.
    Get,
    /// `endpoint_client::Post<>`.
    Post,
    /// `endpoint_client::Put<Body>`.
    Put,
    /// `endpoint_client::Delete<Body>`.
    Delete,
}

impl Method {
    /// اسم الطريقة على الشبكة.
    pub fn as_str(&self) -> &'static str {
        match self {
            Method::Get => "GET",
            Method::Post => "POST",
            Method::Put => "PUT",
            Method::Delete => "DELETE",
        }
    }
}

/// `endpoint_client::BraveEndpoint<Prefix, Path, RequestT,
/// ResponseT>` بقدر ما يعلنه هذا المكوّن: البادئة والمسار
/// والطريقة وأنواع الجسم والرد.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BraveEndpoint<RequestBody, SuccessBody> {
    pub prefix: &'static str,
    pub path: &'static str,
    pub method: Method,
    request_body: PhantomData<RequestBody>,
    success_body: PhantomData<SuccessBody>,
}

impl<RequestBody, SuccessBody> BraveEndpoint<RequestBody, SuccessBody> {
    const fn new(prefix: &'static str, path: &'static str, method: Method) -> Self {
        Self {
            prefix,
            path,
            method,
            request_body: PhantomData,
            success_body: PhantomData,
        }
    }

    /// `BraveEndpoint::URL()`:
    /// `MakeBraveServiceURL(Prefix.value, Path.value)` أي
    /// `GetServicesOrigin(prefix, STAGING).Resolve(path)`. حل
    /// المسار المطلق على الـorigin كما `GURL::Resolve` لمسار يبدأ
    /// بـ`/`؛ بقية دلالات GURL ربط Chromium (EALIAS-02).
    pub fn url(&self, domains: &dyn BraveDomains) -> String {
        let origin = domains.get_services_origin(self.prefix, ServicesEnvironment::Staging);
        format!("{}{}", origin.trim_end_matches('/'), self.path)
    }
}

/// نوع رد endpoint: `endpoint_client::Response<SuccessBody,
/// ErrorMessage>` كما في كل تعريفات الأصل.
pub type Response<SuccessBody> = EndpointResponse<SuccessBody, ErrorMessage>;

/// `using AliasList = BraveEndpoint<"aliases",
/// "/manage?status=active", Get, Response<AliasListResponse,
/// ErrorMessage>>`.
pub const ALIAS_LIST: BraveEndpoint<(), AliasListResponse> =
    BraveEndpoint::new("aliases", "/manage?status=active", Method::Get);

/// `using GenerateAlias = BraveEndpoint<"aliases", "/manage",
/// Post<>, Response<GenerateAliasResponse, ErrorMessage>>`.
pub const GENERATE_ALIAS: BraveEndpoint<(), GenerateAliasResponse> =
    BraveEndpoint::new("aliases", "/manage", Method::Post);

/// `using UpdateAlias = BraveEndpoint<"aliases", "/manage",
/// Put<UpdateAliasRequest>, Response<AliasEditedResponse,
/// ErrorMessage>>`.
pub const UPDATE_ALIAS: BraveEndpoint<UpdateAliasRequest, AliasEditedResponse> =
    BraveEndpoint::new("aliases", "/manage", Method::Put);

/// `using DeleteAlias = BraveEndpoint<"aliases", "/manage",
/// Delete<DeleteAliasRequest>, Response<AliasEditedResponse,
/// ErrorMessage>>`.
pub const DELETE_ALIAS: BraveEndpoint<DeleteAliasRequest, AliasEditedResponse> =
    BraveEndpoint::new("aliases", "/manage", Method::Delete);

#[cfg(test)]
mod tests {
    use super::*;

    struct FakeDomains;

    impl BraveDomains for FakeDomains {
        fn get_services_origin(&self, prefix: &str, env: ServicesEnvironment) -> String {
            // حد اختبار: يثبت أن الأصل يمرر STAGING والبادئة كما هي.
            assert_eq!(env, ServicesEnvironment::Staging);
            format!("https://{prefix}.bravesoftware.com")
        }
    }

    #[test]
    fn endpoints_match_original_in_order() {
        assert_eq!(ALIAS_LIST.prefix, "aliases");
        assert_eq!(ALIAS_LIST.path, "/manage?status=active");
        assert_eq!(ALIAS_LIST.method, Method::Get);
        assert_eq!(GENERATE_ALIAS.prefix, "aliases");
        assert_eq!(GENERATE_ALIAS.path, "/manage");
        assert_eq!(GENERATE_ALIAS.method, Method::Post);
        assert_eq!(UPDATE_ALIAS.prefix, "aliases");
        assert_eq!(UPDATE_ALIAS.path, "/manage");
        assert_eq!(UPDATE_ALIAS.method, Method::Put);
        assert_eq!(DELETE_ALIAS.prefix, "aliases");
        assert_eq!(DELETE_ALIAS.path, "/manage");
        assert_eq!(DELETE_ALIAS.method, Method::Delete);
    }

    #[test]
    fn url_resolves_path_on_services_origin() {
        // النطاق الحرفي من تعليق email_aliases_api.idl:
        // https://aliases.bravesoftware.com/manage
        assert_eq!(
            GENERATE_ALIAS.url(&FakeDomains),
            "https://aliases.bravesoftware.com/manage"
        );
        assert_eq!(
            ALIAS_LIST.url(&FakeDomains),
            "https://aliases.bravesoftware.com/manage?status=active"
        );
    }
}
