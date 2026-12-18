// Copyright (c) 2020 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! معرّفات الإضافات وثوابتها — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفات:
//! - `chromium_src/extensions/common/constants.h`
//! - `chromium_src/extensions/common/constants.cc`
//!
//! هذا الملف في `chromium_src/` لا في مجلدات الموجة الثلاثة،
//! لكنه تعريف `brave_extension_id` ومعرّفات MV2 التي تستعملها
//! وحدات `browser/extensions` المترجمة هنا (`brave_component_loader`
//! و`brave_extension_provider` و`manifest_v2`)، فتُرجم كله
//! بدل نسخ قيمة واحدة بلا سياقها. بقية `chromium_src/extensions/`
//! لم تُترجم (عيب في وثيقة الموجة).
//!
//! ## حدود وعيوب صريحة
//! - فرع `!BUILDFLAG(ENABLE_EXTENSIONS_CORE)` في الأصل يعرّف
//!   `kExtensionScheme` وحده ولا يعرّف بقية الثوابت؛ هنا كل
//!   الثوابت موجودة دائمًا، وشرط البناء يفرضه حد الربط.
//! - `kBraveHosted`/`kWebStoreHosted` في الأصل
//!   `base::MakeFixedFlatMap` (Chromium، ليست في اللقطة)؛
//!   الترتيب المحفوظ هنا هو ترتيب الكتابة في الأصل. ترتيب
//!   تكرار الخريطة — ومنه ترتيب
//!   `kPreconfiguredManifestV2Extensions` المشتق منها —
//!   يعتمد على دلالات تلك الحاوية غير الموجودة في اللقطة،
//!   فلا يُدّعى هنا أنه ترتيب التكرار الفعلي؛ يُتحقق عند
//!   الربط بالمحرك. البحث نفسه لا يتأثر بالترتيب.
//! - `extensions::ExtensionId` نوع Chromium؛ هنا المعرّف
//!   `&str` كما هو مكتوب في الأصل حرفيًا.

/// `extensions::kExtensionScheme` في فرع غياب نظام الإضافات.
pub const K_EXTENSION_SCHEME: &str = "chrome-extension";

/// `kBraveActionLeftMarginExtra`.
pub const K_BRAVE_ACTION_LEFT_MARGIN_EXTRA: i32 = -2;

/// `brave_extension_id` — إضافة Brave المدمجة.
pub const BRAVE_EXTENSION_ID: &str = "mnojpmjdmbbfmejpflffifhffcmidifd";

/// `crl_set_extension_id`.
pub const CRL_SET_EXTENSION_ID: &str = "hfnkpimlhhgieaddgfemjhofmfblmnib";

/// `google_translate_extension_id`.
pub const GOOGLE_TRANSLATE_EXTENSION_ID: &str = "aapbdbdomjkkjkaonfhkkikfgjllcleb";

/// `namespace extensions_mv2` في الأصل.
pub mod extensions_mv2 {
    /// `kNoScriptId` (نسخة Brave-hosted).
    pub const K_NO_SCRIPT_ID: &str = "bgkmgpgeempochogfoddiobpbhdfgkdi";
    /// `kUBlockId` (نسخة Brave-hosted).
    pub const K_UBLOCK_ID: &str = "jcokkipkhhgiakinbnnplhkdbjbgcgpe";
    /// `kUMatrixId` (نسخة Brave-hosted).
    pub const K_UMATRIX_ID: &str = "fplfeajmkijmaeldaknocljmmoebdgmk";
    /// `kAdGuardId` (نسخة Brave-hosted).
    pub const K_ADGUARD_ID: &str = "ejoelgckfgogkoppbgkklbbjdkjdbmen";

    /// `kWebStoreNoScriptId`.
    pub const K_WEB_STORE_NO_SCRIPT_ID: &str = "doojmbjmlfjjnbmnoijecmcbfeoakpjm";
    /// `kWebStoreUBlockId`.
    pub const K_WEB_STORE_UBLOCK_ID: &str = "cjpalhdlnbpafiamejdnhcphjbkeiagm";
    /// `kWebStoreUMatrixId`.
    pub const K_WEB_STORE_UMATRIX_ID: &str = "ogfcmafjalglgifnmanfmnieipoejdcf";
    /// `kWebStoreAdGuardId`.
    pub const K_WEB_STORE_ADGUARD_ID: &str = "gfggjaccafhcbfogfkogggoepomehbjl";

