//! تحليل وسائط سطر الأوامر — نقي وقابل للاختبار على أي نظام.
//!
//! وضعان فقط: تشغيل عادي (نافذة تبقى حتى يغلقها المستخدم) و
//! `--self-test` لـCI (بيئة WebView2، تنقل لصفحة `data:` محلية،
//! انتظار `NavigationCompleted` بمهلة، طباعة PASS/FAIL وخروج
//! برمز مناسب دون أي تفاعل). لا وجهة شبكية افتراضية في أي وضع:
//! الصفحة الافتراضية وصفحة الاختبار `data:` محليتان.

use crate::policy::BlockPolicy;
use crate::{DEFAULT_URL, SELF_TEST_BLOCKED_HOST, SELF_TEST_URL};

/// مهلة افتراضية لمراحل البدء وللاختبار الذاتي كله (ثوانٍ).
pub const DEFAULT_TIMEOUT_SECS: u64 = 30;
/// حدود مهلة مقبولة؛ صفر/ضخم خطأ استعمال لا انتظار صامت.
pub const MIN_TIMEOUT_SECS: u64 = 1;
pub const MAX_TIMEOUT_SECS: u64 = 600;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// نافذة عادية حتى الإغلاق.
    Run,
    /// اختبار ذاتي لـCI: لا تفاعل، خروج ذاتي برمز.
    SelfTest,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Args {
    pub mode: Mode,
    /// عنوان التشغيل العادي؛ `None` يعني الصفحة المحلية الافتراضية.
    /// مرفوض مع `--self-test` حتى يبقى الاختبار حتميًا بلا شبكة.
    pub url: Option<String>,
    /// مهلة مراحل البدء (بيئة/تحكم) والاختبار الذاتي كله.
    pub timeout_secs: u64,
    /// فحص تشغيل محمي فعلي بمحتوى اختبار Widevine الرسمي
    /// (شبكي، اختياري): مع `--self-test` فقط، وبوابته نتيجة
    /// التشغيل والفشل المغلق. الافتراضي مطفأ حتى يبقى CI
    /// الحتمي بلا شبكة.
    pub eme_playback: bool,
    pub blocked_host_suffixes: Vec<String>,
    pub allowed_host_suffixes: Vec<String>,
    pub help: bool,
}

impl Default for Args {
    fn default() -> Self {
        Self {
            mode: Mode::Run,
            url: None,
            timeout_secs: DEFAULT_TIMEOUT_SECS,
            eme_playback: false,
            blocked_host_suffixes: Vec::new(),
            allowed_host_suffixes: Vec::new(),
            help: false,
        }
    }
}

impl Args {
    /// العنوان الذي سيتنقل إليه المضيف فعلًا.
    pub fn effective_url(&self) -> &str {
        match self.mode {
            Mode::SelfTest => SELF_TEST_URL,
            Mode::Run => self.url.as_deref().unwrap_or(DEFAULT_URL),
        }
    }

    /// سياسة الحجب من الوسائط. في الاختبار الذاتي يُضاف مضيف
    /// الاختبار المحجوب (`blocked.invalid`) دائمًا حتى يمارس
    /// الاعتراض على مورد فرعي معروف دون شبكة حقيقية ناجحة:
    /// إن لم يُحجب فشل DNS وحده لا يُسقط الصفحة.
    pub fn build_policy(&self) -> BlockPolicy {
        let mut policy = BlockPolicy::new();
        for suffix in &self.blocked_host_suffixes {
            policy.block_host_suffix(suffix);
        }
        if self.mode == Mode::SelfTest {
            policy.block_host_suffix(SELF_TEST_BLOCKED_HOST);
        }
        for suffix in &self.allowed_host_suffixes {
            policy.allow_host_suffix(suffix);
        }
        policy
    }
}

/// نص الاستعمال (يُطبع مع `--help` وعند خطأ وسائط).
pub const USAGE: &str = "\
onyx-rust-win-host — مضيف ONYX RUST على ويندوز (WebView2)

