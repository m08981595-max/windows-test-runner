// Copyright (c) 2023 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! مثبّت مكوّن PSST — ترجمة حرفية إلى Rust من brave-core
//! (MPL 2.0)، commit `94b90e57081f23ad4fed2e803cd5f06a5708a85b`
//! (1.104.1)، الملفات:
//! - `components/psst/core/browser/psst_component_installer.h`
//! - `components/psst/core/browser/psst_component_installer.cc`
//!
//! بنية مجلد المكوّن كما تعليق الأصل:
//! `bchfnigamfmpeanhekjggkphjfobpipo/<component version>/` وفيه
//! `manifest.json` و`psst.json` و`scripts/<name>/user.js|
//! policy.js`. حدود Chromium بأسماء الأصل بلا تنفيذ مخترع
//! (عيب PSST-09): `component_updater::ComponentUpdateService`
//! و`ComponentInstaller` و`BraveOnDemandUpdater` و
//! `crx_file::id_util::GenerateIdFromHash` (بديله الحدّي في
//! `bounds` يتحقق منه معرّف المكوّن الموثق). اسم المكوّن وهاش
//! مفتاحه العام حرفيان كما الأصل؛ مقابل هويتنا ومفتاحنا عيب
//! PSST-08. لا اختبارات أصلية لهذه الوحدة ولا إيقاف فوري فيها:
//! إطفاء الـfeature أو غياب الخدمة عودة مبكرة كما الأصل.

use std::collections::BTreeMap;
use std::path::Path;

use crate::bounds::{generate_id_from_hash, DictValue, FilePath};
use crate::psst_rule_registry::PsstRuleRegistry;

/// `kPsstComponentName` حرفيًا.
pub const K_PSST_COMPONENT_NAME: &str =
    "Brave Privacy Settings Selection for Sites Tool (PSST) Files";

/// `kPsstComponentPublicKeySHA256[32]` ببايتاته حرفيًا وترتيبها؛
/// `static_assert` الأصل على `crypto::kSHA256Length` يقابله طول
/// المصفوفة هنا.
pub const K_PSST_COMPONENT_PUBLIC_KEY_SHA256: [u8; 32] = [
    0x12, 0x75, 0xd8, 0x60, 0xc5, 0xcf, 0x40, 0xd7, 0x4a, 0x96, 0x6a, 0xf7, 0x95, 0xe1, 0xf8, 0xfe,
    0xc7, 0x3c, 0x95, 0x80, 0x00, 0x92, 0x03, 0xe0, 0x99, 0x80, 0x94, 0x66, 0xfd, 0x7f, 0xb2, 0x74,
];

/// `update_client::CrxInstaller::Result` حدّيًا: رمز الخطأ،
/// والصفر نجاح كما `Result(0)` في الأصل.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CrxInstallerResult(pub i32);

/// `update_client::InstallerAttributes` حدّيًا: خريطة سمات
/// فارغة كما يعيدها الأصل.
pub type InstallerAttributes = BTreeMap<String, String>;

/// حد ربط Chromium: `component_updater::ComponentUpdateService`
/// مع `ComponentInstaller::Register(cus, callback)` ونداء ما بعد
/// التسجيل `BraveOnDemandUpdater::EnsureInstalled(id)`، بلا
/// تنفيذ مخترع.
/// نداء ما بعد `ComponentInstaller::Register` في الأصل؛
/// يتلقى الخدمة لينادي `EnsureInstalled` كما lambda الأصل.
pub type RegisterCallback = Box<dyn FnOnce(&mut dyn ComponentUpdateService)>;

pub trait ComponentUpdateService {
    /// تسجيل المثبّت ثم تشغيل النداء الراجع بمعرّف المكوّن كما
    /// تعليق الأصل.
    fn register_component_installer(
        &mut self,
        policy: PsstComponentInstallerPolicy,
        callback: RegisterCallback,
    );
    /// `BraveOnDemandUpdater::GetInstance()->EnsureInstalled(id)`.
    fn ensure_installed(&mut self, component_id: &str);
}

/// `class PsstComponentInstallerPolicy : public
/// component_updater::ComponentInstallerPolicy` بحقله الوحيد.
pub struct PsstComponentInstallerPolicy {
    component_name: String,
}

impl Default for PsstComponentInstallerPolicy {
    fn default() -> Self {
        Self::new()
    }
}

impl PsstComponentInstallerPolicy {
    /// المنشئ: `component_name_(kPsstComponentName)`.
    pub fn new() -> Self {
        Self {
            component_name: K_PSST_COMPONENT_NAME.to_string(),
        }
    }

    /// `SupportsGroupPolicyEnabledComponentUpdates()`: `true`.
    pub fn supports_group_policy_enabled_component_updates(&self) -> bool {
        true
    }

    /// `RequiresNetworkEncryption()`: `false`.
    pub fn requires_network_encryption(&self) -> bool {
        false
    }

    /// `OnCustomInstall(manifest, install_dir)`:
    /// `update_client::CrxInstaller::Result(0)`.
    pub fn on_custom_install(
        &mut self,
        _manifest: &DictValue,
        _install_dir: &Path,
    ) -> CrxInstallerResult {
        CrxInstallerResult(0)
    }

    /// `OnCustomUninstall()`: فارغة كما الأصل.
    pub fn on_custom_uninstall(&mut self) {}

    /// `ComponentReady(version, install_dir, manifest)`:
    /// `PsstRuleRegistry::GetInstance()->LoadRules(install_dir,
    /// base::DoNothing())`. السجل وقيمة الـfeature حدّيان يصلان
    /// مدخلين؛ إصدار المكوّن والمانيفست لا يقرأهما الأصل.
    pub fn component_ready(
        &mut self,
        _version: &str,
        install_dir: &Path,
        _manifest: DictValue,
        registry: &mut dyn PsstRuleRegistry,
        feature_enabled: bool,
    ) {
        registry.load_rules(install_dir, feature_enabled, Box::new(|_, _| {}));
    }

