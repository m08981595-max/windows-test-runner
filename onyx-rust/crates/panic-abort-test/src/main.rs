//! أداة اختبار معزولة لإنهاء العملية (SPEC بند 20، قرار عبد الله
//! ACCEPTED 2026-12-17 21:29 Cairo).
//!
//! كل وسيط يصل إلى فرع `NOTREACHED`/`CHECK` حقيقي في كود المكونات
//! المترجم، أو إلى عقد إبقاء محسوم ببند 20 (passwords-core
//! وpermissions)، لا إلى panic مختلق هنا، حتى يثبت اختبار العملية
//! الفرعية أن بناء الإنتاج (`panic = "abort"` في ملف release
//! الجذري) ينهي العملية فورًا كما Brave الأصلي، دون قتل مشغل
//! الاختبارات الرئيسي. الوسائط المنتهية بـ`-caught` تلف الفرع
//! نفسه بـ`catch_unwind` إثباتًا لعدم قابلية الالتقاط في الإنتاج.
//! وحالات `ok`/`ordinary-error` ضوابط سلبية: مدخلات صالحة
//! وأخطاء عادية يعالجها الأصل بقيم مرجعة تخرج طبيعيًا.

#![forbid(unsafe_code)]

use std::cell::RefCell;
use std::rc::Rc;

use onyx_rust_passwords_core::csv_safari_password::{CsvSafariPasswordStatus, Gurl as PwGurl};
use onyx_rust_passwords_core::csv_safari_password_parser_traits::{
    enum_traits, struct_traits, CsvSafariPasswordDataView, MojomCsvSafariPasswordStatus,
};
use onyx_rust_permissions::bounds::{
    ContentSettingsType, DictValue, Gurl, HostContentSettingsMap, InMemoryHostContentSettingsMap,
    ManualTaskRunner, ManualWallClockTimer, PermissionDecision, PermissionRequest, PrefService,
    RecordingUmaHistogram, RequestType, Time, TimeDelta, Value,
};
use onyx_rust_permissions::brave_wallet_account_permission_context::{
    AccountId, BraveWalletAccountPermissionContext, CoinType, GrantedObject,
    ObjectPermissionContextBase,
};
use onyx_rust_permissions::permission_lifetime_manager::PermissionLifetimeManager;
use onyx_rust_permissions::permission_origin_lifetime_monitor::PermissionOriginLifetimeMonitor;
use onyx_rust_security::safe_builtins::{
    apply_receiver, check_apply, check_apply_has_property, check_load, check_save, check_save_impl,
    ApplyInfo, ApplyReceiver,
};
use onyx_rust_shields::site::control_type_from_string;
use onyx_rust_vpn::{manage_url, manage_url_for_ui_type, v2_region_name, ManageUrlType};

/// حد بيانات mojom بقدر ما يقرأه `Read` في passwords-core؛
/// الحقول قابلة للضبط للوصول لعقد الإبقاء وللضوابط السلبية.
struct FakeDataView {
    title: Option<String>,
    url: Option<PwGurl>,
    invalid_url: Option<Option<String>>,
}

impl FakeDataView {
    fn valid() -> Self {
        FakeDataView {
            title: Some("title".to_string()),
            url: Some(PwGurl::from_boundary(
                "https://example.com/".to_string(),
                true,
            )),
            invalid_url: Some(Some("bad url".to_string())),
        }
    }
}

impl CsvSafariPasswordDataView for FakeDataView {
    fn read_status(&self) -> Option<CsvSafariPasswordStatus> {
        Some(CsvSafariPasswordStatus::Ok)
    }
    fn read_title(&self) -> Option<String> {
        self.title.clone()
    }
    fn read_url(&self) -> Option<PwGurl> {
        self.url.clone()
    }
    fn read_username(&self) -> Option<String> {
        Some("user".to_string())
    }
    fn read_password(&self) -> Option<String> {
        Some("pass".to_string())
    }
    fn read_notes(&self) -> Option<String> {
        Some(String::new())
    }
    fn read_otp_auth_url(&self) -> Option<PwGurl> {
        Some(PwGurl::new())
    }
    fn read_invalid_url(&self) -> Option<Option<String>> {
        self.invalid_url.clone()
    }
}

/// قاعدة كائنات ذاكرة لسياق حسابات المحفظة في permissions.
#[derive(Default)]
struct InMemoryObjectBase {
    objects: Vec<GrantedObject>,
}

impl ObjectPermissionContextBase for InMemoryObjectBase {
    fn get_granted_object(&self, origin: &Gurl, key: &str) -> Option<GrantedObject> {
        self.objects
            .iter()
            .find(|o| o.origin == *origin && o.value.find_string("unique_key") == Some(key))
            .cloned()
    }
    fn grant_object_permission(&mut self, origin: &Gurl, object: DictValue) {
        self.objects.push(GrantedObject {
            value: object,
            origin: origin.clone(),
        });
    }
    fn revoke_object_permission(&mut self, origin: &Gurl, key: &str) {
        self.objects
            .retain(|o| !(o.origin == *origin && o.value.find_string("unique_key") == Some(key)));
    }
    fn get_granted_objects(&self, origin: &Gurl) -> Vec<GrantedObject> {
        self.objects
            .iter()
            .filter(|o| o.origin == *origin)
            .cloned()
            .collect()
    }
    fn get_all_granted_objects(&self) -> Vec<GrantedObject> {
        self.objects.clone()
    }
}

