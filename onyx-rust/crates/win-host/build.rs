//! نسخ `WebView2Loader.dll` بجانب الثنائي عند البناء لهدف ويندوز.
//!
//! الثنائي يستورد الـloader ديناميكيًا (ربط `webview2-com-sys`
//! لا يثبّته static)، وبدون DLL بجانب الـexe لا يبدأ أصلًا —
//! فيفشل `--self-test` في CI قبل أي سطر من كودنا. الـDLL يأتي
//! مع كريت `webview2-com-sys` المثبت (=0.39.1) في كاش Cargo؛
//! ننسخه إلى مجلد الملف الشخصي (مكان الـexe) وإلى `deps/`
//! احتياطًا لأي مشغّل اختبار. الفشل تحذير لا خطأ بناء: بيئات
//! vendoring قد تضع الـDLL بطريقتها، وREADME يوثق النسخ اليدوي.
//! على غير ويندوز لا شيء يحدث.

use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let arch_dir = match std::env::var("CARGO_CFG_TARGET_ARCH").as_deref() {
        Ok("x86_64") => "x64",
        Ok("x86") => "x86",
        Ok("aarch64") => "arm64",
        other => {
            println!("cargo:warning=win-host: unsupported arch {other:?}; copy WebView2Loader.dll manually");
            return;
        }
    };
    let Some(dll) = find_loader_dll(arch_dir) else {
        println!(
            "cargo:warning=win-host: WebView2Loader.dll not found in cargo registry cache; \
             copy it next to onyx-rust-win-host.exe manually (see crates/win-host/README-AR.md)"
        );
        return;
    };
    // OUT_DIR تحت target/[triple/]<profile>/build/... بعمق يختلف
    // بين إصدارات Cargo؛ مجلد الملف الشخصي هو أب أقرب سلف اسمه
    // "build" صعودًا من OUT_DIR.
    let Ok(out_dir) = std::env::var("OUT_DIR") else {
        return;
    };
    let out_dir = PathBuf::from(out_dir);
    let Some(profile_dir) = out_dir
        .ancestors()
        .find(|ancestor| ancestor.file_name().is_some_and(|name| name == "build"))
        .and_then(|build_dir| build_dir.parent().map(PathBuf::from))
    else {
        return;
    };
    for dest_dir in [profile_dir.clone(), profile_dir.join("deps")] {
        if dest_dir.is_dir() {
            let dest = dest_dir.join("WebView2Loader.dll");
            if let Err(error) = std::fs::copy(&dll, &dest) {
                println!(
                    "cargo:warning=win-host: copy {} -> {} failed ({error})",
                    dll.display(),
                    dest.display()
                );
            }
        }
    }
}

/// البحث في كاش سجل Cargo عن DLL الكريت المثبت حرفيًا.
fn find_loader_dll(arch_dir: &str) -> Option<PathBuf> {
    let cargo_home = std::env::var_os("CARGO_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".cargo")))
        .or_else(|| {
            std::env::var_os("USERPROFILE").map(|home| PathBuf::from(home).join(".cargo"))
        })?;
    let registry_src = cargo_home.join("registry").join("src");
    for index in std::fs::read_dir(&registry_src).ok()?.flatten() {
        let candidate = index
            .path()
            .join("webview2-com-sys-0.39.1")
            .join(arch_dir)
            .join("WebView2Loader.dll");
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}
