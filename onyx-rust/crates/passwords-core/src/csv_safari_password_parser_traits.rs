// Copyright (c) 2024 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! سمات mojom لمحلّل كلمات مرور Safari — ترجمة حرفية إلى
//! Rust من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفات:
//! - `components/password_manager/services/csv_password/public/mojom/csv_safari_password_parser.mojom`
//! - `components/password_manager/services/csv_password/public/mojom/csv_safari_password_parser_traits.h`
//! - `components/password_manager/services/csv_password/public/mojom/csv_safari_password_parser_traits.cc`
//!
//! تحويلا حالة التعداد بفروعهما، وملحقات البنية بترتيب
//! الأصل، و`Read` بترتيب قراءاته الحرفي (الحالة، العنوان،
//! الرابط، اسم المستخدم، كلمة المرور، الملاحظات، رابط
//! OTP، ثم الرابط غير الصالح عند الحاجة) وفروعه.
//!
//! لا اختبار أصلي لهذه الوحدة في اللقطة؛ اختبارات أسفل
//! الملف من عندنا على الفروع كما هي، ببديل حد لعرض بيانات
//! mojom.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - توليد mojom ونقله و`url.mojom.Url` وسمات `GURL`
//!   (`url/mojom/url_gurl_mojom_traits.h`): حدود رمزية؛
//!   حالة mojom هنا غلاف `i32` لأن قيمًا مجهولة قد تصل
//!   على السلك وفرع `FromMojom` الأخير يعيد `nullopt`
//!   لها كما في الأصل (PWD-07).
//! - `RETURN_IF_ERROR` من `base/types/expected_macros.h`
//!   (ليست في اللقطة): معناه من موضعه — إن كان الرابط في
//!   جهة الخطأ أُعيد نص الخطأ، وإلا `nullopt` (PWD-10).
//! - بند 19: `NOTREACHED()` بعد تبديل `ToMojom` المستنفد
//!   مستحيل لأن حالات التعداد الأصلي ثلاث فقط وكلها
//!   معالجة؛ تعداد Rust لا يمثل قيمة رابعة بلا `unsafe`
//!   المحظور، فلا اختبار `should_panic` لهذا الفرع ممكن
//!   ولا يُختلق.
//! - بند 20، حسم موثق لموضع `invalid_url` في `Read`:
//!   الأصل
//!   (`components/password_manager/services/csv_password/public/mojom/csv_safari_password_parser_traits.cc:85-92`)
//!   يعيد `false` عند فشل `ReadInvalidUrl` نفسه (86-88)،
//!   ثم `DCHECK(invalid_url.has_value())` (89) ثم
//!   `invalid_url.value()` بلا فحص (90). الحقل `string?`
//!   (`csv_safari_password_parser.mojom:30`)، والكاتب
//!   يعيد نص الخطأ عند فشل `GetURL` و`nullopt` عند
//!   نجاحه (`csv_safari_password_parser_traits.h:42-46`)
//!   بينما `url` عنده `value_or(GURL())` غير صالح عند
//!   الخطأ (36-38)؛ فالعقد الداخلي مضمون من كاتب سليم:
//!   رابط غير صالح يعني `invalid_url` حاضرًا حتمًا. الضمان
//!   من جهة الكاتب لا بالنوع: بنية mojom على السلك تقبل
//!   `url` غير صالح مع `invalid_url` غائب، ومنشئ
//!   `CSVSafariPassword` بوسيط `GURL` غير صالح ينتج
//!   الحالة نفسها — وفي الحالتين ينهار الأصل عند
//!   `.value()` كما هنا، فالإبقاء مطابقة لا توسعة.
//!   غيابه كسر عقد لا خطأ عادي: الأصل لا يعيد `false`
//!   هنا بل ينهار `.value()` في release بعد سقوط
//!   الـ`DCHECK` (`bad_optional_access` بلا `catch` في
//!   مكون `csv_password` باللقطة). القرار: إبقاء
//!   `expect` عقدًا داخليًا موثقًا مطابقًا لانهيار
//!   `.value()` عمليًا؛ إرجاع `None` تحسين سلوك لا في
//!   الأصل وبند 20 أولويته التطابق الحرفي. لا `CHECK`
//!   حرفي في الأصل فلا يُدّعى غير هذا الحسم، واختبار
//!   `should_panic` أسفل الملف يؤكده في debug
//!   (الـ`debug_assert!` المقابل للـ`DCHECK`) وrelease
//!   (الـ`expect` المقابل للـ`.value()`) معًا.

