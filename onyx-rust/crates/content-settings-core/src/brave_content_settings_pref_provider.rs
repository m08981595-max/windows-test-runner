// Copyright (c) 2019 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at http://mozilla.org/MPL/2.0/.

//! ترجمة حرفية من
//! `components/content_settings/core/browser/brave_content_settings_pref_provider.{h,cc}`
//! واختبارها `brave_content_settings_pref_provider_unittest.cc`
//! (commit `94b90e57081f23ad4fed2e803cd5f06a5708a85b`) بقدر ما هو نقي.
//!
//! حدود Chromium صريحة لا تنفيذ مخترع: `PrefService` مخزن قيم
//! مسجّلة، والأساس `content_settings::PrefProvider` قواعد مدعومة
//! بقواميس `profile.content_settings.exceptions.*` كما يقرؤها
//! الاختبار مباشرة، وسجلّا الإعدادات خريطة أسماء، وميزات
//! Google Sign-In وShred و`BUILDFLAG(IS_ANDROID)` والوقت مدخلات.
//! كل تبسيط عيب CSET في `docs/WAVE13-CONTENT-SETTINGS-AR.md`.
//!
//! بندا 19/20: `CHECK_DEREF(rule.get())` بمواضعه الثمانية إيقاف
//! فوري `panic!` باختبار `should_panic` لكل موضع (موضع 1055 غير
//! قابل للوصول في التدفق لأن 1053 يفحص المؤشر نفسه قبله، فيُختبر
//! مقابله مباشرة)؛ `DCHECK` بـ`debug_assert!` فقط؛ و`.at()` على
//! خرائط الكوكيز يرمي في الأصل فيقابله `panic!` باختبار لكل موضع.

use std::collections::BTreeMap;

use crate::bounds::{
    content_setting_to_value, sort_rules_by_specificity, value_to_content_setting, value_to_time,
    CompareResult, ContentSetting, ContentSettingConstraints, ContentSettingsPattern,
    ContentSettingsType, DictValue, Gurl, OriginValueMap, Rule, RuleMetaData, SessionModel, Time,
    Value,
};
use crate::brave_content_settings_utils::{
    convert_pattern_to_wildcard_scheme_and_port, get_session_model_from_dictionary,
    get_shields_content_settings_types, get_shields_setting_user_prefs_path,
    is_shields_content_settings_type, is_shields_content_settings_type_name,
};
use crate::brave_shield_constants::{
    K_BRAVE_SHIELDS, K_OBSOLETE_ADS, K_OBSOLETE_COOKIES, K_OBSOLETE_COSMETIC_FILTERING,
    K_OBSOLETE_SHIELDS_COOKIES,
};
use crate::content_settings_util::create_domain_pattern;

/// Migration pref key for Brave Remember 1P Storage to Auto Shred feature
pub const K_BRAVE_REMEMBER_1P_STORAGE_MIGRATION: &str = "brave.brave_remember_1p_storage_migration";

// من components/constants/pref_names.h بنفس القيم.
pub const K_GOOGLE_LOGIN_CONTROL_TYPE: &str = "brave.google_login_default";
pub const K_BRAVE_SHIELDS_SETTINGS_VERSION: &str = "brave.shields_settings_version";

const K_OBSOLETE_SHIELD_COOKIES: &str = "profile.content_settings.exceptions.shieldsCookies";
const K_BRAVE_SHIELDS_FP_SETTINGS_MIGRATION: &str = "brave.shields_fp_settings_migration";
const K_COSMETIC_FILTERING_MIGRATION: &str = "brave.cosmetic_filtering_migration";

const K_UNUSED_SITE_PERMISSIONS: &str = "unused_site_permissions";

const K_OBSOLETE_BRAVE_LOCALHOST_PERMISSION: &str = "brave_localhost_access";

const K_EXPIRATION_PATH: &str = "expiration";
const K_LAST_MODIFIED_PATH: &str = "last_modified";
const K_SESSION_MODEL_PATH: &str = "model";
const K_SETTING_PATH: &str = "setting";
const K_PER_RESOURCE_PATH: &str = "per_resource";

// من components/google_sign_in_permission/google_sign_in_permission_util.cc
const K_GOOGLE_AUTH_PATTERN: &str = "https://accounts.google.com/o/oauth2/auth/*";
const K_FIREBASE_PATTERN: &str = "https://[*.]firebaseapp.com/__/auth/*";

pub fn get_google_auth_pattern() -> ContentSettingsPattern {
    ContentSettingsPattern::from_string(K_GOOGLE_AUTH_PATTERN)
}
pub fn get_firebase_auth_pattern() -> ContentSettingsPattern {
    ContentSettingsPattern::from_string(K_FIREBASE_PATTERN)
}

/// يقابل `brave_shields::mojom::AutoShredMode`
/// (shields_settings.mojom بنفس الترتيب والقيم).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum AutoShredMode {
    Never = 0,
    LastTabClosed = 1,
    AppExit = 2,
}

/// يقابل `brave_shields::ControlType`
/// (brave_shields_settings_values.h بنفس الترتيب والقيم).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ControlType {
    Allow = 0,
    Block = 1,
    BlockThirdParty = 2,
    Default = 3,
}

/// يقابل `CosmeticFilteringSetting::ToValue`: قاموس بمفتاح اسم النوع.
pub fn cosmetic_filtering_setting_to_value(setting: ControlType) -> Value {
    let mut dict = DictValue::new();
    dict.set(
        crate::brave_shield_constants::K_COSMETIC_FILTERING,
        Value::Int(setting as i32),
    );
    Value::Dict(dict)
}

/// يقابل `AutoShredSetting::ToValue`: قاموس بمفتاح اسم النوع.
pub fn auto_shred_setting_to_value(setting: AutoShredMode) -> Value {
    let mut dict = DictValue::new();
    dict.set(
        crate::brave_shield_constants::K_BRAVE_AUTO_SHRED,
        Value::Int(setting as i32),
    );
    Value::Dict(dict)
}

fn clone_rule(original_rule: &Rule) -> Rule {
    Rule::new(
        original_rule.primary_pattern.clone(),
        original_rule.secondary_pattern.clone(),
        original_rule.value.clone(),
        original_rule.metadata.clone(),
    )
}

/// مقابل `CHECK_DEREF(rule.get())`: إيقاف فوري كما الأصل (بندا 19/20).
/// الفرع مستحيل الحدوث من مكرّر سليم لأن `HasNext()` تعني قاعدة
/// موجودة؛ وقوعه خطأ برمجة في الحدّ لا خطأ تشغيل عادي.
fn check_deref(rule: Option<Rule>, site_line: u32) -> Rule {
    match rule {
        Some(rule) => rule,
        None => panic!(
            "CHECK_DEREF failed: rule.get() at \
             brave_content_settings_pref_provider.cc:{site_line}"
        ),
    }
}

/// فكّ قاعدة مكرّر يفكّها الأصل مباشرة (`rule->...`) بلا فحص:
/// غيابها مع `HasNext()` خطأ برمجة في الحدّ ينهار في الأصل،
/// فلا تُتخطى صامتًا هنا (مراجعة R10).
fn deref_rule(rule: Option<Rule>, site: &str) -> Rule {
    match rule {
        Some(rule) => rule,
        None => panic!("null rule dereference at {site}"),
    }
}

fn remember_1p_storage_value_to_auto_shred_mode(value: &Value) -> AutoShredMode {
    if value_to_content_setting(value) == ContentSetting::Block {
        AutoShredMode::LastTabClosed
    } else {
        AutoShredMode::Never
    }
}

fn is_active(cookie_rule: Option<&Rule>, shield_rules: &[Rule]) -> bool {
    debug_assert!(cookie_rule.is_some());
    // في الأصل فكّ مؤشر فارغ بعد DCHECK سلوك غير معرّف في release؛
    // المقابل الآمن هنا false موثّق كعيب حدّي.
    let Some(cookie_rule) = cookie_rule else {
        return false;
    };
    // don't include default rules in the iterator
    if cookie_rule.primary_pattern == ContentSettingsPattern::wildcard()
        && cookie_rule.secondary_pattern == ContentSettingsPattern::wildcard()
    {
        return false;
    }

    for shield_rule in shield_rules {
        let primary_compare = shield_rule
            .primary_pattern
            .compare(&cookie_rule.secondary_pattern);
        if primary_compare == CompareResult::Identity || primary_compare == CompareResult::Successor
        {
            return value_to_content_setting(&shield_rule.value) != ContentSetting::Block;
        }
    }

    true
}

// ---------------------------------------------------------------------------
// حدود PrefService والسجلّات
// ---------------------------------------------------------------------------

/// حدّ `PrefService`: قيم مستخدم وافتراضيات مسجّلة.
#[derive(Clone, Debug, Default)]
pub struct PrefStore {
    values: BTreeMap<String, Value>,
    defaults: BTreeMap<String, Value>,
}

impl PrefStore {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn register_integer_pref(&mut self, name: &str, default: i32) {
        self.defaults.insert(name.to_string(), Value::Int(default));
    }
    pub fn register_boolean_pref(&mut self, name: &str, default: bool) {
        self.defaults.insert(name.to_string(), Value::Bool(default));
    }
    pub fn register_dictionary_pref(&mut self, name: &str) {
        self.defaults
            .insert(name.to_string(), Value::Dict(DictValue::new()));
    }
    pub fn register_value_pref(&mut self, name: &str, default: Value) {
        self.defaults.insert(name.to_string(), default);
    }
    fn check_registered(&self, name: &str) {
        if !self.find_preference(name) {
            panic!("CHECK failed: HasPrefPath({name})");
        }
    }
    /// يقابل `FindPreference(name) != nullptr`.
    pub fn find_preference(&self, name: &str) -> bool {
        self.defaults.contains_key(name)
    }
    /// يقابل `HasPrefPath`: وجود قيمة مستخدم عند المسار.
    pub fn has_pref_path(&self, name: &str) -> bool {
        self.values.contains_key(name)
    }
    fn get_value(&self, name: &str) -> Option<Value> {
        self.values
            .get(name)
            .cloned()
            .or_else(|| self.defaults.get(name).cloned())
    }
    /// يقابل `GetDict`: في الأصل `CHECK` على تسجيل الـpref؛ غياب
    /// التسجيل خطأ برمجة فيقابله إيقاف فوري (بندا 19/20).
    pub fn get_dict(&self, name: &str) -> DictValue {
        self.check_registered(name);
        match self.get_value(name) {
            Some(Value::Dict(dict)) => dict,
            // نوع خاطئ خطأ برمجة لا قيمة آمنة (بندا 19/20).
            _ => panic!("CHECK failed: GetDict({name}) is not a dictionary pref"),
        }
    }
    pub fn set_dict(&mut self, name: &str, dict: DictValue) {
        self.check_registered(name);
        self.values.insert(name.to_string(), Value::Dict(dict));
    }
    pub fn set_value(&mut self, name: &str, value: Value) {
        self.check_registered(name);
        self.values.insert(name.to_string(), value);
    }
    pub fn clear_pref(&mut self, name: &str) {
        self.values.remove(name);
    }
    pub fn get_integer(&self, name: &str) -> i32 {
        self.check_registered(name);
        match self.get_value(name) {
            Some(Value::Int(v)) => v,
            _ => panic!("CHECK failed: GetInteger({name}) is not an integer pref"),
        }
    }
    pub fn set_integer(&mut self, name: &str, value: i32) {
        self.check_registered(name);
        self.values.insert(name.to_string(), Value::Int(value));
    }
    pub fn get_boolean(&self, name: &str) -> bool {
        self.check_registered(name);
        match self.get_value(name) {
            Some(Value::Bool(v)) => v,
            _ => panic!("CHECK failed: GetBoolean({name}) is not a boolean pref"),
        }
    }
    pub fn set_boolean(&mut self, name: &str, value: bool) {
        self.check_registered(name);
        self.values.insert(name.to_string(), Value::Bool(value));
    }
    /// يقابل `defaults()->GetValue(name, nullptr)`.
    pub fn defaults_get_value(&self, name: &str) -> Option<Value> {
        self.defaults.get(name).cloned()
    }
}

/// حدّ `WebsiteSettingsInfo` بالحقلين المستعملين.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WebsiteSettingsInfo {
    pub pref_name: String,
    pub default_value_pref_name: String,
}

/// أسماء prefs الأنواع: Shields من خريطتها، وبقية Brave من
/// `chromium_src/.../content_settings_registry.cc` في اللقطة نفسها
/// (brave_remember_1p_storage وbrave_google_sign_in وغيرها).
/// اسما Chromium الداخليان cookies/javascript حدّيان (CSET-07).
fn default_website_settings_info(content_type: ContentSettingsType) -> Option<WebsiteSettingsInfo> {
    use ContentSettingsType::*;
    let name = if is_shields_content_settings_type(content_type) {
        crate::brave_content_settings_utils::get_shields_content_type_name(content_type).to_string()
    } else {
        match content_type {
            Cookies => "cookies",
            Javascript => "javascript",
            Autoplay => "autoplay",
            RevokedUnusedSitePermissions => "unused_site_permissions",
            BraveSpeedreader => "braveSpeedreader",
            BraveEthereum => "brave_ethereum",
            BraveSolana => "brave_solana",
            BraveGoogleSignIn => "brave_google_sign_in",
            BraveHttpsUpgrade => "httpsUpgrades",
            BraveRemember1pStorage => "brave_remember_1p_storage",
            BraveOpenAiChat => "brave_open_ai_chat",
            BraveWebcompatNone => "brave-webcompat-none",
            BraveWebcompatAudio => "brave-webcompat-audio",
            BraveWebcompatCanvas => "brave-webcompat-canvas",
            BraveWebcompatDeviceMemory => "brave-webcompat-device-memory",
            BraveWebcompatEventSourcePool => "brave-webcompat-event-source-pool",
            BraveWebcompatFont => "brave-webcompat-font",
            BraveWebcompatHardwareConcurrency => "brave-webcompat-hardware-concurrency",
            BraveWebcompatKeyboard => "brave-webcompat-keyboard",
            BraveWebcompatLanguage => "brave-webcompat-language",
            BraveWebcompatMediaDevices => "brave-webcompat-media-devices",
            BraveWebcompatPlugins => "brave-webcompat-plugins",
            BraveWebcompatScreen => "brave-webcompat-screen",
            BraveWebcompatSpeechSynthesis => "brave-webcompat-speech-synthesis",
            BraveWebcompatUsbDeviceSerialNumber => "brave-webcompat-usb-device-serial-number",
            BraveWebcompatUserAgent => "brave-webcompat-user-agent",
            BraveWebcompatWebgl => "brave-webcompat-webgl",
            BraveWebcompatWebgl2 => "brave-webcompat-webgl2",
            BraveWebcompatWebgpu => "brave-webcompat-webgpu",
            BraveWebcompatWebSocketsPool => "brave-webcompat-web-sockets-pool",
            BraveShieldsMetadata => "braveShieldsMetadata",
            BraveCardano => "brave_cardano",
            BravePsst => "bravePsst",
            BravePolkadot => "brave_polkadot",
            BraveWalletAccounts => "brave_wallet_accounts",
            // BraveWebcompatAll حدّ نطاق التكرار في السجلّ لا نوع مسجّل،
            // وDefault لا اسم له.
            Default | BraveWebcompatAll => return None,
            _ => return None,
        }
        .to_string()
    };
    Some(WebsiteSettingsInfo {
        pref_name: get_shields_setting_user_prefs_path(&name),
        default_value_pref_name: format!("profile.default_content_setting_values.{name}"),
    })
}

/// مدخلات حدّية للمزوّد: ميزات ومنصّة ووقت.
#[derive(Clone, Copy, Debug)]
pub struct BravePrefProviderConfig {
    pub google_sign_in_feature_enabled: bool,
    pub shred_feature_enabled: bool,
    pub is_android: bool,
    pub now: Time,
}

