// Copyright (c) 2021 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! ترجمة حرفية من
//! `components/permissions/permission_lifetime_manager.h`
//! و`.cc` في brave-core 1.104.1، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b`.
//! حدود: `HostContentSettingsMap` و`WallClockTimer`
//! و`SequencedTaskRunner` وhistograms عند
//! [`crate::bounds`]؛ `KeyedService` وملاحظة
//! `ScopedObservation` عند حد الربط (المنشئ هنا لا
//! يسجل ملاحظة، و`on_content_setting_changed` تُستدعى
//! من الحد). `base::Time::Now()` يمرَّر صراحة.
//! الملكية: الأصل `BindRepeating(Unretained(this))`
//! لرد تدمير الأصل و`WeakPtr` لمهمة الإعادة؛ هنا
//! المدير `Rc<RefCell<..>>` والردود تحمل `Weak`.
//! بند 19: ثلاثة DCHECK يقابلها `debug_assert!`.

use std::cell::RefCell;
use std::rc::{Rc, Weak};

use crate::bounds::{
    permission_decision_to_content_setting, BoundaryWebsiteSettingsRegistry,
    ContentSettingsPattern, ContentSettingsType, Gurl, HostContentSettingsMap, PermissionDecision,
    PermissionRequest, PrefRegistrySyncable, PrefServiceHandle, TaskRunner, Time, TimeDelta,
    UmaHistogram, WallClockTimer, WebsiteSettingsRegistryHandle,
};
use crate::permission_expiration_key::PermissionExpirationKey;
use crate::permission_expirations::PermissionExpirations;
use crate::permission_lifetime_pref_names::K_PERMISSION_LIFETIME_ROOT;
use crate::permission_origin_lifetime_monitor::PermissionOriginLifetimeMonitor;
use crate::permission_origins::PermissionOrigins;

const K_LIFETIME_24_HOURS_HISTOGRAM_NAME: &str = "Brave.PermissionLifetime.24Hours";
const K_LIFETIME_7_DAYS_HISTOGRAM_NAME: &str = "Brave.PermissionLifetime.7Days";

/// Keeps permission expirations and resets permissions
/// when a lifetime is expired.
/// يقابل `permissions::PermissionLifetimeManager`.
pub struct PermissionLifetimeManager {
    host_content_settings_map: Rc<RefCell<dyn HostContentSettingsMap>>,
    permission_origin_lifetime_monitor: Option<Box<dyn PermissionOriginLifetimeMonitor>>,
    permission_expirations: PermissionExpirations,
    expiration_timer: Box<dyn WallClockTimer>,
    task_runner: Box<dyn TaskRunner>,
    histogram: Box<dyn UmaHistogram>,
    current_scheduled_expiration_time: Time,
    is_currently_removing_permissions: bool,
    weak_self: Weak<RefCell<PermissionLifetimeManager>>,
}

impl PermissionLifetimeManager {
    /// يقابل `RegisterProfilePrefs`: قاموس الجذر ثم
    /// تسجيل الانتهاءات، بترتيب الأصل.
    pub fn register_profile_prefs(registry: &mut PrefRegistrySyncable) {
        registry.register_dictionary_pref(K_PERMISSION_LIFETIME_ROOT);
        PermissionExpirations::register_profile_prefs(registry);
    }

