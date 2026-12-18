// Copyright (c) 2021 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! ترجمة حرفية من
//! `components/permissions/contexts/brave_wallet_permission_context.h`
//! و`.cc` في brave-core 1.104.1، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b`.
//! حدود Chromium والمحفظة (`PermissionRequestManager`،
//! `PermissionControllerDelegate`، `brave_wallet`
//! permission_utils، `PermissionUtil`، أنواع mojom)
//! واجهات/دوال ممررة بأسماء الأصل؛ المترجم هنا هو
//! منطق Brave: الحراس بترتيبها، تقسيم القبول/الإلغاء،
//! التجميع، ومسارات الإضافة/الحذف. إنشاء المطالبات
//! الفعلي و`BarrierCallback` عند حد الربط.
//! لا CHECK/NOTREACHED/DCHECK في الملف الأصلي.

use crate::bounds::{
    CommandLine, ContentSetting, ContentSettingPatternSource, ContentSettingsPattern,
    ContentSettingsType, FeatureList, Gurl, HostContentSettingsMap, L10nUtil, PermissionRequest,
    RequestType,
};
use crate::brave_wallet_account_permission_context::AccountId;
use crate::permission_lifetime_utils::{create_permission_lifetime_options, set_request_lifetime};

/// يقابل `blink::PermissionType` بقدر المقارنة والتمرير.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PermissionType(pub i32);

/// يقابل `blink::mojom::PermissionStatus` بالقيم المسماة
/// في الوحدة.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PermissionStatus {
    Granted,
    Denied,
    Ask,
}

/// يقابل `brave_wallet::mojom::PermissionLifetimeOption`:
/// فهرس في خيارات العمر كما `static_cast<size_t>(option)`
/// في الأصل.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WalletPermissionLifetimeOption(pub usize);

impl WalletPermissionLifetimeOption {
    /// قيم `brave_wallet.mojom` بترتيب خيارات العمر.
    pub const K_PAGE_CLOSED: WalletPermissionLifetimeOption = WalletPermissionLifetimeOption(0);
    pub const K_24_HOURS: WalletPermissionLifetimeOption = WalletPermissionLifetimeOption(1);
    pub const K_7_DAYS: WalletPermissionLifetimeOption = WalletPermissionLifetimeOption(2);
    pub const K_FOREVER: WalletPermissionLifetimeOption = WalletPermissionLifetimeOption(3);
}

fn ends_with_insensitive_ascii(s: &str, suffix: &str) -> bool {
    // بايتيًا كما `base::EndsWith` في الأصل: لا انهيار
    // على حدود UTF-8، واللاحقة الفارغة تطابق دائمًا.
    s.len() >= suffix.len()
        && s.as_bytes()[s.len() - suffix.len()..].eq_ignore_ascii_case(suffix.as_bytes())
}

/// يقابل `IsAccepted` في الأصل.
pub fn is_accepted(request: &PermissionRequest, accounts: &[String]) -> bool {
    for account in accounts {
        if ends_with_insensitive_ascii(&request.requesting_origin.host(), account) {
            return true;
        }
    }
    false
}

/// Returns `account` when granted, a null `AccountIdPtr`
/// otherwise.
/// يقابل `HandleWalletPermissionResult`.
pub fn handle_wallet_permission_result(
    account: AccountId,
    results: &[PermissionStatus],
) -> Option<AccountId> {
    if results.len() == 1 && results[0] == PermissionStatus::Granted {
        return Some(account);
    }
    None
}

/// يقابل `AggregatePermissionResults`: إسقاط الفارغ
/// وحفظ الترتيب؛ تشغيل الرد عند حد الربط.
pub fn aggregate_permission_results(results: Vec<Option<AccountId>>) -> Vec<AccountId> {
    let mut allowed_accounts = Vec::new();
    for result in results.into_iter().flatten() {
        allowed_accounts.push(result);
    }
    allowed_accounts
}

