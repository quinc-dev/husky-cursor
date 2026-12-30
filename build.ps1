param(
    [switch]$Test
)

$ErrorActionPreference = "Stop"
$env:CARGO_TARGET_DIR = Join-Path $env:LOCALAPPDATA "cargo-targets\cat-cursor-win"
New-Item -ItemType Directory -Force -Path $env:CARGO_TARGET_DIR | Out-Null
New-Item -ItemType Directory -Force -Path "dist" | Out-Null

if ($Test) {
    cargo test --workspace --release
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
}

cargo build --workspace --release
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

$bins = @(
    "husky-cursor.exe",
    "husky-sounds.exe",
    "husky-icons.exe",
    "husky-hub.exe"
)
Remove-Item (Join-Path (Get-Location) "dist\cat-cursor-win.exe") -Force -ErrorAction SilentlyContinue
Remove-Item (Join-Path (Get-Location) "dist\husky-theme-pack.exe") -Force -ErrorAction SilentlyContinue
foreach ($b in $bins) {
    $src = Join-Path $env:CARGO_TARGET_DIR "release\$b"
    $dst = Join-Path (Get-Location) "dist\$b"
    Copy-Item -Path $src -Destination $dst -Force
}
Get-ChildItem -Path "dist\*.exe" | Select-Object Name, Length, LastWriteTime
