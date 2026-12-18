// Copyright (c) 2021 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! قاعدة debounce واحدة — ترجمة حرفية لمنطق
//! `components/debounce/core/browser/debounce_rule.{h,cc}` من
//! brave-core 1.104.1، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b`، وفق SPEC-AR.md
//! بنود 14 و15 و16 و17 و18: المحرك Chromium يبقى تحت كما هو،
//! والترجمة مكوّنًا بمكوّن بلا تقريب ولا اختراع، وما لا يُترجم
//! حرفيًا عيب مطابقة صريح. اختباراتها في هذا الملف تعكس
//! `components/debounce/core/browser/test/debounce_rule_unittest.cc`
//! (30 حالة `TEST`) بنفس الترتيب والبيانات والتوقعات، زائد
//! حالات موسومة «مضاف» لفروع لا يغطيها الأصل.
//!
//! ما تُرجم حرفيًا هنا: تعدادا `DebounceAction` و
//! `DebouncePrependScheme` بقيمهما الضمنية وترتيبهما، مفاتيح
//! `debounce.json` السبعة، حدّا الـregex (طول 200 وذاكرة
//! `2 << 11`)، ترتيب تسجيل حقول JSON السبعة، ودوال
//! `ParseDebounceAction` و`ParsePrependScheme` و
//! `GetURLPatternSetFromValue` و`RegisterJSONConverter` و
//! `GetETLDForDebounce` و`IsSameETLDForDebounce` و`ParseRules`
//! و`CheckPrefForRule` و`ValidateAndParsePatternRegex` و`Apply`
//! و`NaivelyExtractHostnameFromUrl` — بالفروع والترتيب والقيم
//! ورسائل `VLOG(1)` نفسها، بما فيها استعمال `param_` لا
//! `pattern` في رسالة فشل مطابقة الـregex كما في الأصل.
//! `CHECK` يقابله `assert!` في كل البناءات و`DCHECK` يقابله
//! `debug_assert!`، بلا خلط بينهما (عيب-02 في تدقيق الموجة
//! الرابعة).
//!
//! ## عيوب مطابقة صريحة (حدود Chromium، بندا 14 و15)
//! كل ما يستدعيه الأصل من خارج brave-core ليس في اللقطة، فلا
//! يُعاد تنفيذه هنا من الذاكرة ولا يُقرَّب: يظهر في واجهة
//! [`ChromiumBoundary`] (و[`crate::pref_service::PrefService`]
//! للـprefs) بأسماء دوال الأصل ووسائطها كما في مواضع
//! الاستدعاء، وتنفيذه الإنتاجي يمرّره حد الربط من Chromium
//! الحقيقي. حتى يقوم الربط لا تنفيذ إنتاجي لهذه الحدود في
//! الحزمة — قدرات قائمة كعيوب صريحة لا محذوفة ولا مختصرة
//! بحجة الخفة أو السرعة (بند 18: الاحتفاظ بكل قدرات Brave
//! الأصلي بلا فقدان أولًا، والسرعة مكسب إضافي بعدها) —
//! فـ`ParseRules` و`Apply` لا يعملان طرفًا لطرف
//! وحدهما؛ اختبارات هذا الملف تستعمل بديل اختبار `cfg(test)`
//! موثقًا في مكانه مبنيًا فقط على حالات اختبار الأصل
//! وتعليقاته، ولا يُقدَّم كترجمة لأي حد. الحدود هي:
//! 1. `GURL` (`url/gurl.h`): التحليل والتقنين و`is_valid` و
//!    `SchemeIsHTTPOrHTTPS` و`scheme`/`host`/`path`/`spec`.
//!    [`Gurl`] هنا لقطة لما يقرأه الأصل فعلًا، يبنيها الحد.
//!    ثابتا `url::kHttpScheme`/`kHttpsScheme` قيمتاهما
//!    `"http"`/`"https"` كما تفرضهما أسماؤهما واختبار الأصل؛
//!    ملف ثوابتهما ليس في اللقطة.
//! 2. `extensions::URLPattern`/`URLPatternSet`
//!    (`extensions/common/url_pattern{,_set}.h`): `Populate`
//!    و`MatchesURL` و`host()` و`CanonicalizeHostForMatching`.
//!    قيمتا `URLPattern::SCHEME_HTTP`/`SCHEME_HTTPS` الرقميتان
//!    ودلالة الوسيط الثالث في `Populate` (يمرَّر `false`
//!    حرفيًا) ليست في اللقطة: يمرَّران كعلمين مسمّيين وقيمة
//!    منطقية بلا اسم مخترع. [`UrlPattern`] لقطة: `host()` كما
//!    يقرأه `ParseRules`، ونص النمط الخام بيانات معتمة للحد.
//! 3. `net::registry_controlled_domains` (`net/base/url_util.h`):
//!    `GetDomainAndRegistry` و`SameDomainOrHost` بمرشح
//!    `EXCLUDE_PRIVATE_REGISTRIES`؛ قائمة النطاقات العامة
//!    (eTLD) نفسها حد شبكة/مكوّنات غير موجود في اللقطة.
//! 4. `base::JSONReader::ReadList` بعلم
//!    `JSON_PARSE_CHROMIUM_EXTENSIONS` و`base::Value`/
//!    `ListValue` و`base::JSONValueConverter<DebounceRule>`
//!    (`base/json/*`، `base/values.h`): [`JsonValue`] تمثيل
//!    لما يستهلكه المحوّل، وقراءة JSON خلف الحد. دلالات
//!    `JSONValueConverter::Convert` نفسها (حقل غائب يُترك
//!    لافتراضيه، حقل حاضر فاشل التحويل يُسقط القاعدة كلها في
//!    `ParseRules`، مفاتيح مجهولة تُتجاهل، قيمة غير نصية لحقل
//!    نصي/مخصص تُفشل التحويل) مستنتجة من
//!    التسجيلات وحالات الاختبار فقط، غير مُتحققة حرفيًا مما
//!    لا يغطيه الاختبار الأصلي. تسجيل الحقول يحدث في مُنشئ
//!    المحوّل كما يُستنتج من اللقطة (لا مستدعٍ صريح لـ
//!    `RegisterJSONConverter` في brave-core كله، و`ParseRules`
//!    يعتمد عليه؛ عيب-81 أُصلح في المراجعة الثانية)، وتكرار
//!    مفتاح في القاموس آخر قيمة تفوز كما في `base::Value::Dict`
//!    (عيب-82). ترتيب مفاتيح القاموس عند القراءة خلف الحد،
//!    ومعالجة الحقول هنا بترتيب
//!    التسجيل؛ إن كان المحوّل الأصلي يعالج بترتيب القاموس
//!    فقد يختلف ترتيب رسائل `VLOG(1)` والكتابة الجزئية عند
//!    فشل حقل لاحق، وهو غير مُتحقق من اللقطة.
//! 5. RE2 (`third_party/re2/src/re2/re2.h`): التجميع بخيار
//!    `max_mem`، و`ok()`، و`NumberOfCapturingGroups()`،
//!    و`Match(UNANCHORED)` بملء مصفوفة نتائج مهيأة سلفًا
//!    (المجموعة غير المطابقة سلسلة فارغة). [`CompiledRegex`]
//!    سطحه كما يستعمله الأصل فقط.
//! 6. `net::GetValueForKeyInQuery` و`base::UnescapeURLComponent`
//!    بأعلام `UnescapeRule` الأربعة (قيمها الرقمية ليست في
//!    اللقطة: تمرَّر أعلامًا مسمّاة) و`base::Base64UrlDecode`
//!    بسياسة `IGNORE_PADDING`.
//! 7. `PrefService::FindPreference` و`Preference::name()` و
//!    `GetValue()->GetBool()` خلف [`crate::pref_service`].
//! 8. `VLOG(1)` و`base::flat_set` و`base::expected` و
//!    `std::unique_ptr`: التسجيل يمرَّر للحد برسائله الحرفية
//!    (مستوى التفعيل والوجهة خلف الحد)، والمجموعة المسطحة
//!    المرتبة `BTreeSet`، والمتوقع `Result`، والملكية
//!    `Vec<DebounceRule>` بقيم لا مؤشرات.
//! 9. مجال النصوص: الأصل `std::string`/`string_view` بايتات
//!    خام؛ هنا `&str`/`String` UTF-8. مدخل غير UTF-8 (قاعدة
//!    JSON أو مسار أو ناتج base64 غير نصي) خارج المجال هنا.
//! 10. مساعدات `base::` النقية الظاهرة العقد في موضعها أُعيد
//!     تنفيذ معناها حرفيًا لا كحد: `RemovePrefix` بعدم حساسية
//!     ASCII للحالة، و`SplitStringPiece` على `":/?"` مع
//!     `KEEP_WHITESPACE` و`SPLIT_WANT_NONEMPTY`، و
//!     `ReplaceSubstringsAfterOffset` من الإزاحة 0، و
//!     `absl::StrFormat("%s://%s", ...)` بصيغة `format!`.
//!     ما خرج عن استعمال الأصل هنا غير مُتحقق.
//!
//! بقية مكوّن debounce لم تُترجم في هذه الموجة ولا تُدّعى:
//! الخدمة والمثبّت (`debounce_service` و
//! `debounce_component_installer` الذي يستدعي `ParseRules` على
//! محتوى مكوّن يُجلب من الشبكة — قائمة القواعد نفسها ليست في
//! اللقطة وتحتاج مقابلًا عندنا، بند 6)، ومخنق التنقل
//! (`content/browser`)، و`core/common` (features/pref_names)،
//! وجسر iOS.

use std::collections::BTreeSet;

use crate::pref_service::PrefService;

// debounce.json keys (الأصل: namespace مجهول في .cc).
const K_INCLUDE: &str = "include";
const K_EXCLUDE: &str = "exclude";
const K_ACTION: &str = "action";
const K_PREPEND_SCHEME: &str = "prepend_scheme";
const K_PARAM: &str = "param";
const K_PREF: &str = "pref";
const K_REDIRECT_URL_TEMPLATE: &str = "redirect_url_template";

// Max memory per regex: 4kb. This is just an upper bound
// (تعليق الأصل؛ القيمة `2 << 11` = 4096).
const K_MAX_MEMORY_PER_REGEX_PATTERN: i64 = 2 << 11;

// Max length of regex pattern
// RE2 is O(n) for input string of length n
// (https://github.com/google/re2/wiki/WhyRE2)
// Max size of a URL is capped anyway.
// Also cap the length of regex pattern to be extra safe
// (تعليق الأصل).
const K_MAX_LENGTH_REGEX_PATTERN: i64 = 200;

