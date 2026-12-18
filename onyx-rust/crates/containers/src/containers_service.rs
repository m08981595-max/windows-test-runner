// Copyright (c) 2026 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! Containers service مكوّن containers — ترجمة حرفية إلى Rust
//! من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفات:
//! - `components/containers/core/browser/containers_service.h`
//! - `components/containers/core/browser/containers_service.cc`
//!
//! حدود الربط (عيبا CONT-01/CONT-06): `KeyedService` و
//! `PrefChangeRegistrar` (يُستدعى `on_synced_containers_changed`
//! صراحة عند تغير قائمة الـprefs) و`WeakPtrFactory` (يقابله
//! علم shutdown يجعل الـcallbacks المؤجلة لا-عمل) وcallbacks
//! الـDelegate غير المتزامنة (تقابلها قيم `Option`: `None`
//! تأجيل حتى يستدعي الربط `on_referenced_container_ids_ready`/
//! `on_container_storage_deleted`) ومداخل إنشاء الحاوية
//! المؤقتة. `base::flat_set` يقابله `BTreeSet` بترتيبه.
//! مواضع CHECK الخمسة إيقاف فوري باختبار should_panic لكل
//! موضع، و`LOG(WARNING)` يقابله `log_line` بنفس النص.
//! اختبارات `containers_service_unittest.cc` منعكسة بنفس
//! البيانات والترتيب في آخر الملف.

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::rc::Rc;

use crate::bounds::{log_line, PrefService};
use crate::container_specifier::{ContainerId, ContainerName, ContainerSpecifier};
use crate::containers_service_observer::ContainersServiceObserver;
use crate::mojom::{Container, NewTabTarget};
use crate::pref_names;
use crate::prefs;
use crate::temporary_container::{
    create_temporary_container, is_temporary_container_id, TemporaryContainerInputs,
};
use crate::unknown_container::create_unknown_container;

/// `ContainersService::Delegate`: Returns the container ids
/// referenced by tab restore, session service and currently
/// opened tabs / Deletes the storage for the container with
/// the given id. `None` يعني callback مؤجلًا في نموذج الربط.
pub trait ContainersServiceDelegate {
    fn get_referenced_container_ids(&mut self) -> Option<BTreeSet<String>>;
    fn delete_container_storage(&mut self, id: &str) -> Option<bool>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum OrphanedContainersCleanupState {
    Idle,
    DiscoveringOrphans,
    RemovingOrphans,
}

/// Handles container-related operations.
pub struct ContainersService {
    containers_feature_enabled: bool,
    is_off_the_record: bool,
    delegate: Option<Box<dyn ContainersServiceDelegate>>,
    observers: Vec<Rc<RefCell<dyn ContainersServiceObserver>>>,
    orphaned_cleanup_state: OrphanedContainersCleanupState,
    orphaned_containers_pending_removal: BTreeSet<String>,
    confined_container_ids: BTreeSet<String>,
    temporary_container_inputs: Box<dyn FnMut() -> TemporaryContainerInputs>,
    shutdown: bool,
}

impl ContainersService {
    /// `ContainersService(PrefService* prefs, bool
    /// is_off_the_record, std::unique_ptr<Delegate> delegate)`:
    /// `prefs_(CHECK_DEREF(prefs))` و`CHECK(delegate_)` ثم
    /// تسجيل مراقب قائمة الحاويات (حد ربط) وجدولة تنظيف
    /// اليتامى فورًا كما الأصل.
    pub fn new(
        prefs: Option<&mut PrefService>,
        is_off_the_record: bool,
        delegate: Option<Box<dyn ContainersServiceDelegate>>,
        containers_feature_enabled: bool,
        temporary_container_inputs: Box<dyn FnMut() -> TemporaryContainerInputs>,
    ) -> Self {
        let Some(prefs) = prefs else {
            panic!("CHECK failed: CHECK_DEREF(prefs)");
        };
        if delegate.is_none() {
            panic!("CHECK failed: delegate_");
        }
        let mut service = Self {
            containers_feature_enabled,
            is_off_the_record,
            delegate,
            observers: Vec::new(),
            orphaned_cleanup_state: OrphanedContainersCleanupState::Idle,
            orphaned_containers_pending_removal: BTreeSet::new(),
            confined_container_ids: BTreeSet::new(),
            temporary_container_inputs,
            shutdown: false,
        };
        service.schedule_orphaned_containers_cleanup(prefs);
        service
    }

    /// `Shutdown()`: إبطال WeakPtrs وإزالة مراقب الـprefs
    /// وإسقاط الـdelegate.
    pub fn shutdown(&mut self) {
        self.shutdown = true;
        self.delegate = None;
    }

    pub fn add_observer(&mut self, observer: Rc<RefCell<dyn ContainersServiceObserver>>) {
        self.observers.push(observer);
    }

    pub fn remove_observer(&mut self, observer: &Rc<RefCell<dyn ContainersServiceObserver>>) {
        self.observers
            .retain(|candidate| !Rc::ptr_eq(candidate, observer));
    }

