/* Copyright (c) 2019 The Brave Authors. All rights reserved.
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this file,
 * You can obtain one at http://mozilla.org/MPL/2.0/. */

//! محركات البحث المسبقة الخاصة بـBrave — ترجمة حرفية إلى
//! Rust من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفات بترتيب الأصل وقيمها وفروعها حرفيًا:
//! - `components/search_engines/brave_prepopulated_engines.h`
//! - `components/search_engines/brave_prepopulated_engines.cc`
//! - انعكاس جزئي موثق لـ`brave_prepopulated_engines_unittest.cc`
//!   (حقوق 2022): قيم الروابط و`fr` وفراغ
//!   `regulatory_extensions`؛ بقية الاختبار (خدمة
//!   `TemplateURLPrepopulateData` الإقليمية واستبدال
//!   مصطلحات البحث) حدود Chromium أدناه.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `PrepopulatedEngine` و`RegulatoryExtension` (Chromium
//!   `third_party/search_engines_data/.../prepopulated_engines.h`،
//!   ليست في اللقطة): الحقول وترتيبها من مهيئات
//!   `MakeBravePrepopulatedEngine` و`ModifyEngineParams`
//!   في الأصل نفسه؛ أنواع `search_intent_params` و
//!   `alternate_urls` و`RegulatoryExtension` رمزية معتمة
//!   ([`RegulatoryExtension::opaque`]) بلا تنفيذ مخترع.
//!   في مهيئ `Make...` يأتي بعد `id` مباشرة `{}` معلّقًا
//!   `/*regulatory_extensions=*/`، لكن ترتيب الحقول في
//!   مهيئ `ModifyEngineParams` (id ثم `migrate_to_id` ثم
//!   `send_x_geo_header` ثم `regulatory_extensions`) يجعل
//!   `{}` موضعيًا قيمة `migrate_to_id` المهيأة صفريًا،
//!   والحقلين بعده بقيمتيهما الافتراضيتين في البنية؛
//!   المحفوظ هنا `migrate_to_id = Some(0)` وregulatory
//!   فارغة، وافتراضي `send_x_geo_header` وحده غير محدد
//!   في اللقطة (`None`) حتى حد الربط.
//! - `SearchEngineType` (Chromium
//!   `components/search_engines/search_engine_type.h`):
//!   القيم المستعملة في هذا الملف رمزية بأسماء الأصل
//!   ([`SearchEngineType`]) وقيمها الرقمية عند حد الربط؛
//!   الأنواع الموروثة من محركات Chromium تمر كما هي.
//! - محركات Chromium الأساسية التي يعدّلها الأصل
//!   (`ecosia` و`startpage` و`yandex_com` و`bing` و
//!   `yahoo_jp` و`google` و`naver` و`daum`) بياناتها في
//!   Chromium خارج اللقطة: دوال التعديل هنا تأخذ المحرك
//!   الأساس مدخلًا وتطبق تعديلات الأصل حرفيًا، ولا تُخترع
//!   بيانات الأساس. `kBraveEngines` محفوظة أزواج
//!   (معرّف، رمز المحرك) بترتيب الأصل لأن مؤشراتها إلى
//!   ثوابت Chromium/Brave عند حد الربط.
//! - شروط المنصة وقت الترجمة (`IS_ANDROID`/`IS_IOS`)
//!   ممثلة بمدخل [`EnginePlatform`] و`is_android` حتى
//!   تُختبر الفروع على أي مضيف؛ لاحظ أن وجود
//!   `PREPOPULATED_ENGINE_ID_DUCKDUCKGO_LITE` على Android
//!   وحده يزيح قيم كل المعرّفات بعده بمقدار واحد كما في
//!   الأصل، و[`BravePrepopulatedEngineId::value`] يحفظ
//!   ذلك حرفيًا.
//! - الاسم والكلمة المفتاحية `char16_t` في الأصل؛ هنا
//!   `String` بقيمتهما الحرفية والتحويل UTF-16 عند حد
//!   الربط. `base_builtin_resource_id` سلسلة رمز المورد
//!   كما في الأصل حرفيًا.
//! - ثوابت نطاقات محركات البحث (ومنها بحث Brave، خدمة
//!   بسيرفر ليست في السورس) باقية حرفيًا؛ الخدمة تحتاج
//!   مقابلًا عندنا ولا تُخترع هنا.

// ****************************************************************************
// IMPORTANT! Make sure to bump the value of kBraveCurrentDataVersion in
// here if you add, remove, or make changes to the engines in here or
// brave_prepopulated_engines.cc or to mappings in
// chromium_src/components/regional_capabilities/regional_capabilities_utils.cc.
// ****************************************************************************

// The version is important to increment because Chromium will cache the list
// of search engines that are shown. When the version is incremented, Chromium
// will conditionally merge changes from the new version of the list.
//
// For more info, see:
// ComputeMergeEnginesRequirements in components/search_engines/util.cc;

/// يقابل `kBraveCurrentDataVersion`.
pub const K_BRAVE_CURRENT_DATA_VERSION: i32 = 35;

// DO NOT CHANGE THIS ONE. Used for backfilling kBraveDefaultSearchVersion.
/// يقابل `kBraveFirstTrackedDataVersion`.
pub const K_BRAVE_FIRST_TRACKED_DATA_VERSION: i32 = 6;

/// المنصة بقدر ما تميزها شروط هذا الملف: Android وiOS
/// وغيرهما.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EnginePlatform {
    /// `BUILDFLAG(IS_ANDROID)`.
    Android,
    /// `BUILDFLAG(IS_IOS)`.
    Ios,
    /// غيرهما.
    Other,
}

impl EnginePlatform {
    /// `BUILDFLAG(IS_ANDROID)`.
    pub const fn is_android(self) -> bool {
        matches!(self, EnginePlatform::Android)
    }
    /// `BUILDFLAG(IS_IOS)`.
    pub const fn is_ios(self) -> bool {
        matches!(self, EnginePlatform::Ios)
    }
}

