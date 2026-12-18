// Copyright (c) 2019 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! جسر دمج shell (فريق MERGE2، موجة 20 فريقًا) — طبقة
//! إعادة بناء من عندنا وفق SPEC-AR.md بندي 22 و23، ليست
//! ترجمة حرفية ولا تدّعي ذلك. كل قرار هنا مفوَّض لوحدة
//! مترجمة حرفيًا في هذه الحزمة؛ الجسر يحوّل التمثيل فقط
//! لأنواع بسيطة يستهلكها سجل إضافات shell.
//!
//! حالة الدمج وقت الكتابة: shell لا يعتمد على هذه الحزمة
//! أصلًا؛ سجله (`extensions_stage5`) يقبل أي إضافة
//! unpacked بلا تمييز معرّفات مكوّنات Brave ولا فحص
//! قائمة خبيثة ولا جدول ميزات API. خطوات الربط المطلوبة
//! في shell موثقة في
//! `docs/TEAM20-MERGE2-DATA-EXT-AR.md`.

use crate::api_features::{ApiFeature, API_FEATURES_WITH_BRAVE_TALK};
use crate::extension_ids::extensions_mv2::{
    is_known_brave_hosted_extension, is_known_web_store_hosted_extension,
};
use crate::extension_ids::{
    BRAVE_EXTENSION_ID, CRL_SET_EXTENSION_ID, GOOGLE_TRANSLATE_EXTENSION_ID,
};
use crate::extension_malware_blocklist_enforcer::{
    BlocklistObserver, ExtensionMalwareBlocklistEnforcer,
};

/// تصنيف معرّف إضافة بحسب جداول الأصل المترجمة: مكوّنات
/// Brave المدمجة ليست إضافات مستخدم، فلا تُعرض في سجل
/// shell كقابلة للحذف/التعطيل كـunpacked، ومعرّفات MV2
/// المعروفة لها مسار استضافة معروف في الأصل.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExtensionIdClass {
    /// مكوّن Brave نفسه (`BRAVE_EXTENSION_ID`).
    BraveComponent,
    /// مكوّن CRLSet (`CRL_SET_EXTENSION_ID`).
    CrlSetComponent,
    /// مكوّن Google Translate (`GOOGLE_TRANSLATE_EXTENSION_ID`).
    GoogleTranslateComponent,
    /// إضافة MV2 معروفة مستضافة عند Brave في الأصل.
    KnownBraveHostedMv2,
    /// إضافة MV2 معروفة مستضافة في متجر الويب في الأصل.
    KnownWebStoreHostedMv2,
    /// أي معرّف آخر: إضافة مستخدم عادية عند shell.
    UserExtension,
}

/// تصنيف معرّف بجداول [`crate::extension_ids`] وحدها،
/// بترتيب: المكوّنات الثلاثة أولًا ثم خرائط MV2.
pub fn classify_extension_id(id: &str) -> ExtensionIdClass {
    if id == BRAVE_EXTENSION_ID {
        ExtensionIdClass::BraveComponent
    } else if id == CRL_SET_EXTENSION_ID {
        ExtensionIdClass::CrlSetComponent
    } else if id == GOOGLE_TRANSLATE_EXTENSION_ID {
        ExtensionIdClass::GoogleTranslateComponent
    } else if is_known_brave_hosted_extension(id) {
        ExtensionIdClass::KnownBraveHostedMv2
    } else if is_known_web_store_hosted_extension(id) {
        ExtensionIdClass::KnownWebStoreHostedMv2
    } else {
        ExtensionIdClass::UserExtension
    }
}

/// هل المعرّف مكوّن مدمج لا يملكه المستخدم؟ يفوّض
/// لـ[`classify_extension_id`].
pub fn is_builtin_component_id(id: &str) -> bool {
    matches!(
        classify_extension_id(id),
        ExtensionIdClass::BraveComponent
            | ExtensionIdClass::CrlSetComponent
            | ExtensionIdClass::GoogleTranslateComponent
    )
}

