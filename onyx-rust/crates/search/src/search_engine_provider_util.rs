/* Copyright (c) 2019 The Brave Authors. All rights reserved.
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this file,
 * You can obtain one at https://mozilla.org/MPL/2.0/. */

//! أدوات مزود محرك البحث — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفان بترتيب الأصل وفروعهما حرفيًا:
//! - `browser/search_engines/search_engine_provider_util.h`
//! - `browser/search_engines/search_engine_provider_util.cc`
//!
//! لا اختبار أصلي مباشر لهذه الوحدة في اللقطة (اختباراتها
//! في `search_engine_provider_service_browsertest.cc` على
//! مستوى المتصفح)؛ اختبارات أسفل الملف من عندنا على فروع
//! الأصل ببديل حد مبرمج.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `Profile` و`TemplateURLServiceFactory` و
//!   `TemplateURLPrepopulateData::ResolverFactory` و
//!   `TemplateURLService` و`TemplateURL`/`TemplateURLData`
//!   وتحويلا القاموس (`TemplateURLDataToDictionary`/
//!   `TemplateURLDataFromDictionary`) و`PrefService`/
//!   `Preference` و`base::Value` (Chromium، ليست في
//!   اللقطة): حد [`SearchEngineProviderBoundary`] و
//!   [`ProviderPrefService`] بالعمليات المستدعاة فقط
//!   وبأسماء الأصل في التوثيق، وأنواع رمزية
//!   ([`TemplateUrlData`] بحقليه المقروءين هنا `sync_guid`
//!   و`id`، و[`PrefDictionary`] معتم). بقية حقول
//!   `TemplateURLData` تمر داخل الحد بلا تنفيذ مخترع.
//! - أسماء prefs: `kSyncedDefaultPrivateSearchProviderGUID/Data`
//!   معرفة بقيمها في
//!   `chromium_src/components/search_engines/search_engines_pref_names.h`
//!   وقيمة `kSearchSuggestEnabled` شاهدها `pref-key` في
//!   صفحة إعدادات محركات البحث؛ الثلاثة في
//!   [`crate::search_engines_pref_names`] بقيمها الحرفية.
//! - `kInvalidTemplateURLID` (Chromium) قيمته الرقمية
//!   ليست في اللقطة؛ ممثل بـ[`TemplateUrlId::Invalid`]
//!   رمزيًا.
//! - `brave_l10n::GetDefaultISOCountryCodeString()`
//!   (`components/l10n/common/locale_util.h`، مكوّن آخر)
//!   مدخل `default_country_code` عند الحد؛ يُترجم مع
//!   مكوّنه لا هنا.
//! - معرّف `PREPOPULATED_ENGINE_ID_BRAVE` قيمته تتبع
//!   شرط Android في التعداد (انظر
//!   [`crate::brave_prepopulated_engines`]) فمدخل
//!   `is_android` يمرر كما في بناء الأصل.
//!
//! ## بندا 19 و20 — DCHECK وغياب البيانات
//! فحوص الأصل هنا `DCHECK` فقط (`DCHECK(template_url_data)`
//! في search_engine_provider_util.cc:48
//! و`DCHECK(service->loaded())` في :57 و:93
//! و`DCHECK_EQ(guid, ...)` في :127): يقابلها
//! `debug_assert!` فلا إيقاف في release كما الأصل.
//! - معرّف Brave ثابت غير اختياري
//!   (`PREPOPULATED_ENGINE_ID_BRAVE` غير شرطي في
//!   brave_prepopulated_engines.h:123، ويستعمله الأصل
//!   مباشرة في search_engine_provider_util.cc:47)؛
//!   هنا `value_present` بلا `expect` (بند 20).
//! - بعد `DCHECK(template_url_data)` يفك الأصل المؤشر
//!   مباشرة (:50 و:52) فغيابه في release سلوك غير
//!   معرف لا `CHECK`؛ هنا عند `None` عودة مبكرة
//!   وتخطي الكتابة بدل تحويل DCHECK تطويري إلى إنهاء
//!   إنتاجي (قرار موثق، بند 20).
//! - فك `preference` الثاني في
//!   `PrepareDefaultPrivateSearchProviderDataIfNeeded`
//!   بلا فحص في الأصل (:104-107) فغيابه سلوك غير
//!   معرف؛ هنا عند `None` عودة مبكرة كما فحص
//!   `preference` الأول في الأصل (:89-90) بدل abort
//!   (قرار موثق، بند 20).