/// مقابل `debounce::DebounceAction` في الأصل: القيم الضمنية
/// 0..=4 بترتيب الإعلان نفسه، والافتراضي `DebounceNoAction`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(i32)]
pub enum DebounceAction {
    #[default]
    DebounceNoAction = 0,
    DebounceRedirectToParam = 1,
    DebounceRegexPath = 2,
    DebounceBase64DecodeAndRedirectToParam = 3,
    DebounceRegexPathTemplate = 4,
}

/// مقابل `debounce::DebouncePrependScheme` في الأصل: القيم
/// الضمنية 0..=2 بترتيب الإعلان نفسه، والافتراضي
/// `DebounceNoSchemePrepend`. الأصل يفحصه كقيمة منطقية
/// (`if (prepend_scheme_ && ...)`) أي غير الصفر؛ هنا المقارنة
/// الصريحة بـ`DebounceNoSchemePrepend` في المواضع نفسها.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(i32)]
pub enum DebouncePrependScheme {
    #[default]
    DebounceNoSchemePrepend = 0,
    DebounceSchemePrependHttp = 1,
    DebounceSchemePrependHttps = 2,
}

/// لقطة `GURL` كما يقرأها الأصل فعلًا (`is_valid` و
/// `SchemeIsHTTPOrHTTPS` و`scheme()` و`host()` و`path()` و
/// `spec()`): يبنيها حد Chromium عند تحليل نص، ولا تحليل
/// روابط في هذه الوحدة (عيب مطابقة 1 في رأس الملف).
/// الافتراضي يقابل `GURL()` الفارغ في الاختبار الأصلي:
/// `spec` فارغة وغير صالح.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Gurl {
    spec: String,
    is_valid: bool,
    scheme_is_http_or_https: bool,
    scheme: String,
    host: String,
    path: String,
}

impl Gurl {
    /// بناء لقطة من مكوّنات محللة عند حد الربط فقط؛ لا يتحقق
    /// من شيء ولا يقنّن، كما أن `GURL` نفسه خلف الحد.
    pub fn from_boundary_parts(
        spec: String,
        is_valid: bool,
        scheme_is_http_or_https: bool,
        scheme: String,
        host: String,
        path: String,
    ) -> Self {
        Self {
            spec,
            is_valid,
            scheme_is_http_or_https,
            scheme,
            host,
            path,
        }
    }

    /// مقابل `GURL::spec()`.
    pub fn spec(&self) -> &str {
        &self.spec
    }

    /// مقابل `GURL::is_valid()`.
    pub fn is_valid(&self) -> bool {
        self.is_valid
    }

    /// مقابل `GURL::SchemeIsHTTPOrHTTPS()`.
    pub fn scheme_is_http_or_https(&self) -> bool {
        self.scheme_is_http_or_https
    }

    /// مقابل `GURL::scheme()`.
    pub fn scheme(&self) -> &str {
        &self.scheme
    }

    /// مقابل `GURL::host()`.
    pub fn host(&self) -> &str {
        &self.host
    }

    /// مقابل `GURL::path()`.
    pub fn path(&self) -> &str {
        &self.path
    }
}

/// لقطة `extensions::URLPattern` كما يستهلكها الأصل: `host()`
/// في `ParseRules`، ونص النمط الخام بيانات معتمة يعيدها الحد
/// عند `Populate` ويستهلكها عند `MatchesURL` (عيب مطابقة 2).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UrlPattern {
    host: String,
    raw_pattern: String,
}

impl UrlPattern {
    /// بناء لقطة عند حد الربط فقط.
    pub fn from_boundary_parts(host: String, raw_pattern: String) -> Self {
        Self { host, raw_pattern }
    }

    /// مقابل `URLPattern::host()`.
    pub fn host(&self) -> &str {
        &self.host
    }

    /// نص النمط كما ورد في قائمة القواعد؛ معتم لهذه الوحدة.
    pub fn raw_pattern(&self) -> &str {
        &self.raw_pattern
    }
}

/// مقابل `extensions::URLPatternSet`: مجموعة أنماط يملؤها
/// الحد بـ`Populate` ويطابقها بـ`MatchesURL`؛ هنا حاوية
/// اللقطات بترتيب الإدراج نفسه الذي يعيده الحد.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct UrlPatternSet {
    patterns: Vec<UrlPattern>,
}

impl UrlPatternSet {
    /// بناء من أنماط محللة عند حد الربط فقط.
    pub fn from_boundary_patterns(patterns: Vec<UrlPattern>) -> Self {
        Self { patterns }
    }

    /// الأنماط بترتيبها، مقابل تكرار الأصل
    /// `for (const URLPattern& pattern : rule->include_pattern_set())`.
    pub fn patterns(&self) -> &[UrlPattern] {
        &self.patterns
    }
}

/// علما `URLPattern::SCHEME_HTTP | URLPattern::SCHEME_HTTPS`
/// كما يمرَّران إلى `Populate`؛ قيمتاهما الرقميتان ليستا في
/// اللقطة فلا تُخترعان (عيب مطابقة 2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UrlPatternSchemes {
    pub http: bool,
    pub https: bool,
}

/// مقابل `net::registry_controlled_domains::PrivateRegistryFilter`
/// بالقيمة الوحيدة التي يستعملها الأصل.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PrivateRegistryFilter {
    ExcludePrivateRegistries,
}

/// مقابل علم `base::JSON_PARSE_CHROMIUM_EXTENSIONS` الذي
/// يمرَّر إلى `JSONReader::ReadList` في الأصل.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JsonParseOptions {
    ChromiumExtensions,
}

/// مقابل `base::Base64UrlDecodePolicy::IGNORE_PADDING`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Base64UrlDecodePolicy {
    IgnorePadding,
}

/// أعلام `base::UnescapeRule` الأربعة التي يجمعها الأصل بـ`|`
/// في موضع الاستدعاء الوحيد؛ قيمها الرقمية ليست في اللقطة
/// (عيب مطابقة 6).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UnescapeRules {
    pub spaces: bool,
    pub path_separators: bool,
    pub url_special_chars_except_path_separators: bool,
    pub replace_plus_with_space: bool,
}

/// تمثيل `base::Value` لما يستهلكه محوّل JSON في هذه الوحدة
/// فقط: قائمة في الجذر وفي `include`/`exclude`، وقاموس لكل
/// قاعدة، ونصوص للحقول. بقية الأنواع `Other` لأن الأصل لا
/// يقرأ منها شيئًا هنا إلا فشل التحويل (عيب مطابقة 4).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum JsonValue {
    String(String),
    List(Vec<JsonValue>),
    Dict(Vec<(String, JsonValue)>),
    Other,
}

impl JsonValue {
    /// مقابل `base::Value::is_list()`.
    pub fn is_list(&self) -> bool {
        matches!(self, JsonValue::List(_))
    }

    /// مقابل `base::Value::GetList()`؛ `None` هنا بدل انهيار
    /// الأصل عند نوع خاطئ، والمستدعي الوحيد يعالج `None`
    /// بإرجاع `false` كما يفعل الأصل عند `!is_list()`
    /// (`debounce_rule.cc:127-135`، بند 20).
    pub fn get_list(&self) -> Option<&[JsonValue]> {
        match self {
            JsonValue::List(list) => Some(list),
            _ => None,
        }
    }
}

/// سطح `re2::RE2` كما يستعمله `ValidateAndParsePatternRegex`
/// فقط، بترتيب استدعاءاته: `ok()` ثم
/// `NumberOfCapturingGroups()` ثم `Match` غير المثبت الذي
/// يملأ مصفوفة نتائج مهيأة سلفًا بحجم عدد المجموعات + 1
/// (المجموعة غير المطابقة سلسلة فارغة). التجميع نفسه خلف
/// [`ChromiumBoundary::compile_regex`] بخيار `max_mem`.
pub trait CompiledRegex {
    /// مقابل `RE2::ok()`.
    fn ok(&self) -> bool;
    /// مقابل `RE2::NumberOfCapturingGroups()`.
    fn number_of_capturing_groups(&self) -> i32;
    /// مقابل `RE2::Match(path, 0, path.size(), RE2::UNANCHORED,
    /// match_results.data(), match_results.size())`.
    fn match_unanchored(&self, path: &str, match_results: &mut [String]) -> bool;
}

/// حدود Chromium التي يستدعيها `debounce_rule.cc`، بأسماء
/// دوال الأصل ووسائط مواضع الاستدعاء. تنفيذها الحقيقي في
/// طبقة Chromium تحتنا (بند 14)؛ لا تنفيذ إنتاجي لها في هذه
/// الوحدة، وأي تنفيذ يمرّره حد الربط يجب أن يكون دوال
/// Chromium نفسها لا تقريبًا لها (بند 15). تفصيل كل حد وعيبه
/// في رأس الملف.
pub trait ChromiumBoundary {
    /// مقابل `VLOG(1) << message`؛ الرسالة حرفية من موضعها،
    /// والتفعيل والوجهة خلف الحد.
    fn vlog1(&self, message: &str);
    /// مقابل مُنشئ `GURL(spec)` وتحليله وتقنينه.
    fn parse_gurl(&self, spec: &str) -> Gurl;
    /// مقابل `URLPattern::CanonicalizeHostForMatching(host)`.
    fn canonicalize_host_for_matching(&self, host: &str) -> String;
    /// مقابل `net::registry_controlled_domains::GetDomainAndRegistry`.
    fn get_domain_and_registry(&self, host: &str, filter: PrivateRegistryFilter) -> String;
    /// مقابل `net::registry_controlled_domains::SameDomainOrHost`.
    fn same_domain_or_host(&self, url1: &Gurl, url2: &Gurl, filter: PrivateRegistryFilter) -> bool;
    /// مقابل `URLPatternSet::Populate(list, valid_schemes, false,
    /// &error)`: الوسيط الثالث يمرَّر `false` حرفيًا ودلالته
    /// ليست في اللقطة فلا اسم مخترع له هنا.
    fn populate_url_pattern_set(
        &self,
        result: &mut UrlPatternSet,
        list: &[JsonValue],
        valid_schemes: UrlPatternSchemes,
        third_argument: bool,
        error: &mut String,
    ) -> bool;
    /// مقابل `URLPatternSet::MatchesURL(url)`.
    fn url_pattern_set_matches_url(&self, set: &UrlPatternSet, url: &Gurl) -> bool;
    /// مقابل `base::JSONReader::ReadList(contents, options)`:
    /// `None` مقابل `std::nullopt` عند فشل القراءة أو جذر غير
    /// قائمة.
    fn json_reader_read_list(
        &self,
        contents: &str,
        options: JsonParseOptions,
    ) -> Option<Vec<JsonValue>>;
    /// مقابل `re2::RE2(pattern, options)` مع
    /// `options.set_max_mem(max_mem)`.
    fn compile_regex(&self, pattern: &str, max_mem: i64) -> Box<dyn CompiledRegex>;
    /// مقابل `base::UnescapeURLComponent(value, rules)`.
    fn unescape_url_component(&self, value: &str, rules: UnescapeRules) -> String;
    /// مقابل `net::GetValueForKeyInQuery(url, key, &out)`.
    fn get_value_for_key_in_query(&self, url: &Gurl, key: &str, out: &mut String) -> bool;
    /// مقابل `base::Base64UrlDecode(input, policy, &out)`؛
    /// الأصل يمرّر السلسلة نفسها مدخلًا ومخرجًا، وهنا تُنسخ
    /// قبل الاستدعاء لاستحالة الاقتراضين معًا في Rust.
    fn base64_url_decode(
        &self,
        input: &str,
        policy: Base64UrlDecodePolicy,
        out: &mut String,
    ) -> bool;
}

