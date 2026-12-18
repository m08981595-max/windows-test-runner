// Copyright (c) 2024 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! مقاييس اللغة — ترجمة حرفية إلى Rust من brave-core
//! (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1):
//! `components/misc_metrics/language_metrics.{h,cc}`
//! بترتيب الأصل وفروعه وقائمة رموز اللغات الـ184
//! بترتيبها، وانعكاس `language_metrics_unittest.cc`
//! بحالتيه بنفس البيانات والتوقعات والترتيب.
//! `PrefChangeRegistrar` و`language::ExtractBaseLanguage`
//! واسم pref اللغات حدود Chromium بأسماء الأصل؛ اسم
//! الـpref (`intl.accept_languages`) من Chromium وليس
//! في لقطة brave-core فيُوثَّق كحد (عيب MISC-06).
//! وفق SPEC-AR.md بنود 13–20؛ لا NOTREACHED/CHECK/
//! DCHECK في هذا الملف، ولغة غير معروفة أو فارغة تعلّق
//! المقياس بـ`INT_MAX - 1` كما الأصل بلا إيقاف.

use crate::bounds::{HistogramHandle, PrefHandle};

/// `kPrimaryLanguageHistogramName`.
pub const K_PRIMARY_LANGUAGE_HISTOGRAM_NAME: &str = "Brave.Core.PrimaryLang";

/// حد `language::prefs::kAcceptLanguages` (Chromium).
pub const K_ACCEPT_LANGUAGES_PREF: &str = "intl.accept_languages";

/// يقابل `LanguageSynonymPair`.
struct LanguageSynonymPair {
    deprecated_code: &'static str,
    active_code: &'static str,
}