// See comments on prepopulated engines ids in
// components/search_engines/prepopulated_engines_schema.json above the
// definition of the id field and in
// third_party/search_engines_data/resources/definitions/prepopulated_engines.json
// at the top of the file. Currently taken ids range under 120, but we'd want to
// leave room for additions by Chromium, so starting our ids from 500. If
// Chromium adds one of these engines to their list with a different id we need
// to either patch theirs out or use ModifyEngineParams function to match our
// previous definition (likely including the engine id).
/// يقابل `enum BravePrepopulatedEngineID : unsigned int`
/// بترتيب الأصل؛ القيم الرقمية في
/// [`BravePrepopulatedEngineId::value`] لأن وجود
/// `DUCKDUCKGO_LITE` على Android وحده يزيح ما بعده.
/// التعليقات التاريخية على المعرّفات (No longer in
/// defaults وغيرها بتواريخها) في ملف الأصل، والرموز هنا
/// حرفيًا عبر [`BravePrepopulatedEngineId::symbol`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum BravePrepopulatedEngineId {
    /// `PREPOPULATED_ENGINE_ID_INVALID`
    PrepopulatedEngineIdInvalid,
    /// `PREPOPULATED_ENGINE_ID_GOOGLE`
    PrepopulatedEngineIdGoogle,
    /// `PREPOPULATED_ENGINE_ID_YAHOO_JP`
    PrepopulatedEngineIdYahooJp,
    /// `PREPOPULATED_ENGINE_ID_BING`
    PrepopulatedEngineIdBing,
    /// `PREPOPULATED_ENGINE_ID_YANDEX`
    PrepopulatedEngineIdYandex,
    /// `PREPOPULATED_ENGINE_ID_NAVER`
    PrepopulatedEngineIdNaver,
    /// `PREPOPULATED_ENGINE_ID_DAUM`
    PrepopulatedEngineIdDaum,
    /// `PREPOPULATED_ENGINE_ID_ECOSIA`
    PrepopulatedEngineIdEcosia,
    /// `BRAVE_PREPOPULATED_ENGINES_START`
    BravePrepopulatedEnginesStart,
    /// `PREPOPULATED_ENGINE_ID_AMAZON`
    PrepopulatedEngineIdAmazon,
    /// `PREPOPULATED_ENGINE_ID_DUCKDUCKGO`
    PrepopulatedEngineIdDuckduckgo,
    /// `PREPOPULATED_ENGINE_ID_DUCKDUCKGO_LITE`
    PrepopulatedEngineIdDuckduckgoLite,
    /// `PREPOPULATED_ENGINE_ID_FINDX`
    PrepopulatedEngineIdFindx,
    /// `PREPOPULATED_ENGINE_ID_GITHUB`
    PrepopulatedEngineIdGithub,
    /// `PREPOPULATED_ENGINE_ID_INFOGALACTIC`
    PrepopulatedEngineIdInfogalactic,
    /// `PREPOPULATED_ENGINE_ID_MDNWEBDOCS`
    PrepopulatedEngineIdMdnwebdocs,
    /// `PREPOPULATED_ENGINE_ID_QWANT`
    PrepopulatedEngineIdQwant,
    /// `PREPOPULATED_ENGINE_ID_SEARX`
    PrepopulatedEngineIdSearx,
    /// `PREPOPULATED_ENGINE_ID_SEMANTICSCHOLAR`
    PrepopulatedEngineIdSemanticscholar,
    /// `PREPOPULATED_ENGINE_ID_STACKOVERFLOW`
    PrepopulatedEngineIdStackoverflow,
    /// `PREPOPULATED_ENGINE_ID_STARTPAGE`
    PrepopulatedEngineIdStartpage,
    /// `PREPOPULATED_ENGINE_ID_TWITTER`
    PrepopulatedEngineIdTwitter,
    /// `PREPOPULATED_ENGINE_ID_WIKIPEDIA`
    PrepopulatedEngineIdWikipedia,
    /// `PREPOPULATED_ENGINE_ID_WOLFRAMALPHA`
    PrepopulatedEngineIdWolframalpha,
    /// `PREPOPULATED_ENGINE_ID_YOUTUBE`
    PrepopulatedEngineIdYoutube,
    /// `PREPOPULATED_ENGINE_ID_DUCKDUCKGO_DE`
    PrepopulatedEngineIdDuckduckgoDe,
    /// `PREPOPULATED_ENGINE_ID_DUCKDUCKGO_AU_NZ_IE`
    PrepopulatedEngineIdDuckduckgoAuNzIe,
    /// `PREPOPULATED_ENGINE_ID_YAHOO`
    PrepopulatedEngineIdYahoo,
    /// `PREPOPULATED_ENGINE_ID_YAHOO_AR`
    PrepopulatedEngineIdYahooAr,
    /// `PREPOPULATED_ENGINE_ID_YAHOO_AT`
    PrepopulatedEngineIdYahooAt,
    /// `PREPOPULATED_ENGINE_ID_YAHOO_AU`
    PrepopulatedEngineIdYahooAu,
    /// `PREPOPULATED_ENGINE_ID_YAHOO_BR`
    PrepopulatedEngineIdYahooBr,
    /// `PREPOPULATED_ENGINE_ID_YAHOO_CA`
    PrepopulatedEngineIdYahooCa,
    /// `PREPOPULATED_ENGINE_ID_YAHOO_CH`
    PrepopulatedEngineIdYahooCh,
    /// `PREPOPULATED_ENGINE_ID_YAHOO_CL`
    PrepopulatedEngineIdYahooCl,
    /// `PREPOPULATED_ENGINE_ID_YAHOO_CO`
    PrepopulatedEngineIdYahooCo,
    /// `PREPOPULATED_ENGINE_ID_YAHOO_DE`
    PrepopulatedEngineIdYahooDe,
    /// `PREPOPULATED_ENGINE_ID_YAHOO_DK`
    PrepopulatedEngineIdYahooDk,
    /// `PREPOPULATED_ENGINE_ID_YAHOO_ES`
    PrepopulatedEngineIdYahooEs,
    /// `PREPOPULATED_ENGINE_ID_YAHOO_FI`
    PrepopulatedEngineIdYahooFi,
    /// `PREPOPULATED_ENGINE_ID_YAHOO_FR`
    PrepopulatedEngineIdYahooFr,
    /// `PREPOPULATED_ENGINE_ID_YAHOO_HK`
    PrepopulatedEngineIdYahooHk,
    /// `PREPOPULATED_ENGINE_ID_YAHOO_ID`
    PrepopulatedEngineIdYahooId,
    /// `PREPOPULATED_ENGINE_ID_YAHOO_IE`
    PrepopulatedEngineIdYahooIe,
    /// `PREPOPULATED_ENGINE_ID_YAHOO_IN`
    PrepopulatedEngineIdYahooIn,
    /// `PREPOPULATED_ENGINE_ID_YAHOO_IT`
    PrepopulatedEngineIdYahooIt,
    /// `PREPOPULATED_ENGINE_ID_YAHOO_MX`
    PrepopulatedEngineIdYahooMx,
    /// `PREPOPULATED_ENGINE_ID_YAHOO_MY`
    PrepopulatedEngineIdYahooMy,
    /// `PREPOPULATED_ENGINE_ID_YAHOO_NL`
    PrepopulatedEngineIdYahooNl,
    /// `PREPOPULATED_ENGINE_ID_YAHOO_NO`
    PrepopulatedEngineIdYahooNo,
    /// `PREPOPULATED_ENGINE_ID_YAHOO_NZ`
    PrepopulatedEngineIdYahooNz,
    /// `PREPOPULATED_ENGINE_ID_YAHOO_PE`
    PrepopulatedEngineIdYahooPe,
    /// `PREPOPULATED_ENGINE_ID_YAHOO_PH`
    PrepopulatedEngineIdYahooPh,
    /// `PREPOPULATED_ENGINE_ID_YAHOO_SE`
    PrepopulatedEngineIdYahooSe,
    /// `PREPOPULATED_ENGINE_ID_YAHOO_SG`
    PrepopulatedEngineIdYahooSg,
    /// `PREPOPULATED_ENGINE_ID_YAHOO_TH`
    PrepopulatedEngineIdYahooTh,
    /// `PREPOPULATED_ENGINE_ID_YAHOO_TW`
    PrepopulatedEngineIdYahooTw,
    /// `PREPOPULATED_ENGINE_ID_YAHOO_UK`
    PrepopulatedEngineIdYahooUk,
    /// `PREPOPULATED_ENGINE_ID_YAHOO_VE`
    PrepopulatedEngineIdYahooVe,
    /// `PREPOPULATED_ENGINE_ID_YAHOO_VN`
    PrepopulatedEngineIdYahooVn,
    /// `PREPOPULATED_ENGINE_ID_BRAVE`
    PrepopulatedEngineIdBrave,
    /// `PREPOPULATED_ENGINE_ID_BRAVE_TOR`
    PrepopulatedEngineIdBraveTor,
}

