// Copyright (c) 2019 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! ترجمة حرفية لقرارات وحالة `browser/widevine/
//! brave_drm_tab_helper.h` و`.cc` من brave-core (MPL 2.0)،
//! commit `94b90e57081f23ad4fed2e803cd5f06a5708a85b`
//! (1.104.1). تعليق الترويسة كما الأصل: «Reacts to DRM
//! content detected on the renderer side. Owned by
//! BraveTabFeatures.» والأصل يرث
//! `tabs::ContentsObservingTabFeature` وواجهة mojom
//! `BraveDRM` ومراقب `ComponentUpdateService::Observer`.
//!
//! حدود Chromium بأسماء الأصل بلا تنفيذ مخترع: التبويب
//! ومحتوياته ومجموعة مستقبِلات mojo لكل إطار
//! (`RenderFrameHostReceiverSet`) و`PermissionRequestManager`
//! ومراقبة خدمة تحديث المكونات وإعادة تحميل التبويب النشط
//! عند حد الربط؛ هنا الحالة والقرارات والآثار المعلنة
//! (MEDIA-04 وMEDIA-17). `BindBraveDRM` و`From` ربط صرف
//! بلا قرار نقي فعيب صريح لا كود مخترع (MEDIA-04).
//!
//! بند 19: `CHECK(requesting_frame)` و`CHECK_IS_TEST()`
//! (حين لا خدمة تحديث خارج الاختبارات) إيقاف فوري كما
//! الأصل ومختبران `should_panic`، ولا توسعة لأخطاء عادية.

use crate::bounds::{BuildFlags, ComponentState, CrxUpdateItem};
use crate::widevine_constants::K_WIDEVINE_COMPONENT_ID;

/// آثار المساعد عند حد الربط بأسماء الأصل:
/// `PermissionRequestManager::AddRequest` بطلب
/// `WidevinePermissionRequest`، وإعادة تحميل المحتويات
/// النشطة (`ReloadIfActive`)، وإيقاف مراقبة أحداث تحديث
/// المكونات (`observer_.Reset()`).
pub trait BraveDrmTabHelperEffects {
    /// يقابل إضافة `WidevinePermissionRequest(prefs,
    /// requesting_origin, for_restart)` إلى
    /// `PermissionRequestManager` للإطار الطالب.
    fn add_widevine_permission_request(&mut self, requesting_origin: &str, for_restart: bool);
    /// يقابل إضافة طلب إعادة التشغيل على Linux بعد تحديث
    /// المكوّن: `WidevinePermissionRequest(prefs,
    /// web_contents()->GetLastCommittedURL(),
    /// /*for_restart=*/true)` للإطار الرئيسي.
    fn add_restart_permission_request(&mut self, last_committed_url: &str);
    /// يقابل `ReloadIfActive(web_contents())`: إعادة تحميل
    /// `ReloadType::NORMAL` فقط إن كانت هذه المحتويات هي
    /// النشطة في آخر نافذة متصفح (فحص النشاط عند حد
    /// الربط، MEDIA-17).
    fn reload_if_active(&mut self);
    /// يقابل `observer_.Reset()`: إيقاف مراقبة أحداث
    /// تحديث المكونات.
    fn reset_component_update_observer(&mut self);
}

/// يقابل `IsAlreadyRegistered(ComponentUpdateService*)` في
/// `brave_drm_tab_helper.cc` (غير Android): هل معرّف
/// مكوّن Widevine ضمن `cus->GetComponentIDs()`.
pub fn is_already_registered(component_ids: &[String]) -> bool {
    component_ids.iter().any(|id| id == K_WIDEVINE_COMPONENT_ID)
}