/// Permission type of `account_id`'s coin, or nullopt if
/// the coin has no dApp permission.
/// يقابل `GetAccountPermissionType`؛ التحويلان حدّان
/// (`CoinTypeToContentSettingsType` و
/// `PermissionUtil::ContentSettingsTypeToPermissionType`).
pub fn get_account_permission_type(
    account_id: &AccountId,
    coin_type_to_content_settings_type: &dyn Fn(&AccountId) -> Option<ContentSettingsType>,
    content_settings_type_to_permission_type: &dyn Fn(
        ContentSettingsType,
    ) -> Option<PermissionType>,
) -> Option<PermissionType> {
    let content_settings_type = coin_type_to_content_settings_type(account_id)?;
    content_settings_type_to_permission_type(content_settings_type)
}

/// يقابل `IsWalletPermissionForAccount`؛ تحليل أصل
/// الطلب الفرعي حد
/// (`brave_wallet::ParseRequestingOriginFromSubRequest`)
/// يعيد الحساب المخزن أو `None`.
pub fn is_wallet_permission_for_account(
    pattern: &ContentSettingsPattern,
    content_type: ContentSettingsType,
    account: &str,
    parse_requesting_origin_from_sub_request: &dyn Fn(ContentSettingsType, &Gurl) -> Option<String>,
) -> bool {
    if !pattern.matches_single_origin() {
        return false;
    }
    let representative_url = pattern.to_representative_url();
    if !representative_url.is_valid() {
        return false;
    }
    match parse_requesting_origin_from_sub_request(content_type, &representative_url) {
        Some(stored_account) => stored_account.eq_ignore_ascii_case(account),
        None => false,
    }
}

/// يقابل `permissions::BraveWalletPermissionContext`.
#[derive(Debug)]
pub struct BraveWalletPermissionContext {
    content_settings_type: ContentSettingsType,
}

impl BraveWalletPermissionContext {
    pub fn new(content_settings_type: ContentSettingsType) -> Self {
        BraveWalletPermissionContext {
            content_settings_type,
        }
    }

    pub fn content_settings_type(&self) -> ContentSettingsType {
        self.content_settings_type
    }

    /// يقابل `IsRestrictedToSecureOrigins` في الأصل.
    pub fn is_restricted_to_secure_origins(&self) -> bool {
        // For parity with Crypto Wallets and MM we should
        // allow a permission prompt to be shown for HTTP
        // sites. Developers often use localhost for
        // development for example.
        false
    }

    /// يقابل قلب `AcceptOrCancel`: تقسيم الطلبات
    /// المقبولة/الملغاة وضبط عمر المقبولة؛ غياب
    /// المدير (`manager == nullptr`) يعيد `None` بلا
    /// فعل، و`AcceptDenyCancel` عند حد الربط.
    /// يعيد فهارس (مقبولة، ملغاة).
    pub fn accept_or_cancel(
        requests: Option<&mut [PermissionRequest]>,
        accepted_identifiers: &[String],
        option: WalletPermissionLifetimeOption,
        feature_list: &dyn FeatureList,
        l10n: &dyn L10nUtil,
        command_line: &CommandLine,
    ) -> Option<(Vec<usize>, Vec<usize>)> {
        let requests = requests?;
        let mut allowed_requests = Vec::new();
        let mut cancelled_requests = Vec::new();
        for (index, request) in requests.iter_mut().enumerate() {
            if is_accepted(request, accepted_identifiers) {
                let options = create_permission_lifetime_options(l10n, command_line);
                set_request_lifetime(feature_list, &options, option.0, request);
                allowed_requests.push(index);
            } else {
                cancelled_requests.push(index);
            }
        }
        Some((allowed_requests, cancelled_requests))
    }

    /// يقابل `Cancel`: غياب مدير الطلبات لا فعل،
    /// ووجوده إلغاء الكل (`Dismiss(monostate)` عند حد
    /// الربط؛ يعيد هل يُستدعى).
    pub fn cancel(has_permission_request_manager: bool) -> bool {
        // Dismiss all requests.
        has_permission_request_manager
    }

    /// يقابل `HasRequestsInProgress`: غياب المدير
    /// `false`، وفحص أول طلب فقط.
    pub fn has_requests_in_progress(
        requests: Option<&[PermissionRequest]>,
        request_type: RequestType,
    ) -> bool {
        let Some(requests) = requests else {
            return false;
        };
        // Only check the first entry because it will not
        // be grouped with other types
        !requests.is_empty() && requests[0].request_type() == request_type
    }