impl BravePrepopulatedEngineId {
    /// رمز الأصل حرفيًا.
    pub const fn symbol(self) -> &'static str {
        match self {
            Self::PrepopulatedEngineIdInvalid => "PREPOPULATED_ENGINE_ID_INVALID",
            Self::PrepopulatedEngineIdGoogle => "PREPOPULATED_ENGINE_ID_GOOGLE",
            Self::PrepopulatedEngineIdYahooJp => "PREPOPULATED_ENGINE_ID_YAHOO_JP",
            Self::PrepopulatedEngineIdBing => "PREPOPULATED_ENGINE_ID_BING",
            Self::PrepopulatedEngineIdYandex => "PREPOPULATED_ENGINE_ID_YANDEX",
            Self::PrepopulatedEngineIdNaver => "PREPOPULATED_ENGINE_ID_NAVER",
            Self::PrepopulatedEngineIdDaum => "PREPOPULATED_ENGINE_ID_DAUM",
            Self::PrepopulatedEngineIdEcosia => "PREPOPULATED_ENGINE_ID_ECOSIA",
            Self::BravePrepopulatedEnginesStart => "BRAVE_PREPOPULATED_ENGINES_START",
            Self::PrepopulatedEngineIdAmazon => "PREPOPULATED_ENGINE_ID_AMAZON",
            Self::PrepopulatedEngineIdDuckduckgo => "PREPOPULATED_ENGINE_ID_DUCKDUCKGO",
            Self::PrepopulatedEngineIdDuckduckgoLite => "PREPOPULATED_ENGINE_ID_DUCKDUCKGO_LITE",
            Self::PrepopulatedEngineIdFindx => "PREPOPULATED_ENGINE_ID_FINDX",
            Self::PrepopulatedEngineIdGithub => "PREPOPULATED_ENGINE_ID_GITHUB",
            Self::PrepopulatedEngineIdInfogalactic => "PREPOPULATED_ENGINE_ID_INFOGALACTIC",
            Self::PrepopulatedEngineIdMdnwebdocs => "PREPOPULATED_ENGINE_ID_MDNWEBDOCS",
            Self::PrepopulatedEngineIdQwant => "PREPOPULATED_ENGINE_ID_QWANT",
            Self::PrepopulatedEngineIdSearx => "PREPOPULATED_ENGINE_ID_SEARX",
            Self::PrepopulatedEngineIdSemanticscholar => "PREPOPULATED_ENGINE_ID_SEMANTICSCHOLAR",
            Self::PrepopulatedEngineIdStackoverflow => "PREPOPULATED_ENGINE_ID_STACKOVERFLOW",
            Self::PrepopulatedEngineIdStartpage => "PREPOPULATED_ENGINE_ID_STARTPAGE",
            Self::PrepopulatedEngineIdTwitter => "PREPOPULATED_ENGINE_ID_TWITTER",
            Self::PrepopulatedEngineIdWikipedia => "PREPOPULATED_ENGINE_ID_WIKIPEDIA",
            Self::PrepopulatedEngineIdWolframalpha => "PREPOPULATED_ENGINE_ID_WOLFRAMALPHA",
            Self::PrepopulatedEngineIdYoutube => "PREPOPULATED_ENGINE_ID_YOUTUBE",
            Self::PrepopulatedEngineIdDuckduckgoDe => "PREPOPULATED_ENGINE_ID_DUCKDUCKGO_DE",
            Self::PrepopulatedEngineIdDuckduckgoAuNzIe => {
                "PREPOPULATED_ENGINE_ID_DUCKDUCKGO_AU_NZ_IE"
            }
            Self::PrepopulatedEngineIdYahoo => "PREPOPULATED_ENGINE_ID_YAHOO",
            Self::PrepopulatedEngineIdYahooAr => "PREPOPULATED_ENGINE_ID_YAHOO_AR",
            Self::PrepopulatedEngineIdYahooAt => "PREPOPULATED_ENGINE_ID_YAHOO_AT",
            Self::PrepopulatedEngineIdYahooAu => "PREPOPULATED_ENGINE_ID_YAHOO_AU",
            Self::PrepopulatedEngineIdYahooBr => "PREPOPULATED_ENGINE_ID_YAHOO_BR",
            Self::PrepopulatedEngineIdYahooCa => "PREPOPULATED_ENGINE_ID_YAHOO_CA",
            Self::PrepopulatedEngineIdYahooCh => "PREPOPULATED_ENGINE_ID_YAHOO_CH",
            Self::PrepopulatedEngineIdYahooCl => "PREPOPULATED_ENGINE_ID_YAHOO_CL",
            Self::PrepopulatedEngineIdYahooCo => "PREPOPULATED_ENGINE_ID_YAHOO_CO",
            Self::PrepopulatedEngineIdYahooDe => "PREPOPULATED_ENGINE_ID_YAHOO_DE",
            Self::PrepopulatedEngineIdYahooDk => "PREPOPULATED_ENGINE_ID_YAHOO_DK",
            Self::PrepopulatedEngineIdYahooEs => "PREPOPULATED_ENGINE_ID_YAHOO_ES",
            Self::PrepopulatedEngineIdYahooFi => "PREPOPULATED_ENGINE_ID_YAHOO_FI",
            Self::PrepopulatedEngineIdYahooFr => "PREPOPULATED_ENGINE_ID_YAHOO_FR",
            Self::PrepopulatedEngineIdYahooHk => "PREPOPULATED_ENGINE_ID_YAHOO_HK",
            Self::PrepopulatedEngineIdYahooId => "PREPOPULATED_ENGINE_ID_YAHOO_ID",
            Self::PrepopulatedEngineIdYahooIe => "PREPOPULATED_ENGINE_ID_YAHOO_IE",
            Self::PrepopulatedEngineIdYahooIn => "PREPOPULATED_ENGINE_ID_YAHOO_IN",
            Self::PrepopulatedEngineIdYahooIt => "PREPOPULATED_ENGINE_ID_YAHOO_IT",
            Self::PrepopulatedEngineIdYahooMx => "PREPOPULATED_ENGINE_ID_YAHOO_MX",
            Self::PrepopulatedEngineIdYahooMy => "PREPOPULATED_ENGINE_ID_YAHOO_MY",
            Self::PrepopulatedEngineIdYahooNl => "PREPOPULATED_ENGINE_ID_YAHOO_NL",
            Self::PrepopulatedEngineIdYahooNo => "PREPOPULATED_ENGINE_ID_YAHOO_NO",
            Self::PrepopulatedEngineIdYahooNz => "PREPOPULATED_ENGINE_ID_YAHOO_NZ",
            Self::PrepopulatedEngineIdYahooPe => "PREPOPULATED_ENGINE_ID_YAHOO_PE",
            Self::PrepopulatedEngineIdYahooPh => "PREPOPULATED_ENGINE_ID_YAHOO_PH",
            Self::PrepopulatedEngineIdYahooSe => "PREPOPULATED_ENGINE_ID_YAHOO_SE",
            Self::PrepopulatedEngineIdYahooSg => "PREPOPULATED_ENGINE_ID_YAHOO_SG",
            Self::PrepopulatedEngineIdYahooTh => "PREPOPULATED_ENGINE_ID_YAHOO_TH",
            Self::PrepopulatedEngineIdYahooTw => "PREPOPULATED_ENGINE_ID_YAHOO_TW",
            Self::PrepopulatedEngineIdYahooUk => "PREPOPULATED_ENGINE_ID_YAHOO_UK",
            Self::PrepopulatedEngineIdYahooVe => "PREPOPULATED_ENGINE_ID_YAHOO_VE",
            Self::PrepopulatedEngineIdYahooVn => "PREPOPULATED_ENGINE_ID_YAHOO_VN",
            Self::PrepopulatedEngineIdBrave => "PREPOPULATED_ENGINE_ID_BRAVE",
            Self::PrepopulatedEngineIdBraveTor => "PREPOPULATED_ENGINE_ID_BRAVE_TOR",
        }
    }

    /// القيمة الرقمية كما يحسبها تعداد C++ في الأصل:
    /// قيم صريحة (0، 1، 2، 3، 15، 67، 68، 101، 500،
    /// 500) ثم تتابع +1، و`DUCKDUCKGO_LITE` موجود على
    /// Android فقط فيزيح كل ما بعده بمقدار واحد؛ خارجه
    /// لا وجود للمعرّف في الأصل فيرجع `None` لا قيمة
    /// مخترعة.
    pub const fn value(self, is_android: bool) -> Option<u32> {
        if matches!(self, Self::PrepopulatedEngineIdDuckduckgoLite) && !is_android {
            // `PREPOPULATED_ENGINE_ID_DUCKDUCKGO_LITE` معرف
            // تحت `#if BUILDFLAG(IS_ANDROID)` وحده
            // (brave_prepopulated_engines.h:63-65).
            None
        } else {
            Some(self.value_present(is_android))
        }
    }

    /// قيمة المعرّف الثابتة غير الاختيارية لمنصة موجود
    /// عليها (بند 20): المعرّفات ثوابت تعداد وقت ترجمة
    /// في الأصل (brave_prepopulated_engines.h:44-125)
    /// لا قيم اختيارية، فلا `expect` على وجودها. العقد:
    /// كل معرّف موجود على كل منصة إلا
    /// `DUCKDUCKGO_LITE` (Android فقط، .h:63-65
    /// وbrave_prepopulated_engines.cc:141-154)؛ نداؤه
    /// الوحيد داخل الحزمة من `duckduckgo_lite` المحروس
    /// بـ`is_android` قبل النداء، وذراعه هنا قيمته على
    /// Android (502). من لا يضمن الوجود يستعمل
    /// [`Self::value`] الاختيارية.
    pub(crate) const fn value_present(self, is_android: bool) -> u32 {
        match self {
            Self::PrepopulatedEngineIdInvalid => 0,
            Self::PrepopulatedEngineIdGoogle => 1,
            Self::PrepopulatedEngineIdYahooJp => 2,
            Self::PrepopulatedEngineIdBing => 3,
            Self::PrepopulatedEngineIdYandex => 15,
            Self::PrepopulatedEngineIdNaver => 67,
            Self::PrepopulatedEngineIdDaum => 68,
            Self::PrepopulatedEngineIdEcosia => 101,
            Self::BravePrepopulatedEnginesStart => 500,
            Self::PrepopulatedEngineIdAmazon => 500,
            Self::PrepopulatedEngineIdDuckduckgo => 501,
            Self::PrepopulatedEngineIdDuckduckgoLite => 502,
            Self::PrepopulatedEngineIdFindx => {
                if is_android {
                    503
                } else {
                    502
                }
            }
            Self::PrepopulatedEngineIdGithub => {
                if is_android {
                    504
                } else {
                    503
                }
            }
            Self::PrepopulatedEngineIdInfogalactic => {
                if is_android {
                    505
                } else {
                    504
                }
            }
            Self::PrepopulatedEngineIdMdnwebdocs => {
                if is_android {
                    506
                } else {
                    505
                }
            }
            Self::PrepopulatedEngineIdQwant => {
                if is_android {
                    507
                } else {
                    506
                }
            }
            Self::PrepopulatedEngineIdSearx => {
                if is_android {
                    508
                } else {
                    507
                }
            }
            Self::PrepopulatedEngineIdSemanticscholar => {
                if is_android {
                    509
                } else {
                    508
                }
            }
            Self::PrepopulatedEngineIdStackoverflow => {
                if is_android {
                    510
                } else {
                    509
                }
            }
            Self::PrepopulatedEngineIdStartpage => {
                if is_android {
                    511
                } else {
                    510
                }
            }
            Self::PrepopulatedEngineIdTwitter => {
                if is_android {
                    512
                } else {
                    511
                }
            }
            Self::PrepopulatedEngineIdWikipedia => {
                if is_android {
                    513
                } else {
                    512
                }
            }
            Self::PrepopulatedEngineIdWolframalpha => {
                if is_android {
                    514
                } else {
                    513
                }
            }
            Self::PrepopulatedEngineIdYoutube => {
                if is_android {
                    515
                } else {
                    514
                }
            }
            Self::PrepopulatedEngineIdDuckduckgoDe => {
                if is_android {
                    516
                } else {
                    515
                }
            }
            Self::PrepopulatedEngineIdDuckduckgoAuNzIe => {
                if is_android {
                    517
                } else {
                    516
                }
            }
            Self::PrepopulatedEngineIdYahoo => {
                if is_android {
                    518
                } else {
                    517
                }
            }
            Self::PrepopulatedEngineIdYahooAr => {
                if is_android {
                    519
                } else {
                    518
                }
            }
            Self::PrepopulatedEngineIdYahooAt => {
                if is_android {
                    520
                } else {
                    519
                }
            }
            Self::PrepopulatedEngineIdYahooAu => {
                if is_android {
                    521
                } else {
                    520
                }
            }
            Self::PrepopulatedEngineIdYahooBr => {
                if is_android {
                    522
                } else {
                    521
                }
            }
            Self::PrepopulatedEngineIdYahooCa => {
                if is_android {
                    523
                } else {
                    522
                }
            }
            Self::PrepopulatedEngineIdYahooCh => {
                if is_android {
                    524
                } else {
                    523
                }
            }
            Self::PrepopulatedEngineIdYahooCl => {
                if is_android {
                    525
                } else {
                    524
                }
            }
            Self::PrepopulatedEngineIdYahooCo => {
                if is_android {
                    526
                } else {
                    525
                }
            }
            Self::PrepopulatedEngineIdYahooDe => {
                if is_android {
                    527
                } else {
                    526
                }
            }
            Self::PrepopulatedEngineIdYahooDk => {
                if is_android {
                    528
                } else {
                    527
                }
            }
            Self::PrepopulatedEngineIdYahooEs => {
                if is_android {
                    529
                } else {
                    528
                }
            }
            Self::PrepopulatedEngineIdYahooFi => {
                if is_android {
                    530
                } else {
                    529
                }
            }
            Self::PrepopulatedEngineIdYahooFr => {
                if is_android {
                    531
                } else {
                    530
                }
            }
            Self::PrepopulatedEngineIdYahooHk => {
                if is_android {
                    532
                } else {
                    531
                }
            }
            Self::PrepopulatedEngineIdYahooId => {
                if is_android {
                    533
                } else {
                    532
                }
            }
            Self::PrepopulatedEngineIdYahooIe => {
                if is_android {
                    534
                } else {
                    533
                }
            }
            Self::PrepopulatedEngineIdYahooIn => {
                if is_android {
                    535
                } else {
                    534
                }
            }
            Self::PrepopulatedEngineIdYahooIt => {
                if is_android {
                    536
                } else {
                    535
                }
            }
            Self::PrepopulatedEngineIdYahooMx => {
                if is_android {
                    537
                } else {
                    536
                }
            }
            Self::PrepopulatedEngineIdYahooMy => {
                if is_android {
                    538
                } else {
                    537
                }
            }
            Self::PrepopulatedEngineIdYahooNl => {
                if is_android {
                    539
                } else {
                    538
                }
            }
            Self::PrepopulatedEngineIdYahooNo => {
                if is_android {
                    540
                } else {
                    539
                }
            }
            Self::PrepopulatedEngineIdYahooNz => {
                if is_android {
                    541
                } else {
                    540
                }
            }
            Self::PrepopulatedEngineIdYahooPe => {
                if is_android {
                    542
                } else {
                    541
                }
            }
            Self::PrepopulatedEngineIdYahooPh => {
                if is_android {
                    543
                } else {
                    542
                }
            }
            Self::PrepopulatedEngineIdYahooSe => {
                if is_android {
                    544
                } else {
                    543
                }
            }
            Self::PrepopulatedEngineIdYahooSg => {
                if is_android {
                    545
                } else {
                    544
                }
            }
            Self::PrepopulatedEngineIdYahooTh => {
                if is_android {
                    546
                } else {
                    545
                }
            }
            Self::PrepopulatedEngineIdYahooTw => {
                if is_android {
                    547
                } else {
                    546
                }
            }
            Self::PrepopulatedEngineIdYahooUk => {
                if is_android {
                    548
                } else {
                    547
                }
            }
            Self::PrepopulatedEngineIdYahooVe => {
                if is_android {
                    549
                } else {
                    548
                }
            }
            Self::PrepopulatedEngineIdYahooVn => {
                if is_android {
                    550
                } else {
                    549
                }
            }
            Self::PrepopulatedEngineIdBrave => {
                if is_android {
                    551
                } else {
                    550
                }
            }
            Self::PrepopulatedEngineIdBraveTor => {
                if is_android {
                    552
                } else {
                    551
                }
            }
        }
    }
}

