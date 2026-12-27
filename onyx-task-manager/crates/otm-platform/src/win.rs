//! Real Windows implementations. Compiled only on `cfg(windows)`.
//! Every failure is returned with its Win32 cause; nothing is faked.

use std::collections::HashMap;
use std::ffi::c_void;
use std::path::Path;
use std::ptr;

use otm_core::rules::PriorityClass;
use otm_core::{Availability, GpuInfo};

use windows::core::{BOOL, PCWSTR, PWSTR};
use windows::Win32::Foundation::{
    CloseHandle, GetLastError, SetLastError, HANDLE, HWND, LPARAM, WPARAM,
};
use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, IDXGIFactory1};
use windows::Win32::Security::{
    GetTokenInformation, TokenElevation, SECURITY_ATTRIBUTES, TOKEN_ELEVATION, TOKEN_QUERY,
};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JobObjectCpuRateControlInformation,
    JobObjectExtendedLimitInformation, QueryInformationJobObject, SetInformationJobObject,
    JOBOBJECT_CPU_RATE_CONTROL_INFORMATION, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
    JOB_OBJECT_CPU_RATE_CONTROL_ENABLE, JOB_OBJECT_CPU_RATE_CONTROL_HARD_CAP,
    JOB_OBJECT_LIMIT_PROCESS_MEMORY,
};
use windows::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegEnumValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
    HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_CREATE_SUB_KEY, KEY_READ, KEY_SET_VALUE,
    REG_BINARY, REG_EXPAND_SZ, REG_OPTION_NON_VOLATILE, REG_SAM_FLAGS, REG_SZ, REG_VALUE_TYPE,
};
use windows::Win32::System::RemoteDesktop::{
    ProcessIdToSessionId, WTSEnumerateSessionsW, WTSFreeMemory, WTSQuerySessionInformationW,
    WTSUserName, WTS_SESSION_INFOW,
};
use windows::Win32::System::Services::{
    CloseServiceHandle, ControlService, EnumServicesStatusExW, OpenSCManagerW, OpenServiceW,
    QueryServiceConfigW, StartServiceW, ENUM_SERVICE_STATUS_PROCESSW, QUERY_SERVICE_CONFIGW,
    SC_ENUM_PROCESS_INFO, SC_HANDLE, SC_MANAGER_CONNECT, SC_MANAGER_ENUMERATE_SERVICE,
    SERVICE_CONTROL_STOP, SERVICE_QUERY_CONFIG, SERVICE_QUERY_STATUS, SERVICE_START,
    SERVICE_STATE_ALL, SERVICE_STATUS, SERVICE_STOP, SERVICE_WIN32,
};
use windows::Win32::System::Threading::{
    CreateProcessW, GetCurrentProcess, GetCurrentProcessId, GetPriorityClass,
    GetProcessAffinityMask, GetProcessHandleCount, OpenProcess, OpenProcessToken, ResumeThread,
    SetPriorityClass, SetProcessAffinityMask, TerminateProcess, CREATE_SUSPENDED,
    PROCESS_CREATION_FLAGS, PROCESS_INFORMATION, PROCESS_QUERY_LIMITED_INFORMATION,
    PROCESS_SET_INFORMATION, PROCESS_SET_QUOTA, PROCESS_SUSPEND_RESUME, PROCESS_TERMINATE,
    STARTUPINFOW,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    RegisterHotKey, UnregisterHotKey, HOT_KEY_MODIFIERS,
};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, FindWindowW, GetMessageW, GetWindowLongPtrW, GetWindowThreadProcessId,
    IsWindowVisible, PostMessageW, SetWindowLongPtrW, SetWindowPos, GWL_EXSTYLE, HWND_NOTOPMOST,
    HWND_TOPMOST, MSG, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SW_SHOWNORMAL, WM_CLOSE, WM_HOTKEY,
    WS_EX_LAYERED, WS_EX_TRANSPARENT,
};

use crate::{
    describe_win32_error, err, priority_to_windows_value, service_start_type_str,
    service_state_str, session_state_str, windows_value_to_priority, JobHandle, JobLimits, PResult,
    PlatformError, ServiceInfo, StartupEntry, UserSession,
};

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

unsafe fn pwstr_to_string(p: PWSTR) -> String {
    if p.is_null() {
        return String::new();
    }
    let mut len = 0usize;
    while *p.0.add(len) != 0 {
        len += 1;
    }
    String::from_utf16_lossy(std::slice::from_raw_parts(p.0, len))
}

/// Extract the Win32 code from a windows-crate error and describe it.
fn win_err(context: &str, e: &windows::core::Error) -> PlatformError {
    let hr = e.code().0 as u32;
    // HRESULT_FROM_WIN32 packs the code in the low 16 bits with facility 7.
    let code = if (hr >> 16) & 0x7ff == 7 {
        hr & 0xffff
    } else {
        hr
    };
    PlatformError(format!("{context}: {}", describe_win32_error(code)))
}

fn last_err(context: &str) -> PlatformError {
    let code = unsafe { GetLastError() }.0;
    PlatformError(format!("{context}: {}", describe_win32_error(code)))
}

/// RAII wrapper so process/token handles are always closed.
struct OwnedHandle(HANDLE);
impl Drop for OwnedHandle {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }
}

struct OwnedScHandle(SC_HANDLE);
impl Drop for OwnedScHandle {
    fn drop(&mut self) {
        if !self.0 .0.is_null() {
            unsafe {
                let _ = CloseServiceHandle(self.0);
            }
        }
    }
}

fn open_process(
    access: windows::Win32::System::Threading::PROCESS_ACCESS_RIGHTS,
    pid: u32,
    name: &str,
    action: &str,
) -> PResult<OwnedHandle> {
    match unsafe { OpenProcess(access, false, pid) } {
        Ok(h) => Ok(OwnedHandle(h)),
        Err(e) => Err(win_err(
            &format!("cannot open '{name}' (PID {pid}) to {action}"),
            &e,
        )),
    }
}

// ---------------------------------------------------------------------------
// Process actions
// ---------------------------------------------------------------------------

pub fn terminate_process(pid: u32, name: &str) -> PResult<()> {
    let h = open_process(PROCESS_TERMINATE, pid, name, "terminate it")?;
    unsafe { TerminateProcess(h.0, 1) }
        .map_err(|e| win_err(&format!("cannot terminate '{name}' (PID {pid})"), &e))
}

struct EnumCtx {
    pid: u32,
    windows: Vec<isize>,
}

unsafe extern "system" fn enum_windows_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let ctx = &mut *(lparam.0 as *mut EnumCtx);
    let mut wpid: u32 = 0;
    GetWindowThreadProcessId(hwnd, Some(&mut wpid));
    if wpid == ctx.pid && IsWindowVisible(hwnd).0 != 0 {
        ctx.windows.push(hwnd.0 as isize);
    }
    BOOL(1) // keep enumerating
}

