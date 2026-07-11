# Shared helper: copy the extension's RUNTIME files (and nothing else) to a destination.
#
# Single source of truth for "what the extension ships". Dot-source this file, then call
# Copy-ExtensionRuntimeAssets. Used by both prepare-browser-assets.ps1 (bundle) and
# sync-extension.ps1 (dev install) so the two never drift apart.
#
# Runtime files = compiled dist/, manifest.json, and icon PNGs. Everything else in the
# extension/ directory (node_modules, src, esbuild.mjs, tsconfig.json, package.json,
# pnpm-lock.yaml, pnpm-workspace.yaml) is dev-only and must NOT be bundled.

function Copy-ExtensionRuntimeAssets {
    param(
        [Parameter(Mandatory)] [string] $Source,
        [Parameter(Mandatory)] [string] $Destination
    )

    if (Test-Path $Destination) {
        Remove-Item -LiteralPath $Destination -Recurse -Force
    }
    New-Item -ItemType Directory -Force -Path $Destination | Out-Null

    Copy-Item -LiteralPath (Join-Path $Source "dist") -Destination $Destination -Recurse
    Copy-Item -LiteralPath (Join-Path $Source "manifest.json") -Destination $Destination
    Copy-Item -Path (Join-Path $Source "*.png") -Destination $Destination
}