/// يقابل `SearchEngineType` (Chromium) بقدر القيم
/// المستعملة في هذا الملف، رمزية بأسماء الأصل؛ القيم
/// الرقمية عند حد الربط، والموروث من محرك Chromium أساس
/// يمر برمزه كما هو.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum SearchEngineType {
    /// `SEARCH_ENGINE_DUCKDUCKGO`.
    Duckduckgo,
    /// `SEARCH_ENGINE_QWANT`.
    Qwant,
    /// `SEARCH_ENGINE_OTHER`.
    Other,
    /// نوع موروث من محرك Chromium أساس، برمز الأصل كما هو
    /// عند حد الربط.
    Inherited(String),
}

/// يقابل `RegulatoryExtension` (Chromium) رمزيًا معتمًا؛
/// بنيته عند حد الربط ولا تُخترع هنا.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct RegulatoryExtension {
    /// رمز/بيانات معتمة من حد الربط.
    pub opaque: String,
}

/// يقابل `PrepopulatedEngine` (Chromium) بحقوله وترتيبها
/// كما في مهيئات الأصل؛ `nullptr` يقابله `None` و`{}`
/// يقابله `Vec` فارغ.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrepopulatedEngine {
    /// `name` (`char16_t` في الأصل).
    pub name: String,
    /// `keyword` (`char16_t` في الأصل).
    pub keyword: String,
    /// `favicon_url`.
    pub favicon_url: Option<String>,
    /// `base_builtin_resource_id` (رمز المورد حرفيًا).
    pub base_builtin_resource_id: Option<String>,
    /// `search_url`.
    pub search_url: Option<String>,
    /// `encoding`.
    pub encoding: Option<String>,
    /// `suggest_url`.
    pub suggest_url: Option<String>,
    /// `image_url`.
    pub image_url: Option<String>,
    /// `image_translate_url`.
    pub image_translate_url: Option<String>,
    /// `new_tab_url`.
    pub new_tab_url: Option<String>,
    /// `contextual_search_url`.
    pub contextual_search_url: Option<String>,
    /// `logo_url`.
    pub logo_url: Option<String>,
    /// `doodle_url`.
    pub doodle_url: Option<String>,
    /// `search_url_post_params`.
    pub search_url_post_params: Option<String>,
    /// `suggest_url_post_params`.
    pub suggest_url_post_params: Option<String>,
    /// `image_url_post_params`.
    pub image_url_post_params: Option<String>,
    /// `image_translate_source_language_param_key`.
    pub image_translate_source_language_param_key: Option<String>,
    /// `image_translate_target_language_param_key`.
    pub image_translate_target_language_param_key: Option<String>,
    /// `image_search_branding_label`.
    pub image_search_branding_label: Option<String>,
    /// `search_intent_params` (عناصره رمزية عند حد الربط).
    pub search_intent_params: Vec<String>,
    /// `alternate_urls`.
    pub alternate_urls: Vec<String>,
    /// `type`.
    pub engine_type: SearchEngineType,
    /// `preconnect_to_search_url`.
    pub preconnect_to_search_url: Option<String>,
    /// `prefetch_likely_navigations`.
    pub prefetch_likely_navigations: Option<String>,
    /// `id`.
    pub id: i32,
    /// `migrate_to_id`؛ `None` إن لم يحدده هذا الملف
    /// (انظر حدود الربط في رأس الملف).
    pub migrate_to_id: Option<i32>,
    /// `send_x_geo_header`؛ `None` إن لم يحدده هذا الملف.
    pub send_x_geo_header: Option<bool>,
    /// `regulatory_extensions`.
    pub regulatory_extensions: Vec<RegulatoryExtension>,
}

