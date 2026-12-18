// Copyright (c) 2024 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! تسلسل كلمات مرور Safari من CSV — ترجمة حرفية إلى Rust
//! من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفات:
//! - `components/password_manager/core/browser/import/csv_safari_password_sequence.h`
//! - `components/password_manager/core/browser/import/csv_safari_password_sequence.cc`
//!
//! خريطة أسماء الأعمدة الـ18 بترتيب كتابتها، وأولويات
//! أسماء الملاحظات الأربع، و`ConsumeCSVLine` بفروعها،
//! و`Create` بفروعه وترتيبه (فارغ خطأ صياغة، خطأ صياغة
//! في الترويسة، عمود ملاحظات بأقل أولوية، وسم مكرر خطأ
//! دلالي، غياب وسم مطلوب خطأ دلالي)، و`NextPassword`
//! بتخطي الأسطر الفارغة — كلها حرفيًا.
//!
//! لا اختبار أصلي لهذه الوحدة في اللقطة؛ اختبارات أسفل
//! الملف من عندنا على الفروع كما هي، ببدائل حدود مسبقة
//! الحقول لا تدّعي أنها محلّل Chromium أو أدوات نصوصه.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `CSVFieldParser` و`GURL` حدان في وحدة
//!   [`crate::csv_safari_password`] (PWD-08 وPWD-09).
//! - `base::TrimWhitespaceASCII` و`base::ToLowerASCII` و
//!   `base::TrimString` (Chromium `base/strings/string_util.h`،
//!   ليست في اللقطة): حد [`BaseStringUtil`] بالعمليات
//!   المستدعاة فقط؛ مجموعة أحرف الفراغ الدقيقة خلف الحد
//!   ولا تُخترع هنا (PWD-11).
//! - `base::fixed_flat_map` و`base::flat_set`: الخريطتان
//!   محفوظتان بترتيب كتابة السورس والبحث خطي، وكشف الوسم
//!   المكرر بترتيب تكرار خريطة الأعمدة المرتبة بالمفتاح
//!   كالأصل (PWD-10).
//! - `std::string_view` المتبقي بعمر مقيد في الأصل يقابله
//!   `String` مملوكة هنا؛ السلوك نفسه والملكية مختلفة
//!   (PWD-12).
//! - بند 19: `DCHECK_EQ` في `GetNoteHeaderPriority`
//!   يقابله `debug_assert_eq!`، و`CHECK` بعده إيقاف فوري
//!   `panic!` كما الأصل. فرع `CHECK` مستحيل متى صحّ
//!   شرط `DCHECK`: أسماء الملاحظات المعروفة في
//!   `NameToLabel` هي نفسها الأربعة في خريطة الأولويات
//!   بعد القص والخفض نفسيهما، فلا يصل إليه إلا من خالف
//!   الشرط المسبق؛ اختبار `should_panic` أسفل الملف يؤكد
//!   الإيقاف الفوري في الحالتين (debug وrelease).

use crate::csv_safari_password::{
    CsvFieldParserFactory, CsvSafariPassword, CsvSafariPasswordColumnMap, CsvSafariPasswordLabel,
    CsvSafariPasswordStatus, GurlFactory,
};

/// حد أدوات نصوص `base` بقدر ما يستدعيه هذا الملف.
pub trait BaseStringUtil {
    /// يقابل `base::TrimWhitespaceASCII(name, base::TRIM_ALL, &trimmed_name)`.
    fn trim_whitespace_ascii(&self, input: &str) -> String;
    /// يقابل `base::ToLowerASCII(trimmed_name)`.
    fn to_lower_ascii(&self, input: &str) -> String;
    /// يقابل `base::TrimString(input, chars, base::TRIM_LEADING)`.
    fn trim_string_leading(&self, input: &str, chars: &str) -> String;
}

