#!/usr/bin/env node
import { spawnSync } from 'node:child_process'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'

const root = join(dirname(fileURLToPath(import.meta.url)), '..')
const pnpm = process.platform === 'win32' ? 'pnpm.cmd' : 'pnpm'

function run(command, args, cwd = root) {
  const result = process.platform === 'win32' && command.endsWith('.cmd')
    ? spawnSync(process.env.ComSpec || 'cmd.exe', ['/d', '/s', '/c', [command, ...args].join(' ')], {
      cwd,
      stdio: 'inherit',
    })
    : spawnSync(command, args, { cwd, stdio: 'inherit' })
  if (result.error) throw result.error
  if (result.status !== 0) throw new Error(`${command} exited with ${result.status}`)
}

try {
  run(process.execPath, [join(root, 'scripts', 'prepare-tools.mjs')])
  run(pnpm, ['build'])
  run(process.execPath, [join(root, 'scripts', 'prepare-browser-assets.mjs')])
  run(process.execPath, [join(root, 'scripts', 'generate-nsis-defines.mjs')])
} catch (error) {
  console.error(`[prepare-build] ${error.message}`)
  process.exit(1)
}