/// يقابل `MakeBravePrepopulatedEngine` في namespace مجهول
/// بوسائطه ومهيئه حرفيًا: الحقول غير الممررة `nullptr`
/// أو `{}` كما علّقها الأصل.
#[allow(clippy::too_many_arguments)]
fn make_brave_prepopulated_engine(
    name: &str,
    keyword: &str,
    favicon_url: &str,
    base_builtin_resource_id: &str,
    search_url: &str,
    encoding: &str,
    suggest_url: &str,
    engine_type: SearchEngineType,
    id: i32,
) -> PrepopulatedEngine {
    PrepopulatedEngine {
        name: name.to_string(),
        keyword: keyword.to_string(),
        favicon_url: Some(favicon_url.to_string()),
        base_builtin_resource_id: Some(base_builtin_resource_id.to_string()),
        search_url: Some(search_url.to_string()),
        encoding: Some(encoding.to_string()),
        suggest_url: Some(suggest_url.to_string()),
        // /*image_url=*/nullptr
        image_url: None,
        // /*image_translate_url=*/nullptr
        image_translate_url: None,
        // /*new_tab_url=*/nullptr
        new_tab_url: None,
        // /*contextual_search_url=*/nullptr
        contextual_search_url: None,
        // /*logo_url=*/nullptr
        logo_url: None,
        // /*doodle_url=*/nullptr
        doodle_url: None,
        // /*search_url_post_params=*/nullptr
        search_url_post_params: None,
        // /*suggest_url_post_params=*/nullptr
        suggest_url_post_params: None,
        // /*image_url_post_params=*/nullptr
        image_url_post_params: None,
        // /*image_translate_source_language_param_key=*/nullptr
        image_translate_source_language_param_key: None,
        // /*image_translate_target_language_param_key=*/nullptr
        image_translate_target_language_param_key: None,
        // /*image_search_branding_label=*/nullptr
        image_search_branding_label: None,
        // /*search_intent_params=*/{}
        search_intent_params: Vec::new(),
        // /*alternate_urls=*/{}
        alternate_urls: Vec::new(),
        engine_type,
        // /*preconnect_to_search_url=*/nullptr
        preconnect_to_search_url: None,
        // /*prefetch_likely_navigations=*/nullptr
        prefetch_likely_navigations: None,
        id,
        // {} بعد id موضعيًا migrate_to_id مهيأ صفريًا
        // (انظر رأس الملف).
        migrate_to_id: Some(0),
        send_x_geo_header: None,
        // /*regulatory_extensions=*/{}
        regulatory_extensions: Vec::new(),
    }
}

/// يقابل `ModifyEngineParams` في namespace مجهول بفروعه
/// حرفيًا: `nullptr` يعني إبقاء قيمة المحرك الأساس،
/// و`id > 0` وحده يستبدل المعرّف، و
/// `regulatory_extensions` الاختياري يطغى عند وجوده
/// (`value_or`).
#[allow(clippy::too_many_arguments)]
fn modify_engine_params(
    engine: &PrepopulatedEngine,
    name: Option<&str>,
    keyword: Option<&str>,
    search_url: Option<&str>,
    suggest_url: Option<&str>,
    image_url: Option<&str>,
    id: i32,
    regulatory_extensions: Option<Vec<RegulatoryExtension>>,
) -> PrepopulatedEngine {
    PrepopulatedEngine {
        name: name.map_or_else(|| engine.name.clone(), str::to_string),
        keyword: keyword.map_or_else(|| engine.keyword.clone(), str::to_string),
        favicon_url: engine.favicon_url.clone(),
        base_builtin_resource_id: engine.base_builtin_resource_id.clone(),
        search_url: search_url
            .map(str::to_string)
            .or_else(|| engine.search_url.clone()),
        encoding: engine.encoding.clone(),
        suggest_url: suggest_url
            .map(str::to_string)
            .or_else(|| engine.suggest_url.clone()),
        image_url: image_url
            .map(str::to_string)
            .or_else(|| engine.image_url.clone()),
        image_translate_url: engine.image_translate_url.clone(),
        new_tab_url: engine.new_tab_url.clone(),
        contextual_search_url: engine.contextual_search_url.clone(),
        logo_url: engine.logo_url.clone(),
        doodle_url: engine.doodle_url.clone(),
        search_url_post_params: engine.search_url_post_params.clone(),
        suggest_url_post_params: engine.suggest_url_post_params.clone(),
        image_url_post_params: engine.image_url_post_params.clone(),
        image_translate_source_language_param_key: engine
            .image_translate_source_language_param_key
            .clone(),
        image_translate_target_language_param_key: engine
            .image_translate_target_language_param_key
            .clone(),
        image_search_branding_label: engine.image_search_branding_label.clone(),
        search_intent_params: engine.search_intent_params.clone(),
        alternate_urls: engine.alternate_urls.clone(),
        engine_type: engine.engine_type.clone(),
        preconnect_to_search_url: engine.preconnect_to_search_url.clone(),
        prefetch_likely_navigations: engine.prefetch_likely_navigations.clone(),
        id: if id > 0 { id } else { engine.id },
        migrate_to_id: engine.migrate_to_id,
        send_x_geo_header: engine.send_x_geo_header,
        regulatory_extensions: regulatory_extensions
            .unwrap_or_else(|| engine.regulatory_extensions.clone()),
    }
}

fn engine_id(id: BravePrepopulatedEngineId, is_android: bool) -> i32 {
    // كل نداءات هذا الملف بمعرّفات موجودة على منصتها
    // (Lite على Android فقط، محروس في `duckduckgo_lite`)
    // كما في الأصل؛ القيمة ثابتة غير اختيارية (بند 20).
    id.value_present(is_android) as i32
}

/// يقابل `duckduckgo` الثابت في الأصل بقيمه حرفيًا.
pub fn duckduckgo(is_android: bool) -> PrepopulatedEngine {
    make_brave_prepopulated_engine(
        "DuckDuckGo",
        ":d",
        "https://duckduckgo.com/favicon.ico",
        "IDR_SEARCH_ENGINE_DUCKDUCKGO",
        "https://duckduckgo.com/?q={searchTerms}&t=brave",
        "UTF-8",
        "https://ac.duckduckgo.com/ac/?q={searchTerms}&type=list",
        SearchEngineType::Duckduckgo,
        engine_id(
            BravePrepopulatedEngineId::PrepopulatedEngineIdDuckduckgo,
            is_android,
        ),
    )
}

/// يقابل `duckduckgo_de`: تعديل `duckduckgo` برابط بحث
/// `t=bravened` ومعرّفه.
pub fn duckduckgo_de(is_android: bool) -> PrepopulatedEngine {
    modify_engine_params(
        &duckduckgo(is_android),
        None,
        None,
        Some("https://duckduckgo.com/?q={searchTerms}&t=bravened"),
        None,
        None,
        engine_id(
            BravePrepopulatedEngineId::PrepopulatedEngineIdDuckduckgoDe,
            is_android,
        ),
        None,
    )
}

/// يقابل `duckduckgo_au_nz_ie`: تعديل `duckduckgo` برابط
/// بحث `t=braveed` ومعرّفه.
pub fn duckduckgo_au_nz_ie(is_android: bool) -> PrepopulatedEngine {
    modify_engine_params(
        &duckduckgo(is_android),
        None,
        None,
        Some("https://duckduckgo.com/?q={searchTerms}&t=braveed"),
        None,
        None,
        engine_id(
            BravePrepopulatedEngineId::PrepopulatedEngineIdDuckduckgoAuNzIe,
            is_android,
        ),
        None,
    )
}

/// يقابل `duckduckgo_lite` المعرف تحت
/// `#if BUILDFLAG(IS_ANDROID)` فقط؛ خارج Android لا وجود
/// له في الأصل فيرجع `None`.
pub fn duckduckgo_lite(is_android: bool) -> Option<PrepopulatedEngine> {
    if !is_android {
        return None;
    }
    Some(make_brave_prepopulated_engine(
        "DuckDuckGo Lite",
        ":dl",
        "https://duckduckgo.com/favicon.ico",
        "IDR_SEARCH_ENGINE_DUCKDUCKGO",
        "https://duckduckgo.com/lite/?q={searchTerms}&t=brave",
        "UTF-8",
        "https://ac.duckduckgo.com/ac/?q={searchTerms}&type=list",
        SearchEngineType::Duckduckgo,
        engine_id(
            BravePrepopulatedEngineId::PrepopulatedEngineIdDuckduckgoLite,
            is_android,
        ),
    ))
}

/// يقابل `brave_ecosia`: تعديل محرك Chromium الأساس
/// `ecosia` (مدخل حد الربط) بكلمة `:e` ورابط بحث بمعامل
/// `tt` حسب المنصة حرفيًا ورابط اقتراحات ومعرّف Ecosia.
pub fn brave_ecosia(platform: EnginePlatform, ecosia: &PrepopulatedEngine) -> PrepopulatedEngine {
    // "https://www.ecosia.org/search?tt=" + tt + "&q={searchTerms}&addon=brave"
    let tt = if platform.is_android() {
        "42b8ae98"
    } else if platform.is_ios() {
        "d188c5da"
    } else {
        "e8eb07a6"
    };
    modify_engine_params(
        ecosia,
        None,
        Some(":e"),
        Some(&format!(
            "https://www.ecosia.org/search?tt={tt}&q={{searchTerms}}&addon=brave"
        )),
        Some("https://ac.ecosia.org/?q={searchTerms}"),
        None,
        engine_id(
            BravePrepopulatedEngineId::PrepopulatedEngineIdEcosia,
            platform.is_android(),
        ),
        None,
    )
}

