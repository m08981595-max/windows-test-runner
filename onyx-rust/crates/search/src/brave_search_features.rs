// Copyright (c) 2021 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// you can obtain one at http://mozilla.org/MPL/2.0/.

//! Features خاصة بـBrave Search — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفان بترتيب الأصل وقيمهما وفروعهما حرفيًا:
//! - `components/brave_search/common/features.h`
//! - `components/brave_search/common/features.cc`
//!
//! لا اختبار أصلي مباشر لهذه الوحدة في اللقطة؛ سلوك
//! `IsSearchNewTabV1SourceEnabled` مختبر في الأصل عبر
//! `brave_search_utils_unittest.cc` وينعكس في وحدة
//! [`crate::brave_search_utils`]، واختبارات أسفل هذا الملف
//! من عندنا على التعريفات والفروع وفرع `CHECK`.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `base::FeatureList` و`BASE_DECLARE_FEATURE` و
//!   `BASE_FEATURE` و`base::FeatureParam<T>` (Chromium
//!   `base/feature_list.h` و`base/metrics/field_trial_params.h`،
//!   ليست في اللقطة): القيم الحالية (field trials وتجاوزات
//!   سطر الأوامر) لا تُقرأ هنا؛ المترجم هو التعريفات
//!   وافتراضياتها فقط، والقيمة الحالية تصل عند حد
//!   [`FeatureList`] وحد قراءة الـparams عند الربط.
//! - `kSearchNewTabV1Source` معرف بصيغة `BASE_FEATURE` ذات
//!   الوسيطين، فاسمه النصي يولّده ماكرو Chromium غير
//!   الموجود في اللقطة؛ لا يُخترع هنا ([`BaseFeature::name`]
//!   يساوي `None`) والمحفوظ رمز الأصل لتمييز الـfeature عند
//!   الحد لا كاسم نصي. بقية الـfeatures أسماؤها النصية في
//!   الأصل حرفيًا.
//! - `base::TimeDelta` ممثل بـ[`TimeDelta`] بالميلي ثانية
//!   كما يبنيه الأصل بـ`base::Milliseconds(...)`؛ دقة
//!   الميكروثانية الأصلية عند حد الربط.
//! - `PrefService` (Chromium `components/prefs/pref_service.h`)
//!   حد trait بالعمليات المستدعاة في وحدات هذه الحزمة فقط
//!   وبأسماء الأصل؛ التسجيل الفعلي وقيم السياسة خلف الحد.
//! - محرك بحث Brave خدمة بسيرفر ليست في السورس؛ هذه
//!   الوحدة عميل فقط (تعريفات وقرارات) وتحتاج الخدمة
//!   مقابلًا عندنا، وثوابت النطاقات في الوحدات الأخرى
//!   باقية حرفيًا حتى يقوم المقابل.
//!
//! ## بند 19 — `CHECK(local_state)`
//! في `IsSearchNewTabV1SourceEnabled` يفحص الأصل
//! `CHECK(local_state)`: المستدعون يمررون خدمة prefs حية
//! للملف الشخصي/الحالة المحلية، فالفراغ مستحيل في
//! الاستعمال الصحيح واستبداله بقيمة افتراضية آمنة تغيير
//! للسلوك. محفوظ إيقافًا فوريًا `panic!` باختبار
//! `should_panic` أسفل الملف، ولا يمتد لأي خطأ عادي.

use crate::brave_search_pref_names::{
    K_NEW_TAB_V1_SOURCE_ENABLED_AT_FIRST_RUN, K_NEW_TAB_V1_SOURCE_SUFFIX,
};

/// تعريف feature بقدر ما يقرأه هذا الملف من `base::Feature`:
/// رمز الأصل واسمه النصي إن ورد في الأصل وافتراضي التفعيل.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BaseFeature {
    /// رمز الأصل كما في `BASE_FEATURE(...)` حرفيًا.
    pub symbol: &'static str,
    /// الاسم النصي كما في الأصل حرفيًا؛ `None` حين يولّده
    /// ماكرو Chromium خارج اللقطة (لا يُخترع).
    pub name: Option<&'static str>,
    /// `base::FEATURE_ENABLED_BY_DEFAULT` يقابله `true` و
    /// `base::FEATURE_DISABLED_BY_DEFAULT` يقابله `false`.
    pub enabled_by_default: bool,
}

