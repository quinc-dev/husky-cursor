# ADR — Husky Windows Suite (Modular Cargo Workspace, v0.9.0)

- **Status:** Locked v0.9.0 `[auto-director: TP1 approved]`
- **Date:** 2026-12-30
- **Workspace:** `C:\Users\Admin\OneDrive\Desktop\cat-cursor-win`

## Core Architecture Invariant (User Mandate)
**"Tách ra thành các module nhé không gộp chung"**: Each Windows customization surface MUST live in its own standalone Cargo workspace crate producing its own independent binary (`.exe`), with **zero cross-module runtime coupling** and **100% reversible user-mode changes** (never patching `explorer.exe`, Winlogon, or UEFI).

## Cargo Workspace Topology (Wave 1)
1. **Root crate (kept in place — zero churn to existing git paths):** `husky-cursor` (`src/`, `Cargo.toml`, `assets/`) — v0.8.0 cursor + 2.5D D3D11 pet + procedural SFX (`src/audio.rs`) + thrown toy physics (`src/toy.rs`).
2. **`crates/husky-tokens` (pure library crate, 0 Win32 deps):** Single source of truth for the Siberian Husky palette (`#252A32` charcoal, `#1A1F26` ink, `#F4F6F9` snow white, `#4DC3FF` ice blue, `#E5B437` amber, `#12151B` matte obsidian), app data root helper (`%LOCALAPPDATA%\HuskySuite`), and pure `build_wav()` PCM RIFF encoder.
3. **`crates/husky-sounds` (CLI binary `husky-sounds.exe`):** Exports 6 procedural WAV files (`husky_notify`, `husky_alert`, `husky_error`, `husky_usb_in`, `husky_usb_out`, `husky_startup`) to `%LOCALAPPDATA%\HuskySuite\sounds\`, backs up the user's current `HKCU\AppEvents\Schemes\Apps\.Default` values to `sounds-backup.json` **before** any mutation, and supports:
   - `apply` (backup + write Husky sound scheme to `HKCU`)
   - `restore` (restore exact backed-up scheme, or clear Husky entries)
   - `export --out <dir>` (dry-run/export WAVs without touching registry)
   - `status` (read current state)
4. **`crates/husky-theme-pack` (CLI binary `husky-theme-pack.exe`):** Generates a sleek, minimal Siberian Husky desktop wallpaper (procedural matte charcoal `#181C23` -> deep slate `#12151B` with subtle crisp ice-blue `#4DC3FF` geometric frost & minimal Husky silhouette accent — BMP/PNG, zero slop, zero bloat) + standard Windows `.theme` manifest (`Husky.theme` referencing wallpaper, dark mode, accent `#4DC3FF`, and optional `husky-sounds` WAVs if present), backs up previous wallpaper path to `theme-backup.json`, and supports:
   - `apply` (backup + `SystemParametersInfoW(SPI_SETDESKWALLPAPER)` + write `.theme`)
   - `restore` (restore previous wallpaper path)
   - `export --out <dir>` (generate wallpaper + `.theme` cleanly without mutating OS)
   - `status`
5. **`crates/husky-icons` (CLI binary `husky-icons.exe`):** Replaced `husky-terminal` per user feedback (focus on everyday visible Windows surfaces for non-tech users!). Generates crisp multi-size procedural Windows `.ico` files (32-bit BGRA DIB frames at `16, 32, 48, 64` px, zero external crates) for:
   - `recycle_empty.ico` (clean frosty bowl / empty dog dish)
   - `recycle_full.ico` (full dog dish with cozy bone/crumbs)
   - `this_pc.ico` (sleek slate monitor with Husky ice-blue badge)
   - `husky_folder.ico` (warm charcoal/ice-blue folder with Husky ear silhouette)
   Backs up existing `HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\CLSID\{645FF040-5081-101B-9F08-00AA002F954E}\DefaultIcon` (Recycle Bin) and `{20D04FE0-3AEA-1069-A2D8-08002B30309D}\DefaultIcon` (This PC) into `icons-backup.json` **before** mutating (fail-closed: refuses to overwrite existing backup). Supports `apply`, `restore`, `export --out <dir>`, and `status`. Triggers `SHChangeNotify(SHCNE_ASSOCCHANGED)` on `apply`/`restore`.
