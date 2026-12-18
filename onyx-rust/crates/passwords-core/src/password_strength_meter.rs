/* Copyright (c) 2025 The Brave Authors. All rights reserved.
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this file,
 * You can obtain one at https://mozilla.org/MPL/2.0/. */

//! مقياس قوة كلمة المرور — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفات:
//! - `components/password_strength_meter/password_strength_meter.mojom`
//! - `components/password_strength_meter/password_strength_meter.h`
//! - `components/password_strength_meter/password_strength_meter.cc`
//!
//! واجهة mojom بعمليتها الوحيدة، والتنفيذ الذي يفوّض إلى
//! `password_manager::GetPasswordStrength` ويمرر نتيجته إلى
//! رد النداء كما هي، و`BindInterface` الذي يسلّم التنفيذ
//! إلى مستقبِل mojo ذاتي الملكية — بترتيب الأصل حرفيًا.
//!
//! لا اختبار أصلي لهذه الوحدة في اللقطة؛ اختبارات أسفل
//! الملف من عندنا على التفويض والربط كما هما، ببدائل
//! حدود لا تدّعي أنها تنفيذ Chromium.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - حساب القوة نفسه في Chromium
//!   (`components/password_manager/core/browser/ui/weak_check_utility.h`،
//!   ليست في اللقطة): حد [`WeakCheckUtility`] بالعملية
//!   المستدعاة فقط، ولا يُخترع حساب هنا (PWD-06).
//! - mojo (`PendingReceiver` و`MakeSelfOwnedReceiver`
//!   وتوليد روابط mojom و`webui_module_path = "/"` في
//!   `BUILD.gn`): حدود رمزية بأسماء الأصل، والنقل الفعلي
//!   عند حد الربط بـChromium (PWD-07).

/// حد `password_manager::GetPasswordStrength` من
/// `weak_check_utility.h` في Chromium بقدر ما يستدعيه
/// هذا الملف.
pub trait WeakCheckUtility {
    /// يقابل `password_manager::GetPasswordStrength(password)`.
    fn get_password_strength(&self, password: &str) -> i32;
}

/// يقابل واجهة `password_strength_meter.mojom::PasswordStrengthMeter`:
/// `GetPasswordStrength(string password) => (int32 strength)`.
pub trait PasswordStrengthMeter {
    /// يقابل `GetPasswordStrength(password, callback)`.
    fn get_password_strength(&self, password: &str, callback: Box<dyn FnOnce(i32)>);
}

/// يقابل `PasswordStrengthMeterImpl` في النطاق المجهول:
/// غير قابل للنسخ أو الإسناد في الأصل، وهنا لا يشتق
/// `Clone` ولا `Copy`.
pub struct PasswordStrengthMeterImpl<'a> {
    weak_check_utility: &'a dyn WeakCheckUtility,
}

impl<'a> PasswordStrengthMeterImpl<'a> {
    /// يقابل المنشئ الافتراضي؛ حد حساب القوة يصل من حد
    /// الربط لأن الدالة العالمية في Chromium.
    pub fn new(weak_check_utility: &'a dyn WeakCheckUtility) -> Self {
        PasswordStrengthMeterImpl { weak_check_utility }
    }
}

impl PasswordStrengthMeter for PasswordStrengthMeterImpl<'_> {
    fn get_password_strength(&self, password: &str, callback: Box<dyn FnOnce(i32)>) {
        // std::move(callback).Run(
        //     password_manager::GetPasswordStrength(password));
        callback(self.weak_check_utility.get_password_strength(password));
    }
}

/// حد `mojo::PendingReceiver<mojom::PasswordStrengthMeter>`
/// الرمزي؛ النقل الفعلي عند حد الربط.
pub struct PendingReceiver {
    _private: (),
}

impl PendingReceiver {
    /// بناء عند حد الربط فقط؛ لا مقابل له في الأصل حيث
    /// يصل المستقبِل من mojo.
    pub fn from_boundary() -> Self {
        PendingReceiver { _private: () }
    }
}

/// حد `mojo::MakeSelfOwnedReceiver` بقدر ما يستدعيه
/// `BindInterface`.
pub trait MojoBindings {
    /// يقابل
    /// `mojo::MakeSelfOwnedReceiver(std::make_unique<PasswordStrengthMeterImpl>(), std::move(pending_receiver))`.
    fn make_self_owned_receiver(
        &self,
        implementation: PasswordStrengthMeterImpl<'_>,
        pending_receiver: PendingReceiver,
    );
}

/// يقابل `password_strength_meter::BindInterface(pending_receiver)`.
pub fn bind_interface(
    mojo_bindings: &dyn MojoBindings,
    weak_check_utility: &dyn WeakCheckUtility,
    pending_receiver: PendingReceiver,
) {
    mojo_bindings.make_self_owned_receiver(
        PasswordStrengthMeterImpl::new(weak_check_utility),
        pending_receiver,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;

    /// بديل حد يثبت التفويض فقط؛ ليس حساب قوة Chromium.
    struct FakeWeakCheckUtility {
        strength: i32,
        last_password: RefCell<Option<String>>,
    }

    impl WeakCheckUtility for FakeWeakCheckUtility {
        fn get_password_strength(&self, password: &str) -> i32 {
            *self.last_password.borrow_mut() = Some(password.to_string());
            self.strength
        }
    }

    /// لا اختبار أصلي؛ اختبارنا على أن التنفيذ يمرر كلمة
    /// المرور كما هي ويعيد نتيجة الحد إلى رد النداء كما هي.
    #[test]
    fn get_password_strength_delegates_and_runs_callback() {
        let weak_check = FakeWeakCheckUtility {
            strength: 3,
            last_password: RefCell::new(None),
        };
        let meter = PasswordStrengthMeterImpl::new(&weak_check);
        let received = Rc::new(Cell::new(None));
        let received_clone = Rc::clone(&received);
        meter.get_password_strength(
            "correct horse battery staple",
            Box::new(move |strength| received_clone.set(Some(strength))),
        );
        assert_eq!(
            weak_check.last_password.borrow().as_deref(),
            Some("correct horse battery staple")
        );
        assert_eq!(received.get(), Some(3));
    }

    struct FakeMojoBindings {
        bound: Cell<bool>,
    }

    impl MojoBindings for FakeMojoBindings {
        fn make_self_owned_receiver(
            &self,
            implementation: PasswordStrengthMeterImpl<'_>,
            _pending_receiver: PendingReceiver,
        ) {
            // التنفيذ المسلَّم يعمل: يفوّض إلى حد حساب القوة.
            let received = Rc::new(Cell::new(None));
            let received_clone = Rc::clone(&received);
            implementation.get_password_strength(
                "pw",
                Box::new(move |strength| received_clone.set(Some(strength))),
            );
            assert_eq!(received.get(), Some(1));
            self.bound.set(true);
        }
    }

    /// لا اختبار أصلي؛ اختبارنا على أن `BindInterface`
    /// يسلّم تنفيذًا عاملًا والمستقبِل إلى حد mojo.
    #[test]
    fn bind_interface_hands_implementation_to_mojo() {
        let weak_check = FakeWeakCheckUtility {
            strength: 1,
            last_password: RefCell::new(None),
        };
        let bindings = FakeMojoBindings {
            bound: Cell::new(false),
        };
        bind_interface(&bindings, &weak_check, PendingReceiver::from_boundary());
        assert!(bindings.bound.get());
    }
}
