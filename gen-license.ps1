#!/usr/bin/env pwsh
# 生成 Koru 激活码
# 用法: cd 到项目根目录后执行 powershell -File gen-license.ps1

$ErrorActionPreference = "Stop"
Set-Location $PSScriptRoot/src-tauri
cargo run --bin license-gen -- issue --private ../license-private.key --now
