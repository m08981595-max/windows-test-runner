// Copyright (c) 2025 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! Containers settings handler مكوّن containers — ترجمة حرفية
//! إلى Rust من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفات:
//! - `components/containers/core/browser/containers_settings_handler.h`
//! - `components/containers/core/browser/containers_settings_handler.cc`
//!
//! حدود الربط (عيبا CONT-01/CONT-02): نقل mojo والـcallbacks
//! (ترجع الدوال هنا القيم التي كانت تمررها الـcallbacks) و
//! `PrefChangeRegistrar` (كتابة المعالج نفسه تُشعر الواجهة كما
//! يفعل الـregistrar عند تغير الـpref، والتغير الخارجي يصل
//! `on_containers_changed`/`on_new_tab_target_changed` صراحة)
//! وتوليد UUID (`base::Uuid::GenerateRandomV4` يصل مولّدًا
//! حدّيًا) ومحرك RE2 (قرار `IsContainerNameValid` مترجم
//! حرفيًا: `^.*\S.*$` حيث `.` لا يعبر `\n` و`\S` عكس
//! `[\t\n\f\r ]`). موضعا DCHECK يقابلهما `debug_assert!`.
//! اختبارات `containers_settings_handler_unittest.cc` منعكسة
//! بنفس البيانات والترتيب.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use crate::bounds::{sk_color_get_a, PrefService, SkColor, SK_ALPHA_OPAQUE};
use crate::mojom::{Container, ContainerOperationError, Icon, NewTabTarget};
use crate::prefs;

/// `mojom::ContainersSettingsUI` بالسطح المستعمل: إشعارا تغير
/// القائمة والهدف. نقل mojo حد ربط (CONT-02).
pub trait ContainersSettingsUi {
    fn on_containers_changed(&mut self, containers: Vec<Container>);
    fn on_new_tab_target_changed(&mut self, target: Option<NewTabTarget>);
}

// Returns true if the container name is valid.
fn is_container_name_valid(name: &str) -> bool {
    // A string that is not empty and does not contain only
    // whitespace. الأصل: re2::RE2::FullMatch(name, "^.*\\S.*$")
    !name.contains('\n')
        && name
            .bytes()
            .any(|b| !matches!(b, b'\t' | b'\n' | 0x0C | b'\r' | b' '))
}

fn is_icon_valid(icon: Icon) -> bool {
    // Valid icons are in the range of defined mojom::Icon values.
    icon >= Icon::MIN_VALUE && icon <= Icon::MAX_VALUE
}

fn is_background_color_valid(color: SkColor) -> bool {
    sk_color_get_a(color) == SK_ALPHA_OPAQUE
}

/// Handles container management operations from the settings
/// UI. This class implements the mojom::ContainersSettingsHandler
/// interface to process requests from settings UI and manages
/// container data persistence through prefs.
pub struct ContainersSettingsHandler {
    containers_feature_enabled: bool,
    ui: Option<Rc<RefCell<dyn ContainersSettingsUi>>>,
    uuid_generator: Box<dyn FnMut() -> String>,
}

impl ContainersSettingsHandler {
    /// `ContainersSettingsHandler(PrefService* prefs)`:
    /// `DCHECK(prefs_)` ثم تسجيل مراقبي القائمة والهدف (حد
    /// ربط). الـprefs نفسه يمرر لكل دالة كما يقرأه الأصل.
    pub fn new(
        prefs: Option<&PrefService>,
        containers_feature_enabled: bool,
        uuid_generator: Box<dyn FnMut() -> String>,
    ) -> Self {
        debug_assert!(prefs.is_some(), "DCHECK failed: prefs_");
        Self {
            containers_feature_enabled,
            ui: None,
            uuid_generator,
        }
    }

