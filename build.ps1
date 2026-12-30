param(
    [switch]$Test
)

$ErrorActionPreference = "Stop"
$env:CARGO_TARGET_DIR = Join-Path $env:LOCALAPPDATA "cargo-targets\cat-cursor-win"
New-Item -ItemType Directory -Force -Path $env:CARGO_TARGET_DIR | Out-Null
New-Item -ItemType Directory -Force -Path "dist" | Out-Null

if ($Test) {
    cargo test -p husky-suite -p husky-tokens --release
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
}

cargo build -p husky-suite --release
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

Remove-Item "dist\cat-cursor-win.exe","dist\husky-cursor.exe","dist\husky-hub.exe","dist\husky-icons.exe","dist\husky-sounds.exe","dist\husky-theme-pack.exe" -Force -ErrorAction SilentlyContinue
$src = Join-Path $env:CARGO_TARGET_DIR "release\HuskySuite.exe"
$dst = Join-Path (Get-Location) "dist\HuskySuite.exe"
Copy-Item -Path $src -Destination $dst -Force
Get-Item $dst | Select-Object Name, Length, LastWriteTime
