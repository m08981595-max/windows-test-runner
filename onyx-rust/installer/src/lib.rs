//! ONYX RUST — منطق خطة المثبّت (نقي، بلا تنفيذ ويندوز بعد).
//!
//! التجربة والخطوات توأم Brave كما دُرست من مرجع brave-core
//! (SPEC-AR.md بنود 24-26): ملف setup صغير، نقرة واحدة، نافذة تقدم
//! فقط بلا معالج خيارات، تفضيل تثبيت نظامي مع رجوع هادئ لتثبيت
//! المستخدم عند رفض UAC، اختصارات سطح مكتب وقائمة ابدأ وشريط
//! مهام، فتح المتصفح على أول تشغيل، تحديث تلقائي بمهام مجدولة،
//! وإلغاء تثبيت يحفظ بيانات التصفح افتراضيًا.
//!
//! الهوية كلها لنا: الاسم والمسارات ومفاتيح التسجيل وGUID التطبيق
//! والأيقونة المعتمدة — لا شيء من Brave (لا GUID ولا URL ولا مفتاح).
//! هذا الملف يبني «الخطة» ويختبرها على أي نظام؛ التنفيذ الفعلي على
//! ويندوز خلف بوابة اكتمال المتصفح وإثباته، ولم يُكتب بعد عمدًا.

#![forbid(unsafe_code)]

/// اسم المنتج كما يظهر للمستخدم في كل مكان (SPEC بند 11).
pub const PRODUCT_NAME: &str = "ONYX RUST";
/// اسم الملف التنفيذي للمتصفح (مقابل brave.exe عند الأصل).
pub const BROWSER_EXE: &str = "onyx-rust.exe";
/// اسم ملف الإعداد الداخلي المحفوظ داخل مجلد الإصدار، كما يفعل
/// الأصل بـsetup.exe ليخدم التحديث وإلغاء التثبيت.
pub const SETUP_EXE: &str = "setup.exe";
/// مجلد الشركة/الهوية (مقابل BraveSoftware عند الأصل).
pub const VENDOR_DIR: &str = "ONYX";
/// GUID تطبيقنا الخاص، وُلّد عندنا لهذا المنتج — ليس GUID Brave.
pub const APP_GUID: &str = "{95B18868-0DAE-4E69-B22E-1A75ECE26260}";
/// الأيقونة المعتمدة (SPEC بند 25): تُستعمل كما هي، لا تُلمس ولا
/// تُعاد توليدها من المثبّت. المسار نسبي لجذر brave-rust.
pub const ICON_PATH: &str = "assets/onyx-rust-icon.ico";
/// بصمة الأيقونة المعتمدة وقت كتابة هذا الكود؛ سكربت بناء ويندوز
/// يتحقق منها قبل البناء حتى لا يدخل المثبّت بأيقونة مختلفة صامتًا.
/// أي تغيير مقصود للأيقونة يحدّث هذه البصمة بقرار صريح.
pub const ICON_SHA256: &str =
    "83d438a861c0f85a8c638c5a458a82a6a285f0ecd94d81e0a277e165166a2751";

/// قنوات الإصدار كما عند الأصل: مستقرة وبيتا وتطوير وليلي، كل
/// قناة تثبّت جنب الأخرى في مجلدها الخاص دون أن تلمس بيانات غيرها.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Channel {
    Stable,
    Beta,
    Dev,
    Nightly,
}

impl Channel {
    /// لاحقة مجلد المنتج (مقابل Brave-Browser-Beta إلخ عند الأصل).
    pub fn dir_suffix(self) -> &'static str {
        match self {
            Channel::Stable => "",
            Channel::Beta => "-Beta",
            Channel::Dev => "-Dev",
            Channel::Nightly => "-Nightly",
        }
    }
    /// اسم مجلد المنتج الكامل لهذه القناة.
    pub fn product_dir(self) -> String {
        format!("ONYX-RUST{}", self.dir_suffix())
    }
    /// اسم الاختصار كما يراه المستخدم.
    pub fn shortcut_name(self) -> String {
        match self {
            Channel::Stable => PRODUCT_NAME.to_string(),
            Channel::Beta => format!("{PRODUCT_NAME} Beta"),
            Channel::Dev => format!("{PRODUCT_NAME} Dev"),
            Channel::Nightly => format!("{PRODUCT_NAME} Nightly"),
        }
    }
    /// ProgId لملفات PDF/SVG (مقابل BraveFile عند الأصل،
    /// brave_shell_util.cc: القنوات الأربع لها أسماء مميزة).
    pub fn file_prog_id(self) -> &'static str {
        match self {
            Channel::Stable => "OnyxRustFile",
            Channel::Beta => "OnyxRustBFile",
            Channel::Dev => "OnyxRustDFile",
            Channel::Nightly => "OnyxRustSSFile",
        }
    }
    /// ProgId لصفحات الويب والروابط.
    pub fn html_prog_id(self) -> &'static str {
        match self {
            Channel::Stable => "OnyxRustHTML",
            Channel::Beta => "OnyxRustBHTML",
            Channel::Dev => "OnyxRustDHTML",
            Channel::Nightly => "OnyxRustSSHTML",
        }
    }
}

