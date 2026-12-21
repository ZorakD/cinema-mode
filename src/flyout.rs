use crate::util::to_wide_null;
use std::mem::{size_of, zeroed};
use std::ptr::{null, null_mut};
use std::sync::Mutex;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute;
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, CreateFontW, CreatePen,
    CreateSolidBrush, DeleteDC, DeleteObject, DrawTextW, Ellipse, EndPaint, FillRect,
    GetMonitorInfoW, InvalidateRect, LineTo, MonitorFromPoint, MoveToEx, Polygon, RoundRect,
    SelectObject, SetBkMode, SetTextColor, CLEARTYPE_QUALITY, DEFAULT_CHARSET,
    DEFAULT_PITCH, DT_CENTER, DT_LEFT, DT_SINGLELINE, DT_VCENTER, FW_BOLD, FW_NORMAL, HDC,
    MONITORINFO, MONITOR_DEFAULTTONEAREST, OUT_DEFAULT_PRECIS, PAINTSTRUCT, PS_SOLID, SRCCOPY,
    TRANSPARENT, CLIP_DEFAULT_PRECIS,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT, VK_ESCAPE,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, GetCursorPos, LoadCursorW, PostMessageW, PostQuitMessage,
    RegisterClassExW, SetForegroundWindow, SetWindowPos, ShowWindow, IDC_HAND, SWP_NOACTIVATE,
    SWP_SHOWWINDOW, SW_HIDE, SW_SHOW, WA_INACTIVE, WM_ACTIVATE, WM_KEYDOWN, WM_LBUTTONUP,
    WM_MOUSEMOVE, WM_PAINT, WNDCLASSEXW, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

const WM_MOUSELEAVE: u32 = 0x02A3;

pub const WM_APP_MENU_ACTION: u32 = 0x8000 + 30;

pub const ACT_CINEMA: usize = 1;
pub const ACT_ULTIMATE: usize = 2;
pub const ACT_SCREEN_OFF_NOW: usize = 3;
pub const ACT_TOGGLE_SCREEN_OFF: usize = 4;
pub const ACT_TOGGLE_RGB_OFF: usize = 5;
pub const ACT_TOGGLE_CLOSE_OTHER: usize = 6;
pub const ACT_TOGGLE_AUTOSTART: usize = 7;
pub const ACT_OPEN_AUTOMATION: usize = 8;
pub const ACT_OPEN_KEYBIND: usize = 9;
pub const ACT_OPEN_CONFIG: usize = 10;
pub const ACT_RELOAD_CONFIG: usize = 11;
pub const ACT_EXIT: usize = 12;

#[derive(Clone, Default)]
pub struct FlyoutModel {
    pub is_cinema: bool,
    pub is_ultimate: bool,
    pub status_text: String,
    pub opt_screen_off: bool,
    pub opt_rgb_off: bool,
    pub opt_close_other: bool,
    pub opt_autostart: bool,
    pub automation_label: String,
    pub keybind_label: String,
}

#[derive(Clone)]
struct MenuRow {
    action: usize,
    label: String,
    checked: Option<bool>,
    separator_before: bool,
}

struct FlyoutState {
    hwnd: isize,
    owner_hwnd: isize,
    model: FlyoutModel,
    hover_id: usize, // 0 = none, 1..=12 = action id
    tracking_mouse: bool,
}

static FLYOUT: Mutex<FlyoutState> = Mutex::new(FlyoutState {
    hwnd: 0,
    owner_hwnd: 0,
    model: FlyoutModel {
        is_cinema: false,
        is_ultimate: false,
        status_text: String::new(),
        opt_screen_off: true,
        opt_rgb_off: true,
        opt_close_other: true,
        opt_autostart: true,
        automation_label: String::new(),
        keybind_label: String::new(),
    },
    hover_id: 0,
    tracking_mouse: false,
});

