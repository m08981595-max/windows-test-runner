// Copyright (c) 2024 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! Mock محدّث عند الطلب للاختبارات — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)، الملفات:
//! - `components/brave_component_updater/browser/mock_on_demand_updater.h`
//!   + `components/brave_component_updater/browser/mock_on_demand_updater.cc`
//!
//! في الأصل `MOCK_METHOD` من gmock للدوال الثلاث، والمنشئ يسجل
//! الـmock في `BraveOnDemandUpdater::GetInstance()` محتفظًا
//! بالسابق، والمدمّر يعيد السابق. هنا التسجيل والإعادة كما
//! الأصل، والتوقعات (expectations) تسجيل استدعاءات يفحصه
//! الاختبار — gmock نفسه ليس في اللقطة ولا يُخترع محاكاة له
//! (UPD-11). الكولباكات لا تُستدعى كما في mock الأصل الافتراضي.
//!
//! ملحوظة ترتيب: الأصل يسجل بـ`RegisterOnDemandUpdater(false,
//! this)` في المنشئ والمدمّر معًا؛ هنا القيمة نفسها، وقيمة switch
//! السماح تمرر عند الإنشاء لأن قراءة سطر الأوامر عند حد الربط.
//!
//! في الأصل هذا الملف هدف `testonly` (`test_support`) فلا يُبنى
//! في الإنتاج؛ هنا الوحدة كلها خلف `cfg(test)` أو feature
//! `test-support` (تصحيح المراجعة R4)، وبهذا لا يصل مدمّرها
//! بمسجل فارغ إلى `CHECK_IS_TEST` في بناء إنتاجي.

use std::sync::{Arc, Mutex};

use crate::brave_on_demand_updater::{BraveOnDemandUpdater, Callback, OnDemandUpdater, Priority};

/// استدعاء مسجل على الـmock، بصيغة دوال الأصل الثلاث.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MockCall {
    EnsureInstalled(String),
    OnDemandUpdate(String, Priority),
    OnDemandUpdateIds(Vec<String>, Priority),
}

#[derive(Default)]
struct MockInner {
    calls: Mutex<Vec<MockCall>>,
}

impl OnDemandUpdater for MockInner {
    fn ensure_installed(&self, id: &str, _callback: Callback) {
        // mock الأصل بلا قفل (mock_on_demand_updater.cc)؛
        // استرداد التسمم (بند 20).
        crate::lock_recovering(&self.calls).push(MockCall::EnsureInstalled(id.to_string()));
    }

    fn on_demand_update(&self, id: &str, priority: Priority, _callback: Callback) {
        // mock الأصل بلا قفل (mock_on_demand_updater.cc)؛
        // استرداد التسمم (بند 20).
        crate::lock_recovering(&self.calls)
            .push(MockCall::OnDemandUpdate(id.to_string(), priority));
    }

    fn on_demand_update_ids(&self, ids: &[String], priority: Priority, _callback: Callback) {
        // mock الأصل بلا قفل (mock_on_demand_updater.cc)؛
        // استرداد التسمم (بند 20).
        crate::lock_recovering(&self.calls)
            .push(MockCall::OnDemandUpdateIds(ids.to_vec(), priority));
    }
}

/// مقابل `brave_component_updater::MockOnDemandUpdater` في الأصل.
pub struct MockOnDemandUpdater {
    inner: Arc<MockInner>,
    prev_on_demand_updater: Option<Arc<dyn OnDemandUpdater>>,
    allow_brave_component_update_switch: bool,
}

impl MockOnDemandUpdater {
    /// مقابل المنشئ في الأصل: يسجل نفسه في المفرد العام محتفظًا
    /// بالسابق.
    pub fn new(allow_brave_component_update_switch: bool) -> Self {
        let inner = Arc::new(MockInner::default());
        let prev_on_demand_updater = BraveOnDemandUpdater::get_instance()
            .register_on_demand_updater(
                false,
                Some(Arc::clone(&inner) as Arc<dyn OnDemandUpdater>),
                allow_brave_component_update_switch,
            );
        Self {
            inner,
            prev_on_demand_updater,
            allow_brave_component_update_switch,
        }
    }

    /// الاستدعاءات المسجلة بترتيب حدوثها (بديل فحص gmock).
    pub fn calls(&self) -> Vec<MockCall> {
        crate::lock_recovering(&self.inner.calls).clone()
    }
}

impl Drop for MockOnDemandUpdater {
    /// مقابل المدمّر في الأصل: يعيد السابق إلى المفرد العام.
    fn drop(&mut self) {
        BraveOnDemandUpdater::get_instance().register_on_demand_updater(
            false,
            self.prev_on_demand_updater.take(),
            self.allow_brave_component_update_switch,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::brave_on_demand_updater::do_nothing_callback;
    use std::sync::Mutex as StdMutex;

    // المفرد العام مشترك بين اختبارات العملية؛ هذا القفل يسلسل
    // اختبارات الـmock وحدها لأنها الوحيدة التي تلمسه هنا.
    static GLOBAL_LOCK: StdMutex<()> = StdMutex::new(());

    #[test]
    fn mock_registers_itself_and_restores_previous_on_drop() {
        let _guard = GLOBAL_LOCK.lock().unwrap();
        {
            let mock = MockOnDemandUpdater::new(false);
            BraveOnDemandUpdater::get_instance().ensure_installed("id1", do_nothing_callback());
            BraveOnDemandUpdater::get_instance().on_demand_update(
                "id1",
                Priority::FOREGROUND,
                do_nothing_callback(),
            );
            BraveOnDemandUpdater::get_instance().on_demand_update_ids(
                &["id1".to_string(), "id2".to_string()],
                Priority::FOREGROUND,
                do_nothing_callback(),
            );
            assert_eq!(
                mock.calls(),
                vec![
                    MockCall::EnsureInstalled("id1".to_string()),
                    MockCall::OnDemandUpdate("id1".to_string(), Priority::FOREGROUND),
                    MockCall::OnDemandUpdateIds(
                        vec!["id1".to_string(), "id2".to_string()],
                        Priority::FOREGROUND
                    ),
                ]
            );
        }
        // بعد التدمير أُعيد السابق (فارغ هنا): التسجيل التالي يرجع
        // فارغًا، ثم نعيد الحالة كما كانت.
        let previous =
            BraveOnDemandUpdater::get_instance().register_on_demand_updater(false, None, false);
        assert!(previous.is_none());
    }

    #[test]
    fn poisoned_mock_lock_recovers_like_lockless_original() {
        // بند 20: mock الأصل بلا قفل، فالتسمم لا يوقف التسجيل
        // ولا قراءة الاستدعاءات.
        let inner = MockInner::default();
        let poisoned = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _guard = inner.calls.lock().unwrap();
            panic!("poison the lock");
        }));
        assert!(poisoned.is_err());
        assert!(inner.calls.is_poisoned());
        inner.ensure_installed("id1", do_nothing_callback());
        inner.on_demand_update("id2", Priority::FOREGROUND, do_nothing_callback());
        inner.on_demand_update_ids(
            &["id3".to_string()],
            Priority::FOREGROUND,
            do_nothing_callback(),
        );
        assert_eq!(
            crate::lock_recovering(&inner.calls).as_slice(),
            [
                MockCall::EnsureInstalled("id1".to_string()),
                MockCall::OnDemandUpdate("id2".to_string(), Priority::FOREGROUND),
                MockCall::OnDemandUpdateIds(vec!["id3".to_string()], Priority::FOREGROUND),
            ]
        );
    }
}
