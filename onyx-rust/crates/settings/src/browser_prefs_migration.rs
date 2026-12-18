// Copyright (c) 2023 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.
//
// ترجمة إلى Rust من brave-core (MPL 2.0)، commit
// `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)، لمنطق
// الترحيل الذي يختبره `browser/prefs/brave_browser_prefs_unittest.cc`
// (سبع حالات: أربع لشريط العلامات وثلاث لتدوير MRU). الاختبار
// الأصلي لا يختبر قائمة السماح في `incognito_allowlist` أصلًا؛
// يختبر `MigrateObsoleteProfilePrefs`، ومنها هذان الترحيلان
// اللذان تملكهما طبقة Brave:
// - شريط العلامات: `brave::MigrateBookmarkState` و
//   `brave::SetBookmarkStateForTesting` و`GetBookmarkBarState`
//   و`enum class BookmarkBarState` في
//   `browser/ui/bookmark/bookmark_helper.{h,cc}`، ويُستدعى الترحيل
//   من `chromium_src/chrome/browser/prefs/browser_prefs.cc`
//   (`MigrateObsoleteBraveProfilePrefsAfterChromium`، «Added 2026-09»،
//   غير Android فقط).
// - تدوير MRU: أول كتلة في `brave_tabs::MigrateBraveProfilePrefs`
//   في `browser/ui/tabs/brave_tab_prefs.cc` («Added 10/2026»)،
//   وتُستدعى من الملف نفسه أعلاه («Added 2024-01»، غير Android).
// أسماء الـprefs وافتراضياتها من اللقطة نفسها:
// - `kAlwaysShowBookmarkBarOnNTP` =
//   `brave.always_show_bookmark_bar_on_ntp`
//   (`chromium_src/components/bookmarks/common/bookmark_pref_names.h`)،
//   مسجل افتراضيًا `true` لغير Android في
//   `browser/brave_profile_prefs.cc` («Added 2026-07»).
// - `kMRUCyclingEnabled` = `brave.mru_cycling_enabled`
//   (`components/constants/pref_names.h`، معلَّم Deprecated)،
//   مسجل افتراضيًا `false` في `browser/brave_profile_prefs.cc`.
// - `prefs::kCtrlTabMru` ثابت Chromium upstream؛ قيمته الحرفية
//   `browser.ctrl_tab_mru` من استعمالها في اللقطة:
//   `pref-key` في `browser/resources/settings/brave_content_page/content.html`
//   وتعليق `chromium_src/chrome/browser/resources/settings/appearance_page/appearance_page.html.ts.lit_mangler.ts`.
// - `bookmarks::prefs::kShowBookmarkBar` و
//   `bookmarks::prefs::kBookmarkBarVisibilityState` و
//   `bookmarks::BookmarkBarVisibilityState` ثوابت وأنواع Chromium
//   upstream (`components/bookmarks/common/`) غير موجودة قيمها
//   الحرفية ولا أعداد الـenum في لقطة brave-core؛ لذلك تُمثَّل
//   رمزيًا هنا ولا تُخترع لها أسماء أو أرقام، وتحويلها عند حد
//   الربط بالمحرك (SPEC-AR.md بند 14).
//
// حد الربط (موثق لا مخترع): الأصل يقرأ ويكتب عبر `PrefService`
// بتاع Chromium (`FindPreference`/`IsDefaultValue`/`GetBoolean`/
// `SetBoolean`/`SetInteger`/`ClearPref`). هنا المدخلات حالة الـprefs
// المقروءة والمخرجات خطة كتابة بترتيب الأصل وشروطه؛ تنفيذ الخطة
// على الخدمة نفسها عمل طبقة الربط لاحقًا، لا هذه الوحدة.
//
// فروق مفروضة بالتمثيل (موثقة لا مخفية):
// - حالة الـpref المهجور في ترحيل شريط العلامات ثلاثية
//   ([`DeprecatedBookmarkPref`]): غائب/افتراضي/مضبوط صراحة،
//   لأن حارس الأصل `pref && pref->IsDefaultValue()` يجعل
//   الغياب يمر إلى قراءة `GetBoolean` على pref غير مسجل، وهو
//   انهيار `CHECK` في Chromium؛ يُعاد إنتاجه هنا `panic!`
//   (عيب-19) بدل دمجه مع الافتراضي في لا-عمل. في ترحيل MRU
//   ينهار الغياب والافتراضي إلى نفس اللاعمل في الأصل
//   (`pref && !pref->IsDefaultValue()`) فـ`Option<bool>` هناك
//   دقيق تمامًا.
// - صفر تخصيص ذاكرة: كل القرارات `const fn` فوق `bool`/`Option`
//   على الـstack.