/// يقابل `GetRequestingOriginForPrompt(requesting_frame)`
/// في `brave_drm_tab_helper.cc` بقراره: أصل الإطار
/// المفضّل (`GetLastCommittedOriginAsURL`)، فإن كان
/// فارغًا فأصل آخر URL ملتزم
/// (`GetLastCommittedURL().DeprecatedGetOriginAsURL()`).
/// تعليق الأصل: فقاعة الإذن تعرض هذا بتنسيق الأصل/المضيف/
/// المنفذ فقط؛ إطار about:blank أو srcdoc يرث أصلًا ذا
/// معنى بينما URLه يعرض «about:blank»، والرجوع إلى URL
/// لإطار معزول (sandboxed) ذي أصل معتم وإلا لم تسمِّ
/// الفقاعة موقعًا؛ ومستويان يكفيان لأن
/// `requestMediaKeySystemAccess()` مقيد بسياق آمن.
/// استخراج الأصلين من الإطار عند حد الربط (MEDIA-16).
pub fn get_requesting_origin_for_prompt<'a>(
    last_committed_origin_as_url: &'a str,
    last_committed_url_origin_as_url: &'a str,
) -> &'a str {
    if last_committed_origin_as_url.is_empty() {
        last_committed_url_origin_as_url
    } else {
        last_committed_origin_as_url
    }
}

/// مدخلات قرار `ShouldShowWidevineOptIn` من حد الربط:
/// ملف Tor وموافقة Widevine وpref السؤال.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WidevineOptInInputs {
    /// `profile->IsTor()`.
    pub is_tor: bool,
    /// `IsWidevineEnabled()` (انظر
    /// [`crate::widevine_utils`]).
    pub widevine_enabled: bool,
    /// `prefs->GetBoolean(kAskEnableWidvine)`.
    pub ask_enable_widvine: bool,
}

/// حالة `BraveDrmTabHelper` وقراراته. الحقلان كما الأصل:
/// `is_permission_requested_` و`is_widevine_requested_`،
/// ومراقبة خدمة تحديث المكونات (`observer_`). غير قابل
/// للنسخ كما الأصل (أعضاؤه `unique_ptr` ومراقبة مقيدة؛
/// مراجعة 7، R7-MEDIA-02):
///
/// ```compile_fail
/// # let helper = onyx_rust_media::brave_drm_tab_helper::BraveDrmTabHelper::new(
/// #     onyx_rust_media::bounds::BuildFlags::BRAVE_COMPONENT_CONFIG, Some(&[]), false);
/// let _copy = helper.clone();
/// ```
#[derive(Debug, PartialEq, Eq)]
pub struct BraveDrmTabHelper {
    /// «Permission request is done only once during the
    /// navigation. If user chooses dismiss/deny, additional
    /// request is added again only when new main frame
    /// navigation is started» (تعليق الترويسة كما الأصل).
    is_permission_requested: bool,
    /// «True if we are notified that a page requested
    /// widevine availability» (تعليق الترويسة كما الأصل).
    is_widevine_requested: bool,
    /// هل `observer_` يراقب خدمة تحديث المكونات فعلًا.
    observing_component_updates: bool,
}

/// جسم `ShouldShowWidevineOptIn()` بفروعه وترتيبها،
/// مستخرجًا دالة نقية (MERGE2) ليفوّض له جسر shell دون
/// نسخ الفروع أو بناء مساعد تبويب كامل؛
/// `is_widevine_requested` هو `is_widevine_requested_`
/// في الأصل. الدالة العضوية
/// [`BraveDrmTabHelper::should_show_widevine_opt_in`]
/// تفوّض هنا، فلا نسختان من القرار.
pub fn should_show_widevine_opt_in_for(
    is_widevine_requested: bool,
    flags: BuildFlags,
    inputs: WidevineOptInInputs,
) -> bool {
    if flags.is_linux && !flags.arch_cpu_x86_64 {
        return false;
    }

    if inputs.is_tor {
        return false;
    }

    if inputs.widevine_enabled || !inputs.ask_enable_widvine {
        return false;
    }

    is_widevine_requested
}

