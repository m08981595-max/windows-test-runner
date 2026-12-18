// Copyright (c) 2025 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! محدّث النماذج المحلية (EmbeddingGemma) — ترجمة حرفية إلى Rust
//! من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)، الملفات:
//! - `components/local_ai/core/local_models_updater.h`
//! - `components/local_ai/core/local_models_updater.cc`
//! - `components/local_ai/core/local_models_updater_unittest.cc`
//!   (اختباراته الـ21 منعكسة أسفل الملف بنفس البيانات والترتيب)
//!
//! المترجم: الثوابت والهاش، سياسة المثبّت بقراراتها، حالة المحدّث
//! ومراقبوها، وقرارات `LocalModelsComponentRegistrar` كآلة أحداث
//! ترجع أفعالًا مرتبة ([`LocalModelsRegistrarAction`]) بنفس فروع
//! الأصل وترتيبها، ودالتا إدارة التسجيل وتسجيل البروفايل حرفيًا
//! على حد `PrefService`.
//!
//! حدود صريحة (عيبا LOCALAI-05/06): `ComponentUpdateService`
//! و`ComponentInstaller` (قراءة manifest، task runner، حذف
//! الملفات فعليًا) و`BraveOnDemandUpdater::EnsureInstalled`
//! و`PrefChangeRegistrar` (إشعارات تغير الـprefs تستدعي `Sync`)
//! وSingletonات `GetInstance` ربط Chromium؛ الأفعال هنا هي ما
//! ينفذه ذلك الربط، ونتائج `UnregisterComponent` واكتمال
//! التسجيل أحداث تدخل الآلة كما في الأصل. قيمة
//! `history_embeddings::kHistoryEmbeddings` الحالية مدخل `bool`
//! (افتراضيتها `FEATURE_DISABLED_BY_DEFAULT` في
//! `components/history_embeddings/core/history_embeddings_features.cc`).
//! `base::FilePath` يقابله `PathBuf` والفارغ هو الفارغ.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use crate::on_device_speech_models_state::SequenceChecker;
use crate::pref_names::{self, PrefService, PrefValue};
use crate::update_client::{CrxInstallerResult, InstallerAttributes};

/// `kEmbeddingGemmaModelDir`.
pub const EMBEDDING_GEMMA_MODEL_DIR: &str = "embeddinggemma-300m";
/// `kEmbeddingGemmaLitertDir`: ملفات نموذج LiteRT في مجلد فرعي من
/// مجلد النموذج وتبقى هناك؛ المكوّن ما زال يشحن الملفات في
/// المستوى الأعلى لنسخ Brave الأقدم التي ما زالت تقرأها.
pub const EMBEDDING_GEMMA_LITERT_DIR: &str = "litert";

/// `kComponentInstallDir` في النطاق المجهول في الأصل.
const COMPONENT_INSTALL_DIR: &str = "BraveLocalAIModels";
/// `kComponentName` في النطاق المجهول في الأصل.
const COMPONENT_NAME: &str = "Brave Local AI Models Updater";
/// `kComponentId` في النطاق المجهول في الأصل.
const COMPONENT_ID: &str = "ejhejjmaoaohpghnblcdcjilndkangfe";
/// `kPublicKeySHA256` في النطاق المجهول في الأصل؛ طوله
/// `crypto::hash::kSha256Size` (32) بـ`static_assert` هناك.
const PUBLIC_KEY_SHA256: [u8; 32] = [
    0x49, 0x74, 0x99, 0xc0, 0xe0, 0xe7, 0xf6, 0x7d, 0x1b, 0x23, 0x29, 0x8b, 0xd3, 0xa0, 0xd6, 0x54,
    0xb6, 0xc3, 0x23, 0x87, 0x75, 0xec, 0x54, 0x78, 0x1d, 0x83, 0xf4, 0xc3, 0xeb, 0x6d, 0x70, 0xb6,
];

/// `ShouldInstallLocalModels` في النطاق المجهول: هل النموذج
/// ليكون على القرص — المفتاح الرئيسي مشغّل وبروفايل واحد على
/// الأقل شغّل Semantic history search. بلا `local_state` لا سجل
/// لاختيار أي بروفايل، فالنموذج لا يُثبّت.
fn should_install_local_models(local_state: Option<&dyn PrefService>) -> bool {
    local_state.is_some_and(|local_state| {
        local_state.get_boolean(pref_names::BRAVE_LOCAL_AI_ENABLED)
            && !local_state
                .get_list(pref_names::HISTORY_EMBEDDINGS_ENABLED_PROFILES)
                .is_empty()
    })
}

/// أفعال قرارات [`LocalModelsComponentRegistrar`] بترتيب تنفيذها
/// في الأصل؛ ينفذها ربط Chromium (رأس الملف).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LocalModelsRegistrarAction {
    /// `installer_->Register(cus_, OnRegistered)`: تسجيل المكوّن
    /// بالمثبّت المعاد استعماله (`installer_id` هوية المثبّت
    /// الواحد طوال الجلسة؛ اكتمال التسجيل حدث
    /// [`LocalModelsComponentRegistrar::on_registered`]).
    RegisterComponent {
        /// هوية `ComponentInstaller` المعاد استعماله.
        installer_id: u64,
    },
    /// `BraveOnDemandUpdater::EnsureInstalled(kComponentId)`.
    EnsureInstalled {
        /// `kComponentId`.
        component_id: &'static str,
    },
    /// `cus_->UnregisterComponent(kComponentId)`؛ نتيجته تدخل
    /// [`LocalModelsComponentRegistrar::on_unregistered`].
    UnregisterComponent {
        /// `kComponentId`.
        component_id: &'static str,
    },
    /// `LocalModelsUpdaterState::SetInstallDir(base::FilePath())`.
    ClearInstallDir,
    /// `installer_->Uninstall()` بالمثبّت المعاد استعماله.
    UninstallComponent {
        /// هوية `ComponentInstaller` المعاد استعماله.
        installer_id: u64,
    },
}

