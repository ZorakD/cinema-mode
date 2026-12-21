#![windows_subsystem = "windows"]

mod activity;
mod apps;
mod config;
mod dialogs;
mod flyout;
mod hid;
mod icons;
mod keybind;
mod media_server;
mod power;
mod util;

use activity::{
    get_idle_ms, get_last_input_tick, has_active_user_windows, is_fullscreen_or_busy, CpuSampler,
};
use apps::{
    close_non_vital_apps, is_auto_start_enabled, is_process_running_prefix, restore_closed_apps,
    set_auto_start, shell_launch,
};
use config::{AppConfig, SessionState};
use dialogs::{show_automation_dialog, show_keybind_dialog};
use flyout::{
    hide_flyout, init_flyout, show_flyout, FlyoutModel, ACT_CINEMA, ACT_EXIT, ACT_OPEN_AUTOMATION,
    ACT_OPEN_CONFIG, ACT_OPEN_KEYBIND, ACT_RELOAD_CONFIG, ACT_SCREEN_OFF_NOW,
    ACT_TOGGLE_AUTOSTART, ACT_TOGGLE_CLOSE_OTHER, ACT_TOGGLE_RGB_OFF, ACT_TOGGLE_SCREEN_OFF,
    ACT_ULTIMATE, WM_APP_MENU_ACTION,
};
use hid::{
    corsair_blackout, corsair_restore, probe_all, sensei_restore, sensei_turn_off_and_capture,
    streamdock_sleep, streamdock_wake,
};
use icons::{create_cinema_icon, create_other_icon, create_ultimate_icon};
use keybind::{
    configure_hook, format_keybind, install_hook, uninstall_hook, WM_APP_HOTKEY_TRIGGER,
};
use media_server::{
    ensure_media_server_started, is_media_server_safe_to_close, stop_media_server_gracefully,
};
use power::{
    get_active_power_scheme, get_uptime_ms, set_active_power_scheme_str, turn_off_monitors,
};
use std::fs;
use std::mem::{size_of, zeroed};
use std::path::PathBuf;
use std::ptr::{null, null_mut};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Mutex,
};
use std::thread;
use std::time::Duration;
use util::{
    append_log, exe_dir, format_guid, guid_eq, local_timestamp, parse_guid, to_wide_null,
};
use windows_sys::core::GUID;
use windows_sys::Win32::Foundation::{
    CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HWND, LPARAM, LRESULT, WPARAM,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::SystemInformation::GetTickCount;
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_TIP, NIIF_INFO, NIM_ADD, NIM_DELETE,
    NIM_MODIFY, NOTIFYICONDATAW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyIcon, DestroyWindow, DispatchMessageW, GetMessageW,
    KillTimer, PostMessageW, PostQuitMessage, RegisterClassExW, SetTimer, TranslateMessage, HICON,
    MSG, WM_ENDSESSION, WM_LBUTTONUP, WM_MBUTTONUP, WM_QUERYENDSESSION, WM_RBUTTONUP, WM_TIMER,
    WNDCLASSEXW,
};

const WM_APP_TRAY: u32 = 0x8000 + 1;
const WM_APP_REFRESH: u32 = 0x8000 + 2;
const WM_APP_BALLOON: u32 = 0x8000 + 3;
const TIMER_SYNC_ID: usize = 1;

static IS_BUSY: AtomicBool = AtomicBool::new(false);
static MEDIA_CHECK_IN_FLIGHT: AtomicBool = AtomicBool::new(false);
static DIALOG_OPEN: AtomicBool = AtomicBool::new(false);

struct AppState {
    hwnd: isize,
    base_dir: PathBuf,
    config_path: PathBuf,
    session_path: PathBuf,
    log_path: PathBuf,
    config: AppConfig,
    session: SessionState,
    icon_cinema: isize,
    icon_ultimate: isize,
    icon_other: isize,
    last_scheme: Option<GUID>,
    cpu: CpuSampler,
    last_observed_input_tick: u32,
    active_streak_start_tick: u32,
    active_input_events: u32,
    last_mode_change_tick: u32,
    busy_reset_tick: u32,
    user_active_in_ultimate: bool,
    media_idle_start_tick: u32,
    last_media_api_check_tick: u32,
    pending_balloon: Option<(String, String)>,
}

static APP: Mutex<Option<AppState>> = Mutex::new(None);

fn log_msg(msg: &str) {
    let path = {
        let g = APP.lock().unwrap();
        g.as_ref().map(|a| a.log_path.clone())
    };
    if let Some(p) = path {
        append_log(&p, msg);
    }
}

