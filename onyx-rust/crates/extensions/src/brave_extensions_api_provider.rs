// Copyright (c) 2021 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! `BraveExtensionsAPIProvider` — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفات:
//! - `common/extensions/brave_extensions_api_provider.h`
//! - `common/extensions/brave_extensions_api_provider.cc`
//! - `common/extensions/brave_extensions_api_provider_unittest.cc`
//!   (حالة `RegistersBraveAPIFeatures` منعكسة أسفله)
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - القاعدة `extensions::ExtensionsAPIProvider` و
//!   `StaticFeatureTable` و`FeatureProvider` (Chromium):
//!   الجداول هنا بيانات [`crate::api_features`] نفسها،
//!   وتسجيلها الفعلي عند حد الربط.
//! - `GetBraveAPIFeatures()`/`GetBraveManifestFeatures()`
//!   مولّدة من ملفات JSON في الأصل؛ هنا الجدولان
//!   المترجمان منها مباشرة. ملاحظة محفوظة كما هي:
//!   `GetManifestFeatures` في الأصل يعيد جدول المانيفست
//!   (الفارغ) وجدول API يضم braveTalk شرطيًا بعلم
//!   `enable_brave_talk` في BUILD.gn (مراجعة 3)،
//!   و`GetPermissionFeatures` و
//!   `GetBehaviorFeatures` يعيدان `{}` صراحة.
//! - `IDR_BRAVE_EXTENSION_API_FEATURES` معرّف مورد مولّد
//!   بـgrit قيمته العددية ليست في اللقطة؛ يمر اسمه
//!   الرمزي كما هو إلى حد الربط ولا تُخترع قيمة.
//! - `api::BraveGeneratedSchemas` مولّدة من مخططات JSON
//!   غير المترجمة بعد؛ واجهة [`BraveGeneratedSchemas`]
//!   بلا تنفيذ إنتاجي.
//! - `PermissionsInfo` و`ManifestHandlerRegistry`
//!   (Chromium): واجهتان باسمي الأصل، والدالتان في الأصل
//!   فارغتان بتعليق، فتبقيان فارغتين هنا.

use crate::api_features::{
    ApiFeature, API_FEATURES, API_FEATURES_WITH_BRAVE_TALK, MANIFEST_FEATURES,
};

/// الاسم الرمزي لمورد `IDR_BRAVE_EXTENSION_API_FEATURES`
/// كما في الأصل؛ القيمة العددية مولّدة وليست في اللقطة.
pub const IDR_BRAVE_EXTENSION_API_FEATURES: &str = "IDR_BRAVE_EXTENSION_API_FEATURES";

/// حد `extensions::JSONFeatureProviderSource` بقدر ما
/// تستعمله هذه الوحدة.
pub trait JsonFeatureProviderSource {
    fn load_json(&mut self, resource_name: &str);
}

/// حد `extensions::api::BraveGeneratedSchemas` المولّدة.
pub trait BraveGeneratedSchemas {
    fn is_generated(&self, name: &str) -> bool;
    fn get(&self, name: &str) -> &str;
}

/// حد `extensions::PermissionsInfo` (Chromium).
pub trait PermissionsInfo {}

/// حد `extensions::ManifestHandlerRegistry` (Chromium).
pub trait ManifestHandlerRegistry {}

/// `class BraveExtensionsAPIProvider : public ExtensionsAPIProvider`.
#[derive(Debug, Default)]
pub struct BraveExtensionsApiProvider;