/// عضو `DebounceRule` الذي يسجّله `RegisterJSONConverter`
/// لحقل JSON؛ الأصل يمرّر مؤشر عضو، وهنا تعداد مسمّى بأسماء
/// الأعضاء نفسها.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DebounceRuleMember {
    IncludePatternSet,
    ExcludePatternSet,
    Action,
    PrependScheme,
    Param,
    Pref,
    RedirectUrlTemplate,
}

/// نوع تسجيل الحقل كما في الأصل: `RegisterCustomValueField`
/// أو `RegisterCustomField` أو `RegisterStringField`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RegisteredFieldKind {
    CustomValueUrlPatternSet,
    CustomDebounceAction,
    CustomPrependScheme,
    String,
}

/// تسجيل حقل واحد في [`JsonValueConverterDebounceRule`]،
/// بمفتاح JSON والعضو ونوع التسجيل كما في الأصل.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RegisteredField {
    pub key: &'static str,
    pub member: DebounceRuleMember,
    pub kind: RegisteredFieldKind,
}

/// مقابل `base::JSONValueConverter<DebounceRule>`: قائمة
/// التسجيلات بترتيب `RegisterJSONConverter`، وتحويل قاموس
/// قاعدة واحدة. دلالات التحويل غير الموجودة في اللقطة موثقة
/// عيبًا في رأس الملف (عيب 4).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JsonValueConverterDebounceRule {
    fields: Vec<RegisteredField>,
}

impl JsonValueConverterDebounceRule {
    /// مقابل مُنشئ `base::JSONValueConverter<DebounceRule>` في
    /// الأصل: التسجيلات السبعة تتم في الإنشاء نفسه (لا مستدعٍ
    /// صريح لـ`RegisterJSONConverter` في لقطة brave-core،
    /// و`ParseRules` يعتمد على محوّل مبني افتراضيًا؛ عيب-81).
    pub fn new() -> Self {
        let mut converter = Self { fields: Vec::new() };
        DebounceRule::register_json_converter(&mut converter);
        converter
    }

    fn register_field(&mut self, field: RegisteredField) {
        // التسجيل بمفتاح موجود يستبدل تسجيله ولا يكرره، فإعادة
        // `RegisterJSONConverter` على المحوّل نفسه لا تضاعف
        // المعالجة ولا رسائل VLOG (عيب-81).
        if let Some(existing) = self.fields.iter_mut().find(|f| f.key == field.key) {
            *existing = field;
        } else {
            self.fields.push(field);
        }
    }

    /// مقابل `RegisterCustomValueField<URLPatternSet>(key,
    /// member, GetURLPatternSetFromValue)`.
    pub fn register_custom_value_field_url_pattern_set(
        &mut self,
        key: &'static str,
        member: DebounceRuleMember,
    ) {
        self.register_field(RegisteredField {
            key,
            member,
            kind: RegisteredFieldKind::CustomValueUrlPatternSet,
        });
    }

    /// مقابل `RegisterCustomField<DebounceAction>(key, member,
    /// &ParseDebounceAction)`.
    pub fn register_custom_field_debounce_action(
        &mut self,
        key: &'static str,
        member: DebounceRuleMember,
    ) {
        self.register_field(RegisteredField {
            key,
            member,
            kind: RegisteredFieldKind::CustomDebounceAction,
        });
    }

    /// مقابل `RegisterCustomField<DebouncePrependScheme>(key,
    /// member, &ParsePrependScheme)`.
    pub fn register_custom_field_prepend_scheme(
        &mut self,
        key: &'static str,
        member: DebounceRuleMember,
    ) {
        self.register_field(RegisteredField {
            key,
            member,
            kind: RegisteredFieldKind::CustomPrependScheme,
        });
    }

    /// مقابل `RegisterStringField(key, member)`.
    pub fn register_string_field(&mut self, key: &'static str, member: DebounceRuleMember) {
        self.register_field(RegisteredField {
            key,
            member,
            kind: RegisteredFieldKind::String,
        });
    }

    /// التسجيلات بترتيب إضافتها.
    pub fn fields(&self) -> &[RegisteredField] {
        &self.fields
    }

    /// مقابل `converter.Convert(value, rule)`: يمرّ على
    /// التسجيلات بترتيبها؛ الحقل الغائب يترك العضو لافتراضيه،
    /// والحاضر يُحوَّل بنوع تسجيله وأي فشل يفشل التحويل كله
    /// (فيُسقط `ParseRules` القاعدة)، والمفاتيح المجهولة
    /// تُتجاهل. قيمة غير قاموس تفشل. هذه الدلالات مستنتجة
    /// وغير مُتحققة حرفيًا مما لا يغطيه اختبار الأصل (عيب 4).
    pub fn convert(
        &self,
        value: &JsonValue,
        rule: &mut DebounceRule,
        boundary: &dyn ChromiumBoundary,
    ) -> bool {
        let JsonValue::Dict(dict) = value else {
            return false;
        };
        for field in &self.fields {
            let Some((_, field_value)) = dict.iter().rev().find(|(key, _)| key == field.key) else {
                continue;
            };
            let converted = match field.kind {
                RegisteredFieldKind::CustomValueUrlPatternSet => {
                    let result = match field.member {
                        DebounceRuleMember::IncludePatternSet => &mut rule.include_pattern_set,
                        DebounceRuleMember::ExcludePatternSet => &mut rule.exclude_pattern_set,
                        _ => return false,
                    };
                    DebounceRule::get_url_pattern_set_from_value(field_value, result, boundary)
                }
                RegisteredFieldKind::CustomDebounceAction => {
                    let JsonValue::String(text) = field_value else {
                        return false;
                    };
                    DebounceRule::parse_debounce_action(text, &mut rule.action, boundary)
                }
                RegisteredFieldKind::CustomPrependScheme => {
                    let JsonValue::String(text) = field_value else {
                        return false;
                    };
                    DebounceRule::parse_prepend_scheme(text, &mut rule.prepend_scheme, boundary)
                }
                RegisteredFieldKind::String => {
                    let JsonValue::String(text) = field_value else {
                        return false;
                    };
                    match field.member {
                        DebounceRuleMember::Param => rule.param.clone_from(text),
                        DebounceRuleMember::Pref => rule.pref.clone_from(text),
                        DebounceRuleMember::RedirectUrlTemplate => {
                            rule.redirect_url_template.clone_from(text)
                        }
                        _ => return false,
                    }
                    true
                }
            };
            if !converted {
                return false;
            }
        }
        true
    }
}

impl Default for JsonValueConverterDebounceRule {
    fn default() -> Self {
        Self::new()
    }
}

// Extract the host from |url| using a simple parsing algorithm
// WARNING: this is a special-purpose function whose output should not be used.
// (تعليق الأصل حرفيًا.)
fn naively_extract_hostname_from_url(url: &str, boundary: &dyn ChromiumBoundary) -> String {
    // CHECK(GURL(url).SchemeIsHTTPOrHTTPS()) في الأصل: إيقاف
    // فوري في كل البناءات (بند 19)، وتحليل GURL خلف الحد.
    // الفرع مستحيل من المستدعي الوحيد `Apply`: يفحص قبلها أن
    // `new_url` صالح ومخططه HTTP/HTTPS، والنص الممرَّر هنا هو
    // نفسه الذي بُني منه `new_url`.
    assert!(boundary.parse_gurl(url).scheme_is_http_or_https());

    const K_HTTPS: &str = "https://";
    const K_HTTP: &str = "http://";

    // الأصل (`debounce_rule.cc:61-67`): إزالة بادئة HTTPS،
    // وعند غيابها إزالة HTTP مع `.value_or(url)` — فالنتيجة
    // قيمة دائمًا بلا فك اختياري. الـmatch هنا هو البنية
    // نفسها (بند 20: لا expect بلا مقابل إيقاف في الأصل).
    let url_without_schema = match remove_prefix_case_insensitive_ascii(url, K_HTTPS) {
        Some(without_https) => without_https,
        None => remove_prefix_case_insensitive_ascii(url, K_HTTP).unwrap_or(url),
    };

    // Split on :, /, ? to separate hostname from port/path/query.
    // Known limitation: this will not work properly with origins which consist
    // of IPv6 hostnames.
    // (تعليق الأصل حرفيًا؛ التقسيم KEEP_WHITESPACE و
    // SPLIT_WANT_NONEMPTY كما في موضع الاستدعاء.)
    let mut parts = url_without_schema
        .split([':', '/', '?'])
        .filter(|part| !part.is_empty());
    let Some(first) = parts.next() else {
        return String::new();
    };

    first.to_string()
}

/// مقابل `base::RemovePrefix(url, prefix,
/// base::CompareCase::INSENSITIVE_ASCII)` لما يستعمله الأصل
/// هنا فقط: بادئة ASCII تُقارن بلا حساسية لحالة ASCII.
fn remove_prefix_case_insensitive_ascii<'a>(url: &'a str, prefix: &str) -> Option<&'a str> {
    let head = url.get(..prefix.len())?;
    if head.eq_ignore_ascii_case(prefix) {
        Some(&url[prefix.len()..])
    } else {
        None
    }
}

/// مقابل `base::ReplaceSubstringsAfterOffset(&s, 0, find,
/// replace)` لما يستعمله الأصل هنا فقط: استبدال كل وقوع بعد
/// الإزاحة، بالتتابع الذي يستدعيه الأصل لكل placeholder.
fn replace_substrings_after_offset(s: &mut String, offset: usize, find: &str, replace: &str) {
    let tail = s[offset..].replace(find, replace);
    s.truncate(offset);
    s.push_str(&tail);
}

/// مقابل `debounce::DebounceRule` في الأصل: الأعضاء السبعة
/// بترتيب إعلانها، والافتراضيان `kDebounceNoAction` و
/// `kDebounceNoSchemePrepend` من مُنشئ الأصل.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DebounceRule {
    include_pattern_set: UrlPatternSet,
    exclude_pattern_set: UrlPatternSet,
    action: DebounceAction,
    prepend_scheme: DebouncePrependScheme,
    param: String,
    pref: String,
    redirect_url_template: String,
}

