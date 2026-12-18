//! اختبارات إنهاء عملية معزولة (SPEC بند 20): كل حالة تُطلق في
//! عملية فرعية وتُفحص إشارتها/رمز خروجها، فلا يُقتل مشغل
//! الاختبارات الرئيسي أبدًا.
//!
//! بناء الإنتاج release فيه `panic = "abort"`، فالمتوقع إشارة
//! SIGABRT (6) على Unix كما إيقاف NOTREACHED/CHECK الأصلي.
//! بناء debug يبقى unwind لأغراض التطوير، فالمتوقع رمز 101
//! الخاص بـpanic في Rust؛ التطابق مع الأصل يُحسم ببناء الإنتاج.

#![forbid(unsafe_code)]

use std::process::{Command, Output};

fn run(case: &str) -> Output {
    Command::new(env!("CARGO_BIN_EXE_onyx-rust-panic-abort-test"))
        .arg(case)
        .output()
        .expect("spawn panic-abort-test child")
}

fn assert_immediate_termination(case: &str, expected_stderr: &str) {
    let output = run(case);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains(expected_stderr),
        "case {case}: stderr {stderr:?} must contain {expected_stderr:?}"
    );
    assert!(!output.status.success(), "case {case} must not succeed");
    if cfg!(debug_assertions) {
        // debug: unwind تطويري، رمز panic القياسي.
        assert_eq!(output.status.code(), Some(101), "case {case}");
    } else {
        // release/إنتاج: إيقاف فوري كامل، لا رمز خروج عادي.
        #[cfg(unix)]
        {
            use std::os::unix::process::ExitStatusExt;
            assert_eq!(
                output.status.signal(),
                Some(6),
                "case {case} must die by SIGABRT, got {:?}",
                output.status
            );
        }
        #[cfg(not(unix))]
        assert_ne!(output.status.code(), Some(101), "case {case}");
    }
}

#[test]
fn shields_unknown_string_terminates_process() {
    assert_immediate_termination("shields-unknown", "NOTREACHED");
}

#[test]
fn vpn_unknown_env_terminates_process() {
    assert_immediate_termination("vpn-unknown-env", "All env handled above.");
}

#[test]
fn vpn_support_type_terminates_process() {
    assert_immediate_termination("vpn-support", "NOTREACHED");
}

#[test]
fn vpn_invalid_url_check_terminates_process_first() {
    assert_immediate_termination("vpn-invalid-url", "CHECK failed");
}

#[test]
fn production_termination_cannot_be_caught() {
    // بند 20: لا إيقاف عادي قابل للالتقاط في بناء الإنتاج.
    let output = run("shields-unknown-caught");
    if cfg!(debug_assertions) {
        // debug التطويري unwind: يُلتقط فعلًا، رمز 3 من الأداة.
        assert_eq!(output.status.code(), Some(3));
        assert_eq!(String::from_utf8_lossy(&output.stdout).trim(), "caught");
    } else {
        // release: catch_unwind لا ينقذ العملية؛ SIGABRT كما الأصل.
        #[cfg(unix)]
        {
            use std::os::unix::process::ExitStatusExt;
            assert_eq!(output.status.signal(), Some(6), "got {:?}", output.status);
        }
        #[cfg(not(unix))]
        assert_ne!(output.status.code(), Some(3));
        assert!(!String::from_utf8_lossy(&output.stdout).contains("caught"));
    }
}

#[test]
fn ordinary_error_is_handled_not_terminated() {
    // بند 20: لا تعميم على الأخطاء العادية التي يعالجها الأصل
    // بقيمة مرجعة.
    let output = run("ordinary-error");
    assert!(output.status.success(), "ordinary error must not terminate");
    assert_eq!(String::from_utf8_lossy(&output.stdout).trim(), "handled");
}

#[test]
fn valid_inputs_exit_normally() {
    let output = run("ok");
    assert!(output.status.success(), "valid use must not terminate");
    assert_eq!(String::from_utf8_lossy(&output.stdout).trim(), "ok");
}