// Given a CSV column |name|, returns a pointer to the matching
// CSVSafariPassword::Label or nullptr if the column name is not recognised.
fn name_to_label(name: &str, string_util: &dyn BaseStringUtil) -> Option<CsvSafariPasswordLabel> {
    use CsvSafariPasswordLabel as Label;
    // Recognised column names for origin URL, usernames and passwords.
    const K_LABEL_MAP: &[(&str, CsvSafariPasswordLabel)] = &[
        ("title", Label::Title),
        ("name", Label::Title),
        ("url", Label::Url),
        ("website", Label::Url),
        ("origin", Label::Url),
        ("hostname", Label::Url),
        ("login_uri", Label::Url),
        ("username", Label::Username),
        ("user", Label::Username),
        ("login", Label::Username),
        ("account", Label::Username),
        ("login_username", Label::Username),
        ("password", Label::Password),
        ("login_password", Label::Password),
        ("note", Label::Notes),
        ("notes", Label::Notes),
        ("comment", Label::Notes),
        ("comments", Label::Notes),
    ];

    // Trim leading/trailing whitespaces from |name|.
    let trimmed_name = string_util.trim_whitespace_ascii(name);
    let lowered = string_util.to_lower_ascii(&trimmed_name);
    K_LABEL_MAP
        .iter()
        .find(|(key, _)| *key == lowered)
        .map(|(_, label)| *label)
}

// Given |name| of a note column, returns its priority.
fn get_note_header_priority(name: &str, string_util: &dyn BaseStringUtil) -> usize {
    // DCHECK_EQ(*NameToLabel(name), CSVSafariPassword::Label::kNotes);
    debug_assert_eq!(
        name_to_label(name, string_util),
        Some(CsvSafariPasswordLabel::Notes)
    );
    // Mapping names for note columns to their priorities.
    const K_NOTES_LABELS_PRIORITY: &[(&str, usize)] =
        &[("note", 0), ("notes", 1), ("comment", 2), ("comments", 3)];

    // TODO(crbug.com/40246323): record a metric if there multiple "note" columns
    // in one file and which names are used.

    // Trim leading/trailing whitespaces from |name|.
    let trimmed_name = string_util.trim_whitespace_ascii(name);
    let lowered = string_util.to_lower_ascii(&trimmed_name);
    let priority = K_NOTES_LABELS_PRIORITY
        .iter()
        .find(|(key, _)| *key == lowered)
        .map(|(_, priority)| *priority);
    // CHECK(it != kNotesLabelsPriority.end());
    // مستحيل متى صحّ DCHECK أعلاه (انظر رأس الملف)؛ إيقاف
    // فوري كما الأصل لا قيمة افتراضية (بند 19).
    match priority {
        Some(priority) => priority,
        None => panic!("CHECK failed: it != kNotesLabelsPriority.end()"),
    }
}

// Returns all the characters from the start of |input| until the first '\n',
// "\r\n" (exclusive) or the end of |input|. Cuts the returned part (inclusive
// of the line breaks) from |input|. Skips blocks of matching quotes.
fn consume_csv_line<'a>(input: &mut &'a str) -> &'a str {
    let bytes = input.as_bytes();
    let mut inside_quotes = false;
    let mut last_char_was_cr = false;
    for current in 0..bytes.len() {
        let c = bytes[current];
        match c {
            b'\n' => {
                if !inside_quotes {
                    let eol_start = if last_char_was_cr {
                        current - 1
                    } else {
                        current
                    };
                    let ret = &input[..eol_start];
                    *input = &input[current + 1..];
                    return ret;
                }
            }
            b'"' => {
                inside_quotes = !inside_quotes;
            }
            _ => {}
        }
        last_char_was_cr = c == b'\r';
    }

    // The whole |input| is one line.
    std::mem::take(input)
}

/// يقابل `password_manager::CSVSafariPasswordSequence`:
/// غير قابل للنسخ في الأصل، وهنا لا يشتق `Clone`.
pub struct CsvSafariPasswordSequence {
    column_map: CsvSafariPasswordColumnMap,
    remaining_rows: String,
}