    /// Caches a used-container snapshot: synced metadata when
    /// the id exists in the synced list, otherwise a placeholder
    /// from `CreateUnknownContainer`.
    pub fn mark_container_used(&mut self, prefs: &mut PrefService, container_id: &str) {
        if container_id.is_empty() {
            panic!("CHECK failed: !container_id.empty()");
        }
        if prefs::has_locally_used_container_in_prefs(
            self.containers_feature_enabled,
            prefs,
            container_id,
        ) {
            return;
        }
        let container =
            prefs::get_container_from_prefs(self.containers_feature_enabled, prefs, container_id)
                .unwrap_or_else(|| create_unknown_container(container_id));
        prefs::set_locally_used_container_to_prefs(
            self.containers_feature_enabled,
            Some(&container),
            prefs,
        );
    }

    /// Creates a temporary container and persists it locally.
    /// Uses `name` when given, otherwise generates one. Unlike
    /// `GetOrCreateTemporaryContainerByName`, always creates a
    /// new container, so the name need not be unique.
    pub fn create_and_persist_temporary_container(
        &mut self,
        prefs: &mut PrefService,
        name: Option<&str>,
    ) -> Container {
        let inputs = (self.temporary_container_inputs)();
        let container = create_temporary_container(name, &inputs);
        prefs::set_locally_used_container_to_prefs(
            self.containers_feature_enabled,
            Some(&container),
            prefs,
        );
        container
    }

    /// Returns the temporary container named `name`, creating
    /// and persisting it if there isn't one yet. Containers that
    /// aren't temporary are never returned, so a synced container
    /// sharing the name doesn't turn a request for a temporary
    /// container into a regular one. `name` must not be empty;
    /// use `CreateAndPersistTemporaryContainer` to get a
    /// generated name.
    pub fn get_or_create_temporary_container_by_name(
        &mut self,
        prefs: &mut PrefService,
        name: &str,
    ) -> Container {
        if name.is_empty() {
            panic!("CHECK failed: !name.empty()");
        }
        // Temporary containers are never synced, so only the
        // locally used list is searched.
        for container in
            prefs::get_locally_used_containers_from_prefs(self.containers_feature_enabled, prefs)
        {
            if container.name == name && is_temporary_container_id(&container.id) {
                return container;
            }
        }
        let inputs = (self.temporary_container_inputs)();
        let container = create_temporary_container(Some(name), &inputs);
        prefs::set_locally_used_container_to_prefs(
            self.containers_feature_enabled,
            Some(&container),
            prefs,
        );
        container
    }

    /// Returns the runtime container with the given `id`.
    /// Runtime containers are containers that are currently in
    /// use by the user. This can be a synced container or a
    /// removed, but still used container.
    pub fn get_runtime_container_by_id(&self, prefs: &PrefService, id: &str) -> Option<Container> {
        if let Some(container) =
            prefs::get_container_from_prefs(self.containers_feature_enabled, prefs, id)
        {
            return Some(container);
        }
        if let Some(container) =
            prefs::get_locally_used_container_from_prefs(self.containers_feature_enabled, prefs, id)
        {
            return Some(container);
        }
        None
    }

    /// Returns the runtime container with the given `name`.
    pub fn get_runtime_container_by_name(
        &self,
        prefs: &PrefService,
        name: &str,
    ) -> Option<Container> {
        if let Some(container) =
            prefs::get_containers_from_prefs(self.containers_feature_enabled, prefs)
                .into_iter()
                .find(|container| container.name == name)
        {
            return Some(container);
        }
        prefs::get_locally_used_containers_from_prefs(self.containers_feature_enabled, prefs)
            .into_iter()
            .find(|container| container.name == name)
    }

    /// Returns the list of user-editable containers.
    pub fn get_containers(&self, prefs: &PrefService) -> Vec<Container> {
        prefs::get_containers_from_prefs(self.containers_feature_enabled, prefs)
    }

    /// Returns ids of containers that have been used in this
    /// profile. Empty while orphaned-container cleanup is
    /// discovering candidates.
    pub fn get_used_container_ids(&self, prefs: &PrefService) -> Vec<String> {
        if self.orphaned_cleanup_state == OrphanedContainersCleanupState::DiscoveringOrphans {
            return Vec::new();
        }
        let mut used_ids: Vec<String> =
            prefs::get_locally_used_containers_from_prefs(self.containers_feature_enabled, prefs)
                .into_iter()
                .map(|c| c.id)
                .collect();
        if self.orphaned_cleanup_state == OrphanedContainersCleanupState::RemovingOrphans {
            used_ids.retain(|id| !self.orphaned_containers_pending_removal.contains(id));
        }
        used_ids
    }

    /// Marks the container with `id` as confined: its tabs must
    /// stay in it, so features that move a navigation to another
    /// container, such as Traffic Control, leave them alone.
    /// Held in memory only, until the container's storage is
    /// deleted.
    pub fn set_container_confined(&mut self, id: &str) {
        if id.is_empty() {
            panic!("CHECK failed: !id.empty()");
        }
        self.confined_container_ids.insert(id.to_string());
    }

    /// Whether `id` is confined.
    pub fn is_container_confined(&self, id: &str) -> bool {
        self.confined_container_ids.contains(id)
    }

    /// Whether the Containers controls (menus, management UI)
    /// should be shown.
    pub fn should_show_container_controls(&self, prefs: &PrefService) -> bool {
        prefs.get_boolean(pref_names::CONTAINERS_ENABLED)
    }

