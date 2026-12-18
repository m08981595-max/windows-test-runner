// Copyright (c) 2020 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at http://mozilla.org/MPL/2.0/.

//! `browser/view_counter_model.{h,cc}` — ترجمة حرفية إلى Rust من
//! brave-core 1.104.1، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (MPL 2.0)، وفق
//! SPEC-AR.md بنود 13–17. الاختبارات تعكس
//! `browser/view_counter_model_unittest.cc` بحالاته التسع وبياناته
//! نفسها (بارامترا الاختبار 2 و4، و`kTestImageCount = 3`،
//! و`kTestCampaignsTotalImageCount = {3, 2, 3}`، وRNG حتمي
//! يسجل نطاقه).
//!
//! حدود Chromium (عيوب مطابقة صريحة):
//! - `PrefService* prefs_` في الأصل يُخزَّن ولا يُقرأ في أي
//!   موضع من الملف (التحقق الوحيد `CHECK(prefs)` في البنّاء)؛
//!   هنا وجوده مدخل `prefs_present` بنفس الـCHECK، ولا يُخزَّن.
//! - قيم `features::k*...Get()` محسومة مدخلات
//!   ([`ViewCounterModelParams`]) بافتراضيات الأصل من
//!   `features.h`؛ ربط التجارب الميدانية غير مترجم.
//! - `base::WallClockTimer` غير موجود في اللقطة: الجدولة ترجع
//!   مدة الانتظار ([`ViewCounterModel::next_count_reset_after`])
//!   بدل تشغيل مؤقّت فعلي، وإطلاقه يقابله نداء
//!   [`ViewCounterModel::reset_new_tab_takeover_count_and_schedule_next_count_reset`]
//!   (خاص في الأصل، يطلقه المؤقّت). اختبار المؤقّت في الأصل
//!   يُعكس بنداء هذا المقابل بعد التحقق من المدة.
//! - `base::RandIntInclusive` الافتراضي غير موجود في اللقطة؛
//!   الـcallback قابل للحقن كما في الأصل
//!   (`set_rand_int_inclusive_callback_for_testing`)، وبلا حقن
//!   يُستعمل مولّد محلي بسيط من ساعة النظام — انحراف صريح عن
//!   توزيع/جودة RNG الأصل، والنطاق المطلوب `(0, total - 1)`
//!   حرفي.

use std::time::Duration;

use crate::ntp_browser::features;

/// قيم بارامترات الـfeatures المحسومة من حدّ Chromium،
/// بافتراضيات `browser/features.h`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ViewCounterModelParams {
    /// `features::kInitialCountToNewTabTakeoverWallpaper.Get()`.
    pub initial_count_to_new_tab_takeover_wallpaper: i32,
    /// `features::kCountToNewTabTakeoverWallpaper.Get()`.
    pub count_to_new_tab_takeover_wallpaper: i32,
    /// `features::kResetCounterAfter.Get()`.
    pub reset_counter_after: Duration,
}

impl Default for ViewCounterModelParams {
    fn default() -> Self {
        ViewCounterModelParams {
            initial_count_to_new_tab_takeover_wallpaper:
                features::INITIAL_COUNT_TO_NEW_TAB_TAKEOVER_WALLPAPER.default_value,
            count_to_new_tab_takeover_wallpaper: features::COUNT_TO_NEW_TAB_TAKEOVER_WALLPAPER
                .default_value,
            reset_counter_after: features::RESET_COUNTER_AFTER.default_value,
        }
    }
}

/// `RandIntInclusiveCallback`:
/// `base::RepeatingCallback<int(int min, int max)>`.
pub type RandIntInclusiveCallback = Box<dyn FnMut(i32, i32) -> i32>;

