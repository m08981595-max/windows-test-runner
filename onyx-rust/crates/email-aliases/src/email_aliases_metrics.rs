// Copyright (c) 2026 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! مقاييس مكوّن email_aliases — ترجمة حرفية إلى Rust من brave-core
//! (MPL 2.0)، commit `94b90e57081f23ad4fed2e803cd5f06a5708a85b`
//! (1.104.1)، الملفات:
//! - `components/email_aliases/email_aliases_metrics.h`
//! - `components/email_aliases/email_aliases_metrics.cc`
//! - `components/email_aliases/email_aliases_metrics_unittest.cc`
//!   (اختباراته الأربعة منعكسة أسفل الملف بنفس البيانات والترتيب)
//!
//! حدود الربط في [`crate::bounds`] (EALIAS-03/EALIAS-05):
//! `WeeklyStorage`، و`PrefChangeRegistrar` (تغير pref الملاحظات
//! ينادي `ReportNotesCount`؛ هنا `on_notes_pref_changed`)، و
//! `base::WallClockTimer` (إعادة جدولة يومية في `ReportAllMetrics`؛
//! إطلاق المؤقت حد ربط)، وmojo `BindInterface`، وإرسال UMA/P3A.
//! `p3a_utils::RecordToHistogramBucket` من
//! `components/p3a_utils/bucket.h` مترجم بقدر استعماله هنا مع
//! `DCHECK` بـ`debug_assert!` (بندا 19/20). لا `CHECK`/
//! `NOTREACHED` في هذا الملف؛ تجاوز حدود العد حالة عادية ترجع
//! بلا تقرير كما الأصل.

use crate::bounds::{PrefRegistrySimple, PrefService, UmaHistogram, WeeklyStorage};
use crate::email_aliases_notes;
use crate::pref_names;

/// `kClipboardCopyCountHistogramName`.
pub const CLIPBOARD_COPY_COUNT_HISTOGRAM_NAME: &str = "Brave.EmailAliases.ClipboardCopyCount";

/// `kNotesCountHistogramName`.
pub const NOTES_COUNT_HISTOGRAM_NAME: &str = "Brave.EmailAliases.NotesCount";

/// `kSettingsPageMethodHistogramName`.
pub const SETTINGS_PAGE_METHOD_HISTOGRAM_NAME: &str = "Brave.EmailAliases.SettingsPageMethod";

/// `enum class SettingsPageMethod` بقيمه بترتيب الأصل؛
/// `kMaxValue = kManualNavigation`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum SettingsPageMethod {
    /// `kContextMenu`.
    ContextMenu = 0,
    /// `kAutofillBubble`.
    AutofillBubble = 1,
    /// `kAppMenu`.
    AppMenu = 2,
    /// `kManualNavigation`.
    ManualNavigation = 3,
}

impl SettingsPageMethod {
    /// `kMaxValue = kManualNavigation`.
    pub const MAX_VALUE: Self = Self::ManualNavigation;
}

/// `constexpr int kCountBuckets[] = {0, 5, 15}` في نطاق الأصل
/// المجهول.
pub const COUNT_BUCKETS: [i32; 3] = [0, 5, 15];

/// `p3a_utils::BucketIndex(buckets, value)`:
/// `DCHECK_GE(value, 0)` ثم
/// `std::lower_bound(buckets, end, value) - buckets`.
pub fn bucket_index(buckets: &[i32], value: i32) -> i32 {
    debug_assert!(value >= 0, "DCHECK_GE(value, 0)");
    buckets.partition_point(|bucket| *bucket < value) as i32
}

/// `p3a_utils::RecordToHistogramBucket(histogram_name, buckets,
/// value)`: `DCHECK(histogram_name)` ثم
/// `UmaHistogramExactLinear(name, BucketIndex(...), size + 1)`.
pub fn record_to_histogram_bucket(
    histogram: &mut dyn UmaHistogram,
    histogram_name: &str,
    buckets: &[i32],
    value: i32,
) {
    debug_assert!(!histogram_name.is_empty(), "DCHECK(histogram_name)");
    histogram.uma_histogram_exact_linear(
        histogram_name,
        bucket_index(buckets, value),
        buckets.len() as i32 + 1,
    );
}