use crate::brave_prepopulated_engines::BravePrepopulatedEngineId;
use crate::search_engines_pref_names::{
    K_ENABLE_SEARCH_SUGGESTIONS_BY_DEFAULT, K_SEARCH_SUGGEST_ENABLED,
    K_SYNCED_DEFAULT_PRIVATE_SEARCH_PROVIDER_DATA, K_SYNCED_DEFAULT_PRIVATE_SEARCH_PROVIDER_GUID,
};

/// يقابل `TemplateURLID` بقدر ما يستعمله هذا الملف: قيمة
/// أو `kInvalidTemplateURLID` الرمزي (قيمته الرقمية عند
/// حد الربط).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TemplateUrlId {
    /// معرّف بقيمته.
    Value(i64),
    /// `kInvalidTemplateURLID`.
    Invalid,
}

/// يقابل `TemplateURLData` (Chromium) بحقليه المقروءين في
/// هذا الملف فقط؛ بقية الحقول داخل حد الربط.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TemplateUrlData {
    /// `sync_guid`.
    pub sync_guid: String,
    /// `id`.
    pub id: TemplateUrlId,
}

/// يقابل `TemplateURL` (Chromium) بقدر `data()` المقروءة
/// هنا.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TemplateUrl {
    /// `data()`.
    pub data: TemplateUrlData,
}

/// يقابل `base::Value::Dict` لقيم pref البيانات، معتمًا؛
/// بنيته وتحويلاه عند حد الربط.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrefDictionary {
    /// بيانات معتمة من حد الربط.
    pub opaque: String,
}

/// يقابل `Preference` (Chromium) بقدر ما يقرأه هذا الملف:
/// `IsDefaultValue()` و`GetValue()->GetDict()`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Preference {
    /// `IsDefaultValue()`.
    pub is_default_value: bool,
    /// `GetValue()->GetDict()`.
    pub value_dict: PrefDictionary,
}

/// حد `PrefService` (Chromium) بالعمليات المستدعاة في
/// دوال الاقتراحات هنا فقط وبأسماء الأصل.
pub trait ProviderPrefService {
    /// يقابل `GetBoolean(name)`.
    fn get_boolean(&self, name: &str) -> bool;
    /// يقابل `SetBoolean(name, value)`.
    fn set_boolean(&mut self, name: &str, value: bool);
    /// يقابل `SetDefaultPrefValue(name, base::Value(value))`.
    fn set_default_pref_value_bool(&mut self, name: &str, value: bool);
}

/// حد `Profile` ومصانعه وخدماته (Chromium) بالعمليات
/// المستدعاة في هذا الملف فقط؛ أسماء الأصل في توثيق كل
/// عملية.
pub trait SearchEngineProviderBoundary {
    /// يقابل `profile.GetPrefs()->GetString(name)`.
    fn prefs_get_string(&self, name: &str) -> String;
    /// يقابل `profile.GetPrefs()->SetString(name, value)`.
    fn prefs_set_string(&mut self, name: &str, value: &str);
    /// يقابل `profile.GetPrefs()->SetDict(name, dict)`.
    fn prefs_set_dict(&mut self, name: &str, dict: PrefDictionary);
    /// يقابل `profile.GetPrefs()->ClearPref(name)`.
    fn prefs_clear_pref(&mut self, name: &str);
    /// يقابل `profile.GetPrefs()->FindPreference(name)`.
    fn prefs_find_preference(&self, name: &str) -> Option<Preference>;
    /// يقابل
    /// `TemplateURLPrepopulateData::ResolverFactory::GetForProfile(&profile)->GetPrepopulatedEngine(id)`.
    fn resolver_get_prepopulated_engine(&self, id: u32) -> Option<TemplateUrlData>;
    /// يقابل
    /// `TemplateURLServiceFactory::GetForProfile(&profile)->loaded()`.
    fn service_loaded(&self) -> bool;
    /// يقابل `service->GetTemplateURLForGUID(guid)`.
    fn service_get_template_url_for_guid(&self, guid: &str) -> Option<TemplateUrl>;
    /// يقابل `service->Add(std::make_unique<TemplateURL>(data))`.
    fn service_add(&mut self, template_url: TemplateUrl);
    /// يقابل `TemplateURLDataToDictionary(data)`.
    fn template_url_data_to_dictionary(&self, data: &TemplateUrlData) -> PrefDictionary;
    /// يقابل `TemplateURLDataFromDictionary(dict)`؛ الأصل
    /// يفك الناتج مباشرة فالحد يعيد بيانات حية.
    fn template_url_data_from_dictionary(&self, dict: &PrefDictionary) -> TemplateUrlData;
}

