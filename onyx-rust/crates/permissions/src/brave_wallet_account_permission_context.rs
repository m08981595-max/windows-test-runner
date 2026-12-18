// Copyright (c) 2026 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! ترجمة حرفية من
//! `components/permissions/contexts/brave_wallet_account_permission_context.h`
//! و`.cc` في brave-core 1.104.1، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b`.
//! حدود: `ObjectPermissionContextBase` (تخزين الكائنات
//! في Chromium) و`BraveWalletService`/`KeyringService`
//! وأنواع mojom (`AccountId`/`AccountInfo`/`CoinType`)
//! واجهات بأسماء الأصل بقدر ما تستعمله الوحدة.
//! بند 19: ثلاثة CHECK في الأصل
//! (`CHECK(account_id)` و`CHECK(!unique_key.empty())`
//! و`CHECK(unique_key)`) إيقاف فوري `panic!` مختبر
//! `should_panic`، بلا توسعة لأخطاء عادية.

use crate::bounds::{ContentSettingsType, DictValue, Gurl, Value};

/// يقابل `brave_wallet::mojom::CoinType` بقيمه في
/// `brave_wallet_common.mojom`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CoinType(pub i32);

impl CoinType {
    pub const BTC: CoinType = CoinType(0);
    pub const ZEC: CoinType = CoinType(133);
    pub const ETH: CoinType = CoinType(60);
    pub const FIL: CoinType = CoinType(461);
    pub const SOL: CoinType = CoinType(501);
    pub const ADA: CoinType = CoinType(1815);
    pub const DOT: CoinType = CoinType(354);
}

/// يقابل `brave_wallet::mojom::AccountId` بقدر ما تقرأه
/// الوحدة (`unique_key` و`coin`؛ بقية حقول mojom عند
/// الحد). المساواة بالمفتاح وحده كما تعليق mojom في
/// الأصل: «equal iff their unique_key fields equal».
#[derive(Debug, Clone, Eq)]
pub struct AccountId {
    pub unique_key: String,
    pub coin: CoinType,
}

impl PartialEq for AccountId {
    fn eq(&self, other: &Self) -> bool {
        self.unique_key == other.unique_key
    }
}

/// يقابل `brave_wallet::mojom::AccountInfo` بقدر ما
/// تقرأه الوحدة (`account_id` و`name`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccountInfo {
    pub account_id: AccountId,
    pub name: String,
}

/// يقابل كائن ممنوح من `ObjectPermissionContextBase`:
/// قيمته وأصله.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GrantedObject {
    pub value: DictValue,
    pub origin: Gurl,
}

/// حد `ObjectPermissionContextBase` بالعمليات التي
/// تستدعيها الوحدة فقط.
pub trait ObjectPermissionContextBase {
    fn get_granted_object(&self, origin: &Gurl, key: &str) -> Option<GrantedObject>;
    fn grant_object_permission(&mut self, origin: &Gurl, object: DictValue);
    fn revoke_object_permission(&mut self, origin: &Gurl, key: &str);
    fn get_granted_objects(&self, origin: &Gurl) -> Vec<GrantedObject>;
    fn get_all_granted_objects(&self) -> Vec<GrantedObject>;
}

/// حد `BraveWalletService::keyring_service()->
/// GetAllAccountInfos()` بقدر ما تستعمله الوحدة.
pub trait BraveWalletService {
    fn get_all_account_infos(&self) -> Vec<AccountInfo>;
}

const K_UNIQUE_KEY_KEY: &str = "unique_key";

fn get_unique_key(object: &DictValue) -> Option<&str> {
    object.find_string(K_UNIQUE_KEY_KEY)
}

/// يقابل `MakeAccountKey` بفحصيه CHECK (بند 19):
/// الاستحالة موثقة في عقد الدوال العامة بالأصل
/// (`account_id` must be non-null with a non-empty
/// `unique_key`)، والوصول هنا خطأ مستدعٍ لا خطأ تشغيل.
fn make_account_key(account_id: Option<&AccountId>) -> String {
    let account_id = account_id.expect("CHECK(account_id)");
    assert!(
        !account_id.unique_key.is_empty(),
        "CHECK(!unique_key.empty())"
    );
    account_id.unique_key.clone()
}

fn make_account_object(account_id: Option<&AccountId>) -> DictValue {
    let mut object = DictValue::new();
    object.set(
        K_UNIQUE_KEY_KEY,
        Value::String(make_account_key(account_id)),
    );
    object
}

