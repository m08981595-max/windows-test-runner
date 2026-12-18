// Copyright (c) 2026 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! خدمة مُبلّغ أخطاء PSST — ترجمة حرفية إلى Rust من brave-core
//! (MPL 2.0)، commit `94b90e57081f23ad4fed2e803cd5f06a5708a85b`
//! (1.104.1)، الملفات:
//! - `components/psst/core/browser/psst_reporter_service.h`
//! - `components/psst/core/browser/psst_reporter_service.cc`
//! - اختباراتها `psst_reporter_service_unittest.cc` منعكسة أسفل
//!   الملف بنفس البيانات والترتيب.
//!
//! حدود بأسماء الأصل بلا تنفيذ مخترع (عيب PSST-09):
//! `base::SequencedTaskRunner::PostTask` للنداء الراجع عند عدم
//! الإبلاغ يُنفذ هنا مباشرة بنفس القرار، و
//! `version_info::GetBraveVersionWithoutChromiumMajorVersion()`
//! يصل كمدخل منشئ. موضعا إيقاف فوري كما الأصل (SPEC بندا
//! 19/20): `CHECK(channel_name_callback_)` و
//! `CHECK(component_version_callback_)` في المنشئ — الخدمة لا
//! تُبنى إلا بالنداءين، فالفرعان مستحيلان إلا ببرمجة خاطئة،
//! ويقابلهما `panic!` باختبارَي should_panic. غياب المهام
//! الفاشلة خطأ عادي بلا إيقاف كما الأصل.

use crate::bounds::ListValue;
use crate::psst_report_uploader::PsstErrorReportUploader;
use crate::psst_script_responses::PolicyTask;

/// `struct PolicyTaskCompare` — تعليق الأصل: يرتب PolicyTasks
/// بالـuid حتى تُزال مكرراتها في flat_set.
pub struct PolicyTaskCompare;

impl PolicyTaskCompare {
    /// `operator()(lhs, rhs)`: `lhs.uid < rhs.uid`.
    pub fn compare(&self, lhs: &PolicyTask, rhs: &PolicyTask) -> bool {
        lhs.uid < rhs.uid
    }
}

/// `using PolicyTasksSet = base::flat_set<PolicyTask,
/// PolicyTaskCompare>`: مرتبة بالـuid، وإدخال مكافئ قائم لا
/// يستبدله كما flat_set.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PolicyTasksSet {
    tasks: Vec<PolicyTask>,
}

impl PolicyTasksSet {
    pub fn new() -> Self {
        Self::default()
    }

    /// `flat_set::insert`: يعيد هل أُدخل فعلًا.
    pub fn insert(&mut self, task: PolicyTask) -> bool {
        match self
            .tasks
            .binary_search_by(|probe| probe.uid.cmp(&task.uid))
        {
            Ok(_) => false,
            Err(position) => {
                self.tasks.insert(position, task);
                true
            }
        }
    }

    pub fn is_empty(&self) -> bool {
        self.tasks.is_empty()
    }

    pub fn len(&self) -> usize {
        self.tasks.len()
    }

    pub fn iter(&self) -> std::slice::Iter<'_, PolicyTask> {
        self.tasks.iter()
    }
}

impl<'a> IntoIterator for &'a PolicyTasksSet {
    type Item = &'a PolicyTask;
    type IntoIter = std::slice::Iter<'a, PolicyTask>;

    fn into_iter(self) -> Self::IntoIter {
        self.tasks.iter()
    }
}

/// `using OnSubmitPsstErrorsReportCallback =
/// base::OnceCallback<void()>`.
pub type OnSubmitPsstErrorsReportCallback = Box<dyn FnOnce()>;

/// `using ComponentVersionCallback` — تعليق الأصل: يعيد إصدار
/// مكوّن PSST المثبت، أو nullopt إن لم يوجد.
pub type ComponentVersionCallback = Box<dyn Fn() -> Option<String>>;

/// `using ChannelNameCallback` — تعليق الأصل: يعيد اسم قناة
/// الإصدار الحالية (مثل "stable" و"beta").
pub type ChannelNameCallback = Box<dyn Fn() -> String>;

/// `class PsstReporterService : public KeyedService` بحقوله
/// بترتيب الأصل، ومدخل حدّي لإصدار Brave.
pub struct PsstReporterService {
    channel_name_callback: ChannelNameCallback,
    component_version_callback: ComponentVersionCallback,
    report_uploader: Box<dyn PsstErrorReportUploader>,
    brave_version: String,
}