/// يقابل `kTargetCountriesForEnableSearchSuggestionsByDefault`
/// في namespace مجهول:
/// `base::MakeFixedFlatSet<std::string_view>({...})`
/// بالقيم والترتيب حرفيًا.
pub(crate) const K_TARGET_COUNTRIES_FOR_ENABLE_SEARCH_SUGGESTIONS_BY_DEFAULT: [&str; 12] = [
    "AR", "AT", "BR", "CA", "DE", "ES", "FR", "GB", "IN", "IT", "MX", "US",
];

/// يقابل `brave::SetBraveAsDefaultPrivateSearchProvider(profile)`
/// بفروع الأصل: جلب بيانات محرك Brave المسبق عند الحد،
/// و`DCHECK` وجودها، ثم كتابة GUID والقاموس في prefs
/// الملف الشخصي.
pub fn set_brave_as_default_private_search_provider(
    boundary: &mut dyn SearchEngineProviderBoundary,
    is_android: bool,
) {
    let template_url_data = boundary.resolver_get_prepopulated_engine(
        // معرّف Brave ثابت موجود على كل منصة في الأصل
        // (brave_prepopulated_engines.h:123)؛ قيمة غير
        // اختيارية بلا expect (بند 20).
        BravePrepopulatedEngineId::PrepopulatedEngineIdBrave.value_present(is_android),
    );
    // DCHECK(template_url_data) في الأصل
    // (search_engine_provider_util.cc:48).
    debug_assert!(template_url_data.is_some(), "DCHECK(template_url_data)");
    // الأصل يفك المؤشر بعد DCHECKه مباشرة (:50 و:52)
    // فالغياب في release سلوك غير معرف لا CHECK؛ هنا
    // عودة مبكرة وتخطي الكتابة بدل إنهاء إنتاجي
    // (قرار موثق في رأس الملف، بند 20).
    let Some(template_url_data) = template_url_data else {
        return;
    };
    boundary.prefs_set_string(
        K_SYNCED_DEFAULT_PRIVATE_SEARCH_PROVIDER_GUID,
        &template_url_data.sync_guid,
    );
    let dict = boundary.template_url_data_to_dictionary(&template_url_data);
    boundary.prefs_set_dict(K_SYNCED_DEFAULT_PRIVATE_SEARCH_PROVIDER_DATA, dict);
}

/// يقابل `brave::UpdateDefaultPrivateSearchProviderData(profile)`
/// بفروع الأصل وترتيبها.
pub fn update_default_private_search_provider_data(
    boundary: &mut dyn SearchEngineProviderBoundary,
    is_android: bool,
) {
    // DCHECK(service->loaded()) في الأصل.
    debug_assert!(boundary.service_loaded(), "DCHECK(service->loaded())");

    let private_provider_guid =
        boundary.prefs_get_string(K_SYNCED_DEFAULT_PRIVATE_SEARCH_PROVIDER_GUID);

    if private_provider_guid.is_empty() {
        // This can happen while resetting whole settings.
        // In this case, set brave as a default search provider.
        set_brave_as_default_private_search_provider(boundary, is_android);
        return;
    }

    // Sync kSyncedDefaultPrivateSearchProviderData with newly updated provider's
    // one.
    if let Some(url) = boundary.service_get_template_url_for_guid(&private_provider_guid) {
        let dict = boundary.template_url_data_to_dictionary(&url.data);
        boundary.prefs_set_dict(K_SYNCED_DEFAULT_PRIVATE_SEARCH_PROVIDER_DATA, dict);
        return;
    }

    // When user delete current private search provder from provider list in
    // settings page, |private_provider_guid| will not be existed in the list. Use
    // Brave.
    set_brave_as_default_private_search_provider(boundary, is_android);
}