    /// Establishes a connection with the UI for browser -> UI
    /// notifications. `DCHECK(!ui_)` في الأصل.
    pub fn bind_ui(&mut self, ui: Rc<RefCell<dyn ContainersSettingsUi>>) {
        debug_assert!(self.ui.is_none(), "DCHECK failed: !ui_");
        self.ui = Some(ui);
    }

    /// Retrieves the current list of containers from preferences.
    pub fn get_containers(&self, prefs: &PrefService) -> Vec<Container> {
        prefs::get_containers_from_prefs(self.containers_feature_enabled, prefs)
    }

    /// Creates a new container.
    pub fn add_container(
        &mut self,
        prefs: &mut PrefService,
        mut container: Container,
    ) -> Option<ContainerOperationError> {
        if !container.id.is_empty() {
            return Some(ContainerOperationError::IdShouldBeEmpty);
        }
        if let Some(error) = Self::validate_editable_container_properties(&container) {
            return Some(error);
        }
        let mut containers =
            prefs::get_containers_from_prefs(self.containers_feature_enabled, prefs);
        container.id = (self.uuid_generator)();
        containers.push(container);
        prefs::set_containers_to_prefs(self.containers_feature_enabled, &containers, prefs);
        self.on_containers_changed(prefs);
        None
    }

    /// Updates an existing container.
    pub fn update_container(
        &mut self,
        prefs: &mut PrefService,
        container: Container,
    ) -> Option<ContainerOperationError> {
        if container.id.is_empty() {
            return Some(ContainerOperationError::IdShouldBeSet);
        }
        if let Some(error) = Self::validate_editable_container_properties(&container) {
            return Some(error);
        }
        let mut containers =
            prefs::get_containers_from_prefs(self.containers_feature_enabled, prefs);
        let Some(position) = containers.iter().position(|c| c.id == container.id) else {
            return Some(ContainerOperationError::NotFound);
        };
        if let Some(slot) = containers.get_mut(position) {
            *slot = container;
        }
        prefs::set_containers_to_prefs(self.containers_feature_enabled, &containers, prefs);
        self.on_containers_changed(prefs);
        None
    }

    /// Removes a container by its ID.
    pub fn remove_container(
        &mut self,
        prefs: &mut PrefService,
        id: &str,
    ) -> Option<ContainerOperationError> {
        if id.is_empty() {
            return Some(ContainerOperationError::IdShouldBeSet);
        }
        let mut containers =
            prefs::get_containers_from_prefs(self.containers_feature_enabled, prefs);
        let Some(position) = containers.iter().position(|c| c.id == id) else {
            return Some(ContainerOperationError::NotFound);
        };
        containers.remove(position);
        prefs::set_containers_to_prefs(self.containers_feature_enabled, &containers, prefs);
        self.on_containers_changed(prefs);
        None
    }

    /// Reorders containers to match the order of `ordered_ids`.
    /// `ordered_ids` must contain exactly the same set of ids as
    /// the current containers list.
    pub fn reorder_containers(
        &mut self,
        prefs: &mut PrefService,
        ordered_ids: &[String],
    ) -> Option<ContainerOperationError> {
        let mut containers =
            prefs::get_containers_from_prefs(self.containers_feature_enabled, prefs);
        if ordered_ids.len() != containers.len() {
            return Some(ContainerOperationError::NotFound);
        }
        let mut order_map: BTreeMap<String, usize> = BTreeMap::new();
        for (i, id) in ordered_ids.iter().enumerate() {
            order_map.entry(id.clone()).or_insert(i);
        }
        if order_map.len() != ordered_ids.len() {
            return Some(ContainerOperationError::NotFound);
        }
        for container in &containers {
            if !order_map.contains_key(&container.id) {
                return Some(ContainerOperationError::NotFound);
            }
        }
        containers.sort_by(|lhs, rhs| {
            let lhs_order = order_map.get(&lhs.id).copied().unwrap_or(usize::MAX);
            let rhs_order = order_map.get(&rhs.id).copied().unwrap_or(usize::MAX);
            lhs_order.cmp(&rhs_order)
        });
        prefs::set_containers_to_prefs(self.containers_feature_enabled, &containers, prefs);
        self.on_containers_changed(prefs);
        None
    }

