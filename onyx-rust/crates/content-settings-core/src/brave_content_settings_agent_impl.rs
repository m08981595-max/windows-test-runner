// Copyright (c) 2020 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at http://mozilla.org/MPL/2.0/.

//! ترجمة حرفية لقرارات
//! `components/content_settings/renderer/brave_content_settings_agent_impl.{h,cc}`
//! (commit `94b90e57081f23ad4fed2e803cd5f06a5708a85b`) بقدر ما هو نقي.
//!
//! حدود Blink/mojo صريحة: الإطارات والأصول والأساس
//! `ContentSettingsAgentImpl` وقواعد `content_setting_rules_` مدخلات
//! قرار، والإشعارات عبر `BraveShieldsHost` آثار مسجّلة. اختبارات
//! المتصفح (browsertest) غير منعكسة — عيب CSET موثّق.
//!
//! بندا 19/20: لا `CHECK`/`NOTREACHED` في الملف؛ `DCHECK` الثلاثة
//! (417، 418، 492) بـ`debug_assert!` فقط، ومنها `DCHECK(false)`
//! المقصود به إسقاط بناءات DCHECK عند غياب إعدادات Shields.

use std::collections::BTreeMap;

use crate::bounds::{ContentSetting, ContentSettingsPattern, ContentSettingsType, Gurl};

const K_JAVASCRIPT_EXTENSION: &str = ".js";

// من components/brave_wallet/common/web_ui_constants.h
pub const K_UNTRUSTED_LEDGER_HOST: &str = "ledger-bridge";

/// يقابل `brave_shields::mojom::FarblingLevel` بنفس الترتيب.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum FarblingLevel {
    Off = 0,
    Balanced = 1,
    Maximum = 2,
}

/// يقابل `brave_shields::mojom::ShieldsSettings` بحقولها وترتيبها.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShieldsSettings {
    pub farbling_level: FarblingLevel,
    pub farbling_token: [u8; 16],
    pub origins_to_allow_scripts: Vec<String>,
    pub reduce_language: bool,
    pub enforced_script_blocking: bool,
    pub hide_brave_brand: bool,
}

impl ShieldsSettings {
    /// يقابل `ShieldsSettings::New()` الافتراضي.
    pub fn new_default() -> Self {
        ShieldsSettings {
            farbling_level: FarblingLevel::Off,
            farbling_token: [0; 16],
            origins_to_allow_scripts: Vec::new(),
            reduce_language: false,
            enforced_script_blocking: false,
            hide_brave_brand: false,
        }
    }
}

/// قاعدة renderer واحدة: نمطان وقيمة إعداد (حدّ
/// `ContentSettingsForOneType`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AgentRule {
    pub primary_pattern: ContentSettingsPattern,
    pub secondary_pattern: ContentSettingsPattern,
    pub setting: ContentSetting,
    pub setting_value_is_dict: bool,
}

/// يقابل `brave_shields::ControlType` في قرارات التصفية التجميلية.
pub use crate::brave_content_settings_pref_provider::ControlType;

/// يقابل `GetFrameSecurityOrigin` حدّيًا: أصل الإطار أو فارغ.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FrameOrigin {
    pub is_null: bool,
    pub is_opaque: bool,
    pub url: Gurl,
}

/// يقابل الدالة المجهولة `IsFrameWithOpaqueOrigin`.
pub fn is_frame_with_opaque_origin(
    frame: Option<&FrameOrigin>,
    top_frame: Option<&FrameOrigin>,
) -> bool {
    // Storage access is keyed off the top origin and the frame's origin.
    // It will be denied any opaque origins so have this method to return
    // early instead of making a Sync IPC call.
    let frame_origin = match frame {
        None => FrameOrigin {
            is_null: true,
            ..Default::default()
        },
        Some(origin) => origin.clone(),
    };
    if frame_origin.is_null {
        return false;
    }
    if frame_origin.is_opaque {
        return true;
    }
    let top_frame_origin = match top_frame {
        None => FrameOrigin {
            is_null: true,
            ..Default::default()
        },
        Some(origin) => origin.clone(),
    };
    if top_frame_origin.is_null {
        return false;
    }
    top_frame_origin.is_opaque
}

