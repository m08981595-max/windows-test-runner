// Copyright (c) 2023 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! ترجمة حرفية لـ`components/permissions/
//! permission_widevine_utils.h` و`.cc` من brave-core
//! (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1).
//! الملف خارج مواضع هذا المسار الستة لكنه تبعية مباشرة
//! (`browser/widevine/DEPS` يسمح به صراحة) ويختبره
//! `widevine_permission_android_unittest.cc` داخل النطاق؛
//! بقية `components/permissions` لمساراتها.

use crate::bounds::RequestType;

/// يقابل `permissions::HasWidevinePermissionRequest(requests)`
/// في `permission_widevine_utils.cc`. تعليق الأصل كما هو:
/// «When widevine permission is requested, |requests| only
/// includes Widevine permission because it is not a
/// candidate for grouping.» فلا يصح إلا طلب وحيد نوعه
/// `kWidevine`.
// شكل if/return كما الأصل حرفيًا.
#[allow(clippy::needless_bool)]
pub fn has_widevine_permission_request(request_types: &[RequestType]) -> bool {
    if request_types.len() == 1 && request_types[0] == RequestType::Widevine {
        return true;
    }

    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mirrors_permission_widevine_utils_test() {
        // انعكاس WidevinePermissionAndroidTest.
        // PermissionWidevineUtilsTest: تبديل
        // kAskEnableWidvine خطأ ثم صواب (مراجعة 7،
        // R7-MEDIA-07)، ثم طلب Widevine وحيد يصح؛ بإضافة
        // طلب تنزيل لا يصح؛ وبعد حذف الأول لا يصح.
        use crate::bounds::test_support::TestingPrefService;
        use crate::bounds::PrefService;
        use crate::pref_names::K_ASK_ENABLE_WIDVINE;

        let mut prefs = TestingPrefService::new();
        prefs.set_boolean(K_ASK_ENABLE_WIDVINE, false);
        assert!(!prefs.get_boolean(K_ASK_ENABLE_WIDVINE));
        prefs.set_boolean(K_ASK_ENABLE_WIDVINE, true);
        assert!(prefs.get_boolean(K_ASK_ENABLE_WIDVINE));

        let mut requests = vec![RequestType::Widevine];
        assert!(has_widevine_permission_request(&requests));

        requests.push(RequestType::Other);
        assert!(!has_widevine_permission_request(&requests));

        requests.remove(0);
        assert!(!has_widevine_permission_request(&requests));
    }

    #[test]
    fn empty_and_single_other_are_false() {
        assert!(!has_widevine_permission_request(&[]));
        assert!(!has_widevine_permission_request(&[RequestType::Other]));
    }
}