pub fn request_graceful_close(pid: u32) -> PResult<usize> {
    let mut ctx = EnumCtx {
        pid,
        windows: Vec::new(),
    };
    unsafe {
        // EnumWindows returns Err when the callback stops enumeration; ours
        // never does, so an error here is a real failure only if we found
        // nothing at all.
        let r = EnumWindows(
            Some(enum_windows_proc),
            LPARAM(&mut ctx as *mut EnumCtx as isize),
        );
        if r.is_err() && ctx.windows.is_empty() {
            return Err(last_err(&format!("cannot enumerate windows for PID {pid}")));
        }
    }
    let mut posted = 0usize;
    let mut last_failure: Option<PlatformError> = None;
    for raw in &ctx.windows {
        let hwnd = HWND(*raw as *mut c_void);
        match unsafe { PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0)) } {
            Ok(()) => posted += 1,
            Err(e) => {
                last_failure = Some(win_err(
                    &format!("cannot post WM_CLOSE to a window of PID {pid}"),
                    &e,
                ))
            }
        }
    }
    if posted == 0 && !ctx.windows.is_empty() {
        if let Some(e) = last_failure {
            return Err(e);
        }
    }
    Ok(posted)
}

pub fn set_priority(pid: u32, name: &str, class: PriorityClass) -> PResult<String> {
    let h = open_process(
        PROCESS_SET_INFORMATION | PROCESS_QUERY_LIMITED_INFORMATION,
        pid,
        name,
        "change its priority",
    )?;
    let previous_raw = unsafe { GetPriorityClass(h.0) };
    let previous = match windows_value_to_priority(previous_raw) {
        Some(p) => p.as_str().to_string(),
        None => format!("unknown (0x{previous_raw:x})"),
    };
    unsafe {
        SetPriorityClass(
            h.0,
            PROCESS_CREATION_FLAGS(priority_to_windows_value(class)),
        )
    }
    .map_err(|e| {
        win_err(
            &format!(
                "cannot set priority of '{name}' (PID {pid}) to {}",
                class.as_str()
            ),
            &e,
        )
    })?;
    Ok(previous)
}

pub fn get_priority(pid: u32) -> PResult<PriorityClass> {
    let h = open_process(
        PROCESS_QUERY_LIMITED_INFORMATION,
        pid,
        "",
        "read its priority",
    )?;
    let raw = unsafe { GetPriorityClass(h.0) };
    if raw == 0 {
        return Err(last_err(&format!("cannot read priority of PID {pid}")));
    }
    match windows_value_to_priority(raw) {
        Some(p) => Ok(p),
        None => err(format!(
            "PID {pid} reports priority class value 0x{raw:x}, which is not one of the six known classes"
        )),
    }
}

pub fn set_affinity(pid: u32, name: &str, mask: u64) -> PResult<u64> {
    let h = open_process(
        PROCESS_SET_INFORMATION | PROCESS_QUERY_LIMITED_INFORMATION,
        pid,
        name,
        "change its CPU affinity",
    )?;
    let mut previous: usize = 0;
    let mut system_mask: usize = 0;
    unsafe { GetProcessAffinityMask(h.0, &mut previous, &mut system_mask) }.map_err(|e| {
        win_err(
            &format!("cannot read current affinity of '{name}' (PID {pid})"),
            &e,
        )
    })?;
    unsafe { SetProcessAffinityMask(h.0, mask as usize) }.map_err(|e| {
        win_err(
            &format!("cannot set affinity of '{name}' (PID {pid}) to mask 0x{mask:x}"),
            &e,
        )
    })?;
    Ok(previous as u64)
}

pub fn get_affinity(pid: u32) -> PResult<u64> {
    let h = open_process(
        PROCESS_QUERY_LIMITED_INFORMATION,
        pid,
        "",
        "read its CPU affinity",
    )?;
    let mut mask: usize = 0;
    let mut system_mask: usize = 0;
    unsafe { GetProcessAffinityMask(h.0, &mut mask, &mut system_mask) }
        .map_err(|e| win_err(&format!("cannot read affinity of PID {pid}"), &e))?;
    Ok(mask as u64)
}

// NtSuspendProcess / NtResumeProcess are ntdll exports (the same mechanism
// Process Explorer uses); declared directly to avoid depending on a crate
// binding for an undocumented-but-stable API.
#[link(name = "ntdll")]
extern "system" {
    fn NtSuspendProcess(process_handle: HANDLE) -> i32;
    fn NtResumeProcess(process_handle: HANDLE) -> i32;
}

fn nt_status_err(context: &str, status: i32) -> PlatformError {
    let meaning = match status as u32 {
        0xC000_0022 => "access denied (protected process or insufficient rights)",
        0xC000_0008 => "invalid handle (the process may have already exited)",
        0xC000_0005 => "access violation",
        _ => "NTSTATUS failure",
    };
    PlatformError(format!(
        "{context}: {meaning} (NTSTATUS 0x{:08x})",
        status as u32
    ))
}

pub fn suspend_process(pid: u32, name: &str) -> PResult<()> {
    let h = open_process(PROCESS_SUSPEND_RESUME, pid, name, "suspend it")?;
    let status = unsafe { NtSuspendProcess(h.0) };
    if status < 0 {
        return Err(nt_status_err(
            &format!("cannot suspend '{name}' (PID {pid})"),
            status,
        ));
    }
    Ok(())
}

pub fn resume_process(pid: u32, name: &str) -> PResult<()> {
    let h = open_process(PROCESS_SUSPEND_RESUME, pid, name, "resume it")?;
    let status = unsafe { NtResumeProcess(h.0) };
    if status < 0 {
        return Err(nt_status_err(
            &format!("cannot resume '{name}' (PID {pid})"),
            status,
        ));
    }
    Ok(())
}