/// يقابل الدالة المجهولة `IsBraveShieldsDown` على قواعد Shields.
pub fn is_brave_shields_down_from_rules(
    primary_url: &Gurl,
    secondary_url: &Gurl,
    rules: &[AgentRule],
) -> bool {
    let mut setting = ContentSetting::Default;

    for rule in rules {
        if rule.primary_pattern.matches(primary_url)
            && rule.secondary_pattern.matches(secondary_url)
        {
            setting = rule.setting;
            break;
        }
    }

    setting == ContentSetting::Block
}

// Skips everything except main frame domain and javascript urls.
pub fn should_skip_resource(resource_url: &Gurl) -> bool {
    resource_url.path().is_empty()
        || ((resource_url.path().len() > 1)
            && !resource_url.path().ends_with(K_JAVASCRIPT_EXTENSION))
}

/// آثار إشعار JavaScript عبر المضيف (حدّ mojo).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ShieldsHostNotification {
    OnJavaScriptAllowedOnce(String),
    OnJavaScriptBlocked(String),
    OnWebcompatFeatureInvoked(ContentSettingsType),
}

/// Handles blocking content per content settings for each RenderFrame.
/// القرارات النقية فقط؛ الربط بـBlink/mojo عيب CSET موثّق.
#[derive(Clone, Debug, Default)]
pub struct BraveContentSettingsAgentImpl {
    blocked_script_url: Gurl,
    shields_settings: Option<ShieldsSettings>,
    cached_ephemeral_storage_origins: BTreeMap<String, FrameOrigin>,
    brave_shields_remote_bound: bool,
    pub notifications: Vec<ShieldsHostNotification>,
}

impl BraveContentSettingsAgentImpl {
    pub fn new() -> Self {
        BraveContentSettingsAgentImpl {
            blocked_script_url: Gurl::empty_gurl(),
            ..Default::default()
        }
    }
    pub fn shields_settings(&self) -> Option<&ShieldsSettings> {
        self.shields_settings.as_ref()
    }
    pub fn set_shields_settings(&mut self, settings: Option<ShieldsSettings>) {
        self.shields_settings = settings;
    }
    pub fn set_brave_shields_remote_bound(&mut self, bound: bool) {
        self.brave_shields_remote_bound = bound;
    }

    /// `main_frame_allow` يقابل الرجوع للإطار الرئيسي عند اختلاف
    /// القواعد (حدّ شجرة الإطارات).
    pub fn is_script_temporarily_allowed(
        &self,
        script_url: &Gurl,
        script_origin_serialized: &str,
        main_frame_allow: Option<bool>,
    ) -> bool {
        // Check if scripts from this origin are temporarily allowed or not.
        // Also matches the full script URL to support data URL cases which
        // we use the full URL to allow it.
        let Some(shields_settings) = &self.shields_settings else {
            return false;
        };
        let mut allow = shields_settings
            .origins_to_allow_scripts
            .iter()
            .any(|origin| origin == script_origin_serialized)
            || shields_settings
                .origins_to_allow_scripts
                .iter()
                .any(|origin| origin == script_url.spec());
        if !allow {
            // Also check rules in the main frame, because this frame rules
            // may be out of sync.
            if let Some(main_allow) = main_frame_allow {
                allow = main_allow;
            }
        }
        allow
    }

    pub fn is_reduce_language_enabled(&self) -> bool {
        let Some(shields_settings) = &self.shields_settings else {
            return false;
        };
        shields_settings.reduce_language
    }

