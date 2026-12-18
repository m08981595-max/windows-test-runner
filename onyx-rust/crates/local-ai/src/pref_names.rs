// Copyright (c) 2026 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! أسماء prefs مكوّن local_ai وتسجيلها وترحيلها — ترجمة حرفية إلى
//! Rust من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)، الملفات:
//! - `components/local_ai/core/pref_names.h`
//! - `components/local_ai/core/pref_names.cc`
//! - `components/local_ai/core/pref_names_unittest.cc` (اختباره
//!   منعكس أسفل الملف بنفس البيانات والترتيب)
//!
//! حدود Chromium بأسماء الأصل بلا تنفيذ مخترع (عيب LOCALAI-05):
//! `PrefRegistrySimple` و`PrefService` من `components/prefs/`،
//! وقيمة قائمة `base::Value` ممثلة بـ[`PrefValue`] بقدر ما يقرأه
//! هذا المكوّن فقط (نص أو غير نص؛ `EraseIf` في
//! `ManageLocalModelsComponentRegistration` يفحص `is_string`).

use crate::on_device_speech_recognition::OnDeviceSpeechModel;
use crate::utils::enable_on_device_speech_model;

/// قيمة في قائمة pref (`base::Value` داخل `base::ListValue`) بقدر
/// ما يميّزه هذا المكوّن: نص (`is_string`) أو غير نص.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PrefValue {
    /// `base::Value` نصية (`is_string()`).
    String(String),
    /// أي `base::Value` غير نصية.
    Other,
}

impl PrefValue {
    /// `base::Value::is_string()`.
    pub fn is_string(&self) -> bool {
        matches!(self, PrefValue::String(_))
    }

    /// `base::Value::GetString()` — لا يُنادى إلا بعد `is_string`
    /// كما في الأصل (`local_models_updater.cc:304`:
    /// `name.is_string() && ... name.GetString()`). حارس
    /// `GetString` في Chromium `DCHECK(is_string())` فقط لا
    /// `CHECK` (تعريف `base::Value` ليس في اللقطة؛ توحيد جرد
    /// مواضع الإيقاف)، فعلى غير النصية `debug_assert!` يوقف في
    /// debug فقط وقيمة فارغة في release — لا إيقاف فوري موسّع
    /// فوق الأصل (بندا 19/20، مراجعة R8).
    pub fn get_string(&self) -> &str {
        match self {
            PrefValue::String(value) => value,
            PrefValue::Other => {
                debug_assert!(
                    self.is_string(),
                    "DCHECK(is_string()) in base::Value::GetString"
                );
                ""
            }
        }
    }
}

/// حد ربط `PrefRegistrySimple` (`components/prefs/
/// pref_registry_simple.h`) بالطرق التي يستعملها هذا المكوّن فقط،
/// بأسماء الأصل.
pub trait PrefRegistrySimple {
    /// `RegisterBooleanPref(path, default_value)`.
    fn register_boolean_pref(&mut self, path: &str, default_value: bool);
    /// `RegisterListPref(path)` — افتراضيته قائمة فارغة.
    fn register_list_pref(&mut self, path: &str);
    /// `RegisterIntegerPref(path, default_value)`.
    fn register_integer_pref(&mut self, path: &str, default_value: i32);
}

/// حد ربط `PrefService` (`components/prefs/pref_service.h`) بالطرق
/// التي يستعملها هذا المكوّن فقط، بأسماء الأصل.
/// `scoped_list_pref_update` يقابل `ScopedListPrefUpdate`
/// (`components/prefs/scoped_user_pref_update.h`): تعديل القائمة
/// في مكانها ثم إشعار المراقبين عند الخروج من النطاق — الإشعار
/// نفسه ربط Chromium (عيب LOCALAI-05)، والمترجم هو التعديل.
pub trait PrefService {
    /// `GetBoolean(path)`.
    fn get_boolean(&self, path: &str) -> bool;
    /// `GetInteger(path)`.
    fn get_integer(&self, path: &str) -> i32;
    /// `GetList(path)` — نسخة من القائمة كما يقرأها المكوّن.
    fn get_list(&self, path: &str) -> Vec<PrefValue>;
    /// `SetInteger(path, value)`.
    fn set_integer(&mut self, path: &str, value: i32);
    /// `ClearPref(path)`.
    fn clear_pref(&mut self, path: &str);
    /// `ScopedListPrefUpdate(service, path)` — القائمة قابلة
    /// للتعديل في مكانها.
    fn scoped_list_pref_update(&mut self, path: &str) -> &mut Vec<PrefValue>;
}

