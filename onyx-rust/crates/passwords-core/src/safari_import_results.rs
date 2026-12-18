// Copyright (c) 2024 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! نتائج استيراد كلمات مرور Safari — ترجمة حرفية إلى Rust
//! من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفات:
//! - `components/password_manager/core/browser/import/safari_import_results.h`
//! - `components/password_manager/core/browser/import/safari_import_results.cc`
//!
//! البنيتان وقيم حالتيهما وافتراضياتهما وتعليقاتهما بترتيب
//! الأصل حرفيًا، بما فيه غياب القيمة 5 المعلّق في الأصل
//! (`NON_ASCII_URL` المهمل). المنشئات والمدمّرات وعوامل
//! الإسناد في الأصل كلها `= default`، يقابلها اشتقاق
//! `Clone` و`Default` هنا.
//!
//! لا اختبار أصلي لهذه الوحدة في اللقطة؛ اختبارات أسفل
//! الملف من عندنا على القيم والافتراضيات كما هي.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - الحالتان مربوطتان في الأصل بـ
//!   `api::passwords_private` وبـ
//!   `tools/metrics/histograms/enums.xml` في Chromium؛
//!   التزامن معهما عند حد الربط، والقيم الرقمية محفوظة هنا
//!   حرفيًا (PWD-05).

/// يقابل `password_manager::SafariImportEntry`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SafariImportEntry {
    /// The status of parsing for individual row that represents a credential
    /// during import process.
    pub status: SafariImportEntryStatus,
    /// The url of the credential.
    pub url: String,
    /// The username of the credential.
    pub username: String,
    /// The password of the credential.
    pub password: String,
    /// Unique identifier of the credential.
    pub id: i32,
}

impl Default for SafariImportEntry {
    fn default() -> Self {
        SafariImportEntry {
            status: SafariImportEntryStatus::UnknownError,
            url: String::new(),
            username: String::new(),
            password: String::new(),
            id: 0,
        }
    }
}

/// يقابل `SafariImportEntry::Status` بقيمه الرقمية حرفيًا.
// Matches api::passwords_private::SafariImportEntryStatus.
// Needs to be kept in sync with PasswordManagerSafariImportEntryStatus in
// tools/metrics/histograms/enums.xml
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(i32)]
pub enum SafariImportEntryStatus {
    /// Should not be used.
    None = 0,
    /// Any other error state.
    UnknownError = 1,
    /// Missing password field.
    MissingPassword = 2,
    /// Missing url field.
    MissingUrl = 3,
    /// Bad url formatting.
    InvalidUrl = 4,
    // Deprecated in crrev.com/c/4478954.
    // NON_ASCII_URL = 5,
    /// URL is too long.
    LongUrl = 6,
    /// Password is too long.
    LongPassword = 7,
    /// Username is too long.
    LongUsername = 8,
    /// Credential is already stored in profile store.
    ConflictProfile = 9,
    /// Credential is already stored in account store.
    ConflictAccount = 10,
    /// Note is too long.
    LongNote = 11,
    /// Concatenation of imported and local notes is too long.
    LongConcatenatedNote = 12,
    /// Valid credential.
    Valid = 13,
}

impl SafariImportEntryStatus {
    /// يقابل `kMaxValue = VALID`.
    pub const K_MAX_VALUE: SafariImportEntryStatus = SafariImportEntryStatus::Valid;
}

/// يقابل `password_manager::SafariImportResults`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SafariImportResults {
    /// General status of the triggered password import process.
    pub status: SafariImportResultsStatus,
    /// Number of successfully imported passwords.
    pub number_imported: usize,
    /// Possibly empty, list of credentials that should be shown to the user.
    pub displayed_entries: Vec<SafariImportEntry>,
    /// Possibly not set, name of file that user has chosen for the import.
    pub file_name: String,
}

impl Default for SafariImportResults {
    fn default() -> Self {
        SafariImportResults {
            status: SafariImportResultsStatus::None,
            number_imported: 0,
            displayed_entries: Vec::new(),
            file_name: String::new(),
        }
    }
}

