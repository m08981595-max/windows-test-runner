// Copyright (c) 2023 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.
//
// ترجمة إلى Rust من brave-core (MPL 2.0)، commit
// `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1):
// - `browser/prefs/brave_pref_service_incognito_allowlist.h`
// - `browser/prefs/brave_pref_service_incognito_allowlist.cc`
//   (`brave::GetBravePersistentPrefNames`)
// وقيم أسماء الـprefs حرفيًا من تعريفاتها في اللقطة نفسها:
// - `components/constants/pref_names.h`
//   (`kBraveAutofillPrivateWindows`، `kShowScreenshotButton`،
//   `kTabMuteIndicatorNotClickable`)
// - `components/brave_wallet/browser/pref_names.h`
//   (`brave_wallet::kShowWalletIconOnToolbar`)
// - `chromium_src/chrome/common/pref_names.h` (ثوابت `prefs::kVerticalTabs*`
//   و`prefs::kBraveVerticalTabsEnabled` التي تعرّفها طبقة Brave فوق
//   `chrome/common/pref_names.h`)
// - `browser/ui/tabs/brave_tab_prefs.h` (ثوابت `brave_tabs::k*`)
// - `components/ai_chat/core/common/pref_names.h`
//   (`ai_chat::prefs::kLastAcceptedDisclaimer`،
//   `ai_chat::prefs::kBraveChatAutocompleteProviderEnabled`)
// - `browser/ui/bookmark/brave_bookmark_prefs.h`
//   (`brave::bookmarks::prefs::kShowAllBookmarksButton`)
// - `prefs::kSidePanelHorizontalAlignment` ثابت Chromium upstream
//   (`chrome/common/pref_names.h` غير موجود في لقطة brave-core)؛
//   قيمته الحرفية `side_panel.is_right_aligned` مأخوذة من استعمالها
//   في اللقطة نفسها: `pref-key` في
//   `browser/resources/settings/brave_appearance_page/sidebar.html`
//   (راديو محاذاة الشريط الجانبي يمين/يسار، وهو نفس الـpref الذي
//   يقلبه `browser/ui/browser_commands.cc` عبر الثابت).
//
// حد الربط (موثق لا مخترع): المستهلك الأصلي هو
// `prefs::GetIncognitoPersistentPrefsAllowlist()` في Chromium، عبر
// `chromium_src/chrome/browser/prefs/pref_service_incognito_allowlist.cc`
// و`patches/chrome-browser-prefs-pref_service_incognito_allowlist.cc.patch`:
// يبني `std::vector<const char*>` من قائمة Chromium
// `kPersistentPrefNames` ثم يُلحق أسماء هذه القائمة بترتيبها.
// قائمة Chromium نفسها وخدمة `PrefService` طبقة محرك تبقى كما هي
// (SPEC-AR.md بند 14)؛ المترجم هنا هو قائمة Brave وحدها وطبقة
// القرار النقية فوقها (عضوية/ترتيب/عدد)، لا الخدمة.
//
// فروق مفروضة بالتمثيل (موثقة لا مخفية):
// - الأصل يختار العضوية وقت البناء بـ`BUILDFLAG(IS_ANDROID)` و
//   `BUILDFLAG(ENABLE_BRAVE_WALLET)` و`BUILDFLAG(ENABLE_AI_CHAT)`
//   (والأخيران افتراضيًا `!is_brave_origin_branded` في
//   `components/brave_wallet/common/buildflags/buildflags.gni` و
//   `components/ai_chat/core/common/buildflags/buildflags.gni`).
//   هنا مربوطة بأعلام ترجمة ONYX RUST الفعلية (عيب-15):
//   `IS_ANDROID` يقابله `cfg!(target_os = "android")`، والعلمين
//   الآخران Cargo features (`enable-brave-wallet` و
//   `enable-ai-chat`، مفعّلان افتراضيًا في `Cargo.toml`).
//   [`get_brave_persistent_pref_names`] يرجع قائمة البناء الحالي
//   أيًا كان، كما يرجع الأصل `base::span` فوق مصفوفة
//   `static constexpr`. والمنظر العام [`PersistentPrefConfig`]
//   باقٍ لاختبار التركيبات الأخرى فقط، لا واجهة البناء.
// - صفر تخصيص ذاكرة: كل الأسماء `&'static str`، والتركيبات غير
//   القياسية تُقرأ بمؤشر فوق مقاطع ثابتة ([`PersistentPrefNames::get`])
//   بلا بناء `Vec`؛ الأصل نفسه لا يخصص هنا، والتخصيص الوحيد في
//   المسار الأصلي هو `std::vector` عند المستهلك في Chromium.

