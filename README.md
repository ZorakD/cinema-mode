# Cinema Mode

Lightweight native Windows system-tray utility (zero external dependencies, compiled with the built-in .NET Framework 4.x `csc.exe`) to switch a PC between **Cinema Mode** (low-power, low-heat streaming mode) and **Ultimate Performance** (normal desktop/gaming/editing mode).

## Features

- **System Tray Switcher:** Clean dark-mode menu with two large side-by-side mode cards (**Cinema Mode** & **Ultimate**) and distinct tray icons (high-visibility amber alert icon in Cinema Mode, subtle dark-gray icon in Ultimate Performance).
- **Power Plan Automation:** Switches Windows power plans natively via `powrprof.dll` (P/Invoke), with automatic clean reset to Ultimate Performance on Windows shutdown and fresh boot.
- **Session Snapshot & Restore:** Cleanly closes heavy background apps (Discord, VSD Craft/StreamDock, PowerToys, launchers, optional open user windows) when entering Cinema Mode while protecting media servers, torrent downloads, and drivers—and automatically reopens the exact closed apps on exit.
- **Display & Peripheral Control (Native USB HID):**
  - Turns off monitors immediately on entering Cinema Mode.
  - Puts **Mirabox / VSD Craft StreamDock N3** (`VID 5548, PID 1001`) screen into sleep/blackout and wakes it seamlessly before restarting VSD Craft in the background.
  - Blacks out **Corsair K70 RGB MK.2** (`VID 1B1C, PID 1B49`) via software mode and restores its exact onboard hardware lighting on exit.
  - Reads live LED colors from **SteelSeries Sensei 310** (`VID 1038, PID 1722`), turns LEDs off in RAM only (never writes flash), and restores the exact previous colors on exit.
- **Configurable Global Keybind:** Built-in settings dialog supporting single press or double-tap (default: **2× Pause / Break**).
- **Smart Idle & Activity Automation:**
  - Automatically enters Cinema Mode after configurable idle time—only when no user windows/games/fullscreen apps are open and CPU usage is low.
  - Automatically wakes back to Ultimate Performance after sustained keyboard/mouse activity (ignoring accidental mouse bumps).
  - Safely manages an optional local media server (checks active playback sessions, background activities/updates, and scanner/updater processes before issuing a graceful tray `WM_CLOSE`).

## Quick Start

1. Copy `config.example.json` to `config.json` and update `CinemaPlanGuid` and `UltimatePerformancePlanGuid` with your system's power scheme GUIDs (`powercfg /list`).
2. Compile with Windows' built-in C# compiler:
   ```powershell
   powershell -ExecutionPolicy Bypass -File .\build.ps1
   ```
3. Run `CinemaMode.exe`.

### CLI Arguments
- `--cinema` — Activate Cinema Mode
- `--ultimate` / `--normal` — Activate Ultimate Performance
- `--toggle` — Toggle between Cinema Mode and Ultimate Performance