/// `LocalModelsComponentRegistrar` في النطاق المجهول: يبقي تسجيل
/// المكوّن متزامنًا مع المفتاح الرئيسي `kBraveLocalAIEnabled`،
/// الذي قد يقلبه Brave Origin بعد بدء التشغيل بزمن، ومع
/// `kHistoryEmbeddingsEnabledProfiles`، فالنموذج على القرص فقط
/// بينما بروفايل يستعمله. (Singleton الأصل مثيل صريح هنا.)
#[derive(Debug)]
pub struct LocalModelsComponentRegistrar {
    /// `cus_ != nullptr`.
    cus_present: bool,
    /// `pref_change_registrar_.IsEmpty()`: صحيح حتى `Start` بـ
    /// `local_state`، ويعود صحيحًا عند `Shutdown` (`Reset`).
    pref_change_registrar_empty: bool,
    /// `registration_pending_`: صحيح من `Register` حتى
    /// `OnRegistered`. المكوّن غائب عن الخدمة طوال تلك النافذة،
    /// فتسجيل ثانٍ كان سيسجله مرتين وإلغاء تسجيل لن يجد شيئًا.
    registration_pending: bool,
    /// `installer_` المعاد استعماله: التسجيل وإلغاء التثبيت
    /// يشاركان task runner المثبّت، فمثيل لكل تسجيل كان سيدع
    /// إلغاء تثبيت يحذف ما ثبّته التسجيل التالي. الهوية تُنشأ
    /// عند أول `EnsureInstaller` وتبقى حتى `Shutdown`.
    installer_id: Option<u64>,
    next_installer_id: u64,
}

impl Default for LocalModelsComponentRegistrar {
    /// المنشئ الافتراضي في الأصل: `pref_change_registrar_`
    /// فارغ و`cus_` فارغ، فأول `Start` يمر. (`Default` مشتق
    /// كان يعطي `pref_change_registrar_empty = false` فيفشل
    /// أول بدء بـCHECK دائمًا — مراجعة R8.)
    fn default() -> Self {
        Self::new()
    }
}

impl LocalModelsComponentRegistrar {
    /// منشئ الأصل الافتراضي.
    pub fn new() -> Self {
        Self {
            cus_present: false,
            pref_change_registrar_empty: true,
            registration_pending: false,
            installer_id: None,
            next_installer_id: 1,
        }
    }

    /// `Start`: مرة في العملية أو مرة لكل `Shutdown`. `local_state`
    /// حاضر يعني `PrefChangeRegistrar` يُهيأ ويُضاف المفتاح
    /// الرئيسي وقائمة البروفايلات بترتيب الأصل (إشعاراتهما
    /// تستدعي `Sync` عند الربط)، ثم `Sync`.
    ///
    /// `CHECK(pref_change_registrar_.IsEmpty() && !cus_)` في
    /// الأصل يقابله `assert!` إيقافًا فوريًا كاملًا في نفس الموضع
    /// (بندا 19/20): بدء ثانٍ بلا `Shutdown` كسر لعقد الاستدعاء
    /// لا خطأ عادي، مختبر `should_panic` أسفل الملف.
    pub fn start(
        &mut self,
        cus_present: bool,
        local_state: Option<&dyn PrefService>,
        k_history_embeddings_enabled: bool,
    ) -> Vec<LocalModelsRegistrarAction> {
        assert!(
            self.pref_change_registrar_empty && !self.cus_present,
            "CHECK(pref_change_registrar_.IsEmpty() && !cus_) in LocalModelsComponentRegistrar::Start"
        );
        self.cus_present = cus_present;
        if local_state.is_some() {
            self.pref_change_registrar_empty = false;
        }
        self.sync(local_state, k_history_embeddings_enabled)
    }

    /// `Shutdown`: يسقط المراجع؛ المثبّت يُحرَّر
    /// (`installer_.reset()`).
    pub fn shutdown(&mut self) {
        self.pref_change_registrar_empty = true;
        self.cus_present = false;
        self.installer_id = None;
        self.registration_pending = false;
    }

    /// `IsEnabled`: `cus_ && ShouldInstallLocalModels(prefs) &&
    /// FeatureList::IsEnabled(history_embeddings::kHistoryEmbeddings)`.
    fn is_enabled(
        &self,
        local_state: Option<&dyn PrefService>,
        k_history_embeddings_enabled: bool,
    ) -> bool {
        self.cus_present && should_install_local_models(local_state) && k_history_embeddings_enabled
    }

    /// `Sync`: غير مفعّل إلى `Unregister`، وإلا `Register`.
    /// يستدعيه الربط عند تغير أي من الـprefين المراقبين.
    pub fn sync(
        &mut self,
        local_state: Option<&dyn PrefService>,
        k_history_embeddings_enabled: bool,
    ) -> Vec<LocalModelsRegistrarAction> {
        if !self.is_enabled(local_state, k_history_embeddings_enabled) {
            return self.unregister();
        }
        self.register()
    }

    /// `Register`: تسجيل جارٍ يضم ولا يبدأ ثانيًا.
    fn register(&mut self) -> Vec<LocalModelsRegistrarAction> {
        if self.registration_pending {
            return Vec::new();
        }
        self.registration_pending = true;
        let installer_id = self.ensure_installer();
        vec![LocalModelsRegistrarAction::RegisterComponent { installer_id }]
    }

    /// `OnRegistered`: المفتاح قد يكون انطفأ أثناء التسجيل الجاري.
    pub fn on_registered(
        &mut self,
        local_state: Option<&dyn PrefService>,
        k_history_embeddings_enabled: bool,
    ) -> Vec<LocalModelsRegistrarAction> {
        self.registration_pending = false;
        if !self.cus_present {
            return Vec::new();
        }
        if !self.is_enabled(local_state, k_history_embeddings_enabled) {
            return self.unregister();
        }
        vec![LocalModelsRegistrarAction::EnsureInstalled {
            component_id: COMPONENT_ID,
        }]
    }

