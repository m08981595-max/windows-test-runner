// Copyright (c) 2022 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! ترجمة حرفية إلى Rust من
//! `components/safe_builtins/renderer/safe_builtins.h` و
//! `components/safe_builtins/renderer/safe_builtins.cc`
//! في brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1).
//! تعليق الترويسة: "This is originated from
//! extensions::SafeBuiltins / see
//! //extensions/renderer/safe_builtins.h for details" و
//! "We only need safe Object for scripts in
//! //brave/components/brave_wallt/resources for now."
//! (إملاء `brave_wallt` كما الأصل).
//!
//! نص سكريبت الإعداد `kScript` حرفي مولّد آليًا من
//! سلسلة C++ ومتحقق منه، وقوائم خصائصه مفككة بترتيبها.
//! ربط V8 نفسه (`v8::Context` و`Private::ForApi` و
//! `Function::Call` ونحوها) حدّ بأسماء الأصل بلا تنفيذ
//! مخترع؛ القرارات والفروع والثوابت هنا.
//!
//! بند 19: فروع `CHECK` في `SaveImpl` و`Load` و`Apply`
//! و`Save` إيقاف فوري كما الأصل — استحالتها أن مستدعيها
//! الداخليين (`saveBuiltin` في سكريبت الإعداد و
//! `makeCallable`) يمررون دائمًا القيم المضمونة الشكل،
//! فالوصول لها كسر لثابت داخلي لا خطأ تشغيل عادي —
//! ومختبرة `should_panic`. `DCHECK(strlen <= kMaxLength)`
//! يقابله `debug_assert!`. و`DUMP_WILL_BE_NOTREACHED`
//! في `EnsureSetUp`: إيقاف في debug وتسجيل وعودة في
//! release كما دلالته في Chromium، فيقابله
//! `debug_assert!` ثم العودة، بلا توسعة. لا اختبار
//! أصلي لهذين الملفين في اللقطة.

/// هدف `source_set("renderer")` في
/// `components/safe_builtins/renderer/BUILD.gn`
/// بمصادره وتبعياته كما الأصل (مراجعة 7)؛ لا ترويسة
/// حقوق في ملف البناء الأصلي نفسه.
pub const RENDERER_TARGET: &str = "renderer";
/// `sources` الهدف بترتيبها.
pub const RENDERER_SOURCES: [&str; 4] = [
    "safe_builtins.cc",
    "safe_builtins.h",
    "safe_builtins_helpers.cc",
    "safe_builtins_helpers.h",
];
/// `deps` الهدف بترتيبها.
pub const RENDERER_DEPS: [&str; 4] = [
    "//base",
    "//gin",
    "//third_party/blink/public:blink",
    "//v8",
];
/// `include_rules` في `DEPS` بترتيبها.
pub const DEPS_INCLUDE_RULES: [&str; 3] = ["+gin", "+third_party/blink/public", "+v8/include"];

/// يقابل `kClassName` في الأصل.
pub const K_CLASS_NAME: &str = "brave::SafeBuiltins";

/// يقابل `kScript` في الأصل حرفيًا؛ تعليقه: "see
/// //extensions/renderer/safe_builtins.cc for the JS-side
/// algorithm this mirrors. |Apply| and |Save| are passed
/// in as ordinary function arguments and this is compiled
/// and run directly, once per context, by EnsureSetUp()
/// below."
pub const K_SCRIPT: &str = r#"(function(Apply, Save) {
'use strict';

// Used in the callback implementation, could potentially be clobbered.
function makeCallable(obj, target, isStatic, propertyNames) {
  propertyNames.forEach(function(propertyName) {
    var property = obj[propertyName];
    target[propertyName] = function() {
      var recv = obj;
      var firstArgIndex = 0;
      if (!isStatic) {
        if (arguments.length == 0)
          throw 'There must be at least one argument, the receiver';
        recv = arguments[0];
        firstArgIndex = 1;
      }
      return Apply(
          property, recv, arguments, firstArgIndex, arguments.length);
    };
  });
}

