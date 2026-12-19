//! Account — مقابلنا الخاص: حساب واحد بخدمات تابعة
//! وتوكن لكل خدمة واستحقاقات، بنفس تدفقات الأصل
//! (تسجيل/تحقق OTP/دخول/خروج/إعادة تعيين/تغيير/حذف)
//! وأخطائه المصنفة. هنا خدمة هوية محلية مختبرة؛
//! الإنتاجي يحتاج OPAQUE وبريد نطاقنا ومزود دفع بحسابنا
//! (قرارات SVC-STUDY2) فلا يُدّعى قيامها. أسماء الخدمات
//! التابعة من كريت account الحالي عبر واجهته.

use crate::crypto::{ct_eq, derive_key, framed_material, hex, hmac_sha256, password_hash};
use crate::ServiceId;
use std::collections::BTreeMap;

pub const OTP_TTL_SECS: i64 = 10 * 60;
pub const OTP_MAX_ATTEMPTS: u32 = 5;
pub const SESSION_TTL_SECS: i64 = 30 * 24 * 3600;
pub const SERVICE_TOKEN_TTL_SECS: i64 = 3600;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccountError {
    /// ميزة الحساب مطفأة (افتراضي الأصل) ولا ميزة تابعة
    /// مفعّلة تفتحه: لا تسجيل ولا دخول، كما غياب الخدمة
    /// في الأصل (مصنعها `CHECK(IsBraveAccountEnabled())`).
    FeatureDisabled,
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
    /// إنتروبيا/ملح أقصر من الحد: توكن/OTP قابل للتخمين.
    WeakEntropy,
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
pub struct AccountService {
    /// `kBraveAccount` في الأصل
    /// `FEATURE_DISABLED_BY_DEFAULT`
    /// (`components/brave_account/features.cc:17`).
    pub feature_enabled: bool,
    /// `kEmailAliases` تابعة: تفعيلها يفتح الحساب
    /// (`features.cc:24-28`) وهي بدورها معطّلة افتراضيًا.
    pub email_aliases_feature_enabled: bool,
    /// `kEmailAliasesEnabled` مسجل true؛ يفرّق جواب
    /// البروفايل عن جواب العملية كلها (`features.cc:35-43`).
    pub email_aliases_enabled_pref: bool,
    accounts: BTreeMap<String, Account>,
    sessions: BTreeMap<String, Session>,
    server_key: [u8; 32],
}

impl AccountService {
    pub fn new(server_entropy: &[u8]) -> Self {
        Self {
            feature_enabled: false,
            email_aliases_feature_enabled: false,
            email_aliases_enabled_pref: true,
            accounts: BTreeMap::new(),
            sessions: BTreeMap::new(),
            server_key: derive_key(server_entropy, "onyx-account/server"),
        }
    }

    /// `IsBraveAccountEnabled` حرفيًا: ميزة الحساب أو
    /// ميزة تابعة مفعّلة (`features.cc:23-29`).
    pub fn is_enabled(&self) -> bool {
        self.feature_enabled || self.email_aliases_feature_enabled
    }

    /// `IsBraveAccountEnabledForProfile` حرفيًا
    /// (`features.cc:35-43`): التابعة للبروفايل تحتاج
    /// ميزتها وإعداد البروفايل معًا.
    pub fn is_enabled_for_profile(&self) -> bool {
        self.feature_enabled
            || (self.email_aliases_feature_enabled && self.email_aliases_enabled_pref)
    }

    /// صورة موحدة للمفتاح: قصّ وصغير الحروف، فلا حسابان
    /// لبريد واحد باختلاف حالة.
    pub fn normalize_email(email: &str) -> String {
        email.trim().to_ascii_lowercase()
    }

    pub fn valid_email(email: &str) -> bool {
        let email = Self::normalize_email(email);
        if email.len() > 254 || email.bytes().any(|b| b <= b' ' || b == 0x7f) {
            return false;
        }
        let mut parts = email.split('@');
        let (Some(local), Some(domain), None) = (parts.next(), parts.next(), parts.next()) else {
            return false;
        };
        if local.is_empty()
            || local.len() > 64
            || local.starts_with('.')
            || local.ends_with('.')
            || local.contains("..")
        {
            return false;
        }
        crate::validate_host(domain).is_ok()
            && domain.contains('.')
            && domain
                .rsplit('.')
                .next()
                .map(|tld| tld.len() >= 2 && tld.bytes().all(|b| b.is_ascii_alphabetic()))
                .unwrap_or(false)
    }

    fn otp_hash(&self, email: &str, otp: &str) -> [u8; 32] {
        hmac_sha256(
            &self.server_key,
            &framed_material("onyx-account/otp/v1", &[email.as_bytes(), otp.as_bytes()]),
        )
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
        if !self.is_enabled() {
            return Err(AccountError::FeatureDisabled);
        }
        if !Self::valid_email(email) {
            return Err(AccountError::InvalidEmail);
        }
        let email = &Self::normalize_email(email);
        if salt.len() < 16 || otp_entropy.len() < 8 {
            return Err(AccountError::WeakEntropy);
        }
        if Self::password_strength(password) < 2 {
            return Err(AccountError::WeakPassword);
        }
        if self.accounts.contains_key(email) {
            return Err(AccountError::EmailTaken);
        }
        let otp = format!(
            "{:06}",
            u64::from_be_bytes(otp_entropy[..8].try_into().unwrap()) % 1_000_000
        );
        self.accounts.insert(
            email.into(),
            Account {
                salt: salt.to_vec(),
                password_hash: password_hash(salt, password),
                verified: false,
                otp_hash: Some(self.otp_hash(email, &otp)),
                otp_expiry: now + OTP_TTL_SECS,
                otp_attempts: 0,
                entitlements: BTreeMap::new(),
            },
        );
        Ok(otp)
    }

    pub fn verify_otp(&mut self, email: &str, otp: &str, now: i64) -> Result<(), AccountError> {
        let email = Self::normalize_email(email);
        let candidate = self.otp_hash(&email, otp);
        let account = self
            .accounts
            .get_mut(&email)
            .ok_or(AccountError::UnknownAccount)?;
        if account.otp_attempts >= OTP_MAX_ATTEMPTS {
            return Err(AccountError::OtpLocked);
        }
        if now > account.otp_expiry {
            return Err(AccountError::OtpExpired);
        }
        let expected = account.otp_hash.ok_or(AccountError::BadOtp)?;
        if !ct_eq(&candidate, &expected) {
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
        if !self.is_enabled() {
            return Err(AccountError::FeatureDisabled);
        }
        if session_entropy.len() < 16 {
            return Err(AccountError::WeakEntropy);
        }
        let email = &Self::normalize_email(email);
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
            &framed_material(
                "onyx-account/session/v1",
                &[session_entropy, email.as_bytes()],
            ),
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
            &framed_material(
                "onyx-account/service-token/v1",
                &[
                    email.as_bytes(),
                    service.key().as_bytes(),
                    &expiry.to_be_bytes(),
                ],
            ),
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
        let email = &Self::normalize_email(email);
        let mut parts = token.split('.');
        let (key, expiry, mac) = match (parts.next(), parts.next(), parts.next(), parts.next()) {
            (Some(k), Some(e), Some(m), None) => (k, e, m),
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
        if expiry.saturating_sub(now) > SERVICE_TOKEN_TTL_SECS + 60 {
            return Err(AccountError::WrongServiceToken);
        }
        let expected = hex(&hmac_sha256(
            &self.server_key,
            &framed_material(
                "onyx-account/service-token/v1",
                &[
                    email.as_bytes(),
                    service.key().as_bytes(),
                    &expiry.to_be_bytes(),
                ],
            ),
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
        // تغيير كلمة السر يلغي بقية الجلسات فورًا.
        self.sessions
            .retain(|token, s| token == session || s.email != email);
        Ok(())
    }

    /// استحقاق منتج مدفوع (Talk/...) بلا دفع مدّعى:
    /// المنح من بوابة دفعنا عند قيامها فقط.
    pub fn grant_entitlement(&mut self, email: &str, product: &str, expiry: i64) {
        if let Some(a) = self.accounts.get_mut(&Self::normalize_email(email)) {
            a.entitlements.insert(product.into(), expiry);
        }
    }
    pub fn entitled(&self, email: &str, product: &str, now: i64) -> bool {
        self.accounts
            .get(&Self::normalize_email(email))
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
        svc.feature_enabled = true;
        let otp = svc
            .register(
                "user@example.com",
                "Str0ng!pass",
                b"salt-salt-salt-16",
                &[1, 2, 3, 4, 5, 6, 7, 8],
                1000,
            )
            .unwrap();
        assert_eq!(
            svc.sign_in(
                "user@example.com",
                "Str0ng!pass",
                b"entropy-entropy-16",
                1000
            ),
            Err(AccountError::NotVerified)
        );
        assert_eq!(
            svc.verify_otp("user@example.com", "000000", 1000),
            Err(AccountError::BadOtp)
        );
        svc.verify_otp("user@example.com", &otp, 1000).unwrap();
        let session = svc
            .sign_in(
                "User@Example.COM",
                "Str0ng!pass",
                b"entropy-entropy-16",
                1000,
            )
            .unwrap();
        let token = svc.service_token(&session, ServiceId::Talk, 1000).unwrap();
        assert!(svc
            .verify_service_token(&token, ServiceId::Talk, "user@example.com", 1000)
            .is_ok());
        // توكن Talk لا يفتح غيره.
        assert_eq!(
            svc.verify_service_token(&token, ServiceId::Ads, "user@example.com", 1000),
            Err(AccountError::WrongServiceToken)
        );
        svc.grant_entitlement("user@example.com", "talk", 2000);
        assert!(svc.entitled("user@example.com", "talk", 1500));
        assert!(!svc.entitled("user@example.com", "talk", 2500));
        // إنتروبيا ضعيفة تُرفض، وتغيير كلمة السر يلغي
        // الجلسات الأخرى ويبقي الحالية.
        assert_eq!(
            svc.sign_in("user@example.com", "Str0ng!pass", b"short", 1000),
            Err(AccountError::WeakEntropy)
        );
        let other = svc
            .sign_in(
                "user@example.com",
                "Str0ng!pass",
                b"other-entropy-16!!",
                1000,
            )
            .unwrap();
        svc.change_password(&session, "Str0ng!pass", "NewStr0ng!pass", 1000)
            .unwrap();
        assert_eq!(svc.state(Some(&other), 1000), AccountState::SignedOut);
        assert_eq!(svc.state(Some(&session), 1000), AccountState::SignedIn);
        svc.delete_account(&session, 1000).unwrap();
        assert_eq!(
            svc.sign_in(
                "user@example.com",
                "Str0ng!pass",
                b"entropy-entropy-16",
                1000
            ),
            Err(AccountError::UnknownAccount)
        );
    }

    #[test]
    fn team14_account_feature_disabled_by_default() {
        let mut svc = AccountService::new(b"server-entropy-test");
        assert!(!svc.is_enabled() && !svc.is_enabled_for_profile());
        assert_eq!(
            svc.register(
                "user@example.com",
                "Str0ng!pass",
                b"salt-salt-salt-16",
                &[1, 2, 3, 4, 5, 6, 7, 8],
                1000,
            ),
            Err(AccountError::FeatureDisabled)
        );
        assert_eq!(
            svc.sign_in(
                "user@example.com",
                "Str0ng!pass",
                b"entropy-entropy-16",
                1000
            ),
            Err(AccountError::FeatureDisabled)
        );
        // التابعة تفتح العملية، وإعداد البروفايل يفرّق جوابه.
        svc.email_aliases_feature_enabled = true;
        assert!(svc.is_enabled() && svc.is_enabled_for_profile());
        svc.email_aliases_enabled_pref = false;
        assert!(svc.is_enabled() && !svc.is_enabled_for_profile());
    }
}
