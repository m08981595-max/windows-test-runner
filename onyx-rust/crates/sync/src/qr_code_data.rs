// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at http://mozilla.org/MPL/2.0/.
//
// ترجمة إلى Rust من brave-core (MPL 2.0)، commit
// `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1):
// - `components/brave_sync/qr_code_data.h`
// - `components/brave_sync/qr_code_data.cc`
// الاختبارات تعكس `components/brave_sync/qr_code_data_unittest.cc`.
//
// فروق مفروضة بالتمثيل (موثقة لا مخفية):
// - `base::Time` من طبقة Chromium؛ هنا الوقت `i64` بالمللي ثانية منذ
//   Unix epoch، وهو نفس ما تقرأه/تكتبه الوحدة أصلًا عبر
//   `InMillisecondsSinceUnixEpoch`/`FromMillisecondsSinceUnixEpoch`.
// - `std::unique_ptr<QrCodeData>`/`nullptr` يقابلهما `Option<QrCodeData>`
//   بالقيمة (لا تخصيص heap للكائن نفسه).
// - محلل JSON الأصلي `base::JSONReader::ReadDict` بخيار
//   `JSON_PARSE_CHROMIUM_EXTENSIONS` (يسمح بالتعليقات، ولا يسمح بفواصل
//   زائدة لأن `JSON_ALLOW_TRAILING_COMMAS` علم منفصل لم يُمرَّر هنا).
//   المحلل أدناه يعيد إنتاج هذا السلوك للبنية المطلوبة: كائن علوي فقط،
//   مفاتيح زائدة تُتجاهل بعد التحقق من سلامتها، تكرار المفتاح: الأخير
//   يكسب، و`FindString` يرجع غائبًا إن لم تكن القيمة نصًا.
//   افتراضات غير مثبتة من اللقطة (سورس محلل Chromium غير موجود فيها،
//   عيب-09 في docs/LITERAL-AUDIT-AR.md): حد العمق 200، قبول أرقام
//   القيم المتخطاة بفيض double مثل `1e999`، حرف الاستبدال للبدائل
//   الوحيدة `\uD800`، وأن امتدادات Chromium هي التعليقات فقط.
//   كذلك `StringToInt`/`StringToInt64` يُقابلان `str::parse` الذي
//   يقبل إشارة `+` بادئة؛ قبول الأصل لها غير مثبت من اللقطة.
// - تسجيل `VLOG(1)` الأصلي (فشل كتابة JSON، JSON غير صالح، مفاتيح
//   غائبة، أرقام مشوّهة) لا مقابل له بعد (عيب-07)؛ ولاحظ أن سطر
//   الأصل عند JSON غير صالح يفك `*value` على `optional` فارغ داخل
//   `VLOG` نفسه، وهو سلوك غير معرّف لا يُعاد إنتاجه.

use std::time::{SystemTime, UNIX_EPOCH};

/// مقابل `QrCodeData::kCurrentQrCodeDataVersion`.
pub const CURRENT_QR_CODE_DATA_VERSION: i32 = 2;
/// مقابل `QrCodeData::kMinutesFromNowForValidCode`.
pub const MINUTES_FROM_NOW_FOR_VALID_CODE: i64 = 30;

const MILLIS_PER_MINUTE: i64 = 60_000;
/// `base::Time()` الفارغ (1601-01-01 UTC) بالمللي ثانية منذ Unix epoch.
const NULL_TIME_UNIX_MS: i64 = -11_644_473_600_000;

/// مقابل `brave_sync::QrCodeData`.
///
/// مثال JSON كما في الأصل:
/// `{"version":"2","sync_code_hex":"<hex>","not_after":"1637080050"}`
/// — لاحظ أن كل القيم نصوص، حتى الرقمية منها.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QrCodeData {
    pub version: i32,
    pub sync_code_hex: String,
    /// مقابل `not_after` (`base::Time`) بالمللي ثانية منذ Unix epoch.
    pub not_after_unix_ms: i64,
}