fn copy_wide_into(dst: &mut [u16], s: &str) {
    dst.fill(0);
    for (i, ch) in s.encode_utf16().take(dst.len().saturating_sub(1)).enumerate() {
        dst[i] = ch;
    }
}

unsafe fn tray_add(hwnd: HWND, icon: HICON, tip: &str) {
    let mut nid: NOTIFYICONDATAW = zeroed();
    nid.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
    nid.hWnd = hwnd;
    nid.uID = 1;
    nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
    nid.uCallbackMessage = WM_APP_TRAY;
    nid.hIcon = icon;
    copy_wide_into(&mut nid.szTip, tip);
    Shell_NotifyIconW(NIM_ADD, &nid);
}

unsafe fn tray_update(hwnd: HWND, icon: HICON, tip: &str) {
    let mut nid: NOTIFYICONDATAW = zeroed();
    nid.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
    nid.hWnd = hwnd;
    nid.uID = 1;
    nid.uFlags = NIF_ICON | NIF_TIP;
    nid.hIcon = icon;
    copy_wide_into(&mut nid.szTip, tip);
    Shell_NotifyIconW(NIM_MODIFY, &nid);
}

unsafe fn tray_balloon(hwnd: HWND, title: &str, text: &str) {
    let mut nid: NOTIFYICONDATAW = zeroed();
    nid.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
    nid.hWnd = hwnd;
    nid.uID = 1;
    nid.uFlags = NIF_INFO;
    nid.dwInfoFlags = NIIF_INFO;
    copy_wide_into(&mut nid.szInfoTitle, title);
    copy_wide_into(&mut nid.szInfo, text);
    Shell_NotifyIconW(NIM_MODIFY, &nid);
}

unsafe fn tray_remove(hwnd: HWND) {
    let mut nid: NOTIFYICONDATAW = zeroed();
    nid.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
    nid.hWnd = hwnd;
    nid.uID = 1;
    Shell_NotifyIconW(NIM_DELETE, &nid);
}

fn post_balloon(title: &str, text: &str) {
    let hwnd = {
        let mut g = APP.lock().unwrap();
        if let Some(a) = g.as_mut() {
            if !a.config.show_notifications {
                return;
            }
            a.pending_balloon = Some((title.to_string(), text.to_string()));
            a.hwnd
        } else {
            0
        }
    };
    if hwnd != 0 {
        unsafe { PostMessageW(hwnd as HWND, WM_APP_BALLOON, 0, 0) };
    }
}

fn build_flyout_model(a: &AppState) -> FlyoutModel {
    let active = get_active_power_scheme();
    let cinema_guid = parse_guid(&a.config.cinema_plan_guid);
    let ult_guid = parse_guid(&a.config.ultimate_performance_plan_guid);

    let is_cinema = matches!((active, cinema_guid), (Some(x), Some(y)) if guid_eq(&x, &y));
    let is_ultimate = matches!((active, ult_guid), (Some(x), Some(y)) if guid_eq(&x, &y));

    let media_up = is_process_running_prefix("Plex Media Server");
    let dl_up = is_process_running_prefix("qbittorrent");
    let mode_name = if is_cinema {
        "Cinema Mode"
    } else if is_ultimate {
        "Ultimate Performance"
    } else {
        "Otro plan"
    };
    let paused = if !a.session.closed_apps.is_empty() {
        format!(" | Pausadas: {}", a.session.closed_apps.len())
    } else {
        String::new()
    };

    let mut auto_sum = if a.config.auto_enter_cinema_on_idle {
        format!("Auto {}m", a.config.auto_enter_idle_minutes.max(1))
    } else {
        "Manual".to_string()
    };
    if a.config.auto_wake_on_activity {
        auto_sum.push_str(&format!(" / Wake {}s", a.config.auto_wake_active_seconds.max(3)));
    }

    let kb = format_keybind(
        a.config.enable_global_hotkey,
        a.config.hotkey_vk,
        a.config.hotkey_ctrl,
        a.config.hotkey_alt,
        a.config.hotkey_shift,
        a.config.hotkey_win,
        a.config.hotkey_double_tap,
    );

    FlyoutModel {
        is_cinema,
        is_ultimate,
        status_text: format!(
            "{} | Media: {} | Descargas: {}{}",
            mode_name,
            if media_up { "ON" } else { "OFF" },
            if dl_up { "ON" } else { "OFF" },
            paused
        ),
        opt_screen_off: a.config.turn_off_display_in_cinema_mode,
        opt_rgb_off: a.config.turn_off_peripherals_rgb_in_cinema_mode,
        opt_close_other: a.config.close_other_user_windows,
        opt_autostart: is_auto_start_enabled(),
        automation_label: format!("Automatización ({})...", auto_sum),
        keybind_label: format!("Atajo de teclado ({})...", kb),
    }
}