/// مقابل `kBraveAutofillPrivateWindows`
/// (`components/constants/pref_names.h`).
pub const BRAVE_AUTOFILL_PRIVATE_WINDOWS: &str = "brave.autofill_private_windows";
/// مقابل `brave_wallet::kShowWalletIconOnToolbar`
/// (`components/brave_wallet/browser/pref_names.h`).
pub const SHOW_WALLET_ICON_ON_TOOLBAR: &str = "brave.wallet.show_wallet_icon_on_toolbar";
/// مقابل `kShowScreenshotButton` (`components/constants/pref_names.h`).
pub const SHOW_SCREENSHOT_BUTTON: &str = "brave.show_screenshot_button";
/// مقابل `prefs::kSidePanelHorizontalAlignment` (ثابت Chromium
/// upstream؛ القيمة من `pref-key` في
/// `browser/resources/settings/brave_appearance_page/sidebar.html`).
pub const SIDE_PANEL_HORIZONTAL_ALIGNMENT: &str = "side_panel.is_right_aligned";
/// مقابل `kTabMuteIndicatorNotClickable`
/// (`components/constants/pref_names.h`).
pub const TAB_MUTE_INDICATOR_NOT_CLICKABLE: &str = "brave.tabs.mute_indicator_not_clickable";
/// مقابل `prefs::kVerticalTabsExpandedWidth`
/// (`chromium_src/chrome/common/pref_names.h`).
pub const VERTICAL_TABS_EXPANDED_WIDTH: &str = "brave.tabs.vertical_tabs_expanded_width";
/// مقابل `prefs::kBraveVerticalTabsEnabled`
/// (`chromium_src/chrome/common/pref_names.h`).
pub const BRAVE_VERTICAL_TABS_ENABLED: &str = "brave.tabs.vertical_tabs_enabled";
/// مقابل `prefs::kVerticalTabsCollapsed`
/// (`chromium_src/chrome/common/pref_names.h`).
pub const VERTICAL_TABS_COLLAPSED: &str = "brave.tabs.vertical_tabs_collapsed";
/// مقابل `prefs::kVerticalTabsFloatingEnabled`
/// (`chromium_src/chrome/common/pref_names.h`).
pub const VERTICAL_TABS_FLOATING_ENABLED: &str = "brave.tabs.vertical_tabs_floating_enabled";
/// مقابل `prefs::kVerticalTabsShowToggleButton`
/// (`chromium_src/chrome/common/pref_names.h`).
pub const VERTICAL_TABS_SHOW_TOGGLE_BUTTON: &str = "brave.tabs.vertical_tabs_show_toggle_button";
/// مقابل `prefs::kVerticalTabsShowTitleOnWindow`
/// (`chromium_src/chrome/common/pref_names.h`).
pub const VERTICAL_TABS_SHOW_TITLE_ON_WINDOW: &str =
    "brave.tabs.vertical_tabs_show_title_on_window";
/// مقابل `prefs::kVerticalTabsOnRight`
/// (`chromium_src/chrome/common/pref_names.h`).
pub const VERTICAL_TABS_ON_RIGHT: &str = "brave.tabs.vertical_tabs_on_right";
/// مقابل `prefs::kVerticalTabsShowScrollbar`
/// (`chromium_src/chrome/common/pref_names.h`).
pub const VERTICAL_TABS_SHOW_SCROLLBAR: &str = "brave.tabs.vertical_tabs_show_scrollbar";
/// مقابل `brave_tabs::kSharedPinnedTab`
/// (`browser/ui/tabs/brave_tab_prefs.h`).
pub const SHARED_PINNED_TAB: &str = "brave.tabs.shared_pinned_tab";
/// مقابل `brave_tabs::kTreeTabsEnabled`
/// (`browser/ui/tabs/brave_tab_prefs.h`).
pub const TREE_TABS_ENABLED: &str = "brave.tabs.tree_tabs_enabled";
/// مقابل `brave_tabs::kAlwaysHideTabCloseButton`
/// (`browser/ui/tabs/brave_tab_prefs.h`).
pub const ALWAYS_HIDE_TAB_CLOSE_BUTTON: &str = "brave.tabs.always_hide_tab_close_button";
/// مقابل `brave_tabs::kMiddleClickCloseTabEnabled`
/// (`browser/ui/tabs/brave_tab_prefs.h`).
pub const MIDDLE_CLICK_CLOSE_TAB_ENABLED: &str = "brave.tabs.middle_click_close_tab_enabled";
/// مقابل `brave_tabs::kTabMinWidthMode`
/// (`browser/ui/tabs/brave_tab_prefs.h`).
pub const TAB_MIN_WIDTH_MODE: &str = "brave.tabs.min_width_mode";
/// مقابل `brave_tabs::kScrollableHorizontalTabStrip`
/// (`browser/ui/tabs/brave_tab_prefs.h`).
pub const SCROLLABLE_HORIZONTAL_TAB_STRIP: &str = "brave.tabs.scrollable_horizontal_tab_strip";
/// مقابل `brave_tabs::kShowHorizontalTabScrollButtons`
/// (`browser/ui/tabs/brave_tab_prefs.h`).
pub const SHOW_HORIZONTAL_TAB_SCROLL_BUTTONS: &str =
    "brave.tabs.show_horizontal_tab_scroll_buttons";
