// Copyright (c) 2023 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! Features مكوّن psst — ترجمة حرفية إلى Rust من brave-core
//! (MPL 2.0)، commit `94b90e57081f23ad4fed2e803cd5f06a5708a85b`
//! (1.104.1)، الملفات:
//! - `components/psst/core/common/features.h`
//! - `components/psst/core/common/features.cc`
//!
//! الأصل تعريف واحد `BASE_FEATURE(kEnablePsst,
//! base::FEATURE_DISABLED_BY_DEFAULT)` ودالة `IsPsstEnabled()`
//! تعيد `base::FeatureList::IsEnabled(kEnablePsst)`. اسم الـfeature
//! المشتق من المعرف عمل ماكرو Chromium وليس في اللقطة فلا يُدّعى
//! هنا؛ القيمة الحالية (field trials وتجاوزات سطر الأوامر) حد
//! ربط Chromium تصل كمدخل `bool` عند مواضع القرار (عيب PSST-09).
//! لا اختبار أصلي لهذه الوحدة؛ اختبارات الأصل تفعّل الـfeature
//! بـ`ScopedFeatureList` وهو ما يقابله تمرير `true` هنا.

/// `kEnablePsst` في `features.cc`:
/// `base::FEATURE_DISABLED_BY_DEFAULT`.
pub const ENABLE_PSST_ENABLED_BY_DEFAULT: bool = false;

/// `IsPsstEnabled()` في `features.cc`: يعيد قيمة
/// `base::FeatureList::IsEnabled(kEnablePsst)` كما يسلّمها حد
/// ربط Chromium.
pub fn is_psst_enabled(feature_list_is_enabled: bool) -> bool {
    feature_list_is_enabled
}

#[cfg(test)]
mod tests {
    use super::*;

    /// لا اختبار أصلي؛ الافتراضية وقرار القراءة كما في الأصل.
    #[test]
    fn enable_psst_disabled_by_default() {
        const { assert!(!ENABLE_PSST_ENABLED_BY_DEFAULT) };
        assert!(is_psst_enabled(true));
        assert!(!is_psst_enabled(false));
    }
}
