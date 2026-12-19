//! فكّ إخفاء CNAME (uncloaking) بحلّال قابل للحقن.
//!
//! هذا الملف لا يعرف DNS ولا يلمس الشبكة: المضيف (طبقة
//! الشبكة/Chromium لاحقًا) يحقن تنفيذ [`CnameResolver`]
//! يقرأ سجل CNAME الحقيقي، والاختبارات تحقن
//! [`MapCnameResolver`]. بلا حقن، الافتراضي
//! [`NoopCnameResolver`] لا يفكّ شيئًا — لا ادعاء DNS حي.

use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use crate::url::normalize_host;

/// مصدر سجل CNAME لمضيف واحد. التنفيذ الحي مسؤولية
/// المضيف؛ هنا العقد فقط.
pub trait CnameResolver {
    /// الهدف الكنسي المباشر لـ`host` إن وُجد سجل CNAME.
    /// لا يحجب أبدًا عند الحلّال الحي (كاش فقط + خلفية).
    fn resolve_cname(&self, host: &str) -> Option<String>;

    /// كالسابق مع انتظار محدود لامتلاء الكاش (TEAM9:
    /// علاج أول طلب قبل الكاش). الافتراضي لا انتظار —
    /// حلّالات الخريطة/الاختبار فورية أصلًا. الحلّال الحي
    /// وحده يتجاوزه بانتظار مقيّد بالميزانية وفشل مفتوح
    /// عند انتهائها، فلا تجميد مفتوح لخيط الطلبات.
    fn resolve_cname_waiting(&self, host: &str, _budget: Duration) -> Option<String> {
        self.resolve_cname(host)
    }
}

/// حلّال فارغ: لا فكّ إخفاء (الوضع الحالي بلا طبقة شبكة).
#[derive(Debug, Default, Clone, Copy)]
pub struct NoopCnameResolver;
impl CnameResolver for NoopCnameResolver {
    fn resolve_cname(&self, _host: &str) -> Option<String> {
        None
    }
}

/// حلّال خريطة ثابتة — للاختبارات ولأي مضيف يملك جدولًا
/// جاهزًا (كاش DNS مثلًا) يمرّره كما هو.
#[derive(Debug, Default, Clone)]
pub struct MapCnameResolver {
    map: HashMap<String, String>,
}
impl MapCnameResolver {
    pub fn new() -> Self {
        Self::default()
    }
    /// إدخال زوج بعد تطبيع الطرفين؛ الزوج غير الصالح يُرفض.
    pub fn insert(&mut self, host: &str, target: &str) -> bool {
        match (normalize_host(host), normalize_host(target)) {
            (Some(h), Some(t)) => {
                self.map.insert(h, t);
                true
            }
            _ => false,
        }
    }
    pub fn from_pairs<I, A, B>(pairs: I) -> Self
    where
        I: IntoIterator<Item = (A, B)>,
        A: AsRef<str>,
        B: AsRef<str>,
    {
        let mut r = Self::new();
        for (h, t) in pairs {
            r.insert(h.as_ref(), t.as_ref());
        }
        r
    }
    pub fn len(&self) -> usize {
        self.map.len()
    }
    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }
}
impl CnameResolver for MapCnameResolver {
    fn resolve_cname(&self, host: &str) -> Option<String> {
        self.map.get(&normalize_host(host)?).cloned()
    }
}

/// حلّال من إغلاق — حقن سريع في الاختبارات/المضيف.
pub struct FnCnameResolver<F: Fn(&str) -> Option<String>>(pub F);
impl<F: Fn(&str) -> Option<String>> CnameResolver for FnCnameResolver<F> {
    fn resolve_cname(&self, host: &str) -> Option<String> {
        (self.0)(host)
    }
}
impl<T: CnameResolver + ?Sized> CnameResolver for &T {
    fn resolve_cname(&self, host: &str) -> Option<String> {
        (**self).resolve_cname(host)
    }
    fn resolve_cname_waiting(&self, host: &str, budget: Duration) -> Option<String> {
        (**self).resolve_cname_waiting(host, budget)
    }
}
impl CnameResolver for Box<dyn CnameResolver> {
    fn resolve_cname(&self, host: &str) -> Option<String> {
        (**self).resolve_cname(host)
    }
    fn resolve_cname_waiting(&self, host: &str, budget: Duration) -> Option<String> {
        (**self).resolve_cname_waiting(host, budget)
    }
}

