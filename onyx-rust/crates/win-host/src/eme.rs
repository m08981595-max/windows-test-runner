//! فحص EME/DRM الحقيقي داخل WebView2 — منطق نقي قابل للاختبار
//! على أي نظام (صفحة الفحص وتحليل نتيجتها)، وتنفيذه الحي في
//! `host_windows` ضمن `--self-test`.
//!
//! السياق (قرار عبد الله 2026-12-19): DRM **مجاني فقط** — لا دفع
//! ولا التزام مدفوع ولا ترخيص Widevine مدفوع يُسعى إليه. البديلان
//! وحدهما: (2) قدرة منصة WebView2 المدمجة في الـruntime كما هي
//! إن وُجدت بلا مقابل/التزام علينا، أو (3) شحن معلن صراحة بلا
//! DRM. هذا الفحص يجرّب البديل الثاني فعليًا: صفحة محلية على أصل
//! `https` افتراضي (virtual host mapping، سياق آمن كما يشترط
//! EME) تستدعي `navigator.requestMediaKeySystemAccess` لأنظمة
//! المفاتيح أدناه، وإن نجح الوصول تنشئ `MediaKeys` فقط.
//!
//! حدود صريحة لا تُخفى:
//! - لا محتوى محمي ولا خادم تراخيص ولا `generateRequest` ولا
//!   تشغيل فعلي في هذا الفحص؛ نجاحه يثبت توفر نظام المفاتيح
//!   وإنشاء `MediaKeys` في الـruntime، لا تشغيل Netflix/غيره.
//!   قبول أي خدمة محتوى وحدود الجودة (L1/L3/robustness) قرارها
//!   وترخيصها، لا وعد من عندنا.
//! - لا CDM يُضمَّن أو يُجلب أو يُنسخ من عندنا؛ أي قدرة تظهر هنا
//!   ملك الـWebView2 runtime المثبت على الجهاز (Microsoft)،
//!   واستعمالها في منتج مشحون يحتاج تحقق شروط الـruntime بلا
//!   مقابل/التزام مدفوع قبل أي ادعاء شحن — الفحص وحده لا يمنح
//!   حقًا ولا يثبت شرطًا قانونيًا.
//! - `org.w3.clearkey` شاهد ضبط فقط: EME بلا DRM حقيقي، يفرّق
//!   «واجهة EME غائبة» عن «CDM غائب»، ولا يُحسب DRM أبدًا.

/// مضيف افتراضي لصفحة الفحص. `.invalid` محجوز رسميًا ولا يحل
/// شبكيًا أبدًا؛ المحتوى يأتي من مجلد محلي عبر
/// `SetVirtualHostNameToFolderMapping` في المضيف، والأصل
/// `https://` يعطي سياقًا آمنًا (`isSecureContext`) كما يشترط
/// EME — صفحة `data:` لا تكفي لذلك.
pub const EME_PROBE_HOST: &str = "onyx-selftest.invalid";

/// اسم ملف صفحة الفحص داخل مجلد الـvirtual host المؤقت.
pub const EME_PROBE_FILE: &str = "eme-probe.html";

/// عنوان صفحة الفحص الكامل (أصل https افتراضي، لا شبكة).
pub const EME_PROBE_URL: &str = "https://onyx-selftest.invalid/eme-probe.html";

/// عنوان مستند صفحة الفحص عند اكتمال الفحص (إشارة المضيف).
pub const EME_PROBE_DONE_TITLE: &str = "ONYX-EME-DONE";

/// أنظمة المفاتيح المفحوصة بالترتيب: Widevine وPlayReady كما
/// طلب عبد الله، وClearKey شاهد ضبط أخيرًا.
pub const EME_KEY_SYSTEMS: [&str; 3] = [
    "com.widevine.alpha",
    "com.microsoft.playready",
    "org.w3.clearkey",
];