/// يقابل `base::FeatureParam<T>`: الـfeature المالكة واسم
/// الـparam وقيمته الافتراضية كما في الأصل حرفيًا. القيمة
/// الحالية (field trial) عند حد الربط.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FeatureParam<T> {
    /// رمز الـfeature المالكة كما في الأصل.
    pub feature_symbol: &'static str,
    /// اسم الـparam كما في الأصل حرفيًا.
    pub name: &'static str,
    /// القيمة الافتراضية كما في الأصل حرفيًا.
    pub default_value: T,
}

/// يقابل `base::TimeDelta` بقدر ما يبنيه هذا الملف:
/// `base::Milliseconds(n)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TimeDelta {
    milliseconds: i64,
}

impl TimeDelta {
    /// يقابل `base::Milliseconds(n)`.
    pub const fn milliseconds(n: i64) -> Self {
        Self { milliseconds: n }
    }

    /// القيمة بالميلي ثانية كما بناها الأصل.
    pub const fn as_milliseconds(self) -> i64 {
        self.milliseconds
    }
}

/// حد `base::FeatureList::IsEnabled` (Chromium، ليست في
/// اللقطة): القيمة الحالية للـfeature عند حد الربط.
pub trait FeatureList {
    /// يقابل `base::FeatureList::IsEnabled(feature)`.
    fn is_enabled(&self, feature: &BaseFeature) -> bool;
}

/// حد `PrefService` (Chromium، ليست في اللقطة) بالعمليات
/// المستدعاة في وحدات هذه الحزمة فقط وبأسماء الأصل.
pub trait PrefService {
    /// يقابل `GetString(name)`.
    fn get_string(&self, name: &str) -> String;
    /// يقابل `SetString(name, value)`.
    fn set_string(&mut self, name: &str, value: &str);
    /// يقابل `GetBoolean(name)`.
    fn get_boolean(&self, name: &str) -> bool;
    /// يقابل `SetBoolean(name, value)`.
    fn set_boolean(&mut self, name: &str, value: bool);
}

/// يقابل `kBraveSearchDefaultAPIDailyLimitName`.
pub const K_BRAVE_SEARCH_DEFAULT_API_DAILY_LIMIT_NAME: &str = "BraveSearchDefaultAPIDailyLimit";
/// يقابل `kBraveSearchDefaultAPITotalLimitName`.
pub const K_BRAVE_SEARCH_DEFAULT_API_TOTAL_LIMIT_NAME: &str = "BraveSearchDefaultAPITotalLimit";

/// يقابل `kBraveSearchDefaultAPIFeature`:
/// `BASE_FEATURE(kBraveSearchDefaultAPIFeature,
/// "BraveSearchDefaultAPI", FEATURE_ENABLED_BY_DEFAULT)`.
pub const K_BRAVE_SEARCH_DEFAULT_API_FEATURE: BaseFeature = BaseFeature {
    symbol: "kBraveSearchDefaultAPIFeature",
    name: Some("BraveSearchDefaultAPI"),
    enabled_by_default: true,
};

/// يقابل `kBraveSearchDefaultAPIDailyLimit` (افتراضي 3).
pub const K_BRAVE_SEARCH_DEFAULT_API_DAILY_LIMIT: FeatureParam<i32> = FeatureParam {
    feature_symbol: "kBraveSearchDefaultAPIFeature",
    name: K_BRAVE_SEARCH_DEFAULT_API_DAILY_LIMIT_NAME,
    default_value: 3,
};

/// يقابل `kBraveSearchDefaultAPITotalLimit` (افتراضي 10).
pub const K_BRAVE_SEARCH_DEFAULT_API_TOTAL_LIMIT: FeatureParam<i32> = FeatureParam {
    feature_symbol: "kBraveSearchDefaultAPIFeature",
    name: K_BRAVE_SEARCH_DEFAULT_API_TOTAL_LIMIT_NAME,
    default_value: 10,
};

