//! TEAM12-PDF — قرار PDF بمعاني Brave/Chromium حرفيًا،
//! بهوية ONYX (`docs/TEAM12-PDF-AR.md`).
//!
//! مصدر السلوك (قراءة نصية فقط من مرجع brave-core):
//! - Brave لا يملك عارض PDF خاصًا به؛ يرث عارض Chromium
//!   (`enable_pdf` + `//pdf:features` في `app/BUILD.gn`،
//!   و`pdf/pdf_features.h` في `app/DEPS`): PDFium في عملية
//!   معزولة (plugin/utility) خلف مكوّن العارض
//!   (`application/pdf`/`text/pdf`).
//! - الإعداد الوحيد للمستخدم في الأصل هو اختيار ثنائي
//!   «فتح PDF في المتصفح» (الافتراضي) أو «تنزيل PDF»،
//!   ويقابله في Chromium التفضيل
//!   `plugins.always_open_pdf_externally` (افتراضي `false`).
//!   لا يوجد في Brave مفتاح مستقل «تعطيل العارض»؛ أي
//!   مفتاح إضافي عندنا انحراف يُسمّى باسمه ولا يُقدَّم
//!   كإعداد Brave.
//! - تعطيلات Brave الصريحة من
//!   `app/feature_defaults_unittest.cc` (قائمة
//!   DisabledFeatures): `kPdfSaveToDrive` و
//!   `kPdfSaveToDriveSurvey` (حفظ Google Drive)،
//!   و`kPdfInfoBar` (Win/Mac: شريط «اجعله عارض PDF
//!   الافتراضي»)، و`kIPHPdfInkSignaturesFeature`
//!   (ترويج توقيع الحبر). عندنا تُحترم كغياب صريح،
//!   لا تُستبدل بخدمة Google/Brave.
//!
//! ما هنا قرار نقي مختبر وحده: فتح/تنزيل، معاملات
//! رابط العارض (`#page=`/`#zoom=`/`#nameddest=`/
//! `#toolbar=`/`#pagemode=`)، حالة بحث/تنقل، وقرار
//! طباعة/تنزيل. الرسم والبحث الفعليان داخل العارض
//! نفسه عند المضيف (`cef-host/pdf_host.cc`)؛ هذه
//! الوحدة لا ترسم ولا تدّعي محركًا.

/// اسم تفضيل Chromium الذي يقرأه العارض فعلًا.
/// المضيف يضبطه عبر `CefPreferenceManager::SetPreference`
/// قبل التنقل؛ قيمته عندنا مشتقة من إعداد ONYX وحده.
pub const ALWAYS_OPEN_PDF_EXTERNALLY_PREF: &str = "plugins.always_open_pdf_externally";

/// سلوك فتح PDF: اختيار Brave الثنائي نفسه.
/// الافتراضي في الأصل: الفتح داخل المتصفح.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PdfOpenBehavior {
    #[default]
    OpenInBrowser,
    Download,
}

impl PdfOpenBehavior {
    /// قيمة `plugins.always_open_pdf_externally` المقابلة.
    pub fn always_open_externally(self) -> bool {
        matches!(self, PdfOpenBehavior::Download)
    }

    pub fn from_always_open_externally(value: bool) -> Self {
        if value {
            PdfOpenBehavior::Download
        } else {
            PdfOpenBehavior::OpenInBrowser
        }
    }

    /// قراءة إعداد بروفايل ONYX (`onyx.gates.pdf_open_behavior`):
    /// `open`/`download` فقط، والفاسد/الغائب = افتراضي
    /// الأصل (فتح داخل المتصفح)، لا تخمين.
    pub fn parse_profile(text: &str) -> Self {
        for line in text.lines() {
            if let Some((key, value)) = line.split_once('=') {
                if key.trim() == "onyx.gates.pdf_open_behavior" {
                    return match value.trim() {
                        "download" => PdfOpenBehavior::Download,
                        _ => PdfOpenBehavior::OpenInBrowser,
                    };
                }
            }
        }
        PdfOpenBehavior::default()
    }

    pub fn profile_line(self) -> &'static str {
        match self {
            PdfOpenBehavior::OpenInBrowser => "onyx.gates.pdf_open_behavior=open",
            PdfOpenBehavior::Download => "onyx.gates.pdf_open_behavior=download",
        }
    }
}

/// ما يفعله المتصفح بتنقل/استجابة PDF واحدة، بترتيب
/// حسم الأصل: `Content-Disposition: attachment` ينزّل
/// دائمًا، ثم إعداد المستخدم، ثم العارض.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PdfNavigationDecision {
    OpenInViewer,
    Download,
    /// مخطط لا يفتحه العارض ولا يُنزَّل صامتًا
    /// (`data:`/`javascript:`/غيرها): رفض صريح.
    BlockedScheme,
}

