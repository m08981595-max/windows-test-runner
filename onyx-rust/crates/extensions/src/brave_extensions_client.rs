// Copyright (c) 2021 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! `BraveExtensionsClient` — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفات:
//! - `common/extensions/brave_extensions_client.h`
//! - `common/extensions/brave_extensions_client.cc`
//!
//! لا اختبار أصلي لهذه الوحدة في اللقطة؛ اختبارات أسفل
//! الملف من عندنا على فروعها ودلالات تقسيمها الحدّية.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - القاعدة `ChromeExtensionsClient` (Chromium) واجهة
//!   [`ChromeExtensionsClientBase`] بلا تنفيذ إنتاجي؛
//!   الاستدعاءات إليها بترتيب الأصل.
//! - `skus::IsSafeOrigin` (`components/skus/common/skus_utils.h`)
//!   واجهة [`SkusSafeOrigin`]؛ منطقها نفسه مكوّن آخر لم
//!   يُترجم هنا.
//! - `base::CommandLine` و`switches::kComponentUpdater`
//!   (`components/component_updater/component_updater_switches.h`،
//!   Chromium): قيمة المفتاح النصية ليست في اللقطة فلا
//!   تُخترع؛ يصل وجود المفتاح وقيمته كمدخل `Option<&str>`.
//! - `GURL` و`extension_urls::GetDefaultWebstoreUpdateUrl()`
//!   (Chromium): الرابط `String` كما يمر، والافتراضي من
//!   واجهة [`ExtensionUrls`]. تحليل GURL وتطبيعه عند حد
//!   الربط، لا هنا.
//! - `base::SplitString` و`base::ToLowerASCII` (Chromium):
//!   دلالاتهما المستعملة هنا منقولة في الدوال أسفله
//!   (`KEEP_WHITESPACE` بلا قصّ، `SPLIT_WANT_NONEMPTY`
//!   بإسقاط القطع الفارغة) وتُتحقق عند الربط.

/// حد `skus::IsSafeOrigin(const GURL&)` في الأصل.
pub trait SkusSafeOrigin {
    fn is_safe_origin(&self, url: &str) -> bool;
}

/// حد قاعدة Chromium `ChromeExtensionsClient` بقدر ما
/// تستدعيه هذه الوحدة.
pub trait ChromeExtensionsClientBase {
    /// `ChromeExtensionsClient::InitializeWebStoreUrls`.
    fn initialize_web_store_urls(&mut self);
    /// `ChromeExtensionsClient::IsScriptableURL`.
    fn is_scriptable_url(&self, url: &str, error: Option<&mut String>) -> bool;
}

/// حد `extension_urls::GetDefaultWebstoreUpdateUrl()`.
pub trait ExtensionUrls {
    fn get_default_webstore_update_url(&self) -> String;
}

/// `base::SplitString(input, delim, KEEP_WHITESPACE,
/// SPLIT_WANT_NONEMPTY)` بقدر استعمال هذه الوحدة: قطع
/// عند الفاصل وإسقاط الفارغ، بلا قصّ مسافات.
fn split_string_want_nonempty(input: &str, delim: char) -> Vec<&str> {
    input
        .split(delim)
        .filter(|piece| !piece.is_empty())
        .collect()
}

/// `ParseUpdateUrlHost` في namespace مجهولة في الأصل:
/// أول `url-source=<value>` في خيارات مفصولة بفواصل،
/// واسم العلم غير حساس لحالة ASCII، و`""` عند غيابه.
/// علم بلا `=` واحد فاصل بالضبط (بعد إسقاط الفارغ)
/// يُتخطى كما في الأصل.
fn parse_update_url_host(options: &str) -> String {
    let flags = split_string_want_nonempty(options, ',');
    for flag in flags {
        let values = split_string_want_nonempty(flag, '=');
        if values.len() != 2 {
            continue;
        }
        let name = values[0].to_ascii_lowercase();
        let value = values[1];
        if name == "url-source" {
            return value.to_string();
        }
    }
    String::new()
}

/// `class BraveExtensionsClient : public ChromeExtensionsClient`.
#[derive(Debug, Default)]
pub struct BraveExtensionsClient {
    /// `GURL webstore_update_url_`.
    webstore_update_url: String,
}

impl BraveExtensionsClient {
    pub fn new() -> Self {
        Self::default()
    }

    /// `InitializeWebStoreUrls(command_line)`: إن وُجد مفتاح
    /// `kComponentUpdater` فالرابط من `ParseUpdateUrlHost`
    /// على قيمته، وإلا الافتراضي؛ ثم استدعاء القاعدة —
    /// بهذا الترتيب كما في الأصل.
    pub fn initialize_web_store_urls(
        &mut self,
        component_updater_switch: Option<&str>,
        extension_urls: &dyn ExtensionUrls,
        base: &mut dyn ChromeExtensionsClientBase,
    ) {
        if let Some(options) = component_updater_switch {
            self.webstore_update_url = parse_update_url_host(options);
        } else {
            self.webstore_update_url = extension_urls.get_default_webstore_update_url();
        }
        base.initialize_web_store_urls();
    }

