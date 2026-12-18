// Copyright (c) 2022 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! مساعد لغات Brave News — ترجمة وفية إلى Rust من brave-core
//! (MPL 2.0)، commit `94b90e57081f23ad4fed2e803cd5f06a5708a85b`
//! (1.104.1)، الملفات:
//! - `components/brave_news/common/locales_helper.h`
//! - `components/brave_news/common/locales_helper.cc`
//! - اختباراتها: `components/brave_news/common/locales_helper_unittest.cc`
//! - نوعا المدخل فقط من `components/brave_news/common/brave_news.mojom`:
//!   `UserEnabled` وحقلا `Publisher.locales` /
//!   `Publisher.user_enabled_status` (و`LocaleInfo.locale`).
//!
//! الوحدة تجيب ثلاثة أسئلة نقية: كل لغات الناشرين
//! ([`get_publisher_locales`])، وأصغر مجموعة لغات (جشعة) تغطي
//! القنوات والناشرين المشترك فيهم صراحة
//! ([`get_minimal_locales_set`])، وهل لغة/بلد المستخدم ضمن
//! المفعَّلة افتراضيًا على صفحة التبويب الجديد
//! ([`is_user_in_default_enabled_locale`]).
//!
//! ## حدود الربط (موثقة لا مخترعة)
//! - الأصل يقرأ اللغة/البلد الافتراضيين من
//!   `brave_l10n::GetDefaultISOLanguageCodeString()` و
//!   `GetDefaultISOCountryCodeString()` (طبقة l10n/Chromium)؛ هنا
//!   يصلان كمدخلين، ولا يُخترع مصدر لهما.
//! - الأصل يستقبل `Publishers` وهي
//!   `absl::flat_hash_map<std::string, mojom::PublisherPtr>`
//!   (`common/types.h`)؛ المفتاح (معرّف الناشر) لا يقرأه هذا
//!   المنطق أصلًا، فالمدخل هنا شريحة [`Publisher`] تحمل الحقلين
//!   المقروءين فقط. بقية حقول `Publisher` في الـmojom (الاسم،
//!   الروابط، `rank`/`channels` في `LocaleInfo`...) لا يلمسها
//!   هذا المنطق فلا تُنمذج هنا؛ نمذجتها مكانها ترجمة الـmojom
//!   نفسها لاحقًا.
//! - مستهلكو النتيجة في الأصل (`browser/feed_fetcher.cc` لجلب
//!   الخلاصات، `browser/publishers_controller.cc`،
//!   `common/pref_names.cc` لافتراضي pref التفعيل) لم يُترجموا
//!   بعد؛ الخلاصات نفسها تأتي من سيرفرات ليست في السورس
//!   (SPEC-AR.md بند 6) ولا يُخترع لها مقابل هنا.
//!
//! ## أمانة سلوكية مقصودة
//! - الثوابت حرفيًا وبنفس الترتيب، وفحص اللغة قبل فحص
//!   `language_country` كما في `||` الأصلية.
//! - كسر التعادل في الاختيار الجشع: الأصل يعدّ في
//!   `base::flat_map` (مرتبة بالمفتاح) ثم `std::ranges::max_element`
//!   بمقارنة العدد فقط، فيفوز أول أكبر عدد = الأصغر معجميًا بين
//!   المتعادلين. هنا يُفرض ذلك صراحة في المقارنة، فالنتيجة
//!   حتمية رغم أن ترتيب تجوال خريطة الأصل غير محدد.
//! - تكرار نفس اللغة داخل ناشر واحد يُعدّ كل مرة كما في الأصل
//!   (حلقة العدّ لا تُزيل التكرار)، وناشر مفعَّل بلا لغات لا
//!   يُغطّى أبدًا ولا يعلّق الحلقة (لا عدّات = توقف)، كما في الأصل.
//! - `GetPublisherLocales` لا يصفّي بحالة التفعيل؛
//!   `GetMinimalLocalesSet` يعتبر `ENABLED` فقط (لا
//!   `NOT_MODIFIED` ولا `DISABLED`)، وكل لغات القنوات داخلة
//!   دائمًا في النتيجة.
//!
//! ## قرارات الأداء
//! - صفر نسخ سلاسل: كل النتائج `&str` مقترضة من المدخلات؛
//!   الأصل ينسخ `std::string` في مجموعات وخرائط مسطحة.
//!   التخصيص الوحيد `Vec` النتيجة (وعدّادات مؤقتة صغيرة في
//!   كل دورة جشعة)، وفحص العضوية بحث ثنائي على شريحة مرتبة
//!   بدل شجرة/خريطة.
//! - الأصل يبني سلسلة `language_country` بـ`base::StrCat`
//!   (تخصيص) عند كل استدعاء؛ هنا المقارنة تتم على جزأي كل
//!   ثابت دون بناء السلسلة — مكافئة لأن كل ثابت فيه `_` واحدة
//!   بالضبط، فالمساواة مع المركَّب تعني مساواة الجزأين.
//! - لا تبعيات خارجية إطلاقًا.

