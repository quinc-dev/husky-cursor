param(
    [switch]$Test
)

$ErrorActionPreference = "Stop"
$env:CARGO_TARGET_DIR = Join-Path $env:LOCALAPPDATA "cargo-targets\cat-cursor-win"
New-Item -ItemType Directory -Force -Path $env:CARGO_TARGET_DIR | Out-Null
New-Item -ItemType Directory -Force -Path "dist" | Out-Null

if ($Test) {
    cargo test --release
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
}

cargo build --release
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

$src = Join-Path $env:CARGO_TARGET_DIR "release\husky-cursor.exe"
$dst = Join-Path (Get-Location) "dist\husky-cursor.exe"
Remove-Item (Join-Path (Get-Location) "dist\cat-cursor-win.exe") -Force -ErrorAction SilentlyContinue
Copy-Item -Path $src -Destination $dst -Force
Get-Item $dst | Select-Object Name, Length, LastWriteTime