#[test]
fn passwords_missing_invalid_url_contract_terminates_process() {
    // عقد إبقاء passwords-core (بند 20): debug عند
    // debug_assert المقابل لـDCHECK (traits.cc:89)،
    // وrelease عند expect المقابل لـ.value() (:90).
    if cfg!(debug_assertions) {
        assert_immediate_termination("passwords-missing-invalid-url", "invalid_url.is_some()");
    } else {
        assert_immediate_termination("passwords-missing-invalid-url", "invalid_url.has_value()");
    }
}

#[test]
fn permissions_zero_lifetime_no_monitor_contract_terminates_process() {
    // عقد إبقاء permissions (بند 20): debug عند
    // debug_assert المقابل لـDCHECK
    // (permission_lifetime_manager.cc:135)، وrelease عند
    // expect المقابل لفك المؤشر بلا فحص (:137-138).
    if cfg!(debug_assertions) {
        assert_immediate_termination(
            "permissions-zero-lifetime-no-monitor",
            "permission_origin_lifetime_monitor.is_some()",
        );
    } else {
        assert_immediate_termination(
            "permissions-zero-lifetime-no-monitor",
            "DCHECK(permission_origin_lifetime_monitor_)",
        );
    }
}

#[test]
fn security_check_branches_terminate_process() {
    // مواضع CHECK الخمسة في SafeBuiltins (security).
    assert_immediate_termination("security-check-save-impl", "Object");
    assert_immediate_termination("security-check-load", "Function");
    assert_immediate_termination("security-check-apply", "info.length == 5");
    assert_immediate_termination("security-check-apply-has-property", "is_true(has)");
    assert_immediate_termination("security-check-save", "length == 2");
}

#[test]
fn permissions_check_branches_terminate_process() {
    // مواضع CHECK الثلاثة في سياق حسابات المحفظة
    // (permissions).
    assert_immediate_termination("permissions-check-account-id", "CHECK(account_id)");
    assert_immediate_termination(
        "permissions-check-empty-unique-key",
        "CHECK(!unique_key.empty())",
    );
    assert_immediate_termination("permissions-check-unique-key", "CHECK(unique_key)");
}

fn assert_cannot_be_caught(case: &str) {
    // بند 20: لا إيقاف عادي قابل للالتقاط في بناء الإنتاج،
    // لعقد إبقاء ولموضع CHECK على السواء.
    let output = run(case);
    if cfg!(debug_assertions) {
        assert_eq!(output.status.code(), Some(3), "case {case}");
        assert_eq!(String::from_utf8_lossy(&output.stdout).trim(), "caught");
    } else {
        #[cfg(unix)]
        {
            use std::os::unix::process::ExitStatusExt;
            assert_eq!(
                output.status.signal(),
                Some(6),
                "case {case} must die by SIGABRT, got {:?}",
                output.status
            );
        }
        #[cfg(not(unix))]
        assert_ne!(output.status.code(), Some(3), "case {case}");
        assert!(!String::from_utf8_lossy(&output.stdout).contains("caught"));
    }
}

#[test]
fn contract_and_check_termination_cannot_be_caught() {
    assert_cannot_be_caught("passwords-missing-invalid-url-caught");
    assert_cannot_be_caught("permissions-zero-lifetime-no-monitor-caught");
    assert_cannot_be_caught("security-check-save-caught");
    assert_cannot_be_caught("permissions-check-account-id-caught");
}

#[test]
fn negative_controls_exit_normally() {
    // ضوابط سلبية: مدخلات صالحة وأخطاء عادية يعالجها
    // الأصل بقيم مرجعة لا تنهي العملية في أي بناء.
    for (case, expected) in [
        ("passwords-ordinary-error", "handled"),
        ("permissions-ordinary-error", "handled"),
        ("security-ok", "ok"),
    ] {
        let output = run(case);
        assert!(output.status.success(), "case {case} must not terminate");
        assert_eq!(
            String::from_utf8_lossy(&output.stdout).trim(),
            expected,
            "case {case}"
        );
    }
}