/// `class EmailAliasesMetrics`: التخزين الأسبوعي وجدولة التقرير
/// اليومي بقدر الترجمة؛ `pref_service_` يمرر للطرق لأن ملكيته في
/// الأصل للبروفايل، والـreceivers حد mojo.
pub struct EmailAliasesMetrics<W: WeeklyStorage> {
    clipboard_copy_storage: W,
    /// عدد مرات جدولة `report_timer_` (يوم واحد في كل
    /// `ReportAllMetrics`) بقدر ما يثبت إعادة الجدولة؛ إطلاق
    /// المؤقت نفسه حد ربط (EALIAS-05).
    report_timer_starts: usize,
}

impl<W: WeeklyStorage> EmailAliasesMetrics<W> {
    /// المنشئ بترتيب الأصل: تهيئة `clipboard_copy_storage_` بـ
    /// `prefs::kClipboardCopyCountStorage` (يمرر جاهزًا هنا)،
    /// و`pref_change_registrar_.Init` وإضافة مراقبة
    /// `kEmailAliasesNotes` إلى `ReportNotesCount` (حد ربط؛
    /// المقابل `on_notes_pref_changed`)، ثم `ReportAllMetrics()`.
    pub fn new(
        pref_service: &dyn PrefService,
        histogram: &mut dyn UmaHistogram,
        clipboard_copy_storage: W,
    ) -> Self {
        let mut metrics = Self {
            clipboard_copy_storage,
            report_timer_starts: 0,
        };
        metrics.report_all_metrics(pref_service, histogram);
        metrics
    }

    /// `RegisterProfilePrefs(registry)` بترتيب الأصل وافتراضياته.
    pub fn register_profile_prefs(registry: &mut dyn PrefRegistrySimple) {
        registry.register_boolean_pref(pref_names::ALIASES_PRESENT, false);
        registry.register_list_pref(pref_names::CLIPBOARD_COPY_COUNT_STORAGE);
        registry.register_boolean_pref(pref_names::SETTINGS_PAGE_METHOD_REPORTED, false);
    }

    /// `RecordSettingsPageNavigation(method)`: مرة واحدة فقط؛
    /// إن سبق التقرير رجع بلا شيء، وإلا سجل وعلّم pref.
    pub fn record_settings_page_navigation(
        &mut self,
        pref_service: &mut dyn PrefService,
        histogram: &mut dyn UmaHistogram,
        method: SettingsPageMethod,
    ) {
        if pref_service.get_boolean(pref_names::SETTINGS_PAGE_METHOD_REPORTED) {
            return;
        }
        histogram.uma_histogram_enumeration(SETTINGS_PAGE_METHOD_HISTOGRAM_NAME, method as i32);
        pref_service.set_boolean(pref_names::SETTINGS_PAGE_METHOD_REPORTED, true);
    }

    /// `ReportEmailAliasPresence(is_present)` بترتيب الأصل: ضبط
    /// pref الحضور، والغياب يرجع فورًا، والحضور يكتم مقياس طريقة
    /// صفحة الإعدادات للمستخدمين القائمين (تعليق الأصل) ثم
    /// `ReportAllMetrics()`.
    pub fn report_email_alias_presence(
        &mut self,
        pref_service: &mut dyn PrefService,
        histogram: &mut dyn UmaHistogram,
        is_present: bool,
    ) {
        pref_service.set_boolean(pref_names::ALIASES_PRESENT, is_present);
        if !is_present {
            return;
        }
        // Suppress the settings page navigation metric for existing
        // users who already have aliases, to avoid attributing prior
        // opt-ins.
        if !pref_service.get_boolean(pref_names::SETTINGS_PAGE_METHOD_REPORTED) {
            pref_service.set_boolean(pref_names::SETTINGS_PAGE_METHOD_REPORTED, true);
        }
        self.report_all_metrics(pref_service, histogram);
    }

    /// `OnAliasCopied()`: `AddDelta(1u)` ثم `ReportCopyCount()`.
    pub fn on_alias_copied(&mut self, histogram: &mut dyn UmaHistogram) {
        self.clipboard_copy_storage.add_delta(1);
        self.report_copy_count(histogram);
    }

