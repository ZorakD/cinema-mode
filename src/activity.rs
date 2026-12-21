use crate::apps::get_process_name_by_pid;
use crate::util::from_wide_null;
use std::mem::{size_of, zeroed};
use windows_sys::Win32::Foundation::{BOOL, FILETIME, HWND, LPARAM};
use windows_sys::Win32::Graphics::Dwm::DwmGetWindowAttribute;
use windows_sys::Win32::System::SystemInformation::GetTickCount;
use windows_sys::Win32::System::Threading::GetSystemTimes;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
use windows_sys::Win32::UI::Shell::SHQueryUserNotificationState;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetClassNameW, GetWindowTextW, GetWindowThreadProcessId, IsIconic,
    IsWindowVisible, PostMessageW, WM_CLOSE,
};

fn filetime_to_u64(ft: FILETIME) -> u64 {
    ((ft.dwHighDateTime as u64) << 32) | (ft.dwLowDateTime as u64)
}

pub struct CpuSampler {
    prev_idle: u64,
    prev_kernel: u64,
    prev_user: u64,
    initialized: bool,
}

impl CpuSampler {
    pub fn new() -> Self {
        let mut s = Self {
            prev_idle: 0,
            prev_kernel: 0,
            prev_user: 0,
            initialized: false,
        };
        s.sample();
        s
    }

    pub fn sample(&mut self) -> f64 {
        let mut idle: FILETIME = unsafe { zeroed() };
        let mut kernel: FILETIME = unsafe { zeroed() };
        let mut user: FILETIME = unsafe { zeroed() };
        let ok = unsafe { GetSystemTimes(&mut idle, &mut kernel, &mut user) };
        if ok == 0 {
            return 0.0;
        }
        let i = filetime_to_u64(idle);
        let k = filetime_to_u64(kernel);
        let u = filetime_to_u64(user);
        if !self.initialized {
            self.prev_idle = i;
            self.prev_kernel = k;
            self.prev_user = u;
            self.initialized = true;
            return 0.0;
        }
        let d_idle = i.wrapping_sub(self.prev_idle);
        let d_kernel = k.wrapping_sub(self.prev_kernel);
        let d_user = u.wrapping_sub(self.prev_user);
        self.prev_idle = i;
        self.prev_kernel = k;
        self.prev_user = u;

        let total = d_kernel.wrapping_add(d_user);
        if total == 0 {
            return 0.0;
        }
        let busy = total.saturating_sub(d_idle) as f64 * 100.0 / (total as f64);
        busy.clamp(0.0, 100.0)
    }
}

pub fn get_last_input_tick() -> u32 {
    let mut lii = LASTINPUTINFO {
        cbSize: size_of::<LASTINPUTINFO>() as u32,
        dwTime: 0,
    };
    if unsafe { GetLastInputInfo(&mut lii) } != 0 {
        lii.dwTime
    } else {
        unsafe { GetTickCount() }
    }
}

pub fn get_idle_ms() -> u32 {
    let mut lii = LASTINPUTINFO {
        cbSize: size_of::<LASTINPUTINFO>() as u32,
        dwTime: 0,
    };
    if unsafe { GetLastInputInfo(&mut lii) } == 0 {
        return 0;
    }
    let now = unsafe { GetTickCount() };
    now.wrapping_sub(lii.dwTime)
}

pub fn is_fullscreen_or_busy() -> bool {
    let mut state: i32 = 0;
    let hr = unsafe { SHQueryUserNotificationState(&mut state) };
    if hr == 0 {
        // 2 = QUNS_BUSY, 3 = QUNS_RUNNING_D3D_FULL_SCREEN, 4 = QUNS_PRESENTATION_MODE
        return state == 2 || state == 3 || state == 4;
    }
    false
}

pub fn send_graceful_close_to_process(pid: u32, preferred_class: Option<&str>) -> bool {
    struct Ctx<'a> {
        target_pid: u32,
        preferred_class: Option<&'a str>,
        posted: bool,
    }
    unsafe extern "system" fn enum_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let ctx = &mut *(lparam as *mut Ctx);
        let mut wpid: u32 = 0;
        GetWindowThreadProcessId(hwnd, &mut wpid);
        if wpid == ctx.target_pid {
            let mut cls = [0u16; 128];
            GetClassNameW(hwnd, cls.as_mut_ptr(), cls.len() as i32);
            let cname = from_wide_null(&cls);
            let matches = match ctx.preferred_class {
                None => true,
                Some(pref) => cname.eq_ignore_ascii_case(pref),
            };
            if matches && PostMessageW(hwnd, WM_CLOSE, 0, 0) != 0 {
                ctx.posted = true;
            }
        }
        1
    }

    let mut ctx = Ctx {
        target_pid: pid,
        preferred_class,
        posted: false,
    };
    unsafe {
        EnumWindows(Some(enum_cb), &mut ctx as *mut Ctx as LPARAM);
    }
    ctx.posted
}

pub fn has_active_user_windows() -> Option<String> {
    struct Ctx {
        blocking: Option<String>,
    }

    const IGNORED_PROCS: &[&str] = &[
        "CinemaMode",
        "TextInputHost",
        "SearchHost",
        "ShellExperienceHost",
        "StartMenuExperienceHost",
        "NVIDIA Overlay",
        "Twinkle Tray",
        "PowerToys.QuickAccess",
        "Microsoft.CmdPal.UI",
        "qbittorrent",
        "ApplicationFrameHost",
        "LockApp",
        "SystemSettings",
    ];
    const TRAY_STARTUP_PROCS: &[&str] = &[
        "Discord",
        "Spotify",
        "steam",
        "VSD Craft",
        "Universal Control",
    ];

    unsafe extern "system" fn enum_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let ctx = &mut *(lparam as *mut Ctx);
        if IsWindowVisible(hwnd) == 0 {
            return 1;
        }
        let mut cloaked: i32 = 0;
        let _ = DwmGetWindowAttribute(
            hwnd,
            14, // DWMWA_CLOAKED
            &mut cloaked as *mut i32 as *mut _,
            size_of::<i32>() as u32,
        );
        if cloaked != 0 {
            return 1;
        }
        let mut title_buf = [0u16; 256];
        let len = GetWindowTextW(hwnd, title_buf.as_mut_ptr(), title_buf.len() as i32);
        if len <= 0 {
            return 1;
        }
        let title = from_wide_null(&title_buf).trim().to_string();
        if title.is_empty() {
            return 1;
        }

        let mut pid: u32 = 0;
        GetWindowThreadProcessId(hwnd, &mut pid);
        let proc_name = match get_process_name_by_pid(pid) {
            Some(n) => n,
            None => return 1,
        };

        if IGNORED_PROCS.iter().any(|p| p.eq_ignore_ascii_case(&proc_name)) {
            return 1;
        }
        if TRAY_STARTUP_PROCS
            .iter()
            .any(|p| p.eq_ignore_ascii_case(&proc_name))
            && IsIconic(hwnd) != 0
        {
            return 1;
        }
        if proc_name.eq_ignore_ascii_case("explorer")
            && (title.eq_ignore_ascii_case("Program Manager")
                || title.eq_ignore_ascii_case("Windows Input Experience"))
        {
            return 1;
        }

        ctx.blocking = Some(proc_name);
        0
    }

    let mut ctx = Ctx { blocking: None };
    unsafe {
        EnumWindows(Some(enum_cb), &mut ctx as *mut Ctx as LPARAM);
    }
    ctx.blocking
}
