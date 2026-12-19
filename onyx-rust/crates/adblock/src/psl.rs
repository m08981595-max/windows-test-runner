//! قائمة لواحق عامة (PSL) مدمجة ومختصرة — TEAM9.
//!
//! ليست قائمة publicsuffix.org الكاملة ولا نسخًا منها:
//! مجموعة مكتوبة عندنا لأشهر اللواحق متعددة المقاطع
//! (ICANN) ولواحق خاصة شائعة (استضافة/منصات)، بخوارزمية
//! PSL نفسها: قاعدة دقيقة، وقاعدة بديلة `*.x`، واستثناء
//! `!a.x` يغلب البديلة. ما ليس في القائمة يسقط لقاعدة
//! PSL الافتراضية `*` (المقطع الأخير لاحقة عامة) — أي
//! سلوك «آخر مقطعين» القديم نفسه للنواحي غير المغطاة.
//! الحد الصريح: لاحقة نادرة غير مدمجة قد تُحسب خطأ كما
//! قبل؛ التغطية هنا أوسع بمراحل من لا شيء، ولا ادعاء
//! مطابقة قائمة Chromium registry-controlled كاملة.
//! الأسماء ASCII/punycode كما تصل من المضيف.

/// قواعد دقيقة: اللاحقة العامة نفسها متعددة المقاطع.
const EXACT: &[&str] = &[
    // المملكة المتحدة وأيرلندا
    "ac.uk",
    "co.uk",
    "gov.uk",
    "ltd.uk",
    "me.uk",
    "net.uk",
    "nhs.uk",
    "org.uk",
    "plc.uk",
    "police.uk",
    "sch.uk",
    "co.ie",
    "gov.ie",
    // اليابان وكوريا والصين وتايوان وهونغ كونغ
    "ac.jp",
    "ad.jp",
    "co.jp",
    "ed.jp",
    "go.jp",
    "gr.jp",
    "lg.jp",
    "ne.jp",
    "or.jp",
    "ac.kr",
    "co.kr",
    "go.kr",
    "ne.kr",
    "or.kr",
    "re.kr",
    "sc.kr",
    "ac.cn",
    "com.cn",
    "edu.cn",
    "gov.cn",
    "mil.cn",
    "net.cn",
    "org.cn",
    "com.tw",
    "edu.tw",
    "gov.tw",
    "idv.tw",
    "net.tw",
    "org.tw",
    "com.hk",
    "edu.hk",
    "gov.hk",
    "net.hk",
    "org.hk",
    // أوقيانوسيا
    "asn.au",
    "com.au",
    "edu.au",
    "gov.au",
    "id.au",
    "net.au",
    "org.au",
    "ac.nz",
    "co.nz",
    "govt.nz",
    "net.nz",
    "org.nz",
    "school.nz",
    // جنوب آسيا وجنوب شرقها
    "ac.in",
    "co.in",
    "edu.in",
    "firm.in",
    "gen.in",
    "gov.in",
    "ind.in",
    "net.in",
    "org.in",
    "res.in",
    "com.pk",
    "edu.pk",
    "gov.pk",
    "net.pk",
    "org.pk",
    "com.bd",
    "edu.bd",
    "gov.bd",
    "net.bd",
    "org.bd",
    "ac.id",
    "co.id",
    "go.id",
    "or.id",
    "sch.id",
    "web.id",
    "com.my",
    "edu.my",
    "gov.my",
    "net.my",
    "org.my",
    "com.sg",
    "edu.sg",
    "gov.sg",
    "net.sg",
    "org.sg",
    "ac.th",
    "co.th",
    "go.th",
    "net.th",
    "or.th",
    "com.vn",
    "edu.vn",
    "gov.vn",
    "net.vn",
    "org.vn",
    "com.ph",
    "edu.ph",
    "gov.ph",
    "net.ph",
    "org.ph",
    "com.np",
    "edu.np",
    "gov.np",
    "net.np",
    "org.np",
    "com.lk",
    "edu.lk",
    "gov.lk",
    "net.lk",
    "org.lk",
    // الشرق الأوسط وشمال أفريقيا
    "com.eg",
    "edu.eg",
    "gov.eg",
    "net.eg",
    "org.eg",
    "sci.eg",
    "com.sa",
    "edu.sa",
    "gov.sa",
    "net.sa",
    "org.sa",
    "pub.sa",
    "com.ae",
    "ac.ae",
    "gov.ae",
    "net.ae",
    "org.ae",
    "sch.ae",
    "com.qa",
    "edu.qa",
    "gov.qa",
    "net.qa",
    "org.qa",
    "com.kw",
    "edu.kw",
    "gov.kw",
    "net.kw",
    "org.kw",
    "com.bh",
    "edu.bh",
    "gov.bh",
    "net.bh",
    "org.bh",
    "com.om",
    "ac.om",
    "gov.om",
    "net.om",
    "org.om",
    "com.jo",
    "edu.jo",
    "gov.jo",
    "net.jo",
    "org.jo",
    "com.lb",
    "edu.lb",
    "gov.lb",
    "net.lb",
    "org.lb",
    "co.il",
    "ac.il",
    "gov.il",
    "net.il",
    "org.il",
    "muni.il",
    "com.tr",
    "edu.tr",
    "gov.tr",
    "net.tr",
    "org.tr",
    "bel.tr",
    "k12.tr",
    "com.dz",
    "edu.dz",
    "gov.dz",
    "net.dz",
    "org.dz",
    "com.ma",
    "ac.ma",
    "gov.ma",
    "net.ma",
    "org.ma",
    "com.tn",
    "edu.tn",
    "gov.tn",
    "net.tn",
    "org.tn",
    "com.ly",
    "edu.ly",
    "gov.ly",
    "net.ly",
    "org.ly",
    "com.iq",
    "edu.iq",
    "gov.iq",
    "net.iq",
    "org.iq",
    "com.sy",
    "edu.sy",
    "gov.sy",
    "net.sy",
    "org.sy",
    "com.ye",
    "edu.ye",
    "gov.ye",
    "net.ye",
    "org.ye",
    "com.ps",
    "edu.ps",
    "gov.ps",
    "net.ps",
    "org.ps",
    "ac.ir",
    "co.ir",
    "gov.ir",
    "net.ir",
    "org.ir",
    "sch.ir",
    // أفريقيا
    "co.za",
    "ac.za",
    "edu.za",
    "gov.za",
    "net.za",
    "org.za",
    "web.za",
    "com.ng",
    "edu.ng",
    "gov.ng",
    "net.ng",
    "org.ng",
    "sch.ng",
    "co.ke",
    "ac.ke",
    "go.ke",
    "ne.ke",
    "or.ke",
    "sc.ke",
    "com.gh",
    "edu.gh",
    "gov.gh",
    "net.gh",
    "org.gh",
    "co.tz",
    "ac.tz",
    "go.tz",
    "ne.tz",
    "or.tz",
    "co.ug",
    "ac.ug",
    "go.ug",
    "ne.ug",
    "org.ug",
    "sc.ug",
    "com.et",
    "edu.et",
    "gov.et",
    "net.et",
    "org.et",
    // أمريكا اللاتينية
    "com.br",
    "edu.br",
    "gov.br",
    "mil.br",
    "net.br",
    "org.br",
    "art.br",
    "blog.br",
    "com.ar",
    "edu.ar",
    "gob.ar",
    "gov.ar",
    "int.ar",
    "mil.ar",
    "net.ar",
    "org.ar",
    "tur.ar",
    "com.mx",
    "edu.mx",
    "gob.mx",
    "net.mx",
    "org.mx",
    "com.co",
    "edu.co",
    "gov.co",
    "mil.co",
    "net.co",
    "org.co",
    "com.pe",
    "edu.pe",
    "gob.pe",
    "mil.pe",
    "net.pe",
    "org.pe",
    "com.ve",
    "edu.ve",
    "gob.ve",
    "mil.ve",
    "net.ve",
    "org.ve",
    "com.cl",
    "edu.cl",
    "gob.cl",
    "gov.cl",
    "net.cl",
    "org.cl",
    "com.uy",
    "edu.uy",
    "gub.uy",
    "mil.uy",
    "net.uy",
    "org.uy",
    "com.py",
    "edu.py",
    "gov.py",
    "net.py",
    "org.py",
    "com.ec",
    "edu.ec",
    "gob.ec",
    "mil.ec",
    "net.ec",
    "org.ec",
    "com.bo",
    "edu.bo",
    "gob.bo",
    "mil.bo",
    "net.bo",
    "org.bo",
    "com.gt",
    "edu.gt",
    "gob.gt",
    "mil.gt",
    "net.gt",
    "org.gt",
    "com.cu",
    "edu.cu",
    "gov.cu",
    "net.cu",
    "org.cu",
    "com.do",
    "edu.do",
    "gob.do",
    "gov.do",
    "mil.do",
    "net.do",
    "org.do",
    "com.pa",
    "edu.pa",
    "gob.pa",
    "net.pa",
    "org.pa",
    "com.cr",
    "ac.cr",
    "ed.cr",
    "go.cr",
    "or.cr",
    "sa.cr",
    // أوروبا (لواحق مركبة شائعة)
    "co.at",
    "ac.at",
    "gov.at",
    "or.at",
    "ac.be",
    "gov.be",
    "com.pl",
    "edu.pl",
    "gov.pl",
    "net.pl",
    "org.pl",
    "com.ru",
    "net.ru",
    "org.ru",
    "ac.ru",
    "edu.ru",
    "gov.ru",
    "int.ru",
    "mil.ru",
    "com.ua",
    "edu.ua",
    "gov.ua",
    "net.ua",
    "org.ua",
    "com.gr",
    "edu.gr",
    "gov.gr",
    "net.gr",
    "org.gr",
    "com.pt",
    "edu.pt",
    "gov.pt",
    "net.pt",
    "org.pt",
    "com.es",
    "edu.es",
    "gob.es",
    "nom.es",
    "org.es",
    "gov.it",
    "edu.it",
    "gov.fr",
    "asso.fr",
    "nom.fr",
    "prd.fr",
    "presse.fr",
    "ac.cy",
    "com.cy",
    "gov.cy",
    "net.cy",
    "org.cy",
    "com.mt",
    "edu.mt",
    "gov.mt",
    "net.mt",
    "org.mt",
    "com.al",
    "edu.al",
    "gov.al",
    "net.al",
    "org.al",
    "com.mk",
    "edu.mk",
    "gov.mk",
    "net.mk",
    "org.mk",
    "co.rs",
    "ac.rs",
    "edu.rs",
    "gov.rs",
    "org.rs",
    "com.hr",
    "iz.hr",
    "name.hr",
    "com.ba",
    "edu.ba",
    "gov.ba",
    "net.ba",
    "org.ba",
    "com.me",
    "ac.me",
    "com.ro",
    "info.ro",
    "firm.ro",
    "nom.ro",
    "nt.ro",
    "org.ro",
    "store.ro",
    "tm.ro",
    "www.ro",
    "com.bg",
    "edu.bg",
    "gov.bg",
    "net.bg",
    "org.bg",
    "com.hu",
    "co.hu",
    "info.hu",
    "org.hu",
    "priv.hu",
    "sport.hu",
    "tm.hu",
    // أمريكا الشمالية
    "gc.ca",
    "gov.bc.ca",
    "gov.ab.ca",
    "gov.sk.ca",
    "gov.mb.ca",
    "gov.on.ca",
    "gov.qc.ca",
    "gov.nb.ca",
    "gov.ns.ca",
    "gov.pe.ca",
    "gov.nl.ca",
    "k12.ak.us",
    "k12.al.us",
    "k12.az.us",
    "k12.ar.us",
    "k12.ca.us",
    "k12.co.us",
    "k12.ct.us",
    "k12.de.us",
    "k12.fl.us",
    "k12.ga.us",
    "k12.hi.us",
    "k12.id.us",
    "k12.il.us",
    "k12.in.us",
    "k12.ia.us",
    "k12.ks.us",
    "k12.ky.us",
    "k12.la.us",
    "k12.me.us",
    "k12.md.us",
    "k12.ma.us",
    "k12.mi.us",
    "k12.mn.us",
    "k12.ms.us",
    "k12.mo.us",
    "k12.mt.us",
    "k12.ne.us",
    "k12.nv.us",
    "k12.nh.us",
    "k12.nj.us",
    "k12.nm.us",
    "k12.ny.us",
    "k12.nc.us",
    "k12.nd.us",
    "k12.oh.us",
    "k12.ok.us",
    "k12.or.us",
    "k12.pa.us",
    "k12.ri.us",
    "k12.sc.us",
    "k12.sd.us",
    "k12.tn.us",
    "k12.tx.us",
    "k12.ut.us",
    "k12.vt.us",
    "k12.va.us",
    "k12.wa.us",
    "k12.wv.us",
    "k12.wi.us",
    "k12.wy.us",
    // لواحق خاصة شائعة (منصات استضافة: كل مستأجر موقع مستقل)
    "github.io",
    "gitlab.io",
    "githubusercontent.com",
    "herokuapp.com",
    "herokudns.com",
    "appspot.com",
    "blogspot.com",
    "wordpress.com",
    "tumblr.com",
    "netlify.app",
    "vercel.app",
    "pages.dev",
    "workers.dev",
    "firebaseapp.com",
    "web.app",
    "azurewebsites.net",
    "cloudfront.net",
    "s3.amazonaws.com",
    "readthedocs.io",
    "gitbook.io",
    "surge.sh",
    "fly.dev",
    "onrender.com",
    "railway.app",
    "deno.dev",
    "repl.co",
    "replit.app",
    "glitch.me",
    "codepen.io",
    "jsfiddle.net",
    "stackblitz.io",
    "codesandbox.io",
    "bitbucket.io",
    "sourceforge.net",
    "shinyapps.io",
    "streamlit.app",
    "hf.space",
    "gradio.live",
    "ngrok.io",
    "ngrok-free.app",
    "trycloudflare.com",
    // TEAM10: منصات مستأجرين إضافية شائعة
    "myshopify.com",
    "wixsite.com",
    "squarespace.com",
    "ghost.io",
    "notion.site",
    "substack.com",
    "webflow.io",
];