impl Default for BravePrefProviderConfig {
    fn default() -> Self {
        BravePrefProviderConfig {
            google_sign_in_feature_enabled: false,
            shred_feature_enabled: false,
            is_android: false,
            now: Time::null(),
        }
    }
}

/// With this subclass, shields configuration is persisted across sessions.
pub struct BravePrefProvider {
    prefs: PrefStore,
    off_the_record: bool,
    store_last_modified: bool,
    config: BravePrefProviderConfig,
    cookie_rules: BTreeMap<bool, OriginValueMap>,
    brave_cookie_rules: BTreeMap<bool, Vec<Rule>>,
    brave_shield_down_rules: BTreeMap<bool, Vec<Rule>>,
    initialized: bool,
    /// يقابل `PrefChangeRegistrar` بأسماء الـprefs المراقبة.
    observed_prefs: Vec<String>,
    /// إشعارات `Notify` المسجّلة للفحص (حدّ المراقبين).
    notifications: Vec<(
        ContentSettingsPattern,
        ContentSettingsPattern,
        ContentSettingsType,
    )>,
    /// رسائل `LOG(ERROR)` المسجّلة للفحص.
    log_errors: Vec<String>,
    /// تجاوز سجلّ الإعدادات لاختبار غياب التسجيل (حدّ).
    registry_overrides: BTreeMap<ContentSettingsType, Option<WebsiteSettingsInfo>>,
    /// قواعد محقونة لمكرّر الأساس لاختبار CHECK_DEREF (حدّ).
    injected_rules: BTreeMap<ContentSettingsType, Vec<Option<Rule>>>,
    shutdown: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CookieType {
    RegularCookie,
    ShieldsDownCookie,
    CustomShieldsCookie,
    GoogleSignInCookie,
}

impl BravePrefProvider {
    // static
    pub fn copy_plugin_settings_for_migration(prefs: &mut PrefStore) {
        if !prefs.has_pref_path("profile.content_settings.exceptions.plugins") {
            return;
        }

        let plugins = prefs.get_dict("profile.content_settings.exceptions.plugins");
        prefs.set_dict("brave.migrate.content_settings.exceptions.plugins", plugins);

        // Upstream won't clean this up for ANDROID, need to do it ourselves.
        prefs.clear_pref("profile.content_settings.exceptions.plugins");
    }

    pub fn new(
        prefs: PrefStore,
        off_the_record: bool,
        store_last_modified: bool,
        _restore_session: bool,
        config: BravePrefProviderConfig,
    ) -> Self {
        let mut provider = BravePrefProvider {
            prefs,
            off_the_record,
            store_last_modified,
            config,
            cookie_rules: BTreeMap::new(),
            brave_cookie_rules: BTreeMap::new(),
            brave_shield_down_rules: BTreeMap::new(),
            initialized: false,
            observed_prefs: Vec::new(),
            notifications: Vec::new(),
            log_errors: Vec::new(),
            registry_overrides: BTreeMap::new(),
            injected_rules: BTreeMap::new(),
            shutdown: false,
        };
        provider.discard_obsolete_preferences();

        // pref_change_registrar_.Init(prefs) + Add(kGoogleLoginControlType)
        provider
            .observed_prefs
            .push(K_GOOGLE_LOGIN_CONTROL_TYPE.to_string());

        provider.migrate_shields_settings(off_the_record);
        provider.migrate_fingerprinting_setings_to_origin_scoped();
        provider.migrate_cosmetic_filtering_settings();
        provider.migrate_brave_remember_1p_storage_to_auto_shred();

        provider.on_cookie_settings_changed(ContentSettingsType::BraveCookies);

        // Enable change notifications after initial setup to avoid notification
        // spam
        provider.initialized = true;
        // AddObserver(this)
        provider
    }

    pub fn shutdown_on_ui_thread(&mut self) {
        // RemoveObserver(this); pref_change_registrar_.RemoveAll();
        // PrefProvider::ShutdownOnUIThread();
        self.observed_prefs.clear();
        self.shutdown = true;
    }
    pub fn is_shutdown(&self) -> bool {
        self.shutdown
    }
    pub fn prefs(&self) -> &PrefStore {
        &self.prefs
    }
    pub fn prefs_mut(&mut self) -> &mut PrefStore {
        &mut self.prefs
    }
    pub fn notifications(
        &self,
    ) -> &[(
        ContentSettingsPattern,
        ContentSettingsPattern,
        ContentSettingsType,
    )] {
        &self.notifications
    }
    pub fn log_errors(&self) -> &[String] {
        &self.log_errors
    }
    pub fn set_registry_override(
        &mut self,
        content_type: ContentSettingsType,
        info: Option<WebsiteSettingsInfo>,
    ) {
        self.registry_overrides.insert(content_type, info);
    }
    pub fn inject_base_rules(
        &mut self,
        content_type: ContentSettingsType,
        rules: Vec<Option<Rule>>,
    ) {
        self.injected_rules.insert(content_type, rules);
    }

    fn website_settings_info(
        &self,
        content_type: ContentSettingsType,
    ) -> Option<WebsiteSettingsInfo> {
        if let Some(info) = self.registry_overrides.get(&content_type) {
            return info.clone();
        }
        default_website_settings_info(content_type)
    }

    // static
    pub fn register_profile_prefs(registry: &mut PrefStore) {
        // PrefProvider::RegisterProfilePrefs(registry) — حدّ: تسجيل
        // قواميس استثناءات الأنواع المستعملة.
        for content_type in [
            ContentSettingsType::Cookies,
            ContentSettingsType::Javascript,
            ContentSettingsType::BraveRemember1pStorage,
            ContentSettingsType::BraveGoogleSignIn,
            ContentSettingsType::RevokedUnusedSitePermissions,
        ] {
            if let Some(info) = default_website_settings_info(content_type) {
                registry.register_dictionary_pref(&info.pref_name);
                // قيم السجلّ الافتراضية من chromium_src في اللقطة:
                // Remember1P سماح ما لم تُفعّل ميزة النسيان (مدخل
                // حدّي غير ممثّل هنا)، وGoogle Sign-In سؤال.
                let default = match content_type {
                    ContentSettingsType::BraveRemember1pStorage => ContentSetting::Allow,
                    ContentSettingsType::BraveGoogleSignIn => ContentSetting::Ask,
                    _ => ContentSetting::Default,
                };
                registry.register_integer_pref(&info.default_value_pref_name, default as i32);
            }
        }
        for content_type in get_shields_content_settings_types() {
            if let Some(info) = default_website_settings_info(*content_type) {
                registry.register_dictionary_pref(&info.pref_name);
                // افتراضيات Shields من سجلّ اللقطة؛ التجميل وAutoShred
                // قاموسيان بقيمتيهما الافتراضيتين.
                let default = match content_type {
                    ContentSettingsType::BraveCosmeticFiltering => {
                        cosmetic_filtering_setting_to_value(ControlType::BlockThirdParty)
                    }
                    ContentSettingsType::BraveAutoShred => {
                        auto_shred_setting_to_value(AutoShredMode::Never)
                    }
                    ContentSettingsType::BraveCookies | ContentSettingsType::BraveShields => {
                        content_setting_to_value(ContentSetting::Allow)
                    }
                    ContentSettingsType::BraveFingerprintingV2 => {
                        content_setting_to_value(ContentSetting::Ask)
                    }
                    _ => content_setting_to_value(ContentSetting::Block),
                };
                registry.register_value_pref(&info.default_value_pref_name, default);
            }
        }
        // Register shields settings migration pref.
        registry.register_integer_pref(K_BRAVE_SHIELDS_SETTINGS_VERSION, 1);

        // migration of obsolete plugin prefs
        registry.register_dictionary_pref("brave.migrate.content_settings.exceptions.plugins");

        // This path is no longer registered upstream but we still need it to
        // migrate Shields settings away from ResourceIdentifier.
        if registry
            .defaults_get_value("profile.content_settings.exceptions.plugins")
            .is_none()
        {
            registry.register_dictionary_pref("profile.content_settings.exceptions.plugins");
        }

        registry.register_boolean_pref(K_BRAVE_SHIELDS_FP_SETTINGS_MIGRATION, false);
        registry.register_dictionary_pref(K_OBSOLETE_SHIELD_COOKIES);

        registry.register_dictionary_pref(&get_shields_setting_user_prefs_path(
            K_OBSOLETE_COSMETIC_FILTERING,
        ));
        registry.register_boolean_pref(K_COSMETIC_FILTERING_MIGRATION, false);
        registry.register_boolean_pref(K_BRAVE_REMEMBER_1P_STORAGE_MIGRATION, false);
        registry.register_dictionary_pref(&get_shields_setting_user_prefs_path(
            K_OBSOLETE_BRAVE_LOCALHOST_PERMISSION,
        ));
        // حدّ: pref التحكم بتسجيل دخول Google مسجّل في مكوّنه.
        registry.register_boolean_pref(K_GOOGLE_LOGIN_CONTROL_TYPE, false);
    }

    fn discard_obsolete_preferences(&mut self) {
        if self.off_the_record {
            return;
        }

        self.prefs.clear_pref(&get_shields_setting_user_prefs_path(
            K_OBSOLETE_BRAVE_LOCALHOST_PERMISSION,
        ));

        // https://github.com/brave/brave-browser/issues/52220
        // When a permission is deleted, a references to the non-existent
        // permission may remain in the UNUSED_SITE_PERMISSIONS content
        // settings. (بنية التعليق الأصلي في وثيقة الموجة)
        let mut unused_site_permissions = self.prefs.get_dict(
            &get_shields_setting_user_prefs_path(K_UNUSED_SITE_PERMISSIONS),
        );

        const K_OBSOLETE_PERMISSIONS: [&str; 1] = [K_OBSOLETE_BRAVE_LOCALHOST_PERMISSION];

        let mut need_update = false;
        for obsolete_permission in K_OBSOLETE_PERMISSIONS {
            let obsolete_value = Value::String(obsolete_permission.to_string());

            // تجوال على نسخة مفاتيح لأن التعديل داخل القيم.
            let keys: Vec<String> = unused_site_permissions.keys().cloned().collect();
            for key in keys {
                let Some(Value::Dict(entry)) = unused_site_permissions.find(&key).cloned() else {
                    continue;
                };
                let Some(setting) = entry.find_dict(K_SETTING_PATH).cloned() else {
                    continue;
                };
                let mut setting = setting;
                let list_keys: Vec<String> = setting.keys().cloned().collect();
                for list_key in list_keys {
                    let Some(Value::List(mut list)) = setting.find(&list_key).cloned() else {
                        continue;
                    };
                    if list.erase_value(&obsolete_value) > 0 {
                        need_update = true;
                        setting.set(&list_key, Value::List(list));
                    }
                }
                let mut entry = entry;
                entry.set(K_SETTING_PATH, Value::Dict(setting));
                unused_site_permissions.set(&key, Value::Dict(entry));
            }
        }

        if need_update {
            self.prefs.set_dict(
                &get_shields_setting_user_prefs_path(K_UNUSED_SITE_PERMISSIONS),
                unused_site_permissions,
            );
        }
    }

    pub fn migrate_shields_settings(&mut self, incognito: bool) {
        // Incognito inherits from regular profile, so nothing to do.
        // Guest doesn't inherit, but only keeps settings for the duration of
        // the session, so also nothing to do.
        if incognito {
            return;
        }

        let version = self.prefs.get_integer(K_BRAVE_SHIELDS_SETTINGS_VERSION);
        let shields_cookies = self.prefs.get_dict(K_OBSOLETE_SHIELD_COOKIES);
        if version < 4 {
            self.prefs.set_dict(
                "profile.content_settings.exceptions.shieldsCookiesV3",
                shields_cookies,
            );
        }

        // Fix any wildcard entries that could cause issues like
        // https://github.com/brave/brave-browser/issues/23113
        const K_NO_WILDCARD_TYPES: [ContentSettingsType; 1] = [ContentSettingsType::BraveShields];

        for content_type in K_NO_WILDCARD_TYPES {
            let Some(info) = self.website_settings_info(content_type) else {
                continue;
            };

            // We need to bind PostTask to break the stack trace because if we
            // get there from the sync the ChangeProcessor will ignore this
            // update. (حدّ: التسجيل فقط، والتنفيذ المؤجل عيب CSET)
            if !self.observed_prefs.contains(&info.pref_name) {
                self.observed_prefs.push(info.pref_name.clone());
            }
            self.ensure_no_wildcard_entries(content_type);
        }

        // Prior to Chromium 88, we used the "plugins" ContentSettingsType
        // along with ResourceIdentifiers to store our settings, which we need
        // to migrate now first of all, before attempting any other migration.
        self.migrate_shields_settings_from_resource_ids();

        // Now carry on with any other migration that we might need.
        self.migrate_shields_settings_v1_to_v2();

        self.migrate_shields_settings_v2_to_v3();

        self.migrate_shields_settings_v3_to_v4(version);
    }

    pub fn ensure_no_wildcard_entries(&mut self, content_type: ContentSettingsType) {
        // ContentSettingsType::BRAVE_SHIELDS should not have wildcard entries,
        // i.e. there is no global disabled value.
        // TODO(petemill): This should also be done for the other shields
        // content settings types, and we can use default boolean prefs to
        // represent defaults, e.g.
        // `profile.default_content_setting_values.images`.
        self.set_website_setting(
            &ContentSettingsPattern::wildcard(),
            &ContentSettingsPattern::wildcard(),
            content_type,
            &Value::None,
            &ContentSettingConstraints::default(),
        );
    }
}

impl BravePrefProvider {
    // -- حدّ PrefProvider الأساسي -------------------------------------------
    // القواعد مدعومة بقاموس الاستثناءات: مفتاح "primary,secondary"
    // وقيمة {setting, expiration, last_modified, model} كما يقرؤها
    // اختبار الأصل مباشرة. ترتيب المكرّر بالأخصّية تقريب حدّي.

    fn base_get_rule_iterator(
        &self,
        content_type: ContentSettingsType,
        _off_the_record: bool,
    ) -> Option<Vec<Option<Rule>>> {
        if let Some(rules) = self.injected_rules.get(&content_type) {
            return Some(rules.clone());
        }
        let info = self.website_settings_info(content_type)?;
        if !self.prefs.find_preference(&info.pref_name) {
            return None;
        }
        let dict = self.prefs.get_dict(&info.pref_name);
        let mut rules: Vec<Rule> = Vec::new();
        for (key, value) in dict.iter() {
            let Some((primary, secondary)) = key.split_once(',') else {
                continue;
            };
            let Some(entry) = value.get_if_dict() else {
                continue;
            };
            let setting_value = entry
                .find(K_SETTING_PATH)
                .cloned()
                .unwrap_or_else(|| Value::Dict(DictValue::new()));
            let mut metadata = RuleMetaData::default();
            metadata.set_expiration_and_lifetime(
                value_to_time(entry.find(K_EXPIRATION_PATH)).unwrap_or_else(Time::null),
                0,
            );
            metadata.set_last_modified(
                value_to_time(entry.find(K_LAST_MODIFIED_PATH)).unwrap_or_else(Time::null),
            );
            metadata.set_session_model(get_session_model_from_dictionary(
                entry,
                K_SESSION_MODEL_PATH,
            ));
            rules.push(Rule::new(
                ContentSettingsPattern::from_string(primary),
                ContentSettingsPattern::from_string(secondary),
                setting_value,
                metadata,
            ));
        }
        sort_rules_by_specificity(&mut rules);
        Some(rules.into_iter().map(Some).collect())
    }

