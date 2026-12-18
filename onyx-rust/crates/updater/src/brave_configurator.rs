// Copyright (c) 2019 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! مهيّئ محدّث المكونات — ترجمة حرفية إلى Rust من brave-core
//! (MPL 2.0)، commit `94b90e57081f23ad4fed2e803cd5f06a5708a85b`
//! (1.104.1)، الملفات:
//! - `browser/component_updater/brave_component_updater_configurator.h`
//!   + `browser/component_updater/brave_component_updater_configurator.cc`
//!
//! تعليق الأصل: يسمح لمحدّث المكونات بالاتصال غير المشفر بخلفية
//! التحديث؛ أمن فحوص التحديث يفرضه بروتوكول توقيع رسائل مخصص
//! ولا يعتمد على HTTPS.
//!
//! لا اختبار أصلي لهذه الوحدة في اللقطة؛ اختبارات أسفل الملف من
//! عندنا على سلوك الأصل كما هو.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `update_client::Configurator` و
//!   `component_updater::ConfiguratorImpl` (Chromium): حدود ربط
//!   بأسماء دوال الأصل وترتيبها في الهيدر. أغلب الدوال تفويض
//!   مباشر لـ`configurator_impl_` كما في الأصل؛ روابط التحديث
//!   والـping نفسها تأتي من المنبع (فيه اختيار dev/prod) ولا
//!   تُخترع هنا. (UPD-15)
//! - المصانع (`NetworkFetcherFactory` و`CrxDownloaderFactory` و
//!   `UnzipperFactory` و`PatcherFactory`) و`CrxCache` و
//!   `PersistedData` و`SharedURLLoaderFactory` و
//!   `UpdaterStateProvider` (Chromium): أنواع حدّ ربط معتمة؛
//!   الإنشاء الكسول عند أول طلب والحفظ بعده كما في الأصل،
//!   والإنشاء الفعلي محقون. تعليق الأصل عند مصنع الشبكة: لا
//!   تُرسل كوكيز أبدًا لتنزيلات تحديث المكونات — predicate
//!   الكوكيز `false` دائمًا عند حد الربط.
//! - `DCHECK_CURRENTLY_ON(content::BrowserThread::UI)` في مصنعي
//!   فك الضغط والترقيع: فحص خيط Chromium لا مقابل له هنا؛
//!   الإنشاء الكسول نفسه محفوظ. (UPD-15)
//! - `base::TimeDelta` ممثلة بثوانٍ `i64` بالقدر المستعمل هنا
//!   (`base::Seconds(interval)` وتفويض التأخيرات)؛ دقة ما دون
//!   الثانية عند حد الربط.
//! - `base::CommandLine` يصل كقيمة مدخلة؛ واسم switch
//!   `kComponentUpdateIntervalInSec` النصي موجود في اللقطة
//!   (`components/constants/brave_switches.h`) فهو ثابت حرفي
//!   أسفل (تصحيح المراجعة R4 لـUPD-15). و`base::StringToInt`
//!   ممثل بتحليل Rust الصارم لعدد صحيح، وتفاصيل قبوله
//!   (مسافات/إشارة) ليست في اللقطة. (UPD-15)
//! - تجاوزا Brave في
//!   `chromium_src/components/component_updater/configurator_impl.cc`
//!   (قرأتهما المراجعة R4): `EnabledBackgroundDownloader` و
//!   `EnabledCupSigning` يرجعان `false` دائمًا، و
//!   `ProtocolHandlerFactoryJSON` معرّف بـ`#define` على
//!   `PrivacyPreservingProtocolHandlerFactory`، فمصنع البروتوكول
//!   الذي يرجعه المهيّئ هو الحافظ للخصوصية لا مصنع المنبع
//!   الخام؛ طُبّق الثلاثة أسفل بدل تفويضها لحد الربط.
//! - `base::PathService::Get(chrome::DIR_USER_DATA)` يصل كمدخل؛
//!   مسار الكاش `component_crx_cache` تحت مجلد بيانات المستخدم
//!   كما في الأصل.
//! - سيرفر تحديث المكونات ليس في السورس ويحتاج مقابلًا عندنا؛
//!   لا قناة مخترعة. (UPD-05)

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use crate::brave_component_installer::Version;
use crate::pref_service::PrefService;
use crate::update_client::{
    PrivacyPreservingProtocolHandlerFactory, ProtocolHandlerFactory, ProtocolParser,
    ProtocolSerializer,
};