6. **`crates/husky-hub` (GUI binary `husky-hub.exe`):** Thin, zero-runtime native Win32 **Husky Suite Hub** (`468×468` client area, matte obsidian `#12151B`, hairline dividers, snow-white `#EEF2F8` active pills, ice-blue `#4DC3FF` accent, green `#4AD680` status dots, anti-aliased SDF rounded controls, zero nested boxes, `DT_NOPREFIX`). Controls every independent module strictly by invoking its sibling `.exe` (`apply`/`restore`/`status` or launching/stopping `husky-cursor.exe`) — **zero duplicated logic**:
   - **Module rows:** `Husky Cursor` (`Start`/`Stop`), `Sound Scheme` (`Apply`/`Restore`), `Wallpaper & Theme` (`Apply`/`Restore`), `Desktop Icons` (`Apply`/`Restore`).
   - **Footer:** **Start with Windows** toggle (`HKCU\Software\Microsoft\Windows\CurrentVersion\Run\HuskyCursor`, reversible delete on disable), **Export Assets**, and **Open Folder**.
   - Supports `--render-preview <path.bmp>` for headless pixel QA of the actual AA software-rendered UI.

## Tri-Boundary & Safety Guards
- **Null/Missing Paths:** Create parent directories safely; fail gracefully with actionable message if `%LOCALAPPDATA%` is missing.
- **Fail-Closed Backups:** All backups are pinned under `%LOCALAPPDATA%\HuskySuite\backups\{sounds,theme,icons}-backup.json`. `apply` **aborts** if creating/writing the backup fails, and **never overwrites** an existing backup file on repeated `apply`.
- **Absent vs Present Restore:** Each registry entry is stored as `Option<String>`; `restore` deletes values that were previously `None`, restores exact strings for `Some(v)`, cleans up generated `Husky.theme` files on `theme-pack restore`, and deletes the backup JSON only after `restore` succeeds.
- **Scope Clarity (`theme-pack`):** `apply` backs up and sets the wallpaper via `SPI_SETDESKWALLPAPER` and writes `%LOCALAPPDATA%\HuskySuite\theme\Husky.theme` (without silently mutating unrelated OS dark-mode/accent registry keys); `restore` restores the exact prior wallpaper and deletes `Husky.theme`.
- **Build & Copy Oracle:** `build.ps1` runs `cargo test --workspace --release` and `cargo build --workspace --release`, then copies all 5 standalone binaries (`husky-cursor.exe`, `husky-sounds.exe`, `husky-theme-pack.exe`, `husky-icons.exe`, `husky-hub.exe`) from `$env:CARGO_TARGET_DIR\release\` into `dist\`.
- **Dry-Run / Testability:** Every new crate exposes pure generators + `--out <dir>` export mode so `cargo test` validates WAV headers, BMP dimensions/pixels, `.theme` INI syntax, and `.ico` multi-size headers/PNG frames **without mutating the host machine**.
- **No Unrequested OS Mutations:** We build, test, and run `export` dry-runs in scratch/dist; we do **not** forcibly alter the user's live Windows wallpaper/sounds/icons/registry without explicit approval.

## Deferred to Wave 2 (Clean Future Crates)
- `crates/husky-taskbar` (standalone click-through mini Husky strip along `Shell_TrayWnd` top edge).

## Verification Oracle
- `.\build.ps1 -Test` (`cargo test --workspace --release` + `cargo build --workspace --release` + copy 5 `.exe` binaries to `dist\`, `exit 0`, zero warnings).
- Headless UI screenshot `.\dist\husky-hub.exe --render-preview scratch/hub_preview.bmp` inspected visually via `read_file`.
- Decoupled `universal-director` TP1 + TP3 approval.
