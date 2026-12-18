/* Copyright (c) 2025 The Brave Authors. All rights reserved.
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this file,
 * You can obtain one at https://mozilla.org/MPL/2.0/. */

//! خدمة إعدادات PSST لكل موقع — ترجمة حرفية إلى Rust من brave-core
//! (MPL 2.0)، commit `94b90e57081f23ad4fed2e803cd5f06a5708a85b`
//! (1.104.1)، الملفات:
//! - `components/psst/core/browser/psst_settings_service.h`
//! - `components/psst/core/browser/psst_settings_service.cc`
//! - اختباراتها `psst_settings_service_unittest.cc` منعكسة أسفل
//!   الملف بنفس البيانات والترتيب؛ تجهيزتا
//!   `HostContentSettingsMap` و`TestingPrefServiceSyncable`
//!   بديلان حدّيان في الاختبارات.
//!
//! حدود Chromium بأسماء الأصل بلا تنفيذ مخترع (عيب PSST-09):
//! `HostContentSettingsMap` و`PrefService` و`PrefChangeRegistrar`
//! (تسجيله على `kPsstEnabled` في المنشئ يقابله هنا استدعاء
//! `on_preference_changed` من الحد) و`KeyedService`. موضع إيقاف
//! فوري واحد كما الأصل (SPEC بندا 19/20): `CHECK(prefs_)` في
//! المنشئ — الخدمة لا تُبنى إلا بـPrefService البروفايل، فالفرع
//! مستحيل إلا ببرمجة خاطئة، ويقابله `panic!` باختبار
//! should_panic. أصل غير https وبيانات وصفية فاسدة أخطاء عادية
//! بلا إيقاف كما الأصل.
//!
//! ملحوظة حرفية: `GetAllPsstWebsitesSettings` في الأصل يتخطى
//! صراحة مفتاحَي عدّادَي shown/decline فقط لا مفتاح review؛
//! قيمته عددية فتسقط عند `GetIfDict` — الفرع محفوظ كما هو.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use crate::bounds::{
    days, dict_find_dict, dict_find_int, DictValue, GUrl, ListValue, Origin, Time, TimeDelta,
    Value, K_HTTPS_SCHEME,
};
use crate::pref_names::{PrefService, K_PSST_ENABLED, K_PSST_INFOBAR_LAST_DISMISSED_TIME};
use crate::psst_metadata_schema::{
    consent_status_to_string, ConsentStatus, PsstWebsiteSettings, PsstWebsiteSettingsExtended,
};

/// `kInfobarDismissalSuppression` — تعليق الأصل: مدة بقاء
/// infobar مكبوتًا لكل الأصول بعد أن يصرفه المستخدم دون مراجعة
/// الاقتراحات. `base::Days(30)`.
const K_INFOBAR_DISMISSAL_SUPPRESSION: TimeDelta = days(30);

const K_USER_ID_SETTINGS_KEY: &str = "user_id";
const K_CONSENT_STATUS_SETTINGS_KEY: &str = "consent_status";
const K_SCRIPT_VERSION_SETTINGS_KEY: &str = "script_version";
const K_UIDS_TO_PERFORM_SETTINGS_KEY: &str = "uids_to_perform";
const K_INFOBAR_SHOWN_COUNTER_SETTINGS_KEY: &str = "infobar_shown_counter";
const K_INFOBAR_DECLINE_COUNTER_SETTINGS_KEY: &str = "infobar_decline_counter";
const K_INFOBAR_REVIEW_SUGG_COUNTER_SETTINGS_KEY: &str = "infobar_review_sugg_counter";

/// `ContentSettingsType::BRAVE_PSST` حدّيًا.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContentSettingsType {
    BravePsst,
}

/// عنصر `ContentSettingsForOneType` بالحقلين اللذين يقرأهما
/// `GetAllPsstWebsitesSettings`: `primary_pattern` (نصه كما
/// `ToString()`) و`setting_value`.
#[derive(Clone, Debug)]
pub struct ContentSetting {
    pub primary_pattern: String,
    pub setting_value: Value,
}

/// حد ربط Chromium: `HostContentSettingsMap` بالدوال الثلاث
/// التي يستعملها المكوّن، بأسماء الأصل.
pub trait HostContentSettingsMap {
    /// `GetWebsiteSetting(primary_url, secondary_url, type)`.
    fn get_website_setting(
        &self,
        primary_url: &GUrl,
        secondary_url: &GUrl,
        content_settings_type: ContentSettingsType,
    ) -> Value;
    /// `SetWebsiteSettingDefaultScope(primary_url, secondary_url,
    /// type, value)`.
    fn set_website_setting_default_scope(
        &mut self,
        primary_url: &GUrl,
        secondary_url: &GUrl,
        content_settings_type: ContentSettingsType,
        value: Value,
    );
    /// `GetSettingsForOneType(type)`.
    fn get_settings_for_one_type(
        &self,
        content_settings_type: ContentSettingsType,
    ) -> Vec<ContentSetting>;
}

