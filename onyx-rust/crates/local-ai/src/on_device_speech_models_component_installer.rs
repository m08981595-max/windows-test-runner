// Copyright (c) 2026 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! مثبّت مكوّنات نماذج التعرف على الكلام على الجهاز — ترجمة حرفية
//! إلى Rust من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)، الملفات:
//! - `components/local_ai/core/on_device_speech_models_component_installer.h`
//! - `components/local_ai/core/on_device_speech_models_component_installer.cc`
//! - `components/local_ai/core/on_device_speech_models_component_installer_unittest.cc`
//!   (اختباراته الـ34 المُعامَلة على النموذجين والاختباران
//!   الخاصان منعكسة أسفل الملف بنفس البيانات والترتيب)
//!
//! المترجم: معرفا المكوّنين وجدول إعداد كل نموذج (المعرف وهاش
//! المفتاح ومجلد التثبيت والاسم)، سياسة المثبّت بقراراتها،
//! وقرارات `ModelComponentRegistrar` و
//! `OnDeviceSpeechModelsComponentRegistrar` كآلتي أحداث ترجعان
//! أفعالًا مرتبة ([`SpeechRegistrarAction`]) بنفس فروع الأصل
//! وترتيبها، ودوال الإدارة الثلاث.
//!
//! حدود صريحة (عيبا LOCALAI-05/06): `ComponentUpdateService`
//! (تسجيل/إلغاء/إلغاء تحديث/مراقبة `ServiceObserver`) و
//! `ComponentInstaller` (task runner وحذف الملفات) و
//! `BraveOnDemandUpdater` و`PrefChangeRegistrar` و
//! `base::BindPostTaskToCurrentDefault` (جواب كل طلب يصل من مهمة
//! لا داخل نداء المستدعي أبدًا) وSingletonات `GetInstance` ربط
//! Chromium؛ الأفعال هنا ما ينفذه ذلك الربط، ونتائج الخدمة
//! واكتمال التسجيل وجواب `EnsureInstalled` وأحداث `OnEvent`
//! أحداث تدخل الآلة كما في الأصل. قيمتا الـfeature الحاليتان
//! مدخلا `bool` عند حساب `should_install` في `utils`.

use std::path::{Path, PathBuf};

use crate::on_device_speech_models_state::{get_model_dir_name, OnDeviceSpeechModelsState};
use crate::on_device_speech_recognition::OnDeviceSpeechModel;
use crate::pref_names::{self, PrefService};
use crate::update_client::{
    CancelMode, ComponentState, CrxInstallerResult, Error, InstallerAttributes,
};
use crate::utils::{get_enabled_on_device_speech_model, should_install_on_device_speech_model};

/// `kOnDeviceSpeechEnglishModelComponentId`: معرف مكوّن النموذج
/// الإنجليزي، مشتق من المفتاح العام الذي يوقَّع به مكوّنه.
pub const ON_DEVICE_SPEECH_ENGLISH_MODEL_COMPONENT_ID: &str = "nhkekccefdppopbldokibkoegppanbba";
/// `kOnDeviceSpeechMultilingualModelComponentId`: معرف مكوّن
/// النموذج متعدد اللغات، مشتق من المفتاح العام الذي يوقَّع به
/// مكوّنه.
pub const ON_DEVICE_SPEECH_MULTILINGUAL_MODEL_COMPONENT_ID: &str =
    "gcanmpgghlnodnjdmialcjddcnloedij";

/// `ComponentConfig` في النطاق المجهول في الأصل.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ComponentConfig {
    /// `id`: معرف المكوّن.
    pub id: &'static str,
    /// `public_key_sha256`: SHA256 للمفتاح العام للمكوّن
    /// (`crypto::hash::kSha256Size` = 32).
    pub public_key_sha256: [u8; 32],
    /// `install_dir`: مجلد التثبيت النسبي.
    pub install_dir: &'static str,
    /// `name`: اسم المكوّن.
    pub name: &'static str,
}

/// `GetComponentConfig` في النطاق المجهول، بجدوليه حرفيًا.
///
/// فرع `NOTREACHED()` في الأصل بعد الـswitch: مستحيل لقيمتي
/// النموذج الصالحتين، ولا يصله إلا قيمة مصبوبة لا نموذج لها؛
/// يقابله `unreachable!` إيقافًا فوريًا كاملًا (SPEC بندا 19/20)،
/// مختبر `should_panic` أسفل الملف.
pub fn get_component_config(model: OnDeviceSpeechModel) -> &'static ComponentConfig {
    static ENGLISH_CONFIG: ComponentConfig = ComponentConfig {
        id: ON_DEVICE_SPEECH_ENGLISH_MODEL_COMPONENT_ID,
        public_key_sha256: [
            0xd7, 0xa4, 0xa2, 0x24, 0x53, 0xff, 0xef, 0x1b, 0x3e, 0xa8, 0x1a, 0xe4, 0x6f, 0xf0,
            0xd1, 0x10, 0xac, 0xaa, 0x39, 0x3b, 0x03, 0xcd, 0xf1, 0x10, 0x04, 0x5e, 0xf9, 0x33,
            0xf5, 0xe9, 0x6c, 0x4d,
        ],
        install_dir: "BraveOnDeviceSpeechModels",
        name: "Brave On-Device Speech Models",
    };
    static MULTILINGUAL_CONFIG: ComponentConfig = ComponentConfig {
        id: ON_DEVICE_SPEECH_MULTILINGUAL_MODEL_COMPONENT_ID,
        public_key_sha256: [
            0x62, 0x0d, 0xcf, 0x66, 0x7b, 0xde, 0x3d, 0x93, 0xc8, 0x0b, 0x29, 0x33, 0x2d, 0xbe,
            0x43, 0x89, 0x49, 0xe0, 0xcc, 0xf8, 0x75, 0x76, 0x26, 0x41, 0xcd, 0xaf, 0xbf, 0x64,
            0xfb, 0x20, 0xfe, 0x70,
        ],
        install_dir: "BraveOnDeviceSpeechMultilingualModels",
        name: "Brave On-Device Speech Multilingual Models",
    };
    match model {
        OnDeviceSpeechModel::K_ENGLISH => &ENGLISH_CONFIG,
        OnDeviceSpeechModel::K_MULTILINGUAL => &MULTILINGUAL_CONFIG,
        _ => unreachable!("NOTREACHED in local_ai::GetComponentConfig"),
    }
}

/// رد منتظر على تسجيل نموذج: طلب مستدعٍ حقيقي أو `base::DoNothing`
/// الذي يمرره `Sync`. الأصل يجيبهما معًا بنفس النجاح؛ التمييز هنا
/// حتى يرى الربط (والاختبار) أي جواب لأي مستدعٍ.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PendingCallback {
    /// callback مستدعي `MaybeRegisterOnDeviceSpeechModelsComponent`.
    Request,
    /// `base::DoNothing()` من `Sync`.
    DoNothing,
}

/// أفعال قرارات مسجّلات نماذج الكلام بترتيب تنفيذها في الأصل؛
/// ينفذها ربط Chromium (رأس الملف).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SpeechRegistrarAction {
    /// `installer_->Register(cus_, OnRegistered)` بالمثبّت المعاد
    /// استعماله؛ اكتماله حدث
    /// [`ModelComponentRegistrar::on_registered`].
    RegisterComponent {
        /// النموذج صاحب التسجيل.
        model: OnDeviceSpeechModel,
        /// هوية `ComponentInstaller` المعاد استعماله.
        installer_id: u64,
    },
    /// `BraveOnDemandUpdater::EnsureInstalled(id, OnEnsureInstalled)`؛
    /// جوابه حدث [`ModelComponentRegistrar::on_ensure_installed`].
    EnsureInstalled {
        /// معرف مكوّن النموذج.
        component_id: &'static str,
    },
    /// `cus_observation_.Observe(cus_)`: مراقبة خدمة التحديث قبل
    /// طلب التنزيل حتى لا يفوت حدث يسببه.
    ObserveComponentUpdateService {
        /// النموذج المراقِب.
        model: OnDeviceSpeechModel,
    },
    /// `cus_observation_.Reset()` في `SettlePendingRequests`:
    /// إيقاف المراقبة قبل جواب أي منتظر.
    StopObservingComponentUpdateService {
        /// النموذج المراقِب.
        model: OnDeviceSpeechModel,
    },
    /// `cus_->UnregisterComponent(id)`؛ نتيجته تدخل
    /// [`ModelComponentRegistrar::on_unregistered`].
    UnregisterComponent {
        /// النموذج صاحب المكوّن.
        model: OnDeviceSpeechModel,
        /// معرف مكوّن النموذج.
        component_id: &'static str,
    },
    /// `cus_->Cancel(id, CancelMode::kDeletePartialDownload)`.
    CancelComponentUpdate {
        /// معرف مكوّن النموذج.
        component_id: &'static str,
        /// وضع الإلغاء كما في الأصل.
        mode: CancelMode,
    },
    /// `OnDeviceSpeechModelsState::SetInstallDir(model, FilePath())`
    /// قبل ذهاب الملفات، فلا شيء يعمل على نموذج ملفاته في طريقها
    /// للخارج.
    ClearInstallDir {
        /// النموذج الممسوح مجلده.
        model: OnDeviceSpeechModel,
    },
    /// `installer_->Uninstall()` بالمثبّت المعاد استعماله.
    UninstallComponent {
        /// النموذج صاحب المكوّن.
        model: OnDeviceSpeechModel,
        /// هوية `ComponentInstaller` المعاد استعماله.
        installer_id: u64,
    },
    /// `local_state->ClearPref(prefs::kOnDeviceSpeechModel)` في
    /// `Sync`؛ مسحه يشغّل `Sync` ثانية عند الربط (إشعار الـpref)
    /// وتلك الجولة تزيل النموذج.
    ClearEnabledModelPref,
    /// جواب الردود المنتظرة معًا بنفس النجاح
    /// (`SettlePendingRequests`، أو رفض `Register` الفوري)؛ في
    /// الأصل كل جواب يصل من مهمة منشورة لا داخل نداء المستدعي.
    AnswerPendingRequests {
        /// النموذج صاحب الطلبات.
        model: OnDeviceSpeechModel,
        /// الردود المجابة بترتيب وصولها.
        answered: Vec<PendingCallback>,
        /// هل النموذج مثبّت في النهاية.
        success: bool,
    },
}

