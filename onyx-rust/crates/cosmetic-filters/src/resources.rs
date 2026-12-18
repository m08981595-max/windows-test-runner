// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! ترجمة حرفية للمنطق النقي في
//! `components/cosmetic_filters/browser/cosmetic_filters_resources.{h,cc}`
//! (brave-core commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b`، 1.104.1):
//! قالب `kProceduralActionsScript` بنصه، واستخراج
//! `classes`/`ids` من قاموس الإدخال، وبناء
//! `procedural_actions_script` وحذف `procedural_actions`.
//!
//! حدود بلا تنفيذ مخترع (عيوب صريحة في
//! `docs/WAVE11-COSMETIC-FILTERS-AR.md`):
//! - COSM-04: `base::JSONReader::ReadDict` بعلمي
//!   `JSON_PARSE_CHROMIUM_EXTENSIONS |
//!   JSON_REPLACE_INVALID_CHARACTERS` حدّ Chromium؛ الدالة
//!   هنا تستقبل نتيجته `Option<DictValue>` كما هي.
//! - COSM-05: `brave_shields::AdBlockEngineWrapper` حدّ
//!   adblock؛ واجهة بأسماء الأصل فقط.
//! - COSM-06: `base::EscapeJSONString(json, true, ...)` حدّ
//!   Chromium يُمرَّر كدالة؛ و`base::FeatureList::IsEnabled(
//!   kBraveAdblockProceduralFiltering)` (مفعّل افتراضيًا في
//!   `brave_shields/core/common/features.cc`) يُمرَّر كقيمة.
//! - ملكية `raw_ptr<..., DisableDanglingPtrDetection>` وكون
//!   الكائن self-owned mojo receiver حدّا Chromium/Mojo
//!   (COSM-03)؛ هنا مرجع مملوك للمحرك.

use crate::value::{DictValue, Value};

/// مفتاح الإجراءات الإجرائية في بنية `UrlCosmeticResources`
/// من adblock-rust: `brave_shields::kCosmeticResourcesProceduralActions`
/// من `components/brave_shields/core/common/brave_shield_constants.h`
/// (منطق مرتبط مباشرة، قيمته حرفيًا).
pub const K_COSMETIC_RESOURCES_PROCEDURAL_ACTIONS: &str = "procedural_actions";

/// قالب الأصل `kProceduralActionsScript` حرفيًا، بموضعي
/// `$1` (علم الميزة) و`$2` (JSON المهروب).
pub const K_PROCEDURAL_ACTIONS_SCRIPT: &str = r##"(function() {
          const CC = window.content_cosmetic;
          let stylesheet = '';
          const takeStyleFilter = filter => {
            if (filter.selector.length === 1 && filter.selector[0].type === 'css-selector' && filter.action && filter.action.type === 'style') {
              stylesheet += filter.selector[0].arg + '{' + filter.action.arg + '}\n';
              return false;
            }
            return $1;
          };
          CC.proceduralActionFilters = JSON.parse($2).filter(f => takeStyleFilter(f));
          CC.hasProceduralActions = CC.proceduralActionFilters.length > 0;
          return stylesheet;
        })();"##;

/// حدّ adblock بأسماء الأصل: `brave_shields::AdBlockEngineWrapper`
/// بالدالتين اللتين يستدعيهما هذا المكوّن فقط. لا تنفيذ هنا.
pub trait AdBlockEngineWrapper {
    fn hidden_class_id_selectors(
        &mut self,
        classes: &[String],
        ids: &[String],
        exceptions: &[String],
    ) -> DictValue;

    fn url_cosmetic_resources(&mut self, url: &str, aggressive_blocking: bool) -> DictValue;
}

/// مقابل `cosmetic_filters::CosmeticFiltersResources` (final
/// في الأصل، بلا نسخ). مسؤول عن التفاعل مع
/// `CosmeticFiltersJSHandler` في عملية الـrenderer (تعليق
/// الأصل).
pub struct CosmeticFiltersResources<E: AdBlockEngineWrapper> {
    engine_wrapper: E,
}

