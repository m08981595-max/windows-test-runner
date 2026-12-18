/* Copyright (c) 2026 The Brave Authors. All rights reserved.
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this file,
 * You can obtain one at https://mozilla.org/MPL/2.0/. */

//! أدوات مزوّد عميل الملء التلقائي على Android — ترجمة
//! حرفية إلى Rust من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملف:
//! `browser/autofill/android/java/src/org/chromium/chrome/browser/autofill/BraveAutofillClientProviderUtils.java`
//!
//! إعادة تعيين حالة خدمة Google للملء التلقائي بفروعها
//! وترتيبها حرفيًا كما في تعليق الأصل أدناه.
//!
//! لا اختبار أصلي لهذه الوحدة في اللقطة؛ اختبارات أسفل
//! الملف من عندنا على الفروع كما هي، ببدائل حدود.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `AutofillClientProviderUtils` الأصلية في Chromium
//!   و`AndroidAutofillAvailabilityStatus` بقيمه الرقمية
//!   و`Pref.AUTOFILL_USING_PLATFORM_AUTOFILL` بمساره
//!   النصي و`PrefService` وJNI (`@CalledByNative`): حدود
//!   رمزية بأسماء الأصل؛ القيم الرقمية للحالات ومسار
//!   الـpref لا تُخترع هنا، والمحفوظ رمز الـpref كما في
//!   الأصل (PWD-15).

/// حد `AndroidAutofillAvailabilityStatus` الرمزي بالحالات
/// المستدعاة في هذا الملف؛ بقية الحالات تمر كما هي في
/// `Other` بقيمتها الرقمية من الحد.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AndroidAutofillAvailabilityStatus {
    /// يقابل `ANDROID_AUTOFILL_SERVICE_IS_GOOGLE`.
    AndroidAutofillServiceIsGoogle,
    /// يقابل `AVAILABLE`.
    Available,
    /// يقابل `SETTING_TURNED_OFF`.
    SettingTurnedOff,
    /// أي حالة أصلية أخرى بقيمتها الرقمية كما أعادها الحد.
    Other(i32),
}

/// رمز `Pref.AUTOFILL_USING_PLATFORM_AUTOFILL` كما في
/// الأصل؛ مساره النصي في Chromium خارج اللقطة ولا يُخترع.
pub const AUTOFILL_USING_PLATFORM_AUTOFILL: &str = "AUTOFILL_USING_PLATFORM_AUTOFILL";

/// حد `PrefService` بقدر ما يستدعيه هذا الملف.
pub trait PrefService {
    /// يقابل `prefs.getBoolean(pref)`.
    fn get_boolean(&self, pref: &str) -> bool;
}

/// حد `AutofillClientProviderUtils` الأصلية في Chromium
/// بقدر ما يستدعيه هذا الملف.
pub trait AutofillClientProviderUtils {
    /// يقابل
    /// `AutofillClientProviderUtils.getAndroidAutofillFrameworkAvailability(prefs)`.
    fn get_android_autofill_framework_availability(
        &self,
        prefs: &dyn PrefService,
    ) -> AndroidAutofillAvailabilityStatus;
}

// Brave override for AutofillClientProviderUtils.
//
// Unlike Chrome, Brave does not have a built-in Google-synced autofill, so Google's Autofill
// with Google (AWG) service should be treated like any other third-party autofill provider (e.g.,
// 1Password, Bitwarden). This override remaps ANDROID_AUTOFILL_SERVICE_IS_GOOGLE to either
// AVAILABLE or SETTING_TURNED_OFF, enabling the autofill toggle in settings.
/// يقابل
/// `BraveAutofillClientProviderUtils.getAndroidAutofillFrameworkAvailability(prefs)`
/// بفروعه وقصر دائرته: الـpref لا يُقرأ إلا إن كانت
/// النتيجة خدمة Google.
pub fn get_android_autofill_framework_availability(
    upstream: &dyn AutofillClientProviderUtils,
    prefs: &dyn PrefService,
) -> AndroidAutofillAvailabilityStatus {
    let result = upstream.get_android_autofill_framework_availability(prefs);
    if result == AndroidAutofillAvailabilityStatus::AndroidAutofillServiceIsGoogle {
        if prefs.get_boolean(AUTOFILL_USING_PLATFORM_AUTOFILL) {
            return AndroidAutofillAvailabilityStatus::Available;
        }
        return AndroidAutofillAvailabilityStatus::SettingTurnedOff;
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    struct FakeUpstream {
        result: AndroidAutofillAvailabilityStatus,
    }

    impl AutofillClientProviderUtils for FakeUpstream {
        fn get_android_autofill_framework_availability(
            &self,
            _prefs: &dyn PrefService,
        ) -> AndroidAutofillAvailabilityStatus {
            self.result
        }
    }

    struct FakePrefService {
        using_platform_autofill: bool,
        get_boolean_calls: Cell<usize>,
    }

    impl PrefService for FakePrefService {
        fn get_boolean(&self, pref: &str) -> bool {
            assert_eq!(pref, AUTOFILL_USING_PLATFORM_AUTOFILL);
            self.get_boolean_calls.set(self.get_boolean_calls.get() + 1);
            self.using_platform_autofill
        }
    }

    fn prefs(using_platform_autofill: bool) -> FakePrefService {
        FakePrefService {
            using_platform_autofill,
            get_boolean_calls: Cell::new(0),
        }
    }

    /// لا اختبار أصلي؛ اختبارنا على فرع خدمة Google مع
    /// إعداد المنصة مفعّلًا: `AVAILABLE`.
    #[test]
    fn google_service_with_platform_autofill_on_is_available() {
        let upstream = FakeUpstream {
            result: AndroidAutofillAvailabilityStatus::AndroidAutofillServiceIsGoogle,
        };
        let prefs = prefs(true);
        assert_eq!(
            get_android_autofill_framework_availability(&upstream, &prefs),
            AndroidAutofillAvailabilityStatus::Available
        );
        assert_eq!(prefs.get_boolean_calls.get(), 1);
    }

    /// لا اختبار أصلي؛ اختبارنا على فرع خدمة Google مع
    /// إعداد المنصة مطفأً: `SETTING_TURNED_OFF`.
    #[test]
    fn google_service_with_platform_autofill_off_is_setting_turned_off() {
        let upstream = FakeUpstream {
            result: AndroidAutofillAvailabilityStatus::AndroidAutofillServiceIsGoogle,
        };
        let prefs = prefs(false);
        assert_eq!(
            get_android_autofill_framework_availability(&upstream, &prefs),
            AndroidAutofillAvailabilityStatus::SettingTurnedOff
        );
        assert_eq!(prefs.get_boolean_calls.get(), 1);
    }

    /// لا اختبار أصلي؛ اختبارنا على مرور أي نتيجة أخرى كما
    /// هي دون قراءة الـpref (قصر دائرة الأصل).
    #[test]
    fn other_result_passes_through_without_reading_pref() {
        for result in [
            AndroidAutofillAvailabilityStatus::Available,
            AndroidAutofillAvailabilityStatus::SettingTurnedOff,
            AndroidAutofillAvailabilityStatus::Other(7),
        ] {
            let upstream = FakeUpstream { result };
            let prefs = prefs(true);
            assert_eq!(
                get_android_autofill_framework_availability(&upstream, &prefs),
                result
            );
            assert_eq!(prefs.get_boolean_calls.get(), 0);
        }
    }
}
