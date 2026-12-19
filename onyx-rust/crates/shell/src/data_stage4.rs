//! مرحلة 4 (شريحة أولى) — تنزيلات وإشارات وسجل: منطق نقي.
//! الدراسة المختصرة: Brave يرث مديري Chromium للتنزيلات/
//! الإشارات/السجل (CORE-BUILD-PLAN مرحلة 4)؛ عندنا فوق CEF:
//! تنزيل لمجلد البروفايل بسجل حالة، إشارات من البروفايل
//! واستيراد Netscape HTML، سجل محفوظ قابل للبحث والحذف.
//!
//! ربط C6-DATA (موجة إغلاق 6 فرق): قرارات الحزم المترجمة
//! تصل هنا عبر جسور MERGE2 بدل منطق موازٍ حيث يثبت
//! التطابق — احتفاظ التاريخ وبوابة تجريد IPTC وعدد مواقع
//! القمة من `onyx-rust-browser-data::shell_bridge`، وقرار
//! Widevine وحجم Bitmap الـPDF من
//! `onyx-rust-media::shell_bridge`، وقناة التحديث وOmaha 4
//! من `onyx-rust-updater::shell_bridge` (تصنيف الإضافات
//! ومسح الخبيثة وتحديث المكونات في `extensions_stage5`).
//! الاعتماديات الأربع الدقيقة التي يجب أن يضيفها منسق
//! التجميع إلى `crates/shell/Cargo.toml` (ملكيته، لا
//! نعدّله هنا) موثقة في `docs/TEAM6-DATA-AR.md`؛ بلا
//! إضافتها لا يُبنى shell، وهذا مقصود لا التفاف صامت
//! بمنطق موازٍ. ما بقي غير مربوط ولماذا في نفس الوثيقة.

use onyx_rust_browser_data::download_manager_delegate::{
    on_image_metadata_stripped, DownloadReadyDecision, IptcStrippingState,
};
use onyx_rust_browser_data::shell_bridge::{download_completion_gate, history_record_expired};
use onyx_rust_media::bounds::{BuildFlags, SizeF};
use onyx_rust_media::shell_bridge::{
    drm_opt_in_decision as bridge_drm_opt_in_decision, pdf_bitmap_size as bridge_pdf_bitmap_size,
};

/// اسم pref احتفاظ التاريخ وافتراضيه (90) وقيمة «للأبد»
/// (-1) وعدد مواقع قمة NTP، كلها من جسر browser-data
/// المترجم لا أرقامًا/نصوصًا من عند shell.
pub use onyx_rust_browser_data::shell_bridge::{
    top_sites_limit, HISTORY_KEEP_FOREVER, HISTORY_RETENTION_DEFAULT_DAYS, HISTORY_RETENTION_PREF,
};
/// قرار Widevine ثلاثي الحالات وأسماء prefَيه وافتراضي
/// السؤال، من جسر media المترجم.
pub use onyx_rust_media::shell_bridge::{
    DrmOptInDecision, ASK_WIDEVINE_INSTALL_DEFAULT, ASK_WIDEVINE_INSTALL_PREF,
    WIDEVINE_OPTED_IN_PREF,
};
/// قناة تحديث المتصفح بقواعد الأصل وآلية Omaha 4، من
/// جسر updater المترجم. لا نقاط تحديث Brave هنا: أي
/// جلب فعلي يحتاج مقابلًا عندنا بقرار عبد الله (بند 6).
pub use onyx_rust_updater::shell_bridge::{browser_update_channel, omaha4_built_for};

