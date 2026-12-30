# Husky Cursor (`cat-cursor-win` v0.2)

Lightweight native Windows **2.5D bone-rigged Siberian Husky Cursor** overlay in **Rust + Win32 + Direct3D 11** (`~388 KB` standalone `.exe`, zero external runtimes, near-0% CPU when idle/sleeping).

## Features (v0.2)
- **Focused on Siberian Husky (Baby & Adult):**
  - `Baby Husky` (default) — chubby pup proportions, bigger head, sparkling heterochromia eyes (ice blue + amber), short fluffy curled tail, red collar.
  - `Baby Husky (Silver)` — silver-gray coat with ice-blue eyes.
  - `Adult Husky` — athletic wolf-like proportions, taller upright ears, lush curled white-tipped tail.
  - `Adult Husky (Silver)` — silver-gray adult coat.
- **Sleek Thin Ink Outline:** Replaced the glaring thick white sticker border with a crisp `~1.3px` dark charcoal ink line.
- **Compact Default Size:** Defaults to `58%` scale with tray presets (`45%`, `58%`, `75%`, `92%`).
- **Custom Pointer Swapper (`src/cursor.rs`):** Replaces the Windows arrow with a procedural `32×32` toy cursor (**Bone**, **Yarn Ball**, **Tennis Ball**, **Laser Dot**, or **System Arrow**). Automatically restores the OS pointer on hide, quit, fullscreen game, `Drop`, and panic.
- **Diegetic Floating State FX (zero extra windows):**
  - **Sleep:** rising blue `Z z` glyphs.
  - **Dizzy:** 3 orbiting golden 4-point stars + high-contrast spiral eyes.
  - **Happy / Purr:** rising rose hearts.
  - **Click / Paw Tap:** sky-blue ripple ring under the paws.
  - **Tray `Test Reaction` submenu** to preview Dizzy / Happy / Sleep / Stretch anytime.
- **Global hotkey:** `Ctrl+Alt+Shift+C` toggles both Husky and custom pointer.

## Build & Run
```powershell
.\build.ps1 -Test                        # tests + release exe (~388 KB)
.\dist\cat-cursor-win.exe --self-test    # headless D3D11 + cursor check
.\dist\cat-cursor-win.exe                # launch overlay
```

Config file: `%APPDATA%\cat-cursor-win\config.json` (**Tray -> Open config folder**).
