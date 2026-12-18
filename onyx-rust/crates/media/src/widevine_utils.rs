// Copyright (c) 2019 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! ترجمة حرفية لـ`browser/widevine/widevine_utils.h` و
//! `.cc` من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1).
//!
//! تعليق الترويسة كما الأصل: على Android يُكتب
//! `kWidevineEnabled` عبر `EnableWidevineCdm()` لطلب
//! الإذن، لكن قراءته وكتابته في شاشة التفضيلات عبر
//! `BraveLocalState.java` (خارج هذا المسار، MEDIA-07).
//!
//! حدود Chromium بأسماء الأصل بلا تنفيذ مخترع:
//! `g_browser_process->local_state()` يمرَّر هنا صراحة
//! [`PrefService`]، و`g_browser_process->component_updater()`
//! مع `RegisterWidevineCdmComponent` (Chromium) و
//! `brave_component_updater::BraveOnDemandUpdater::
//! EnsureInstalled` (مكوّن آخر) خلف [`WidevineCdmRegistrar`]
//! و[`BraveOnDemandUpdater`]. أعلام البناء قيم صريحة
//! (MEDIA-07). جلب مكوّن Widevine نفسه من Google بترخيصه
//! عيب صريح لا كود مخترع (MEDIA-01).

use crate::bounds::{BuildFlags, PrefRegistrySimple, PrefService, WidevineResourceId};
use crate::pref_names::K_WIDEVINE_ENABLED;
use crate::widevine_constants::K_WIDEVINE_COMPONENT_ID;

/// حد `brave_component_updater::BraveOnDemandUpdater`
/// (`components/brave_component_updater/browser/
/// brave_on_demand_updater.h`، خارج هذا المسار) بقدر ما
/// يستعمله الأصل: `EnsureInstalled(component_id)`.
pub trait BraveOnDemandUpdater {
    /// يقابل `BraveOnDemandUpdater::GetInstance()->
    /// EnsureInstalled(component_id)`.
    fn ensure_installed(&mut self, component_id: &str);
}

