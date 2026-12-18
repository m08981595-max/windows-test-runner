// Copyright (c) 2022 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! أعلام سطر أوامر Rewards (`--rewards=...`) — ترجمة حرفية
//! إلى Rust من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفات:
//! - `components/brave_rewards/core/rewards_flags.h`
//! - `components/brave_rewards/core/rewards_flags.cc`
//!
//! لا اختبار أصلي لهذه الوحدة في اللقطة (لا
//! `rewards_flags_unittest.cc`)؛ اختبارات أسفل الملف من
//! عندنا وتغطي فروع `Parse` كما هي في الأصل، ولا تُنسب
//! للأصل.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `base::CommandLine::ForCurrentProcess()` (Chromium، ليست
//!   في اللقطة): واجهة حد [`CommandLineBoundary`] بالدالتين
//!   اللتين يستعملهما الأصل؛ قراءة سطر أوامر العملية الفعلي
//!   عند حد الربط. تحويل `GetSwitchValueASCII` لغير ASCII
//!   سلوك Chromium غير موجود في اللقطة فلا يُخترع هنا.
//! - `base::SplitString` و`base::ToLowerASCII` و
//!   `base::StringToInt` (Chromium، ليست في اللقطة): أُعيد
//!   تنفيذها من عقدها الظاهر في مواضع استعمالها فقط —
//!   تقسيم على الفاصلة/المساواة مع `KEEP_WHITESPACE` و
//!   `SPLIT_WANT_NONEMPTY`، وخفض ASCII فقط، وعدد صحيح
//!   بإشارة اختيارية وأرقام فقط بلا مسافات ولا بقايا وتجاوز
//!   `i32` يفشل (وهو ما يعطيه `str::parse::<i32>`). ما خرج
//!   عن هذا العقد الظاهر غير مُتحقق حرفيًا من سورس Chromium.
//! - الأصل يعيد مرجعًا لثابت ساكن (`const RewardsFlags&` و
//!   `const std::string&`) بلا قفل (يفترض خيطًا واحدًا)؛
//!   هنا [`RewardsFlags::for_current_process`] يعيد نسخة
//!   (`Copy`) من مخزن مقفل، و
//!   [`RewardsFlags::get_command_line_switch_ascii`] يعيد
//!   `&'static str` من `OnceLock` — الفرق بنيوي موثق،
//!   والقيم وترتيب التخزين المؤقت كما في الأصل: مفتاح سطر
//!   الأوامر يُحسب مرة واحدة ولا يعاد أبدًا حتى مع
//!   `SetForceParsingForTesting`، والأعلام المعاد تحليلها
//!   تُخزن وتُعاد ما لم يُفرض التحليل للاختبار.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};

/// حد `base::CommandLine` في Chromium (ليس في اللقطة).
pub trait CommandLineBoundary {
    /// `command_line->HasSwitch(name)`
    fn has_switch(&self, name: &str) -> bool;
    /// `command_line->GetSwitchValueASCII(name)`
    fn get_switch_value_ascii(&self, name: &str) -> String;
}

/// `RewardsFlags::Environment` بترتيب الأصل وقيمه الضمنية
/// (0، 1، 2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Environment {
    /// `kDevelopment`
    Development = 0,
    /// `kStaging`
    Staging = 1,
    /// `kProduction`
    Production = 2,
}

/// `RewardsFlags` بحقول الأصل وترتيبها وافتراضياتها.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct RewardsFlags {
    pub environment: Option<Environment>,
    pub debug: bool,
    pub persist_logs: bool,
    pub reconcile_interval: Option<i32>,
    pub retry_interval: Option<i32>,
    pub check_linkage_interval: Option<i32>,
}

/// `g_force_parsing_for_testing`
static FORCE_PARSING_FOR_TESTING: AtomicBool = AtomicBool::new(false);

/// `kSwitchName`
const SWITCH_NAME: &str = "rewards";

/// `ReadBoolFlag`: خفض ASCII ثم `"true"` أو `"1"` فقط.
fn read_bool_flag(value: &str) -> bool {
    let lower = value.to_ascii_lowercase();
    lower == "true" || lower == "1"
}

/// `ReadInt` بقالب الأصل: ينجح التحويل ويصدق الشرط معًا.
fn read_int(value: &str, f: impl Fn(i32) -> bool) -> Option<i32> {
    match value.parse::<i32>() {
        Ok(int_value) if f(int_value) => Some(int_value),
        _ => None,
    }
}

