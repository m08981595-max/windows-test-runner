// Copyright (c) 2019 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! خدمة ملفات البيانات المحلية ومراقبوها — ترجمة حرفية إلى Rust
//! من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)، الملفات:
//! - `components/brave_component_updater/browser/local_data_files_service.h`
//!   + `components/brave_component_updater/browser/local_data_files_service.cc`
//! - `components/brave_component_updater/browser/local_data_files_observer.h`
//!   + `components/brave_component_updater/browser/local_data_files_observer.cc`
//!
//! تعليق الأصل على المراقب: `DEPRECATED: Create individual
//! component installers instead.` وعلى الخدمة: المكوّن المسؤول عن
//! تفويض الوصول لملفات DAT مختلفة مثل حماية التتبع.
//!
//! لا اختبار أصلي لهذه الوحدة في اللقطة؛ اختبارات أسفل الملف من
//! عندنا على سلوك الأصل كما هو.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `base::ObserverList<LocalDataFilesObserver>::Unchecked` و
//!   `base::ScopedObservation` (Chromium): قائمة مراجع ضعيفة
//!   `Weak`؛ المراقب المدمَّر يُزال تلقائيًا عند الإشعار التالي،
//!   وهو السلوك المرئي نفسه لـ`ScopedObservation`. ترتيب الإشعار
//!   ترتيب الإضافة كما في الأصل.
//! - وراثة `LocalDataFilesService : public BraveComponent` ممثلة
//!   بالاحتواء؛ تجاوز `OnComponentReady` معالج جاهزية يبث
//!   للمراقبين كما في الأصل.
//! - المنشئ المحمي للمراقب في الأصل (أصدقاء محددون) لا مقابل
//!   له في Rust؛ أي تنفيذ للـtrait يمكنه التسجيل. (UPD-12)

use std::cell::RefCell;
use std::path::Path;
use std::rc::{Rc, Weak};

use crate::brave_component::{
    BraveComponent, BraveComponentDelegate, ComponentObserver, GenerateIdFromHash,
    OnComponentReady, SequencedTaskRunner, SHA256_LENGTH,
};

/// `kLocalDataFilesComponentName` في الأصل حرفيًا.
pub const LOCAL_DATA_FILES_COMPONENT_NAME: &str = "Brave Local Data Updater";

/// `kLocalDataFilesComponentPublicKeySHA256` في الأصل حرفيًا
/// بترتيب بايتاته.
pub const LOCAL_DATA_FILES_COMPONENT_PUBLIC_KEY_SHA256: [u8; SHA256_LENGTH] = [
    0x05, 0x0b, 0x0a, 0xfb, 0x55, 0xdd, 0xdb, 0xad, 0x29, 0x71, 0xc0, 0x79, 0x59, 0x7c, 0xba, 0x0b,
    0xd5, 0xac, 0x2b, 0x73, 0xca, 0xfc, 0xb5, 0x14, 0xfa, 0xb3, 0x3d, 0x16, 0x60, 0xa7, 0x9a, 0xaa,
];

/// مقابل `brave_component_updater::LocalDataFilesObserver` في
/// الأصل.
pub trait LocalDataFilesObserver {
    /// مقابل `OnComponentReady` المجردة في الأصل.
    fn on_component_ready(&self, component_id: &str, install_dir: &Path, manifest: &str);

    /// مقابل `OnLocalDataFilesServiceDestroyed` في الأصل: افتراضيًا
    /// يصفّر المرجع للخدمة؛ هنا لا مرجع محفوظ في الـtrait،
    /// والتجاوز اختياري كما في الأصل.
    fn on_local_data_files_service_destroyed(&self) {}
}

type Observers = Rc<RefCell<Vec<Weak<dyn LocalDataFilesObserver>>>>;

/// مقابل `brave_component_updater::LocalDataFilesService` في
/// الأصل.
pub struct LocalDataFilesService<D: BraveComponentDelegate + 'static> {
    component: BraveComponent<D>,
    initialized: bool,
    observers: Observers,
}