    /// `Unregister` حتى نداء الخدمة: بلا `cus_` لا نداء أصلًا
    /// (قصر الدائرة في `cus_ && cus_->UnregisterComponent(...)`)
    /// ويُستكمل فورًا بنتيجة «لم يكن مسجلًا».
    fn unregister(&mut self) -> Vec<LocalModelsRegistrarAction> {
        if self.cus_present {
            return vec![LocalModelsRegistrarAction::UnregisterComponent {
                component_id: COMPONENT_ID,
            }];
        }
        self.on_unregistered(false)
    }

    /// استكمال `Unregister` بعد نتيجة
    /// `cus_->UnregisterComponent(kComponentId)`: لا نزيل بأنفسنا
    /// إلا حين لم تفعل الخدمة (هي تلغي تثبيت ما سجلته) ولا تسجيل
    /// جارٍ قد ينشره بعد.
    pub fn on_unregistered(&mut self, was_registered: bool) -> Vec<LocalModelsRegistrarAction> {
        let mut actions = vec![LocalModelsRegistrarAction::ClearInstallDir];
        if !was_registered && !self.registration_pending {
            let installer_id = self.ensure_installer();
            actions.push(LocalModelsRegistrarAction::UninstallComponent { installer_id });
        }
        actions
    }

    /// `EnsureInstaller`: ينشئ المثبّت بسياسة تحمل
    /// `pref_change_registrar_.prefs()` عند أول حاجة فقط.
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

/// `LocalModelsComponentInstallerPolicy`: معروضة للاختبار على نمط
/// Chromium. `local_state` يبوّب `ComponentReady` على المفتاح
/// الرئيسي `kBraveLocalAIEnabled` (يصل عند كل قرار هنا بدل
/// المؤشر المحفوظ في الأصل).
#[derive(Debug, Clone, Copy, Default)]
pub struct LocalModelsComponentInstallerPolicy;

impl LocalModelsComponentInstallerPolicy {
    /// `VerifyInstallation`: دائمًا `true` في الأصل مهما كان
    /// الـmanifest ومجلد التثبيت.
    pub fn verify_installation(&self, _install_dir: &Path) -> bool {
        true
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
    pub fn on_custom_install(&self, _install_dir: &Path) -> CrxInstallerResult {
        CrxInstallerResult::none()
    }

    /// `OnCustomUninstall`: فارغة في الأصل.
    pub fn on_custom_uninstall(&self) {}

    /// `ComponentReady`: مجلد فارغ لا شيء؛ وإلغاء التسجيل مؤجل
    /// خلف تحديث جارٍ، فهذا ما زال يطلق لتنزيل بدأ قبل انطفاء
    /// المفتاح أو إطفاء آخر بروفايل لـSemantic history search —
    /// عندها لا نشر. وإلا يُضبط مجلد التثبيت في الحالة.
    pub fn component_ready(
        &self,
        local_state: Option<&dyn PrefService>,
        state: &mut LocalModelsUpdaterState,
        install_dir: &Path,
    ) {
        if install_dir.as_os_str().is_empty() {
            return;
        }
        if !should_install_local_models(local_state) {
            return;
        }
        state.set_install_dir(install_dir);
    }

    /// `GetRelativeInstallDir`: `BraveLocalAIModels`.
    pub fn get_relative_install_dir(&self) -> PathBuf {
        PathBuf::from(COMPONENT_INSTALL_DIR)
    }

    /// `GetHash`: يعيّن هاش SHA256 للمفتاح العام (32 بايت).
    pub fn get_hash(&self, hash: &mut Vec<u8>) {
        hash.clear();
        hash.extend_from_slice(&PUBLIC_KEY_SHA256);
    }

    /// `GetName`.
    pub fn get_name(&self) -> String {
        COMPONENT_NAME.to_string()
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

/// `LocalModelsUpdaterState::Observer`.
pub trait LocalModelsUpdaterStateObserver {
    /// `OnLocalModelsReady`: النماذج المحلية جاهزة (المكوّن مثبّت).
    fn on_local_models_ready(&self, install_dir: &Path);
    /// `OnLocalModelsUnavailable`: النماذج ذهبت؛ على المراقبين
    /// إسقاط كل ما اشتقوه من مجلد التثبيت فتلك الملفات لم تعد
    /// موجودة.
    fn on_local_models_unavailable(&self);
}

/// `LocalModelsUpdaterState` (Singleton الأصل مثيل صريح هنا).
pub struct LocalModelsUpdaterState {
    install_dir: PathBuf,
    embeddinggemma_litert_dir: PathBuf,
    observers: Vec<Rc<dyn LocalModelsUpdaterStateObserver>>,
    sequence_checker: SequenceChecker,
}

impl Default for LocalModelsUpdaterState {
    fn default() -> Self {
        Self::new()
    }
}

impl LocalModelsUpdaterState {
    /// المنشئ الخاص في الأصل.
    pub fn new() -> Self {
        Self {
            install_dir: PathBuf::new(),
            embeddinggemma_litert_dir: PathBuf::new(),
            observers: Vec::new(),
            sequence_checker: SequenceChecker::new(),
        }
    }

    /// `AddObserver`: إن كان المكوّن جاهزًا أصلًا يُبلَّغ فورًا.
    pub fn add_observer(&mut self, observer: Rc<dyn LocalModelsUpdaterStateObserver>) {
        self.sequence_checker
            .dcheck_called_on_valid_sequence("LocalModelsUpdaterState");
        self.observers.push(Rc::clone(&observer));
        if !self.install_dir.as_os_str().is_empty() {
            observer.on_local_models_ready(&self.install_dir);
        }
    }

    /// `RemoveObserver`.
    pub fn remove_observer(&mut self, observer: &Rc<dyn LocalModelsUpdaterStateObserver>) {
        self.sequence_checker
            .dcheck_called_on_valid_sequence("LocalModelsUpdaterState");
        self.observers
            .retain(|candidate| !Rc::ptr_eq(candidate, observer));
    }

    /// `SetInstallDir`: بلا تغيير لا إشعار؛ فارغ يمسح مجلد LiteRT
    /// ويبلغ الذهاب، وإلا يشتق مجلد LiteRT ويبلغ الجاهزية بمجلد
    /// التثبيت.
    pub fn set_install_dir(&mut self, install_dir: &Path) {
        self.sequence_checker
            .dcheck_called_on_valid_sequence("LocalModelsUpdaterState");
        if self.install_dir == install_dir {
            return;
        }
        self.install_dir = install_dir.to_path_buf();
        if install_dir.as_os_str().is_empty() {
            self.embeddinggemma_litert_dir = PathBuf::new();
            for observer in &self.observers {
                observer.on_local_models_unavailable();
            }
            return;
        }
        self.embeddinggemma_litert_dir = self
            .install_dir
            .join(EMBEDDING_GEMMA_MODEL_DIR)
            .join(EMBEDDING_GEMMA_LITERT_DIR);
        for observer in &self.observers {
            observer.on_local_models_ready(&self.install_dir);
        }
    }

    /// `GetInstallDir` — بلا فحص تسلسل في الأصل.
    pub fn get_install_dir(&self) -> &Path {
        &self.install_dir
    }

    /// `GetEmbeddingGemmaLitertDir`: مجلد نموذج EmbeddingGemma
    /// LiteRT الحامل `model.tflite` و`model-info.pb` ونموذج
    /// SentencePiece — بلا فحص تسلسل في الأصل.
    pub fn get_embedding_gemma_litert_dir(&self) -> &Path {
        &self.embeddinggemma_litert_dir
    }
}

/// `ManageLocalModelsComponentRegistration`: يسجل مكوّن النماذج
/// المحلية أو يلغي تسجيله لمطابقة المفتاح الرئيسي
/// `kBraveLocalAIEnabled` و`kHistoryEmbeddingsEnabledProfiles`
/// ويبقيه متزامنًا بقية الجلسة. المفتاح يديره Brave Origin
/// وفحص شرائه غير متزامن، فقيمته قد تهبط بعد تسجيل المكونات.
///
/// `profile_names` أسماء أساس كل البروفايلات الموجودة؛ قبل أول
/// تزامن تُزال مداخل `kHistoryEmbeddingsEnabledProfiles` غير
/// الموجودة فيها، فبروفايلات حُذفت في جلسة سابقة لا تعود تُحسب
/// ويُزال النموذج إن لم يستعمله بروفايل باقٍ. بلا `profile_names`
/// وجود البروفايلات مجهول فلا يُزال شيء.
pub fn manage_local_models_component_registration(
    registrar: &mut LocalModelsComponentRegistrar,
    cus_present: bool,
    local_state: Option<&mut dyn PrefService>,
    profile_names: Option<&HashSet<String>>,
    k_history_embeddings_enabled: bool,
) -> Vec<LocalModelsRegistrarAction> {
    let mut local_state = local_state;
    if let (Some(local_state), Some(profile_names)) = (local_state.as_deref_mut(), profile_names) {
        let update =
            local_state.scoped_list_pref_update(pref_names::HISTORY_EMBEDDINGS_ENABLED_PROFILES);
        // `EraseIf`: غير النصي أو غير الموجود في profile_names.
        update.retain(|name| name.is_string() && profile_names.contains(name.get_string()));
    }
    registrar.start(
        cus_present,
        local_state.as_deref(),
        k_history_embeddings_enabled,
    )
}

/// `ShutdownLocalModelsComponentRegistration`: يسقط المراجع التي
/// أخذها `ManageLocalModelsComponentRegistration`؛ يجب أن يعمل
/// قبل تدمير `cus` و`local_state`.
pub fn shutdown_local_models_component_registration(registrar: &mut LocalModelsComponentRegistrar) {
    registrar.shutdown();
}

/// `SetHistoryEmbeddingsEnabledForProfile`: يسجل في
/// `prefs::kHistoryEmbeddingsEnabledProfiles` هل بروفايل اسم أساسه
/// `profile_name` عنده Semantic history search مشغّلة؛ النموذج
/// يُسجَّل فقط بينما بروفايل واحد على الأقل كذلك. تخطي كتابة لا
/// تغير شيئًا يمنع المسجّل من التزامن عند كل تحميل بروفايل.
pub fn set_history_embeddings_enabled_for_profile(
    local_state: &mut dyn PrefService,
    profile_name: &str,
    enabled: bool,
) {
    let contains = local_state
        .get_list(pref_names::HISTORY_EMBEDDINGS_ENABLED_PROFILES)
        .iter()
        .any(|value| value.is_string() && value.get_string() == profile_name);
    if contains == enabled {
        return;
    }
    let update =
        local_state.scoped_list_pref_update(pref_names::HISTORY_EMBEDDINGS_ENABLED_PROFILES);
    if enabled {
        update.push(PrefValue::String(profile_name.to_string()));
    } else if let Some(position) = update
        .iter()
        .position(|value| value.is_string() && value.get_string() == profile_name)
    {
        // `EraseValue(base::Value(profile_name))`.
        update.remove(position);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pref_names::test_support::TestingPrefServiceSimple;
    use std::cell::Cell;
    use std::collections::VecDeque;

    /// `TestUpdaterStateObserver` في اختبار الأصل.
    #[derive(Default)]
    struct TestUpdaterStateObserver {
        ready_count: Cell<i32>,
        unavailable_count: Cell<i32>,
    }

    impl LocalModelsUpdaterStateObserver for TestUpdaterStateObserver {
        fn on_local_models_ready(&self, _install_dir: &Path) {
            self.ready_count.set(self.ready_count.get() + 1);
        }
        fn on_local_models_unavailable(&self) {
            self.unavailable_count.set(self.unavailable_count.get() + 1);
        }
    }

    /// انعكاس fixture `LocalModelsUpdaterUnitTest`: feature
    /// `kHistoryEmbeddings` مفعّلة، prefs الحالة المحلية مسجلة،
    /// المفتاح الرئيسي مشغّل، بروفايل «Default» مفعّل، أسماء
    /// البروفايلات {Default, Profile 1}، ومجلد التثبيت تحت
    /// `DIR_COMPONENT_USER` (هنا `/components` حد ربط). تنفيذ
    /// الأفعال يحاكي mocks الأصل: `RegisterComponent` و
    /// `UnregisterComponent` و`EnsureInstalled` بعدّادات، وهبوط
    /// التسجيل حدث صريح (`land_registration`) كما اكتماله غير
    /// المتزامن هناك، وإلغاء التثبيت يحذف المجلد.
    struct LocalModelsUpdaterUnitTest {
        profile_names: HashSet<String>,
        registrar: LocalModelsComponentRegistrar,
        state: LocalModelsUpdaterState,
        local_state: TestingPrefServiceSimple,
        k_history_embeddings_enabled: bool,
        install_dir: PathBuf,
        directory_exists: bool,
        register_component_count: usize,
        unregister_component_count: usize,
        ensure_installed_count: usize,
        uninstall_count: usize,
        installer_ids: Vec<u64>,
        unregister_results: VecDeque<bool>,
        registration_in_flight: bool,
        auto_land_registration: bool,
    }

    impl LocalModelsUpdaterUnitTest {
        fn new() -> Self {
            let mut local_state = TestingPrefServiceSimple::new();
            pref_names::register_local_state_prefs(local_state.registry());
            local_state.set_boolean(pref_names::BRAVE_LOCAL_AI_ENABLED, true);
            set_history_embeddings_enabled_for_profile(&mut local_state, "Default", true);
            Self {
                profile_names: ["Default".to_string(), "Profile 1".to_string()]
                    .into_iter()
                    .collect(),
                registrar: LocalModelsComponentRegistrar::new(),
                state: LocalModelsUpdaterState::new(),
                local_state,
                k_history_embeddings_enabled: true,
                install_dir: PathBuf::from("/components").join(COMPONENT_INSTALL_DIR),
                directory_exists: false,
                register_component_count: 0,
                unregister_component_count: 0,
                ensure_installed_count: 0,
                uninstall_count: 0,
                installer_ids: Vec::new(),
                unregister_results: VecDeque::new(),
                registration_in_flight: false,
                auto_land_registration: true,
            }
        }

        /// تنفيذ أفعال القرار بترتيبها كما ربط Chromium.
        fn exec(&mut self, actions: Vec<LocalModelsRegistrarAction>) {
            let mut queue: VecDeque<LocalModelsRegistrarAction> = actions.into();
            while let Some(action) = queue.pop_front() {
                match action {
                    LocalModelsRegistrarAction::RegisterComponent { installer_id } => {
                        self.register_component_count += 1;
                        self.installer_ids.push(installer_id);
                        self.registration_in_flight = true;
                    }
                    LocalModelsRegistrarAction::EnsureInstalled { component_id } => {
                        assert_eq!(COMPONENT_ID, component_id);
                        self.ensure_installed_count += 1;
                    }
                    LocalModelsRegistrarAction::UnregisterComponent { component_id } => {
                        assert_eq!(COMPONENT_ID, component_id);
                        self.unregister_component_count += 1;
                        let was_registered = self.unregister_results.pop_front().unwrap_or(false);
                        queue.extend(self.registrar.on_unregistered(was_registered));
                    }
                    LocalModelsRegistrarAction::ClearInstallDir => {
                        self.state.set_install_dir(Path::new(""));
                    }
                    LocalModelsRegistrarAction::UninstallComponent { .. } => {
                        self.uninstall_count += 1;
                        self.directory_exists = false;
                    }
                }
            }
            if self.auto_land_registration && self.registration_in_flight {
                self.land_registration();
            }
        }

        /// اكتمال تسجيل جارٍ (`OnRegistered`).
        fn land_registration(&mut self) {
            self.registration_in_flight = false;
            let actions = self
                .registrar
                .on_registered(Some(&self.local_state), self.k_history_embeddings_enabled);
            self.exec(actions);
        }

        /// `Manage(cus)` في الأصل.
        fn manage(&mut self, cus_present: bool) {
            let actions = manage_local_models_component_registration(
                &mut self.registrar,
                cus_present,
                Some(&mut self.local_state),
                Some(&self.profile_names),
                self.k_history_embeddings_enabled,
            );
            self.exec(actions);
        }

        /// تغير المفتاح الرئيسي: pref ثم `Sync` المراقب.
        fn set_master_switch(&mut self, enabled: bool) {
            self.local_state
                .set_boolean(pref_names::BRAVE_LOCAL_AI_ENABLED, enabled);
            let actions = self
                .registrar
                .sync(Some(&self.local_state), self.k_history_embeddings_enabled);
            self.exec(actions);
        }

        /// `SetHistoryEmbeddingsEnabledForProfile` ثم `Sync` إن
        /// تغيرت القائمة فعلًا (إشعار الـpref).
        fn set_profile_enabled(&mut self, profile_name: &str, enabled: bool) {
            let before = self
                .local_state
                .get_list(pref_names::HISTORY_EMBEDDINGS_ENABLED_PROFILES);
            set_history_embeddings_enabled_for_profile(
                &mut self.local_state,
                profile_name,
                enabled,
            );
            let after = self
                .local_state
                .get_list(pref_names::HISTORY_EMBEDDINGS_ENABLED_PROFILES);
            if before != after {
                let actions = self
                    .registrar
                    .sync(Some(&self.local_state), self.k_history_embeddings_enabled);
                self.exec(actions);
            }
        }

        fn enabled_profiles(&self) -> Vec<PrefValue> {
            self.local_state
                .get_list(pref_names::HISTORY_EMBEDDINGS_ENABLED_PROFILES)
        }
    }

    fn profiles(names: &[&str]) -> Vec<PrefValue> {
        names
            .iter()
            .map(|name| PrefValue::String(name.to_string()))
            .collect()
    }

    /// `Register`: المكوّن يُسجَّل حين الـfeature مفعّلة.
    #[test]
    fn register() {
        let mut test = LocalModelsUpdaterUnitTest::new();
        test.manage(true);
        assert_eq!(1, test.register_component_count);
        assert_eq!(1, test.ensure_installed_count);
    }

    /// `ComponentReady`: يضبط مجلد التثبيت ومجلد النموذج.
    #[test]
    fn component_ready() {
        let mut test = LocalModelsUpdaterUnitTest::new();
        let policy = LocalModelsComponentInstallerPolicy;
        policy.component_ready(
            Some(&test.local_state),
            &mut test.state,
            &test.install_dir.clone(),
        );
        assert_eq!(test.install_dir, test.state.get_install_dir());
        assert_eq!(
            test.install_dir
                .join(EMBEDDING_GEMMA_MODEL_DIR)
                .join(EMBEDDING_GEMMA_LITERT_DIR),
            test.state.get_embedding_gemma_litert_dir()
        );
    }

    /// `DeleteComponent`: مجلد المكوّن يُحذف حين الـfeature معطلة.
    #[test]
    fn delete_component() {
        let mut test = LocalModelsUpdaterUnitTest::new();
        test.directory_exists = true;
        test.k_history_embeddings_enabled = false;
        test.manage(true);
        assert_eq!(0, test.register_component_count);
        // لم يُسجَّل شيء، فالمجلد علينا إزالته.
        assert_eq!(1, test.unregister_component_count);
        assert_eq!(0, test.ensure_installed_count);
        assert!(!test.directory_exists);
    }

    /// `NoRegisterWhenFeatureDisabled`.
    #[test]
    fn no_register_when_feature_disabled() {
        let mut test = LocalModelsUpdaterUnitTest::new();
        test.k_history_embeddings_enabled = false;
        test.manage(true);
        assert_eq!(0, test.register_component_count);
        assert_eq!(1, test.unregister_component_count);
        assert_eq!(0, test.ensure_installed_count);
    }

    /// `NoRegisterWhenCUSIsNull`.
    #[test]
    fn no_register_when_cus_is_null() {
        let mut test = LocalModelsUpdaterUnitTest::new();
        test.manage(false);
        assert_eq!(0, test.ensure_installed_count);
        assert_eq!(0, test.register_component_count);
    }

    /// `NoRegisterWhenMasterSwitchOff`: لا تسجيل والمجلد يُحذف.
    #[test]
    fn no_register_when_master_switch_off() {
        let mut test = LocalModelsUpdaterUnitTest::new();
        test.directory_exists = true;
        test.local_state
            .set_boolean(pref_names::BRAVE_LOCAL_AI_ENABLED, false);
        test.manage(true);
        assert_eq!(0, test.register_component_count);
        assert_eq!(1, test.unregister_component_count);
        assert_eq!(0, test.ensure_installed_count);
        assert!(!test.directory_exists);
    }

    /// `ComponentReadyIgnoredWhenMasterSwitchOff`: إلغاء التسجيل
    /// مؤجل خلف تحديث جارٍ، فذلك التحديث ما زال يثبّت ويبلغ
    /// الجاهزية بعد انطفاء المفتاح — ولا يُنشر.
    #[test]
    fn component_ready_ignored_when_master_switch_off() {
        let mut test = LocalModelsUpdaterUnitTest::new();
        test.local_state
            .set_boolean(pref_names::BRAVE_LOCAL_AI_ENABLED, false);
        let policy = LocalModelsComponentInstallerPolicy;
        policy.component_ready(
            Some(&test.local_state),
            &mut test.state,
            &test.install_dir.clone(),
        );
        assert!(test.state.get_install_dir().as_os_str().is_empty());
    }

    /// `ObserverNotifiedWhenModelsGoAway`: المراقبون يُبلَّغون حين
    /// تذهب النماذج فيسقطوا ما اشتقوه من مجلد التثبيت.
    #[test]
    fn observer_notified_when_models_go_away() {
        let mut test = LocalModelsUpdaterUnitTest::new();
        let observer = Rc::new(TestUpdaterStateObserver::default());
        test.state
            .add_observer(observer.clone() as Rc<dyn LocalModelsUpdaterStateObserver>);

        test.state.set_install_dir(&test.install_dir.clone());
        assert_eq!(1, observer.ready_count.get());
        assert_eq!(0, observer.unavailable_count.get());

        test.state.set_install_dir(Path::new(""));
        assert_eq!(1, observer.ready_count.get());
        assert_eq!(1, observer.unavailable_count.get());

        test.state
            .remove_observer(&(observer as Rc<dyn LocalModelsUpdaterStateObserver>));
    }

    /// `UnregisterWhenMasterSwitchTurnsOff`: المفتاح يصل قيمته
    /// المدارة بعد تسجيل المكونات فقط، فانطفاؤه يفكك مكوّنًا
    /// مسجلًا أصلًا.
    #[test]
    fn unregister_when_master_switch_turns_off() {
        let mut test = LocalModelsUpdaterUnitTest::new();
        test.manage(true);
        assert_eq!(1, test.register_component_count);
        assert_eq!(1, test.ensure_installed_count);

        test.state.set_install_dir(&test.install_dir.clone());

        // المكوّن كان مسجلًا، فإلغاء تثبيت ComponentInstaller يملك
        // إزالة الملفات؛ نحن نسقط مجلد التثبيت المسجل فقط.
        test.unregister_results.push_back(true);
        test.set_master_switch(false);

        assert_eq!(1, test.unregister_component_count);
        assert!(test.state.get_install_dir().as_os_str().is_empty());
        assert_eq!(0, test.uninstall_count);
    }

    /// `AbandonedRegistrationCleansUpDirectory`: تسجيل تُرك لأن
    /// المفتاح انطفأ قبل هبوطه ما زال ينظف مجلد المكوّن.
    #[test]
    fn abandoned_registration_cleans_up_directory() {
        let mut test = LocalModelsUpdaterUnitTest::new();
        test.directory_exists = true;
        test.auto_land_registration = false;
        test.manage(true);
        assert_eq!(1, test.register_component_count);
        // مرتين: تغير الـpref يجد تسجيلًا معلقًا فيترك المجلد، ثم
        // التسجيل المتروك ينظف.
        test.set_master_switch(false);
        assert!(test.directory_exists);
        test.land_registration();
        assert_eq!(2, test.unregister_component_count);
        assert_eq!(0, test.ensure_installed_count);
        assert!(!test.directory_exists);
    }

    /// `UnregisterWhenMasterSwitchTurnsOffWhileRegistering`:
    /// المفتاح قد ينطفأ بين RegisterComponent وردنا، حين لا شيء
    /// بعد لإلغاء تسجيله، فالتفكيك يجب أن يحدث ثانية.
    #[test]
    fn unregister_when_master_switch_turns_off_while_registering() {
        let mut test = LocalModelsUpdaterUnitTest::new();
        test.auto_land_registration = false;
        test.unregister_results.extend([true, true]);
        test.manage(true);
        // FinishRegistration يسجل قبل أن يشغّل ردنا، فهذه لحظة
        // انطفاء المفتاح دون ملاحظة.
        test.set_master_switch(false);
        test.land_registration();
        // واحد من تغير الـpref، وواحد من هبوط التسجيل بعده.
        assert_eq!(2, test.unregister_component_count);
        assert_eq!(0, test.ensure_installed_count);
    }

    /// `SwitchTogglesWhileRegistrationPending`: التبديل أثناء
    /// تسجيل جارٍ يجب ألا يزيل المجلد الذي قد ينشره بعد، ولا
    /// يبدأ تسجيلًا ثانيًا.
    #[test]
    fn switch_toggles_while_registration_pending() {
        let mut test = LocalModelsUpdaterUnitTest::new();
        test.directory_exists = true;
        test.auto_land_registration = false;
        test.manage(true);
        test.set_master_switch(false);
        test.set_master_switch(true);
        test.land_registration();

        assert_eq!(1, test.register_component_count);
        assert_eq!(1, test.ensure_installed_count);
        assert!(test.directory_exists);
    }

    /// `ReusesInstallerAcrossReregistration`: التسجيل وإلغاء
    /// التثبيت يشاركان task runner المثبّت؛ مثيل جديد لكل تسجيل
    /// كان سيدع إلغاء تثبيت مصطفًا يعمل بعده ويحذف ما ثُبّت توًا.
    #[test]
    fn reuses_installer_across_reregistration() {
        let mut test = LocalModelsUpdaterUnitTest::new();
        test.unregister_results.push_back(true);
        test.manage(true);
        assert_eq!(1, test.installer_ids.len());

        test.set_master_switch(false);
        test.set_master_switch(true);
        assert_eq!(2, test.installer_ids.len());

        assert_eq!(test.installer_ids[0], test.installer_ids[1]);
    }

    /// `RegisterWhenMasterSwitchTurnsOn`: المكوّن يُسجَّل حين
    /// يشتغل المفتاح الرئيسي بعد بدء التشغيل.
    #[test]
    fn register_when_master_switch_turns_on() {
        let mut test = LocalModelsUpdaterUnitTest::new();
        test.local_state
            .set_boolean(pref_names::BRAVE_LOCAL_AI_ENABLED, false);
        test.manage(true);
        assert_eq!(1, test.unregister_component_count);

        test.set_master_switch(true);
        assert_eq!(1, test.register_component_count);
        assert_eq!(1, test.ensure_installed_count);
    }

    /// `NoRegisterWithoutEnabledProfile`: النموذج مشترك بين كل
    /// البروفايلات، فبروفايل لم يشغّل Semantic history search
    /// أبدًا لا تنزيل له، وأي بقايا تُزال.
    #[test]
    fn no_register_without_enabled_profile() {
        let mut test = LocalModelsUpdaterUnitTest::new();
        test.directory_exists = true;
        set_history_embeddings_enabled_for_profile(&mut test.local_state, "Default", false);
        test.manage(true);

        assert_eq!(0, test.register_component_count);
        assert_eq!(1, test.unregister_component_count);
        assert_eq!(0, test.ensure_installed_count);
        assert!(!test.directory_exists);
    }

    /// `RegisterWhenAProfileEnables`.
    #[test]
    fn register_when_a_profile_enables() {
        let mut test = LocalModelsUpdaterUnitTest::new();
        set_history_embeddings_enabled_for_profile(&mut test.local_state, "Default", false);
        test.manage(true);
        assert_eq!(1, test.unregister_component_count);

        test.set_profile_enabled("Profile 1", true);
        assert_eq!(1, test.register_component_count);
        assert_eq!(1, test.ensure_installed_count);
    }

    /// `UnregisterWhenTheLastProfileDisables`: النموذج يبقى بينما
    /// أي بروفايل ما زال يستعمله، ويذهب مع الأخير.
    #[test]
    fn unregister_when_the_last_profile_disables() {
        let mut test = LocalModelsUpdaterUnitTest::new();
        set_history_embeddings_enabled_for_profile(&mut test.local_state, "Profile 1", true);
        test.manage(true);
        assert_eq!(1, test.register_component_count);
        assert_eq!(1, test.ensure_installed_count);
        test.state.set_install_dir(&test.install_dir.clone());

        test.set_profile_enabled("Default", false);
        assert_eq!(0, test.unregister_component_count);
        assert_eq!(test.install_dir, test.state.get_install_dir());

        test.unregister_results.push_back(true);
        test.set_profile_enabled("Profile 1", false);
        assert_eq!(1, test.unregister_component_count);
        assert!(test.state.get_install_dir().as_os_str().is_empty());
    }

    /// `ComponentReadyIgnoredWithoutEnabledProfile`: تنزيل بدأ
    /// قبل إطفاء آخر بروفايل للإعداد ما زال يهبط، ويجب ألا ينشر
    /// نموذجًا لا يستعمله شيء.
    #[test]
    fn component_ready_ignored_without_enabled_profile() {
        let mut test = LocalModelsUpdaterUnitTest::new();
        set_history_embeddings_enabled_for_profile(&mut test.local_state, "Default", false);
        let policy = LocalModelsComponentInstallerPolicy;
        policy.component_ready(
            Some(&test.local_state),
            &mut test.state,
            &test.install_dir.clone(),
        );
        assert!(test.state.get_install_dir().as_os_str().is_empty());
    }

    /// `RecordsEachProfileOnce` بنفس البيانات والترتيب.
    #[test]
    fn records_each_profile_once() {
        let mut test = LocalModelsUpdaterUnitTest::new();
        set_history_embeddings_enabled_for_profile(&mut test.local_state, "Default", true);
        set_history_embeddings_enabled_for_profile(&mut test.local_state, "Profile 1", true);
        set_history_embeddings_enabled_for_profile(&mut test.local_state, "Profile 1", true);
        assert_eq!(profiles(&["Default", "Profile 1"]), test.enabled_profiles());

        set_history_embeddings_enabled_for_profile(&mut test.local_state, "Default", false);
        assert_eq!(profiles(&["Profile 1"]), test.enabled_profiles());
    }

    /// `DropsDeletedProfilesAtRegistration`: بروفايل حُذف في جلسة
    /// سابقة لا يستطيع إطفاء الإعداد بعد، فالتسجيل يسقطه بدل
    /// إبقاء النموذج له.
    #[test]
    fn drops_deleted_profiles_at_registration() {
        let mut test = LocalModelsUpdaterUnitTest::new();
        set_history_embeddings_enabled_for_profile(&mut test.local_state, "Deleted", true);
        test.profile_names = ["Default".to_string()].into_iter().collect();
        test.manage(true);
        assert_eq!(1, test.register_component_count);
        assert_eq!(1, test.ensure_installed_count);
        assert_eq!(profiles(&["Default"]), test.enabled_profiles());
    }

    /// `NoRegisterWhenOnlyDeletedProfilesWereEnabled`.
    #[test]
    fn no_register_when_only_deleted_profiles_were_enabled() {
        let mut test = LocalModelsUpdaterUnitTest::new();
        test.directory_exists = true;
        set_history_embeddings_enabled_for_profile(&mut test.local_state, "Default", false);
        set_history_embeddings_enabled_for_profile(&mut test.local_state, "Deleted", true);
        test.manage(true);

        assert_eq!(0, test.register_component_count);
        assert_eq!(1, test.unregister_component_count);
        assert_eq!(0, test.ensure_installed_count);
        assert!(test.enabled_profiles().is_empty());
        assert!(!test.directory_exists);
    }

    /// لا اختبار أصلي لقيم السياسة الثابتة؛ كما في الأصل حرفيًا،
    /// ومعرف المكوّن مشتق من هاش مفتاحه (خوارزمية
    /// `crx_file::id_util::GenerateIdFromHash` حد ربط يثبته
    /// اختبار مكوّن الكلام في الأصل؛ هنا اتساق داخلي).
    #[test]
    fn policy_constants_match_original() {
        let policy = LocalModelsComponentInstallerPolicy;
        assert!(policy.verify_installation(Path::new("/anywhere")));
        assert!(!policy.supports_group_policy_enabled_component_updates());
        assert!(!policy.requires_network_encryption());
        assert_eq!(
            CrxInstallerResult::none(),
            policy.on_custom_install(Path::new("/anywhere"))
        );
        policy.on_custom_uninstall();
        assert_eq!(
            PathBuf::from("BraveLocalAIModels"),
            policy.get_relative_install_dir()
        );
        let mut hash = Vec::new();
        policy.get_hash(&mut hash);
        assert_eq!(32, hash.len());
        assert_eq!(PUBLIC_KEY_SHA256.as_slice(), hash.as_slice());
        assert_eq!("Brave Local AI Models Updater", policy.get_name());
        assert!(policy.get_installer_attributes().attributes.is_empty());
        assert!(policy.is_brave_component());
        // GenerateIdFromHash: أول 16 بايت، كل nibble إلى 'a'+قيمته.
        let generated: String = hash[..16]
            .iter()
            .flat_map(|byte| [byte >> 4, byte & 0x0f])
            .map(|nibble| (b'a' + nibble) as char)
            .collect();
        assert_eq!(COMPONENT_ID, generated);
    }

    /// بندا 19/20: `CHECK(pref_change_registrar_.IsEmpty() &&
    /// !cus_)` في `Start` إيقاف فوري لبدء ثانٍ بلا `Shutdown`.
    #[test]
    #[should_panic(expected = "CHECK(pref_change_registrar_.IsEmpty() && !cus_)")]
    fn start_checks_once_per_shutdown() {
        let mut test = LocalModelsUpdaterUnitTest::new();
        test.manage(true);
        test.manage(true);
    }

    /// مراجعة R8: `Default` هو منشئ الأصل الافتراضي نفسه،
    /// فأول `Start` على مسجّل افتراضي يمر ولا يفشل بـCHECK.
    #[test]
    fn default_registrar_starts_like_new() {
        let mut registrar = LocalModelsComponentRegistrar::default();
        let actions = registrar.start(false, None, false);
        assert_eq!(
            vec![
                LocalModelsRegistrarAction::ClearInstallDir,
                LocalModelsRegistrarAction::UninstallComponent { installer_id: 1 },
            ],
            actions
        );
    }
}
