use crate::config::SavedSenseiState;
use crate::util::{from_wide_null, to_wide_null};
use std::mem::{size_of, zeroed};
use std::ptr::{null, null_mut};
use std::thread;
use std::time::Duration;
use windows_sys::core::GUID;
use windows_sys::Win32::Devices::DeviceAndDriverInstallation::{
    SetupDiDestroyDeviceInfoList, SetupDiEnumDeviceInterfaces, SetupDiGetClassDevsW,
    SetupDiGetDeviceInterfaceDetailW, DIGCF_DEVICEINTERFACE, DIGCF_PRESENT,
    SP_DEVICE_INTERFACE_DATA,
};
use windows_sys::Win32::Devices::HumanInterfaceDevice::{
    HidD_FreePreparsedData, HidD_GetHidGuid, HidD_GetPreparsedData, HidD_SetFeature, HidP_GetCaps,
    HIDP_CAPS,
};
use windows_sys::Win32::Foundation::{
    CloseHandle, GetLastError, GENERIC_READ, GENERIC_WRITE, HANDLE, INVALID_HANDLE_VALUE,
};
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, ReadFile, WriteFile, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
};

struct HidMatch {
    path: String,
    out_len: u16,
    feat_len: u16,
}

fn find_hid(vid_hex: &str, pid_hex: &str, usage_page: u16, usage: u16) -> Option<HidMatch> {
    let mut hid_guid: GUID = unsafe { zeroed() };
    unsafe { HidD_GetHidGuid(&mut hid_guid) };

    let dev_info = unsafe {
        SetupDiGetClassDevsW(
            &hid_guid,
            null(),
            null_mut(),
            DIGCF_PRESENT | DIGCF_DEVICEINTERFACE,
        )
    };
    if dev_info == -1 || dev_info == 0 {
        return None;
    }

    let vid_pat = format!("vid_{}", vid_hex.to_ascii_lowercase());
    let pid_pat = format!("pid_{}", pid_hex.to_ascii_lowercase());

    let mut found = None;
    let mut index: u32 = 0;

    loop {
        let mut if_data: SP_DEVICE_INTERFACE_DATA = unsafe { zeroed() };
        if_data.cbSize = size_of::<SP_DEVICE_INTERFACE_DATA>() as u32;
        if unsafe {
            SetupDiEnumDeviceInterfaces(dev_info, null(), &hid_guid, index, &mut if_data)
        } == 0
        {
            break;
        }
        index += 1;

        let mut req_size: u32 = 0;
        unsafe {
            SetupDiGetDeviceInterfaceDetailW(
                dev_info,
                &if_data,
                null_mut(),
                0,
                &mut req_size,
                null_mut(),
            );
        }
        if req_size < 8 {
            continue;
        }

        let mut buf = vec![0u8; req_size as usize];
        // On x64 Windows, SP_DEVICE_INTERFACE_DETAIL_DATA_W.cbSize is 8
        let cb_size: u32 = if size_of::<usize>() == 8 { 8 } else { 6 };
        buf[0..4].copy_from_slice(&cb_size.to_ne_bytes());

        if unsafe {
            SetupDiGetDeviceInterfaceDetailW(
                dev_info,
                &if_data,
                buf.as_mut_ptr() as *mut _,
                req_size,
                null_mut(),
                null_mut(),
            )
        } == 0
        {
            continue;
        }

        let wide_slice: Vec<u16> = buf[4..]
            .chunks_exact(2)
            .map(|c| u16::from_ne_bytes([c[0], c[1]]))
            .collect();
        let path = from_wide_null(&wide_slice);
        let lower = path.to_ascii_lowercase();
        if !lower.contains(&vid_pat) || !lower.contains(&pid_pat) {
            continue;
        }

        let wpath = to_wide_null(&path);
        let h = unsafe {
            CreateFileW(
                wpath.as_ptr(),
                0,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                null(),
                OPEN_EXISTING,
                0,
                null_mut(),
            )
        };
        if h == INVALID_HANDLE_VALUE || h.is_null() {
            continue;
        }

        let mut preparsed = 0isize;
        if unsafe { HidD_GetPreparsedData(h, &mut preparsed) } != 0 {
            let mut caps: HIDP_CAPS = unsafe { zeroed() };
            if unsafe { HidP_GetCaps(preparsed, &mut caps) } >= 0
                && caps.UsagePage == usage_page
                && caps.Usage == usage
            {
                found = Some(HidMatch {
                    path,
                    out_len: caps.OutputReportByteLength,
                    feat_len: caps.FeatureReportByteLength,
                });
            }
            unsafe { HidD_FreePreparsedData(preparsed) };
        }
        unsafe { CloseHandle(h) };

        if found.is_some() {
            break;
        }
    }

    unsafe { SetupDiDestroyDeviceInfoList(dev_info) };
    found
}

