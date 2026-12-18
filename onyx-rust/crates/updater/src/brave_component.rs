// Copyright (c) 2019 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! مكوّن Brave القابل للتحديث — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)، الملفات:
//! - `components/brave_component_updater/browser/brave_component.h`
//!   + `components/brave_component_updater/browser/brave_component.cc`
//!
//! تعليق الأصل على الصنف: `DEPRECATED: Use ComponentInstallerPolicy
//! instead.` — أبقيناه كما هو لأنه ما زال مستعملًا (LocalDataFiles
//! وTor وAds في الأصل)، وحذفه فقدان قدرة (بند 18).
//!
//! لا اختبار أصلي لهذه الوحدة في اللقطة؛ اختبارات أسفل الملف من
//! عندنا على سلوك الأصل كما هو.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `crx_file::id_util::GenerateIdFromHash` (Chromium، ليست في
//!   اللقطة): توليد معرّف المكوّن من بصمة المفتاح العام يصل كدالة
//!   حدّ ربط [`GenerateIdFromHash`]، ولا تُخترع خوارزميته هنا.
//!   (UPD-09)
//! - `update_client::UpdateClient::Observer` (Chromium): حدّ ربط
//!   [`ComponentObserver`] بلا دوال، لأن دواله ليست في اللقطة؛
//!   المستعمل هنا هو تمرير المؤشر فقط. (UPD-10)
//! - `base::SequencedTaskRunner` (Chromium): حدّ ربط معتم
//!   [`SequencedTaskRunner`]؛ إنشاؤه وجدولته عند حد الربط.
//!   (UPD-10)
//! - الوراثة في الأصل (`virtual OnComponentReady` بلا فعل
//!   افتراضيًا) ممثلة بمعالج جاهزية يملكه المكوّن وحده
//!   (`Box` عند الإنشاء)؛ و`WeakPtrFactory` ممثلة بـ`Weak`
//!   على ذلك المعالج المملوك: إن دُمّر المكوّن قبل الجاهزية
//!   لا يُستدعى المعالج، كما في الأصل، ولا يستطيع المستدعي
//!   إبقاءه حيًا بنسخة مرجع (تصحيح المراجعة R4). المعالج
//!   الافتراضي بلا فعل في الأصل يقابله تمرير معالج فارغ.
//! - `DCHECK(delegate_)` في `AddObserver/RemoveObserver`: الـdelegate
//!   في الأصل يُضبط في المنشئ ولا يُصفَّر بعده، وهنا وجوده مضمون
//!   بنوع `Rc` أصلًا، فالفحص مستحيل الحدوث بنيويًا (بند 19).
//! - `VLOG(2)` لم يُترجم (UPD-04).

use std::cell::RefCell;
use std::path::Path;
use std::rc::{Rc, Weak};

use crate::pref_service::PrefService;

/// مقابل `crypto::kSHA256Length`: طول بصمة SHA-256. قيمته 32
/// يشهدها `static_assert` في
/// `components/brave_component_updater/browser/local_data_files_service.h`
/// على مصفوفة من 32 بايتًا.
pub const SHA256_LENGTH: usize = 32;

/// مقابل `BraveComponent::ReadyCallback`
/// (`base::RepeatingCallback<void(const base::FilePath&,
/// const std::string& manifest)>` في الأصل).
pub type ReadyCallback = Box<dyn FnMut(&Path, &str)>;

/// حدّ ربط `crx_file::id_util::GenerateIdFromHash` (Chromium):
/// يولّد معرّف المكوّن من بصمة مفتاحه العام SHA-256 (UPD-09).
pub type GenerateIdFromHash = Rc<dyn Fn(&[u8; SHA256_LENGTH]) -> String>;

/// حدّ ربط `update_client::UpdateClient::Observer` (Chromium):
/// دواله ليست في اللقطة، والمستعمل في هذه الموجة تمريره فقط
/// (UPD-10). تعليق الأصل: لا يُضاف observer أكثر من مرة،
/// والملكية تبقى للمستدعي، وإزالته أثناء الإشعار آمنة.
pub trait ComponentObserver {}

/// حدّ ربط `base::SequencedTaskRunner` (Chromium) المعتم
/// (UPD-10).
pub trait SequencedTaskRunner {}