    /// `base_allow` يقابل الأساس؛ فرع المحفظة بمدخلاته الصريحة.
    pub fn allow_hid_request_device_without_transient_activation(
        &self,
        enable_brave_wallet: bool,
        has_render_frame: bool,
        is_main_frame: bool,
        origin_protocol: &str,
        origin_host: &str,
        base_allow: bool,
    ) -> bool {
        if enable_brave_wallet {
            // Calls to `navigator.hid.requestDevice()` from
            // chrome-untrusted://ledger-bridge subframe dont't require
            // transient user activation. (إملاء الأصل كما هو)
            if has_render_frame && !is_main_frame {
                if origin_protocol == "chrome-untrusted" && origin_host == K_UNTRUSTED_LEDGER_HOST {
                    return true;
                }
            }
        }

        base_allow
    }

    fn is_js_blocking_enforced(&self) -> bool {
        let Some(shields_settings) = &self.shields_settings else {
            return false;
        };
        shields_settings.enforced_script_blocking
    }

    fn brave_specific_did_allow_javascript_once(&mut self, resource_url: &Gurl) {
        // This will be called for all resources on a page, we want to notify
        // only about frame domain and javascript resources.
        if should_skip_resource(resource_url) {
            return;
        }
        self.get_or_create_brave_shields_remote();
        self.notifications
            .push(ShieldsHostNotification::OnJavaScriptAllowedOnce(
                resource_url.spec().to_string(),
            ));
    }

    fn brave_specific_did_block_javascript(&mut self, details: &str) {
        self.get_or_create_brave_shields_remote();
        self.notifications
            .push(ShieldsHostNotification::OnJavaScriptBlocked(
                details.to_string(),
            ));
    }

    /// قرار `AllowScript`: `base_allow` من الأساس، وروابط الإطار
    /// مدخلات، والأثر (رابط محجوب/إشعار) كما الأصل.
    pub fn allow_script(
        &mut self,
        base_allow: bool,
        primary_url: &Gurl,
        secondary_url: &Gurl,
        shields_rules: Option<&[AgentRule]>,
        script_origin_serialized: &str,
        main_frame_allow: Option<bool>,
    ) -> bool {
        // clear cached url for other flow like directly calling
        // `DidNotAllowScript` without calling `AllowScriptFromSource` first
        self.blocked_script_url = Gurl::empty_gurl();

        let mut allow = base_allow;
        let is_shields_down = self.is_brave_shields_down(primary_url, secondary_url, shields_rules);
        let is_script_temporarily_allowed = self.is_script_temporarily_allowed(
            secondary_url,
            script_origin_serialized,
            main_frame_allow,
        );
        allow = !self.is_js_blocking_enforced()
            && (allow || is_shields_down || is_script_temporarily_allowed);
        if !allow {
            self.blocked_script_url = secondary_url.clone();
        } else if !is_shields_down {
            if is_script_temporarily_allowed {
                self.brave_specific_did_allow_javascript_once(secondary_url);
            }
        }

        allow
    }

    /// قرار `DidNotAllowScript`؛ `frame_origin_url` بديل الرابط
    /// المحجوب الفارغ، و`base_called` أثر الأساس.
    pub fn did_not_allow_script(&mut self, frame_origin_url: &Gurl) -> bool {
        if self.blocked_script_url.is_empty() {
            self.blocked_script_url = frame_origin_url.clone();
        }
        if !self.blocked_script_url.is_empty() {
            let spec = self.blocked_script_url.spec().to_string();
            self.brave_specific_did_block_javascript(&spec);
            self.blocked_script_url = Gurl::empty_gurl();
        }
        // ContentSettingsAgentImpl::DidNotAllowScript();
        true
    }