    /// `IsScriptableURL(url, error)`: أصل آمن عند skus
    /// يُرفض مع رسالة الأصل حرفيًا إن وُجد `error`، وغيره
    /// يمر إلى القاعدة.
    pub fn is_scriptable_url(
        &self,
        url: &str,
        error: Option<&mut String>,
        skus: &dyn SkusSafeOrigin,
        base: &dyn ChromeExtensionsClientBase,
    ) -> bool {
        if skus.is_safe_origin(url) {
            if let Some(error) = error {
                *error = "This site is protected and cannot be scripted.".to_string();
            }
            return false;
        }
        base.is_scriptable_url(url, error)
    }

    /// `GetWebstoreUpdateURL()`.
    pub fn get_webstore_update_url(&self) -> &str {
        &self.webstore_update_url
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    #[test]
    fn parse_update_url_host_branches() {
        assert_eq!(
            parse_update_url_host("url-source=https://example.com"),
            "https://example.com"
        );
        // أول مطابقة تفوز، وما قبلها يُتخطى.
        assert_eq!(
            parse_update_url_host("fast-update,url-source=a,url-source=b"),
            "a"
        );
        // الاسم غير حساس لحالة ASCII.
        assert_eq!(parse_update_url_host("URL-SOURCE=x"), "x");
        // KEEP_WHITESPACE: مسافة قبل الاسم تمنع المطابقة،
        // ومسافة في القيمة تبقى.
        assert_eq!(parse_update_url_host(" url-source=x"), "");
        assert_eq!(parse_update_url_host("url-source= x"), " x");
        // قيمتان بالضبط بعد إسقاط الفارغ: a=b=c تُتخطى،
        // وurl-source==x قطعتاها [url-source, x] فتطابق.
        assert_eq!(parse_update_url_host("url-source=a=b"), "");
        assert_eq!(parse_update_url_host("url-source==x"), "x");
        // بلا قيمة أو بلا اسم: قطعة واحدة، تُتخطى.
        assert_eq!(parse_update_url_host("url-source="), "");
        assert_eq!(parse_update_url_host("=x"), "");
        assert_eq!(parse_update_url_host(""), "");
        assert_eq!(parse_update_url_host(",,,"), "");
        assert_eq!(parse_update_url_host("other=1"), "");
    }

    struct FakeSkus(bool);
    impl SkusSafeOrigin for FakeSkus {
        fn is_safe_origin(&self, _url: &str) -> bool {
            self.0
        }
    }

    struct FakeBase {
        scriptable: bool,
        initialized: RefCell<u32>,
    }
    impl ChromeExtensionsClientBase for FakeBase {
        fn initialize_web_store_urls(&mut self) {
            *self.initialized.borrow_mut() += 1;
        }
        fn is_scriptable_url(&self, _url: &str, _error: Option<&mut String>) -> bool {
            self.scriptable
        }
    }

    struct FakeUrls;
    impl ExtensionUrls for FakeUrls {
        fn get_default_webstore_update_url(&self) -> String {
            "default-url".to_string()
        }
    }

    #[test]
    fn initialize_web_store_urls_branches() {
        let mut base = FakeBase {
            scriptable: true,
            initialized: RefCell::new(0),
        };
        let mut client = BraveExtensionsClient::new();
        // بلا مفتاح: الافتراضي، والقاعدة تُستدعى بعده.
        client.initialize_web_store_urls(None, &FakeUrls, &mut base);
        assert_eq!(client.get_webstore_update_url(), "default-url");
        assert_eq!(*base.initialized.borrow(), 1);
        // بمفتاح: من ParseUpdateUrlHost ولو فارغًا.
        client.initialize_web_store_urls(Some("url-source=host"), &FakeUrls, &mut base);
        assert_eq!(client.get_webstore_update_url(), "host");
        client.initialize_web_store_urls(Some("other=1"), &FakeUrls, &mut base);
        assert_eq!(client.get_webstore_update_url(), "");
        assert_eq!(*base.initialized.borrow(), 3);
    }

    #[test]
    fn is_scriptable_url_branches() {
        let client = BraveExtensionsClient::new();
        let base = FakeBase {
            scriptable: true,
            initialized: RefCell::new(0),
        };
        // أصل آمن: رفض ورسالة الأصل حرفيًا.
        let mut error = String::new();
        assert!(!client.is_scriptable_url(
            "https://example.com",
            Some(&mut error),
            &FakeSkus(true),
            &base
        ));
        assert_eq!(error, "This site is protected and cannot be scripted.");
        // أصل آمن بلا error: رفض بلا كتابة.
        assert!(!client.is_scriptable_url("https://example.com", None, &FakeSkus(true), &base));
        // غير آمن: حكم القاعدة كما هو في الحالتين.
        assert!(client.is_scriptable_url("https://example.com", None, &FakeSkus(false), &base));
        let base_no = FakeBase {
            scriptable: false,
            initialized: RefCell::new(0),
        };
        assert!(!client.is_scriptable_url("https://example.com", None, &FakeSkus(false), &base_no));
    }
}
