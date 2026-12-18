// Copyright (c) 2025 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! قيم وواجهات mojom مكوّن email_aliases — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)، الملف:
//! `components/email_aliases/email_aliases.mojom`
//! (`module email_aliases.mojom`). الثابت والبنى والاتحاد بترتيب
//! الأصل وحقوله واختياريته؛ الواجهات الخمس traits بأسماء الأصل.
//! نقل mojo وربط الـreceivers/remotes عيب EALIAS-03 في
//! `docs/WAVE12-EMAIL-ALIASES-AR.md`. لا اختبار أصلي؛ اختبارات
//! أسفل الملف من عندنا.

/// `const uint8 kDefaultMaxAliases = 5;`
pub const K_DEFAULT_MAX_ALIASES: u8 = 5;

/// `struct Alias` بحقوله بترتيب الأصل.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Alias {
    /// The alias email address for this alias.
    pub email: String,
    /// Note attached by user.
    pub note: Option<String>,
    /// Domains where email is used.
    pub domains: Option<Vec<String>>,
}

/// `struct AliasUpdateData` بحقوله بترتيب الأصل.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AliasUpdateData {
    /// Change the alias's status: active/inactive.
    pub active: Option<bool>,
    /// Change the alias's note.
    pub note: Option<String>,
    /// Change domains list where aliases is used.
    pub domains: Option<Vec<String>>,
}

/// `union AliasesUpdate` بفرعيه بترتيب الأصل: `aliases` ثم `error`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AliasesUpdate {
    Aliases(Vec<Alias>),
    Error(String),
}

impl AliasesUpdate {
    /// `AliasesUpdate::Tag::kAliases` في اختبارات الأصل.
    pub fn is_aliases(&self) -> bool {
        matches!(self, AliasesUpdate::Aliases(_))
    }

    /// `AliasesUpdate::Tag::kError` في اختبارات الأصل.
    pub fn is_error(&self) -> bool {
        matches!(self, AliasesUpdate::Error(_))
    }

    /// `get_aliases()`.
    pub fn get_aliases(&self) -> Option<&Vec<Alias>> {
        match self {
            AliasesUpdate::Aliases(aliases) => Some(aliases),
            AliasesUpdate::Error(_) => None,
        }
    }

    /// `get_error()`.
    pub fn get_error(&self) -> Option<&String> {
        match self {
            AliasesUpdate::Error(error) => Some(error),
            AliasesUpdate::Aliases(_) => None,
        }
    }
}

/// `struct AliasesAccountUpdate`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct AliasesAccountUpdate {
    pub max_aliases_count: u32,
}

/// Observer for change in email aliases state:
/// `interface EmailAliasesServiceObserver`.
pub trait EmailAliasesServiceObserver {
    /// Called when aliases have been updated for the currently
    /// authenticated account, or when loading them failed.
    fn on_aliases_updated(&mut self, update: AliasesUpdate);

    /// Called when the account's email aliases information has been
    /// updated.
    fn on_aliases_account_updated(&mut self, update: AliasesAccountUpdate);
}

/// Interface for managing email aliases:
/// `interface EmailAliasesService`. نتائج الأصل
/// `result<T, string>` تقابل `Result<T, String>`، و
/// `mojo_base.mojom.Empty` يقابل `()`.
pub trait EmailAliasesServiceInterface {
    /// Generate a proposed email alias.
    fn generate_alias(&mut self) -> Result<String, String>;

    /// Create or Update an existing email alias.
    fn update_alias(
        &mut self,
        alias_email: &str,
        update_data: AliasUpdateData,
    ) -> Result<(), String>;

    /// Delete an email alias.
    fn delete_alias(&mut self, alias_email: &str) -> Result<(), String>;

    /// Add an email aliases observer. نوع المراقب في الأصل
    /// `pending_remote<EmailAliasesServiceObserver>`؛ نقله عيب
    /// EALIAS-03.
    fn add_observer(&mut self, observer: Box<dyn EmailAliasesServiceObserver>);
}

/// Interface for reporting email aliases metrics:
/// `interface EmailAliasesMetrics`.
pub trait EmailAliasesMetricsInterface {
    /// Record that the user copied an alias to the clipboard.
    fn on_alias_copied(&mut self);
}

/// Interface for handling `Generate new alias` dialog actions on
/// the browser side: `interface EmailAliasesPanelHandler`.
pub trait EmailAliasesPanelHandler {
    /// Notify alias creation complete (the bubble can close). Fire
    /// and forget.
    fn on_alias_created(&mut self, email: &str);

    /// Invoke manage aliases (show settings page).
    fn on_manage_aliases(&mut self);

    /// Dialog closed without action.
    fn on_cancel_alias_creation(&mut self);
}

/// Interface for handling `Email aliases promo` dialog actions on
/// the browser side: `interface EmailAliasesPromoHandler`.
pub trait EmailAliasesPromoHandler {
    /// Notify promo closed (the bubble can close). Fire and forget.
    fn on_promo_closed(&mut self);

    /// Notify the "Get started" button was clicked. Fire and forget.
    fn on_get_started(&mut self);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mojom_values_match_original() {
        assert_eq!(K_DEFAULT_MAX_ALIASES, 5);
        let alias = Alias {
            email: "alias@example.com".to_string(),
            note: None,
            domains: None,
        };
        assert_eq!(alias.note, None);
        let update = AliasesUpdate::Aliases(vec![alias]);
        assert!(update.is_aliases());
        assert!(!update.is_error());
        assert_eq!(update.get_aliases().map(|aliases| aliases.len()), Some(1));
        let error = AliasesUpdate::Error("backend_error".to_string());
        assert!(error.is_error());
        assert_eq!(error.get_error().map(String::as_str), Some("backend_error"));
        assert_eq!(
            AliasesAccountUpdate {
                max_aliases_count: 17
            }
            .max_aliases_count,
            17
        );
    }
}