/// يقابل `kOrderedLangCodes` (`MakeFixedFlatSet` مرتب
/// فريد) بترتيب الأصل؛ مؤشر الرمز هو قيمة الـhistogram.
const K_ORDERED_LANG_CODES: [&str; 184] = [
    "aa", // Afar
    "ab", // Abkhazian
    "ae", // Avestan
    "af", // Afrikaans
    "ak", // Akan
    "am", // Amharic
    "an", // Aragonese
    "ar", // Arabic
    "as", // Assamese
    "av", // Avaric
    "ay", // Aymara
    "az", // Azerbaijani
    "ba", // Bashkir
    "be", // Belarusian
    "bg", // Bulgarian
    "bh", // Bihari languages
    "bi", // Bislama
    "bm", // Bambara
    "bn", // Bengali
    "bo", // Tibetan
    "br", // Breton
    "bs", // Bosnian
    "ca", // Catalan; Valencian
    "ce", // Chechen
    "ch", // Chamorro
    "co", // Corsican
    "cr", // Cree
    "cs", // Czech
    "cu", // Church Slavic; Old Slavonic; Church Slavonic; Old Bulgarian;
    "cv", // Chuvash
    "cy", // Welsh
    "da", // Danish
    "de", // German
    "dv", // Divehi; Dhivehi; Maldivian
    "dz", // Dzongkha
    "ee", // Ewe
    "el", // "Greek, Modern (1453-)"
    "en", // English
    "eo", // Esperanto
    "es", // Spanish; Castilian
    "et", // Estonian
    "eu", // Basque
    "fa", // Persian
    "ff", // Fulah
    "fi", // Finnish
    "fj", // Fijian
    "fo", // Faroese
    "fr", // French
    "fy", // Western Frisian
    "ga", // Irish
    "gd", // Gaelic; Scottish Gaelic
    "gl", // Galician
    "gn", // Guarani
    "gu", // Gujarati
    "gv", // Manx
    "ha", // Hausa
    "he", // Hebrew
    "hi", // Hindi
    "ho", // Hiri Motu
    "hr", // Croatian
    "ht", // Haitian; Haitian Creole
    "hu", // Hungarian
    "hy", // Armenian
    "hz", // Herero
    "ia", // Interlingua (International Auxiliary Language Association)
    "id", // Indonesian
    "ie", // Interlingue; Occidental
    "ig", // Igbo
    "ii", // Sichuan Yi; Nuosu
    "ik", // Inupiaq
    "io", // Ido
    "is", // Icelandic
    "it", // Italian
    "iu", // Inuktitut
    "ja", // Japanese
    "jv", // Javanese
    "ka", // Georgian
    "kg", // Kongo
    "ki", // Kikuyu; Gikuyu
    "kj", // Kuanyama; Kwanyama
    "kk", // Kazakh
    "kl", // Kalaallisut; Greenlandic
    "km", // Central Khmer
    "kn", // Kannada
    "ko", // Korean
    "kr", // Kanuri
    "ks", // Kashmiri
    "ku", // Kurdish
    "kv", // Komi
    "kw", // Cornish
    "ky", // Kirghiz; Kyrgyz
    "la", // Latin
    "lb", // Luxembourgish; Letzeburgesch
    "lg", // Ganda
    "li", // Limburgan; Limburger; Limburgish
    "ln", // Lingala
    "lo", // Lao
    "lt", // Lithuanian
    "lu", // Luba-Katanga
    "lv", // Latvian
    "mg", // Malagasy
    "mh", // Marshallese
    "mi", // Maori
    "mk", // Macedonian
    "ml", // Malayalam
    "mn", // Mongolian
    "mr", // Marathi
    "ms", // Malay
    "mt", // Maltese
    "my", // Burmese
    "na", // Nauru
    "nb", // "Bokmål, Norwegian; Norwegian Bokmål"
    "nd", // "Ndebele, North; North Ndebele"
    "ne", // Nepali
    "ng", // Ndonga
    "nl", // Dutch; Flemish
    "nn", // "Norwegian Nynorsk; Nynorsk, Norwegian"
    "no", // Norwegian
    "nr", // "Ndebele, South; South Ndebele"
    "nv", // Navajo; Navaho
    "ny", // Chichewa; Chewa; Nyanja
    "oc", // Occitan (post 1500)
    "oj", // Ojibwa
    "om", // Oromo
    "or", // Oriya
    "os", // Ossetian; Ossetic
    "pa", // Panjabi; Punjabi
    "pi", // Pali
    "pl", // Polish
    "ps", // Pushto; Pashto
    "pt", // Portuguese
    "qu", // Quechua
    "rm", // Romansh
    "rn", // Rundi
    "ro", // Romanian; Moldavian; Moldovan
    "ru", // Russian
    "rw", // Kinyarwanda
    "sa", // Sanskrit
    "sc", // Sardinian
    "sd", // Sindhi
    "se", // Northern Sami
    "sg", // Sango
    "si", // Sinhala; Sinhalese
    "sk", // Slovak
    "sl", // Slovenian
    "sm", // Samoan
    "sn", // Shona
    "so", // Somali
    "sq", // Albanian
    "sr", // Serbian
    "ss", // Swati
    "st", // "Sotho, Southern"
    "su", // Sundanese
    "sv", // Swedish
    "sw", // Swahili
    "ta", // Tamil
    "te", // Telugu
    "tg", // Tajik
    "th", // Thai
    "ti", // Tigrinya
    "tk", // Turkmen
    "tl", // Tagalog
    "tn", // Tswana
    "to", // Tonga (Tonga Islands)
    "tr", // Turkish
    "ts", // Tsonga
    "tt", // Tatar
    "tw", // Twi
    "ty", // Tahitian
    "ug", // Uighur; Uyghur
    "uk", // Ukrainian
    "ur", // Urdu
    "uz", // Uzbek
    "ve", // Venda
    "vi", // Vietnamese
    "vo", // Volapük
    "wa", // Walloon
    "wo", // Wolof
    "xh", // Xhosa
    "yi", // Yiddish
    "yo", // Yoruba
    "za", // Zhuang; Chuang
    "zh", // Chinese
    "zu", // Zulu
];

