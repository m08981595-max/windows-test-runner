// Copyright (c) 2021 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! ترجمة حرفية لما هو نقي من
//! `components/permissions/android/java/src/org/chromium/components/permissions/BravePermissionDialogDelegate.java`
//! و`BravePermissionDialogModel.java`
//! في brave-core 1.104.1، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b`.
//! حالة الـdelegate كاملة بقيمها الابتدائية، وثوابت
//! الـmodel وقراراته (Widevine مقابل عمر، هوامش dp،
//! ترتيب خيارات الدقة والاختيار الافتراضي)؛ بناء
//! واجهة Android الفعلي (View/RadioGroup/CustomTab)
//! عند حد الربط وعيب صريح في الوثيقة. رابط Widevine
//! حرفي كما الأصل ويحتاج مقابلًا عندنا (بند 6).

/// يقابل `BravePermissionDialogDelegate` (Java).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BravePermissionDialogDelegate {
    /// Text to show before lifetime options.
    lifetime_options_text: Option<String>,
    /// Lifetime options to show to the user. Can be null
    /// if no options should be shown.
    lifetime_options: Option<Vec<String>>,
    /// Lifetime option index selected by the user.
    selected_lifetime_option: i32,
    /// Whether the request is for Widevine. We need a
    /// special layout for it.
    is_widevine_permission_request: bool,
    /// Don't ask again checkbox fors reqeusts. (إملاء الأصل)
    dont_ask_again: bool,
    /// Whether this is a GEOLOCATION_WITH_OPTIONS request
    /// needing an accuracy selector.
    is_geolocation_with_options: bool,
    /// Geolocation accuracy selected by the user:
    /// 0 = Precise, 1 = Approximate.
    selected_geolocation_accuracy: i32,
}

impl BravePermissionDialogDelegate {
    pub fn new() -> Self {
        BravePermissionDialogDelegate {
            lifetime_options_text: None,
            lifetime_options: None,
            selected_lifetime_option: -1,
            is_widevine_permission_request: false,
            dont_ask_again: false,
            is_geolocation_with_options: false,
            selected_geolocation_accuracy: 0, // kPrecise
        }
    }

    pub fn set_lifetime_options_text(&mut self, text: Option<String>) {
        self.lifetime_options_text = text;
    }
    pub fn get_lifetime_options_text(&self) -> Option<&str> {
        self.lifetime_options_text.as_deref()
    }
    pub fn set_lifetime_options(&mut self, options: Option<Vec<String>>) {
        self.lifetime_options = options;
    }
    pub fn get_lifetime_options(&self) -> Option<&[String]> {
        self.lifetime_options.as_deref()
    }
    pub fn set_selected_lifetime_option(&mut self, idx: i32) {
        self.selected_lifetime_option = idx;
    }
    pub fn get_selected_lifetime_option(&self) -> i32 {
        self.selected_lifetime_option
    }
    pub fn set_is_widevine_permission_request(&mut self, is_widevine: bool) {
        self.is_widevine_permission_request = is_widevine;
    }
    pub fn get_is_widevine_permission_request(&self) -> bool {
        self.is_widevine_permission_request
    }
    pub fn set_dont_ask_again(&mut self, checked: bool) {
        self.dont_ask_again = checked;
    }
    pub fn get_dont_ask_again(&self) -> bool {
        self.dont_ask_again
    }
    pub fn set_is_geolocation_with_options(&mut self, is_geo: bool) {
        self.is_geolocation_with_options = is_geo;
    }
    pub fn get_is_geolocation_with_options(&self) -> bool {
        self.is_geolocation_with_options
    }
    pub fn set_selected_geolocation_accuracy(&mut self, accuracy: i32) {
        self.selected_geolocation_accuracy = accuracy;
    }
    pub fn get_selected_geolocation_accuracy(&self) -> i32 {
        self.selected_geolocation_accuracy
    }
}

impl Default for BravePermissionDialogDelegate {
    fn default() -> Self {
        Self::new()
    }
}

/// Link for Widevine — يقابل `URL_WIDEVINE_LEARN_MORE`.
pub const URL_WIDEVINE_LEARN_MORE: &str =
    "https://support.brave.app/hc/en-us/articles/17428756610061";