impl<E: AdBlockEngineWrapper> CosmeticFiltersResources<E> {
    pub fn new(engine_wrapper: E) -> Self {
        Self { engine_wrapper }
    }

    /// مقابل `HiddenClassIdSelectors`: يرد للـrenderer ردًا
    /// عن القواعد الواجب تطبيقها للمحددات المحددة.
    /// `input_dict` هي نتيجة `JSONReader::ReadDict` الحدّية
    /// (COSM-04): إن غابت فلا شيء للعمل عليه ويُرد قاموس
    /// فارغ كما في الأصل، دون استدعاء المحرك.
    pub fn hidden_class_id_selectors(
        &mut self,
        input_dict: Option<&DictValue>,
        exceptions: &[String],
    ) -> DictValue {
        let Some(input_dict) = input_dict else {
            // Nothing to work with (تعليق الأصل).
            return DictValue::default();
        };

        let mut classes = Vec::new();
        if let Some(classes_list) = input_dict.find_list("classes") {
            for class_item in &classes_list.0 {
                if !class_item.is_string() {
                    continue;
                }
                classes.push(class_item.get_string().to_string());
            }
        }
        let mut ids = Vec::new();
        if let Some(ids_list) = input_dict.find_list("ids") {
            for id_item in &ids_list.0 {
                if !id_item.is_string() {
                    continue;
                }
                ids.push(id_item.get_string().to_string());
            }
        }

        self.engine_wrapper
            .hidden_class_id_selectors(&classes, &ids, exceptions)
    }

    /// مقابل `UrlCosmeticResources`: يرسل للـrenderer ردًا
    /// يشمل هل تُطبق الفلترة التجميلية على عناصر الطرف
    /// الأول مع مجموعة أولية من القواعد والسكربتات للرابط
    /// المعطى. `procedural_filtering_feature_enabled` هي
    /// نتيجة `FeatureList::IsEnabled(
    /// kBraveAdblockProceduralFiltering)` الحدّية،
    /// و`escape_json_string` هي `base::EscapeJSONString(
    /// json, true, ...)` الحدّية (COSM-06).
    pub fn url_cosmetic_resources(
        &mut self,
        url: &str,
        aggressive_blocking: bool,
        procedural_filtering_feature_enabled: bool,
        escape_json_string: impl Fn(&str) -> String,
    ) -> Value {
        let mut resources = self
            .engine_wrapper
            .url_cosmetic_resources(url, aggressive_blocking);

        // نسخ القائمة قبل التعديل على القاموس؛ في الأصل
        // مؤشر إلى داخل resources ويُعدَّل بعد قراءته.
        let procedural_actions_list = resources
            .find_list(K_COSMETIC_RESOURCES_PROCEDURAL_ACTIONS)
            .cloned();
        if let Some(procedural_actions_list) = procedural_actions_list {
            if !procedural_actions_list.empty() {
                let procedural_filtering_feature_enabled = if procedural_filtering_feature_enabled {
                    "true"
                } else {
                    "false"
                };

                // كل عنصر مهيأ أصلًا كـJSON؛ تُجمع في قائمة
                // JSON واحدة بضم السلاسل لتجنب الهروب المزدوج
                // (تعليق الأصل). GetString بلا حارس is_string
                // كما في الأصل تمامًا (DCHECK داخلها فقط).
                let procedural_actions_strings: Vec<&str> = procedural_actions_list
                    .0
                    .iter()
                    .map(|action| action.get_string())
                    .collect();
                let procedural_actions_json = format!("[{}]", procedural_actions_strings.join(","));
                let escaped_procedural_actions = escape_json_string(&procedural_actions_json);
                let procedural_actions_script = replace_string_placeholders(
                    K_PROCEDURAL_ACTIONS_SCRIPT,
                    &[
                        procedural_filtering_feature_enabled,
                        &escaped_procedural_actions,
                    ],
                );
                resources.set(
                    "procedural_actions_script",
                    Value::String(procedural_actions_script),
                );
            }
        }
        resources.remove("procedural_actions");

        Value::Dict(resources)
    }
}

