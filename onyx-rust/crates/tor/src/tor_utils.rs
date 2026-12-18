// Copyright (c) 2021 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at http://mozilla.org/MPL/2.0/.

//! منطق Tor النقي: التحقق من أسطر الجسور، إعدادات الجسور،
//! وقرار البروكسي المخصص — ترجمة حرفية إلى Rust من brave-core
//! (MPL 2.0)، commit `94b90e57081f23ad4fed2e803cd5f06a5708a85b`
//! (1.104.1)، الملفات:
//! - `components/tor/tor_utils.h` و`tor_utils.cc` (الوحدة كلها)
//! - اختباراتها: `components/tor/tor_utils_unittest.cc`
//!   (22 اختبارًا، معكوسة هنا بنفس البيانات والحالات)
//! - مدخلات حدود حرفيًا من مصدرها: `components/tor/pref_names.h`
//!   و`tor_constants.h` في [`crate::pref_names`].
//!
//! لماذا هذه الوحدة أولًا: أنقى وحدة في `components/tor` وأوضحها
//! حدودًا — لا سوكت ولا عملية خارجية ولا واجهة، وكلها قرارات
//! فوق سلاسل وقيم prefs، ولها unittest أصلي مكتمل. البدائل
//! أثقل حدودًا: `custom_proxy_checker` سوكت SOCKS5 على خيط IO،
//! و`tor_control` بروتوكول تحكم كامل (1,363 سطرًا)،
//! و`tor_navigation_throttle` مربوط بسجل تنقل Chromium.
//! والأهم أمنيًا: [`is_valid_bridge_line`] هو الحارس الذي يمنع
//! حقن أوامر إضافية في منفذ تحكم Tor عبر سطر جسر ملغوم،
//! و[`parse_custom_proxy`] يمنع توجيه نوافذ Tor إلى بروكسي
//! SOCKS5 غير مشفر خارج الشبكة المحلية.
//!
//! ## عيوب مطابقة صريحة (حدود Chromium، SPEC-AR.md بندا 14 و15)
//! المحرك Chromium يبقى تحت كما هو، فدوال `net::` و`network::`
//! التي يستدعيها الأصل ليست في سورس brave-core ولا تُعاد
//! كتابتها هنا من الذاكرة. تظهر كواجهة [`NetBoundary`] بأسماء
//! الأصل، وحد الربط لاحقًا يمرّر تنفيذ Chromium الحقيقي:
//! - `net::ParseHostAndPort` و`net::IPAddress::AssignFromIPLiteral`
//!   و`net::IsCanonicalizedHostCompliant` في فحص المضيف؛
//! - `net::IPAddress::FromIPLiteral` و
//!   `network::IPAddressToIPAddressSpace` في البروكسي المخصص.
//!   حتى يقوم الربط، الوحدة وحدها لا تنفّذ تلك الاستدعاءات؛
//!   اختباراتها تستعمل بديل اختبار موثقًا في مكانه، مبنيًا فقط
//!   على ما تصرّح به تعليقات الأصل وحالات اختباره، ولا يُقدَّم
//!   كترجمة لتلك الدوال.
//! - `base::Value`/`base::DictValue` و`PrefService` حدود حالة
//!   من Chromium: تُمثَّل هنا بأنواع [`Value`]/[`DictValue`]
//!   ومدخلات صريحة بنفس دلالات القراءة التي يستعملها الأصل
//!   (`FindInt`/`FindList`/`FindDict` تعيد لا شيء عند الغياب أو
//!   اختلاف النوع)، ولا يُدّعى أنها `base::Value` نفسها.
//! - `chrome::kInitialProfile` و`prefs::kProfileLastUsed` من
//!   upstream غير الموجود في اللقطة: قيمتاهما لا تُخترعان،
//!   وقرار الترحيل يأخذ اسم البروفايل الأولي مدخلًا.
//! - تسجيلات `VLOG(1)` عند إسقاط سطر جسر أو تجاوز الحد لا
//!   مقابل لها هنا؛ النتيجة نفسها، والتسجيل حد ربط.
//! - عميل Tor الخارجي نفسه (العملية المضمّنة وتوزيعها وتحديثها
//!   عبر مكوّن `Brave Tor Client Updater` وخدمة moat لجلب
//!   الجسور المدمجة) ليس في هذه الوحدة ولا في سورس العميل
//!   وحده: يحتاج مقابلًا عندنا (SPEC-AR.md بند 6)، وقوائم
//!   الجسور المدمجة الثابتة هنا حرفية كما في الأصل حتى يقوم
//!   المقابل ويُعرض الاستبدال على عبد الله.
//!
//! ## أمانة سلوكية مقصودة
//! - القيم والترتيب والفروع كما في الأصل: حدّا الطول والعدد،
//!   كشف اسم النقل الاختياري بوجود `:` أو `.`، البصمة الاختيارية
//!   بعد المضيف مباشرة، افتراضيا `use_bridges`/`use_builtin_bridges`
//!   عند الغياب (0 و1) مقابل رجوع `CastToEnum` للحد الأدنى عند
//!   قيمة خارج النطاق، تحميل قائمتَي المستخدم حرفيًا بلا تصفية
//!   مقابل تصفية المدمجة عند الاستيعاب، وعدم مسح قائمة مدمجة
//!   مخزنة حين تأتي حمولة كلها غير صالحة.
//! - أخطاء إملائية في معرّفات الأصل (`kObfs4Briges` و
//!   `kMeekAzureBriges` و`kRequestedBrigesKey`) لا تغيّر أي
//!   قيمة؛ المفتاح النصي `requested_bridges` صحيح كما هو.
//!
//! ## قرارات الأداء
//! - صفر تخصيص في التحقق من سطر جسر: تقسيم مقترض على المسافات
//!   بلا `vector<string_view>`، وخفض حالة المضيف يخصّص فقط حين
//!   فيه حرف كبير فعلًا (الأصل يبني سلسلة جديدة دائمًا).
//! - [`filter_bridge_lines`] مكرِّر كسول يقترض الأسطر الصالحة
//!   ويقف بعد 64 صالحًا؛ الأصل ينسخ كل سطر محتفظ به في
//!   `vector<string>`. النسخ الوحيد هنا عند تخزين قائمة مدمجة
//!   في [`BridgesConfig`] كما يخزّنها الأصل.
//! - القوائم المدمجة الثابتة شرائح `&'static str` جاهزة؛ الأصل
//!   يبني ثلاث `vector<string>` عند أول استعمال ويحتفظ بها.
//! - لا تبعيات خارجية إطلاقًا.

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::fmt;
use std::net::{IpAddr, Ipv6Addr};

use crate::pref_names::TOR_PROFILE_DIR;

/// أقصى طول لسطر جسر واحد (`kMaxBridgeLineLength` في الأصل،
/// بالبايت كما يقيس `std::string_view::size`).
pub const MAX_BRIDGE_LINE_LENGTH: usize = 1024;
/// أقصى عدد أسطر جسور يُهيَّأ بها Tor دفعة واحدة
/// (`kMaxBridgeLines` في الأصل).
pub const MAX_BRIDGE_LINES: usize = 64;

/// نتيجة `net::ParseHostAndPort` كما يستهلكها الأصل: المضيف
/// (بلا قوسي IPv6) والمنفذ، و`-1` حين لا منفذ في النص.
/// المضيف في الأصل `std::string` مملوكة قد تختلف بايتاتها عن
/// شريحة من النص المدخل (تطبيع/فك ترميز عند حد Chromium)،
/// فهو هنا `Cow` لا شريحة مقترضة إجباريًا (إصلاح مراجعة
/// مستقلة: الشريحة كانت تضيّق عقد الحد بلا دليل من الأصل).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParsedHostPort<'a> {
    pub host: Cow<'a, str>,
    pub port: i32,
}

/// فضاء عنوان IP كما يسمّيه `network::mojom::IPAddressSpace`
/// في upstream؛ الأصل يرفض `kPublic` فقط. الأسماء الظاهرة في
/// اللقطة نفسها هي `kPublic` و`kLocal` (الشبكة المحلية) و
/// `kLoopback` (الحلقة المحلية) — لا `kPrivate` في أي استعمال
/// باللقطة (إصلاح مراجعة مستقلة: النسخة الأولى اخترعت
/// `Private` ودمجت الحلقة في `Local`). أي قيمة أخرى في تعداد
/// Chromium الكامل خارج اللقطة تبقى حد ربط غير مُتحقق منه.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IpAddressSpace {
    Public,
    Local,
    Loopback,
}