/// Stores the Brave Wallet accounts each site has been
/// granted, as objects of
/// `ContentSettingsType::BRAVE_WALLET_ACCOUNTS` keyed on
/// the site's origin. Each object holds only the
/// account's `unique_key`.
/// يقابل `permissions::BraveWalletAccountPermissionContext`.
pub struct BraveWalletAccountPermissionContext {
    base: Box<dyn ObjectPermissionContextBase>,
    wallet_service: Option<Box<dyn BraveWalletService>>,
}

impl BraveWalletAccountPermissionContext {
    pub fn new(
        base: Box<dyn ObjectPermissionContextBase>,
        wallet_service: Option<Box<dyn BraveWalletService>>,
    ) -> Self {
        BraveWalletAccountPermissionContext {
            base,
            wallet_service,
        }
    }

    pub fn content_settings_type(&self) -> ContentSettingsType {
        ContentSettingsType::BRAVE_WALLET_ACCOUNTS
    }

    /// Whether `origin` has a stored grant for
    /// `account_id`. Only the stored grant is checked, so
    /// this can be true for an account the wallet no
    /// longer knows. `account_id` must be non-null with
    /// a non-empty `unique_key`.
    pub fn has_account(&self, origin: &Gurl, account_id: Option<&AccountId>) -> bool {
        self.base
            .get_granted_object(origin, &make_account_key(account_id))
            .is_some()
    }

    /// Grants `account_id` to `origin`, replacing any
    /// existing grant for it.
    pub fn grant_account(&mut self, origin: &Gurl, account_id: Option<&AccountId>) {
        // TODO(https://github.com/brave/brave-browser/issues/61873):
        // Record the grant's lifetime with the permission
        // lifetime manager. Grants do not expire until then.
        let object = make_account_object(account_id);
        self.base.grant_object_permission(origin, object);
    }

    /// Revokes `origin`'s grant for `account_id`, if
    /// there is one.
    pub fn revoke_account(&mut self, origin: &Gurl, account_id: Option<&AccountId>) {
        let key = make_account_key(account_id);
        self.base.revoke_object_permission(origin, &key);
    }

    /// The accounts `origin` has been granted that have
    /// `coin`. Grants for accounts the wallet no longer
    /// knows are skipped (but stay stored), and the
    /// result is empty when there is no wallet service.
    pub fn get_granted_accounts(&self, origin: &Gurl, coin: CoinType) -> Vec<AccountId> {
        let mut accounts = Vec::new();
        for object in self.base.get_granted_objects(origin) {
            let account_info = get_unique_key(&object.value)
                .and_then(|unique_key| self.find_account_info(unique_key));
            if let Some(account_info) = account_info {
                if account_info.account_id.coin == coin {
                    accounts.push(account_info.account_id);
                }
            }
        }
        accounts
    }

    /// Every granted account of `coin`, paired with the
    /// origin it is granted to.
    pub fn get_all_granted_accounts(&self, coin: CoinType) -> Vec<(Gurl, AccountId)> {
        let mut grants = Vec::new();
        for object in self.base.get_all_granted_objects() {
            let account_info = get_unique_key(&object.value)
                .and_then(|unique_key| self.find_account_info(unique_key));
            if let Some(account_info) = account_info {
                if account_info.account_id.coin == coin {
                    grants.push((object.origin, account_info.account_id));
                }
            }
        }
        grants
    }

    /// يقابل `GetKeyForObject`؛ CHECK في الأصل (بند 19):
    /// القاعدة لا تستدعيه إلا على كائن صالح مرّ
    /// `IsValidObject`، فغياب المفتاح مستحيل في المسار
    /// المشروع وخطأ برمجي إن حدث.
    pub fn get_key_for_object(&self, object: &DictValue) -> String {
        get_unique_key(object)
            .expect("CHECK(unique_key)")
            .to_string()
    }

    pub fn is_valid_object(&self, object: &DictValue) -> bool {
        match get_unique_key(object) {
            Some(unique_key) => !unique_key.is_empty(),
            None => false,
        }
    }

    /// يقابل `GetObjectDisplayName`؛ `std::u16string`
    /// يقابلها `Vec<u16>`.
    pub fn get_object_display_name(&self, object: &DictValue) -> Vec<u16> {
        let Some(unique_key) = get_unique_key(object) else {
            return Vec::new();
        };
        // An account the wallet does not know is shown by
        // its key, so the entry is not blank.
        if let Some(account_info) = self.find_account_info(unique_key) {
            return account_info.name.encode_utf16().collect();
        }
        unique_key.encode_utf16().collect()
    }

