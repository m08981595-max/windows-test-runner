// Copyright (c) 2020 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! تحديث المكونات عند الطلب — ترجمة حرفية إلى Rust من brave-core
//! (MPL 2.0)، commit `94b90e57081f23ad4fed2e803cd5f06a5708a85b`
//! (1.104.1)، الملفات:
//! - `components/brave_component_updater/browser/brave_on_demand_updater.h`
//!   + `components/brave_component_updater/browser/brave_on_demand_updater.cc`
//! - دليل حدّ الربط: `chromium_src/components/component_updater/component_updater_service.cc`
//!   (تجاوز Brave الذي يعرّف `NOTREACHED` في قاعدة
//!   `OnDemandUpdater` ويفحص `priority == Priority::FOREGROUND`)
//! - دليل توقيع الكولباك: `components/brave_shields/core/browser/ad_block_component_service_manager.cc`
//!   (`update_client::Error` مع `NONE` و`UPDATE_IN_PROGRESS`)
//!
//! لا اختبار أصلي لهذه الوحدة في اللقطة؛ اختبارات أسفل الملف من
//! عندنا على سلوك الأصل كما هو.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `component_updater::OnDemandUpdater` و`Callback` و`Priority`
//!   و`update_client::Error` (Chromium): حدود ربط بأسماء الأصل
//!   بالقدر الظاهر في اللقطة. قيم `Priority` العددية وقيم `Error`
//!   الكاملة ليست في اللقطة؛ الظاهر `Priority::FOREGROUND` و
//!   `Error::NONE/UPDATE_IN_PROGRESS/INVALID_ARGUMENT` فقط، فلا
//!   تُخترع بقية القيم. (UPD-10)
//! - `base::CommandLine::HasSwitch("allow-brave-component-update")`
//!   يصل كمدخل عند حد الربط. تعليق الأصل: حل مؤقت للحفاظ على سلوك
//!   اختبارات الأداء.
//! - القيمة الافتراضية للكولباك في الأصل `base::DoNothing()`؛
//!   Rust بلا وسائط افتراضية، فالمستدعي يمرر
//!   [`do_nothing_callback`] صراحة.
//! - المفرد العام `GetInstance()` (`base::NoDestructor`) ممثل
//!   بـ`OnceLock`؛ والمنشئ الخاص في الأصل يقابله [`BraveOnDemandUpdater::new`]
//!   للاختبار والحقن، والإنتاج يستعمل `get_instance`.
//!
//! ## فروع الإيقاف الفوري (بند 19)
//! - `CHECK(on_demand_updater_)` في دوال التمرير الثلاث: مستحيل
//!   الحدوث في الاستعمال الصحيح لأن التسجيل يحدث عند بدء التشغيل
//!   قبل أي طلب تحديث (وMock الاختبار يسجل نفسه)، والوصول إليه
//!   يعني خطأ برمجيًا في التهيئة؛ الأصل يوقف العملية فورًا وهنا
//!   `panic` فوري، ولا يُستبدل بلا-فعل صامت. اختبار `should_panic`
//!   أسفل الملف.
//! - `CHECK_IS_TEST()` عند تسجيل مؤشر فارغ: الأصل يوقف العملية
//!   إلا في الاختبارات (Mock يعيد السابق الفارغ عند تدميره). هنا
//!   `panic` خارج `cfg(test)` وخارج feature `test-support`
//!   (تصحيح المراجعة R4: `cfg(test)` وحده لا يصل لاختبارات
//!   الحزم المستهلكة، والـmock في الأصل هدف `testonly`)؛ داخل
//!   الاختبارات لا يوقف كما في الأصل، فلا اختبار `should_panic`
//!   لهذا الفرع ممكن داخلها — موثق لا مخفي.
//! - `DCHECK(!is_component_update_disabled())`: يقابله
//!   `debug_assert!` حرفيًا.
//! - `NOTREACHED()` في قاعدة `OnDemandUpdater` لـ`EnsureInstalled`
//!   و`OnDemandUpdate(ids)`: التنفيذ الحقيقي (`CrxUpdateService`)
//!   يتجاوزهما دائمًا، والوصول للقاعدة خطأ برمجي؛ هنا `panic`
//!   فوري في الدالتين الافتراضيتين مع اختباري `should_panic`.

