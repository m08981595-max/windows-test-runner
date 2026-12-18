// Copyright (c) 2025 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! عميل التحديث الحافظ للخصوصية — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)، الملفات:
//! - `components/update_client/privacy_preserving_protocol_handler.h`
//!   + `components/update_client/privacy_preserving_protocol_handler.cc`
//! - `components/update_client/privacy_preserving_protocol_serializer.h`
//!   + `components/update_client/privacy_preserving_protocol_serializer.cc`
//! - `components/update_client/privacy_preserving_protocol_handler_unittest.cc`
//!   + `components/update_client/test_util.h`
//!   + `components/update_client/test_util.cc` (بيانات الاختبار)
//!
//! تعليق الأصل: الـhandler يرجع نفس parser المنبع لكن serializer
//! مختلفًا يزيل من طلبات التحديث قيمًا قد تُستعمل لبصمة
//! المستخدمين.
//!
//! الاختبار أسفل الملف يعكس حالة الأصل الوحيدة
//! `StripsPrivacySensitiveData` ببيانات `test_util.cc` نفسها قدر
//! ما تسمح حدود الربط (انظر أدناه)، ويضيف فروعًا موسومة بأنها من
//! عندنا.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `update_client::ProtocolHandlerFactory` و`ProtocolParser` و
//!   `ProtocolSerializer` و`protocol_request::Request` (Chromium):
//!   حدود ربط بأسماء الأصل. `ProtocolSerializerJSON` و
//!   `ProtocolHandlerFactoryJSON` في المنبع يصلان محقونين؛
//!   توليد JSON الطلب نفسه (حقول Omaha) في Chromium وليس في
//!   اللقطة فلا يُخترع. (UPD-14)
//! - لذلك اختبار الأصل لا يُعاد حرفيًا: `MakeProtocolRequest` و
//!   `MakeProtocolApp` وRE2 في المنبع. هنا مدخل الـserializer
//!   العلوي نص JSON مبني من بيانات `test_util.cc` الظاهرة
//!   (المعرّفات والقيم والـregex المتوقع) مع حقول البصمة التي
//!   يزيلها الأصل (`hw` ممتلئًا، `lang` بقيمتها "lang" من
//!   `MakeProtocolApp`، `download_time_ms` بقيمته 9965)،
//!   والناتج المتوقع هو المثال المحسوس للـregex نفسه. محتوى
//!   `hw` العلوي وقيم `@os/arch/os.*` و`ping/sessionid` ليست
//!   ظاهرة في اللقطة (الـregex يطابقها بأنماط) فهي بيانات
//!   اختبار من عندنا موسومة. (UPD-14)
//! - `base::Value`/JSON حدّ ربط في [`crate::base_value`]
//!   (UPD-01).
//! - سيرفر بروتوكول التحديث (Omaha) ليس في السورس ويحتاج
//!   مقابلًا عندنا؛ لا قناة مخترعة. (UPD-05)

use crate::base_value::{json_read, write_json};

/// حدّ ربط `protocol_request::Request` (Chromium) المعتم؛ بناء
/// الطلب في المنبع وليس في اللقطة (UPD-14).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ProtocolRequest;

/// حدّ ربط `update_client::ProtocolParser` (Chromium)؛ دواله
/// ليست في اللقطة والمستعمل تمريره فقط (UPD-14).
pub trait ProtocolParser {}

/// حدّ ربط `update_client::ProtocolSerializer` (Chromium) باسم
/// دالة الأصل.
pub trait ProtocolSerializer {
    /// مقابل `ProtocolSerializer::Serialize(request)`.
    fn serialize(&self, request: &ProtocolRequest) -> String;
}

/// حدّ ربط `update_client::ProtocolHandlerFactory` (Chromium)
/// بأسماء دوال الأصل.
pub trait ProtocolHandlerFactory {
    /// مقابل `ProtocolHandlerFactory::CreateParser()`.
    fn create_parser(&self) -> Box<dyn ProtocolParser>;
    /// مقابل `ProtocolHandlerFactory::CreateSerializer()`.
    fn create_serializer(&self) -> Box<dyn ProtocolSerializer>;
}

