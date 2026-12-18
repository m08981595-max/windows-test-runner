// Copyright (c) 2024 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! كلمة مرور Safari من CSV — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفات:
//! - `components/password_manager/core/browser/import/csv_safari_password.h`
//! - `components/password_manager/core/browser/import/csv_safari_password.cc`
//!
//! الصنف بمنشئاته الأربعة ووسومه وحالاته وفروع تحليله
//! وترتيبها حرفيًا: صف فارغ خطأ دلالي، خطأ صياغة من
//! المحلّل يوقف فورًا، عمود بلا معنى يُتخطى، و`ConvertUTF8`
//! يستبدل `""` بـ`"`، والرابط غير الصالح يُحفظ نصًا في
//! جهة الخطأ من `expected`.
//!
//! لا اختبار أصلي لهذه الوحدة في اللقطة؛ اختبارات أسفل
//! الملف من عندنا على الفروع كما هي، ببدائل حدود مسبقة
//! الحقول لا تدّعي أنها محلّل Chromium أو `GURL`.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `CSVFieldParser` في Chromium
//!   (`components/password_manager/core/browser/import/csv_field_parser.h`،
//!   ليست في اللقطة): حدا [`CsvFieldParser`] و
//!   [`CsvFieldParserFactory`] بالعملية المستدعاة فقط
//!   (`NextField` تعيد غيابًا عند الانتهاء وخطأ عند خطأ
//!   الصياغة)؛ قواعد تقسيم الحقول والاقتباس خلف الحد
//!   (PWD-08).
//! - `GURL` (`url/gurl.h`): لقطة [`Gurl`] بما يقرأه هذا
//!   الملف فعلًا (`is_valid` والنص)، يبنيها حد
//!   [`GurlFactory`]؛ التحليل والتقنين خلف الحد (PWD-09).
//! - `base::flat_map` يقابله `BTreeMap` مرتب بالمفتاح
//!   كتكرار الأصل، و`base::expected` يقابله `Result`،
//!   و`base::ReplaceSubstringsAfterOffset` في `ConvertUTF8`
//!   يقابله استبدال كل `""` غير متداخلة من اليسار كما
//!   يصفه الاسم والوسائط (PWD-10).

use std::collections::BTreeMap;

/// لقطة `GURL` كما يقرأها هذا الملف فعلًا: النص وصلاحيته.
/// الافتراضي يقابل `GURL()` الفارغ غير الصالح.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Gurl {
    spec: String,
    valid: bool,
}

impl Gurl {
    /// يقابل `GURL()` الفارغ.
    pub fn new() -> Self {
        Gurl::default()
    }

    /// بناء عند حد الربط من نتيجة تحليل Chromium؛ لا يحلّل
    /// ولا يقنّن، كما أن `GURL` نفسه خلف الحد.
    pub fn from_boundary(spec: String, valid: bool) -> Self {
        Gurl { spec, valid }
    }

    /// مقابل `GURL::spec()`.
    pub fn spec(&self) -> &str {
        &self.spec
    }

    /// مقابل `GURL::is_valid()`.
    pub fn is_valid(&self) -> bool {
        self.valid
    }
}

/// حد بناء `GURL(field)` بقدر ما يستدعيه هذا الملف.
pub trait GurlFactory {
    /// يقابل `GURL(field)`.
    fn gurl(&self, field: &str) -> Gurl;
}

/// خطأ صياغة `CSVFieldParser::NextField` الرمزي؛ نوع
/// الخطأ الأصلي في Chromium خارج اللقطة.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CsvFieldParserError;

/// حد `CSVFieldParser` بقدر ما يستدعيه هذا الملف وملف
/// التسلسل: `NextField` تعيد `None` عند انتهاء الصف،
/// و`Err` عند خطأ الصياغة، و`Ok` بالحقل.
pub trait CsvFieldParser {
    /// يقابل `NextField()`.
    fn next_field(&mut self) -> Option<Result<String, CsvFieldParserError>>;
}