    fn base_set_website_setting_with_metadata(
        &mut self,
        primary_pattern: &ContentSettingsPattern,
        secondary_pattern: &ContentSettingsPattern,
        content_type: ContentSettingsType,
        value: &Value,
        metadata: &RuleMetaData,
    ) -> bool {
        let Some(info) = self.website_settings_info(content_type) else {
            return false;
        };
        if !self.prefs.find_preference(&info.pref_name) {
            return false;
        }
        let mut dict = self.prefs.get_dict(&info.pref_name);
        let key = format!(
            "{},{}",
            primary_pattern.to_string(),
            secondary_pattern.to_string()
        );
        // PrefProvider لا يخزّن القيمة الافتراضية ولا الفارغة.
        if value.is_none() || *value == content_setting_to_value(ContentSetting::Default) {
            dict.remove(&key);
        } else {
            let mut entry = DictValue::new();
            entry.set(K_SETTING_PATH, value.clone());
            entry.set(
                K_EXPIRATION_PATH,
                Value::String(
                    metadata
                        .expiration()
                        .to_delta_since_windows_epoch_in_microseconds()
                        .to_string(),
                ),
            );
            entry.set(
                K_LAST_MODIFIED_PATH,
                Value::String(
                    metadata
                        .last_modified()
                        .to_delta_since_windows_epoch_in_microseconds()
                        .to_string(),
                ),
            );
            entry.set(
                K_SESSION_MODEL_PATH,
                Value::Int(metadata.session_model() as i32),
            );
            dict.set(&key, Value::Dict(entry));
        }
        self.prefs.set_dict(&info.pref_name, dict);
        true
    }

    fn base_set_website_setting(
        &mut self,
        primary_pattern: &ContentSettingsPattern,
        secondary_pattern: &ContentSettingsPattern,
        content_type: ContentSettingsType,
        value: &Value,
        constraints: &ContentSettingConstraints,
    ) -> bool {
        let mut metadata = RuleMetaData::default();
        if self.store_last_modified {
            metadata.set_last_modified(self.config.now);
        }
        metadata.set_expiration_and_lifetime(constraints.expiration(), 0);
        metadata.set_session_model(constraints.session_model());
        let result = self.base_set_website_setting_with_metadata(
            primary_pattern,
            secondary_pattern,
            content_type,
            value,
            &metadata,
        );
        if result && self.initialized {
            self.on_content_setting_changed(primary_pattern, secondary_pattern, content_type);
        }
        result
    }

    fn base_get_rule(
        &self,
        primary_url: &Gurl,
        secondary_url: &Gurl,
        content_type: ContentSettingsType,
        off_the_record: bool,
    ) -> Option<Rule> {
        let rules = self.base_get_rule_iterator(content_type, off_the_record)?;
        rules
            .into_iter()
            .map(|rule| deref_rule(rule, "PrefProvider::GetRule"))
            .find(|rule| {
                rule.primary_pattern.matches(primary_url)
                    && rule.secondary_pattern.matches(secondary_url)
            })
    }

    fn clear_all_content_settings_rules(&mut self, content_type: ContentSettingsType) {
        if let Some(info) = self.website_settings_info(content_type) {
            if self.prefs.find_preference(&info.pref_name) {
                self.prefs.set_dict(&info.pref_name, DictValue::new());
            }
        }
    }

    // -- ترحيلات Shields ------------------------------------------------------

    // التهيئة الأولى لاسم التفضيل تُكتب فوقها فروع الأصل حرفيًا.
    #[allow(unused_assignments)]
    pub fn migrate_shields_settings_from_resource_ids(&mut self) {
        Self::copy_plugin_settings_for_migration(&mut self.prefs);

        let plugins_dict = self
            .prefs
            .get_dict("brave.migrate.content_settings.exceptions.plugins");

        for (key, value) in plugins_dict.iter() {
            let patterns_string = key.clone();
            let settings_dict = value.get_if_dict();
            debug_assert!(settings_dict.is_some());
            // في الأصل فكّ المؤشر الفارغ بعد DCHECK سلوك غير معرّف؛
            // المقابل الآمن هنا التخطي موثّق كعيب حدّي.
            let Some(settings_dict) = settings_dict else {
                continue;
            };

            let expiration =
                value_to_time(settings_dict.find(K_EXPIRATION_PATH)).unwrap_or_else(Time::null);
            let session_model =
                get_session_model_from_dictionary(settings_dict, K_SESSION_MODEL_PATH);

            let resource_dict = settings_dict.find_dict_by_dotted_path(K_PER_RESOURCE_PATH);
            if let Some(resource_dict) = resource_dict {
                let last_modified = value_to_time(settings_dict.find(K_LAST_MODIFIED_PATH))
                    .unwrap_or_else(Time::null);
                for (resource_key, resource_value) in resource_dict.iter() {
                    let resource_identifier = resource_key.as_str();
                    let mut shields_preference_name = String::new();

                    // For "ads" and "cookies" we need to adapt the name to the
                    // new one, otherwise it will refer to upstream's "ads"
                    // and "cookies" settings.
                    if resource_identifier == K_OBSOLETE_ADS {
                        shields_preference_name = crate::brave_shield_constants::K_ADS.to_string();
                    } else if resource_identifier == K_OBSOLETE_COOKIES {
                        shields_preference_name = K_OBSOLETE_SHIELDS_COOKIES.to_string();
                    }
                    if resource_identifier == K_OBSOLETE_COSMETIC_FILTERING {
                        shields_preference_name = resource_identifier.to_string();
                        // Setup empty value to pass CHECK(HasPrefPath) in
                        // MigrateShieldsSettingsFromResourceIdsForOneType.
                        let pref_path =
                            get_shields_setting_user_prefs_path(&shields_preference_name);
                        if !self.prefs.has_pref_path(&pref_path) {
                            self.prefs.set_dict(&pref_path, DictValue::new());
                        }
                    } else {
                        // كما الأصل حرفيًا: هذا الفرع يعيد كتابة التكييف
                        // أعلاه، فاسم "ads"/"cookies" القديم يبقى كما هو
                        // ويُستبعد بفحص الاسم التالي.
                        shields_preference_name = resource_identifier.to_string();
                    }

                    // Protect against non registered paths (unlikely, but
                    // possible).
                    if !is_shields_content_settings_type_name(&shields_preference_name)
                        && shields_preference_name != K_OBSOLETE_COSMETIC_FILTERING
                    {
                        continue;
                    }

                    // Drop a "global" value of brave shields, that actually
                    // shouldn't exist at all since we don't have any global
                    // toggle for this.
                    if shields_preference_name == K_BRAVE_SHIELDS && patterns_string == "*,*" {
                        continue;
                    }

                    debug_assert!(resource_value.is_int());
                    let setting = resource_value.get_int();
                    debug_assert_ne!(ContentSetting::Default as i32, setting);

                    self.migrate_shields_settings_from_resource_ids_for_one_type(
                        &get_shields_setting_user_prefs_path(&shields_preference_name),
                        &patterns_string,
                        expiration,
                        last_modified,
                        session_model,
                        setting,
                    );
                }
            }
        }

        // Finally clean this up now that Shields' settings have been migrated.
        self.prefs
            .clear_pref("brave.migrate.content_settings.exceptions.plugins");
    }

    fn migrate_shields_settings_from_resource_ids_for_one_type(
        &mut self,
        preference_path: &str,
        patterns_string: &str,
        expiration: Time,
        last_modified: Time,
        session_model: SessionModel,
        setting: i32,
    ) {
        // ScopedDictPrefUpdate update(prefs_, preference_path);
        let mut update = self.prefs.get_dict(preference_path);

        let shield_settings = update.ensure_dict(patterns_string);
        debug_assert!(shield_settings.is_some());
        if let Some(shield_settings) = shield_settings {
            shield_settings.set(
                K_EXPIRATION_PATH,
                Value::String(
                    expiration
                        .to_delta_since_windows_epoch_in_microseconds()
                        .to_string(),
                ),
            );
            shield_settings.set(
                K_LAST_MODIFIED_PATH,
                Value::String(
                    last_modified
                        .to_delta_since_windows_epoch_in_microseconds()
                        .to_string(),
                ),
            );
            shield_settings.set(K_SESSION_MODEL_PATH, Value::Int(session_model as i32));
            shield_settings.set(K_SETTING_PATH, Value::Int(setting));
        }
        self.prefs.set_dict(preference_path, update);
    }

    fn migrate_shields_settings_v1_to_v2(&mut self) {
        // Check if migration is needed.
        if self.prefs.get_integer(K_BRAVE_SHIELDS_SETTINGS_VERSION) != 1 {
            return;
        }

        // All sources in Brave-specific ContentSettingsType(s) we want to
        // migrate.
        for content_type in get_shields_content_settings_types() {
            self.migrate_shields_settings_v1_to_v2_for_one_type(*content_type);
        }

        // ContentSettingsType::JAVASCRIPT.
        self.migrate_shields_settings_v1_to_v2_for_one_type(ContentSettingsType::Javascript);

        // Mark migration as done.
        self.prefs.set_integer(K_BRAVE_SHIELDS_SETTINGS_VERSION, 2);
    }

    fn migrate_shields_settings_v2_to_v3(&mut self) {
        // Check if migration is needed.
        if self.prefs.get_integer(K_BRAVE_SHIELDS_SETTINGS_VERSION) != 2 {
            return;
        }

        let wildcard = ContentSettingsPattern::wildcard();
        let first_party = ContentSettingsPattern::from_string("https://firstParty/*");

        let rule_iterator = self.base_get_rule_iterator(
            ContentSettingsType::BraveCookies,
            /*off_the_record*/ false,
        );

        let mut old_rules: Vec<(ContentSettingsPattern, ContentSettingsPattern)> = Vec::new();
        let mut new_rules: Vec<Rule> = Vec::new();

        // Find rules that can be migrated and create replacement rules for
        // them.
        if let Some(rule_iterator) = rule_iterator {
            for old_rule in rule_iterator
                .into_iter()
                .map(|rule| deref_rule(rule, "MigrateShieldsSettingsV2ToV3"))
            {
                old_rules.push((
                    old_rule.primary_pattern.clone(),
                    old_rule.secondary_pattern.clone(),
                ));
                if old_rule.primary_pattern == wildcard
                    && (old_rule.secondary_pattern == wildcard
                        || old_rule.secondary_pattern == first_party)
                {
                    // Remove default rules from BRAVE_COKIES because it's
                    // already mapped to the Chromium prefs.
                    continue;
                }
                if old_rule.secondary_pattern == wildcard
                    && new_rules.last().is_some_and(|last| {
                        last.secondary_pattern == old_rule.primary_pattern
                            && old_rule.value == last.value
                    })
                {
                    // Remove the "first-party" rule because it is a predecessor
                    // of a general rule that we are going to add.
                    new_rules.pop();
                }

                let mut new_rule = Rule::new(
                    // Exchange primary and secondary patterns.
                    old_rule.secondary_pattern.clone(),
                    old_rule.primary_pattern.clone(),
                    old_rule.value.clone(),
                    old_rule.metadata.clone(),
                );
                // Replace first party placeholder with actual pattern
                if new_rule.primary_pattern == first_party {
                    new_rule.primary_pattern = create_domain_pattern(&Gurl::new(&format!(
                        "https://{}/",
                        new_rule.secondary_pattern.get_host()
                    )));
                }
                new_rules.push(new_rule);
            }
        }

        self.clear_all_content_settings_rules(ContentSettingsType::BraveCookies);
        for rule in &new_rules {
            let mut constraints = ContentSettingConstraints::default();
            constraints.set_session_model(rule.metadata.session_model());
            self.set_website_setting_internal(
                &rule.primary_pattern,
                &rule.secondary_pattern,
                ContentSettingsType::BraveCookies,
                &rule.value,
                &constraints,
            );
        }

        // Mark migration as done.
        self.prefs.set_integer(K_BRAVE_SHIELDS_SETTINGS_VERSION, 3);
    }

    fn migrate_shields_settings_v3_to_v4(&mut self, start_version: i32) {
        if self.prefs.get_integer(K_BRAVE_SHIELDS_SETTINGS_VERSION) != 3 {
            return;
        }

        if start_version == 3 {
            // Because of
            // https://github.com/brave/brave-browser/issues/24119 the cookies
            // overwritten by the obsolete cookies. Repeat v2 to v3 migration.
            self.prefs.set_integer(K_BRAVE_SHIELDS_SETTINGS_VERSION, 2);
            self.migrate_shields_settings_v2_to_v3();
        }
        self.prefs.set_integer(K_BRAVE_SHIELDS_SETTINGS_VERSION, 4);
    }

    fn migrate_shields_settings_v1_to_v2_for_one_type(
        &mut self,
        content_type: ContentSettingsType,
    ) {
        // Find rules that can be migrated and create replacement rules for
        // them.
        let mut old_rules: Vec<(ContentSettingsPattern, ContentSettingsPattern)> = Vec::new();
        let mut new_rules: Vec<Rule> = Vec::new();
        let rule_iterator =
            self.base_get_rule_iterator(content_type, /*off_the_record*/ false);
        if let Some(rule_iterator) = rule_iterator {
            for rule in rule_iterator
                .into_iter()
                .map(|rule| deref_rule(rule, "MigrateShieldsSettingsV1ToV2ForOneType"))
            {
                let new_primary_pattern =
                    convert_pattern_to_wildcard_scheme_and_port(&rule.primary_pattern);
                let new_secondary_pattern =
                    convert_pattern_to_wildcard_scheme_and_port(&rule.secondary_pattern);
                if new_primary_pattern.is_some() || new_secondary_pattern.is_some() {
                    old_rules.push((rule.primary_pattern.clone(), rule.secondary_pattern.clone()));
                    new_rules.push(Rule::new(
                        new_primary_pattern.unwrap_or_else(|| rule.primary_pattern.clone()),
                        new_secondary_pattern.unwrap_or_else(|| rule.secondary_pattern.clone()),
                        rule.value.clone(),
                        rule.metadata.clone(),
                    ));
                }
            }
        }

        // Migrate.
        debug_assert_eq!(old_rules.len(), new_rules.len());
        for (old_rule, new_rule) in old_rules.iter().zip(new_rules.iter()) {
            // Remove current setting.
            self.set_website_setting_internal(
                &old_rule.0,
                &old_rule.1,
                content_type,
                &content_setting_to_value(ContentSetting::Default),
                &ContentSettingConstraints::default(),
            );
            // Add new setting.
            let mut constraints = ContentSettingConstraints::default();
            constraints.set_session_model(new_rule.metadata.session_model());

            self.set_website_setting_internal(
                &new_rule.primary_pattern.clone(),
                &new_rule.secondary_pattern.clone(),
                content_type,
                &content_setting_to_value(value_to_content_setting(&new_rule.value)),
                &constraints,
            );
        }
    }
}

impl BravePrefProvider {
    pub fn migrate_fingerprinting_settings(&mut self) {
        if self
            .prefs
            .get_boolean(K_BRAVE_SHIELDS_FP_SETTINGS_MIGRATION)
            || self.off_the_record
        {
            return;
        }

        // Find rules that can be migrated and create replacement rules for
        // them.
        let mut rules: Vec<Rule> = Vec::new();
        let rule_iterator =
            self.base_get_rule_iterator(ContentSettingsType::BraveFingerprintingV2, false);
        if let Some(rule_iterator) = rule_iterator {
            for rule in rule_iterator {
                rules.push(clone_rule(&check_deref(rule, 569)));
            }
        }

        // Migrate.
        for fp_rule in &rules {
            if fp_rule.secondary_pattern == ContentSettingsPattern::wildcard()
                && fp_rule.value == content_setting_to_value(ContentSetting::Block)
            {
                if self.config.is_android {
                    let mut constraints = ContentSettingConstraints::default();
                    constraints.set_session_model(fp_rule.metadata.session_model());
                    self.set_website_setting_internal(
                        &fp_rule.primary_pattern.clone(),
                        &fp_rule.secondary_pattern.clone(),
                        ContentSettingsType::BraveFingerprintingV2,
                        &content_setting_to_value(ContentSetting::Ask),
                        &constraints,
                    );
                }
            }
        }

        self.prefs
            .set_boolean(K_BRAVE_SHIELDS_FP_SETTINGS_MIGRATION, true);
    }

