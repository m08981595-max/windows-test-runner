// Copyright (c) 2024 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! أنواع mojom الخاصة بـWebCompat Reporter — ترجمة حرفية
//! إلى Rust من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1):
//! - `components/webcompat_reporter/common/
//!   webcompat_reporter.mojom` (module
//!   `webcompat_reporter.mojom`) بأنواعه وحقوله وترتيبها
//!   حرفيًا.
//!
//! لا اختبار أصلي مباشر لهذه الوحدة في اللقطة؛ اختبارات
//! أسفل الملف من عندنا على الحقول وترتيب التعداد.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - توليد mojom (تسلسل IPC وربط الواجهة) عند حد
//!   الربط؛ المترجم هو الأنواع وواجهة
//!   [`WebcompatReporterHandler`] كـtrait بأسماء الأصل.
//! - قيم `WebcompatCategory` الرقمية ترتيب كتابتها في
//!   الأصل (mojom يرقّم من صفر بلا قيم صريحة).

/// يقابل `struct ComponentInfo` بحقوله وترتيبها.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ComponentInfo {
    /// يقابل `string name`.
    pub name: String,
    /// يقابل `string id`.
    pub id: String,
    /// يقابل `string version`.
    pub version: String,
}

/// يقابل `struct ReportInfo` بحقوله وترتيبها حرفيًا.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ReportInfo {
    /// يقابل `string? channel`.
    pub channel: Option<String>,
    /// يقابل `string? brave_version`.
    pub brave_version: Option<String>,
    /// يقابل `string? report_url`.
    pub report_url: Option<String>,
    /// يقابل `string? shields_enabled`.
    pub shields_enabled: Option<String>,
    /// يقابل `string? adblock_only_mode_enabled`.
    pub adblock_only_mode_enabled: Option<String>,
    /// يقابل `string? ad_block_setting`.
    pub ad_block_setting: Option<String>,
    /// يقابل `string? fp_block_setting`.
    pub fp_block_setting: Option<String>,
    /// يقابل `string? ad_block_list_names`.
    pub ad_block_list_names: Option<String>,
    /// يقابل `string? languages`.
    pub languages: Option<String>,
    /// يقابل `string? language_farbling`.
    pub language_farbling: Option<String>,
    /// يقابل `string? brave_vpn_connected`.
    pub brave_vpn_connected: Option<String>,
    /// يقابل `string? category`.
    pub category: Option<String>,
    /// يقابل `string? details`.
    pub details: Option<String>,
    /// يقابل `string? contact`.
    pub contact: Option<String>,
    /// يقابل `string? cookie_policy`.
    pub cookie_policy: Option<String>,
    /// يقابل `string? block_scripts`.
    pub block_scripts: Option<String>,
    /// يقابل `array<ComponentInfo>? ad_block_components_version`.
    pub ad_block_components_version: Option<Vec<ComponentInfo>>,
    /// يقابل `array<uint8>? screenshot_png`.
    pub screenshot_png: Option<Vec<u8>>,
    /// يقابل `array<string>? webcompat_reporter_errors`.
    pub webcompat_reporter_errors: Option<Vec<String>>,
}

/// يقابل `enum WebcompatCategory` بترتيب كتابته حرفيًا.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(i32)]
pub enum WebcompatCategory {
    /// يقابل `kAds`.
    Ads = 0,
    /// يقابل `kBlank`.
    Blank = 1,
    /// يقابل `kScroll`.
    Scroll = 2,
    /// يقابل `kForm`.
    Form = 3,
    /// يقابل `kCookieNotice`.
    CookieNotice = 4,
    /// يقابل `kAntiAdblock`.
    AntiAdblock = 5,
    /// يقابل `kTracking`.
    Tracking = 6,
    /// يقابل `kNewsletter`.
    Newsletter = 7,
    /// يقابل `kSocial`.
    Social = 8,
    /// يقابل `kChat`.
    Chat = 9,
    /// يقابل `kBrowserNotSupported`.
    BrowserNotSupported = 10,
    /// يقابل `kOther`.
    Other = 11,
}

/// يقابل `struct WebcompatCategoryItem` بحقوله وترتيبها.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WebcompatCategoryItem {
    /// يقابل `WebcompatCategory category`.
    pub category: WebcompatCategory,
    /// يقابل `string localized_title`.
    pub localized_title: String,
    /// يقابل `string value`.
    pub value: String,
}

/// يقابل `interface WebcompatReporterHandler` بطرقه
/// وترتيبها.
pub trait WebcompatReporterHandler {
    /// يقابل `SubmitWebcompatReport(ReportInfo report_info)`.
    fn submit_webcompat_report(&self, report_info: ReportInfo);
    /// يقابل `SetContactInfoSaveFlag(bool value)`.
    fn set_contact_info_save_flag(&self, value: bool);
    /// يقابل `GetBrowserParams() => (string? contact_info,
    /// bool contact_info_save_flag, array<string> components)`.
    fn get_browser_params(&self) -> (Option<String>, bool, Vec<String>);
    /// يقابل `GetWebcompatCategories() =>
    /// (array<WebcompatCategoryItem> categories)`.
    fn get_webcompat_categories(&self) -> Vec<WebcompatCategoryItem>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn category_order_and_values() {
        let categories = [
            WebcompatCategory::Ads,
            WebcompatCategory::Blank,
            WebcompatCategory::Scroll,
            WebcompatCategory::Form,
            WebcompatCategory::CookieNotice,
            WebcompatCategory::AntiAdblock,
            WebcompatCategory::Tracking,
            WebcompatCategory::Newsletter,
            WebcompatCategory::Social,
            WebcompatCategory::Chat,
            WebcompatCategory::BrowserNotSupported,
            WebcompatCategory::Other,
        ];
        for (index, category) in categories.iter().enumerate() {
            assert_eq!(*category as i32, index as i32);
        }
    }

    #[test]
    fn report_info_defaults_are_absent() {
        let report = ReportInfo::default();
        assert_eq!(report.channel, None);
        assert_eq!(report.screenshot_png, None);
        assert_eq!(report.webcompat_reporter_errors, None);
    }
}
