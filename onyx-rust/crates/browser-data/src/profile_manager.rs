// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! قرارات مدير الملفات الشخصية — ترجمة حرفية إلى Rust
//! من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1):
//! `browser/profiles/brave_profile_manager.{h,cc}` (حقوق
//! 2019) بقراراته النقية: عدّ الملفات، مزامنة Media
//! Router عند الإقلاع، السماح بالمسار، حارس Tor
//! القديم، حارس ملف وكيل الذكاء، وprefs غير الشخصي.
//! ثابتا المجلدين من `components/constants/
//! brave_constants.cc` و`components/tor/tor_constants.h`،
//! واسم pref إعادة التشغيل من `components/constants/
//! pref_names.h`.
//!
//! قلب `ProfileManager` وخدمات الإقلاع عند Chromium
//! وحد الربط كما هما؛ هنا تخصيص Brave فقط. أسماء prefs
//! غير الشخصي الثلاثة عند Chromium فلا تُخترع قيمها
//! النصية. اختبارا Media Router في الأصل على مدير
//! كامل فلا ينعكسان حرفيًا؛ فرعاهما مختبران هنا.

/// يقابل `brave::kAIChatAgentProfileDir`.
pub const K_AI_CHAT_AGENT_PROFILE_DIR: &str = "ai_chat_agent_profile";

/// يقابل `tor::kTorProfileDir` (مهمل في الأصل).
pub const K_TOR_PROFILE_DIR: &str = "Tor Profile";

/// Cast extension requires a browser restart once the
/// setting is toggled. kEnableMediaRouterOnRestart is used
/// as a proxy to identify the current state of the switch
/// and prefs::kEnableMediaRouter is updated to
/// kEnableMediaRouterOnRestart on restart.
///
/// يقابل `kEnableMediaRouterOnRestart`.
pub const K_ENABLE_MEDIA_ROUTER_ON_RESTART: &str = "brave.enable_media_router_on_restart";

/// يقابل قرار `BraveProfileManager::GetNumberOfProfiles()`:
/// عدّ الأعلى ناقص واحد إن كان ملف وكيل الذكاء مفعّلًا
/// وموجودًا والعدّ موجبًا («Don't include AI Chat agent
/// profile in the count»). شرطا البناء والfeature مدخلا
/// حد ربط في `ai_chat_agent_profile_enabled`.
pub fn get_number_of_profiles(
    upstream_count: usize,
    ai_chat_agent_profile_enabled: bool,
    ai_chat_agent_profile_exists: impl FnOnce() -> bool,
) -> usize {
    let mut count = upstream_count;
    // قصر الدائرة كما الأصل: بحث السمات لا يجري إلا
    // والميزة مفعلة والعدّ موجب.
    if ai_chat_agent_profile_enabled && count > 0 && ai_chat_agent_profile_exists() {
        count -= 1;
    }
    count
}

/// قرار مزامنة Media Router في `InitProfileUserPrefs`
/// (غير Android فقط في الأصل).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaRouterSyncDecision {
    /// Android: لا مزامنة (`#if !BUILDFLAG(IS_ANDROID)`).
    SkipOnAndroid,
    /// `kEnableMediaRouterOnRestart` افتراضي: انسخ
    /// `kEnableMediaRouter` إليه حتى لا يفقد المستخدم
    /// إعداده.
    CopyEnableToOnRestart(bool),
    /// غير افتراضي: انسخ قيمة إعادة التشغيل إلى
    /// `kEnableMediaRouter` عند الإقلاع.
    CopyOnRestartToEnable(bool),
}

