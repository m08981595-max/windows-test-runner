/* Copyright (c) 2021 The Brave Authors. All rights reserved.
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this file,
 * You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Features خاصة بـPlaylist — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفات:
//! - `components/playlist/core/common/features.h`
//! - `components/playlist/core/common/features.cc`
//!
//! لا اختبار أصلي لهذه الوحدة في اللقطة؛ اختبارات أسفل الملف
//! من عندنا على الافتراضيات وشروط المنصة كما هي.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `base::FeatureList` و`BASE_DECLARE_FEATURE` و
//!   `BASE_FEATURE` (Chromium `base/feature_list.h`، ليست في
//!   اللقطة): القيم الحالية (field trials وتجاوزات سطر
//!   الأوامر) لا تُقرأ هنا؛ المترجم هو التعريفان
//!   وافتراضياهما فقط، والقيمة الحالية تصل عند حد الربط
//!   (انظر حد `FeatureList` في وحدة `utils`).
//! - الـfeatureان معرّفان بصيغة `BASE_FEATURE` ذات الوسيطين،
//!   فاسماهما النصيان يولّدهما ماكرو Chromium غير الموجود
//!   في اللقطة؛ لا يُخترعان هنا. المحفوظ هو رمز الأصل
//!   (`kPlaylist` و`kPlaylistFakeUA`) في [`BaseFeature::
//!   symbol`] لتمييز الـfeature عند الحد لا كاسم نصي.
//! - `static_assert(BUILDFLAG(ENABLE_PLAYLIST))` في
//!   `features.h`: شرطه في وحدة [`crate::buildflags`]،
//!   وفرضه وقت البناء عند حد الربط.
//! - شرط `BUILDFLAG(IS_IOS)` وقت الترجمة ممثل بمدخل
//!   [`Platform`] حتى تُختبر كل الفروع على أي مضيف؛ على بناء
//!   فعلي يمرر حد الربط منصة البناء الحقيقية.

/// المنصة بقدر ما يميزها شرط هذه الوحدة: iOS وغيره. بقية
/// المنصات لا يميزها أي شرط هنا، فجمعها في `Other` مطابق
/// سلوكيًا لا تقريب.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Platform {
    Ios,
    Other,
}

impl Platform {
    pub const fn is_ios(self) -> bool {
        matches!(self, Platform::Ios)
    }
}

/// تعريف feature بقدر ما يقرأه هذا الملف من `base::Feature`:
/// رمز الأصل وافتراضي التفعيل. الاسم النصي مولّد بالماكرو
/// خارج اللقطة (انظر حد الربط أعلى الملف).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BaseFeature {
    /// رمز الأصل كما في `BASE_FEATURE(...)` حرفيًا.
    pub symbol: &'static str,
    /// `base::FEATURE_ENABLED_BY_DEFAULT` يقابله `true` و
    /// `base::FEATURE_DISABLED_BY_DEFAULT` يقابله `false`.
    pub enabled_by_default: bool,
}

/// يقابل `kPlaylist` في `playlist::features`:
/// `FEATURE_ENABLED_BY_DEFAULT` على iOS و
/// `FEATURE_DISABLED_BY_DEFAULT` على غيرها، بشرط
/// `#if BUILDFLAG(IS_IOS)` كما في الأصل.
pub const fn k_playlist(platform: Platform) -> BaseFeature {
    BaseFeature {
        symbol: "kPlaylist",
        enabled_by_default: platform.is_ios(),
    }
}

/// يقابل `kPlaylistFakeUA` في `playlist::features`:
/// `FEATURE_DISABLED_BY_DEFAULT` بلا شرط منصة.
pub const K_PLAYLIST_FAKE_UA: BaseFeature = BaseFeature {
    symbol: "kPlaylistFakeUA",
    enabled_by_default: false,
};

#[cfg(test)]
mod tests {
    use super::*;

    /// لا اختبار أصلي؛ اختبارنا على افتراضيات الأصل وفرع
    /// المنصة كما هي.
    #[test]
    fn feature_defaults() {
        // #if BUILDFLAG(IS_IOS): مفعّل افتراضيًا.
        assert_eq!(k_playlist(Platform::Ios).symbol, "kPlaylist");
        assert!(k_playlist(Platform::Ios).enabled_by_default);
        // #else: معطّل افتراضيًا.
        assert_eq!(k_playlist(Platform::Other).symbol, "kPlaylist");
        assert!(!k_playlist(Platform::Other).enabled_by_default);

        assert_eq!(K_PLAYLIST_FAKE_UA.symbol, "kPlaylistFakeUA");
        const { assert!(!K_PLAYLIST_FAKE_UA.enabled_by_default) };
    }
}