impl BraveDrmTabHelper {
    /// يقابل منشئ `BraveDrmTabHelper(TabInterface&)` بقرار
    /// المراقبة فيه (غير Android): «We don't need to
    /// observe if widevine is already registered.
    /// component_updater() can return nullptr in unit
    /// tests.» فإن وُجدت الخدمة ولم يكن المكوّن مسجلًا
    /// راقبها؛ وإن غابت فـ`CHECK_IS_TEST()`.
    ///
    /// بند 19: غياب الخدمة خارج الاختبارات إيقاف فوري
    /// كما الأصل — سببه أن المنشئ في متصفح حقيقي بلا
    /// خدمة تحديث حالة مستحيلة يخفيها الصمت — ومختبر
    /// `should_panic`. على Android لا مراقبة أصلًا في
    /// الأصل. `component_ids: None` يقابل خدمة غائبة.
    pub fn new(flags: BuildFlags, component_ids: Option<&[String]>, is_test: bool) -> Self {
        let mut observing_component_updates = false;
        if !flags.is_android {
            match component_ids {
                Some(ids) => {
                    if !is_already_registered(ids) {
                        observing_component_updates = true;
                    }
                }
                None => {
                    assert!(
                        is_test,
                        "CHECK_IS_TEST() failed in BraveDrmTabHelper constructor: \
                         component_updater() is nullptr outside tests"
                    );
                }
            }
        }
        Self {
            is_permission_requested: false,
            is_widevine_requested: false,
            observing_component_updates,
        }
    }

    /// هل يراقب أحداث تحديث المكونات (`observer_` في
    /// الأصل)؟
    pub fn observing_component_updates(&self) -> bool {
        self.observing_component_updates
    }

    /// `is_widevine_requested_` في الأصل.
    pub fn is_widevine_requested(&self) -> bool {
        self.is_widevine_requested
    }

    /// يقابل `ShouldShowWidevineOptIn()` في
    /// `brave_drm_tab_helper.cc` بفروعه وترتيبها:
    /// على Linux غير x64 لا عرض أبدًا («On non-x64 Linux,
    /// Widevine is not publicly available... Users on
    /// non-x64 Linux may still install Widevine manually
    /// and enable it in brave://settings»)؛ وملف Tor لا
    /// عرض («Opting in fetches a component from Google
    /// without using Tor»)؛ ومن وافق أصلًا أو أوقف السؤال
    /// لا عرض؛ وإلا بحسب طلب الصفحة Widevine.
    pub fn should_show_widevine_opt_in(
        &self,
        flags: BuildFlags,
        inputs: WidevineOptInInputs,
    ) -> bool {
        should_show_widevine_opt_in_for(self.is_widevine_requested, flags, inputs)
    }

    /// يقابل `DidStartNavigation(navigation_handle)`:
    /// تنقّل إطار رئيسي غير نفس المستند يصفّر الحقلين؛
    /// غير ذلك لا شيء.
    pub fn did_start_navigation(&mut self, is_in_main_frame: bool, is_same_document: bool) {
        if !is_in_main_frame || is_same_document {
            return;
        }
        self.is_widevine_requested = false;
        self.is_permission_requested = false;
    }

    /// يقابل `OnDiscardContents(tab, old, new)`: حالة
    /// الطلب تخص إطارات المحتويات القديمة فتُصفَّر،
    /// ومجموعة المستقبِلات تُربط بالجديدة عند حد الربط.
    pub fn on_discard_contents(&mut self) {
        self.is_widevine_requested = false;
        self.is_permission_requested = false;
    }

