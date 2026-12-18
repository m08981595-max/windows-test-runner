// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! جسر دمج shell (فريق C6-WALLET) — طبقة إعادة بناء من
//! عندنا وفق SPEC-AR.md بند 22، ليست ترجمة حرفية. غرضها
//! أن يستهلك `crates/shell` قرار أذونات المواقع بدلالاته
//! الحالية حرفيًا (`data_stage4::PermissionStore` +
//! `pages_stage45::permission_decide` + صيغة
//! `permissions.txt`) من هنا، وأن يأخذ عمر الإذن من
//! المنطق المترجم (`permission_lifetime_utils`) بدل
//! إعادة اشتقاقه، مع حارس حد ربط لمعرّف الحساب الفارغ
//! (REV4-15). خطوات الربط في `docs/TEAM6-WALLET-AR.md`.
//!
//! حدود: تقنين الأصل هنا بدلالات shell (`vault::origin_of`)
//! لا GURL كامل؛ REV4-03 باقٍ على حد Chromium الحقيقي
//! (IDN/ترميز) ولا يُدّعى إغلاقه بهذا الجسر.

use crate::bounds::{
    CommandLine, ContentSettingsType, Gurl, MessageIdL10n, PermissionRequest, RequestType,
};
use crate::brave_wallet_permission_context::is_accepted;
use crate::permission_lifetime_utils::create_permission_lifetime_options;

/// أنواع إذن shell السبعة بمفاتيحها وبتات CEF كما هي
/// (`cef_permission_request_types_t` في `data_stage4`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SitePermission {
    Camera,
    Microphone,
    Location,
    Notifications,
    Clipboard,
    Midi,
    ProtectedMedia,
}

impl SitePermission {
    pub fn key(&self) -> &'static str {
        match self {
            SitePermission::Camera => "camera",
            SitePermission::Microphone => "microphone",
            SitePermission::Location => "location",
            SitePermission::Notifications => "notifications",
            SitePermission::Clipboard => "clipboard",
            SitePermission::Midi => "midi",
            SitePermission::ProtectedMedia => "protected_media",
        }
    }
    pub fn from_key(s: &str) -> Option<Self> {
        Some(match s {
            "camera" => SitePermission::Camera,
            "microphone" => SitePermission::Microphone,
            "location" => SitePermission::Location,
            "notifications" => SitePermission::Notifications,
            "clipboard" => SitePermission::Clipboard,
            "midi" => SitePermission::Midi,
            "protected_media" => SitePermission::ProtectedMedia,
            _ => return None,
        })
    }
    pub fn cef_bit(&self) -> u32 {
        match self {
            SitePermission::Camera => 1 << 2,
            SitePermission::Clipboard => 1 << 4,
            SitePermission::Location => 1 << 8,
            SitePermission::Microphone => 1 << 12,
            SitePermission::Midi => 1 << 13,
            SitePermission::Notifications => 1 << 15,
            SitePermission::ProtectedMedia => 1 << 18,
        }
    }
    /// ترتيب shell نفسه في `from_cef_bits`.
    pub fn from_cef_bits(bits: u32) -> Vec<Self> {
        [
            SitePermission::Camera,
            SitePermission::Microphone,
            SitePermission::Location,
            SitePermission::Notifications,
            SitePermission::Clipboard,
            SitePermission::Midi,
            SitePermission::ProtectedMedia,
        ]
        .into_iter()
        .filter(|p| bits & p.cef_bit() != 0)
        .collect()
    }
}

/// قرار الإذن كما shell: سؤال/سماح/حظر، ورمزه لمضيف
/// CEF ‏(0/1/2) كما `onyx_permission_decide`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PermissionDecision {
    Ask,
    Allow,
    Block,
}

impl PermissionDecision {
    pub fn ffi_code(&self) -> i32 {
        match self {
            PermissionDecision::Ask => 0,
            PermissionDecision::Allow => 1,
            PermissionDecision::Block => 2,
        }
    }
}

/// قاعدة محفوظة واحدة: أصل مقنّن + نوع + قرار.
/// `Ask` لا يُحفظ أبدًا (غياب القاعدة يعني اسأل).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PermissionRule {
    pub origin: String,
    pub permission: SitePermission,
    pub decision: PermissionDecision,
}