const FLYOUT_W: i32 = 316;
const CARD_Y: i32 = 10;
const CARD_H: i32 = 76;
const CARD_W: i32 = 144;
const CARD_LEFT_X: i32 = 10;
const CARD_RIGHT_X: i32 = 162;
const STATUS_Y: i32 = 94;
const STATUS_H: i32 = 22;
const LIST_START_Y: i32 = 122;
const ROW_H: i32 = 28;
const SEP_H: i32 = 9;

fn rgb(r: u8, g: u8, b: u8) -> u32 {
    (r as u32) | ((g as u32) << 8) | ((b as u32) << 16)
}

fn build_rows(m: &FlyoutModel) -> Vec<MenuRow> {
    vec![
        MenuRow {
            action: ACT_SCREEN_OFF_NOW,
            label: "Apagar pantalla ahora".to_string(),
            checked: None,
            separator_before: true,
        },
        MenuRow {
            action: ACT_TOGGLE_SCREEN_OFF,
            label: "Apagar pantalla al activar Cinema Mode".to_string(),
            checked: Some(m.opt_screen_off),
            separator_before: true,
        },
        MenuRow {
            action: ACT_TOGGLE_RGB_OFF,
            label: "Apagar luces RGB (teclado / mouse)".to_string(),
            checked: Some(m.opt_rgb_off),
            separator_before: false,
        },
        MenuRow {
            action: ACT_TOGGLE_CLOSE_OTHER,
            label: "Cerrar también navegadores/ventanas".to_string(),
            checked: Some(m.opt_close_other),
            separator_before: false,
        },
        MenuRow {
            action: ACT_TOGGLE_AUTOSTART,
            label: "Iniciar con Windows".to_string(),
            checked: Some(m.opt_autostart),
            separator_before: false,
        },
        MenuRow {
            action: ACT_OPEN_AUTOMATION,
            label: m.automation_label.clone(),
            checked: None,
            separator_before: false,
        },
        MenuRow {
            action: ACT_OPEN_KEYBIND,
            label: m.keybind_label.clone(),
            checked: None,
            separator_before: false,
        },
        MenuRow {
            action: ACT_OPEN_CONFIG,
            label: "Editar lista de apps (config.json)".to_string(),
            checked: None,
            separator_before: false,
        },
        MenuRow {
            action: ACT_RELOAD_CONFIG,
            label: "Recargar configuración".to_string(),
            checked: None,
            separator_before: false,
        },
        MenuRow {
            action: ACT_EXIT,
            label: "Salir".to_string(),
            checked: None,
            separator_before: true,
        },
    ]
}

fn compute_flyout_height(rows: &[MenuRow]) -> i32 {
    let mut y = LIST_START_Y;
    for r in rows {
        if r.separator_before {
            y += SEP_H;
        }
        y += ROW_H;
    }
    y + 8
}

fn hit_test(x: i32, y: i32, rows: &[MenuRow]) -> usize {
    if y >= CARD_Y && y <= CARD_Y + CARD_H {
        if x >= CARD_LEFT_X && x <= CARD_LEFT_X + CARD_W {
            return ACT_CINEMA;
        }
        if x >= CARD_RIGHT_X && x <= CARD_RIGHT_X + CARD_W {
            return ACT_ULTIMATE;
        }
    }
    let mut cy = LIST_START_Y;
    for r in rows {
        if r.separator_before {
            cy += SEP_H;
        }
        if y >= cy && y < cy + ROW_H && x >= 6 && x <= FLYOUT_W - 6 {
            return r.action;
        }
        cy += ROW_H;
    }
    0
}