الاستعمال:
  onyx-rust-win-host [--url <URL>] [--block-host <suffix>]...
                     [--allow-host <suffix>]... [--timeout-secs <N>]
  onyx-rust-win-host --self-test [--eme-playback] [--timeout-secs <N>]
  onyx-rust-win-host --help

  --url <URL>          عنوان التشغيل العادي (الافتراضي صفحة data: محلية)
  --block-host <s>     حجب موارد فرعية من مضيف بلاحقة s (قابل للتكرار)
  --allow-host <s>     سماح دائم بلاحقة مضيف s (يغلب الحجب؛ قابل للتكرار)
  --timeout-secs <N>   مهلة البدء/الاختبار الذاتي بالثواني (1..=600، افتراضي 30)
  --self-test          اختبار CI: بيئة WebView2 + تنقل data: + انتظار
                       NavigationCompleted بمهلة + فحص EME/DRM حقيقي
                       (Widevine/PlayReady عبر requestMediaKeySystemAccess
                       على أصل https افتراضي محلي، بلا محتوى محمي)
                       + PASS/FAIL وخروج ذاتي
  --eme-playback       مع --self-test: تشغيل محمي فعلي بمحتوى اختبار
                       Widevine الرسمي (Shaka/Sintel، شبكي) + فشل
                       مغلق بلا ترخيص؛ بوابة PASS إضافية
  --help               هذا النص

رموز الخروج: 0 نجاح/PASS، 1 فشل/FAIL، 2 WebView2 runtime غير متاح
(أو نظام غير ويندوز)، 64 خطأ وسائط.";