/// مدخلات قرارات مسجّل نموذج عند حدث، كما يقرأها الأصل من الـprefs
/// والـfeatures والحالة في تلك اللحظة.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpeechRegistrarInputs {
    /// `ShouldInstallOnDeviceSpeechModel(prefs, model)`.
    pub should_install: bool,
    /// `GetEnabledOnDeviceSpeechModel(prefs)`.
    pub enabled_model: Option<OnDeviceSpeechModel>,
    /// `OnDeviceSpeechModelsState::IsModelInstalled(model)`.
    pub is_model_installed: bool,
}

/// `ModelComponentRegistrar` في النطاق المجهول: يملك تسجيل مكوّن
/// نموذج واحد طوال الجلسة ويتبع المفتاح الرئيسي و
/// `prefs::kOnDeviceSpeechModel`، فالنموذج على القرص فقط بينما
/// `ShouldInstallOnDeviceSpeechModel` صحيح له. وهو أيضًا الموضع
/// الواحد الذي يقرر متى ينتهي طلب تثبيت النموذج، ويجيبه بهل
/// النموذج مثبّت. التسجيل والإزالة يمران بالمثبّت الواحد الذي
/// يحمله، وهو ما يرتّب إزالة ضد تثبيت بدل سباقهما على تسلسل لا
/// علاقة له.
#[derive(Debug)]
pub struct ModelComponentRegistrar {
    model: OnDeviceSpeechModel,
    /// `cus_ != nullptr`: محفوظ من `Start` حتى `Shutdown`، وهو
    /// أيضًا ما يخبر تسجيلًا جاريًا أنه هبط متأخرًا عن إتمامه.
    cus_present: bool,
    /// `pref_change_registrar_.IsEmpty()`.
    pref_change_registrar_empty: bool,
    /// هل `cus_observation_` يراقب خدمة التحديث الآن.
    observing: bool,
    /// `registration_pending_`: صحيح من `Register` حتى
    /// `OnRegistered`. المكوّن غائب عن خدمة التحديث طوال تلك
    /// النافذة، فتسجيل ثانٍ كان سيسجله مرتين وإلغاء تسجيل لن
    /// يجد شيئًا.
    registration_pending: bool,
    /// `pending_callbacks_`: تُجاب معًا، فكل من سأل أثناء تسجيل
    /// جارٍ واحد ينتظر ذلك التسجيل نفسه.
    pending_callbacks: Vec<PendingCallback>,
    /// `installer_` المعاد استعماله (رأس نوع مسجّل النماذج
    /// المحلية لسبب إعادة الاستعمال نفسه).
    installer_id: Option<u64>,
    next_installer_id: u64,
}

impl ModelComponentRegistrar {
    /// `ModelComponentRegistrar(model)`.
    pub fn new(model: OnDeviceSpeechModel) -> Self {
        Self {
            model,
            cus_present: false,
            pref_change_registrar_empty: true,
            observing: false,
            registration_pending: false,
            pending_callbacks: Vec::new(),
            installer_id: None,
            next_installer_id: 1,
        }
    }

    /// نموذج هذا المسجّل.
    pub fn model(&self) -> OnDeviceSpeechModel {
        self.model
    }

    fn config(&self) -> &'static ComponentConfig {
        get_component_config(self.model)
    }

    /// `Start`: مرة في العملية أو مرة لكل `Shutdown`.
    /// `local_state` مطلوب؛ `cus` قد يكون فارغًا فيترك المسجّل بلا
    /// شيء يسجل ضده وكل طلب مرفوضًا. عند الربط يُهيأ
    /// `PrefChangeRegistrar` ويُضاف المفتاح الرئيسي و
    /// `kOnDeviceSpeechModel` بترتيب الأصل ثم `Sync`.
    ///
    /// `CHECK(pref_change_registrar_.IsEmpty() && !cus_)` ثم
    /// `CHECK(local_state)` في الأصل يقابلهما `assert!` إيقافًا
    /// فوريًا كاملًا بنفس الموضع والترتيب (بندا 19/20)، مختبران
    /// `should_panic` أسفل الملف.
    pub fn start(
        &mut self,
        cus_present: bool,
        local_state_present: bool,
        inputs: SpeechRegistrarInputs,
    ) -> Vec<SpeechRegistrarAction> {
        assert!(
            self.pref_change_registrar_empty && !self.cus_present,
            "CHECK(pref_change_registrar_.IsEmpty() && !cus_) in ModelComponentRegistrar::Start"
        );
        assert!(
            local_state_present,
            "CHECK(local_state) in ModelComponentRegistrar::Start"
        );
        self.cus_present = cus_present;
        self.pref_change_registrar_empty = false;
        self.sync(inputs)
    }

    /// `Shutdown`: يسقط المراجع؛ لا نموذج يستطيع الوصول بعد ترك
    /// خدمة التحديث، فطلب ما زال منتظرًا انتهى.
    pub fn shutdown(&mut self, is_model_installed: bool) -> Vec<SpeechRegistrarAction> {
        self.pref_change_registrar_empty = true;
        self.cus_present = false;
        self.installer_id = None;
        self.registration_pending = false;
        self.settle_pending_requests(is_model_installed)
    }

    /// `Register(callback)` لطلب مستدعٍ: يسجل المكوّن، وهو أيضًا
    /// يطلب التنزيل؛ يضم تسجيلًا جاريًا بدل بدء ثانٍ.
    pub fn register(&mut self, inputs: SpeechRegistrarInputs) -> Vec<SpeechRegistrarAction> {
        self.register_callback(PendingCallback::Request, inputs)
    }

    fn register_callback(
        &mut self,
        callback: PendingCallback,
        inputs: SpeechRegistrarInputs,
    ) -> Vec<SpeechRegistrarAction> {
        // يُجاب من مهمة على كل مسار، فلا جواب يهبط داخل نداء
        // المستدعي نفسه (حد الربط في رأس الملف).
        if !self.cus_present || !inputs.should_install {
            return vec![SpeechRegistrarAction::AnswerPendingRequests {
                model: self.model,
                answered: vec![callback],
                success: false,
            }];
        }
        self.pending_callbacks.push(callback);
        if self.registration_pending {
            return Vec::new();
        }
        self.registration_pending = true;
        let installer_id = self.ensure_installer();
        vec![SpeechRegistrarAction::RegisterComponent {
            model: self.model,
            installer_id,
        }]
    }

    /// `Sync`: يستدعيه الربط عند تغير المفتاح الرئيسي أو
    /// `kOnDeviceSpeechModel`.
    pub fn sync(&mut self, inputs: SpeechRegistrarInputs) -> Vec<SpeechRegistrarAction> {
        if !inputs.should_install {
            // المفتاح أو feature أخذ النموذج. تفعيل النموذج لا
            // يعيش بعدهما، فإعادة تشغيلهما تسأل من جديد بدل
            // التنزيل. مسحه يشغّل `Sync` ثانية، وتلك الجولة تزيل
            // النموذج.
            if inputs.enabled_model == Some(self.model) {
                return vec![SpeechRegistrarAction::ClearEnabledModelPref];
            }
            return self.unregister();
        }
        self.register_callback(PendingCallback::DoNothing, inputs)
    }

    /// `OnRegistered`. المدخل الثاني
    /// `BraveOnDemandUpdater::is_component_update_disabled()`.
    pub fn on_registered(
        &mut self,
        inputs: SpeechRegistrarInputs,
        is_component_update_disabled: bool,
    ) -> Vec<SpeechRegistrarAction> {
        self.registration_pending = false;
        // `Shutdown` عمل أثناء الجريان. السقوط لأسفل كان سيقرأ
        // الـprefs التي أسقطها كمفتاح رئيسي مطفأ ويزيل النموذج.
        if !self.cus_present {
            return self.settle_pending_requests(inputs.is_model_installed);
        }
        // المفتاح انطفأ أو النموذج عُطّل أثناء الجريان، فإلغاء
        // التسجيل الذي عمله لم يجد شيئًا يزيله. لا شيء آخر سيحاول
        // ثانية، فأنهِ الإزالة هنا.
        if !inputs.should_install {
            return self.unregister();
        }
        // التسجيل نشر ما كان على القرص أصلًا. التنزيل وحده مرفوض،
        // وهو ما يمنعه --disable-component-update وما يطلق DCHECK
        // في BraveOnDemandUpdater.
        if is_component_update_disabled {
            return self.settle_pending_requests(inputs.is_model_installed);
        }
        // يُراقب قبل طلب التنزيل حتى لا يفوت حدث يسببه. طلب أثناء
        // جريان آخر لا يبدأ شيئًا ويُجاب `UPDATE_IN_PROGRESS`،
        // فكيف انتهى ذلك التنزيل يُبلَّغ فقط على `OnEvent`.
        let mut actions = Vec::new();
        if !self.observing {
            self.observing = true;
            actions
                .push(SpeechRegistrarAction::ObserveComponentUpdateService { model: self.model });
        }
        actions.push(SpeechRegistrarAction::EnsureInstalled {
            component_id: self.config().id,
        });
        actions
    }

    /// `OnEnsureInstalled`: `UPDATE_IN_PROGRESS` يترك الطلب
    /// منتظرًا `ServiceObserver::OnEvent`؛ كل جواب آخر ينهيه،
    /// ومنه `NONE` لتحديث لم يبدأ لأن نسخة كانت مثبّتة أصلًا.
    pub fn on_ensure_installed(
        &mut self,
        error: Error,
        is_model_installed: bool,
    ) -> Vec<SpeechRegistrarAction> {
        if error == Error::UpdateInProgress {
            return Vec::new();
        }
        self.settle_pending_requests(is_model_installed)
    }

    /// `ServiceObserver::OnEvent`: لا يُراقب إلا لطلب منتظر
    /// تنزيلًا، وكل تصريف يوقف المراقبة، فدائمًا واحد منتظر هنا.
    pub fn on_event(
        &mut self,
        item_id: &str,
        item_state: ComponentState,
        is_model_installed: bool,
    ) -> Vec<SpeechRegistrarAction> {
        if item_id != self.config().id {
            return Vec::new();
        }
        // أول حالة لا يستطيع تحديث مغادرتها تسوّي المنتظر. أي حالة
        // هي لا يقول شيئًا وحده، ف`kUpdated` و`kUpToDate` كلاهما
        // قد يترك لا نموذج خلفه.
        if matches!(
            item_state,
            ComponentState::KUpdated | ComponentState::KUpToDate | ComponentState::KUpdateError
        ) {
            return self.settle_pending_requests(is_model_installed);
        }
        Vec::new()
    }

    /// `Unregister` حتى نداء الخدمة: بلا `cus_` لا نداء أصلًا
    /// ويُستكمل فورًا بنتيجة «لم يكن مسجلًا».
    fn unregister(&mut self) -> Vec<SpeechRegistrarAction> {
        if self.cus_present {
            return vec![SpeechRegistrarAction::UnregisterComponent {
                model: self.model,
                component_id: self.config().id,
            }];
        }
        self.on_unregistered(false)
    }

    /// استكمال `Unregister` بعد نتيجة
    /// `cus_->UnregisterComponent(id)`.
    pub fn on_unregistered(&mut self, was_registered: bool) -> Vec<SpeechRegistrarAction> {
        let mut actions = Vec::new();
        // لا نزيل الملفات بأنفسنا إلا حين لم تفعل الخدمة (هي تلغي
        // تثبيت ما سجلته) ولا تسجيل جارٍ قد يثبّتها بعد.
        // الخدمة تنتظر تحديثًا جاريًا قبل إلغاء تثبيت ما سجلته؛
        // إلغاء التحديث يوقف تنزيله فلا تهبط الملفات لتُزال.
        // تحديث تجاوز نقطة إلغائه ما زال يهبط، و`ComponentReady`
        // لا ينشره.
        //
        // طلب يُطلب ثانية قبل انتهاء التحديث الملغى يضم ذلك
        // التحديث ويأخذ false عند انتهائه؛ لا شيء ينزّل النموذج
        // عندها حتى الطلب التالي أو فحص التحديث التالي أو بدء
        // المتصفح التالي.
        if was_registered {
            actions.push(SpeechRegistrarAction::CancelComponentUpdate {
                component_id: self.config().id,
                mode: CancelMode::KDeletePartialDownload,
            });
        }
        // يُنشر قبل ذهاب الملفات، فلا شيء يعمل على نموذج ملفاته
        // في طريقها للخارج.
        actions.push(SpeechRegistrarAction::ClearInstallDir { model: self.model });
        if !was_registered && !self.registration_pending {
            let installer_id = self.ensure_installer();
            actions.push(SpeechRegistrarAction::UninstallComponent {
                model: self.model,
                installer_id,
            });
        }
        // تسجيل ما زال جاريًا يقرأ الـprefs ثانية عند هبوطه، وهو
        // ما يدع طلبًا طُلب ثانية قبلها ينهي التثبيت الذي بدأه.
        // بلا جارٍ، لا شيء آخر سيجيب المنتظر. النجاح بعد مسح
        // مجلد التثبيت أعلاه false دائمًا كما يقرأه الأصل من
        // الحالة بعد المسح.
        if !self.registration_pending {
            actions.extend(self.settle_pending_requests(false));
        }
        actions
    }

    /// `SettlePendingRequests`: يجيب كل طلب منتظر هذا التسجيل،
    /// ويوقف مراقبة خدمة التحديث التي لا تُراقب إلا لهم.
    fn settle_pending_requests(&mut self, is_model_installed: bool) -> Vec<SpeechRegistrarAction> {
        let mut actions = Vec::new();
        if self.observing {
            self.observing = false;
            actions.push(SpeechRegistrarAction::StopObservingComponentUpdateService {
                model: self.model,
            });
        }
        if self.pending_callbacks.is_empty() {
            return actions;
        }
        let answered = std::mem::take(&mut self.pending_callbacks);
        actions.push(SpeechRegistrarAction::AnswerPendingRequests {
            model: self.model,
            answered,
            success: is_model_installed,
        });
        actions
    }

    /// هل يراقب خدمة التحديث الآن (`cus_observation_.IsObserving`).
    pub fn is_observing(&self) -> bool {
        self.observing
    }

    /// `EnsureInstaller`.
    fn ensure_installer(&mut self) -> u64 {
        if let Some(installer_id) = self.installer_id {
            return installer_id;
        }
        let installer_id = self.next_installer_id;
        self.next_installer_id += 1;
        self.installer_id = Some(installer_id);
        installer_id
    }
}

