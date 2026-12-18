// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! جسر دمج shell (فريق C6-WALLET) — طبقة إعادة بناء من
//! عندنا وفق SPEC-AR.md بند 22، ليست ترجمة حرفية. غرضها
//! أن يستهلك `crates/shell` أسماء prefs كلمات المرور
//! المترجمة وقرار مسح المزامنة، وأن يطابق أصل الملء
//! التلقائي بدلالات خزنته الحالية (`vault::origin_of`)
//! من هنا بدل تكرارها، مع بوابة خاصة صريحة (REV4-02).
//!
//! حدود صريحة: لا خزنة ولا تشفير هنا (خزنة shell تبقى
//! عنده حتى يُترجم مكوّنها)، ولا أسرار تُقرأ أو تُطبع.
//! خطوات الربط في `docs/TEAM6-WALLET-AR.md`.

use crate::brave_sync_features::{BaseFeature, FeatureList};
use crate::wipe_model_upon_sync_disabled_behavior::{
    get_wipe_model_upon_sync_disabled_behavior, IsAccountStore, WipeModelUponSyncDisabledBehavior,
};

/// اسم pref السماح بالملء في النوافذ الخاصة كما الأصل.
pub use crate::pref_names::K_BRAVE_AUTOFILL_PRIVATE_WINDOWS as AUTOFILL_PRIVATE_WINDOWS_PREF;
/// اسم pref تفعيل ملء مدير كلمات المرور كما الأصل
/// (افتراضيه `true` في عميل الأصل؛ التسجيل عند shell).
pub use crate::pref_names::K_BRAVE_PASSWORD_MANAGER_FILL_ENABLED as PASSWORD_FILL_ENABLED_PREF;

/// أصل الموقع (`scheme://host[:port]`) بدلالات
/// `shell::vault::origin_of` الحالية حرفيًا: http/https
/// فقط، رفض userinfo، مضيف بأحرف ASCII مسموحة فقط
/// (IDN غير punycode و`_` يُرفضان، والنقطة الختامية
/// تبقى أصلًا مختلفًا لا يطابق المحفوظ بلا نقطة —
/// فاشل مغلق في المطابقة، حد REV4-03/13)، منفذ
/// افتراضي يُحذف وغيره يبقى،
/// وIPv6 بين قوسين. لا ملء عبر أصول مختلفة أبدًا.
pub fn origin_of(url: &str) -> Option<String> {
    let (scheme_raw, rest) = url.split_once("://")?;
    let scheme = scheme_raw.to_ascii_lowercase();
    if scheme != "http" && scheme != "https" {
        return None;
    }
    let hostport = rest.split(['/', '?', '#']).next()?;
    if hostport.is_empty() || hostport.contains('@') {
        return None;
    }
    let (host, port) = if let Some(stripped) = hostport.strip_prefix('[') {
        let (h, tail) = stripped.split_once(']')?;
        let port = if tail.is_empty() {
            None
        } else {
            Some(tail.strip_prefix(':')?.parse::<u16>().ok()?)
        };
        (format!("[{}]", h.to_ascii_lowercase()), port)
    } else if let Some((h, p)) = hostport.rsplit_once(':') {
        (h.to_ascii_lowercase(), Some(p.parse::<u16>().ok()?))
    } else {
        (hostport.to_ascii_lowercase(), None)
    };
    if host.is_empty()
        || !host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '[' | ']' | ':'))
    {
        return None;
    }
    let default_port = if scheme == "https" { 443 } else { 80 };
    match port {
        Some(p) if p != default_port => Some(format!("{scheme}://{host}:{p}")),
        _ => Some(format!("{scheme}://{host}")),
    }
}

/// هل يطابق أصل محفوظ رابطًا للملء؟ مطابقة تامة بعد
/// تقنين الرابط، كما `PasswordVault::for_url` في shell.
/// أصل محفوظ غير مقنّن (فيه userinfo مثلًا) لا يطابق
/// أبدًا — إدخال ميت لا تسرب (REV4-13؛ إصلاحه عند
/// الحفظ مسؤولية shell بأن يمرر `origin_of` أولًا).
pub fn fill_origin_matches(saved_origin: &str, url: &str) -> bool {
    origin_of(url).is_some_and(|origin| origin == saved_origin)
}