/// هل نظام المفاتيح DRM حقيقي (لا شاهد ClearKey)؟
pub fn is_drm_key_system(key_system: &str) -> bool {
    matches!(key_system, "com.widevine.alpha" | "com.microsoft.playready")
}

/// إعلان الشحن بلا DRM (البديل الثالث) — نص عربي للمستخدم.
/// يُعرض حيث يُذكر DRM في الإعدادات/حول/عند طلب موقع محمي، ولا
/// يُخفى خلف ادعاء توافق. إن ثبتت قدرة WebView2 المجانية بشروطها
/// يُستبدل هذا الإعلان في بناء WebView2 وحده بوصف دقيق لها؛ بناء
/// CEF بلا ترخيص يبقى على هذا الإعلان حرفيًا.
pub const NO_DRM_SHIP_DECLARATION_AR: &str = "هذا الإصدار يُشحن بلا DRM: لا يتضمن Widevine ولا PlayReady ولا أي وحدة فك تشفير محتوى، ولن تُجلب أو تُثبَّت أي وحدة كهذه. المواقع والخدمات التي تشترط DRM لتشغيل محتوى محمي (مثل بعض خدمات البث) لن تشغّل ذلك المحتوى هنا، وستظهر رسالة الخدمة نفسها بذلك. هذا قرار معلن لا نقص مخفي: لا ندفع مقابل ترخيص DRM ولا نلتزم به.";

/// نفس الإعلان بالإنجليزية (واجهة المنتج/صفحات التنزيل).
pub const NO_DRM_SHIP_DECLARATION_EN: &str = "This build ships without DRM: it includes no Widevine, no PlayReady, and no content decryption module, and none will be downloaded or installed. Sites and services that require DRM for protected content (such as some streaming services) will not play that content here and will show their own message saying so. This is a declared decision, not a hidden gap: we do not pay for, or commit to, a DRM licence.";

