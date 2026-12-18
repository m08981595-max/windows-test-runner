// Copyright (c) 2023 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! قواعد PSST وأنماط روابطها — ترجمة حرفية إلى Rust من brave-core
//! (MPL 2.0)، commit `94b90e57081f23ad4fed2e803cd5f06a5708a85b`
//! (1.104.1)، الملفات:
//! - `components/psst/core/browser/psst_rule.h`
//! - `components/psst/core/browser/psst_rule.cc`
//! - اختباراتها `psst_rule_unittest.cc` منعكسة أسفل الملف بنفس
//!   البيانات والترتيب.
//!
//! `base::JSONReader`/`JSONValueConverter` و`GURL` و
//! `base::MatchPattern` حدود Chromium في `bounds` (عيب PSST-10).
//! ملحوظة حرفية: `version_` في الأصل بلا قيمة ابتدائية؛ غياب
//! `version` من JSON يتركها غير مهيأة في C++، وهنا تبدأ صفرًا —
//! فرق موثق في عيب PSST-12. لا إيقاف فوري في هذا الملف: الأنماط
//! والقواعد الفاسدة قيم مرجعة و`continue` كما الأصل.

use std::path::PathBuf;

use crate::bounds::{
    json_read_list, match_pattern, FilePath, GUrl, Value, K_HTTPS_SCHEME,
    K_STANDARD_SCHEME_SEPARATOR,
};

// مفاتيح psst.json كما في الـnamespace المجهول في psst_rule.cc.
const K_INCLUDE: &str = "include";
const K_EXCLUDE: &str = "exclude";
const K_NAME: &str = "name";
const K_VERSION: &str = "version";
const K_USER_SCRIPT: &str = "user_script";
const K_POLICY_SCRIPT: &str = "policy_script";

/// `GetUrlPatternsFromValue` في `psst_rule.cc`: القيمة يجب أن
/// تكون قائمة نصوص، وكل نص نمط صالح، وإلا `false` (والأصل يسجل
/// `DVLOG(1)` للنمط الفاسد).
fn get_url_patterns_from_value(value: &Value, result: &mut Vec<PsstUrlPattern>) -> bool {
    let Value::List(list) = value else {
        return false;
    };
    for item in list {
        let Value::String(text) = item else {
            return false;
        };
        let Some(pattern) = PsstUrlPattern::create(text) else {
            return false;
        };
        result.push(pattern);
    }
    true
}

/// `GetFilePathFromValue` في `psst_rule.cc`:
/// `base::FilePath::FromASCII(val)`.
fn get_file_path_from_value(value: &Value, result: &mut FilePath) -> bool {
    let Value::String(text) = value else {
        return false;
    };
    *result = PathBuf::from(text);
    true
}

/// `struct PsstUrlPattern` — تعليق الأصل: نمط مطابقة رابط مبسط
/// محلل من إدخال `include`/`exclude` في psst.json، مثل
/// `https://twitter.com/*` أو `https://*.twitter.com/*`. مخطط
/// https وحده مدعوم. بادئة host اختيارية `*.` تطابق النطاق وكل
/// نطاقاته الفرعية. الـpath يدعم بدائل `*` الكروية.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PsstUrlPattern {
    pub scheme: String,
    pub host: String,
    pub match_subdomains: bool,
    pub path: String,
}

impl PsstUrlPattern {
    /// `PsstUrlPattern::Create(pattern)` — تعليق الأصل: يحلل
    /// النمط، ويعيد `std::nullopt` إن كان مشوهًا أو لا يستعمل
    /// مخطط https. الفروع بترتيب `psst_rule.cc`.
    pub fn create(pattern: &str) -> Option<Self> {
        let scheme_end = pattern.find(K_STANDARD_SCHEME_SEPARATOR)?;
        let mut result = PsstUrlPattern {
            // مواضع الجرد (فئة ج): get بقيمة None عند الفشل كما
            // substr/nullopt في الأصل، بلا فهرسة منهية.
            scheme: pattern.get(..scheme_end)?.to_string(),
            ..PsstUrlPattern::default()
        };
        // https وحده مدعوم (يعكس URLPattern::SCHEME_HTTPS).
        if result.scheme != K_HTTPS_SCHEME {
            return None;
        }
        let host_start = scheme_end + K_STANDARD_SCHEME_SEPARATOR.len();
        // مكوّن path مطلوب (مثل `/*` الختامية).
        let path_start = host_start + pattern.get(host_start..)?.find('/')?;
        let mut host = pattern.get(host_start..path_start)?.to_string();
        // بادئة `*.` تطابق النطاق وكل نطاقاته الفرعية.
        const K_SUBDOMAIN_PREFIX: &str = "*.";
        if let Some(stripped) = host.strip_prefix(K_SUBDOMAIN_PREFIX) {
            result.match_subdomains = true;
            host = stripped.to_string();
        }
        if host.is_empty() {
            return None;
        }
        result.host = host;
        result.path = pattern.get(path_start..)?.to_string();
        Some(result)
    }

