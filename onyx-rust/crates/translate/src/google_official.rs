//! ترجمة عبر خوادم Google — بالواجهة الرسمية فقط وبشروطها
//! (قرار فريق 12، `docs/TEAM12-GOOGLE-AR.md`).
//!
//! القاعدة: لا endpoints غير مصرحة ولا مفاتيح مدمجة ولا
//! استعمال لمفتاح/نقطة Brave أو Chromium. المسار الوحيد
//! المسموح هنا هو Google Cloud Translation الرسمي
//! (Basic v2 بمفتاح API يجلبه المستخدم نفسه، أو Advanced v3
//! ببيانات اعتماد IAM خارج هذا الكود)، وبموافقة صريحة من
//! المستخدم بعد إفصاح، وبميزانية أحرف يضبطها، وفشل مغلق:
//! أي نقص (موافقة/مفتاح/إقرار بالإسناد/ميزانية) = لا طلب
//! أصلًا ولا رجوع صامت لأي وجهة أخرى.
//!
//! هذا الملف لا يرسل شيئًا بنفسه: لا شبكة فيه إطلاقًا.
//! `prepare_*` يبني طلبًا موصوفًا فقط، و`execute_*` يستدعي
//! ناقلًا محقونًا من حد الربط بعد اجتياز كل البوابات؛
//! الاختبارات تستعمل ناقلًا وهميًا عدّادًا وتثبت صفر
//! استدعاءات عند أي منع. المفتاح لا يوضع في URL (حتى لا
//! يتسرب في سجلات/تاريخ) بل في ترويسة `X-Goog-Api-Key`،
//! ولا يظهر في `Debug`.
//!
//! ممنوع صراحة هنا ولا يُبنى له أي مسار: نقاط الترجمة
//! غير الموثقة الخاصة بواجهة Google Translate الاستهلاكية
//! أو إضافة المتصفح (مثل مسارات `translate_a`)، وكشط
//! translate.google.com، ومفتاح widget مشترك من أي متصفح،
//! وswitch الأصل `use-google-translate-endpoint` (محذوف
//! أصلًا في هذا الـcrate). لا حقل endpoint قابل للضبط:
//! الوجهة ثابت رسمي واحد، فلا يمكن تحويل الطلب لوجهة
//! غير مصرحة بالإعداد.

use std::fmt;

/// الوجهة الرسمية الوحيدة لـCloud Translation Basic (v2).
pub const GOOGLE_CLOUD_TRANSLATE_BASIC_ENDPOINT: &str =
    "https://translation.googleapis.com/language/translate/v2";

/// أحرف مجانية شهريًا (ائتمان 10$) قبل التسعير، بحسب
/// صفحة أسعار Cloud Translation الرسمية وقت الدراسة.
pub const FREE_CHARS_PER_MONTH: u64 = 500_000;
/// السعر بعد المجاني: 20$ لكل مليون حرف (Basic وAdvanced NMT).
pub const USD_PER_MILLION_CHARS: u64 = 20;
/// حصة الأحرف/دقيقة/مشروع الافتراضية (v2+v3 معًا).
pub const QUOTA_CHARS_PER_MINUTE: u64 = 6_000_000;
/// الطول الموصى به رسميًا كحد أقصى لكل طلب (code points).
pub const RECOMMENDED_MAX_CHARS_PER_REQUEST: usize = 5_000;
/// حد حجم طلب Basic الأقصى بالبايت.
pub const BASIC_MAX_REQUEST_BYTES: usize = 100_000;
/// حد Advanced الأقصى لكل طلب (code points) — مرجع فقط؛
/// تنفيذ v3 يحتاج IAM ولا يُبنى هنا بمفتاح.
pub const ADVANCED_MAX_CODE_POINTS_PER_REQUEST: usize = 30_000;