/// كيف انتهت سلسلة CNAME.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CnameOutcome {
    /// لم يُستعلم الحلّال أصلًا (قرار مباشر حسم، أو مضيف
    /// لا يُفكّ كـIP/localhost).
    NotQueried,
    /// لا سجل CNAME للمضيف الأصلي.
    NoCname,
    /// وصلنا لهدف نهائي بلا سجل آخر.
    Resolved,
    /// حلقة (a→b→a): نتوقف ولا نثق بالهدف.
    Loop,
    /// تجاوزنا حد القفزات: نتوقف ولا نثق بالهدف.
    DepthExceeded,
    /// الحلّال أعاد هدفًا ليس مضيفًا صالحًا.
    InvalidTarget,
}

/// نتيجة تتبّع سلسلة CNAME كاملة.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CnameChain {
    pub original: String,
    /// آخر مضيف وصلنا له (الأصلي نفسه عند NoCname).
    pub canonical: String,
    /// القفزات بالترتيب، بلا الأصلي، ومع الكنسي أخيرًا.
    pub hops: Vec<String>,
    pub outcome: CnameOutcome,
}
impl CnameChain {
    /// هل فُكّ إخفاء فعلي يصلح لإعادة الفحص؟ الحلقة/تجاوز
    /// العمق/الهدف الفاسد لا تصلح — قرار الحجب لا يُبنى
    /// على سلسلة لم تكتمل.
    pub fn is_usable(&self) -> bool {
        self.outcome == CnameOutcome::Resolved && self.canonical != self.original
    }
}

/// أقصى قفزات افتراضيًا (سلاسل CNAME الحقيقية قصيرة؛
/// الحد يمنع حلقة/إساءة من حلّال معطوب).
pub const DEFAULT_MAX_CNAME_DEPTH: usize = 8;

/// تتبّع سلسلة CNAME من `host` بحلّال محقون، مع كشف
/// الحلقات وتطبيع كل هدف والتحقق من شكله.
pub fn resolve_chain<R: CnameResolver + ?Sized>(
    resolver: &R,
    host: &str,
    max_depth: usize,
) -> CnameChain {
    resolve_chain_waiting(resolver, host, max_depth, Duration::ZERO)
}