impl PdfNavigationDecision {
    pub fn reason(self) -> &'static str {
        match self {
            PdfNavigationDecision::OpenInViewer => "pdf-open-in-viewer-default",
            PdfNavigationDecision::Download => "pdf-download",
            PdfNavigationDecision::BlockedScheme => "pdf-scheme-blocked",
        }
    }
}

/// مخططات يفتحها عارض Chromium فعلًا. `blob:` يفتح
/// (عارض داخلي لملف مولّد)، و`data:application/pdf`
/// لا يفتح كتنقل علوي في الأصل الحديث فيُرفض هنا
/// بدل ادعاء فتحه.
pub fn pdf_scheme_openable(url: &str) -> bool {
    let lower = url.trim_start().to_ascii_lowercase();
    ["https://", "http://", "file://", "blob:"]
        .iter()
        .any(|scheme| lower.starts_with(scheme))
}

/// هل الاستجابة PDF أصلًا؟ بنوع المحتوى وحده كما
/// يقرر الأصل (لا بامتداد الرابط): `application/pdf`
/// و`text/pdf` (نوعا مكوّن العارض)، بلا حساسية حالة
/// ومع تجاهل معاملات `; charset=...`.
pub fn is_pdf_mime(content_type: &str) -> bool {
    let mime = content_type
        .split(';')
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    mime == "application/pdf" || mime == "text/pdf"
}

/// `Content-Disposition: attachment` (بأي حالة/فراغات)
/// يعني تنزيلًا حتى مع إعداد الفتح، كما الأصل.
pub fn disposition_is_attachment(content_disposition: &str) -> bool {
    content_disposition
        .split(';')
        .next()
        .map(|kind| kind.trim().eq_ignore_ascii_case("attachment"))
        .unwrap_or(false)
}

pub fn decide_pdf_navigation(
    behavior: PdfOpenBehavior,
    url: &str,
    content_disposition: &str,
) -> PdfNavigationDecision {
    if !pdf_scheme_openable(url) {
        return PdfNavigationDecision::BlockedScheme;
    }
    if disposition_is_attachment(content_disposition) || behavior == PdfOpenBehavior::Download {
        return PdfNavigationDecision::Download;
    }
    PdfNavigationDecision::OpenInViewer
}

/// معاملات رابط عارض Chromium (`#page=2&zoom=150`):
/// تُقرأ وتُبنى بنفس الأسماء/المعاني، وتُحصر لقيم
/// آمنة. صفحة تبدأ من 1 كما الأصل.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PdfViewerParams {
    pub page: Option<u32>,
    /// نسبة مئوية (`zoom=150`) أو كلمة الأصل
    /// (`page-fit`/`page-width`/`page-height`).
    pub zoom: Option<String>,
    pub named_dest: Option<String>,
    pub toolbar: Option<bool>,
    /// `none`/`thumbs`/`bookmarks` كما الأصل.
    pub page_mode: Option<String>,
}

const MAX_PAGE: u32 = 1_000_000;

impl PdfViewerParams {
    pub fn parse_fragment(fragment: &str) -> Self {
        let mut params = PdfViewerParams::default();
        for pair in fragment.trim_start_matches('#').split('&') {
            let Some((key, value)) = pair.split_once('=') else {
                continue;
            };
            let value = value.trim();
            match key.trim().to_ascii_lowercase().as_str() {
                "page" => {
                    if let Ok(page) = value.parse::<u32>() {
                        if (1..=MAX_PAGE).contains(&page) {
                            params.page = Some(page);
                        }
                    }
                }
                "zoom" => {
                    let valid_number = value
                        .parse::<u32>()
                        .map(|z| (10..=1000).contains(&z))
                        .unwrap_or(false);
                    if valid_number || matches!(value, "page-fit" | "page-width" | "page-height") {
                        params.zoom = Some(value.to_string());
                    }
                }
                "nameddest" => {
                    // وجهة مسماة داخل المستند: نص محدود
                    // بلا تحكم/فراغات تكسر الرابط.
                    if !value.is_empty()
                        && value.len() <= 256
                        && !value.chars().any(|c| c.is_control() || c.is_whitespace())
                    {
                        params.named_dest = Some(value.to_string());
                    }
                }
                "toolbar" => {
                    params.toolbar = match value {
                        "0" => Some(false),
                        "1" => Some(true),
                        _ => None,
                    };
                }
                "pagemode" => {
                    if matches!(value, "none" | "thumbs" | "bookmarks") {
                        params.page_mode = Some(value.to_string());
                    }
                }
                _ => {}
            }
        }
        params
    }