    /// يقابل حراس `RequestWalletPermissions` بترتيب
    /// الأصل: كل حارس فاشل رد فارغ (`None`)، والنجاح
    /// أصول الطلبات الفرعية بترتيب الحسابات. إرسال
    /// المطالبات وتجميع الردود عند حد الربط.
    #[allow(clippy::too_many_arguments)]
    pub fn request_wallet_permissions_guards(
        has_render_frame_host: bool,
        has_web_contents: bool,
        requesting_origin_matches_last_committed: bool,
        has_permission_controller_delegate: bool,
        accounts_coin_type: Option<()>,
        permission: Option<PermissionType>,
        accounts_len: usize,
        sub_request_origins: Vec<Gurl>,
    ) -> Option<Vec<Gurl>> {
        if !has_render_frame_host {
            return None;
        }
        if !has_web_contents {
            return None;
        }
        if !requesting_origin_matches_last_committed {
            return None;
        }
        if !has_permission_controller_delegate {
            return None;
        }
        // All accounts share the same coin, so they all
        // request the same permission.
        accounts_coin_type?;
        permission?;
        if accounts_len != sub_request_origins.len() {
            return None;
        }
        Some(sub_request_origins)
    }

    /// يقابل قلب `GetAllowedAccounts`: حراس الإطار
    /// والرابط والوكيل، ثم لكل حساب نوع إذنه وحظر
    /// الأصل وأصل الطلب الفرعي وحالته. الاستدعاءات
    /// الخارجية حدود ممررة.
    #[allow(clippy::too_many_arguments)]
    pub fn get_allowed_accounts(
        has_render_frame_host: bool,
        last_committed_url_empty: bool,
        has_permission_controller_delegate: bool,
        accounts: &[AccountId],
        account_permission_type: &dyn Fn(&AccountId) -> Option<PermissionType>,
        is_permission_denied: &dyn Fn(PermissionType) -> bool,
        sub_request_origin: &dyn Fn(&AccountId) -> Option<Gurl>,
        permission_status_for_sub_request: &dyn Fn(PermissionType, &Gurl) -> PermissionStatus,
    ) -> Vec<AccountId> {
        if !has_render_frame_host {
            return Vec::new();
        }
        // Fail if there is no last committed URL yet
        if last_committed_url_empty {
            return Vec::new();
        }
        if !has_permission_controller_delegate {
            return Vec::new();
        }
        let mut allowed_accounts = Vec::new();
        for account in accounts {
            let Some(permission) = account_permission_type(account) else {
                continue;
            };
            // Per-account grants live on a separate
            // sub-request origin, so a block on the
            // origin or a global block must be checked
            // explicitly.
            if is_permission_denied(permission) {
                continue;
            }
            if let Some(sub_origin) = sub_request_origin(account) {
                if permission_status_for_sub_request(permission, &sub_origin)
                    == PermissionStatus::Granted
                {
                    allowed_accounts.push(account.clone());
                }
            }
        }
        allowed_accounts
    }

    /// يقابل `IsPermissionDenied`: غياب الوكيل `false`.
    pub fn is_permission_denied(status: Option<PermissionStatus>) -> bool {
        match status {
            None => false,
            Some(status) => status == PermissionStatus::Denied,
        }
    }

    /// Grants the permission without a prompt, for flows
    /// where the user gesture is itself the consent.
    /// يقابل `AddPermission`؛ كتابة الإعداد على خريطة
    /// الحد.
    pub fn add_permission(
        map: &mut dyn HostContentSettingsMap,
        account_id: &AccountId,
        has_permission: bool,
        coin_type_to_content_settings_type: &dyn Fn(&AccountId) -> Option<ContentSettingsType>,
        sub_request_origin: &dyn Fn(&AccountId) -> Option<Gurl>,
    ) -> bool {
        if has_permission {
            return true;
        }
        let Some(content_settings_type) = coin_type_to_content_settings_type(account_id) else {
            return false;
        };
        let Some(sub_origin) = sub_request_origin(account_id) else {
            return false;
        };
        map.set_content_setting_default_scope(
            &sub_origin,
            &sub_origin,
            content_settings_type,
            ContentSetting::CONTENT_SETTING_ALLOW,
        );
        true
    }

