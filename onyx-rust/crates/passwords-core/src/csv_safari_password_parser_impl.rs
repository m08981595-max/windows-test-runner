// Copyright (c) 2024 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! تنفيذ خدمة محلّل كلمات مرور Safari — ترجمة حرفية إلى
//! Rust من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفات:
//! - `components/password_manager/services/csv_password/public/mojom/csv_safari_password_parser.mojom`
//! - `components/password_manager/services/csv_password/csv_safari_password_parser_impl.h`
//! - `components/password_manager/services/csv_password/csv_safari_password_parser_impl.cc`
//!
//! واجهة mojom بعمليتها، و`ParseCSV` بفروعه حرفيًا: نجاح
//! إنشاء التسلسل يجمع كل الصفوف في نتيجة، وفشله يبقي
//! النتيجة فارغة (`null`)، ورد النداء يعمل في الحالتين.
//!
//! لا اختبار أصلي لهذه الوحدة في اللقطة؛ اختبارات أسفل
//! الملف من عندنا على الفرعين كما هما، ببدائل حدود مسبقة
//! الحقول.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - mojo (`Receiver` وروابط mojom و`[ServiceSandbox=
//!   sandbox.mojom.Sandbox.kService]` وإطلاق الخدمة في
//!   `csv_safari_password_parser_service.{h,cc}` عبر
//!   `content::ServiceProcessHost`): حدود رمزية، والنقل
//!   والعزل عند حد الربط بـChromium (PWD-07 وPWD-13).
//! - وسيط الأصل اسمه `raw_json` في التنفيذ و`raw_csv` في
//!   mojom؛ المحفوظ هنا `raw_csv` كما الواجهة، والفرق
//!   اسمي فقط في الأصل نفسه.

use crate::csv_safari_password::{CsvFieldParserFactory, CsvSafariPassword, GurlFactory};
use crate::csv_safari_password_sequence::{BaseStringUtil, CsvSafariPasswordSequence};

/// يقابل `password_manager::mojom::CSVSafariPasswordSequence`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MojomCsvSafariPasswordSequence {
    /// يقابل `array<CSVSafariPassword> csv_passwords`.
    pub csv_passwords: Vec<CsvSafariPassword>,
}

/// يقابل واجهة `password_manager.mojom::CSVSafariPasswordParser`:
/// `ParseCSV(string raw_csv) => (CSVSafariPasswordSequence? sequence)`.
pub trait CsvSafariPasswordParser {
    /// يقابل `ParseCSV(raw_csv, callback)`.
    fn parse_csv(
        &self,
        raw_csv: &str,
        callback: Box<dyn FnOnce(Option<MojomCsvSafariPasswordSequence>)>,
    );
}

/// يقابل `CSVSafariPasswordParserImpl`: غير قابل للنسخ أو
/// الإسناد في الأصل، وهنا لا يشتق `Clone` ولا `Copy`.
/// مستقبِل mojo وحدود المحلّل تصل من حد الربط.
pub struct CsvSafariPasswordParserImpl<'a> {
    parser_factory: &'a dyn CsvFieldParserFactory,
    gurl_factory: &'a dyn GurlFactory,
    string_util: &'a dyn BaseStringUtil,
}

impl<'a> CsvSafariPasswordParserImpl<'a> {
    /// يقابل المنشئ بمستقبِل mojo؛ المستقبِل نفسه حد ربط
    /// لا يُحفظ هنا (PWD-07).
    pub fn new(
        parser_factory: &'a dyn CsvFieldParserFactory,
        gurl_factory: &'a dyn GurlFactory,
        string_util: &'a dyn BaseStringUtil,
    ) -> Self {
        CsvSafariPasswordParserImpl {
            parser_factory,
            gurl_factory,
            string_util,
        }
    }
}

