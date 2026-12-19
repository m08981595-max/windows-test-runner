//! مضيف WebView2 الحقيقي على ويندوز (يُصرَّف فقط تحت
//! `cfg(windows)`؛ على غير ويندوز stub في `main.rs`).
//!
//! ما يفعله فعلًا: فحص runtime، نافذة Win32، بيئة WebView2
//! بخيارات (إضافات مفعلة، منع تتبع مفعّل — كما في spike المحرك)،
//! تحكم داخل النافذة، تسجيل أحداث اكتمال التنقل وتغير العنوان
//! واعتراض الطلبات قبل التنقل، مرشح اعتراض `*` بالواجهة الحديثة
//! `AddWebResourceRequestedFilterWithRequestSourceKinds`
//! (`ICoreWebView2_22`) مع رجوع للمرشح القديم على runtime أقدم
//! وتسجيل الطريق المأخوذ، ثم تنقل وتنفيذ قرار الحجب النقي
//! (403 فارغ / 302 / مضيّ).
//!
//! حدود معلنة: نافذة واحدة وتبويب واحد، لا واجهة توأم بعد
//! (شكلها مؤقت، SPEC-AR.md تنبيه 2026-12-17 23:32)، لا حقن
//! مبكر/تنزيلات/كوكيز/إضافات هنا — قدرات spike الموثقة في
//! docs/ENGINE-SPIKE-WEBVIEW2-AR.md تدخل عند دمج shell خلف
//! حدود `EngineBoundary`، لا دفعة واحدة بلا اختبار تشغيل.
//! مرشح `*` يعني كل طلب يعبر IPC ويُحجب حتى قرارنا (كلفة §5.1
//! في وثيقة الـspike)؛ تضييق المرشح قرار قياس لاحق.
//!
//! لا `unwrap`/`expect` في مسارات COM أو نافذة: panic عبر حدود
//! FFI إيقاف فوري، والفشل هنا يُسجَّل ويُرجع برمز خروج.

use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use windows::core::{w, Interface, BOOL, PCWSTR, PWSTR};
use windows::Win32::Foundation::{
    ERROR_CLASS_ALREADY_EXISTS, E_POINTER, HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM,
};
use windows::Win32::Graphics::Gdi;
use windows::Win32::System::Com::{
    CoInitializeEx, CoUninitialize, IStream, COINIT_APARTMENTTHREADED,
};
use windows::Win32::System::LibraryLoader;
use windows::Win32::UI::HiDpi;
use windows::Win32::UI::WindowsAndMessaging::{
    self, CW_USEDEFAULT, MSG, PM_REMOVE, SW_SHOW, WM_CLOSE, WM_DESTROY, WM_QUIT, WM_SIZE,
    WNDCLASSW, WS_OVERLAPPEDWINDOW,
};

use webview2_com::Microsoft::Web::WebView2::Win32::*;
use webview2_com::{
    CoTaskMemPWSTR, CoreWebView2EnvironmentOptions, CreateCoreWebView2ControllerCompletedHandler,
    CreateCoreWebView2EnvironmentCompletedHandler, DocumentTitleChangedEventHandler,
    ExecuteScriptCompletedHandler, NavigationCompletedEventHandler,
    WebResourceRequestedEventHandler,
};

use onyx_rust_win_host::{
    decode_execute_script_string, eme_playback_page_html, eme_probe_page_html,
    parse_eme_playback_result, parse_eme_probe_result, Args, BlockPolicy, Decision, Mode,
    RequestInfo, ResourceKind, EME_PLAYBACK_DONE_TITLE, EME_PLAYBACK_FILE, EME_PLAYBACK_URL,
    EME_PROBE_DONE_TITLE, EME_PROBE_FILE, EME_PROBE_HOST, EME_PROBE_URL,
};
use onyx_rust_win_host::{SELF_TEST_BLOCKED_HOST, SELF_TEST_TITLE};

use crate::{EXIT_FAIL, EXIT_RUNTIME_UNAVAILABLE};

/// فشل برمز خروج وسبب للسجل/سطر FAIL.
struct Failure {
    code: u8,
    reason: String,
}

type HostResult<T> = Result<T, Failure>;

fn fail<T>(reason: impl Into<String>) -> HostResult<T> {
    Err(Failure {
        code: EXIT_FAIL,
        reason: reason.into(),
    })
}

fn log(step: &str, status: &str, detail: &str) {
    println!("WIN-HOST {step} {status} {detail}");
}

/// أحداث يجمعها المضيف من callbacks (خيط الواجهة وحده، فلا قفل).
#[derive(Default)]
struct HostEvents {
    title: Option<String>,
    /// (نجاح، حالة خطأ الويب الخام) من NavigationCompleted.
    navigation: Option<(bool, i32)>,
    blocked: usize,
    continued: usize,
}

type SharedEvents = Rc<RefCell<HostEvents>>;

thread_local! {
    /// التحكم الحالي لمعالج WM_SIZE (نافذة واحدة في العملية).
    /// يُفرَّغ صراحة في التنظيف قبل CoUninitialize.
    static CONTROLLER: RefCell<Option<ICoreWebView2Controller>> = const { RefCell::new(None) };
}

/// نقطة دخول المضيف: تهيئة COM، تنفيذ، تنظيف، رمز خروج.
/// في وضع الاختبار الذاتي يُطبع سطر PASS/FAIL أخير واحد دائمًا.
pub fn run(args: &Args) -> u8 {
    let code = run_with_com(args);
    use std::io::Write;
    let _ = std::io::stdout().flush();
    code
}