/// حدود Chromium الشبكية التي يستدعيها الأصل، بأسمائها.
/// تنفيذها الحقيقي في طبقة Chromium تحتنا (بند 14)؛ لا تنفيذ
/// إنتاجي لها في هذه الوحدة، وأي تنفيذ يمرّره حد الربط يجب أن
/// يكون دوال Chromium نفسها لا تقريبًا لها (بند 15).
pub trait NetBoundary {
    /// `net::ParseHostAndPort(token, &host, &port)`: يعالج IPv6
    /// المقوَّس، ويرفض بيانات الاعتماد المضمّنة والنقطتين
    /// العاريتين في الآخر والمنافذ خارج النطاق (تعليق الأصل).
    /// المنفذ اختياري وغيابه `-1`، والمنفذ 0 يُقبَل هنا ويرفضه
    /// المستدعي كما في الأصل.
    fn parse_host_and_port<'a>(&self, token: &'a str) -> Option<ParsedHostPort<'a>>;
    /// `net::IPAddress::AssignFromIPLiteral(host)`.
    fn is_ip_literal(&self, host: &str) -> bool;
    /// `net::IsCanonicalizedHostCompliant(host)` ومدخلها في
    /// الأصل مخفوض الحالة دائمًا؛ المستدعي هنا يخفّض قبله.
    fn is_canonicalized_host_compliant(&self, lowercased_host: &str) -> bool;
    /// `net::IPAddress::FromIPLiteral(address)`.
    fn parse_ip_literal(&self, address: &str) -> Option<IpAddr>;
    /// `network::IPAddressToIPAddressSpace(ip)`.
    fn ip_address_space(&self, ip: &IpAddr) -> IpAddressSpace;
}

// البصمات SHA-1 مشفرة hex لهوية الجسر (`kFingerprintLength`).
const FINGERPRINT_LENGTH: usize = 40;

// أسماء وسائط النقل الإضافي (`cert` و`iat-mode` و
// `utls-imitate`...) وأسماء النقل نفسه (`obfs4` و`meek_lite`...):
// `IsValidIdentifier` في الأصل.
fn is_valid_identifier(token: &str) -> bool {
    !token.is_empty()
        && token
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

// `IsSafeBridgeChar` في الأصل: ASCII قابل للطباعة فقط، فيُرفض
// CR وLF اللذان ينهيان أمر منفذ التحكم ويحقنان أمرًا آخر،
// والتاب وNUL وكل بايت غير ASCII؛ وعلامة الاقتباس والشرطة
// المائلة العكسية مستبعدتان فوق ذلك لأنهما تغيّران اقتباس
// وسيط SETCONF.
fn is_safe_bridge_char(b: u8) -> bool {
    // IsAsciiPrintable: 0x20..=0x7E (المسافة + القابل للرسم).
    (b == b' ' || b.is_ascii_graphic()) && b != b'"' && b != b'\\'
}

fn is_valid_host_port(token: &str, net: &dyn NetBoundary) -> bool {
    // `IsValidHostPort` في الأصل، بترتيب فحوصه نفسه.
    let Some(parsed) = net.parse_host_and_port(token) else {
        return false;
    };
    // ParseHostAndPort يقبل المنفذ 0، وTor لا يتصل به.
    if parsed.port == 0 {
        return false;
    }
    if net.is_ip_literal(&parsed.host) {
        return true;
    }
    // خفض حالة متعمد لا canonicalization: السطر الأصلي لا صورة
    // مقننة منه هو ما يصل Tor، وTor لا يقنّن بنفسه؛ وفحص
    // الامتثال يفترض مدخلًا مخفوض الحالة (تعليق الأصل).
    if parsed.host.bytes().any(|b| b.is_ascii_uppercase()) {
        net.is_canonicalized_host_compliant(&parsed.host.to_ascii_lowercase())
    } else {
        net.is_canonicalized_host_compliant(&parsed.host)
    }
}

fn is_fingerprint(token: &str) -> bool {
    token.len() == FINGERPRINT_LENGTH && token.bytes().all(|b| b.is_ascii_hexdigit())
}

// وسائط نقل إضافية لاحقة مثل `iat-mode=0` أو `cert=...`؛
// القيم معتمة فلا يُفحص إلا الشكل والمفتاح (`IsValidTransportArg`).
fn is_valid_transport_arg(token: &str) -> bool {
    match token.split_once('=') {
        Some((key, value)) => !value.is_empty() && is_valid_identifier(key),
        None => false,
    }
}

/// مقابل `tor::IsValidBridgeLine`: هل يطابق السطر قواعد
/// `parse_bridge_line()` في Tor نفسه، ولا يحمل حرفًا يخرج به
/// من وسيط SETCONF المقتبس في منفذ التحكم؟ سطر يفشل هنا غير
/// صالح لـTor وغير آمن لتمريره إليه معًا (تعليق الأصل).
///
/// القواعد كما يوثقها الأصل:
/// `[<transport-name>] <host>[:<port>] [<fingerprint>] [<key>=<value> ...]`
pub fn is_valid_bridge_line(line: &str, net: &dyn NetBoundary) -> bool {
    if line.is_empty() || line.len() > MAX_BRIDGE_LINE_LENGTH {
        return false;
    }
    if !line.bytes().all(is_safe_bridge_char) {
        return false;
    }

    // Tor يقسم أسطر Bridge على المسافات، فالحقل لا يحمل مسافة
    // أبدًا؛ وفحص الحروف الآمنة رفض كل مسافة بيضاء أخرى، فلا
    // تقليم لازمًا. القطع الفارغة تُسقَط كما في
    // SPLIT_WANT_NONEMPTY عند الأصل.
    let mut tokens = line.split(' ').filter(|t| !t.is_empty());
    let Some(mut token) = tokens.next() else {
        return false;
    };

    // اسم النقل البادئ اختياري، ولا يحمل `:` ولا `.` أبدًا،
    // بينما <host>[:<port>] بعده يحمل أحدهما دائمًا، فيُميَّز
    // الشكلان بلا نظر للأمام (تعليق الأصل).
    if !token.contains([':', '.']) {
        if !is_valid_identifier(token) {
            return false;
        }
        let Some(next) = tokens.next() else {
            return false;
        };
        token = next;
    }

    // <host>[:<port>] هو الحقل الوحيد الإلزامي.
    if !is_valid_host_port(token, net) {
        return false;
    }

    // البصمة اختيارية، وحين توجد تلي المضيف مباشرة؛ وما تبقى
    // كله وسائط نقل. (الأصل يتقدم مؤشرًا واحدًا عند بصمة؛ هنا
    // أول لاحق إن لم يكن بصمة يُفحص وسيطًا كما هو.)
    let mut rest = tokens;
    if let Some(first) = rest.next() {
        if is_fingerprint(first) {
            return rest.all(is_valid_transport_arg);
        }
        return is_valid_transport_arg(first) && rest.all(is_valid_transport_arg);
    }
    true
}

/// مقابل `tor::FilterBridgeLines`: الأسطر التي يمكن تهيئة Tor
/// بها بأمان، بترتيبها الأصلي؛ ما يرفضه
/// [`is_valid_bridge_line`] يُسقَط، وبحد أقصى
/// [`MAX_BRIDGE_LINES`] صالحًا يُحتفظ به (غير الصالح لا يستهلك
/// خانة من الحد، كما في حلقة الأصل). تسجيلات VLOG(1) عند
/// الإسقاط والتجاوز حد ربط لا مقابل لها هنا.
/// مقابل `tor::FilterBridgeLines` بتوقيع الأصل نفسه: يفحص
/// كل الأسطر فورًا (حتى بلوغ حد 64 صالحًا كما في حلقة
/// الأصل) ويعيد الأسطر المحتفظ بها مملوكة. المكرِّر الكسول
/// [`filter_bridge_lines`] إضافة أداء لا بديل عن هذه القدرة
/// (SPEC-AR.md بند 18: لا اختصار بحجة صفر التخصيص).
pub fn filter_bridge_lines_owned(bridges: &[String], net: &dyn NetBoundary) -> Vec<String> {
    let mut result = Vec::with_capacity(bridges.len().min(MAX_BRIDGE_LINES));
    for bridge in bridges {
        if result.len() == MAX_BRIDGE_LINES {
            break;
        }
        if !is_valid_bridge_line(bridge, net) {
            continue;
        }
        result.push(bridge.clone());
    }
    result
}

pub fn filter_bridge_lines<'a, I>(
    bridges: I,
    net: &'a dyn NetBoundary,
) -> impl Iterator<Item = &'a str> + 'a
where
    I: IntoIterator<Item = &'a str> + 'a,
{
    bridges
        .into_iter()
        .filter(move |bridge| is_valid_bridge_line(bridge, net))
        .take(MAX_BRIDGE_LINES)
}