/// يقابل كتلة Media Router في `InitProfileUserPrefs`
/// بفرعيها وتعليقيهما؛ قراءتا الـpref عند حد الربط.
/// عقد حد الربط (بند 20): الأصل
/// (`brave_profile_manager.cc:208-209`) يفك
/// `FindPreference(kEnableMediaRouterOnRestart)` بلا
/// فحص null وبلا CHECK ثم `->IsDefaultValue()`، فغياب
/// الـpref UB/انهيار موضعي لا إيقاف CHECK موثق،
/// والتسجيل يجعله مستحيلًا عمليًا. لذا يمرر حد الربط
/// `bool` غير اختياري (ضمان التسجيل بالنوع) فلا expect
/// ولا abort مخترع هنا. الكتلة كلها
/// `#if !BUILDFLAG(IS_ANDROID)` فعلى Android لا يُقرأ
/// الـpref في الأصل وتُتجاهل القيمة الممررة هنا؛ على حد
/// الربط تمرير قيمة شكلية عندها دون قراءة الـpref أصلًا،
/// حتى لا تُدخل القراءة المبكرة أثرًا لا في الأصل.
pub fn media_router_sync_decision(
    is_android: bool,
    on_restart_is_default_value: bool,
    enable_media_router: bool,
    enable_media_router_on_restart: bool,
) -> MediaRouterSyncDecision {
    if is_android {
        return MediaRouterSyncDecision::SkipOnAndroid;
    }
    if on_restart_is_default_value {
        MediaRouterSyncDecision::CopyEnableToOnRestart(enable_media_router)
    } else {
        MediaRouterSyncDecision::CopyOnRestartToEnable(enable_media_router_on_restart)
    }
}

/// يقابل `IsAllowedProfilePath(path)`: «Chromium only
/// allows profiles to be created in the user_data_dir, but
/// we want to also be able to create profile in subfolders
/// of user_data_dir» — قرار الأعلى أو كون مجلد البيانات
/// أبًا لمجلد المسار، وكلاهما عند حد الربط.
pub fn is_allowed_profile_path(
    upstream_allowed: bool,
    user_data_dir_is_parent_of_path_dir: bool,
) -> bool {
    upstream_allowed || user_data_dir_is_parent_of_path_dir
}

/// قرار `LoadProfileByPath` قبل التفويض للأعلى.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoadProfileDecision {
    /// ملف Tor القديم: `return false` بلا تحميل.
    RejectLegacyTorProfile,
    /// التفويض لـ`ProfileManager::LoadProfileByPath`.
    DelegateToUpstream,
}

/// يقابل حارس Tor في `LoadProfileByPath` (بشرط بناء
/// `ENABLE_TOR` مدخلًا): منع تحميل ملف جلسة Tor القديم
/// حتى لا يُصدم بـ`DCHECK` التخزين.
pub fn load_profile_by_path_decision(
    tor_build_enabled: bool,
    profile_path_base_name: &str,
) -> LoadProfileDecision {
    if tor_build_enabled && profile_path_base_name == K_TOR_PROFILE_DIR {
        return LoadProfileDecision::RejectLegacyTorProfile;
    }
    LoadProfileDecision::DelegateToUpstream
}

/// يقابل حارس `SetProfileAsLastUsed(last_active)`:
/// منع ملف وكيل الذكاء من وقت نشاط حتى لا يُحسب
/// مستخدمًا أخيرًا في منتقي الملفات. يعيد هل يُفوَّض
/// للأعلى.
pub fn set_profile_as_last_used_delegates(
    ai_chat_agent_profile_build_enabled: bool,
    last_active_is_ai_chat_agent: bool,
) -> bool {
    !(ai_chat_agent_profile_build_enabled && last_active_is_ai_chat_agent)
}

/// prefs غير الشخصي الثلاثة بترتيب الأصل وقيمها
/// (`false` كلها)؛ أسماؤها النصية عند Chromium:
/// `kSigninAllowed` و`bookmarks::prefs::
/// kEditBookmarksEnabled` و`bookmarks::prefs::
/// kShowBookmarkBar`. التعليق الأصلي: «This overridden
/// method doesn't clear |kDefaultSearchProviderDataPrefName|.
/// W/o this, prefs set by TorWindowSearchEngineProviderService
/// is cleared during the initialization.»
pub const NON_PERSONAL_PROFILE_PREFS: [(&str, bool); 3] = [
    ("kSigninAllowed", false),
    ("kEditBookmarksEnabled", false),
    ("kShowBookmarkBar", false),
];