impl CsvSafariPasswordSequence {
    // Constructs a CSVSafariPasswordSequence over |csv|, or returns the header
    // parse error status.
    /// يقابل `CSVSafariPasswordSequence::Create(csv)` بفروعه
    /// وترتيبه حرفيًا؛ المحلّل وأدوات النصوص حدا ربط.
    pub fn create(
        csv: &str,
        parser_factory: &dyn CsvFieldParserFactory,
        string_util: &dyn BaseStringUtil,
    ) -> Result<CsvSafariPasswordSequence, CsvSafariPasswordStatus> {
        if csv.is_empty() {
            return Err(CsvSafariPasswordStatus::SyntaxError);
        }

        let mut remaining = csv;
        let first = consume_csv_line(&mut remaining);
        let mut col_index: usize = 0;

        const K_MAX_PRIORITY: usize = 101;
        // Mapping "note column index" -> "header name priority".
        let mut note_column_index: Option<usize> = None;
        let mut note_column_priority: usize = K_MAX_PRIORITY;
        let mut map = CsvSafariPasswordColumnMap::new();

        let mut parser = parser_factory.csv_field_parser(first);
        while let Some(next) = parser.next_field() {
            let name = match next {
                Ok(name) => name,
                Err(_) => return Err(CsvSafariPasswordStatus::SyntaxError),
            };

            if let Some(label) = name_to_label(&name, string_util) {
                // If there are multiple columns matching one of the accepted "note" field
                // names, the one with the lowest priority should be used.
                if label == CsvSafariPasswordLabel::Notes {
                    let note_priority = get_note_header_priority(&name, string_util);
                    if note_column_priority > note_priority {
                        note_column_index = Some(col_index);
                        note_column_priority = note_priority;
                    }
                    col_index += 1;
                    continue;
                }
                map.insert(col_index, label);
            }
            col_index += 1;
        }

        if note_column_priority != K_MAX_PRIORITY {
            if let Some(note_column_index) = note_column_index {
                map.insert(note_column_index, CsvSafariPasswordLabel::Notes);
            }
        }

        let mut all_labels: Vec<CsvSafariPasswordLabel> = Vec::new();
        for label in map.values() {
            if all_labels.contains(label) {
                // Multiple columns share the same label.
                return Err(CsvSafariPasswordStatus::SemanticError);
            }
            all_labels.push(*label);
        }

        // Check that each of the required labels is assigned to a column.
        if !all_labels.contains(&CsvSafariPasswordLabel::Url)
            || !all_labels.contains(&CsvSafariPasswordLabel::Username)
            || !all_labels.contains(&CsvSafariPasswordLabel::Password)
        {
            return Err(CsvSafariPasswordStatus::SemanticError);
        }

        Ok(CsvSafariPasswordSequence {
            column_map: map,
            remaining_rows: remaining.to_string(),
        })
    }

    // Parses and returns the next non-empty credential row, or std::nullopt when
    // the end of the CSV data is reached.
    /// يقابل `NextPassword()`؛ المحلّل وبناء `GURL` وأدوات
    /// النصوص حدود ربط.
    pub fn next_password(
        &mut self,
        parser_factory: &dyn CsvFieldParserFactory,
        gurl_factory: &dyn GurlFactory,
        string_util: &dyn BaseStringUtil,
    ) -> Option<CsvSafariPassword> {
        while !self.remaining_rows.is_empty() {
            let remaining = std::mem::take(&mut self.remaining_rows);
            let mut input: &str = &remaining;
            let line = consume_csv_line(&mut input);
            let row = string_util.trim_string_leading(line, "\r \t");
            self.remaining_rows = input.to_string();
            if !row.is_empty() {
                return Some(CsvSafariPassword::from_column_map(
                    &self.column_map,
                    &row,
                    parser_factory,
                    gurl_factory,
                ));
            }
        }
        None
    }
}

#[cfg(test)]
pub(crate) mod test_support {
    use super::BaseStringUtil;

    /// بديل حد بأدوات ASCII بسيطة لبيانات الاختبار فقط؛
    /// ليس ترجمة لأدوات نصوص Chromium.
    pub struct FakeBaseStringUtil;

    impl BaseStringUtil for FakeBaseStringUtil {
        fn trim_whitespace_ascii(&self, input: &str) -> String {
            input
                .trim_matches(|c: char| c.is_ascii_whitespace())
                .to_string()
        }

        fn to_lower_ascii(&self, input: &str) -> String {
            input.to_ascii_lowercase()
        }