fn refresh_tray_icon() {
    let update = {
        let mut g = APP.lock().unwrap();
        let a = match g.as_mut() {
            Some(a) => a,
            None => return,
        };
        let active = get_active_power_scheme();
        let cinema_guid = parse_guid(&a.config.cinema_plan_guid);
        let ult_guid = parse_guid(&a.config.ultimate_performance_plan_guid);

        let is_cinema = matches!((active, cinema_guid), (Some(x), Some(y)) if guid_eq(&x, &y));
        let is_ultimate = matches!((active, ult_guid), (Some(x), Some(y)) if guid_eq(&x, &y));

        let media_up = is_process_running_prefix("Plex Media Server");
        let dl_up = is_process_running_prefix("qbittorrent");
        let mode_name = if is_cinema {
            "Cinema Mode"
        } else if is_ultimate {
            "Ultimate Performance"
        } else {
            "Otro plan"
        };
        let tip = format!(
            "{}\nMedia: {} | Descargas: {}",
            mode_name,
            if media_up { "Activo" } else { "Inactivo" },
            if dl_up { "Activas" } else { "No" }
        );
        let icon = if is_cinema {
            a.icon_cinema
        } else if is_ultimate {
            a.icon_ultimate
        } else {
            a.icon_other
        };
        a.last_scheme = active;
        (a.hwnd as HWND, icon as HICON, tip)
    };

    unsafe { tray_update(update.0, update.1, &update.2) };
}

fn ensure_clean_ultimate_on_fresh_boot(a: &mut AppState) {
    if get_uptime_ms() >= 180_000 {
        return;
    }
    let active = get_active_power_scheme();
    let cinema_guid = parse_guid(&a.config.cinema_plan_guid);
    let is_cinema = matches!((active, cinema_guid), (Some(x), Some(y)) if guid_eq(&x, &y));
    if is_cinema && !a.config.ultimate_performance_plan_guid.is_empty() {
        append_log(
            &a.log_path,
            "Inicio de Windows detectado en Cinema Mode: restaurando plan a Ultimate Performance.",
        );
        set_active_power_scheme_str(&a.config.ultimate_performance_plan_guid);
        a.session = SessionState::default();
        SessionState::clear(&a.session_path);
    } else if a.session.has_saved_state() {
        append_log(
            &a.log_path,
            "Limpiando sesión anterior tras inicio de Windows.",
        );
        a.session = SessionState::default();
        SessionState::clear(&a.session_path);
    }
}