/// يقابل `BraveProfileManagerWithoutInit`: ضبط
/// `set_do_final_services_init(false)`.
pub const WITHOUT_INIT_DO_FINAL_SERVICES_INIT: bool = false;

/// يقابل `brave_shields::ControlType` بقيمه الرقمية
/// (`ALLOW=0, BLOCK, BLOCK_THIRD_PARTY, DEFAULT`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum HttpsUpgradeControlType {
    /// يقابل `ControlType::ALLOW`.
    Allow = 0,
    /// يقابل `ControlType::BLOCK`.
    Block = 1,
    /// يقابل `ControlType::BLOCK_THIRD_PARTY`.
    BlockThirdParty = 2,
    /// يقابل `ControlType::DEFAULT`.
    Default = 3,
}

/// فعل واحد من أفعال `MigrateHttpsUpgradeSettings`
/// بترتيب تنفيذها عند حد الربط.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HttpsMigrationAction {
    /// `SetHttpsUpgradeControlType(map, BLOCK, GURL())`.
    SetUpgradeBlock,
    /// `SetHttpsUpgradeControlType(map, BLOCK_THIRD_PARTY, GURL())`.
    SetUpgradeBlockThirdParty,
    /// `prefs->SetBoolean(kHttpsOnlyModeEnabled, value)`.
    SetHttpsOnlyModeEnabled(bool),
    /// `prefs->SetBoolean(kHttpsUpgradeSettingsMigrated, value)`.
    SetHttpsUpgradeSettingsMigrated(bool),
    /// `hfm_service->UpdatePrefs(HttpsFirstModeSetting::kDisabled)`.
    UpdateHttpsFirstModeDisabled,
    /// `UpdatePrefs(kEnabledFull)`.
    UpdateHttpsFirstModeEnabledFull,
    /// `UpdatePrefs(kEnabledBalanced)`.
    UpdateHttpsFirstModeEnabledBalanced,
}

/// يقابل `MigrateHttpsUpgradeSettings(profile)` بقراره
/// وفروعه بترتيبها: غياب خريطة الإعدادات عودة فورية،
/// وفرع `kBraveHttpsByDefault`، وفرع الانتقال للأعلى
/// (عودة إن هُجّر أو غابت خدمة HFM)، وفرع الرجوع
/// للخلف. المداخل قراءات حد الربط بترتيب الأصل.
#[allow(clippy::too_many_arguments)]
pub fn migrate_https_upgrade_settings_decision(
    host_content_settings_map_present: bool,
    https_by_default_enabled: bool,
    https_only_mode_enabled: bool,
    transition_to_upstream_enabled: bool,
    https_upgrade_settings_migrated: bool,
    https_first_mode_service_present: bool,
    current_control_type: HttpsUpgradeControlType,
) -> Vec<HttpsMigrationAction> {
    use HttpsMigrationAction::*;
    if !host_content_settings_map_present {
        return Vec::new();
    }
    if https_by_default_enabled {
        let mut actions = Vec::new();
        if https_only_mode_enabled {
            actions.push(SetUpgradeBlock);
            actions.push(SetHttpsOnlyModeEnabled(false));
        }
        actions.push(SetHttpsUpgradeSettingsMigrated(false));
        return actions;
    }
    if transition_to_upstream_enabled {
        if https_upgrade_settings_migrated || !https_first_mode_service_present {
            return Vec::new();
        }
        let mut actions = Vec::new();
        match current_control_type {
            HttpsUpgradeControlType::Allow => actions.push(UpdateHttpsFirstModeDisabled),
            HttpsUpgradeControlType::Block => actions.push(UpdateHttpsFirstModeEnabledFull),
            HttpsUpgradeControlType::BlockThirdParty => {
                actions.push(UpdateHttpsFirstModeEnabledBalanced)
            }
            HttpsUpgradeControlType::Default => {}
        }
        actions.push(SetHttpsUpgradeSettingsMigrated(true));
        return actions;
    }
    if current_control_type == HttpsUpgradeControlType::Block {
        return vec![SetHttpsOnlyModeEnabled(true), SetUpgradeBlockThirdParty];
    }
    Vec::new()
}

