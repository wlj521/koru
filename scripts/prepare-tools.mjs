#!/usr/bin/env node
import { createHash } from 'node:crypto'
import { spawnSync } from 'node:child_process'
import { createWriteStream, existsSync } from 'node:fs'
import { chmod, copyFile, mkdir, readFile, readdir, rm, stat } from 'node:fs/promises'
import { tmpdir } from 'node:os'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { Readable } from 'node:stream'
import { pipeline } from 'node:stream/promises'

const root = join(dirname(fileURLToPath(import.meta.url)), '..')
const toolsDir = join(root, 'ffmpeg')
const force = process.argv.includes('--force')

const platform = process.platform
const arch = process.arch === 'x64' ? 'amd64' : process.arch === 'arm64' ? 'arm64' : process.arch
const isWindows = platform === 'win32'
const ffmpegName = isWindows ? 'ffmpeg.exe' : 'ffmpeg'
const ffprobeName = isWindows ? 'ffprobe.exe' : 'ffprobe'
const ytdlpName = isWindows ? 'yt-dlp.exe' : 'yt-dlp'

const ffmpegReleaseIds = {
  'darwin-amd64': '1795212433_9.1',
  'darwin-arm64': '1795207104_9.1',
  'linux-amd64': '1795205506_9.1',
  'linux-arm64': '1795204341_9.1',
}

function log(message) {
  console.log(`[tools] ${message}`)
}

function run(command, args, options = {}) {
  const result = spawnSync(command, args, { stdio: 'inherit', ...options })
  if (result.error) throw result.error
  if (result.status !== 0) throw new Error(`${command} exited with ${result.status}`)
}

async function download(url, dest) {
  log(`download ${url}`)
  const response = await fetch(url, { redirect: 'follow' })
  if (!response.ok || !response.body) {
    throw new Error(`download failed: HTTP ${response.status} ${url}`)
  }
  await mkdir(dirname(dest), { recursive: true })
  await pipeline(Readable.fromWeb(response.body), createWriteStream(dest))
}

async function fetchText(url) {
  const response = await fetch(url, { redirect: 'follow' })
  if (!response.ok) throw new Error(`fetch failed: HTTP ${response.status} ${url}`)
  return response.text()
}

function sha256(text) {
  const match = /[a-f0-9]{64}/i.exec(text)
  if (!match) throw new Error('checksum file does not contain a SHA256 hash')
  return match[0].toLowerCase()
}

async function verifySha256(file, expected) {
  const actual = createHash('sha256').update(await readFile(file)).digest('hex')
  if (actual !== expected.toLowerCase()) {
    throw new Error(`SHA256 mismatch for ${file}: expected ${expected}, got ${actual}`)
  }
  log(`sha256 ok ${file}`)
}

async function findFile(dir, name) {
  for (const entry of await readdir(dir, { withFileTypes: true })) {
    const full = join(dir, entry.name)
    if (entry.isDirectory()) {
      const found = await findFile(full, name)
      if (found) return found
    } else if (entry.name === name) {
      return full
    }
  }
  return null
}

async function extractZip(archive, destination) {
  await mkdir(destination, { recursive: true })
  run('unzip', ['-q', '-o', archive, '-d', destination])
}

async function extract7z(archive, destination) {
  await mkdir(destination, { recursive: true })
  const defaultSevenZip = 'C:\\Program Files\\7-Zip\\7z.exe'
  const sevenZip = process.env.SEVEN_ZIP
    || (isWindows && existsSync(defaultSevenZip) ? defaultSevenZip : '7z')
  run(sevenZip, ['x', archive, `-o${destination}`, '-y'])
}