/// مقابل `base::TimeDelta` بالقدر المستعمل هنا: ثوانٍ (رأس
/// الملف).
pub type TimeDeltaSeconds = i64;

/// `kComponentUpdateIntervalInSec` في
/// `components/constants/brave_switches.h` حرفيًا: switch فترة
/// فحص تحديث المكونات بالثواني.
pub const COMPONENT_UPDATE_INTERVAL_IN_SEC_SWITCH: &str = "component-update-interval-in-sec";

/// حدّ ربط `update_client::NetworkFetcherFactory` (Chromium)
/// المعتم (UPD-15).
pub trait NetworkFetcherFactory {}

/// حدّ ربط `update_client::CrxDownloaderFactory` (Chromium)
/// المعتم (UPD-15).
pub trait CrxDownloaderFactory {}

/// حدّ ربط `update_client::UnzipperFactory` (Chromium) المعتم
/// (UPD-15).
pub trait UnzipperFactory {}

/// حدّ ربط `update_client::PatcherFactory` (Chromium) المعتم
/// (UPD-15).
pub trait PatcherFactory {}

/// حدّ ربط `network::SharedURLLoaderFactory` (Chromium) المعتم
/// (UPD-15).
pub trait SharedUrlLoaderFactory {}

/// حدّ ربط `update_client::PersistedData` (Chromium) المعتم
/// (UPD-15).
pub trait PersistedData {}

/// حدّ ربط `update_client::UpdaterStateProvider` (Chromium)
/// المعتم؛ الأصل يفوّضه للمنبع مع TODO(crbug.com/1286378)
/// (UPD-15).
pub trait UpdaterStateProvider {}

/// مقابل `update_client::CrxCache` (Chromium) بالقدر الظاهر:
/// مسار كاش اختياري تحت مجلد بيانات المستخدم (UPD-15).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CrxCache {
    pub path: Option<PathBuf>,
}

/// مسار كاش CRX كما في منشئ الأصل: `DIR_USER_DATA` ثم
/// `component_crx_cache`، أو فارغ عند فشل جلب المجلد.
pub fn crx_cache_path(user_data_dir: Option<PathBuf>) -> Option<PathBuf> {
    user_data_dir.map(|path| path.join("component_crx_cache"))
}

/// حدّ ربط `update_client::Configurator` (Chromium) بأسماء دوال
/// الأصل وترتيبها في الهيدر (UPD-15). روابط التحديث `GURL` في
/// الأصل ممثلة بنصوص عند حد الربط.
pub trait Configurator {
    fn initial_delay(&self) -> TimeDeltaSeconds;
    fn next_check_delay(&self) -> TimeDeltaSeconds;
    fn on_demand_delay(&self) -> TimeDeltaSeconds;
    fn update_delay(&self) -> TimeDeltaSeconds;
    fn update_url(&self) -> Vec<String>;
    fn ping_url(&self) -> Vec<String>;
    fn get_prod_id(&self) -> String;
    fn get_browser_version(&self) -> Version;
    fn get_channel(&self) -> String;
    fn get_lang(&self) -> String;
    fn get_os_long_name(&self) -> String;
    fn get_device_form_factor(&self) -> String;
    fn extra_request_params(&self) -> Vec<(String, String)>;
    fn get_download_preference(&self) -> String;
    fn get_network_fetcher_factory(&mut self) -> Rc<dyn NetworkFetcherFactory>;
    fn get_crx_downloader_factory(&mut self) -> Rc<dyn CrxDownloaderFactory>;
    fn get_unzipper_factory(&mut self) -> Rc<dyn UnzipperFactory>;
    fn get_patcher_factory(&mut self) -> Rc<dyn PatcherFactory>;
    fn enabled_background_downloader(&self) -> bool;
    fn enabled_cup_signing(&self) -> bool;
    fn get_pref_service(&self) -> Rc<RefCell<dyn PrefService>>;
    fn get_persisted_data(&self) -> Rc<dyn PersistedData>;
    fn is_per_user_install(&self) -> bool;
    fn get_protocol_handler_factory(&self) -> Box<dyn ProtocolHandlerFactory>;
    fn is_machine_externally_managed(&self) -> Option<bool>;
    fn get_updater_state_provider(&self) -> Rc<dyn UpdaterStateProvider>;
    fn get_crx_cache(&self) -> Rc<CrxCache>;
    fn is_connection_metered(&self) -> bool;
}

