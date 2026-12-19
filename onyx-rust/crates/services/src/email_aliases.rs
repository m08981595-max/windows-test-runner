//! EmailAliases — مقابلنا الخاص: أسماء مستعارة على
//! نطاقنا المهيأ، توليد غير قابل للتخمين، تفعيل/تعطيل/
//! حذف فوري يوقف التوجيه، وملاحظات محلية. هنا خدمة
//! أسماء وتوجيه محلية مختبرة؛ تشغيل بريد فعلي (نطاق/
//! سمعة/مكافحة سبام) قرار تشغيل لاحق لا ادعاء هنا.
//! مضيف الإعدادات من كريت email-aliases الحالي.

use crate::crypto::{derive_key, hex, hmac_sha256};
use std::collections::BTreeMap;

pub const DEFAULT_LIMIT: usize = 5;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Alias {
    pub address: String,
    pub owner: String,
    pub enabled: bool,
    pub note: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AliasError {
    LimitReached,
    UnknownAlias,
    Disabled,
    DomainNotConfigured,
    WeakEntropy,
}

pub struct EmailAliasesService {
    domain: Option<String>,
    aliases: BTreeMap<String, Alias>,
    pub limit: usize,
}

impl Default for EmailAliasesService {
    fn default() -> Self {
        Self::new()
    }
}

impl EmailAliasesService {
    pub fn new() -> Self {
        Self {
            domain: None,
            aliases: BTreeMap::new(),
            limit: DEFAULT_LIMIT,
        }
    }

    /// نطاقنا نحن فقط؛ بلا تهيئة لا توليد. نطاق فاسد
    /// الشكل أو Brave يُرفض وتبقى التهيئة السابقة.
    pub fn configure_domain(&mut self, domain: &str) -> bool {
        match crate::validate_host(domain) {
            Ok(host) if host.contains('.') => {
                self.domain = Some(host);
                true
            }
            _ => false,
        }
    }

    pub fn settings_host() -> &'static str {
        onyx_rust_email_aliases::constants::EMAIL_ALIASES_SETTINGS_HOST
    }

    pub fn create(&mut self, owner: &str, entropy: &[u8]) -> Result<String, AliasError> {
        let domain = self.domain.clone().ok_or(AliasError::DomainNotConfigured)?;
        if entropy.len() < 16 {
            return Err(AliasError::WeakEntropy);
        }
        let owned = self.aliases.values().filter(|a| a.owner == owner).count();
        if owned >= self.limit {
            return Err(AliasError::LimitReached);
        }
        let local = hex(&hmac_sha256(&derive_key(entropy, "onyx-alias"), owner.as_bytes())[..10]);
        let address = format!("{local}@{domain}");
        self.aliases.insert(
            address.clone(),
            Alias {
                address: address.clone(),
                owner: owner.into(),
                enabled: true,
                note: String::new(),
            },
        );
        Ok(address)
    }

    pub fn set_enabled(&mut self, address: &str, enabled: bool) -> Result<(), AliasError> {
        let alias = self
            .aliases
            .get_mut(address)
            .ok_or(AliasError::UnknownAlias)?;
        alias.enabled = enabled;
        Ok(())
    }

    pub fn set_note(&mut self, address: &str, note: &str) -> Result<(), AliasError> {
        let alias = self
            .aliases
            .get_mut(address)
            .ok_or(AliasError::UnknownAlias)?;
        alias.note = note.into();
        Ok(())
    }

    /// حذف فوري يوقف التوجيه.
    pub fn delete(&mut self, address: &str) -> Result<(), AliasError> {
        self.aliases
            .remove(address)
            .map(|_| ())
            .ok_or(AliasError::UnknownAlias)
    }

    /// توجيه وارد: يرجع بريد المالك الحقيقي للخادم فقط؛
    /// المعطّل/المحذوف لا يوجَّه.
    pub fn route(&self, address: &str) -> Result<&str, AliasError> {
        let alias = self.aliases.get(address).ok_or(AliasError::UnknownAlias)?;
        if !alias.enabled {
            return Err(AliasError::Disabled);
        }
        Ok(&alias.owner)
    }

    pub fn list(&self, owner: &str) -> Vec<Alias> {
        self.aliases
            .values()
            .filter(|a| a.owner == owner)
            .cloned()
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generate_route_disable_delete_limit() {
        let mut svc = EmailAliasesService::new();
        assert_eq!(
            svc.create("user@example.com", b"entropy"),
            Err(AliasError::DomainNotConfigured)
        );
        assert!(svc.configure_domain("aliases.example.com"));
        assert!(!svc.configure_domain("brave.com"));
        assert!(!svc.configure_domain("bad domain"));
        svc.limit = 1;
        let alias = svc
            .create("user@example.com", b"entropy-entropy-1")
            .unwrap();
        assert!(alias.ends_with("@aliases.example.com"));
        assert_eq!(svc.route(&alias).unwrap(), "user@example.com");
        assert_eq!(
            svc.create("user@example.com", b"entropy-entropy-2"),
            Err(AliasError::LimitReached)
        );
        svc.set_enabled(&alias, false).unwrap();
        assert_eq!(svc.route(&alias), Err(AliasError::Disabled));
        svc.delete(&alias).unwrap();
        assert_eq!(svc.route(&alias), Err(AliasError::UnknownAlias));
    }
}
