// Copyright (c) 2026 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! حالة نماذج التعرف على الكلام على الجهاز — ترجمة حرفية إلى Rust
//! من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)، الملفات:
//! - `components/local_ai/core/on_device_speech_models_state.h`
//! - `components/local_ai/core/on_device_speech_models_state.cc`
//! - `components/local_ai/core/on_device_speech_models_state_unittest.cc`
//!   (اختباراته الأربعة منعكسة أسفل الملف بنفس البيانات والترتيب)
//!
//! حدود صريحة: الأصل Singleton عبر `base::NoDestructor`
//! (`GetInstance`)؛ هنا النوع نفسه بلا مثيل عملية عام — الربط
//! العام عيب LOCALAI-05. `base::ObserverList`/`CheckedObserver`
//! حد ربط: المراقبون `Rc<dyn Observer>` والإزالة بهوية الـ`Rc`
//! كما المؤشر في الأصل. `SEQUENCE_CHECKER`/
//! `DCHECK_CALLED_ON_VALID_SEQUENCE` يقابله `debug_assert!` بربط
//! كسول عند أول فحص (تسلسل Chromium أدق من خيط؛ الفرق في عيب
//! LOCALAI-05) في نفس الطرق التي يفحصها الأصل فقط.
//! `base::FilePath` يقابله `PathBuf`، والفارغ منه هو الفارغ في
//! الأصل، و`AppendASCII` يقابله `join` (دلالات مسارات Windows
//! عيب LOCALAI-06).

use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::thread::ThreadId;

use crate::on_device_speech_recognition::OnDeviceSpeechModel;

/// `GetModelDirName`: مجلد فرعي داخل مجلد تثبيت `model` يحمل
/// ملفاته. مشترك حتى تتحقق سياسة المثبّت من المجلد الذي تسلّمه
/// هذه الفئة.
///
/// فرع `NOTREACHED()` في الأصل بعد الـswitch: مستحيل لقيمتي
/// النموذج الصالحتين، ولا يصله إلا قيمة مصبوبة لا نموذج لها؛
/// يقابله `unreachable!` إيقافًا فوريًا كاملًا (SPEC بندا 19/20)،
/// مختبر `should_panic` أسفل الملف، ولا يمتد لأي خطأ عادي.
pub fn get_model_dir_name(model: OnDeviceSpeechModel) -> &'static str {
    match model {
        OnDeviceSpeechModel::K_ENGLISH => "nemotron-speech-streaming-en-0.6b-int4-onnx",
        OnDeviceSpeechModel::K_MULTILINGUAL => "nemotron-speech-streaming-3.5-multi-0.6b-int4-onnx",
        _ => unreachable!("NOTREACHED in local_ai::GetModelDirName"),
    }
}

/// `OnDeviceSpeechModelsState::Observer`: يُبلَّغ حين يتغير مجلد
/// نموذج، ما يشمل وصول نموذج وإزالته وانتقال تحديث مكوّن به إلى
/// نسخة جديدة.
pub trait Observer {
    /// `OnSpeechModelDirChanged`: `model_dir` فارغ حين `model`
    /// غير مثبّت.
    fn on_speech_model_dir_changed(&self, model: OnDeviceSpeechModel, model_dir: &Path);
}

/// `OnDeviceSpeechModelsState`: يحمل مجلد تثبيت كل نموذج من نماذج
/// التعرف على الكلام على الجهاز. مثبّت مكوّن كل نموذج يملأ مجلده
/// عند `ComponentReady`. (Singleton الأصل حد ربط — رأس الملف.)
pub struct OnDeviceSpeechModelsState {
    english_dirs: ModelDirs,
    multilingual_dirs: ModelDirs,
    observers: Vec<Rc<dyn Observer>>,
    /// مقابل `SEQUENCE_CHECKER(sequence_checker_)`.
    sequence_checker: SequenceChecker,
}

/// مقابل `SEQUENCE_CHECKER`/`DCHECK_CALLED_ON_VALID_SEQUENCE` في
/// Chromium (`base/sequence_checker.h`، ليس في اللقطة): الربط
/// كسول عند أول فحص لا عند الإنشاء (مراجعة R8 — إنشاء الحالة
/// على خيط وأول استعمالها على آخر يمر في الأصل)، والفحص
/// `debug_assert!` يوقف في debug فقط كما الأصل (بند 19).
/// تسلسل Chromium أدق من خيط (مهام على خيوط مختلفة قد تكون تسلسلًا
/// واحدًا)؛ الفرق حد ربط في عيب LOCALAI-05.
#[derive(Debug)]
pub(crate) struct SequenceChecker {
    bound_thread: std::cell::Cell<Option<ThreadId>>,
}