    /// يقابل المنشئ: يعيد ضبط المنتهي، ثم إن وُجد
    /// مراقب أصول أعاد ضبط كل أذونات النطاق وسجل ردّه.
    /// `now` يقابل `base::Time::Now()`.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        host_content_settings_map: Rc<RefCell<dyn HostContentSettingsMap>>,
        prefs: Option<PrefServiceHandle>,
        permission_origin_lifetime_monitor: Option<Box<dyn PermissionOriginLifetimeMonitor>>,
        expiration_timer: Box<dyn WallClockTimer>,
        task_runner: Box<dyn TaskRunner>,
        histogram: Box<dyn UmaHistogram>,
        now: Time,
    ) -> Rc<RefCell<Self>> {
        Self::with_website_settings_registry(
            host_content_settings_map,
            prefs,
            permission_origin_lifetime_monitor,
            expiration_timer,
            task_runner,
            histogram,
            now,
            Rc::new(BoundaryWebsiteSettingsRegistry::default()),
        )
    }

    /// كالمنشئ، بسجل أسماء أنواع يمرره حد الربط
    /// (انظر `PermissionExpirations::
    /// with_website_settings_registry`، بند 20).
    #[allow(clippy::too_many_arguments)]
    pub fn with_website_settings_registry(
        host_content_settings_map: Rc<RefCell<dyn HostContentSettingsMap>>,
        prefs: Option<PrefServiceHandle>,
        permission_origin_lifetime_monitor: Option<Box<dyn PermissionOriginLifetimeMonitor>>,
        expiration_timer: Box<dyn WallClockTimer>,
        task_runner: Box<dyn TaskRunner>,
        histogram: Box<dyn UmaHistogram>,
        now: Time,
        website_settings_registry: WebsiteSettingsRegistryHandle,
    ) -> Rc<RefCell<Self>> {
        // In incognito prefs is nullptr.
        let manager = Rc::new(RefCell::new(PermissionLifetimeManager {
            host_content_settings_map,
            permission_origin_lifetime_monitor,
            permission_expirations: PermissionExpirations::with_website_settings_registry(
                prefs,
                website_settings_registry,
            ),
            expiration_timer,
            task_runner,
            histogram,
            current_scheduled_expiration_time: Time::default(),
            is_currently_removing_permissions: false,
            weak_self: Weak::new(),
        }));
        manager.borrow_mut().weak_self = Rc::downgrade(&manager);
        manager
            .borrow_mut()
            .reset_expired_permissions_and_update_timer(now);
        let has_monitor = manager
            .borrow()
            .permission_origin_lifetime_monitor
            .is_some();
        if has_monitor {
            manager.borrow_mut().reset_all_domain_permissions();
            let weak = Rc::downgrade(&manager);
            if let Some(monitor) = manager
                .borrow_mut()
                .permission_origin_lifetime_monitor
                .as_mut()
            {
                monitor.set_on_permission_origin_destroyed_callback(Box::new(
                    move |origin_key: &str| {
                        if let Some(manager) = weak.upgrade() {
                            manager
                                .borrow_mut()
                                .on_permission_origin_destroyed(origin_key);
                        }
                    },
                ));
            }
        }
        manager
    }

    /// يقابل `Shutdown`: إسقاط الملاحظة (عند الحد)
    /// والمراقب وإيقاف المؤقّت.
    pub fn shutdown(&mut self) {
        self.permission_origin_lifetime_monitor = None;
        self.stop_expiration_timer();
    }

    /// Saves permission lifetime to prefs and restarts
    /// expiration timer if required.
    /// يقابل `PermissionDecided`؛ `now` يقابل
    /// `base::Time::Now()` في فرع العمر الزمني.
    pub fn permission_decided(
        &mut self,
        permission_request: &PermissionRequest,
        requesting_origin: &Gurl,
        embedding_origin: &Gurl,
        decision: PermissionDecision,
        now: Time,
    ) {
        if !permission_request.supports_lifetime()
            || (decision != PermissionDecision::KAllow && decision != PermissionDecision::KDeny)
        {
            // Only interested in ALLOW/BLOCK and non
            // one-time (Chromium geolocation-specific)
            // decisions.
            return;
        }
        let Some(lifetime) = permission_request.get_lifetime() else {
            // If no lifetime is set, then we don't need
            // to do anything here.
            return;
        };

        if decision == PermissionDecision::KAllow {
            let histogram_name = if lifetime == TimeDelta::hours(24) {
                Some(K_LIFETIME_24_HOURS_HISTOGRAM_NAME)
            } else if lifetime == TimeDelta::days(7) {
                Some(K_LIFETIME_7_DAYS_HISTOGRAM_NAME)
            } else {
                None
            };
            if let Some(histogram_name) = histogram_name {
                self.histogram
                    .uma_histogram_exact_linear(histogram_name, 1, 2);
            }
        }

        let content_type = permission_request.get_content_settings_type();
        if content_type == ContentSettingsType::DEFAULT {
            return;
        }
        let content_setting = permission_decision_to_content_setting(decision);

        if lifetime == TimeDelta::ZERO {
            debug_assert!(self.permission_origin_lifetime_monitor.is_some());
            // قرار عقد موثق (بندا 19/20): الأصل
            // `DCHECK(permission_origin_lifetime_monitor_)`
            // (`permission_lifetime_manager.cc:135`) ثم
            // يفك المؤشر بلا فحص (:137-138)، فغياب
            // المراقب انهيار في release أيضًا لا مسار
            // آمن؛ `expect` هنا ليس CHECK مخترعًا بل
            // يحفظ انهيار release الأصلي كما هو، بلا
            // تخفيف إلى مفتاح فارغ أو تخطٍّ صامت.
            // الاختبار المعزول
            // `zero_lifetime_without_monitor_dchecks`
            // يثبت الإيقاف في debug وrelease معًا.
            let key = self
                .permission_origin_lifetime_monitor
                .as_mut()
                .expect("DCHECK(permission_origin_lifetime_monitor_)")
                .subscribe_to_permission_origin_destruction(requesting_origin);
            if key.is_empty() {
                // There is no any active origin with this
                // key, so reset the permission right away.
                // PostTask is required because at this
                // point the permission is not stored in
                // HostContentSettingsMap yet.
                let weak = self.weak_self.clone();
                let requesting_origin = requesting_origin.clone();
                let embedding_origin = embedding_origin.clone();
                self.task_runner.post_task(Box::new(move || {
                    if let Some(manager) = weak.upgrade() {
                        manager.borrow_mut().reset_permission(
                            content_type,
                            &requesting_origin,
                            &embedding_origin,
                        );
                    }
                }));
                return;
            }
            self.permission_expirations.add_expiring_permission(
                content_type,
                PermissionExpirationKey::from_domain(&key),
                PermissionOrigins::new(
                    requesting_origin.clone(),
                    embedding_origin.clone(),
                    content_setting,
                ),
            );
        } else {
            let expiration_time = now + lifetime;
            self.permission_expirations.add_expiring_permission(
                content_type,
                PermissionExpirationKey::from_time(expiration_time),
                PermissionOrigins::new(
                    requesting_origin.clone(),
                    embedding_origin.clone(),
                    content_setting,
                ),
            );
            self.update_expiration_timer();
        }
    }

    /// يقابل `OnContentSettingChanged`
    /// (`content_settings::Observer`).
    pub fn on_content_setting_changed(
        &mut self,
        primary_pattern: &ContentSettingsPattern,
        secondary_pattern: &ContentSettingsPattern,
        content_type: ContentSettingsType,
    ) {
        if self.is_currently_removing_permissions {
            return;
        }
        // Don't try to do anything if a content_type is
        // not handled at all.
        if !self
            .permission_expirations
            .expirations()
            .contains_key(&content_type)
        {
            return;
        }
        let host_map = self.host_content_settings_map.clone();
        let remove_predicate = |origins: &PermissionOrigins| {
            if primary_pattern.is_valid() && !primary_pattern.matches(origins.requesting_origin()) {
                return false;
            }
            if secondary_pattern.is_valid()
                && !secondary_pattern.matches(origins.embedding_origin())
            {
                return false;
            }
            // Types registered only in
            // PermissionSettingsRegistry (e.g.
            // GEOLOCATION_WITH_OPTIONS) cannot be queried
            // via GetContentSetting(), which requires
            // ContentSettingsRegistry registration.
            // ContentSettingsPref only fires the
            // notification when the value actually
            // changed, so a matching pattern is sufficient
            // to remove the expiration. PLM's own resets
            // are already guarded by
            // is_currently_removing_permissions_.
            if !content_type.is_in_content_settings_registry() {
                return true;
            }
            host_map.borrow().get_content_setting(
                origins.requesting_origin(),
                origins.embedding_origin(),
                content_type,
            ) != origins.content_setting()
        };
        if !self
            .permission_expirations
            .remove_expiring_permissions(content_type, &remove_predicate)
        {
            return;
        }
        self.update_expiration_timer();
    }

    /// يقابل `RestartExpirationTimerForTesting`: إيقاف
    /// وإعادة إنشاء المؤقّت (هنا يستبدله المستدعي)
    /// وتحديثه.
    pub fn restart_expiration_timer_for_testing(&mut self, new_timer: Box<dyn WallClockTimer>) {
        self.stop_expiration_timer();
        // Recreate timer to acknowledge a new task runnner.
        self.expiration_timer = new_timer;
        self.update_expiration_timer();
    }

    /// Restarts/stops Expiration timer if required.
    fn update_expiration_timer(&mut self) {
        let mut nearest_expiration_time = Time::max();
        for key_expirations_map in self.permission_expirations.expirations().values() {
            let Some((first_key, _)) = key_expirations_map.iter().next() else {
                continue;
            };
            if !first_key.is_time_key() {
                continue;
            }
            nearest_expiration_time = nearest_expiration_time.min(first_key.time());
        }
        if nearest_expiration_time == Time::max() {
            // Nothing to wait for. Stop the timer and return.
            self.stop_expiration_timer();
            return;
        }
        if self.current_scheduled_expiration_time == nearest_expiration_time {
            // Timer is already correct. Do nothing.
            debug_assert!(self.expiration_timer.is_running());
            return;
        }
        self.current_scheduled_expiration_time = nearest_expiration_time;
        let weak = self.weak_self.clone();
        self.expiration_timer.start(
            self.current_scheduled_expiration_time,
            Box::new(move || {
                if let Some(manager) = weak.upgrade() {
                    manager.borrow_mut().on_expiration_timer();
                }
            }),
        );
    }

    /// Stops Expiration timer.
    fn stop_expiration_timer(&mut self) {
        self.expiration_timer.stop();
        self.current_scheduled_expiration_time = Time::default();
    }

    fn on_expiration_timer(&mut self) {
        debug_assert!(!self.current_scheduled_expiration_time.is_null());
        let current = self.current_scheduled_expiration_time;
        self.reset_expired_permissions_and_update_timer(current);
    }

    fn reset_expired_permissions_and_update_timer(&mut self, current_expiration_time: Time) {
        // base::AutoReset<bool> في الأصل: يحفظ السابق
        // ويعيده، ويغطي تحديث المؤقّت أيضًا.
        let previous = self.is_currently_removing_permissions;
        self.is_currently_removing_permissions = true;
        let expired = self
            .permission_expirations
            .remove_expired_permissions_at(current_expiration_time);
        for (content_type, expiring_permissions) in &expired {
            for expiring_permission in expiring_permissions {
                self.reset_permission(
                    *content_type,
                    expiring_permission.requesting_origin(),
                    expiring_permission.embedding_origin(),
                );
            }
        }
        self.update_expiration_timer();
        self.is_currently_removing_permissions = previous;
    }

    fn on_permission_origin_destroyed(&mut self, origin_key: &str) {
        let previous = self.is_currently_removing_permissions;
        self.is_currently_removing_permissions = true;
        let expired = self
            .permission_expirations
            .remove_expired_permissions_domain(origin_key);
        for (content_type, expiring_permissions) in &expired {
            for expiring_permission in expiring_permissions {
                self.reset_permission(
                    *content_type,
                    expiring_permission.requesting_origin(),
                    expiring_permission.embedding_origin(),
                );
            }
        }
        self.is_currently_removing_permissions = previous;
    }

    fn reset_all_domain_permissions(&mut self) {
        let previous = self.is_currently_removing_permissions;
        self.is_currently_removing_permissions = true;
        let expired = self.permission_expirations.remove_all_domain_permissions();
        for (content_type, expiring_permissions) in &expired {
            for expiring_permission in expiring_permissions {
                self.reset_permission(
                    *content_type,
                    expiring_permission.requesting_origin(),
                    expiring_permission.embedding_origin(),
                );
            }
        }
        self.is_currently_removing_permissions = previous;
    }

    fn reset_permission(
        &mut self,
        content_type: ContentSettingsType,
        requesting_origin: &Gurl,
        embedding_origin: &Gurl,
    ) {
        // Use SetPermissionSettingDefaultScope (nullopt =
        // delete/reset) rather than
        // SetContentSettingDefaultScope: the latter
        // CHECKs the type is in ContentSettingsRegistry,
        // which excludes types like
        // GEOLOCATION_WITH_OPTIONS that are registered
        // only in PermissionSettingsRegistry.
        self.host_content_settings_map
            .borrow_mut()
            .set_permission_setting_default_scope(
                requesting_origin,
                embedding_origin,
                content_type,
                None,
            );
    }

    /// للاختبار: حاوية الانتهاءات كما يراها صديق
    /// الاختبار في الأصل.
    pub fn permission_expirations(&self) -> &PermissionExpirations {
        &self.permission_expirations
    }
}