/// `kBraveHistoryEmbeddingsEnabled`: على نطاق البروفايل؛ تشغيل/
/// إيقاف تضمينات تاريخ كل بروفايل. يظهر كمفتاح «Semantic history
/// search» في brave://settings/privacy.
pub const BRAVE_HISTORY_EMBEDDINGS_ENABLED: &str = "brave.history_embeddings_enabled";

/// `kHistoryEmbeddingsEnabledProfiles`: على نطاق الحالة المحلية؛
/// أسماء أساس البروفايلات التي `kBraveHistoryEmbeddingsEnabled`
/// عندها مشغّل، محفوظة حتى يُحسب بروفايل غير محمّل. نموذج
/// EmbeddingGemma مشترك بين كل البروفايلات، ولا يُسجَّل للتنزيل
/// والتحديث إلا وهذه غير فارغة.
pub const HISTORY_EMBEDDINGS_ENABLED_PROFILES: &str =
    "brave.local_ai.history_embeddings_enabled_profiles";

/// `kBraveLocalAIEnabled`: على نطاق الحالة المحلية؛ مفتاح رئيسي
/// مظلة لكل مزايا الذكاء المحلي. يظهر كمفتاح «Local AI» في
/// إعدادات Brave Origin. حين يكون false كل سطح ذكاء محلي (واجهة
/// تضمينات التاريخ، مدخل brave-history-embeddings في
/// chrome://flags، تثبيت مكوّن نموذج EmbeddingGemma، ...) خامل
/// مهما كان مفتاح البروفايل.
pub const BRAVE_LOCAL_AI_ENABLED: &str = "brave.local_ai_enabled";

/// `kAskEnableOnDeviceSpeechModel`: على نطاق البروفايل؛ هل يُسأل
/// هذا المستخدم قبل تنزيل نموذج التعرف على الكلام على الجهاز.
/// يصير false بعد حجب المستخدم للموجّه بـ«Don't ask again». اختيار
/// شخص واحد، فلا يتبع النموذج الذي تشاركه كل البروفايلات.
pub const ASK_ENABLE_ON_DEVICE_SPEECH_MODEL: &str =
    "brave.local_ai.ask_enable_on_device_speech_model";

/// `kOnDeviceSpeechModel`: على نطاق الحالة المحلية؛ نموذج التعرف
/// على الكلام على الجهاز الذي فعّله المستخدم، كقيمة
/// `OnDeviceSpeechModel`، أو 0 حين لم يفعّل أيًا. السماح بتنزيل أو
/// اختيار نموذج في الإعدادات يضعه. المستخدم يفعّل نموذجًا واحدًا
/// على الأكثر: الإنجليزي يخدم الإنجليزية فقط، ومتعدد اللغات يخدم
/// الإنجليزية وبقية اللغات. النموذج الذي يسميه وحده يُسجَّل
/// للتنزيل والتحديث. يُمسح حين لا يعود التعرف على الكلام على
/// الجهاز مسموحًا، أو حين يُعطَّل `kBraveOnDeviceSpeechMultilingual`
/// وهو يسمي النموذج متعدد اللغات. فإعادة تشغيلهما تسأل من جديد
/// بدل التنزيل.
pub const ON_DEVICE_SPEECH_MODEL: &str = "brave.local_ai.on_device_speech_model";

/// `kObsoleteOnDeviceSpeechEnglishModelEnabled` في النطاق المجهول
/// في `pref_names.cc`: أضيف 2026-11؛ هل فعّل المستخدم النموذج
/// الإنجليزي. استُبدل بـ`kOnDeviceSpeechModel`.
const OBSOLETE_ON_DEVICE_SPEECH_ENGLISH_MODEL_ENABLED: &str =
    "brave.local_ai.on_device_speech_model_enabled";

/// `RegisterProfilePrefs` حرفيًا وبنفس الترتيب.
pub fn register_profile_prefs(registry: &mut dyn PrefRegistrySimple) {
    registry.register_boolean_pref(BRAVE_HISTORY_EMBEDDINGS_ENABLED, false);
    registry.register_boolean_pref(ASK_ENABLE_ON_DEVICE_SPEECH_MODEL, true);
}

