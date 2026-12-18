// Copyright (c) 2023 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! سجل قواعد PSST — ترجمة حرفية إلى Rust من brave-core (MPL 2.0)،
//! commit `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفات:
//! - `components/psst/core/browser/psst_rule_registry.h`
//! - `components/psst/core/browser/psst_rule_registry_impl.h`
//! - `components/psst/core/browser/psst_rule_registry_impl.cc`
//! - اختباراتها `psst_rule_registry_unittest.cc` منعكسة أسفل
//!   الملف بنفس البيانات والترتيب.
//!
//! حدود Chromium: `base::ThreadPool::PostTaskAndReplyWithResult`
//! (قراءة الملف وبناء MatchedRule على خيط MayBlock ثم الرد)
//! تُنفذ هنا متزامنة بنفس ترتيب القرارات والنداءات الراجعة —
//! الجدولة نفسها عيب PSST-09. مفردة `GetInstance()`
//! (`base::NoDestructor`) حدّية كذلك. موضع إيقاف فوري واحد كما
//! الأصل (SPEC بندا 19/20): `CHECK(FeatureList::IsEnabled(
//! kEnablePsst))` في `LoadRules` — مستدعيها في المكوّن
//! (`ComponentReady`) لا يصل إلا بعد `RegisterPsstComponent`
//! الذي يعود مبكرًا عند إطفاء الـfeature، فالفرع مستحيل إلا
//! ببرمجة خاطئة، ويقابله `panic!` باختبار should_panic. قيمة
//! الـfeature تصل كمدخل حدّي. ملف مفقود أو فاسد خطأ عادي بلا
//! إيقاف كما الأصل.

use std::path::Path;

use crate::bounds::{FilePath, GUrl};
use crate::matched_rule::MatchedRule;
use crate::psst_rule::PsstRule;
use crate::rule_data_reader::RuleDataReader;

/// `PsstRuleRegistry::OnLoadCallback`:
/// `base::OnceCallback<void(const std::string&,
/// const std::vector<PsstRule>&)>`.
pub type OnLoadCallback = Box<dyn FnOnce(&str, &[PsstRule])>;

/// نداء `CheckIfMatch` الراجع:
/// `base::OnceCallback<void(std::unique_ptr<MatchedRule>)>`.
pub type OnMatchedCallback = Box<dyn FnOnce(Option<Box<MatchedRule>>)>;

/// `class PsstRuleRegistry` — تعليق الأصل: يمثل سجل قواعد PSST؛
/// يتيح تحميل كل العناصر من ملف psst.json ومطابقتها بالرابط،
/// وللقواعد المطابقة يحمّل بيانات القاعدة (محتويات user.js
/// وpolicy.js) بقارئ بيانات القاعدة.
pub trait PsstRuleRegistry {
    /// `CheckIfMatch(url, cb, no_matched_rules_callback)` —
    /// تعليق الأصل: يعيد قاعدة PSST المطابقة إن وجدت.
    fn check_if_match(
        &mut self,
        url: &GUrl,
        cb: OnMatchedCallback,
        no_matched_rules_callback: Box<dyn FnOnce()>,
    );

    /// `LoadRules(path, cb)`. قيمة
    /// `base::FeatureList::IsEnabled(kEnablePsst)` حدّية تصل
    /// كمدخل `feature_enabled`.
    fn load_rules(&mut self, path: &Path, feature_enabled: bool, cb: OnLoadCallback);
}

/// `kJsonFile` في `psst_rule_registry_impl.cc`.
const K_JSON_FILE: &str = "psst.json";

/// `ReadFile` في الـnamespace المجهول: فشل أو فارغ يعيد النص كما
/// هو (فارغًا) مع `VLOG(2)` في الأصل.
fn read_file(file_path: &Path) -> String {
    std::fs::read_to_string(file_path).unwrap_or_default()
}

/// `class PsstRuleRegistryImpl` بحقليه بترتيب الأصل.
#[derive(Default)]
pub struct PsstRuleRegistryImpl {
    rules: Vec<PsstRule>,
    component_path: FilePath,
}