#[cfg(test)]
mod tests {
    //! انعكاس منطق `permission_lifetime_manager_unittest.cc`
    //! بقدر الحد: تجهيزة ببدائل (خريطة ذاكرة، مؤقّت
    //! يدوي، مهام يدوية) وحالات الأصل الجوهرية؛ تقدم
    //! الزمن الوهمي في الأصل يقابله إطلاق المؤقّت
    //! اليدوي وإعادة إنشاء المدير بوقت لاحق.

    use super::*;
    use crate::bounds::{
        ContentSetting, InMemoryHostContentSettingsMap, ManualTaskRunner, ManualWallClockTimer,
        PrefService, RecordingUmaHistogram, RequestType,
    };

    fn origin(s: &str) -> Gurl {
        Gurl::new(s)
    }
    fn now() -> Time {
        Time::from_delta_since_windows_epoch(TimeDelta::seconds(1_700_000_000))
    }

    struct Fixture {
        map: Rc<RefCell<InMemoryHostContentSettingsMap>>,
        prefs: PrefServiceHandle,
        timer: Rc<RefCell<ManualWallClockTimer>>,
        tasks: Rc<RefCell<ManualTaskRunner>>,
        histogram: Rc<RefCell<RecordingUmaHistogram>>,
        manager: Option<Rc<RefCell<PermissionLifetimeManager>>>,
    }

