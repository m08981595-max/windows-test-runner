/* Copyright (c) 2019 The Brave Authors. All rights reserved.
 * Copyright (c) 2022 The Brave Authors. All rights reserved.
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this file,
 * You can obtain one at https://mozilla.org/MPL/2.0/. */

//! رافع P3A — ترجمة حرفية جزئية إلى Rust من brave-core
//! (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفان بترتيب الأصل وقيمهما وفروعهما حرفيًا:
//! - `components/p3a/uploader.h` (ثابتا نوع الرفع)
//! - `components/p3a/uploader.cc` (أسماء الترويسات
//!   وقيمها وبناء رابط الرفع وقرار فرع البناء الرسمي/
//!   غير الرسمي قبل الإرسال)
//! - ثابتا العتبة من `components/p3a/constellation_helper.h`
//!   كما يستعملهما هذا الملف فقط.
//!
//! لا اختبار أصلي مباشر لهذه الوحدة في اللقطة؛ اختبارات
//! أسفل الملف من عندنا على الثوابت والفروع.
//!
//! ## ما لم يُترجم (عيوب مطابقة صريحة)
//! - إرسال P3A لخدمة سيرفر: الثوابت والمسارات
//!   والترويسات حرفية هنا، والخدمة تحتاج مقابلًا عندنا
//!   — عيب صريح لا حذف ولا نسخ وجهة صامتًا في التنفيذ.
//!   لا طلب شبكة يخرج من هذه الوحدة.
//! - `network::SharedURLLoaderFactory` و
//!   `network::SimpleURLLoader` و`ResourceRequest`
//!   (Chromium `services/network/`، ليست في اللقطة):
//!   بناء الطلب (`POST` و`CredentialsMode::kOmit` وجسم
//!   `text/plain` و`DownloadHeadersOnly`) ورد النداء
//!   `OnUploadComplete` بفروعه (`response_code = -1`
//!   بلا ترويسات، و`is_ok` من `NetError() == net::OK`)
//!   عند حد الربط بالشبكة؛ المترجم هنا قرار ما قبل
//!   الإرسال فقط.
//! - `GURL` (Chromium `url/`، ليست في اللقطة): الرابط
//!   نص مركب كما `base::StrCat` في الأصل، وفحص
//!   الفراغ/المخطط حد مبسط كما في
//!   [`crate::p3a_config`].
//!
//! ## بند 19 — `CHECK` تحت `OFFICIAL_BUILD`
//! يفحص الأصل
//! `CHECK(!resource_request->url.is_empty() &&
//! resource_request->url.SchemeIsHTTPOrHTTPS())` في
//! البناء الرسمي، ففشله كسر ثابت إعداد لا خطأ عادي.
//! محفوظ إيقافًا فوريًا `panic!` باختبار `should_panic`
//! أسفل الملف. في غير الرسمي فرع الأصل نفسه بلا
//! إيقاف: رابط فارغ يُتجاهل ويُبلَّغ نجاحًا
//! (`upload_callback_.Run(true, 0, log_type)`)، وهو
//! قرار [`UploadDecision::IgnoreEmptyUrlAsSuccess`]
//! هنا ولا يُوسَّع الإيقاف إليه.

use crate::metric_log_type::{metric_log_type_to_string, MetricLogType};
use crate::p3a_config::P3AConfig;

/// يقابل `kP3AUploadType`.
pub const K_P3A_UPLOAD_TYPE: &str = "p3a";
/// يقابل `kP3ACreativeUploadType`.
pub const K_P3A_CREATIVE_UPLOAD_TYPE: &str = "p3a_creative";

const K_BRAVE_P3A_HEADER: &str = "X-Brave-P3A";
const K_BRAVE_P3A_VERSION_HEADER: &str = "Brave-P3A-Version";
const K_BRAVE_P3A_CONSTELLATION_THRESHOLD_HEADER: &str = "Brave-P3A-Constellation-Threshold";

const K_CURRENT_P3A_VERSION_VALUE: usize = 3;

