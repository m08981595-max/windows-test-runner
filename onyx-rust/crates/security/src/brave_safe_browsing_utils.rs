// Copyright (c) 2024 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! ترجمة حرفية إلى Rust من
//! `components/safe_browsing/android/java/src/org/chromium/components/safe_browsing/BraveSafeBrowsingUtils.java`
//! في brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1).
//! تعليق الأصل: "This class contains utils to convert
//! threat type enums between SafeBrowsing api and SafetyNet
//! api / Is from CR129 /
//! src/components/safe_browsing/android/safe_browsing_api_handler_util.h".
//!
//! `@IntDef` في Java ثوابت `int`؛ هنا ثوابت `i32` بنفس
//! القيم والترتيب، والدوال على `i32` كما الأصل ففرعا
//! `default` حقيقيان. `Log.d` حدّ في [`crate::bounds`]
//! يمرَّر صراحة فتختلف التوقيعات عن الأصل بوسيط السجل
//! فقط. `assert false` في Java لا يعمل إلا بتفعيل
//! التأكيدات، فيقابله `debug_assert!` (بند 19) لا إيقاف
//! دائم. لا اختبار أصلي لهذا الملف في اللقطة؛ الاختبارات
//! أسفل على كل فرع.

use crate::bounds::Log;

/// يقابل `TAG` في الأصل.
pub const TAG: &str = "BraveSBUtils";

/// يقابل `@interface SafetyNetJavaThreatType` بثوابته
/// وترتيبها كما في الأصل.
pub mod safety_net_java_threat_type {
    /// `UNWANTED_SOFTWARE = 3`.
    pub const UNWANTED_SOFTWARE: i32 = 3;
    /// `POTENTIALLY_HARMFUL_APPLICATION = 4`.
    pub const POTENTIALLY_HARMFUL_APPLICATION: i32 = 4;
    /// `SOCIAL_ENGINEERING = 5`.
    pub const SOCIAL_ENGINEERING: i32 = 5;
    /// `SUBRESOURCE_FILTER = 13`.
    pub const SUBRESOURCE_FILTER: i32 = 13;
    /// `BILLING = 15`.
    pub const BILLING: i32 = 15;
    /// `CSD_ALLOWLIST = 16`.
    pub const CSD_ALLOWLIST: i32 = 16;
    /// `MAX_VALUE = 17`.
    pub const MAX_VALUE: i32 = 17;
}

/// يقابل `@interface SafeBrowsingJavaResponseStatus`
/// بثوابته وترتيبها كما في الأصل.
pub mod safe_browsing_java_response_status {
    /// `SUCCESS_WITH_LOCAL_BLOCKLIST = 0`.
    pub const SUCCESS_WITH_LOCAL_BLOCKLIST: i32 = 0;
    /// `SUCCESS_WITH_REAL_TIME = 1`.
    pub const SUCCESS_WITH_REAL_TIME: i32 = 1;
    /// `SUCCESS_FALLBACK_REAL_TIME_TIMEOUT = 2`.
    pub const SUCCESS_FALLBACK_REAL_TIME_TIMEOUT: i32 = 2;
    /// `SUCCESS_FALLBACK_REAL_TIME_THROTTLED = 3`.
    pub const SUCCESS_FALLBACK_REAL_TIME_THROTTLED: i32 = 3;
    /// `FAILURE_NETWORK_UNAVAILABLE = 4`.
    pub const FAILURE_NETWORK_UNAVAILABLE: i32 = 4;
    /// `FAILURE_BLOCK_LIST_UNAVAILABLE = 5`.
    pub const FAILURE_BLOCK_LIST_UNAVAILABLE: i32 = 5;
    /// `FAILURE_INVALID_URL = 6`.
    pub const FAILURE_INVALID_URL: i32 = 6;
}

