// Copyright (c) 2019 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! ترجمة حرفية لـ`browser/widevine/
//! widevine_permission_request.h` و`.cc` من brave-core
//! (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1).
//!
//! الأصل `WidevinePermissionRequest : public
//! permissions::PermissionRequest` غير قابل للنسخ، يُبنى
//! بـ`PermissionRequestData(RequestType::kWidevine, false,
//! requesting_origin)` وcallback إلى `PermissionDecided`.
//! فقاعة الإذن نفسها وتنسيق النصوص المترجمة
//! (`l10n_util::GetStringUTF16`/`GetStringFUTF16`) وتنسيق
//! الأصل للعرض الأمني عند حد الربط بـChromium؛ هنا القرار
//! ومعرّفات الموارد بأسماء الأصل (MEDIA-04 وMEDIA-06
//! وMEDIA-16). `is_test_` في الأصل `static` يضبطه اختبار
//! المتصفح صديقًا؛ هنا حقل نسخة بنفس الدور (MEDIA-14).
//!
//! بند 19: `CHECK(prefs)` في المنشئ إيقاف فوري كما الأصل
//! — لا يمكن بناء طلب إذن بلا prefs لأن فرع الرفض يكتب
//! `kAskEnableWidvine` فيها — ومختبر `should_panic`، ولا
//! توسعة لأخطاء عادية.

use crate::bounds::{BuildFlags, PermissionDecision, PrefService, RequestType, WidevineResourceId};
use crate::pref_names::K_ASK_ENABLE_WIDVINE;
use crate::widevine_utils::get_widevine_permission_request_text_frangment_resource_id;

/// آثار `PermissionDecided` عند حد الربط بأسماء الأصل:
/// `EnableWidevineCdm()` (المترجمة في
/// [`crate::widevine_utils`]) وجدولة
/// `chrome::AttemptRelaunch` على
/// `base::SequencedTaskRunner::GetCurrentDefault()->
/// PostTask` كما الأصل («Try relaunch after handling
/// permission grant logics in this turn»).
pub trait PermissionDecidedEffects {
    /// يقابل `EnableWidevineCdm()`.
    fn enable_widevine_cdm(&mut self);
    /// يقابل `PostTask(FROM_HERE,
    /// base::BindOnce(&chrome::AttemptRelaunch))`.
    fn post_attempt_relaunch(&mut self);
}

/// يقابل `WidevinePermissionRequest` في
/// `widevine_permission_request.h`. غير قابل للنسخ كما
/// الأصل (`= delete` لمنشئ النسخ وإسناده؛ مراجعة 7،
/// R7-MEDIA-02):
///
/// ```compile_fail
/// # use onyx_rust_media::bounds::PrefService;
/// # struct Prefs;
/// # impl PrefService for Prefs {
/// #     fn get_boolean(&self, _name: &str) -> bool { false }
/// #     fn set_boolean(&mut self, _name: &str, _value: bool) {}
/// # }
/// # let prefs = Prefs;
/// # let request = onyx_rust_media::widevine_permission_request::WidevinePermissionRequest::new(Some(&prefs), String::new(), false);
/// let _copy = request.clone();
/// ```
#[derive(Debug, PartialEq, Eq)]
pub struct WidevinePermissionRequest {
    /// `requesting_origin` في `PermissionRequestData`؛
    /// تنسيقه للعرض عند حد الربط (MEDIA-16).
    requesting_origin: String,
    /// وسيط `user_gesture` في `PermissionRequestData`
    /// (`false` حرفيًا في منشئ الأصل؛ مراجعة 7،
    /// R7-MEDIA-03: غاب عن ترجمة الموجة العاشرة).
    user_gesture: bool,
    /// `for_restart_`: «Only can be true on linux. On
    /// linux, browser will use another permission request
    /// buble after finishing installation to ask user about
    /// restarting because installed widevine can only be
    /// used after re-launch» (تعليق الترويسة كما الأصل،
    /// بخطئه الإملائي). على Android يضعه المساعد `true`
    /// أيضًا (انظر [`crate::brave_drm_tab_helper`]).
    for_restart: bool,
    /// دور `static bool is_test_` في الأصل؛ هنا حقل نسخة
    /// (MEDIA-14). يمنع إعادة التشغيل أثناء اختبار
    /// المتصفح.
    is_test: bool,
}