    pub fn to_fragment(&self) -> String {
        let mut parts: Vec<String> = Vec::new();
        if let Some(page) = self.page {
            parts.push(format!("page={page}"));
        }
        if let Some(zoom) = &self.zoom {
            parts.push(format!("zoom={zoom}"));
        }
        if let Some(dest) = &self.named_dest {
            parts.push(format!("nameddest={dest}"));
        }
        if let Some(toolbar) = self.toolbar {
            parts.push(format!("toolbar={}", toolbar as u8));
        }
        if let Some(mode) = &self.page_mode {
            parts.push(format!("pagemode={mode}"));
        }
        parts.join("&")
    }

    /// رابط تنقل لصفحة بعينها مع الحفاظ على بقية
    /// معاملات العارض وإسقاط أي جزء سابق.
    pub fn url_for_page(&self, url: &str, page: u32) -> String {
        let base = url.split('#').next().unwrap_or(url);
        let mut next = self.clone();
        next.page = Some(page.clamp(1, MAX_PAGE));
        format!("{base}#{}", next.to_fragment())
    }
}

/// حالة بحث العارض (Ctrl+F): عدد مطابقات وموضع نشط
/// يبدأ من 1، والتنقل يلف كما الأصل. العدّ نفسه من
/// محرك العارض (`CefFindHandler`)؛ هنا الحالة فقط.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PdfFindState {
    pub query: String,
    pub count: u32,
    /// 0 = لا مطابقة نشطة بعد.
    pub active_ordinal: u32,
}

impl PdfFindState {
    pub fn new(query: &str) -> Self {
        PdfFindState {
            query: query.to_string(),
            count: 0,
            active_ordinal: 0,
        }
    }

    pub fn on_result(&mut self, count: u32, active_ordinal: u32) {
        self.count = count;
        self.active_ordinal = if count == 0 {
            0
        } else {
            active_ordinal.clamp(1, count)
        };
    }

    /// التالي/السابق مع اللف؛ `None` بلا مطابقات.
    pub fn next_match(&mut self) -> Option<u32> {
        if self.count == 0 {
            return None;
        }
        self.active_ordinal = if self.active_ordinal >= self.count {
            1
        } else {
            self.active_ordinal + 1
        };
        Some(self.active_ordinal)
    }

    pub fn previous_match(&mut self) -> Option<u32> {
        if self.count == 0 {
            return None;
        }
        self.active_ordinal = if self.active_ordinal <= 1 {
            self.count
        } else {
            self.active_ordinal - 1
        };
        Some(self.active_ordinal)
    }
}

/// فعل طباعة/تنزيل من داخل العارض بمعاني الأصل:
/// Ctrl+P يطبع المستند نفسه (لا صفحة ويب)، وزر
/// التنزيل ينزّل الأصل كما هو. حفظ Drive غائب في
/// Brave أصلًا فلا فعل له هنا.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PdfViewerAction {
    ViewDocument,
    PrintDocument,
    DownloadOriginal,
    SaveAsPdfCopy,
}

impl PdfViewerAction {
    pub fn label(self) -> &'static str {
        match self {
            PdfViewerAction::ViewDocument => "view-document",
            PdfViewerAction::PrintDocument => "print-document",
            PdfViewerAction::DownloadOriginal => "download-original",
            PdfViewerAction::SaveAsPdfCopy => "save-as-pdf-copy",
        }
    }
}

/// تعطيلات Brave الصريحة وحدّها عندنا: اسم الميزة في
/// الأصل وسبب غيابها، حتى لا تُقرأ سهوًا ولا تُستبدل
/// بخدمة Google/Brave (SPEC بند 25).
pub const BRAVE_DISABLED_PDF_FEATURES: &[(&str, &str)] = &[
    (
        "kPdfSaveToDrive",
        "defect-pdf-save-to-drive-disabled-in-brave-needs-own-service",
    ),
    (
        "kPdfSaveToDriveSurvey",
        "defect-pdf-save-to-drive-disabled-in-brave-needs-own-service",
    ),
    (
        "kPdfInfoBar",
        "defect-pdf-default-viewer-infobar-disabled-in-brave",
    ),
    (
        "kIPHPdfInkSignaturesFeature",
        "defect-pdf-ink-signature-promo-disabled-in-brave",
    ),
];

// ---------- TEAM14: دمج المضيف الرئيسي، فشل مغلق ----------
//
// TEAM12 أثبت العارض الحقيقي في مضيف معزول، وTEAM12-
// INTEGRATION وصله بالمضيف الرئيسي (pref + إعداد ثنائي
// + بلا disable-extensions). ما كان ناقصًا: هذا القرار
// النقي نفسه لم يكن موصولًا بالمضيف إطلاقًا (لا FFI له
// إلا سلوك الفتح)، فحظر المخططات وحسم MIME ولف البحث
// وتنقل الصفحات كانت اختبارات بلا مستهلك. ما يلي هو
// سطح القرار الواحد الذي يستدعيه المضيف الرئيسي عبر
// `ffi.rs` (`onyx_pdf_*`)، بقاعدة واحدة: أي مدخل فاسد/
// متجاوز حد/محمي بلا ترخيص = رفض صريح يلغي المضيف
// عنده الفعل، لا فتح ولا تنزيل ولا طباعة صامتة.

