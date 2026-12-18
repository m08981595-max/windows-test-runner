// Copyright (c) 2025 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! القاعدة المطابقة المحمّلة — ترجمة حرفية إلى Rust من brave-core
//! (MPL 2.0)، commit `94b90e57081f23ad4fed2e803cd5f06a5708a85b`
//! (1.104.1)، الملفات:
//! - `components/psst/core/browser/matched_rule.h`
//! - `components/psst/core/browser/matched_rule.cc`
//! - اختباراتها `matched_rule_unittest.cc` منعكسة أسفل الملف بنفس
//!   البيانات والترتيب.
//!
//! موضع إيقاف فوري واحد كما الأصل (SPEC بندا 19/20):
//! `CHECK(rule_reader)` في `MatchedRule::Create` — المستدعي
//! الوحيد في المكوّن (`PsstRuleRegistryImpl::CheckIfMatch`)
//! يمرر دائمًا `std::make_unique<RuleDataReader>`، فالفرع مستحيل
//! إلا ببرمجة خاطئة، ويقابله `panic!` باختبار should_panic.
//! غياب أي سكربت خطأ عادي يعيد `None` بلا إيقاف كما الأصل.

use crate::psst_rule::PsstRule;
use crate::rule_data_reader::RuleDataReader;

/// `class MatchedRule` — تعليق الأصل: يمثل بيانات PSST المحمّلة
/// لقاعدة PsstRule طابقها الرابط.
pub struct MatchedRule {
    name: String,
    user_script: String,
    policy_script: String,
    version: i32,
}

impl MatchedRule {
    fn new(name: &str, user_script: String, policy_script: String, version: i32) -> Self {
        Self {
            name: name.to_string(),
            user_script,
            policy_script,
            version,
        }
    }

    /// `MatchedRule::Create(rule_reader, rule)` بفروع
    /// `matched_rule.cc` وترتيبها: قراءة user ثم policy، وغياب
    /// أيهما `nullptr`.
    pub fn create(
        rule_reader: Option<Box<RuleDataReader>>,
        rule: &PsstRule,
    ) -> Option<Box<MatchedRule>> {
        // CHECK(rule_reader) في الأصل: المستدعي الوحيد يمرر
        // make_unique دائمًا، فالغياب برمجة خاطئة مستحيلة.
        let Some(rule_reader) = rule_reader else {
            panic!("CHECK failed: rule_reader");
        };

        let user_script = rule_reader.read_user_script(rule.name(), rule.user_script_path());
        let policy_script = rule_reader.read_policy_script(rule.name(), rule.policy_script_path());

        let (Some(user_script), Some(policy_script)) = (user_script, policy_script) else {
            return None;
        };

        Some(Box::new(MatchedRule::new(
            rule.name(),
            user_script,
            policy_script,
            rule.version(),
        )))
    }

    /// `user_script()`.
    pub fn user_script(&self) -> &str {
        &self.user_script
    }

    /// `policy_script()`.
    pub fn policy_script(&self) -> &str {
        &self.policy_script
    }

    /// `version()`.
    pub fn version(&self) -> i32 {
        self.version
    }

    /// `name()`.
    pub fn name(&self) -> &str {
        &self.name
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rule_data_reader::test_fixture::{TestDataDir, A_POLICY_JS, A_USER_JS};

    // بيانات matched_rule_unittest.cc حرفيًا وبنفس الترتيب.
    const K_PSST_JSON_FILE_CONTENT: &str = r#"[
        {
            "name": "a",
            "include": [
                "https://a.com/*"
            ],
            "exclude": [
            ],
            "version": 1,
            "user_script": "user.js",
            "policy_script": "policy.js"
        }
    ]"#;