fn activate_cinema_mode() {
    if IS_BUSY.swap(true, Ordering::SeqCst) {
        return;
    }

    let (cfg, existing_session, hwnd, session_path, log_path) = {
        let mut g = APP.lock().unwrap();
        let a = match g.as_mut() {
            Some(a) => a,
            None => {
                IS_BUSY.store(false, Ordering::SeqCst);
                return;
            }
        };
        a.config = AppConfig::load(&a.config_path);
        (
            a.config.clone(),
            a.session.clone(),
            a.hwnd,
            a.session_path.clone(),
            a.log_path.clone(),
        )
    };

    thread::spawn(move || {
        let logger = |m: &str| append_log(&log_path, m);
        logger("Activando Cinema Mode...");

        let prev_guid = get_active_power_scheme();
        set_active_power_scheme_str(&cfg.cinema_plan_guid);

        let closed_now = close_non_vital_apps(&cfg, &logger);
        if cfg.manage_media_server_in_cinema_mode {
            ensure_media_server_started(&cfg, &logger);
        }
        if cfg.sleep_stream_dock_in_cinema_mode {
            thread::sleep(Duration::from_millis(400));
            streamdock_sleep(&logger);
        }

        let mut corsair_off = existing_session.corsair_blacked_out;
        let mut captured_sensei = existing_session.sensei_rgb.clone();
        if cfg.turn_off_peripherals_rgb_in_cinema_mode {
            if corsair_blackout(&logger) {
                corsair_off = true;
            }
            captured_sensei = sensei_turn_off_and_capture(captured_sensei, &logger);
        }

        let mut new_sess = existing_session;
        if !closed_now.is_empty()
            || corsair_off
            || captured_sensei.as_ref().map(|s| s.saved).unwrap_or(false)
        {
            if new_sess.previous_plan_guid.is_empty() {
                if let Some(pg) = prev_guid {
                    let cinema_g = parse_guid(&cfg.cinema_plan_guid);
                    if cinema_g.map(|cg| !guid_eq(&pg, &cg)).unwrap_or(true) {
                        new_sess.previous_plan_guid = format_guid(&pg);
                    }
                }
            }
            new_sess.saved_at = local_timestamp();
            new_sess.corsair_blacked_out = corsair_off;
            new_sess.sensei_rgb = captured_sensei;
            for entry in &closed_now {
                if !new_sess
                    .closed_apps
                    .iter()
                    .any(|x| x.display_name.eq_ignore_ascii_case(&entry.display_name))
                {
                    new_sess.closed_apps.push(entry.clone());
                }
            }
            new_sess.save(&session_path);
        }

        let now = unsafe { GetTickCount() };
        let input_tick = get_last_input_tick();
        if let Ok(mut g) = APP.lock() {
            if let Some(a) = g.as_mut() {
                a.session = new_sess;
                a.last_mode_change_tick = now;
                a.last_observed_input_tick = input_tick;
                a.active_streak_start_tick = 0;
                a.active_input_events = 0;
                a.user_active_in_ultimate = false;
                a.media_idle_start_tick = 0;
            }
        }

        unsafe { PostMessageW(hwnd as HWND, WM_APP_REFRESH, 0, 0) };

        let summary = if !closed_now.is_empty() {
            let names: Vec<&str> = closed_now
                .iter()
                .take(5)
                .map(|e| e.display_name.as_str())
                .collect();
            format!(
                "Cinema Mode activado. Apps pausadas ({}): {}.",
                closed_now.len(),
                names.join(", ")
            )
        } else {
            "Cinema Mode activado (bajo consumo).".to_string()
        };
        post_balloon("Cinema Mode", &summary);

        if cfg.turn_off_display_in_cinema_mode {
            let delay = cfg.turn_off_display_delay_ms.max(500);
            thread::sleep(Duration::from_millis(delay as u64));
            let active = get_active_power_scheme();
            let cinema_g = parse_guid(&cfg.cinema_plan_guid);
            if matches!((active, cinema_g), (Some(x), Some(y)) if guid_eq(&x, &y)) {
                turn_off_monitors();
            }
        }

        IS_BUSY.store(false, Ordering::SeqCst);
        unsafe { PostMessageW(hwnd as HWND, WM_APP_REFRESH, 0, 0) };
    });
}

fn activate_ultimate_mode() {
    if IS_BUSY.swap(true, Ordering::SeqCst) {
        return;
    }

    let (cfg, sess, hwnd, session_path, log_path) = {
        let mut g = APP.lock().unwrap();
        let a = match g.as_mut() {
            Some(a) => a,
            None => {
                IS_BUSY.store(false, Ordering::SeqCst);
                return;
            }
        };
        a.config = AppConfig::load(&a.config_path);
        let s = a.session.clone();
        a.session = SessionState::default();
        SessionState::clear(&a.session_path);
        (
            a.config.clone(),
            s,
            a.hwnd,
            a.session_path.clone(),
            a.log_path.clone(),
        )
    };
    let _ = session_path;

    thread::spawn(move || {
        let logger = |m: &str| append_log(&log_path, m);
        logger("Cambiando a Ultimate Performance...");

        set_active_power_scheme_str(&cfg.ultimate_performance_plan_guid);

        if cfg.sleep_stream_dock_in_cinema_mode {
            streamdock_wake(&logger);
            thread::sleep(Duration::from_millis(150));
        }
        if cfg.turn_off_peripherals_rgb_in_cinema_mode {
            if sess.corsair_blacked_out || cfg.turn_off_peripherals_rgb_in_cinema_mode {
                corsair_restore(&logger);
            }
            if let Some(ref sr) = sess.sensei_rgb {
                if sr.saved {
                    sensei_restore(sr, &logger);
                }
            }
        }

        let restored = if cfg.restore_apps_on_exit_cinema_mode && !sess.closed_apps.is_empty() {
            restore_closed_apps(&sess.closed_apps, &logger)
        } else {
            0
        };

        let now = unsafe { GetTickCount() };
        let input_tick = get_last_input_tick();
        if let Ok(mut g) = APP.lock() {
            if let Some(a) = g.as_mut() {
                a.last_mode_change_tick = now;
                a.last_observed_input_tick = input_tick;
                a.active_streak_start_tick = 0;
                a.active_input_events = 0;
                a.busy_reset_tick = now;
                a.user_active_in_ultimate = true;
                a.media_idle_start_tick = now;
            }
        }

        let msg = if restored > 0 {
            format!(
                "Ultimate Performance activado. Se restauraron {} aplicaciones.",
                restored
            )
        } else {
            "Ultimate Performance activado.".to_string()
        };
        post_balloon("Ultimate Performance", &msg);

        IS_BUSY.store(false, Ordering::SeqCst);
        unsafe { PostMessageW(hwnd as HWND, WM_APP_REFRESH, 0, 0) };
    });
}

