// Copyright (c) 2026 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! Command line container مكوّن containers — ترجمة حرفية إلى
//! Rust من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفات:
//! - `components/containers/core/browser/command_line_container.h`
//! - `components/containers/core/browser/command_line_container.cc`
//!
//! `CHECK(containers_service)` إيقاف فوري باختبار should_panic.
//! اختبارات `command_line_container_unittest.cc` منعكسة بنفس
//! البيانات والترتيب.

use crate::bounds::{CommandLine, PrefService};
use crate::container_specifier::{ContainerId, ContainerName, ContainerSpecifier};
use crate::containers_service::ContainersService;
use crate::switches;

/// Returns the container to use for the tabs passed via the
/// command line. All command line tabs share the same
/// container, matching the "open in new temporary container"
/// UI.
///
/// `--temporary-container` opens the tabs in a temporary
/// container: a new one, or, when `--container` also gives a
/// name, the temporary container with that name, created on
/// first use so that a later launch can open more tabs in it.
/// `--container` on its own resolves an existing container by
/// name.
///
/// Creating a temporary container persists it, so this must not
/// be called more than once per launch. Returns an empty
/// specifier (no container) when neither switch is given.
pub fn get_container_specifier_for_command_line_tabs(
    command_line: &CommandLine,
    containers_service: Option<&mut ContainersService>,
    prefs: &mut PrefService,
) -> ContainerSpecifier {
    let Some(containers_service) = containers_service else {
        panic!("CHECK failed: containers_service");
    };
    let container_name = command_line.get_switch_value_utf8(switches::CONTAINER);
    if command_line.has_switch(switches::TEMPORARY_CONTAINER) {
        let container = if container_name.is_empty() {
            containers_service.create_and_persist_temporary_container(prefs, None)
        } else {
            containers_service.get_or_create_temporary_container_by_name(prefs, &container_name)
        };
        // Address the temporary container by id: names are not
        // guaranteed to be unique, and a generated one is random.
        return ContainerSpecifier::Id(ContainerId(container.id));
    }
    if !container_name.is_empty() {
        return ContainerSpecifier::Name(ContainerName(container_name));
    }
    ContainerSpecifier::default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::containers_service::tests::fixture;
    use crate::prefs;
    use crate::temporary_container::is_temporary_container_id;

    #[test]
    fn no_switches_returns_empty() {
        let mut f = fixture();
        let command_line = CommandLine::no_program();
        let specifier = get_container_specifier_for_command_line_tabs(
            &command_line,
            Some(&mut f.service),
            &mut f.prefs,
        );
        assert!(matches!(specifier, ContainerSpecifier::Monostate));
    }

    #[test]
    fn container_switch_resolves_by_name() {
        let mut f = fixture();
        let mut command_line = CommandLine::no_program();
        command_line.append_switch_ascii(switches::CONTAINER, "Work");
        let specifier = get_container_specifier_for_command_line_tabs(
            &command_line,
            Some(&mut f.service),
            &mut f.prefs,
        );
        match specifier {
            ContainerSpecifier::Name(name) => assert_eq!(name.value(), "Work"),
            other => panic!("expected ContainerName, got {other:?}"),
        }
    }

    #[test]
    fn temporary_container_switch_creates_temporary() {
        let mut f = fixture();
        let mut command_line = CommandLine::no_program();
        command_line.append_switch(switches::TEMPORARY_CONTAINER);
        let specifier = get_container_specifier_for_command_line_tabs(
            &command_line,
            Some(&mut f.service),
            &mut f.prefs,
        );
        let ContainerSpecifier::Id(id) = specifier else {
            panic!("expected ContainerId");
        };
        assert!(is_temporary_container_id(id.value()), "{}", id.value());
        // The temporary container is persisted so a later launch
        // can reuse it.
        assert!(prefs::get_locally_used_container_from_prefs(true, &f.prefs, id.value()).is_some());
    }

    #[test]
    fn named_temporary_container_is_reused() {
        let mut f = fixture();
        let mut command_line = CommandLine::no_program();
        command_line.append_switch(switches::TEMPORARY_CONTAINER);
        command_line.append_switch_ascii(switches::CONTAINER, "Named");
        let first = get_container_specifier_for_command_line_tabs(
            &command_line,
            Some(&mut f.service),
            &mut f.prefs,
        );
        let ContainerSpecifier::Id(first_id) = first else {
            panic!("expected ContainerId");
        };
        assert!(is_temporary_container_id(first_id.value()));
        let container = f
            .service
            .get_runtime_container_by_id(&f.prefs, first_id.value())
            .expect("container");
        assert_eq!(container.name, "Named");
        // The same name resolves to the same temporary container
        // on a later launch.
        let second = get_container_specifier_for_command_line_tabs(
            &command_line,
            Some(&mut f.service),
            &mut f.prefs,
        );
        let ContainerSpecifier::Id(second_id) = second else {
            panic!("expected ContainerId");
        };
        assert_eq!(first_id.value(), second_id.value());
    }

    /// `CHECK(containers_service)` في command_line_container.cc.
    #[test]
    #[should_panic(expected = "CHECK failed: containers_service")]
    fn check_containers_service() {
        let mut f = fixture();
        let command_line = CommandLine::no_program();
        let _ = get_container_specifier_for_command_line_tabs(&command_line, None, &mut f.prefs);
    }
}