/// يقابل `kConstellationDefaultThreshold` من
/// `components/p3a/constellation_helper.h`.
pub const K_CONSTELLATION_DEFAULT_THRESHOLD: usize = 50;
/// يقابل `kNebulaThreshold` من
/// `components/p3a/constellation_helper.h`.
pub const K_NEBULA_THRESHOLD: usize = 20;

/// يقابل `GetConstellationUploadURL(config, log_type,
/// upload_type)` في النطاق المجهول بفرعه وتركيبه كما
/// الأصل؛ `GURL` عند حد الربط (انظر رأس الملف).
pub fn get_constellation_upload_url(
    config: &P3AConfig,
    log_type: MetricLogType,
    upload_type: &str,
) -> String {
    let path = if upload_type == K_P3A_CREATIVE_UPLOAD_TYPE {
        "creative"
    } else {
        metric_log_type_to_string(log_type)
    };
    format!("{}/{}", config.p3a_constellation_upload_host, path)
}

/// يقابل `resource_request->method = "POST"` في
/// `UploadLog`.
pub const K_UPLOAD_METHOD: &str = "POST";
/// يقابل جسم `AttachStringForUpload(data, "text/plain")`
/// في `UploadLog`.
pub const K_UPLOAD_CONTENT_TYPE: &str = "text/plain";
/// يقابل `CredentialsMode::kOmit` في `UploadLog` باسمه
/// في الأصل؛ بناء الطلب عند حد الشبكة.
pub const K_UPLOAD_CREDENTIALS_MODE: &str = "kOmit";

/// يقابل قرار `OnUploadComplete(log_type, headers)`
/// بقدر رد النداء: `response_code` هو `-1` بلا ترويسات
/// وإلا كودها، و`is_ok` من `NetError() == net::OK`،
/// وترتيب الوسائط كما `upload_callback_.Run(is_ok,
/// response_code, log_type)` بعد حذف الـloader من
/// الخريطة في الأصل.
pub fn on_upload_complete(
    log_type: MetricLogType,
    headers_response_code: Option<i32>,
    net_error_is_ok: bool,
) -> (bool, i32, MetricLogType) {
    let response_code = headers_response_code.unwrap_or(-1);
    let is_ok = net_error_is_ok;
    (is_ok, response_code, log_type)
}

/// ترويسات طلب الرفع بترتيب وضعها في `UploadLog` في
/// الأصل: الإصدار ثم العتبة ثم `X-Brave-P3A: ?1`.
pub fn upload_headers(is_nebula: bool) -> [(&'static str, String); 3] {
    let threshold = if is_nebula {
        K_NEBULA_THRESHOLD
    } else {
        K_CONSTELLATION_DEFAULT_THRESHOLD
    };
    [
        (
            K_BRAVE_P3A_VERSION_HEADER,
            K_CURRENT_P3A_VERSION_VALUE.to_string(),
        ),
        (
            K_BRAVE_P3A_CONSTELLATION_THRESHOLD_HEADER,
            threshold.to_string(),
        ),
        (K_BRAVE_P3A_HEADER, "?1".to_string()),
    ]
}

/// قرار ما قبل الإرسال في `UploadLog` بعد بناء الرابط
/// والترويسات، بفرعي البناء الرسمي وغير الرسمي في
/// الأصل.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UploadDecision {
    /// متابعة بناء الطلب وإرساله عند حد الشبكة.
    Proceed,
    /// If the upload URL is empty, ignore the request and act as if it
    /// succeeded.
    /// يقابل `upload_callback_.Run(true, 0, log_type)` في
    /// غير البناء الرسمي.
    IgnoreEmptyUrlAsSuccess,
}