/// `VectorToList` في الـnamespace المجهول.
fn vector_to_list(values: Vec<String>) -> ListValue {
    values.into_iter().map(Value::String).collect()
}

/// `CreatePsstSettingsObject` في الـnamespace المجهول، بمفاتيحه
/// وترتيب ضبطه كما الأصل.
fn create_psst_settings_object(psst_metadata: PsstWebsiteSettings) -> DictValue {
    let mut object = DictValue::new();
    object.insert(
        K_USER_ID_SETTINGS_KEY.to_string(),
        Value::String(psst_metadata.user_id),
    );
    object.insert(
        K_CONSENT_STATUS_SETTINGS_KEY.to_string(),
        Value::String(consent_status_to_string(psst_metadata.consent_status).to_string()),
    );
    object.insert(
        K_SCRIPT_VERSION_SETTINGS_KEY.to_string(),
        Value::Int(psst_metadata.script_version),
    );
    object.insert(
        K_UIDS_TO_PERFORM_SETTINGS_KEY.to_string(),
        Value::List(vector_to_list(psst_metadata.uids_to_perform)),
    );
    object
}

/// `GetInfobarCounterValue` في الـnamespace المجهول.
fn get_infobar_counter_value(
    origin: &Origin,
    setting_key: &str,
    host_content_settings_map: &dyn HostContentSettingsMap,
) -> i32 {
    let metadata_objects = host_content_settings_map.get_website_setting(
        &origin.get_url(),
        &origin.get_url(),
        ContentSettingsType::BravePsst,
    );
    let Some(metadata_objects_dict) = metadata_objects.get_if_dict() else {
        return 0;
    };
    dict_find_int(metadata_objects_dict, setting_key).unwrap_or(0)
}

/// `IncrementInfobarCounter` في الـnamespace المجهول: أصل غير
/// https لا عملية.
fn increment_infobar_counter(
    origin: &Origin,
    setting_key: &str,
    host_content_settings_map: &mut dyn HostContentSettingsMap,
) {
    if origin.scheme() != K_HTTPS_SCHEME {
        return;
    }
    let metadata_objects = host_content_settings_map.get_website_setting(
        &origin.get_url(),
        &origin.get_url(),
        ContentSettingsType::BravePsst,
    );
    let mut updated_dict = match metadata_objects {
        Value::Dict(dict) => dict,
        _ => DictValue::new(),
    };
    let count = dict_find_int(&updated_dict, setting_key).unwrap_or(0);
    // wrapping: فيض i32 في C++ سلوك غير معرف، وpanic
    // في debug هنا إيقاف Rust صرف لا مقابل له (R9-PSST-06).
    updated_dict.insert(setting_key.to_string(), Value::Int(count.wrapping_add(1)));
    host_content_settings_map.set_website_setting_default_scope(
        &origin.get_url(),
        &origin.get_url(),
        ContentSettingsType::BravePsst,
        Value::Dict(updated_dict),
    );
}

/// `PsstSettingsService::PrefObserver` بدالتيه الافتراضيتين
/// الفارغتين كما الأصل.
pub trait PrefObserver {
    /// `OnPsstEnableChange(new_value)`.
    fn on_psst_enable_change(&mut self, _new_value: bool) {}
    /// `OnPsstPrefsChange(psst_websites_settings)`.
    fn on_psst_prefs_change(
        &mut self,
        _psst_websites_settings: &BTreeMap<String, PsstWebsiteSettingsExtended>,
    ) {
    }
}

/// مرجع المراقب كما مؤشر الأصل: الإزالة بالهوية نفسها.
pub type PrefObserverPtr = Rc<RefCell<dyn PrefObserver>>;

/// `class PsstSettingsService : public KeyedService` بحقليه
/// الحدّيين وقائمة مراقبيه.
pub struct PsstSettingsService {
    host_content_settings_map: Rc<RefCell<dyn HostContentSettingsMap>>,
    prefs: Rc<RefCell<dyn PrefService>>,
    observers: Vec<PrefObserverPtr>,
}

impl PsstSettingsService {
    /// المنشئ في `psst_settings_service.cc`: `CHECK(prefs_)` ثم
    /// `pref_change_registrar_.Init(prefs_)` وتسجيل
    /// `prefs::kPsstEnabled` على `OnPreferenceChanged` — التسجيل
    /// حدّي، ونداؤه يقابله `on_preference_changed`.
    pub fn new(
        host_content_settings_map: Rc<RefCell<dyn HostContentSettingsMap>>,
        prefs: Option<Rc<RefCell<dyn PrefService>>>,
    ) -> Self {
        // CHECK(prefs_) في الأصل: لا تُبنى الخدمة إلا بـPrefService
        // البروفايل، فالغياب برمجة خاطئة مستحيلة.
        let Some(prefs) = prefs else {
            panic!("CHECK failed: prefs_");
        };
        Self {
            host_content_settings_map,
            prefs,
            observers: Vec::new(),
        }
    }