/// تحليل وسائط (بلا اسم البرنامج). الخطأ نص عربي واضح للسجل.
pub fn parse_args<I>(args: I) -> Result<Args, String>
where
    I: IntoIterator<Item = String>,
{
    let mut parsed = Args::default();
    let mut iter = args.into_iter();
    while let Some(arg) = iter.next() {
        // صيغة --flag=value أو --flag value، كلتاهما مقبولة.
        let (flag, inline_value) = match arg.split_once('=') {
            Some((flag, value)) if flag.starts_with("--") => {
                (flag.to_string(), Some(value.to_string()))
            }
            _ => (arg.clone(), None),
        };
        let mut take_value = |name: &str| -> Result<String, String> {
            match &inline_value {
                Some(value) if !value.is_empty() => Ok(value.clone()),
                Some(_) => Err(format!("قيمة فارغة بعد {name}=")),
                None => iter
                    .next()
                    .filter(|value| !value.is_empty())
                    .ok_or_else(|| format!("ينقص قيمة بعد {name}")),
            }
        };
        match flag.as_str() {
            "--help" | "-h" => parsed.help = true,
            "--self-test" => {
                if inline_value.is_some() {
                    return Err("--self-test لا يأخذ قيمة".to_string());
                }
                parsed.mode = Mode::SelfTest;
            }
            "--eme-playback" => {
                if inline_value.is_some() {
                    return Err("--eme-playback لا يأخذ قيمة".to_string());
                }
                parsed.eme_playback = true;
            }
            "--url" => {
                let url = take_value("--url")?;
                if parsed.url.is_some() {
                    return Err("--url مكرر؛ عنوان واحد فقط".to_string());
                }
                parsed.url = Some(url);
            }
            "--timeout-secs" => {
                let raw = take_value("--timeout-secs")?;
                let secs: u64 = raw
                    .parse()
                    .map_err(|_| format!("--timeout-secs ليس عددًا صحيحًا: {raw}"))?;
                if !(MIN_TIMEOUT_SECS..=MAX_TIMEOUT_SECS).contains(&secs) {
                    return Err(format!(
                        "--timeout-secs خارج النطاق {MIN_TIMEOUT_SECS}..={MAX_TIMEOUT_SECS}: {secs}"
                    ));
                }
                parsed.timeout_secs = secs;
            }
            "--block-host" => parsed
                .blocked_host_suffixes
                .push(take_value("--block-host")?),
            "--allow-host" => parsed
                .allowed_host_suffixes
                .push(take_value("--allow-host")?),
            _ if flag.starts_with('-') => {
                return Err(format!("وسيط غير معروف: {arg}"));
            }
            _ => {
                // عنوان موضعي واحد مقبول كاختصار لـ--url.
                if parsed.url.is_some() {
                    return Err(format!("عنوان زائد غير متوقع: {arg}"));
                }
                parsed.url = Some(arg);
            }
        }
    }
    if parsed.eme_playback && parsed.mode != Mode::SelfTest {
        return Err("--eme-playback مع --self-test فقط".to_string());
    }
    if parsed.mode == Mode::SelfTest && parsed.url.is_some() {
        return Err(
            "--self-test يتنقل دائمًا لصفحة data: المحلية؛ --url مرفوض معه حتى يبقى CI حتميًا بلا شبكة"
                .to_string(),
        );
    }
    Ok(parsed)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(list: &[&str]) -> Result<Args, String> {
        parse_args(list.iter().map(|s| s.to_string()))
    }

    #[test]
    fn defaults_are_local_page_and_run_mode() {
        let args = parse(&[]).unwrap();
        assert_eq!(args.mode, Mode::Run);
        assert_eq!(args.effective_url(), DEFAULT_URL);
        assert!(args.effective_url().starts_with("data:text/html"));
        assert_eq!(args.timeout_secs, DEFAULT_TIMEOUT_SECS);
        assert!(args.build_policy().is_empty());
    }

    #[test]
    fn self_test_uses_data_url_and_blocks_test_host() {
        let args = parse(&["--self-test", "--timeout-secs", "45"]).unwrap();
        assert_eq!(args.mode, Mode::SelfTest);
        assert_eq!(args.effective_url(), SELF_TEST_URL);
        assert_eq!(args.timeout_secs, 45);
        let policy = args.build_policy();
        assert_eq!(policy.blocked_host_suffixes(), [SELF_TEST_BLOCKED_HOST]);
    }

    #[test]
    fn url_forms_and_repeatable_host_rules() {
        let args = parse(&[
            "--url=https://example.com/",
            "--block-host",
            "tracker.example",
            "--block-host=ads.example",
            "--allow-host",
            "cdn.tracker.example",
        ])
        .unwrap();
        assert_eq!(args.effective_url(), "https://example.com/");
        assert_eq!(
            args.blocked_host_suffixes,
            ["tracker.example", "ads.example"]
        );
        assert_eq!(args.allowed_host_suffixes, ["cdn.tracker.example"]);

        let positional = parse(&["https://example.org/"]).unwrap();
        assert_eq!(positional.effective_url(), "https://example.org/");
    }

    #[test]
    fn rejects_unknown_duplicate_and_out_of_range() {
        assert!(parse(&["--nope"]).is_err());
        assert!(parse(&["--url"]).is_err());
        assert!(parse(&["--url="]).is_err());
        assert!(parse(&["--url", "a", "--url", "b"]).is_err());
        assert!(parse(&["https://a.example", "https://b.example"]).is_err());
        assert!(parse(&["--timeout-secs", "0"]).is_err());
        assert!(parse(&["--timeout-secs", "601"]).is_err());
        assert!(parse(&["--timeout-secs", "soon"]).is_err());
        assert!(parse(&["--self-test=yes"]).is_err());
        // الاختبار الذاتي لا يقبل عنوانًا خارجيًا أبدًا.
        assert!(parse(&["--self-test", "--url", "https://example.com"]).is_err());
        assert!(parse(&["--self-test", "https://example.com"]).is_err());
    }

    #[test]
    fn help_flag_parses() {
        assert!(parse(&["--help"]).unwrap().help);
        assert!(parse(&["-h"]).unwrap().help);
    }
}