/// مقابل `ai_chat::prefs::kLastAcceptedDisclaimer`
/// (`components/ai_chat/core/common/pref_names.h`).
pub const AI_CHAT_LAST_ACCEPTED_DISCLAIMER: &str = "brave.ai_chat.last_accepted_disclaimer";
/// مقابل `ai_chat::prefs::kBraveChatAutocompleteProviderEnabled`
/// (`components/ai_chat/core/common/pref_names.h`).
pub const AI_CHAT_AUTOCOMPLETE_PROVIDER_ENABLED: &str =
    "brave.ai_chat.autocomplete_provider_enabled";
/// مقابل `brave::bookmarks::prefs::kShowAllBookmarksButton`
/// (`browser/ui/bookmark/brave_bookmark_prefs.h`).
pub const SHOW_ALL_BOOKMARKS_BUTTON: &str = "brave.bookmarks.show_all_bookmarks_button";

// مقاطع القائمة بترتيب `kAllowlist` في الأصل حرفيًا؛ الشروط بين
// قوسين هي `BUILDFLAG` الأصلية المقابلة لكل مقطع.

/// أول القائمة دائمًا، بلا شرط.
const ALWAYS_FIRST: &[&str] = &[BRAVE_AUTOFILL_PRIVATE_WINDOWS];

/// `!IS_ANDROID && ENABLE_BRAVE_WALLET`.
const DESKTOP_WALLET: &[&str] = &[SHOW_WALLET_ICON_ON_TOOLBAR];

/// بقية كتلة `!IS_ANDROID` بعد عنصر Wallet المشروط.
const DESKTOP: &[&str] = &[
    SHOW_SCREENSHOT_BUTTON,
    SIDE_PANEL_HORIZONTAL_ALIGNMENT,
    TAB_MUTE_INDICATOR_NOT_CLICKABLE,
    VERTICAL_TABS_EXPANDED_WIDTH,
    BRAVE_VERTICAL_TABS_ENABLED,
    VERTICAL_TABS_COLLAPSED,
    VERTICAL_TABS_FLOATING_ENABLED,
    VERTICAL_TABS_SHOW_TOGGLE_BUTTON,
    VERTICAL_TABS_SHOW_TITLE_ON_WINDOW,
    VERTICAL_TABS_ON_RIGHT,
    VERTICAL_TABS_SHOW_SCROLLBAR,
    SHARED_PINNED_TAB,
    TREE_TABS_ENABLED,
    ALWAYS_HIDE_TAB_CLOSE_BUTTON,
    MIDDLE_CLICK_CLOSE_TAB_ENABLED,
    TAB_MIN_WIDTH_MODE,
    SCROLLABLE_HORIZONTAL_TAB_STRIP,
    SHOW_HORIZONTAL_TAB_SCROLL_BUTTONS,
];

/// `ENABLE_AI_CHAT` (بلا شرط منصة في الأصل).
const AI_CHAT: &[&str] = &[
    AI_CHAT_LAST_ACCEPTED_DISCLAIMER,
    AI_CHAT_AUTOCOMPLETE_PROVIDER_ENABLED,
];

/// آخر القائمة دائمًا، بلا شرط.
const ALWAYS_LAST: &[&str] = &[SHOW_ALL_BOOKMARKS_BUTTON];

