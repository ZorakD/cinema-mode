use crate::config::AppConfig;
use crate::keybind::{format_keybind, start_capture, stop_capture, WM_APP_KEY_CAPTURED};
use crate::util::{from_wide_null, to_wide_null};
use std::mem::{size_of, zeroed};
use std::ptr::{null, null_mut};
use std::sync::Mutex;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute;
use windows_sys::Win32::Graphics::Gdi::{
    CreateFontW, CreateSolidBrush, DeleteObject, SetBkColor, SetTextColor, CLEARTYPE_QUALITY,
    CLIP_DEFAULT_PRECIS, DEFAULT_CHARSET, DEFAULT_PITCH, FW_BOLD, FW_NORMAL, HBRUSH, HDC,
    OUT_DEFAULT_PRECIS,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW,
    GetSystemMetrics, GetWindowTextW, LoadCursorW, RegisterClassExW, SendMessageW,
    SetForegroundWindow, SetWindowTextW, ShowWindow, TranslateMessage, BM_GETCHECK, BM_SETCHECK,
    BS_AUTOCHECKBOX, BS_AUTORADIOBUTTON, BS_PUSHBUTTON, ES_NUMBER, IDC_ARROW, MSG, SM_CXSCREEN,
    SM_CYSCREEN, SW_SHOW, WM_CLOSE, WM_COMMAND, WM_CTLCOLORBTN, WM_CTLCOLOREDIT,
    WM_CTLCOLORSTATIC, WM_SETFONT, WNDCLASSEXW, WS_BORDER, WS_CAPTION, WS_CHILD, WS_EX_TOPMOST,
    WS_GROUP, WS_SYSMENU, WS_TABSTOP, WS_VISIBLE,
};

fn rgb(r: u8, g: u8, b: u8) -> u32 {
    (r as u32) | ((g as u32) << 8) | ((b as u32) << 16)
}

unsafe fn enable_dark_titlebar(hwnd: HWND) {
    let val: u32 = 1;
    let _ = DwmSetWindowAttribute(hwnd, 20, &val as *const u32 as *const _, 4);
}

unsafe fn make_ui_font(size: i32, bold: bool) -> *mut core::ffi::c_void {
    let face = to_wide_null("Segoe UI");
    CreateFontW(
        -size,
        0,
        0,
        0,
        if bold { FW_BOLD as i32 } else { FW_NORMAL as i32 },
        0,
        0,
        0,
        DEFAULT_CHARSET as u32,
        OUT_DEFAULT_PRECIS as u32,
        CLIP_DEFAULT_PRECIS as u32,
        CLEARTYPE_QUALITY as u32,
        DEFAULT_PITCH as u32,
        face.as_ptr(),
    )
}

unsafe fn set_font(hwnd: HWND, font: *mut core::ffi::c_void) {
    SendMessageW(hwnd, WM_SETFONT, font as usize, 1);
}

unsafe fn is_checked(hwnd: HWND) -> bool {
    SendMessageW(hwnd, BM_GETCHECK, 0, 0) == 1
}

unsafe fn set_checked(hwnd: HWND, val: bool) {
    SendMessageW(hwnd, BM_SETCHECK, if val { 1 } else { 0 }, 0);
}

unsafe fn get_int(hwnd: HWND, fallback: i32, min: i32, max: i32) -> i32 {
    let mut buf = [0u16; 32];
    GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
    from_wide_null(&buf)
        .trim()
        .parse::<i32>()
        .unwrap_or(fallback)
        .clamp(min, max)
}

// =========================================================================
// 1. Keybind Settings Dialog
// =========================================================================

struct KbDlgState {
    open: bool,
    saved: bool,
    capturing: bool,
    enabled: bool,
    vk: i32,
    ctrl: bool,
    alt: bool,
    shift: bool,
    win: bool,
    double_tap: bool,
    double_tap_ms: i32,
    h_chk_enabled: isize,
    h_btn_capture: isize,
    h_rb_double: isize,
    h_rb_single: isize,
    h_edit_ms: isize,
    h_lbl_preview: isize,
    br_bg: isize,
    br_edit: isize,
}