/// `class ViewCounterModel` (`browser/view_counter_model.h`).
pub struct ViewCounterModel {
    params: ViewCounterModelParams,
    // For sponsored content.
    count_to_new_tab_takeover_wallpaper: i32,
    show_new_tab_takeover_wallpaper: bool,
    total_campaign_count: usize,
    // مدة جدولة إعادة الضبط التالية بدل `base::WallClockTimer`
    // (حدّ موثق في رأس الملف).
    next_count_reset_after: Duration,
    // For sponsored backgrounds.
    current_wallpaper_image_index: i32,
    total_image_count: i32,
    show_wallpaper: bool,
    rand_int_inclusive_callback: Option<RandIntInclusiveCallback>,
    // حالة المولّد المحلي عند غياب callback محقون (انحراف موثق).
    fallback_rng_state: u64,
}

impl ViewCounterModel {
    /// `ViewCounterModel(PrefService* prefs)` بافتراضيات
    /// البارامترات. `CHECK(prefs)` في الأصل يقابله تأكيد هنا.
    pub fn new(prefs_present: bool) -> Self {
        Self::with_params(prefs_present, ViewCounterModelParams::default())
    }

    /// البنّاء بقيم بارامترات محسومة (كما يضبطها اختبار الأصل
    /// عبر `ScopedFeatureList`).
    pub fn with_params(prefs_present: bool, params: ViewCounterModelParams) -> Self {
        assert!(prefs_present, "CHECK(prefs)");
        let mut model = ViewCounterModel {
            params,
            count_to_new_tab_takeover_wallpaper: 0,
            show_new_tab_takeover_wallpaper: true,
            total_campaign_count: 0,
            next_count_reset_after: Duration::ZERO,
            current_wallpaper_image_index: 0,
            total_image_count: 0,
            show_wallpaper: true,
            rand_int_inclusive_callback: None,
            fallback_rng_state: fallback_seed(),
        };
        // When browser is restarted we reset to "initial" count. This will also get
        // set again in the Reset() function, called e.g. when component is updated.
        model.count_to_new_tab_takeover_wallpaper =
            params.initial_count_to_new_tab_takeover_wallpaper - 1;
        // We also reset when a specific amount of time is elapsed while sponsored
        // content is enabled.
        model.schedule_next_new_tab_takeover_count_reset();
        model
    }

    /// `SetCampaignsTotalNewTabTakeoverCreativeCount`: الأصل
    /// يخزّن عدد الحملات فقط (`size()`) لا القيم.
    pub fn set_campaigns_total_new_tab_takeover_creative_count(
        &mut self,
        campaigns_total_creative_count: &[usize],
    ) {
        self.total_campaign_count = campaigns_total_creative_count.len();
    }

    /// `current_wallpaper_image_index()`.
    pub fn current_wallpaper_image_index(&self) -> i32 {
        self.current_wallpaper_image_index
    }

    /// `set_total_image_count(count)`.
    pub fn set_total_image_count(&mut self, count: i32) {
        self.total_image_count = count;
    }

    /// `set_show_new_tab_takeover_wallpaper(show)`.
    pub fn set_show_new_tab_takeover_wallpaper(&mut self, show: bool) {
        self.show_new_tab_takeover_wallpaper = show;
    }

    /// `set_show_wallpaper(show)`.
    pub fn set_show_wallpaper(&mut self, show: bool) {
        self.show_wallpaper = show;
    }

    /// `ShouldShowNewTabTakeover()`.
    pub fn should_show_new_tab_takeover(&self) -> bool {
        if !self.show_new_tab_takeover_wallpaper {
            return false;
        }
        self.count_to_new_tab_takeover_wallpaper == 0
    }

    /// `RegisterPageView()`: خلفيات أولًا ثم إبداعات NTT،
    /// بترتيب الأصل وتعليله.
    pub fn register_page_view(&mut self) {
        // Call BG images first to know this calling is after showing
        // a New Tab Takeover creative or not. If this calling is from a New Tab
        // Takeover creative showing, background image index should not be changed.
        self.register_page_view_for_background_images();
        self.register_page_view_for_new_tab_takeover_creatives();
    }