fn run_with_com(args: &Args) -> u8 {
    // شقة خيط واحد: نموذج WebView2 كله على خيط الواجهة.
    if let Err(error) = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok() } {
        log("com-init", "FAIL", &format!("{error}"));
        if args.mode == Mode::SelfTest {
            println!("SELF-TEST FAIL com-init {error}");
        }
        return EXIT_FAIL;
    }
    // وعي DPI لكل شاشة، أفضل جهد: فشله لا يوقف المضيف
    // (بيان manifest النهائي مسؤولية حزمة التثبيت لاحقًا).
    let _ = unsafe { HiDpi::SetProcessDpiAwareness(HiDpi::PROCESS_PER_MONITOR_DPI_AWARE) };

    let deadline = Instant::now() + Duration::from_secs(args.timeout_secs);
    let mut host = Host::new(args);
    let result = host.execute(deadline);
    host.cleanup();
    // كل كائنات COM أُسقطت في cleanup قبل فك تهيئة COM.
    unsafe { CoUninitialize() };

    match result {
        Ok(()) => {
            if args.mode == Mode::SelfTest {
                println!("SELF-TEST PASS");
            }
            0
        }
        Err(failure) => {
            log("run", "FAIL", &failure.reason);
            if args.mode == Mode::SelfTest {
                println!("SELF-TEST FAIL {}", failure.reason);
            }
            failure.code
        }
    }
}

struct Host<'a> {
    args: &'a Args,
    policy: BlockPolicy,
    events: SharedEvents,
    hwnd: Option<HWND>,
    environment: Option<ICoreWebView2Environment>,
    controller: Option<ICoreWebView2Controller>,
    webview: Option<ICoreWebView2>,
    navigation_token: Option<i64>,
    title_token: Option<i64>,
    resource_token: Option<i64>,
    user_data_dir: Option<PathBuf>,
    /// حذف مجلد البيانات بعد الاختبار الذاتي (مجلد مؤقت أنشأناه).
    remove_user_data_dir: bool,
    /// مجلد صفحة فحص EME المؤقت (virtual host)؛ يُحذف في التنظيف.
    eme_probe_dir: Option<PathBuf>,
}

impl<'a> Host<'a> {
    fn new(args: &'a Args) -> Self {
        Self {
            args,
            policy: args.build_policy(),
            events: Rc::new(RefCell::new(HostEvents::default())),
            hwnd: None,
            environment: None,
            controller: None,
            webview: None,
            navigation_token: None,
            title_token: None,
            resource_token: None,
            user_data_dir: None,
            remove_user_data_dir: false,
            eme_probe_dir: None,
        }
    }

    fn execute(&mut self, deadline: Instant) -> HostResult<()> {
        log(
            "mode",
            "INFO",
            &format!(
                "mode={} url={} timeout_secs={} blocked_host_suffixes={:?} allowed_host_suffixes={:?}",
                match self.args.mode {
                    Mode::Run => "run",
                    Mode::SelfTest => "self-test",
                },
                self.args.effective_url(),
                self.args.timeout_secs,
                self.policy.blocked_host_suffixes(),
                self.policy.allowed_host_suffixes(),
            ),
        );
        self.check_runtime()?;
        self.create_window()?;
        self.create_environment(deadline)?;
        self.create_controller(deadline)?;
        self.register_handlers_and_filter()?;
        self.show_window();
        self.navigate()?;
        match self.args.mode {
            Mode::SelfTest => self.wait_self_test(deadline),
            Mode::Run => self.message_loop(),
        }
    }

    /// فحص وجود Evergreen runtime قبل أي إنشاء؛ غيابه رمز 2
    /// مميز عن فشل خطوة (كما في spike) حتى يفرّق CI بين
    /// «لا runtime على الجهاز» و«كودنا فشل».
    fn check_runtime(&self) -> HostResult<()> {
        let mut version = PWSTR::null();
        let result =
            unsafe { GetAvailableCoreWebView2BrowserVersionString(PCWSTR::null(), &mut version) };
        match result {
            Ok(()) => {
                let version = take_pwstr(version);
                if version.is_empty() {
                    return Err(Failure {
                        code: EXIT_RUNTIME_UNAVAILABLE,
                        reason: "runtime-unavailable (empty version string)".to_string(),
                    });
                }
                log("runtime", "OK", &format!("version={version}"));
                Ok(())
            }
            Err(error) => Err(Failure {
                code: EXIT_RUNTIME_UNAVAILABLE,
                reason: format!("runtime-unavailable ({error})"),
            }),
        }
    }

    fn create_window(&mut self) -> HostResult<()> {
        let instance = unsafe { LibraryLoader::GetModuleHandleW(None) }
            .ok()
            .map(|module| HINSTANCE(module.0));
        let window_class = WNDCLASSW {
            lpfnWndProc: Some(window_proc),
            hInstance: instance.unwrap_or_default(),
            lpszClassName: w!("OnyxRustWinHostWindow"),
            ..Default::default()
        };
        let atom = unsafe { WindowsAndMessaging::RegisterClassW(&window_class) };
        if atom == 0 {
            let last_error = unsafe { windows::Win32::Foundation::GetLastError() };
            if last_error != ERROR_CLASS_ALREADY_EXISTS {
                return fail(format!("register-window-class failed ({last_error:?})"));
            }
        }
        let hwnd = unsafe {
            WindowsAndMessaging::CreateWindowExW(
                Default::default(),
                w!("OnyxRustWinHostWindow"),
                // عنوان مؤقت للمضيف؛ عنوان المستند يحل محله عند وصوله.
                w!("ONYX RUST — win-host"),
                WS_OVERLAPPEDWINDOW,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                1024,
                720,
                None,
                None,
                instance,
                None,
            )
        }
        .map_err(|error| Failure {
            code: EXIT_FAIL,
            reason: format!("create-window failed ({error})"),
        })?;
        self.hwnd = Some(hwnd);
        log(
            "window",
            "OK",
            "created 1024x720 (temporary host window, not final UI)",
        );
        Ok(())
    }

