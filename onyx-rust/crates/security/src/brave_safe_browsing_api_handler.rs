// Copyright (c) 2022 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! ترجمة حرفية إلى Rust من
//! `components/safe_browsing/android/java/src/org/chromium/components/safe_browsing/BraveSafeBrowsingApiHandler.java`
//! في brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1).
//! تعليق الأصل: "Brave implementation of
//! SafeBrowsingApiHandler for Safe Browsing Under the
//! bonnet it still uses SafetyNet."
//!
//! حدود Chromium وGMS في [`crate::bounds`] بأسماء الأصل:
//! طلب SafetyNet نفسه و`URLUtil` و`Log` و
//! `CommonStatusCodes.getStatusCodeString` أفعال حد ربط،
//! والقرارات والفروع والترتيب والثوابت هنا كما الأصل.
//! فروق تمثيل موثقة: مستمعا النجاح/الفشل غير المتزامنين
//! في الأصل يُمثَّلان بقائمة إكمالات مؤجلة تُفرَّغ بعد
//! انتهاء المستمع الحالي (نتيجة SafetyNet عند الحد
//! متزامنة، لكن ترتيب المستمعين وتصفير المحاولات كما
//! الأصل)، فإعادة محاولة عدم التهيئة بلا حد كما الأصل
//! (بند 21). تنبيه حدّي: التفريغ هنا متزامن عند حد
//! الربط، فخدمة ترجع عدم تهيئة دائمًا تحجب المستدعي
//! بلا حد — حرفية قرار بند 21؛ الأصل غير المتزامن
//! يعيد المحاولة بلا حد دون حجب الخيط؛
//! و`getInstance()` المفرد المتزامن على `sLock` غير
//! ممثل (الإنشاء بـ[`BraveSafeBrowsingApiHandler::new`])؛
//! و`mObserver` الفارغ في Java يرمي `NullPointerException`
//! قابلًا للالتقاط عند أول استعمال (المواضع الخمسة في
//! الأصل)، وهنا يقابله إرجاع [`MissingObserverError`]
//! عند نفس المواضع ونشره للمستدعي فيتوقف الاستدعاء
//! الحالي دون تنفيذ ما بعده كما فكّ الاستثناء، لا
//! إنهاء للعملية (بند 20، تصنيف د)؛
//! و`assert` المفوَّض يقابله `debug_assert!` (بند 19).
//! خدمة SafetyNet/ Safe Browsing نفسها ليست في السورس
//! وتحتاج مقابلًا عندنا؛ لا طلب شبكة ولا مفتاح API
//! مضمّن في هذه الحزمة. لا اختبار أصلي لهذا الملف في
//! اللقطة؛ الاختبارات أسفل على كل فرع.

use crate::bounds::{
    Activity, BuildConfig, CommonStatusCodes, Log, LookupResult, Observer, SafetyNetClient,
    SafetyNetError, UrlUtil,
};
use crate::brave_safe_browsing_utils::{
    get_highest_priority_threat, safe_browsing_java_response_status,
    safe_browsing_java_threat_type, safe_browsing_to_safety_net_threat_types,
    safety_net_to_safe_browsing_java_threat_type,
};

/// هدف `android_library("brave_safe_browsing_java")` في
/// `components/safe_browsing/android/BUILD.gn` بتبعياته
/// ومصادره واستيراداته كما الأصل (مراجعة 7).
pub const ANDROID_LIBRARY_TARGET: &str = "brave_safe_browsing_java";
/// `import(...)` في ملف البناء بترتيبها.
pub const ANDROID_LIBRARY_IMPORTS: [&str; 2] = [
    "//build/config/android/config.gni",
    "//build/config/android/rules.gni",
];
/// `deps` الهدف بترتيبها.
pub const ANDROID_LIBRARY_DEPS: [&str; 7] = [
    "//base:base_java",
    "//brave/third_party/android_deps:google_play_services_safetynet_java",
    "//build/android:build_java",
    "//components/safe_browsing/android:safe_browsing_java",
    "//third_party/android_deps:google_play_services_basement_java",
    "//third_party/android_deps:google_play_services_tasks_java",
    "//third_party/androidx:androidx_annotation_annotation_java",
];
/// `sources` الهدف بترتيبها.
pub const ANDROID_LIBRARY_SOURCES: [&str; 2] = [
    "java/src/org/chromium/components/safe_browsing/BraveSafeBrowsingApiHandler.java",
    "java/src/org/chromium/components/safe_browsing/BraveSafeBrowsingUtils.java",
];

/// يقابل `SAFE_BROWSING_INIT_INTERVAL_MS = 30000` في الأصل
/// (`public static final long`).
pub const SAFE_BROWSING_INIT_INTERVAL_MS: i64 = 30000;

/// يقابل `DEFAULT_CHECK_DELTA = 10` في الأصل.
const DEFAULT_CHECK_DELTA: i64 = 10;

/// يقابل `TAG` في الأصل.
pub const TAG: &str = "BraveSBApiHandler";