/// مقابل `bookmarks::prefs::kAlwaysShowBookmarkBarOnNTP`
/// (`chromium_src/components/bookmarks/common/bookmark_pref_names.h`)؛
/// افتراضيه `true` لغير Android (`browser/brave_profile_prefs.cc`).
pub const ALWAYS_SHOW_BOOKMARK_BAR_ON_NTP: &str = "brave.always_show_bookmark_bar_on_ntp";

/// مقابل `kMRUCyclingEnabled` (`components/constants/pref_names.h`)؛
/// مهجور، رُحِّل إلى [`CTRL_TAB_MRU`]، وافتراضيه `false`
/// (`browser/brave_profile_prefs.cc`).
pub const MRU_CYCLING_ENABLED: &str = "brave.mru_cycling_enabled";

/// مقابل `prefs::kCtrlTabMru` (ثابت Chromium upstream؛ القيمة من
/// `pref-key` في `browser/resources/settings/brave_content_page/content.html`).
pub const CTRL_TAB_MRU: &str = "browser.ctrl_tab_mru";

/// مقابل `brave::BookmarkBarState` (`browser/ui/bookmark/bookmark_helper.h`)
/// بترتيب إعلانه في الأصل. مهجور: حلّ محله
/// [`BookmarkBarVisibilityState`] بتاع Chromium.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum BookmarkBarState {
    /// مقابل `kAlways` (الافتراضي تاريخيًا كما يقول تعليق الأصل).
    Always = 0,
    /// مقابل `kNever`.
    Never = 1,
    /// مقابل `kNtp`: يظهر على صفحة التبويب الجديد فقط.
    Ntp = 2,
}

/// حالة pref ‏`kAlwaysShowBookmarkBarOnNTP` المهجور كما يقرأها
/// حارس `MigrateBookmarkState` في الأصل (عيب-19).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeprecatedBookmarkPref {
    /// `FindPreference` رجع غائبًا: الأصل يمر من الحارس إلى
    /// `GetBoolean` على pref غير مسجل فينهار `CHECK`.
    Absent,
    /// موجود وعند افتراضيه (`IsDefaultValue`): لا ترحيل.
    Default,
    /// مضبوط صراحة بهذه القيمة (حتى لو ساوت الافتراضي): يُرحَّل.
    Explicit(bool),
}

/// مقابل `bookmarks::BookmarkBarVisibilityState` بتاع Chromium
/// upstream، رمزيًا فقط: أعداده الصحيحة ليست في لقطة brave-core
/// فلا تُدّعى هنا؛ حد الربط يحوّل الرمز إلى عدد upstream.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BookmarkBarVisibilityState {
    /// مقابل `kAlwaysHide`.
    AlwaysHide,
    /// مقابل `kOnlyShowOnNtp` (افتراضي upstream كما يثبته
    /// الاختبار الأصلي في حالة «لم يُلمس»).
    OnlyShowOnNtp,
    /// مقابل `kAlwaysShow`.
    AlwaysShow,
}