/// نطاق التثبيت: نظامي لكل المستخدمين أو للمستخدم الحالي فقط،
/// وهما النطاقان اللذان يقدمهما مثبت الأصل.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstallScope {
    System,
    PerUser,
}

/// ما يطلبه ملف التثبيت من صلاحية المسؤول، مقابل وسم Omaha عند
/// الأصل (build/win/omaha/BUILD.gn): النسخة العادية
/// `needsadmin=prefers`، والصامتة `needsadmin=False&silent`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NeedsAdmin {
    /// اطلب UAC؛ إن رُفض أكمل تثبيت مستخدم دون خطأ ودون إزعاج.
    Prefers,
    /// لا تطلب UAC أبدًا (النسخة الصامتة/المؤسسات).
    Never,
    /// تثبيت نظامي صريح (`--system-level`): الرفض خطأ واضح.
    Required,
}

/// نتيجة محاولة رفع الصلاحية على ويندوز.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Elevation {
    Granted,
    Denied,
    NotAttempted,
}

/// حسم النطاق كما يفعل الأصل بالضبط في تجربته: التفضيل لا يعني
/// الإجبار، والرفض لا يعني فشل التثبيت إلا عند الطلب الصريح.
pub fn decide_scope(
    needs_admin: NeedsAdmin,
    elevation: Elevation,
) -> Result<InstallScope, &'static str> {
    match (needs_admin, elevation) {
        (NeedsAdmin::Never, _) => Ok(InstallScope::PerUser),
        (_, Elevation::Granted) => Ok(InstallScope::System),
        (NeedsAdmin::Prefers, Elevation::Denied | Elevation::NotAttempted) => {
            Ok(InstallScope::PerUser)
        }
        (NeedsAdmin::Required, Elevation::Denied | Elevation::NotAttempted) => {
            Err("system-level install requires administrator approval")
        }
    }
}

/// جذور مسارات ويندوز كما تأتي من البيئة وقت التنفيذ؛ هنا نصوص
/// صريحة حتى تُختبر الخطة على لينكس دون ويندوز.
#[derive(Debug, Clone)]
pub struct WindowsRoots {
    /// عادة `C:\Program Files` (أو `(x86)` لبناء 32-bit).
    pub program_files: String,
    /// عادة `C:\Users\<user>\AppData\Local`.
    pub local_app_data: String,
    /// سطح مكتب المستخدم الحالي.
    pub desktop: String,
    /// قائمة ابدأ للمستخدم الحالي (Programs).
    pub start_menu_programs: String,
    /// مجلد تثبيت شريط المهام للمستخدم الحالي.
    pub taskbar_pinned: String,
}

fn join(parts: &[&str]) -> String {
    let mut out = String::new();
    for part in parts {
        let part = part.trim_matches('\\');
        if part.is_empty() {
            continue;
        }
        if !out.is_empty() {
            out.push('\\');
        }
        out.push_str(part);
    }
    out
}

/// كل مسارات التثبيت والبيانات لقناة ونطاق، ببنية الأصل نفسها:
/// `Application\<version>\` للملفات و`User Data\` منفصلة تمامًا
/// حتى لا يلمس التحديث أو إلغاء التثبيت بيانات المستخدم.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstallPaths {
    pub scope: InstallScope,
    pub channel: Channel,
    /// جذر المنتج: `...\ONYX\ONYX-RUST`
    pub product_root: String,
    /// `...\ONYX\ONYX-RUST\Application`
    pub application_dir: String,
    /// `...\ONYX\ONYX-RUST\Application\<version>`
    pub version_dir: String,
    /// `...\ONYX\ONYX-RUST\Application\onyx-rust.exe`
    pub browser_exe: String,
    /// `...\ONYX\ONYX-RUST\Application\<version>\setup.exe`
    pub setup_exe: String,
    /// بيانات المستخدم، دائمًا في LocalAppData حتى في التثبيت
    /// النظامي كما عند الأصل (brave_user_data_dir_win).
    pub user_data_dir: String,
    pub desktop_shortcut: String,
    pub start_menu_shortcut: String,
    pub taskbar_shortcut: String,
}