/// TABR-01: اعتماد مضمّن (userinfo) لا يُحفظ على القرص
/// أبدًا — تاريخ/إشارات/تنزيلات/جلسة. النزع لأي مخطط
/// بسلطة (`://`) و`@` قبل أول `/` أو `?` أو `#`؛
/// query تبقى كما هي (معلنة في وثيقة حالة التبويب).
pub fn strip_userinfo(url: &str) -> String {
    let Some(scheme) = url.find("://") else {
        return url.to_string();
    };
    let auth = scheme + 3;
    let rest = &url[auth..];
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    match rest[..end].rfind('@') {
        Some(at) => format!("{}{}", &url[..auth], &rest[at + 1..]),
        None => url.to_string(),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DownloadState {
    #[default]
    InProgress,
    Complete,
    Canceled,
    Interrupted,
    PendingDanger,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DownloadRecord {
    /// معرّف تنزيل CEF الحي (0 لسجل قديم/غير حي).
    pub id: u32,
    pub started_unix: i64,
    pub url: String,
    pub file_name: String,
    pub received_bytes: i64,
    pub total_bytes: i64,
    pub state: DownloadState,
}
impl DownloadRecord {
    pub fn percent(&self) -> Option<u32> {
        if self.total_bytes <= 0 {
            None
        } else {
            Some(
                ((self.received_bytes.max(0) as i128 * 100) / self.total_bytes as i128).min(100)
                    as u32,
            )
        }
    }
    pub fn serialize(&self) -> String {
        let state = match self.state {
            DownloadState::InProgress => "in_progress",
            DownloadState::Complete => "complete",
            DownloadState::Canceled => "canceled",
            DownloadState::Interrupted => "interrupted",
            DownloadState::PendingDanger => "pending-danger",
        };
        format!(
            "{}\t{}\t{}\t{}\t{}\t{}\t{}",
            self.id,
            self.started_unix,
            self.url.replace(['\t', '\n'], " "),
            self.file_name.replace(['\t', '\n'], " "),
            self.received_bytes,
            self.total_bytes,
            state
        )
    }
    pub fn parse(line: &str) -> Option<Self> {
        let f: Vec<&str> = line.split('\t').collect();
        let state_of = |v: &str| match v {
            "complete" => DownloadState::Complete,
            "canceled" => DownloadState::Canceled,
            "interrupted" => DownloadState::Interrupted,
            "pending-danger" => DownloadState::PendingDanger,
            _ => DownloadState::InProgress,
        };
        if f.len() == 7 {
            return Some(DownloadRecord {
                id: f[0].parse().unwrap_or(0),
                started_unix: f[1].parse().unwrap_or(0),
                url: strip_userinfo(f[2]), // TABR-01 ملف قديم
                file_name: f[3].into(),
                received_bytes: f[4].parse().ok()?,
                total_bytes: f[5].parse().ok()?,
                state: state_of(f[6]),
            });
        }
        if f.len() != 5 {
            return None;
        }
        Some(DownloadRecord {
            url: strip_userinfo(f[0]), // TABR-01 ملف قديم
            file_name: f[1].into(),
            received_bytes: f[2].parse().ok()?,
            total_bytes: f[3].parse().ok()?,
            state: state_of(f[4]),
            ..Default::default()
        })
    }
}

/// اسم ملف آمن من اسم مقترح (لا مسارات ولا محارف تحكم
/// ولا أسماء محجوزة ويندوز ولا ..).
pub fn safe_file_name(suggested: &str, url: &str) -> String {
    fn clean(base: &str) -> String {
        let cleaned: String = base
            .chars()
            .filter(|c| {
                !c.is_control()
                    && !matches!(c, '<' | '>' | ':' | '"' | '|' | '?' | '*' | '/' | '\\')
            })
            .collect();
        cleaned.trim().trim_matches('.').trim().to_string()
    }
    let base = suggested.rsplit(['/', '\\']).next().unwrap_or("");
    let mut cleaned = clean(base);
    if cleaned.is_empty() {
        let from_url = url
            .split(['?', '#'])
            .next()
            .unwrap_or("")
            .rsplit('/')
            .next()
            .unwrap_or("");
        cleaned = clean(from_url);
    }
    if cleaned.is_empty() {
        return "download".into();
    }
    let stem = cleaned
        .rsplit_once('.')
        .map(|(s, _)| s)
        .unwrap_or(&cleaned)
        .to_uppercase();
    if matches!(
        stem.as_str(),
        "CON"
            | "PRN"
            | "AUX"
            | "NUL"
            | "COM1"
            | "COM2"
            | "COM3"
            | "COM4"
            | "COM5"
            | "COM6"
            | "COM7"
            | "COM8"
            | "COM9"
            | "LPT1"
            | "LPT2"
            | "LPT3"
            | "LPT4"
            | "LPT5"
            | "LPT6"
            | "LPT7"
            | "LPT8"
            | "LPT9"
    ) {
        return format!("_{cleaned}");
    }
    cleaned
}

/// فك كيانات HTML الأساسية والرقمية (S45-10).
pub fn decode_html_entities(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        let tail = &rest[amp..];
        let Some(semi) = tail.find(';').filter(|i| *i <= 10) else {
            out.push('&');
            rest = &tail[1..];
            continue;
        };
        let entity = &tail[1..semi];
        let decoded = match entity {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            _ => entity
                .strip_prefix("#x")
                .or_else(|| entity.strip_prefix("#X"))
                .and_then(|h| u32::from_str_radix(h, 16).ok())
                .or_else(|| entity.strip_prefix('#').and_then(|d| d.parse::<u32>().ok()))
                .and_then(char::from_u32),
        };
        match decoded {
            Some(c) => {
                out.push(c);
                rest = &tail[semi + 1..];
            }
            None => {
                out.push('&');
                rest = &tail[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

fn find_ascii_ci(haystack: &str, needle: &str, from: usize) -> Option<usize> {
    let h = haystack.as_bytes();
    let n = needle.as_bytes();
    if n.is_empty() || haystack.len() < n.len() {
        return None;
    }
    (from..=haystack.len() - n.len()).find(|&i| h[i..i + n.len()].eq_ignore_ascii_case(n))
}

fn attr_value(tag: &str, name: &str) -> Option<String> {
    let pos = find_ascii_ci(tag, name, 0)?;
    let rest = tag[pos + name.len()..].trim_start();
    let rest = rest.strip_prefix('=')?.trim_start();
    let quote = rest.chars().next()?;
    if quote == '"' || quote == '\'' {
        let inner = &rest[quote.len_utf8()..];
        let end = inner.find(quote)?;
        Some(decode_html_entities(&inner[..end]))
    } else {
        Some(decode_html_entities(
            rest.split_whitespace().next().unwrap_or(""),
        ))
    }
}

/// استيراد مفصل: (عنوان، رابط، مجلد من H3، ADD_DATE).
/// بحث ASCII بلا إزاحات to_lowercase التي تفسد Unicode.
pub fn import_bookmarks_detailed(html: &str) -> Vec<(String, String, String, i64)> {
    let mut out = Vec::new();
    let mut folder = String::new();
    let mut pos = 0usize;
    loop {
        let next_a = find_ascii_ci(html, "<a ", pos).or_else(|| find_ascii_ci(html, "<a>", pos));
        let next_h3 = find_ascii_ci(html, "<h3", pos);
        if let Some(h3) = next_h3.filter(|h| next_a.is_none_or(|a| *h < a)) {
            if let Some(gt) = html[h3..].find('>') {
                let text_start = h3 + gt + 1;
                if let Some(end) = find_ascii_ci(html, "</h3>", text_start) {
                    folder = decode_html_entities(html[text_start..end].trim());
                    pos = end + 5;
                    continue;
                }
            }
            break;
        }
        let Some(tag_start) = next_a else { break };
        let Some(gt) = html[tag_start..].find('>') else {
            break;
        };
        let tag = &html[tag_start..tag_start + gt];
        let text_start = tag_start + gt + 1;
        let text_end = find_ascii_ci(html, "</a>", text_start).unwrap_or(text_start);
        if let Some(url) = attr_value(tag, "href") {
            let title = decode_html_entities(html[text_start..text_end].trim());
            let added = attr_value(tag, "add_date")
                .and_then(|v| v.parse::<i64>().ok())
                .unwrap_or(0);
            if (url.starts_with("http://") || url.starts_with("https://")) && !title.is_empty() {
                out.push((title, url, folder.clone(), added));
            }
        }
        pos = text_end.max(tag_start + gt + 1);
    }
    out
}

/// استيراد إشارات Netscape HTML (صيغة تصدير المتصفحات).
pub fn import_bookmarks_html(html: &str) -> Vec<(String, String)> {
    import_bookmarks_detailed(html)
        .into_iter()
        .map(|(t, u, _, _)| (t, u))
        .collect()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryRecord {
    pub url: String,
    pub title: String,
    pub visited_unix: i64,
}
pub fn search_history<'a>(records: &'a [HistoryRecord], query: &str) -> Vec<&'a HistoryRecord> {
    let q = query.trim().to_lowercase();
    records
        .iter()
        .filter(|r| {
            q.is_empty() || r.url.to_lowercase().contains(&q) || r.title.to_lowercase().contains(&q)
        })
        .collect()
}
pub fn delete_history_range(records: &mut Vec<HistoryRecord>, from_unix: i64, to_unix: i64) {
    records.retain(|r| r.visited_unix < from_unix || r.visited_unix > to_unix);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn download_record_roundtrip_and_percent() {
        let r = DownloadRecord {
            url: "https://example.com/f.zip".into(),
            file_name: "f.zip".into(),
            received_bytes: 50,
            total_bytes: 200,
            state: DownloadState::InProgress,
            ..Default::default()
        };
        assert_eq!(r.percent(), Some(25));
        assert_eq!(DownloadRecord::parse(&r.serialize()), Some(r));
    }

    #[test]
    fn safe_names_strip_paths() {
        assert_eq!(safe_file_name("../../etc/passwd", "https://x/"), "passwd");
        assert_eq!(safe_file_name("", "https://x/a/b.pdf?y=1"), "b.pdf");
        assert_eq!(safe_file_name("", "https://x/"), "download");
    }

    #[test]
    fn import_netscape_bookmarks() {
        let html = "<DL><DT><A HREF=\"https://example.com\" ADD_DATE=\"1\">Example</A>\
                    <DT><A HREF=\"javascript:alert(1)\">Bad</A></DL>";
        assert_eq!(
            import_bookmarks_html(html),
            vec![("Example".to_string(), "https://example.com".to_string())]
        );
    }

    #[test]
    fn history_search_and_delete_range() {
        let mut records = vec![
            HistoryRecord {
                url: "https://a.example".into(),
                title: "Alpha".into(),
                visited_unix: 10,
            },
            HistoryRecord {
                url: "https://b.example".into(),
                title: "Beta".into(),
                visited_unix: 20,
            },
        ];
        assert_eq!(search_history(&records, "alpha").len(), 1);
        delete_history_range(&mut records, 15, 25);
        assert_eq!(records.len(), 1);
    }
}

// ---------- إكمال مرحلة 4 (2026-12-18) ----------
// الدراسة (بند 23): Brave يرث مديري Chromium للتنزيلات
// والإشارات والتاريخ والأذونات ومسح البيانات، وإضافاته
// Brave وحده فوقها (تجريد IPTC في
// browser/download/brave_download_manager_delegate.h،
// سياقات أذونات المحفظة/Leo في components/permissions/
// contexts). عندنا فوق CEF Alloy: المضيف يعطي
// OnBeforeDownload/OnDownloadUpdated مع Pause/Resume/Cancel
// في callback، وCefPermissionHandler للأذونات؛ والمنطق
// والحالة هنا في Rust.

/// GPC من جسر `onyx-rust-privacy`: مفتاح المستخدم يعمل
/// بلا سياسة مفروضة، والسياسة تحسم عبر الدالة المترجمة.
/// الترويسة/الحقن الفعليان في `shields_engine`/`ffi`
/// (خارج نطاق C6-INT-WALLET)؛ المدخل القانوني لهما
/// [`gpc_header_for`] أدناه بدل نسخة `gpc_header` هناك.
pub use onyx_rust_privacy::shell_bridge::{gpc_effective, gpc_header, GPC_PREF};
/// فحص الملف الخطر من جسر `onyx-rust-security` بدل
/// القائمة المكررة هنا (C6-INT-WALLET): الامتدادات
/// ودلالات قصّ النقاط/المسافات الختامية مطابقة حرفيًا.
/// حكم تهديد Safe Browsing من الجسر نفسه متاح لمسح
/// مستقبلي؛ لا شبكة ولا خدمة Brave تُطلب هنا (بند 6:
/// لا مقابل عندنا بعد، و`Unknown` لا يُعرض آمنًا أبدًا).
pub use onyx_rust_security::shell_bridge::{
    is_dangerous_file, safe_browsing_threat_verdict, threat_verdict, ThreatVerdict,
};

/// ترويسة GPC لطلب: `gpc_effective` ثم `gpc_header`
/// من جسر privacy. لا تمرر مفتاح المستخدم للدالة
/// المترجمة مباشرة (ترجع `true` دائمًا بلا سياسة
/// فيموت الإطفاء صامتًا — خطر MERGE3 الموثق).
pub fn gpc_header_for(
    user_enabled: bool,
    policy: Option<bool>,
) -> Option<(&'static str, &'static str)> {
    gpc_header(gpc_effective(user_enabled, policy))
}

/// اسم فريد عند التصادم: `file (1).zip` كما المتصفحات.
pub fn unique_file_name(name: &str, existing: &[String]) -> String {
    if !existing.iter().any(|e| e == name) {
        return name.to_string();
    }
    let (stem, ext) = match name.rsplit_once('.') {
        Some((s, e)) if !s.is_empty() => (s.to_string(), format!(".{e}")),
        _ => (name.to_string(), String::new()),
    };
    for i in 1..10000 {
        let cand = format!("{stem} ({i}){ext}");
        if !existing.iter().any(|e| e == &cand) {
            return cand;
        }
    }
    name.to_string()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DownloadAction {
    Pause,
    Resume,
    Cancel,
    Retry,
    Remove,
    OpenFolder,
}

/// نتيجة بوابة إتمام تنزيل عند حد shell، مأخوذة من
/// قرار الأصل المترجم (`DownloadReadyDecision`) بعد حفظ
/// حالة التجريد على المدير: المضيف يبدأ مهمة تجريد
/// IPTC الفعلية عند `BlockedStrippingStarted` ثم ينادي
/// [`DownloadManager::on_iptc_stripped`] عند ردها.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DownloadCompletion {
    /// جاهز للإتمام الآن (تفويض أعلى جاهز أو بعد تجريد).
    Ready,
    /// الأعلى (CEF) غير جاهز بعد؛ لا حالة تجريد أُنشئت.
    BlockedUpstreamNotReady,
    /// بدأ تجريد IPTC وحُفظت حالته؛ الإتمام محجوب حتى
    /// يرد التجريد. على المضيف تشغيل مهمة التجريد.
    BlockedStrippingStarted,
    /// التجريد جارٍ أصلًا؛ الإتمام يبقى محجوبًا.
    BlockedStrippingInFlight,
}

/// مدير تنزيلات: حالة وانتقالات صالحة فقط (لا استئناف
/// لمكتمل، لا إيقاف لملغي...) وسرعة/وقت متبقٍ تقديري.
/// حالة تجريد IPTC لكل تنزيل محفوظة بموازاة `items`
/// بنفس الفهرس (الأصل يحذف نسخها فلا `Clone` للمدير).
#[derive(Debug, Default)]
pub struct DownloadManager {
    pub items: Vec<DownloadRecord>,
    iptc_states: Vec<Option<IptcStrippingState>>,
}
impl DownloadManager {
    pub fn add(&mut self, mut rec: DownloadRecord, existing_files: &[String]) -> usize {
        rec.url = strip_userinfo(&rec.url); // TABR-01
        rec.file_name = unique_file_name(&safe_file_name(&rec.file_name, &rec.url), existing_files);
        self.items.push(rec);
        self.iptc_states.push(None);
        self.items.len() - 1
    }
    /// بوابة إتمام تنزيل جارٍ: تفويض لقرار الأصل عبر
    /// جسر browser-data، لا إتمام صورة مدعومة قبل تجريد
    /// IPTC (PAR3-03). `feature_enabled` و
    /// `supported_image_path` حدّا ربط يمررهما المضيف
    /// (علم الميزة وفحص مسار الصورة في الأصل ليسا في
    /// الجسر بعد — موثق في TEAM6-DATA). عند `Ready`
    /// تُعلَّم الحالة `Complete` هنا. `None` لفهرس خارج
    /// النطاق أو تنزيل ليس جارٍ.
    pub fn completion_decision(
        &mut self,
        idx: usize,
        feature_enabled: bool,
        supported_image_path: bool,
        upstream_ready: impl FnOnce() -> bool,
    ) -> Option<DownloadCompletion> {
        if self.items.get(idx)?.state != DownloadState::InProgress {
            return None;
        }
        if self.iptc_states.len() < self.items.len() {
            self.iptc_states.resize_with(self.items.len(), || None);
        }
        let decision = download_completion_gate(
            feature_enabled,
            supported_image_path,
            self.iptc_states[idx].as_mut(),
            upstream_ready,
        );
        Some(match decision {
            DownloadReadyDecision::DelegateToUpstream(true)
            | DownloadReadyDecision::ReadyAfterStripping => {
                self.items[idx].state = DownloadState::Complete;
                DownloadCompletion::Ready
            }
            DownloadReadyDecision::DelegateToUpstream(false)
            | DownloadReadyDecision::BlockedUpstreamNotReady => {
                DownloadCompletion::BlockedUpstreamNotReady
            }
            DownloadReadyDecision::BlockedStrippingStarted(state) => {
                self.iptc_states[idx] = Some(state);
                DownloadCompletion::BlockedStrippingStarted
            }
            DownloadReadyDecision::BlockedStrippingInFlight => {
                DownloadCompletion::BlockedStrippingInFlight
            }
        })
    }
    /// رد مهمة تجريد IPTC من المضيف: يفوّض لرد الأصل
    /// المترجم `OnImageMetadataStripped`؛ بعده تنجح
    /// [`Self::completion_decision`] بـ`Ready`. مقاييس
    /// FBMD الثلاثية تمرَّر غائبة صراحة: لا خدمة مقاييس
    /// مربوطة عندنا بعد، فلا ادعاء تسجيل. يعيد هل كان
    /// إتمام معلّقًا فعلًا.
    pub fn on_iptc_stripped(&mut self, idx: usize, stripped: bool) -> bool {
        let Some(state) = self.iptc_states.get_mut(idx) else {
            return false;
        };
        on_image_metadata_stripped(true, state.as_mut(), false, false, false, stripped)
            .completed_download
    }
    /// هل تجريد IPTC لهذا التنزيل جارٍ ومحجوب إتمامه؟
    pub fn iptc_stripping_in_flight(&self, idx: usize) -> bool {
        self.iptc_states
            .get(idx)
            .and_then(|s| s.as_ref())
            .is_some_and(|s| s.stripping_started && !s.is_complete())
    }
    pub fn update_progress(&mut self, idx: usize, received: i64, total: i64) {
        if let Some(r) = self.items.get_mut(idx) {
            if r.state == DownloadState::InProgress {
                r.received_bytes = received.max(r.received_bytes);
                if total > 0 {
                    r.total_bytes = total;
                }
            }
        }
    }
    pub fn apply(&mut self, idx: usize, action: DownloadAction) -> bool {
        let Some(r) = self.items.get_mut(idx) else {
            return false;
        };
        match (action, r.state) {
            (DownloadAction::Pause, DownloadState::InProgress) => {
                r.state = DownloadState::Interrupted;
                true
            }
            (DownloadAction::Resume, DownloadState::Interrupted) => {
                r.state = DownloadState::InProgress;
                true
            }
            (DownloadAction::Retry, DownloadState::Canceled | DownloadState::Interrupted) => {
                r.received_bytes = 0;
                r.state = DownloadState::InProgress;
                true
            }
            (DownloadAction::Cancel, DownloadState::InProgress | DownloadState::Interrupted) => {
                r.state = DownloadState::Canceled;
                true
            }
            (DownloadAction::Remove, _) => {
                self.items.remove(idx);
                if idx < self.iptc_states.len() {
                    self.iptc_states.remove(idx);
                }
                true
            }
            (DownloadAction::OpenFolder, DownloadState::Complete) => true,
            _ => false,
        }
    }
    /// مسح المنتهية فقط: الجاري والمعلّق الخطر يبقيان —
    /// الثاني callbackه حي بانتظار تأكيد، ومسحه يضيّعه
    /// من الواجهة (PAR3-07). حالات التجريد تبقى محاذية
    /// لفهارس الباقين.
    pub fn clear_finished(&mut self) {
        if self.iptc_states.len() < self.items.len() {
            self.iptc_states.resize_with(self.items.len(), || None);
        }
        let mut kept_items = Vec::new();
        let mut kept_states = Vec::new();
        for (item, state) in self.items.drain(..).zip(self.iptc_states.drain(..)) {
            if matches!(
                item.state,
                DownloadState::InProgress | DownloadState::PendingDanger
            ) {
                kept_items.push(item);
                kept_states.push(state);
            }
        }
        self.items = kept_items;
        self.iptc_states = kept_states;
    }
    pub fn serialize_all(&self) -> String {
        self.items
            .iter()
            .map(|r| r.serialize())
            .collect::<Vec<_>>()
            .join("\n")
    }
    pub fn parse_all(text: &str) -> Self {
        let items: Vec<DownloadRecord> = text.lines().filter_map(DownloadRecord::parse).collect();
        let iptc_states = (0..items.len()).map(|_| None).collect();
        DownloadManager { items, iptc_states }
    }
}

/// سرعة/ETA للعرض: بايت/ثانية -> نص، ومتبقٍ بالثواني.
pub fn eta_seconds(received: i64, total: i64, bytes_per_sec: i64) -> Option<i64> {
    if total <= received || bytes_per_sec <= 0 {
        return None;
    }
    Some((total - received) / bytes_per_sec)
}

// ---------- إشارات: مدير بمجلدات ----------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bookmark {
    pub title: String,
    pub url: String,
    pub folder: String,
    pub added_unix: i64,
}

#[derive(Debug, Default, Clone)]
pub struct BookmarkStore {
    pub items: Vec<Bookmark>,
}
impl BookmarkStore {
    pub fn add(&mut self, mut b: Bookmark) -> bool {
        b.url = strip_userinfo(&b.url); // TABR-01
        if !(b.url.starts_with("http://") || b.url.starts_with("https://")) {
            return false;
        }
        if self
            .items
            .iter()
            .any(|x| x.url == b.url && x.folder == b.folder)
        {
            return false;
        }
        self.items.push(b);
        true
    }
    pub fn remove(&mut self, url: &str) -> bool {
        let n = self.items.len();
        self.items.retain(|x| x.url != url);
        self.items.len() != n
    }
    pub fn rename_folder(&mut self, from: &str, to: &str) {
        for b in &mut self.items {
            if b.folder == from {
                b.folder = to.to_string();
            }
        }
    }
    pub fn folders(&self) -> Vec<String> {
        let mut f: Vec<String> = self.items.iter().map(|b| b.folder.clone()).collect();
        f.sort();
        f.dedup();
        f
    }
    pub fn search(&self, query: &str) -> Vec<&Bookmark> {
        let q = query.trim().to_lowercase();
        self.items
            .iter()
            .filter(|b| {
                q.is_empty()
                    || b.title.to_lowercase().contains(&q)
                    || b.url.to_lowercase().contains(&q)
            })
            .collect()
    }
    /// استيراد Netscape مع منع التكرار؛ يعيد عدد المضاف.
    pub fn import_html(&mut self, html: &str, folder: &str, now_unix: i64) -> usize {
        let mut added = 0;
        for (title, url, subfolder, added_date) in import_bookmarks_detailed(html) {
            let full_folder = match (folder.is_empty(), subfolder.is_empty()) {
                (true, _) => subfolder,
                (false, true) => folder.to_string(),
                (false, false) => format!("{folder}/{subfolder}"),
            };
            if self.add(Bookmark {
                title,
                url,
                folder: full_folder,
                added_unix: if added_date > 0 { added_date } else { now_unix },
            }) {
                added += 1;
            }
        }
        added
    }
    /// تصدير Netscape HTML (نفس صيغة الاستيراد).
    pub fn export_html(&self) -> String {
        let esc = |s: &str| {
            s.replace('&', "&amp;")
                .replace('<', "&lt;")
                .replace('>', "&gt;")
                .replace('"', "&quot;")
        };
        let mut out = String::from("<!DOCTYPE NETSCAPE-Bookmark-file-1>\n<DL><p>\n");
        for b in &self.items {
            out.push_str(&format!(
                "<DT><A HREF=\"{}\" ADD_DATE=\"{}\">{}</A>\n",
                esc(&b.url),
                b.added_unix,
                esc(&b.title)
            ));
        }
        out.push_str("</DL><p>\n");
        out
    }
    pub fn serialize(&self) -> String {
        self.items
            .iter()
            .map(|b| {
                let clean = |v: &str| v.replace(['\t', '\n'], " ");
                format!(
                    "{}\t{}\t{}\t{}",
                    clean(&b.title),
                    clean(&b.url),
                    clean(&b.folder),
                    b.added_unix
                )
            })
            .collect::<Vec<_>>()
            .join("\n")
    }
    pub fn parse(text: &str) -> Self {
        let mut store = BookmarkStore::default();
        for line in text.lines() {
            let f: Vec<&str> = line.split('\t').collect();
            // تحقق مخطط عند القراءة أيضًا: ملف مخزن معبث
            // لا يعرض javascript:/onyx:// كروابط (S45-10).
            if f.len() >= 2 && (f[1].starts_with("http://") || f[1].starts_with("https://")) {
                store.items.push(Bookmark {
                    title: f[0].into(),
                    url: strip_userinfo(f[1]), // TABR-01 ملف قديم
                    folder: f.get(2).unwrap_or(&"").to_string(),
                    added_unix: f.get(3).and_then(|s| s.parse().ok()).unwrap_or(0),
                });
            }
        }
        store
    }
}

// ---------- تاريخ: بحث مرتب وحذف ----------

#[derive(Debug, Default, Clone)]
pub struct HistoryStore {
    pub records: Vec<HistoryRecord>,
}
impl HistoryStore {
    pub fn visit(&mut self, url: &str, title: &str, now_unix: i64) {
        if url.starts_with("onyx://") || url.starts_with("data:") {
            return;
        }
        let clean = strip_userinfo(url); // TABR-01
        let url = clean.as_str();
        if let Some(last) = self.records.last_mut() {
            if last.url == url {
                if !title.is_empty() {
                    last.title = title.to_string();
                }
                last.visited_unix = now_unix;
                return;
            }
        }
        self.records.push(HistoryRecord {
            url: url.to_string(),
            title: title.to_string(),
            visited_unix: now_unix,
        });
    }
    /// قصّ المنتهي باحتفاظ الأصل عبر جسر browser-data
    /// (PAR3-13): افتراضي 90 يومًا، ‎-1 للأبد، وصفر/سالب
    /// آخر يرجع للافتراضي لا لحذف الكل. يعيد عدد
    /// المقصوص. يُنادى عند التحميل وعند كل زيارة عبر
    /// [`Self::visit_with_retention`]/[`Self::parse_with_retention`].
    pub fn prune_expired(&mut self, now_unix: i64, retention_days_pref: i32) -> usize {
        let n = self.records.len();
        self.records
            .retain(|r| !history_record_expired(r.visited_unix, now_unix, retention_days_pref));
        n - self.records.len()
    }
    /// زيارة مع قصّ الاحتفاظ بقيمة pref الحالية
    /// ([`HISTORY_RETENTION_PREF`])؛ يعيد عدد المقصوص.
    /// `visit` وحدها بلا قصّ لمن لا يملك قيمة pref بعد —
    /// لا افتراض صامت يلغي اختيار «للأبد».
    pub fn visit_with_retention(
        &mut self,
        url: &str,
        title: &str,
        now_unix: i64,
        retention_days_pref: i32,
    ) -> usize {
        self.visit(url, title, now_unix);
        self.prune_expired(now_unix, retention_days_pref)
    }
    /// مواقع القمة لاختصارات NTP بعدد الأصل من الجسر
    /// (12، و15 Android) لا رقم من عند shell: أحدث زيارة
    /// لكل رابط، الأحدث أولًا. ترتيب صلة حقيقي بعدّ
    /// زيارات/انتقالات غير موجود في نموذجنا بعد
    /// (PAR3-14) فلا ندّعيه.
    pub fn top_sites(&self, is_android: bool) -> Vec<&HistoryRecord> {
        let mut latest: Vec<&HistoryRecord> = Vec::new();
        for r in &self.records {
            match latest.iter_mut().find(|x| x.url == r.url) {
                Some(slot) if r.visited_unix > slot.visited_unix => *slot = r,
                Some(_) => {}
                None => latest.push(r),
            }
        }
        latest.sort_by_key(|a| std::cmp::Reverse(a.visited_unix));
        latest.truncate(top_sites_limit(is_android));
        latest
    }
    /// بحث: الأحدث أولًا، وتطابق العنوان قبل الرابط.
    pub fn search(&self, query: &str, limit: usize) -> Vec<&HistoryRecord> {
        let q = query.trim().to_lowercase();
        let mut hits: Vec<&HistoryRecord> = self
            .records
            .iter()
            .filter(|r| {
                q.is_empty()
                    || r.title.to_lowercase().contains(&q)
                    || r.url.to_lowercase().contains(&q)
            })
            .collect();
        hits.sort_by(|a, b| {
            let at = a.title.to_lowercase().contains(&q);
            let bt = b.title.to_lowercase().contains(&q);
            bt.cmp(&at).then(b.visited_unix.cmp(&a.visited_unix))
        });
        hits.truncate(limit);
        hits
    }
    pub fn delete_url(&mut self, url: &str) -> usize {
        let n = self.records.len();
        self.records.retain(|r| r.url != url);
        n - self.records.len()
    }
    pub fn delete_since(&mut self, from_unix: i64) -> usize {
        let n = self.records.len();
        self.records.retain(|r| r.visited_unix < from_unix);
        n - self.records.len()
    }
    pub fn serialize(&self) -> String {
        self.records
            .iter()
            .map(|r| {
                format!(
                    "{}\t{}\t{}",
                    r.visited_unix,
                    r.url.replace(['\t', '\n'], " "),
                    r.title.replace(['\t', '\n'], " ")
                )
            })
            .collect::<Vec<_>>()
            .join("\n")
    }
    pub fn parse(text: &str) -> Self {
        let mut records = Vec::new();
        for line in text.lines().filter(|l| !l.is_empty()) {
            let f: Vec<&str> = line.splitn(3, '\t').collect();
            if f.len() == 3 {
                if let Ok(t) = f[0].parse() {
                    records.push(HistoryRecord {
                        visited_unix: t,
                        url: strip_userinfo(f[1]), // TABR-01 ملف قديم
                        title: f[2].into(),
                    });
                    continue;
                }
            }
            // صيغة الشريحة الأولى: رابط وحده في كل سطر.
            records.push(HistoryRecord {
                url: strip_userinfo(line), // TABR-01 ملف قديم
                title: String::new(),
                visited_unix: 0,
            });
        }
        HistoryStore { records }
    }
    /// تحميل مع قصّ احتفاظ الأصل فورًا؛ يعيد المخزن
    /// وعدد المقصوص ليُسجَّل/يُحفظ الملف مقصوصًا.
    pub fn parse_with_retention(
        text: &str,
        now_unix: i64,
        retention_days_pref: i32,
    ) -> (Self, usize) {
        let mut store = Self::parse(text);
        let pruned = store.prune_expired(now_unix, retention_days_pref);
        (store, pruned)
    }
}

// ---------- وسائط/تحديث: جسور media وupdater ----------

/// قرار Widevine بفروع الأصل كاملة عبر جسر media، بدل
/// قرار stage6_core الثلاثي الناقص: لا عرض في ملف Tor
/// (الجلب من Google بلا Tor)، ولا على Linux غير x64،
/// ولا قبل أن تطلب الصفحة Widevine فعلًا (MERGE2 §2.1).
/// أعلام البناء قيمة صريحة يثبّتها المضيف على منصته.
/// تفعيل CDM الفعلي يحتاج مقابلًا عندنا (بند 6).
pub fn drm_decision(
    flags: BuildFlags,
    is_tor_profile: bool,
    widevine_opted_in: bool,
    ask_widevine_install: bool,
    page_requested_widevine: bool,
) -> DrmOptInDecision {
    bridge_drm_opt_in_decision(
        flags,
        is_tor_profile,
        widevine_opted_in,
        ask_widevine_install,
        page_requested_widevine,
    )
}

/// حجم Bitmap معاينة PDF من حجم الصفحة بالنقاط بحساب
/// المحوّل المترجم (300/72 ثم سقف) عبر جسر media.
pub fn pdf_preview_bitmap_size(width_points: f32, height_points: f32) -> (i32, i32) {
    let size = bridge_pdf_bitmap_size(SizeF {
        width: width_points,
        height: height_points,
    });
    (size.width, size.height)
}

/// هل قناة بيان التحديث هي قناة هذا البناء بقواعد
/// الأصل؟ البيان يحمل قناة التغذية المطبّعة (`stable`
/// أو `stable-arm64`)، والبناء يطبع قناته عبر جسر
/// updater (`release`→`stable`، وغير x86_64 يلحقه
/// `-arm64`) بدل مقارنة نصية خام ترفض `stable` لبناء
/// `release` أو تقبل معمارية خاطئة (MERGE2 §2.4).
/// مالك stage6 يستبدل مقارنته الخام بهذا أو يمرر
/// [`browser_update_channel`] قناةً لـ`decide_update`.
pub fn update_channel_matches(
    manifest_channel: &str,
    build_channel: &str,
    os_architecture: &str,
) -> bool {
    manifest_channel == browser_update_channel(build_channel, os_architecture)
}

// ---------- أذونات مواقع ----------

use onyx_rust_permissions::shell_bridge::{
    decide_request as bridge_decide_request, decision_for, parse_rules_tsv, serialize_rules_tsv,
    set_rule, PermissionRule,
};
/// أنواع الإذن وقراره وتقنين أصله من جسر
/// `onyx-rust-permissions` بدل المكرر المحلي
/// (C6-INT-WALLET): المفاتيح وبتات CEF وصيغة
/// `permissions.txt` مطابقة حرفيًا، والأسماء القديمة
/// باقية لمستدعي shell (`pages_stage45`/`ffi`).
/// عمر الإذن وحارس حساب المحفظة الفارغ (REV4-15)
/// معاد تصديرهما لمالك الواجهة/التخزين: لا تخزين
/// انتهاء بعد (عمود TSV رابع يكسر الصيغة الحالية).
pub use onyx_rust_permissions::shell_bridge::{
    lifetime_expired, lifetime_expiry, normalize_permission_origin, sanitized_accepted_accounts,
    wallet_origin_accepted, LifetimeExpiry, PermissionDecision, SitePermission,
};

/// مخزن قواعد الأذونات: الحقل العام ثلاثيات كما كان
/// (توافق `pages_stage45`)، وكل منطق الضبط/القرار/
/// التحليل/التسلسل مفوّض لجسر permissions بدل تكراره.
#[derive(Debug, Default, Clone)]
pub struct PermissionStore {
    pub rules: Vec<(String, SitePermission, PermissionDecision)>,
}

impl PermissionStore {
    fn bridge_rules(&self) -> Vec<PermissionRule> {
        self.rules
            .iter()
            .map(|(origin, permission, decision)| PermissionRule {
                origin: origin.clone(),
                permission: *permission,
                decision: *decision,
            })
            .collect()
    }
    fn from_bridge_rules(rules: Vec<PermissionRule>) -> Self {
        PermissionStore {
            rules: rules
                .into_iter()
                .map(|r| (r.origin, r.permission, r.decision))
                .collect(),
        }
    }
    pub fn set(&mut self, origin: &str, perm: SitePermission, decision: PermissionDecision) {
        let mut rules = self.bridge_rules();
        set_rule(&mut rules, origin, perm, decision);
        *self = Self::from_bridge_rules(rules);
    }
    pub fn decision(&self, origin: &str, perm: SitePermission) -> PermissionDecision {
        decision_for(&self.bridge_rules(), origin, perm)
    }
    /// قرار طلب CEF كامل: أي حظر = رفض، الكل سماح = قبول،
    /// وإلا نسأل المستخدم (لا سماح صامت أبدًا).
    pub fn decide_request(&self, origin: &str, perms: &[SitePermission]) -> PermissionDecision {
        bridge_decide_request(&self.bridge_rules(), origin, perms)
    }
    pub fn serialize(&self) -> String {
        serialize_rules_tsv(&self.bridge_rules())
    }
    pub fn parse(text: &str) -> Self {
        Self::from_bridge_rules(parse_rules_tsv(text))
    }
}

// ---------- مسح بيانات التصفح ----------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClearRange {
    LastHour,
    LastDay,
    LastWeek,
    LastFourWeeks,
    AllTime,
}
impl ClearRange {
    pub fn from_unix(&self, now_unix: i64) -> i64 {
        match self {
            ClearRange::LastHour => now_unix - 3600,
            ClearRange::LastDay => now_unix - 86_400,
            ClearRange::LastWeek => now_unix - 7 * 86_400,
            ClearRange::LastFourWeeks => now_unix - 28 * 86_400,
            ClearRange::AllTime => 0,
        }
    }
    pub fn key(&self) -> &'static str {
        match self {
            ClearRange::LastHour => "hour",
            ClearRange::LastDay => "day",
            ClearRange::LastWeek => "week",
            ClearRange::LastFourWeeks => "4weeks",
            ClearRange::AllTime => "all",
        }
    }
    pub fn from_key(s: &str) -> Option<Self> {
        Some(match s {
            "hour" => ClearRange::LastHour,
            "day" => ClearRange::LastDay,
            "week" => ClearRange::LastWeek,
            "4weeks" => ClearRange::LastFourWeeks,
            "all" => ClearRange::AllTime,
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ClearPlan {
    pub history: bool,
    pub downloads_list: bool,
    pub cookies_and_site_data: bool,
    pub cache: bool,
    pub passwords: bool,
    pub site_permissions: bool,
}
impl ClearPlan {
    /// الافتراضي كما Brave/Chromium: تاريخ وكوكيز وكاش،
    /// وكلمات المرور والأذونات لا تُمسح إلا باختيار صريح.
    pub fn basic() -> Self {
        ClearPlan {
            history: true,
            downloads_list: false,
            cookies_and_site_data: true,
            cache: true,
            passwords: false,
            site_permissions: false,
        }
    }
}

#[cfg(test)]
mod stage4_tests {
    use super::*;

    #[test]
    fn download_manager_transitions_and_unique_names() {
        let mut m = DownloadManager::default();
        let idx = m.add(
            DownloadRecord {
                url: "https://x/file.zip".into(),
                file_name: "file.zip".into(),
                received_bytes: 0,
                total_bytes: 100,
                state: DownloadState::InProgress,
                ..Default::default()
            },
            &["file.zip".to_string()],
        );
        assert_eq!(m.items[idx].file_name, "file (1).zip");
        assert!(!m.apply(idx, DownloadAction::Resume));
        assert!(m.apply(idx, DownloadAction::Pause));
        assert!(m.apply(idx, DownloadAction::Resume));
        m.update_progress(idx, 50, 100);
        assert_eq!(m.items[idx].percent(), Some(50));
        assert!(m.apply(idx, DownloadAction::Cancel));
        assert!(m.apply(idx, DownloadAction::Retry));
        assert_eq!(m.items[idx].received_bytes, 0);
        assert!(is_dangerous_file("setup.EXE"));
        assert!(is_dangerous_file("setup.msi "));
        assert!(is_dangerous_file("page.html"));
        assert!(is_dangerous_file("image.svg"));
        assert!(!is_dangerous_file("photo.png"));
        assert_eq!(safe_file_name("CON", "https://x/"), "_CON");
        assert_eq!(eta_seconds(50, 150, 10), Some(10));
        let round = DownloadManager::parse_all(&m.serialize_all());
        assert_eq!(round.items.len(), 1);
    }

    #[test]
    fn bookmarks_manager_import_export_dedupe() {
        let mut s = BookmarkStore::default();
        let html = "<DL><DT><A HREF=\"https://a.example\">A</A>\
                    <DT><A HREF=\"https://b.example\">B</A></DL>";
        assert_eq!(s.import_html(html, "مستورد", 10), 2);
        assert_eq!(s.import_html(html, "مستورد", 11), 0);
        assert_eq!(s.folders(), vec!["مستورد".to_string()]);
        s.rename_folder("مستورد", "قراءة");
        assert_eq!(s.search("a.example").len(), 1);
        let exported = s.export_html();
        let mut s2 = BookmarkStore::default();
        assert_eq!(s2.import_html(&exported, "", 12), 2);
        assert!(s.remove("https://a.example"));
        let round = BookmarkStore::parse(&s.serialize());
        assert_eq!(round.items.len(), 1);
    }

    #[test]
    fn bookmarks_entities_folders_dates_unicode() {
        let html = "<DL><DT><H3>قراءة</H3><DL><DT>            <A HREF='https://a.example/?x=1&amp;y=2' ADD_DATE='123'>İstanbul &amp; أكثر</A>            </DL></DL>";
        let detailed = import_bookmarks_detailed(html);
        assert_eq!(detailed.len(), 1);
        assert_eq!(detailed[0].0, "İstanbul & أكثر");
        assert_eq!(detailed[0].1, "https://a.example/?x=1&y=2");
        assert_eq!(detailed[0].2, "قراءة");
        assert_eq!(detailed[0].3, 123);
        // مخزن معبث لا يعرض روابط خطرة.
        let store = BookmarkStore::parse(
            "x\tjavascript:alert(1)\t\t0\ny\tonyx://settings\t\t0\nz\thttps://ok.example\t\t0",
        );
        assert_eq!(store.items.len(), 1);
        // تصدير ثم استيراد لا يضاعف الكيانات.
        let mut s = BookmarkStore::default();
        s.import_html(html, "", 9);
        let exported = s.export_html();
        assert!(!exported.contains("&amp;amp;"));
        let mut s2 = BookmarkStore::default();
        assert_eq!(s2.import_html(&exported, "", 10), 1);
        assert_eq!(s2.items[0].url, "https://a.example/?x=1&y=2");
    }

    #[test]
    fn permission_origin_trailing_slash_same_decision() {
        let mut p = PermissionStore::default();
        p.set(
            "https://meet.example/",
            SitePermission::Notifications,
            PermissionDecision::Block,
        );
        assert_eq!(
            p.decision("https://meet.example", SitePermission::Notifications),
            PermissionDecision::Block
        );
        assert_eq!(
            p.decide_request("https://meet.example/", &[SitePermission::Notifications]),
            PermissionDecision::Block
        );
    }

    #[test]
    fn history_store_search_delete_clear_ranges() {
        let mut h = HistoryStore::default();
        h.visit("https://a.example", "Alpha", 100);
        h.visit("onyx://settings", "", 101);
        h.visit("https://b.example/alpha", "Beta", 200);
        assert_eq!(h.records.len(), 2);
        let hits = h.search("alpha", 10);
        assert_eq!(hits[0].title, "Alpha");
        assert_eq!(h.delete_since(150), 1);
        assert_eq!(ClearRange::LastHour.from_unix(10_000), 6_400);
        assert_eq!(ClearRange::AllTime.from_unix(10_000), 0);
        let round = HistoryStore::parse(&h.serialize());
        assert_eq!(round.records.len(), 1);
        assert_eq!(
            HistoryStore::parse("https://old.example\n").records.len(),
            1
        );
    }

    #[test]
    fn permissions_never_silent_allow() {
        let mut p = PermissionStore::default();
        let origin = "https://meet.example";
        assert_eq!(
            p.decide_request(origin, &[SitePermission::Camera]),
            PermissionDecision::Ask
        );
        p.set(origin, SitePermission::Camera, PermissionDecision::Allow);
        p.set(
            origin,
            SitePermission::Microphone,
            PermissionDecision::Block,
        );
        assert_eq!(
            p.decide_request(
                origin,
                &[SitePermission::Camera, SitePermission::Microphone]
            ),
            PermissionDecision::Block
        );
        assert_eq!(
            SitePermission::from_cef_bits(
                SitePermission::Camera.cef_bit() | SitePermission::Location.cef_bit()
            ),
            vec![SitePermission::Camera, SitePermission::Location]
        );
        let round = PermissionStore::parse(&p.serialize());
        assert_eq!(
            round.decision(origin, SitePermission::Camera),
            PermissionDecision::Allow
        );
        p.set(origin, SitePermission::Camera, PermissionDecision::Ask);
        assert_eq!(
            p.decision(origin, SitePermission::Camera),
            PermissionDecision::Ask
        );
        assert!(!ClearPlan::basic().passwords);
    }
}

#[cfg(test)]
mod bridge_tests {
    use super::*;

    const NOW: i64 = 1_800_000_000;
    const DAY: i64 = 86_400;

    fn rec(url: &str, visited: i64) -> HistoryRecord {
        HistoryRecord {
            url: url.into(),
            title: String::new(),
            visited_unix: visited,
        }
    }

    #[test]
    fn history_retention_prune_uses_bridge_branches() {
        assert_eq!(HISTORY_RETENTION_PREF, "brave.history.retention_days");
        assert_eq!(HISTORY_RETENTION_DEFAULT_DAYS, 90);
        assert_eq!(HISTORY_KEEP_FOREVER, -1);
        let cutoff = NOW - 90 * DAY;
        let mut h = HistoryStore {
            records: vec![
                rec("https://old.example", cutoff - 1),
                rec("https://edge.example", cutoff),
                rec("https://new.example", NOW),
                rec("https://notime.example", 0),
            ],
        };
        // عند الحد يبقى، وقبله وبلا وقت ينتهيان.
        assert_eq!(h.prune_expired(NOW, HISTORY_RETENTION_DEFAULT_DAYS), 2);
        assert_eq!(h.records.len(), 2);
        // صفر يرجع للافتراضي لا لحذف الكل.
        let mut h2 = HistoryStore {
            records: vec![rec("https://a.example", NOW - DAY)],
        };
        assert_eq!(h2.prune_expired(NOW, 0), 0);
        // -1 للأبد: لا قصّ ولو قديمًا جدًا.
        assert_eq!(h2.prune_expired(NOW, HISTORY_KEEP_FOREVER), 0);
        h2.records.push(rec("https://ancient.example", 1));
        assert_eq!(h2.prune_expired(NOW, HISTORY_KEEP_FOREVER), 0);
        assert_eq!(h2.records.len(), 2);
    }

    #[test]
    fn history_visit_and_parse_with_retention() {
        let mut h = HistoryStore {
            records: vec![rec("https://old.example", NOW - 100 * DAY)],
        };
        let pruned = h.visit_with_retention("https://new.example", "N", NOW, 90);
        assert_eq!(pruned, 1);
        assert_eq!(h.records.len(), 1);
        assert_eq!(h.records[0].url, "https://new.example");
        let text = format!(
            "{}\thttps://old.example\tO\n{NOW}\thttps://new.example\tN",
            NOW - 100 * DAY
        );
        let (store, pruned) = HistoryStore::parse_with_retention(&text, NOW, 90);
        assert_eq!(pruned, 1);
        assert_eq!(store.records.len(), 1);
    }

    #[test]
    fn top_sites_limit_and_dedupe_from_bridge() {
        let mut h = HistoryStore::default();
        for i in 0..20 {
            h.records
                .push(rec(&format!("https://s{i}.example"), NOW + i));
        }
        h.records.push(rec("https://s0.example", NOW + 100));
        let top = h.top_sites(false);
        assert_eq!(top.len(), 12);
        assert_eq!(top[0].url, "https://s0.example");
        assert_eq!(h.top_sites(true).len(), 15);
    }

    fn download(name: &str) -> DownloadRecord {
        DownloadRecord {
            url: format!("https://x/{name}"),
            file_name: name.into(),
            received_bytes: 100,
            total_bytes: 100,
            state: DownloadState::InProgress,
            ..Default::default()
        }
    }

    #[test]
    fn download_completion_gate_iptc_full_cycle() {
        let mut m = DownloadManager::default();
        let idx = m.add(download("photo.jpg"), &[]);
        // صورة مدعومة والأعلى جاهز: يبدأ التجريد ويحظر.
        assert_eq!(
            m.completion_decision(idx, true, true, || true),
            Some(DownloadCompletion::BlockedStrippingStarted)
        );
        assert!(m.iptc_stripping_in_flight(idx));
        assert_eq!(m.items[idx].state, DownloadState::InProgress);
        // أثناء التجريد يبقى محجوبًا بلا استدعاء أعلى.
        assert_eq!(
            m.completion_decision(idx, true, true, || panic!("no upstream")),
            Some(DownloadCompletion::BlockedStrippingInFlight)
        );
        // رد التجريد ثم مرور ثانٍ: جاهز ويُعلَّم مكتملًا.
        assert!(m.on_iptc_stripped(idx, true));
        assert!(!m.iptc_stripping_in_flight(idx));
        assert_eq!(
            m.completion_decision(idx, true, true, || panic!("no upstream")),
            Some(DownloadCompletion::Ready)
        );
        assert_eq!(m.items[idx].state, DownloadState::Complete);
        // مكتمل أصلًا: لا بوابة ثانية.
        assert_eq!(m.completion_decision(idx, true, true, || true), None);
    }

    #[test]
    fn download_completion_gate_delegate_and_upstream_not_ready() {
        let mut m = DownloadManager::default();
        let a = m.add(download("a.zip"), &[]);
        // غير صورة مدعومة: تفويض أعلى.
        assert_eq!(
            m.completion_decision(a, true, false, || true),
            Some(DownloadCompletion::Ready)
        );
        let b = m.add(download("b.jpg"), &[]);
        // الميزة مطفأة والأعلى غير جاهز.
        assert_eq!(
            m.completion_decision(b, false, true, || false),
            Some(DownloadCompletion::BlockedUpstreamNotReady)
        );
        assert_eq!(m.items[b].state, DownloadState::InProgress);
        // صورة والأعلى غير جاهز: حظر بلا حالة تجريد.
        assert_eq!(
            m.completion_decision(b, true, true, || false),
            Some(DownloadCompletion::BlockedUpstreamNotReady)
        );
        assert!(!m.iptc_stripping_in_flight(b));
        assert!(!m.on_iptc_stripped(b, true));
        assert_eq!(m.completion_decision(99, true, true, || true), None);
    }

    #[test]
    fn clear_finished_keeps_pending_danger() {
        let mut m = DownloadManager::default();
        m.add(download("run.zip"), &[]);
        let mut danger = download("setup.exe");
        danger.state = DownloadState::PendingDanger;
        m.add(danger, &[]);
        let mut done = download("done.zip");
        done.state = DownloadState::Complete;
        m.add(done, &[]);
        m.clear_finished();
        let names: Vec<&str> = m.items.iter().map(|r| r.file_name.as_str()).collect();
        assert_eq!(names, vec!["run.zip", "setup.exe"]);
    }

    #[test]
    fn drm_decision_bridge_branches() {
        let desktop = BuildFlags::BRAVE_COMPONENT_CONFIG;
        assert_eq!(
            drm_decision(desktop, false, false, true, true),
            DrmOptInDecision::AskUserToEnable
        );
        // Tor: لا عرض ولو طلبت الصفحة (تسريب MERGE2 §2.1).
        assert_eq!(
            drm_decision(desktop, true, false, true, true),
            DrmOptInDecision::Blocked
        );
        // الصفحة لم تطلب: لا عرض استباقي.
        assert_eq!(
            drm_decision(desktop, false, false, true, false),
            DrmOptInDecision::Blocked
        );
        // Linux غير x64: لا عرض.
        let linux_arm = BuildFlags {
            is_linux: true,
            arch_cpu_x86_64: false,
            ..desktop
        };
        assert_eq!(
            drm_decision(linux_arm, false, false, true, true),
            DrmOptInDecision::Blocked
        );
        // موافقة قائمة: تشغيل.
        assert_eq!(
            drm_decision(desktop, true, true, false, false),
            DrmOptInDecision::PlayWithWidevine
        );
        assert_eq!(WIDEVINE_OPTED_IN_PREF, "brave.widevine_opted_in");
        assert_eq!(ASK_WIDEVINE_INSTALL_PREF, "brave.ask_widevine_install");
        assert_eq!([ASK_WIDEVINE_INSTALL_DEFAULT], [true]);
    }

    #[test]
    fn pdf_bitmap_and_update_channel_from_bridges() {
        assert_eq!(pdf_preview_bitmap_size(72.0, 72.0), (300, 300));
        assert_eq!(pdf_preview_bitmap_size(100.0, 50.0), (417, 209));
        // release على x86_64 يقبل stable ويرفض beta.
        assert!(update_channel_matches("stable", "release", "x86_64"));
        assert!(!update_channel_matches("beta", "release", "x86_64"));
        // على arm64 لا يقبل إلا stable-arm64.
        assert!(update_channel_matches("stable-arm64", "release", "arm64"));
        assert!(!update_channel_matches("stable", "release", "arm64"));
        assert!(update_channel_matches("nightly-arm64", "nightly", "arm64"));
        assert!(!omaha4_built_for(true, false));
        assert!(omaha4_built_for(true, true));
    }

    #[test]
    fn wallet_security_privacy_bridges_wired() {
        // C6-INT-WALLET أذونات: صيغة TSV حرفيًا عبر
        // جسر permissions، وآخر قاعدة تكسب، وAsk يحذف.
        let p = PermissionStore::parse(
            "https://meet.example\tcamera\tallow\n\
             https://meet.example\tcamera\tblock\n\
             https://meet.example\tunknown\tallow\n\
             bad-line",
        );
        assert_eq!(p.serialize(), "https://meet.example\tcamera\tblock");
        assert_eq!(
            p.decision("https://meet.example/", SitePermission::Camera),
            PermissionDecision::Block
        );
        // عمر الإذن من المنطق المترجم وحارس الحساب
        // الفارغ (REV4-15) متاحان بلا تخزين جديد.
        assert_eq!(lifetime_expiry(0, NOW), Some(LifetimeExpiry::PageClose));
        assert_eq!(lifetime_expiry(3, NOW), Some(LifetimeExpiry::Forever));
        assert!(matches!(
            lifetime_expiry(1, NOW),
            Some(LifetimeExpiry::AtUnix(t)) if t > NOW && !lifetime_expired(t, NOW)
        ));
        assert_eq!(lifetime_expiry(9, NOW), None);
        assert!(!wallet_origin_accepted(
            "https://evil.example",
            &[String::new()]
        ));
        assert_eq!(
            sanitized_accepted_accounts(&[String::new(), "acct".into()]),
            vec!["acct".to_string()]
        );
        // أمان: ملف خطر من جسر security، والمجهول ليس آمنًا.
        assert!(is_dangerous_file("setup.EXE..."));
        assert!(!is_dangerous_file("photo.png"));
        assert_eq!(threat_verdict(&[]), ThreatVerdict::Unknown);
        assert_eq!(safe_browsing_threat_verdict(999), ThreatVerdict::Unknown);
        // GPC: إطفاء المستخدم يعمل بلا سياسة، والسياسة تحسم.
        assert_eq!(GPC_PREF, "brave.global_privacy_control_enabled");
        assert_eq!(gpc_header_for(true, None), Some(("Sec-GPC", "1")));
        assert_eq!(gpc_header_for(false, None), None);
        assert_eq!(gpc_header_for(false, Some(true)), Some(("Sec-GPC", "1")));
        assert_eq!(gpc_header_for(true, Some(false)), None);
    }

    #[test]
    fn tabr01_userinfo_never_persisted() {
        // اعتماد وهمي لا يظهر في أي مسلسلة حفظ.
        let fake = "http://fakeuser:fakepass123@127.0.0.1:9/page?x=1";
        assert_eq!(strip_userinfo(fake), "http://127.0.0.1:9/page?x=1");
        assert_eq!(
            strip_userinfo("https://a.example/@user"),
            "https://a.example/@user"
        );
        assert_eq!(strip_userinfo("onyx://newtab"), "onyx://newtab");
        let mut h = HistoryStore::default();
        h.visit(fake, "t", 100);
        assert!(!h.serialize().contains("fakepass123"));
        assert!(!h.serialize().contains("fakeuser"));
        let old = HistoryStore::parse(&format!("100\t{fake}\tt"));
        assert!(!old.serialize().contains("fakepass123"));
        let mut b = BookmarkStore::default();
        assert!(b.add(Bookmark {
            title: "t".into(),
            url: fake.into(),
            folder: String::new(),
            added_unix: 1
        }));
        assert!(!b.serialize().contains("fakepass123"));
        assert!(!b.export_html().contains("fakepass123"));
        let mut d = DownloadManager::default();
        d.add(
            DownloadRecord {
                url: fake.into(),
                file_name: "f.bin".into(),
                ..Default::default()
            },
            &[],
        );
        assert!(!d.items[0].url.contains("fakepass123"));
    }
}
