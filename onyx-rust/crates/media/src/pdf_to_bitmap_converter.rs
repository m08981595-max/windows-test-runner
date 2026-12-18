// Copyright (c) 2024 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! ترجمة حرفية لـ`services/printing/
//! pdf_to_bitmap_converter.h` و`.cc` من brave-core
//! (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! وقائمتا `services/printing/sources.gni` (المصدران
//! وتبعيتا `//components/discardable_memory/client` و
//! `//printing:printing_base`) و`services/printing/DEPS`
//! (سماح `+pdf` و`+printing` و`+third_party/skia/include`
//! و`+ui/gfx/geometry`).
//!
//! تعليق الترويسة كما الأصل: «Implements mojom interface
//! for generating images for each PDF pages. The PDF file
//! needs to be read and stored in a shared memory region.»
//! والأصل غير قابل للنسخ في namespace `printing`.
//!
//! حدود Chromium بأسماء الأصل بلا تنفيذ مخترع:
//! `chrome_pdf::GetPDFDocInfo` و`GetPDFPageSizeByIndex` و
//! `RenderPDFPageToBitmap` و`SetUseSkiaRendererPolicy`
//! (`pdf/pdf.h`، محرك PDFium/عارض Skia) و`SkBitmap::
//! tryAllocPixels` خلف [`ChromePdf`]، و`DLOG(ERROR)` خلف
//! [`ErrorLog`] بنصوص الأصل حرفيًا. لا محرك PDF مخترع
//! هنا (MEDIA-08). أخطاء التشغيل العادية (خريطة فاسدة،
//! PDF غير صالح، فشل تخصيص/رسم) تعيد `nullopt`/bitmap
//! فارغة كما الأصل ولا إيقاف فوري فيها (بند 19).

use crate::bounds::{
    Bitmap, ErrorLog, ReadOnlySharedMemoryRegion, Size, SizeF, K_DEFAULT_PDF_DPI, K_POINTS_PER_INCH,
};
use crate::pdf_to_bitmap_converter_mojom::PdfToBitmapConverterMojom;

/// يقابل `chrome_pdf::RenderDeviceType` بقدر ما يستعمله
/// الأصل: `kDisplay`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RenderDeviceType {
    /// `chrome_pdf::RenderDeviceType::kDisplay`.
    Display,
}

/// يقابل `chrome_pdf::RenderOptions` بحقولها التي يضبطها
/// الأصل في `GetBitmap` حرفيًا.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RenderOptions {
    /// `.stretch_to_bounds = false`.
    pub stretch_to_bounds: bool,
    /// `.keep_aspect_ratio = true`.
    pub keep_aspect_ratio: bool,
    /// `.autorotate = false`.
    pub autorotate: bool,
    /// `.use_color = true`.
    pub use_color: bool,
    /// `.render_device_type = RenderDeviceType::kDisplay`.
    pub render_device_type: RenderDeviceType,
}

/// حد `chrome_pdf` وSkia بأسماء الأصل بقدر ما يستعمله
/// المحوّل. التنفيذ الحقيقي (PDFium وعارض Skia وتخصيص
/// البكسلات) عند حد الربط بـChromium (MEDIA-08).
pub trait ChromePdf {
    /// يقابل `chrome_pdf::GetPDFDocInfo(pdf_buffer,
    /// &page_count, nullptr)`: `Some(page_count)` عند
    /// النجاح و`None` عند الفشل.
    fn get_pdf_doc_info(&mut self, pdf_buffer: &[u8]) -> Option<i32>;

    /// يقابل `chrome_pdf::GetPDFPageSizeByIndex(pdf_buffer,
    /// page_index)`: حجم الصفحة الأصلي بالنقاط.
    fn get_pdf_page_size_by_index(&mut self, pdf_buffer: &[u8], page_index: u32) -> Option<SizeF>;

    /// يقابل `SkBitmap::tryAllocPixels(info,
    /// info.minRowBytes())` حيث info من
    /// `SkImageInfo::Make(width, height,
    /// kBGRA_8888_SkColorType, kOpaque_SkAlphaType)`
    /// (الثابتان [`crate::bounds::SK_BGRA_8888_COLOR_TYPE`]
    /// و[`crate::bounds::SK_OPAQUE_ALPHA_TYPE`]):
    /// `None` عند فشل التخصيص.
    fn try_alloc_bitmap(&mut self, size: Size) -> Option<Bitmap>;

    /// يقابل `chrome_pdf::RenderPDFPageToBitmap(pdf_buffer,
    /// page_index, bitmap.getPixels(), size, dpi, options)`:
    /// يكتب في بكسلات `bitmap` ويعيد نجاحه.
    fn render_pdf_page_to_bitmap(
        &mut self,
        pdf_buffer: &[u8],
        page_index: u32,
        bitmap: &mut Bitmap,
        size: Size,
        dpi: Size,
        options: RenderOptions,
    ) -> bool;