impl DebounceRule {
    /// مقابل `DebounceRule::DebounceRule()` في الأصل.
    pub fn new() -> Self {
        Self::default()
    }

    // static
    /// مقابل `DebounceRule::ParseDebounceAction(value, field)`:
    /// عند قيمة مجهولة يبقى `field` كما هو ويرجع `false`،
    /// بترتيب فروع الأصل نفسه.
    pub fn parse_debounce_action(
        value: &str,
        field: &mut DebounceAction,
        boundary: &dyn ChromiumBoundary,
    ) -> bool {
        if value == "redirect" {
            *field = DebounceAction::DebounceRedirectToParam;
        } else if value == "base64,redirect" {
            *field = DebounceAction::DebounceBase64DecodeAndRedirectToParam;
        } else if value == "regex-path" {
            *field = DebounceAction::DebounceRegexPath;
        } else if value == "regex-path-template" {
            *field = DebounceAction::DebounceRegexPathTemplate;
        } else {
            boundary.vlog1(&format!("Found unknown debouncing action: {value}"));
            return false;
        }
        true
    }

    // static
    /// مقابل `DebounceRule::ParsePrependScheme(value, field)`:
    /// عند قيمة مجهولة يبقى `field` كما هو ويرجع `false`.
    pub fn parse_prepend_scheme(
        value: &str,
        field: &mut DebouncePrependScheme,
        boundary: &dyn ChromiumBoundary,
    ) -> bool {
        if value == "http" {
            *field = DebouncePrependScheme::DebounceSchemePrependHttp;
        } else if value == "https" {
            *field = DebouncePrependScheme::DebounceSchemePrependHttps;
        } else {
            boundary.vlog1(&format!("Found unknown scheme: {value}"));
            return false;
        }
        true
    }

    // static
    /// مقابل `DebounceRule::GetURLPatternSetFromValue(value,
    /// result)`: غير القائمة يفشل فورًا، و`Populate` خلف الحد
    /// بمخططي HTTP وHTTPS فقط والوسيط الثالث `false` حرفيًا.
    pub fn get_url_pattern_set_from_value(
        value: &JsonValue,
        result: &mut UrlPatternSet,
        boundary: &dyn ChromiumBoundary,
    ) -> bool {
        // الأصل (`debounce_rule.cc:127-135`): `!is_list()`
        // يرجع false، ثم `GetList()` بعد الفحص. `if let`
        // هنا هو الحارس نفسه بلا expect (بند 20).
        let Some(list) = value.get_list() else {
            return false;
        };
        // Debouncing only affects HTTP or HTTPS URLs, regardless of how the rules are
        // written. (Also, don't write rules for other URL schemes, because they won't
        // work and you're just wasting everyone's time.)
        // (تعليق الأصل حرفيًا.)
        let mut error = String::new();
        let valid = boundary.populate_url_pattern_set(
            result,
            list,
            UrlPatternSchemes {
                http: true,
                https: true,
            },
            false,
            &mut error,
        );
        if !valid {
            boundary.vlog1(&error);
        }
        valid
    }

    // static
    /// مقابل `DebounceRule::RegisterJSONConverter(converter)`:
    /// التسجيلات السبعة بترتيب الأصل نفسه.
    pub fn register_json_converter(converter: &mut JsonValueConverterDebounceRule) {
        converter.register_custom_value_field_url_pattern_set(
            K_INCLUDE,
            DebounceRuleMember::IncludePatternSet,
        );
        converter.register_custom_value_field_url_pattern_set(
            K_EXCLUDE,
            DebounceRuleMember::ExcludePatternSet,
        );
        converter.register_custom_field_debounce_action(K_ACTION, DebounceRuleMember::Action);
        converter.register_custom_field_prepend_scheme(
            K_PREPEND_SCHEME,
            DebounceRuleMember::PrependScheme,
        );
        converter.register_string_field(K_PARAM, DebounceRuleMember::Param);
        converter.register_string_field(K_PREF, DebounceRuleMember::Pref);
        converter.register_string_field(
            K_REDIRECT_URL_TEMPLATE,
            DebounceRuleMember::RedirectUrlTemplate,
        );
    }

    // static
    // All eTLD+1 calculations for debouncing should flow through here so they
    // are consistent in their private registries configuration.
    // (تعليق الأصل حرفيًا.)
    /// مقابل `DebounceRule::GetETLDForDebounce(host)`: تقنين
    /// المضيف للمطابقة ثم eTLD+1 باستبعاد السجلات الخاصة،
    /// وكلاهما خلف الحد.
    pub fn get_etld_for_debounce(host: &str, boundary: &dyn ChromiumBoundary) -> String {
        let host_piece = boundary.canonicalize_host_for_matching(host);
        boundary
            .get_domain_and_registry(&host_piece, PrivateRegistryFilter::ExcludePrivateRegistries)
    }

    // static
    /// مقابل `DebounceRule::IsSameETLDForDebounce(url1, url2)`.
    pub fn is_same_etld_for_debounce(
        url1: &Gurl,
        url2: &Gurl,
        boundary: &dyn ChromiumBoundary,
    ) -> bool {
        boundary.same_domain_or_host(url1, url2, PrivateRegistryFilter::ExcludePrivateRegistries)
    }

    // static
    /// مقابل `DebounceRule::ParseRules(contents)`: محتوى فارغ
    /// أو JSON لا يُقرأ قائمة خطأ بنص الأصل نفسه؛ كل عنصر
    /// يُحوَّل وقاعدة فاشلة التحويل تُتخطى، ومضيفو أنماط
    /// `include` غير الفارغة يُجمع eTLD+1 غير الفارغ لهم في
    /// مجموعة مرتبة، بترتيب الأصل نفسه.
    pub fn parse_rules(
        contents: &str,
        boundary: &dyn ChromiumBoundary,
    ) -> Result<(Vec<DebounceRule>, BTreeSet<String>), String> {
        if contents.is_empty() {
            return Err("Could not obtain debounce configuration".to_string());
        }
        let root = boundary.json_reader_read_list(contents, JsonParseOptions::ChromiumExtensions);
        let Some(root) = root else {
            return Err("Failed to parse debounce configuration".to_string());
        };

        let mut rules: Vec<DebounceRule> = Vec::new();
        let mut hosts: BTreeSet<String> = BTreeSet::new();
        // التسجيلات السبعة في مُنشئ المحوّل كما في الأصل
        // (عيب-81 في المراجعة الثانية).
        let converter = JsonValueConverterDebounceRule::new();
        for it in &root {
            let mut rule = DebounceRule::new();
            if !converter.convert(it, &mut rule, boundary) {
                continue;
            }
            for pattern in rule.include_pattern_set().patterns() {
                if !pattern.host().is_empty() {
                    let etldp1 = DebounceRule::get_etld_for_debounce(pattern.host(), boundary);
                    if !etldp1.is_empty() {
                        hosts.insert(etldp1);
                    }
                }
            }
            rules.push(rule);
        }
        Ok((rules, hosts))
    }

    /// مقابل `DebounceRule::include_pattern_set()`.
    pub fn include_pattern_set(&self) -> &UrlPatternSet {
        &self.include_pattern_set
    }

    fn check_pref_for_rule(
        &self,
        prefs: Option<&dyn PrefService>,
        boundary: &dyn ChromiumBoundary,
    ) -> bool {
        // Check pref specified in rules, if any
        if !self.pref.is_empty() {
            // قرار عقد موثق (بند 20، موضع د): الأصل
            // (`debounce_rule.cc:218`) يفك مؤشر `prefs` بلا
            // فحص وبلا CHECK، فغياب الخدمة UB/انهيار موضعي
            // لا إيقاف CHECK موثق، بينما غياب الـpref نفسه
            // معالَج في `:219-222` بـVLOG وإرجاع false. لذا
            // لا abort مخترع هنا: `None` للخدمة يُعامل
            // كـpref غير صالح بنفس رسالة الأصل وإرجاعه،
            // وبلا pref لا يُلمس المؤشر أصلًا كما في `:217`.
            let Some(prefs) = prefs else {
                boundary.vlog1(&format!(
                    "Pref specified in debounce.json not valid: {}",
                    self.pref
                ));
                return false;
            };
            let pref = prefs.find_preference(&self.pref);
            let Some(pref) = pref else {
                boundary.vlog1(&format!(
                    "Pref specified in debounce.json not valid: {}",
                    self.pref
                ));
                return false;
            };
            if !pref.bool_value {
                boundary.vlog1(&format!(
                    "Pref {} specified in debounce.json is false",
                    pref.name
                ));
                return false;
            }
        }
        true
    }

    fn validate_and_parse_pattern_regex(
        &self,
        pattern: &str,
        path: &str,
        captured_groups: &mut Vec<String>,
        boundary: &dyn ChromiumBoundary,
    ) -> bool {
        if pattern.len() as i64 > K_MAX_LENGTH_REGEX_PATTERN {
            boundary.vlog1(&format!(
                "Debounce regex pattern exceeds max length: {K_MAX_LENGTH_REGEX_PATTERN}"
            ));
            return false;
        }
        let pattern_regex = boundary.compile_regex(pattern, K_MAX_MEMORY_PER_REGEX_PATTERN);

        if !pattern_regex.ok() {
            boundary.vlog1(&format!(
                "Debounce rule has param: {pattern} which is an invalid regex pattern"
            ));
            return false;
        }
        if pattern_regex.number_of_capturing_groups() < 1 {
            boundary.vlog1(&format!(
                "Debounce rule has param: {pattern} which captures < 1 groups"
            ));
            return false;
        }

        // Get matching capture groups by applying regex to the path
        let number_of_capturing_groups = (pattern_regex.number_of_capturing_groups() + 1) as usize;
        let mut match_results: Vec<String> = vec![String::new(); number_of_capturing_groups];

        if !pattern_regex.match_unanchored(path, &mut match_results) {
            // الأصل يطبع param_ هنا لا pattern؛ محفوظ كما هو.
            boundary.vlog1(&format!(
                "Debounce rule with param: {} was unable to capture string",
                self.param
            ));
            return false;
        }

        // This will always be at least 2: the first one is the full match.
        // DCHECK_GT في الأصل (بند 19): مستحيل لأن عدد المجموعات
        // فُحص >= 1 أعلاه والحجم = العدد + 1، وRE2 ثابت بعد
        // التجميع؛ debug فقط كما في الأصل.
        debug_assert!(match_results.len() > 1);

        // Populate captured_groups with individual captures (skip the full match).
        captured_groups.clear();
        for result in match_results.iter().skip(1) {
            captured_groups.push(result.clone());
        }

        true
    }

