// Copyright (c) 2025 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! Prefs مكوّن containers — ترجمة حرفية إلى Rust من brave-core
//! (MPL 2.0)، commit `94b90e57081f23ad4fed2e803cd5f06a5708a85b`
//! (1.104.1)، الملفات:
//! - `components/containers/core/browser/prefs.h`
//! - `components/containers/core/browser/prefs.cc`
//!
//! كل دالة عامة في الأصل تبدأ `CHECK(base::FeatureList::
//! IsEnabled(features::kContainers))` عدا `ConvertContainersTo
//! ListValue`؛ قيمة FeatureList حد ربط تصل `bool` (عيب CONT-01)
//! والفشل إيقاف فوري `panic!` كما بندا 19/20، باختبار
//! should_panic لكل موضع. `LOG(ERROR)` يقابله `log_line` بنفس
//! النص. `ScopedDictPrefUpdate` يقابله قراءة القاموس وتعديله
//! وإعادته. اختبارات `prefs_unittest.cc` منعكسة هنا وفي
//! `prefs_registration` بنفس البيانات والترتيب.

use crate::bounds::{log_line, DictValue, ListValue, PrefService, Value};
use crate::mojom::{Container, Icon, NewTabTarget};
use crate::pref_names;

const CONTAINER_ID_KEY: &str = "container_id";
const TEMPORARY_CONTAINER_KEY: &str = "temporary_container";
const ASK_EACH_TIME_KEY: &str = "ask_each_time";

fn check_feature_enabled(containers_feature_enabled: bool) {
    if !containers_feature_enabled {
        panic!("CHECK failed: base::FeatureList::IsEnabled(features::kContainers)");
    }
}

fn container_from_dict(dict: &DictValue) -> Option<Container> {
    let id = dict.find_string("id");
    let name = dict.find_string("name");
    let icon = dict.find_int("icon");
    let background_color = dict.find_int("background_color");
    let (Some(id), Some(name), Some(icon), Some(background_color)) =
        (id, name, icon, background_color)
    else {
        log_line("Container is missing id, name, icon, or background_color");
        return None;
    };
    Some(Container::new(
        id.to_string(),
        name.to_string(),
        Icon(icon),
        background_color as u32,
    ))
}

fn container_to_dict(container: &Container) -> DictValue {
    DictValue::default()
        .set("id", Value::String(container.id.clone()))
        .set("name", Value::String(container.name.clone()))
        .set("icon", Value::Int(container.icon.0))
        .set(
            "background_color",
            Value::Int(container.background_color as i32),
        )
}

fn get_containers_from_list(list: &ListValue) -> Vec<Container> {
    let mut containers = Vec::new();
    for container in &list.0 {
        let Some(dict) = container.get_dict() else {
            log_line("Container is not a dictionary");
            continue;
        };
        if let Some(parsed) = container_from_dict(dict) {
            containers.push(parsed);
        }
    }
    containers
}

/// Returns the list of containers stored in preferences.
pub fn get_containers_from_prefs(
    containers_feature_enabled: bool,
    prefs: &PrefService,
) -> Vec<Container> {
    check_feature_enabled(containers_feature_enabled);
    get_containers_from_list(&prefs.get_list(pref_names::CONTAINERS_LIST))
}

/// Returns the container with `id` from the synced containers
/// preferences, or null if it is not present.
pub fn get_container_from_prefs(
    containers_feature_enabled: bool,
    prefs: &PrefService,
    id: &str,
) -> Option<Container> {
    check_feature_enabled(containers_feature_enabled);
    get_containers_from_prefs(containers_feature_enabled, prefs)
        .into_iter()
        .find(|container| container.id == id)
}

/// Stores the provided list of containers in preferences.
pub fn set_containers_to_prefs(
    containers_feature_enabled: bool,
    containers: &[Container],
    prefs: &mut PrefService,
) {
    check_feature_enabled(containers_feature_enabled);
    prefs.set_list(
        pref_names::CONTAINERS_LIST,
        convert_containers_to_list_value(containers),
    );
}

