/* Copyright (c) 2026 The Brave Authors. All rights reserved.
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this file,
 * You can obtain one at https://mozilla.org/MPL/2.0/. */

//! خدمة سجل تشخيص PSST — ترجمة حرفية إلى Rust من brave-core
//! (MPL 2.0)، commit `94b90e57081f23ad4fed2e803cd5f06a5708a85b`
//! (1.104.1)، الملفات:
//! - `components/psst/core/browser/psst_log_service.h`
//! - `components/psst/core/browser/psst_log_service.cc`
//! - اختباراتها `psst_log_service_unittest.cc` منعكسة أسفل الملف
//!   بنفس البيانات والترتيب.
//!
//! حدود Chromium بأسماء الأصل بلا تنفيذ مخترع (عيب PSST-09):
//! `net::registry_controlled_domains::GetDomainAndRegistry`
//! (قائمة النطاقات العامة PSL) يصل كمحلّل حدّي؛ الافتراضي هنا
//! يعيد فارغًا فيسقط `GetSite` إلى الـhost كما فرع الأصل،
//! واختبار eTLD+1 يحقن محلّلًا يحاكي PSL عند نقطة الحد.
//! `KeyedService` و`WeakPtr` حدّيان: `Shutdown` يفرّغ الإدخالات
//! ويعلّم الإبطال. لا إيقاف فوري في هذا الملف.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;

use crate::bounds::{write_json, DictValue, GUrl, Time, Value};
use crate::psst_ui_common::{PsstLogEntry, PsstLogLevel, PsstLogSource};

/// حد ربط Chromium:
/// `net::registry_controlled_domains::GetDomainAndRegistry(url,
/// INCLUDE_PRIVATE_REGISTRIES)` — eTLD+1 أو فارغ.
pub type DomainAndRegistry = Box<dyn Fn(&GUrl) -> String>;

/// `GetSite` في الـnamespace المجهول — تعليق الأصل: eTLD+1،
/// مع السقوط إلى الـhost للروابط بلا سجل (عناوين IP وlocalhost)
/// حتى يبقى الإدخال منسوبًا.
fn get_site(url: &GUrl, get_domain_and_registry: &DomainAndRegistry) -> String {
    if !url.is_valid() {
        return String::new();
    }
    let site = get_domain_and_registry(url);
    if site.is_empty() {
        url.host().to_string()
    } else {
        site
    }
}

/// `PsstLogService::Observer` بدالتيه الافتراضيتين الفارغتين.
pub trait Observer {
    /// `OnPsstLogEntryAdded(entry)`.
    fn on_psst_log_entry_added(&mut self, _entry: &PsstLogEntry) {}
    /// `OnPsstLogCleared()`.
    fn on_psst_log_cleared(&mut self) {}
}

/// مرجع المراقب كما مؤشر الأصل: الإزالة بالهوية نفسها.
pub type ObserverPtr = Rc<RefCell<dyn Observer>>;

/// `class PsstLogService : public KeyedService` — تعليق الأصل:
/// خط زمن واحد في الذاكرة لتشخيص تدفق PSST لبروفايل واحد، يظهر
/// على brave://psst-internals؛ تدفق المتصفح والسكربتات المحقونة
/// (عبر `mojom::PsstLogSink`) يكتبان هنا فتتشابك إدخالاتهما
/// بالترتيب. الإدخالات لا تُحفظ ولا تُرسل خارج الجهاز أبدًا،
/// والخدمة لا تُنشأ لبروفايلات off-the-record أو عند إطفاء
/// feature PSST (انظر `PsstLogServiceFactory` خارج المكوّن).
pub struct PsstLogService {
    entries: VecDeque<PsstLogEntry>,
    observers: Vec<ObserverPtr>,
    get_domain_and_registry: DomainAndRegistry,
    weak_ptrs_invalidated: bool,
}