impl SequenceChecker {
    pub(crate) fn new() -> Self {
        Self {
            bound_thread: std::cell::Cell::new(None),
        }
    }

    /// `DCHECK_CALLED_ON_VALID_SEQUENCE(sequence_checker_)`.
    pub(crate) fn dcheck_called_on_valid_sequence(&self, owner: &str) {
        let current = std::thread::current().id();
        match self.bound_thread.get() {
            None => self.bound_thread.set(Some(current)),
            Some(bound) => {
                debug_assert_eq!(current, bound, "DCHECK_CALLED_ON_VALID_SEQUENCE in {owner}");
            }
        }
    }
}

/// `ModelDirs` الخاص في الأصل.
#[derive(Default)]
struct ModelDirs {
    install_dir: PathBuf,
    model_dir: PathBuf,
}

impl Default for OnDeviceSpeechModelsState {
    fn default() -> Self {
        Self::new()
    }
}

impl OnDeviceSpeechModelsState {
    /// المنشئ الخاص في الأصل (يملكه `NoDestructor` هناك).
    pub fn new() -> Self {
        Self {
            english_dirs: ModelDirs::default(),
            multilingual_dirs: ModelDirs::default(),
            observers: Vec::new(),
            sequence_checker: SequenceChecker::new(),
        }
    }

    /// `DCHECK_CALLED_ON_VALID_SEQUENCE(sequence_checker_)` يقابله
    /// `debug_assert!` بنفس المواضع (بند 19): يوقف في debug فقط،
    /// ولا إيقاف في release كما الأصل.
    fn dcheck_called_on_valid_sequence(&self) {
        self.sequence_checker
            .dcheck_called_on_valid_sequence("OnDeviceSpeechModelsState");
    }

    /// `AddObserver`: يطلق `OnSpeechModelDirChanged` فورًا، مرة
    /// لكل نموذج، بمجلده الحالي — الإنجليزي ثم متعدد اللغات كما
    /// ترتيب الأصل.
    pub fn add_observer(&mut self, observer: Rc<dyn Observer>) {
        self.dcheck_called_on_valid_sequence();
        self.observers.push(Rc::clone(&observer));
        observer.on_speech_model_dir_changed(
            OnDeviceSpeechModel::K_ENGLISH,
            &self.english_dirs.model_dir,
        );
        observer.on_speech_model_dir_changed(
            OnDeviceSpeechModel::K_MULTILINGUAL,
            &self.multilingual_dirs.model_dir,
        );
    }

    /// `RemoveObserver`.
    pub fn remove_observer(&mut self, observer: &Rc<dyn Observer>) {
        self.dcheck_called_on_valid_sequence();
        self.observers
            .retain(|candidate| !Rc::ptr_eq(candidate, observer));
    }

    /// `SetInstallDir`: يضبط مجلد تثبيت مكوّن `model` الذي يُشتق
    /// منه `GetModelDir()`. مسار فارغ يمسحه. بلا تغيير لا إشعار.
    pub fn set_install_dir(&mut self, model: OnDeviceSpeechModel, install_dir: &Path) {
        self.dcheck_called_on_valid_sequence();
        let dirs = self.get_dirs_mut(model);
        if dirs.install_dir == install_dir {
            return;
        }
        dirs.install_dir = install_dir.to_path_buf();
        dirs.model_dir = if install_dir.as_os_str().is_empty() {
            PathBuf::new()
        } else {
            install_dir.join(get_model_dir_name(model))
        };
        let model_dir = dirs.model_dir.clone();
        for observer in &self.observers {
            observer.on_speech_model_dir_changed(model, &model_dir);
        }
    }

    /// `GetInstallDir`.
    pub fn get_install_dir(&self, model: OnDeviceSpeechModel) -> &Path {
        self.dcheck_called_on_valid_sequence();
        &self.get_dirs(model).install_dir
    }

    /// `IsModelInstalled`: هل `model` موجود للاستعمال، وهو نفسه
    /// أن آخر مجلد نُشر له إلى `OnSpeechModelDirChanged` غير فارغ.
    pub fn is_model_installed(&self, model: OnDeviceSpeechModel) -> bool {
        self.dcheck_called_on_valid_sequence();
        !self.get_model_dir(model).as_os_str().is_empty()
    }