fn toggle_mode() {
    let cinema_guid = {
        let g = APP.lock().unwrap();
        g.as_ref().and_then(|a| parse_guid(&a.config.cinema_plan_guid))
    };
    let active = get_active_power_scheme();
    let in_cinema = matches!((active, cinema_guid), (Some(x), Some(y)) if guid_eq(&x, &y));
    if in_cinema {
        activate_ultimate_mode();
    } else {
        activate_cinema_mode();
    }
}

fn execute_cli_command(cmd: &str) {
    match cmd.trim().to_ascii_lowercase().as_str() {
        "--cinema" | "--plex" => activate_cinema_mode(),
        "--normal" | "--ultimate" => activate_ultimate_mode(),
        "--toggle" => toggle_mode(),
        _ => {}
    }
}

fn check_pending_command() {
    let cmd_file = {
        let g = APP.lock().unwrap();
        match g.as_ref() {
            Some(a) => a.base_dir.join("pending_command.txt"),
            None => return,
        }
    };
    if cmd_file.exists() {
        if let Ok(cmd) = fs::read_to_string(&cmd_file) {
            let _ = fs::remove_file(&cmd_file);
            if !cmd.trim().is_empty() {
                execute_cli_command(&cmd);
            }
        }
    }
}

fn evaluate_automation() {
    if IS_BUSY.load(Ordering::SeqCst) || DIALOG_OPEN.load(Ordering::SeqCst) {
        return;
    }

    let now = unsafe { GetTickCount() };
    let active = get_active_power_scheme();

    enum AutoAction {
        None,
        EnterCinema,
        WakeUltimate,
        CheckMediaClose { delay_ms: u32, elapsed: u32, log_path: PathBuf },
    }

    let action = {
        let mut g = APP.lock().unwrap();
        let a = match g.as_mut() {
            Some(a) => a,
            None => return,
        };

        let cpu = a.cpu.sample();
        if now.wrapping_sub(a.last_mode_change_tick) < 6000 {
            return;
        }

        let cinema_guid = parse_guid(&a.config.cinema_plan_guid);
        let in_cinema = matches!((active, cinema_guid), (Some(x), Some(y)) if guid_eq(&x, &y));

        if !in_cinema {
            a.active_streak_start_tick = 0;
            a.active_input_events = 0;

            let cur_input = get_last_input_tick();
            let idle_ms = get_idle_ms();
            let recent_input = (cur_input != a.last_observed_input_tick) || (idle_ms < 5000);
            a.last_observed_input_tick = cur_input;

            let has_open_win = has_active_user_windows().is_some();
            let fs_busy = is_fullscreen_or_busy();
            let max_cpu = a.config.max_cpu_percent_for_auto_idle.max(5) as f64;
            let is_busy_now = fs_busy || cpu > max_cpu || has_open_win;

            // Track media server safe auto-close in Ultimate
            let mut media_action = AutoAction::None;
            if a.config.manage_media_server_in_cinema_mode {
                if !is_process_running_prefix("Plex Media Server") {
                    a.media_idle_start_tick = 0;
                } else {
                    if recent_input || is_busy_now {
                        a.user_active_in_ultimate = true;
                    }
                    if !a.user_active_in_ultimate {
                        a.media_idle_start_tick = 0;
                    } else if a.media_idle_start_tick == 0 {
                        a.media_idle_start_tick = now;
                    } else if !MEDIA_CHECK_IN_FLIGHT.load(Ordering::SeqCst)
                        && now.wrapping_sub(a.last_media_api_check_tick) >= 30_000
                    {
                        a.last_media_api_check_tick = now;
                        let delay_ms = (a.config.media_server_close_delay_minutes.max(1) as u32)
                            .saturating_mul(60_000);
                        let elapsed = now.wrapping_sub(a.media_idle_start_tick);
                        media_action = AutoAction::CheckMediaClose {
                            delay_ms,
                            elapsed,
                            log_path: a.log_path.clone(),
                        };
                    }
                }
            }

            if a.config.auto_enter_cinema_on_idle {
                if a.config.require_no_open_apps_and_low_cpu && is_busy_now {
                    a.busy_reset_tick = now;
                    media_action
                } else {
                    let req_ms = (a.config.auto_enter_idle_minutes.max(1) as u32)
                        .saturating_mul(60_000);
                    let ms_since_busy = now.wrapping_sub(a.busy_reset_tick);
                    if idle_ms >= req_ms && ms_since_busy >= req_ms {
                        append_log(
                            &a.log_path,
                            &format!(
                                "Inactividad completa detectada ({} min, CPU={:.1}%, sin ventanas). Activando Cinema Mode...",
                                a.config.auto_enter_idle_minutes.max(1),
                                cpu
                            ),
                        );
                        return_action_enter()
                    } else {
                        media_action
                    }
                }
            } else {
                media_action
            }
        } else {
            if !a.config.auto_wake_on_activity {
                return;
            }
            let cur_input = get_last_input_tick();
            let idle_ms = get_idle_ms();

            if idle_ms > 4500 {
                a.active_streak_start_tick = 0;
                a.active_input_events = 0;
                a.last_observed_input_tick = cur_input;
                AutoAction::None
            } else {
                if cur_input != a.last_observed_input_tick {
                    a.last_observed_input_tick = cur_input;
                    if a.active_streak_start_tick == 0 {
                        a.active_streak_start_tick = now;
                        a.active_input_events = 1;
                    } else {
                        a.active_input_events += 1;
                    }
                }
                let wake_sec = a.config.auto_wake_active_seconds.max(3) as u32;
                if a.active_streak_start_tick != 0
                    && a.active_input_events >= 3
                    && now.wrapping_sub(a.active_streak_start_tick) >= wake_sec * 1000
                {
                    append_log(
                        &a.log_path,
                        &format!(
                            "Actividad sostenida detectada ({}s, {} eventos). Volviendo a Ultimate Performance...",
                            wake_sec, a.active_input_events
                        ),
                    );
                    a.active_streak_start_tick = 0;
                    a.active_input_events = 0;
                    AutoAction::WakeUltimate
                } else {
                    AutoAction::None
                }
            }
        }
    };

    fn return_action_enter() -> AutoAction {
        AutoAction::EnterCinema
    }

    match action {
        AutoAction::None => {}
        AutoAction::EnterCinema => activate_cinema_mode(),
        AutoAction::WakeUltimate => activate_ultimate_mode(),
        AutoAction::CheckMediaClose {
            delay_ms,
            elapsed,
            log_path,
        } => {
            if !MEDIA_CHECK_IN_FLIGHT.swap(true, Ordering::SeqCst) {
                thread::spawn(move || {
                    let logger = |m: &str| append_log(&log_path, m);
                    if is_media_server_safe_to_close().is_err() {
                        if let Ok(mut g) = APP.lock() {
                            if let Some(a) = g.as_mut() {
                                a.media_idle_start_tick = unsafe { GetTickCount() };
                            }
                        }
                    } else if elapsed >= delay_ms {
                        stop_media_server_gracefully(&logger);
                        if let Ok(mut g) = APP.lock() {
                            if let Some(a) = g.as_mut() {
                                a.media_idle_start_tick = 0;
                            }
                        }
                    }
                    MEDIA_CHECK_IN_FLIGHT.store(false, Ordering::SeqCst);
                });
            }
        }
    }
}

