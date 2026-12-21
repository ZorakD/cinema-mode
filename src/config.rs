use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

fn default_true() -> bool {
    true
}
fn default_cinema_guid() -> String {
    "ec73e9cf-5f02-4e47-bd9a-a5bc9087bef6".to_string()
}
fn default_ultimate_guid() -> String {
    "84082455-8aaa-456c-9a34-c2ace02cdd52".to_string()
}
fn default_display_delay_ms() -> u32 {
    2000
}
fn default_hotkey_vk() -> i32 {
    0x13 // VK_PAUSE
}
fn default_double_tap_ms() -> i32 {
    450
}
fn default_idle_minutes() -> i32 {
    5
}
fn default_max_cpu() -> i32 {
    20
}
fn default_wake_seconds() -> i32 {
    10
}
fn default_media_close_min() -> i32 {
    5
}
fn default_media_exe() -> String {
    r"C:\Program Files\Plex\Plex Media Server\Plex Media Server.exe".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct ManagedAppConfig {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub process_names: Vec<String>,
    #[serde(default)]
    pub launch_path: String,
    #[serde(default)]
    pub launch_args: String,
    #[serde(default = "default_true")]
    pub force_kill_after_graceful: bool,
    #[serde(default = "default_true")]
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct AppConfig {
    #[serde(default = "default_cinema_guid")]
    pub cinema_plan_guid: String,
    #[serde(default = "default_ultimate_guid")]
    pub ultimate_performance_plan_guid: String,
    #[serde(default = "default_true")]
    pub turn_off_display_in_cinema_mode: bool,
    #[serde(default = "default_display_delay_ms")]
    pub turn_off_display_delay_ms: u32,
    #[serde(default = "default_true")]
    pub sleep_stream_dock_in_cinema_mode: bool,
    #[serde(default = "default_true")]
    pub turn_off_peripherals_rgb_in_cinema_mode: bool,
    #[serde(default = "default_true")]
    pub close_other_user_windows: bool,
    #[serde(default = "default_true")]
    pub restore_apps_on_exit_cinema_mode: bool,
    #[serde(default = "default_true")]
    pub enable_global_hotkey: bool,
    #[serde(default = "default_hotkey_vk")]
    pub hotkey_vk: i32,
    #[serde(default)]
    pub hotkey_ctrl: bool,
    #[serde(default)]
    pub hotkey_alt: bool,
    #[serde(default)]
    pub hotkey_shift: bool,
    #[serde(default)]
    pub hotkey_win: bool,
    #[serde(default = "default_true")]
    pub hotkey_double_tap: bool,
    #[serde(default = "default_double_tap_ms")]
    pub hotkey_double_tap_ms: i32,
    #[serde(default = "default_true")]
    pub auto_enter_cinema_on_idle: bool,
    #[serde(default = "default_idle_minutes")]
    pub auto_enter_idle_minutes: i32,
    #[serde(default = "default_true")]
    pub require_no_open_apps_and_low_cpu: bool,
    #[serde(default = "default_max_cpu")]
    pub max_cpu_percent_for_auto_idle: i32,
    #[serde(default = "default_true")]
    pub auto_wake_on_activity: bool,
    #[serde(default = "default_wake_seconds")]
    pub auto_wake_active_seconds: i32,
    #[serde(default = "default_true")]
    pub manage_media_server_in_cinema_mode: bool,
    #[serde(default = "default_media_close_min")]
    pub media_server_close_delay_minutes: i32,
    #[serde(default = "default_media_exe")]
    pub media_server_exe_path: String,
    #[serde(default = "default_true")]
    pub show_notifications: bool,
    #[serde(default)]
    pub protected_process_prefixes: Vec<String>,
    #[serde(default)]
    pub managed_apps: Vec<ManagedAppConfig>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            cinema_plan_guid: default_cinema_guid(),
            ultimate_performance_plan_guid: default_ultimate_guid(),
            turn_off_display_in_cinema_mode: true,
            turn_off_display_delay_ms: 2000,
            sleep_stream_dock_in_cinema_mode: true,
            turn_off_peripherals_rgb_in_cinema_mode: true,
            close_other_user_windows: true,
            restore_apps_on_exit_cinema_mode: true,
            enable_global_hotkey: true,
            hotkey_vk: 0x13,
            hotkey_ctrl: false,
            hotkey_alt: false,
            hotkey_shift: false,
            hotkey_win: false,
            hotkey_double_tap: true,
            hotkey_double_tap_ms: 450,
            auto_enter_cinema_on_idle: true,
            auto_enter_idle_minutes: 5,
            require_no_open_apps_and_low_cpu: true,
            max_cpu_percent_for_auto_idle: 20,
            auto_wake_on_activity: true,
            auto_wake_active_seconds: 10,
            manage_media_server_in_cinema_mode: true,
            media_server_close_delay_minutes: 5,
            media_server_exe_path: default_media_exe(),
            show_notifications: true,
            protected_process_prefixes: Vec::new(),
            managed_apps: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct SavedAppEntry {
    #[serde(default)]
    pub display_name: String,
    #[serde(default)]
    pub process_name: String,
    #[serde(default)]
    pub launch_path: String,
    #[serde(default)]
    pub launch_args: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct SavedSenseiState {
    #[serde(default)]
    pub saved: bool,
    #[serde(default)]
    pub was_dynamic: bool,
    #[serde(default)]
    pub logo_r: u8,
    #[serde(default)]
    pub logo_g: u8,
    #[serde(default)]
    pub logo_b: u8,
    #[serde(default)]
    pub wheel_r: u8,
    #[serde(default)]
    pub wheel_g: u8,
    #[serde(default)]
    pub wheel_b: u8,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct SessionState {
    #[serde(default)]
    pub saved_at: String,
    #[serde(default)]
    pub previous_plan_guid: String,
    #[serde(default)]
    pub closed_apps: Vec<SavedAppEntry>,
    #[serde(default)]
    pub sensei_rgb: Option<SavedSenseiState>,
    #[serde(default)]
    pub corsair_blacked_out: bool,
}

impl AppConfig {
    pub fn load(path: &Path) -> Self {
        if let Ok(raw) = fs::read_to_string(path) {
            let trimmed = raw.trim_start_matches('\u{feff}');
            if let Ok(cfg) = serde_json::from_str::<AppConfig>(trimmed) {
                return cfg;
            }
        }
        Self::default()
    }

    pub fn save(&self, path: &Path) {
        if let Ok(raw) = serde_json::to_string_pretty(self) {
            let _ = fs::write(path, raw);
        }
    }
}

impl SessionState {
    pub fn load(path: &Path) -> Self {
        if let Ok(raw) = fs::read_to_string(path) {
            let trimmed = raw.trim_start_matches('\u{feff}');
            if let Ok(st) = serde_json::from_str::<SessionState>(trimmed) {
                return st;
            }
        }
        Self::default()
    }

    pub fn save(&self, path: &Path) {
        if let Ok(raw) = serde_json::to_string_pretty(self) {
            let _ = fs::write(path, raw);
        }
    }

    pub fn clear(path: &Path) {
        let _ = fs::remove_file(path);
    }

    pub fn has_saved_state(&self) -> bool {
        !self.closed_apps.is_empty()
            || self.corsair_blacked_out
            || self.sensei_rgb.as_ref().map(|s| s.saved).unwrap_or(false)
    }
}