    pub fn migrate_fingerprinting_setings_to_origin_scoped(&mut self) {
        // إملاء الأصل كما هو (Setings).
        if self.off_the_record {
            return;
        }

        // Find rules that can be migrated and create replacement rules for
        // them.
        let mut rules: Vec<Rule> = Vec::new();
        let rule_iterator =
            self.base_get_rule_iterator(ContentSettingsType::BraveFingerprintingV2, false);
        if let Some(rule_iterator) = rule_iterator {
            for rule in rule_iterator {
                rules.push(clone_rule(&check_deref(rule, 602)));
            }
        }

        // Migrate.
        for fp_rule in &rules {
            if fp_rule.secondary_pattern
                == ContentSettingsPattern::from_string("https://balanced/*")
            {
                // delete the "balanced" override
                self.set_website_setting_internal(
                    &fp_rule.primary_pattern.clone(),
                    &fp_rule.secondary_pattern.clone(),
                    ContentSettingsType::BraveFingerprintingV2,
                    &content_setting_to_value(ContentSetting::Default),
                    &ContentSettingConstraints::default(),
                );
                // replace with ask
                self.set_website_setting_internal(
                    &fp_rule.primary_pattern.clone(),
                    &ContentSettingsPattern::wildcard(),
                    ContentSettingsType::BraveFingerprintingV2,
                    &content_setting_to_value(ContentSetting::Ask),
                    &ContentSettingConstraints::default(),
                );
            }
        }
    }

    fn migrate_brave_remember_1p_storage_to_auto_shred(&mut self) {
        if self.off_the_record
            || self
                .prefs
                .get_boolean(K_BRAVE_REMEMBER_1P_STORAGE_MIGRATION)
            || !self.config.shred_feature_enabled
        {
            return;
        }

        let default_value_info =
            self.website_settings_info(ContentSettingsType::BraveRemember1pStorage);
        // في الأصل فكّ مؤشر فارغ هنا سلوك غير معرّف؛ غياب التسجيل
        // خطأ برمجة فيقابله إيقاف فوري موثّق (بندا 19/20).
        let default_value_info = match default_value_info {
            Some(info) => info,
            None => panic!("CHECK failed: default_value_info (WebsiteSettingsRegistry)"),
        };
        let default_value = Value::Int(
            self.prefs
                .get_integer(&default_value_info.default_value_pref_name),
        );
        let auto_shread_mode = remember_1p_storage_value_to_auto_shred_mode(&default_value);
        // We should only migrate if AutoShredMode is not the default
        // (إملاء auto_shread_mode في الأصل كما هو)
        if auto_shread_mode != AutoShredMode::Never {
            self.set_website_setting_internal(
                &ContentSettingsPattern::wildcard(),
                &ContentSettingsPattern::wildcard(),
                ContentSettingsType::BraveAutoShred,
                &auto_shred_setting_to_value(remember_1p_storage_value_to_auto_shred_mode(
                    &default_value,
                )),
                &ContentSettingConstraints::default(),
            );
        }

        let mut rules: Vec<Rule> = Vec::new();
        let rule_iterator =
            self.get_rule_iterator(ContentSettingsType::BraveRemember1pStorage, false);
        if let Some(rule_iterator) = rule_iterator {
            for rule in rule_iterator {
                rules.push(clone_rule(&check_deref(rule, 652)));
            }
        }

        for fp_rule in &rules {
            self.base_set_website_setting(
                &fp_rule.primary_pattern.clone(),
                &fp_rule.secondary_pattern.clone(),
                ContentSettingsType::BraveAutoShred,
                &auto_shred_setting_to_value(remember_1p_storage_value_to_auto_shred_mode(
                    &fp_rule.value,
                )),
                &ContentSettingConstraints::default(),
            );
        }
        self.prefs
            .set_boolean(K_BRAVE_REMEMBER_1P_STORAGE_MIGRATION, true);
    }

    fn migrate_cosmetic_filtering_settings(&mut self) {
        if self.off_the_record || self.prefs.get_boolean(K_COSMETIC_FILTERING_MIGRATION) {
            return;
        }

        let cosmetic_filtering = self.prefs.get_dict(&get_shields_setting_user_prefs_path(
            K_OBSOLETE_COSMETIC_FILTERING,
        ));
        let info = self.website_settings_info(ContentSettingsType::BraveCosmeticFiltering);
        let info = match info {
            Some(info) => info,
            None => panic!("CHECK failed: info (WebsiteSettingsRegistry)"),
        };

        let mut clone = DictValue::new();
        for (key, value) in cosmetic_filtering.iter() {
            // Premigrate values to be consistent with base::DictValue()
            // default value.
            let mut entry = DictValue::new();
            entry.set(K_SETTING_PATH, value.clone());
            clone.set(key, Value::Dict(entry));
        }

        self.prefs.set_dict(&info.pref_name, clone);

        let mut rules: Vec<Rule> = Vec::new();
        {
            let rule_iterator =
                self.base_get_rule_iterator(ContentSettingsType::BraveCosmeticFiltering, false);
            if let Some(rule_iterator) = rule_iterator {
                for rule in rule_iterator {
                    rules.push(deref_rule(rule, "MigrateCosmeticFilteringSettings"));
                }
            }
        }

        let first_party = ContentSettingsPattern::from_string("https://firstParty/*");
        let wildcard = ContentSettingsPattern::wildcard();

        // merge_values وset_rule_value لامبدتان في الأصل؛ هنا دالتان
        // محليتان بنفس الفروع والترتيب.
        fn merge_values(fp_rule: &Rule, general_rule: &Rule) -> Value {
            // Same logic as in GetCosmeticFilteringControlType.
            let general_dict = general_rule.value.get_dict();
            let Some(setting) = general_dict.find(K_SETTING_PATH) else {
                return Value::None;
            };
            if value_to_content_setting(setting) == ContentSetting::Allow {
                return cosmetic_filtering_setting_to_value(ControlType::Allow);
            }

            let fp_dict = fp_rule.value.get_dict();
            let Some(setting) = fp_dict.find(K_SETTING_PATH) else {
                return Value::None;
            };
            if value_to_content_setting(setting) != ContentSetting::Block {
                return cosmetic_filtering_setting_to_value(ControlType::BlockThirdParty);
            }
            cosmetic_filtering_setting_to_value(ControlType::Block)
        }

        // BRAVE_COSMETIC_FILTERING rules are set in pairs:
        //  {(host, https://firstparty) | (host, *)}
        // RuleIterator returns them from more specific to more general,
        // meaning the first-party rule precedes the wildcard one.
        // Migrate only matched pairs; treat all other cases as invalid
        // settings to be dropped.
        let mut fp_rule: Option<Rule> = None;
        for rule in &rules {
            if rule.secondary_pattern == first_party {
                if let Some(previous) = fp_rule.take() {
                    // No general rule for previous first-party rule -> drop.
                    self.set_cosmetic_rule_value(&previous, Value::None);
                }
                fp_rule = Some(rule.clone());
            } else if rule.secondary_pattern == wildcard {
                let matched = fp_rule
                    .as_ref()
                    .is_some_and(|fp| rule.primary_pattern == fp.primary_pattern);
                if !matched {
                    // No first-party rule or it doesn't match with general
                    // rule -> drop both.
                    if let Some(previous) = fp_rule.take() {
                        self.set_cosmetic_rule_value(&previous, Value::None);
                    }
                    self.set_cosmetic_rule_value(rule, Value::None);
                    continue;
                }
                // General rule matches with the first-party rule -> merge.
                if let Some(previous) = fp_rule.take() {
                    let merged = merge_values(&previous, rule);
                    self.set_cosmetic_rule_value(rule, merged);
                    self.set_cosmetic_rule_value(&previous, Value::None);
                }
            }
        }
        // كما الأصل: قاعدة first-party أخيرة بلا عامة لا تُحذف هنا.
        self.prefs.set_boolean(K_COSMETIC_FILTERING_MIGRATION, true);
    }

    /// لامبدا `set_rule_value` في ترحيل التصفية التجميلية.
    fn set_cosmetic_rule_value(&mut self, rule: &Rule, value: Value) {
        let mut constraints = ContentSettingConstraints::default();
        if !value.is_none() {
            constraints.set_session_model(rule.metadata.session_model());
        }
        self.set_website_setting_internal(
            &rule.primary_pattern.clone(),
            &rule.secondary_pattern.clone(),
            ContentSettingsType::BraveCosmeticFiltering,
            &value,
            &constraints,
        );
    }
}

impl BravePrefProvider {
    pub fn set_website_setting(
        &mut self,
        primary_pattern: &ContentSettingsPattern,
        secondary_pattern: &ContentSettingsPattern,
        content_type: ContentSettingsType,
        in_value: &Value,
        constraints: &ContentSettingConstraints,
    ) -> bool {
        let cookie_is_found_in = |rules: &[Rule]| {
            rules.iter().any(|rule| {
                rule.primary_pattern == *primary_pattern
                    && rule.secondary_pattern == *secondary_pattern
                    && rule.value != *in_value
            })
        };

        if content_type == ContentSettingsType::Cookies {
            if cookie_is_found_in(
                self.brave_shield_down_rules
                    .entry(self.off_the_record)
                    .or_default(),
            ) {
                // Don't do anything with the generated Shiels-down rules.
                // Unremovable rule. (إملاء الأصل كما هو)
                return true;
            }
            if cookie_is_found_in(
                self.brave_cookie_rules
                    .entry(self.off_the_record)
                    .or_default(),
            ) {
                // change to type ContentSettingsType::BRAVE_COOKIES
                return self.set_website_setting_internal(
                    primary_pattern,
                    secondary_pattern,
                    ContentSettingsType::BraveCookies,
                    in_value,
                    constraints,
                );
            }
        }

        self.set_website_setting_internal(
            primary_pattern,
            secondary_pattern,
            content_type,
            in_value,
            constraints,
        )
    }

    // calls superclass directly
    pub fn set_website_setting_for_test(
        &mut self,
        primary_pattern: &ContentSettingsPattern,
        secondary_pattern: &ContentSettingsPattern,
        content_type: ContentSettingsType,
        value: &Value,
        constraints: &ContentSettingConstraints,
    ) -> bool {
        self.base_set_website_setting(
            primary_pattern,
            secondary_pattern,
            content_type,
            value,
            constraints,
        )
    }

    fn set_website_setting_internal(
        &mut self,
        primary_pattern: &ContentSettingsPattern,
        secondary_pattern: &ContentSettingsPattern,
        content_type: ContentSettingsType,
        in_value: &Value,
        constraints: &ContentSettingConstraints,
    ) -> bool {
        // PrefProvider ignores default settings so handle them here for
        // shields
        if is_shields_content_settings_type(content_type)
            && *primary_pattern == ContentSettingsPattern::wildcard()
            && *secondary_pattern == ContentSettingsPattern::wildcard()
        {
            if content_type == ContentSettingsType::BraveCookies {
                // Default value for BRAVE_COOKIES handled in chromium code.
                // This value based on default COOKIES value (which provided
                // by DefaultPrefProvider) and kCookieControlsMode pref
                // (default value in
                // brave::SetDefaultThirdPartyCookieBlockValue).
                return false;
            }

            let modified_time = if self.store_last_modified {
                self.config.now
            } else {
                Time::null()
            };

            // GetCoarseVisitedTime(Time::Now()) حدّي: الوقت الممرّر.
            let last_visited = if constraints.track_last_visit_for_autoexpiration() {
                self.config.now
            } else {
                Time::null()
            };

            let mut metadata = RuleMetaData::default();
            metadata.set_last_modified(modified_time);
            metadata.set_last_visited(last_visited);
            metadata.set_expiration_and_lifetime(constraints.expiration(), 0);
            metadata.set_session_model(constraints.session_model());

            // GetPref(content_type)->SetWebsiteSetting(...)
            if self.website_settings_info(content_type).is_none() {
                panic!("CHECK failed: GetPref(content_type)");
            }
            let result = self.base_set_website_setting_with_metadata(
                primary_pattern,
                secondary_pattern,
                content_type,
                in_value,
                &metadata,
            );
            if result && self.initialized {
                self.on_content_setting_changed(primary_pattern, secondary_pattern, content_type);
            }
            return true;
        }

        if content_type == ContentSettingsType::BraveFingerprintingV2
            && value_to_content_setting(in_value) != ContentSetting::Default
            && *secondary_pattern == ContentSettingsPattern::from_string("https://balanced/*")
        {
            return false;
        }

        self.base_set_website_setting(
            primary_pattern,
            secondary_pattern,
            content_type,
            in_value,
            constraints,
        )
    }

    pub fn get_rule_iterator(
        &self,
        content_type: ContentSettingsType,
        off_the_record: bool,
    ) -> Option<Vec<Option<Rule>>> {
        if content_type == ContentSettingsType::Cookies {
            // cookie_rules_.at(off_the_record) — out_of_range في الأصل.
            let rules = match self.cookie_rules.get(&off_the_record) {
                Some(rules) => rules,
                None => panic!("std::out_of_range: cookie_rules_.at(off_the_record)"),
            };
            return Some(rules.get_rule_iterator(content_type));
        }

        self.base_get_rule_iterator(content_type, off_the_record)
    }

    pub fn get_rule(
        &self,
        primary_url: &Gurl,
        secondary_url: &Gurl,
        content_type: ContentSettingsType,
        off_the_record: bool,
    ) -> Option<Rule> {
        if content_type == ContentSettingsType::Cookies {
            let rules = match self.cookie_rules.get(&off_the_record) {
                Some(rules) => rules,
                None => panic!("std::out_of_range: cookie_rules_.at(off_the_record)"),
            };
            // base::AutoLock auto_lock(rules.GetLock()) — حدّ تزامن.
            return rules.get_rule(primary_url, secondary_url, content_type);
        }

        self.base_get_rule(primary_url, secondary_url, content_type, off_the_record)
    }

