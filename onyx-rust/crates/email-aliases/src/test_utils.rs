// Copyright (c) 2025 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! أدوات اختبار مكوّن email_aliases — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)، الملفات:
//! - `components/email_aliases/test_utils.h`
//! - `components/email_aliases/test_utils.cc`
//!
//! `namespace email_aliases::test`. حل النطاق حد ربط في
//! [`crate::bounds`] (EALIAS-02).

use crate::bounds::BraveDomains;
use crate::email_aliases_endpoints;

/// `GURL GetEmailAliasesServiceURL()`:
/// `return endpoints::GenerateAlias::URL();`
pub fn get_email_aliases_service_url(domains: &dyn BraveDomains) -> String {
    email_aliases_endpoints::GENERATE_ALIAS.url(domains)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bounds::ServicesEnvironment;

    struct FakeDomains;

    impl BraveDomains for FakeDomains {
        fn get_services_origin(&self, prefix: &str, _env: ServicesEnvironment) -> String {
            format!("https://{prefix}.bravesoftware.com")
        }
    }

    #[test]
    fn service_url_is_generate_alias_url() {
        assert_eq!(
            get_email_aliases_service_url(&FakeDomains),
            "https://aliases.bravesoftware.com/manage"
        );
    }
}