    /// `kBraveHosted`: من معرّف Brave-hosted إلى مقابل WebStore،
    /// بترتيب الكتابة في الأصل.
    pub const K_BRAVE_HOSTED: [(&str, &str); 4] = [
        (K_NO_SCRIPT_ID, K_WEB_STORE_NO_SCRIPT_ID),
        (K_UBLOCK_ID, K_WEB_STORE_UBLOCK_ID),
        (K_UMATRIX_ID, K_WEB_STORE_UMATRIX_ID),
        (K_ADGUARD_ID, K_WEB_STORE_ADGUARD_ID),
    ];

    /// `kWebStoreHosted`: العكس، بترتيب الكتابة في الأصل.
    pub const K_WEB_STORE_HOSTED: [(&str, &str); 4] = [
        (K_WEB_STORE_NO_SCRIPT_ID, K_NO_SCRIPT_ID),
        (K_WEB_STORE_UBLOCK_ID, K_UBLOCK_ID),
        (K_WEB_STORE_UMATRIX_ID, K_UMATRIX_ID),
        (K_WEB_STORE_ADGUARD_ID, K_ADGUARD_ID),
    ];

    // In future there can be more brave-hosted mv2 extensions than
    // published on WebStore. (تعليق الأصل)
    const _: () = assert!(K_BRAVE_HOSTED.len() >= K_WEB_STORE_HOSTED.len());

    /// `internal::GetPreconfiguredManifestV2Extensions()`:
    /// مفاتيح `kBraveHosted`. الترتيب هنا ترتيب الكتابة؛
    /// ترتيب تكرار `fixed_flat_map` في الأصل غير متحقق منه
    /// من اللقطة (انظر رأس الوحدة).
    pub const K_PRECONFIGURED_MANIFEST_V2_EXTENSIONS: [&str; 4] =
        [K_NO_SCRIPT_ID, K_UBLOCK_ID, K_UMATRIX_ID, K_ADGUARD_ID];

    const _: () = assert!(K_PRECONFIGURED_MANIFEST_V2_EXTENSIONS.len() == K_BRAVE_HOSTED.len());

    /// `CheckExtensionMaps()` في `constants.cc`: مفاتيح خريطة
    /// هي قيم الأخرى، مع تخطي قيمة فارغة (إضافة Brave-hosted
    /// بلا مقابل WebStore). في الأصل `consteval` +
    /// `static_assert`؛ هنا `const fn` + تأكيد وقت ترجمة.
    pub(crate) const fn check_extension_maps() -> bool {
        let mut i = 0;
        while i < K_BRAVE_HOSTED.len() {
            let (brave_hosted_key, brave_hosted_value) = K_BRAVE_HOSTED[i];
            if !brave_hosted_value.is_empty() {
                let mut ok = false;
                let mut j = 0;
                while j < K_WEB_STORE_HOSTED.len() {
                    let (webstore_hosted_key, webstore_hosted_value) = K_WEB_STORE_HOSTED[j];
                    if str_eq(brave_hosted_value, webstore_hosted_key)
                        && str_eq(brave_hosted_key, webstore_hosted_value)
                    {
                        ok = true;
                        break;
                    }
                    j += 1;
                }
                if !ok {
                    return false;
                }
            }
            i += 1;
        }
        true
    }

    const fn str_eq(a: &str, b: &str) -> bool {
        let (a, b) = (a.as_bytes(), b.as_bytes());
        if a.len() != b.len() {
            return false;
        }
        let mut i = 0;
        while i < a.len() {
            if a[i] != b[i] {
                return false;
            }
            i += 1;
        }
        true
    }

    const _: () = assert!(check_extension_maps());

    /// `IsKnownBraveHostedExtension(id)`:
    /// `kBraveHosted.contains(id)`.
    pub fn is_known_brave_hosted_extension(id: &str) -> bool {
        K_BRAVE_HOSTED.iter().any(|(key, _)| *key == id)
    }

    /// `IsKnownWebStoreHostedExtension(id)`:
    /// `kWebStoreHosted.contains(id)`.
    pub fn is_known_web_store_hosted_extension(id: &str) -> bool {
        K_WEB_STORE_HOSTED.iter().any(|(key, _)| *key == id)
    }