/// يقابل `qwant` الثابت في الأصل بقيمه حرفيًا.
pub fn qwant(is_android: bool) -> PrepopulatedEngine {
    make_brave_prepopulated_engine(
        "Qwant",
        ":q",
        "https://www.qwant.com/favicon.ico",
        "IDR_SEARCH_ENGINE_QWANT",
        "https://www.qwant.com/?q={searchTerms}&client=brz-brave",
        "UTF-8",
        "https://api.qwant.com/api/suggest/?q={searchTerms}&client=opensearch",
        SearchEngineType::Qwant,
        engine_id(
            BravePrepopulatedEngineId::PrepopulatedEngineIdQwant,
            is_android,
        ),
    )
}

/// يقابل `brave_startpage`: تعديل محرك Chromium الأساس
/// `startpage` (مدخل حد الربط) بالاسم والكلمة والرابطين
/// ومعرّف Startpage الخاص بـBrave حرفيًا.
pub fn brave_startpage(is_android: bool, startpage: &PrepopulatedEngine) -> PrepopulatedEngine {
    modify_engine_params(
        startpage,
        Some("Startpage"),
        Some(":sp"),
        Some("https://www.startpage.com/do/search?q={searchTerms}&segment=startpage.brave"),
        Some("https://www.startpage.com/cgi-bin/csuggest?query={searchTerms}&limit=10&format=json"),
        None,
        engine_id(
            BravePrepopulatedEngineId::PrepopulatedEngineIdStartpage,
            is_android,
        ),
        None,
    )
}

/// يقابل `brave_yandex`: تعديل محرك Chromium الأساس
/// `yandex_com` (مدخل حد الربط) بالاسم ورابط بحث بمعامل
/// `clid` حسب المنصة حرفيًا ورابط الاقتراحات والمعرّف.
pub fn brave_yandex(
    platform: EnginePlatform,
    yandex_com: &PrepopulatedEngine,
) -> PrepopulatedEngine {
    // "https://yandex.ru/search/?clid=" + clid + "&text={searchTerms}"
    let clid = if platform.is_android() || platform.is_ios() {
        "2423859"
    } else {
        "2353835"
    };
    modify_engine_params(
        yandex_com,
        Some("Yandex"),
        None,
        Some(&format!(
            "https://yandex.ru/search/?clid={clid}&text={{searchTerms}}"
        )),
        Some("https://suggest.yandex.ru/suggest-ff.cgi?part={searchTerms}&v=3&sn=5&srv=brave_desktop"),
        None,
        engine_id(
            BravePrepopulatedEngineId::PrepopulatedEngineIdYandex,
            platform.is_android(),
        ),
        None,
    )
}

/// يقابل `brave_search` الثابت في الأصل بقيمه حرفيًا؛
/// معامل `source` حسب المنصة (`android`/`ios`/`desktop`)
/// في رابطي البحث والاقتراحات كما في الأصل. نطاق
/// `search.brave.com` باقٍ حرفيًا وخدمته تحتاج مقابلًا
/// عندنا (انظر رأس الملف).
pub fn brave_search(platform: EnginePlatform) -> PrepopulatedEngine {
    let source = if platform.is_android() {
        "android"
    } else if platform.is_ios() {
        "ios"
    } else {
        "desktop"
    };
    make_brave_prepopulated_engine(
        "Brave",
        ":br",
        "https://cdn.search.brave.com/serp/favicon.ico",
        "IDR_SEARCH_ENGINE_BRAVE",
        &format!("https://search.brave.com/search?q={{searchTerms}}&source={source}"),
        "UTF-8",
        &format!(
            "https://search.brave.com/api/suggest?q={{searchTerms}}&rich=true&rich_verticals=true&source={source}"
        ),
        SearchEngineType::Other,
        engine_id(
            BravePrepopulatedEngineId::PrepopulatedEngineIdBrave,
            platform.is_android(),
        ),
    )
}

/// يقابل `brave_search_tor`: تعديل `brave_search` بكلمة
/// ورابطي `.onion` حرفيًا ومعرّفه.
pub fn brave_search_tor(platform: EnginePlatform) -> PrepopulatedEngine {
    modify_engine_params(
        &brave_search(platform),
        None,
        Some(":search.brave4u7jddbv7cyviptqjc7jusxh72uik7zt6adtckl5f4nwy2v72qd.onion"),
        Some("https://search.brave4u7jddbv7cyviptqjc7jusxh72uik7zt6adtckl5f4nwy2v72qd.onion/search?q={searchTerms}"),
        Some("https://search.brave4u7jddbv7cyviptqjc7jusxh72uik7zt6adtckl5f4nwy2v72qd.onion/api/suggest?q={searchTerms}"),
        None,
        engine_id(
            BravePrepopulatedEngineId::PrepopulatedEngineIdBraveTor,
            platform.is_android(),
        ),
        None,
    )
}

/// يقابل `brave_bing`: تعديل محرك Chromium الأساس `bing`
/// (مدخل حد الربط) بالاسم والكلمة والروابط الثلاثة
/// والمعرّف حرفيًا.
pub fn brave_bing(is_android: bool, bing: &PrepopulatedEngine) -> PrepopulatedEngine {
    modify_engine_params(
        bing,
        Some("Bing"),
        Some(":b"),
        Some("https://www.bing.com/search?q={searchTerms}"),
        Some("https://www.bing.com/osjson.aspx?query={searchTerms}&language={language}"),
        Some("https://www.bing.com/images/detail/search?iss=sbiupload#enterInsights"),
        engine_id(
            BravePrepopulatedEngineId::PrepopulatedEngineIdBing,
            is_android,
        ),
        None,
    )
}

/// يقابل `brave_yahoo_jp`: تعديل محرك Chromium الأساس
/// `yahoo_jp` (مدخل حد الربط) بالاسم والروابط الثلاثة
/// بمعامل `fr` حسب المنصة حرفيًا والمعرّف، مع تجاوز
/// `regulatory_extensions` الموروثة بفارغة كما علّل
/// الأصل.
pub fn brave_yahoo_jp(
    platform: EnginePlatform,
    yahoo_jp: &PrepopulatedEngine,
) -> PrepopulatedEngine {
    let fr = if platform.is_android() || platform.is_ios() {
        "brave-mobile_ext"
    } else {
        "brave-desktop_ext"
    };
    modify_engine_params(
        yahoo_jp,
        Some("Yahoo! JAPAN"),
        None, // keyword
        // search url
        Some(&format!(
            "https://search.yahoo.co.jp/search?p={{searchTerms}}&ei={{inputEncoding}}&fr={fr}"
        )),
        // suggest url
        Some(&format!(
            "https://search.yahooapis.jp/AssistSearchService/V2/webassistSearch?p={{searchTerms}}&appid=dj00aiZpPXVyZmc2WDgzWnA5SSZzPWNvbnN1bWVyc2VjcmV0Jng9MTE-&output=fxjson&fr={fr}"
        )),
        // image url
        Some(&format!(
            "https://search.yahoo.co.jp/image/search?p={{searchTerms}}&ei={{inputEncoding}}&fr={fr}"
        )),
        engine_id(
            BravePrepopulatedEngineId::PrepopulatedEngineIdYahooJp,
            platform.is_android(),
        ),
        // Override the inherited regulatory extension with an empty one: the
        // search, suggest, and image URLs passed here already set their own
        // fr= param, so we don't want Chromium appending a conflicting one.
        Some(Vec::new()),
    )
}

/// يقابل `brave_google`: تعديل محرك Chromium الأساس
/// `google` (مدخل حد الربط) بالكلمة `:g` فقط و`id` صفر
/// فيبقى معرّف الأساس كما في فرع `ModifyEngineParams`.
pub fn brave_google(google: &PrepopulatedEngine) -> PrepopulatedEngine {
    modify_engine_params(google, None, Some(":g"), None, None, None, 0, None)
}

