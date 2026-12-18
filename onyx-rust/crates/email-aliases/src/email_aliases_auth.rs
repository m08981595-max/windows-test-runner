// Copyright (c) 2025 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! مصادقة مكوّن email_aliases — ترجمة حرفية إلى Rust من brave-core
//! (MPL 2.0)، commit `94b90e57081f23ad4fed2e803cd5f06a5708a85b`
//! (1.104.1)، الملفات:
//! - `components/email_aliases/email_aliases_auth.h`
//! - `components/email_aliases/email_aliases_auth.cc`
//!
//! `EmailAliasesAuth` في الأصل مراقب
//! `brave_account::mojom::AuthenticationObserver` يملك
//! `mojo::Remote<Authentication>` و`mojo::Receiver<...>` ورد نداء
//! `base::RepeatingClosure`. نقل mojo وربط الـremote/receiver
//! وخدمة الحساب نفسها حدود في [`crate::bounds`] وعيب EALIAS-04 في
//! `docs/WAVE12-EMAIL-ALIASES-AR.md`؛ المترجم هنا حالة البريد
//! وقرارات الفروع بترتيب الأصل. مواضع `CHECK` الثلاثة في هذا
//! الملف إيقاف فوري كما الأصل (بندا 19/20) ومختبرة `should_panic`
//! أسفله؛ لا اختبار أصلي لهذه الوحدة.

use crate::bounds::{
    AccountState, GetServiceTokenClientError, GetServiceTokenClientErrorCode, GetServiceTokenError,
    Service, TokenResult,
};

/// `brave_account::mojom::Authentication::GetServiceTokenCallback`:
/// رد نداء مرة واحدة بنتيجة التوكن.
pub type GetServiceTokenCallback = Box<dyn FnOnce(TokenResult)>;

/// حد ربط `brave_account::mojom::Authentication` بقدر استعمال هذا
/// المكوّن: الارتباط (`operator bool` على الـremote)، و
/// `AddObserver`، و`GetServiceToken`. النقل والخدمة نفسها عيب
/// EALIAS-04.
pub trait Authentication {
    /// `brave_account_auth_` في شرط `CHECK`/فرع `GetServiceToken`.
    fn is_bound(&self) -> bool;
    /// `brave_account_auth_->AddObserver(receiver_.BindNewPipeAndPassRemote())`.
    fn add_observer(&mut self);
    /// `brave_account_auth_->GetServiceToken(service, callback)`.
    fn get_service_token(&mut self, service: Service, callback: GetServiceTokenCallback);
}

/// `EmailAliasesAuth::OnChangedCallback` (`base::RepeatingClosure`).
pub type OnChangedCallback = Box<dyn FnMut()>;

/// `class EmailAliasesAuth` بحقوله بترتيب الأصل بقدر الترجمة:
/// الـremote، رد النداء، `auth_email_`؛ الـreceiver حد نقل.
pub struct EmailAliasesAuth<A: Authentication> {
    brave_account_auth: Option<A>,
    on_changed: Option<OnChangedCallback>,
    auth_email: String,
}

impl<A: Authentication> EmailAliasesAuth<A> {
    /// المنشئ كما الأصل بترتيبه: `CHECK(brave_account_auth_)` ثم
    /// `CHECK(on_changed_)`، ثم ضبط معالج الانفصال (حد نقل؛
    /// `OnDisconnect` مترجمة أدناه)، ثم `AddObserver`.
    /// الاستحالة الموثقة: المنادي الوحيد في المكوّن
    /// (`EmailAliasesService`) يمرر remote مربوطًا ورد نداء مربوطًا
    /// بـ`base::BindRepeating`؛ غياب أيٍّ منهما خطأ برمجي لا حالة
    /// تشغيل عادية، فالإيقاف الفوري كما الأصل (بندا 19/20).
    pub fn new(brave_account_auth: Option<A>, on_changed: Option<OnChangedCallback>) -> Self {
        assert!(
            brave_account_auth
                .as_ref()
                .map(|auth| auth.is_bound())
                .unwrap_or(false),
            "CHECK(brave_account_auth_)"
        );
        assert!(on_changed.is_some(), "CHECK(on_changed_)");
        let mut auth = Self {
            brave_account_auth,
            on_changed,
            auth_email: String::new(),
        };
        if let Some(remote) = auth.brave_account_auth.as_mut() {
            remote.add_observer();
        }
        auth
    }