    /// مقابل `DebounceRule::Apply(original_url, final_url,
    /// prefs)`: بترتيب فحوص الأصل نفسه — فعل معروف، استبعاد،
    /// تضمين، pref، استخراج بالـregex على المسار فقط أو من
    /// بارامتر الاستعلام (مع فك base64 عند فعله)، قالب
    /// `$1..$9` عند فعله، فك ترميز، قاعدة `prepend_scheme`
    /// (رابط صالح معها خطأ في القاعدة)، ثم حواجز الأمان:
    /// رابط صالح HTTP/HTTPS، لا إعادة لنفس eTLD+1، مضيف
    /// الاستخراج الساذج يطابق مضيف `GURL`، وeTLD+1 وجهة غير
    /// فارغ. عند أي فشل يبقى `final_url` كما هو كما في الأصل.
    pub fn apply(
        &self,
        original_url: &Gurl,
        final_url: &mut Gurl,
        prefs: Option<&dyn PrefService>,
        boundary: &dyn ChromiumBoundary,
    ) -> bool {
        // Unknown actions always return false, to allow for future updates to the
        // rules file which may be pushed to users before a new version of the code
        // that parses it.
        if self.action != DebounceAction::DebounceRedirectToParam
            && self.action != DebounceAction::DebounceBase64DecodeAndRedirectToParam
            && self.action != DebounceAction::DebounceRegexPath
            && self.action != DebounceAction::DebounceRegexPathTemplate
        {
            return false;
        }
        // If URL matches an explicitly excluded pattern, this rule does not apply.
        if boundary.url_pattern_set_matches_url(&self.exclude_pattern_set, original_url) {
            return false;
        }
        // If URL does not match an explicitly included pattern, this rule does not
        // apply.
        if !boundary.url_pattern_set_matches_url(&self.include_pattern_set, original_url) {
            return false;
        }

        if !self.check_pref_for_rule(prefs, boundary) {
            return false;
        }

        let mut unescaped_value = String::new();

        if self.action == DebounceAction::DebounceRegexPath
            || self.action == DebounceAction::DebounceRegexPathTemplate
        {
            // Important: Apply param regex to ONLY the path of original URL.
            let path = original_url.path();

            let mut captured_groups: Vec<String> = Vec::new();
            if !self.validate_and_parse_pattern_regex(
                &self.param,
                path,
                &mut captured_groups,
                boundary,
            ) {
                boundary.vlog1("Debounce regex parsing failed");
                return false;
            }

            // Build extracted value from regex captures.
            if self.action == DebounceAction::DebounceRegexPathTemplate {
                // Placeholders are $1..$9, so reject regexes with >9 capture groups.
                if captured_groups.len() > 9 {
                    boundary.vlog1(&format!(
                        "Debounce redirect_url: regex has {} capture groups, maximum is 9",
                        captured_groups.len()
                    ));
                    return false;
                }
                // Collect placeholders referenced in the template.
                let template_bytes = self.redirect_url_template.as_bytes();
                let mut placeholders: BTreeSet<usize> = BTreeSet::new();
                let mut j = 0;
                while j + 1 < template_bytes.len() {
                    if template_bytes[j] == b'$'
                        && template_bytes[j + 1] >= b'1'
                        && template_bytes[j + 1] <= b'9'
                    {
                        placeholders.insert((template_bytes[j + 1] - b'0') as usize);
                    }
                    j += 1;
                }
                // Reject if placeholders don't match capture groups exactly.
                for i in 1..=captured_groups.len() {
                    if !placeholders.remove(&i) {
                        boundary.vlog1(&format!(
                            "Debounce redirect_url: capture group ${i} has no placeholder in template"
                        ));
                        return false;
                    }
                }
                // الأصل (`debounce_rule.cc:342-347`): حارس
                // `!placeholders.empty()` ثم `*placeholders.begin()`.
                // `if let Some(first)` هو الحارس نفسه بلا expect
                // (بند 20: لا إيقاف بلا مقابل في الأصل).
                if let Some(first) = placeholders.iter().next() {
                    boundary.vlog1(&format!(
                        "Debounce redirect_url: placeholder ${first} has no corresponding capture group"
                    ));
                    return false;
                }
                // Substitute $1..$N placeholders in the redirect_url template.
                unescaped_value.clone_from(&self.redirect_url_template);
                for (i, group) in captured_groups.iter().enumerate() {
                    let placeholder = ['$', (b'1' + i as u8) as char].iter().collect::<String>();
                    replace_substrings_after_offset(&mut unescaped_value, 0, &placeholder, group);
                }
            } else {
                // action_ == kDebounceRegexPath (existing behavior).
                // Concatenate captures.
                for group in &captured_groups {
                    if !group.is_empty() {
                        unescaped_value.push_str(group);
                    }
                }
            }

            // Unescape the URL
            // This is identical to QueryIterator::GetUnescapedValue() in url_util.cc,
            // which is what is used for query parameters when we call
            // net::GetValueForKeyInQuery
            if !unescaped_value.is_empty() {
                unescaped_value = boundary.unescape_url_component(
                    &unescaped_value,
                    UnescapeRules {
                        spaces: true,
                        path_separators: true,
                        url_special_chars_except_path_separators: true,
                        replace_plus_with_space: true,
                    },
                );
            }

            // unescaped_value now has a string; we will check if the captured value is
            // a valid URL down below
        } else {
            if !boundary.get_value_for_key_in_query(original_url, &self.param, &mut unescaped_value)
            {
                return false;
            }
            if self.action == DebounceAction::DebounceBase64DecodeAndRedirectToParam {
                // الأصل يفك في السلسلة نفسها؛ النسخ هنا لقيود
                // الاقتراض في Rust فقط.
                let encoded = unescaped_value.clone();
                if !boundary.base64_url_decode(
                    &encoded,
                    Base64UrlDecodePolicy::IgnorePadding,
                    &mut unescaped_value,
                ) {
                    return false;
                }
            }
        }

        let mut new_url_spec = unescaped_value.clone();
        let mut new_url = boundary.parse_gurl(&new_url_spec);
        // Important: If there is a prepend_scheme in the rule BUT the URL is already
        // valid i.e. has a scheme, we treat this as an erroneous rule and do not
        // apply it.
        if self.prepend_scheme != DebouncePrependScheme::DebounceNoSchemePrepend
            && new_url.is_valid()
        {
            boundary.vlog1(&format!(
                "Debounce rule with param: {} and prepend scheme {} got a valid URL, treating as erroneous rule",
                self.param, self.prepend_scheme as i32
            ));
            return false;
        }
        // If there is a prepend_scheme specified AND the URL is not valid, prepend
        // the specified scheme and try again
        if self.prepend_scheme != DebouncePrependScheme::DebounceNoSchemePrepend
            && !new_url.is_valid()
        {
            // url::kHttpScheme / url::kHttpsScheme في الأصل.
            let scheme = if self.prepend_scheme == DebouncePrependScheme::DebounceSchemePrependHttp
            {
                "http"
            } else {
                "https"
            };
            new_url_spec = format!("{scheme}://{unescaped_value}");
            new_url = boundary.parse_gurl(&new_url_spec);
            if new_url.is_valid() {
                // DCHECK في الأصل (بند 19): مستحيل لأن النص
                // المُحلَّل يبدأ بـ`scheme://` نفسه، فمخطط GURL
                // الصالح هو هو؛ debug فقط كما في الأصل.
                debug_assert!(new_url.scheme() == scheme);
            }
        }

        // Failsafe: ensure we got a valid URL out of the param.
        if !new_url.is_valid() || !new_url.scheme_is_http_or_https() {
            return false;
        }

        // Failsafe: never redirect to the same site.
        if DebounceRule::is_same_etld_for_debounce(original_url, &new_url, boundary) {
            return false;
        }

        // If the hostname of the new url as extracted via our simple parser doesn't
        // match the host as parsed via GURL, this rule does not apply
        if naively_extract_hostname_from_url(&new_url_spec, boundary) != new_url.host() {
            return false;
        }

        // Failsafe: ensure the destination URL has a valid eTLD+1 (e.g., reject
        // single-part hostnames like "foo"). See
        // https://github.com/brave/brave-browser/issues/23580
        let etld_plus_one = DebounceRule::get_etld_for_debounce(new_url.host(), boundary);
        if etld_plus_one.is_empty() {
            return false;
        }

        *final_url = new_url;
        true
    }
}

#[cfg(test)]
mod test_boundary;

#[cfg(test)]
mod tests {
    use super::test_boundary::{TestBoundary, TestingPrefServiceSimple};
    use super::*;

    // Helper methods (الأصل: StringToRules وCheckApplyResult
    // بنسختيه؛ هنا يمرَّر حد الاختبار صراحة لأن حدود Chromium
    // خلف واجهة في الترجمة).
    fn string_to_rules(contents: &str, boundary: &TestBoundary) -> Vec<DebounceRule> {
        let parsed = DebounceRule::parse_rules(contents, boundary);
        assert!(parsed.is_ok());
        parsed.expect("checked ok").0
    }

    fn check_apply_result(
        rule: &DebounceRule,
        original_url: &str,
        expected_url: &str,
        prefs: &TestingPrefServiceSimple,
        expected_error: bool,
        boundary: &TestBoundary,
    ) {
        let original_url = boundary.parse_gurl(original_url);
        let mut final_url = Gurl::default();
        assert_eq!(
            !expected_error,
            rule.apply(&original_url, &mut final_url, Some(prefs), boundary)
        );
        assert_eq!(expected_url, final_url.spec());
    }

    fn check_apply_result_default_prefs(
        rule: &DebounceRule,
        original_url: &str,
        expected_url: &str,
        expected_error: bool,
        boundary: &TestBoundary,
    ) {
        let prefs = TestingPrefServiceSimple::new();
        check_apply_result(
            rule,
            original_url,
            expected_url,
            &prefs,
            expected_error,
            boundary,
        );
    }

    // الحالات الثلاثون التالية منقولة من
    // debounce_rule_unittest.cc بنفس الترتيب والبيانات
    // والتوقعات.

    #[test]
    fn debounce_action_checking() {
        let boundary = TestBoundary::new();
        let mut field = DebounceAction::DebounceNoAction;
        assert!(DebounceRule::parse_debounce_action(
            "regex-path",
            &mut field,
            &boundary
        ));
        assert_eq!(DebounceAction::DebounceRegexPath, field);
        assert!(DebounceRule::parse_debounce_action(
            "regex-path-template",
            &mut field,
            &boundary
        ));
        assert_eq!(DebounceAction::DebounceRegexPathTemplate, field);
        assert!(DebounceRule::parse_debounce_action(
            "base64,redirect",
            &mut field,
            &boundary
        ));
        assert_eq!(
            DebounceAction::DebounceBase64DecodeAndRedirectToParam,
            field
        );
        assert!(DebounceRule::parse_debounce_action(
            "redirect", &mut field, &boundary
        ));
        assert_eq!(DebounceAction::DebounceRedirectToParam, field);
        assert!(!DebounceRule::parse_debounce_action(
            "abc", &mut field, &boundary
        ));
    }

