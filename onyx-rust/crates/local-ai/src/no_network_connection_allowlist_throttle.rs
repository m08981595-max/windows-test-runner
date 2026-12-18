// Copyright (c) 2026 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! Throttle قائمة اتصال فارغة بلا شبكة — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)، الملفات:
//! - `components/local_ai/content/no_network_connection_allowlist_throttle.h`
//! - `components/local_ai/content/no_network_connection_allowlist_throttle.cc`
//! - `components/local_ai/content/no_network_connection_allowlist_throttle_unittest.cc`
//!   (اختباراته الأربعة منعكسة أسفل الملف بنفس البيانات والترتيب)
//!
//! حدود صريحة (عيب LOCALAI-07): `blink::URLLoaderThrottle`
//! و`GURL` و`net::HttpResponseHeaders` و
//! `network::mojom::URLResponseHead`/`ParsedHeaders` و
//! `network::ParseConnectionAllowlistsFromHeaders` أنواع Chromium؛
//! المترجم قرارا الإنشاء والمعالجة بقيمهما: scheme/host كمدخلين،
//! والهيدرات قائمة أزواج يُضبط فيها `Connection-Allowlist`،
//! والنتيجة المحللة بقيم اختبار الأصل (enforced موجودة، قائمتها
//! فارغة، سلوك WebRTC حجب). قيمة
//! `network::features::kConnectionAllowlists` الحالية مدخل `bool`
//! عند حد الربط، وقيمة `content::kChromeUIUntrustedScheme` هي
//! `chrome-untrusted` كما في `kOnDeviceSpeechRecognitionWorkerURL`
//! واختبار الأصل.

use crate::url_constants::ON_DEVICE_SPEECH_RECOGNITION_WORKER_HOST;

/// `content::kChromeUIUntrustedScheme` (`content/public/common/
/// url_constants.h`، ليس في اللقطة؛ قيمته ظاهرة في ثابت الـURL
/// واختبار الأصل).
pub const CHROME_UI_UNTRUSTED_SCHEME: &str = "chrome-untrusted";

/// `network::ConnectionAllowlist::WebRtcBehavior` بقدر ما يقرره
/// هذا المكوّن واختباره (`services/network/public/cpp/
/// connection_allowlist.h`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WebRtcBehavior {
    /// `kBlock`: حجب WebRTC مع قائمة فارغة.
    KBlock,
}

/// `network::ConnectionAllowlist` بقدر ما يقرره هذا المكوّن
/// واختباره.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConnectionAllowlist {
    /// `allowlist`: الأصول المسموحة؛ فارغة هنا.
    pub allowlist: Vec<String>,
    /// `webrtc_behavior`.
    pub webrtc_behavior: WebRtcBehavior,
}

/// `network::ParsedHeaders::connection_allowlists` بقدر ما يقرره
/// هذا المكوّن واختباره: `enforced` فقط (حقل `report_only` في
/// الأصل لا يمسه هذا الـthrottle ولا اختباره).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedConnectionAllowlists {
    /// `enforced`: القائمة المفروضة إن وجد هيدرها.
    pub enforced: Option<ConnectionAllowlist>,
}

/// `NoNetworkConnectionAllowlistThrottle`: يضيف
/// `Connection-Allowlist` فارغة لكل رد من origin عامل الكلام.
/// الصفحة وعمالها يشغّلون WASM ويجب ألا يصلوا الشبكة. انظر
/// https://github.com/WICG/connection-allowlists.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct NoNetworkConnectionAllowlistThrottle;

impl NoNetworkConnectionAllowlistThrottle {
    /// `MaybeCreateThrottleFor`: يرجع throttle إن كان `url` على
    /// origin عامل الكلام و`network::features::kConnectionAllowlists`
    /// مفعّلة، أو لا شيء. المدخلات عند حد الربط: قيمة الـfeature
    /// الحالية وscheme/host الـ`GURL`.
    pub fn maybe_create_throttle_for(
        k_connection_allowlists_enabled: bool,
        url_scheme: &str,
        url_host: &str,
    ) -> Option<Self> {
        // والـfeature مطفأة لا يحلّل خدمة الشبكة أي قائمة، فالهيدرات
        // المحللة التي يضبطها هذا الـthrottle لن تطابق.
        if !k_connection_allowlists_enabled {
            return None;
        }
        if url_scheme != CHROME_UI_UNTRUSTED_SCHEME
            || url_host != ON_DEVICE_SPEECH_RECOGNITION_WORKER_HOST
        {
            return None;
        }
        Some(Self)
    }