use std::sync::{Arc, Mutex, OnceLock};

/// switch الأصل الداخلي `kAllowBraveComponentUpdate` حرفيًا.
/// في الأصل file-local؛ هنا عام لأن حد الربط يحتاج اسمه لتمرير
/// قيمة `HasSwitch`.
pub const ALLOW_BRAVE_COMPONENT_UPDATE_SWITCH: &str = "allow-brave-component-update";

/// مقابل `update_client::Error` (Chromium) بالقيم الظاهرة في
/// اللقطة فقط (UPD-10).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    /// مقابل `Error::NONE`.
    None,
    /// مقابل `Error::UPDATE_IN_PROGRESS`.
    UpdateInProgress,
    /// مقابل `Error::INVALID_ARGUMENT`.
    InvalidArgument,
}

/// مقابل `component_updater::Callback`
/// (`base::OnceCallback<void(update_client::Error)>` كما يشهد
/// موضع الاستعمال في ad_block_component_service_manager.cc).
pub type Callback = Box<dyn FnOnce(Error) + Send>;

/// مقابل `base::DoNothing()` كقيمة افتراضية للكولباك في الأصل.
pub fn do_nothing_callback() -> Callback {
    Box::new(|_| {})
}

/// مقابل `component_updater::OnDemandUpdater::Priority`
/// (Chromium). القيمة الظاهرة في اللقطة `FOREGROUND` فقط،
/// والمستعمل فحص المساواة بها؛ قيمتها العددية ليست في اللقطة
/// فلا تُخترع (تصحيح المراجعة R4: كان `FOREGROUND = 0` قيمة
/// مخترعة قد تساوي قيمة أخرى عند حد الربط). لذلك النوع معتم:
/// `FOREGROUND` هوية مستقلة، وأي قيمة أخرى من حد الربط تمر
/// بـ[`Priority::other`] ولا تساوي `FOREGROUND` أبدًا، وعلى حد
/// الربط أن يحوّل قيمة Chromium المقابلة لـ`FOREGROUND` إلى
/// الثابت نفسه لا إلى `other` (UPD-10).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Priority(PriorityKind);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PriorityKind {
    Foreground,
    Other(i32),
}

impl Priority {
    /// مقابل `Priority::FOREGROUND` في الأصل.
    pub const FOREGROUND: Priority = Priority(PriorityKind::Foreground);

    /// تمرير قيمة أولوية أخرى من حد ربط Chromium بلا اسم مخترع
    /// وبلا مساواة بـ`FOREGROUND`.
    pub const fn other(raw: i32) -> Self {
        Self(PriorityKind::Other(raw))
    }
}

/// حدّ ربط `component_updater::OnDemandUpdater` (Chromium) بأسماء
/// الأصل. الدالتان الافتراضيتان `NOTREACHED` في تجاوز Brave
/// (انظر رأس الملف وبند 19)؛ التنفيذ الحقيقي يتجاوزهما.
pub trait OnDemandUpdater: Send + Sync {
    /// مقابل `OnDemandUpdater::EnsureInstalled(id, callback)`؛
    /// القاعدة في الأصل `NOTREACHED()`.
    fn ensure_installed(&self, _id: &str, _callback: Callback) {
        panic!("NOTREACHED: OnDemandUpdater::EnsureInstalled base implementation");
    }

    /// مقابل `OnDemandUpdater::OnDemandUpdate(id, priority,
    /// callback)`؛ تعريفه في Chromium وليس في اللقطة، فلا افتراضي
    /// مخترع هنا (UPD-10).
    fn on_demand_update(&self, id: &str, priority: Priority, callback: Callback);

    /// مقابل `OnDemandUpdater::OnDemandUpdate(ids, priority,
    /// callback)`؛ القاعدة في الأصل `NOTREACHED()`.
    fn on_demand_update_ids(&self, _ids: &[String], _priority: Priority, _callback: Callback) {
        panic!("NOTREACHED: OnDemandUpdater::OnDemandUpdate(ids) base implementation");
    }
}