/// مقابل `mojom::UserEnabled` في `brave_news.mojom`، بنفس
/// الترتيب والقيم الضمنية ونفس الافتراضي (`NOT_MODIFIED` هو
/// افتراضي حقل `Publisher.user_enabled_status` في الـmojom).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum UserEnabled {
    #[default]
    NotModified = 0,
    Enabled = 1,
    Disabled = 2,
}

/// إسقاط مقترض لحقلي `mojom::Publisher` اللذين يقرأهما هذا
/// المنطق فقط: لغات الناشر (`LocaleInfo.locale` لكل عنصر،
/// بترتيبها وتكرارها كما هي) وحالة تفعيل المستخدم.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Publisher<'a> {
    pub locales: &'a [&'a str],
    pub user_enabled_status: UserEnabled,
}

// `kEnabledLanguages` في الأصل (anonymous namespace،
// `MakeFixedFlatSet(sorted_unique, ...)`): لغات يُفعَّل لها
// Brave News افتراضيًا أيًا كان البلد.
const ENABLED_LANGUAGES: &[&str] = &["en", "ja"];

// `kEnabledLocales` في الأصل بنفس البناء: لغات_بلد محددة
// يُفعَّل لها افتراضيًا. التعليق الأصلي: «We can add to this
// list as new locales become available».
const ENABLED_LOCALES: &[&str] = &[
    "de_DE", "es_AR", "es_ES", "es_MX", "fr_FR", "it_IT", "pt_BR",
];

/// مقابل `HasAnyLocale` الأصلية: هل أي لغة للناشر ضمن
/// المجموعة؟ `locales` مرتبة وفريدة (ثابت `flat_set` الأصلي)
/// فالعضوية بحث ثنائي.
fn has_any_locale(locales: &[&str], publisher: &Publisher<'_>) -> bool {
    publisher
        .locales
        .iter()
        .any(|locale| locales.binary_search(locale).is_ok())
}

/// مقابل `GetBestMissingLocale` الأصلية: اللغة الأكثر تكرارًا
/// بين الناشرين غير المغطَّين بعد بالمجموعة، أو `None` إن كان
/// الكل مغطى (أو بلا لغات). الناشر المغطى لا تدخل لغاته العدّ
/// حتى لا تُحرّف الاختيار، وتكرار اللغة داخل الناشر الواحد
/// يُعدّ كل مرة — كما في الأصل حرفيًا.
fn get_best_missing_locale<'a>(
    locales: &[&str],
    subscribed_publishers: &[&Publisher<'a>],
) -> Option<&'a str> {
    // عدّادات مميزة صغيرة؛ الأصل `flat_map<string, uint32_t>`
    // والزيادة تلتف عند الفيض كما `uint32_t` (عيب-17).
    let mut missing_locale_counts: Vec<(&'a str, u32)> = Vec::new();
    for publisher in subscribed_publishers {
        if has_any_locale(locales, publisher) {
            continue;
        }
        for locale in publisher.locales {
            match missing_locale_counts
                .iter_mut()
                .find(|(counted, _)| counted == locale)
            {
                Some((_, count)) => *count = count.wrapping_add(1),
                None => missing_locale_counts.push((locale, 1)),
            }
        }
    }

    // `max_element` على `flat_map` مرتبة بالمفتاح بمقارنة العدد
    // فقط: أكبر عدد، وعند التعادل الأصغر معجميًا (الأول في
    // الترتيب). المقارنة الصريحة هنا تفرض نفس النتيجة مهما
    // كان ترتيب العدّادات.
    let mut best: Option<(&'a str, u32)> = None;
    for (locale, count) in missing_locale_counts {
        let is_better = match best {
            None => true,
            Some((best_locale, best_count)) => {
                count > best_count || (count == best_count && locale < best_locale)
            }
        };
        if is_better {
            best = Some((locale, count));
        }
    }
    best.map(|(locale, _)| locale)
}

/// مقابل `GetPublisherLocales`: كل لغات كل الناشرين، مرتبة
/// وفريدة (نتيجة `base::flat_set<std::string>` في الأصل)،
/// بلا تصفية بحالة التفعيل.
pub fn get_publisher_locales<'a>(publishers: &[Publisher<'a>]) -> Vec<&'a str> {
    let mut result: Vec<&'a str> = Vec::new();
    for publisher in publishers {
        for locale in publisher.locales {
            if let Err(index) = result.binary_search(locale) {
                result.insert(index, locale);
            }
        }
    }
    result
}