impl<D: BraveComponentDelegate + 'static> LocalDataFilesService<D> {
    /// مقابل المنشئ في الأصل `explicit LocalDataFilesService(
    /// BraveComponent::Delegate* delegate)`، مع دالة توليد
    /// المعرّف عند حد الربط (UPD-09).
    pub fn new(delegate: Rc<RefCell<D>>, generate_id_from_hash: GenerateIdFromHash) -> Self {
        let observers: Observers = Rc::new(RefCell::new(Vec::new()));
        let weak_observers = Rc::downgrade(&observers);
        // OnComponentReady في الأصل: بث لكل المراقبين بالترتيب.
        let handler: OnComponentReady = Box::new(
            move |component_id: &str, install_dir: &Path, manifest: &str| {
                if let Some(observers) = weak_observers.upgrade() {
                    notify_observers(&observers, component_id, install_dir, manifest);
                }
            },
        );
        Self {
            component: BraveComponent::new(delegate, generate_id_from_hash, handler),
            initialized: false,
            observers,
        }
    }

    /// مقابل `Start()` في الأصل: تسجيل مرة واحدة، و`true` دائمًا.
    pub fn start(&mut self) -> bool {
        if self.initialized {
            return true;
        }
        self.component.register(
            LOCAL_DATA_FILES_COMPONENT_NAME,
            &LOCAL_DATA_FILES_COMPONENT_PUBLIC_KEY_SHA256,
        );
        self.initialized = true;
        true
    }

    /// مقابل `IsInitialized()` في الأصل.
    pub fn is_initialized(&self) -> bool {
        self.initialized
    }

    /// مقابل `AddObserver` في الأصل.
    pub fn add_observer(&mut self, observer: &Rc<dyn LocalDataFilesObserver>) {
        self.observers.borrow_mut().push(Rc::downgrade(observer));
    }

    /// مقابل `RemoveObserver` في الأصل.
    pub fn remove_observer(&mut self, observer: &Rc<dyn LocalDataFilesObserver>) {
        let weak = Rc::downgrade(observer);
        self.observers
            .borrow_mut()
            .retain(|candidate| !Weak::ptr_eq(candidate, &weak));
    }

    // دوال `BraveComponent` العامة الموروثة في الأصل
    // (`LocalDataFilesService : public BraveComponent`)،
    // أضافتها المراجعة R4 حتى لا تضيع قدرة بالاحتواء:

    /// مقابل `BraveComponent::Unregister` الموروثة.
    pub fn unregister(&mut self) -> bool {
        self.component.unregister()
    }

    /// مقابل `BraveComponent::GetTaskRunner` الموروثة.
    pub fn get_task_runner(&mut self) -> Rc<dyn SequencedTaskRunner> {
        self.component.get_task_runner()
    }

    /// مقابل `BraveComponent::AddObserver(ComponentObserver*)`
    /// الموروثة؛ في الأصل تُميَّز عن `AddObserver` الخاصة
    /// بنوع الوسيط، وهنا بالاسم.
    pub fn add_component_observer(&mut self, observer: &dyn ComponentObserver) {
        self.component.add_observer(observer);
    }

    /// مقابل `BraveComponent::RemoveObserver(ComponentObserver*)`
    /// الموروثة.
    pub fn remove_component_observer(&mut self, observer: &dyn ComponentObserver) {
        self.component.remove_observer(observer);
    }
}

impl<D: BraveComponentDelegate + 'static> Drop for LocalDataFilesService<D> {
    /// مقابل المدمّر في الأصل: إشعار كل المراقبين بتدمير الخدمة.
    fn drop(&mut self) {
        let observers: Vec<Rc<dyn LocalDataFilesObserver>> = self
            .observers
            .borrow()
            .iter()
            .filter_map(Weak::upgrade)
            .collect();
        for observer in observers {
            observer.on_local_data_files_service_destroyed();
        }
    }
}

fn notify_observers(observers: &Observers, component_id: &str, install_dir: &Path, manifest: &str) {
    // جمع الأحياء بترتيب الإضافة وتقليم المدمَّرين (ScopedObservation
    // في الأصل يزيلهم عند تدميرهم).
    let live: Vec<Rc<dyn LocalDataFilesObserver>> = {
        let mut list = observers.borrow_mut();
        list.retain(|weak| weak.strong_count() > 0);
        list.iter().filter_map(Weak::upgrade).collect()
    };
    for observer in live {
        observer.on_component_ready(component_id, install_dir, manifest);
    }
}

