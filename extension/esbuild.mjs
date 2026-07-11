import * as esbuild from 'esbuild'
import { copyFileSync, readdirSync, existsSync, unlinkSync, watch as fsWatch } from 'fs'

const isWatch = process.argv.includes('--watch')

// Clean dist/ (remove stale files, keep directory)
if (existsSync('dist')) {
  for (const file of readdirSync('dist')) {
    if (file !== 'platforms') unlinkSync(`dist/${file}`)
  }
  if (existsSync('dist/platforms')) {
    for (const file of readdirSync('dist/platforms')) {
      unlinkSync(`dist/platforms/${file}`)
    }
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
    entryPoints: [
      'src/content.ts',
      'src/platforms/youtube-main.ts',
      'src/platforms/bilibili-main.ts',
      'src/platforms/douyin-main.ts',
      'src/platforms/kuaishou-main.ts',
      'src/platforms/tiktok-main.ts',
      'src/platforms/xiaohongshu-main.ts',
      'src/platforms/generic-main.ts',
    ],
    outdir: 'dist',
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