impl Default for PsstLogService {
    fn default() -> Self {
        Self::new()
    }
}

impl PsstLogService {
    /// `kMaxLogEntries` — تعليق الأصل: أقدم الإدخالات تُسقط بعد
    /// هذا العدد.
    pub const K_MAX_LOG_ENTRIES: usize = 1000;

    /// المنشئ الافتراضي؛ محلّل PSL الحدّي يعيد فارغًا فيسقط
    /// الموقع إلى الـhost (عيب PSST-09).
    pub fn new() -> Self {
        Self::with_domain_and_registry(Box::new(|_| String::new()))
    }

    /// المنشئ مع محلّل `GetDomainAndRegistry` الحدّي محقونًا.
    pub fn with_domain_and_registry(get_domain_and_registry: DomainAndRegistry) -> Self {
        Self {
            entries: VecDeque::new(),
            observers: Vec::new(),
            get_domain_and_registry,
            weak_ptrs_invalidated: false,
        }
    }

    /// `AddObserver(observer)`.
    pub fn add_observer(&mut self, observer: ObserverPtr) {
        self.observers.push(observer);
    }

    /// `RemoveObserver(observer)` بالهوية.
    pub fn remove_observer(&mut self, observer: &ObserverPtr) {
        self.observers
            .retain(|candidate| !Rc::ptr_eq(candidate, observer));
    }

    /// `AddEntry(source, level, tab_id, url, message, data)`
    /// بفروع `psst_log_service.cc` وترتيبها.
    pub fn add_entry(
        &mut self,
        source: PsstLogSource,
        level: PsstLogLevel,
        tab_id: Option<i32>,
        url: &GUrl,
        message: &str,
        data: Option<DictValue>,
    ) {
        let mut entry = PsstLogEntry {
            timestamp_ms: Time::now().in_milliseconds_f_since_unix_epoch_ignoring_null(),
            tab_id,
            level,
            source,
            site: get_site(url, &self.get_domain_and_registry),
            message: message.to_string(),
            data: None,
        };
        if let Some(data) = data {
            if !data.is_empty() {
                entry.data = Some(write_json(&Value::Dict(data)));
            }
        }

        if self.entries.len() >= Self::K_MAX_LOG_ENTRIES {
            self.entries.pop_front();
        }
        self.entries.push_back(entry);

        if let Some(back) = self.entries.back() {
            let back = back.clone_entry();
            for observer in &self.observers {
                observer.borrow_mut().on_psst_log_entry_added(&back);
            }
        }
    }

    /// `AddNativeEntry(level, tab_id, url, message, data)` —
    /// تعليق الأصل: يلحق إدخالًا من تدفق المتصفح، وهو بنطاق
    /// التبويب لا الإطار.
    pub fn add_native_entry(
        &mut self,
        level: PsstLogLevel,
        tab_id: Option<i32>,
        url: &GUrl,
        message: &str,
        data: Option<DictValue>,
    ) {
        self.add_entry(PsstLogSource::KNative, level, tab_id, url, message, data);
    }

    /// `GetEntries()` — تعليق الأصل: يعيد نسخة من الخط الزمني
    /// المخزن، الأقدم أولًا.
    pub fn get_entries(&self) -> Vec<PsstLogEntry> {
        self.entries.iter().map(PsstLogEntry::clone_entry).collect()
    }

    /// `Clear()` — تعليق الأصل: يسقط الخط الزمني كله، مع إشعار
    /// المراقبين بـ`OnPsstLogCleared()`. الفارغ لا إشعار كما
    /// الأصل.
    pub fn clear(&mut self) {
        if self.entries.is_empty() {
            return;
        }
        self.entries.clear();
        for observer in &self.observers {
            observer.borrow_mut().on_psst_log_cleared();
        }
    }