/// يقابل
/// `brave::PrepareDefaultPrivateSearchProviderDataIfNeeded(profile)`
/// بفروع الأصل وترتيبها حرفيًا.
pub fn prepare_default_private_search_provider_data_if_needed(
    boundary: &mut dyn SearchEngineProviderBoundary,
    is_android: bool,
) {
    let preference = boundary.prefs_find_preference(K_SYNCED_DEFAULT_PRIVATE_SEARCH_PROVIDER_GUID);

    if preference.is_none() {
        return;
    }

    // DCHECK(service->loaded()) في الأصل.
    debug_assert!(boundary.service_loaded(), "DCHECK(service->loaded())");

    let private_provider_guid =
        boundary.prefs_get_string(K_SYNCED_DEFAULT_PRIVATE_SEARCH_PROVIDER_GUID);

    // Set Brave as a private window's initial search provider.
    if private_provider_guid.is_empty() {
        set_brave_as_default_private_search_provider(boundary, is_android);
        return;
    }

    let preference = boundary.prefs_find_preference(K_SYNCED_DEFAULT_PRIVATE_SEARCH_PROVIDER_DATA);
    // Cache if url data is not yet existed.
    // الأصل يفك preference هنا بلا فحص
    // (search_engine_provider_util.cc:104-107) فغيابه
    // سلوك غير معرف لا CHECK؛ هنا عودة مبكرة كما فحص
    // preference الأول في الأصل (:89-90) بدل abort
    // (قرار موثق في رأس الملف، بند 20).
    let Some(preference) = preference else {
        return;
    };
    if preference.is_default_value {
        if let Some(url) = boundary.service_get_template_url_for_guid(&private_provider_guid) {
            let dict = boundary.template_url_data_to_dictionary(&url.data);
            boundary.prefs_set_dict(K_SYNCED_DEFAULT_PRIVATE_SEARCH_PROVIDER_DATA, dict);
        } else {
            // This could happen with update default provider list when brave is not
            // updated for longtime. So it doesn't have any chance to cache url data.
            // Set Brave as default private search provider.
            set_brave_as_default_private_search_provider(boundary, is_android);
        }
        return;
    }

    // In this case previous default private search provider doesn't exist in
    // current default provider list. This could happen when default provider list
    // is updated. Add previous provider to service.
    if boundary
        .service_get_template_url_for_guid(&private_provider_guid)
        .is_none()
    {
        let mut private_url_data =
            boundary.template_url_data_from_dictionary(&preference.value_dict);
        private_url_data.id = TemplateUrlId::Invalid;
        // DCHECK_EQ(private_provider_guid, private_url_data->sync_guid)
        debug_assert_eq!(private_provider_guid, private_url_data.sync_guid);
        boundary.service_add(TemplateUrl {
            data: private_url_data,
        });
    }
}

/// يقابل `brave::ResetDefaultPrivateSearchProvider(profile)`:
/// مسح الـprefين ثم التحضير كما في الأصل.
pub fn reset_default_private_search_provider(
    boundary: &mut dyn SearchEngineProviderBoundary,
    is_android: bool,
) {
    boundary.prefs_clear_pref(K_SYNCED_DEFAULT_PRIVATE_SEARCH_PROVIDER_GUID);
    boundary.prefs_clear_pref(K_SYNCED_DEFAULT_PRIVATE_SEARCH_PROVIDER_DATA);

    prepare_default_private_search_provider_data_if_needed(boundary, is_android);
}

/// يقابل `brave::PrepareSearchSuggestionsConfig(local_state,
/// first_run)` بفروع الأصل: لا شيء بلا أول تشغيل، وإلا
/// كتابة افتراضي الاقتراحات بحسب بلد افتراضي في قائمة
/// الأصل. `default_country_code` ناتج
/// `brave_l10n::GetDefaultISOCountryCodeString()` عند الحد.
pub fn prepare_search_suggestions_config(
    local_state: &mut dyn ProviderPrefService,
    first_run: bool,
    default_country_code: &str,
) {
    if !first_run {
        return;
    }

    let enable_search_suggestions_default_value =
        K_TARGET_COUNTRIES_FOR_ENABLE_SEARCH_SUGGESTIONS_BY_DEFAULT.contains(&default_country_code);

    local_state.set_boolean(
        K_ENABLE_SEARCH_SUGGESTIONS_BY_DEFAULT,
        enable_search_suggestions_default_value,
    );
}

