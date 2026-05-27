# Build release bundles and copy to release/ directory
$ErrorActionPreference = "Stop"

Set-Location $PSScriptRoot/..
cargo tauri build

$dest = Join-Path $PSScriptRoot "..\release"
$version = (Get-Content src-tauri/tauri.conf.json | ConvertFrom-Json).version
New-Item -ItemType Directory -Force -Path $dest | Out-Null

# Clean previous build
$buildDir = Join-Path $dest "VideoTool-$version"
if (Test-Path $buildDir) { Remove-Item $buildDir -Recurse -Force }
New-Item -ItemType Directory -Path $buildDir | Out-Null

# Copy installers into VideoTool-{version}/
Copy-Item "src-tauri\target\release\bundle\nsis\*.exe" -Destination $buildDir -Force
Copy-Item "src-tauri\target\release\bundle\msi\*.msi" -Destination $buildDir -Force

# Copy extension into VideoTool-{version}/Extension/
Copy-Item "src-tauri\resources\extension" -Destination (Join-Path $buildDir "Extension") -Recurse

# Zip 1: Full package (installers + extension)
$fullZip = Join-Path $dest "VideoTool-$version-package.zip"
if (Test-Path $fullZip) { Remove-Item $fullZip -Force }
Compress-Archive -Path $buildDir -DestinationPath $fullZip

# Zip 2: Extension only
$extZip = Join-Path $dest "VideoTool-$version-extension.zip"
if (Test-Path $extZip) { Remove-Item $extZip -Force }
Compress-Archive -Path (Join-Path $buildDir "Extension") -DestinationPath $extZip

Write-Host "Build output: release/"
Get-ChildItem $dest -Depth 1 | Format-Table Name, @{N='Size';E={if($_.PSIsContainer){''}else{[math]::Round($_.Length/1MB,1).ToString()+'MB'}}} -AutoSize