function saveBuiltin(builtin, protoPropertyNames, staticPropertyNames) {
  var safe = function() {
    throw 'Safe objects cannot be called nor constructed. ' +
          'Use $Foo.self() or new $Foo.self() instead.';
  };
  safe.self = builtin;
  makeCallable(builtin.prototype, safe, false, protoPropertyNames);
  if (staticPropertyNames)
    makeCallable(builtin, safe, true, staticPropertyNames);
  Save(builtin.name, safe);
}

// Save only what is needed by wallet scripts.
saveBuiltin(Object,
            ['hasOwnProperty'],
            ['create', 'defineProperty', 'freeze',
             'getOwnPropertyDescriptor', 'getPrototypeOf', 'keys',
             'assign', 'setPrototypeOf', 'defineProperties',
             'entries']);
saveBuiltin(Function,
            ['apply', 'bind', 'call']);
saveBuiltin(Array,
            ['concat', 'forEach', 'indexOf', 'join', 'push', 'slice',
             'splice', 'map', 'filter', 'shift', 'unshift', 'pop',
             'reverse'],
            ['from', 'isArray', 'of']);
Save('$', function (value) { return value; })

})"#;

/// خصائص `Object.prototype` في `saveBuiltin(Object, ...)`
/// بترتيب السكريبت.
pub const OBJECT_PROTO_PROPERTY_NAMES: [&str; 1] = ["hasOwnProperty"];
/// خصائص `Object` الثابتة في السكريبت بترتيبها.
pub const OBJECT_STATIC_PROPERTY_NAMES: [&str; 10] = [
    "create",
    "defineProperty",
    "freeze",
    "getOwnPropertyDescriptor",
    "getPrototypeOf",
    "keys",
    "assign",
    "setPrototypeOf",
    "defineProperties",
    "entries",
];
/// خصائص `Function.prototype` في السكريبت بترتيبها؛ لا
/// خصائص ثابتة لـ`Function` في الأصل.
pub const FUNCTION_PROTO_PROPERTY_NAMES: [&str; 3] = ["apply", "bind", "call"];
/// خصائص `Array.prototype` في السكريبت بترتيبها.
pub const ARRAY_PROTO_PROPERTY_NAMES: [&str; 13] = [
    "concat", "forEach", "indexOf", "join", "push", "slice", "splice", "map", "filter", "shift",
    "unshift", "pop", "reverse",
];
/// خصائص `Array` الثابتة في السكريبت بترتيبها.
pub const ARRAY_STATIC_PROPERTY_NAMES: [&str; 3] = ["from", "isArray", "of"];

/// ترتيب استدعاءات `Save` في سكريبت الإعداد: `Object`
/// ثم `Function` ثم `Array` ثم `'$'` أخيرًا؛ تعليق
/// `HasBeenSetUp`: "The setup script always Save()s '$'
/// last, so its presence indicates setup has already run
/// for |context|."
pub const SAVE_ORDER: [&str; 4] = ["Object", "Function", "Array", "$"];

/// يقابل `MakeKey(name, isolate)`: مفتاح
/// `v8::Private::ForApi` اسمه `absl::StrFormat("%s::%s",
/// kClassName, name)`؛ إنشاء المفتاح نفسه عند حد V8.
pub fn make_key(name: &str) -> String {
    format!("{K_CLASS_NAME}::{name}")
}

/// يقابل `IsTrue(maybe)` في الأصل: "Returns true if
/// |maybe| is both a value, and that value is true."
pub fn is_true(maybe: Option<bool>) -> bool {
    matches!(maybe, Some(true))
}

/// يقابل `DCHECK(strlen(str) <= v8::String::kMaxLength)`
/// في `ToV8StringUnsafe`؛ تعليقه: "This crashes when
/// strlen(str) > v8::String::kMaxLength." قيمة
/// `kMaxLength` عند V8 وليست في اللقطة فتمرَّر من الحد،
/// والفحص `debug_assert!` كما بند 19.
pub fn check_to_v8_string_length(len: usize, k_max_length: usize) {
    debug_assert!(len <= k_max_length);
}

/// يقابل `CHECK(!value.IsEmpty() && value->IsObject())
/// << std::string(name)` في `SaveImpl`: إيقاف فوري
/// بالاسم كما الأصل (بند 19؛ المستدعي الوحيد سكريبت
/// الإعداد بقيم مضمونة).
pub fn check_save_impl(name: &str, value_is_empty: bool, value_is_object: bool) {
    assert!(!value_is_empty && value_is_object, "{name}");
}