/// يقابل `@interface SafeBrowsingJavaThreatType` بثوابته
/// وترتيبها كما في الأصل.
pub mod safe_browsing_java_threat_type {
    /// `NO_THREAT = 0`.
    pub const NO_THREAT: i32 = 0;
    /// `SOCIAL_ENGINEERING = 2`.
    pub const SOCIAL_ENGINEERING: i32 = 2;
    /// `UNWANTED_SOFTWARE = 3`.
    pub const UNWANTED_SOFTWARE: i32 = 3;
    /// `POTENTIALLY_HARMFUL_APPLICATION = 4`.
    pub const POTENTIALLY_HARMFUL_APPLICATION: i32 = 4;
    /// `BILLING = 15`.
    pub const BILLING: i32 = 15;
    /// `ABUSIVE_EXPERIENCE_VIOLATION = 20`.
    pub const ABUSIVE_EXPERIENCE_VIOLATION: i32 = 20;
    /// `BETTER_ADS_VIOLATION = 21`.
    pub const BETTER_ADS_VIOLATION: i32 = 21;
}

use safe_browsing_java_threat_type as sb;
use safety_net_java_threat_type as sn;

/// يقابل `safeBrowsingToSafetyNetJavaThreatType` الخاصة في
/// الأصل بفروعها وترتيبها؛ فرع `default` يسجّل ويعيد
/// `MAX_VALUE` كما الأصل، لا إيقاف (خطأ تشغيل عادي،
/// بند 19).
fn safe_browsing_to_safety_net_java_threat_type(
    safe_browsing_threat_type: i32,
    log: &dyn Log,
) -> i32 {
    match safe_browsing_threat_type {
        sb::NO_THREAT => 0,
        sb::SOCIAL_ENGINEERING => sn::SOCIAL_ENGINEERING,
        sb::UNWANTED_SOFTWARE => sn::UNWANTED_SOFTWARE,
        sb::POTENTIALLY_HARMFUL_APPLICATION => sn::POTENTIALLY_HARMFUL_APPLICATION,
        sb::BILLING => sn::BILLING,
        // See SafeBrowsingJavaToSBThreatType at
        // safe_browsing_api_handler_bridge.cc (تعليق الأصل).
        sb::ABUSIVE_EXPERIENCE_VIOLATION | sb::BETTER_ADS_VIOLATION => sn::SUBRESOURCE_FILTER,
        _ => {
            log.d(
                TAG,
                &format!(
                    "safeBrowsingToSafetyNetJavaThreatType: unexpected \
                     safeBrowsingThreatType={safe_browsing_threat_type}"
                ),
            );
            sn::MAX_VALUE
        }
    }
}

/// يقابل `safeBrowsingToSafetyNetThreatTypes` في الأصل:
/// يحوّل كل عنصر ويُسقط ما نتيجته `MAX_VALUE`، بالترتيب.
pub fn safe_browsing_to_safety_net_threat_types(
    safe_browsing_threat_types: &[i32],
    log: &dyn Log,
) -> Vec<i32> {
    let mut arr_safety_net_threat_types: Vec<i32> = Vec::new();
    for &safe_browsing_threat_type in safe_browsing_threat_types {
        let safety_net_threat_type =
            safe_browsing_to_safety_net_java_threat_type(safe_browsing_threat_type, log);
        if safety_net_threat_type != sn::MAX_VALUE {
            arr_safety_net_threat_types.push(safety_net_threat_type);
        }
    }
    arr_safety_net_threat_types
}

/// يقابل `safetyNetToSafeBrowsingJavaThreatType` في الأصل
/// بفروعها وترتيبها؛ فرع `default` يسجّل ويعيد
/// `NO_THREAT` كما الأصل.
pub fn safety_net_to_safe_browsing_java_threat_type(
    safety_net_threat_type: i32,
    log: &dyn Log,
) -> i32 {
    match safety_net_threat_type {
        sn::BILLING => sb::BILLING,
        sn::SUBRESOURCE_FILTER => sb::NO_THREAT,
        sn::SOCIAL_ENGINEERING => sb::SOCIAL_ENGINEERING,
        sn::POTENTIALLY_HARMFUL_APPLICATION => sb::POTENTIALLY_HARMFUL_APPLICATION,
        sn::UNWANTED_SOFTWARE => sb::UNWANTED_SOFTWARE,
        sn::CSD_ALLOWLIST => sb::NO_THREAT,
        _ => {
            log.d(
                TAG,
                &format!(
                    "safetyNetToSafeBrowsingJavaThreatType: unexpected \
                     safetyNetThreatType={safety_net_threat_type}"
                ),
            );
            sb::NO_THREAT
        }
    }
}