/// قرار `RecordInitialP3AValues(profile)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RecordInitialP3aDecision {
    /// تسجيل `RecordSponsoredImagesEnabledP3A` (بناء Ads
    /// والـprefان مسجلان).
    pub record_sponsored_images: bool,
    /// تسجيل `MaybeRecordInitialShieldsSettings` (ملف
    /// عادي فقط).
    pub record_shields_settings: bool,
}

/// يقابل `RecordInitialP3AValues`: بناء Ads يعود فورًا
/// إن غاب أي من الـprefين، ثم Shields للملف العادي
/// فقط. ترتيب الفحصين كما الأصل.
pub fn record_initial_p3a_values_decision(
    brave_ads_build_enabled: bool,
    sponsored_prefs_registered: bool,
    is_regular_profile: bool,
) -> RecordInitialP3aDecision {
    if brave_ads_build_enabled && !sponsored_prefs_registered {
        return RecordInitialP3aDecision {
            record_sponsored_images: false,
            record_shields_settings: false,
        };
    }
    RecordInitialP3aDecision {
        record_sponsored_images: brave_ads_build_enabled,
        record_shields_settings: is_regular_profile,
    }
}

/// خطوات `InitProfileUserPrefs` بترتيب الأصل.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InitProfileUserPrefsStep {
    /// `BravePrefProvider::CopyPluginSettingsForMigration`.
    CopyPluginSettingsForMigration,
    /// مزامنة Media Router (غير Android).
    MediaRouterSync,
    /// `ProfileManager::InitProfileUserPrefs`.
    UpstreamInit,
    /// `SetDefaultSearchVersion(profile, IsNewProfile())`.
    SetDefaultSearchVersion,
    /// `SetDefaultThirdPartyCookieBlockValue`.
    SetDefaultThirdPartyCookieBlockValue,
    /// `MaybeEnableBraveFeaturesPrefsForPerfTesting`.
    PerfTestingPrefs,
    /// `BraveHistoryEmbeddingsStatus::CreateForProfile`
    /// (بناء Local AI).
    HistoryEmbeddingsStatus,
}

/// ترتيب خطوات `InitProfileUserPrefs` بشرطي المنصة
/// والبناء كما الأصل.
pub fn init_profile_user_prefs_steps(
    is_android: bool,
    local_ai_build_enabled: bool,
) -> Vec<InitProfileUserPrefsStep> {
    use InitProfileUserPrefsStep::*;
    let mut steps = vec![CopyPluginSettingsForMigration];
    if !is_android {
        steps.push(MediaRouterSync);
    }
    steps.extend([
        UpstreamInit,
        SetDefaultSearchVersion,
        SetDefaultThirdPartyCookieBlockValue,
        PerfTestingPrefs,
    ]);
    if local_ai_build_enabled {
        steps.push(HistoryEmbeddingsStatus);
    }
    steps
}

/// خطوات `DoFinalInitForServices` بترتيب الأصل؛ إنشاء
/// الخدمات أفعال ربط، و`DCHECK(status)` لحالة GCM
/// (`brave_profile_manager.cc:270`) يقابله
/// `debug_assert!` في موضعه من الترتيب (بند 20).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DoFinalInitStep {
    /// `RecordInitialP3AValues`.
    RecordInitialP3aValues,
    /// `MigrateHttpsUpgradeSettings`.
    MigrateHttpsUpgradeSettings,
    /// `ProfileManager::DoFinalInitForServices`.
    UpstreamDoFinalInit,
    /// `MaybeEnableBraveFeaturesServicesAndComponentsForPerfTesting`.
    PerfTestingServices,
    /// `AdsServiceFactory::GetForProfile` (بناء Ads).
    AdsService,
    /// `RewardsServiceFactory::GetForProfile` (بناء Rewards).
    RewardsService,
    /// `BraveWalletServiceFactory::GetServiceForContext`
    /// (بناء Wallet).
    WalletService,
    /// `BraveGCMChannelStatus::GetForProfile` +
    /// `DCHECK(status)` + `UpdateGCMDriverStatus`
    /// (بلا GCM منصة).
    GcmChannelStatus,
    /// `ProfileMiscMetricsServiceFactory::GetServiceForContext`.
    ProfileMiscMetricsService,
    /// `RequestOTRServiceFactory::GetForBrowserContext`
    /// (بناء Request OTR).
    RequestOtrService,
    /// `URLDataSource::Add(ThemeSource)` (Android).
    ThemeSource,
    /// `MaybeMigrateAccountPasswordsToProfileStore` (Android).
    MigrateAccountPasswords,
}