/// مقابل `BraveComponent::Delegate` في الأصل، بنفس الدوال
/// والترتيب.
pub trait BraveComponentDelegate {
    /// مقابل `Delegate::Register`.
    fn register(
        &mut self,
        component_name: &str,
        component_public_key_sha256: &[u8; SHA256_LENGTH],
        registered_callback: Box<dyn FnOnce()>,
        ready_callback: ReadyCallback,
    );
    /// مقابل `Delegate::Unregister`.
    fn unregister(&mut self, component_id: &str) -> bool;
    /// مقابل `Delegate::EnsureInstalled`.
    fn ensure_installed(&mut self, component_id: &str);
    /// مقابل `Delegate::AddObserver`.
    fn add_observer(&mut self, observer: &dyn ComponentObserver);
    /// مقابل `Delegate::RemoveObserver`.
    fn remove_observer(&mut self, observer: &dyn ComponentObserver);
    /// مقابل `Delegate::GetTaskRunner`.
    fn get_task_runner(&mut self) -> Rc<dyn SequencedTaskRunner>;
    /// مقابل `Delegate::locale()` — تعليق الأصل: حل مؤقت ملتوي
    /// بدل `g_browser_process`.
    fn locale(&self) -> &str;
    /// مقابل `Delegate::local_state()`.
    fn local_state(&mut self) -> Rc<RefCell<dyn PrefService>>;
}

/// معالج الجاهزية الذي يقابل تجاوز `OnComponentReady` في الأصل:
/// `(component_id, install_dir, manifest)`. يملكه المكوّن وحده
/// كما يملك `WeakPtrFactory` عمره في الأصل.
pub type OnComponentReady = Box<dyn FnMut(&str, &Path, &str)>;

/// المعالج المملوك داخل المكوّن، ومرجعه الضعيف مقابل `WeakPtr`.
type OwnedOnComponentReady = Rc<RefCell<OnComponentReady>>;
type WeakOnComponentReady = Weak<RefCell<OnComponentReady>>;

/// مقابل `brave_component_updater::BraveComponent` في الأصل.
pub struct BraveComponent<D: BraveComponentDelegate + 'static> {
    component_name: String,
    component_id: String,
    delegate: Rc<RefCell<D>>,
    generate_id_from_hash: GenerateIdFromHash,
    on_component_ready: OwnedOnComponentReady,
}