    fn create_environment(&mut self, deadline: Instant) -> HostResult<()> {
        let (user_data_dir, remove_after) = resolve_user_data_dir(self.args);
        std::fs::create_dir_all(&user_data_dir).map_err(|error| Failure {
            code: EXIT_FAIL,
            reason: format!(
                "create user-data folder {} failed ({error})",
                user_data_dir.display()
            ),
        })?;
        self.remove_user_data_dir = remove_after;
        self.user_data_dir = Some(user_data_dir.clone());

        // خيارات كما في spike: إضافات مفعلة (مسار رسمي لاحقًا)
        // ومنع تتبع مفعّل (مستواه للبروفايل، لا نعتمد عليه وحده).
        let options = CoreWebView2EnvironmentOptions::default();
        unsafe {
            options.set_are_browser_extensions_enabled(true);
            options.set_enable_tracking_prevention(true);
        }
        let options: ICoreWebView2EnvironmentOptions = options.into();

        let (tx, rx) = mpsc::channel::<Result<ICoreWebView2Environment, String>>();
        let handler =
            CreateCoreWebView2EnvironmentCompletedHandler::create(Box::new(move |error, env| {
                let outcome = match error {
                    Ok(()) => env.ok_or_else(|| {
                        format!("environment missing (HRESULT {:#010x})", E_POINTER.0)
                    }),
                    Err(error) => Err(format!("{error}")),
                };
                let _ = tx.send(outcome);
                Ok(())
            }));
        let user_data_string = user_data_dir.to_string_lossy().into_owned();
        let user_data = CoTaskMemPWSTR::from(user_data_string.as_str());
        unsafe {
            CreateCoreWebView2EnvironmentWithOptions(
                PCWSTR::null(),
                *user_data.as_ref().as_pcwstr(),
                &options,
                &handler,
            )
        }
        .map_err(|error| Failure {
            code: EXIT_FAIL,
            reason: format!("create-environment call failed ({error})"),
        })?;
        let environment =
            wait_channel(&rx, deadline, "create-environment")?.map_err(|reason| Failure {
                code: EXIT_FAIL,
                reason: format!("create-environment failed ({reason})"),
            })?;
        self.environment = Some(environment);
        log(
            "environment",
            "OK",
            &format!("user_data={}", user_data_dir.display()),
        );
        Ok(())
    }

    fn create_controller(&mut self, deadline: Instant) -> HostResult<()> {
        let hwnd = self.hwnd.ok_or_else(|| Failure {
            code: EXIT_FAIL,
            reason: "controller before window".to_string(),
        })?;
        let environment = self.environment.clone().ok_or_else(|| Failure {
            code: EXIT_FAIL,
            reason: "controller before environment".to_string(),
        })?;
        let (tx, rx) = mpsc::channel::<Result<ICoreWebView2Controller, String>>();
        let handler =
            CreateCoreWebView2ControllerCompletedHandler::create(Box::new(move |error, ctrl| {
                let outcome = match error {
                    Ok(()) => ctrl.ok_or_else(|| {
                        format!("controller missing (HRESULT {:#010x})", E_POINTER.0)
                    }),
                    Err(error) => Err(format!("{error}")),
                };
                let _ = tx.send(outcome);
                Ok(())
            }));
        unsafe { environment.CreateCoreWebView2Controller(hwnd, &handler) }.map_err(|error| {
            Failure {
                code: EXIT_FAIL,
                reason: format!("create-controller call failed ({error})"),
            }
        })?;
        let controller =
            wait_channel(&rx, deadline, "create-controller")?.map_err(|reason| Failure {
                code: EXIT_FAIL,
                reason: format!("create-controller failed ({reason})"),
            })?;
        unsafe {
            controller
                .SetBounds(client_rect(hwnd))
                .map_err(|error| Failure {
                    code: EXIT_FAIL,
                    reason: format!("controller SetBounds failed ({error})"),
                })?;
            controller.SetIsVisible(true).map_err(|error| Failure {
                code: EXIT_FAIL,
                reason: format!("controller SetIsVisible failed ({error})"),
            })?;
        }
        let webview = unsafe { controller.CoreWebView2() }.map_err(|error| Failure {
            code: EXIT_FAIL,
            reason: format!("controller CoreWebView2 failed ({error})"),
        })?;
        CONTROLLER.with(|slot| *slot.borrow_mut() = Some(controller.clone()));
        self.controller = Some(controller);
        self.webview = Some(webview);
        log("controller", "OK", "bounds=client-rect visible=true");
        Ok(())
    }

