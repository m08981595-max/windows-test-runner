//! مرحلة 6 (شريحة أولى) — استيراد رسمي وتحديث آمن
//! وتعليق تبويبات وتقارير أعطال محلية.
//!
//! الدراسة (بند 23): Brave يرث مثبت/محدث Chromium
//! ‏(`installer/` و`updater/` في brave-core: mini_installer
//! وOmaha) واستيراد Chromium من متصفحات أخرى. عندنا بأقل:
//! استيراد إشارات من ملف Bookmarks بصيغة Chromium JSON
//! (Brave/Chrome) وكلمات مرور من CSV تصدير رسمي إلى
//! الخزنة المشفرة — بلا كسر تشفير أي متصفح أبدًا —
//! وبيان تحديث موقّع البصمة (SHA-256) مع خطة تراجع تحفظ
//! البروفايل، وسياسة موفر ذاكرة لجهاز 8GB، وسجل أعطال
//! محلي لا يُرسل صامتًا. المثبت/المحدث الفعلي على ويندوز
//! وبوابة القياس جنب Brave باقيان (عيوب موثقة).

use serde_json::Value;

use crate::data_stage4::{update_channel_matches, Bookmark, BookmarkStore};
use crate::vault::{origin_of, PasswordEntry, PasswordVault};
use crate::wallet_stage5::sha256_hex;

/// استيراد إشارات Chromium/Brave من محتوى ملف `Bookmarks`
/// ‏(JSON: roots.bookmark_bar/other/synced، عقد url/folder).
pub fn import_chromium_bookmarks(
    json_text: &str,
    store: &mut BookmarkStore,
    now_unix: i64,
) -> Result<usize, String> {
    let v: Value = serde_json::from_str(json_text).map_err(|e| e.to_string())?;
    let roots = v.get("roots").ok_or("no roots")?;
    let mut added = 0;
    fn walk(node: &Value, folder: &str, store: &mut BookmarkStore, now: i64, added: &mut usize) {
        match node.get("type").and_then(|t| t.as_str()) {
            Some("url") => {
                let url = node.get("url").and_then(|u| u.as_str()).unwrap_or("");
                let title = node.get("name").and_then(|n| n.as_str()).unwrap_or(url);
                if store.add(Bookmark {
                    title: title.to_string(),
                    url: url.to_string(),
                    folder: folder.to_string(),
                    added_unix: now,
                }) {
                    *added += 1;
                }
            }
            Some("folder") => {
                let name = node.get("name").and_then(|n| n.as_str()).unwrap_or("");
                let sub = if folder.is_empty() {
                    name.to_string()
                } else {
                    format!("{folder}/{name}")
                };
                if let Some(children) = node.get("children").and_then(|c| c.as_array()) {
                    for child in children {
                        walk(child, &sub, store, now, added);
                    }
                }
            }
            _ => {}
        }
    }
    for key in ["bookmark_bar", "other", "synced"] {
        if let Some(root) = roots.get(key) {
            walk(root, "", store, now_unix, &mut added);
        }
    }
    Ok(added)
}

/// استيراد كلمات مرور من CSV تصدير رسمي
/// ‏(name,url,username,password) إلى خزنة مفتوحة؛
/// الملف المصدر مسؤولية المستخدم حذفه بعدها (نحذر في الواجهة).
pub fn import_passwords_csv(
    csv_text: &str,
    vault: &mut PasswordVault,
    now_unix: i64,
) -> Result<usize, String> {
    // أعمدة بالترويسة لا بترتيب مفترض، وحقول مقتبسة
    // متعددة الأسطر (S45-14).
    // تصدير رسمي قد يبدأ بـBOM فيفسد اسم أول عمود.
    let records = parse_csv_records(csv_text.strip_prefix('\u{feff}').unwrap_or(csv_text));
    let header = records.first().ok_or("empty csv")?;
    let col = |name: &str| {
        header
            .iter()
            .position(|h| h.trim().eq_ignore_ascii_case(name))
    };
    let (Some(url_i), Some(user_i), Some(pass_i)) = (col("url"), col("username"), col("password"))
    else {
        return Err("unexpected csv header".into());
    };
    let mut added = 0;
    for fields in records.iter().skip(1) {
        let (Some(url), Some(username), Some(password)) =
            (fields.get(url_i), fields.get(user_i), fields.get(pass_i))
        else {
            continue;
        };
        let Some(origin) = origin_of(url) else {
            continue;
        };
        vault.save(PasswordEntry {
            origin,
            username: username.clone(),
            password: password.clone(),
            created_unix: now_unix,
        });
        added += 1;
    }
    Ok(added)
}