unsafe fn make_font(height: i32, bold: bool) -> *mut core::ffi::c_void {
    let face = to_wide_null("Segoe UI");
    CreateFontW(
        -height,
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

unsafe fn draw_card(
    hdc: HDC,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    title: &str,
    sub: &str,
    is_play: bool,
    is_active: bool,
    is_hovered: bool,
    accent: u32,
    active_fill: u32,
    f_title: *mut core::ffi::c_void,
    f_sub: *mut core::ffi::c_void,
) {
    let fill = if is_active {
        active_fill
    } else if is_hovered {
        rgb(48, 48, 56)
    } else {
        rgb(38, 38, 44)
    };
    let border = if is_active {
        accent
    } else if is_hovered {
        rgb(108, 108, 122)
    } else {
        rgb(62, 62, 70)
    };
    let border_w = if is_active { 2 } else { 1 };

    let hbr = CreateSolidBrush(fill);
    let hpen = CreatePen(PS_SOLID, border_w, border);
    let old_br = SelectObject(hdc, hbr);
    let old_pen = SelectObject(hdc, hpen);
    RoundRect(hdc, x, y, x + w, y + h, 14, 14);
    SelectObject(hdc, old_br);
    SelectObject(hdc, old_pen);
    DeleteObject(hbr);
    DeleteObject(hpen);

    // Icon badge circle
    let isz = 24;
    let ix = x + (w - isz) / 2;
    let iy = y + 9;
    let ibg = if is_active { accent } else { rgb(58, 58, 66) };
    let ifg = if is_active {
        rgb(20, 20, 24)
    } else {
        rgb(220, 220, 228)
    };

    let br_icon = CreateSolidBrush(ibg);
    let pen_icon = CreatePen(PS_SOLID, 1, ibg);
    let ob = SelectObject(hdc, br_icon);
    let op = SelectObject(hdc, pen_icon);
    Ellipse(hdc, ix, iy, ix + isz, iy + isz);
    SelectObject(hdc, ob);
    SelectObject(hdc, op);
    DeleteObject(br_icon);
    DeleteObject(pen_icon);

    let br_fg = CreateSolidBrush(ifg);
    let pen_fg = CreatePen(PS_SOLID, 1, ifg);
    let ob2 = SelectObject(hdc, br_fg);
    let op2 = SelectObject(hdc, pen_fg);
    if is_play {
        let tri = [
            POINT { x: ix + 9, y: iy + 6 },
            POINT { x: ix + 18, y: iy + 12 },
            POINT { x: ix + 9, y: iy + 18 },
        ];
        Polygon(hdc, tri.as_ptr(), tri.len() as i32);
    } else {
        let bolt = [
            POINT { x: ix + 13, y: iy + 4 },
            POINT { x: ix + 7, y: iy + 13 },
            POINT { x: ix + 12, y: iy + 13 },
            POINT { x: ix + 10, y: iy + 20 },
            POINT { x: ix + 17, y: iy + 11 },
            POINT { x: ix + 12, y: iy + 11 },
        ];
        Polygon(hdc, bolt.as_ptr(), bolt.len() as i32);
    }
    SelectObject(hdc, ob2);
    SelectObject(hdc, op2);
    DeleteObject(br_fg);
    DeleteObject(pen_fg);

    // Title + subtitle
    SetBkMode(hdc, TRANSPARENT as i32);
    SelectObject(hdc, f_title);
    SetTextColor(hdc, if is_active { rgb(255, 255, 255) } else { rgb(232, 232, 238) });
    let mut rt = RECT {
        left: x + 4,
        top: y + 37,
        right: x + w - 4,
        bottom: y + 55,
    };
    let wt = to_wide_null(title);
    DrawTextW(hdc, wt.as_ptr(), -1, &mut rt, DT_CENTER | DT_SINGLELINE | DT_VCENTER);

    SelectObject(hdc, f_sub);
    SetTextColor(
        hdc,
        if is_active {
            rgb(215, 215, 225)
        } else {
            rgb(148, 148, 160)
        },
    );
    let mut rs = RECT {
        left: x + 4,
        top: y + 54,
        right: x + w - 4,
        bottom: y + 70,
    };
    let ws = to_wide_null(sub);
    DrawTextW(hdc, ws.as_ptr(), -1, &mut rs, DT_CENTER | DT_SINGLELINE | DT_VCENTER);
}

unsafe fn paint_flyout(hwnd: HWND) {
    let (model, hover_id) = {
        let st = FLYOUT.lock().unwrap();
        (st.model.clone(), st.hover_id)
    };
    let rows = build_rows(&model);
    let height = compute_flyout_height(&rows);

    let mut ps: PAINTSTRUCT = zeroed();
    let hdc_win = BeginPaint(hwnd, &mut ps);
    let hdc = CreateCompatibleDC(hdc_win);
    let hbm = CreateCompatibleBitmap(hdc_win, FLYOUT_W, height);
    let old_bm = SelectObject(hdc, hbm);

    // Background + outer border
    let bg_rect = RECT {
        left: 0,
        top: 0,
        right: FLYOUT_W,
        bottom: height,
    };
    let br_bg = CreateSolidBrush(rgb(30, 30, 34));
    FillRect(hdc, &bg_rect, br_bg);
    DeleteObject(br_bg);

    let pen_outer = CreatePen(PS_SOLID, 1, rgb(64, 64, 72));
    let br_null = CreateSolidBrush(rgb(30, 30, 34));
    let op = SelectObject(hdc, pen_outer);
    let ob = SelectObject(hdc, br_null);
    RoundRect(hdc, 0, 0, FLYOUT_W, height, 12, 12);
    SelectObject(hdc, op);
    SelectObject(hdc, ob);
    DeleteObject(pen_outer);
    DeleteObject(br_null);

    let f_title = make_font(14, true);
    let f_sub = make_font(11, false);
    let f_row = make_font(13, false);

    // 2 big mode cards
    draw_card(
        hdc,
        CARD_LEFT_X,
        CARD_Y,
        CARD_W,
        CARD_H,
        "Cinema Mode",
        if model.is_cinema { "ACTIVO" } else { "Ahorro y cine" },
        true,
        model.is_cinema,
        hover_id == ACT_CINEMA,
        rgb(245, 158, 11),
        rgb(62, 42, 12),
        f_title,
        f_sub,
    );
    draw_card(
        hdc,
        CARD_RIGHT_X,
        CARD_Y,
        CARD_W,
        CARD_H,
        "Ultimate",
        if model.is_ultimate { "ACTIVO" } else { "Uso normal" },
        false,
        model.is_ultimate,
        hover_id == ACT_ULTIMATE,
        rgb(156, 163, 175),
        rgb(52, 54, 62),
        f_title,
        f_sub,
    );

    // Status line
    SetBkMode(hdc, TRANSPARENT as i32);
    SelectObject(hdc, f_sub);
    SetTextColor(hdc, rgb(148, 148, 160));
    let mut rs = RECT {
        left: 12,
        top: STATUS_Y,
        right: FLYOUT_W - 12,
        bottom: STATUS_Y + STATUS_H,
    };
    let wst = to_wide_null(&model.status_text);
    DrawTextW(hdc, wst.as_ptr(), -1, &mut rs, DT_CENTER | DT_SINGLELINE | DT_VCENTER);

    // Compact rows
    SelectObject(hdc, f_row);
    let mut cy = LIST_START_Y;
    for r in &rows {
        if r.separator_before {
            let psep = CreatePen(PS_SOLID, 1, rgb(56, 56, 64));
            let oldp = SelectObject(hdc, psep);
            MoveToEx(hdc, 12, cy + SEP_H / 2, null_mut());
            LineTo(hdc, FLYOUT_W - 12, cy + SEP_H / 2);
            SelectObject(hdc, oldp);
            DeleteObject(psep);
            cy += SEP_H;
        }

        if hover_id == r.action {
            let br_h = CreateSolidBrush(rgb(52, 52, 60));
            let pen_h = CreatePen(PS_SOLID, 1, rgb(66, 66, 76));
            let obh = SelectObject(hdc, br_h);
            let oph = SelectObject(hdc, pen_h);
            RoundRect(hdc, 6, cy + 1, FLYOUT_W - 6, cy + ROW_H - 1, 8, 8);
            SelectObject(hdc, obh);
            SelectObject(hdc, oph);
            DeleteObject(br_h);
            DeleteObject(pen_h);
        }

        if let Some(true) = r.checked {
            let pchk = CreatePen(PS_SOLID, 2, rgb(245, 158, 11));
            let oldp = SelectObject(hdc, pchk);
            let cx = 14;
            let mid = cy + ROW_H / 2;
            MoveToEx(hdc, cx, mid, null_mut());
            LineTo(hdc, cx + 3, mid + 3);
            LineTo(hdc, cx + 9, mid - 4);
            SelectObject(hdc, oldp);
            DeleteObject(pchk);
        }

        SetTextColor(hdc, rgb(240, 240, 244));
        let mut rr = RECT {
            left: 30,
            top: cy,
            right: FLYOUT_W - 12,
            bottom: cy + ROW_H,
        };
        let wl = to_wide_null(&r.label);
        DrawTextW(hdc, wl.as_ptr(), -1, &mut rr, DT_LEFT | DT_SINGLELINE | DT_VCENTER);

        cy += ROW_H;
    }

    DeleteObject(f_title);
    DeleteObject(f_sub);
    DeleteObject(f_row);

    BitBlt(hdc_win, 0, 0, FLYOUT_W, height, hdc, 0, 0, SRCCOPY);
    SelectObject(hdc, old_bm);
    DeleteObject(hbm);
    DeleteDC(hdc);
    EndPaint(hwnd, &ps);
}

unsafe extern "system" fn flyout_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_PAINT => {
            paint_flyout(hwnd);
            0
        }
        WM_MOUSEMOVE => {
            let x = (lparam & 0xFFFF) as i16 as i32;
            let y = ((lparam >> 16) & 0xFFFF) as i16 as i32;
            let mut need_repaint = false;
            let mut need_track = false;
            if let Ok(mut st) = FLYOUT.lock() {
                let rows = build_rows(&st.model);
                let hit = hit_test(x, y, &rows);
                if hit != st.hover_id {
                    st.hover_id = hit;
                    need_repaint = true;
                }
                if !st.tracking_mouse {
                    st.tracking_mouse = true;
                    need_track = true;
                }
            }
            if need_track {
                let mut tme = TRACKMOUSEEVENT {
                    cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: hwnd,
                    dwHoverTime: 0,
                };
                TrackMouseEvent(&mut tme);
            }
            if need_repaint {
                InvalidateRect(hwnd, null(), 0);
            }
            0
        }
        WM_MOUSELEAVE => {
            if let Ok(mut st) = FLYOUT.lock() {
                st.tracking_mouse = false;
                if st.hover_id != 0 {
                    st.hover_id = 0;
                    InvalidateRect(hwnd, null(), 0);
                }
            }
            0
        }
        WM_LBUTTONUP => {
            let x = (lparam & 0xFFFF) as i16 as i32;
            let y = ((lparam >> 16) & 0xFFFF) as i16 as i32;
            let (action, owner) = {
                let st = FLYOUT.lock().unwrap();
                let rows = build_rows(&st.model);
                (hit_test(x, y, &rows), st.owner_hwnd)
            };
            if action != 0 {
                ShowWindow(hwnd, SW_HIDE);
                if owner != 0 {
                    PostMessageW(owner as HWND, WM_APP_MENU_ACTION, action, 0);
                }
            }
            0
        }
        WM_ACTIVATE => {
            if (wparam & 0xFFFF) as u32 == WA_INACTIVE {
                ShowWindow(hwnd, SW_HIDE);
            }
            0
        }
        WM_KEYDOWN => {
            if wparam as u16 == VK_ESCAPE {
                ShowWindow(hwnd, SW_HIDE);
            }
            0
        }
        _ => {
            let _ = PostQuitMessage; // keep import clean if unused
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
    }
}

pub fn init_flyout(owner_hwnd: HWND) {
    let class_name = to_wide_null("CinemaModeFlyoutClass");
    let hinst = unsafe { GetModuleHandleW(null()) };
    let wc = WNDCLASSEXW {
        cbSize: size_of::<WNDCLASSEXW>() as u32,
        style: 0,
        lpfnWndProc: Some(flyout_wnd_proc),
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: hinst,
        hIcon: null_mut(),
        hCursor: unsafe { LoadCursorW(null_mut(), IDC_HAND) },
        hbrBackground: null_mut(),
        lpszMenuName: null(),
        lpszClassName: class_name.as_ptr(),
        hIconSm: null_mut(),
    };
    unsafe { RegisterClassExW(&wc) };

    let hwnd = unsafe {
        CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            class_name.as_ptr(),
            to_wide_null("Cinema Mode").as_ptr(),
            WS_POPUP,
            0,
            0,
            FLYOUT_W,
            400,
            owner_hwnd,
            null_mut(),
            hinst,
            null(),
        )
    };

    // Windows 11 native rounded corners (DWMWA_WINDOW_CORNER_PREFERENCE = 33, DWMWCP_ROUND = 2)
    let pref: u32 = 2;
    unsafe {
        DwmSetWindowAttribute(hwnd, 33, &pref as *const u32 as *const _, size_of::<u32>() as u32);
    }

    if let Ok(mut st) = FLYOUT.lock() {
        st.hwnd = hwnd as isize;
        st.owner_hwnd = owner_hwnd as isize;
    }
}