    /// تسجيل الأحداث والمرشح قبل التنقل حتى لا يفوت أول حدث.
    fn register_handlers_and_filter(&mut self) -> HostResult<()> {
        let webview = self.webview.clone().ok_or_else(|| Failure {
            code: EXIT_FAIL,
            reason: "handlers before webview".to_string(),
        })?;
        let hwnd = self.hwnd.unwrap_or_default();

        // اكتمال التنقل: نجاح/خطأ ويب + المصدر للسجل.
        let events = self.events.clone();
        let navigation_handler =
            NavigationCompletedEventHandler::create(Box::new(move |sender, args| {
                let (success, status) = match &args {
                    Some(args) => {
                        let mut is_success = BOOL::default();
                        let mut web_error = COREWEBVIEW2_WEB_ERROR_STATUS::default();
                        unsafe {
                            let _ = args.IsSuccess(&mut is_success);
                            let _ = args.WebErrorStatus(&mut web_error);
                        }
                        (is_success.as_bool(), web_error.0)
                    }
                    None => (false, -1),
                };
                let source = sender
                    .as_ref()
                    .map(|view| {
                        let mut uri = PWSTR::null();
                        match unsafe { view.Source(&mut uri) } {
                            Ok(()) => take_pwstr(uri),
                            Err(_) => String::new(),
                        }
                    })
                    .unwrap_or_default();
                log(
                    "navigation-completed",
                    "INFO",
                    &format!("success={success} web_error_status={status} source={source}"),
                );
                events.borrow_mut().navigation = Some((success, status));
                Ok(())
            }));
        let mut token = 0i64;
        unsafe { webview.add_NavigationCompleted(&navigation_handler, &mut token) }.map_err(
            |error| Failure {
                code: EXIT_FAIL,
                reason: format!("add_NavigationCompleted failed ({error})"),
            },
        )?;
        self.navigation_token = Some(token);

        // تغير عنوان المستند: سجل + عنوان نافذة.
        let events = self.events.clone();
        let title_handler =
            DocumentTitleChangedEventHandler::create(Box::new(move |sender, _args| {
                let title = sender
                    .as_ref()
                    .map(|view| {
                        let mut raw = PWSTR::null();
                        match unsafe { view.DocumentTitle(&mut raw) } {
                            Ok(()) => take_pwstr(raw),
                            Err(_) => String::new(),
                        }
                    })
                    .unwrap_or_default();
                log("title-changed", "INFO", &format!("title={title}"));
                let window_title = if title.is_empty() {
                    "ONYX RUST — win-host".to_string()
                } else {
                    format!("ONYX RUST — {title}")
                };
                let wide = CoTaskMemPWSTR::from(window_title.as_str());
                unsafe {
                    let _ = WindowsAndMessaging::SetWindowTextW(hwnd, *wide.as_ref().as_pcwstr());
                }
                events.borrow_mut().title = Some(title);
                Ok(())
            }));
        let mut token = 0i64;
        unsafe { webview.add_DocumentTitleChanged(&title_handler, &mut token) }.map_err(
            |error| Failure {
                code: EXIT_FAIL,
                reason: format!("add_DocumentTitleChanged failed ({error})"),
            },
        )?;
        self.title_token = Some(token);

        // اعتراض الطلبات: قرار نقي ثم تنفيذ (مضيّ/403/302).
        let events = self.events.clone();
        let policy = self.policy.clone();
        let environment = self.environment.clone().ok_or_else(|| Failure {
            code: EXIT_FAIL,
            reason: "resource handler before environment".to_string(),
        })?;
        let resource_handler =
            WebResourceRequestedEventHandler::create(Box::new(move |_sender, args| {
                if let Some(args) = args {
                    handle_resource_request(&environment, &policy, &events, &args);
                }
                Ok(())
            }));
        let mut token = 0i64;
        unsafe { webview.add_WebResourceRequested(&resource_handler, &mut token) }.map_err(
            |error| Failure {
                code: EXIT_FAIL,
                reason: format!("add_WebResourceRequested failed ({error})"),
            },
        )?;
        self.resource_token = Some(token);

        // مرشح `*` لكل الأنواع والمصادر: بلا مرشح لا حدث أصلًا.
        // الحديث أولًا (مصادر طلب صريحة: مستند/عامل مشترك/عامل
        // خدمة)؛ القديم مهجور رسميًا ويتصرف خطأ مع iframes،
        // فهو رجوع لruntime أقدم فقط ويُسجَّل كذلك.
        let filter_path = match webview.cast::<ICoreWebView2_22>() {
            Ok(webview22) => unsafe {
                webview22.AddWebResourceRequestedFilterWithRequestSourceKinds(
                    w!("*"),
                    COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL,
                    COREWEBVIEW2_WEB_RESOURCE_REQUEST_SOURCE_KINDS_ALL,
                )
            }
            .map(|()| "with-request-source-kinds (ICoreWebView2_22)"),
            Err(error) => Err(error),
        };
        match filter_path {
            Ok(path) => log("resource-filter", "OK", &format!("filter=* path={path}")),
            Err(modern_error) => {
                unsafe {
                    webview.AddWebResourceRequestedFilter(
                        w!("*"),
                        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL,
                    )
                }
                .map_err(|error| Failure {
                    code: EXIT_FAIL,
                    reason: format!(
                        "add resource filter failed (modern: {modern_error}; legacy: {error})"
                    ),
                })?;
                log(
                    "resource-filter",
                    "OK",
                    &format!("filter=* path=legacy-fallback (modern unavailable: {modern_error})"),
                );
            }
        }
        log(
            "handlers",
            "OK",
            "navigation-completed + title-changed + web-resource-requested",
        );
        Ok(())
    }

    fn show_window(&self) {
        if let Some(hwnd) = self.hwnd {
            unsafe {
                let _ = WindowsAndMessaging::ShowWindow(hwnd, SW_SHOW);
                let _ = Gdi::UpdateWindow(hwnd);
            }
        }
    }

    fn navigate(&self) -> HostResult<()> {
        self.navigate_to(self.args.effective_url())
    }

    fn navigate_to(&self, url: &str) -> HostResult<()> {
        let webview = self.webview.clone().ok_or_else(|| Failure {
            code: EXIT_FAIL,
            reason: "navigate before webview".to_string(),
        })?;
        let wide = CoTaskMemPWSTR::from(url);
        unsafe { webview.Navigate(*wide.as_ref().as_pcwstr()) }.map_err(|error| Failure {
            code: EXIT_FAIL,
            reason: format!("navigate failed ({error}) url={url}"),
        })?;
        log("navigate", "OK", &format!("url={url}"));
        Ok(())
    }

    /// اختبار CI: انتظار NavigationCompleted ضمن المهلة الكلية،
    /// ثم فحص EME الحقيقي ([`Host::run_eme_probe`]).
    /// معيار PASS: اكتمال ناجح لصفحة data: المحلية + اكتمال فحص
    /// EME في سياق آمن وتقريره أنظمة المفاتيح كلها. توفر DRM نفسه
    /// (Widevine/PlayReady مدعوم أم لا) نتيجة تُسجَّل ولا تحجب
    /// PASS: غيابه إجابة صحيحة عن البديل الثاني تقود للبديل
    /// الثالث المعلن، لا فشل كود. عنوان المستند وحجب المورد
    /// الفرعي فحصان مطبوعان `gating=no` كما كانا.
    fn wait_self_test(&mut self, deadline: Instant) -> HostResult<()> {
        let events = self.events.clone();
        wait_until(deadline, move || events.borrow().navigation.is_some()).map_err(|wait| {
            Failure {
                code: EXIT_FAIL,
                reason: match wait {
                    WaitError::Timeout => format!(
                        "navigation-timeout after {}s waiting for NavigationCompleted",
                        self.args.timeout_secs
                    ),
                    WaitError::Quit => "window-closed before NavigationCompleted".to_string(),
                },
            }
        })?;
        let (success, status) = self.events.borrow().navigation.unwrap_or((false, -1));
        if !success {
            return fail(format!(
                "navigation-completed with failure web_error_status={status}"
            ));
        }
        // مهلة قصيرة إضافية ضمن السقف الكلي لوصول العنوان/الحجب.
        let grace_deadline = Instant::now()
            .checked_add(Duration::from_secs(3))
            .map(|grace| grace.min(deadline))
            .unwrap_or(deadline);
        let events = self.events.clone();
        let _ = wait_until(grace_deadline, move || {
            let events = events.borrow();
            events.title.as_deref() == Some(SELF_TEST_TITLE) && events.blocked > 0
        });
        let events = self.events.borrow();
        log(
            "self-test-check",
            "INFO",
            &format!(
                "title={} value={:?} expected={SELF_TEST_TITLE:?} gating=no",
                if events.title.as_deref() == Some(SELF_TEST_TITLE) {
                    "seen"
                } else {
                    "missing"
                },
                events.title,
            ),
        );
        log(
            "self-test-check",
            "INFO",
            &format!(
                "blocked-requests={} host={SELF_TEST_BLOCKED_HOST} gating=no continued-requests={}",
                events.blocked, events.continued
            ),
        );
        drop(events);
        self.run_eme_probe(deadline)?;
        if true || self.args.eme_playback {
            // TEMP-PROBE: تشغيل محمي في CI، يُرتد بعد النتيجة
            // فحص شبكي بمحتوى اختبار رسمي: مهلة موسعة خاصة به
            // فوق مهلة الاختبار الذاتي الحتمي.
            let playback_deadline = Instant::now() + Duration::from_secs(150);
            self.run_eme_playback_probe(playback_deadline)?;
        }
        Ok(())
    }