/// محلل CSV كامل: اقتباس، فاصلة داخل اقتباس، سطر جديد
/// داخل حقل مقتبس، و"" هروب.
fn parse_csv_records(text: &str) -> Vec<Vec<String>> {
    let mut records = Vec::new();
    let mut record: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut in_quotes = false;
    // الاقتباس يفتح حقلًا مقتبسًا في بداية الحقل فقط؛
    // علامة اقتباس داخل حقل غير مقتبس (كلمة مرور فيها ")
    // حرف عادي لا يبتلع بقية السجل.
    let mut field_start = true;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' if in_quotes && chars.peek() == Some(&'"') => {
                cur.push('"');
                chars.next();
            }
            '"' if in_quotes => in_quotes = false,
            '"' if field_start => {
                in_quotes = true;
                field_start = false;
            }
            ',' if !in_quotes => {
                record.push(std::mem::take(&mut cur));
                field_start = true;
            }
            '\n' if !in_quotes => {
                record.push(std::mem::take(&mut cur));
                field_start = true;
                if record.iter().any(|f| !f.trim().is_empty()) {
                    records.push(std::mem::take(&mut record));
                } else {
                    record.clear();
                }
            }
            '\r' if !in_quotes => {}
            _ => {
                cur.push(c);
                field_start = false;
            }
        }
    }
    record.push(cur);
    if record.iter().any(|f| !f.trim().is_empty()) {
        records.push(record);
    }
    records
}

// ---------- تحديث آمن ----------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateManifest {
    pub version: String,
    pub sha256_hex: String,
    pub size_bytes: u64,
    pub channel: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateDecision {
    /// لا تحديث أحدث على نفس القناة.
    UpToDate,
    /// تحديث صالح البصمة: ثبّت بجانب الحالي ثم بدّل،
    /// والبروفايل لا يُمس، والتراجع متاح.
    InstallBeside {
        version: String,
    },
    /// بصمة/حجم لا يطابق: رفض كامل، لا تثبيت جزئي.
    RejectChecksum,
    RejectChannel,
}

/// S6-03: إصدار رقمي صارم فقط (2-4 أجزاء)؛ لا مسارات ولا
/// تجاوز مجلدات في اسم الإصدار أبدًا.
#[must_use]
pub fn valid_version(v: &str) -> bool {
    if v.is_empty() || v.len() > 20 {
        return false;
    }
    let parts: Vec<&str> = v.split('.').collect();
    (2..=4).contains(&parts.len())
        && parts.iter().all(|p| {
            !p.is_empty()
                && p.len() <= 6
                && p.chars().all(|c| c.is_ascii_digit())
                && (p.len() == 1 || !p.starts_with('0'))
        })
}

pub fn parse_update_manifest(json_text: &str) -> Result<UpdateManifest, String> {
    let v: Value = serde_json::from_str(json_text).map_err(|e| e.to_string())?;
    let version = v
        .get("version")
        .and_then(|x| x.as_str())
        .ok_or("version")?
        .to_string();
    if !valid_version(&version) {
        return Err("version-format".into());
    }
    let sha256_hex = v
        .get("sha256")
        .and_then(|x| x.as_str())
        .ok_or("sha256")?
        .to_lowercase();
    // بصمة بصيغة SHA-256 حقيقية فقط؛ بيان ببصمة مشوهة
    // يُرفض عند القراءة لا يُكتشف صدفة عند المقارنة.
    if sha256_hex.len() != 64 || !sha256_hex.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err("sha256-format".into());
    }
    Ok(UpdateManifest {
        version,
        sha256_hex,
        size_bytes: v.get("size").and_then(|x| x.as_u64()).ok_or("size")?,
        channel: v
            .get("channel")
            .and_then(|x| x.as_str())
            .unwrap_or("stable")
            .to_string(),
    })
}

fn version_key(v: &str) -> Vec<u64> {
    // تكميل لأربعة أجزاء: 0.2 و0.2.0 إصدار واحد، لا
    // «أحدث» يعيد التثبيت في حلقة.
    let mut parts: Vec<u64> = v.split('.').map(|p| p.parse().unwrap_or(0)).collect();
    parts.resize(4, 0);
    parts
}

/// معمارية هذا البناء بصيغة جسر updater (`x86_64` أو
/// `arm64`): في الأصل `os_architecture` تأتي من نظام
/// التشغيل؛ عندنا من هدف الترجمة نفسه، وأي معمارية غير
/// x86_64 يعاملها الجسر كـarm64 كما قاعدة الأصل.
#[must_use]
pub fn host_os_architecture() -> &'static str {
    match std::env::consts::ARCH {
        "x86_64" => "x86_64",
        _ => "arm64",
    }
}