    const K_PSST_JSON_FILE_NO_USER_SCRIPT_CONTENT: &str = r#"[
        {
            "name": "a",
            "include": [
                "https://a.com/*"
            ],
            "exclude": [
            ],
            "version": 1,
            "user_script": "",
            "policy_script": "policy.js"
        }
    ]"#;

    const K_PSST_JSON_FILE_NO_POLICY_SCRIPT_CONTENT: &str = r#"[
        {
            "name": "a",
            "include": [
                "https://a.com/*"
            ],
            "exclude": [
            ],
            "version": 1,
            "user_script": "user.js",
            "policy_script": ""
        }
    ]"#;

    /// `TEST_F(MatchedRuleTest, LoadSimpleMatchedRule)`.
    #[test]
    fn load_simple_matched_rule() {
        let fixture = TestDataDir::new("matched-load");
        let psst_rules = PsstRule::parse_rules(K_PSST_JSON_FILE_CONTENT);
        assert!(psst_rules.is_some());
        let psst_rules = psst_rules.unwrap_or_default();
        assert_eq!(psst_rules.len(), 1);

        let matched_rule = MatchedRule::create(
            Some(Box::new(RuleDataReader::new(&fixture.base))),
            &psst_rules[0],
        );

        assert!(matched_rule.is_some());
        let matched_rule = matched_rule.expect("matched rule");

        let user_script = matched_rule.user_script();
        assert!(!user_script.is_empty());
        assert_eq!(user_script, A_USER_JS);
        let policy_script = matched_rule.policy_script();
        assert!(!policy_script.is_empty());
        assert_eq!(policy_script, A_POLICY_JS);
    }

    /// `TEST_F(MatchedRuleTest,
    /// TryToLoadMatchedRuleWithNoUserOrPolicyScript)`.
    #[test]
    fn try_to_load_matched_rule_with_no_user_or_policy_script() {
        let fixture = TestDataDir::new("matched-missing");
        let psst_rules_no_user_script =
            PsstRule::parse_rules(K_PSST_JSON_FILE_NO_USER_SCRIPT_CONTENT);
        assert!(psst_rules_no_user_script.is_some());
        let psst_rules_no_user_script = psst_rules_no_user_script.unwrap_or_default();
        assert_eq!(psst_rules_no_user_script.len(), 1);
        assert!(psst_rules_no_user_script[0]
            .user_script_path()
            .as_os_str()
            .is_empty());
        assert!(!psst_rules_no_user_script[0]
            .policy_script_path()
            .as_os_str()
            .is_empty());

        let matched_rule_no_user_script = MatchedRule::create(
            Some(Box::new(RuleDataReader::new(&fixture.base))),
            &psst_rules_no_user_script[0],
        );
        assert!(matched_rule_no_user_script.is_none());

        let psst_rules_no_policy_script =
            PsstRule::parse_rules(K_PSST_JSON_FILE_NO_POLICY_SCRIPT_CONTENT);
        assert!(psst_rules_no_policy_script.is_some());
        let psst_rules_no_policy_script = psst_rules_no_policy_script.unwrap_or_default();
        assert_eq!(psst_rules_no_policy_script.len(), 1);
        assert!(!psst_rules_no_policy_script[0]
            .user_script_path()
            .as_os_str()
            .is_empty());
        assert!(psst_rules_no_policy_script[0]
            .policy_script_path()
            .as_os_str()
            .is_empty());

        let matched_rule_no_policy_script = MatchedRule::create(
            Some(Box::new(RuleDataReader::new(&fixture.base))),
            &psst_rules_no_policy_script[0],
        );
        assert!(matched_rule_no_policy_script.is_none());
    }

    /// مقابل `CHECK(rule_reader)` في `matched_rule.cc` (SPEC
    /// بندا 19/20): لا اختبار أصلي لهذا الفرع؛ اختبارنا يؤكد
    /// الإيقاف الفوري نفسه.
    #[test]
    #[should_panic(expected = "CHECK failed: rule_reader")]
    fn create_without_rule_reader_checks() {
        let rules = PsstRule::parse_rules(K_PSST_JSON_FILE_CONTENT).unwrap_or_default();
        let _ = MatchedRule::create(None, &rules[0]);
    }
}
