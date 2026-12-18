// Copyright (c) 2026 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! رافع تقرير أخطاء PSST — ترجمة حرفية إلى Rust من brave-core
//! (MPL 2.0)، commit `94b90e57081f23ad4fed2e803cd5f06a5708a85b`
//! (1.104.1)، الملفات:
//! - `components/psst/core/browser/psst_report_uploader.h`
//! - `components/psst/core/browser/psst_report_uploader.cc`
//!
//! لا اختبارات أصلية لهذه الوحدة؛ اختبارات أسفل الملف لقراراتها.
//! حدود الشبكة بأسماء الأصل بلا تنفيذ مخترع (عيب PSST-09):
//! `network::SharedURLLoaderFactory` و`SimpleURLLoader` و
//! `ResourceRequest`. وجهة الإبلاغ `BUILDFLAG(
//! PSST_REPORT_ENDPOINT)` ومفتاح `brave_stats::GetAPIKey()` لا
//! يُنسخان: الوجهة سيرفر Brave ويحتاج التوأم مقابلًا عندنا
//! (SPEC بند 6، عيب PSST-07)، فيصلان مدخلين من الخارج ولا وجهة
//! افتراضية هنا إطلاقًا. نص `NetworkTrafficAnnotationTag` حرفي
//! كما الأصل ومراجعته لهويتنا ضمن عيب PSST-07.
//!
//! مواضع DCHECK كما الأصل (SPEC بندا 19/20):
//! `DCHECK_CALLED_ON_VALID_SEQUENCE` في `Upload` و
//! `CreateAndStartURLLoader` يقابله `debug_assert!` على خيط
//! الإنشاء، بلا أثر في release؛ موضع `OnSimpleURLLoaderComplete`
//! لا يحمله النداء الراجع الحدّي (عيب PSST-14).

use std::thread::ThreadId;

use crate::bounds::{write_json, DictValue, ListValue, Value};

/// `kJsonContentType` في الـnamespace المجهول.
const K_JSON_CONTENT_TYPE: &str = "application/json";
const K_CHANNEL_FIELD: &str = "channel";
const K_VERSION_FIELD: &str = "version";
const K_PSST_CRX_COMPONENT_VERSION_FIELD: &str = "psst_crx_component_version";
const K_PSST_SCRIPT_VERSION_FIELD: &str = "psst_script_version";
const K_FAILED_TASKS_FIELD: &str = "failed_tasks";
const K_API_KEY_FIELD: &str = "api_key";
const K_NOT_AVAILABLE: &str = "n/a";

/// `network::mojom::CredentialsMode::kOmit` حدّيًا.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CredentialsMode {
    KOmit,
}

/// `net::LOAD_BYPASS_CACHE | net::LOAD_DISABLE_CACHE` حدّيًا
/// بالأسماء لا بقيم Chromium العددية.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LoadFlags {
    pub bypass_cache: bool,
    pub disable_cache: bool,
}

/// `network::ResourceRequest` بالحقول التي يضبطها
/// `CreateAndStartURLLoader` فقط.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResourceRequest {
    pub url: String,
    pub method: String,
    pub credentials_mode: CredentialsMode,
    pub load_flags: LoadFlags,
}

/// نص وسم حركة الشبكة حرفيًا كما `DefineNetworkTrafficAnnotation
/// ("psst_report_uploader", ...)` في الأصل؛ لا يُرسل على السلك،
/// ومراجعة هويته ضمن عيب PSST-07.
pub const TRAFFIC_ANNOTATION: &str = r#"
        semantics {
          sender: "Privacy Settings Selection for Sites Tool"
          description:
            "A user-initiated report of a website's privacy settings that
            the Privacy Settings Selection for Sites Tool couldn't apply"
          trigger:
            "The request is only triggered after the user clicks a
            button explicitly labeled to send a report."
          data: "Website where Privacy Settings Selection for Sites Tool
            failed, what step(s) failed, what the error(s) were.
            No additional user identifiers are sent."
          destination: OTHER
          destination_other: "Brave Privacy Settings Selection for Sites
            Tool Component Developers"
          last_reviewed: "2026-07-14"
          user_data {
            type: SENSITIVE_URL
          }
        }
        policy {
          cookies_allowed: NO
          policy_exception_justification:
            "Not implemented. This request is only sent when a user explicitly
            triggers it via the Privacy Settings Selection for Sites Tool
            consent dialog's 'Report a Broken PSST rules' option."
          setting:
            "Users can choose not to make this request by not sending
            the report via the tool. There's no explicit setting in the
            browser to stop this request once after the user has
            explicitly confirmed to send the failed report."
        }"#;

