//! Rewards — مقابلنا الخاص: نقاط داخلية بلا قيمة مالية
//! معلنة حتى يحسم عبد الله طبيعتها، دفتر محلي قابل
//! للتدقيق، مساهمة لناشرين مسجلين عندنا، وحدود مكافحة
//! احتيال. لا رصيد وهمي بقيمة ولا محفظة خارجية مدّعاة.
//! منصة الناشر ودعم البلد من كريت rewards الحالي.

use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LedgerEntry {
    pub kind: &'static str, // earn/contribute/tip
    pub counterparty: String,
    pub points: i64,
    pub at: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RewardsError {
    NotOptedIn,
    InsufficientBalance,
    UnknownPublisher,
    DailyCapReached,
    UnsupportedCountry,
}

pub struct RewardsService {
    pub opted_in: bool,
    balance: i64,
    ledger: Vec<LedgerEntry>,
    publishers: BTreeMap<String, bool>, // id -> verified
    earned_today: i64,
    pub daily_earn_cap: i64,
}

impl Default for RewardsService {
    fn default() -> Self {
        Self::new()
    }
}

impl RewardsService {
    pub fn new() -> Self {
        Self {
            opted_in: false,
            balance: 0,
            ledger: Vec::new(),
            publishers: BTreeMap::new(),
            earned_today: 0,
            daily_earn_cap: 100,
        }
    }

    pub fn balance(&self) -> i64 {
        self.balance
    }
    pub fn ledger(&self) -> &[LedgerEntry] {
        &self.ledger
    }

    /// تسجيل ناشر عندنا بعد تحقق ملكية (رمز نطاق يتحقق
    /// منه المنادي؛ هنا حالة التحقق فقط).
    pub fn register_publisher(&mut self, id: &str, ownership_verified: bool) {
        self.publishers.insert(id.into(), ownership_verified);
    }

    pub fn publisher_platform(publisher_id: &str) -> Option<String> {
        onyx_rust_rewards::publisher_utils::get_media_platform_from_publisher_id(publisher_id)
    }

    /// كسب من تأكيد إعلان مجهول (Ads عندنا) بسقف يومي.
    pub fn earn(&mut self, points: i64, at: i64) -> Result<(), RewardsError> {
        if !self.opted_in {
            return Err(RewardsError::NotOptedIn);
        }
        if points <= 0
            || self.daily_earn_cap < 0
            || self
                .earned_today
                .checked_add(points)
                .map(|total| total > self.daily_earn_cap)
                .unwrap_or(true)
            || self.balance.checked_add(points).is_none()
        {
            return Err(RewardsError::DailyCapReached);
        }
        self.earned_today += points;
        self.balance += points;
        self.ledger.push(LedgerEntry {
            kind: "earn",
            counterparty: "ads".into(),
            points,
            at,
        });
        Ok(())
    }

    pub fn contribute(
        &mut self,
        publisher_id: &str,
        points: i64,
        country_code: &str,
        at: i64,
    ) -> Result<(), RewardsError> {
        if !self.opted_in {
            return Err(RewardsError::NotOptedIn);
        }
        if !onyx_rust_rewards::rewards_util::is_auto_contribute_supported_for_country(country_code)
        {
            return Err(RewardsError::UnsupportedCountry);
        }
        if self.publishers.get(publisher_id) != Some(&true) {
            return Err(RewardsError::UnknownPublisher);
        }
        if points <= 0 || points > self.balance {
            return Err(RewardsError::InsufficientBalance);
        }
        self.balance -= points;
        self.ledger.push(LedgerEntry {
            kind: "contribute",
            counterparty: publisher_id.into(),
            points: -points,
            at,
        });
        Ok(())
    }

    pub fn day_tick(&mut self) {
        self.earned_today = 0;
    }

    /// تدقيق: مجموع الدفتر يساوي الرصيد دائمًا.
    pub fn audit_ok(&self) -> bool {
        self.ledger.iter().map(|e| e.points).sum::<i64>() == self.balance
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn earn_contribute_audit_and_gates() {
        let mut r = RewardsService::new();
        assert_eq!(r.earn(10, 0), Err(RewardsError::NotOptedIn));
        r.opted_in = true;
        r.earn(50, 1000).unwrap();
        assert_eq!(r.earn(i64::MAX, 1000), Err(RewardsError::DailyCapReached));
        assert_eq!(r.earn(60, 1000), Err(RewardsError::DailyCapReached));
        r.register_publisher("example.com", true);
        // بلد غير مدعوم عند قرار الكريت الحالي يُرفض.
        assert_eq!(
            r.contribute("example.com", 10, "JP", 1000),
            Err(RewardsError::UnsupportedCountry)
        );
        r.contribute("example.com", 20, "US", 1000).unwrap();
        assert_eq!(r.balance(), 30);
        assert!(r.audit_ok());
        assert_eq!(
            r.contribute("unknown.example", 5, "US", 1000),
            Err(RewardsError::UnknownPublisher)
        );
    }
}