impl WidevinePermissionRequest {
    /// يقابل المنشئ `WidevinePermissionRequest(PrefService*
    /// prefs, const GURL& requesting_origin, bool
    /// for_restart)`.
    ///
    /// بند 19: `CHECK(prefs)` في الأصل إيقاف فوري؛ هنا
    /// `prefs: None` يوقف فورًا بنفس المعنى، لأن فرع
    /// الرفض في `PermissionDecided` يكتب فيها ولا معنى
    /// لطلب بلا prefs. لا يُستبدل بقيمة افتراضية آمنة.
    pub fn new(
        prefs: Option<&dyn PrefService>,
        requesting_origin: String,
        for_restart: bool,
    ) -> Self {
        assert!(
            prefs.is_some(),
            "CHECK(prefs) failed in WidevinePermissionRequest constructor"
        );
        Self {
            requesting_origin,
            user_gesture: false,
            for_restart,
            is_test: false,
        }
    }

    /// نوع الطلب في `PermissionRequestData`:
    /// `permissions::RequestType::kWidevine` دائمًا.
    pub fn request_type(&self) -> RequestType {
        RequestType::Widevine
    }

    /// `requesting_origin()` في الأصل.
    pub fn requesting_origin(&self) -> &str {
        &self.requesting_origin
    }

    /// `user_gesture` في `PermissionRequestData` الأصلية:
    /// `false` دائمًا كما المنشئ.
    pub fn user_gesture(&self) -> bool {
        self.user_gesture
    }

    /// `for_restart_` في الأصل.
    pub fn for_restart(&self) -> bool {
        self.for_restart
    }

    /// ضبط دور `is_test_`؛ في الأصل يضبطه اختبار المتصفح
    /// `TriggerTwoPermissionTest` صديقًا
    /// (`FRIEND_TEST_ALL_PREFIXES`).
    pub fn set_is_test(&mut self, is_test: bool) {
        self.is_test = is_test;
    }

    /// يقابل `GetMessageTextFragment()` (غير Android في
    /// الأصل): مورد النص بحسب `for_restart_`؛ تحويله إلى
    /// نص مترجم عند حد الربط (MEDIA-06).
    pub fn get_message_text_fragment(&self, flags: BuildFlags) -> WidevineResourceId {
        // مراجعة 7 (R7-MEDIA-04): الدالة غير موجودة على
        // Android في الأصل (`#else` في الترويسة)، ففرع
        // Android في دالة المورد لا يُبلغ منها أبدًا؛
        // إطفاء علمه هنا يمنع مورد Android من أعلام
        // مخالفة للمنصة.
        let flags = BuildFlags {
            is_android: false,
            ..flags
        };
        get_widevine_permission_request_text_frangment_resource_id(flags, self.for_restart)
    }

    /// يقابل `GetDialogAnnotatedMessageText(embedding_origin)`
    /// (Android في الأصل): مورد النص Android مع الأصل
    /// الطالب منسّقًا للعرض الأمني
    /// (`FormatUrlForSecurityDisplay(requesting_origin(),
    /// SchemeDisplay::OMIT_CRYPTOGRAPHIC)`) ليحل محل `$1`
    /// في النص، وبلا تعليقات (`{}`). التنسيق نفسه عند حد
    /// الربط؛ هنا يُعاد الأصل كما هو مع المورد
    /// (MEDIA-06 وMEDIA-16). وسيط `embedding_origin` غير
    /// مستعمل في الأصل أيضًا.
    pub fn get_dialog_annotated_message_text(
        &self,
        _flags: BuildFlags,
        _embedding_origin: &str,
    ) -> (WidevineResourceId, &str) {
        // مراجعة 7 (R7-MEDIA-04): الدالة Android فقط في
        // الأصل وتمرّر `false`، فالمورد دائمًا مورد
        // Android مهما كانت الأعلام الممررة.
        (
            WidevineResourceId::PermissionRequestTextFragmentAndroid,
            &self.requesting_origin,
        )
    }

    /// يقابل `GetExplanatoryMessageText()` في الأصل:
    /// `IDS_WIDEVINE_INSTALL_MESSAGE`.
    pub fn get_explanatory_message_text(&self) -> WidevineResourceId {
        WidevineResourceId::InstallMessage
    }

