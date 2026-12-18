// Copyright (c) 2019 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! Delegate محدّث المكونات — ترجمة حرفية إلى Rust من brave-core
//! (MPL 2.0)، commit `94b90e57081f23ad4fed2e803cd5f06a5708a85b`
//! (1.104.1)، الملفات:
//! - `components/brave_component_updater/browser/brave_component_updater_delegate.h`
//!   + `components/brave_component_updater/browser/brave_component_updater_delegate.cc`
//!
//! لا اختبار أصلي لهذه الوحدة في اللقطة؛ اختبارات أسفل الملف من
//! عندنا على سلوك الأصل كما هو.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `component_updater::ComponentUpdateService` و
//!   `component_updater::ComponentInstaller` (Chromium): حدود ربط
//!   بأسماء الأصل (`UnregisterComponent/AddObserver/
//!   RemoveObserver` و`ComponentInstaller::Register`). إنشاء
//!   الـinstaller يصل كمصنع حدّ ربط. (UPD-10)
//! - `base::ThreadPool::CreateSequencedTaskRunner({MayBlock(),
//!   TaskPriority::USER_BLOCKING, SKIP_ON_SHUTDOWN})` في منشئ
//!   الأصل: إنشاء الـtask runner عند حد الربط بهذه السمات،
//!   ويصل جاهزًا هنا. (UPD-10)
//! - `BraveOnDemandUpdater::GetInstance()` في الأصل يصل محقونًا
//!   هنا (`Arc`) حتى يُختبر بلا مفرد عام؛ الإنتاج يمرر
//!   `get_instance` نفسه عبر `Arc` غير مالك عند حد الربط أو
//!   يبنيه مرة واحدة. (UPD-13)
//! - عند تعطيل تحديث المكونات، `Register` في الأصل لا يفعل شيئًا
//!   والكولباكات تُدمَّر بلا استدعاء؛ هنا السلوك نفسه.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use crate::brave_component::{
    BraveComponentDelegate, ComponentObserver, GenerateIdFromHash, ReadyCallback,
    SequencedTaskRunner, SHA256_LENGTH,
};
use crate::brave_component_installer::BraveComponentInstallerPolicy;
use crate::brave_on_demand_updater::{do_nothing_callback, BraveOnDemandUpdater};
use crate::pref_service::PrefService;

/// حدّ ربط `component_updater::ComponentUpdateService` (Chromium)
/// بالدوال المستعملة في هذه الوحدة وبأسماء الأصل (UPD-10).
pub trait ComponentUpdateService {
    /// مقابل `ComponentUpdateService::UnregisterComponent`.
    fn unregister_component(&mut self, component_id: &str) -> bool;
    /// مقابل `ComponentUpdateService::AddObserver`.
    fn add_observer(&mut self, observer: &dyn ComponentObserver);
    /// مقابل `ComponentUpdateService::RemoveObserver`.
    fn remove_observer(&mut self, observer: &dyn ComponentObserver);
}

/// حدّ ربط `component_updater::ComponentInstaller` (Chromium):
/// في الأصل يُبنى من سياسة ثم `Register(cus, registered_callback)`
/// (UPD-10).
pub trait ComponentInstaller {
    /// مقابل `ComponentInstaller::Register`.
    fn register(
        &mut self,
        component_updater: &mut dyn ComponentUpdateService,
        registered_callback: Box<dyn FnOnce()>,
    );
}

/// مصنع حدّ ربط لبناء `ComponentInstaller` من سياسة Brave، مقابل
/// `base::MakeRefCounted<ComponentInstaller>(make_unique<...>)`
/// في الأصل.
pub type ComponentInstallerFactory =
    Box<dyn FnMut(BraveComponentInstallerPolicy) -> Box<dyn ComponentInstaller>>;

/// مقابل `brave_component_updater::BraveComponentUpdaterDelegate`
/// في الأصل.
pub struct BraveComponentUpdaterDelegate {
    component_updater: Rc<RefCell<dyn ComponentUpdateService>>,
    local_state: Rc<RefCell<dyn PrefService>>,
    locale: String,
    task_runner: Rc<dyn SequencedTaskRunner>,
    on_demand_updater: Arc<BraveOnDemandUpdater>,
    installer_factory: ComponentInstallerFactory,
    generate_id_from_hash: GenerateIdFromHash,
}