pub fn open_file_location(path: &str) -> PResult<()> {
    if !Path::new(path).exists() {
        return err(format!("cannot open location: '{path}' does not exist"));
    }
    // explorer /select,"path" — the documented way to reveal a file.
    let verb = wide("open");
    let file = wide("explorer.exe");
    let params = wide(&format!("/select,\"{path}\""));
    let result = unsafe {
        ShellExecuteW(
            None,
            PCWSTR(verb.as_ptr()),
            PCWSTR(file.as_ptr()),
            PCWSTR(params.as_ptr()),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    let code = result.0 as isize;
    if code <= 32 {
        return err(format!(
            "cannot open Explorer for '{path}': ShellExecute failed ({})",
            describe_win32_error(code.max(0) as u32)
        ));
    }
    Ok(())
}

// SHObjectProperties (shell32) shows the standard file-properties dialog.
#[link(name = "shell32")]
extern "system" {
    fn SHObjectProperties(
        hwnd: HWND,
        shop_type: u32,
        object_name: PCWSTR,
        property_page: PCWSTR,
    ) -> BOOL;
}

pub fn open_file_properties(path: &str) -> PResult<()> {
    if !Path::new(path).exists() {
        return err(format!("cannot open properties: '{path}' does not exist"));
    }
    const SHOP_FILEPATH: u32 = 2;
    let wpath = wide(path);
    let ok = unsafe {
        SHObjectProperties(
            HWND(ptr::null_mut()),
            SHOP_FILEPATH,
            PCWSTR(wpath.as_ptr()),
            PCWSTR::null(),
        )
    };
    if ok.0 == 0 {
        return Err(last_err(&format!(
            "cannot open properties dialog for '{path}'"
        )));
    }
    Ok(())
}

/// Shared by `launch_program` (job = None) and `launch_under_job`.
/// With a job, the child is created suspended, assigned, then resumed; any
/// failure after creation terminates the child so it never runs unlimited
/// or frozen by accident.
pub fn launch_program(path: &str, args: &str, job: Option<&JobHandle>) -> PResult<u32> {
    if !Path::new(path).exists() {
        return err(format!("cannot launch: '{path}' does not exist"));
    }
    let cmdline_text = if args.trim().is_empty() {
        format!("\"{path}\"")
    } else {
        format!("\"{path}\" {args}")
    };
    let mut cmdline = wide(&cmdline_text);
    let mut startup: STARTUPINFOW = unsafe { std::mem::zeroed() };
    startup.cb = std::mem::size_of::<STARTUPINFOW>() as u32;
    let mut pi: PROCESS_INFORMATION = unsafe { std::mem::zeroed() };
    let flags = if job.is_some() {
        CREATE_SUSPENDED
    } else {
        PROCESS_CREATION_FLAGS(0)
    };
    unsafe {
        CreateProcessW(
            PCWSTR::null(),
            Some(PWSTR(cmdline.as_mut_ptr())),
            None,
            None,
            false,
            flags,
            None,
            PCWSTR::null(),
            &startup,
            &mut pi,
        )
    }
    .map_err(|e| win_err(&format!("cannot launch '{path}'"), &e))?;

    let process = OwnedHandle(pi.hProcess);
    let thread = OwnedHandle(pi.hThread);
    let pid = pi.dwProcessId;

    if let Some(job) = job {
        let job_handle = HANDLE(job.raw as *mut c_void);
        if let Err(e) = unsafe { AssignProcessToJobObject(job_handle, process.0) } {
            unsafe {
                let _ = TerminateProcess(process.0, 1);
            }
            return Err(win_err(
                &format!(
                    "launched '{path}' suspended (PID {pid}) but could not assign it to the job, so it was terminated instead of running without the limit"
                ),
                &e,
            ));
        }
        let resumed = unsafe { ResumeThread(thread.0) };
        if resumed == u32::MAX {
            let e = last_err(&format!(
                "assigned '{path}' (PID {pid}) to the job but could not resume it, so it was terminated instead of being left frozen"
            ));
            unsafe {
                let _ = TerminateProcess(process.0, 1);
            }
            return Err(e);
        }
    }
    Ok(pid)
}

// ---------------------------------------------------------------------------
// Job Objects
// ---------------------------------------------------------------------------

pub fn close_job_handle(raw: isize) {
    if raw != 0 {
        unsafe {
            let _ = CloseHandle(HANDLE(raw as *mut c_void));
        }
    }
}

pub fn create_job(
    cpu_rate_percent: Option<u32>,
    memory_limit_bytes: Option<u64>,
) -> PResult<JobHandle> {
    let handle = unsafe { CreateJobObjectW(None, PCWSTR::null()) }
        .map_err(|e| win_err("cannot create job object", &e))?;
    let owned = OwnedHandle(handle);

    if let Some(percent) = cpu_rate_percent {
        let mut info: JOBOBJECT_CPU_RATE_CONTROL_INFORMATION = unsafe { std::mem::zeroed() };
        info.ControlFlags =
            JOB_OBJECT_CPU_RATE_CONTROL_ENABLE | JOB_OBJECT_CPU_RATE_CONTROL_HARD_CAP;
        // CpuRate is in hundredths of a percent of total CPU.
        info.Anonymous.CpuRate = percent * 100;
        unsafe {
            SetInformationJobObject(
                owned.0,
                JobObjectCpuRateControlInformation,
                &info as *const _ as *const c_void,
                std::mem::size_of::<JOBOBJECT_CPU_RATE_CONTROL_INFORMATION>() as u32,
            )
        }
        .map_err(|e| {
            win_err(
                &format!("cannot apply CPU rate cap of {percent}% to the job"),
                &e,
            )
        })?;
    }

    if let Some(bytes) = memory_limit_bytes {
        let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = unsafe { std::mem::zeroed() };
        info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_PROCESS_MEMORY;
        info.ProcessMemoryLimit = bytes as usize;
        unsafe {
            SetInformationJobObject(
                owned.0,
                JobObjectExtendedLimitInformation,
                &info as *const _ as *const c_void,
                std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
            )
        }
        .map_err(|e| {
            win_err(
                &format!("cannot apply memory limit of {bytes} bytes to the job"),
                &e,
            )
        })?;
    }

    let raw = owned.0 .0 as isize;
    std::mem::forget(owned); // ownership moves into JobHandle (RAII there)
    Ok(JobHandle { raw })
}

pub fn assign_process(job: &JobHandle, pid: u32, name: &str) -> PResult<()> {
    // AssignProcessToJobObject requires PROCESS_SET_QUOTA + PROCESS_TERMINATE.
    let h = open_process(
        PROCESS_SET_QUOTA | PROCESS_TERMINATE,
        pid,
        name,
        "assign it to a job",
    )?;
    let job_handle = HANDLE(job.raw as *mut c_void);
    unsafe { AssignProcessToJobObject(job_handle, h.0) }.map_err(|e| {
        let base = win_err(
            &format!("cannot assign '{name}' (PID {pid}) to the job; the limit is NOT in force"),
            &e,
        );
        PlatformError(format!(
            "{} — common causes: the process is already in another job (some launchers/browsers do this), it is protected, or this app lacks the rights. Launching the program under the job from the start avoids the already-in-a-job case",
            base.0
        ))
    })
}

pub fn query_job_limits(job: &JobHandle) -> PResult<JobLimits> {
    let job_handle = HANDLE(job.raw as *mut c_void);

    let mut cpu_info: JOBOBJECT_CPU_RATE_CONTROL_INFORMATION = unsafe { std::mem::zeroed() };
    unsafe {
        QueryInformationJobObject(
            Some(job_handle),
            JobObjectCpuRateControlInformation,
            &mut cpu_info as *mut _ as *mut c_void,
            std::mem::size_of::<JOBOBJECT_CPU_RATE_CONTROL_INFORMATION>() as u32,
            None,
        )
    }
    .map_err(|e| win_err("cannot read back the job CPU rate limit", &e))?;
    let cpu_rate_percent = if cpu_info.ControlFlags.0 & JOB_OBJECT_CPU_RATE_CONTROL_ENABLE.0 != 0 {
        // Hundredths of a percent back to whole percent.
        Some(unsafe { cpu_info.Anonymous.CpuRate } / 100)
    } else {
        None
    };

    let mut ext_info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = unsafe { std::mem::zeroed() };
    unsafe {
        QueryInformationJobObject(
            Some(job_handle),
            JobObjectExtendedLimitInformation,
            &mut ext_info as *mut _ as *mut c_void,
            std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
            None,
        )
    }
    .map_err(|e| win_err("cannot read back the job memory limit", &e))?;
    let memory_limit_bytes =
        if ext_info.BasicLimitInformation.LimitFlags.0 & JOB_OBJECT_LIMIT_PROCESS_MEMORY.0 != 0 {
            Some(ext_info.ProcessMemoryLimit as u64)
        } else {
            None
        };

    Ok(JobLimits {
        cpu_rate_percent,
        memory_limit_bytes,
    })
}

// ---------------------------------------------------------------------------
// Services
// ---------------------------------------------------------------------------

fn open_scm(access: u32) -> PResult<OwnedScHandle> {
    match unsafe { OpenSCManagerW(PCWSTR::null(), PCWSTR::null(), access) } {
        Ok(h) => Ok(OwnedScHandle(h)),
        Err(e) => Err(win_err("cannot open the Service Control Manager", &e)),
    }
}

fn service_start_type(scm: SC_HANDLE, name: &str) -> String {
    let wname = wide(name);
    let svc = match unsafe { OpenServiceW(scm, PCWSTR(wname.as_ptr()), SERVICE_QUERY_CONFIG) } {
        Ok(h) => OwnedScHandle(h),
        Err(e) => return format!("unknown ({})", win_err("config query refused", &e).0),
    };
    // Two-call pattern: first ask how much buffer is needed.
    let mut needed: u32 = 0;
    let _ = unsafe { QueryServiceConfigW(svc.0, None, 0, &mut needed) };
    if needed == 0 {
        return "unknown (config size query failed)".to_string();
    }
    let mut buf: Vec<u64> = vec![0; (needed as usize).div_ceil(8)];
    let mut got: u32 = 0;
    let r = unsafe {
        QueryServiceConfigW(
            svc.0,
            Some(buf.as_mut_ptr() as *mut QUERY_SERVICE_CONFIGW),
            needed,
            &mut got,
        )
    };
    match r {
        Ok(()) => {
            let cfg = unsafe { &*(buf.as_ptr() as *const QUERY_SERVICE_CONFIGW) };
            service_start_type_str(cfg.dwStartType.0).to_string()
        }
        Err(e) => format!("unknown ({})", win_err("config query failed", &e).0),
    }
}

pub fn list_services() -> PResult<Vec<ServiceInfo>> {
    let scm = open_scm(SC_MANAGER_ENUMERATE_SERVICE)?;

    // Grow-until-fits enumeration. Backing store is Vec<u64> so the buffer
    // is 8-byte aligned for the struct array Windows writes into it.
    let mut buf: Vec<u64> = vec![0; 64 * 1024 / 8];
    let (count, entries_ptr) = loop {
        let mut needed: u32 = 0;
        let mut returned: u32 = 0;
        let r = unsafe {
            EnumServicesStatusExW(
                scm.0,
                SC_ENUM_PROCESS_INFO,
                SERVICE_WIN32,
                SERVICE_STATE_ALL,
                Some(std::slice::from_raw_parts_mut(
                    buf.as_mut_ptr() as *mut u8,
                    buf.len() * 8,
                )),
                &mut needed,
                &mut returned,
                None,
                PCWSTR::null(),
            )
        };
        match r {
            Ok(()) => break (returned as usize, buf.as_ptr()),
            Err(e) => {
                let hr = e.code().0 as u32;
                let code = if (hr >> 16) & 0x7ff == 7 {
                    hr & 0xffff
                } else {
                    hr
                };
                if code == 234 && needed > 0 {
                    // ERROR_MORE_DATA: resize to what Windows asked for.
                    buf = vec![0; (needed as usize).div_ceil(8)];
                    continue;
                }
                return Err(win_err("cannot enumerate services", &e));
            }
        }
    };

    let entries = unsafe {
        std::slice::from_raw_parts(entries_ptr as *const ENUM_SERVICE_STATUS_PROCESSW, count)
    };
    let mut out = Vec::with_capacity(count);
    for entry in entries {
        let name = unsafe { pwstr_to_string(entry.lpServiceName) };
        let display_name = unsafe { pwstr_to_string(entry.lpDisplayName) };
        let status = entry.ServiceStatusProcess;
        let pid = if status.dwProcessId != 0 {
            Some(status.dwProcessId)
        } else {
            None
        };
        let start_type = service_start_type(scm.0, &name);
        out.push(ServiceInfo {
            name,
            display_name,
            state: service_state_str(status.dwCurrentState.0).to_string(),
            start_type,
            pid,
        });
    }
    out.sort_by(|a, b| {
        a.name
            .to_ascii_lowercase()
            .cmp(&b.name.to_ascii_lowercase())
    });
    Ok(out)
}

pub fn start_service(name: &str) -> PResult<()> {
    let scm = open_scm(SC_MANAGER_CONNECT)?;
    let wname = wide(name);
    let svc = unsafe {
        OpenServiceW(
            scm.0,
            PCWSTR(wname.as_ptr()),
            SERVICE_START | SERVICE_QUERY_STATUS,
        )
    }
    .map(OwnedScHandle)
    .map_err(|e| win_err(&format!("cannot open service '{name}' to start it"), &e))?;
    unsafe { StartServiceW(svc.0, None) }
        .map_err(|e| win_err(&format!("cannot start service '{name}'"), &e))
}

pub fn stop_service(name: &str) -> PResult<()> {
    let scm = open_scm(SC_MANAGER_CONNECT)?;
    let wname = wide(name);
    let svc = unsafe {
        OpenServiceW(
            scm.0,
            PCWSTR(wname.as_ptr()),
            SERVICE_STOP | SERVICE_QUERY_STATUS,
        )
    }
    .map(OwnedScHandle)
    .map_err(|e| win_err(&format!("cannot open service '{name}' to stop it"), &e))?;
    let mut status: SERVICE_STATUS = unsafe { std::mem::zeroed() };
    unsafe { ControlService(svc.0, SERVICE_CONTROL_STOP, &mut status) }.map_err(|e| {
        let base = win_err(&format!("cannot stop service '{name}'"), &e);
        PlatformError(format!(
            "{} — if other services depend on it, Windows refuses until they are stopped first",
            base.0
        ))
    })
}

// ---------------------------------------------------------------------------
// Startup entries (registry Run keys + Startup folders)
// ---------------------------------------------------------------------------

const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const APPROVED_RUN_KEY: &str =
    "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\Run";
const APPROVED_FOLDER_KEY: &str =
    "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\StartupFolder";

struct OwnedKey(HKEY);
impl Drop for OwnedKey {
    fn drop(&mut self) {
        if !self.0 .0.is_null() {
            unsafe {
                let _ = RegCloseKey(self.0);
            }
        }
    }
}

fn open_key(root: HKEY, subkey: &str, access: REG_SAM_FLAGS) -> Option<OwnedKey> {
    let wsub = wide(subkey);
    let mut key = HKEY(ptr::null_mut());
    let r = unsafe { RegOpenKeyExW(root, PCWSTR(wsub.as_ptr()), Some(0), access, &mut key) };
    if r.0 == 0 {
        Some(OwnedKey(key))
    } else {
        None
    }
}

/// Read all string values of a registry key as (name, value) pairs.
/// Non-string values are skipped (Run entries are REG_SZ/REG_EXPAND_SZ).
fn read_string_values(key: HKEY) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut index: u32 = 0;
    loop {
        let mut name_buf: Vec<u16> = vec![0; 512];
        let mut name_len: u32 = name_buf.len() as u32;
        let mut data: Vec<u8> = vec![0; 8192];
        let mut data_len: u32 = data.len() as u32;
        let mut value_type = REG_VALUE_TYPE(0);
        let r = unsafe {
            RegEnumValueW(
                key,
                index,
                Some(PWSTR(name_buf.as_mut_ptr())),
                &mut name_len,
                None,
                Some(&mut value_type.0),
                Some(data.as_mut_ptr()),
                Some(&mut data_len),
            )
        };
        if r.0 == 259 {
            break; // ERROR_NO_MORE_ITEMS
        }
        if r.0 != 0 {
            // One unreadable value must not hide the rest; skip it.
            index += 1;
            if index > 4096 {
                break;
            }
            continue;
        }
        index += 1;
        if value_type != REG_SZ && value_type != REG_EXPAND_SZ {
            continue;
        }
        let name = String::from_utf16_lossy(&name_buf[..name_len as usize]);
        let units: Vec<u16> = data[..(data_len as usize).min(data.len())]
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .take_while(|u| *u != 0)
            .collect();
        let value = String::from_utf16_lossy(&units);
        if !name.is_empty() {
            out.push((name, value));
        }
    }
    out
}

/// StartupApproved state per entry name (lowercased): (state, raw byte).
/// The approved value is a 12-byte blob whose first byte is the switch
/// Task Manager flips; unrecognized bytes stay unknown (None).
fn read_approved(root: HKEY, subkey: &str) -> HashMap<String, (Option<bool>, u8)> {
    let mut map = HashMap::new();
    if let Some(key) = open_key(root, subkey, KEY_READ) {
        let mut index: u32 = 0;
        loop {
            let mut name_buf: Vec<u16> = vec![0; 512];
            let mut name_len: u32 = name_buf.len() as u32;
            let mut data: Vec<u8> = vec![0; 64];
            let mut data_len: u32 = data.len() as u32;
            let r = unsafe {
                RegEnumValueW(
                    key.0,
                    index,
                    Some(PWSTR(name_buf.as_mut_ptr())),
                    &mut name_len,
                    None,
                    None,
                    Some(data.as_mut_ptr()),
                    Some(&mut data_len),
                )
            };
            if r.0 != 0 {
                break;
            }
            index += 1;
            let name =
                String::from_utf16_lossy(&name_buf[..name_len as usize]).to_ascii_lowercase();
            if data_len >= 1 {
                map.insert(name, (crate::approved_byte_state(data[0]), data[0]));
            }
        }
    }
    map
}

fn approved_state(
    approved: &HashMap<String, (Option<bool>, u8)>,
    names: &[String],
) -> (Option<bool>, Option<String>) {
    for n in names {
        if let Some((state, byte)) = approved.get(&n.to_ascii_lowercase()) {
            return match state {
                Some(b) => (Some(*b), None),
                None => (
                    None,
                    Some(format!(
                        "StartupApproved switch byte 0x{byte:02x} is not a known enabled/disabled value"
                    )),
                ),
            };
        }
    }
    // No approved value: Windows runs the entry (Task Manager shows it
    // enabled). This is the documented default, not a guess.
    (Some(true), None)
}

fn read_run_entries(root: HKEY, source: &str) -> Vec<StartupEntry> {
    let approved = read_approved(root, APPROVED_RUN_KEY);
    let mut out = Vec::new();
    if let Some(key) = open_key(root, RUN_KEY, KEY_READ) {
        for (name, command) in read_string_values(key.0) {
            let (enabled, state_detail) = approved_state(&approved, &[name.clone()]);
            out.push(StartupEntry {
                name,
                command,
                source: source.to_string(),
                enabled,
                state_detail,
                publisher: None,
            });
        }
    }
    out
}

fn read_startup_folder(root: HKEY, env_var: &str, source: &str) -> Vec<StartupEntry> {
    // Folder entries have their own StartupApproved switch; ignoring it
    // (the old code reported every folder entry enabled) hid real
    // disabled state, e.g. a disabled Tailscale shortcut.
    let approved = read_approved(root, APPROVED_FOLDER_KEY);
    let mut out = Vec::new();
    let base = match std::env::var(env_var) {
        Ok(v) if !v.is_empty() => v,
        _ => return out,
    };
    let dir = Path::new(&base).join("Microsoft\\Windows\\Start Menu\\Programs\\Startup");
    if let Ok(read) = std::fs::read_dir(&dir) {
        for item in read.flatten() {
            let path = item.path();
            let file_name = item.file_name().to_string_lossy().to_string();
            if file_name.eq_ignore_ascii_case("desktop.ini") {
                continue;
            }
            let name = path
                .file_stem()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_else(|| file_name.clone());
            // Task Manager keys the approved value by file name
            // (with .lnk); some builds use the stem. Check both.
            let (enabled, state_detail) =
                approved_state(&approved, &[file_name.clone(), name.clone()]);
            out.push(StartupEntry {
                name,
                command: path.to_string_lossy().to_string(),
                source: source.to_string(),
                enabled,
                state_detail,
                publisher: None,
            });
        }
    }
    out
}

pub fn list_startup_entries() -> PResult<Vec<StartupEntry>> {
    let mut out = Vec::new();
    out.extend(read_run_entries(HKEY_CURRENT_USER, "HKCU Run"));
    out.extend(read_run_entries(HKEY_LOCAL_MACHINE, "HKLM Run"));
    out.extend(read_startup_folder(
        HKEY_CURRENT_USER,
        "APPDATA",
        "Startup folder (user)",
    ));
    out.extend(read_startup_folder(
        HKEY_LOCAL_MACHINE,
        "ProgramData",
        "Startup folder (all users)",
    ));
    out.sort_by(|a, b| {
        a.source.cmp(&b.source).then_with(|| {
            a.name
                .to_ascii_lowercase()
                .cmp(&b.name.to_ascii_lowercase())
        })
    });
    Ok(out)
}

/// HKCU-only toggle via StartupApproved\Run; returns the previous state.
/// (The caller in lib.rs has already refused HKLM/folder entries.)
pub fn set_startup_enabled(entry: &StartupEntry, enabled: bool) -> PResult<bool> {
    let wsub = wide(APPROVED_RUN_KEY);
    let mut key = HKEY(ptr::null_mut());
    let r = unsafe {
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(wsub.as_ptr()),
            None,
            PCWSTR::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_SET_VALUE | KEY_READ | KEY_CREATE_SUB_KEY,
            None::<*const SECURITY_ATTRIBUTES>,
            &mut key,
            None,
        )
    };
    if r.0 != 0 {
        return err(format!(
            "cannot open the per-user StartupApproved key to change '{}': {}",
            entry.name,
            describe_win32_error(r.0)
        ));
    }
    let key = OwnedKey(key);
    let wname = wide(&entry.name);

    // Previous state: existing approved blob, else enabled (Windows default).
    let mut previous = true;
    let mut data: Vec<u8> = vec![0; 64];
    let mut data_len: u32 = data.len() as u32;
    let qr = unsafe {
        RegQueryValueExW(
            key.0,
            PCWSTR(wname.as_ptr()),
            None,
            None,
            Some(data.as_mut_ptr()),
            Some(&mut data_len),
        )
    };
    if qr.0 == 0 && data_len >= 1 {
        previous = crate::approved_byte_state(data[0]).unwrap_or(true);
    }

    // 12-byte blob: switch byte + zeros (Task Manager stores a timestamp in
    // the tail when disabling; zeros are accepted by Windows).
    let mut blob = [0u8; 12];
    blob[0] = if enabled { 0x02 } else { 0x03 };
    let sr = unsafe {
        RegSetValueExW(
            key.0,
            PCWSTR(wname.as_ptr()),
            Some(0),
            REG_BINARY,
            Some(&blob),
        )
    };
    if sr.0 != 0 {
        return err(format!(
            "cannot {} startup entry '{}': {}",
            if enabled { "enable" } else { "disable" },
            entry.name,
            describe_win32_error(sr.0)
        ));
    }
    Ok(previous)
}

