/* Copyright (c) 2026 The Brave Authors. All rights reserved.
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this file,
 * You can obtain one at https://mozilla.org/MPL/2.0/. */

//! معالج JS لسجلات سكربتات PSST في renderer — ترجمة حرفية إلى
//! Rust من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفات:
//! - `components/psst/renderer/psst_js_handler.h`
//! - `components/psst/renderer/psst_js_handler.cc`
//!
//! المترجم هنا قرارات الوحدة ونص `kBootstrapScript` حرفيًا
//! ببايتاته؛ ربط V8/gin/cppgc وmojo (`RenderFrame` و`Context`
//! و`Arguments` و`AssociatedRemote<PsstLogSink>`) حدود Chromium
//! بأسماء الأصل بلا تنفيذ مخترع (عيب PSST-09). موضع إيقاف فوري
//! واحد كما الأصل (SPEC بندا 19/20): `CHECK(render_frame)` في
//! `Install` — مستدعيها الوحيد `PsstRenderFrameObserver::
//! DidCreateScriptContext` يعود قبلها إن غاب الإطار، فالفرع
//! مستحيل إلا ببرمجة خاطئة، ويقابله `panic!` باختبار
//! should_panic. سياق فارغ أو تثبيت سابق أو فشل تعريف خاصية
//! عودات عادية كما الأصل. لا اختبارات أصلية لهذه الوحدة.

use crate::bounds::DictValue;
use crate::constants::K_PSST_NATIVE_OBJECT_NAME;
use crate::psst_ui_common::{PsstLogLevel, PsstLogSink};

/// `kBootstrapScript` حرفيًا — تعليق الأصل: يغلّف الكائن الأصلي
/// في واجهة التسجيل القياسية التي تستعملها السكربتات فعلًا
/// (`$1` أي `kPsstNativeObjectName`): `psstLog(level, message,
/// data)`، ويمرر `console.log/info/warn/error/debug` إلى نداءات
/// أصلية مع بقاء الطريقة الأصلية عاملة.
pub const K_BOOTSTRAP_SCRIPT: &str = r#"
(function() {
  const native = globalThis[$1];
  if (!native || globalThis.psstLog) {
    return;
  }

  const format = (value) => {
    if (typeof value === 'string') {
      return value;
    }
    if (value instanceof Error) {
      return value.stack || String(value);
    }
    try {
      const json = JSON.stringify(value);
      return json === undefined ? String(value) : json;
    } catch (e) {
      return String(value);
    }
  };

  const psstLog = (level, message, data) => {
    try {
      native.psstLog(String(level), format(message), data);
    } catch (e) {
      // Never let logging break the flow.
    }
  };

  Object.defineProperty(globalThis, 'psstLog', {
    value: psstLog,
    writable: false,
    enumerable: false,
    configurable: false,
  });

  const consoleLevels = {
    log: 'info',
    info: 'info',
    warn: 'warn',
    error: 'error',
    debug: 'debug',
  };

  for (const [name, level] of Object.entries(consoleLevels)) {
    const original = console[name];
    Object.defineProperty(console, name, {
      value: function(...args) {
        psstLog(level, args.map(format).join(' '));
        if (typeof original === 'function') {
          return original.apply(console, args);
        }
      },
      writable: false,
      enumerable: false,
      configurable: false,
    });
  }
})();
"#;

/// `LevelFromString(level)` بجدول `kLevels` وترتيبه؛ تعليق
/// الأصل: المستويات غير المعروفة تُسجل مع ذلك كـinfo.
pub fn level_from_string(level: &str) -> PsstLogLevel {
    match level {
        "debug" => PsstLogLevel::KDebug,
        "info" => PsstLogLevel::KInfo,
        "warn" => PsstLogLevel::KWarn,
        "error" => PsstLogLevel::KError,
        _ => PsstLogLevel::KInfo,
    }
}

/// مصدر `RunBootstrapScript` بعد
/// `base::ReplaceStringPlaceholders(kBootstrapScript,
/// {"'__bravePsstNative'"})`: استبدال `$1` باسم الكائن الأصلي
/// بين علامتَي اقتباس مفردتين. تشغيله في V8 وابتلاع أخطائه
/// حدّيان.
pub fn bootstrap_script_source() -> String {
    K_BOOTSTRAP_SCRIPT.replace("$1", &format!("'{K_PSST_NATIVE_OBJECT_NAME}'"))
}

/// قرار `PsstJSHandler::Install(render_frame, context)` بفروع
/// الأصل وترتيبها. المداخل الحدّية: وجود الإطار، فراغ السياق،
/// وجود الكائن الأصلي معرفًا سلفًا، ونجاح `DefineProperty`
/// (واصفه في الأصل: غير قابل للكتابة ولا للعدّ ولا للتهيئة).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InstallDecision {
    /// `context.IsEmpty()`: لا تشغيل لسكربت الإقلاع.
    EmptyContext,
    /// الكائن الأصلي معرف سلفًا في هذا السياق.
    AlreadyInstalled,
    /// فشل `DefineProperty`: تخطي الإقلاع بدل ترك واجهة نصف
    /// مثبتة (تعليق الأصل).
    DefinePropertyFailed,
    /// تعريف الكائن الأصلي ثم `RunBootstrapScript`.
    InstallAndRunBootstrap,
}

