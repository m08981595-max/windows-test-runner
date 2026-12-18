// Copyright (c) 2025 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! أنواع mojom الخاصة بـBrave Account — ترجمة حرفية إلى
//! Rust من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملف: `components/brave_account/mojom/brave_account.mojom`
//! (module `brave_account.mojom`). المترجم هو تعريفات
//! الأنواع فقط (enums وunions وstructs) بترتيب الأصل
//! وقيمها وتعليقاتها؛ الواجهات الخمس
//! (`AuthenticationObserver` و`Authentication` و
//! `DialogController` و`DialogOpener` و`SettingsOpener`)
//! وأنواع النتائج/الأخطاء المستوردة من ملفات mojom
//! الفرعية السبعة لم تُترجم (عيب مطابقة صريح في وثيقة
//! الموجة)، فلا تُدّعى قدرة مصادقة من هذه الوحدة.
//!
//! لا اختبار أصلي لهذه الوحدة في اللقطة؛ اختبار أسفل
//! الملف من عندنا على القيم المحفوظة في Preferences
//! والترتيب كما هي.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - توليد mojom (تسلسل IPC وفحص القيم عند الاستقبال
//!   وقيم الأنواع الافتراضية المولّدة) عند حد الربط
//!   بـChromium؛ القيم العددية هنا هي قيم mojom نفسها
//!   (`int32`). الاستثناء الوحيد `Service::K_MAX_VALUE`
//!   لأنه مستعمل في الأصل نفسه
//!   (`brave_account_utils.h` static_assert)؛ مقابلاته
//!   لبقية الـenums عند حد الربط.
// - `SettingsPage::kGetStarted` مشروط في الأصل بـ
//!   `[EnableIf=is_desktop]`؛ الشرط وقت توليد mojom،
//!   والمعدِّد موجود هنا دائمًا وقيمته 2 كما على سطح
//!   المكتب، وغيابه على غيره عند حد الربط.

// These enum values are persisted to Preferences. Never reorder, repurpose,
// or recycle a value — only append new ones with the next unused number.
// When removing an enumerator, leave its number reserved as a comment.
/// يقابل `LoggedOutVerificationIntent`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(i32)]
pub enum LoggedOutVerificationIntent {
    /// يقابل `kRegistration = 0`.
    KRegistration = 0,
    /// يقابل `kResetPassword = 1`.
    KResetPassword = 1,
}

// These enum values are persisted to Preferences. Never reorder, repurpose,
// or recycle a value — only append new ones with the next unused number.
// When removing an enumerator, leave its number reserved as a comment.
/// يقابل `LoggedInVerificationIntent`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(i32)]
pub enum LoggedInVerificationIntent {
    /// يقابل `kChangePassword = 0`.
    KChangePassword = 0,
}

/// يقابل union `VerificationIntent` بحقليه بترتيب الأصل.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum VerificationIntent {
    /// يقابل `logged_out_intent`.
    LoggedOutIntent(LoggedOutVerificationIntent),
    /// يقابل `logged_in_intent`.
    LoggedInIntent(LoggedInVerificationIntent),
}

/// يقابل struct `LoggedOutVerification` بحقليه بترتيب
/// الأصل.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct LoggedOutVerification {
    pub intent: LoggedOutVerificationIntent,
    // The verified email - empty until the email is verified.
    pub verified_email: String,
}

/// يقابل struct `LoggedInVerification` بحقليه بترتيب
/// الأصل.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct LoggedInVerification {
    pub intent: LoggedInVerificationIntent,
    // The verified email - empty until the email is verified.
    pub verified_email: String,
}

/// يقابل struct `LoggedOutState`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct LoggedOutState {
    pub verification: Option<LoggedOutVerification>,
}

/// يقابل struct `LoggedInState` بحقليه بترتيب الأصل.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct LoggedInState {
    pub email: String,
    pub verification: Option<LoggedInVerification>,
}

/// يقابل union `AccountState` بحقليه بترتيب الأصل.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum AccountState {
    /// يقابل `logged_out`.
    LoggedOut(LoggedOutState),
    /// يقابل `logged_in`.
    LoggedIn(LoggedInState),
}

// Services that depend on Brave Account.
// Note: do not assign explicit values to enumerators,
// as kMaxValue is used to validate that all services are handled.
/// يقابل `Service`. بلا قيم صريحة في الأصل، فالقيم
/// ضمنية بترتيب الإعلان: 0 ثم 1 ثم 2 ثم 3.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(i32)]
pub enum Service {
    /// يقابل `kAccounts`.
    KAccounts,
    /// يقابل `kEmailAliases`.
    KEmailAliases,
    /// يقابل `kPremium`.
    KPremium,
    /// يقابل `kSync`.
    KSync,
}

impl Service {
    /// يقابل `mojom::Service::kMaxValue` المولّد من mojom:
    /// آخر معدِّد معلن.
    pub const K_MAX_VALUE: Service = Service::KSync;
}

// What the page was opened to do.
/// يقابل `DialogMode`. بلا قيم صريحة في الأصل، فالقيم
/// ضمنية بترتيب الإعلان: 0 ثم 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(i32)]
pub enum DialogMode {
    // The page follows account state, showing whichever dialog it calls for.
    /// يقابل `kDefault`.
    KDefault,
    // The page only ever shows the account deletion dialog. It closes as soon
    // as the account leaves a plain logged-in state - which is how it closes
    // once deletion succeeds.
    /// يقابل `kAccountDeletion`.
    KAccountDeletion,
}

/// يقابل `SettingsPage`. بلا قيم صريحة في الأصل، فالقيم
/// ضمنية بترتيب الإعلان: 0 ثم 1 ثم 2. المعدِّد الثالث
/// مشروط بـ`[EnableIf=is_desktop]` (انظر رأس الملف).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(i32)]
pub enum SettingsPage {
    /// يقابل `kBraveAccount`.
    KBraveAccount,
    /// يقابل `kEmailAliases`.
    KEmailAliases,
    /// يقابل `kGetStarted` (`[EnableIf=is_desktop]`).
    KGetStarted,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// لا اختبار أصلي؛ اختبارنا على القيم العددية بترتيب
    /// الإعلان كما هي، ومنها المحفوظة في Preferences.
    #[test]
    fn enum_values_in_declaration_order() {
        assert_eq!(LoggedOutVerificationIntent::KRegistration as i32, 0);
        assert_eq!(LoggedOutVerificationIntent::KResetPassword as i32, 1);
        assert_eq!(LoggedInVerificationIntent::KChangePassword as i32, 0);

        assert_eq!(Service::KAccounts as i32, 0);
        assert_eq!(Service::KEmailAliases as i32, 1);
        assert_eq!(Service::KPremium as i32, 2);
        assert_eq!(Service::KSync as i32, 3);
        assert_eq!(Service::K_MAX_VALUE, Service::KSync);

        assert_eq!(DialogMode::KDefault as i32, 0);
        assert_eq!(DialogMode::KAccountDeletion as i32, 1);

        assert_eq!(SettingsPage::KBraveAccount as i32, 0);
        assert_eq!(SettingsPage::KEmailAliases as i32, 1);
        assert_eq!(SettingsPage::KGetStarted as i32, 2);
    }
}