    pub fn get_cookie_type(
        &self,
        primary_pattern: &ContentSettingsPattern,
        secondary_pattern: &ContentSettingsPattern,
        value: ContentSetting,
        incognito: bool,
    ) -> CookieType {
        let find_cookie = |rules: &[Rule]| {
            rules.iter().any(|rule| {
                rule.primary_pattern == *primary_pattern
                    && rule.secondary_pattern == *secondary_pattern
                    && rule.value == content_setting_to_value(value)
            })
        };

        let shield_down_rules = match self.brave_shield_down_rules.get(&incognito) {
            Some(rules) => rules,
            None => panic!("std::out_of_range: brave_shield_down_rules_.at(incognito)"),
        };
        if find_cookie(shield_down_rules) {
            return CookieType::ShieldsDownCookie;
        }

        let brave_cookie_rules = match self.brave_cookie_rules.get(&incognito) {
            Some(rules) => rules,
            None => panic!("std::out_of_range: brave_cookie_rules_.at(incognito)"),
        };
        if find_cookie(brave_cookie_rules) {
            return CookieType::CustomShieldsCookie;
        }

        let google_sign_in_flag_enabled = self.config.google_sign_in_feature_enabled;
        if !google_sign_in_flag_enabled
            && self.prefs.find_preference(K_GOOGLE_LOGIN_CONTROL_TYPE)
            && self.prefs.get_boolean(K_GOOGLE_LOGIN_CONTROL_TYPE)
        {
            if (*primary_pattern == get_google_auth_pattern()
                || *primary_pattern == get_firebase_auth_pattern())
                && *secondary_pattern == ContentSettingsPattern::wildcard()
            {
                return CookieType::GoogleSignInCookie;
            }
        }
        CookieType::RegularCookie
    }
}

impl BravePrefProvider {
    fn update_cookie_rules(&mut self, content_type: ContentSettingsType, incognito: bool) {
        let mut rules: Vec<Rule> = Vec::new();
        let old_rules = std::mem::take(self.brave_cookie_rules.entry(incognito).or_default());
        let _old_shields_down_rules =
            std::mem::take(self.brave_shield_down_rules.entry(incognito).or_default());
        self.brave_cookie_rules
            .entry(incognito)
            .or_default()
            .clear();

        let google_sign_in_flag_enabled = self.config.google_sign_in_feature_enabled;

        // If Google Sign-In permission feature flag is disabled, we add 3p
        // cookie exception globally for Google/Firebase auth domains.
        // TODO(ssahib): Remove this once we no longer need to support the
        // flag.
        if !google_sign_in_flag_enabled
            && self.prefs.find_preference(K_GOOGLE_LOGIN_CONTROL_TYPE)
            && self.prefs.get_boolean(K_GOOGLE_LOGIN_CONTROL_TYPE)
        {
            // kGoogleLoginControlType preference adds an exception for
            // accounts.google.com to access cookies in 3p context to allow
            // login using google oauth. The exception is added before all
            // overrides to allow google oauth to work when the user sets
            // custom overrides for a site.
            // For example: Google OAuth will be allowed if the user allows
            // all cookies and sets 3p cookie blocking for a site.
            //
            // We also create the same exception for firebase apps, since they
            // are tightly bound to google, and require google auth to work.
            // See: #5075, #9852, #10367
            //
            // PS: kGoogleLoginControlType preference might not be registered
            // for tests.
            let mut metadata = RuleMetaData::default();
            metadata.set_expiration_and_lifetime(Time::null(), 0);
            metadata.set_session_model(SessionModel::Durable);
            let google_auth_rule = Rule::new(
                get_google_auth_pattern(),
                ContentSettingsPattern::wildcard(),
                content_setting_to_value(ContentSetting::Allow),
                metadata.clone(),
            );
            rules.push(clone_rule(&google_auth_rule));
            self.brave_cookie_rules
                .entry(incognito)
                .or_default()
                .push(clone_rule(&google_auth_rule));

            let firebase_rule = Rule::new(
                get_firebase_auth_pattern(),
                ContentSettingsPattern::wildcard(),
                content_setting_to_value(ContentSetting::Allow),
                metadata,
            );
            rules.push(clone_rule(&firebase_rule));
            self.brave_cookie_rules
                .entry(incognito)
                .or_default()
                .push(clone_rule(&firebase_rule));
        } else if google_sign_in_flag_enabled {
            // Google Sign-In feature:
            // Add per-site cookie exception for Google/Firebase auth
            // domains. Get all sites that have BRAVE_GOOGLE_SIGN_IN turned
            // on, and add exception for them
            let google_sign_in_content_setting_it =
                self.base_get_rule_iterator(ContentSettingsType::BraveGoogleSignIn, incognito);
            if let Some(iterator) = google_sign_in_content_setting_it {
                for google_sign_in_rule in iterator
                    .into_iter()
                    .map(|rule| deref_rule(rule, "UpdateCookieRules google sign-in"))
                {
                    let mut metadata = RuleMetaData::default();
                    metadata
                        .set_expiration_and_lifetime(google_sign_in_rule.metadata.expiration(), 0);
                    metadata.set_session_model(google_sign_in_rule.metadata.session_model());
                    // The embedding pattern for the cookie rule will be the
                    // primary pattern for the BRAVE_GOOGLE_SIGN_IN
                    // permission. We want to get all subdomains for the
                    // cookie rule...
                    let mut embedding_pattern = ContentSettingsPattern::to_domain_wildcard_pattern(
                        &google_sign_in_rule.primary_pattern,
                    );
                    // ... but if that doesn't work, fallback to stored
                    // pattern.
                    if !embedding_pattern.is_valid() {
                        embedding_pattern = google_sign_in_rule.primary_pattern.clone();
                    }
                    let google_auth_rule = Rule::new(
                        get_google_auth_pattern(),
                        embedding_pattern.clone(),
                        google_sign_in_rule.value.clone(),
                        metadata.clone(),
                    );
                    rules.push(clone_rule(&google_auth_rule));
                    self.brave_cookie_rules
                        .entry(incognito)
                        .or_default()
                        .push(clone_rule(&google_auth_rule));

                    let firebase_rule = Rule::new(
                        get_firebase_auth_pattern(),
                        embedding_pattern,
                        google_sign_in_rule.value.clone(),
                        metadata,
                    );
                    rules.push(clone_rule(&firebase_rule));
                    self.brave_cookie_rules
                        .entry(incognito)
                        .or_default()
                        .push(clone_rule(&firebase_rule));
                }
            }
        }

        // Non-pref based exceptions should go in the cookie_settings_base.cc
        // chromium_src override.

        // Add chromium cookies.
        {
            let chromium_cookies_iterator =
                self.base_get_rule_iterator(ContentSettingsType::Cookies, incognito);
            if let Some(iterator) = chromium_cookies_iterator {
                for rule in iterator {
                    rules.push(clone_rule(&check_deref(rule, 1030)));
                }
            }
        }

        // Collect shield rules.
        let mut shield_rules: Vec<Rule> = Vec::new();
        {
            let brave_shields_iterator =
                self.base_get_rule_iterator(ContentSettingsType::BraveShields, incognito);
            if let Some(iterator) = brave_shields_iterator {
                for rule in iterator {
                    shield_rules.push(clone_rule(&check_deref(rule, 1041)));
                }
            }
        }

        // Add brave cookies after checking shield status.
        {
            let brave_cookies_iterator =
                self.base_get_rule_iterator(ContentSettingsType::BraveCookies, incognito);
            // Matching cookie rules against shield rules.
            if let Some(iterator) = brave_cookies_iterator {
                for rule in iterator {
                    // قاعدة فارغة: DCHECK في IsActive ينهي debug،
                    // وCHECK_DEREF عند 1053 ينهي release كما الأصل
                    // (لا تخطٍّ آمن؛ مراجعة R10).
                    if rule.is_none() {
                        let _ = is_active(None, &shield_rules);
                        let _ = check_deref(None, 1053);
                    }
                    if is_active(rule.as_ref(), &shield_rules) {
                        rules.push(clone_rule(&check_deref(rule.clone(), 1053)));
                        self.brave_cookie_rules
                            .entry(incognito)
                            .or_default()
                            .push(clone_rule(&check_deref(rule, 1055)));
                    }
                }
            }
        }

        // Adding shields down rules (they always override cookie rules).
        for shield_rule in &shield_rules {
            // There is no global shields rule, so if we have one ignore it.
            // It would get replaced with EnsureNoWildcardEntries().
            if shield_rule.primary_pattern.matches_all_hosts() {
                self.log_errors
                    .push("Found a wildcard shields rule which matches all hosts.".to_string());
                continue;
            }

            // Shields down.
            if value_to_content_setting(&shield_rule.value) == ContentSetting::Block {
                let mut metadata = RuleMetaData::default();
                metadata.set_expiration_and_lifetime(Time::null(), 0);
                metadata.set_session_model(SessionModel::Durable);

                rules.push(Rule::new(
                    ContentSettingsPattern::wildcard(),
                    shield_rule.primary_pattern.clone(),
                    content_setting_to_value(ContentSetting::Allow),
                    metadata.clone(),
                ));
                self.brave_shield_down_rules
                    .entry(incognito)
                    .or_default()
                    .push(Rule::new(
                        ContentSettingsPattern::wildcard(),
                        shield_rule.primary_pattern.clone(),
                        content_setting_to_value(ContentSetting::Allow),
                        metadata.clone(),
                    ));
                self.brave_cookie_rules
                    .entry(incognito)
                    .or_default()
                    .push(Rule::new(
                        ContentSettingsPattern::wildcard(),
                        shield_rule.primary_pattern.clone(),
                        content_setting_to_value(ContentSetting::Allow),
                        metadata,
                    ));
            }
        }

        // Get the list of changes.
        let mut brave_cookie_updates: Vec<Rule> = Vec::new();
        for new_rule in self.brave_cookie_rules.entry(incognito).or_default() {
            let matched = old_rules.iter().any(|old_rule| {
                // we want an exact match here because any change to the rule
                // is an update
                new_rule.primary_pattern == old_rule.primary_pattern
                    && new_rule.secondary_pattern == old_rule.secondary_pattern
                    && value_to_content_setting(&new_rule.value)
                        == value_to_content_setting(&old_rule.value)
            });
            if !matched {
                brave_cookie_updates.push(clone_rule(&check_deref(Some(new_rule.clone()), 1101)));
            }
        }

        // Find any removed rules.
        for old_rule in &old_rules {
            let matched = self
                .brave_cookie_rules
                .entry(incognito)
                .or_default()
                .iter()
                .any(|new_rule| {
                    // We only care about the patterns here because we're
                    // looking for deleted rules, not changed rules.
                    new_rule.primary_pattern == old_rule.primary_pattern
                        && new_rule.secondary_pattern == old_rule.secondary_pattern
                });
            if !matched {
                brave_cookie_updates.push(Rule::new(
                    old_rule.primary_pattern.clone(),
                    old_rule.secondary_pattern.clone(),
                    Value::None,
                    old_rule.metadata.clone(),
                ));
            }
        }
        {
            // base::AutoLock lock(cookie_rules_[incognito].GetLock());
            let cookie_rules = self.cookie_rules.entry(incognito).or_default();
            cookie_rules.clear();
            for r in rules {
                cookie_rules.set_value(
                    r.primary_pattern,
                    r.secondary_pattern,
                    ContentSettingsType::Cookies,
                    r.value,
                    r.metadata,
                );
            }
        }

        // Notify brave cookie changes as ContentSettingsType::COOKIES.
        if self.initialized
            && (content_type == ContentSettingsType::BraveCookies
                || content_type == ContentSettingsType::BraveShields
                || content_type == ContentSettingsType::BraveGoogleSignIn)
        {
            self.notify_changes(&brave_cookie_updates, incognito);
        }
    }

    fn notify_changes(&mut self, rules: &[Rule], _incognito: bool) {
        for rule in rules {
            self.notifications.push((
                rule.primary_pattern.clone(),
                rule.secondary_pattern.clone(),
                ContentSettingsType::Cookies,
            ));
        }
    }

    pub fn on_cookie_prefs_changed(&mut self, _pref: &str) {
        self.on_cookie_settings_changed(ContentSettingsType::BraveCookies);
    }

    fn on_cookie_settings_changed(&mut self, content_type: ContentSettingsType) {
        self.update_cookie_rules(content_type, true);
        self.update_cookie_rules(content_type, false);
    }