fn open_hid_rw(path: &str) -> Option<HANDLE> {
    let wpath = to_wide_null(path);
    let h = unsafe {
        CreateFileW(
            wpath.as_ptr(),
            GENERIC_READ | GENERIC_WRITE,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            null(),
            OPEN_EXISTING,
            0,
            null_mut(),
        )
    };
    if h == INVALID_HANDLE_VALUE || h.is_null() {
        None
    } else {
        Some(h)
    }
}

fn write_report(h: HANDLE, buf: &[u8]) -> bool {
    let mut written: u32 = 0;
    unsafe { WriteFile(h, buf.as_ptr(), buf.len() as u32, &mut written, null_mut()) != 0 }
}

// =========================================================================
// 1. StreamDock N3 (VID 5548, PID 1001, UsagePage 0xFFA0, Usage 0x0001)
// =========================================================================

fn send_crt(h: HANDLE, report_len: usize, body: &[u8]) -> bool {
    let mut buf = vec![0u8; report_len];
    buf[0] = 0x00; // Report ID
    buf[1] = 0x43; // C
    buf[2] = 0x52; // R
    buf[3] = 0x54; // T
    buf[4] = 0x00;
    buf[5] = 0x00;
    let copy_len = body.len().min(report_len.saturating_sub(6));
    buf[6..6 + copy_len].copy_from_slice(&body[..copy_len]);
    write_report(h, &buf)
}

pub fn streamdock_sleep(log: &dyn Fn(&str)) {
    let m = match find_hid("5548", "1001", 0xFFA0, 0x0001) {
        Some(m) if m.out_len > 0 => m,
        _ => {
            log("StreamDock N3 no encontrado para apagar pantalla.");
            return;
        }
    };
    let out_len = m.out_len as usize;

    let mut handle = None;
    for _ in 0..6 {
        if let Some(h) = open_hid_rw(&m.path) {
            handle = Some(h);
            break;
        }
        thread::sleep(Duration::from_millis(250));
    }
    let h = match handle {
        Some(h) => h,
        None => {
            log(&format!(
                "No se pudo abrir handle HID del StreamDock (Win32={}).",
                unsafe { GetLastError() }
            ));
            return;
        }
    };

    send_crt(h, out_len, &[0x43, 0x4C, 0x45, 0x00, 0x00, 0x00, 0xFF]); // CLE
    thread::sleep(Duration::from_millis(40));
    send_crt(h, out_len, b"STP");
    thread::sleep(Duration::from_millis(40));
    send_crt(h, out_len, &[0x4C, 0x49, 0x47, 0x00, 0x00, 0x00]); // LIG 0
    thread::sleep(Duration::from_millis(40));
    send_crt(h, out_len, b"HAN");
    thread::sleep(Duration::from_millis(40));
    send_crt(h, out_len, b"sleep");

    unsafe { CloseHandle(h) };
    log("Pantalla del StreamDock N3 puesta en negro/reposo.");
}

