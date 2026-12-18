// Copyright (c) 2025 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! ترجمة حرفية لقرارات
//! `components/content_settings/core/browser/brave_content_settings_browsing_data_utils.{h,cc}`
//! (commit `94b90e57081f23ad4fed2e803cd5f06a5708a85b`).
//!
//! `HostContentSettingsMap` وسجلّا الإعدادات حدود Chromium: القرار
//! هنا قائمة إجراءات مسح بنفس الترتيب والفروع (`BUILDFLAG(IS_IOS)`
//! يصير مدخلًا صريحًا)، والتنفيذ الفعلي على الخريطة الحقيقية عيب
//! CSET موثّق. لا مواضع إيقاف فوري في الملف الأصلي.

use crate::bounds::{ContentSettingsType, Time};

/// إجراء مسح واحد يقابل استدعاء
/// `ClearSettingsForOneTypeWithPredicate(type, delete_begin, delete_end,
/// PatternSourcePredicate())`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClearSettingsAction {
    pub content_type: ContentSettingsType,
    pub delete_begin: Time,
    pub delete_end: Time,
}

/// Removes Brave content settings when clearing the site & shields browsing
/// data.
///
/// `is_ios` يقابل `BUILDFLAG(IS_IOS)`؛ `permission_settings_types`
/// أنواع `PermissionSettingsRegistry` بترتيب تجواله؛
/// `is_registered` يقابل `WebsiteSettingsRegistry::Get(type) != nullptr`.
pub fn brave_remove_site_settings_data(
    delete_begin: Time,
    delete_end: Time,
    is_ios: bool,
    permission_settings_types: &[ContentSettingsType],
    is_registered: impl Fn(ContentSettingsType) -> bool,
) -> Vec<ClearSettingsAction> {
    let mut actions = Vec::new();
    if is_ios {
        // Remove content settings (shields enabled/disabled, block scripts,
        // fingerprinting). These are removed upstream in
        // `browsing_data_helper.cc` for other platforms but not iOS.
        for content_type in permission_settings_types {
            actions.push(ClearSettingsAction {
                content_type: *content_type,
                delete_begin,
                delete_end,
            });
        }
    }

    const K_BRAVE_WEB_SETTINGS: [ContentSettingsType; 4] = [
        ContentSettingsType::BraveCosmeticFiltering,
        ContentSettingsType::BraveAutoShred,
        ContentSettingsType::BravePsst,
        ContentSettingsType::BraveWalletAccounts,
    ];

    for content_type in K_BRAVE_WEB_SETTINGS {
        if !is_registered(content_type) {
            // If setting isn't registered for some reason (g.e. feature is
            // disabled) then skip it. (إملاء الأصل كما هو)
            continue;
        }

        actions.push(ClearSettingsAction {
            content_type,
            delete_begin,
            delete_end,
        });
    }
    actions
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn non_ios_clears_brave_web_settings_in_order() {
        let actions = brave_remove_site_settings_data(
            Time(10),
            Time(20),
            false,
            &[ContentSettingsType::Cookies],
            |_| true,
        );
        let types: Vec<_> = actions.iter().map(|a| a.content_type).collect();
        assert_eq!(
            types,
            vec![
                ContentSettingsType::BraveCosmeticFiltering,
                ContentSettingsType::BraveAutoShred,
                ContentSettingsType::BravePsst,
                ContentSettingsType::BraveWalletAccounts,
            ]
        );
        assert!(actions
            .iter()
            .all(|a| a.delete_begin == Time(10) && a.delete_end == Time(20)));
    }

    #[test]
    fn unregistered_types_are_skipped() {
        let actions = brave_remove_site_settings_data(Time(0), Time(1), false, &[], |t| {
            t != ContentSettingsType::BravePsst
        });
        assert_eq!(actions.len(), 3);
        assert!(!actions
            .iter()
            .any(|a| a.content_type == ContentSettingsType::BravePsst));
    }

    #[test]
    fn ios_clears_permission_types_first() {
        let actions = brave_remove_site_settings_data(
            Time(0),
            Time(1),
            true,
            &[
                ContentSettingsType::Cookies,
                ContentSettingsType::Javascript,
            ],
            |_| true,
        );
        assert_eq!(actions[0].content_type, ContentSettingsType::Cookies);
        assert_eq!(actions[1].content_type, ContentSettingsType::Javascript);
        assert_eq!(actions.len(), 6);
    }
}