/// If enabled, the initial search page and subsequent redirected pages will
/// all be rendered, instead of just the initial page.
///
/// يقابل `kBackupResultsFullRender`:
/// `BASE_FEATURE(kBackupResultsFullRender,
/// "BraveSearchBackupResultsFullRender",
/// FEATURE_DISABLED_BY_DEFAULT)`.
pub const K_BACKUP_RESULTS_FULL_RENDER: BaseFeature = BaseFeature {
    symbol: "kBackupResultsFullRender",
    name: Some("BraveSearchBackupResultsFullRender"),
    enabled_by_default: false,
};

/// The amount of requests required to reach the actual search engine
/// results page. This count includes the original request and the subsequent
/// redirects.
///
/// يقابل `kBackupResultsFullRenderMaxRequests`
/// (اسم `"MaxRequests"`، افتراضي 2).
pub const K_BACKUP_RESULTS_FULL_RENDER_MAX_REQUESTS: FeatureParam<i32> = FeatureParam {
    feature_symbol: "kBackupResultsFullRender",
    name: "MaxRequests",
    default_value: 2,
};

/// يقابل `IsBackupResultsFullRenderEnabled()`:
/// `return base::FeatureList::IsEnabled(kBackupResultsFullRender);`
pub fn is_backup_results_full_render_enabled(feature_list: &dyn FeatureList) -> bool {
    feature_list.is_enabled(&K_BACKUP_RESULTS_FULL_RENDER)
}

/// Provides request configuration for the backup results service.
///
/// يقابل `kBackupResults`: `BASE_FEATURE(kBackupResults,
/// "BraveSearchBackupResults", FEATURE_ENABLED_BY_DEFAULT)`.
pub const K_BACKUP_RESULTS: BaseFeature = BaseFeature {
    symbol: "kBackupResults",
    name: Some("BraveSearchBackupResults"),
    enabled_by_default: true,
};

/// JSON-serialized headers object {"Header-Name": "value"} to include in
/// SimpleURLLoader requests.
///
/// يقابل `kBackupResultsHeaders` (اسم `"headers"`، افتراضي `""`).
pub const K_BACKUP_RESULTS_HEADERS: FeatureParam<&str> = FeatureParam {
    feature_symbol: "kBackupResults",
    name: "headers",
    default_value: "",
};

/// UA string override for WebContents and User-Agent header in SimpleURLLoader
/// requests.
///
/// يقابل `kBackupResultsUAOverride` (اسم `"ua_override"`،
/// افتراضي `""`).
pub const K_BACKUP_RESULTS_UA_OVERRIDE: FeatureParam<&str> = FeatureParam {
    feature_symbol: "kBackupResults",
    name: "ua_override",
    default_value: "",
};

/// Base64-encoded pickled blink::UserAgentMetadata. Only used if
/// kBackupResultsUAOverride is also provided.
///
/// يقابل `kBackupResultsUAMetadata` (اسم `"ua_metadata"`،
/// افتراضي `""`).
pub const K_BACKUP_RESULTS_UA_METADATA: FeatureParam<&str> = FeatureParam {
    feature_symbol: "kBackupResults",
    name: "ua_metadata",
    default_value: "",
};

/// Maximum number of backup results fetches allowed per day. -1 means no limit.
///
/// يقابل `kBackupResultsMaxDailyRequests`
/// (اسم `"max_daily_requests"`، افتراضي -1).
pub const K_BACKUP_RESULTS_MAX_DAILY_REQUESTS: FeatureParam<i32> = FeatureParam {
    feature_symbol: "kBackupResults",
    name: "max_daily_requests",
    default_value: -1,
};

/// If true, seeds navigation history and loads the root URL first, then
/// loads the actual target URL after a randomized delay following
/// the root page's load completion.
///
/// يقابل `kBackupResultsLoadAfterRestore`
/// (اسم `"load_after_restore"`، افتراضي `false`).
pub const K_BACKUP_RESULTS_LOAD_AFTER_RESTORE: FeatureParam<bool> = FeatureParam {
    feature_symbol: "kBackupResults",
    name: "load_after_restore",
    default_value: false,
};

/// Randomized delay range before loading the target URL after root page restore.
/// Used when low_latency_required is false.
///
/// يقابل `kBackupResultsLoadAfterRestoreDelayMin`
/// (اسم `"load_after_restore_delay_min"`، افتراضي
/// `base::Milliseconds(3000)`).
pub const K_BACKUP_RESULTS_LOAD_AFTER_RESTORE_DELAY_MIN: FeatureParam<TimeDelta> = FeatureParam {
    feature_symbol: "kBackupResults",
    name: "load_after_restore_delay_min",
    default_value: TimeDelta::milliseconds(3000),
};

