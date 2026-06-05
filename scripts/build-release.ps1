# Build release bundles and copy to release/ directory
$ErrorActionPreference = "Stop"

Set-Location $PSScriptRoot/..

# --- Dependency checks ---
$missing = @()
if (-not (Get-Command pnpm -ErrorAction SilentlyContinue)) { $missing += "pnpm (npm install -g pnpm)" }
if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) { $missing += "cargo/rustc (https://rustup.rs/)" }
if (-not (Get-Command node -ErrorAction SilentlyContinue)) { $missing += "node (https://nodejs.org/)" }
if ($missing.Count -gt 0) {
    Write-Error "Missing dependencies:`n  $($missing -join "`n  ")"
    exit 1
}

# Ensure node_modules exist (fresh clone scenario)
if (-not (Test-Path "node_modules")) {
    Write-Host "node_modules not found, running pnpm install..."
    pnpm install
    if ($LASTEXITCODE -ne 0) { Write-Error "pnpm install failed"; exit 1 }
}
if (-not (Test-Path "extension\node_modules")) {
    Write-Host "extension/node_modules not found, running pnpm install in extension/..."
    Push-Location extension; pnpm install; Pop-Location
    if ($LASTEXITCODE -ne 0) { Write-Error "extension pnpm install failed"; exit 1 }
}

# Clean old bundle output before build
Remove-Item "src-tauri\target\release\bundle" -Recurse -Force -ErrorAction SilentlyContinue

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

if ($nsisFiles) { Copy-Item $nsisFiles.FullName -Destination $buildDir -Force }

if (-not $nsisFiles) {
    Write-Warning "No NSIS installer found under $bundleBase"
}

# Copy extension into VideoTool-{version}/Extension/
Copy-Item "src-tauri\resources\extension" -Destination (Join-Path $buildDir "Extension") -Recurse

# Zip: Full package (installers + extension)
Compress-Archive -Path $buildDir -DestinationPath (Join-Path $dest "VideoTool-$version.zip")

Write-Host "Build output: release/"
Get-ChildItem $dest -Depth 1 | Format-Table Name, @{N='Size';E={if($_.PSIsContainer){''}else{[math]::Round($_.Length/1MB,1).ToString()+'MB'}}} -AutoSize
