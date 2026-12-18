// Copyright (c) 2020 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! Features وswitches محدّث المكونات — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)، الملفات:
//! - `components/brave_component_updater/browser/features.h`
//!   + `components/brave_component_updater/browser/features.cc`
//! - `components/brave_component_updater/browser/switches.h`
//! - `app/brave_main_delegate.cc` (`GetUpdateURLHost` وحده: قرار
//!   اختيار رابط تحديث المكونات، أضافته المراجعة المستقلة R4)
//! - `components/update_client/BUILD.gn` (افتراضيا
//!   `updater_dev_endpoint` و`updater_prod_endpoint` في
//!   `declare_args`، وهما قيمتا `BUILDFLAG(UPDATER_*_ENDPOINT)`)
//!
//! لا اختبار أصلي لهذه الوحدة في اللقطة؛ اختبار أسفل الملف من
//! عندنا على الافتراضي والاسم كما هما.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - تصحيح المراجعة المستقلة R4 لـUPD-05/UPD-07: رابطا تحديث
//!   المكونات ومنطق اختيارهما موجودان في اللقطة نفسها
//!   (`GetUpdateURLHost` في `app/brave_main_delegate.cc` يستعمل
//!   الـswitch والـfeature معًا، والقيمتان افتراضيا
//!   `declare_args` في `components/update_client/BUILD.gn`)،
//!   فتُرجم القرار والقيمتان حرفيًا أسفل. ما ليس في السورس هو
//!   سيرفر goupdater نفسه خلف الرابطين، وهو يحتاج مقابلًا
//!   عندنا؛ والقيمتان قابلتان للتجاوز عند البناء
//!   (`declare_args`) فتجاوز البناء عند حد الربط. (UPD-05/07)
//! - اسم الـfeature النصي يولّده ماكرو `BASE_FEATURE` في Chromium
//!   فلا يُخترع؛ القيمة الحالية (field trial/سطر أوامر) عند حد
//!   الربط. (UPD-03)

/// افتراضي `kUseDevUpdaterUrl` في الأصل:
/// `BASE_FEATURE(kUseDevUpdaterUrl, base::FEATURE_DISABLED_BY_DEFAULT)`.
pub const USE_DEV_UPDATER_URL_ENABLED_BY_DEFAULT: bool = false;

/// `kUseGoUpdateDev` في `switches.h` حرفيًا: اسم switch سطر
/// الأوامر لاستعمال رابط goupdater التطويري.
pub const USE_GO_UPDATE_DEV_SWITCH: &str = "use-dev-goupdater-url";

/// افتراضي `updater_dev_endpoint` في
/// `components/update_client/BUILD.gn` حرفيًا، وهو قيمة
/// `BUILDFLAG(UPDATER_DEV_ENDPOINT)` عند عدم تجاوز البناء.
pub const UPDATER_DEV_ENDPOINT: &str = "https://go-updater-dev.bravesoftware.com/extensions";

/// افتراضي `updater_prod_endpoint` في
/// `components/update_client/BUILD.gn` حرفيًا، وهو قيمة
/// `BUILDFLAG(UPDATER_PROD_ENDPOINT)` عند عدم تجاوز البناء.
pub const UPDATER_PROD_ENDPOINT: &str = "https://go-updater.brave.com/extensions";

/// مقابل `GetUpdateURLHost()` في `app/brave_main_delegate.cc`
/// بترتيب فروعه نفسه: إن غاب switch الـdev ولم يُفعَّل feature
/// الـdev فالرابط الإنتاجي، وإلا رابط الـdev.
/// `has_use_go_update_dev_switch` يقابل
/// `command_line.HasSwitch(kUseGoUpdateDev)` و
/// `use_dev_updater_url_enabled` يقابل
/// `base::FeatureList::IsEnabled(kUseDevUpdaterUrl)`؛ والأصل
/// يقصّر الدائرة فلا يفحص الـfeature عند وجود الـswitch، وهو
/// ما لا يغيّر النتيجة هنا لأن المدخلين قيمتان محسومتان.
pub fn get_update_url_host(
    has_use_go_update_dev_switch: bool,
    use_dev_updater_url_enabled: bool,
) -> &'static str {
    if !has_use_go_update_dev_switch && !use_dev_updater_url_enabled {
        return UPDATER_PROD_ENDPOINT;
    }
    UPDATER_DEV_ENDPOINT
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[allow(clippy::assertions_on_constants)]
    fn defaults_and_switch_name_as_in_original() {
        assert!(!USE_DEV_UPDATER_URL_ENABLED_BY_DEFAULT);
        assert_eq!(USE_GO_UPDATE_DEV_SWITCH, "use-dev-goupdater-url");
    }

    // أضافته المراجعة المستقلة R4: فروع GetUpdateURLHost الأربعة
    // وقيمتا الرابطين كما في اللقطة.
    #[test]
    fn get_update_url_host_branches_as_in_original() {
        assert_eq!(
            get_update_url_host(false, false),
            "https://go-updater.brave.com/extensions"
        );
        assert_eq!(
            get_update_url_host(true, false),
            "https://go-updater-dev.bravesoftware.com/extensions"
        );
        assert_eq!(
            get_update_url_host(false, true),
            "https://go-updater-dev.bravesoftware.com/extensions"
        );
        assert_eq!(
            get_update_url_host(true, true),
            "https://go-updater-dev.bravesoftware.com/extensions"
        );
    }
}
