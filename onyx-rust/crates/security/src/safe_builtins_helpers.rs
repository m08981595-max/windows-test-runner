// Copyright (c) 2022 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! ترجمة حرفية إلى Rust من
//! `components/safe_builtins/renderer/safe_builtins_helpers.h`
//! و`components/safe_builtins/renderer/safe_builtins_helpers.cc`
//! في brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1).
//! تعليق الترويسة: "Load script in a closure that will
//! use safe builtin types to prevent prototype pollution
//! attack. When a new type is added, we need to update
//! WrapSource and args for SafeCallFunction."
//!
//! ربط V8 وBlink (`WebLocalFrame` و`ScriptCompiler` و
//! `WebConsoleMessage`) حدّ بأسماء الأصل بلا تنفيذ
//! مخترع؛ النصوص والقرارات والترتيب هنا كما الأصل.
//! لا فروع `CHECK`/`NOTREACHED`/`DCHECK` في هذا الملف.
//! لا اختبار أصلي له في اللقطة.

/// يقابل طرف `WrapSource` الأيسر حرفيًا:
/// `"(function($, $Object, $Function, $Array) {"
/// "'use strict'; return "`.
pub const WRAP_SOURCE_LEFT: &str =
    "(function($, $Object, $Function, $Array) {'use strict'; return ";

/// يقابل طرف `WrapSource` الأيمن حرفيًا: `"\n;})"`.
pub const WRAP_SOURCE_RIGHT: &str = "\n;})";

/// يقابل `WrapSource(isolate, source)` في الأصل:
/// `Concat(left, Concat(source, right))`؛ تحويل V8 عند
/// الحد، والتركيب النصي هنا.
pub fn wrap_source(source: &str) -> String {
    format!("{WRAP_SOURCE_LEFT}{source}{WRAP_SOURCE_RIGHT}")
}

/// رسالة غياب رسالة الاستثناء في `CreateExceptionString`
/// حرفيًا.
pub const TRY_CATCH_HAS_NO_MESSAGE: &str = "try_catch has no message";
/// اسم المورد الافتراضي في `CreateExceptionString` حرفيًا.
pub const UNKNOWN_RESOURCE: &str = "<unknown resource>";
/// رسالة الخطأ الافتراضية في `CreateExceptionString`
/// حرفيًا.
pub const NO_ERROR_MESSAGE: &str = "<no error message>";

/// يقابل `CreateExceptionString(context, try_catch)` في
/// الأصل بقراراته: لا رسالة فالنص الثابت، واسم المورد
/// الفارغ (`ResourceName().IsEmpty()`) فالافتراضي،
/// ونص الرسالة الفارغ (`Get().IsEmpty()`) فالافتراضي،
/// ورقم السطر الغائب (`GetLineNumber` بلا قيمة) فصفر،
/// والصيغة `absl::StrFormat("%s:%d: %s", ...)` حرفيًا.
/// استخراج القيم من V8 عند الحد.
pub fn create_exception_string(
    has_message: bool,
    resource_name: Option<&str>,
    error_message: Option<&str>,
    line_number: Option<i32>,
) -> String {
    if !has_message {
        return TRY_CATCH_HAS_NO_MESSAGE.to_string();
    }
    let resource_name = resource_name.unwrap_or(UNKNOWN_RESOURCE);
    let error_message = error_message.unwrap_or(NO_ERROR_MESSAGE);
    let line_number = line_number.unwrap_or(0);
    format!("{resource_name}:{line_number}: {error_message}")
}

/// قرار `RunScript` كما فروع الأصل: فشل التجميع أو فشل
/// التشغيل يسجّل رسالة الاستثناء خطأً في وحدة تحكم
/// الويب ويعيد `undefined`، والنجاح يعيد النتيجة.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunScriptDecision {
    /// فشل `ScriptCompiler::Compile` في `ToLocal(&script)`.
    CompileFailedLogAndUndefined,
    /// فشل `script->Run(context)` في `ToLocal(&result)`.
    RunFailedLogAndUndefined,
    /// نجاح التشغيل وإعادة النتيجة.
    ReturnResult,
}

