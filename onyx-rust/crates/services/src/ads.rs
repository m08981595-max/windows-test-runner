//! Ads — مقابلنا الخاص: إعلانات اختيارية باستهداف
//! اهتمامات محلي لا يغادر الجهاز، كتالوج موقّع من
//! خدمتنا، حدود تكرار وساعات هدوء، وتأكيد مشاهدة مجهول.
//! بلا معلنين/كتالوج مهيأ تبقى معطلة ولا إعلان تجريبي
//! متنكر. سقف الساعة من كريت ads الحالي.

use crate::crypto::{ct_eq, framed_material, hex, hmac_sha256};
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
    catalog_version: u64,
    issued_tokens: Vec<String>,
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
            catalog_version: 0,
            issued_tokens: Vec::new(),
            confirmations: Vec::new(),
        }
    }

    /// مادة التوقيع تغطي كل حقل يُعرض/يُفتح (النص
    /// والرابط والفئات كانت خارج التوقيع قبل TEAM8
    /// فعبثها يمرّ)، مفصولة بالأطوال.
    fn catalog_material(catalog: &SignedCatalog) -> Vec<u8> {
        let mut fields: Vec<Vec<u8>> = vec![catalog.version.to_be_bytes().to_vec()];
        for c in &catalog.campaigns {
            fields.push(c.id.clone().into_bytes());
            fields.push(c.title.clone().into_bytes());
            fields.push(c.body.clone().into_bytes());
            fields.push(c.target_url.clone().into_bytes());
            fields.push(c.categories.join("\u{1f}").into_bytes());
            fields.push(c.points.to_be_bytes().to_vec());
        }
        let refs: Vec<&[u8]> = fields.iter().map(|f| f.as_slice()).collect();
        framed_material("onyx-ads/catalog/v1", &refs)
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
        // لا رجوع لإصدار أقدم/مساوٍ بعد قبول أحدث.
        if catalog.version <= self.catalog_version {
            return false;
        }
        self.catalog_version = catalog.version;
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
                if entropy.len() < 16 {
                    return AdsOutcome::None("weak-entropy");
                }
                self.shown_this_hour += 1;
                self.last_shown_at = now;
                let token = hex(&hmac_sha256(
                    entropy,
                    format!("confirm:{}:{now}", campaign.id).as_bytes(),
                )[..16]);
                self.issued_tokens.push(token.clone());
                AdsOutcome::Show {
                    campaign,
                    confirmation_token: token,
                }
            }
            _ => AdsOutcome::None("no-interest-match"),
        }
    }

    /// تأكيد مشاهدة مجهول مرة واحدة، لرمز صدر منا فعلًا
    /// فقط (أي نص كان يُقبل قبل TEAM8).
    pub fn confirm(&mut self, token: &str) -> bool {
        if !self.issued_tokens.iter().any(|t| t == token)
            || self.confirmations.iter().any(|t| t == token)
        {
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
        let token = match ads.next_ad(1000, 12, b"entropy-entropy-16") {
            AdsOutcome::Show {
                confirmation_token, ..
            } => confirmation_token,
            other => panic!("{other:?}"),
        };
        assert!(ads.confirm(&token));
        assert!(!ads.confirm(&token));
        // رمز لم يصدر منا لا يُؤكَّد.
        assert!(!ads.confirm("forged-token"));
        // عبث رابط/نص بعد التوقيع يرفض الكتالوج،
        // والرجوع لإصدار مساوٍ يرفض أيضًا.
        let mut tampered = AdsService::sign_catalog(
            key,
            SignedCatalog {
                version: 2,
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
        tampered.campaigns[0].target_url = "https://evil.example.com".into();
        assert!(!ads.load_catalog(key, tampered));
        let stale = AdsService::sign_catalog(
            key,
            SignedCatalog {
                version: 1,
                campaigns: vec![],
                signature_hex: String::new(),
            },
        );
        assert!(!ads.load_catalog(key, stale));
    }
}