/// قائمة البناء القياسي (سطح مكتب، Wallet وAI Chat مفعّلان)
/// بترتيب الأصل: 23 اسمًا. للاختبار والمقارنة؛ قائمة البناء
/// الحالي هي [`BRAVE_PERSISTENT_PREF_NAMES`].
pub const STANDARD_DESKTOP_PREF_NAMES: &[&str] = &[
    BRAVE_AUTOFILL_PRIVATE_WINDOWS,
    SHOW_WALLET_ICON_ON_TOOLBAR,
    SHOW_SCREENSHOT_BUTTON,
    SIDE_PANEL_HORIZONTAL_ALIGNMENT,
    TAB_MUTE_INDICATOR_NOT_CLICKABLE,
    VERTICAL_TABS_EXPANDED_WIDTH,
    BRAVE_VERTICAL_TABS_ENABLED,
    VERTICAL_TABS_COLLAPSED,
    VERTICAL_TABS_FLOATING_ENABLED,
    VERTICAL_TABS_SHOW_TOGGLE_BUTTON,
    VERTICAL_TABS_SHOW_TITLE_ON_WINDOW,
    VERTICAL_TABS_ON_RIGHT,
    VERTICAL_TABS_SHOW_SCROLLBAR,
    SHARED_PINNED_TAB,
    TREE_TABS_ENABLED,
    ALWAYS_HIDE_TAB_CLOSE_BUTTON,
    MIDDLE_CLICK_CLOSE_TAB_ENABLED,
    TAB_MIN_WIDTH_MODE,
    SCROLLABLE_HORIZONTAL_TAB_STRIP,
    SHOW_HORIZONTAL_TAB_SCROLL_BUTTONS,
    AI_CHAT_LAST_ACCEPTED_DISCLAIMER,
    AI_CHAT_AUTOCOMPLETE_PROVIDER_ENABLED,
    SHOW_ALL_BOOKMARKS_BUTTON,
];

// قوائم التركيبات الأخرى، كلها بترتيب الأصل (الحذف فقط).
const DESKTOP_NO_WALLET: &[&str] = &[
    BRAVE_AUTOFILL_PRIVATE_WINDOWS,
    SHOW_SCREENSHOT_BUTTON,
    SIDE_PANEL_HORIZONTAL_ALIGNMENT,
    TAB_MUTE_INDICATOR_NOT_CLICKABLE,
    VERTICAL_TABS_EXPANDED_WIDTH,
    BRAVE_VERTICAL_TABS_ENABLED,
    VERTICAL_TABS_COLLAPSED,
    VERTICAL_TABS_FLOATING_ENABLED,
    VERTICAL_TABS_SHOW_TOGGLE_BUTTON,
    VERTICAL_TABS_SHOW_TITLE_ON_WINDOW,
    VERTICAL_TABS_ON_RIGHT,
    VERTICAL_TABS_SHOW_SCROLLBAR,
    SHARED_PINNED_TAB,
    TREE_TABS_ENABLED,
    ALWAYS_HIDE_TAB_CLOSE_BUTTON,
    MIDDLE_CLICK_CLOSE_TAB_ENABLED,
    TAB_MIN_WIDTH_MODE,
    SCROLLABLE_HORIZONTAL_TAB_STRIP,
    SHOW_HORIZONTAL_TAB_SCROLL_BUTTONS,
    AI_CHAT_LAST_ACCEPTED_DISCLAIMER,
    AI_CHAT_AUTOCOMPLETE_PROVIDER_ENABLED,
    SHOW_ALL_BOOKMARKS_BUTTON,
];
const DESKTOP_NO_AI_CHAT: &[&str] = &[
    BRAVE_AUTOFILL_PRIVATE_WINDOWS,
    SHOW_WALLET_ICON_ON_TOOLBAR,
    SHOW_SCREENSHOT_BUTTON,
    SIDE_PANEL_HORIZONTAL_ALIGNMENT,
    TAB_MUTE_INDICATOR_NOT_CLICKABLE,
    VERTICAL_TABS_EXPANDED_WIDTH,
    BRAVE_VERTICAL_TABS_ENABLED,
    VERTICAL_TABS_COLLAPSED,
    VERTICAL_TABS_FLOATING_ENABLED,
    VERTICAL_TABS_SHOW_TOGGLE_BUTTON,
    VERTICAL_TABS_SHOW_TITLE_ON_WINDOW,
    VERTICAL_TABS_ON_RIGHT,
    VERTICAL_TABS_SHOW_SCROLLBAR,
    SHARED_PINNED_TAB,
    TREE_TABS_ENABLED,
    ALWAYS_HIDE_TAB_CLOSE_BUTTON,
    MIDDLE_CLICK_CLOSE_TAB_ENABLED,
    TAB_MIN_WIDTH_MODE,
    SCROLLABLE_HORIZONTAL_TAB_STRIP,
    SHOW_HORIZONTAL_TAB_SCROLL_BUTTONS,
    SHOW_ALL_BOOKMARKS_BUTTON,
];
const DESKTOP_NO_WALLET_NO_AI_CHAT: &[&str] = &[
    BRAVE_AUTOFILL_PRIVATE_WINDOWS,
    SHOW_SCREENSHOT_BUTTON,
    SIDE_PANEL_HORIZONTAL_ALIGNMENT,
    TAB_MUTE_INDICATOR_NOT_CLICKABLE,
    VERTICAL_TABS_EXPANDED_WIDTH,
    BRAVE_VERTICAL_TABS_ENABLED,
    VERTICAL_TABS_COLLAPSED,
    VERTICAL_TABS_FLOATING_ENABLED,
    VERTICAL_TABS_SHOW_TOGGLE_BUTTON,
    VERTICAL_TABS_SHOW_TITLE_ON_WINDOW,
    VERTICAL_TABS_ON_RIGHT,
    VERTICAL_TABS_SHOW_SCROLLBAR,
    SHARED_PINNED_TAB,
    TREE_TABS_ENABLED,
    ALWAYS_HIDE_TAB_CLOSE_BUTTON,
    MIDDLE_CLICK_CLOSE_TAB_ENABLED,
    TAB_MIN_WIDTH_MODE,
    SCROLLABLE_HORIZONTAL_TAB_STRIP,
    SHOW_HORIZONTAL_TAB_SCROLL_BUTTONS,
    SHOW_ALL_BOOKMARKS_BUTTON,
];
const ANDROID_WITH_AI_CHAT: &[&str] = &[
    BRAVE_AUTOFILL_PRIVATE_WINDOWS,
    AI_CHAT_LAST_ACCEPTED_DISCLAIMER,
    AI_CHAT_AUTOCOMPLETE_PROVIDER_ENABLED,
    SHOW_ALL_BOOKMARKS_BUTTON,
];
const ANDROID_NO_AI_CHAT: &[&str] = &[BRAVE_AUTOFILL_PRIVATE_WINDOWS, SHOW_ALL_BOOKMARKS_BUTTON];