    /// قرار `AllowScriptFromSource` بنفس فروع الأصل.
    pub fn allow_script_from_source(
        &mut self,
        base_allow: bool,
        primary_url: &Gurl,
        script_url: &Gurl,
        frame_origin_url: &Gurl,
        shields_rules: Option<&[AgentRule]>,
        script_origin_serialized: &str,
        main_frame_allow: Option<bool>,
    ) -> bool {
        let mut secondary_url = script_url.clone();
        // For scripts w/o sources it should report the domain / site used
        // for executing the frame (which most, but not all, of the time
        // will just be from document.location
        if secondary_url.scheme_is_local() {
            secondary_url = frame_origin_url.clone();
        }
        let mut allow = base_allow;

        let is_shields_down =
            self.is_brave_shields_down(primary_url, &secondary_url, shields_rules);
        let is_script_temporarily_allowed = self.is_script_temporarily_allowed(
            &secondary_url,
            script_origin_serialized,
            main_frame_allow,
        );
        allow = !self.is_js_blocking_enforced()
            && (allow || is_shields_down || is_script_temporarily_allowed);

        if !allow {
            self.blocked_script_url = secondary_url.clone();
        } else if !is_shields_down {
            if is_script_temporarily_allowed {
                self.brave_specific_did_allow_javascript_once(&secondary_url);
            }
        }

        allow
    }

    /// قرار `GetEphemeralStorageOriginSync` بمدخلات حدّية صريحة.
    pub fn get_ephemeral_storage_origin_sync(
        &mut self,
        has_frame: bool,
        frame_origin: &FrameOrigin,
        top_origin: &FrameOrigin,
        first_party_ephemeral_storage_enabled: bool,
        same_domain_or_host: bool,
        manager_result: Option<FrameOrigin>,
    ) -> FrameOrigin {
        if !has_frame || is_frame_with_opaque_origin(Some(frame_origin), Some(top_origin)) {
            return FrameOrigin {
                is_null: true,
                ..Default::default()
            };
        }

        let cache_key = frame_origin.url.spec().to_string();
        if let Some(cached) = self.cached_ephemeral_storage_origins.get(&cache_key) {
            return cached.clone();
        }

        // If first party ephemeral storage is enabled, we should always ask
        // the browser if a frame should use ephemeral storage or not.
        if !first_party_ephemeral_storage_enabled && same_domain_or_host {
            return FrameOrigin {
                is_null: true,
                ..Default::default()
            };
        }

        let ephemeral_storage_origin = manager_result.unwrap_or(FrameOrigin {
            is_null: true,
            ..Default::default()
        });
        self.cached_ephemeral_storage_origins
            .insert(cache_key, ephemeral_storage_origin.clone());
        ephemeral_storage_origin
    }

    pub fn allow_storage_access_sync(
        &mut self,
        base_result: bool,
        storage_type: StorageType,
        ephemeral_origin: &FrameOrigin,
    ) -> bool {
        if base_result {
            return true;
        }

        if storage_type == StorageType::LocalStorage || storage_type == StorageType::SessionStorage
        {
            return !ephemeral_origin.is_null;
        }

        false
    }

    fn is_brave_shields_down(
        &self,
        primary_url: &Gurl,
        secondary_url: &Gurl,
        shields_rules: Option<&[AgentRule]>,
    ) -> bool {
        match shields_rules {
            None => true,
            Some(rules) => is_brave_shields_down_from_rules(primary_url, secondary_url, rules),
        }
    }

    pub fn is_cosmetic_filtering_enabled(
        &self,
        primary_url: &Gurl,
        cosmetic_rules: Option<&[(AgentRule, ControlType)]>,
        cosmetic_filtering_feature_enabled: bool,
        shields_rules: Option<&[AgentRule]>,
    ) -> bool {
        let mut setting = ControlType::Default;
        if let Some(rules) = cosmetic_rules {
            for (rule, control) in rules {
                if rule.primary_pattern.matches(primary_url) {
                    setting = *control;
                    break;
                }
            }
        }

        cosmetic_filtering_feature_enabled
            && !self.is_brave_shields_down(primary_url, &Gurl::empty_gurl(), shields_rules)
            && setting != ControlType::Allow
    }

