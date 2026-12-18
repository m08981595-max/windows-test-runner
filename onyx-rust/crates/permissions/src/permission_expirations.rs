// Copyright (c) 2021 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! ترجمة حرفية من
//! `components/permissions/permission_expirations.h`
//! و`.cc` في brave-core 1.104.1، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b`،
//! واختباراتها منعكسة من `permission_expirations_unittest.cc`.
//! حدود: `PrefService`/`PrefRegistrySyncable` وسجلا
//! إعدادات المحتوى عند [`crate::bounds`]؛ `flat_map`
//! في الأصل يقابلها `BTreeMap` بنفس الترتيب المرئي.
//! لا CHECK/NOTREACHED/DCHECK في الملف الأصلي.

use std::collections::BTreeMap;

use std::rc::Rc;

use crate::bounds::{
    BoundaryWebsiteSettingsRegistry, ContentSetting, ContentSettingsType, DictValue, ListValue,
    PrefRegistrySyncable, PrefServiceHandle, Time, Value, WebsiteSettingsRegistryHandle,
};
use crate::permission_expiration_key::PermissionExpirationKey;
use crate::permission_lifetime_pref_names::K_PERMISSION_LIFETIME_EXPIRATIONS;
use crate::permission_origins::PermissionOrigins;

// Pref data keys.
const K_REQUESTING_ORIGIN_KEY: &str = "ro";
const K_EMBEDDING_ORIGIN_KEY: &str = "eo";
const K_CONTENT_SETTING_KEY: &str = "cs";

/// يقابل `PermissionExpirations::ExpiringPermissions`.
pub type ExpiringPermissions = Vec<PermissionOrigins>;
/// يقابل `PermissionExpirations::KeyExpirationsMap`.
pub type KeyExpirationsMap = BTreeMap<PermissionExpirationKey, ExpiringPermissions>;
/// يقابل `PermissionExpirations::TypeKeyExpirationsMap`.
pub type TypeKeyExpirationsMap = BTreeMap<ContentSettingsType, KeyExpirationsMap>;
/// يقابل `PermissionExpirations::ExpiredPermissions`.
pub type ExpiredPermissions = BTreeMap<ContentSettingsType, ExpiringPermissions>;

/// Handles Add/Remove to a permissions expiration
/// container and syncs it with prefs.
/// يقابل `permissions::PermissionExpirations`.
/// `prefs` فارغ يقابل `nullptr` (التصفح الخفي).
pub struct PermissionExpirations {
    prefs: Option<PrefServiceHandle>,
    expirations: TypeKeyExpirationsMap,
    /// يقابل مفردة `WebsiteSettingsRegistry` في الأصل؛
    /// الاسم يمر من حد الربط (انظر `bounds`).
    website_settings_registry: WebsiteSettingsRegistryHandle,
}

impl PermissionExpirations {
    /// يقابل `RegisterProfilePrefs`: الأصل يضمن تسجيل
    /// إعدادات المحتوى كلها أولًا (حد سجل)، ثم يسجل
    /// قاموس الانتهاءات.
    pub fn register_profile_prefs(registry: &mut PrefRegistrySyncable) {
        registry.register_dictionary_pref(K_PERMISSION_LIFETIME_EXPIRATIONS);
    }

    pub fn new(prefs: Option<PrefServiceHandle>) -> Self {
        Self::with_website_settings_registry(
            prefs,
            Rc::new(BoundaryWebsiteSettingsRegistry::default()),
        )
    }

    /// كالمنشئ، بسجل أسماء يمرره حد الربط لأنواع
    /// مسجلة في سجل Chromium الكامل خارج الجدول
    /// التساعي في هذا الحد (بند 20).
    pub fn with_website_settings_registry(
        prefs: Option<PrefServiceHandle>,
        website_settings_registry: WebsiteSettingsRegistryHandle,
    ) -> Self {
        let mut this = PermissionExpirations {
            prefs,
            expirations: BTreeMap::new(),
            website_settings_registry,
        };
        this.read_expirations_from_prefs();
        this
    }

    /// Add expiring permission.
    pub fn add_expiring_permission(
        &mut self,
        content_type: ContentSettingsType,
        expiration_key: PermissionExpirationKey,
        permission_origins: PermissionOrigins,
    ) {
        self.expirations
            .entry(content_type)
            .or_default()
            .entry(expiration_key.clone())
            .or_default()
            .push(permission_origins);
        self.update_expirations_pref(content_type, &[expiration_key]);
    }