static KB_DLG: Mutex<KbDlgState> = Mutex::new(KbDlgState {
    open: false,
    saved: false,
    capturing: false,
    enabled: true,
    vk: 0x13,
    ctrl: false,
    alt: false,
    shift: false,
    win: false,
    double_tap: true,
    double_tap_ms: 450,
    h_chk_enabled: 0,
    h_btn_capture: 0,
    h_rb_double: 0,
    h_rb_single: 0,
    h_edit_ms: 0,
    h_lbl_preview: 0,
    br_bg: 0,
    br_edit: 0,
});

const ID_KB_ENABLED: usize = 101;
const ID_KB_CAPTURE: usize = 102;
const ID_KB_DOUBLE: usize = 103;
const ID_KB_SINGLE: usize = 104;
const ID_KB_MS: usize = 105;
const ID_KB_RESET: usize = 106;
const ID_KB_CANCEL: usize = 107;
const ID_KB_SAVE: usize = 108;

unsafe fn kb_refresh_controls() {
    let (en, cap, vk, c, a, s, w, dt, hc, hb, hd, hs, hm, hp) = {
        let st = KB_DLG.lock().unwrap();
        (
            st.enabled,
            st.capturing,
            st.vk,
            st.ctrl,
            st.alt,
            st.shift,
            st.win,
            st.double_tap,
            st.h_chk_enabled as HWND,
            st.h_btn_capture as HWND,
            st.h_rb_double as HWND,
            st.h_rb_single as HWND,
            st.h_edit_ms as HWND,
            st.h_lbl_preview as HWND,
        )
    };
    let _ = hc;
    if cap {
        SetWindowTextW(hb, to_wide_null("Pulsa la tecla o combinación... (Esc cancela)").as_ptr());
    } else {
        let combo = format_keybind(true, vk, c, a, s, w, false);
        SetWindowTextW(hb, to_wide_null(&combo).as_ptr());
    }
    EnableWindow(hb, if en { 1 } else { 0 });
    EnableWindow(hd, if en { 1 } else { 0 });
    EnableWindow(hs, if en { 1 } else { 0 });
    EnableWindow(hm, if en && dt { 1 } else { 0 });

    let summary = format!("Atajo actual: {}", format_keybind(en, vk, c, a, s, w, dt));
    SetWindowTextW(hp, to_wide_null(&summary).as_ptr());
}