/// حدود مدخلات المضيف: فوقها رفض، لا قصّ صامت.
pub const MAX_PDF_URL_BYTES: usize = 32 * 1024;
pub const MAX_PDF_HEADER_BYTES: usize = 1024;
pub const MAX_PDF_FIND_QUERY_CHARS: usize = 1024;
/// سقف حالات بحث حية (تبويب لكل حالة) عند حد FFI.
pub const MAX_PDF_FIND_SESSIONS: usize = 256;

fn pdf_url_input_valid(url: &str) -> bool {
    !url.is_empty()
        && url.len() <= MAX_PDF_URL_BYTES
        && !url.chars().any(|c| c.is_control() || c == ' ')
}

/// قرار موحّد لاستجابة/تنقل عند المضيف الرئيسي،
/// بأكواد FFI ثابتة لا تتغير (`code`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PdfHostDecision {
    OpenInViewer,
    Download,
    BlockedScheme,
    /// ليست PDF أصلًا بنوع المحتوى: المضيف يكمل
    /// مساره العادي، لا قرار PDF هنا.
    NotPdf,
    /// مدخل فاسد/متجاوز حد: فشل مغلق، المضيف يلغي.
    InvalidInput,
}

impl PdfHostDecision {
    pub fn code(self) -> i32 {
        match self {
            PdfHostDecision::OpenInViewer => 0,
            PdfHostDecision::Download => 1,
            PdfHostDecision::BlockedScheme => 2,
            PdfHostDecision::NotPdf => 3,
            PdfHostDecision::InvalidInput => -1,
        }
    }

    pub fn reason(self) -> &'static str {
        match self {
            PdfHostDecision::OpenInViewer => "pdf-open-in-viewer-default",
            PdfHostDecision::Download => "pdf-download",
            PdfHostDecision::BlockedScheme => "pdf-scheme-blocked",
            PdfHostDecision::NotPdf => "pdf-not-pdf-mime",
            PdfHostDecision::InvalidInput => "pdf-input-invalid-fail-closed",
        }
    }

    /// هل يجب على المضيف إلغاء الفعل (لا فتح/تنزيل)؟
    pub fn fail_closed(self) -> bool {
        matches!(
            self,
            PdfHostDecision::BlockedScheme | PdfHostDecision::InvalidInput
        )
    }
}

/// حسم استجابة كاملة: صلاحية مدخل، ثم MIME وحده
/// يحسم أنها PDF، ثم ترتيب الأصل (attachment ثم
/// إعداد المستخدم ثم العارض). نوع محتوى فارغ/متجاوز
/// حد مع رابط PDF المظهر لا يُخمَّن: `NotPdf` إن كان
/// النوع صالحًا وغير PDF، و`InvalidInput` إن تجاوز
/// الحد أو حمل تحكمًا.
pub fn decide_pdf_response(
    behavior: PdfOpenBehavior,
    url: &str,
    content_type: &str,
    content_disposition: &str,
) -> PdfHostDecision {
    if !pdf_url_input_valid(url)
        || content_type.len() > MAX_PDF_HEADER_BYTES
        || content_disposition.len() > MAX_PDF_HEADER_BYTES
        || content_type.chars().any(|c| c.is_control())
        || content_disposition.chars().any(|c| c.is_control())
    {
        return PdfHostDecision::InvalidInput;
    }
    if !is_pdf_mime(content_type) {
        return PdfHostDecision::NotPdf;
    }
    match decide_pdf_navigation(behavior, url, content_disposition) {
        PdfNavigationDecision::OpenInViewer => PdfHostDecision::OpenInViewer,
        PdfNavigationDecision::Download => PdfHostDecision::Download,
        PdfNavigationDecision::BlockedScheme => PdfHostDecision::BlockedScheme,
    }
}

/// بوابة فعل داخل العارض (عرض/طباعة/تنزيل/حفظ نسخة).
/// `requires_unlicensed_drm`: المستند محمي بنظام DRM
/// لا ترخيص عندنا له (لا Widevine ولا غيره بلا
/// ترخيص) — كل فعل مغلق بما فيه العرض، ولا محاولة
/// فك/تجاوز. كلمة مرور مستند عادية ليست DRM: العارض
/// نفسه يطلبها، فلا تُمرَّر هنا.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PdfActionDecision {
    Allowed,
    BlockedScheme,
    BlockedUnlicensedDrm,
    InvalidInput,
}