    // Note: we use json as the delimiter for the raw-string-literals for the test
    // JSON blobs in these test cases because we have the default )" in the regexes
    // (تعليق الأصل؛ هنا raw strings بـ# للسبب نفسه.)
    #[test]
    fn check_base_case() {
        let boundary = TestBoundary::new();
        let contents = r#"
      [{
          "include": [
              "*://test.com/*"
          ],
          "exclude": [],
          "action": "regex-path",
          "param": "^/(.*)$"
      }]
    "#;
        let rules = string_to_rules(contents, &boundary);

        for rule in &rules {
            check_apply_result_default_prefs(
                rule,
                "https://test.com/https://brave.com/test/abc.jpg",
                "https://brave.com/test/abc.jpg",
                false,
                &boundary,
            );
        }
    }

    #[test]
    fn malformed_param() {
        let boundary = TestBoundary::new();
        let contents = r#"
      [{
          "include": [
              "*://test.com/*"
          ],
          "exclude": [
          ],
          "action": "regex-path",
          "param": "())"
      }]
      "#;
        let rules = string_to_rules(contents, &boundary);

        for rule in &rules {
            check_apply_result_default_prefs(
                rule,
                "https://test.com/https://brave.com",
                "",
                true,
                &boundary,
            );
        }
    }

    #[test]
    fn param_captures_no_strings() {
        let boundary = TestBoundary::new();
        let contents = r#"
      [{
          "include": [
              "*://test.com/*"
          ],
          "exclude": [
          ],
          "action": "regex-path",
          "param": "brave.com"
      }]
      "#;
        let rules = string_to_rules(contents, &boundary);

        for rule in &rules {
            check_apply_result_default_prefs(
                rule,
                "https://test.com/https://brave.com",
                "",
                true,
                &boundary,
            );
        }
    }

    #[test]
    fn param_captures_more_than_one_string() {
        let boundary = TestBoundary::new();
        let contents = r#"
      [{
          "include": [
              "*://test.com/*"
          ],
          "exclude": [],
          "action": "regex-path",
          "param": "(brave).(com)"
      }]
      "#;

        let rules = string_to_rules(contents, &boundary);

        for rule in &rules {
            check_apply_result_default_prefs(
                rule,
                "https://test.com/https://brave.com",
                "",
                true,
                &boundary,
            );
        }
    }

    #[test]
    fn param_captures_non_url_no_prepend_scheme() {
        let boundary = TestBoundary::new();
        let contents = r#"
      [{
          "include": [
              "*://test.com/*"
          ],
          "exclude": [
          ],
          "action": "regex-path",
          "param": "^/(.*)$"
      }]
      "#;
        let rules = string_to_rules(contents, &boundary);

        for rule in &rules {
            check_apply_result_default_prefs(
                rule,
                "https://test.com/brave.com",
                "",
                true,
                &boundary,
            );
        }
    }

    #[test]
    fn param_captures_non_url_with_prepend_scheme() {
        let boundary = TestBoundary::new();
        let contents = r#"
      [{
          "include": [
              "*://test.com/*"
          ],
          "exclude": [
          ],
          "action": "regex-path",
          "prepend_scheme": "http",
          "param": "^/(.*)$"
      }]
      "#;
        let rules = string_to_rules(contents, &boundary);

        for rule in &rules {
            check_apply_result_default_prefs(
                rule,
                "https://test.com/brave.com",
                "http://brave.com/",
                false,
                &boundary,
            );
        }
    }

    #[test]
    fn two_capture_groups() {
        let boundary = TestBoundary::new();
        let contents = r#"
      [{
          "include": [
              "*://test.com/*"
          ],
          "exclude": [
          ],
          "action": "regex-path",
          "prepend_scheme": "https",
          "param": "^/([^/]+)/xyz(/.*)$"
      }]
      "#;
        let rules = string_to_rules(contents, &boundary);

        for rule in &rules {
            check_apply_result_default_prefs(
                rule,
                "https://test.com/brave.com/xyz/abc.jpg",
                "https://brave.com/abc.jpg",
                false,
                &boundary,
            );
        }
    }

    #[test]
    fn curly_braces_in_regex_get_parse_error() {
        let boundary = TestBoundary::new();
        let contents = r#"
      [{
          "include": [
              "*://test.com/*"
          ],
          "exclude": [
          ],
          "action": "regex-path",
          "prepend_scheme": "https",
          "param": "^/turbo/([^/]+)/xyz(/\d{4})/xyzzy(/.*)$"
      }]
      "#;

        let parsed = DebounceRule::parse_rules(contents, &boundary);
        assert!(parsed.is_err());
    }

    #[test]
    fn three_capture_groups() {
        let boundary = TestBoundary::new();
        let contents = r#"
      [{
          "include": [
              "*://test.com/*"
          ],
          "exclude": [
          ],
          "action": "regex-path",
          "prepend_scheme": "https",
          "param": "^/turbo/([^/]+)/xyz(/[0-9]+)/xyzzy(/.*)$"
      }]
      "#;
        let rules = string_to_rules(contents, &boundary);

        for rule in &rules {
            check_apply_result_default_prefs(
                rule,
                "https://test.com/turbo/brave.com/xyz/2022/xyzzy/abc.jpg",
                "https://brave.com/2022/abc.jpg",
                false,
                &boundary,
            );
        }
    }

    #[test]
    fn param_captures_url_with_prepend_scheme() {
        let boundary = TestBoundary::new();
        let contents = r#"
      [{
          "include": [
              "*://test.com/*"
          ],
          "exclude": [
          ],
          "action": "regex-path",
          "prepend_scheme": "http",
          "param": "^/(.*)$"
      }]
      "#;
        let rules = string_to_rules(contents, &boundary);

        for rule in &rules {
            check_apply_result_default_prefs(
                rule,
                "https://test.com/https://brave.com",
                "",
                true,
                &boundary,
            );
        }
    }

    #[test]
    fn incorrect_prepend_scheme() {
        let boundary = TestBoundary::new();
        let contents = r#"
      [{
          "include": [
              "*://test.com/*"
          ],
          "exclude": [
          ],
          "action": "regex-path",
          "prepend_scheme": "wss",
          "param": "(.*)"
      }]
      "#;
        let rules = string_to_rules(contents, &boundary);

        for rule in &rules {
            check_apply_result_default_prefs(
                rule,
                "https://test.com/brave.com",
                "",
                true,
                &boundary,
            );
        }
    }

    #[test]
    fn pref_toggle() {
        let boundary = TestBoundary::new();
        let mut prefs = TestingPrefServiceSimple::new();
        prefs.register_boolean_pref("brave.de_amp.enabled", false);
        let contents = r#"
      [{
          "include": [
              "*://test.com/*"
          ],
          "exclude": [
          ],
          "action": "regex-path",
          "pref": "brave.de_amp.enabled",
          "param": "^/(.*)$"
      }]
      "#;
        let rules = string_to_rules(contents, &boundary);

        for rule in &rules {
            check_apply_result(
                rule,
                "https://test.com/brave.com",
                "",
                &prefs,
                true,
                &boundary,
            );
        }
        prefs.set_boolean("brave.de_amp.enabled", true);

        for rule in &rules {
            check_apply_result(
                rule,
                "https://test.com/http://brave.com",
                "http://brave.com/",
                &prefs,
                false,
                &boundary,
            );
        }
    }

    #[test]
    fn pref_does_not_exist() {
        let boundary = TestBoundary::new();
        let contents = r#"
      [{
          "include": [
              "*://test.com/*"
          ],
          "exclude": [
          ],
          "action": "regex-path",
          "pref": "brave.de_amp.enabled",
          "param": "^/(.*)$"
      }]
      "#;
        let rules = string_to_rules(contents, &boundary);

        for rule in &rules {
            check_apply_result_default_prefs(
                rule,
                "https://test.com/brave.com",
                "",
                true,
                &boundary,
            );
        }
    }

    #[test]
    fn arbitrary_subdomain_in_include() {
        let boundary = TestBoundary::new();
        let mut prefs = TestingPrefServiceSimple::new();
        prefs.register_boolean_pref("brave.de_amp.enabled", true);

        let contents = r#"
      [{
          "include": [
              "*://*.cdn.ampproject.org/c/s/*"
          ],
          "exclude": [
          ],
          "action": "regex-path",
          "prepend_scheme": "https",
          "pref": "brave.de_amp.enabled",
          "param": "^/c/s/(.*)$"
      }]
      "#;
        let rules = string_to_rules(contents, &boundary);

        for rule in &rules {
            check_apply_result(
                rule,
                concat!(
                    "https://www-theverge-com.cdn.ampproject.org/c/s/",
                    "www.theverge.com/platform/amp/2018/9/20/17881766/",
                    "bing-google-amp-support-mobile-news"
                ),
                concat!(
                    "https://www.theverge.com/platform/amp/2018/9/20/17881766/",
                    "bing-google-amp-support-mobile-news"
                ),
                &prefs,
                false,
                &boundary,
            );
        }
    }

    #[test]
    fn url_encoded_destination_url() {
        let boundary = TestBoundary::new();
        let contents = r#"
      [{
          "include": [
              "*://prf.hn/click/*"
          ],
          "exclude": [
          ],
          "action": "regex-path",
          "param":
          "^/click/camref:[0-9a-zA-Z]*/pubref:[0-9a-zA-Z-]*/destination:(.*)$"
      }]
      "#;
        let rules = string_to_rules(contents, &boundary);

        // From https://github.com/brave/brave-browser/issues/22429
        let tracker_url = concat!(
            "https://prf.hn/click/camref:1011l7xH5/",
            "pubref:cn-182c2c19daa548769cf89ef10d5a5af3-dtp/",
            "destination:https%3A%2F%2Fwww.test.com%2Ftest1%2Ftest2"
        );
        let target_url = "https://www.test.com/test1/test2";

        for rule in &rules {
            check_apply_result_default_prefs(rule, tracker_url, target_url, false, &boundary);
        }
    }