/// Returns the list of locally used containers.
pub fn get_locally_used_containers_from_prefs(
    containers_feature_enabled: bool,
    prefs: &PrefService,
) -> Vec<Container> {
    check_feature_enabled(containers_feature_enabled);
    let mut containers = Vec::new();
    for item in prefs
        .get_dict(pref_names::LOCALLY_USED_CONTAINERS)
        .0
        .values()
    {
        let Some(dict) = item.get_dict() else {
            log_line("Used container snapshot is not a dictionary");
            continue;
        };
        if let Some(parsed) = container_from_dict(dict) {
            containers.push(parsed);
        }
    }
    containers
}

/// Returns the locally used container snapshot with `id`, or
/// null if it is not present.
pub fn get_locally_used_container_from_prefs(
    containers_feature_enabled: bool,
    prefs: &PrefService,
    id: &str,
) -> Option<Container> {
    check_feature_enabled(containers_feature_enabled);
    if let Some(value) = prefs
        .get_dict(pref_names::LOCALLY_USED_CONTAINERS)
        .find_dict(id)
        .cloned()
    {
        return container_from_dict(&value);
    }
    None
}

/// Upserts a locally used container snapshot. `CHECK(container)`
/// في الأصل: الحاوية الفارغة إيقاف فوري.
pub fn set_locally_used_container_to_prefs(
    containers_feature_enabled: bool,
    container: Option<&Container>,
    prefs: &mut PrefService,
) {
    check_feature_enabled(containers_feature_enabled);
    let Some(container) = container else {
        panic!("CHECK failed: container");
    };
    let mut update = prefs.get_dict(pref_names::LOCALLY_USED_CONTAINERS);
    update.set_in_place(&container.id, Value::Dict(container_to_dict(container)));
    prefs.set_dict(pref_names::LOCALLY_USED_CONTAINERS, update);
}

/// Returns true if a locally used container snapshot is present.
pub fn has_locally_used_container_in_prefs(
    containers_feature_enabled: bool,
    prefs: &PrefService,
    id: &str,
) -> bool {
    check_feature_enabled(containers_feature_enabled);
    prefs
        .get_dict(pref_names::LOCALLY_USED_CONTAINERS)
        .contains(id)
}

/// Removes a locally used container snapshot.
pub fn remove_locally_used_container_from_prefs(
    containers_feature_enabled: bool,
    id: &str,
    prefs: &mut PrefService,
) {
    check_feature_enabled(containers_feature_enabled);
    if !prefs
        .get_dict(pref_names::LOCALLY_USED_CONTAINERS)
        .contains(id)
    {
        return;
    }
    let mut update = prefs.get_dict(pref_names::LOCALLY_USED_CONTAINERS);
    update.remove(id);
    prefs.set_dict(pref_names::LOCALLY_USED_CONTAINERS, update);
}

/// Converts a list of containers to a base::ListValue. بلا CHECK
/// feature كما الأصل.
pub fn convert_containers_to_list_value(containers: &[Container]) -> ListValue {
    let mut list = ListValue::default();
    for container in containers {
        list.append(Value::Dict(container_to_dict(container)));
    }
    list
}

/// Returns null for "no container" (the registered default).
pub fn get_new_tab_target_from_prefs(
    containers_feature_enabled: bool,
    prefs: &PrefService,
) -> Option<NewTabTarget> {
    check_feature_enabled(containers_feature_enabled);
    let dict = prefs.get_dict(pref_names::NEW_TAB_TARGET);
    if let Some(container_id) = dict.find_string(CONTAINER_ID_KEY) {
        if !container_id.is_empty() {
            return Some(NewTabTarget::ContainerId(container_id.to_string()));
        }
    }
    if dict.find_bool(TEMPORARY_CONTAINER_KEY).unwrap_or(false) {
        return Some(NewTabTarget::TemporaryContainer(true));
    }
    if dict.find_bool(ASK_EACH_TIME_KEY).unwrap_or(false) {
        return Some(NewTabTarget::AskEachTime(true));
    }
    None
}