    /// The wallet's account for `unique_key`, or null
    /// when there is no wallet service or no such account.
    fn find_account_info(&self, unique_key: &str) -> Option<AccountInfo> {
        let wallet_service = self.wallet_service.as_ref()?;
        wallet_service
            .get_all_account_infos()
            .into_iter()
            .find(|info| info.account_id.unique_key == unique_key)
    }
}

#[cfg(test)]
mod tests {
    //! انعكاس منطق
    //! `brave_wallet_account_permission_context_unittest.cc`
    //! بقدر الحد: قاعدة كائنات ذاكرة وخدمة محفظة بديلة.

    use super::*;
    use std::collections::BTreeMap;

    const ETH: CoinType = CoinType::ETH;
    const SOL: CoinType = CoinType::SOL;

    #[derive(Default)]
    struct InMemoryObjectBase {
        // (origin spec, key) -> object
        objects: BTreeMap<(String, String), DictValue>,
    }
    impl ObjectPermissionContextBase for InMemoryObjectBase {
        fn get_granted_object(&self, origin: &Gurl, key: &str) -> Option<GrantedObject> {
            self.objects
                .get(&(origin.spec().to_string(), key.to_string()))
                .map(|value| GrantedObject {
                    value: value.clone(),
                    origin: origin.clone(),
                })
        }
        fn grant_object_permission(&mut self, origin: &Gurl, object: DictValue) {
            let key = object.find_string("unique_key").unwrap().to_string();
            self.objects
                .insert((origin.spec().to_string(), key), object);
        }
        fn revoke_object_permission(&mut self, origin: &Gurl, key: &str) {
            self.objects
                .remove(&(origin.spec().to_string(), key.to_string()));
        }
        fn get_granted_objects(&self, origin: &Gurl) -> Vec<GrantedObject> {
            self.objects
                .iter()
                .filter(|((o, _), _)| o == origin.spec())
                .map(|(_, value)| GrantedObject {
                    value: value.clone(),
                    origin: origin.clone(),
                })
                .collect()
        }
        fn get_all_granted_objects(&self) -> Vec<GrantedObject> {
            self.objects
                .iter()
                .map(|((o, _), value)| GrantedObject {
                    value: value.clone(),
                    origin: Gurl::new(o),
                })
                .collect()
        }
    }

    struct FakeWallet(Vec<AccountInfo>);
    impl BraveWalletService for FakeWallet {
        fn get_all_account_infos(&self) -> Vec<AccountInfo> {
            self.0.clone()
        }
    }

    fn account(key: &str, coin: CoinType) -> AccountId {
        AccountId {
            unique_key: key.to_string(),
            coin,
        }
    }
    fn info(key: &str, coin: CoinType, name: &str) -> AccountInfo {
        AccountInfo {
            account_id: account(key, coin),
            name: name.to_string(),
        }
    }
    fn context(wallet: Option<Vec<AccountInfo>>) -> BraveWalletAccountPermissionContext {
        BraveWalletAccountPermissionContext::new(
            Box::new(InMemoryObjectBase::default()),
            wallet.map(|infos| Box::new(FakeWallet(infos)) as Box<dyn BraveWalletService>),
        )
    }

    #[test]
    fn grant_has_and_revoke_per_coin() {
        let mut ctx = context(Some(vec![
            info("eth-1", ETH, "ETH 1"),
            info("sol-1", SOL, "SOL 1"),
        ]));
        let origin = Gurl::new("https://example.com");
        ctx.grant_account(&origin, Some(&account("eth-1", ETH)));
        ctx.grant_account(&origin, Some(&account("sol-1", SOL)));
        assert!(ctx.has_account(&origin, Some(&account("eth-1", ETH))));
        assert_eq!(
            ctx.get_granted_accounts(&origin, ETH),
            vec![account("eth-1", ETH)]
        );
        assert_eq!(
            ctx.get_granted_accounts(&origin, SOL),
            vec![account("sol-1", SOL)]
        );
        ctx.revoke_account(&origin, Some(&account("eth-1", ETH)));
        assert!(!ctx.has_account(&origin, Some(&account("eth-1", ETH))));
        assert!(ctx.get_granted_accounts(&origin, ETH).is_empty());
    }

    #[test]
    fn only_the_unique_key_is_stored() {
        let object = make_account_object(Some(&account("eth-1", ETH)));
        assert_eq!(object.0.len(), 1);
        assert_eq!(object.find_string("unique_key"), Some("eth-1"));
    }

