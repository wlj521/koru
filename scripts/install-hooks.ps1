# Point Git at the in-repo hooks directory (.githooks).
#
# There is no CI (the repo lives on Gitee, which does not run GitHub Actions),
# so a pre-push hook is the only automatic guard. This is a one-time setup per
# clone: `pnpm hooks:install`.
$ErrorActionPreference = "Stop"

Set-Location $PSScriptRoot/..

git config core.hooksPath .githooks
if ($LASTEXITCODE -ne 0) {
    Write-Error "failed to set core.hooksPath"
    exit 1
}

Write-Host "core.hooksPath -> .githooks"
Write-Host "pre-push now runs: pnpm verify"