/// يقابل `kBackupResultsLoadAfterRestoreDelayMax`
/// (اسم `"load_after_restore_delay_max"`، افتراضي
/// `base::Milliseconds(6000)`).
pub const K_BACKUP_RESULTS_LOAD_AFTER_RESTORE_DELAY_MAX: FeatureParam<TimeDelta> = FeatureParam {
    feature_symbol: "kBackupResults",
    name: "load_after_restore_delay_max",
    default_value: TimeDelta::milliseconds(6000),
};

/// Randomized delay range used when low_latency_required is true.
///
/// يقابل `kBackupResultsLoadAfterRestoreLowDelayMin`
/// (اسم `"load_after_restore_low_delay_min"`، افتراضي
/// `base::Milliseconds(0)`).
pub const K_BACKUP_RESULTS_LOAD_AFTER_RESTORE_LOW_DELAY_MIN: FeatureParam<TimeDelta> =
    FeatureParam {
        feature_symbol: "kBackupResults",
        name: "load_after_restore_low_delay_min",
        default_value: TimeDelta::milliseconds(0),
    };

/// يقابل `kBackupResultsLoadAfterRestoreLowDelayMax`
/// (اسم `"load_after_restore_low_delay_max"`، افتراضي
/// `base::Milliseconds(1500)`).
pub const K_BACKUP_RESULTS_LOAD_AFTER_RESTORE_LOW_DELAY_MAX: FeatureParam<TimeDelta> =
    FeatureParam {
        feature_symbol: "kBackupResults",
        name: "load_after_restore_low_delay_max",
        default_value: TimeDelta::milliseconds(1500),
    };

/// If true, allows fetch-style requests made from the page through the URL
/// loader throttle.
///
/// يقابل `kBackupResultsAllowFetches`
/// (اسم `"allow_fetches"`، افتراضي `false`).
pub const K_BACKUP_RESULTS_ALLOW_FETCHES: FeatureParam<bool> = FeatureParam {
    feature_symbol: "kBackupResults",
    name: "allow_fetches",
    default_value: false,
};

/// If true, allows cosmetic asset requests (images, fonts, icons, etc.)
/// through the URL loader throttle.
///
/// يقابل `kBackupResultsAllowCosmeticAssets`
/// (اسم `"allow_cosmetic_assets"`، افتراضي `false`).
pub const K_BACKUP_RESULTS_ALLOW_COSMETIC_ASSETS: FeatureParam<bool> = FeatureParam {
    feature_symbol: "kBackupResults",
    name: "allow_cosmetic_assets",
    default_value: false,
};

/// If true, allows requests that don't match any known category through
/// the URL loader throttle.
///
/// يقابل `kBackupResultsAllowUnclassifiedRequests`
/// (اسم `"allow_unclassified_requests"`، افتراضي `false`).
pub const K_BACKUP_RESULTS_ALLOW_UNCLASSIFIED_REQUESTS: FeatureParam<bool> = FeatureParam {
    feature_symbol: "kBackupResults",
    name: "allow_unclassified_requests",
    default_value: false,
};

/// Controls farbling behavior. 0 = use default setting. >0 = force enable
/// <0 = force disable
///
/// يقابل `kBackupResultsFarbling` (اسم `"farbling"`،
/// افتراضي 0).
pub const K_BACKUP_RESULTS_FARBLING: FeatureParam<i32> = FeatureParam {
    feature_symbol: "kBackupResults",
    name: "farbling",
    default_value: 0,
};

/// If true (default), seeds the navigation history with the origin root
/// before loading the target URL. If false, skips navigation history seeding.
///
/// يقابل `kBackupResultsHistorySeed` (اسم `"history_seed"`،
/// افتراضي `true`).
pub const K_BACKUP_RESULTS_HISTORY_SEED: FeatureParam<bool> = FeatureParam {
    feature_symbol: "kBackupResults",
    name: "history_seed",
    default_value: true,
};