    /// The user's "open new tabs in" choice
    /// (prefs::kNewTabTarget); null means no container. A
    /// container_id target is cleared whenever that container
    /// leaves the synced list, but callers must still resolve it
    /// (GetContainerIdFromContainerSpecifier) rather than trust
    /// it.
    pub fn get_new_tab_target(&self, prefs: &PrefService) -> Option<NewTabTarget> {
        prefs::get_new_tab_target_from_prefs(self.containers_feature_enabled, prefs)
    }

    /// Returns the container id for the given container
    /// specifier.
    pub fn get_container_id_from_container_specifier(
        &self,
        prefs: &PrefService,
        container_specifier: &ContainerSpecifier,
    ) -> Option<String> {
        match container_specifier {
            ContainerSpecifier::Id(ContainerId(value)) => {
                if let Some(runtime_container) = self.get_runtime_container_by_id(prefs, value) {
                    return Some(runtime_container.id);
                }
                log_line(&format!("Container with id {value} not found"));
            }
            ContainerSpecifier::Name(ContainerName(value)) => {
                if let Some(runtime_container) = self.get_runtime_container_by_name(prefs, value) {
                    return Some(runtime_container.id);
                }
                log_line(&format!("Container with name {value} not found"));
            }
            ContainerSpecifier::Monostate => {}
        }
        None
    }

    pub fn schedule_orphaned_containers_cleanup_for_testing(&mut self, prefs: &mut PrefService) {
        self.schedule_orphaned_containers_cleanup(prefs);
    }

    /// Called when the synced containers list changes
    /// (PrefChangeRegistrar في الأصل؛ حد ربط CONT-01).
    pub fn on_synced_containers_changed(&mut self, prefs: &mut PrefService) {
        self.refresh_locally_used_containers_from_synced_list(prefs);
        self.clear_new_tab_target_if_container_removed(prefs);
        for observer in &self.observers {
            observer.borrow_mut().on_containers_list_changed();
        }
    }

    /// Refreshes used-container snapshots from the synced
    /// containers list so they do not stay stale (names, icons,
    /// etc.). This is called when the synced containers list
    /// changes.
    fn refresh_locally_used_containers_from_synced_list(&mut self, prefs: &mut PrefService) {
        for used_container in
            prefs::get_locally_used_containers_from_prefs(self.containers_feature_enabled, prefs)
        {
            if let Some(container) = prefs::get_container_from_prefs(
                self.containers_feature_enabled,
                prefs,
                &used_container.id,
            ) {
                prefs::set_locally_used_container_to_prefs(
                    self.containers_feature_enabled,
                    Some(&container),
                    prefs,
                );
            } else {
                // A container may be absent from the synced list
                // if it was deleted. We don't remove the
                // used-container snapshot in this case here. It
                // will be removed with a separate cleanup logic
                // later.
            }
        }
    }

    /// Drops the new-tab target when its container is no longer
    /// in the synced list. Called when the synced containers
    /// list changes.
    fn clear_new_tab_target_if_container_removed(&mut self, prefs: &mut PrefService) {
        let target = prefs::get_new_tab_target_from_prefs(self.containers_feature_enabled, prefs);
        let Some(target) = target else {
            return;
        };
        let Some(container_id) = target.container_id() else {
            return;
        };
        if prefs::get_container_from_prefs(self.containers_feature_enabled, prefs, container_id)
            .is_some()
        {
            return;
        }
        prefs::set_new_tab_target_to_prefs(self.containers_feature_enabled, None, prefs);
    }

    /// Schedules the cleanup of orphaned containers. Orphaned
    /// containers are containers that are not referenced by any
    /// tab restore or session service.
    fn schedule_orphaned_containers_cleanup(&mut self, prefs: &mut PrefService) {
        if self.is_off_the_record {
            return;
        }
        if self.orphaned_cleanup_state != OrphanedContainersCleanupState::Idle {
            return;
        }
        // بعد Shutdown أسقط الأصل الـdelegate؛ استدعاء الجدولة
        // بعده سلوك غير معرف في الأصل فلا يُخترع إيقاف هنا.
        if self.shutdown {
            return;
        }
        let mut should_cleanup = false;
        // Check if any locally used container is not referenced
        // by the synced containers list. If so, schedule the
        // cleanup.
        let synced_containers =
            prefs::get_containers_from_prefs(self.containers_feature_enabled, prefs);
        for locally_used_container in
            prefs::get_locally_used_containers_from_prefs(self.containers_feature_enabled, prefs)
        {
            if synced_containers
                .iter()
                .any(|c| c.id == locally_used_container.id)
            {
                continue;
            }
            should_cleanup = true;
            break;
        }
        // If any locally used container is not referenced by the
        // synced containers list, schedule the cleanup.
        if should_cleanup {
            self.orphaned_cleanup_state = OrphanedContainersCleanupState::DiscoveringOrphans;
            let mut delegate = self.delegate.take();
            let referenced = delegate
                .as_mut()
                .and_then(|d| d.get_referenced_container_ids());
            self.delegate = delegate;
            if let Some(referenced) = referenced {
                self.on_referenced_container_ids_ready(prefs, &referenced);
            }
        }
    }

