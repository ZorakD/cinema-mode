use crate::activity::send_graceful_close_to_process;
use crate::config::{AppConfig, SavedAppEntry};
use crate::util::{expand_env_vars, from_wide_null, to_wide_null};
use std::collections::{HashMap, HashSet};
use std::mem::{size_of, zeroed};
use std::path::Path;
use std::ptr::{null, null_mut};
use std::thread;
use std::time::Duration;
use windows_sys::Win32::Foundation::{
    CloseHandle, BOOL, HWND, INVALID_HANDLE_VALUE, LPARAM, STILL_ACTIVE,
};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows_sys::Win32::System::Registry::{
    RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW, HKEY,
    HKEY_CURRENT_USER, KEY_READ, KEY_SET_VALUE, REG_SZ,
};
use windows_sys::Win32::System::Threading::{
    GetExitCodeProcess, OpenProcess, QueryFullProcessImageNameW, TerminateProcess,
    PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_TERMINATE,
};
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetWindowTextW, GetWindowThreadProcessId, IsWindowVisible, SW_SHOWNORMAL,
};

#[derive(Debug, Clone)]
pub struct ProcInfo {
    pub pid: u32,
    pub name: String, // without .exe
    pub path: Option<String>,
}

pub fn list_processes() -> Vec<ProcInfo> {
    let mut result = Vec::new();
    let snap = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
    if snap == INVALID_HANDLE_VALUE || snap.is_null() {
        return result;
    }

    let mut entry: PROCESSENTRY32W = unsafe { zeroed() };
    entry.dwSize = size_of::<PROCESSENTRY32W>() as u32;

    if unsafe { Process32FirstW(snap, &mut entry) } != 0 {
        loop {
            let raw_name = from_wide_null(&entry.szExeFile);
            let name = raw_name
                .strip_suffix(".exe")
                .or_else(|| raw_name.strip_suffix(".EXE"))
                .unwrap_or(&raw_name)
                .to_string();
            let path = get_process_image_path(entry.th32ProcessID);
            result.push(ProcInfo {
                pid: entry.th32ProcessID,
                name,
                path,
            });
            if unsafe { Process32NextW(snap, &mut entry) } == 0 {
                break;
            }
        }
    }

    unsafe { CloseHandle(snap) };
    result
}

pub fn get_process_image_path(pid: u32) -> Option<String> {
    if pid == 0 {
        return None;
    }
    let h = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if h.is_null() {
        return None;
    }
    let mut buf = [0u16; 1024];
    let mut size = buf.len() as u32;
    let ok = unsafe { QueryFullProcessImageNameW(h, 0, buf.as_mut_ptr(), &mut size) };
    unsafe { CloseHandle(h) };
    if ok != 0 && size > 0 {
        Some(from_wide_null(&buf[..size as usize]))
    } else {
        None
    }
}

pub fn get_process_name_by_pid(pid: u32) -> Option<String> {
    let path = get_process_image_path(pid)?;
    let fname = Path::new(&path).file_stem()?.to_string_lossy().to_string();
    Some(fname)
}

pub fn is_process_running_prefix(prefix: &str) -> bool {
    let pref = prefix.to_ascii_lowercase();
    list_processes()
        .iter()
        .any(|p| p.name.to_ascii_lowercase().starts_with(&pref))
}

pub fn is_process_running_exact(name: &str) -> bool {
    list_processes()
        .iter()
        .any(|p| p.name.eq_ignore_ascii_case(name))
}

fn is_pid_alive(pid: u32) -> bool {
    let h = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if h.is_null() {
        return false;
    }
    let mut code: u32 = 0;
    let ok = unsafe { GetExitCodeProcess(h, &mut code) };
    unsafe { CloseHandle(h) };
    ok != 0 && code == STILL_ACTIVE as u32
}

fn terminate_pid(pid: u32) {
    let h = unsafe { OpenProcess(PROCESS_TERMINATE, 0, pid) };
    if !h.is_null() {
        unsafe {
            TerminateProcess(h, 1);
            CloseHandle(h);
        }
    }
}