    impl Fixture {
        fn new() -> Self {
            Fixture {
                map: Rc::new(RefCell::new(InMemoryHostContentSettingsMap::new())),
                prefs: Rc::new(RefCell::new(PrefService::new())),
                timer: Rc::new(RefCell::new(ManualWallClockTimer::new())),
                tasks: Rc::new(RefCell::new(ManualTaskRunner::default())),
                histogram: Rc::new(RefCell::new(RecordingUmaHistogram::default())),
                manager: None,
            }
        }
        fn manager_at(&mut self, at: Time) -> Rc<RefCell<PermissionLifetimeManager>> {
            if self.manager.is_none() {
                let map: Rc<RefCell<dyn HostContentSettingsMap>> = self.map.clone();
                self.manager = Some(PermissionLifetimeManager::new(
                    map,
                    Some(self.prefs.clone()),
                    None,
                    Box::new(self.timer.clone()),
                    Box::new(self.tasks.clone()),
                    Box::new(self.histogram.clone()),
                    at,
                ));
            }
            self.manager.clone().unwrap()
        }
        fn reset_manager(&mut self) {
            if let Some(m) = self.manager.take() {
                m.borrow_mut().shutdown();
            }
            self.timer = Rc::new(RefCell::new(ManualWallClockTimer::new()));
        }
        fn decide(
            &mut self,
            o: &Gurl,
            t: ContentSettingsType,
            lifetime: TimeDelta,
            decision: PermissionDecision,
            at: Time,
        ) {
            let setting = permission_decision_to_content_setting(decision);
            self.map
                .borrow_mut()
                .set_content_setting_default_scope(o, o, t, setting);
            let mut request = PermissionRequest::new(true, RequestType::KOther, o.clone(), t);
            request.set_lifetime(Some(lifetime));
            let manager = self.manager_at(at);
            manager
                .borrow_mut()
                .permission_decided(&request, o, o, decision, at);
        }
        fn fire_timer(&self) {
            let callback = self.timer.borrow_mut().take_callback();
            if let Some(callback) = callback {
                callback();
            }
        }
        fn setting(&self, o: &Gurl, t: ContentSettingsType) -> ContentSetting {
            self.map.borrow().get_content_setting(o, o, t)
        }
    }