    /// Remove permission using `predicate`. Returns true
    /// if anything was removed.
    pub fn remove_expiring_permissions(
        &mut self,
        content_type: ContentSettingsType,
        predicate: &dyn Fn(&PermissionOrigins) -> bool,
    ) -> bool {
        // الأصل: `find` ويرجع `false` عند الغياب
        // (`permission_expirations.cc:68-73`)، ثم يكرّر
        // بمكرّرات الخريطة نفسها بلا بحث ثانٍ (:77-80)؛
        // هنا `let Some` و`retain` على المدخلات مباشرة
        // بنفس الترتيب والأثر، بلا unwrap (بند 20).
        let Some(key_expirations_map) = self.expirations.get_mut(&content_type) else {
            return false;
        };
        let mut expiration_keys_to_update_prefs: Vec<PermissionExpirationKey> = Vec::new();
        key_expirations_map.retain(|expiration_key, expiring_permissions| {
            let before = expiring_permissions.len();
            expiring_permissions.retain(|origins| !predicate(origins));
            if expiring_permissions.len() != before {
                expiration_keys_to_update_prefs.push(expiration_key.clone());
            }
            // Remove empty nested containers.
            !expiring_permissions.is_empty()
        });
        if expiration_keys_to_update_prefs.is_empty() {
            return false;
        }
        if self
            .expirations
            .get(&content_type)
            .map(|m| m.is_empty())
            .unwrap_or(false)
        {
            self.expirations.remove(&content_type);
        }
        self.update_expirations_pref(content_type, &expiration_keys_to_update_prefs);
        true
    }

    /// Remove expired permissions up to `current_time`
    /// inclusive (`upper_bound` في الأصل؛ تعليقه يقول
    /// عكس ذلك).
    pub fn remove_expired_permissions_at(&mut self, current_time: Time) -> ExpiredPermissions {
        let expiration_key = PermissionExpirationKey::from_time(current_time);
        self.remove_expired_permissions_impl(&|key_expirations| {
            // [begin, upper_bound(key))
            key_expirations
                .keys()
                .filter(|k| *k <= &expiration_key)
                .cloned()
                .collect()
        })
    }

    /// Remove expired permissions with exact `domain`.
    pub fn remove_expired_permissions_domain(&mut self, domain: &str) -> ExpiredPermissions {
        let expiration_key = PermissionExpirationKey::from_domain(domain);
        self.remove_expired_permissions_impl(&|key_expirations| {
            // equal_range(key)
            key_expirations
                .keys()
                .filter(|k| *k == &expiration_key)
                .cloned()
                .collect()
        })
    }

    /// Remove expired permissions with a domain as a key.
    pub fn remove_all_domain_permissions(&mut self) -> ExpiredPermissions {
        let expiration_key = PermissionExpirationKey::from_time(Time::max());
        self.remove_expired_permissions_impl(&|key_expirations| {
            // (upper_bound(Time::Max), end)
            key_expirations
                .keys()
                .filter(|k| *k > &expiration_key)
                .cloned()
                .collect()
        })
    }

    pub fn expirations(&self) -> &TypeKeyExpirationsMap {
        &self.expirations
    }

    /// Remove expired permissions using `predicate`.
    /// الأصل يمرر زوج مكرّرات؛ هنا قائمة المفاتيح
    /// المختارة بنفس الترتيب (حد تمثيل).
    fn remove_expired_permissions_impl(
        &mut self,
        predicate: &dyn Fn(&KeyExpirationsMap) -> Vec<PermissionExpirationKey>,
    ) -> ExpiredPermissions {
        let mut expired_permissions: ExpiredPermissions = BTreeMap::new();
        let content_types: Vec<ContentSettingsType> = self.expirations.keys().copied().collect();
        for content_type in content_types {
            let mut expiration_keys_to_clear_prefs: Vec<PermissionExpirationKey> = Vec::new();
            // الأصل يكرّر بمكرّرات `expirations_` بلا
            // بحث (`permission_expirations.cc:162-165`)؛
            // هنا `if let Some` على المدخل مباشرة بلا
            // unwrap (بند 20).
            if let Some(key_expirations_map) = self.expirations.get_mut(&content_type) {
                for expiration_key in predicate(key_expirations_map) {
                    if let Some(mut expiring_permissions) =
                        key_expirations_map.remove(&expiration_key)
                    {
                        expired_permissions
                            .entry(content_type)
                            .or_default()
                            .append(&mut expiring_permissions);
                        expiration_keys_to_clear_prefs.push(expiration_key);
                    }
                }
            }
            if self
                .expirations
                .get(&content_type)
                .map(|m| m.is_empty())
                .unwrap_or(false)
            {
                self.expirations.remove(&content_type);
            }
            self.update_expirations_pref(content_type, &expiration_keys_to_clear_prefs);
        }
        expired_permissions
    }

    /// Update value in prefs, `expiration_keys` used to
    /// update only listed items.
    fn update_expirations_pref(
        &mut self,
        content_type: ContentSettingsType,
        expiration_keys: &[PermissionExpirationKey],
    ) {
        let Some(prefs) = &self.prefs else {
            return;
        };
        // الأصل يفك `Get(content_type)->name()` بلا فحص
        // (`permission_expirations.cc:206-207`) لأن سجل
        // Chromium الكامل يعرف كل نوع مسجل؛ هنا الاسم
        // يمر من حد الربط عبر السجل، ونوع لا يعرفه الحد
        // لا ينهي العملية (بند 20): تبقى الانتهاءات في
        // الذاكرة ولا يُكتب الـpref لهذا النوع حتى
        // يمرر حد الربط اسمه — عيب حدّي موثق، لا سلوك
        // مخترع باسم بديل.
        let Some(content_type_name) = self.website_settings_registry.get_name(content_type) else {
            return;
        };
        let content_type_name = content_type_name.as_str();
        let mut prefs = prefs.borrow_mut();
        let key_expirations = prefs.scoped_dict_pref_update(K_PERMISSION_LIFETIME_EXPIRATIONS);
        let Some(key_expirations_map) = self.expirations.get(&content_type) else {
            key_expirations.remove_by_dotted_path(content_type_name);
            return;
        };
        for expiration_key in expiration_keys {
            let key = expiration_key.to_string();
            match key_expirations_map.get(expiration_key) {
                None => {
                    if let Some(content_type_expirations) =
                        key_expirations.find_dict(content_type_name)
                    {
                        content_type_expirations.remove(&key);
                    }
                }
                Some(expiring) if expiring.is_empty() => {
                    if let Some(content_type_expirations) =
                        key_expirations.find_dict(content_type_name)
                    {
                        content_type_expirations.remove(&key);
                    }
                }
                Some(expiring) => {
                    let list = expiring_permissions_to_list(expiring);
                    key_expirations.ensure_dict_with(content_type_name, |d| {
                        d.set(&key, Value::List(list));
                    });
                }
            }
        }
    }