/// يقابل `kLanguageSynonyms` بترتيب الأصل.
const K_LANGUAGE_SYNONYMS: [LanguageSynonymPair; 6] = [
    LanguageSynonymPair {
        deprecated_code: "in",
        active_code: "id",
    },
    LanguageSynonymPair {
        deprecated_code: "iw",
        active_code: "he",
    },
    LanguageSynonymPair {
        deprecated_code: "ji",
        active_code: "yi",
    },
    LanguageSynonymPair {
        deprecated_code: "jw",
        active_code: "jv",
    },
    LanguageSynonymPair {
        deprecated_code: "mo",
        active_code: "ro",
    },
    LanguageSynonymPair {
        deprecated_code: "gsw",
        active_code: "de",
    },
];

/// حد `language::ExtractBaseLanguage` (Chromium) بقدر
/// استعماله هنا: الجزء قبل أول `-`/`_` بأحرف صغيرة
/// (en-US -> en كما اختبار الأصل)؛ التنفيذ الكامل في
/// Chromium ربط إنتاجي (عيب MISC-06).
fn extract_base_language(language: &str) -> String {
    let base = language.split(['-', '_']).next().unwrap_or(language);
    base.to_ascii_lowercase()
}

/// يقابل `LanguageMetrics`.
pub struct LanguageMetrics {
    profile_prefs: PrefHandle,
    histogram: HistogramHandle,
}

impl LanguageMetrics {
    /// يقابل المنشئ: تسجيل مراقبة pref اللغات
    /// (`PrefChangeRegistrar` حدّ ربط؛ المستدعي ينادي
    /// [`LanguageMetrics::record_language_metric`] عند
    /// التغير) ثم `RecordLanguageMetric()`.
    pub fn new(profile_prefs: PrefHandle, histogram: HistogramHandle) -> Self {
        let metrics = LanguageMetrics {
            profile_prefs,
            histogram,
        };
        metrics.record_language_metric();
        metrics
    }

