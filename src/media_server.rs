use crate::activity::send_graceful_close_to_process;
use crate::apps::{is_process_running_prefix, list_processes, shell_launch};
use crate::config::AppConfig;
use crate::util::{from_wide_null, to_wide_null};
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::Path;
use std::ptr::null_mut;
use std::time::Duration;
use windows_sys::Win32::System::Registry::{
    RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_CURRENT_USER, KEY_READ,
};

fn get_local_token() -> Option<String> {
    let subkey = to_wide_null(r"Software\Plex, Inc.\Plex Media Server");
    let val_name = to_wide_null("PlexOnlineToken");
    let mut hkey: HKEY = null_mut();
    let status =
        unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, subkey.as_ptr(), 0, KEY_READ, &mut hkey) };
    if status != 0 {
        return None;
    }
    let mut buf = [0u16; 256];
    let mut byte_len = (buf.len() * 2) as u32;
    let q = unsafe {
        RegQueryValueExW(
            hkey,
            val_name.as_ptr(),
            null_mut(),
            null_mut(),
            buf.as_mut_ptr() as *mut u8,
            &mut byte_len,
        )
    };
    unsafe { RegCloseKey(hkey) };
    if q == 0 && byte_len > 2 {
        let s = from_wide_null(&buf);
        if !s.is_empty() {
            return Some(s);
        }
    }
    None
}

fn query_media_container_size(endpoint: &str, token: &str) -> i32 {
    let addr: SocketAddr = "127.0.0.1:32400".parse().unwrap();
    let mut stream = match TcpStream::connect_timeout(&addr, Duration::from_secs(3)) {
        Ok(s) => s,
        Err(_) => return -1,
    };
    let _ = stream.set_read_timeout(Some(Duration::from_secs(3)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(3)));

    let req = format!(
        "GET {}?X-Plex-Token={} HTTP/1.0\r\nHost: 127.0.0.1:32400\r\nConnection: close\r\n\r\n",
        endpoint, token
    );
    if stream.write_all(req.as_bytes()).is_err() {
        return -1;
    }

    let mut body = String::new();
    let _ = stream.read_to_string(&mut body);

    // Parse size="N" in <MediaContainer size="0">
    if let Some(pos) = body.find("size=\"") {
        let rest = &body[pos + 6..];
        if let Some(end) = rest.find('"') {
            if let Ok(n) = rest[..end].parse::<i32>() {
                return n;
            }
        }
    }
    -1
}

pub fn is_media_server_safe_to_close() -> Result<(), String> {
    // 1. Check active updaters, scanners, transcoders, relays
    for p in list_processes() {
        let lower = p.name.to_ascii_lowercase();
        if lower.starts_with("plexmediaserver")
            || lower == "plex media scanner"
            || lower == "plextranscoder"
            || lower == "plex commercial skipper"
            || lower == "plexrelay"
        {
            return Err(format!("proceso activo ({})", p.name));
        }
    }

    // 2. Check local playback sessions and background activities/updates
    let token = match get_local_token() {
        Some(t) => t,
        None => return Err("sin token local".to_string()),
    };

    let sessions = query_media_container_size("/status/sessions", &token);
    if sessions != 0 {
        return Err(if sessions > 0 {
            format!("{} reproducción(es) activa(s)", sessions)
        } else {
            "API de sesiones no disponible".to_string()
        });
    }

    let activities = query_media_container_size("/activities", &token);
    if activities != 0 {
        return Err(if activities > 0 {
            format!("{} tarea(s)/actualización en curso", activities)
        } else {
            "API de actividades no disponible".to_string()
        });
    }

    Ok(())
}

pub fn ensure_media_server_started(cfg: &AppConfig, log: &dyn Fn(&str)) {
    if is_process_running_prefix("Plex Media Server") {
        return;
    }
    let exe = if cfg.media_server_exe_path.trim().is_empty() {
        r"C:\Program Files\Plex\Plex Media Server\Plex Media Server.exe"
    } else {
        cfg.media_server_exe_path.as_str()
    };
    if !Path::new(exe).exists() {
        return;
    }
    log("Iniciando servidor multimedia para Cinema Mode...");
    shell_launch(exe, "");
}

pub fn stop_media_server_gracefully(log: &dyn Fn(&str)) {
    let pms: Vec<_> = list_processes()
        .into_iter()
        .filter(|p| p.name.eq_ignore_ascii_case("Plex Media Server"))
        .collect();
    if pms.is_empty() {
        return;
    }
    if let Err(reason) = is_media_server_safe_to_close() {
        log(&format!(
            "Servidor multimedia omitido (no se cierra): {}",
            reason
        ));
        return;
    }
    log("Cerrando servidor multimedia de forma segura (sin reproducción ni tareas activas)...");
    for p in pms {
        let sent = send_graceful_close_to_process(p.pid, Some("PlexMediaServer_TrayIconClass"));
        if !sent {
            send_graceful_close_to_process(p.pid, None);
        }
    }
}