struct Inner {
    on_demand_updater: Option<Arc<dyn OnDemandUpdater>>,
    is_component_update_disabled: bool,
}

/// حساب التعطيل في `RegisterOnDemandUpdater` مستخرجًا
/// دالة نقية (MERGE2) ليفوّض له جسر shell دون نسخ
/// الصيغة أو تسجيل محدّث فارغ: التعطيل يبقى إلا إن حضر
/// switch السماح `kAllowBraveComponentUpdate`.
pub fn component_update_disabled_after_register(
    is_component_update_disabled: bool,
    allow_brave_component_update_switch: bool,
) -> bool {
    is_component_update_disabled && !allow_brave_component_update_switch
}

/// مقابل `brave_component_updater::BraveOnDemandUpdater` في
/// الأصل.
pub struct BraveOnDemandUpdater {
    inner: Mutex<Inner>,
}

impl BraveOnDemandUpdater {
    /// منشئ للاختبار والحقن؛ الأصل منشئه خاص والمفرد عبر
    /// [`BraveOnDemandUpdater::get_instance`].
    pub fn new() -> Self {
        Self {
            inner: Mutex::new(Inner {
                on_demand_updater: None,
                is_component_update_disabled: false,
            }),
        }
    }

    /// مقابل `BraveOnDemandUpdater::GetInstance()` في الأصل
    /// (`static base::NoDestructor<BraveOnDemandUpdater>`).
    pub fn get_instance() -> &'static Self {
        static INSTANCE: OnceLock<BraveOnDemandUpdater> = OnceLock::new();
        INSTANCE.get_or_init(BraveOnDemandUpdater::new)
    }

    /// مقابل `RegisterOnDemandUpdater(is_component_update_disabled,
    /// on_demand_updater)` في الأصل، بنفس الخطوات: فحص المؤشر
    /// الفارغ، حساب التعطيل مع switch السماح، وتبادل السابق
    /// وإرجاعه. `allow_brave_component_update_switch` يقابل
    /// `CommandLine::HasSwitch(kAllowBraveComponentUpdate)`.
    pub fn register_on_demand_updater(
        &self,
        is_component_update_disabled: bool,
        on_demand_updater: Option<Arc<dyn OnDemandUpdater>>,
        allow_brave_component_update_switch: bool,
    ) -> Option<Arc<dyn OnDemandUpdater>> {
        if on_demand_updater.is_none() {
            // CHECK_IS_TEST() في الأصل: إيقاف فوري إلا في
            // الاختبارات (انظر رأس الملف).
            #[cfg(not(any(test, feature = "test-support")))]
            panic!("CHECK_IS_TEST: RegisterOnDemandUpdater with null updater");
        }
        // الأصل عضوان عاديان بلا قفل
        // (brave_on_demand_updater.h:56-57)؛ استرداد التسمم
        // بدل إنهاء مخترع (بند 20، انظر lock_recovering).
        let mut inner = crate::lock_recovering(&self.inner);
        inner.is_component_update_disabled = component_update_disabled_after_register(
            is_component_update_disabled,
            allow_brave_component_update_switch,
        );
        std::mem::replace(&mut inner.on_demand_updater, on_demand_updater)
    }

    /// مقابل `is_component_update_disabled()` في الأصل.
    pub fn is_component_update_disabled(&self) -> bool {
        // بلا قفل في الأصل (brave_on_demand_updater.h:48,57)؛
        // استرداد التسمم (بند 20).
        crate::lock_recovering(&self.inner).is_component_update_disabled
    }

    fn registered_updater(&self) -> Arc<dyn OnDemandUpdater> {
        // CHECK(on_demand_updater_) في الأصل (بند 19، رأس الملف)
        // يبقى expect أسفل؛ القفل نفسه بلا مقابل في الأصل
        // فيُسترد تسممه (بند 20).
        crate::lock_recovering(&self.inner)
            .on_demand_updater
            .clone()
            .expect("CHECK failed: on_demand_updater_ is null")
    }

    /// مقابل `EnsureInstalled(id, callback)` في الأصل: تثبيت
    /// المكوّن ذي المعرّف، ولا شيء إن كان مثبتًا (تعليق الأصل).
    pub fn ensure_installed(&self, id: &str, callback: Callback) {
        let on_demand_updater = self.registered_updater();
        debug_assert!(!self.is_component_update_disabled());
        on_demand_updater.ensure_installed(id, callback);
    }

    /// مقابل `OnDemandUpdate(id, priority, callback)` في الأصل.
    pub fn on_demand_update(&self, id: &str, priority: Priority, callback: Callback) {
        let on_demand_updater = self.registered_updater();
        debug_assert!(!self.is_component_update_disabled());
        on_demand_updater.on_demand_update(id, priority, callback);
    }

    /// مقابل `OnDemandUpdate(ids, priority, callback)` في الأصل.
    pub fn on_demand_update_ids(&self, ids: &[String], priority: Priority, callback: Callback) {
        let on_demand_updater = self.registered_updater();
        debug_assert!(!self.is_component_update_disabled());
        on_demand_updater.on_demand_update_ids(ids, priority, callback);
    }
}

