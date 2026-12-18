/* Copyright (c) 2026 The Brave Authors. All rights reserved.
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this file,
 * You can obtain one at https://mozilla.org/MPL/2.0/. */

//! مرحّل أحداث P3A — ترجمة حرفية إلى Rust من brave-core
//! (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفان بترتيب الأصل وفروعهما حرفيًا:
//! - `components/p3a_utils/event_relay.h`
//! - `components/p3a_utils/event_relay.cc`
//!
//! لا اختبار أصلي مباشر لهذه الوحدة في اللقطة؛
//! `test_event_relay_observer.{h,cc}` بديل اختبار في
//! الأصل يقابله بديل أسفل هذا الملف، واختباراتنا على
//! الإضافة والإزالة والإشعار.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `base::ObserverList<Observer>` و
//!   `base::CheckedObserver` و`base::NoDestructor`
//!   (Chromium، ليست في اللقطة): المراقبون هنا مراجع
//!   قابلة للتعديل في قائمة بترتيب الإضافة، والمفردة
//!   العالمية (`GetInstance`) عند حد الربط لأن ملكية
//!   المراجع العالمية لا تقابلها ملكية Rust بلا
//!   `unsafe`؛ المترجم سلوك القائمة والإشعار نفسه.
//!   إزالة مراقب أثناء الإشعار وسلامة التدمير في
//!   `CheckedObserver` عند حد الربط.

/// يقابل `EventRelay::Observer` بواجهته الوحيدة.
pub trait EventRelayObserver {
    /// يقابل `OnCustomAttributeSet(attribute_name,
    /// attribute_value)`.
    fn on_custom_attribute_set(&mut self, attribute_name: &str, attribute_value: Option<&str>);
}

/// يقابل `class EventRelay`؛ المفردة العالمية عند حد
/// الربط (انظر رأس الملف).
#[derive(Default)]
pub struct EventRelay<'a> {
    observers: Vec<&'a mut dyn EventRelayObserver>,
}

impl<'a> EventRelay<'a> {
    /// يقابل `EventRelay::EventRelay() = default`.
    pub fn new() -> Self {
        EventRelay::default()
    }

    /// يقابل `AddObserver(observer)`.
    pub fn add_observer(&mut self, observer: &'a mut dyn EventRelayObserver) {
        self.observers.push(observer);
    }

    /// يقابل `RemoveObserver(observer)`: إزالة المراقب
    /// نفسه بمعرّفه؛ المراقب هنا يُعرَّف بوسم يعيده
    /// [`EventRelayObserver`] ضمنيًا بعنوانه، فالإزالة
    /// بالفهرس عند حد الربط — انظر
    /// [`EventRelay::remove_observer_at`].
    pub fn remove_observer_at(&mut self, index: usize) {
        if index < self.observers.len() {
            self.observers.remove(index);
        }
    }

    /// عدد المراقبين الحاليين (لاختبارات الوحدة وحد
    /// الربط؛ لا مقابل مباشر في واجهة الأصل).
    pub fn observer_count(&self) -> usize {
        self.observers.len()
    }

    /// يقابل `NotifyCustomAttributeSet(attribute_name,
    /// attribute_value)`: إشعار كل مراقب بترتيب الإضافة
    /// كما `observers_.Notify(...)` في الأصل.
    pub fn notify_custom_attribute_set(
        &mut self,
        attribute_name: &str,
        attribute_value: Option<&str>,
    ) {
        for observer in &mut self.observers {
            observer.on_custom_attribute_set(attribute_name, attribute_value);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // يقابل TestEventRelayObserver في
    // components/p3a_utils/test_event_relay_observer.{h,cc}:
    // يخزن آخر قيمة لكل سمة، والمسح يخزن فارغًا؛
    // ScopedObservation على المفردة العالمية عند حد
    // الربط (انظر رأس الملف).
    #[derive(Default)]
    struct TestEventRelayObserver {
        attributes: std::collections::BTreeMap<String, Option<String>>,
        calls: usize,
    }

    impl TestEventRelayObserver {
        // يقابل GetCustomAttribute(attribute_name).
        fn get_custom_attribute(&self, attribute_name: &str) -> Option<String> {
            self.attributes.get(attribute_name).cloned().flatten()
        }
    }

    impl EventRelayObserver for TestEventRelayObserver {
        fn on_custom_attribute_set(&mut self, attribute_name: &str, attribute_value: Option<&str>) {
            self.calls += 1;
            self.attributes.insert(
                attribute_name.to_string(),
                attribute_value.map(str::to_string),
            );
        }
    }

    #[test]
    fn notify_in_add_order_and_remove() {
        let mut first = TestEventRelayObserver::default();
        let mut second = TestEventRelayObserver::default();
        {
            let mut relay = EventRelay::new();
            relay.add_observer(&mut first);
            relay.add_observer(&mut second);
            assert_eq!(relay.observer_count(), 2);
            relay.notify_custom_attribute_set("color", Some("blue"));
            relay.remove_observer_at(0);
            assert_eq!(relay.observer_count(), 1);
            relay.notify_custom_attribute_set("color", None);
        }
        assert_eq!(first.calls, 1);
        assert_eq!(first.get_custom_attribute("color").as_deref(), Some("blue"));
        assert_eq!(second.calls, 2);
        // المسح بقيمة فارغة يخزن فارغًا كما الأصل.
        assert_eq!(second.get_custom_attribute("color"), None);
        assert_eq!(second.get_custom_attribute("never_set"), None);
    }

    #[test]
    fn notify_without_observers_is_silent() {
        let mut relay = EventRelay::new();
        relay.notify_custom_attribute_set("size", Some("large"));
        assert_eq!(relay.observer_count(), 0);
    }
}
