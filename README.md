# Rigmaster

**Version 1.0.0** — ready-to-run build in `dist/Rigmaster-1.0.0/` (also zipped as `dist/Rigmaster-1.0.0.zip`; requires the .NET 8 Desktop Runtime).

A Windows app that gets your sim-racing rig race-ready: monitors your companion apps, audio chain, system and network health, manages **Fanatec FFB profiles** through the official Fanatec SDK, pulls car data from **iRacing** and **Le Mans Ultimate**, and diagnoses/repairs the **SteelSeries GG / Sonar** audio chain.

Rigmaster is the successor to the old *Racing Prep* tray app, rebuilt with a modern dark WPF UI.

## Features

### Dashboard
Continuous checks (configurable interval) with one-click fixes, plus a color-coded tray icon (green/amber/red) and balloon notifications:
- Required apps running (Discord, Steam, SimHub, Fanatec App, SteelSeries GG, …) — can start them
- Correct audio output/input device, volume and mute state — can switch the Windows default device (IPolicyConfig), set volume, unmute
- CPU / memory / disk / per-process memory / bandwidth thresholds
- Internet connectivity and ping targets (incl. iRacing servers)

### FFB Profiles (multi-manufacturer, Fanatec SDK apply)
- Profiles carry a **wheel base manufacturer** (Fanatec, Simucube, Moza, Asetek, Simagic, Logitech, Thrustmaster, …). Fanatec profiles are pushed to the hardware via the SDK; other manufacturers are stored as reference setups (the parameters map to their equivalents in True Drive / Pit House / etc.) until vendor SDKs are integrated
- Identifies a connected Fanatec wheel base via the SDK: model, steering wheel, pedals, firmware, **max torque (Nm)**, FullForce support, Auto Setup availability
- Reads and writes the **Tuning Menu (Automatic Setup)** block: SEN, FF, FFS, NDP, NFR, NIN, INT, FEI, FOR, SPR, DPR, SHO, FUL
- Profiles are bound to sim + car/class and are **torque-portable**: a profile stores the absolute Nm it targets, and FF is rescaled automatically when applied on a different base (4–25 Nm)
- **Measurable bump behaviour** per profile: *Bump sharpness* (FEI vs INT), *Bump absorption* (NDP/NFR), *Steering weight* (NIN/NFR), and *Torque at rim* in Nm
- Torque-aware bump presets: **Balanced**, **Kerb tamer**, **Max detail**, **Smooth cruiser** — values adapt to the connected base's torque class
- Profiles persist in `%APPDATA%\Rigmaster\profiles.json`

### Brake Profiles (separate from FFB — pedals are often another brand)
- Per-car/per-pedal-set brake profiles with their own manufacturer list (Fanatec, Heusinkveld, VRS, Simagic, Asetek, …), stored in `%APPDATA%\Rigmaster\brake-profiles.json`
- Fanatec pedals connected through the base: **BRF** (brake force) and **BLI** (brake level indicator) read via the SDK, with apply attempted (the SDK marks them not controllable via Auto Setup — verify on the wheel display)
- Manufacturer-neutral fields for any pedal set: max pedal force (kg), low/high deadzones, brake curve, notes — your source of truth for what's dialed into the vendor's software

### Mapping (profiles → car / track / weather)
- Bind an FFB profile + brake profile to any combination of sim, car, track and weather (Any/Dry/Damp/Wet/Night); empty fields are wildcards and the most specific mapping wins (car > track > weather)
- **Default FFB and brake profiles** cover everything without a mapping
- One-click Apply pushes a mapping's (or the defaults') profiles to the wheel base, torque-scaled, with brake settings included for Fanatec pedals
- Car/track dropdowns are fed by the sims and the track catalog; mappings persist in `%APPDATA%\Rigmaster\mappings.json`

### Tracks (iRacing + Le Mans Ultimate)
- Full track rosters per sim with INSTALLED / ON TRACK badges and name filtering
- **Self-updating catalog** (`%APPDATA%\Rigmaster\track-catalog.json`): seeded with the complete iRacing roster (captured from iracing.com) and the LMU base+DLC list, then continuously merged with reality — LMU's local REST API syncs the official list whenever the game runs, iRacing's tracks folder marks installed content, and the live session adds whatever you're driving

### Companion app checks (running + logged in)
Coach Dave Delta, Racelab, TrackTitan, Garage 61, iOverlay, Kapps, JRT and iRon ship as pre-configured monitored apps (disabled — enable the ones you use). Where externally detectable, a logged-in/licensed check runs on top of the running check: JRT via its `key.lic`, Kapps via its local API port, the Electron apps via their session/preference files. Garage 61, iOverlay and iRon expose no login state, so they get running-only checks.