// ---------------------------------------------------------------------------
// User sessions (WTS)
// ---------------------------------------------------------------------------

pub fn list_user_sessions() -> PResult<Vec<UserSession>> {
    let mut current_session: u32 = u32::MAX;
    unsafe {
        let _ = ProcessIdToSessionId(GetCurrentProcessId(), &mut current_session);
    }

    let mut sessions_ptr: *mut WTS_SESSION_INFOW = ptr::null_mut();
    let mut count: u32 = 0;
    unsafe { WTSEnumerateSessionsW(None, 0, 1, &mut sessions_ptr, &mut count) }
        .map_err(|e| win_err("cannot enumerate logon sessions", &e))?;

    let mut out = Vec::new();
    if !sessions_ptr.is_null() {
        let sessions = unsafe { std::slice::from_raw_parts(sessions_ptr, count as usize) };
        for s in sessions {
            let mut buffer = PWSTR(ptr::null_mut());
            let mut bytes: u32 = 0;
            let user_name = match unsafe {
                WTSQuerySessionInformationW(None, s.SessionId, WTSUserName, &mut buffer, &mut bytes)
            } {
                Ok(()) => {
                    let name = unsafe { pwstr_to_string(buffer) };
                    unsafe { WTSFreeMemory(buffer.0 as *mut c_void) };
                    name
                }
                // Session 0 / listener sessions have no user; that is a
                // fact to show as empty, not an error for the whole list.
                Err(_) => String::new(),
            };
            out.push(UserSession {
                session_id: s.SessionId,
                user_name,
                state: session_state_str(s.State.0).to_string(),
                is_current: s.SessionId == current_session,
            });
        }
        unsafe { WTSFreeMemory(sessions_ptr as *mut c_void) };
    }
    out.sort_by_key(|s| s.session_id);
    Ok(out)
}