// القوائم المدمجة الثابتة في `GetBuiltinBridges` بالأصل
// (anonymous namespace)، حرفيًا وبنفس الترتيب؛ هي مرجع شكل
// سطر الجسر السليم عند الأصل نفسه، واختباره يحرس ألا يرفضها
// التحقق أبدًا. أسماء متغيرات الأصل فيها خطأ إملائي
// (`kObfs4Briges`/`kMeekAzureBriges`) لا يغيّر القيم.

const SNOWFLAKE_BRIDGES: &[&str] = &[
    "snowflake 192.0.2.4:80 8838024498816A039FCBBAB14E6F40A0843051FA fingerprint=8838024498816A039FCBBAB14E6F40A0843051FA url=https://1098762253.rsc.cdn77.org/ fronts=www.cdn77.com,www.phpmyadmin.net ice=stun:stun.l.google.com:19302,stun:stun.antisip.com:3478,stun:stun.bluesip.net:3478,stun:stun.dus.net:3478,stun:stun.epygi.com:3478,stun:stun.sonetel.net:3478,stun:stun.uls.co.za:3478,stun:stun.voipgate.com:3478,stun:stun.voys.nl:3478 utls-imitate=hellorandomizedalpn",
    "snowflake 192.0.2.3:80 2B280B23E1107BB62ABFC40DDCC8824814F80A72 fingerprint=2B280B23E1107BB62ABFC40DDCC8824814F80A72 url=https://1098762253.rsc.cdn77.org/ fronts=www.cdn77.com,www.phpmyadmin.net ice=stun:stun.l.google.com:19302,stun:stun.antisip.com:3478,stun:stun.bluesip.net:3478,stun:stun.dus.net:3478,stun:stun.epygi.com:3478,stun:stun.sonetel.com:3478,stun:stun.uls.co.za:3478,stun:stun.voipgate.com:3478,stun:stun.voys.nl:3478 utls-imitate=hellorandomizedalpn",
];

const OBFS4_BRIDGES: &[&str] = &[
    "obfs4 193.11.166.194:27020 86AC7B8D430DAC4117E9F42C9EAED18133863AAF cert=0LDeJH4JzMDtkJJrFphJCiPqKx7loozKN7VNfuukMGfHO0Z8OGdzHVkhVAOfo1mUdv9cMg iat-mode=0",
    "obfs4 193.11.166.194:27015 2D82C2E354D531A68469ADF7F878FA6060C6BACA cert=4TLQPJrTSaDffMK7Nbao6LC7G9OW/NHkUwIdjLSS3KYf0Nv4/nQiiI8dY2TcsQx01NniOg iat-mode=0",
    "obfs4 85.31.186.26:443 91A6354697E6B02A386312F68D82CF86824D3606 cert=PBwr+S8JTVZo6MPdHnkTwXJPILWADLqfMGoVvhZClMq/Urndyd42BwX9YFJHZnBB3H0XCw iat-mode=0",
    "obfs4 146.57.248.225:22 10A6CD36A537FCE513A322361547444B393989F0 cert=K1gDtDAIcUfeLqbstggjIw2rtgIKqdIhUlHp82XRqNSq/mtAjp1BIC9vHKJ2FAEpGssTPw iat-mode=0",
    "obfs4 209.148.46.65:443 74FAD13168806246602538555B5521A0383A1875 cert=ssH+9rP8dG2NLDN2XuFw63hIO/9MNNinLmxQDpVa+7kTOa9/m+tGWT1SmSYpQ9uTBGa6Hw iat-mode=0",
    "obfs4 193.11.166.194:27025 1AE2C08904527FEA90C4C4F8C1083EA59FBC6FAF cert=ItvYZzW5tn6v3G4UnQa6Qz04Npro6e81AP70YujmK/KXwDFPTs3aHXcHp4n8Vt6w/bv8cA iat-mode=0",
    "obfs4 45.145.95.6:27015 C5B7CD6946FF10C5B3E89691A7D3F2C122D2117C cert=TD7PbUO0/0k6xYHMPW3vJxICfkMZNdkRrb63Zhl5j9dW3iRGiCx0A7mPhe5T2EDzQ35+Zw iat-mode=0",
    "obfs4 51.222.13.177:80 5EDAC3B810E12B01F6FD8050D2FD3E277B289A08 cert=2uplIpLQ0q9+0qMFrK5pkaYRDOe460LL9WHBvatgkuRr/SL31wBOEupaMMJ6koRE6Ld0ew iat-mode=0",
    "obfs4 37.218.245.14:38224 D9A82D2F9C2F65A18407B1D2B764F130847F8B5D cert=bjRaMrr1BRiAW8IE9U5z27fQaYgOhX1UCmOpg2pFpoMvo6ZgQMzLsaTzzQNTlm7hNcb+Sg iat-mode=0",
    "obfs4 192.95.36.142:443 CDF2E852BF539B82BD10E27E9115A31734E378C2 cert=qUVQ0srL1JI/vO6V6m/24anYXiJD3QP2HgzUKQtQ7GRqqUvs7P+tG43RtAqdhLOALP7DJQ iat-mode=1",
    "obfs4 85.31.186.98:443 011F2599C0E9B27EE74B353155E244813763C3E5 cert=ayq0XzCwhpdysn5o0EyDUbmSOx3X/oTEbzDMvczHOdBJKlvIdHHLJGkZARtT4dcBFArPPg iat-mode=0",
];

const MEEK_AZURE_BRIDGES: &[&str] = &[
    "meek_lite 192.0.2.18:80 BE776A53492E1E044A26F17306E1BC46A55A1625 url=https://meek.azureedge.net/ front=ajax.aspnetcdn.com",
];

/// تمثيل حدّي لأنواع `base::Value` التي تلمسها هذه الوحدة،
/// بنفس التمييز النوعي الذي تعتمد عليه قراءات الأصل. ليست
/// `base::Value` نفسها (عيب مطابقة موثق في رأس الملف)؛ حد
/// الربط يحوّل بينهما.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Null,
    Bool(bool),
    Int(i32),
    Double(f64),
    String(String),
    Blob(Vec<u8>),
    List(Vec<Value>),
    Dict(DictValue),
}

/// تمثيل حدّي لـ`base::DictValue`: أزواج مفتاح/قيمة مرتبة
/// بالمفتاح كما تخزّنها خريطة Chromium المسطحة داخليًا، و`Set`
/// يستبدل الموجود كما في الأصل، وقراءات `Find*` تعيد لا شيء
/// عند غياب المفتاح أو اختلاف نوع القيمة كما في الأصل.
/// (إصلاح مراجعة مستقلة: النسخة الأولى حفظت ترتيب الإدخال
/// واختبرته، وهو ليس ترتيب تخزين الأصل ولا ناتج كتابته.)
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DictValue {
    entries: Vec<(String, Value)>,
}

impl DictValue {
    pub fn new() -> Self {
        Self::default()
    }

    /// `base::DictValue::Set`: يستبدل الموجود في موضعه، ويُدخل
    /// الجديد في موضعه المرتب بالمفتاح.
    pub fn set(&mut self, key: &str, value: Value) {
        match self.entries.binary_search_by(|(k, _)| k.as_str().cmp(key)) {
            Ok(index) => self.entries[index].1 = value,
            Err(index) => self.entries.insert(index, (key.to_owned(), value)),
        }
    }

    pub fn get(&self, key: &str) -> Option<&Value> {
        self.entries.iter().find(|(k, _)| k == key).map(|(_, v)| v)
    }

    /// `base::DictValue::FindInt`.
    pub fn find_int(&self, key: &str) -> Option<i32> {
        match self.get(key) {
            Some(Value::Int(v)) => Some(*v),
            _ => None,
        }
    }

    /// `base::DictValue::FindList`.
    pub fn find_list(&self, key: &str) -> Option<&[Value]> {
        match self.get(key) {
            Some(Value::List(v)) => Some(v),
            _ => None,
        }
    }

    /// `base::DictValue::FindDict`.
    pub fn find_dict(&self, key: &str) -> Option<&DictValue> {
        match self.get(key) {
            Some(Value::Dict(v)) => Some(v),
            _ => None,
        }
    }

    /// الأزواج مرتبة بالمفتاح كما في تخزين `base::DictValue`
    /// الداخلي، لا بترتيب استدعاءات `Set`.
    pub fn entries(&self) -> &[(String, Value)] {
        &self.entries
    }
}