    fn read_expirations_from_prefs(&mut self) {
        let Some(prefs) = &self.prefs else {
            return;
        };
        let type_expirations_map_val = prefs.borrow().get_dict(K_PERMISSION_LIFETIME_EXPIRATIONS);
        let mut invalid_content_type_names: Vec<String> = Vec::new();
        for (content_type_name, value) in &type_expirations_map_val.0 {
            if !value.is_dict() {
                continue;
            }
            // الأصل `GetByName` و`nullptr` للمجهول
            // (`permission_expirations.cc:252-256`)؛
            // السجل هنا حدّي كما في `update_expirations_pref`.
            // عيب حدّي صريح: اسم نوع مسجل في سجل Chromium
            // الكامل ولم يمرره حد الربط يُعامل هنا كغير
            // صالح ويُحذف من الـpref أسفله كما الأصل
            // للمجهول فعلًا، بينما الأصل كان سيبقيه؛
            // التمييز مستحيل بلا السجل الكامل عند الحد.
            let Some(content_type) = self
                .website_settings_registry
                .get_by_name(content_type_name)
            else {
                invalid_content_type_names.push(content_type_name.clone());
                continue;
            };
            let mut key_expirations_map: KeyExpirationsMap = BTreeMap::new();
            for (key_str, expiring_permissions_val) in &value.get_dict().0 {
                let expiring_permissions = parse_expiring_permissions(expiring_permissions_val);
                if expiring_permissions.is_empty() {
                    continue;
                }
                // `emplace` في الأصل: أول مفتاح بعد التطبيع
                // يبقى، والمكرر (مثل `00123` و`123`) يُتجاهل.
                key_expirations_map
                    .entry(PermissionExpirationKey::from_string(key_str))
                    .or_insert(expiring_permissions);
            }
            if !key_expirations_map.is_empty() {
                self.expirations
                    .entry(content_type)
                    .or_insert(key_expirations_map);
            }
        }
        if !invalid_content_type_names.is_empty() {
            let mut prefs = prefs.borrow_mut();
            let key_expirations = prefs.scoped_dict_pref_update(K_PERMISSION_LIFETIME_EXPIRATIONS);
            for invalid in &invalid_content_type_names {
                key_expirations.remove_by_dotted_path(invalid);
            }
        }
    }
}

/// يقابل `ParseExpiringPermissions`.
fn parse_expiring_permissions(expiring_permissions_val: &Value) -> ExpiringPermissions {
    let mut expiring_permissions: ExpiringPermissions = Vec::new();
    if !expiring_permissions_val.is_list() {
        return expiring_permissions;
    }
    expiring_permissions.reserve(expiring_permissions_val.get_list().size());
    for entry in &expiring_permissions_val.get_list().0 {
        let Some(item) = entry.get_if_dict() else {
            continue;
        };
        let requesting_origin = item.find_string(K_REQUESTING_ORIGIN_KEY);
        let embedding_origin = item.find_string(K_EMBEDDING_ORIGIN_KEY);
        let Some(requesting_origin) = requesting_origin else {
            continue;
        };
        let content_setting = item.find_int(K_CONTENT_SETTING_KEY);
        expiring_permissions.push(PermissionOrigins::from_strings(
            requesting_origin,
            embedding_origin,
            content_setting.unwrap_or(ContentSetting::CONTENT_SETTING_ALLOW.0),
        ));
    }
    expiring_permissions
}

/// يقابل `ExpiringPermissionsToList`.
fn expiring_permissions_to_list(expiring_permissions: &ExpiringPermissions) -> ListValue {
    let mut items = ListValue::new();
    items.reserve(expiring_permissions.len());
    for expiring_permission in expiring_permissions {
        let mut value = DictValue::new();
        value.set(
            K_REQUESTING_ORIGIN_KEY,
            Value::String(expiring_permission.requesting_origin().spec().to_string()),
        );
        if expiring_permission.embedding_origin() != expiring_permission.requesting_origin() {
            value.set(
                K_EMBEDDING_ORIGIN_KEY,
                Value::String(expiring_permission.embedding_origin().spec().to_string()),
            );
        }
        value.set(
            K_CONTENT_SETTING_KEY,
            Value::Int(i64::from(expiring_permission.content_setting().0)),
        );
        items.append(Value::Dict(value));
    }
    items
}