    /// `PsstUrlPattern::Matches(url)` بفروع `psst_rule.cc`.
    pub fn matches(&self, url: &GUrl) -> bool {
        if url.scheme() != self.scheme {
            return false;
        }
        if self.match_subdomains {
            if url.host() != self.host && !url.host().ends_with(&format!(".{}", self.host)) {
                return false;
            }
        } else if url.host() != self.host {
            return false;
        }
        match_pattern(url.path(), &self.path)
    }
}

/// `class PsstRule` — تعليق الأصل: تصف قاعدة واحدة في ملف
/// psst.json (انظر صيغته في `psst_rule.h`؛ قيم مفتاحَي
/// `_script` مسارات نسبية إلى المكوّن تحت `scripts/<name>/` لا
/// محتويات سكربت).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PsstRule {
    include_patterns: Vec<PsstUrlPattern>,
    exclude_patterns: Vec<PsstUrlPattern>,
    name: String,
    // مسارات (لا محتويات!) نسبية إلى المكوّن تحت scripts/.
    policy_script_path: FilePath,
    user_script_path: FilePath,
    // يُستعمل للتحقق أن آخر سكربت محقون هو أحدث إصدار.
    version: i32,
}

impl PsstRule {
    /// `PsstRule::ParseRules(contents)` — تعليق الأصل: يحلل
    /// محتويات ملف psst.json إلى vector من PsstRule. الفروع
    /// بترتيب `psst_rule.cc`: فارغ أو JSON فاسد أو جذر غير قائمة
    /// `None`، وقاعدة فاسدة تُتخطى بـ`continue` لا تُفشل الكل.
    /// تسجيل المحوّل (`RegisterJSONConverter`) بترتيبه: include،
    /// exclude، name، user_script، policy_script، version؛
    /// الحقل الغائب يبقى بقيمته الافتراضية كما يفعل
    /// `JSONValueConverter` (قاعدة الاختبار الأولى بلا exclude).
    pub fn parse_rules(contents: &str) -> Option<Vec<PsstRule>> {
        if contents.is_empty() {
            return None;
        }
        let root = json_read_list(contents)?;
        let mut rules = Vec::new();
        for item in &root {
            let mut rule = PsstRule::default();
            if !convert_rule(item, &mut rule) {
                continue;
            }
            rules.push(rule);
        }
        Some(rules)
    }

    /// `PsstRule::ShouldInsertScript(url)` — تعليق الأصل: يتحقق
    /// أن هذه القاعدة تطابق الرابط المعطى. الاستبعاد أولًا ثم
    /// الإدراج كما `psst_rule.cc`.
    pub fn should_insert_script(&self, url: &GUrl) -> bool {
        // إن طابق الرابط نمطًا مستبعدًا صراحة فلا تنطبق القاعدة.
        if self
            .exclude_patterns
            .iter()
            .any(|pattern| pattern.matches(url))
        {
            return false;
        }
        // إن لم يطابق الرابط نمطًا مدرجًا صراحة فلا تنطبق القاعدة.
        if !self
            .include_patterns
            .iter()
            .any(|pattern| pattern.matches(url))
        {
            return false;
        }
        true
    }

    /// `name()`.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// `policy_script_path()`.
    pub fn policy_script_path(&self) -> &FilePath {
        &self.policy_script_path
    }

    /// `user_script_path()`.
    pub fn user_script_path(&self) -> &FilePath {
        &self.user_script_path
    }

    /// `version()`.
    pub fn version(&self) -> i32 {
        self.version
    }
}