    pub fn is_first_party_cosmetic_filtering_enabled(
        &self,
        primary_url: &Gurl,
        cosmetic_rules: Option<&[(AgentRule, ControlType)]>,
    ) -> bool {
        let mut setting = ControlType::Default;
        if let Some(rules) = cosmetic_rules {
            for (rule, control) in rules {
                if rule.primary_pattern.matches(primary_url) {
                    setting = *control;
                    break;
                }
            }
        }

        setting == ControlType::Block
    }

    pub fn did_commit_provisional_load(&mut self) {
        // ContentSettingsAgentImpl::DidCommitProvisionalLoad(transition);
        // Invalidate Ephemeral Storage opaque origins. Page reload might
        // change the Ephemeral Storage mode, in this case we should
        // re-request it.
        self.cached_ephemeral_storage_origins.clear();
    }

    /// قرار `GetBraveShieldsSettings`؛ `webcompat_setting` نتيجة
    /// `GetBraveWebcompatContentSettingFromRules` الحدّية،
    /// و`has_content_settings_rules` يقابل `HasContentSettingsRules()`.
    pub fn get_brave_shields_settings(
        &mut self,
        primary_url: &Gurl,
        webcompat_settings_type: ContentSettingsType,
        has_content_settings_rules: bool,
        webcompat_setting: ContentSetting,
    ) -> ShieldsSettings {
        if !primary_url.scheme_is_http_or_https() {
            return ShieldsSettings::new_default();
        }

        self.get_or_create_brave_shields_remote();
        self.notifications
            .push(ShieldsHostNotification::OnWebcompatFeatureInvoked(
                webcompat_settings_type,
            ));

        let mut farbling_level = match &self.shields_settings {
            Some(settings) => settings.farbling_level,
            None => FarblingLevel::Off,
        };
        if has_content_settings_rules
            && self
                .shields_settings
                .as_ref()
                .is_some_and(|settings| settings.farbling_level != FarblingLevel::Off)
            && webcompat_settings_type != ContentSettingsType::BraveWebcompatNone
        {
            if webcompat_setting == ContentSetting::Allow {
                farbling_level = FarblingLevel::Off;
            }
        }

        if let Some(shields_settings) = &self.shields_settings {
            let mut shields_settings = shields_settings.clone();
            shields_settings.farbling_level = farbling_level;
            shields_settings
        } else {
            // This should not happen now, but send dumps for now if that's
            // the case in some scenario.
            debug_assert!(!has_content_settings_rules);
            // Trigger a crash in DCHECK-enabled builds.
            debug_assert!(false);
            // SCOPED_CRASH_KEY_* + DumpWithoutCrashing — حدّ تشخيصي.
            ShieldsSettings {
                farbling_level,
                farbling_token: [0; 16],
                origins_to_allow_scripts: Vec::new(),
                reduce_language: false,
                enforced_script_blocking: false,
                hide_brave_brand: false,
            }
        }
    }

    /// قرار `AllowAutoplay`؛ `did_block` أثر `DidBlockContentType`.
    pub fn allow_autoplay(
        &mut self,
        play_requested: bool,
        origin: &FrameOrigin,
        autoplay_rules: Option<&[AgentRule]>,
        origin_url: &Gurl,
        base_allow: bool,
    ) -> (bool, bool) {
        // default allow local files
        if origin.is_null || origin.url.scheme() == "file" {
            return (true, false);
        }

        // respect user's site blocklist, if any
        if let Some(rules) = autoplay_rules {
            let setting = get_content_setting_from_rules(rules, origin_url);
            if setting == ContentSetting::Block {
                let mut did_block = false;
                if play_requested {
                    // DidBlockContentType(ContentSettingsType::AUTOPLAY);
                    did_block = true;
                }
                return (false, did_block);
            } else if setting == ContentSetting::Allow {
                return (true, false);
            }
        }

        // فرع الأساس في الأصل: الحجب مع طلب تشغيل يُبلَّغ أيضًا.
        let did_block = !base_allow && play_requested;
        (base_allow, did_block)
    }