    /// فحص EME/DRM الحقيقي في الـruntime (بديل DRM الثاني:
    /// قدرة منصة WebView2 كما هي، مجانًا بلا ترخيص مدفوع منا).
    ///
    /// صفحة محلية تُكتب في مجلد مؤقت وتُربط بمضيف افتراضي
    /// `https://onyx-selftest.invalid` (`ICoreWebView2_3`،
    /// DENY_CORS) فيكون أصلها سياقًا آمنًا كما يشترط EME، بلا
    /// شبكة وبلا محتوى محمي وبلا خادم تراخيص. الصفحة تستدعي
    /// `requestMediaKeySystemAccess` لـWidevine وPlayReady
    /// (وClearKey شاهدًا) وتنشئ `MediaKeys` عند القبول، ثم
    /// نقرأ نتيجتها بـ`ExecuteScript` ونحللها ونطبعها حرفيًا.
    ///
    /// بوابة PASS هنا آلية الفحص وحدها: اكتمال + سياق آمن +
    /// تقرير كل أنظمة المفاتيح. «مدعوم/غير مدعوم» نتيجة
    /// مسجلة لا بوابة، وتشغيل محتوى محمي لم يُختبر ولا يُدّعى.
    fn run_eme_probe(&mut self, deadline: Instant) -> HostResult<()> {
        let webview = self.webview.clone().ok_or_else(|| Failure {
            code: EXIT_FAIL,
            reason: "eme-probe before webview".to_string(),
        })?;
        let dir = std::env::temp_dir().join(format!(
            "onyx-rust-win-host-eme-probe-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).map_err(|error| Failure {
            code: EXIT_FAIL,
            reason: format!("eme-probe create folder {} failed ({error})", dir.display()),
        })?;
        std::fs::write(dir.join(EME_PROBE_FILE), eme_probe_page_html()).map_err(|error| {
            Failure {
                code: EXIT_FAIL,
                reason: format!("eme-probe write page failed ({error})"),
            }
        })?;
        self.eme_probe_dir = Some(dir.clone());

        let webview3 = webview.cast::<ICoreWebView2_3>().map_err(|error| Failure {
            code: EXIT_FAIL,
            reason: format!("eme-probe virtual-host-mapping unavailable ({error})"),
        })?;
        let host_wide = CoTaskMemPWSTR::from(EME_PROBE_HOST);
        let folder_string = dir.to_string_lossy().into_owned();
        let folder_wide = CoTaskMemPWSTR::from(folder_string.as_str());
        unsafe {
            webview3.SetVirtualHostNameToFolderMapping(
                *host_wide.as_ref().as_pcwstr(),
                *folder_wide.as_ref().as_pcwstr(),
                COREWEBVIEW2_HOST_RESOURCE_ACCESS_KIND_DENY_CORS,
            )
        }
        .map_err(|error| Failure {
            code: EXIT_FAIL,
            reason: format!("eme-probe SetVirtualHostNameToFolderMapping failed ({error})"),
        })?;
        log(
            "eme-probe",
            "INFO",
            &format!(
                "virtual-host={EME_PROBE_HOST} folder={} access=deny-cors url={EME_PROBE_URL}",
                dir.display()
            ),
        );

        // تصفير أحداث المرحلة الأولى حتى لا تُقرأ نتيجة قديمة.
        {
            let mut events = self.events.borrow_mut();
            events.navigation = None;
            events.title = None;
        }
        self.navigate_to(EME_PROBE_URL)?;
        let events = self.events.clone();
        wait_until(deadline, move || {
            events.borrow().title.as_deref() == Some(EME_PROBE_DONE_TITLE)
        })
        .map_err(|wait| {
            let navigation = self.events.borrow().navigation;
            Failure {
                code: EXIT_FAIL,
                reason: match wait {
                    WaitError::Timeout => format!(
                        "eme-probe-timeout after {}s waiting for {EME_PROBE_DONE_TITLE} navigation={navigation:?}",
                        self.args.timeout_secs
                    ),
                    WaitError::Quit => "window-closed during eme-probe".to_string(),
                },
            }
        })?;

        let (tx, rx) = mpsc::channel::<Result<String, String>>();
        let handler = ExecuteScriptCompletedHandler::create(Box::new(move |error, result| {
            let outcome = match error {
                // الـhandler يسلّم نص نتيجة JSON جاهزًا (String).
                Ok(()) => Ok(result),
                Err(error) => Err(format!("{error}")),
            };
            let _ = tx.send(outcome);
            Ok(())
        }));
        let script = CoTaskMemPWSTR::from("window.__onyxEmeResult || ''");
        unsafe { webview.ExecuteScript(*script.as_ref().as_pcwstr(), &handler) }.map_err(
            |error| Failure {
                code: EXIT_FAIL,
                reason: format!("eme-probe ExecuteScript call failed ({error})"),
            },
        )?;
        let raw =
            wait_channel(&rx, deadline, "eme-probe-execute-script")?.map_err(|reason| Failure {
                code: EXIT_FAIL,
                reason: format!("eme-probe ExecuteScript failed ({reason})"),
            })?;
        let text = decode_execute_script_string(&raw);
        let report = parse_eme_probe_result(&text).map_err(|reason| Failure {
            code: EXIT_FAIL,
            reason: format!("eme-probe result unparsable ({reason}) raw={raw:?}"),
        })?;
        for line in report.summary_lines() {
            log("eme-probe", "INFO", &line);
        }
        if !report.done {
            return fail("eme-probe result not done");
        }
        if report.secure_context != Some(true) {
            return fail(format!(
                "eme-probe secure-context not true ({:?}); virtual-host https origin did not give a secure context",
                report.secure_context
            ));
        }
        for required in ["com.widevine.alpha", "com.microsoft.playready"] {
            if !report
                .systems
                .iter()
                .any(|result| result.key_system == required)
            {
                return fail(format!("eme-probe missing key-system result {required}"));
            }
        }
        log(
            "eme-probe",
            "OK",
            "probe completed; DRM availability above is the recorded result, protected playback not tested",
        );
        Ok(())
    }