/// `ReadPositiveInt`
fn read_positive_int(value: &str) -> Option<i32> {
    read_int(value, |v| v > 0)
}

/// يقابل `base::SplitString(input, sep, KEEP_WHITESPACE,
/// SPLIT_WANT_NONEMPTY)`: تقسيم على حرف الفاصل وإسقاط
/// القطع الفارغة، والمسافات باقية كما هي.
fn split_string(input: &str, separator: char) -> Vec<&str> {
    input
        .split(separator)
        .filter(|piece| !piece.is_empty())
        .collect()
}

/// `Parse` في النطاق المجهول بالأصل، بفروعها وترتيبها
/// حرفيًا: `staging` ثم `development` ثم `debug` ثم
/// الفواصل الثلاثة ثم `persist-logs` أخيرًا (رغم أن حقلها
/// ثالث في البنية). الأسماء المجهولة تُتجاهل، والتكرار
/// الأخير يكسب إلا `development` المشروط بعدم ضبط البيئة.
fn parse(input: &str) -> RewardsFlags {
    let mut flags = RewardsFlags::default();

    let entries = split_string(input, ',');

    for entry in entries {
        let values = split_string(entry, '=');

        let name = if values.is_empty() {
            String::new()
        } else {
            values[0].to_ascii_lowercase()
        };
        let value = if values.len() > 1 { values[1] } else { "" };

        if name == "staging" {
            // The "staging" flag allows the user to specify the staging or
            // production environment; if the flag is "falsy", the production
            // environment is used.
            flags.environment = Some(if read_bool_flag(value) {
                Environment::Staging
            } else {
                Environment::Production
            });
        } else if name == "development" {
            if read_bool_flag(value) && flags.environment.is_none() {
                flags.environment = Some(Environment::Development);
            }
        } else if name == "debug" {
            flags.debug = read_bool_flag(value);
        } else if name == "reconcile-interval" {
            flags.reconcile_interval = read_positive_int(value);
        } else if name == "retry-interval" {
            flags.retry_interval = read_positive_int(value);
        } else if name == "check-linkage-interval" {
            flags.check_linkage_interval = read_positive_int(value);
        } else if name == "persist-logs" {
            flags.persist_logs = read_bool_flag(value);
        }
    }

    flags
}

impl RewardsFlags {
    /// `SetForceParsingForTesting`
    pub fn set_force_parsing_for_testing(force_parsing_for_testing: bool) {
        FORCE_PARSING_FOR_TESTING.store(force_parsing_for_testing, Ordering::SeqCst);
    }

