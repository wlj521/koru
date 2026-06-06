$ErrorActionPreference = "Stop"

$root = Split-Path -Parent $PSScriptRoot
$extDir = Join-Path $root "extension"

# Build extension
Write-Host "Building extension..."
Push-Location $extDir
pnpm build
if ($LASTEXITCODE -ne 0) { Write-Error "extension build failed"; Pop-Location; exit 1 }
Pop-Location

# Sync to install directory
$dest = Join-Path $env:LOCALAPPDATA "VideoTool\Extension"
if (-not (Test-Path $dest)) {
    New-Item -ItemType Directory -Force -Path $dest | Out-Null
}

# Remove stale dist/ to avoid leftover files
$distDest = Join-Path $dest "dist"
if (Test-Path $distDest) {
    Remove-Item -Recurse -Force $distDest
}

Copy-Item -LiteralPath (Join-Path $extDir "dist") -Destination $dest -Recurse -Force
Copy-Item -LiteralPath (Join-Path $extDir "manifest.json") -Destination $dest -Force

Write-Host "Extension synced to: $dest"