fn wallet_context() -> BraveWalletAccountPermissionContext {
    BraveWalletAccountPermissionContext::new(Box::new(InMemoryObjectBase::default()), None)
}

fn account(unique_key: &str) -> AccountId {
    AccountId {
        unique_key: unique_key.to_string(),
        coin: CoinType::ETH,
    }
}

/// مراقب أصول يعيد مفتاحًا حاضرًا؛ للضابط السلبي لعقد
/// permissions (عمر صفري مع مراقب لا ينهي).
struct PresentMonitor;

impl PermissionOriginLifetimeMonitor for PresentMonitor {
    fn set_on_permission_origin_destroyed_callback(&mut self, _callback: Box<dyn FnMut(&str)>) {}
    fn subscribe_to_permission_origin_destruction(&mut self, _origin: &Gurl) -> String {
        "example.com".to_string()
    }
}

/// يقابل تجهيزة اختبار مدير عمر الأذونات: قرار بعمر معطى
/// ومراقب حاضر أو غائب، بحدود ذاكرة بأسماء الأصل.
fn decide_lifetime(lifetime: TimeDelta, with_monitor: bool) {
    let map = Rc::new(RefCell::new(InMemoryHostContentSettingsMap::new()));
    let origin = Gurl::new("https://example.com");
    let now = Time::from_delta_since_windows_epoch(TimeDelta::seconds(1_700_000_000));
    let map_dyn: Rc<RefCell<dyn HostContentSettingsMap>> = map.clone();
    let manager = PermissionLifetimeManager::new(
        map_dyn,
        Some(Rc::new(RefCell::new(PrefService::new()))),
        if with_monitor {
            Some(Box::new(PresentMonitor))
        } else {
            None
        },
        Box::new(Rc::new(RefCell::new(ManualWallClockTimer::new()))),
        Box::new(Rc::new(RefCell::new(ManualTaskRunner::default()))),
        Box::new(Rc::new(RefCell::new(RecordingUmaHistogram::default()))),
        now,
    );
    let mut request = PermissionRequest::new(
        true,
        RequestType::KOther,
        origin.clone(),
        ContentSettingsType::NOTIFICATIONS,
    );
    request.set_lifetime(Some(lifetime));
    manager.borrow_mut().permission_decided(
        &request,
        &origin,
        &origin,
        PermissionDecision::KAllow,
        now,
    );
}

