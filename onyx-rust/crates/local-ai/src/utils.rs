// Copyright (c) 2026 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! أدوات التعرف على الكلام على الجهاز — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)، الملفات:
//! - `components/local_ai/core/utils.h`
//! - `components/local_ai/core/utils.cc`
//! - `components/local_ai/core/utils_unittest.cc` (اختباراته الستة
//!   منعكسة أسفل الملف بنفس البيانات والترتيب)
//!
//! حدود صريحة (عيب LOCALAI-05): `base::FeatureList::IsEnabled`
//! لقيمتي `kBraveOnDeviceSpeechRecognition` و
//! `kBraveOnDeviceSpeechMultilingual` تصل كمدخلي `bool` بأسماء
//! الأصل (القيمة الحالية ربط Chromium؛ الافتراضيتان في
//! `features`)، وSingleton `OnDeviceSpeechModelsState::GetInstance`
//! يصل كمثيل صريح، و`PrefService` حد trait في `pref_names`.
//! `ReadFileToBigBuffer`: `DVLOG(0)` لا مقابل له هنا، وتخزين
//! BigBuffer بالذاكرة المشتركة للملفات >64KB حد ربط (عيب
//! LOCALAI-09)؛ قرارات الفتح/الفراغ/القراءة الكاملة حرفية.

use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

use crate::on_device_speech_locales::{
    get_on_device_speech_locales, on_device_speech_model_serves_locale, OnDeviceSpeechLocale,
};
use crate::on_device_speech_models_state::OnDeviceSpeechModelsState;
use crate::on_device_speech_recognition::{BigBuffer, OnDeviceSpeechModel};
use crate::pref_names::{self, PrefService};

/// `CanOfferOnDeviceSpeech`: هل feature Brave والمفتاح الرئيسي
/// للذكاء المحلي يسمحان معًا بالتعرف على الكلام على الجهاز.
/// `local_state` فارغ (`None`، أي `nullptr` في الأصل) يُقرأ
/// كافتراضية المفتاح: مشغّل. المدخل الأول قيمة
/// `base::FeatureList::IsEnabled(kBraveOnDeviceSpeechRecognition)`
/// الحالية عند حد الربط.
pub fn can_offer_on_device_speech(
    k_brave_on_device_speech_recognition_enabled: bool,
    local_state: Option<&dyn PrefService>,
) -> bool {
    k_brave_on_device_speech_recognition_enabled
        && local_state
            .is_none_or(|local_state| local_state.get_boolean(pref_names::BRAVE_LOCAL_AI_ENABLED))
}

/// `CanOfferOnDeviceSpeechModel`: هل يستطيع Brave عرض `model`.
/// صحيح حين `CanOfferOnDeviceSpeech` صحيح، وللنموذج متعدد اللغات
/// حين `kBraveOnDeviceSpeechMultilingual` مفعّل أيضًا. `local_state`
/// فارغ يُقرأ كافتراضية المفتاح: مشغّل.
pub fn can_offer_on_device_speech_model(
    k_brave_on_device_speech_recognition_enabled: bool,
    k_brave_on_device_speech_multilingual_enabled: bool,
    local_state: Option<&dyn PrefService>,
    model: OnDeviceSpeechModel,
) -> bool {
    if !can_offer_on_device_speech(k_brave_on_device_speech_recognition_enabled, local_state) {
        return false;
    }
    model != OnDeviceSpeechModel::K_MULTILINGUAL || k_brave_on_device_speech_multilingual_enabled
}

/// `GetEnabledOnDeviceSpeechModel`: النموذج الذي فعّله المستخدم
/// (`prefs::kOnDeviceSpeechModel`)، أو `None` حين لم يفعّل أيًا.
/// `local_state` فارغ يُقرأ كلا نموذج. قيمة لا نموذج لها (0 لعدم
/// النموذج، أو قيمة من نسخة لاحقة) خطأ عادي يعالجه الأصل بـ
/// `nullopt` — لا إيقاف فوري هنا (بندا 19/20).
pub fn get_enabled_on_device_speech_model(
    local_state: Option<&dyn PrefService>,
) -> Option<OnDeviceSpeechModel> {
    let local_state = local_state?;
    let model = OnDeviceSpeechModel(local_state.get_integer(pref_names::ON_DEVICE_SPEECH_MODEL));
    match model {
        OnDeviceSpeechModel::K_ENGLISH | OnDeviceSpeechModel::K_MULTILINGUAL => Some(model),
        // 0 لعدم النموذج، أو قيمة لا نموذج لها كمن نسخة لاحقة.
        _ => None,
    }
}