/// مقابل `GetMinimalLocalesSet`: محاولة أصغر مجموعة لغات
/// للناشرين والقنوات المشترك فيها، بخوارزمية جشعة تضيف
/// اللغة الأكثر حدوثًا بين غير المغطَّين حتى يُغطّى الكل.
/// ليست مضمونة الأصغر مطلقًا (تعليق الأصل) لكنها كافية
/// لغرضها؛ التعقيد `O(subscribed_publishers * subscribed_locales)`
/// كما وثّقه الأصل.
///
/// كل لغات القنوات جزء من النتيجة دائمًا. الأصل يستقبلها
/// `flat_set` (مرتبة وفريدة بالبناء)؛ هنا تُطبَّع الشريحة
/// إلى مرتبة فريدة أولًا لتثبيت نفس الثابت. النتيجة مرتبة
/// وفريدة كـ`flat_set` الأصلية.
pub fn get_minimal_locales_set<'a>(
    channel_locales: &[&'a str],
    publishers: &[Publisher<'a>],
) -> Vec<&'a str> {
    let mut locales: Vec<&'a str> = channel_locales.to_vec();
    locales.sort_unstable();
    locales.dedup();

    // المشترك فيهم صراحة فقط: تعليق الأصل أن هذه الواجهة
    // لواجهة News V2 فلا حاجة لخاصية `enabled` القديمة،
    // والمفعَّلون عبر قناة تغطيهم لغات القنوات أصلًا.
    let subscribed_publishers: Vec<&Publisher<'a>> = publishers
        .iter()
        .filter(|publisher| publisher.user_enabled_status == UserEnabled::Enabled)
        .collect();

    // طالما بقي ناشرون لن يدخلوا الخلاصة، أضف لغة وأعد
    // حساب الناقص — نفس حلقة الأصل وشرط توقفها.
    while let Some(best_missing_locale) = get_best_missing_locale(&locales, &subscribed_publishers)
    {
        if let Err(index) = locales.binary_search(&best_missing_locale) {
            locales.insert(index, best_missing_locale);
        }
    }

    locales
}

/// مقابل `IsUserInDefaultEnabledLocale`: هل يُعرض Brave News
/// افتراضيًا على صفحة التبويب الجديد للغة/بلد المستخدم؟
/// المدخلان هما ما يقرأه الأصل من
/// `brave_l10n::GetDefaultISOLanguageCodeString()` و
/// `GetDefaultISOCountryCodeString()` (حد ربط، انظر توثيق
/// الوحدة). فحص اللغة أولًا ثم `language_country`، والمقارنة
/// حساسة لحالة الأحرف، كما في الأصل.
pub fn is_user_in_default_enabled_locale(language_code: &str, country_code: &str) -> bool {
    is_user_in_default_enabled_locale_with(language_code, || country_code)
}

