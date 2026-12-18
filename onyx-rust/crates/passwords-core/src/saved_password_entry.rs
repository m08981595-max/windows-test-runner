// Copyright 2017 The Chromium Authors
// Use of this source code is governed by a BSD-style license that can be
// found in the LICENSE file.

// Copyright (c) 2025 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! مدخل كلمة مرور محفوظة في إعدادات Android — ترجمة
//! حرفية إلى Rust من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملف:
//! `browser/password_manager/android/java/src/org/chromium/chrome/browser/password_manager/settings/SavedPasswordEntry.java`
//!
//! الحقول الأربعة النهائية ومنشئها وملحقاتها بترتيب الأصل
//! حرفيًا، بما فيه اسم `getUserName` بحرفه الكبير.
//!
//! لا اختبار أصلي لهذه الوحدة في اللقطة؛ اختبار أسفل
//! الملف من عندنا على الحقول كما هي.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `@NullMarked` في الأصل: الحقول غير فارغة، يقابلها
//!   `String` غير الاختيارية هنا؛ ربط JNI عند حد الربط
//!   (PWD-16).

// A class representing information about a saved password entry in Chrome's settngs.
//
// Note: This could be a nested class in the PasswordManagerHandler interface, but that would
// mean that PasswordUiView, which implements that interface and references SavedPasswordEntry in
// some of its JNI-registered methods, would need an explicit import of PasswordManagerHandler. That
// again would violate our presubmit checks, and https://crbug.com/424792 indicates that the
// preferred solution is to move the nested class to top-level.
/// يقابل `SavedPasswordEntry` النهائية في الأصل.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedPasswordEntry {
    url: String,
    origin_url: String,
    name: String,
    password: String,
}

impl SavedPasswordEntry {
    /// يقابل المنشئ `(url, originUrl, name, password)`
    /// بترتيبه.
    pub fn new(url: String, origin_url: String, name: String, password: String) -> Self {
        SavedPasswordEntry {
            url,
            origin_url,
            name,
            password,
        }
    }

    /// يقابل `getUrl()`.
    pub fn get_url(&self) -> &str {
        &self.url
    }

    /// يقابل `getOriginUrl()`.
    pub fn get_origin_url(&self) -> &str {
        &self.origin_url
    }

    /// يقابل `getUserName()`.
    pub fn get_user_name(&self) -> &str {
        &self.name
    }

    /// يقابل `getPassword()`.
    pub fn get_password(&self) -> &str {
        &self.password
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// لا اختبار أصلي؛ اختبارنا على الحقول الأربعة بترتيب
    /// المنشئ كما في الأصل.
    #[test]
    fn fields_in_constructor_order() {
        let entry = SavedPasswordEntry::new(
            "https://example.com/login".to_string(),
            "https://example.com".to_string(),
            "user".to_string(),
            "secret".to_string(),
        );
        assert_eq!(entry.get_url(), "https://example.com/login");
        assert_eq!(entry.get_origin_url(), "https://example.com");
        assert_eq!(entry.get_user_name(), "user");
        assert_eq!(entry.get_password(), "secret");
    }
}