pub fn is_protected_process(cfg: &AppConfig, proc_name: &str, exe_path: Option<&str>) -> bool {
    if proc_name.is_empty() {
        return true;
    }
    const HARD_PROTECTED: &[&str] = &[
        "Plex",
        "qbittorrent",
        "CinemaMode",
        "PlexModeTray",
        "explorer",
        "dwm",
        "csrss",
        "winlogon",
        "svchost",
        "System",
        "Idle",
        "Registry",
        "smss",
        "services",
        "lsass",
        "sihost",
        "taskhostw",
        "ctfmon",
        "fontdrvhost",
        "SearchHost",
        "StartMenuExperienceHost",
        "ShellExperienceHost",
        "RuntimeBroker",
        "TextInputHost",
        "SecurityHealth",
        "conhost",
        "dllhost",
        "ApplicationFrameHost",
        "WmiPrvSE",
        "audiodg",
    ];

    let lower = proc_name.to_ascii_lowercase();
    for hp in HARD_PROTECTED {
        if lower.starts_with(&hp.to_ascii_lowercase()) {
            return true;
        }
    }
    for pref in &cfg.protected_process_prefixes {
        let p = pref.trim();
        if !p.is_empty() && lower.starts_with(&p.to_ascii_lowercase()) {
            return true;
        }
    }
    if let Some(path) = exe_path {
        let win_dir = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".to_string());
        if path
            .to_ascii_lowercase()
            .starts_with(&win_dir.to_ascii_lowercase())
        {
            return true;
        }
    }
    false
}

fn list_visible_window_pids() -> HashSet<u32> {
    unsafe extern "system" fn cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
        if IsWindowVisible(hwnd) != 0 {
            let mut buf = [0u16; 256];
            if GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32) > 0 {
                let title = from_wide_null(&buf);
                if !title.trim().is_empty() {
                    let mut pid: u32 = 0;
                    GetWindowThreadProcessId(hwnd, &mut pid);
                    let set = &mut *(lparam as *mut HashSet<u32>);
                    set.insert(pid);
                }
            }
        }
        1
    }
    let mut set = HashSet::new();
    unsafe {
        EnumWindows(Some(cb), &mut set as *mut HashSet<u32> as LPARAM);
    }
    set
}

pub fn close_non_vital_apps(cfg: &AppConfig, log: &dyn Fn(&str)) -> Vec<SavedAppEntry> {
    let mut closed = Vec::new();
    let mut handled_names: HashSet<String> = HashSet::new();
    let all_procs = list_processes();

    // 1. Managed apps from config
    for app in &cfg.managed_apps {
        if !app.enabled || app.process_names.is_empty() {
            continue;
        }
        let mut matching: Vec<&ProcInfo> = Vec::new();
        let mut discovered_path: Option<String> = None;

        for pname in &app.process_names {
            handled_names.insert(pname.to_ascii_lowercase());
            for pr in &all_procs {
                if pr.name.eq_ignore_ascii_case(pname) {
                    if is_protected_process(cfg, &pr.name, pr.path.as_deref()) {
                        continue;
                    }
                    matching.push(pr);
                    if discovered_path.is_none() {
                        if let Some(p) = &pr.path {
                            discovered_path = Some(p.clone());
                        }
                    }
                }
            }
        }

        if matching.is_empty() {
            continue;
        }

        let launch_path = if !app.launch_path.trim().is_empty() {
            Some(expand_env_vars(&app.launch_path))
        } else {
            discovered_path
        };

        log(&format!(
            "Cerrando app gestionada: {} ({} procesos)",
            app.name,
            matching.len()
        ));

        for pr in &matching {
            send_graceful_close_to_process(pr.pid, None);
        }
        thread::sleep(Duration::from_millis(900));

        if app.force_kill_after_graceful {
            for pr in &matching {
                if is_pid_alive(pr.pid) {
                    terminate_pid(pr.pid);
                }
            }
        }

        if let Some(lp) = launch_path {
            if Path::new(&lp).exists() && !lp.to_ascii_lowercase().contains(r"\windowsapps\") {
                closed.push(SavedAppEntry {
                    display_name: app.name.clone(),
                    process_name: app.process_names[0].clone(),
                    launch_path: lp,
                    launch_args: app.launch_args.clone(),
                });
            }
        }
    }

    // 2. Optionally close other visible user desktop windows gracefully
    if cfg.close_other_user_windows {
        let browsers: HashSet<&str> = ["chrome", "msedge", "brave", "opera", "vivaldi"]
            .into_iter()
            .collect();
        let visible_pids = list_visible_window_pids();
        let fresh_procs = list_processes();
        let mut groups: HashMap<String, Vec<ProcInfo>> = HashMap::new();

        for pr in fresh_procs {
            if !visible_pids.contains(&pr.pid) {
                continue;
            }
            let lower = pr.name.to_ascii_lowercase();
            if handled_names.contains(&lower) {
                continue;
            }
            let path = match &pr.path {
                Some(p) => p,
                None => continue,
            };
            if path.to_ascii_lowercase().contains(r"\windowsapps\") {
                continue;
            }
            if is_protected_process(cfg, &pr.name, Some(path)) {
                continue;
            }
            groups.entry(pr.name.clone()).or_default().push(pr);
        }

        for (proc_name, procs) in groups {
            let exe_path = match procs[0].path.clone() {
                Some(p) if Path::new(&p).exists() => p,
                _ => continue,
            };
            log(&format!(
                "Cerrando ventana de usuario suavemente: {}",
                proc_name
            ));
            for pr in &procs {
                send_graceful_close_to_process(pr.pid, None);
            }
            let mut exited = false;
            for _ in 0..12 {
                thread::sleep(Duration::from_millis(250));
                if procs.iter().all(|p| !is_pid_alive(p.pid)) {
                    exited = true;
                    break;
                }
            }
            if exited {
                let args = if browsers.contains(proc_name.to_ascii_lowercase().as_str()) {
                    "--restore-last-session".to_string()
                } else {
                    String::new()
                };
                closed.push(SavedAppEntry {
                    display_name: proc_name.clone(),
                    process_name: proc_name,
                    launch_path: exe_path,
                    launch_args: args,
                });
            } else {
                log(&format!(
                    "Se omitió cierre forzado de {} (puede tener cambios sin guardar).",
                    proc_name
                ));
            }
        }
    }

    closed
}