    /// Returns where blank new tabs currently open; null means
    /// no container.
    pub fn get_new_tab_target(&self, prefs: &PrefService) -> Option<NewTabTarget> {
        prefs::get_new_tab_target_from_prefs(self.containers_feature_enabled, prefs)
    }

    /// Sets where blank new tabs open; null means no container.
    /// A `container_id` target must name a container in the list.
    pub fn set_new_tab_target(
        &mut self,
        prefs: &mut PrefService,
        target: Option<NewTabTarget>,
    ) -> Option<ContainerOperationError> {
        if let Some(NewTabTarget::ContainerId(container_id)) = &target {
            if prefs::get_container_from_prefs(self.containers_feature_enabled, prefs, container_id)
                .is_none()
            {
                return Some(ContainerOperationError::NotFound);
            }
        }
        prefs::set_new_tab_target_to_prefs(self.containers_feature_enabled, target.as_ref(), prefs);
        self.on_new_tab_target_changed(prefs);
        None
    }

    /// Returns an error if the given container properties are
    /// invalid.
    pub fn validate_editable_container_properties(
        container: &Container,
    ) -> Option<ContainerOperationError> {
        if !is_container_name_valid(&container.name) {
            return Some(ContainerOperationError::InvalidName);
        }
        if !is_icon_valid(container.icon) {
            return Some(ContainerOperationError::InvalidIcon);
        }
        if !is_background_color_valid(container.background_color) {
            return Some(ContainerOperationError::InvalidBackgroundColor);
        }
        None
    }

    /// Called when the containers list in preferences changes
    /// (PrefChangeRegistrar في الأصل؛ حد ربط CONT-01).
    pub fn on_containers_changed(&self, prefs: &PrefService) {
        // Notify UI about container list changes (from this
        // window or others).
        if let Some(ui) = &self.ui {
            let containers =
                prefs::get_containers_from_prefs(self.containers_feature_enabled, prefs);
            ui.borrow_mut().on_containers_changed(containers);
        }
    }

