# ADR — Cat Cursor Windows (Rust + Win32 + D3D11 2.5D Bone Rig)

- **Status:** Locked `[auto-director: TP1 approved]`
- **Date:** 2026-12-30
- **Workspace:** `C:\Users\Admin\OneDrive\Desktop\cat-cursor-win`
- **Reference:** `brocketdesign/cat-cursor` (`windows/` C# + `cat.hlsl`), inspected in scratch.

## Decisions
1. **Stack (A1):** Native Rust (`windows` crate + `serde`/`serde_json`) targeting Windows 10/11 x64. Single standalone `.exe`, zero external runtimes. Build cache redirected via `CARGO_TARGET_DIR=%LOCALAPPDATA%\cargo-targets\cat-cursor-win` to keep OneDrive clean.
2. **Rendering Medium (A2):** 2.5D Bone Rig + analytic capsule-SDF Direct3D 11 shader (`cat.hlsl`, `vs_4_0`/`ps_4_0`, HW GPU with WARP software fallback) rendered to a premultiplied BGRA DIBSection and presented with `UpdateLayeredWindow`.
3. **MVP Scope (A3):**
   - Click-through topmost overlay (`WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TOPMOST`).
   - Global mouse clicks/scroll via `RegisterRawInputDevices` (mouse only — **zero keyboard logging**).
   - Full core state machine: `idle`, `walk`, `run`, `sit`, `loading`, `sleep`, `wake`, `left_paw`, `right_paw`, `both_paws`, `drag`, `fall` (dizzy), `purr` (gentle shake), `stretch`, `roll` (scroll).
   - Typing detection via `GetLastInputInfo` delta without mouse events (privacy-safe auto-hide option).
   - Fullscreen game pause via `SHQueryUserNotificationState`.
   - Per-monitor DPI scaling.
   - System tray icon + context menu (Toggle On/Off, Switch built-in character preset, Reload `config.json`, Open Config Folder, Quit).
   - Global hotkey `Ctrl+Alt+Shift+C` to toggle visibility.
   - Adaptive frame pacing: `60 Hz` active/moving, `~15 Hz` subtle breathing/sit, `~4 Hz` sleeping (near-0% CPU when idle).
4. **Deferred to v2 (Ponytail YAGNI):** Toys (yarn/mouse/feather), procedural WAV sound playback, full GUI Settings studio window, superhero powers, emoji/image mode.
5. **Repo Isolation (A4):** Standalone git repository at `C:\Users\Admin\OneDrive\Desktop\cat-cursor-win`.

## Verification Oracle
- `cargo test --release` (`exit 0`) covering Follower state transitions, Pose spring stability, Rig prim bounds, and Config JSON roundtrip.
- `cargo build --release` (`exit 0`, zero errors).
- `--self-test` renders headless BMP snapshots (`idle`, `walk`, `sleep`, `dizzy`) via the real D3D11 pipeline and verifies non-empty alpha coverage + zero panics.
- Visual `read_file` inspection of rendered snapshots.