// مفاتيح قاموس إعدادات الجسور في anonymous namespace بالأصل.
// اسم ثابت الأصل `kRequestedBrigesKey` فيه خطأ إملائي وقيمته
// صحيحة كما هي هنا.
const USE_BRIDGES_KEY: &str = "use_bridges";
const USE_BUILTIN_BRIDGES_KEY: &str = "use_builtin_bridges";
const BUILTIN_BRIDGES_KEY: &str = "builtin_bridges";
const REQUESTED_BRIDGES_KEY: &str = "requested_bridges";
const PROVIDED_BRIDGES_KEY: &str = "provided_bridges";

/// قائمة جسور مدمجة كما يعيدها `BridgesConfig::GetBuiltinBridges`:
/// مخزنة من خدمة moat أو ثابتة مدمجة في الكود. الأصل يعيد
/// `const std::vector<std::string>&` في الحالتين لأنه يبني
/// الثابتة سلاسل مملوكة؛ هنا الثابتة مقترضة بلا نسخ.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BuiltinBridges<'a> {
    Stored(&'a [String]),
    Hardcoded(&'static [&'static str]),
}

impl<'a> BuiltinBridges<'a> {
    pub fn iter(&self) -> impl Iterator<Item = &'a str> + 'a {
        // توحيد النوعين في مكرِّر واحد بلا تخصيص: فرعان على
        // شريحتين مختلفتي العنصر، يُسلسَلان بفرع فارغ.
        let (stored, hardcoded): (&'a [String], &'static [&'static str]) = match self {
            BuiltinBridges::Stored(list) => (list, &[]),
            BuiltinBridges::Hardcoded(list) => (&[], list),
        };
        stored
            .iter()
            .map(String::as_str)
            .chain(hardcoded.iter().copied())
    }

    pub fn len(&self) -> usize {
        match self {
            BuiltinBridges::Stored(list) => list.len(),
            BuiltinBridges::Hardcoded(list) => list.len(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// مقابل `tor::BridgesConfig` بكل حقوله وافتراضياته: الاستعمال
/// `kNotUsed` والمدمج `kObfs4` كما في الأصل. الأصل يمنع النسخ
/// ويسمح بالنقل؛ هنا `Clone` متاح لأن حد القيمة يحتاجه، ولا
/// سلوك يعتمد على منع النسخ في هذه الوحدة.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BridgesConfig {
    pub use_bridges: Usage,
    pub use_builtin: BuiltinType,
    pub builtin_bridges: BTreeMap<BuiltinType, Vec<String>>,
    pub requested_bridges: Vec<String>,
    pub provided_bridges: Vec<String>,
}

/// `BridgesConfig::Usage` في الأصل، بنفس القيم: مستعمل في
/// الـprefs والواجهة فالحذر عند تعديله (تعليق الأصل، ومرجعه
/// `brave_tor_subpage.js`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Usage {
    #[default]
    NotUsed = 0,
    BuiltIn = 1,
    Request = 2,
    Provide = 3,
}

/// `BridgesConfig::BuiltinType` في الأصل، بنفس القيم والترتيب
/// (ترتيب `std::map` في الأصل هو ترتيب القيم نفسه).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum BuiltinType {
    Snowflake = 0,
    #[default]
    Obfs4 = 1,
    MeekAzure = 2,
}

impl Usage {
    // `CastToEnum<Usage>` في الأصل: خارج [kNotUsed, kProvide]
    // يرجع للحد الأدنى kNotUsed، لا لأقرب حد.
    fn cast_from_int(value: i32) -> Self {
        match value {
            0 => Usage::NotUsed,
            1 => Usage::BuiltIn,
            2 => Usage::Request,
            3 => Usage::Provide,
            _ => Usage::NotUsed,
        }
    }
}

impl BuiltinType {
    // `CastToEnum<BuiltinType>` في الأصل: خارج
    // [kSnowflake, kMeekAzure] يرجع للحد الأدنى kSnowflake —
    // لاحظ الفرق عن افتراضي الغياب (kObfs4) في FromDict.
    fn cast_from_int(value: i32) -> Self {
        match value {
            0 => BuiltinType::Snowflake,
            1 => BuiltinType::Obfs4,
            2 => BuiltinType::MeekAzure,
            _ => BuiltinType::Snowflake,
        }
    }

    // `GetBuiltinTypeName` في الأصل.
    fn name(self) -> &'static str {
        match self {
            BuiltinType::Snowflake => "snowflake",
            BuiltinType::Obfs4 => "obfs4",
            BuiltinType::MeekAzure => "meek-azure",
        }
    }

    // القائمة الثابتة في `GetBuiltinBridges(type)` بالأصل.
    fn hardcoded_bridges(self) -> &'static [&'static str] {
        match self {
            BuiltinType::Snowflake => SNOWFLAKE_BRIDGES,
            BuiltinType::Obfs4 => OBFS4_BRIDGES,
            BuiltinType::MeekAzure => MEEK_AZURE_BRIDGES,
        }
    }
}

impl Default for BridgesConfig {
    fn default() -> Self {
        BridgesConfig {
            use_bridges: Usage::NotUsed,
            use_builtin: BuiltinType::Obfs4,
            builtin_bridges: BTreeMap::new(),
            requested_bridges: Vec::new(),
            provided_bridges: Vec::new(),
        }
    }
}

// `LoadBridgesList` في الأصل: لا قائمة = فارغة، وغير السلاسل
// يُتخطى، والسلاسل تُنسخ كما هي بلا تصفية — التصفية عند
// الاستعمال لا عند التحميل، لأن صفحة الإعدادات تعيد كتابة ما
// تقرأه فالتصفية هنا تحذف سطر المستخدم بدل تجاهله (تعليق
// الأصل المطوّل قبل `IsValidBridgeLine`).
fn load_bridges_list(list: Option<&[Value]>) -> Vec<String> {
    let Some(list) = list else {
        return Vec::new();
    };
    list.iter()
        .filter_map(|v| match v {
            Value::String(s) => Some(s.clone()),
            _ => None,
        })
        .collect()
}

impl BridgesConfig {
    /// مقابل `BridgesConfig::GetBuiltinBridges`: المخزنة لنوع
    /// الاستعمال الحالي إن وجدت وغير فارغة، وإلا الثابتة.
    pub fn get_builtin_bridges(&self) -> BuiltinBridges<'_> {
        if let Some(stored) = self.builtin_bridges.get(&self.use_builtin) {
            if !stored.is_empty() {
                return BuiltinBridges::Stored(stored);
            }
        }
        BuiltinBridges::Hardcoded(self.use_builtin.hardcoded_bridges())
    }

    /// مقابل `BridgesConfig::UpdateBuiltinBridges`: القاموس من
    /// خدمة moat في Tor فلا أحد يُبلَّغ بسطر فاسد؛ تُصفّى كل
    /// قائمة، ولا يُخزَّن شيء لنوع حمولته كلها غير صالحة فيبقى
    /// الرجوع للثابتة — وإن كان مخزنًا من قبل لا يُمسح، لأن
    /// الأصل لا يُسند إلا عند قائمة غير فارغة. ترتيب الأنواع
    /// كما في الأصل: snowflake ثم obfs4 ثم meek-azure.
    pub fn update_builtin_bridges(&mut self, dict: &DictValue, net: &dyn NetBoundary) {
        for builtin_type in [
            BuiltinType::Snowflake,
            BuiltinType::Obfs4,
            BuiltinType::MeekAzure,
        ] {
            let loaded = load_bridges_list(dict.find_list(builtin_type.name()));
            let filtered: Vec<String> = filter_bridge_lines(loaded.iter().map(String::as_str), net)
                .map(str::to_owned)
                .collect();
            if !filtered.is_empty() {
                self.builtin_bridges.insert(builtin_type, filtered);
            }
        }
    }

    /// مقابل `BridgesConfig::FromDict`: لا يفشل أبدًا في الأصل
    /// رغم نوعه الاختياري. غياب `use_bridges` أو اختلاف نوعه
    /// يعطي 0، وغياب `use_builtin_bridges` يعطي 1 (`kObfs4`)،
    /// بينما قيمة حاضرة خارج النطاق ترجع للحد الأدنى عبر
    /// `CastToEnum`. قائمتا المستخدم تُحمَّلان حرفيًا.
    pub fn from_dict(dict: &DictValue, net: &dyn NetBoundary) -> Option<Self> {
        let mut result = BridgesConfig {
            use_bridges: Usage::cast_from_int(dict.find_int(USE_BRIDGES_KEY).unwrap_or(0)),
            use_builtin: BuiltinType::cast_from_int(
                dict.find_int(USE_BUILTIN_BRIDGES_KEY).unwrap_or(1),
            ),
            ..BridgesConfig::default()
        };
        if let Some(bridges) = dict.find_dict(BUILTIN_BRIDGES_KEY) {
            result.update_builtin_bridges(bridges, net);
        }
        result.provided_bridges = load_bridges_list(dict.find_list(PROVIDED_BRIDGES_KEY));
        result.requested_bridges = load_bridges_list(dict.find_list(REQUESTED_BRIDGES_KEY));
        Some(result)
    }

    /// مقابل `BridgesConfig::FromValue`: لا قيمة أو قيمة ليست
    /// قاموسًا = لا شيء.
    pub fn from_value(value: Option<&Value>, net: &dyn NetBoundary) -> Option<Self> {
        match value {
            Some(Value::Dict(dict)) => Self::from_dict(dict, net),
            _ => None,
        }
    }

    /// مقابل `BridgesConfig::ToDict(include_builtin)`: استدعاءات
    /// `Set` بترتيب الأصل نفسه (الاستعمال، المدمج المستعمل،
    /// المدمجة إن طُلبت، المقدمة، المطلوبة)، والتخزين الناتج
    /// مرتب بالمفتاح كما في `base::DictValue`.
    pub fn to_dict(&self, include_builtin: bool) -> DictValue {
        fn save_list(bridges: &[String]) -> Value {
            Value::List(bridges.iter().map(|b| Value::String(b.clone())).collect())
        }

        let mut result = DictValue::new();
        result.set(USE_BRIDGES_KEY, Value::Int(self.use_bridges as i32));
        result.set(USE_BUILTIN_BRIDGES_KEY, Value::Int(self.use_builtin as i32));
        if include_builtin {
            let mut builtin = DictValue::new();
            for (builtin_type, bridges) in &self.builtin_bridges {
                builtin.set(builtin_type.name(), save_list(bridges));
            }
            result.set(BUILTIN_BRIDGES_KEY, Value::Dict(builtin));
        }
        result.set(PROVIDED_BRIDGES_KEY, save_list(&self.provided_bridges));
        result.set(REQUESTED_BRIDGES_KEY, save_list(&self.requested_bridges));
        result
    }

    /// مقابل `BridgesConfig::ToValue(include_builtin)`.
    pub fn to_value(&self, include_builtin: bool) -> Value {
        Value::Dict(self.to_dict(include_builtin))
    }
}