use crate::csv_safari_password::{CsvSafariPassword, CsvSafariPasswordStatus, Gurl};

/// يقابل `password_manager::mojom::CSVSafariPassword_Status`
/// بقيم mojom الرقمية؛ غلاف `i32` لأن السلك قد يحمل قيمة
/// مجهولة يعالجها `FromMojom`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MojomCsvSafariPasswordStatus(pub i32);

impl MojomCsvSafariPasswordStatus {
    /// يقابل `kOK = 0`.
    pub const K_OK: MojomCsvSafariPasswordStatus = MojomCsvSafariPasswordStatus(0);
    /// يقابل `kSyntaxError = 1`.
    pub const K_SYNTAX_ERROR: MojomCsvSafariPasswordStatus = MojomCsvSafariPasswordStatus(1);
    /// يقابل `kSemanticError = 2`.
    pub const K_SEMANTIC_ERROR: MojomCsvSafariPasswordStatus = MojomCsvSafariPasswordStatus(2);
}

/// يقابل `mojo::EnumTraits<...>` بتحويليه.
pub mod enum_traits {
    use super::{CsvSafariPasswordStatus, MojomCsvSafariPasswordStatus};

    /// يقابل `ToMojom(status)` بفروعه الثلاثة؛ `NOTREACHED()`
    /// بعده مستحيل كما في رأس الملف (بند 19).
    pub fn to_mojom(status: CsvSafariPasswordStatus) -> MojomCsvSafariPasswordStatus {
        match status {
            CsvSafariPasswordStatus::Ok => MojomCsvSafariPasswordStatus::K_OK,
            CsvSafariPasswordStatus::SyntaxError => MojomCsvSafariPasswordStatus::K_SYNTAX_ERROR,
            CsvSafariPasswordStatus::SemanticError => {
                MojomCsvSafariPasswordStatus::K_SEMANTIC_ERROR
            }
        }
    }

    /// يقابل `FromMojom(status)`: قيمة مجهولة تعيد
    /// `nullopt` كما في الأصل، بلا إيقاف (خطأ عادي لا
    /// يوسَّع إليه بند 19).
    pub fn from_mojom(status: MojomCsvSafariPasswordStatus) -> Option<CsvSafariPasswordStatus> {
        match status {
            MojomCsvSafariPasswordStatus::K_OK => Some(CsvSafariPasswordStatus::Ok),
            MojomCsvSafariPasswordStatus::K_SYNTAX_ERROR => {
                Some(CsvSafariPasswordStatus::SyntaxError)
            }
            MojomCsvSafariPasswordStatus::K_SEMANTIC_ERROR => {
                Some(CsvSafariPasswordStatus::SemanticError)
            }
            _ => None,
        }
    }
}

/// حد `CSVSafariPasswordDataView` بقدر ما يقرأه `Read`:
/// كل قراءة تعيد `None` عند فشلها كما تعيد الأصلية
/// `false`.
pub trait CsvSafariPasswordDataView {
    /// يقابل `ReadStatus(&status)`.
    fn read_status(&self) -> Option<CsvSafariPasswordStatus>;
    /// يقابل `ReadTitle(&title)`.
    fn read_title(&self) -> Option<String>;
    /// يقابل `ReadUrl(&url)`.
    fn read_url(&self) -> Option<Gurl>;
    /// يقابل `ReadUsername(&username)`.
    fn read_username(&self) -> Option<String>;
    /// يقابل `ReadPassword(&password)`.
    fn read_password(&self) -> Option<String>;
    /// يقابل `ReadNotes(&notes)`.
    fn read_notes(&self) -> Option<String>;
    /// يقابل `ReadOtpAuthUrl(&otp_auth_url)`.
    fn read_otp_auth_url(&self) -> Option<Gurl>;
    /// يقابل `ReadInvalidUrl(&invalid_url)` حيث الحقل نفسه
    /// اختياري في mojom.
    fn read_invalid_url(&self) -> Option<Option<String>>;
}