/// صفحة فحص EME المحلية (HTML+JS، بلا أي مورد خارجي).
///
/// السكربت يفحص كل نظام مفاتيح بـ`requestMediaKeySystemAccess`
/// مع بدائل إعداد متدرجة (فيديو+صوت، صوت، حد أدنى)، وإن قُبل
/// يقرأ `getConfiguration()` وينشئ `MediaKeys` (`createMediaKeys`)
/// دون أي جلسة/طلب ترخيص/محتوى. النتيجة نص أسطر `key=value`
/// بقيم مرمزة `encodeURIComponent` في `window.__onyxEmeResult`،
/// وعنوان المستند يصبح [`EME_PROBE_DONE_TITLE`] عند الانتهاء
/// نجاحًا أو فشلًا، حتى لا يعلّق المضيف أبدًا بلا إشارة.
pub fn eme_probe_page_html() -> String {
    let systems = EME_KEY_SYSTEMS
        .iter()
        .map(|system| format!("'{system}'"))
        .collect::<Vec<_>>()
        .join(", ");
    format!(
        r#"<!doctype html>
<html lang="en">
<head><meta charset="utf-8"><title>ONYX-EME-PROBE</title></head>
<body>
<h1>ONYX RUST win-host EME probe</h1>
<p>Local probe only: requestMediaKeySystemAccess + createMediaKeys.
No protected content, no licence server, no playback.</p>
<script>
(function () {{
  var lines = ['onyx-eme-v1'];
  function put(key, value) {{
    lines.push(key + '=' + encodeURIComponent(String(value)));
  }}
  function finish() {{
    put('done', 'true');
    window.__onyxEmeResult = lines.join('\n');
    document.title = '{EME_PROBE_DONE_TITLE}';
  }}
  var configs = [
    {{
      initDataTypes: ['cenc'],
      audioCapabilities: [{{ contentType: 'audio/mp4; codecs="mp4a.40.2"' }}],
      videoCapabilities: [{{ contentType: 'video/mp4; codecs="avc1.640028"' }}],
      sessionTypes: ['temporary'],
      distinctiveIdentifier: 'optional',
      persistentState: 'optional'
    }},
    {{
      initDataTypes: ['cenc'],
      audioCapabilities: [{{ contentType: 'audio/mp4; codecs="mp4a.40.2"' }}],
      sessionTypes: ['temporary']
    }},
    {{ initDataTypes: ['cenc'] }}
  ];
  function describeConfig(cfg) {{
    if (!cfg) return '';
    function caps(list) {{
      return (list || []).map(function (c) {{
        return c.contentType + (c.robustness ? ' robustness=' + c.robustness : '');
      }}).join('; ');
    }}
    return 'init=' + (cfg.initDataTypes || []).join(',')
      + ' sessions=' + (cfg.sessionTypes || []).join(',')
      + ' distinctive=' + (cfg.distinctiveIdentifier || '')
      + ' persistent=' + (cfg.persistentState || '')
      + ' audio=[' + caps(cfg.audioCapabilities) + ']'
      + ' video=[' + caps(cfg.videoCapabilities) + ']';
  }}
  async function probe(keySystem) {{
    try {{
      var access = await navigator.requestMediaKeySystemAccess(keySystem, configs);
      var cfg = '';
      try {{ cfg = describeConfig(access.getConfiguration()); }} catch (e) {{ cfg = 'getConfiguration-error:' + e.name; }}
      var mediaKeys = 'not-tried';
      try {{
        await access.createMediaKeys();
        mediaKeys = 'ok';
      }} catch (e) {{
        mediaKeys = 'error:' + e.name + ':' + String(e.message || '').slice(0, 160);
      }}
      put('key-system', keySystem + ' status=supported create-media-keys=' + mediaKeys + ' config=' + cfg);
    }} catch (e) {{
      var status = (e && e.name === 'NotSupportedError') ? 'unsupported' : 'error';
      put('key-system', keySystem + ' status=' + status
        + ' error-name=' + (e ? e.name : 'unknown')
        + ' error-message=' + String(e && e.message ? e.message : '').slice(0, 200));
    }}
  }}
  (async function () {{
    try {{
      put('secure-context', window.isSecureContext ? 'true' : 'false');
      put('eme-api', (navigator && navigator.requestMediaKeySystemAccess) ? 'true' : 'false');
      put('user-agent', navigator.userAgent || '');
      if (!navigator.requestMediaKeySystemAccess) {{
        finish();
        return;
      }}
      var systems = [{systems}];
      for (var i = 0; i < systems.length; i++) {{
        await probe(systems[i]);
      }}
    }} catch (e) {{
      put('probe-error', (e ? e.name : 'unknown') + ':' + String(e && e.message ? e.message : '').slice(0, 200));
    }}
    finish();
  }})();
}})();
</script>
</body>
</html>
"#
    )
}

/// حالة نظام مفاتيح واحد كما أبلغتها الصفحة.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeySystemStatus {
    /// قُبل `requestMediaKeySystemAccess` (انظر `create_media_keys`).
    Supported,
    /// رُفض بـ`NotSupportedError`: النظام غير متاح في الـruntime.
    Unsupported,
    /// خطأ آخر (الاسم/الرسالة في النتيجة).
    Error,
    /// قيمة لم نفهمها — تُحفظ حرفيًا ولا تُجمَّل.
    Unknown(String),
}

impl KeySystemStatus {
    pub fn as_str(&self) -> &str {
        match self {
            Self::Supported => "supported",
            Self::Unsupported => "unsupported",
            Self::Error => "error",
            Self::Unknown(raw) => raw.as_str(),
        }
    }
}

/// نتيجة نظام مفاتيح واحد.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeySystemResult {
    pub key_system: String,
    pub status: KeySystemStatus,
    /// `ok` / `error:<name>:<message>` / `not-tried` إن أُبلغت.
    pub create_media_keys: Option<String>,
    pub error_name: Option<String>,
    pub error_message: Option<String>,
    /// وصف الإعداد المقبول (`getConfiguration`) إن أُبلغ.
    pub configuration: Option<String>,
    /// السطر الخام كاملًا للسجل (لا إعادة صياغة تخفي شيئًا).
    pub raw: String,
}

