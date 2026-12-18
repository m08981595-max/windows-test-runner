// Copyright (c) 2019 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! سياسة تثبيت مكوّنات Brave — ترجمة حرفية إلى Rust من brave-core
//! (MPL 2.0)، commit `94b90e57081f23ad4fed2e803cd5f06a5708a85b`
//! (1.104.1)، الملفات:
//! - `components/brave_component_updater/browser/brave_component_installer.h`
//!   + `components/brave_component_updater/browser/brave_component_installer.cc`
//!
//! لا اختبار أصلي لهذه الوحدة في اللقطة؛ اختبارات أسفل الملف من
//! عندنا على سلوك الأصل كما هو.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `component_updater::ComponentInstallerPolicy` (Chromium):
//!   حدّ ربط [`ComponentInstallerPolicy`] بنفس أسماء الدوال التي
//!   يتجاوزها الأصل وترتيبها في الهيدر. (UPD-10)
//! - `update_client::CrxInstaller::Result` و`InstallError` و
//!   `InstallerAttributes` و`base::Version` (Chromium): أنواع حدّ
//!   ربط معتمة بالقدر المستعمل؛ قيمة `InstallError::NONE` وحدها
//!   ظاهرة في هذا الملف. (UPD-10)
//! - `crx_file::id_util::GenerateIdFromHash` حدّ ربط كما في
//!   [`crate::brave_component`] (UPD-09).
//! - `base::DictValue` و`JSONStringValueSerializer` حدّ ربط في
//!   [`crate::base_value`] (UPD-01)؛ فشل التسلسل يرجع نصًا فارغًا
//!   كما في `GetManifestString` الأصلي.

use std::path::{Path, PathBuf};

use crate::base_value::{write_json_pretty, DictValue, Value};
use crate::brave_component::{GenerateIdFromHash, ReadyCallback, SHA256_LENGTH};

/// مقابل `update_client::InstallError` (Chromium) بالقدر الظاهر
/// في هذا الملف: `NONE` فقط (UPD-10).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InstallError {
    /// مقابل `InstallError::NONE` في الأصل.
    None,
}

/// مقابل `update_client::CrxInstaller::Result` (Chromium) المعتم؛
/// يُبنى في الأصل من `InstallError` مباشرة (UPD-10).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CrxInstallerResult {
    error: InstallError,
}

impl CrxInstallerResult {
    pub fn new(error: InstallError) -> Self {
        Self { error }
    }

    pub fn error(&self) -> InstallError {
        self.error
    }
}

/// مقابل `update_client::InstallerAttributes` (Chromium)؛ الأصل
/// يرجع قيمة افتراضية فارغة (UPD-10).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct InstallerAttributes;

/// مقابل `base::Version` (Chromium) المعتم في هذا الموضع؛ الأصل
/// يستقبله في `ComponentReady` ولا يستعمله (UPD-10).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Version(pub String);

/// حدّ ربط `component_updater::ComponentInstallerPolicy`
/// (Chromium) بأسماء الدوال التي يتجاوزها الأصل وترتيبها في
/// الهيدر (UPD-10).
pub trait ComponentInstallerPolicy {
    /// مقابل `VerifyInstallation(manifest, install_dir)`.
    fn verify_installation(&self, manifest: &DictValue, install_dir: &Path) -> bool;
    /// مقابل `SupportsGroupPolicyEnabledComponentUpdates()`.
    fn supports_group_policy_enabled_component_updates(&self) -> bool;
    /// مقابل `RequiresNetworkEncryption()`.
    fn requires_network_encryption(&self) -> bool;
    /// مقابل `OnCustomInstall(manifest, install_dir)`.
    fn on_custom_install(&mut self, manifest: &DictValue, install_dir: &Path)
        -> CrxInstallerResult;
    /// مقابل `OnCustomUninstall()`.
    fn on_custom_uninstall(&mut self);
    /// مقابل `ComponentReady(version, install_dir, manifest)`.
    fn component_ready(&mut self, version: &Version, install_dir: &Path, manifest: DictValue);
    /// مقابل `GetRelativeInstallDir()`.
    fn get_relative_install_dir(&self) -> PathBuf;
    /// مقابل `GetHash(hash)`.
    fn get_hash(&self, hash: &mut Vec<u8>);
    /// مقابل `GetName()`.
    fn get_name(&self) -> String;
    /// مقابل `GetInstallerAttributes()`.
    fn get_installer_attributes(&self) -> InstallerAttributes;
    /// مقابل `IsBraveComponent()`.
    fn is_brave_component(&self) -> bool;
}

/// مقابل `GetManifestString` الداخلي في الأصل: تسلسل الـmanifest
/// JSON بطباعة جميلة، ونص فارغ عند فشل التسلسل.
fn get_manifest_string(manifest: &DictValue) -> String {
    write_json_pretty(&Value::Dict(manifest.clone())).unwrap_or_default()
}

/// مقابل `brave_component_updater::BraveComponentInstallerPolicy`
/// في الأصل.
pub struct BraveComponentInstallerPolicy {
    name: String,
    public_key_sha256: [u8; SHA256_LENGTH],
    ready_callback: ReadyCallback,
    generate_id_from_hash: GenerateIdFromHash,
}