impl InstallPaths {
    pub fn new(roots: &WindowsRoots, scope: InstallScope, channel: Channel, version: &str) -> Self {
        let base = match scope {
            InstallScope::System => &roots.program_files,
            InstallScope::PerUser => &roots.local_app_data,
        };
        let product_root = join(&[base, VENDOR_DIR, &channel.product_dir()]);
        let application_dir = join(&[&product_root, "Application"]);
        let version_dir = join(&[&application_dir, version]);
        let user_data_dir = join(&[
            &roots.local_app_data,
            VENDOR_DIR,
            &channel.product_dir(),
            "User Data",
        ]);
        let shortcut = format!("{}.lnk", channel.shortcut_name());
        InstallPaths {
            scope,
            channel,
            browser_exe: join(&[&application_dir, BROWSER_EXE]),
            setup_exe: join(&[&version_dir, SETUP_EXE]),
            product_root,
            application_dir,
            version_dir,
            user_data_dir,
            desktop_shortcut: join(&[&roots.desktop, &shortcut]),
            start_menu_shortcut: join(&[&roots.start_menu_programs, &shortcut]),
            taskbar_shortcut: join(&[&roots.taskbar_pinned, &shortcut]),
        }
    }
}

/// مفاتيح التسجيل التي يكتبها المثبّت، ببنية الأصل (Clients/
/// ClientState للتحديث، Uninstall للإزالة، Capabilities للمتصفح
/// الافتراضي) وبأسمائنا وGUID الخاص بنا.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegistryPlan {
    /// HKLM أو HKCU حسب النطاق.
    pub hive: &'static str,
    pub clients_key: String,
    pub client_state_key: String,
    pub uninstall_key: String,
    pub start_menu_internet_key: String,
    pub registered_applications_value: String,
    pub capabilities_key: String,
    pub policies_key: String,
}

impl RegistryPlan {
    pub fn new(scope: InstallScope, channel: Channel) -> Self {
        let hive = match scope {
            InstallScope::System => "HKLM",
            InstallScope::PerUser => "HKCU",
        };
        let product = channel.product_dir();
        RegistryPlan {
            hive,
            clients_key: format!("Software\\{VENDOR_DIR}\\Update\\Clients\\{APP_GUID}"),
            client_state_key: format!("Software\\{VENDOR_DIR}\\Update\\ClientState\\{APP_GUID}"),
            uninstall_key: format!(
                "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\{}",
                channel.shortcut_name()
            ),
            start_menu_internet_key: format!(
                "Software\\Clients\\StartMenuInternet\\{}",
                channel.shortcut_name()
            ),
            registered_applications_value: channel.shortcut_name(),
            capabilities_key: format!("Software\\{VENDOR_DIR}\\{product}\\Capabilities"),
            policies_key: format!("Software\\Policies\\{VENDOR_DIR}\\{product}"),
        }
    }
}

/// ارتباطات الملفات والروابط كما يسجلها الأصل: روابط http/https
/// وصفحات الويب على ProgId الصفحات، وPDF/SVG على ProgId الملفات
/// (brave_shell_util.cc: ShouldUseFileTypeProgId لـ.pdf و.svg فقط).
pub fn associations(channel: Channel) -> Vec<(&'static str, &'static str)> {
    let html = channel.html_prog_id();
    let file = channel.file_prog_id();
    vec![
        ("http", html),
        ("https", html),
        (".htm", html),
        (".html", html),
        (".shtml", html),
        (".xhtml", html),
        (".pdf", file),
        (".svg", file),
    ]
}