/// كـ[`resolve_chain`] بميزانية انتظار كلية عبر القفزات
/// كلها (لا لكل قفزة): أول طلب مموّه ينتظر امتلاء الكاش
/// حتى الميزانية ثم يفشل مفتوحًا، والاستعلام الخلفي
/// يكمل للطلبات التالية. صفر = سلوك الكاش فقط القديم.
pub fn resolve_chain_waiting<R: CnameResolver + ?Sized>(
    resolver: &R,
    host: &str,
    max_depth: usize,
    budget: Duration,
) -> CnameChain {
    let deadline = Instant::now() + budget;
    let original = normalize_host(host).unwrap_or_else(|| host.trim().to_lowercase());
    let mut chain = CnameChain {
        canonical: original.clone(),
        original: original.clone(),
        hops: Vec::new(),
        outcome: CnameOutcome::NoCname,
    };
    let mut seen: HashSet<String> = HashSet::from([original]);
    let mut current = chain.original.clone();
    loop {
        let remaining = deadline.saturating_duration_since(Instant::now());
        let resolved = if remaining.is_zero() {
            resolver.resolve_cname(&current)
        } else {
            resolver.resolve_cname_waiting(&current, remaining)
        };
        let Some(raw_target) = resolved else {
            chain.outcome = if chain.hops.is_empty() {
                CnameOutcome::NoCname
            } else {
                CnameOutcome::Resolved
            };
            return chain;
        };
        let Some(target) = normalize_host(&raw_target) else {
            chain.outcome = CnameOutcome::InvalidTarget;
            return chain;
        };
        if target == current {
            // CNAME لنفسه = لا إخفاء.
            chain.outcome = if chain.hops.is_empty() {
                CnameOutcome::NoCname
            } else {
                CnameOutcome::Resolved
            };
            return chain;
        }
        if seen.contains(&target) {
            chain.outcome = CnameOutcome::Loop;
            return chain;
        }
        if chain.hops.len() >= max_depth {
            chain.outcome = CnameOutcome::DepthExceeded;
            return chain;
        }
        seen.insert(target.clone());
        chain.hops.push(target.clone());
        chain.canonical = target.clone();
        current = target;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noop_and_map() {
        assert_eq!(NoopCnameResolver.resolve_cname("a.example"), None);
        let mut m = MapCnameResolver::new();
        assert!(m.insert("CDN.Site.Example.", "tracker.example"));
        assert!(!m.insert("bad host", "tracker.example"));
        assert_eq!(
            m.resolve_cname("cdn.site.example").as_deref(),
            Some("tracker.example")
        );
        assert_eq!(m.len(), 1);
    }

    #[test]
    fn chain_resolves_multiple_hops() {
        let m = MapCnameResolver::from_pairs([
            ("cdn.site.example", "edge.vendor.example"),
            ("edge.vendor.example", "tracker.example"),
        ]);
        let c = resolve_chain(&m, "cdn.site.example", DEFAULT_MAX_CNAME_DEPTH);
        assert_eq!(c.outcome, CnameOutcome::Resolved);
        assert_eq!(c.canonical, "tracker.example");
        assert_eq!(c.hops, vec!["edge.vendor.example", "tracker.example"]);
        assert!(c.is_usable());
    }

    #[test]
    fn chain_loop_depth_invalid_self() {
        let loop_map =
            MapCnameResolver::from_pairs([("a.example", "b.example"), ("b.example", "a.example")]);
        let c = resolve_chain(&loop_map, "a.example", 8);
        assert_eq!(c.outcome, CnameOutcome::Loop);
        assert!(!c.is_usable());

        let deep = MapCnameResolver::from_pairs([
            ("a.example", "b.example"),
            ("b.example", "c.example"),
            ("c.example", "d.example"),
        ]);
        assert_eq!(
            resolve_chain(&deep, "a.example", 2).outcome,
            CnameOutcome::DepthExceeded
        );

        let bad = FnCnameResolver(|_: &str| Some("not a host!".to_string()));
        assert_eq!(
            resolve_chain(&bad, "a.example", 8).outcome,
            CnameOutcome::InvalidTarget
        );

        let self_map = MapCnameResolver::from_pairs([("a.example", "a.example")]);
        let c = resolve_chain(&self_map, "a.example", 8);
        assert_eq!(c.outcome, CnameOutcome::NoCname);
        assert!(!c.is_usable());
    }
    #[test]
    fn sol_cname_chain_boundaries() {
        // وحدة Sol صحّح Muse واجهتها ودلالتها للعقد الحي:
        // canonical نص (الأصلي عند عدم الفك)، وحلقة ذاتية
        // = NoCname لا Loop، وNotQueried قرار محرك لا هنا.
        let mut m = MapCnameResolver::new();
        for (a, b) in [
            ("start.example", "hop1.example"),
            ("hop1.example", "hop2.example"),
            ("hop2.example", "canonical.example"),
            ("loop.example", "loop.example"),
            ("a.example", "b.example"),
            ("b.example", "a.example"),
        ] {
            assert!(m.insert(a, b), "{a}");
        }
        let c = resolve_chain(&m, "start.example", 8);
        assert_eq!(c.outcome, CnameOutcome::Resolved);
        assert_eq!(c.canonical, "canonical.example");
        assert!(c.is_usable());
        let c = resolve_chain(&m, "missing.example", 8);
        assert_eq!(c.outcome, CnameOutcome::NoCname);
        assert_eq!(c.canonical, "missing.example");
        let c = resolve_chain(&m, "loop.example", 8);
        assert_eq!(c.outcome, CnameOutcome::NoCname);
        let c = resolve_chain(&m, "a.example", 8);
        assert_eq!(c.outcome, CnameOutcome::Loop);
        assert!(!c.is_usable());
        let c = resolve_chain(&m, "start.example", 2);
        assert_eq!(c.outcome, CnameOutcome::DepthExceeded);
        // هدف فاسد لا يدخل Map أصلًا (insert يتحقق)،
        // فمسار InvalidTarget يُختبر بحلّال إغلاق خام.
        for bad in ["bad target.example", "-bad.example", "bad..example"] {
            let raw = FnCnameResolver(|_: &str| Some(bad.to_string()));
            let c = resolve_chain(&raw, "space.example", 8);
            assert_eq!(c.outcome, CnameOutcome::InvalidTarget, "{bad}");
            assert!(!c.is_usable());
        }
    }
}