/// حد تسجيل مكوّن Widevine في Chromium:
/// `RegisterWidevineCdmComponent(component_updater, callback)`
/// (`chrome/browser/component_updater/
/// widevine_cdm_component_installer.h`). الـcallback في
/// الأصل `base::BindOnce(&InstallWidevineOnceRegistered)`
/// ويُستدعى بعد التسجيل؛ هنا يمرَّر إغلاقًا `FnOnce` بنفس
/// الدور حتى يبقى ترتيب الأصل قابلًا للاختبار ولا يمكن
/// استدعاؤه مرتين (مراجعة 7، R7-MEDIA-06: كان `FnMut`).
/// تنفيذ التسجيل
/// وتجاوز `RequiresNetworkEncryption` عند حد الربط
/// (MEDIA-04).
pub trait WidevineCdmRegistrar {
    /// يقابل `RegisterWidevineCdmComponent(cus, callback)`.
    fn register_widevine_cdm_component(&mut self, on_registered: Box<dyn FnOnce() + '_>);
}

/// يقابل `IsWidevineEnabled()` في `widevine_utils.cc`.
/// تعليق الأصل كما هو: «N.B.: As of this writing,
/// kWidevineEnabled is also queried in other places. If you
/// want to change the logic for enabling Widevine, then you
/// need to change those other places as well.»
pub fn is_widevine_enabled(local_state: &dyn PrefService) -> bool {
    local_state.get_boolean(K_WIDEVINE_ENABLED)
}

/// يقابل `SetWidevineEnabled(bool opted_in)` في
/// `widevine_utils.cc`: كتابة `kWidevineEnabled` في
/// local state.
pub fn set_widevine_enabled(local_state: &mut dyn PrefService, opted_in: bool) {
    local_state.set_boolean(K_WIDEVINE_ENABLED, opted_in);
}

/// يقابل `RegisterWidevineLocalstatePrefs(PrefRegistrySimple*)`
/// في `widevine_utils.cc`: تسجيل `kWidevineEnabled`
/// بقيمة افتراضية `false`.
pub fn register_widevine_localstate_prefs(registry: &mut dyn PrefRegistrySimple) {
    registry.register_boolean_pref(K_WIDEVINE_ENABLED, false);
}

/// يقابل `EnableWidevineCdm()` في `widevine_utils.cc`
/// بفروعها وترتيبها: إن كان مفعّلًا عودة فورية؛ وإلا
/// كتابة الموافقة، ثم — حين
/// `BUILDFLAG(ENABLE_WIDEVINE_CDM_COMPONENT)` — تسجيل
/// المكوّن مع callback التثبيت عند التسجيل
/// (`InstallWidevineOnceRegistered` في الأصل، الذي يستدعي
/// `EnsureInstalled(kWidevineComponentId)`).
pub fn enable_widevine_cdm(
    local_state: &mut dyn PrefService,
    flags: BuildFlags,
    registrar: &mut dyn WidevineCdmRegistrar,
    on_demand_updater: &mut dyn BraveOnDemandUpdater,
) {
    if is_widevine_enabled(local_state) {
        return;
    }

    set_widevine_enabled(local_state, true);
    if flags.enable_widevine_cdm_component {
        // InstallWidevineOnceRegistered في الأصل.
        registrar.register_widevine_cdm_component(Box::new(|| {
            on_demand_updater.ensure_installed(K_WIDEVINE_COMPONENT_ID);
        }));
    }
}

/// يقابل `DisableWidevineCdm()` في `widevine_utils.cc`:
/// إن لم يكن مفعّلًا عودة فورية؛ وإلا كتابة عدم الموافقة.
/// لا إلغاء تسجيل ولا حذف مكوّن في الأصل، فلا يُخترع هنا.
pub fn disable_widevine_cdm(local_state: &mut dyn PrefService) {
    if !is_widevine_enabled(local_state) {
        return;
    }

    set_widevine_enabled(local_state, false);
}

/// يقابل `GetWidevinePermissionRequestTextFrangmentResourceId
/// (bool for_restart)` في `widevine_utils.cc` (الاسم بخطئه
/// الإملائي `Frangment` كما الأصل) بفروع منصاته:
/// Linux يميّز إعادة التشغيل من التثبيت، وAndroid مورد
/// واحد بصرف النظر عن `for_restart`، وما عداهما المورد
/// العام. الأصل يعيد `int` معرّف grit؛ هنا اسم المورد
/// لأن القيم الرقمية ليست في اللقطة (MEDIA-06).
pub fn get_widevine_permission_request_text_frangment_resource_id(
    flags: BuildFlags,
    for_restart: bool,
) -> WidevineResourceId {
    if flags.is_linux {
        if for_restart {
            WidevineResourceId::PermissionRequestTextFragmentRestartBrowser
        } else {
            WidevineResourceId::PermissionRequestTextFragmentInstall
        }
    } else if flags.is_android {
        WidevineResourceId::PermissionRequestTextFragmentAndroid
    } else {
        WidevineResourceId::PermissionRequestTextFragment
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bounds::test_support::TestingPrefService;

    #[derive(Default)]
    struct RecordingRegistrar {
        registrations: usize,
        invoke_callback: bool,
    }

    impl WidevineCdmRegistrar for RecordingRegistrar {
        fn register_widevine_cdm_component(&mut self, on_registered: Box<dyn FnOnce() + '_>) {
            self.registrations += 1;
            if self.invoke_callback {
                on_registered();
            }
        }
    }

    #[derive(Default)]
    struct RecordingOnDemandUpdater {
        ensured: Vec<String>,
    }

    impl BraveOnDemandUpdater for RecordingOnDemandUpdater {
        fn ensure_installed(&mut self, component_id: &str) {
            self.ensured.push(component_id.to_string());
        }
    }

    fn local_state_with_registered_pref() -> TestingPrefService {
        let mut local_state = TestingPrefService::new();
        register_widevine_localstate_prefs(&mut local_state);
        local_state
    }

    #[test]
    fn widevine_utils_test_mirrors_android_unittest() {
        // انعكاس WidevinePermissionAndroidTest.WidevineUtilsTest
        // في widevine_permission_android_unittest.cc، مع
        // SanityCheck: kWidevineEnabled خطأ افتراضيًا.
        let mut local_state = local_state_with_registered_pref();
        let mut registrar = RecordingRegistrar {
            registrations: 0,
            invoke_callback: true,
        };
        let mut updater = RecordingOnDemandUpdater::default();
        assert!(!local_state.get_boolean(K_WIDEVINE_ENABLED));

        enable_widevine_cdm(
            &mut local_state,
            BuildFlags::BRAVE_COMPONENT_CONFIG,
            &mut registrar,
            &mut updater,
        );
        assert!(local_state.get_boolean(K_WIDEVINE_ENABLED));
        assert!(is_widevine_enabled(&local_state));

        disable_widevine_cdm(&mut local_state);
        assert!(!local_state.get_boolean(K_WIDEVINE_ENABLED));
        assert!(!is_widevine_enabled(&local_state));

        set_widevine_enabled(&mut local_state, true);
        assert!(local_state.get_boolean(K_WIDEVINE_ENABLED));
        assert!(is_widevine_enabled(&local_state));
    }

    #[test]
    fn enable_registers_then_installs_once_registered() {
        let mut local_state = local_state_with_registered_pref();
        let mut registrar = RecordingRegistrar {
            registrations: 0,
            invoke_callback: true,
        };
        let mut updater = RecordingOnDemandUpdater::default();

        enable_widevine_cdm(
            &mut local_state,
            BuildFlags::BRAVE_COMPONENT_CONFIG,
            &mut registrar,
            &mut updater,
        );
        assert_eq!(registrar.registrations, 1);
        assert_eq!(updater.ensured, vec![K_WIDEVINE_COMPONENT_ID.to_string()]);

        // مفعّل أصلًا: عودة فورية بلا تسجيل ثانٍ.
        enable_widevine_cdm(
            &mut local_state,
            BuildFlags::BRAVE_COMPONENT_CONFIG,
            &mut registrar,
            &mut updater,
        );
        assert_eq!(registrar.registrations, 1);
        assert_eq!(updater.ensured.len(), 1);
    }

    #[test]
    fn install_waits_for_registration_callback() {
        // مراجعة 7 (R7-MEDIA-06): callback BindOnce لا
        // يُستدعى فلا تثبيت، رغم كتابة الموافقة والتسجيل.
        let mut local_state = local_state_with_registered_pref();
        let mut registrar = RecordingRegistrar {
            registrations: 0,
            invoke_callback: false,
        };
        let mut updater = RecordingOnDemandUpdater::default();

        enable_widevine_cdm(
            &mut local_state,
            BuildFlags::BRAVE_COMPONENT_CONFIG,
            &mut registrar,
            &mut updater,
        );
        assert!(is_widevine_enabled(&local_state));
        assert_eq!(registrar.registrations, 1);
        assert!(updater.ensured.is_empty());
    }

    #[test]
    fn enable_without_cdm_component_only_writes_pref() {
        // فرع غياب ENABLE_WIDEVINE_CDM_COMPONENT في الأصل.
        let mut local_state = local_state_with_registered_pref();
        let mut registrar = RecordingRegistrar::default();
        let mut updater = RecordingOnDemandUpdater::default();
        let flags = BuildFlags {
            enable_widevine_cdm_component: false,
            ..BuildFlags::BRAVE_COMPONENT_CONFIG
        };

        enable_widevine_cdm(&mut local_state, flags, &mut registrar, &mut updater);
        assert!(is_widevine_enabled(&local_state));
        assert_eq!(registrar.registrations, 0);
        assert!(updater.ensured.is_empty());
    }

    #[test]
    fn disable_when_already_disabled_is_noop() {
        let mut local_state = local_state_with_registered_pref();
        disable_widevine_cdm(&mut local_state);
        assert!(!is_widevine_enabled(&local_state));
    }

    #[test]
    fn resource_id_branches_by_platform() {
        let linux = BuildFlags {
            is_linux: true,
            ..BuildFlags::BRAVE_COMPONENT_CONFIG
        };
        assert_eq!(
            get_widevine_permission_request_text_frangment_resource_id(linux, false),
            WidevineResourceId::PermissionRequestTextFragmentInstall
        );
        assert_eq!(
            get_widevine_permission_request_text_frangment_resource_id(linux, true),
            WidevineResourceId::PermissionRequestTextFragmentRestartBrowser
        );

        let android = BuildFlags {
            is_android: true,
            ..BuildFlags::BRAVE_COMPONENT_CONFIG
        };
        for for_restart in [false, true] {
            assert_eq!(
                get_widevine_permission_request_text_frangment_resource_id(android, for_restart),
                WidevineResourceId::PermissionRequestTextFragmentAndroid
            );
        }

        for for_restart in [false, true] {
            assert_eq!(
                get_widevine_permission_request_text_frangment_resource_id(
                    BuildFlags::BRAVE_COMPONENT_CONFIG,
                    for_restart
                ),
                WidevineResourceId::PermissionRequestTextFragment
            );
        }
    }

    #[test]
    fn build_flag_test_mirrors_installer_unittest() {
        // انعكاس WidevineBuildFlag.FlagTest: لا تضمين،
        // والمكوّن مفعّل في إعداد Brave المختبر.
        let flags = BuildFlags::BRAVE_COMPONENT_CONFIG;
        assert!(!flags.bundle_widevine_cdm);
        assert!(flags.enable_widevine_cdm_component);
    }
}