pub fn streamdock_wake(log: &dyn Fn(&str)) {
    let m = match find_hid("5548", "1001", 0xFFA0, 0x0001) {
        Some(m) if m.out_len > 0 => m,
        _ => return,
    };
    let h = match open_hid_rw(&m.path) {
        Some(h) => h,
        None => return,
    };
    let out_len = m.out_len as usize;

    send_crt(h, out_len, b"DIS");
    thread::sleep(Duration::from_millis(40));
    send_crt(h, out_len, b"wake");
    thread::sleep(Duration::from_millis(40));
    send_crt(h, out_len, &[0x4C, 0x49, 0x47, 0x00, 0x00, 0x50]); // LIG 80

    unsafe { CloseHandle(h) };
    log("Pantalla del StreamDock N3 despertada antes de abrir VSD Craft.");
}

// =========================================================================
// 2. Corsair K70 RGB MK.2 (VID 1B1C, PID 1B49, UP 0xFFC2, U 0x0004, Out 65)
// =========================================================================

pub fn corsair_blackout(log: &dyn Fn(&str)) -> bool {
    let m = match find_hid("1b1c", "1b49", 0xFFC2, 0x0004) {
        Some(m) => m,
        None => {
            log("Teclado Corsair K70 MK.2 no encontrado.");
            return false;
        }
    };
    let out_len = (m.out_len as usize).max(65);
    let h = match open_hid_rw(&m.path) {
        Some(h) => h,
        None => {
            log(&format!(
                "No se pudo abrir Corsair HID (Win32={}).",
                unsafe { GetLastError() }
            ));
            return false;
        }
    };

    // 1. SpecialFunctionControl -> SOFTWARE (0x07, 0x04, 0x02)
    let mut pkt = vec![0u8; out_len];
    pkt[1] = 0x07;
    pkt[2] = 0x04;
    pkt[3] = 0x02;
    write_report(h, &pkt);
    thread::sleep(Duration::from_millis(25));

    // 2. LightingControl -> SOFTWARE (0x07, 0x05, 0x02, 0x00, 0x03)
    pkt.fill(0);
    pkt[1] = 0x07;
    pkt[2] = 0x05;
    pkt[3] = 0x02;
    pkt[5] = 0x03;
    write_report(h, &pkt);
    thread::sleep(Duration::from_millis(25));

    // 3. SetupK55AndK95LightingControl (0x07, 0x05, 0x08, 0x00, 0x01) + 4x keymap packets
    pkt.fill(0);
    pkt[1] = 0x07;
    pkt[2] = 0x05;
    pkt[3] = 0x08;
    pkt[5] = 0x01;
    write_report(h, &pkt);
    thread::sleep(Duration::from_millis(15));

    let skipped: &[u8] = &[
        0x31, 0x3F, 0x41, 0x42, 0x51, 0x53, 0x55, 0x6F, 0x7E, 0x7F, 0x80, 0x81,
    ];
    let mut identifier: u8 = 0;
    for _ in 0..4 {
        pkt.fill(0);
        pkt[1] = 0x07;
        pkt[2] = 0x40;
        pkt[3] = 0x1E;
        for j in 0..30 {
            for &sk in skipped {
                if identifier == sk {
                    identifier = identifier.wrapping_add(1);
                }
            }
            pkt[5 + 2 * j] = identifier;
            pkt[5 + 2 * j + 1] = 0xC0;
            identifier = identifier.wrapping_add(1);
        }
        write_report(h, &pkt);
        thread::sleep(Duration::from_millis(10));
    }

    // 4. Stream all-zero RGB channels (R=1, G=2, B=3)
    for ch in 1u8..=3u8 {
        for &(pid, sz) in &[(1u8, 60u8), (2u8, 60u8), (3u8, 48u8)] {
            pkt.fill(0);
            pkt[1] = 0x7F;
            pkt[2] = pid;
            pkt[3] = sz;
            write_report(h, &pkt);
        }
        pkt.fill(0);
        pkt[1] = 0x07;
        pkt[2] = 0x28;
        pkt[3] = ch;
        pkt[4] = 0x03;
        pkt[5] = if ch == 3 { 0x02 } else { 0x01 };
        write_report(h, &pkt);
        thread::sleep(Duration::from_millis(10));
    }

    unsafe { CloseHandle(h) };
    log("Iluminación del teclado Corsair K70 MK.2 apagada (modo software negro).");
    true
}