/// يقابل `SafariImportResults::Status` بقيمه الرقمية حرفيًا.
// Matches api::passwords_private::SafariImportResultsStatus.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(i32)]
pub enum SafariImportResultsStatus {
    /// Should not be used.
    None = 0,
    /// Any other error state.
    UnknownError = 1,
    /// Data was fully or partially imported.
    Success = 2,
    /// Failed to read provided file.
    IoError = 3,
    /// Header is missing, invalid or could not be read.
    BadFormat = 4,
    /// File selection dismissed.
    Dismissed = 5,
    /// Size of the chosen file exceeds the limit.
    MaxFileSize = 6,
    /// User has already started the import flow in a different window.
    ImportAlreadyActive = 7,
    /// User tried to import too many passwords from one file.
    NumPasswordsExceeded = 8,
    /// Conflicts found and they need to be resolved by the user.
    Conflicts = 9,
}

impl SafariImportResultsStatus {
    /// يقابل `kMaxValue = CONFLICTS`.
    pub const K_MAX_VALUE: SafariImportResultsStatus = SafariImportResultsStatus::Conflicts;
}

#[cfg(test)]
mod tests {
    use super::*;

    /// لا اختبار أصلي؛ اختبارنا على قيم حالة المدخل بترتيب
    /// الأصل، بما فيه تخطي 5 المهملة.
    #[test]
    fn entry_status_values_in_order() {
        let values = [
            SafariImportEntryStatus::None as i32,
            SafariImportEntryStatus::UnknownError as i32,
            SafariImportEntryStatus::MissingPassword as i32,
            SafariImportEntryStatus::MissingUrl as i32,
            SafariImportEntryStatus::InvalidUrl as i32,
            SafariImportEntryStatus::LongUrl as i32,
            SafariImportEntryStatus::LongPassword as i32,
            SafariImportEntryStatus::LongUsername as i32,
            SafariImportEntryStatus::ConflictProfile as i32,
            SafariImportEntryStatus::ConflictAccount as i32,
            SafariImportEntryStatus::LongNote as i32,
            SafariImportEntryStatus::LongConcatenatedNote as i32,
            SafariImportEntryStatus::Valid as i32,
        ];
        assert_eq!(values, [0, 1, 2, 3, 4, 6, 7, 8, 9, 10, 11, 12, 13]);
        assert_eq!(
            SafariImportEntryStatus::K_MAX_VALUE,
            SafariImportEntryStatus::Valid
        );
    }

    /// لا اختبار أصلي؛ اختبارنا على قيم حالة النتائج بترتيب
    /// الأصل.
    #[test]
    fn results_status_values_in_order() {
        let values = [
            SafariImportResultsStatus::None as i32,
            SafariImportResultsStatus::UnknownError as i32,
            SafariImportResultsStatus::Success as i32,
            SafariImportResultsStatus::IoError as i32,
            SafariImportResultsStatus::BadFormat as i32,
            SafariImportResultsStatus::Dismissed as i32,
            SafariImportResultsStatus::MaxFileSize as i32,
            SafariImportResultsStatus::ImportAlreadyActive as i32,
            SafariImportResultsStatus::NumPasswordsExceeded as i32,
            SafariImportResultsStatus::Conflicts as i32,
        ];
        assert_eq!(values, [0, 1, 2, 3, 4, 5, 6, 7, 8, 9]);
        assert_eq!(
            SafariImportResultsStatus::K_MAX_VALUE,
            SafariImportResultsStatus::Conflicts
        );
    }

    /// لا اختبار أصلي؛ اختبارنا على افتراضيات الأصل:
    /// المدخل `UNKNOWN_ERROR` و`id = 0`، والنتائج `NONE`
    /// و`number_imported = 0` وقائمة فارغة.
    #[test]
    fn defaults_match_original() {
        let entry = SafariImportEntry::default();
        assert_eq!(entry.status, SafariImportEntryStatus::UnknownError);
        assert_eq!(entry.url, "");
        assert_eq!(entry.username, "");
        assert_eq!(entry.password, "");
        assert_eq!(entry.id, 0);

        let results = SafariImportResults::default();
        assert_eq!(results.status, SafariImportResultsStatus::None);
        assert_eq!(results.number_imported, 0);
        assert!(results.displayed_entries.is_empty());
        assert_eq!(results.file_name, "");
    }
}