/// `OnDeviceSpeechModelsComponentRegistrar` في النطاق المجهول:
/// يحمل مسجّل كل نموذج. (Singleton الأصل مثيل صريح هنا.)
#[derive(Debug)]
pub struct OnDeviceSpeechModelsComponentRegistrar {
    english: ModelComponentRegistrar,
    multilingual: ModelComponentRegistrar,
}

impl Default for OnDeviceSpeechModelsComponentRegistrar {
    fn default() -> Self {
        Self::new()
    }
}

impl OnDeviceSpeechModelsComponentRegistrar {
    /// منشئ الأصل الافتراضي: إنجليزي ثم متعدد اللغات.
    pub fn new() -> Self {
        Self {
            english: ModelComponentRegistrar::new(OnDeviceSpeechModel::K_ENGLISH),
            multilingual: ModelComponentRegistrar::new(OnDeviceSpeechModel::K_MULTILINGUAL),
        }
    }

    /// `Start`: مرة في العملية أو مرة لكل `Shutdown`؛ الإنجليزي
    /// ثم متعدد اللغات كما ترتيب الأصل.
    pub fn start(
        &mut self,
        cus_present: bool,
        local_state_present: bool,
        english_inputs: SpeechRegistrarInputs,
        multilingual_inputs: SpeechRegistrarInputs,
    ) -> Vec<SpeechRegistrarAction> {
        let mut actions = self
            .english
            .start(cus_present, local_state_present, english_inputs);
        actions.extend(self.multilingual.start(
            cus_present,
            local_state_present,
            multilingual_inputs,
        ));
        actions
    }

    /// `Shutdown`: الإنجليزي ثم متعدد اللغات.
    pub fn shutdown(
        &mut self,
        english_is_installed: bool,
        multilingual_is_installed: bool,
    ) -> Vec<SpeechRegistrarAction> {
        let mut actions = self.english.shutdown(english_is_installed);
        actions.extend(self.multilingual.shutdown(multilingual_is_installed));
        actions
    }

    /// `Register(model, callback)`.
    pub fn register(
        &mut self,
        model: OnDeviceSpeechModel,
        inputs: SpeechRegistrarInputs,
    ) -> Vec<SpeechRegistrarAction> {
        self.get_registrar_mut(model).register(inputs)
    }

    /// `Sync` لنموذج واحد عند تغير pref مراقب؛ الربط يستدعيه
    /// للنموذجين بترتيب بدئهما.
    pub fn sync(
        &mut self,
        model: OnDeviceSpeechModel,
        inputs: SpeechRegistrarInputs,
    ) -> Vec<SpeechRegistrarAction> {
        self.get_registrar_mut(model).sync(inputs)
    }

    /// اكتمال تسجيل نموذج (`OnRegistered`).
    pub fn on_registered(
        &mut self,
        model: OnDeviceSpeechModel,
        inputs: SpeechRegistrarInputs,
        is_component_update_disabled: bool,
    ) -> Vec<SpeechRegistrarAction> {
        self.get_registrar_mut(model)
            .on_registered(inputs, is_component_update_disabled)
    }

    /// نتيجة إلغاء تسجيل نموذج (استكمال `Unregister`).
    pub fn on_unregistered(
        &mut self,
        model: OnDeviceSpeechModel,
        was_registered: bool,
    ) -> Vec<SpeechRegistrarAction> {
        self.get_registrar_mut(model)
            .on_unregistered(was_registered)
    }

    /// جواب `EnsureInstalled` لنموذج (`OnEnsureInstalled`).
    pub fn on_ensure_installed(
        &mut self,
        model: OnDeviceSpeechModel,
        error: Error,
        is_model_installed: bool,
    ) -> Vec<SpeechRegistrarAction> {
        self.get_registrar_mut(model)
            .on_ensure_installed(error, is_model_installed)
    }

    /// حدث خدمة تحديث لنموذج (`ServiceObserver::OnEvent`).
    pub fn on_event(
        &mut self,
        model: OnDeviceSpeechModel,
        item_id: &str,
        item_state: ComponentState,
        is_model_installed: bool,
    ) -> Vec<SpeechRegistrarAction> {
        self.get_registrar_mut(model)
            .on_event(item_id, item_state, is_model_installed)
    }

    /// هل مسجّل نموذج يراقب خدمة التحديث الآن.
    pub fn is_observing(&self, model: OnDeviceSpeechModel) -> bool {
        self.get_registrar(model).is_observing()
    }

    /// `GetRegistrar` (النسخة const).
    ///
    /// فرع `NOTREACHED()` في الأصل بعد الـswitch: قيمة مصبوبة لا
    /// نموذج لها فقط؛ `unreachable!` مختبر `should_panic`.
    fn get_registrar(&self, model: OnDeviceSpeechModel) -> &ModelComponentRegistrar {
        match model {
            OnDeviceSpeechModel::K_ENGLISH => &self.english,
            OnDeviceSpeechModel::K_MULTILINGUAL => &self.multilingual,
            _ => unreachable!("NOTREACHED in OnDeviceSpeechModelsComponentRegistrar::GetRegistrar"),
        }
    }

    fn get_registrar_mut(&mut self, model: OnDeviceSpeechModel) -> &mut ModelComponentRegistrar {
        match model {
            OnDeviceSpeechModel::K_ENGLISH => &mut self.english,
            OnDeviceSpeechModel::K_MULTILINGUAL => &mut self.multilingual,
            _ => unreachable!("NOTREACHED in OnDeviceSpeechModelsComponentRegistrar::GetRegistrar"),
        }
    }
}

/// `OnDeviceSpeechModelsComponentInstallerPolicy`: سياسة محدّث
/// المكونات لنموذج واحد من نماذج التعرف على الكلام على الجهاز.
/// معروضة للاختبار على نمط Chromium. `local_state` يبوّب
/// `ComponentReady` على `ShouldInstallOnDeviceSpeechModel` الذي قد
/// يصير false أثناء تحديث جارٍ أصلًا (يصل عند القرار هنا بدل
/// المؤشر المحفوظ في الأصل).
#[derive(Debug, Clone, Copy)]
pub struct OnDeviceSpeechModelsComponentInstallerPolicy {
    model: OnDeviceSpeechModel,
}