impl PdfActionDecision {
    pub fn code(self) -> i32 {
        match self {
            PdfActionDecision::Allowed => 0,
            PdfActionDecision::BlockedScheme => 2,
            PdfActionDecision::BlockedUnlicensedDrm => 4,
            PdfActionDecision::InvalidInput => -1,
        }
    }

    pub fn reason(self) -> &'static str {
        match self {
            PdfActionDecision::Allowed => "pdf-action-allowed",
            PdfActionDecision::BlockedScheme => "pdf-scheme-blocked",
            PdfActionDecision::BlockedUnlicensedDrm => "defect-pdf-drm-unlicensed-fail-closed",
            PdfActionDecision::InvalidInput => "pdf-input-invalid-fail-closed",
        }
    }
}

pub fn decide_pdf_action(
    _action: PdfViewerAction,
    url: &str,
    requires_unlicensed_drm: bool,
) -> PdfActionDecision {
    if !pdf_url_input_valid(url) {
        return PdfActionDecision::InvalidInput;
    }
    if requires_unlicensed_drm {
        return PdfActionDecision::BlockedUnlicensedDrm;
    }
    if !pdf_scheme_openable(url) {
        return PdfActionDecision::BlockedScheme;
    }
    PdfActionDecision::Allowed
}

/// بوابة طباعة مستند PDF: طباعة قبل جاهزية مكوّن
/// العارض تطبع هيكله الداكن لا المستند (مثبت حيًا
/// TEAM14: PrintToPDF عند تحميل+800ms في المضيف
/// الرئيسي أنتج 1086 بايت مستطيلات بلا نص، بينما
/// المضيف المعزول بعد انتظار الجاهزية أنتج المستند
/// 26119 بايت TEAM12). غير الجاهز = رفض صريح
/// يعيد المضيف عنده المحاولة بعد الجاهزية، لا ملف
/// فارغ يُقدَّم كطباعة ناجحة.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PdfPrintDecision {
    Allowed,
    BlockedViewerNotReady,
    BlockedUnlicensedDrm,
    BlockedScheme,
    InvalidInput,
}

impl PdfPrintDecision {
    pub fn code(self) -> i32 {
        match self {
            PdfPrintDecision::Allowed => 0,
            PdfPrintDecision::BlockedScheme => 2,
            PdfPrintDecision::BlockedUnlicensedDrm => 4,
            PdfPrintDecision::BlockedViewerNotReady => 5,
            PdfPrintDecision::InvalidInput => -1,
        }
    }

    pub fn reason(self) -> &'static str {
        match self {
            PdfPrintDecision::Allowed => "pdf-print-allowed",
            PdfPrintDecision::BlockedViewerNotReady => "defect-pdf-print-before-viewer-ready",
            PdfPrintDecision::BlockedUnlicensedDrm => "defect-pdf-drm-unlicensed-fail-closed",
            PdfPrintDecision::BlockedScheme => "pdf-scheme-blocked",
            PdfPrintDecision::InvalidInput => "pdf-input-invalid-fail-closed",
        }
    }
}

pub fn decide_pdf_print(
    url: &str,
    viewer_ready: bool,
    requires_unlicensed_drm: bool,
) -> PdfPrintDecision {
    match decide_pdf_action(PdfViewerAction::PrintDocument, url, requires_unlicensed_drm) {
        PdfActionDecision::Allowed => {
            if viewer_ready {
                PdfPrintDecision::Allowed
            } else {
                PdfPrintDecision::BlockedViewerNotReady
            }
        }
        PdfActionDecision::BlockedScheme => PdfPrintDecision::BlockedScheme,
        PdfActionDecision::BlockedUnlicensedDrm => PdfPrintDecision::BlockedUnlicensedDrm,
        PdfActionDecision::InvalidInput => PdfPrintDecision::InvalidInput,
    }
}

/// تنقل صفحات مضبوط بحدود المستند: `total_pages=0`
/// يعني مجهولًا فلا تنقل محسوبًا (أدوات العارض
/// نفسه تحكم)، وخارج الحد `None` لا التفاف ولا حصر
/// صامت لصفحة لم يطلبها المستخدم.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PdfPageNav {
    pub page: u32,
    pub total_pages: u32,
}

impl PdfPageNav {
    pub fn new(page: u32, total_pages: u32) -> Option<Self> {
        if page == 0 || page > MAX_PAGE || total_pages > MAX_PAGE {
            return None;
        }
        if total_pages != 0 && page > total_pages {
            return None;
        }
        Some(PdfPageNav { page, total_pages })
    }

    pub fn goto(self, page: u32) -> Option<Self> {
        PdfPageNav::new(page, self.total_pages)
    }

    pub fn next(self) -> Option<Self> {
        if self.total_pages == 0 || self.page >= self.total_pages {
            return None;
        }
        self.goto(self.page + 1)
    }

