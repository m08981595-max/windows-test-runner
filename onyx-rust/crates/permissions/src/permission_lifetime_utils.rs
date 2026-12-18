// Copyright (c) 2021 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! ترجمة حرفية من
//! `components/permissions/permission_lifetime_utils.h`
//! و`.cc` في brave-core 1.104.1، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b`.
//! حدود: `l10n_util::GetStringUTF16` و`base::CommandLine`
//! و`base::FeatureList` عند [`crate::bounds`]؛ معرّفات
//! الرسائل حرفية كما الأصل ونصوصها المترجمة في
//! `components/resources/permissions_strings.grdp`
//! خارج نطاق هذا المسار. `static` خيار الاختبار في
//! الأصل يُقرأ مرة واحدة للعملية؛ هنا يُحسب من سطر
//! الأوامر الممرر كل مرة (سطر الأوامر لا يتغير في
//! العملية، فالنتيجة نفسها).
//! بند 19: ثلاثة DCHECK في `SetRequestLifetime`
//! يقابلها `debug_assert!` بنفس الترتيب.

use crate::bounds::{
    string_to_int, CommandLine, FeatureList, L10nUtil, PermissionPromptDelegate, PermissionRequest,
    TimeDelta, K_PERMISSION_LIFETIME,
};
use crate::permission_lifetime_options::PermissionLifetimeOption;

/// يقابل `kPermissionLifetimeTestSeconds` داخل
/// `GetTestSecondsOption`.
pub const K_PERMISSION_LIFETIME_TEST_SECONDS: &str = "permission-lifetime-test-seconds";

/// Returns manually set option to ease manual testing.
/// يقابل `GetTestSecondsOption` في الأصل.
fn get_test_seconds_option(command_line: &CommandLine) -> Option<PermissionLifetimeOption> {
    let test_seconds_str = command_line.get_switch_value_ascii(K_PERMISSION_LIFETIME_TEST_SECONDS);
    let test_seconds = string_to_int(&test_seconds_str).unwrap_or(0);
    if test_seconds == 0 {
        return None;
    }
    Some(PermissionLifetimeOption::new(
        format!("{test_seconds} seconds").encode_utf16().collect(),
        Some(TimeDelta::seconds(i64::from(test_seconds))),
    ))
}

/// Returns pre-configured permission lifetime options.
/// يقابل `CreatePermissionLifetimeOptions`: أربعة خيارات
/// بترتيبها (حتى إغلاق الصفحة، 24 ساعة، أسبوع، للأبد)
/// ثم خيار ثواني الاختبار إن ضُبط.
pub fn create_permission_lifetime_options(
    l10n: &dyn L10nUtil,
    command_line: &CommandLine,
) -> Vec<PermissionLifetimeOption> {
    let mut options = Vec::with_capacity(4);
    options.push(PermissionLifetimeOption::new(
        l10n.get_string_utf16("IDS_PERMISSIONS_BUBBLE_UNTIL_PAGE_CLOSE_LIFETIME_OPTION"),
        Some(TimeDelta::ZERO),
    ));
    options.push(PermissionLifetimeOption::new(
        l10n.get_string_utf16("IDS_PERMISSIONS_BUBBLE_24_HOURS_LIFETIME_OPTION"),
        Some(TimeDelta::hours(24)),
    ));
    options.push(PermissionLifetimeOption::new(
        l10n.get_string_utf16("IDS_PERMISSIONS_BUBBLE_1_WEEK_LIFETIME_OPTION"),
        Some(TimeDelta::days(7)),
    ));
    options.push(PermissionLifetimeOption::new(
        l10n.get_string_utf16("IDS_PERMISSIONS_BUBBLE_FOREVER_LIFETIME_OPTION"),
        None,
    ));

    // This is strictly for manual testing.
    if let Some(test_seconds_option) = get_test_seconds_option(command_line) {
        options.push(test_seconds_option);
    }

    options
}

/// Returns true if all queued requests support the
/// lifetime setting.
/// يقابل `ShouldShowLifetimeOptions`: قائمة فارغة
/// تعيد `true` كما `std::all_of` في الأصل.
pub fn should_show_lifetime_options(
    feature_list: &dyn FeatureList,
    delegate: &mut dyn PermissionPromptDelegate,
) -> bool {
    if !feature_list.is_enabled(&K_PERMISSION_LIFETIME) {
        return false;
    }
    delegate
        .requests()
        .iter()
        .all(|request| request.supports_lifetime())
}

/// Sets selected lifetime in all queued requests.
/// يقابل `SetRequestsLifetime`.
pub fn set_requests_lifetime(
    feature_list: &dyn FeatureList,
    options: &[PermissionLifetimeOption],
    index: usize,
    delegate: &mut dyn PermissionPromptDelegate,
) {
    for request in delegate.requests().iter_mut() {
        set_request_lifetime(feature_list, options, index, request);
    }
}

