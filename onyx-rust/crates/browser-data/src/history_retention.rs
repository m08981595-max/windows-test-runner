// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! احتفاظ التاريخ وعدد مواقع القمة — ترجمة حرفية إلى
//! Rust من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1):
//! - `chromium_src/components/history/core/common/
//!   pref_names.h` (حقوق 2026): `kBraveHistoryRetentionDays`.
//! - `chromium_src/components/history/core/browser/
//!   history_service.cc` (حقوق 2024): ثابتا الافتراضي
//!   والأبد ودالة `HistoryRetentionDaysToTimeDelta`
//!   بفروعها؛ تسجيل الـpref وربطه وخدمة التاريخ عند حد
//!   الربط وChromium كما هما.
//! - `components/history/core/browser/
//!   brave_top_sites_constants_unittest.cc` (حقوق 2026):
//!   قيمة Android ‏15 (‏4x4 ناقص زر الزائد) وقيمة غير
//!   Android ‏12 كما في تعليق الاختبار؛ تعريف الثابت
//!   نفسه تجاوز في طبقة Chromium لا ملف Brave هنا.
//!
//! اختبار الأصل منعكس: قيمة Android. بقية اختبارات
//! الانتهاء (`brave_expire_history_backend_unittest.cc`)
//! على قاعدة بيانات Chromium فلا تنعكس هنا (عيب في
//! الوثيقة)؛ اختبارات الفروع من عندنا.

/// Number of days to retain browsing history. -1 keeps
/// history forever.
///
/// يقابل `prefs::kBraveHistoryRetentionDays`.
pub const K_BRAVE_HISTORY_RETENTION_DAYS: &str = "brave.history.retention_days";

/// يقابل `kDefaultHistoryRetentionDays` في
/// `history_service.cc`، وهو أيضًا افتراضي التسجيل في
/// `browser/brave_profile_prefs.cc`.
pub const K_DEFAULT_HISTORY_RETENTION_DAYS: i32 = 90;

/// يقابل `kKeepHistoryForever`.
pub const K_KEEP_HISTORY_FOREVER: i32 = -1;

/// يقابل نتيجة `HistoryRetentionDaysToTimeDelta`:
/// `base::TimeDelta::Max()` أو `base::Days(n)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HistoryRetentionThreshold {
    /// يقابل `base::TimeDelta::Max()` (الاحتفاظ للأبد).
    Max,
    /// يقابل `base::Days(days)`.
    Days(i32),
}

/// يقابل `HistoryRetentionDaysToTimeDelta(days)` بفروع
/// الأصل: ‏-1 للأبد، والموجب كما هو، وغيره (صفر أو
/// سالب آخر) يرجع للافتراضي 90.
pub fn history_retention_days_to_time_delta(days: i32) -> HistoryRetentionThreshold {
    if days == K_KEEP_HISTORY_FOREVER {
        return HistoryRetentionThreshold::Max;
    }
    HistoryRetentionThreshold::Days(if days > 0 {
        days
    } else {
        K_DEFAULT_HISTORY_RETENTION_DAYS
    })
}

/// يقابل `HistoryService::InitHistoryRetentionPref(prefs)`:
/// `DCHECK(prefs)` يقابله `debug_assert!` (بند 19)، ثم
/// تسجيل الـpref بمراقب التغيير فعل ربط، ثم استدعاء
/// `OnHistoryRetentionDaysChanged` فورًا فيعيد عتبة
/// القيمة الحالية.
pub fn init_history_retention_pref(
    prefs_present: bool,
    current_days: i32,
) -> HistoryRetentionThreshold {
    debug_assert!(prefs_present);
    on_history_retention_days_changed(current_days)
}

/// يقابل `HistoryService::OnHistoryRetentionDaysChanged`:
/// تحويل القيمة الحالية وإرسالها لخيط الخلفية
/// (`UpdateExpirationThreshold`) فعل ربط؛ هنا العتبة.
pub fn on_history_retention_days_changed(days: i32) -> HistoryRetentionThreshold {
    history_retention_days_to_time_delta(days)
}

/// يقابل `history::kTopSitesNumber` بشرط المنصة في
/// اختبار الأصل: Android ‏15 وغيره 12.
pub fn k_top_sites_number(is_android: bool) -> usize {
    if is_android {
        15
    } else {
        12
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retention_pref_name_and_constants_are_literal() {
        assert_eq!(
            K_BRAVE_HISTORY_RETENTION_DAYS,
            "brave.history.retention_days"
        );
        assert_eq!(K_DEFAULT_HISTORY_RETENTION_DAYS, 90);
        assert_eq!(K_KEEP_HISTORY_FOREVER, -1);
    }

    #[test]
    fn retention_branches_match_original() {
        assert_eq!(
            history_retention_days_to_time_delta(-1),
            HistoryRetentionThreshold::Max
        );
        assert_eq!(
            history_retention_days_to_time_delta(1),
            HistoryRetentionThreshold::Days(1)
        );
        assert_eq!(
            history_retention_days_to_time_delta(90),
            HistoryRetentionThreshold::Days(90)
        );
        // Zero and other negatives fall back to the default.
        assert_eq!(
            history_retention_days_to_time_delta(0),
            HistoryRetentionThreshold::Days(90)
        );
        assert_eq!(
            history_retention_days_to_time_delta(-2),
            HistoryRetentionThreshold::Days(90)
        );
    }

    #[test]
    fn init_applies_current_value_immediately() {
        assert_eq!(
            init_history_retention_pref(true, 30),
            HistoryRetentionThreshold::Days(30)
        );
        assert_eq!(
            on_history_retention_days_changed(-1),
            HistoryRetentionThreshold::Max
        );
    }

    #[cfg(debug_assertions)]
    #[test]
    #[should_panic]
    fn init_dcheck_fires_without_prefs_in_debug() {
        let _ = init_history_retention_pref(false, 90);
    }

    // انعكاس BraveTopSitesConstantsTest.
    // AndroidTopSitesNumberIsOverridden.
    #[test]
    fn android_top_sites_number_is_overridden() {
        assert_eq!(k_top_sites_number(true), 15);
        // Non-Android value per the original test's comment.
        assert_eq!(k_top_sites_number(false), 12);
    }
}