/// تركيبة بناء ONYX RUST الحالي، مربوطة بأعلام الترجمة كما
/// `BUILDFLAG` في الأصل (عيب-15).
pub const BUILD_CONFIG: PersistentPrefConfig = PersistentPrefConfig {
    is_android: cfg!(target_os = "android"),
    enable_brave_wallet: cfg!(feature = "enable-brave-wallet"),
    enable_ai_chat: cfg!(feature = "enable-ai-chat"),
};

/// قائمة البناء الحالي بترتيب الأصل، محسومة وقت الترجمة.
pub const BRAVE_PERSISTENT_PREF_NAMES: &[&str] = match (
    BUILD_CONFIG.is_android,
    BUILD_CONFIG.enable_brave_wallet,
    BUILD_CONFIG.enable_ai_chat,
) {
    (false, true, true) => STANDARD_DESKTOP_PREF_NAMES,
    (false, false, true) => DESKTOP_NO_WALLET,
    (false, true, false) => DESKTOP_NO_AI_CHAT,
    (false, false, false) => DESKTOP_NO_WALLET_NO_AI_CHAT,
    // على Android عنصر Wallet داخل كتلة سطح المكتب المحذوفة،
    // فعلمه لا يغيّر القائمة كما في الأصل.
    (true, _, true) => ANDROID_WITH_AI_CHAT,
    (true, _, false) => ANDROID_NO_AI_CHAT,
};

/// مقابل `brave::GetBravePersistentPrefNames()` لبناء ONYX RUST
/// الحالي: أسماء الـprefs التي تبقى ثابتة على ملف الوضع الخاص،
/// وتُفضَّل على `GetOriginalProfile()` كما يقول تعليق الأصل.
/// شريحة ثابتة بلا تخصيص، كما يرجع الأصل `span` فوق مصفوفة
/// ثابتة محسومة العضوية وقت الترجمة.
pub const fn get_brave_persistent_pref_names() -> &'static [&'static str] {
    BRAVE_PERSISTENT_PREF_NAMES
}

/// أعلام البناء التي تختار عضوية القائمة في الأصل وقت الترجمة.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PersistentPrefConfig {
    /// مقابل `BUILDFLAG(IS_ANDROID)`.
    pub is_android: bool,
    /// مقابل `BUILDFLAG(ENABLE_BRAVE_WALLET)`.
    pub enable_brave_wallet: bool,
    /// مقابل `BUILDFLAG(ENABLE_AI_CHAT)`.
    pub enable_ai_chat: bool,
}

impl PersistentPrefConfig {
    /// البناء القياسي: سطح مكتب وWallet وAI Chat مفعّلان
    /// (افتراضي العلمين `!is_brave_origin_branded`).
    pub const STANDARD_DESKTOP: Self = Self {
        is_android: false,
        enable_brave_wallet: true,
        enable_ai_chat: true,
    };

    /// منظر القائمة لهذه التركيبة، بلا تخصيص.
    pub const fn names(self) -> PersistentPrefNames {
        PersistentPrefNames { config: self }
    }
}