/// حد بناء `CSVFieldParser(row)` بقدر ما يستدعيه الأصل.
pub trait CsvFieldParserFactory {
    /// يقابل `CSVFieldParser(row)`.
    fn csv_field_parser(&self, row: &str) -> Box<dyn CsvFieldParser>;
}

fn convert_utf8(input: &str) -> String {
    // std::string str_copy(str);
    // base::ReplaceSubstringsAfterOffset(&str_copy, 0, "\"\"", "\"");
    // return str_copy;
    input.replace("\"\"", "\"")
}

/// يقابل `password_manager::CSVSafariPassword`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CsvSafariPassword {
    title: String,
    url: Result<Gurl, String>,
    username: String,
    password: String,
    notes: String,
    otp_auth_url: Result<Gurl, String>,
    status: CsvSafariPasswordStatus,
}

/// يقابل `CSVSafariPassword::Label` بترتيب الأصل.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CsvSafariPasswordLabel {
    Title,
    Url,
    Username,
    Password,
    Notes,
    OtpAuthUrl,
}

/// يقابل `CSVSafariPassword::ColumnMap`
/// (`base::flat_map<size_t, Label>`).
pub type CsvSafariPasswordColumnMap = BTreeMap<usize, CsvSafariPasswordLabel>;

/// Status describes parsing errors.
///
/// يقابل `CSVSafariPassword::Status` بقيمه الرقمية حرفيًا.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(i32)]
pub enum CsvSafariPasswordStatus {
    Ok = 0,
    SyntaxError = 1,
    SemanticError = 2,
}

impl CsvSafariPassword {
    /// يقابل المنشئ الافتراضي: `status_(Status::kSemanticError)`
    /// والرابطان `base::unexpected("")`.
    pub fn new() -> Self {
        CsvSafariPassword {
            title: String::new(),
            url: Err(String::new()),
            username: String::new(),
            password: String::new(),
            notes: String::new(),
            otp_auth_url: Err(String::new()),
            status: CsvSafariPasswordStatus::SemanticError,
        }
    }

    /// يقابل المنشئ بكل الحقول ورابط صالح.
    #[allow(clippy::too_many_arguments)]
    pub fn from_parts(
        title: String,
        url: Gurl,
        username: String,
        password: String,
        notes: String,
        otp_auth_url: Gurl,
        status: CsvSafariPasswordStatus,
    ) -> Self {
        CsvSafariPassword {
            title,
            url: Ok(url),
            username,
            password,
            notes,
            otp_auth_url: Ok(otp_auth_url),
            status,
        }
    }

    // This constructor creates a valid CSVPassword but with an invalid_url, i.e.
    // the url is not a valid GURL.
    /// يقابل المنشئ برابط غير صالح نصيًا.
    #[allow(clippy::too_many_arguments)]
    pub fn from_invalid_url(
        title: String,
        invalid_url: String,
        username: String,
        password: String,
        notes: String,
        otp_auth_url: Gurl,
        status: CsvSafariPasswordStatus,
    ) -> Self {
        CsvSafariPassword {
            title,
            url: Err(invalid_url),
            username,
            password,
            notes,
            otp_auth_url: Ok(otp_auth_url),
            status,
        }
    }