/// مصنع حدّ ربط لبناء serializer المنبع
/// (`ProtocolSerializerJSON` في Chromium)؛ `Rc` لأن الـfactory
/// يبني serializer جديدًا عند كل `create_serializer` كما الأصل.
pub type UpstreamSerializerFactory = std::rc::Rc<dyn Fn() -> Box<dyn ProtocolSerializer>>;

/// مقابل `update_client::PrivacyPreservingProtocolSerializer` في
/// الأصل: يغلّف serializer المنبع ويزيل قيم البصمة.
pub struct PrivacyPreservingProtocolSerializer {
    upstream_serializer_factory: UpstreamSerializerFactory,
}

impl PrivacyPreservingProtocolSerializer {
    /// المنشئ الافتراضي في الأصل يبني `ProtocolSerializerJSON`
    /// داخليًا عند كل `Serialize`؛ هنا المصنع محقون عند حد
    /// الربط ويُستدعى عند كل تسلسل كما في الأصل.
    pub fn new(upstream_serializer_factory: UpstreamSerializerFactory) -> Self {
        Self {
            upstream_serializer_factory,
        }
    }
}

impl ProtocolSerializer for PrivacyPreservingProtocolSerializer {
    fn serialize(&self, request: &ProtocolRequest) -> String {
        // This method returns the same result as upstream's
        // ProtocolSerializerJSON, but with some fields removed that
        // could be used to fingerprint users. (تعليق الأصل)
        let upstream_result = (self.upstream_serializer_factory)().serialize(request);
        strip_privacy_sensitive_data(upstream_result)
    }
}

/// قلب `Serialize` في الأصل بعد الحصول على ناتج المنبع، بترتيب
/// فروعه نفسه.
fn strip_privacy_sensitive_data(upstream_result: String) -> String {
    let mut root = match json_read(&upstream_result) {
        Some(root) if root.is_dict() => root,
        _ => return upstream_result,
    };

    // الأصل يحرس بـis_dict ثم GetDict
    // (privacy_preserving_protocol_serializer.cc:26,30)؛
    // get_dict_mut يرجع None فقط إن لم يكن قاموسًا، ففرع else
    // غير قابل للبلوغ بعد الحارس أعلاه، وإرجاع المنبع كما هو
    // يطابق فرع الحارس نفسه بلا إنهاء مخترع (بند 20).
    let Some(root_dict) = root.get_dict_mut() else {
        return upstream_result;
    };
    let request_dict = match root_dict.find_dict_mut("request") {
        Some(request_dict) => request_dict,
        None => return upstream_result,
    };

    // We don't want to send the information in the hw dictionary,
    // but the protocol specification requires it to be present. All
    // its fields have default values and are therefore optional. We
    // therefore remain spec-compliant by simply sending an empty hw
    // dictionary. (تعليق الأصل)
    if let Some(hw_dict) = request_dict.find_dict_mut("hw") {
        hw_dict.clear();
    }

    if let Some(apps) = request_dict.find_list_mut("apps") {
        for app in apps.iter_mut() {
            let app_dict = match app.get_dict_mut() {
                Some(app_dict) => app_dict,
                None => continue,
            };
            app_dict.remove("lang");

            if let Some(events) = app_dict.find_list_mut("events") {
                for event in events.iter_mut() {
                    if let Some(event_dict) = event.get_dict_mut() {
                        event_dict.remove("download_time_ms");
                    }
                }
            }
        }
    }

    // base::WriteJson(*root).value_or(std::move(upstream_result))
    write_json(&root).unwrap_or(upstream_result)
}

/// مقابل `update_client::PrivacyPreservingProtocolHandlerFactory`
/// في الأصل.
pub struct PrivacyPreservingProtocolHandlerFactory {
    upstream_factory: Box<dyn ProtocolHandlerFactory>,
    upstream_serializer_factory: UpstreamSerializerFactory,
}

impl PrivacyPreservingProtocolHandlerFactory {
    /// في الأصل `CreateParser` يبني `ProtocolHandlerFactoryJSON`
    /// و`CreateSerializer` يبني الـserializer الحافظ للخصوصية؛
    /// هنا مصنعا المنبع محقونان عند حد الربط (UPD-14).
    pub fn new(
        upstream_factory: Box<dyn ProtocolHandlerFactory>,
        upstream_serializer_factory: UpstreamSerializerFactory,
    ) -> Self {
        Self {
            upstream_factory,
            upstream_serializer_factory,
        }
    }
}