### Cars (iRacing + Le Mans Ultimate)
- **iRacing**: installed cars enumerated from the iRacing install (registry-detected), live "on track" car read from the irsdk shared-memory session info — no login needed (iRacing has paused issuing new Data-API OAuth clients, so local sources are used)
- **LMU**: live car list and current selection from the game's local REST API (`http://127.0.0.1:6397/rest/race/car`), with Steam-folder enumeration as offline fallback
- One click creates a pre-filled FFB profile for any car

### Audio Doctor (SteelSeries GG / Sonar)
There is no official Sonar API; Rigmaster uses the GG suite's local HTTP servers (discovered via `coreProps.json` → `https://127.0.0.1:6327/subApps`). Checks, mildest-first recovery ladder, and verification:
1. GG processes alive, Sonar sub-app healthy, every routing channel running and pointing at an active device, headset visible, Sonar virtual endpoints present in Windows, SPDIF fallback present
2. **Re-route Sonar channels** to the current headset/SPDIF endpoint ids (fixes stale routing after the headset re-enumerates)
3. **Restart SteelSeries GG** — kills the full process tree and relaunches the GGEZ launcher, then waits for Sonar to report healthy
4. **USB-reset the Arctis Nova base station** (`pnputil /restart-device`, UAC prompt) so Windows re-enumerates audio + HID
5. Test tones on Headset / SPDIF / Sonar Gaming to verify the path end-to-end

### Speaker & shaker tests
- **Surround sweep**: every channel of the chosen output (front L/R, center, sub, rears, sides) gets a spoken announcement plus a humming tone routed only to that speaker — dead or swapped channels are obvious in seconds
- **Bass shaker test**: a kerb-strike pattern (42 Hz bursts in kerb-slat rhythm) and a calibration rumble played straight to the SimHub ShakeIt output device, verifying amp + wiring + shakers without involving SimHub; the device is presence-checked on the dashboard

### Rig hardware checks
Configurable presence checks for shifters, handbrakes, belt tensioners, motion platforms and shaker outputs — each detected via USB hardware id, audio endpoint name, or running process, so any manufacturer is supported.

## Repository layout

```
Rigmaster.slnx
src/
  Rigmaster/                 # WPF app (.NET 8, net8.0-windows, x64)
  Rigmaster.Fanatec.Native/  # C++ bridge DLL over the Fanatec SDK static lib
```

The Fanatec SDK ships as C++ static libraries with C++ class interfaces, so a thin native DLL (`RigmasterFanatec.dll`) exposes a flat C API that the app P/Invokes.

### Excluded from version control

The following local directories/files are intentionally excluded in `.gitignore` and **must not be committed or pushed** to this repository:

- **`resources/fanatec-sdk/`** and **`src/Rigmaster.Fanatec.Native/lib/*.lib`** — Copyrighted third-party Fanatec SDK headers, static libraries, documentation, and samples. Do not redistribute or commit these files; obtain the Fanatec SDK directly from Fanatec and place it locally to build the native bridge.
- **`resources/racing-prep/`** — The legacy *Racing Prep* reference app. Kept locally only for historical reference and excluded from Git.
- **`dist/`**, **`bin/`**, **`obj/`** — Build and release artifacts.

## Building

Requirements: .NET 8 SDK, Visual Studio 2022 Build Tools with the C++ workload (v143), and a local copy of the Fanatec SDK (v5.17 headers in `resources/fanatec-sdk/` and `EndorFanatecSdk64_VS2022_MD.lib` in `src/Rigmaster.Fanatec.Native/lib/`).

```powershell
# 1. Native Fanatec bridge (x64 Release)
msbuild src\Rigmaster.Fanatec.Native\Rigmaster.Fanatec.Native.vcxproj /p:Configuration=Release /p:Platform=x64

# 2. App (copies the bridge DLL to its output)
dotnet build src\Rigmaster\Rigmaster.csproj -c Release
# → src\Rigmaster\bin\Release\net8.0-windows\Rigmaster.exe
```

To produce a release package:

```powershell
dotnet publish src\Rigmaster\Rigmaster.csproj -c Release -r win-x64 --self-contained false -o dist\Rigmaster-1.0.0
```

Run with `--minimized` to start in the tray. Closing the window minimizes to tray; exit via the tray menu (which also has quick actions: run checks, fix all, start all apps, unmute).

## Configuration

Settings live in `%APPDATA%\Rigmaster\settings.json` and are all editable in the Settings page: monitored apps, preferred audio devices/volumes, Audio Doctor device fragments (headset name, SPDIF name, headset USB hardware id `USB\VID_1038&PID_12E5`, GG launcher path), ping targets, thresholds, check interval, autostart.
