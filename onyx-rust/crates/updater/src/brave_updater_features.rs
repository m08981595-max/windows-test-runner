// Copyright (c) 2024 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! Features محدّث المتصفح (Omaha 4) — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)، الملفات:
//! - `browser/updater/features.h` + `browser/updater/features.cc`
//! - `browser/updater/buildflags.gni` (قاعدة `enable_omaha4`)
//! - `browser/mac/sparkle_glue.mm` (`GetUpdateChannel` و
//!   `feedURLStringForUpdater` وحدهما: رابط تغذية Sparkle
//!   النقي، أضافته المراجعة المستقلة R4؛ بقية غراء Sparkle
//!   غير مترجمة، UPD-17)
//! - `components/constants/brave_switches.h`
//!   (`kUpdateFeedURL`)
//!
//! الاختبارات أسفل الملف تعكس
//! `browser/updater/features_unittest.cc` الأصلي بنفس الحالات
//! والبيانات والترتيب، وتضيف حالات حدية موسومة بأنها من عندنا.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `base::FeatureList::IsEnabled(kBraveUseOmaha4)` و
//!   `kLegacyFallbackIntervalDays.Get()` و`base::Time::Now()`
//!   (Chromium، ليست في اللقطة): القيم الحالية تصل كمدخلات عند حد
//!   الربط، والمترجم هو التعريفات وافتراضياتها ومنطق القرار
//!   والتخزين المؤقت (cache) كما في الأصل. اسم الـfeature النصي
//!   يولّده ماكرو `BASE_FEATURE` في Chromium فلا يُخترع هنا؛ اسم
//!   البارامتر الصريح منقول حرفيًا. (UPD-03)
//! - `ShouldUseOmaha4()` في الأصل يستعمل متغيرًا عامًا
//!   `g_use_omaha4` يبقى ثابتًا عبر الاستدعاءات؛ مقابله
//!   [`should_use_omaha4`] بحالة عامة محفوظة كما الأصل
//!   (أضافته المراجعة R4)، وصيغة الاختبار
//!   `ShouldUseOmaha4ForTesting(now, state)` بحالة يملكها
//!   المستدعي كما في الأصل. (UPD-03)
//! - `base::Time` ممثلة بعدد الأيام منذ الوقت الفارغ
//!   (`(now - base::Time()).InDays()` في الأصل، قطع نحو الصفر).
//!   تحويل الوقت الحقيقي إلى أيام عند حد الربط.
//! - `VLOG(1)` في الأصل لم يُترجم (لا طبقة logging بعد)؛ السلوك
//!   المرئي للمستدعي نفسه. (UPD-04)
//! - تصحيح المراجعة R4 لـUPD-05: صيغة رابط تغذية Sparkle
//!   موجودة في اللقطة (`browser/mac/sparkle_glue.mm`) فتُرجم
//!   بناؤها النقي أسفل؛ ما ليس في السورس هو سيرفرات التحديث
//!   نفسها (Omaha 4 وSparkle appcast والlegacy) وهي تحتاج
//!   مقابلًا عندنا. (UPD-05)

/// افتراضي `kBraveUseOmaha4` في الأصل:
/// `BASE_FEATURE(kBraveUseOmaha4, base::FEATURE_DISABLED_BY_DEFAULT)`.
pub const BRAVE_USE_OMAHA4_ENABLED_BY_DEFAULT: bool = false;

/// `kLegacyFallbackIntervalDays` — اسم البارامتر كما في الأصل.
pub const LEGACY_FALLBACK_INTERVAL_DAYS_PARAM: &str = "legacy-fallback-interval-days";
/// `kLegacyFallbackIntervalDays` — الافتراضي (`int`) كما في الأصل.
pub const LEGACY_FALLBACK_INTERVAL_DAYS_DEFAULT: i32 = 5;