/// إفصاح الموافقة الذي يجب عرضه قبل أي تفعيل: ما يُرسل
/// ولمن وبأي شروط. لا موافقة بلا هذا النص أو ما يساويه.
pub const CONSENT_DISCLOSURE_AR: &str = "عند تفعيل ترجمة Google الرسمية يُرسل نص الصفحة أو النص المحدد وعنوان IP إلى خوادم Google عبر Google Cloud Translation بمفتاحك أنت، وتُحتسب الأحرف على مشروعك (أول 500 ألف حرف شهريًا مجانًا ثم 20 دولارًا لكل مليون حرف). تقول Google إنها لا تستعمل النص للتدريب ولا تشاركه، لكنه يغادر جهازك. يلزم إظهار إسناد Google كما تشترط شروطها، ولا يجوز استعمال الخدمة لبناء محرك ترجمة منافس أو إعادة بيعها. بدون موافقتك الصريحة ومفتاحك لا يُرسل أي شيء، ولا يوجد أي رجوع تلقائي لخدمة أخرى.";

/// مزود الترجمة المختار. الافتراضي معطّل: لا Google ولا
/// غيره حتى يختار المستخدم ويوافق صراحة.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum TranslateProvider {
    #[default]
    Disabled,
    /// خدمتنا الخاصة حين تقوم على نطاقنا (وجهتها فارغة
    /// حاليًا في `ONYX_TRANSLATE_ORIGIN` = فشل مغلق).
    OnyxOwnService,
    /// Google Cloud Translation Basic v2 بمفتاح المستخدم.
    GoogleCloudBasicV2,
    /// Google Cloud Translation Advanced v3: يحتاج مشروعًا
    /// وبيانات IAM تُدار خارج هذا الكود؛ بلا ناقل IAM
    /// مضبوط يفشل مغلقًا ولا يتحول لـv2 صامتًا.
    GoogleCloudAdvancedV3,
}

/// مفتاح API يجلبه المستخدم من مشروعه هو. لا يُطبع أبدًا.
#[derive(Clone, PartialEq, Eq)]
pub struct ApiKey(String);

impl ApiKey {
    pub fn new(raw: impl Into<String>) -> Option<Self> {
        let raw = raw.into();
        let trimmed = raw.trim();
        // مفتاح فارغ/مسافات/فيه فراغات داخلية = غير صالح،
        // ولا نقبل لصقًا فيه أسطر أو علامات اقتباس.
        if trimmed.is_empty()
            || trimmed.len() != raw.len()
            || trimmed
                .chars()
                .any(|c| c.is_whitespace() || c == '"' || c == '\'')
        {
            return None;
        }
        Some(Self(trimmed.to_owned()))
    }
    /// للناقل عند حد الربط فقط لوضع الترويسة؛ لا تُسجَّل ولا تُعرض.
    pub fn header_value(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for ApiKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ApiKey(<redacted>)")
    }
}

/// إعداد ترجمة Google الرسمية. كل الافتراضيات مغلقة.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GoogleTranslateConfig {
    pub provider: TranslateProvider,
    /// موافقة صريحة بعد الإفصاح؛ ليست checkbox مضمّنة.
    pub explicit_consent: bool,
    /// إقرار بعرض إسناد Google ومتطلبات HTML markup
    /// بحسب شروط الخدمة الخاصة.
    pub attribution_acknowledged: bool,
    pub api_key: Option<ApiKey>,
    /// سقف أحرف شهري يضبطه المستخدم؛ الافتراضي = المجاني
    /// فقط حتى لا تُفاجئه فاتورة. صفر = لا إرسال.
    pub monthly_char_budget: u64,
    /// أحرف مستهلكة هذا الشهر بحسب عدّاد حد الربط.
    pub chars_used_this_month: u64,
    /// حد كل طلب، لا يتجاوز الموصى به رسميًا.
    pub max_chars_per_request: usize,
}

