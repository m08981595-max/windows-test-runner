// Copyright (c) 2020 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at http://mozilla.org/MPL/2.0/.

//! منطق قرارات `browser/ntp_background_images_service.{h,cc}`
//! النقي — ترجمة حرفية إلى Rust من brave-core 1.104.1، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (MPL 2.0)، وفق
//! SPEC-AR.md بنود 13–17. الفروع والترتيب والقيم كما في الأصل؛
//! حالات الاختبار من `ntp_background_images_service_unittest.cc`
//! بالقدر الذي يمس القرارات هنا (`BasicTest` و`InternalDataTest`
//! و`MaybeGetSponsoredSiteImageFilePath*` و
//! `OnlyUnregistersSponsoredImagesComponentWhenNoProfileRemainsOptedIn`
//! و`DoesNotRegisterComponentWhenLoadingFromOverridePath`).
//!
//! حدود Chromium/السيرفر (عيوب مطابقة صريحة، لا اختراع):
//! - الخدمة نفسها ككائن حيّ غير مترجمة: `ComponentUpdateService`
//!   ومكوّن الصور الموزّع من سيرفرات Brave، و
//!   `sponsored_content::SponsoredContentService` ومراقبوه،
//!   و`base::ThreadPool` و`WeakPtrFactory` و`ObserverList` —
//!   كلها خارج هذه الوحدة أو خارج اللقطة. المترجم هنا قراراتها
//!   النقية وخطط إشعاراتها بترتيب الأصل، لا تنفيذ الربط.
//! - `NTPSponsoredContentData` و`NTPSponsoredSitesData`
//!   وتحليلهما و`FilterCampaigns` غير مترجمة بعد؛ قرارات
//!   الخدمة التي تمسّها ممثلة بمدخلات محسومة (وجود/صلاحية)
//!   وخطوة استبعاد الديناميكي على شكل الحملات/الإبداعات فقط.
//! - `HandleComponentData` يقرأ ملفًا فعليًا هنا كما في الأصل
//!   وبايتات خام كما `ReadFileToString`؛
//!   `DUMP_WILL_BE_NOTREACHED` يقابله إيقاف فوري دائمًا ببند 19
//!   (قرار عبد الله 2026-12-17 20:37) لا إرجاع هادئ في
//!   release. الفرع مستحيل مع مكوّن سليم (المثبّت يضمن
//!   `photo.json` موجودًا غير فارغ) ومختبر بـ`should_panic`.
//! - مفاتيح الانهيار `SCOPED_CRASH_KEY_*("Issue50267", ...)`
//!   ونصوص `VLOG/DVLOG` ممثلة خطة/ثوابت بقيمها وترتيبها
//!   (أصلحتها المراجعة 2 جزئيًا، عيب-63)؛ تنفيذها الفعلي في
//!   نظام crash logging/logging في Chromium غير مترجم بعد.
//! - `GURL` و`base::FilePath` في
//!   `MaybeGetSponsoredSiteImageFilePath`: استخراج مسار URL
//!   وتطبيع الفواصل إعادة تنفيذ من العقد الظاهر بفاصل `/`؛
//!   تطبيع GURL الكامل وفاصل ويندوز غير مُتحققين حرفيًا.

use crate::ntp_browser::SPONSORED_SITE_IMAGE_HOST;
use crate::ntp_common::{PrefDefault, PrefRegistration, PrefWrite};
use crate::ntp_data::{append_ascii, NtpBackgroundImagesData};

/// `kNTPManifestFile` (namespace مجهولة في `.cc`).
pub const NTP_MANIFEST_FILE: &str = "photo.json";

// ثوابت الـprefs المهجورة الخاصة بالخدمة (namespace مجهولة)،
// بترتيب الأصل. Added 10/2025 كلها.
const NEW_TAB_PAGE_CACHED_SUPER_REFERRAL_COMPONENT_INFO: &str =
    "brave.new_tab_page.cached_super_referral_component_info";
const NEW_TAB_PAGE_CACHED_SUPER_REFERRAL_COMPONENT_DATA: &str =
    "brave.new_tab_page.cached_super_referral_component_data";
const NEW_TAB_PAGE_GET_INITIAL_SUPER_REFERRAL_COMPONENT_IN_PROGRESS: &str =
    "brave.new_tab_page.get_initial_sr_component_in_progress";
const NEW_TAB_PAGE_CACHED_SUPER_REFERRAL_CODE: &str = "brave.new_tab_page.cached_referral_code";

/// `RegisterLocalStatePrefsForMigration(PrefRegistrySimple*)`:
/// خطوات التسجيل بترتيب الأصل (Added 10/2025).
pub fn register_local_state_prefs_for_migration() -> [PrefRegistration; 4] {
    [
        PrefRegistration {
            name: NEW_TAB_PAGE_CACHED_SUPER_REFERRAL_COMPONENT_INFO,
            default: PrefDefault::Dictionary,
        },
        PrefRegistration {
            name: NEW_TAB_PAGE_CACHED_SUPER_REFERRAL_COMPONENT_DATA,
            default: PrefDefault::String(""),
        },
        PrefRegistration {
            name: NEW_TAB_PAGE_CACHED_SUPER_REFERRAL_CODE,
            default: PrefDefault::String(""),
        },
        PrefRegistration {
            name: NEW_TAB_PAGE_GET_INITIAL_SUPER_REFERRAL_COMPONENT_IN_PROGRESS,
            default: PrefDefault::Boolean(false),
        },
    ]
}