    /// `VerifyInstallation(manifest, install_dir)`: `true`.
    pub fn verify_installation(&self, _manifest: &DictValue, _install_dir: &Path) -> bool {
        true
    }

    /// `GetRelativeInstallDir()`:
    /// `FilePath::FromUTF8Unsafe(GenerateIdFromHash(
    /// kPsstComponentPublicKeySHA256))`.
    pub fn get_relative_install_dir(&self) -> FilePath {
        FilePath::from(generate_id_from_hash(&K_PSST_COMPONENT_PUBLIC_KEY_SHA256))
    }

    /// `GetHash(hash)`: `hash->assign_range(
    /// kPsstComponentPublicKeySHA256)`.
    pub fn get_hash(&self, hash: &mut Vec<u8>) {
        hash.clear();
        hash.extend_from_slice(&K_PSST_COMPONENT_PUBLIC_KEY_SHA256);
    }

    /// `GetName()`: `component_name_`.
    pub fn get_name(&self) -> String {
        self.component_name.clone()
    }

    /// `GetInstallerAttributes()`: سمات فارغة.
    pub fn get_installer_attributes(&self) -> InstallerAttributes {
        InstallerAttributes::new()
    }

    /// `IsBraveComponent()`: `true` كما الأصل؛ مقابل هويتنا
    /// عيب PSST-08.
    pub fn is_brave_component(&self) -> bool {
        true
    }
}

/// `RegisterPsstComponent(cus)` — تعليق الهيدر: يسجل مكوّن PSST
/// مع محدّث المكونات. فرع الأصل: `if
/// (!FeatureList::IsEnabled(kEnablePsst) || !cus) return;` ثم
/// إنشاء المثبّت بالسياسة وتسجيله بنداء `EnsureInstalled` بعد
/// التسجيل. قيمة الـfeature حدّية تصل مدخلًا.
pub fn register_psst_component(
    cus: Option<&mut dyn ComponentUpdateService>,
    feature_enabled: bool,
) {
    // ترتيب فرع الأصل حرفيًا: `!IsEnabled(...) || !cus`
    // (عيب R9-PSST-05: كان ترتيب الفحصين معكوسًا، و
    // EnsureInstalled يعمل بلا شرط بعد التسجيل).
    if !feature_enabled {
        return;
    }
    let Some(cus) = cus else {
        return;
    };
    // النداء الراجع في الأصل يعمل بعد Register ويعيد توليد
    // المعرّف من الهاش لينادي EnsureInstalled؛ إن لم يعمل
    // النداء لا يُنادى EnsureInstalled، كما الأصل.
    cus.register_component_installer(
        PsstComponentInstallerPolicy::new(),
        Box::new(|cus: &mut dyn ComponentUpdateService| {
            cus.ensure_installed(&generate_id_from_hash(&K_PSST_COMPONENT_PUBLIC_KEY_SHA256));
        }),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::path::PathBuf;
    use std::rc::Rc;

    #[derive(Default)]
    struct RecordingCus {
        registered: Rc<RefCell<Vec<String>>>,
    }

    impl ComponentUpdateService for RecordingCus {
        fn register_component_installer(
            &mut self,
            policy: PsstComponentInstallerPolicy,
            callback: RegisterCallback,
        ) {
            self.registered.borrow_mut().push(policy.get_name());
            callback(self);
        }
        fn ensure_installed(&mut self, component_id: &str) {
            self.registered
                .borrow_mut()
                .push(format!("ensure:{component_id}"));
        }
    }

    /// لا اختبار أصلي؛ قيم السياسة حرفيًا، ومعرّف المكوّن
    /// المولّد من الهاش يطابق الموثق في README الأصل
    /// `bchfnigamfmpeanhekjggkphjfobpipo`.
    #[test]
    fn policy_values_match_original() {
        let mut policy = PsstComponentInstallerPolicy::new();
        assert!(policy.supports_group_policy_enabled_component_updates());
        assert!(!policy.requires_network_encryption());
        assert_eq!(
            policy.on_custom_install(&DictValue::new(), &PathBuf::from("")),
            CrxInstallerResult(0)
        );
        policy.on_custom_uninstall();
        assert!(policy.verify_installation(&DictValue::new(), &PathBuf::from("")));
        assert_eq!(
            policy.get_relative_install_dir(),
            PathBuf::from("bchfnigamfmpeanhekjggkphjfobpipo")
        );
        let mut hash = Vec::new();
        policy.get_hash(&mut hash);
        assert_eq!(hash, K_PSST_COMPONENT_PUBLIC_KEY_SHA256.to_vec());
        assert_eq!(policy.get_name(), K_PSST_COMPONENT_NAME);
        assert!(policy.get_installer_attributes().is_empty());
        assert!(policy.is_brave_component());
    }

    /// فرع `RegisterPsstComponent`: إطفاء الـfeature أو غياب
    /// الخدمة لا تسجيل، والتفعيل يسجل مرة.
    #[test]
    fn register_psst_component_branches() {
        let registered = Rc::new(RefCell::new(Vec::new()));
        let mut cus = RecordingCus {
            registered: Rc::clone(&registered),
        };
        register_psst_component(Some(&mut cus), false);
        assert!(registered.borrow().is_empty());
        register_psst_component(None, true);
        register_psst_component(Some(&mut cus), true);
        assert_eq!(
            registered.borrow().as_slice(),
            [
                K_PSST_COMPONENT_NAME.to_string(),
                "ensure:bchfnigamfmpeanhekjggkphjfobpipo".to_string(),
            ]
        );
    }
}