/// قواعد بديلة `*.x`: أي مقطع واحد تحت `x` لاحقة عامة
/// (مدن يابانية و`ck`/`er`/`fk`/`kh`/`mm`/`np`/`pg`/`sch.uk`
/// في الأصل؛ مختصر شائع هنا).
const WILDCARD: &[&str] = &[
    "ck",
    "er",
    "fk",
    "kh",
    "mm",
    "np",
    "pg",
    "kawasaki.jp",
    "kitakyushu.jp",
    "kobe.jp",
    "nagoya.jp",
    "sapporo.jp",
    "sendai.jp",
    "yokohama.jp",
    "sch.uk",
];

/// استثناءات `!a.x`: `a.x` قابل للتسجيل رغم البديلة.
const EXCEPTION: &[&str] = &[
    "www.ck",
    "city.kawasaki.jp",
    "city.kitakyushu.jp",
    "city.kobe.jp",
    "city.nagoya.jp",
    "city.sapporo.jp",
    "city.sendai.jp",
    "city.yokohama.jp",
];

/// اللاحقة العامة لمضيف (أطول قاعدة منطبقة؛ الاستثناء
/// يقصّرها مقطعًا). فارغة لمضيف فارغ/مقطع واحد بلا نقطة؟
/// مقطع واحد هو لاحقته نفسها بقاعدة `*`.
pub fn public_suffix(host: &str) -> String {
    let host = host.trim().trim_end_matches('.').to_ascii_lowercase();
    if host.is_empty() {
        return String::new();
    }
    let labels: Vec<&str> = host.split('.').filter(|l| !l.is_empty()).collect();
    if labels.is_empty() {
        return String::new();
    }
    // استثناء: a.x قابل للتسجيل، لاحقته x.
    for i in 0..labels.len() {
        let cand = labels[i..].join(".");
        if EXCEPTION.contains(&cand.as_str()) {
            return labels[i + 1..].join(".");
        }
    }
    // أطول قاعدة دقيقة أو بديلة منطبقة.
    let mut best = 1usize; // قاعدة * الافتراضية
    for i in 0..labels.len() {
        let cand = labels[i..].join(".");
        let n = labels.len() - i;
        if EXACT.contains(&cand.as_str()) {
            best = best.max(n);
        }
        // بديلة *.x: cand = مقطع + x حيث x في WILDCARD.
        if n >= 2 && WILDCARD.contains(&labels[i + 1..].join(".").as_str()) {
            best = best.max(n);
        }
    }
    let take = best.min(labels.len());
    labels[labels.len() - take..].join(".")
}