#[cfg(test)]
mod tests {
    //! انعكاس `permission_expirations_unittest.cc`:
    //! حالاته التسع ببياناتها (أصول المحفظة بعناوينها
    //! كما الأصل) وتوقعات الـpref نفسها؛ قالب JSON في
    //! الأصل يقابله بناء `DictValue` المتوقع مباشرة.

    use super::*;
    use crate::bounds::{Gurl, PrefService, TimeDelta};
    use std::cell::RefCell;
    use std::rc::Rc;

    const ETH: &str = "0x6bd1dbc7f4779d02a64053ca1b908767268c7164";
    const SOL: &str = "__3zuhutvg3ax8vd1r9j5klr41raa1fxxqtuqyksz6kkot";
    const ADA: &str = "__addr1q8gg2r3vf9zggn48g7m8vx62rwf6warcs4k7ej8mdzmqmesj30jz7psduyk6n4n2qru\
d2xlv9fgj53n6ds3t8cs4fvzs05yzmz";

    fn origin(s: &str) -> Gurl {
        Gurl::new(s)
    }
    fn k_origin() -> Gurl {
        origin("https://example.com")
    }
    fn k_origin2() -> Gurl {
        origin("https://brave1.com")
    }
    fn k_origin3() -> Gurl {
        origin("https://brave2.com")
    }
    fn with_account(base: &str, account: &str) -> Gurl {
        origin(&format!("https://{base}{account}"))
    }
    fn now() -> Time {
        // وقت ثابت يقابل base::Time::Now() في تجهيزة الأصل.
        Time::from_delta_since_windows_epoch(TimeDelta::seconds(1_700_000_000))
    }
    fn time_key(time: Time) -> String {
        time.to_delta_since_windows_epoch()
            .in_microseconds()
            .to_string()
    }

    struct Fixture {
        prefs: PrefServiceHandle,
        expirations: Option<PermissionExpirations>,
    }

    impl Fixture {
        fn new() -> Self {
            let mut registry = PrefRegistrySyncable::default();
            PermissionExpirations::register_profile_prefs(&mut registry);
            assert_eq!(
                registry.registered_dictionary_prefs,
                vec![K_PERMISSION_LIFETIME_EXPIRATIONS.to_string()]
            );
            Fixture {
                prefs: Rc::new(RefCell::new(PrefService::new())),
                expirations: None,
            }
        }
        fn expirations(&mut self) -> &mut PermissionExpirations {
            if self.expirations.is_none() {
                self.expirations = Some(PermissionExpirations::new(Some(self.prefs.clone())));
            }
            self.expirations.as_mut().unwrap()
        }
        fn pref(&self) -> DictValue {
            self.prefs
                .borrow()
                .get_dict(K_PERMISSION_LIFETIME_EXPIRATIONS)
        }
        fn add_timed(&mut self, t: ContentSettingsType, delta: TimeDelta, o: &Gurl) {
            self.expirations().add_expiring_permission(
                t,
                PermissionExpirationKey::from_time(now() + delta),
                make_origins(o),
            );
        }
        fn add_domain(&mut self, t: ContentSettingsType, o: &Gurl) {
            let host = o.host();
            self.expirations().add_expiring_permission(
                t,
                PermissionExpirationKey::from_domain(&host),
                make_origins(o),
            );
        }
    }

    fn make_origins(o: &Gurl) -> PermissionOrigins {
        PermissionOrigins::new(o.clone(), o.clone(), ContentSetting::CONTENT_SETTING_ALLOW)
    }

    /// قاموس pref متوقع: نوع ← مفتاح ← [(ro, eo?, cs)].
    #[allow(clippy::type_complexity)]
    fn expected_pref(entries: &[(&str, &str, Vec<(&str, Option<&str>, i64)>)]) -> DictValue {
        let mut dict = DictValue::new();
        for (type_key, key, items) in entries {
            let mut list = ListValue::new();
            for (ro, eo, cs) in items {
                let mut item = DictValue::new();
                item.set("ro", Value::String(ro.to_string()));
                if let Some(eo) = eo {
                    item.set("eo", Value::String(eo.to_string()));
                }
                item.set("cs", Value::Int(*cs));
                list.append(Value::Dict(item));
            }
            dict.ensure_dict_with(type_key, |d| d.set(key, Value::List(list)));
        }
        dict
    }

    fn cases() -> Vec<(Gurl, ContentSettingsType, &'static str)> {
        vec![
            (
                k_origin(),
                ContentSettingsType::NOTIFICATIONS,
                "notifications",
            ),
            (
                with_account("example.com", ETH),
                ContentSettingsType::BRAVE_ETHEREUM,
                "brave_ethereum",
            ),
            (
                with_account("example.com", SOL),
                ContentSettingsType::BRAVE_SOLANA,
                "brave_solana",
            ),
            (
                with_account("example.com", ADA),
                ContentSettingsType::BRAVE_CARDANO,
                "brave_cardano",
            ),
        ]
    }

