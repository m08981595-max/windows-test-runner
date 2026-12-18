//! مرحلة 5 — إضافات unpacked: إدارة وتفعيل ما أمكن على CEF.
//!
//! الدراسة (بند 23): نظام إضافات Brave هو نظام Chromium
//! ‏(MV2/MV3) بتخصيص Brave في `browser/extensions` و
//! `components/brave_extension`؛ التثبيت من المتجر و
//! unpacked من وضع المطور، ولكل إضافة manifest بأذونات
//! وcontent scripts وbackground/service worker ونافذة.
//!
//! عائق CEF الموثق: CEF Alloy لا واجهة إضافات له (لا
//! هيدرز CefExtension في توزيعة CEF 158 المحلية، وواجهة
//! Alloy مهجورة كما في خطة النواة §1.1)؛ فلا background
//! ولا service worker ولا chrome.* APIs ولا نافذة إضافة
//! عندنا الآن. ما نفعّله فعليًا بأقل: تسجيل unpacked من
//! مجلد، تحقق manifest، عرض أذوناتها، تفعيل/تعطيل/حذف،
//! وحقن content scripts المطابقة لرابط الصفحة مبكرًا
//! (نفس مسار حقن Shields) — إضافة حجب/تعديل صفحة تعمل
//! جزئيًا، وإضافة تعتمد chrome.* لا تعمل؛ عيب مرقم صريح.

//! ربط C6-DATA: تصنيف معرّفات الإضافات وحارس مسح
//! القائمة الخبيثة وجدول ميزات Brave API من جسر
//! `onyx-rust-extensions::shell_bridge`، وقرار تعطيل
//! تحديث المكونات من جسر `onyx-rust-updater::shell_bridge`
//! — بدل معاملة كل معرّف كإضافة مستخدم (MERGE2 §2.5).
//! الاعتماديات الدقيقة للمنسق في `docs/TEAM6-DATA-AR.md`.

use onyx_rust_extensions::shell_bridge::{
    brave_api_feature_on_channel, classify_extension_id, is_builtin_component_id,
    malware_sweep_should_run,
};
use serde_json::Value;
use sha2::{Digest, Sha256};