impl Default for GoogleTranslateConfig {
    fn default() -> Self {
        Self {
            provider: TranslateProvider::Disabled,
            explicit_consent: false,
            attribution_acknowledged: false,
            api_key: None,
            monthly_char_budget: FREE_CHARS_PER_MONTH,
            chars_used_this_month: 0,
            max_chars_per_request: RECOMMENDED_MAX_CHARS_PER_REQUEST,
        }
    }
}

/// أسباب المنع — كلها فشل مغلق بلا أي إرسال وبلا بديل صامت.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TranslateBlocked {
    ProviderDisabled,
    OwnServiceNotConfigured,
    AdvancedNeedsIamTransport,
    NoExplicitConsent,
    AttributionNotAcknowledged,
    MissingApiKey,
    EmptyText,
    InvalidLanguageCode,
    RequestTooLarge,
    MonthlyBudgetExceeded,
}

/// طلب مُعدّ ولم يُرسل. الجسم JSON بصيغة v2 الرسمية،
/// والمفتاح في ترويسة لا في الرابط.
#[derive(Clone, PartialEq, Eq)]
pub struct PreparedTranslateRequest {
    pub method: &'static str,
    pub url: &'static str,
    pub api_key_header: ApiKey,
    pub json_body: String,
    pub billed_chars: u64,
}

impl fmt::Debug for PreparedTranslateRequest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PreparedTranslateRequest")
            .field("method", &self.method)
            .field("url", &self.url)
            .field("api_key_header", &self.api_key_header)
            .field("json_body_len", &self.json_body.len())
            .field("billed_chars", &self.billed_chars)
            .finish()
    }
}

fn valid_language_code(code: &str) -> bool {
    // أكواد BCP-47 مبسطة كما تقبلها الخدمة (ar, en, zh-CN,
    // pt-BR) أو auto للمصدر فقط؛ لا حقن ولا فراغات.
    !code.is_empty()
        && code.len() <= 12
        && code.chars().all(|c| c.is_ascii_alphabetic() || c == '-')
        && !code.starts_with('-')
        && !code.ends_with('-')
}

fn json_escape(s: &str, out: &mut String) {
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
}

/// هل الوجهة هي الرسمية الوحيدة؟ أي غيرها مرفوض، بما فيه
/// نقاط الواجهة الاستهلاكية غير الموثقة ونقاط Brave.
pub fn is_official_endpoint(url: &str) -> bool {
    url == GOOGLE_CLOUD_TRANSLATE_BASIC_ENDPOINT
}

/// تقدير تكلفة شهر بالأحرف فوق المجاني، بالسنتات، تقريبًا
/// لأعلى. للعرض على المستخدم قبل التفعيل لا للفوترة.
pub const fn estimated_monthly_cost_cents(total_chars: u64) -> u64 {
    let billable = total_chars.saturating_sub(FREE_CHARS_PER_MONTH);
    // 20$ = 2000 سنت لكل مليون حرف.
    (billable * (USD_PER_MILLION_CHARS * 100)).div_ceil(1_000_000)
}