/// قرار التحديث: `channel` اسم قناة البناء كما في الأصل
/// (`release`/`beta`/`nightly`...) و`manifest.channel`
/// قناة التغذية المطبّعة (`stable`/`stable-arm64`...)،
/// والمطابقة بينهما بقواعد جسر updater المترجمة عبر
/// `data_stage4::update_channel_matches` لا مقارنة نصية
/// خام كانت ترفض `stable` لبناء `release` وتقبل حزمة
/// معمارية خاطئة (TEAM6-DATA §2.6). جلب البيان/الحزمة
/// نفسه يحتاج مقابلًا عندنا (SPEC بند 6)؛ هنا القرار فقط.
pub fn decide_update(
    current_version: &str,
    channel: &str,
    os_architecture: &str,
    manifest: &UpdateManifest,
    package_bytes: &[u8],
) -> UpdateDecision {
    if !valid_version(&manifest.version) || !valid_version(current_version) {
        return UpdateDecision::RejectChecksum;
    }
    if !update_channel_matches(&manifest.channel, channel, os_architecture) {
        return UpdateDecision::RejectChannel;
    }
    if version_key(&manifest.version) <= version_key(current_version) {
        return UpdateDecision::UpToDate;
    }
    if package_bytes.len() as u64 != manifest.size_bytes
        || sha256_hex(package_bytes) != manifest.sha256_hex
    {
        return UpdateDecision::RejectChecksum;
    }
    UpdateDecision::InstallBeside {
        version: manifest.version.clone(),
    }
}

/// خطة تراجع: النسخة السابقة تبقى بجانب الجديدة حتى تنجح
/// أول إقلاعة؛ الفشل يعيد المؤشر للسابقة والبروفايل كما هو.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RollbackPlan {
    pub keep_previous_until_first_boot_ok: bool,
    pub profile_untouched: bool,
    pub steps: Vec<&'static str>,
}
pub fn rollback_plan() -> RollbackPlan {
    RollbackPlan {
        keep_previous_until_first_boot_ok: true,
        profile_untouched: true,
        steps: vec![
            "install-beside",
            "verify-sha256",
            "switch-pointer",
            "first-boot-check",
            "on-failure-restore-pointer",
            "delete-previous-after-ok",
        ],
    }
}

// ---------- موفر ذاكرة: تعليق تبويبات ----------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TabActivity {
    pub idle_seconds: u64,
    pub pinned: bool,
    pub audible: bool,
    pub has_unsaved_form: bool,
    pub is_active: bool,
}

/// سياسة تعليق لجهاز 8GB: لا تعليق لنشط/مثبت/صوتي/نموذج
/// غير محفوظ؛ غيرها بعد عتبة خمول (افتراضي 30 دقيقة كما
/// Memory Saver) وتحت ضغط ذاكرة أبكر.
pub fn should_suspend(tab: &TabActivity, memory_pressure: bool) -> bool {
    if tab.is_active || tab.pinned || tab.audible || tab.has_unsaved_form {
        return false;
    }
    let threshold = if memory_pressure { 300 } else { 1800 };
    tab.idle_seconds >= threshold
}

// ---------- سجل أعطال محلي ----------

