//! مضيف ONYX RUST على ويندوز (WebView2) — جانب المحرك فقط.
//!
//! المرجع: `docs/ENGINE-SPIKE-WEBVIEW2-AR.md` (ربط مباشر
//! `webview2-com =0.39.1`، لا wry) وحدود المحرك في
//! `crates/shell/src/engine.rs` (`EngineBoundary`): الـshell
//! والبيانات وShields لا تعرف WebView2؛ بينها وبينه هذه الحدود
//! الضيقة، حتى يبقى CEF بديلًا قابلًا للتركيب خلفها إن قلبت
//! بوابات القياس القرار.
//!
//! تقسيم الكريت:
//! - هذه المكتبة: منطق نقي بلا تبعيات ([`policy`] قرار الحجب،
//!   [`args`] تحليل الوسائط ووضع `--self-test`، [`eme`] صفحة فحص
//!   EME/DRM في WebView2 وتحليل نتيجتها وإعلان الشحن بلا DRM)
//!   يُختبر على أي نظام.
//! - الثنائي `onyx-rust-win-host`: على ويندوز مضيف حقيقي (نافذة
//!   Win32، بيئة/تحكم WebView2، تنقل، أحداث عنوان/اكتمال، اعتراض
//!   `WebResourceRequested`)؛ على غير ويندوز stub يعلن عدم الدعم
//!   برمز خروج مميز ولا يدّعي تشغيل محرك.
//!
//! حدود الإثبات صريحة: شكل نافذة المضيف مؤقت وليس واجهة التوأم
//! النهائية (SPEC-AR.md تنبيه 2026-12-17 23:32 Cairo: النهائي زي
//! Brave ويُثبت بلقطات جنب-بجنب). لا قدرة runtime تُعد مثبتة إلا
//! بتشغيل فعلي على ويندوز (CI بـ`--self-test` أو جهاز عبد الله
//! بإذنه)؛ التصريف المتقاطع وحده إثبات واجهات لا سلوك.

pub mod args;
pub mod eme;
pub mod policy;

pub use args::{parse_args, Args, Mode, USAGE};
pub use eme::{
    decode_execute_script_string, eme_playback_page_html, eme_probe_page_html, is_drm_key_system,
    parse_eme_playback_result, parse_eme_probe_result, EmePlaybackReport, EmeProbeReport,
    KeySystemResult, KeySystemStatus, EME_KEY_SYSTEMS, EME_PLAYBACK_DONE_TITLE, EME_PLAYBACK_FILE,
    EME_PLAYBACK_URL, EME_PROBE_DONE_TITLE, EME_PROBE_FILE, EME_PROBE_HOST, EME_PROBE_URL,
    EME_TEST_LICENSE_DENIED_URL, EME_TEST_LICENSE_URL, EME_TEST_MANIFEST_URL,
    NO_DRM_SHIP_DECLARATION_AR, NO_DRM_SHIP_DECLARATION_EN, SHAKA_PLAYER_CDN_URL,
};
pub use policy::{parse_host, BlockPolicy, Decision, RequestInfo, ResourceKind};

/// عنوان صفحة الاختبار الذاتي المتوقع في حدث تغير العنوان.
pub const SELF_TEST_TITLE: &str = "ONYX-SELF-TEST";

/// مضيف المورد الفرعي الذي يجب أن يحجبه الاعتراض في الاختبار
/// الذاتي. `.invalid` محجوز رسميًا ولا يحل أبدًا، فلا شبكة
/// حقيقية ناجحة حتى لو تسرب الطلب.
pub const SELF_TEST_BLOCKED_HOST: &str = "blocked.invalid";

/// صفحة الاختبار الذاتي: `data:` محلية بالكامل (لا شبكة)، فيها
/// عنوان معروف ومورد فرعي من [`SELF_TEST_BLOCKED_HOST`] لممارسة
/// اعتراض `WebResourceRequested` فعليًا داخل runtime.
/// مرمزة percent-encoding حتى تكون URI صالحة كما هي.
pub const SELF_TEST_URL: &str = "data:text/html;charset=utf-8,\
%3Ctitle%3EONYX-SELF-TEST%3C%2Ftitle%3E\
%3Ch1%3EONYX%20RUST%20win-host%20self-test%3C%2Fh1%3E\
%3Cimg%20src%3D%22https%3A%2F%2Fblocked.invalid%2Fonyx-self-test.png%22%20alt%3D%22%22%3E";

/// صفحة التشغيل العادي الافتراضية: `data:` محلية، لا وجهة
/// شبكية افتراضية ولا أي وجهة Brave. صفحة بداية التوأم الحقيقية
/// مسؤولية shell لاحقًا؛ هذه مجرد إثبات سطح صفحة داخل النافذة.
pub const DEFAULT_URL: &str = "data:text/html;charset=utf-8,\
%3Ctitle%3EONYX%20RUST%3C%2Ftitle%3E\
%3Ch1%3EONYX%20RUST%3C%2Fh1%3E\
%3Cp%3Ewin-host%20(WebView2)%20%E2%80%94%20temporary%20host%20window%2C%20not%20the%20final%20browser%20UI.%3C%2Fp%3E";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn self_test_page_is_local_with_known_title_and_blocked_resource() {
        assert!(SELF_TEST_URL.starts_with("data:text/html"));
        // العنوان والمورد المحجوب موجودان بصيغتهما المرمزة.
        assert!(SELF_TEST_URL.contains("ONYX-SELF-TEST"));
        assert!(SELF_TEST_URL.contains("blocked.invalid"));
        // لا عنوان شبكي آخر في الصفحة غير مورد الحجب المقصود.
        assert_eq!(SELF_TEST_URL.matches("https%3A").count(), 1);
    }

    #[test]
    fn default_page_is_local_and_declares_temporary_host() {
        assert!(DEFAULT_URL.starts_with("data:text/html"));
        assert!(!DEFAULT_URL.contains("https%3A"));
        assert!(DEFAULT_URL.contains("not%20the%20final"));
    }
}
