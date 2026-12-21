# Cinema Mode (Rust Port)

Ultra-lightweight 100% native **Rust + Win32** Windows system-tray utility (`~420 KB` standalone binary, `~4–6 MB` RAM, zero runtime/GC overhead) to switch a PC between **Cinema Mode** (low-power, low-heat streaming mode) and **Ultimate Performance** (normal desktop/gaming/editing mode).

> **Branches:**
> - `main` — Original C# (.NET Framework 4.x / WinForms) implementation.
> - `rust-port` — 100% native Rust (`windows-sys` + `serde`) port with full feature parity.

## Features

- **Native Win32 Dark Flyout UI:** Windows 11 rounded-corner dark popup right above the taskbar with two large side-by-side mode cards (**Cinema Mode** & **Ultimate**) and custom 4× supersampled anti-aliased tray icons (high-visibility amber alert icon in Cinema Mode, subtle dark-gray icon in Ultimate Performance).
- **Power Plan Automation:** Native `powrprof.dll` switching with automatic clean reset to Ultimate Performance on Windows shutdown (`WM_ENDSESSION`) and fresh boot (`GetTickCount64`).
- **Session Snapshot & Restore:** Cleanly closes heavy background apps (Discord, VSD Craft/StreamDock, PowerToys, launchers, optional open user windows) while protecting media servers, torrent downloads, and drivers—and automatically reopens the exact closed apps on exit.
- **Native USB HID Peripheral Control:**
  - Turns off monitors immediately on entering Cinema Mode.
  - Puts **Mirabox / VSD Craft StreamDock N3** (`VID 5548, PID 1001`) screen to sleep and wakes it before restarting VSD Craft in the background.
  - Blacks out **Corsair K70 RGB MK.2** (`VID 1B1C, PID 1B49`) via software mode and restores its exact onboard hardware lighting on exit.
  - Reads live LED colors from **SteelSeries Sensei 310** (`VID 1038, PID 1722`), turns LEDs off in RAM only (never writes flash), and restores the exact previous colors on exit.
- **Configurable Global Keybind:** Native Win32 dark dialog + low-level `WH_KEYBOARD_LL` hook supporting single press or double-tap (default: **2× Pause / Break**).
- **Smart Idle & Activity Automation:**
  - Automatically enters Cinema Mode after configurable idle time—only when no user windows/games/fullscreen apps are open and CPU usage is low.
  - Automatically wakes back to Ultimate Performance after sustained keyboard/mouse activity (ignoring accidental mouse bumps).
  - Safely manages an optional local media server via lightweight `TcpStream` HTTP checks (`/status/sessions`, `/activities`) and active updater/scanner process guards before issuing a graceful tray `WM_CLOSE`.

## Build

Requires Rust (`x86_64-pc-windows-msvc`) and Visual Studio C++ Build Tools:

```powershell
cargo build --release
```

The standalone executable is generated at `target\release\CinemaMode.exe`. Copy `config.example.json` to `config.json` alongside the binary and set your Windows power plan GUIDs (`powercfg /list`).

### Project Layout

- `src/main.rs` — Tray host, message loop, mode transitions, and smart automation engine
- `src/config.rs` — `config.json` and `session_state.json` schema (100% compatible with the C# version)
- `src/power.rs` — `powrprof.dll` power scheme control, monitor standby, and boot uptime
- `src/hid.rs` — Native Win32 USB HID controllers (StreamDock N3, Corsair K70 MK.2, SteelSeries Sensei 310)
- `src/apps.rs` — Process management, graceful window close/restore, and Windows startup registry
- `src/activity.rs` — `GetLastInputInfo`, `GetSystemTimes` CPU sampler, fullscreen & DWM window checks
- `src/media_server.rs` — Safe local media server start & graceful shutdown guards
- `src/keybind.rs` — `WH_KEYBOARD_LL` global keybind & double-tap engine
- `src/icons.rs` — 4× supersampled ARGB tray icon renderer
- `src/flyout.rs` — Double-buffered Win32 dark mode flyout with side-by-side mode cards
- `src/dialogs.rs` — Native Win32 dark-mode Keybind and Automation settings dialogs
