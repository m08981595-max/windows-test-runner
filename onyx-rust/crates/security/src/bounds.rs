// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! حدود Chromium وAndroid وGoogle Play Services وV8/Blink
//! المشتركة لوحدات هذه الحزمة — ليست ترجمة لملف Brave
//! واحد، بل أنواع وواجهات رمزية بأسماء الأصل للأنواع التي
//! تستدعيها الوحدات المترجمة من خارج لقطة brave-core
//! (commit `94b90e57081f23ad4fed2e803cd5f06a5708a85b`،
//! 1.104.1): `SafeBrowsingApiHandler` و`Observer` و
//! `LookupResult` (`components/safe_browsing/android/`)،
//! و`android.webkit.URLUtil`، و`org.chromium.base.Log`،
//! و`org.chromium.build.BuildConfig`، وSafetyNet من
//! `com.google.android.gms.safetynet` (`SafetyNet` و
//! `SafeBrowsingThreat` و`SafetyNetStatusCodes`) و
//! `com.google.android.gms.common.api` (`ApiException` و
//! `CommonStatusCodes`)، وAndroidX Preference و
//! `RadioButtonWithDescription[AndAuxButton]`، وV8/Blink
//! لوحدتي safe_builtins.
//!
//! لا تنفيذ مخترع لسلوك Chromium أو GMS أو V8 هنا: القيم
//! الرقمية لثوابت GMS وAndroid غير موجودة في اللقطة فلم
//! تُخترع، والتمثيل رمزي بأسماء الأصل، والتنفيذ الحقيقي
//! (طلب SafetyNet الشبكي، فحص URLUtil، تسجيل Log، ربط
//! V8) عند حد الربط. بدائل الاختبار في ملفات الوحدات
//! نفسها بقدر ما تستعمله اختباراتنا فقط.

/// حد `org.chromium.base.Log.d(tag, msg)`.
pub trait Log {
    /// يقابل `Log.d(TAG, message)` في الأصل.
    fn d(&self, tag: &str, message: &str);
}

/// حد `android.webkit.URLUtil` بقدر ما يستعمله الأصل.
pub trait UrlUtil {
    /// يقابل `URLUtil.isHttpsUrl(uri)`.
    fn is_https_url(&self, uri: &str) -> bool;
    /// يقابل `URLUtil.isHttpUrl(uri)`.
    fn is_http_url(&self, uri: &str) -> bool;
}

/// يقابل `SafeBrowsingApiHandler.LookupResult` بقدر القيمتين
/// اللتين يستعملهما الأصل؛ قيمتاهما الرقميتان عند Chromium
/// وليستا في اللقطة فالتمثيل رمزي.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LookupResult {
    /// `LookupResult.SUCCESS`.
    Success,
    /// `LookupResult.FAILURE_API_CALL_TIMEOUT`.
    FailureApiCallTimeout,
}

/// حد `SafeBrowsingApiHandler.Observer` بقدر ما يستعمله
/// الأصل: `onUrlCheckDone(callbackId, result, threatType,
/// threatAttributes, responseStatus, checkDelta)`.
pub trait Observer {
    /// يقابل `Observer.onUrlCheckDone(...)` بنفس ترتيب الوسائط.
    fn on_url_check_done(
        &self,
        callback_id: i64,
        result: LookupResult,
        threat_type: i32,
        threat_attributes: &[i32],
        response_status: i32,
        check_delta: i64,
    );
}

/// يقابل `com.google.android.gms.common.api.ApiException`
/// بقدر ما يقرأه الأصل: `getStatusCode()` ومقارنتاه بـ
/// `CommonStatusCodes.API_NOT_CONNECTED` و
/// `SafetyNetStatusCodes.SAFE_BROWSING_API_NOT_INITIALIZED`.
/// قيمتا الثابتين عند GMS وليستا في اللقطة، فتصنيف رمز
/// الحالة يأتي من حد الربط بعلمين ولا تُخترع قيمتهما.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApiException {
    /// يقابل `apiException.getStatusCode()`.
    pub status_code: i32,
    /// `getStatusCode() == CommonStatusCodes.API_NOT_CONNECTED`.
    pub is_api_not_connected: bool,
    /// `getStatusCode() ==
    /// SafetyNetStatusCodes.SAFE_BROWSING_API_NOT_INITIALIZED`.
    pub is_safe_browsing_api_not_initialized: bool,
}