    /// فحص تشغيل محمي فعلي (اختياري `--eme-playback`، شبكي):
    /// محتوى اختبار Widevine الرسمي العلني من دروس Shaka
    /// (Sintel + خادم تراخيص no_auth) يُشغَّل بـMSE+EME ويقفز
    /// للجزء المشفر، ثم نفس المحتوى بخادم يرفض بلا مصادقة
    /// فيجب أن يفشل مغلقًا. بوابة PASS هنا التشغيل والفشل
    /// المغلق معًا لأنه فحص مطلوب صراحة، لا فحص توفر. لا
    /// حسابات ولا محتوى تجاري ولا تجاوز حماية.
    fn run_eme_playback_probe(&mut self, deadline: Instant) -> HostResult<()> {
        let webview = self.webview.clone().ok_or_else(|| Failure {
            code: EXIT_FAIL,
            reason: "eme-playback before webview".to_string(),
        })?;
        let dir = self.eme_probe_dir.clone().ok_or_else(|| Failure {
            code: EXIT_FAIL,
            reason: "eme-playback before eme-probe folder".to_string(),
        })?;
        std::fs::write(dir.join(EME_PLAYBACK_FILE), eme_playback_page_html()).map_err(|error| {
            Failure {
                code: EXIT_FAIL,
                reason: format!("eme-playback write page failed ({error})"),
            }
        })?;
        log(
            "eme-playback",
            "INFO",
            &format!("url={EME_PLAYBACK_URL} test-content=official-shaka-widevine-sintel"),
        );
        {
            let mut events = self.events.borrow_mut();
            events.navigation = None;
            events.title = None;
        }
        self.navigate_to(EME_PLAYBACK_URL)?;
        let events = self.events.clone();
        wait_until(deadline, move || {
            events.borrow().title.as_deref() == Some(EME_PLAYBACK_DONE_TITLE)
        })
        .map_err(|wait| Failure {
            code: EXIT_FAIL,
            reason: match wait {
                WaitError::Timeout => "eme-playback-timeout waiting for playback probe".to_string(),
                WaitError::Quit => "window-closed during eme-playback".to_string(),
            },
        })?;
        let (tx, rx) = mpsc::channel::<Result<String, String>>();
        let handler = ExecuteScriptCompletedHandler::create(Box::new(move |error, result| {
            let outcome = match error {
                Ok(()) => Ok(result),
                Err(error) => Err(format!("{error}")),
            };
            let _ = tx.send(outcome);
            Ok(())
        }));
        let script = CoTaskMemPWSTR::from("window.__onyxEmePlaybackResult || ''");
        unsafe { webview.ExecuteScript(*script.as_ref().as_pcwstr(), &handler) }.map_err(
            |error| Failure {
                code: EXIT_FAIL,
                reason: format!("eme-playback ExecuteScript call failed ({error})"),
            },
        )?;
        let raw =
            wait_channel(&rx, deadline, "eme-playback-execute-script")?.map_err(|reason| {
                Failure {
                    code: EXIT_FAIL,
                    reason: format!("eme-playback ExecuteScript failed ({reason})"),
                }
            })?;
        let text = decode_execute_script_string(&raw);
        let report = parse_eme_playback_result(&text).map_err(|reason| Failure {
            code: EXIT_FAIL,
            reason: format!("eme-playback result unparsable ({reason}) raw={raw:?}"),
        })?;
        for line in report.summary_lines() {
            log("eme-playback", "INFO", &line);
        }
        if !report.done {
            return fail("eme-playback result not done");
        }
        if !report.protected_playback_ok() {
            return fail(format!(
                "eme-playback protected playback not proven current-time={:?} frames={:?}->{:?} load-error={:?} error-code={:?}",
                report.play_current_time,
                report.play_frames_early,
                report.play_frames_late,
                report.play_load_error,
                report.play_error_code
            ));
        }
        if !report.fail_closed_ok() {
            return fail(format!(
                "eme-playback fail-closed not proven denied-current-time={:?} frames={:?}->{:?} error-code={:?}",
                report.denied_current_time,
                report.denied_frames_early,
                report.denied_frames_late,
                report.denied_error_code
            ));
        }
        log(
            "eme-playback",
            "OK",
            "protected test content played and decrypted past encrypted segment; denied licence failed closed",
        );
        Ok(())
    }

    /// حلقة رسائل التشغيل العادي حتى إغلاق النافذة.
    fn message_loop(&self) -> HostResult<()> {
        let mut msg = MSG::default();
        loop {
            let result = unsafe { WindowsAndMessaging::GetMessageW(&mut msg, None, 0, 0).0 };
            match result {
                -1 => {
                    let error = unsafe { windows::Win32::Foundation::GetLastError() };
                    return fail(format!("message-loop GetMessage failed ({error:?})"));
                }
                0 => {
                    log("message-loop", "OK", "quit");
                    return Ok(());
                }
                _ => unsafe {
                    let _ = WindowsAndMessaging::TranslateMessage(&msg);
                    WindowsAndMessaging::DispatchMessageW(&msg);
                },
            }
        }
    }