/// خطوات التثبيت بترتيب تجربة الأصل. لا توجد خطوة «معالج» ولا
/// خيارات: نقرة، تقدم، فتح المتصفح. أي خطوة إضافية هنا اختلاف
/// عن التوأم يجب أن يُعرض على عبد الله قبل إضافتها (SPEC بند 3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstallStep {
    /// النسخة الصغيرة (stub) تنزّل الحزمة من خدمتنا نحن؛ النسخة
    /// الكاملة (standalone) تتخطى هذه الخطوة.
    DownloadPayload,
    /// التحقق من بصمة الحزمة وتوقيعها قبل أي كتابة.
    VerifyPayload,
    /// فك الأرشيف إلى مجلد الإصدار الجديد دون لمس القديم.
    ExtractToVersionDir,
    /// تسجيل عميل التحديث وحالته (pv/ap/UninstallString).
    RegisterUpdateClient,
    /// اختصارات سطح المكتب وقائمة ابدأ، ومحاولة شريط المهام
    /// بأفضل جهد (ويندوز 11 يقيّد التثبيت البرمجي؛ الفشل هنا
    /// لا يُفشل التثبيت أبدًا).
    CreateShortcuts,
    /// تسجيل القدرات حتى يظهر في اختيار المتصفح الافتراضي؛
    /// الاختيار نفسه يبقى للمستخدم داخل المتصفح/النظام.
    RegisterDefaultBrowserCapabilities,
    /// مهمتا التحديث المجدولتان (Machine/User حسب النطاق).
    ScheduleUpdateTasks,
    /// فتح المتصفح على تجربة أول تشغيل، إلا مع الصامت أو
    /// `--do-not-launch-browser` كما عند الأصل.
    LaunchFirstRun,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstallerVariant {
    /// ملف صغير ينزّل ثم يثبّت (تجربة التحميل الأساسية عند الأصل).
    StubOnline,
    /// حزمة كاملة دون اتصال.
    StandaloneOffline,
    /// صامت بلا UAC وبلا فتح، للمؤسسات والسكربتات.
    Silent,
}

impl InstallerVariant {
    pub fn file_name(self) -> &'static str {
        match self {
            InstallerVariant::StubOnline => "OnyxRustSetup.exe",
            InstallerVariant::StandaloneOffline => "OnyxRustStandaloneSetup.exe",
            InstallerVariant::Silent => "OnyxRustSilentSetup.exe",
        }
    }
    pub fn needs_admin(self) -> NeedsAdmin {
        match self {
            InstallerVariant::StubOnline | InstallerVariant::StandaloneOffline => {
                NeedsAdmin::Prefers
            }
            InstallerVariant::Silent => NeedsAdmin::Never,
        }
    }
    pub fn silent(self) -> bool {
        matches!(self, InstallerVariant::Silent)
    }
}

/// خطة تثبيت كاملة قابلة للعرض والاختبار قبل أي تنفيذ.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstallPlan {
    pub variant: InstallerVariant,
    pub scope: InstallScope,
    pub paths: InstallPaths,
    pub registry: RegistryPlan,
    pub steps: Vec<InstallStep>,
}

pub fn plan_install(
    roots: &WindowsRoots,
    variant: InstallerVariant,
    elevation: Elevation,
    channel: Channel,
    version: &str,
    do_not_launch: bool,
) -> Result<InstallPlan, &'static str> {
    let scope = decide_scope(variant.needs_admin(), elevation)?;
    let mut steps = Vec::new();
    if matches!(variant, InstallerVariant::StubOnline) {
        steps.push(InstallStep::DownloadPayload);
    }
    steps.push(InstallStep::VerifyPayload);
    steps.push(InstallStep::ExtractToVersionDir);
    steps.push(InstallStep::RegisterUpdateClient);
    steps.push(InstallStep::CreateShortcuts);
    steps.push(InstallStep::RegisterDefaultBrowserCapabilities);
    steps.push(InstallStep::ScheduleUpdateTasks);
    if !variant.silent() && !do_not_launch {
        steps.push(InstallStep::LaunchFirstRun);
    }
    Ok(InstallPlan {
        variant,
        scope,
        paths: InstallPaths::new(roots, scope, channel, version),
        registry: RegistryPlan::new(scope, channel),
        steps,
    })
}

/// خطة التحديث: مهمة مجدولة تتحقق دوريًا، تحديث تفاضلي إن وُجد
/// أرشيف الإصدار السابق (brave_setup_util: FindArchiveToPatch)
/// وإلا كامل، والإصدار الجديد جنب القديم حتى ينجح ثم يُنظَّف
/// القديم. بيانات المستخدم لا تُلمس في أي حال.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpdateKind {
    Delta,
    Full,
}

pub fn plan_update(previous_archive_available: bool, force_full: bool) -> UpdateKind {
    if previous_archive_available && !force_full {
        UpdateKind::Delta
    } else {
        UpdateKind::Full
    }
}

/// أسماء مهام التحديث المجدولة (مقابل BraveSoftwareUpdateTaskMachine/
/// User عند الأصل، updater/win_constants).
pub fn update_task_name(scope: InstallScope) -> &'static str {
    match scope {
        InstallScope::System => "OnyxRustUpdateTaskMachine",
        InstallScope::PerUser => "OnyxRustUpdateTaskUser",
    }
}

