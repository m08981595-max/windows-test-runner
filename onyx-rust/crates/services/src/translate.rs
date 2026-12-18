//! Translate — مقابلنا الخاص: فقاعة ترجمة/أصل/«دائمًا»
//! وتلقائي بنفس استعمال الأصل، وخدمة ترجمة على وجهتنا
//! المهيأة فقط. بلا وجهة: مسرد محلي محدود صريح ولا
//! رجوع صامت لأي خدمة خارجية. قرارات التوفر من كريت
//! translate الحالي عبر واجهته.

use crate::{Endpoint, Gate, ServiceConfig, ServiceId};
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
}

pub struct TranslateService {
    pub config: ServiceConfig,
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

    pub fn add_glossary(&mut self, from: &str, to: &str, word: &str, translated: &str) {
        self.glossary.insert(
            (from.into(), to.into(), word.to_lowercase()),
            translated.into(),
        );
    }

    pub fn set_pref(&mut self, lang: &str, pref: LangPref) {
        self.prefs.insert(lang.into(), pref);
    }
    pub fn pref(&self, lang: &str) -> LangPref {
        self.prefs.get(lang).copied().unwrap_or(LangPref::Ask)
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
        if page_lang == ui_lang || self.pref(page_lang) == LangPref::Never {
            return false;
        }
        let features = onyx_rust_translate::TranslateFeatures::DEFAULT;
        features.is_onyx_translate_service_available()
    }

    pub fn should_auto(&self, page_lang: &str, ui_lang: &str) -> bool {
        self.should_offer(page_lang, ui_lang)
            && (self.auto_translate || self.pref(page_lang) == LangPref::Always)
    }

    /// ترجمة نص: وجهة مهيأة وموافق عليها ← طلب لخدمتنا؛
    /// غير ذلك مسرد محلي؛ وإن لم يترجم المسرد شيئًا
    /// فبوابة صريحة لا نص أصلي متنكر كترجمة.
    pub fn translate(&self, text: &str, from: &str, to: &str) -> TranslateOutcome {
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
                let key = (from.to_string(), to.to_string(), word.to_lowercase());
                match self.glossary.get(&key) {
                    Some(t) => {
                        translated += 1;
                        t.clone()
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
    pub fn parse_response(body: &str) -> Option<String> {
        let start = body.find("\"text\"")?;
        let rest = &body[start..];
        let q1 = rest.find(':')?;
        let rest = rest[q1 + 1..].trim_start().strip_prefix('"')?;
        let mut out = String::new();
        let mut chars = rest.chars();
        while let Some(c) = chars.next() {
            match c {
                '"' => return Some(out),
                '\\' => match chars.next()? {
                    'n' => out.push('\n'),
                    't' => out.push('\t'),
                    other => out.push(other),
                },
                c => out.push(c),
            }
        }
        None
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
        assert!(svc.should_auto("en", "ar"));
        assert!(!svc.should_offer("ar", "ar"));
    }
}