    fn on_content_setting_changed(
        &mut self,
        _primary_pattern: &ContentSettingsPattern,
        _secondary_pattern: &ContentSettingsPattern,
        content_type: ContentSettingsType,
    ) {
        if content_type == ContentSettingsType::Cookies
            || content_type == ContentSettingsType::BraveCookies
            || content_type == ContentSettingsType::BraveShields
            || content_type == ContentSettingsType::BraveGoogleSignIn
        {
            self.on_cookie_settings_changed(content_type);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::brave_content_settings_utils::{
        get_shields_content_type_name, get_shields_setting_user_prefs_path,
    };
    use crate::brave_shield_constants::{
        K_ADS, K_BRAVE_SHIELDS, K_COOKIES, K_COSMETIC_FILTERING, K_FINGERPRINTING_V2,
        K_HTTP_UPGRADABLE_RESOURCES, K_REFERRERS, K_TRACKERS,
    };

    const K_USER_PROFILE_PLUGINS_PATH: &str = "profile.content_settings.exceptions.plugins";

    type GurlSourcePair = (Gurl, ContentSettingsType);

    fn secondary_url_to_pattern(gurl: &Gurl) -> ContentSettingsPattern {
        // CHECK في اختبار الأصل (unittest.cc:56) — إيقاف فوري.
        if !(*gurl == Gurl::empty_gurl() || *gurl == Gurl::new("https://firstParty/*")) {
            panic!("CHECK failed: gurl == GURL() || gurl == firstParty");
        }
        if *gurl == Gurl::empty_gurl() {
            ContentSettingsPattern::wildcard()
        } else {
            ContentSettingsPattern::from_string("https://firstParty/*")
        }
    }

    fn initialize_common_settings_and_get_per_resource_dictionary(
        dict: &mut DictValue,
        last_modified_time: Time,
    ) -> DictValue {
        let last_modified_time_in_ms =
            last_modified_time.to_delta_since_windows_epoch_in_microseconds();

        dict.set_by_dotted_path(K_EXPIRATION_PATH, Value::Int(0));
        dict.set_by_dotted_path(
            K_LAST_MODIFIED_PATH,
            Value::String(last_modified_time_in_ms.to_string()),
        );
        dict.set_by_dotted_path(
            K_SESSION_MODEL_PATH,
            Value::Int(SessionModel::Durable as i32),
        );

        dict.ensure_dict(K_PER_RESOURCE_PATH).cloned().unwrap()
    }

    fn initialize_all_shield_settings_in_dictionary(
        dict: &mut DictValue,
        last_modified_time: Time,
        value: i32,
    ) {
        let mut per_resource_dict =
            initialize_common_settings_and_get_per_resource_dictionary(dict, last_modified_time);
        per_resource_dict.set(K_ADS, Value::Int(value));
        per_resource_dict.set(K_COOKIES, Value::Int(value));
        // The old name for such an old profile.
        per_resource_dict.set(K_OBSOLETE_COSMETIC_FILTERING, Value::Int(value));
        per_resource_dict.set(K_FINGERPRINTING_V2, Value::Int(value));
        per_resource_dict.set(K_HTTP_UPGRADABLE_RESOURCES, Value::Int(value));
        per_resource_dict.set(K_REFERRERS, Value::Int(value));
        per_resource_dict.set(K_TRACKERS, Value::Int(value));
        dict.set(K_PER_RESOURCE_PATH, Value::Dict(per_resource_dict));
    }

    fn initialize_brave_shields_setting_in_dictionary(
        dict: &mut DictValue,
        last_modified_time: Time,
        value: i32,
    ) {
        let mut per_resource_dict =
            initialize_common_settings_and_get_per_resource_dictionary(dict, last_modified_time);
        per_resource_dict.set(K_BRAVE_SHIELDS, Value::Int(value));
        dict.set(K_PER_RESOURCE_PATH, Value::Dict(per_resource_dict));
    }

    fn initialize_unsupported_shield_setting_in_dictionary(
        dict: &mut DictValue,
        last_modified_time: Time,
    ) {
        let mut per_resource_dict =
            initialize_common_settings_and_get_per_resource_dictionary(dict, last_modified_time);
        per_resource_dict.set("unknown_setting", Value::Int(1));
        dict.set(K_PER_RESOURCE_PATH, Value::Dict(per_resource_dict));
    }

    fn check_migration_from_resource_identifier_for_dictionary(
        dict: &DictValue,
        patterns_string: &str,
        expected_last_modified: Option<Time>,
        expected_setting_value: Option<i32>,
    ) {
        let settings_dict = dict.find_dict(patterns_string);
        assert!(settings_dict.is_some(), "{patterns_string}");
        let settings_dict = settings_dict.unwrap();

        let actual_value = settings_dict.find_int(K_SETTING_PATH);
        assert_eq!(
            value_to_time(settings_dict.find(K_LAST_MODIFIED_PATH)),
            expected_last_modified
        );
        assert_eq!(
            get_session_model_from_dictionary(settings_dict, K_SESSION_MODEL_PATH),
            SessionModel::Durable
        );
        assert_eq!(actual_value, expected_setting_value);
    }

    fn get_content_setting(
        provider: &BravePrefProvider,
        primary_url: &Gurl,
        secondary_url: &Gurl,
        content_type: ContentSettingsType,
    ) -> ContentSetting {
        // يقابل TestUtils::GetContentSetting حدّيًا.
        match provider.get_rule(primary_url, secondary_url, content_type, false) {
            Some(rule) => value_to_content_setting(&rule.value),
            None => ContentSetting::Default,
        }
    }

    struct ShieldsSetting {
        urls: Vec<GurlSourcePair>,
    }

    impl ShieldsSetting {
        fn set_pre_migration_settings(
            &self,
            provider: &mut BravePrefProvider,
            pattern: &ContentSettingsPattern,
            setting: ContentSetting,
        ) {
            for (url, content_type) in &self.urls {
                provider.set_website_setting(
                    pattern,
                    &secondary_url_to_pattern(url),
                    *content_type,
                    &content_setting_to_value(setting),
                    &ContentSettingConstraints::default(),
                );
            }
        }
        fn check_settings_are_default(&self, provider: &BravePrefProvider, url: &Gurl) {
            self.check_settings(provider, url, ContentSetting::Default);
        }
        fn check_settings_would_block(&self, provider: &BravePrefProvider, url: &Gurl) {
            self.check_settings(provider, url, ContentSetting::Block);
        }
        fn check_settings_would_allow(&self, provider: &BravePrefProvider, url: &Gurl) {
            self.check_settings(provider, url, ContentSetting::Allow);
        }
        fn check_settings_would_ask(&self, provider: &BravePrefProvider, url: &Gurl) {
            self.check_settings(provider, url, ContentSetting::Ask);
        }
        fn check_settings(
            &self,
            provider: &BravePrefProvider,
            url: &Gurl,
            setting: ContentSetting,
        ) {
            for (secondary, content_type) in &self.urls {
                assert_eq!(
                    setting,
                    get_content_setting(provider, url, secondary, *content_type),
                    "{content_type:?} {url:?}"
                );
            }
        }
    }

    fn shields_cookie_setting() -> ShieldsSetting {
        ShieldsSetting {
            urls: vec![
                (Gurl::empty_gurl(), ContentSettingsType::BraveCookies),
                (
                    Gurl::new("https://firstParty/*"),
                    ContentSettingsType::BraveCookies,
                ),
                (Gurl::empty_gurl(), ContentSettingsType::BraveReferrers),
            ],
        }
    }

    impl ShieldsSetting {
        fn check_cookie_settings(
            &self,
            provider: &BravePrefProvider,
            url: &Gurl,
            setting: ContentSetting,
        ) {
            if provider
                .prefs()
                .get_integer(K_BRAVE_SHIELDS_SETTINGS_VERSION)
                < 3
            {
                return self.check_settings(provider, url, setting);
            }
            // We need this because if version below than 3 brave cookies
            // patterns are reversed. (تعليق الأصل كما هو)
            for (secondary, content_type) in &self.urls {
                if *content_type == ContentSettingsType::BraveCookies {
                    assert_eq!(
                        setting,
                        get_content_setting(provider, secondary, url, *content_type)
                    );
                } else {
                    assert_eq!(
                        setting,
                        get_content_setting(provider, url, secondary, *content_type)
                    );
                }
            }
        }
        fn check_cookie_would_block(&self, provider: &BravePrefProvider, url: &Gurl) {
            self.check_cookie_settings(provider, url, ContentSetting::Block);
        }
        fn check_cookie_would_allow(&self, provider: &BravePrefProvider, url: &Gurl) {
            self.check_cookie_settings(provider, url, ContentSetting::Allow);
        }
        fn check_cookie_are_default(&self, provider: &BravePrefProvider, url: &Gurl) {
            self.check_cookie_settings(provider, url, ContentSetting::Default);
        }
    }

    fn rollback_shields_cookies_version(provider: &mut BravePrefProvider) {
        let shields_cookies = provider
            .prefs()
            .get_dict("profile.content_settings.exceptions.shieldsCookiesV3");
        provider.prefs_mut().set_dict(
            "profile.content_settings.exceptions.shieldsCookies",
            shields_cookies,
        );
        provider
            .prefs_mut()
            .clear_pref("profile.content_settings.exceptions.shieldsCookiesV3");
    }

    struct DirectAccessContentSettings {
        content_type: ContentSettingsType,
        pref_name: String,
        prefs_value: DictValue,
    }

    impl DirectAccessContentSettings {
        fn new(prefs: &PrefStore, content_type: ContentSettingsType, pref_name: &str) -> Self {
            let mut access = DirectAccessContentSettings {
                content_type,
                pref_name: pref_name.to_string(),
                prefs_value: DictValue::new(),
            };
            access.refresh(prefs);
            access
        }
        fn get_pref_name(&self) -> String {
            if self.pref_name.is_empty() {
                default_website_settings_info(self.content_type)
                    .unwrap()
                    .pref_name
            } else {
                self.pref_name.clone()
            }
        }
        fn refresh(&mut self, prefs: &PrefStore) {
            self.prefs_value = prefs.get_dict(&self.get_pref_name());
        }
        fn add_rule(&mut self, primary: &str, secondary: &str, setting: ContentSetting) {
            let mut value = DictValue::new();
            value.set("setting", Value::Int(setting as i32));
            self.prefs_value
                .set(&format!("{primary},{secondary}"), Value::Dict(value));
        }
        fn add_rule_dict(&mut self, primary: &str, secondary: &str, setting: DictValue) {
            let mut entry = DictValue::new();
            entry.set("setting", Value::Dict(setting));
            self.prefs_value
                .set(&format!("{primary},{secondary}"), Value::Dict(entry));
        }
        fn add_rule_without_setting_value(&mut self, primary: &str, secondary: &str) {
            self.prefs_value.set(
                &format!("{primary},{secondary}"),
                Value::Dict(DictValue::new()),
            );
        }
        fn write(&self, prefs: &mut PrefStore) {
            prefs.set_dict(&self.get_pref_name(), self.prefs_value.clone());
        }
        fn get_rules_count(&self) -> usize {
            self.prefs_value.size()
        }
        fn get_setting_directly(&self, primary_pattern: &str, secondary_pattern: &str) -> Value {
            let Some(v) = self
                .prefs_value
                .find(&format!("{primary_pattern},{secondary_pattern}"))
            else {
                return Value::None;
            };
            v.get_dict().find("setting").cloned().unwrap_or(Value::None)
        }
    }

    fn make_prefs() -> PrefStore {
        let mut prefs = PrefStore::new();
        BravePrefProvider::register_profile_prefs(&mut prefs);
        prefs
    }

    fn make_provider(prefs: PrefStore) -> BravePrefProvider {
        BravePrefProvider::new(
            prefs,
            false,
            true,
            false,
            BravePrefProviderConfig::default(),
        )
    }

    #[test]
    fn test_shields_settings_migration() {
        let mut provider = make_provider(make_prefs());

        let cookie_settings = shields_cookie_setting();
        let fp_settings = ShieldsSetting {
            urls: vec![(
                Gurl::empty_gurl(),
                ContentSettingsType::BraveFingerprintingV2,
            )],
        };
        let httpse_settings = ShieldsSetting {
            urls: vec![(
                Gurl::empty_gurl(),
                ContentSettingsType::BraveHttpUpgradableResources,
            )],
        };
        let ads_settings = ShieldsSetting {
            urls: vec![
                (Gurl::empty_gurl(), ContentSettingsType::BraveAds),
                (Gurl::empty_gurl(), ContentSettingsType::BraveTrackers),
            ],
        };
        let enabled_settings = ShieldsSetting {
            urls: vec![(Gurl::empty_gurl(), ContentSettingsType::BraveShields)],
        };
        let script_settings = ShieldsSetting {
            urls: vec![(Gurl::empty_gurl(), ContentSettingsType::Javascript)],
        };

        let url = Gurl::new("http://brave.com:8080/");
        let url2 = Gurl::new("http://allowed.brave.com:3030");
        cookie_settings.check_cookie_are_default(&provider, &url);
        cookie_settings.check_cookie_are_default(&provider, &url2);
        fp_settings.check_settings_are_default(&provider, &url);
        httpse_settings.check_settings_are_default(&provider, &url);
        ads_settings.check_settings_are_default(&provider, &url);
        enabled_settings.check_settings_are_default(&provider, &url);
        script_settings.check_settings_are_default(&provider, &url);

        provider
            .prefs_mut()
            .set_integer(K_BRAVE_SHIELDS_SETTINGS_VERSION, 1);

        let pattern = ContentSettingsPattern::from_url(&url);
        let pattern2 = ContentSettingsPattern::from_url(&url2);
        cookie_settings.set_pre_migration_settings(&mut provider, &pattern, ContentSetting::Block);
        cookie_settings.set_pre_migration_settings(&mut provider, &pattern2, ContentSetting::Allow);
        cookie_settings.set_pre_migration_settings(
            &mut provider,
            &ContentSettingsPattern::from_string("*://help.brave.com/*"),
            ContentSetting::Block,
        );
        // قبل الترحيل (إصدار 1) الفحص غير معكوس.
        cookie_settings.check_settings_would_block(&provider, &url);
        cookie_settings.check_settings_would_allow(&provider, &url2);
        cookie_settings.check_settings_are_default(&provider, &Gurl::new("http://brave.com:5555"));

        // Finterprinting. (إملاء الأصل)
        provider.set_website_setting_for_test(
            &pattern,
            &ContentSettingsPattern::wildcard(),
            ContentSettingsType::BraveFingerprintingV2,
            &content_setting_to_value(ContentSetting::Allow),
            &ContentSettingConstraints::default(),
        );
        fp_settings.check_settings_would_allow(&provider, &url);
        fp_settings.check_settings_are_default(&provider, &Gurl::new("http://brave.com:5555"));

        httpse_settings.set_pre_migration_settings(&mut provider, &pattern, ContentSetting::Block);
        httpse_settings.check_settings_would_block(&provider, &url);
        httpse_settings.check_settings_are_default(&provider, &Gurl::new("http://brave.com:5555"));

        ads_settings.set_pre_migration_settings(&mut provider, &pattern, ContentSetting::Allow);
        ads_settings.check_settings_would_allow(&provider, &url);
        ads_settings.check_settings_are_default(&provider, &Gurl::new("http://brave.com:5555"));

        enabled_settings.set_pre_migration_settings(&mut provider, &pattern, ContentSetting::Block);
        // كما الأصل حرفيًا: فحص Enabled يستعمل httpse_settings.
        httpse_settings.check_settings_would_block(&provider, &url);
        httpse_settings.check_settings_are_default(&provider, &Gurl::new("http://brave.com:5555"));

        provider.set_website_setting(
            &pattern,
            &ContentSettingsPattern::wildcard(),
            ContentSettingsType::Javascript,
            &content_setting_to_value(ContentSetting::Block),
            &ContentSettingConstraints::default(),
        );
        script_settings.check_settings_would_block(&provider, &url);
        script_settings.check_settings_are_default(&provider, &Gurl::new("http://brave.com:5555"));

        rollback_shields_cookies_version(&mut provider);
        provider.migrate_shields_settings(false);

        cookie_settings.check_cookie_would_block(&provider, &url);
        cookie_settings.check_cookie_would_block(&provider, &Gurl::new("http://brave.com:5555"));
        cookie_settings.check_cookie_would_block(&provider, &Gurl::new("https://brave.com"));
        cookie_settings.check_cookie_would_allow(&provider, &url2);
        cookie_settings
            .check_cookie_would_allow(&provider, &Gurl::new("https://allowed.brave.com"));
        cookie_settings.check_cookie_would_block(
            &provider,
            &Gurl::new("https://help.brave.com/article1.html"),
        );
        cookie_settings.check_cookie_are_default(&provider, &Gurl::new("http://brave2.com"));

        fp_settings.check_settings_would_allow(&provider, &url);
        fp_settings.check_settings_would_allow(&provider, &Gurl::new("http://brave.com:5555"));
        fp_settings.check_settings_would_allow(&provider, &Gurl::new("https://brave.com"));
        fp_settings.check_settings_are_default(&provider, &Gurl::new("http://brave2.com"));

        httpse_settings.check_settings_would_block(&provider, &url);
        httpse_settings.check_settings_would_block(&provider, &Gurl::new("http://brave.com:5555"));
        httpse_settings.check_settings_are_default(&provider, &Gurl::new("http://brave2.com"));

        ads_settings.check_settings_would_allow(&provider, &url);
        ads_settings.check_settings_would_allow(&provider, &Gurl::new("http://brave.com:5555"));
        ads_settings.check_settings_would_allow(&provider, &Gurl::new("https://brave.com"));
        ads_settings.check_settings_are_default(&provider, &Gurl::new("http://brave2.com"));

        httpse_settings.check_settings_would_block(&provider, &url);
        httpse_settings.check_settings_would_block(&provider, &Gurl::new("http://brave.com:5555"));
        httpse_settings.check_settings_would_block(&provider, &Gurl::new("https://brave.com"));
        httpse_settings.check_settings_are_default(&provider, &Gurl::new("http://brave2.com"));

        script_settings.check_settings_would_block(&provider, &url);
        script_settings.check_settings_would_block(&provider, &Gurl::new("http://brave.com:5555"));
        script_settings.check_settings_would_block(&provider, &Gurl::new("https://brave.com"));
        script_settings.check_settings_are_default(&provider, &Gurl::new("http://brave2.com"));

        provider.shutdown_on_ui_thread();
    }

    #[test]
    fn test_shields_settings_migration_version() {
        let mut provider = make_provider(make_prefs());

        // Should have migrated when constructed (with profile).
        assert_eq!(
            4,
            provider
                .prefs()
                .get_integer(K_BRAVE_SHIELDS_SETTINGS_VERSION)
        );

        provider
            .prefs_mut()
            .set_integer(K_BRAVE_SHIELDS_SETTINGS_VERSION, 1);
        provider.migrate_shields_settings(false);
        assert_eq!(
            4,
            provider
                .prefs()
                .get_integer(K_BRAVE_SHIELDS_SETTINGS_VERSION)
        );

        provider
            .prefs_mut()
            .set_integer(K_BRAVE_SHIELDS_SETTINGS_VERSION, 5);
        provider.migrate_shields_settings(false);
        assert_eq!(
            5,
            provider
                .prefs()
                .get_integer(K_BRAVE_SHIELDS_SETTINGS_VERSION)
        );

        provider.shutdown_on_ui_thread();
    }

    #[test]
    fn migrate_fp_shields_settings() {
        let mut provider = make_provider(make_prefs());
        let fp_settings = ShieldsSetting {
            urls: vec![(
                Gurl::empty_gurl(),
                ContentSettingsType::BraveFingerprintingV2,
            )],
        };

        let url = Gurl::new("http://brave.com:8080/");
        let pattern = ContentSettingsPattern::from_url(&url);
        provider.set_website_setting_for_test(
            &pattern,
            &ContentSettingsPattern::wildcard(),
            ContentSettingsType::BraveFingerprintingV2,
            &content_setting_to_value(ContentSetting::Block),
            &ContentSettingConstraints::default(),
        );

        let url2 = Gurl::new("http://brave.com:3030");
        let pattern2 = ContentSettingsPattern::from_url(&url2);
        provider.set_website_setting_for_test(
            &pattern2,
            &ContentSettingsPattern::from_string("https://balanced/*"),
            ContentSettingsType::BraveFingerprintingV2,
            &content_setting_to_value(ContentSetting::Block),
            &ContentSettingConstraints::default(),
        );

        let url3 = Gurl::new("http://brave.com:8181/");
        let pattern3 = ContentSettingsPattern::from_url(&url3);
        provider.set_website_setting_for_test(
            &pattern3,
            &ContentSettingsPattern::wildcard(),
            ContentSettingsType::BraveFingerprintingV2,
            &content_setting_to_value(ContentSetting::Allow),
            &ContentSettingConstraints::default(),
        );

        let url4 = Gurl::new("http://brave.com:8282/");
        let pattern4 = ContentSettingsPattern::from_url(&url4);
        provider.set_website_setting_for_test(
            &pattern4,
            &ContentSettingsPattern::wildcard(),
            ContentSettingsType::BraveFingerprintingV2,
            &content_setting_to_value(ContentSetting::Ask),
            &ContentSettingConstraints::default(),
        );

        provider.migrate_fingerprinting_settings();
        provider.migrate_fingerprinting_setings_to_origin_scoped();
        // BUILDFLAG(IS_ANDROID) غير مفعّل في هذا الانعكاس.
        fp_settings.check_settings_would_block(&provider, &url);
        fp_settings.check_settings_would_ask(&provider, &url2);

        // ignore attempts to set balanced settings
        provider.set_website_setting(
            &pattern2,
            &ContentSettingsPattern::from_string("https://balanced/*"),
            ContentSettingsType::BraveFingerprintingV2,
            &content_setting_to_value(ContentSetting::Block),
            &ContentSettingConstraints::default(),
        );
        let rule_iterator = provider
            .get_rule_iterator(ContentSettingsType::BraveFingerprintingV2, false)
            .unwrap();
        for rule in rule_iterator.into_iter().flatten() {
            assert_ne!(
                rule.secondary_pattern.to_string(),
                ContentSettingsPattern::from_string("https://balanced/*").to_string()
            );
        }

        provider.set_website_setting_for_test(
            &pattern2,
            &ContentSettingsPattern::from_string("https://balanced/*"),
            ContentSettingsType::BraveFingerprintingV2,
            &content_setting_to_value(ContentSetting::Block),
            &ContentSettingConstraints::default(),
        );
        // should ignore any balanced setting set after the migration
        fp_settings.check_settings_would_ask(&provider, &url2);

        fp_settings.check_settings_would_allow(&provider, &url3);
        fp_settings.check_settings_would_ask(&provider, &url4);

        provider.shutdown_on_ui_thread();
    }

    #[test]
    fn test_shields_settings_migration_from_resource_ids() {
        let mut provider = make_provider(make_prefs());

        let expected_last_modified = Time(1_700_000_000_000_000);

        let mut plugins = DictValue::new();
        let mut global_settings = DictValue::new();
        let expected_global_settings_value = 1;
        initialize_all_shield_settings_in_dictionary(
            &mut global_settings,
            expected_last_modified,
            expected_global_settings_value,
        );
        plugins.set("*,*", Value::Dict(global_settings));

        let mut example_settings = DictValue::new();
        let expected_example_com_settings_value = 1;
        initialize_all_shield_settings_in_dictionary(
            &mut example_settings,
            expected_last_modified,
            expected_example_com_settings_value,
        );
        plugins.set("www.example.com,*", Value::Dict(example_settings));

        let mut brave_settings = DictValue::new();
        let expected_brave_com_settings_value = 1;
        initialize_brave_shields_setting_in_dictionary(
            &mut brave_settings,
            expected_last_modified,
            expected_brave_com_settings_value,
        );
        plugins.set("www.brave.com,*", Value::Dict(brave_settings));

        provider
            .prefs_mut()
            .set_dict(K_USER_PROFILE_PLUGINS_PATH, plugins);

        provider.migrate_shields_settings_from_resource_ids();

        for content_type in get_shields_content_settings_types() {
            let mut content_type_name = get_shields_content_type_name(*content_type);
            if content_type_name == K_COSMETIC_FILTERING {
                content_type_name = K_OBSOLETE_COSMETIC_FILTERING;
            }
            let brave_shields_dict = provider
                .prefs()
                .get_dict(&get_shields_setting_user_prefs_path(content_type_name));

            if *content_type == ContentSettingsType::BraveShields {
                check_migration_from_resource_identifier_for_dictionary(
                    &brave_shields_dict,
                    "www.brave.com,*",
                    Some(expected_last_modified),
                    Some(expected_brave_com_settings_value),
                );
            } else if *content_type == ContentSettingsType::BraveAutoShred {
                assert!(brave_shields_dict.is_empty());
            } else {
                check_migration_from_resource_identifier_for_dictionary(
                    &brave_shields_dict,
                    "*,*",
                    Some(expected_last_modified),
                    Some(expected_global_settings_value),
                );
                check_migration_from_resource_identifier_for_dictionary(
                    &brave_shields_dict,
                    "www.example.com,*",
                    Some(expected_last_modified),
                    Some(expected_example_com_settings_value),
                );
            }
        }

        provider.shutdown_on_ui_thread();
    }

    #[test]
    fn test_shields_settings_migration_from_unknown_settings() {
        let mut provider = make_provider(make_prefs());

        let mut plugins = DictValue::new();
        let mut global_settings = DictValue::new();
        initialize_unsupported_shield_setting_in_dictionary(
            &mut global_settings,
            Time(1_700_000_000_000_000),
        );
        plugins.set("*,*", Value::Dict(global_settings));
        let mut example_settings = DictValue::new();
        initialize_unsupported_shield_setting_in_dictionary(
            &mut example_settings,
            Time(1_700_000_000_000_000),
        );
        plugins.set("www.example.com,*", Value::Dict(example_settings));
        provider
            .prefs_mut()
            .set_dict(K_USER_PROFILE_PLUGINS_PATH, plugins);

        provider.migrate_shields_settings_from_resource_ids();

        for content_type in get_shields_content_settings_types() {
            let brave_shields_dict =
                provider
                    .prefs()
                    .get_dict(&get_shields_setting_user_prefs_path(
                        get_shields_content_type_name(*content_type),
                    ));
            assert!(brave_shields_dict.is_empty(), "{content_type:?}");
        }

        provider.shutdown_on_ui_thread();
    }

    #[test]
    fn test_shields_settings_migration_v2_to_v4() {
        let mut provider = make_provider(make_prefs());
        let shields_cookie_settings = shields_cookie_setting();
        let cookie_settings = ShieldsSetting { urls: vec![] };
        let _ = &cookie_settings;
        let shields_enabled_settings = ShieldsSetting {
            urls: vec![(Gurl::empty_gurl(), ContentSettingsType::BraveShields)],
        };

        let blocked = Gurl::new("http://brave.com:8080/");
        let allowed = Gurl::new("http://allowed.brave.com:3030");

        let allowed_pattern = ContentSettingsPattern::from_url(&blocked);
        let blocked_pattern = ContentSettingsPattern::from_url(&allowed);
        shields_cookie_settings.set_pre_migration_settings(
            &mut provider,
            &allowed_pattern,
            ContentSetting::Block,
        );
        shields_cookie_settings.set_pre_migration_settings(
            &mut provider,
            &blocked_pattern,
            ContentSetting::Allow,
        );

        // Disable shields -> cookies should be allowed.
        shields_enabled_settings.set_pre_migration_settings(
            &mut provider,
            &blocked_pattern,
            ContentSetting::Block,
        );

        rollback_shields_cookies_version(&mut provider);
        provider
            .prefs_mut()
            .set_integer(K_BRAVE_SHIELDS_SETTINGS_VERSION, 2);
        provider.migrate_shields_settings(false);
        // حدّ المراقب: تحديث قواعد الكوكيز بعد الترحيل اليدوي.
        provider.on_cookie_settings_changed(ContentSettingsType::BraveCookies);

        shields_cookie_settings.check_cookie_would_allow(&provider, &allowed);

        // BRAVE_COOKIES blocked but COOKIES allowed.
        shields_cookie_settings.check_cookie_would_block(&provider, &blocked);
        assert_eq!(
            ContentSetting::Allow,
            get_content_setting(
                &provider,
                &blocked,
                &Gurl::empty_gurl(),
                ContentSettingsType::Cookies
            )
        );

        // Enable shields -> cookies should be blocked according to settings.
        shields_enabled_settings.set_pre_migration_settings(
            &mut provider,
            &blocked_pattern,
            ContentSetting::Allow,
        );
        shields_cookie_settings.check_cookie_would_block(&provider, &blocked);
        assert_eq!(
            ContentSetting::Block,
            get_content_setting(
                &provider,
                &blocked,
                &Gurl::empty_gurl(),
                ContentSettingsType::Cookies
            )
        );

        // V3 to V4
        provider
            .prefs_mut()
            .set_integer(K_BRAVE_SHIELDS_SETTINGS_VERSION, 3);
        provider.migrate_shields_settings(false);
        provider.on_cookie_settings_changed(ContentSettingsType::BraveCookies);

        shields_cookie_settings.check_cookie_would_block(&provider, &blocked);
        assert_eq!(
            ContentSetting::Block,
            get_content_setting(
                &provider,
                &blocked,
                &Gurl::empty_gurl(),
                ContentSettingsType::Cookies
            )
        );

        provider.shutdown_on_ui_thread();
    }

    #[test]
    fn ensure_no_wildcard_entries() {
        let mut provider = make_provider(make_prefs());
        let shields_enabled_settings = ShieldsSetting {
            urls: vec![(Gurl::empty_gurl(), ContentSettingsType::BraveShields)],
        };
        let example_url = Gurl::new("https://example.com");
        shields_enabled_settings.check_settings_are_default(&provider, &example_url);
        let pattern = ContentSettingsPattern::wildcard();
        provider.set_website_setting(
            &pattern,
            &pattern,
            ContentSettingsType::BraveShields,
            &content_setting_to_value(ContentSetting::Allow),
            &ContentSettingConstraints::default(),
        );
        shields_enabled_settings.check_settings_would_allow(&provider, &example_url);
        provider.ensure_no_wildcard_entries(ContentSettingsType::BraveShields);
        shields_enabled_settings.check_settings_are_default(&provider, &example_url);

        // Simulate sync updates pref directly.
        let mut update = DirectAccessContentSettings::new(
            provider.prefs(),
            ContentSettingsType::BraveShields,
            "",
        );
        update.add_rule("*", "*", ContentSetting::Block);
        update.write(provider.prefs_mut());

        // The provider resets the wildcard entry in a posted task.
        // حدّ: تنفيذ المهمة المؤجلة مباشرة في الانعكاس.
        provider.ensure_no_wildcard_entries(ContentSettingsType::BraveShields);
        assert_eq!(
            ContentSetting::Default,
            get_content_setting(
                &provider,
                &example_url,
                &Gurl::empty_gurl(),
                ContentSettingsType::BraveShields
            )
        );
        shields_enabled_settings.check_settings_are_default(&provider, &example_url);
        provider.shutdown_on_ui_thread();
    }

    #[test]
    fn cosmetic_filtering_migration() {
        const K_FIRST_PARTY: &str = "https://firstparty";
        let mut prefs = make_prefs();

        let mut cosmetic_filtering_v1 = DirectAccessContentSettings::new(
            &prefs,
            ContentSettingsType::BraveCosmeticFiltering,
            "profile.content_settings.exceptions.cosmeticFiltering",
        );

        // BLOCK_THIRD_PARTY
        cosmetic_filtering_v1.add_rule("brave.b3p", "*", ContentSetting::Block);
        cosmetic_filtering_v1.add_rule("brave.b3p", K_FIRST_PARTY, ContentSetting::Allow);

        // ALLOW
        cosmetic_filtering_v1.add_rule("brave.allow", "*", ContentSetting::Allow);
        cosmetic_filtering_v1.add_rule("brave.allow", K_FIRST_PARTY, ContentSetting::Allow);

        // BLOCK
        cosmetic_filtering_v1.add_rule("brave.block", "*", ContentSetting::Block);
        cosmetic_filtering_v1.add_rule("brave.block", K_FIRST_PARTY, ContentSetting::Block);

        // Missing setting value https://github.com/brave/brave-browser/issues/49861
        cosmetic_filtering_v1.add_rule_without_setting_value("brave.missing", "*");
        cosmetic_filtering_v1.add_rule_without_setting_value("brave.missing", K_FIRST_PARTY);

        assert_eq!(8, cosmetic_filtering_v1.get_rules_count());
        cosmetic_filtering_v1.write(&mut prefs);

        prefs.clear_pref("brave.cosmetic_filtering_migration");
        let mut provider = make_provider(prefs);

        let cosmetic_filtering_v2 = DirectAccessContentSettings::new(
            provider.prefs(),
            ContentSettingsType::BraveCosmeticFiltering,
            "",
        );

        assert_eq!(3, cosmetic_filtering_v2.get_rules_count());

        let block3p = cosmetic_filtering_setting_to_value(ControlType::BlockThirdParty);
        let allow = cosmetic_filtering_setting_to_value(ControlType::Allow);
        let block = cosmetic_filtering_setting_to_value(ControlType::Block);

        assert_eq!(
            Value::None,
            cosmetic_filtering_v2.get_setting_directly("brave.b3p", K_FIRST_PARTY)
        );
        assert_eq!(
            block3p,
            cosmetic_filtering_v2.get_setting_directly("brave.b3p", "*")
        );
        assert_eq!(
            block3p,
            match provider.get_rule(
                &Gurl::new("https://brave.b3p"),
                &Gurl::empty_gurl(),
                ContentSettingsType::BraveCosmeticFiltering,
                false,
            ) {
                Some(rule) => rule.value,
                None => Value::None,
            }
        );

        assert_eq!(
            Value::None,
            cosmetic_filtering_v2.get_setting_directly("brave.allow", K_FIRST_PARTY)
        );
        assert_eq!(
            allow,
            cosmetic_filtering_v2.get_setting_directly("brave.allow", "*")
        );

        assert_eq!(
            Value::None,
            cosmetic_filtering_v2.get_setting_directly("brave.block", K_FIRST_PARTY)
        );
        assert_eq!(
            block,
            cosmetic_filtering_v2.get_setting_directly("brave.block", "*")
        );
        // فحصا GetContentSetting في الأصل لallow/block أيضًا (R10).
        for (host, expected) in [
            ("https://brave.allow", &allow),
            ("https://brave.block", &block),
        ] {
            assert_eq!(
                expected,
                &match provider.get_rule(
                    &Gurl::new(host),
                    &Gurl::empty_gurl(),
                    ContentSettingsType::BraveCosmeticFiltering,
                    false,
                ) {
                    Some(rule) => rule.value,
                    None => Value::None,
                }
            );
        }

        provider.shutdown_on_ui_thread();
    }

    #[test]
    fn obsolete_brave_localhost_permission() {
        const K_BRAVE_LOCALHOST_PERMISSION: &str = "brave_localhost_access";
        let mut prefs = make_prefs();

        let mut brave_localhost_access = DirectAccessContentSettings::new(
            &prefs,
            ContentSettingsType::Default,
            &get_shields_setting_user_prefs_path(K_BRAVE_LOCALHOST_PERMISSION),
        );
        brave_localhost_access.add_rule("brave.block", "*", ContentSetting::Block);
        brave_localhost_access.write(&mut prefs);

        let mut test_dict = DictValue::new();
        test_dict.set("test", Value::String("value".to_string()));
        prefs.set_dict(
            &get_shields_setting_user_prefs_path(K_BRAVE_LOCALHOST_PERMISSION),
            test_dict,
        );

        let mut unused_site_permissions = DirectAccessContentSettings::new(
            &prefs,
            ContentSettingsType::RevokedUnusedSitePermissions,
            "",
        );

        let mut value = DictValue::new();
        value.set("string", Value::String("string".to_string()));
        value.set("int", Value::Int(10));
        let mut inner = DictValue::new();
        inner.set("test", Value::String("test".to_string()));
        value.set("dict", Value::Dict(inner));
        let mut revoked = crate::bounds::ListValue::new();
        revoked.append(Value::String(K_BRAVE_LOCALHOST_PERMISSION.to_string()));
        revoked.append(Value::String(K_BRAVE_LOCALHOST_PERMISSION.to_string()));
        revoked.append(Value::String("other".to_string()));
        value.set("revoked", Value::List(revoked));
        let mut revoked_chooser = crate::bounds::ListValue::new();
        revoked_chooser.append(Value::Int(1));
        revoked_chooser.append(Value::String(K_BRAVE_LOCALHOST_PERMISSION.to_string()));
        value.set("revoked-chooser-permissions", Value::List(revoked_chooser));
        let mut list = crate::bounds::ListValue::new();
        list.append(Value::Int(2));
        list.append(Value::String(K_BRAVE_LOCALHOST_PERMISSION.to_string()));
        value.set("list", Value::List(list));

        unused_site_permissions.add_rule_dict("brave.block", "*", value.clone());
        unused_site_permissions.write(&mut prefs);

        let mut provider = make_provider(prefs);

        assert!(!provider
            .prefs()
            .has_pref_path(&get_shields_setting_user_prefs_path(
                K_BRAVE_LOCALHOST_PERMISSION
            )));

        unused_site_permissions.refresh(provider.prefs());
        let changed_value = unused_site_permissions.get_setting_directly("brave.block", "*");
        let changed_dict = changed_value.get_dict();
        assert_eq!(value.find("string"), changed_dict.find("string"));
        assert_eq!(value.find("int"), changed_dict.find("int"));
        assert_eq!(value.find("dict"), changed_dict.find("dict"));
        let mut expected_revoked = crate::bounds::ListValue::new();
        expected_revoked.append(Value::String("other".to_string()));
        assert_eq!(
            Some(&Value::List(expected_revoked)),
            changed_dict.find("revoked")
        );
        let mut expected_chooser = crate::bounds::ListValue::new();
        expected_chooser.append(Value::Int(1));
        assert_eq!(
            Some(&Value::List(expected_chooser)),
            changed_dict.find("revoked-chooser-permissions")
        );
        let mut expected_list = crate::bounds::ListValue::new();
        expected_list.append(Value::Int(2));
        assert_eq!(Some(&Value::List(expected_list)), changed_dict.find("list"));

        provider.shutdown_on_ui_thread();
    }

    fn remember_1p_prefs() -> PrefStore {
        let mut prefs = make_prefs();
        let mut remember_1p_storage = DirectAccessContentSettings::new(
            &prefs,
            ContentSettingsType::BraveRemember1pStorage,
            "",
        );
        remember_1p_storage.add_rule("brave.allow", "*", ContentSetting::Allow);
        remember_1p_storage.add_rule("brave.block", "*", ContentSetting::Block);
        assert_eq!(2, remember_1p_storage.get_rules_count());
        remember_1p_storage.write(&mut prefs);
        prefs
    }

    #[test]
    fn remember_1p_storage_migration() {
        let mut prefs = remember_1p_prefs();
        let default_pref =
            default_website_settings_info(ContentSettingsType::BraveRemember1pStorage)
                .unwrap()
                .default_value_pref_name;
        prefs.set_integer(&default_pref, ContentSetting::Block as i32);
        prefs.clear_pref(K_BRAVE_REMEMBER_1P_STORAGE_MIGRATION);

        let mut provider = BravePrefProvider::new(
            prefs,
            false,
            true,
            false,
            BravePrefProviderConfig {
                shred_feature_enabled: true,
                ..Default::default()
            },
        );

        let auto_shred_settings = DirectAccessContentSettings::new(
            provider.prefs(),
            ContentSettingsType::BraveAutoShred,
            "",
        );

        assert_eq!(3, auto_shred_settings.get_rules_count());

        let last_tab_closed = auto_shred_setting_to_value(AutoShredMode::LastTabClosed);
        assert_eq!(
            last_tab_closed,
            auto_shred_settings.get_setting_directly("brave.block", "*")
        );
        assert_eq!(
            last_tab_closed,
            auto_shred_settings.get_setting_directly("*", "*")
        );

        let never = auto_shred_setting_to_value(AutoShredMode::Never);
        assert_eq!(
            never,
            auto_shred_settings.get_setting_directly("brave.allow", "*")
        );
        assert!(provider
            .prefs()
            .get_boolean(K_BRAVE_REMEMBER_1P_STORAGE_MIGRATION));

        provider.shutdown_on_ui_thread();
    }

    #[test]
    fn skip_remember_1p_storage_migration() {
        let mut prefs = remember_1p_prefs();
        prefs.clear_pref(K_BRAVE_REMEMBER_1P_STORAGE_MIGRATION);

        // ميزة Shred معطّلة (BravePrefProviderDisabledShredFeatureTest).
        let mut provider = make_provider(prefs);

        let auto_shred_settings = DirectAccessContentSettings::new(
            provider.prefs(),
            ContentSettingsType::BraveAutoShred,
            "",
        );
        assert_eq!(0, auto_shred_settings.get_rules_count());
        provider.shutdown_on_ui_thread();
    }

    // -- بندا 19/20: مواضع الإيقاف الفوري ------------------------------------
    // CHECK_DEREF بمواضعه الثمانية في pref_provider.cc؛ كل موضع
    // باختبار should_panic مستقل على مقابله المباشر.
    macro_rules! check_deref_panic_test {
        ($name:ident, $line:expr, $expected:literal) => {
            #[test]
            #[should_panic(expected = $expected)]
            fn $name() {
                let _ = check_deref(None, $line);
            }
        };
    }
    check_deref_panic_test!(
        check_deref_569_panics,
        569,
        "CHECK_DEREF failed: rule.get() at brave_content_settings_pref_provider.cc:569"
    );
    check_deref_panic_test!(
        check_deref_602_panics,
        602,
        "CHECK_DEREF failed: rule.get() at brave_content_settings_pref_provider.cc:602"
    );
    check_deref_panic_test!(
        check_deref_652_panics,
        652,
        "CHECK_DEREF failed: rule.get() at brave_content_settings_pref_provider.cc:652"
    );
    check_deref_panic_test!(
        check_deref_1030_panics,
        1030,
        "CHECK_DEREF failed: rule.get() at brave_content_settings_pref_provider.cc:1030"
    );
    check_deref_panic_test!(
        check_deref_1041_panics,
        1041,
        "CHECK_DEREF failed: rule.get() at brave_content_settings_pref_provider.cc:1041"
    );
    check_deref_panic_test!(
        check_deref_1053_panics,
        1053,
        "CHECK_DEREF failed: rule.get() at brave_content_settings_pref_provider.cc:1053"
    );
    check_deref_panic_test!(
        check_deref_1055_panics,
        1055,
        "CHECK_DEREF failed: rule.get() at brave_content_settings_pref_provider.cc:1055"
    );
    check_deref_panic_test!(
        check_deref_1101_panics,
        1101,
        "CHECK_DEREF failed: rule.get() at brave_content_settings_pref_provider.cc:1101"
    );

    #[test]
    #[should_panic(expected = "CHECK failed: gurl == GURL()")]
    fn secondary_url_to_pattern_check_panics() {
        let _ = secondary_url_to_pattern(&Gurl::new("https://example.com/"));
    }

    #[test]
    #[should_panic(expected = "std::out_of_range: cookie_rules_.at(off_the_record)")]
    fn get_rule_iterator_cookies_at_panics_without_entry() {
        let mut provider = make_provider(make_prefs());
        provider.cookie_rules.remove(&false);
        let _ = provider.get_rule_iterator(ContentSettingsType::Cookies, false);
    }

    #[test]
    #[should_panic(expected = "std::out_of_range: cookie_rules_.at(off_the_record)")]
    fn get_rule_cookies_at_panics_without_entry() {
        let mut provider = make_provider(make_prefs());
        provider.cookie_rules.remove(&true);
        let _ = provider.get_rule(
            &Gurl::new("https://example.com/"),
            &Gurl::empty_gurl(),
            ContentSettingsType::Cookies,
            true,
        );
    }

    #[test]
    #[should_panic(expected = "std::out_of_range: brave_shield_down_rules_.at(incognito)")]
    fn get_cookie_type_shield_down_at_panics_without_entry() {
        let mut provider = make_provider(make_prefs());
        provider.brave_shield_down_rules.remove(&false);
        let _ = provider.get_cookie_type(
            &ContentSettingsPattern::wildcard(),
            &ContentSettingsPattern::wildcard(),
            ContentSetting::Allow,
            false,
        );
    }

    #[test]
    #[should_panic(expected = "std::out_of_range: brave_cookie_rules_.at(incognito)")]
    fn get_cookie_type_brave_cookie_at_panics_without_entry() {
        let mut provider = make_provider(make_prefs());
        provider.brave_cookie_rules.remove(&false);
        let _ = provider.get_cookie_type(
            &ContentSettingsPattern::wildcard(),
            &ContentSettingsPattern::wildcard(),
            ContentSetting::Allow,
            false,
        );
    }

    #[test]
    #[should_panic(expected = "CHECK failed: HasPrefPath")]
    fn get_dict_unregistered_pref_panics() {
        let prefs = PrefStore::new();
        let _ = prefs.get_dict("profile.content_settings.exceptions.plugins");
    }

    #[test]
    #[should_panic(expected = "CHECK failed: GetPref(content_type)")]
    fn shields_wildcard_without_pref_panics() {
        let mut provider = make_provider(make_prefs());
        provider.set_registry_override(ContentSettingsType::BraveShields, None);
        provider.set_website_setting(
            &ContentSettingsPattern::wildcard(),
            &ContentSettingsPattern::wildcard(),
            ContentSettingsType::BraveShields,
            &content_setting_to_value(ContentSetting::Allow),
            &ContentSettingConstraints::default(),
        );
    }

    // CSET-09: موضعا فكّ info/default_value_info باختبار لكلٍّ.
    #[test]
    #[should_panic(expected = "CHECK failed: info (WebsiteSettingsRegistry)")]
    fn cosmetic_migration_without_info_panics() {
        let mut provider = make_provider(make_prefs());
        provider.set_registry_override(ContentSettingsType::BraveCosmeticFiltering, None);
        provider
            .prefs_mut()
            .clear_pref(K_COSMETIC_FILTERING_MIGRATION);
        provider.migrate_cosmetic_filtering_settings();
    }

    #[test]
    #[should_panic(expected = "CHECK failed: default_value_info (WebsiteSettingsRegistry)")]
    fn remember_migration_without_info_panics() {
        let mut provider = BravePrefProvider::new(
            make_prefs(),
            false,
            true,
            false,
            BravePrefProviderConfig {
                shred_feature_enabled: true,
                ..Default::default()
            },
        );
        provider.set_registry_override(ContentSettingsType::BraveRemember1pStorage, None);
        provider
            .prefs_mut()
            .clear_pref(K_BRAVE_REMEMBER_1P_STORAGE_MIGRATION);
        provider.migrate_brave_remember_1p_storage_to_auto_shred();
    }

    // مراجعة R10: أسماء السجلّ من اللقطة وافتراضياته.
    #[test]
    fn registry_names_and_defaults_from_snapshot() {
        let remember =
            default_website_settings_info(ContentSettingsType::BraveRemember1pStorage).unwrap();
        assert_eq!(
            remember.pref_name,
            "profile.content_settings.exceptions.brave_remember_1p_storage"
        );
        let google = default_website_settings_info(ContentSettingsType::BraveGoogleSignIn).unwrap();
        assert_eq!(
            google.pref_name,
            "profile.content_settings.exceptions.brave_google_sign_in"
        );
        assert!(default_website_settings_info(ContentSettingsType::BraveHttpsUpgrade).is_some());
        let prefs = make_prefs();
        let ads = default_website_settings_info(ContentSettingsType::BraveAds).unwrap();
        assert_eq!(
            prefs.get_integer(&ads.default_value_pref_name),
            ContentSetting::Block as i32
        );
        assert_eq!(
            prefs.get_integer(&remember.default_value_pref_name),
            ContentSetting::Allow as i32
        );
    }

    #[test]
    #[should_panic(expected = "CHECK failed: HasPrefPath")]
    fn get_integer_unregistered_pref_panics() {
        let prefs = PrefStore::new();
        let _ = prefs.get_integer("brave.shields_settings_version");
    }

    #[test]
    #[should_panic(expected = "CHECK failed: HasPrefPath")]
    fn set_dict_unregistered_pref_panics() {
        let mut prefs = PrefStore::new();
        prefs.set_dict(
            "profile.content_settings.exceptions.plugins",
            DictValue::new(),
        );
    }

    // موضع 1053 في التدفق الفعلي: debug ينهيه DCHECK في IsActive،
    // وrelease ينهيه CHECK_DEREF نفسه.
    #[cfg(debug_assertions)]
    #[test]
    #[should_panic]
    fn brave_cookies_null_rule_panics_in_flow_debug() {
        let mut provider = make_provider(make_prefs());
        provider.inject_base_rules(ContentSettingsType::BraveCookies, vec![None]);
        provider.update_cookie_rules(ContentSettingsType::BraveCookies, false);
    }

    #[cfg(not(debug_assertions))]
    #[test]
    #[should_panic(
        expected = "CHECK_DEREF failed: rule.get() at brave_content_settings_pref_provider.cc:1053"
    )]
    fn brave_cookies_null_rule_panics_in_flow_release() {
        let mut provider = make_provider(make_prefs());
        provider.inject_base_rules(ContentSettingsType::BraveCookies, vec![None]);
        provider.update_cookie_rules(ContentSettingsType::BraveCookies, false);
    }

