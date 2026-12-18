use onyx_rust_installer::*;

fn roots() -> WindowsRoots {
    WindowsRoots {
        program_files: r"C:\Program Files".into(),
        local_app_data: r"C:\Users\abdullah\AppData\Local".into(),
        desktop: r"C:\Users\abdullah\Desktop".into(),
        start_menu_programs:
            r"C:\Users\abdullah\AppData\Roaming\Microsoft\Windows\Start Menu\Programs".into(),
        taskbar_pinned: r"C:\Users\abdullah\AppData\Roaming\Microsoft\Internet Explorer\Quick Launch\User Pinned\TaskBar".into(),
    }
}

#[test]
fn prefers_admin_falls_back_to_per_user_without_error() {
    // تجربة الأصل: رفض UAC لا يفشل التثبيت.
    assert_eq!(
        decide_scope(NeedsAdmin::Prefers, Elevation::Denied),
        Ok(InstallScope::PerUser)
    );
    assert_eq!(
        decide_scope(NeedsAdmin::Prefers, Elevation::Granted),
        Ok(InstallScope::System)
    );
    assert_eq!(
        decide_scope(NeedsAdmin::Never, Elevation::Granted),
        Ok(InstallScope::PerUser)
    );
    assert!(decide_scope(NeedsAdmin::Required, Elevation::Denied).is_err());
}

#[test]
fn paths_mirror_original_layout_with_own_identity() {
    let sys = InstallPaths::new(&roots(), InstallScope::System, Channel::Stable, "1.2.3.4");
    assert_eq!(
        sys.browser_exe,
        r"C:\Program Files\ONYX\ONYX-RUST\Application\onyx-rust.exe"
    );
    assert_eq!(
        sys.setup_exe,
        r"C:\Program Files\ONYX\ONYX-RUST\Application\1.2.3.4\setup.exe"
    );
    // البيانات في LocalAppData دائمًا، منفصلة عن Application.
    assert_eq!(
        sys.user_data_dir,
        r"C:\Users\abdullah\AppData\Local\ONYX\ONYX-RUST\User Data"
    );
    let user = InstallPaths::new(&roots(), InstallScope::PerUser, Channel::Beta, "1.2.3.4");
    assert!(user
        .browser_exe
        .contains(r"AppData\Local\ONYX\ONYX-RUST-Beta\Application"));
    assert!(user.desktop_shortcut.ends_with("ONYX RUST Beta.lnk"));
}

#[test]
fn install_plan_has_no_wizard_and_launches_first_run() {
    let plan = plan_install(
        &roots(),
        InstallerVariant::StubOnline,
        Elevation::Granted,
        Channel::Stable,
        "1.2.3.4",
        false,
    )
    .unwrap();
    assert_eq!(plan.steps.first(), Some(&InstallStep::DownloadPayload));
    assert_eq!(plan.steps.last(), Some(&InstallStep::LaunchFirstRun));
    assert!(plan.steps.contains(&InstallStep::CreateShortcuts));
    assert!(plan.steps.contains(&InstallStep::ScheduleUpdateTasks));

    let silent = plan_install(
        &roots(),
        InstallerVariant::Silent,
        Elevation::NotAttempted,
        Channel::Stable,
        "1.2.3.4",
        false,
    )
    .unwrap();
    assert_eq!(silent.scope, InstallScope::PerUser);
    assert!(!silent.steps.contains(&InstallStep::LaunchFirstRun));
    assert!(!silent.steps.contains(&InstallStep::DownloadPayload));

    let offline = plan_install(
        &roots(),
        InstallerVariant::StandaloneOffline,
        Elevation::Denied,
        Channel::Stable,
        "1.2.3.4",
        true,
    )
    .unwrap();
    assert!(!offline.steps.contains(&InstallStep::DownloadPayload));
    assert!(!offline.steps.contains(&InstallStep::LaunchFirstRun));
}

#[test]
fn registry_and_associations_use_own_names() {
    let reg = RegistryPlan::new(InstallScope::System, Channel::Stable);
    assert_eq!(reg.hive, "HKLM");
    assert!(reg.clients_key.contains(APP_GUID));
    assert!(reg.uninstall_key.ends_with("ONYX RUST"));
    let assoc = associations(Channel::Stable);
    assert!(assoc.contains(&("https", "OnyxRustHTML")));
    assert!(assoc.contains(&(".pdf", "OnyxRustFile")));
    assert!(assoc.contains(&(".svg", "OnyxRustFile")));
    // لا أثر لهوية Brave في أي اسم مولّد.
    for (_, prog) in &assoc {
        assert!(!prog.to_lowercase().contains("brave"));
    }
}

