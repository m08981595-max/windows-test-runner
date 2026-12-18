//! Account — مقابلنا الخاص: حساب واحد بخدمات تابعة
//! وتوكن لكل خدمة واستحقاقات، بنفس تدفقات الأصل
//! (تسجيل/تحقق OTP/دخول/خروج/إعادة تعيين/تغيير/حذف)
//! وأخطائه المصنفة. هنا خدمة هوية محلية مختبرة؛
//! الإنتاجي يحتاج OPAQUE وبريد نطاقنا ومزود دفع بحسابنا
//! (قرارات SVC-STUDY2) فلا يُدّعى قيامها. أسماء الخدمات
//! التابعة من كريت account الحالي عبر واجهته.

use crate::crypto::{ct_eq, derive_key, hex, hmac_sha256, password_hash};
use crate::ServiceId;
use std::collections::BTreeMap;

pub const OTP_TTL_SECS: i64 = 10 * 60;
pub const OTP_MAX_ATTEMPTS: u32 = 5;
pub const SESSION_TTL_SECS: i64 = 30 * 24 * 3600;
pub const SERVICE_TOKEN_TTL_SECS: i64 = 3600;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccountError {
    InvalidEmail,
    WeakPassword,
    EmailTaken,
    UnknownAccount,
    WrongPassword,
    NotVerified,
    BadOtp,
    OtpExpired,
    OtpLocked,
    BadSession,
    SessionExpired,
    WrongServiceToken,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccountState {
    SignedOut,
    PendingVerification,
    SignedIn,
}

struct Account {
    salt: Vec<u8>,
    password_hash: [u8; 32],
    verified: bool,
    otp_hash: Option<[u8; 32]>,
    otp_expiry: i64,
    otp_attempts: u32,
    entitlements: BTreeMap<String, i64>, // product -> expiry
}

struct Session {
    email: String,
    expiry: i64,
}

/// خدمة هوية مقابلنا (محلية). كلمة السر لا تُحفظ صريحة
/// ولا تظهر في أي توكن؛ توكن خدمة لا يفتح خدمة أخرى.
#[derive(Default)]
pub struct AccountService {
    accounts: BTreeMap<String, Account>,
    sessions: BTreeMap<String, Session>,
    server_key: [u8; 32],
}

impl AccountService {
    pub fn new(server_entropy: &[u8]) -> Self {
        Self {
            accounts: BTreeMap::new(),
            sessions: BTreeMap::new(),
            server_key: derive_key(server_entropy, "onyx-account/server"),
        }
    }

    pub fn valid_email(email: &str) -> bool {
        let mut parts = email.split('@');
        matches!((parts.next(), parts.next(), parts.next()),
            (Some(local), Some(domain), None)
            if !local.is_empty() && domain.contains('.') && !email.contains(' '))
    }

    pub fn password_strength(password: &str) -> u32 {
        let mut score = 0;
        if password.chars().count() >= 10 {
            score += 1;
        }
        if password.chars().any(|c| c.is_ascii_digit()) {
            score += 1;
        }
        if password.chars().any(|c| c.is_ascii_uppercase())
            && password.chars().any(|c| c.is_ascii_lowercase())
        {
            score += 1;
        }
        if password.chars().any(|c| !c.is_alphanumeric()) {
            score += 1;
        }
        score
    }

    /// تسجيل: يرجع رمز OTP ليُرسل ببريد نطاقنا عند قيامه
    /// (هنا يرجع للمنادي المحلي فقط، لا بريد مدّعى).
    pub fn register(
        &mut self,
        email: &str,
        password: &str,
        salt: &[u8],
        otp_entropy: &[u8],
        now: i64,
    ) -> Result<String, AccountError> {
        if !Self::valid_email(email) {
            return Err(AccountError::InvalidEmail);
        }
        if Self::password_strength(password) < 2 {
            return Err(AccountError::WeakPassword);
        }
        if self.accounts.contains_key(email) {
            return Err(AccountError::EmailTaken);
        }
        let otp = format!(
            "{:06}",
            u32::from_be_bytes([
                otp_entropy.first().copied().unwrap_or(0),
                otp_entropy.get(1).copied().unwrap_or(0),
                otp_entropy.get(2).copied().unwrap_or(0),
                otp_entropy.get(3).copied().unwrap_or(0),
            ]) % 1_000_000
        );
        self.accounts.insert(
            email.into(),
            Account {
                salt: salt.to_vec(),
                password_hash: password_hash(salt, password),
                verified: false,
                otp_hash: Some(hmac_sha256(&self.server_key, otp.as_bytes())),
                otp_expiry: now + OTP_TTL_SECS,
                otp_attempts: 0,
                entitlements: BTreeMap::new(),
            },
        );
        Ok(otp)
    }

    pub fn verify_otp(&mut self, email: &str, otp: &str, now: i64) -> Result<(), AccountError> {
        let account = self
            .accounts
            .get_mut(email)
            .ok_or(AccountError::UnknownAccount)?;
        if account.otp_attempts >= OTP_MAX_ATTEMPTS {
            return Err(AccountError::OtpLocked);
        }
        if now > account.otp_expiry {
            return Err(AccountError::OtpExpired);
        }
        let expected = account.otp_hash.ok_or(AccountError::BadOtp)?;
        if !ct_eq(&hmac_sha256(&self.server_key, otp.as_bytes()), &expected) {
            account.otp_attempts += 1;
            return Err(AccountError::BadOtp);
        }
        account.verified = true;
        account.otp_hash = None;
        Ok(())
    }

    pub fn sign_in(
        &mut self,
        email: &str,
        password: &str,
        session_entropy: &[u8],
        now: i64,
    ) -> Result<String, AccountError> {
        let account = self
            .accounts
            .get(email)
            .ok_or(AccountError::UnknownAccount)?;
        if !account.verified {
            return Err(AccountError::NotVerified);
        }
        if !ct_eq(
            &password_hash(&account.salt, password),
            &account.password_hash,
        ) {
            return Err(AccountError::WrongPassword);
        }
        let token = hex(&hmac_sha256(
            &self.server_key,
            &[session_entropy, email.as_bytes()].concat(),
        ));
        self.sessions.insert(
            token.clone(),
            Session {
                email: email.into(),
                expiry: now + SESSION_TTL_SECS,
            },
        );
        Ok(token)
    }

    pub fn sign_out(&mut self, session: &str) {
        self.sessions.remove(session);
    }

    fn session_email(&self, session: &str, now: i64) -> Result<&str, AccountError> {
        let s = self.sessions.get(session).ok_or(AccountError::BadSession)?;
        if now > s.expiry {
            return Err(AccountError::SessionExpired);
        }
        Ok(&s.email)
    }

    pub fn state(&self, session: Option<&str>, now: i64) -> AccountState {
        match session {
            Some(s) if self.session_email(s, now).is_ok() => AccountState::SignedIn,
            _ => AccountState::SignedOut,
        }
    }

    /// توكن خدمة تابعة ضيق النطاق والمدة، باسم الخدمة من
    /// كريت account الحالي.
    pub fn service_token(
        &self,
        session: &str,
        service: ServiceId,
        now: i64,
    ) -> Result<String, AccountError> {
        let email = self.session_email(session, now)?;
        let expiry = now + SERVICE_TOKEN_TTL_SECS;
        let mac = hex(&hmac_sha256(
            &self.server_key,
            format!("{email}:{}:{expiry}", service.key()).as_bytes(),
        ));
        Ok(format!("{}.{expiry}.{mac}", service.key()))
    }

    pub fn verify_service_token(
        &self,
        token: &str,
        service: ServiceId,
        email: &str,
        now: i64,
    ) -> Result<(), AccountError> {
        let mut parts = token.split('.');
        let (key, expiry, mac) = match (parts.next(), parts.next(), parts.next()) {
            (Some(k), Some(e), Some(m)) => (k, e, m),
            _ => return Err(AccountError::WrongServiceToken),
        };
        if key != service.key() {
            return Err(AccountError::WrongServiceToken);
        }
        let expiry: i64 = expiry
            .parse()
            .map_err(|_| AccountError::WrongServiceToken)?;
        if now > expiry {
            return Err(AccountError::SessionExpired);
        }
        let expected = hex(&hmac_sha256(
            &self.server_key,
            format!("{email}:{}:{expiry}", service.key()).as_bytes(),
        ));
        if ct_eq(expected.as_bytes(), mac.as_bytes()) {
            Ok(())
        } else {
            Err(AccountError::WrongServiceToken)
        }
    }

    pub fn change_password(
        &mut self,
        session: &str,
        old: &str,
        new: &str,
        now: i64,
    ) -> Result<(), AccountError> {
        let email = self.session_email(session, now)?.to_string();
        if Self::password_strength(new) < 2 {
            return Err(AccountError::WeakPassword);
        }
        let account = self.accounts.get_mut(&email).unwrap();
        if !ct_eq(&password_hash(&account.salt, old), &account.password_hash) {
            return Err(AccountError::WrongPassword);
        }
        account.password_hash = password_hash(&account.salt, new);
        Ok(())
    }

    /// استحقاق منتج مدفوع (Talk/VPN/...) بلا دفع مدّعى:
    /// المنح من بوابة دفعنا عند قيامها فقط.
    pub fn grant_entitlement(&mut self, email: &str, product: &str, expiry: i64) {
        if let Some(a) = self.accounts.get_mut(email) {
            a.entitlements.insert(product.into(), expiry);
        }
    }
    pub fn entitled(&self, email: &str, product: &str, now: i64) -> bool {
        self.accounts
            .get(email)
            .and_then(|a| a.entitlements.get(product))
            .map(|expiry| now <= *expiry)
            .unwrap_or(false)
    }

    /// حذف حساب يمحو فعلًا مع جلساته.
    pub fn delete_account(&mut self, session: &str, now: i64) -> Result<(), AccountError> {
        let email = self.session_email(session, now)?.to_string();
        self.accounts.remove(&email);
        self.sessions.retain(|_, s| s.email != email);
        Ok(())
    }
}

/// اسم خدمة تابعة كما كريت account الحالي (شكل الواجهة).
pub fn dependent_service_name(
    service: onyx_rust_account::brave_account_mojom::Service,
) -> &'static str {
    onyx_rust_account::brave_account_utils::service_to_string(service)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_lifecycle_and_scoped_tokens() {
        let mut svc = AccountService::new(b"server-entropy-test");
        let otp = svc
            .register(
                "user@example.com",
                "Str0ng!pass",
                b"salt",
                &[1, 2, 3, 4],
                1000,
            )
            .unwrap();
        assert_eq!(
            svc.sign_in("user@example.com", "Str0ng!pass", b"e", 1000),
            Err(AccountError::NotVerified)
        );
        assert_eq!(
            svc.verify_otp("user@example.com", "000000", 1000),
            Err(AccountError::BadOtp)
        );
        svc.verify_otp("user@example.com", &otp, 1000).unwrap();
        let session = svc
            .sign_in("user@example.com", "Str0ng!pass", b"entropy", 1000)
            .unwrap();
        let token = svc.service_token(&session, ServiceId::Vpn, 1000).unwrap();
        assert!(svc
            .verify_service_token(&token, ServiceId::Vpn, "user@example.com", 1000)
            .is_ok());
        // توكن VPN لا يفتح Talk.
        assert_eq!(
            svc.verify_service_token(&token, ServiceId::Talk, "user@example.com", 1000),
            Err(AccountError::WrongServiceToken)
        );
        svc.grant_entitlement("user@example.com", "vpn", 2000);
        assert!(svc.entitled("user@example.com", "vpn", 1500));
        assert!(!svc.entitled("user@example.com", "vpn", 2500));
        svc.delete_account(&session, 1000).unwrap();
        assert_eq!(
            svc.sign_in("user@example.com", "Str0ng!pass", b"e", 1000),
            Err(AccountError::UnknownAccount)
        );
    }
}
