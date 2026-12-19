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

/// ملف صفحة فحص التشغيل المحمي داخل مجلد الـvirtual host.
pub const EME_PLAYBACK_FILE: &str = "eme-playback.html";

/// عنوان صفحة فحص التشغيل المحمي (نفس الأصل الافتراضي الآمن).
pub const EME_PLAYBACK_URL: &str = "https://onyx-selftest.invalid/eme-playback.html";

/// عنوان مستند صفحة التشغيل عند اكتمالها (إشارة المضيف).
pub const EME_PLAYBACK_DONE_TITLE: &str = "ONYX-EME-PLAYBACK-DONE";

/// محتوى اختبار Widevine الرسمي العلني من دروس Shaka Player
/// (مشروع Google): manifest ‏Sintel المشفر بـWidevine وخادم
/// تراخيص تجريبي بلا مصادقة، ونقطة `header_auth` نفسها بلا
/// ترويسة المصادقة للفشل المغلق (خطأ 6007 رسميًا في الدرس).
/// لا حسابات ولا محتوى تجاري ولا تجاوز حماية: ترخيص اختبار
/// يصدره خادم الدرس نفسه لمن يطلب، كما صُمم الدرس.
/// المصدر: https://shaka-project.github.io/shaka-player-release/docs/api/tutorial-license-server-auth.html
pub const EME_TEST_MANIFEST_URL: &str =
    "https://storage.googleapis.com/shaka-demo-assets/sintel-widevine/dash.mpd";
pub const EME_TEST_LICENSE_URL: &str = "https://cwip-shaka-proxy.appspot.com/no_auth";
pub const EME_TEST_LICENSE_DENIED_URL: &str = "https://cwip-shaka-proxy.appspot.com/header_auth";

/// مكتبة Shaka Player (Apache-2.0) من Google Hosted Libraries،
/// نسخة مثبتة. تُجلب شبكيًا وقت الفحص الاختياري فقط؛ الفحص
/// الافتراضي بلا شبكة لا يمسها.
pub const SHAKA_PLAYER_CDN_URL: &str =
    "https://ajax.googleapis.com/ajax/libs/shaka-player/4.7.0/shaka-player.compiled.js";