    fn get_or_create_brave_shields_remote(&mut self) {
        if !self.brave_shields_remote_bound {
            // GetInterface(&brave_shields_remote_) — حدّ mojo؛ الربط
            // الناجح مدخل صريح عبر set_brave_shields_remote_bound.
            self.brave_shields_remote_bound = true;
        }

        debug_assert!(self.brave_shields_remote_bound);
    }
}

/// يقابل `StorageType` في قرار الوصول للتخزين.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StorageType {
    LocalStorage,
    SessionStorage,
    Other,
}

/// يقابل `GetContentSettingFromRulesImpl` حدّيًا: أول قاعدة مطابقة.
pub fn get_content_setting_from_rules(rules: &[AgentRule], url: &Gurl) -> ContentSetting {
    for rule in rules {
        if rule.primary_pattern.matches(url) {
            return rule.setting;
        }
    }
    ContentSetting::Default
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shields_down_rules() -> Vec<AgentRule> {
        vec![AgentRule {
            primary_pattern: ContentSettingsPattern::from_string("*://example.com/*"),
            secondary_pattern: ContentSettingsPattern::wildcard(),
            setting: ContentSetting::Block,
            setting_value_is_dict: false,
        }]
    }

    #[test]
    fn should_skip_resource_branches() {
        // GURL المطبّع مساره "/" فلا يُتخطى نطاق الإطار الرئيسي.
        assert!(!should_skip_resource(&Gurl::new("https://example.com")));
        assert!(should_skip_resource(&Gurl::new(
            "https://example.com/style.css"
        )));
        assert!(!should_skip_resource(&Gurl::new(
            "https://example.com/app.js"
        )));
        assert!(!should_skip_resource(&Gurl::new("https://example.com/")));
    }

    #[test]
    fn allow_script_shields_down_and_enforced() {
        let mut agent = BraveContentSettingsAgentImpl::new();
        let primary = Gurl::new("https://example.com/");
        // بلا قواعد: Shields منخفضة افتراضيًا في الأصل.
        assert!(agent.allow_script(false, &primary, &primary, None, "https://example.com", None,));
        // قاعدة BLOCK تعني Shields منخفضة فتسمح.
        let rules = shields_down_rules();
        assert!(agent.allow_script(
            false,
            &primary,
            &primary,
            Some(&rules),
            "https://example.com",
            None,
        ));
        // حجب مفروض يلغي كل سماح.
        agent.set_shields_settings(Some(ShieldsSettings {
            enforced_script_blocking: true,
            ..ShieldsSettings::new_default()
        }));
        assert!(!agent.allow_script(
            true,
            &primary,
            &primary,
            Some(&rules),
            "https://example.com",
            None,
        ));
    }

    #[test]
    fn temporarily_allowed_by_origin_or_spec() {
        let mut agent = BraveContentSettingsAgentImpl::new();
        assert!(!agent.is_script_temporarily_allowed(
            &Gurl::new("data:text/javascript,1"),
            "null",
            None,
        ));
        agent.set_shields_settings(Some(ShieldsSettings {
            origins_to_allow_scripts: vec![
                "https://cdn.example".to_string(),
                "data:text/javascript,1".to_string(),
            ],
            ..ShieldsSettings::new_default()
        }));
        assert!(agent.is_script_temporarily_allowed(
            &Gurl::new("https://cdn.example/app.js"),
            "https://cdn.example",
            None,
        ));
        assert!(agent.is_script_temporarily_allowed(
            &Gurl::new("data:text/javascript,1"),
            "null",
            None,
        ));
        assert!(agent.is_script_temporarily_allowed(
            &Gurl::new("https://other.example/app.js"),
            "https://other.example",
            Some(true),
        ));
    }

    #[test]
    fn autoplay_decisions() {
        let mut agent = BraveContentSettingsAgentImpl::new();
        let origin = FrameOrigin {
            is_null: false,
            is_opaque: false,
            url: Gurl::new("https://example.com/"),
        };
        let rules = vec![AgentRule {
            primary_pattern: ContentSettingsPattern::from_string("*://example.com/*"),
            secondary_pattern: ContentSettingsPattern::wildcard(),
            setting: ContentSetting::Block,
            setting_value_is_dict: false,
        }];
        assert_eq!(
            agent.allow_autoplay(true, &origin, Some(&rules), &origin.url, true),
            (false, true)
        );
        assert_eq!(
            agent.allow_autoplay(false, &origin, Some(&rules), &origin.url, true),
            (false, false)
        );
        // بلا قاعدة مطابقة: حجب الأساس مع طلب تشغيل يُبلَّغ (R10).
        assert_eq!(
            agent.allow_autoplay(true, &origin, Some(&[]), &origin.url, false),
            (false, true)
        );
        assert_eq!(
            agent.allow_autoplay(false, &origin, Some(&[]), &origin.url, false),
            (false, false)
        );
        let file_origin = FrameOrigin {
            url: Gurl::new("file:///tmp/a.html"),
            ..origin.clone()
        };
        assert_eq!(
            agent.allow_autoplay(true, &file_origin, Some(&rules), &origin.url, false),
            (true, false)
        );
    }

    #[test]
    fn cosmetic_filtering_decisions() {
        let agent = BraveContentSettingsAgentImpl::new();
        let primary = Gurl::new("https://example.com/");
        let rules = vec![(
            AgentRule {
                primary_pattern: ContentSettingsPattern::from_string("*://example.com/*"),
                secondary_pattern: ContentSettingsPattern::wildcard(),
                setting: ContentSetting::Block,
                setting_value_is_dict: true,
            },
            ControlType::Block,
        )];
        // بلا قواعد Shields: منخفضة افتراضيًا فتتعطل التصفية.
        assert!(!agent.is_cosmetic_filtering_enabled(&primary, Some(&rules), true, None,));
        assert!(agent.is_first_party_cosmetic_filtering_enabled(&primary, Some(&rules),));
    }

    #[test]
    fn get_brave_shields_settings_non_http_and_webcompat() {
        let mut agent = BraveContentSettingsAgentImpl::new();
        let settings = agent.get_brave_shields_settings(
            &Gurl::new("chrome://settings"),
            ContentSettingsType::BraveWebcompatCanvas,
            false,
            ContentSetting::Default,
        );
        assert_eq!(settings, ShieldsSettings::new_default());
        agent.set_shields_settings(Some(ShieldsSettings {
            farbling_level: FarblingLevel::Maximum,
            ..ShieldsSettings::new_default()
        }));
        let settings = agent.get_brave_shields_settings(
            &Gurl::new("https://example.com/"),
            ContentSettingsType::BraveWebcompatCanvas,
            true,
            ContentSetting::Allow,
        );
        assert_eq!(settings.farbling_level, FarblingLevel::Off);
    }

    // DCHECK(false) في agent_impl.cc:418: بناء debug ينهار، وrelease
    // يرجع الإعدادات الافتراضية كما الأصل.
    #[cfg(debug_assertions)]
    #[test]
    #[should_panic]
    fn get_brave_shields_settings_without_settings_debug_asserts() {
        let mut agent = BraveContentSettingsAgentImpl::new();
        let _ = agent.get_brave_shields_settings(
            &Gurl::new("https://example.com/"),
            ContentSettingsType::BraveWebcompatNone,
            false,
            ContentSetting::Default,
        );
    }

    #[cfg(not(debug_assertions))]
    #[test]
    fn get_brave_shields_settings_without_settings_release_returns_default() {
        let mut agent = BraveContentSettingsAgentImpl::new();
        let settings = agent.get_brave_shields_settings(
            &Gurl::new("https://example.com/"),
            ContentSettingsType::BraveWebcompatNone,
            false,
            ContentSetting::Default,
        );
        assert_eq!(settings, ShieldsSettings::new_default());
    }
}
