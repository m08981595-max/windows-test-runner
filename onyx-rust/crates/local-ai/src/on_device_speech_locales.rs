// Copyright (c) 2026 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! لغات التعرف على الكلام على الجهاز — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)، الملفات:
//! - `components/local_ai/core/on_device_speech_locales.h`
//! - `components/local_ai/core/on_device_speech_locales.cc`
//! - `components/local_ai/core/on_device_speech_locales_unittest.cc`
//!   (اختباراته الستة منعكسة أسفل الملف بنفس البيانات والترتيب)
//!
//! حد صريح (عيب LOCALAI-04): مطابقة التاغ في الأصل عمل
//! `base::i18n::LanguageTagMatcher` و`GetLanguageTagFromString`
//! (`base/i18n/language_tag*.h` و`tag_converters.h`، Chromium
//! وبيانات CLDR ليست في اللقطة): مسافات لغوية ووالدات CLDR عامة.
//! المترجم هنا الجدول والقرارات الموثقة في الأصل واختباره وتعليقاته
//! حرفيًا: كل تاغ يحل لنفسه، en-US وحده للإنجليزية بأي منطقة وبأي
//! حالة أحرف، es-MX إلى es-US وpt-AO إلى pt-PT عبر الوالدة،
//! اللغة وحدها إلى أول صفوفها (es-ES وpt-BR وfr-FR)، fr-BE إلى
//! fr-FR، de-AT إلى de-DE (مثال الهيدر)، وما لا لغة له أو لا
//! يُحلَّل إلى لا شيء. مسافات CLDR لما عدا هذه الحالات الموثقة
//! ليست مدّعاة.

use crate::on_device_speech_recognition::OnDeviceSpeechModel;

/// `OnDeviceSpeechLocale`: لغة يخدمها التعرف على الكلام على
/// الجهاز في Brave.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OnDeviceSpeechLocale {
    /// `tag`: تاغ BCP 47 القانوني؛ عامل الكلام يأخذه لغةً لبث.
    pub tag: &'static str,
    /// `model`: النموذج الأقل لغات الذي يخدم اللغة: الإنجليزي
    /// لـen-US، ومتعدد اللغات لبقية اللغات. متعدد اللغات يخدم كل
    /// لغة، en-US أيضًا. هذا الحقل لا يقول هل يستطيع Brave عرض
    /// النموذج. (افتراضية الأصل `kEnglish`.)
    pub model: OnDeviceSpeechModel,
}