/// يقابل `THREAT_ATTRIBUTES_STUB = new int[0]` في الأصل؛
/// تعليقه: "This is for |threatAttributes| argument at
/// |SafeBrowsingApiHandler.Observer.onUrlCheckDone| / It
/// is used only for UMA Histograms, see
/// ReportSafeBrowsingJavaResponse(); and not returned by
/// SafetyNet API."
const THREAT_ATTRIBUTES_STUB: [i32; 0] = [];

/// يقابل `BraveSafeBrowsingApiHandlerDelegate` في الأصل
/// بطرقه الافتراضية كما هي؛ تعليقه: "This is a delegate
/// that is implemented in the object where the handler is
/// created".
pub trait BraveSafeBrowsingApiHandlerDelegate {
    /// يقابل `default void turnSafeBrowsingOff() {}`.
    fn turn_safe_browsing_off(&self) {}
    /// يقابل `default boolean isSafeBrowsingEnabled()
    /// { return true; }`.
    fn is_safe_browsing_enabled(&self) -> bool {
        true
    }
    /// يقابل `default void maybeShowSafeBrowsingError
    /// (String error) {}`.
    fn maybe_show_safe_browsing_error(&self, _error: &str) {}
    /// يقابل `Activity getActivity();` بلا افتراضي.
    fn get_activity(&self) -> Activity;
}

/// يقابل `NullPointerException` من فكّ `mObserver`
/// الفارغ في الأصل (`BraveSafeBrowsingApiHandler.java`
/// الأسطر 96 و121 و135 و190 و208، و`mObserver` يبدأ
/// فارغًا :55 ولا يُضبط إلا بـ`setObserver` :86-88):
/// استثناء Java قابل للالتقاط يفكّ الاستدعاء الحالي
/// فقط، فهنا خطأ يُرجع للمستدعي ليلتقطه أو ينشره،
/// لا إنهاء للعملية (بند 20، تصنيف د).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MissingObserverError;

impl std::fmt::Display for MissingObserverError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("mObserver is null: NullPointerException in the original")
    }
}

impl std::error::Error for MissingObserverError {}

/// يقابل `BraveSafeBrowsingApiHandler` في الأصل بحقوله:
/// `mObserver` و`mApiKey` و`mInitialized` و`mTriesCount`
/// و`mBraveSafeBrowsingApiHandlerDelegate`، زائد حدود
/// الربط الصريحة. المفرد `sInstance`/`sLock` غير ممثل
/// (انظر رأس الملف).
/// إكمال طلب SafetyNet مسجَّل بمستمعيه في الأصل ولم
/// تصل نتيجته بعد؛ يُعالج بعد انتهاء المستمع الحالي
/// فيرث ترتيب الأصل غير المتزامن (بند 21).
struct PendingLookup {
    callback_id: i64,
    uri: String,
    threat_types: Vec<i32>,
    protocol: i32,
    result: Result<Vec<i32>, SafetyNetError>,
}

pub struct BraveSafeBrowsingApiHandler {
    observer: Option<Box<dyn Observer>>,
    api_key: Option<String>,
    initialized: bool,
    tries_count: i32,
    pending: std::collections::VecDeque<PendingLookup>,
    delegate: Option<Box<dyn BraveSafeBrowsingApiHandlerDelegate>>,
    safety_net: Box<dyn SafetyNetClient>,
    url_util: Box<dyn UrlUtil>,
    log: Box<dyn Log>,
    common_status_codes: Box<dyn CommonStatusCodes>,
    build_config: BuildConfig,
}

impl BraveSafeBrowsingApiHandler {
    /// إنشاء بحدود الربط؛ يقابل منشئ Java الضمني بحقول
    /// فارغة وصفرية، بلا مفرد.
    pub fn new(
        safety_net: Box<dyn SafetyNetClient>,
        url_util: Box<dyn UrlUtil>,
        log: Box<dyn Log>,
        common_status_codes: Box<dyn CommonStatusCodes>,
        build_config: BuildConfig,
    ) -> Self {
        Self {
            observer: None,
            api_key: None,
            initialized: false,
            tries_count: 0,
            pending: std::collections::VecDeque::new(),
            delegate: None,
            safety_net,
            url_util,
            log,
            common_status_codes,
            build_config,
        }
    }

    /// يقابل `setDelegate(apiKey, delegate)` في الأصل:
    /// يحفظ المفتاح ويصفّر المحاولات ويحفظ المفوَّض،
    /// و`assert delegate != null` يقابله `debug_assert!`
    /// بنفس الرسالة (بند 19)؛ قبول `None` هنا لإبقاء
    /// فرع التأكيد حقيقيًا كما Java.
    pub fn set_delegate(
        &mut self,
        api_key: Option<String>,
        delegate: Option<Box<dyn BraveSafeBrowsingApiHandlerDelegate>>,
    ) {
        self.api_key = api_key;
        self.tries_count = 0;
        self.delegate = delegate;
        debug_assert!(
            self.delegate.is_some(),
            "BraveSafeBrowsingApiHandlerDelegate has to be initialized"
        );
    }

    /// يقابل `resetDelegate()` الخاصة في الأصل.
    fn reset_delegate(&mut self) {
        self.delegate = None;
    }

    /// يقابل `setObserver(observer)` في الأصل
    /// (`SafeBrowsingApiHandler.setObserver`).
    /// `None` يقابل `setObserver(null)` في Java.
    pub fn set_observer(&mut self, observer: Option<Box<dyn Observer>>) {
        self.observer = observer;
    }