/// مقابل `base::JSONValueConverter<PsstRule>::Convert` بالحقول
/// المسجلة في `RegisterJSONConverter` وبترتيبها.
fn convert_rule(value: &Value, rule: &mut PsstRule) -> bool {
    let Some(dict) = value.get_if_dict() else {
        return false;
    };
    if let Some(field) = dict.get(K_INCLUDE) {
        if !get_url_patterns_from_value(field, &mut rule.include_patterns) {
            return false;
        }
    }
    if let Some(field) = dict.get(K_EXCLUDE) {
        if !get_url_patterns_from_value(field, &mut rule.exclude_patterns) {
            return false;
        }
    }
    if let Some(field) = dict.get(K_NAME) {
        let Value::String(name) = field else {
            return false;
        };
        rule.name = name.clone();
    }
    if let Some(field) = dict.get(K_USER_SCRIPT) {
        if !get_file_path_from_value(field, &mut rule.user_script_path) {
            return false;
        }
    }
    if let Some(field) = dict.get(K_POLICY_SCRIPT) {
        if !get_file_path_from_value(field, &mut rule.policy_script_path) {
            return false;
        }
    }
    if let Some(field) = dict.get(K_VERSION) {
        let Value::Int(version) = field else {
            return false;
        };
        rule.version = *version;
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    // بيانات psst_rule_unittest.cc حرفيًا وبنفس الترتيب.
    const K_RULES: &str = r#"[
        {
            "name": "a",
            "include": [
                "https://a.com/*"
            ],
            "exclude": [
                "https://a.com/exclude/*"
            ],
            "version": 1,
            "user_script": "user.js",
            "policy_script": "policy.js"
        }
    ]"#;

    const K_RULES_NO_EXCLUDE: &str = r#"[
        {
            "name": "b",
            "include": [
                "https://b.com/*"
            ],
            "exclude": [
            ],
            "version": 2,
            "user_script": "user_script.js",
            "policy_script": "policy_script.js"
        }
    ]"#;

    const K_RULES_WITH_SUBDOMAIN: &str = r#"[
      {
          "name": "a",
          "include": [
              "https://*.a.com/*"
          ],
          "exclude": [
              "https://a.com/exclude/*"
          ],
          "version": 1,
          "user_script": "user.js",
          "policy_script": "policy.js"
      }
  ]"#;

    const K_RULES_MULTIPLE: &str = r#"[
        {
            "name": "a",
            "include": [
                "https://a.com/*"
            ],
            "version": 1,
            "user_script": "user.js",
            "policy_script": "policy.js"
      },
      {
          "name": "b",
          "include": [
              "https://b.com/*"
          ],
          "exclude": [
                "https://b.com/exclude/*"
          ],
          "version": 2,
          "user_script": "user_script.js",
          "policy_script": "policy_script.js"
      }
  ]"#;

    /// `TEST_F(PsstRuleUnitTest, ParseRulesWithExclude)`.
    #[test]
    fn parse_rules_with_exclude() {
        let psst_rules_with_exclude = PsstRule::parse_rules(K_RULES);
        assert!(psst_rules_with_exclude.is_some());
        let psst_rules_with_exclude = psst_rules_with_exclude.unwrap_or_default();
        assert_eq!(psst_rules_with_exclude.len(), 1);

        let rule = &psst_rules_with_exclude[0];

        assert_eq!(rule.name(), "a");
        assert_eq!(rule.version(), 1);
        assert_eq!(rule.user_script_path(), &PathBuf::from("user.js"));
        assert_eq!(rule.policy_script_path(), &PathBuf::from("policy.js"));
        // include rule
        assert!(rule.should_insert_script(&GUrl::new("https://a.com/page.html")));
        assert!(!rule.should_insert_script(&GUrl::new("http://a.com/page.html")));
        assert!(!rule.should_insert_script(&GUrl::new("https://b.a.com/page.html")));
        assert!(!rule.should_insert_script(&GUrl::new("https://b.com/a.com")));

        // exclude rule
        assert!(!rule.should_insert_script(&GUrl::new("https://a.com/exclude/page.html")));
        assert!(rule.should_insert_script(&GUrl::new("https://a.com/blah/exclude/page.html")));
    }

    /// `TEST_F(PsstRuleUnitTest, ParseRulesNoExclude)`.
    #[test]
    fn parse_rules_no_exclude() {
        let psst_rules_with_exclude = PsstRule::parse_rules(K_RULES_NO_EXCLUDE);
        assert!(psst_rules_with_exclude.is_some());
        let psst_rules_with_exclude = psst_rules_with_exclude.unwrap_or_default();
        assert_eq!(psst_rules_with_exclude.len(), 1);

        let rule = &psst_rules_with_exclude[0];
        assert_eq!(rule.name(), "b");
        assert_eq!(rule.version(), 2);
        assert_eq!(rule.user_script_path(), &PathBuf::from("user_script.js"));
        assert_eq!(
            rule.policy_script_path(),
            &PathBuf::from("policy_script.js")
        );

        assert!(rule.should_insert_script(&GUrl::new("https://b.com/page.html")));
        assert!(rule.should_insert_script(&GUrl::new("https://b.com/exclude/page.html")));
    }

    /// `TEST_F(PsstRuleUnitTest, ParseRulesWithSubdomain)`.
    #[test]
    fn parse_rules_with_subdomain() {
        let psst_rules_with_exclude = PsstRule::parse_rules(K_RULES_WITH_SUBDOMAIN);
        assert!(psst_rules_with_exclude.is_some());
        let psst_rules_with_exclude = psst_rules_with_exclude.unwrap_or_default();
        assert_eq!(psst_rules_with_exclude.len(), 1);

        let rule = &psst_rules_with_exclude[0];
        assert_eq!(rule.name(), "a");
        assert_eq!(rule.version(), 1);
        assert_eq!(rule.user_script_path(), &PathBuf::from("user.js"));
        assert_eq!(rule.policy_script_path(), &PathBuf::from("policy.js"));

        // include rule
        assert!(rule.should_insert_script(&GUrl::new("https://a.com/page.html")));
        assert!(rule.should_insert_script(&GUrl::new("https://b.a.com/page.html")));
        assert!(!rule.should_insert_script(&GUrl::new("https://a.b.com/page.html")));

        // exclude rule
        assert!(rule.should_insert_script(&GUrl::new("https://b.a.com/exclude/page.html")));
        assert!(!rule.should_insert_script(&GUrl::new("https://a.com/exclude/page.html")));
        assert!(rule.should_insert_script(&GUrl::new("https://a.com/blah/exclude/page.html")));
    }

    /// `TEST_F(PsstRuleUnitTest, ParseRulesMultipleWithExclude)`.
    #[test]
    fn parse_rules_multiple_with_exclude() {
        let psst_rules_with_exclude = PsstRule::parse_rules(K_RULES_MULTIPLE);
        assert!(psst_rules_with_exclude.is_some());
        let psst_rules_with_exclude = psst_rules_with_exclude.unwrap_or_default();
        assert_eq!(psst_rules_with_exclude.len(), 2);

        let rule1 = &psst_rules_with_exclude[0];
        let rule2 = &psst_rules_with_exclude[1];

        assert_eq!(rule1.name(), "a");
        assert_eq!(rule1.version(), 1);
        assert_eq!(rule1.user_script_path(), &PathBuf::from("user.js"));
        assert_eq!(rule1.policy_script_path(), &PathBuf::from("policy.js"));

        assert_eq!(rule2.name(), "b");
        assert_eq!(rule2.version(), 2);
        assert_eq!(rule2.user_script_path(), &PathBuf::from("user_script.js"));
        assert_eq!(
            rule2.policy_script_path(),
            &PathBuf::from("policy_script.js")
        );

        // rule1
        assert!(rule1.should_insert_script(&GUrl::new("https://a.com/page.html")));
        assert!(rule1.should_insert_script(&GUrl::new("https://a.com/exclude/page.html")));
        assert!(!rule1.should_insert_script(&GUrl::new("https://b.com/page.html")));

        // rule2
        assert!(rule2.should_insert_script(&GUrl::new("https://b.com/page.html")));
        assert!(!rule2.should_insert_script(&GUrl::new("https://b.com/exclude/page.html")));
        assert!(!rule2.should_insert_script(&GUrl::new("https://a.com/page.html")));
    }

    /// `TEST_F(PsstRuleUnitTest, ParseRulesInvalidContent)`.
    #[test]
    fn parse_rules_invalid_content() {
        // empty/non-existent file
        assert_eq!(PsstRule::parse_rules(""), None);
        // dictionary instead of array
        assert_eq!(PsstRule::parse_rules("{}"), None);
        // not valid json
        assert_eq!(PsstRule::parse_rules("fdsa"), None);
    }

    /// حدود مواضع الجرد (فئة ج): أنماط مقطوعة/فارغة
    /// `None` كما nullopt الأصل، بلا فهرسة منهية.
    #[test]
    fn url_pattern_boundaries() {
        assert_eq!(PsstUrlPattern::create(""), None);
        assert_eq!(PsstUrlPattern::create("https://"), None);
        assert_eq!(PsstUrlPattern::create("https:///x"), None);
        assert_eq!(PsstUrlPattern::create("https://*./x"), None);
        assert_eq!(PsstUrlPattern::create("https://a.com"), None);
        assert_eq!(PsstUrlPattern::create("http://a.com/*"), None);
        let pattern = PsstUrlPattern::create("https://*.a.com/*").expect("pattern");
        assert!(pattern.match_subdomains);
        assert_eq!(pattern.host, "a.com");
        assert_eq!(pattern.path, "/*");
    }
}