    /// `GetInstalledModel`: النموذج على القرص، أو `None` حين لا
    /// نموذج. مسجّلات المكونات تبقي نموذجًا واحدًا على الأكثر على
    /// القرص: الذي فعّله المستخدم.
    ///
    /// `CHECK(!(english && multilingual))` في الأصل يقابله
    /// `assert!` إيقافًا فوريًا كاملًا في نفس الموضع فقط (بندا
    /// 19/20): وصول النموذجين معًا كسر لثابت المسجّلات لا خطأ
    /// تشغيل عادي، مختبر `should_panic` أسفل الملف.
    pub fn get_installed_model(&self) -> Option<OnDeviceSpeechModel> {
        let english = self.is_model_installed(OnDeviceSpeechModel::K_ENGLISH);
        let multilingual = self.is_model_installed(OnDeviceSpeechModel::K_MULTILINGUAL);
        // مسجّلات المكونات تبقي نموذجًا واحدًا على الأكثر على القرص.
        assert!(
            !(english && multilingual),
            "CHECK(!(english && multilingual)) in OnDeviceSpeechModelsState::GetInstalledModel"
        );
        if english {
            return Some(OnDeviceSpeechModel::K_ENGLISH);
        }
        if multilingual {
            return Some(OnDeviceSpeechModel::K_MULTILINGUAL);
        }
        None
    }

    /// `GetModelDir`: المجلد الفرعي لـ`model` داخل مجلد تثبيته،
    /// أو مسار فارغ حين مكوّنه غير مثبّت.
    pub fn get_model_dir(&self, model: OnDeviceSpeechModel) -> &Path {
        self.dcheck_called_on_valid_sequence();
        &self.get_dirs(model).model_dir
    }

    /// `GetDirs` (النسخة const؛ غير const في الأصل تحويل منها).
    /// فرع `NOTREACHED()` كما في [`get_model_dir_name`]: قيمة
    /// مصبوبة لا نموذج لها فقط، `unreachable!` مختبر `should_panic`.
    fn get_dirs(&self, model: OnDeviceSpeechModel) -> &ModelDirs {
        match model {
            OnDeviceSpeechModel::K_ENGLISH => &self.english_dirs,
            OnDeviceSpeechModel::K_MULTILINGUAL => &self.multilingual_dirs,
            _ => unreachable!("NOTREACHED in OnDeviceSpeechModelsState::GetDirs"),
        }
    }