    /// يقابل `mObserver.onUrlCheckDone(...)`؛ غياب المراقب
    /// في Java `NullPointerException` قابل للالتقاط عند
    /// هذا الموضع، فهنا [`MissingObserverError`] يُنشر
    /// للمستدعي بنفس الموضع لا قيمة افتراضية ولا إنهاء
    /// عملية (بند 20، تصنيف د).
    fn on_url_check_done(
        &self,
        callback_id: i64,
        result: LookupResult,
        threat_type: i32,
        response_status: i32,
    ) -> Result<(), MissingObserverError> {
        let observer = self.observer.as_ref().ok_or(MissingObserverError)?;
        observer.on_url_check_done(
            callback_id,
            result,
            threat_type,
            &THREAT_ATTRIBUTES_STUB,
            response_status,
            DEFAULT_CHECK_DELTA,
        );
        Ok(())
    }

    /// الرد الموحّد في الأصل لفرع الحارس وفرعي الفشل:
    /// `FAILURE_API_CALL_TIMEOUT` و`NO_THREAT` و
    /// `SUCCESS_WITH_REAL_TIME` و`DEFAULT_CHECK_DELTA`.
    fn on_lookup_failure(&self, callback_id: i64) -> Result<(), MissingObserverError> {
        self.on_url_check_done(
            callback_id,
            LookupResult::FailureApiCallTimeout,
            safe_browsing_java_threat_type::NO_THREAT,
            safe_browsing_java_response_status::SUCCESS_WITH_REAL_TIME,
        )
    }

    /// يقابل `startUriLookup(callbackId, uri, threatTypes,
    /// protocol)` في الأصل بفروعه وترتيبه؛ `protocol`
    /// غير مستعمل في الأصل أيضًا. طلب SafetyNet عند الحد
    /// متزامن النتيجة، لكن إكماله مؤجل في قائمة تُفرَّغ
    /// بعد انتهاء المستمع الحالي كما مستمعا الأصل غير
    /// المتزامنين، فتصفير `mTriesCount` في نهاية مستمع
    /// الفشل (الأصل :216) يقع بعد تسجيل إعادة المحاولة
    /// (:188) وقبل نتيجتها، وإعادة محاولة عدم التهيئة
    /// بلا حد كما الأصل (بند 21). غياب المراقب عند أي
    /// موضع ردّ يرجع [`MissingObserverError`] كما يفكّ
    /// `NullPointerException` المستمع الحالي في الأصل،
    /// فلا يُنفَّذ ما بعده فيه (بند 20، تصنيف د)؛
    /// والإكمالات المسجلة الأخرى تكمل كما مهام الأصل.
    pub fn start_uri_lookup(
        &mut self,
        callback_id: i64,
        uri: &str,
        threat_types: &[i32],
        protocol: i32,
    ) -> Result<(), MissingObserverError> {
        self.begin_lookup(callback_id, uri, threat_types, protocol)?;
        self.drain_pending()
    }

    /// جسم `startUriLookup` في الأصل حتى تسجيل مستمعي
    /// النجاح/الفشل: الحارس وزيادة المحاولات والتهيئة
    /// وطلب SafetyNet وتقييم `getActivity()` مرتين، ثم
    /// إدراج الإكمال مؤجلًا بدل معالجته فورًا.
    fn begin_lookup(
        &mut self,
        callback_id: i64,
        uri: &str,
        threat_types: &[i32],
        protocol: i32,
    ) -> Result<(), MissingObserverError> {
        // ترتيب الحارس وقصر الدائرة كما الأصل: لا مفوَّض،
        // أو معطّل، أو ليس http/https.
        let delegate_missing_or_disabled = match &self.delegate {
            None => true,
            Some(delegate) => !delegate.is_safe_browsing_enabled(),
        };
        if delegate_missing_or_disabled || !self.is_https_or_http(uri) {
            return self.on_lookup_failure(callback_id);
        }

        self.tries_count = self.tries_count.wrapping_add(1);
        if !self.initialized {
            self.init_safe_browsing();
        }

        let safety_net_threat_types =
            safe_browsing_to_safety_net_threat_types(threat_types, self.log.as_ref());
        let result =
            self.safety_net
                .lookup_uri(uri, self.api_key.as_deref(), &safety_net_threat_types);
        // `getActivity()` في الأصل وسيط كلٍّ من
        // `addOnSuccessListener` و`addOnFailureListener`،
        // فيُقيَّم مرتين بعد استدعاء `lookupUri` عند تسجيل
        // المستمعين؛ هنا مرتين بنفس الموضع والعدد.
        if let Some(delegate) = &self.delegate {
            let _success_activity = delegate.get_activity();
            let _failure_activity = delegate.get_activity();
        }

        self.pending.push_back(PendingLookup {
            callback_id,
            uri: uri.to_string(),
            threat_types: threat_types.to_vec(),
            protocol,
            result,
        });
        Ok(())
    }

