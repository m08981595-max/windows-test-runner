// Copyright (c) 2021 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! ترجمة حرفية من
//! `components/permissions/permission_origins.h` و`.cc`
//! في brave-core 1.104.1، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b`.
//! ملاحظة حرفية: تعليق الأصل يقول إنه لا يكرر
//! `embedding_origin` إن ساوى الطالب، لكن المنشئ الأول
//! في `.cc` يخزنه دائمًا `optional` ممتلئًا؛ التكرار
//! يُتجنب فعليًا في تسلسل الـpref فقط. الترجمة تحفظ
//! سلوك الكود لا التعليق.

use crate::bounds::{ContentSetting, Gurl};

/// Stores permission origins without duplicating
/// `embedding_origin` if it's same as `requesting_origin`.
/// يقابل `permissions::PermissionOrigins`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PermissionOrigins {
    requesting_origin: Gurl,
    embedding_origin: Option<Gurl>,
    content_setting: ContentSetting,
}

impl PermissionOrigins {
    /// المنشئ الأول في الأصل: يخزن المضمّن دائمًا.
    pub fn new(
        requesting_origin: Gurl,
        embedding_origin: Gurl,
        content_setting: ContentSetting,
    ) -> Self {
        PermissionOrigins {
            requesting_origin,
            embedding_origin: Some(embedding_origin),
            content_setting,
        }
    }

    /// المنشئ الثاني في الأصل (من الـpref): مؤشرات نصوص
    /// اختيارية و`int` يحوَّل `static_cast` بلا تحقق.
    /// الأصل يفك `requesting_origin` بلا فحص؛ هنا
    /// `&str` إلزامي فالفراغ مستحيل بالنوع.
    pub fn from_strings(
        requesting_origin: &str,
        embedding_origin: Option<&str>,
        content_setting: i32,
    ) -> Self {
        PermissionOrigins {
            requesting_origin: Gurl::new(requesting_origin),
            embedding_origin: embedding_origin.map(Gurl::new),
            content_setting: ContentSetting(content_setting),
        }
    }

    pub fn requesting_origin(&self) -> &Gurl {
        &self.requesting_origin
    }

    /// يقابل `embedding_origin()`: المخزن أو الطالب.
    pub fn embedding_origin(&self) -> &Gurl {
        self.embedding_origin
            .as_ref()
            .unwrap_or(&self.requesting_origin)
    }

    pub fn content_setting(&self) -> ContentSetting {
        self.content_setting
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedding_falls_back_to_requesting() {
        let origins = PermissionOrigins::from_strings(
            "https://example.com/",
            None,
            ContentSetting::CONTENT_SETTING_ALLOW.0,
        );
        assert_eq!(origins.embedding_origin(), origins.requesting_origin());
        assert_eq!(
            origins.content_setting(),
            ContentSetting::CONTENT_SETTING_ALLOW
        );
    }

    #[test]
    fn equality_is_fieldwise_like_tie() {
        // منشئ يخزن المضمّن ومنشئ لا يخزنه لا يتساويان
        // حتى لو تساوى المرئي، كما `std::tie` في الأصل.
        let stored = PermissionOrigins::new(
            Gurl::new("https://example.com"),
            Gurl::new("https://example.com"),
            ContentSetting::CONTENT_SETTING_ALLOW,
        );
        let unstored = PermissionOrigins::from_strings("https://example.com/", None, 1);
        assert_ne!(stored, unstored);
        assert_eq!(stored.embedding_origin(), unstored.embedding_origin());
    }

    #[test]
    fn unknown_content_setting_preserved() {
        let origins = PermissionOrigins::from_strings("https://example.com/", None, 99);
        assert_eq!(origins.content_setting(), ContentSetting(99));
    }
}