    /// `GetCommandLineSwitchASCII`: يُحسب مرة واحدة
    /// (`base::NoDestructor` في الأصل) ولا يعاد حسابه أبدًا؛
    /// فارغ إن غاب المفتاح، وإلا `rewards=<value>`.
    pub fn get_command_line_switch_ascii(command_line: &dyn CommandLineBoundary) -> &'static str {
        static COMMAND_LINE_SWITCH: OnceLock<String> = OnceLock::new();
        COMMAND_LINE_SWITCH.get_or_init(|| {
            if !command_line.has_switch(SWITCH_NAME) {
                return String::new();
            }
            let mut switch = String::from(SWITCH_NAME);
            switch.push('=');
            switch.push_str(&command_line.get_switch_value_ascii(SWITCH_NAME));
            switch
        })
    }

    /// `ForCurrentProcess`: يعيد المخزن المؤقت إن وُجد ولم
    /// يُفرض التحليل للاختبار، وإلا يقرأ قيمة المفتاح (أو
    /// فارغًا إن غاب) ويحللها ويخزنها. الأصل يعيد مرجعًا؛
    /// هنا نسخة `Copy` (عيب بنيوي موثق في رأس الملف).
    pub fn for_current_process(command_line: &dyn CommandLineBoundary) -> RewardsFlags {
        static PARSED_FLAGS: Mutex<Option<RewardsFlags>> = Mutex::new(None);
        // لا إيقاف فوري مخترع عند تسمم القفل (بند 19: لا
        // توسعة للإيقاف الفوري لأخطاء التشغيل العادية،
        // والأصل بلا قفل أصلًا): حالة المخزن `Copy` ومتسقة
        // حتى لو انهار الحد أثناء القراءة قبل الإسناد،
        // فيُسترد المخزن ويكمل العمل.
        let mut parsed_flags = PARSED_FLAGS
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());

        if let Some(flags) = *parsed_flags {
            if !FORCE_PARSING_FOR_TESTING.load(Ordering::SeqCst) {
                return flags;
            }
        }

        let mut input = String::new();
        if command_line.has_switch(SWITCH_NAME) {
            input = command_line.get_switch_value_ascii(SWITCH_NAME);
        }

        let flags = parse(&input);
        *parsed_flags = Some(flags);
        flags
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// لا اختبار أصلي لهذه الوحدة؛ هذه اختباراتنا على فروع
    /// `Parse` كما في الأصل.
    #[test]
    fn parse_defaults_and_empty() {
        assert_eq!(parse(""), RewardsFlags::default());
        assert_eq!(parse(",,,"), RewardsFlags::default());
        assert_eq!(parse("unknown=true"), RewardsFlags::default());
    }

    /// قيم Environment الضمنية كما في الهيدر (مراجعة 2،
    /// عيب-48).
    #[test]
    fn environment_discriminants() {
        assert_eq!(Environment::Development as i32, 0);
        assert_eq!(Environment::Staging as i32, 1);
        assert_eq!(Environment::Production as i32, 2);
    }

    #[test]
    fn parse_bool_flags() {
        assert!(parse("debug=true").debug);
        assert!(parse("debug=1").debug);
        assert!(parse("debug=TRUE").debug);
        assert!(parse("DEBUG=True").debug);
        assert!(!parse("debug=false").debug);
        assert!(!parse("debug=0").debug);
        assert!(!parse("debug=yes").debug);
        // بلا قيمة: القيمة فارغة فالنتيجة false.
        assert!(!parse("debug").debug);
        assert!(!parse("debug=").debug);
        assert!(parse("persist-logs=true").persist_logs);
        // الأخير يكسب.
        assert!(!parse("debug=true,debug=false").debug);
        assert!(parse("debug=false,debug=true").debug);
    }

    #[test]
    fn parse_environment_rules() {
        assert_eq!(
            parse("staging=true").environment,
            Some(Environment::Staging)
        );
        // staging الكاذبة تعني production صراحة، لا غيابًا.
        assert_eq!(
            parse("staging=false").environment,
            Some(Environment::Production)
        );
        assert_eq!(parse("staging").environment, Some(Environment::Production));
        assert_eq!(
            parse("development=true").environment,
            Some(Environment::Development)
        );
        // development الكاذبة لا تضبط شيئًا.
        assert_eq!(parse("development=false").environment, None);
        // development لا تتجاوز بيئة مضبوطة قبلها...
        assert_eq!(
            parse("staging=true,development=true").environment,
            Some(Environment::Staging)
        );
        assert_eq!(
            parse("staging=false,development=true").environment,
            Some(Environment::Production)
        );
        // ...لكن staging بعدها تتجاوزها دائمًا.
        assert_eq!(
            parse("development=true,staging=true").environment,
            Some(Environment::Staging)
        );
        assert_eq!(
            parse("development=true,staging=false").environment,
            Some(Environment::Production)
        );
        // "1" قيمة منطقية صادقة للبيئة أيضًا، واسم العلم
        // يُخفَض ASCII قبل المقارنة.
        assert_eq!(parse("staging=1").environment, Some(Environment::Staging));
        assert_eq!(
            parse("STAGING=TRUE").environment,
            Some(Environment::Staging)
        );
        assert_eq!(parse("RECONCILE-INTERVAL=30").reconcile_interval, Some(30));
    }

    #[test]
    fn parse_positive_int_intervals() {
        let flags = parse("reconcile-interval=30,retry-interval=5,check-linkage-interval=60");
        assert_eq!(flags.reconcile_interval, Some(30));
        assert_eq!(flags.retry_interval, Some(5));
        assert_eq!(flags.check_linkage_interval, Some(60));

        assert_eq!(parse("reconcile-interval=0").reconcile_interval, None);
        assert_eq!(parse("reconcile-interval=-5").reconcile_interval, None);
        assert_eq!(parse("reconcile-interval=abc").reconcile_interval, None);
        assert_eq!(parse("reconcile-interval=").reconcile_interval, None);
        assert_eq!(parse("reconcile-interval").reconcile_interval, None);
        // تجاوز i32 يفشل التحويل.
        assert_eq!(
            parse("reconcile-interval=2147483648").reconcile_interval,
            None
        );
        assert_eq!(
            parse("reconcile-interval=2147483647").reconcile_interval,
            Some(2147483647)
        );
        // قيمة لاحقة فاشلة تمسح السابقة (إسناد مباشر في الأصل).
        assert_eq!(
            parse("retry-interval=5,retry-interval=0").retry_interval,
            None
        );
    }

    #[test]
    fn parse_split_semantics() {
        // KEEP_WHITESPACE: المسافات تفسد الاسم والقيمة.
        assert!(!parse(" debug=true").debug);
        assert!(!parse("debug =true").debug);
        assert!(!parse("debug= true").debug);
        assert_eq!(parse("reconcile-interval= 30").reconcile_interval, None);
        // SPLIT_WANT_NONEMPTY على '=': "=true" اسمها "true"
        // وقيمتها فارغة، فلا أثر.
        assert_eq!(parse("=true"), RewardsFlags::default());
        // "debug==true": القطع ["debug", "true"] فتُضبط.
        assert!(parse("debug==true").debug);
        // "debug=true=extra": القيمة values[1] فقط.
        assert!(parse("debug=true=extra").debug);
        // فواصل فارغة تُسقط.
        assert!(parse(",debug=true,").debug);
    }

    struct FakeCommandLine {
        value: Option<String>,
    }

    impl CommandLineBoundary for FakeCommandLine {
        fn has_switch(&self, name: &str) -> bool {
            assert_eq!(name, "rewards");
            self.value.is_some()
        }
        fn get_switch_value_ascii(&self, name: &str) -> String {
            assert_eq!(name, "rewards");
            self.value.clone().unwrap_or_default()
        }
    }

    /// `GetCommandLineSwitchASCII` يُحسب مرة واحدة؛ هذا
    /// الاختبار الوحيد الذي يستدعيه حتى لا تتسابق الحالة
    /// الساكنة، فيثبت الصيغة `rewards=<value>` وثباتها.
    #[test]
    fn command_line_switch_ascii_computed_once() {
        let first = RewardsFlags::get_command_line_switch_ascii(&FakeCommandLine {
            value: Some("debug=true".to_string()),
        });
        assert_eq!(first, "rewards=debug=true");
        // استدعاء لاحق بسطر أوامر مختلف يعيد المحسوب أولًا.
        let second = RewardsFlags::get_command_line_switch_ascii(&FakeCommandLine { value: None });
        assert_eq!(second, "rewards=debug=true");
    }

    /// التخزين المؤقت وفرض التحليل في اختبار واحد متسلسل
    /// حتى لا تتسابق الاختبارات على الحالة الساكنة.
    #[test]
    fn for_current_process_caches_until_forced() {
        RewardsFlags::set_force_parsing_for_testing(true);
        let first = RewardsFlags::for_current_process(&FakeCommandLine {
            value: Some("debug=true".to_string()),
        });
        assert!(first.debug);

        RewardsFlags::set_force_parsing_for_testing(false);
        // بلا فرض: المخزن المؤقت يُعاد رغم تغير سطر الأوامر.
        let cached = RewardsFlags::for_current_process(&FakeCommandLine {
            value: Some("debug=false".to_string()),
        });
        assert!(cached.debug);

        RewardsFlags::set_force_parsing_for_testing(true);
        let reparsed = RewardsFlags::for_current_process(&FakeCommandLine { value: None });
        assert_eq!(reparsed, RewardsFlags::default());

        // بند 19: انهيار حد الربط أثناء مسك القفل يسمّمه؛
        // الاستدعاء التالي يسترد المخزن ولا ينهار بإيقاف
        // فوري مخترع (الأصل بلا قفل ولا تسمم).
        struct PanickingCommandLine;
        impl CommandLineBoundary for PanickingCommandLine {
            fn has_switch(&self, _name: &str) -> bool {
                panic!("boundary failure");
            }
            fn get_switch_value_ascii(&self, _name: &str) -> String {
                unreachable!()
            }
        }
        let panicked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            RewardsFlags::for_current_process(&PanickingCommandLine)
        }));
        assert!(panicked.is_err());
        let recovered = RewardsFlags::for_current_process(&FakeCommandLine {
            value: Some("debug=true".to_string()),
        });
        assert!(recovered.debug);
        RewardsFlags::set_force_parsing_for_testing(false);
    }
}