    #[test]
    fn set_and_reset_after_expiration() {
        for decision in [PermissionDecision::KAllow, PermissionDecision::KDeny] {
            let mut f = Fixture::new();
            let o = origin("https://example.com");
            let t = ContentSettingsType::NOTIFICATIONS;
            f.decide(&o, t, TimeDelta::seconds(5), decision, now());
            assert_eq!(
                f.setting(&o, t),
                permission_decision_to_content_setting(decision)
            );
            assert_eq!(
                f.timer.borrow().scheduled,
                Some(now() + TimeDelta::seconds(5))
            );
            f.fire_timer();
            // عاد للافتراضي ASK بعد الانتهاء.
            assert_eq!(f.setting(&o, t), ContentSetting::CONTENT_SETTING_ASK);
            assert_eq!(f.timer.borrow().scheduled, None);
        }
    }

    #[test]
    fn different_type_permissions_and_two_same_time() {
        let mut f = Fixture::new();
        let o = origin("https://example.com");
        let o2 = origin("https://brave.com");
        f.decide(
            &o,
            ContentSettingsType::NOTIFICATIONS,
            TimeDelta::seconds(5),
            PermissionDecision::KAllow,
            now(),
        );
        f.decide(
            &o2,
            ContentSettingsType::GEOLOCATION,
            TimeDelta::seconds(5),
            PermissionDecision::KAllow,
            now(),
        );
        f.fire_timer();
        assert_eq!(
            f.setting(&o, ContentSettingsType::NOTIFICATIONS),
            ContentSetting::CONTENT_SETTING_ASK
        );
        assert_eq!(
            f.setting(&o2, ContentSettingsType::GEOLOCATION),
            ContentSetting::CONTENT_SETTING_ASK
        );
    }