    // -- قرارات الكوكيز -------------------------------------------------------

    #[test]
    fn cookie_type_and_unremovable_shields_down_rule() {
        let mut provider = make_provider(make_prefs());
        // Shields منخفضة على example.com تولّد قاعدة سماح كوكيز.
        provider.set_website_setting(
            &ContentSettingsPattern::from_string("*://example.com/*"),
            &ContentSettingsPattern::wildcard(),
            ContentSettingsType::BraveShields,
            &content_setting_to_value(ContentSetting::Block),
            &ContentSettingConstraints::default(),
        );
        assert_eq!(
            provider.get_cookie_type(
                &ContentSettingsPattern::wildcard(),
                &ContentSettingsPattern::from_string("*://example.com/*"),
                ContentSetting::Allow,
                false,
            ),
            CookieType::ShieldsDownCookie
        );
        // محاولة تغييرها عبر COOKIES لا تفعل شيئًا وترجع true.
        assert!(provider.set_website_setting(
            &ContentSettingsPattern::wildcard(),
            &ContentSettingsPattern::from_string("*://example.com/*"),
            ContentSettingsType::Cookies,
            &content_setting_to_value(ContentSetting::Block),
            &ContentSettingConstraints::default(),
        ));
        assert_eq!(
            get_content_setting(
                &provider,
                &Gurl::new("https://example.com/"),
                &Gurl::empty_gurl(),
                ContentSettingsType::Cookies
            ),
            ContentSetting::Allow
        );
        assert_eq!(
            provider.get_cookie_type(
                &ContentSettingsPattern::from_string("*://other.example/*"),
                &ContentSettingsPattern::wildcard(),
                ContentSetting::Block,
                false,
            ),
            CookieType::RegularCookie
        );
    }