    /// تنظيف بأفضل جهد وبترتيب آمن: فك أحداث، إغلاق تحكم،
    /// إفراغ مرجع WM_SIZE، تدمير نافذة، إسقاط COM، حذف مجلد
    /// اختبار مؤقت. يُستدعى في النجاح والفشل معًا.
    fn cleanup(&mut self) {
        if let Some(webview) = self.webview.take() {
            if self.eme_probe_dir.is_some() {
                if let Ok(webview3) = webview.cast::<ICoreWebView2_3>() {
                    let host_wide = CoTaskMemPWSTR::from(EME_PROBE_HOST);
                    unsafe {
                        let _ = webview3
                            .ClearVirtualHostNameToFolderMapping(*host_wide.as_ref().as_pcwstr());
                    }
                }
            }
            unsafe {
                if let Some(token) = self.navigation_token.take() {
                    let _ = webview.remove_NavigationCompleted(token);
                }
                if let Some(token) = self.title_token.take() {
                    let _ = webview.remove_DocumentTitleChanged(token);
                }
                if let Some(token) = self.resource_token.take() {
                    let _ = webview.remove_WebResourceRequested(token);
                }
            }
            drop(webview);
        }
        if let Some(controller) = self.controller.take() {
            unsafe {
                let _ = controller.Close();
            }
            drop(controller);
        }
        CONTROLLER.with(|slot| *slot.borrow_mut() = None);
        if let Some(hwnd) = self.hwnd.take() {
            unsafe {
                let _ = WindowsAndMessaging::DestroyWindow(hwnd);
            }
        }
        drop(self.environment.take());
        if let Some(dir) = self.eme_probe_dir.take() {
            let removed = std::fs::remove_dir_all(&dir).is_ok();
            log(
                "cleanup",
                "INFO",
                &format!(
                    "eme-probe folder {} {}",
                    dir.display(),
                    if removed { "removed" } else { "left behind" }
                ),
            );
        }
        if self.remove_user_data_dir {
            if let Some(dir) = self.user_data_dir.take() {
                // عمليات المتصفح قد تمسك ملفات لحظيًا بعد الإغلاق؛
                // إعادة قصيرة ثم إعلان ما تبقى، لا فشل للاختبار.
                let mut removed = false;
                for _ in 0..5 {
                    match std::fs::remove_dir_all(&dir) {
                        Ok(()) => {
                            removed = true;
                            break;
                        }
                        Err(_) => std::thread::sleep(Duration::from_millis(200)),
                    }
                }
                log(
                    "cleanup",
                    "INFO",
                    &format!(
                        "self-test user-data {} {}",
                        dir.display(),
                        if removed {
                            "removed"
                        } else {
                            "left behind (still locked)"
                        }
                    ),
                );
            }
        }
    }
}

/// تنفيذ قرار الاعتراض لطلب واحد. لا يرجع خطأ للـcallback:
/// فشل قراءة/ردّ يُسجَّل ويمضي الطلب (أو يبقى بلا ردّ) بدل
/// إسقاط العملية عبر حدود COM.
fn handle_resource_request(
    environment: &ICoreWebView2Environment,
    policy: &BlockPolicy,
    events: &SharedEvents,
    args: &ICoreWebView2WebResourceRequestedEventArgs,
) {
    let request = match unsafe { args.Request() } {
        Ok(request) => request,
        Err(error) => {
            log(
                "resource-requested",
                "FAIL",
                &format!("Request() failed ({error})"),
            );
            return;
        }
    };
    let mut raw_uri = PWSTR::null();
    let url = match unsafe { request.Uri(&mut raw_uri) } {
        Ok(()) => take_pwstr(raw_uri),
        Err(error) => {
            log(
                "resource-requested",
                "FAIL",
                &format!("Uri() failed ({error})"),
            );
            return;
        }
    };
    let mut raw_method = PWSTR::null();
    let method = match unsafe { request.Method(&mut raw_method) } {
        Ok(()) => take_pwstr(raw_method),
        Err(_) => String::new(),
    };
    let mut context = COREWEBVIEW2_WEB_RESOURCE_CONTEXT::default();
    let kind = match unsafe { args.ResourceContext(&mut context) } {
        Ok(()) => ResourceKind::from_context_value(context.0),
        Err(_) => ResourceKind::Other,
    };
    let info = RequestInfo {
        url: url.clone(),
        method,
        kind,
    };
    match policy.decide(&info) {
        Decision::Continue => {
            events.borrow_mut().continued += 1;
        }
        Decision::Block => {
            events.borrow_mut().blocked += 1;
            respond(environment, args, 403, "Blocked", "");
            log(
                "resource-blocked",
                "INFO",
                &format!("kind={} url={url}", kind.as_str()),
            );
        }
        Decision::Redirect(target) => {
            // ترويسة Location لا تقبل CRLF؛ هدف ملوث يُحجب لا يُحقن.
            if target.contains(['\r', '\n']) {
                events.borrow_mut().blocked += 1;
                respond(environment, args, 403, "Blocked", "");
                log(
                    "resource-blocked",
                    "INFO",
                    &format!(
                        "kind={} url={url} reason=redirect-target-with-crlf",
                        kind.as_str()
                    ),
                );
            } else {
                let headers = format!("Location: {target}");
                respond(environment, args, 302, "Found", &headers);
                log(
                    "resource-redirected",
                    "INFO",
                    &format!("kind={} url={url} target={target}", kind.as_str()),
                );
            }
        }
    }
}

/// بناء ردّ مضيف وتعيينه؛ الفشل يُسجَّل فقط.
fn respond(
    environment: &ICoreWebView2Environment,
    args: &ICoreWebView2WebResourceRequestedEventArgs,
    status: i32,
    reason: &str,
    headers: &str,
) {
    let reason_wide = CoTaskMemPWSTR::from(reason);
    let headers_wide = CoTaskMemPWSTR::from(headers);
    // CoTaskMemPWSTR من نص فارغ مؤشر null؛ الواجهة تريد نصًا
    // فارغًا صالحًا لا null، فنمرر حرفيًا فارغًا عندها.
    let headers_pcwstr = if headers.is_empty() {
        w!("")
    } else {
        *headers_wide.as_ref().as_pcwstr()
    };
    let response = unsafe {
        environment.CreateWebResourceResponse(
            None::<&IStream>,
            status,
            *reason_wide.as_ref().as_pcwstr(),
            headers_pcwstr,
        )
    };
    match response {
        Ok(response) => {
            if let Err(error) = unsafe { args.SetResponse(&response) } {
                log(
                    "resource-respond",
                    "FAIL",
                    &format!("SetResponse({status}) failed ({error})"),
                );
            }
        }
        Err(error) => {
            log(
                "resource-respond",
                "FAIL",
                &format!("CreateWebResourceResponse({status}) failed ({error})"),
            );
        }
    }
}