/// `EnableOnDeviceSpeechModel`: يفعّل `model` مكان النموذج الذي
/// فعّله المستخدم قبله.
pub fn enable_on_device_speech_model(
    local_state: &mut dyn PrefService,
    model: OnDeviceSpeechModel,
) {
    local_state.set_integer(pref_names::ON_DEVICE_SPEECH_MODEL, model.underlying());
}

/// `ShouldInstallOnDeviceSpeechModel`: هل `model` ليكون على
/// القرص. صحيح حين `CanOfferOnDeviceSpeechModel` صحيح لـ`model`
/// والمستخدم فعّل `model`. `local_state` فارغ يُقرأ كغير مفعّل.
pub fn should_install_on_device_speech_model(
    k_brave_on_device_speech_recognition_enabled: bool,
    k_brave_on_device_speech_multilingual_enabled: bool,
    local_state: Option<&dyn PrefService>,
    model: OnDeviceSpeechModel,
) -> bool {
    can_offer_on_device_speech_model(
        k_brave_on_device_speech_recognition_enabled,
        k_brave_on_device_speech_multilingual_enabled,
        local_state,
        model,
    ) && get_enabled_on_device_speech_model(local_state) == Some(model)
}

/// `GetInstalledOnDeviceSpeechModelForLocale`: النموذج على القرص
/// حين يخدم `locale`، وإلا `None`. (Singleton الأصل مثيل صريح
/// هنا — رأس الملف.)
pub fn get_installed_on_device_speech_model_for_locale(
    state: &OnDeviceSpeechModelsState,
    locale: &OnDeviceSpeechLocale,
) -> Option<OnDeviceSpeechModel> {
    let model = state.get_installed_model()?;
    if !on_device_speech_model_serves_locale(model, locale) {
        return None;
    }
    Some(model)
}

/// `GetInstalledOnDeviceSpeechLocales`: تاغات اللغات التي يخدمها
/// النموذج على القرص، بترتيب `GetOnDeviceSpeechLocales`. فارغة
/// حين لا نموذج على القرص.
pub fn get_installed_on_device_speech_locales(state: &OnDeviceSpeechModelsState) -> Vec<String> {
    let mut tags = Vec::new();
    for locale in get_on_device_speech_locales() {
        if get_installed_on_device_speech_model_for_locale(state, locale).is_some() {
            tags.push(locale.tag.to_string());
        }
    }
    tags
}

/// `CanDownloadMoreOnDeviceSpeechLocales`: هل يستطيع Brave عرض
/// نموذج يخدم لغة لا يخدمها النموذج على القرص. `local_state`
/// فارغ يُقرأ كافتراضية المفتاح الرئيسي: مشغّل.
pub fn can_download_more_on_device_speech_locales(
    k_brave_on_device_speech_recognition_enabled: bool,
    k_brave_on_device_speech_multilingual_enabled: bool,
    local_state: Option<&dyn PrefService>,
    state: &OnDeviceSpeechModelsState,
) -> bool {
    get_on_device_speech_locales().iter().any(|locale| {
        get_installed_on_device_speech_model_for_locale(state, locale).is_none()
            && can_offer_on_device_speech_model(
                k_brave_on_device_speech_recognition_enabled,
                k_brave_on_device_speech_multilingual_enabled,
                local_state,
                locale.model,
            )
    })
}

