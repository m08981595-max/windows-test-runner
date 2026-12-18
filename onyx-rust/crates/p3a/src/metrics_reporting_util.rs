/* Copyright (c) 2019 The Brave Authors. All rights reserved.
 * Copyright (c) 2021 The Brave Authors. All rights reserved.
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this file,
 * You can obtain one at https://mozilla.org/MPL/2.0/. */

//! أدوات تقارير المقاييس — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفات بترتيب الأصل وقيمها وفروعها حرفيًا:
//! - `browser/metrics/metrics_reporting_util.h`
//! - `browser/metrics/metrics_reporting_util.cc`
//! - `browser/metrics/brave_metrics_service_accessor.h`
//! - `browser/metrics/brave_metrics_service_accessor.cc`
//! - شرطا بناء من `browser/metrics/buildflags/buildflags.gni`
//!   و`browser/brave_stats/buildflags.gni` بقدر ما
//!   يستعملهما هذا الملف، وثابت pref من
//!   `components/constants/pref_names.h`.
//! - انعكاس فرعي
//!   `browser/metrics/metrics_reporting_util_unittest.cc`
//!   و`browser/metrics/metrics_reporting_util_unittest_linux.cc`
//!   بقراريهما؛ إعداد `TestingBrowserProcess` ومتغير
//!   بيئة القناة في الأصل يقابلهما تمرير القيم صراحة.
//!
//! `browser/metrics/enabled_state_provider_unittest.cc`
//! و`browser/metrics/variations_browsertest.cc` يختبران
//! كود Chromium نفسه بلا وحدة Brave مترجمة هنا (عيب
//! صريح في وثيقة الموجة).
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `chrome::GetChannel()` و`version_info::Channel`
//!   (Chromium، ليستا في اللقطة): التعداد بقيمه وترتيب
//!   `switch` الأصل هنا، والقناة الحالية وسيط صريح.
//! - `BUILDFLAG(IS_BRAVE_ORIGIN_BRANDED)` و
//!   `BUILDFLAG(ENABLE_CRASH_DIALOG)` وسيطان صريحان
//!   بقيمتي شرطي البناء في الأصل؛
//!   `enable_crash_dialog = !is_android &&
//!   is_official_build` من buildflags.gni.
//! - `g_browser_process->local_state()` و
//!   `metrics::IsMetricsReportingPolicyManaged()` و
//!   `BraveMetricsServiceAccessor::
//!   IsMetricsAndCrashReportingEnabled()` الذي يفوض
//!   `IsMetricsReportingEnabled(local_state)` في
//!   Chromium: قيمها الثلاث وسيطات صريحة بترتيب فحوص
//!   الأصل، وحد الخدمة نفسه عند حد الربط.
//!
//! ## بند 19 — `NOTREACHED()` في
//! `GetDefaultPrefValueForMetricsReporting`
//! يقع بعد `switch` يغطي قيم `Channel` الخمس كلها،
//! فبلوغه مستحيل لقيمة تعداد صحيحة. في Rust التعداد
//! مغلق فالفرع غير قابل للبلوغ بالنوع، ولا مدخل مشروع
//! لاختبار `should_panic` بلا اختراع واجهة؛ موثق
//! الاستحالة كما يطلب البند، ولا قيمة افتراضية آمنة
//! بديلة ولا توسعة لأخطاء عادية.

/// يقابل `version_info::Channel` بقيمه كما يغطيها
/// `switch` الأصل وترتيبه.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Channel {
    /// يقابل `version_info::Channel::STABLE`.
    Stable,
    /// يقابل `version_info::Channel::BETA`.
    Beta,
    /// يقابل `version_info::Channel::DEV`.
    Dev,
    /// يقابل `version_info::Channel::CANARY`.
    Canary,
    /// يقابل `version_info::Channel::UNKNOWN`.
    Unknown,
}

/// يقابل `kDontAskForCrashReporting` من
/// `components/constants/pref_names.h`.
pub const K_DONT_ASK_FOR_CRASH_REPORTING: &str = "brave.dont_ask_for_crash_reporting";