/// `MigrateObsoleteLocalStatePrefs(PrefService*)`: خطة المسح
/// بترتيب الأصل — لاحظ أن ترتيب المسح يختلف عن ترتيب التسجيل
/// في موضع `cached_referral_code` كما في الأصل بالحرف.
pub fn migrate_obsolete_local_state_prefs() -> [PrefWrite; 4] {
    [
        PrefWrite::ClearPref(NEW_TAB_PAGE_CACHED_SUPER_REFERRAL_COMPONENT_INFO),
        PrefWrite::ClearPref(NEW_TAB_PAGE_CACHED_SUPER_REFERRAL_COMPONENT_DATA),
        PrefWrite::ClearPref(NEW_TAB_PAGE_CACHED_SUPER_REFERRAL_CODE),
        PrefWrite::ClearPref(NEW_TAB_PAGE_GET_INITIAL_SUPER_REFERRAL_COMPONENT_IN_PROGRESS),
    ]
}

/// نصوص `VLOG/DVLOG` في الخدمة حرفيًا (تنفيذ logging حدّ
/// Chromium؛ النصوص والمواضع هنا بترتيب الأصل).
pub const DVLOG_INIT_OVERRIDE_PREFIX: &str =
    "NTP Sponsored Images test data will be loaded from local path at: ";
pub const VLOG_REGISTERING_BACKGROUND_IMAGES_COMPONENT: &str =
    "Registering NTP Background Images component";
pub const VLOG_BACKGROUND_IMAGES_COMPONENT_READY: &str = "NTP Background Images component is ready";

/// قيمة مفتاح انهيار كما في `SCOPED_CRASH_KEY_BOOL/STRING64`.
#[derive(Clone, Debug, PartialEq)]
pub enum CrashKeyValue {
    Bool(bool),
    String64(String),
}

/// مفتاح انهيار واحد: المجموعة والاسم والقيمة.
#[derive(Clone, Debug, PartialEq)]
pub struct CrashKeyEntry {
    pub group: &'static str,
    pub name: &'static str,
    pub value: CrashKeyValue,
}

/// خطة مفاتيح انهيار `Issue50267` في `HandleComponentData`
/// بترتيب الأصل وقيمه: success ثم empty_contents ثم
/// path_exists ثم filename ثم failure_reason="Invalid JSON".
/// تنفيذها في crash logging حدّ Chromium غير مترجم (عيب-63).
pub fn issue50267_crash_keys(
    success: bool,
    empty_contents: bool,
    path_exists: bool,
    filename: &str,
) -> [CrashKeyEntry; 5] {
    let entry = |name, value| CrashKeyEntry {
        group: "Issue50267",
        name,
        value,
    };
    [
        entry("success", CrashKeyValue::Bool(success)),
        entry("empty_contents", CrashKeyValue::Bool(empty_contents)),
        entry("path_exists", CrashKeyValue::Bool(path_exists)),
        entry("filename", CrashKeyValue::String64(filename.to_string())),
        entry(
            "failure_reason",
            CrashKeyValue::String64("Invalid JSON".to_string()),
        ),
    ]
}

/// `HandleComponentData(installed_dir, manifest_file)`: قراءة
/// فعلية بايتات خام كما `base::ReadFileToString` في الأصل
/// (محتوى غير UTF-8 غير فارغ يرجع كما هو ولا يوقف). الفشل أو
/// الفراغ `DUMP_WILL_BE_NOTREACHED` في الأصل: إيقاف فوري
/// دائمًا ببند 19 بعد خطة مفاتيح `Issue50267`، لا إرجاع هادئ.
pub fn handle_component_data(installed_dir: &str, manifest_file: &str) -> Vec<u8> {
    let file_path = append_ascii(installed_dir, manifest_file);
    let read = std::fs::read(&file_path);
    let success = read.is_ok();
    let contents = read.unwrap_or_default();
    if !success || contents.is_empty() {
        let _crash_keys = issue50267_crash_keys(
            success,
            contents.is_empty(),
            std::path::Path::new(&file_path).exists(),
            crate::ntp_data::base_name(&file_path),
        );
        panic!("DUMP_WILL_BE_NOTREACHED: Cannot read NTP component {manifest_file} manifest file");
    }
    contents
}

/// خطوة في خطة `Init()` بترتيب تنفيذ الأصل.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum InitStep {
    /// `sponsored_content_service_->AddObserverForOverridePath(this)`
    AddObserverForOverridePath,
    /// `sponsored_content_service_observation_.Observe(...)`
    ObserveSponsoredContentService,
    /// `sponsored_content_service_->LoadComponentFromOverridePath(path)`
    LoadComponentFromOverridePath,
    /// `RegisterBackgroundImagesComponent()`
    RegisterBackgroundImagesComponent,
}

/// قرار `Init()`: مسار override غير فارغ من مفتاح
/// `ntp-sponsored-images-component-path` يعني تحميلًا محليًا
/// بلا تسجيل المكوّن الحقيقي، والمراقبة تُتخطى إن كانت قائمة
/// أصلًا؛ وإلا تسجيل مكوّن صور الخلفية.
pub fn init_decision(
    override_sponsored_images_component_path: &str,
    is_observing: bool,
) -> Vec<InitStep> {
    if !override_sponsored_images_component_path.is_empty() {
        let mut steps = vec![InitStep::AddObserverForOverridePath];
        if !is_observing {
            steps.push(InitStep::ObserveSponsoredContentService);
        }
        steps.push(InitStep::LoadComponentFromOverridePath);
        steps
    } else {
        vec![InitStep::RegisterBackgroundImagesComponent]
    }
}