    /// تفريغ الإكمالات المسجلة بترتيب تسجيلها؛ كل
    /// إكمال مستمع مستقل في الأصل، فخطأ غياب المراقب
    /// في واحد لا يلغي الباقي ويُرجع أول خطأ بعد
    /// التفريغ.
    fn drain_pending(&mut self) -> Result<(), MissingObserverError> {
        let mut first_error = None;
        while let Some(pending) = self.pending.pop_front() {
            if let Err(error) = self.on_lookup_complete(pending) {
                if first_error.is_none() {
                    first_error = Some(error);
                }
            }
        }
        match first_error {
            Some(error) => Err(error),
            None => Ok(()),
        }
    }

    /// مستمعا النجاح/الفشل في الأصل لإكمال واحد:
    /// النجاح يصفّر المحاولات قبل الردّ (:119)، والفشل
    /// يصفّرها في نهايته (:216) بعد تسجيل أي إعادة
    /// محاولة وقبل نتيجتها المؤجلة (بند 21)؛ وغياب
    /// المراقب يفكّ المستمع قبل تصفير نهاية الفشل كما
    /// `NullPointerException` في الأصل.
    fn on_lookup_complete(&mut self, pending: PendingLookup) -> Result<(), MissingObserverError> {
        match pending.result {
            Ok(detected_threats) => {
                self.tries_count = 0;
                if detected_threats.is_empty() {
                    self.on_url_check_done(
                        pending.callback_id,
                        LookupResult::Success,
                        safe_browsing_java_threat_type::NO_THREAT,
                        safe_browsing_java_response_status::SUCCESS_WITH_REAL_TIME,
                    )
                } else {
                    let threat_type = safety_net_to_safe_browsing_java_threat_type(
                        get_highest_priority_threat(&detected_threats),
                        self.log.as_ref(),
                    );
                    self.on_url_check_done(
                        pending.callback_id,
                        LookupResult::Success,
                        threat_type,
                        safe_browsing_java_response_status::SUCCESS_WITH_REAL_TIME,
                    )
                }
            }
            Err(error) => {
                self.on_lookup_error(
                    pending.callback_id,
                    &pending.uri,
                    &pending.threat_types,
                    pending.protocol,
                    error,
                )?;
                self.tries_count = 0;
                Ok(())
            }
        }
    }

    /// جسم مستمع فشل الأصل بفرعيه وترتيبه، عدا تصفير
    /// `mTriesCount` الأخير (:216) الذي يبقى في
    /// المستدعي بعد عودة هذا الجسم — أي بعد تسجيل
    /// إعادة المحاولة (:188) وقبل نتيجتها المؤجلة،
    /// فتتكرر إعادة عدم التهيئة بلا حد (بند 21).
    fn on_lookup_error(
        &mut self,
        callback_id: i64,
        uri: &str,
        threat_types: &[i32],
        protocol: i32,
        error: SafetyNetError,
    ) -> Result<(), MissingObserverError> {
        match error {
            SafetyNetError::ApiException(api_exception) => {
                // An error with the Google Play Services API
                // contains some additional details. (الأصل)
                let error = format!(
                    "Error: {}, code: {}",
                    self.common_status_codes
                        .get_status_code_string(api_exception.status_code),
                    api_exception.status_code
                );
                if self.build_config.enable_asserts {
                    self.log.d(TAG, &error);
                }
                if let Some(delegate) = &self.delegate {
                    delegate.maybe_show_safe_browsing_error(&error);
                    if api_exception.is_api_not_connected {
                        // That means that device doesn't have
                        // Google Play Services API. Delegate is
                        // used to turn off safe browsing option
                        // as every request is delayed when it's
                        // turned on and not working (الأصل)
                        delegate.turn_safe_browsing_off();
                    }
                }

                // Note: If the status code,
                // apiException.getStatusCode(), is
                // SafetyNetStatusCodes
                // .SAFE_BROWSING_API_NOT_INITIALIZED, you
                // need to call initSafeBrowsing(). It means
                // either you haven't called initSafeBrowsing()
                // before or that it needs to be called again
                // due to an internal error. (الأصل)
                if self.tries_count <= 1 && api_exception.is_safe_browsing_api_not_initialized {
                    self.init_safe_browsing();
                    self.begin_lookup(callback_id, uri, threat_types, protocol)?;
                } else {
                    self.on_lookup_failure(callback_id)?;
                }
            }
            SafetyNetError::Other { message } => {
                // A different, unknown type of error
                // occurred. (الأصل)
                let error = format!("Error: {}", message.as_deref().unwrap_or("null"));
                if self.build_config.enable_asserts {
                    self.log.d(TAG, &error);
                }
                if let Some(delegate) = &self.delegate {
                    delegate.maybe_show_safe_browsing_error(&error);
                }
                self.on_lookup_failure(callback_id)?;
            }
        }
        Ok(())
    }

    /// يقابل `initSafeBrowsing()` في الأصل.
    pub fn init_safe_browsing(&mut self) {
        self.safety_net.init_safe_browsing();
        self.initialized = true;
    }

    /// يقابل `shutdownSafeBrowsing()` في الأصل: بلا تهيئة
    /// لا شيء، وإلا إيقاف SafetyNet وتصفير المفوَّض
    /// وعلم التهيئة؛ المراقب والمفتاح والمحاولات كما هي.
    pub fn shutdown_safe_browsing(&mut self) {
        if !self.initialized {
            return;
        }
        self.safety_net.shutdown_safe_browsing();
        self.reset_delegate();
        self.initialized = false;
    }

