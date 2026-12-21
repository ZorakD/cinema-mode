use crate::util::parse_guid;
use std::os::windows::process::CommandExt;
use std::process::Command;
use std::ptr::null_mut;
use windows_sys::core::GUID;
use windows_sys::Win32::Foundation::{LocalFree, HWND};
use windows_sys::Win32::System::Power::{PowerGetActiveScheme, PowerSetActiveScheme};
use windows_sys::Win32::System::SystemInformation::GetTickCount64;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    PostMessageW, HWND_BROADCAST, SC_MONITORPOWER, WM_SYSCOMMAND,
};

pub fn get_active_power_scheme() -> Option<GUID> {
    let mut ptr: *mut GUID = null_mut();
    let res = unsafe { PowerGetActiveScheme(null_mut(), &mut ptr) };
    if res == 0 && !ptr.is_null() {
        let guid = unsafe { *ptr };
        unsafe { LocalFree(ptr as *mut _) };
        Some(guid)
    } else {
        None
    }
}

pub fn set_active_power_scheme_str(guid_str: &str) -> bool {
    if let Some(guid) = parse_guid(guid_str) {
        let res = unsafe { PowerSetActiveScheme(null_mut(), &guid) };
        if res == 0 {
            return true;
        }
    }
    // Fallback via hidden powercfg.exe
    const CREATE_NO_WINDOW: u32 = 0x08000000;
    Command::new("powercfg.exe")
        .args(["/setactive", guid_str])
        .creation_flags(CREATE_NO_WINDOW)
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

pub fn turn_off_monitors() {
    unsafe {
        PostMessageW(
            HWND_BROADCAST as HWND,
            WM_SYSCOMMAND,
            SC_MONITORPOWER as usize,
            2isize,
        );
    }
}

pub fn get_uptime_ms() -> u64 {
    unsafe { GetTickCount64() }
}
