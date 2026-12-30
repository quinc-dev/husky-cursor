# cat-cursor-win

Lightweight native Windows **2.5D bone-rigged Cat Cursor** overlay built in **Rust + Win32 + Direct3D 11** (`~373 KB` standalone `.exe`, zero external runtimes, near-0% CPU when idle/sleeping).

Inspired by and referencing the open-source architecture of [brocketdesign/cat-cursor](https://github.com/brocketdesign/cat-cursor).

## Features (v0.1 MVP)
- **Click-through topmost overlay** (`WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TOPMOST`) rendered via `UpdateLayeredWindow`.
- **2.5D Bone Rig + HLSL capsule-SDF shader** (`src/shader/cat.hlsl`) using Direct3D 11 (`vs_4_0`/`ps_4_0`) with automatic WARP software fallback.
- **Global mouse reactions (zero keyboard logging):** `RegisterRawInputDevices` captures only mouse clicks/scroll. Typing auto-hide uses `GetLastInputInfo` delta without reading any key.
- **Animations & states:** `idle`, `walk`, `run`, `sit`, `loading`, `sleep`, `wake`, `left_paw`, `right_paw`, `both_paws`, `drag`, `roll` (scroll), `stretch`, `purr` (gentle shake), `fall` (fast shake dizzy).
- **8 built-in presets:** Midnight, Marmalade, Tuxedo, Calico, Siamese, Fox, Bunny, Santa Paws.
- **Tray icon + global hotkey** (`Ctrl+Alt+Shift+C`) to toggle visibility, switch preset, reload `config.json`, or quit.
- **Adaptive frame pacing:** `60 Hz` while moving/reacting, `12 Hz` while resting/sleeping, `4 Hz` while hidden/fullscreen-game.

## Build & Run
```powershell
# Build release + run unit tests (keeps Cargo cache in %LOCALAPPDATA%, away from OneDrive)
.\build.ps1 -Test

# Run headless D3D11 render self-test (writes selftest_*.bmp)
.\dist\cat-cursor-win.exe --self-test

# Launch overlay
.\dist\cat-cursor-win.exe
```

## Customize (`config.json`)
On first run, the app creates `%APPDATA%\cat-cursor-win\config.json` (open it via **Tray Menu -> Open config folder**). You can tweak `preset`, `size`, `sleep_after_sec`, `allow_sleep`, `hide_while_typing`, `active_fps`, `idle_fps`, or provide a full `custom_style` object (colors, pattern, animal, accessory, body proportions).

## Project Structure
- `src/math.rs` — `P2`, `V2`, `V3`, `V4`, xorshift PRNG, angle/smoothing helpers.
- `src/style.rs` — `Animal`, `Pattern`, `Accessory`, `Style` presets, `AppConfig` JSON loader.
- `src/pose.rs` — 2.5D spring solver and `Animator` state poses.
- `src/rig.rs` — 2.5D bone projection (body, neck, head, ears, 4 legs, 18-segment tail, accessories).
- `src/follower.rs` — Leash-follow physics, shake-vs-petting detector, state transitions.
- `src/shader/cat.hlsl` — Analytic capsule-SDF shader with 4x edge supersampling.
- `src/renderer.rs` — Direct3D 11 offscreen renderer + DIBSection `Surface`.
- `src/win32.rs` — Layered window, Raw Input mouse listener, system tray, hotkey, DPI & fullscreen guards.
- `src/main.rs` — App loop, adaptive frame pacing, single-instance guard, `--self-test` & unit tests.