fn handle_menu_action(action: usize, hwnd: HWND) {
    match action {
        ACT_CINEMA => activate_cinema_mode(),
        ACT_ULTIMATE => activate_ultimate_mode(),
        ACT_SCREEN_OFF_NOW => {
            thread::spawn(|| {
                thread::sleep(Duration::from_millis(600));
                turn_off_monitors();
            });
        }
        ACT_TOGGLE_SCREEN_OFF => {
            if let Ok(mut g) = APP.lock() {
                if let Some(a) = g.as_mut() {
                    a.config.turn_off_display_in_cinema_mode =
                        !a.config.turn_off_display_in_cinema_mode;
                    a.config.save(&a.config_path);
                }
            }
        }
        ACT_TOGGLE_RGB_OFF => {
            if let Ok(mut g) = APP.lock() {
                if let Some(a) = g.as_mut() {
                    a.config.turn_off_peripherals_rgb_in_cinema_mode =
                        !a.config.turn_off_peripherals_rgb_in_cinema_mode;
                    a.config.save(&a.config_path);
                }
            }
        }
        ACT_TOGGLE_CLOSE_OTHER => {
            if let Ok(mut g) = APP.lock() {
                if let Some(a) = g.as_mut() {
                    a.config.close_other_user_windows = !a.config.close_other_user_windows;
                    a.config.save(&a.config_path);
                }
            }
        }
        ACT_TOGGLE_AUTOSTART => {
            let next = !is_auto_start_enabled();
            set_auto_start(next);
        }
        ACT_OPEN_AUTOMATION => {
            if !DIALOG_OPEN.swap(true, Ordering::SeqCst) {
                let mut cfg = {
                    let g = APP.lock().unwrap();
                    g.as_ref().map(|a| a.config.clone()).unwrap_or_default()
                };
                if show_automation_dialog(&mut cfg) {
                    if let Ok(mut g) = APP.lock() {
                        if let Some(a) = g.as_mut() {
                            a.config = cfg;
                            a.config.save(&a.config_path);
                        }
                    }
                    post_balloon(
                        "Automatización guardada",
                        "Configuración de automatización actualizada.",
                    );
                }
                DIALOG_OPEN.store(false, Ordering::SeqCst);
            }
        }
        ACT_OPEN_KEYBIND => {
            if !DIALOG_OPEN.swap(true, Ordering::SeqCst) {
                let mut cfg = {
                    let g = APP.lock().unwrap();
                    g.as_ref().map(|a| a.config.clone()).unwrap_or_default()
                };
                if show_keybind_dialog(&mut cfg) {
                    configure_hook(&cfg);
                    let kb = format_keybind(
                        cfg.enable_global_hotkey,
                        cfg.hotkey_vk,
                        cfg.hotkey_ctrl,
                        cfg.hotkey_alt,
                        cfg.hotkey_shift,
                        cfg.hotkey_win,
                        cfg.hotkey_double_tap,
                    );
                    if let Ok(mut g) = APP.lock() {
                        if let Some(a) = g.as_mut() {
                            a.config = cfg;
                            a.config.save(&a.config_path);
                        }
                    }
                    log_msg(&format!("Atajo de teclado actualizado: {}", kb));
                    post_balloon("Atajo guardado", &format!("Atajo actual: {}", kb));
                }
                DIALOG_OPEN.store(false, Ordering::SeqCst);
            }
        }
        ACT_OPEN_CONFIG => {
            let p = {
                let g = APP.lock().unwrap();
                g.as_ref()
                    .map(|a| a.config_path.to_string_lossy().to_string())
                    .unwrap_or_default()
            };
            if !p.is_empty() {
                shell_launch("notepad.exe", &format!("\"{}\"", p));
            }
        }
        ACT_RELOAD_CONFIG => {
            if let Ok(mut g) = APP.lock() {
                if let Some(a) = g.as_mut() {
                    a.config = AppConfig::load(&a.config_path);
                    configure_hook(&a.config);
                }
            }
            refresh_tray_icon();
            post_balloon("Cinema Mode", "Configuración recargada.");
        }
        ACT_EXIT => unsafe {
            KillTimer(hwnd, TIMER_SYNC_ID);
            uninstall_hook();
            hide_flyout();
            tray_remove(hwnd);
            if let Ok(g) = APP.lock() {
                if let Some(a) = g.as_ref() {
                    if a.icon_cinema != 0 {
                        DestroyIcon(a.icon_cinema as HICON);
                    }
                    if a.icon_ultimate != 0 {
                        DestroyIcon(a.icon_ultimate as HICON);
                    }
                    if a.icon_other != 0 {
                        DestroyIcon(a.icon_other as HICON);
                    }
                }
            }
            DestroyWindow(hwnd);
            PostQuitMessage(0);
        },
        _ => {}
    }
}