    /// `Shutdown()` من KeyedService — تعليق الأصل: إسقاط
    /// التشخيص مبكرًا، ومنع renderers ما زالت تحمل مرجعًا ضعيفًا
    /// من الوصول إلى خدمة نصف مفككة.
    pub fn shutdown(&mut self) {
        self.entries.clear();
        self.weak_ptrs_invalidated = true;
    }

    /// هل أُبطلت المراجع الضعيفة بـ`Shutdown` (حد WeakPtr).
    pub fn weak_ptrs_invalidated(&self) -> bool {
        self.weak_ptrs_invalidated
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bounds::json_read;

    #[derive(Default)]
    struct TestObserver {
        added_messages: Vec<String>,
        cleared_count: i32,
    }

    impl Observer for TestObserver {
        fn on_psst_log_entry_added(&mut self, entry: &PsstLogEntry) {
            self.added_messages.push(entry.message.clone());
        }
        fn on_psst_log_cleared(&mut self) {
            self.cleared_count += 1;
        }
    }

    /// محلّل PSL حدّي يحاكي GetDomainAndRegistry لبيانات
    /// اختبار الأصل فقط.
    fn test_domain_and_registry() -> DomainAndRegistry {
        Box::new(|url: &GUrl| {
            let host = url.host();
            if host == "deep.sub.example.co.uk" || host.ends_with(".example.co.uk") {
                "example.co.uk".to_string()
            } else if host == "a.example.com" || host.ends_with(".example.com") {
                "example.com".to_string()
            } else if host == "a.test" || host.ends_with(".test") {
                // .test بلا سجل عام في الأصل أيضًا فيسقط للـhost؛
                // هنا فارغ عمدًا.
                String::new()
            } else {
                String::new()
            }
        })
    }

    fn service() -> PsstLogService {
        PsstLogService::with_domain_and_registry(test_domain_and_registry())
    }

    /// `TEST_F(PsstLogServiceTest, EntriesAreReturnedInOrder)`.
    #[test]
    fn entries_are_returned_in_order() {
        let mut service = service();
        service.add_native_entry(
            PsstLogLevel::KInfo,
            Some(1),
            &GUrl::new("https://a.example.com/page"),
            "first",
            None,
        );
        service.add_entry(
            PsstLogSource::KScript,
            PsstLogLevel::KWarn,
            None,
            &GUrl::new("https://a.example.com/page"),
            "second",
            None,
        );

        let entries = service.get_entries();
        assert_eq!(entries.len(), 2);

        assert_eq!(entries[0].message, "first");
        assert_eq!(entries[0].source, PsstLogSource::KNative);
        assert_eq!(entries[0].level, PsstLogLevel::KInfo);
        assert_eq!(entries[0].tab_id, Some(1));

        assert_eq!(entries[1].message, "second");
        assert_eq!(entries[1].source, PsstLogSource::KScript);
        assert_eq!(entries[1].level, PsstLogLevel::KWarn);
        assert_eq!(entries[1].tab_id, None);

        assert!(entries[0].timestamp_ms <= entries[1].timestamp_ms);
        assert!(entries[0].timestamp_ms > 0.0);
    }

    /// `TEST_F(PsstLogServiceTest, SiteIsReducedToETldPlusOne)`.
    #[test]
    fn site_is_reduced_to_e_tld_plus_one() {
        let mut service = service();
        service.add_native_entry(
            PsstLogLevel::KInfo,
            Some(1),
            &GUrl::new("https://deep.sub.example.co.uk/a/b?c=d"),
            "message",
            None,
        );
        // No registry: falls back to the host.
        service.add_native_entry(
            PsstLogLevel::KInfo,
            Some(1),
            &GUrl::new("http://127.0.0.1:8080/x"),
            "message",
            None,
        );
        // Invalid URL: no site at all.
        service.add_native_entry(
            PsstLogLevel::KInfo,
            Some(1),
            &GUrl::default(),
            "message",
            None,
        );

        let entries = service.get_entries();
        assert_eq!(entries.len(), 3);
        assert_eq!(entries[0].site, "example.co.uk");
        assert_eq!(entries[1].site, "127.0.0.1");
        assert_eq!(entries[2].site, "");
    }

    /// `TEST_F(PsstLogServiceTest, DataIsSerializedAsJson)`.
    #[test]
    fn data_is_serialized_as_json() {
        let mut service = service();
        let mut data = DictValue::new();
        data.insert("key".to_string(), Value::String("value".to_string()));
        service.add_entry(
            PsstLogSource::KScript,
            PsstLogLevel::KDebug,
            Some(1),
            &GUrl::new("https://a.test/"),
            "message",
            Some(data),
        );
        // An empty dictionary is treated as no data.
        service.add_entry(
            PsstLogSource::KScript,
            PsstLogLevel::KDebug,
            Some(1),
            &GUrl::new("https://a.test/"),
            "message",
            Some(DictValue::new()),
        );

        let entries = service.get_entries();
        assert_eq!(entries.len(), 2);
        assert!(entries[0].data.is_some());
        assert_eq!(
            entries[0].data.as_deref().and_then(json_read),
            json_read(r#"{"key":"value"}"#)
        );
        assert!(entries[1].data.is_none());
    }

    /// `TEST_F(PsstLogServiceTest, OldestEntriesAreEvictedPastTheCap)`.
    #[test]
    fn oldest_entries_are_evicted_past_the_cap() {
        let mut service = service();
        const K_OVERFLOW: usize = 10;
        for i in 0..PsstLogService::K_MAX_LOG_ENTRIES + K_OVERFLOW {
            service.add_native_entry(
                PsstLogLevel::KInfo,
                Some(1),
                &GUrl::new("https://a.test/"),
                &i.to_string(),
                None,
            );
        }

        let entries = service.get_entries();
        assert_eq!(entries.len(), PsstLogService::K_MAX_LOG_ENTRIES);
        // The first `kOverflow` entries were dropped.
        assert_eq!(entries.first().map(|e| e.message.as_str()), Some("10"));
        assert_eq!(
            entries.last().map(|e| e.message.as_str()),
            Some(
                (PsstLogService::K_MAX_LOG_ENTRIES + K_OVERFLOW - 1)
                    .to_string()
                    .as_str()
            )
        );
    }

    /// `TEST_F(PsstLogServiceTest, ClearDiscardsEntries)`.
    #[test]
    fn clear_discards_entries() {
        let mut service = service();
        service.add_native_entry(
            PsstLogLevel::KInfo,
            Some(1),
            &GUrl::new("https://a.test/"),
            "message",
            None,
        );
        assert_eq!(service.get_entries().len(), 1);

        service.clear();
        assert!(service.get_entries().is_empty());
    }

    /// `TEST_F(PsstLogServiceTest, ObserversAreNotified)`.
    #[test]
    fn observers_are_notified() {
        let mut service = service();
        let observer = Rc::new(RefCell::new(TestObserver::default()));
        service.add_observer(Rc::clone(&observer) as ObserverPtr);

        service.add_native_entry(
            PsstLogLevel::KInfo,
            Some(1),
            &GUrl::new("https://a.test/"),
            "first",
            None,
        );
        service.add_native_entry(
            PsstLogLevel::KError,
            Some(1),
            &GUrl::new("https://a.test/"),
            "second",
            None,
        );
        service.clear();

        assert_eq!(
            observer.borrow().added_messages,
            vec!["first".to_string(), "second".to_string()]
        );
        assert_eq!(observer.borrow().cleared_count, 1);

        service.remove_observer(&(Rc::clone(&observer) as ObserverPtr));
        service.add_native_entry(
            PsstLogLevel::KInfo,
            Some(1),
            &GUrl::new("https://a.test/"),
            "third",
            None,
        );
        assert_eq!(observer.borrow().added_messages.len(), 2);
    }
}