impl QrCodeData {
    /// مقابل المنشئ الخاص الافتراضي: الإصدار الحالي، وكود فارغ،
    /// و`base::Time()` فارغ (null). الوقت الفارغ في Chromium هو
    /// 1601-01-01، أي `-11644473600000` مللي ثانية منذ Unix epoch
    /// — لا صفر. غير مرئي خارجيًا لأن `from_json` يكتب فوق الحقول
    /// الثلاثة قبل الرجوع، لكن القيمة هي المقابل الحرفي.
    fn new() -> Self {
        Self {
            version: CURRENT_QR_CODE_DATA_VERSION,
            sync_code_hex: String::new(),
            not_after_unix_ms: NULL_TIME_UNIX_MS,
        }
    }

    /// مقابل `QrCodeData::FromEpochSeconds`.
    ///
    /// الأصل يضرب في 1000 داخل `int64_t` (تجاوزها سلوك غير معرّف في
    /// C++)؛ هنا الضرب مشبَع (`saturating_mul`) فلا انهيار ولا التفاف.
    pub fn from_epoch_seconds(seconds_since_epoch: i64) -> i64 {
        seconds_since_epoch.saturating_mul(1000)
    }

    /// مقابل `QrCodeData::ToEpochSeconds`: قسمة صحيحة تقتطع نحو الصفر
    /// كما في C++ تمامًا.
    pub fn to_epoch_seconds(unix_ms: i64) -> i64 {
        unix_ms / 1000
    }

    /// مقابل `QrCodeData::CreateWithActualDate`: الإصدار الحالي
    /// و`not_after` بعد 30 دقيقة من الآن.
    pub fn create_with_actual_date(sync_code_hex: &str) -> Self {
        Self::create_at(sync_code_hex, now_unix_us())
    }

    /// نفس `create_with_actual_date` لكن بـ«الآن» مُمرَّرة بالميكروثانية
    /// (دقة `base::Time::Now()` في الأصل). هذا مقابل صريح لآلية
    /// `ScopedTimeClockOverrides` التي تستعملها اختبارات الأصل للتحكم
    /// في الساعة، لا تغيير في السلوك. التخزين بالمللي ثانية يقتطع
    /// نحو الصفر كما `InMillisecondsSinceUnixEpoch`؛ والكتابة في JSON
    /// بالثواني أصلًا فلا يظهر الفرق في الناتج.
    pub(crate) fn create_at(sync_code_hex: &str, now_unix_us: i64) -> Self {
        let not_after_us =
            now_unix_us.saturating_add(MINUTES_FROM_NOW_FOR_VALID_CODE * MILLIS_PER_MINUTE * 1000);
        Self {
            version: CURRENT_QR_CODE_DATA_VERSION,
            sync_code_hex: sync_code_hex.to_owned(),
            not_after_unix_ms: not_after_us / 1000,
        }
    }

    /// مقابل `QrCodeData::ToJson` بايتًا ببايت.
    ///
    /// الأصل يبني `base::DictValue` في `ToValue` بترتيب إدخال
    /// version ثم sync_code_hex ثم not_after، لكن `DictValue` خريطة
    /// مسطحة مرتبة بالمفتاح، و`JSONWriter::Write` بلا خيارات يكتب
    /// مضغوطًا بترتيب الخريطة؛ فالناتج الفعلي مرتب أبجديًا:
    /// `not_after` ثم `sync_code_hex` ثم `version` (عيب-08؛ وداخل
    /// الشجرة نفسها تعليق في
    /// `components/brave_vpn/browser/v2/api/brave_vpn_api_client_unittest.cc`
    /// يصف ناتج `ToValue` بأنه «Canonical JSON (compact, keys
    /// sorted)»). هنا كتابة مباشرة في `String` واحدة بسعة محسوبة
    /// مسبقًا بنفس الترتيب والضغط، وكل القيم نصوص. فرع فشل الكاتب
    /// في الأصل (سلسلة فارغة + `VLOG`) لا يُبلَغ هنا: فشله لمدخل
    /// غير صالح UTF-8، و`String` صالحة حتمًا.
    pub fn to_json(&self) -> String {
        let version = self.version.to_string();
        let not_after = Self::to_epoch_seconds(self.not_after_unix_ms).to_string();
        // هيكل ثابت: {"not_after":"","sync_code_hex":"","version":""}
        let mut out =
            String::with_capacity(48 + version.len() + self.sync_code_hex.len() + not_after.len());
        out.push_str("{\"not_after\":\"");
        out.push_str(&not_after);
        out.push_str("\",\"sync_code_hex\":\"");
        push_json_escaped(&mut out, &self.sync_code_hex);
        out.push_str("\",\"version\":\"");
        out.push_str(&version);
        out.push_str("\"}");
        out
    }

