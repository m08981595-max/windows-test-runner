// Copyright (c) 2024 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! أنواع mojom الخاصة بـWeb Discovery — ترجمة حرفية إلى
//! Rust من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1):
//! - `components/web_discovery/common/web_discovery.mojom`
//!   (module `web_discovery.mojom`) بأنواعه وحقوله وترتيبها
//!   وتعليقاتها حرفيًا.
//!
//! لا اختبار أصلي مباشر لهذه الوحدة في اللقطة؛ اختبارات
//! أسفل الملف من عندنا على الحقول والترتيب.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - توليد mojom (تسلسل IPC وربط الواجهة بالـrenderer)
//!   عند حد الربط؛ المترجم هو الأنواع وواجهة
//!   [`DocumentExtractor`] كـtrait بأسماء الأصل.
//! - `map<string, string?>` ممثل بـ`Vec<(String,
//!   Option<String>)>` حفاظًا على ترتيب الإدخال؛ ترتيب
//!   مفاتيح خريطة mojom عند حد الربط.

/// يقابل `struct SelectAttributeRequest`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SelectAttributeRequest {
    // An optional selector for an element within the current selected element.
    // The attribute will be retrieved from the embedded element.
    /// يقابل `string? sub_selector`.
    pub sub_selector: Option<String>,
    // Arbitrary ID used for storing the scraped result.
    /// يقابل `string key`.
    pub key: String,
    // Name of the attribute to scrape.
    /// يقابل `string attribute`.
    pub attribute: String,
}

/// يقابل `struct SelectRequest`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SelectRequest {
    // The DOM selector for the element to scrape.
    /// يقابل `string root_selector`.
    pub root_selector: String,
    // Scrape requests for the selected element.
    /// يقابل `array<SelectAttributeRequest> attribute_requests`.
    pub attribute_requests: Vec<SelectAttributeRequest>,
}

/// يقابل `struct AttributeResult`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AttributeResult {
    // The DOM selector for the scraped element.
    /// يقابل `string root_selector`.
    pub root_selector: String,
    // A map of arbitrary IDs to scraped results. Value will be set to
    // nullopt if the attribute was not available.
    /// يقابل `map<string, string?> attribute_values`.
    pub attribute_values: Vec<(String, Option<String>)>,
}

/// يقابل `interface DocumentExtractor`.
pub trait DocumentExtractor {
    // Extracts DOM attributes from the current page in renderer.
    /// يقابل `QueryElementAttributes(array<SelectRequest>
    /// requests) => (array<AttributeResult> results)`.
    fn query_element_attributes(&self, requests: Vec<SelectRequest>) -> Vec<AttributeResult>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mojom_struct_fields_in_order() {
        let request = SelectRequest {
            root_selector: "div".to_string(),
            attribute_requests: vec![SelectAttributeRequest {
                sub_selector: None,
                key: "k".to_string(),
                attribute: "href".to_string(),
            }],
        };
        assert_eq!(request.attribute_requests[0].key, "k");
        let result = AttributeResult {
            root_selector: "div".to_string(),
            attribute_values: vec![("k".to_string(), None)],
        };
        assert_eq!(result.attribute_values[0].1, None);
    }
}
