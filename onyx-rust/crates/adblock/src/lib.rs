//! حجب الإعلانات والفلاتر التجميلية (داخل Shields في الأصل).
//!
//! المرجع في سورس brave-core (commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b`، يُقرأ كنص فقط):
//! - `components/brave_shields/core/common/adblock/`
//!   (واجهة cxx حول adblock-rust: `FilterSet`/`Engine`/
//!   `matches`/`url_cosmetic_resources`/
//!   `hidden_class_id_selectors`/`read_list_metadata`،
//!   وحلّال نطاق PSL في `resolver/`)
//! - `components/cosmetic_filters/`
//!
//! الحالة (TEAM8/9/10، `docs/TEAM10-ADBLOCK-HOST-AR.md`):
//! محرك محلي مكتوب عندنا في [`engine`] — قواعد شبكية/
//! استثناءات/important/أنواع/طرف/نطاق/method/to/from/
//! badfilter، regex آمن NFA في [`regex`]،
//! `$redirect`/`$redirect-rule`/`$removeparam` مطبقة في
//! المضيف الحي بموارد [`redirect`] المدمجة، تجميلية
//! وإجرائية `:has-text`،
//! scriptlets، PSL مدمجة مختصرة في [`psl`]، وفكّ إخفاء
//! CNAME في [`cname`] بحلّال قابل للحقن وانتظار محدود
//! لأول طلب. هذا ليس adblock-rust ولا ترجمة حرفية له:
//! لا csp/cookie/header/إجرائية غير has-text/موارد
//! scriptlet جاهزة، وPSL ليست كاملة. ما لا يُنفَّذ
//! تُتخطى قاعدته وتُعدّ ظاهرة في الإحصاءات.

#![forbid(unsafe_code)]

pub mod cname;
pub mod engine;
pub mod psl;
pub mod redirect;
pub mod regex;
pub mod url;

pub use cname::{
    resolve_chain, resolve_chain_waiting, CnameChain, CnameOutcome, CnameResolver, FnCnameResolver,
    MapCnameResolver, NoopCnameResolver, DEFAULT_MAX_CNAME_DEPTH,
};
pub use engine::{
    domains_apply, pattern_matches, read_list_metadata, BlockerResult, CnameCheckResult,
    CosmeticRule, Engine, EngineStats, FilterListMetadata, ProceduralRule, Request, ResourceType,
    ScriptletRule, SUPPORTED_SCRIPTLETS,
};
pub use psl::psl_rule_count;
pub use redirect::{redirect_resource, RedirectResource, REDIRECT_RESOURCE_NAMES};
pub use regex::Regex;
pub use url::{
    host_matches, host_of, is_ip_host, is_third_party, normalize_host, public_suffix, registrable,
};

/// مسارات المكوّن المقابل في سورس brave-core المرجعي.
pub const REFERENCE_PATHS: &[&str] = &[
    "components/brave_shields/core/common/adblock/",
    "components/cosmetic_filters/",
];

/// مجلدات فرعية حقيقية رُصدت في بنية المكوّن الأصلي عند الجرد الأول.
pub const REFERENCE_SUBDIRECTORIES: &[&str] = &[
    "resolver",
    "rs",
    "browser",
    "common",
    "renderer",
    "resources",
];

/// حالة الترجمة الحالية: محرك محلي جزئي مختبر، لا adblock-rust.
pub const TRANSLATION_STATUS: &str = "partial-local-engine";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scaffold_points_at_real_reference() {
        assert!(!REFERENCE_PATHS.is_empty());
        assert!(REFERENCE_PATHS.iter().all(|p| !p.is_empty()));
        assert!(!REFERENCE_SUBDIRECTORIES.is_empty());
        assert_eq!(TRANSLATION_STATUS, "partial-local-engine");
    }
}