    /// يقابل المنشئ من خريطة الأعمدة وصف CSV بفروعه
    /// وترتيبه حرفيًا؛ المحلّل وبناء `GURL` حدا ربط يصلان
    /// من الخارج لأن نوعيهما في Chromium.
    pub fn from_column_map(
        map: &CsvSafariPasswordColumnMap,
        row: &str,
        parser_factory: &dyn CsvFieldParserFactory,
        gurl_factory: &dyn GurlFactory,
    ) -> Self {
        let mut result = CsvSafariPassword::new();
        if row.is_empty() {
            result.status = CsvSafariPasswordStatus::SemanticError;
            return result;
        }

        let mut field_idx: usize = 0;
        let mut parser = parser_factory.csv_field_parser(row);
        result.status = CsvSafariPasswordStatus::Ok;

        while let Some(next) = parser.next_field() {
            let field = match next {
                Ok(field) => field,
                Err(_) => {
                    result.status = CsvSafariPasswordStatus::SyntaxError;
                    return result;
                }
            };
            let meaning = map.get(&field_idx);
            field_idx += 1;
            let Some(meaning) = meaning else {
                continue;
            };
            match meaning {
                CsvSafariPasswordLabel::Title => {
                    result.title = convert_utf8(&field);
                }
                CsvSafariPasswordLabel::Url => {
                    let gurl = gurl_factory.gurl(&field);
                    if !gurl.is_valid() {
                        result.url = Err(convert_utf8(&field));
                    } else {
                        result.url = Ok(gurl);
                    }
                }
                CsvSafariPasswordLabel::Username => {
                    result.username = convert_utf8(&field);
                }
                CsvSafariPasswordLabel::Password => {
                    result.password = convert_utf8(&field);
                }
                CsvSafariPasswordLabel::Notes => {
                    result.notes = convert_utf8(&field);
                }
                CsvSafariPasswordLabel::OtpAuthUrl => {
                    let gurl = gurl_factory.gurl(&field);
                    if !gurl.is_valid() {
                        result.otp_auth_url = Err(convert_utf8(&field));
                    } else {
                        result.otp_auth_url = Ok(gurl);
                    }
                }
            }
        }
        result
    }

    /// يقابل `GetTitle()`.
    pub fn get_title(&self) -> &str {
        &self.title
    }

    /// يقابل `GetParseStatus()`.
    pub fn get_parse_status(&self) -> CsvSafariPasswordStatus {
        self.status
    }

    /// يقابل `GetPassword()`.
    pub fn get_password(&self) -> &str {
        &self.password
    }

    /// يقابل `GetUsername()`.
    pub fn get_username(&self) -> &str {
        &self.username
    }

    /// يقابل `GetNotes()`.
    pub fn get_notes(&self) -> &str {
        &self.notes
    }

    /// يقابل `GetURL()`.
    pub fn get_url(&self) -> &Result<Gurl, String> {
        &self.url
    }

    /// يقابل `GetOTPAuthURL()`.
    pub fn get_otp_auth_url(&self) -> &Result<Gurl, String> {
        &self.otp_auth_url
    }
}

impl Default for CsvSafariPassword {
    fn default() -> Self {
        CsvSafariPassword::new()
    }
}

#[cfg(test)]
pub(crate) mod test_support {
    use super::*;
    use std::collections::VecDeque;

    /// بديل حد بحقول مسبقة؛ ليس محلّل Chromium ولا يطبق
    /// قواعد CSV، يسلّم ما أُعطي بترتيبه فقط.
    pub struct FakeCsvFieldParser {
        fields: VecDeque<Option<Result<String, CsvFieldParserError>>>,
    }

    impl CsvFieldParser for FakeCsvFieldParser {
        fn next_field(&mut self) -> Option<Result<String, CsvFieldParserError>> {
            self.fields.pop_front().unwrap_or(None)
        }
    }

    /// بديل حد يعيد الحقول المسبقة نفسها لأي صف، ويتحقق من
    /// الصف إن أُعطي متوقعًا.
    pub struct FakeCsvFieldParserFactory {
        pub expected_row: Option<String>,
        pub fields: Vec<Option<Result<String, CsvFieldParserError>>>,
    }

    impl CsvFieldParserFactory for FakeCsvFieldParserFactory {
        fn csv_field_parser(&self, row: &str) -> Box<dyn CsvFieldParser> {
            if let Some(expected) = &self.expected_row {
                assert_eq!(row, expected);
            }
            Box::new(FakeCsvFieldParser {
                fields: self.fields.clone().into(),
            })
        }
    }

    pub fn ok_fields(fields: &[&str]) -> Vec<Option<Result<String, CsvFieldParserError>>> {
        fields
            .iter()
            .map(|field| Some(Ok(field.to_string())))
            .collect()
    }

    /// بديل حد: الصلاحية بقائمة مسبقة؛ ليس تحليل `GURL`.
    pub struct FakeGurlFactory {
        pub valid_specs: Vec<String>,
    }