/// يقابل `kBraveEngines`:
/// `base::MakeFixedFlatMap<BravePrepopulatedEngineID,
/// const PrepopulatedEngine*>` بترتيب كتابة الأصل حرفيًا؛
/// المؤشرات إلى ثوابت Brave/Chromium ممثلة برموزها لأن
/// بيانات محركات Chromium الأساسية عند حد الربط (انظر
/// رأس الملف). ترتيب تكرار `fixed_flat_map` الداخلي
/// مرتب بالمفتاح في الأصل والبحث لا يتأثر.
pub const K_BRAVE_ENGINES: [(BravePrepopulatedEngineId, &str); 13] = [
    (
        BravePrepopulatedEngineId::PrepopulatedEngineIdGoogle,
        "brave_google",
    ),
    (
        BravePrepopulatedEngineId::PrepopulatedEngineIdYandex,
        "brave_yandex",
    ),
    (
        BravePrepopulatedEngineId::PrepopulatedEngineIdBing,
        "brave_bing",
    ),
    (
        BravePrepopulatedEngineId::PrepopulatedEngineIdNaver,
        "naver",
    ),
    (BravePrepopulatedEngineId::PrepopulatedEngineIdDaum, "daum"),
    (
        BravePrepopulatedEngineId::PrepopulatedEngineIdDuckduckgo,
        "duckduckgo",
    ),
    (
        BravePrepopulatedEngineId::PrepopulatedEngineIdDuckduckgoDe,
        "duckduckgo_de",
    ),
    (
        BravePrepopulatedEngineId::PrepopulatedEngineIdDuckduckgoAuNzIe,
        "duckduckgo_au_nz_ie",
    ),
    (
        BravePrepopulatedEngineId::PrepopulatedEngineIdQwant,
        "qwant",
    ),
    (
        BravePrepopulatedEngineId::PrepopulatedEngineIdStartpage,
        "brave_startpage",
    ),
    (
        BravePrepopulatedEngineId::PrepopulatedEngineIdEcosia,
        "brave_ecosia",
    ),
    (
        BravePrepopulatedEngineId::PrepopulatedEngineIdBrave,
        "brave_search",
    ),
    (
        BravePrepopulatedEngineId::PrepopulatedEngineIdYahooJp,
        "brave_yahoo_jp",
    ),
];

#[cfg(test)]
mod tests {
    use super::*;

    /// محرك أساس وهمي مميز الحقول لفحص الوراثة والتعديل؛
    /// بيانات محركات Chromium الحقيقية عند حد الربط.
    fn base_engine() -> PrepopulatedEngine {
        PrepopulatedEngine {
            name: "Base".to_string(),
            keyword: ":base".to_string(),
            favicon_url: Some("https://base.example/favicon.ico".to_string()),
            base_builtin_resource_id: Some("IDR_BASE".to_string()),
            search_url: Some("https://base.example/search?q={searchTerms}".to_string()),
            encoding: Some("UTF-8".to_string()),
            suggest_url: Some("https://base.example/suggest?q={searchTerms}".to_string()),
            image_url: Some("https://base.example/image".to_string()),
            image_translate_url: None,
            new_tab_url: None,
            contextual_search_url: None,
            logo_url: None,
            doodle_url: None,
            search_url_post_params: None,
            suggest_url_post_params: None,
            image_url_post_params: None,
            image_translate_source_language_param_key: None,
            image_translate_target_language_param_key: None,
            image_search_branding_label: None,
            search_intent_params: Vec::new(),
            alternate_urls: Vec::new(),
            engine_type: SearchEngineType::Inherited("SEARCH_ENGINE_BASE".to_string()),
            preconnect_to_search_url: None,
            prefetch_likely_navigations: None,
            id: 999,
            migrate_to_id: Some(998),
            send_x_geo_header: Some(true),
            regulatory_extensions: vec![RegulatoryExtension {
                opaque: "inherited".to_string(),
            }],
        }
    }

    /// قيم التعداد كما يحسبها C++: الصريحة والتتابع وإزاحة
    /// Android بمقدار واحد بعد `DUCKDUCKGO_LITE`.
    #[test]
    fn engine_id_values_both_platforms() {
        use BravePrepopulatedEngineId as Id;
        assert_eq!(K_BRAVE_CURRENT_DATA_VERSION, 35);
        assert_eq!(K_BRAVE_FIRST_TRACKED_DATA_VERSION, 6);
        for is_android in [false, true] {
            assert_eq!(Id::PrepopulatedEngineIdInvalid.value(is_android), Some(0));
            assert_eq!(Id::PrepopulatedEngineIdGoogle.value(is_android), Some(1));
            assert_eq!(Id::PrepopulatedEngineIdYahooJp.value(is_android), Some(2));
            assert_eq!(Id::PrepopulatedEngineIdBing.value(is_android), Some(3));
            assert_eq!(Id::PrepopulatedEngineIdYandex.value(is_android), Some(15));
            assert_eq!(Id::PrepopulatedEngineIdNaver.value(is_android), Some(67));
            assert_eq!(Id::PrepopulatedEngineIdDaum.value(is_android), Some(68));
            assert_eq!(Id::PrepopulatedEngineIdEcosia.value(is_android), Some(101));
            assert_eq!(
                Id::BravePrepopulatedEnginesStart.value(is_android),
                Some(500)
            );
            assert_eq!(Id::PrepopulatedEngineIdAmazon.value(is_android), Some(500));
            assert_eq!(
                Id::PrepopulatedEngineIdDuckduckgo.value(is_android),
                Some(501)
            );
        }
        // بلا Lite: FindX = 502 وBrave = 550 وBraveTor = 551.
        assert_eq!(Id::PrepopulatedEngineIdFindx.value(false), Some(502));
        assert_eq!(Id::PrepopulatedEngineIdBrave.value(false), Some(550));
        assert_eq!(Id::PrepopulatedEngineIdBraveTor.value(false), Some(551));
        // على Android: Lite = 502 وكل ما بعده +1.
        assert_eq!(
            Id::PrepopulatedEngineIdDuckduckgoLite.value(true),
            Some(502)
        );
        assert_eq!(Id::PrepopulatedEngineIdFindx.value(true), Some(503));
        assert_eq!(Id::PrepopulatedEngineIdBrave.value(true), Some(551));
        assert_eq!(Id::PrepopulatedEngineIdBraveTor.value(true), Some(552));
        // Lite خارج Android لا وجود له في الأصل.
        assert_eq!(Id::PrepopulatedEngineIdDuckduckgoLite.value(false), None);
        assert_eq!(
            Id::PrepopulatedEngineIdBrave.symbol(),
            "PREPOPULATED_ENGINE_ID_BRAVE"
        );
    }

    /// بند 20: `value_present` قيمة ثابتة غير اختيارية
    /// بلا `expect` لمعرّفات موجودة على منصتها؛ كل
    /// معرّفات نداءات `engine_id` في هذا الملف موجودة
    /// على المنصتين إلا Lite على Android وحده، وقيمها
    /// تطابق `value` الاختيارية حيث توجد.
    #[test]
    fn value_present_contract_for_engine_id_call_sites() {
        use BravePrepopulatedEngineId as Id;
        let both_platforms = [
            Id::PrepopulatedEngineIdDuckduckgo,
            Id::PrepopulatedEngineIdDuckduckgoDe,
            Id::PrepopulatedEngineIdDuckduckgoAuNzIe,
            Id::PrepopulatedEngineIdEcosia,
            Id::PrepopulatedEngineIdQwant,
            Id::PrepopulatedEngineIdStartpage,
            Id::PrepopulatedEngineIdYandex,
            Id::PrepopulatedEngineIdBrave,
            Id::PrepopulatedEngineIdBraveTor,
            Id::PrepopulatedEngineIdBing,
            Id::PrepopulatedEngineIdYahooJp,
        ];
        for id in both_platforms {
            for is_android in [false, true] {
                assert_eq!(Some(id.value_present(is_android)), id.value(is_android));
                assert_eq!(
                    engine_id(id, is_android),
                    id.value_present(is_android) as i32
                );
            }
        }
        // Lite: Android فقط كما حارس `duckduckgo_lite`.
        assert_eq!(
            Id::PrepopulatedEngineIdDuckduckgoLite.value_present(true),
            502
        );
        assert_eq!(engine_id(Id::PrepopulatedEngineIdDuckduckgoLite, true), 502);
        assert!(duckduckgo_lite(false).is_none());
        // Brave غير شرطي (.h:123): 550/551 بلا Option.
        assert_eq!(Id::PrepopulatedEngineIdBrave.value_present(false), 550);
        assert_eq!(Id::PrepopulatedEngineIdBrave.value_present(true), 551);
    }

