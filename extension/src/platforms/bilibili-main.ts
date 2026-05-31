interface BiliDashStream {
  baseUrl?: string
  base_url?: string
  backupUrl?: string[]
  backup_url?: string[]
  width?: number
  height?: number
  id?: number
  bandwidth?: number
  codecs?: string
  mimeType?: string
  codecid?: number
  size?: number
  frameRate?: number | string
  frame_rate?: number | string
}

interface BiliFormat {
  url: string
  qualityLabel: string
  width: number
  height: number
  bandwidth: number
  contentLength: number
  codecs: string
  format: string
  mimeType: string
  fps: number
  audioUrl?: string
}

const BILIBILI_API_PATTERNS = [
  /\/x\/player\/(?:wbi\/)?playurl/i,
  /\/pgc\/player\/web\/(?:v2\/)?playurl/i,
  /\/x\/player\/playurl/i,
]

function extractBilibiliJsonAfterMarker(text: string, marker: string) {
  const markerIndex = text.indexOf(marker)
  if (markerIndex < 0) return null
  const equalIndex = text.indexOf('=', markerIndex + marker.length)
  if (equalIndex < 0) return null
  const start = text.indexOf('{', equalIndex)
  if (start < 0) return null

  let depth = 0
  let inString = false
  let escaped = false
  for (let index = start; index < text.length; index += 1) {
    const char = text[index]
    if (escaped) {
      escaped = false
      continue
    }
    if (char === '\\') {
      escaped = true
      continue
    }
    if (char === '"') {
      inString = !inString
      continue
    }
    if (inString) continue
    if (char === '{') depth += 1
    if (char === '}') {
      depth -= 1
      if (depth === 0) return text.slice(start, index + 1)
    }
  }
  return null
}

function readBilibiliPlayInfo(): any {
  const direct = (window as any).__playinfo__
  if (direct) return direct

  for (const script of document.querySelectorAll('script')) {
    const text = script.textContent || ''
    if (!text.includes('__playinfo__')) continue
    const jsonText = extractBilibiliJsonAfterMarker(text, '__playinfo__')
    if (!jsonText) continue
    try {
      return JSON.parse(jsonText)
    } catch {
      // keep scanning
    }
  }

  return null
}

function readBilibiliInitialState(): any {
  const direct = (window as any).__INITIAL_STATE__
  if (direct) return direct

  for (const script of document.querySelectorAll('script')) {
    const text = script.textContent || ''
    if (!text.includes('__INITIAL_STATE__')) continue
    const jsonText = extractBilibiliJsonAfterMarker(text, '__INITIAL_STATE__')
    if (!jsonText) continue
    try {
      return JSON.parse(jsonText)
    } catch {
      // keep scanning
    }
  }

  return null
}

function biliNumber(value: unknown) {
  const parsed = Number(value || 0)
  return Number.isFinite(parsed) ? parsed : 0
}

function biliTrustedSize(value: unknown) {
  const parsed = biliNumber(value)
  return parsed >= 100_000 && parsed <= 200 * 1024 * 1024 * 1024 ? parsed : 0
}

function heightFromBiliQn(qn?: number) {
  const known: Record<number, number> = {
    127: 4320,
    120: 2160,
    116: 1080,
    112: 1080,
    80: 1080,
    74: 720,
    64: 720,
    32: 480,
    16: 360,
  }
  return qn ? known[qn] || 0 : 0
}

function qualityLabel(stream: BiliDashStream) {
  const height = biliNumber(stream.height) || heightFromBiliQn(stream.id)
  return height > 0 ? `${height}p` : 'default'
}

function normalizeBilibiliUrl(value?: string) {
  if (!value || typeof value !== 'string') return ''
  if (value.startsWith('//')) return `https:${value}`
  return /^https?:\/\//i.test(value) ? value : ''
}

function streamUrl(stream: BiliDashStream) {
  const url = normalizeBilibiliUrl(stream.baseUrl || stream.base_url)
  if (url) return url
  const backup = Array.isArray(stream.backupUrl) ? stream.backupUrl : stream.backup_url
  return normalizeBilibiliUrl(backup?.find(Boolean))
}

function codecSuffix(stream: BiliDashStream) {
  const codecs = String(stream.codecs || '').toLowerCase()
  if (codecs.includes('av01')) return ' AV1'
  if (codecs.includes('hev') || stream.codecid === 12) return ' HEVC'
  return ''
}

function biliContainer(mimeType?: string) {
  const match = /^(?:video|audio)\/([^;\s]+)/i.exec(mimeType || '')
  return (match?.[1] || 'mp4').toLowerCase()
}

