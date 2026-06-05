$ErrorActionPreference = "Stop"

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
Pop-Location

if (Test-Path $resourceNmhDir) {
  Remove-Item -LiteralPath $resourceNmhDir -Recurse -Force
}

New-Item -ItemType Directory -Force -Path $resourceNmhDir | Out-Null

Copy-Item -LiteralPath (Join-Path $nmhDir "target\release\video-tool-nmh.exe") -Destination $resourceNmhDir

# Build extension TypeScript
Write-Host "Building extension..."
Push-Location $extDir
pnpm build
Pop-Location

# Sync extension to resources
if (Test-Path $resourceExtDir) {
  Remove-Item -LiteralPath $resourceExtDir -Recurse -Force
}

Copy-Item -LiteralPath $extDir -Destination $resourceExtDir -Recurse

# Clean up files that should not be bundled
$cleanupDirs = @('node_modules', 'src')
$cleanupFiles = @('pnpm-lock.yaml', 'tsconfig.json', 'package.json')
foreach ($dir in $cleanupDirs) {
  $target = Join-Path $resourceExtDir $dir
  if (Test-Path $target) { Remove-Item -LiteralPath $target -Recurse -Force }
}
foreach ($file in $cleanupFiles) {
  $target = Join-Path $resourceExtDir $file
  if (Test-Path $target) { Remove-Item -LiteralPath $target -Force }
}

Write-Host "Prepared browser assets:"
Write-Host "  Native host: $resourceNmhDir"
Write-Host "  Extension:   $resourceExtDir"