    pub fn previous(self) -> Option<Self> {
        if self.page <= 1 {
            return None;
        }
        self.goto(self.page - 1)
    }

    /// رابط الصفحة الهدف بمعاملات العارض الحالية.
    /// تنبيه مثبت TEAM12: تغيير `#page=` على مستند
    /// مفتوح بـLoadURL وحده لا يحرّك المكوّن؛ المضيف
    /// يستعمل هذا عند تنقل جديد/إعادة تحميل، وداخل
    /// المستند المفتوح التنقل بأدوات العارض نفسه.
    pub fn url_for(self, url: &str, params: &PdfViewerParams) -> Option<String> {
        if !pdf_url_input_valid(url) || !pdf_scheme_openable(url) {
            return None;
        }
        Some(params.url_for_page(url, self.page))
    }
}

impl PdfFindState {
    /// إنشاء مضبوط: استعلام فارغ/متجاوز حد/بتحكم
    /// يُرفض كله، لا يُقصّ ولا يُبحث بنص غير المطلوب.
    pub fn checked(query: &str) -> Option<Self> {
        if query.is_empty()
            || query.chars().count() > MAX_PDF_FIND_QUERY_CHARS
            || query.chars().any(|c| c.is_control())
        {
            return None;
        }
        Some(PdfFindState::new(query))
    }
}

/// عقد مفاتيح إقلاع المضيف الرئيسي ليعيش العارض:
/// `disable-extensions` يقتل مكوّن العارض (مثبت
/// TEAM12)، وتعطيلات Drive من Brave يجب أن تصل
/// `disable-features` فعلًا لا أن تُنسى عند إعادة
/// كتابة سطر المفاتيح.
pub const PDF_FORBIDDEN_HOST_SWITCHES: &[&str] = &["disable-extensions"];
pub const PDF_DISABLED_FEATURE_SWITCH: &str = "PdfSaveToDrive,PdfSaveToDriveSurvey";

