// Copyright (c) 2024 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! ترجمة حرفية لـ`services/printing/public/mojom/
//! pdf_to_bitmap_converter.mojom` من brave-core (MPL 2.0)،
//! commit `94b90e57081f23ad4fed2e803cd5f06a5708a85b`
//! (1.104.1)، وقائمتا `services/printing/public/mojom/
//! sources.gni` (المصدر وتبعية `//skia/public/mojom`).
//! وحدة mojom الأصلية `printing.mojom` وتستورد
//! `mojo/public/mojom/base/shared_memory.mojom` و
//! `skia/public/mojom/bitmap.mojom` و
//! `ui/gfx/geometry/mojom/geometry.mojom`.
//!
//! نقل mojo والذاكرة المشتركة وتمثيل `BitmapN32` على
//! السلك عند حد الربط بـChromium (MEDIA-08)؛ هنا الواجهة
//! بأسماء الأصل ودلالة الردود: `uint32?` يقابله
//! `Option<u32>`، و`skia.mojom.BitmapN32?` يقابله
//! [`Bitmap`] التي يعيد تنفيذ الأصل فارغةً منها في فروع
//! الفشل (انظر [`crate::pdf_to_bitmap_converter`]).

use crate::bounds::{Bitmap, ReadOnlySharedMemoryRegion};

/// يقابل واجهة mojom `PdfToBitmapConverter` في
/// `pdf_to_bitmap_converter.mojom`.
pub trait PdfToBitmapConverterMojom {
    /// يقابل `GetPdfPageCount(ReadOnlySharedMemoryRegion
    /// pdf_region) => (uint32? page_count)`.
    fn get_pdf_page_count(&mut self, pdf_region: ReadOnlySharedMemoryRegion<'_>) -> Option<u32>;

    /// يقابل `GetBitmap(ReadOnlySharedMemoryRegion
    /// pdf_region, uint32 page_index) =>
    /// (skia.mojom.BitmapN32? bitmap)`.
    fn get_bitmap(&mut self, pdf_region: ReadOnlySharedMemoryRegion<'_>, page_index: u32)
        -> Bitmap;

    /// يقابل `SetUseSkiaRendererPolicy(bool use_skia)`.
    /// تعليق الأصل كما هو: «Sets the status for enterprise
    /// policy `kPdfUseSkiaRendererEnabled`. It should be
    /// called immediately once `mojom::PdfToBitmapConverter`
    /// remote is bound and only when this policy is
    /// managed.» جانب المستدعي وسياسة المؤسسات عند حد
    /// الربط (MEDIA-08).
    fn set_use_skia_renderer_policy(&mut self, use_skia: bool);
}