impl Default for BraveOnDemandUpdater {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct RecordingUpdater {
        calls: Mutex<Vec<String>>,
    }

    impl OnDemandUpdater for RecordingUpdater {
        fn ensure_installed(&self, id: &str, callback: Callback) {
            self.calls
                .lock()
                .unwrap()
                .push(format!("ensure_installed {id}"));
            callback(Error::None);
        }
        fn on_demand_update(&self, id: &str, priority: Priority, callback: Callback) {
            self.calls.lock().unwrap().push(format!(
                "on_demand_update {id} foreground={}",
                priority == Priority::FOREGROUND
            ));
            callback(Error::None);
        }
        fn on_demand_update_ids(&self, ids: &[String], priority: Priority, callback: Callback) {
            self.calls.lock().unwrap().push(format!(
                "on_demand_update_ids {} foreground={}",
                ids.join(","),
                priority == Priority::FOREGROUND
            ));
            callback(Error::None);
        }
    }

    #[test]
    fn register_returns_previous_and_forwards_calls() {
        let updater = BraveOnDemandUpdater::new();
        let recording = Arc::new(RecordingUpdater::default());
        let previous = updater.register_on_demand_updater(
            false,
            Some(Arc::clone(&recording) as Arc<dyn OnDemandUpdater>),
            false,
        );
        assert!(previous.is_none());
        assert!(!updater.is_component_update_disabled());

        updater.ensure_installed("id1", do_nothing_callback());
        updater.on_demand_update("id1", Priority::FOREGROUND, do_nothing_callback());
        updater.on_demand_update_ids(
            &["id1".to_string(), "id2".to_string()],
            Priority::FOREGROUND,
            do_nothing_callback(),
        );
        assert_eq!(
            recording.calls.lock().unwrap().as_slice(),
            [
                "ensure_installed id1".to_string(),
                "on_demand_update id1 foreground=true".to_string(),
                "on_demand_update_ids id1,id2 foreground=true".to_string(),
            ]
        );

        // تسجيل ثانٍ يرجع السابق كما std::exchange في الأصل.
        let other = Arc::new(RecordingUpdater::default());
        let previous = updater.register_on_demand_updater(
            false,
            Some(other as Arc<dyn OnDemandUpdater>),
            false,
        );
        assert!(previous.is_some());
    }

    #[test]
    fn disabled_computation_matches_original() {
        // is_component_update_disabled_ =
        //   is_component_update_disabled && !allow_switch
        for (disabled, allow_switch, expected) in [
            (false, false, false),
            (false, true, false),
            (true, false, true),
            (true, true, false),
        ] {
            let updater = BraveOnDemandUpdater::new();
            updater.register_on_demand_updater(
                disabled,
                Some(Arc::new(RecordingUpdater::default()) as Arc<dyn OnDemandUpdater>),
                allow_switch,
            );
            assert_eq!(updater.is_component_update_disabled(), expected);
        }
    }