    fn register_page_view_for_new_tab_takeover_creatives(&mut self) {
        // The sponsored content component is not ready.
        if self.total_campaign_count == 0 {
            return;
        }
        // User turned off "Show Sponsored Images" option.
        if !self.show_new_tab_takeover_wallpaper {
            return;
        }
        // When count is `0` then UI is free to show
        // the New Tab Takeover wallpaper, until the next time `RegisterPageView`
        // is called.
        self.count_to_new_tab_takeover_wallpaper -= 1;
        if self.count_to_new_tab_takeover_wallpaper < 0 {
            // Reset count for next time.
            self.count_to_new_tab_takeover_wallpaper =
                self.params.count_to_new_tab_takeover_wallpaper - 1;
        }
    }

    fn register_page_view_for_background_images(&mut self) {
        // Don't count when sponsored content will be visible.
        if self.show_new_tab_takeover_wallpaper
            && self.total_campaign_count != 0
            && self.count_to_new_tab_takeover_wallpaper == 0
        {
            return;
        }
        self.rotate_background_wallpaper_image_index();
    }

    /// `RotateBackgroundWallpaperImageIndex()`.
    pub fn rotate_background_wallpaper_image_index(&mut self) {
        // The sponsored backgrounds component is not ready.
        if self.total_image_count == 0 {
            return;
        }
        if !self.show_wallpaper {
            return;
        }
        // Select a background image at random rather than rotating sequentially.
        let max = self.total_image_count - 1;
        self.current_wallpaper_image_index = match &mut self.rand_int_inclusive_callback {
            Some(callback) => callback(0, max),
            None => self.fallback_rand_int_inclusive(0, max),
        };
    }

    /// `MaybeResetNewTabTakeoverCount()`.
    pub fn maybe_reset_new_tab_takeover_count(&mut self) {
        // Set count so that user is more likely to see new New Tab Takeover data at
        // least once. Only reset count for sponsored content.
        if self.show_new_tab_takeover_wallpaper {
            self.count_to_new_tab_takeover_wallpaper = self
                .count_to_new_tab_takeover_wallpaper
                .min(self.params.initial_count_to_new_tab_takeover_wallpaper - 1);
        }
    }

    /// `Reset()`.
    pub fn reset(&mut self) {
        self.current_wallpaper_image_index = 0;
        self.total_image_count = 0;
        self.total_campaign_count = 0;
        self.maybe_reset_new_tab_takeover_count();
        self.schedule_next_new_tab_takeover_count_reset();
    }

    fn schedule_next_new_tab_takeover_count_reset(&mut self) {
        // الأصل: `counts_reset_timer_.Start(FROM_HERE,
        // base::Time::Now() + kResetCounterAfter.Get(), ...)`؛
        // هنا تُحفظ المدة فقط (حدّ موثق في رأس الملف).
        self.next_count_reset_after = self.params.reset_counter_after;
    }

    /// مدة جدولة إعادة الضبط التالية (مقابل مؤقّت الأصل).
    pub fn next_count_reset_after(&self) -> Duration {
        self.next_count_reset_after
    }

    /// `ResetNewTabTakeoverCountAndScheduleNextCountReset()`
    /// (خاص في الأصل؛ يطلقه المؤقّت عند انقضاء المدة).
    pub fn reset_new_tab_takeover_count_and_schedule_next_count_reset(&mut self) {
        self.maybe_reset_new_tab_takeover_count();
        self.schedule_next_new_tab_takeover_count_reset();
    }

    /// `set_rand_int_inclusive_callback_for_testing(callback)`.
    pub fn set_rand_int_inclusive_callback_for_testing(
        &mut self,
        callback: RandIntInclusiveCallback,
    ) {
        self.rand_int_inclusive_callback = Some(callback);
    }

    /// `count_to_new_tab_takeover_wallpaper_for_testing()`.
    pub fn count_to_new_tab_takeover_wallpaper_for_testing(&self) -> i32 {
        self.count_to_new_tab_takeover_wallpaper
    }

    /// `set_count_to_new_tab_takeover_wallpaper_for_testing(count)`.
    pub fn set_count_to_new_tab_takeover_wallpaper_for_testing(&mut self, count: i32) {
        self.count_to_new_tab_takeover_wallpaper = count;
    }