/// بوابة الملء/الحفظ (REV4-02): shell الحالي لا بوابة
/// عنده أصلًا، فهذه إضافة مقصودة لا مطابقة صامتة —
/// الملء مطفأ بالـpref يوقف الكل، والنافذة الخاصة لا
/// ملء/حفظ فيها إلا إن فعّل المستخدم pref الخاصة صراحة.
/// القيم الثلاث يقرأها shell من prefs/سياق النافذة.
pub fn autofill_allowed(
    fill_enabled: bool,
    is_private_window: bool,
    private_windows_pref: bool,
) -> bool {
    fill_enabled && (!is_private_window || private_windows_pref)
}

struct FixedFeatureList(bool);
impl FeatureList for FixedFeatureList {
    fn is_enabled(&self, _feature: BaseFeature) -> bool {
        self.0
    }
}

/// قرار مسح نموذج كلمات المرور عند تعطيل المزامنة،
/// تفويض للمنطق المترجم: `true` يعني امسح (Always).
/// `android_sync_in_profile_store` قيمة feature الأصل
/// الحالية يمررها shell (افتراضيها `false` مترجم في
/// [`crate::brave_sync_features`])؛ بلا مزامنة عندنا
/// اليوم لا يُستدعى هذا أصلًا (بند 6).
pub fn wipe_password_model_on_sync_disabled(
    is_account_store: bool,
    android_sync_in_profile_store: bool,
) -> bool {
    get_wipe_model_upon_sync_disabled_behavior(
        IsAccountStore(is_account_store),
        &FixedFeatureList(android_sync_in_profile_store),
    ) == WipeModelUponSyncDisabledBehavior::Always
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn origin_of_matches_shell_vault() {
        assert_eq!(
            origin_of("https://EXAMPLE.com:443/login?x=1").as_deref(),
            Some("https://example.com")
        );
        assert_eq!(
            origin_of("http://example.com:8080/").as_deref(),
            Some("http://example.com:8080")
        );
        assert_eq!(
            origin_of("https://[2001:DB8::1]:8443/a").as_deref(),
            Some("https://[2001:db8::1]:8443")
        );
        assert_eq!(origin_of("https://user@example.com/"), None);
        assert_eq!(origin_of("ftp://example.com/"), None);
        assert_eq!(origin_of("https://exam_ple.com/"), None);
        // نقطة ختامية: أصل مختلف كما shell، لا يطابق بلا نقطة.
        assert_eq!(
            origin_of("https://example.com./").as_deref(),
            Some("https://example.com.")
        );
        assert!(!fill_origin_matches(
            "https://example.com",
            "https://example.com./login"
        ));
        assert_eq!(origin_of("https:///path"), None);
        assert_eq!(origin_of("example.com"), None);
    }

    #[test]
    fn fill_match_is_exact_origin_only() {
        assert!(fill_origin_matches(
            "https://example.com",
            "https://example.com:443/login"
        ));
        assert!(!fill_origin_matches(
            "https://example.com",
            "http://example.com/login"
        ));
        assert!(!fill_origin_matches(
            "https://example.com",
            "https://sub.example.com/login"
        ));
        assert!(!fill_origin_matches(
            "https://user@example.com",
            "https://example.com/"
        ));
    }

    #[test]
    fn autofill_gate_private_and_pref() {
        assert!(autofill_allowed(true, false, false));
        assert!(!autofill_allowed(false, false, true));
        assert!(!autofill_allowed(true, true, false)); // خاص بلا pref: لا
        assert!(autofill_allowed(true, true, true));
        assert_eq!(
            AUTOFILL_PRIVATE_WINDOWS_PREF,
            "brave.autofill_private_windows"
        );
        assert_eq!(
            PASSWORD_FILL_ENABLED_PREF,
            "brave.password_manager.fill_enabled"
        );
    }

    #[test]
    fn wipe_decision_delegates_translated_logic() {
        assert!(wipe_password_model_on_sync_disabled(true, false));
        assert!(!wipe_password_model_on_sync_disabled(true, true));
        assert!(!wipe_password_model_on_sync_disabled(false, false));
        assert!(!wipe_password_model_on_sync_disabled(false, true));
    }
}