impl PsstReporterService {
    /// المنشئ في `psst_reporter_service.cc` بفحصيه بترتيبهما.
    /// `brave_version` مدخل حدّي مقابل
    /// `version_info::GetBraveVersionWithoutChromiumMajorVersion()`.
    pub fn new(
        channel_name_callback: Option<ChannelNameCallback>,
        component_version_callback: Option<ComponentVersionCallback>,
        report_uploader: Box<dyn PsstErrorReportUploader>,
        brave_version: String,
    ) -> Self {
        // CHECK(channel_name_callback_) في الأصل: لا تُبنى الخدمة
        // إلا بالنداء، فالغياب برمجة خاطئة مستحيلة.
        let Some(channel_name_callback) = channel_name_callback else {
            panic!("CHECK failed: channel_name_callback_");
        };
        // CHECK(component_version_callback_) بنفس الاستحالة.
        let Some(component_version_callback) = component_version_callback else {
            panic!("CHECK failed: component_version_callback_");
        };
        Self {
            channel_name_callback,
            component_version_callback,
            report_uploader,
            brave_version,
        }
    }

    /// `SubmitPsstErrorsReport(failed_policy_tasks,
    /// script_version, callback)` بفروع
    /// `psst_reporter_service.cc` وترتيبها.
    pub fn submit_psst_errors_report(
        &mut self,
        failed_policy_tasks: Option<PolicyTasksSet>,
        script_version: i32,
        callback: OnSubmitPsstErrorsReportCallback,
    ) {
        let Some(failed_policy_tasks) = failed_policy_tasks else {
            // الأصل: PostTask على SequencedTaskRunner الحالي.
            callback();
            return;
        };
        if failed_policy_tasks.is_empty() {
            callback();
            return;
        }

        let brave_version = self.brave_version.clone();
        let channel = Some((self.channel_name_callback)());
        let psst_component_version = (self.component_version_callback)();

        let mut failed_tasks = ListValue::new();
        for task in &failed_policy_tasks {
            if task.error_description.is_some() {
                failed_tasks.push(task.to_value());
            }
        }

        if failed_tasks.is_empty() {
            // Nothing to report
            callback();
            return;
        }

        self.report_uploader.upload(
            psst_component_version,
            script_version,
            &brave_version,
            channel,
            failed_tasks,
            callback,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;

    type UploadCall = (Option<String>, i32, String, Option<String>, ListValue);

    /// مقابل MockPsstErrorReportUploader في اختبار الأصل.
    #[derive(Default)]
    struct MockPsstErrorReportUploader {
        calls: Rc<RefCell<Vec<UploadCall>>>,
    }

    impl PsstErrorReportUploader for MockPsstErrorReportUploader {
        fn upload(
            &mut self,
            psst_component_version: Option<String>,
            script_version: i32,
            brave_version: &str,
            channel: Option<String>,
            failed_tasks: ListValue,
            callback: Box<dyn FnOnce()>,
        ) {
            self.calls.borrow_mut().push((
                psst_component_version,
                script_version,
                brave_version.to_string(),
                channel,
                failed_tasks,
            ));
            callback();
        }
    }

    fn make_policy_task(
        uid: &str,
        url: &str,
        description: &str,
        error_description: Option<&str>,
    ) -> PolicyTask {
        PolicyTask {
            uid: uid.to_string(),
            url: url.to_string(),
            description: description.to_string(),
            error_description: error_description.map(str::to_string),
        }
    }

    /// إصدار Brave المتوقع حدّي في الاختبارات؛ الأصل يقرأه من
    /// version_info ويقارن به.
    const EXPECTED_BRAVE_VERSION: &str = "1.104.1";

    fn create_service_predefined_callbacks(
        component_version: Option<&str>,
        channel_name: &str,
        uploader: MockPsstErrorReportUploader,
    ) -> PsstReporterService {
        let component_version = component_version.map(str::to_string);
        let channel_name = channel_name.to_string();
        PsstReporterService::new(
            Some(Box::new(move || channel_name.clone())),
            Some(Box::new(move || component_version.clone())),
            Box::new(uploader),
            EXPECTED_BRAVE_VERSION.to_string(),
        )
    }

    /// `TEST_F(PsstReporterServiceUnitTest,
    /// NoFailedTasksSkipsUploadAndRunsCallback)`.
    #[test]
    fn no_failed_tasks_skips_upload_and_runs_callback() {
        let calls = Rc::new(RefCell::new(Vec::new()));
        let uploader = MockPsstErrorReportUploader {
            calls: Rc::clone(&calls),
        };
        let mut service = create_service_predefined_callbacks(Some("1"), "test", uploader);

        let callback_calls = Rc::new(RefCell::new(0));
        let captured = Rc::clone(&callback_calls);
        service.submit_psst_errors_report(
            None,
            1,
            Box::new(move || {
                *captured.borrow_mut() += 1;
            }),
        );
        assert_eq!(*callback_calls.borrow(), 1);
        assert!(calls.borrow().is_empty());
    }

    /// `TEST_F(PsstReporterServiceUnitTest,
    /// EmptyFailedTasksSkipsUploadAndRunsCallback)`.
    #[test]
    fn empty_failed_tasks_skips_upload_and_runs_callback() {
        let calls = Rc::new(RefCell::new(Vec::new()));
        let uploader = MockPsstErrorReportUploader {
            calls: Rc::clone(&calls),
        };
        let mut service = create_service_predefined_callbacks(Some("1"), "test", uploader);

        let callback_calls = Rc::new(RefCell::new(0));
        let captured = Rc::clone(&callback_calls);
        service.submit_psst_errors_report(
            Some(PolicyTasksSet::new()),
            1,
            Box::new(move || {
                *captured.borrow_mut() += 1;
            }),
        );
        assert_eq!(*callback_calls.borrow(), 1);
        assert!(calls.borrow().is_empty());
    }

    /// `TEST_F(PsstReporterServiceUnitTest,
    /// FailedTasksUploadMatchedComponentVersionAndSortedTasks)`.
    #[test]
    fn failed_tasks_upload_matched_component_version_and_sorted_tasks() {
        let expected_channel_name = "channel_name";
        let calls = Rc::new(RefCell::new(Vec::new()));
        let uploader = MockPsstErrorReportUploader {
            calls: Rc::clone(&calls),
        };
        let component_version = Some("1");
        let mut service =
            create_service_predefined_callbacks(component_version, expected_channel_name, uploader);

        let failed_task = make_policy_task("uid-a", "https://a.example", "task a", Some("boom"));
        let mut tasks = PolicyTasksSet::new();
        tasks.insert(make_policy_task(
            "uid-b",
            "https://b.example",
            "task b",
            None,
        ));
        tasks.insert(failed_task.clone_task());

        // Only failed tasks must be passed to uploader
        let expected_tasks = vec![failed_task.to_value()];

        let callback_calls = Rc::new(RefCell::new(0));
        let captured = Rc::clone(&callback_calls);
        service.submit_psst_errors_report(
            Some(tasks),
            42,
            Box::new(move || {
                *captured.borrow_mut() += 1;
            }),
        );
        assert_eq!(*callback_calls.borrow(), 1);
        let calls = calls.borrow();
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].0.as_deref(), component_version);
        assert_eq!(calls[0].1, 42);
        assert_eq!(calls[0].2, EXPECTED_BRAVE_VERSION);
        assert_eq!(calls[0].3.as_deref(), Some(expected_channel_name));
        assert_eq!(calls[0].4, expected_tasks);
    }

