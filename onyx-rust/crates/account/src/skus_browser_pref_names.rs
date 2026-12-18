/* Copyright (c) 2021 The Brave Authors. All rights reserved.
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this file,
 * You can obtain one at https://mozilla.org/MPL/2.0/. */

//! أسماء prefs الخاصة بـSKU — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملف: `components/skus/browser/pref_names.h`.
//! الثابتان بترتيب الأصل وقيمهما وتعليقهما حرفيًا.
//!
//! لا اختبار أصلي لهذه الوحدة في اللقطة؛ اختبار أسفل
//! الملف من عندنا على القيم والترتيب كما هي.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - تسجيل الـprefs وقراءتها عند حدود `PrefService` في
//!   الوحدات المستدعية، لا هنا. محتوى قاموس الحالة
//!   تنتجه SKU SDK وخدمة الحساب/الدفع على سيرفرات
//!   Brave؛ لم يُترجما ويحتاجان مقابلًا عندنا.

// Dictionary storage for the SKU SDK. For example, account.brave.com
// stores SKU key/value pairs in local storage.
/// يقابل `kSkusState` في `skus::prefs`.
pub const K_SKUS_STATE: &str = "skus.state";
/// يقابل `kSkusStateMigratedToLocalState` في `skus::prefs`.
pub const K_SKUS_STATE_MIGRATED_TO_LOCAL_STATE: &str = "skus.state.migrated_to_local_state";

#[cfg(test)]
mod tests {
    use super::*;

    /// لا اختبار أصلي؛ اختبارنا على القيمتين بترتيب
    /// الأصل.
    #[test]
    fn pref_name_values_in_order() {
        assert_eq!(
            [K_SKUS_STATE, K_SKUS_STATE_MIGRATED_TO_LOCAL_STATE],
            ["skus.state", "skus.state.migrated_to_local_state"]
        );
    }
}