// ---------------------------------------------------------------------------
// Authenticode verification (WinVerifyTrust, declared directly so the
// struct layout is pinned here instead of depending on crate bindings)
// ---------------------------------------------------------------------------

#[repr(C)]
struct Guid {
    data1: u32,
    data2: u16,
    data3: u16,
    data4: [u8; 8],
}

#[repr(C)]
struct WinTrustFileInfo {
    cb_struct: u32,
    file_path: PCWSTR,
    file: HANDLE,
    known_subject: *const Guid,
}

#[repr(C)]
struct WinTrustData {
    cb_struct: u32,
    policy_callback_data: *mut c_void,
    sip_client_data: *mut c_void,
    ui_choice: u32,
    revocation_checks: u32,
    union_choice: u32,
    file_info: *mut WinTrustFileInfo,
    state_action: u32,
    state_data: HANDLE,
    url_reference: PCWSTR,
    prov_flags: u32,
    ui_context: u32,
    signature_settings: *mut c_void,
}

#[link(name = "wintrust")]
extern "system" {
    fn WinVerifyTrust(hwnd: HWND, action_id: *const Guid, data: *mut WinTrustData) -> i32;
}

pub fn verify_signature(path: &str) -> Availability<String> {
    if !Path::new(path).exists() {
        return Availability::Unavailable(format!("'{path}' does not exist"));
    }
    // WINTRUST_ACTION_GENERIC_VERIFY_V2
    let action = Guid {
        data1: 0x00aa_c56b,
        data2: 0xcd44,
        data3: 0x11d0,
        data4: [0x8c, 0xc2, 0x00, 0xc0, 0x4f, 0xc2, 0x95, 0xee],
    };
    let wpath = wide(path);
    let mut file_info = WinTrustFileInfo {
        cb_struct: std::mem::size_of::<WinTrustFileInfo>() as u32,
        file_path: PCWSTR(wpath.as_ptr()),
        file: HANDLE(ptr::null_mut()),
        known_subject: ptr::null(),
    };
    const WTD_UI_NONE: u32 = 2;
    const WTD_REVOKE_NONE: u32 = 0;
    const WTD_CHOICE_FILE: u32 = 1;
    const WTD_STATEACTION_IGNORE: u32 = 0;
    let mut data = WinTrustData {
        cb_struct: std::mem::size_of::<WinTrustData>() as u32,
        policy_callback_data: ptr::null_mut(),
        sip_client_data: ptr::null_mut(),
        ui_choice: WTD_UI_NONE,
        revocation_checks: WTD_REVOKE_NONE,
        union_choice: WTD_CHOICE_FILE,
        file_info: &mut file_info,
        state_action: WTD_STATEACTION_IGNORE,
        state_data: HANDLE(ptr::null_mut()),
        url_reference: PCWSTR::null(),
        prov_flags: 0,
        ui_context: 0,
        signature_settings: ptr::null_mut(),
    };
    let status = unsafe { WinVerifyTrust(HWND(ptr::null_mut()), &action, &mut data) } as u32;
    match status {
        0 => Availability::Available(
            "signed: WinVerifyTrust verified the Authenticode signature chain".into(),
        ),
        0x800B_0100 => Availability::Available(
            "unsigned: the file has no Authenticode signature (TRUST_E_NOSIGNATURE)".into(),
        ),
        0x800B_0109 => Availability::Available(
            "signed but not trusted: the certificate chain ends in an untrusted root (CERT_E_UNTRUSTEDROOT)".into(),
        ),
        0x8009_6010 => Availability::Available(
            "signed but invalid: the file contents do not match the signature digest (TRUST_E_BAD_DIGEST) — the file may have been modified after signing".into(),
        ),
        0x800B_0101 => Availability::Available(
            "signed but the signing certificate has expired (CERT_E_EXPIRED)".into(),
        ),
        0x800B_0004 => Availability::Available(
            "signed but the subject is not trusted (TRUST_E_SUBJECT_NOT_TRUSTED)".into(),
        ),
        other => Availability::Unavailable(format!(
            "WinVerifyTrust could not verify '{path}' (status 0x{other:08x})"
        )),
    }
}

