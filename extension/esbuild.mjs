import * as esbuild from 'esbuild'
import { copyFileSync, readdirSync, existsSync, rmSync, watch as fsWatch } from 'fs'

const isWatch = process.argv.includes('--watch')

// Clean dist/ (remove stale files and directories, keep dist/ itself)
if (existsSync('dist')) {
  for (const file of readdirSync('dist')) {
    rmSync(`dist/${file}`, { recursive: true, force: true })
  }
}

const commonOptions = {
  bundle: true,
  minify: !isWatch,
  // Dev-only inline maps for debugging; production ships NO source maps so the
  // packaged extension does not expose original TS source / names / comments.
  sourcemap: isWatch ? 'inline' : false,
  target: 'es2020',
}

const buildConfigs = [
  {
    ...commonOptions,
    entryPoints: ['src/service.ts'],
    outfile: 'dist/service.js',
    format: 'esm',
  },
  {
    ...commonOptions,
    entryPoints: ['src/content.ts'],
    outfile: 'dist/content.js',
    format: 'iife',
  },
  {
    // All platform scripts bundled into one file via the aggregator entry, so
    // dist/ exposes no platform-named files.
    ...commonOptions,
    entryPoints: ['src/platforms-all.ts'],
    outfile: 'dist/platforms.js',
    format: 'iife',
  },
  {
    ...commonOptions,
    entryPoints: ['src/platforms/generic-main.ts'],
    outfile: 'dist/generic.js',
    format: 'iife',
  },
]

function copyStaticAssets() {
  copyFileSync('manifest.json', 'dist/manifest.json')
  for (const file of readdirSync('.')) {
    if (file.startsWith('tarui-extension-') && file.endsWith('.png')) {
      copyFileSync(file, `dist/${file}`)
    }
  }
}

if (isWatch) {
  for (const config of buildConfigs) {
    const ctx = await esbuild.context(config)
    await ctx.watch()
  }
  copyStaticAssets()
  // esbuild.watch() only rebuilds the JS import graph; re-copy static assets
  // (manifest.json + icons) when they change so dist/ stays in sync during watch.
  fsWatch('manifest.json', { persistent: true }, () => copyStaticAssets())
  console.log('[watch] Extension build started. Watching for changes...')
} else {
  for (const config of buildConfigs) {
    await esbuild.build(config)
  }
  copyStaticAssets()
  console.log('Extension build complete.')
}