    impl GurlFactory for FakeGurlFactory {
        fn gurl(&self, field: &str) -> Gurl {
            Gurl::from_boundary(
                field.to_string(),
                self.valid_specs.iter().any(|spec| spec == field),
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::test_support::*;
    use super::*;

    fn full_map() -> CsvSafariPasswordColumnMap {
        [
            (0, CsvSafariPasswordLabel::Title),
            (1, CsvSafariPasswordLabel::Url),
            (2, CsvSafariPasswordLabel::Username),
            (3, CsvSafariPasswordLabel::Password),
            (4, CsvSafariPasswordLabel::Notes),
            (5, CsvSafariPasswordLabel::OtpAuthUrl),
        ]
        .into_iter()
        .collect()
    }

    /// لا اختبار أصلي؛ اختبارنا على افتراضيات المنشئ
    /// الافتراضي كما في الأصل.
    #[test]
    fn default_constructor_is_semantic_error_with_empty_unexpected_urls() {
        let password = CsvSafariPassword::new();
        assert_eq!(
            password.get_parse_status(),
            CsvSafariPasswordStatus::SemanticError
        );
        assert_eq!(password.get_title(), "");
        assert_eq!(password.get_username(), "");
        assert_eq!(password.get_password(), "");
        assert_eq!(password.get_notes(), "");
        assert_eq!(password.get_url(), &Err(String::new()));
        assert_eq!(password.get_otp_auth_url(), &Err(String::new()));
    }

    /// لا اختبار أصلي؛ اختبارنا على فرع الصف الفارغ:
    /// خطأ دلالي ولا يُبنى محلّل أصلًا (قصر الدائرة).
    #[test]
    fn empty_row_is_semantic_error() {
        let factory = FakeCsvFieldParserFactory {
            expected_row: Some("never".to_string()),
            fields: Vec::new(),
        };
        let gurls = FakeGurlFactory {
            valid_specs: Vec::new(),
        };
        let password = CsvSafariPassword::from_column_map(&full_map(), "", &factory, &gurls);
        assert_eq!(
            password.get_parse_status(),
            CsvSafariPasswordStatus::SemanticError
        );
    }

    /// لا اختبار أصلي؛ اختبارنا على كل الوسوم الستة
    /// واستبدال `""` بـ`"` في الحقول النصية والرابطين
    /// الصالحين.
    #[test]
    fn all_labels_parse_and_convert_escaped_quotes() {
        let factory = FakeCsvFieldParserFactory {
            expected_row: None,
            fields: ok_fields(&[
                "My \"\"Title\"\"",
                "https://example.com/",
                "user\"\"name",
                "p\"\"w",
                "note\"\"s",
                "otpauth://totp/example",
            ]),
        };
        let gurls = FakeGurlFactory {
            valid_specs: vec![
                "https://example.com/".to_string(),
                "otpauth://totp/example".to_string(),
            ],
        };
        let password = CsvSafariPassword::from_column_map(&full_map(), "row", &factory, &gurls);
        assert_eq!(password.get_parse_status(), CsvSafariPasswordStatus::Ok);
        assert_eq!(password.get_title(), "My \"Title\"");
        assert_eq!(
            password.get_url().as_ref().map(|url| url.spec()),
            Ok("https://example.com/")
        );
        assert_eq!(password.get_username(), "user\"name");
        assert_eq!(password.get_password(), "p\"w");
        assert_eq!(password.get_notes(), "note\"s");
        assert_eq!(
            password.get_otp_auth_url().as_ref().map(|url| url.spec()),
            Ok("otpauth://totp/example")
        );
    }

    /// لا اختبار أصلي؛ اختبارنا على الرابطين غير الصالحين:
    /// يُحفظان نصًا محوّلًا في جهة الخطأ والحالة تبقى
    /// `kOK` كما في الأصل.
    #[test]
    fn invalid_urls_are_kept_as_unexpected_strings() {
        let factory = FakeCsvFieldParserFactory {
            expected_row: None,
            fields: ok_fields(&["t", "not a \"\"url\"\"", "u", "p", "n", "also bad"]),
        };
        let gurls = FakeGurlFactory {
            valid_specs: Vec::new(),
        };
        let password = CsvSafariPassword::from_column_map(&full_map(), "row", &factory, &gurls);
        assert_eq!(password.get_parse_status(), CsvSafariPasswordStatus::Ok);
        assert_eq!(password.get_url(), &Err("not a \"url\"".to_string()));
        assert_eq!(password.get_otp_auth_url(), &Err("also bad".to_string()));
    }

    /// لا اختبار أصلي؛ اختبارنا على تخطي عمود بلا معنى في
    /// الخريطة مع بقاء ترقيم الحقول كما في الأصل.
    #[test]
    fn unmapped_column_is_skipped() {
        let map: CsvSafariPasswordColumnMap = [
            (1, CsvSafariPasswordLabel::Username),
            (2, CsvSafariPasswordLabel::Password),
        ]
        .into_iter()
        .collect();
        let factory = FakeCsvFieldParserFactory {
            expected_row: None,
            fields: ok_fields(&["ignored", "user", "secret"]),
        };
        let gurls = FakeGurlFactory {
            valid_specs: Vec::new(),
        };
        let password = CsvSafariPassword::from_column_map(&map, "row", &factory, &gurls);
        assert_eq!(password.get_parse_status(), CsvSafariPasswordStatus::Ok);
        assert_eq!(password.get_title(), "");
        assert_eq!(password.get_username(), "user");
        assert_eq!(password.get_password(), "secret");
    }

    /// لا اختبار أصلي؛ اختبارنا على خطأ الصياغة: يوقف
    /// فورًا بما جُمع قبله ولا يقرأ ما بعده.
    #[test]
    fn syntax_error_stops_immediately() {
        let factory = FakeCsvFieldParserFactory {
            expected_row: None,
            fields: vec![
                Some(Ok("title".to_string())),
                Some(Err(CsvFieldParserError)),
                Some(Ok("never read".to_string())),
            ],
        };
        let gurls = FakeGurlFactory {
            valid_specs: Vec::new(),
        };
        let password = CsvSafariPassword::from_column_map(&full_map(), "row", &factory, &gurls);
        assert_eq!(
            password.get_parse_status(),
            CsvSafariPasswordStatus::SyntaxError
        );
        assert_eq!(password.get_title(), "title");
        assert_eq!(password.get_username(), "");
    }

    /// لا اختبار أصلي؛ اختبارنا على قيم الحالات الرقمية
    /// وترتيب الوسوم كما في الأصل.
    #[test]
    fn status_values_and_label_order() {
        assert_eq!(CsvSafariPasswordStatus::Ok as i32, 0);
        assert_eq!(CsvSafariPasswordStatus::SyntaxError as i32, 1);
        assert_eq!(CsvSafariPasswordStatus::SemanticError as i32, 2);
        let labels = [
            CsvSafariPasswordLabel::Title,
            CsvSafariPasswordLabel::Url,
            CsvSafariPasswordLabel::Username,
            CsvSafariPasswordLabel::Password,
            CsvSafariPasswordLabel::Notes,
            CsvSafariPasswordLabel::OtpAuthUrl,
        ];
        let mut sorted = labels;
        sorted.sort();
        assert_eq!(labels, sorted);
        // قيم `enum class Label` الضمنية في الأصل 0..5 بترتيبها.
        let values: Vec<i32> = labels.iter().map(|label| *label as i32).collect();
        assert_eq!(values, [0, 1, 2, 3, 4, 5]);
    }

    /// مراجعة مستقلة: `ConvertUTF8` يستبدل كل `""` غير
    /// متداخلة من اليسار كما `ReplaceSubstringsAfterOffset`
    /// بوسائطه، بما فيه عدد فردي من علامات الاقتباس.
    #[test]
    fn convert_utf8_overlapping_quotes() {
        assert_eq!(convert_utf8(""), "");
        assert_eq!(convert_utf8("\"\""), "\"");
        assert_eq!(convert_utf8("\"\"\""), "\"\"");
        assert_eq!(convert_utf8("\"\"\"\""), "\"\"");
        assert_eq!(convert_utf8("a\"\"\"\"\"b"), "a\"\"\"b");
    }
}
