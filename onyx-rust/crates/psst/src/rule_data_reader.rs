// Copyright (c) 2025 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! قارئ بيانات القاعدة — ترجمة حرفية إلى Rust من brave-core
//! (MPL 2.0)، commit `94b90e57081f23ad4fed2e803cd5f06a5708a85b`
//! (1.104.1)، الملفات:
//! - `components/psst/core/browser/rule_data_reader.h`
//! - `components/psst/core/browser/rule_data_reader.cc`
//! - اختباراتها `rule_data_reader_unittest.cc` منعكسة أسفل الملف
//!   بنفس البيانات والترتيب؛ تجهيزة الملفات تُبنى في مجلد مؤقت
//!   بمحتويات `components/test/data/psst/scripts/a/` حرفيًا بدل
//!   قراءة شجرة المرجع.
//!
//! `base::ReadFileToString` حد Chromium: فشل القراءة أو محتوى
//! فارغ يقابل `None` كما الأصل. لا إيقاف فوري في هذا الملف.

use std::path::Path;

use crate::bounds::FilePath;

/// `kScriptsDir` في `rule_data_reader.cc`.
const K_SCRIPTS_DIR: &str = "scripts";

/// `ReadFile` في الـnamespace المجهول: فشل أو فارغ `std::nullopt`.
fn read_file(file_path: &Path) -> Option<String> {
    match std::fs::read_to_string(file_path) {
        Ok(contents) if !contents.is_empty() => Some(contents),
        _ => None,
    }
}

/// `class RuleDataReader` — تعليق الأصل: قارئ ملفات بيانات
/// القاعدة (user.js وpolicy.js) لقاعدة معطاة؛ الملفات مخزنة في
/// مجلد المكوّن تحت `scripts/<rule_name>/user.js` و
/// `scripts/<rule_name>/policy.js`.
pub struct RuleDataReader {
    prefix: FilePath,
}

impl RuleDataReader {
    /// `RuleDataReader(component_path)`:
    /// `prefix_ = component_path.Append(kScriptsDir)`.
    pub fn new(component_path: &Path) -> Self {
        Self {
            prefix: component_path.join(K_SCRIPTS_DIR),
        }
    }

    /// `ReadUserScript(rule_name, user_script_path)`:
    /// `prefix_.AppendASCII(rule_name).Append(user_script_path)`.
    pub fn read_user_script(&self, rule_name: &str, user_script_path: &Path) -> Option<String> {
        read_file(&self.prefix.join(rule_name).join(user_script_path))
    }

    /// `ReadPolicyScript(rule_name, policy_script_path)` بنفس
    /// تركيب المسار.
    pub fn read_policy_script(&self, rule_name: &str, policy_script_path: &Path) -> Option<String> {
        read_file(&self.prefix.join(rule_name).join(policy_script_path))
    }
}

#[cfg(test)]
pub(crate) mod test_fixture {
    use std::path::PathBuf;

    /// محتويات `components/test/data/psst/scripts/a/user.js`
    /// حرفيًا.
    pub const A_USER_JS: &str = "// Copyright (c) 2023 The Brave Authors. All rights reserved.\n// This Source Code Form is subject to the terms of the Mozilla Public\n// License, v. 2.0. If a copy of the MPL was not distributed with this file,\n// You can obtain one at https://mozilla.org/MPL/2.0/.\n\n(() => {\n  const getUserId = () => {\n    return \"user1\"\n  }\n  document.title = 'a_user-';\n  return {\n      \"user_id\": getUserId(),\n      \"site_name\": \"site name\",\n      \"tasks\": [\n        {\"uid\": \"1\", \"url\": \"https://a.test/settings/privacy_setting_1\", \"description\": \"privacy setting #1\"},\n        {\"uid\": \"2\", \"url\": \"https://a.test/settings/privacy_setting_2\", \"description\": \"privacy setting #2\"},\n      ]\n  }\n})();\n";

    /// محتويات `components/test/data/psst/scripts/a/policy.js`
    /// حرفيًا.
    pub const A_POLICY_JS: &str = "// Copyright (c) 2023 The Brave Authors. All rights reserved.\n// This Source Code Form is subject to the terms of the Mozilla Public\n// License, v. 2.0. If a copy of the MPL was not distributed with this file,\n// You can obtain one at https://mozilla.org/MPL/2.0/.\n\ndocument.title += 'a_policy';\n";

    /// محتويات `components/test/data/psst/scripts/b/user.js`
    /// حرفيًا.
    pub const B_USER_JS: &str = "// Copyright (c) 2023 The Brave Authors. All rights reserved.\n// This Source Code Form is subject to the terms of the Mozilla Public\n// License, v. 2.0. If a copy of the MPL was not distributed with this file,\n// You can obtain one at https://mozilla.org/MPL/2.0/.\n\n(() => {\n  return new Promise((resolve) => {\n    document.title = 'b_user-';\n    resolve(false)\n  })\n})();\n";