    #[test]
    fn google_sign_in_cookie_type_when_feature_disabled() {
        // الفرع يصل فقط إذا فُعّل الـpref بعد آخر UpdateCookieRules؛
        // قبلها قاعدة Google في brave_cookie_rules فتُصنّف Custom.
        let mut provider = make_provider(make_prefs());
        provider
            .prefs_mut()
            .set_boolean(K_GOOGLE_LOGIN_CONTROL_TYPE, true);
        assert_eq!(
            provider.get_cookie_type(
                &get_google_auth_pattern(),
                &ContentSettingsPattern::wildcard(),
                ContentSetting::Allow,
                false,
            ),
            CookieType::GoogleSignInCookie
        );
        assert_eq!(
            provider.get_cookie_type(
                &get_firebase_auth_pattern(),
                &ContentSettingsPattern::wildcard(),
                ContentSetting::Allow,
                false,
            ),
            CookieType::GoogleSignInCookie
        );
    }

    #[test]
    fn brave_cookies_wildcard_default_is_rejected() {
        let mut provider = make_provider(make_prefs());
        assert!(!provider.set_website_setting(
            &ContentSettingsPattern::wildcard(),
            &ContentSettingsPattern::wildcard(),
            ContentSettingsType::BraveCookies,
            &content_setting_to_value(ContentSetting::Block),
            &ContentSettingConstraints::default(),
        ));
    }
}