/// يقابل `SAFETY_NET_THREAT_PRIORITIES` في الأصل؛ تعليقه:
/// "Priorities from most high to low".
pub const SAFETY_NET_THREAT_PRIORITIES: [i32; 7] = [
    sn::SOCIAL_ENGINEERING,
    sn::POTENTIALLY_HARMFUL_APPLICATION,
    sn::BILLING,
    sn::UNWANTED_SOFTWARE,
    sn::SUBRESOURCE_FILTER,
    sn::CSD_ALLOWLIST,
    sn::MAX_VALUE,
];

/// يقابل `getHighestPriorityThreat` في الأصل
/// (`@VisibleForTesting`): فارغة تعيد `MAX_VALUE`،
/// وعنصر واحد يعاد كما هو ولو غير معروف، وإلا أول
/// أولوية موجودة. الوصول لما بعد الحلقة يعني تهديدات
/// كلها خارج جدول الأولويات، والأصل عنده `assert false`
/// ثم `MAX_VALUE`؛ هنا `debug_assert!` بنفس الرسالة ثم
/// `MAX_VALUE` (بند 19: التأكيد للتصحيح فقط كما Java).
pub fn get_highest_priority_threat(threats: &[i32]) -> i32 {
    if threats.is_empty() {
        return sn::MAX_VALUE;
    }

    if threats.len() == 1 {
        return threats[0];
    }

    for &priority in &SAFETY_NET_THREAT_PRIORITIES {
        if threats.contains(&priority) {
            return priority;
        }
    }

    debug_assert!(false, "Unexpected threat");
    sn::MAX_VALUE
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    #[derive(Default)]
    struct RecordingLog {
        entries: RefCell<Vec<(String, String)>>,
    }

    impl Log for RecordingLog {
        fn d(&self, tag: &str, message: &str) {
            self.entries
                .borrow_mut()
                .push((tag.to_string(), message.to_string()));
        }
    }

    #[test]
    fn constants_match_original_values_and_order() {
        assert_eq!(
            [
                sn::UNWANTED_SOFTWARE,
                sn::POTENTIALLY_HARMFUL_APPLICATION,
                sn::SOCIAL_ENGINEERING,
                sn::SUBRESOURCE_FILTER,
                sn::BILLING,
                sn::CSD_ALLOWLIST,
                sn::MAX_VALUE,
            ],
            [3, 4, 5, 13, 15, 16, 17]
        );
        assert_eq!(
            [
                safe_browsing_java_response_status::SUCCESS_WITH_LOCAL_BLOCKLIST,
                safe_browsing_java_response_status::SUCCESS_WITH_REAL_TIME,
                safe_browsing_java_response_status::SUCCESS_FALLBACK_REAL_TIME_TIMEOUT,
                safe_browsing_java_response_status::SUCCESS_FALLBACK_REAL_TIME_THROTTLED,
                safe_browsing_java_response_status::FAILURE_NETWORK_UNAVAILABLE,
                safe_browsing_java_response_status::FAILURE_BLOCK_LIST_UNAVAILABLE,
                safe_browsing_java_response_status::FAILURE_INVALID_URL,
            ],
            [0, 1, 2, 3, 4, 5, 6]
        );
        assert_eq!(
            [
                sb::NO_THREAT,
                sb::SOCIAL_ENGINEERING,
                sb::UNWANTED_SOFTWARE,
                sb::POTENTIALLY_HARMFUL_APPLICATION,
                sb::BILLING,
                sb::ABUSIVE_EXPERIENCE_VIOLATION,
                sb::BETTER_ADS_VIOLATION,
            ],
            [0, 2, 3, 4, 15, 20, 21]
        );
        assert_eq!(TAG, "BraveSBUtils");
    }

    #[test]
    fn safe_browsing_to_safety_net_all_branches() {
        let log = RecordingLog::default();
        assert_eq!(
            safe_browsing_to_safety_net_threat_types(
                &[
                    sb::NO_THREAT,
                    sb::SOCIAL_ENGINEERING,
                    sb::UNWANTED_SOFTWARE,
                    sb::POTENTIALLY_HARMFUL_APPLICATION,
                    sb::BILLING,
                    sb::ABUSIVE_EXPERIENCE_VIOLATION,
                    sb::BETTER_ADS_VIOLATION,
                ],
                &log,
            ),
            [0, 5, 3, 4, 15, 13, 13]
        );
        assert!(log.entries.borrow().is_empty());
    }

    #[test]
    fn safe_browsing_to_safety_net_unknown_dropped_and_logged() {
        let log = RecordingLog::default();
        assert_eq!(
            safe_browsing_to_safety_net_threat_types(&[99, sb::BILLING, -1], &log),
            [15]
        );
        assert_eq!(
            *log.entries.borrow(),
            vec![
                (
                    "BraveSBUtils".to_string(),
                    "safeBrowsingToSafetyNetJavaThreatType: unexpected \
                     safeBrowsingThreatType=99"
                        .to_string(),
                ),
                (
                    "BraveSBUtils".to_string(),
                    "safeBrowsingToSafetyNetJavaThreatType: unexpected \
                     safeBrowsingThreatType=-1"
                        .to_string(),
                ),
            ]
        );
        assert_eq!(
            safe_browsing_to_safety_net_threat_types(&[], &log),
            Vec::<i32>::new()
        );
    }

    #[test]
    fn safety_net_to_safe_browsing_all_branches() {
        let log = RecordingLog::default();
        for (input, expected) in [
            (sn::BILLING, sb::BILLING),
            (sn::SUBRESOURCE_FILTER, sb::NO_THREAT),
            (sn::SOCIAL_ENGINEERING, sb::SOCIAL_ENGINEERING),
            (
                sn::POTENTIALLY_HARMFUL_APPLICATION,
                sb::POTENTIALLY_HARMFUL_APPLICATION,
            ),
            (sn::UNWANTED_SOFTWARE, sb::UNWANTED_SOFTWARE),
            (sn::CSD_ALLOWLIST, sb::NO_THREAT),
            // MAX_VALUE نفسه يقع في default في الأصل.
            (sn::MAX_VALUE, sb::NO_THREAT),
            (0, sb::NO_THREAT),
            (99, sb::NO_THREAT),
        ] {
            assert_eq!(
                safety_net_to_safe_browsing_java_threat_type(input, &log),
                expected,
                "input {input}"
            );
        }
        assert_eq!(log.entries.borrow().len(), 3);
        assert_eq!(
            log.entries.borrow()[0].1,
            "safetyNetToSafeBrowsingJavaThreatType: unexpected \
             safetyNetThreatType=17"
        );
    }

    #[test]
    fn highest_priority_empty_single_and_order() {
        assert_eq!(get_highest_priority_threat(&[]), sn::MAX_VALUE);
        // عنصر واحد يعاد كما هو ولو خارج الجدول، كما الأصل.
        assert_eq!(get_highest_priority_threat(&[99]), 99);
        assert_eq!(
            SAFETY_NET_THREAT_PRIORITIES,
            [
                sn::SOCIAL_ENGINEERING,
                sn::POTENTIALLY_HARMFUL_APPLICATION,
                sn::BILLING,
                sn::UNWANTED_SOFTWARE,
                sn::SUBRESOURCE_FILTER,
                sn::CSD_ALLOWLIST,
                sn::MAX_VALUE,
            ]
        );
        assert_eq!(
            get_highest_priority_threat(&[sn::CSD_ALLOWLIST, sn::UNWANTED_SOFTWARE]),
            sn::UNWANTED_SOFTWARE
        );
        assert_eq!(
            get_highest_priority_threat(&[sn::BILLING, sn::SOCIAL_ENGINEERING]),
            sn::SOCIAL_ENGINEERING
        );
        assert_eq!(
            get_highest_priority_threat(&[sn::MAX_VALUE, sn::SUBRESOURCE_FILTER]),
            sn::SUBRESOURCE_FILTER
        );
    }

    // في debug يقابل `assert false` في Java إيقافًا فوريًا؛
    // في release يعيد MAX_VALUE كما الأصل بلا تأكيدات.
    #[cfg(debug_assertions)]
    #[test]
    #[should_panic(expected = "Unexpected threat")]
    fn highest_priority_unknown_threats_debug_assert() {
        let _ = get_highest_priority_threat(&[98, 99]);
    }

    #[cfg(not(debug_assertions))]
    #[test]
    fn highest_priority_unknown_threats_release_max_value() {
        assert_eq!(get_highest_priority_threat(&[98, 99]), sn::MAX_VALUE);
    }
}
