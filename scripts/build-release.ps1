# Build release bundles and copy to release/ directory
$ErrorActionPreference = "Stop"

Set-Location $PSScriptRoot/..
# Clean old bundle output before build
Remove-Item "src-tauri\target\release\bundle" -Recurse -Force -ErrorAction SilentlyContinue

cargo tauri build

# Clean entire release/ directory
$dest = Join-Path $PSScriptRoot "..\release"
if (Test-Path $dest) { Remove-Item $dest -Recurse -Force }
New-Item -ItemType Directory -Path $dest | Out-Null

$version = (Get-Content src-tauri/tauri.conf.json | ConvertFrom-Json).version
$buildDir = Join-Path $dest "VideoTool-$version"
New-Item -ItemType Directory -Path $buildDir | Out-Null

# Copy installers into VideoTool-{version}/
Copy-Item "src-tauri\target\release\bundle\nsis\*.exe" -Destination $buildDir -Force
Copy-Item "src-tauri\target\release\bundle\msi\*.msi" -Destination $buildDir -Force

# Copy extension into VideoTool-{version}/Extension/
Copy-Item "src-tauri\resources\extension" -Destination (Join-Path $buildDir "Extension") -Recurse

# Zip 1: Full package (installers + extension)
Compress-Archive -Path $buildDir -DestinationPath (Join-Path $dest "VideoTool-$version.zip")

# Zip 2: Extension only
Compress-Archive -Path (Join-Path $buildDir "Extension") -DestinationPath (Join-Path $dest "VideoTool-$version-extension.zip")

Write-Host "Build output: release/"
Get-ChildItem $dest -Depth 1 | Format-Table Name, @{N='Size';E={if($_.PSIsContainer){''}else{[math]::Round($_.Length/1MB,1).ToString()+'MB'}}} -AutoSize