    /// `AddObserver(observer)`.
    pub fn add_observer(&mut self, observer: PrefObserverPtr) {
        self.observers.push(observer);
    }

    /// `RemoveObserver(observer)` بالهوية.
    pub fn remove_observer(&mut self, observer: &PrefObserverPtr) {
        self.observers
            .retain(|candidate| !Rc::ptr_eq(candidate, observer));
    }

    fn notify_prefs_change(&self) {
        let settings = self.get_all_psst_websites_settings();
        for observer in &self.observers {
            observer.borrow_mut().on_psst_prefs_change(&settings);
        }
    }

    /// `GetPsstWebsiteSettings(origin, user_id)` — تعليق الأصل:
    /// يعيد إعدادات PSST لزوج (origin, user_id) إن وجدت.
    pub fn get_psst_website_settings(
        &self,
        origin: &Origin,
        user_id: &str,
    ) -> Option<PsstWebsiteSettings> {
        let metadata_objects = self.host_content_settings_map.borrow().get_website_setting(
            &origin.get_url(),
            &origin.get_url(),
            ContentSettingsType::BravePsst,
        );
        let metadata_objects_dict = metadata_objects.get_if_dict()?;
        let user_id_metadata_dict = dict_find_dict(metadata_objects_dict, user_id)?;
        PsstWebsiteSettings::from_value(user_id_metadata_dict)
    }

    /// `GetAllPsstWebsitesSettings()` بفروع الأصل وترتيبها، بما
    /// فيها تخطي مفتاحَي shown/decline فقط.
    pub fn get_all_psst_websites_settings(&self) -> BTreeMap<String, PsstWebsiteSettingsExtended> {
        let settings = self
            .host_content_settings_map
            .borrow()
            .get_settings_for_one_type(ContentSettingsType::BravePsst);

        let mut result = BTreeMap::new();
        for setting in &settings {
            let url = GUrl::new(&setting.primary_pattern);
            if !url.is_valid() {
                continue;
            }
            let Some(website_settings_dict) = setting.setting_value.get_if_dict() else {
                continue;
            };

            let mut extended = PsstWebsiteSettingsExtended {
                infobar_shown_counter: dict_find_int(
                    website_settings_dict,
                    K_INFOBAR_SHOWN_COUNTER_SETTINGS_KEY,
                )
                .unwrap_or(0),
                infobar_decline_counter: dict_find_int(
                    website_settings_dict,
                    K_INFOBAR_DECLINE_COUNTER_SETTINGS_KEY,
                )
                .unwrap_or(0),
                infobar_review_sugg_counter: dict_find_int(
                    website_settings_dict,
                    K_INFOBAR_REVIEW_SUGG_COUNTER_SETTINGS_KEY,
                )
                .unwrap_or(0),
                website_settings: Vec::new(),
            };

            for (key, value) in website_settings_dict {
                if key == K_INFOBAR_SHOWN_COUNTER_SETTINGS_KEY
                    || key == K_INFOBAR_DECLINE_COUNTER_SETTINGS_KEY
                {
                    continue;
                }
                let Some(user_id_metadata_dict) = value.get_if_dict() else {
                    continue;
                };
                if let Some(psst_metadata) = PsstWebsiteSettings::from_value(user_id_metadata_dict)
                {
                    extended.website_settings.push(psst_metadata);
                }
            }

            result.insert(url.host().to_string(), extended);
        }
        result
    }

    /// `SetPsstWebsiteSettings(origin, consent_status,
    /// script_version, user_id, uids_to_perform)` — تعليق الأصل:
    /// يحفظ بيانات PSST الوصفية لزوج (origin, user_id) بالتفاصيل
    /// المعطاة. (اسم المعامل الأخير في الهيدر `urls_to_skip`
    /// وفي التنفيذ `uids_to_perform`؛ التنفيذ هو المتبع.)
    pub fn set_psst_website_settings(
        &mut self,
        origin: &Origin,
        consent_status: ConsentStatus,
        script_version: i32,
        user_id: &str,
        uids_to_perform: ListValue,
    ) {
        let mut dict = DictValue::new();
        dict.insert(
            K_USER_ID_SETTINGS_KEY.to_string(),
            Value::String(user_id.to_string()),
        );
        dict.insert(
            K_CONSENT_STATUS_SETTINGS_KEY.to_string(),
            Value::String(consent_status_to_string(consent_status).to_string()),
        );
        dict.insert(
            K_SCRIPT_VERSION_SETTINGS_KEY.to_string(),
            Value::Int(script_version),
        );
        dict.insert(
            K_UIDS_TO_PERFORM_SETTINGS_KEY.to_string(),
            Value::List(uids_to_perform),
        );
        let Some(psst_metadata) = PsstWebsiteSettings::from_value(&dict) else {
            return;
        };
        self.set_psst_website_settings_metadata(origin, psst_metadata);
    }