/// قرار `tor::MigrateLastUsedProfileFromLocalStatePrefs` بلا
/// `PrefService`: إن كان آخر بروفايل مستعمل غير فارغ ويساوي
/// مجلد بروفايل Tor القديم (`Tor Profile`)، يُكتب مكانه اسم
/// البروفايل الأولي — قيمته `chrome::kInitialProfile` من
/// upstream فتصل مدخلًا ولا تُخترع. يعيد القيمة الواجب كتابتها
/// في `prefs::kProfileLastUsed` أو لا شيء.
pub fn migrate_last_used_profile_decision<'a>(
    last_used_profile_name: &str,
    initial_profile: &'a str,
) -> Option<&'a str> {
    // ترحيل بروفايل Tor القديم: قد يكون آخر بروفايل نشط قبل
    // الترقية (تعليق الأصل).
    if !last_used_profile_name.is_empty() && last_used_profile_name == TOR_PROFILE_DIR {
        Some(initial_profile)
    } else {
        None
    }
}

/// نقطة نهاية بروكسي Tor المخصص كما يعيدها الأصل
/// `net::IPEndPoint`؛ عرضها النصي بصيغة `ToString` في الأصل
/// (`192.168.1.2:9050` و`[::1]:9050` في اختباره).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CustomProxyEndpoint {
    pub address: IpAddr,
    pub port: u16,
}

impl fmt::Display for CustomProxyEndpoint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.address {
            IpAddr::V4(ip) => write!(f, "{ip}:{}", self.port),
            IpAddr::V6(ip) => write!(f, "[{ip}]:{}", self.port),
        }
    }
}

/// مقابل `tor::ParseCustomProxy`: نقطة نهاية بروكسي Tor مخصص
/// عند عنوان IP ومنفذ، أو لا شيء ما لم يكن العنوان حرفيًا
/// يضعه `network::IPAddressToIPAddressSpace` على الحلقة
/// المحلية أو الشبكة المحلية والمنفذ غير صفري؛ IPv6
/// link-local مرفوض لحاجته معرّف منطقة. SOCKS5 غير مشفر،
/// فبروكسي خارج الشبكة المحلية يكشف كل طلبات نافذة Tor في
/// الطريق إليه (تعليق الأصل). ترتيب الفحوص كما في الأصل.
pub fn parse_custom_proxy(
    address: &str,
    port: u16,
    net: &dyn NetBoundary,
) -> Option<CustomProxyEndpoint> {
    // المنفذ 0 لا يُتصل به.
    if port == 0 {
        return None;
    }
    // عنوان IP فقط، فبلوغ البروكسي لا يحتاج بحث DNS.
    let mut ip_address = net.parse_ip_literal(address)?;
    // `IsIPv4MappedIPv6` ثم `ConvertIPv4MappedIPv6ToIPv4` في
    // الأصل: ::ffff:a.b.c.d تصبح a.b.c.d قبل أي فحص آخر.
    if let IpAddr::V6(ipv6) = ip_address {
        if let Some(ipv4) = ipv6.to_ipv4_mapped() {
            ip_address = IpAddr::V4(ipv4);
        }
    }
    // IPv6 link-local لا يُبلَغ إلا بواجهة (معرّف منطقة) لا
    // يحملها عنوان IP وحده.
    if let IpAddr::V6(ipv6) = ip_address {
        if is_ipv6_link_local(&ipv6) {
            return None;
        }
    }
    // SOCKS5 غير مشفر، فلا يُقبل إلا بروكسي على الحلقة
    // المحلية أو الشبكة المحلية.
    if net.ip_address_space(&ip_address) == IpAddressSpace::Public {
        return None;
    }
    Some(CustomProxyEndpoint {
        address: ip_address,
        port,
    })
}

// `net::IPAddress::IsLinkLocal` لعنوان IPv6: fe80::/10 تعريف
// النطاق نفسه، لا قرار Chromium خاص.
fn is_ipv6_link_local(ip: &Ipv6Addr) -> bool {
    (ip.segments()[0] & 0xffc0) == 0xfe80
}

/// مقابل `tor::GetCustomProxyPort`: المنفذ المخزن في
/// `tor.custom_proxy.port`، أو 0 إن حملت Local State قيمة لا
/// يمثلها `uint16_t` كملف محرر يدويًا. المدخل هو قيمة
/// `PrefService::GetInteger` عند حد الربط.
pub fn get_custom_proxy_port(stored_port: i32) -> u16 {
    u16::try_from(stored_port).unwrap_or(0)
}