/// If false (default), resizes the backup results WebContents to 0x0.
/// If true, uses the last recorded or randomized view size.
///
/// يقابل `kBackupResultsZeroSize` (اسم `"zero_size"`،
/// افتراضي `false`).
pub const K_BACKUP_RESULTS_ZERO_SIZE: FeatureParam<bool> = FeatureParam {
    feature_symbol: "kBackupResults",
    name: "zero_size",
    default_value: false,
};

/// If true, the target URL is rewritten to retain only the "q" query parameter;
/// all other query parameters and the fragment are removed. Requests for URLs
/// without a "q" parameter will fail.
///
/// يقابل `kBackupResultsCleanUrl` (اسم `"clean_url"`،
/// افتراضي `false`).
pub const K_BACKUP_RESULTS_CLEAN_URL: FeatureParam<bool> = FeatureParam {
    feature_symbol: "kBackupResults",
    name: "clean_url",
    default_value: false,
};

/// Controls the language list used for navigator.languages.
/// Valid values: "" (no override), "original" (use the
/// original profile's full accept-language list), "primary_single" (use only
/// the first language from the original profile), "primary_multiple" (use all
/// languages from the original profile that share the primary language code),
/// or a custom comma-separated language list (e.g. "en-US,en,fr").
///
/// يقابل `kBackupResultsRendererLanguages`
/// (اسم `"renderer_languages"`، افتراضي `""`).
pub const K_BACKUP_RESULTS_RENDERER_LANGUAGES: FeatureParam<&str> = FeatureParam {
    feature_symbol: "kBackupResults",
    name: "renderer_languages",
    default_value: "",
};

/// Controls the language list used for the Accept-Language HTTP header.
/// Same value format as kBackupResultsRendererLanguages.
///
/// يقابل `kBackupResultsLanguagesHeader`
/// (اسم `"languages_header"`، افتراضي `""`).
pub const K_BACKUP_RESULTS_LANGUAGES_HEADER: FeatureParam<&str> = FeatureParam {
    feature_symbol: "kBackupResults",
    name: "languages_header",
    default_value: "",
};

/// يقابل `kSearchNewTabV1Source`:
/// `BASE_FEATURE(kSearchNewTabV1Source,
/// FEATURE_DISABLED_BY_DEFAULT)` — الاسم النصي مولّد
/// بالماكرو خارج اللقطة فلا يُخترع.
pub const K_SEARCH_NEW_TAB_V1_SOURCE: BaseFeature = BaseFeature {
    symbol: "kSearchNewTabV1Source",
    name: None,
    enabled_by_default: false,
};

/// Returns true only if the feature was enabled at first run. Sets
/// `kNewTabV1SourceEnabledAtFirstRun` when enabled so that the source stays
/// enabled for subsequent runs.
///
/// يقابل `IsSearchNewTabV1SourceEnabled(local_state,
/// is_first_run)` بفروع الأصل وقصر دائرته وترتيب كتاباته:
/// `CHECK(local_state)` أولًا (بند 19، انظر رأس الملف)،
/// ثم تعيين لاحقة المصدر إن فرغت (`"c"` عند أول تشغيل
/// و`"b"` غير ذلك)، ثم البقاء مفعّلًا إن كان مفعّلًا عند
/// التثبيت، ثم الرفض إن لم يكن الـfeature مفعّلًا أو لم
/// يكن أول تشغيل، وإلا التثبيت والتمكين.
pub fn is_search_new_tab_v1_source_enabled(
    local_state: Option<&mut dyn PrefService>,
    feature_list: &dyn FeatureList,
    is_first_run: bool,
) -> bool {
    // CHECK(local_state) في الأصل: إيقاف فوري كما الأصل
    // (بند 19)؛ الفراغ مستحيل لأن المستدعي يمرر خدمة
    // prefs حية، واستبداله بقيمة افتراضية تغيير للسلوك.
    let Some(local_state) = local_state else {
        panic!("CHECK failed: local_state");
    };
    if local_state
        .get_string(K_NEW_TAB_V1_SOURCE_SUFFIX)
        .is_empty()
    {
        local_state.set_string(
            K_NEW_TAB_V1_SOURCE_SUFFIX,
            if is_first_run { "c" } else { "b" },
        );
    }
    // If the feature was enabled at install time, leave it enabled forever.
    if local_state.get_boolean(K_NEW_TAB_V1_SOURCE_ENABLED_AT_FIRST_RUN) {
        return true;
    }
    if !feature_list.is_enabled(&K_SEARCH_NEW_TAB_V1_SOURCE) || !is_first_run {
        // Existing users are not included in the study.
        return false;
    }
    local_state.set_boolean(K_NEW_TAB_V1_SOURCE_ENABLED_AT_FIRST_RUN, true);
    true
}

