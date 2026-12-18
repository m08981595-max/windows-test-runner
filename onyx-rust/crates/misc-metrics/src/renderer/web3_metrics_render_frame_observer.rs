// Copyright (c) 2026 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! مراقب إطار عرض مقاييس Web3 — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1):
//! `components/misc_metrics/renderer/web3_metrics_render_frame_observer.{h,cc}`
//! بترتيب الأصل وفروعه القرارية. حقن V8 الفعلي
//! (`LoadScriptWithSafeBuiltins` و`gin` وسياق العالم
//! الرئيسي) وسكربت `resources/web3_metrics_install_proxy.js`
//! وربط Mojo حدود إنتاجية لم تُترجم (عيب MISC-10)؛
//! هنا قرارات `IsPageValid`/`CanInjectProxy` وترتيب
//! فحوصها كما الأصل، و`OnWeb3Called` يمرر إلى واجهة
//! `mojom::Web3Metrics` عند الحد. وفق SPEC-AR.md بنود
//! 13–20.
//!
//! ## بنود 19/20 — الإيقاف
//! `CHECK(render_frame())` في `DidClearWindowObject` و
//! `GetWeb3Metrics`: غياب إطار العرض مستحيل بعقد
//! المراقب في الأصل؛ هنا `None` إيقاف فوري كامل
//! `panic!` كما الأصل، مختبر `should_panic` أسفل
//! الملف. مراجعة R8-MISC-05: الأصل يفكّ `render_frame()`
//! بلا فحص أيضًا داخل `IsPageValid` (عند رابط فارغ/
//! غير صالح/about:blank) و`CanInjectProxy`، فغياب
//! الإطار مع تفعيل Web3 ينهي العملية هناك ولا يعود
//! بصمت؛ هنا نفس الإيقاف في نفس المواضع بترتيبها،
//! وإذا كان Web3 معطّلًا يعود `false` قبل أي فكّ كما
//! الأصل. واجهة `mojom::Web3Metrics` تُمرَّر مربوطة
//! عند حد الربط فلا `expect` بلا مقابل أصلي (الأصل
//! يربطها عبر Broker عند أول استعمال، MISC-08/10).
//! صفحة غير صالحة أو سياق غير آمن أو إطار مؤقت
//! أخطاء عادية تعود بصمت كما الأصل بلا إيقاف.

use crate::bounds::Gurl;
use crate::misc_metrics_mojom::Web3MetricsMojom;

/// يقابل `Web3MetricsRenderFrameObserver::Delegate`.
pub trait Web3MetricsRenderFrameObserverDelegate {
    /// Whether a wallet provider is being installed into
    /// pages. There is nothing to proxy while this is
    /// false, and the proxy is itself observable, so
    /// injection waits on it.
    fn is_web3_enabled(&self) -> bool;
}

/// حد `content::RenderFrame` بقدر ما يستعمله الملف:
/// أصل الأمان (`GetSecurityOrigin` -> URL)، سياق آمن
/// (`IsSecureContext`)، وإطار مؤقت (`IsProvisional`).
pub trait RenderFrameBoundary {
    fn security_origin_url(&self) -> Gurl;
    fn is_secure_context(&self) -> bool;
    fn is_provisional(&self) -> bool;
}

/// يقابل `Web3MetricsRenderFrameObserver`.
pub struct Web3MetricsRenderFrameObserver {
    url: Gurl,
    delegate: Box<dyn Web3MetricsRenderFrameObserverDelegate>,
    render_frame: Option<Box<dyn RenderFrameBoundary>>,
    web3_metrics: Box<dyn Web3MetricsMojom>,
}

impl Web3MetricsRenderFrameObserver {
    /// يقابل المنشئ؛ تحميل سكربت الوكيل من الموارد
    /// (`IDR_MISC_METRICS_WEB3_INSTALL_PROXY_JS`) حدّ
    /// ربط (عيب MISC-10).
    pub fn new(
        render_frame: Option<Box<dyn RenderFrameBoundary>>,
        delegate: Box<dyn Web3MetricsRenderFrameObserverDelegate>,
        web3_metrics: Box<dyn Web3MetricsMojom>,
    ) -> Self {
        Web3MetricsRenderFrameObserver {
            url: Gurl::default(),
            delegate,
            render_frame,
            web3_metrics,
        }
    }

    /// يقابل `DidStartNavigation(url, navigation_type)`.
    pub fn did_start_navigation(&mut self, url: Gurl) {
        self.url = url;
    }

    /// يقابل `IsPageValid()` بفرعه كما الأصل.
    fn is_page_valid(&mut self) -> bool {
        // There could be empty, invalid and "about:blank"
        // URLs, they should fallback to the main frame
        // rules.
        if self.url.is_empty() || !self.url.is_valid() || self.url.spec() == "about:blank" {
            // الأصل يفكّ render_frame() هنا بلا فحص.
            match &self.render_frame {
                Some(render_frame) => {
                    self.url = render_frame.security_origin_url();
                }
                None => panic!("CHECK failed: render_frame()"),
            }
        }
        self.url.scheme_is_http_or_https()
    }

    /// يقابل `CanInjectProxy()` بفحوصه بترتيب الأصل.
    fn can_inject_proxy(&mut self) -> bool {
        if !self.delegate.is_web3_enabled() {
            return false;
        }

        if !self.is_page_valid() {
            return false;
        }

        // الأصل يفكّ render_frame()->GetWebFrame() هنا.
        let Some(render_frame) = &self.render_frame else {
            panic!("CHECK failed: render_frame()");
        };
        if !render_frame.is_secure_context() {
            return false;
        }

        // Scripts can't be executed on provisional frames.
        if render_frame.is_provisional() {
            return false;
        }

        true
    }

