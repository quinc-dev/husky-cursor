# Session Log — `cat-cursor-win`

## 2026-12-30 — v0.2 Husky Edition Upgrade
- **Goal:** Apply all user feedback: smaller default (`58%`), remove thick white sticker outline, add custom pointer swapper (`Bone`/`Yarn`/`Tennis`/`Laser`), make state FX unmistakable (`Zzz`, dizzy stars, hearts, tap ring), and focus exclusively on **Baby & Adult Siberian Husky**.
- **Verify:** `.\build.ps1 -Test` (`exit 0`, 0 warnings, 4/4 tests) · `--self-test` (`exit 0`) · visual `read_file` of `husky_v2_sheet.png`.

## 2026-12-30 — v0.1 Initial MVP (`ca86040`)
- Built Rust + Win32 + D3D11 2.5D bone-rigged overlay referencing `brocketdesign/cat-cursor`.