/// خطوة في خطة `RegisterSponsoredImagesComponent()`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RegisterSponsoredStep {
    /// `sponsored_content_service_->AddObserver(this)` — إعادة
    /// تشغيل المحتوى الحالي لبروفايل إضافي.
    AddObserverReplay,
    /// `sponsored_content_service_observation_.Observe(...)`
    Observe,
}

/// قرار `RegisterSponsoredImagesComponent()`.
pub fn register_sponsored_images_component_decision(is_observing: bool) -> RegisterSponsoredStep {
    if is_observing {
        RegisterSponsoredStep::AddObserverReplay
    } else {
        RegisterSponsoredStep::Observe
    }
}

/// إشعار مراقب بترتيب الأصل في مسارات إعادة الضبط/الإلغاء.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ObserverNotification {
    /// `OnSponsoredContentDidUpdate(base::DictValue())`
    SponsoredContentDidUpdateEmptyDict,
    /// `DeprecatedOnSponsoredContentDidUpdate(nullptr)`
    DeprecatedSponsoredContentDidUpdateNull,
    /// `OnSponsoredSitesDataDidUpdate()`
    SponsoredSitesDataDidUpdate,
    /// `OnBackgroundImagesDataDidUpdate(data)`
    BackgroundImagesDataDidUpdate,
    /// `OnSponsoredContentDidUpdate(dict)` بعد الفلترة.
    SponsoredContentDidUpdateDict,
    /// `DeprecatedOnSponsoredContentDidUpdate(sponsored_content_data_.get())`
    DeprecatedSponsoredContentDidUpdateData,
}

/// خطة `ResetSponsoredContentData()`: تصفير البيانات ثم
/// الإشعاران بترتيب الأصل.
pub fn reset_sponsored_content_data_notifications() -> [ObserverNotification; 2] {
    [
        ObserverNotification::SponsoredContentDidUpdateEmptyDict,
        ObserverNotification::DeprecatedSponsoredContentDidUpdateNull,
    ]
}

/// خطة `UnregisterSponsoredImagesComponent()` بترتيب الأصل:
/// إيقاف المراقبة، إبطال الردود المعلّقة، تصفير مجلد التثبيت،
/// إعادة ضبط بيانات المحتوى المموّل (بإشعاريها)، تصفير بيانات
/// المواقع وإشعارها.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum UnregisterStep {
    ResetObservation,
    InvalidateNewTabTakeoverWeakPtrs,
    InvalidateSponsoredSitesWeakPtrs,
    ResetSponsoredContentInstalledDir,
    ResetSponsoredContentData,
    ResetSponsoredSitesData,
    NotifySponsoredSitesDataDidUpdate,
}

pub fn unregister_sponsored_images_component_steps() -> [UnregisterStep; 7] {
    [
        UnregisterStep::ResetObservation,
        UnregisterStep::InvalidateNewTabTakeoverWeakPtrs,
        UnregisterStep::InvalidateSponsoredSitesWeakPtrs,
        UnregisterStep::ResetSponsoredContentInstalledDir,
        UnregisterStep::ResetSponsoredContentData,
        UnregisterStep::ResetSponsoredSitesData,
        UnregisterStep::NotifySponsoredSitesDataDidUpdate,
    ]
}

/// خطة `OnSponsoredContentComponentDidUnregister()` بترتيب
/// الأصل (تختلف عن الإلغاء اليدوي: لا إيقاف مراقبة، وتصفير
/// المجلد قبل إعادة الضبط).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ComponentDidUnregisterStep {
    InvalidateNewTabTakeoverWeakPtrs,
    InvalidateSponsoredSitesWeakPtrs,
    ResetSponsoredContentInstalledDir,
    ResetSponsoredContentData,
    ResetSponsoredSitesData,
    NotifySponsoredSitesDataDidUpdate,
}

pub fn on_sponsored_content_component_did_unregister_steps() -> [ComponentDidUnregisterStep; 6] {
    [
        ComponentDidUnregisterStep::InvalidateNewTabTakeoverWeakPtrs,
        ComponentDidUnregisterStep::InvalidateSponsoredSitesWeakPtrs,
        ComponentDidUnregisterStep::ResetSponsoredContentInstalledDir,
        ComponentDidUnregisterStep::ResetSponsoredContentData,
        ComponentDidUnregisterStep::ResetSponsoredSitesData,
        ComponentDidUnregisterStep::NotifySponsoredSitesDataDidUpdate,
    ]
}

/// عدّاد البروفايلات المختارة للمحتوى المموّل:
/// `sponsored_images_opted_in_profile_count_` وقرارا
/// `Add/RemoveSponsoredImagesOptedInProfile`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SponsoredImagesOptedInProfiles {
    count: usize,
}

impl SponsoredImagesOptedInProfiles {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn count(&self) -> usize {
        self.count
    }

    /// `AddSponsoredImagesOptedInProfile()`: زيادة ثم تسجيل
    /// دائمًا (إعادة التشغيل للبروفايل الإضافي).
    pub fn add(&mut self, is_observing: bool) -> RegisterSponsoredStep {
        self.count += 1;
        register_sponsored_images_component_decision(is_observing)
    }