impl BraveExtensionsApiProvider {
    /// `GetAPIFeatures() const`: `GetBraveAPIFeatures()`.
    /// الجدول المولّد يضم `_brave_talk_api_features.json`
    /// فقط عند `enable_brave_talk` (`common/extensions/
    /// api/BUILD.gn`، مراجعة 3)؛ قيمة علم البناء مدخل
    /// عند حد الربط كما بقية buildflags.
    pub fn get_api_features(&self, enable_brave_talk: bool) -> &'static [ApiFeature] {
        if enable_brave_talk {
            API_FEATURES_WITH_BRAVE_TALK
        } else {
            API_FEATURES
        }
    }

    /// `GetManifestFeatures() const`:
    /// `GetBraveManifestFeatures()`.
    pub fn get_manifest_features(&self) -> &'static [ApiFeature] {
        MANIFEST_FEATURES
    }

    /// `GetPermissionFeatures() const`: `{}` في الأصل.
    pub fn get_permission_features(&self) -> &'static [ApiFeature] {
        &[]
    }

    /// `GetBehaviorFeatures() const`:
    /// // No brave-specific behavior features.
    pub fn get_behavior_features(&self) -> &'static [ApiFeature] {
        &[]
    }

    /// `AddAPIJSONSources(json_source)`:
    /// `json_source->LoadJSON(IDR_BRAVE_EXTENSION_API_FEATURES)`.
    pub fn add_api_json_sources(&self, json_source: &mut dyn JsonFeatureProviderSource) {
        json_source.load_json(IDR_BRAVE_EXTENSION_API_FEATURES);
    }

    /// `IsAPISchemaGenerated(name)`:
    /// `api::BraveGeneratedSchemas::IsGenerated(name)`.
    pub fn is_api_schema_generated(&self, name: &str, schemas: &dyn BraveGeneratedSchemas) -> bool {
        schemas.is_generated(name)
    }

    /// `GetAPISchema(name)`:
    /// `api::BraveGeneratedSchemas::Get(name)`.
    pub fn get_api_schema<'a>(
        &self,
        name: &str,
        schemas: &'a dyn BraveGeneratedSchemas,
    ) -> &'a str {
        schemas.get(name)
    }

    /// `RegisterPermissions(permissions_info)`:
    /// // No brave-specific permissions.
    pub fn register_permissions(&self, _permissions_info: &mut dyn PermissionsInfo) {}

    /// `RegisterManifestHandlers(registry)`:
    /// // No brave-specific manifest handlers.
    pub fn register_manifest_handlers(&self, _registry: &mut dyn ManifestHandlerRegistry) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    // انعكاس RegistersBraveAPIFeatures: في الأصل
    // FeatureProvider::GetAPIFeature("braveTheme") و
    // ("webDiscovery") موجودان؛ هنا الجدول الذي يغذيهما.
    #[test]
    fn registers_brave_api_features() {
        let provider = BraveExtensionsApiProvider;
        let features = provider.get_api_features(false);
        assert!(features.iter().any(|f| f.name == "braveTheme"));
        assert!(features.iter().any(|f| f.name == "webDiscovery"));
        // مراجعة 3: braveTalk لا يدخل الجدول إلا بعلم
        // enable_brave_talk، ويدخله ثالثًا عند تفعيله.
        assert!(!features.iter().any(|f| f.name == "braveTalk"));
        let with_talk = provider.get_api_features(true);
        assert_eq!(with_talk.len(), 3);
        assert_eq!(with_talk[2].name, "braveTalk");
    }

    #[test]
    fn empty_tables_and_noop_registrations() {
        let provider = BraveExtensionsApiProvider;
        assert!(provider.get_manifest_features().is_empty());
        assert!(provider.get_permission_features().is_empty());
        assert!(provider.get_behavior_features().is_empty());

        struct Sink(Vec<String>);
        impl JsonFeatureProviderSource for Sink {
            fn load_json(&mut self, resource_name: &str) {
                self.0.push(resource_name.to_string());
            }
        }
        let mut sink = Sink(Vec::new());
        provider.add_api_json_sources(&mut sink);
        assert_eq!(sink.0, ["IDR_BRAVE_EXTENSION_API_FEATURES"]);

        struct NoPermissions;
        impl PermissionsInfo for NoPermissions {}
        struct NoHandlers;
        impl ManifestHandlerRegistry for NoHandlers {}
        provider.register_permissions(&mut NoPermissions);
        provider.register_manifest_handlers(&mut NoHandlers);
    }

    #[test]
    fn schema_queries_delegate() {
        struct Schemas;
        impl BraveGeneratedSchemas for Schemas {
            fn is_generated(&self, name: &str) -> bool {
                name == "braveTheme"
            }
            fn get(&self, _name: &str) -> &str {
                "schema"
            }
        }
        let provider = BraveExtensionsApiProvider;
        assert!(provider.is_api_schema_generated("braveTheme", &Schemas));
        assert!(!provider.is_api_schema_generated("other", &Schemas));
        assert_eq!(provider.get_api_schema("braveTheme", &Schemas), "schema");
    }
}
