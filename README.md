# Husky Windows Suite (`v0.11.0`)

Lightweight, modular, zero-runtime **Windows 10/11 desktop customization suite** built in **Rust + Win32 + Direct3D 11**. Every module ships as its own standalone `.exe` with fail-closed backups under `%LOCALAPPDATA%\HuskySuite\backups\` and 1-click **Restore**.

## Standalone Modules (`dist/`)
| Module | What It Does | Background Needed? |
| :--- | :--- | :--- |
| **`husky-hub.exe`** | Unified control center (`Outfit`, `Pointer Toy`, `Size`, `Behavior`, `Start with Windows`, `Check Update`, `Apply`/`Restore`) | No (open only when changing settings) |
| **`husky-cursor.exe`** | 2.5D D3D11 Baby Siberian Husky overlay (heterochromia eyes, blush ears, `With Shirt`/`No Shirt`, `Yawn`/`PlayBow`/`Howl`/`Dizzy`/`Happy`/`Sleep`, procedural WAV SFX, middle-click thrown toy physics) | Yes (live animation + pointer swap) |
| **`husky-sounds.exe`** | 6 procedural Windows sound events (`notify`, `alert`, `error`, `usb_in`, `usb_out`, `startup`) + `preview` | No (persisted in `HKCU`) |
| **`husky-icons.exe`** | 8 multi-resolution (`16–256px`) 2D flat-vector Husky `.ico` files (`This PC`, `Recycle Bin` empty/full, `User Profile`, `Folder`, `Downloads`, `Pictures`, `Music`) | No (persisted in `HKCU`) |

## Install (Any Windows 10/11 x64 PC)
1. Download and extract **`release-v0.11.0-husky-suite.zip`** into a permanent folder (e.g. `C:\Tools\HuskySuite\`). Keep all 4 `.exe` files together.
2. Double-click **`husky-hub.exe`**. *(Because the binaries are unsigned, Windows SmartScreen may show a warning — click **More info → Run anyway**.)*
3. Click **Launch** for Husky Cursor, **Test / Apply** for Sound Scheme, **Apply** for Desktop Icons, and toggle **Start with Windows** if desired.

## Uninstall / Restore
- Click **Stop** and **Restore** inside **`husky-hub.exe`**, turn off **Start with Windows**, then delete the extracted folder.
- Config lives at `%APPDATA%\cat-cursor-win\config.json` (kept for backward compatibility); backups live at `%LOCALAPPDATA%\HuskySuite\backups\`.

## Build From Source
```powershell
.\build.ps1 -Test
```

## License
[MIT](LICENSE)
