// Copyright (c) 2025 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! Features مكوّن containers — ترجمة حرفية إلى Rust من brave-core
//! (MPL 2.0)، commit `94b90e57081f23ad4fed2e803cd5f06a5708a85b`
//! (1.104.1)، الملفات:
//! - `components/containers/core/common/features.h`
//! - `components/containers/core/common/features.cc`
//!
//! الأصل تعريف واحد `BASE_FEATURE(kContainers,
//! base::FEATURE_ENABLED_BY_DEFAULT)` بتعليقه: Enable Container
//! Tabs. Allows users to open websites in contained tabs, keeping
//! different identities separate within the same browser profile.
//! اسم الـfeature المشتق من المعرف عمل ماكرو Chromium وليس في
//! اللقطة فلا يُدّعى هنا؛ القيمة الحالية (field trials وتجاوزات
//! سطر الأوامر) حد ربط Chromium تصل كمدخل `bool` عند مواضع
//! القرار (عيب CONT-01). لا اختبار أصلي لهذه الوحدة؛ اختبارات
//! الأصل تفعّل الـfeature بـ`ScopedFeatureList` وهو ما يقابله
//! تمرير `true` هنا، وتعطّله في اختبارات tab_restore وهو ما
//! يقابله تمرير `false`.

/// `kContainers` في `features.cc`:
/// `base::FEATURE_ENABLED_BY_DEFAULT`.
pub const CONTAINERS_ENABLED_BY_DEFAULT: bool = true;

#[cfg(test)]
mod tests {
    use super::*;

    /// لا اختبار أصلي؛ الافتراضية كما في الأصل.
    #[test]
    fn containers_enabled_by_default() {
        const { assert!(CONTAINERS_ENABLED_BY_DEFAULT) };
    }
}