/// يقابل `CHECK(value->IsObject()) << std::string(name)`
/// في `Load`: إيقاف فوري بالاسم كما الأصل (بند 19؛
/// القيمة من `SaveImpl` المضمونة أو غائبة فتنهار قبلها
/// في `ToLocalChecked` عند حد V8).
pub fn check_load(name: &str, value_is_object: bool) {
    assert!(value_is_object, "{name}");
}

/// شكل وسائط `Apply` بقدر ما يفحصه `CHECK` الأصل.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ApplyInfo {
    /// `info.Length()`.
    pub length: i32,
    /// `info[0]->IsFunction()` (function).
    pub first_is_function: bool,
    /// `info[2]->IsObject()` (args)؛ `info[1]` قد يكون
    /// كائنًا أو نصًا بتعليق الأصل فلا يُفحص هنا.
    pub third_is_object: bool,
    /// `info[3]->IsInt32()` (first_arg_index).
    pub fourth_is_int32: bool,
    /// `info[4]->IsInt32()` (args_length).
    pub fifth_is_int32: bool,
}

/// يقابل `CHECK(info.Length() == 5 && ...)` في `Apply`:
/// إيقاف فوري كما الأصل (بند 19؛ المستدعي الوحيد
/// `makeCallable` في سكريبت الإعداد بخمسة وسائط مضمونة).
pub fn check_apply(info: ApplyInfo) {
    assert!(
        info.length == 5
            && info.first_is_function
            && info.third_is_object
            && info.fourth_is_int32
            && info.fifth_is_int32
    );
}

/// يقابل `CHECK(IsTrue(args->Has(context, i +
/// first_arg_index)))` في حلقة `Apply`: إيقاف فوري كما
/// الأصل (بند 19؛ `arguments` كائن وسائط حقيقي فكل
/// فهرس دون طوله موجود).
pub fn check_apply_has_property(has: Option<bool>) {
    assert!(is_true(has));
}

/// يقابل `CHECK(info.Length() == 2 && info[0]->IsString()
/// && info[1]->IsObject())` في `Save`: إيقاف فوري كما
/// الأصل (بند 19؛ المستدعي سكريبت الإعداد فقط).
pub fn check_save(length: i32, first_is_string: bool, second_is_object: bool) {
    assert!(length == 2 && first_is_string && second_is_object);
}

/// قرار مستقبِل `Apply` كما فروع الأصل: كائن كما هو،
/// أو نص يغلَّف `v8::StringObject::New`، أو غيرهما
/// `TypeError` بنص الأصل الحرفي.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApplyReceiver {
    /// `info[1]->IsObject()`.
    Object,
    /// `info[1]->IsString()`.
    StringObject,
    /// غيرهما: رمي `TypeError` عند حد V8.
    TypeError,
}

/// نص `TypeError` في `Apply` حرفيًا.
pub const APPLY_RECEIVER_TYPE_ERROR: &str =
    "The first argument is the receiver and must be an object";

/// يقابل فرع المستقبِل في `Apply` بترتيبه.
pub fn apply_receiver(is_object: bool, is_string: bool) -> ApplyReceiver {
    if is_object {
        ApplyReceiver::Object
    } else if is_string {
        ApplyReceiver::StringObject
    } else {
        ApplyReceiver::TypeError
    }
}

/// يقابل `int argc = args_length - first_arg_index` في
/// `Apply` كما هو بلا حماية إضافية؛ الالتفاف عند
/// التجاوز بدل إيقاف debug لا يقابله فرع في الأصل
/// (تجاوز C++ سلوك غير معرّف، والمستدعي مضمون الشكل).
pub fn apply_argc(args_length: i32, first_arg_index: i32) -> i32 {
    args_length.wrapping_sub(first_arg_index)
}

/// يقابل `HasBeenSetUp(context)`: نتيجة
/// `GetPrivate(...).ToLocal(&value) && !value->IsUndefined()`
/// لمفتاح `"$"`؛ `None` يقابل فشل `ToLocal`، و`Some`
/// يحمل `IsUndefined()`.
pub fn has_been_set_up(get_private_is_undefined: Option<bool>) -> bool {
    matches!(get_private_is_undefined, Some(false))
}