/// حد ربط الشبكة: `network::SharedURLLoaderFactory` مع
/// `SimpleURLLoader::Create` و`AttachStringForUpload` و
/// `DownloadToStringOfUnboundedSizeUntilCrashAndDie` مجمعة في
/// نداء واحد بأسماء الأصل في التوثيق، بلا تنفيذ مخترع. النداء
/// الراجع يتلقى جسم الرد أو `None` عند الفشل كما
/// `OnSimpleURLLoaderComplete`.
pub trait SharedUrlLoaderFactory {
    fn create_and_start_url_loader(
        &mut self,
        resource_request: ResourceRequest,
        traffic_annotation: &'static str,
        post_data: String,
        content_type: &'static str,
        callback: Box<dyn FnOnce(Option<String>)>,
    );
}

/// واجهة `PsstErrorReportUploader` الافتراضية للاختبار في الأصل
/// (`virtual Upload`): خدمة المُبلّغ تعتمد عليها.
pub trait PsstErrorReportUploader {
    /// `Upload(psst_component_version, script_version,
    /// brave_version, channel, failed_tasks, callback)`.
    fn upload(
        &mut self,
        psst_component_version: Option<String>,
        script_version: i32,
        brave_version: &str,
        channel: Option<String>,
        failed_tasks: ListValue,
        callback: Box<dyn FnOnce()>,
    );
}

/// التنفيذ الشبكي لـ`class PsstErrorReportUploader` بحقليه
/// الحدّيين: المصنع المشترك و`SEQUENCE_CHECKER`.
pub struct NetworkPsstErrorReportUploader {
    shared_url_loader_factory: Box<dyn SharedUrlLoaderFactory>,
    /// وجهة الإبلاغ مدخل بناء من الخارج؛ لا قيمة افتراضية منسوخة
    /// من سيرفر Brave (عيب PSST-07).
    report_endpoint: String,
    /// `brave_stats::GetAPIKey()` حدّي يصل من الخارج.
    api_key: String,
    sequence_checker_thread: ThreadId,
}

impl NetworkPsstErrorReportUploader {
    /// المنشئ في الأصل يأخذ المصنع فقط؛ الوجهة والمفتاح مدخلان
    /// حدّيان هنا بدل `BUILDFLAG` و`GetAPIKey` (عيب PSST-07).
    pub fn new(
        factory: Box<dyn SharedUrlLoaderFactory>,
        report_endpoint: String,
        api_key: String,
    ) -> Self {
        Self {
            shared_url_loader_factory: factory,
            report_endpoint,
            api_key,
            sequence_checker_thread: std::thread::current().id(),
        }
    }

    /// `DCHECK_CALLED_ON_VALID_SEQUENCE(sequence_checker_)`.
    fn dcheck_called_on_valid_sequence(&self) {
        debug_assert_eq!(
            std::thread::current().id(),
            self.sequence_checker_thread,
            "DCHECK_CALLED_ON_VALID_SEQUENCE(sequence_checker_)"
        );
    }

    /// `CreateAndStartURLLoader(upload_url, content_type,
    /// post_data, callback)` بقرارات `psst_report_uploader.cc`.
    fn create_and_start_url_loader(
        &mut self,
        upload_url: &str,
        content_type: &'static str,
        post_data: String,
        callback: Box<dyn FnOnce()>,
    ) {
        self.dcheck_called_on_valid_sequence();

        let resource_request = ResourceRequest {
            url: upload_url.to_string(),
            method: "POST".to_string(),
            credentials_mode: CredentialsMode::KOmit,
            load_flags: LoadFlags {
                bypass_cache: true,
                disable_cache: true,
            },
        };

        // الأصل: SimpleURLLoader::Create ثم AttachStringForUpload
        // ثم DownloadToStringOfUnboundedSizeUntilCrashAndDie
        // بنداء OnSimpleURLLoaderComplete.
        self.shared_url_loader_factory.create_and_start_url_loader(
            resource_request,
            TRAFFIC_ANNOTATION,
            post_data,
            content_type,
            Box::new(move |response_body| {
                on_simple_url_loader_complete(Some(callback), response_body);
            }),
        );
    }
}

impl PsstErrorReportUploader for NetworkPsstErrorReportUploader {
    fn upload(
        &mut self,
        psst_component_version: Option<String>,
        script_version: i32,
        brave_version: &str,
        channel: Option<String>,
        failed_tasks: ListValue,
        callback: Box<dyn FnOnce()>,
    ) {
        self.dcheck_called_on_valid_sequence();

        let upload_url = self.report_endpoint.clone();
        let mut report_details_dict = DictValue::new();

        // ترتيب الضبط كما الأصل؛ DictValue يرتب المفاتيح عند
        // الكتابة.
        report_details_dict.insert(
            K_API_KEY_FIELD.to_string(),
            Value::String(self.api_key.clone()),
        );
        report_details_dict.insert(
            K_VERSION_FIELD.to_string(),
            Value::String(brave_version.to_string()),
        );
        report_details_dict.insert(
            K_CHANNEL_FIELD.to_string(),
            Value::String(channel.unwrap_or_else(|| K_NOT_AVAILABLE.to_string())),
        );
        report_details_dict.insert(
            K_PSST_CRX_COMPONENT_VERSION_FIELD.to_string(),
            Value::String(psst_component_version.unwrap_or_else(|| K_NOT_AVAILABLE.to_string())),
        );
        report_details_dict.insert(
            K_PSST_SCRIPT_VERSION_FIELD.to_string(),
            Value::Int(script_version),
        );
        report_details_dict.insert(K_FAILED_TASKS_FIELD.to_string(), Value::List(failed_tasks));

        let report_details_json = write_json(&Value::Dict(report_details_dict));

        self.create_and_start_url_loader(
            &upload_url,
            K_JSON_CONTENT_TYPE,
            report_details_json,
            callback,
        );
    }
}