#[cfg(test)]
pub(crate) mod test_support {
    use super::*;
    use std::collections::HashMap;

    /// بديل اختبار لحد `PrefService`: خريطة قيم بافتراضيات
    /// التسجيل كما في اختبارات الأصل (`false` و`""`).
    #[derive(Default)]
    pub struct FakePrefService {
        pub booleans: HashMap<String, bool>,
        pub strings: HashMap<String, String>,
    }

    impl PrefService for FakePrefService {
        fn get_string(&self, name: &str) -> String {
            self.strings.get(name).cloned().unwrap_or_default()
        }
        fn set_string(&mut self, name: &str, value: &str) {
            self.strings.insert(name.to_string(), value.to_string());
        }
        fn get_boolean(&self, name: &str) -> bool {
            self.booleans.get(name).copied().unwrap_or(false)
        }
        fn set_boolean(&mut self, name: &str, value: bool) {
            self.booleans.insert(name.to_string(), value);
        }
    }

    /// بديل اختبار لحد `FeatureList`: مجموعة رموز مفعّلة
    /// وعدّاد قراءات لتوثيق قصر الدائرة.
    #[derive(Default)]
    pub struct FakeFeatureList {
        pub enabled_symbols: Vec<&'static str>,
        pub reads: std::cell::Cell<usize>,
    }