/// تدوير سجل أعطال محلي: يحتفظ بآخر N تقرير، لا إرسال.
pub fn rotate_crash_reports(reports: &mut Vec<String>, keep: usize) {
    if reports.len() > keep {
        let drop = reports.len() - keep;
        reports.drain(..drop);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn import_chromium_bookmarks_tree() {
        let json = r#"{"roots":{"bookmark_bar":{"type":"folder","name":"bar",
            "children":[{"type":"url","name":"A","url":"https://a.example"},
            {"type":"folder","name":"dev","children":[
              {"type":"url","name":"B","url":"https://b.example"}]}]},
            "other":{"type":"folder","name":"other","children":[]}}}"#;
        let mut store = BookmarkStore::default();
        assert_eq!(import_chromium_bookmarks(json, &mut store, 1).unwrap(), 2);
        assert_eq!(store.items[1].folder, "bar/dev");
        assert_eq!(import_chromium_bookmarks(json, &mut store, 2).unwrap(), 0);
    }

    #[test]
    fn import_passwords_csv_quoted() {
        let csv = "name,url,username,password\n\
                   Example,https://example.com/login,u1,\"p,a\"\"ss\"\n\
                   Bad,file:///etc/passwd,u2,x\n";
        let mut vault = PasswordVault::default();
        assert_eq!(import_passwords_csv(csv, &mut vault, 1).unwrap(), 1);
        // ترتيب أعمدة مختلف وحقل مقتبس متعدد الأسطر.
        let csv2 = "password,username,url,name\n\"p,1\nline2\",u2,https://b.example,B\n";
        let mut vault2 = PasswordVault::default();
        assert_eq!(import_passwords_csv(csv2, &mut vault2, 2).unwrap(), 1);
        assert_eq!(vault2.entries[0].username, "u2");
        assert_eq!(vault2.entries[0].password, "p,1\nline2");
        assert_eq!(vault.entries[0].password, "p,a\"ss");
        assert_eq!(vault.entries[0].origin, "https://example.com");
    }

    #[test]
    fn update_decision_checksum_channel_version() {
        let pkg = b"package-bytes";
        let manifest = UpdateManifest {
            version: "0.2.0".into(),
            sha256_hex: sha256_hex(pkg),
            size_bytes: pkg.len() as u64,
            channel: "stable".into(),
        };
        assert_eq!(
            decide_update("0.1.0", "stable", "x86_64", &manifest, pkg),
            UpdateDecision::InstallBeside {
                version: "0.2.0".into()
            }
        );
        assert_eq!(
            decide_update("0.2.0", "stable", "x86_64", &manifest, pkg),
            UpdateDecision::UpToDate
        );
        assert_eq!(
            decide_update("0.1.0", "stable", "x86_64", &manifest, b"tampered-pkg!"),
            UpdateDecision::RejectChecksum
        );
        assert_eq!(
            decide_update("0.1.0", "beta", "x86_64", &manifest, pkg),
            UpdateDecision::RejectChannel
        );
        assert!(rollback_plan().profile_untouched);
    }

    #[test]
    fn c6_update_channel_via_updater_bridge() {
        // قناة البناء release تقبل بيان stable على x86_64
        // (المقارنة الخام كانت ترفضه)، وترفض بيان arm64؛
        // وعلى arm64 العكس: stable وحده مرفوض و
        // stable-arm64 مقبول.
        let pkg = b"package-bytes";
        let manifest = |channel: &str| UpdateManifest {
            version: "0.2.0".into(),
            sha256_hex: sha256_hex(pkg),
            size_bytes: pkg.len() as u64,
            channel: channel.into(),
        };
        let install = UpdateDecision::InstallBeside {
            version: "0.2.0".into(),
        };
        assert_eq!(
            decide_update("0.1.0", "release", "x86_64", &manifest("stable"), pkg),
            install
        );
        assert_eq!(
            decide_update("0.1.0", "release", "x86_64", &manifest("stable-arm64"), pkg),
            UpdateDecision::RejectChannel
        );
        assert_eq!(
            decide_update("0.1.0", "release", "arm64", &manifest("stable"), pkg),
            UpdateDecision::RejectChannel
        );
        assert_eq!(
            decide_update("0.1.0", "release", "arm64", &manifest("stable-arm64"), pkg),
            install
        );
        assert_eq!(
            decide_update("0.1.0", "nightly", "arm64", &manifest("nightly-arm64"), pkg),
            install
        );
        assert!(matches!(host_os_architecture(), "x86_64" | "arm64"));
    }

    #[test]
    fn conf2_csv_bom_quote_and_manifest_version() {
        // BOM قبل أول عمود واقتباس داخل كلمة مرور غير
        // مقتبسة لا يبتلع بقية السجل.
        let csv =
            "\u{feff}url,username,password\nhttps://a.example,u,p\"ss\nhttps://b.example,u2,x\n";
        let mut vault = PasswordVault::default();
        assert_eq!(import_passwords_csv(csv, &mut vault, 1).unwrap(), 2);
        assert_eq!(vault.entries[0].password, "p\"ss");
        // بصمة بيان مشوهة تُرفض عند القراءة.
        assert!(parse_update_manifest(
            r#"{"version":"0.2.0","sha256":"xyz","size":1,"channel":"stable"}"#
        )
        .is_err());
        // 0.2 و0.2.0 نفس الإصدار لا تحديث.
        let pkg = b"p";
        let manifest = UpdateManifest {
            version: "0.2.0".into(),
            sha256_hex: sha256_hex(pkg),
            size_bytes: 1,
            channel: "stable".into(),
        };
        assert_eq!(
            decide_update("0.2", "stable", "x86_64", &manifest, pkg),
            UpdateDecision::UpToDate
        );
    }

    #[test]
    fn tab_suspension_policy() {
        let idle = TabActivity {
            idle_seconds: 3600,
            pinned: false,
            audible: false,
            has_unsaved_form: false,
            is_active: false,
        };
        assert!(should_suspend(&idle, false));
        assert!(!should_suspend(
            &TabActivity {
                pinned: true,
                ..idle
            },
            true
        ));
        assert!(!should_suspend(
            &TabActivity {
                idle_seconds: 60,
                ..idle
            },
            true
        ));
        let mut reports: Vec<String> = (0..10).map(|i| i.to_string()).collect();
        rotate_crash_reports(&mut reports, 3);
        assert_eq!(reports, vec!["7", "8", "9"]);
    }
}