/// قاعدة `browser/updater/buildflags.gni` حرفيًا:
/// `enable_omaha4 = enable_updater && is_mac`، مع تأكيد الأصل
/// `assert(!enable_omaha4 || enable_updater)` وهو متحقق بالبناء.
/// تعليق الأصل: Omaha 4 يُبنى في Brave على macOS فقط حاليًا
/// (هجرة من Sparkle)، وبقية المنصات على الآلية القديمة.
pub const fn enable_omaha4(enable_updater: bool, is_mac: bool) -> bool {
    enable_updater && is_mac
}

/// مقابل `ShouldUseOmaha4Impl` في الأصل، بترتيب فروعه نفسه:
/// إن لم تكن الحالة محسومة، ففي كل يوم يقبل القسمة على فترة
/// الرجوع للآلية القديمة تُفرض الآلية القديمة (`false`)، وإلا
/// يقرر الـfeature flag. النتيجة تُحفظ في `state` وتبقى ثابتة
/// عبر الاستدعاءات كما في الأصل.
///
/// `days_since_null` يقابل `(now - base::Time()).InDays()`،
/// و`feature_enabled` يقابل `FeatureList::IsEnabled(kBraveUseOmaha4)`،
/// و`legacy_fallback_interval_days` يقابل
/// `kLegacyFallbackIntervalDays.Get()`.
///
/// فترة صفر: الأصل يقسم على صفر فينهار فورًا (سلوك غير معرّف في
/// C++ يوقف العملية عمليًا)؛ هنا `panic` فوري بالمثل، ولا تُستبدل
/// بقيمة افتراضية آمنة (SPEC-AR.md بند 19). الفترة تأتي من
/// field trial وافتراضيها 5، فالصفر لا يحدث إلا بتجربة خاطئة.
pub fn should_use_omaha4_impl(
    days_since_null: i64,
    state: &mut Option<bool>,
    feature_enabled: bool,
    legacy_fallback_interval_days: i32,
) -> bool {
    if let Some(value) = *state {
        // الأصل يرجع state.value() المحسومة بلا إعادة حساب
        // (browser/updater/features.cc:30,45).
        return value;
    }
    // Whether Omaha 4 should be used is mostly determined by the
    // feature flag. However, we also want to give the legacy
    // implementation a chance to run every X days. This lets us
    // recover from a situation where updates with Omaha 4 are
    // broken because of a bug. Once Omaha 4 is stable, we can
    // remove the periodic fallback. (تعليق الأصل)
    let value = if days_since_null % i64::from(legacy_fallback_interval_days) == 0 {
        false
    } else {
        feature_enabled
    };
    *state = Some(value);
    // الأصل يضبط الحالة في الطرفين ثم يرجع state.value()
    // (features.cc:38-45)؛ إرجاع القيمة المضبوطة نفسها يلغي
    // expect المخترع بلا تغيير سلوك (بند 20).
    value
}

/// مقابل `ShouldUseOmaha4()` في الأصل: النتيجة تُحسم في أول
/// استدعاء وتُحفظ في الحالة العامة `g_use_omaha4` وتبقى ثابتة
/// عبر الاستدعاءات مهما تغيرت المدخلات بعدها، كما في الأصل.
/// المدخلات تقابل `base::Time::Now()` و
/// `FeatureList::IsEnabled(kBraveUseOmaha4)` و
/// `kLegacyFallbackIntervalDays.Get()` عند حد الربط (UPD-03).
pub fn should_use_omaha4(
    now_days: i64,
    feature_enabled: bool,
    legacy_fallback_interval_days: i32,
) -> bool {
    static G_USE_OMAHA4: std::sync::Mutex<Option<bool>> = std::sync::Mutex::new(None);
    // الأصل متغير عام عادي بلا قفل (features.cc:27)؛ استرداد
    // التسمم بدل إنهاء مخترع (بند 20، انظر lock_recovering).
    let mut state = crate::lock_recovering(&G_USE_OMAHA4);
    should_use_omaha4_impl(
        now_days,
        &mut state,
        feature_enabled,
        legacy_fallback_interval_days,
    )
}

