# Build a Windows release executable and collect editable scene/material templates.
# Usage: .\scripts\build-release.ps1 [-Target x86_64-pc-windows-msvc]
# Run on Windows with Rust and the MSVC C++ build tools installed. An alternate
# target requires its Rust standard library and matching SDK/linker beforehand.
param([string]$Target = "")
$ErrorActionPreference = "Stop"
$projectDir = Split-Path -Parent $PSScriptRoot
Push-Location $projectDir
try {
    if (-not $Target) { $Target = ((rustc -vV | Where-Object { $_ -like 'host: *' }) -replace '^host: ', '') }
    if (-not $Target) { throw "Could not determine Rust host target." }
    cargo build --release --locked --target $Target
    if ($LASTEXITCODE -ne 0) { throw "Cargo build failed." }
    $exe = if ($Target -like '*-windows-*') { 'terracry.exe' } else { 'terracry' }
    $output = Join-Path $projectDir "dist/$Target"
    New-Item -ItemType Directory -Force (Join-Path $output 'landscape'), (Join-Path $output 'materials') | Out-Null
    Copy-Item "target/$Target/release/$exe" (Join-Path $output $exe) -Force
    Copy-Item 'landscape/*.template.terra' (Join-Path $output 'landscape') -Force
    Copy-Item 'landscape/*.template.png' (Join-Path $output 'landscape') -Force
    Copy-Item 'materials/*.template.mat' (Join-Path $output 'materials') -Force
    Write-Host "Release folder: $output"
} finally { Pop-Location }
