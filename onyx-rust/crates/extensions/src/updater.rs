// Copyright (c) 2026 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! تحديث الإضافات: feature التحديث التلقائي وإعداد عميل
//! التحديث — ترجمة حرفية إلى Rust من brave-core
//! (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفات:
//! - `browser/extensions/updater/features.h`
//! - `browser/extensions/updater/features.cc`
//! - `browser/extensions/updater/brave_update_client_config.h`
//! - `browser/extensions/updater/brave_update_client_config.cc`
//!
//! لا اختبار أصلي لهاتين الوحدتين في اللقطة؛ اختبارات
//! أسفل الملف من عندنا.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `base::FeatureList` و`BASE_FEATURE` (Chromium):
//!   `kBraveAutoUpdateExtensions` معرّف بصيغة الوسيطين،
//!   فاسمه النصي يولّده ماكرو Chromium غير الموجود في
//!   اللقطة ولا يُخترع هنا؛ المترجم افتراضيه فقط، وقيمته
//!   الحالية (field trials/سطر أوامر) عند حد الربط.
//! - القاعدة `ChromeUpdateClientConfig` و
//!   `update_client::NetworkFetcherFactory` و
//!   `NetworkFetcherChromiumFactory` و`StoragePartition`
//!   (Chromium): إنشاء المصنع الفعلي عند حد الربط؛
//!   المترجم هنا قرار القناة وقرار الكوكيز ومنطق التخزين
//!   المؤقت للمصنع (يُنشأ مرة واحدة) كما في الأصل.
//! - `BraveUpdateClientConfig::Create(context, url_override)`
//!   بناء كائن Chromium عند حد الربط.

/// `extensions::features::kBraveAutoUpdateExtensions`:
/// `BASE_FEATURE(kBraveAutoUpdateExtensions,
/// base::FEATURE_ENABLED_BY_DEFAULT)`.
///
/// تعليق الأصل: عند التفعيل (الافتراضي) تُحدّث الإضافات
/// المثبتة من المستخدم تلقائيًا عبر component updater
/// بتردد منتظم؛ وتعطيله يمنع التحديث التلقائي مع بقاء
/// التحديث اليدوي من صفحة brave://extensions.
pub const K_BRAVE_AUTO_UPDATE_EXTENSIONS_DEFAULT_ENABLED: bool = true;

/// قرار الكوكيز في `GetNetworkFetcherFactory`: اللامبدا
/// في الأصل تعيد `false` دائمًا — على خلاف
/// ChromeUpdateClientConfig الذي يسمح بكوكيز
/// chrome.google.com، لا نرسل أي كوكيز (تعليق الأصل).
pub fn should_send_cookies(_url: &str) -> bool {
    false
}

/// `class BraveUpdateClientConfig : public ChromeUpdateClientConfig`
/// بقدر منطقها النقي: القناة والتخزين المؤقت للمصنع.
/// `F` نوع `update_client::NetworkFetcherFactory` عند
/// حد الربط؛ المخزّن هو المصنع نفسه لا علامة إنشائه،
/// فلا فرع إعادة إنشاء مخترع (مراجعة 3).
#[derive(Debug, Default)]
pub struct BraveUpdateClientConfig<F> {
    /// `network_fetcher_factory_` في القاعدة.
    network_fetcher_factory: Option<F>,
}

impl<F> BraveUpdateClientConfig<F> {
    /// `GetChannel() const`: `"stable"` حرفيًا.
    pub fn get_channel(&self) -> &'static str {
        "stable"
    }

    /// `GetNetworkFetcherFactory()`: إن لم يوجد المصنع
    /// أُنشئ (عند حد الربط، بقرار الكوكيز أعلاه) وخُزّن،
    /// ثم يُعاد المخزّن نفسه في كل مرة كما يعيد الأصل
    /// `scoped_refptr` للمصنع ذاته.
    pub fn get_network_fetcher_factory(&mut self, create: impl FnOnce() -> F) -> &F {
        self.network_fetcher_factory.get_or_insert_with(create)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    #[test]
    fn feature_default_enabled() {
        const { assert!(K_BRAVE_AUTO_UPDATE_EXTENSIONS_DEFAULT_ENABLED) };
    }

    #[test]
    fn channel_is_stable_and_cookies_never_sent() {
        let config = BraveUpdateClientConfig::<()>::default();
        assert_eq!(config.get_channel(), "stable");
        assert!(!should_send_cookies("https://chrome.google.com/"));
        assert!(!should_send_cookies(""));
    }

    #[test]
    fn network_fetcher_factory_created_once() {
        let mut config = BraveUpdateClientConfig::default();
        let creations = Cell::new(0u32);
        // المصنع نفسه يُعاد كل مرة (هوية لا علامة)،
        // والإنشاء مرة واحدة (مراجعة 3).
        let first = config.get_network_fetcher_factory(|| {
            creations.set(creations.get() + 1);
            creations.get()
        }) as *const u32;
        for _ in 0..2 {
            let again = config.get_network_fetcher_factory(|| {
                creations.set(creations.get() + 1);
                creations.get()
            }) as *const u32;
            assert_eq!(again, first);
        }
        assert_eq!(creations.get(), 1);
    }
}
