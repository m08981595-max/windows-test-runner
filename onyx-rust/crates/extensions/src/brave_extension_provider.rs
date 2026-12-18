// Copyright (c) 2019 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! `BraveExtensionProvider` — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفات:
//! - `browser/extensions/brave_extension_provider.h`
//! - `browser/extensions/brave_extension_provider.cc`
//!
//! لا اختبار أصلي لهذه الوحدة في اللقطة؛ اختبارات أسفل
//! الملف من عندنا.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - القاعدة `extensions::ManagementPolicy::Provider` و
//!   `extensions::Extension` (Chromium): يصل معرّف الإضافة
//!   `&str`؛ تسجيل المزوّد في سياسة الإدارة عند حد الربط.
//! - `GetDebugPolicyProviderName` في الأصل مشروط بـ
//!   `NDEBUG` (`NOTREACHED()` في الإصدار)؛ المقابل هنا
//!   `debug_assertions`، وهما ليسا الشرط نفسه تمامًا —
//!   يُضبط عند الربط بنوع البناء الفعلي. وفق SPEC-AR.md
//!   بند 19 (قرار عبد الله 20:37) يبقى الإيقاف الفوري
//!   كما الأصل بلا قيمة افتراضية آمنة: الاسم للتصحيح
//!   فقط ولا مستدعي له في بناء الإصدار، فالوصول إليه
//!   خطأ برمجي لا خطأ تشغيل عادي، واختبار أسفله يؤكد
//!   نفس نتيجة الأصل في البناءين.

use crate::extension_ids::BRAVE_EXTENSION_ID;

/// `class BraveExtensionProvider : public ManagementPolicy::Provider`.
#[derive(Debug, Default)]
pub struct BraveExtensionProvider;

impl BraveExtensionProvider {
    /// `GetDebugPolicyProviderName() const`.
    pub fn get_debug_policy_provider_name(&self) -> &'static str {
        #[cfg(debug_assertions)]
        {
            "Brave Extension Provider"
        }
        #[cfg(not(debug_assertions))]
        {
            // NOTREACHED() في الأصل عند NDEBUG.
            panic!("NOTREACHED: GetDebugPolicyProviderName in release build")
        }
    }

    /// `MustRemainInstalled(extension, error) const`:
    /// إضافة Brave المدمجة وحدها يجب أن تبقى مثبتة.
    /// `error` لا يُكتب في الأصل أبدًا، فيبقى كما هو هنا.
    pub fn must_remain_installed(&self, extension_id: &str, _error: Option<&mut String>) -> bool {
        extension_id == BRAVE_EXTENSION_ID
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::extension_ids::extensions_mv2::K_UBLOCK_ID;

    #[test]
    fn must_remain_installed_only_brave_extension() {
        let provider = BraveExtensionProvider;
        assert!(provider.must_remain_installed(BRAVE_EXTENSION_ID, None));
        assert!(!provider.must_remain_installed(K_UBLOCK_ID, None));
        assert!(!provider.must_remain_installed("", None));
        // error لا يُمس في الأصل حتى عند الرفض.
        let mut error = "unchanged".to_string();
        assert!(!provider.must_remain_installed(K_UBLOCK_ID, Some(&mut error)));
        assert_eq!(error, "unchanged");
    }

    #[cfg(debug_assertions)]
    #[test]
    fn debug_policy_provider_name() {
        assert_eq!(
            BraveExtensionProvider.get_debug_policy_provider_name(),
            "Brave Extension Provider"
        );
    }

    #[cfg(not(debug_assertions))]
    #[test]
    #[should_panic(expected = "NOTREACHED")]
    fn debug_policy_provider_name_release_notreached() {
        let _ = BraveExtensionProvider.get_debug_policy_provider_name();
    }
}
