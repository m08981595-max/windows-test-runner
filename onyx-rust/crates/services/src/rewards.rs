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
    DisabledByPolicy,
}

pub struct RewardsService {
    /// `brave.rewards.enabled` — false افتراضيًا.
    pub opted_in: bool,
    /// `kShowLocationBarButton` — true افتراضيًا.
    pub show_location_bar_button: bool,
    /// `kDisabledByPolicy` وقيمته المُدارة: التعطيل
    /// الفعلي يشترط أن تكون مُدارة وtrue معًا
    /// (`rewards_util.cc` IsDisabledByPolicy).
    pub disabled_by_policy: bool,
    pub disabled_by_policy_managed: bool,
    /// `brave.rewards.ac.enabled` — false؛ ومبلغه
    /// `ac.amount` ‏0.0 افتراضيًا.
    pub auto_contribute_enabled: bool,
    pub auto_contribute_amount: f64,
    /// `ac.min_visit_time` ‏8 ثوانٍ و`ac.min_visits` ‏1.
    /// (allow_non_verified/allow_video/inline_tip
    /// مهجورة DEPRECATED في pref_names.h فلا حقول حية.)
    pub min_visit_time_secs: u64,
    pub min_visits: u64,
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
            show_location_bar_button: true,
            disabled_by_policy: false,
            disabled_by_policy_managed: false,
            auto_contribute_enabled: false,
            auto_contribute_amount: 0.0,
            min_visit_time_secs: 8,
            min_visits: 1,
            balance: 0,
            ledger: Vec::new(),
            publishers: BTreeMap::new(),
            earned_today: 0,
            daily_earn_cap: 100,
        }
    }

    pub fn is_disabled_by_policy(&self) -> bool {
        self.disabled_by_policy_managed && self.disabled_by_policy
    }

    /// `IsSupported`: لا سياسة معطّلة ولا منطقة غير
    /// مدعومة (فحص المنطقة/OFAC عند المنادي هنا).
    pub fn is_supported(&self, unsupported_region: bool) -> bool {
        !self.is_disabled_by_policy() && !unsupported_region
    }

    /// `ShouldShowBraveRewardsAction`: مدعوم وإعداد
    /// الزر معًا — الزر ظاهر افتراضيًا قبل الانضمام.
    pub fn should_show_location_bar_button(&self, unsupported_region: bool) -> bool {
        self.is_supported(unsupported_region) && self.show_location_bar_button
    }

    /// جاهزية مساهمة تلقائية محليًا: انضمام وتفعيل
    /// ومبلغ موجب وبلا تعطيل سياسة. (قرار محلي مركّب
    /// من الإعدادات، لا دالة حرفية واحدة في الأصل.)
    pub fn auto_contribute_ready(&self) -> bool {
        self.opted_in
            && self.auto_contribute_enabled
            && self.auto_contribute_amount > 0.0
            && !self.is_disabled_by_policy()
    }

    /// احتساب زيارة ناشر كما `SaveVisitInternal`:
    /// غير مستبعد وموثّق و(المدة **أكبر** من الحد أو
    /// تجاهل الحد)؛ مدة صفر تلغي التجاهل في الأصل.
    pub fn visit_counts(
        &self,
        duration_secs: u64,
        ignore_min_time: bool,
        verified: bool,
        excluded: bool,
    ) -> bool {
        let ignore_min_time = ignore_min_time && duration_secs != 0;
        !excluded && verified && (duration_secs > self.min_visit_time_secs || ignore_min_time)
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
        if self.is_disabled_by_policy() {
            return Err(RewardsError::DisabledByPolicy);
        }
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
        if self.is_disabled_by_policy() {
            return Err(RewardsError::DisabledByPolicy);
        }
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
    #[test]
    fn team12_rewards_settings_policy_and_visit_rules() {
        let mut r = RewardsService::new();
        assert!(!r.opted_in && r.show_location_bar_button);
        assert!(!r.auto_contribute_enabled && r.auto_contribute_amount == 0.0);
        assert_eq!((r.min_visit_time_secs, r.min_visits), (8, 1));
        // الزر ظاهر قبل الانضمام، ويختفي بمنطقة غير
        // مدعومة أو إطفاء الإعداد أو سياسة مُدارة معطّلة.
        assert!(r.should_show_location_bar_button(false));
        assert!(!r.should_show_location_bar_button(true));
        r.disabled_by_policy = true;
        assert!(!r.is_disabled_by_policy(), "غير مُدارة لا تعطّل");
        assert!(r.should_show_location_bar_button(false));
        r.disabled_by_policy_managed = true;
        assert!(r.is_disabled_by_policy());
        assert!(!r.should_show_location_bar_button(false));
        r.opted_in = true;
        assert_eq!(r.earn(1, 0), Err(RewardsError::DisabledByPolicy));
        r.disabled_by_policy_managed = false;
        // زيارة: أكبر من 8 لا تساويها، وصفر يلغي التجاهل.
        assert!(!r.visit_counts(8, false, true, false));
        assert!(r.visit_counts(9, false, true, false));
        assert!(r.visit_counts(1, true, true, false));
        assert!(!r.visit_counts(0, true, true, false));
        assert!(!r.visit_counts(99, false, false, false));
        assert!(!r.visit_counts(99, false, true, true));
        // مساهمة تلقائية: كل البوابات معًا.
        assert!(!r.auto_contribute_ready());
        r.auto_contribute_enabled = true;
        assert!(!r.auto_contribute_ready());
        r.auto_contribute_amount = 1.0;
        assert!(r.auto_contribute_ready());
    }
}