    #[test]
    fn catch_multiple_paths_for_same_include() {
        let boundary = TestBoundary::new();
        let contents = r#"
      [{
          "include": [
              "*://*.anrdoezrs.net/links/*"
          ],
          "exclude": [
          ],
          "action": "regex-path",
          "param": "^/links/[0-9]*/type/dlg/sid/[-_a-zA-Z]*/(.*)$"
      }]
      "#;
        let rules = string_to_rules(contents, &boundary);

        // From https://github.com/brave/brave-browser/issues/22429
        let tracker_url_1 = concat!(
            "https://www.anrdoezrs.net/links/123/type/dlg/sid/---/https://",
            "www.carhartt.com/product/123/nintendo-one"
        );
        let tracker_url_2 = concat!(
            "https://www.anrdoezrs.net/links/123/type/dlg/sid/",
            "cn-___COM_CLICK_ID___-dtp/https://www.verizon.com/deals"
        );
        let target_url_1 = "https://www.carhartt.com/product/123/nintendo-one";
        let target_url_2 = "https://www.verizon.com/deals";
        let tracker_url_not_match = concat!(
            "https://www.anrdoezrs.net/links/123/type/dlg/sid/https://",
            "www.carhartt.com/product/123/nintendo-one"
        );

        for rule in &rules {
            check_apply_result_default_prefs(rule, tracker_url_1, target_url_1, false, &boundary);
            check_apply_result_default_prefs(rule, tracker_url_2, target_url_2, false, &boundary);
            check_apply_result_default_prefs(rule, tracker_url_not_match, "", true, &boundary);
        }
    }

    // Test case where the extracted URL has query params but no path.
    // See: https://github.com/brave/brave-browser/issues/52168
    #[test]
    fn query_string_without_path() {
        let boundary = TestBoundary::new();
        let contents = r#"
      [{
          "include": [
              "*://www.example.com/*"
          ],
          "exclude": [],
          "action": "redirect",
          "param": "url"
      }]
      "#;
        let rules = string_to_rules(contents, &boundary);

        let tracker_url = concat!(
            "https://www.example.com/8005?url=https%3A%2F%2Ftarget.com%3Futm_",
            "source%3Dsource1%26utm_medium%3Dcpc%26utm_content%3DContent1%26utm_",
            "campaign%3DCampaign1%2B%2528Test%2BCampaign%2529&referrer=&",
            "widget=&instance="
        );
        let target_url = concat!(
            "https://target.com/?utm_source=source1&utm_medium=cpc&utm_content=",
            "Content1&utm_campaign=Campaign1+%28Test+Campaign%29"
        );

        for rule in &rules {
            check_apply_result_default_prefs(rule, tracker_url, target_url, false, &boundary);
        }
    }

    // Test that debouncing is rejected when the destination URL lacks a valid
    // eTLD+1 (e.g., single-part hostname like "foo")
    // From https://github.com/brave/brave-browser/issues/23580
    #[test]
    fn reject_urls_without_valid_etld_plus_one() {
        let boundary = TestBoundary::new();
        // Simulate AMP debouncing rule that prepends scheme
        let contents = r#"
      [{
          "include": [
              "*://*.ampproject.org/c/s/*"
          ],
          "exclude": [],
          "action": "regex-path",
          "prepend_scheme": "https",
          "param": "^/c/s/(.*)$"
      }]
      "#;
        let rules = string_to_rules(contents, &boundary);

        for rule in &rules {
            // Single-part hostname "foo" should be rejected,
            // no valid eTLD+1.
            check_apply_result_default_prefs(
                rule,
                "https://theguardian.ampproject.org/c/s/foo",
                "",
                true,
                &boundary,
            );

            // Valid eTLD+1 should still work
            check_apply_result_default_prefs(
                rule,
                "https://example.ampproject.org/c/s/brave.com",
                "https://brave.com/",
                false,
                &boundary,
            );
        }
    }

    // Test redirect_url_template with a single capture group (y2u.be-like case).
    #[test]
    fn redirect_url_basic() {
        let boundary = TestBoundary::new();
        let contents = r#"
      [{
          "include": [
              "*://y2u.be/*"
          ],
          "exclude": [],
          "action": "regex-path-template",
          "param": "^/(.+)$",
          "redirect_url_template": "https://www.youtube.com/watch?v=$1"
      }]
    "#;
        let rules = string_to_rules(contents, &boundary);

        for rule in &rules {
            check_apply_result_default_prefs(
                rule,
                "https://y2u.be/dQw4w9WgXcQ",
                "https://www.youtube.com/watch?v=dQw4w9WgXcQ",
                false,
                &boundary,
            );
        }
    }

    // Test redirect_url_template with multiple capture groups.
    #[test]
    fn redirect_url_multiple_captures() {
        let boundary = TestBoundary::new();
        let contents = r#"
      [{
          "include": [
              "*://tracker.example.com/*"
          ],
          "exclude": [],
          "action": "regex-path-template",
          "param": "^/([^/]+)/([^/]+)$",
          "redirect_url_template": "https://$1.example.org/page/$2"
      }]
    "#;
        let rules = string_to_rules(contents, &boundary);

        for rule in &rules {
            check_apply_result_default_prefs(
                rule,
                "https://tracker.example.com/www/landing",
                "https://www.example.org/page/landing",
                false,
                &boundary,
            );
        }
    }

    // Test redirect_url_template producing same eTLD+1 as original (should fail).
    #[test]
    fn redirect_url_same_site() {
        let boundary = TestBoundary::new();
        let contents = r#"
      [{
          "include": [
              "*://redir.example.com/*"
          ],
          "exclude": [],
          "action": "regex-path-template",
          "param": "^/(.+)$",
          "redirect_url_template": "https://www.example.com/page/$1"
      }]
    "#;
        let rules = string_to_rules(contents, &boundary);

        for rule in &rules {
            check_apply_result_default_prefs(
                rule,
                "https://redir.example.com/foo",
                "",
                true,
                &boundary,
            );
        }
    }

    // Test redirect_url_template when regex doesn't match the path.
    #[test]
    fn redirect_url_no_match() {
        let boundary = TestBoundary::new();
        let contents = r#"
      [{
          "include": [
              "*://y2u.be/*"
          ],
          "exclude": [],
          "action": "regex-path-template",
          "param": "^/video/(.+)$",
          "redirect_url_template": "https://www.youtube.com/watch?v=$1"
      }]
    "#;
        let rules = string_to_rules(contents, &boundary);

        for rule in &rules {
            // Path "/dQw4w9WgXcQ" doesn't match "^/video/(.+)$".
            check_apply_result_default_prefs(
                rule,
                "https://y2u.be/dQw4w9WgXcQ",
                "",
                true,
                &boundary,
            );
        }
    }

    // Test redirect_url_template with more captures than placeholders (fail).
    #[test]
    fn redirect_url_extra_captures_rejected() {
        let boundary = TestBoundary::new();
        let contents = r#"
      [{
          "include": [
              "*://tracker.example.com/*"
          ],
          "exclude": [],
          "action": "regex-path-template",
          "param": "^/([^/]+)/([^/]+)/([^/]+)$",
          "redirect_url_template": "https://$1.example.org/"
      }]
    "#;
        let rules = string_to_rules(contents, &boundary);

        for rule in &rules {
            // Three captures but only $1 in template -- mismatch.
            check_apply_result_default_prefs(
                rule,
                "https://tracker.example.com/www/foo/bar",
                "",
                true,
                &boundary,
            );
        }
    }

    // Test redirect_url_template referencing $2 when regex only has one capture
    // group. Unresolved placeholders mean a misconfigured rule, so no match.
    #[test]
    fn redirect_url_unresolved_placeholder() {
        let boundary = TestBoundary::new();
        let contents = r#"
      [{
          "include": [
              "*://tracker.example.com/*"
          ],
          "exclude": [],
          "action": "regex-path-template",
          "param": "^/(.+)$",
          "redirect_url_template": "https://www.example.org/$1/$2"
      }]
    "#;
        let rules = string_to_rules(contents, &boundary);

        for rule in &rules {
            check_apply_result_default_prefs(
                rule,
                "https://tracker.example.com/foo",
                "",
                true,
                &boundary,
            );
        }
    }

    // Test redirect_url_template with no placeholders but a capturing regex (should
    // fail). A static template with captures is a misconfigured rule.
    #[test]
    fn redirect_url_static_template_with_captures() {
        let boundary = TestBoundary::new();
        let contents = r#"
      [{
          "include": [
              "*://tracker.example.com/*"
          ],
          "exclude": [],
          "action": "regex-path-template",
          "param": "^/(.+)$",
          "redirect_url_template": "https://www.example.org/landing"
      }]
    "#;
        let rules = string_to_rules(contents, &boundary);

        for rule in &rules {
            check_apply_result_default_prefs(
                rule,
                "https://tracker.example.com/anything",
                "",
                true,
                &boundary,
            );
        }
    }

    // Test redirect_url_template with >9 capture groups (should fail).
    #[test]
    fn redirect_url_too_many_capture_groups() {
        let boundary = TestBoundary::new();
        let contents = r#"
      [{
          "include": [
              "*://tracker.example.com/*"
          ],
          "exclude": [],
          "action": "regex-path-template",
          "param": "^/(.)(.)(.)(.)(.)(.)(.)(.)(.)(.+)$",
          "redirect_url_template": "https://example.org/$1"
      }]
    "#;
        let rules = string_to_rules(contents, &boundary);

        for rule in &rules {
            // 10 capture groups exceeds the $1..$9 limit.
            check_apply_result_default_prefs(
                rule,
                "https://tracker.example.com/abcdefghij",
                "",
                true,
                &boundary,
            );
        }
    }

    // Test redirect_url_template with non-contiguous placeholders (e.g., $1 and $3
    // with only 2 capture groups). The set sizes match but the indices don't, so a
    // simple size comparison would incorrectly pass.
    #[test]
    fn redirect_url_non_contiguous_placeholders() {
        let boundary = TestBoundary::new();
        let contents = r#"
      [{
          "include": [
              "*://tracker.example.com/*"
          ],
          "exclude": [],
          "action": "regex-path-template",
          "param": "^/([^/]+)/([^/]+)$",
          "redirect_url_template": "https://$1.example.org/$3"
      }]
    "#;
        let rules = string_to_rules(contents, &boundary);

        for rule in &rules {
            check_apply_result_default_prefs(
                rule,
                "https://tracker.example.com/www/landing",
                "",
                true,
                &boundary,
            );
        }
    }

    // Test that regex-path action ignores redirect_url_template (wrong action).
    // Rule should use existing concatenation path, not template substitution.
    #[test]
    fn redirect_url_template_ignored_for_regex_path() {
        let boundary = TestBoundary::new();
        let contents = r#"
      [{
          "include": [
              "*://y2u.be/*"
          ],
          "exclude": [],
          "action": "regex-path",
          "param": "^/(.+)$",
          "redirect_url_template": "https://www.youtube.com/watch?v=$1"
      }]
    "#;
        let rules = string_to_rules(contents, &boundary);

        for rule in &rules {
            // regex-path concatenates captures as a raw URL, so the result is just the
            // captured path segment (dQw4w9WgXcQ) treated as a URL -- which is invalid
            // and should be rejected by downstream URL validation.
            check_apply_result_default_prefs(
                rule,
                "https://y2u.be/dQw4w9WgXcQ",
                "",
                true,
                &boundary,
            );
        }
    }

