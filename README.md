# Rigmaster v2 (Rust + GPUI Kit)

A high-performance, native GPU-rendered Windows 11 sim-racing rig cockpit built in **Rust** with **`gpui-kit`**, inspired by [Arke](https://github.com/Koimsurai/Arke)'s **Modular Pitwall** aesthetic.

> The legacy C# WPF v1.0.0 codebase is preserved on the `legacy-wpf` branch.

## Features

### Compact Modular Pitwall Cockpit
- Zero-scroll pre-race health dashboard with warm Win11 gunmetal chrome, slim 52px icon rail, 38px workspace ribbon with **`⊞ Edit Layout`**, and a persistent **44px Live Telemetry & 7.1 Audio footer strip**.
- Real-time **System & Network** telemetry (CPU, RAM, disk, per-app memory, live latency to iRacing / LMU / Cloudflare) and **Companion App** monitoring with 1-click launch & **Fix All**.

### Integrated Transparent 7.1 Sound Overlay
- Native Rust port of Sound Overlay using Windows Core Audio (`IAudioMeterInformation::GetChannelsPeakValues`) — zero loopback capture, negligible CPU.
- Independent always-on-top transparent GPUI popup window (`Pop 7.1 HUD` / `◰ 7.1 Overlay`) with live 18-segment LED peak bars (`FL, FR, C, LFE, RL, RR, SL, SR`), white peak-hold markers, `dB` / `%` toggle, device switcher, adjustable opacity, and **Compact Borderless Mode** (`⇲`, drag anywhere, double-click to expand).

### NVIDIA Display & Surround Validation
- Live Windows Display & `nvapi64.dll` topology visualization (resolutions, refresh rates, primary marker, Surround span detection).
- Save named Display / Surround profiles (`%APPDATA%\Rigmaster\display-profiles.json`), validate live compliance against your expected profile, and re-apply configurations in one click.

### 6-Sim + SimHub + Marvin Config Change Timeline & Revert
- Automatic config discovery, SHA-256 snapshotting, semantic field-level diffing, baseline pinning (`Pin ★`), and 1-click **Revert / Restore** across:
  - **iRacing** (`app.ini`, `core.ini`, `rendererDX11Monitor.ini`)
  - **Le Mans Ultimate** (`Settings.JSON`, `Config_DX11.ini`)
  - **RaceRoom (R3E)** (`graphics_options.xml`, `audio_options.xml`, `hud_options.xml`)
  - **Assetto Corsa Evo (ACE)** (`video.videosettings`, `audio.audiosettings`, `input_settings.inputsettings`, `camerasettings.camerasettings`)
  - **Assetto Corsa Rally (ACR)** (`GameUserSettings.ini`, `*.videosettings`)
  - **Automobilista 2 (AMS2)** (`ffb_custom_settings.txt`, `graphicsconfigdx11.xml`, `triplescreensettings.xml`)
  - **SimHub** (`ShakeITBassShakersSettingsV2.json`, `DashStudioSettings.json`, `ControlMapperPlugin.GeneralSettingsV2.json`)
  - **Marvin's AIRA Refactored (MAIRA)** (`Settings.xml`)

### Fanatec SDK + Moza Handbrake & Shifter Live Telemetry
- Dynamic runtime bridge to `RigmasterFanatec.dll` (Fanatec SDK 5.17): live wheelbase identification, firmware, max torque (Nm), and Auto-Setup tuning readout (`SEN`, `FF`, `NDP`, `BRF`).
- Real-time USB HID / WinMM joystick polling for **Fanatec** wheel/pedals, **Moza Handbrake** (interactive `Linear`, `Progressive`, `S-Curve`, `Rally Bite` response curves + min/max deadzones + live input marker), and **Moza HGP / SGP Shifter** (live H-Gate / Sequential gear display).

### Marvin Force Feedback (MAIRA) & SimHub Compliance
- Reads and updates per-car/track/wet-dry contexts directly in `MarvinsAIRA Refactored\Settings.xml`, validates expected baselines per wheelbase GUID, and tracks SimHub configuration compliance with full timeline history.

### SteelSeries GG / Sonar Audio Doctor & Tests
- Checks local GG/Sonar API (`coreProps.json` → `https://127.0.0.1:6327/subApps`), re-routes Sonar channels to your headset, restarts SteelSeries GG, and triggers channel tone & 42Hz bass-shaker kerb-strike tests.

## Repository layout

```
Cargo.toml
src/
  main.rs                    # GPUI Kit entrypoint
  theme.rs                   # Concept C "Modular Pitwall" design tokens
  state.rs                   # Shared state, persistence, and background pollers
  backend/                   # WASAPI meter, Sonar, NVIDIA Surround, Fanatec/Moza, 6-sim Timeline, Marvin XML, SimHub, System health
  ui/                        # Modular Pitwall shell, Cockpit, Displays, Audio, Hardware, Compliance, Timeline, Sound Overlay
  Rigmaster.Fanatec.Native/  # Optional C++ bridge DLL source over Fanatec SDK static lib
```

### Excluded from version control

The following local directories/files are intentionally excluded in `.gitignore` and **must not be committed or pushed** to this repository:

- **`resources/fanatec-sdk/`** and **`src/Rigmaster.Fanatec.Native/lib/*.lib`** — Copyrighted third-party Fanatec SDK headers, static libraries, documentation, and samples. Do not redistribute or commit these files; obtain the Fanatec SDK directly from Fanatec and place it locally to build the native bridge.
- **`resources/racing-prep/`** — The legacy *Racing Prep* reference app. Kept locally only for historical reference and excluded from Git.
- **`target/`**, **`dist/`**, **`bin/`**, **`obj/`** — Build and release artifacts.

## Building

Requirements: Rust (MSVC toolchain `x86_64-pc-windows-msvc`) and Visual Studio 2022 C++ Build Tools (v143).

```powershell
# Debug build & run
cargo run

# Optimized release build
cargo build --release
# → target\release\rigmaster.exe
```

Place `RigmasterFanatec.dll` next to `rigmaster.exe` (or in `src\Rigmaster.Fanatec.Native\bin\x64\Release\`) to enable Fanatec SDK hardware telemetry & tuning.