    /// يقابل `OnWidevineKeySystemAccessRequestForFrame
    /// (requesting_frame)` في `brave_drm_tab_helper.cc`
    /// بفروعه وترتيبها. `requesting_frame: None` يقابل
    /// مؤشرًا فارغًا، و`frame_is_active` يقابل
    /// `requesting_frame->IsActive()`، والأصلان وسيطا
    /// [`get_requesting_origin_for_prompt`].
    ///
    /// بند 19: `CHECK(requesting_frame)` إيقاف فوري كما
    /// الأصل — لا طلب بلا إطار طالب لأن الفقاعة ومتابعة
    /// تحديث المكوّن ستُنسَبان لصفحة أخرى — ومختبر
    /// `should_panic`.
    // وسائط كثيرة لأن مدخلات حد الربط (أعلام وprefs وإطار
    // وأصلان وآثار) صريحة بدل حالة عالمية كما الأصل.
    #[allow(clippy::too_many_arguments)]
    pub fn on_widevine_key_system_access_request_for_frame(
        &mut self,
        flags: BuildFlags,
        inputs: WidevineOptInInputs,
        requesting_frame: Option<()>,
        frame_is_active: bool,
        last_committed_origin_as_url: &str,
        last_committed_url_origin_as_url: &str,
        effects: &mut dyn BraveDrmTabHelperEffects,
    ) {
        assert!(
            requesting_frame.is_some(),
            "CHECK(requesting_frame) failed in \
             OnWidevineKeySystemAccessRequestForFrame"
        );

        // A frame that is prerendering, in the back/forward
        // cache or pending deletion must not drive UI or
        // this tab's Widevine state: the prompt (and the
        // component update follow-up in OnEvent()) would
        // otherwise be attributed to whatever page is
        // currently committed in this tab.
        if !frame_is_active {
            return;
        }

        self.is_widevine_requested = true;
        let for_restart = flags.is_android;

        if self.should_show_widevine_opt_in(flags, inputs) && !self.is_permission_requested {
            self.is_permission_requested = true;
            effects.add_widevine_permission_request(
                get_requesting_origin_for_prompt(
                    last_committed_origin_as_url,
                    last_committed_url_origin_as_url,
                ),
                for_restart,
            );
        }
    }