async function prepareWindows(temp) {
  const ffmpegArchive = join(temp, 'ffmpeg.7z')
  const ffmpegSha = join(temp, 'ffmpeg.7z.sha256')
  await download('https://www.gyan.dev/ffmpeg/builds/ffmpeg-release-essentials.7z', ffmpegArchive)
  await download('https://www.gyan.dev/ffmpeg/builds/ffmpeg-release-essentials.7z.sha256', ffmpegSha)
  await verifySha256(ffmpegArchive, sha256(await readFile(ffmpegSha, 'utf8')))

  const extracted = join(temp, 'ffmpeg')
  await extract7z(ffmpegArchive, extracted)
  const ffmpeg = await findFile(extracted, 'ffmpeg.exe')
  const ffprobe = await findFile(extracted, 'ffprobe.exe')
  if (!ffmpeg || !ffprobe) throw new Error('ffmpeg.exe or ffprobe.exe not found in archive')
  await copyFile(ffmpeg, join(toolsDir, ffmpegName))
  await copyFile(ffprobe, join(toolsDir, ffprobeName))
}

async function prepareUnix(temp) {
  const release = ffmpegReleaseIds[`${platform}-${arch}`]
  if (!release) throw new Error(`unsupported ffmpeg target: ${platform}-${arch}`)

  const remotePlatform = platform === 'darwin' ? 'macos' : platform
  const base = `https://ffmpeg.martin-riedl.de/download/${remotePlatform}/${arch}/${release}`
  for (const tool of ['ffmpeg', 'ffprobe']) {
    const archive = join(temp, `${tool}.zip`)
    const shaFile = join(temp, `${tool}.zip.sha256`)
    await download(`${base}/${tool}.zip`, archive)
    await download(`${base}/${tool}.zip.sha256`, shaFile)
    await verifySha256(archive, sha256(await readFile(shaFile, 'utf8')))

    const extracted = join(temp, tool)
    await extractZip(archive, extracted)
    const binary = await findFile(extracted, tool)
    if (!binary) throw new Error(`${tool} not found in archive`)
    const destination = join(toolsDir, tool)
    await copyFile(binary, destination)
    await chmod(destination, 0o755)
  }
}

async function prepareYtDlp(temp) {
  const asset = isWindows
    ? 'yt-dlp.exe'
    : platform === 'darwin'
      ? 'yt-dlp_macos'
      : arch === 'arm64'
        ? 'yt-dlp_linux_aarch64'
        : 'yt-dlp_linux'
  const url = `https://github.com/yt-dlp/yt-dlp/releases/latest/download/${asset}`
  const checksums = await fetchText('https://github.com/yt-dlp/yt-dlp/releases/latest/download/SHA2-256SUMS')
  const line = checksums.split(/\r?\n/).find(value => {
    const parts = value.trim().split(/\s+/)
    return parts.length >= 2 && parts[parts.length - 1] === asset
  })
  if (!line) throw new Error(`checksum for ${asset} not found`)

  const archive = join(temp, asset)
  await download(url, archive)
  await verifySha256(archive, line.trim().split(/\s+/)[0])
  await copyFile(archive, join(toolsDir, ytdlpName))
  if (!isWindows) await chmod(join(toolsDir, ytdlpName), 0o755)
}

async function main() {
  await mkdir(toolsDir, { recursive: true })
  const expected = [ffmpegName, ffprobeName, ytdlpName].map(name => join(toolsDir, name))
  if (!force) {
    const present = await Promise.all(expected.map(async path => {
      try {
        return (await stat(path)).size > 0
      } catch {
        return false
      }
    }))
    if (present.every(Boolean)) {
      log(`tools already present in ${toolsDir}; use --force to refresh`)
      return
    }
  }

  const temp = join(tmpdir(), `koru-tools-${process.pid}-${Date.now()}`)
  await mkdir(temp, { recursive: true })
  try {
    if (isWindows) await prepareWindows(temp)
    else await prepareUnix(temp)
    await prepareYtDlp(temp)
    log(`ready: ${expected.join(', ')}`)
  } finally {
    await rm(temp, { recursive: true, force: true })
  }
}

main().catch(error => {
  console.error(`[tools] ${error.message}`)
  process.exit(1)
})