    impl FeatureList for FakeFeatureList {
        fn is_enabled(&self, feature: &BaseFeature) -> bool {
            self.reads.set(self.reads.get() + 1);
            self.enabled_symbols.contains(&feature.symbol)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::test_support::{FakeFeatureList, FakePrefService};
    use super::*;

    /// لا اختبار أصلي مباشر؛ اختبارنا على تعريفات الأصل
    /// وافتراضياتها بترتيب الملف.
    #[test]
    fn feature_and_param_defaults() {
        assert_eq!(
            K_BRAVE_SEARCH_DEFAULT_API_FEATURE.name,
            Some("BraveSearchDefaultAPI")
        );
        const { assert!(K_BRAVE_SEARCH_DEFAULT_API_FEATURE.enabled_by_default) };
        assert_eq!(
            K_BRAVE_SEARCH_DEFAULT_API_DAILY_LIMIT.name,
            "BraveSearchDefaultAPIDailyLimit"
        );
        assert_eq!(K_BRAVE_SEARCH_DEFAULT_API_DAILY_LIMIT.default_value, 3);
        assert_eq!(
            K_BRAVE_SEARCH_DEFAULT_API_TOTAL_LIMIT.name,
            "BraveSearchDefaultAPITotalLimit"
        );
        assert_eq!(K_BRAVE_SEARCH_DEFAULT_API_TOTAL_LIMIT.default_value, 10);

        assert_eq!(
            K_BACKUP_RESULTS_FULL_RENDER.name,
            Some("BraveSearchBackupResultsFullRender")
        );
        const { assert!(!K_BACKUP_RESULTS_FULL_RENDER.enabled_by_default) };
        assert_eq!(
            K_BACKUP_RESULTS_FULL_RENDER_MAX_REQUESTS.name,
            "MaxRequests"
        );
        assert_eq!(K_BACKUP_RESULTS_FULL_RENDER_MAX_REQUESTS.default_value, 2);

        assert_eq!(K_BACKUP_RESULTS.name, Some("BraveSearchBackupResults"));
        const { assert!(K_BACKUP_RESULTS.enabled_by_default) };
        assert_eq!(K_BACKUP_RESULTS_HEADERS.default_value, "");
        assert_eq!(K_BACKUP_RESULTS_UA_OVERRIDE.default_value, "");
        assert_eq!(K_BACKUP_RESULTS_UA_METADATA.default_value, "");
        assert_eq!(K_BACKUP_RESULTS_MAX_DAILY_REQUESTS.default_value, -1);
        const { assert!(!K_BACKUP_RESULTS_LOAD_AFTER_RESTORE.default_value) };
        assert_eq!(
            K_BACKUP_RESULTS_LOAD_AFTER_RESTORE_DELAY_MIN
                .default_value
                .as_milliseconds(),
            3000
        );
        assert_eq!(
            K_BACKUP_RESULTS_LOAD_AFTER_RESTORE_DELAY_MAX
                .default_value
                .as_milliseconds(),
            6000
        );
        assert_eq!(
            K_BACKUP_RESULTS_LOAD_AFTER_RESTORE_LOW_DELAY_MIN
                .default_value
                .as_milliseconds(),
            0
        );
        assert_eq!(
            K_BACKUP_RESULTS_LOAD_AFTER_RESTORE_LOW_DELAY_MAX
                .default_value
                .as_milliseconds(),
            1500
        );
        const { assert!(!K_BACKUP_RESULTS_ALLOW_FETCHES.default_value) };
        const { assert!(!K_BACKUP_RESULTS_ALLOW_COSMETIC_ASSETS.default_value) };
        const { assert!(!K_BACKUP_RESULTS_ALLOW_UNCLASSIFIED_REQUESTS.default_value) };
        assert_eq!(K_BACKUP_RESULTS_FARBLING.default_value, 0);
        const { assert!(K_BACKUP_RESULTS_HISTORY_SEED.default_value) };
        const { assert!(!K_BACKUP_RESULTS_ZERO_SIZE.default_value) };
        const { assert!(!K_BACKUP_RESULTS_CLEAN_URL.default_value) };
        assert_eq!(K_BACKUP_RESULTS_RENDERER_LANGUAGES.default_value, "");
        assert_eq!(K_BACKUP_RESULTS_LANGUAGES_HEADER.default_value, "");

        // أسماء الـparams الـ21 كلها ومالكاتها بترتيب
        // الملف (الافتراضيات أعلاه).
        assert_eq!(
            [
                K_BRAVE_SEARCH_DEFAULT_API_DAILY_LIMIT.name,
                K_BRAVE_SEARCH_DEFAULT_API_TOTAL_LIMIT.name,
                K_BACKUP_RESULTS_FULL_RENDER_MAX_REQUESTS.name,
                K_BACKUP_RESULTS_HEADERS.name,
                K_BACKUP_RESULTS_UA_OVERRIDE.name,
                K_BACKUP_RESULTS_UA_METADATA.name,
                K_BACKUP_RESULTS_MAX_DAILY_REQUESTS.name,
                K_BACKUP_RESULTS_LOAD_AFTER_RESTORE.name,
                K_BACKUP_RESULTS_LOAD_AFTER_RESTORE_DELAY_MIN.name,
                K_BACKUP_RESULTS_LOAD_AFTER_RESTORE_DELAY_MAX.name,
                K_BACKUP_RESULTS_LOAD_AFTER_RESTORE_LOW_DELAY_MIN.name,
                K_BACKUP_RESULTS_LOAD_AFTER_RESTORE_LOW_DELAY_MAX.name,
                K_BACKUP_RESULTS_ALLOW_FETCHES.name,
                K_BACKUP_RESULTS_ALLOW_COSMETIC_ASSETS.name,
                K_BACKUP_RESULTS_ALLOW_UNCLASSIFIED_REQUESTS.name,
                K_BACKUP_RESULTS_FARBLING.name,
                K_BACKUP_RESULTS_HISTORY_SEED.name,
                K_BACKUP_RESULTS_ZERO_SIZE.name,
                K_BACKUP_RESULTS_CLEAN_URL.name,
                K_BACKUP_RESULTS_RENDERER_LANGUAGES.name,
                K_BACKUP_RESULTS_LANGUAGES_HEADER.name,
            ],
            [
                "BraveSearchDefaultAPIDailyLimit",
                "BraveSearchDefaultAPITotalLimit",
                "MaxRequests",
                "headers",
                "ua_override",
                "ua_metadata",
                "max_daily_requests",
                "load_after_restore",
                "load_after_restore_delay_min",
                "load_after_restore_delay_max",
                "load_after_restore_low_delay_min",
                "load_after_restore_low_delay_max",
                "allow_fetches",
                "allow_cosmetic_assets",
                "allow_unclassified_requests",
                "farbling",
                "history_seed",
                "zero_size",
                "clean_url",
                "renderer_languages",
                "languages_header",
            ]
        );
        assert_eq!(K_BACKUP_RESULTS_HEADERS.feature_symbol, "kBackupResults");
        assert_eq!(
            K_BACKUP_RESULTS_FULL_RENDER_MAX_REQUESTS.feature_symbol,
            "kBackupResultsFullRender"
        );

        // الاسم النصي مولّد بالماكرو خارج اللقطة: لا يُخترع.
        assert_eq!(K_SEARCH_NEW_TAB_V1_SOURCE.name, None);
        const { assert!(!K_SEARCH_NEW_TAB_V1_SOURCE.enabled_by_default) };
    }

    /// `IsBackupResultsFullRenderEnabled` يقرأ حد
    /// `FeatureList` بالـfeature نفسه.
    #[test]
    fn backup_results_full_render_reads_feature_list() {
        let off = FakeFeatureList::default();
        assert!(!is_backup_results_full_render_enabled(&off));
        let on = FakeFeatureList {
            enabled_symbols: vec!["kBackupResultsFullRender"],
            ..Default::default()
        };
        assert!(is_backup_results_full_render_enabled(&on));
    }

    /// فروع `IsSearchNewTabV1SourceEnabled` وقصر دائرتها:
    /// اللاحقة تُكتب مرة واحدة، والبقاء مفعّلًا لا يقرأ
    /// الـfeature، والرفض بعد أول تشغيل، والتثبيت عند أول
    /// تشغيل مفعّل.
    #[test]
    fn new_tab_v1_source_branches() {
        // أول تشغيل والـfeature معطّل: لاحقة "c" ورفض.
        let mut prefs = FakePrefService::default();
        let off = FakeFeatureList::default();
        assert!(!is_search_new_tab_v1_source_enabled(
            Some(&mut prefs),
            &off,
            true
        ));
        assert_eq!(prefs.get_string(K_NEW_TAB_V1_SOURCE_SUFFIX), "c");
        // اللاحقة لا تُعاد كتابتها في تشغيل لاحق.
        assert!(!is_search_new_tab_v1_source_enabled(
            Some(&mut prefs),
            &off,
            false
        ));
        assert_eq!(prefs.get_string(K_NEW_TAB_V1_SOURCE_SUFFIX), "c");

        // ليس أول تشغيل: لاحقة "b"، والـfeature المفعّل وحده
        // لا يكفي (المستخدمون الحاليون خارج الدراسة).
        let mut prefs = FakePrefService::default();
        let on = FakeFeatureList {
            enabled_symbols: vec!["kSearchNewTabV1Source"],
            ..Default::default()
        };
        assert!(!is_search_new_tab_v1_source_enabled(
            Some(&mut prefs),
            &on,
            false
        ));
        assert_eq!(prefs.get_string(K_NEW_TAB_V1_SOURCE_SUFFIX), "b");
        assert!(!prefs.get_boolean(K_NEW_TAB_V1_SOURCE_ENABLED_AT_FIRST_RUN));

        // أول تشغيل مفعّل: يثبت ويبقى مفعّلًا بعدها بلا قراءة
        // الـfeature (قصر دائرة الأصل).
        let mut prefs = FakePrefService::default();
        assert!(is_search_new_tab_v1_source_enabled(
            Some(&mut prefs),
            &on,
            true
        ));
        assert!(prefs.get_boolean(K_NEW_TAB_V1_SOURCE_ENABLED_AT_FIRST_RUN));
        let reads_before = on.reads.get();
        let off_fresh = FakeFeatureList::default();
        assert!(is_search_new_tab_v1_source_enabled(
            Some(&mut prefs),
            &off_fresh,
            false
        ));
        assert_eq!(off_fresh.reads.get(), 0);
        assert_eq!(on.reads.get(), reads_before);
    }

    /// بند 19: `CHECK(local_state)` إيقاف فوري كما الأصل؛
    /// الفراغ مستحيل لأن المستدعي يمرر خدمة prefs حية.
    #[test]
    #[should_panic(expected = "CHECK failed: local_state")]
    fn null_local_state_panics_like_check() {
        let off = FakeFeatureList::default();
        let _ = is_search_new_tab_v1_source_enabled(None, &off, true);
    }
}
