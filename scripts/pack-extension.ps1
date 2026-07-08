# Pack browser extension into a zip file for store submission
$ErrorActionPreference = "Stop"

$root = Split-Path -Parent $PSScriptRoot
$extDir = Join-Path $root "extension"
$releaseDir = Join-Path $root "release"

# Read version from manifest.json
$manifest = Get-Content (Join-Path $extDir "manifest.json") -Raw | ConvertFrom-Json
$version = $manifest.version
if (-not $version) {
    Write-Error "Cannot read version from manifest.json"
    exit 1
}

Write-Host "Packing Koru Extension v$version..."

# Build extension
Write-Host "Building extension..."
Push-Location $extDir
pnpm build
if ($LASTEXITCODE -ne 0) { Write-Error "extension build failed"; Pop-Location; exit 1 }
Pop-Location

# Ensure release/ directory exists
if (-not (Test-Path $releaseDir)) {
    New-Item -ItemType Directory -Force -Path $releaseDir | Out-Null
}

# Pack dist/ into zip
$zipName = "koru-extension-$version.zip"
$zipPath = Join-Path $releaseDir $zipName

# Remove old zip if exists
if (Test-Path $zipPath) {
    Remove-Item -LiteralPath $zipPath -Force
}

Write-Host "Creating zip package..."
Compress-Archive -Path (Join-Path $extDir "dist/*") -DestinationPath $zipPath -Force

Write-Host ""
Write-Host "Pack complete!" -ForegroundColor Green
Write-Host "  Version: $version"
Write-Host "  Output:  $zipPath"
Write-Host "  Size:    $([math]::Round((Get-Item $zipPath).Length / 1KB, 1)) KB"