/// يقابل فرع `OFFICIAL_BUILD` في `UploadLog`؛ انظر
/// بند 19 في رأس الملف.
pub fn upload_decision(url: &str, official_build: bool) -> UploadDecision {
    if official_build {
        // فحص الأصل حرفيًا: غير فارغ ومخططه http/https
        // فقط، بلا شرط مضيف أو صلاحية كاملة (ذلك فحص
        // p3a_config المختلف). GURL يطبّع حالة المخطط.
        let scheme_is_http_or_https = url.split_once(':').is_some_and(|(scheme, _)| {
            scheme.eq_ignore_ascii_case("http") || scheme.eq_ignore_ascii_case("https")
        });
        assert!(
            !url.is_empty() && scheme_is_http_or_https,
            "CHECK failed: !url.is_empty() && url.SchemeIsHTTPOrHTTPS()"
        );
        UploadDecision::Proceed
    } else if url.is_empty() {
        UploadDecision::IgnoreEmptyUrlAsSuccess
    } else {
        UploadDecision::Proceed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::p3a_config::ServicesDomain;

    struct FakeServicesDomain;

    impl ServicesDomain for FakeServicesDomain {
        fn get_services_domain(&self, prefix: &str) -> String {
            format!("{prefix}.example.invalid")
        }
    }

    #[test]
    fn upload_types_and_url_paths() {
        assert_eq!(K_P3A_UPLOAD_TYPE, "p3a");
        assert_eq!(K_P3A_CREATIVE_UPLOAD_TYPE, "p3a_creative");
        let config = P3AConfig::new(&FakeServicesDomain, false);
        assert_eq!(
            get_constellation_upload_url(&config, MetricLogType::KSlow, K_P3A_UPLOAD_TYPE),
            "https://collector.bsg.example.invalid/slow"
        );
        assert_eq!(
            get_constellation_upload_url(&config, MetricLogType::KTypical, K_P3A_UPLOAD_TYPE),
            "https://collector.bsg.example.invalid/typical"
        );
        assert_eq!(
            get_constellation_upload_url(&config, MetricLogType::KExpress, K_P3A_UPLOAD_TYPE),
            "https://collector.bsg.example.invalid/express"
        );
        assert_eq!(
            get_constellation_upload_url(
                &config,
                MetricLogType::KExpress,
                K_P3A_CREATIVE_UPLOAD_TYPE
            ),
            "https://collector.bsg.example.invalid/creative"
        );
    }

    #[test]
    fn headers_in_original_order() {
        assert_eq!(
            upload_headers(false),
            [
                ("Brave-P3A-Version", "3".to_string()),
                ("Brave-P3A-Constellation-Threshold", "50".to_string()),
                ("X-Brave-P3A", "?1".to_string()),
            ]
        );
        assert_eq!(
            upload_headers(true)[1],
            ("Brave-P3A-Constellation-Threshold", "20".to_string())
        );
    }

    #[test]
    #[should_panic]
    fn official_build_empty_url_panics() {
        // بند 19: CHECK تحت OFFICIAL_BUILD إيقاف فوري.
        upload_decision("", true);
    }

    #[test]
    fn non_official_empty_url_ignored_as_success() {
        assert_eq!(
            upload_decision("", false),
            UploadDecision::IgnoreEmptyUrlAsSuccess
        );
        assert_eq!(
            upload_decision("https://example.invalid/slow", false),
            UploadDecision::Proceed
        );
        assert_eq!(
            upload_decision("https://example.invalid/slow", true),
            UploadDecision::Proceed
        );
    }
    #[test]
    fn official_check_is_scheme_only_as_original() {
        // مراجعة 6: CHECK الأصل لا يشترط مضيفًا، فمخطط
        // https بلا مضيف يمر كما في الأصل، وحالة المخطط
        // الكبيرة يطبّعها GURL.
        assert_eq!(
            upload_decision("https:///slow", true),
            UploadDecision::Proceed
        );
        assert_eq!(
            upload_decision("HTTPS://example.invalid/slow", true),
            UploadDecision::Proceed
        );
        assert_eq!(K_UPLOAD_METHOD, "POST");
        assert_eq!(K_UPLOAD_CONTENT_TYPE, "text/plain");
        assert_eq!(K_UPLOAD_CREDENTIALS_MODE, "kOmit");
    }

    #[test]
    #[should_panic]
    fn official_build_non_http_scheme_panics() {
        upload_decision("ftp://example.invalid/slow", true);
    }

    #[test]
    fn on_upload_complete_decision() {
        assert_eq!(
            on_upload_complete(MetricLogType::KTypical, None, true),
            (true, -1, MetricLogType::KTypical)
        );
        assert_eq!(
            on_upload_complete(MetricLogType::KSlow, Some(500), false),
            (false, 500, MetricLogType::KSlow)
        );
    }
}