    #[test]
    fn add_and_remove_after_expiration() {
        for (o, t, type_key) in cases() {
            let mut f = Fixture::new();
            let expiration_time = now() + TimeDelta::seconds(10);
            f.add_timed(t, TimeDelta::seconds(10), &o);
            assert_eq!(
                f.pref(),
                expected_pref(&[(
                    type_key,
                    &time_key(expiration_time),
                    vec![(o.spec(), None, 1)]
                )])
            );
            let removed = f
                .expirations()
                .remove_expired_permissions_at(expiration_time);
            assert_eq!(removed, BTreeMap::from([(t, vec![make_origins(&o)])]));
            assert_eq!(f.pref(), DictValue::new());
            assert!(f
                .expirations()
                .remove_expired_permissions_at(expiration_time)
                .is_empty());
        }
    }

    #[test]
    fn add_with_all_and_remove_data_after_expiration() {
        let pairs = [
            (
                k_origin(),
                k_origin2(),
                ContentSettingsType::NOTIFICATIONS,
                "notifications",
            ),
            (
                with_account("example.com", ETH),
                with_account("brave1.com", ETH),
                ContentSettingsType::BRAVE_ETHEREUM,
                "brave_ethereum",
            ),
            (
                with_account("example.com", SOL),
                with_account("brave1.com", SOL),
                ContentSettingsType::BRAVE_SOLANA,
                "brave_solana",
            ),
            (
                with_account("example.com", ADA),
                with_account("brave1.com", ADA),
                ContentSettingsType::BRAVE_CARDANO,
                "brave_cardano",
            ),
        ];
        for (o, o2, t, type_key) in pairs {
            let mut f = Fixture::new();
            let expiration_time = now() + TimeDelta::seconds(10);
            let permission_origins = PermissionOrigins::new(
                o.clone(),
                o2.clone(),
                ContentSetting::CONTENT_SETTING_BLOCK,
            );
            f.expirations().add_expiring_permission(
                t,
                PermissionExpirationKey::from_time(expiration_time),
                permission_origins.clone(),
            );
            assert_eq!(
                f.pref(),
                expected_pref(&[(
                    type_key,
                    &time_key(expiration_time),
                    vec![(
                        o.spec(),
                        Some(o2.spec()),
                        i64::from(ContentSetting::CONTENT_SETTING_BLOCK.0)
                    )]
                )])
            );
            let removed = f
                .expirations()
                .remove_expired_permissions_at(expiration_time);
            assert_eq!(removed, BTreeMap::from([(t, vec![permission_origins])]));
            assert_eq!(f.pref(), DictValue::new());
            assert!(f
                .expirations()
                .remove_expired_permissions_at(expiration_time)
                .is_empty());
        }
    }

    #[test]
    fn add_and_remove_expiring() {
        for (o, t, type_key) in cases() {
            let o2 = match t {
                ContentSettingsType::BRAVE_ETHEREUM => with_account("brave1.com", ETH),
                ContentSettingsType::BRAVE_SOLANA => with_account("brave1.com", SOL),
                ContentSettingsType::BRAVE_CARDANO => with_account("brave1.com", ADA),
                _ => k_origin2(),
            };
            let mut f = Fixture::new();
            let expiration_time = now() + TimeDelta::seconds(10);
            let expiration_time2 = now() + TimeDelta::seconds(15);
            f.add_timed(t, TimeDelta::seconds(10), &o);
            f.add_timed(t, TimeDelta::seconds(15), &o2);
            assert_eq!(
                f.pref(),
                expected_pref(&[
                    (
                        type_key,
                        &time_key(expiration_time2),
                        vec![(o2.spec(), None, 1)]
                    ),
                    (
                        type_key,
                        &time_key(expiration_time),
                        vec![(o.spec(), None, 1)]
                    ),
                ])
            );
            assert!(f
                .expirations()
                .remove_expiring_permissions(t, &|origins| { origins.requesting_origin() == &o2 }));
            assert_eq!(
                f.pref(),
                expected_pref(&[(
                    type_key,
                    &time_key(expiration_time),
                    vec![(o.spec(), None, 1)]
                )])
            );
            assert!(f
                .expirations()
                .remove_expiring_permissions(t, &|origins| { origins.requesting_origin() == &o }));
            assert_eq!(f.pref(), DictValue::new());
            assert!(f
                .expirations()
                .remove_expired_permissions_at(expiration_time)
                .is_empty());
        }
    }