/// حدّ ربط `component_updater::ConfiguratorImpl` (Chromium):
/// الدوال التي يفوّضها الأصل إليه فقط (UPD-15).
pub trait ConfiguratorImpl {
    fn initial_delay(&self) -> TimeDeltaSeconds;
    fn next_check_delay(&self) -> TimeDeltaSeconds;
    fn on_demand_delay(&self) -> TimeDeltaSeconds;
    fn update_delay(&self) -> TimeDeltaSeconds;
    fn update_url(&self) -> Vec<String>;
    fn ping_url(&self) -> Vec<String>;
    fn get_browser_version(&self) -> Version;
    fn get_os_long_name(&self) -> String;
    fn get_device_form_factor(&self) -> String;
    fn extra_request_params(&self) -> Vec<(String, String)>;
    // لا enabled_background_downloader/enabled_cup_signing هنا:
    // تجاوزا Brave في chromium_src يرجعان false دائمًا (رأس
    // الملف)، فلا يُفوَّضان للمنبع.
    /// مصنع بروتوكول المنبع (`ProtocolHandlerFactoryJSON` في
    /// Chromium)؛ المهيّئ يغلّفه بالحافظ للخصوصية كما يفعل
    /// `#define` في chromium_src (رأس الملف).
    fn get_protocol_handler_factory(&self) -> Rc<dyn ProtocolHandlerFactory>;
    fn get_updater_state_provider(&self) -> Rc<dyn UpdaterStateProvider>;
    fn is_connection_metered(&self) -> bool;
}

/// منطق `NextCheckDelay` في الأصل نقيًا: إن وُجد switch الفترة
/// وقيمته عدد صحيح، فالتأخير `base::Seconds(interval)` مع
/// `DCHECK_GE(interval, 1)` يقابله `debug_assert!`؛ وإلا تفويض
/// المنبع. في بناء release قيمة أقل من 1 تمر كما في الأصل.
pub fn next_check_delay(
    component_update_interval_switch_value: Option<&str>,
    impl_next_check_delay: TimeDeltaSeconds,
) -> TimeDeltaSeconds {
    if let Some(value) = component_update_interval_switch_value {
        if let Ok(interval) = value.parse::<i32>() {
            debug_assert!(interval >= 1);
            return TimeDeltaSeconds::from(interval);
        }
    }
    impl_next_check_delay
}

/// مصنع حدّ ربط لمصنع جلب الشبكة.
pub type NetworkFetcherFactoryCreator =
    Box<dyn FnMut(Rc<dyn SharedUrlLoaderFactory>) -> Rc<dyn NetworkFetcherFactory>>;
/// مصنع حدّ ربط لمصنع تنزيل CRX.
pub type CrxDownloaderFactoryCreator =
    Box<dyn FnMut(Rc<dyn NetworkFetcherFactory>) -> Rc<dyn CrxDownloaderFactory>>;

/// مصانع حدّ الربط المحقونة لإنشاء المصانع الكسولة كما في
/// الأصل.
pub struct ConfiguratorFactories {
    /// مقابل `NetworkFetcherChromiumFactory(url_loader_factory,
    /// cookie predicate false دائمًا)`.
    pub network_fetcher_factory: NetworkFetcherFactoryCreator,
    /// مقابل `MakeCrxDownloaderFactory(GetNetworkFetcherFactory())`.
    pub crx_downloader_factory: CrxDownloaderFactoryCreator,
    /// مقابل `UnzipChromiumFactory(BindRepeating(&unzip::LaunchUnzipper))`.
    pub unzipper_factory: Box<dyn FnMut() -> Rc<dyn UnzipperFactory>>,
    /// مقابل `PatchChromiumFactory(BindRepeating(&patch::LaunchFilePatcher))`.
    pub patcher_factory: Box<dyn FnMut() -> Rc<dyn PatcherFactory>>,
}

/// محوّل مصنع بروتوكول مشترك إلى `Box` لتمريره لمصنع الخصوصية.
struct SharedProtocolHandlerFactory(Rc<dyn ProtocolHandlerFactory>);

impl ProtocolHandlerFactory for SharedProtocolHandlerFactory {
    fn create_parser(&self) -> Box<dyn ProtocolParser> {
        self.0.create_parser()
    }

