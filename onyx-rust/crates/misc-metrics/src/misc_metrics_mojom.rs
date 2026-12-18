// Copyright (c) 2023 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! واجهات Mojo للمكوّن — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1):
//! `components/misc_metrics/common/misc_metrics.mojom`
//! (`module misc_metrics.mojom`) بترتيب الأصل. ربط Mojo
//! الفعلي (قنوات ومرسلات) حدّ إنتاجي (عيب MISC-08)؛
//! هنا التعداد والواجهتان بأسماء الأصل وترتيب دوالهما.
//! وفق SPEC-AR.md بنود 13–20؛ لا NOTREACHED/CHECK/
//! DCHECK في هذا الملف.

use crate::bounds::TimeDelta;

/// The direction of a manual opening screen setting
/// switch, used for Brave.NTP.OpeningScreenSwitch.
/// يقابل `enum OpeningScreenSwitchType` بقيمه وترتيبه.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpeningScreenSwitchType {
    /// Switched from "New tab after inactivity" to
    /// another setting. `kFromInactivity`.
    FromInactivity = 0,
    /// Switched from another setting to "New tab after
    /// inactivity". `kToInactivity`.
    ToInactivity = 1,
    /// Switched between two non-inactivity settings.
    /// `kOther`.
    Other = 2,
}

/// Handler for web3-related metric events reported from
/// the renderer. يقابل `interface Web3Metrics`.
pub trait Web3MetricsMojom {
    /// Records that the current page interacted with a
    /// web3 provider (e.g. window.ethereum) or dispatched
    /// an EIP-6963 provider discovery request.
    fn record_dapp_visit(&mut self);
}

/// Handler for Android misc metric events from UI.
/// يقابل `interface MiscAndroidMetrics` بدواله بترتيب
/// الأصل.
pub trait MiscAndroidMetrics {
    /// Records view of Privacy Hub report.
    fn record_privacy_hub_view(&mut self);

    /// Records enabled status of Privacy Hub report.
    fn record_privacy_hub_enabled_status(&mut self, is_enabled: bool);

    /// Records browser usage duration, for measuring usage
    /// time per day.
    fn record_browser_usage_duration(&mut self, duration: TimeDelta);

    /// Records a location bar change (search query or
    /// direct URL entry), and whether the change was made
    /// on a new tab.
    fn record_location_bar_change(&mut self, is_new_tab: bool, is_search_query: bool);

    /// Records the creation of a new tab via the tab app
    /// menu.
    fn record_app_menu_new_tab(&mut self);

    /// Records the creation of a new tab via the bottom
    /// toolbar button in the tab switcher.
    fn record_tab_switcher_new_tab(&mut self);

    /// Records if Brave set as default.
    fn record_set_as_default(&mut self, is_default: bool);

    /// Records a quick search.
    fn record_quick_search(&mut self, is_leo: bool, keyword: &str);

    /// Records a URL opened via an intent (e.g. from a
    /// widget), for tracking widget search usage.
    fn record_intent_url(&mut self, url: &str);

    /// Records a Brave Search omnibox query, and whether
    /// it was a suggestion (vs. explicitly typed).
    fn record_omnibox_search_query(&mut self, destination_url: &str, is_suggestion: bool);

    /// Records a directly typed URL navigation from the
    /// omnibox.
    fn record_omnibox_direct_navigation(&mut self);

    /// Records a history item navigation from the omnibox.
    fn record_omnibox_history_navigation(&mut self);

    /// Records a bookmark navigation from the omnibox.
    fn record_omnibox_bookmark_navigation(&mut self);

    /// Records a top site tile navigation from the NTP.
    /// isCustom is true for pinned/custom-link tiles,
    /// false for frequented tiles.
    fn record_top_site_navigation(&mut self, is_custom: bool);

    /// Records a manual switch of the NTP opening screen
    /// setting.
    fn record_opening_screen_setting_switch(&mut self, switch_type: OpeningScreenSwitchType);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opening_screen_switch_values() {
        // من عندنا: قيم التعداد بترتيب الأصل.
        assert_eq!(OpeningScreenSwitchType::FromInactivity as i32, 0);
        assert_eq!(OpeningScreenSwitchType::ToInactivity as i32, 1);
        assert_eq!(OpeningScreenSwitchType::Other as i32, 2);
    }
}