/// `kLocales` في النطاق المجهول في الأصل، بنفس الترتيب: كل تاغ
/// قانوني BCP 47 في صف واحد فقط. المطابق يعطي «fr» أو «fr-BE»
/// أول لغتين على المسافة نفسها، فـ«fr-FR» قبل «fr-CA». en-US هي
/// اللغة الواحدة لكل تاغات الإنجليزية.
const K_LOCALES: [OnDeviceSpeechLocale; 18] = [
    OnDeviceSpeechLocale {
        tag: "en-US",
        model: OnDeviceSpeechModel::K_ENGLISH,
    },
    OnDeviceSpeechLocale {
        tag: "ar",
        model: OnDeviceSpeechModel::K_MULTILINGUAL,
    },
    OnDeviceSpeechLocale {
        tag: "de-DE",
        model: OnDeviceSpeechModel::K_MULTILINGUAL,
    },
    OnDeviceSpeechLocale {
        tag: "es-ES",
        model: OnDeviceSpeechModel::K_MULTILINGUAL,
    },
    OnDeviceSpeechLocale {
        tag: "es-US",
        model: OnDeviceSpeechModel::K_MULTILINGUAL,
    },
    OnDeviceSpeechLocale {
        tag: "fr-FR",
        model: OnDeviceSpeechModel::K_MULTILINGUAL,
    },
    OnDeviceSpeechLocale {
        tag: "fr-CA",
        model: OnDeviceSpeechModel::K_MULTILINGUAL,
    },
    OnDeviceSpeechLocale {
        tag: "hi-IN",
        model: OnDeviceSpeechModel::K_MULTILINGUAL,
    },
    OnDeviceSpeechLocale {
        tag: "it-IT",
        model: OnDeviceSpeechModel::K_MULTILINGUAL,
    },
    OnDeviceSpeechLocale {
        tag: "ja-JP",
        model: OnDeviceSpeechModel::K_MULTILINGUAL,
    },
    OnDeviceSpeechLocale {
        tag: "ko-KR",
        model: OnDeviceSpeechModel::K_MULTILINGUAL,
    },
    OnDeviceSpeechLocale {
        tag: "nl-NL",
        model: OnDeviceSpeechModel::K_MULTILINGUAL,
    },
    OnDeviceSpeechLocale {
        tag: "pt-BR",
        model: OnDeviceSpeechModel::K_MULTILINGUAL,
    },
    OnDeviceSpeechLocale {
        tag: "pt-PT",
        model: OnDeviceSpeechModel::K_MULTILINGUAL,
    },
    OnDeviceSpeechLocale {
        tag: "ru-RU",
        model: OnDeviceSpeechModel::K_MULTILINGUAL,
    },
    OnDeviceSpeechLocale {
        tag: "tr-TR",
        model: OnDeviceSpeechModel::K_MULTILINGUAL,
    },
    OnDeviceSpeechLocale {
        tag: "uk-UA",
        model: OnDeviceSpeechModel::K_MULTILINGUAL,
    },
    OnDeviceSpeechLocale {
        tag: "vi-VN",
        model: OnDeviceSpeechModel::K_MULTILINGUAL,
    },
];

/// `GetOnDeviceSpeechLocales`: كل اللغات التي يخدمها التعرف على
/// الكلام على الجهاز في Brave، بترتيب الجدول.
pub fn get_on_device_speech_locales() -> &'static [OnDeviceSpeechLocale] {
    &K_LOCALES
}

/// `FindOnDeviceSpeechLocale` في النطاق المجهول: اللغة التي تاغها
/// `tag` متجاهلًا حالة الأحرف (`base::EqualsCaseInsensitiveASCII`)،
/// أو لا شيء.
fn find_on_device_speech_locale(tag: &str) -> Option<&'static OnDeviceSpeechLocale> {
    K_LOCALES
        .iter()
        .find(|candidate| candidate.tag.eq_ignore_ascii_case(tag))
}

/// تحليل تاغ BCP 47 بقدر ما يقرره هذا المكوّن (حد
/// `base::i18n::GetLanguageTagFromString`، عيب LOCALAI-04):
/// لغة من حرفين أو ثلاثة ASCII، ثم أجزاء فرعية من 1–8 أحرف/أرقام
/// ASCII مفصولة بـ`-`، بلا جزء فارغ. غير ذلك لا يُحلَّل (`""` و
/// `"not a tag"` في اختبار الأصل). يرجع (اللغة بأحرف صغيرة،
/// المنطقة بأحرف كبيرة إن وجد جزء منطقة من حرفين).
fn parse_language_tag(language: &str) -> Option<(String, Option<String>)> {
    let mut subtags = language.split('-');
    let primary = subtags.next()?;
    if !(2..=3).contains(&primary.len()) || !primary.bytes().all(|b| b.is_ascii_alphabetic()) {
        return None;
    }
    let mut region = None;
    for subtag in subtags {
        if subtag.is_empty()
            || subtag.len() > 8
            || !subtag.bytes().all(|b| b.is_ascii_alphanumeric())
        {
            return None;
        }
        // أول جزء من حرفين أبجديين بعد اللغة (وبعد script محتمل
        // من أربعة) هو المنطقة في BCP 47.
        if region.is_none() && subtag.len() == 2 && subtag.bytes().all(|b| b.is_ascii_alphabetic())
        {
            region = Some(subtag.to_ascii_uppercase());
        }
    }
    Some((primary.to_ascii_lowercase(), region))
}

