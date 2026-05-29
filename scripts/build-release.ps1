# Build release bundles and copy to release/ directory
$ErrorActionPreference = "Stop"

Set-Location $PSScriptRoot/..
# Clean old bundle output before build
Remove-Item "src-tauri\target\release\bundle" -Recurse -Force -ErrorAction SilentlyContinue

# Check tauri CLI is available
if (-not (Get-Command pnpm -ErrorAction SilentlyContinue)) {
    Write-Error "pnpm not found. Install via: npm install -g pnpm"
    exit 1
}
pnpm tauri --version 2>$null
if ($LASTEXITCODE -ne 0) {
    Write-Error "@tauri-apps/cli not installed. Run: pnpm install"
    exit 1
}

# Read version and constants for NSIS defines
$version = (Get-Content src-tauri/tauri.conf.json | ConvertFrom-Json).version
$resourceDir = (Resolve-Path "src-tauri/resources").Path
$nativeHostExe = "video-tool-nmh.exe"
$nativeHostName = "com.videotool.native"
$browserExtensionId = "neiphjlhlemoegdnabobibnbkghhdpnl"

# Generate manifest.json for NSIS (needed at build time)
$manifestDir = Join-Path $resourceDir "nmh"
$manifestContent = @"
{
  "name": "$nativeHostName",
  "description": "Video Tool Native Messaging Host",
  "path": "",
  "type": "stdio",
  "allowed_origins": ["chrome-extension://$browserExtensionId/"]
}
"@
$manifestContent | Out-File -FilePath (Join-Path $manifestDir "$nativeHostName.json") -Encoding utf8 -Force

# --- NSIS defines and hooks are handled by beforeBuildCommand (scripts/generate-nsis-defines.mjs) ---
pnpm tauri build
if ($LASTEXITCODE -ne 0) { Write-Error "tauri build failed"; exit 1 }

# Clean entire release/ directory
$dest = Join-Path $PSScriptRoot "..\release"
if (Test-Path $dest) { Remove-Item $dest -Recurse -Force }
New-Item -ItemType Directory -Path $dest | Out-Null

$buildDir = Join-Path $dest "VideoTool-$version"
New-Item -ItemType Directory -Path $buildDir | Out-Null

# Auto-detect bundle output directory
$bundleBase = "src-tauri\target\release\bundle"
if (-not (Test-Path $bundleBase)) {
    Write-Error "Bundle directory not found: $bundleBase"
    exit 1
}

# Copy installers into VideoTool-{version}/
$nsisFiles = Get-ChildItem "$bundleBase\nsis\*.exe" -ErrorAction SilentlyContinue
$msiFiles = Get-ChildItem "$bundleBase\msi\*.msi" -ErrorAction SilentlyContinue

if ($nsisFiles) { Copy-Item $nsisFiles.FullName -Destination $buildDir -Force }
if ($msiFiles) { Copy-Item $msiFiles.FullName -Destination $buildDir -Force }

if (-not $nsisFiles -and -not $msiFiles) {
    Write-Warning "No installer files found under $bundleBase"
    if (Test-Path $bundleBase) {
        Get-ChildItem $bundleBase -Directory | ForEach-Object { Write-Warning "  Available: $($_.Name)" }
    }
}

# Copy extension into VideoTool-{version}/Extension/
Copy-Item "src-tauri\resources\extension" -Destination (Join-Path $buildDir "Extension") -Recurse

# Clean bundled extension of unnecessary files
$extRelease = Join-Path $buildDir "Extension"
$cleanupDirs = @('node_modules', 'src')
foreach ($dir in $cleanupDirs) {
  $target = Join-Path $extRelease $dir
  if (Test-Path $target) { Remove-Item -LiteralPath $target -Recurse -Force }
}

# Zip 1: Full package (installers + extension)
Compress-Archive -Path $buildDir -DestinationPath (Join-Path $dest "VideoTool-$version.zip")

# Zip 2: Extension only
Compress-Archive -Path (Join-Path $buildDir "Extension") -DestinationPath (Join-Path $dest "VideoTool-$version-extension.zip")

Write-Host "Build output: release/"
Get-ChildItem $dest -Depth 1 | Format-Table Name, @{N='Size';E={if($_.PSIsContainer){''}else{[math]::Round($_.Length/1MB,1).ToString()+'MB'}}} -AutoSize
