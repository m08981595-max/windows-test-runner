// Copyright (c) 2023 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! ترجمة حرفية لـ`components/widevine/constants.h` من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! وهدف البناء `source_set("constants")` في
//! `components/widevine/BUILD.gn` (سورسه هذا الملف وحده).
//!
//! ترخيص Widevine يمنع توزيع ثنائياته (انظر
//! `browser/widevine/README.md`): المكوّن يُجلب من خوادم
//! Google بعد موافقة المستخدم، ولا كود مخترع هنا لتجاوز
//! ذلك (MEDIA-01 في `docs/WAVE10-MEDIA-AR.md`).

/// يقابل `kWidevineComponentId` في
/// `components/widevine/constants.h` حرفيًا: معرّف مكوّن
/// Widevine CDM في خدمة تحديث المكونات.
pub const K_WIDEVINE_COMPONENT_ID: &str = "oimompecagnajdejgnnjijobebaeigek";

/// قيمة `requires_network_encryption` التي يؤكدها اختبار
/// الأصل `WidevineCdmComponentInstallerTest.
/// RequiresNetworkEncryption`
/// (`browser/widevine/widevine_cdm_component_installer_unittest.cc`):
/// تسجيل المكوّن بمعرّف [`K_WIDEVINE_COMPONENT_ID`] يجب أن
/// يشترط تشفير الشبكة حتى لا يسقط جلب الـCRX من Google إلى
/// HTTP مكشوف. تنفيذ التجاوز نفسه في مثبّت Chromium
/// (`chrome/browser/component_updater/
/// widevine_cdm_component_installer.h` وpatch Brave عليه)
/// خارج نطاق هذا المسار؛ هنا القيمة المتوقعة فقط ولا ادعاء
/// تنفيذ (MEDIA-04).
pub const WIDEVINE_REGISTRATION_REQUIRES_NETWORK_ENCRYPTION: bool = true;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn component_id_is_literal() {
        // القيمة حرفيًا من constants.h؛ طولها 32 حرفًا كمعرّفات
        // مكونات Chromium.
        assert_eq!(K_WIDEVINE_COMPONENT_ID.len(), 32);
        assert_eq!(K_WIDEVINE_COMPONENT_ID, "oimompecagnajdejgnnjijobebaeigek");
    }

    #[test]
    fn registration_requires_network_encryption() {
        // انعكاس توقع اختبار الأصل RequiresNetworkEncryption.
        let requires = WIDEVINE_REGISTRATION_REQUIRES_NETWORK_ENCRYPTION;
        assert!(requires);
    }
}
