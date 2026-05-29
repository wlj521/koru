$ErrorActionPreference = "Stop"

$root = Split-Path -Parent $PSScriptRoot
$nmhDir = Join-Path $root "nmh"
$extDir = Join-Path $root "extension"
$resourcesDir = Join-Path $root "src-tauri\resources"
$resourceNmhDir = Join-Path $resourcesDir "nmh"
$resourceExtDir = Join-Path $resourcesDir "extension"

# Build NMH
Push-Location $nmhDir
cargo build --release
Pop-Location

if (Test-Path $resourceNmhDir) {
  Remove-Item -LiteralPath $resourceNmhDir -Recurse -Force
}

New-Item -ItemType Directory -Force -Path $resourceNmhDir | Out-Null

Copy-Item -LiteralPath (Join-Path $nmhDir "target\release\video-tool-nmh.exe") -Destination $resourceNmhDir

# Sync extension to resources
if (Test-Path $resourceExtDir) {
  Remove-Item -LiteralPath $resourceExtDir -Recurse -Force
}

Copy-Item -LiteralPath $extDir -Destination $resourceExtDir -Recurse -Exclude "node_modules","pnpm-lock.yaml","tsconfig.json","package.json"

Write-Host "Prepared browser assets:"
Write-Host "  Native host: $resourceNmhDir"
Write-Host "  Extension:   $resourceExtDir"