/// تصنيف معرّف إضافة بجداول الأصل وحارس مسح الخبيثة
/// وميزات Brave API، من جسر extensions المترجم.
pub use onyx_rust_extensions::shell_bridge::{brave_api_feature, ExtensionIdClass};
/// اسم switch السماح بتحديث المكونات كما الأصل، من
/// جسر updater؛ فحصه في سطر الأوامر عند المضيف.
pub use onyx_rust_updater::shell_bridge::ALLOW_BRAVE_COMPONENT_UPDATE_SWITCH;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContentScript {
    pub matches: Vec<String>,
    pub exclude_matches: Vec<String>,
    pub js_files: Vec<String>,
    pub css_files: Vec<String>,
    pub run_at: String,
    pub all_frames: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtensionInfo {
    pub id: String,
    pub name: String,
    pub version: String,
    pub manifest_version: u64,
    pub description: String,
    pub permissions: Vec<String>,
    pub host_permissions: Vec<String>,
    pub content_scripts: Vec<ContentScript>,
    pub has_background: bool,
    pub has_popup: bool,
    pub path: String,
    pub enabled: bool,
    /// بصمة manifest وقت الموافقة؛ تغييره يعطّل حتى إعادة موافقة.
    pub manifest_hash: String,
}

impl ExtensionInfo {
    /// تصنيف معرّفها بجداول الأصل عبر الجسر.
    pub fn id_class(&self) -> ExtensionIdClass {
        classify_extension_id(&self.id)
    }
    /// مكوّن مدمج (Brave/CRLSet/Translate) لا يملكه
    /// المستخدم: لا حذف ولا تعطيل من واجهة الإضافات.
    pub fn is_builtin_component(&self) -> bool {
        is_builtin_component_id(&self.id)
    }
}

/// ميزات Brave API التي تطلبها الإضافة في أذوناتها
/// ولها متغير على هذه القناة بجدول الأصل — ليعرف
/// المستخدم/الواجهة أنها ميزات Brave خاصة لا chrome.*
/// عامة قبل ادعاء دعمها. التنفيذ الفعلي لهذه الـAPIs
/// غير موجود عندنا بعد (عائق CEF أعلى الملف).
pub fn brave_api_permissions(ext: &ExtensionInfo, channel: &str) -> Vec<String> {
    ext.permissions
        .iter()
        .filter(|p| brave_api_feature_on_channel(p, channel))
        .cloned()
        .collect()
}

/// هل يجوز تشغيل تحديث المكونات؟ قرار الأصل عبر جسر
/// updater: التعطيل يبقى إلا إن حضر switch السماح
/// ([`ALLOW_BRAVE_COMPONENT_UPDATE_SWITCH`]). جلب
/// المكونات نفسه يحتاج مقابلًا عندنا (بند 6).
pub fn component_update_may_run(
    is_component_update_disabled: bool,
    allow_switch_present: bool,
) -> bool {
    !onyx_rust_updater::shell_bridge::component_update_disabled(
        is_component_update_disabled,
        allow_switch_present,
    )
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExtensionError {
    BadManifest(String),
    UnsupportedManifestVersion(u64),
    MissingName,
    /// معرّف مكوّن مدمج (Brave/CRLSet/Translate): رُفض
    /// التثبيت في سجل unpacked ولم يدخل السجل أصلًا.
    /// خطأ صريح حتى لا تعلن الواجهة نجاحًا كاذبًا
    /// (REV-LINK LINK-07).
    BuiltinComponent,
}

/// معرّف إضافة unpacked كما Chromium: SHA-256 للمسار،
/// أول 16 بايت تتحول حروف a-p.
pub fn unpacked_id(path: &str) -> String {
    let digest = Sha256::digest(path.as_bytes());
    digest[..16]
        .iter()
        .flat_map(|b| [b'a' + (b >> 4), b'a' + (b & 0xf)])
        .map(|c| c as char)
        .collect()
}

fn string_list(v: Option<&Value>) -> Vec<String> {
    v.and_then(|x| x.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|x| x.as_str().map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default()
}

/// تحليل manifest.json والتحقق منه. أسماء __MSG_..__ تبقى
/// كما هي (لا locales بعد — عيب موثق).
pub fn parse_manifest(json_text: &str, path: &str) -> Result<ExtensionInfo, ExtensionError> {
    let v: Value =
        serde_json::from_str(json_text).map_err(|e| ExtensionError::BadManifest(e.to_string()))?;
    let manifest_version = v
        .get("manifest_version")
        .and_then(|x| x.as_u64())
        .unwrap_or(0);
    if manifest_version != 2 && manifest_version != 3 {
        return Err(ExtensionError::UnsupportedManifestVersion(manifest_version));
    }
    let name = v
        .get("name")
        .and_then(|x| x.as_str())
        .filter(|s| !s.is_empty())
        .ok_or(ExtensionError::MissingName)?
        .to_string();
    let mut content_scripts = Vec::new();
    if let Some(arr) = v.get("content_scripts").and_then(|x| x.as_array()) {
        for cs in arr {
            content_scripts.push(ContentScript {
                matches: string_list(cs.get("matches")),
                exclude_matches: string_list(cs.get("exclude_matches")),
                js_files: string_list(cs.get("js")),
                css_files: string_list(cs.get("css")),
                run_at: cs
                    .get("run_at")
                    .and_then(|x| x.as_str())
                    .unwrap_or("document_idle")
                    .to_string(),
                all_frames: cs
                    .get("all_frames")
                    .and_then(|x| x.as_bool())
                    .unwrap_or(false),
            });
        }
    }
    // MV2: أذونات مضيف داخل permissions؛ MV3 منفصلة.
    let mut permissions = string_list(v.get("permissions"));
    let mut host_permissions = string_list(v.get("host_permissions"));
    if manifest_version == 2 {
        let (hosts, perms): (Vec<_>, Vec<_>) = permissions
            .into_iter()
            .partition(|p| p.contains("://") || p == "<all_urls>");
        host_permissions = hosts;
        permissions = perms;
    }
    let canonical_path = std::fs::canonicalize(path)
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_else(|_| path.to_string());
    Ok(ExtensionInfo {
        id: unpacked_id(&canonical_path),
        name,
        version: v
            .get("version")
            .and_then(|x| x.as_str())
            .unwrap_or("0")
            .to_string(),
        manifest_version,
        description: v
            .get("description")
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .to_string(),
        permissions,
        host_permissions,
        content_scripts,
        has_background: v.get("background").is_some(),
        has_popup: v
            .get("action")
            .and_then(|a| a.get("default_popup"))
            .is_some()
            || v.get("browser_action")
                .and_then(|a| a.get("default_popup"))
                .is_some(),
        path: canonical_path,
        enabled: true,
        manifest_hash: Sha256::digest(json_text.as_bytes())
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect(),
    })
}

/// مطابقة نمط Chrome match pattern ‏(scheme://host/path).
pub fn match_pattern_matches(pattern: &str, url: &str) -> bool {
    if pattern == "<all_urls>" {
        return url.starts_with("http://") || url.starts_with("https://");
    }
    let Some((pscheme, prest)) = pattern.split_once("://") else {
        return false;
    };
    let Some((uscheme, urest)) = url.split_once("://") else {
        return false;
    };
    if pscheme != "*" && pscheme != uscheme {
        return false;
    }
    if pscheme == "*" && uscheme != "http" && uscheme != "https" {
        return false;
    }
    let (phost, ppath) = match prest.split_once('/') {
        Some((h, p)) => (h, format!("/{p}")),
        None => (prest, "/*".to_string()),
    };
    let (uhostport, upath) = match urest.split_once('/') {
        Some((h, p)) => (h, format!("/{p}")),
        None => (urest, "/".to_string()),
    };
    let phost = phost.split(':').next().unwrap_or("");
    let uhost = uhostport.split(':').next().unwrap_or("");
    let host_ok = if phost == "*" {
        true
    } else if let Some(domain) = phost.strip_prefix("*.") {
        uhost == domain || uhost.ends_with(&format!(".{domain}"))
    } else {
        uhost.eq_ignore_ascii_case(phost)
    };
    if !host_ok {
        return false;
    }
    // المسار بلا query/fragment، و* أي موضع (glob بسيط).
    let upath = upath.split(['?', '#']).next().unwrap_or("/");
    glob_match(&ppath, upath)
}

fn glob_match(pattern: &str, text: &str) -> bool {
    // مطابقة * متكررة بلا تراجع أسي (خوارزمية نجمتين).
    let p: Vec<char> = pattern.chars().collect();
    let t: Vec<char> = text.chars().collect();
    let (mut pi, mut ti) = (0usize, 0usize);
    let (mut star, mut mark) = (usize::MAX, 0usize);
    while ti < t.len() {
        if pi < p.len() && p[pi] == t[ti] {
            pi += 1;
            ti += 1;
        } else if pi < p.len() && p[pi] == '*' {
            star = pi;
            mark = ti;
            pi += 1;
        } else if star != usize::MAX {
            pi = star + 1;
            mark += 1;
            ti = mark;
        } else {
            return false;
        }
    }
    while pi < p.len() && p[pi] == '*' {
        pi += 1;
    }
    pi == p.len()
}

/// أذونات حساسة تُعرض للمستخدم قبل التفعيل.
pub fn sensitive_permissions(ext: &ExtensionInfo) -> Vec<String> {
    let mut out: Vec<String> = ext
        .permissions
        .iter()
        .filter(|p| {
            matches!(
                p.as_str(),
                "tabs"
                    | "scripting"
                    | "webNavigation"
                    | "declarativeNetRequest"
                    | "declarativeNetRequestWithHostAccess"
                    | "management"
                    | "contentSettings"
                    | "browsingData"
                    | "topSites"
                    | "sessions"
                    | "identity"
                    | "webRequest"
                    | "webRequestBlocking"
                    | "cookies"
                    | "history"
                    | "bookmarks"
                    | "downloads"
                    | "clipboardRead"
                    | "debugger"
                    | "nativeMessaging"
                    | "proxy"
                    | "privacy"
            )
        })
        .cloned()
        .collect();
    if ext
        .host_permissions
        .iter()
        .any(|h| h == "<all_urls>" || h == "*://*/*")
        || ext.content_scripts.iter().any(|cs| {
            cs.matches
                .iter()
                .any(|m| m == "<all_urls>" || m == "*://*/*")
        })
    {
        out.push("all_sites".to_string());
    }
    out
}

#[derive(Debug, Default, Clone)]
pub struct ExtensionRegistry {
    pub items: Vec<ExtensionInfo>,
}
impl ExtensionRegistry {
    /// تثبيت unpacked: نفس المسار يُستبدل (إعادة تحميل).
    /// معرّف مكوّن مدمج يُرفض بـ[`ExtensionError::
    /// BuiltinComponent`]: ليس إضافة مستخدم ولا يدخل
    /// سجل unpacked أصلًا (MERGE2 §5.4). الرفض معلن
    /// في النتيجة لا مبتلع (REV-LINK LINK-07): على
    /// الواجهة أن تعلن الرفض لا «ثُبّتت»؛ تجاهل
    /// النتيجة تحذير مترجم عند المستدعي.
    pub fn install(&mut self, ext: ExtensionInfo) -> Result<(), ExtensionError> {
        if ext.is_builtin_component() {
            return Err(ExtensionError::BuiltinComponent);
        }
        self.items.retain(|e| e.id != ext.id);
        self.items.push(ext);
        Ok(())
    }
    /// كـ[`Self::install`] بقيمة منطقية للمستدعين
    /// القائمين؛ الجديد يستعمل `install` لسبب الرفض.
    pub fn install_checked(&mut self, ext: ExtensionInfo) -> bool {
        self.install(ext).is_ok()
    }
    pub fn set_enabled(&mut self, id: &str, enabled: bool) -> bool {
        if is_builtin_component_id(id) {
            return false;
        }
        match self.items.iter_mut().find(|e| e.id == id) {
            Some(e) => {
                e.enabled = enabled;
                true
            }
            None => false,
        }
    }
    pub fn remove(&mut self, id: &str) -> bool {
        if is_builtin_component_id(id) {
            return false;
        }
        let n = self.items.len();
        self.items.retain(|e| e.id != id);
        self.items.len() != n
    }
    /// مسح قائمة خبيثة محدّثة: لا يعمل إلا بحارس الأصل
    /// عبر الجسر (قاعدة Safe Browsing جاهزة وخدمة
    /// إضافات حاضرة)، وإلا أُعيد تفعيل المحظور نفسه.
    /// عند العمل يعطّل المثبتة المدرجة (غير المدمجة)
    /// ويعيد معرّفات ما عُطّل فعلًا. جلب القائمة نفسه
    /// خدمة تحتاج مقابلًا عندنا (بند 6).
    pub fn sweep_malware_blocklist(
        &mut self,
        safe_browsing_database_ready: bool,
        extension_service_present: bool,
        blocklisted_ids: &[String],
    ) -> Vec<String> {
        if !malware_sweep_should_run(safe_browsing_database_ready, extension_service_present) {
            return Vec::new();
        }
        let mut disabled = Vec::new();
        for ext in self.items.iter_mut() {
            if ext.enabled
                && !ext.is_builtin_component()
                && blocklisted_ids.iter().any(|id| id == &ext.id)
            {
                ext.enabled = false;
                disabled.push(ext.id.clone());
            }
        }
        disabled
    }
    /// ملفات content scripts الواجب حقنها في هذا الرابط
    /// من الإضافات المفعلة فقط: (مسار الإضافة، ملف js).
    pub fn scripts_for_url(&self, url: &str) -> Vec<(String, String)> {
        self.scripts_for_frame(url, true)
            .into_iter()
            .map(|(p, f, _)| (p, f))
            .collect()
    }
    /// (مسار إضافة، ملف، run_at) مع احترام all_frames
    /// وexclude_matches (S45-09). ملفات CSS بامتدادها.
    pub fn scripts_for_frame(
        &self,
        url: &str,
        is_main_frame: bool,
    ) -> Vec<(String, String, String)> {
        let mut out = Vec::new();
        for ext in self
            .items
            .iter()
            .filter(|e| e.enabled && !e.is_builtin_component())
        {
            for cs in &ext.content_scripts {
                if !is_main_frame && !cs.all_frames {
                    continue;
                }
                if cs.matches.iter().any(|m| match_pattern_matches(m, url))
                    && !cs
                        .exclude_matches
                        .iter()
                        .any(|m| match_pattern_matches(m, url))
                {
                    for js in cs.js_files.iter().chain(cs.css_files.iter()) {
                        out.push((ext.path.clone(), js.clone(), cs.run_at.clone()));
                    }
                }
            }
        }
        out
    }
    pub fn serialize(&self) -> String {
        self.items
            .iter()
            .map(|e| {
                format!(
                    "{}\t{}\t{}",
                    e.path,
                    if e.enabled { 1 } else { 0 },
                    e.manifest_hash
                )
            })
            .collect::<Vec<_>>()
            .join("\n")
    }
    /// يعيد (مسار، مفعلة)؛ المضيف يعيد قراءة manifest.
    pub fn parse_paths(text: &str) -> Vec<(String, bool)> {
        Self::parse_entries(text)
            .into_iter()
            .map(|(p, e, _)| (p, e))
            .collect()
    }
    pub fn parse_entries(text: &str) -> Vec<(String, bool, String)> {
        text.lines()
            .filter_map(|l| {
                let f: Vec<&str> = l.split('\t').collect();
                match f.len() {
                    2 => Some((f[0].to_string(), f[1] == "1", String::new())),
                    3 => Some((f[0].to_string(), f[1] == "1", f[2].to_string())),
                    _ => None,
                }
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MANIFEST: &str = r#"{
        "manifest_version": 3,
        "name": "Onyx Test Blocker",
        "version": "1.2",
        "description": "test",
        "permissions": ["storage", "tabs"],
        "host_permissions": ["*://*/*"],
        "background": {"service_worker": "bg.js"},
        "action": {"default_popup": "pop.html"},
        "content_scripts": [{
            "matches": ["*://*.example.com/*"],
            "js": ["content.js"],
            "run_at": "document_start"
        }]
    }"#;

    #[test]
    fn parse_and_registry_and_injection_selection() {
        let ext = parse_manifest(MANIFEST, "/tmp/ext1").unwrap();
        assert_eq!(ext.id.len(), 32);
        assert!(ext.id.chars().all(|c| ('a'..='p').contains(&c)));
        assert!(ext.has_background && ext.has_popup);
        assert_eq!(sensitive_permissions(&ext), vec!["tabs", "all_sites"]);
        let mut reg = ExtensionRegistry::default();
        assert_eq!(reg.install(ext.clone()), Ok(()));
        assert_eq!(
            reg.scripts_for_url("https://www.example.com/page"),
            vec![("/tmp/ext1".to_string(), "content.js".to_string())]
        );
        assert!(reg.scripts_for_url("https://other.org/").is_empty());
        assert!(reg.set_enabled(&ext.id, false));
        assert!(reg.scripts_for_url("https://www.example.com/").is_empty());
        let round = ExtensionRegistry::parse_paths(&reg.serialize());
        assert_eq!(round, vec![("/tmp/ext1".to_string(), false)]);
        assert!(reg.remove(&ext.id));
    }

    #[test]
    fn manifest_validation_and_mv2_hosts() {
        assert_eq!(
            parse_manifest(r#"{"manifest_version":1,"name":"x"}"#, "/p"),
            Err(ExtensionError::UnsupportedManifestVersion(1))
        );
        let mv2 = parse_manifest(
            r#"{"manifest_version":2,"name":"x","permissions":["tabs","https://*/*"]}"#,
            "/p",
        )
        .unwrap();
        assert_eq!(mv2.permissions, vec!["tabs"]);
        assert_eq!(mv2.host_permissions, vec!["https://*/*"]);
        assert!(parse_manifest("not json", "/p").is_err());
    }

    #[test]
    fn match_patterns() {
        assert!(match_pattern_matches(
            "*://*.example.com/*",
            "https://a.example.com/x"
        ));
        assert!(match_pattern_matches(
            "*://*.example.com/*",
            "http://example.com/"
        ));
        assert!(!match_pattern_matches(
            "*://*.example.com/*",
            "https://badexample.com/"
        ));
        assert!(match_pattern_matches("<all_urls>", "https://x.org/"));
        assert!(!match_pattern_matches("https://x.org/*", "http://x.org/"));
        // S45-09: منفذ في النمط، query في الرابط، * وسط المسار.
        assert!(match_pattern_matches(
            "https://x.org:8443/a/*/c",
            "https://x.org:8443/a/b/c?z=1"
        ));
        assert!(match_pattern_matches(
            "https://x.org/exact",
            "https://x.org/exact?q=1"
        ));
        assert!(!match_pattern_matches(
            "https://x.org/a/*/c",
            "https://x.org/a/b/d"
        ));
    }
}

#[cfg(test)]
mod bridge_tests {
    use super::*;

    // معرّف مكوّن Brave المدمج من جدول الأصل المترجم.
    const BRAVE_COMPONENT: &str = "mnojpmjdmbbfmejpflffifhffcmidifd";

    fn ext(id: &str) -> ExtensionInfo {
        ExtensionInfo {
            id: id.into(),
            name: "x".into(),
            version: "1".into(),
            manifest_version: 3,
            description: String::new(),
            permissions: vec!["storage".into()],
            host_permissions: Vec::new(),
            content_scripts: vec![ContentScript {
                matches: vec!["<all_urls>".into()],
                exclude_matches: Vec::new(),
                js_files: vec!["c.js".into()],
                css_files: Vec::new(),
                run_at: "document_start".into(),
                all_frames: true,
            }],
            has_background: false,
            has_popup: false,
            path: "/tmp/x".into(),
            enabled: true,
            manifest_hash: String::new(),
        }
    }

    #[test]
    fn builtin_component_protected_from_user_registry() {
        let builtin = ext(BRAVE_COMPONENT);
        assert_eq!(builtin.id_class(), ExtensionIdClass::BraveComponent);
        assert!(builtin.is_builtin_component());
        let mut reg = ExtensionRegistry::default();
        // لا يدخل سجل unpacked أصلًا، والرفض معلن بسبب
        // صريح لا نجاح مبتلع (LINK-07): الواجهة تعلن
        // هذا الرفض بدل «ثُبّتت الإضافة».
        assert_eq!(
            reg.install(builtin.clone()),
            Err(ExtensionError::BuiltinComponent)
        );
        assert!(!reg.install_checked(builtin.clone()));
        assert!(reg.items.is_empty());
        // ولو وُجد في القائمة (تحميل قديم) لا حذف/تعطيل/حقن.
        reg.items.push(builtin);
        assert!(!reg.set_enabled(BRAVE_COMPONENT, false));
        assert!(!reg.remove(BRAVE_COMPONENT));
        assert!(reg.scripts_for_url("https://a.example/").is_empty());
        // إضافة مستخدم عادية تعمل كما قبل.
        let user = ext("abcdefghijklmnopabcdefghijklmnop");
        assert_eq!(user.id_class(), ExtensionIdClass::UserExtension);
        assert!(reg.install_checked(user));
        assert_eq!(reg.scripts_for_url("https://a.example/").len(), 1);
    }

    #[test]
    fn malware_sweep_guard_blocks_early_sweep() {
        let mut reg = ExtensionRegistry::default();
        assert_eq!(reg.install(ext("abcdefghijklmnopabcdefghijklmnop")), Ok(()));
        let listed = vec!["abcdefghijklmnopabcdefghijklmnop".to_string()];
        // قاعدة Safe Browsing غير جاهزة: لا مسح ولا تعطيل.
        assert!(reg.sweep_malware_blocklist(false, true, &listed).is_empty());
        assert!(reg.items[0].enabled);
        // بلا خدمة إضافات: لا مسح.
        assert!(reg.sweep_malware_blocklist(true, false, &listed).is_empty());
        assert!(reg.items[0].enabled);
        // جاهز: يعطّل المدرجة ويعلنها.
        assert_eq!(reg.sweep_malware_blocklist(true, true, &listed), listed);
        assert!(!reg.items[0].enabled);
    }

    #[test]
    fn brave_api_permissions_and_component_update() {
        let mut e = ext("abcdefghijklmnopabcdefghijklmnop");
        e.permissions = vec!["tabs".into(), "braveTheme".into(), "webDiscovery".into()];
        assert!(brave_api_feature("braveTheme").is_some());
        assert!(brave_api_feature("tabs").is_none());
        let on_stable = brave_api_permissions(&e, "stable");
        assert!(on_stable.contains(&"braveTheme".to_string()));
        assert!(!on_stable.contains(&"tabs".to_string()));
        assert_eq!(
            ALLOW_BRAVE_COMPONENT_UPDATE_SWITCH,
            "allow-brave-component-update"
        );
        assert!(!component_update_may_run(true, false));
        assert!(component_update_may_run(true, true));
        assert!(component_update_may_run(false, false));
    }
}
