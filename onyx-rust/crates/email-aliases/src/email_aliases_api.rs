// Copyright (c) 2025 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! قيم JSON API مكوّن email_aliases — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)، الملف:
//! `components/email_aliases/email_aliases_api.idl`
//! (`[none_as_absent_optional] namespace email_aliases`، ويولّد
//! `email_aliases_api.h`). القواميس الثمانية بحقولها وترتيبها؛
//! توليد `FromValue`/`ToValue` وفك JSON في `endpoint_client` عيب
//! EALIAS-02 في `docs/WAVE12-EMAIL-ALIASES-AR.md`.
//!
//! تعليقات الأصل حرفيًا: Email Aliases - authentication/session
//! JSON types، https://brave.github.io/accounts/#/Email%20verification
//! وEmail Aliases - aliases management JSON types،
//! Base URL: https://aliases.bravesoftware.com/manage — النطاق
//! حرفي كما الأصل؛ سيرفر الأسماء المستعارة على نطاق Brave يحتاج
//! مقابلًا عندنا (EALIAS-02). لا اختبار أصلي؛ اختبار أسفل الملف
//! من عندنا.

/// Response of POST /manage (generate alias). Expected when alias
/// is successfully created.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GenerateAliasResponse {
    /// e.g., "created".
    pub message: String,
    /// Newly created alias email address.
    pub alias: String,
}

/// Request body for PUT /manage request (create or update alias
/// metadata).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct UpdateAliasRequest {
    /// Alias email address to create/update.
    pub alias: String,
    /// e.g., "active".
    pub status: String,
}

/// Request body for DELETE /manage (delete alias).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DeleteAliasRequest {
    /// Alias email address to delete.
    pub alias: String,
}

/// Response of PUT or DELETE /manage (created, updated, or deleted).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AliasEditedResponse {
    /// e.g., "updated", "deleted".
    pub message: String,
}

/// Alias items found in response GET /manage?status=active.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AliasListEntry {
    /// Primary account email (destination for forwarded mail).
    pub email: String,
    /// Alias email address.
    pub alias: String,
    /// Date when alias was created.
    pub created_at: String,
    /// Date when alias was last used.
    pub last_used: String,
    /// Status of alias.
    pub status: String,
}

/// `dictionary AliasesAccountInfo`: `long max_aliases_count`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct AliasesAccountInfo {
    pub max_aliases_count: i64,
}

/// Response to GET /manage?status=active (alias list result).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AliasListResponse {
    pub info: AliasesAccountInfo,
    /// Array of AliasListEntry objects.
    pub result: Vec<AliasListEntry>,
}

/// Error messages returned by Email Aliases backend.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ErrorMessage {
    pub message: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn api_values_match_original_shapes() {
        let generated = GenerateAliasResponse {
            message: "created".to_string(),
            alias: "mock-1234@bravealias.com".to_string(),
        };
        assert_eq!(generated.message, "created");
        assert_eq!(generated.alias, "mock-1234@bravealias.com");
        let entry = AliasListEntry {
            email: "test@login.com".to_string(),
            alias: "alias@example.com".to_string(),
            created_at: "2025-01-01T00:00:00Z".to_string(),
            last_used: String::new(),
            status: "active".to_string(),
        };
        let list = AliasListResponse {
            info: AliasesAccountInfo {
                max_aliases_count: 5,
            },
            result: vec![entry],
        };
        assert_eq!(list.info.max_aliases_count, 5);
        assert_eq!(list.result[0].status, "active");
    }
}