/// Sets selected liftime for a request. (إملاء الأصل)
/// يقابل `SetRequestLifetime`؛ `DLOG(INFO)` في الأصل
/// بلا مقابل مرئي هنا (عيب PERM في الوثيقة).
pub fn set_request_lifetime(
    feature_list: &dyn FeatureList,
    options: &[PermissionLifetimeOption],
    index: usize,
    request: &mut PermissionRequest,
) {
    debug_assert!(feature_list.is_enabled(&K_PERMISSION_LIFETIME));
    debug_assert!(!options.is_empty());
    debug_assert!(index < options.len());
    // الأصل `DCHECK(index < options.size())` ثم فهرسة
    // بسلوك غير معرف في release عند تجاوز الحد
    // (`permission_lifetime_utils.cc:99-100`)؛ الفهرسة
    // هنا كانت تُنهي release توسعةً فوق الأصل، فعند
    // الغياب عودة بلا ضبط عمر ويبقى debug_assert
    // مقابل DCHECK في debug (بندا 19/20).
    let Some(option) = options.get(index) else {
        return;
    };
    request.set_lifetime(option.lifetime);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bounds::{ContentSettingsType, FixedFeatureList, Gurl, MessageIdL10n, RequestType};

    struct Delegate(Vec<PermissionRequest>);
    impl PermissionPromptDelegate for Delegate {
        fn requests(&mut self) -> &mut [PermissionRequest] {
            &mut self.0
        }
    }

    fn request(supports: bool) -> PermissionRequest {
        PermissionRequest::new(
            supports,
            RequestType::KOther,
            Gurl::new("https://example.com"),
            ContentSettingsType::NOTIFICATIONS,
        )
    }

    #[test]
    fn options_order_and_lifetimes() {
        let options = create_permission_lifetime_options(&MessageIdL10n, &CommandLine::new());
        assert_eq!(options.len(), 4);
        assert_eq!(options[0].lifetime, Some(TimeDelta::ZERO));
        assert_eq!(options[1].lifetime, Some(TimeDelta::hours(24)));
        assert_eq!(options[2].lifetime, Some(TimeDelta::days(7)));
        assert_eq!(options[3].lifetime, None);
        let label0: String = String::from_utf16(&options[0].label).unwrap();
        assert_eq!(
            label0,
            "IDS_PERMISSIONS_BUBBLE_UNTIL_PAGE_CLOSE_LIFETIME_OPTION"
        );
    }

    #[test]
    fn test_seconds_option_appended() {
        let cmd = CommandLine::new().with_switch(K_PERMISSION_LIFETIME_TEST_SECONDS, "5");
        let options = create_permission_lifetime_options(&MessageIdL10n, &cmd);
        assert_eq!(options.len(), 5);
        assert_eq!(options[4].lifetime, Some(TimeDelta::seconds(5)));
        assert_eq!(String::from_utf16(&options[4].label).unwrap(), "5 seconds");
        // صفر أو غير عدد: لا خيار خامس كما الأصل.
        // سالب: خيار كما الأصل (`if (!*test_seconds)`).
        let cmd = CommandLine::new().with_switch(K_PERMISSION_LIFETIME_TEST_SECONDS, "-5");
        let options = create_permission_lifetime_options(&MessageIdL10n, &cmd);
        assert_eq!(options.len(), 5);
        assert_eq!(options[4].lifetime, Some(TimeDelta::seconds(-5)));
        for value in ["0", "abc", ""] {
            let cmd = CommandLine::new().with_switch(K_PERMISSION_LIFETIME_TEST_SECONDS, value);
            assert_eq!(
                create_permission_lifetime_options(&MessageIdL10n, &cmd).len(),
                4
            );
        }
    }

    #[test]
    fn should_show_requires_feature_and_all_support() {
        let mut all = Delegate(vec![request(true), request(true)]);
        assert!(should_show_lifetime_options(
            &FixedFeatureList(true),
            &mut all
        ));
        assert!(!should_show_lifetime_options(
            &FixedFeatureList(false),
            &mut all
        ));
        let mut mixed = Delegate(vec![request(true), request(false)]);
        assert!(!should_show_lifetime_options(
            &FixedFeatureList(true),
            &mut mixed
        ));
        let mut empty = Delegate(Vec::new());
        assert!(should_show_lifetime_options(
            &FixedFeatureList(true),
            &mut empty
        ));
    }

    #[test]
    fn set_requests_lifetime_applies_to_all() {
        let options = create_permission_lifetime_options(&MessageIdL10n, &CommandLine::new());
        let mut delegate = Delegate(vec![request(true), request(true)]);
        set_requests_lifetime(&FixedFeatureList(true), &options, 1, &mut delegate);
        assert!(delegate
            .0
            .iter()
            .all(|r| r.get_lifetime() == Some(TimeDelta::hours(24))));
        set_requests_lifetime(&FixedFeatureList(true), &options, 3, &mut delegate);
        assert!(delegate.0.iter().all(|r| r.get_lifetime().is_none()));
    }

    // بند 20 (د، جرد assert/الفهرسة): تجاوز حد
    // `options` في release لا يُنهي العملية؛ الأصل
    // DCHECK فقط ثم سلوك غير معرف
    // (`permission_lifetime_utils.cc:99-100`)، فهنا
    // عودة بلا ضبط عمر. في debug يبقى debug_assert
    // مقابل DCHECK كما الاختبار التالي.
    #[cfg(not(debug_assertions))]
    #[test]
    fn set_request_lifetime_out_of_range_index_returns_in_release() {
        let options = create_permission_lifetime_options(&MessageIdL10n, &CommandLine::new());
        let mut req = request(true);
        set_request_lifetime(&FixedFeatureList(true), &options, 1, &mut req);
        assert_eq!(req.get_lifetime(), Some(TimeDelta::hours(24)));
        set_request_lifetime(&FixedFeatureList(true), &options, options.len(), &mut req);
        assert_eq!(req.get_lifetime(), Some(TimeDelta::hours(24)));
        set_request_lifetime(&FixedFeatureList(true), &[], 0, &mut req);
        assert_eq!(req.get_lifetime(), Some(TimeDelta::hours(24)));
    }

    #[cfg(debug_assertions)]
    #[test]
    #[should_panic]
    fn set_request_lifetime_dchecks_feature() {
        let options = create_permission_lifetime_options(&MessageIdL10n, &CommandLine::new());
        let mut req = request(true);
        set_request_lifetime(&FixedFeatureList(false), &options, 0, &mut req);
    }
}