/// `ReadFileToBigBuffer`: يقرأ ملفًا مباشرة في تخزين BigBuffer.
/// للملفات >64KB يستعمل BigBuffer ذاكرة مشتركة (حد ربط، رأس
/// الملف). يرجع `None` إن تعذر فتح الملف أو كان فارغًا أو تعذرت
/// قراءته كاملًا. يجب أن يعمل على تسلسل يسمح بالحجب. أخطاء
/// عادية كما الأصل: لا إيقاف فوري لأي منها (بندا 19/20).
pub fn read_file_to_big_buffer(path: &Path) -> Option<BigBuffer> {
    // `base::File(path, FLAG_OPEN | FLAG_READ)` ثم `IsValid`.
    let mut file = std::fs::File::open(path).ok()?;
    // `file.GetLength()`؛ `<= 0` فارغ أو غير قابل للقراءة.
    let size = file.seek(SeekFrom::End(0)).ok()?;
    if size == 0 {
        return None;
    }
    file.seek(SeekFrom::Start(0)).ok()?;
    let mut buffer = vec![0u8; usize::try_from(size).ok()?];
    // `file.ReadAndCheck(0, span)`: قراءة كاملة من الإزاحة 0.
    file.read_exact(&mut buffer).ok()?;
    Some(BigBuffer(buffer))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::on_device_speech_locales::resolve_on_device_speech_locale;
    use crate::pref_names::test_support::TestingPrefServiceSimple;
    use std::path::PathBuf;

    const K_ENGLISH: OnDeviceSpeechModel = OnDeviceSpeechModel::K_ENGLISH;
    const K_MULTILINGUAL: OnDeviceSpeechModel = OnDeviceSpeechModel::K_MULTILINGUAL;

    /// انعكاس fixture `OnDeviceSpeechUtilsUnitTest`: الـfeatureتان
    /// مفعّلتان (`InitWithFeatures({kBraveOnDeviceSpeechRecognition,
    /// kBraveOnDeviceSpeechMultilingual}, {})`) وprefs الحالة
    /// المحلية مسجلة. (Singleton الأصل يُمسح في `TearDown`؛ هنا
    /// مثيل لكل اختبار.)
    struct OnDeviceSpeechUtilsUnitTest {
        k_brave_on_device_speech_recognition_enabled: bool,
        k_brave_on_device_speech_multilingual_enabled: bool,
        local_state: TestingPrefServiceSimple,
        state: OnDeviceSpeechModelsState,
    }

    impl OnDeviceSpeechUtilsUnitTest {
        fn new() -> Self {
            let mut local_state = TestingPrefServiceSimple::new();
            pref_names::register_local_state_prefs(local_state.registry());
            Self {
                k_brave_on_device_speech_recognition_enabled: true,
                k_brave_on_device_speech_multilingual_enabled: true,
                local_state,
                state: OnDeviceSpeechModelsState::new(),
            }
        }

        /// ما ينشره مثبّت المكوّن حين يصير `model` على القرص.
        fn install_model(&mut self, model: OnDeviceSpeechModel) {
            self.state
                .set_install_dir(model, &PathBuf::from("/brave/speech/models"));
        }

        fn get_installed_model_for_language(&self, language: &str) -> Option<OnDeviceSpeechModel> {
            let locale = resolve_on_device_speech_locale(language)
                .expect("CHECK(locale) in the original test helper");
            get_installed_on_device_speech_model_for_locale(&self.state, locale)
        }

        fn should_install(&self, model: OnDeviceSpeechModel) -> bool {
            should_install_on_device_speech_model(
                self.k_brave_on_device_speech_recognition_enabled,
                self.k_brave_on_device_speech_multilingual_enabled,
                Some(&self.local_state),
                model,
            )
        }

        fn can_download_more(&self) -> bool {
            can_download_more_on_device_speech_locales(
                self.k_brave_on_device_speech_recognition_enabled,
                self.k_brave_on_device_speech_multilingual_enabled,
                Some(&self.local_state),
                &self.state,
            )
        }
    }

    /// `EnablingAModelReplacesTheOneBefore`: الـpref يحمل نموذجًا
    /// واحدًا على الأكثر؛ تفعيل نموذج يستبدل الذي قبله.
    #[test]
    fn enabling_a_model_replaces_the_one_before() {
        let mut test = OnDeviceSpeechUtilsUnitTest::new();
        assert_eq!(
            None,
            get_enabled_on_device_speech_model(Some(&test.local_state))
        );

        enable_on_device_speech_model(&mut test.local_state, K_ENGLISH);
        assert_eq!(
            Some(K_ENGLISH),
            get_enabled_on_device_speech_model(Some(&test.local_state))
        );
        assert!(test.should_install(K_ENGLISH));
        assert!(!test.should_install(K_MULTILINGUAL));

        enable_on_device_speech_model(&mut test.local_state, K_MULTILINGUAL);
        assert_eq!(
            Some(K_MULTILINGUAL),
            get_enabled_on_device_speech_model(Some(&test.local_state))
        );
        assert!(!test.should_install(K_ENGLISH));
        assert!(test.should_install(K_MULTILINGUAL));
    }

    /// `UnknownPrefValueEnablesNoModel`: قيمة لا نموذج لها، كمن
    /// نسخة لاحقة، تُقرأ كلا نموذج — خطأ عادي بلا إيقاف.
    #[test]
    fn unknown_pref_value_enables_no_model() {
        let mut test = OnDeviceSpeechUtilsUnitTest::new();
        test.local_state
            .set_integer(pref_names::ON_DEVICE_SPEECH_MODEL, 3);
        assert_eq!(
            None,
            get_enabled_on_device_speech_model(Some(&test.local_state))
        );
    }

    /// `InstalledModelServesItsLocales`: متعدد اللغات على القرص
    /// يخدم كل لغة، en-US أيضًا؛ والإنجليزي يخدم en-US فقط.
    #[test]
    fn installed_model_serves_its_locales() {
        let mut test = OnDeviceSpeechUtilsUnitTest::new();
        assert_eq!(None, test.get_installed_model_for_language("en-US"));

        test.install_model(K_ENGLISH);
        assert_eq!(
            Some(K_ENGLISH),
            test.get_installed_model_for_language("en-US")
        );
        assert_eq!(None, test.get_installed_model_for_language("de-DE"));

        // متعدد اللغات يستبدل الإنجليزي على القرص.
        test.state.set_install_dir(K_ENGLISH, Path::new(""));
        test.install_model(K_MULTILINGUAL);
        assert_eq!(
            Some(K_MULTILINGUAL),
            test.get_installed_model_for_language("en-US")
        );
        assert_eq!(
            Some(K_MULTILINGUAL),
            test.get_installed_model_for_language("de-DE")
        );
    }

    /// `InstalledLocalesAreTheOnesOfTheModelOnDisk`.
    #[test]
    fn installed_locales_are_the_ones_of_the_model_on_disk() {
        let mut test = OnDeviceSpeechUtilsUnitTest::new();
        assert!(get_installed_on_device_speech_locales(&test.state).is_empty());

        test.install_model(K_ENGLISH);
        assert_eq!(
            vec!["en-US".to_string()],
            get_installed_on_device_speech_locales(&test.state)
        );

        test.state.set_install_dir(K_ENGLISH, Path::new(""));
        test.install_model(K_MULTILINGUAL);
        // كل لغة، بترتيب جدول اللغات.
        let all_locales: Vec<String> = get_on_device_speech_locales()
            .iter()
            .map(|locale| locale.tag.to_string())
            .collect();
        assert_eq!(
            all_locales,
            get_installed_on_device_speech_locales(&test.state)
        );
    }

    /// `CanDownloadMoreUntilTheModelOnDiskServesAll`.
    #[test]
    fn can_download_more_until_the_model_on_disk_serves_all() {
        let mut test = OnDeviceSpeechUtilsUnitTest::new();
        assert!(test.can_download_more());

        // متعدد اللغات يخدم أكثر مما يخدمه الإنجليزي.
        test.install_model(K_ENGLISH);
        assert!(test.can_download_more());

        test.state.set_install_dir(K_ENGLISH, Path::new(""));
        test.install_model(K_MULTILINGUAL);
        assert!(!test.can_download_more());
    }

    /// `CannotDownloadAModelThatBraveCannotOffer`.
    #[test]
    fn cannot_download_a_model_that_brave_cannot_offer() {
        let mut test = OnDeviceSpeechUtilsUnitTest::new();
        // `InitAndDisableFeature(kBraveOnDeviceSpeechMultilingual)`.
        test.k_brave_on_device_speech_multilingual_enabled = false;
        test.install_model(K_ENGLISH);

        // متعدد اللغات وحده يخدم أكثر مما يخدمه الإنجليزي.
        assert!(!test.can_download_more());
    }

    /// لا اختبار أصلي لـ`ReadFileToBigBuffer` في اللقطة؛ قراراته
    /// الثلاثة كما في `utils.cc`: مفقود/فارغ إلى `None`، ومقروء
    /// كاملًا إلى بايتاته.
    #[test]
    fn read_file_to_big_buffer_decisions() {
        let dir = std::env::temp_dir().join(format!(
            "onyx-rust-local-ai-utils-test-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).expect("create temp dir");
        let missing = dir.join("missing.bin");
        let empty = dir.join("empty.bin");
        let full = dir.join("full.bin");
        std::fs::write(&empty, b"").expect("write empty");
        std::fs::write(&full, b"nemotron").expect("write full");

        assert_eq!(None, read_file_to_big_buffer(&missing));
        assert_eq!(None, read_file_to_big_buffer(&empty));
        assert_eq!(
            Some(BigBuffer(b"nemotron".to_vec())),
            read_file_to_big_buffer(&full)
        );

        let _ = std::fs::remove_dir_all(&dir);
    }
}