/// مقابل `LocalDataFilesServiceFactory(delegate)` في الأصل.
pub fn local_data_files_service_factory<D: BraveComponentDelegate + 'static>(
    delegate: Rc<RefCell<D>>,
    generate_id_from_hash: GenerateIdFromHash,
) -> Box<LocalDataFilesService<D>> {
    Box::new(LocalDataFilesService::new(delegate, generate_id_from_hash))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::brave_component::{ComponentObserver, ReadyCallback, SequencedTaskRunner};
    use crate::pref_service::PrefService;
    use std::path::PathBuf;

    #[derive(Default)]
    struct FakeDelegate {
        registered: Vec<(String, [u8; SHA256_LENGTH])>,
        ready_callback: Option<ReadyCallback>,
        unregistered: Vec<String>,
        component_observers_added: usize,
        component_observers_removed: usize,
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
            _registered_callback: Box<dyn FnOnce()>,
            ready_callback: ReadyCallback,
        ) {
            self.registered
                .push((component_name.to_string(), *component_public_key_sha256));
            self.ready_callback = Some(ready_callback);
        }
        fn unregister(&mut self, component_id: &str) -> bool {
            self.unregistered.push(component_id.to_string());
            true
        }
        fn ensure_installed(&mut self, _component_id: &str) {}
        fn add_observer(&mut self, _observer: &dyn ComponentObserver) {
            self.component_observers_added += 1;
        }
        fn remove_observer(&mut self, _observer: &dyn ComponentObserver) {
            self.component_observers_removed += 1;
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

    #[derive(Default)]
    struct RecordingObserver {
        ready: RefCell<Vec<(String, PathBuf, String)>>,
        destroyed: RefCell<usize>,
    }

    impl LocalDataFilesObserver for RecordingObserver {
        fn on_component_ready(&self, component_id: &str, install_dir: &Path, manifest: &str) {
            self.ready.borrow_mut().push((
                component_id.to_string(),
                install_dir.to_path_buf(),
                manifest.to_string(),
            ));
        }
        fn on_local_data_files_service_destroyed(&self) {
            *self.destroyed.borrow_mut() += 1;
        }
    }

    fn make_service() -> (
        LocalDataFilesService<FakeDelegate>,
        Rc<RefCell<FakeDelegate>>,
    ) {
        let delegate = Rc::new(RefCell::new(FakeDelegate::default()));
        // دالة حدّ ربط للاختبار فقط (UPD-09).
        let generate_id: GenerateIdFromHash =
            Rc::new(|_hash: &[u8; SHA256_LENGTH]| "local-data-id".to_string());
        (
            LocalDataFilesService::new(Rc::clone(&delegate), generate_id),
            delegate,
        )
    }

    #[test]
    fn start_registers_once_with_original_name_and_key() {
        let (mut service, delegate) = make_service();
        assert!(!service.is_initialized());
        assert!(service.start());
        assert!(service.is_initialized());
        assert!(service.start());
        assert_eq!(
            delegate.borrow().registered,
            vec![(
                "Brave Local Data Updater".to_string(),
                LOCAL_DATA_FILES_COMPONENT_PUBLIC_KEY_SHA256
            )]
        );
    }

    #[test]
    fn ready_notifies_observers_in_order_and_destroy_notifies() {
        let (mut service, delegate) = make_service();
        let first = Rc::new(RecordingObserver::default());
        let second = Rc::new(RecordingObserver::default());
        service.add_observer(&(Rc::clone(&first) as Rc<dyn LocalDataFilesObserver>));
        service.add_observer(&(Rc::clone(&second) as Rc<dyn LocalDataFilesObserver>));
        service.start();
        let mut ready = delegate.borrow_mut().ready_callback.take().unwrap();
        ready(Path::new("/install"), "{\"name\":\"dat\"}");
        for observer in [&first, &second] {
            assert_eq!(
                observer.ready.borrow().as_slice(),
                [(
                    "local-data-id".to_string(),
                    PathBuf::from("/install"),
                    "{\"name\":\"dat\"}".to_string()
                )]
            );
        }
        drop(service);
        assert_eq!(*first.destroyed.borrow(), 1);
        assert_eq!(*second.destroyed.borrow(), 1);
    }

    #[test]
    fn inherited_brave_component_methods_forward() {
        // دوال BraveComponent العامة الموروثة (مراجعة R4).
        struct FakeComponentObserver;
        impl ComponentObserver for FakeComponentObserver {}
        let (mut service, delegate) = make_service();
        service.start();
        let observer = FakeComponentObserver;
        service.add_component_observer(&observer);
        service.remove_component_observer(&observer);
        let _task_runner = service.get_task_runner();
        assert!(service.unregister());
        let delegate = delegate.borrow();
        assert_eq!(delegate.component_observers_added, 1);
        assert_eq!(delegate.component_observers_removed, 1);
        assert_eq!(delegate.unregistered, vec!["local-data-id".to_string()]);
    }

    #[test]
    fn removed_observer_is_not_notified() {
        let (mut service, delegate) = make_service();
        let observer = Rc::new(RecordingObserver::default());
        let observer_dyn = Rc::clone(&observer) as Rc<dyn LocalDataFilesObserver>;
        service.add_observer(&observer_dyn);
        service.remove_observer(&observer_dyn);
        service.start();
        let mut ready = delegate.borrow_mut().ready_callback.take().unwrap();
        ready(Path::new("/install"), "{}");
        assert!(observer.ready.borrow().is_empty());
    }
}