/// حد `EnsureSetUp` عند V8 بقدر أفعاله في الأصل؛
/// التنفيذ الحقيقي (تجميع `kScript` وتشغيله واستدعاء
/// الناتج بـ`Apply` و`Save`) عند الربط.
pub trait EnsureSetUpBoundary {
    /// يقابل `HasBeenSetUp(context)`.
    fn has_been_set_up(&self) -> bool;
    /// يقابل تجميع `kScript` بـ`ScriptCompiler::Compile`؛
    /// `false` يقابل فشل `ToLocal(&script)`.
    fn compile_setup_script(&self) -> bool;
    /// يقابل تشغيل السكريبت وفحص `IsFunction()`؛ `None`
    /// يقابل فشل `ToLocal(&func_as_value)`، و`Some` يحمل
    /// نتيجة `IsFunction()`.
    fn run_setup_script(&self) -> Option<bool>;
    /// يقابل إنشاء `apply_fn`/`save_fn` واستدعاء الناتج
    /// بـ`args = {apply_fn, save_fn}` على `context->Global()`
    /// مع `kDoNotRunMicrotasks`؛ نتيجته مهملة في الأصل
    /// (`std::ignore`).
    fn call_setup_function(&self);
}

/// يقابل `EnsureSetUp(context)` في الأصل بفروعه وترتيبه؛
/// تعليقه: "Compiles and runs |kScript| directly in
/// |context|, the first time a SafeBuiltins is created
/// for it, so that Load() below has something to find."
/// فرعا `DUMP_WILL_BE_NOTREACHED` بـ`debug_assert!` ثم
/// عودة كما دلالتهما (بند 19).
pub fn ensure_set_up(boundary: &dyn EnsureSetUpBoundary) {
    if boundary.has_been_set_up() {
        return;
    }

    if !boundary.compile_setup_script() {
        debug_assert!(false, "Failed to compile safe_builtins script");
        return;
    }

    match boundary.run_setup_script() {
        Some(true) => {}
        _ => {
            debug_assert!(false, "safe_builtins script did not return a function");
            return;
        }
    }

    boundary.call_setup_function();
}

/// حد سياق V8 بقدر ما يستعمله `SafeBuiltins`: تحميل
/// قيمة خاصة بالاسم (`Load(name, context_)`)؛ النوع
/// المعاد عند الربط هو `v8::Local<v8::Object>`.
pub trait SafeBuiltinsContext {
    /// نوع الكائن الآمن المعاد.
    type Object;
    /// يقابل `Load(name, context_)`.
    fn load(&self, name: &str) -> Self::Object;
}

/// يقابل `brave::SafeBuiltins` في الأصل: `STACK_ALLOCATED`
/// ومنشئه يستدعي `EnsureSetUp(context_)`، ونسخه محذوف
/// في الأصل (`= delete`) فلا `Clone` هنا، ومدمّره فارغ.
/// تعليق `GetFunctionOverride`: "This is only used as
/// compatibility of iOS overwrite." وتعليق `GetObjekt`:
/// "see //extensions/renderer/safe_builtins.h for reason
/// of the naming."
pub struct SafeBuiltins<C: SafeBuiltinsContext> {
    context: C,
}

impl<C: SafeBuiltinsContext> SafeBuiltins<C> {
    /// يقابل المنشئ `explicit SafeBuiltins(context)`:
    /// حفظ السياق ثم `EnsureSetUp` عند الحد.
    pub fn new(context: C, ensure: &dyn EnsureSetUpBoundary) -> Self {
        ensure_set_up(ensure);
        Self { context }
    }

    /// يقابل `GetObjekt()`: `Load("Object", context_)`.
    pub fn get_objekt(&self) -> C::Object {
        self.context.load("Object")
    }

    /// يقابل `GetFunction()`: `Load("Function", context_)`.
    pub fn get_function(&self) -> C::Object {
        self.context.load("Function")
    }

    /// يقابل `GetFunctionOverride()`: `Load("$", context_)`.
    pub fn get_function_override(&self) -> C::Object {
        self.context.load("$")
    }

