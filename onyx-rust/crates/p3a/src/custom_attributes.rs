/* Copyright (c) 2026 The Brave Authors. All rights reserved.
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this file,
 * You can obtain one at https://mozilla.org/MPL/2.0/. */

//! السمات المخصصة — ترجمة حرفية إلى Rust من brave-core
//! (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفان بترتيب الأصل وفروعهما حرفيًا:
//! - `components/p3a_utils/custom_attributes.h`
//! - `components/p3a_utils/custom_attributes.cc`
//!
//! لا اختبار أصلي مباشر لهذه الوحدة في اللقطة؛ اختبار
//! أسفل الملف من عندنا على تمرير النداء.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `EventRelay::GetInstance()` مفردة عالمية في الأصل؛
//!   هنا تمرَّر نسخة المرحّل صراحة (انظر
//!   [`crate::event_relay`])، فتختلف الواجهة بوسيط
//!   المرحّل فقط والمفردة عند حد الربط.

use crate::event_relay::EventRelay;

// Sets a custom attribute value, which can be included
// in any metric report, depending on metric configuration.
// If nullopt is provided for attribute_value, the attribute
// will be cleared.
/// يقابل `p3a_utils::SetCustomAttribute(attribute_name,
/// attribute_value)`؛ وسيط المرحّل حد الربط (انظر رأس
/// الملف).
pub fn set_custom_attribute(
    relay: &mut EventRelay<'_>,
    attribute_name: &str,
    attribute_value: Option<&str>,
) {
    relay.notify_custom_attribute_set(attribute_name, attribute_value);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::event_relay::EventRelayObserver;

    #[derive(Default)]
    struct RecordingObserver {
        last: Option<(String, Option<String>)>,
    }

    impl EventRelayObserver for RecordingObserver {
        fn on_custom_attribute_set(&mut self, attribute_name: &str, attribute_value: Option<&str>) {
            self.last = Some((
                attribute_name.to_string(),
                attribute_value.map(str::to_string),
            ));
        }
    }

    #[test]
    fn forwards_set_and_clear() {
        let mut observer = RecordingObserver::default();
        {
            let mut relay = EventRelay::new();
            relay.add_observer(&mut observer);
            set_custom_attribute(&mut relay, "color", Some("blue"));
        }
        assert_eq!(
            observer.last,
            Some(("color".to_string(), Some("blue".to_string())))
        );

        {
            let mut relay = EventRelay::new();
            relay.add_observer(&mut observer);
            set_custom_attribute(&mut relay, "color", None);
        }
        assert_eq!(observer.last, Some(("color".to_string(), None)));
    }
}
