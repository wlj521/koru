$ErrorActionPreference = "Stop"

. (Join-Path $PSScriptRoot "copy-extension-assets.ps1")

$root = Split-Path -Parent $PSScriptRoot
$extDir = Join-Path $root "extension"

# Build extension
Write-Host "Building extension..."
Push-Location $extDir
pnpm build
if ($LASTEXITCODE -ne 0) { Write-Error "extension build failed"; Pop-Location; exit 1 }
Pop-Location

# Sync runtime files to install directory (same file set as the bundled extension)
$dest = Join-Path $env:LOCALAPPDATA "Koru\Extension"
Copy-ExtensionRuntimeAssets -Source $extDir -Destination $dest

Write-Host "Extension synced to: $dest"