/// مقابل `ShouldUseOmaha4ForTesting(now, state)` في الأصل؛
/// `now_days` يقابل `now` بعد تحويله أيامًا منذ الوقت الفارغ.
pub fn should_use_omaha4_for_testing(
    now_days: i64,
    state: &mut Option<bool>,
    feature_enabled: bool,
    legacy_fallback_interval_days: i32,
) -> bool {
    should_use_omaha4_impl(
        now_days,
        state,
        feature_enabled,
        legacy_fallback_interval_days,
    )
}

/// `kUpdateFeedURL` في `components/constants/brave_switches.h`
/// حرفيًا: switch تجاوز رابط تغذية Sparkle.
pub const UPDATE_FEED_URL_SWITCH: &str = "update-feed-url";

/// مقابل `GetUpdateChannel()` في `browser/mac/sparkle_glue.mm`
/// بفروعه نفسها: قناة `release` تصبح `stable`، وغير `x86_64`
/// تلحقه `-arm64`. `channel_name` يقابل `brave::GetChannelName()`
/// و`os_architecture` يقابل
/// `base::SysInfo::OperatingSystemArchitecture()` عند حد الربط.
pub fn get_update_channel(channel_name: &str, os_architecture: &str) -> String {
    let channel_name = if channel_name == "release" {
        "stable"
    } else {
        channel_name
    };
    if os_architecture == "x86_64" {
        channel_name.to_string()
    } else {
        format!("{channel_name}-arm64")
    }
}

/// مقابل `feedURLStringForUpdater` في
/// `browser/mac/sparkle_glue.mm` بترتيب فروعه نفسه: قيمة switch
/// `kUpdateFeedURL` إن وُجدت، وإلا صيغة appcast حرفيًا باسم
/// المنتج بحسب `BUILDFLAG(IS_BRAVE_ORIGIN_BRANDED)` وقناة
/// التحديث من [`get_update_channel`].
/// `update_feed_url_switch_value` يقابل وجود الـswitch وقيمته
/// `GetSwitchValueASCII(kUpdateFeedURL)` معًا.
pub fn sparkle_feed_url(
    update_feed_url_switch_value: Option<&str>,
    is_brave_origin_branded: bool,
    update_channel: &str,
) -> String {
    if let Some(value) = update_feed_url_switch_value {
        return value.to_string();
    }
    let product = if is_brave_origin_branded {
        "Brave-Origin"
    } else {
        "Brave-Browser"
    };
    format!("https://updates.bravesoftware.com/sparkle/{product}/{update_channel}/appcast.xml")
}

#[cfg(test)]
mod tests {
    use super::*;

    // انعكاس features_unittest.cc: نفس الحالات والبيانات والترتيب.
    // الـfixture الأصلي: ScopedFeatureList + state_ تُصفَّر في
    // TearDown؛ هنا كل اختبار يبدأ بحالة فارغة كما في الأصل.
    struct ShouldUseOmaha4Test {
        feature_enabled: bool,
        state: Option<bool>,
    }

    impl ShouldUseOmaha4Test {
        fn new() -> Self {
            Self {
                feature_enabled: BRAVE_USE_OMAHA4_ENABLED_BY_DEFAULT,
                state: None,
            }
        }

        // مقابل ShouldUseOmaha4(int on_day) في الـfixture:
        // base::Time() + base::Days(on_day).
        fn should_use_omaha4(&mut self, on_day: i64) -> bool {
            should_use_omaha4_for_testing(
                on_day,
                &mut self.state,
                self.feature_enabled,
                LEGACY_FALLBACK_INTERVAL_DAYS_DEFAULT,
            )
        }
    }

    #[test]
    fn returns_false_when_feature_disabled() {
        let mut test = ShouldUseOmaha4Test::new();
        test.feature_enabled = false;
        assert!(!test.should_use_omaha4(1));
    }

    #[test]
    fn returns_true_when_feature_enabled() {
        let mut test = ShouldUseOmaha4Test::new();
        test.feature_enabled = true;
        assert!(test.should_use_omaha4(1));
    }

