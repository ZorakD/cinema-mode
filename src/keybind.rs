use crate::config::AppConfig;
use std::ptr::{null, null_mut};
use std::sync::Mutex;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::SystemInformation::GetTickCount;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, PostMessageW, SetWindowsHookExW, UnhookWindowsHookEx, HHOOK, KBDLLHOOKSTRUCT,
    WH_KEYBOARD_LL, WM_KEYDOWN, WM_KEYUP, WM_SYSKEYDOWN, WM_SYSKEYUP,
};

pub const WM_APP_HOTKEY_TRIGGER: u32 = 0x8000 + 20;
pub const WM_APP_KEY_CAPTURED: u32 = 0x8000 + 21;

pub fn is_modifier_vk(vk: i32) -> bool {
    matches!(
        vk,
        0x10 | 0x11 | 0x12 | 0xA0 | 0xA1 | 0xA2 | 0xA3 | 0xA4 | 0xA5 | 0x5B | 0x5C
    )
}

pub fn get_key_name(vk: i32) -> String {
    match vk {
        0x13 => "Pause / Break".to_string(),
        0x91 => "Scroll Lock".to_string(),
        0x2C => "Impr Pant".to_string(),
        0x2D => "Insert".to_string(),
        0x2E => "Supr".to_string(),
        0x24 => "Inicio".to_string(),
        0x23 => "Fin".to_string(),
        0x21 => "Re Pág".to_string(),
        0x22 => "Av Pág".to_string(),
        0x20 => "Espacio".to_string(),
        0x08 => "Retroceso".to_string(),
        0x0D => "Enter".to_string(),
        0x14 => "Bloq Mayús".to_string(),
        0x90 => "Bloq Num".to_string(),
        0x03 => "Break".to_string(),
        0x09 => "Tab".to_string(),
        0x1B => "Esc".to_string(),
        0x30..=0x39 => ((vk as u8) as char).to_string(),
        0x41..=0x5A => ((vk as u8) as char).to_string(),
        0x70..=0x87 => format!("F{}", vk - 0x6F),
        0x60..=0x69 => format!("NumPad{}", vk - 0x60),
        _ => format!("0x{:02X}", vk),
    }
}

pub fn format_keybind(
    enabled: bool,
    vk: i32,
    ctrl: bool,
    alt: bool,
    shift: bool,
    win: bool,
    double_tap: bool,
) -> String {
    if !enabled || vk <= 0 {
        return "Desactivado".to_string();
    }
    let mut parts: Vec<String> = Vec::new();
    if ctrl {
        parts.push("Ctrl".to_string());
    }
    if alt {
        parts.push("Alt".to_string());
    }
    if shift {
        parts.push("Shift".to_string());
    }
    if win {
        parts.push("Win".to_string());
    }
    parts.push(get_key_name(vk));
    let combo = parts.join(" + ");
    if double_tap {
        format!("2× {}", combo)
    } else {
        combo
    }
}

struct HookState {
    hook: isize,
    target_hwnd: isize,
    enabled: bool,
    vk: i32,
    ctrl: bool,
    alt: bool,
    shift: bool,
    win: bool,
    double_tap: bool,
    double_tap_ms: u32,
    target_key_down: bool,
    last_tap_tick: u32,
    last_trigger_tick: u32,
    capture_hwnd: isize, // non-zero while KeybindSettingsDialog is capturing
}

static HOOK_STATE: Mutex<HookState> = Mutex::new(HookState {
    hook: 0,
    target_hwnd: 0,
    enabled: true,
    vk: 0x13,
    ctrl: false,
    alt: false,
    shift: false,
    win: false,
    double_tap: true,
    double_tap_ms: 450,
    target_key_down: false,
    last_tap_tick: 0,
    last_trigger_tick: 0,
    capture_hwnd: 0,
});

fn is_down(vk: i32) -> bool {
    (unsafe { GetAsyncKeyState(vk) } as u16 & 0x8000) != 0
}