/// A null `target` stores "no container".
pub fn set_new_tab_target_to_prefs(
    containers_feature_enabled: bool,
    target: Option<&NewTabTarget>,
    prefs: &mut PrefService,
) {
    check_feature_enabled(containers_feature_enabled);
    let mut dict = DictValue::default();
    if let Some(target) = target {
        match target {
            NewTabTarget::ContainerId(container_id) => {
                dict.set_in_place(CONTAINER_ID_KEY, Value::String(container_id.clone()));
            }
            NewTabTarget::TemporaryContainer(_) => {
                dict.set_in_place(TEMPORARY_CONTAINER_KEY, Value::Bool(true));
            }
            NewTabTarget::AskEachTime(_) => {
                dict.set_in_place(ASK_EACH_TIME_KEY, Value::Bool(true));
            }
        }
    }
    prefs.set_dict(pref_names::NEW_TAB_TARGET, dict);
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::bounds::Channel;
    use crate::bounds::{
        PrefRegistrySyncable, SK_COLOR_BLACK, SK_COLOR_BLUE, SK_COLOR_RED, SK_COLOR_WHITE,
    };
    use crate::default_containers_list::tests::{default_colors, default_names};
    use crate::prefs_registration::register_profile_prefs;

    /// `ContainersPrefsTest::SetUp`: تفعيل feature وتسجيل prefs.
    pub(crate) fn registered_prefs() -> PrefService {
        let mut registry = PrefRegistrySyncable::new();
        register_profile_prefs(
            &mut registry,
            Channel::Unknown,
            None,
            Some(default_colors()),
            default_names(),
        );
        registry.into_prefs()
    }

    fn container(id: &str, name: &str, icon: Icon, color: u32) -> Container {
        Container::new(id.to_string(), name.to_string(), icon, color)
    }

    /// انعكاس `SetAndGetContainerList`.
    #[test]
    fn set_and_get_container_list() {
        let mut prefs = registered_prefs();
        let test_containers = vec![
            container(
                "test-id-1",
                "Test Container 1",
                Icon::PERSONAL,
                SK_COLOR_WHITE,
            ),
            container("test-id-2", "Test Container 2", Icon::WORK, SK_COLOR_BLACK),
        ];
        set_containers_to_prefs(true, &test_containers, &mut prefs);
        let retrieved = get_containers_from_prefs(true, &prefs);
        assert_eq!(retrieved.len(), 2);
        assert_eq!(retrieved[0].id, "test-id-1");
        assert_eq!(retrieved[0].name, "Test Container 1");
        assert_eq!(retrieved[0].icon, Icon::PERSONAL);
        assert_eq!(retrieved[0].background_color, SK_COLOR_WHITE);
        assert_eq!(retrieved[1].id, "test-id-2");
        assert_eq!(retrieved[1].name, "Test Container 2");
        assert_eq!(retrieved[1].icon, Icon::WORK);
        assert_eq!(retrieved[1].background_color, SK_COLOR_BLACK);
    }

    /// انعكاس `GetContainerListInvalidData` بنفس الترتيب.
    #[test]
    fn get_container_list_invalid_data() {
        let mut prefs = registered_prefs();
        let mut invalid_list = ListValue::default();
        invalid_list.append(Value::Int(42));
        invalid_list.append(Value::Dict(
            DictValue::default()
                .set("id", Value::String("test-id".to_string()))
                .set("icon", Value::Int(Icon::PERSONAL.0))
                .set("background_color", Value::Int(SK_COLOR_WHITE as i32)),
        ));
        invalid_list.append(Value::Dict(
            DictValue::default()
                .set("name", Value::String("Test Container".to_string()))
                .set("icon", Value::Int(Icon::PERSONAL.0))
                .set("background_color", Value::Int(SK_COLOR_WHITE as i32)),
        ));
        invalid_list.append(Value::Dict(
            DictValue::default()
                .set("id", Value::String("test-id".to_string()))
                .set("name", Value::String("Test Container".to_string()))
                .set("background_color", Value::Int(SK_COLOR_WHITE as i32)),
        ));
        invalid_list.append(Value::Dict(
            DictValue::default()
                .set("id", Value::String("test-id".to_string()))
                .set("name", Value::String("Test Container".to_string()))
                .set("icon", Value::Int(Icon::PERSONAL.0)),
        ));
        prefs.set_list(pref_names::CONTAINERS_LIST, invalid_list);
        assert!(get_containers_from_prefs(true, &prefs).is_empty());
    }

    /// انعكاس `SetContainerListEmpty`.
    #[test]
    fn set_container_list_empty() {
        let mut prefs = registered_prefs();
        set_containers_to_prefs(true, &[], &mut prefs);
        assert!(prefs.get_list(pref_names::CONTAINERS_LIST).empty());
    }

    /// انعكاس `GetContainerById`.
    #[test]
    fn get_container_by_id() {
        let mut prefs = registered_prefs();
        let test_containers = vec![
            container(
                "test-id-1",
                "Test Container 1",
                Icon::PERSONAL,
                SK_COLOR_WHITE,
            ),
            container("test-id-2", "Test Container 2", Icon::WORK, SK_COLOR_BLACK),
        ];
        set_containers_to_prefs(true, &test_containers, &mut prefs);
        let found = get_container_from_prefs(true, &prefs, "test-id-2").expect("container");
        assert_eq!(found.name, "Test Container 2");
        assert_eq!(found.icon, Icon::WORK);
        assert!(get_container_from_prefs(true, &prefs, "missing-id").is_none());
    }

    /// انعكاس `SetAndGetLocallyUsedContainer`.
    #[test]
    fn set_and_get_locally_used_container() {
        let mut prefs = registered_prefs();
        let used = container("used-id", "Used Container", Icon::SHOPPING, SK_COLOR_BLUE);
        assert!(!has_locally_used_container_in_prefs(
            true, &prefs, "used-id"
        ));
        set_locally_used_container_to_prefs(true, Some(&used), &mut prefs);
        assert!(has_locally_used_container_in_prefs(true, &prefs, "used-id"));
        assert!(!has_locally_used_container_in_prefs(
            true, &prefs, "other-id"
        ));
        let retrieved =
            get_locally_used_container_from_prefs(true, &prefs, "used-id").expect("used");
        assert_eq!(retrieved.name, "Used Container");
        assert_eq!(retrieved.icon, Icon::SHOPPING);
        assert_eq!(retrieved.background_color, SK_COLOR_BLUE);
        let all_used = get_locally_used_containers_from_prefs(true, &prefs);
        assert_eq!(all_used.len(), 1);
        assert_eq!(all_used[0].id, "used-id");
    }

    /// انعكاس `UpdateAndRemoveLocallyUsedContainer`.
    #[test]
    fn update_and_remove_locally_used_container() {
        let mut prefs = registered_prefs();
        set_locally_used_container_to_prefs(
            true,
            Some(&container(
                "used-id",
                "Used Container",
                Icon::SHOPPING,
                SK_COLOR_BLUE,
            )),
            &mut prefs,
        );
        set_locally_used_container_to_prefs(
            true,
            Some(&container(
                "used-id",
                "Updated Container",
                Icon::WORK,
                SK_COLOR_RED,
            )),
            &mut prefs,
        );
        let retrieved =
            get_locally_used_container_from_prefs(true, &prefs, "used-id").expect("used");
        assert_eq!(retrieved.name, "Updated Container");
        assert_eq!(retrieved.icon, Icon::WORK);
        assert_eq!(retrieved.background_color, SK_COLOR_RED);
        remove_locally_used_container_from_prefs(true, "used-id", &mut prefs);
        assert!(get_locally_used_container_from_prefs(true, &prefs, "used-id").is_none());
        assert!(get_locally_used_containers_from_prefs(true, &prefs).is_empty());
    }

    /// انعكاس `NewTabTarget_DefaultsToNoContainer` و
    /// `NewTabTarget_RoundTrip` بترتيبهما.
    #[test]
    fn new_tab_target_round_trip() {
        let mut prefs = registered_prefs();
        assert!(get_new_tab_target_from_prefs(true, &prefs).is_none());

        set_new_tab_target_to_prefs(
            true,
            Some(&NewTabTarget::ContainerId("container-id".to_string())),
            &mut prefs,
        );
        let read = get_new_tab_target_from_prefs(true, &prefs).expect("target");
        assert!(read.is_container_id());
        assert_eq!(read.container_id(), Some("container-id"));

        set_new_tab_target_to_prefs(
            true,
            Some(&NewTabTarget::TemporaryContainer(true)),
            &mut prefs,
        );
        let read = get_new_tab_target_from_prefs(true, &prefs).expect("target");
        assert!(read.is_temporary_container());

        set_new_tab_target_to_prefs(true, Some(&NewTabTarget::AskEachTime(true)), &mut prefs);
        let read = get_new_tab_target_from_prefs(true, &prefs).expect("target");
        assert!(read.is_ask_each_time());

        set_new_tab_target_to_prefs(true, None, &mut prefs);
        assert!(get_new_tab_target_from_prefs(true, &prefs).is_none());
        assert!(prefs.get_dict(pref_names::NEW_TAB_TARGET).empty());
    }

    // مواضع CHECK في prefs.cc: feature في كل دالة عامة عدا
    // ConvertContainersToListValue، وCHECK(container). إيقاف
    // فوري كما بندا 19/20؛ مستحيل في التشغيل الصحيح لأن
    // المستدعين لا يصلون هنا والـfeature معطلة.
    #[test]
    #[should_panic(expected = "CHECK failed: base::FeatureList::IsEnabled(features::kContainers)")]
    fn check_feature_get_containers() {
        let prefs = PrefService::new();
        let _ = get_containers_from_prefs(false, &prefs);
    }
    #[test]
    #[should_panic(expected = "CHECK failed: base::FeatureList::IsEnabled(features::kContainers)")]
    fn check_feature_get_container() {
        let prefs = PrefService::new();
        let _ = get_container_from_prefs(false, &prefs, "id");
    }
    #[test]
    #[should_panic(expected = "CHECK failed: base::FeatureList::IsEnabled(features::kContainers)")]
    fn check_feature_set_containers() {
        let mut prefs = PrefService::new();
        set_containers_to_prefs(false, &[], &mut prefs);
    }
    #[test]
    #[should_panic(expected = "CHECK failed: base::FeatureList::IsEnabled(features::kContainers)")]
    fn check_feature_get_locally_used_containers() {
        let prefs = PrefService::new();
        let _ = get_locally_used_containers_from_prefs(false, &prefs);
    }
    #[test]
    #[should_panic(expected = "CHECK failed: base::FeatureList::IsEnabled(features::kContainers)")]
    fn check_feature_get_locally_used_container() {
        let prefs = PrefService::new();
        let _ = get_locally_used_container_from_prefs(false, &prefs, "id");
    }
    #[test]
    #[should_panic(expected = "CHECK failed: base::FeatureList::IsEnabled(features::kContainers)")]
    fn check_feature_set_locally_used_container() {
        let mut prefs = PrefService::new();
        let used = container("used-id", "Used", Icon::DEFAULT, SK_COLOR_BLUE);
        set_locally_used_container_to_prefs(false, Some(&used), &mut prefs);
    }
    #[test]
    #[should_panic(expected = "CHECK failed: container")]
    fn check_container_set_locally_used() {
        let mut prefs = PrefService::new();
        set_locally_used_container_to_prefs(true, None, &mut prefs);
    }
    #[test]
    #[should_panic(expected = "CHECK failed: base::FeatureList::IsEnabled(features::kContainers)")]
    fn check_feature_has_locally_used() {
        let prefs = PrefService::new();
        let _ = has_locally_used_container_in_prefs(false, &prefs, "id");
    }
    #[test]
    #[should_panic(expected = "CHECK failed: base::FeatureList::IsEnabled(features::kContainers)")]
    fn check_feature_remove_locally_used() {
        let mut prefs = PrefService::new();
        remove_locally_used_container_from_prefs(false, "id", &mut prefs);
    }
    #[test]
    #[should_panic(expected = "CHECK failed: base::FeatureList::IsEnabled(features::kContainers)")]
    fn check_feature_get_new_tab_target() {
        let prefs = PrefService::new();
        let _ = get_new_tab_target_from_prefs(false, &prefs);
    }
    #[test]
    #[should_panic(expected = "CHECK failed: base::FeatureList::IsEnabled(features::kContainers)")]
    fn check_feature_set_new_tab_target() {
        let mut prefs = PrefService::new();
        set_new_tab_target_to_prefs(false, None, &mut prefs);
    }
}
