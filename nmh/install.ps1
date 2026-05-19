$manifestPath = "$env:LOCALAPPDATA\Google\Chrome\User Data\NativeMessagingHosts\com.videotool.native.json"
$manifest = Get-Content "$PSScriptRoot\manifest.chrome.json" | ConvertFrom-Json
$manifest.path = Join-Path (Get-Location) "target\release\video-tool-nmh.exe"
$manifest | ConvertTo-Json | Set-Content $manifestPath
Write-Host "Installed to: $manifestPath"