/// تقنين أصل الإذن بدلالات shell حرفيًا
/// (`normalize_permission_origin`): `origin_of` إن نجح،
/// وإلا قصّ/حذف شرطات ختامية/تصغير أحرف.
pub fn normalize_permission_origin(origin: &str) -> String {
    origin_of(origin.trim()).unwrap_or_else(|| origin.trim().trim_end_matches('/').to_lowercase())
}

/// نسخة `shell::vault::origin_of` نفسها (انظر جسر
/// passwords-core للتوثيق الكامل)؛ مكررة هنا لأن الحزم
/// لا تعتمد بعضها بعضًا وكل جسر يقف وحده عند الربط.
fn origin_of(url: &str) -> Option<String> {
    let (scheme_raw, rest) = url.split_once("://")?;
    let scheme = scheme_raw.to_ascii_lowercase();
    if scheme != "http" && scheme != "https" {
        return None;
    }
    let hostport = rest.split(['/', '?', '#']).next()?;
    if hostport.is_empty() || hostport.contains('@') {
        return None;
    }
    let (host, port) = if let Some(stripped) = hostport.strip_prefix('[') {
        let (h, tail) = stripped.split_once(']')?;
        let port = if tail.is_empty() {
            None
        } else {
            Some(tail.strip_prefix(':')?.parse::<u16>().ok()?)
        };
        (format!("[{}]", h.to_ascii_lowercase()), port)
    } else if let Some((h, p)) = hostport.rsplit_once(':') {
        (h.to_ascii_lowercase(), Some(p.parse::<u16>().ok()?))
    } else {
        (hostport.to_ascii_lowercase(), None)
    };
    if host.is_empty()
        || !host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '[' | ']' | ':'))
    {
        return None;
    }
    let default_port = if scheme == "https" { 443 } else { 80 };
    match port {
        Some(p) if p != default_port => Some(format!("{scheme}://{host}:{p}")),
        _ => Some(format!("{scheme}://{host}")),
    }
}

/// ضبط قاعدة كما `PermissionStore::set`: استبدال القائم
/// لنفس الأصل+النوع، و`Ask` يحذف ولا يحفظ.
pub fn set_rule(
    rules: &mut Vec<PermissionRule>,
    origin: &str,
    permission: SitePermission,
    decision: PermissionDecision,
) {
    let origin = normalize_permission_origin(origin);
    rules.retain(|r| !(r.origin == origin && r.permission == permission));
    if decision != PermissionDecision::Ask {
        rules.push(PermissionRule {
            origin,
            permission,
            decision,
        });
    }
}

/// قرار نوع واحد: قاعدة محفوظة وإلا اسأل.
pub fn decision_for(
    rules: &[PermissionRule],
    origin: &str,
    permission: SitePermission,
) -> PermissionDecision {
    let origin = normalize_permission_origin(origin);
    rules
        .iter()
        .find(|r| r.origin == origin && r.permission == permission)
        .map(|r| r.decision)
        .unwrap_or(PermissionDecision::Ask)
}

/// قرار طلب كامل كما `decide_request`: أي حظر = حظر،
/// الكل سماح (وقائمة غير فارغة) = سماح، وإلا اسأل.
/// لا سماح صامت أبدًا، والطلب الفارغ سؤال لا سماح.
pub fn decide_request(
    rules: &[PermissionRule],
    origin: &str,
    permissions: &[SitePermission],
) -> PermissionDecision {
    let mut all_allow = !permissions.is_empty();
    for p in permissions {
        match decision_for(rules, origin, *p) {
            PermissionDecision::Block => return PermissionDecision::Block,
            PermissionDecision::Ask => all_allow = false,
            PermissionDecision::Allow => {}
        }
    }
    if all_allow {
        PermissionDecision::Allow
    } else {
        PermissionDecision::Ask
    }
}