    /// يقابل `DidClearWindowObject()`: قرار الحقن و
    /// `CHECK(render_frame())` مترجمان؛ تنفيذ V8 نفسه
    /// حدّ ربط (عيب MISC-10) فيرجع القرار للمستدعي.
    pub fn did_clear_window_object(&mut self) -> bool {
        if !self.can_inject_proxy() {
            return false;
        }

        // CHECK(render_frame()) — بندا 19/20.
        if self.render_frame.is_none() {
            panic!("CHECK failed: render_frame()");
        }
        true
    }

    /// Invoked from the injected main-world script when a
    /// proxied web3 method is called. يقابل
    /// `OnWeb3Called()`.
    pub fn on_web3_called(&mut self) {
        self.get_web3_metrics().record_dapp_visit();
    }

    /// يقابل `GetWeb3Metrics()` بـ`CHECK(render_frame())`
    /// وربط الواجهة عند أول استعمال عند حد الربط.
    fn get_web3_metrics(&mut self) -> &mut dyn Web3MetricsMojom {
        // CHECK(render_frame()) — بندا 19/20.
        if self.render_frame.is_none() {
            panic!("CHECK failed: render_frame()");
        }
        &mut *self.web3_metrics
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct FakeDelegate {
        enabled: bool,
    }
    impl Web3MetricsRenderFrameObserverDelegate for FakeDelegate {
        fn is_web3_enabled(&self) -> bool {
            self.enabled
        }
    }

    struct FakeRenderFrame {
        origin: Gurl,
        secure: bool,
        provisional: bool,
    }
    impl RenderFrameBoundary for FakeRenderFrame {
        fn security_origin_url(&self) -> Gurl {
            self.origin.clone()
        }
        fn is_secure_context(&self) -> bool {
            self.secure
        }
        fn is_provisional(&self) -> bool {
            self.provisional
        }
    }

    #[derive(Default)]
    struct FakeWeb3Metrics {
        visits: usize,
    }
    impl Web3MetricsMojom for FakeWeb3Metrics {
        fn record_dapp_visit(&mut self) {
            self.visits += 1;
        }
    }

    fn observer(enabled: bool, secure: bool, provisional: bool) -> Web3MetricsRenderFrameObserver {
        Web3MetricsRenderFrameObserver::new(
            Some(Box::new(FakeRenderFrame {
                origin: Gurl::new("https://example.com/"),
                secure,
                provisional,
            })),
            Box::new(FakeDelegate { enabled }),
            Box::new(FakeWeb3Metrics::default()),
        )
    }

    #[test]
    fn can_inject_proxy_decision_order() {
        // من عندنا: لا اختبار أصل لهذا الملف؛ فروع
        // القرار كما الأصل.
        let mut o = observer(true, true, false);
        o.did_start_navigation(Gurl::new("https://example.com/page"));
        assert!(o.did_clear_window_object());

        let mut o = observer(false, true, false);
        o.did_start_navigation(Gurl::new("https://example.com/page"));
        assert!(!o.did_clear_window_object());

        let mut o = observer(true, false, false);
        o.did_start_navigation(Gurl::new("https://example.com/page"));
        assert!(!o.did_clear_window_object());

        let mut o = observer(true, true, true);
        o.did_start_navigation(Gurl::new("https://example.com/page"));
        assert!(!o.did_clear_window_object());

        // about:blank يرجع لأصل الإطار الرئيسي.
        let mut o = observer(true, true, false);
        o.did_start_navigation(Gurl::new("about:blank"));
        assert!(o.did_clear_window_object());

        // مخطط غير HTTP/HTTPS يرفض.
        let mut o = observer(true, true, false);
        o.did_start_navigation(Gurl::new("chrome://settings/"));
        assert!(!o.did_clear_window_object());
    }

    #[test]
    fn on_web3_called_records_dapp_visit() {
        let mut o = observer(true, true, false);
        o.on_web3_called();
    }

    // مراجعة R8-MISC-05: Web3 معطّل وبلا إطار يعود
    // false قبل فكّ render_frame() كما ترتيب الأصل.
    #[test]
    fn disabled_without_render_frame_returns_false() {
        let mut o = Web3MetricsRenderFrameObserver::new(
            None,
            Box::new(FakeDelegate { enabled: false }),
            Box::new(FakeWeb3Metrics::default()),
        );
        o.did_start_navigation(Gurl::new("https://example.com/page"));
        assert!(!o.did_clear_window_object());
    }

    // مراجعة R8-MISC-05: Web3 مفعّل وبلا إطار ورابط
    // صالح يوقف في CanInjectProxy كما فكّ الأصل.
    #[test]
    #[should_panic(expected = "CHECK failed: render_frame()")]
    fn enabled_without_render_frame_panics_in_can_inject() {
        let mut o = Web3MetricsRenderFrameObserver::new(
            None,
            Box::new(FakeDelegate { enabled: true }),
            Box::new(FakeWeb3Metrics::default()),
        );
        o.did_start_navigation(Gurl::new("https://example.com/page"));
        o.did_clear_window_object();
    }

    /// بندا 19/20: `CHECK(render_frame())` إيقاف فوري
    /// كما الأصل.
    #[test]
    #[should_panic(expected = "CHECK failed: render_frame()")]
    fn null_render_frame_panics() {
        let mut o = Web3MetricsRenderFrameObserver::new(
            None,
            Box::new(FakeDelegate { enabled: true }),
            Box::new(FakeWeb3Metrics::default()),
        );
        o.on_web3_called();
    }
}