/// `RegisterLocalStatePrefs` حرفيًا وبنفس الترتيب.
pub fn register_local_state_prefs(registry: &mut dyn PrefRegistrySimple) {
    registry.register_boolean_pref(BRAVE_LOCAL_AI_ENABLED, true);
    registry.register_list_pref(HISTORY_EMBEDDINGS_ENABLED_PROFILES);
    // لا نموذج.
    registry.register_integer_pref(ON_DEVICE_SPEECH_MODEL, 0);
}

/// `RegisterLocalStatePrefsForMigration`: الـprefs على نطاق الحالة
/// المحلية التي يقرأها `MigrateObsoleteLocalStatePrefs`.
pub fn register_local_state_prefs_for_migration(registry: &mut dyn PrefRegistrySimple) {
    // أضيف 2026-11.
    registry.register_boolean_pref(OBSOLETE_ON_DEVICE_SPEECH_ENGLISH_MODEL_ENABLED, false);
}

/// `MigrateObsoleteLocalStatePrefs` حرفيًا: أضيف 2026-11؛ النموذج
/// الإنجليزي وحده كان له pref يستطيع المستخدم ضبطه، ولم يضبط شيء
/// pref النموذج متعدد اللغات.
pub fn migrate_obsolete_local_state_prefs(local_state: &mut dyn PrefService) {
    if local_state.get_boolean(OBSOLETE_ON_DEVICE_SPEECH_ENGLISH_MODEL_ENABLED) {
        enable_on_device_speech_model(local_state, OnDeviceSpeechModel::K_ENGLISH);
    }
    local_state.clear_pref(OBSOLETE_ON_DEVICE_SPEECH_ENGLISH_MODEL_ENABLED);
}

#[cfg(test)]
pub(crate) mod test_support {
    use super::*;
    use std::collections::HashMap;

    /// مقابل `TestingPrefServiceSimple` بقدر ما تحتاجه اختبارات
    /// هذا المكوّن: قيم مسجلة بافتراضياتها، و`ClearPref` يعيد
    /// الافتراضية ويمسح «له قيمة مضبوطة» (`HasPrefPath` في
    /// اختبار الأصل يفحص غياب القيمة المضبوطة بعد المسح).
    #[derive(Default)]
    pub struct TestingPrefServiceSimple {
        booleans: HashMap<String, bool>,
        boolean_defaults: HashMap<String, bool>,
        integers: HashMap<String, i32>,
        integer_defaults: HashMap<String, i32>,
        lists: HashMap<String, Vec<PrefValue>>,
    }

    impl TestingPrefServiceSimple {
        pub fn new() -> Self {
            Self::default()
        }

        /// `registry()` في الأصل: التسجيل يمر على الخدمة نفسها
        /// هنا لأن حد الربط trait واحد التنفيذ في الاختبار.
        pub fn registry(&mut self) -> &mut Self {
            self
        }

        pub fn set_boolean(&mut self, path: &str, value: bool) {
            self.booleans.insert(path.to_string(), value);
        }

        /// `HasPrefPath`: هل للـpref قيمة مضبوطة (لا افتراضية فقط).
        pub fn has_pref_path(&self, path: &str) -> bool {
            self.booleans.contains_key(path)
                || self.integers.contains_key(path)
                || self.lists.get(path).is_some_and(|list| !list.is_empty())
        }
    }

    impl PrefRegistrySimple for TestingPrefServiceSimple {
        fn register_boolean_pref(&mut self, path: &str, default_value: bool) {
            self.boolean_defaults
                .insert(path.to_string(), default_value);
        }

        fn register_list_pref(&mut self, path: &str) {
            self.lists.entry(path.to_string()).or_default();
        }

        fn register_integer_pref(&mut self, path: &str, default_value: i32) {
            self.integer_defaults
                .insert(path.to_string(), default_value);
        }
    }

    impl PrefService for TestingPrefServiceSimple {
        fn get_boolean(&self, path: &str) -> bool {
            self.booleans
                .get(path)
                .or_else(|| self.boolean_defaults.get(path))
                .copied()
                .unwrap_or(false)
        }

        fn get_integer(&self, path: &str) -> i32 {
            self.integers
                .get(path)
                .or_else(|| self.integer_defaults.get(path))
                .copied()
                .unwrap_or(0)
        }