    /// Called when the container ids referenced by the current
    /// profile are ready (callback الـdelegate في الأصل).
    pub fn on_referenced_container_ids_ready(
        &mut self,
        prefs: &mut PrefService,
        referenced_container_ids: &BTreeSet<String>,
    ) {
        if self.shutdown {
            return;
        }
        let synced_containers =
            prefs::get_containers_from_prefs(self.containers_feature_enabled, prefs);
        for locally_used_container in
            prefs::get_locally_used_containers_from_prefs(self.containers_feature_enabled, prefs)
        {
            let id = locally_used_container.id;
            if synced_containers.iter().any(|c| c.id == id)
                || referenced_container_ids.contains(&id)
            {
                continue;
            }
            self.orphaned_containers_pending_removal.insert(id.clone());
            let mut delegate = self.delegate.take();
            let deleted = delegate
                .as_mut()
                .and_then(|d| d.delete_container_storage(&id));
            self.delegate = delegate;
            if let Some(success) = deleted {
                self.on_container_storage_deleted(prefs, &id, success);
            }
        }
        if self.orphaned_containers_pending_removal.is_empty() {
            self.orphaned_cleanup_state = OrphanedContainersCleanupState::Idle;
        } else {
            self.orphaned_cleanup_state = OrphanedContainersCleanupState::RemovingOrphans;
        }
    }

