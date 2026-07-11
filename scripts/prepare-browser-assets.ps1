$ErrorActionPreference = "Stop"

. (Join-Path $PSScriptRoot "copy-extension-assets.ps1")

$root = Split-Path -Parent $PSScriptRoot
$nmhDir = Join-Path $root "nmh"
$extDir = Join-Path $root "extension"
$resourcesDir = Join-Path $root "src-tauri\resources"
$resourceNmhDir = Join-Path $resourcesDir "nmh"
$resourceExtDir = Join-Path $resourcesDir "extension"

# --- Dependency checks ---
if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
    Write-Error "cargo not found. Install Rust: https://rustup.rs/"
    exit 1
}
if (-not (Get-Command pnpm -ErrorAction SilentlyContinue)) {
    Write-Error "pnpm not found. Install via: npm install -g pnpm"
    exit 1
}

# Build NMH
Push-Location $nmhDir
cargo build --release
if ($LASTEXITCODE -ne 0) { Pop-Location; Write-Error "NMH build failed"; exit 1 }
Pop-Location

if (Test-Path $resourceNmhDir) {
  Remove-Item -LiteralPath $resourceNmhDir -Recurse -Force
}

New-Item -ItemType Directory -Force -Path $resourceNmhDir | Out-Null

Copy-Item -LiteralPath (Join-Path $nmhDir "target\release\koru-nmh.exe") -Destination $resourceNmhDir

# Build extension TypeScript
Write-Host "Building extension..."
Push-Location $extDir
pnpm build
if ($LASTEXITCODE -ne 0) { Pop-Location; Write-Error "extension build failed"; exit 1 }
Pop-Location

# Sync extension runtime files to resources (see copy-extension-assets.ps1)
Copy-ExtensionRuntimeAssets -Source $extDir -Destination $resourceExtDir

Write-Host "Prepared browser assets:"
Write-Host "  Native host: $resourceNmhDir"
Write-Host "  Extension:   $resourceExtDir"