/// خطة إلغاء التثبيت كما عند الأصل: حوار تأكيد فيه خيار «حذف
/// بيانات التصفح أيضًا» غير مفعّل افتراضيًا، فتبقى البيانات إن
/// أعاد التثبيت. لا صفحة استبيان لنا بعد — عند الأصل توجد،
/// ومقابلها عندنا ينتظر خدمتنا الخاصة، فلا ننسخ رابط Brave.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UninstallPlan {
    pub remove_application: bool,
    pub remove_shortcuts: bool,
    pub remove_registry: bool,
    pub remove_update_tasks: bool,
    /// إيقاف/إزالة خدماتنا المقابلة (VPN مثلًا) إن وُجدت، كما
    /// يزيل الأصل خدمة WireGuard عنده (install_worker.cc).
    pub remove_own_services: bool,
    pub delete_user_data: bool,
    pub post_uninstall_url: Option<&'static str>,
}

pub fn plan_uninstall(delete_browsing_data_checked: bool) -> UninstallPlan {
    UninstallPlan {
        remove_application: true,
        remove_shortcuts: true,
        remove_registry: true,
        remove_update_tasks: true,
        remove_own_services: true,
        delete_user_data: delete_browsing_data_checked,
        post_uninstall_url: None,
    }
}

/// وسائط سطر أوامر setup كما عند الأصل في معناها، بأسماء واضحة.
/// المجهول خطأ صريح لا تجاهل صامت.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SetupArgs {
    pub silent: bool,
    pub system_level: bool,
    pub do_not_launch_browser: bool,
    pub uninstall: bool,
    pub force_uninstall: bool,
    pub delete_profile: bool,
    pub verbose_logging: bool,
    pub check_for_update: bool,
    pub previous_version: Option<String>,
}

pub fn parse_args<I, S>(args: I) -> Result<SetupArgs, String>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let mut out = SetupArgs::default();
    for arg in args {
        let arg = arg.as_ref();
        match arg {
            "--silent" => out.silent = true,
            "--system-level" => out.system_level = true,
            "--do-not-launch-browser" => out.do_not_launch_browser = true,
            "--uninstall" => out.uninstall = true,
            "--force-uninstall" => {
                out.uninstall = true;
                out.force_uninstall = true;
            }
            "--delete-profile" => out.delete_profile = true,
            "--verbose-logging" => out.verbose_logging = true,
            "--check-for-update" => out.check_for_update = true,
            _ => {
                if let Some(v) = arg.strip_prefix("--previous-version=") {
                    if v.is_empty() {
                        return Err("--previous-version requires a value".to_string());
                    }
                    out.previous_version = Some(v.to_string());
                } else {
                    return Err(format!("unknown argument: {arg}"));
                }
            }
        }
    }
    if out.delete_profile && !out.uninstall {
        return Err("--delete-profile is only valid with --uninstall".to_string());
    }
    Ok(out)
}

/// وصف حزمة الإصدار التي يستهلكها المثبّت وقت بناء ويندوز.
/// التحقق هنا نقي؛ قراءة JSON الفعلية في سكربت البناء.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PayloadManifest {
    pub version: String,
    pub channel: Channel,
    pub archive_sha256: String,
    pub files: Vec<String>,
}

pub fn validate_payload(m: &PayloadManifest) -> Result<(), &'static str> {
    let parts: Vec<&str> = m.version.split('.').collect();
    if parts.len() != 4
        || parts
            .iter()
            .any(|p| p.is_empty() || !p.bytes().all(|b| b.is_ascii_digit()))
    {
        return Err("version must be four numeric components");
    }
    if m.archive_sha256.len() != 64
        || !m.archive_sha256.bytes().all(|b| b.is_ascii_hexdigit())
    {
        return Err("archive_sha256 must be 64 hex characters");
    }
    if !m.files.iter().any(|f| f == BROWSER_EXE) {
        return Err("payload must contain the browser executable");
    }
    if !m.files.iter().any(|f| f == SETUP_EXE) {
        return Err("payload must contain setup.exe for update/uninstall");
    }
    // مسارات الحزمة نسبية داخل مجلد الإصدار فقط: لا مطلق ولا صعود
    // بمجلدات، حتى لا يكتب فك الأرشيف خارج مجلد التثبيت.
    for f in &m.files {
        if f.is_empty()
            || f.starts_with(['\\', '/'])
            || f.as_bytes().get(1) == Some(&b':')
            || f.split(['\\', '/']).any(|part| part == "..")
        {
            return Err("payload file paths must be relative and stay inside the version dir");
        }
    }
    Ok(())
}