    /// True when `account_id` has the permission granted
    /// for `origin`.
    /// يقابل `HasPermission` بحراسه بترتيب الأصل.
    pub fn has_permission(
        has_permission_controller_delegate: bool,
        account_id: &AccountId,
        account_permission_type: &dyn Fn(&AccountId) -> Option<PermissionType>,
        is_permission_denied: &dyn Fn(PermissionType) -> bool,
        sub_request_origin: &dyn Fn(&AccountId) -> Option<Gurl>,
        permission_status: &dyn Fn(PermissionType, &Gurl) -> PermissionStatus,
    ) -> bool {
        if !has_permission_controller_delegate {
            return false;
        }
        let Some(permission) = account_permission_type(account_id) else {
            return false;
        };
        if is_permission_denied(permission) {
            return false;
        }
        let Some(sub_origin) = sub_request_origin(account_id) else {
            return false;
        };
        permission_status(permission, &sub_origin) == PermissionStatus::Granted
    }

    /// يقابل `ResetPermission`: يعيد أصل الطلب الفرعي
    /// المطلوب إعادة ضبطه عند حد الربط، أو `None`
    /// عند أي حارس.
    pub fn reset_permission(
        has_permission_controller_delegate: bool,
        account_id: &AccountId,
        account_permission_type: &dyn Fn(&AccountId) -> Option<PermissionType>,
        sub_request_origin: &dyn Fn(&AccountId) -> Option<Gurl>,
    ) -> Option<(PermissionType, Gurl)> {
        if !has_permission_controller_delegate {
            return None;
        }
        let permission = account_permission_type(account_id)?;
        let sub_origin = sub_request_origin(account_id)?;
        Some((permission, sub_origin))
    }

    /// يقابل `GetWebSitesWithPermission`: المسموح فقط،
    /// بنص نمطه الأساسي وبترتيب الإعدادات.
    pub fn get_web_sites_with_permission(settings: &[ContentSettingPatternSource]) -> Vec<String> {
        let mut result = Vec::new();
        for setting in settings {
            if setting.get_content_setting() != ContentSetting::CONTENT_SETTING_ALLOW {
                continue;
            }
            result.push(setting.primary_pattern.to_string());
        }
        result
    }

    /// يقابل `ResetWebSitePermission`: غياب الوكيل أو
    /// رابط غير صالح `false`؛ الإعادة عند حد الربط.
    pub fn reset_web_site_permission(
        has_permission_controller_delegate: bool,
        formed_website: &str,
    ) -> Option<Gurl> {
        let url = Gurl::new(formed_website);
        if !has_permission_controller_delegate || !url.is_valid() {
            return None;
        }
        Some(url)
    }

    /// يقابل `ResetPermissionsForAccount`: حراس النوع
    /// والمعرّف ثم مسح بشرط الحساب على خريطة الحد.
    pub fn reset_permissions_for_account(
        map: &mut dyn HostContentSettingsMap,
        account_id: &AccountId,
        coin_type_to_content_settings_type: &dyn Fn(&AccountId) -> Option<ContentSettingsType>,
        account_permission_identifier: &dyn Fn(&AccountId) -> String,
        parse_requesting_origin_from_sub_request: &dyn Fn(
            ContentSettingsType,
            &Gurl,
        ) -> Option<String>,
    ) {
        let Some(content_settings_type) = coin_type_to_content_settings_type(account_id) else {
            return;
        };
        let account = account_permission_identifier(account_id);
        if account.is_empty() {
            return;
        }
        map.clear_settings_for_one_type_with_predicate(
            content_settings_type,
            &|setting: &ContentSettingPatternSource| {
                is_wallet_permission_for_account(
                    &setting.primary_pattern,
                    content_settings_type,
                    &account,
                    parse_requesting_origin_from_sub_request,
                )
            },
        );
    }

    /// يقابل `ResetAllPermissions`: مسح الأنواع الأربعة
    /// بترتيب الأصل.
    pub fn reset_all_permissions(map: &mut dyn HostContentSettingsMap) {
        map.clear_settings_for_one_type(ContentSettingsType::BRAVE_ETHEREUM);
        map.clear_settings_for_one_type(ContentSettingsType::BRAVE_SOLANA);
        map.clear_settings_for_one_type(ContentSettingsType::BRAVE_CARDANO);
        map.clear_settings_for_one_type(ContentSettingsType::BRAVE_POLKADOT);
    }
}

