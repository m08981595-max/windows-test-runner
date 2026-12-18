// Copyright (c) 2019 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! أسماء prefs الخاصة بكلمات المرور والملء التلقائي — ترجمة
//! حرفية إلى Rust من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملف: `components/constants/pref_names.h`، الثابتان
//! الأولان في الملف بترتيبهما وقيمتيهما حرفيًا.
//!
//! لا اختبار أصلي لهذه الوحدة في اللقطة؛ اختبار أسفل الملف
//! من عندنا على القيمتين والترتيب كما هما. اختبار
//! `browser/password_manager/brave_password_manager_client_unittest.cc`
//! يفحص أن `kBravePasswordManagerFillEnabled` افتراضيه
//! `true` وأن إطفاءه يوقف الملء والحفظ في عميل Chromium،
//! لكن تسجيل الـpref والعميل نفسه خارج هذه الوحدة (انظر
//! عيب PWD-02 في `docs/WAVE8-PASSWORDS-AR.md`) فلا يُعكس
//! هنا كأنه مثبت.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - بقية ثوابت `components/constants/pref_names.h` تخص
//!   مكونات أخرى ولم تُترجم في هذا المسار؛ المترجم هنا
//!   ثابتا كلمات المرور والملء التلقائي فقط (PWD-01).
//! - تسجيل الـprefين وقراءتهما عند حدود `PrefService` في
//!   الوحدات المستدعية، لا هنا.

/// يقابل `kBraveAutofillPrivateWindows`.
pub const K_BRAVE_AUTOFILL_PRIVATE_WINDOWS: &str = "brave.autofill_private_windows";

/// يقابل `kBravePasswordManagerFillEnabled`.
pub const K_BRAVE_PASSWORD_MANAGER_FILL_ENABLED: &str = "brave.password_manager.fill_enabled";

#[cfg(test)]
mod tests {
    use super::*;

    /// لا اختبار أصلي؛ اختبارنا على القيمتين بترتيب الأصل.
    #[test]
    fn pref_name_values_in_order() {
        let names = [
            K_BRAVE_AUTOFILL_PRIVATE_WINDOWS,
            K_BRAVE_PASSWORD_MANAGER_FILL_ENABLED,
        ];
        assert_eq!(
            names,
            [
                "brave.autofill_private_windows",
                "brave.password_manager.fill_enabled",
            ]
        );
    }
}
