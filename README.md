# Husky Windows Suite (`v0.9.2`)

Modular, zero-runtime native Windows 10/11 desktop customization suite built in **Rust + Win32 + Direct3D 11**. Every module is its own standalone `.exe` with fail-closed backups under `%LOCALAPPDATA%\HuskySuite\backups\` and 1-click **Restore**.

## Standalone Modules (`dist/`)
| Module | Size | What It Customizes |
| :--- | :--- | :--- |
| **`husky-hub.exe`** | ~278 KB | Control center (`Start with Windows`, launch/stop, apply/restore per module, export packs) |
| **`husky-cursor.exe`** | ~429 KB | 2.5D D3D11 Siberian Husky overlay, custom toy pointer (`Bone`/`Yarn`/`Tennis`/`Laser`), procedural WAV SFX, middle-click thrown toy physics |
| **`husky-sounds.exe`** | ~265 KB | Windows sound scheme (USB connect/disconnect, notification, alert, error, startup) |
| **`husky-icons.exe`** | ~616 KB | Multi-size `.ico` (`16–256px`) for Recycle Bin (empty/full), This PC & Husky Folder (2D flat-vector illustration pack) |

## Build & Run
```powershell
.\build.ps1 -Test          # run all workspace tests + build 4 .exe into dist\
.\dist\husky-hub.exe       # open the Husky Windows Suite control center
```

## CLI Usage (Headless / Scriptable)
```powershell
.\dist\husky-sounds.exe <apply|restore|status|export --out DIR>
.\dist\husky-icons.exe <apply|restore|status|export --out DIR>
```

> Portable ZIP: extract `release-v0.9.2-husky-suite.zip` on any Windows 10/11 x64 PC and double-click `husky-hub.exe` (no Node, Python, .NET, or WebView2 required).