impl BraveComponentInstallerPolicy {
    /// مقابل المنشئ في الأصل، مع دالة توليد المعرّف عند حد الربط
    /// (UPD-09). الأصل ينسخ البصمة في مصفوفته بـ`copy_from`.
    pub fn new(
        name: &str,
        public_key_sha256: &[u8; SHA256_LENGTH],
        ready_callback: ReadyCallback,
        generate_id_from_hash: GenerateIdFromHash,
    ) -> Self {
        Self {
            name: name.to_string(),
            public_key_sha256: *public_key_sha256,
            ready_callback,
            generate_id_from_hash,
        }
    }
}

impl ComponentInstallerPolicy for BraveComponentInstallerPolicy {
    fn verify_installation(&self, _manifest: &DictValue, install_dir: &Path) -> bool {
        // base::PathExists(install_dir.Append("manifest.json"))
        install_dir.join("manifest.json").exists()
    }

    fn supports_group_policy_enabled_component_updates(&self) -> bool {
        false
    }

    fn requires_network_encryption(&self) -> bool {
        false
    }

    fn on_custom_install(
        &mut self,
        _manifest: &DictValue,
        _install_dir: &Path,
    ) -> CrxInstallerResult {
        CrxInstallerResult::new(InstallError::None)
    }

    fn on_custom_uninstall(&mut self) {}

    fn component_ready(&mut self, _version: &Version, install_dir: &Path, manifest: DictValue) {
        (self.ready_callback)(install_dir, &get_manifest_string(&manifest));
    }

    fn get_relative_install_dir(&self) -> PathBuf {
        // base::FilePath::FromUTF8Unsafe(GenerateIdFromHash(...))
        PathBuf::from((self.generate_id_from_hash)(&self.public_key_sha256))
    }

    fn get_hash(&self, hash: &mut Vec<u8>) {
        // hash->assign_range(public_key_sha256_)
        *hash = self.public_key_sha256.to_vec();
    }

    fn get_name(&self) -> String {
        self.name.clone()
    }

    fn get_installer_attributes(&self) -> InstallerAttributes {
        InstallerAttributes
    }

    fn is_brave_component(&self) -> bool {
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;

    fn make_policy(
        ready_log: Rc<RefCell<Vec<(PathBuf, String)>>>,
    ) -> BraveComponentInstallerPolicy {
        let ready_callback: ReadyCallback = Box::new(move |install_dir, manifest| {
            ready_log
                .borrow_mut()
                .push((install_dir.to_path_buf(), manifest.to_string()));
        });
        // دالة حدّ ربط للاختبار فقط (UPD-09).
        let generate_id: GenerateIdFromHash =
            Rc::new(|hash: &[u8; SHA256_LENGTH]| format!("id-{:02x}", hash[0]));
        BraveComponentInstallerPolicy::new(
            "Test Component",
            &[0xCDu8; SHA256_LENGTH],
            ready_callback,
            generate_id,
        )
    }

    #[test]
    fn fixed_answers_as_in_original() {
        let policy = make_policy(Rc::new(RefCell::new(Vec::new())));
        assert!(!policy.supports_group_policy_enabled_component_updates());
        assert!(!policy.requires_network_encryption());
        assert!(policy.is_brave_component());
        assert_eq!(policy.get_name(), "Test Component");
        assert_eq!(policy.get_installer_attributes(), InstallerAttributes);
        assert_eq!(policy.get_relative_install_dir(), PathBuf::from("id-cd"));
        let mut hash = vec![9u8, 9, 9];
        policy.get_hash(&mut hash);
        assert_eq!(hash, vec![0xCDu8; SHA256_LENGTH]);
    }

    #[test]
    fn on_custom_install_is_none_and_uninstall_noop() {
        let mut policy = make_policy(Rc::new(RefCell::new(Vec::new())));
        let manifest = DictValue::new();
        let result = policy.on_custom_install(&manifest, Path::new("/install"));
        assert_eq!(result.error(), InstallError::None);
        policy.on_custom_uninstall();
    }

    #[test]
    fn verify_installation_checks_manifest_json_exists() {
        let policy = make_policy(Rc::new(RefCell::new(Vec::new())));
        let dir = std::env::temp_dir().join(format!(
            "onyx-rust-updater-installer-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let manifest = DictValue::new();
        assert!(!policy.verify_installation(&manifest, &dir));
        std::fs::write(dir.join("manifest.json"), "{}").unwrap();
        assert!(policy.verify_installation(&manifest, &dir));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn component_ready_passes_pretty_manifest_string() {
        let ready_log = Rc::new(RefCell::new(Vec::new()));
        let mut policy = make_policy(Rc::clone(&ready_log));
        let mut manifest = DictValue::new();
        manifest.set("name", Value::String("Test Component".to_string()));
        manifest.set("version", Value::String("1.0".to_string()));
        policy.component_ready(
            &Version("1.0".to_string()),
            Path::new("/install/dir"),
            manifest,
        );
        let log = ready_log.borrow();
        assert_eq!(log.len(), 1);
        assert_eq!(log[0].0, PathBuf::from("/install/dir"));
        // طباعة جميلة: مفاتيح مرتبة وأسطر متعددة (UPD-01 لدقة
        // المسافة البادئة).
        assert!(log[0].1.contains("\"name\": \"Test Component\""));
        assert!(log[0].1.contains("\"version\": \"1.0\""));
        assert!(log[0].1.contains('\n'));
    }
}