/// مجلد بيانات المستخدم: تجاوز صريح بالبيئة، أو مؤقت معزول
/// للاختبار الذاتي (يُحذف بعده)، أو ملف مضيف ثابت للتشغيل
/// العادي. لا يلمس بيانات متصفح آخر ولا وجهات خارجية.
fn resolve_user_data_dir(args: &Args) -> (PathBuf, bool) {
    if let Ok(explicit) = std::env::var("ONYX_WIN_HOST_USER_DATA") {
        if !explicit.trim().is_empty() {
            return (PathBuf::from(explicit), false);
        }
    }
    match args.mode {
        Mode::SelfTest => (
            std::env::temp_dir().join(format!(
                "onyx-rust-win-host-selftest-{}",
                std::process::id()
            )),
            true,
        ),
        Mode::Run => {
            if let Ok(local_app_data) = std::env::var("LOCALAPPDATA") {
                if !local_app_data.trim().is_empty() {
                    return (
                        PathBuf::from(local_app_data)
                            .join("ONYX RUST")
                            .join("win-host-profile"),
                        false,
                    );
                }
            }
            (
                std::env::temp_dir().join("onyx-rust-win-host-profile"),
                false,
            )
        }
    }
}

/// أخذ PWSTR مملوك من COM وتحويله نصًا وتحريره.
fn take_pwstr(raw: PWSTR) -> String {
    if raw.is_null() {
        String::new()
    } else {
        CoTaskMemPWSTR::from(raw).to_string()
    }
}

/// مستطيل منطقة العميل بلا إزاحة (حدود التحكم داخل النافذة).
fn client_rect(hwnd: HWND) -> RECT {
    let mut rect = RECT::default();
    let _ = unsafe { WindowsAndMessaging::GetClientRect(hwnd, &mut rect) };
    RECT {
        left: 0,
        top: 0,
        right: (rect.right - rect.left).max(0),
        bottom: (rect.bottom - rect.top).max(0),
    }
}

enum WaitError {
    Timeout,
    Quit,
}

/// ضخ رسائل النافذة المتاحة؛ يعيد true إن وصل WM_QUIT.
/// callbacks الـWebView2 تصل كرسائل على هذا الخيط، فالضخ شرط
/// لوصول إكمال البيئة/التحكم/التنقل أصلًا.
fn pump_messages() -> bool {
    let mut msg = MSG::default();
    let mut quit = false;
    while unsafe { WindowsAndMessaging::PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE) }.as_bool() {
        if msg.message == WM_QUIT {
            quit = true;
        } else {
            unsafe {
                let _ = WindowsAndMessaging::TranslateMessage(&msg);
                WindowsAndMessaging::DispatchMessageW(&msg);
            }
        }
    }
    quit
}

/// انتظار شرط مع ضخ رسائل ومهلة صلبة (لا تعليق CI أبدًا).
fn wait_until(deadline: Instant, mut done: impl FnMut() -> bool) -> Result<(), WaitError> {
    loop {
        if done() {
            return Ok(());
        }
        if pump_messages() {
            // قد يكون الشرط تحقق برسالة أخيرة قبل الإغلاق.
            return if done() { Ok(()) } else { Err(WaitError::Quit) };
        }
        if Instant::now() >= deadline {
            return if done() {
                Ok(())
            } else {
                Err(WaitError::Timeout)
            };
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// انتظار نتيجة قناة إكمال COM بمهلة؛ انقطاع القناة فشل معلن.
fn wait_channel<T>(
    rx: &mpsc::Receiver<Result<T, String>>,
    deadline: Instant,
    step: &str,
) -> HostResult<Result<T, String>> {
    let slot: Rc<RefCell<Option<Result<T, String>>>> = Rc::new(RefCell::new(None));
    let slot_poll = slot.clone();
    let received = Cell::new(false);
    let outcome = wait_until(deadline, || {
        if received.get() {
            return true;
        }
        match rx.try_recv() {
            Ok(value) => {
                *slot_poll.borrow_mut() = Some(value);
                received.set(true);
                true
            }
            Err(mpsc::TryRecvError::Empty) => false,
            Err(mpsc::TryRecvError::Disconnected) => {
                *slot_poll.borrow_mut() =
                    Some(Err("completion channel closed without a result".to_string()));
                received.set(true);
                true
            }
        }
    });
    match outcome {
        Ok(()) => Ok(slot
            .borrow_mut()
            .take()
            .unwrap_or_else(|| Err("completion result missing".to_string()))),
        Err(WaitError::Timeout) => fail(format!("{step}-timeout waiting for completion")),
        Err(WaitError::Quit) => fail(format!("window-closed during {step}")),
    }
}

/// معالج نافذة المضيف: تغيير حجم يضبط حدود التحكم، إغلاق يدمر،
/// تدمير ينهي حلقة الرسائل. بلا panic وبلا إمساك RefCell عبر COM.
extern "system" fn window_proc(hwnd: HWND, msg: u32, w_param: WPARAM, l_param: LPARAM) -> LRESULT {
    match msg {
        WM_SIZE => {
            let controller = CONTROLLER.with(|slot| slot.borrow().clone());
            if let Some(controller) = controller {
                unsafe {
                    let _ = controller.SetBounds(client_rect(hwnd));
                }
            }
            LRESULT(0)
        }
        WM_CLOSE => {
            unsafe {
                let _ = WindowsAndMessaging::DestroyWindow(hwnd);
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            unsafe { WindowsAndMessaging::PostQuitMessage(0) };
            LRESULT(0)
        }
        _ => unsafe { WindowsAndMessaging::DefWindowProcW(hwnd, msg, w_param, l_param) },
    }
}