    /// يقابل `chrome_pdf::SetUseSkiaRendererPolicy(use_skia)`.
    fn set_use_skia_renderer_policy(&mut self, use_skia: bool);
}

/// يقابل `printing::PdfToBitmapConverter` في
/// `pdf_to_bitmap_converter.h`: منفّذ واجهة mojom فوق حد
/// [`ChromePdf`] وسجل أخطاء debug.
pub struct PdfToBitmapConverter<'a> {
    chrome_pdf: &'a mut dyn ChromePdf,
    error_log: &'a mut dyn ErrorLog,
}

impl<'a> PdfToBitmapConverter<'a> {
    /// يقابل المنشئ الافتراضي `PdfToBitmapConverter()`.
    pub fn new(chrome_pdf: &'a mut dyn ChromePdf, error_log: &'a mut dyn ErrorLog) -> Self {
        Self {
            chrome_pdf,
            error_log,
        }
    }

    /// يقابل `DLOG(ERROR) << message`: يُبث في بناءات
    /// debug فقط كما الأصل (مراجعة 7، R7-MEDIA-05: كان
    /// يُستدعى في release أيضًا).
    fn dlog_error(&mut self, message: &str) {
        #[cfg(debug_assertions)]
        self.error_log.dlog_error(message);
        #[cfg(not(debug_assertions))]
        let _ = (&self.error_log, message);
    }
}