// ---------------------------------------------------------------------------
// GPU utilization via PDH "GPU Engine" counters (raw pdh.dll FFI, the
// same source Task Manager uses). Persistent query: PDH rate counters
// need two collections, so the first call warms up and honestly
// reports unavailable; later calls (every ~2.5 s from the UI tick)
// format against the previous collection without sleeping.
// ---------------------------------------------------------------------------

#[repr(C)]
struct PdhFmtCounterValue {
    c_status: u32,
    _pad: u32,
    double_value: f64,
}
#[repr(C)]
struct PdhFmtCounterValueItemW {
    sz_name: *mut u16,
    fmt_value: PdhFmtCounterValue,
}

#[link(name = "pdh")]
extern "system" {
    fn PdhOpenQueryW(source: *const u16, user_data: usize, query: *mut isize) -> u32;
    fn PdhAddEnglishCounterW(
        query: isize,
        path: *const u16,
        user_data: usize,
        counter: *mut isize,
    ) -> u32;
    fn PdhCollectQueryData(query: isize) -> u32;
    fn PdhGetFormattedCounterArrayW(
        counter: isize,
        format: u32,
        buffer_size: *mut u32,
        item_count: *mut u32,
        items: *mut PdhFmtCounterValueItemW,
    ) -> u32;
}