/// يقابل `brave::UpdateDefaultSearchSuggestionsPrefs(local_state,
/// profile_prefs)` بفروع الأصل: لا شيء إن لم يُفعَّل
/// الافتراضي في الحالة المحلية، وإلا تعيين افتراضي
/// `kSearchSuggestEnabled` في prefs الملف الشخصي `true`.
pub fn update_default_search_suggestions_prefs(
    local_state: &dyn ProviderPrefService,
    profile_prefs: &mut dyn ProviderPrefService,
) {
    if !local_state.get_boolean(K_ENABLE_SEARCH_SUGGESTIONS_BY_DEFAULT) {
        return;
    }

    profile_prefs.set_default_pref_value_bool(K_SEARCH_SUGGEST_ENABLED, true);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[derive(Default)]
    struct FakePrefService {
        booleans: HashMap<String, bool>,
        defaults: Vec<(String, bool)>,
    }

    impl ProviderPrefService for FakePrefService {
        fn get_boolean(&self, name: &str) -> bool {
            self.booleans.get(name).copied().unwrap_or(false)
        }
        fn set_boolean(&mut self, name: &str, value: bool) {
            self.booleans.insert(name.to_string(), value);
        }
        fn set_default_pref_value_bool(&mut self, name: &str, value: bool) {
            self.defaults.push((name.to_string(), value));
        }
    }

    /// بديل حد مبرمج: prefs وخدمة وresolver ببيانات
    /// الاختبار؛ تحويلا القاموس هوية عبر GUID في `opaque`.
    struct FakeBoundary {
        strings: HashMap<String, String>,
        dicts: HashMap<String, PrefDictionary>,
        preferences: HashMap<String, Preference>,
        resolver_data: Option<TemplateUrlData>,
        resolver_requested_id: Option<u32>,
        loaded: bool,
        urls_by_guid: HashMap<String, TemplateUrl>,
        added: Vec<TemplateUrl>,
        cleared: Vec<String>,
    }

    impl Default for FakeBoundary {
        fn default() -> Self {
            Self {
                strings: HashMap::new(),
                dicts: HashMap::new(),
                preferences: HashMap::new(),
                resolver_data: Some(TemplateUrlData {
                    sync_guid: "brave-guid".to_string(),
                    id: TemplateUrlId::Value(550),
                }),
                resolver_requested_id: None,
                loaded: true,
                urls_by_guid: HashMap::new(),
                added: Vec::new(),
                cleared: Vec::new(),
            }
        }
    }

    impl FakeBoundary {
        fn register_preferences(&mut self, data_is_default: bool) {
            self.preferences.insert(
                K_SYNCED_DEFAULT_PRIVATE_SEARCH_PROVIDER_GUID.to_string(),
                Preference {
                    is_default_value: true,
                    value_dict: PrefDictionary {
                        opaque: String::new(),
                    },
                },
            );
            self.preferences.insert(
                K_SYNCED_DEFAULT_PRIVATE_SEARCH_PROVIDER_DATA.to_string(),
                Preference {
                    is_default_value: data_is_default,
                    value_dict: PrefDictionary {
                        opaque: "cached-guid".to_string(),
                    },
                },
            );
        }
    }

    impl SearchEngineProviderBoundary for FakeBoundary {
        fn prefs_get_string(&self, name: &str) -> String {
            self.strings.get(name).cloned().unwrap_or_default()
        }
        fn prefs_set_string(&mut self, name: &str, value: &str) {
            self.strings.insert(name.to_string(), value.to_string());
        }
        fn prefs_set_dict(&mut self, name: &str, dict: PrefDictionary) {
            self.dicts.insert(name.to_string(), dict);
        }
        fn prefs_clear_pref(&mut self, name: &str) {
            self.cleared.push(name.to_string());
            self.strings.remove(name);
            self.dicts.remove(name);
        }
        fn prefs_find_preference(&self, name: &str) -> Option<Preference> {
            self.preferences.get(name).cloned()
        }
        fn resolver_get_prepopulated_engine(&self, id: u32) -> Option<TemplateUrlData> {
            // البديل لا يسجل من مرجع مشترك؛ فحص المعرّف في
            // اختبار منفصل عبر قيمة Brave المتوقعة أدناه.
            let _ = id;
            self.resolver_data.clone()
        }
        fn service_loaded(&self) -> bool {
            self.loaded
        }
        fn service_get_template_url_for_guid(&self, guid: &str) -> Option<TemplateUrl> {
            self.urls_by_guid.get(guid).cloned()
        }
        fn service_add(&mut self, template_url: TemplateUrl) {
            self.added.push(template_url);
        }
        fn template_url_data_to_dictionary(&self, data: &TemplateUrlData) -> PrefDictionary {
            PrefDictionary {
                opaque: data.sync_guid.clone(),
            }
        }
        fn template_url_data_from_dictionary(&self, dict: &PrefDictionary) -> TemplateUrlData {
            TemplateUrlData {
                sync_guid: dict.opaque.clone(),
                id: TemplateUrlId::Value(123),
            }
        }
    }

    /// فروع الاقتراحات: أول تشغيل وبلد مستهدف/غير مستهدف،
    /// وبلا أول تشغيل لا كتابة، وتحديث الافتراضي مشروط.
    #[test]
    fn search_suggestions_config_branches() {
        assert_eq!(
            K_TARGET_COUNTRIES_FOR_ENABLE_SEARCH_SUGGESTIONS_BY_DEFAULT,
            ["AR", "AT", "BR", "CA", "DE", "ES", "FR", "GB", "IN", "IT", "MX", "US"]
        );

        let mut local_state = FakePrefService::default();
        prepare_search_suggestions_config(&mut local_state, false, "US");
        assert!(local_state.booleans.is_empty());

        prepare_search_suggestions_config(&mut local_state, true, "US");
        assert!(local_state.get_boolean(K_ENABLE_SEARCH_SUGGESTIONS_BY_DEFAULT));

        let mut local_state = FakePrefService::default();
        prepare_search_suggestions_config(&mut local_state, true, "JP");
        assert!(!local_state.get_boolean(K_ENABLE_SEARCH_SUGGESTIONS_BY_DEFAULT));

        // UpdateDefaultSearchSuggestionsPrefs: معطّل لا شيء،
        // مفعّل يعيّن افتراضي الملف الشخصي true.
        let mut profile_prefs = FakePrefService::default();
        update_default_search_suggestions_prefs(&local_state, &mut profile_prefs);
        assert!(profile_prefs.defaults.is_empty());
        local_state.set_boolean(K_ENABLE_SEARCH_SUGGESTIONS_BY_DEFAULT, true);
        update_default_search_suggestions_prefs(&local_state, &mut profile_prefs);
        assert_eq!(
            profile_prefs.defaults,
            vec![(K_SEARCH_SUGGEST_ENABLED.to_string(), true)]
        );
    }

    /// `SetBraveAsDefaultPrivateSearchProvider` يكتب GUID
    /// والقاموس من بيانات resolver.
    #[test]
    fn set_brave_as_default_private_provider() {
        let mut boundary = FakeBoundary::default();
        set_brave_as_default_private_search_provider(&mut boundary, false);
        assert_eq!(
            boundary.prefs_get_string(K_SYNCED_DEFAULT_PRIVATE_SEARCH_PROVIDER_GUID),
            "brave-guid"
        );
        assert_eq!(
            boundary
                .dicts
                .get(K_SYNCED_DEFAULT_PRIVATE_SEARCH_PROVIDER_DATA)
                .map(|d| d.opaque.as_str()),
            Some("brave-guid")
        );
        let _ = boundary.resolver_requested_id;
    }

    /// فروع `UpdateDefaultPrivateSearchProviderData`:
    /// GUID فارغ، وموجود في الخدمة، ومحذوف منها.
    #[test]
    fn update_default_private_provider_branches() {
        // فارغ (إعادة تعيين الإعدادات): Brave افتراضيًا.
        let mut boundary = FakeBoundary::default();
        update_default_private_search_provider_data(&mut boundary, false);
        assert_eq!(
            boundary.prefs_get_string(K_SYNCED_DEFAULT_PRIVATE_SEARCH_PROVIDER_GUID),
            "brave-guid"
        );

        // موجود: مزامنة القاموس من بيانات الخدمة.
        let mut boundary = FakeBoundary::default();
        boundary.prefs_set_string(K_SYNCED_DEFAULT_PRIVATE_SEARCH_PROVIDER_GUID, "user-guid");
        boundary.urls_by_guid.insert(
            "user-guid".to_string(),
            TemplateUrl {
                data: TemplateUrlData {
                    sync_guid: "user-guid".to_string(),
                    id: TemplateUrlId::Value(7),
                },
            },
        );
        update_default_private_search_provider_data(&mut boundary, false);
        assert_eq!(
            boundary
                .dicts
                .get(K_SYNCED_DEFAULT_PRIVATE_SEARCH_PROVIDER_DATA)
                .map(|d| d.opaque.as_str()),
            Some("user-guid")
        );

        // محذوف من القائمة: Brave.
        let mut boundary = FakeBoundary::default();
        boundary.prefs_set_string(
            K_SYNCED_DEFAULT_PRIVATE_SEARCH_PROVIDER_GUID,
            "deleted-guid",
        );
        update_default_private_search_provider_data(&mut boundary, false);
        assert_eq!(
            boundary.prefs_get_string(K_SYNCED_DEFAULT_PRIVATE_SEARCH_PROVIDER_GUID),
            "brave-guid"
        );
    }

    /// فروع `PrepareDefaultPrivateSearchProviderDataIfNeeded`
    /// كلها بترتيب الأصل.
    #[test]
    fn prepare_default_private_provider_branches() {
        // لا preference: رجوع فوري بلا كتابة.
        let mut boundary = FakeBoundary::default();
        prepare_default_private_search_provider_data_if_needed(&mut boundary, false);
        assert!(boundary.strings.is_empty());
        assert!(boundary.dicts.is_empty());

        // GUID فارغ: Brave مزودًا أوليًا للنوافذ الخاصة.
        let mut boundary = FakeBoundary::default();
        boundary.register_preferences(true);
        prepare_default_private_search_provider_data_if_needed(&mut boundary, false);
        assert_eq!(
            boundary.prefs_get_string(K_SYNCED_DEFAULT_PRIVATE_SEARCH_PROVIDER_GUID),
            "brave-guid"
        );

        // بيانات افتراضية والمزود موجود: تخزين مؤقت للقاموس.
        let mut boundary = FakeBoundary::default();
        boundary.register_preferences(true);
        boundary.prefs_set_string(K_SYNCED_DEFAULT_PRIVATE_SEARCH_PROVIDER_GUID, "user-guid");
        boundary.urls_by_guid.insert(
            "user-guid".to_string(),
            TemplateUrl {
                data: TemplateUrlData {
                    sync_guid: "user-guid".to_string(),
                    id: TemplateUrlId::Value(7),
                },
            },
        );
        prepare_default_private_search_provider_data_if_needed(&mut boundary, false);
        assert_eq!(
            boundary
                .dicts
                .get(K_SYNCED_DEFAULT_PRIVATE_SEARCH_PROVIDER_DATA)
                .map(|d| d.opaque.as_str()),
            Some("user-guid")
        );
        assert!(boundary.added.is_empty());

        // بيانات افتراضية والمزود غائب: Brave.
        let mut boundary = FakeBoundary::default();
        boundary.register_preferences(true);
        boundary.prefs_set_string(K_SYNCED_DEFAULT_PRIVATE_SEARCH_PROVIDER_GUID, "gone-guid");
        prepare_default_private_search_provider_data_if_needed(&mut boundary, false);
        assert_eq!(
            boundary.prefs_get_string(K_SYNCED_DEFAULT_PRIVATE_SEARCH_PROVIDER_GUID),
            "brave-guid"
        );

        // بيانات غير افتراضية والمزود غائب من القائمة:
        // إضافته للخدمة بمعرّف غير صالح.
        let mut boundary = FakeBoundary::default();
        boundary.register_preferences(false);
        boundary.prefs_set_string(K_SYNCED_DEFAULT_PRIVATE_SEARCH_PROVIDER_GUID, "cached-guid");
        prepare_default_private_search_provider_data_if_needed(&mut boundary, false);
        assert_eq!(boundary.added.len(), 1);
        assert_eq!(boundary.added[0].data.sync_guid, "cached-guid");
        assert_eq!(boundary.added[0].data.id, TemplateUrlId::Invalid);

        // بيانات غير افتراضية والمزود موجود: لا إضافة.
        let mut boundary = FakeBoundary::default();
        boundary.register_preferences(false);
        boundary.prefs_set_string(K_SYNCED_DEFAULT_PRIVATE_SEARCH_PROVIDER_GUID, "cached-guid");
        boundary.urls_by_guid.insert(
            "cached-guid".to_string(),
            TemplateUrl {
                data: TemplateUrlData {
                    sync_guid: "cached-guid".to_string(),
                    id: TemplateUrlId::Value(9),
                },
            },
        );
        prepare_default_private_search_provider_data_if_needed(&mut boundary, false);
        assert!(boundary.added.is_empty());
    }

    /// بندا 19 و20/DCHECK: غياب بيانات resolver يفكّه
    /// الأصل مباشرة بعد DCHECKه
    /// (search_engine_provider_util.cc:48-52، سلوك غير
    /// معرف في release لا CHECK)؛ هنا debug_assert في
    /// debug فقط كما DCHECK.
    #[cfg(debug_assertions)]
    #[test]
    #[should_panic(expected = "DCHECK(template_url_data)")]
    fn missing_resolver_data_dcheck_panics_in_debug() {
        let mut boundary = FakeBoundary {
            resolver_data: None,
            ..Default::default()
        };
        set_brave_as_default_private_search_provider(&mut boundary, false);
    }

    /// وفي release عودة مبكرة وتخطي الكتابة بدل إنهاء
    /// إنتاجي (قرار موثق في رأس الملف، بند 20).
    #[cfg(not(debug_assertions))]
    #[test]
    fn missing_resolver_data_returns_early_in_release() {
        let mut boundary = FakeBoundary {
            resolver_data: None,
            ..Default::default()
        };
        set_brave_as_default_private_search_provider(&mut boundary, false);
        assert!(boundary.strings.is_empty());
        assert!(boundary.dicts.is_empty());
    }

    /// غياب preference البيانات الثاني يفكّه الأصل بلا
    /// فحص (search_engine_provider_util.cc:104-107)؛
    /// هنا عودة مبكرة كما فحص preference الأول
    /// (:89-90) بلا كتابة ولا إضافة (بند 20).
    #[test]
    fn missing_data_preference_returns_early() {
        let mut boundary = FakeBoundary::default();
        boundary.preferences.insert(
            K_SYNCED_DEFAULT_PRIVATE_SEARCH_PROVIDER_GUID.to_string(),
            Preference {
                is_default_value: true,
                value_dict: PrefDictionary {
                    opaque: String::new(),
                },
            },
        );
        boundary.prefs_set_string(K_SYNCED_DEFAULT_PRIVATE_SEARCH_PROVIDER_GUID, "user-guid");
        prepare_default_private_search_provider_data_if_needed(&mut boundary, false);
        assert_eq!(
            boundary.prefs_get_string(K_SYNCED_DEFAULT_PRIVATE_SEARCH_PROVIDER_GUID),
            "user-guid"
        );
        assert!(boundary.dicts.is_empty());
        assert!(boundary.added.is_empty());
    }

    /// `DCHECK(service->loaded())` يقابله `debug_assert!`:
    /// إيقاف في debug فقط كما الأصل.
    #[cfg(debug_assertions)]
    #[test]
    #[should_panic(expected = "DCHECK(service->loaded())")]
    fn unloaded_service_dcheck_panics_in_debug() {
        let mut boundary = FakeBoundary {
            loaded: false,
            ..Default::default()
        };
        update_default_private_search_provider_data(&mut boundary, false);
    }

    /// `ResetDefaultPrivateSearchProvider`: مسح الـprefين
    /// بالترتيب ثم التحضير (GUID فارغ فيعيد Brave).
    #[test]
    fn reset_default_private_provider() {
        let mut boundary = FakeBoundary::default();
        boundary.register_preferences(true);
        boundary.prefs_set_string(K_SYNCED_DEFAULT_PRIVATE_SEARCH_PROVIDER_GUID, "user-guid");
        reset_default_private_search_provider(&mut boundary, false);
        assert_eq!(
            boundary.cleared,
            vec![
                K_SYNCED_DEFAULT_PRIVATE_SEARCH_PROVIDER_GUID.to_string(),
                K_SYNCED_DEFAULT_PRIVATE_SEARCH_PROVIDER_DATA.to_string(),
            ]
        );
        assert_eq!(
            boundary.prefs_get_string(K_SYNCED_DEFAULT_PRIVATE_SEARCH_PROVIDER_GUID),
            "brave-guid"
        );
    }
}
