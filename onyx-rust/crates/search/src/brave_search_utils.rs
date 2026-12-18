// Copyright (c) 2021 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// you can obtain one at http://mozilla.org/MPL/2.0/.

//! أدوات Brave Search — ترجمة حرفية إلى Rust من brave-core
//! (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفات بترتيب الأصل وقيمها وفروعها حرفيًا:
//! - `components/brave_search/common/brave_search_utils.h`
//! - `components/brave_search/common/brave_search_utils.cc`
//! - انعكاس `components/brave_search/common/brave_search_utils_unittest.cc`
//!   (حقوق 2025) بحالاته الثماني بنفس البيانات والترتيب.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `GURL` و`url::Origin` و`url::kHttpsScheme` (Chromium
//!   `url/`، ليست في اللقطة): المدخل مكوّنات محللة
//!   ([`UrlParts`]) كما يعيدها `GURL`
//!   (`is_valid()`/`SchemeIs()`/`host()`/`spec()`)، وبناء
//!   قائمة الأصول من `kVettedHosts` بـ`Origin::Create`
//!   يقابله استخراج مضيف كل ثابت حرفيًا (الثوابت أصول
//!   `https://` بلا مسار في الأصل). أي اختلاف في تطبيع
//!   المضيف (حالة الأحرف، IDNA، المنفذ) عند حد الربط.
//! - `net::AppendOrReplaceQueryParameter` (Chromium
//!   `net/base/url_util.h`) حد [`NetBoundary`]؛ ترميز
//!   الاستعلام واستبدال المعامل القائم خلف الحد.
//! - فرع `#if BUILDFLAG(ENABLE_AI_CHAT)`:
//!   `ai_chat::features::IsShowAIChatInputOnNewTabPageEnabled`
//!   و`ai_chat::prefs::kNtpInputSourceSuffix` من مكوّن
//!   AI Chat (قيمته الحرفية من
//!   `components/ai_chat/core/common/pref_names.h`) حد
//!   [`AiChatNewTabSource`]؛ `None` يقابل بناءً بلا
//!   `ENABLE_AI_CHAT` فلا يُقرأ الفرع أصلًا كما في الأصل.
//!   منطق AI Chat نفسه يُترجم مع مكوّنه لا هنا، وبديل
//!   الاختبار مبرمج بالنتائج المتوقعة في اختبار الأصل.
//! - `base::FeatureList` و`PrefService` حدود في
//!   [`crate::brave_search_features`].
//! - محرك بحث Brave خدمة بسيرفر ليست في السورس؛ هذه
//!   الوحدة عميل فقط وثوابت النطاقات باقية حرفيًا حتى يقوم
//!   مقابل للخدمة عندنا، ولا تُخترع خدمة.

use crate::brave_search_features::{
    is_search_new_tab_v1_source_enabled, FeatureList, PrefService,
    K_BRAVE_SEARCH_DEFAULT_API_FEATURE,
};
use crate::brave_search_pref_names::K_NEW_TAB_V1_SOURCE_SUFFIX;

/// يقابل `kVettedHosts` في `brave_search`:
/// `base::MakeFixedFlatSet<std::string_view>(base::sorted_unique, {...})`
/// بالقيم والترتيب حرفيًا (مرتبة فريدة كما في الأصل).
pub const K_VETTED_HOSTS: [&str; 7] = [
    "https://safesearch.brave.com",
    "https://safesearch.brave.software",
    "https://safesearch.bravesoftware.com",
    "https://search-dev-local.brave.com",
    "https://search.brave.com",
    "https://search.brave.software",
    "https://search.bravesoftware.com",
];

/// يقابل `ai_chat::prefs::kNtpInputSourceSuffix` من
/// `components/ai_chat/core/common/pref_names.h` حرفيًا؛
/// يُقرأ هنا في فرع `ENABLE_AI_CHAT` فقط كما في الأصل.
pub const K_NTP_INPUT_SOURCE_SUFFIX: &str = "brave.ai_chat.ntp_input_source_suffix";

