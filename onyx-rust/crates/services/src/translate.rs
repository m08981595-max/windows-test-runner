//! Translate — مقابلنا الخاص: فقاعة ترجمة/أصل/«دائمًا»
//! وتلقائي بنفس استعمال الأصل، وخدمة ترجمة على وجهتنا
//! المهيأة فقط. بلا وجهة: مسرد محلي محدود صريح ولا
//! رجوع صامت لأي خدمة خارجية. قرارات التوفر من كريت
//! translate الحالي عبر واجهته.

use crate::{bounded_text, Endpoint, Gate, ServiceConfig, ServiceId};

/// حد نص ترجمة واحد (صفحة كاملة تُقسّم عند المضيف).
pub const MAX_TRANSLATE_CHARS: usize = 32_768;
use std::collections::BTreeMap;

pub const LANGUAGES: &[(&str, &str)] = &[
    ("ar", "العربية"),
    ("en", "English"),
    ("fr", "Français"),
    ("de", "Deutsch"),
    ("es", "Español"),
    ("tr", "Türkçe"),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LangPref {
    Always,
    Never,
    Ask,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TranslateOutcome {
    /// ترجمة محلية بالمسرد (عدد الكلمات المترجمة/الكل).
    Local {
        text: String,
        translated: usize,
        total: usize,
    },
    /// طلب جاهز لوجهتنا نحن؛ الإرسال عبر نقل المضيف.
    RemoteRequest {
        url: String,
        body: Vec<u8>,
    },
    /// بوابة صريحة: لا ترجمة مدّعاة.
    Gated(Gate),
    SameLanguage,
    /// لغة غير مدعومة أو نص فوق الحد/فاسد: رفض صريح
    /// قبل أي طلب (كان `from` يُحقن في JSON خامًا).
    InvalidInput,
}

pub struct TranslateService {
    pub config: ServiceConfig,
    /// Features الترجمة بقيم الأصل الافتراضية
    /// (`brave_translate_features.cc`): محرك داخلي مفعّل،
    /// و`kBraveEnableAutoTranslate` معطّلة افتراضيًا.
    pub features: onyx_rust_translate::TranslateFeatures,
    glossary: BTreeMap<(String, String, String), String>, // (from,to,word)
    prefs: BTreeMap<String, LangPref>,
    pub auto_translate: bool,
}

impl Default for TranslateService {
    fn default() -> Self {
        Self::new()
    }
}

impl TranslateService {
    pub fn new() -> Self {
        let mut s = Self {
            config: ServiceConfig::default(),
            features: onyx_rust_translate::TranslateFeatures::DEFAULT,
            glossary: BTreeMap::new(),
            prefs: BTreeMap::new(),
            auto_translate: false,
        };
        // مسرد محلي صغير صريح الحد؛ المحرك الكامل خدمة
        // وجهتنا أو محرك ذاتي عند قيامها (قرار SVC-STUDY1).
        for (en, ar) in [
            ("hello", "مرحبًا"),
            ("welcome", "أهلًا"),
            ("settings", "الإعدادات"),
            ("search", "بحث"),
            ("news", "أخبار"),
            ("privacy", "الخصوصية"),
            ("home", "الرئيسية"),
            ("download", "تنزيل"),
        ] {
            s.add_glossary("en", "ar", en, ar);
            s.add_glossary("ar", "en", ar, en);
        }
        s
    }

    /// رمز لغة مدعوم بعد تطبيع `en-US`/`EN` إلى `en`.
    pub fn normalize_lang(lang: &str) -> Option<&'static str> {
        let base = lang.trim().split(['-', '_']).next()?.to_ascii_lowercase();
        LANGUAGES.iter().map(|(code, _)| *code).find(|c| *c == base)
    }

    pub fn add_glossary(&mut self, from: &str, to: &str, word: &str, translated: &str) {
        if let (Some(from), Some(to)) = (Self::normalize_lang(from), Self::normalize_lang(to)) {
            if bounded_text(word, 128, false) && bounded_text(translated, 256, false) {
                self.glossary.insert(
                    (from.into(), to.into(), word.to_lowercase()),
                    translated.into(),
                );
            }
        }
    }

    pub fn set_pref(&mut self, lang: &str, pref: LangPref) {
        if let Some(lang) = Self::normalize_lang(lang) {
            self.prefs.insert(lang.into(), pref);
        }
    }
    pub fn pref(&self, lang: &str) -> LangPref {
        Self::normalize_lang(lang)
            .and_then(|lang| self.prefs.get(lang).copied())
            .unwrap_or(LangPref::Ask)
    }

    /// كشف لغة محلي بسيط بحرف الكتابة (العربية مقابل
    /// اللاتينية)؛ كشف Chromium الكامل طبقة محرك.
    pub fn detect_language(text: &str) -> &'static str {
        let arabic = text
            .chars()
            .filter(|c| ('\u{0600}'..='\u{06ff}').contains(c))
            .count();
        let latin = text.chars().filter(|c| c.is_ascii_alphabetic()).count();
        if arabic > latin {
            "ar"
        } else {
            "en"
        }
    }

    /// هل تُعرض الفقاعة؟ قرار الكريت الحالي للتلقائي +
    /// تفضيل «أبدًا» لكل لغة.
    pub fn should_offer(&self, page_lang: &str, ui_lang: &str) -> bool {
        // en-US مقابل en نفس اللغة؛ ولغة غير مدعومة لا فقاعة.
        let (Some(page), Some(ui)) = (
            Self::normalize_lang(page_lang),
            Self::normalize_lang(ui_lang),
        ) else {
            return false;
        };
        if page == ui || self.pref(page) == LangPref::Never {
            return false;
        }
        self.features.is_onyx_translate_service_available()
    }

    /// بوابة `TranslatePrefs::ShouldAutoTranslate`
    /// (`chromium_src/.../translate_prefs.cc:22-24`): إن
    /// كانت ميزة الترجمة التلقائية معطّلة (افتراضي الأصل)
    /// فالجواب false دائمًا ولو اختار المستخدم «دائمًا»
    /// للغة أو فعّل التلقائي؛ الاختيار محفوظ ويعمل عند
    /// تفعيل الميزة.
    pub fn should_auto(&self, page_lang: &str, ui_lang: &str) -> bool {
        self.features.is_auto_translate_enabled()
            && self.should_offer(page_lang, ui_lang)
            && (self.auto_translate || self.pref(page_lang) == LangPref::Always)
    }

    /// بوابة `ShouldShowAlwaysTranslateShortcut`
    /// (`chromium_src/.../translate_ui_delegate.cc:17-20`):
    /// لا اختصار «ترجم دائمًا» والميزة معطّلة، وإلا قرار
    /// Chromium/المضيف كما هو.
    pub fn should_show_always_translate_shortcut(&self, chromium_decision: bool) -> bool {
        onyx_rust_translate::should_show_always_translate_shortcut(self.features, chromium_decision)
    }

    /// ترجمة نص: وجهة مهيأة وموافق عليها ← طلب لخدمتنا؛
    /// غير ذلك مسرد محلي؛ وإن لم يترجم المسرد شيئًا
    /// فبوابة صريحة لا نص أصلي متنكر كترجمة.
    pub fn translate(&self, text: &str, from: &str, to: &str) -> TranslateOutcome {
        let (Some(from), Some(to)) = (Self::normalize_lang(from), Self::normalize_lang(to)) else {
            return TranslateOutcome::InvalidInput;
        };
        if !bounded_text(text, MAX_TRANSLATE_CHARS, true) || text.trim().is_empty() {
            return TranslateOutcome::InvalidInput;
        }
        if from == to {
            return TranslateOutcome::SameLanguage;
        }
        if self.config.may_call_server(ServiceId::Translate) {
            let endpoint: &Endpoint = self.config.endpoint.as_ref().unwrap();
            let body = format!(
                "{{\"from\":\"{from}\",\"to\":\"{to}\",\"text\":\"{}\"}}",
                crate::json_escape(text)
            )
            .into_bytes();
            return TranslateOutcome::RemoteRequest {
                url: endpoint.url("v1/translate"),
                body,
            };
        }
        let mut translated = 0usize;
        let mut total = 0usize;
        let out: Vec<String> = text
            .split_whitespace()
            .map(|word| {
                total += 1;
                // علامات ترقيم ملتصقة («hello,») لا تمنع
                // المسرد؛ تُحفظ حول الترجمة.
                let core = word.trim_matches(|c: char| c.is_ascii_punctuation());
                let prefix_len = word.len()
                    - word
                        .trim_start_matches(|c: char| c.is_ascii_punctuation())
                        .len();
                let (prefix, rest) = word.split_at(prefix_len);
                let suffix = &rest[core.len()..];
                let key = (from.to_string(), to.to_string(), core.to_lowercase());
                match self.glossary.get(&key) {
                    Some(t) => {
                        translated += 1;
                        format!("{prefix}{t}{suffix}")
                    }
                    None => word.to_string(),
                }
            })
            .collect();
        if translated == 0 {
            return TranslateOutcome::Gated(self.config.gate(ServiceId::Translate));
        }
        TranslateOutcome::Local {
            text: out.join(" "),
            translated,
            total,
        }
    }

    /// تحليل رد خدمتنا (شكلنا نحن: `{"text":"..."}`).
    /// صارم: كائن واحد وحقل `text` نصي، هروب JSON كامل
    /// بما فيه `\uXXXX` وأزواج surrogate، وهروب فاسد أو
    /// ذيل بعد الكائن يُرفض بدل قبوله صامتًا.
    pub fn parse_response(body: &str) -> Option<String> {
        if body.len() > crate::MAX_BODY_BYTES {
            return None;
        }
        let body = body.trim();
        let inner = body.strip_prefix('{')?.strip_suffix('}')?.trim();
        let rest = inner.strip_prefix("\"text\"")?.trim_start();
        let rest = rest.strip_prefix(':')?.trim_start();
        let mut chars = rest.strip_prefix('"')?.chars().peekable();
        let mut out = String::new();
        loop {
            match chars.next()? {
                '"' => break,
                '\\' => match chars.next()? {
                    '"' => out.push('"'),
                    '\\' => out.push('\\'),
                    '/' => out.push('/'),
                    'b' => out.push('\u{8}'),
                    'f' => out.push('\u{c}'),
                    'n' => out.push('\n'),
                    'r' => out.push('\r'),
                    't' => out.push('\t'),
                    'u' => {
                        let read4 = |chars: &mut std::iter::Peekable<std::str::Chars<'_>>| {
                            let mut value = 0u32;
                            for _ in 0..4 {
                                value = value * 16 + chars.next()?.to_digit(16)?;
                            }
                            Some(value)
                        };
                        let first = read4(&mut chars)?;
                        let code = if (0xD800..0xDC00).contains(&first) {
                            // زوج surrogate: يلزمه \uDC00..DFFF.
                            if chars.next()? != '\\' || chars.next()? != 'u' {
                                return None;
                            }
                            let second = read4(&mut chars)?;
                            if !(0xDC00..0xE000).contains(&second) {
                                return None;
                            }
                            0x10000 + ((first - 0xD800) << 10) + (second - 0xDC00)
                        } else {
                            first
                        };
                        out.push(char::from_u32(code)?);
                    }
                    _ => return None,
                },
                c if (c as u32) < 0x20 => return None,
                c => out.push(c),
            }
        }
        // لا شيء بعد إغلاق النص إلا فراغات (الكائن أُغلق).
        if chars.any(|c| !c.is_whitespace()) {
            return None;
        }
        Some(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Endpoint;

    #[test]
    fn local_glossary_and_gate_and_remote_request() {
        let mut svc = TranslateService::new();
        assert_eq!(TranslateService::detect_language("مرحبًا بالعالم"), "ar");
        match svc.translate("hello settings", "en", "ar") {
            TranslateOutcome::Local {
                text,
                translated,
                total,
            } => {
                assert_eq!(text, "مرحبًا الإعدادات");
                assert_eq!((translated, total), (2, 2));
            }
            other => panic!("{other:?}"),
        }
        // لا مسرد ولا وجهة: بوابة صريحة.
        assert!(matches!(
            svc.translate("quantum chromodynamics", "en", "ar"),
            TranslateOutcome::Gated(_)
        ));
        // وجهتنا مهيأة وموافق: طلب لوجهتنا فقط.
        svc.config = ServiceConfig {
            endpoint: Some(Endpoint::parse("https://translate.example.com").unwrap()),
            enabled: true,
            consent: true,
        };
        match svc.translate("hello", "en", "ar") {
            TranslateOutcome::RemoteRequest { url, .. } => {
                assert_eq!(url, "https://translate.example.com/v1/translate")
            }
            other => panic!("{other:?}"),
        }
        assert_eq!(
            TranslateService::parse_response("{\"text\":\"مرحبًا\"}").unwrap(),
            "مرحبًا"
        );
    }

    #[test]
    fn prefs_always_never_auto() {
        let mut svc = TranslateService::new();
        svc.set_pref("en", LangPref::Never);
        assert!(!svc.should_offer("en", "ar"));
        svc.set_pref("en", LangPref::Always);
        // الميزة معطّلة افتراضيًا كما الأصل: «دائمًا» وحده
        // لا يترجم تلقائيًا.
        assert!(!svc.should_auto("en", "ar"));
        assert!(!svc.should_show_always_translate_shortcut(true));
        svc.features.enable_auto_translate = true;
        assert!(svc.should_auto("en", "ar"));
        assert!(svc.should_show_always_translate_shortcut(true));
        assert!(!svc.should_show_always_translate_shortcut(false));
        assert!(!svc.should_offer("ar", "ar"));
    }
    #[test]
    fn invalid_language_cannot_inject_json_and_response_escapes() {
        let mut svc = TranslateService::new();
        svc.config = ServiceConfig {
            endpoint: Some(Endpoint::parse("https://translate.example.com").unwrap()),
            enabled: true,
            consent: true,
        };
        // حقن عبر from كان يصل جسم JSON خامًا.
        assert_eq!(
            svc.translate("hello", "en\",\"x\":1", "ar"),
            TranslateOutcome::InvalidInput
        );
        assert_eq!(
            svc.translate("hello", "xx", "ar"),
            TranslateOutcome::InvalidInput
        );
        // تطبيع en-US وترقيم ملتصق بالمسرد.
        let local = TranslateService::new();
        match local.translate("Hello, settings!", "en-US", "ar") {
            TranslateOutcome::Local { text, .. } => assert_eq!(text, "مرحبًا, الإعدادات!"),
            other => panic!("{other:?}"),
        }
        assert!(!local.should_offer("en-US", "en"));
        // هروب \u وزوج surrogate وهروب فاسد وذيل زائد.
        assert_eq!(
            TranslateService::parse_response(
                "{\"text\":\"\\u0645\\u0631\\u062d\\u0628\\u064b\\u0627\"}"
            )
            .unwrap(),
            "مرحبًا"
        );
        assert_eq!(
            TranslateService::parse_response("{\"text\":\"\\ud83d\\ude00\"}").unwrap(),
            "😀"
        );
        assert!(TranslateService::parse_response("{\"text\":\"\\x\"}").is_none());
        assert!(TranslateService::parse_response("{\"text\":\"a\"} garbage").is_none());
        assert!(TranslateService::parse_response("{\"other\":\"a\"}").is_none());
    }
}