/// فحص مفاتيح بصيغة `name` أو `name=value`:
/// `Ok` أو اسم عيب صريح يسجّله المضيف ويفشل عنده
/// مغلقًا (لا إقلاع بعارض ميت صامتًا).
pub fn pdf_host_switches_ok<'a, I>(switches: I) -> Result<(), &'static str>
where
    I: IntoIterator<Item = &'a str>,
{
    let mut drive_disabled = false;
    for switch in switches {
        let (name, value) = match switch.split_once('=') {
            Some((name, value)) => (name.trim(), value),
            None => (switch.trim(), ""),
        };
        if PDF_FORBIDDEN_HOST_SWITCHES.contains(&name) {
            return Err("defect-pdf-host-disable-extensions-kills-viewer");
        }
        if name == "disable-features" {
            let features: Vec<&str> = value.split(',').map(|f| f.trim()).collect();
            if features.contains(&"PdfSaveToDrive") && features.contains(&"PdfSaveToDriveSurvey") {
                drive_disabled = true;
            }
        }
    }
    if !drive_disabled {
        return Err("defect-pdf-host-drive-features-not-disabled");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_is_open_in_browser_like_brave() {
        let behavior = PdfOpenBehavior::default();
        assert_eq!(behavior, PdfOpenBehavior::OpenInBrowser);
        assert!(!behavior.always_open_externally());
        assert_eq!(
            PdfOpenBehavior::from_always_open_externally(true),
            PdfOpenBehavior::Download
        );
        assert_eq!(
            decide_pdf_navigation(behavior, "https://a.test/d.pdf", ""),
            PdfNavigationDecision::OpenInViewer
        );
        assert_eq!(
            decide_pdf_navigation(behavior, "file:///tmp/d.pdf", ""),
            PdfNavigationDecision::OpenInViewer
        );
    }

    #[test]
    fn download_setting_and_attachment_win() {
        assert_eq!(
            decide_pdf_navigation(PdfOpenBehavior::Download, "https://a.test/d.pdf", ""),
            PdfNavigationDecision::Download
        );
        // attachment ينزّل حتى مع افتراضي الفتح.
        assert_eq!(
            decide_pdf_navigation(
                PdfOpenBehavior::OpenInBrowser,
                "https://a.test/d.pdf",
                "Attachment; filename=\"d.pdf\""
            ),
            PdfNavigationDecision::Download
        );
        assert!(!disposition_is_attachment("inline; filename=d.pdf"));
    }

    #[test]
    fn blocked_schemes_never_open_or_download_silently() {
        for url in [
            "data:application/pdf;base64,AAAA",
            "javascript:alert(1)",
            "chrome://pdf",
            "",
        ] {
            assert_eq!(
                decide_pdf_navigation(PdfOpenBehavior::OpenInBrowser, url, ""),
                PdfNavigationDecision::BlockedScheme,
                "{url}"
            );
        }
        assert!(pdf_scheme_openable("blob:https://a.test/123"));
    }

    #[test]
    fn mime_decides_not_extension() {
        assert!(is_pdf_mime("application/pdf"));
        assert!(is_pdf_mime("Text/PDF; charset=binary"));
        assert!(!is_pdf_mime("application/pdfx"));
        assert!(!is_pdf_mime("text/html"));
    }

    #[test]
    fn profile_round_trip_and_garbage_is_default() {
        assert_eq!(
            PdfOpenBehavior::parse_profile("onyx.gates.pdf_open_behavior=download\n"),
            PdfOpenBehavior::Download
        );
        assert_eq!(
            PdfOpenBehavior::parse_profile("onyx.gates.pdf_open_behavior=banana\n"),
            PdfOpenBehavior::OpenInBrowser
        );
        assert_eq!(
            PdfOpenBehavior::parse_profile(""),
            PdfOpenBehavior::OpenInBrowser
        );
        assert_eq!(
            PdfOpenBehavior::Download.profile_line(),
            "onyx.gates.pdf_open_behavior=download"
        );
    }

    #[test]
    fn viewer_params_parse_clamp_and_rebuild() {
        let params = PdfViewerParams::parse_fragment("#page=2&zoom=150&toolbar=0&pagemode=thumbs");
        assert_eq!(params.page, Some(2));
        assert_eq!(params.zoom.as_deref(), Some("150"));
        assert_eq!(params.toolbar, Some(false));
        assert_eq!(
            params.url_for_page("https://a.test/d.pdf#page=9", 3),
            "https://a.test/d.pdf#page=3&zoom=150&toolbar=0&pagemode=thumbs"
        );
        // فاسد/خارج حد يُسقط وحده.
        let bad = PdfViewerParams::parse_fragment("#page=0&zoom=99999&nameddest=a b&pagemode=evil");
        assert_eq!(bad, PdfViewerParams::default());
        let fit = PdfViewerParams::parse_fragment("#zoom=page-fit&nameddest=chap1");
        assert_eq!(fit.zoom.as_deref(), Some("page-fit"));
        assert_eq!(fit.named_dest.as_deref(), Some("chap1"));
    }

    #[test]
    fn find_state_wraps_like_viewer() {
        let mut find = PdfFindState::new("onyx");
        assert_eq!(find.next_match(), None);
        find.on_result(3, 1);
        assert_eq!(find.next_match(), Some(2));
        assert_eq!(find.next_match(), Some(3));
        assert_eq!(find.next_match(), Some(1));
        assert_eq!(find.previous_match(), Some(3));
        find.on_result(0, 5);
        assert_eq!(find.active_ordinal, 0);
    }

    #[test]
    fn brave_disabled_features_are_named() {
        assert_eq!(BRAVE_DISABLED_PDF_FEATURES.len(), 4);
        assert!(BRAVE_DISABLED_PDF_FEATURES
            .iter()
            .all(|(_, defect)| defect.starts_with("defect-pdf-")));
    }

    #[test]
    fn team14_response_decision_mime_then_setting_then_attachment() {
        use PdfHostDecision::*;
        let open = PdfOpenBehavior::OpenInBrowser;
        assert_eq!(
            decide_pdf_response(open, "https://a.test/x", "application/pdf", ""),
            OpenInViewer
        );
        assert_eq!(
            decide_pdf_response(
                PdfOpenBehavior::Download,
                "https://a.test/x",
                "application/pdf",
                ""
            ),
            Download
        );
        assert_eq!(
            decide_pdf_response(
                open,
                "https://a.test/x.pdf",
                "application/pdf",
                "attachment; filename=x.pdf"
            ),
            Download
        );
        // امتداد .pdf بنوع HTML ليس PDF: مسار عادي.
        assert_eq!(
            decide_pdf_response(open, "https://a.test/x.pdf", "text/html", ""),
            NotPdf
        );
        assert_eq!(NotPdf.code(), 3);
        assert!(!NotPdf.fail_closed());
    }

    #[test]
    fn team14_invalid_and_blocked_inputs_fail_closed() {
        use PdfHostDecision::*;
        let open = PdfOpenBehavior::OpenInBrowser;
        for (url, ct, cd) in [
            ("", "application/pdf", ""),
            ("https://a.test/a b.pdf", "application/pdf", ""),
            ("https://a.test/\u{1}.pdf", "application/pdf", ""),
            ("data:application/pdf;base64,AAAA", "application/pdf", ""),
            ("javascript:alert(1)", "application/pdf", ""),
        ] {
            let d = decide_pdf_response(open, url, ct, cd);
            assert!(d.fail_closed(), "{url} -> {d:?}");
        }
        let long_url = format!("https://a.test/{}", "a".repeat(MAX_PDF_URL_BYTES));
        assert_eq!(
            decide_pdf_response(open, &long_url, "application/pdf", ""),
            InvalidInput
        );
        let long_header = "a".repeat(MAX_PDF_HEADER_BYTES + 1);
        assert_eq!(
            decide_pdf_response(open, "https://a.test/x", &long_header, ""),
            InvalidInput
        );
        assert_eq!(InvalidInput.code(), -1);
        assert_eq!(BlockedScheme.code(), 2);
    }

    #[test]
    fn team14_unlicensed_drm_blocks_every_action() {
        for action in [
            PdfViewerAction::ViewDocument,
            PdfViewerAction::PrintDocument,
            PdfViewerAction::DownloadOriginal,
            PdfViewerAction::SaveAsPdfCopy,
        ] {
            let d = decide_pdf_action(action, "https://a.test/x.pdf", true);
            assert_eq!(d, PdfActionDecision::BlockedUnlicensedDrm);
            assert_eq!(d.code(), 4);
            assert!(d.reason().starts_with("defect-pdf-drm-"));
            assert_eq!(
                decide_pdf_action(action, "https://a.test/x.pdf", false),
                PdfActionDecision::Allowed
            );
        }
        assert_eq!(
            decide_pdf_action(PdfViewerAction::PrintDocument, "data:,x", false),
            PdfActionDecision::BlockedScheme
        );
        assert_eq!(
            decide_pdf_action(PdfViewerAction::PrintDocument, "", false),
            PdfActionDecision::InvalidInput
        );
    }

    #[test]
    fn team14_print_before_viewer_ready_is_blocked() {
        assert_eq!(
            decide_pdf_print("https://a.test/x.pdf", false, false),
            PdfPrintDecision::BlockedViewerNotReady
        );
        assert_eq!(PdfPrintDecision::BlockedViewerNotReady.code(), 5);
        assert_eq!(
            decide_pdf_print("https://a.test/x.pdf", true, false),
            PdfPrintDecision::Allowed
        );
        // DRM يغلب الجاهزية.
        assert_eq!(
            decide_pdf_print("https://a.test/x.pdf", true, true),
            PdfPrintDecision::BlockedUnlicensedDrm
        );
    }

    #[test]
    fn team14_page_nav_bounds_without_wrap_or_clamp() {
        let nav = PdfPageNav::new(2, 3).unwrap();
        assert_eq!(nav.next().unwrap().page, 3);
        assert_eq!(nav.next().unwrap().next(), None);
        assert_eq!(nav.previous().unwrap().page, 1);
        assert_eq!(nav.previous().unwrap().previous(), None);
        assert_eq!(nav.goto(4), None);
        assert_eq!(nav.goto(0), None);
        assert_eq!(PdfPageNav::new(1, 0).unwrap().next(), None);
        assert_eq!(PdfPageNav::new(0, 3), None);
        assert_eq!(PdfPageNav::new(4, 3), None);
        let params = PdfViewerParams::parse_fragment("#zoom=page-fit");
        assert_eq!(
            nav.url_for("https://a.test/x.pdf#page=1", &params).unwrap(),
            "https://a.test/x.pdf#page=2&zoom=page-fit"
        );
        assert_eq!(nav.url_for("data:,x", &params), None);
    }

    #[test]
    fn team14_find_query_checked_not_truncated() {
        assert!(PdfFindState::checked("onyx").is_some());
        assert!(PdfFindState::checked("").is_none());
        assert!(PdfFindState::checked("a\u{2}b").is_none());
        assert!(PdfFindState::checked(&"a".repeat(MAX_PDF_FIND_QUERY_CHARS)).is_some());
        assert!(PdfFindState::checked(&"a".repeat(MAX_PDF_FIND_QUERY_CHARS + 1)).is_none());
    }

    #[test]
    fn team14_host_switch_contract() {
        assert!(pdf_host_switches_ok([
            "use-angle=swiftshader",
            "disable-features=HttpsFirstMode,PdfSaveToDrive,PdfSaveToDriveSurvey",
        ])
        .is_ok());
        assert_eq!(
            pdf_host_switches_ok([
                "disable-extensions",
                "disable-features=PdfSaveToDrive,PdfSaveToDriveSurvey",
            ]),
            Err("defect-pdf-host-disable-extensions-kills-viewer")
        );
        assert_eq!(
            pdf_host_switches_ok(["disable-features=HttpsFirstMode"]),
            Err("defect-pdf-host-drive-features-not-disabled")
        );
        assert_eq!(
            pdf_host_switches_ok([] as [&str; 0]),
            Err("defect-pdf-host-drive-features-not-disabled")
        );
    }
}
