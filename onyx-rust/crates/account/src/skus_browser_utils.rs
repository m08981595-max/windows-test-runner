/* Copyright (c) 2021 The Brave Authors. All rights reserved.
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this file,
 * You can obtain one at https://mozilla.org/MPL/2.0/. */

//! أدوات SKU في طبقة المتصفح — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفات:
//! - `components/skus/browser/skus_utils.h`
//! - `components/skus/browser/skus_utils.cc`
//!
//! اختبارات أسفل الملف تعكس
//! `components/skus/browser/skus_utils_unittest.cc`
//! باختباراته الستة بنفس البيانات والترتيب.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `net::registry_controlled_domains::
//!   GetDomainAndRegistry` مع `INCLUDE_PRIVATE_REGISTRIES`
//!   (Chromium `net/base/registry_controlled_domains/`،
//!   ليست في اللقطة): حد [`RegistryControlledDomains`]
//!   بالعملية المستدعاة فقط. قائمة اللواحق العامة
//!   (public suffix list) خلف الحد ولا تُخترع هنا ولا
//!   تُقرَّب باستخراج ساذج في كود الإنتاج.
//! - `PrefRegistrySimple` و`PrefService` و`base::DictValue`
//!   (Chromium): حدود في [`crate::bounds`]. مؤشرات الأصل
//!   هنا تُفك بلا `CHECK` (`registry->...` و
//!   `profile_prefs->...`)، فالمرجع غير الفارغ بالنوع
//!   هو المقابل ولا panic مخترع.
//! - `OFFICIAL_BUILD` وقت الترجمة في
//!   `GetDefaultEnvironment` ممثل بمدخل `official_build`
//!   حتى يُختبر الفرعان على أي مضيف؛ على بناء فعلي
//!   يمرر حد الربط قيمة البناء الحقيقية.
//! - نطاقات Brave (`brave.com` و`bravesoftware.com` و
//!   `brave.software`) باقية حرفيًا كما في الأصل؛ خدمة
//!   الحساب/الدفع والاشتراكات على سيرفرات Brave ليست
//!   في السورس وتحتاج مقابلًا عندنا، ولا تُخترع خدمة
//!   ولا قناة دفع.
//!
//! ## بند 19 في هذه الوحدة
//! - `NOTREACHED() << "Unsupported environment: " <<
//!   environment` في `GetDomain`: إيقاف فوري كما الأصل.
//!   في الاستدعاءات الأصلية البيئة من ثوابت `kEnv*`
//!   الثلاثة: افتراضي pref البيئة
//!   `GetDefaultEnvironment()` وكتّابها يمررون قيمًا من
//!   `GetEnvironmentForDomain`/الثوابت. لكن الـpref نصي
//!   (`brave.brave_vpn.env`)، فقيمة فاسدة مخزنة تصل إلى
//!   الفرع في الأصل نفسه وتوقفه؛ لا ندّعي استحالة
//!   مطلقة، بل نحفظ سلوك الأصل حرفيًا (بند 19: لا
//!   استبدال بقيمة آمنة ولا توسعة لأخطاء عادية).
//!   يقابله panic بنفس الرسالة، باختبار `should_panic`.
//! - `DCHECK(prefix == kProductTalk || prefix ==
//!   kProductVPN)` يقابله `debug_assert!` بنفس الشرط:
//!   يوقف في بناء debug ويختفي في release كما الأصل.
//! - `NOTIMPLEMENTED()` في `GetEnvironmentForDomain`
//!   ليس إيقافًا في الأصل: يسجّل ثم يعيد `""`، وهو
//!   محفوظ هنا إعادة `""` بلا panic (التسجيل عند حد
//!   الربط)؛ نطاق غريب خطأ عادي لا يُوسَّع له الإيقاف.

use crate::bounds::{DictValue, PrefRegistrySimple, PrefService};
use crate::skus_browser_pref_names::{K_SKUS_STATE, K_SKUS_STATE_MIGRATED_TO_LOCAL_STATE};

/// يقابل `kEnvProduction` في `skus`.
pub const K_ENV_PRODUCTION: &str = "production";
/// يقابل `kEnvStaging` في `skus`.
pub const K_ENV_STAGING: &str = "staging";
/// يقابل `kEnvDevelopment` في `skus`.
pub const K_ENV_DEVELOPMENT: &str = "development";

