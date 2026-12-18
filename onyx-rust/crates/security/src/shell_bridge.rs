// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! جسر دمج shell (فريق C6-WALLET) — طبقة إعادة بناء من
//! عندنا وفق SPEC-AR.md بند 22، ليست ترجمة حرفية. غرضها
//! أن يستهلك `crates/shell` فحص الملف الخطر بدلالاته
//! الحالية (`data_stage4::is_dangerous_file`) من هنا،
//! وأن يحوّل نتائج تهديد Safe Browsing المترجمة إلى حكم
//! واضح لا يخلط «مجهول» بـ«آمن».
//!
//! حد صريح مانع: لا شبكة ولا خدمة هنا. نقطة نهاية Safe
//! Browsing الأصلية (`safebrowsing.brave.com`) خدمة
//! Brave لا مقابل عندنا بعد (بند 6)، وربطها كما هي
//! ممنوع حتى حسم مقابلنا وما يغادر الجهاز من الرابط
//! (REV4-09) والإكمال غير المتزامن (REV4-16). الثابت
//! معرّف للتوثيق فقط. خطوات الربط في
//! `docs/TEAM6-WALLET-AR.md`.

use crate::brave_safe_browsing_utils::{
    get_highest_priority_threat, safe_browsing_java_threat_type as sb,
    safety_net_java_threat_type as sn,
};

/// نقطة نهاية الأصل كما هي مترجمة — **للتوثيق فقط، لا
/// تُطلب شبكيًا** حتى يقوم مقابل عندنا (بند 6).
pub use crate::safebrowsing_buildflags::SAFEBROWSING_ENDPOINT as UPSTREAM_SAFEBROWSING_ENDPOINT_DO_NOT_CALL;

/// هل اسم ملف تنزيل خطر بدلالات shell الحالية حرفيًا
/// (`is_dangerous_file`): قصّ، حذف نقاط/مسافات ختامية
/// (حيلة ويندوز)، تصغير أحرف، وقائمة الامتدادات نفسها
/// بترتيبها. تأكيد المستخدم بعدها مسؤولية shell كما هو.
pub fn is_dangerous_file(name: &str) -> bool {
    let lower = name.trim().trim_end_matches(['.', ' ']).to_lowercase();
    [
        ".exe", ".msi", ".bat", ".cmd", ".scr", ".com", ".pif", ".vbs", ".js", ".jse", ".wsf",
        ".wsh", ".ps1", ".jar", ".apk", ".dmg", ".pkg", ".deb", ".rpm", ".sh", ".dll", ".reg",
        ".hta", ".lnk", ".html", ".htm", ".svg", ".xhtml", ".msix", ".appx", ".cab", ".iso",
        ".img",
    ]
    .iter()
    .any(|e| lower.ends_with(e))
}

/// حكم تهديد لعرض shell: لا تهديد/تهديد معروف النوع/
/// مجهول. `Unknown` ليس سماحًا: نتيجة فارغة أو نوع
/// خارج جدول الأصل لا تُعرض «آمن» أبدًا.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThreatVerdict {
    NoThreat,
    Threat(i32),
    Unknown,
}

/// أعلى تهديد أولوية من قائمة SafetyNet، تفويضًا
/// للمنطق المترجم [`get_highest_priority_threat`]
/// بأولوياته، مع ترجمة نتيجته لحكم: `MAX_VALUE`
/// (فارغة/كلها خارج الجدول) و`CSD_ALLOWLIST` وحدهما
/// لا يصنعان تهديدًا — الأول `Unknown` والثاني قائمة
/// سماح فـ`NoThreat`؛ ونوع مفرد مجهول يعيده الأصل كما
/// هو فيُحكم `Unknown` لا تهديدًا مخترعًا.
pub fn threat_verdict(safety_net_threats: &[i32]) -> ThreatVerdict {
    let highest = get_highest_priority_threat(safety_net_threats);
    match highest {
        sn::SOCIAL_ENGINEERING
        | sn::POTENTIALLY_HARMFUL_APPLICATION
        | sn::UNWANTED_SOFTWARE
        | sn::BILLING
        | sn::SUBRESOURCE_FILTER => ThreatVerdict::Threat(highest),
        sn::CSD_ALLOWLIST => ThreatVerdict::NoThreat,
        _ => ThreatVerdict::Unknown,
    }
}

/// هل نوع تهديد Safe Browsing ‏(Java) معروف ومهدد؟
/// `NO_THREAT` وحده الآمن، والمعروفة الستة تهديد،
/// وغيرها `Unknown` لا آمن.
pub fn safe_browsing_threat_verdict(threat_type: i32) -> ThreatVerdict {
    match threat_type {
        sb::NO_THREAT => ThreatVerdict::NoThreat,
        sb::SOCIAL_ENGINEERING
        | sb::UNWANTED_SOFTWARE
        | sb::POTENTIALLY_HARMFUL_APPLICATION
        | sb::BILLING
        | sb::ABUSIVE_EXPERIENCE_VIOLATION
        | sb::BETTER_ADS_VIOLATION => ThreatVerdict::Threat(threat_type),
        _ => ThreatVerdict::Unknown,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dangerous_file_matches_shell() {
        assert!(is_dangerous_file("setup.EXE"));
        assert!(is_dangerous_file("setup.msi "));
        assert!(is_dangerous_file("setup.exe..."));
        assert!(is_dangerous_file("page.html"));
        assert!(is_dangerous_file("image.svg"));
        assert!(!is_dangerous_file("photo.png"));
        assert!(!is_dangerous_file("archive.tar.gz"));
        assert!(!is_dangerous_file("exe"));
    }

    #[test]
    fn threat_verdict_priority_and_unknown() {
        assert_eq!(threat_verdict(&[]), ThreatVerdict::Unknown);
        assert_eq!(
            threat_verdict(&[sn::BILLING, sn::SOCIAL_ENGINEERING]),
            ThreatVerdict::Threat(sn::SOCIAL_ENGINEERING)
        );
        assert_eq!(
            threat_verdict(&[sn::CSD_ALLOWLIST]),
            ThreatVerdict::NoThreat
        );
        assert_eq!(threat_verdict(&[999]), ThreatVerdict::Unknown);
        assert_eq!(
            safe_browsing_threat_verdict(sb::NO_THREAT),
            ThreatVerdict::NoThreat
        );
        assert_eq!(
            safe_browsing_threat_verdict(sb::SOCIAL_ENGINEERING),
            ThreatVerdict::Threat(sb::SOCIAL_ENGINEERING)
        );
        assert_eq!(safe_browsing_threat_verdict(999), ThreatVerdict::Unknown);
        assert_eq!(
            UPSTREAM_SAFEBROWSING_ENDPOINT_DO_NOT_CALL,
            "safebrowsing.brave.com"
        );
    }
}