/// النطاق القابل للتسجيل: لاحقة عامة + مقطع واحد قبلها.
/// إن كان المضيف لاحقة عامة نفسها أو مقطعًا واحدًا رجع
/// كما هو (لا نطاق قابل للتسجيل فوقه).
pub fn registrable_domain(host: &str) -> String {
    let host = host.trim().trim_end_matches('.').to_ascii_lowercase();
    let labels: Vec<&str> = host.split('.').filter(|l| !l.is_empty()).collect();
    if labels.len() <= 1 {
        return host;
    }
    let suffix = public_suffix(&host);
    let suffix_labels = if suffix.is_empty() {
        1
    } else {
        suffix.split('.').count()
    };
    if labels.len() <= suffix_labels {
        return host;
    }
    labels[labels.len() - suffix_labels - 1..].join(".")
}

/// عدد قواعد PSL المدمجة (للوثيقة/الإحصاء الصادق).
pub fn psl_rule_count() -> usize {
    EXACT.len() + WILDCARD.len() + EXCEPTION.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn psl_exact_multi_label() {
        assert_eq!(public_suffix("www.bbc.co.uk"), "co.uk");
        assert_eq!(registrable_domain("www.bbc.co.uk"), "bbc.co.uk");
        assert_eq!(registrable_domain("a.b.example.co.uk"), "example.co.uk");
        assert_eq!(registrable_domain("shop.example.com.eg"), "example.com.eg");
        assert_eq!(registrable_domain("www.example.com"), "example.com");
        assert_eq!(registrable_domain("a.b.example.com"), "example.com");
        // لاحقة عامة نفسها: لا قابل للتسجيل فوقها.
        assert_eq!(registrable_domain("co.uk"), "co.uk");
        assert_eq!(registrable_domain("com"), "com");
        assert_eq!(registrable_domain("localhost"), "localhost");
    }

    #[test]
    fn psl_private_suffixes_separate_tenants() {
        assert_eq!(registrable_domain("alice.github.io"), "alice.github.io");
        assert_eq!(registrable_domain("www.alice.github.io"), "alice.github.io");
        assert_ne!(
            registrable_domain("alice.github.io"),
            registrable_domain("bob.github.io")
        );
        assert_eq!(
            registrable_domain("bucket.s3.amazonaws.com"),
            "bucket.s3.amazonaws.com"
        );
        assert_eq!(
            registrable_domain("shop.myshopify.com"),
            "shop.myshopify.com"
        );
        assert_ne!(
            registrable_domain("a.notion.site"),
            registrable_domain("b.notion.site")
        );
    }

    #[test]
    fn psl_wildcard_and_exception() {
        // *.kawasaki.jp: foo.kawasaki.jp لاحقة عامة.
        assert_eq!(public_suffix("a.foo.kawasaki.jp"), "foo.kawasaki.jp");
        assert_eq!(registrable_domain("a.foo.kawasaki.jp"), "a.foo.kawasaki.jp");
        // !city.kawasaki.jp: city.kawasaki.jp قابل للتسجيل.
        assert_eq!(public_suffix("www.city.kawasaki.jp"), "kawasaki.jp");
        assert_eq!(
            registrable_domain("www.city.kawasaki.jp"),
            "city.kawasaki.jp"
        );
        assert_eq!(registrable_domain("www.ck"), "www.ck");
        assert_eq!(registrable_domain("a.b.ck"), "a.b.ck");
    }

    #[test]
    fn psl_unknown_falls_back_to_last_label() {
        // TLD غير مغطى: قاعدة * كما PSL الأصلية.
        assert_eq!(public_suffix("a.b.example.zzz"), "zzz");
        assert_eq!(registrable_domain("a.b.example.zzz"), "example.zzz");
        assert!(psl_rule_count() > 300);
    }
}