#[cfg(test)]
mod tests {
    //! انعكاس منطق
    //! `brave_wallet_permission_context_unittest.cc`
    //! بقدر الحد (Add/Reset/ResetAll/ResetForAccount/
    //! GetWebSites/ResetWebSite) وفروع المساعدات.

    use super::*;
    use crate::bounds::{
        FixedFeatureList, InMemoryHostContentSettingsMap, MessageIdL10n, TimeDelta,
    };
    use crate::brave_wallet_account_permission_context::CoinType;

    fn account(key: &str) -> AccountId {
        AccountId {
            unique_key: key.to_string(),
            coin: CoinType::ETH,
        }
    }
    fn request(host: &str, t: RequestType) -> PermissionRequest {
        PermissionRequest::new(
            true,
            t,
            Gurl::new(&format!("https://{host}")),
            ContentSettingsType::BRAVE_ETHEREUM,
        )
    }

    #[test]
    fn is_accepted_suffix_case_insensitive() {
        let req = request("example.com0xABC", RequestType::KOther);
        assert!(is_accepted(&req, &["0xabc".to_string()]));
        assert!(!is_accepted(&req, &["0xdef".to_string()]));
        assert!(!is_accepted(&req, &[]));
        // لاحقة فارغة تطابق كما EndsWith في الأصل،
        // وغير ASCII لا ينهار على حد UTF-8 (مراجعة 7).
        assert!(is_accepted(&req, &[String::new()]));
        let unicode = request("example.com\u{00e9}abc", RequestType::KOther);
        assert!(!is_accepted(&unicode, &["\u{00e9}ab".to_string()]));
        assert!(BraveWalletPermissionContext::cancel(true));
        assert!(!BraveWalletPermissionContext::cancel(false));
        assert_eq!(WalletPermissionLifetimeOption::K_FOREVER.0, 3);
    }

    #[test]
    fn handle_and_aggregate_results() {
        assert_eq!(
            handle_wallet_permission_result(account("a"), &[PermissionStatus::Granted]),
            Some(account("a"))
        );
        assert_eq!(
            handle_wallet_permission_result(account("a"), &[PermissionStatus::Denied]),
            None
        );
        assert_eq!(handle_wallet_permission_result(account("a"), &[]), None);
        assert_eq!(
            aggregate_permission_results(vec![Some(account("a")), None, Some(account("b"))]),
            vec![account("a"), account("b")]
        );
    }

    #[test]
    fn accept_or_cancel_partitions_and_sets_lifetime() {
        let mut requests = vec![
            request("example.com0xabc", RequestType::KOther),
            request("example.com0xdef", RequestType::KOther),
        ];
        let result = BraveWalletPermissionContext::accept_or_cancel(
            Some(&mut requests),
            &["0xabc".to_string()],
            WalletPermissionLifetimeOption(1),
            &FixedFeatureList(true),
            &MessageIdL10n,
            &CommandLine::new(),
        );
        assert_eq!(result, Some((vec![0], vec![1])));
        assert_eq!(requests[0].get_lifetime(), Some(TimeDelta::hours(24)));
        assert_eq!(requests[1].get_lifetime(), None);
        // غياب المدير: لا فعل.
        assert_eq!(
            BraveWalletPermissionContext::accept_or_cancel(
                None,
                &[],
                WalletPermissionLifetimeOption(0),
                &FixedFeatureList(true),
                &MessageIdL10n,
                &CommandLine::new(),
            ),
            None
        );
    }

    #[test]
    fn has_requests_in_progress_first_only() {
        let requests = vec![
            request("example.com", RequestType::KWidevine),
            request("example.com", RequestType::KOther),
        ];
        assert!(BraveWalletPermissionContext::has_requests_in_progress(
            Some(&requests),
            RequestType::KWidevine
        ));
        assert!(!BraveWalletPermissionContext::has_requests_in_progress(
            Some(&requests),
            RequestType::KOther
        ));
        assert!(!BraveWalletPermissionContext::has_requests_in_progress(
            None,
            RequestType::KWidevine
        ));
        assert!(!BraveWalletPermissionContext::has_requests_in_progress(
            Some(&[]),
            RequestType::KWidevine
        ));
    }