    /// Called when the storage for the container with the given
    /// id is deleted (callback الـdelegate في الأصل).
    pub fn on_container_storage_deleted(
        &mut self,
        prefs: &mut PrefService,
        id: &str,
        success: bool,
    ) {
        if self.shutdown {
            return;
        }
        self.orphaned_containers_pending_removal.remove(id);
        if self.orphaned_containers_pending_removal.is_empty() {
            self.orphaned_cleanup_state = OrphanedContainersCleanupState::Idle;
        }
        if !success {
            log_line(&format!(
                "Failed to delete container storage for {id} will retry on next launch"
            ));
            return;
        }
        self.confined_container_ids.remove(id);
        // If the container did not reappear in the synced
        // containers list, remove the used-container snapshot
        // from the prefs to forget about it forever.
        if prefs::get_container_from_prefs(self.containers_feature_enabled, prefs, id).is_none() {
            prefs::remove_locally_used_container_from_prefs(
                self.containers_feature_enabled,
                id,
                prefs,
            );
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::bounds::{SK_COLOR_GREEN, SK_COLOR_RED};
    use crate::containers_test_utils::{
        expect_container, expect_container_with, make_container, make_container_with,
        set_containers_enabled, MockContainersServiceDelegate,
    };
    use crate::mojom::Icon;
    use crate::prefs::tests::registered_prefs;
    use crate::temporary_container::is_temporary_container_id;
    use crate::temporary_container::tests::inputs;
    use crate::unknown_container::UNKNOWN_CONTAINER_BACKGROUND_COLOR;
    use std::cell::Cell;

    /// بديل حدودي لمولّد مداخل الحاوية المؤقتة: UUID متزايد
    /// فتبقى المعرفات فريدة كما UUID العشوائي في الأصل.
    pub(crate) fn temporary_inputs() -> Box<dyn FnMut() -> TemporaryContainerInputs> {
        let counter = Cell::new(0u32);
        Box::new(move || {
            let n = counter.get();
            counter.set(n + 1);
            inputs(&format!("550e8400-e29b-41d4-a716-44665544{n:04}"))
        })
    }

    pub(crate) struct Fixture {
        pub(crate) prefs: PrefService,
        pub(crate) delegate: Rc<RefCell<MockContainersServiceDelegate>>,
        pub(crate) service: ContainersService,
    }

    struct SharedDelegate(Rc<RefCell<MockContainersServiceDelegate>>);
    impl ContainersServiceDelegate for SharedDelegate {
        fn get_referenced_container_ids(&mut self) -> Option<BTreeSet<String>> {
            self.0.borrow_mut().get_referenced_container_ids()
        }
        fn delete_container_storage(&mut self, id: &str) -> Option<bool> {
            self.0.borrow_mut().delete_container_storage(id)
        }
    }

    /// `ContainersServiceTest::SetUp`: feature مفعلة، prefs
    /// مسجلة، خدمة بـdelegate وهمي.
    pub(crate) fn fixture() -> Fixture {
        let mut prefs = registered_prefs();
        let delegate = Rc::new(RefCell::new(MockContainersServiceDelegate::default()));
        let service = ContainersService::new(
            Some(&mut prefs),
            false,
            Some(Box::new(SharedDelegate(delegate.clone()))),
            true,
            temporary_inputs(),
        );
        Fixture {
            prefs,
            delegate,
            service,
        }
    }

    /// محاكاة PrefChangeRegistrar: كتابة القائمة ثم إشعار
    /// الخدمة كما يفعل الأصل عند تغير الـpref.
    fn set_synced(f: &mut Fixture, containers: &[Container]) {
        prefs::set_containers_to_prefs(true, containers, &mut f.prefs);
        f.service.on_synced_containers_changed(&mut f.prefs);
    }

    #[test]
    fn get_runtime_container_by_id() {
        let mut f = fixture();
        let container = make_container("container-id", "Personal");
        set_synced(&mut f, &[container]);
        let runtime = f
            .service
            .get_runtime_container_by_id(&f.prefs, "container-id");
        expect_container(runtime.as_ref(), "container-id", "Personal");
        assert!(f
            .service
            .get_runtime_container_by_id(&f.prefs, "non-existent-container-id")
            .is_none());
    }

    #[test]
    fn get_runtime_container_by_name() {
        let mut f = fixture();
        set_synced(&mut f, &[make_container("container-id", "Work")]);
        let runtime = f.service.get_runtime_container_by_name(&f.prefs, "Work");
        expect_container(runtime.as_ref(), "container-id", "Work");
        assert!(f
            .service
            .get_runtime_container_by_name(&f.prefs, "non-existent-name")
            .is_none());
    }

    #[test]
    fn get_runtime_container_by_name_falls_back_to_used() {
        let mut f = fixture();
        set_synced(&mut f, &[]);
        prefs::set_locally_used_container_to_prefs(
            true,
            Some(&make_container("cached-id", "CachedName")),
            &mut f.prefs,
        );
        let runtime = f
            .service
            .get_runtime_container_by_name(&f.prefs, "CachedName");
        expect_container(runtime.as_ref(), "cached-id", "CachedName");
    }

    #[test]
    fn get_container_id_from_specifier_by_id() {
        let mut f = fixture();
        set_synced(&mut f, &[make_container("container-id", "Work")]);
        assert_eq!(
            f.service.get_container_id_from_container_specifier(
                &f.prefs,
                &ContainerSpecifier::Id(ContainerId("container-id".to_string()))
            ),
            Some("container-id".to_string())
        );
    }

    #[test]
    fn get_container_id_from_specifier_by_name() {
        let mut f = fixture();
        set_synced(&mut f, &[make_container("container-id", "Shopping")]);
        assert_eq!(
            f.service.get_container_id_from_container_specifier(
                &f.prefs,
                &ContainerSpecifier::Name(ContainerName("Shopping".to_string()))
            ),
            Some("container-id".to_string())
        );
    }

    #[test]
    fn get_container_id_from_specifier_not_found() {
        let mut f = fixture();
        set_synced(&mut f, &[]);
        assert!(f
            .service
            .get_container_id_from_container_specifier(
                &f.prefs,
                &ContainerSpecifier::Id(ContainerId("missing-id".to_string()))
            )
            .is_none());
        assert!(f
            .service
            .get_container_id_from_container_specifier(
                &f.prefs,
                &ContainerSpecifier::Name(ContainerName("missing-name".to_string()))
            )
            .is_none());
        assert!(f
            .service
            .get_container_id_from_container_specifier(&f.prefs, &ContainerSpecifier::default())
            .is_none());
    }

    #[test]
    fn get_containers() {
        let mut f = fixture();
        set_synced(&mut f, &[make_container("container-id", "Work")]);
        let list = f.service.get_containers(&f.prefs);
        expect_container(list.first(), "container-id", "Work");
    }

    #[test]
    fn create_and_persist_temporary_container() {
        let mut f = fixture();
        let container = f
            .service
            .create_and_persist_temporary_container(&mut f.prefs, None);
        assert!(is_temporary_container_id(&container.id));
        assert!(!container.name.is_empty());
        assert!(container.icon >= Icon::MIN_VALUE);
        assert!(container.icon <= Icon::MAX_VALUE);
        assert_ne!(container.background_color, 0);
        let persisted = prefs::get_locally_used_container_from_prefs(true, &f.prefs, &container.id);
        expect_container_with(
            persisted.as_ref(),
            &container.id,
            &container.name,
            container.icon,
            container.background_color,
        );
    }

    #[test]
    fn create_and_persist_temporary_container_with_name() {
        let mut f = fixture();
        let container = f
            .service
            .create_and_persist_temporary_container(&mut f.prefs, Some("Shared name"));
        let other = f
            .service
            .create_and_persist_temporary_container(&mut f.prefs, Some("Shared name"));
        assert!(is_temporary_container_id(&container.id));
        assert_eq!(container.name, "Shared name");
        assert_ne!(container.id, other.id);
        let persisted = prefs::get_locally_used_container_from_prefs(true, &f.prefs, &container.id)
            .expect("persisted");
        assert_eq!(persisted.name, "Shared name");
    }

    #[test]
    fn get_or_create_temporary_container_by_name() {
        let mut f = fixture();
        set_synced(&mut f, &[make_container("container-id", "Shared Name")]);
        let container = f
            .service
            .get_or_create_temporary_container_by_name(&mut f.prefs, "Shared Name");
        assert!(is_temporary_container_id(&container.id));
        assert_eq!(container.name, "Shared Name");
        assert!(
            prefs::get_locally_used_container_from_prefs(true, &f.prefs, &container.id).is_some()
        );
        let reused = f
            .service
            .get_or_create_temporary_container_by_name(&mut f.prefs, "Shared Name");
        assert_eq!(container.id, reused.id);
        let other = f
            .service
            .get_or_create_temporary_container_by_name(&mut f.prefs, "Other Name");
        assert!(is_temporary_container_id(&other.id));
        assert_ne!(container.id, other.id);
    }

    struct MockObserver {
        count: Rc<Cell<usize>>,
    }
    impl ContainersServiceObserver for MockObserver {
        fn on_containers_list_changed(&mut self) {
            self.count.set(self.count.get() + 1);
        }
    }

    #[test]
    fn observer_on_containers_list_changed() {
        let mut f = fixture();
        let count = Rc::new(Cell::new(0usize));
        let observer: Rc<RefCell<dyn ContainersServiceObserver>> =
            Rc::new(RefCell::new(MockObserver {
                count: count.clone(),
            }));
        f.service.add_observer(observer.clone());
        set_synced(&mut f, &[make_container("container-id", "Work")]);
        assert_eq!(count.get(), 1);
        set_synced(&mut f, &[]);
        assert_eq!(count.get(), 2);
        f.service.remove_observer(&observer);
    }

    #[test]
    fn get_new_tab_target_reads_pref() {
        let mut f = fixture();
        prefs::set_new_tab_target_to_prefs(
            true,
            Some(&NewTabTarget::ContainerId("container-id".to_string())),
            &mut f.prefs,
        );
        let target = f.service.get_new_tab_target(&f.prefs).expect("target");
        assert!(target.is_container_id());
        assert_eq!(target.container_id(), Some("container-id"));
    }

    #[test]
    fn new_tab_target_cleared_when_container_leaves_synced_list() {
        let mut f = fixture();
        let mut synced = vec![make_container("container-id", "Work")];
        set_synced(&mut f, &synced);
        prefs::set_new_tab_target_to_prefs(
            true,
            Some(&NewTabTarget::ContainerId("container-id".to_string())),
            &mut f.prefs,
        );
        synced.push(make_container("other-id", "Other"));
        set_synced(&mut f, &synced);
        let target = f.service.get_new_tab_target(&f.prefs).expect("target");
        assert!(target.is_container_id());
        assert_eq!(target.container_id(), Some("container-id"));
        set_synced(&mut f, &[]);
        assert!(f.service.get_new_tab_target(&f.prefs).is_none());
    }

    #[test]
    fn new_tab_target_temporary_choice_survives_list_changes() {
        let mut f = fixture();
        prefs::set_new_tab_target_to_prefs(
            true,
            Some(&NewTabTarget::TemporaryContainer(true)),
            &mut f.prefs,
        );
        set_synced(&mut f, &[]);
        let target = f.service.get_new_tab_target(&f.prefs).expect("target");
        assert!(target.is_temporary_container());
    }

    #[test]
    fn mark_container_used_persists_snapshot() {
        let mut f = fixture();
        set_synced(&mut f, &[make_container("used-id", "Local")]);
        f.service.mark_container_used(&mut f.prefs, "used-id");
        let used = prefs::get_locally_used_container_from_prefs(true, &f.prefs, "used-id");
        expect_container(used.as_ref(), "used-id", "Local");
    }

    #[test]
    fn mark_container_used_persists_unknown_when_not_synced() {
        let mut f = fixture();
        set_synced(&mut f, &[]);
        f.service.mark_container_used(&mut f.prefs, "unknown-id");
        let used = prefs::get_locally_used_container_from_prefs(true, &f.prefs, "unknown-id");
        expect_container_with(
            used.as_ref(),
            "unknown-id",
            "unknown-",
            Icon::DEFAULT,
            UNKNOWN_CONTAINER_BACKGROUND_COLOR,
        );
    }

    #[test]
    fn get_used_container_ids() {
        let mut f = fixture();
        assert!(f.service.get_used_container_ids(&f.prefs).is_empty());
        f.service.mark_container_used(&mut f.prefs, "used-id");
        assert_eq!(
            f.service.get_used_container_ids(&f.prefs),
            vec!["used-id".to_string()]
        );
    }

    #[test]
    fn is_container_confined() {
        let mut f = fixture();
        let container = f
            .service
            .create_and_persist_temporary_container(&mut f.prefs, None);
        let other = f
            .service
            .create_and_persist_temporary_container(&mut f.prefs, None);
        assert!(!f.service.is_container_confined(&container.id));
        f.service.set_container_confined(&container.id);
        assert!(f.service.is_container_confined(&container.id));
        assert!(!f.service.is_container_confined(&other.id));
    }

    #[test]
    fn confinement_ends_when_storage_is_deleted() {
        let mut f = fixture();
        let container = f
            .service
            .create_and_persist_temporary_container(&mut f.prefs, None);
        f.service.set_container_confined(&container.id);
        f.delegate
            .borrow_mut()
            .set_referenced_containers_ids(BTreeSet::new());
        f.service
            .schedule_orphaned_containers_cleanup_for_testing(&mut f.prefs);
        assert_eq!(
            f.delegate.borrow().delete_requests(),
            [container.id.clone()].as_slice()
        );
        assert!(!f.service.is_container_confined(&container.id));
    }

    #[test]
    fn confinement_outlives_failed_storage_deletion() {
        let mut f = fixture();
        let container = f
            .service
            .create_and_persist_temporary_container(&mut f.prefs, None);
        f.service.set_container_confined(&container.id);
        f.delegate
            .borrow_mut()
            .set_referenced_containers_ids(BTreeSet::new());
        f.delegate.borrow_mut().set_delete_result(false);
        f.service
            .schedule_orphaned_containers_cleanup_for_testing(&mut f.prefs);
        assert_eq!(
            f.delegate.borrow().delete_requests(),
            [container.id.clone()].as_slice()
        );
        assert!(f.service.is_container_confined(&container.id));
    }

    #[test]
    fn get_used_container_ids_empty_while_discovering() {
        let mut f = fixture();
        set_synced(&mut f, &[]);
        f.service.mark_container_used(&mut f.prefs, "orphan-id");
        f.delegate
            .borrow_mut()
            .set_defer_referenced_container_ids_callback(true);
        f.service
            .schedule_orphaned_containers_cleanup_for_testing(&mut f.prefs);
        assert!(
            prefs::get_locally_used_container_from_prefs(true, &f.prefs, "orphan-id").is_some()
        );
        assert!(f.service.get_used_container_ids(&f.prefs).is_empty());
    }

    #[test]
    fn get_used_container_ids_excludes_orphans_while_removing() {
        let mut f = fixture();
        set_synced(&mut f, &[]);
        f.service.mark_container_used(&mut f.prefs, "orphan-id");
        f.service.mark_container_used(&mut f.prefs, "retained-id");
        f.delegate
            .borrow_mut()
            .set_referenced_containers_ids(["retained-id".to_string()].into_iter().collect());
        f.delegate
            .borrow_mut()
            .set_defer_referenced_container_ids_callback(true);
        f.delegate
            .borrow_mut()
            .set_defer_delete_container_storage_callback(true);
        f.service
            .schedule_orphaned_containers_cleanup_for_testing(&mut f.prefs);
        let referenced = f
            .delegate
            .borrow_mut()
            .run_deferred_referenced_container_ids_callback();
        f.service
            .on_referenced_container_ids_ready(&mut f.prefs, &referenced);
        assert!(
            prefs::get_locally_used_container_from_prefs(true, &f.prefs, "orphan-id").is_some()
        );
        assert!(
            prefs::get_locally_used_container_from_prefs(true, &f.prefs, "retained-id").is_some()
        );
        assert_eq!(
            f.service.get_used_container_ids(&f.prefs),
            vec!["retained-id".to_string()]
        );
    }

    #[test]
    fn get_used_container_ids_includes_failed_delete() {
        let mut f = fixture();
        set_synced(&mut f, &[]);
        f.service.mark_container_used(&mut f.prefs, "orphan-id");
        f.delegate
            .borrow_mut()
            .set_referenced_containers_ids(BTreeSet::new());
        f.delegate.borrow_mut().set_delete_result(false);
        f.service
            .schedule_orphaned_containers_cleanup_for_testing(&mut f.prefs);
        assert_eq!(
            f.service.get_used_container_ids(&f.prefs),
            vec!["orphan-id".to_string()]
        );
    }

    #[test]
    fn get_used_container_ids_back_to_idle_after_removal() {
        let mut f = fixture();
        set_synced(&mut f, &[]);
        f.service.mark_container_used(&mut f.prefs, "orphan-id");
        f.delegate
            .borrow_mut()
            .set_referenced_containers_ids(BTreeSet::new());
        f.service
            .schedule_orphaned_containers_cleanup_for_testing(&mut f.prefs);
        assert!(f.service.get_used_container_ids(&f.prefs).is_empty());
        assert!(
            prefs::get_locally_used_container_from_prefs(true, &f.prefs, "orphan-id").is_none()
        );
    }

    #[test]
    fn mark_container_used_does_not_upsert_when_already_in_used_prefs() {
        let mut f = fixture();
        set_synced(&mut f, &[make_container("used-id", "Local")]);
        f.service.mark_container_used(&mut f.prefs, "used-id");
        prefs::set_locally_used_container_to_prefs(
            true,
            Some(&make_container_with(
                "used-id",
                "Stale",
                Icon::WORK,
                SK_COLOR_RED,
            )),
            &mut f.prefs,
        );
        f.service.mark_container_used(&mut f.prefs, "used-id");
        let used = prefs::get_locally_used_container_from_prefs(true, &f.prefs, "used-id");
        expect_container_with(used.as_ref(), "used-id", "Stale", Icon::WORK, SK_COLOR_RED);
    }

    #[test]
    fn get_runtime_container_by_id_falls_back_to_used() {
        let mut f = fixture();
        set_synced(&mut f, &[]);
        prefs::set_locally_used_container_to_prefs(
            true,
            Some(&make_container("cached-id", "CachedName")),
            &mut f.prefs,
        );
        let runtime = f.service.get_runtime_container_by_id(&f.prefs, "cached-id");
        expect_container(runtime.as_ref(), "cached-id", "CachedName");
        assert!(f.service.get_containers(&f.prefs).is_empty());
    }

    #[test]
    fn on_synced_changed_refreshes_used_snapshot() {
        let mut f = fixture();
        set_synced(&mut f, &[make_container("c1", "SyncedV1")]);
        prefs::set_locally_used_container_to_prefs(
            true,
            Some(&make_container_with(
                "c1",
                "Stale",
                Icon::WORK,
                SK_COLOR_RED,
            )),
            &mut f.prefs,
        );
        let used = prefs::get_locally_used_container_from_prefs(true, &f.prefs, "c1");
        expect_container_with(used.as_ref(), "c1", "Stale", Icon::WORK, SK_COLOR_RED);
        set_synced(&mut f, &[make_container("c1", "SyncedV2")]);
        let used_after = prefs::get_locally_used_container_from_prefs(true, &f.prefs, "c1");
        expect_container(used_after.as_ref(), "c1", "SyncedV2");
    }

    #[test]
    fn on_synced_changed_preserves_used_when_not_in_synced_list() {
        let mut f = fixture();
        prefs::set_locally_used_container_to_prefs(
            true,
            Some(&make_container("gone-id", "Cached")),
            &mut f.prefs,
        );
        set_synced(&mut f, &[make_container("other-id", "Other")]);
        let used = prefs::get_locally_used_container_from_prefs(true, &f.prefs, "gone-id");
        expect_container(used.as_ref(), "gone-id", "Cached");
    }

    #[test]
    fn cleanup_runs_when_references_disappear() {
        let mut f = fixture();
        let container =
            make_container_with("container-id", "Shopping", Icon::SHOPPING, SK_COLOR_RED);
        set_synced(&mut f, &[container]);
        f.service.mark_container_used(&mut f.prefs, "container-id");
        f.delegate
            .borrow_mut()
            .set_referenced_containers_ids(BTreeSet::new());
        set_synced(&mut f, &[]);
        f.service
            .schedule_orphaned_containers_cleanup_for_testing(&mut f.prefs);
        assert_eq!(f.delegate.borrow().delete_requests().len(), 1);
        assert_eq!(f.delegate.borrow().delete_requests()[0], "container-id");
        assert!(
            prefs::get_locally_used_container_from_prefs(true, &f.prefs, "container-id").is_none()
        );
    }

    #[test]
    fn cleanup_blocked_while_container_is_referenced() {
        let mut f = fixture();
        let container = make_container_with("container-id", "Work", Icon::WORK, SK_COLOR_GREEN);
        set_synced(&mut f, &[container]);
        f.service.mark_container_used(&mut f.prefs, "container-id");
        f.delegate
            .borrow_mut()
            .set_referenced_containers_ids(["container-id".to_string()].into_iter().collect());
        set_synced(&mut f, &[]);
        f.service
            .schedule_orphaned_containers_cleanup_for_testing(&mut f.prefs);
        assert!(f.delegate.borrow().delete_requests().is_empty());
        assert!(
            prefs::get_locally_used_container_from_prefs(true, &f.prefs, "container-id").is_some()
        );
    }

    #[test]
    fn cleanup_failure_keeps_used_snapshot() {
        let mut f = fixture();
        let container =
            make_container_with("container-id", "Shopping", Icon::SHOPPING, SK_COLOR_RED);
        set_synced(&mut f, &[container]);
        f.service.mark_container_used(&mut f.prefs, "container-id");
        f.delegate
            .borrow_mut()
            .set_referenced_containers_ids(BTreeSet::new());
        set_synced(&mut f, &[]);
        f.delegate.borrow_mut().set_delete_result(false);
        f.service
            .schedule_orphaned_containers_cleanup_for_testing(&mut f.prefs);
        assert_eq!(f.delegate.borrow().delete_requests().len(), 1);
        assert!(
            prefs::get_locally_used_container_from_prefs(true, &f.prefs, "container-id").is_some()
        );
    }

    /// `ShouldShowContainerControls` يقرأ pref التفعيل.
    #[test]
    fn should_show_container_controls() {
        let mut f = fixture();
        assert!(f.service.should_show_container_controls(&f.prefs));
        set_containers_enabled(false, &mut f.prefs);
        assert!(!f.service.should_show_container_controls(&f.prefs));
    }

    // مواضع CHECK الخمسة في containers_service.cc.
    #[test]
    #[should_panic(expected = "CHECK failed: CHECK_DEREF(prefs)")]
    fn check_deref_prefs() {
        let delegate = Rc::new(RefCell::new(MockContainersServiceDelegate::default()));
        let _ = ContainersService::new(
            None,
            false,
            Some(Box::new(SharedDelegate(delegate))),
            true,
            temporary_inputs(),
        );
    }
    #[test]
    #[should_panic(expected = "CHECK failed: delegate_")]
    fn check_delegate() {
        let mut prefs = registered_prefs();
        let _ = ContainersService::new(Some(&mut prefs), false, None, true, temporary_inputs());
    }
    #[test]
    #[should_panic(expected = "CHECK failed: !container_id.empty()")]
    fn check_mark_container_used_id() {
        let mut f = fixture();
        f.service.mark_container_used(&mut f.prefs, "");
    }
    #[test]
    #[should_panic(expected = "CHECK failed: !name.empty()")]
    fn check_get_or_create_name() {
        let mut f = fixture();
        let _ = f
            .service
            .get_or_create_temporary_container_by_name(&mut f.prefs, "");
    }
    #[test]
    #[should_panic(expected = "CHECK failed: !id.empty()")]
    fn check_set_container_confined_id() {
        let mut f = fixture();
        f.service.set_container_confined("");
    }
}