    #[test]
    fn unknown_account_skipped_but_stored_and_no_wallet_empty() {
        let mut ctx = context(Some(Vec::new()));
        let origin = Gurl::new("https://example.com");
        ctx.grant_account(&origin, Some(&account("gone", ETH)));
        assert!(ctx.has_account(&origin, Some(&account("gone", ETH))));
        assert!(ctx.get_granted_accounts(&origin, ETH).is_empty());
        assert!(ctx.get_all_granted_accounts(ETH).is_empty());

        let mut ctx = context(None);
        ctx.grant_account(&origin, Some(&account("eth-1", ETH)));
        assert!(ctx.get_granted_accounts(&origin, ETH).is_empty());
    }

    #[test]
    fn object_key_and_validity() {
        let ctx = context(None);
        let mut object = DictValue::new();
        object.set("unique_key", Value::String("eth-1".to_string()));
        assert_eq!(ctx.get_key_for_object(&object), "eth-1");
        assert!(ctx.is_valid_object(&object));
        assert!(!ctx.is_valid_object(&DictValue::new()));
        let mut empty = DictValue::new();
        empty.set("unique_key", Value::String(String::new()));
        assert!(!ctx.is_valid_object(&empty));
    }

    #[test]
    fn display_name_is_account_name_or_key() {
        let ctx = context(Some(vec![info("eth-1", ETH, "My ETH")]));
        let mut known = DictValue::new();
        known.set("unique_key", Value::String("eth-1".to_string()));
        assert_eq!(
            String::from_utf16(&ctx.get_object_display_name(&known)).unwrap(),
            "My ETH"
        );
        let mut unknown = DictValue::new();
        unknown.set("unique_key", Value::String("gone".to_string()));
        assert_eq!(
            String::from_utf16(&ctx.get_object_display_name(&unknown)).unwrap(),
            "gone"
        );
        assert!(ctx.get_object_display_name(&DictValue::new()).is_empty());
    }

    #[test]
    #[should_panic]
    fn null_account_id_checks() {
        // CHECK(account_id) في الأصل (بند 19).
        let ctx = context(None);
        let _ = ctx.has_account(&Gurl::new("https://example.com"), None);
    }

    #[test]
    #[should_panic]
    fn empty_unique_key_checks() {
        // CHECK(!unique_key.empty()) في الأصل (بند 19).
        let ctx = context(None);
        let _ = ctx.has_account(&Gurl::new("https://example.com"), Some(&account("", ETH)));
    }

    #[test]
    #[should_panic]
    fn get_key_for_object_without_key_checks() {
        // CHECK(unique_key) في الأصل (بند 19).
        let ctx = context(None);
        let _ = ctx.get_key_for_object(&DictValue::new());
    }

    #[test]
    fn per_site_and_independent_and_invalid_objects() {
        // انعكاس GrantsOfDifferentAccountsAreIndependent
        // وObjectKeyAndValidity بقدر الحد (مراجعة 7).
        let mut ctx = context(Some(vec![
            info("eth-0", ETH, "ETH 0"),
            info("eth-1", ETH, "ETH 1"),
            info("sol-0", SOL, "SOL 0"),
        ]));
        let a = Gurl::new("https://a.test");
        let b = Gurl::new("https://b.test");
        for key in ["eth-0", "eth-1"] {
            ctx.grant_account(&a, Some(&account(key, ETH)));
        }
        ctx.grant_account(&a, Some(&account("sol-0", SOL)));
        assert!(!ctx.has_account(&b, Some(&account("eth-0", ETH))));
        ctx.revoke_account(&a, Some(&account("eth-0", ETH)));
        assert!(ctx.has_account(&a, Some(&account("eth-1", ETH))));
        assert!(ctx.has_account(&a, Some(&account("sol-0", SOL))));
        let mut non_string = DictValue::new();
        non_string.set("unique_key", Value::Int(1));
        assert!(!ctx.is_valid_object(&non_string));
        let mut address_only = DictValue::new();
        address_only.set("address", Value::String("0xabc".to_string()));
        assert!(!ctx.is_valid_object(&address_only));
        assert_eq!(CoinType::ETH.0, 60);
        assert_eq!(CoinType::SOL.0, 501);
        assert_eq!(CoinType::ADA.0, 1815);
        assert_eq!(CoinType::DOT.0, 354);
    }
}
