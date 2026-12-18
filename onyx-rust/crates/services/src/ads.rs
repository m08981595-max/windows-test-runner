//! Ads — مقابلنا الخاص: إعلانات اختيارية باستهداف
//! اهتمامات محلي لا يغادر الجهاز، كتالوج موقّع من
//! خدمتنا، حدود تكرار وساعات هدوء، وتأكيد مشاهدة مجهول.
//! بلا معلنين/كتالوج مهيأ تبقى معطلة ولا إعلان تجريبي
//! متنكر. سقف الساعة من كريت ads الحالي.

use crate::crypto::{ct_eq, hex, hmac_sha256};
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Campaign {
    pub id: String,
    pub title: String,
    pub body: String,
    pub target_url: String,
    pub categories: Vec<String>,
    pub points: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignedCatalog {
    pub version: u64,
    pub campaigns: Vec<Campaign>,
    pub signature_hex: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AdsOutcome {
    Show {
        campaign: Campaign,
        confirmation_token: String,
    },
    None(&'static str),
}

pub struct AdsService {
    pub opted_in: bool,
    catalog: Vec<Campaign>,
    interests: BTreeMap<String, u32>,
    shown_this_hour: i64,
    last_shown_at: i64,
    confirmations: Vec<String>,
}

impl Default for AdsService {
    fn default() -> Self {
        Self::new()
    }
}

impl AdsService {
    pub fn new() -> Self {
        Self {
            opted_in: false,
            catalog: Vec::new(),
            interests: BTreeMap::new(),
            shown_this_hour: 0,
            last_shown_at: 0,
            confirmations: Vec::new(),
        }
    }

    fn catalog_material(catalog: &SignedCatalog) -> Vec<u8> {
        let mut s = format!("{}|", catalog.version);
        for c in &catalog.campaigns {
            s.push_str(&format!("{}:{}:{};", c.id, c.title, c.points));
        }
        s.into_bytes()
    }

    pub fn sign_catalog(key: &[u8], mut catalog: SignedCatalog) -> SignedCatalog {
        catalog.signature_hex = hex(&hmac_sha256(key, &Self::catalog_material(&catalog)));
        catalog
    }

    pub fn load_catalog(&mut self, key: &[u8], catalog: SignedCatalog) -> bool {
        let expected = hex(&hmac_sha256(key, &Self::catalog_material(&catalog)));
        if !ct_eq(expected.as_bytes(), catalog.signature_hex.as_bytes()) {
            return false;
        }
        self.catalog = catalog.campaigns;
        true
    }

    /// اهتمام يُستنتج ويبقى محليًا فقط.
    pub fn record_interest(&mut self, category: &str) {
        *self.interests.entry(category.into()).or_default() += 1;
    }

    pub fn hourly_cap() -> i64 {
        onyx_rust_ads::features::default_brave_rewards_notification_ads_per_hour(
            onyx_rust_ads::features::Platform::Other,
        )
    }

    /// اختيار إعلان محليًا: opt-in + كتالوج + سقف ساعة +
    /// ساعات هدوء (23–7) + تطابق اهتمام. التأكيد رمز
    /// مجهول لا يحمل هوية ولا سجل تصفح.
    pub fn next_ad(&mut self, now: i64, local_hour: u32, entropy: &[u8]) -> AdsOutcome {
        if !self.opted_in {
            return AdsOutcome::None("not-opted-in");
        }
        if self.catalog.is_empty() {
            return AdsOutcome::None("no-catalog");
        }
        if !(7..23).contains(&local_hour) {
            return AdsOutcome::None("quiet-hours");
        }
        if self.shown_this_hour >= Self::hourly_cap() {
            return AdsOutcome::None("hourly-cap");
        }
        let best = self
            .catalog
            .iter()
            .max_by_key(|c| {
                c.categories
                    .iter()
                    .map(|cat| self.interests.get(cat).copied().unwrap_or(0))
                    .sum::<u32>()
            })
            .cloned();
        match best {
            Some(campaign)
                if campaign
                    .categories
                    .iter()
                    .any(|cat| self.interests.contains_key(cat)) =>
            {
                self.shown_this_hour += 1;
                self.last_shown_at = now;
                let token = hex(&hmac_sha256(
                    entropy,
                    format!("confirm:{}:{now}", campaign.id).as_bytes(),
                )[..16]);
                AdsOutcome::Show {
                    campaign,
                    confirmation_token: token,
                }
            }
            _ => AdsOutcome::None("no-interest-match"),
        }
    }

    /// تأكيد مشاهدة مجهول مرة واحدة لكل رمز.
    pub fn confirm(&mut self, token: &str) -> bool {
        if self.confirmations.iter().any(|t| t == token) {
            return false;
        }
        self.confirmations.push(token.into());
        true
    }

    pub fn hour_tick(&mut self) {
        self.shown_this_hour = 0;
    }

    /// صفحة تشخيص: لماذا ظهر إعلان (اهتمامات محلية فقط).
    pub fn diagnostics(&self) -> Vec<(String, u32)> {
        self.interests
            .iter()
            .map(|(k, v)| (k.clone(), *v))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn optin_catalog_caps_quiet_and_confirmation() {
        let key = b"our-ads-key";
        let mut ads = AdsService::new();
        assert!(matches!(ads.next_ad(1000, 12, b"e"), AdsOutcome::None(_)));
        ads.opted_in = true;
        let catalog = AdsService::sign_catalog(
            key,
            SignedCatalog {
                version: 1,
                campaigns: vec![Campaign {
                    id: "c1".into(),
                    title: "Tech".into(),
                    body: "body".into(),
                    target_url: "https://example.com".into(),
                    categories: vec!["technology".into()],
                    points: 5,
                }],
                signature_hex: String::new(),
            },
        );
        assert!(ads.load_catalog(key, catalog));
        // بلا اهتمام محلي لا إعلان.
        assert!(matches!(ads.next_ad(1000, 12, b"e"), AdsOutcome::None(_)));
        ads.record_interest("technology");
        // ساعات هدوء.
        assert!(matches!(
            ads.next_ad(1000, 2, b"e"),
            AdsOutcome::None("quiet-hours")
        ));
        let token = match ads.next_ad(1000, 12, b"entropy") {
            AdsOutcome::Show {
                confirmation_token, ..
            } => confirmation_token,
            other => panic!("{other:?}"),
        };
        assert!(ads.confirm(&token));
        assert!(!ads.confirm(&token));
    }
}