impl PdfToBitmapConverterMojom for PdfToBitmapConverter<'_> {
    /// ترجمة `GetPdfPageCount` في `pdf_to_bitmap_converter.cc`
    /// بفروعها ونصوص `DLOG(ERROR)` حرفيًا. الأصل يمرّر
    /// `page_count` الصحيح كما هو إلى callback الـ`uint32?`.
    fn get_pdf_page_count(&mut self, pdf_region: ReadOnlySharedMemoryRegion<'_>) -> Option<u32> {
        let pdf_buffer = match pdf_region.map() {
            Some(buffer) => buffer,
            None => {
                self.dlog_error("Failed to decode memory map for PDF");
                return None;
            }
        };
        match self.chrome_pdf.get_pdf_doc_info(pdf_buffer) {
            Some(page_count) => Some(page_count as u32),
            None => {
                self.dlog_error("Failed to get PDF document info");
                None
            }
        }
    }

    /// ترجمة `GetBitmap` في `pdf_to_bitmap_converter.cc`
    /// بفروعها وترتيبها ونصوص `DLOG(ERROR)` حرفيًا: حجم
    /// الصفحة بالنقاط (النقطة 1/72 بوصة) يُكبَّر من 72
    /// إلى 300 dpi ويُسقَّف، وتُخصَّص bitmap بالحجم
    /// المكبَّر، ثم تُرسم الصفحة فيها بخيارات الأصل.
    /// كل فشل يعيد bitmap فارغة كما `SkBitmap()` في
    /// الأصل.
    fn get_bitmap(
        &mut self,
        pdf_region: ReadOnlySharedMemoryRegion<'_>,
        page_index: u32,
    ) -> Bitmap {
        let pdf_buffer = match pdf_region.map() {
            Some(buffer) => buffer,
            None => {
                self.dlog_error("Failed to decode memory map for PDF");
                return Bitmap::empty();
            }
        };

        // Get the original size of the PDF page in points.
        // Each point is 1/72 inch per
        // chrome_pdf::CalculatePosition and
        // printing::kPointsPerInch.
        let page_size = match self
            .chrome_pdf
            .get_pdf_page_size_by_index(pdf_buffer, page_index)
        {
            Some(size) => size,
            None => {
                self.dlog_error("Failed to get PDF page size");
                return Bitmap::empty();
            }
        };
        // Scale up the page size from 72 dpi to 300 dpi
        let size_300dpi = page_size.scale(K_DEFAULT_PDF_DPI as f32 / K_POINTS_PER_INCH as f32);
        let size = size_300dpi.to_ceiled_size();

        // Allocate a bitmap with the scaled up size so it
        // can fit in later rendered 300 dpi PDF page image.
        let mut bitmap = match self.chrome_pdf.try_alloc_bitmap(size) {
            Some(bitmap) => bitmap,
            None => {
                self.dlog_error("Failed to allocate bitmap pixels");
                return Bitmap::empty();
            }
        };

        // Convert PDF bytes into a bitmap
        let options = RenderOptions {
            stretch_to_bounds: false,
            keep_aspect_ratio: true,
            autorotate: false,
            use_color: true,
            render_device_type: RenderDeviceType::Display,
        };
        // Render the PDF page to a bitmap with 300 dpi with
        // scaled up size.
        if !self.chrome_pdf.render_pdf_page_to_bitmap(
            pdf_buffer,
            page_index,
            &mut bitmap,
            size,
            Size {
                width: K_DEFAULT_PDF_DPI,
                height: K_DEFAULT_PDF_DPI,
            },
            options,
        ) {
            self.dlog_error("Failed to render PDF buffer as bitmap image");
            return Bitmap::empty();
        }

        bitmap
    }

    /// ترجمة `SetUseSkiaRendererPolicy` في
    /// `pdf_to_bitmap_converter.cc`: تمرير مباشر إلى
    /// `chrome_pdf`.
    fn set_use_skia_renderer_policy(&mut self, use_skia: bool) {
        self.chrome_pdf.set_use_skia_renderer_policy(use_skia);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bounds::test_support::CollectingErrorLog;

    /// رسائل DLOG المتوقعة: في debug فقط كما الأصل
    /// (مراجعة 7، R7-MEDIA-05).
    fn expected_dlog(messages: &[&str]) -> Vec<String> {
        #[cfg(debug_assertions)]
        {
            messages.iter().map(|message| message.to_string()).collect()
        }
        #[cfg(not(debug_assertions))]
        {
            let _ = messages;
            Vec::new()
        }
    }

    /// بديل اختبار لحد chrome_pdf يتحكم في كل فرع ويسجّل
    /// وسائط الرسم.
    #[derive(Default)]
    struct FakeChromePdf {
        page_count: Option<i32>,
        page_size: Option<SizeF>,
        alloc_succeeds: bool,
        render_succeeds: bool,
        rendered: Option<(u32, Size, Size, RenderOptions)>,
        skia_policy: Option<bool>,
    }

    impl ChromePdf for FakeChromePdf {
        fn get_pdf_doc_info(&mut self, _pdf_buffer: &[u8]) -> Option<i32> {
            self.page_count
        }

        fn get_pdf_page_size_by_index(
            &mut self,
            _pdf_buffer: &[u8],
            _page_index: u32,
        ) -> Option<SizeF> {
            self.page_size
        }

        fn try_alloc_bitmap(&mut self, size: Size) -> Option<Bitmap> {
            if self.alloc_succeeds {
                Some(Bitmap {
                    width: size.width,
                    height: size.height,
                    pixels: vec![0; (size.width * size.height * 4) as usize],
                })
            } else {
                None
            }
        }

        fn render_pdf_page_to_bitmap(
            &mut self,
            _pdf_buffer: &[u8],
            page_index: u32,
            bitmap: &mut Bitmap,
            size: Size,
            dpi: Size,
            options: RenderOptions,
        ) -> bool {
            self.rendered = Some((page_index, size, dpi, options));
            if self.render_succeeds {
                bitmap.pixels.fill(0xFF);
            }
            self.render_succeeds
        }

        fn set_use_skia_renderer_policy(&mut self, use_skia: bool) {
            self.skia_policy = Some(use_skia);
        }
    }

    fn succeeding_fake() -> FakeChromePdf {
        FakeChromePdf {
            page_count: Some(3),
            // Letter: 612x792 نقطة.
            page_size: Some(SizeF {
                width: 612.0,
                height: 792.0,
            }),
            alloc_succeeds: true,
            render_succeeds: true,
            rendered: None,
            skia_policy: None,
        }
    }

    #[test]
    fn page_count_success_and_failures() {
        let pdf = b"%PDF-fake";
        let mut fake = succeeding_fake();
        let mut log = CollectingErrorLog::default();
        {
            let mut converter = PdfToBitmapConverter::new(&mut fake, &mut log);
            assert_eq!(
                converter.get_pdf_page_count(ReadOnlySharedMemoryRegion::from_bytes(pdf)),
                Some(3)
            );
        }
        assert!(log.messages.is_empty());

        // خريطة فاسدة: nullopt ونص DLOG كما الأصل.
        {
            let mut converter = PdfToBitmapConverter::new(&mut fake, &mut log);
            assert_eq!(
                converter.get_pdf_page_count(ReadOnlySharedMemoryRegion::invalid()),
                None
            );
        }
        assert_eq!(
            log.messages,
            expected_dlog(&["Failed to decode memory map for PDF"])
        );
    }

    #[test]
    fn page_count_doc_info_failure() {
        let mut fake = succeeding_fake();
        fake.page_count = None;
        let mut log = CollectingErrorLog::default();
        let mut converter = PdfToBitmapConverter::new(&mut fake, &mut log);
        assert_eq!(
            converter.get_pdf_page_count(ReadOnlySharedMemoryRegion::from_bytes(b"x")),
            None
        );
        assert_eq!(
            log.messages,
            expected_dlog(&["Failed to get PDF document info"])
        );
    }

    #[test]
    fn bitmap_scales_72_to_300_dpi_and_renders_with_original_options() {
        let mut fake = succeeding_fake();
        let mut log = CollectingErrorLog::default();
        let bitmap = {
            let mut converter = PdfToBitmapConverter::new(&mut fake, &mut log);
            converter.get_bitmap(ReadOnlySharedMemoryRegion::from_bytes(b"%PDF"), 1)
        };
        // 612x792 نقطة × 300/72 = 2550x3300 بكسل.
        assert_eq!(bitmap.width, 2550);
        assert_eq!(bitmap.height, 3300);
        assert!(bitmap.pixels.iter().all(|byte| *byte == 0xFF));
        assert!(log.messages.is_empty());
        assert_eq!(
            fake.rendered,
            Some((
                1,
                Size {
                    width: 2550,
                    height: 3300
                },
                Size {
                    width: 300,
                    height: 300
                },
                RenderOptions {
                    stretch_to_bounds: false,
                    keep_aspect_ratio: true,
                    autorotate: false,
                    use_color: true,
                    render_device_type: RenderDeviceType::Display,
                }
            ))
        );
    }

    #[test]
    fn bitmap_ceils_fractional_scaled_size() {
        let mut fake = succeeding_fake();
        fake.page_size = Some(SizeF {
            width: 100.0,
            height: 100.0,
        });
        let mut log = CollectingErrorLog::default();
        let mut converter = PdfToBitmapConverter::new(&mut fake, &mut log);
        let bitmap = converter.get_bitmap(ReadOnlySharedMemoryRegion::from_bytes(b"x"), 0);
        // 100 × 300/72 = 416.66… فسقفها 417 كما ToCeiledSize.
        assert_eq!(bitmap.width, 417);
        assert_eq!(bitmap.height, 417);
    }

    #[test]
    fn bitmap_failures_return_empty_with_original_log_texts() {
        // خريطة فاسدة.
        let mut fake = succeeding_fake();
        let mut log = CollectingErrorLog::default();
        let mut converter = PdfToBitmapConverter::new(&mut fake, &mut log);
        assert!(converter
            .get_bitmap(ReadOnlySharedMemoryRegion::invalid(), 0)
            .is_empty());
        assert_eq!(
            log.messages,
            expected_dlog(&["Failed to decode memory map for PDF"])
        );

        // لا حجم صفحة.
        let mut fake = succeeding_fake();
        fake.page_size = None;
        let mut log = CollectingErrorLog::default();
        let mut converter = PdfToBitmapConverter::new(&mut fake, &mut log);
        assert!(converter
            .get_bitmap(ReadOnlySharedMemoryRegion::from_bytes(b"x"), 9)
            .is_empty());
        assert_eq!(
            log.messages,
            expected_dlog(&["Failed to get PDF page size"])
        );

        // فشل تخصيص.
        let mut fake = succeeding_fake();
        fake.alloc_succeeds = false;
        let mut log = CollectingErrorLog::default();
        let mut converter = PdfToBitmapConverter::new(&mut fake, &mut log);
        assert!(converter
            .get_bitmap(ReadOnlySharedMemoryRegion::from_bytes(b"x"), 0)
            .is_empty());
        assert_eq!(
            log.messages,
            expected_dlog(&["Failed to allocate bitmap pixels"])
        );

        // فشل رسم.
        let mut fake = succeeding_fake();
        fake.render_succeeds = false;
        let mut log = CollectingErrorLog::default();
        let mut converter = PdfToBitmapConverter::new(&mut fake, &mut log);
        assert!(converter
            .get_bitmap(ReadOnlySharedMemoryRegion::from_bytes(b"x"), 0)
            .is_empty());
        assert_eq!(
            log.messages,
            expected_dlog(&["Failed to render PDF buffer as bitmap image"])
        );
    }

    #[test]
    fn skia_renderer_policy_forwards() {
        let mut fake = succeeding_fake();
        let mut log = CollectingErrorLog::default();
        {
            let mut converter = PdfToBitmapConverter::new(&mut fake, &mut log);
            converter.set_use_skia_renderer_policy(true);
        }
        assert_eq!(fake.skia_policy, Some(true));
    }

    #[test]
    fn printing_constants_are_72_and_300() {
        assert_eq!(K_POINTS_PER_INCH, 72);
        assert_eq!(K_DEFAULT_PDF_DPI, 300);
    }
}