    /// مقابل `QrCodeData::FromJson`: `None` عند أي خلل (JSON غير صالح،
    /// أو مفتاح غائب/غير نصي، أو رقم بصيغة خاطئة/متجاوز للنطاق)،
    /// بنفس ترتيب فحوص الأصل: version ثم sync_code_hex ثم not_after.
    ///
    /// تسجيل `VLOG(1)` الأصلي لم يُترجم (لا طبقة logging بعد)؛ السلوك
    /// المرئي للمستدعي مطابق.
    pub fn from_json(json_string: &str) -> Option<Self> {
        let fields = json_dict::parse_top_level_dict(json_string)?;

        let version_value = fields.version?;
        // مقابل base::StringToInt: إشارة اختيارية وأرقام فقط، بلا
        // مسافات ولا بقايا، وتجاوز i32 يفشل.
        let version: i32 = version_value.parse().ok()?;

        let sync_code_hex = fields.sync_code_hex?.into_owned();

        let not_after_string = fields.not_after?;
        let not_after_int: i64 = not_after_string.parse().ok()?;

        let mut qr_data = Self::new();
        qr_data.version = version;
        qr_data.sync_code_hex = sync_code_hex;
        qr_data.not_after_unix_ms = Self::from_epoch_seconds(not_after_int);
        Some(qr_data)
    }
}

/// «الآن» بالميكروثانية منذ Unix epoch، بدقة `base::Time::Now()`؛
/// ما قبل الـepoch يعطي قيمة سالبة بدل الانهيار.
pub(crate) fn now_unix_us() -> i64 {
    match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(d) => i64::try_from(d.as_micros()).unwrap_or(i64::MAX),
        Err(e) => -i64::try_from(e.duration().as_micros()).unwrap_or(i64::MAX),
    }
}

/// «الآن» بالمللي ثانية (لاختبارات الحدود).
#[cfg(test)]
pub(crate) fn now_unix_ms() -> i64 {
    now_unix_us() / 1000
}

/// هروب JSON لنص داخل علامتي اقتباس، كما يكتب `base::JSONWriter`:
/// الاقتباس والشرطة الخلفية وحروف التحكم فقط؛ بقية Unicode كما هي.
fn push_json_escaped(out: &mut String, s: &str) {
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{08}' => out.push_str("\\b"),
            '\u{0c}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                out.push_str(&format!("\\u{:04x}", c as u32));
            }
            c => out.push(c),
        }
    }
}

/// محلل JSON مصغّر يعيد إنتاج ما تحتاجه الوحدة من
/// `base::JSONReader::ReadDict(..., JSON_PARSE_CHROMIUM_EXTENSIONS)`:
/// كائن علوي واحد، تعليقات `//` و`/* */` مسموحة حيث تُسمح المسافات،
/// فواصل زائدة مرفوضة، وقيم المفاتيح الثلاثة المعروفة تُستخرج إن كانت
/// نصوصًا (مقابل `FindString`)، وبقية القيم تُتخطى بعد التحقق من
/// سلامتها البنيوية. صفر تخصيص ما لم يحتوِ النص على هروب `\`.
mod json_dict {
    use std::borrow::Cow;

    /// حد عمق دفاعي للتداخل، على غرار حد مكدس محلل Chromium.
    const MAX_DEPTH: usize = 200;