/// تقرير فحص EME المحلَّل من نص الصفحة.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmeProbeReport {
    pub secure_context: Option<bool>,
    pub eme_api: Option<bool>,
    pub user_agent: Option<String>,
    pub systems: Vec<KeySystemResult>,
    pub probe_error: Option<String>,
    pub done: bool,
}

impl EmeProbeReport {
    /// أنظمة DRM الحقيقية المدعومة (ClearKey لا يُحسب أبدًا).
    pub fn supported_drm_systems(&self) -> Vec<&str> {
        self.systems
            .iter()
            .filter(|result| {
                is_drm_key_system(&result.key_system) && result.status == KeySystemStatus::Supported
            })
            .map(|result| result.key_system.as_str())
            .collect()
    }

    /// أسطر سجل المضيف: كل نتيجة كما هي + حكم صريح بلا ادعاء
    /// تشغيل محتوى محمي (لم يُختبر) وبلا ادعاء ترخيص.
    pub fn summary_lines(&self) -> Vec<String> {
        let mut lines = vec![format!(
            "secure-context={} eme-api={} done={}",
            opt_bool(self.secure_context),
            opt_bool(self.eme_api),
            self.done
        )];
        if let Some(user_agent) = &self.user_agent {
            lines.push(format!("user-agent={user_agent}"));
        }
        for result in &self.systems {
            lines.push(format!("key-system {}", result.raw));
        }
        if let Some(error) = &self.probe_error {
            lines.push(format!("probe-error={error}"));
        }
        let supported = self.supported_drm_systems();
        lines.push(format!(
            "drm-key-systems-supported={} protected-playback-tested=no licence-claimed=no",
            if supported.is_empty() {
                "none".to_string()
            } else {
                supported.join(",")
            }
        ));
        lines
    }
}

fn opt_bool(value: Option<bool>) -> &'static str {
    match value {
        Some(true) => "true",
        Some(false) => "false",
        None => "unknown",
    }
}

/// فك ترميز `encodeURIComponent` (percent-encoding) بلا مكتبة.
/// ترميز فاسد يُبقى كما هو في ذلك الموضع، لا يُسقط التقرير كله.
fn percent_decode(raw: &str) -> String {
    let bytes = raw.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let decoded = if bytes[i] == b'%' && i + 2 < bytes.len() {
            match (hex_val(bytes[i + 1]), hex_val(bytes[i + 2])) {
                (Some(hi), Some(lo)) => Some(hi * 16 + lo),
                _ => None,
            }
        } else {
            None
        };
        if let Some(byte) = decoded {
            out.push(byte);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex_val(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

/// فك نتيجة `ExecuteScript`: الـruntime يعيد القيمة JSON، فنصنا
/// يصل نصًا JSON مرمّزًا (`"onyx-eme-v1\n..."`). إن لم يكن نص
/// JSON أُعيد كما هو (سجل صادق بدل تخمين).
pub fn decode_execute_script_string(raw: &str) -> String {
    let trimmed = raw.trim();
    let Some(inner) = trimmed
        .strip_prefix('"')
        .and_then(|rest| rest.strip_suffix('"'))
    else {
        return trimmed.to_string();
    };
    let mut out = String::with_capacity(inner.len());
    let mut chars = inner.chars();
    while let Some(ch) = chars.next() {
        if ch != '\\' {
            out.push(ch);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\n'),
            Some('r') => out.push('\r'),
            Some('t') => out.push('\t'),
            Some('"') => out.push('"'),
            Some('\\') => out.push('\\'),
            Some('/') => out.push('/'),
            Some('u') => {
                let hex: String = chars.by_ref().take(4).collect();
                match u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32) {
                    Some(decoded) => out.push(decoded),
                    None => {
                        out.push_str("\\u");
                        out.push_str(&hex);
                    }
                }
            }
            Some(other) => {
                out.push('\\');
                out.push(other);
            }
            None => out.push('\\'),
        }
    }
    out
}

fn field<'a>(raw: &'a str, name: &str) -> Option<&'a str> {
    // حقول السطر مفصولة بمسافة بصيغة name=value، وقيمة config=
    // أخيرة وقد تحوي مسافات، فتؤخذ حتى نهاية السطر.
    let marker = format!(" {name}=");
    let start = raw.find(&marker)? + marker.len();
    let rest = &raw[start..];
    if name == "config" {
        return Some(rest.trim());
    }
    // error-message قد تحوي مسافات لكنها أخيرة في سطر الخطأ.
    if name == "error-message" {
        return Some(rest.trim());
    }
    Some(rest.split(' ').next().unwrap_or("").trim())
}