    fn create_serializer(&self) -> Box<dyn ProtocolSerializer> {
        self.0.create_serializer()
    }
}

/// مقابل `component_updater::BraveConfigurator` في الأصل.
pub struct BraveConfigurator {
    configurator_impl: Box<dyn ConfiguratorImpl>,
    pref_service: Rc<RefCell<dyn PrefService>>,
    persisted_data: Rc<dyn PersistedData>,
    url_loader_factory: Rc<dyn SharedUrlLoaderFactory>,
    factories: ConfiguratorFactories,
    component_update_interval_switch_value: Option<String>,
    network_fetcher_factory: Option<Rc<dyn NetworkFetcherFactory>>,
    crx_downloader_factory: Option<Rc<dyn CrxDownloaderFactory>>,
    unzip_factory: Option<Rc<dyn UnzipperFactory>>,
    patch_factory: Option<Rc<dyn PatcherFactory>>,
    crx_cache: Rc<CrxCache>,
}

impl BraveConfigurator {
    /// مقابل المنشئ في الأصل `(cmdline, pref_service,
    /// url_loader_factory)` مع حدود الربط محقونة (رأس الملف).
    /// في الأصل `configurator_impl_` يُبنى بـ
    /// `ComponentUpdaterCommandLineConfigPolicy(cmdline)` و`false`،
    /// و`persisted_data_` بـ`CreatePersistedData`، والكاش من
    /// `DIR_USER_DATA`.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        configurator_impl: Box<dyn ConfiguratorImpl>,
        pref_service: Rc<RefCell<dyn PrefService>>,
        persisted_data: Rc<dyn PersistedData>,
        url_loader_factory: Rc<dyn SharedUrlLoaderFactory>,
        factories: ConfiguratorFactories,
        component_update_interval_switch_value: Option<String>,
        user_data_dir: Option<PathBuf>,
    ) -> Self {
        Self {
            configurator_impl,
            pref_service,
            persisted_data,
            url_loader_factory,
            factories,
            component_update_interval_switch_value,
            network_fetcher_factory: None,
            crx_downloader_factory: None,
            unzip_factory: None,
            patch_factory: None,
            crx_cache: Rc::new(CrxCache {
                path: crx_cache_path(user_data_dir),
            }),
        }
    }
}

impl Configurator for BraveConfigurator {
    fn initial_delay(&self) -> TimeDeltaSeconds {
        self.configurator_impl.initial_delay()
    }

    fn next_check_delay(&self) -> TimeDeltaSeconds {
        next_check_delay(
            self.component_update_interval_switch_value.as_deref(),
            self.configurator_impl.next_check_delay(),
        )
    }

    fn on_demand_delay(&self) -> TimeDeltaSeconds {
        self.configurator_impl.on_demand_delay()
    }

    fn update_delay(&self) -> TimeDeltaSeconds {
        self.configurator_impl.update_delay()
    }

    fn update_url(&self) -> Vec<String> {
        self.configurator_impl.update_url()
    }

    fn ping_url(&self) -> Vec<String> {
        self.configurator_impl.ping_url()
    }

    fn get_prod_id(&self) -> String {
        "BraveComponentUpdater".to_string()
    }

    fn get_browser_version(&self) -> Version {
        self.configurator_impl.get_browser_version()
    }

    fn get_channel(&self) -> String {
        "stable".to_string()
    }

    fn get_lang(&self) -> String {
        String::new()
    }

    fn get_os_long_name(&self) -> String {
        self.configurator_impl.get_os_long_name()
    }

    fn get_device_form_factor(&self) -> String {
        self.configurator_impl.get_device_form_factor()
    }

    fn extra_request_params(&self) -> Vec<(String, String)> {
        self.configurator_impl.extra_request_params()
    }

    fn get_download_preference(&self) -> String {
        String::new()
    }

    fn get_network_fetcher_factory(&mut self) -> Rc<dyn NetworkFetcherFactory> {
        // الأصل ينشئ كسولًا ثم يرجع scoped_refptr مباشرة بلا
        // CHECK (brave_component_updater_configurator.cc:146-154)؛
        // get_or_insert_with يلغي expect المخترع (بند 20).
        // Never send cookies for component update downloads.
        // (تعليق الأصل؛ الـpredicate عند حد الربط)
        let Self {
            network_fetcher_factory,
            factories,
            url_loader_factory,
            ..
        } = self;
        Rc::clone(network_fetcher_factory.get_or_insert_with(|| {
            (factories.network_fetcher_factory)(Rc::clone(url_loader_factory))
        }))
    }