    pub struct Fields<'a> {
        pub version: Option<Cow<'a, str>>,
        pub sync_code_hex: Option<Cow<'a, str>>,
        pub not_after: Option<Cow<'a, str>>,
    }

    /// حالة مفتاح معروف: غائب، أو حاضر بقيمة غير نصية (`FindString`
    /// يرجع nullptr)، أو حاضر بنص. التكرار: الأخير يكسب كما في
    /// `base::DictValue`.
    enum Slot<'a> {
        Absent,
        NonString,
        Str(Cow<'a, str>),
    }

    impl<'a> Slot<'a> {
        fn into_option(self) -> Option<Cow<'a, str>> {
            match self {
                Slot::Str(s) => Some(s),
                Slot::Absent | Slot::NonString => None,
            }
        }
    }

    struct Parser<'a> {
        bytes: &'a [u8],
        pos: usize,
    }

    pub fn parse_top_level_dict<'a>(input: &'a str) -> Option<Fields<'a>> {
        let mut p = Parser {
            bytes: input.as_bytes(),
            pos: 0,
        };
        let mut version = Slot::Absent;
        let mut sync_code_hex = Slot::Absent;
        let mut not_after = Slot::Absent;

        p.skip_ws_and_comments()?;
        p.expect(b'{')?;
        p.skip_ws_and_comments()?;
        if !p.consume(b'}') {
            loop {
                p.skip_ws_and_comments()?;
                let key = p.parse_string()?;
                p.skip_ws_and_comments()?;
                p.expect(b':')?;
                p.skip_ws_and_comments()?;
                let slot = match key.as_ref() {
                    "version" => Some(&mut version),
                    "sync_code_hex" => Some(&mut sync_code_hex),
                    "not_after" => Some(&mut not_after),
                    _ => None,
                };
                match slot {
                    Some(slot) if p.peek() == Some(b'"') => {
                        *slot = Slot::Str(p.parse_string()?);
                    }
                    Some(slot) => {
                        p.skip_value(0)?;
                        *slot = Slot::NonString;
                    }
                    None => p.skip_value(0)?,
                }
                p.skip_ws_and_comments()?;
                if p.consume(b'}') {
                    break;
                }
                p.expect(b',')?;
                // لا فواصل زائدة: بعد الفاصلة لا بد من مفتاح، وحلقة
                // parse_string التالية ترفض `}`.
            }
        }
        p.skip_ws_and_comments()?;
        if p.pos != p.bytes.len() {
            return None; // بقايا بعد الكائن العلوي
        }
        Some(Fields {
            version: version.into_option(),
            sync_code_hex: sync_code_hex.into_option(),
            not_after: not_after.into_option(),
        })
    }

    impl<'a> Parser<'a> {
        fn peek(&self) -> Option<u8> {
            self.bytes.get(self.pos).copied()
        }

        fn consume(&mut self, b: u8) -> bool {
            if self.peek() == Some(b) {
                self.pos += 1;
                true
            } else {
                false
            }
        }

        fn expect(&mut self, b: u8) -> Option<()> {
            if self.consume(b) {
                Some(())
            } else {
                None
            }
        }

        /// مسافات JSON الأربع + تعليقات Chromium extensions.
        fn skip_ws_and_comments(&mut self) -> Option<()> {
            loop {
                match self.peek() {
                    Some(b' ' | b'\t' | b'\n' | b'\r') => self.pos += 1,
                    Some(b'/') => match self.bytes.get(self.pos + 1) {
                        Some(b'/') => {
                            while let Some(c) = self.peek() {
                                if c == b'\n' {
                                    break;
                                }
                                self.pos += 1;
                            }
                        }
                        Some(b'*') => {
                            self.pos += 2;
                            loop {
                                match self.peek() {
                                    None => return None, // تعليق غير مغلق
                                    Some(b'*') if self.bytes.get(self.pos + 1) == Some(&b'/') => {
                                        self.pos += 2;
                                        break;
                                    }
                                    Some(_) => self.pos += 1,
                                }
                            }
                        }
                        _ => return None,
                    },
                    _ => return Some(()),
                }
            }
        }

        /// نص JSON: بلا تخصيص إن خلا من الهروب، وإلا يُبنى مملوكًا.
        /// حروف تحكم غير مهروبة (< 0x20) مرفوضة كما في RFC.
        fn parse_string(&mut self) -> Option<Cow<'a, str>> {
            self.expect(b'"')?;
            let start = self.pos;
            let mut i = self.pos;
            loop {
                match *self.bytes.get(i)? {
                    b'"' => {
                        let raw = &self.bytes[start..i];
                        self.pos = i + 1;
                        // المدخل &str صالح UTF-8، والحدود عند علامتي
                        // اقتباس ASCII فالشريحة صالحة حتمًا.
                        return std::str::from_utf8(raw).ok().map(Cow::Borrowed);
                    }
                    b'\\' => return self.parse_string_escaped(start),
                    0x00..=0x1f => return None,
                    _ => i += 1,
                }
            }
        }

        fn parse_string_escaped(&mut self, start: usize) -> Option<Cow<'a, str>> {
            let mut out = String::new();
            let mut chunk_start = start;
            let mut i = start;
            loop {
                match *self.bytes.get(i)? {
                    b'"' => {
                        out.push_str(std::str::from_utf8(&self.bytes[chunk_start..i]).ok()?);
                        self.pos = i + 1;
                        return Some(Cow::Owned(out));
                    }
                    b'\\' => {
                        out.push_str(std::str::from_utf8(&self.bytes[chunk_start..i]).ok()?);
                        i += 1;
                        let esc = *self.bytes.get(i)?;
                        i += 1;
                        match esc {
                            b'"' => out.push('"'),
                            b'\\' => out.push('\\'),
                            b'/' => out.push('/'),
                            b'b' => out.push('\u{08}'),
                            b'f' => out.push('\u{0c}'),
                            b'n' => out.push('\n'),
                            b'r' => out.push('\r'),
                            b't' => out.push('\t'),
                            b'u' => {
                                let cp = self.parse_hex4(i)?;
                                i += 4;
                                if (0xd800..0xdc00).contains(&cp) {
                                    // زوج بديل: لا بد أن يتبعه \uDC00..\uDFFF
                                    if self.bytes.get(i) == Some(&b'\\')
                                        && self.bytes.get(i + 1) == Some(&b'u')
                                    {
                                        let lo = self.parse_hex4(i + 2)?;
                                        if (0xdc00..0xe000).contains(&lo) {
                                            i += 6;
                                            let c = 0x10000
                                                + (((cp - 0xd800) as u32) << 10)
                                                + (lo - 0xdc00) as u32;
                                            out.push(char::from_u32(c)?);
                                        } else {
                                            out.push('\u{fffd}');
                                        }
                                    } else {
                                        // بديل وحيد: حرف استبدال، كما يفعل
                                        // محلل Chromium بدل الرفض.
                                        out.push('\u{fffd}');
                                    }
                                } else if (0xdc00..0xe000).contains(&cp) {
                                    out.push('\u{fffd}');
                                } else {
                                    out.push(char::from_u32(cp as u32)?);
                                }
                            }
                            _ => return None,
                        }
                        chunk_start = i;
                    }
                    0x00..=0x1f => return None,
                    _ => i += 1,
                }
            }
        }

        fn parse_hex4(&self, at: usize) -> Option<u16> {
            let mut value: u16 = 0;
            for k in 0..4 {
                let digit = (*self.bytes.get(at + k)? as char).to_digit(16)?;
                value = (value << 4) | digit as u16;
            }
            Some(value)
        }

        /// تخطي أي قيمة JSON بعد التحقق من سلامتها البنيوية (مفاتيح
        /// زائدة وقيم غير نصية للمفاتيح المعروفة).
        fn skip_value(&mut self, depth: usize) -> Option<()> {
            if depth > MAX_DEPTH {
                return None;
            }
            match self.peek()? {
                b'"' => {
                    self.parse_string()?;
                }
                b'{' => {
                    self.pos += 1;
                    self.skip_ws_and_comments()?;
                    if !self.consume(b'}') {
                        loop {
                            self.skip_ws_and_comments()?;
                            self.parse_string()?;
                            self.skip_ws_and_comments()?;
                            self.expect(b':')?;
                            self.skip_ws_and_comments()?;
                            self.skip_value(depth + 1)?;
                            self.skip_ws_and_comments()?;
                            if self.consume(b'}') {
                                break;
                            }
                            self.expect(b',')?;
                        }
                    }
                }
                b'[' => {
                    self.pos += 1;
                    self.skip_ws_and_comments()?;
                    if !self.consume(b']') {
                        loop {
                            self.skip_ws_and_comments()?;
                            self.skip_value(depth + 1)?;
                            self.skip_ws_and_comments()?;
                            if self.consume(b']') {
                                break;
                            }
                            self.expect(b',')?;
                        }
                    }
                }
                b't' => self.expect_literal(b"true")?,
                b'f' => self.expect_literal(b"false")?,
                b'n' => self.expect_literal(b"null")?,
                b'-' | b'0'..=b'9' => self.skip_number()?,
                _ => return None,
            }
            Some(())
        }

        fn expect_literal(&mut self, literal: &[u8]) -> Option<()> {
            if self.bytes[self.pos..].starts_with(literal) {
                self.pos += literal.len();
                Some(())
            } else {
                None
            }
        }

        /// رقم بصيغة JSON RFC: -?(0|[1-9]\d*)(\.\d+)?([eE][+-]?\d+)?
        fn skip_number(&mut self) -> Option<()> {
            self.consume(b'-');
            match self.peek()? {
                b'0' => self.pos += 1,
                b'1'..=b'9' => {
                    while matches!(self.peek(), Some(b'0'..=b'9')) {
                        self.pos += 1;
                    }
                }
                _ => return None,
            }
            if self.consume(b'.') {
                if !matches!(self.peek(), Some(b'0'..=b'9')) {
                    return None;
                }
                while matches!(self.peek(), Some(b'0'..=b'9')) {
                    self.pos += 1;
                }
            }
            if matches!(self.peek(), Some(b'e' | b'E')) {
                self.pos += 1;
                if matches!(self.peek(), Some(b'+' | b'-')) {
                    self.pos += 1;
                }
                if !matches!(self.peek(), Some(b'0'..=b'9')) {
                    return None;
                }
                while matches!(self.peek(), Some(b'0'..=b'9')) {
                    self.pos += 1;
                }
            }
            Some(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // يعكس TEST(QrCodeData, SerializationVersionAsString) حرفيًا.
    #[test]
    fn serialization_version_as_string() {
        let json_string = "\n{\n  \"version\": \"2\",\n  \"sync_code_hex\" : \"current hex code\",\n  \"not_after\": \"1637080050\"\n}\n";
        let qr_code_data1 = QrCodeData::from_json(json_string).expect("valid json");
        assert_eq!(qr_code_data1.version, 2);
    }

    // يعكس TEST(QrCodeData, Serialization): الحقول، وتفكيك الوقت
    // (1637080050 = الثلاثاء 16 نوفمبر 2021 16:27:30 UTC كما في تعليق
    // الأصل؛ هنا يُثبَّت بالثواني والمللي ثانية لأن تفكيك التقويم ليس
    // جزءًا من هذه الوحدة)، والذهاب والإياب، و"not a json" ترجع غائبًا.
    #[test]
    fn serialization() {
        let json_string1 = "\n{\n  \"version\": \"2\",\n  \"sync_code_hex\" : \"current hex code\",\n  \"not_after\": \"1637080050\"\n}\n";
        let qr_code_data1 = QrCodeData::from_json(json_string1).expect("valid json");
        assert_eq!(qr_code_data1.version, 2);
        assert_eq!(qr_code_data1.sync_code_hex, "current hex code");
        assert_eq!(qr_code_data1.not_after_unix_ms, 1_637_080_050_000);
        assert_eq!(
            QrCodeData::to_epoch_seconds(qr_code_data1.not_after_unix_ms),
            1_637_080_050
        );

        let json_string = qr_code_data1.to_json();
        assert!(!json_string.is_empty());

        let qr_code_data2 = QrCodeData::from_json(&json_string).expect("roundtrip");
        assert_eq!(qr_code_data1.version, 2);
        assert_eq!(qr_code_data1.sync_code_hex, qr_code_data2.sync_code_hex);
        assert_eq!(
            qr_code_data1.not_after_unix_ms,
            qr_code_data2.not_after_unix_ms
        );

        assert_eq!(QrCodeData::from_json("not a json"), None);
    }

    // يعكس TEST(QrCodeData, CreateWithActualDate): not_after بين الآن
    // والآن + 30 دقيقة. الأصل يقارن بساعة حقيقية متحركة؛ هنا تُحصر
    // لحظة الإنشاء بين قراءتين فتثبت الحدود بدقة أشد.
    #[test]
    fn create_with_actual_date() {
        let before = now_unix_ms();
        let qr_code_data1 = QrCodeData::create_with_actual_date("sync_code_hex");
        let after = now_unix_ms();
        assert_eq!(qr_code_data1.version, CURRENT_QR_CODE_DATA_VERSION);
        assert_eq!(qr_code_data1.sync_code_hex, "sync_code_hex");
        let created_at =
            qr_code_data1.not_after_unix_ms - MINUTES_FROM_NOW_FOR_VALID_CODE * MILLIS_PER_MINUTE;
        assert!(created_at >= before);
        assert!(created_at <= after);
        assert!(qr_code_data1.not_after_unix_ms >= before);
        assert!(
            qr_code_data1.not_after_unix_ms
                <= after + MINUTES_FROM_NOW_FOR_VALID_CODE * MILLIS_PER_MINUTE
        );
    }

    // حالات حدية إضافية على سلوك الأصل نفسه (لا اختبارات أصلية لها).
    #[test]
    fn from_json_rejects_like_original() {
        // مفتاح غائب من الثلاثة
        assert_eq!(
            QrCodeData::from_json(r#"{"sync_code_hex":"x","not_after":"1"}"#),
            None
        );
        assert_eq!(
            QrCodeData::from_json(r#"{"version":"2","not_after":"1"}"#),
            None
        );
        assert_eq!(
            QrCodeData::from_json(r#"{"version":"2","sync_code_hex":"x"}"#),
            None
        );
        // قيم غير نصية: FindString يرجع غائبًا حتى لو الرقم صحيح
        assert_eq!(
            QrCodeData::from_json(r#"{"version":2,"sync_code_hex":"x","not_after":"1"}"#),
            None
        );
        assert_eq!(
            QrCodeData::from_json(r#"{"version":"2","sync_code_hex":null,"not_after":"1"}"#),
            None
        );
        // أرقام بصيغة خاطئة أو متجاوزة للنطاق
        assert_eq!(
            QrCodeData::from_json(r#"{"version":"2x","sync_code_hex":"x","not_after":"1"}"#),
            None
        );
        assert_eq!(
            QrCodeData::from_json(r#"{"version":" 2","sync_code_hex":"x","not_after":"1"}"#),
            None
        );
        assert_eq!(
            QrCodeData::from_json(
                r#"{"version":"2147483648","sync_code_hex":"x","not_after":"1"}"#
            ),
            None
        );
        assert_eq!(
            QrCodeData::from_json(
                r#"{"version":"2","sync_code_hex":"x","not_after":"99999999999999999999"}"#
            ),
            None
        );
        assert_eq!(
            QrCodeData::from_json(r#"{"version":"","sync_code_hex":"x","not_after":"1"}"#),
            None
        );
        // ليس كائنًا علويًا، أو بقايا بعده، أو فاصلة زائدة (علمها لم
        // يُمرَّر في الأصل)، أو بنية مكسورة
        assert_eq!(QrCodeData::from_json(r#""just a string""#), None);
        assert_eq!(QrCodeData::from_json("[1,2,3]"), None);
        assert_eq!(QrCodeData::from_json(""), None);
        assert_eq!(
            QrCodeData::from_json(
                r#"{"version":"2","sync_code_hex":"x","not_after":"1"} trailing"#
            ),
            None
        );
        assert_eq!(
            QrCodeData::from_json(r#"{"version":"2","sync_code_hex":"x","not_after":"1",}"#),
            None
        );
        assert_eq!(
            QrCodeData::from_json(r#"{"version":"2","sync_code_hex":"x""#),
            None
        );
    }

    #[test]
    fn from_json_accepts_like_original() {
        // مفاتيح زائدة بأنواع مختلفة تُتجاهل
        let d = QrCodeData::from_json(
            r#"{"version":"2","sync_code_hex":"x","not_after":"-5","extra":[1,{"a":true},null,-1.5e3]}"#,
        )
        .expect("extra keys ignored");
        assert_eq!(d.not_after_unix_ms, -5000);
        // تكرار المفتاح: الأخير يكسب
        let d = QrCodeData::from_json(
            r#"{"version":"1","version":"2","sync_code_hex":"x","not_after":"1"}"#,
        )
        .expect("duplicate key");
        assert_eq!(d.version, 2);
        // تعليقات Chromium extensions
        let d = QrCodeData::from_json(
            "{\n// comment\n\"version\":\"2\",/* block */\"sync_code_hex\":\"x\",\"not_after\":\"1\"}",
        )
        .expect("comments allowed");
        assert_eq!(d.version, 2);
        // هروب في النصوص، بما فيه \u وزوج بديل
        let d = QrCodeData::from_json(
            r#"{"version":"2","sync_code_hex":"A\u00e9\ud83d\ude00","not_after":"1"}"#,
        )
        .expect("escapes");
        assert_eq!(d.sync_code_hex, "A\u{e9}\u{1f600}");
        // إصدار سالب يُقرأ كما هو (الرفض قرار المدقق لا القارئ)
        let d = QrCodeData::from_json(r#"{"version":"-1","sync_code_hex":"x","not_after":"1"}"#)
            .expect("negative version parses");
        assert_eq!(d.version, -1);
    }

    #[test]
    fn epoch_conversions_match_original() {
        assert_eq!(QrCodeData::from_epoch_seconds(0), 0);
        assert_eq!(QrCodeData::from_epoch_seconds(-1), -1000);
        assert_eq!(QrCodeData::to_epoch_seconds(1999), 1);
        // الاقتطاع نحو الصفر لا نحو الأسفل، كما في قسمة C++
        assert_eq!(QrCodeData::to_epoch_seconds(-1999), -1);
        assert_eq!(QrCodeData::to_epoch_seconds(-1000), -1);
        // تجاوز الضرب: إشباع بدل سلوك C++ غير المعرّف
        assert_eq!(QrCodeData::from_epoch_seconds(i64::MAX), i64::MAX);
        assert_eq!(QrCodeData::from_epoch_seconds(i64::MIN), i64::MIN);
    }

    #[test]
    fn to_json_exact_shape_and_escaping() {
        let d = QrCodeData {
            version: 2,
            sync_code_hex: "a\"b\\c\nd".to_owned(),
            not_after_unix_ms: 1_637_080_050_999,
        };
        // ترتيب المفاتيح أبجدي كما ناتج DictValue+JSONWriter
        // الفعلي (عيب-08)، لا ترتيب إدخال ToValue؛ والمللي ثانية
        // الزائدة تُقتطع في الكتابة كما في الأصل
        assert_eq!(
            d.to_json(),
            r#"{"not_after":"1637080050","sync_code_hex":"a\"b\\c\nd","version":"2"}"#
        );
        let back = QrCodeData::from_json(&d.to_json()).expect("roundtrip");
        assert_eq!(back.sync_code_hex, d.sync_code_hex);
        assert_eq!(back.not_after_unix_ms, 1_637_080_050_000);
    }

    #[test]
    fn default_constructor_time_is_null_time_not_epoch() {
        // base::Time() الفارغ = 1601-01-01، لا Unix epoch (عيب-10).
        let d = QrCodeData::new();
        assert_eq!(d.version, CURRENT_QR_CODE_DATA_VERSION);
        assert_eq!(d.sync_code_hex, "");
        assert_eq!(d.not_after_unix_ms, -11_644_473_600_000);
        assert_eq!(
            QrCodeData::to_epoch_seconds(d.not_after_unix_ms),
            -11_644_473_600
        );
    }

    #[test]
    fn create_at_keeps_microsecond_now_until_ms_storage() {
        // الآن = 1.999999 ثانية: not_after بعد 30 دقيقة بالميكروثانية
        // ثم اقتطاع التخزين بالمللي ثانية نحو الصفر.
        let d = QrCodeData::create_at("x", 1_999_999);
        assert_eq!(d.not_after_unix_ms, 1_801_999);
    }
}