    /// يقابل `PermissionDecided(decision, request_data)` في
    /// `widevine_permission_request.cc` بفروعه وترتيبها:
    /// - منح (`kAllow`) وبلا إعادة تشغيل:
    ///   `EnableWidevineCdm()`.
    /// - منح مع إعادة تشغيل: على Android أيضًا
    ///   `EnableWidevineCdm()`، ثم جدولة إعادة التشغيل
    ///   ما لم يكن اختبارًا («Prevent relaunch during the
    ///   browser test»).
    /// - رفض (`kDeny`): كتابة `kAskEnableWidvine` بقيمة
    ///   `!get_dont_ask_again()` في prefs الملف الشخصي.
    /// - ما عدا ذلك (إلغاء): لا شيء، كما الأصل.
    ///
    /// `request_data` غير مستعمل في الأصل فلا وسيط له هنا؛
    /// `dont_ask_again` هو `get_dont_ask_again()` في
    /// القاعدة عند حد الربط.
    pub fn permission_decided(
        &self,
        decision: PermissionDecision,
        dont_ask_again: bool,
        flags: BuildFlags,
        prefs: &mut dyn PrefService,
        effects: &mut dyn PermissionDecidedEffects,
    ) {
        // Permission granted
        if decision == PermissionDecision::Allow {
            if !self.for_restart {
                effects.enable_widevine_cdm();
            } else {
                if flags.is_android {
                    effects.enable_widevine_cdm();
                }
                // Prevent relaunch during the browser test.
                // This will cause abnormal termination during
                // the test.
                if !self.is_test {
                    // Try relaunch after handling permission
                    // grant logics in this turn.
                    effects.post_attempt_relaunch();
                }
            }
            // Permission denied
        } else if decision == PermissionDecision::Deny {
            prefs.set_boolean(K_ASK_ENABLE_WIDVINE, !dont_ask_again);
            // Cancelled
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bounds::test_support::TestingPrefService;
    use crate::pref_names::K_WIDEVINE_ENABLED;

    #[derive(Default)]
    struct RecordingEffects {
        enabled: usize,
        relaunches_posted: usize,
    }

    impl PermissionDecidedEffects for RecordingEffects {
        fn enable_widevine_cdm(&mut self) {
            self.enabled += 1;
        }

        fn post_attempt_relaunch(&mut self) {
            self.relaunches_posted += 1;
        }
    }

    fn request(for_restart: bool) -> (TestingPrefService, WidevinePermissionRequest) {
        let prefs = TestingPrefService::new();
        let request = WidevinePermissionRequest::new(
            Some(&prefs),
            "https://example.com".to_string(),
            for_restart,
        );
        (prefs, request)
    }

    #[test]
    #[should_panic(expected = "CHECK(prefs)")]
    fn constructor_without_prefs_stops_immediately() {
        // بند 19: CHECK(prefs) في الأصل.
        let _ = WidevinePermissionRequest::new(None, "https://example.com".to_string(), false);
    }

    #[test]
    fn accept_deny_cancel_mirror_android_unittest() {
        // انعكاس قرارات WidevinePermissionAndroidTest.
        // WidevinePermissionRequestTest: قبول يفعّل، ورفض
        // وإلغاء لا يفعّلان. أثر التفعيل هنا يسجّل النداء
        // ويكتب kWidevineEnabled كما EnableWidevineCdm.
        struct EnablingEffects<'a> {
            local_state: &'a mut TestingPrefService,
            relaunches_posted: usize,
        }
        impl PermissionDecidedEffects for EnablingEffects<'_> {
            fn enable_widevine_cdm(&mut self) {
                crate::widevine_utils::set_widevine_enabled(self.local_state, true);
            }
            fn post_attempt_relaunch(&mut self) {
                self.relaunches_posted += 1;
            }
        }

        let android = BuildFlags {
            is_android: true,
            ..BuildFlags::BRAVE_COMPONENT_CONFIG
        };
        // على Android يبني المساعد الطلب بـfor_restart=true.
        let (mut prefs, request) = request(true);
        let mut local_state = TestingPrefService::new();
        assert!(!local_state.get_boolean(K_WIDEVINE_ENABLED));

        // Accept: تفعيل، وجدولة إعادة تشغيل لأن
        // for_restart=true على Android وis_test خطأ
        // (مراجعة 7، R7-MEDIA-07).
        let relaunches_posted = {
            let mut effects = EnablingEffects {
                local_state: &mut local_state,
                relaunches_posted: 0,
            };
            request.permission_decided(
                PermissionDecision::Allow,
                false,
                android,
                &mut prefs,
                &mut effects,
            );
            effects.relaunches_posted
        };
        assert!(local_state.get_boolean(K_WIDEVINE_ENABLED));
        assert_eq!(relaunches_posted, 1);

        // Deny
        crate::widevine_utils::set_widevine_enabled(&mut local_state, false);
        request.permission_decided(
            PermissionDecision::Deny,
            false,
            android,
            &mut prefs,
            &mut EnablingEffects {
                local_state: &mut local_state,
                relaunches_posted: 0,
            },
        );
        assert!(!local_state.get_boolean(K_WIDEVINE_ENABLED));

        // Cancel
        request.permission_decided(
            PermissionDecision::Other,
            false,
            android,
            &mut prefs,
            &mut EnablingEffects {
                local_state: &mut local_state,
                relaunches_posted: 0,
            },
        );
        assert!(!local_state.get_boolean(K_WIDEVINE_ENABLED));
    }