/// يقابل فروع `RunScript(context, code)` في الأصل
/// بترتيبها؛ التجميع والتشغيل والتسجيل عند حد V8/Blink
/// مع `kNoCompileOptions` و
/// `kNoCacheBecauseInlineScript` و`kDoNotRunMicrotasks`
/// و`SetCaptureMessage(true)` كما الأصل.
pub fn run_script_decision(compiled: bool, ran: bool) -> RunScriptDecision {
    if !compiled {
        RunScriptDecision::CompileFailedLogAndUndefined
    } else if !ran {
        RunScriptDecision::RunFailedLogAndUndefined
    } else {
        RunScriptDecision::ReturnResult
    }
}

/// قرار `SafeCallFunction` كما فرع الأصل: إطار ويب
/// موجود فتنفيذ `ExecuteMethodAndReturnValue(function,
/// global, argc, argv)`، وغيابه فـ`MaybeLocal` فارغ.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SafeCallDecision {
    /// `web_frame` موجود.
    ExecuteMethodAndReturnValue,
    /// `web_frame` فارغ: `v8::MaybeLocal<v8::Value>()`.
    EmptyMaybeLocal,
}

/// يقابل فرع `SafeCallFunction` في الأصل.
pub fn safe_call_decision(has_web_frame: bool) -> SafeCallDecision {
    if has_web_frame {
        SafeCallDecision::ExecuteMethodAndReturnValue
    } else {
        SafeCallDecision::EmptyMaybeLocal
    }
}

/// رسالة وحدة التحكم عند مصدر فاسد في
/// `LoadScriptWithSafeBuiltins` حرفيًا: `"Bad source"`.
pub const BAD_SOURCE_MESSAGE: &str = "Bad source";

/// ترتيب وسائط الاستدعاء الآمن في
/// `LoadScriptWithSafeBuiltins` كما الأصل؛ تعليقه:
/// "These must match the argument order in WrapSource."
/// القيم: `GetFunctionOverride()` ثم `GetObjekt()` ثم
/// `GetFunction()` ثم `GetArray()`، تقابل `$` و
/// `$Object` و`$Function` و`$Array`.
pub const SAFE_CALL_ARG_ORDER: [&str; 4] = ["$", "Object", "Function", "Array"];

/// قرار `LoadScriptWithSafeBuiltins` بعد تشغيل المصدر
/// المغلّف كما فرع الأصل.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoadScriptDecision {
    /// الناتج فارغ أو `undefined`: رسالة `"Bad source"`
    /// خطأً في وحدة التحكم وإعادة `MaybeLocal` فارغ.
    BadSource,
    /// الناتج دالة: استدعاؤها آمنًا بالوسائط الأربعة
    /// بترتيب [`SAFE_CALL_ARG_ORDER`].
    SafeCall,
}

/// يقابل فرع `func_as_value.IsEmpty() ||
/// func_as_value->IsUndefined()` في الأصل.
pub fn load_script_decision(func_is_empty: bool, func_is_undefined: bool) -> LoadScriptDecision {
    if func_is_empty || func_is_undefined {
        LoadScriptDecision::BadSource
    } else {
        LoadScriptDecision::SafeCall
    }
}

/// حد `LoadScriptWithSafeBuiltins(web_frame, script)` عند
/// Blink/V8 بقدر أفعاله؛ التنفيذ الحقيقي عند الربط.
pub trait LoadScriptBoundary {
    /// يقابل `web_frame->MainWorldScriptContext()` ثم
    /// `WrapSource` و`RunScript`؛ يعيد
    /// `(IsEmpty, IsUndefined)` لناتج التشغيل.
    fn run_wrapped_source(&self, wrapped_source: &str) -> (bool, bool);
    /// يقابل `web_frame->AddMessageToConsole` بخطأ
    /// `ConsoleMessageLevel::kError` ونصه.
    fn add_console_error(&self, message: &str);
    /// يقابل بناء `SafeBuiltins` والوسائط الأربعة ثم
    /// `SafeCallFunction(web_frame, context, func,
    /// std::size(args), args)`؛ `argc` عدد الوسائط.
    fn safe_call(&self, arg_order: [&str; 4], argc: usize);
}