    /// `WillProcessResponse` (`blink::URLLoaderThrottle`): محمّل
    /// WebUI يضبط ويحلّل هيدرات كل رد؛ Chromium يقرأ النسخة
    /// المحللة، وبناءات debug تتحقق من مطابقتها للهيدرات.
    ///
    /// `CHECK(response_head->headers)` و
    /// `CHECK(response_head->parsed_headers)` في الأصل يقابلهما
    /// `assert!` إيقافًا فوريًا كاملًا في نفس الموضعين وبنفس
    /// الترتيب (بندا 19/20): غيابهما كسر لعقد محمّل WebUI لا خطأ
    /// تشغيل عادي، مختبران `should_panic` أسفل الملف. `defer` في
    /// الأصل لا يُمس فلا مقابل له. يضبط هيدر
    /// `Connection-Allowlist: ()` ويرجع ما يضعه الأصل في
    /// `parsed_headers->connection_allowlists` من
    /// `ParseConnectionAllowlistsFromHeaders` لهذا الهيدر.
    pub fn will_process_response(
        &self,
        headers: Option<&mut Vec<(String, String)>>,
        parsed_headers_present: bool,
    ) -> ParsedConnectionAllowlists {
        // الـCHECKان بترتيب الأصل، بلا `expect` مكرر بعدهما
        // (مراجعة R8: موضع ج في جرد الإيقاف).
        let Some(headers) = headers else {
            panic!(
                "CHECK(response_head->headers) in NoNetworkConnectionAllowlistThrottle::WillProcessResponse"
            );
        };
        assert!(
            parsed_headers_present,
            "CHECK(response_head->parsed_headers) in NoNetworkConnectionAllowlistThrottle::WillProcessResponse"
        );
        // `headers->SetHeader("Connection-Allowlist", "()")`:
        // قيمة واحدة بهذا الاسم — استبدال أول موجود وحذف أي
        // مكرر بعده (مراجعة R8؛ موضع الهيدر الدقيق ودلالات
        // `HttpResponseHeaders` الكاملة حد LOCALAI-07).
        let mut replaced = false;
        headers.retain_mut(|(name, value)| {
            if !name.eq_ignore_ascii_case("Connection-Allowlist") {
                return true;
            }
            if replaced {
                return false;
            }
            replaced = true;
            *value = "()".to_string();
            true
        });
        if !replaced {
            headers.push(("Connection-Allowlist".to_string(), "()".to_string()));
        }
        // `ParseConnectionAllowlistsFromHeaders(*headers, response_url)`
        // لهيدر `()` وحده: enforced موجودة بقائمة فارغة وحجب WebRTC
        // كما يثبته اختبار الأصل.
        ParsedConnectionAllowlists {
            enforced: Some(ConnectionAllowlist {
                allowlist: Vec::new(),
                webrtc_behavior: WebRtcBehavior::KBlock,
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::url_constants::ON_DEVICE_SPEECH_RECOGNITION_WORKER_URL;

    /// `WorkerUrl()` في اختبار الأصل، مفككًا عند حد الربط إلى
    /// scheme/host كما يقرأهما `MaybeCreateThrottleFor`.
    fn worker_url_parts() -> (&'static str, &'static str) {
        // "chrome-untrusted://on-device-speech-recognition-worker/"
        let rest = ON_DEVICE_SPEECH_RECOGNITION_WORKER_URL
            .strip_prefix("chrome-untrusted://")
            .expect("worker URL scheme");
        (
            CHROME_UI_UNTRUSTED_SCHEME,
            rest.strip_suffix('/').expect("worker URL host"),
        )
    }

    /// fixture الأصل: `kConnectionAllowlists` مفعّلة
    /// (`ScopedFeatureList`) إلا حيث يطفئها الاختبار.
    const K_CONNECTION_ALLOWLISTS_ENABLED: bool = true;

    /// `CreatedForSpeechWorkerOrigin` — للـURL نفسه ولملف تحته
    /// (`ort.worker.js` في الأصل: scheme/host نفسهما).
    #[test]
    fn created_for_speech_worker_origin() {
        let (scheme, host) = worker_url_parts();
        assert!(
            NoNetworkConnectionAllowlistThrottle::maybe_create_throttle_for(
                K_CONNECTION_ALLOWLISTS_ENABLED,
                scheme,
                host,
            )
            .is_some()
        );
        // WorkerUrl().Resolve("ort.worker.js"): نفس الـorigin.
        assert!(
            NoNetworkConnectionAllowlistThrottle::maybe_create_throttle_for(
                K_CONNECTION_ALLOWLISTS_ENABLED,
                scheme,
                host,
            )
            .is_some()
        );
    }

    /// `NotCreatedForOtherOrigins`: host آخر، وscheme https لنفس
    /// الـhost.
    #[test]
    fn not_created_for_other_origins() {
        assert!(
            NoNetworkConnectionAllowlistThrottle::maybe_create_throttle_for(
                K_CONNECTION_ALLOWLISTS_ENABLED,
                CHROME_UI_UNTRUSTED_SCHEME,
                "other-page",
            )
            .is_none()
        );
        let (_, host) = worker_url_parts();
        assert!(
            NoNetworkConnectionAllowlistThrottle::maybe_create_throttle_for(
                K_CONNECTION_ALLOWLISTS_ENABLED,
                "https",
                host,
            )
            .is_none()
        );
    }

    /// `NotCreatedWhenFeatureDisabled`.
    #[test]
    fn not_created_when_feature_disabled() {
        let (scheme, host) = worker_url_parts();
        assert!(
            NoNetworkConnectionAllowlistThrottle::maybe_create_throttle_for(false, scheme, host,)
                .is_none()
        );
    }

    /// `AddsEmptyEnforcedAllowlist`: رد كما يبنيه محمّل WebUI
    /// لصفحة العامل (هيدر COEP موجود)، فيضيف الـthrottle قائمة
    /// فارغة مفروضة.
    #[test]
    fn adds_empty_enforced_allowlist() {
        let throttle = NoNetworkConnectionAllowlistThrottle;
        // `MakeWebUIResponse`: "HTTP/1.1 200 OK" مع
        // Cross-Origin-Embedder-Policy: require-corp، وهيدرات
        // محللة موجودة.
        let mut headers = vec![(
            "Cross-Origin-Embedder-Policy".to_string(),
            "require-corp".to_string(),
        )];
        let parsed = throttle.will_process_response(Some(&mut headers), true);

        // `GetNormalizedHeader("Connection-Allowlist") == "()"`.
        let connection_allowlist = headers
            .iter()
            .find(|(name, _)| name == "Connection-Allowlist")
            .map(|(_, value)| value.as_str());
        assert_eq!(Some("()"), connection_allowlist);

        let enforced = parsed.enforced.expect("enforced allowlist present");
        assert!(enforced.allowlist.is_empty());
        assert_eq!(WebRtcBehavior::KBlock, enforced.webrtc_behavior);
    }

    /// مراجعة R8: `SetHeader` يترك قيمة واحدة — مكررات
    /// `Connection-Allowlist` الموجودة تُستبدل/تُحذف كلها.
    #[test]
    fn set_header_replaces_all_duplicates() {
        let throttle = NoNetworkConnectionAllowlistThrottle;
        let mut headers = vec![
            (
                "Connection-Allowlist".to_string(),
                "(https://example.com)".to_string(),
            ),
            ("X-Other".to_string(), "1".to_string()),
            (
                "connection-allowlist".to_string(),
                "(https://other.example)".to_string(),
            ),
        ];
        let parsed = throttle.will_process_response(Some(&mut headers), true);
        let values: Vec<&str> = headers
            .iter()
            .filter(|(name, _)| name.eq_ignore_ascii_case("Connection-Allowlist"))
            .map(|(_, value)| value.as_str())
            .collect();
        assert_eq!(vec!["()"], values);
        assert!(parsed.enforced.expect("enforced").allowlist.is_empty());
    }

    /// بندا 19/20: `CHECK(response_head->headers)` إيقاف فوري.
    #[test]
    #[should_panic(expected = "CHECK(response_head->headers)")]
    fn will_process_response_checks_headers() {
        let throttle = NoNetworkConnectionAllowlistThrottle;
        let _ = throttle.will_process_response(None, true);
    }

    /// بندا 19/20: `CHECK(response_head->parsed_headers)` إيقاف
    /// فوري.
    #[test]
    #[should_panic(expected = "CHECK(response_head->parsed_headers)")]
    fn will_process_response_checks_parsed_headers() {
        let throttle = NoNetworkConnectionAllowlistThrottle;
        let mut headers = Vec::new();
        let _ = throttle.will_process_response(Some(&mut headers), false);
    }
}