        fn get_list(&self, path: &str) -> Vec<PrefValue> {
            self.lists.get(path).cloned().unwrap_or_default()
        }

        fn set_integer(&mut self, path: &str, value: i32) {
            self.integers.insert(path.to_string(), value);
        }

        fn clear_pref(&mut self, path: &str) {
            self.booleans.remove(path);
            self.integers.remove(path);
            self.lists.remove(path);
        }

        fn scoped_list_pref_update(&mut self, path: &str) -> &mut Vec<PrefValue> {
            self.lists.entry(path.to_string()).or_default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::test_support::TestingPrefServiceSimple;
    use super::*;
    use crate::utils::get_enabled_on_device_speech_model;

    /// انعكاس `OnDeviceSpeechPrefMigrationUnitTest` في
    /// `pref_names_unittest.cc`: نفس الإعداد والبيانات والترتيب.
    struct OnDeviceSpeechPrefMigrationUnitTest {
        local_state: TestingPrefServiceSimple,
    }

    impl OnDeviceSpeechPrefMigrationUnitTest {
        fn new() -> Self {
            let mut local_state = TestingPrefServiceSimple::new();
            register_local_state_prefs(local_state.registry());
            register_local_state_prefs_for_migration(local_state.registry());
            Self { local_state }
        }

        /// يضبط pref النموذج الإنجليزي المهمل، يرحّل، ويرجع
        /// النموذج الذي فعّله المستخدم بعدها.
        fn migrate(&mut self, english_enabled: bool) -> Option<OnDeviceSpeechModel> {
            self.local_state
                .set_boolean(K_ENGLISH_PREF, english_enabled);
            migrate_obsolete_local_state_prefs(&mut self.local_state);
            assert!(!self.local_state.has_pref_path(K_ENGLISH_PREF));
            get_enabled_on_device_speech_model(Some(&self.local_state))
        }
    }

    /// pref النموذج الإنجليزي المهمل (`kEnglishPref` في الاختبار).
    const K_ENGLISH_PREF: &str = "brave.local_ai.on_device_speech_model_enabled";

    /// `CarriesOverTheEnglishModel`: النموذج الإنجليزي ينتقل حين
    /// فعّله المستخدم.
    #[test]
    fn carries_over_the_english_model() {
        let mut test = OnDeviceSpeechPrefMigrationUnitTest::new();
        assert_eq!(None, test.migrate(false));
        assert_eq!(Some(OnDeviceSpeechModel::K_ENGLISH), test.migrate(true));
    }

    /// لا اختبار أصلي للتسجيل نفسه؛ الافتراضيات والترتيب كما في
    /// `pref_names.cc` (يقرأها اختبار الأصل ضمنيًا عبر الترحيل).
    #[test]
    fn registration_defaults_match_original() {
        let mut local_state = TestingPrefServiceSimple::new();
        register_profile_prefs(local_state.registry());
        register_local_state_prefs(local_state.registry());
        register_local_state_prefs_for_migration(local_state.registry());
        assert!(!local_state.get_boolean(BRAVE_HISTORY_EMBEDDINGS_ENABLED));
        assert!(local_state.get_boolean(ASK_ENABLE_ON_DEVICE_SPEECH_MODEL));
        assert!(local_state.get_boolean(BRAVE_LOCAL_AI_ENABLED));
        assert!(local_state
            .get_list(HISTORY_EMBEDDINGS_ENABLED_PROFILES)
            .is_empty());
        assert_eq!(0, local_state.get_integer(ON_DEVICE_SPEECH_MODEL));
        assert!(!local_state.get_boolean(OBSOLETE_ON_DEVICE_SPEECH_ENGLISH_MODEL_ENABLED));
    }

    /// مراجعة R8 (بندا 19/20): `GetString` على غير نصية
    /// `DCHECK` فقط في الأصل — يوقف في debug ويعيد فارغًا في
    /// release، لا إيقاف فوري في الإنتاج.
    #[test]
    fn get_string_on_non_string_is_dcheck_only() {
        let value = PrefValue::Other;
        let result = std::panic::catch_unwind(|| value.get_string().to_string());
        if cfg!(debug_assertions) {
            assert!(result.is_err(), "DCHECK must fire in debug builds");
        } else {
            assert_eq!(Some(String::new()), result.ok());
        }
        assert_eq!("x", PrefValue::String("x".to_string()).get_string());
    }
}