/// يقابل `LoadScriptWithSafeBuiltins` في الأصل بترتيبه:
/// تغليف المصدر، تشغيله، فحص الناتج، ثم الاستدعاء
/// الآمن أو رسالة المصدر الفاسد. تعليق الأصل عند
/// التغليف: "Wrapping script in function(...) {...}".
pub fn load_script_with_safe_builtins(boundary: &dyn LoadScriptBoundary, script: &str) {
    let wrapped_source = wrap_source(script);
    let (func_is_empty, func_is_undefined) = boundary.run_wrapped_source(&wrapped_source);
    match load_script_decision(func_is_empty, func_is_undefined) {
        LoadScriptDecision::BadSource => boundary.add_console_error(BAD_SOURCE_MESSAGE),
        LoadScriptDecision::SafeCall => {
            boundary.safe_call(SAFE_CALL_ARG_ORDER, SAFE_CALL_ARG_ORDER.len())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    #[test]
    fn wrap_source_matches_original() {
        assert_eq!(
            WRAP_SOURCE_LEFT,
            "(function($, $Object, $Function, $Array) {'use strict'; return "
        );
        assert_eq!(WRAP_SOURCE_RIGHT, "\n;})");
        assert_eq!(
            wrap_source("1 + 2"),
            "(function($, $Object, $Function, $Array) {'use strict'; return 1 + 2\n;})"
        );
    }

    #[test]
    fn create_exception_string_all_defaults() {
        assert_eq!(
            create_exception_string(false, Some("a.js"), Some("boom"), Some(3)),
            "try_catch has no message"
        );
        assert_eq!(
            create_exception_string(true, None, None, None),
            "<unknown resource>:0: <no error message>"
        );
        assert_eq!(
            create_exception_string(true, Some("a.js"), Some("boom"), Some(42)),
            "a.js:42: boom"
        );
        assert_eq!(
            create_exception_string(true, Some("a.js"), None, Some(1)),
            "a.js:1: <no error message>"
        );
    }

    #[test]
    fn decisions_match_original_branches() {
        assert_eq!(
            run_script_decision(false, false),
            RunScriptDecision::CompileFailedLogAndUndefined
        );
        assert_eq!(
            run_script_decision(true, false),
            RunScriptDecision::RunFailedLogAndUndefined
        );
        assert_eq!(
            run_script_decision(true, true),
            RunScriptDecision::ReturnResult
        );
        assert_eq!(
            safe_call_decision(true),
            SafeCallDecision::ExecuteMethodAndReturnValue
        );
        assert_eq!(safe_call_decision(false), SafeCallDecision::EmptyMaybeLocal);
        assert_eq!(
            load_script_decision(true, false),
            LoadScriptDecision::BadSource
        );
        assert_eq!(
            load_script_decision(false, true),
            LoadScriptDecision::BadSource
        );
        assert_eq!(
            load_script_decision(false, false),
            LoadScriptDecision::SafeCall
        );
        assert_eq!(BAD_SOURCE_MESSAGE, "Bad source");
        assert_eq!(SAFE_CALL_ARG_ORDER, ["$", "Object", "Function", "Array"]);
    }

    #[derive(Default)]
    struct FakeBoundary {
        outcome: (bool, bool),
        wrapped: RefCell<Vec<String>>,
        errors: RefCell<Vec<String>>,
        calls: RefCell<Vec<([&'static str; 4], usize)>>,
    }
    impl LoadScriptBoundary for FakeBoundary {
        fn run_wrapped_source(&self, wrapped_source: &str) -> (bool, bool) {
            self.wrapped.borrow_mut().push(wrapped_source.to_string());
            self.outcome
        }
        fn add_console_error(&self, message: &str) {
            self.errors.borrow_mut().push(message.to_string());
        }
        fn safe_call(&self, arg_order: [&str; 4], argc: usize) {
            // الترتيب ثابت عمره ساكن في الاختبار.
            let order = [
                SAFE_CALL_ARG_ORDER[0],
                SAFE_CALL_ARG_ORDER[1],
                SAFE_CALL_ARG_ORDER[2],
                SAFE_CALL_ARG_ORDER[3],
            ];
            assert_eq!(arg_order, order);
            self.calls.borrow_mut().push((order, argc));
        }
    }

    #[test]
    fn load_script_flow_bad_and_good_source() {
        let bad = FakeBoundary {
            outcome: (false, true),
            ..Default::default()
        };
        load_script_with_safe_builtins(&bad, "x");
        assert_eq!(bad.wrapped.borrow().len(), 1);
        assert_eq!(*bad.errors.borrow(), vec!["Bad source".to_string()]);
        assert!(bad.calls.borrow().is_empty());

        let good = FakeBoundary {
            outcome: (false, false),
            ..Default::default()
        };
        load_script_with_safe_builtins(&good, "y");
        assert!(good.errors.borrow().is_empty());
        assert_eq!(
            *good.calls.borrow(),
            vec![(["$", "Object", "Function", "Array"], 4)]
        );
    }
}
