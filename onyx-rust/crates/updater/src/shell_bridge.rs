// Copyright (c) 2025 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! جسر دمج shell (فريق MERGE2، موجة 20 فريقًا) — طبقة
//! إعادة بناء من عندنا وفق SPEC-AR.md بندي 22 و23، ليست
//! ترجمة حرفية ولا تدّعي ذلك. كل قرار مفوَّض لوحدة
//! مترجمة حرفيًا في هذه الحزمة.
//!
//! حالة الدمج وقت الكتابة: shell لا يعتمد على هذه الحزمة
//! أصلًا؛ تحديثه (`stage6_core::install_update_beside`)
//! تثبيت محلي بجانب الحالي ببصمة SHA-256 وقناة نصية
//! يقارنها بنفسه، بلا قواعد قناة/آلية الأصل وبلا تحديث
//! مكونات. خطوات الربط المطلوبة في shell موثقة في
//! `docs/TEAM20-MERGE2-DATA-EXT-AR.md`.
//!
//! حدّ صريح (بند 6): نقاط تحديث Brave
//! (`go-updater.brave.com` وappcast Sparkle) سيرفرات
//! Brave لا سيرفراتنا؛ الجسر لا يعرضها كوجهة استعمال،
//! وأي جلب تحديث فعلي يحتاج مقابلًا عندنا بقرار عبد
//! الله، لا ربطًا صامتًا بسيرفر الأصل.

use crate::brave_on_demand_updater::component_update_disabled_after_register;
use crate::brave_updater_features::{enable_omaha4, get_update_channel};

/// اسم switch السماح بتحديث مكونات Brave كما الأصل
/// (`allow-brave-component-update`)، ليفحصه shell في
/// سطر أوامره بدل كتابة النص من عنده.
pub use crate::brave_on_demand_updater::ALLOW_BRAVE_COMPONENT_UPDATE_SWITCH;

/// قناة تحديث المتصفح بقواعد الأصل المترجمة
/// (`release` تصبح `stable`، وغير x86_64 تلحقه
/// `-arm64`)، بدل مقارنة قناة نصية خام في shell قد
/// ترفض حزمة قناتها `stable` لبناء `release` أو تقبل
/// حزمة معمارية أخرى.
pub fn browser_update_channel(channel_name: &str, os_architecture: &str) -> String {
    get_update_channel(channel_name, os_architecture)
}

/// هل آلية Omaha 4 مبنية أصلًا لهذا البناء؟ قاعدة الأصل
/// المترجمة: `enable_updater && is_mac` فقط، فعلى
/// Windows/Linux الجواب لا دائمًا والآلية هي القديمة/
/// المحلية عندنا. يمنع shell من انتظار مسار Omaha 4
/// لن يوجد على منصته.
pub fn omaha4_built_for(enable_updater: bool, is_mac: bool) -> bool {
    enable_omaha4(enable_updater, is_mac)
}

/// هل تحديث المكونات معطَّل فعلًا بعد switch السماح؟
/// يفوّض لحساب الأصل المستخرج
/// [`component_update_disabled_after_register`] الذي
/// يستعمله التسجيل نفسه: التعطيل يبقى إلا إن حضر
/// switch السماح.
pub fn component_update_disabled(
    is_component_update_disabled: bool,
    allow_brave_component_update_switch: bool,
) -> bool {
    component_update_disabled_after_register(
        is_component_update_disabled,
        allow_brave_component_update_switch,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn update_channel_rules_match_original() {
        assert_eq!(browser_update_channel("release", "x86_64"), "stable");
        assert_eq!(browser_update_channel("release", "arm64"), "stable-arm64");
        assert_eq!(browser_update_channel("beta", "x86_64"), "beta");
        assert_eq!(browser_update_channel("nightly", "arm64"), "nightly-arm64");
    }

    #[test]
    fn omaha4_only_when_updater_on_mac() {
        assert!(omaha4_built_for(true, true));
        assert!(!omaha4_built_for(true, false));
        assert!(!omaha4_built_for(false, true));
        assert!(!omaha4_built_for(false, false));
    }

    #[test]
    fn component_update_disabled_only_without_allow_switch() {
        assert!(component_update_disabled(true, false));
        assert!(!component_update_disabled(true, true));
        assert!(!component_update_disabled(false, false));
        assert!(!component_update_disabled(false, true));
    }
}