impl<D: BraveComponentDelegate + 'static> BraveComponent<D> {
    /// مقابل المنشئ المحمي في الأصل `explicit BraveComponent(
    /// Delegate* delegate)`، مع دالة توليد المعرّف ومعالج
    /// الجاهزية عند حد الربط (انظر رأس الملف). المعالج الافتراضي
    /// في الأصل لا يفعل شيئًا؛ مرّر معالجًا فارغًا للمقابل.
    pub fn new(
        delegate: Rc<RefCell<D>>,
        generate_id_from_hash: GenerateIdFromHash,
        on_component_ready: OnComponentReady,
    ) -> Self {
        Self {
            component_name: String::new(),
            component_id: String::new(),
            delegate,
            generate_id_from_hash,
            on_component_ready: Rc::new(RefCell::new(on_component_ready)),
        }
    }

    /// مقابل `BraveComponent::Register` في الأصل، بنفس الخطوات:
    /// حفظ الاسم، توليد المعرّف من البصمة، ثم تسجيل عند
    /// الـdelegate بكولباك تسجيل يستدعي `EnsureInstalled` وكولباك
    /// جاهزية ضعيف المرجع.
    pub fn register(
        &mut self,
        component_name: &str,
        component_public_key_sha256: &[u8; SHA256_LENGTH],
    ) {
        self.component_name = component_name.to_string();
        self.component_id = (self.generate_id_from_hash)(component_public_key_sha256);
        // VLOG(2) << "register component: " << component_id_
        // في الأصل (UPD-04).

        let registered_delegate = Rc::clone(&self.delegate);
        let registered_id = self.component_id.clone();
        let registered_callback = Box::new(move || {
            Self::on_component_registered(&registered_delegate, &registered_id);
        });

        let weak_ready: WeakOnComponentReady = Rc::downgrade(&self.on_component_ready);
        let ready_id = self.component_id.clone();
        let ready_callback: ReadyCallback = Box::new(move |install_dir, manifest| {
            // OnComponentReadyInternal عبر WeakPtr في الأصل: إن
            // دُمّر المكوّن لا يحدث شيء.
            if let Some(handler) = weak_ready.upgrade() {
                Self::on_component_ready_internal(&handler, &ready_id, install_dir, manifest);
            }
        });

        self.delegate.borrow_mut().register(
            &self.component_name.clone(),
            component_public_key_sha256,
            registered_callback,
            ready_callback,
        );
    }

    /// مقابل `BraveComponent::Unregister` في الأصل.
    pub fn unregister(&mut self) -> bool {
        // VLOG(2) << "unregister component: " << component_id_
        // في الأصل (UPD-04).
        let component_id = self.component_id.clone();
        self.delegate.borrow_mut().unregister(&component_id)
    }

    /// مقابل `BraveComponent::GetTaskRunner` في الأصل.
    pub fn get_task_runner(&mut self) -> Rc<dyn SequencedTaskRunner> {
        self.delegate.borrow_mut().get_task_runner()
    }

    /// مقابل `BraveComponent::AddObserver` في الأصل.
    pub fn add_observer(&mut self, observer: &dyn ComponentObserver) {
        // DCHECK(delegate_) في الأصل مستحيل بنيويًا هنا.
        self.delegate.borrow_mut().add_observer(observer);
    }

    /// مقابل `BraveComponent::RemoveObserver` في الأصل.
    pub fn remove_observer(&mut self, observer: &dyn ComponentObserver) {
        // DCHECK(delegate_) في الأصل مستحيل بنيويًا هنا.
        self.delegate.borrow_mut().remove_observer(observer);
    }

    /// مقابل `BraveComponent::delegate()` المحمي في الأصل.
    pub fn delegate(&self) -> Rc<RefCell<D>> {
        Rc::clone(&self.delegate)
    }

    fn on_component_ready_internal(
        handler: &OwnedOnComponentReady,
        component_id: &str,
        install_dir: &Path,
        manifest: &str,
    ) {
        // VLOG(2) << "component ready: " << manifest في الأصل
        // (UPD-04).
        handler.borrow_mut().as_mut()(component_id, install_dir, manifest);
    }

    // static في الأصل: OnComponentRegistered(delegate, component_id)
    fn on_component_registered(delegate: &Rc<RefCell<D>>, component_id: &str) {
        // VLOG(2) << "component registered: " << component_id
        // في الأصل (UPD-04).
        delegate.borrow_mut().ensure_installed(component_id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[derive(Default)]
    struct FakeDelegate {
        registered: Vec<(String, [u8; SHA256_LENGTH])>,
        unregistered: Vec<String>,
        ensured: Vec<String>,
        observers_added: usize,
        observers_removed: usize,
        registered_callback: Option<Box<dyn FnOnce()>>,
        ready_callback: Option<ReadyCallback>,
    }

    struct FakeTaskRunner;
    impl SequencedTaskRunner for FakeTaskRunner {}

    struct FakePrefService;
    impl PrefService for FakePrefService {
        fn get_string(&self, _name: &str) -> String {
            String::new()
        }
        fn set_string(&mut self, _name: &str, _value: &str) {}
        fn get_boolean(&self, _name: &str) -> bool {
            false
        }
        fn set_boolean(&mut self, _name: &str, _value: bool) {}
        fn get_time(&self, _name: &str) -> Option<i64> {
            None
        }
        fn set_time(&mut self, _name: &str, _value: Option<i64>) {}
    }

    impl BraveComponentDelegate for FakeDelegate {
        fn register(
            &mut self,
            component_name: &str,
            component_public_key_sha256: &[u8; SHA256_LENGTH],
            registered_callback: Box<dyn FnOnce()>,
            ready_callback: ReadyCallback,
        ) {
            self.registered
                .push((component_name.to_string(), *component_public_key_sha256));
            self.registered_callback = Some(registered_callback);
            self.ready_callback = Some(ready_callback);
        }
        fn unregister(&mut self, component_id: &str) -> bool {
            self.unregistered.push(component_id.to_string());
            true
        }
        fn ensure_installed(&mut self, component_id: &str) {
            self.ensured.push(component_id.to_string());
        }
        fn add_observer(&mut self, _observer: &dyn ComponentObserver) {
            self.observers_added += 1;
        }
        fn remove_observer(&mut self, _observer: &dyn ComponentObserver) {
            self.observers_removed += 1;
        }
        fn get_task_runner(&mut self) -> Rc<dyn SequencedTaskRunner> {
            Rc::new(FakeTaskRunner)
        }
        fn locale(&self) -> &str {
            "en-US"
        }
        fn local_state(&mut self) -> Rc<RefCell<dyn PrefService>> {
            Rc::new(RefCell::new(FakePrefService))
        }
    }

    struct FakeObserver;
    impl ComponentObserver for FakeObserver {}

    fn make_component(
        ready_log: Rc<RefCell<Vec<(String, PathBuf, String)>>>,
    ) -> (BraveComponent<FakeDelegate>, Rc<RefCell<FakeDelegate>>) {
        let delegate = Rc::new(RefCell::new(FakeDelegate::default()));
        // دالة حدّ ربط للاختبار فقط: معرّف ثابت معروف، لا خوارزمية
        // Chromium الحقيقية (UPD-09).
        let generate_id: GenerateIdFromHash =
            Rc::new(|hash: &[u8; SHA256_LENGTH]| format!("id-{:02x}", hash[0]));
        let handler: OnComponentReady = Box::new(
            move |component_id: &str, install_dir: &Path, manifest: &str| {
                ready_log.borrow_mut().push((
                    component_id.to_string(),
                    install_dir.to_path_buf(),
                    manifest.to_string(),
                ));
            },
        );
        (
            BraveComponent::new(Rc::clone(&delegate), generate_id, handler),
            delegate,
        )
    }

    #[test]
    fn register_generates_id_and_registered_callback_ensures_installed() {
        let ready_log = Rc::new(RefCell::new(Vec::new()));
        let (mut component, delegate) = make_component(ready_log);
        let hash = [0xABu8; SHA256_LENGTH];
        component.register("Test Component", &hash);
        assert_eq!(component.component_name, "Test Component");
        assert_eq!(component.component_id, "id-ab");
        assert_eq!(
            delegate.borrow().registered,
            vec![("Test Component".to_string(), hash)]
        );
        // كولباك التسجيل في الأصل يستدعي EnsureInstalled بالمعرّف.
        let callback = delegate.borrow_mut().registered_callback.take().unwrap();
        callback();
        assert_eq!(delegate.borrow().ensured, vec!["id-ab".to_string()]);
    }

    #[test]
    fn ready_callback_reaches_handler_with_id_dir_manifest() {
        let ready_log = Rc::new(RefCell::new(Vec::new()));
        let (mut component, delegate) = make_component(Rc::clone(&ready_log));
        component.register("Test Component", &[1u8; SHA256_LENGTH]);
        let mut ready = delegate.borrow_mut().ready_callback.take().unwrap();
        ready(Path::new("/install/dir"), "{\"name\":\"x\"}");
        assert_eq!(
            ready_log.borrow().as_slice(),
            [(
                "id-01".to_string(),
                PathBuf::from("/install/dir"),
                "{\"name\":\"x\"}".to_string()
            )]
        );
    }

    #[test]
    fn ready_callback_after_component_destroyed_is_noop() {
        // WeakPtr في الأصل: كولباك بعد تدمير المكوّن لا يفعل شيئًا.
        let ready_log = Rc::new(RefCell::new(Vec::new()));
        let (mut component, delegate) = make_component(Rc::clone(&ready_log));
        component.register("Test Component", &[2u8; SHA256_LENGTH]);
        let mut ready = delegate.borrow_mut().ready_callback.take().unwrap();
        drop(component);
        ready(Path::new("/install/dir"), "{}");
        assert!(ready_log.borrow().is_empty());
    }

    #[test]
    fn unregister_and_observers_forward_to_delegate() {
        let ready_log = Rc::new(RefCell::new(Vec::new()));
        let (mut component, delegate) = make_component(ready_log);
        component.register("Test Component", &[3u8; SHA256_LENGTH]);
        let observer = FakeObserver;
        component.add_observer(&observer);
        component.remove_observer(&observer);
        assert!(component.unregister());
        let delegate = delegate.borrow();
        assert_eq!(delegate.observers_added, 1);
        assert_eq!(delegate.observers_removed, 1);
        assert_eq!(delegate.unregistered, vec!["id-03".to_string()]);
    }
}