    /// `IsAuthenticated()`: `return !auth_email_.empty();`
    pub fn is_authenticated(&self) -> bool {
        !self.auth_email.is_empty()
    }

    /// `GetAuthEmail()`: `return auth_email_;`
    pub fn get_auth_email(&self) -> &str {
        &self.auth_email
    }

    /// `GetServiceToken(callback)` بفرعي الأصل: مربوط فيفوض
    /// `Service::kEmailAliases`، وإلا رد فوري بخطأ عميل
    /// `kUnexpected` (مع TODO الأصل:
    /// https://github.com/brave/brave-browser/issues/54976).
    /// خطأ عادي كما الأصل بلا إيقاف.
    pub fn get_service_token(&mut self, callback: GetServiceTokenCallback) {
        let bound = self
            .brave_account_auth
            .as_ref()
            .map(|auth| auth.is_bound())
            .unwrap_or(false);
        if bound {
            if let Some(remote) = self.brave_account_auth.as_mut() {
                remote.get_service_token(Service::EmailAliases, callback);
            }
        } else {
            callback(Err(GetServiceTokenError::ClientError(
                GetServiceTokenClientError {
                    error_code: GetServiceTokenClientErrorCode::Unexpected,
                },
            )));
        }
    }

    /// `OnDisconnect()` بترتيب الأصل: `brave_account_auth_.reset()`
    /// ثم `auth_email_.clear()` ثم `on_changed_.Run()`.
    pub fn on_disconnect(&mut self) {
        self.brave_account_auth = None;
        self.auth_email.clear();
        self.run_on_changed();
    }

    /// `OnAccountStateChanged(state)`:
    /// `CHECK(state)` ثم
    /// `auth_email_ = state->is_logged_in() ?
    /// state->get_logged_in()->email : std::string{}` ثم
    /// `on_changed_.Run()`. الاستحالة الموثقة: mojo لا يسلم
    /// `AccountStatePtr` فارغًا لمراقب مربوط؛ الفراغ خطأ برمجي
    /// فالإيقاف كما الأصل (بندا 19/20).
    pub fn on_account_state_changed(&mut self, state: Option<AccountState>) {
        assert!(state.is_some(), "CHECK(state)");
        if let Some(state) = state {
            self.auth_email = if state.is_logged_in() {
                state
                    .get_logged_in()
                    .map(|logged_in| logged_in.email.clone())
                    .unwrap_or_default()
            } else {
                String::new()
            };
        }
        self.run_on_changed();
    }