    /// التحميل الزائد الثاني `SetPsstWebsiteSettings(origin,
    /// psst_metadata)`: أصل غير https لا عملية ولا إشعار.
    pub fn set_psst_website_settings_metadata(
        &mut self,
        origin: &Origin,
        psst_metadata: PsstWebsiteSettings,
    ) {
        if origin.scheme() != K_HTTPS_SCHEME {
            return;
        }

        let metadata_objects = self.host_content_settings_map.borrow().get_website_setting(
            &origin.get_url(),
            &origin.get_url(),
            ContentSettingsType::BravePsst,
        );

        let user_id = psst_metadata.user_id.clone();
        match metadata_objects {
            Value::Dict(mut metadata_objects_dict) => {
                metadata_objects_dict.insert(
                    user_id,
                    Value::Dict(create_psst_settings_object(psst_metadata)),
                );
                self.host_content_settings_map
                    .borrow_mut()
                    .set_website_setting_default_scope(
                        &origin.get_url(),
                        &origin.get_url(),
                        ContentSettingsType::BravePsst,
                        Value::Dict(metadata_objects_dict),
                    );
            }
            _ => {
                let mut dict = DictValue::new();
                dict.insert(
                    user_id,
                    Value::Dict(create_psst_settings_object(psst_metadata)),
                );
                self.host_content_settings_map
                    .borrow_mut()
                    .set_website_setting_default_scope(
                        &origin.get_url(),
                        &origin.get_url(),
                        ContentSettingsType::BravePsst,
                        Value::Dict(dict),
                    );
            }
        }
        self.notify_prefs_change();
    }

    /// `GetInfobarShownCount(origin)` — تعليق الأصل: عدد مرات
    /// عرض infobar PSST لـ`origin`.
    pub fn get_infobar_shown_count(&self, origin: &Origin) -> i32 {
        get_infobar_counter_value(
            origin,
            K_INFOBAR_SHOWN_COUNTER_SETTINGS_KEY,
            &*self.host_content_settings_map.borrow(),
        )
    }

    /// `GetInfobarDeclinedCount(origin)`.
    pub fn get_infobar_declined_count(&self, origin: &Origin) -> i32 {
        get_infobar_counter_value(
            origin,
            K_INFOBAR_DECLINE_COUNTER_SETTINGS_KEY,
            &*self.host_content_settings_map.borrow(),
        )
    }

    /// `GetInfobarReviewSuggestionsCount(origin)`.
    pub fn get_infobar_review_suggestions_count(&self, origin: &Origin) -> i32 {
        get_infobar_counter_value(
            origin,
            K_INFOBAR_REVIEW_SUGG_COUNTER_SETTINGS_KEY,
            &*self.host_content_settings_map.borrow(),
        )
    }

    /// `IncrementInfobarShownCount(origin)` — تعليق الأصل: يسجل
    /// عرض infobar لـ`origin`؛ لا عملية إلا إن كان https،
    /// والعدّاد محفوظ في إعداد موقع BRAVE_PSST للأصل. الإشعار
    /// يحدث دائمًا كما الأصل.
    pub fn increment_infobar_shown_count(&mut self, origin: &Origin) {
        increment_infobar_counter(
            origin,
            K_INFOBAR_SHOWN_COUNTER_SETTINGS_KEY,
            &mut *self.host_content_settings_map.borrow_mut(),
        );
        self.notify_prefs_change();
    }

    /// `IncrementInfobarDeclineCount(origin)` بنفس العقد.
    pub fn increment_infobar_decline_count(&mut self, origin: &Origin) {
        increment_infobar_counter(
            origin,
            K_INFOBAR_DECLINE_COUNTER_SETTINGS_KEY,
            &mut *self.host_content_settings_map.borrow_mut(),
        );
        self.notify_prefs_change();
    }

    /// `RecordInfobarDismissed()` — تعليق الأصل: يسجل صرف
    /// المستخدم infobar دون مراجعة الاقتراحات؛ يُكبت لكل الأصول
    /// لمدة `kInfobarDismissalSuppression` من الآن.
    pub fn record_infobar_dismissed(&mut self) {
        self.prefs
            .borrow_mut()
            .set_time(K_PSST_INFOBAR_LAST_DISMISSED_TIME, Time::now());
    }

    /// `IsInfobarDismissalSuppressed()` — تعليق الأصل: يعيد true
    /// إن صُرف infobar حديثًا بما يكفي لبقائه مكبوتًا لكل الأصول.
    pub fn is_infobar_dismissal_suppressed(&self) -> bool {
        let last_dismissed_time = self
            .prefs
            .borrow()
            .get_time(K_PSST_INFOBAR_LAST_DISMISSED_TIME);
        !last_dismissed_time.is_null()
            && Time::now() - last_dismissed_time < K_INFOBAR_DISMISSAL_SUPPRESSION
    }

    /// `IncrementInfobarReviewSuggestionsCount(origin)` بنفس
    /// عقد العدّادين الآخرين.
    pub fn increment_infobar_review_suggestions_count(&mut self, origin: &Origin) {
        increment_infobar_counter(
            origin,
            K_INFOBAR_REVIEW_SUGG_COUNTER_SETTINGS_KEY,
            &mut *self.host_content_settings_map.borrow_mut(),
        );
        self.notify_prefs_change();
    }