    #[test]
    fn two_permissions_big_time_difference() {
        let mut f = Fixture::new();
        let o = origin("https://example.com");
        let o2 = origin("https://brave.com");
        let t = ContentSettingsType::NOTIFICATIONS;
        f.decide(
            &o,
            t,
            TimeDelta::seconds(5),
            PermissionDecision::KAllow,
            now(),
        );
        f.decide(
            &o2,
            t,
            TimeDelta::hours(24),
            PermissionDecision::KAllow,
            now(),
        );
        // المؤقّت على الأقرب، وhistogram الـ24 ساعة سُجل.
        assert_eq!(
            f.timer.borrow().scheduled,
            Some(now() + TimeDelta::seconds(5))
        );
        assert_eq!(
            f.histogram.borrow().samples,
            vec![("Brave.PermissionLifetime.24Hours".to_string(), 1, 2)]
        );
        f.fire_timer();
        assert_eq!(f.setting(&o, t), ContentSetting::CONTENT_SETTING_ASK);
        assert_eq!(f.setting(&o2, t), ContentSetting::CONTENT_SETTING_ALLOW);
        assert_eq!(
            f.timer.borrow().scheduled,
            Some(now() + TimeDelta::hours(24))
        );
    }

    #[test]
    fn restore_after_restart_and_expired_restore() {
        let mut f = Fixture::new();
        let o = origin("https://example.com");
        let t = ContentSettingsType::NOTIFICATIONS;
        f.decide(
            &o,
            t,
            TimeDelta::seconds(5),
            PermissionDecision::KAllow,
            now(),
        );
        f.reset_manager();
        // إعادة تشغيل قبل الانتهاء: المؤقّت يُستعاد.
        let _ = f.manager_at(now() + TimeDelta::seconds(1));
        assert_eq!(
            f.timer.borrow().scheduled,
            Some(now() + TimeDelta::seconds(5))
        );
        assert_eq!(f.setting(&o, t), ContentSetting::CONTENT_SETTING_ALLOW);
        f.reset_manager();
        // إعادة تشغيل بعد الانتهاء: يُضبط فورًا في المنشئ.
        let _ = f.manager_at(now() + TimeDelta::seconds(10));
        assert_eq!(f.setting(&o, t), ContentSetting::CONTENT_SETTING_ASK);
        assert_eq!(f.timer.borrow().scheduled, None);
    }

    #[test]
    fn external_content_setting_change_removes_expiration() {
        let mut f = Fixture::new();
        let o = origin("https://example.com");
        let t = ContentSettingsType::NOTIFICATIONS;
        f.decide(
            &o,
            t,
            TimeDelta::seconds(5),
            PermissionDecision::KAllow,
            now(),
        );
        // تغيير خارجي للإعداد ثم إشعار المراقب.
        f.map.borrow_mut().set_content_setting_default_scope(
            &o,
            &o,
            t,
            ContentSetting::CONTENT_SETTING_BLOCK,
        );
        let pattern = ContentSettingsPattern::single_origin(&o);
        let manager = f.manager_at(now());
        manager
            .borrow_mut()
            .on_content_setting_changed(&pattern, &pattern, t);
        assert!(manager
            .borrow()
            .permission_expirations()
            .expirations()
            .is_empty());
        assert_eq!(f.timer.borrow().scheduled, None);
        // الإعداد الخارجي نفسه لا يُمس.
        assert_eq!(f.setting(&o, t), ContentSetting::CONTENT_SETTING_BLOCK);
    }

    #[test]
    fn ignored_decisions_and_no_lifetime_and_default_type() {
        let mut f = Fixture::new();
        let o = origin("https://example.com");
        let manager = f.manager_at(now());
        // قرار آخر (مؤقت/سؤال) يُتجاهل.
        let mut request = PermissionRequest::new(
            true,
            RequestType::KOther,
            o.clone(),
            ContentSettingsType::NOTIFICATIONS,
        );
        request.set_lifetime(Some(TimeDelta::seconds(5)));
        manager
            .borrow_mut()
            .permission_decided(&request, &o, &o, PermissionDecision::Other, now());
        // بلا عمر يُتجاهل.
        let request2 = PermissionRequest::new(
            true,
            RequestType::KOther,
            o.clone(),
            ContentSettingsType::NOTIFICATIONS,
        );
        manager.borrow_mut().permission_decided(
            &request2,
            &o,
            &o,
            PermissionDecision::KAllow,
            now(),
        );
        // نوع DEFAULT يُتجاهل بعد histogram.
        let mut request3 = PermissionRequest::new(
            true,
            RequestType::KOther,
            o.clone(),
            ContentSettingsType::DEFAULT,
        );
        request3.set_lifetime(Some(TimeDelta::days(7)));
        manager.borrow_mut().permission_decided(
            &request3,
            &o,
            &o,
            PermissionDecision::KAllow,
            now(),
        );
        assert!(manager
            .borrow()
            .permission_expirations()
            .expirations()
            .is_empty());
        assert_eq!(
            f.histogram.borrow().samples,
            vec![("Brave.PermissionLifetime.7Days".to_string(), 1, 2)]
        );
    }