    fn get_dirs_mut(&mut self, model: OnDeviceSpeechModel) -> &mut ModelDirs {
        match model {
            OnDeviceSpeechModel::K_ENGLISH => &mut self.english_dirs,
            OnDeviceSpeechModel::K_MULTILINGUAL => &mut self.multilingual_dirs,
            _ => unreachable!("NOTREACHED in OnDeviceSpeechModelsState::GetDirs"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    const K_ENGLISH: OnDeviceSpeechModel = OnDeviceSpeechModel::K_ENGLISH;
    const K_MULTILINGUAL: OnDeviceSpeechModel = OnDeviceSpeechModel::K_MULTILINGUAL;

    /// مقابل `MockObserver` في الأصل: يسجل كل نداء بالترتيب،
    /// والاختبارات تقارن التسلسل كاملًا (StrictMock هناك: نداء
    /// زائد أو ناقص فشل).
    #[derive(Default)]
    struct MockObserver {
        calls: RefCell<Vec<(OnDeviceSpeechModel, PathBuf)>>,
    }

    impl Observer for MockObserver {
        fn on_speech_model_dir_changed(&self, model: OnDeviceSpeechModel, model_dir: &Path) {
            self.calls
                .borrow_mut()
                .push((model, model_dir.to_path_buf()));
        }
    }

    /// مقابل fixture الأصل: لا اختبار هنا يلمس نظام الملفات، فهذا
    /// المسار لا يحتاج أن يوجد. (Singleton الأصل يُمسح في
    /// `TearDown`؛ هنا كل اختبار بمثيله فلا تلوث.)
    fn install_dir() -> PathBuf {
        PathBuf::from("/brave/speech/models")
    }

    /// `IsModelInstalledFollowsInstallDir`: مجلد النموذج وما
    /// يبلغه `IsModelInstalled` يتبعان مجلد التثبيت دخولًا وخروجًا.
    #[test]
    fn is_model_installed_follows_install_dir() {
        let mut state = OnDeviceSpeechModelsState::new();
        assert!(!state.is_model_installed(K_ENGLISH));
        assert!(state.get_model_dir(K_ENGLISH).as_os_str().is_empty());

        state.set_install_dir(K_ENGLISH, &install_dir());
        assert!(state.is_model_installed(K_ENGLISH));
        assert_eq!(install_dir(), state.get_install_dir(K_ENGLISH));
        assert_eq!(
            install_dir().join(get_model_dir_name(K_ENGLISH)),
            state.get_model_dir(K_ENGLISH)
        );

        state.set_install_dir(K_ENGLISH, Path::new(""));
        assert!(!state.is_model_installed(K_ENGLISH));
        assert!(state.get_install_dir(K_ENGLISH).as_os_str().is_empty());
        assert!(state.get_model_dir(K_ENGLISH).as_os_str().is_empty());
    }

    /// `GetInstalledModelGivesTheModelOnDisk`: `GetInstalledModel`
    /// يعطي النموذج الواحد على القرص، ولا شيء حين لا نموذج.
    #[test]
    fn get_installed_model_gives_the_model_on_disk() {
        let mut state = OnDeviceSpeechModelsState::new();
        assert_eq!(None, state.get_installed_model());

        state.set_install_dir(K_ENGLISH, &install_dir());
        assert_eq!(Some(K_ENGLISH), state.get_installed_model());

        state.set_install_dir(K_ENGLISH, Path::new(""));
        state.set_install_dir(K_MULTILINGUAL, &install_dir());
        assert_eq!(Some(K_MULTILINGUAL), state.get_installed_model());

        state.set_install_dir(K_MULTILINGUAL, Path::new(""));
        assert_eq!(None, state.get_installed_model());
    }

    /// `ObservesEveryModelDirChange`: مستهلك يتبع النموذج
    /// بالمراقبة وحدها بلا سؤال؛ كل انتقال مهم.
    #[test]
    fn observes_every_model_dir_change() {
        let v1 = PathBuf::from("/brave/speech/models/1.0");
        let v2 = PathBuf::from("/brave/speech/models/2.0");
        let mut state = OnDeviceSpeechModelsState::new();

        // الاشتراك ولا شيء مثبّت، التثبيت، التحديث، الإزالة —
        // بتسلسل الأصل نفسه (InSequence).
        let observer = Rc::new(MockObserver::default());
        state.add_observer(observer.clone() as Rc<dyn Observer>);

        state.set_install_dir(K_ENGLISH, &v1);

        // مستهلك أُنشئ بعد وصول المكوّن يسمع عنه أيضًا.
        let late_observer = Rc::new(MockObserver::default());
        state.add_observer(late_observer.clone() as Rc<dyn Observer>);
        state.remove_observer(&(late_observer.clone() as Rc<dyn Observer>));
        assert_eq!(
            vec![
                (K_ENGLISH, v1.join(get_model_dir_name(K_ENGLISH))),
                (K_MULTILINGUAL, PathBuf::new()),
            ],
            *late_observer.calls.borrow()
        );

        // تحديث يهبط على المجلد نفسه لم يغير شيئًا.
        state.set_install_dir(K_ENGLISH, &v1);

        state.set_install_dir(K_ENGLISH, &v2);
        assert_eq!(
            v2.join(get_model_dir_name(K_ENGLISH)),
            state.get_model_dir(K_ENGLISH)
        );

        state.set_install_dir(K_ENGLISH, Path::new(""));

        assert_eq!(
            vec![
                (K_ENGLISH, PathBuf::new()),
                (K_MULTILINGUAL, PathBuf::new()),
                (K_ENGLISH, v1.join(get_model_dir_name(K_ENGLISH))),
                (K_ENGLISH, v2.join(get_model_dir_name(K_ENGLISH))),
                (K_ENGLISH, PathBuf::new()),
            ],
            *observer.calls.borrow()
        );
    }

    /// `KeepsEachModelApart`: لكل نموذج مجلده، والمراقب يسمع عن
    /// كل نموذج باسمه.
    #[test]
    fn keeps_each_model_apart() {
        let english_dir = PathBuf::from("/brave/speech/en");
        let multilingual_dir = PathBuf::from("/brave/speech/ml");
        let mut state = OnDeviceSpeechModelsState::new();

        state.set_install_dir(K_ENGLISH, &english_dir);
        assert!(state.is_model_installed(K_ENGLISH));
        assert!(!state.is_model_installed(K_MULTILINGUAL));
        assert!(state.get_install_dir(K_MULTILINGUAL).as_os_str().is_empty());
        assert!(state.get_model_dir(K_MULTILINGUAL).as_os_str().is_empty());

        // الاشتراك يخبر المراقب عن كل نموذج، ثم يُبلَّغ فقط عن
        // النموذج الذي تحرك.
        let observer = Rc::new(MockObserver::default());
        state.add_observer(observer.clone() as Rc<dyn Observer>);

        state.set_install_dir(K_MULTILINGUAL, &multilingual_dir);
        assert_eq!(multilingual_dir, state.get_install_dir(K_MULTILINGUAL));
        assert_eq!(
            multilingual_dir.join(get_model_dir_name(K_MULTILINGUAL)),
            state.get_model_dir(K_MULTILINGUAL)
        );
        assert_eq!(
            english_dir.join(get_model_dir_name(K_ENGLISH)),
            state.get_model_dir(K_ENGLISH)
        );

        // إزالة نموذج تترك الآخر مكانه.
        state.set_install_dir(K_ENGLISH, Path::new(""));
        assert!(!state.is_model_installed(K_ENGLISH));
        assert!(state.is_model_installed(K_MULTILINGUAL));

        assert_eq!(
            vec![
                (K_ENGLISH, english_dir.join(get_model_dir_name(K_ENGLISH))),
                (K_MULTILINGUAL, PathBuf::new()),
                (
                    K_MULTILINGUAL,
                    multilingual_dir.join(get_model_dir_name(K_MULTILINGUAL))
                ),
                (K_ENGLISH, PathBuf::new()),
            ],
            *observer.calls.borrow()
        );
    }

    /// بندا 19/20: `NOTREACHED()` في `GetModelDirName` إيقاف فوري
    /// لقيمة مصبوبة لا نموذج لها (3؛ الـpref يخزن 0 لعدم النموذج
    /// فلا يصل هنا أصلًا).
    #[test]
    #[should_panic(expected = "NOTREACHED in local_ai::GetModelDirName")]
    fn get_model_dir_name_notreached_on_invalid_model() {
        let _ = get_model_dir_name(OnDeviceSpeechModel(3));
    }

    /// بندا 19/20: `NOTREACHED()` في `GetDirs` إيقاف فوري لقيمة
    /// مصبوبة لا نموذج لها.
    #[test]
    #[should_panic(expected = "NOTREACHED in OnDeviceSpeechModelsState::GetDirs")]
    fn get_dirs_notreached_on_invalid_model() {
        let state = OnDeviceSpeechModelsState::new();
        let _ = state.get_install_dir(OnDeviceSpeechModel(0));
    }

    /// بندا 19/20: `CHECK(!(english && multilingual))` في
    /// `GetInstalledModel` إيقاف فوري حين النموذجان على القرص
    /// معًا (كسر ثابت المسجّلات، لا خطأ عادي).
    #[test]
    #[should_panic(expected = "CHECK(!(english && multilingual))")]
    fn get_installed_model_checks_at_most_one_model() {
        let mut state = OnDeviceSpeechModelsState::new();
        state.set_install_dir(K_ENGLISH, &install_dir());
        state.set_install_dir(K_MULTILINGUAL, &install_dir());
        let _ = state.get_installed_model();
    }

    /// بندا 19/20: النسخة غير const من `GetDirs` (عبر
    /// `SetInstallDir`) نفس `NOTREACHED()` الأصلي الواحد.
    #[test]
    #[should_panic(expected = "NOTREACHED in OnDeviceSpeechModelsState::GetDirs")]
    fn get_dirs_mut_notreached_on_invalid_model() {
        let mut state = OnDeviceSpeechModelsState::new();
        state.set_install_dir(OnDeviceSpeechModel(0), &install_dir());
    }

    /// بند 19: `DCHECK_CALLED_ON_VALID_SEQUENCE` يقابله
    /// `debug_assert!` — الربط كسول عند أول فحص (مراجعة R8):
    /// أول نداء على خيط غير خيط الإنشاء يمر ويربط به، والنداء
    /// التالي من خيط آخر يوقف في debug فقط ويمر في release
    /// كما الأصل.
    #[test]
    fn dcheck_sequence_debug_asserts_only_in_debug() {
        let checker = SequenceChecker::new();
        let handle = std::thread::spawn(move || {
            // أول فحص: يربط بهذا الخيط ولا يوقف.
            checker.dcheck_called_on_valid_sequence("OnDeviceSpeechModelsState");
            checker
        });
        let checker = handle.join().expect("first check binds, never panics");
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            checker.dcheck_called_on_valid_sequence("OnDeviceSpeechModelsState");
        }));
        if cfg!(debug_assertions) {
            assert!(result.is_err(), "DCHECK must fire in debug builds");
        } else {
            assert!(result.is_ok());
        }
    }
}