    #[test]
    fn remove_expired_different_types() {
        let pairs = [
            (
                k_origin(),
                ContentSettingsType::NOTIFICATIONS,
                "notifications",
                ContentSettingsType::GEOLOCATION,
                "geolocation",
            ),
            (
                with_account("example.com", ETH),
                ContentSettingsType::BRAVE_ETHEREUM,
                "brave_ethereum",
                ContentSettingsType::BRAVE_SOLANA,
                "brave_solana",
            ),
            (
                with_account("example.com", SOL),
                ContentSettingsType::BRAVE_SOLANA,
                "brave_solana",
                ContentSettingsType::BRAVE_ETHEREUM,
                "brave_ethereum",
            ),
            (
                with_account("example.com", ADA),
                ContentSettingsType::BRAVE_CARDANO,
                "brave_cardano",
                ContentSettingsType::BRAVE_ETHEREUM,
                "brave_ethereum",
            ),
        ];
        for (o, t, type_key, t2, type_key2) in pairs {
            let mut f = Fixture::new();
            let expiration_time = now() + TimeDelta::seconds(10);
            f.add_timed(t, TimeDelta::seconds(10), &o);
            f.add_timed(t2, TimeDelta::seconds(10), &o);
            assert_eq!(
                f.pref(),
                expected_pref(&[
                    (
                        type_key,
                        &time_key(expiration_time),
                        vec![(o.spec(), None, 1)]
                    ),
                    (
                        type_key2,
                        &time_key(expiration_time),
                        vec![(o.spec(), None, 1)]
                    ),
                ])
            );
            let removed = f
                .expirations()
                .remove_expired_permissions_at(expiration_time);
            assert_eq!(
                removed,
                BTreeMap::from([(t, vec![make_origins(&o)]), (t2, vec![make_origins(&o)])])
            );
            assert_eq!(f.pref(), DictValue::new());
            assert!(f
                .expirations()
                .remove_expired_permissions_at(expiration_time)
                .is_empty());
        }
    }

    #[test]
    fn clear_invalid_content_type() {
        let mut f = Fixture::new();
        let mut val = DictValue::new();
        val.set("_invalid_content_type_", Value::Dict(DictValue::new()));
        val.set(
            "another_invalid_content_type_",
            Value::Dict(DictValue::new()),
        );
        f.prefs
            .borrow_mut()
            .set_dict(K_PERMISSION_LIFETIME_EXPIRATIONS, val.clone());
        assert_eq!(f.pref(), val);
        assert!(f.expirations().expirations().is_empty());
        assert_eq!(f.pref(), DictValue::new());
    }

    #[test]
    fn add_remove_domain_expiration() {
        let pairs = [
            (
                k_origin(),
                ContentSettingsType::NOTIFICATIONS,
                "notifications",
                k_origin2(),
                ContentSettingsType::GEOLOCATION,
                "geolocation",
            ),
            (
                with_account("example.com", ETH),
                ContentSettingsType::BRAVE_ETHEREUM,
                "brave_ethereum",
                with_account("brave1.com", SOL),
                ContentSettingsType::BRAVE_SOLANA,
                "brave_solana",
            ),
            (
                with_account("example.com", SOL),
                ContentSettingsType::BRAVE_SOLANA,
                "brave_solana",
                with_account("brave1.com", ETH),
                ContentSettingsType::BRAVE_ETHEREUM,
                "brave_ethereum",
            ),
            (
                with_account("example.com", ADA),
                ContentSettingsType::BRAVE_CARDANO,
                "brave_cardano",
                with_account("brave1.com", ETH),
                ContentSettingsType::BRAVE_ETHEREUM,
                "brave_ethereum",
            ),
        ];
        for (o, t, type_key, o2, t2, type_key2) in pairs {
            let mut f = Fixture::new();
            f.add_domain(t, &o);
            f.add_domain(t2, &o2);
            assert_eq!(
                f.pref(),
                expected_pref(&[
                    (type_key, &o.host(), vec![(o.spec(), None, 1)]),
                    (type_key2, &o2.host(), vec![(o2.spec(), None, 1)]),
                ])
            );
            let removed = f.expirations().remove_expired_permissions_domain(&o.host());
            assert_eq!(removed, BTreeMap::from([(t, vec![make_origins(&o)])]));
            assert_eq!(
                f.pref(),
                expected_pref(&[(type_key2, &o2.host(), vec![(o2.spec(), None, 1)])])
            );
            let removed = f
                .expirations()
                .remove_expired_permissions_domain(&o2.host());
            assert_eq!(removed, BTreeMap::from([(t2, vec![make_origins(&o2)])]));
            assert_eq!(f.pref(), DictValue::new());
            assert!(f.expirations().remove_all_domain_permissions().is_empty());
        }
    }

    #[test]
    fn remove_domain_then_time_expirations() {
        for (o, t, type_key) in cases() {
            let (o2, t2, type_key2) = match t {
                ContentSettingsType::BRAVE_ETHEREUM => (
                    with_account("brave1.com", SOL),
                    ContentSettingsType::BRAVE_SOLANA,
                    "brave_solana",
                ),
                ContentSettingsType::BRAVE_SOLANA => (
                    with_account("brave1.com", ETH),
                    ContentSettingsType::BRAVE_ETHEREUM,
                    "brave_ethereum",
                ),
                ContentSettingsType::BRAVE_CARDANO => (
                    with_account("brave1.com", ETH),
                    ContentSettingsType::BRAVE_ETHEREUM,
                    "brave_ethereum",
                ),
                _ => (k_origin2(), ContentSettingsType::GEOLOCATION, "geolocation"),
            };
            let mut f = Fixture::new();
            let expiration_time = now() + TimeDelta::seconds(10);
            f.add_timed(t, TimeDelta::seconds(10), &o);
            f.add_domain(t2, &o2);
            assert_eq!(
                f.pref(),
                expected_pref(&[
                    (
                        type_key,
                        &time_key(expiration_time),
                        vec![(o.spec(), None, 1)]
                    ),
                    (type_key2, &o2.host(), vec![(o2.spec(), None, 1)]),
                ])
            );
            let removed = f
                .expirations()
                .remove_expired_permissions_domain(&o2.host());
            assert_eq!(removed, BTreeMap::from([(t2, vec![make_origins(&o2)])]));
            assert_eq!(
                f.pref(),
                expected_pref(&[(
                    type_key,
                    &time_key(expiration_time),
                    vec![(o.spec(), None, 1)]
                )])
            );
            let removed = f
                .expirations()
                .remove_expired_permissions_at(expiration_time);
            assert_eq!(removed, BTreeMap::from([(t, vec![make_origins(&o)])]));
            assert_eq!(f.pref(), DictValue::new());
        }
    }