    struct MockMonitor {
        subscribe_result: String,
        #[allow(clippy::type_complexity)]
        callback: Option<Box<dyn FnMut(&str)>>,
    }
    impl PermissionOriginLifetimeMonitor for MockMonitor {
        fn set_on_permission_origin_destroyed_callback(&mut self, callback: Box<dyn FnMut(&str)>) {
            self.callback = Some(callback);
        }
        fn subscribe_to_permission_origin_destruction(&mut self, _o: &Gurl) -> String {
            self.subscribe_result.clone()
        }
    }

    #[test]
    fn origin_monitor_domain_lifetime_and_destroyed() {
        let map = Rc::new(RefCell::new(InMemoryHostContentSettingsMap::new()));
        let prefs = Rc::new(RefCell::new(PrefService::new()));
        let timer = Rc::new(RefCell::new(ManualWallClockTimer::new()));
        let tasks = Rc::new(RefCell::new(ManualTaskRunner::default()));
        let histogram = Rc::new(RefCell::new(RecordingUmaHistogram::default()));
        // مراقب مشترك لنطلق رد التدمير كما Mock الأصل.
        struct SharedMonitor(Rc<RefCell<MockMonitor>>);
        impl PermissionOriginLifetimeMonitor for SharedMonitor {
            fn set_on_permission_origin_destroyed_callback(
                &mut self,
                callback: Box<dyn FnMut(&str)>,
            ) {
                self.0
                    .borrow_mut()
                    .set_on_permission_origin_destroyed_callback(callback);
            }
            fn subscribe_to_permission_origin_destruction(&mut self, o: &Gurl) -> String {
                self.0
                    .borrow_mut()
                    .subscribe_to_permission_origin_destruction(o)
            }
        }
        let monitor = Rc::new(RefCell::new(MockMonitor {
            subscribe_result: "example.com".to_string(),
            callback: None,
        }));
        let map_dyn: Rc<RefCell<dyn HostContentSettingsMap>> = map.clone();
        let manager = PermissionLifetimeManager::new(
            map_dyn,
            Some(prefs),
            Some(Box::new(SharedMonitor(monitor.clone()))),
            Box::new(timer.clone()),
            Box::new(tasks.clone()),
            Box::new(histogram),
            now(),
        );
        let o = origin("https://example.com");
        let t = ContentSettingsType::NOTIFICATIONS;
        map.borrow_mut().set_content_setting_default_scope(
            &o,
            &o,
            t,
            ContentSetting::CONTENT_SETTING_ALLOW,
        );
        let mut request = PermissionRequest::new(true, RequestType::KOther, o.clone(), t);
        request.set_lifetime(Some(TimeDelta::ZERO));
        manager.borrow_mut().permission_decided(
            &request,
            &o,
            &o,
            PermissionDecision::KAllow,
            now(),
        );
        // عمر نطاق: لا مؤقّت زمني.
        assert_eq!(timer.borrow().scheduled, None);
        assert_eq!(
            map.borrow().get_content_setting(&o, &o, t),
            ContentSetting::CONTENT_SETTING_ALLOW
        );
        // تدمير الأصل يعيد الضبط.
        let mut callback = monitor.borrow_mut().callback.take().unwrap();
        callback("example.com");
        assert_eq!(
            map.borrow().get_content_setting(&o, &o, t),
            ContentSetting::CONTENT_SETTING_ASK
        );
    }