/// مقابل `base::ReplaceStringPlaceholders`: استبدال `$1`..
/// `$n` أحادي المرور بترتيب الوسائط، دون إعادة مسح النص
/// المستبدَل. حدّ Chromium صغير موثق ضمن COSM-06؛ سلوكه
/// هنا مقصور على ما يستعمله المكوّن (موضعان).
fn replace_string_placeholders(template: &str, args: &[&str]) -> String {
    let mut out = String::with_capacity(template.len());
    let mut chars = template.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        if c == '$' {
            if let Some(&(_, next)) = chars.peek() {
                if let Some(digit) = next.to_digit(10) {
                    let index = digit as usize;
                    if (1..=args.len()).contains(&index) {
                        chars.next();
                        out.push_str(args[index - 1]);
                        continue;
                    }
                }
            }
        }
        out.push_str(&template[i..i + c.len_utf8()]);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::value::ListValue;
    use std::cell::RefCell;
    use std::rc::Rc;

    type HiddenCall = (Vec<String>, Vec<String>, Vec<String>);

    #[derive(Default)]
    struct FakeEngine {
        hidden_calls: Rc<RefCell<Vec<HiddenCall>>>,
        url_calls: Rc<RefCell<Vec<(String, bool)>>>,
        url_result: DictValue,
    }

    impl AdBlockEngineWrapper for FakeEngine {
        fn hidden_class_id_selectors(
            &mut self,
            classes: &[String],
            ids: &[String],
            exceptions: &[String],
        ) -> DictValue {
            self.hidden_calls.borrow_mut().push((
                classes.to_vec(),
                ids.to_vec(),
                exceptions.to_vec(),
            ));
            DictValue(vec![(
                "hide_selectors".to_string(),
                Value::List(ListValue(vec![Value::String(".x".to_string())])),
            )])
        }

        fn url_cosmetic_resources(&mut self, url: &str, aggressive_blocking: bool) -> DictValue {
            self.url_calls
                .borrow_mut()
                .push((url.to_string(), aggressive_blocking));
            self.url_result.clone()
        }
    }

    fn resources_with(url_result: DictValue) -> (CosmeticFiltersResources<FakeEngine>, FakeEngine) {
        let engine = FakeEngine {
            url_result,
            ..Default::default()
        };
        let probe = FakeEngine {
            hidden_calls: engine.hidden_calls.clone(),
            url_calls: engine.url_calls.clone(),
            url_result: DictValue::default(),
        };
        (CosmeticFiltersResources::new(engine), probe)
    }

    #[test]
    fn hidden_selectors_no_input_dict_returns_empty_without_engine() {
        let (mut resources, probe) = resources_with(DictValue::default());
        let result = resources.hidden_class_id_selectors(None, &[".e".to_string()]);
        assert_eq!(result, DictValue::default());
        assert!(probe.hidden_calls.borrow().is_empty());
    }

    #[test]
    fn hidden_selectors_extracts_string_classes_and_ids_only() {
        let (mut resources, probe) = resources_with(DictValue::default());
        let input = DictValue(vec![
            (
                "classes".to_string(),
                Value::List(ListValue(vec![
                    Value::String("ad".to_string()),
                    Value::Int(3),
                    Value::String("banner".to_string()),
                ])),
            ),
            (
                "ids".to_string(),
                Value::List(ListValue(vec![
                    Value::Bool(true),
                    Value::String("top".to_string()),
                ])),
            ),
        ]);
        let result = resources.hidden_class_id_selectors(Some(&input), &[".e".to_string()]);
        assert!(result.find_list("hide_selectors").is_some());
        assert_eq!(
            *probe.hidden_calls.borrow(),
            vec![(
                vec!["ad".to_string(), "banner".to_string()],
                vec!["top".to_string()],
                vec![".e".to_string()],
            )]
        );
    }

    #[test]
    fn hidden_selectors_missing_lists_pass_empty() {
        let (mut resources, probe) = resources_with(DictValue::default());
        let input = DictValue(vec![(
            "classes".to_string(),
            Value::String("nope".to_string()),
        )]);
        resources.hidden_class_id_selectors(Some(&input), &[]);
        assert_eq!(
            *probe.hidden_calls.borrow(),
            vec![(Vec::new(), Vec::new(), Vec::new())]
        );
    }

    #[test]
    fn url_resources_without_procedural_actions_removes_key_only() {
        // قائمة فارغة: لا سكربت، ويُحذف المفتاح مع ذلك كما
        // في الأصل (Remove خارج شرط الفراغ).
        let url_result = DictValue(vec![
            ("generichide".to_string(), Value::Bool(false)),
            (
                "procedural_actions".to_string(),
                Value::List(ListValue::default()),
            ),
        ]);
        let (mut resources, probe) = resources_with(url_result);
        let result = resources.url_cosmetic_resources("https://example.com/", true, true, |s| {
            panic!("escape must not be called for empty list: {s}")
        });
        let dict = result.get_if_dict().expect("dict result");
        assert_eq!(dict.find_bool("generichide"), Some(false));
        assert!(dict.find("procedural_actions").is_none());
        assert!(dict.find("procedural_actions_script").is_none());
        assert_eq!(
            *probe.url_calls.borrow(),
            vec![("https://example.com/".to_string(), true)]
        );
    }

    #[test]
    fn url_resources_builds_procedural_script() {
        let url_result = DictValue(vec![(
            "procedural_actions".to_string(),
            Value::List(ListValue(vec![
                Value::String(r#"{"selector":[]}"#.to_string()),
                Value::String(r#"{"selector":[1]}"#.to_string()),
            ])),
        )]);
        let (mut resources, _probe) = resources_with(url_result);
        // هروب تجريبي يمثل حدّ EscapeJSONString: يلف بعلامتي
        // اقتباس كما يفعل put_in_quotes=true.
        let result = resources.url_cosmetic_resources("https://example.com/", false, true, |s| {
            format!("\"{}\"", s.replace('"', "\\\""))
        });
        let dict = result.get_if_dict().expect("dict result");
        assert!(dict.find("procedural_actions").is_none());
        let script = dict
            .find_string("procedural_actions_script")
            .expect("script set");
        assert!(script.starts_with("(function() {"));
        assert!(script.contains("return true;"));
        assert!(script.contains(
            r#"CC.proceduralActionFilters = JSON.parse("[{\"selector\":[]},{\"selector\":[1]}]").filter(f => takeStyleFilter(f));"#
        ));
        assert!(!script.contains("$1"));
        assert!(!script.contains("$2"));
    }

    #[test]
    fn url_resources_feature_disabled_substitutes_false() {
        let url_result = DictValue(vec![(
            "procedural_actions".to_string(),
            Value::List(ListValue(vec![Value::String("{}".to_string())])),
        )]);
        let (mut resources, _probe) = resources_with(url_result);
        let result = resources
            .url_cosmetic_resources("https://example.com/", false, false, |s| format!("\"{s}\""));
        let script = result
            .get_if_dict()
            .and_then(|d| d.find_string("procedural_actions_script"))
            .expect("script set");
        assert!(script.contains("return false;"));
    }

    #[test]
    fn procedural_template_keeps_original_shape() {
        assert!(K_PROCEDURAL_ACTIONS_SCRIPT.starts_with("(function() {"));
        assert!(K_PROCEDURAL_ACTIONS_SCRIPT.contains("return $1;"));
        assert!(K_PROCEDURAL_ACTIONS_SCRIPT.contains("JSON.parse($2)"));
        assert!(K_PROCEDURAL_ACTIONS_SCRIPT.ends_with("})();"));
    }
}