pub fn show_flyout(model: FlyoutModel) {
    let hwnd = {
        let mut st = FLYOUT.lock().unwrap();
        st.model = model.clone();
        st.hover_id = 0;
        st.hwnd as HWND
    };
    if hwnd.is_null() {
        return;
    }
    let rows = build_rows(&model);
    let h = compute_flyout_height(&rows);

    let mut pt = POINT { x: 0, y: 0 };
    unsafe { GetCursorPos(&mut pt) };

    let hmon = unsafe { MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST) };
    let mut mi: MONITORINFO = unsafe { zeroed() };
    mi.cbSize = size_of::<MONITORINFO>() as u32;
    let (wa_l, wa_t, wa_r, wa_b) = if unsafe { GetMonitorInfoW(hmon, &mut mi) } != 0 {
        (mi.rcWork.left, mi.rcWork.top, mi.rcWork.right, mi.rcWork.bottom)
    } else {
        (0, 0, 1920, 1040)
    };

    let mut x = pt.x - FLYOUT_W / 2;
    let mut y = pt.y - h - 10;
    if x + FLYOUT_W > wa_r - 8 {
        x = wa_r - FLYOUT_W - 8;
    }
    if x < wa_l + 8 {
        x = wa_l + 8;
    }
    if y < wa_t + 8 {
        y = wa_t + 8;
    }
    if y + h > wa_b - 8 {
        y = wa_b - h - 8;
    }

    unsafe {
        SetWindowPos(
            hwnd,
            -1isize as HWND, // HWND_TOPMOST
            x,
            y,
            FLYOUT_W,
            h,
            SWP_SHOWWINDOW | SWP_NOACTIVATE,
        );
        ShowWindow(hwnd, SW_SHOW);
        SetForegroundWindow(hwnd);
        InvalidateRect(hwnd, null(), 1);
    }
}

pub fn hide_flyout() {
    if let Ok(st) = FLYOUT.lock() {
        if st.hwnd != 0 {
            unsafe { ShowWindow(st.hwnd as HWND, SW_HIDE) };
        }
    }
}