    #[test]
    fn empty_subscribe_key_posts_reset_task() {
        let map = Rc::new(RefCell::new(InMemoryHostContentSettingsMap::new()));
        let tasks = Rc::new(RefCell::new(ManualTaskRunner::default()));
        let monitor = MockMonitor {
            subscribe_result: String::new(),
            callback: None,
        };
        let map_dyn: Rc<RefCell<dyn HostContentSettingsMap>> = map.clone();
        let manager = PermissionLifetimeManager::new(
            map_dyn,
            Some(Rc::new(RefCell::new(PrefService::new()))),
            Some(Box::new(monitor)),
            Box::new(Rc::new(RefCell::new(ManualWallClockTimer::new()))),
            Box::new(tasks.clone()),
            Box::new(Rc::new(RefCell::new(RecordingUmaHistogram::default()))),
            now(),
        );
        let o = origin("https://example.com");
        let t = ContentSettingsType::NOTIFICATIONS;
        map.borrow_mut().set_content_setting_default_scope(
            &o,
            &o,
            t,
            ContentSetting::CONTENT_SETTING_ALLOW,
        );
        let mut request = PermissionRequest::new(true, RequestType::KOther, o.clone(), t);
        request.set_lifetime(Some(TimeDelta::ZERO));
        manager.borrow_mut().permission_decided(
            &request,
            &o,
            &o,
            PermissionDecision::KAllow,
            now(),
        );
        // الإعادة مهمة مؤجلة لا فورية كما الأصل.
        assert_eq!(tasks.borrow().pending(), 1);
        assert_eq!(
            map.borrow().get_content_setting(&o, &o, t),
            ContentSetting::CONTENT_SETTING_ALLOW
        );
        tasks.borrow_mut().run_all();
        assert_eq!(
            map.borrow().get_content_setting(&o, &o, t),
            ContentSetting::CONTENT_SETTING_ASK
        );
    }

    #[test]
    #[should_panic]
    fn zero_lifetime_without_monitor_dchecks() {
        // DCHECK(permission_origin_lifetime_monitor_)
        // (`permission_lifetime_manager.cc:135`) في
        // debug، وفك مؤشر فارغ بلا فحص (:137-138) في
        // release: إيقاف في الحالتين كما الأصل، لا
        // مسار آمن (بندا 19/20).
        let mut f = Fixture::new();
        let o = origin("https://example.com");
        f.decide(
            &o,
            ContentSettingsType::NOTIFICATIONS,
            TimeDelta::ZERO,
            PermissionDecision::KAllow,
            now(),
        );
    }

    #[test]
    fn wallet_accounts_type_removed_on_matching_change() {
        // مراجعة 7: BRAVE_WALLET_ACCOUNTS غير مسجل في
        // ContentSettingsRegistry، فمطابقة النمط وحدها
        // تزيل الانتهاء ولو لم يتغير الإعداد المرئي.
        let mut f = Fixture::new();
        let o = origin("https://example.com");
        let t = ContentSettingsType::BRAVE_WALLET_ACCOUNTS;
        f.decide(
            &o,
            t,
            TimeDelta::seconds(5),
            PermissionDecision::KAllow,
            now(),
        );
        let pattern = ContentSettingsPattern::single_origin(&o);
        let manager = f.manager_at(now());
        manager
            .borrow_mut()
            .on_content_setting_changed(&pattern, &pattern, t);
        assert!(manager
            .borrow()
            .permission_expirations()
            .expirations()
            .is_empty());
    }

    #[test]
    fn partially_and_fully_expired_restore_after_restart() {
        // انعكاس PartiallyExpiredRestoreAfterRestart و
        // ClearAllExpiredAfterRestart بقدر الحد.
        let mut f = Fixture::new();
        let o = origin("https://example.com");
        let o2 = origin("https://brave.com");
        let t = ContentSettingsType::NOTIFICATIONS;
        f.decide(&o, t, TimeDelta::days(5), PermissionDecision::KAllow, now());
        f.decide(
            &o2,
            t,
            TimeDelta::seconds(5),
            PermissionDecision::KAllow,
            now(),
        );
        f.reset_manager();
        let _ = f.manager_at(now() + TimeDelta::seconds(5));
        assert_eq!(f.setting(&o2, t), ContentSetting::CONTENT_SETTING_ASK);
        assert_eq!(f.setting(&o, t), ContentSetting::CONTENT_SETTING_ALLOW);
        assert_eq!(f.timer.borrow().scheduled, Some(now() + TimeDelta::days(5)));
        f.reset_manager();
        let _ = f.manager_at(now() + TimeDelta::days(5));
        assert_eq!(f.setting(&o, t), ContentSetting::CONTENT_SETTING_ASK);
        assert_eq!(f.timer.borrow().scheduled, None);
    }

    #[test]
    fn register_profile_prefs_order() {
        let mut registry = PrefRegistrySyncable::default();
        PermissionLifetimeManager::register_profile_prefs(&mut registry);
        assert_eq!(
            registry.registered_dictionary_prefs,
            vec![
                "permission_lifetime".to_string(),
                "permission_lifetime.expirations".to_string()
            ]
        );
    }
}