/// `ResolveOnDeviceSpeechLocale`: اللغة التي تخدم `language`
/// (تاغ BCP 47 لصفحة)، أو لا شيء حين لا لغة تخدمها؛ مثال الهيدر:
/// «de-AT» يعطي «de-DE».
///
/// قرارات المطابق الموثقة في الأصل (رأس الملف، عيب LOCALAI-04
/// للعمومية): تاغ لا يُحلَّل إلى لا شيء؛ مطابقة تاغ كاملة بلا
/// حساسية حالة؛ وإلا لغة التاغ تختار من صفوفها: منطقة تختار صفًا
/// ليس أول لغتها عبر والدتها CLDR في الحالتين الموثقتين
/// («es-MX» إلى «es-US» وكلاهما تحت es-419، و«pt-AO» إلى
/// «pt-PT»)، والمطابقة على اللغة وحدها تعطي أول صف (es-ES و
/// pt-BR وfr-FR)، و«fr-BE» على المسافة نفسها من الصفين الفرنسيين
/// فيأخذ أولهما fr-FR. لغة بلا صف إلى لا شيء.
pub fn resolve_on_device_speech_locale(language: &str) -> Option<&'static OnDeviceSpeechLocale> {
    let (primary, region) = parse_language_tag(language)?;
    if let Some(locale) = find_on_device_speech_locale(language) {
        return Some(locale);
    }
    let mut candidates = K_LOCALES.iter().filter(|locale| {
        locale
            .tag
            .split('-')
            .next()
            .is_some_and(|tag_language| tag_language == primary)
    });
    let first = candidates.next()?;
    let rest: Vec<&OnDeviceSpeechLocale> = candidates.collect();
    if rest.is_empty() {
        return Some(first);
    }
    // منطقة تختار صفًا ليس أول لغتها عبر والدتها CLDR — الحالتان
    // الموثقتان في تعليق `GetLocaleMatcher` في الأصل.
    let by_parent = match (primary.as_str(), region.as_deref()) {
        ("es", Some("MX")) => Some("es-US"),
        ("pt", Some("AO")) => Some("pt-PT"),
        _ => None,
    };
    if let Some(tag) = by_parent {
        return find_on_device_speech_locale(tag);
    }
    // منطقة تطابق منطقة صف من الصفوف (تاغ بأجزاء إضافية بعد
    // المنطقة) تختار ذلك الصف؛ وإلا أول صفوف اللغة.
    if let Some(region) = &region {
        for candidate in std::iter::once(first).chain(rest) {
            if candidate.tag.split('-').nth(1) == Some(region.as_str()) {
                return Some(candidate);
            }
        }
    }
    Some(first)
}