impl BraveComponentUpdaterDelegate {
    /// مقابل المنشئ في الأصل `(ComponentUpdateService* updater,
    /// PrefService* local_state, const std::string& locale)`، مع
    /// الـtask runner والمفرد والمصنع عند حدود الربط (رأس الملف).
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        component_updater: Rc<RefCell<dyn ComponentUpdateService>>,
        local_state: Rc<RefCell<dyn PrefService>>,
        locale: &str,
        task_runner: Rc<dyn SequencedTaskRunner>,
        on_demand_updater: Arc<BraveOnDemandUpdater>,
        installer_factory: ComponentInstallerFactory,
        generate_id_from_hash: GenerateIdFromHash,
    ) -> Self {
        Self {
            component_updater,
            local_state,
            locale: locale.to_string(),
            task_runner,
            on_demand_updater,
            installer_factory,
            generate_id_from_hash,
        }
    }

    // مقابل RegisterComponent الداخلي في الأصل.
    fn register_component(
        &mut self,
        name: &str,
        public_key_sha256: &[u8; SHA256_LENGTH],
        registered_callback: Box<dyn FnOnce()>,
        ready_callback: ReadyCallback,
    ) {
        let policy = BraveComponentInstallerPolicy::new(
            name,
            public_key_sha256,
            ready_callback,
            Rc::clone(&self.generate_id_from_hash),
        );
        let mut installer = (self.installer_factory)(policy);
        installer.register(
            &mut *self.component_updater.borrow_mut(),
            registered_callback,
        );
    }
}

impl BraveComponentDelegate for BraveComponentUpdaterDelegate {
    fn register(
        &mut self,
        component_name: &str,
        component_public_key_sha256: &[u8; SHA256_LENGTH],
        registered_callback: Box<dyn FnOnce()>,
        ready_callback: ReadyCallback,
    ) {
        if !self.on_demand_updater.is_component_update_disabled() {
            self.register_component(
                component_name,
                component_public_key_sha256,
                registered_callback,
                ready_callback,
            );
        }
        // عند التعطيل لا شيء يحدث والكولباكات تُدمَّر، كما الأصل.
    }

    fn unregister(&mut self, component_id: &str) -> bool {
        self.component_updater
            .borrow_mut()
            .unregister_component(component_id)
    }

    fn ensure_installed(&mut self, component_id: &str) {
        // BraveOnDemandUpdater::GetInstance()->EnsureInstalled(id)
        // بكولباك افتراضي DoNothing في الأصل.
        self.on_demand_updater
            .ensure_installed(component_id, do_nothing_callback());
    }

    fn add_observer(&mut self, observer: &dyn ComponentObserver) {
        self.component_updater.borrow_mut().add_observer(observer);
    }

    fn remove_observer(&mut self, observer: &dyn ComponentObserver) {
        self.component_updater
            .borrow_mut()
            .remove_observer(observer);
    }

    fn get_task_runner(&mut self) -> Rc<dyn SequencedTaskRunner> {
        Rc::clone(&self.task_runner)
    }

    fn locale(&self) -> &str {
        &self.locale
    }

