/* Copyright (c) 2025 The Brave Authors. All rights reserved.
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this file,
 * You can obtain one at https://mozilla.org/MPL/2.0/. */

//! روابط النتائج الاحتياطية المسموحة — ترجمة حرفية إلى
//! Rust من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفات بترتيب الأصل وقيمها وفروعها حرفيًا:
//! - `components/brave_search/browser/backup_results_allowed_urls.h`
//! - `components/brave_search/browser/backup_results_allowed_urls.cc`
//! - انعكاس `components/brave_search/browser/backup_results_allowed_urls_unittest.cc`
//!   بحالتيه بنفس البيانات والترتيب.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `GURL` و`url::kHttpsScheme` (Chromium `url/`، ليست في
//!   اللقطة): المدخل مكوّنات محللة ([`BackupUrlParts`]) كما
//!   يعيدها `GURL` (`SchemeIs()` والمضيف المطبّع).
//! - `net::registry_controlled_domains::GetDomainAndRegistry(url,
//!   EXCLUDE_PRIVATE_REGISTRIES)` (Chromium
//!   `net/base/registry_controlled_domains/` وقائمة PSL،
//!   ليست في اللقطة) حد [`RegistryControlledDomains`]:
//!   استخراج النطاق والسجل خلف الحد، والمترجم هنا فروع
//!   القرار بعدها (الفراغ، أول نقطة، SLD، TLD). بديل
//!   الاختبار يبرمج ناتج الحد لمدخلات اختبار الأصل فقط.
//! - `base::MakeFixedFlatSet` بلا `sorted_unique` هنا:
//!   المجموعة محفوظة بترتيب كتابة السورس للمراجعة ملفًا
//!   بملف والبحث عضوية فقط، فلا يتأثر السلوك بترتيب
//!   التكرار الداخلي في الأصل.

/// مكوّنات رابط محللة كما يعيدها `GURL` في الأصل
/// (`SchemeIs()` والمضيف المطبّع). بناء هذا من نص رابط عمل
/// حد الربط (`GURL`)، لا هنا.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackupUrlParts {
    /// المخطط كما طبّعه `GURL`؛ `SchemeIs(url::kHttpsScheme)`
    /// يقابله مقارنة بـ`"https"`.
    pub scheme: String,
    /// المضيف كما طبّعه `GURL`؛ فارغ إن لم يوجد مضيف.
    pub host: String,
}

impl BackupUrlParts {
    /// يقابل `url.SchemeIs(url::kHttpsScheme)`.
    pub fn scheme_is_https(&self) -> bool {
        self.scheme == "https"
    }
}

/// حد `net::registry_controlled_domains::GetDomainAndRegistry`
/// (Chromium وقائمة PSL، ليست في اللقطة).
pub trait RegistryControlledDomains {
    /// يقابل `GetDomainAndRegistry(url, EXCLUDE_PRIVATE_REGISTRIES)`:
    /// النطاق والسجل (مثل `"google.co.uk"`) أو فارغ إن لم
    /// يوجد. استخراج PSL خلف الحد.
    fn get_domain_and_registry(&self, url: &BackupUrlParts) -> String;
}

/// يقابل `kAllowedGoogleTLDs` في namespace مجهول:
/// `base::MakeFixedFlatSet<std::string_view>({...})`
/// بالقيم وترتيب الكتابة حرفيًا (224 مدخلًا).
pub(crate) const K_ALLOWED_GOOGLE_TLDS: [&str; 224] = [
    "ac", "ad", "ae", "af", "ag", "al", "am", "as", "at", "ax", "az", "ba", "be", "bf", "bg", "bi",
    "bj", "bs", "bt", "by", "ca", "cat", "cc", "cd", "cf", "cg", "ch", "ci", "cl", "cm", "cn",
    "co.ao", "co.bw", "co.ck", "co.cr", "co.hu", "co.id", "co.il", "co.im", "co.in", "co.je",
    "co.jp", "co.ke", "co.kr", "co.ls", "com", "co.ma", "com.af", "com.ag", "com.ai", "com.ar",
    "com.au", "com.bd", "com.bh", "com.bn", "com.bo", "com.br", "com.by", "com.bz", "com.cn",
    "com.co", "com.cu", "com.cy", "com.do", "com.ec", "com.eg", "com.et", "com.fj", "com.ge",
    "com.gh", "com.gi", "com.gr", "com.gt", "com.hk", "com.iq", "com.jm", "com.jo", "com.kh",
    "com.kw", "com.lb", "com.ly", "com.mm", "com.mt", "com.mx", "com.my", "com.na", "com.nf",
    "com.ng", "com.ni", "com.np", "com.nr", "com.om", "com.pa", "com.pe", "com.pg", "com.ph",
    "com.pk", "com.pl", "com.pr", "com.py", "com.qa", "com.ru", "com.sa", "com.sb", "com.sg",
    "com.sl", "com.sv", "com.tj", "com.tn", "com.tr", "com.tw", "com.ua", "com.uy", "com.vc",
    "com.ve", "com.vn", "co.mz", "co.nz", "co.th", "co.tz", "co.ug", "co.uk", "co.uz", "co.ve",
    "co.vi", "co.za", "co.zm", "co.zw", "cv", "cz", "de", "dj", "dk", "dm", "dz", "ee", "es", "fi",
    "fm", "fr", "ga", "ge", "gg", "gl", "gm", "gp", "gr", "gy", "hk", "hn", "hr", "ht", "hu", "ie",
    "im", "info", "iq", "is", "it", "it.ao", "je", "jo", "jobs", "jp", "kg", "ki", "kz", "la",
    "li", "lk", "lt", "lu", "lv", "md", "me", "mg", "mk", "ml", "mn", "ms", "mu", "mv", "mw", "ne",
    "ne.jp", "net", "nl", "no", "nr", "nu", "off.ai", "pk", "pl", "pn", "ps", "pt", "ro", "rs",
    "ru", "rw", "sc", "se", "sh", "si", "sk", "sm", "sn", "so", "sr", "st", "td", "tg", "tk", "tl",
    "tm", "tn", "to", "tt", "ua", "us", "uz", "vg", "vu", "ws",
];