    /// يقابل `RecordLanguageMetric()` بفروعه بترتيب
    /// الأصل.
    pub fn record_language_metric(&self) {
        let languages = self
            .profile_prefs
            .borrow()
            .get_string(K_ACCEPT_LANGUAGES_PREF);
        // base::SplitString(languages, ",", TRIM_WHITESPACE,
        // SPLIT_WANT_NONEMPTY): القصّ بمسافات ASCII فقط
        // كما base، لا مسافات Unicode (R8-MISC-06).
        let languages_split: Vec<&str> = languages
            .split(',')
            .map(|part| part.trim_matches([' ', '\t', '\n', '\u{b}', '\u{c}', '\r']))
            .filter(|part| !part.is_empty())
            .collect();
        if languages_split.is_empty() {
            // Suspend metric if primary language not detected
            self.histogram.borrow_mut().uma_histogram_exact_linear(
                K_PRIMARY_LANGUAGE_HISTOGRAM_NAME,
                i32::MAX - 1,
                K_ORDERED_LANG_CODES.len() as i32,
            );
            return;
        }

        let mut primary_language = extract_base_language(languages_split[0]);
        for synonym_pair in &K_LANGUAGE_SYNONYMS {
            if primary_language == synonym_pair.deprecated_code {
                primary_language = synonym_pair.active_code.to_string();
            }
        }

        // set answer to fallback which will suspend the
        // metric if the language is not found in the list
        let mut answer = i32::MAX - 1;

        if let Some(index) = K_ORDERED_LANG_CODES
            .iter()
            .position(|code| *code == primary_language)
        {
            answer = index as i32;
        }

        self.histogram.borrow_mut().uma_histogram_exact_linear(
            K_PRIMARY_LANGUAGE_HISTOGRAM_NAME,
            answer,
            K_ORDERED_LANG_CODES.len() as i32,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bounds::{HistogramTester, PrefRegistrySimple, PrefService, TestingPrefService};
    use std::cell::RefCell;
    use std::rc::Rc;

    // يقابل LanguageMetricsUnitTest.
    struct Fixture {
        profile_prefs: Rc<RefCell<TestingPrefService>>,
        tester: Rc<RefCell<HistogramTester>>,
        metrics: LanguageMetrics,
    }

    impl Fixture {
        fn new() -> Self {
            let profile_prefs = Rc::new(RefCell::new(TestingPrefService::new()));
            profile_prefs
                .borrow_mut()
                .register_string_pref(K_ACCEPT_LANGUAGES_PREF, "");
            let tester = Rc::new(RefCell::new(HistogramTester::new()));
            let metrics = LanguageMetrics::new(
                profile_prefs.clone() as PrefHandle,
                tester.clone() as HistogramHandle,
            );
            Fixture {
                profile_prefs,
                tester,
                metrics,
            }
        }

        /// تعيين pref اللغات يطلق المراقب في الأصل؛ هنا
        /// نستدعي دالة التسجيل نفسها بعد التعيين.
        fn set_accept_languages(&self, value: &str) {
            self.profile_prefs
                .borrow_mut()
                .set_string(K_ACCEPT_LANGUAGES_PREF, value);
            self.metrics.record_language_metric();
        }
    }

    // انعكاس Basic.
    #[test]
    fn basic() {
        let f = Fixture::new();
        f.tester
            .borrow()
            .expect_unique_sample(K_PRIMARY_LANGUAGE_HISTOGRAM_NAME, i32::MAX - 1, 1);

        // bad language code
        f.set_accept_languages("zz");
        f.tester
            .borrow()
            .expect_unique_sample(K_PRIMARY_LANGUAGE_HISTOGRAM_NAME, i32::MAX - 1, 2);

        f.set_accept_languages("en-US,en");
        f.tester
            .borrow()
            .expect_bucket_count(K_PRIMARY_LANGUAGE_HISTOGRAM_NAME, 37, 1);

        f.set_accept_languages("fr-CA,en-US,en");
        f.tester
            .borrow()
            .expect_bucket_count(K_PRIMARY_LANGUAGE_HISTOGRAM_NAME, 47, 1);
        f.tester
            .borrow()
            .expect_total_count(K_PRIMARY_LANGUAGE_HISTOGRAM_NAME, 4);
    }

    // انعكاس DeprecatedCodes.
    #[test]
    fn deprecated_codes() {
        let f = Fixture::new();
        f.tester
            .borrow()
            .expect_unique_sample(K_PRIMARY_LANGUAGE_HISTOGRAM_NAME, i32::MAX - 1, 1);

        // should convert to 'he'
        f.set_accept_languages("iw");
        f.tester
            .borrow()
            .expect_bucket_count(K_PRIMARY_LANGUAGE_HISTOGRAM_NAME, 56, 1);

        // should convert to 'ro'
        f.set_accept_languages("mo");
        f.tester
            .borrow()
            .expect_bucket_count(K_PRIMARY_LANGUAGE_HISTOGRAM_NAME, 134, 1);
        f.tester
            .borrow()
            .expect_total_count(K_PRIMARY_LANGUAGE_HISTOGRAM_NAME, 3);
    }

    // مراجعة R8-MISC-06: TRIM_WHITESPACE في base يقصّ
    // ASCII فقط؛ مسافة غير قابلة للكسر قبل الرمز تبقى
    // فلا يُعرف الرمز ويُعلَّق المقياس كما الأصل.
    #[test]
    fn trim_is_ascii_whitespace_only() {
        let f = Fixture::new();
        f.set_accept_languages("\u{a0}en");
        f.tester
            .borrow()
            .expect_bucket_count(K_PRIMARY_LANGUAGE_HISTOGRAM_NAME, i32::MAX - 1, 2);
        f.set_accept_languages(" en-US , fr");
        f.tester
            .borrow()
            .expect_bucket_count(K_PRIMARY_LANGUAGE_HISTOGRAM_NAME, 37, 1);
    }
}
