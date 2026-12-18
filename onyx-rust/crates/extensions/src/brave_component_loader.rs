// Copyright (c) 2019 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! `BraveComponentLoader`: منطق قرار تحميل إضافة Brave
//! المدمجة — ترجمة حرفية إلى Rust من brave-core
//! (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفات:
//! - `browser/extensions/brave_component_loader.h`
//! - `browser/extensions/brave_component_loader.cc`
//! - ثابتا الاسم من `components/constants/brave_switches.h`
//!   (`kDisableBraveExtension`) و
//!   `components/constants/pref_names.h`
//!   (`kWebDiscoveryEnabled`)
//!
//! لا اختبار أصلي لهذه الوحدة في اللقطة؛ اختبارات أسفل
//! الملف من عندنا على كل فروع القرار بترتيب الأصل.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - القاعدة `extensions::ComponentLoader` و`Profile` و
//!   `PrefService` و`PrefChangeRegistrar` و
//!   `ExtensionRegistry` و`ui::ResourceBundle` وقارئ JSON
//!   و`base::CommandLine` (Chromium): تنفيذ القرار
//!   (Add/Remove/قراءة المانيفست من مورد
//!   `IDR_BRAVE_EXTENSION`/مراقبة pref) عند حد الربط؛
//!   المترجم هنا تسلسل الفروع وقيمه الحرفية.
//! - `CHECK(manifest) << "invalid Brave Extension manifest"`
//!   و`CHECK_EQ(id, brave_extension_id)` يبقيان إيقافًا
//!   فوريًا `panic!` وفق SPEC-AR.md بند 19 (قرار عبد الله
//!   20:37)، بلا قيم افتراضية آمنة: المانيفست مورد مدمج
//!   في البناء ففساده خطأ تغليف، والمعرّف مشتق من مفتاح
//!   المانيفست نفسه فاختلافه خطأ بناء — لا خطأا تشغيل
//!   عاديان. الدالتان [`check_manifest_valid`] و
//!   [`check_added_extension_id`] مقابلاهما، واختبارات
//!   أسفله تؤكد نفس نتيجة الأصل.
//! - شروط `BUILDFLAG(ENABLE_WEB_DISCOVERY)` و
//!   `ENABLE_WEB_DISCOVERY_NATIVE` وfeature
//!   `web_discovery::features::kBraveWebDiscoveryNative`
//!   مدخلات منطقية حتى تُختبر كل الفروع؛ قيم البناء
//!   الفعلية عند حد الربط. مراقبة pref
//!   `kWebDiscoveryEnabled` في المنشئ مشروطة أيضًا بـ
//!   `ENABLE_WEB_DISCOVERY` كما في الأصل.

use crate::extension_ids::BRAVE_EXTENSION_ID;

/// `switches::kDisableBraveExtension`.
pub const K_DISABLE_BRAVE_EXTENSION_SWITCH: &str = "disable-brave-extension";

/// `kWebDiscoveryEnabled` (pref في بروفايل المستخدم).
pub const K_WEB_DISCOVERY_ENABLED_PREF: &str = "brave.web_discovery_enabled";

/// مسار الإضافة النسبي في `UpdateBraveExtension`:
/// `FilePath("").Append("brave_extension")`.
pub const BRAVE_EXTENSION_PATH: &str = "brave_extension";

/// مفتاح الخلفية الشرطي في المانيفست كما هو مكتوب.
pub const MAYBE_BACKGROUND_KEY: &str = "MAYBE_background";

/// مفتاح الخلفية الفعلي الذي يحل محله عند التفعيل.
pub const BACKGROUND_KEY: &str = "background";

/// `UseBraveExtensionBackgroundPage()` بفروع buildflags
/// كما في الأصل: بلا `ENABLE_WEB_DISCOVERY` النتيجة
/// `false` دائمًا؛ ومعه `!native_enabled &&
/// GetBoolean(kWebDiscoveryEnabled)` حيث `native_enabled`
/// لا يصدق إلا بـ`ENABLE_WEB_DISCOVERY_NATIVE` وfeature
/// مفعّلة معًا.
pub fn use_brave_extension_background_page(
    enable_web_discovery: bool,
    enable_web_discovery_native: bool,
    native_feature_enabled: bool,
    web_discovery_enabled_pref: bool,
) -> bool {
    if !enable_web_discovery {
        return false;
    }
    let mut native_enabled = false;
    if enable_web_discovery_native {
        native_enabled = native_feature_enabled;
    }
    !native_enabled && web_discovery_enabled_pref
}