    fn run_on_changed(&mut self) {
        if let Some(on_changed) = self.on_changed.as_mut() {
            on_changed();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bounds::{GetServiceTokenResult, LoggedInState, LoggedOutState};
    use std::cell::RefCell;
    use std::rc::Rc;

    struct FakeAuthentication {
        bound: bool,
        observers_added: usize,
        token_requests: Vec<Service>,
    }

    impl Authentication for FakeAuthentication {
        fn is_bound(&self) -> bool {
            self.bound
        }
        fn add_observer(&mut self) {
            self.observers_added += 1;
        }
        fn get_service_token(&mut self, service: Service, callback: GetServiceTokenCallback) {
            self.token_requests.push(service);
            callback(Ok(GetServiceTokenResult {
                service_token: "email-aliases-token".to_string(),
            }));
        }
    }

    fn make_auth() -> (EmailAliasesAuth<FakeAuthentication>, Rc<RefCell<usize>>) {
        let changes = Rc::new(RefCell::new(0usize));
        let counter = Rc::clone(&changes);
        let auth = EmailAliasesAuth::new(
            Some(FakeAuthentication {
                bound: true,
                observers_added: 0,
                token_requests: Vec::new(),
            }),
            Some(Box::new(move || {
                *counter.borrow_mut() += 1;
            })),
        );
        (auth, changes)
    }

    #[test]
    fn account_state_drives_authentication() {
        let (mut auth, changes) = make_auth();
        assert!(!auth.is_authenticated());
        assert_eq!(auth.get_auth_email(), "");

        auth.on_account_state_changed(Some(AccountState::LoggedIn(LoggedInState {
            email: "test@login.com".to_string(),
            has_verification: false,
        })));
        assert!(auth.is_authenticated());
        assert_eq!(auth.get_auth_email(), "test@login.com");
        assert_eq!(*changes.borrow(), 1);

        auth.on_account_state_changed(Some(AccountState::LoggedOut(LoggedOutState::default())));
        assert!(!auth.is_authenticated());
        assert_eq!(auth.get_auth_email(), "");
        assert_eq!(*changes.borrow(), 2);
    }

    #[test]
    fn disconnect_clears_email_and_notifies() {
        let (mut auth, changes) = make_auth();
        auth.on_account_state_changed(Some(AccountState::LoggedIn(LoggedInState {
            email: "test@login.com".to_string(),
            has_verification: false,
        })));
        auth.on_disconnect();
        assert!(!auth.is_authenticated());
        assert_eq!(auth.get_auth_email(), "");
        assert_eq!(*changes.borrow(), 2);
    }

    #[test]
    fn service_token_delegates_with_email_aliases_service() {
        let (mut auth, _changes) = make_auth();
        let result = Rc::new(RefCell::new(None));
        let sink = Rc::clone(&result);
        auth.get_service_token(Box::new(move |token| {
            *sink.borrow_mut() = Some(token);
        }));
        assert_eq!(
            *result.borrow(),
            Some(Ok(GetServiceTokenResult {
                service_token: "email-aliases-token".to_string()
            }))
        );
    }

    #[test]
    fn service_token_after_disconnect_is_unexpected_client_error() {
        let (mut auth, _changes) = make_auth();
        auth.on_disconnect();
        let result = Rc::new(RefCell::new(None));
        let sink = Rc::clone(&result);
        auth.get_service_token(Box::new(move |token| {
            *sink.borrow_mut() = Some(token);
        }));
        assert_eq!(
            *result.borrow(),
            Some(Err(GetServiceTokenError::ClientError(
                GetServiceTokenClientError {
                    error_code: GetServiceTokenClientErrorCode::Unexpected
                }
            )))
        );
    }

    /// CHECK(brave_account_auth_) في المنشئ.
    #[test]
    #[should_panic(expected = "CHECK(brave_account_auth_)")]
    fn check_brave_account_auth_bound() {
        let _auth: EmailAliasesAuth<FakeAuthentication> =
            EmailAliasesAuth::new(None, Some(Box::new(|| {})));
    }

    /// CHECK(brave_account_auth_) بremote موجود غير مربوط
    /// (`operator bool` على `mojo::Remote` في الأصل)، لا بغيابه فقط.
    #[test]
    #[should_panic(expected = "CHECK(brave_account_auth_)")]
    fn check_brave_account_auth_unbound() {
        let _auth = EmailAliasesAuth::new(
            Some(FakeAuthentication {
                bound: false,
                observers_added: 0,
                token_requests: Vec::new(),
            }),
            Some(Box::new(|| {})),
        );
    }

    /// CHECK(on_changed_) في المنشئ.
    #[test]
    #[should_panic(expected = "CHECK(on_changed_)")]
    fn check_on_changed_present() {
        let _auth = EmailAliasesAuth::new(
            Some(FakeAuthentication {
                bound: true,
                observers_added: 0,
                token_requests: Vec::new(),
            }),
            None,
        );
    }

    /// CHECK(state) في OnAccountStateChanged.
    #[test]
    #[should_panic(expected = "CHECK(state)")]
    fn check_state_present() {
        let (mut auth, _changes) = make_auth();
        auth.on_account_state_changed(None);
    }
}