/// منظر بلا تخصيص على قائمة أسماء الـprefs الثابتة في الوضع
/// الخاص لتركيبة بناء معينة، بترتيب الأصل.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PersistentPrefNames {
    config: PersistentPrefConfig,
}

impl PersistentPrefNames {
    // المقاطع المفعّلة بترتيب الأصل؛ `None` للمقطع المشروط الغائب.
    // عدد المقاطع ثابت (5) فلا تخصيص ولا بحث خطي في الأسماء.
    const fn segment(self, index: usize) -> Option<&'static [&'static str]> {
        match index {
            0 => Some(ALWAYS_FIRST),
            1 => {
                if !self.config.is_android && self.config.enable_brave_wallet {
                    Some(DESKTOP_WALLET)
                } else {
                    None
                }
            }
            2 => {
                if self.config.is_android {
                    None
                } else {
                    Some(DESKTOP)
                }
            }
            3 => {
                if self.config.enable_ai_chat {
                    Some(AI_CHAT)
                } else {
                    None
                }
            }
            4 => Some(ALWAYS_LAST),
            _ => None,
        }
    }

    /// عدد الأسماء في هذه التركيبة.
    pub const fn len(self) -> usize {
        let mut total = 0;
        let mut index = 0;
        while index < 5 {
            if let Some(segment) = self.segment(index) {
                total += segment.len();
            }
            index += 1;
        }
        total
    }

    /// هل القائمة فارغة؟ لا يحدث في أي تركيبة (العنصران غير
    /// المشروطين موجودان دائمًا)، لكنه مقابل `span::empty`.
    pub const fn is_empty(self) -> bool {
        self.len() == 0
    }

    /// الاسم عند موضعه بترتيب الأصل، أو `None` خارج النطاق.
    pub const fn get(self, mut position: usize) -> Option<&'static str> {
        let mut index = 0;
        while index < 5 {
            if let Some(segment) = self.segment(index) {
                if position < segment.len() {
                    return Some(segment[position]);
                }
                position -= segment.len();
            }
            index += 1;
        }
        None
    }

    /// هل الاسم عضو في القائمة؟ مطابقة حرفية كاملة كما يستهلكها
    /// `PrefService` في Chromium؛ لا بادئات ولا تجاهل حالة أحرف.
    pub const fn contains(self, name: &str) -> bool {
        let mut position = 0;
        while position < self.len() {
            // `get` داخل النطاق يرجع `Some` دائمًا.
            if let Some(candidate) = self.get(position) {
                if str_eq(candidate, name) {
                    return true;
                }
            }
            position += 1;
        }
        false
    }

    /// تكرار بترتيب الأصل بلا تخصيص.
    pub const fn iter(self) -> PersistentPrefNamesIter {
        PersistentPrefNamesIter {
            names: self,
            position: 0,
        }
    }
}

/// مكرِّر [`PersistentPrefNames`] بترتيب الأصل.
#[derive(Debug, Clone, Copy)]
pub struct PersistentPrefNamesIter {
    names: PersistentPrefNames,
    position: usize,
}

impl Iterator for PersistentPrefNamesIter {
    type Item = &'static str;

    fn next(&mut self) -> Option<Self::Item> {
        let item = self.names.get(self.position)?;
        self.position += 1;
        Some(item)
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let remaining = self.names.len() - self.position;
        (remaining, Some(remaining))
    }
}

impl ExactSizeIterator for PersistentPrefNamesIter {}