// These domain prefixes are passed in as part of a full domain (see GetDomain)
// A domain with product is used by the following SKU methods:
// - `credential_summary`
// - `prepare_credentials_presentation`
/// يقابل `kProductTalk` في `skus_utils.cc` (ثابت ملف،
/// غير معلن في الرأس).
const K_PRODUCT_TALK: &str = "talk";
/// يقابل `kProductVPN` في `skus_utils.cc` (ثابت ملف،
/// غير معلن في الرأس).
const K_PRODUCT_VPN: &str = "vpn";

/// حد `net::registry_controlled_domains` بقدر ما يستدعيه
/// هذا الملف.
pub trait RegistryControlledDomains {
    /// يقابل `GetDomainAndRegistry(domain,
    /// INCLUDE_PRIVATE_REGISTRIES)`: النطاق المسجل
    /// (eTLD+1) أو سلسلة فارغة إن لم يوجد.
    fn get_domain_and_registry(&self, domain: &str) -> String;
}

/// يقابل `GetDefaultEnvironment()` بفرعي
/// `#if defined(OFFICIAL_BUILD)` كما في الأصل؛ قيمة
/// البناء مدخل (انظر رأس الملف).
pub fn get_default_environment(official_build: bool) -> String {
    if official_build {
        K_ENV_PRODUCTION.to_string()
    } else {
        K_ENV_DEVELOPMENT.to_string()
    }
}

/// يقابل `GetVpnProductPrefix()`.
pub fn get_vpn_product_prefix() -> String {
    K_PRODUCT_VPN.to_string()
}

/// يقابل `GetDomain(const std::string& prefix, const
/// std::string& environment)` بفروعه وترتيبها كما في
/// الأصل. وسيط الرأس الثاني اسمه `domain` في الأصل
/// واسمه `environment` في التنفيذ؛ المعنى هو البيئة.
/// بيئة خارج الثلاث إيقاف فوري `NOTREACHED` كما الأصل
/// (بند 19، انظر رأس الملف).
pub fn get_domain(prefix: &str, environment: &str) -> String {
    debug_assert!(prefix == K_PRODUCT_TALK || prefix == K_PRODUCT_VPN);

    if environment == K_ENV_PRODUCTION {
        return format!("{prefix}.brave.com");
    } else if environment == K_ENV_STAGING {
        return format!("{prefix}.bravesoftware.com");
    } else if environment == K_ENV_DEVELOPMENT {
        return format!("{prefix}.brave.software");
    }

    panic!("Unsupported environment: {environment}");
}

/// يقابل `GetEnvironmentForDomain(const std::string&
/// domain)` بفروعه وترتيبها كما في الأصل. نطاق أساسي
/// خارج الثلاث يعيد `""` بعد `NOTIMPLEMENTED()` في
/// الأصل، بلا إيقاف (بند 19، انظر رأس الملف).
pub fn get_environment_for_domain(
    domain: &str,
    registry_controlled_domains: &dyn RegistryControlledDomains,
) -> String {
    let base_domain = registry_controlled_domains.get_domain_and_registry(domain);
    if base_domain == "brave.com" {
        return K_ENV_PRODUCTION.to_string();
    }
    if base_domain == "bravesoftware.com" {
        return K_ENV_STAGING.to_string();
    }
    if base_domain == "brave.software" {
        return K_ENV_DEVELOPMENT.to_string();
    }
    // NOTIMPLEMENTED() في الأصل: تسجيل فقط، ثم إعادة "".
    String::new()
}

/// يقابل `DomainIsForProduct(const std::string& domain,
/// const std::string& product)` كما في الأصل: موضع أول
/// ظهور لـ`product + "."` هو صفر.
pub fn domain_is_for_product(domain: &str, product: &str) -> bool {
    let index = domain.find(&format!("{product}."));
    index == Some(0)
}