fn handle_shutdown_reset() {
    if let Ok(mut g) = APP.lock() {
        if let Some(a) = g.as_mut() {
            let active = get_active_power_scheme();
            let cinema_guid = parse_guid(&a.config.cinema_plan_guid);
            if matches!((active, cinema_guid), (Some(x), Some(y)) if guid_eq(&x, &y))
                && !a.config.ultimate_performance_plan_guid.is_empty()
            {
                append_log(
                    &a.log_path,
                    "Apagado/cierre de sesión en Cinema Mode: restaurando Ultimate Performance para el próximo inicio.",
                );
                set_active_power_scheme_str(&a.config.ultimate_performance_plan_guid);
                a.session = SessionState::default();
                SessionState::clear(&a.session_path);
            }
        }
    }
}

unsafe extern "system" fn main_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_APP_TRAY => {
            let ev = (lparam & 0xFFFF) as u32;
            if ev == WM_LBUTTONUP || ev == WM_RBUTTONUP {
                let model = {
                    let g = APP.lock().unwrap();
                    g.as_ref().map(build_flyout_model)
                };
                if let Some(m) = model {
                    show_flyout(m);
                }
            } else if ev == WM_MBUTTONUP {
                toggle_mode();
            }
            0
        }
        WM_APP_MENU_ACTION => {
            handle_menu_action(wparam, hwnd);
            0
        }
        WM_APP_HOTKEY_TRIGGER => {
            toggle_mode();
            0
        }
        WM_APP_REFRESH => {
            refresh_tray_icon();
            0
        }
        WM_APP_BALLOON => {
            let item = {
                let mut g = APP.lock().unwrap();
                g.as_mut().and_then(|a| a.pending_balloon.take())
            };
            if let Some((t, b)) = item {
                tray_balloon(hwnd, &t, &b);
            }
            0
        }
        WM_TIMER => {
            if wparam == TIMER_SYNC_ID {
                check_pending_command();
                evaluate_automation();
                refresh_tray_icon();
            }
            0
        }
        WM_QUERYENDSESSION => {
            handle_shutdown_reset();
            1
        }
        WM_ENDSESSION => {
            if wparam != 0 {
                handle_shutdown_reset();
            }
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let initial_cmd = args.first().cloned().unwrap_or_default();

    let base_dir = exe_dir();
    if initial_cmd.eq_ignore_ascii_case("--probe-dock") {
        let res = probe_all();
        let _ = fs::write(base_dir.join("probe_result.txt"), res);
        return;
    }

    // Single-instance guard
    let mutex_name = to_wide_null(r"Local\CinemaMode_SingleInstance_v1");
    let hmutex = unsafe { CreateMutexW(null(), 1, mutex_name.as_ptr()) };
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        if !initial_cmd.is_empty() {
            let _ = fs::write(base_dir.join("pending_command.txt"), initial_cmd);
        }
        if !hmutex.is_null() {
            unsafe { CloseHandle(hmutex) };
        }
        return;
    }

    let config_path = base_dir.join("config.json");
    let session_path = base_dir.join("session_state.json");
    let log_path = base_dir.join("cinema_mode.log");

    let cfg = AppConfig::load(&config_path);
    let sess = SessionState::load(&session_path);

    let class_name = to_wide_null("CinemaModeMainHostClass");
    let hinst = unsafe { GetModuleHandleW(null()) };
    let wc = WNDCLASSEXW {
        cbSize: size_of::<WNDCLASSEXW>() as u32,
        style: 0,
        lpfnWndProc: Some(main_wnd_proc),
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: hinst,
        hIcon: null_mut(),
        hCursor: null_mut(),
        hbrBackground: null_mut(),
        lpszMenuName: null(),
        lpszClassName: class_name.as_ptr(),
        hIconSm: null_mut(),
    };
    unsafe { RegisterClassExW(&wc) };

    let hwnd = unsafe {
        CreateWindowExW(
            0,
            class_name.as_ptr(),
            to_wide_null("CinemaModeHost").as_ptr(),
            0,
            0,
            0,
            0,
            0,
            null_mut(),
            null_mut(),
            hinst,
            null(),
        )
    };

    let icon_cinema = create_cinema_icon();
    let icon_ultimate = create_ultimate_icon();
    let icon_other = create_other_icon();

    let now = unsafe { GetTickCount() };
    let mut state = AppState {
        hwnd: hwnd as isize,
        base_dir,
        config_path,
        session_path,
        log_path,
        config: cfg.clone(),
        session: sess,
        icon_cinema: icon_cinema as isize,
        icon_ultimate: icon_ultimate as isize,
        icon_other: icon_other as isize,
        last_scheme: None,
        cpu: CpuSampler::new(),
        last_observed_input_tick: get_last_input_tick(),
        active_streak_start_tick: 0,
        active_input_events: 0,
        last_mode_change_tick: now,
        busy_reset_tick: now,
        user_active_in_ultimate: false,
        media_idle_start_tick: 0,
        last_media_api_check_tick: 0,
        pending_balloon: None,
    };

    ensure_clean_ultimate_on_fresh_boot(&mut state);
    *APP.lock().unwrap() = Some(state);

    init_flyout(hwnd);
    unsafe { tray_add(hwnd, icon_other, "Cinema Mode — Cargando...") };
    install_hook(hwnd, &cfg);
    refresh_tray_icon();

    unsafe { SetTimer(hwnd, TIMER_SYNC_ID, 2000, None) };

    if !initial_cmd.is_empty() {
        execute_cli_command(&initial_cmd);
    }

    let mut msg: MSG = unsafe { zeroed() };
    while unsafe { GetMessageW(&mut msg, null_mut(), 0, 0) } > 0 {
        unsafe {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }

    if !hmutex.is_null() {
        unsafe { CloseHandle(hmutex) };
    }
}
