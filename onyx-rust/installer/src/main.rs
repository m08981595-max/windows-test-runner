//! نقطة دخول setup التجريبية: تعرض الخطة فقط.
//!
//! التنفيذ الفعلي على ويندوز (رفع صلاحية، فك أرشيف، تسجيل،
//! اختصارات) لا يوجد في هذا البناء عمدًا: بوابته اكتمال المتصفح
//! وإثباته ثم بناء Windows وفحصه (SPEC-AR.md بنود 24-26).
//! أي طلب تنفيذ هنا يُرفض صراحة حتى لا يُسلَّم مثبت قبل وقته.

use onyx_rust_installer::*;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--execute") {
        eprintln!(
            "REFUSED: real installation is gated on the completed, proven \
             Windows browser build (SPEC clauses 24-26). Plan only."
        );
        std::process::exit(2);
    }
    let parsed = match parse_args(args.iter()) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("error: {e}");
            std::process::exit(2);
        }
    };
    let roots = WindowsRoots {
        program_files: r"C:\Program Files".to_string(),
        local_app_data: r"C:\Users\<user>\AppData\Local".to_string(),
        desktop: r"C:\Users\<user>\Desktop".to_string(),
        start_menu_programs:
            r"C:\Users\<user>\AppData\Roaming\Microsoft\Windows\Start Menu\Programs".to_string(),
        taskbar_pinned:
            r"C:\Users\<user>\AppData\Roaming\Microsoft\Internet Explorer\Quick Launch\User Pinned\TaskBar"
                .to_string(),
    };
    let variant = if parsed.silent {
        InstallerVariant::Silent
    } else {
        InstallerVariant::StubOnline
    };
    // عرض الخطة بافتراض رفض UAC ليرى القارئ مسار الرجوع الهادئ،
    // وهو المسار الذي يجب ألا يفشل أبدًا في التجربة الحقيقية.
    let plan = plan_install(
        &roots,
        variant,
        Elevation::Denied,
        Channel::Stable,
        "0.1.0.0",
        parsed.do_not_launch_browser,
    )
    .expect("prefers/never scope decision cannot fail");
    println!("{PRODUCT_NAME} installer plan (dry-run, nothing installed)");
    println!("variant : {}", plan.variant.file_name());
    println!("scope   : {:?}", plan.scope);
    println!("exe     : {}", plan.paths.browser_exe);
    println!("setup   : {}", plan.paths.setup_exe);
    println!(
        "data    : {} (preserved on update/uninstall)",
        plan.paths.user_data_dir
    );
    println!("desktop : {}", plan.paths.desktop_shortcut);
    println!("start   : {}", plan.paths.start_menu_shortcut);
    println!("taskbar : {} (best effort)", plan.paths.taskbar_shortcut);
    println!(
        "registry: {}\\{}",
        plan.registry.hive, plan.registry.uninstall_key
    );
    println!("update  : task {}", update_task_name(plan.scope));
    println!("steps   : {:?}", plan.steps);
    if parsed.uninstall {
        println!("uninstall: {:?}", plan_uninstall(parsed.delete_profile));
    }
}