/// `OnSimpleURLLoaderComplete(callback, response_body)`: النجاح
/// وجود جسم، والفشل `LOG(WARNING)` في الأصل، والنداء الراجع
/// يعمل إن وجد. يعيد النجاح لاختبار القرار؛ DCHECK التسلسل في
/// الأصل على خيط الرافع ويقابله فحص المنشئ الحدّي هنا لأن
/// النداء الراجع لا يحمل الرافع (عيب PSST-14).
pub fn on_simple_url_loader_complete(
    callback: Option<Box<dyn FnOnce()>>,
    response_body: Option<String>,
) -> bool {
    let success = response_body.is_some();
    // الأصل: `if (callback) std::move(callback).Run();`
    // (عيب R9-PSST-04: كان النداء إلزاميًا هنا).
    if let Some(callback) = callback {
        callback();
    }
    success
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;

    type RecordedRequests = Rc<RefCell<Vec<(ResourceRequest, String, &'static str)>>>;

    #[derive(Default)]
    struct RecordingFactory {
        requests: RecordedRequests,
    }

    impl SharedUrlLoaderFactory for RecordingFactory {
        fn create_and_start_url_loader(
            &mut self,
            resource_request: ResourceRequest,
            _traffic_annotation: &'static str,
            post_data: String,
            content_type: &'static str,
            callback: Box<dyn FnOnce(Option<String>)>,
        ) {
            self.requests
                .borrow_mut()
                .push((resource_request, post_data, content_type));
            callback(Some(String::new()));
        }
    }

    /// لا اختبار أصلي؛ حقول التقرير وترتيب مفاتيح JSON وقرار
    /// الطلب كما `psst_report_uploader.cc`، والوجهة مدخل اختبار
    /// لا وجهة Brave.
    #[test]
    fn upload_builds_report_and_post_request() {
        let requests = Rc::new(RefCell::new(Vec::new()));
        let mut uploader = NetworkPsstErrorReportUploader::new(
            Box::new(RecordingFactory {
                requests: Rc::clone(&requests),
            }),
            "https://example.invalid/report".to_string(),
            "test-api-key".to_string(),
        );
        let callback_calls = Rc::new(RefCell::new(0));
        let captured = Rc::clone(&callback_calls);
        uploader.upload(
            None,
            42,
            "1.104.1",
            None,
            vec![Value::String("task".to_string())],
            Box::new(move || {
                *captured.borrow_mut() += 1;
            }),
        );
        assert_eq!(*callback_calls.borrow(), 1);
        let requests = requests.borrow();
        assert_eq!(requests.len(), 1);
        let (request, post_data, content_type) = &requests[0];
        assert_eq!(request.url, "https://example.invalid/report");
        assert_eq!(request.method, "POST");
        assert_eq!(request.credentials_mode, CredentialsMode::KOmit);
        assert!(request.load_flags.bypass_cache);
        assert!(request.load_flags.disable_cache);
        assert_eq!(*content_type, "application/json");
        assert_eq!(
            post_data,
            "{\"api_key\":\"test-api-key\",\"channel\":\"n/a\",\
             \"failed_tasks\":[\"task\"],\"psst_crx_component_version\":\"n/a\",\
             \"psst_script_version\":42,\"version\":\"1.104.1\"}"
        );
    }

    /// قرار `OnSimpleURLLoaderComplete`: جسم موجود نجاح، وغيابه
    /// فشل، والنداء يعمل في الحالين.
    #[test]
    fn on_complete_success_is_body_presence() {
        let calls = Rc::new(RefCell::new(0));
        let captured = Rc::clone(&calls);
        assert!(on_simple_url_loader_complete(
            Some(Box::new(move || {
                *captured.borrow_mut() += 1;
            })),
            Some("ok".to_string()),
        ));
        let captured = Rc::clone(&calls);
        assert!(!on_simple_url_loader_complete(
            Some(Box::new(move || {
                *captured.borrow_mut() += 1;
            })),
            None,
        ));
        // نداء غائب: لا تشغيل ولا إيقاف، كما `if (callback)`.
        assert!(on_simple_url_loader_complete(None, Some("ok".into())));
        assert_eq!(*calls.borrow(), 2);
    }
}