/// صفحة تشغيل محمي فعلي (اختيارية، شبكية): تشغّل محتوى
/// الاختبار الرسمي أعلاه بـMSE+EME، تقفز إلى 20ث (بعد الجزء
/// الواضح الذي يذكره الدرس: التشفير يبدأ بعد ~10ث) وتتحقق أن
/// الزمن يتقدم وإطارات مفكوكة تزيد هناك — أي فك تشفير فعلي
/// لا مجرد قبول نظام مفاتيح. ثم نفس المحتوى بخادم تراخيص
/// يرفض بلا مصادقة: يجب أن يفشل مغلقًا (خطأ ترخيص/لا تقدم/
/// لا إطارات جديدة في الجزء المشفر). النتيجة أسطر key=value
/// في `window.__onyxEmePlaybackResult` والعنوان يصبح
/// [`EME_PLAYBACK_DONE_TITLE`] دائمًا.
pub fn eme_playback_page_html() -> String {
    format!(
        r#"<!doctype html>
<html lang="en">
<head><meta charset="utf-8"><title>ONYX-EME-PLAYBACK</title>
<script src="{SHAKA_PLAYER_CDN_URL}"></script></head>
<body>
<h1>ONYX RUST win-host EME protected-playback probe</h1>
<p>Official Shaka/Widevine test content only (Sintel, no_auth licence),
then the same content with a licence endpoint that denies without auth.</p>
<video id="v1" muted autoplay playsinline width="640" height="360"></video>
<video id="v2" muted autoplay playsinline width="640" height="360"></video>
<script>
(function () {{
  var lines = ['onyx-eme-playback-v1'];
  function put(key, value) {{ lines.push(key + '=' + encodeURIComponent(String(value))); }}
  var finished = false;
  function finish() {{
    if (finished) return;
    finished = true;
    put('done', 'true');
    window.__onyxEmePlaybackResult = lines.join('\n');
    document.title = '{EME_PLAYBACK_DONE_TITLE}';
  }}
  setTimeout(function () {{ put('watchdog', 'true'); finish(); }}, 100000);
  function withTimeout(promise, ms, label) {{
    return Promise.race([promise, sleep(ms).then(function () {{ throw new Error(label); }})]);
  }}
  function sleep(ms) {{ return new Promise(function (r) {{ setTimeout(r, ms); }}); }}
  function frames(video) {{
    try {{
      var q = video.getVideoPlaybackQuality ? video.getVideoPlaybackQuality() : null;
      if (q && typeof q.totalVideoFrames === 'number') return q.totalVideoFrames;
    }} catch (e) {{}}
    return video.webkitDecodedFrameCount || 0;
  }}
  async function attempt(videoId, licenseUrl, seekTo, waitMs, prefix) {{
    var video = document.getElementById(videoId);
    video.muted = true;
    var player = new shaka.Player();
    var errorCode = '';
    player.addEventListener('error', function (event) {{
      if (event && event.detail && event.detail.code) errorCode = String(event.detail.code);
    }});
    player.configure({{
      drm: {{
        servers: {{ 'com.widevine.alpha': licenseUrl }},
        retryParameters: {{ maxAttempts: 2, timeout: 10000 }}
      }},
      manifest: {{ retryParameters: {{ maxAttempts: 2, timeout: 10000 }} }},
      streaming: {{ retryParameters: {{ maxAttempts: 2, timeout: 10000 }}, bufferingGoal: 10, rebufferingGoal: 2 }},
      abr: {{ defaultBandwidthEstimate: 400000, restrictions: {{ maxHeight: 360 }} }}
    }});
    var loadError = '';
    try {{
      await withTimeout(player.attach(video), 10000, 'attach-timeout');
      await withTimeout(player.load('{EME_TEST_MANIFEST_URL}'), 40000, 'load-timeout');
    }} catch (e) {{
      loadError = String(e && e.code ? e.code : (e && e.name ? e.name : 'load-error'));
      if (!errorCode && e && e.code) errorCode = String(e.code);
    }}
    put(prefix + '-load-error', loadError);
    var playError = '';
    if (!loadError) {{
      try {{ video.currentTime = seekTo; }} catch (e) {{}}
      var playPromise = video.play();
      if (playPromise && playPromise.catch) playPromise.catch(function (e) {{ playError = String(e && e.name ? e.name : 'play-error'); }});
    }}
    var framesEarly = -1;
    var start = Date.now();
    while (Date.now() - start < waitMs) {{
      if (framesEarly < 0 && video.currentTime >= seekTo + 1) framesEarly = frames(video);
      if (video.currentTime >= seekTo + 4) break;
      if (errorCode && prefix === 'denied') break;
      await sleep(500);
    }}
    if (framesEarly < 0) framesEarly = frames(video);
    put(prefix + '-play-error', playError);
    put(prefix + '-current-time', video.currentTime.toFixed(2));
    put(prefix + '-frames-early', framesEarly);
    put(prefix + '-frames-late', frames(video));
    put(prefix + '-paused', video.paused ? 'true' : 'false');
    put(prefix + '-ready-state', video.readyState);
    put(prefix + '-video-width', video.videoWidth);
    put(prefix + '-error-code', errorCode);
    try {{ video.pause(); }} catch (e) {{}}
    try {{ await withTimeout(player.destroy(), 3000, 'destroy-timeout'); }} catch (e) {{}}
  }}
  (async function () {{
    try {{
      put('secure-context', window.isSecureContext ? 'true' : 'false');
      put('shaka-loaded', (typeof shaka !== 'undefined' && shaka.Player) ? 'true' : 'false');
      if (typeof shaka === 'undefined' || !shaka.Player) {{ finish(); return; }}
      shaka.polyfill.installAll();
      put('shaka-version', shaka.Player.version || '');
      put('browser-supported', shaka.Player.isBrowserSupported() ? 'true' : 'false');
      await attempt('v1', '{EME_TEST_LICENSE_URL}', 20, 30000, 'play');
      await attempt('v2', '{EME_TEST_LICENSE_DENIED_URL}', 20, 20000, 'denied');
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

/// تقرير فحص التشغيل المحمي المحلَّل من نص الصفحة.
#[derive(Debug, Clone, PartialEq)]
pub struct EmePlaybackReport {
    pub secure_context: Option<bool>,
    pub shaka_loaded: Option<bool>,
    pub shaka_version: Option<String>,
    pub play_current_time: Option<f64>,
    pub play_frames_early: Option<u64>,
    pub play_frames_late: Option<u64>,
    pub play_error_code: Option<String>,
    pub play_load_error: Option<String>,
    pub denied_current_time: Option<f64>,
    pub denied_frames_early: Option<u64>,
    pub denied_frames_late: Option<u64>,
    pub denied_error_code: Option<String>,
    pub probe_error: Option<String>,
    pub done: bool,
    /// كل الأسطر الخام كما هي للسجل.
    pub raw_lines: Vec<String>,
}

impl EmePlaybackReport {
    /// تشغيل محمي مثبت: تقدم بعد القفز إلى الجزء المشفر (20ث)
    /// بأربع ثوانٍ على الأقل وإطارات مفكوكة زادت هناك.
    pub fn protected_playback_ok(&self) -> bool {
        match (
            self.play_current_time,
            self.play_frames_early,
            self.play_frames_late,
        ) {
            (Some(time), Some(early), Some(late)) => time >= 24.0 && late > early && early > 0,
            _ => false,
        }
    }

    /// فشل مغلق مثبت: خطأ ترخيص مبلغ (6007 في درس Shaka) أو
    /// لا تقدم ولا إطارات جديدة في الجزء المشفر بلا ترخيص.
    pub fn fail_closed_ok(&self) -> bool {
        if self.denied_error_code.as_deref() == Some("6007") {
            return true;
        }
        match (
            self.denied_current_time,
            self.denied_frames_early,
            self.denied_frames_late,
        ) {
            (Some(time), Some(early), Some(late)) => time < 24.0 && late <= early,
            _ => false,
        }
    }

    pub fn summary_lines(&self) -> Vec<String> {
        let mut lines = self.raw_lines.clone();
        lines.push(format!(
            "protected-playback-ok={} fail-closed-ok={} test-content=official-shaka-widevine-sintel",
            self.protected_playback_ok(),
            self.fail_closed_ok()
        ));
        lines
    }
}

/// تحليل نص نتيجة صفحة التشغيل. غياب الترويسة خطأ صريح.
pub fn parse_eme_playback_result(text: &str) -> Result<EmePlaybackReport, String> {
    let mut report = EmePlaybackReport {
        secure_context: None,
        shaka_loaded: None,
        shaka_version: None,
        play_current_time: None,
        play_frames_early: None,
        play_frames_late: None,
        play_error_code: None,
        play_load_error: None,
        denied_current_time: None,
        denied_frames_early: None,
        denied_frames_late: None,
        denied_error_code: None,
        probe_error: None,
        done: false,
        raw_lines: Vec::new(),
    };
    let mut header_seen = false;
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        if line == "onyx-eme-playback-v1" {
            header_seen = true;
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let value = percent_decode(value);
        report.raw_lines.push(format!("{key}={value}"));
        match key {
            "secure-context" => report.secure_context = Some(value == "true"),
            "shaka-loaded" => report.shaka_loaded = Some(value == "true"),
            "shaka-version" => report.shaka_version = Some(value),
            "play-current-time" => report.play_current_time = value.parse().ok(),
            "play-frames-early" => report.play_frames_early = value.parse().ok(),
            "play-frames-late" => report.play_frames_late = value.parse().ok(),
            "play-error-code" => report.play_error_code = Some(value),
            "play-load-error" => report.play_load_error = Some(value),
            "denied-current-time" => report.denied_current_time = value.parse().ok(),
            "denied-frames-early" => report.denied_frames_early = value.parse().ok(),
            "denied-frames-late" => report.denied_frames_late = value.parse().ok(),
            "denied-error-code" => report.denied_error_code = Some(value),
            "probe-error" => report.probe_error = Some(value),
            "done" => report.done = value == "true",
            _ => {}
        }
    }
    if !header_seen {
        return Err("eme playback result missing onyx-eme-playback-v1 header".to_string());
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
    #[test]
    fn playback_page_uses_official_test_content_and_denied_endpoint() {
        let page = eme_playback_page_html();
        assert!(page.contains(EME_TEST_MANIFEST_URL));
        assert!(page.contains(EME_TEST_LICENSE_URL));
        assert!(page.contains(EME_TEST_LICENSE_DENIED_URL));
        assert!(page.contains(SHAKA_PLAYER_CDN_URL));
        assert!(page.contains(EME_PLAYBACK_DONE_TITLE));
        assert!(EME_PLAYBACK_URL.starts_with("https://"));
    }

    #[test]
    fn parses_playback_and_fail_closed() {
        let text = "onyx-eme-playback-v1\nsecure-context=true\nshaka-loaded=true\n\
            play-current-time=24.50\nplay-frames-early=100\nplay-frames-late=220\n\
            denied-current-time=20.00\ndenied-frames-early=0\ndenied-frames-late=0\n\
            denied-error-code=6007\ndone=true";
        let report = parse_eme_playback_result(text).unwrap();
        assert!(report.protected_playback_ok());
        assert!(report.fail_closed_ok());
        // تقدم بلا إطارات جديدة لا يثبت فك تشفير.
        let stalled = parse_eme_playback_result(
            "onyx-eme-playback-v1\nplay-current-time=24.50\nplay-frames-early=100\nplay-frames-late=100\ndone=true",
        )
        .unwrap();
        assert!(!stalled.protected_playback_ok());
        assert!(parse_eme_playback_result("done=true").is_err());
    }
}