    /// يقابل `OnEvent(item)` (مراقب خدمة تحديث المكونات)
    /// في `brave_drm_tab_helper.cc` بفروعه وترتيبها:
    /// غير Android فقط، وحين يكتمل تحديث مكوّن Widevine
    /// بعينه: على Linux طلب إعادة تشغيل إن طلبت الصفحة
    /// Widevine ولم يكن الملف Tor («Ask restart instead of
    /// reloading. Widevine is only usable after restarting
    /// on linux... Tor windows never take part in the
    /// Widevine install flow»)، وعلى غيره إعادة تحميل
    /// التبويب النشط الطالب («only active tab that
    /// requests widevine is reloaded automatically»)، ثم
    /// إيقاف المراقبة في الحالين.
    pub fn on_event(
        &mut self,
        flags: BuildFlags,
        item: &CrxUpdateItem,
        is_tor: bool,
        last_committed_url: &str,
        effects: &mut dyn BraveDrmTabHelperEffects,
    ) {
        if flags.is_android {
            return;
        }
        if item.state == ComponentState::Updated && item.id == K_WIDEVINE_COMPONENT_ID {
            if flags.is_linux {
                if self.is_widevine_requested && !is_tor {
                    effects.add_restart_permission_request(last_committed_url);
                }
            } else if self.is_widevine_requested {
                effects.reload_if_active();
            }
            // Stop observing component update event.
            self.observing_component_updates = false;
            effects.reset_component_update_observer();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct RecordingEffects {
        requests: Vec<(String, bool)>,
        restart_requests: Vec<String>,
        reloads: usize,
        observer_resets: usize,
    }

    impl BraveDrmTabHelperEffects for RecordingEffects {
        fn add_widevine_permission_request(&mut self, requesting_origin: &str, for_restart: bool) {
            self.requests
                .push((requesting_origin.to_string(), for_restart));
        }

        fn add_restart_permission_request(&mut self, last_committed_url: &str) {
            self.restart_requests.push(last_committed_url.to_string());
        }

        fn reload_if_active(&mut self) {
            self.reloads += 1;
        }

        fn reset_component_update_observer(&mut self) {
            self.observer_resets += 1;
        }
    }

    fn android_flags() -> BuildFlags {
        BuildFlags {
            is_android: true,
            ..BuildFlags::BRAVE_COMPONENT_CONFIG
        }
    }

    fn opt_in_inputs() -> WidevineOptInInputs {
        // SanityCheck في اختبار الأصل: kAskEnableWidvine
        // صواب وkWidevineEnabled خطأ، وملف غير Tor.
        WidevineOptInInputs {
            is_tor: false,
            widevine_enabled: false,
            ask_enable_widvine: true,
        }
    }

    fn simulate_request(
        helper: &mut BraveDrmTabHelper,
        flags: BuildFlags,
        inputs: WidevineOptInInputs,
        effects: &mut RecordingEffects,
    ) {
        helper.on_widevine_key_system_access_request_for_frame(
            flags,
            inputs,
            Some(()),
            true,
            "https://example.com",
            "https://example.com",
            effects,
        );
    }

    #[test]
    fn brave_drm_tab_helper_test_mirrors_android_unittest() {
        // انعكاس WidevinePermissionAndroidTest.
        // BraveDrmTabHelperTest.
        let flags = android_flags();
        let mut helper = BraveDrmTabHelper::new(flags, None, true);
        let mut effects = RecordingEffects::default();
        let inputs = opt_in_inputs();

        assert!(!helper.should_show_widevine_opt_in(flags, inputs));

        simulate_request(&mut helper, flags, inputs, &mut effects);
        assert!(helper.should_show_widevine_opt_in(flags, inputs));
        // فقاعة واحدة من نوع kWidevine في الأصل؛ هنا طلب
        // واحد بـfor_restart=true كما Android.
        assert_eq!(
            effects.requests,
            vec![("https://example.com".to_string(), true)]
        );

        // After navigation
        helper.did_start_navigation(true, false);
        assert!(!helper.should_show_widevine_opt_in(flags, inputs));
        simulate_request(&mut helper, flags, inputs, &mut effects);
        assert!(helper.should_show_widevine_opt_in(flags, inputs));
        // مراجعة 7 (R7-MEDIA-07): طلب ثانٍ بعد التنقّل.
        assert_eq!(effects.requests.len(), 2);

        // Dont ask again
        let dont_ask = WidevineOptInInputs {
            ask_enable_widvine: false,
            ..inputs
        };
        assert!(!helper.should_show_widevine_opt_in(flags, dont_ask));
    }

    #[test]
    fn permission_requested_once_per_navigation() {
        let flags = BuildFlags::BRAVE_COMPONENT_CONFIG;
        let mut helper = BraveDrmTabHelper::new(flags, Some(&[]), false);
        let mut effects = RecordingEffects::default();
        let inputs = opt_in_inputs();

        simulate_request(&mut helper, flags, inputs, &mut effects);
        simulate_request(&mut helper, flags, inputs, &mut effects);
        assert_eq!(effects.requests.len(), 1);
        assert!(!effects.requests[0].1);

        // تنقّل نفس المستند أو إطار فرعي لا يصفّر.
        helper.did_start_navigation(true, true);
        helper.did_start_navigation(false, false);
        simulate_request(&mut helper, flags, inputs, &mut effects);
        assert_eq!(effects.requests.len(), 1);

        helper.did_start_navigation(true, false);
        simulate_request(&mut helper, flags, inputs, &mut effects);
        assert_eq!(effects.requests.len(), 2);
    }

    #[test]
    fn should_show_opt_in_branches() {
        let mut helper = BraveDrmTabHelper::new(android_flags(), None, true);
        let mut effects = RecordingEffects::default();
        simulate_request(&mut helper, android_flags(), opt_in_inputs(), &mut effects);
        assert!(helper.is_widevine_requested());

        let desktop = BuildFlags::BRAVE_COMPONENT_CONFIG;
        // Tor لا عرض.
        assert!(!helper.should_show_widevine_opt_in(
            desktop,
            WidevineOptInInputs {
                is_tor: true,
                ..opt_in_inputs()
            }
        ));
        // موافقة سابقة لا عرض.
        assert!(!helper.should_show_widevine_opt_in(
            desktop,
            WidevineOptInInputs {
                widevine_enabled: true,
                ..opt_in_inputs()
            }
        ));
        // Linux غير x64 لا عرض ولو طلبت الصفحة.
        let linux_arm = BuildFlags {
            is_linux: true,
            arch_cpu_x86_64: false,
            ..desktop
        };
        assert!(!helper.should_show_widevine_opt_in(linux_arm, opt_in_inputs()));
        // Linux x64 يعرض.
        let linux_x64 = BuildFlags {
            is_linux: true,
            ..desktop
        };
        assert!(helper.should_show_widevine_opt_in(linux_x64, opt_in_inputs()));
    }

    #[test]
    fn inactive_frame_does_not_drive_state() {
        let flags = BuildFlags::BRAVE_COMPONENT_CONFIG;
        let mut helper = BraveDrmTabHelper::new(flags, Some(&[]), false);
        let mut effects = RecordingEffects::default();
        helper.on_widevine_key_system_access_request_for_frame(
            flags,
            opt_in_inputs(),
            Some(()),
            false,
            "https://example.com",
            "https://example.com",
            &mut effects,
        );
        assert!(!helper.is_widevine_requested());
        assert!(effects.requests.is_empty());
    }

    #[test]
    #[should_panic(expected = "CHECK(requesting_frame)")]
    fn missing_frame_stops_immediately() {
        // بند 19: CHECK(requesting_frame) في الأصل.
        let flags = BuildFlags::BRAVE_COMPONENT_CONFIG;
        let mut helper = BraveDrmTabHelper::new(flags, Some(&[]), false);
        let mut effects = RecordingEffects::default();
        helper.on_widevine_key_system_access_request_for_frame(
            flags,
            opt_in_inputs(),
            None,
            true,
            "",
            "",
            &mut effects,
        );
    }

    #[test]
    #[should_panic(expected = "CHECK_IS_TEST()")]
    fn missing_component_updater_outside_tests_stops_immediately() {
        // بند 19: CHECK_IS_TEST() في المنشئ.
        let _ = BraveDrmTabHelper::new(BuildFlags::BRAVE_COMPONENT_CONFIG, None, false);
    }

    #[test]
    fn constructor_observes_only_when_not_registered() {
        let desktop = BuildFlags::BRAVE_COMPONENT_CONFIG;
        let helper = BraveDrmTabHelper::new(desktop, Some(&[]), false);
        assert!(helper.observing_component_updates());

        let registered = vec![K_WIDEVINE_COMPONENT_ID.to_string()];
        let helper = BraveDrmTabHelper::new(desktop, Some(&registered), false);
        assert!(!helper.observing_component_updates());

        // Android لا مراقبة أصلًا.
        let helper = BraveDrmTabHelper::new(android_flags(), None, false);
        assert!(!helper.observing_component_updates());
    }

    #[test]
    fn requesting_origin_prefers_frame_origin() {
        assert_eq!(
            get_requesting_origin_for_prompt("https://frame.example", "https://url.example"),
            "https://frame.example"
        );
        assert_eq!(
            get_requesting_origin_for_prompt("", "https://url.example"),
            "https://url.example"
        );
    }

    #[test]
    fn on_event_linux_asks_restart_and_stops_observing() {
        let linux = BuildFlags {
            is_linux: true,
            ..BuildFlags::BRAVE_COMPONENT_CONFIG
        };
        let mut helper = BraveDrmTabHelper::new(linux, Some(&[]), false);
        let mut effects = RecordingEffects::default();
        simulate_request(&mut helper, linux, opt_in_inputs(), &mut effects);

        let item = CrxUpdateItem {
            state: ComponentState::Updated,
            id: K_WIDEVINE_COMPONENT_ID.to_string(),
        };
        helper.on_event(
            linux,
            &item,
            false,
            "https://example.com/watch",
            &mut effects,
        );
        assert_eq!(
            effects.restart_requests,
            vec!["https://example.com/watch".to_string()]
        );
        assert_eq!(effects.reloads, 0);
        assert_eq!(effects.observer_resets, 1);
        assert!(!helper.observing_component_updates());
    }

    #[test]
    fn on_event_desktop_reloads_if_requested() {
        let desktop = BuildFlags::BRAVE_COMPONENT_CONFIG;
        let mut helper = BraveDrmTabHelper::new(desktop, Some(&[]), false);
        let mut effects = RecordingEffects::default();
        let item = CrxUpdateItem {
            state: ComponentState::Updated,
            id: K_WIDEVINE_COMPONENT_ID.to_string(),
        };

        // لم تطلب الصفحة Widevine: لا إعادة تحميل، لكن
        // المراقبة تقف كما الأصل.
        helper.on_event(desktop, &item, false, "https://example.com", &mut effects);
        assert_eq!(effects.reloads, 0);
        assert_eq!(effects.observer_resets, 1);

        simulate_request(&mut helper, desktop, opt_in_inputs(), &mut effects);
        helper.on_event(desktop, &item, false, "https://example.com", &mut effects);
        assert_eq!(effects.reloads, 1);
        assert!(effects.restart_requests.is_empty());
    }

    #[test]
    fn on_event_ignores_other_components_states_and_android() {
        let desktop = BuildFlags::BRAVE_COMPONENT_CONFIG;
        let mut helper = BraveDrmTabHelper::new(desktop, Some(&[]), false);
        let mut effects = RecordingEffects::default();
        simulate_request(&mut helper, desktop, opt_in_inputs(), &mut effects);

        let other_id = CrxUpdateItem {
            state: ComponentState::Updated,
            id: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa".to_string(),
        };
        helper.on_event(
            desktop,
            &other_id,
            false,
            "https://example.com",
            &mut effects,
        );
        let other_state = CrxUpdateItem {
            state: ComponentState::Other,
            id: K_WIDEVINE_COMPONENT_ID.to_string(),
        };
        helper.on_event(
            desktop,
            &other_state,
            false,
            "https://example.com",
            &mut effects,
        );
        let updated = CrxUpdateItem {
            state: ComponentState::Updated,
            id: K_WIDEVINE_COMPONENT_ID.to_string(),
        };
        helper.on_event(
            android_flags(),
            &updated,
            false,
            "https://example.com",
            &mut effects,
        );
        assert_eq!(effects.reloads, 0);
        assert_eq!(effects.observer_resets, 0);
        assert!(helper.observing_component_updates());
    }

    #[test]
    fn on_event_linux_tor_gets_no_restart_prompt() {
        let linux = BuildFlags {
            is_linux: true,
            ..BuildFlags::BRAVE_COMPONENT_CONFIG
        };
        let mut helper = BraveDrmTabHelper::new(linux, Some(&[]), false);
        let mut effects = RecordingEffects::default();
        simulate_request(&mut helper, linux, opt_in_inputs(), &mut effects);
        let item = CrxUpdateItem {
            state: ComponentState::Updated,
            id: K_WIDEVINE_COMPONENT_ID.to_string(),
        };
        helper.on_event(linux, &item, true, "https://example.com", &mut effects);
        assert!(effects.restart_requests.is_empty());
        assert_eq!(effects.observer_resets, 1);
    }

    #[test]
    fn discard_contents_resets_state() {
        let flags = android_flags();
        let mut helper = BraveDrmTabHelper::new(flags, None, true);
        let mut effects = RecordingEffects::default();
        simulate_request(&mut helper, flags, opt_in_inputs(), &mut effects);
        assert!(helper.is_widevine_requested());
        helper.on_discard_contents();
        assert!(!helper.is_widevine_requested());
        simulate_request(&mut helper, flags, opt_in_inputs(), &mut effects);
        assert_eq!(effects.requests.len(), 2);
    }
}