/// `OnDeviceSpeechModelServesLocale`: هل `candidate` يخدم
/// `locale`. متعدد اللغات يخدم كل لغة، والإنجليزي يخدم en-US فقط.
///
/// فرع `NOTREACHED()` في الأصل بعد الـswitch: مستحيل لقيمتي
/// النموذج الصالحتين، ولا يصله إلا قيمة مصبوبة لا نموذج لها؛
/// يقابله `unreachable!` إيقافًا فوريًا كاملًا (SPEC بندا 19/20)،
/// مختبر `should_panic` أسفل الملف.
pub fn on_device_speech_model_serves_locale(
    candidate: OnDeviceSpeechModel,
    locale: &OnDeviceSpeechLocale,
) -> bool {
    match candidate {
        OnDeviceSpeechModel::K_ENGLISH => locale.model == OnDeviceSpeechModel::K_ENGLISH,
        OnDeviceSpeechModel::K_MULTILINGUAL => true,
        _ => unreachable!("NOTREACHED in local_ai::OnDeviceSpeechModelServesLocale"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    /// `Resolve` في اختبار الأصل.
    fn resolve(language: &str) -> Option<&'static str> {
        resolve_on_device_speech_locale(language).map(|locale| locale.tag)
    }

    /// `EachLocaleResolvesToItself`: كل تاغ في صف واحد، وكل صف
    /// يحل لنفسه.
    #[test]
    fn each_locale_resolves_to_itself() {
        let mut tags = HashSet::new();
        for locale in get_on_device_speech_locales() {
            assert!(tags.insert(locale.tag), "{}", locale.tag);
            assert_eq!(Some(locale.tag), resolve(locale.tag));
        }
    }

    /// `ResolvesEachEnglishTagToEnUS`: en-US هي لغة الإنجليزية
    /// الواحدة؛ تخدم اللغة وحدها وكل منطقة أخرى، وحالة أحرف
    /// التاغ لا تغير اللغة.
    #[test]
    fn resolves_each_english_tag_to_en_us() {
        assert_eq!(Some("en-US"), resolve("en"));
        assert_eq!(Some("en-US"), resolve("en-GB"));
        assert_eq!(Some("en-US"), resolve("EN-GB"));
    }

    /// `ResolvesSpanishAndPortugueseByRegion`: منطقة قد تختار لغة
    /// ليست أول لغتها.
    #[test]
    fn resolves_spanish_and_portuguese_by_region() {
        assert_eq!(Some("es-ES"), resolve("es"));
        assert_eq!(Some("es-US"), resolve("es-MX"));
        assert_eq!(Some("pt-BR"), resolve("pt"));
        assert_eq!(Some("pt-PT"), resolve("pt-AO"));
    }

    /// `ResolvesFrenchToFrFR`: fr-FR وfr-CA على المسافة نفسها من
    /// «fr»، فاللغة وحدها والمناطق الأخرى تأخذ أول الصفين fr-FR.
    #[test]
    fn resolves_french_to_fr_fr() {
        assert_eq!(Some("fr-FR"), resolve("fr"));
        assert_eq!(Some("fr-FR"), resolve("fr-BE"));
    }

    /// `EachModelServesItsLocales`: متعدد اللغات يخدم كل لغة،
    /// en-US أيضًا؛ والإنجليزي يخدم en-US فقط.
    #[test]
    fn each_model_serves_its_locales() {
        for locale in get_on_device_speech_locales() {
            assert!(
                on_device_speech_model_serves_locale(OnDeviceSpeechModel::K_MULTILINGUAL, locale),
                "{}",
                locale.tag
            );
            assert_eq!(
                locale.tag == "en-US",
                on_device_speech_model_serves_locale(OnDeviceSpeechModel::K_ENGLISH, locale),
                "{}",
                locale.tag
            );
        }
    }

    /// `RefusesTagsThatNoModelServes`: لغات لا صف لها، وتاغات لا
    /// تُحلَّل — بنفس بيانات الأصل وترتيبها.
    #[test]
    fn refuses_tags_that_no_model_serves() {
        for language in ["zh-CN", "zh-TW", "pl-PL", "nb-NO", "th-TH", "", "not a tag"] {
            assert_eq!(None, resolve(language), "{language}");
        }
    }

    /// مثال هيدر الأصل نفسه: «de-AT» يعطي «de-DE» (ليس في اختبار
    /// الأصل، في تعليق `ResolveOnDeviceSpeechLocale`).
    #[test]
    fn header_example_de_at_resolves_to_de_de() {
        assert_eq!(Some("de-DE"), resolve("de-AT"));
    }

    /// بندا 19/20: `NOTREACHED()` في
    /// `OnDeviceSpeechModelServesLocale` إيقاف فوري لقيمة مصبوبة
    /// لا نموذج لها.
    #[test]
    #[should_panic(expected = "NOTREACHED in local_ai::OnDeviceSpeechModelServesLocale")]
    fn serves_locale_notreached_on_invalid_model() {
        let locale = &get_on_device_speech_locales()[0];
        let _ = on_device_speech_model_serves_locale(OnDeviceSpeechModel(3), locale);
    }
}
