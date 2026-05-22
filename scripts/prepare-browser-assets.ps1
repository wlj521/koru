$ErrorActionPreference = "Stop"

$root = Split-Path -Parent $PSScriptRoot
$extensionDir = Join-Path $root "extension"
$nmhDir = Join-Path $root "nmh"
$resourcesDir = Join-Path $root "src-tauri\resources"
$resourceExtensionDir = Join-Path $resourcesDir "extension"
$resourceNmhDir = Join-Path $resourcesDir "nmh"
$ytDlpSource = Join-Path $root "ffmpeg\yt-dlp.exe"
$ytDlpResource = Join-Path $resourcesDir "yt-dlp.exe"

Push-Location $extensionDir
pnpm build
Pop-Location

Push-Location $nmhDir
cargo build --release
Pop-Location

if (Test-Path $resourceExtensionDir) {
  Remove-Item -LiteralPath $resourceExtensionDir -Recurse -Force
}
if (Test-Path $resourceNmhDir) {
  Remove-Item -LiteralPath $resourceNmhDir -Recurse -Force
}

New-Item -ItemType Directory -Force -Path $resourceExtensionDir | Out-Null
New-Item -ItemType Directory -Force -Path $resourceNmhDir | Out-Null

Copy-Item -LiteralPath (Join-Path $extensionDir "manifest.json") -Destination $resourceExtensionDir
Copy-Item -LiteralPath (Join-Path $extensionDir "icon16.png") -Destination $resourceExtensionDir
Copy-Item -LiteralPath (Join-Path $extensionDir "icon48.png") -Destination $resourceExtensionDir
Copy-Item -LiteralPath (Join-Path $extensionDir "icon128.png") -Destination $resourceExtensionDir
Copy-Item -LiteralPath (Join-Path $extensionDir "dist") -Destination $resourceExtensionDir -Recurse
Copy-Item -LiteralPath (Join-Path $nmhDir "target\release\video-tool-nmh.exe") -Destination $resourceNmhDir
if (Test-Path $ytDlpSource) {
  Copy-Item -LiteralPath $ytDlpSource -Destination $ytDlpResource
}

Write-Host "Prepared browser assets:"
Write-Host "  Extension: $resourceExtensionDir"
Write-Host "  Native host: $resourceNmhDir"
if (Test-Path $ytDlpResource) {
  Write-Host "  yt-dlp: $ytDlpResource"
}
