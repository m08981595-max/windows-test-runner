// Copyright 2023 The Chromium Authors
// Use of this source code is governed by a BSD-style license that can be
// found in the LICENSE file.

// Copyright (c) 2025 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! مراقب قائمة كلمات المرور في إعدادات Android — ترجمة
//! حرفية إلى Rust من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملف:
//! `browser/password_manager/android/java/src/org/chromium/chrome/browser/password_manager/settings/PasswordListObserver.java`
//!
//! الواجهة بعمليتيها وترتيبهما وتعليقيهما حرفيًا.
//!
//! لا اختبار أصلي لهذه الوحدة في اللقطة؛ اختبار أسفل
//! الملف من عندنا على تمرير العددين كما هما.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - ربط JNI ومستدعو الواجهة في واجهة Android عند حد
//!   الربط (PWD-16).

// An interface which a client can use to listen to changes to password and password exception
// lists.
/// يقابل واجهة `PasswordListObserver`.
pub trait PasswordListObserver {
    // Called when passwords list is updated.
    //
    // @param count Number of entries in the password list.
    /// يقابل `passwordListAvailable(count)`.
    fn password_list_available(&self, count: i32);

    // Called when password exceptions list is updated.
    //
    // @param count Number of entries in the password exception list.
    /// يقابل `passwordExceptionListAvailable(count)`.
    fn password_exception_list_available(&self, count: i32);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    struct FakeObserver {
        passwords: Cell<Option<i32>>,
        exceptions: Cell<Option<i32>>,
    }

    impl PasswordListObserver for FakeObserver {
        fn password_list_available(&self, count: i32) {
            self.passwords.set(Some(count));
        }

        fn password_exception_list_available(&self, count: i32) {
            self.exceptions.set(Some(count));
        }
    }

    /// لا اختبار أصلي؛ اختبارنا على تمرير العددين إلى
    /// العمليتين كما هما.
    #[test]
    fn counts_pass_through() {
        let observer = FakeObserver {
            passwords: Cell::new(None),
            exceptions: Cell::new(None),
        };
        observer.password_list_available(12);
        observer.password_exception_list_available(3);
        assert_eq!(observer.passwords.get(), Some(12));
        assert_eq!(observer.exceptions.get(), Some(3));
    }
}