impl PsstRuleRegistryImpl {
    /// المنشئ الخاص في الأصل (`friend PsstRuleRegistryUnitTest`
    /// و`base::NoDestructor`)؛ هنا عام لحد المفردة PSST-09.
    pub fn new() -> Self {
        Self::default()
    }

    /// `OnLoadRules(cb, contents)`: تحليل ناجح يستبدل القواعد،
    /// والنداء الراجع يتلقى المحتويات والقواعد الحالية دائمًا.
    fn on_load_rules(&mut self, cb: OnLoadCallback, contents: &str) {
        let parsed_rules = PsstRule::parse_rules(contents);
        if let Some(parsed_rules) = parsed_rules {
            self.rules = parsed_rules;
        }
        cb(contents, &self.rules);
    }
}

impl PsstRuleRegistry for PsstRuleRegistryImpl {
    fn check_if_match(
        &mut self,
        url: &GUrl,
        cb: OnMatchedCallback,
        no_matched_rules_callback: Box<dyn FnOnce()>,
    ) {
        for rule in &self.rules {
            if rule.should_insert_script(url) {
                // الأصل: PostTaskAndReplyWithResult على MayBlock
                // بـMatchedRule::Create وقارئ جديد من component_path.
                let matched = MatchedRule::create(
                    Some(Box::new(RuleDataReader::new(&self.component_path))),
                    rule,
                );
                cb(matched);
                // Only ever find one matching rule.
                return;
            }
        }
        no_matched_rules_callback();
    }

