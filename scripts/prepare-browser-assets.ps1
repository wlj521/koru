$ErrorActionPreference = "Stop"

$root = Split-Path -Parent $PSScriptRoot
$nmhDir = Join-Path $root "nmh"
$resourcesDir = Join-Path $root "src-tauri\resources"
$resourceNmhDir = Join-Path $resourcesDir "nmh"

Push-Location $nmhDir
cargo build --release
Pop-Location

if (Test-Path $resourceNmhDir) {
  Remove-Item -LiteralPath $resourceNmhDir -Recurse -Force
}

New-Item -ItemType Directory -Force -Path $resourceNmhDir | Out-Null

Copy-Item -LiteralPath (Join-Path $nmhDir "target\release\video-tool-nmh.exe") -Destination $resourceNmhDir

Write-Host "Prepared browser assets:"
Write-Host "  Native host: $resourceNmhDir"