impl CsvSafariPasswordParser for CsvSafariPasswordParserImpl<'_> {
    fn parse_csv(
        &self,
        raw_csv: &str,
        callback: Box<dyn FnOnce(Option<MojomCsvSafariPasswordSequence>)>,
    ) {
        let mut result: Option<MojomCsvSafariPasswordSequence> = None;
        if let Ok(mut sequence) =
            CsvSafariPasswordSequence::create(raw_csv, self.parser_factory, self.string_util)
        {
            let mut sequence_result = MojomCsvSafariPasswordSequence {
                csv_passwords: Vec::new(),
            };
            while let Some(password) =
                sequence.next_password(self.parser_factory, self.gurl_factory, self.string_util)
            {
                sequence_result.csv_passwords.push(password);
            }
            result = Some(sequence_result);
        }
        callback(result);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::csv_safari_password::test_support::{
        ok_fields, FakeCsvFieldParserFactory, FakeGurlFactory,
    };
    use crate::csv_safari_password::CsvFieldParserError;
    use crate::csv_safari_password_sequence::test_support::FakeBaseStringUtil;
    use std::cell::RefCell;
    use std::collections::HashMap;
    use std::rc::Rc;

    struct RowKeyedParserFactory {
        fields_by_row: HashMap<String, Vec<Option<Result<String, CsvFieldParserError>>>>,
    }

    impl CsvFieldParserFactory for RowKeyedParserFactory {
        fn csv_field_parser(
            &self,
            row: &str,
        ) -> Box<dyn crate::csv_safari_password::CsvFieldParser> {
            FakeCsvFieldParserFactory {
                expected_row: None,
                fields: self.fields_by_row.get(row).cloned().unwrap_or_default(),
            }
            .csv_field_parser(row)
        }
    }

    fn run_parse(
        factory: &RowKeyedParserFactory,
        csv: &str,
    ) -> Option<MojomCsvSafariPasswordSequence> {
        let gurls = FakeGurlFactory {
            valid_specs: vec!["https://example.com/".to_string()],
        };
        let parser = CsvSafariPasswordParserImpl::new(factory, &gurls, &FakeBaseStringUtil);
        let received = Rc::new(RefCell::new(None));
        let received_clone = Rc::clone(&received);
        parser.parse_csv(
            csv,
            Box::new(move |result| {
                *received_clone.borrow_mut() = Some(result);
            }),
        );
        let result = received.borrow_mut().take().expect("callback ran");
        result
    }

    /// لا اختبار أصلي؛ اختبارنا على نجاح الإنشاء: تُجمع
    /// الصفوف كلها في النتيجة.
    #[test]
    fn parse_csv_collects_all_rows() {
        let factory = RowKeyedParserFactory {
            fields_by_row: HashMap::from([
                (
                    "url,username,password".to_string(),
                    ok_fields(&["url", "username", "password"]),
                ),
                (
                    "https://example.com/,user1,pw1".to_string(),
                    ok_fields(&["https://example.com/", "user1", "pw1"]),
                ),
                (
                    "https://example.com/,user2,pw2".to_string(),
                    ok_fields(&["https://example.com/", "user2", "pw2"]),
                ),
            ]),
        };
        let result = run_parse(
            &factory,
            "url,username,password\nhttps://example.com/,user1,pw1\nhttps://example.com/,user2,pw2",
        )
        .expect("sequence result");
        assert_eq!(result.csv_passwords.len(), 2);
        assert_eq!(result.csv_passwords[0].get_username(), "user1");
        assert_eq!(result.csv_passwords[1].get_username(), "user2");
    }

    /// لا اختبار أصلي؛ اختبارنا على فشل إنشاء التسلسل:
    /// النتيجة `null` ورد النداء يعمل كما في الأصل.
    #[test]
    fn parse_csv_failure_returns_null() {
        let factory = RowKeyedParserFactory {
            fields_by_row: HashMap::new(),
        };
        assert_eq!(run_parse(&factory, ""), None);
    }
}
