// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! ترجمة حرفية من
//! `components/cosmetic_filters/common/scriptlet_constants.{h,cc}`
//! (brave-core commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b`، 1.104.1):
//! قالب `kScriptletGlobalsScript` بنصه حرفيًا (بما فيه سطر
//! البداية الفارغ) ودالة `GetScriptletGlobalsScript` بفرعيها
//! وترتيب وسيطي `absl::StrFormat` كما في الأصل: موضع
//! `canDebug` أولًا ثم `deAmpEnabled`. لا ملفات/أهداف اختبار
//! داخل المكوّن نفسه في اللقطة؛ اختبار iOS غير المباشر
//! `scriptlets_javascript_feature_unittest.mm:129` يمر بهذه
//! الدالة بفرعي deAmp و`can_debug=false`. الحالات الأربع
//! أدناه مشتقة من فروع الأصل نفسها وموثقة كذلك.

/// قالب الأصل `kScriptletGlobalsScript` حرفيًا، بموضعي `%s`:
/// الأول لوسائط منشئ `Map` والثاني لقيمة `deAmpEnabled`.
pub const K_SCRIPTLET_GLOBALS_SCRIPT: &str = r##"
  const scriptletGlobals = (() => {
    const forwardedMapMethods = ["has", "get", "set"];
    const handler = {
      get(target, prop) {
        if (forwardedMapMethods.includes(prop)) {
          return Map.prototype[prop].bind(target)
        }
        return target.get(prop);
      },
      set(target, prop, value) {
        if (!forwardedMapMethods.includes(prop)) {
          target.set(prop, value);
        }
      }
    };
    return new Proxy(new Map(%s), handler);
  })();
  let deAmpEnabled = %s;
"##;

/// مقابل `cosmetic_filters::GetScriptletGlobalsScript`:
/// يبني كتلة الـglobals التي تُسبق بها الـscriptlets المحقونة
/// على كل المنصات. `is_de_amp_enabled` يبدّل de-amping،
/// و`can_debug` يفعّل تسجيل تصحيح scriptlets عند uBlock
/// Origin ولا يُضبط إلا على غير iOS (تعليق الأصل).
pub fn get_scriptlet_globals_script(is_de_amp_enabled: bool, can_debug: bool) -> String {
    // ترتيب الأصل: can_debug أولًا ثم is_de_amp_enabled.
    let map_args = if can_debug {
        r#"[["canDebug", true]]"#
    } else {
        ""
    };
    let de_amp = if is_de_amp_enabled { "true" } else { "false" };
    // مقابل absl::StrFormat بموضعين متتابعين: استبدال أحادي
    // المرور لا يعيد مسح النص المستبدَل. وجود الموضعين ثابت
    // وقت ترجمة في الأصل (فحص صيغة StrFormat) والقالب ثابت
    // هنا وعدد الوسائط ثابت، فلا `expect` منهِ إنتاجيًا
    // (مراجعة 8، مصنف ج في جرد الإيقاف): غياب موضع — غير
    // قابل للبلوغ عبر الواجهة العامة — يبقي بقية القالب
    // كما هي بدل إيقاف لا مقابل له في الأصل.
    let mut out = String::with_capacity(K_SCRIPTLET_GLOBALS_SCRIPT.len() + 32);
    let mut rest = K_SCRIPTLET_GLOBALS_SCRIPT;
    for arg in [map_args, de_amp] {
        let Some(pos) = rest.find("%s") else {
            break;
        };
        out.push_str(&rest[..pos]);
        out.push_str(arg);
        rest = &rest[pos + 2..];
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn template_keeps_original_shape() {
        assert!(K_SCRIPTLET_GLOBALS_SCRIPT.starts_with("\n  const scriptletGlobals"));
        assert!(K_SCRIPTLET_GLOBALS_SCRIPT.contains("new Map(%s)"));
        assert!(K_SCRIPTLET_GLOBALS_SCRIPT.ends_with("let deAmpEnabled = %s;\n"));
        assert_eq!(K_SCRIPTLET_GLOBALS_SCRIPT.matches("%s").count(), 2);
    }

    #[test]
    fn both_flags_off() {
        let script = get_scriptlet_globals_script(false, false);
        assert!(script.contains("return new Proxy(new Map(), handler);"));
        assert!(script.ends_with("let deAmpEnabled = false;\n"));
        assert!(!script.contains("canDebug"));
        assert!(!script.contains("%s"));
    }

    #[test]
    fn de_amp_on_debug_off() {
        let script = get_scriptlet_globals_script(true, false);
        assert!(script.contains("new Map()"));
        assert!(script.ends_with("let deAmpEnabled = true;\n"));
    }

    #[test]
    fn de_amp_off_debug_on() {
        let script = get_scriptlet_globals_script(false, true);
        assert!(script.contains(r#"new Map([["canDebug", true]])"#));
        assert!(script.ends_with("let deAmpEnabled = false;\n"));
    }

    #[test]
    fn both_flags_on_exact() {
        // النص الكامل المتوقع من قالب الأصل بعد الاستبدالين.
        let expected = concat!(
            "\n  const scriptletGlobals = (() => {\n",
            "    const forwardedMapMethods = [\"has\", \"get\", \"set\"];\n",
            "    const handler = {\n",
            "      get(target, prop) {\n",
            "        if (forwardedMapMethods.includes(prop)) {\n",
            "          return Map.prototype[prop].bind(target)\n",
            "        }\n",
            "        return target.get(prop);\n",
            "      },\n",
            "      set(target, prop, value) {\n",
            "        if (!forwardedMapMethods.includes(prop)) {\n",
            "          target.set(prop, value);\n",
            "        }\n",
            "      }\n",
            "    };\n",
            "    return new Proxy(new Map([[\"canDebug\", true]]), handler);\n",
            "  })();\n",
            "  let deAmpEnabled = true;\n",
        );
        assert_eq!(get_scriptlet_globals_script(true, true), expected);
    }
}
