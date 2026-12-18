/* Copyright (c) 2022 The Brave Authors. All rights reserved.
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this file,
 * You can obtain one at https://mozilla.org/MPL/2.0/. */

//! تعليقات حركة الشبكة — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفان بترتيب الأصل وقيمهما حرفيًا:
//! - `components/p3a/network_annotations.h`
//! - `components/p3a/network_annotations.cc` (أسماء
//!   التعليقات ونصوصها الخام كاملة كما في الأصل،
//!   ومنها ذكر brave://settings/privacy وروابط
//!   brave.com/P3A وarxiv كما وردت)
//!
//! لا اختبار أصلي مباشر لهذه الوحدة في اللقطة؛ اختبارات
//! أسفل الملف من عندنا على الأسماء والنصوص.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `net::NetworkTrafficAnnotationTag` و
//!   `net::DefineNetworkTrafficAnnotation` (Chromium
//!   `net/traffic_annotation/network_traffic_annotation.h`،
//!   ليست في اللقطة): المترجم الاسم والنص الخام فقط في
//!   [`NetworkTrafficAnnotationTag`]، وبناء الوسم
//!   الفعلي عند حد الربط. إرسال P3A نفسه لخدمة تحتاج
//!   مقابلًا عندنا (عيب صريح في وثيقة الموجة)؛ النصوص
//!   باقية حرفيًا حتى يقوم المقابل ولا تُخترع وجهة.

/// يقابل `net::NetworkTrafficAnnotationTag` بقدر ما
/// يبنيه هذا الملف: اسم التعليق ونصه الخام.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NetworkTrafficAnnotationTag {
    /// الاسم الأول في `DefineNetworkTrafficAnnotation`.
    pub name: &'static str,
    /// النص الخام الثاني كما في الأصل حرفيًا.
    pub annotation: &'static str,
}

/// يقابل `GetRandomnessRequestAnnotation()`.
pub fn get_randomness_request_annotation() -> NetworkTrafficAnnotationTag {
    NetworkTrafficAnnotationTag {
        name: "p3a_star_randomness",
        annotation: r#"
    semantics {
      sender: "Brave Privacy-Preserving Product Analytics STAR Randomness Request"
      description:
        "Requests randomness for a single analytics metric."
        "The randomness data is used to create a key for encrypting analytics data "
        "using the STAR protocol, to protect user anonymity."
        "See https://arxiv.org/abs/2109.10074 for more information."
      trigger:
        "Requests are automatically sent at intervals "
        "while Brave is running."
      data: "Anonymous usage data."
      destination: WEBSITE
    }
    policy {
      cookies_allowed: NO
      setting:
        "Users can enable or disable it in brave://settings/privacy"
       policy_exception_justification:
         "Not implemented."
    }"#,
    }
}

/// يقابل `GetRandomnessServerInfoAnnotation()`.
pub fn get_randomness_server_info_annotation() -> NetworkTrafficAnnotationTag {
    NetworkTrafficAnnotationTag {
        name: "p3a_star_server_info",
        annotation: r#"
    semantics {
      sender: "Brave Privacy-Preserving Product Analytics STAR Randomness Server Info"
      description:
        "Requests randomness server info which includes the current epoch, "
        "and time of the next epoch."
        "The randomness data is used to create a key for encrypting analytics data "
        "using the STAR protocol, to protect user anonymity."
        "See https://arxiv.org/abs/2109.10074 for more information."
      trigger:
        "Requests are automatically sent at intervals "
        "while Brave is running."
      data: "Request for randomness server info."
      destination: WEBSITE
    }
    policy {
      cookies_allowed: NO
      setting:
        "Users can enable or disable it in brave://settings/privacy"
       policy_exception_justification:
         "Not implemented."
    }"#,
    }
}

/// يقابل `GetP3AUploadAnnotation()`.
pub fn get_p3a_upload_annotation() -> NetworkTrafficAnnotationTag {
    NetworkTrafficAnnotationTag {
        name: "p3a",
        annotation: r#"
      semantics {
        sender: "Brave Privacy-Preserving Product Analytics Uploader"
        description:
          "Report of anonymized usage statistics. For more info, see "
          "https://brave.com/P3A"
        trigger:
          "Reports are automatically generated on startup and at intervals "
          "while Brave is running."
        data:
          "A base64 encoded encrypted payload with anonymized usage data."
          "Encryption is performed using STAR to protect user anonymity."
          "See https://arxiv.org/abs/2109.10074 for more information."
        destination: WEBSITE
      }
      policy {
        cookies_allowed: NO
        setting:
          "Users can enable or disable it in brave://settings/privacy"
          policy_exception_justification:
            "Not implemented."
      }"#,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn annotation_names_and_senders() {
        assert_eq!(
            get_randomness_request_annotation().name,
            "p3a_star_randomness"
        );
        assert!(get_randomness_request_annotation()
            .annotation
            .contains("Brave Privacy-Preserving Product Analytics STAR Randomness Request"));
        assert_eq!(
            get_randomness_server_info_annotation().name,
            "p3a_star_server_info"
        );
        assert!(get_randomness_server_info_annotation()
            .annotation
            .contains("STAR Randomness Server Info"));
        assert_eq!(get_p3a_upload_annotation().name, "p3a");
        assert!(get_p3a_upload_annotation()
            .annotation
            .contains("https://brave.com/P3A"));
        for tag in [
            get_randomness_request_annotation(),
            get_randomness_server_info_annotation(),
            get_p3a_upload_annotation(),
        ] {
            assert!(tag.annotation.contains("cookies_allowed: NO"));
            assert!(tag.annotation.contains("brave://settings/privacy"));
        }
    }
}
