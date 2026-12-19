// Copyright (c) 2025 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! Updates — وحدات نقية من مكوّنات تحديث Brave (موجة سابعة).
//!
//! ترجمة حرفية إلى Rust من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! مكوّنًا بمكوّن من سورس `reference/brave-core` بلا تقريب ولا
//! اختراع (SPEC-AR.md بنود 13-19). المحرك Chromium يبقى تحت كما
//! هو (بند 14)؛ حدوده هنا traits بأسماء الأصل بلا تنفيذ مخترع.
//! سيرفرات تحديث Brave ليست في السورس وتحتاج مقابلًا عندنا —
//! عيب صريح موثق، ولا قناة مخترعة. خريطة الأصل←Rust والعيوب
//! المرقمة UPD-01.. في `docs/WAVE7-UPDATES-AR.md`.
//!
//! الوحدات بترتيب مسارات الأصل:
//! - [`brave_component_updater_features`][]:
//!   `components/brave_component_updater/browser/features.*`
//!   و`switches.h`
//! - [`dat_file_util`][]:
//!   `components/brave_component_updater/browser/dat_file_util.*`
//! - [`brave_component`][]:
//!   `components/brave_component_updater/browser/brave_component.*`
//! - [`brave_component_installer`][]:
//!   `components/brave_component_updater/browser/brave_component_installer.*`
//! - [`brave_component_updater_delegate`][]:
//!   `components/brave_component_updater/browser/brave_component_updater_delegate.*`
//! - [`brave_on_demand_updater`][]:
//!   `components/brave_component_updater/browser/brave_on_demand_updater.*`
//! - [`mock_on_demand_updater`][]:
//!   `components/brave_component_updater/browser/mock_on_demand_updater.*`
//! - [`local_data_files`][]:
//!   `components/brave_component_updater/browser/local_data_files_*`
//! - [`update_client`][]: `components/update_client/*`
//! - [`brave_configurator`][]:
//!   `browser/component_updater/brave_component_updater_configurator.*`
//! - [`brave_updater_features`][]: `browser/updater/features.*`
//!   و`buildflags.gni`
//! - [`updater_p3a`][]: `browser/updater/updater_p3a.*`
//! - [`omaha_android`][]: `browser/omaha/android/*`
//!
//! حدّا ربط Chromium المشتركان: [`base_value`] و[`pref_service`].

#![forbid(unsafe_code)]

/// قفل مع استرداد التسمم (SPEC-AR.md بند 20): مواضع استعماله
/// تقابل أعضاء/متغيرات عادية بلا قفل في الأصل
/// (`brave_on_demand_updater.h:56-57`،
/// `browser/updater/features.cc:27`، وmock الاختبار)، فتسمم
/// `Mutex` أثر Rust وحده لا مقابل له في الأصل ولا يوقف الأصل
/// عنده. الاسترداد بـ`into_inner` يكمل بالحالة كما يكمل الأصل،
/// بدل إنهاء مخترع. الحالة المحمية تعيينات بسيطة
/// (تبادل مؤشر/bool/Option أو دفع لقائمة) تبقى صالحة بعد أي
/// panic أثناء حمل القفل؛ وفي بناء الإنتاج `panic=abort` ينهي
/// العملية أصلًا فلا يبقى قفل مسموم يُسترد.
pub(crate) fn lock_recovering<T>(mutex: &std::sync::Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

#[cfg(test)]
mod lock_recovering_tests {
    #[test]
    fn poisoned_lock_recovers_instead_of_aborting() {
        // بند 20: لا قفل في الأصل، فالتسمم لا يوقف العملية.
        let mutex = std::sync::Mutex::new(1);
        let poisoned = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _guard = mutex.lock().unwrap();
            panic!("poison the lock");
        }));
        assert!(poisoned.is_err());
        assert!(mutex.is_poisoned());
        *super::lock_recovering(&mutex) += 1;
        assert_eq!(*super::lock_recovering(&mutex), 2);
    }
}

/// حدّ ربط `base::Value` وJSON من Chromium.
pub mod base_value;
/// مكوّن Brave القابل للتحديث وحدّ الـDelegate.
pub mod brave_component;
/// سياسة تثبيت مكوّنات Brave.
pub mod brave_component_installer;
/// Delegate محدّث المكونات.
pub mod brave_component_updater_delegate;
/// Features وswitches محدّث المكونات.
pub mod brave_component_updater_features;
/// مهيّئ محدّث المكونات (`browser/component_updater`).
pub mod brave_configurator;
/// تحديث المكونات عند الطلب وحدّ `OnDemandUpdater`.
pub mod brave_on_demand_updater;
/// Features محدّث المتصفح (Omaha 4) وقاعدة `enable_omaha4`.
pub mod brave_updater_features;
/// قراءة ملفات DAT.
pub mod dat_file_util;
/// خدمة ملفات البيانات المحلية ومراقبوها.
pub mod local_data_files;
/// Mock محدّث عند الطلب للاختبارات. في الأصل هدف `testonly`
/// (`test_support` في BUILD.gn) فلا يدخل بناء الإنتاج؛ هنا
/// بوابة `cfg(test)` أو feature `test-support` (مراجعة R4).
#[cfg(any(test, feature = "test-support"))]
pub mod mock_on_demand_updater;
/// مساعد حالة تحديث Omaha على أندرويد.
pub mod omaha_android;
/// حدّ ربط `PrefService` و`PrefRegistrySimple` من Chromium.
pub mod pref_service;
/// عميل تحديث GitHub Releases عبر HTTPS قابل لنقل الاستضافة
/// (SPEC بند 35-أ/36): نظيرنا الخاص، مانيفست موقّع Ed25519
/// وبصمة SHA-256 وrollback محلي وفشل مغلق. ليست ترجمة حرفية.
pub mod releases;
/// جسر دمج shell (MERGE2): إعادة بناء من عندنا تفوّض
/// للوحدات المترجمة، ليست ترجمة حرفية.
pub mod shell_bridge;
/// عميل التحديث الحافظ للخصوصية (`components/update_client`).
pub mod update_client;
/// قياس نجاح التحديث (P3A).
pub mod updater_p3a;