/// قرار مسح الإضافات المثبتة عند تحديث قائمة الخبيثة:
/// يفوّض لحارس الأصل في
/// [`ExtensionMalwareBlocklistEnforcer`] — لا مسح قبل
/// جاهزية قاعدة Safe Browsing ولا بلا خدمة إضافات، لأن
/// مسحًا مبكرًا يعيد تفعيل ما حظرته القائمة نفسها
/// (تعليق الأصل في وحدة الحارس).
pub fn malware_sweep_should_run(
    safe_browsing_database_ready: bool,
    extension_service_present: bool,
) -> bool {
    #[derive(Default)]
    struct SweepFlag(bool);
    impl BlocklistObserver for SweepFlag {
        fn on_blocklist_updated(&mut self) {
            self.0 = true;
        }
    }
    if !extension_service_present {
        // الحارس نفسه يعود بلا فعل بلا خدمة؛ التفرع هنا
        // لتمثيل الغياب فقط لا قرار جديد.
        let enforcer = ExtensionMalwareBlocklistEnforcer::new();
        enforcer.sweep_installed_extensions(safe_browsing_database_ready, None);
        return false;
    }
    let enforcer = ExtensionMalwareBlocklistEnforcer::new();
    let mut flag = SweepFlag::default();
    enforcer.sweep_installed_extensions(safe_browsing_database_ready, Some(&mut flag));
    flag.0
}

/// ميزة API من جدول الأصل المترجم (مع Brave Talk) باسمها،
/// ليعرف shell ما إذا كان اسم API في manifest إضافة
/// ميزة Brave خاصة أصلًا قبل ادعاء دعمها.
pub fn brave_api_feature(name: &str) -> Option<&'static ApiFeature> {
    API_FEATURES_WITH_BRAVE_TALK
        .iter()
        .find(|feature| feature.name == name)
}

/// هل لميزة API متغير على القناة المطلوبة في جدول الأصل؟
pub fn brave_api_feature_on_channel(name: &str, channel: &str) -> bool {
    brave_api_feature(name).is_some_and(|feature| {
        feature
            .variants
            .iter()
            .any(|variant| variant.channel == channel)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::extension_ids::extensions_mv2::{K_UBLOCK_ID, K_WEB_STORE_UBLOCK_ID};

    #[test]
    fn classify_builtin_and_known_ids() {
        assert_eq!(
            classify_extension_id(BRAVE_EXTENSION_ID),
            ExtensionIdClass::BraveComponent
        );
        assert_eq!(
            classify_extension_id(CRL_SET_EXTENSION_ID),
            ExtensionIdClass::CrlSetComponent
        );
        assert_eq!(
            classify_extension_id(GOOGLE_TRANSLATE_EXTENSION_ID),
            ExtensionIdClass::GoogleTranslateComponent
        );
        assert_eq!(
            classify_extension_id(K_UBLOCK_ID),
            ExtensionIdClass::KnownBraveHostedMv2
        );
        assert_eq!(
            classify_extension_id(K_WEB_STORE_UBLOCK_ID),
            ExtensionIdClass::KnownWebStoreHostedMv2
        );
        // معرّف unpacked عشوائي من shell: إضافة مستخدم.
        assert_eq!(
            classify_extension_id("abcdefghijklmnopabcdefghijklmnop"),
            ExtensionIdClass::UserExtension
        );
        assert!(is_builtin_component_id(BRAVE_EXTENSION_ID));
        assert!(!is_builtin_component_id(K_UBLOCK_ID));
    }

    #[test]
    fn malware_sweep_guard_matches_enforcer() {
        assert!(!malware_sweep_should_run(false, true));
        assert!(malware_sweep_should_run(true, true));
        assert!(!malware_sweep_should_run(true, false));
        assert!(!malware_sweep_should_run(false, false));
    }

    #[test]
    fn brave_api_feature_lookup() {
        assert!(brave_api_feature("braveTheme").is_some());
        assert!(brave_api_feature("webDiscovery").is_some());
        assert!(brave_api_feature("braveTalk").is_some());
        assert!(brave_api_feature("tabs").is_none());
        assert!(brave_api_feature_on_channel("braveTheme", "stable"));
        assert!(!brave_api_feature_on_channel("braveTheme", "dev"));
        assert!(!brave_api_feature_on_channel("tabs", "stable"));
    }
}