unsafe extern "system" fn ll_keyboard_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 {
        let msg = wparam as u32;
        let is_down_msg = msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN;
        let is_up_msg = msg == WM_KEYUP || msg == WM_SYSKEYUP;

        if is_down_msg || is_up_msg {
            let kb = &*(lparam as *const KBDLLHOOKSTRUCT);
            let vk = kb.vkCode as i32;

            let mut swallow = false;
            let mut post_trigger_hwnd: isize = 0;
            let mut post_capture: Option<(isize, usize, isize)> = None;

            if let Ok(mut st) = HOOK_STATE.lock() {
                if st.capture_hwnd != 0 {
                    if is_down_msg && !is_modifier_vk(vk) {
                        let mods = (if is_down(0x11) { 1usize } else { 0 })
                            | (if is_down(0x12) { 2usize } else { 0 })
                            | (if is_down(0x10) { 4usize } else { 0 })
                            | (if is_down(0x5B) || is_down(0x5C) {
                                8usize
                            } else {
                                0
                            });
                        post_capture = Some((st.capture_hwnd, vk as usize, mods as isize));
                        st.capture_hwnd = 0;
                        swallow = true;
                    }
                } else if st.enabled && st.vk > 0 && vk == st.vk {
                    if is_up_msg {
                        st.target_key_down = false;
                    } else if is_down_msg {
                        let is_pause = vk == 0x13;
                        let is_fresh = is_pause || !st.target_key_down;
                        st.target_key_down = true;
                        if is_fresh {
                            let c = is_down(0x11);
                            let a = is_down(0x12);
                            let s = is_down(0x10);
                            let w = is_down(0x5B) || is_down(0x5C);
                            if c == st.ctrl && a == st.alt && s == st.shift && w == st.win {
                                let now = GetTickCount();
                                if now.wrapping_sub(st.last_trigger_tick) > 700 {
                                    if st.double_tap {
                                        let delta = now.wrapping_sub(st.last_tap_tick);
                                        if st.last_tap_tick != 0
                                            && delta >= 35
                                            && delta <= st.double_tap_ms
                                        {
                                            st.last_tap_tick = 0;
                                            st.last_trigger_tick = now;
                                            post_trigger_hwnd = st.target_hwnd;
                                        } else {
                                            st.last_tap_tick = now;
                                        }
                                    } else {
                                        st.last_trigger_tick = now;
                                        post_trigger_hwnd = st.target_hwnd;
                                    }
                                }
                            }
                        }
                    }
                }
            }

            if let Some((hwnd, vk_w, mods_l)) = post_capture {
                PostMessageW(hwnd as HWND, WM_APP_KEY_CAPTURED, vk_w, mods_l);
            }
            if post_trigger_hwnd != 0 {
                PostMessageW(post_trigger_hwnd as HWND, WM_APP_HOTKEY_TRIGGER, 0, 0);
            }
            if swallow {
                return 1;
            }
        }
    }
    CallNextHookEx(null_mut(), code, wparam, lparam)
}

pub fn install_hook(target_hwnd: HWND, cfg: &AppConfig) {
    configure_hook(cfg);
    let hmod = unsafe { GetModuleHandleW(null()) };
    let hook = unsafe { SetWindowsHookExW(WH_KEYBOARD_LL, Some(ll_keyboard_proc), hmod, 0) };
    if let Ok(mut st) = HOOK_STATE.lock() {
        st.hook = hook as isize;
        st.target_hwnd = target_hwnd as isize;
    }
}

pub fn configure_hook(cfg: &AppConfig) {
    if let Ok(mut st) = HOOK_STATE.lock() {
        st.enabled = cfg.enable_global_hotkey;
        st.vk = cfg.hotkey_vk;
        st.ctrl = cfg.hotkey_ctrl;
        st.alt = cfg.hotkey_alt;
        st.shift = cfg.hotkey_shift;
        st.win = cfg.hotkey_win;
        st.double_tap = cfg.hotkey_double_tap;
        st.double_tap_ms = cfg.hotkey_double_tap_ms.clamp(150, 1500) as u32;
        st.target_key_down = false;
        st.last_tap_tick = 0;
    }
}

pub fn start_capture(dialog_hwnd: HWND) {
    if let Ok(mut st) = HOOK_STATE.lock() {
        st.capture_hwnd = dialog_hwnd as isize;
        st.last_tap_tick = 0;
    }
}

pub fn stop_capture() {
    if let Ok(mut st) = HOOK_STATE.lock() {
        st.capture_hwnd = 0;
        st.last_tap_tick = 0;
    }
}

pub fn uninstall_hook() {
    let hook = if let Ok(mut st) = HOOK_STATE.lock() {
        let h = st.hook;
        st.hook = 0;
        st.capture_hwnd = 0;
        h
    } else {
        0
    };
    if hook != 0 {
        unsafe { UnhookWindowsHookEx(hook as HHOOK) };
    }
}