pub fn corsair_restore(log: &dyn Fn(&str)) -> bool {
    let m = match find_hid("1b1c", "1b49", 0xFFC2, 0x0004) {
        Some(m) => m,
        None => return false,
    };
    let out_len = (m.out_len as usize).max(65);
    let h = match open_hid_rw(&m.path) {
        Some(h) => h,
        None => return false,
    };

    let mut pkt = vec![0u8; out_len];
    pkt[1] = 0x07;
    pkt[2] = 0x04;
    pkt[3] = 0x01; // SpecialFunction -> HARDWARE
    let ok1 = write_report(h, &pkt);
    thread::sleep(Duration::from_millis(20));

    pkt.fill(0);
    pkt[1] = 0x07;
    pkt[2] = 0x05;
    pkt[3] = 0x01; // LightingControl -> HARDWARE
    let ok2 = write_report(h, &pkt);

    unsafe { CloseHandle(h) };
    log(&format!(
        "Iluminación del teclado Corsair K70 MK.2 restaurada a modo hardware (sf={}, lc={}).",
        ok1, ok2
    ));
    ok1 || ok2
}

// =========================================================================
// 3. SteelSeries Sensei 310 (VID 1038, PID 1722, UP 0xFFC0, U 0x0001)
// =========================================================================

fn read_sensei_colors(h: HANDLE) -> Option<(u8, u8, u8, u8, u8, u8)> {
    let mut out_buf = [0u8; 65];
    out_buf[1] = 0x92;
    if !write_report(h, &out_buf) {
        return None;
    }
    thread::sleep(Duration::from_millis(50));
    let mut in_buf = [0u8; 65];
    let mut read: u32 = 0;
    let ok = unsafe {
        ReadFile(
            h,
            in_buf.as_mut_ptr(),
            in_buf.len() as u32,
            &mut read,
            null_mut(),
        ) != 0
    };
    if !ok || read < 13 {
        return None;
    }
    Some((
        in_buf[7], in_buf[8], in_buf[9], in_buf[10], in_buf[11], in_buf[12],
    ))
}

fn send_sensei_static(h: HANDLE, feat_len: u16, led_id: u8, r: u8, g: u8, b: u8) -> bool {
    let len = (feat_len as usize).max(263);
    let mut buf = vec![0u8; len];
    buf[0] = 0x00;
    buf[1] = 0x5B;
    buf[2] = 0x00;
    buf[3] = led_id;
    buf[4] = 0x88;
    buf[5] = 0x13;
    buf[20] = 0x01; // static
    buf[28] = 0x01; // 1 color stop
    buf[29] = r;
    buf[30] = g;
    buf[31] = b;
    buf[32] = r;
    buf[33] = g;
    buf[34] = b;

    let ok = unsafe { HidD_SetFeature(h, buf.as_mut_ptr() as *mut _, buf.len() as u32) != 0 };
    if ok {
        true
    } else {
        write_report(h, &buf[..65])
    }
}

fn send_sensei_rainbow(h: HANDLE, feat_len: u16, led_id: u8) -> bool {
    let len = (feat_len as usize).max(263);
    let mut buf = vec![0u8; len];
    buf[0] = 0x00;
    buf[1] = 0x5B;
    buf[3] = led_id;
    buf[4] = 0x10;
    buf[5] = 0x27; // 10000ms
    buf[20] = 0x00; // repeat
    buf[28] = 0x03; // 3 stops
    buf[29] = 0xFF;
    buf[32] = 0xFF;
    buf[37] = 0xFF;
    buf[39] = 0x55;
    buf[42] = 0xFF;
    buf[43] = 0x55;
    unsafe { HidD_SetFeature(h, buf.as_mut_ptr() as *mut _, buf.len() as u32) != 0 }
}