/// مكوّنات رابط محللة كما يعيدها `GURL` في الأصل
/// (`is_valid()`/`SchemeIs()`/`host()`/`spec()`). بناء هذا
/// من نص رابط عمل حد الربط (`GURL`)، لا هنا.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UrlParts {
    /// `url.is_valid()`
    pub is_valid: bool,
    /// المخطط كما طبّعه `GURL` (أحرف صغيرة في الأصل)؛
    /// `SchemeIs(url::kHttpsScheme)` يقابله مقارنة بـ`"https"`.
    pub scheme: String,
    /// المضيف كما طبّعه `GURL`؛ فارغ إن لم يوجد مضيف.
    pub host: String,
    /// `url.spec()` كما طبّعه `GURL`.
    pub spec: String,
}

impl UrlParts {
    /// يقابل `url.SchemeIs(url::kHttpsScheme)`.
    pub fn scheme_is_https(&self) -> bool {
        self.scheme == "https"
    }
}

/// حد `net::AppendOrReplaceQueryParameter` (Chromium، ليست
/// في اللقطة).
pub trait NetBoundary {
    /// يقابل `net::AppendOrReplaceQueryParameter(url, name, value)`
    /// ويعيد `spec()` الناتج؛ الترميز والاستبدال خلف الحد.
    fn append_or_replace_query_parameter(&self, url_spec: &str, name: &str, value: &str) -> String;
}

/// حد فرع `ENABLE_AI_CHAT` من مكوّن AI Chat:
/// `ai_chat::features::IsShowAIChatInputOnNewTabPageEnabled`.
pub trait AiChatNewTabSource {
    /// يقابل
    /// `ai_chat::features::IsShowAIChatInputOnNewTabPageEnabled(local_state, is_first_run)`.
    fn is_show_ai_chat_input_on_new_tab_page_enabled(
        &mut self,
        local_state: &mut dyn PrefService,
        is_first_run: bool,
    ) -> bool;
}

/// يقابل `IsAllowedHost(const GURL& origin)` بفروع الأصل:
/// الرفض إن لم يكن الرابط صالحًا أو لم يكن مخططه `https`،
/// ثم مطابقة المضيف حرفيًا مع مضيف أي أصل موثوق
/// (`OriginList()` المبنية من `kVettedHosts`).
pub fn is_allowed_host(origin: &UrlParts) -> bool {
    if !origin.is_valid || !origin.scheme_is_https() {
        return false;
    }
    // OriginList() في الأصل: url::Origin::Create(GURL(host))
    // لكل ثابت؛ الثوابت أصول https بلا مسار فالمضيف ما بعد
    // "https://" حرفيًا.
    for safe_origin in K_VETTED_HOSTS {
        let safe_host = safe_origin.strip_prefix("https://").unwrap_or(safe_origin);
        if safe_host == origin.host {
            return true;
        }
    }
    false
}

/// يقابل `IsDefaultAPIEnabled()`:
/// `return base::FeatureList::IsEnabled(
/// brave_search::features::kBraveSearchDefaultAPIFeature);`
pub fn is_default_api_enabled(feature_list: &dyn FeatureList) -> bool {
    feature_list.is_enabled(&K_BRAVE_SEARCH_DEFAULT_API_FEATURE)
}