/// تحليل نص نتيجة الصفحة. غياب ترويسة `onyx-eme-v1` أو أي نظام
/// مفاتيح خطأ صريح (فحص لم يكتمل)، لا تقرير فارغ يبدو ناجحًا.
pub fn parse_eme_probe_result(text: &str) -> Result<EmeProbeReport, String> {
    let mut report = EmeProbeReport {
        secure_context: None,
        eme_api: None,
        user_agent: None,
        systems: Vec::new(),
        probe_error: None,
        done: false,
    };
    let mut header_seen = false;
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        if line == "onyx-eme-v1" {
            header_seen = true;
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let value = percent_decode(value);
        match key {
            "secure-context" => report.secure_context = Some(value == "true"),
            "eme-api" => report.eme_api = Some(value == "true"),
            "user-agent" => report.user_agent = Some(value),
            "probe-error" => report.probe_error = Some(value),
            "done" => report.done = value == "true",
            "key-system" => {
                let key_system = value.split(' ').next().unwrap_or("").to_string();
                let status = match field(&value, "status") {
                    Some("supported") => KeySystemStatus::Supported,
                    Some("unsupported") => KeySystemStatus::Unsupported,
                    Some("error") => KeySystemStatus::Error,
                    Some(other) => KeySystemStatus::Unknown(other.to_string()),
                    None => KeySystemStatus::Unknown("missing".to_string()),
                };
                report.systems.push(KeySystemResult {
                    key_system,
                    status,
                    create_media_keys: field(&value, "create-media-keys").map(str::to_string),
                    error_name: field(&value, "error-name").map(str::to_string),
                    error_message: field(&value, "error-message").map(str::to_string),
                    configuration: field(&value, "config").map(str::to_string),
                    raw: value,
                });
            }
            _ => {}
        }
    }
    if !header_seen {
        return Err("eme probe result missing onyx-eme-v1 header".to_string());
    }
    if report.systems.is_empty() && report.eme_api != Some(false) {
        return Err("eme probe result has no key-system lines".to_string());
    }
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn probe_page_is_local_and_probes_both_drm_systems_plus_clearkey_control() {
        let page = eme_probe_page_html();
        for system in EME_KEY_SYSTEMS {
            assert!(page.contains(system), "{system}");
        }
        assert!(page.contains("requestMediaKeySystemAccess"));
        assert!(page.contains("createMediaKeys"));
        assert!(page.contains(EME_PROBE_DONE_TITLE));
        // لا شبكة ولا محتوى ولا طلب ترخيص في صفحة الفحص.
        assert!(!page.contains("http://"));
        assert!(!page.contains("https://"));
        assert!(!page.contains("generateRequest"));
        assert!(!page.contains("fetch("));
        assert!(EME_PROBE_URL.starts_with("https://"));
        assert!(EME_PROBE_URL.contains(EME_PROBE_HOST));
    }

    #[test]
    fn parses_supported_and_unsupported_without_counting_clearkey_as_drm() {
        // نص كما تنتجه الصفحة (قيم مرمزة encodeURIComponent).
        let text = "onyx-eme-v1\n\
            secure-context=true\n\
            eme-api=true\n\
            user-agent=Mozilla%2F5.0%20Edg%2F158.0\n\
            key-system=com.widevine.alpha%20status%3Dunsupported%20error-name%3DNotSupportedError%20error-message%3DUnsupported%20keySystem\n\
            key-system=com.microsoft.playready%20status%3Dsupported%20create-media-keys%3Dok%20config%3Dinit%3Dcenc%20sessions%3Dtemporary\n\
            key-system=org.w3.clearkey%20status%3Dsupported%20create-media-keys%3Dok%20config%3Dinit%3Dcenc\n\
            done=true";
        let report = parse_eme_probe_result(text).unwrap();
        assert_eq!(report.secure_context, Some(true));
        assert_eq!(report.eme_api, Some(true));
        assert!(report.done);
        assert_eq!(report.systems.len(), 3);
        assert_eq!(report.systems[0].status, KeySystemStatus::Unsupported);
        assert_eq!(
            report.systems[0].error_name.as_deref(),
            Some("NotSupportedError")
        );
        assert_eq!(report.systems[1].status, KeySystemStatus::Supported);
        assert_eq!(report.systems[1].create_media_keys.as_deref(), Some("ok"));
        // ClearKey مدعوم لكنه ليس DRM؛ المدعوم DRM هو PlayReady وحده.
        assert_eq!(report.supported_drm_systems(), ["com.microsoft.playready"]);
        let summary = report.summary_lines().join("\n");
        assert!(summary.contains("protected-playback-tested=no"));
        assert!(summary.contains("licence-claimed=no"));
    }

    #[test]
    fn parses_none_supported_as_explicit_none() {
        let text = "onyx-eme-v1\nsecure-context=true\neme-api=true\n\
            key-system=com.widevine.alpha%20status%3Dunsupported%20error-name%3DNotSupportedError%20error-message%3Dno\n\
            key-system=com.microsoft.playready%20status%3Dunsupported%20error-name%3DNotSupportedError%20error-message%3Dno\n\
            done=true";
        let report = parse_eme_probe_result(text).unwrap();
        assert!(report.supported_drm_systems().is_empty());
        assert!(report
            .summary_lines()
            .iter()
            .any(|line| line.contains("drm-key-systems-supported=none")));
    }

    #[test]
    fn rejects_missing_header_and_empty_systems() {
        assert!(parse_eme_probe_result("").is_err());
        assert!(parse_eme_probe_result("secure-context=true\ndone=true").is_err());
        assert!(parse_eme_probe_result("onyx-eme-v1\ndone=true").is_err());
        // غياب واجهة EME نفسه نتيجة صريحة لا خطأ تحليل.
        let report =
            parse_eme_probe_result("onyx-eme-v1\nsecure-context=false\neme-api=false\ndone=true")
                .unwrap();
        assert_eq!(report.eme_api, Some(false));
        assert!(report.systems.is_empty());
    }

    #[test]
    fn decodes_execute_script_json_string() {
        let raw = r#""onyx-eme-v1\nsecure-context=true\ndone=true""#;
        assert_eq!(
            decode_execute_script_string(raw),
            "onyx-eme-v1\nsecure-context=true\ndone=true"
        );
        assert_eq!(decode_execute_script_string("null"), "null");
        assert_eq!(decode_execute_script_string(r#""""#), "");
    }

    #[test]
    fn no_drm_declaration_is_explicit_in_both_languages() {
        assert!(NO_DRM_SHIP_DECLARATION_AR.contains("بلا DRM"));
        assert!(NO_DRM_SHIP_DECLARATION_AR.contains("لا ندفع"));
        assert!(NO_DRM_SHIP_DECLARATION_EN.contains("without DRM"));
        assert!(NO_DRM_SHIP_DECLARATION_EN.contains("do not pay"));
        assert!(is_drm_key_system("com.widevine.alpha"));
        assert!(is_drm_key_system("com.microsoft.playready"));
        assert!(!is_drm_key_system("org.w3.clearkey"));
    }
}
