//! Ads — نظير ONYX بهويتنا (TEAM12-LEO-ADS):
//! سلوك/إعدادات Brave المدروسة كما هي (تسجيل
//! `pref_registry.cc` وبوابات `ads_service_impl.cc`
//! و`settings.cc`)، بلا أي endpoint أو هوية Brave:
//! مفاتيح الحفظ `onyx.ads.*`، كتالوج موقّع بمفتاحنا،
//! استهداف اهتمامات محلي لا يغادر الجهاز، حدود
//! تكرار وساعات هدوء، وتأكيد مشاهدة مجهول. بلا
//! معلنين/كتالوج مهيأ تبقى الإشعارات معطلة ولا
//! إعلان تجريبي متنكر؛ المموّلة وحدها افتراضيها
//! مفعّل كما الأصل ومستقلة عن الانضمام. سقف
//! الساعة من كريت ads الحالي.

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
    /// انضمام Rewards (`brave.rewards.enabled`، false).
    pub opted_in: bool,
    /// `kNotificationsEnabled` — false؛ إعلانات الإشعار
    /// تحتاج الانضمام وهذا معًا (`settings.cc`).
    pub notifications_enabled: bool,
    /// `kSponsoredEnabled` — **true** افتراضيًا ومستقل
    /// عن انضمام Rewards (`IsSponsoredAdsEnabled`).
    pub sponsored_enabled: bool,
    /// `kShouldAllowSubdivisionTargeting` — false.
    pub allow_subdivision_targeting: bool,
    /// `kMaximumNotificationAdsPerHour` — ‎-1 افتراضيًا
    /// ويعني الافتراضي الفعّال (أدناه).
    pub max_notification_ads_per_hour: i64,
    /// `kShouldShowOnboardingNotification` — true.
    pub show_onboarding_notification: bool,
    /// `kShouldShowSearchResultAdClickedInfoBar` — true.
    pub show_search_result_ad_clicked_infobar: bool,
    /// `kSubdivisionTargetingUserSelectedSubdivision`
    /// — `"AUTO"` افتراضيًا كما التسجيل.
    pub subdivision_code: String,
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
            notifications_enabled: false,
            sponsored_enabled: true,
            allow_subdivision_targeting: false,
            max_notification_ads_per_hour: -1,
            show_onboarding_notification: true,
            show_search_result_ad_clicked_infobar: true,
            subdivision_code: "AUTO".into(),
            catalog: Vec::new(),
            interests: BTreeMap::new(),
            shown_this_hour: 0,
            last_shown_at: 0,
            catalog_version: 0,
            issued_tokens: Vec::new(),
            confirmations: Vec::new(),
        }
    }

    /// جدول إعدادات Ads الحية (TEAM12): مفتاح حفظ
    /// البروفايل بهويتنا، اسم pref الأصل، افتراضي
    /// تسجيله (`pref_registry.cc` بترتيبه)، وسم
    /// عربي. انضمام Rewards (`brave.rewards.enabled`)
    /// ليس إعداد Ads فلا يدخل الجدول؛ بوابته منفصلة
    /// كما الأصل. لا endpoint هنا أصلًا.
    pub const SETTINGS: &[(&str, &str, bool, &str)] = &[
        (
            "onyx.ads.notifications_enabled",
            "brave.brave_ads.notifications.enabled",
            false,
            "إعلانات الإشعارات (تحتاج انضمام المكافآت أيضًا)",
        ),
        (
            "onyx.ads.sponsored_enabled",
            "brave.brave_ads.sponsored.enabled",
            true,
            "الصور/الخلفيات المموّلة في صفحة التبويب الجديد",
        ),
        (
            "onyx.ads.should_allow_subdivision_targeting",
            "brave.brave_ads.should_allow_ads_subdivision_targeting",
            false,
            "السماح باستهداف التقسيم الفرعي للمنطقة",
        ),
        (
            "onyx.ads.should_show_onboarding_notification",
            "brave.brave_ads.should_show_my_first_ad_notification",
            true,
            "إشعار التهيئة عند أول إعلان",
        ),
        (
            "onyx.ads.should_show_search_result_ad_clicked_infobar",
            "brave.search.search_result_ad.should_show_clicked_infobar",
            true,
            "شريط معلومات نقر إعلان نتيجة بحث",
        ),
    ];

    /// إعداد السقف العددي: مفتاحنا، pref الأصل،
    /// افتراضي تسجيله ‎-1 (يعني الافتراضي الفعّال).
    pub const MAX_PER_HOUR_SETTING: (&str, &str, i64) =
        ("onyx.ads.ads_per_hour", "brave.brave_ads.ads_per_hour", -1);

    /// مفتاح رمز التقسيم الفرعي وافتراضيه `"AUTO"`.
    pub const SUBDIVISION_CODE_SETTING: (&str, &str, &str) = (
        "onyx.ads.ads_subdivision_targeting_code",
        "brave.brave_ads.ads_subdivision_targeting_code",
        "AUTO",
    );

    pub fn get_setting(&self, key: &str) -> Option<bool> {
        match key {
            "onyx.ads.notifications_enabled" => Some(self.notifications_enabled),
            "onyx.ads.sponsored_enabled" => Some(self.sponsored_enabled),
            "onyx.ads.should_allow_subdivision_targeting" => Some(self.allow_subdivision_targeting),
            "onyx.ads.should_show_onboarding_notification" => {
                Some(self.show_onboarding_notification)
            }
            "onyx.ads.should_show_search_result_ad_clicked_infobar" => {
                Some(self.show_search_result_ad_clicked_infobar)
            }
            _ => None,
        }
    }

    /// ضبط إعداد واحد؛ مفتاح غريب يُرفض بلا تغيير.
    /// الضبط وحده لا ينضم للمكافآت ولا يمنح موافقة
    /// ولا يضبط وجهة ولا يجلب كتالوجًا.
    pub fn set_setting(&mut self, key: &str, value: bool) -> bool {
        match key {
            "onyx.ads.notifications_enabled" => self.notifications_enabled = value,
            "onyx.ads.sponsored_enabled" => self.sponsored_enabled = value,
            "onyx.ads.should_allow_subdivision_targeting" => {
                self.allow_subdivision_targeting = value
            }
            "onyx.ads.should_show_onboarding_notification" => {
                self.show_onboarding_notification = value
            }
            "onyx.ads.should_show_search_result_ad_clicked_infobar" => {
                self.show_search_result_ad_clicked_infobar = value
            }
            _ => return false,
        }
        true
    }

    /// سقف ساعة صريح: ‎-1 = الافتراضي الفعّال كما
    /// الأصل، أو موجب حتى 100؛ غيره (0/أقل من ‎-1/
    /// فوق الحد) مرفوض بلا تغيير فلا يُخترع معنى.
    pub fn set_max_per_hour(&mut self, value: i64) -> bool {
        if value == -1 || (1..=100).contains(&value) {
            self.max_notification_ads_per_hour = value;
            true
        } else {
            false
        }
    }

    /// رمز تقسيم: `"AUTO"` أو رمز قصير حروف/أرقام/
    /// شرطة كما أكواد المناطق؛ غيره مرفوض بلا تغيير.
    pub fn set_subdivision_code(&mut self, code: &str) -> bool {
        let valid = code == "AUTO"
            || ((2..=10).contains(&code.len())
                && code
                    .chars()
                    .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '-'));
        if valid {
            self.subdivision_code = code.into();
        }
        valid
    }

    /// تحميل من قيم بروفايل خام: `"1"`/`"0"` للمنطقي
    /// وعدد صحيح للسقف ورمز للتقسيم؛ الغياب/الفساد =
    /// افتراضي تسجيل الأصل، فلا يفتح فسادٌ إشعاراتٍ
    /// ولا استهدافًا فرعيًا أبدًا.
    pub fn apply_config(&mut self, get: &dyn Fn(&str) -> String) {
        for (key, _, default, _) in Self::SETTINGS {
            let value = match get(key).as_str() {
                "1" => true,
                "0" => false,
                _ => *default,
            };
            let _ = self.set_setting(key, value);
        }
        let raw = get(Self::MAX_PER_HOUR_SETTING.0);
        self.max_notification_ads_per_hour = raw
            .parse::<i64>()
            .ok()
            .filter(|v| *v == -1 || (1..=100).contains(v))
            .unwrap_or(-1);
        let code = get(Self::SUBDIVISION_CODE_SETTING.0);
        if !self.set_subdivision_code(&code) {
            self.subdivision_code = "AUTO".into();
        }
    }

    /// `CanStartBatAdsService` بسلوكه: لا بدء إن
    /// المكافآت غير مدعومة (سياسة/ميزة/منطقة — مدخل
    /// حدّي)، وإلا يكفي انضمام المكافآت أو تفعيل
    /// المموّلة وحده.
    pub fn can_start_service(&self, rewards_supported: bool) -> bool {
        rewards_supported && (self.opted_in || self.sponsored_enabled)
    }

    /// `ClearAdsPrefs` بسلوكه: مسح بيانات/إعدادات
    /// Ads كلها لافتراضيات التسجيل مع حفظ اختيار
    /// المموّلة وحده (استثناء الأصل الموثق)، وبقاء
    /// شريط بحث النقر (خارج بادئة المسح قصدًا) وانضمام
    /// المكافآت (ليس إعداد Ads) كما هما.
    pub fn clear_ads_data(&mut self) {
        let sponsored = self.sponsored_enabled;
        let infobar = self.show_search_result_ad_clicked_infobar;
        let opted_in = self.opted_in;
        *self = Self::new();
        self.sponsored_enabled = sponsored;
        self.show_search_result_ad_clicked_infobar = infobar;
        self.opted_in = opted_in;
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

    /// هوية Brave ممنوعة في كتالوجنا: رابط هدف على
    /// نطاق Brave (أو فرعيه) يرفض الكتالوج كله ولو
    /// صحّ توقيعه — نظيرنا بهويتنا لا بوجهات الأصل.
    fn brave_target(url: &str) -> bool {
        let host = url
            .split("://")
            .nth(1)
            .unwrap_or("")
            .split(['/', ':', '?', '#'])
            .next()
            .unwrap_or("")
            .to_ascii_lowercase();
        host == "brave.com"
            || host.ends_with(".brave.com")
            || host == "brave.app"
            || host.ends_with(".brave.app")
            || host == "brave.software"
            || host.ends_with(".brave.software")
    }

    pub fn load_catalog(&mut self, key: &[u8], catalog: SignedCatalog) -> bool {
        if catalog
            .campaigns
            .iter()
            .any(|c| Self::brave_target(&c.target_url))
        {
            return false;
        }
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

    /// `IsNotificationAdsEnabled`: انضمام Rewards
    /// وإعداد الإشعارات معًا، لا أحدهما وحده.
    pub fn notification_ads_enabled(&self) -> bool {
        self.opted_in && self.notifications_enabled
    }

    /// `IsSponsoredAdsEnabled`: الإعداد وحده، بلا شرط
    /// انضمام — وافتراضيه true كما التسجيل.
    pub fn sponsored_ads_enabled(&self) -> bool {
        self.sponsored_enabled
    }

    /// `IsNewTabPageAdsEnabled`: خلفية NTP والمموّلة.
    pub fn ntp_ads_enabled(&self, show_background_image: bool) -> bool {
        show_background_image && self.sponsored_enabled
    }

    /// `GetMaximumNotificationAdsPerHour` في
    /// `settings.cc` (مسار التقديم): قيمة موجبة كما هي،
    /// وغيرها (‎-1 الافتراضي و0 والسالب) يعود للافتراضي
    /// 10 — فالصفر لا يعطّل السقف في الأصل.
    pub fn effective_hourly_cap(&self) -> i64 {
        if self.max_notification_ads_per_hour > 0 {
            self.max_notification_ads_per_hour
        } else {
            Self::hourly_cap()
        }
    }

    /// اختيار إعلان محليًا: opt-in + كتالوج + سقف ساعة +
    /// ساعات هدوء (23–7) + تطابق اهتمام. التأكيد رمز
    /// مجهول لا يحمل هوية ولا سجل تصفح.
    pub fn next_ad(&mut self, now: i64, local_hour: u32, entropy: &[u8]) -> AdsOutcome {
        if !self.opted_in {
            return AdsOutcome::None("not-opted-in");
        }
        if !self.notifications_enabled {
            return AdsOutcome::None("notifications-disabled");
        }
        if self.catalog.is_empty() {
            return AdsOutcome::None("no-catalog");
        }
        if !(7..23).contains(&local_hour) {
            return AdsOutcome::None("quiet-hours");
        }
        if self.shown_this_hour >= self.effective_hourly_cap() {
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
        ads.notifications_enabled = true;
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
    // اختبارات DeepSeek (وحدة محدودة، بوابة حرفية
    // في docs/TEAM12-PARITY-AR.md).
    #[test]
    fn team12_ds_ads_defaults_and_gates() {
        let mut ads = AdsService::new();

        assert!(!ads.opted_in);
        assert!(!ads.notifications_enabled);
        assert!(ads.sponsored_enabled);
        assert!(!ads.allow_subdivision_targeting);
        assert_eq!(ads.max_notification_ads_per_hour, -1);
        assert!(ads.show_onboarding_notification);
        assert!(ads.show_search_result_ad_clicked_infobar);

        assert!(!ads.notification_ads_enabled());
        assert!(ads.sponsored_ads_enabled());
        assert!(ads.ntp_ads_enabled(true));
        assert!(!ads.ntp_ads_enabled(false));

        ads.opted_in = true;
        assert!(!ads.notification_ads_enabled());
        ads.notifications_enabled = true;
        assert!(ads.notification_ads_enabled());
        ads.opted_in = false;
        assert!(!ads.notification_ads_enabled());

        ads.opted_in = true;
        ads.sponsored_enabled = false;
        assert!(!ads.sponsored_ads_enabled());
        assert!(!ads.ntp_ads_enabled(true));
        ads.sponsored_enabled = true;
        assert!(ads.sponsored_ads_enabled());
        assert!(ads.ntp_ads_enabled(true));
        assert!(!ads.ntp_ads_enabled(false));

        ads.opted_in = false;
        ads.notifications_enabled = true;
        assert!(matches!(
            ads.next_ad(0, 0, &[]),
            AdsOutcome::None("not-opted-in")
        ));

        ads.opted_in = false;
        ads.notifications_enabled = false;
        assert!(matches!(
            ads.next_ad(0, 0, &[]),
            AdsOutcome::None("not-opted-in")
        ));

        ads.opted_in = true;
        ads.notifications_enabled = false;
        assert!(matches!(
            ads.next_ad(0, 0, &[]),
            AdsOutcome::None("notifications-disabled")
        ));
    }

    #[test]
    fn team12_ds_ads_effective_hourly_cap() {
        let mut ads = AdsService::new();

        assert_eq!(ads.max_notification_ads_per_hour, -1);
        assert_eq!(ads.effective_hourly_cap(), 10);

        ads.max_notification_ads_per_hour = 0;
        assert_eq!(ads.effective_hourly_cap(), 10);

        ads.max_notification_ads_per_hour = -5;
        assert_eq!(ads.effective_hourly_cap(), 10);

        ads.max_notification_ads_per_hour = 3;
        assert_eq!(ads.effective_hourly_cap(), 3);

        ads.max_notification_ads_per_hour = 25;
        assert_eq!(ads.effective_hourly_cap(), 25);
    }
    #[test]
    fn team12_ads_settings_table_apply_and_clear() {
        let a = AdsService::new();
        assert_eq!(AdsService::SETTINGS.len(), 5);
        for (key, pref, default, _) in AdsService::SETTINGS {
            assert!(key.starts_with("onyx.ads."), "{key}");
            assert!(!key.contains("brave"), "{key}");
            assert_eq!(a.get_setting(key), Some(*default), "{key} {pref}");
        }
        assert_eq!(a.get_setting("onyx.ads.unknown"), None);
        assert_eq!(AdsService::MAX_PER_HOUR_SETTING.2, -1);
        assert_eq!(a.subdivision_code, "AUTO");
        // تحميل: 1/0 فقط؛ الفاسد لافتراضي التسجيل فلا
        // يفتح إشعارات/استهدافًا فرعيًا، والسقف/الرمز
        // الفاسدان لافتراضيهما.
        let mut a = AdsService::new();
        a.apply_config(&|key| match key {
            "onyx.ads.notifications_enabled" => "yes".into(),
            "onyx.ads.sponsored_enabled" => "0".into(),
            "onyx.ads.should_allow_subdivision_targeting" => "1".into(),
            "onyx.ads.ads_per_hour" => "3".into(),
            "onyx.ads.ads_subdivision_targeting_code" => "EG-C".into(),
            _ => String::new(),
        });
        assert!(!a.notifications_enabled && !a.sponsored_enabled);
        assert!(a.allow_subdivision_targeting && !a.opted_in);
        assert_eq!(a.effective_hourly_cap(), 3);
        assert_eq!(a.subdivision_code, "EG-C");
        let mut bad = AdsService::new();
        bad.apply_config(&|key| match key {
            "onyx.ads.ads_per_hour" => "9999".into(),
            "onyx.ads.ads_subdivision_targeting_code" => "bad code!".into(),
            _ => "x".into(),
        });
        assert_eq!(bad.max_notification_ads_per_hour, -1);
        assert_eq!(bad.subdivision_code, "AUTO");
        assert!(!bad.notifications_enabled && bad.sponsored_enabled);
        // ضبط مرفوض بلا تغيير، والضبط لا يصنع انضمامًا.
        assert!(!a.set_setting("onyx.ads.unknown", true));
        assert!(!a.set_max_per_hour(0) && !a.set_max_per_hour(101));
        assert_eq!(a.max_notification_ads_per_hour, 3);
        assert!(a.set_max_per_hour(-1) && a.effective_hourly_cap() == 10);
        assert!(!a.set_subdivision_code("lower"));
        // بدء الخدمة كما الأصل: دعم المكافآت شرط،
        // ويكفي الانضمام أو المموّلة.
        let mut a = AdsService::new();
        assert!(a.can_start_service(true)); // مموّلة افتراضيًا
        assert!(!a.can_start_service(false));
        a.sponsored_enabled = false;
        assert!(!a.can_start_service(true));
        a.opted_in = true;
        assert!(a.can_start_service(true));
        // مسح Ads يحفظ المموّلة وشريط البحث والانضمام
        // وحدهم، ويعيد الباقي لافتراضيات التسجيل.
        a.notifications_enabled = true;
        a.allow_subdivision_targeting = true;
        a.subdivision_code = "EG-C".into();
        a.max_notification_ads_per_hour = 3;
        a.show_onboarding_notification = false;
        a.show_search_result_ad_clicked_infobar = false;
        a.record_interest("technology");
        a.clear_ads_data();
        assert!(!a.sponsored_enabled); // محفوظة كما اختارها
        assert!(!a.show_search_result_ad_clicked_infobar);
        assert!(a.opted_in);
        assert!(!a.notifications_enabled && !a.allow_subdivision_targeting);
        assert_eq!(a.max_notification_ads_per_hour, -1);
        assert_eq!(a.subdivision_code, "AUTO");
        assert!(a.show_onboarding_notification);
        assert!(a.diagnostics().is_empty());
    }

    #[test]
    fn team12_ads_catalog_rejects_brave_identity() {
        let key = b"our-ads-key";
        let mut ads = AdsService::new();
        for url in [
            "https://brave.com/rewards",
            "https://ads.brave.app/x",
            "https://x.brave.software/",
        ] {
            let catalog = AdsService::sign_catalog(
                key,
                SignedCatalog {
                    version: 1,
                    campaigns: vec![Campaign {
                        id: "c1".into(),
                        title: "T".into(),
                        body: "b".into(),
                        target_url: url.into(),
                        categories: vec!["technology".into()],
                        points: 1,
                    }],
                    signature_hex: String::new(),
                },
            );
            assert!(!ads.load_catalog(key, catalog), "{url}");
        }
        // نطاق مشابه الاسم ليس Brave ويمر بتوقيعنا.
        let catalog = AdsService::sign_catalog(
            key,
            SignedCatalog {
                version: 1,
                campaigns: vec![Campaign {
                    id: "c1".into(),
                    title: "T".into(),
                    body: "b".into(),
                    target_url: "https://brave.example.com/".into(),
                    categories: vec!["technology".into()],
                    points: 1,
                }],
                signature_hex: String::new(),
            },
        );
        assert!(ads.load_catalog(key, catalog));
    }
}