#[test]
fn uninstall_preserves_data_by_default() {
    let keep = plan_uninstall(false);
    assert!(!keep.delete_user_data);
    assert!(keep.remove_application && keep.remove_shortcuts && keep.remove_update_tasks);
    assert_eq!(keep.post_uninstall_url, None);
    assert!(plan_uninstall(true).delete_user_data);
}

#[test]
fn update_prefers_delta_and_keeps_full_fallback() {
    assert_eq!(plan_update(true, false), UpdateKind::Delta);
    assert_eq!(plan_update(true, true), UpdateKind::Full);
    assert_eq!(plan_update(false, false), UpdateKind::Full);
    assert_eq!(
        update_task_name(InstallScope::System),
        "OnyxRustUpdateTaskMachine"
    );
    assert_eq!(
        update_task_name(InstallScope::PerUser),
        "OnyxRustUpdateTaskUser"
    );
}

#[test]
fn args_parse_and_reject_unknown() {
    let a = parse_args(["--silent", "--do-not-launch-browser"]).unwrap();
    assert!(a.silent && a.do_not_launch_browser);
    assert!(parse_args(["--bogus"]).is_err());
    assert!(parse_args(["--delete-profile"]).is_err());
    assert!(parse_args(["--uninstall", "--delete-profile"]).is_ok());
}

#[test]
fn payload_manifest_validation() {
    let ok = PayloadManifest {
        version: "1.2.3.4".into(),
        channel: Channel::Stable,
        archive_sha256: "a".repeat(64),
        files: vec!["onyx-rust.exe".into(), "setup.exe".into()],
    };
    assert!(validate_payload(&ok).is_ok());
    let mut bad = ok.clone();
    bad.version = "1.2".into();
    assert!(validate_payload(&bad).is_err());
    let mut bad = ok;
    bad.files.retain(|f| f != "setup.exe");
    assert!(validate_payload(&bad).is_err());
}

#[test]
fn approved_icon_is_pinned_and_untouched_by_installer() {
    assert_eq!(ICON_PATH, "assets/onyx-rust-icon.ico");
    assert_eq!(ICON_SHA256.len(), 64);
    assert!(ICON_SHA256.bytes().all(|b| b.is_ascii_hexdigit()));
}

#[test]
fn scope_matrix_remaining_combinations() {
    assert_eq!(
        decide_scope(NeedsAdmin::Never, Elevation::Denied),
        Ok(InstallScope::PerUser)
    );
    assert_eq!(
        decide_scope(NeedsAdmin::Never, Elevation::NotAttempted),
        Ok(InstallScope::PerUser)
    );
    assert_eq!(
        decide_scope(NeedsAdmin::Prefers, Elevation::NotAttempted),
        Ok(InstallScope::PerUser)
    );
    assert_eq!(
        decide_scope(NeedsAdmin::Required, Elevation::Granted),
        Ok(InstallScope::System)
    );
    assert!(decide_scope(NeedsAdmin::Required, Elevation::NotAttempted).is_err());
}

#[test]
fn all_channels_have_own_distinct_identity() {
    let channels = [
        Channel::Stable,
        Channel::Beta,
        Channel::Dev,
        Channel::Nightly,
    ];
    let mut dirs = Vec::new();
    let mut html_ids = Vec::new();
    let mut file_ids = Vec::new();
    for ch in channels {
        dirs.push(ch.product_dir());
        html_ids.push(ch.html_prog_id().to_string());
        file_ids.push(ch.file_prog_id().to_string());
        assert!(ch.product_dir().starts_with("ONYX-RUST"));
        assert!(ch.shortcut_name().starts_with(PRODUCT_NAME));
        for (key, prog) in associations(ch) {
            assert!(!key.is_empty());
            assert!(!prog.to_lowercase().contains("brave"));
        }
        let reg = RegistryPlan::new(InstallScope::PerUser, ch);
        assert_eq!(reg.hive, "HKCU");
        assert!(reg.capabilities_key.contains(&ch.product_dir()));
        assert!(reg.clients_key.contains(APP_GUID));
    }
    for list in [&dirs, &html_ids, &file_ids] {
        let mut sorted = list.clone();
        sorted.sort();
        sorted.dedup();
        assert_eq!(
            sorted.len(),
            list.len(),
            "channel identities must be distinct"
        );
    }
    assert_eq!(associations(Channel::Stable).len(), 8);
}