/// Appends the `source` query param (`newtab`, `newtab_v1{b,c}` or
/// `newtab_v2{b,c}`) to `url` so Brave Search can distinguish NTP searchbox
/// traffic from other entry points. Should only be called when `url` is a Brave
/// Search URL.
///
/// يقابل `OverrideWithNewTabSource(url, local_state,
/// is_first_run)` بفروع الأصل وترتيبها: الافتراضي
/// `"newtab"`، ثم `newtab_v1` + اللاحقة إن فُعّل مصدر
/// v1، ثم في بناء `ENABLE_AI_CHAT` فقط (`ai_chat` ليس
/// `None`) `newtab_v2` + لاحقة AI Chat إن فُعّل إدخاله —
/// ويطغى على v1 كما في الأصل — ثم إلحاق معامل `source`
/// أو استبداله عند حد `net`. `CHECK(local_state)` داخل
/// `IsSearchNewTabV1SourceEnabled` إيقاف فوري كما الأصل
/// (بند 19).
pub fn override_with_new_tab_source(
    url: &UrlParts,
    local_state: Option<&mut dyn PrefService>,
    feature_list: &dyn FeatureList,
    is_first_run: bool,
    ai_chat: Option<&mut dyn AiChatNewTabSource>,
    net: &dyn NetBoundary,
) -> String {
    // CHECK(local_state) في IsSearchNewTabV1SourceEnabled
    // أول ما يمس local_state في الأصل؛ نمرره كما هو ليقع
    // الإيقاف الفوري في موضعه (بند 19). بعدها المرجع حي.
    let mut source = "newtab".to_string();
    // نحتاج local_state بعد النداء؛ عند الفراغ نمرره كما
    // هو فيقع CHECK داخل النداء في موضعه (بند 19).
    let Some(local_state) = local_state else {
        is_search_new_tab_v1_source_enabled(None, feature_list, is_first_run);
        unreachable!("CHECK(local_state) panics above");
    };
    let v1_enabled =
        is_search_new_tab_v1_source_enabled(Some(&mut *local_state), feature_list, is_first_run);
    if v1_enabled {
        source = format!(
            "newtab_v1{}",
            local_state.get_string(K_NEW_TAB_V1_SOURCE_SUFFIX)
        );
    }
    // #if BUILDFLAG(ENABLE_AI_CHAT)
    if let Some(ai_chat) = ai_chat {
        if ai_chat.is_show_ai_chat_input_on_new_tab_page_enabled(local_state, is_first_run) {
            source = format!(
                "newtab_v2{}",
                local_state.get_string(K_NTP_INPUT_SOURCE_SUFFIX)
            );
        }
    }
    net.append_or_replace_query_parameter(&url.spec, "source", &source)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::brave_search_features::test_support::{FakeFeatureList, FakePrefService};
    use crate::brave_search_pref_names::K_NEW_TAB_V1_SOURCE_ENABLED_AT_FIRST_RUN;

    /// يحاكي ما يعيده `GURL` لمدخلات اختبار الأصل فقط:
    /// تقسيم المخطط والمضيف من نص الرابط. تحليل `GURL`
    /// الحقيقي حد ربط موثق في رأس الملف.
    fn gurl(spec: &str) -> UrlParts {
        let (scheme, rest) = spec.split_once("://").unwrap_or(("", spec));
        let host = rest.split('/').next().unwrap_or("").to_string();
        UrlParts {
            is_valid: !scheme.is_empty() && !host.is_empty(),
            scheme: scheme.to_string(),
            host,
            spec: spec.to_string(),
        }
    }

    /// بديل حد `net` لمدخلات الاختبار: إلحاق `&source=...`
    /// كما يتوقع اختبار الأصل؛ الاستبدال والترميز خلف الحد.
    struct FakeNet;
    impl NetBoundary for FakeNet {
        fn append_or_replace_query_parameter(
            &self,
            url_spec: &str,
            name: &str,
            value: &str,
        ) -> String {
            format!("{url_spec}&{name}={value}")
        }
    }

    /// بديل حد AI Chat مبرمج بنتائج اختبار الأصل المتوقعة
    /// (قرار + لاحقة تُكتب إن وجدت)؛ منطق AI Chat نفسه
    /// يُترجم مع مكوّنه لا هنا.
    struct ScriptedAiChat {
        steps: std::collections::VecDeque<(bool, Option<&'static str>)>,
    }
    impl AiChatNewTabSource for ScriptedAiChat {
        fn is_show_ai_chat_input_on_new_tab_page_enabled(
            &mut self,
            local_state: &mut dyn PrefService,
            _is_first_run: bool,
        ) -> bool {
            let (enabled, suffix) = self.steps.pop_front().unwrap_or((false, None));
            if let Some(suffix) = suffix {
                if local_state.get_string(K_NTP_INPUT_SOURCE_SUFFIX).is_empty() {
                    local_state.set_string(K_NTP_INPUT_SOURCE_SUFFIX, suffix);
                }
            }
            enabled
        }
    }

    fn ai_chat_off() -> ScriptedAiChat {
        // منشئ BraveSearchUtilsUnitTest يثبّت feature AI Chat
        // معطّلًا حتى لا تعتمد توقعات newtab_v1 على افتراضيه.
        ScriptedAiChat {
            steps: [(false, None)].into_iter().collect(),
        }
    }

    /// انعكاس `BraveSearchUtilsUnitTest.IsAllowedHost`
    /// بنفس البيانات والترتيب.
    #[test]
    fn is_allowed_host_mirrors_unittest() {
        assert!(is_allowed_host(&gurl("https://safesearch.brave.com")));
        // من عندنا: المضيف السابع الذي لا يختبره الأصل.
        assert!(is_allowed_host(&gurl("https://safesearch.brave.software")));
        assert!(is_allowed_host(&gurl(
            "https://safesearch.bravesoftware.com"
        )));
        assert!(is_allowed_host(&gurl("https://search-dev-local.brave.com")));
        assert!(is_allowed_host(&gurl("https://search.brave.com")));
        assert!(is_allowed_host(&gurl("https://search.brave.software")));
        assert!(is_allowed_host(&gurl("https://search.bravesoftware.com")));

        // not https
        assert!(!is_allowed_host(&gurl("http://safesearch.brave.com")));
        // not allowed domains
        assert!(!is_allowed_host(&gurl("https://earch.brave.com")));
        assert!(!is_allowed_host(&gurl("https://brave.com")));
        assert!(!is_allowed_host(&gurl("https://a.search.brave.com")));
        assert!(!is_allowed_host(&gurl("https://search.brave.com.au")));
    }

    /// انعكاس `AppendsNewTabSource`.
    #[test]
    fn appends_new_tab_source_mirrors_unittest() {
        // SetUp: RegisterBooleanPref(kNewTabV1SourceEnabledAtFirstRun, false)
        // وRegisterStringPref(kNewTabV1SourceSuffix, "") — افتراضيا البديل.
        let mut local_state = FakePrefService::default();
        let feature_list = FakeFeatureList::default();
        let url = gurl("https://search.brave.com/search?q=test");
        assert_eq!(
            "https://search.brave.com/search?q=test&source=newtab",
            override_with_new_tab_source(
                &url,
                Some(&mut local_state),
                &feature_list,
                false,
                Some(&mut ai_chat_off()),
                &FakeNet,
            )
        );
    }

    /// انعكاس `AppendsNewTabV1Source`.
    #[test]
    fn appends_new_tab_v1_source_mirrors_unittest() {
        let mut local_state = FakePrefService::default();
        // feature_list_.InitAndEnableFeature(features::kSearchNewTabV1Source)
        let feature_list = FakeFeatureList {
            enabled_symbols: vec!["kSearchNewTabV1Source"],
            ..Default::default()
        };
        let url = gurl("https://search.brave.com/search?q=test");
        assert_eq!(
            "https://search.brave.com/search?q=test&source=newtab_v1c",
            override_with_new_tab_source(
                &url,
                Some(&mut local_state),
                &feature_list,
                true,
                Some(&mut ai_chat_off()),
                &FakeNet,
            )
        );
        // Once enabled at first run, it stays enabled.
        assert_eq!(
            "https://search.brave.com/search?q=test&source=newtab_v1c",
            override_with_new_tab_source(
                &url,
                Some(&mut local_state),
                &feature_list,
                false,
                Some(&mut ai_chat_off()),
                &FakeNet,
            )
        );
    }

    /// انعكاس `NewTabV1SourceNotEnabledAfterFirstRun`.
    #[test]
    fn new_tab_v1_source_not_enabled_after_first_run_mirrors_unittest() {
        let mut local_state = FakePrefService::default();
        let feature_list = FakeFeatureList {
            enabled_symbols: vec!["kSearchNewTabV1Source"],
            ..Default::default()
        };
        let url = gurl("https://search.brave.com/search?q=test");
        // The feature is only enabled for users who installed while it was enabled.
        assert_eq!(
            "https://search.brave.com/search?q=test&source=newtab",
            override_with_new_tab_source(
                &url,
                Some(&mut local_state),
                &feature_list,
                false,
                Some(&mut ai_chat_off()),
                &FakeNet,
            )
        );
    }

    /// انعكاس `AppendsNewTabV1BSourceForExistingPref`.
    #[test]
    fn appends_new_tab_v1b_source_for_existing_pref_mirrors_unittest() {
        let mut local_state = FakePrefService::default();
        local_state.set_boolean(K_NEW_TAB_V1_SOURCE_ENABLED_AT_FIRST_RUN, true);
        let feature_list = FakeFeatureList::default();
        let url = gurl("https://search.brave.com/search?q=test");
        assert_eq!(
            "https://search.brave.com/search?q=test&source=newtab_v1b",
            override_with_new_tab_source(
                &url,
                Some(&mut local_state),
                &feature_list,
                false,
                Some(&mut ai_chat_off()),
                &FakeNet,
            )
        );
        assert_eq!(
            "https://search.brave.com/search?q=test&source=newtab_v1b",
            override_with_new_tab_source(
                &url,
                Some(&mut local_state),
                &feature_list,
                true,
                Some(&mut ai_chat_off()),
                &FakeNet,
            )
        );
    }

    /// انعكاس `AppendsNewTabV2Source` (فرع `ENABLE_AI_CHAT`؛
    /// قرار AI Chat حد مبرمج بنتيجة الأصل المتوقعة).
    #[test]
    fn appends_new_tab_v2_source_mirrors_unittest() {
        let mut local_state = FakePrefService::default();
        let feature_list = FakeFeatureList::default();
        let mut ai_chat = ScriptedAiChat {
            steps: [(true, Some("b"))].into_iter().collect(),
        };
        let url = gurl("https://search.brave.com/search?q=test");
        assert_eq!(
            "https://search.brave.com/search?q=test&source=newtab_v2b",
            override_with_new_tab_source(
                &url,
                Some(&mut local_state),
                &feature_list,
                false,
                Some(&mut ai_chat),
                &FakeNet,
            )
        );
    }

    /// انعكاس `AppendsNewTabV2CSourceAtFirstRun`.
    #[test]
    fn appends_new_tab_v2c_source_at_first_run_mirrors_unittest() {
        let mut local_state = FakePrefService::default();
        let feature_list = FakeFeatureList::default();
        let mut ai_chat = ScriptedAiChat {
            steps: [(true, Some("c")), (true, None)].into_iter().collect(),
        };
        let url = gurl("https://search.brave.com/search?q=test");
        assert_eq!(
            "https://search.brave.com/search?q=test&source=newtab_v2c",
            override_with_new_tab_source(
                &url,
                Some(&mut local_state),
                &feature_list,
                true,
                Some(&mut ai_chat),
                &FakeNet,
            )
        );
        assert_eq!(
            "https://search.brave.com/search?q=test&source=newtab_v2c",
            override_with_new_tab_source(
                &url,
                Some(&mut local_state),
                &feature_list,
                false,
                Some(&mut ai_chat),
                &FakeNet,
            )
        );
    }

    /// انعكاس `AppendsNewTabV2BSourceForExistingPref`.
    #[test]
    fn appends_new_tab_v2b_source_for_existing_pref_mirrors_unittest() {
        let mut local_state = FakePrefService::default();
        // local_state_.SetBoolean(ai_chat::prefs::kNtpInputDayZeroEnabled, true)
        local_state.set_boolean("brave.ai_chat.ntp_input_day_zero_enabled", true);
        let feature_list = FakeFeatureList::default();
        let mut ai_chat = ScriptedAiChat {
            steps: [(true, Some("b"))].into_iter().collect(),
        };
        let url = gurl("https://search.brave.com/search?q=test");
        assert_eq!(
            "https://search.brave.com/search?q=test&source=newtab_v2b",
            override_with_new_tab_source(
                &url,
                Some(&mut local_state),
                &feature_list,
                false,
                Some(&mut ai_chat),
                &FakeNet,
            )
        );
    }

    /// من عندنا: `IsDefaultAPIEnabled` يقرأ حد `FeatureList`
    /// بالـfeature نفسه، وبناء بلا `ENABLE_AI_CHAT`
    /// (`ai_chat = None`) لا يقرأ فرع v2 أصلًا.
    #[test]
    fn default_api_and_no_ai_chat_build() {
        let off = FakeFeatureList::default();
        assert!(!is_default_api_enabled(&off));
        let on = FakeFeatureList {
            enabled_symbols: vec!["kBraveSearchDefaultAPIFeature"],
            ..Default::default()
        };
        assert!(is_default_api_enabled(&on));

        let mut local_state = FakePrefService::default();
        let url = gurl("https://search.brave.com/search?q=test");
        assert_eq!(
            "https://search.brave.com/search?q=test&source=newtab",
            override_with_new_tab_source(&url, Some(&mut local_state), &off, false, None, &FakeNet,)
        );
    }
}