    /// `show_wallpaper_for_testing()`.
    pub fn show_wallpaper_for_testing(&self) -> bool {
        self.show_wallpaper
    }

    /// `show_new_tab_takeover_wallpaper_for_testing()`.
    pub fn show_new_tab_takeover_wallpaper_for_testing(&self) -> bool {
        self.show_new_tab_takeover_wallpaper
    }

    fn fallback_rand_int_inclusive(&mut self, min: i32, max: i32) -> i32 {
        // xorshift64* محلي — انحراف موثق عن `base::RandIntInclusive`.
        let mut state = self.fallback_rng_state;
        state ^= state >> 12;
        state ^= state << 25;
        state ^= state >> 27;
        self.fallback_rng_state = state;
        let value = state.wrapping_mul(0x2545_F491_4F6C_DD1D);
        let span = (max - min + 1) as u64;
        min + (value % span) as i32
    }
}

fn fallback_seed() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_nanos() as u64 | 1)
        .unwrap_or(0x9E37_79B9_7F4A_7C15)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::rc::Rc;

    // بيانات `view_counter_model_unittest.cc` حرفيًا.
    const TEST_IMAGE_COUNT: i32 = 3;
    const TEST_CAMPAIGNS_TOTAL_IMAGE_COUNT: [usize; 3] = [3, 2, 3];

    // `SetUp()` في الأصل: initial=2 وcount=4 عبر ScopedFeatureList.
    fn test_model() -> ViewCounterModel {
        ViewCounterModel::with_params(
            true,
            ViewCounterModelParams {
                initial_count_to_new_tab_takeover_wallpaper: 2,
                count_to_new_tab_takeover_wallpaper: 4,
                reset_counter_after: features::RESET_COUNTER_AFTER.default_value,
            },
        )
    }

    struct DeterministicRng {
        next_index: Rc<Cell<i32>>,
        last_min: Rc<Cell<i32>>,
        last_max: Rc<Cell<i32>>,
    }

    // `InstallDeterministicBackgroundRng` في الأصل.
    fn install_deterministic_rng(model: &mut ViewCounterModel) -> DeterministicRng {
        let rng = DeterministicRng {
            next_index: Rc::new(Cell::new(0)),
            last_min: Rc::new(Cell::new(-1)),
            last_max: Rc::new(Cell::new(-1)),
        };
        let (next, min, max) = (
            Rc::clone(&rng.next_index),
            Rc::clone(&rng.last_min),
            Rc::clone(&rng.last_max),
        );
        model.set_rand_int_inclusive_callback_for_testing(Box::new(move |lo, hi| {
            min.set(lo);
            max.set(hi);
            next.get()
        }));
        rng
    }

    #[test]
    fn ntp_sponsored_content_test() {
        let mut model = test_model();
        model
            .set_campaigns_total_new_tab_takeover_creative_count(&TEST_CAMPAIGNS_TOTAL_IMAGE_COUNT);
        // Loading initial count times.
        for _ in 0..2 - 1 {
            assert!(!model.should_show_new_tab_takeover());
            model.register_page_view();
        }
        for _ in 0..30 {
            assert!(model.should_show_new_tab_takeover());
            model.register_page_view();
            // Loading regular-count times.
            for _ in 0..4 - 1 {
                assert!(!model.should_show_new_tab_takeover());
                model.register_page_view();
            }
        }
    }

    #[test]
    fn ntp_sponsored_content_count_to_new_tab_takeover_test() {
        let mut model = test_model();
        model
            .set_campaigns_total_new_tab_takeover_creative_count(&TEST_CAMPAIGNS_TOTAL_IMAGE_COUNT);
        assert!(!model.should_show_new_tab_takeover());
        model.register_page_view();
        assert!(model.should_show_new_tab_takeover());
        model.register_page_view();
        for _ in 0..4 - 1 {
            assert!(!model.should_show_new_tab_takeover());
            model.register_page_view();
        }
        assert!(model.should_show_new_tab_takeover());
        model.register_page_view();
    }

    #[test]
    fn ntp_sponsored_content_count_reset_test() {
        let mut model = test_model();
        model
            .set_campaigns_total_new_tab_takeover_creative_count(&TEST_CAMPAIGNS_TOTAL_IMAGE_COUNT);
        assert_eq!(1, model.count_to_new_tab_takeover_wallpaper_for_testing());
        model.register_page_view();
        assert!(model.should_show_new_tab_takeover());
        model.register_page_view();
        assert!(!model.should_show_new_tab_takeover());
        assert_eq!(3, model.count_to_new_tab_takeover_wallpaper_for_testing());
        model.reset();
        assert_eq!(1, model.count_to_new_tab_takeover_wallpaper_for_testing());
    }

    #[test]
    fn ntp_sponsored_content_count_reset_min_test() {
        let mut model = test_model();
        model
            .set_campaigns_total_new_tab_takeover_creative_count(&TEST_CAMPAIGNS_TOTAL_IMAGE_COUNT);
        assert_eq!(1, model.count_to_new_tab_takeover_wallpaper_for_testing());
        model.register_page_view();
        assert!(model.should_show_new_tab_takeover());
        assert_eq!(0, model.count_to_new_tab_takeover_wallpaper_for_testing());
        model.reset();
        assert!(model.should_show_new_tab_takeover());
        assert_eq!(0, model.count_to_new_tab_takeover_wallpaper_for_testing());
    }

    #[test]
    fn ntp_sponsored_content_count_reset_timer_test() {
        let mut model = test_model();
        model
            .set_campaigns_total_new_tab_takeover_creative_count(&TEST_CAMPAIGNS_TOTAL_IMAGE_COUNT);
        assert_eq!(1, model.count_to_new_tab_takeover_wallpaper_for_testing());
        model.register_page_view();
        assert!(model.should_show_new_tab_takeover());
        model.register_page_view();
        assert!(!model.should_show_new_tab_takeover());
        assert_eq!(3, model.count_to_new_tab_takeover_wallpaper_for_testing());
        // FastForwardBy(kResetCounterAfter) في الأصل: المدة
        // المجدولة هي البارامتر نفسه، وإطلاق المؤقّت يقابله
        // النداء التالي (حدّ موثق في رأس الملف).
        assert_eq!(
            model.next_count_reset_after(),
            features::RESET_COUNTER_AFTER.default_value
        );
        model.reset_new_tab_takeover_count_and_schedule_next_count_reset();
        assert_eq!(1, model.count_to_new_tab_takeover_wallpaper_for_testing());
        model.register_page_view();
        assert!(model.should_show_new_tab_takeover());
        model.register_page_view();
        assert!(!model.should_show_new_tab_takeover());
        assert_eq!(3, model.count_to_new_tab_takeover_wallpaper_for_testing());
        model.reset_new_tab_takeover_count_and_schedule_next_count_reset();
        assert_eq!(1, model.count_to_new_tab_takeover_wallpaper_for_testing());
    }

    #[test]
    fn ntp_background_images_test() {
        let mut model = test_model();
        model
            .set_campaigns_total_new_tab_takeover_creative_count(&TEST_CAMPAIGNS_TOTAL_IMAGE_COUNT);
        model.set_total_image_count(TEST_IMAGE_COUNT);
        let rng = install_deterministic_rng(&mut model);
        for i in 0..2 - 1 {
            rng.next_index.set((i + 1) % TEST_IMAGE_COUNT);
            model.register_page_view();
            assert_eq!(0, rng.last_min.get());
            assert_eq!(TEST_IMAGE_COUNT - 1, rng.last_max.get());
            assert_eq!(rng.next_index.get(), model.current_wallpaper_image_index());
        }
        // Skip next sponsored image
        model.register_page_view();
        for i in 0..4 - 1 {
            rng.next_index.set((i + 2) % TEST_IMAGE_COUNT);
            model.register_page_view();
            assert_eq!(rng.next_index.get(), model.current_wallpaper_image_index());
        }
        assert_eq!(0, model.count_to_new_tab_takeover_wallpaper_for_testing());
        let image_index = model.current_wallpaper_image_index();
        model.register_page_view();
        assert_ne!(0, model.count_to_new_tab_takeover_wallpaper_for_testing());
        assert_eq!(image_index, model.current_wallpaper_image_index());
    }

    #[test]
    fn ntp_background_images_with_sponsored_content_disabled_test() {
        let mut model = test_model();
        model.set_total_image_count(TEST_IMAGE_COUNT);
        model
            .set_campaigns_total_new_tab_takeover_creative_count(&TEST_CAMPAIGNS_TOTAL_IMAGE_COUNT);
        let rng = install_deterministic_rng(&mut model);
        model.set_show_new_tab_takeover_wallpaper(false);
        const TEST_PAGE_VIEW_COUNT: i32 = 30;
        for i in 0..TEST_PAGE_VIEW_COUNT {
            rng.next_index.set(i % TEST_IMAGE_COUNT);
            model.register_page_view();
            assert_eq!(rng.next_index.get(), model.current_wallpaper_image_index());
        }
        let latest_wallpaper_index = model.current_wallpaper_image_index();
        model.set_show_wallpaper(false);
        for _ in 0..TEST_PAGE_VIEW_COUNT {
            assert_eq!(
                latest_wallpaper_index,
                model.current_wallpaper_image_index()
            );
            model.register_page_view();
        }
    }

    #[test]
    fn ntp_background_images_with_empty_campaign_test() {
        let mut model = test_model();
        model.reset();
        model.set_total_image_count(TEST_IMAGE_COUNT);
        model.set_show_new_tab_takeover_wallpaper(true);
        model.set_count_to_new_tab_takeover_wallpaper_for_testing(0);
        let rng = install_deterministic_rng(&mut model);
        const TEST_PAGE_VIEW_COUNT: i32 = 30;
        for i in 0..TEST_PAGE_VIEW_COUNT {
            rng.next_index.set(i % TEST_IMAGE_COUNT);
            model.register_page_view();
            assert_eq!(rng.next_index.get(), model.current_wallpaper_image_index());
        }
    }

    #[test]
    fn ntp_failed_to_load_sponsored_images_test() {
        let mut model = test_model();
        model
            .set_campaigns_total_new_tab_takeover_creative_count(&TEST_CAMPAIGNS_TOTAL_IMAGE_COUNT);
        model.set_total_image_count(TEST_IMAGE_COUNT);
        let rng = install_deterministic_rng(&mut model);
        for i in 0..2 - 1 {
            rng.next_index.set((i + 1) % TEST_IMAGE_COUNT);
            model.register_page_view();
            assert_eq!(rng.next_index.get(), model.current_wallpaper_image_index());
        }
        assert!(model.should_show_new_tab_takeover());
        rng.next_index.set(2);
        model.rotate_background_wallpaper_image_index();
        assert_eq!(0, rng.last_min.get());
        assert_eq!(TEST_IMAGE_COUNT - 1, rng.last_max.get());
        assert_eq!(2, model.current_wallpaper_image_index());
        model.register_page_view();
        assert_eq!(2, model.current_wallpaper_image_index());
        rng.next_index.set(1);
        model.register_page_view();
        assert_eq!(1, model.current_wallpaper_image_index());
    }

    #[test]
    #[should_panic(expected = "CHECK(prefs)")]
    fn null_prefs_check_panics_like_original_check() {
        let _ = ViewCounterModel::new(false);
    }

    #[test]
    fn defaults_come_from_features_header() {
        let model = ViewCounterModel::new(true);
        // initial افتراضيًا 2 فيكون العدّاد 1، والجدولة يوم واحد.
        assert_eq!(1, model.count_to_new_tab_takeover_wallpaper_for_testing());
        assert_eq!(model.next_count_reset_after(), Duration::from_secs(86_400));
        assert!(model.show_wallpaper_for_testing());
        assert!(model.show_new_tab_takeover_wallpaper_for_testing());
        assert_eq!(0, model.current_wallpaper_image_index());
    }
}