    /// `RemoveSponsoredImagesOptedInProfile()`:
    /// `CHECK_GT(count, 0)` ثم إنقاص؛ الإلغاء عند الصفر فقط.
    /// يرجع هل يجب تنفيذ `UnregisterSponsoredImagesComponent()`.
    pub fn remove(&mut self) -> bool {
        assert!(
            self.count > 0,
            "CHECK_GT(sponsored_images_opted_in_profile_count_, 0U)"
        );
        self.count -= 1;
        self.count == 0
    }
}

/// قرار `GetBackgroundImagesData()`: البيانات إن وُجدت وكانت
/// صالحة، وإلا `nullptr`.
pub fn get_background_images_data(
    data: Option<&NtpBackgroundImagesData>,
) -> Option<&NtpBackgroundImagesData> {
    match data {
        Some(data) if data.is_valid() => Some(data),
        _ => None,
    }
}

/// قرار `GetNewTabTakeover(supports_dynamic)`: اختيار النسخة
/// بحسب دعم الديناميكي ثم بوابة الوجود/الصلاحية. المدخلات
/// صلاحية كل نسخة (`None` = غير موجودة) لأن
/// `NTPSponsoredContentData` غير مترجمة بعد.
pub fn get_new_tab_takeover_is_available(
    supports_dynamic_new_tab_takeover: bool,
    sponsored_content_data_valid: Option<bool>,
    sponsored_content_data_excluding_dynamic_valid: Option<bool>,
) -> bool {
    let selected = if supports_dynamic_new_tab_takeover {
        sponsored_content_data_valid
    } else {
        sponsored_content_data_excluding_dynamic_valid
    };
    matches!(selected, Some(true))
}

/// قرار `GetSponsoredSitesData()`: بوابة الوجود/الصلاحية.
pub fn get_sponsored_sites_data_is_available(sites_data_valid: Option<bool>) -> bool {
    matches!(sites_data_valid, Some(true))
}

/// نوع خلفية إبداع بالقدر الذي يمس استبعاد الديناميكي في
/// `FilterNewTabTakeoverCampaignsCallback`
/// (`WallpaperType` في `ntp_sponsored_content_data.h`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum WallpaperType {
    StaticNewTabTakeover,
    DynamicNewTabTakeover,
}

/// خطوة الاستبعاد في `FilterNewTabTakeoverCampaignsCallback`:
/// حذف الإبداعات الديناميكية من كل حملة ثم حذف الحملات
/// الفارغة، بترتيب الأصل. الحملات هنا قوائم أنواع إبداعاتها
/// فقط (بقية `NTPSponsoredContentData` غير مترجمة).
pub fn exclude_dynamic_creatives(campaigns: Vec<Vec<WallpaperType>>) -> Vec<Vec<WallpaperType>> {
    let mut campaigns = campaigns;
    for campaign in &mut campaigns {
        campaign.retain(|creative| *creative != WallpaperType::DynamicNewTabTakeover);
    }
    campaigns.retain(|campaign| !campaign.is_empty());
    campaigns
}

/// إشعارا `FilterNewTabTakeoverCampaignsCallback` بترتيب الأصل.
pub fn filter_campaigns_callback_notifications() -> [ObserverNotification; 2] {
    [
        ObserverNotification::SponsoredContentDidUpdateDict,
        ObserverNotification::DeprecatedSponsoredContentDidUpdateData,
    ]
}

/// قرار `OnSponsoredNewTabTakeoverContentDidUpdate` عند غياب
/// القاموس: إبطال الرد المعلّق ثم إعادة الضبط؛ وعند وجوده
/// فلترة في الخلفية (غير مترجمة).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SponsoredContentUpdateDecision {
    InvalidateAndReset,
    FilterCampaignsInBackground,
}

pub fn on_sponsored_new_tab_takeover_content_did_update_decision(
    has_dict: bool,
) -> SponsoredContentUpdateDecision {
    if has_dict {
        SponsoredContentUpdateDecision::FilterCampaignsInBackground
    } else {
        SponsoredContentUpdateDecision::InvalidateAndReset
    }
}

/// قرار `OnSponsoredSiteContentDidUpdate` عند غياب القاموس:
/// إبطال الرد المعلّق وتصفير بيانات المواقع وإشعارها؛ وعند
/// وجوده تحليل في الخلفية (غير مترجم) ببادئة URL أدناه.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SponsoredSiteUpdateDecision {
    InvalidateResetAndNotify,
    ParseInBackground,
}

pub fn on_sponsored_site_content_did_update_decision(
    has_dict: bool,
) -> SponsoredSiteUpdateDecision {
    if has_dict {
        SponsoredSiteUpdateDecision::ParseInBackground
    } else {
        SponsoredSiteUpdateDecision::InvalidateResetAndNotify
    }
}

/// `NTPBackgroundImagesService::Observer` بطرقها الأربع
/// بترتيب الأصل وافتراضياتها الفارغة. نوعا
/// `NTPSponsoredContentData` غير مترجمين بعد فالمهمل يأخذ
/// حضور البيانات قاموسًا مؤقتًا (عيب-64 جزئي).
pub trait NtpBackgroundImagesServiceObserver {
    fn on_background_images_data_did_update(&mut self, _data: Option<&NtpBackgroundImagesData>) {}
    fn deprecated_on_sponsored_content_did_update(
        &mut self,
        _data: Option<&crate::ntp_data::OrderedDict>,
    ) {
    }
    fn on_sponsored_content_did_update(&mut self, _data: &crate::ntp_data::OrderedDict) {}
    fn on_sponsored_sites_data_did_update(&mut self) {}
}