pub fn shell_launch(exe_path: &str, args: &str) -> bool {
    let verb = to_wide_null("open");
    let file = to_wide_null(exe_path);
    let params = to_wide_null(args);
    let dir_str = Path::new(exe_path)
        .parent()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_default();
    let dir = to_wide_null(&dir_str);

    let res = unsafe {
        ShellExecuteW(
            null_mut(),
            verb.as_ptr(),
            file.as_ptr(),
            if args.is_empty() {
                null()
            } else {
                params.as_ptr()
            },
            if dir_str.is_empty() {
                null()
            } else {
                dir.as_ptr()
            },
            SW_SHOWNORMAL,
        )
    };
    (res as isize) > 32
}

pub fn restore_closed_apps(apps: &[SavedAppEntry], log: &dyn Fn(&str)) -> usize {
    let mut count = 0;
    for app in apps {
        if app.launch_path.trim().is_empty() || !Path::new(&app.launch_path).exists() {
            continue;
        }
        if !app.process_name.is_empty() && is_process_running_exact(&app.process_name) {
            continue;
        }
        log(&format!(
            "Restaurando app: {} -> {} {}",
            app.display_name, app.launch_path, app.launch_args
        ));
        if shell_launch(&app.launch_path, &app.launch_args) {
            count += 1;
            thread::sleep(Duration::from_millis(350));
        }
    }
    count
}

const STARTUP_REG_PATH: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const STARTUP_APP_NAME: &str = "CinemaMode";

pub fn is_auto_start_enabled() -> bool {
    let subkey = to_wide_null(STARTUP_REG_PATH);
    let val_name = to_wide_null(STARTUP_APP_NAME);
    let mut hkey: HKEY = null_mut();
    let status =
        unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, subkey.as_ptr(), 0, KEY_READ, &mut hkey) };
    if status != 0 {
        return false;
    }
    let mut data_len: u32 = 0;
    let q = unsafe {
        RegQueryValueExW(
            hkey,
            val_name.as_ptr(),
            null_mut(),
            null_mut(),
            null_mut(),
            &mut data_len,
        )
    };
    unsafe { RegCloseKey(hkey) };
    q == 0 && data_len > 2
}

pub fn set_auto_start(enable: bool) {
    let subkey = to_wide_null(STARTUP_REG_PATH);
    let val_name = to_wide_null(STARTUP_APP_NAME);
    let mut hkey: HKEY = null_mut();
    let status = unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            subkey.as_ptr(),
            0,
            KEY_SET_VALUE,
            &mut hkey,
        )
    };
    if status != 0 {
        return;
    }
    if enable {
        if let Ok(exe) = std::env::current_exe() {
            let quoted = format!("\"{}\"", exe.to_string_lossy());
            let wide = to_wide_null(&quoted);
            let byte_len = (wide.len() * 2) as u32;
            unsafe {
                RegSetValueExW(
                    hkey,
                    val_name.as_ptr(),
                    0,
                    REG_SZ,
                    wide.as_ptr() as *const u8,
                    byte_len,
                );
            }
        }
    } else {
        unsafe {
            RegDeleteValueW(hkey, val_name.as_ptr());
        }
    }
    unsafe { RegCloseKey(hkey) };
}