    /// `GetBraveHostedExtensionId(webstore_extension_id)`:
    /// بحث في `kWebStoreHosted`، و`nullopt` للمجهول.
    pub fn get_brave_hosted_extension_id(webstore_extension_id: &str) -> Option<&'static str> {
        K_WEB_STORE_HOSTED
            .iter()
            .find(|(key, _)| *key == webstore_extension_id)
            .map(|(_, value)| *value)
    }

    /// `GetWebStoreHostedExtensionId(brave_hosted_extension_id)`:
    /// بحث في `kBraveHosted`، و`nullopt` للمجهول.
    pub fn get_web_store_hosted_extension_id(
        brave_hosted_extension_id: &str,
    ) -> Option<&'static str> {
        K_BRAVE_HOSTED
            .iter()
            .find(|(key, _)| *key == brave_hosted_extension_id)
            .map(|(_, value)| *value)
    }
}

#[cfg(test)]
mod tests {
    use super::extensions_mv2::*;
    use super::*;

    // لا اختبار أصلي لهذه الوحدة في اللقطة؛ الاختبارات من
    // عندنا على القيم والفروع كما هي مكتوبة في الأصل.

    #[test]
    fn constant_values_are_literal() {
        assert_eq!(K_EXTENSION_SCHEME, "chrome-extension");
        assert_eq!(K_BRAVE_ACTION_LEFT_MARGIN_EXTRA, -2);
        assert_eq!(BRAVE_EXTENSION_ID, "mnojpmjdmbbfmejpflffifhffcmidifd");
        assert_eq!(CRL_SET_EXTENSION_ID, "hfnkpimlhhgieaddgfemjhofmfblmnib");
        assert_eq!(
            GOOGLE_TRANSLATE_EXTENSION_ID,
            "aapbdbdomjkkjkaonfhkkikfgjllcleb"
        );
        // معرّفات الإضافات 32 حرفًا في صيغة Chromium.
        for id in [
            BRAVE_EXTENSION_ID,
            CRL_SET_EXTENSION_ID,
            GOOGLE_TRANSLATE_EXTENSION_ID,
            K_NO_SCRIPT_ID,
            K_UBLOCK_ID,
            K_UMATRIX_ID,
            K_ADGUARD_ID,
            K_WEB_STORE_NO_SCRIPT_ID,
            K_WEB_STORE_UBLOCK_ID,
            K_WEB_STORE_UMATRIX_ID,
            K_WEB_STORE_ADGUARD_ID,
        ] {
            assert_eq!(id.len(), 32, "{id}");
        }
    }

    #[test]
    fn maps_are_consistent_and_in_written_order() {
        assert!(check_extension_maps());
        assert_eq!(
            K_BRAVE_HOSTED,
            [
                (
                    "bgkmgpgeempochogfoddiobpbhdfgkdi",
                    "doojmbjmlfjjnbmnoijecmcbfeoakpjm"
                ),
                (
                    "jcokkipkhhgiakinbnnplhkdbjbgcgpe",
                    "cjpalhdlnbpafiamejdnhcphjbkeiagm"
                ),
                (
                    "fplfeajmkijmaeldaknocljmmoebdgmk",
                    "ogfcmafjalglgifnmanfmnieipoejdcf"
                ),
                (
                    "ejoelgckfgogkoppbgkklbbjdkjdbmen",
                    "gfggjaccafhcbfogfkogggoepomehbjl"
                ),
            ]
        );
        assert_eq!(
            K_PRECONFIGURED_MANIFEST_V2_EXTENSIONS,
            [K_NO_SCRIPT_ID, K_UBLOCK_ID, K_UMATRIX_ID, K_ADGUARD_ID]
        );
    }

    #[test]
    fn known_and_lookup_branches() {
        assert!(is_known_brave_hosted_extension(K_UBLOCK_ID));
        assert!(!is_known_brave_hosted_extension(K_WEB_STORE_UBLOCK_ID));
        assert!(is_known_web_store_hosted_extension(K_WEB_STORE_UBLOCK_ID));
        assert!(!is_known_web_store_hosted_extension(K_UBLOCK_ID));
        assert_eq!(
            get_brave_hosted_extension_id(K_WEB_STORE_ADGUARD_ID),
            Some(K_ADGUARD_ID)
        );
        assert_eq!(
            get_web_store_hosted_extension_id(K_NO_SCRIPT_ID),
            Some(K_WEB_STORE_NO_SCRIPT_ID)
        );
        // المجهول: nullopt في الاتجاهين.
        assert_eq!(get_brave_hosted_extension_id(BRAVE_EXTENSION_ID), None);
        assert_eq!(get_web_store_hosted_extension_id(""), None);
        assert!(!is_known_brave_hosted_extension(""));
    }
}
