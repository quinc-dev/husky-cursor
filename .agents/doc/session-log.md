# Session Log — `cat-cursor-win` (Husky Windows Suite)

## 2026-12-30 — v0.9.0 Modular Cargo Workspace + Hub + Pure-SVG
- **Goal:** Split Husky Windows customization into standalone, reversible, zero-runtime modules tailored for everyday users (`husky-hub`, `husky-cursor`, `husky-sounds`, `husky-theme-pack`, `husky-icons`) + unified pure-SVG icon pack (`assets/svg/`).
- **Key Decisions:** Dropped `husky-terminal` in favor of `husky-icons` (Recycle Bin bowl + This PC + Folder); pinned fail-closed backups under `%LOCALAPPDATA%\HuskySuite\backups\`; added **Start with Windows** toggle in `husky-hub`.
- **Verify:** `.\build.ps1 -Test` (`exit 0`, 0 warnings, 11/11 tests) · `sanitize_svg.py` (`exit 0`, 5 SVGs) · `release-v0.9.0-husky-suite.zip` (`773 KB`).

## 2026-12-30 — v0.8.0 Audio + Thrown Toy Physics
- **Goal:** Add zero-asset procedural WAV SFX (`src/audio.rs`) and interactive thrown toy physics (`src/toy.rs`) to `husky-cursor`.
- **Verify:** `.\build.ps1 -Test` (`exit 0`, 6/6 tests) · `--self-test` (`exit 0`).

## 2026-12-30 — v0.2 Husky Edition Upgrade
- Baby/Adult Siberian Husky rig, thin ink outline, custom toy cursors, and diegetic FX.