    #[test]
    #[should_panic(expected = "CHECK failed")]
    fn ensure_installed_without_registration_stops_immediately() {
        // CHECK(on_demand_updater_) في الأصل (بند 19).
        let updater = BraveOnDemandUpdater::new();
        updater.ensure_installed("id1", do_nothing_callback());
    }

    #[test]
    #[should_panic(expected = "CHECK failed")]
    fn on_demand_update_without_registration_stops_immediately() {
        let updater = BraveOnDemandUpdater::new();
        updater.on_demand_update("id1", Priority::FOREGROUND, do_nothing_callback());
    }

    #[cfg(debug_assertions)]
    #[test]
    #[should_panic]
    fn ensure_installed_while_disabled_debug_asserts() {
        // DCHECK(!is_component_update_disabled()) في الأصل.
        let updater = BraveOnDemandUpdater::new();
        updater.register_on_demand_updater(
            true,
            Some(Arc::new(RecordingUpdater::default()) as Arc<dyn OnDemandUpdater>),
            false,
        );
        updater.ensure_installed("id1", do_nothing_callback());
    }

    struct BaseOnlyUpdater;
    impl OnDemandUpdater for BaseOnlyUpdater {
        fn on_demand_update(&self, _id: &str, _priority: Priority, _callback: Callback) {}
    }

    #[test]
    #[should_panic(expected = "NOTREACHED")]
    fn base_ensure_installed_is_notreached() {
        // NOTREACHED() في قاعدة OnDemandUpdater (بند 19).
        BaseOnlyUpdater.ensure_installed("id1", do_nothing_callback());
    }

    #[test]
    #[should_panic(expected = "NOTREACHED")]
    fn base_on_demand_update_ids_is_notreached() {
        BaseOnlyUpdater.on_demand_update_ids(
            &["id1".to_string()],
            Priority::FOREGROUND,
            do_nothing_callback(),
        );
    }

    #[test]
    fn other_priority_never_equals_foreground() {
        // قيمة FOREGROUND العددية ليست في اللقطة؛ أي قيمة خام من
        // حد الربط لا تساويه (مراجعة R4).
        assert_ne!(Priority::other(0), Priority::FOREGROUND);
        assert_ne!(Priority::other(1), Priority::FOREGROUND);
        assert_eq!(Priority::other(7), Priority::other(7));
    }

    #[test]
    fn poisoned_lock_recovers_like_lockless_original() {
        // بند 20: الأصل بلا قفل (brave_on_demand_updater.h:56-57)
        // فتسمم Mutex لا يوقف التسجيل/القراءة/التمرير.
        let updater = BraveOnDemandUpdater::new();
        let recording = Arc::new(RecordingUpdater::default());
        updater.register_on_demand_updater(
            false,
            Some(Arc::clone(&recording) as Arc<dyn OnDemandUpdater>),
            false,
        );
        let poisoned = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _guard = updater.inner.lock().unwrap();
            panic!("poison the lock");
        }));
        assert!(poisoned.is_err());
        assert!(updater.inner.is_poisoned());
        assert!(!updater.is_component_update_disabled());
        updater.ensure_installed("id1", do_nothing_callback());
        let previous = updater.register_on_demand_updater(
            true,
            Some(Arc::new(RecordingUpdater::default()) as Arc<dyn OnDemandUpdater>),
            false,
        );
        assert!(previous.is_some());
        assert!(updater.is_component_update_disabled());
        assert_eq!(
            recording.calls.lock().unwrap().as_slice(),
            ["ensure_installed id1".to_string()]
        );
    }

    #[test]
    fn register_null_in_test_clears_previous() {
        // CHECK_IS_TEST في الأصل لا يوقف داخل الاختبارات؛ Mock
        // يعيد السابق الفارغ عند تدميره بهذه الصيغة.
        let updater = BraveOnDemandUpdater::new();
        updater.register_on_demand_updater(
            false,
            Some(Arc::new(RecordingUpdater::default()) as Arc<dyn OnDemandUpdater>),
            false,
        );
        let previous = updater.register_on_demand_updater(false, None, false);
        assert!(previous.is_some());
    }
}