    /// يقابل `isHttpsOrHttp(uri)` الخاصة في الأصل:
    /// `URLUtil.isHttpsUrl(uri) || URLUtil.isHttpUrl(uri)`
    /// بقصر دائرة كما الأصل.
    fn is_https_or_http(&self, uri: &str) -> bool {
        self.url_util.is_https_url(uri) || self.url_util.is_http_url(uri)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bounds::ApiException;
    use crate::brave_safe_browsing_utils::safety_net_java_threat_type as sn;
    use std::cell::RefCell;
    use std::collections::VecDeque;
    use std::rc::Rc;

    type ObserverCall = (i64, LookupResult, i32, Vec<i32>, i32, i64);
    type Lookups = Rc<RefCell<Vec<(String, Option<String>, Vec<i32>)>>>;

    #[derive(Default)]
    struct RecordingObserver {
        calls: Rc<RefCell<Vec<ObserverCall>>>,
    }

    impl Observer for RecordingObserver {
        fn on_url_check_done(
            &self,
            callback_id: i64,
            result: LookupResult,
            threat_type: i32,
            threat_attributes: &[i32],
            response_status: i32,
            check_delta: i64,
        ) {
            self.calls.borrow_mut().push((
                callback_id,
                result,
                threat_type,
                threat_attributes.to_vec(),
                response_status,
                check_delta,
            ));
        }
    }

    #[derive(Default)]
    struct FakeSafetyNet {
        results: RefCell<VecDeque<Result<Vec<i32>, SafetyNetError>>>,
        lookups: Lookups,
        inits: Rc<RefCell<i32>>,
        shutdowns: Rc<RefCell<i32>>,
    }

    impl SafetyNetClient for FakeSafetyNet {
        fn lookup_uri(
            &self,
            uri: &str,
            api_key: Option<&str>,
            threat_types: &[i32],
        ) -> Result<Vec<i32>, SafetyNetError> {
            self.lookups.borrow_mut().push((
                uri.to_string(),
                api_key.map(str::to_string),
                threat_types.to_vec(),
            ));
            self.results
                .borrow_mut()
                .pop_front()
                .expect("test queued a result")
        }
        fn init_safe_browsing(&self) {
            *self.inits.borrow_mut() += 1;
        }
        fn shutdown_safe_browsing(&self) {
            *self.shutdowns.borrow_mut() += 1;
        }
    }

    struct FakeUrlUtil;
    impl UrlUtil for FakeUrlUtil {
        fn is_https_url(&self, uri: &str) -> bool {
            uri.starts_with("https://")
        }
        fn is_http_url(&self, uri: &str) -> bool {
            uri.starts_with("http://")
        }
    }

    #[derive(Default)]
    struct RecordingLog {
        entries: Rc<RefCell<Vec<(String, String)>>>,
    }
    impl Log for RecordingLog {
        fn d(&self, tag: &str, message: &str) {
            self.entries
                .borrow_mut()
                .push((tag.to_string(), message.to_string()));
        }
    }

    struct FakeStatusCodes;
    impl CommonStatusCodes for FakeStatusCodes {
        fn get_status_code_string(&self, status_code: i32) -> String {
            format!("STATUS_{status_code}")
        }
    }

    #[derive(Default)]
    struct RecordingDelegate {
        enabled: bool,
        turned_off: Rc<RefCell<i32>>,
        errors: Rc<RefCell<Vec<String>>>,
        activities: Rc<RefCell<i32>>,
    }
    impl BraveSafeBrowsingApiHandlerDelegate for RecordingDelegate {
        fn turn_safe_browsing_off(&self) {
            *self.turned_off.borrow_mut() += 1;
        }
        fn is_safe_browsing_enabled(&self) -> bool {
            self.enabled
        }
        fn maybe_show_safe_browsing_error(&self, error: &str) {
            self.errors.borrow_mut().push(error.to_string());
        }
        fn get_activity(&self) -> Activity {
            *self.activities.borrow_mut() += 1;
            Activity
        }
    }

    struct DefaultDelegate;
    impl BraveSafeBrowsingApiHandlerDelegate for DefaultDelegate {
        fn get_activity(&self) -> Activity {
            Activity
        }
    }

    struct Fixture {
        handler: BraveSafeBrowsingApiHandler,
        observer_calls: Rc<RefCell<Vec<ObserverCall>>>,
        lookups: Lookups,
        inits: Rc<RefCell<i32>>,
        shutdowns: Rc<RefCell<i32>>,
        log_entries: Rc<RefCell<Vec<(String, String)>>>,
    }

    fn fixture(results: Vec<Result<Vec<i32>, SafetyNetError>>, enable_asserts: bool) -> Fixture {
        let observer_calls = Rc::new(RefCell::new(Vec::new()));
        let lookups = Rc::new(RefCell::new(Vec::new()));
        let inits = Rc::new(RefCell::new(0));
        let shutdowns = Rc::new(RefCell::new(0));
        let log_entries = Rc::new(RefCell::new(Vec::new()));
        let mut handler = BraveSafeBrowsingApiHandler::new(
            Box::new(FakeSafetyNet {
                results: RefCell::new(results.into()),
                lookups: Rc::clone(&lookups),
                inits: Rc::clone(&inits),
                shutdowns: Rc::clone(&shutdowns),
            }),
            Box::new(FakeUrlUtil),
            Box::new(RecordingLog {
                entries: Rc::clone(&log_entries),
            }),
            Box::new(FakeStatusCodes),
            BuildConfig { enable_asserts },
        );
        handler.set_observer(Some(Box::new(RecordingObserver {
            calls: Rc::clone(&observer_calls),
        })));
        Fixture {
            handler,
            observer_calls,
            lookups,
            inits,
            shutdowns,
            log_entries,
        }
    }

    fn delegate(enabled: bool) -> RecordingDelegate {
        RecordingDelegate {
            enabled,
            ..Default::default()
        }
    }

    fn failure_call(callback_id: i64) -> ObserverCall {
        (
            callback_id,
            LookupResult::FailureApiCallTimeout,
            safe_browsing_java_threat_type::NO_THREAT,
            Vec::new(),
            safe_browsing_java_response_status::SUCCESS_WITH_REAL_TIME,
            DEFAULT_CHECK_DELTA,
        )
    }

    #[test]
    fn constants_match_original() {
        assert_eq!(SAFE_BROWSING_INIT_INTERVAL_MS, 30000);
        assert_eq!(DEFAULT_CHECK_DELTA, 10);
        assert_eq!(TAG, "BraveSBApiHandler");
        assert_eq!(THREAT_ATTRIBUTES_STUB.len(), 0);
        assert_eq!(ANDROID_LIBRARY_TARGET, "brave_safe_browsing_java");
        assert_eq!(ANDROID_LIBRARY_DEPS.len(), 7);
        assert_eq!(ANDROID_LIBRARY_SOURCES.len(), 2);
        assert_eq!(ANDROID_LIBRARY_IMPORTS.len(), 2);
    }

    #[test]
    fn delegate_defaults_match_original() {
        let delegate = DefaultDelegate;
        assert!(delegate.is_safe_browsing_enabled());
        delegate.turn_safe_browsing_off();
        delegate.maybe_show_safe_browsing_error("x");
        assert_eq!(delegate.get_activity(), Activity);
    }

    #[test]
    fn guard_no_delegate_disabled_and_non_http() {
        let mut f = fixture(vec![], false);
        f.handler
            .start_uri_lookup(1, "https://example.com", &[], 0)
            .unwrap();
        f.handler
            .set_delegate(Some("key".to_string()), Some(Box::new(delegate(false))));
        f.handler
            .start_uri_lookup(2, "https://example.com", &[], 0)
            .unwrap();
        f.handler
            .set_delegate(Some("key".to_string()), Some(Box::new(delegate(true))));
        f.handler
            .start_uri_lookup(3, "ftp://example.com", &[], 0)
            .unwrap();
        assert_eq!(
            *f.observer_calls.borrow(),
            vec![failure_call(1), failure_call(2), failure_call(3)]
        );
        assert!(f.lookups.borrow().is_empty());
        assert_eq!(*f.inits.borrow(), 0);
    }

    #[test]
    fn success_empty_and_threats_init_once() {
        let mut f = fixture(
            vec![Ok(vec![]), Ok(vec![sn::BILLING, sn::SOCIAL_ENGINEERING])],
            false,
        );
        f.handler
            .set_delegate(Some("key".to_string()), Some(Box::new(delegate(true))));
        f.handler
            .start_uri_lookup(
                7,
                "https://example.com",
                &[safe_browsing_java_threat_type::SOCIAL_ENGINEERING, 99],
                0,
            )
            .unwrap();
        f.handler
            .start_uri_lookup(8, "http://example.com", &[], 0)
            .unwrap();
        assert_eq!(*f.inits.borrow(), 1);
        assert_eq!(
            *f.lookups.borrow(),
            vec![
                (
                    "https://example.com".to_string(),
                    Some("key".to_string()),
                    vec![sn::SOCIAL_ENGINEERING],
                ),
                (
                    "http://example.com".to_string(),
                    Some("key".to_string()),
                    vec![]
                ),
            ]
        );
        assert_eq!(
            *f.observer_calls.borrow(),
            vec![
                (
                    7,
                    LookupResult::Success,
                    safe_browsing_java_threat_type::NO_THREAT,
                    Vec::new(),
                    safe_browsing_java_response_status::SUCCESS_WITH_REAL_TIME,
                    DEFAULT_CHECK_DELTA,
                ),
                (
                    8,
                    LookupResult::Success,
                    safe_browsing_java_threat_type::SOCIAL_ENGINEERING,
                    Vec::new(),
                    safe_browsing_java_response_status::SUCCESS_WITH_REAL_TIME,
                    DEFAULT_CHECK_DELTA,
                ),
            ]
        );
    }

    #[test]
    fn api_exception_not_connected_turns_off_and_logs_with_asserts() {
        let mut f = fixture(
            vec![Err(SafetyNetError::ApiException(ApiException {
                status_code: 17,
                is_api_not_connected: true,
                is_safe_browsing_api_not_initialized: false,
            }))],
            true,
        );
        let turned_off = Rc::new(RefCell::new(0));
        let errors = Rc::new(RefCell::new(Vec::new()));
        f.handler.set_delegate(
            None,
            Some(Box::new(RecordingDelegate {
                enabled: true,
                turned_off: Rc::clone(&turned_off),
                errors: Rc::clone(&errors),
                activities: Rc::new(RefCell::new(0)),
            })),
        );
        f.handler
            .start_uri_lookup(9, "https://example.com", &[], 0)
            .unwrap();
        assert_eq!(*turned_off.borrow(), 1);
        assert_eq!(*errors.borrow(), vec!["Error: STATUS_17, code: 17"]);
        assert_eq!(
            *f.log_entries.borrow(),
            vec![(
                "BraveSBApiHandler".to_string(),
                "Error: STATUS_17, code: 17".to_string()
            )]
        );
        assert_eq!(*f.observer_calls.borrow(), vec![failure_call(9)]);
    }

    #[test]
    fn api_exception_not_initialized_retries_then_succeeds() {
        let not_initialized = || {
            Err(SafetyNetError::ApiException(ApiException {
                status_code: 42,
                is_api_not_connected: false,
                is_safe_browsing_api_not_initialized: true,
            }))
        };
        let mut f = fixture(vec![not_initialized(), Ok(vec![])], false);
        f.handler.set_delegate(None, Some(Box::new(delegate(true))));
        f.handler
            .start_uri_lookup(10, "https://example.com", &[], 0)
            .unwrap();
        // تهيئة أولى قبل الطلب + تهيئة إعادة المحاولة.
        assert_eq!(*f.inits.borrow(), 2);
        assert_eq!(f.lookups.borrow().len(), 2);
        assert_eq!(f.observer_calls.borrow().len(), 1);
        assert_eq!(f.observer_calls.borrow()[0].1, LookupResult::Success);
        assert!(f.log_entries.borrow().is_empty());
    }

    // بند 21 (R7-SEC-11): فشل عدم التهيئة المتكرر
    // يعيد المحاولة بلا حد كما الأصل — تصفير
    // `mTriesCount` في نهاية مستمع الفشل (:216) يقع
    // بعد تسجيل إعادة المحاولة (:188) وقبل نتيجتها،
    // فكل فشل لاحق يجد العداد ≤ 1. ثلاث إعادات هنا
    // (لا توقف بعد مرة ولا بعد ثانية) ثم نجاح.
    #[test]
    fn api_exception_not_initialized_retries_unbounded_then_succeeds() {
        let not_initialized = || {
            Err(SafetyNetError::ApiException(ApiException {
                status_code: 42,
                is_api_not_connected: false,
                is_safe_browsing_api_not_initialized: true,
            }))
        };
        let mut f = fixture(
            vec![
                not_initialized(),
                not_initialized(),
                not_initialized(),
                Ok(vec![]),
            ],
            false,
        );
        f.handler.set_delegate(None, Some(Box::new(delegate(true))));
        f.handler
            .start_uri_lookup(11, "https://example.com", &[], 0)
            .unwrap();
        // تهيئة أولى + تهيئة قبل كل إعادة من الثلاث.
        assert_eq!(*f.inits.borrow(), 4);
        assert_eq!(f.lookups.borrow().len(), 4);
        assert_eq!(f.observer_calls.borrow().len(), 1);
        assert_eq!(f.observer_calls.borrow()[0].1, LookupResult::Success);
    }

    #[test]
    fn other_error_shows_and_fails_without_log_when_asserts_off() {
        let mut f = fixture(
            vec![Err(SafetyNetError::Other {
                message: Some("boom".to_string()),
            })],
            false,
        );
        let errors = Rc::new(RefCell::new(Vec::new()));
        f.handler.set_delegate(
            None,
            Some(Box::new(RecordingDelegate {
                enabled: true,
                turned_off: Rc::new(RefCell::new(0)),
                errors: Rc::clone(&errors),
                activities: Rc::new(RefCell::new(0)),
            })),
        );
        f.handler
            .start_uri_lookup(12, "https://example.com", &[], 0)
            .unwrap();
        assert_eq!(*errors.borrow(), vec!["Error: boom"]);
        assert!(f.log_entries.borrow().is_empty());
        assert_eq!(*f.observer_calls.borrow(), vec![failure_call(12)]);
    }

    #[test]
    fn shutdown_only_when_initialized_and_resets_delegate() {
        let mut f = fixture(vec![Ok(vec![])], false);
        f.handler.shutdown_safe_browsing();
        assert_eq!(*f.shutdowns.borrow(), 0);
        f.handler.set_delegate(None, Some(Box::new(delegate(true))));
        f.handler
            .start_uri_lookup(13, "https://example.com", &[], 0)
            .unwrap();
        f.handler.shutdown_safe_browsing();
        assert_eq!(*f.shutdowns.borrow(), 1);
        // المفوَّض صُفّر فالحارس يرد بالفشل بلا طلب جديد.
        f.handler
            .start_uri_lookup(14, "https://example.com", &[], 0)
            .unwrap();
        assert_eq!(f.lookups.borrow().len(), 1);
        assert_eq!(f.observer_calls.borrow()[1], failure_call(14));
        // إيقاف ثانٍ بلا تهيئة لا شيء.
        f.handler.shutdown_safe_browsing();
        assert_eq!(*f.shutdowns.borrow(), 1);
    }

    #[cfg(debug_assertions)]
    #[test]
    #[should_panic(expected = "BraveSafeBrowsingApiHandlerDelegate has to be initialized")]
    fn set_delegate_null_debug_assert() {
        let mut f = fixture(vec![], false);
        f.handler.set_delegate(None, None);
    }

    // مراجعة 7: `getActivity()` وسيط مستمعي النجاح
    // والفشل معًا في الأصل فيُستدعى مرتين لكل طلب،
    // ولا يُستدعى في فرع الحارس.
    #[test]
    fn get_activity_called_twice_per_lookup_not_in_guard() {
        let mut f = fixture(vec![Ok(vec![])], false);
        let activities = Rc::new(RefCell::new(0));
        f.handler.set_delegate(
            None,
            Some(Box::new(RecordingDelegate {
                enabled: true,
                turned_off: Rc::new(RefCell::new(0)),
                errors: Rc::new(RefCell::new(Vec::new())),
                activities: Rc::clone(&activities),
            })),
        );
        f.handler
            .start_uri_lookup(20, "ftp://example.com", &[], 0)
            .unwrap();
        assert_eq!(*activities.borrow(), 0);
        f.handler
            .start_uri_lookup(21, "https://example.com", &[], 0)
            .unwrap();
        assert_eq!(*activities.borrow(), 2);
    }

    // مراجعة 7: `e.getMessage()` الفارغ `null` في Java
    // يظهر `null` في نص الخطأ كما الأصل.
    #[test]
    fn other_error_null_message_renders_null() {
        let mut f = fixture(vec![Err(SafetyNetError::Other { message: None })], false);
        let errors = Rc::new(RefCell::new(Vec::new()));
        f.handler.set_delegate(
            None,
            Some(Box::new(RecordingDelegate {
                enabled: true,
                turned_off: Rc::new(RefCell::new(0)),
                errors: Rc::clone(&errors),
                activities: Rc::new(RefCell::new(0)),
            })),
        );
        f.handler
            .start_uri_lookup(22, "https://example.com", &[], 0)
            .unwrap();
        assert_eq!(*errors.borrow(), vec!["Error: null"]);
        assert_eq!(*f.observer_calls.borrow(), vec![failure_call(22)]);
    }

    // بند 20 (د): غياب المراقب في فرع الحارس (الأصل
    // :96) خطأ قابل للالتقاط لا إنهاء عملية، والعمل
    // يكمل بعد ضبط مراقب.
    #[test]
    fn missing_observer_guard_returns_catchable_error() {
        let mut handler = BraveSafeBrowsingApiHandler::new(
            Box::new(FakeSafetyNet::default()),
            Box::new(FakeUrlUtil),
            Box::new(RecordingLog::default()),
            Box::new(FakeStatusCodes),
            BuildConfig {
                enable_asserts: false,
            },
        );
        assert_eq!(
            handler.start_uri_lookup(1, "https://example.com", &[], 0),
            Err(MissingObserverError)
        );
        assert_eq!(
            MissingObserverError.to_string(),
            "mObserver is null: NullPointerException in the original"
        );
        handler.set_observer(Some(Box::new(RecordingObserver::default())));
        handler
            .start_uri_lookup(2, "https://example.com", &[], 0)
            .unwrap();
    }

    // بند 20 (د): غياب المراقب عند ردّ النجاح (الأصل
    // :121) خطأ قابل للالتقاط، وتصفير المحاولات قبله
    // في الأصل قد وقع فعلًا.
    #[test]
    fn missing_observer_success_returns_catchable_error() {
        let mut f = fixture(vec![Ok(vec![])], false);
        f.handler.set_observer(None);
        f.handler
            .set_delegate(Some("key".to_string()), Some(Box::new(delegate(true))));
        assert_eq!(
            f.handler.start_uri_lookup(3, "https://example.com", &[], 0),
            Err(MissingObserverError)
        );
        assert_eq!(f.lookups.borrow().len(), 1);
        assert_eq!(f.handler.tries_count, 0);
        assert!(f.observer_calls.borrow().is_empty());
    }

    // بند 20 (د): غياب المراقب عند ردّ الفشل (الأصل
    // :208) يفكّ الاستدعاء قبل تصفير المحاولات الأخير
    // في مستمع الفشل، فتبقى المحاولة محسوبة كما
    // `NullPointerException` في الأصل.
    #[test]
    fn missing_observer_failure_skips_tries_reset() {
        let mut f = fixture(
            vec![Err(SafetyNetError::Other {
                message: Some("boom".to_string()),
            })],
            false,
        );
        f.handler.set_observer(None);
        f.handler
            .set_delegate(Some("key".to_string()), Some(Box::new(delegate(true))));
        assert_eq!(
            f.handler.start_uri_lookup(4, "https://example.com", &[], 0),
            Err(MissingObserverError)
        );
        assert_eq!(f.handler.tries_count, 1);
        assert!(f.observer_calls.borrow().is_empty());
    }
}