    #[test]
    fn request_guards_in_order() {
        let ok = BraveWalletPermissionContext::request_wallet_permissions_guards(
            true,
            true,
            true,
            true,
            Some(()),
            Some(PermissionType(1)),
            1,
            vec![Gurl::new("https://example.com0xabc")],
        );
        assert!(ok.is_some());
        for (rfh, wc, origin, delegate, coin, permission, len) in [
            (
                false,
                true,
                true,
                true,
                Some(()),
                Some(PermissionType(1)),
                1,
            ),
            (
                true,
                false,
                true,
                true,
                Some(()),
                Some(PermissionType(1)),
                1,
            ),
            (
                true,
                true,
                false,
                true,
                Some(()),
                Some(PermissionType(1)),
                1,
            ),
            (
                true,
                true,
                true,
                false,
                Some(()),
                Some(PermissionType(1)),
                1,
            ),
            (true, true, true, true, None, Some(PermissionType(1)), 1),
            (true, true, true, true, Some(()), None, 1),
            (true, true, true, true, Some(()), Some(PermissionType(1)), 2),
        ] {
            assert!(
                BraveWalletPermissionContext::request_wallet_permissions_guards(
                    rfh,
                    wc,
                    origin,
                    delegate,
                    coin,
                    permission,
                    len,
                    vec![Gurl::new("https://example.com0xabc")],
                )
                .is_none()
            );
        }
    }

    #[test]
    fn add_permission_writes_allow_and_short_circuits() {
        let mut map = InMemoryHostContentSettingsMap::new();
        let sub = Gurl::new("https://example.com0xabc");
        let added = BraveWalletPermissionContext::add_permission(
            &mut map,
            &account("a"),
            false,
            &|_| Some(ContentSettingsType::BRAVE_ETHEREUM),
            &|_| Some(sub.clone()),
        );
        assert!(added);
        assert_eq!(
            map.get_content_setting(&sub, &sub, ContentSettingsType::BRAVE_ETHEREUM),
            ContentSetting::CONTENT_SETTING_ALLOW
        );
        // موجود أصلًا: true بلا كتابة.
        assert!(BraveWalletPermissionContext::add_permission(
            &mut map,
            &account("a"),
            true,
            &|_| None,
            &|_| None,
        ));
        // نوع أو أصل فرعي مفقود: false.
        assert!(!BraveWalletPermissionContext::add_permission(
            &mut map,
            &account("a"),
            false,
            &|_| None,
            &|_| Some(sub.clone()),
        ));
        assert!(!BraveWalletPermissionContext::add_permission(
            &mut map,
            &account("a"),
            false,
            &|_| Some(ContentSettingsType::BRAVE_ETHEREUM),
            &|_| None,
        ));
    }

    #[test]
    fn has_and_reset_permission_guards() {
        let sub = Gurl::new("https://example.com0xabc");
        assert!(BraveWalletPermissionContext::has_permission(
            true,
            &account("a"),
            &|_| Some(PermissionType(1)),
            &|_| false,
            &|_| Some(sub.clone()),
            &|_, _| PermissionStatus::Granted,
        ));
        assert!(!BraveWalletPermissionContext::has_permission(
            true,
            &account("a"),
            &|_| Some(PermissionType(1)),
            &|_| true,
            &|_| Some(sub.clone()),
            &|_, _| PermissionStatus::Granted,
        ));
        assert!(!BraveWalletPermissionContext::has_permission(
            false,
            &account("a"),
            &|_| Some(PermissionType(1)),
            &|_| false,
            &|_| Some(sub.clone()),
            &|_, _| PermissionStatus::Granted,
        ));
        assert_eq!(
            BraveWalletPermissionContext::reset_permission(
                true,
                &account("a"),
                &|_| Some(PermissionType(1)),
                &|_| Some(sub.clone()),
            ),
            Some((PermissionType(1), sub))
        );
        assert_eq!(
            BraveWalletPermissionContext::reset_permission(
                false,
                &account("a"),
                &|_| Some(PermissionType(1)),
                &|_| None,
            ),
            None
        );
    }