    /// المحركات المبنية بـ`MakeBravePrepopulatedEngine`
    /// بقيمها حرفيًا وحقولها الفارغة كما علّقها الأصل.
    #[test]
    fn made_engines_literal_values() {
        let ddg = duckduckgo(false);
        assert_eq!(ddg.name, "DuckDuckGo");
        assert_eq!(ddg.keyword, ":d");
        assert_eq!(
            ddg.favicon_url.as_deref(),
            Some("https://duckduckgo.com/favicon.ico")
        );
        assert_eq!(
            ddg.base_builtin_resource_id.as_deref(),
            Some("IDR_SEARCH_ENGINE_DUCKDUCKGO")
        );
        assert_eq!(
            ddg.search_url.as_deref(),
            Some("https://duckduckgo.com/?q={searchTerms}&t=brave")
        );
        assert_eq!(ddg.encoding.as_deref(), Some("UTF-8"));
        assert_eq!(
            ddg.suggest_url.as_deref(),
            Some("https://ac.duckduckgo.com/ac/?q={searchTerms}&type=list")
        );
        assert_eq!(ddg.engine_type, SearchEngineType::Duckduckgo);
        assert_eq!(ddg.id, 501);
        assert_eq!(ddg.image_url, None);
        assert!(ddg.search_intent_params.is_empty());
        assert!(ddg.alternate_urls.is_empty());
        assert!(ddg.regulatory_extensions.is_empty());
        // {} بعد id في مهيئ Make موضعيًا migrate_to_id = 0.
        assert_eq!(ddg.migrate_to_id, Some(0));

        assert_eq!(
            duckduckgo_de(false).search_url.as_deref(),
            Some("https://duckduckgo.com/?q={searchTerms}&t=bravened")
        );
        assert_eq!(
            duckduckgo_au_nz_ie(false).search_url.as_deref(),
            Some("https://duckduckgo.com/?q={searchTerms}&t=braveed")
        );
        // الوراثة من duckduckgo: الاسم والكلمة والاقتراحات.
        assert_eq!(duckduckgo_de(false).name, "DuckDuckGo");
        assert_eq!(duckduckgo_de(false).keyword, ":d");

        assert!(duckduckgo_lite(false).is_none());
        let lite = duckduckgo_lite(true).expect("android lite");
        assert_eq!(lite.name, "DuckDuckGo Lite");
        assert_eq!(lite.keyword, ":dl");
        assert_eq!(
            lite.search_url.as_deref(),
            Some("https://duckduckgo.com/lite/?q={searchTerms}&t=brave")
        );
        assert_eq!(lite.id, 502);

        let q = qwant(false);
        assert_eq!(q.name, "Qwant");
        assert_eq!(q.keyword, ":q");
        assert_eq!(
            q.search_url.as_deref(),
            Some("https://www.qwant.com/?q={searchTerms}&client=brz-brave")
        );
        assert_eq!(
            q.suggest_url.as_deref(),
            Some("https://api.qwant.com/api/suggest/?q={searchTerms}&client=opensearch")
        );
        assert_eq!(q.engine_type, SearchEngineType::Qwant);
    }

    /// `brave_search` بمعامل `source` حسب المنصة و
    /// `brave_search_tor` بروابط `.onion` حرفيًا.
    #[test]
    fn brave_search_platform_sources_and_tor() {
        for (platform, source) in [
            (EnginePlatform::Android, "android"),
            (EnginePlatform::Ios, "ios"),
            (EnginePlatform::Other, "desktop"),
        ] {
            let engine = brave_search(platform);
            assert_eq!(engine.name, "Brave");
            assert_eq!(engine.keyword, ":br");
            assert_eq!(
                engine.favicon_url.as_deref(),
                Some("https://cdn.search.brave.com/serp/favicon.ico")
            );
            assert_eq!(
                engine.search_url.as_deref(),
                Some(
                    format!("https://search.brave.com/search?q={{searchTerms}}&source={source}")
                        .as_str()
                )
            );
            assert_eq!(
                engine.suggest_url.as_deref(),
                Some(
                    format!(
                        "https://search.brave.com/api/suggest?q={{searchTerms}}&rich=true&rich_verticals=true&source={source}"
                    )
                    .as_str()
                )
            );
            assert_eq!(engine.engine_type, SearchEngineType::Other);
        }
        assert_eq!(brave_search(EnginePlatform::Other).id, 550);
        assert_eq!(brave_search(EnginePlatform::Android).id, 551);

        let tor = brave_search_tor(EnginePlatform::Other);
        assert_eq!(
            tor.keyword,
            ":search.brave4u7jddbv7cyviptqjc7jusxh72uik7zt6adtckl5f4nwy2v72qd.onion"
        );
        assert_eq!(
            tor.search_url.as_deref(),
            Some("https://search.brave4u7jddbv7cyviptqjc7jusxh72uik7zt6adtckl5f4nwy2v72qd.onion/search?q={searchTerms}")
        );
        assert_eq!(
            tor.suggest_url.as_deref(),
            Some("https://search.brave4u7jddbv7cyviptqjc7jusxh72uik7zt6adtckl5f4nwy2v72qd.onion/api/suggest?q={searchTerms}")
        );
        assert_eq!(tor.name, "Brave");
        assert_eq!(tor.id, 551);
    }

    /// انعكاس جزئي موثق لاختبار الأصل: رابط Bing المعدّل
    /// (`ModifiedProviderTest`) و`fr` واحد بقيمته حسب
    /// المنصة وفراغ `regulatory_extensions` لـYahoo JP؛
    /// خدمة القوالب الإقليمية واستبدال المصطلحات حدود
    /// Chromium فالفحص على قالب الرابط نفسه.
    #[test]
    fn modified_bing_and_yahoo_jp_mirror_unittest() {
        let base = base_engine();
        // EXPECT_EQ(data->url(), "https://www.bing.com/search?q={searchTerms}")
        assert_eq!(
            brave_bing(false, &base).search_url.as_deref(),
            Some("https://www.bing.com/search?q={searchTerms}")
        );

        for (platform, fr) in [
            (EnginePlatform::Android, "brave-mobile_ext"),
            (EnginePlatform::Ios, "brave-mobile_ext"),
            (EnginePlatform::Other, "brave-desktop_ext"),
        ] {
            let yahoo = brave_yahoo_jp(platform, &base);
            let search_url = yahoo.search_url.as_deref().expect("search url");
            // ASSERT_EQ(1u, fr_param_count)
            assert_eq!(search_url.matches("fr=").count(), 1);
            assert!(search_url.ends_with(&format!("fr={fr}")));
            // EXPECT_THAT(brave_yahoo_jp.regulatory_extensions, IsEmpty())
            assert!(yahoo.regulatory_extensions.is_empty());
            assert_eq!(yahoo.name, "Yahoo! JAPAN");
            // الكلمة موروثة (nullptr في الأصل).
            assert_eq!(yahoo.keyword, ":base");
        }
    }

    /// بقية التعديلات بقيمها الحرفية وفروع
    /// `ModifyEngineParams` (الوراثة و`id` الصفر).
    #[test]
    fn other_modifications_literal_values() {
        let base = base_engine();

        for (platform, tt) in [
            (EnginePlatform::Android, "42b8ae98"),
            (EnginePlatform::Ios, "d188c5da"),
            (EnginePlatform::Other, "e8eb07a6"),
        ] {
            let ecosia = brave_ecosia(platform, &base);
            assert_eq!(ecosia.keyword, ":e");
            assert_eq!(ecosia.name, "Base");
            assert_eq!(
                ecosia.search_url.as_deref(),
                Some(
                    format!("https://www.ecosia.org/search?tt={tt}&q={{searchTerms}}&addon=brave")
                        .as_str()
                )
            );
            assert_eq!(
                ecosia.suggest_url.as_deref(),
                Some("https://ac.ecosia.org/?q={searchTerms}")
            );
            assert_eq!(ecosia.id, 101);
        }

        let startpage = brave_startpage(false, &base);
        assert_eq!(startpage.name, "Startpage");
        assert_eq!(startpage.keyword, ":sp");
        assert_eq!(
            startpage.search_url.as_deref(),
            Some("https://www.startpage.com/do/search?q={searchTerms}&segment=startpage.brave")
        );
        assert_eq!(
            startpage.suggest_url.as_deref(),
            Some("https://www.startpage.com/cgi-bin/csuggest?query={searchTerms}&limit=10&format=json")
        );

        for (platform, clid) in [
            (EnginePlatform::Android, "2423859"),
            (EnginePlatform::Ios, "2423859"),
            (EnginePlatform::Other, "2353835"),
        ] {
            let yandex = brave_yandex(platform, &base);
            assert_eq!(yandex.name, "Yandex");
            assert_eq!(yandex.keyword, ":base");
            assert_eq!(
                yandex.search_url.as_deref(),
                Some(
                    format!("https://yandex.ru/search/?clid={clid}&text={{searchTerms}}").as_str()
                )
            );
            assert_eq!(yandex.id, 15);
        }

        // brave_google: الكلمة فقط وid صفر يبقي معرّف الأساس.
        let google = brave_google(&base);
        assert_eq!(google.keyword, ":g");
        assert_eq!(google.name, "Base");
        assert_eq!(google.id, 999);
        assert_eq!(google.search_url, base.search_url);
        // الوراثة العامة: regulatory وmigrate وsend_x_geo.
        assert_eq!(google.regulatory_extensions, base.regulatory_extensions);
        assert_eq!(google.migrate_to_id, Some(998));
        assert_eq!(google.send_x_geo_header, Some(true));

        // kBraveEngines بترتيب كتابة الأصل وعددها.
        assert_eq!(K_BRAVE_ENGINES.len(), 13);
        assert_eq!(K_BRAVE_ENGINES[0].1, "brave_google");
        assert_eq!(K_BRAVE_ENGINES[12].1, "brave_yahoo_jp");
    }
}