/// خطوة في خطة `StartTearDown()` بترتيب الأصل.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum StartTearDownStep {
    NullComponentUpdateService,
    ResetSponsoredContentObservation,
}

pub fn start_tear_down_steps() -> [StartTearDownStep; 2] {
    [
        StartTearDownStep::NullComponentUpdateService,
        StartTearDownStep::ResetSponsoredContentObservation,
    ]
}

/// تفويضا فحص تحديث المكوّن المموّل إلى
/// `SponsoredContentService` كما في الأصل.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SponsoredComponentUpdateStep {
    MaybeCheckForComponentUpdate,
    ForceComponentUpdate,
}

pub fn maybe_check_for_sponsored_component_update_step() -> SponsoredComponentUpdateStep {
    SponsoredComponentUpdateStep::MaybeCheckForComponentUpdate
}

pub fn force_sponsored_component_update_step() -> SponsoredComponentUpdateStep {
    SponsoredComponentUpdateStep::ForceComponentUpdate
}

/// `GetSponsoredImagesComponentId()`: تمرير قيمة
/// `SponsoredContentService::GetComponentId()` كما هي.
pub fn get_sponsored_images_component_id(
    sponsored_content_service_component_id: Option<&str>,
) -> Option<&str> {
    sponsored_content_service_component_id
}

/// خطوة في خطة `OnComponentReady(installed_dir)` بترتيب
/// الأصل: حفظ المجلد، VLOG(6)، ثم مهمة خلفية
/// `HandleComponentData(installed_dir, kNTPManifestFile)`
/// وردّها `OnGetComponentJsonData` (ThreadPool حدّ غير مترجم).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum OnComponentReadyStep {
    SetBackgroundImagesInstalledDir,
    VlogComponentReady,
    PostHandleComponentData,
    ReplyOnGetComponentJsonData,
}

pub fn on_component_ready_steps() -> [OnComponentReadyStep; 4] {
    [
        OnComponentReadyStep::SetBackgroundImagesInstalledDir,
        OnComponentReadyStep::VlogComponentReady,
        OnComponentReadyStep::PostHandleComponentData,
        OnComponentReadyStep::ReplyOnGetComponentJsonData,
    ]
}

/// قرار `OnGetComponentJsonData(json_string)`: بناء البيانات
/// من مجلد التثبيت ثم إشعار كل مراقب
/// `OnBackgroundImagesDataDidUpdate` (التنفيذ على المراقبين
/// الفعليين حدّ الخدمة الحية).
pub fn on_get_component_json_data(
    json_string: &str,
    background_images_installed_dir: &str,
) -> (NtpBackgroundImagesData, ObserverNotification) {
    (
        NtpBackgroundImagesData::from_json(json_string, background_images_installed_dir),
        ObserverNotification::BackgroundImagesDataDidUpdate,
    )
}

/// بادئة URL صور المواقع المموّلة في
/// `OnSponsoredSiteContentDidUpdate`:
/// `absl::StrFormat("%s%s%s/", kChromeUIScheme,
/// url::kStandardSchemeSeparator, kSponsoredSiteImageHost)` —
/// فاصل المخطط القياسي `"://"` (ثابت Chromium؛ قيمته ظاهرة من
/// كل استعمالاته في اللقطة، والملف نفسه خارجها).
pub fn sponsored_site_image_url_prefix() -> String {
    format!(
        "{}://{}/",
        crate::ntp_data::CHROME_UI_SCHEME,
        SPONSORED_SITE_IMAGE_HOST
    )
}

/// `MaybeGetSponsoredSiteImageFilePath(request_path)` بفروع
/// الأصل وترتيبها: بلا مجلد تثبيت أو بلا بيانات مواقع صالحة
/// `nullopt`؛ مسار يرجع للأب أو مطلق مرفوض؛ الصورة يجب أن
/// تكون مرجعية من موقع مموّل نشط بمقارنة المسار النسبي الكامل.
/// `site_relative_image_url_specs` هي
/// `site.relative_image_url_spec` لكل موقع.
pub fn maybe_get_sponsored_site_image_file_path(
    sponsored_content_installed_dir: Option<&str>,
    sites_data_valid: bool,
    site_relative_image_url_specs: &[&str],
    request_path: &str,
) -> Option<String> {
    let installed_dir = sponsored_content_installed_dir?;
    if !sites_data_valid {
        return None;
    }
    // `request_path` is derived from a URL path, which always uses "/" as a
    // separator; normalize it to the platform separator so it can be compared
    // against and appended to `base::FilePath`s built from installed_dir.
    let normalized_request_path = normalize_path_separators(request_path);
    // Reject any path that could escape the component directory.
    if references_parent(&normalized_request_path) || is_absolute(&normalized_request_path) {
        return None;
    }
    // Only serve images that are actually referenced by a currently active
    // sponsored site; reject requests for any other file that happens to sit
    // in the component's installed directory (e.g. the manifest files). Compare
    // full relative paths, not just filenames, since a site's image may live in
    // a subdirectory of the component (e.g. a per-campaign folder).
    let is_known_site_image = site_relative_image_url_specs.iter().any(|spec| {
        let path = gurl_path(spec);
        // الأصل (ntp_background_images_service.cc:284-290):
        // `path.size() <= 1` يرجع false ثم `path.substr(1)`،
        // ومسار GURL يبدأ بـ`/` أو فارغ. `strip_prefix('/')`
        // يقابل ذلك بلا فهرسة تنهار بحد حرف على spec بلا
        // مخطط يبدأ بحرف متعدد البايتات؛ غياب `/` رفض
        // (false) كما يرجع الأصل nullopt في النهاية (بند 20).
        let Some(rest) = path.strip_prefix('/') else {
            return false;
        };
        if rest.is_empty() {
            return false;
        }
        normalize_path_separators(rest) == normalized_request_path
    });
    if !is_known_site_image {
        return None;
    }
    Some(append_ascii(installed_dir, &normalized_request_path))
}