    #[test]
    fn lets_legacy_impl_run_even_when_feature_enabled() {
        let mut test = ShouldUseOmaha4Test::new();
        test.feature_enabled = true;
        assert!(!test.should_use_omaha4(5));
    }

    #[test]
    fn stays_constant_when_feature_disabled() {
        let mut test = ShouldUseOmaha4Test::new();
        test.feature_enabled = false;
        for day in 1..10 {
            assert!(!test.should_use_omaha4(day));
        }
    }

    #[test]
    fn stays_constant_when_feature_enabled() {
        let mut test = ShouldUseOmaha4Test::new();
        test.feature_enabled = true;
        for day in 1..10 {
            assert!(test.should_use_omaha4(day));
        }
    }

    #[test]
    fn stays_constant_when_legacy_impl_runs() {
        let mut test = ShouldUseOmaha4Test::new();
        test.feature_enabled = true;
        // Trigger the `% 5 == 0` case on day 0. (تعليق الأصل)
        for day in 0..10 {
            assert!(!test.should_use_omaha4(day));
        }
    }

    // حالات من عندنا (لا أصل لها في الاختبار الأصلي):

    #[test]
    fn enable_omaha4_rule_from_buildflags() {
        assert!(enable_omaha4(true, true));
        assert!(!enable_omaha4(true, false));
        assert!(!enable_omaha4(false, true));
        assert!(!enable_omaha4(false, false));
    }

    // حالات أضافتها المراجعة R4 (لا أصل لها في الاختبار الأصلي):

    #[test]
    fn should_use_omaha4_global_state_stays_constant() {
        // g_use_omaha4 في الأصل: أول استدعاء يحسم ويثبت.
        // هذا الاختبار وحده يلمس الحالة العامة في هذه الحزمة.
        assert!(should_use_omaha4(
            1,
            true,
            LEGACY_FALLBACK_INTERVAL_DAYS_DEFAULT
        ));
        assert!(should_use_omaha4(
            5,
            false,
            LEGACY_FALLBACK_INTERVAL_DAYS_DEFAULT
        ));
    }

    #[test]
    fn sparkle_feed_url_and_channel_as_in_original() {
        assert_eq!(UPDATE_FEED_URL_SWITCH, "update-feed-url");
        assert_eq!(get_update_channel("release", "x86_64"), "stable");
        assert_eq!(get_update_channel("release", "arm64"), "stable-arm64");
        assert_eq!(get_update_channel("beta", "x86_64"), "beta");
        assert_eq!(get_update_channel("nightly", "arm64"), "nightly-arm64");
        assert_eq!(
            sparkle_feed_url(None, false, "stable"),
            "https://updates.bravesoftware.com/sparkle/Brave-Browser/stable/appcast.xml"
        );
        assert_eq!(
            sparkle_feed_url(None, true, "beta-arm64"),
            "https://updates.bravesoftware.com/sparkle/Brave-Origin/beta-arm64/appcast.xml"
        );
        assert_eq!(
            sparkle_feed_url(Some("https://example.invalid/feed.xml"), false, "stable"),
            "https://example.invalid/feed.xml"
        );
    }

    #[test]
    fn preset_state_returns_without_recomputing() {
        // بند 20: الحالة المحسومة ترجع كما هي بلا قسمة أصلًا،
        // كما state.value() في features.cc:45؛ حتى فترة صفر لا
        // تُلمس لأن الفرع لا يُدخل.
        let mut state = Some(true);
        assert!(should_use_omaha4_for_testing(1, &mut state, false, 0));
        assert_eq!(state, Some(true));
        let mut state = Some(false);
        assert!(!should_use_omaha4_for_testing(1, &mut state, true, 0));
        assert_eq!(state, Some(false));
    }

    #[test]
    #[should_panic]
    fn zero_fallback_interval_stops_immediately_like_original() {
        // الأصل يقسم على الفترة؛ صفر يوقف العملية فورًا، ولا
        // يُستبدل بافتراضي آمن (بند 19).
        let mut state = None;
        should_use_omaha4_for_testing(1, &mut state, true, 0);
    }
}