/// قرار `BravePermissionDialogModel.getModel`: Widevine
/// نموذج خاص، وما عداه نموذج المصنع مع خيارات العمر.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PermissionDialogModelKind {
    WidevineRequest,
    FactoryWithLifetimeOptions,
}

pub fn permission_dialog_model_kind(
    delegate: &BravePermissionDialogDelegate,
) -> PermissionDialogModelKind {
    if delegate.get_is_widevine_permission_request() {
        PermissionDialogModelKind::WidevineRequest
    } else {
        PermissionDialogModelKind::FactoryWithLifetimeOptions
    }
}

/// هوامش تسمية خيارات العمر والدقة في الأصل:
/// (يسار، أعلى، يمين، أسفل) بـdp.
pub const LIFETIME_OPTIONS_TEXT_MARGINS_DP: (i32, i32, i32, i32) = (0, 16, 0, 8);
/// هوامش مجموعة دقة الموقع الجغرافي في الأصل بـdp.
pub const GEOLOCATION_ACCURACY_RADIO_MARGINS_DP: (i32, i32, i32, i32) = (0, 0, 0, 16);
/// الاختيار الافتراضي لمجموعتي الراديو في الأصل
/// (`radioGroup.check(0)`).
pub const DEFAULT_CHECKED_RADIO_ID: i32 = 0;
/// معرّفا خياري الدقة بترتيب الأصل (Precise ثم
/// Approximate)؛ نصاهما من موارد Android عند الحد.
pub const GEOLOCATION_ACCURACY_OPTION_IDS: [i32; 2] = [0, 1];
/// `FILTER_TOUCH_FOR_SECURITY` في نموذج Widevine.
pub const WIDEVINE_FILTER_TOUCH_FOR_SECURITY: bool = true;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn delegate_defaults_and_accessors() {
        let mut delegate = BravePermissionDialogDelegate::new();
        assert_eq!(delegate.get_selected_lifetime_option(), -1);
        assert!(!delegate.get_is_widevine_permission_request());
        assert!(!delegate.get_dont_ask_again());
        assert_eq!(delegate.get_selected_geolocation_accuracy(), 0);
        assert_eq!(delegate.get_lifetime_options_text(), None);
        assert_eq!(delegate.get_lifetime_options(), None);

        delegate.set_lifetime_options_text(Some("Lifetime".to_string()));
        delegate.set_lifetime_options(Some(vec!["24 hours".to_string()]));
        delegate.set_selected_lifetime_option(0);
        delegate.set_dont_ask_again(true);
        delegate.set_is_geolocation_with_options(true);
        delegate.set_selected_geolocation_accuracy(1);
        assert_eq!(delegate.get_lifetime_options_text(), Some("Lifetime"));
        assert_eq!(
            delegate.get_lifetime_options(),
            Some(&["24 hours".to_string()][..])
        );
        assert_eq!(delegate.get_selected_lifetime_option(), 0);
        assert!(delegate.get_dont_ask_again());
        assert!(delegate.get_is_geolocation_with_options());
        assert_eq!(delegate.get_selected_geolocation_accuracy(), 1);
    }

    #[test]
    fn model_kind_and_constants() {
        let mut delegate = BravePermissionDialogDelegate::new();
        assert_eq!(
            permission_dialog_model_kind(&delegate),
            PermissionDialogModelKind::FactoryWithLifetimeOptions
        );
        delegate.set_is_widevine_permission_request(true);
        assert_eq!(
            permission_dialog_model_kind(&delegate),
            PermissionDialogModelKind::WidevineRequest
        );
        assert_eq!(
            URL_WIDEVINE_LEARN_MORE,
            "https://support.brave.app/hc/en-us/articles/17428756610061"
        );
        assert_eq!(LIFETIME_OPTIONS_TEXT_MARGINS_DP, (0, 16, 0, 8));
        assert_eq!(GEOLOCATION_ACCURACY_RADIO_MARGINS_DP, (0, 0, 0, 16));
        assert_eq!(DEFAULT_CHECKED_RADIO_ID, 0);
        assert_eq!(GEOLOCATION_ACCURACY_OPTION_IDS, [0, 1]);
    }
}