/// قرار `UpdateBraveExtension()` بعد قراءة المانيفست من
/// المورد والتحقق منه (`CHECK`) عند حد الربط.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpdateBraveExtensionDecision {
    /// مفتاح `kDisableBraveExtension` حاضر: عودة فورية
    /// قبل أي شيء آخر.
    ReturnDisabledBySwitch,
    /// الإضافة الحالية موجودة ومانيفستها يساوي الجديد:
    /// // Skip reload, nothing is actually changed.
    SkipReloadUnchanged,
    /// إضافة حالية مختلفة: `Remove(brave_extension_id)`
    /// ثم `Add`، مع `CHECK_EQ(id, brave_extension_id)`.
    RemoveThenAdd {
        /// هل يُنقل `MAYBE_background` إلى `background`.
        set_background: bool,
    },
    /// لا إضافة حالية: `Add` مباشرة، مع `CHECK_EQ`.
    Add { set_background: bool },
}

/// فروع `UpdateBraveExtension()` بترتيب الأصل:
/// 1. مفتاح التعطيل يعود فورًا.
/// 2. `background_value = manifest->Extract("MAYBE_background")`
///    يزيل المفتاح دائمًا؛ ويُعاد تحت `background` فقط
///    إن صدق `UseBraveExtensionBackgroundPage()` وحضرت
///    القيمة. المقارنة التالية على المانيفست بعد هذا
///    التعديل كما في الأصل.
/// 3. إضافة حالية بمانيفست حاضر ومساوٍ: تخطي إعادة
///    التحميل. `current_manifest_equals` هو
///    `current_manifest && *current_manifest->value() ==
///    *manifest` مقيّمًا عند حد الربط.
/// 4. إضافة حالية غير ذلك: إزالة ثم إضافة؛ وبلا حالية:
///    إضافة فقط.
pub fn decide_update_brave_extension(
    disable_brave_extension_switch: bool,
    use_background_page: bool,
    has_maybe_background: bool,
    current_extension_installed: bool,
    current_manifest_equals: bool,
) -> UpdateBraveExtensionDecision {
    if disable_brave_extension_switch {
        return UpdateBraveExtensionDecision::ReturnDisabledBySwitch;
    }
    let set_background = use_background_page && has_maybe_background;
    if current_extension_installed {
        if current_manifest_equals {
            return UpdateBraveExtensionDecision::SkipReloadUnchanged;
        }
        return UpdateBraveExtensionDecision::RemoveThenAdd { set_background };
    }
    UpdateBraveExtensionDecision::Add { set_background }
}

/// `AddDefaultComponentExtensions(skip_session_components)`
/// في الأصل: استدعاء القاعدة بوسيطه أولًا ثم
/// `UpdateBraveExtension()` — الترتيب والوسيط محفوظان
/// تنفيذًا لا قائمة خطوات (مراجعة 3؛ كان الوسيط يسقط).
pub fn add_default_component_extensions(
    skip_session_components: bool,
    base_add_default_component_extensions: impl FnOnce(bool),
    update_brave_extension: impl FnOnce(),
) {
    base_add_default_component_extensions(skip_session_components);
    update_brave_extension();
}

/// `CHECK(manifest) << "invalid Brave Extension manifest"`:
/// إيقاف فوري كما الأصل (بند 19)؛ `manifest_parsed` هو
/// نجاح `JSONReader::ReadDict` على مورد المانيفست المدمج
/// مقيّمًا عند حد الربط.
pub fn check_manifest_valid(manifest_parsed: bool) {
    if !manifest_parsed {
        panic!("invalid Brave Extension manifest");
    }
}