/// مقابل `GetBookmarkBarState` في `bookmark_helper.cc`:
/// `kShowBookmarkBar` له الأولوية، ثم `kAlwaysShowBookmarkBarOnNTP`،
/// وإلا لا يظهر أبدًا.
pub const fn bookmark_bar_state(
    show_bookmark_bar: bool,
    always_show_bookmark_bar_on_ntp: bool,
) -> BookmarkBarState {
    if show_bookmark_bar {
        return BookmarkBarState::Always;
    }
    if always_show_bookmark_bar_on_ntp {
        return BookmarkBarState::Ntp;
    }
    BookmarkBarState::Never
}

/// كتابتا `brave::SetBookmarkStateForTesting`: قيمتا
/// `kShowBookmarkBar` و`kAlwaysShowBookmarkBarOnNTP` لكل حالة،
/// كما يضبطهما الأصل حرفيًا.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BookmarkStateWrites {
    /// قيمة `bookmarks::prefs::kShowBookmarkBar` (upstream، رمزي).
    pub show_bookmark_bar: bool,
    /// قيمة [`ALWAYS_SHOW_BOOKMARK_BAR_ON_NTP`].
    pub always_show_bookmark_bar_on_ntp: bool,
}

/// مقابل `brave::SetBookmarkStateForTesting` في `bookmark_helper.cc`.
pub const fn set_bookmark_state_for_testing(state: BookmarkBarState) -> BookmarkStateWrites {
    match state {
        BookmarkBarState::Always => BookmarkStateWrites {
            show_bookmark_bar: true,
            always_show_bookmark_bar_on_ntp: false,
        },
        BookmarkBarState::Ntp => BookmarkStateWrites {
            show_bookmark_bar: false,
            always_show_bookmark_bar_on_ntp: true,
        },
        BookmarkBarState::Never => BookmarkStateWrites {
            show_bookmark_bar: false,
            always_show_bookmark_bar_on_ntp: false,
        },
    }
}

/// خطة كتابة `brave::MigrateBookmarkState` بترتيب الأصل:
/// كتابة حالة الرؤية الجديدة أولًا، ثم مسح الـpref المهجور.
/// `kShowBookmarkBar` لا يُمس أبدًا (upstream ويبقى متزامنًا مع
/// حالة الرؤية كما يقول تعليق الأصل) فلا حقل له في الخطة.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BookmarkMigrationPlan {
    /// قيمة `bookmarks::prefs::kBookmarkBarVisibilityState`
    /// (upstream، رمزي) إن كُتبت؛ `None` يعني لا ترحيل أصلًا.
    pub set_visibility_state: Option<BookmarkBarVisibilityState>,
    /// مسح [`ALWAYS_SHOW_BOOKMARK_BAR_ON_NTP`] بـ`ClearPref`.
    pub clear_always_show_bookmark_bar_on_ntp: bool,
}

impl BookmarkMigrationPlan {
    /// لا كتابة ولا مسح: حالة «لم يُلمس الـpref المهجور».
    pub const NO_OP: Self = Self {
        set_visibility_state: None,
        clear_always_show_bookmark_bar_on_ntp: false,
    };
}