    fn local_state(&mut self) -> Rc<RefCell<dyn PrefService>> {
        Rc::clone(&self.local_state)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::brave_component_installer::ComponentInstallerPolicy;
    use crate::brave_on_demand_updater::{Callback, OnDemandUpdater, Priority};
    use std::sync::Mutex;

    #[derive(Default)]
    struct FakeComponentUpdateService {
        unregistered: Vec<String>,
        observers_added: usize,
        observers_removed: usize,
    }

    impl ComponentUpdateService for FakeComponentUpdateService {
        fn unregister_component(&mut self, component_id: &str) -> bool {
            self.unregistered.push(component_id.to_string());
            true
        }
        fn add_observer(&mut self, _observer: &dyn ComponentObserver) {
            self.observers_added += 1;
        }
        fn remove_observer(&mut self, _observer: &dyn ComponentObserver) {
            self.observers_removed += 1;
        }
    }

    struct FakeInstaller {
        policy_name: String,
        log: Rc<RefCell<Vec<String>>>,
    }

    impl ComponentInstaller for FakeInstaller {
        fn register(
            &mut self,
            _component_updater: &mut dyn ComponentUpdateService,
            registered_callback: Box<dyn FnOnce()>,
        ) {
            self.log
                .borrow_mut()
                .push(format!("installer.register {}", self.policy_name));
            registered_callback();
        }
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

    #[derive(Default)]
    struct RecordingOnDemandUpdater {
        ensured: Mutex<Vec<String>>,
    }

    impl OnDemandUpdater for RecordingOnDemandUpdater {
        fn ensure_installed(&self, id: &str, callback: Callback) {
            self.ensured.lock().unwrap().push(id.to_string());
            callback(crate::brave_on_demand_updater::Error::None);
        }
        fn on_demand_update(&self, _id: &str, _priority: Priority, _callback: Callback) {}
    }

    struct FakeObserver;
    impl ComponentObserver for FakeObserver {}

    #[allow(clippy::type_complexity)]
    fn make_delegate(
        disabled: bool,
    ) -> (
        BraveComponentUpdaterDelegate,
        Rc<RefCell<FakeComponentUpdateService>>,
        Rc<RefCell<Vec<String>>>,
        Arc<RecordingOnDemandUpdater>,
    ) {
        let cus = Rc::new(RefCell::new(FakeComponentUpdateService::default()));
        let log = Rc::new(RefCell::new(Vec::new()));
        let installer_log = Rc::clone(&log);
        let installer_factory: ComponentInstallerFactory =
            Box::new(move |policy: BraveComponentInstallerPolicy| {
                Box::new(FakeInstaller {
                    policy_name: policy.get_name(),
                    log: Rc::clone(&installer_log),
                }) as Box<dyn ComponentInstaller>
            });
        let recording = Arc::new(RecordingOnDemandUpdater::default());
        let on_demand = Arc::new(BraveOnDemandUpdater::new());
        on_demand.register_on_demand_updater(
            disabled,
            Some(Arc::clone(&recording) as Arc<dyn OnDemandUpdater>),
            false,
        );
        let generate_id: GenerateIdFromHash =
            Rc::new(|_hash: &[u8; SHA256_LENGTH]| "id".to_string());
        let delegate = BraveComponentUpdaterDelegate::new(
            Rc::clone(&cus) as Rc<RefCell<dyn ComponentUpdateService>>,
            Rc::new(RefCell::new(FakePrefService)),
            "en-US",
            Rc::new(FakeTaskRunner),
            on_demand,
            installer_factory,
            generate_id,
        );
        (delegate, cus, log, recording)
    }

    #[test]
    fn register_builds_installer_when_enabled() {
        let (mut delegate, _cus, log, _recording) = make_delegate(false);
        let registered = Rc::new(RefCell::new(false));
        let registered_clone = Rc::clone(&registered);
        delegate.register(
            "Test Component",
            &[1u8; SHA256_LENGTH],
            Box::new(move || *registered_clone.borrow_mut() = true),
            Box::new(|_, _| {}),
        );
        assert_eq!(
            log.borrow().as_slice(),
            ["installer.register Test Component".to_string()]
        );
        assert!(*registered.borrow());
    }

    #[test]
    fn register_does_nothing_when_disabled() {
        let (mut delegate, _cus, log, _recording) = make_delegate(true);
        let registered = Rc::new(RefCell::new(false));
        let registered_clone = Rc::clone(&registered);
        delegate.register(
            "Test Component",
            &[1u8; SHA256_LENGTH],
            Box::new(move || *registered_clone.borrow_mut() = true),
            Box::new(|_, _| {}),
        );
        assert!(log.borrow().is_empty());
        assert!(!*registered.borrow());
    }

    #[test]
    fn forwards_unregister_observers_locale_and_ensure() {
        let (mut delegate, cus, _log, recording) = make_delegate(false);
        assert!(delegate.unregister("id1"));
        let observer = FakeObserver;
        delegate.add_observer(&observer);
        delegate.remove_observer(&observer);
        assert_eq!(delegate.locale(), "en-US");
        delegate.ensure_installed("id1");
        let cus = cus.borrow();
        assert_eq!(cus.unregistered, vec!["id1".to_string()]);
        assert_eq!(cus.observers_added, 1);
        assert_eq!(cus.observers_removed, 1);
        assert_eq!(
            recording.ensured.lock().unwrap().as_slice(),
            ["id1".to_string()]
        );
    }
}