struct PdhGpuQuery {
    query: isize,
    counter: isize,
    warmed: bool,
}
// Handles are only touched under the Mutex below.
unsafe impl Send for PdhGpuQuery {}

fn gpu_engine_utilization() -> Availability<f32> {
    use std::sync::{Mutex, OnceLock};
    static QUERY: OnceLock<Mutex<Option<Result<PdhGpuQuery, String>>>> = OnceLock::new();
    let cell = QUERY.get_or_init(|| Mutex::new(None));
    let mut guard = match cell.lock() {
        Ok(g) => g,
        Err(_) => return Availability::Unavailable("GPU counter lock poisoned".into()),
    };
    if guard.is_none() {
        *guard = Some((|| {
            let mut query: isize = 0;
            let r = unsafe { PdhOpenQueryW(ptr::null(), 0, &mut query) };
            if r != 0 {
                return Err(format!("PdhOpenQueryW failed (0x{r:08x})"));
            }
            let path = wide("\\GPU Engine(*)\\Utilization Percentage");
            let mut counter: isize = 0;
            let r = unsafe { PdhAddEnglishCounterW(query, path.as_ptr(), 0, &mut counter) };
            if r != 0 {
                return Err(format!(
                    "GPU Engine performance counters are not available on this Windows/driver (PdhAddEnglishCounterW 0x{r:08x})"
                ));
            }
            let r = unsafe { PdhCollectQueryData(query) };
            if r != 0 {
                return Err(format!("PdhCollectQueryData failed (0x{r:08x})"));
            }
            Ok(PdhGpuQuery {
                query,
                counter,
                warmed: false,
            })
        })());
    }
    let q = match guard.as_mut() {
        Some(Ok(q)) => q,
        Some(Err(e)) => return Availability::Unavailable(e.clone()),
        None => return Availability::Unavailable("GPU counter query not initialized".into()),
    };
    if !q.warmed {
        q.warmed = true;
        return Availability::Unavailable(
            "GPU Engine counters warming up (first PDH sample)".into(),
        );
    }
    let r = unsafe { PdhCollectQueryData(q.query) };
    if r != 0 {
        return Availability::Unavailable(format!("PdhCollectQueryData failed (0x{r:08x})"));
    }
    // PDH_FMT_DOUBLE = 0x00000200. Two-pass sizing.
    let mut buf_size: u32 = 0;
    let mut item_count: u32 = 0;
    let r = unsafe {
        PdhGetFormattedCounterArrayW(
            q.counter,
            0x0000_0200,
            &mut buf_size,
            &mut item_count,
            ptr::null_mut(),
        )
    };
    // PDH_MORE_DATA = 0x800007D2 is the expected sizing answer.
    if r != 0x8000_07D2 && r != 0 {
        return Availability::Unavailable(format!(
            "PdhGetFormattedCounterArrayW sizing failed (0x{r:08x})"
        ));
    }
    if buf_size == 0 {
        return Availability::Unavailable(
            "GPU Engine counters returned no instances (driver may not expose them)".into(),
        );
    }
    let mut buf: Vec<u8> = vec![0; buf_size as usize];
    let r = unsafe {
        PdhGetFormattedCounterArrayW(
            q.counter,
            0x0000_0200,
            &mut buf_size,
            &mut item_count,
            buf.as_mut_ptr() as *mut PdhFmtCounterValueItemW,
        )
    };
    if r != 0 {
        return Availability::Unavailable(format!(
            "PdhGetFormattedCounterArrayW failed (0x{r:08x})"
        ));
    }
    // Instances are per process per engine type
    // (pid_123_luid_..._engtype_3D). Task Manager's GPU % is the
    // busiest engine type: sum instances per engtype, take the max.
    let mut per_engine: HashMap<String, f64> = HashMap::new();
    let items = buf.as_ptr() as *const PdhFmtCounterValueItemW;
    for i in 0..item_count as usize {
        let item = unsafe { &*items.add(i) };
        // PDH_CSTATUS_VALID_DATA=0, PDH_CSTATUS_NEW_DATA=1: both are
        // usable values; filtering !=0 dropped every GPU instance.
        if item.fmt_value.c_status > 1 || item.sz_name.is_null() {
            continue;
        }
        let mut len = 0usize;
        while unsafe { *item.sz_name.add(len) } != 0 && len < 512 {
            len += 1;
        }
        let name =
            String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(item.sz_name, len) });
        let engine = name
            .rsplit("engtype_")
            .next()
            .unwrap_or("unknown")
            .to_string();
        *per_engine.entry(engine).or_insert(0.0) += item.fmt_value.double_value;
    }
    match per_engine.values().copied().reduce(f64::max) {
        Some(v) => Availability::Available(v.clamp(0.0, 100.0) as f32),
        None => Availability::Unavailable("GPU Engine counters returned no valid instances".into()),
    }
}

// ---------------------------------------------------------------------------
// GPUs (DXGI enumeration + PDH GPU Engine utilization)
// ---------------------------------------------------------------------------

pub fn list_gpus() -> Availability<Vec<GpuInfo>> {
    let factory: IDXGIFactory1 = match unsafe { CreateDXGIFactory1() } {
        Ok(f) => f,
        Err(e) => {
            return Availability::Unavailable(format!(
                "cannot create DXGI factory: {}",
                win_err("CreateDXGIFactory1", &e).0
            ))
        }
    };
    let mut gpus = Vec::new();
    let mut index: u32 = 0;
    loop {
        let adapter = match unsafe { factory.EnumAdapters1(index) } {
            Ok(a) => a,
            Err(_) => break, // DXGI_ERROR_NOT_FOUND: no more adapters
        };
        index += 1;
        let desc = match unsafe { adapter.GetDesc1() } {
            Ok(d) => d,
            Err(_) => continue,
        };
        // DXGI_ADAPTER_FLAG_SOFTWARE (2): the Microsoft Basic Render
        // Driver is not a GPU; do not present it as one.
        if desc.Flags & 2 != 0 {
            continue;
        }
        let name_len = desc
            .Description
            .iter()
            .position(|c| *c == 0)
            .unwrap_or(desc.Description.len());
        let name = String::from_utf16_lossy(&desc.Description[..name_len]);
        // PDH GPU Engine total is system-wide, not per-adapter: it is
        // attributed to the first hardware adapter only; extra
        // adapters say so instead of repeating the same number.
        let utilization_percent = if gpus.is_empty() {
            gpu_engine_utilization()
        } else {
            Availability::Unavailable(
                "PDH GPU Engine total is shown on the first adapter; per-adapter split is not exposed".into(),
            )
        };
        gpus.push(GpuInfo {
            name,
            driver: Availability::Unavailable(
                "DXGI adapter enumeration does not expose the driver version in this layer".into(),
            ),
            utilization_percent,
            dedicated_memory_bytes: Availability::Available(desc.DedicatedVideoMemory as u64),
            dedicated_used_bytes: Availability::Unavailable(
                "per-adapter used VRAM needs DXGI QueryVideoMemoryInfo, not sampled in this layer"
                    .into(),
            ),
            shared_memory_bytes: Availability::Available(desc.SharedSystemMemory as u64),
            temperature_c: Availability::Unavailable(
                "DXGI does not expose GPU temperature; no vendor sensor API is used".into(),
            ),
        });
    }
    if gpus.is_empty() {
        return Availability::Unavailable(
            "DXGI enumerated no hardware GPU adapters on this machine".into(),
        );
    }
    Availability::Available(gpus)
}