    // Test that regex-path with prepend_scheme is unaffected by a stray
    // redirect_url_template field. The AMP-style rule should still work normally.
    #[test]
    fn regex_path_prepend_scheme_ignores_template() {
        let boundary = TestBoundary::new();
        let contents = r#"
      [{
          "include": [
              "*://*.ampproject.org/c/s/*"
          ],
          "exclude": [],
          "action": "regex-path",
          "prepend_scheme": "https",
          "param": "^/c/s/(.*)$",
          "redirect_url_template": "https://www.youtube.com/watch?v=$1"
      }]
    "#;
        let rules = string_to_rules(contents, &boundary);

        for rule in &rules {
            // Should redirect to the AMP target, not the template URL.
            check_apply_result_default_prefs(
                rule,
                "https://example.ampproject.org/c/s/www.example.com/article",
                "https://www.example.com/article",
                false,
                &boundary,
            );
        }
    }

    // حالات مضافة (ليست في الأصل): فروع في .cc لا يغطيها
    // الاختبار الأصلي.

    #[test]
    fn added_parse_rules_errors_hosts_and_skipped_rules() {
        let boundary = TestBoundary::new();
        assert_eq!(
            DebounceRule::parse_rules("", &boundary),
            Err("Could not obtain debounce configuration".to_string())
        );
        assert_eq!(
            DebounceRule::parse_rules("not json", &boundary),
            Err("Failed to parse debounce configuration".to_string())
        );
        assert_eq!(
            DebounceRule::parse_rules("{}", &boundary),
            Err("Failed to parse debounce configuration".to_string())
        );

        let contents = r#"[
          {"include": ["*://test.com/*", "*://*.cdn.ampproject.org/c/s/*"],
           "exclude": [], "action": "redirect", "param": "url"},
          {"include": ["*://skipped.example/*"], "exclude": [],
           "action": "unknown-action", "param": "url"},
          {"include": "*://not-a-list.example/*", "exclude": [],
           "action": "redirect", "param": "url"},
          {"include": ["*://numeric.example/*"], "exclude": [],
           "action": "redirect", "param": 42}
        ]"#;
        let (rules, hosts) = DebounceRule::parse_rules(contents, &boundary).expect("valid list");
        assert_eq!(rules.len(), 1);
        assert_eq!(
            hosts,
            BTreeSet::from(["ampproject.org".to_string(), "test.com".to_string()])
        );
        assert!(boundary
            .vlogs()
            .iter()
            .any(|message| message == "Found unknown debouncing action: unknown-action"));
    }

    #[test]
    fn added_exclude_and_default_action_and_final_url_untouched() {
        let boundary = TestBoundary::new();
        let contents = r#"[{
          "include": ["*://test.com/*"],
          "exclude": ["*://test.com/excluded/*"],
          "action": "regex-path",
          "param": "^/excluded/(.*)$"
        }]"#;
        let rules = string_to_rules(contents, &boundary);
        check_apply_result_default_prefs(
            &rules[0],
            "https://test.com/excluded/https://brave.com",
            "",
            true,
            &boundary,
        );

        // فعل افتراضي kDebounceNoAction لا يطبق أبدًا، و
        // final_url يبقى كما هو عند الفشل.
        let rule = DebounceRule::new();
        let original = boundary.parse_gurl("https://test.com/https://brave.com");
        let mut final_url = boundary.parse_gurl("https://example.org/keep");
        let prefs = TestingPrefServiceSimple::new();
        assert!(!rule.apply(&original, &mut final_url, Some(&prefs), &boundary));
        assert_eq!(final_url.spec(), "https://example.org/keep");
    }

    #[test]
    fn added_base64_redirect_and_failure() {
        let boundary = TestBoundary::new();
        let contents = r#"[{
          "include": ["*://test.com/*"],
          "exclude": [],
          "action": "base64,redirect",
          "param": "url"
        }]"#;
        let rules = string_to_rules(contents, &boundary);
        // base64url بلا حشو لـhttps://brave.com/test
        // (IGNORE_PADDING في الأصل).
        check_apply_result_default_prefs(
            &rules[0],
            "https://test.com/?url=aHR0cHM6Ly9icmF2ZS5jb20vdGVzdA",
            "https://brave.com/test",
            false,
            &boundary,
        );
        check_apply_result_default_prefs(
            &rules[0],
            "https://test.com/?url=!!!not-base64!!!",
            "",
            true,
            &boundary,
        );
        check_apply_result_default_prefs(
            &rules[0],
            "https://test.com/?other=abc",
            "",
            true,
            &boundary,
        );
    }

    #[test]
    fn added_regex_too_long_and_captured_groups_untouched_on_failure() {
        let boundary = TestBoundary::new();
        let long_param = format!("({})", "a".repeat(199));
        assert_eq!(long_param.len(), 201);
        let contents = format!(
            r#"[{{"include": ["*://test.com/*"], "exclude": [],
                 "action": "regex-path", "param": "{long_param}"}}]"#
        );
        let rules = string_to_rules(&contents, &boundary);
        check_apply_result_default_prefs(
            &rules[0],
            "https://test.com/brave.com",
            "",
            true,
            &boundary,
        );
        assert!(boundary
            .vlogs()
            .iter()
            .any(|message| message == "Debounce regex pattern exceeds max length: 200"));

        let rule = DebounceRule::new();
        let mut captured = vec!["keep".to_string()];
        assert!(!rule.validate_and_parse_pattern_regex(
            "brave.com",
            "/https://brave.com",
            &mut captured,
            &boundary
        ));
        assert_eq!(captured, vec!["keep".to_string()]);
    }

    #[test]
    fn added_naive_hostname_mismatch_and_etld_helpers() {
        let boundary = TestBoundary::new();
        let contents = r#"[{
          "include": ["*://test.com/*"],
          "exclude": [],
          "action": "regex-path",
          "param": "^/(.*)$"
        }]"#;
        let rules = string_to_rules(contents, &boundary);
        check_apply_result_default_prefs(
            &rules[0],
            "https://test.com/https://brave.com@evil.example/",
            "",
            true,
            &boundary,
        );

        assert_eq!(
            DebounceRule::get_etld_for_debounce("www.example.com", &boundary),
            "example.com"
        );
        assert_eq!(DebounceRule::get_etld_for_debounce("foo", &boundary), "");
        let url1 = boundary.parse_gurl("https://www.example.com/a");
        let url2 = boundary.parse_gurl("https://cdn.example.com/b");
        let url3 = boundary.parse_gurl("https://example.org/b");
        assert!(DebounceRule::is_same_etld_for_debounce(
            &url1, &url2, &boundary
        ));
        assert!(!DebounceRule::is_same_etld_for_debounce(
            &url1, &url3, &boundary
        ));
        assert_eq!(
            naively_extract_hostname_from_url("HTTPS://Example.COM:8443/path?x=1", &boundary),
            "Example.COM"
        );
    }

    #[test]
    fn added_prepend_scheme_parse_and_converter_order() {
        let boundary = TestBoundary::new();
        let mut field = DebouncePrependScheme::DebounceNoSchemePrepend;
        assert!(DebounceRule::parse_prepend_scheme(
            "http", &mut field, &boundary
        ));
        assert_eq!(DebouncePrependScheme::DebounceSchemePrependHttp, field);
        assert!(DebounceRule::parse_prepend_scheme(
            "https", &mut field, &boundary
        ));
        assert_eq!(DebouncePrependScheme::DebounceSchemePrependHttps, field);
        assert!(!DebounceRule::parse_prepend_scheme(
            "wss", &mut field, &boundary
        ));
        // عند الفشل يبقى الحقل كما هو.
        assert_eq!(DebouncePrependScheme::DebounceSchemePrependHttps, field);

        let mut converter = JsonValueConverterDebounceRule::new();
        DebounceRule::register_json_converter(&mut converter);
        let keys: Vec<&str> = converter.fields().iter().map(|field| field.key).collect();
        assert_eq!(
            keys,
            vec![
                "include",
                "exclude",
                "action",
                "prepend_scheme",
                "param",
                "pref",
                "redirect_url_template"
            ]
        );
    }

    // مضاف (بند 20، موضع د): غياب خدمة prefs مع pref محدد
    // لا abort مخترع — الأصل بلا CHECK عند فك المؤشر
    // (`debounce_rule.cc:218`) ويعالج الـpref غير الصالح
    // بـVLOG وإرجاع false (`:219-222`)، فهنا نفس الرسالة
    // والإرجاع وقرار العقد موثق في `check_pref_for_rule`.
    #[test]
    fn added_null_prefs_with_pref_set_returns_false_with_vlog() {
        let boundary = TestBoundary::new();
        let contents = r#"[{
          "include": ["*://test.com/*"],
          "exclude": [],
          "action": "regex-path",
          "pref": "brave.de_amp.enabled",
          "param": "^/(.*)$"
        }]"#;
        let rules = string_to_rules(contents, &boundary);
        let original = boundary.parse_gurl("https://test.com/https://brave.com");
        let mut final_url = Gurl::default();
        assert!(!rules[0].apply(&original, &mut final_url, None, &boundary));
        assert!(boundary.vlogs().iter().any(|message| {
            message == "Pref specified in debounce.json not valid: brave.de_amp.enabled"
        }));
    }

    // مضاف (المراجعة الثانية، عيبا-81 و82): مُنشئ المحوّل يسجّل
    // الحقول السبعة بنفسه كما في الأصل، وإعادة التسجيل لا
    // تكررها، ومفتاح JSON مكرر آخر قيمة له تفوز.
    #[test]
    fn added_converter_auto_registers_and_duplicate_keys_last_wins() {
        let boundary = TestBoundary::new();
        let mut converter = JsonValueConverterDebounceRule::new();
        DebounceRule::register_json_converter(&mut converter);
        assert_eq!(converter.fields().len(), 7);

        let contents = r#"[{
          "include": ["*://test.com/*"], "exclude": [],
          "action": "unknown-action", "action": "regex-path",
          "param": "^/(.*)$"
        }]"#;
        let rules = string_to_rules(contents, &boundary);
        assert_eq!(rules.len(), 1);
        check_apply_result_default_prefs(
            &rules[0],
            "https://test.com/https://brave.com",
            "https://brave.com/",
            false,
            &boundary,
        );
    }

    // مضاف (المراجعة الثانية، بند 19): CHECK في
    // NaivelyExtractHostnameFromUrl إيقاف فوري لا قيمة هادئة.
    #[test]
    #[should_panic]
    fn added_naive_hostname_check_panics_like_original() {
        let boundary = TestBoundary::new();
        let _ = naively_extract_hostname_from_url("ftp://example.com/path", &boundary);
    }
}