    /// Called when the new-tab target in preferences changes.
    pub fn on_new_tab_target_changed(&self, prefs: &PrefService) {
        if let Some(ui) = &self.ui {
            let target =
                prefs::get_new_tab_target_from_prefs(self.containers_feature_enabled, prefs);
            ui.borrow_mut().on_new_tab_target_changed(target);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bounds::{
        sk_color_set_a, SK_COLOR_BLACK, SK_COLOR_BLUE, SK_COLOR_GREEN, SK_COLOR_MAGENTA,
        SK_COLOR_RED, SK_COLOR_WHITE,
    };
    use crate::pref_names;
    use crate::prefs::tests::registered_prefs;
    use std::cell::Cell;

    const CONTAINER_TEST_NAMES: [(&str, bool); 9] = [
        ("Test", true),
        ("Test Container", true),
        ("  Test Container  ", true),
        ("  Test  Container  ", true),
        ("", false),
        ("   ", false),
        ("\n\t\r", false),
        (" \n\t\r ", false),
        ("  Test \n \r \t Container  ", false),
    ];

    #[derive(Default)]
    struct MockObserver {
        last_containers: Vec<Container>,
        containers_changed_count: usize,
        last_new_tab_target: Option<NewTabTarget>,
        new_tab_target_changed_count: usize,
    }
    impl ContainersSettingsUi for MockObserver {
        fn on_containers_changed(&mut self, containers: Vec<Container>) {
            self.last_containers = containers;
            self.containers_changed_count += 1;
        }
        fn on_new_tab_target_changed(&mut self, target: Option<NewTabTarget>) {
            self.last_new_tab_target = target;
            self.new_tab_target_changed_count += 1;
        }
    }

    struct Fixture {
        prefs: PrefService,
        observer: Rc<RefCell<MockObserver>>,
        handler: ContainersSettingsHandler,
    }

    /// `ContainersSettingsHandlerTest::SetUp`: feature مفعلة،
    /// prefs مسجلة ثم إفراغ الافتراضيات، معالج مربوط بواجهة
    /// وهمية. مولّد UUID حدّي متزايد.
    fn fixture() -> Fixture {
        let mut prefs = registered_prefs();
        prefs.set_list(pref_names::CONTAINERS_LIST, Default::default());
        let observer = Rc::new(RefCell::new(MockObserver::default()));
        let counter = Cell::new(0u32);
        let mut handler = ContainersSettingsHandler::new(
            Some(&prefs),
            true,
            Box::new(move || {
                let n = counter.get();
                counter.set(n + 1);
                format!("550e8400-e29b-41d4-a716-44665544{n:04}")
            }),
        );
        handler.bind_ui(observer.clone());
        Fixture {
            prefs,
            observer,
            handler,
        }
    }

    fn container(id: &str, name: &str, icon: Icon, color: SkColor) -> Container {
        Container::new(id.to_string(), name.to_string(), icon, color)
    }

    #[test]
    fn validate_container_properties() {
        assert_eq!(
            ContainersSettingsHandler::validate_editable_container_properties(&container(
                "id",
                "Valid Name",
                Icon::PERSONAL,
                SK_COLOR_WHITE
            )),
            None
        );
        for (name, is_valid) in CONTAINER_TEST_NAMES {
            let result = ContainersSettingsHandler::validate_editable_container_properties(
                &container("id", name, Icon::PERSONAL, SK_COLOR_WHITE),
            );
            if is_valid {
                assert_eq!(result, None, "{name:?}");
            } else {
                assert_eq!(
                    result,
                    Some(ContainerOperationError::InvalidName),
                    "{name:?}"
                );
            }
        }
        for icon in [Icon(Icon::MIN_VALUE.0 - 1), Icon(Icon::MAX_VALUE.0 + 1)] {
            assert_eq!(
                ContainersSettingsHandler::validate_editable_container_properties(&container(
                    "id",
                    "Valid Name",
                    icon,
                    SK_COLOR_WHITE
                )),
                Some(ContainerOperationError::InvalidIcon)
            );
        }
        for icon in [Icon::PERSONAL, Icon::BANKING, Icon::SHOPPING] {
            assert_eq!(
                ContainersSettingsHandler::validate_editable_container_properties(&container(
                    "id",
                    "Valid Name",
                    icon,
                    SK_COLOR_WHITE
                )),
                None
            );
        }
        for color in [
            SK_COLOR_BLACK.wrapping_sub(1),
            SK_COLOR_WHITE.wrapping_add(1),
            sk_color_set_a(SK_COLOR_WHITE, 0),
        ] {
            assert_eq!(
                ContainersSettingsHandler::validate_editable_container_properties(&container(
                    "id",
                    "Valid Name",
                    Icon::PERSONAL,
                    color
                )),
                Some(ContainerOperationError::InvalidBackgroundColor)
            );
        }
        for color in [
            SK_COLOR_WHITE,
            SK_COLOR_BLACK,
            SK_COLOR_RED,
            SK_COLOR_GREEN,
            SK_COLOR_BLUE,
        ] {
            assert_eq!(
                ContainersSettingsHandler::validate_editable_container_properties(&container(
                    "id",
                    "Valid Name",
                    Icon::PERSONAL,
                    color
                )),
                None
            );
        }
    }

    #[test]
    fn add_container() {
        let mut f = fixture();
        assert_eq!(
            f.handler.add_container(
                &mut f.prefs,
                container("", "Test Container", Icon::PERSONAL, SK_COLOR_WHITE)
            ),
            None
        );
        let containers = f.handler.get_containers(&f.prefs);
        assert_eq!(containers.len(), 1);
        assert!(!containers[0].id.is_empty());
        assert_eq!(containers[0].name, "Test Container");
        assert_eq!(containers[0].icon, Icon::PERSONAL);
        assert_eq!(containers[0].background_color, SK_COLOR_WHITE);
        assert_eq!(f.observer.borrow().containers_changed_count, 1);

        assert_eq!(
            f.handler.add_container(
                &mut f.prefs,
                container("test-id", "", Icon::PERSONAL, SK_COLOR_WHITE)
            ),
            Some(ContainerOperationError::IdShouldBeEmpty)
        );
        for (name, is_valid) in CONTAINER_TEST_NAMES {
            assert_eq!(
                f.handler.add_container(
                    &mut f.prefs,
                    container("", name, Icon::PERSONAL, SK_COLOR_WHITE)
                ),
                if is_valid {
                    None
                } else {
                    Some(ContainerOperationError::InvalidName)
                },
                "{name:?}"
            );
        }
        for icon in [Icon(Icon::MIN_VALUE.0 - 1), Icon(Icon::MAX_VALUE.0 + 1)] {
            assert_eq!(
                f.handler.add_container(
                    &mut f.prefs,
                    container("", "Invalid icon", icon, SK_COLOR_WHITE)
                ),
                Some(ContainerOperationError::InvalidIcon)
            );
        }
        for color in [
            SK_COLOR_BLACK.wrapping_sub(1),
            SK_COLOR_WHITE.wrapping_add(1),
            sk_color_set_a(SK_COLOR_WHITE, 0),
        ] {
            assert_eq!(
                f.handler.add_container(
                    &mut f.prefs,
                    container("", "Invalid icon", Icon::PERSONAL, color)
                ),
                Some(ContainerOperationError::InvalidBackgroundColor)
            );
        }
    }

    #[test]
    fn update_container() {
        let mut f = fixture();
        assert_eq!(
            f.handler.add_container(
                &mut f.prefs,
                container("", "Original Name", Icon::PERSONAL, SK_COLOR_WHITE)
            ),
            None
        );
        let containers = f.handler.get_containers(&f.prefs);
        assert_eq!(containers.len(), 1);
        let updated = container(
            &containers[0].id.clone(),
            "Updated Name",
            Icon::BANKING,
            SK_COLOR_MAGENTA,
        );
        assert_eq!(f.handler.update_container(&mut f.prefs, updated), None);
        let containers = f.handler.get_containers(&f.prefs);
        assert_eq!(containers.len(), 1);
        assert_eq!(containers[0].name, "Updated Name");
        assert_eq!(containers[0].icon, Icon::BANKING);
        assert_eq!(containers[0].background_color, SK_COLOR_MAGENTA);
        assert_eq!(f.observer.borrow().containers_changed_count, 2);

        assert_eq!(
            f.handler.update_container(
                &mut f.prefs,
                container("non-existing-id", "name", Icon::PERSONAL, SK_COLOR_WHITE)
            ),
            Some(ContainerOperationError::NotFound)
        );
        assert_eq!(
            f.handler.update_container(
                &mut f.prefs,
                container("", "name", Icon::PERSONAL, SK_COLOR_WHITE)
            ),
            Some(ContainerOperationError::IdShouldBeSet)
        );
        for (name, is_valid) in CONTAINER_TEST_NAMES {
            assert_eq!(
                f.handler.update_container(
                    &mut f.prefs,
                    container(
                        &containers[0].id.clone(),
                        name,
                        Icon::PERSONAL,
                        SK_COLOR_WHITE
                    )
                ),
                if is_valid {
                    None
                } else {
                    Some(ContainerOperationError::InvalidName)
                },
                "{name:?}"
            );
        }
        for icon in [Icon(Icon::MIN_VALUE.0 - 1), Icon(Icon::MAX_VALUE.0 + 1)] {
            assert_eq!(
                f.handler.update_container(
                    &mut f.prefs,
                    container(
                        &containers[0].id.clone(),
                        "Invalid icon",
                        icon,
                        SK_COLOR_WHITE
                    )
                ),
                Some(ContainerOperationError::InvalidIcon)
            );
        }
        for color in [
            SK_COLOR_BLACK.wrapping_sub(1),
            SK_COLOR_WHITE.wrapping_add(1),
            sk_color_set_a(SK_COLOR_WHITE, 0),
        ] {
            assert_eq!(
                f.handler.update_container(
                    &mut f.prefs,
                    container(
                        &containers[0].id.clone(),
                        "Invalid icon",
                        Icon::PERSONAL,
                        color
                    )
                ),
                Some(ContainerOperationError::InvalidBackgroundColor)
            );
        }
    }

    #[test]
    fn remove_container() {
        let mut f = fixture();
        assert_eq!(
            f.handler.add_container(
                &mut f.prefs,
                container("", "Test Container", Icon::PERSONAL, SK_COLOR_WHITE)
            ),
            None
        );
        let containers = f.handler.get_containers(&f.prefs);
        assert_eq!(containers.len(), 1);
        let container_id = containers[0].id.clone();
        assert_eq!(
            f.handler.remove_container(&mut f.prefs, &container_id),
            None
        );
        assert!(f.handler.get_containers(&f.prefs).is_empty());
        assert_eq!(f.observer.borrow().containers_changed_count, 2);
    }

    #[test]
    fn remove_invalid_container() {
        let mut f = fixture();
        assert_eq!(
            f.handler.remove_container(&mut f.prefs, ""),
            Some(ContainerOperationError::IdShouldBeSet)
        );
        assert_eq!(
            f.handler.remove_container(&mut f.prefs, "non-existing-id"),
            Some(ContainerOperationError::NotFound)
        );
    }

    #[test]
    fn reorder_containers() {
        let mut f = fixture();
        for name in ["First", "Second", "Third"] {
            assert_eq!(
                f.handler.add_container(
                    &mut f.prefs,
                    container("", name, Icon::PERSONAL, SK_COLOR_WHITE)
                ),
                None
            );
        }
        let containers = f.handler.get_containers(&f.prefs);
        assert_eq!(containers.len(), 3);
        let ids: Vec<String> = containers.iter().map(|c| c.id.clone()).collect();
        assert_eq!(
            f.handler.reorder_containers(
                &mut f.prefs,
                &[ids[2].clone(), ids[0].clone(), ids[1].clone()]
            ),
            None
        );
        let containers = f.handler.get_containers(&f.prefs);
        assert_eq!(containers.len(), 3);
        assert_eq!(containers[0].id, ids[2]);
        assert_eq!(containers[1].id, ids[0]);
        assert_eq!(containers[2].id, ids[1]);

        assert_eq!(
            f.handler
                .reorder_containers(&mut f.prefs, &[ids[0].clone(), ids[1].clone()]),
            Some(ContainerOperationError::NotFound)
        );
        assert_eq!(
            f.handler.reorder_containers(
                &mut f.prefs,
                &[
                    ids[0].clone(),
                    ids[1].clone(),
                    "non-existing-id".to_string()
                ]
            ),
            Some(ContainerOperationError::NotFound)
        );
        assert_eq!(
            f.handler.reorder_containers(
                &mut f.prefs,
                &[ids[0].clone(), ids[0].clone(), ids[1].clone()]
            ),
            Some(ContainerOperationError::NotFound)
        );
    }

    #[test]
    fn external_container_changes() {
        let mut f = fixture();
        let containers = vec![container(
            "test-id",
            "Test Container",
            Icon::PERSONAL,
            SK_COLOR_WHITE,
        )];
        prefs::set_containers_to_prefs(true, &containers, &mut f.prefs);
        // PrefChangeRegistrar في الأصل؛ هنا إشعار صريح (CONT-01).
        f.handler.on_containers_changed(&f.prefs);
        let observer = f.observer.borrow();
        assert_eq!(observer.containers_changed_count, 1);
        assert_eq!(observer.last_containers.len(), 1);
        assert_eq!(observer.last_containers[0].id, "test-id");
        assert_eq!(observer.last_containers[0].name, "Test Container");
    }

    #[test]
    fn get_new_tab_target_defaults_to_no_container() {
        let f = fixture();
        assert!(f.handler.get_new_tab_target(&f.prefs).is_none());
    }

    #[test]
    fn set_new_tab_target_persists_and_notifies() {
        let mut f = fixture();
        let containers = vec![container("id-1", "Work", Icon::WORK, SK_COLOR_RED)];
        prefs::set_containers_to_prefs(true, &containers, &mut f.prefs);

        assert_eq!(
            f.handler.set_new_tab_target(
                &mut f.prefs,
                Some(NewTabTarget::ContainerId("id-1".to_string()))
            ),
            None
        );
        let stored = prefs::get_new_tab_target_from_prefs(true, &f.prefs).expect("target");
        assert!(stored.is_container_id());
        assert_eq!(stored.container_id(), Some("id-1"));
        {
            let observer = f.observer.borrow();
            assert_eq!(observer.new_tab_target_changed_count, 1);
            let notified = observer.last_new_tab_target.as_ref().expect("notified");
            assert!(notified.is_container_id());
            assert_eq!(notified.container_id(), Some("id-1"));
        }

        assert_eq!(
            f.handler
                .set_new_tab_target(&mut f.prefs, Some(NewTabTarget::TemporaryContainer(true))),
            None
        );
        let temporary = prefs::get_new_tab_target_from_prefs(true, &f.prefs).expect("target");
        assert!(temporary.is_temporary_container());
        assert_eq!(f.observer.borrow().new_tab_target_changed_count, 2);

        assert_eq!(f.handler.set_new_tab_target(&mut f.prefs, None), None);
        assert!(prefs::get_new_tab_target_from_prefs(true, &f.prefs).is_none());
        let observer = f.observer.borrow();
        assert_eq!(observer.new_tab_target_changed_count, 3);
        assert!(observer.last_new_tab_target.is_none());
    }

    #[test]
    fn set_new_tab_target_rejects_unknown_container() {
        let mut f = fixture();
        assert_eq!(
            f.handler.set_new_tab_target(
                &mut f.prefs,
                Some(NewTabTarget::ContainerId("missing".to_string()))
            ),
            Some(ContainerOperationError::NotFound)
        );
        assert!(prefs::get_new_tab_target_from_prefs(true, &f.prefs).is_none());
        assert_eq!(f.observer.borrow().new_tab_target_changed_count, 0);
    }

    #[test]
    fn set_new_tab_target_ask_each_time() {
        let mut f = fixture();
        assert_eq!(
            f.handler
                .set_new_tab_target(&mut f.prefs, Some(NewTabTarget::AskEachTime(true))),
            None
        );
        let target = prefs::get_new_tab_target_from_prefs(true, &f.prefs).expect("target");
        assert!(target.is_ask_each_time());
    }

    // موضعا DCHECK في containers_settings_handler.cc يقابلهما
    // debug_assert!؛ في debug ينهيان باختبار should_panic، وفي
    // release لا عمل لهما كما DCHECK الأصلي.
    #[cfg(debug_assertions)]
    #[test]
    #[should_panic(expected = "DCHECK failed: prefs_")]
    fn dcheck_prefs() {
        let _ = ContainersSettingsHandler::new(None, true, Box::new(String::new));
    }
    #[cfg(debug_assertions)]
    #[test]
    #[should_panic(expected = "DCHECK failed: !ui_")]
    fn dcheck_bind_ui_once() {
        let mut f = fixture();
        let observer = Rc::new(RefCell::new(MockObserver::default()));
        f.handler.bind_ui(observer);
    }
}