    #[test]
    fn allow_without_restart_enables_only() {
        let (mut prefs, request) = request(false);
        let mut effects = RecordingEffects::default();
        request.permission_decided(
            PermissionDecision::Allow,
            false,
            BuildFlags::BRAVE_COMPONENT_CONFIG,
            &mut prefs,
            &mut effects,
        );
        assert_eq!(effects.enabled, 1);
        assert_eq!(effects.relaunches_posted, 0);
    }

    #[test]
    fn allow_for_restart_on_linux_relaunches_without_enabling() {
        let (mut prefs, request) = request(true);
        let mut effects = RecordingEffects::default();
        let linux = BuildFlags {
            is_linux: true,
            ..BuildFlags::BRAVE_COMPONENT_CONFIG
        };
        request.permission_decided(
            PermissionDecision::Allow,
            false,
            linux,
            &mut prefs,
            &mut effects,
        );
        assert_eq!(effects.enabled, 0);
        assert_eq!(effects.relaunches_posted, 1);
    }

    #[test]
    fn allow_for_restart_in_test_does_not_relaunch() {
        let (mut prefs, mut request) = request(true);
        request.set_is_test(true);
        let mut effects = RecordingEffects::default();
        request.permission_decided(
            PermissionDecision::Allow,
            false,
            BuildFlags::BRAVE_COMPONENT_CONFIG,
            &mut prefs,
            &mut effects,
        );
        assert_eq!(effects.enabled, 0);
        assert_eq!(effects.relaunches_posted, 0);
    }

    #[test]
    fn deny_writes_ask_pref_from_dont_ask_again() {
        let (mut prefs, request) = request(false);
        let mut effects = RecordingEffects::default();

        request.permission_decided(
            PermissionDecision::Deny,
            false,
            BuildFlags::BRAVE_COMPONENT_CONFIG,
            &mut prefs,
            &mut effects,
        );
        assert!(prefs.get_boolean(K_ASK_ENABLE_WIDVINE));

        request.permission_decided(
            PermissionDecision::Deny,
            true,
            BuildFlags::BRAVE_COMPONENT_CONFIG,
            &mut prefs,
            &mut effects,
        );
        assert!(!prefs.get_boolean(K_ASK_ENABLE_WIDVINE));
        assert_eq!(effects.enabled, 0);
        assert_eq!(effects.relaunches_posted, 0);
    }

    #[test]
    fn message_resources_follow_original() {
        let (_, install_request) = request(false);
        let linux = BuildFlags {
            is_linux: true,
            ..BuildFlags::BRAVE_COMPONENT_CONFIG
        };
        assert_eq!(
            install_request.get_message_text_fragment(linux),
            WidevineResourceId::PermissionRequestTextFragmentInstall
        );
        assert_eq!(
            install_request.get_explanatory_message_text(),
            WidevineResourceId::InstallMessage
        );
        assert_eq!(install_request.request_type(), RequestType::Widevine);

        let android = BuildFlags {
            is_android: true,
            ..BuildFlags::BRAVE_COMPONENT_CONFIG
        };
        let (resource, origin) =
            install_request.get_dialog_annotated_message_text(android, "https://embed.example");
        assert_eq!(
            resource,
            WidevineResourceId::PermissionRequestTextFragmentAndroid
        );
        assert_eq!(origin, "https://example.com");

        // مراجعة 7 (R7-MEDIA-03 و04): user_gesture خطأ
        // دائمًا، ودالتا المنصة لا تتسرب إليهما فروع
        // المنصة الأخرى بأعلام مخالفة.
        assert!(!install_request.user_gesture());
        assert_eq!(
            install_request.get_message_text_fragment(android),
            WidevineResourceId::PermissionRequestTextFragment
        );
        let (resource, _) =
            install_request.get_dialog_annotated_message_text(linux, "https://embed.example");
        assert_eq!(
            resource,
            WidevineResourceId::PermissionRequestTextFragmentAndroid
        );
    }
}