/// يقابل `mojo::StructTraits<CSVSafariPasswordDataView,
/// CSVSafariPassword>` بملحقاته و`Read`.
pub mod struct_traits {
    use super::{CsvSafariPassword, CsvSafariPasswordDataView, CsvSafariPasswordStatus, Gurl};

    /// يقابل `status(r)`.
    pub fn status(r: &CsvSafariPassword) -> CsvSafariPasswordStatus {
        r.get_parse_status()
    }

    /// يقابل `url(r)`: `r.GetURL().value_or(GURL())`.
    pub fn url(r: &CsvSafariPassword) -> Gurl {
        r.get_url().clone().unwrap_or_default()
    }

    /// يقابل `otp_auth_url(r)`:
    /// `r.GetOTPAuthURL().value_or(GURL())`.
    pub fn otp_auth_url(r: &CsvSafariPassword) -> Gurl {
        r.get_otp_auth_url().clone().unwrap_or_default()
    }

    /// يقابل `invalid_url(r)`: `RETURN_IF_ERROR(r.GetURL())`
    /// ثم `nullopt`.
    pub fn invalid_url(r: &CsvSafariPassword) -> Option<String> {
        match r.get_url() {
            Err(error) => Some(error.clone()),
            Ok(_) => None,
        }
    }

    /// يقابل `title(r)`.
    pub fn title(r: &CsvSafariPassword) -> &str {
        r.get_title()
    }

    /// يقابل `username(r)`.
    pub fn username(r: &CsvSafariPassword) -> &str {
        r.get_username()
    }

    /// يقابل `password(r)`.
    pub fn password(r: &CsvSafariPassword) -> &str {
        r.get_password()
    }

    /// يقابل `notes(r)`.
    pub fn notes(r: &CsvSafariPassword) -> &str {
        r.get_notes()
    }