/// يقابل `kGoogleSLD` في namespace مجهول.
pub(crate) const K_GOOGLE_SLD: &str = "google";

/// يقابل `IsBackupResultURLAllowed(const GURL& url)` بفروع
/// الأصل وترتيبها: الرفض إن لم يكن المخطط `https`، ثم
/// استخراج النطاق والسجل عند الحد، والرفض إن فرغ أو غابت
/// النقطة، ثم قبول SLD يساوي `"google"` وTLD في القائمة.
pub fn is_backup_result_url_allowed(
    url: &BackupUrlParts,
    registry: &dyn RegistryControlledDomains,
) -> bool {
    if !url.scheme_is_https() {
        return false;
    }

    // Extract domain and registry using GetDomainAndRegistry
    let domain_and_registry = registry.get_domain_and_registry(url);

    if domain_and_registry.is_empty() {
        return false;
    }

    // Find the first dot position to split into SLD and TLD
    let Some(dot_pos) = domain_and_registry.find('.') else {
        return false;
    };

    // Extract SLD and TLD
    let sld = &domain_and_registry[..dot_pos];
    let tld = &domain_and_registry[dot_pos + 1..];

    // Check if SLD is "google" and TLD is in allowed list
    sld == K_GOOGLE_SLD && K_ALLOWED_GOOGLE_TLDS.contains(&tld)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// يحاكي ما يعيده `GURL` لمدخلات اختبار الأصل فقط.
    fn gurl(spec: &str) -> BackupUrlParts {
        let (scheme, rest) = spec.split_once("://").unwrap_or((spec, ""));
        let host = rest.split('/').next().unwrap_or("").to_string();
        BackupUrlParts {
            scheme: scheme.trim_end_matches(':').to_string(),
            host,
        }
    }

    /// بديل حد PSL مبرمج بناتج `GetDomainAndRegistry`
    /// لمدخلات اختبار الأصل فقط؛ استخراج PSL الحقيقي خلف
    /// الحد الموثق في رأس الملف.
    struct FakeRegistry;
    impl RegistryControlledDomains for FakeRegistry {
        fn get_domain_and_registry(&self, url: &BackupUrlParts) -> String {
            match url.host.as_str() {
                "google.com" | "www.google.com" => "google.com".to_string(),
                "google.co.uk" | "www.google.co.uk" => "google.co.uk".to_string(),
                "google.com.au" => "google.com.au".to_string(),
                "google.fr" => "google.fr".to_string(),
                "google.de" | "www.google.de" => "google.de".to_string(),
                "fake-google.com" => "fake-google.com".to_string(),
                "google.invalid" => "google.invalid".to_string(),
                "google" => String::new(),
                "googles.com" | "www.googles.com" => "googles.com".to_string(),
                "brave.com" => "brave.com".to_string(),
                _ => String::new(),
            }
        }
    }

    fn allowed(spec: &str) -> bool {
        is_backup_result_url_allowed(&gurl(spec), &FakeRegistry)
    }

    /// انعكاس `BackupResultsAllowedURLsTest.ValidGoogleDomains`
    /// بنفس البيانات والترتيب.
    #[test]
    fn valid_google_domains_mirrors_unittest() {
        assert!(allowed("https://google.com"));
        assert!(allowed("https://google.co.uk"));
        assert!(allowed("https://google.com.au"));
        assert!(allowed("https://google.fr"));
        assert!(allowed("https://google.de"));
        assert!(allowed("https://www.google.de"));
        assert!(allowed("https://www.google.co.uk/search"));
    }

    /// انعكاس `BackupResultsAllowedURLsTest.InvalidDomains`
    /// بنفس البيانات والترتيب.
    #[test]
    fn invalid_domains_mirrors_unittest() {
        assert!(!allowed("http://google.com")); // Not HTTPS
        assert!(!allowed("https://fake-google.com"));
        assert!(!allowed("https://google.invalid"));
        assert!(!allowed("https://google")); // Missing TLD
        assert!(!allowed("https://googles.com"));
        assert!(!allowed("https://googles.com/search"));
        assert!(!allowed("about:blank"));
        assert!(!allowed("https://brave.com"));
    }

    /// من عندنا: عدد القائمة وطرفاها كما في الأصل، وفرع
    /// غياب النقطة بعد حد PSL (ناتج بلا نقطة يُرفض).
    #[test]
    fn tld_list_and_no_dot_branch() {
        assert_eq!(K_ALLOWED_GOOGLE_TLDS.len(), 224);
        assert_eq!(K_ALLOWED_GOOGLE_TLDS[0], "ac");
        assert_eq!(K_ALLOWED_GOOGLE_TLDS[223], "ws");

        struct NoDotRegistry;
        impl RegistryControlledDomains for NoDotRegistry {
            fn get_domain_and_registry(&self, _url: &BackupUrlParts) -> String {
                "google".to_string()
            }
        }
        assert!(!is_backup_result_url_allowed(
            &gurl("https://google"),
            &NoDotRegistry
        ));
    }
}
