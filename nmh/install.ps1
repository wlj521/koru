[CmdletBinding()]
param(
  [string]$NativeHostName = "",
  [string[]]$ExtensionIds = @()
)

$ErrorActionPreference = "Stop"
$repoRoot = Split-Path -Parent $PSScriptRoot

if (-not $NativeHostName -or $ExtensionIds.Count -eq 0) {
  $configPath = Join-Path $repoRoot "config\browser-integration.json"
  if (-not (Test-Path $configPath)) {
    throw "Browser integration config not found: $configPath"
  }

  $config = Get-Content $configPath -Raw | ConvertFrom-Json
  if (-not $NativeHostName) {
    $NativeHostName = [string]$config.nativeHostName
  }
  if ($ExtensionIds.Count -eq 0) {
    foreach ($prop in $config.extensionIds.PSObject.Properties) {
      $ExtensionIds += @($prop.Value)
    }
  }
}

$ExtensionIds = @($ExtensionIds | Where-Object { $_ } | Select-Object -Unique)
if (-not $NativeHostName) { throw "Native host name is required." }
if ($ExtensionIds.Count -eq 0) { throw "At least one extension ID is required." }

$hostSource = Join-Path $PSScriptRoot "target\release\koru-nmh.exe"
$hostDir = Join-Path $env:LOCALAPPDATA "Koru\NativeMessagingHosts"
$hostExe = Join-Path $hostDir "koru-nmh.exe"
$manifestPath = Join-Path $hostDir "$NativeHostName.json"
$registryKeys = @(
  "HKCU\Software\Google\Chrome\NativeMessagingHosts\$NativeHostName",
  "HKCU\Software\Microsoft\Edge\NativeMessagingHosts\$NativeHostName"
)

if (-not (Test-Path $hostSource)) {
  throw "Native host executable not found: $hostSource. Run `cargo build --release` in the nmh directory first."
}

$allowedOrigins = @($ExtensionIds | ForEach-Object { "chrome-extension://$_/" })
$manifest = [ordered]@{
  name = $NativeHostName
  description = "Koru Native Messaging Host"
  path = $hostExe
  type = "stdio"
  allowed_origins = $allowedOrigins
}

New-Item -ItemType Directory -Force -Path $hostDir | Out-Null
Copy-Item -LiteralPath $hostSource -Destination $hostExe -Force
$utf8NoBom = New-Object System.Text.UTF8Encoding $false
[System.IO.File]::WriteAllText($manifestPath, ($manifest | ConvertTo-Json -Depth 5), $utf8NoBom)

foreach ($registryKey in $registryKeys) {
  & reg.exe add $registryKey /ve /t REG_SZ /d $manifestPath /f | Out-Null
  if ($LASTEXITCODE -ne 0) {
    throw "Failed to register native messaging host in $registryKey"
  }
}

Write-Host "Installed native messaging host:"
Write-Host "  Manifest: $manifestPath"
Write-Host "  Host name: $NativeHostName"
Write-Host "  Extension IDs: $($ExtensionIds -join ', ')"
Write-Host "  Registry: Chrome and Edge HKCU keys"