    /// يقابل `Read(data, out)` بترتيب قراءاته وفروعه
    /// حرفيًا؛ `None` يقابل إعادة `false` دون لمس `out`.
    pub fn read(data: &dyn CsvSafariPasswordDataView) -> Option<CsvSafariPassword> {
        let status = data.read_status()?;
        let title = data.read_title()?;
        let url = data.read_url()?;
        let username = data.read_username()?;
        let password = data.read_password()?;
        let notes = data.read_notes()?;
        let otp_auth_url = data.read_otp_auth_url()?;
        if url.is_valid() {
            return Some(CsvSafariPassword::from_parts(
                title,
                url,
                username,
                password,
                notes,
                otp_auth_url,
                status,
            ));
        }
        let invalid_url = data.read_invalid_url()?;
        // DCHECK(invalid_url.has_value()) — traits.cc:89.
        debug_assert!(invalid_url.is_some());
        // بند 20، عقد داخلي موثق (دليله وحسمه في رأس
        // الملف): invalid_url.value() في الأصل
        // (traits.cc:90) بلا فحص وينهار عند الغياب في
        // release، والكاتب السليم يضمن حضوره مع رابط
        // غير صالح (traits.h:36-46)؛ فالغياب كسر عقد
        // يوقف هنا كما ينهار الأصل، لا None مخترعة.
        let invalid_url = invalid_url.expect("invalid_url.has_value()");
        Some(CsvSafariPassword::from_invalid_url(
            title,
            invalid_url,
            username,
            password,
            notes,
            otp_auth_url,
            status,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    /// لا اختبار أصلي؛ اختبارنا على تحويلي الحالة ذهابًا
    /// وإيابًا وقيمة مجهولة تعيد `None` بلا إيقاف.
    #[test]
    fn enum_traits_round_trip_and_unknown() {
        for (native, mojom) in [
            (
                CsvSafariPasswordStatus::Ok,
                MojomCsvSafariPasswordStatus::K_OK,
            ),
            (
                CsvSafariPasswordStatus::SyntaxError,
                MojomCsvSafariPasswordStatus::K_SYNTAX_ERROR,
            ),
            (
                CsvSafariPasswordStatus::SemanticError,
                MojomCsvSafariPasswordStatus::K_SEMANTIC_ERROR,
            ),
        ] {
            assert_eq!(enum_traits::to_mojom(native), mojom);
            assert_eq!(enum_traits::from_mojom(mojom), Some(native));
        }
        assert_eq!(MojomCsvSafariPasswordStatus::K_OK.0, 0);
        assert_eq!(MojomCsvSafariPasswordStatus::K_SYNTAX_ERROR.0, 1);
        assert_eq!(MojomCsvSafariPasswordStatus::K_SEMANTIC_ERROR.0, 2);
        assert_eq!(
            enum_traits::from_mojom(MojomCsvSafariPasswordStatus(99)),
            None
        );
    }

    fn sample(invalid: bool) -> CsvSafariPassword {
        if invalid {
            CsvSafariPassword::from_invalid_url(
                "title".to_string(),
                "bad url".to_string(),
                "user".to_string(),
                "pw".to_string(),
                "notes".to_string(),
                Gurl::new(),
                CsvSafariPasswordStatus::Ok,
            )
        } else {
            CsvSafariPassword::from_parts(
                "title".to_string(),
                Gurl::from_boundary("https://example.com/".to_string(), true),
                "user".to_string(),
                "pw".to_string(),
                "notes".to_string(),
                Gurl::from_boundary("otpauth://totp/example".to_string(), true),
                CsvSafariPasswordStatus::SyntaxError,
            )
        }
    }

    /// لا اختبار أصلي؛ اختبارنا على ملحقات البنية برابط
    /// صالح وغير صالح كما في الأصل.
    #[test]
    fn struct_traits_accessors() {
        let valid = sample(false);
        assert_eq!(
            struct_traits::status(&valid),
            CsvSafariPasswordStatus::SyntaxError
        );
        assert_eq!(struct_traits::url(&valid).spec(), "https://example.com/");
        assert_eq!(
            struct_traits::otp_auth_url(&valid).spec(),
            "otpauth://totp/example"
        );
        assert_eq!(struct_traits::invalid_url(&valid), None);
        assert_eq!(struct_traits::title(&valid), "title");
        assert_eq!(struct_traits::username(&valid), "user");
        assert_eq!(struct_traits::password(&valid), "pw");
        assert_eq!(struct_traits::notes(&valid), "notes");

        let invalid = sample(true);
        // value_or(GURL()): الفارغ غير الصالح.
        assert_eq!(struct_traits::url(&invalid), Gurl::new());
        assert!(!struct_traits::url(&invalid).is_valid());
        assert_eq!(
            struct_traits::invalid_url(&invalid),
            Some("bad url".to_string())
        );
    }

    /// بديل حد عرض بيانات يسجل ترتيب القراءات.
    struct FakeDataView {
        status: Option<CsvSafariPasswordStatus>,
        title: Option<String>,
        url: Option<Gurl>,
        username: Option<String>,
        password: Option<String>,
        notes: Option<String>,
        otp_auth_url: Option<Gurl>,
        invalid_url: Option<Option<String>>,
        reads: RefCell<Vec<&'static str>>,
    }

    impl FakeDataView {
        fn valid() -> Self {
            FakeDataView {
                status: Some(CsvSafariPasswordStatus::Ok),
                title: Some("title".to_string()),
                url: Some(Gurl::from_boundary(
                    "https://example.com/".to_string(),
                    true,
                )),
                username: Some("user".to_string()),
                password: Some("pw".to_string()),
                notes: Some("notes".to_string()),
                otp_auth_url: Some(Gurl::new()),
                invalid_url: Some(Some("bad url".to_string())),
                reads: RefCell::new(Vec::new()),
            }
        }
    }

    impl CsvSafariPasswordDataView for FakeDataView {
        fn read_status(&self) -> Option<CsvSafariPasswordStatus> {
            self.reads.borrow_mut().push("status");
            self.status
        }
        fn read_title(&self) -> Option<String> {
            self.reads.borrow_mut().push("title");
            self.title.clone()
        }
        fn read_url(&self) -> Option<Gurl> {
            self.reads.borrow_mut().push("url");
            self.url.clone()
        }
        fn read_username(&self) -> Option<String> {
            self.reads.borrow_mut().push("username");
            self.username.clone()
        }
        fn read_password(&self) -> Option<String> {
            self.reads.borrow_mut().push("password");
            self.password.clone()
        }
        fn read_notes(&self) -> Option<String> {
            self.reads.borrow_mut().push("notes");
            self.notes.clone()
        }
        fn read_otp_auth_url(&self) -> Option<Gurl> {
            self.reads.borrow_mut().push("otp_auth_url");
            self.otp_auth_url.clone()
        }
        fn read_invalid_url(&self) -> Option<Option<String>> {
            self.reads.borrow_mut().push("invalid_url");
            self.invalid_url.clone()
        }
    }

    /// لا اختبار أصلي؛ اختبارنا على `Read` برابط صالح:
    /// ترتيب القراءات الحرفي ولا قراءة للرابط غير الصالح.
    #[test]
    fn read_valid_url_in_original_order() {
        let data = FakeDataView::valid();
        let password = struct_traits::read(&data).expect("read succeeds");
        assert_eq!(
            *data.reads.borrow(),
            [
                "status",
                "title",
                "url",
                "username",
                "password",
                "notes",
                "otp_auth_url"
            ]
        );
        assert_eq!(password.get_title(), "title");
        assert_eq!(
            password.get_url().as_ref().map(|url| url.spec()),
            Ok("https://example.com/")
        );
        assert_eq!(password.get_parse_status(), CsvSafariPasswordStatus::Ok);
    }

    /// لا اختبار أصلي؛ اختبارنا على `Read` برابط غير صالح:
    /// يقرأ `invalid_url` أخيرًا ويبني به.
    #[test]
    fn read_invalid_url_reads_invalid_url_last() {
        let mut data = FakeDataView::valid();
        data.url = Some(Gurl::new());
        let password = struct_traits::read(&data).expect("read succeeds");
        assert_eq!(data.reads.borrow().last(), Some(&"invalid_url"));
        assert_eq!(password.get_url(), &Err("bad url".to_string()));
    }

    /// لا اختبار أصلي؛ اختبارنا على فشل قراءة مبكرة ومتأخرة:
    /// `false` فورًا بلا قراءات بعدها.
    #[test]
    fn read_failure_stops_immediately() {
        let mut data = FakeDataView::valid();
        data.title = None;
        assert!(struct_traits::read(&data).is_none());
        assert_eq!(*data.reads.borrow(), ["status", "title"]);

        let mut data = FakeDataView::valid();
        data.url = Some(Gurl::new());
        data.invalid_url = None;
        assert!(struct_traits::read(&data).is_none());
        assert_eq!(data.reads.borrow().last(), Some(&"invalid_url"));
    }

    /// بند 20، العقد الداخلي الموثق في رأس الملف: رابط
    /// غير صالح و`invalid_url` غائب كسر عقد يوقف فورًا
    /// كما الأصل — في debug عند `debug_assert!` المقابل
    /// لـ`DCHECK` (traits.cc:89)، وفي release عند
    /// `expect` المقابل لـ`.value()` غير المفحوص
    /// (traits.cc:90)؛ لا `None` كما مسارات فشل القراءة.
    #[test]
    #[cfg_attr(debug_assertions, should_panic(expected = "invalid_url.is_some()"))]
    #[cfg_attr(
        not(debug_assertions),
        should_panic(expected = "invalid_url.has_value()")
    )]
    fn read_missing_invalid_url_panics() {
        let mut data = FakeDataView::valid();
        data.url = Some(Gurl::new());
        data.invalid_url = Some(None);
        let _ = struct_traits::read(&data);
    }
}