/// مقابل `tor::GetCustomProxy`: البروكسي المخصص المخزن، أو لا
/// شيء إن لم يُضبط عنوان أو رفضه [`parse_custom_proxy`].
/// المدخلان قيمتا الـpref عند حد الربط.
pub fn get_custom_proxy(
    stored_address: &str,
    stored_port: i32,
    net: &dyn NetBoundary,
) -> Option<CustomProxyEndpoint> {
    if stored_address.is_empty() {
        return None;
    }
    parse_custom_proxy(stored_address, get_custom_proxy_port(stored_port), net)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// بديل اختبار لحدود Chromium الشبكية، ليس ترجمة لها ولا
    /// تنفيذًا إنتاجيًا: قواعده مأخوذة فقط مما تصرّح به
    /// تعليقات `tor_utils.cc` وحالات `tor_utils_unittest.cc`
    /// (IPv6 مقوَّس، رفض بيانات الاعتماد والنقطتين العاريتين
    /// والمنفذ خارج النطاق وقبول 0 عند المحلّل، مضيف بملصقات
    /// أبجدية رقمية و`_` و`-`، ونطاقات الحلقة/المحلية الواردة
    /// في حالات البروكسي). أي سلوك Chromium خارج ما تثبته تلك
    /// الحالات غير مدّعى هنا؛ الربط الحقيقي يمرّر دوال
    /// Chromium نفسها (بندا 14 و15).
    struct ChromiumNetDouble;

    impl NetBoundary for ChromiumNetDouble {
        fn parse_host_and_port<'a>(&self, token: &'a str) -> Option<ParsedHostPort<'a>> {
            fn parse_port(text: &str) -> Option<i32> {
                if text.is_empty() || !text.bytes().all(|b| b.is_ascii_digit()) {
                    return None;
                }
                let port: u32 = text.parse().ok()?;
                if port > 65535 {
                    return None;
                }
                Some(port as i32)
            }

            if let Some(rest) = token.strip_prefix('[') {
                let (host, after) = rest.split_once(']')?;
                if host.is_empty() {
                    return None;
                }
                return match after {
                    "" => Some(ParsedHostPort {
                        host: Cow::Borrowed(host),
                        port: -1,
                    }),
                    _ => {
                        let port = parse_port(after.strip_prefix(':')?)?;
                        Some(ParsedHostPort {
                            host: Cow::Borrowed(host),
                            port,
                        })
                    }
                };
            }
            // بيانات اعتماد مضمّنة في الـauthority مرفوضة.
            if token.contains('@') {
                return None;
            }
            match token.rsplit_once(':') {
                Some((host, port_text)) => {
                    if host.is_empty() || host.contains(':') {
                        return None;
                    }
                    Some(ParsedHostPort {
                        host: Cow::Borrowed(host),
                        port: parse_port(port_text)?,
                    })
                }
                None => {
                    if token.is_empty() {
                        None
                    } else {
                        Some(ParsedHostPort {
                            host: Cow::Borrowed(token),
                            port: -1,
                        })
                    }
                }
            }
        }

        fn is_ip_literal(&self, host: &str) -> bool {
            host.parse::<IpAddr>().is_ok()
        }

        fn is_canonicalized_host_compliant(&self, lowercased_host: &str) -> bool {
            !lowercased_host.is_empty()
                && lowercased_host.split('.').all(|label| {
                    !label.is_empty()
                        && label
                            .bytes()
                            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
                })
        }

        fn parse_ip_literal(&self, address: &str) -> Option<IpAddr> {
            address.parse::<IpAddr>().ok()
        }

        fn ip_address_space(&self, ip: &IpAddr) -> IpAddressSpace {
            // النطاقات الواردة في حالات الاختبار الأصلي فقط:
            // حلقة محلية، وخاصة RFC1918، وCGNAT، وlink-local
            // IPv4، وunique-local IPv6؛ ما عداها عام.
            match ip {
                IpAddr::V4(ip) => {
                    let o = ip.octets();
                    if o[0] == 127 {
                        IpAddressSpace::Loopback
                    } else if o[0] == 10
                        || (o[0] == 172 && (16..=31).contains(&o[1]))
                        || (o[0] == 192 && o[1] == 168)
                        || (o[0] == 100 && (64..=127).contains(&o[1]))
                        || (o[0] == 169 && o[1] == 254)
                    {
                        IpAddressSpace::Local
                    } else {
                        IpAddressSpace::Public
                    }
                }
                IpAddr::V6(ip) => {
                    if ip.is_loopback() {
                        IpAddressSpace::Loopback
                    } else if (ip.segments()[0] & 0xfe00) == 0xfc00 || is_ipv6_link_local(ip) {
                        IpAddressSpace::Local
                    } else {
                        IpAddressSpace::Public
                    }
                }
            }
        }
    }

    const NET: ChromiumNetDouble = ChromiumNetDouble;

    const VALID_BRIDGE: &str = "obfs4 193.11.166.194:27020 \
        86AC7B8D430DAC4117E9F42C9EAED18133863AAF \
        cert=0LDeJH4JzMDtkJJrFphJCiPqKx7loozKN7VNfuukMGfHO0Z8OGdzHVkhVAOfo1mUdv9cMg \
        iat-mode=0";
    const ANOTHER_VALID_BRIDGE: &str = "obfs4 85.31.186.26:443 \
        91A6354697E6B02A386312F68D82CF86824D3606 \
        cert=PBwr+S8JTVZo6MPdHnkTwXJPILWADLqfMGoVvhZClMq/Urndyd42BwX9YFJHZnBB3H0XCw \
        iat-mode=0";
    const INVALID_BRIDGE: &str = "obfs4 192.0.2.1:443 notakeyvaluepair";

    fn make_list(items: &[&str]) -> Value {
        Value::List(
            items
                .iter()
                .map(|s| Value::String((*s).to_owned()))
                .collect(),
        )
    }

    // -- القواعد (TorUtilsTest في الأصل) ---------------------------

    #[test]
    fn well_formed_bridges_are_accepted() {
        let bridges = [
            "192.0.2.1:443",
            "192.0.2.1",
            "example.com:443",
            "[2001:db8::1]:443",
            "[2001:db8::1]",
            "obfs4 192.0.2.1:443",
            "obfs4 192.0.2.1:443 86AC7B8D430DAC4117E9F42C9EAED18133863AAF",
            "obfs4 192.0.2.1:443 86ac7b8d430dac4117e9f42c9eaed18133863aaf",
            "obfs4 192.0.2.1:443 86Ac7B8d430DaC4117e9F42c9EaEd18133863aAf",
            "192.0.2.1:443 iat-mode=0",
            "meek_lite 192.0.2.18:80 url=https://meek.azureedge.net/ \
             front=ajax.aspnetcdn.com",
            "snowflake 192.0.2.4:80 utls-imitate=hellorandomizedalpn",
            "obfs4 My_Bridge.Example.COM:443",
            "obfs4 192.0.2.1:443 cert=abc=def==",
            VALID_BRIDGE,
            ANOTHER_VALID_BRIDGE,
        ];
        for bridge in bridges {
            assert!(
                is_valid_bridge_line(bridge, &NET),
                "wrongly rejected: {bridge}"
            );
        }
    }

    #[test]
    fn bridges_with_unsafe_characters_are_rejected() {
        let bridges = [
            "obfs4 192.0.2.1:443 iat-mode=0\" UseBridges=0",
            "obfs4 192.0.2.1:443 iat-mode=0\\",
            "obfs4 192.0.2.1:443 cert=a\\b",
            "obfs4 192.0.2.1:443\r\nSETCONF SocksPort=1234",
            "obfs4 192.0.2.1:443\nSETCONF SocksPort=1234",
            "obfs4 192.0.2.1:443\rSETCONF SocksPort=1234",
            "\r\nSETEVENTS",
            "\"",
            "obfs4\t192.0.2.1:443",
            // Cyrillic 'о' homoglyph في اسم النقل.
            "\u{043e}bfs4 192.0.2.1:443",
        ];
        for bridge in bridges {
            assert!(
                !is_valid_bridge_line(bridge, &NET),
                "wrongly accepted: {bridge:?}"
            );
        }
    }

    #[test]
    fn malformed_bridges_are_rejected() {
        let bridges = [
            "",
            " ",
            "obfs4",
            "obfs$4 192.0.2.1:443",
            "obfs4 :443",
            "obfs4 192.0.2.1:",
            "obfs4 192.0.2.1:notaport",
            "obfs4 192.0.2.1:99999",
            "obfs4 192.0.2.1:0",
            "obfs4 192.0.2.1:443:443",
            "obfs4 user:password@192.0.2.1:443",
            "obfs4 2001:db8::1",
            "obfs4 192.0.2.1/../:443",
            "obfs4 exa mple.com:443",
            "obfs4 192.0.2.1:443 86AC7B8D430DAC4117E9F42C9EAED18133863AA",
            "obfs4 192.0.2.1:443 notakeyvaluepair",
            "obfs4 192.0.2.1:443 ZZAC7B8D430DAC4117E9F42C9EAED18133863AAF",
            "obfs4 192.0.2.1:443 =0",
            "obfs4 192.0.2.1:443 iat-mode=",
            "obfs4 192.0.2.1:443 iat mode=0",
            "obfs4 192.0.2.1:443 iat$mode=0",
            "obfs4 192.0.2.1:443 86AC7B8D430DAC4117E9F42C9EAED18133863AAF \
             91A6354697E6B02A386312F68D82CF86824D3606",
        ];
        for bridge in bridges {
            assert!(
                !is_valid_bridge_line(bridge, &NET),
                "wrongly accepted: {bridge:?}"
            );
        }
    }

    #[test]
    fn embedded_nul_is_rejected() {
        let line = "obfs4 192.0.2.1:443\0 iat-mode=0";
        assert_eq!(line.len(), 31);
        assert!(!is_valid_bridge_line(line, &NET));
    }

    #[test]
    fn overlong_bridges_are_rejected() {
        let mut too_long = String::from("obfs4 192.0.2.1:443 pad=");
        too_long.push_str(&"a".repeat(MAX_BRIDGE_LINE_LENGTH));
        assert!(!is_valid_bridge_line(&too_long, &NET));
        // نفس السطر مقصوصًا عند الحد بالضبط يبقى مقبولًا.
        assert!(is_valid_bridge_line(
            &too_long[..MAX_BRIDGE_LINE_LENGTH],
            &NET
        ));
    }

    #[test]
    fn hardcoded_builtin_bridges_pass_validation() {
        for builtin_type in [
            BuiltinType::Snowflake,
            BuiltinType::Obfs4,
            BuiltinType::MeekAzure,
        ] {
            let config = BridgesConfig {
                use_builtin: builtin_type,
                ..BridgesConfig::default()
            };
            let hardcoded = config.get_builtin_bridges();
            assert!(!hardcoded.is_empty());
            for bridge in hardcoded.iter() {
                assert!(
                    is_valid_bridge_line(bridge, &NET),
                    "built-in bridge rejected: {bridge}"
                );
            }
        }
        // أعداد القوائم الثابتة كما في الأصل: 2 و11 و1.
        assert_eq!(SNOWFLAKE_BRIDGES.len(), 2);
        assert_eq!(OBFS4_BRIDGES.len(), 11);
        assert_eq!(MEEK_AZURE_BRIDGES.len(), 1);
    }

    // -- التصفية ---------------------------------------------------

    #[test]
    fn filter_bridge_lines_drops_invalid_entries_in_place() {
        let input = [VALID_BRIDGE, INVALID_BRIDGE, ANOTHER_VALID_BRIDGE];
        let result: Vec<&str> = filter_bridge_lines(input, &NET).collect();
        assert_eq!(result, [VALID_BRIDGE, ANOTHER_VALID_BRIDGE]);
    }

    #[test]
    fn filter_bridge_lines_caps_the_list() {
        let input: Vec<String> = (0..MAX_BRIDGE_LINES * 2)
            .map(|i| format!("obfs4 192.0.2.1:{}", 443 + i))
            .collect();
        let result: Vec<&str> =
            filter_bridge_lines(input.iter().map(String::as_str), &NET).collect();
        let expected: Vec<&str> = input[..MAX_BRIDGE_LINES]
            .iter()
            .map(String::as_str)
            .collect();
        assert_eq!(result, expected);
    }

    #[test]
    fn filter_bridge_lines_counts_only_valid_entries_towards_the_cap() {
        let mut input: Vec<String> = Vec::new();
        for i in 0..MAX_BRIDGE_LINES {
            input.push(format!("obfs4 192.0.2.1:{}", 443 + i));
            input.push(INVALID_BRIDGE.to_owned());
        }
        assert_eq!(
            filter_bridge_lines(input.iter().map(String::as_str), &NET).count(),
            MAX_BRIDGE_LINES
        );
    }

    #[test]
    fn filter_bridge_lines_handles_empty_result() {
        assert_eq!(filter_bridge_lines([], &NET).count(), 0);
        assert_eq!(filter_bridge_lines([INVALID_BRIDGE], &NET).count(), 0);
    }

    // -- تحميل الـprefs --------------------------------------------

    #[test]
    fn submitted_bridge_lists_are_loaded_verbatim() {
        let input = [VALID_BRIDGE, INVALID_BRIDGE, ANOTHER_VALID_BRIDGE];
        let mut dict = DictValue::new();
        dict.set("provided_bridges", make_list(&input));
        dict.set("requested_bridges", make_list(&input));

        let config = BridgesConfig::from_dict(&dict, &NET).expect("FromDict لا يفشل");
        assert_eq!(config.provided_bridges, input);
        assert_eq!(config.requested_bridges, input);
    }

    #[test]
    fn builtin_bridges_are_filtered() {
        let input = [
            VALID_BRIDGE,
            "obfs4 192.0.2.1:443\r\nSETCONF SocksPort=1234",
            INVALID_BRIDGE,
            ANOTHER_VALID_BRIDGE,
        ];
        let mut builtin = DictValue::new();
        builtin.set("obfs4", make_list(&input));
        let mut dict = DictValue::new();
        dict.set("use_builtin_bridges", Value::Int(BuiltinType::Obfs4 as i32));
        dict.set("builtin_bridges", Value::Dict(builtin));

        let config = BridgesConfig::from_dict(&dict, &NET).expect("FromDict لا يفشل");
        let result: Vec<&str> = config.get_builtin_bridges().iter().collect();
        assert_eq!(result, [VALID_BRIDGE, ANOTHER_VALID_BRIDGE]);
    }

    #[test]
    fn builtin_bridges_fall_back_when_all_entries_invalid() {
        let mut builtin = DictValue::new();
        builtin.set(
            "obfs4",
            make_list(&["obfs4 192.0.2.1:443 \"", "obfs4 192.0.2.1:443\r\nSETEVENTS"]),
        );
        let mut dict = DictValue::new();
        dict.set("use_builtin_bridges", Value::Int(BuiltinType::Obfs4 as i32));
        dict.set("builtin_bridges", Value::Dict(builtin));

        let config = BridgesConfig::from_dict(&dict, &NET).expect("FromDict لا يفشل");
        assert!(!config.builtin_bridges.contains_key(&BuiltinType::Obfs4));
        assert!(!config.get_builtin_bridges().is_empty());
    }

    #[test]
    fn non_string_entries_are_skipped() {
        let list = Value::List(vec![
            Value::String(VALID_BRIDGE.to_owned()),
            Value::Int(42),
            Value::Bool(true),
            Value::List(Vec::new()),
            Value::Dict(DictValue::new()),
            Value::String(ANOTHER_VALID_BRIDGE.to_owned()),
        ]);
        let mut dict = DictValue::new();
        dict.set("provided_bridges", list);

        let config = BridgesConfig::from_dict(&dict, &NET).expect("FromDict لا يفشل");
        assert_eq!(
            config.provided_bridges,
            [VALID_BRIDGE, ANOTHER_VALID_BRIDGE]
        );
    }

    #[test]
    fn all_fields_survive_round_trip() {
        let mut builtin = DictValue::new();
        builtin.set("snowflake", make_list(&[VALID_BRIDGE]));
        let mut dict = DictValue::new();
        dict.set("use_bridges", Value::Int(Usage::Provide as i32));
        dict.set(
            "use_builtin_bridges",
            Value::Int(BuiltinType::Snowflake as i32),
        );
        dict.set("builtin_bridges", Value::Dict(builtin));
        dict.set(
            "provided_bridges",
            make_list(&[VALID_BRIDGE, ANOTHER_VALID_BRIDGE]),
        );
        dict.set("requested_bridges", make_list(&[ANOTHER_VALID_BRIDGE]));

        let config = BridgesConfig::from_dict(&dict, &NET).expect("FromDict لا يفشل");
        let reparsed =
            BridgesConfig::from_dict(&config.to_dict(true), &NET).expect("FromDict لا يفشل");
        assert_eq!(reparsed.use_bridges, Usage::Provide);
        assert_eq!(reparsed.use_builtin, BuiltinType::Snowflake);
        let builtin_result: Vec<&str> = reparsed.get_builtin_bridges().iter().collect();
        assert_eq!(builtin_result, [VALID_BRIDGE]);
        assert_eq!(
            reparsed.provided_bridges,
            [VALID_BRIDGE, ANOTHER_VALID_BRIDGE]
        );
        assert_eq!(reparsed.requested_bridges, [ANOTHER_VALID_BRIDGE]);
    }

    // -- البروكسي المخصص -------------------------------------------

    #[test]
    fn custom_proxy_on_local_network_is_accepted() {
        let cases = [
            ("127.0.0.1", "127.0.0.1:9050"),
            ("10.0.0.1", "10.0.0.1:9050"),
            ("172.16.0.1", "172.16.0.1:9050"),
            ("172.31.255.254", "172.31.255.254:9050"),
            ("192.168.1.2", "192.168.1.2:9050"),
            ("169.254.1.1", "169.254.1.1:9050"),
            ("::1", "[::1]:9050"),
            ("fd00::1", "[fd00::1]:9050"),
            ("::ffff:192.168.1.2", "192.168.1.2:9050"),
            // CGNAT يحسبه تصنيف فضاء العناوين محليًا؛ عناوين
            // Tailscale من هذا النطاق (تعليق الأصل).
            ("100.64.0.1", "100.64.0.1:9050"),
        ];
        for (address, endpoint) in cases {
            let parsed = parse_custom_proxy(address, 9050, &NET)
                .unwrap_or_else(|| panic!("wrongly rejected: {address}"));
            assert_eq!(parsed.to_string(), endpoint, "{address}");
        }
    }

    #[test]
    fn custom_proxy_outside_local_network_is_rejected() {
        let addresses = [
            "8.8.8.8",
            "172.32.0.1",
            "100.128.0.1",
            "192.0.2.1",
            "2001:4860::8888",
            "::ffff:8.8.8.8",
            // محلي لكن لا يُبلَغ إلا بمعرّف منطقة.
            "fe80::1",
        ];
        for address in addresses {
            assert!(
                parse_custom_proxy(address, 9050, &NET).is_none(),
                "wrongly accepted: {address}"
            );
        }
    }

    #[test]
    fn custom_proxy_must_be_an_ip_address() {
        let addresses = [
            "",
            "localhost",
            "router.local",
            "[::1]",
            "192.168.1.2:9050",
            "user@192.168.1.2",
            "socks5://192.168.1.2",
            " 192.168.1.2",
        ];
        for address in addresses {
            assert!(
                parse_custom_proxy(address, 9050, &NET).is_none(),
                "wrongly accepted: {address:?}"
            );
        }
    }

    #[test]
    fn custom_proxy_port_zero_is_rejected() {
        assert!(parse_custom_proxy("192.168.1.2", 0, &NET).is_none());
    }

    #[test]
    fn reads_stored_proxy() {
        let endpoint = get_custom_proxy("192.168.1.2", 9050, &NET).expect("مخزن صالح");
        assert_eq!(endpoint.to_string(), "192.168.1.2:9050");
        assert_eq!(get_custom_proxy_port(9050), 9050);
    }

    #[test]
    fn no_proxy_without_address() {
        // افتراضي العنوان فارغ وافتراضي المنفذ 0 عند التسجيل؛
        // هنا منفذ مضبوط بلا عنوان كما في اختبار الأصل.
        assert!(get_custom_proxy("", 9050, &NET).is_none());
    }

    #[test]
    fn out_of_range_port_is_no_proxy() {
        for port in [-1, 65536] {
            assert_eq!(get_custom_proxy_port(port), 0, "{port}");
            assert!(get_custom_proxy("192.168.1.2", port, &NET).is_none());
        }
    }

    // -- حالات مستمدة من فروع الأصل لا من اختباره ------------------
    // (موسومة صراحة: ليست من unittest الأصلي، بل تثبيت لفروع
    // قرأتها في tor_utils.cc نفسه حتى لا تنحرف الترجمة.)

    #[test]
    fn derived_from_dict_defaults_and_out_of_range_enums() {
        // قاموس فارغ: الغياب يعطي 0 للاستعمال و1 للمدمج.
        let config = BridgesConfig::from_dict(&DictValue::new(), &NET).expect("لا يفشل");
        assert_eq!(config.use_bridges, Usage::NotUsed);
        assert_eq!(config.use_builtin, BuiltinType::Obfs4);
        // نوع خاطئ كالغياب (FindInt يعيد لا شيء).
        let mut wrong_type = DictValue::new();
        wrong_type.set("use_bridges", Value::String("3".to_owned()));
        wrong_type.set("use_builtin_bridges", Value::Bool(true));
        let config = BridgesConfig::from_dict(&wrong_type, &NET).expect("لا يفشل");
        assert_eq!(config.use_bridges, Usage::NotUsed);
        assert_eq!(config.use_builtin, BuiltinType::Obfs4);
        // قيمة حاضرة خارج النطاق ترجع للحد الأدنى، فالمدمج
        // يصبح Snowflake لا افتراضي الغياب Obfs4.
        let mut out_of_range = DictValue::new();
        out_of_range.set("use_bridges", Value::Int(99));
        out_of_range.set("use_builtin_bridges", Value::Int(-1));
        let config = BridgesConfig::from_dict(&out_of_range, &NET).expect("لا يفشل");
        assert_eq!(config.use_bridges, Usage::NotUsed);
        assert_eq!(config.use_builtin, BuiltinType::Snowflake);
    }

    #[test]
    fn derived_from_value_and_to_dict_without_builtin() {
        assert!(BridgesConfig::from_value(None, &NET).is_none());
        assert!(BridgesConfig::from_value(Some(&Value::Int(1)), &NET).is_none());
        let config = BridgesConfig {
            use_bridges: Usage::BuiltIn,
            ..BridgesConfig::default()
        };
        let dict = config.to_dict(false);
        assert!(dict.find_dict("builtin_bridges").is_none());
        assert_eq!(dict.find_int("use_bridges"), Some(1));
        assert_eq!(dict.find_int("use_builtin_bridges"), Some(1));
        // تخزين DictValue مرتب بالمفتاح لا بترتيب Set الأصل
        // (مراجعة مستقلة): provided < requested < use_bridges
        // < use_builtin_bridges أبجديًا.
        let keys: Vec<&str> = dict.entries().iter().map(|(k, _)| k.as_str()).collect();
        assert_eq!(
            keys,
            [
                "provided_bridges",
                "requested_bridges",
                "use_bridges",
                "use_builtin_bridges"
            ]
        );
        assert!(matches!(config.to_value(true), Value::Dict(_)));
    }

    #[test]
    fn derived_update_builtin_keeps_stored_when_payload_all_invalid() {
        let mut config = BridgesConfig::default();
        let mut good = DictValue::new();
        good.set("obfs4", make_list(&[VALID_BRIDGE]));
        config.update_builtin_bridges(&good, &NET);
        let mut bad = DictValue::new();
        bad.set("obfs4", make_list(&[INVALID_BRIDGE]));
        config.update_builtin_bridges(&bad, &NET);
        // الأصل لا يُسند إلا قائمة غير فارغة، فالمخزنة تبقى.
        let result: Vec<&str> = config.get_builtin_bridges().iter().collect();
        assert_eq!(result, [VALID_BRIDGE]);
    }

    #[test]
    fn derived_migrate_last_used_profile_decision() {
        assert_eq!(
            migrate_last_used_profile_decision("Tor Profile", "Initial"),
            Some("Initial")
        );
        assert_eq!(migrate_last_used_profile_decision("", "Initial"), None);
        assert_eq!(
            migrate_last_used_profile_decision("Default", "Initial"),
            None
        );
    }

    #[test]
    fn derived_enum_values_are_literal() {
        assert_eq!(Usage::NotUsed as i32, 0);
        assert_eq!(Usage::BuiltIn as i32, 1);
        assert_eq!(Usage::Request as i32, 2);
        assert_eq!(Usage::Provide as i32, 3);
        assert_eq!(BuiltinType::Snowflake as i32, 0);
        assert_eq!(BuiltinType::Obfs4 as i32, 1);
        assert_eq!(BuiltinType::MeekAzure as i32, 2);
        assert_eq!(MAX_BRIDGE_LINE_LENGTH, 1024);
        assert_eq!(MAX_BRIDGE_LINES, 64);
    }

    #[test]
    fn derived_dict_value_storage_is_sorted_by_key() {
        // مراجعة مستقلة: base::DictValue خريطة مرتبة بالمفتاح؛
        // Set بترتيب عكسي لا يغيّر ترتيب التخزين، والاستبدال
        // يبقى في موضعه المرتب.
        let mut dict = DictValue::new();
        dict.set("use_bridges", Value::Int(1));
        dict.set("builtin_bridges", Value::Int(2));
        dict.set("requested_bridges", Value::Int(3));
        dict.set("use_bridges", Value::Int(9));
        let keys: Vec<&str> = dict.entries().iter().map(|(k, _)| k.as_str()).collect();
        assert_eq!(
            keys,
            ["builtin_bridges", "requested_bridges", "use_bridges"]
        );
        assert_eq!(dict.find_int("use_bridges"), Some(9));
    }

    #[test]
    fn derived_ip_address_space_names_match_snapshot() {
        // مراجعة مستقلة: أسماء اللقطة kLoopback/kLocal/kPublic؛
        // الحلقة ليست Local والخاصة ليست Private مخترعة.
        assert_eq!(
            NET.ip_address_space(&"127.0.0.1".parse().unwrap()),
            IpAddressSpace::Loopback
        );
        assert_eq!(
            NET.ip_address_space(&"192.168.1.2".parse().unwrap()),
            IpAddressSpace::Local
        );
        assert_eq!(
            NET.ip_address_space(&"::1".parse().unwrap()),
            IpAddressSpace::Loopback
        );
        assert_eq!(
            NET.ip_address_space(&"fd00::1".parse().unwrap()),
            IpAddressSpace::Local
        );
        assert_eq!(
            NET.ip_address_space(&"8.8.8.8".parse().unwrap()),
            IpAddressSpace::Public
        );
    }
    #[test]
    fn derived_filter_bridge_lines_owned_matches_original_signature() {
        // بند 18: القدرة الأصلية (فحص فوري وناتج مملوك) قائمة
        // بذاتها، لا يغني عنها المكرِّر الكسول.
        let input = vec![
            VALID_BRIDGE.to_owned(),
            INVALID_BRIDGE.to_owned(),
            ANOTHER_VALID_BRIDGE.to_owned(),
        ];
        assert_eq!(
            filter_bridge_lines_owned(&input, &NET),
            vec![VALID_BRIDGE.to_owned(), ANOTHER_VALID_BRIDGE.to_owned()]
        );
    }
}