    /// رد `PrefChangeRegistrar` على تغير `kEmailAliasesNotes`:
    /// `ReportNotesCount` مباشرة كما ربطه منشئ الأصل.
    pub fn on_notes_pref_changed(
        &self,
        pref_service: &dyn PrefService,
        histogram: &mut dyn UmaHistogram,
    ) {
        self.report_notes_count(pref_service, histogram);
    }

    /// `ReportAllMetrics()` بترتيب الأصل: إعادة جدولة المؤقت
    /// بعد يوم (`base::Time::Now() + base::Days(1)`) ثم
    /// `ReportCopyCount()` ثم `ReportNotesCount()`.
    pub fn report_all_metrics(
        &mut self,
        pref_service: &dyn PrefService,
        histogram: &mut dyn UmaHistogram,
    ) {
        self.report_timer_starts += 1;
        self.report_copy_count(histogram);
        self.report_notes_count(pref_service, histogram);
    }

    /// عدد جدولة المؤقت اليومي (دليل إعادة الجدولة في الاختبارات).
    pub fn report_timer_starts(&self) -> usize {
        self.report_timer_starts
    }

    /// `ReportCopyCount()`: صفر أو تجاوز `int` الأقصى يرجع بلا
    /// تقرير، وإلا سجل في `kCountBuckets`.
    fn report_copy_count(&self, histogram: &mut dyn UmaHistogram) {
        let total = self.clipboard_copy_storage.get_weekly_sum();
        if total == 0 || total > i32::MAX as u64 {
            return;
        }
        record_to_histogram_bucket(
            histogram,
            CLIPBOARD_COPY_COUNT_HISTOGRAM_NAME,
            &COUNT_BUCKETS,
            total as i32,
        );
    }