/// `Install` — تعليق الهيدر: يثبت `psstLog()` وتمرير
/// `console.*`؛ يجب أن يُنادى لعالم PSST المعزول فقط حتى لا
/// يستطيع سكربت الصفحة نداءهما ولا تزويرهما. عقد السكربت موثق
/// في قسم "Script logging" من README الأصل.
pub fn install(
    render_frame_present: bool,
    context_is_empty: bool,
    native_object_already_defined: bool,
    define_property_succeeds: bool,
) -> InstallDecision {
    // CHECK(render_frame) في الأصل: DidCreateScriptContext يعود
    // قبلها إن غاب الإطار، فالفرع مستحيل إلا ببرمجة خاطئة.
    if !render_frame_present {
        panic!("CHECK failed: render_frame");
    }
    // Do not run bootstrap script if no context
    if context_is_empty {
        return InstallDecision::EmptyContext;
    }
    // Already installed for this context.
    if native_object_already_defined {
        return InstallDecision::AlreadyInstalled;
    }
    if !define_property_succeeds {
        return InstallDecision::DefinePropertyFailed;
    }
    InstallDecision::InstallAndRunBootstrap
}

/// نتيجة قرار `PsstJSHandler::PsstLog(args)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PsstLogDecision {
    /// لا إطار عرض: عودة صامتة كما الأصل.
    NoRenderFrame,
    /// `args->ThrowTypeError("psstLog requires a level and a
    /// message")`.
    ThrowTypeError,
    /// أُرسل إلى `log_sink` المرتبط.
    Logged,
    /// المصرف غير مرتبط: لا إرسال.
    SinkNotBound,
}

/// `PsstLog(gin::Arguments* args)` — تعليق الهيدر: يُنادى من JS
/// بصيغة `psstLog(level, message, data)`. `data` اختياري؛ ما
/// ليس كائنًا عاديًا يُتجاهل (يقابله هنا `None` من الحد).
/// `GetLogSink` يربط عند أول استعمال ويعيد الضبط عند الانقطاع
/// حدّيًا؛ ارتباطه يصل كمدخل `log_sink`.
pub fn psst_log(
    render_frame_present: bool,
    level: Option<&str>,
    message: Option<&str>,
    data: Option<DictValue>,
    log_sink: Option<&mut dyn PsstLogSink>,
) -> PsstLogDecision {
    if !render_frame_present {
        return PsstLogDecision::NoRenderFrame;
    }
    let (Some(level), Some(message)) = (level, message) else {
        return PsstLogDecision::ThrowTypeError;
    };
    match log_sink {
        Some(sink) => {
            sink.log(level_from_string(level), message.to_string(), data);
            PsstLogDecision::Logged
        }
        None => PsstLogDecision::SinkNotBound,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct RecordingSink {
        calls: Vec<(PsstLogLevel, String, Option<DictValue>)>,
    }

    impl PsstLogSink for RecordingSink {
        fn log(&mut self, level: PsstLogLevel, message: String, data: Option<DictValue>) {
            self.calls.push((level, message, data));
        }
    }

    /// لا اختبار أصلي؛ جدول المستويات وسقوط غير المعروف إلى
    /// info كما الأصل وREADME.
    #[test]
    fn level_from_string_table() {
        assert_eq!(level_from_string("debug"), PsstLogLevel::KDebug);
        assert_eq!(level_from_string("info"), PsstLogLevel::KInfo);
        assert_eq!(level_from_string("warn"), PsstLogLevel::KWarn);
        assert_eq!(level_from_string("error"), PsstLogLevel::KError);
        assert_eq!(level_from_string("bogus"), PsstLogLevel::KInfo);
        assert_eq!(level_from_string(""), PsstLogLevel::KInfo);
    }

    /// نص الإقلاع حرفيًا واستبدال `$1` كما RunBootstrapScript.
    #[test]
    fn bootstrap_script_literal_and_placeholder() {
        assert_eq!(K_BOOTSTRAP_SCRIPT.len(), 1338);
        let source = bootstrap_script_source();
        assert!(source.contains("globalThis['__bravePsstNative']"));
        assert!(!source.contains("$1"));
    }

    /// فروع Install بترتيب الأصل.
    #[test]
    fn install_branches() {
        assert_eq!(
            install(true, true, false, true),
            InstallDecision::EmptyContext
        );
        assert_eq!(
            install(true, false, true, true),
            InstallDecision::AlreadyInstalled
        );
        assert_eq!(
            install(true, false, false, false),
            InstallDecision::DefinePropertyFailed
        );
        assert_eq!(
            install(true, false, false, true),
            InstallDecision::InstallAndRunBootstrap
        );
    }

    /// مقابل `CHECK(render_frame)` في `psst_js_handler.cc`
    /// (SPEC بندا 19/20).
    #[test]
    #[should_panic(expected = "CHECK failed: render_frame")]
    fn install_without_render_frame_checks() {
        let _ = install(false, false, false, true);
    }

    /// فروع PsstLog بترتيب الأصل.
    #[test]
    fn psst_log_branches() {
        let mut sink = RecordingSink::default();
        assert_eq!(
            psst_log(false, Some("info"), Some("m"), None, Some(&mut sink)),
            PsstLogDecision::NoRenderFrame
        );
        assert_eq!(
            psst_log(true, None, Some("m"), None, Some(&mut sink)),
            PsstLogDecision::ThrowTypeError
        );
        assert_eq!(
            psst_log(true, Some("warn"), None, None, Some(&mut sink)),
            PsstLogDecision::ThrowTypeError
        );
        assert_eq!(
            psst_log(true, Some("warn"), Some("retrying"), None, None),
            PsstLogDecision::SinkNotBound
        );
        assert_eq!(
            psst_log(
                true,
                Some("error"),
                Some("toggle not found"),
                None,
                Some(&mut sink),
            ),
            PsstLogDecision::Logged
        );
        assert_eq!(
            sink.calls,
            vec![(PsstLogLevel::KError, "toggle not found".to_string(), None)]
        );
    }
}