    /// `TEST_F(PsstReporterServiceUnitTest,
    /// SkipsUploadWhenNoTasksHaveErrorDescription)`.
    #[test]
    fn skips_upload_when_no_tasks_have_error_description() {
        let expected_channel_name = "channel_name";
        let calls = Rc::new(RefCell::new(Vec::new()));
        let uploader = MockPsstErrorReportUploader {
            calls: Rc::clone(&calls),
        };
        let mut service =
            create_service_predefined_callbacks(Some("1"), expected_channel_name, uploader);

        let mut tasks = PolicyTasksSet::new();
        tasks.insert(make_policy_task(
            "uid-a",
            "https://a.example",
            "task a",
            None,
        ));

        let callback_calls = Rc::new(RefCell::new(0));
        let captured = Rc::clone(&callback_calls);
        service.submit_psst_errors_report(
            Some(tasks),
            1,
            Box::new(move || {
                *captured.borrow_mut() += 1;
            }),
        );
        assert_eq!(*callback_calls.borrow(), 1);
        assert!(calls.borrow().is_empty());
    }

    /// مقابل `CHECK(channel_name_callback_)` (SPEC بندا 19/20).
    #[test]
    #[should_panic(expected = "CHECK failed: channel_name_callback_")]
    fn new_without_channel_callback_checks() {
        let _ = PsstReporterService::new(
            None,
            Some(Box::new(|| None)),
            Box::new(MockPsstErrorReportUploader::default()),
            EXPECTED_BRAVE_VERSION.to_string(),
        );
    }

    /// مقابل `CHECK(component_version_callback_)`.
    #[test]
    #[should_panic(expected = "CHECK failed: component_version_callback_")]
    fn new_without_component_version_callback_checks() {
        let _ = PsstReporterService::new(
            Some(Box::new(|| "test".to_string())),
            None,
            Box::new(MockPsstErrorReportUploader::default()),
            EXPECTED_BRAVE_VERSION.to_string(),
        );
    }
}