    /// محتويات `components/test/data/psst/scripts/b/policy.js`
    /// حرفيًا.
    pub const B_POLICY_JS: &str = "// Copyright (c) 2023 The Brave Authors. All rights reserved.\n// This Source Code Form is subject to the terms of the Mozilla Public\n// License, v. 2.0. If a copy of the MPL was not distributed with this file,\n// You can obtain one at https://mozilla.org/MPL/2.0/.\n\ndocument.title += 'b_policy';\n";

    /// محتويات `components/test/data/psst/psst.json` حرفيًا.
    pub const PSST_JSON: &str = "[\n    {\n        \"name\": \"a\",\n        \"include\": [\n            \"https://a.test/*\"\n        ],\n        \"exclude\": [\n        ],\n        \"version\": 1,\n        \"user_script\": \"user.js\",\n        \"policy_script\": \"policy.js\"\n    },\n    {\n        \"name\": \"b\",\n        \"include\": [\n            \"https://b.test/*\"\n        ],\n        \"exclude\": [\n        ],\n        \"version\": 1,\n        \"user_script\": \"user.js\",\n        \"policy_script\": \"policy.js\"\n    },\n    {\n        \"name\": \"rule_with_wrong_script_path\",\n        \"include\": [\n            \"https://url.test/*\"\n        ],\n        \"exclude\": [\n        ],\n        \"version\": 1,\n        \"user_script\": \"user.js\",\n        \"policy_script\": \"policy.js\"\n    }\n]\n";

    /// محتويات `components/test/data/psst/wrong_psst/psst.json`
    /// حرفيًا.
    pub const WRONG_PSST_JSON: &str = "broken file content\n";

    /// مجلد مؤقت فريد يحاكي `brave/components/test/data/psst`
    /// ويُحذف عند الإسقاط.
    pub struct TestDataDir {
        pub base: PathBuf,
    }

    impl TestDataDir {
        pub fn new(tag: &str) -> Self {
            let base =
                std::env::temp_dir().join(format!("onyx-rust-psst-{tag}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&base);
            let scripts_a = base.join("scripts").join("a");
            let scripts_b = base.join("scripts").join("b");
            let wrong = base.join("wrong_psst");
            for dir in [&scripts_a, &scripts_b, &wrong] {
                std::fs::create_dir_all(dir).expect("create fixture dir");
            }
            std::fs::write(base.join("psst.json"), PSST_JSON).expect("write psst.json");
            std::fs::write(wrong.join("psst.json"), WRONG_PSST_JSON)
                .expect("write wrong psst.json");
            std::fs::write(scripts_a.join("user.js"), A_USER_JS).expect("write a user");
            std::fs::write(scripts_a.join("policy.js"), A_POLICY_JS).expect("write a policy");
            std::fs::write(scripts_b.join("user.js"), B_USER_JS).expect("write b user");
            std::fs::write(scripts_b.join("policy.js"), B_POLICY_JS).expect("write b policy");
            Self { base }
        }
    }

    impl Drop for TestDataDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.base);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::test_fixture::{TestDataDir, A_POLICY_JS, A_USER_JS};
    use super::*;
    use std::path::PathBuf;

    // ثوابت rule_data_reader_unittest.cc حرفيًا.
    const K_USER_SCRIPT_PATH: &str = "user.js";
    const K_POLICY_SCRIPT_PATH: &str = "policy.js";
    const K_EXISTING_RULE_NAME: &str = "a";
    const K_NOT_EXISTING_RULE_NAME: &str = "rule_with_wrong_script_path";

    /// `TEST_F(RuleDataReaderUnitTest, LoadComponentScripts)`.
    #[test]
    fn load_component_scripts() {
        let fixture = TestDataDir::new("reader-load");
        let crr = RuleDataReader::new(&fixture.base);

        let user_script = PathBuf::from(K_USER_SCRIPT_PATH);
        let policy_script = PathBuf::from(K_POLICY_SCRIPT_PATH);

        let user_script_content = crr.read_user_script(K_EXISTING_RULE_NAME, &user_script);
        assert!(user_script_content.is_some());
        assert!(!user_script_content.as_deref().unwrap_or("").is_empty());
        assert_eq!(user_script_content.as_deref(), Some(A_USER_JS));

        let policy_script_content = crr.read_policy_script(K_EXISTING_RULE_NAME, &policy_script);
        assert!(policy_script_content.is_some());
        assert!(!policy_script_content.as_deref().unwrap_or("").is_empty());
        assert_eq!(policy_script_content.as_deref(), Some(A_POLICY_JS));
    }

    /// `TEST_F(RuleDataReaderUnitTest,
    /// TryToLoadWrongWithComponentScriptPath)`.
    #[test]
    fn try_to_load_wrong_with_component_script_path() {
        let fixture = TestDataDir::new("reader-wrong");
        let crr = RuleDataReader::new(&fixture.base);

        let user_script =
            crr.read_user_script(K_NOT_EXISTING_RULE_NAME, &PathBuf::from(K_USER_SCRIPT_PATH));
        assert!(user_script.is_none());

        let policy_script = crr.read_policy_script(
            K_NOT_EXISTING_RULE_NAME,
            &PathBuf::from(K_POLICY_SCRIPT_PATH),
        );
        assert!(policy_script.is_none());
    }
}