// مقارنة نصوص صالحة في `const fn` (المقارنة بـ`==` على `&str`
// ليست const في إصدار Rust المستعمل).
const fn str_eq(a: &str, b: &str) -> bool {
    let a = a.as_bytes();
    let b = b.as_bytes();
    if a.len() != b.len() {
        return false;
    }
    let mut index = 0;
    while index < a.len() {
        if a[index] != b[index] {
            return false;
        }
        index += 1;
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    // القائمة المتوقعة مكتوبة حرفيًا من ترتيب `kAllowlist` في
    // `brave_pref_service_incognito_allowlist.cc` وقيم الثوابت من
    // تعريفاتها، مستقلة عن ثوابت الوحدة حتى يكشف الاختبار أي
    // انحراف في القيمة أو الترتيب.
    const EXPECTED_STANDARD_DESKTOP: &[&str] = &[
        "brave.autofill_private_windows",
        "brave.wallet.show_wallet_icon_on_toolbar",
        "brave.show_screenshot_button",
        "side_panel.is_right_aligned",
        "brave.tabs.mute_indicator_not_clickable",
        "brave.tabs.vertical_tabs_expanded_width",
        "brave.tabs.vertical_tabs_enabled",
        "brave.tabs.vertical_tabs_collapsed",
        "brave.tabs.vertical_tabs_floating_enabled",
        "brave.tabs.vertical_tabs_show_toggle_button",
        "brave.tabs.vertical_tabs_show_title_on_window",
        "brave.tabs.vertical_tabs_on_right",
        "brave.tabs.vertical_tabs_show_scrollbar",
        "brave.tabs.shared_pinned_tab",
        "brave.tabs.tree_tabs_enabled",
        "brave.tabs.always_hide_tab_close_button",
        "brave.tabs.middle_click_close_tab_enabled",
        "brave.tabs.min_width_mode",
        "brave.tabs.scrollable_horizontal_tab_strip",
        "brave.tabs.show_horizontal_tab_scroll_buttons",
        "brave.ai_chat.last_accepted_disclaimer",
        "brave.ai_chat.autocomplete_provider_enabled",
        "brave.bookmarks.show_all_bookmarks_button",
    ];

    fn collected(config: PersistentPrefConfig) -> Vec<&'static str> {
        config.names().iter().collect()
    }

    #[test]
    fn standard_desktop_list_matches_original_order_and_values() {
        assert_eq!(STANDARD_DESKTOP_PREF_NAMES, EXPECTED_STANDARD_DESKTOP);
        assert_eq!(STANDARD_DESKTOP_PREF_NAMES.len(), 23);
        // المنظر بالتركيبة القياسية يطابق الشريحة الثابتة عنصرًا عنصرًا.
        assert_eq!(
            collected(PersistentPrefConfig::STANDARD_DESKTOP),
            EXPECTED_STANDARD_DESKTOP
        );
    }

    #[test]
    fn android_drops_the_whole_desktop_block_including_wallet() {
        // `IS_ANDROID` يزيل كتلة سطح المكتب كلها، وعنصر Wallet
        // داخلها فلا يظهر حتى مع تفعيله؛ AI Chat بلا شرط منصة.
        let android = PersistentPrefConfig {
            is_android: true,
            enable_brave_wallet: true,
            enable_ai_chat: true,
        };
        assert_eq!(
            collected(android),
            [
                "brave.autofill_private_windows",
                "brave.ai_chat.last_accepted_disclaimer",
                "brave.ai_chat.autocomplete_provider_enabled",
                "brave.bookmarks.show_all_bookmarks_button",
            ]
        );
    }

    #[test]
    fn disabled_features_drop_only_their_own_entries() {
        let no_wallet = PersistentPrefConfig {
            enable_brave_wallet: false,
            ..PersistentPrefConfig::STANDARD_DESKTOP
        };
        let names = collected(no_wallet);
        assert_eq!(names.len(), 22);
        assert!(!names.contains(&"brave.wallet.show_wallet_icon_on_toolbar"));
        // جارا العنصر المحذوف يلتصقان بلا إعادة ترتيب.
        assert_eq!(names[0], "brave.autofill_private_windows");
        assert_eq!(names[1], "brave.show_screenshot_button");

        let no_ai_chat = PersistentPrefConfig {
            enable_ai_chat: false,
            ..PersistentPrefConfig::STANDARD_DESKTOP
        };
        let names = collected(no_ai_chat);
        assert_eq!(names.len(), 21);
        assert!(!names.contains(&"brave.ai_chat.last_accepted_disclaimer"));
        assert_eq!(
            names[names.len() - 1],
            "brave.bookmarks.show_all_bookmarks_button"
        );

        // أضيق تركيبة: العنصران غير المشروطين فقط.
        let minimal = PersistentPrefConfig {
            is_android: true,
            enable_brave_wallet: false,
            enable_ai_chat: false,
        };
        assert_eq!(
            collected(minimal),
            [
                "brave.autofill_private_windows",
                "brave.bookmarks.show_all_bookmarks_button",
            ]
        );
    }

    #[test]
    fn every_configuration_keeps_original_relative_order() {
        // أي تركيبة هي تتابع جزئي من القائمة القياسية الكاملة:
        // الشروط تحذف ولا تعيد الترتيب أبدًا.
        for is_android in [false, true] {
            for enable_brave_wallet in [false, true] {
                for enable_ai_chat in [false, true] {
                    let config = PersistentPrefConfig {
                        is_android,
                        enable_brave_wallet,
                        enable_ai_chat,
                    };
                    let names = collected(config);
                    let mut cursor = 0;
                    for name in &names {
                        while cursor < EXPECTED_STANDARD_DESKTOP.len()
                            && EXPECTED_STANDARD_DESKTOP[cursor] != *name
                        {
                            cursor += 1;
                        }
                        assert!(
                            cursor < EXPECTED_STANDARD_DESKTOP.len(),
                            "{name} out of order in {config:?}"
                        );
                        cursor += 1;
                    }
                    // لا تكرار داخل أي تركيبة.
                    for (index, name) in names.iter().enumerate() {
                        assert!(!names[..index].contains(name), "duplicate {name}");
                    }
                }
            }
        }
    }

    #[test]
    fn contains_is_exact_match_only() {
        let names = PersistentPrefConfig::STANDARD_DESKTOP.names();
        assert!(names.contains("brave.tabs.vertical_tabs_enabled"));
        assert!(names.contains("side_panel.is_right_aligned"));
        // بادئة أو لاحقة أو اختلاف حالة أحرف ليست عضوية.
        assert!(!names.contains("brave.tabs.vertical_tabs"));
        assert!(!names.contains("brave.tabs.vertical_tabs_enabled.extra"));
        assert!(!names.contains("Brave.tabs.vertical_tabs_enabled"));
        assert!(!names.contains(""));
        // pref حقيقي لكنه ليس في قائمة السماح.
        assert!(!names.contains("brave.dark_mode"));
    }

    #[test]
    fn get_and_len_agree_with_iteration() {
        let names = PersistentPrefConfig {
            is_android: true,
            enable_brave_wallet: true,
            enable_ai_chat: false,
        }
        .names();
        assert_eq!(names.len(), 2);
        assert!(!names.is_empty());
        assert_eq!(names.get(0), Some("brave.autofill_private_windows"));
        assert_eq!(
            names.get(1),
            Some("brave.bookmarks.show_all_bookmarks_button")
        );
        assert_eq!(names.get(2), None);
        assert_eq!(names.iter().len(), 2);
    }

    #[test]
    fn membership_decisions_are_const() {
        // القرارات تُحسم وقت الترجمة عند ثبات المدخلات.
        const NAMES: PersistentPrefNames = PersistentPrefConfig::STANDARD_DESKTOP.names();
        const LEN: usize = NAMES.len();
        const FIRST: Option<&str> = NAMES.get(0);
        const HAS_WALLET: bool = NAMES.contains("brave.wallet.show_wallet_icon_on_toolbar");
        assert_eq!(LEN, 23);
        assert_eq!(FIRST, Some("brave.autofill_private_windows"));
        const { assert!(HAS_WALLET) };
    }

    #[test]
    fn build_bound_list_matches_build_config_view() {
        // عيب-15: الدالة المقابلة للأصل ترجع قائمة البناء الحالي،
        // لا قائمة سطح المكتب دائمًا؛ تتفق مع منظر تركيبة البناء
        // في أي تركيبة تُبنى بها الحزمة.
        assert_eq!(
            get_brave_persistent_pref_names(),
            collected(BUILD_CONFIG).as_slice()
        );
        assert_eq!(BUILD_CONFIG.is_android, cfg!(target_os = "android"));
        assert_eq!(
            BUILD_CONFIG.enable_brave_wallet,
            cfg!(feature = "enable-brave-wallet")
        );
        assert_eq!(
            BUILD_CONFIG.enable_ai_chat,
            cfg!(feature = "enable-ai-chat")
        );
        // كل قوائم التركيبات الثابتة تتفق مع منظرها العام.
        for (config, list) in [
            (
                PersistentPrefConfig::STANDARD_DESKTOP,
                STANDARD_DESKTOP_PREF_NAMES,
            ),
            (
                PersistentPrefConfig {
                    is_android: false,
                    enable_brave_wallet: false,
                    enable_ai_chat: true,
                },
                DESKTOP_NO_WALLET,
            ),
            (
                PersistentPrefConfig {
                    is_android: false,
                    enable_brave_wallet: true,
                    enable_ai_chat: false,
                },
                DESKTOP_NO_AI_CHAT,
            ),
            (
                PersistentPrefConfig {
                    is_android: false,
                    enable_brave_wallet: false,
                    enable_ai_chat: false,
                },
                DESKTOP_NO_WALLET_NO_AI_CHAT,
            ),
            (
                PersistentPrefConfig {
                    is_android: true,
                    enable_brave_wallet: true,
                    enable_ai_chat: true,
                },
                ANDROID_WITH_AI_CHAT,
            ),
            (
                PersistentPrefConfig {
                    is_android: true,
                    enable_brave_wallet: false,
                    enable_ai_chat: false,
                },
                ANDROID_NO_AI_CHAT,
            ),
        ] {
            assert_eq!(collected(config).as_slice(), list, "{config:?}");
        }
    }
}