    fn load_rules(&mut self, path: &Path, feature_enabled: bool, cb: OnLoadCallback) {
        // CHECK(base::FeatureList::IsEnabled(kEnablePsst)) في
        // الأصل: RegisterPsstComponent يعود مبكرًا عند الإطفاء
        // فلا يصل ComponentReady إلى هنا، والفرع مستحيل إلا
        // ببرمجة خاطئة.
        if !feature_enabled {
            panic!("CHECK failed: base::FeatureList::IsEnabled(kEnablePsst)");
        }
        self.component_path = path.to_path_buf();
        // الأصل: PostTaskAndReplyWithResult بقراءة
        // path.Append(kJsonFile) ثم OnLoadRules.
        let contents = read_file(&path.join(K_JSON_FILE));
        self.on_load_rules(cb, &contents);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rule_data_reader::test_fixture::{
        TestDataDir, A_POLICY_JS, A_USER_JS, PSST_JSON, WRONG_PSST_JSON,
    };
    use std::cell::RefCell;
    use std::path::PathBuf;
    use std::rc::Rc;

    // ثوابت psst_rule_registry_unittest.cc حرفيًا.
    const K_TEST_PSST_RULES_COUNT: usize = 3;
    const K_PSST_JSON_FILE_NAME: &str = "psst.json";

    type LoadResult = Rc<RefCell<Option<(String, usize)>>>;

    fn load_future() -> (LoadResult, OnLoadCallback) {
        let slot: LoadResult = Rc::new(RefCell::new(None));
        let captured = Rc::clone(&slot);
        (
            slot,
            Box::new(move |contents: &str, rules: &[PsstRule]| {
                *captured.borrow_mut() = Some((contents.to_string(), rules.len()));
            }),
        )
    }

    /// `TEST_F(PsstRuleRegistryUnitTest, LoadConcreteRule)`.
    /// الـfeature مفعّلة في تجهيزة الأصل بـScopedFeatureList.
    #[test]
    fn load_concrete_rule() {
        let fixture = TestDataDir::new("registry-load");
        let mut registry = PsstRuleRegistryImpl::new();
        {
            let (future, cb) = load_future();
            registry.load_rules(&fixture.base, true, cb);
            let loaded = future.borrow();
            let loaded = loaded.as_ref().expect("load callback");
            assert_eq!(loaded.1, K_TEST_PSST_RULES_COUNT);
            assert_eq!(loaded.0, PSST_JSON);
            assert_eq!(
                loaded.0,
                read_file(&fixture.base.join(K_PSST_JSON_FILE_NAME))
            );
        }

        let matched: Rc<RefCell<Option<Option<Box<MatchedRule>>>>> = Rc::new(RefCell::new(None));
        let captured = Rc::clone(&matched);
        let no_matched_calls = Rc::new(RefCell::new(0));
        let no_matched_captured = Rc::clone(&no_matched_calls);
        registry.check_if_match(
            &GUrl::new("https://a.test"),
            Box::new(move |rule| {
                *captured.borrow_mut() = Some(rule);
            }),
            Box::new(move || {
                *no_matched_captured.borrow_mut() += 1;
            }),
        );
        assert_eq!(*no_matched_calls.borrow(), 0);

        let matched = matched.borrow();
        let matched_rule = matched.as_ref().expect("match callback");
        assert!(matched_rule.is_some());
        let matched_rule = matched_rule.as_ref().expect("matched rule");
        assert_eq!(matched_rule.name(), "a");
        assert_eq!(matched_rule.user_script(), A_USER_JS);
        assert_eq!(matched_rule.policy_script(), A_POLICY_JS);
    }

    /// `TEST_F(PsstRuleRegistryUnitTest,
    /// CheckIfMatchWithNoRulesLoaded)`.
    #[test]
    fn check_if_match_with_no_rules_loaded() {
        let mut registry = PsstRuleRegistryImpl::new();
        let matched_calls = Rc::new(RefCell::new(0));
        let matched_captured = Rc::clone(&matched_calls);
        let no_matched_calls = Rc::new(RefCell::new(0));
        let no_matched_captured = Rc::clone(&no_matched_calls);
        registry.check_if_match(
            &GUrl::new("https://a.test"),
            Box::new(move |_| {
                *matched_captured.borrow_mut() += 1;
            }),
            Box::new(move || {
                *no_matched_captured.borrow_mut() += 1;
            }),
        );
        assert_eq!(*matched_calls.borrow(), 0);
        assert_eq!(*no_matched_calls.borrow(), 1);
    }

    /// `TEST_F(PsstRuleRegistryUnitTest, RulesLoading)`.
    #[test]
    fn rules_loading() {
        let fixture = TestDataDir::new("registry-rules");
        let mut registry = PsstRuleRegistryImpl::new();
        let (future, cb) = load_future();
        registry.load_rules(&fixture.base, true, cb);
        let loaded = future.borrow();
        let loaded = loaded.as_ref().expect("load callback");
        assert_eq!(loaded.1, K_TEST_PSST_RULES_COUNT);
        assert_eq!(
            loaded.0,
            read_file(&fixture.base.join(K_PSST_JSON_FILE_NAME))
        );
    }

    /// `TEST_F(PsstRuleRegistryUnitTest, RulesLoadingEmptyPath)`.
    #[test]
    fn rules_loading_empty_path() {
        let mut registry = PsstRuleRegistryImpl::new();
        let (future, cb) = load_future();
        registry.load_rules(&PathBuf::from(""), true, cb);
        let loaded = future.borrow();
        let loaded = loaded.as_ref().expect("load callback");
        assert_eq!(loaded.1, 0);
        assert!(loaded.0.is_empty());
    }

    /// `TEST_F(PsstRuleRegistryUnitTest,
    /// RulesLoadingBrokenRulesFile)`.
    #[test]
    fn rules_loading_broken_rules_file() {
        let fixture = TestDataDir::new("registry-broken");
        let mut registry = PsstRuleRegistryImpl::new();
        let (future, cb) = load_future();
        registry.load_rules(&fixture.base.join("wrong_psst"), true, cb);
        let loaded = future.borrow();
        let loaded = loaded.as_ref().expect("load callback");
        assert_eq!(loaded.1, 0);
        assert_eq!(loaded.0, WRONG_PSST_JSON);
        assert_eq!(
            loaded.0,
            read_file(&fixture.base.join("wrong_psst").join(K_PSST_JSON_FILE_NAME))
        );
    }

    /// `TEST_F(PsstRuleRegistryUnitTest,
    /// RulesLoadingNonExistingPath)`.
    #[test]
    fn rules_loading_non_existing_path() {
        let mut registry = PsstRuleRegistryImpl::new();
        let (future, cb) = load_future();
        registry.load_rules(&PathBuf::from("non-existing-path"), true, cb);
        let loaded = future.borrow();
        let loaded = loaded.as_ref().expect("load callback");
        assert_eq!(loaded.1, 0);
        assert!(loaded.0.is_empty());
    }

    /// `TEST_F(PsstRuleRegistryUnitTest,
    /// RuleReferencesToNotExistedPath)`.
    #[test]
    fn rule_references_to_not_existed_path() {
        let fixture = TestDataDir::new("registry-wrong-path");
        let mut registry = PsstRuleRegistryImpl::new();
        {
            let (future, cb) = load_future();
            registry.load_rules(&fixture.base, true, cb);
            let loaded = future.borrow();
            let loaded = loaded.as_ref().expect("load callback");
            assert_eq!(loaded.1, K_TEST_PSST_RULES_COUNT);
            assert_eq!(
                loaded.0,
                read_file(&fixture.base.join(K_PSST_JSON_FILE_NAME))
            );
        }

        let matched: Rc<RefCell<Option<Option<Box<MatchedRule>>>>> = Rc::new(RefCell::new(None));
        let captured = Rc::clone(&matched);
        let no_matched_calls = Rc::new(RefCell::new(0));
        let no_matched_captured = Rc::clone(&no_matched_calls);
        registry.check_if_match(
            &GUrl::new("https://url.test"),
            Box::new(move |rule| {
                *captured.borrow_mut() = Some(rule);
            }),
            Box::new(move || {
                *no_matched_captured.borrow_mut() += 1;
            }),
        );
        assert_eq!(*no_matched_calls.borrow(), 0);

        // Rule has not been loaded correctly(wrong scripts path), so it
        // should not be matched.
        let matched = matched.borrow();
        assert!(matched.as_ref().expect("match callback").is_none());
    }

    /// `TEST_F(PsstRuleRegistryUnitTest, DoNotMatchRuleIfNotExists)`.
    #[test]
    fn do_not_match_rule_if_not_exists() {
        let fixture = TestDataDir::new("registry-no-match");
        let mut registry = PsstRuleRegistryImpl::new();
        {
            let (future, cb) = load_future();
            registry.load_rules(&fixture.base, true, cb);
            let loaded = future.borrow();
            let loaded = loaded.as_ref().expect("load callback");
            assert_eq!(loaded.1, K_TEST_PSST_RULES_COUNT);
            assert_eq!(
                loaded.0,
                read_file(&fixture.base.join(K_PSST_JSON_FILE_NAME))
            );
        }

        let matched_calls = Rc::new(RefCell::new(0));
        let matched_captured = Rc::clone(&matched_calls);
        let no_matched_calls = Rc::new(RefCell::new(0));
        let no_matched_captured = Rc::clone(&no_matched_calls);
        registry.check_if_match(
            &GUrl::new("https://notexisted.test"),
            Box::new(move |_| {
                *matched_captured.borrow_mut() += 1;
            }),
            Box::new(move || {
                *no_matched_captured.borrow_mut() += 1;
            }),
        );
        assert_eq!(*no_matched_calls.borrow(), 1);
        assert_eq!(*matched_calls.borrow(), 0);
    }

    /// مقابل `CHECK(FeatureList::IsEnabled(kEnablePsst))` في
    /// `psst_rule_registry_impl.cc` (SPEC بندا 19/20): لا اختبار
    /// أصلي لهذا الفرع؛ اختبارنا يؤكد الإيقاف الفوري نفسه.
    #[test]
    #[should_panic(expected = "CHECK failed: base::FeatureList::IsEnabled(kEnablePsst)")]
    fn load_rules_without_feature_checks() {
        let mut registry = PsstRuleRegistryImpl::new();
        registry.load_rules(&PathBuf::from(""), false, Box::new(|_, _| {}));
    }
}