/// ترتيب `DoFinalInitForServices`: التسجيل والترحيل
/// والأعلى دائمًا، ثم حارس
/// `!do_final_services_init_ ||
/// AreKeyedServicesDisabledForProfileByDefault` يوقف
/// بقية خدمات Brave، والباقي بشروط بنائه بترتيبها.
/// `gcm_channel_status_present` فعل ربط كسول يقابل
/// `BraveGCMChannelStatus::GetForProfile(profile)`
/// ولا يُستدعى إلا حيث يستدعيه الأصل (بعد الحارس
/// وبلا GCM منصة)، وعليه `DCHECK(status)`
/// (`brave_profile_manager.cc:268-271`) يقابله
/// `debug_assert!` فقط (بند 20)؛ استحالة غيابه أن
/// المصنع ينشئ الخدمة للملف، وغيابه في release
/// ينهار عند `status->UpdateGCMDriverStatus()` فعل
/// الربط نفسه لا عند هذا القرار.
#[allow(clippy::too_many_arguments)]
pub fn do_final_init_steps(
    do_final_services_init: bool,
    keyed_services_disabled_by_default: bool,
    ads_build_enabled: bool,
    rewards_build_enabled: bool,
    wallet_build_enabled: bool,
    use_gcm_from_platform: bool,
    gcm_channel_status_present: impl FnOnce() -> bool,
    request_otr_build_enabled: bool,
    is_android: bool,
) -> Vec<DoFinalInitStep> {
    use DoFinalInitStep::*;
    let mut steps = vec![
        RecordInitialP3aValues,
        MigrateHttpsUpgradeSettings,
        UpstreamDoFinalInit,
    ];
    if !do_final_services_init || keyed_services_disabled_by_default {
        return steps;
    }
    steps.push(PerfTestingServices);
    if ads_build_enabled {
        steps.push(AdsService);
    }
    if rewards_build_enabled {
        steps.push(RewardsService);
    }
    if wallet_build_enabled {
        steps.push(WalletService);
    }
    if !use_gcm_from_platform {
        let status_present = gcm_channel_status_present();
        // DCHECK(status) — debug فقط كما الأصل (بند 20).
        debug_assert!(status_present);
        steps.push(GcmChannelStatus);
    }
    steps.push(ProfileMiscMetricsService);
    if request_otr_build_enabled {
        steps.push(RequestOtrService);
    }
    if is_android {
        steps.push(ThemeSource);
        steps.push(MigrateAccountPasswords);
    }
    steps
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profile_count_excludes_ai_agent_only_when_present() {
        assert_eq!(get_number_of_profiles(3, true, || true), 2);
        assert_eq!(get_number_of_profiles(3, true, || false), 3);
        assert_eq!(
            get_number_of_profiles(3, false, || panic!("lookup must not run")),
            3
        );
        assert_eq!(
            get_number_of_profiles(0, true, || panic!("lookup must not run at zero")),
            0
        );
    }

    #[test]
    fn media_router_sync_branches() {
        // بند 20: القيمة `bool` غير اختيارية من حد الربط
        // (عقد التسجيل موثق على الدالة)؛ على Android
        // تُتجاهل لأن الكتلة غير موجودة في الأصل أصلًا.
        assert_eq!(
            media_router_sync_decision(true, true, true, false),
            MediaRouterSyncDecision::SkipOnAndroid
        );
        assert_eq!(
            media_router_sync_decision(true, false, true, false),
            MediaRouterSyncDecision::SkipOnAndroid
        );
        assert_eq!(
            media_router_sync_decision(false, true, true, false),
            MediaRouterSyncDecision::CopyEnableToOnRestart(true)
        );
        assert_eq!(
            media_router_sync_decision(false, false, true, false),
            MediaRouterSyncDecision::CopyOnRestartToEnable(false)
        );
        assert_eq!(
            K_ENABLE_MEDIA_ROUTER_ON_RESTART,
            "brave.enable_media_router_on_restart"
        );
    }

    #[test]
    fn allowed_profile_path_is_upstream_or_subfolder() {
        assert!(is_allowed_profile_path(true, false));
        assert!(is_allowed_profile_path(false, true));
        assert!(!is_allowed_profile_path(false, false));
    }

    #[test]
    fn legacy_tor_profile_is_rejected_only_with_tor_build() {
        assert_eq!(
            load_profile_by_path_decision(true, "Tor Profile"),
            LoadProfileDecision::RejectLegacyTorProfile
        );
        assert_eq!(
            load_profile_by_path_decision(false, "Tor Profile"),
            LoadProfileDecision::DelegateToUpstream
        );
        assert_eq!(
            load_profile_by_path_decision(true, "Default"),
            LoadProfileDecision::DelegateToUpstream
        );
        assert_eq!(K_TOR_PROFILE_DIR, "Tor Profile");
        assert_eq!(K_AI_CHAT_AGENT_PROFILE_DIR, "ai_chat_agent_profile");
    }

    #[test]
    fn ai_agent_profile_never_becomes_last_used() {
        assert!(!set_profile_as_last_used_delegates(true, true));
        assert!(set_profile_as_last_used_delegates(true, false));
        assert!(set_profile_as_last_used_delegates(false, true));
    }

    #[test]
    fn https_migration_branches_in_original_order() {
        use HttpsMigrationAction::*;
        use HttpsUpgradeControlType::*;
        // No map: immediate return.
        assert!(migrate_https_upgrade_settings_decision(
            false, true, true, true, false, true, Block
        )
        .is_empty());
        // Forward: https-only on.
        assert_eq!(
            migrate_https_upgrade_settings_decision(true, true, true, false, false, false, Allow),
            vec![
                SetUpgradeBlock,
                SetHttpsOnlyModeEnabled(false),
                SetHttpsUpgradeSettingsMigrated(false)
            ]
        );
        // Forward: https-only off still resets migrated flag.
        assert_eq!(
            migrate_https_upgrade_settings_decision(true, true, false, false, false, false, Allow),
            vec![SetHttpsUpgradeSettingsMigrated(false)]
        );
        // Transition: already migrated / no HFM service return.
        assert!(migrate_https_upgrade_settings_decision(
            true, false, false, true, true, true, Block
        )
        .is_empty());
        assert!(migrate_https_upgrade_settings_decision(
            true, false, false, true, false, false, Block
        )
        .is_empty());
        for (control, expected) in [
            (Allow, vec![UpdateHttpsFirstModeDisabled]),
            (Block, vec![UpdateHttpsFirstModeEnabledFull]),
            (BlockThirdParty, vec![UpdateHttpsFirstModeEnabledBalanced]),
            (Default, vec![]),
        ] {
            let mut want = expected;
            want.push(SetHttpsUpgradeSettingsMigrated(true));
            assert_eq!(
                migrate_https_upgrade_settings_decision(
                    true, false, false, true, false, true, control
                ),
                want
            );
        }
        // Backwards: only BLOCK migrates back.
        assert_eq!(
            migrate_https_upgrade_settings_decision(true, false, false, false, false, false, Block),
            vec![SetHttpsOnlyModeEnabled(true), SetUpgradeBlockThirdParty]
        );
        assert!(migrate_https_upgrade_settings_decision(
            true, false, false, false, false, false, Allow
        )
        .is_empty());
        assert_eq!(Allow as i32, 0);
        assert_eq!(Default as i32, 3);
    }

    #[test]
    fn record_initial_p3a_and_init_orders() {
        assert_eq!(
            record_initial_p3a_values_decision(true, false, true),
            RecordInitialP3aDecision {
                record_sponsored_images: false,
                record_shields_settings: false
            }
        );
        assert_eq!(
            record_initial_p3a_values_decision(true, true, false),
            RecordInitialP3aDecision {
                record_sponsored_images: true,
                record_shields_settings: false
            }
        );
        assert_eq!(
            record_initial_p3a_values_decision(false, false, true),
            RecordInitialP3aDecision {
                record_sponsored_images: false,
                record_shields_settings: true
            }
        );
        use InitProfileUserPrefsStep::*;
        assert_eq!(
            init_profile_user_prefs_steps(true, false),
            vec![
                CopyPluginSettingsForMigration,
                UpstreamInit,
                SetDefaultSearchVersion,
                SetDefaultThirdPartyCookieBlockValue,
                PerfTestingPrefs
            ]
        );
        assert_eq!(
            init_profile_user_prefs_steps(false, true)[1],
            MediaRouterSync
        );
        assert_eq!(
            *init_profile_user_prefs_steps(false, true).last().unwrap(),
            HistoryEmbeddingsStatus
        );
    }

    #[test]
    fn do_final_init_guard_and_order() {
        use DoFinalInitStep::*;
        assert_eq!(
            do_final_init_steps(
                false,
                false,
                true,
                true,
                true,
                false,
                || panic!("GCM status must not be fetched behind the guard"),
                true,
                true
            ),
            vec![
                RecordInitialP3aValues,
                MigrateHttpsUpgradeSettings,
                UpstreamDoFinalInit
            ]
        );
        assert_eq!(
            do_final_init_steps(
                true,
                true,
                true,
                true,
                true,
                false,
                || panic!("GCM status must not be fetched behind the guard"),
                true,
                true
            )
            .len(),
            3
        );
        assert_eq!(
            do_final_init_steps(true, false, true, true, true, false, || true, true, true),
            vec![
                RecordInitialP3aValues,
                MigrateHttpsUpgradeSettings,
                UpstreamDoFinalInit,
                PerfTestingServices,
                AdsService,
                RewardsService,
                WalletService,
                GcmChannelStatus,
                ProfileMiscMetricsService,
                RequestOtrService,
                ThemeSource,
                MigrateAccountPasswords
            ]
        );
        // Platform GCM and no optional builds: core steps only.
        assert_eq!(
            do_final_init_steps(
                true,
                false,
                false,
                false,
                false,
                true,
                || panic!("GCM status must not be fetched with platform GCM"),
                false,
                false
            ),
            vec![
                RecordInitialP3aValues,
                MigrateHttpsUpgradeSettings,
                UpstreamDoFinalInit,
                PerfTestingServices,
                ProfileMiscMetricsService
            ]
        );
    }

    // بند 20: `DCHECK(status)` يقابله `debug_assert!`
    // فقط — يوقف في debug ولا يوقف في release.
    #[cfg(debug_assertions)]
    #[test]
    #[should_panic]
    fn gcm_status_dcheck_fires_without_status_in_debug() {
        let _ = do_final_init_steps(
            true,
            false,
            false,
            false,
            false,
            false,
            || false,
            false,
            false,
        );
    }

    #[test]
    fn non_personal_prefs_are_all_false_in_order() {
        assert_eq!(
            NON_PERSONAL_PROFILE_PREFS,
            [
                ("kSigninAllowed", false),
                ("kEditBookmarksEnabled", false),
                ("kShowBookmarkBar", false),
            ]
        );
        const { assert!(!WITHOUT_INIT_DO_FINAL_SERVICES_INIT) };
    }
}