/// نفس القرار لكن البلد يُجلب كسولًا: الأصل لا يستدعي
/// `GetDefaultISOCountryCodeString()` إلا إذا فشل فحص اللغة
/// (قصر دائرة `||`، عيب-17)، فمن يربط l10n يمرّر الجلب هنا
/// ولا يُستدعى للغتين المفعَّلتين دائمًا.
pub fn is_user_in_default_enabled_locale_with<'a>(
    language_code: &str,
    country_code: impl FnOnce() -> &'a str,
) -> bool {
    if ENABLED_LANGUAGES.contains(&language_code) {
        return true;
    }
    let country_code = country_code();
    ENABLED_LOCALES.iter().any(|enabled_locale| {
        // مكافئ لمقارنة الثابت بسلسلة `language_country`
        // المركَّبة دون بنائها (انظر قرارات الأداء أعلاه).
        match enabled_locale.split_once('_') {
            Some((language, country)) => language == language_code && country == country_code,
            None => false,
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    // مقابل `MakePublishers` في الاختبار الأصلي: كل ناشر
    // `ENABLED`، والمعرّفات التسلسلية هناك ("1"، "2"، ...)
    // مفاتيح خريطة لا يقرأها المنطق، فهنا الترتيب نفسه
    // بالفهرس (المعدَّل هناك "2"/"4" هو فهرس 1/3 هنا).
    fn make_publishers<'a>(publisher_locales: &[&'a [&'a str]]) -> Vec<Publisher<'a>> {
        publisher_locales
            .iter()
            .map(|locales| Publisher {
                locales,
                user_enabled_status: UserEnabled::Enabled,
            })
            .collect()
    }

    // --- انعكاس اختبارات الأصل الثمانية
    // (locales_helper_unittest.cc) بنفس البيانات والتأكيدات ---

    #[test]
    fn no_duplicates_in_all_locales() {
        let publishers = make_publishers(&[
            &["en_US", "es_MX"],
            &["es_MX", "ja_JP"],
            &["ja_JP", "en_US"],
        ]);
        let locales = get_publisher_locales(&publishers);
        assert_eq!(3, locales.len());
        assert!(locales.contains(&"en_US"));
        assert!(locales.contains(&"es_MX"));
        assert!(locales.contains(&"ja_JP"));
    }

    // تعليق الأصل: حتى بلا ناشرين مشتركين، نجلب خلاصات كل
    // لغات القنوات.
    #[test]
    fn get_minimal_locales_set_uses_channel_locales() {
        let locales = get_minimal_locales_set(&["en_US", "ja_JP"], &[]);
        assert_eq!(2, locales.len());
        assert!(locales.contains(&"en_US"));
        assert!(locales.contains(&"ja_JP"));
    }

    #[test]
    fn locale_is_not_included_if_channel_locales_include_publisher() {
        let publishers = make_publishers(&[
            &["en_US", "en_UK", "en_NZ"],
            &["en_US", "en_AU", "en_NZ", "en_UK"],
        ]);
        let locales = get_minimal_locales_set(&["en_NZ"], &publishers);
        assert_eq!(1, locales.len());
        assert!(locales.contains(&"en_NZ"));
    }

    #[test]
    fn all_regions_are_covered() {
        let publishers = make_publishers(&[&["en_US"], &["en_UK"], &["en_AU"], &["en_NZ"]]);
        let locales = get_minimal_locales_set(&[], &publishers);
        assert_eq!(4, locales.len());
        assert!(locales.contains(&"en_NZ"));
        assert!(locales.contains(&"en_AU"));
        assert!(locales.contains(&"en_UK"));
        assert!(locales.contains(&"en_US"));
    }

    #[test]
    fn most_common_publisher_is_picked_first_single_group() {
        let publishers = make_publishers(&[
            &["en_AU", "en_NZ", "en_US", "en_UK"],
            &["en_AU", "en_NZ", "en_UK"],
            &["en_AU", "en_NZ"],
            &["en_NZ"],
        ]);
        let locales = get_minimal_locales_set(&[], &publishers);
        assert_eq!(1, locales.len());
        assert!(locales.contains(&"en_NZ"));
    }

    #[test]
    fn most_common_publisher_is_picked_first() {
        let publishers = make_publishers(&[
            &["en_AU", "en_NZ", "en_US", "en_UK"],
            &["en_AU", "en_NZ", "en_UK"],
            &["en_AU", "en_NZ"],
            &["en_NZ"],
            &["es_ES", "es_MX", "es_AR"],
            &["es_MX", "es_AR"],
            &["es_AR"],
            &["pt_PT", "pt_BR"],
            &["pt_PT"],
            &["ja_JP"],
        ]);
        let locales = get_minimal_locales_set(&[], &publishers);
        assert_eq!(4, locales.len());
        assert!(locales.contains(&"en_NZ"));
        assert!(locales.contains(&"es_AR"));
        assert!(locales.contains(&"pt_PT"));
        assert!(locales.contains(&"ja_JP"));
    }

    #[test]
    fn only_enabled_publishers_are_considered() {
        let mut publishers = make_publishers(&[&["en_NZ"], &["en_AU"], &["en_UK"], &["en_US"]]);
        // الأصل: publishers["2"] معطَّل و["4"] غير معدَّل.
        publishers[1].user_enabled_status = UserEnabled::Disabled;
        publishers[3].user_enabled_status = UserEnabled::NotModified;

        let locales = get_minimal_locales_set(&[], &publishers);
        assert_eq!(2, locales.len());
        assert!(locales.contains(&"en_NZ"));
        assert!(locales.contains(&"en_UK"));
    }

    #[test]
    fn non_enabled_publishers_dont_affect_inclusions() {
        let mut publishers =
            make_publishers(&[&["en_NZ"], &["en_US"], &["en_US"], &["en_US", "en_NZ"]]);
        publishers[1].user_enabled_status = UserEnabled::Disabled;
        publishers[2].user_enabled_status = UserEnabled::NotModified;

        let locales = get_minimal_locales_set(&[], &publishers);
        assert_eq!(1, locales.len());
        assert!(locales.contains(&"en_NZ"));
    }

    // --- اختبارات حدود من السلوك المقروء (لا مقابل أصلي لها:
    // الأصل لا يختبر IsUserInDefaultEnabledLocale ولا كسر
    // التعادل ولا الحالات الفارغة) ---

    #[test]
    fn enabled_constants_are_literal_and_sorted_unique() {
        // `sorted_unique` في بناء الأصل يفترض هذا الترتيب.
        assert_eq!(ENABLED_LANGUAGES, ["en", "ja"]);
        assert_eq!(
            ENABLED_LOCALES,
            ["de_DE", "es_AR", "es_ES", "es_MX", "fr_FR", "it_IT", "pt_BR"]
        );
    }

    #[test]
    fn default_enabled_locale_by_language_any_country() {
        assert!(is_user_in_default_enabled_locale("en", "US"));
        assert!(is_user_in_default_enabled_locale("en", "EG"));
        assert!(is_user_in_default_enabled_locale("en", ""));
        assert!(is_user_in_default_enabled_locale("ja", "JP"));
        assert!(is_user_in_default_enabled_locale("ja", "US"));
    }

    #[test]
    fn default_enabled_locale_by_language_country_pair() {
        for (language, country) in [
            ("de", "DE"),
            ("es", "AR"),
            ("es", "ES"),
            ("es", "MX"),
            ("fr", "FR"),
            ("it", "IT"),
            ("pt", "BR"),
        ] {
            assert!(
                is_user_in_default_enabled_locale(language, country),
                "{language}_{country}"
            );
        }
    }

    #[test]
    fn default_enabled_locale_rejects_unlisted_and_case_variants() {
        // لغة مدرجة ببلد غير مدرج، وبلد مدرج بلغة غير مدرجة.
        assert!(!is_user_in_default_enabled_locale("de", "AT"));
        assert!(!is_user_in_default_enabled_locale("es", "PT"));
        assert!(!is_user_in_default_enabled_locale("pt", "PT"));
        assert!(!is_user_in_default_enabled_locale("ar", "EG"));
        assert!(!is_user_in_default_enabled_locale("fr", "CA"));
        // حساسية حالة الأحرف كما في مقارنة السلاسل الأصلية.
        assert!(!is_user_in_default_enabled_locale("EN", "US"));
        assert!(!is_user_in_default_enabled_locale("de", "de"));
        // فارغ أو مركَّب مسبقًا لا يطابق أي ثابت.
        assert!(!is_user_in_default_enabled_locale("", ""));
        assert!(!is_user_in_default_enabled_locale("de_DE", ""));
        assert!(!is_user_in_default_enabled_locale("de", "DE_extra"));
    }

    #[test]
    fn tie_break_picks_lexicographically_smallest_locale() {
        // عدّان متساويان (1 و1): flat_map مرتبة + max_element
        // في الأصل يختاران الأصغر معجميًا أولًا، فتغطي
        // en_AU الناشرين معًا ولا تدخل en_NZ.
        let publishers = make_publishers(&[&["en_NZ", "en_AU"], &["en_AU", "en_NZ"]]);
        assert_eq!(get_minimal_locales_set(&[], &publishers), ["en_AU"]);
    }

    #[test]
    fn duplicate_locale_within_publisher_counts_each_time() {
        // en_NZ مكررة أربع مرات داخل ناشر واحد تُعدّ كل مرة:
        // عدّها 4 يتفوق على en_AU بعدّ 3، فيُختار en_NZ أولًا
        // (يغطي ناشره وحده) ثم en_AU للباقين.
        let publishers = make_publishers(&[
            &["en_NZ", "en_NZ", "en_NZ", "en_NZ", "en_AU"],
            &["en_AU", "es_ES"],
            &["en_AU", "ja_JP"],
        ]);
        assert_eq!(
            get_minimal_locales_set(&[], &publishers),
            ["en_AU", "en_NZ"]
        );
        // وبلا التكرار الداخلي كان en_AU (3 مقابل 1) يُختار
        // أولًا ويغطي الكل وحده — فالفرق من العدّ المكرر فقط.
        let publishers = make_publishers(&[
            &["en_NZ", "en_AU"],
            &["en_AU", "es_ES"],
            &["en_AU", "ja_JP"],
        ]);
        assert_eq!(get_minimal_locales_set(&[], &publishers), ["en_AU"]);
    }

    #[test]
    fn enabled_publisher_without_locales_never_blocks_or_adds() {
        let publishers = make_publishers(&[&[], &["en_US"]]);
        assert_eq!(get_minimal_locales_set(&[], &publishers), ["en_US"]);
        let publishers = make_publishers(&[&[]]);
        assert!(get_minimal_locales_set(&[], &publishers).is_empty());
    }

    #[test]
    fn empty_inputs_and_channel_normalization() {
        assert!(get_publisher_locales(&[]).is_empty());
        assert!(get_minimal_locales_set(&[], &[]).is_empty());
        // مدخل القنوات flat_set في الأصل: مرتب فريد بالبناء؛
        // التطبيع هنا يثبّت نفس الثابت لأي شريحة.
        assert_eq!(
            get_minimal_locales_set(&["ja_JP", "en_US", "ja_JP"], &[]),
            ["en_US", "ja_JP"]
        );
    }

    #[test]
    fn publisher_locales_ignore_enabled_status_and_sort() {
        let mut publishers = make_publishers(&[&["ja_JP"], &["en_US", "ja_JP"]]);
        publishers[0].user_enabled_status = UserEnabled::Disabled;
        publishers[1].user_enabled_status = UserEnabled::NotModified;
        assert_eq!(get_publisher_locales(&publishers), ["en_US", "ja_JP"]);
    }

    #[test]
    fn user_enabled_values_and_default_match_mojom() {
        assert_eq!(UserEnabled::NotModified as i32, 0);
        assert_eq!(UserEnabled::Enabled as i32, 1);
        assert_eq!(UserEnabled::Disabled as i32, 2);
        assert_eq!(UserEnabled::default(), UserEnabled::NotModified);
    }

    #[test]
    fn country_is_fetched_only_after_language_check_fails() {
        // عيب-17: قصر دائرة || في الأصل.
        let mut fetched = false;
        assert!(is_user_in_default_enabled_locale_with("en", || {
            fetched = true;
            "US"
        }));
        assert!(!fetched);
        assert!(is_user_in_default_enabled_locale_with("de", || {
            fetched = true;
            "DE"
        }));
        assert!(fetched);
    }
}
