#!/usr/bin/env node
import { spawnSync } from 'node:child_process'
import { chmodSync, cpSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'

const root = join(dirname(fileURLToPath(import.meta.url)), '..')
const nmhDir = join(root, 'nmh')
const extensionDir = join(root, 'extension')
const resourcesDir = join(root, 'src-tauri', 'resources')
const resourceNmhDir = join(resourcesDir, 'nmh')
const resourceExtensionDir = join(resourcesDir, 'extension')
const hostName = process.platform === 'win32' ? 'koru-nmh.exe' : 'koru-nmh'
const pnpm = process.platform === 'win32' ? 'pnpm.cmd' : 'pnpm'

function run(command, args, cwd) {
  const result = process.platform === 'win32' && command.endsWith('.cmd')
    ? spawnSync(process.env.ComSpec || 'cmd.exe', ['/d', '/s', '/c', [command, ...args].join(' ')], {
      cwd,
      stdio: 'inherit',
    })
    : spawnSync(command, args, { cwd, stdio: 'inherit' })
  if (result.error) throw result.error
  if (result.status !== 0) throw new Error(`${command} exited with ${result.status}`)
}

function copyExtensionRuntimeAssets(destination) {
  rmSync(destination, { recursive: true, force: true })
  mkdirSync(destination, { recursive: true })
  cpSync(join(extensionDir, 'dist'), join(destination, 'dist'), { recursive: true })
  cpSync(join(extensionDir, 'manifest.json'), join(destination, 'manifest.json'))
  for (const name of ['16', '32', '48', '64', '96', '128']) {
    cpSync(
      join(extensionDir, `tarui-extension-${name}.png`),
      join(destination, `tarui-extension-${name}.png`),
    )
  }
  const manifest = JSON.parse(readFileSync(join(extensionDir, 'manifest.json'), 'utf8'))
  writeFileSync(join(destination, 'version.txt'), `${manifest.version}\r\n`, 'ascii')
}

try {
  console.log('[browser] building native messaging host')
  run('cargo', ['build', '--release'], nmhDir)
  rmSync(resourceNmhDir, { recursive: true, force: true })
  mkdirSync(resourceNmhDir, { recursive: true })
  const hostPath = join(resourceNmhDir, hostName)
  cpSync(join(nmhDir, 'target', 'release', hostName), hostPath)
  if (process.platform !== 'win32') chmodSync(hostPath, 0o755)

  console.log('[browser] building extension')
  run(pnpm, ['build'], extensionDir)
  copyExtensionRuntimeAssets(resourceExtensionDir)
  console.log(`[browser] prepared ${resourceNmhDir} and ${resourceExtensionDir}`)
} catch (error) {
  console.error(`[browser] ${error.message}`)
  process.exit(1)
}