    /// يقابل `GetArray()`: `Load("Array", context_)`.
    pub fn get_array(&self) -> C::Object {
        self.context.load("Array")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    #[test]
    fn script_and_property_lists_match_original() {
        assert_eq!(K_CLASS_NAME, "brave::SafeBuiltins");
        assert_eq!(RENDERER_TARGET, "renderer");
        assert_eq!(RENDERER_SOURCES.len(), 4);
        assert_eq!(
            RENDERER_DEPS,
            [
                "//base",
                "//gin",
                "//third_party/blink/public:blink",
                "//v8"
            ]
        );
        assert_eq!(
            DEPS_INCLUDE_RULES,
            ["+gin", "+third_party/blink/public", "+v8/include"]
        );
        assert!(K_SCRIPT.starts_with("(function(Apply, Save) {\n'use strict';\n"));
        assert!(K_SCRIPT.ends_with("Save('$', function (value) { return value; })\n\n})"));
        for expected in [
            "function makeCallable(obj, target, isStatic, propertyNames)",
            "throw 'There must be at least one argument, the receiver';",
            "throw 'Safe objects cannot be called nor constructed. ' +",
            "'Use $Foo.self() or new $Foo.self() instead.';",
            "// Save only what is needed by wallet scripts.",
            "saveBuiltin(Object,",
            "saveBuiltin(Function,",
            "saveBuiltin(Array,",
        ] {
            assert!(K_SCRIPT.contains(expected), "missing: {expected}");
        }
        // كل خاصية مفككة موجودة في السكريبت الحرفي بنفس
        // ترتيب ظهورها فيه.
        let mut last = 0;
        for name in OBJECT_PROTO_PROPERTY_NAMES
            .iter()
            .chain(OBJECT_STATIC_PROPERTY_NAMES.iter())
            .chain(FUNCTION_PROTO_PROPERTY_NAMES.iter())
            .chain(ARRAY_PROTO_PROPERTY_NAMES.iter())
            .chain(ARRAY_STATIC_PROPERTY_NAMES.iter())
        {
            let needle = format!("'{name}'");
            let at = K_SCRIPT[last..]
                .find(&needle)
                .unwrap_or_else(|| panic!("missing or out of order: {name}"))
                + last;
            last = at + needle.len();
        }
        assert_eq!(SAVE_ORDER, ["Object", "Function", "Array", "$"]);
        assert_eq!(make_key("$"), "brave::SafeBuiltins::$");
        assert_eq!(make_key("Object"), "brave::SafeBuiltins::Object");
    }

    #[test]
    fn is_true_and_receiver_and_argc() {
        assert!(is_true(Some(true)));
        assert!(!is_true(Some(false)));
        assert!(!is_true(None));
        assert_eq!(apply_receiver(true, true), ApplyReceiver::Object);
        assert_eq!(apply_receiver(false, true), ApplyReceiver::StringObject);
        assert_eq!(apply_receiver(false, false), ApplyReceiver::TypeError);
        assert_eq!(
            APPLY_RECEIVER_TYPE_ERROR,
            "The first argument is the receiver and must be an object"
        );
        assert_eq!(apply_argc(5, 1), 4);
        assert_eq!(apply_argc(0, 0), 0);
        assert_eq!(apply_argc(-1, 1), -2);
        assert!(has_been_set_up(Some(false)));
        assert!(!has_been_set_up(Some(true)));
        assert!(!has_been_set_up(None));
    }

    #[test]
    fn check_branches_pass_when_invariants_hold() {
        check_save_impl("Object", false, true);
        check_load("Array", true);
        check_apply(ApplyInfo {
            length: 5,
            first_is_function: true,
            third_is_object: true,
            fourth_is_int32: true,
            fifth_is_int32: true,
        });
        check_apply_has_property(Some(true));
        check_save(2, true, true);
        check_to_v8_string_length(3, 3);
    }

    #[test]
    #[should_panic(expected = "Object")]
    fn check_save_impl_empty_panics() {
        check_save_impl("Object", true, true);
    }

    #[test]
    #[should_panic(expected = "Function")]
    fn check_load_non_object_panics() {
        check_load("Function", false);
    }

    #[test]
    #[should_panic]
    fn check_apply_wrong_length_panics() {
        check_apply(ApplyInfo {
            length: 4,
            first_is_function: true,
            third_is_object: true,
            fourth_is_int32: true,
            fifth_is_int32: true,
        });
    }

    #[test]
    #[should_panic]
    fn check_apply_has_property_missing_panics() {
        check_apply_has_property(Some(false));
    }

    #[test]
    #[should_panic]
    fn check_save_wrong_shape_panics() {
        check_save(2, false, true);
    }

    #[cfg(debug_assertions)]
    #[test]
    #[should_panic]
    fn to_v8_string_dcheck_debug() {
        check_to_v8_string_length(4, 3);
    }

    #[derive(Default)]
    struct FakeEnsure {
        set_up: bool,
        compiles: bool,
        runs: Option<bool>,
        calls: RefCell<Vec<&'static str>>,
    }
    impl EnsureSetUpBoundary for FakeEnsure {
        fn has_been_set_up(&self) -> bool {
            self.calls.borrow_mut().push("has");
            self.set_up
        }
        fn compile_setup_script(&self) -> bool {
            self.calls.borrow_mut().push("compile");
            self.compiles
        }
        fn run_setup_script(&self) -> Option<bool> {
            self.calls.borrow_mut().push("run");
            self.runs
        }
        fn call_setup_function(&self) {
            self.calls.borrow_mut().push("call");
        }
    }

    #[test]
    fn ensure_set_up_already_done_and_happy_path() {
        let done = FakeEnsure {
            set_up: true,
            ..Default::default()
        };
        ensure_set_up(&done);
        assert_eq!(*done.calls.borrow(), vec!["has"]);

        let fresh = FakeEnsure {
            set_up: false,
            compiles: true,
            runs: Some(true),
            ..Default::default()
        };
        ensure_set_up(&fresh);
        assert_eq!(*fresh.calls.borrow(), vec!["has", "compile", "run", "call"]);
    }

    // فرعا DUMP_WILL_BE_NOTREACHED في release: عودة بلا
    // استدعاء، كما الأصل.
    #[cfg(not(debug_assertions))]
    #[test]
    fn ensure_set_up_failures_release_return() {
        let no_compile = FakeEnsure {
            compiles: false,
            ..Default::default()
        };
        ensure_set_up(&no_compile);
        assert_eq!(*no_compile.calls.borrow(), vec!["has", "compile"]);

        let no_function = FakeEnsure {
            compiles: true,
            runs: Some(false),
            ..Default::default()
        };
        ensure_set_up(&no_function);
        assert_eq!(*no_function.calls.borrow(), vec!["has", "compile", "run"]);
    }

    #[cfg(debug_assertions)]
    #[test]
    #[should_panic(expected = "Failed to compile safe_builtins script")]
    fn ensure_set_up_compile_failure_debug_assert() {
        ensure_set_up(&FakeEnsure {
            compiles: false,
            ..Default::default()
        });
    }

    #[cfg(debug_assertions)]
    #[test]
    #[should_panic(expected = "safe_builtins script did not return a function")]
    fn ensure_set_up_run_failure_debug_assert() {
        ensure_set_up(&FakeEnsure {
            compiles: true,
            runs: None,
            ..Default::default()
        });
    }

    struct FakeContext {
        loads: RefCell<Vec<String>>,
    }
    impl SafeBuiltinsContext for FakeContext {
        type Object = String;
        fn load(&self, name: &str) -> String {
            self.loads.borrow_mut().push(name.to_string());
            name.to_string()
        }
    }

    #[test]
    fn getters_load_original_names() {
        let ensure = FakeEnsure {
            set_up: true,
            ..Default::default()
        };
        let builtins = SafeBuiltins::new(
            FakeContext {
                loads: RefCell::new(Vec::new()),
            },
            &ensure,
        );
        assert_eq!(builtins.get_objekt(), "Object");
        assert_eq!(builtins.get_function(), "Function");
        assert_eq!(builtins.get_function_override(), "$");
        assert_eq!(builtins.get_array(), "Array");
        assert_eq!(
            *builtins.context.loads.borrow(),
            vec!["Object", "Function", "$", "Array"]
        );
    }
}