impl OnDeviceSpeechModelsComponentInstallerPolicy {
    /// `OnDeviceSpeechModelsComponentInstallerPolicy(model, local_state)`.
    pub fn new(model: OnDeviceSpeechModel) -> Self {
        Self { model }
    }

    /// `VerifyInstallation`: `base::DirectoryExists(install_dir
    /// .AppendASCII(GetModelDirName(model)))` — مجلد النموذج
    /// الفرعي موجود فعلًا.
    pub fn verify_installation(&self, install_dir: &Path) -> bool {
        install_dir.join(get_model_dir_name(self.model)).is_dir()
    }

    /// `SupportsGroupPolicyEnabledComponentUpdates`: `false`.
    pub fn supports_group_policy_enabled_component_updates(&self) -> bool {
        false
    }

    /// `RequiresNetworkEncryption`: `false`.
    pub fn requires_network_encryption(&self) -> bool {
        false
    }

    /// `OnCustomInstall`: `Result(InstallError::NONE)`.
    pub fn on_custom_install(&self) -> CrxInstallerResult {
        CrxInstallerResult::none()
    }

    /// `OnCustomUninstall`: فارغة في الأصل.
    pub fn on_custom_uninstall(&self) {}

    /// `ComponentReady`: مجلد فارغ لا شيء؛ إلغاء التسجيل مؤجل
    /// خلف تحديث جارٍ، والتحديث يُلغى لكن واحدًا تجاوز نقطة إلغائه
    /// ما زال يهبط، فهذا ما زال يطلق لتنزيل بدأ قبل انطفاء
    /// المفتاح أو تعطيل النموذج — عندها لا نشر. وإلا يُضبط مجلد
    /// تثبيت النموذج في الحالة.
    pub fn component_ready(
        &self,
        k_brave_on_device_speech_recognition_enabled: bool,
        k_brave_on_device_speech_multilingual_enabled: bool,
        local_state: Option<&dyn PrefService>,
        state: &mut OnDeviceSpeechModelsState,
        install_dir: &Path,
    ) {
        if install_dir.as_os_str().is_empty() {
            return;
        }
        if !should_install_on_device_speech_model(
            k_brave_on_device_speech_recognition_enabled,
            k_brave_on_device_speech_multilingual_enabled,
            local_state,
            self.model,
        ) {
            return;
        }
        state.set_install_dir(self.model, install_dir);
    }

    /// `GetRelativeInstallDir`: من إعداد النموذج.
    pub fn get_relative_install_dir(&self) -> PathBuf {
        PathBuf::from(get_component_config(self.model).install_dir)
    }

    /// `GetHash`: يعيّن SHA256 مفتاح النموذج العام (32 بايت).
    pub fn get_hash(&self, hash: &mut Vec<u8>) {
        hash.clear();
        hash.extend_from_slice(&get_component_config(self.model).public_key_sha256);
    }

    /// `GetName`: من إعداد النموذج.
    pub fn get_name(&self) -> String {
        get_component_config(self.model).name.to_string()
    }

    /// `GetInstallerAttributes`: فارغة.
    pub fn get_installer_attributes(&self) -> InstallerAttributes {
        InstallerAttributes::default()
    }

    /// `IsBraveComponent`: `true`.
    pub fn is_brave_component(&self) -> bool {
        true
    }
}

/// مدخلات مسجّل نموذج كما يقرأها الأصل الآن من الـfeatures
/// والـprefs والحالة — حسابها عند الربط/الاختبار من الدوال
/// المترجمة نفسها.
pub fn speech_registrar_inputs(
    k_brave_on_device_speech_recognition_enabled: bool,
    k_brave_on_device_speech_multilingual_enabled: bool,
    local_state: Option<&dyn PrefService>,
    state: &OnDeviceSpeechModelsState,
    model: OnDeviceSpeechModel,
) -> SpeechRegistrarInputs {
    SpeechRegistrarInputs {
        should_install: should_install_on_device_speech_model(
            k_brave_on_device_speech_recognition_enabled,
            k_brave_on_device_speech_multilingual_enabled,
            local_state,
            model,
        ),
        enabled_model: get_enabled_on_device_speech_model(local_state),
        is_model_installed: state.is_model_installed(model),
    }
}

/// `ManageOnDeviceSpeechModelsComponentRegistration`: يُنادى مرة
/// أثناء تسجيل المكونات عند بدء التشغيل. يقيم مسجّلًا لكل نموذج
/// يتبع من عندها المفتاح الرئيسي `kBraveLocalAIEnabled` و
/// `kBraveOnDeviceSpeechRecognition` والنموذج الذي فعّله
/// المستخدم (`prefs::kOnDeviceSpeechModel`) بقية الجلسة؛ مسجّل
/// متعدد اللغات يتبع أيضًا `kBraveOnDeviceSpeechMultilingual`.
/// كلٌّ يسجل نموذجه فقط بينما ذلك النموذج مفعّل، وإلا يعيده عن
/// القرص ويلغي تنزيله الجاري. إطفاء المفتاح أو
/// `kBraveOnDeviceSpeechRecognition` يمسح أيضًا النموذج المفعّل؛
/// `kBraveOnDeviceSpeechMultilingual` مطفأة تمسحه فقط حين هو
/// النموذج متعدد اللغات. (الأخيران يقعان عبر
/// `ShouldInstallOnDeviceSpeechModel` في `Sync`.)
///
/// Brave Origin يدير المفتاح ويتحقق من الشراء غير متزامنًا،
/// فقيمته قد تهبط بعد تسجيل المكونات، ولهذا يُتبع المفتاح بدل
/// قراءته مرة. `local_state` مطلوب. `cus` قد يكون فارغًا فيترك
/// المسجّل بلا شيء يسجل ضده وكل طلب مرفوضًا. نداء هذا ثانية بلا
/// `ShutdownOnDeviceSpeechModelsComponentRegistration` أولًا
/// يفشل بـCHECK.
pub fn manage_on_device_speech_models_component_registration(
    registrar: &mut OnDeviceSpeechModelsComponentRegistrar,
    cus_present: bool,
    local_state_present: bool,
    english_inputs: SpeechRegistrarInputs,
    multilingual_inputs: SpeechRegistrarInputs,
) -> Vec<SpeechRegistrarAction> {
    registrar.start(
        cus_present,
        local_state_present,
        english_inputs,
        multilingual_inputs,
    )
}

/// `ShutdownOnDeviceSpeechModelsComponentRegistration`: يسقط
/// المراجع التي أخذها
/// `ManageOnDeviceSpeechModelsComponentRegistration`؛ يجب أن يعمل
/// قبل تدمير `cus` و`local_state`.
pub fn shutdown_on_device_speech_models_component_registration(
    registrar: &mut OnDeviceSpeechModelsComponentRegistrar,
    english_is_installed: bool,
    multilingual_is_installed: bool,
) -> Vec<SpeechRegistrarAction> {
    registrar.shutdown(english_is_installed, multilingual_is_installed)
}

/// `MaybeRegisterOnDeviceSpeechModelsComponent`: يسجل مكوّن
/// `model`، ناشرًا نسخة على القرص أصلًا وطالبًا من المحدّث تنزيل
/// ما ليس كذلك. آمن للنداء المتكرر. الـcallback يعمل مرة، غير
/// متزامن، بهل انتهى `model` مثبّتًا، حتى حين لا شيء مسجلًا، وهو
/// الحال بينما الـfeature أو المفتاح الرئيسي مطفأ، أو
/// `kBraveOnDeviceSpeechMultilingual` مطفأة للنموذج متعدد
/// اللغات، أو `model` غير مفعّل، أو قبل عمل
/// `ManageOnDeviceSpeechModelsComponentRegistration`.
pub fn maybe_register_on_device_speech_models_component(
    registrar: &mut OnDeviceSpeechModelsComponentRegistrar,
    model: OnDeviceSpeechModel,
    inputs: SpeechRegistrarInputs,
) -> Vec<SpeechRegistrarAction> {
    registrar.register(model, inputs)
}