    #[test]
    fn remove_time_then_domain_expirations() {
        for (o, t, type_key) in cases() {
            let (o2, t2, type_key2) = match t {
                ContentSettingsType::BRAVE_ETHEREUM => (
                    with_account("brave1.com", SOL),
                    ContentSettingsType::BRAVE_SOLANA,
                    "brave_solana",
                ),
                ContentSettingsType::BRAVE_SOLANA => (
                    with_account("brave1.com", ETH),
                    ContentSettingsType::BRAVE_ETHEREUM,
                    "brave_ethereum",
                ),
                ContentSettingsType::BRAVE_CARDANO => (
                    with_account("brave1.com", ETH),
                    ContentSettingsType::BRAVE_ETHEREUM,
                    "brave_ethereum",
                ),
                _ => (k_origin2(), ContentSettingsType::GEOLOCATION, "geolocation"),
            };
            let mut f = Fixture::new();
            let expiration_time = now() + TimeDelta::seconds(10);
            f.add_timed(t, TimeDelta::seconds(10), &o);
            f.add_domain(t2, &o2);
            assert_eq!(
                f.pref(),
                expected_pref(&[
                    (
                        type_key,
                        &time_key(expiration_time),
                        vec![(o.spec(), None, 1)]
                    ),
                    (type_key2, &o2.host(), vec![(o2.spec(), None, 1)]),
                ])
            );
            let removed = f
                .expirations()
                .remove_expired_permissions_at(expiration_time);
            assert_eq!(removed, BTreeMap::from([(t, vec![make_origins(&o)])]));
            assert_eq!(
                f.pref(),
                expected_pref(&[(type_key2, &o2.host(), vec![(o2.spec(), None, 1)])])
            );
            let removed = f
                .expirations()
                .remove_expired_permissions_domain(&o2.host());
            assert_eq!(removed, BTreeMap::from([(t2, vec![make_origins(&o2)])]));
            assert_eq!(f.pref(), DictValue::new());
        }
    }

    #[test]
    fn remove_all_domain_expirations() {
        for (o, t, type_key) in cases() {
            let (o2, o3) = match t {
                ContentSettingsType::BRAVE_ETHEREUM => (
                    with_account("brave1.com", ETH),
                    with_account("brave2.com", ETH),
                ),
                ContentSettingsType::BRAVE_SOLANA => (
                    with_account("brave1.com", SOL),
                    with_account("brave2.com", SOL),
                ),
                ContentSettingsType::BRAVE_CARDANO => (
                    with_account("brave1.com", ADA),
                    with_account("brave2.com", ADA),
                ),
                _ => (k_origin2(), k_origin3()),
            };
            let mut f = Fixture::new();
            let expiration_time = now() + TimeDelta::seconds(10);
            f.add_timed(t, TimeDelta::seconds(10), &o);
            f.add_domain(t, &o2);
            f.add_domain(t, &o3);
            assert_eq!(
                f.pref(),
                expected_pref(&[
                    (
                        type_key,
                        &time_key(expiration_time),
                        vec![(o.spec(), None, 1)]
                    ),
                    (type_key, &o2.host(), vec![(o2.spec(), None, 1)]),
                    (type_key, &o3.host(), vec![(o3.spec(), None, 1)]),
                ])
            );
            let removed = f.expirations().remove_all_domain_permissions();
            assert_eq!(
                removed,
                BTreeMap::from([(t, vec![make_origins(&o2), make_origins(&o3)])])
            );
            assert_eq!(
                f.pref(),
                expected_pref(&[(
                    type_key,
                    &time_key(expiration_time),
                    vec![(o.spec(), None, 1)]
                )])
            );
            let removed = f
                .expirations()
                .remove_expired_permissions_at(expiration_time);
            assert_eq!(removed, BTreeMap::from([(t, vec![make_origins(&o)])]));
            assert_eq!(f.pref(), DictValue::new());
        }
    }

    #[test]
    fn null_prefs_still_tracks_in_memory() {
        // التصفح الخفي: prefs فارغ، الحاوية تعمل والـpref لا يُكتب.
        let mut expirations = PermissionExpirations::new(None);
        expirations.add_expiring_permission(
            ContentSettingsType::NOTIFICATIONS,
            PermissionExpirationKey::from_time(now()),
            make_origins(&k_origin()),
        );
        assert_eq!(expirations.expirations().len(), 1);
        assert!(!expirations.remove_expired_permissions_at(now()).is_empty());
    }