pub fn sensei_turn_off_and_capture(
    existing: Option<SavedSenseiState>,
    log: &dyn Fn(&str),
) -> Option<SavedSenseiState> {
    let m = match find_hid("1038", "1722", 0xFFC0, 0x0001) {
        Some(m) => m,
        None => {
            log("Mouse SteelSeries Sensei 310 no encontrado.");
            return existing;
        }
    };
    let h = match open_hid_rw(&m.path) {
        Some(h) => h,
        None => {
            log(&format!(
                "No se pudo abrir Sensei 310 HID (Win32={}).",
                unsafe { GetLastError() }
            ));
            return existing;
        }
    };

    let mut state = existing;
    if !state.as_ref().map(|s| s.saved).unwrap_or(false) {
        if let Some((lr1, lg1, lb1, wr1, wg1, wb1)) = read_sensei_colors(h) {
            thread::sleep(Duration::from_millis(350));
            let dyn_cycle = if let Some((lr2, lg2, lb2, wr2, wg2, wb2)) = read_sensei_colors(h) {
                (lr1, lg1, lb1, wr1, wg1, wb1) != (lr2, lg2, lb2, wr2, wg2, wb2)
            } else {
                false
            };
            log(&format!(
                "Estado previo Sensei 310 guardado: Logo=#{:02X}{:02X}{:02X} Wheel=#{:02X}{:02X}{:02X} Dinamico={}",
                lr1, lg1, lb1, wr1, wg1, wb1, dyn_cycle
            ));
            state = Some(SavedSenseiState {
                saved: true,
                was_dynamic: dyn_cycle,
                logo_r: lr1,
                logo_g: lg1,
                logo_b: lb1,
                wheel_r: wr1,
                wheel_g: wg1,
                wheel_b: wb1,
            });
        }
    }

    // RAM-only blackout (never calls 0x59 save)
    let ok0 = send_sensei_static(h, m.feat_len, 0x00, 0, 0, 0);
    thread::sleep(Duration::from_millis(25));
    let ok1 = send_sensei_static(h, m.feat_len, 0x01, 0, 0, 0);
    unsafe { CloseHandle(h) };
    log(&format!(
        "LEDs del Sensei 310 apagados (logo={}, rueda={}).",
        ok0, ok1
    ));
    state
}

pub fn sensei_restore(state: &SavedSenseiState, log: &dyn Fn(&str)) {
    if !state.saved {
        return;
    }
    let m = match find_hid("1038", "1722", 0xFFC0, 0x0001) {
        Some(m) => m,
        None => return,
    };
    let h = match open_hid_rw(&m.path) {
        Some(h) => h,
        None => return,
    };

    if state.was_dynamic {
        send_sensei_rainbow(h, m.feat_len, 0x00);
        thread::sleep(Duration::from_millis(25));
        send_sensei_rainbow(h, m.feat_len, 0x01);
        log("LEDs del Sensei 310 restaurados a ciclo RGB.");
    } else {
        send_sensei_static(h, m.feat_len, 0x00, state.logo_r, state.logo_g, state.logo_b);
        thread::sleep(Duration::from_millis(25));
        send_sensei_static(
            h,
            m.feat_len,
            0x01,
            state.wheel_r,
            state.wheel_g,
            state.wheel_b,
        );
        log(&format!(
            "LEDs del Sensei 310 restaurados: Logo=#{:02X}{:02X}{:02X} Wheel=#{:02X}{:02X}{:02X}",
            state.logo_r, state.logo_g, state.logo_b, state.wheel_r, state.wheel_g, state.wheel_b
        ));
    }
    unsafe { CloseHandle(h) };
}

pub fn probe_all() -> String {
    let sd = match find_hid("5548", "1001", 0xFFA0, 0x0001) {
        Some(m) => format!("OK Out={}", m.out_len),
        None => "NOT_FOUND".to_string(),
    };
    let ck = match find_hid("1b1c", "1b49", 0xFFC2, 0x0004) {
        Some(m) => format!("OK Out={}", m.out_len),
        None => "NOT_FOUND".to_string(),
    };
    let ss = match find_hid("1038", "1722", 0xFFC0, 0x0001) {
        Some(m) => format!("OK Out={} Feat={}", m.out_len, m.feat_len),
        None => "NOT_FOUND".to_string(),
    };
    format!("StreamDock: {}\nCorsairK70: {}\nSensei310:  {}", sd, ck, ss)
}