/// يقابل `RegisterLocalStatePrefs(PrefRegistrySimple*
/// registry)` بترتيب التسجيل كما في الأصل. صيغة
/// `RegisterDictionaryPref` بلا افتراضي افتراضيها قاموس
/// فارغ في Chromium.
pub fn register_local_state_prefs(registry: &mut dyn PrefRegistrySimple) {
    registry.register_dictionary_pref(K_SKUS_STATE, DictValue::new());
    registry.register_boolean_pref(K_SKUS_STATE_MIGRATED_TO_LOCAL_STATE, false);
}

/// يقابل `RegisterProfilePrefsForMigration(
/// PrefRegistrySimple* registry)`.
pub fn register_profile_prefs_for_migration(registry: &mut dyn PrefRegistrySimple) {
    registry.register_dictionary_pref(K_SKUS_STATE, DictValue::new());
}

/// يقابل `MigrateSkusSettings(PrefService* profile_prefs,
/// PrefService* local_prefs)` بفروعه وترتيبها كما في
/// الأصل، ومنه نسخ القاموس قبل فحص علامة الترحيل.
pub fn migrate_skus_settings(
    profile_prefs: &mut dyn PrefService,
    local_prefs: &mut dyn PrefService,
) {
    if !profile_prefs.has_pref_path(K_SKUS_STATE) {
        return;
    }
    let obsolete_pref = profile_prefs.get_dict(K_SKUS_STATE).clone();
    if local_prefs.get_boolean(K_SKUS_STATE_MIGRATED_TO_LOCAL_STATE) {
        return;
    }
    local_prefs.set_dict(K_SKUS_STATE, obsolete_pref);
    local_prefs.set_boolean(K_SKUS_STATE_MIGRATED_TO_LOCAL_STATE, true);
    profile_prefs.clear_pref(K_SKUS_STATE);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bounds::TestingPrefServiceSimple;

    /// بديل اختبار لحد نطاقات التسجيل بقدر ما تحتاجه
    /// نطاقات اختبار الأصل فقط (نطاقات فرعية مباشرة
    /// لنطاقات Brave الثلاثة): آخر مقطعين. قائمة اللواحق
    /// العامة الحقيقية خلف حد Chromium ولا يدّعيها هذا
    /// البديل، ولا يستعمل في كود الإنتاج.
    struct TestRegistryControlledDomains;

    impl RegistryControlledDomains for TestRegistryControlledDomains {
        fn get_domain_and_registry(&self, domain: &str) -> String {
            let labels: Vec<&str> = domain.split('.').collect();
            if labels.len() < 2 {
                return String::new();
            }
            labels[labels.len() - 2..].join(".")
        }
    }

    /// انعكاس `TEST(SkusUtilsUnittest,
    /// GetDefaultEnvironment)` بفرعي `OFFICIAL_BUILD`
    /// كليهما (في الأصل يُبنى فرع واحد).
    #[test]
    fn get_default_environment_reflects_original() {
        assert_eq!(get_default_environment(true), K_ENV_PRODUCTION);
        assert_eq!(get_default_environment(false), K_ENV_DEVELOPMENT);
    }

    /// انعكاس `TEST(SkusUtilsUnittest,
    /// GetEnvironmentForDomain)` بحالاته الست بنفس
    /// البيانات والترتيب.
    #[test]
    fn get_environment_for_domain_reflects_original() {
        let domains = TestRegistryControlledDomains;
        assert_eq!(
            get_environment_for_domain("account.brave.com", &domains),
            K_ENV_PRODUCTION
        );
        assert_eq!(
            get_environment_for_domain("vpn.brave.com", &domains),
            K_ENV_PRODUCTION
        );

        assert_eq!(
            get_environment_for_domain("vpn.bravesoftware.com", &domains),
            K_ENV_STAGING
        );
        assert_eq!(
            get_environment_for_domain("account.bravesoftware.com", &domains),
            K_ENV_STAGING
        );

        assert_eq!(
            get_environment_for_domain("vpn.brave.software", &domains),
            K_ENV_DEVELOPMENT
        );
        assert_eq!(
            get_environment_for_domain("account.brave.software", &domains),
            K_ENV_DEVELOPMENT
        );
    }

    /// انعكاس `TEST(SkusUtilsUnittest, GetDomain)`
    /// بحالاته الست بنفس البيانات والترتيب.
    #[test]
    fn get_domain_reflects_original() {
        let domains = TestRegistryControlledDomains;
        assert_eq!(
            get_environment_for_domain(&get_domain("vpn", K_ENV_DEVELOPMENT), &domains),
            K_ENV_DEVELOPMENT
        );
        assert_eq!(
            get_environment_for_domain(&get_domain("talk", K_ENV_DEVELOPMENT), &domains),
            K_ENV_DEVELOPMENT
        );

        assert_eq!(
            get_environment_for_domain(&get_domain("vpn", K_ENV_STAGING), &domains),
            K_ENV_STAGING
        );
        assert_eq!(
            get_environment_for_domain(&get_domain("talk", K_ENV_STAGING), &domains),
            K_ENV_STAGING
        );

        assert_eq!(
            get_environment_for_domain(&get_domain("vpn", K_ENV_PRODUCTION), &domains),
            K_ENV_PRODUCTION
        );
        assert_eq!(
            get_environment_for_domain(&get_domain("talk", K_ENV_PRODUCTION), &domains),
            K_ENV_PRODUCTION
        );
    }

    /// انعكاس `TEST(SkusUtilsUnittest, DomainIsForProduct)`
    /// بحالاته الثلاث بنفس البيانات والترتيب.
    #[test]
    fn domain_is_for_product_reflects_original() {
        assert!(domain_is_for_product("vpn.brave.com", "vpn"));
        assert!(!domain_is_for_product("leo.brave.com", "vpn"));
        assert!(!domain_is_for_product("leon.brave.com", "leo"));
    }

    /// انعكاس `TEST(SkusUtilsUnittest, Migrate)` بنفس
    /// البيانات والتوقعات وترتيبها. قاموس JSON في الأصل
    /// مبني هنا بنفس البنية والقيم.
    #[test]
    fn migrate_reflects_original() {
        let mut profile_pref_service = TestingPrefServiceSimple::new();
        register_profile_prefs_for_migration(&mut profile_pref_service);
        let mut local_state_pref_service = TestingPrefServiceSimple::new();
        register_local_state_prefs(&mut local_state_pref_service);
        assert!(!local_state_pref_service.has_pref_path(K_SKUS_STATE_MIGRATED_TO_LOCAL_STATE));
        assert!(!local_state_pref_service.has_pref_path(K_SKUS_STATE));
        // { "skus": { "state": { "skus:development": "{}" } } }
        let skus_settings = DictValue::new().set(
            "skus",
            DictValue::new().set("state", DictValue::new().set("skus:development", "{}")),
        );
        profile_pref_service.set_dict(K_SKUS_STATE, skus_settings.clone());
        migrate_skus_settings(&mut profile_pref_service, &mut local_state_pref_service);

        assert!(!profile_pref_service.has_pref_path(K_SKUS_STATE));
        assert!(local_state_pref_service.has_pref_path(K_SKUS_STATE));
        assert_eq!(
            local_state_pref_service.get_dict(K_SKUS_STATE),
            &skus_settings
        );
        assert!(local_state_pref_service.has_pref_path(K_SKUS_STATE_MIGRATED_TO_LOCAL_STATE));
    }

    /// انعكاس `TEST(SkusUtilsUnittest, AlreadyMigrated)`
    /// بنفس البيانات والتوقعات وترتيبها.
    #[test]
    fn already_migrated_reflects_original() {
        let mut profile_pref_service = TestingPrefServiceSimple::new();
        register_profile_prefs_for_migration(&mut profile_pref_service);
        let mut local_state_pref_service = TestingPrefServiceSimple::new();
        register_local_state_prefs(&mut local_state_pref_service);
        local_state_pref_service.set_boolean(K_SKUS_STATE_MIGRATED_TO_LOCAL_STATE, true);
        // { "skus": { "state": { "migrated_to_local_state": true } } }
        let existing_skus = DictValue::new().set(
            "skus",
            DictValue::new().set(
                "state",
                DictValue::new().set("migrated_to_local_state", true),
            ),
        );
        local_state_pref_service.set_dict(K_SKUS_STATE, existing_skus.clone());
        // { "skus": { "state": { "development": "{}" } } }
        let skus_settings = DictValue::new().set(
            "skus",
            DictValue::new().set("state", DictValue::new().set("development", "{}")),
        );
        profile_pref_service.set_dict(K_SKUS_STATE, skus_settings);
        migrate_skus_settings(&mut profile_pref_service, &mut local_state_pref_service);

        assert!(local_state_pref_service.has_pref_path(K_SKUS_STATE));
        assert_eq!(
            local_state_pref_service.get_dict(K_SKUS_STATE),
            &existing_skus
        );
        assert!(local_state_pref_service.has_pref_path(K_SKUS_STATE_MIGRATED_TO_LOCAL_STATE));
    }

    /// مراجعة مستقلة: فرعا `MigrateSkusSettings` غير
    /// المغطيين باختبار الأصل، بسلوك الأصل حرفيًا:
    /// غياب pref البروفايل لا يرحّل ولا يضبط العلامة،
    /// والترحيل السابق يعود قبل `ClearPref` فيبقى pref
    /// البروفايل كما هو.
    #[test]
    fn migrate_branches_not_covered_by_original_test() {
        // لا pref بروفايل: عودة فورية، العلامة غير مضبوطة.
        let mut profile_pref_service = TestingPrefServiceSimple::new();
        register_profile_prefs_for_migration(&mut profile_pref_service);
        let mut local_state_pref_service = TestingPrefServiceSimple::new();
        register_local_state_prefs(&mut local_state_pref_service);
        migrate_skus_settings(&mut profile_pref_service, &mut local_state_pref_service);
        assert!(!local_state_pref_service.has_pref_path(K_SKUS_STATE));
        assert!(!local_state_pref_service.has_pref_path(K_SKUS_STATE_MIGRATED_TO_LOCAL_STATE));

        // مرحّل سابقًا: pref البروفايل يبقى (لا ClearPref).
        let skus_settings = DictValue::new().set("development", "{}");
        profile_pref_service.set_dict(K_SKUS_STATE, skus_settings.clone());
        local_state_pref_service.set_boolean(K_SKUS_STATE_MIGRATED_TO_LOCAL_STATE, true);
        migrate_skus_settings(&mut profile_pref_service, &mut local_state_pref_service);
        assert!(profile_pref_service.has_pref_path(K_SKUS_STATE));
        assert_eq!(profile_pref_service.get_dict(K_SKUS_STATE), &skus_settings);
        assert!(!local_state_pref_service.has_pref_path(K_SKUS_STATE));
    }

    /// بند 19: `NOTREACHED` في `GetDomain` إيقاف فوري
    /// عند بيئة خارج الثلاث كما في الأصل (انظر رأس
    /// الملف لحدود الاستحالة).
    #[test]
    #[should_panic(expected = "Unsupported environment: qa")]
    fn get_domain_unsupported_environment_stops_immediately() {
        get_domain("vpn", "qa");
    }

    /// بند 19: `DCHECK` البادئة يقابله `debug_assert!`:
    /// يوقف في debug كما الأصل.
    #[cfg(debug_assertions)]
    #[test]
    #[should_panic]
    fn get_domain_bad_prefix_debug_asserts() {
        get_domain("leo", K_ENV_PRODUCTION);
    }

    /// بند 19: في release يختفي `DCHECK` كما الأصل فيمر
    /// الفرع العادي وينتج النطاق.
    #[cfg(not(debug_assertions))]
    #[test]
    fn get_domain_bad_prefix_passes_in_release() {
        assert_eq!(get_domain("leo", K_ENV_PRODUCTION), "leo.brave.com");
    }

    /// بند 19: نطاق غريب في `GetEnvironmentForDomain`
    /// خطأ عادي يعيد `""` كما الأصل، بلا إيقاف.
    #[test]
    fn get_environment_for_unknown_domain_returns_empty() {
        let domains = TestRegistryControlledDomains;
        assert_eq!(get_environment_for_domain("example.com", &domains), "");
    }

    /// لا اختبار أصلي لـ`GetVpnProductPrefix`؛ اختبارنا
    /// على قيمته كما هي.
    #[test]
    fn vpn_product_prefix_value() {
        assert_eq!(get_vpn_product_prefix(), "vpn");
    }
}