unsafe extern "system" fn kb_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_CTLCOLORSTATIC | WM_CTLCOLORBTN => {
            let hdc = wparam as HDC;
            let ctrl_hwnd = lparam as isize;
            let (br, is_preview) = {
                let st = KB_DLG.lock().unwrap();
                (st.br_bg as HBRUSH, ctrl_hwnd == st.h_lbl_preview)
            };
            SetBkColor(hdc, rgb(26, 26, 30));
            SetTextColor(
                hdc,
                if is_preview {
                    rgb(245, 158, 11)
                } else {
                    rgb(236, 236, 242)
                },
            );
            br as LRESULT
        }
        WM_CTLCOLOREDIT => {
            let hdc = wparam as HDC;
            let br = KB_DLG.lock().unwrap().br_edit as HBRUSH;
            SetBkColor(hdc, rgb(42, 42, 50));
            SetTextColor(hdc, rgb(255, 255, 255));
            br as LRESULT
        }
        WM_APP_KEY_CAPTURED => {
            let vk = wparam as i32;
            let mods = lparam as usize;
            let c = (mods & 1) != 0;
            let a = (mods & 2) != 0;
            let s = (mods & 4) != 0;
            let w = (mods & 8) != 0;
            let (hd, hs) = {
                let mut st = KB_DLG.lock().unwrap();
                st.capturing = false;
                if vk != 0x1B {
                    st.vk = vk;
                    st.ctrl = c;
                    st.alt = a;
                    st.shift = s;
                    st.win = w;
                    st.double_tap = !(c || a || s || w);
                }
                (st.h_rb_double as HWND, st.h_rb_single as HWND)
            };
            let dt = KB_DLG.lock().unwrap().double_tap;
            set_checked(hd, dt);
            set_checked(hs, !dt);
            kb_refresh_controls();
            0
        }
        WM_COMMAND => {
            let id = wparam & 0xFFFF;
            match id {
                ID_KB_ENABLED => {
                    let h = KB_DLG.lock().unwrap().h_chk_enabled as HWND;
                    KB_DLG.lock().unwrap().enabled = is_checked(h);
                    kb_refresh_controls();
                }
                ID_KB_CAPTURE => {
                    let now_cap = {
                        let mut st = KB_DLG.lock().unwrap();
                        st.capturing = !st.capturing;
                        st.capturing
                    };
                    if now_cap {
                        start_capture(hwnd);
                    } else {
                        stop_capture();
                    }
                    kb_refresh_controls();
                }
                ID_KB_DOUBLE | ID_KB_SINGLE => {
                    let hd = KB_DLG.lock().unwrap().h_rb_double as HWND;
                    KB_DLG.lock().unwrap().double_tap = is_checked(hd);
                    kb_refresh_controls();
                }
                ID_KB_RESET => {
                    stop_capture();
                    let (hc, hd, hs, hm) = {
                        let mut st = KB_DLG.lock().unwrap();
                        st.capturing = false;
                        st.enabled = true;
                        st.vk = 0x13;
                        st.ctrl = false;
                        st.alt = false;
                        st.shift = false;
                        st.win = false;
                        st.double_tap = true;
                        st.double_tap_ms = 450;
                        (
                            st.h_chk_enabled as HWND,
                            st.h_rb_double as HWND,
                            st.h_rb_single as HWND,
                            st.h_edit_ms as HWND,
                        )
                    };
                    set_checked(hc, true);
                    set_checked(hd, true);
                    set_checked(hs, false);
                    SetWindowTextW(hm, to_wide_null("450").as_ptr());
                    kb_refresh_controls();
                }
                ID_KB_SAVE => {
                    stop_capture();
                    let hm = KB_DLG.lock().unwrap().h_edit_ms as HWND;
                    let ms = get_int(hm, 450, 150, 1200);
                    {
                        let mut st = KB_DLG.lock().unwrap();
                        st.double_tap_ms = ms;
                        st.saved = true;
                        st.open = false;
                    }
                    DestroyWindow(hwnd);
                }
                ID_KB_CANCEL => {
                    stop_capture();
                    KB_DLG.lock().unwrap().open = false;
                    DestroyWindow(hwnd);
                }
                _ => {}
            }
            0
        }
        WM_CLOSE => {
            stop_capture();
            KB_DLG.lock().unwrap().open = false;
            DestroyWindow(hwnd);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

pub fn show_keybind_dialog(cfg: &mut AppConfig) -> bool {
    let class_name = to_wide_null("CinemaModeKeybindDlgClass");
    let hinst = unsafe { GetModuleHandleW(null()) };
    let br_bg = unsafe { CreateSolidBrush(rgb(26, 26, 30)) };
    let br_edit = unsafe { CreateSolidBrush(rgb(42, 42, 50)) };

    {
        let mut st = KB_DLG.lock().unwrap();
        if st.open {
            return false;
        }
        st.open = true;
        st.saved = false;
        st.capturing = false;
        st.enabled = cfg.enable_global_hotkey;
        st.vk = if cfg.hotkey_vk > 0 { cfg.hotkey_vk } else { 0x13 };
        st.ctrl = cfg.hotkey_ctrl;
        st.alt = cfg.hotkey_alt;
        st.shift = cfg.hotkey_shift;
        st.win = cfg.hotkey_win;
        st.double_tap = cfg.hotkey_double_tap;
        st.double_tap_ms = cfg.hotkey_double_tap_ms.clamp(150, 1200);
        st.br_bg = br_bg as isize;
        st.br_edit = br_edit as isize;
    }

    let wc = WNDCLASSEXW {
        cbSize: size_of::<WNDCLASSEXW>() as u32,
        style: 0,
        lpfnWndProc: Some(kb_wnd_proc),
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: hinst,
        hIcon: null_mut(),
        hCursor: unsafe { LoadCursorW(null_mut(), IDC_ARROW) },
        hbrBackground: br_bg,
        lpszMenuName: null(),
        lpszClassName: class_name.as_ptr(),
        hIconSm: null_mut(),
    };
    unsafe { RegisterClassExW(&wc) };

    let w = 400;
    let h = 330;
    let sx = unsafe { GetSystemMetrics(SM_CXSCREEN) };
    let sy = unsafe { GetSystemMetrics(SM_CYSCREEN) };

    let hwnd = unsafe {
        CreateWindowExW(
            WS_EX_TOPMOST,
            class_name.as_ptr(),
            to_wide_null("Atajo de teclado — Cinema Mode").as_ptr(),
            WS_CAPTION | WS_SYSMENU | WS_VISIBLE,
            (sx - w) / 2,
            (sy - h) / 2,
            w,
            h,
            null_mut(),
            null_mut(),
            hinst,
            null(),
        )
    };
    unsafe { enable_dark_titlebar(hwnd) };

    let f_norm = unsafe { make_ui_font(14, false) };
    let f_bold = unsafe { make_ui_font(14, true) };
    let f_small = unsafe { make_ui_font(12, false) };

    let btn_cls = to_wide_null("BUTTON");
    let sta_cls = to_wide_null("STATIC");
    let edt_cls = to_wide_null("EDIT");

    unsafe {
        let h_chk = CreateWindowExW(
            0, btn_cls.as_ptr(), to_wide_null("Activar atajo de teclado global").as_ptr(),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_AUTOCHECKBOX as u32,
            18, 16, 350, 24, hwnd, ID_KB_ENABLED as _, hinst, null(),
        );
        set_font(h_chk, f_bold);
        set_checked(h_chk, cfg.enable_global_hotkey);

        let h_l1 = CreateWindowExW(
            0, sta_cls.as_ptr(), to_wide_null("Tecla o combinación (clic para capturar):").as_ptr(),
            WS_CHILD | WS_VISIBLE,
            18, 48, 350, 20, hwnd, null_mut(), hinst, null(),
        );
        set_font(h_l1, f_norm);

        let h_cap = CreateWindowExW(
            0, btn_cls.as_ptr(), to_wide_null("Pause / Break").as_ptr(),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_PUSHBUTTON as u32,
            18, 72, 348, 36, hwnd, ID_KB_CAPTURE as _, hinst, null(),
        );
        set_font(h_cap, f_bold);

        let h_rb_d = CreateWindowExW(
            0, btn_cls.as_ptr(), to_wide_null("Doble pulsación (ideal para 1 tecla como Pause / Break)").as_ptr(),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP | WS_GROUP | BS_AUTORADIOBUTTON as u32,
            18, 120, 354, 22, hwnd, ID_KB_DOUBLE as _, hinst, null(),
        );
        set_font(h_rb_d, f_norm);
        set_checked(h_rb_d, cfg.hotkey_double_tap);

        let h_rb_s = CreateWindowExW(
            0, btn_cls.as_ptr(), to_wide_null("Pulsación simple (ideal para Ctrl/Alt + tecla)").as_ptr(),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_AUTORADIOBUTTON as u32,
            18, 146, 354, 22, hwnd, ID_KB_SINGLE as _, hinst, null(),
        );
        set_font(h_rb_s, f_norm);
        set_checked(h_rb_s, !cfg.hotkey_double_tap);

        let h_l2 = CreateWindowExW(
            0, sta_cls.as_ptr(), to_wide_null("Tiempo máx. entre pulsaciones (ms):").as_ptr(),
            WS_CHILD | WS_VISIBLE,
            34, 178, 240, 22, hwnd, null_mut(), hinst, null(),
        );
        set_font(h_l2, f_small);

        let ms_str = cfg.hotkey_double_tap_ms.clamp(150, 1200).to_string();
        let h_ms = CreateWindowExW(
            0, edt_cls.as_ptr(), to_wide_null(&ms_str).as_ptr(),
            WS_CHILD | WS_VISIBLE | WS_BORDER | WS_TABSTOP | ES_NUMBER as u32,
            286, 175, 80, 24, hwnd, ID_KB_MS as _, hinst, null(),
        );
        set_font(h_ms, f_norm);

        let h_prev = CreateWindowExW(
            0, sta_cls.as_ptr(), to_wide_null("").as_ptr(),
            WS_CHILD | WS_VISIBLE,
            18, 212, 348, 22, hwnd, null_mut(), hinst, null(),
        );
        set_font(h_prev, f_bold);

        let h_rst = CreateWindowExW(
            0, btn_cls.as_ptr(), to_wide_null("2× Pause").as_ptr(),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_PUSHBUTTON as u32,
            18, 248, 92, 30, hwnd, ID_KB_RESET as _, hinst, null(),
        );
        set_font(h_rst, f_norm);

        let h_can = CreateWindowExW(
            0, btn_cls.as_ptr(), to_wide_null("Cancelar").as_ptr(),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_PUSHBUTTON as u32,
            184, 248, 86, 30, hwnd, ID_KB_CANCEL as _, hinst, null(),
        );
        set_font(h_can, f_norm);

        let h_sav = CreateWindowExW(
            0, btn_cls.as_ptr(), to_wide_null("Guardar").as_ptr(),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_PUSHBUTTON as u32,
            278, 248, 88, 30, hwnd, ID_KB_SAVE as _, hinst, null(),
        );
        set_font(h_sav, f_bold);

        {
            let mut st = KB_DLG.lock().unwrap();
            st.h_chk_enabled = h_chk as isize;
            st.h_btn_capture = h_cap as isize;
            st.h_rb_double = h_rb_d as isize;
            st.h_rb_single = h_rb_s as isize;
            st.h_edit_ms = h_ms as isize;
            st.h_lbl_preview = h_prev as isize;
        }
        kb_refresh_controls();
        ShowWindow(hwnd, SW_SHOW);
        SetForegroundWindow(hwnd);

        let mut msg: MSG = zeroed();
        while KB_DLG.lock().unwrap().open && GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        DeleteObject(f_norm);
        DeleteObject(f_bold);
        DeleteObject(f_small);
        DeleteObject(br_bg);
        DeleteObject(br_edit);
    }

    let st = KB_DLG.lock().unwrap();
    if st.saved {
        cfg.enable_global_hotkey = st.enabled;
        cfg.hotkey_vk = st.vk;
        cfg.hotkey_ctrl = st.ctrl;
        cfg.hotkey_alt = st.alt;
        cfg.hotkey_shift = st.shift;
        cfg.hotkey_win = st.win;
        cfg.hotkey_double_tap = st.double_tap;
        cfg.hotkey_double_tap_ms = st.double_tap_ms;
        true
    } else {
        false
    }
}

// =========================================================================
// 2. Automation Settings Dialog
// =========================================================================

struct AutoDlgState {
    open: bool,
    saved: bool,
    auto_enter: bool,
    idle_min: i32,
    strict_idle: bool,
    max_cpu: i32,
    auto_wake: bool,
    wake_sec: i32,
    manage_media: bool,
    media_close_min: i32,
    h_chk_enter: isize,
    h_edt_min: isize,
    h_chk_strict: isize,
    h_edt_cpu: isize,
    h_chk_wake: isize,
    h_edt_wake: isize,
    h_chk_media: isize,
    h_edt_media: isize,
    br_bg: isize,
    br_edit: isize,
}

static AUTO_DLG: Mutex<AutoDlgState> = Mutex::new(AutoDlgState {
    open: false,
    saved: false,
    auto_enter: true,
    idle_min: 5,
    strict_idle: true,
    max_cpu: 20,
    auto_wake: true,
    wake_sec: 10,
    manage_media: true,
    media_close_min: 5,
    h_chk_enter: 0,
    h_edt_min: 0,
    h_chk_strict: 0,
    h_edt_cpu: 0,
    h_chk_wake: 0,
    h_edt_wake: 0,
    h_chk_media: 0,
    h_edt_media: 0,
    br_bg: 0,
    br_edit: 0,
});

const ID_AU_ENTER: usize = 201;
const ID_AU_STRICT: usize = 202;
const ID_AU_WAKE: usize = 203;
const ID_AU_MEDIA: usize = 204;
const ID_AU_CANCEL: usize = 205;
const ID_AU_SAVE: usize = 206;

unsafe fn auto_refresh_enabled() {
    let (ae, si, aw, mm, em, cs, ec, ew, emd) = {
        let st = AUTO_DLG.lock().unwrap();
        (
            st.auto_enter,
            st.strict_idle,
            st.auto_wake,
            st.manage_media,
            st.h_edt_min as HWND,
            st.h_chk_strict as HWND,
            st.h_edt_cpu as HWND,
            st.h_edt_wake as HWND,
            st.h_edt_media as HWND,
        )
    };
    EnableWindow(em, if ae { 1 } else { 0 });
    EnableWindow(cs, if ae { 1 } else { 0 });
    EnableWindow(ec, if ae && si { 1 } else { 0 });
    EnableWindow(ew, if aw { 1 } else { 0 });
    EnableWindow(emd, if mm { 1 } else { 0 });
}

unsafe extern "system" fn auto_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_CTLCOLORSTATIC | WM_CTLCOLORBTN => {
            let hdc = wparam as HDC;
            let br = AUTO_DLG.lock().unwrap().br_bg as HBRUSH;
            SetBkColor(hdc, rgb(26, 26, 30));
            SetTextColor(hdc, rgb(236, 236, 242));
            br as LRESULT
        }
        WM_CTLCOLOREDIT => {
            let hdc = wparam as HDC;
            let br = AUTO_DLG.lock().unwrap().br_edit as HBRUSH;
            SetBkColor(hdc, rgb(42, 42, 50));
            SetTextColor(hdc, rgb(255, 255, 255));
            br as LRESULT
        }
        WM_COMMAND => {
            let id = wparam & 0xFFFF;
            match id {
                ID_AU_ENTER => {
                    let h = AUTO_DLG.lock().unwrap().h_chk_enter as HWND;
                    AUTO_DLG.lock().unwrap().auto_enter = is_checked(h);
                    auto_refresh_enabled();
                }
                ID_AU_STRICT => {
                    let h = AUTO_DLG.lock().unwrap().h_chk_strict as HWND;
                    AUTO_DLG.lock().unwrap().strict_idle = is_checked(h);
                    auto_refresh_enabled();
                }
                ID_AU_WAKE => {
                    let h = AUTO_DLG.lock().unwrap().h_chk_wake as HWND;
                    AUTO_DLG.lock().unwrap().auto_wake = is_checked(h);
                    auto_refresh_enabled();
                }
                ID_AU_MEDIA => {
                    let h = AUTO_DLG.lock().unwrap().h_chk_media as HWND;
                    AUTO_DLG.lock().unwrap().manage_media = is_checked(h);
                    auto_refresh_enabled();
                }
                ID_AU_SAVE => {
                    let (em, ec, ew, emd) = {
                        let st = AUTO_DLG.lock().unwrap();
                        (
                            st.h_edt_min as HWND,
                            st.h_edt_cpu as HWND,
                            st.h_edt_wake as HWND,
                            st.h_edt_media as HWND,
                        )
                    };
                    let v_min = get_int(em, 5, 1, 120);
                    let v_cpu = get_int(ec, 20, 5, 90);
                    let v_wake = get_int(ew, 10, 3, 120);
                    let v_med = get_int(emd, 5, 1, 120);
                    {
                        let mut st = AUTO_DLG.lock().unwrap();
                        st.idle_min = v_min;
                        st.max_cpu = v_cpu;
                        st.wake_sec = v_wake;
                        st.media_close_min = v_med;
                        st.saved = true;
                        st.open = false;
                    }
                    DestroyWindow(hwnd);
                }
                ID_AU_CANCEL => {
                    AUTO_DLG.lock().unwrap().open = false;
                    DestroyWindow(hwnd);
                }
                _ => {}
            }
            0
        }
        WM_CLOSE => {
            AUTO_DLG.lock().unwrap().open = false;
            DestroyWindow(hwnd);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

pub fn show_automation_dialog(cfg: &mut AppConfig) -> bool {
    let class_name = to_wide_null("CinemaModeAutoDlgClass");
    let hinst = unsafe { GetModuleHandleW(null()) };
    let br_bg = unsafe { CreateSolidBrush(rgb(26, 26, 30)) };
    let br_edit = unsafe { CreateSolidBrush(rgb(42, 42, 50)) };

    {
        let mut st = AUTO_DLG.lock().unwrap();
        if st.open {
            return false;
        }
        st.open = true;
        st.saved = false;
        st.auto_enter = cfg.auto_enter_cinema_on_idle;
        st.idle_min = cfg.auto_enter_idle_minutes.clamp(1, 120);
        st.strict_idle = cfg.require_no_open_apps_and_low_cpu;
        st.max_cpu = cfg.max_cpu_percent_for_auto_idle.clamp(5, 90);
        st.auto_wake = cfg.auto_wake_on_activity;
        st.wake_sec = cfg.auto_wake_active_seconds.clamp(3, 120);
        st.manage_media = cfg.manage_media_server_in_cinema_mode;
        st.media_close_min = cfg.media_server_close_delay_minutes.clamp(1, 120);
        st.br_bg = br_bg as isize;
        st.br_edit = br_edit as isize;
    }

    let wc = WNDCLASSEXW {
        cbSize: size_of::<WNDCLASSEXW>() as u32,
        style: 0,
        lpfnWndProc: Some(auto_wnd_proc),
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: hinst,
        hIcon: null_mut(),
        hCursor: unsafe { LoadCursorW(null_mut(), IDC_ARROW) },
        hbrBackground: br_bg,
        lpszMenuName: null(),
        lpszClassName: class_name.as_ptr(),
        hIconSm: null_mut(),
    };
    unsafe { RegisterClassExW(&wc) };

    let w = 448;
    let h = 398;
    let sx = unsafe { GetSystemMetrics(SM_CXSCREEN) };
    let sy = unsafe { GetSystemMetrics(SM_CYSCREEN) };

    let hwnd = unsafe {
        CreateWindowExW(
            WS_EX_TOPMOST,
            class_name.as_ptr(),
            to_wide_null("Automatización — Cinema Mode").as_ptr(),
            WS_CAPTION | WS_SYSMENU | WS_VISIBLE,
            (sx - w) / 2,
            (sy - h) / 2,
            w,
            h,
            null_mut(),
            null_mut(),
            hinst,
            null(),
        )
    };
    unsafe { enable_dark_titlebar(hwnd) };

    let f_norm = unsafe { make_ui_font(14, false) };
    let f_bold = unsafe { make_ui_font(14, true) };
    let f_small = unsafe { make_ui_font(12, false) };

    let btn_cls = to_wide_null("BUTTON");
    let sta_cls = to_wide_null("STATIC");
    let edt_cls = to_wide_null("EDIT");

    unsafe {
        let h_ce = CreateWindowExW(
            0, btn_cls.as_ptr(), to_wide_null("Entrar a Cinema Mode automáticamente por inactividad").as_ptr(),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_AUTOCHECKBOX as u32,
            18, 16, 405, 22, hwnd, ID_AU_ENTER as _, hinst, null(),
        );
        set_font(h_ce, f_bold);
        set_checked(h_ce, cfg.auto_enter_cinema_on_idle);

        let h_l1 = CreateWindowExW(
            0, sta_cls.as_ptr(), to_wide_null("Minutos sin teclado/mouse (incluye al encender):").as_ptr(),
            WS_CHILD | WS_VISIBLE,
            36, 46, 296, 20, hwnd, null_mut(), hinst, null(),
        );
        set_font(h_l1, f_small);

        let h_em = CreateWindowExW(
            0, edt_cls.as_ptr(), to_wide_null(&cfg.auto_enter_idle_minutes.clamp(1, 120).to_string()).as_ptr(),
            WS_CHILD | WS_VISIBLE | WS_BORDER | WS_TABSTOP | ES_NUMBER as u32,
            344, 43, 70, 24, hwnd, null_mut(), hinst, null(),
        );
        set_font(h_em, f_norm);

        let h_cs = CreateWindowExW(
            0, btn_cls.as_ptr(), to_wide_null("Solo si no hay ventanas/juegos ni pantalla completa").as_ptr(),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_AUTOCHECKBOX as u32,
            36, 74, 385, 22, hwnd, ID_AU_STRICT as _, hinst, null(),
        );
        set_font(h_cs, f_norm);
        set_checked(h_cs, cfg.require_no_open_apps_and_low_cpu);

        let h_l2 = CreateWindowExW(
            0, sta_cls.as_ptr(), to_wide_null("No activar si el uso de CPU supera (%):").as_ptr(),
            WS_CHILD | WS_VISIBLE,
            54, 104, 275, 20, hwnd, null_mut(), hinst, null(),
        );
        set_font(h_l2, f_small);

        let h_ec = CreateWindowExW(
            0, edt_cls.as_ptr(), to_wide_null(&cfg.max_cpu_percent_for_auto_idle.clamp(5, 90).to_string()).as_ptr(),
            WS_CHILD | WS_VISIBLE | WS_BORDER | WS_TABSTOP | ES_NUMBER as u32,
            344, 101, 70, 24, hwnd, null_mut(), hinst, null(),
        );
        set_font(h_ec, f_norm);

        let h_cw = CreateWindowExW(
            0, btn_cls.as_ptr(), to_wide_null("Volver a Ultimate automáticamente al usar el PC").as_ptr(),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_AUTOCHECKBOX as u32,
            18, 146, 405, 22, hwnd, ID_AU_WAKE as _, hinst, null(),
        );
        set_font(h_cw, f_bold);
        set_checked(h_cw, cfg.auto_wake_on_activity);

        let h_l3 = CreateWindowExW(
            0, sta_cls.as_ptr(), to_wide_null("Segundos de uso seguido (ignora roces accidentales):").as_ptr(),
            WS_CHILD | WS_VISIBLE,
            36, 176, 300, 20, hwnd, null_mut(), hinst, null(),
        );
        set_font(h_l3, f_small);

        let h_ew = CreateWindowExW(
            0, edt_cls.as_ptr(), to_wide_null(&cfg.auto_wake_active_seconds.clamp(3, 120).to_string()).as_ptr(),
            WS_CHILD | WS_VISIBLE | WS_BORDER | WS_TABSTOP | ES_NUMBER as u32,
            344, 173, 70, 24, hwnd, null_mut(), hinst, null(),
        );
        set_font(h_ew, f_norm);

        let h_cm = CreateWindowExW(
            0, btn_cls.as_ptr(), to_wide_null("Cerrar servidor multimedia en Ultimate si no se usa").as_ptr(),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_AUTOCHECKBOX as u32,
            18, 218, 405, 22, hwnd, ID_AU_MEDIA as _, hinst, null(),
        );
        set_font(h_cm, f_bold);
        set_checked(h_cm, cfg.manage_media_server_in_cinema_mode);

        let h_l4 = CreateWindowExW(
            0, sta_cls.as_ptr(), to_wide_null("Minutos de uso en Ultimate antes de cerrarlo:").as_ptr(),
            WS_CHILD | WS_VISIBLE,
            36, 248, 296, 20, hwnd, null_mut(), hinst, null(),
        );
        set_font(h_l4, f_small);

        let h_emd = CreateWindowExW(
            0, edt_cls.as_ptr(), to_wide_null(&cfg.media_server_close_delay_minutes.clamp(1, 120).to_string()).as_ptr(),
            WS_CHILD | WS_VISIBLE | WS_BORDER | WS_TABSTOP | ES_NUMBER as u32,
            344, 245, 70, 24, hwnd, null_mut(), hinst, null(),
        );
        set_font(h_emd, f_norm);

        let h_note = CreateWindowExW(
            0, sta_cls.as_ptr(),
            to_wide_null("Solo se cierra si no hay reproducciones, escaneos ni actualizaciones.\r\nSe abre automáticamente al entrar en Cinema Mode.").as_ptr(),
            WS_CHILD | WS_VISIBLE,
            36, 276, 385, 34, hwnd, null_mut(), hinst, null(),
        );
        set_font(h_note, f_small);

        let h_can = CreateWindowExW(
            0, btn_cls.as_ptr(), to_wide_null("Cancelar").as_ptr(),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_PUSHBUTTON as u32,
            234, 322, 86, 30, hwnd, ID_AU_CANCEL as _, hinst, null(),
        );
        set_font(h_can, f_norm);

        let h_sav = CreateWindowExW(
            0, btn_cls.as_ptr(), to_wide_null("Guardar").as_ptr(),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_PUSHBUTTON as u32,
            328, 322, 86, 30, hwnd, ID_AU_SAVE as _, hinst, null(),
        );
        set_font(h_sav, f_bold);

        {
            let mut st = AUTO_DLG.lock().unwrap();
            st.h_chk_enter = h_ce as isize;
            st.h_edt_min = h_em as isize;
            st.h_chk_strict = h_cs as isize;
            st.h_edt_cpu = h_ec as isize;
            st.h_chk_wake = h_cw as isize;
            st.h_edt_wake = h_ew as isize;
            st.h_chk_media = h_cm as isize;
            st.h_edt_media = h_emd as isize;
        }
        auto_refresh_enabled();
        ShowWindow(hwnd, SW_SHOW);
        SetForegroundWindow(hwnd);

        let mut msg: MSG = zeroed();
        while AUTO_DLG.lock().unwrap().open && GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        DeleteObject(f_norm);
        DeleteObject(f_bold);
        DeleteObject(f_small);
        DeleteObject(br_bg);
        DeleteObject(br_edit);
    }

    let st = AUTO_DLG.lock().unwrap();
    if st.saved {
        cfg.auto_enter_cinema_on_idle = st.auto_enter;
        cfg.auto_enter_idle_minutes = st.idle_min;
        cfg.require_no_open_apps_and_low_cpu = st.strict_idle;
        cfg.max_cpu_percent_for_auto_idle = st.max_cpu;
        cfg.auto_wake_on_activity = st.auto_wake;
        cfg.auto_wake_active_seconds = st.wake_sec;
        cfg.manage_media_server_in_cinema_mode = st.manage_media;
        cfg.media_server_close_delay_minutes = st.media_close_min;
        true
    } else {
        false
    }
}