    /// `IsPsstEnabled()`: `prefs_->GetBoolean(prefs::kPsstEnabled)`.
    pub fn is_psst_enabled(&self) -> bool {
        self.prefs.borrow().get_boolean(K_PSST_ENABLED)
    }

    /// `SetPsstEnabled(enabled)`.
    pub fn set_psst_enabled(&mut self, enabled: bool) {
        self.prefs.borrow_mut().set_boolean(K_PSST_ENABLED, enabled);
    }

    /// `OnPreferenceChanged(pref_name)` الخاص في الأصل، يناديه
    /// `PrefChangeRegistrar` الحدّي عند تغير `kPsstEnabled`.
    pub fn on_preference_changed(&self, pref_name: &str) {
        if pref_name == K_PSST_ENABLED {
            let new_value = self.is_psst_enabled();
            for observer in &self.observers {
                observer.borrow_mut().on_psst_enable_change(new_value);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bounds::days;
    use std::collections::HashMap;

    /// بديل حدّي لـTestingPrefServiceSyncable بقيم مسجلة
    /// الافتراضيات من RegisterProfilePrefs.
    #[derive(Default)]
    struct FakePrefs {
        booleans: HashMap<String, bool>,
        times: HashMap<String, Time>,
    }

    impl PrefService for FakePrefs {
        fn get_boolean(&self, path: &str) -> bool {
            self.booleans.get(path).copied().unwrap_or(false)
        }
        fn set_boolean(&mut self, path: &str, value: bool) {
            self.booleans.insert(path.to_string(), value);
        }
        fn get_time(&self, path: &str) -> Time {
            self.times.get(path).copied().unwrap_or(Time::NULL)
        }
        fn set_time(&mut self, path: &str, value: Time) {
            self.times.insert(path.to_string(), value);
        }
    }

    /// بديل حدّي لـHostContentSettingsMap: قيمة dict لكل رابط
    /// أصل، وأنماط أولية بصيغة `scheme://host/*` كما ToString.
    #[derive(Default)]
    struct FakeHostContentSettingsMap {
        settings: BTreeMap<String, Value>,
    }

    impl HostContentSettingsMap for FakeHostContentSettingsMap {
        fn get_website_setting(
            &self,
            primary_url: &GUrl,
            _secondary_url: &GUrl,
            _content_settings_type: ContentSettingsType,
        ) -> Value {
            self.settings
                .get(primary_url.spec())
                .cloned()
                .unwrap_or(Value::Null)
        }
        fn set_website_setting_default_scope(
            &mut self,
            primary_url: &GUrl,
            _secondary_url: &GUrl,
            _content_settings_type: ContentSettingsType,
            value: Value,
        ) {
            self.settings.insert(primary_url.spec().to_string(), value);
        }
        fn get_settings_for_one_type(
            &self,
            _content_settings_type: ContentSettingsType,
        ) -> Vec<ContentSetting> {
            self.settings
                .iter()
                .map(|(spec, value)| {
                    let url = GUrl::new(spec);
                    ContentSetting {
                        primary_pattern: format!("{}://{}/*", url.scheme(), url.host()),
                        setting_value: value.clone(),
                    }
                })
                .collect()
        }
    }

    fn vector_to_list(values: &[String]) -> ListValue {
        values.iter().map(|v| Value::String(v.clone())).collect()
    }

    fn create_psst_settings_dict(
        consent_status: ConsentStatus,
        script_version: i32,
        user_id: &str,
        uids_to_perform: &[String],
    ) -> DictValue {
        let mut object = DictValue::new();
        object.insert("user_id".to_string(), Value::String(user_id.to_string()));
        object.insert(
            "consent_status".to_string(),
            Value::String(consent_status_to_string(consent_status).to_string()),
        );
        object.insert("script_version".to_string(), Value::Int(script_version));
        object.insert(
            "uids_to_perform".to_string(),
            Value::List(vector_to_list(uids_to_perform)),
        );
        object
    }

    fn get_content_settings_count_by_origin(
        map: &Rc<RefCell<dyn HostContentSettingsMap>>,
        origin: &Origin,
    ) -> usize {
        let metadata_objects = map.borrow().get_website_setting(
            &origin.get_url(),
            &origin.get_url(),
            ContentSettingsType::BravePsst,
        );
        metadata_objects.get_if_dict().map_or(0, |dict| dict.len())
    }

    struct Fixture {
        map: Rc<RefCell<dyn HostContentSettingsMap>>,
        prefs: Rc<RefCell<FakePrefs>>,
        service: PsstSettingsService,
    }

    fn set_up() -> Fixture {
        // SetUp الأصل: RegisterProfilePrefs للخريطة وpsst، ثم
        // بناء الخريطة والخدمة. افتراضية kPsstEnabled هي true.
        let mut fake_prefs = FakePrefs::default();
        fake_prefs.set_boolean(K_PSST_ENABLED, true);
        let prefs = Rc::new(RefCell::new(fake_prefs));
        let map: Rc<RefCell<dyn HostContentSettingsMap>> =
            Rc::new(RefCell::new(FakeHostContentSettingsMap::default()));
        let service = PsstSettingsService::new(
            Rc::clone(&map),
            Some(Rc::clone(&prefs) as Rc<RefCell<dyn PrefService>>),
        );
        Fixture {
            map,
            prefs,
            service,
        }
    }

    /// `TEST_F(PsstSettingsServiceUnitTest,
    /// DontAllowToSaveMetadataForWrongSchema)`.
    #[test]
    fn dont_allow_to_save_metadata_for_wrong_schema() {
        let mut fixture = set_up();
        let first_metadata = PsstWebsiteSettings::from_value(&create_psst_settings_dict(
            ConsentStatus::KAllow,
            1,
            "user123",
            &[],
        ));
        assert!(first_metadata.is_some());
        let first_metadata = first_metadata.expect("metadata");
        for spec in [
            "http://a.test",
            "file://a.test",
            "brave://a.test",
            "chrome://a.test",
        ] {
            let origin = Origin::create(&GUrl::new(spec));
            assert!(fixture
                .service
                .get_psst_website_settings(&origin, &first_metadata.user_id)
                .is_none());
            fixture.service.set_psst_website_settings(
                &origin,
                first_metadata.consent_status,
                first_metadata.script_version,
                &first_metadata.user_id,
                ListValue::new(),
            );
            assert!(fixture
                .service
                .get_psst_website_settings(&origin, &first_metadata.user_id)
                .is_none());
        }
    }

    /// `TEST_F(PsstSettingsServiceUnitTest, CreateOrUpdateMetadata)`.
    #[test]
    fn create_or_update_metadata() {
        let mut fixture = set_up();
        let origin = Origin::create(&GUrl::new("https://a.test"));
        let first_user_id = "first-user123";
        let second_user_id = "second-user123";

        assert!(fixture
            .service
            .get_psst_website_settings(&origin, first_user_id)
            .is_none());

        let first_metadata = PsstWebsiteSettings::from_value(&create_psst_settings_dict(
            ConsentStatus::KAllow,
            1,
            first_user_id,
            &[],
        ))
        .expect("first metadata");
        let second_metadata = PsstWebsiteSettings::from_value(&create_psst_settings_dict(
            ConsentStatus::KAllow,
            1,
            second_user_id,
            &[],
        ))
        .expect("second metadata");
        assert_eq!(
            get_content_settings_count_by_origin(&fixture.map, &origin),
            0
        );

        fixture.service.set_psst_website_settings(
            &origin,
            first_metadata.consent_status,
            first_metadata.script_version,
            &first_metadata.user_id,
            ListValue::new(),
        );
        assert_eq!(
            get_content_settings_count_by_origin(&fixture.map, &origin),
            1
        );
        fixture.service.set_psst_website_settings(
            &origin,
            second_metadata.consent_status,
            second_metadata.script_version,
            &second_metadata.user_id,
            ListValue::new(),
        );
        assert_eq!(
            get_content_settings_count_by_origin(&fixture.map, &origin),
            2
        );

        let first_metadata_value = fixture
            .service
            .get_psst_website_settings(&origin, &first_metadata.user_id);
        assert!(first_metadata_value.is_some());
        let first_metadata_value = first_metadata_value.expect("first value");
        assert_eq!(
            first_metadata_value.consent_status,
            first_metadata.consent_status
        );
        assert_eq!(
            first_metadata_value.script_version,
            first_metadata.script_version
        );
        assert_eq!(first_metadata_value.user_id, first_metadata.user_id);
        assert_eq!(
            first_metadata_value.uids_to_perform,
            first_metadata.uids_to_perform
        );

        let second_metadata_value = fixture
            .service
            .get_psst_website_settings(&origin, &second_metadata.user_id);
        assert!(second_metadata_value.is_some());
        let second_metadata_value = second_metadata_value.expect("second value");
        assert_eq!(
            second_metadata_value.consent_status,
            second_metadata.consent_status
        );
        assert_eq!(
            second_metadata_value.script_version,
            second_metadata.script_version
        );
        assert_eq!(second_metadata_value.user_id, second_metadata.user_id);
        assert_eq!(
            second_metadata_value.uids_to_perform,
            second_metadata.uids_to_perform
        );

        let modified_metadata = PsstWebsiteSettings::from_value(&create_psst_settings_dict(
            ConsentStatus::KBlock,
            first_metadata.script_version,
            &first_metadata.user_id,
            &[],
        ))
        .expect("modified metadata");
        fixture.service.set_psst_website_settings(
            &origin,
            modified_metadata.consent_status,
            modified_metadata.script_version,
            &modified_metadata.user_id,
            ListValue::new(),
        );

        let modified_metadata_value = fixture
            .service
            .get_psst_website_settings(&origin, &modified_metadata.user_id);
        assert!(modified_metadata_value.is_some());
        let modified_metadata_value = modified_metadata_value.expect("modified value");
        assert_eq!(
            modified_metadata_value.consent_status,
            modified_metadata.consent_status
        );
        assert_eq!(
            modified_metadata_value.script_version,
            modified_metadata.script_version
        );
        assert_eq!(modified_metadata_value.user_id, modified_metadata.user_id);
        assert_eq!(
            modified_metadata_value.uids_to_perform,
            modified_metadata.uids_to_perform
        );
    }

    /// `TEST_F(PsstSettingsServiceUnitTest, InfobarCounterIsPerOrigin)`.
    #[test]
    fn infobar_counter_is_per_origin() {
        let mut fixture = set_up();
        let origin_a = Origin::create(&GUrl::new("https://a.test"));
        let origin_b = Origin::create(&GUrl::new("https://b.test"));

        assert_eq!(fixture.service.get_infobar_shown_count(&origin_a), 0);
        assert_eq!(fixture.service.get_infobar_shown_count(&origin_b), 0);
        assert_eq!(fixture.service.get_infobar_declined_count(&origin_a), 0);
        assert_eq!(fixture.service.get_infobar_declined_count(&origin_b), 0);

        fixture.service.increment_infobar_shown_count(&origin_a);
        fixture.service.increment_infobar_decline_count(&origin_a);
        assert_eq!(fixture.service.get_infobar_shown_count(&origin_a), 1);
        assert_eq!(fixture.service.get_infobar_shown_count(&origin_b), 0);
        assert_eq!(fixture.service.get_infobar_declined_count(&origin_a), 1);
        assert_eq!(fixture.service.get_infobar_declined_count(&origin_b), 0);

        fixture.service.increment_infobar_shown_count(&origin_a);
        fixture.service.increment_infobar_shown_count(&origin_b);
        assert_eq!(fixture.service.get_infobar_shown_count(&origin_a), 2);
        assert_eq!(fixture.service.get_infobar_shown_count(&origin_b), 1);

        fixture.service.increment_infobar_decline_count(&origin_a);
        fixture.service.increment_infobar_decline_count(&origin_b);
        assert_eq!(fixture.service.get_infobar_declined_count(&origin_a), 2);
        assert_eq!(fixture.service.get_infobar_declined_count(&origin_b), 1);
    }

    /// `TEST_F(PsstSettingsServiceUnitTest,
    /// InfobarCounterDoesNotAffectWebsiteSettings)`.
    #[test]
    fn infobar_counter_does_not_affect_website_settings() {
        let mut fixture = set_up();
        let origin = Origin::create(&GUrl::new("https://a.test"));
        let user_id = "user123";
        let metadata = PsstWebsiteSettings::from_value(&create_psst_settings_dict(
            ConsentStatus::KAllow,
            1,
            user_id,
            &[],
        ));
        assert!(metadata.is_some());
        let metadata = metadata.expect("metadata");

        fixture.service.set_psst_website_settings(
            &origin,
            metadata.consent_status,
            metadata.script_version,
            &metadata.user_id,
            ListValue::new(),
        );
        fixture.service.increment_infobar_shown_count(&origin);
        fixture.service.increment_infobar_shown_count(&origin);
        fixture.service.increment_infobar_decline_count(&origin);

        assert_eq!(fixture.service.get_infobar_shown_count(&origin), 2);
        assert_eq!(fixture.service.get_infobar_declined_count(&origin), 1);
        let website_settings = fixture.service.get_psst_website_settings(&origin, user_id);
        assert!(website_settings.is_some());
        let website_settings = website_settings.expect("website settings");
        assert_eq!(website_settings.consent_status, metadata.consent_status);
        assert_eq!(website_settings.script_version, metadata.script_version);
    }

    /// `TEST_F(PsstSettingsServiceUnitTest,
    /// IncrementInfobarCounterIgnoresNonHttps)`.
    #[test]
    fn increment_infobar_counter_ignores_non_https() {
        let mut fixture = set_up();
        let origin = Origin::create(&GUrl::new("http://a.test"));
        fixture.service.increment_infobar_shown_count(&origin);
        fixture.service.increment_infobar_decline_count(&origin);
        assert_eq!(fixture.service.get_infobar_shown_count(&origin), 0);
        assert_eq!(fixture.service.get_infobar_declined_count(&origin), 0);
    }

    /// `TEST_F(PsstSettingsServiceUnitTest,
    /// GetAllPsstWebsitesSettingsReturnsPerHostData)`.
    #[test]
    fn get_all_psst_websites_settings_returns_per_host_data() {
        let mut fixture = set_up();
        let origin_a = Origin::create(&GUrl::new("https://a.test"));
        let origin_b = Origin::create(&GUrl::new("https://b.test"));
        let user_id1 = "user-id1";
        let user_id2 = "user-id2";
        let uids_to_perform: Vec<String> = ["1", "2", "3", "4"]
            .iter()
            .map(|uid| uid.to_string())
            .collect();

        let metadata1 = PsstWebsiteSettings::from_value(&create_psst_settings_dict(
            ConsentStatus::KAllow,
            8,
            user_id1,
            &uids_to_perform,
        ));
        let metadata2 = PsstWebsiteSettings::from_value(&create_psst_settings_dict(
            ConsentStatus::KAllow,
            8,
            user_id2,
            &uids_to_perform,
        ));
        assert!(metadata1.is_some());
        assert!(metadata2.is_some());
        let metadata1 = metadata1.expect("metadata1");
        let metadata2 = metadata2.expect("metadata2");

        fixture.service.set_psst_website_settings(
            &origin_a,
            metadata1.consent_status,
            metadata1.script_version,
            &metadata1.user_id,
            vector_to_list(&metadata1.uids_to_perform),
        );
        fixture.service.set_psst_website_settings(
            &origin_a,
            metadata2.consent_status,
            metadata2.script_version,
            &metadata2.user_id,
            vector_to_list(&metadata2.uids_to_perform),
        );

        fixture.service.increment_infobar_shown_count(&origin_a);
        fixture.service.increment_infobar_shown_count(&origin_a);
        fixture.service.increment_infobar_decline_count(&origin_a);
        fixture.service.increment_infobar_shown_count(&origin_b);

        let all_settings = fixture.service.get_all_psst_websites_settings();
        assert_eq!(all_settings.len(), 2);

        let it_a = all_settings.get("a.test");
        assert!(it_a.is_some());
        let it_a = it_a.expect("a.test settings");
        assert_eq!(it_a.infobar_shown_counter, 2);
        assert_eq!(it_a.infobar_decline_counter, 1);
        assert_eq!(it_a.website_settings.len(), 2);
        assert_eq!(it_a.website_settings[0].user_id, user_id1);
        assert_eq!(it_a.website_settings[0].uids_to_perform, uids_to_perform);
        assert_eq!(it_a.website_settings[1].user_id, user_id2);

        let it_b = all_settings.get("b.test");
        assert!(it_b.is_some());
        let it_b = it_b.expect("b.test settings");
        assert_eq!(it_b.infobar_shown_counter, 1);
        assert_eq!(it_b.infobar_decline_counter, 0);
        assert!(it_b.website_settings.is_empty());
    }

    /// `TEST_F(PsstSettingsServiceUnitTest,
    /// InfobarDismissalSuppressesForThirtyDays)`: تقدّم الزمن
    /// الوهمي في الأصل (29 يومًا ثم يومان) يقابله إرجاع وقت
    /// الصرف المسجل بنفس المدد.
    #[test]
    fn infobar_dismissal_suppresses_for_thirty_days() {
        let mut fixture = set_up();
        assert!(!fixture.service.is_infobar_dismissal_suppressed());

        fixture.service.record_infobar_dismissed();
        assert!(fixture.service.is_infobar_dismissal_suppressed());

        let dismissed = fixture
            .prefs
            .borrow()
            .get_time(K_PSST_INFOBAR_LAST_DISMISSED_TIME);
        fixture.prefs.borrow_mut().set_time(
            K_PSST_INFOBAR_LAST_DISMISSED_TIME,
            Time(dismissed.0.map(|micros| micros - days(29).0)),
        );
        assert!(fixture.service.is_infobar_dismissal_suppressed());

        fixture.prefs.borrow_mut().set_time(
            K_PSST_INFOBAR_LAST_DISMISSED_TIME,
            Time(dismissed.0.map(|micros| micros - days(31).0)),
        );
        assert!(!fixture.service.is_infobar_dismissal_suppressed());
    }

    /// R9-PSST-06: عدّاد عند i32::MAX لا ينهي العملية في
    /// debug (فيض C++ غير معرف، ولا CHECK أصلي هنا).
    #[test]
    fn infobar_counter_overflow_wraps_without_terminating() {
        let mut fixture = set_up();
        let origin = Origin::create(&GUrl::new("https://a.test"));
        let mut dict = DictValue::new();
        dict.insert(
            K_INFOBAR_SHOWN_COUNTER_SETTINGS_KEY.to_string(),
            Value::Int(i32::MAX),
        );
        fixture.map.borrow_mut().set_website_setting_default_scope(
            &origin.get_url(),
            &origin.get_url(),
            ContentSettingsType::BravePsst,
            Value::Dict(dict),
        );
        fixture.service.increment_infobar_shown_count(&origin);
        assert_eq!(fixture.service.get_infobar_shown_count(&origin), i32::MIN);
    }

    /// مقابل `CHECK(prefs_)` في `psst_settings_service.cc`
    /// (SPEC بندا 19/20): لا اختبار أصلي لهذا الفرع.
    #[test]
    #[should_panic(expected = "CHECK failed: prefs_")]
    fn new_without_prefs_checks() {
        let map: Rc<RefCell<dyn HostContentSettingsMap>> =
            Rc::new(RefCell::new(FakeHostContentSettingsMap::default()));
        let _ = PsstSettingsService::new(map, None);
    }
}
