// Copyright (c) 2026 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! مساعد حالة تحديث Omaha على أندرويد — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)، الملف:
//! - `browser/omaha/android/java/src/org/chromium/chrome/browser/omaha/BraveUpdateStatusHelper.java`
//!
//! تعليق الأصل: يغذي توفر تحديث Play Store في الـprefs التي كان
//! Omaha سيكتبها، حتى يعمل عنصر قائمة التحديث والشارة في المنبع؛
//! يطبقه `UpdateStatusProvider` عند التشغيل التالي.
//!
//! لا اختبار أصلي لهذه الوحدة في اللقطة؛ اختبارات أسفل الملف من
//! عندنا على منطق الأصل النقي كما هو.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `OmahaPrefUtils` و`ContextUtils` و`PostTask` بسمات
//!   `BEST_EFFORT_MAY_BLOCK` (Chromium/Android): حدود ربط.
//!   أسماء مفاتيح الـprefs (`PREF_LATEST_VERSION` و
//!   `PREF_MARKET_URL`) قيمها النصية ليست في اللقطة فلا تُخترع؛
//!   الـtrait بأسماء دلالية. (UPD-16)
//! - جدولة المهمة الخلفية عند حد الربط؛ الدوال هنا تبني القيم
//!   وتكتبها عبر الـtrait بترتيب الأصل.

/// مقابل `BraveUpdateStatusHelper` في الأصل (دوال ساكنة).
pub struct BraveUpdateStatusHelper;

/// حدّ ربط `OmahaPrefUtils.getSharedPreferences().edit()` بالقدر
/// المستعمل؛ أسماء المفاتيح النصية ليست في اللقطة (UPD-16).
pub trait OmahaPrefStore {
    /// مقابل `putString(PREF_LATEST_VERSION, value)`.
    fn put_latest_version(&mut self, value: &str);
    /// مقابل `putString(PREF_MARKET_URL, value)`.
    fn put_market_url(&mut self, value: &str);
    /// مقابل `remove(PREF_LATEST_VERSION)`.
    fn remove_latest_version(&mut self);
    /// مقابل `apply()`.
    fn apply(&mut self);
}

impl BraveUpdateStatusHelper {
    /// رابط المتجر كما يبنيه الأصل حرفيًا:
    /// `"market://details?id=" + packageName`.
    pub fn market_url(package_name: &str) -> String {
        format!("market://details?id={package_name}")
    }

    /// قيمة pref أحدث إصدار كما في الأصل: البادئة `"0.0.0."`
    /// لازمة لأن `VersionNumber` يحلل a.b.c.d فقط (تعليق الأصل،
    /// ومطابق لتجاوز `VersionNumberGetter.getCurrentlyUsedVersion`).
    pub fn latest_version_pref_value(version_code: i32) -> String {
        format!("0.0.0.{version_code}")
    }

    /// مقابل `setLatestVersionCode(versionCode)` في الأصل، بترتيب
    /// كتاباته: أحدث إصدار ثم رابط المتجر ثم `apply`. جدولة
    /// `PostTask` عند حد الربط.
    pub fn set_latest_version_code(
        version_code: i32,
        package_name: &str,
        prefs: &mut dyn OmahaPrefStore,
    ) {
        // الأصل يبني marketUrl قبل الكتابات (مراجعة R4).
        let market_url = Self::market_url(package_name);
        prefs.put_latest_version(&Self::latest_version_pref_value(version_code));
        prefs.put_market_url(&market_url);
        prefs.apply();
    }

    /// مقابل `clearLatestVersion()` في الأصل: إزالة أحدث إصدار
    /// ثم `apply` (رابط المتجر يبقى كما في الأصل).
    pub fn clear_latest_version(prefs: &mut dyn OmahaPrefStore) {
        prefs.remove_latest_version();
        prefs.apply();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct RecordingPrefStore {
        calls: Vec<String>,
    }

    impl OmahaPrefStore for RecordingPrefStore {
        fn put_latest_version(&mut self, value: &str) {
            self.calls.push(format!("put_latest_version {value}"));
        }
        fn put_market_url(&mut self, value: &str) {
            self.calls.push(format!("put_market_url {value}"));
        }
        fn remove_latest_version(&mut self) {
            self.calls.push("remove_latest_version".to_string());
        }
        fn apply(&mut self) {
            self.calls.push("apply".to_string());
        }
    }

    #[test]
    fn pure_values_as_in_original() {
        assert_eq!(
            BraveUpdateStatusHelper::market_url("com.brave.browser"),
            "market://details?id=com.brave.browser"
        );
        assert_eq!(
            BraveUpdateStatusHelper::latest_version_pref_value(12345),
            "0.0.0.12345"
        );
    }

    #[test]
    fn set_and_clear_write_in_original_order() {
        let mut prefs = RecordingPrefStore::default();
        BraveUpdateStatusHelper::set_latest_version_code(12345, "com.brave.browser", &mut prefs);
        assert_eq!(
            prefs.calls,
            vec![
                "put_latest_version 0.0.0.12345".to_string(),
                "put_market_url market://details?id=com.brave.browser".to_string(),
                "apply".to_string(),
            ]
        );
        prefs.calls.clear();
        BraveUpdateStatusHelper::clear_latest_version(&mut prefs);
        assert_eq!(
            prefs.calls,
            vec!["remove_latest_version".to_string(), "apply".to_string()]
        );
    }
}