// ---------------------------------------------------------------------------
// Handles / threads, HUD window styles, elevation
// ---------------------------------------------------------------------------

pub fn process_handles_threads(pid: u32) -> (Option<u32>, Option<u32>) {
    // Handles: needs a query handle on the process.
    let handles = match unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) } {
        Ok(h) => {
            let owned = OwnedHandle(h);
            let mut count: u32 = 0;
            match unsafe { GetProcessHandleCount(owned.0, &mut count) } {
                Ok(()) => Some(count),
                Err(_) => None,
            }
        }
        Err(_) => None,
    };

    // Threads: ToolHelp snapshot (works without opening the process).
    let mut threads = None;
    if let Ok(snapshot) = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) } {
        let owned = OwnedHandle(snapshot);
        let mut entry: PROCESSENTRY32W = unsafe { std::mem::zeroed() };
        entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        let mut ok = unsafe { Process32FirstW(owned.0, &mut entry) }.is_ok();
        while ok {
            if entry.th32ProcessID == pid {
                threads = Some(entry.cntThreads);
                break;
            }
            ok = unsafe { Process32NextW(owned.0, &mut entry) }.is_ok();
        }
    }
    (handles, threads)
}

pub fn set_hud_click_through(hwnd_isize: isize, enabled: bool) -> PResult<()> {
    let hwnd = HWND(hwnd_isize as *mut c_void);
    unsafe { SetLastError(windows::Win32::Foundation::WIN32_ERROR(0)) };
    let current = unsafe { GetWindowLongPtrW(hwnd, GWL_EXSTYLE) };
    if current == 0 {
        let code = unsafe { GetLastError() }.0;
        if code != 0 {
            return err(format!(
                "cannot read window style: {}",
                describe_win32_error(code)
            ));
        }
    }
    let bits = (WS_EX_TRANSPARENT.0 | WS_EX_LAYERED.0) as isize;
    let new_style = if enabled {
        current | bits
    } else {
        // Restore interactivity: drop TRANSPARENT, keep LAYERED (the HUD
        // still needs per-pixel alpha when interactive).
        current & !(WS_EX_TRANSPARENT.0 as isize)
    };
    unsafe { SetLastError(windows::Win32::Foundation::WIN32_ERROR(0)) };
    let _previous = unsafe { SetWindowLongPtrW(hwnd, GWL_EXSTYLE, new_style) };
    let code = unsafe { GetLastError() }.0;
    if code != 0 {
        return err(format!(
            "cannot {} click-through on the HUD window: {}",
            if enabled { "enable" } else { "disable" },
            describe_win32_error(code)
        ));
    }
    Ok(())
}

pub fn set_always_on_top(hwnd_isize: isize, enabled: bool) -> PResult<()> {
    let hwnd = HWND(hwnd_isize as *mut c_void);
    let insert_after = if enabled {
        HWND_TOPMOST
    } else {
        HWND_NOTOPMOST
    };
    unsafe {
        SetWindowPos(
            hwnd,
            Some(insert_after),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        )
    }
    .map_err(|e| {
        win_err(
            &format!(
                "cannot {} always-on-top for the window",
                if enabled { "enable" } else { "disable" }
            ),
            &e,
        )
    })
}

pub fn is_elevated() -> bool {
    let mut token = HANDLE(ptr::null_mut());
    if unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) }.is_err() {
        return false;
    }
    let owned = OwnedHandle(token);
    let mut elevation: TOKEN_ELEVATION = unsafe { std::mem::zeroed() };
    let mut returned: u32 = 0;
    let r = unsafe {
        GetTokenInformation(
            owned.0,
            TokenElevation,
            Some(&mut elevation as *mut _ as *mut c_void),
            std::mem::size_of::<TOKEN_ELEVATION>() as u32,
            &mut returned,
        )
    };
    r.is_ok() && elevation.TokenIsElevated != 0
}

pub fn find_window_by_title(title: &str) -> PResult<isize> {
    let wide: Vec<u16> = title.encode_utf16().chain(std::iter::once(0)).collect();
    let hwnd = unsafe { FindWindowW(PCWSTR::null(), PCWSTR(wide.as_ptr())) };
    match hwnd {
        Ok(h) if !h.0.is_null() => Ok(h.0 as isize),
        _ => err(format!(
            "window titled {title:?} not found (is the HUD shown?)"
        )),
    }
}

/// RegisterHotKey on a dedicated thread with its own message queue
/// (NULL hwnd => WM_HOTKEY lands in this thread's queue). Registration
/// is confirmed back to the caller before returning, so a combo owned
/// by another app fails loudly here, not silently in game.
pub fn spawn_hotkey_listener(modifiers: u32, vk: u32) -> PResult<std::sync::mpsc::Receiver<()>> {
    let (press_tx, press_rx) = std::sync::mpsc::channel::<()>();
    let (ready_tx, ready_rx) = std::sync::mpsc::channel::<PResult<()>>();
    std::thread::spawn(move || {
        let registered = unsafe { RegisterHotKey(None, 1, HOT_KEY_MODIFIERS(modifiers), vk) };
        match registered {
            Ok(()) => {
                let _ = ready_tx.send(Ok(()));
            }
            Err(e) => {
                let _ = ready_tx.send(err(format!(
                    "cannot register the HUD hotkey (another app may own it): {e}"
                )));
                return;
            }
        }
        let mut msg = MSG::default();
        loop {
            let r = unsafe { GetMessageW(&mut msg, None, 0, 0) };
            if r.0 <= 0 {
                break; // WM_QUIT or error: unregister and exit
            }
            if msg.message == WM_HOTKEY && press_tx.send(()).is_err() {
                break; // app gone
            }
        }
        let _ = unsafe { UnregisterHotKey(None, 1) };
    });
    match ready_rx.recv() {
        Ok(Ok(())) => Ok(press_rx),
        Ok(Err(e)) => Err(e),
        Err(_) => err("hotkey thread died before registering"),
    }
}