        fn trim_string_leading(&self, input: &str, chars: &str) -> String {
            input
                .trim_start_matches(|c: char| chars.contains(c))
                .to_string()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::test_support::FakeBaseStringUtil;
    use super::*;
    use crate::csv_safari_password::test_support::{
        ok_fields, FakeCsvFieldParserFactory, FakeGurlFactory,
    };
    use crate::csv_safari_password::CsvFieldParserError;
    use std::cell::RefCell;
    use std::collections::HashMap;

    /// بديل حد يعيد حقولًا مسبقة بحسب الصف؛ ليس محلّل CSV.
    struct RowKeyedParserFactory {
        fields_by_row: HashMap<String, Vec<Option<Result<String, CsvFieldParserError>>>>,
        seen_rows: RefCell<Vec<String>>,
    }

    impl CsvFieldParserFactory for RowKeyedParserFactory {
        fn csv_field_parser(
            &self,
            row: &str,
        ) -> Box<dyn crate::csv_safari_password::CsvFieldParser> {
            self.seen_rows.borrow_mut().push(row.to_string());
            let factory = FakeCsvFieldParserFactory {
                expected_row: None,
                fields: self.fields_by_row.get(row).cloned().unwrap_or_default(),
            };
            factory.csv_field_parser(row)
        }
    }

    fn header_factory(header_row: &str, header_fields: &[&str]) -> RowKeyedParserFactory {
        RowKeyedParserFactory {
            fields_by_row: HashMap::from([(header_row.to_string(), ok_fields(header_fields))]),
            seen_rows: RefCell::new(Vec::new()),
        }
    }

    /// لا اختبار أصلي؛ اختبارنا على فرع CSV الفارغ.
    #[test]
    fn empty_csv_is_syntax_error() {
        let factory = header_factory("", &[]);
        let result = CsvSafariPasswordSequence::create("", &factory, &FakeBaseStringUtil);
        assert_eq!(result.err(), Some(CsvSafariPasswordStatus::SyntaxError));
    }

    /// لا اختبار أصلي؛ اختبارنا على خطأ صياغة في الترويسة.
    #[test]
    fn header_syntax_error_is_syntax_error() {
        let factory = RowKeyedParserFactory {
            fields_by_row: HashMap::from([(
                "url,username".to_string(),
                vec![Some(Ok("url".to_string())), Some(Err(CsvFieldParserError))],
            )]),
            seen_rows: RefCell::new(Vec::new()),
        };
        let result =
            CsvSafariPasswordSequence::create("url,username\nrow", &factory, &FakeBaseStringUtil);
        assert_eq!(result.err(), Some(CsvSafariPasswordStatus::SyntaxError));
    }

    /// لا اختبار أصلي؛ اختبارنا على غياب وسم مطلوب
    /// (`password`) خطأً دلاليًا.
    #[test]
    fn missing_required_label_is_semantic_error() {
        let factory = header_factory("url,username", &["url", "username"]);
        let result =
            CsvSafariPasswordSequence::create("url,username\nrow", &factory, &FakeBaseStringUtil);
        assert_eq!(result.err(), Some(CsvSafariPasswordStatus::SemanticError));
    }

    /// لا اختبار أصلي؛ اختبارنا على وسم مكرر من اسمين
    /// مستعارين (`url` و`website`) خطأً دلاليًا.
    #[test]
    fn duplicate_label_is_semantic_error() {
        let factory = header_factory(
            "url,website,username,password",
            &["url", "website", "username", "password"],
        );
        let result = CsvSafariPasswordSequence::create(
            "url,website,username,password\nrow",
            &factory,
            &FakeBaseStringUtil,
        );
        assert_eq!(result.err(), Some(CsvSafariPasswordStatus::SemanticError));
    }

    /// لا اختبار أصلي؛ اختبارنا على أسماء مستعارة بقص
    /// وخفض، وعمود ملاحظات بأقل أولوية (`note` قبل
    /// `comments` ولو جاء بعده)، وصفين مع تخطي سطر فارغ
    /// وقص قيادي بـ`\r \t`.
    #[test]
    fn aliases_note_priority_and_next_password() {
        let mut fields_by_row = HashMap::new();
        fields_by_row.insert(
            " Comments , URL ,Login,login_password,note".to_string(),
            ok_fields(&[" Comments ", " URL ", "Login", "login_password", "note"]),
        );
        fields_by_row.insert(
            "c1,https://example.com/,user1,pw1,n1".to_string(),
            ok_fields(&["c1", "https://example.com/", "user1", "pw1", "n1"]),
        );
        fields_by_row.insert(
            "c2,https://example.org/,user2,pw2,n2".to_string(),
            ok_fields(&["c2", "https://example.org/", "user2", "pw2", "n2"]),
        );
        let factory = RowKeyedParserFactory {
            fields_by_row,
            seen_rows: RefCell::new(Vec::new()),
        };
        let gurls = FakeGurlFactory {
            valid_specs: vec![
                "https://example.com/".to_string(),
                "https://example.org/".to_string(),
            ],
        };
        let csv = " Comments , URL ,Login,login_password,note\n\
                   c1,https://example.com/,user1,pw1,n1\n\
                   \n\
                   \t c2,https://example.org/,user2,pw2,n2";
        let mut sequence = CsvSafariPasswordSequence::create(csv, &factory, &FakeBaseStringUtil)
            .expect("valid header");

        let first = sequence
            .next_password(&factory, &gurls, &FakeBaseStringUtil)
            .expect("first row");
        assert_eq!(first.get_parse_status(), CsvSafariPasswordStatus::Ok);
        assert_eq!(first.get_username(), "user1");
        assert_eq!(first.get_password(), "pw1");
        // note (أولوية 0) يغلب comments (أولوية 3) ولو تأخر.
        assert_eq!(first.get_notes(), "n1");

        let second = sequence
            .next_password(&factory, &gurls, &FakeBaseStringUtil)
            .expect("second row");
        assert_eq!(second.get_username(), "user2");
        assert_eq!(second.get_notes(), "n2");

        assert!(sequence
            .next_password(&factory, &gurls, &FakeBaseStringUtil)
            .is_none());
    }

    /// لا اختبار أصلي؛ اختبارنا على `ConsumeCSVLine`:
    /// `\r\n` و`\n` واقتباس يعبر سطرًا ونهاية بلا فاصل.
    #[test]
    fn consume_csv_line_branches() {
        let mut input = "a,b\r\nc,d\ne";
        assert_eq!(consume_csv_line(&mut input), "a,b");
        assert_eq!(input, "c,d\ne");
        assert_eq!(consume_csv_line(&mut input), "c,d");
        assert_eq!(consume_csv_line(&mut input), "e");
        assert_eq!(input, "");

        let mut quoted = "\"x\ny\",z\nnext";
        assert_eq!(consume_csv_line(&mut quoted), "\"x\ny\",z");
        assert_eq!(quoted, "next");

        // مراجعة مستقلة: `\r` وحده لا يفصل سطرًا، و`\r\n`
        // داخل اقتباس لا يفصل، واقتباس غير مغلق يجعل الكل
        // سطرًا واحدًا كما خوارزمية الأصل.
        let mut lone_cr = "a\rb\nc";
        assert_eq!(consume_csv_line(&mut lone_cr), "a\rb");
        assert_eq!(lone_cr, "c");
        let mut quoted_crlf = "\"x\r\ny\"\r\nnext";
        assert_eq!(consume_csv_line(&mut quoted_crlf), "\"x\r\ny\"");
        assert_eq!(quoted_crlf, "next");
        let mut unclosed = "\"x\ny";
        assert_eq!(consume_csv_line(&mut unclosed), "\"x\ny");
        assert_eq!(unclosed, "");
    }

    /// لا اختبار أصلي؛ اختبارنا على أولويات أسماء
    /// الملاحظات الأربع بقص وخفض كما في الأصل.
    #[test]
    fn note_header_priorities() {
        assert_eq!(get_note_header_priority("note", &FakeBaseStringUtil), 0);
        assert_eq!(get_note_header_priority(" Notes ", &FakeBaseStringUtil), 1);
        assert_eq!(get_note_header_priority("COMMENT", &FakeBaseStringUtil), 2);
        assert_eq!(get_note_header_priority("comments", &FakeBaseStringUtil), 3);
    }

    /// بند 19: مخالفة الشرط المسبق لـ`GetNoteHeaderPriority`
    /// إيقاف فوري كما الأصل — `DCHECK_EQ` في debug و`CHECK`
    /// في release — لا قيمة افتراضية.
    #[test]
    #[should_panic]
    fn note_header_priority_precondition_violation_panics() {
        let _ = get_note_header_priority("title", &FakeBaseStringUtil);
    }

    /// لا اختبار أصلي؛ اختبارنا على أسماء الأعمدة الـ18
    /// كلها واسم غير معروف.
    #[test]
    fn name_to_label_all_aliases() {
        use CsvSafariPasswordLabel as Label;
        let cases = [
            ("title", Label::Title),
            ("name", Label::Title),
            ("url", Label::Url),
            ("website", Label::Url),
            ("origin", Label::Url),
            ("hostname", Label::Url),
            ("login_uri", Label::Url),
            ("username", Label::Username),
            ("user", Label::Username),
            ("login", Label::Username),
            ("account", Label::Username),
            ("login_username", Label::Username),
            ("password", Label::Password),
            ("login_password", Label::Password),
            ("note", Label::Notes),
            ("notes", Label::Notes),
            ("comment", Label::Notes),
            ("comments", Label::Notes),
        ];
        for (name, expected) in cases {
            assert_eq!(name_to_label(name, &FakeBaseStringUtil), Some(expected));
        }
        assert_eq!(name_to_label("otp", &FakeBaseStringUtil), None);
    }
}