/// مقابل `brave::MigrateBookmarkState` في `bookmark_helper.cc`.
///
/// [`DeprecatedBookmarkPref::Default`] يعني لا ترحيل وتبقى حالة
/// رؤية upstream عند افتراضيها؛ و`Explicit(value)` تُشتق منه
/// الحالة المهجورة من القيمتين معًا وتُكتب مقابلتها في upstream
/// ثم يُمسح المهجور. لاحظ أن `Explicit(true)` تساوي الافتراضي
/// عدديًا لكنها ليست افتراضية الحالة، فتُرحَّل — كما في الأصل
/// بالضبط، لأن الحارس على الحالة لا على القيمة.
/// `Absent` ينهار كما ينهار الأصل عند `GetBoolean` على pref غير
/// مسجل (عيب-19)؛ والـpref مسجل دائمًا في المسار الحقيقي.
pub const fn migrate_bookmark_state(
    show_bookmark_bar: bool,
    always_show_bookmark_bar_on_ntp: DeprecatedBookmarkPref,
) -> BookmarkMigrationPlan {
    let always_on_ntp = match always_show_bookmark_bar_on_ntp {
        DeprecatedBookmarkPref::Default => return BookmarkMigrationPlan::NO_OP,
        DeprecatedBookmarkPref::Explicit(value) => value,
        DeprecatedBookmarkPref::Absent => {
            panic!(
                "GetBoolean on unregistered pref kAlwaysShowBookmarkBarOnNTP (CHECK in original)"
            )
        }
    };
    let visibility = match bookmark_bar_state(show_bookmark_bar, always_on_ntp) {
        BookmarkBarState::Always => BookmarkBarVisibilityState::AlwaysShow,
        BookmarkBarState::Ntp => BookmarkBarVisibilityState::OnlyShowOnNtp,
        BookmarkBarState::Never => BookmarkBarVisibilityState::AlwaysHide,
    };
    BookmarkMigrationPlan {
        set_visibility_state: Some(visibility),
        clear_always_show_bookmark_bar_on_ntp: true,
    }
}

/// خطة كتابة كتلة MRU في `brave_tabs::MigrateBraveProfilePrefs`
/// بترتيب الأصل: كتابة [`CTRL_TAB_MRU`] أولًا، ثم مسح
/// [`MRU_CYCLING_ENABLED`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MruMigrationPlan {
    /// قيمة [`CTRL_TAB_MRU`] إن كُتبت؛ `None` يعني لا ترحيل.
    pub set_ctrl_tab_mru: Option<bool>,
    /// مسح [`MRU_CYCLING_ENABLED`] بـ`ClearPref`.
    pub clear_mru_cycling_enabled: bool,
}

impl MruMigrationPlan {
    /// لا كتابة ولا مسح: الـpref المهجور غائب أو عند افتراضيه.
    pub const NO_OP: Self = Self {
        set_ctrl_tab_mru: None,
        clear_mru_cycling_enabled: false,
    };
}

