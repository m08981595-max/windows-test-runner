//! ثنائي مضيف ONYX RUST على ويندوز.
//!
//! على ويندوز: مضيف WebView2 حقيقي في [`host_windows`].
//! على غير ويندوز: stub صريح — يبني ويشغّل تحليل الوسائط فقط،
//! ويخرج برمز 2 (runtime غير متاح) دون ادعاء أي تشغيل محرك.
//! المنطق النقي (قرار الحجب/الوسائط) في المكتبة ويُختبر في كل مكان.
//!
//! رموز الخروج: 0 نجاح/PASS، 1 فشل/FAIL، 2 WebView2 runtime
//! غير متاح أو نظام غير ويندوز، 64 خطأ وسائط.
//!
//! لا `windows_subsystem = "windows"`: المضيف تطبيق console
//! عمدًا حتى تصل سجلات `--self-test` إلى CI كما هي. نافذة
//! console ظاهرة في التشغيل العادي قيدٌ معلن لهذه المرحلة؛
//! شكل المنتج النهائي يحسمه shell التوأم لا هذا المضيف.

#[cfg(windows)]
mod host_windows;

use std::process::ExitCode;

#[cfg(not(windows))]
use onyx_rust_win_host::Mode;
use onyx_rust_win_host::{parse_args, USAGE};

/// رمز خروج: فشل عام / FAIL.
pub const EXIT_FAIL: u8 = 1;
/// رمز خروج: WebView2 runtime غير متاح (أو غير ويندوز).
pub const EXIT_RUNTIME_UNAVAILABLE: u8 = 2;
/// رمز خروج: خطأ وسائط (EX_USAGE).
pub const EXIT_USAGE: u8 = 64;

fn main() -> ExitCode {
    let raw: Vec<String> = std::env::args().skip(1).collect();
    let args = match parse_args(raw) {
        Ok(args) => args,
        Err(message) => {
            eprintln!("WIN-HOST args FAIL {message}");
            eprintln!("{USAGE}");
            return ExitCode::from(EXIT_USAGE);
        }
    };
    if args.help {
        println!("{USAGE}");
        return ExitCode::SUCCESS;
    }

    #[cfg(windows)]
    {
        ExitCode::from(host_windows::run(&args))
    }
    #[cfg(not(windows))]
    {
        // Stub غير ويندوز: لا نافذة ولا محرك ولا ادعاء. في وضع
        // الاختبار الذاتي نطبع FAIL صريحًا حتى لا يقرأ CI على
        // نظام خاطئ نجاحًا صامتًا.
        if args.mode == Mode::SelfTest {
            println!(
                "SELF-TEST FAIL unsupported-platform (win-host needs Windows + WebView2 runtime)"
            );
        } else {
            eprintln!(
                "WIN-HOST runtime FAIL unsupported-platform (win-host needs Windows + WebView2 runtime)"
            );
        }
        ExitCode::from(EXIT_RUNTIME_UNAVAILABLE)
    }
}
