[CmdletBinding()]
param(
  [Parameter(Mandatory = $true)]
  [string]$ExtensionId
)

$hostName = "com.videotool.native"
$hostExe = Join-Path $PSScriptRoot "target\release\video-tool-nmh.exe"
$hostDir = Join-Path $env:LOCALAPPDATA "VideoTool\NativeMessagingHosts"
$manifestPath = Join-Path $hostDir "$hostName.json"
$registryKey = "HKCU\Software\Google\Chrome\NativeMessagingHosts\$hostName"

if (-not (Test-Path $hostExe)) {
  throw "Native host executable not found: $hostExe. Run `cargo build --release` in the nmh directory first."
}

$manifest = Get-Content "$PSScriptRoot\manifest.chrome.json" | ConvertFrom-Json
$manifest.path = $hostExe
$manifest.allowed_origins = @("chrome-extension://$ExtensionId/")
New-Item -ItemType Directory -Force -Path $hostDir | Out-Null
$utf8NoBom = New-Object System.Text.UTF8Encoding $false
[System.IO.File]::WriteAllText($manifestPath, ($manifest | ConvertTo-Json -Depth 4), $utf8NoBom)

& reg.exe add $registryKey /ve /t REG_SZ /d $manifestPath /f | Out-Null
if ($LASTEXITCODE -ne 0) {
  throw "Failed to register native messaging host in $registryKey"
}

Write-Host "Installed native messaging host:"
Write-Host "  Manifest: $manifestPath"
Write-Host "  Registry: $registryKey"