function collectBilibiliFormats(playInfo: any): BiliFormat[] {
  const data = playInfo?.result || playInfo?.data || playInfo
  const dash = data?.dash
  if (!dash) return []

  const audio = (dash.audio || [])
    .map((stream: BiliDashStream) => ({
      url: streamUrl(stream),
      bandwidth: biliNumber(stream.bandwidth),
      size: biliTrustedSize(stream.size),
    }))
    .filter((stream: { url: string }) => Boolean(stream.url))
    .sort((a: { bandwidth: number }, b: { bandwidth: number }) => (b.bandwidth || 0) - (a.bandwidth || 0))[0]

  const seen = new Set<string>()
  const formats: BiliFormat[] = []
  for (const stream of dash.video || []) {
    const url = streamUrl(stream)
    if (!url) continue
    const height = biliNumber(stream.height) || heightFromBiliQn(stream.id)
    const codecs = String(stream.codecs || '')
    const videoSize = biliTrustedSize(stream.size)
    const key = `${height}:${stream.codecid || ''}:${codecs}:${url}`
    if (seen.has(key)) continue
    seen.add(key)
    formats.push({
      url,
      qualityLabel: `${qualityLabel(stream)}${codecSuffix(stream)}`,
      height,
      width: biliNumber(stream.width),
      bandwidth: biliNumber(stream.bandwidth),
      contentLength: videoSize > 0 ? videoSize + (audio?.size || 0) : 0,
      codecs,
      format: biliContainer(stream.mimeType),
      mimeType: stream.mimeType || 'video/mp4',
      fps: biliNumber(stream.frameRate || stream.frame_rate),
      audioUrl: audio?.url,
    })
  }

  // 音频流作为独立候选（供菜单显示音频下载选项）
  for (const stream of dash.audio || []) {
    const url = streamUrl(stream)
    if (!url) continue
    const audioSize = biliTrustedSize(stream.size)
    formats.push({
      url,
      qualityLabel: '音频',
      height: 0,
      width: 0,
      bandwidth: biliNumber(stream.bandwidth),
      contentLength: audioSize,
      codecs: String(stream.codecs || ''),
      format: biliContainer(stream.mimeType),
      mimeType: stream.mimeType || 'audio/mp4',
      fps: 0,
    })
  }

  return formats.sort((a, b) =>
    (b.height || 0) - (a.height || 0)
    || (b.bandwidth || 0) - (a.bandwidth || 0)
  )
}

function bilibiliTitle() {
  const state = readBilibiliInitialState()
  return state?.videoData?.title
    || state?.mediaInfo?.title
    || document.querySelector<HTMLMetaElement>('meta[name="title"]')?.content
    || document.title.replace(/\s*[-_]\s*(\u54d4\u54e9\u54d4\u54e9|bilibili).*$/i, '')
}

function dispatchBilibiliVideo() {
  if (!/bilibili\.com$/i.test(location.hostname) && !/\.bilibili\.com$/i.test(location.hostname)) return

  const playInfo = readBilibiliPlayInfo()
  const formats = collectBilibiliFormats(playInfo)
  if (formats.length === 0) return

  const detail = {
    platform: 'bilibili',
    title: bilibiliTitle(),
    formats,
  }
  window.dispatchEvent(new CustomEvent('__video_tool_platform_video', { detail }))
  window.postMessage({ source: 'video-tool-platform-video', detail }, '*')
}

function dispatchBilibiliPayload(payload: unknown) {
  let data = payload
  if (typeof payload === 'string') {
    try {
      data = JSON.parse(payload)
    } catch {
      return
    }
  }
  const formats = collectBilibiliFormats(data)
  if (formats.length === 0) return

  const detail = {
    platform: 'bilibili',
    title: bilibiliTitle(),
    formats,
  }
  window.dispatchEvent(new CustomEvent('__video_tool_platform_video', { detail }))
  window.postMessage({ source: 'video-tool-platform-video', detail }, '*')
}

const bilibiliOriginalFetch = window.fetch
window.fetch = async function (...args: Parameters<typeof fetch>) {
  const input = args[0]
  const url = input instanceof Request ? input.url : String(input)
  const response = await bilibiliOriginalFetch.apply(this, args)

  if (BILIBILI_API_PATTERNS.some(pattern => pattern.test(url))) {
    response.clone().text().then((text) => {
      if (text.length <= 5 * 1024 * 1024) dispatchBilibiliPayload(text)
    }).catch(() => {})
  }

  return response
}

const bilibiliOriginalOpen = XMLHttpRequest.prototype.open
const bilibiliOriginalSend = XMLHttpRequest.prototype.send

XMLHttpRequest.prototype.open = function (method: string, url: string | URL, ...rest: any[]) {
  ;(this as any).__videoToolBilibiliUrl = String(url)
  return (bilibiliOriginalOpen as any).apply(this, [method, url, ...rest])
}

XMLHttpRequest.prototype.send = function (...args: any[]) {
  this.addEventListener('load', function () {
    const url = (this as any).__videoToolBilibiliUrl || ''
    if (!BILIBILI_API_PATTERNS.some(pattern => pattern.test(url))) return
    const text = String((this as XMLHttpRequest).responseText || '')
    if (text.length <= 5 * 1024 * 1024) dispatchBilibiliPayload(text)
  })
  return (bilibiliOriginalSend as any).apply(this, args)
}

dispatchBilibiliVideo()
window.setTimeout(dispatchBilibiliVideo, 300)
window.setTimeout(dispatchBilibiliVideo, 1200)
window.setTimeout(dispatchBilibiliVideo, 3000)