    #[test]
    fn get_allowed_accounts_filters() {
        let accounts = vec![account("a"), account("b"), account("c")];
        let allowed = BraveWalletPermissionContext::get_allowed_accounts(
            true,
            false,
            true,
            &accounts,
            &|a| {
                if a.unique_key == "c" {
                    None
                } else {
                    Some(PermissionType(1))
                }
            },
            &|_| false,
            &|a| Some(Gurl::new(&format!("https://example.com{}", a.unique_key))),
            &|_, url| {
                if url.host().ends_with('a') {
                    PermissionStatus::Granted
                } else {
                    PermissionStatus::Denied
                }
            },
        );
        assert_eq!(allowed, vec![account("a")]);
        // حراس الإطار/الرابط/الوكيل.
        for (rfh, empty, delegate) in [
            (false, false, true),
            (true, true, true),
            (true, false, false),
        ] {
            assert!(BraveWalletPermissionContext::get_allowed_accounts(
                rfh,
                empty,
                delegate,
                &accounts,
                &|_| Some(PermissionType(1)),
                &|_| false,
                &|_| Some(Gurl::new("https://example.com")),
                &|_, _| PermissionStatus::Granted,
            )
            .is_empty());
        }
    }

    #[test]
    fn websites_reset_and_reset_all() {
        let mut map = InMemoryHostContentSettingsMap::new();
        let o = Gurl::new("https://example.com0xabc");
        map.set_content_setting_default_scope(
            &o,
            &o,
            ContentSettingsType::BRAVE_ETHEREUM,
            ContentSetting::CONTENT_SETTING_ALLOW,
        );
        let o2 = Gurl::new("https://brave.com0xdef");
        map.set_content_setting_default_scope(
            &o2,
            &o2,
            ContentSettingsType::BRAVE_ETHEREUM,
            ContentSetting::CONTENT_SETTING_BLOCK,
        );
        let settings = map.get_settings_for_one_type(ContentSettingsType::BRAVE_ETHEREUM);
        assert_eq!(
            BraveWalletPermissionContext::get_web_sites_with_permission(&settings),
            vec![o.spec().to_string()]
        );
        assert_eq!(
            BraveWalletPermissionContext::reset_web_site_permission(true, o.spec()),
            Some(o.clone())
        );
        assert_eq!(
            BraveWalletPermissionContext::reset_web_site_permission(false, o.spec()),
            None
        );
        assert_eq!(
            BraveWalletPermissionContext::reset_web_site_permission(true, "not a url"),
            None
        );
        BraveWalletPermissionContext::reset_all_permissions(&mut map);
        assert_eq!(
            map.cleared_types,
            vec![
                ContentSettingsType::BRAVE_ETHEREUM,
                ContentSettingsType::BRAVE_SOLANA,
                ContentSettingsType::BRAVE_CARDANO,
                ContentSettingsType::BRAVE_POLKADOT,
            ]
        );
        assert!(map
            .get_settings_for_one_type(ContentSettingsType::BRAVE_ETHEREUM)
            .is_empty());
    }

    #[test]
    fn reset_permissions_for_account_predicate() {
        let mut map = InMemoryHostContentSettingsMap::new();
        let o = Gurl::new("https://example.com0xabc");
        let o2 = Gurl::new("https://brave.com0xdef");
        for url in [&o, &o2] {
            map.set_content_setting_default_scope(
                url,
                url,
                ContentSettingsType::BRAVE_ETHEREUM,
                ContentSetting::CONTENT_SETTING_ALLOW,
            );
        }
        BraveWalletPermissionContext::reset_permissions_for_account(
            &mut map,
            &account("a"),
            &|_| Some(ContentSettingsType::BRAVE_ETHEREUM),
            &|_| "0xabc".to_string(),
            &|_, url| {
                // حد التحليل: الحساب لاحقة المضيف بعد النطاق.
                let host = url.host();
                host.strip_prefix("example.com")
                    .or_else(|| host.strip_prefix("brave.com"))
                    .map(|s| s.to_string())
            },
        );
        let remaining = map.get_settings_for_one_type(ContentSettingsType::BRAVE_ETHEREUM);
        assert_eq!(remaining.len(), 1);
        assert_eq!(remaining[0].primary_pattern.to_string(), o2.spec());
    }

    #[test]
    fn not_restricted_to_secure_origins() {
        let ctx = BraveWalletPermissionContext::new(ContentSettingsType::BRAVE_ETHEREUM);
        assert!(!ctx.is_restricted_to_secure_origins());
        assert_eq!(
            ctx.content_settings_type(),
            ContentSettingsType::BRAVE_ETHEREUM
        );
    }
}