fn run(case: &str) {
    match case {
        // الأصل: ControlTypeFromString ثم NOTREACHED()
        // (brave_shields_utils.cc:181) لأي سلسلة غير الأربع.
        "shields-unknown" => {
            let _ = control_type_from_string("unknown");
        }
        // الأصل: GetManageUrl ثم NOTREACHED() << "All env handled
        // above." (brave_vpn_utils.cc:261) لبيئة غير الثلاث.
        "vpn-unknown-env" => {
            let _ = manage_url("unknown");
        }
        // الأصل: GetManageURLForUIType وdefault الذي يقع فيه
        // SUPPORT يسقط إلى NOTREACHED() (brave_vpn_utils.cc:166).
        "vpn-support" => {
            let _ = manage_url_for_ui_type(ManageUrlType::Support, true);
        }
        // الأصل: CHECK(manage_url.is_valid()) أولًا قبل أي فرع
        // (brave_vpn_utils.cc:137)، حتى مع نوع SUPPORT.
        "vpn-invalid-url" => {
            let _ = manage_url_for_ui_type(ManageUrlType::Support, false);
        }
        // عقد إبقاء passwords-core (بند 20): رابط غير صالح
        // وinvalid_url غائب؛ الأصل DCHECK (traits.cc:89) ثم
        // invalid_url.value() بلا فحص (:90) فينهار release.
        "passwords-missing-invalid-url" => {
            let mut data = FakeDataView::valid();
            data.url = Some(PwGurl::new());
            data.invalid_url = Some(None);
            let _ = struct_traits::read(&data);
        }
        // عقد إبقاء permissions (بند 20): عمر صفري بلا
        // مراقب؛ الأصل DCHECK (permission_lifetime_manager.cc:135)
        // ثم فك مؤشر بلا فحص (:137-138) فينهار release.
        "permissions-zero-lifetime-no-monitor" => {
            decide_lifetime(TimeDelta::ZERO, false);
        }
        // مواضع CHECK في security (SafeBuiltins): SaveImpl
        // وLoad وApply وSave كما الأصل (بند 19).
        "security-check-save-impl" => check_save_impl("Object", true, true),
        "security-check-load" => check_load("Function", false),
        "security-check-apply" => check_apply(ApplyInfo {
            length: 4,
            first_is_function: true,
            third_is_object: true,
            fourth_is_int32: true,
            fifth_is_int32: true,
        }),
        "security-check-apply-has-property" => check_apply_has_property(Some(false)),
        "security-check-save" => check_save(2, false, true),
        // مواضع CHECK الثلاثة في permissions (سياق حسابات
        // المحفظة): CHECK(account_id) وCHECK(!unique_key.empty())
        // وCHECK(unique_key) كما الأصل (بند 19).
        "permissions-check-account-id" => {
            let ctx = wallet_context();
            let _ = ctx.has_account(&Gurl::new("https://example.com"), None);
        }
        "permissions-check-empty-unique-key" => {
            let ctx = wallet_context();
            let _ = ctx.has_account(&Gurl::new("https://example.com"), Some(&account("")));
        }
        "permissions-check-unique-key" => {
            let ctx = wallet_context();
            let _ = ctx.get_key_for_object(&DictValue::new());
        }
        // خطأ عادي يعالجه الأصل بقيمة مرجعة لا إيقاف: اسم منطقة
        // غير معروف في خريطة ترحيل VPN يرجع None (contains/at في
        // brave_vpn_utils.cc:96) ويستمر البرنامج طبيعيًا.
        "ordinary-error" => {
            assert!(v2_region_name("no-such-region").is_none());
            println!("handled");
        }
        // ضابط سلبي passwords-core: قراءة صالحة، وفشل قراءة
        // يرجع None، وقيمة حالة مجهولة ترجع None، ورابط غير
        // صالح مع invalid_url حاضر يقرأ بنجاح — كلها بلا إيقاف.
        "passwords-ordinary-error" => {
            let valid = FakeDataView::valid();
            assert!(struct_traits::read(&valid).is_some());
            let mut failed = FakeDataView::valid();
            failed.title = None;
            assert!(struct_traits::read(&failed).is_none());
            let mut invalid = FakeDataView::valid();
            invalid.url = Some(PwGurl::new());
            assert!(struct_traits::read(&invalid).is_some());
            assert!(enum_traits::from_mojom(MojomCsvSafariPasswordStatus(99)).is_none());
            println!("handled");
        }
        // ضابط سلبي permissions: كائن بلا مفتاح غير صالح
        // واسم عرضه فارغ بلا إيقاف، وعمر صفري مع مراقب
        // حاضر وعمر زمني بلا مراقب يمران طبيعيًا.
        "permissions-ordinary-error" => {
            let ctx = wallet_context();
            assert!(!ctx.is_valid_object(&DictValue::new()));
            assert!(ctx.get_object_display_name(&DictValue::new()).is_empty());
            let mut object = DictValue::new();
            object.set("unique_key", Value::String("eth-0".to_string()));
            assert!(ctx.is_valid_object(&object));
            assert_eq!(ctx.get_key_for_object(&object), "eth-0");
            decide_lifetime(TimeDelta::ZERO, true);
            decide_lifetime(TimeDelta::seconds(5), false);
            println!("handled");
        }
        // ضابط سلبي security: فروع CHECK بثوابت سليمة تمر،
        // ومستقبِل Apply غير الكائن/النص TypeError عادي.
        "security-ok" => {
            check_save_impl("Object", false, true);
            check_load("Array", true);
            check_apply(ApplyInfo {
                length: 5,
                first_is_function: true,
                third_is_object: true,
                fourth_is_int32: true,
                fifth_is_int32: true,
            });
            check_apply_has_property(Some(true));
            check_save(2, true, true);
            assert_eq!(apply_receiver(false, false), ApplyReceiver::TypeError);
            println!("ok");
        }
        // استعمال عادي صالح فقط: لا إيقاف، خروج طبيعي.
        "ok" => {
            let _ = control_type_from_string("allow");
            let _ = manage_url("production");
            let _ = manage_url_for_ui_type(ManageUrlType::Manage, true);
            println!("ok");
        }
        other => {
            eprintln!("unknown case: {other}");
            std::process::exit(2);
        }
    }
}

fn main() {
    let case = std::env::args().nth(1).unwrap_or_default();
    // محاولة التقاط الإيقاف بـcatch_unwind: في بناء الإنتاج
    // release (panic=abort) لا يمكن التقاطه وتنتهي العملية
    // بإشارة؛ في debug التطويري يُلتقط ونخرج برمز 3 إثباتًا
    // للفرق. الفرع نفسه حقيقي كما الحالة الأساسية.
    if let Some(base) = case.strip_suffix("-caught") {
        let base = base.to_string();
        let caught = std::panic::catch_unwind(move || run(&base));
        if caught.is_err() {
            println!("caught");
            std::process::exit(3);
        }
        return;
    }
    run(&case);
}