/// تحليل `permissions.txt` كما `PermissionStore::parse`
/// حرفيًا: سطور `origin\tkey\tallow|block` بثلاثة حقول
/// بالضبط، ومفتاح مجهول أو قرار غيرهما يُتخطى، وآخر
/// قاعدة لنفس الأصل+النوع تكسب (عبر [`set_rule`]).
pub fn parse_rules_tsv(text: &str) -> Vec<PermissionRule> {
    let mut rules = Vec::new();
    for line in text.lines() {
        let f: Vec<&str> = line.split('\t').collect();
        if f.len() == 3 {
            if let Some(p) = SitePermission::from_key(f[1]) {
                let d = match f[2] {
                    "allow" => PermissionDecision::Allow,
                    "block" => PermissionDecision::Block,
                    _ => continue,
                };
                set_rule(&mut rules, f[0], p, d);
            }
        }
    }
    rules
}

/// تسلسل القواعد لصيغة `permissions.txt` كما
/// `PermissionStore::serialize`: أسطر مفصولة بـ`\n`
/// بلا ختامية، و`Ask` (إن وُجد يدويًا) يُكتب `ask`
/// كما shell وإن كان تحليله يتخطاه عند القراءة.
pub fn serialize_rules_tsv(rules: &[PermissionRule]) -> String {
    rules
        .iter()
        .map(|r| {
            format!(
                "{}\t{}\t{}",
                r.origin,
                r.permission.key(),
                match r.decision {
                    PermissionDecision::Allow => "allow",
                    PermissionDecision::Block => "block",
                    PermissionDecision::Ask => "ask",
                }
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// بديل `pages_stage45::permission_decide` المباشر بلا
/// قراءة ملف (shell يقرأ `permissions.txt` ويمرر نصه):
/// بتات CEF مجهولة = حظر 2 فورًا، وإلا قرار الطلب
/// برمز FFI ‏(0 اسأل/1 سماح/2 حظر).
pub fn decide_from_tsv(permissions_tsv: &str, origin: &str, cef_bits: u32) -> i32 {
    let rules = parse_rules_tsv(permissions_tsv);
    let perms = SitePermission::from_cef_bits(cef_bits);
    let known: u32 = perms.iter().fold(0, |acc, p| acc | p.cef_bit());
    if cef_bits & !known != 0 {
        return PermissionDecision::Block.ffi_code();
    }
    decide_request(&rules, origin, &perms).ffi_code()
}

/// عمر إذن مختار بفهرس خيارات الأصل الأربعة
/// (0 حتى إغلاق الصفحة/1 ‏24 ساعة/2 أسبوع/3 للأبد).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LifetimeExpiry {
    /// حتى إغلاق الصفحة: لا يُحفظ على القرص؛ shell
    /// يبقيه في ذاكرة الجلسة ويمسحه عند الإغلاق.
    PageClose,
    /// ينتهي عند وقت Unix هذا (ثوانٍ)؛ بعده يعود اسأل.
    AtUnix(i64),
    /// بلا انتهاء.
    Forever,
}

/// تحويل فهرس خيار العمر إلى انتهاء، والمدد من المنطق
/// المترجم [`create_permission_lifetime_options`] لا
/// أرقامًا من عندنا (العناوين معرّفات رسائل الأصل؛
/// shell يعرض نصوصه بترتيب الفهارس نفسه). فهرس خارج
/// الأربعة `None` فلا يُضبط عمر صامتًا.
pub fn lifetime_expiry(option_index: usize, now_unix: i64) -> Option<LifetimeExpiry> {
    let options = create_permission_lifetime_options(&MessageIdL10n, &CommandLine::new());
    let option = options.get(option_index)?;
    match option.lifetime {
        None => Some(LifetimeExpiry::Forever),
        Some(delta) if delta.is_zero() => Some(LifetimeExpiry::PageClose),
        Some(delta) => Some(LifetimeExpiry::AtUnix(
            now_unix.saturating_add(delta.in_seconds()),
        )),
    }
}

/// هل انتهى إذن محفوظ بانتهاء [`LifetimeExpiry::AtUnix`]؟
/// عند لحظة الانتهاء نفسها منتهٍ (يعود اسأل).
pub fn lifetime_expired(expiry_unix: i64, now_unix: i64) -> bool {
    now_unix >= expiry_unix
}

/// حارس حد الربط لـREV4-15: معرّفات حسابات مقبولة
/// لطلب إذن محفظة بعد إسقاط الفارغ منها. الدالة
/// الحرفية [`is_accepted`] تطابق لاحقة فارغة مع أي
/// مضيف، ففارغ واحد في القائمة يقبل كل الطلبات؛
/// الحارس هنا عند الحد لا تعديل للحرفية.
pub fn sanitized_accepted_accounts(accounts: &[String]) -> Vec<String> {
    accounts.iter().filter(|a| !a.is_empty()).cloned().collect()
}

/// هل أصل الطلب مقبول لحسابات محفظة؟ تفويض للحرفية
/// [`is_accepted`] بعد حارس REV4-15. `requesting_origin`
/// كما يمرره حد الربط (Gurl الحدّي؛ تقنينه الكامل
/// REV4-03 باقٍ على Chromium الحقيقي).
pub fn wallet_origin_accepted(requesting_origin: &str, accounts: &[String]) -> bool {
    let request = PermissionRequest::new(
        false,
        RequestType::KOther,
        Gurl::new(requesting_origin),
        ContentSettingsType(0),
    );
    is_accepted(&request, &sanitized_accepted_accounts(accounts))
}

#[cfg(test)]
mod tests {
    use super::*;

    const CAM: u32 = 1 << 2;
    const MIC: u32 = 1 << 12;

    #[test]
    fn decide_from_tsv_matches_shell() {
        let tsv = "https://example.com\tcamera\tallow\nhttps://example.com\tmicrophone\tblock";
        assert_eq!(decide_from_tsv(tsv, "https://EXAMPLE.com:443/", CAM), 1);
        assert_eq!(decide_from_tsv(tsv, "https://example.com", MIC), 2);
        assert_eq!(decide_from_tsv(tsv, "https://example.com", CAM | MIC), 2);
        assert_eq!(decide_from_tsv(tsv, "https://other.com", CAM), 0);
        assert_eq!(decide_from_tsv(tsv, "https://example.com", 0), 0); // فارغ=اسأل
        assert_eq!(decide_from_tsv(tsv, "https://example.com", CAM | 1), 2); // مجهول=حظر
        assert_eq!(decide_from_tsv("", "https://example.com", CAM), 0);
    }

    #[test]
    fn tsv_round_trip_and_last_wins() {
        let mut rules = Vec::new();
        set_rule(
            &mut rules,
            "https://EXAMPLE.com/",
            SitePermission::Camera,
            PermissionDecision::Allow,
        );
        set_rule(
            &mut rules,
            "https://example.com",
            SitePermission::Camera,
            PermissionDecision::Block,
        );
        set_rule(
            &mut rules,
            "https://example.com",
            SitePermission::Midi,
            PermissionDecision::Allow,
        );
        set_rule(
            &mut rules,
            "https://example.com",
            SitePermission::Midi,
            PermissionDecision::Ask,
        );
        let tsv = serialize_rules_tsv(&rules);
        assert_eq!(tsv, "https://example.com\tcamera\tblock");
        assert_eq!(parse_rules_tsv(&tsv), rules);
        // سطور فاسدة/ask/مفتاح مجهول تُتخطى كما shell.
        assert!(parse_rules_tsv("x\tcamera\task\ny\tnope\tallow\nz\tcamera").is_empty());
    }

    #[test]
    fn lifetime_from_translated_options() {
        assert_eq!(lifetime_expiry(0, 1_000), Some(LifetimeExpiry::PageClose));
        assert_eq!(
            lifetime_expiry(1, 1_000),
            Some(LifetimeExpiry::AtUnix(1_000 + 86_400))
        );
        assert_eq!(
            lifetime_expiry(2, 1_000),
            Some(LifetimeExpiry::AtUnix(1_000 + 604_800))
        );
        assert_eq!(lifetime_expiry(3, 1_000), Some(LifetimeExpiry::Forever));
        assert_eq!(lifetime_expiry(4, 1_000), None);
        assert!(lifetime_expired(1_000, 1_000));
        assert!(!lifetime_expired(1_001, 1_000));
    }

    #[test]
    fn empty_account_id_never_accepts_all() {
        // REV4-15: بلا الحارس كانت اللاحقة الفارغة تطابق الكل.
        assert!(!wallet_origin_accepted(
            "https://evil.example",
            &[String::new()]
        ));
        assert!(wallet_origin_accepted(
            "https://example.com",
            &[String::new(), "example.com".to_string()]
        ));
        assert!(!wallet_origin_accepted(
            "https://example.com",
            &["other.com".to_string()]
        ));
    }
}
