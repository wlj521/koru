[CmdletBinding()]
param(
  [string]$ExtensionId = "neiphjlhlemoegdnabobibnbkghhdpnl"
)

$hostName = "com.videotool.native"
$hostSource = Join-Path $PSScriptRoot "target\release\video-tool-nmh.exe"
$hostDir = Join-Path $env:LOCALAPPDATA "VideoTool\NativeMessagingHosts"
$hostExe = Join-Path $hostDir "video-tool-nmh.exe"
$manifestPath = Join-Path $hostDir "$hostName.json"
$registryKeys = @(
  "HKCU\Software\Google\Chrome\NativeMessagingHosts\$hostName",
  "HKCU\Software\Microsoft\Edge\NativeMessagingHosts\$hostName"
)

if (-not (Test-Path $hostSource)) {
  throw "Native host executable not found: $hostSource. Run `cargo build --release` in the nmh directory first."
}

$manifest = Get-Content "$PSScriptRoot\manifest.chrome.json" | ConvertFrom-Json
$manifest.path = $hostExe
$manifest.allowed_origins = @("chrome-extension://$ExtensionId/")
New-Item -ItemType Directory -Force -Path $hostDir | Out-Null
Copy-Item -LiteralPath $hostSource -Destination $hostExe -Force
$utf8NoBom = New-Object System.Text.UTF8Encoding $false
[System.IO.File]::WriteAllText($manifestPath, ($manifest | ConvertTo-Json -Depth 4), $utf8NoBom)

foreach ($registryKey in $registryKeys) {
  & reg.exe add $registryKey /ve /t REG_SZ /d $manifestPath /f | Out-Null
  if ($LASTEXITCODE -ne 0) {
    throw "Failed to register native messaging host in $registryKey"
  }
}

Write-Host "Installed native messaging host:"
Write-Host "  Manifest: $manifestPath"
Write-Host "  Extension ID: $ExtensionId"
Write-Host "  Registry: Chrome and Edge HKCU keys"