impl GoogleTranslateConfig {
    /// بناء طلب v2 رسمي أو منع مغلق. لا شبكة هنا.
    pub fn prepare_basic_v2(
        &self,
        text: &str,
        target_language: &str,
        source_language: Option<&str>,
    ) -> Result<PreparedTranslateRequest, TranslateBlocked> {
        match self.provider {
            TranslateProvider::Disabled => return Err(TranslateBlocked::ProviderDisabled),
            TranslateProvider::OnyxOwnService => {
                return Err(TranslateBlocked::OwnServiceNotConfigured)
            }
            TranslateProvider::GoogleCloudAdvancedV3 => {
                return Err(TranslateBlocked::AdvancedNeedsIamTransport)
            }
            TranslateProvider::GoogleCloudBasicV2 => {}
        }
        if !self.explicit_consent {
            return Err(TranslateBlocked::NoExplicitConsent);
        }
        if !self.attribution_acknowledged {
            return Err(TranslateBlocked::AttributionNotAcknowledged);
        }
        let Some(api_key) = &self.api_key else {
            return Err(TranslateBlocked::MissingApiKey);
        };
        if text.trim().is_empty() {
            return Err(TranslateBlocked::EmptyText);
        }
        if !valid_language_code(target_language)
            || target_language.eq_ignore_ascii_case("auto")
            || source_language.is_some_and(|s| !valid_language_code(s))
        {
            return Err(TranslateBlocked::InvalidLanguageCode);
        }
        let chars = text.chars().count();
        let cap = self
            .max_chars_per_request
            .min(RECOMMENDED_MAX_CHARS_PER_REQUEST);
        if chars > cap || text.len() > BASIC_MAX_REQUEST_BYTES {
            return Err(TranslateBlocked::RequestTooLarge);
        }
        let billed = chars as u64;
        if self.chars_used_this_month.saturating_add(billed) > self.monthly_char_budget {
            return Err(TranslateBlocked::MonthlyBudgetExceeded);
        }
        let mut body = String::from("{\"q\":\"");
        json_escape(text, &mut body);
        body.push_str("\",\"target\":\"");
        json_escape(target_language, &mut body);
        body.push('"');
        if let Some(source) = source_language {
            if !source.eq_ignore_ascii_case("auto") {
                body.push_str(",\"source\":\"");
                json_escape(source, &mut body);
                body.push('"');
            }
        }
        body.push_str(",\"format\":\"text\"}");
        Ok(PreparedTranslateRequest {
            method: "POST",
            url: GOOGLE_CLOUD_TRANSLATE_BASIC_ENDPOINT,
            api_key_header: api_key.clone(),
            json_body: body,
            billed_chars: billed,
        })
    }