/// يقابل `GetDefaultPrefValueForMetricsReporting()`
/// بفرعي شرط البناء و`switch` القناة بترتيب الأصل؛
/// القناة وشرط Brave Origin وسيطان صريحان (انظر
/// الرأس وبند 19 فيه).
pub fn get_default_pref_value_for_metrics_reporting(
    channel: Channel,
    is_brave_origin_branded: bool,
) -> bool {
    if is_brave_origin_branded {
        return false;
    }
    match channel {
        Channel::Stable => false,
        // fall through
        Channel::Beta => true,
        // fall through
        Channel::Dev => true,
        Channel::Canary => true,
        Channel::Unknown => false,
    }
    // NOTREACHED() << "Unexpected value for channel: "
    // في الأصل بعد switch الشامل؛ مستحيل البلوغ بالنوع
    // هنا (انظر رأس الملف).
}

/// يقابل `ShouldShowCrashReportPermissionAskDialog()`
/// بفرعي شرط البناء وفحوصه بترتيب الأصل؛ القيم الثلاث
/// وشرط البناء وسيطات صريحة (انظر رأس الملف).
pub fn should_show_crash_report_permission_ask_dialog(
    enable_crash_dialog: bool,
    dont_ask_for_crash_reporting: bool,
    is_metrics_reporting_policy_managed: bool,
    is_metrics_and_crash_reporting_enabled: bool,
) -> bool {
    if enable_crash_dialog {
        if dont_ask_for_crash_reporting {
            return false;
        }

        if is_metrics_reporting_policy_managed {
            return false;
        }

        if is_metrics_and_crash_reporting_enabled {
            return false;
        }

        true
    } else {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // انعكاس قرار TEST(MetricsUtilTest,
    // CrashReportPermissionAskDialogTest): بلا حوار
    // مفعّل الناتج false، ومعه تفعيل تقارير المقاييس
    // يخفي الحوار وتعطيلها يظهره (بقية الفحوص ساكنة في
    // إعداد الأصل).
    #[test]
    fn crash_report_permission_ask_dialog_test() {
        assert!(should_show_crash_report_permission_ask_dialog(
            true, false, false, false
        ));
        assert!(!should_show_crash_report_permission_ask_dialog(
            true, false, false, true
        ));
        assert!(!should_show_crash_report_permission_ask_dialog(
            false, false, false, false
        ));
    }

    // انعكاس قرار TEST(MetricsUtilTest, DefaultValueTest)
    // في metrics_reporting_util_unittest_linux.cc:
    // stable وunknown يعيدان false، وbeta وdev وcanary
    // (nightly) يعيدون true إلا بعلامة Brave Origin.
    #[test]
    fn default_value_test() {
        assert!(!get_default_pref_value_for_metrics_reporting(
            Channel::Stable,
            false
        ));
        assert!(get_default_pref_value_for_metrics_reporting(
            Channel::Beta,
            false
        ));
        assert!(!get_default_pref_value_for_metrics_reporting(
            Channel::Beta,
            true
        ));
        assert!(get_default_pref_value_for_metrics_reporting(
            Channel::Dev,
            false
        ));
        assert!(!get_default_pref_value_for_metrics_reporting(
            Channel::Dev,
            true
        ));
        assert!(get_default_pref_value_for_metrics_reporting(
            Channel::Canary,
            false
        ));
        assert!(!get_default_pref_value_for_metrics_reporting(
            Channel::Canary,
            true
        ));
        assert!(!get_default_pref_value_for_metrics_reporting(
            Channel::Unknown,
            false
        ));
    }

    #[test]
    fn crash_dialog_remaining_branches() {
        // من عندنا: فرعا عدم السؤال والسياسة المدارة.
        assert!(!should_show_crash_report_permission_ask_dialog(
            true, true, false, false
        ));
        assert!(!should_show_crash_report_permission_ask_dialog(
            true, false, true, false
        ));
        assert_eq!(
            K_DONT_ASK_FOR_CRASH_REPORTING,
            "brave.dont_ask_for_crash_reporting"
        );
    }
}