    fn get_crx_downloader_factory(&mut self) -> Rc<dyn CrxDownloaderFactory> {
        // الأصل: إنشاء كسول بمصنع الشبكة ثم إرجاع مباشر بلا CHECK
        // (brave_component_updater_configurator.cc:157-163)؛
        // insert يلغي expect ويحفظ الكسل: مصنع الشبكة لا يُطلب
        // إلا عند غياب مصنع التنزيل كما في الأصل (بند 20).
        if let Some(factory) = &self.crx_downloader_factory {
            return Rc::clone(factory);
        }
        let network_fetcher_factory = self.get_network_fetcher_factory();
        Rc::clone(
            self.crx_downloader_factory
                .insert((self.factories.crx_downloader_factory)(
                    network_fetcher_factory,
                )),
        )
    }

    fn get_unzipper_factory(&mut self) -> Rc<dyn UnzipperFactory> {
        // DCHECK_CURRENTLY_ON(content::BrowserThread::UI) في
        // الأصل؛ لا مقابل هنا (UPD-15).
        // إرجاع مباشر بلا CHECK في الأصل
        // (brave_component_updater_configurator.cc:166-173).
        let Self {
            unzip_factory,
            factories,
            ..
        } = self;
        Rc::clone(unzip_factory.get_or_insert_with(|| (factories.unzipper_factory)()))
    }

    fn get_patcher_factory(&mut self) -> Rc<dyn PatcherFactory> {
        // DCHECK_CURRENTLY_ON(content::BrowserThread::UI) في
        // الأصل؛ لا مقابل هنا (UPD-15).
        // إرجاع مباشر بلا CHECK في الأصل
        // (brave_component_updater_configurator.cc:176-183).
        let Self {
            patch_factory,
            factories,
            ..
        } = self;
        Rc::clone(patch_factory.get_or_insert_with(|| (factories.patcher_factory)()))
    }

    fn enabled_background_downloader(&self) -> bool {
        // تجاوز Brave في chromium_src/configurator_impl.cc.
        false
    }

    fn enabled_cup_signing(&self) -> bool {
        // تجاوز Brave في chromium_src/configurator_impl.cc.
        false
    }

    fn get_pref_service(&self) -> Rc<RefCell<dyn PrefService>> {
        Rc::clone(&self.pref_service)
    }

    fn get_persisted_data(&self) -> Rc<dyn PersistedData> {
        Rc::clone(&self.persisted_data)
    }

    fn is_per_user_install(&self) -> bool {
        false
    }

    fn get_protocol_handler_factory(&self) -> Box<dyn ProtocolHandlerFactory> {
        // في الأصل يفوّض المهيّئ لـConfiguratorImpl، لكن تجاوز
        // Brave في chromium_src يعرّف ProtocolHandlerFactoryJSON
        // على PrivacyPreservingProtocolHandlerFactory، فالناتج
        // الفعلي هو الحافظ للخصوصية فوق مصنع المنبع (مراجعة R4).
        let upstream_factory = self.configurator_impl.get_protocol_handler_factory();
        let serializer_factory = Rc::clone(&upstream_factory);
        Box::new(PrivacyPreservingProtocolHandlerFactory::new(
            Box::new(SharedProtocolHandlerFactory(upstream_factory)),
            Rc::new(move || serializer_factory.create_serializer()),
        ))
    }

    fn is_machine_externally_managed(&self) -> Option<bool> {
        None
    }

    fn get_updater_state_provider(&self) -> Rc<dyn UpdaterStateProvider> {
        // TODO(crbug.com/1286378) في الأصل: الاعتماد على
        // //chrome/updater لالتقاط حالة ذلك المحدّث بجانب Omaha
        // وKeystone.
        self.configurator_impl.get_updater_state_provider()
    }

    fn get_crx_cache(&self) -> Rc<CrxCache> {
        Rc::clone(&self.crx_cache)
    }