    /// تنفيذ عبر ناقل محقون فقط بعد اجتياز كل البوابات.
    /// عند المنع لا يُستدعى الناقل إطلاقًا (مثبت بالاختبار).
    pub fn execute_basic_v2<T>(
        &self,
        text: &str,
        target_language: &str,
        source_language: Option<&str>,
        transport: impl FnOnce(&PreparedTranslateRequest) -> T,
    ) -> Result<T, TranslateBlocked> {
        let prepared = self.prepare_basic_v2(text, target_language, source_language)?;
        Ok(transport(&prepared))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    fn ready() -> GoogleTranslateConfig {
        GoogleTranslateConfig {
            provider: TranslateProvider::GoogleCloudBasicV2,
            explicit_consent: true,
            attribution_acknowledged: true,
            api_key: ApiKey::new("user-own-test-key"),
            ..Default::default()
        }
    }

    #[test]
    fn default_is_disabled_and_sends_nothing() {
        let calls = Cell::new(0);
        let cfg = GoogleTranslateConfig::default();
        assert_eq!(
            cfg.execute_basic_v2("hello", "ar", None, |_| calls.set(calls.get() + 1)),
            Err(TranslateBlocked::ProviderDisabled)
        );
        assert_eq!(calls.get(), 0);
    }

    #[test]
    fn every_gate_blocks_without_calling_transport() {
        let cases: Vec<(GoogleTranslateConfig, TranslateBlocked)> = vec![
            (
                GoogleTranslateConfig {
                    explicit_consent: false,
                    ..ready()
                },
                TranslateBlocked::NoExplicitConsent,
            ),
            (
                GoogleTranslateConfig {
                    attribution_acknowledged: false,
                    ..ready()
                },
                TranslateBlocked::AttributionNotAcknowledged,
            ),
            (
                GoogleTranslateConfig {
                    api_key: None,
                    ..ready()
                },
                TranslateBlocked::MissingApiKey,
            ),
            (
                GoogleTranslateConfig {
                    monthly_char_budget: 0,
                    ..ready()
                },
                TranslateBlocked::MonthlyBudgetExceeded,
            ),
            (
                GoogleTranslateConfig {
                    provider: TranslateProvider::GoogleCloudAdvancedV3,
                    ..ready()
                },
                TranslateBlocked::AdvancedNeedsIamTransport,
            ),
            (
                GoogleTranslateConfig {
                    provider: TranslateProvider::OnyxOwnService,
                    ..ready()
                },
                TranslateBlocked::OwnServiceNotConfigured,
            ),
        ];
        for (cfg, want) in cases {
            let calls = Cell::new(0);
            assert_eq!(
                cfg.execute_basic_v2("hello", "ar", None, |_| calls.set(calls.get() + 1)),
                Err(want)
            );
            assert_eq!(calls.get(), 0, "transport called despite {want:?}");
        }
    }

    #[test]
    fn invalid_inputs_blocked() {
        let cfg = ready();
        assert_eq!(
            cfg.prepare_basic_v2("  ", "ar", None),
            Err(TranslateBlocked::EmptyText)
        );
        assert_eq!(
            cfg.prepare_basic_v2("hi", "auto", None),
            Err(TranslateBlocked::InvalidLanguageCode)
        );
        assert_eq!(
            cfg.prepare_basic_v2("hi", "ar\";drop", None),
            Err(TranslateBlocked::InvalidLanguageCode)
        );
        let long = "x".repeat(RECOMMENDED_MAX_CHARS_PER_REQUEST + 1);
        assert_eq!(
            cfg.prepare_basic_v2(&long, "ar", None),
            Err(TranslateBlocked::RequestTooLarge)
        );
        assert!(ApiKey::new("").is_none());
        assert!(ApiKey::new(" key with spaces ").is_none());
    }

    #[test]
    fn prepared_request_is_official_key_in_header_not_url() {
        let cfg = ready();
        let calls = Cell::new(0);
        let prepared = cfg
            .execute_basic_v2("say \"hi\"\nمرحبا", "ar", Some("en"), |req| {
                calls.set(calls.get() + 1);
                req.clone()
            })
            .unwrap();
        assert_eq!(calls.get(), 1);
        assert_eq!(prepared.method, "POST");
        assert!(is_official_endpoint(prepared.url));
        assert!(!prepared.url.contains("key="));
        assert!(!prepared.url.contains("user-own-test-key"));
        assert_eq!(prepared.api_key_header.header_value(), "user-own-test-key");
        assert!(prepared.json_body.contains("\\\"hi\\\""));
        assert!(prepared.json_body.contains("\"target\":\"ar\""));
        assert!(prepared.json_body.contains("\"source\":\"en\""));
        // لا مفتاح ولا نص صفحة في Debug.
        let dbg = format!("{prepared:?} {:?}", cfg.api_key);
        assert!(!dbg.contains("user-own-test-key"));
        assert!(!dbg.contains("مرحبا"));
    }

    #[test]
    fn unofficial_endpoints_rejected() {
        for bad in [
            "https://translate.googleapis.com/translate_a/single",
            "https://translate.google.com/translate_a/t",
            "https://translate.brave.com/translate_a/t",
            "https://translation.googleapis.com/language/translate/v2?key=x",
            "http://translation.googleapis.com/language/translate/v2",
        ] {
            assert!(!is_official_endpoint(bad), "{bad}");
        }
    }

    #[test]
    fn budget_and_cost_math() {
        assert_eq!(estimated_monthly_cost_cents(FREE_CHARS_PER_MONTH), 0);
        assert_eq!(
            estimated_monthly_cost_cents(FREE_CHARS_PER_MONTH + 1_000_000),
            2000
        );
        let cfg = GoogleTranslateConfig {
            chars_used_this_month: FREE_CHARS_PER_MONTH - 2,
            ..ready()
        };
        assert_eq!(
            cfg.prepare_basic_v2("hello", "ar", None),
            Err(TranslateBlocked::MonthlyBudgetExceeded)
        );
        assert!(cfg.prepare_basic_v2("hi", "ar", None).is_ok());
    }
}