/// `CHECK_EQ(id, brave_extension_id)` بعد `Add`: إيقاف
/// فوري كما الأصل (بند 19) إن اختلف المعرّف المُعاد.
pub fn check_added_extension_id(id: &str) {
    if id != BRAVE_EXTENSION_ID {
        panic!("CHECK_EQ failed: id {id:?} != brave_extension_id {BRAVE_EXTENSION_ID:?}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn literal_constants() {
        assert_eq!(K_DISABLE_BRAVE_EXTENSION_SWITCH, "disable-brave-extension");
        assert_eq!(K_WEB_DISCOVERY_ENABLED_PREF, "brave.web_discovery_enabled");
        assert_eq!(BRAVE_EXTENSION_PATH, "brave_extension");
        assert_eq!(MAYBE_BACKGROUND_KEY, "MAYBE_background");
        assert_eq!(BACKGROUND_KEY, "background");
    }

    #[test]
    fn use_background_page_branches() {
        // بلا ENABLE_WEB_DISCOVERY: false مهما كان الباقي.
        assert!(!use_brave_extension_background_page(
            false, true, false, true
        ));
        assert!(!use_brave_extension_background_page(
            false, false, false, true
        ));
        // معه وبلا native: حكم الـpref.
        assert!(use_brave_extension_background_page(
            true, false, false, true
        ));
        assert!(!use_brave_extension_background_page(
            true, false, false, false
        ));
        // native مبني لكن feature معطلة: كأنه غير موجود.
        assert!(use_brave_extension_background_page(true, true, false, true));
        // native مفعّل: لا صفحة خلفية ولو الـpref مفعّل.
        assert!(!use_brave_extension_background_page(true, true, true, true));
        assert!(!use_brave_extension_background_page(
            true, true, true, false
        ));
    }

    #[test]
    fn update_decision_branches_in_order() {
        use UpdateBraveExtensionDecision::*;
        // مفتاح التعطيل يسبق كل شيء.
        assert_eq!(
            decide_update_brave_extension(true, true, true, true, true),
            ReturnDisabledBySwitch
        );
        // حالية مساوية: تخطٍّ.
        assert_eq!(
            decide_update_brave_extension(false, true, true, true, true),
            SkipReloadUnchanged
        );
        // حالية مختلفة: إزالة ثم إضافة، والخلفية بحسب الشرطين.
        assert_eq!(
            decide_update_brave_extension(false, true, true, true, false),
            RemoveThenAdd {
                set_background: true
            }
        );
        assert_eq!(
            decide_update_brave_extension(false, false, true, true, false),
            RemoveThenAdd {
                set_background: false
            }
        );
        assert_eq!(
            decide_update_brave_extension(false, true, false, true, false),
            RemoveThenAdd {
                set_background: false
            }
        );
        // بلا حالية: إضافة فقط (تساوي المانيفست لا معنى له).
        assert_eq!(
            decide_update_brave_extension(false, true, true, false, false),
            Add {
                set_background: true
            }
        );
        assert_eq!(
            decide_update_brave_extension(false, false, false, false, true),
            Add {
                set_background: false
            }
        );
    }

    #[test]
    fn add_default_order_and_argument() {
        // القاعدة أولًا بوسيطها كما هو، ثم التحديث.
        let log = std::cell::RefCell::new(Vec::new());
        add_default_component_extensions(
            true,
            |skip| log.borrow_mut().push(("base", skip)),
            || log.borrow_mut().push(("update", false)),
        );
        assert_eq!(*log.borrow(), [("base", true), ("update", false)]);
    }
    #[test]
    fn check_counterparts_pass_on_expected() {
        check_manifest_valid(true);
        check_added_extension_id(crate::extension_ids::BRAVE_EXTENSION_ID);
    }

    // بند 19: الوصول لفرع CHECK يؤدي لنفس نتيجة الأصل.
    #[test]
    #[should_panic(expected = "invalid Brave Extension manifest")]
    fn check_manifest_valid_panics_like_original() {
        check_manifest_valid(false);
    }

    #[test]
    #[should_panic(expected = "CHECK_EQ failed")]
    fn check_added_extension_id_panics_like_original() {
        check_added_extension_id("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa");
    }
}