impl ProtocolHandlerFactory for PrivacyPreservingProtocolHandlerFactory {
    fn create_parser(&self) -> Box<dyn ProtocolParser> {
        // We're not interested in changing this behavior. Mirror
        // upstream. (تعليق الأصل)
        self.upstream_factory.create_parser()
    }

    fn create_serializer(&self) -> Box<dyn ProtocolSerializer> {
        Box::new(PrivacyPreservingProtocolSerializer::new(
            std::rc::Rc::clone(&self.upstream_serializer_factory),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::base_value::Value;

    // ناتج المنبع المبني من بيانات test_util.cc (انظر رأس الملف):
    // نفس الحقول والقيم الظاهرة، مع hw ممتلئ وlang و
    // download_time_ms التي يزيلها الأصل. القيم الموسومة بنجمة
    // في التعليق بيانات من عندنا لأن الـregex يطابقها بأنماط.
    const UPSTREAM_RESULT: &str = concat!(
        r#"{"request":{"@os":"linux","@updater":"prod_id","#,
        r#""acceptformat":"crx3,puff","#,
        r#""apps":[{"ap":"ap1","appid":"id1","attr":"1","#,
        r#""brand":"BRND","cohort":"c1","cohorthint":"ch1","cohortname":"cn1","#,
        r#""data":[{"index":"foobar_install_data_index","name":"install"}],"#,
        r#""disabled":[{"reason":9384}],"enabled":false,"#,
        r#""events":[{"download_time_ms":9965,"eventresult":1},{"eventtype":63}],"#,
        r#""iid":"ins_id","installdate":-1,"#,
        r#""installedby":"location1","installsource":"source1","lang":"lang","#,
        r#""ping":{},"release_channel":"test","#,
        r#""updatecheck":{"rollback_allowed":true,"#,
        r#""targetversionprefix":"33.12","updatedisabled":true},"#,
        r#""version":"1.0"}],"arch":"x86_64","dedup":"cr","#,
        r#""dlpref":"cacheable","extra":"params","#,
        r#""hw":{"arch":"x86_64","sse":true},"ismachine":false,"#,
        r#""os":{"arch":"x86_64","deviceformfactor":"form_factor","#,
        r#""platform":"OS","version":"1.0"},"prodchannel":"channel","#,
        r#""prodversion":"1.0","protocol":"4.0","#,
        r#""requestid":"{15160585-8ADE-4D3C-839B-1281A6035D1F}","#,
        r#""sessionid":"{15160585-8ADE-4D3C-839B-1281A6035D1F}","#,
        r#""updaterchannel":"channel","updaterversion":"1.0"}}"#
    );

    // المثال المحسوس لregex الأصل في test_util.cc بعد الإزالة:
    // hw فارغ، بلا lang، بلا download_time_ms، وبقية الحقول كما هي.
    const EXPECTED_STRIPPED: &str = concat!(
        r#"{"request":{"@os":"linux","@updater":"prod_id","#,
        r#""acceptformat":"crx3,puff","#,
        r#""apps":[{"ap":"ap1","appid":"id1","attr":"1","#,
        r#""brand":"BRND","cohort":"c1","cohorthint":"ch1","cohortname":"cn1","#,
        r#""data":[{"index":"foobar_install_data_index","name":"install"}],"#,
        r#""disabled":[{"reason":9384}],"enabled":false,"#,
        r#""events":[{"eventresult":1},{"eventtype":63}],"#,
        r#""iid":"ins_id","installdate":-1,"#,
        r#""installedby":"location1","installsource":"source1","#,
        r#""ping":{},"release_channel":"test","#,
        r#""updatecheck":{"rollback_allowed":true,"#,
        r#""targetversionprefix":"33.12","updatedisabled":true},"#,
        r#""version":"1.0"}],"arch":"x86_64","dedup":"cr","#,
        r#""dlpref":"cacheable","extra":"params","#,
        r#""hw":{},"ismachine":false,"#,
        r#""os":{"arch":"x86_64","deviceformfactor":"form_factor","#,
        r#""platform":"OS","version":"1.0"},"prodchannel":"channel","#,
        r#""prodversion":"1.0","protocol":"4.0","#,
        r#""requestid":"{15160585-8ADE-4D3C-839B-1281A6035D1F}","#,
        r#""sessionid":"{15160585-8ADE-4D3C-839B-1281A6035D1F}","#,
        r#""updaterchannel":"channel","updaterversion":"1.0"}}"#
    );

    struct FixedUpstreamSerializer(&'static str);
    impl ProtocolSerializer for FixedUpstreamSerializer {
        fn serialize(&self, _request: &ProtocolRequest) -> String {
            self.0.to_string()
        }
    }

    // انعكاس حالة الأصل الوحيدة:
    // TEST(PrivacyPreservingProtocolSerializer,
    //      StripsPrivacySensitiveData)
    #[test]
    fn strips_privacy_sensitive_data() {
        let serializer = PrivacyPreservingProtocolSerializer::new(std::rc::Rc::new(|| {
            Box::new(FixedUpstreamSerializer(UPSTREAM_RESULT)) as Box<dyn ProtocolSerializer>
        }));
        assert_eq!(serializer.serialize(&ProtocolRequest), EXPECTED_STRIPPED);
    }

    // فروع من عندنا على ترتيب فروع الأصل:

    #[test]
    fn invalid_json_returns_upstream_unchanged() {
        assert_eq!(
            strip_privacy_sensitive_data("not json".to_string()),
            "not json"
        );
    }

    #[test]
    fn non_dict_root_returns_upstream_unchanged() {
        assert_eq!(strip_privacy_sensitive_data("[1,2]".to_string()), "[1,2]");
    }

    #[test]
    fn missing_request_dict_returns_upstream_unchanged() {
        assert_eq!(
            strip_privacy_sensitive_data(r#"{"other":{}}"#.to_string()),
            r#"{"other":{}}"#
        );
    }

    #[test]
    fn missing_hw_and_apps_still_rewrites_sorted() {
        assert_eq!(
            strip_privacy_sensitive_data(r#"{"request":{"b":1,"a":2}}"#.to_string()),
            r#"{"request":{"a":2,"b":1}}"#
        );
    }

    #[test]
    fn non_dict_app_and_event_are_skipped() {
        assert_eq!(
            strip_privacy_sensitive_data(
                r#"{"request":{"apps":[42,{"events":[7,{"download_time_ms":5,"eventtype":1}],"lang":"en"}]}}"#
                    .to_string()
            ),
            r#"{"request":{"apps":[42,{"events":[7,{"eventtype":1}]}]}}"#
        );
    }

    struct FakeUpstreamFactory;
    struct FakeParser;
    impl ProtocolParser for FakeParser {}
    impl ProtocolHandlerFactory for FakeUpstreamFactory {
        fn create_parser(&self) -> Box<dyn ProtocolParser> {
            Box::new(FakeParser)
        }
        fn create_serializer(&self) -> Box<dyn ProtocolSerializer> {
            Box::new(FixedUpstreamSerializer(UPSTREAM_RESULT))
        }
    }

    #[test]
    fn handler_factory_mirrors_upstream_parser_and_strips_serializer() {
        // CreateParser يعكس المنبع، وCreateSerializer يرجع
        // الحافظ للخصوصية كما في الأصل.
        let factory = PrivacyPreservingProtocolHandlerFactory::new(
            Box::new(FakeUpstreamFactory),
            std::rc::Rc::new(|| {
                Box::new(FixedUpstreamSerializer(UPSTREAM_RESULT)) as Box<dyn ProtocolSerializer>
            }),
        );
        let _parser = factory.create_parser();
        assert_eq!(
            factory.create_serializer().serialize(&ProtocolRequest),
            EXPECTED_STRIPPED
        );
    }

    #[test]
    fn value_type_is_used() {
        // تأكيد أن تمثيل القيمة هو المستعمل فعلًا في الفروع.
        assert!(matches!(json_read("{}"), Some(Value::Dict(_))));
    }
}