    /// `ReportNotesCount()`: بلا أسماء حاضرة يرجع، وتجاوز `int`
    /// الأقصى يرجع، وإلا سجل العدد الكلي في `kCountBuckets`
    /// (الصفر يسجل bucket 0 كما اختبار الأصل).
    fn report_notes_count(&self, pref_service: &dyn PrefService, histogram: &mut dyn UmaHistogram) {
        if !pref_service.get_boolean(pref_names::ALIASES_PRESENT) {
            return;
        }
        let count = email_aliases_notes::get_total_count(pref_service);
        if count > i32::MAX as usize {
            return;
        }
        record_to_histogram_bucket(
            histogram,
            NOTES_COUNT_HISTOGRAM_NAME,
            &COUNT_BUCKETS,
            count as i32,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bounds::{HistogramTester, TestingPrefServiceSimple};
    use crate::email_aliases_notes::EmailAliasesNotes;

    /// نظير اختبار `WeeklyStorage` بقدر اختبارات الأصل: دلاء يومية
    /// ومجموع آخر سبعة أيام (`kDaysInWeek = 7` في
    /// `weekly_storage.cc`)؛ التخزين الفعلي حد ربط (EALIAS-05).
    #[derive(Default)]
    struct FakeWeeklyStorage {
        days: Vec<u64>,
    }

    impl FakeWeeklyStorage {
        fn advance_day(&mut self) {
            self.days.push(0);
        }
    }

    impl WeeklyStorage for FakeWeeklyStorage {
        fn add_delta(&mut self, delta: u64) {
            if self.days.is_empty() {
                self.days.push(0);
            }
            if let Some(today) = self.days.last_mut() {
                *today += delta;
            }
        }

        fn get_weekly_sum(&self) -> u64 {
            self.days.iter().rev().take(7).sum()
        }
    }

    /// نظير `EmailAliasesMetricsTest`: `SetUp` يسجل prefs المقاييس
    /// والملاحظات ثم ينشئ المقاييس (فيطلق `ReportAllMetrics`).
    struct EmailAliasesMetricsTest {
        pref_service: TestingPrefServiceSimple,
        histogram_tester: HistogramTester,
        metrics: EmailAliasesMetrics<FakeWeeklyStorage>,
    }

    impl EmailAliasesMetricsTest {
        fn new() -> Self {
            let mut pref_service = TestingPrefServiceSimple::new();
            EmailAliasesMetrics::<FakeWeeklyStorage>::register_profile_prefs(
                pref_service.registry(),
            );
            EmailAliasesNotes::<TestingPrefServiceSimple>::register_profile_prefs(
                pref_service.registry(),
            );
            let mut histogram_tester = HistogramTester::new();
            let metrics = EmailAliasesMetrics::new(
                &pref_service,
                &mut histogram_tester,
                FakeWeeklyStorage::default(),
            );
            Self {
                pref_service,
                histogram_tester,
                metrics,
            }
        }

        /// محاكاة إطلاق `WallClockTimer` اليومي ومرور الأيام في
        /// `FastForwardBy` بقدر أثره على التخزين الأسبوعي.
        fn fast_forward_days(&mut self, days: usize) {
            for _ in 0..days {
                self.metrics.clipboard_copy_storage.advance_day();
                self.metrics
                    .report_all_metrics(&self.pref_service, &mut self.histogram_tester);
            }
        }

        /// تحديث ملاحظة ثم إشعار `PrefChangeRegistrar` كما الأصل.
        fn update_note(&mut self, alias: &str, note: &str) {
            {
                let mut notes = EmailAliasesNotes::new(&mut self.pref_service, "user@example.com");
                notes.update_note(alias, note);
            }
            self.metrics
                .on_notes_pref_changed(&self.pref_service, &mut self.histogram_tester);
        }
    }

    /// `TEST_F(EmailAliasesMetricsTest, NotesCount)` بنفس البيانات
    /// والترتيب.
    #[test]
    fn notes_count() {
        let mut test = EmailAliasesMetricsTest::new();
        // With aliases present and no notes, reports bucket 0.
        test.metrics.report_email_alias_presence(
            &mut test.pref_service,
            &mut test.histogram_tester,
            true,
        );
        assert_eq!(
            test.histogram_tester
                .get_bucket_count(NOTES_COUNT_HISTOGRAM_NAME, 0),
            1
        );
        assert_eq!(
            test.histogram_tester
                .get_total_count(NOTES_COUNT_HISTOGRAM_NAME),
            1
        );

        // 1 note = bucket 1 (1-5).
        test.update_note("alias@example.com", "note");
        assert_eq!(
            test.histogram_tester
                .get_bucket_count(NOTES_COUNT_HISTOGRAM_NAME, 1),
            1
        );

        // 6 notes = bucket 2 (6-15).
        for i in 1..=5 {
            test.update_note(&format!("alias{i}@example.com"), "note");
        }
        assert_eq!(
            test.histogram_tester
                .get_bucket_count(NOTES_COUNT_HISTOGRAM_NAME, 2),
            1
        );

        // Without aliases present, further note changes should not
        // report.
        test.metrics.report_email_alias_presence(
            &mut test.pref_service,
            &mut test.histogram_tester,
            false,
        );
        assert_eq!(
            test.histogram_tester
                .get_total_count(NOTES_COUNT_HISTOGRAM_NAME),
            7
        );
        test.update_note("alias100@example.com", "note");
        assert_eq!(
            test.histogram_tester
                .get_total_count(NOTES_COUNT_HISTOGRAM_NAME),
            7
        );
    }

    /// `TEST_F(EmailAliasesMetricsTest, CopyCount)`.
    #[test]
    fn copy_count() {
        let mut test = EmailAliasesMetricsTest::new();
        test.metrics.report_email_alias_presence(
            &mut test.pref_service,
            &mut test.histogram_tester,
            true,
        );
        assert_eq!(
            test.histogram_tester
                .get_total_count(CLIPBOARD_COPY_COUNT_HISTOGRAM_NAME),
            0
        );

        // 3 copies = bucket 1 (1-5). Running sum recorded each call:
        // call 1: sum=1 -> bucket 1, call 2: sum=2 -> bucket 1,
        // call 3: sum=3 -> bucket 1.
        test.metrics.on_alias_copied(&mut test.histogram_tester);
        test.metrics.on_alias_copied(&mut test.histogram_tester);
        test.metrics.on_alias_copied(&mut test.histogram_tester);
        assert_eq!(
            test.histogram_tester
                .get_bucket_count(CLIPBOARD_COPY_COUNT_HISTOGRAM_NAME, 1),
            3
        );
        assert_eq!(
            test.histogram_tester
                .get_total_count(CLIPBOARD_COPY_COUNT_HISTOGRAM_NAME),
            3
        );

        // 6 more copies pushes sum to 9 = bucket 2 (6-15).
        for _ in 0..6 {
            test.metrics.on_alias_copied(&mut test.histogram_tester);
        }
        assert_eq!(
            test.histogram_tester
                .get_bucket_count(CLIPBOARD_COPY_COUNT_HISTOGRAM_NAME, 2),
            4
        );

        // Timer fires daily for 14 days — 7 additional reports while
        // in weekly window.
        test.fast_forward_days(14);
        assert_eq!(
            test.histogram_tester
                .get_total_count(CLIPBOARD_COPY_COUNT_HISTOGRAM_NAME),
            15
        );
    }

    /// `TEST_F(EmailAliasesMetricsTest, SettingsPageNavigation)`.
    #[test]
    fn settings_page_navigation() {
        let mut test = EmailAliasesMetricsTest::new();
        test.metrics.record_settings_page_navigation(
            &mut test.pref_service,
            &mut test.histogram_tester,
            SettingsPageMethod::ManualNavigation,
        );
        assert_eq!(
            test.histogram_tester.get_bucket_count(
                SETTINGS_PAGE_METHOD_HISTOGRAM_NAME,
                SettingsPageMethod::ManualNavigation as i32
            ),
            1
        );
        assert_eq!(
            test.histogram_tester
                .get_total_count(SETTINGS_PAGE_METHOD_HISTOGRAM_NAME),
            1
        );

        // Second call and existing users with aliases should be
        // suppressed.
        test.metrics.record_settings_page_navigation(
            &mut test.pref_service,
            &mut test.histogram_tester,
            SettingsPageMethod::AppMenu,
        );
        assert_eq!(
            test.histogram_tester
                .get_total_count(SETTINGS_PAGE_METHOD_HISTOGRAM_NAME),
            1
        );

        test.metrics.report_email_alias_presence(
            &mut test.pref_service,
            &mut test.histogram_tester,
            true,
        );
        test.metrics.record_settings_page_navigation(
            &mut test.pref_service,
            &mut test.histogram_tester,
            SettingsPageMethod::AppMenu,
        );
        assert_eq!(
            test.histogram_tester
                .get_total_count(SETTINGS_PAGE_METHOD_HISTOGRAM_NAME),
            1
        );
    }

    /// `TEST_F(EmailAliasesMetricsTest, ReportAllMetricsOnTimer)`.
    #[test]
    fn report_all_metrics_on_timer() {
        let mut test = EmailAliasesMetricsTest::new();
        test.metrics.report_email_alias_presence(
            &mut test.pref_service,
            &mut test.histogram_tester,
            true,
        );
        assert_eq!(
            test.histogram_tester
                .get_total_count(NOTES_COUNT_HISTOGRAM_NAME),
            1
        );

        test.fast_forward_days(1);

        assert_eq!(
            test.histogram_tester
                .get_total_count(NOTES_COUNT_HISTOGRAM_NAME),
            2
        );
    }

    /// من عندنا: قيم `SettingsPageMethod` و`kCountBuckets` وحدود
    /// الـbucket حرفيًا.
    #[test]
    fn method_and_bucket_values_match_original() {
        assert_eq!(SettingsPageMethod::ContextMenu as i32, 0);
        assert_eq!(SettingsPageMethod::AutofillBubble as i32, 1);
        assert_eq!(SettingsPageMethod::AppMenu as i32, 2);
        assert_eq!(SettingsPageMethod::ManualNavigation as i32, 3);
        assert_eq!(
            SettingsPageMethod::MAX_VALUE,
            SettingsPageMethod::ManualNavigation
        );
        assert_eq!(COUNT_BUCKETS, [0, 5, 15]);
        assert_eq!(bucket_index(&COUNT_BUCKETS, 0), 0);
        assert_eq!(bucket_index(&COUNT_BUCKETS, 1), 1);
        assert_eq!(bucket_index(&COUNT_BUCKETS, 5), 1);
        assert_eq!(bucket_index(&COUNT_BUCKETS, 6), 2);
        assert_eq!(bucket_index(&COUNT_BUCKETS, 15), 2);
        assert_eq!(bucket_index(&COUNT_BUCKETS, 16), 3);
    }
}