/// مقابل كتلة MRU في `brave_tabs::MigrateBraveProfilePrefs`
/// (`browser/ui/tabs/brave_tab_prefs.cc`).
///
/// `mru_cycling_enabled` هو `None` إن كان الـpref المهجور غائبًا
/// أو عند افتراضيه فلا يُلمس [`CTRL_TAB_MRU`] ويبقى عند افتراضيه؛
/// و`Some(value)` إن ضُبط صراحة — حتى `Some(false)` — فيُنسخ
/// كما هو فوق قيمة upstream أيًا كانت ثم يُمسح المهجور.
pub const fn migrate_mru_cycling(mru_cycling_enabled: Option<bool>) -> MruMigrationPlan {
    match mru_cycling_enabled {
        None => MruMigrationPlan::NO_OP,
        Some(value) => MruMigrationPlan {
            set_ctrl_tab_mru: Some(value),
            clear_mru_cycling_enabled: true,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // الحالات السبع التالية تعكس
    // `browser/prefs/brave_browser_prefs_unittest.cc` حالة بحالة
    // وبنفس أسمائها؛ ما يقرأه الاختبار الأصلي من `PrefService`
    // بعد الترحيل يُمثَّل هنا بتطبيق خطة الكتابة على الحالة
    // الابتدائية التي يجهزها الاختبار نفسه.

    #[test]
    fn bookmark_bar_state_untouched_keeps_upstream_default() {
        // الأصل: المهجور عند افتراضيه، فبعد الترحيل تبقى حالة
        // الرؤية عند افتراضي upstream (`kOnlyShowOnNtp`) ويبقى
        // المهجور عند افتراضيه (لا مسح لأنه لم يُكتب أصلًا).
        let plan = migrate_bookmark_state(false, DeprecatedBookmarkPref::Default);
        assert_eq!(plan, BookmarkMigrationPlan::NO_OP);
        // تطبيق الخطة على افتراضي upstream يبقيه كما هو.
        let visibility_after = plan
            .set_visibility_state
            .unwrap_or(BookmarkBarVisibilityState::OnlyShowOnNtp);
        assert_eq!(visibility_after, BookmarkBarVisibilityState::OnlyShowOnNtp);
    }

    #[test]
    fn bookmark_bar_state_always_migrates() {
        // الأصل: `SetBookmarkStateForTesting(kAlways)` ثم ترحيل
        // يعطي `kAlwaysShow`، ويبقى `kShowBookmarkBar` مضبوطًا
        // (لا يُمس)، ويُمسح المهجور فيعود لافتراضيه.
        let writes = set_bookmark_state_for_testing(BookmarkBarState::Always);
        assert!(writes.show_bookmark_bar);
        assert!(!writes.always_show_bookmark_bar_on_ntp);
        let plan = migrate_bookmark_state(
            writes.show_bookmark_bar,
            DeprecatedBookmarkPref::Explicit(writes.always_show_bookmark_bar_on_ntp),
        );
        assert_eq!(
            plan.set_visibility_state,
            Some(BookmarkBarVisibilityState::AlwaysShow)
        );
        assert!(plan.clear_always_show_bookmark_bar_on_ntp);
    }

    #[test]
    fn bookmark_bar_state_ntp_migrates() {
        // الأصل: `kNtp` يعطي `kOnlyShowOnNtp` و`kShowBookmarkBar`
        // غير مضبوط، ويُمسح المهجور. لاحظ أن قيمة المهجور هنا
        // `true` تساوي افتراضيه لكنها مضبوطة صراحة فتُرحَّل.
        let writes = set_bookmark_state_for_testing(BookmarkBarState::Ntp);
        assert!(!writes.show_bookmark_bar);
        assert!(writes.always_show_bookmark_bar_on_ntp);
        let plan = migrate_bookmark_state(
            writes.show_bookmark_bar,
            DeprecatedBookmarkPref::Explicit(writes.always_show_bookmark_bar_on_ntp),
        );
        assert_eq!(
            plan.set_visibility_state,
            Some(BookmarkBarVisibilityState::OnlyShowOnNtp)
        );
        assert!(plan.clear_always_show_bookmark_bar_on_ntp);
    }

    #[test]
    fn bookmark_bar_state_never_migrates() {
        // الأصل: `kNever` يعطي `kAlwaysHide` و`kShowBookmarkBar`
        // غير مضبوط، ويُمسح المهجور.
        let writes = set_bookmark_state_for_testing(BookmarkBarState::Never);
        assert!(!writes.show_bookmark_bar);
        assert!(!writes.always_show_bookmark_bar_on_ntp);
        let plan = migrate_bookmark_state(
            writes.show_bookmark_bar,
            DeprecatedBookmarkPref::Explicit(writes.always_show_bookmark_bar_on_ntp),
        );
        assert_eq!(
            plan.set_visibility_state,
            Some(BookmarkBarVisibilityState::AlwaysHide)
        );
        assert!(plan.clear_always_show_bookmark_bar_on_ntp);
    }

    #[test]
    fn mru_cycling_untouched_keeps_upstream_default() {
        // الأصل: المهجور عند افتراضيه، فتبقى `kCtrlTabMru` عند
        // افتراضيها (`false` وغير مضبوطة) ويبقى المهجور افتراضيًا.
        let plan = migrate_mru_cycling(None);
        assert_eq!(plan, MruMigrationPlan::NO_OP);
        let ctrl_tab_mru_after = plan.set_ctrl_tab_mru.unwrap_or(false);
        assert!(!ctrl_tab_mru_after);
    }

    #[test]
    fn mru_cycling_enabled_migrates() {
        // الأصل: مهجور مضبوط `true` ينتقل إلى upstream ويُمسح.
        let plan = migrate_mru_cycling(Some(true));
        assert_eq!(plan.set_ctrl_tab_mru, Some(true));
        assert!(plan.clear_mru_cycling_enabled);
    }

    #[test]
    fn mru_cycling_disabled_migrates() {
        // الأصل: upstream مضبوطة `true` سلفًا والمهجور مضبوط
        // `false` صراحة، فيكتب الترحيل `false` فوقها ولا يتركها
        // مضبوطة، ثم يمسح المهجور.
        let plan = migrate_mru_cycling(Some(false));
        assert_eq!(plan.set_ctrl_tab_mru, Some(false));
        assert!(plan.clear_mru_cycling_enabled);
        // تطبيق الخطة فوق قيمة upstream السابقة يعطي `false`.
        let ctrl_tab_mru_after = plan.set_ctrl_tab_mru.unwrap_or(true);
        assert!(!ctrl_tab_mru_after);
    }

    // حدود إضافية من السلوك المقروء في الأصل، ليست في الاختبار
    // الأصلي ومُصرَّح بذلك:

    #[test]
    fn show_bookmark_bar_has_priority_over_ntp_flag() {
        // `GetBookmarkBarState`: الأولوية لـ`kShowBookmarkBar`
        // حتى لو كان علم NTP مضبوطًا معه.
        assert_eq!(bookmark_bar_state(true, true), BookmarkBarState::Always);
        assert_eq!(bookmark_bar_state(true, false), BookmarkBarState::Always);
        assert_eq!(bookmark_bar_state(false, true), BookmarkBarState::Ntp);
        assert_eq!(bookmark_bar_state(false, false), BookmarkBarState::Never);
        // ومنه: ترحيل بقيمتين مضبوطتين معًا يعطي `kAlwaysShow`.
        let plan = migrate_bookmark_state(true, DeprecatedBookmarkPref::Explicit(true));
        assert_eq!(
            plan.set_visibility_state,
            Some(BookmarkBarVisibilityState::AlwaysShow)
        );
    }

    #[test]
    fn untouched_bookmark_migration_ignores_show_bookmark_bar() {
        // الحارس على حالة المهجور وحده: مهجور افتراضي يعني لا
        // ترحيل مهما كانت قيمة `kShowBookmarkBar`.
        assert_eq!(
            migrate_bookmark_state(true, DeprecatedBookmarkPref::Default),
            BookmarkMigrationPlan::NO_OP
        );
    }

    #[test]
    fn pref_names_are_literal() {
        assert_eq!(
            ALWAYS_SHOW_BOOKMARK_BAR_ON_NTP,
            "brave.always_show_bookmark_bar_on_ntp"
        );
        assert_eq!(MRU_CYCLING_ENABLED, "brave.mru_cycling_enabled");
        assert_eq!(CTRL_TAB_MRU, "browser.ctrl_tab_mru");
    }

    #[test]
    fn migration_decisions_are_const() {
        const BOOKMARK: BookmarkMigrationPlan =
            migrate_bookmark_state(false, DeprecatedBookmarkPref::Explicit(true));
        const MRU: MruMigrationPlan = migrate_mru_cycling(Some(false));
        assert_eq!(
            BOOKMARK.set_visibility_state,
            Some(BookmarkBarVisibilityState::OnlyShowOnNtp)
        );
        assert_eq!(MRU.set_ctrl_tab_mru, Some(false));
    }

    #[test]
    #[should_panic(expected = "unregistered pref")]
    fn absent_bookmark_pref_crashes_like_original() {
        // عيب-19: الغياب ليس افتراضيًا؛ الأصل ينهار CHECK.
        let _ = migrate_bookmark_state(false, DeprecatedBookmarkPref::Absent);
    }

    #[test]
    fn bookmark_bar_state_values_match_original_enum() {
        assert_eq!(BookmarkBarState::Always as i32, 0);
        assert_eq!(BookmarkBarState::Never as i32, 1);
        assert_eq!(BookmarkBarState::Ntp as i32, 2);
    }
}