/// خطأ مهمة SafetyNet كما يفرّع عليه الأصل في مستمع الفشل:
/// `ApiException` أو أي خطأ آخر (`e.getMessage()`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SafetyNetError {
    /// فرع `e instanceof ApiException`.
    ApiException(ApiException),
    /// فرع الخطأ الآخر المجهول؛ النص يقابل `e.getMessage()`
    /// و`None` يقابل `null` في Java فيظهر `null` في نص
    /// الخطأ كما تركيب `"Error: " + e.getMessage()` الأصلي.
    Other {
        /// يقابل `e.getMessage()`؛ `None` هو `null`.
        message: Option<String>,
    },
}

/// حد عميل SafetyNet (`SafetyNet.getClient(...)`) بقدر ما
/// يستعمله الأصل. الأصل غير متزامن بمستمعي نجاح/فشل على
/// `Activity`؛ هنا النتيجة متزامنة عند الحد، وترتيب
/// الفروع والقرارات كما الأصل، والتوقيت الفعلي عند الربط.
pub trait SafetyNetClient {
    /// يقابل `lookupUri(uri, apiKey, threatTypes)`؛ النجاح
    /// قائمة أنواع تهديد `SafeBrowsingThreat.getThreatType()`
    /// بترتيب `getDetectedThreats()`.
    fn lookup_uri(
        &self,
        uri: &str,
        api_key: Option<&str>,
        threat_types: &[i32],
    ) -> Result<Vec<i32>, SafetyNetError>;
    /// يقابل `initSafeBrowsing()`.
    fn init_safe_browsing(&self);
    /// يقابل `shutdownSafeBrowsing()`.
    fn shutdown_safe_browsing(&self);
}

/// حد `CommonStatusCodes.getStatusCodeString(statusCode)`.
pub trait CommonStatusCodes {
    /// يقابل `CommonStatusCodes.getStatusCodeString(code)`.
    fn get_status_code_string(&self, status_code: i32) -> String;
}

/// يقابل `org.chromium.build.BuildConfig.ENABLE_ASSERTS`
/// بقدر ما يقرأه الأصل؛ قيمته من إعداد البناء عند الربط.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BuildConfig {
    /// `BuildConfig.ENABLE_ASSERTS`.
    pub enable_asserts: bool,
}

/// رمز `android.app.Activity` الذي يعيده المفوَّض في الأصل
/// ليكون منفّذ مستمعي SafetyNet؛ لا سلوك له هنا.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Activity;

/// يقابل `android.view.View.GONE` رمزيًا؛ قيمته الرقمية
/// عند Android وليست في اللقطة فلم تُخترع.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewVisibility {
    /// `View.GONE`.
    Gone,
}

/// حد زر `RadioButtonWithDescriptionAndAuxButton` بقدر ما
/// يستعمله الأصل: `setVisibility(View.GONE)`.
pub trait EnhancedProtectionButton {
    /// يقابل `setVisibility(visibility)`.
    fn set_visibility(&self, visibility: ViewVisibility);
}

/// حد زر `RadioButtonWithDescription` بقدر ما يستعمله
/// الأصل: `setDescriptionText(text)`.
pub trait NoProtectionButton {
    /// يقابل `setDescriptionText(text)`.
    fn set_description_text(&self, text: &str);
}

/// حد `androidx.preference.PreferenceViewHolder` بقدر ما
/// يستعمله الأصل: `findViewById(R.id.enhanced_protection)`
/// و`findViewById(R.id.no_protection)`؛ معرّفا الموارد عند
/// Chromium وليسا في اللقطة فالبحث بالاسم الرمزي هنا.
pub trait PreferenceViewHolder {
    /// يقابل `findViewById(R.id.enhanced_protection)`.
    fn find_enhanced_protection(&self) -> Option<&dyn EnhancedProtectionButton>;
    /// يقابل `findViewById(R.id.no_protection)`.
    fn find_no_protection(&self) -> Option<&dyn NoProtectionButton>;
}