/// مسح pref النموذج المفعّل كما يفعله فعل
/// [`SpeechRegistrarAction::ClearEnabledModelPref`] عند الربط.
pub fn clear_enabled_model_pref(local_state: &mut dyn PrefService) {
    local_state.clear_pref(pref_names::ON_DEVICE_SPEECH_MODEL);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::on_device_speech_models_state::get_model_dir_name;
    use crate::pref_names::test_support::TestingPrefServiceSimple;
    use crate::utils::enable_on_device_speech_model;
    use std::collections::{HashMap, HashSet, VecDeque};

    const K_ENGLISH: OnDeviceSpeechModel = OnDeviceSpeechModel::K_ENGLISH;
    const K_MULTILINGUAL: OnDeviceSpeechModel = OnDeviceSpeechModel::K_MULTILINGUAL;

    fn component_id_of(model: OnDeviceSpeechModel) -> &'static str {
        if model == K_ENGLISH {
            ON_DEVICE_SPEECH_ENGLISH_MODEL_COMPONENT_ID
        } else {
            ON_DEVICE_SPEECH_MULTILINGUAL_MODEL_COMPONENT_ID
        }
    }

    fn install_dir_of(model: OnDeviceSpeechModel) -> PathBuf {
        // DIR_COMPONENT_USER حد ربط؛ هنا `/components`.
        PathBuf::from("/components").join(
            OnDeviceSpeechModelsComponentInstallerPolicy::new(model).get_relative_install_dir(),
        )
    }

    /// جواب `EnsureInstalled` عند الربط في الاختبار.
    #[derive(Clone, Copy)]
    enum EnsureBehavior {
        /// لا جواب (mock الأصل يكتفي بالإشارة).
        DoNothing,
        /// جواب خطأ فورًا.
        Error(Error),
        /// النموذج يهبط (`ComponentReady` ينشره) ثم جواب خطأ.
        InstallThenError(Error),
    }

    /// انعكاس `OnDeviceSpeechModelsComponentInstallerTestBase`:
    /// الـfeatureتان مفعّلتان، prefs الحالة المحلية مسجلة، نموذج
    /// الاختبار مفعّل. تنفيذ الأفعال يحاكي mocks الأصل بعدّادات
    /// لكل مكوّن/نموذج، وهبوط التسجيل حدث صريح كما اكتماله غير
    /// المتزامن هناك، وتغير pref مراقب يشغّل `Sync` النموذجين
    /// بترتيب بدئهما. جواب الطلبات يصل هنا متزامنًا؛ نشره من مهمة
    /// حد ربط (رأس الملف) فلا يُفحص «غير جاهز بعد» كما في الأصل.
    struct OnDeviceSpeechModelsComponentInstallerTestBase {
        model: OnDeviceSpeechModel,
        registrar: OnDeviceSpeechModelsComponentRegistrar,
        state: OnDeviceSpeechModelsState,
        local_state: TestingPrefServiceSimple,
        k_brave_on_device_speech_recognition_enabled: bool,
        k_brave_on_device_speech_multilingual_enabled: bool,
        component_update_disabled: bool,
        install_dir: PathBuf,
        directory_exists: bool,
        register_count: HashMap<i32, usize>,
        ensure_count: HashMap<&'static str, usize>,
        unregister_count: HashMap<&'static str, usize>,
        cancel_count: usize,
        uninstall_count: HashMap<i32, usize>,
        observe_count: usize,
        answers: Vec<bool>,
        installer_ids: HashMap<i32, Vec<u64>>,
        unregister_results: HashMap<&'static str, VecDeque<bool>>,
        registrations_in_flight: HashSet<i32>,
        auto_land_registration: bool,
        ensure_behavior: EnsureBehavior,
    }

    impl OnDeviceSpeechModelsComponentInstallerTestBase {
        fn new(model: OnDeviceSpeechModel) -> Self {
            let mut local_state = TestingPrefServiceSimple::new();
            pref_names::register_local_state_prefs(local_state.registry());
            enable_on_device_speech_model(&mut local_state, model);
            Self {
                model,
                registrar: OnDeviceSpeechModelsComponentRegistrar::new(),
                state: OnDeviceSpeechModelsState::new(),
                local_state,
                k_brave_on_device_speech_recognition_enabled: true,
                k_brave_on_device_speech_multilingual_enabled: true,
                component_update_disabled: false,
                install_dir: install_dir_of(model),
                directory_exists: false,
                register_count: HashMap::new(),
                ensure_count: HashMap::new(),
                unregister_count: HashMap::new(),
                cancel_count: 0,
                uninstall_count: HashMap::new(),
                observe_count: 0,
                answers: Vec::new(),
                installer_ids: HashMap::new(),
                unregister_results: HashMap::new(),
                registrations_in_flight: HashSet::new(),
                auto_land_registration: true,
                ensure_behavior: EnsureBehavior::DoNothing,
            }
        }

        fn other_model(&self) -> OnDeviceSpeechModel {
            if self.model == K_ENGLISH {
                K_MULTILINGUAL
            } else {
                K_ENGLISH
            }
        }

        fn component_id(&self) -> &'static str {
            component_id_of(self.model)
        }

        fn inputs(&self, model: OnDeviceSpeechModel) -> SpeechRegistrarInputs {
            speech_registrar_inputs(
                self.k_brave_on_device_speech_recognition_enabled,
                self.k_brave_on_device_speech_multilingual_enabled,
                Some(&self.local_state),
                &self.state,
                model,
            )
        }

        fn count(map: &HashMap<i32, usize>, model: OnDeviceSpeechModel) -> usize {
            map.get(&model.underlying()).copied().unwrap_or(0)
        }

        fn register_count_of(&self, model: OnDeviceSpeechModel) -> usize {
            Self::count(&self.register_count, model)
        }

        fn ensure_count_of(&self, component_id: &str) -> usize {
            self.ensure_count.get(component_id).copied().unwrap_or(0)
        }

        fn unregister_count_of(&self, component_id: &str) -> usize {
            self.unregister_count
                .get(component_id)
                .copied()
                .unwrap_or(0)
        }

        fn exec(&mut self, actions: Vec<SpeechRegistrarAction>) {
            let mut queue: VecDeque<SpeechRegistrarAction> = actions.into();
            while let Some(action) = queue.pop_front() {
                match action {
                    SpeechRegistrarAction::RegisterComponent {
                        model,
                        installer_id,
                    } => {
                        *self.register_count.entry(model.underlying()).or_default() += 1;
                        self.installer_ids
                            .entry(model.underlying())
                            .or_default()
                            .push(installer_id);
                        self.registrations_in_flight.insert(model.underlying());
                    }
                    SpeechRegistrarAction::EnsureInstalled { component_id } => {
                        *self.ensure_count.entry(component_id).or_default() += 1;
                        let model = if component_id == component_id_of(K_ENGLISH) {
                            K_ENGLISH
                        } else {
                            K_MULTILINGUAL
                        };
                        match self.ensure_behavior {
                            EnsureBehavior::DoNothing => {}
                            EnsureBehavior::Error(error) => {
                                let installed = self.state.is_model_installed(model);
                                queue.extend(
                                    self.registrar.on_ensure_installed(model, error, installed),
                                );
                            }
                            EnsureBehavior::InstallThenError(error) => {
                                let dir = install_dir_of(model);
                                self.state.set_install_dir(model, &dir);
                                queue
                                    .extend(self.registrar.on_ensure_installed(model, error, true));
                            }
                        }
                    }
                    SpeechRegistrarAction::ObserveComponentUpdateService { .. } => {
                        self.observe_count += 1;
                    }
                    SpeechRegistrarAction::StopObservingComponentUpdateService { .. } => {}
                    SpeechRegistrarAction::UnregisterComponent {
                        model,
                        component_id,
                    } => {
                        *self.unregister_count.entry(component_id).or_default() += 1;
                        let was_registered = self
                            .unregister_results
                            .get_mut(component_id)
                            .and_then(VecDeque::pop_front)
                            .unwrap_or(false);
                        queue.extend(self.registrar.on_unregistered(model, was_registered));
                    }
                    SpeechRegistrarAction::CancelComponentUpdate { mode, .. } => {
                        assert_eq!(CancelMode::KDeletePartialDownload, mode);
                        self.cancel_count += 1;
                    }
                    SpeechRegistrarAction::ClearInstallDir { model } => {
                        self.state.set_install_dir(model, Path::new(""));
                    }
                    SpeechRegistrarAction::UninstallComponent { model, .. } => {
                        *self.uninstall_count.entry(model.underlying()).or_default() += 1;
                        if model == self.model {
                            self.directory_exists = false;
                        }
                    }
                    SpeechRegistrarAction::ClearEnabledModelPref => {
                        clear_enabled_model_pref(&mut self.local_state);
                        // إشعار الـpref يشغّل Sync النموذجين متداخلًا
                        // قبل استكمال الخارجي، بترتيب بدئهما.
                        let mut nested = Vec::new();
                        for model in [K_ENGLISH, K_MULTILINGUAL] {
                            let inputs = self.inputs(model);
                            nested.extend(self.registrar.sync(model, inputs));
                        }
                        nested.extend(queue);
                        queue = nested.into();
                    }
                    SpeechRegistrarAction::AnswerPendingRequests {
                        answered, success, ..
                    } => {
                        for callback in answered {
                            if callback == PendingCallback::Request {
                                self.answers.push(success);
                            }
                        }
                    }
                }
            }
            if self.auto_land_registration {
                for model in [K_ENGLISH, K_MULTILINGUAL] {
                    if self.registrations_in_flight.contains(&model.underlying()) {
                        self.land_registration(model);
                    }
                }
            }
        }

        fn land_registration(&mut self, model: OnDeviceSpeechModel) {
            self.registrations_in_flight.remove(&model.underlying());
            let inputs = self.inputs(model);
            let actions =
                self.registrar
                    .on_registered(model, inputs, self.component_update_disabled);
            self.exec(actions);
        }

        fn manage(&mut self, cus_present: bool) {
            let english_inputs = self.inputs(K_ENGLISH);
            let multilingual_inputs = self.inputs(K_MULTILINGUAL);
            let actions = manage_on_device_speech_models_component_registration(
                &mut self.registrar,
                cus_present,
                true,
                english_inputs,
                multilingual_inputs,
            );
            self.exec(actions);
        }

        fn shutdown(&mut self) {
            let actions = shutdown_on_device_speech_models_component_registration(
                &mut self.registrar,
                self.state.is_model_installed(K_ENGLISH),
                self.state.is_model_installed(K_MULTILINGUAL),
            );
            self.exec(actions);
        }

        fn sync_both(&mut self) {
            for model in [K_ENGLISH, K_MULTILINGUAL] {
                let inputs = self.inputs(model);
                let actions = self.registrar.sync(model, inputs);
                self.exec(actions);
            }
        }

        fn set_master_switch(&mut self, enabled: bool) {
            self.local_state
                .set_boolean(pref_names::BRAVE_LOCAL_AI_ENABLED, enabled);
            self.sync_both();
        }

        fn enable_model(&mut self, model: OnDeviceSpeechModel) {
            enable_on_device_speech_model(&mut self.local_state, model);
            self.sync_both();
        }

        fn disable_model(&mut self) {
            self.local_state
                .clear_pref(pref_names::ON_DEVICE_SPEECH_MODEL);
            self.sync_both();
        }

        fn maybe_register(&mut self, model: OnDeviceSpeechModel) {
            let inputs = self.inputs(model);
            let actions = maybe_register_on_device_speech_models_component(
                &mut self.registrar,
                model,
                inputs,
            );
            self.exec(actions);
        }

        fn is_enabled(&self, model: OnDeviceSpeechModel) -> bool {
            get_enabled_on_device_speech_model(Some(&self.local_state)) == Some(model)
        }

        fn reset_counters(&mut self) {
            self.register_count.clear();
            self.ensure_count.clear();
            self.unregister_count.clear();
            self.cancel_count = 0;
            self.observe_count = 0;
        }

        fn start_with_a_download_running(&mut self, _requests: usize) {
            self.ensure_behavior = EnsureBehavior::Error(Error::UpdateInProgress);
            self.manage(true);
            assert_eq!(1, self.ensure_count_of(self.component_id()));
        }

        fn send_event(&mut self, state: ComponentState, id: &str) {
            let installed = self.state.is_model_installed(self.model);
            let actions = self.registrar.on_event(self.model, id, state, installed);
            self.exec(actions);
        }

        fn expect_no_registration_and_deleted_copy(&mut self) {
            self.directory_exists = true;
            let dir = self.install_dir.clone();
            self.state.set_install_dir(self.model, &dir);
            assert!(self.state.is_model_installed(self.model));

            self.manage(true);
            assert_eq!(0, self.register_count_of(K_ENGLISH));
            assert_eq!(0, self.register_count_of(K_MULTILINGUAL));
            assert_eq!(0, self.ensure_count_of(self.component_id()));
            assert_eq!(1, self.unregister_count_of(self.component_id()));
            assert!(!self.state.is_model_installed(self.model));
            assert!(!self.is_enabled(self.model));
            assert!(!self.directory_exists);
        }

        fn start_with_the_model_installed(&mut self) {
            self.manage(true);
            assert_eq!(1, self.register_count_of(self.model));
            assert_eq!(1, self.ensure_count_of(self.component_id()));
            let dir = self.install_dir.clone();
            self.state.set_install_dir(self.model, &dir);
        }

        fn expect_component_ready_refused(&mut self) {
            let policy = OnDeviceSpeechModelsComponentInstallerPolicy::new(self.model);
            let dir = self.install_dir.clone();
            policy.component_ready(
                self.k_brave_on_device_speech_recognition_enabled,
                self.k_brave_on_device_speech_multilingual_enabled,
                Some(&self.local_state),
                &mut self.state,
                &dir,
            );
            assert!(!self.state.is_model_installed(self.model));
        }

        fn expect_maybe_register_refused(&mut self) {
            self.manage(true);
            assert_eq!(0, self.register_count_of(K_ENGLISH));
            assert_eq!(0, self.register_count_of(K_MULTILINGUAL));
            assert_eq!(0, self.ensure_count_of(self.component_id()));
            assert_eq!(1, self.unregister_count_of(self.component_id()));

            let dir = self.install_dir.clone();
            self.state.set_install_dir(self.model, &dir);
            assert!(self.state.is_model_installed(self.model));

            self.maybe_register(self.model);
            assert_eq!(vec![false], self.answers);
            assert!(self.state.is_model_installed(self.model));
        }

        fn expect_registration_abandoned_after(&mut self, disable: impl FnOnce(&mut Self)) {
            self.directory_exists = true;
            self.auto_land_registration = false;
            self.manage(true);
            self.maybe_register(self.model);
            disable(self);
            self.land_registration(self.model);

            assert_eq!(1, self.register_count_of(self.model));
            assert_eq!(0, self.ensure_count_of(self.component_id()));
            // مرتين: من التعطيل، ومن التسجيل المتروك.
            assert_eq!(2, self.unregister_count_of(self.component_id()));
            assert_eq!(vec![false], self.answers);
            assert!(!self.directory_exists);
        }
    }

    /// كل اختبار مُعامَل في الأصل يعمل على النموذجين.
    fn for_each_model(test: impl Fn(&mut OnDeviceSpeechModelsComponentInstallerTestBase)) {
        for model in [K_ENGLISH, K_MULTILINGUAL] {
            let mut harness = OnDeviceSpeechModelsComponentInstallerTestBase::new(model);
            test(&mut harness);
        }
    }

    /// `VerifyInstallation`: مكوّن لا يصير تثبيتًا صالحًا إلا
    /// ومجلد النموذج الفرعي موجود؛ التحقق من المجلد لا قائمة
    /// الملفات مقصود، فالقائمة تتغير مع كل نموذج وبائتة منها
    /// كانت ستفشل صامتة ك«النموذج لا يثبّت أبدًا».
    #[test]
    fn verify_installation() {
        for_each_model(|test| {
            let policy = OnDeviceSpeechModelsComponentInstallerPolicy::new(test.model);
            let dir = std::env::temp_dir().join(format!(
                "onyx-rust-local-ai-installer-test-{}-{}",
                std::process::id(),
                test.model.underlying()
            ));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).expect("create install dir");

            // مكوّن سيئ التغليف يجب ألا يبلغ كمثبّت.
            assert!(!policy.verify_installation(&dir));

            std::fs::create_dir_all(dir.join(get_model_dir_name(test.model)))
                .expect("create model dir");
            assert!(policy.verify_installation(&dir));

            let _ = std::fs::remove_dir_all(&dir);
        });
    }

    /// `ComponentReady`.
    #[test]
    fn component_ready() {
        for_each_model(|test| {
            let policy = OnDeviceSpeechModelsComponentInstallerPolicy::new(test.model);
            let dir = test.install_dir.clone();
            policy.component_ready(
                test.k_brave_on_device_speech_recognition_enabled,
                test.k_brave_on_device_speech_multilingual_enabled,
                Some(&test.local_state),
                &mut test.state,
                &dir,
            );
            assert_eq!(test.install_dir, test.state.get_install_dir(test.model));
            assert_eq!(
                test.install_dir.join(get_model_dir_name(test.model)),
                test.state.get_model_dir(test.model)
            );
            assert!(!test.state.is_model_installed(test.other_model()));
        });
    }

    /// `ComponentReady_EmptyDirDoesNotRemove`.
    #[test]
    fn component_ready_empty_dir_does_not_remove() {
        for_each_model(|test| {
            let dir = test.install_dir.clone();
            test.state.set_install_dir(test.model, &dir);
            assert!(test.state.is_model_installed(test.model));

            let policy = OnDeviceSpeechModelsComponentInstallerPolicy::new(test.model);
            policy.component_ready(
                test.k_brave_on_device_speech_recognition_enabled,
                test.k_brave_on_device_speech_multilingual_enabled,
                Some(&test.local_state),
                &mut test.state,
                Path::new(""),
            );

            assert_eq!(test.install_dir, test.state.get_install_dir(test.model));
            assert!(test.state.is_model_installed(test.model));
        });
    }

    /// `ComponentReady_NoInstallWhenFeatureDisabled`.
    #[test]
    fn component_ready_no_install_when_feature_disabled() {
        for_each_model(|test| {
            test.k_brave_on_device_speech_recognition_enabled = false;
            test.expect_component_ready_refused();
        });
    }

    /// `ComponentReady_NoInstallWhenLocalAIDisabled`.
    #[test]
    fn component_ready_no_install_when_local_ai_disabled() {
        for_each_model(|test| {
            test.local_state
                .set_boolean(pref_names::BRAVE_LOCAL_AI_ENABLED, false);
            test.expect_component_ready_refused();
        });
    }

    /// `ComponentReady_NoInstallWhenNotEnabled`.
    #[test]
    fn component_ready_no_install_when_not_enabled() {
        for_each_model(|test| {
            test.local_state
                .clear_pref(pref_names::ON_DEVICE_SPEECH_MODEL);
            test.expect_component_ready_refused();
        });
    }

    /// `ManageOnDeviceSpeechModelsComponentRegistration_Registers`.
    #[test]
    fn manage_registers() {
        for_each_model(|test| {
            test.manage(true);
            assert_eq!(1, test.register_count_of(test.model));
            assert_eq!(1, test.ensure_count_of(test.component_id()));
        });
    }

    /// `..._RemovesWhenNotEnabled`.
    #[test]
    fn manage_removes_when_not_enabled() {
        for_each_model(|test| {
            test.local_state
                .clear_pref(pref_names::ON_DEVICE_SPEECH_MODEL);
            test.expect_no_registration_and_deleted_copy();
        });
    }

    /// `..._RemovesWhenFeatureDisabled`.
    #[test]
    fn manage_removes_when_feature_disabled() {
        for_each_model(|test| {
            test.k_brave_on_device_speech_recognition_enabled = false;
            test.expect_no_registration_and_deleted_copy();
        });
    }

    /// `..._RemovesWhenLocalAIDisabled`.
    #[test]
    fn manage_removes_when_local_ai_disabled() {
        for_each_model(|test| {
            test.local_state
                .set_boolean(pref_names::BRAVE_LOCAL_AI_ENABLED, false);
            test.expect_no_registration_and_deleted_copy();
        });
    }

    /// `..._RemovesEvenWhenComponentUpdateDisabled`.
    #[test]
    fn manage_removes_even_when_component_update_disabled() {
        for_each_model(|test| {
            test.k_brave_on_device_speech_recognition_enabled = false;
            test.component_update_disabled = true;
            test.expect_no_registration_and_deleted_copy();
        });
    }

    /// `..._RemovesWhenLocalAIPrefChanges`.
    #[test]
    fn manage_removes_when_local_ai_pref_changes() {
        for_each_model(|test| {
            // ينتظر وصول التسجيل للخدمة، فهذه الحالة المستقرة لا
            // الجارية التي يغطيها اختبار التبديل أثناء الانتظار.
            test.start_with_the_model_installed();

            // المكوّن كان مسجلًا، فخدمة التحديث تملك إزالة
            // الملفات عبر إلغاء تثبيت ComponentInstaller؛ كل ما
            // نفعله إيقاف إبلاغ النموذج كمثبّت. مسح الطلب جزء من
            // التغير نفسه فلا إلغاء تسجيل ثانٍ.
            test.unregister_results
                .entry(test.component_id())
                .or_default()
                .push_back(true);
            test.set_master_switch(false);

            assert_eq!(1, test.unregister_count_of(test.component_id()));
            assert!(!test.state.is_model_installed(test.model));
            assert!(!test.is_enabled(test.model));

            // الإيقاف يسقط المراجع التي تحملها المسجّلات، وهو ما
            // يمنع تدليها عند تفكيك عملية المتصفح؛ المفتاح لا
            // يُتبع بعدها.
            test.reset_counters();
            test.shutdown();
            let dir = test.install_dir.clone();
            test.state.set_install_dir(test.model, &dir);
            test.local_state
                .set_boolean(pref_names::BRAVE_LOCAL_AI_ENABLED, true);
            test.local_state
                .set_boolean(pref_names::BRAVE_LOCAL_AI_ENABLED, false);
            assert!(test.state.is_model_installed(test.model));
        });
    }

    /// `..._RegistersWhenModelEnabledAfterLocalAIPrefTurnsOn`.
    #[test]
    fn manage_registers_when_model_enabled_after_local_ai_pref_turns_on() {
        for_each_model(|test| {
            test.directory_exists = true;
            test.local_state
                .set_boolean(pref_names::BRAVE_LOCAL_AI_ENABLED, false);

            // المفتاح مطفأ عند البدء: النسخة تذهب والنموذج غير مفعّل.
            test.manage(true);
            assert_eq!(0, test.register_count_of(test.model));
            assert_eq!(0, test.ensure_count_of(test.component_id()));
            assert!(!test.directory_exists);
            assert!(!test.is_enabled(test.model));

            // النموذج قد يُفعَّل والمفتاح مطفأ، كجواب يصل متأخرًا.
            // المسجّل يراقب الـpref فيمسحه ثانية قبل رجوع الضبط؛
            // لو بقي صحيحًا كان تشغيل المفتاح لاحقًا ينزّل النموذج
            // بلا سؤال ثانية.
            test.enable_model(test.model);
            assert!(!test.is_enabled(test.model));

            // تشغيل المفتاح يسأل من جديد بدل التنزيل. Sync يقرر
            // فورًا، ويلغي التسجيل أو يسجل، لا كليهما.
            let unregisters_before = test.unregister_count_of(test.component_id());
            test.set_master_switch(true);
            assert_eq!(
                unregisters_before + 1,
                test.unregister_count_of(test.component_id())
            );
            test.reset_counters();

            // تفعيل النموذج يسجله ويطلب التنزيل.
            test.enable_model(test.model);
            assert_eq!(1, test.register_count_of(test.model));
            assert_eq!(1, test.ensure_count_of(test.component_id()));

            // تعطيله يعيده ثانية، كما إطفاء المفتاح.
            let dir = test.install_dir.clone();
            test.state.set_install_dir(test.model, &dir);
            assert!(test.state.is_model_installed(test.model));
            test.unregister_results
                .entry(test.component_id())
                .or_default()
                .push_back(true);
            test.disable_model();
            assert!(!test.state.is_model_installed(test.model));
        });
    }

    /// `..._TogglingWhileRegistrationPending`.
    #[test]
    fn manage_toggling_while_registration_pending() {
        for_each_model(|test| {
            test.directory_exists = true;
            test.auto_land_registration = false;
            // لا شيء مسجل طوال التبديل، لأن التسجيل يصل الخدمة
            // فقط حين يقرأ ComponentInstaller الـmanifest.
            test.manage(true);
            test.set_master_switch(false);
            test.set_master_switch(true);
            test.enable_model(test.model);
            test.land_registration(test.model);
            assert_eq!(1, test.register_count_of(test.model));
            assert_eq!(1, test.ensure_count_of(test.component_id()));
            assert!(test.directory_exists);

            // إطفاء المفتاح يزيل الملفات على task runner المثبّت
            // نفسه، الذي كان تسجيل ثانٍ سيصطف أمامه؛ فرؤيتها تذهب
            // هي ما يجعل توقع RegisterComponent الواحد برهانًا أن
            // لا تسجيل ثانيًا بدأ، لا أن لا واحدًا هبط بعد.
            test.set_master_switch(false);
            assert!(!test.directory_exists);
        });
    }

    /// `..._ReusesInstaller`.
    #[test]
    fn manage_reuses_installer() {
        for_each_model(|test| {
            test.manage(true);
            assert_eq!(
                1,
                test.installer_ids
                    .get(&test.model.underlying())
                    .map_or(0, Vec::len)
            );

            test.unregister_results
                .entry(test.component_id())
                .or_default()
                .push_back(true);
            test.set_master_switch(false);
            test.set_master_switch(true);
            test.enable_model(test.model);

            let ids = test
                .installer_ids
                .get(&test.model.underlying())
                .expect("installer ids");
            assert_eq!(2, ids.len());
            assert_eq!(ids[0], ids[1]);
        });
    }

    /// `MaybeRegister..._NoRegisterWhenFeatureDisabled`.
    #[test]
    fn maybe_register_no_register_when_feature_disabled() {
        for_each_model(|test| {
            test.k_brave_on_device_speech_recognition_enabled = false;
            test.expect_maybe_register_refused();
        });
    }

    /// `MaybeRegister..._NoRegisterWhenLocalAIDisabled`.
    #[test]
    fn maybe_register_no_register_when_local_ai_disabled() {
        for_each_model(|test| {
            test.local_state
                .set_boolean(pref_names::BRAVE_LOCAL_AI_ENABLED, false);
            test.expect_maybe_register_refused();
        });
    }

    /// `MaybeRegister..._NoRegisterWhenNotEnabled`.
    #[test]
    fn maybe_register_no_register_when_not_enabled() {
        for_each_model(|test| {
            test.local_state
                .clear_pref(pref_names::ON_DEVICE_SPEECH_MODEL);
            test.expect_maybe_register_refused();
        });
    }

    /// `MaybeRegister..._NoRegisterBeforeStart`.
    #[test]
    fn maybe_register_no_register_before_start() {
        for_each_model(|test| {
            test.maybe_register(test.model);
            assert_eq!(0, test.register_count_of(test.model));
            assert_eq!(0, test.ensure_count_of(test.component_id()));
            assert_eq!(vec![false], test.answers);
        });
    }

    /// `MaybeRegister..._NoRegisterWhenNoUpdateService`.
    #[test]
    fn maybe_register_no_register_when_no_update_service() {
        for_each_model(|test| {
            test.manage(false);
            test.maybe_register(test.model);
            assert_eq!(0, test.register_count_of(test.model));
            assert_eq!(0, test.ensure_count_of(test.component_id()));
            assert_eq!(vec![false], test.answers);
        });
    }

    /// `MaybeRegister..._RegistersAndRequestsDownload`.
    #[test]
    fn maybe_register_registers_and_requests_download() {
        for_each_model(|test| {
            test.manage(true);
            assert_eq!(1, test.register_count_of(test.model));
            assert_eq!(1, test.ensure_count_of(test.component_id()));
            test.reset_counters();

            test.ensure_behavior = EnsureBehavior::InstallThenError(Error::None);
            test.maybe_register(test.model);
            assert_eq!(1, test.register_count_of(test.model));
            assert_eq!(1, test.ensure_count_of(test.component_id()));
            assert_eq!(vec![true], test.answers);
            assert!(test.state.is_model_installed(test.model));
        });
    }

    /// `MaybeRegister..._RequestsWaitingAreAnsweredTogether`:
    /// تسجيل واحد وتنزيل واحد للطلبين، لا واحد من كلٍّ لكل طلب:
    /// يضمان ما بدأته الإدارة أصلًا.
    #[test]
    fn maybe_register_requests_waiting_are_answered_together() {
        for_each_model(|test| {
            test.auto_land_registration = false;
            test.ensure_behavior = EnsureBehavior::InstallThenError(Error::None);
            test.manage(true);

            test.maybe_register(test.model);
            test.maybe_register(test.model);
            test.land_registration(test.model);

            assert_eq!(1, test.register_count_of(test.model));
            assert_eq!(1, test.ensure_count_of(test.component_id()));
            assert_eq!(vec![true, true], test.answers);
        });
    }

    /// `MaybeRegister..._RegistersWithoutDownloadWhenComponentUpdateDisabled`.
    #[test]
    fn maybe_register_registers_without_download_when_component_update_disabled() {
        for_each_model(|test| {
            test.component_update_disabled = true;
            test.manage(true);
            assert_eq!(1, test.register_count_of(test.model));
            assert_eq!(0, test.ensure_count_of(test.component_id()));
            // خدمة التحديث تُراقب لسماع كيف ذهب تنزيل، فطلب لا
            // تنزيل يترك لا شيء يُسمع.
            assert_eq!(0, test.observe_count);

            test.maybe_register(test.model);
            assert_eq!(vec![false], test.answers);
        });
    }

    /// `MaybeRegister..._UnregistersWhenSwitchedOffDuringRegistration`.
    #[test]
    fn maybe_register_unregisters_when_switched_off_during_registration() {
        for_each_model(|test| {
            test.expect_registration_abandoned_after(|test| {
                test.set_master_switch(false);
            });
        });
    }

    /// `MaybeRegister..._UnregistersWhenModelDisabledDuringRegistration`.
    #[test]
    fn maybe_register_unregisters_when_model_disabled_during_registration() {
        for_each_model(|test| {
            test.expect_registration_abandoned_after(|test| {
                test.disable_model();
            });
        });
    }

    /// `MaybeRegister..._TogglingWhileWaiting`.
    #[test]
    fn maybe_register_toggling_while_waiting() {
        for_each_model(|test| {
            test.auto_land_registration = false;
            test.ensure_behavior = EnsureBehavior::InstallThenError(Error::None);
            test.manage(true);

            test.maybe_register(test.model);
            test.set_master_switch(false);
            test.set_master_switch(true);
            test.enable_model(test.model);
            test.land_registration(test.model);

            assert_eq!(1, test.register_count_of(test.model));
            // مرة والمفتاح ينطفئ، ومرة ويشتغل قبل إعادة تفعيل
            // النموذج.
            assert_eq!(2, test.unregister_count_of(test.component_id()));
            assert_eq!(1, test.ensure_count_of(test.component_id()));
            assert_eq!(vec![true], test.answers);
            assert!(test.state.is_model_installed(test.model));
        });
    }

    /// `MaybeRegister..._ShutdownDuringRegistration`.
    #[test]
    fn maybe_register_shutdown_during_registration() {
        for_each_model(|test| {
            let dir = test.install_dir.clone();
            test.state.set_install_dir(test.model, &dir);
            assert!(test.state.is_model_installed(test.model));

            test.auto_land_registration = false;
            test.manage(true);
            test.maybe_register(test.model);
            test.shutdown();

            assert_eq!(vec![true], test.answers);
            // التسجيل ما زال يهبط، على المثبّت الذي تركه الإيقاف.
            test.land_registration(test.model);
            assert_eq!(1, test.register_count_of(test.model));
            assert_eq!(0, test.unregister_count_of(test.component_id()));
            assert_eq!(0, test.ensure_count_of(test.component_id()));
            assert!(test.state.is_model_installed(test.model));
        });
    }

    /// `TerminalStateSettlesARequestWaitingOnTheUpdate`: طلب لكل
    /// حالة طرفية، كلٌّ متوقف على تنزيله.
    #[test]
    fn terminal_state_settles_a_request_waiting_on_the_update() {
        for_each_model(|test| {
            test.start_with_a_download_running(3);

            let mut downloads = 1;
            for update_state in [
                ComponentState::KUpdateError,
                ComponentState::KUpdated,
                ComponentState::KUpToDate,
            ] {
                test.maybe_register(test.model);
                downloads += 1;
                assert_eq!(downloads, test.ensure_count_of(test.component_id()));

                // مكوّن آخر يبلغ حالة طرفية، والنموذج الآخر أيضًا،
                // ليس لنا تسويته، ونموذجنا ليس هناك بعد وهو في
                // طريقه. التسوية توقف مراقبة خدمة التحديث قبل
                // جواب أي شيء، فبقاء المراقبة هو ما يقول إن لا
                // واحدًا منها سوّى الطلب.
                test.send_event(
                    ComponentState::KUpdateError,
                    "abcdefghijklmnopabcdefghijklmnop",
                );
                test.send_event(
                    ComponentState::KUpdateError,
                    component_id_of(test.other_model()),
                );
                test.send_event(ComponentState::KDownloading, test.component_id());
                assert!(test.registrar.is_observing(test.model));

                test.send_event(update_state, test.component_id());
                assert_eq!(Some(&false), test.answers.last());
            }
        });
    }

    /// `TerminalStateSettlesARequestWithTheModelThatArrived`.
    #[test]
    fn terminal_state_settles_a_request_with_the_model_that_arrived() {
        for_each_model(|test| {
            test.start_with_a_download_running(1);

            test.maybe_register(test.model);
            assert_eq!(2, test.ensure_count_of(test.component_id()));

            // ما ينشره ComponentReady حين يهبط التنزيل، الذي تبلغ
            // خدمة التحديث انتهاءه بعده مباشرة.
            let dir = test.install_dir.clone();
            test.state.set_install_dir(test.model, &dir);
            test.send_event(ComponentState::KUpdated, test.component_id());

            assert_eq!(vec![true], test.answers);
        });
    }

    /// `SwitchingOffCancelsADownloadAndSettlesItsRequest`.
    #[test]
    fn switching_off_cancels_a_download_and_settles_its_request() {
        for_each_model(|test| {
            // المكوّن كان مسجلًا، فخدمة التحديث تملك إزالة
            // الملفات وهذا الاختبار لا يلمس القرص أبدًا.
            test.unregister_results
                .entry(test.component_id())
                .or_default()
                .push_back(true);
            test.start_with_a_download_running(1);

            test.maybe_register(test.model);
            assert_eq!(2, test.ensure_count_of(test.component_id()));
            assert!(test.registrar.is_observing(test.model));

            test.set_master_switch(false);

            assert_eq!(1, test.cancel_count);
            assert_eq!(vec![false], test.answers);
            assert!(!test.registrar.is_observing(test.model));
        });
    }

    /// `ShutdownSettlesARequestWaitingOnADownload`.
    #[test]
    fn shutdown_settles_a_request_waiting_on_a_download() {
        for_each_model(|test| {
            test.start_with_a_download_running(1);

            test.maybe_register(test.model);
            assert_eq!(2, test.ensure_count_of(test.component_id()));
            assert!(test.registrar.is_observing(test.model));

            test.shutdown();

            assert_eq!(0, test.unregister_count_of(test.component_id()));
            assert_eq!(vec![false], test.answers);
            assert!(!test.registrar.is_observing(test.model));
        });
    }

    /// `DownloadFailureSettlesTheRequest`.
    #[test]
    fn download_failure_settles_the_request() {
        for_each_model(|test| {
            test.ensure_behavior = EnsureBehavior::Error(Error::UpdateCheckError);
            test.manage(true);
            assert_eq!(1, test.ensure_count_of(test.component_id()));

            test.maybe_register(test.model);

            assert_eq!(2, test.register_count_of(test.model));
            assert_eq!(2, test.ensure_count_of(test.component_id()));
            assert_eq!(vec![false], test.answers);
            assert!(!test.state.is_model_installed(test.model));
            // تُراقب فقط لطلب منتظر تنزيلًا، فلا شيء يبقى مراقبًا
            // حين لا منتظر.
            assert!(!test.registrar.is_observing(test.model));
        });
    }

    /// `ComponentIdMatchesKey`: معرف المكوّن مشتق من هاش مفتاحه
    /// (`crx_file::id_util::GenerateIdFromHash` حد ربط: أول 16
    /// بايت، كل nibble إلى 'a'+قيمته).
    #[test]
    fn component_id_matches_key() {
        for_each_model(|test| {
            let policy = OnDeviceSpeechModelsComponentInstallerPolicy::new(test.model);
            let mut hash = Vec::new();
            policy.get_hash(&mut hash);
            assert_eq!(32, hash.len());
            let generated: String = hash[..16]
                .iter()
                .flat_map(|byte| [byte >> 4, byte & 0x0f])
                .map(|nibble| (b'a' + nibble) as char)
                .collect();
            assert_eq!(test.component_id(), generated);
        });
    }

    /// `EnablingTheOtherModelRegistersItInstead`.
    #[test]
    fn enabling_the_other_model_registers_it_instead() {
        for_each_model(|test| {
            test.start_with_the_model_installed();

            test.maybe_register(test.other_model());
            assert_eq!(vec![false], test.answers);

            test.unregister_results
                .entry(test.component_id())
                .or_default()
                .push_back(true);
            let other = test.other_model();
            test.enable_model(other);
            assert!(!test.state.is_model_installed(test.model));
            assert_eq!(1, test.register_count_of(other));
            assert_eq!(1, test.ensure_count_of(component_id_of(other)));
            assert!(!test.is_enabled(test.model));
        });
    }

    /// `MultilingualFeatureOffRemovesTheModel` (TEST_F خاص
    /// بمتعدد اللغات): يفحص أيضًا مسح الـpref.
    #[test]
    fn multilingual_feature_off_removes_the_model() {
        let mut test = OnDeviceSpeechModelsComponentInstallerTestBase::new(K_MULTILINGUAL);
        test.k_brave_on_device_speech_multilingual_enabled = false;
        test.expect_no_registration_and_deleted_copy();
        test.maybe_register(K_MULTILINGUAL);
        assert_eq!(vec![false], test.answers);
    }

    /// `MultilingualFeatureOffKeepsTheModel` (TEST_F خاص
    /// بالإنجليزي).
    #[test]
    fn multilingual_feature_off_keeps_the_model() {
        let mut test = OnDeviceSpeechModelsComponentInstallerTestBase::new(K_ENGLISH);
        test.k_brave_on_device_speech_multilingual_enabled = false;
        let dir = test.install_dir.clone();
        test.state.set_install_dir(K_ENGLISH, &dir);
        test.manage(true);

        assert_eq!(1, test.register_count_of(K_ENGLISH));
        assert_eq!(1, test.ensure_count_of(test.component_id()));
        assert!(test.state.is_model_installed(K_ENGLISH));
        assert!(test.is_enabled(K_ENGLISH));
    }

    /// لا اختبار أصلي لقيم السياسة الثابتة؛ كما في الأصل حرفيًا
    /// للنموذجين.
    #[test]
    fn policy_constants_match_original() {
        let english = OnDeviceSpeechModelsComponentInstallerPolicy::new(K_ENGLISH);
        assert!(!english.supports_group_policy_enabled_component_updates());
        assert!(!english.requires_network_encryption());
        assert_eq!(CrxInstallerResult::none(), english.on_custom_install());
        english.on_custom_uninstall();
        assert_eq!(
            PathBuf::from("BraveOnDeviceSpeechModels"),
            english.get_relative_install_dir()
        );
        assert_eq!("Brave On-Device Speech Models", english.get_name());
        assert!(english.get_installer_attributes().attributes.is_empty());
        assert!(english.is_brave_component());

        let multilingual = OnDeviceSpeechModelsComponentInstallerPolicy::new(K_MULTILINGUAL);
        assert_eq!(
            PathBuf::from("BraveOnDeviceSpeechMultilingualModels"),
            multilingual.get_relative_install_dir()
        );
        assert_eq!(
            "Brave On-Device Speech Multilingual Models",
            multilingual.get_name()
        );
        assert!(multilingual.is_brave_component());
    }

    /// بندا 19/20: `NOTREACHED()` في `GetComponentConfig` إيقاف
    /// فوري لقيمة مصبوبة لا نموذج لها.
    #[test]
    #[should_panic(expected = "NOTREACHED in local_ai::GetComponentConfig")]
    fn get_component_config_notreached_on_invalid_model() {
        let _ = get_component_config(OnDeviceSpeechModel(3));
    }

    /// بندا 19/20: `NOTREACHED()` في `GetRegistrar` إيقاف فوري
    /// لقيمة مصبوبة لا نموذج لها.
    #[test]
    #[should_panic(expected = "NOTREACHED in OnDeviceSpeechModelsComponentRegistrar::GetRegistrar")]
    fn get_registrar_notreached_on_invalid_model() {
        let mut registrar = OnDeviceSpeechModelsComponentRegistrar::new();
        let inputs = SpeechRegistrarInputs {
            should_install: false,
            enabled_model: None,
            is_model_installed: false,
        };
        let _ = registrar.register(OnDeviceSpeechModel(0), inputs);
    }

    /// بندا 19/20: النسخة const من `GetRegistrar` (عبر
    /// `is_observing`) نفس `NOTREACHED()` الأصلي الواحد.
    #[test]
    #[should_panic(expected = "NOTREACHED in OnDeviceSpeechModelsComponentRegistrar::GetRegistrar")]
    fn get_registrar_const_notreached_on_invalid_model() {
        let registrar = OnDeviceSpeechModelsComponentRegistrar::new();
        let _ = registrar.is_observing(OnDeviceSpeechModel(0));
    }

    /// بندا 19/20: `CHECK(pref_change_registrar_.IsEmpty() &&
    /// !cus_)` في `Start` إيقاف فوري لبدء ثانٍ بلا `Shutdown`
    /// (الهيدر: النداء ثانية بلا إيقاف أولًا يفشل بـCHECK).
    #[test]
    #[should_panic(expected = "CHECK(pref_change_registrar_.IsEmpty() && !cus_)")]
    fn start_checks_once_per_shutdown() {
        let mut test = OnDeviceSpeechModelsComponentInstallerTestBase::new(K_ENGLISH);
        test.manage(true);
        test.manage(true);
    }

    /// بندا 19/20: `CHECK(local_state)` في `Start` إيقاف فوري
    /// لغياب الحالة المحلية المطلوبة.
    #[test]
    #[should_panic(expected = "CHECK(local_state) in ModelComponentRegistrar::Start")]
    fn start_checks_local_state_present() {
        let mut registrar = ModelComponentRegistrar::new(K_ENGLISH);
        let inputs = SpeechRegistrarInputs {
            should_install: false,
            enabled_model: None,
            is_model_installed: false,
        };
        let _ = registrar.start(true, false, inputs);
    }
}