#[test]
fn variants_match_original_experience_names_and_admin() {
    assert_eq!(
        InstallerVariant::StubOnline.file_name(),
        "OnyxRustSetup.exe"
    );
    assert_eq!(
        InstallerVariant::StandaloneOffline.file_name(),
        "OnyxRustStandaloneSetup.exe"
    );
    assert_eq!(
        InstallerVariant::Silent.file_name(),
        "OnyxRustSilentSetup.exe"
    );
    assert_eq!(
        InstallerVariant::StubOnline.needs_admin(),
        NeedsAdmin::Prefers
    );
    assert_eq!(
        InstallerVariant::StandaloneOffline.needs_admin(),
        NeedsAdmin::Prefers
    );
    assert_eq!(InstallerVariant::Silent.needs_admin(), NeedsAdmin::Never);
    assert!(InstallerVariant::Silent.silent());
    assert!(!InstallerVariant::StubOnline.silent());
}

#[test]
fn args_previous_version_and_force_uninstall() {
    let a = parse_args(["--force-uninstall", "--delete-profile"]).unwrap();
    assert!(a.uninstall && a.force_uninstall && a.delete_profile);
    let a = parse_args([
        "--check-for-update",
        "--verbose-logging",
        "--system-level",
        "--previous-version=1.2.3.4",
    ])
    .unwrap();
    assert!(a.check_for_update && a.verbose_logging && a.system_level);
    assert_eq!(a.previous_version.as_deref(), Some("1.2.3.4"));
    assert!(parse_args(["--previous-version="]).is_err());
    assert!(parse_args(["--previous-version"]).is_err());
    assert!(parse_args(["-silent"]).is_err());
}

#[test]
fn payload_validation_rejects_bad_hash_and_escaping_paths() {
    let base = PayloadManifest {
        version: "1.2.3.4".into(),
        channel: Channel::Stable,
        archive_sha256: "b".repeat(64),
        files: vec![
            "onyx-rust.exe".into(),
            "setup.exe".into(),
            r"locales\ar.pak".into(),
        ],
    };
    assert!(validate_payload(&base).is_ok());
    for bad_version in ["1.2.3", "1.2.3.4.5", "1.2.3.x", "1..3.4", ""] {
        let mut m = base.clone();
        m.version = bad_version.into();
        assert!(validate_payload(&m).is_err(), "version {bad_version:?}");
    }
    for bad_hash in [
        "b".repeat(63),
        "b".repeat(65),
        "z".repeat(64),
        String::new(),
    ] {
        let mut m = base.clone();
        m.archive_sha256 = bad_hash;
        assert!(validate_payload(&m).is_err());
    }
    let mut m = base.clone();
    m.files.retain(|f| f != "onyx-rust.exe");
    assert!(validate_payload(&m).is_err());
    for escaping in [
        r"..\evil.exe",
        r"C:\evil.exe",
        r"\evil.exe",
        "a/../../evil.exe",
        "",
    ] {
        let mut m = base.clone();
        m.files.push(escaping.into());
        assert!(validate_payload(&m).is_err(), "path {escaping:?}");
    }
}

#[test]
fn paths_tolerate_trailing_backslashes_in_roots() {
    let mut r = roots();
    r.program_files = r"C:\Program Files\".into();
    r.local_app_data = r"C:\Users\abdullah\AppData\Local\".into();
    let p = InstallPaths::new(&r, InstallScope::System, Channel::Stable, "1.2.3.4");
    assert_eq!(
        p.browser_exe,
        r"C:\Program Files\ONYX\ONYX-RUST\Application\onyx-rust.exe"
    );
    assert!(!p.user_data_dir.contains(r"\\"));
    // البيانات منفصلة عن مجلد التطبيق حتى ينجو التحديث/الإلغاء بها.
    assert!(!p.user_data_dir.starts_with(&p.application_dir));
}