    #[test]
    fn type_unknown_to_boundary_registry_does_not_abort() {
        // بند 20: نوع خارج الجدول التساعي لا ينهي
        // العملية؛ الأصل يعمل إن كان مسجلًا في سجل
        // Chromium الكامل. بلا اسم من حد الربط تبقى
        // الانتهاءات في الذاكرة ولا يُكتب الـpref.
        let mut f = Fixture::new();
        f.add_timed(ContentSettingsType(999), TimeDelta::seconds(5), &k_origin());
        assert_eq!(f.expirations().expirations().len(), 1);
        assert_eq!(f.pref(), DictValue::new());
        let removed = f
            .expirations()
            .remove_expired_permissions_at(now() + TimeDelta::seconds(5));
        assert_eq!(removed.len(), 1);
        assert!(f.expirations().expirations().is_empty());
    }

    #[test]
    fn boundary_registry_name_writes_and_reads_pref() {
        // بند 20: الاسم الممرر من حد الربط لنوع خارج
        // الجدول التساعي يُكتب في الـpref ويُقرأ به،
        // كما `Get`/`GetByName` في الأصل.
        use crate::bounds::BoundaryWebsiteSettingsRegistry;
        use std::rc::Rc;

        let unknown = ContentSettingsType(999);
        let registry: crate::bounds::WebsiteSettingsRegistryHandle = Rc::new(
            BoundaryWebsiteSettingsRegistry::new(vec![(unknown, "boundary_type".to_string())]),
        );
        let prefs: PrefServiceHandle =
            Rc::new(std::cell::RefCell::new(crate::bounds::PrefService::new()));
        let mut expirations = PermissionExpirations::with_website_settings_registry(
            Some(prefs.clone()),
            registry.clone(),
        );
        expirations.add_expiring_permission(
            unknown,
            PermissionExpirationKey::from_time(now() + TimeDelta::seconds(5)),
            make_origins(&k_origin()),
        );
        let pref = prefs.borrow().get_dict(K_PERMISSION_LIFETIME_EXPIRATIONS);
        assert!(pref.0.contains_key("boundary_type"));
        let reread =
            PermissionExpirations::with_website_settings_registry(Some(prefs.clone()), registry);
        assert_eq!(reread.expirations().len(), 1);
        assert!(reread.expirations().contains_key(&unknown));
    }

    #[test]
    fn parse_skips_malformed_entries_and_defaults_cs() {
        let mut f = Fixture::new();
        let mut item_no_cs = DictValue::new();
        item_no_cs.set("ro", Value::String("https://example.com/".to_string()));
        let mut item_no_ro = DictValue::new();
        item_no_ro.set("cs", Value::Int(2));
        let mut list = ListValue::new();
        list.append(Value::Int(7));
        list.append(Value::Dict(item_no_ro));
        list.append(Value::Dict(item_no_cs));
        let mut dict = DictValue::new();
        dict.ensure_dict_with("notifications", |d| {
            d.set(&time_key(now()), Value::List(list));
        });
        dict.set("geolocation", Value::Int(3)); // ليست قاموسًا: تُتخطى
        f.prefs
            .borrow_mut()
            .set_dict(K_PERMISSION_LIFETIME_EXPIRATIONS, dict);
        let expirations = f.expirations().expirations().clone();
        let entries = &expirations[&ContentSettingsType::NOTIFICATIONS]
            [&PermissionExpirationKey::from_time(now())];
        assert_eq!(entries.len(), 1);
        assert_eq!(
            entries[0].content_setting(),
            ContentSetting::CONTENT_SETTING_ALLOW
        );
    }

    #[test]
    fn read_duplicate_normalized_key_first_wins_and_dotted_invalid_name() {
        // مراجعة 7: `emplace` يبقي الأول؛ واسم نوع مشوّه
        // بنقطة يحذف متداخلًا لا المفتاح الحرفي.
        let mut f = Fixture::new();
        let mut dict = DictValue::new();
        let mut first = ListValue::new();
        let mut item = DictValue::new();
        item.set("ro", Value::String("https://first.example/".to_string()));
        first.append(Value::Dict(item));
        let mut second = ListValue::new();
        let mut item2 = DictValue::new();
        item2.set("ro", Value::String("https://second.example/".to_string()));
        second.append(Value::Dict(item2));
        dict.ensure_dict_with("notifications", |d| {
            d.set(&format!("00{}", time_key(now())), Value::List(first));
        });
        dict.ensure_dict_with("notifications", |d| {
            d.set(&time_key(now()), Value::List(second));
        });
        dict.set("geolocation.name", Value::Dict(DictValue::new()));
        dict.ensure_dict_with("geolocation", |d| {
            d.set("name", Value::Dict(DictValue::new()));
        });
        f.prefs
            .borrow_mut()
            .set_dict(K_PERMISSION_LIFETIME_EXPIRATIONS, dict);
        let entries = &f.expirations().expirations()[&ContentSettingsType::NOTIFICATIONS]
            [&PermissionExpirationKey::from_time(now())];
        assert_eq!(entries.len(), 1);
        assert_eq!(
            entries[0].requesting_origin().spec(),
            "https://first.example/"
        );
        let pref = f.pref();
        assert!(pref.0.contains_key("geolocation.name"));
        assert!(!pref.0["geolocation"].get_dict().0.contains_key("name"));
    }
}
