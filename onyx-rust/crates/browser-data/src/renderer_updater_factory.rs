// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! مصنع محدّث العارض — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1):
//! `browser/profiles/brave_renderer_updater_factory.
//! {h,cc}` (حقوق 2021): الاسم واختيارات الملفات
//! والاعتماد والإنشاء مع سياق التصفح.
//!
//! `BraveRendererUpdater` نفسه وقلب الخدمات المفتاحية
//! عند حد الربط وChromium كما هما؛ هنا قرارات المصنع
//! فقط. لا اختبارات أصلية في اللقطة؛ اختبارات أسفل
//! الملف من عندنا.

/// يقابل اسم الخدمة `"BraveRendererUpdater"` في منشئ
/// المصنع.
pub const SERVICE_NAME: &str = "BraveRendererUpdater";

/// يقابل `ProfileSelection` بقدر ما يستعمله المصنع.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProfileSelection {
    /// يقابل `ProfileSelection::kOwnInstance`.
    OwnInstance,
}

/// يقابل `ProfileSelections::Builder().WithRegular(...)
/// .WithGuest(...).Build()` في منشئ المصنع بترتيبه.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProfileSelections {
    /// يقابل `WithRegular(ProfileSelection::kOwnInstance)`.
    pub regular: ProfileSelection,
    /// يقابل `WithGuest(ProfileSelection::kOwnInstance)`.
    pub guest: ProfileSelection,
}

/// اختيارات ملفات المصنع كما في الأصل.
pub const PROFILE_SELECTIONS: ProfileSelections = ProfileSelections {
    regular: ProfileSelection::OwnInstance,
    guest: ProfileSelection::OwnInstance,
};

/// يقابل `ServiceIsCreatedWithBrowserContext()`: دائمًا
/// `true`.
pub fn service_is_created_with_browser_context() -> bool {
    true
}

/// يقابل `GetForProfile(profile)`: جلب الخدمة مع
/// الإنشاء (`GetServiceForBrowserContext(profile, true)`)
/// — يعيد علم الإنشاء الذي يمرره حد الربط.
pub fn get_for_profile_create() -> bool {
    true
}

/// يقابل اعتماد المنشئ بشرط بناء المحفظة: إن فُعّلت
/// `ENABLE_BRAVE_WALLET` اعتمد المصنع على
/// `BraveWalletServiceFactory` ومرر خدمة حلقة المفاتيح
/// (أو `None` إن غابت خدمة المحفظة) لمحدّث العارض،
/// وإلا بُني بلا حلقة مفاتيح. يعيد هل يوجد اعتماد.
pub fn depends_on_brave_wallet_service_factory(brave_wallet_build_enabled: bool) -> bool {
    brave_wallet_build_enabled
}

/// قرار `BuildServiceInstanceForBrowserContext(context)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BuildServiceDecision {
    /// بناء المحفظة مفعّل: `BraveRendererUpdater(profile,
    /// keyring_service, local_state)` حيث `keyring_service`
    /// موجود إن وجدت خدمة المحفظة وإلا `nullptr`.
    WithKeyringService {
        /// هل خدمة حلقة المفاتيح موجودة؟
        keyring_service_present: bool,
    },
    /// بلا محفظة: `BraveRendererUpdater(profile,
    /// local_state)` فقط.
    WithoutKeyringService,
}

/// يقابل `BuildServiceInstanceForBrowserContext` بفرعي
/// بناء المحفظة وفحص غياب خدمتها؛ الإنشاء نفسه فعل ربط.
pub fn build_service_instance_decision(
    brave_wallet_build_enabled: bool,
    brave_wallet_service_present: bool,
) -> BuildServiceDecision {
    if brave_wallet_build_enabled {
        BuildServiceDecision::WithKeyringService {
            keyring_service_present: brave_wallet_service_present,
        }
    } else {
        BuildServiceDecision::WithoutKeyringService
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn factory_name_and_selections_are_literal() {
        assert_eq!(SERVICE_NAME, "BraveRendererUpdater");
        assert_eq!(PROFILE_SELECTIONS.regular, ProfileSelection::OwnInstance);
        assert_eq!(PROFILE_SELECTIONS.guest, ProfileSelection::OwnInstance);
    }

    #[test]
    fn factory_creation_semantics() {
        assert!(service_is_created_with_browser_context());
        assert!(get_for_profile_create());
        assert!(depends_on_brave_wallet_service_factory(true));
        assert!(!depends_on_brave_wallet_service_factory(false));
        assert_eq!(
            build_service_instance_decision(true, true),
            BuildServiceDecision::WithKeyringService {
                keyring_service_present: true
            }
        );
        assert_eq!(
            build_service_instance_decision(true, false),
            BuildServiceDecision::WithKeyringService {
                keyring_service_present: false
            }
        );
        assert_eq!(
            build_service_instance_decision(false, true),
            BuildServiceDecision::WithoutKeyringService
        );
    }
}