    fn is_connection_metered(&self) -> bool {
        self.configurator_impl.is_connection_metered()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::update_client::{ProtocolParser, ProtocolSerializer};
    use std::cell::Cell;

    struct FakeImpl;
    struct FakeParser;
    impl ProtocolParser for FakeParser {}
    struct FakeSerializer;
    impl ProtocolSerializer for FakeSerializer {
        fn serialize(&self, _request: &crate::update_client::ProtocolRequest) -> String {
            // ناتج منبع فيه قيم بصمة يجب أن يزيلها مصنع الخصوصية.
            r#"{"request":{"apps":[{"events":[{"download_time_ms":5}],"lang":"en"}],"hw":{"arch":"x"}}}"#
                .to_string()
        }
    }
    struct FakeFactory;
    impl ProtocolHandlerFactory for FakeFactory {
        fn create_parser(&self) -> Box<dyn ProtocolParser> {
            Box::new(FakeParser)
        }
        fn create_serializer(&self) -> Box<dyn ProtocolSerializer> {
            Box::new(FakeSerializer)
        }
    }
    struct FakeStateProvider;
    impl UpdaterStateProvider for FakeStateProvider {}

    impl ConfiguratorImpl for FakeImpl {
        fn initial_delay(&self) -> TimeDeltaSeconds {
            10
        }
        fn next_check_delay(&self) -> TimeDeltaSeconds {
            20
        }
        fn on_demand_delay(&self) -> TimeDeltaSeconds {
            30
        }
        fn update_delay(&self) -> TimeDeltaSeconds {
            40
        }
        fn update_url(&self) -> Vec<String> {
            vec!["https://example.invalid/update".to_string()]
        }
        fn ping_url(&self) -> Vec<String> {
            vec!["https://example.invalid/ping".to_string()]
        }
        fn get_browser_version(&self) -> Version {
            Version("1.0".to_string())
        }
        fn get_os_long_name(&self) -> String {
            "OS".to_string()
        }
        fn get_device_form_factor(&self) -> String {
            "form_factor".to_string()
        }
        fn extra_request_params(&self) -> Vec<(String, String)> {
            vec![("extra".to_string(), "params".to_string())]
        }
        fn get_protocol_handler_factory(&self) -> Rc<dyn ProtocolHandlerFactory> {
            Rc::new(FakeFactory)
        }
        fn get_updater_state_provider(&self) -> Rc<dyn UpdaterStateProvider> {
            Rc::new(FakeStateProvider)
        }
        fn is_connection_metered(&self) -> bool {
            false
        }
    }

    struct FakePrefService;
    impl PrefService for FakePrefService {
        fn get_string(&self, _name: &str) -> String {
            String::new()
        }
        fn set_string(&mut self, _name: &str, _value: &str) {}
        fn get_boolean(&self, _name: &str) -> bool {
            false
        }
        fn set_boolean(&mut self, _name: &str, _value: bool) {}
        fn get_time(&self, _name: &str) -> Option<i64> {
            None
        }
        fn set_time(&mut self, _name: &str, _value: Option<i64>) {}
    }
    struct FakePersistedData;
    impl PersistedData for FakePersistedData {}
    struct FakeUrlLoaderFactory;
    impl SharedUrlLoaderFactory for FakeUrlLoaderFactory {}
    struct FakeNetworkFetcherFactory;
    impl NetworkFetcherFactory for FakeNetworkFetcherFactory {}
    struct FakeCrxDownloaderFactory;
    impl CrxDownloaderFactory for FakeCrxDownloaderFactory {}
    struct FakeUnzipperFactory;
    impl UnzipperFactory for FakeUnzipperFactory {}
    struct FakePatcherFactory;
    impl PatcherFactory for FakePatcherFactory {}

    fn make_configurator(
        switch_value: Option<&str>,
        creation_counts: Rc<Cell<usize>>,
    ) -> BraveConfigurator {
        let counts = Rc::clone(&creation_counts);
        let factories = ConfiguratorFactories {
            network_fetcher_factory: Box::new(move |_| {
                counts.set(counts.get() + 1);
                Rc::new(FakeNetworkFetcherFactory) as Rc<dyn NetworkFetcherFactory>
            }),
            crx_downloader_factory: Box::new(|_| {
                Rc::new(FakeCrxDownloaderFactory) as Rc<dyn CrxDownloaderFactory>
            }),
            unzipper_factory: Box::new(|| Rc::new(FakeUnzipperFactory) as Rc<dyn UnzipperFactory>),
            patcher_factory: Box::new(|| Rc::new(FakePatcherFactory) as Rc<dyn PatcherFactory>),
        };
        BraveConfigurator::new(
            Box::new(FakeImpl),
            Rc::new(RefCell::new(FakePrefService)),
            Rc::new(FakePersistedData),
            Rc::new(FakeUrlLoaderFactory),
            factories,
            switch_value.map(str::to_string),
            Some(PathBuf::from("/user/data")),
        )
    }

    #[test]
    fn fixed_answers_and_delegation_as_in_original() {
        let configurator = make_configurator(None, Rc::new(Cell::new(0)));
        assert_eq!(configurator.get_prod_id(), "BraveComponentUpdater");
        assert_eq!(configurator.get_channel(), "stable");
        assert_eq!(configurator.get_lang(), "");
        assert_eq!(configurator.get_download_preference(), "");
        assert!(!configurator.is_per_user_install());
        assert_eq!(configurator.is_machine_externally_managed(), None);
        // تجاوزا chromium_src: false دائمًا (مراجعة R4).
        assert!(!configurator.enabled_background_downloader());
        assert!(!configurator.enabled_cup_signing());
        assert_eq!(
            COMPONENT_UPDATE_INTERVAL_IN_SEC_SWITCH,
            "component-update-interval-in-sec"
        );
        assert_eq!(configurator.initial_delay(), 10);
        assert_eq!(configurator.next_check_delay(), 20);
        assert_eq!(configurator.on_demand_delay(), 30);
        assert_eq!(configurator.update_delay(), 40);
        assert_eq!(
            configurator.get_crx_cache().path,
            Some(PathBuf::from("/user/data/component_crx_cache"))
        );
    }

    #[test]
    fn next_check_delay_switch_branches() {
        assert_eq!(next_check_delay(None, 20), 20);
        assert_eq!(next_check_delay(Some("30"), 20), 30);
        assert_eq!(next_check_delay(Some("abc"), 20), 20);
        assert_eq!(next_check_delay(Some(""), 20), 20);
        let configurator = make_configurator(Some("45"), Rc::new(Cell::new(0)));
        assert_eq!(configurator.next_check_delay(), 45);
    }

    #[cfg(debug_assertions)]
    #[test]
    #[should_panic]
    fn next_check_delay_zero_debug_asserts() {
        // DCHECK_GE(interval, 1) في الأصل.
        next_check_delay(Some("0"), 20);
    }

    #[test]
    fn factories_created_lazily_once() {
        let creation_counts = Rc::new(Cell::new(0));
        let mut configurator = make_configurator(None, Rc::clone(&creation_counts));
        assert_eq!(creation_counts.get(), 0);
        let first = configurator.get_network_fetcher_factory();
        let second = configurator.get_network_fetcher_factory();
        assert!(Rc::ptr_eq(&first, &second));
        assert_eq!(creation_counts.get(), 1);
        // مصنع التنزيل يستعمل مصنع الشبكة المحفوظ بلا إعادة إنشاء،
        // ويُحفظ هو نفسه بعد أول إنشاء (بند 20).
        let downloader_first = configurator.get_crx_downloader_factory();
        let downloader_second = configurator.get_crx_downloader_factory();
        assert!(Rc::ptr_eq(&downloader_first, &downloader_second));
        assert_eq!(creation_counts.get(), 1);
        let unzip_first = configurator.get_unzipper_factory();
        let unzip_second = configurator.get_unzipper_factory();
        assert!(Rc::ptr_eq(&unzip_first, &unzip_second));
        let patch_first = configurator.get_patcher_factory();
        let patch_second = configurator.get_patcher_factory();
        assert!(Rc::ptr_eq(&patch_first, &patch_second));
    }

    #[test]
    fn protocol_handler_factory_is_privacy_preserving() {
        // #define في chromium_src يركّب الحافظ للخصوصية فوق
        // مصنع المنبع (مراجعة R4).
        let configurator = make_configurator(None, Rc::new(Cell::new(0)));
        let factory = configurator.get_protocol_handler_factory();
        let serialized = factory
            .create_serializer()
            .serialize(&crate::update_client::ProtocolRequest);
        assert_eq!(
            serialized,
            r#"{"request":{"apps":[{"events":[{}]}],"hw":{}}}"#
        );
    }

    #[test]
    fn crx_cache_path_branches() {
        assert_eq!(
            crx_cache_path(Some(PathBuf::from("/user/data"))),
            Some(PathBuf::from("/user/data/component_crx_cache"))
        );
        assert_eq!(crx_cache_path(None), None);
    }
}