/// `base::FilePath::NormalizePathSeparators` بالقدر الظاهر:
/// توحيد الفواصل إلى `/` (فاصل ويندوز حدّ موثق في رأس الملف).
fn normalize_path_separators(path: &str) -> String {
    path.replace('\\', "/")
}

/// `base::FilePath::ReferencesParent`: مكوّن `..` في المسار.
fn references_parent(path: &str) -> bool {
    path.split('/').any(|component| component == "..")
}

/// `base::FilePath::IsAbsolute` بالقدر الظاهر (جذر `/`).
fn is_absolute(path: &str) -> bool {
    path.starts_with('/')
}

/// `GURL(spec).path()` بالقدر الظاهر: ما بعد
/// `scheme://authority` حتى `?` أو `#`؛ بلا مخطط GURL غير
/// صالح ومساره فارغ في الأصل، فيرجع فارغًا هنا (شق الجرد
/// الثاني: spec مثل `/tiles/x.webp` بلا مخطط يُرفض كما
/// الأصل لا يُقبل).
fn gurl_path(spec: &str) -> &str {
    let after_authority = match spec.find("://") {
        Some(pos) => {
            let rest = &spec[pos + 3..];
            match rest.find('/') {
                Some(slash) => &rest[slash..],
                None => "",
            }
        }
        None => "",
    };
    let end = after_authority
        .find(['?', '#'])
        .unwrap_or(after_authority.len());
    &after_authority[..end]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migration_registrations_and_clears_match_original() {
        assert_eq!(
            register_local_state_prefs_for_migration(),
            [
                PrefRegistration {
                    name: "brave.new_tab_page.cached_super_referral_component_info",
                    default: PrefDefault::Dictionary,
                },
                PrefRegistration {
                    name: "brave.new_tab_page.cached_super_referral_component_data",
                    default: PrefDefault::String(""),
                },
                PrefRegistration {
                    name: "brave.new_tab_page.cached_referral_code",
                    default: PrefDefault::String(""),
                },
                PrefRegistration {
                    name: "brave.new_tab_page.get_initial_sr_component_in_progress",
                    default: PrefDefault::Boolean(false),
                },
            ]
        );
        assert_eq!(
            migrate_obsolete_local_state_prefs(),
            [
                PrefWrite::ClearPref("brave.new_tab_page.cached_super_referral_component_info"),
                PrefWrite::ClearPref("brave.new_tab_page.cached_super_referral_component_data"),
                PrefWrite::ClearPref("brave.new_tab_page.cached_referral_code"),
                PrefWrite::ClearPref("brave.new_tab_page.get_initial_sr_component_in_progress"),
            ]
        );
        assert_eq!(NTP_MANIFEST_FILE, "photo.json");
    }

    #[test]
    fn init_without_override_registers_background_images_component() {
        // BasicTest: مكوّن صور الخلفية يُسجَّل، والمموّل لا يبدأ.
        assert_eq!(
            init_decision("", false),
            [InitStep::RegisterBackgroundImagesComponent]
        );
        assert_eq!(
            init_decision("", true),
            [InitStep::RegisterBackgroundImagesComponent]
        );
    }

    #[test]
    fn init_with_override_loads_local_path_without_registering() {
        // DoesNotRegisterComponentWhenLoadingFromOverridePath.
        assert_eq!(
            init_decision("/override/dir", false),
            [
                InitStep::AddObserverForOverridePath,
                InitStep::ObserveSponsoredContentService,
                InitStep::LoadComponentFromOverridePath,
            ]
        );
        // Init ثانية أثناء المراقبة: لا إعادة مراقبة.
        assert_eq!(
            init_decision("/override/dir", true),
            [
                InitStep::AddObserverForOverridePath,
                InitStep::LoadComponentFromOverridePath,
            ]
        );
    }

    #[test]
    fn register_sponsored_replays_when_already_observing() {
        assert_eq!(
            register_sponsored_images_component_decision(true),
            RegisterSponsoredStep::AddObserverReplay
        );
        assert_eq!(
            register_sponsored_images_component_decision(false),
            RegisterSponsoredStep::Observe
        );
    }

    #[test]
    fn only_unregisters_when_no_profile_remains_opted_in() {
        // حالة الاختبار الأصلي بنفس الاسم: بروفايلان، إلغاء
        // واحد فقط عند خروج الأخير.
        let mut profiles = SponsoredImagesOptedInProfiles::new();
        assert_eq!(profiles.add(false), RegisterSponsoredStep::Observe);
        assert_eq!(profiles.add(true), RegisterSponsoredStep::AddObserverReplay);
        assert_eq!(profiles.count(), 2);
        assert!(!profiles.remove());
        assert!(profiles.remove());
        assert_eq!(profiles.count(), 0);
    }

    #[test]
    #[should_panic(expected = "CHECK_GT")]
    fn remove_without_opted_in_profile_check_panics() {
        let mut profiles = SponsoredImagesOptedInProfiles::new();
        let _ = profiles.remove();
    }

    #[test]
    fn validity_gates_match_original() {
        // InternalDataTest: بيانات فارغة/غير صالحة ترجع nullptr.
        let empty = NtpBackgroundImagesData::from_json("{}", "/dir");
        assert_eq!(get_background_images_data(Some(&empty)), None);
        assert_eq!(get_background_images_data(None), None);
        let valid = NtpBackgroundImagesData::from_json(
            r#"{"schemaVersion":1,"images":[{"source":"a.webp","author":"Brave Software","link":"https://brave.com/"}]}"#,
            "/dir",
        );
        assert_eq!(get_background_images_data(Some(&valid)), Some(&valid));

        assert!(get_new_tab_takeover_is_available(
            true,
            Some(true),
            Some(false)
        ));
        assert!(!get_new_tab_takeover_is_available(
            false,
            Some(true),
            Some(false)
        ));
        assert!(get_new_tab_takeover_is_available(false, None, Some(true)));
        assert!(!get_new_tab_takeover_is_available(true, None, Some(true)));
        assert!(!get_new_tab_takeover_is_available(
            true,
            Some(false),
            Some(true)
        ));

        assert!(get_sponsored_sites_data_is_available(Some(true)));
        assert!(!get_sponsored_sites_data_is_available(Some(false)));
        assert!(!get_sponsored_sites_data_is_available(None));
    }

    #[test]
    fn exclude_dynamic_creatives_prunes_empty_campaigns() {
        use WallpaperType::{DynamicNewTabTakeover as Dynamic, StaticNewTabTakeover as Static};
        assert_eq!(
            exclude_dynamic_creatives(vec![
                vec![Static, Dynamic],
                vec![Dynamic],
                vec![Static],
                vec![],
            ]),
            [vec![Static], vec![Static]]
        );
        assert_eq!(
            filter_campaigns_callback_notifications(),
            [
                ObserverNotification::SponsoredContentDidUpdateDict,
                ObserverNotification::DeprecatedSponsoredContentDidUpdateData,
            ]
        );
    }

    #[test]
    fn reset_and_unregister_plans_match_original_order() {
        assert_eq!(
            reset_sponsored_content_data_notifications(),
            [
                ObserverNotification::SponsoredContentDidUpdateEmptyDict,
                ObserverNotification::DeprecatedSponsoredContentDidUpdateNull,
            ]
        );
        assert_eq!(
            unregister_sponsored_images_component_steps(),
            [
                UnregisterStep::ResetObservation,
                UnregisterStep::InvalidateNewTabTakeoverWeakPtrs,
                UnregisterStep::InvalidateSponsoredSitesWeakPtrs,
                UnregisterStep::ResetSponsoredContentInstalledDir,
                UnregisterStep::ResetSponsoredContentData,
                UnregisterStep::ResetSponsoredSitesData,
                UnregisterStep::NotifySponsoredSitesDataDidUpdate,
            ]
        );
        assert_eq!(
            on_sponsored_content_component_did_unregister_steps().len(),
            6
        );
        assert_eq!(
            on_sponsored_new_tab_takeover_content_did_update_decision(false),
            SponsoredContentUpdateDecision::InvalidateAndReset
        );
        assert_eq!(
            on_sponsored_new_tab_takeover_content_did_update_decision(true),
            SponsoredContentUpdateDecision::FilterCampaignsInBackground
        );
        assert_eq!(
            on_sponsored_site_content_did_update_decision(false),
            SponsoredSiteUpdateDecision::InvalidateResetAndNotify
        );
        assert_eq!(
            on_sponsored_site_content_did_update_decision(true),
            SponsoredSiteUpdateDecision::ParseInBackground
        );
        assert_eq!(
            sponsored_site_image_url_prefix(),
            "chrome://sponsored-site-image/"
        );
    }

    // حالات MaybeGetSponsoredSiteImageFilePath* في الأصل:
    // صورة معروفة tiles/image.webp تحت مجلد التثبيت.
    const SITE_SPECS: [&str; 1] = ["chrome://sponsored-site-image/tiles/image.webp"];

    #[test]
    fn sponsored_site_image_path_for_known_site_image() {
        assert_eq!(
            maybe_get_sponsored_site_image_file_path(
                Some("/installed"),
                true,
                &SITE_SPECS,
                "tiles/image.webp"
            ),
            Some("/installed/tiles/image.webp".to_string())
        );
    }

    // بند 20: spec بلا مخطط يبدأ بحرف متعدد البايتات
    // ("éx"، طوله 3 بايتات) كان يجعل `path[1..]` تنهار
    // بحد حرف؛ الأصل GURL path يبدأ بـ`/` أو فارغ ويرجع
    // false/nullopt (ntp_background_images_service.cc:
    // 284-290). هنا None بلا إنهاء.
    #[test]
    fn sponsored_site_image_path_multibyte_spec_without_scheme_returns_none() {
        assert_eq!(
            maybe_get_sponsored_site_image_file_path(Some("/installed"), true, &["éx"], "x"),
            None
        );
    }

    // شق الجرد الثاني: spec بلا مخطط يبدأ بـ`/` — GURL
    // الأصلي غير صالح ومساره فارغ فيُرفض، لا يُقبل بمطابقة
    // الطلب.
    #[test]
    fn sponsored_site_image_path_schemeless_absolute_spec_returns_none() {
        assert_eq!(
            maybe_get_sponsored_site_image_file_path(
                Some("/installed"),
                true,
                &["/tiles/image.webp"],
                "tiles/image.webp"
            ),
            None
        );
    }

    #[test]
    fn sponsored_site_image_path_rejects_unknown_image() {
        assert_eq!(
            maybe_get_sponsored_site_image_file_path(
                Some("/installed"),
                true,
                &SITE_SPECS,
                "tiles/unknown.webp"
            ),
            None
        );
    }

    #[test]
    fn sponsored_site_image_path_rejects_path_traversal() {
        assert_eq!(
            maybe_get_sponsored_site_image_file_path(
                Some("/installed"),
                true,
                &SITE_SPECS,
                "../tiles/image.webp"
            ),
            None
        );
        assert_eq!(
            maybe_get_sponsored_site_image_file_path(
                Some("/installed"),
                true,
                &SITE_SPECS,
                "/tiles/image.webp"
            ),
            None
        );
    }

    #[test]
    fn sponsored_site_image_path_nullopt_without_sites_data() {
        assert_eq!(
            maybe_get_sponsored_site_image_file_path(
                Some("/installed"),
                false,
                &SITE_SPECS,
                "tiles/image.webp"
            ),
            None
        );
        assert_eq!(
            maybe_get_sponsored_site_image_file_path(None, true, &SITE_SPECS, "tiles/image.webp"),
            None
        );
    }

    #[test]
    fn handle_component_data_reads_manifest_file() {
        let dir =
            std::env::temp_dir().join(format!("onyx-ntp-service-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(NTP_MANIFEST_FILE), "{\"schemaVersion\":1}").unwrap();
        let contents = handle_component_data(dir.to_str().unwrap(), NTP_MANIFEST_FILE);
        assert_eq!(contents, b"{\"schemaVersion\":1}");
        // محتوى غير UTF-8 غير فارغ: الأصل يرجعه بايتات كما هو.
        std::fs::write(dir.join(NTP_MANIFEST_FILE), [0xFF, 0xFE]).unwrap();
        assert_eq!(
            handle_component_data(dir.to_str().unwrap(), NTP_MANIFEST_FILE),
            [0xFF, 0xFE]
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    #[should_panic(expected = "DUMP_WILL_BE_NOTREACHED")]
    fn handle_component_data_missing_file_stops_immediately() {
        // بند 19: لا إرجاع هادئ لمحتوى فارغ في release.
        let _ = handle_component_data("/nonexistent-onyx-dir", NTP_MANIFEST_FILE);
    }

    #[test]
    #[should_panic(expected = "DUMP_WILL_BE_NOTREACHED")]
    fn handle_component_data_empty_file_stops_immediately() {
        let dir = std::env::temp_dir().join(format!(
            "onyx-ntp-service-empty-test-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(NTP_MANIFEST_FILE), "").unwrap();
        let _ = handle_component_data(dir.to_str().unwrap(), NTP_MANIFEST_FILE);
    }

    #[test]
    fn issue50267_crash_keys_match_original_order_and_values() {
        let keys = issue50267_crash_keys(false, true, false, "photo.json");
        assert_eq!(
            keys.iter().map(|k| k.name).collect::<Vec<_>>(),
            [
                "success",
                "empty_contents",
                "path_exists",
                "filename",
                "failure_reason"
            ]
        );
        assert!(keys.iter().all(|k| k.group == "Issue50267"));
        assert_eq!(keys[0].value, CrashKeyValue::Bool(false));
        assert_eq!(keys[1].value, CrashKeyValue::Bool(true));
        assert_eq!(
            keys[3].value,
            CrashKeyValue::String64("photo.json".to_string())
        );
        assert_eq!(
            keys[4].value,
            CrashKeyValue::String64("Invalid JSON".to_string())
        );
        assert_eq!(
            VLOG_REGISTERING_BACKGROUND_IMAGES_COMPONENT,
            "Registering NTP Background Images component"
        );
        assert_eq!(
            VLOG_BACKGROUND_IMAGES_COMPONENT_READY,
            "NTP Background Images component is ready"
        );
        assert_eq!(
            DVLOG_INIT_OVERRIDE_PREFIX,
            "NTP Sponsored Images test data will be loaded from local path at: "
        );
    }

    #[test]
    fn service_delegation_plans_match_original() {
        assert_eq!(
            start_tear_down_steps(),
            [
                StartTearDownStep::NullComponentUpdateService,
                StartTearDownStep::ResetSponsoredContentObservation,
            ]
        );
        assert_eq!(
            maybe_check_for_sponsored_component_update_step(),
            SponsoredComponentUpdateStep::MaybeCheckForComponentUpdate
        );
        assert_eq!(
            force_sponsored_component_update_step(),
            SponsoredComponentUpdateStep::ForceComponentUpdate
        );
        assert_eq!(get_sponsored_images_component_id(Some("id")), Some("id"));
        assert_eq!(get_sponsored_images_component_id(None), None);
        assert_eq!(on_component_ready_steps().len(), 4);
        let (data, notification) = on_get_component_json_data("{}", "/dir");
        assert!(!data.is_valid());
        assert_eq!(
            notification,
            ObserverNotification::BackgroundImagesDataDidUpdate
        );
    }
}
