interface XhsStreamItem {
  masterUrl?: unknown
  master_url?: unknown
  url?: unknown
  urlList?: unknown
  url_list?: unknown
  urls?: unknown
  backupUrl?: unknown
  backup_url?: unknown
  backupUrls?: unknown
  backup_urls?: unknown
  width?: unknown
  height?: unknown
  bitrate?: unknown
  avgBitrate?: unknown
  avg_bitrate?: unknown
  size?: unknown
  fileSize?: unknown
  file_size?: unknown
  qualityType?: unknown
  quality_type?: unknown
  streamType?: unknown
  stream_type?: unknown
  fps?: unknown
}

interface XhsFormat {
  url: string
  qualityLabel: string
  width: number
  height: number
  bitrate: number
  contentLength: number
  fps: number
  format: string
  mimeType: string
}

const XHS_API_PATTERNS = [
  /\/api\/sns\/web\//i,
  /\/api\/sns\/v\d+\//i,
  /\/web_api\/sns\//i,
]

const XHS_STATE_NAMES = [
  '__INITIAL_STATE__',
  '__INITIAL_DATA__',
  '__APOLLO_STATE__',
  '__NEXT_DATA__',
  '__NUXT__',
  '__SERVER_DATA__',
  '__INITIAL_SSR_STATE__',
]

function normalizeXhsUrl(value?: unknown) {
  if (typeof value !== 'string') return ''
  const decoded = value
    .replace(/\\u002F/g, '/')
    .replace(/\\u0026/g, '&')
    .replace(/\\\//g, '/')
    .replace(/&amp;/g, '&')
    .trim()
  if (decoded.startsWith('//')) return `https:${decoded}`
  return /^https?:\/\//i.test(decoded) ? decoded : ''
}

function xhsNumber(value: unknown) {
  const parsed = Number(value || 0)
  return Number.isFinite(parsed) ? parsed : 0
}

function xhsTrustedSize(value: unknown) {
  const parsed = xhsNumber(value)
  return parsed >= 100_000 && parsed <= 200 * 1024 * 1024 * 1024 ? parsed : 0
}

function pushXhsUrlValue(urls: string[], value: unknown) {
  if (Array.isArray(value)) {
    for (const item of value) pushXhsUrlValue(urls, item)
    return
  }

  if (value && typeof value === 'object') {
    const obj = value as XhsStreamItem
    for (const key of ['url', 'masterUrl', 'master_url', 'urlList', 'url_list', 'urls', 'backupUrl', 'backup_url', 'backupUrls', 'backup_urls'] as const) {
      pushXhsUrlValue(urls, obj[key])
    }
    return
  }

  const url = normalizeXhsUrl(value)
  if (url && !urls.includes(url)) urls.push(url)
}

function xhsUrlCandidates(item: XhsStreamItem) {
  const urls: string[] = []
  for (const key of ['masterUrl', 'master_url', 'url', 'urlList', 'url_list', 'urls', 'backupUrl', 'backup_url', 'backupUrls', 'backup_urls'] as const) {
    pushXhsUrlValue(urls, item[key])
  }
  return urls
}

function isLikelyXhsVideoUrl(url: string) {
  const lower = url.toLowerCase()
  if (/\.(css|js|json|png|jpe?g|gif|webp|avif|svg|woff2?|ttf|otf)(\?|$)/i.test(lower)) return false
  if (/\.(m4a|mp3|aac|ogg)(\?|$)/i.test(lower) || lower.includes('/audio')) return false
  if (lower.includes('sns-video')) return true
  if (lower.includes('xhscdn') && lower.includes('video')) return true
  return /\.(mp4|m4v|m3u8|mpd|flv)(\?|$)/i.test(lower)
}

function xhsCodecLabel(labelHint: string) {
  const lower = labelHint.toLowerCase()
  if (lower.includes('av1')) return 'AV1'
  if (lower.includes('h265') || lower.includes('hevc')) return 'HEVC'
  if (lower.includes('h264') || lower.includes('avc')) return 'H264'
  return ''
}

function xhsQualityLabel(item: XhsStreamItem, labelHint: string) {
  const height = xhsNumber(item.height)
  const qualityType = String(item.qualityType || item.quality_type || '').trim()
  const codec = xhsCodecLabel(String(item.streamType || item.stream_type || labelHint || ''))
  const base = height > 0 ? `${height}P` : qualityType || labelHint || 'default'
  const label = /^\d+\s*P$/i.test(base) ? base.toLowerCase() : base
  return codec && !label.toLowerCase().includes(codec.toLowerCase()) ? `${label} ${codec}` : label
}

function looksLikeXhsStreamItem(value: unknown) {
  if (!value || typeof value !== 'object') return false
  const item = value as XhsStreamItem
  return xhsUrlCandidates(item).some(isLikelyXhsVideoUrl)
}

function addXhsStreamItem(formats: XhsFormat[], item: XhsStreamItem, labelHint: string) {
  const url = xhsUrlCandidates(item).find(isLikelyXhsVideoUrl)
  if (!url || formats.some(format => format.url === url)) return

  const height = xhsNumber(item.height)
  const bitrate = xhsNumber(item.bitrate) || xhsNumber(item.avgBitrate) || xhsNumber(item.avg_bitrate)
  formats.push({
    url,
    qualityLabel: xhsQualityLabel(item, labelHint),
    width: xhsNumber(item.width),
    height,
    bitrate,
    contentLength: xhsTrustedSize(item.size) || xhsTrustedSize(item.fileSize) || xhsTrustedSize(item.file_size),
    fps: xhsNumber(item.fps),
    format: url.toLowerCase().includes('.m3u8') ? 'm3u8' : 'mp4',
    mimeType: url.toLowerCase().includes('.m3u8') ? 'application/vnd.apple.mpegurl' : 'video/mp4',
  })
}

function walkXhsStream(value: unknown, labelHint: string, formats: XhsFormat[], depth = 0, seen = new WeakSet<object>()) {
  if (!value || depth > 5) return

  if (Array.isArray(value)) {
    for (const item of value) walkXhsStream(item, labelHint, formats, depth + 1, seen)
    return
  }

  if (typeof value !== 'object') return
  if (seen.has(value as object)) return
  seen.add(value as object)

  if (looksLikeXhsStreamItem(value)) {
    addXhsStreamItem(formats, value as XhsStreamItem, labelHint)
  }

  const obj = value as Record<string, unknown>
  for (const key of Object.keys(obj)) {
    const child = obj[key]
    if (!child || typeof child !== 'object') continue
    if (depth > 1 && !/(h264|h265|h266|hevc|av1|stream|video|media|dash|format|url)/i.test(key)) continue
    walkXhsStream(child, key, formats, depth + 1, seen)
  }
}

function collectXhsFormats(stream: unknown): XhsFormat[] {
  const formats: XhsFormat[] = []
  walkXhsStream(stream, '', formats)

  return formats.sort((a, b) =>
    (b.height || 0) - (a.height || 0)
    || (b.bitrate || 0) - (a.bitrate || 0)
    || (b.contentLength || 0) - (a.contentLength || 0)
  )
}

function cleanXhsTitle(value?: unknown) {
  return String(value || '')
    .replace(/\s+/g, ' ')
    .replace(/\u0000/g, '')
    .trim()
}

function xhsTitleFallback() {
  const metaTitle = document.querySelector<HTMLMetaElement>('meta[property="og:title"], meta[name="title"]')?.content
  const description = document.querySelector<HTMLMetaElement>('meta[name="description"], meta[property="og:description"]')?.content
  return cleanXhsTitle(metaTitle) || cleanXhsTitle(description) || cleanXhsTitle(document.title)
}

function detailFromXhsNode(node: unknown) {
  if (!node || typeof node !== 'object') return null
  const obj = node as any
  const streamSources = [
    obj.video?.media?.stream,
    obj.video?.stream,
    obj.videoInfo?.media?.stream,
    obj.videoInfo?.stream,
    obj.video_info?.media?.stream,
    obj.video_info?.stream,
    obj.media?.stream,
    obj.stream,
    looksLikeXhsStreamItem(obj) ? obj : undefined,
  ].filter(Boolean)

  for (const stream of streamSources) {
    const formats = collectXhsFormats(stream)
    if (formats.length === 0) continue
    return {
      platform: 'xiaohongshu',
      title: cleanXhsTitle(obj.title)
        || cleanXhsTitle(obj.display_title)
        || cleanXhsTitle(obj.desc)
        || cleanXhsTitle(obj.note?.title)
        || cleanXhsTitle(obj.note_card?.display_title)
        || xhsTitleFallback()
        || `xiaohongshu_${Date.now()}`,
      formats,
    }
  }

  return null
}

function findXhsDetail(value: unknown, depth = 0, seen = new WeakSet<object>()): any {
  if (!value || typeof value !== 'object' || depth > 8) return null
  if (seen.has(value as object)) return null
  seen.add(value as object)

  const direct = detailFromXhsNode(value)
  if (direct) return direct

  const obj = value as any
  const priorityKeys = [
    'note',
    'note_card',
    'noteCard',
    'currentNote',
    'current_note',
    'detail',
    'item',
    'data',
    'video',
    'media',
    'stream',
  ]
  for (const key of priorityKeys) {
    const nested = obj[key]
    if (!nested) continue
    const result = findXhsDetail(nested, depth + 1, seen)
    if (result) return result
  }

  const lists = [obj.items, obj.notes, obj.note_list, obj.noteList, obj.feeds, obj.list]
  for (const list of lists) {
    if (!Array.isArray(list)) continue
    for (const item of list.slice(0, 12)) {
      const result = findXhsDetail(item, depth + 1, seen)
      if (result) return result
    }
  }

  if (depth >= 3) return null
  for (const key of Object.keys(obj).slice(0, 80)) {
    if (priorityKeys.includes(key)) continue
    const result = findXhsDetail(obj[key], depth + 1, seen)
    if (result) return result
  }

  return null
}

function parseXhsJsonText(text: string) {
  const variants = [text]
  try {
    variants.push(decodeURIComponent(text))
  } catch {
    // keep raw text only
  }

  for (const variant of variants) {
    try {
      return JSON.parse(variant)
    } catch {
      // try the next variant
    }
  }

  return null
}

function extractXhsJsonAfterMarker(text: string, marker: string) {
  const markerIndex = text.indexOf(marker)
  if (markerIndex < 0) return null
  const equalIndex = text.indexOf('=', markerIndex + marker.length)
  const searchStart = equalIndex >= 0 ? equalIndex : markerIndex + marker.length
  const objectStart = text.indexOf('{', searchStart)
  const arrayStart = text.indexOf('[', searchStart)
  const starts = [objectStart, arrayStart].filter(index => index >= 0)
  if (starts.length === 0) return null

  const start = Math.min(...starts)
  const opener = text[start]
  const closer = opener === '{' ? '}' : ']'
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
    if (char === opener) depth += 1
    if (char === closer) {
      depth -= 1
      if (depth === 0) return text.slice(start, index + 1)
    }
  }
  return null
}

function parseXhsPayload(payload: unknown) {
  if (typeof payload !== 'string') return findXhsDetail(payload)

  const parsed = parseXhsJsonText(payload)
  if (parsed) return findXhsDetail(parsed)

  for (const marker of XHS_STATE_NAMES) {
    const jsonText = extractXhsJsonAfterMarker(payload, marker)
    if (!jsonText) continue
    const state = parseXhsJsonText(jsonText)
    const detail = findXhsDetail(state)
    if (detail) return detail
  }

  return null
}

function dispatchXhsVideo(result: any) {
  if (!result) return
  window.dispatchEvent(new CustomEvent('__video_tool_platform_video', { detail: result }))
  window.postMessage({ source: 'video-tool-platform-video', detail: result }, '*')
}

function dispatchXhsRepeated(result: any) {
  dispatchXhsVideo(result)
  window.setTimeout(() => dispatchXhsVideo(result), 300)
  window.setTimeout(() => dispatchXhsVideo(result), 1200)
}

function tryReadInitialState() {
  for (const name of XHS_STATE_NAMES) {
    const result = parseXhsPayload((window as any)[name])
    if (result) {
      dispatchXhsRepeated(result)
      return
    }
  }

  const scripts = [
    ...Array.from(document.querySelectorAll<HTMLScriptElement>('script[type="application/json"], script#__INITIAL_STATE__, script#__INITIAL_DATA__, script#__NEXT_DATA__')),
    ...Array.from(document.querySelectorAll<HTMLScriptElement>('script')).filter(script => {
      const text = script.textContent || ''
      return text.includes('stream') && (text.includes('masterUrl') || text.includes('sns-video') || text.includes('xhscdn'))
    }).slice(0, 12),
  ]

  for (const script of scripts) {
    const text = script.textContent || ''
    if (!text) continue
    const result = parseXhsPayload(text)
    if (result) {
      dispatchXhsRepeated(result)
      return
    }
  }
}

const xhsOriginalFetch = window.fetch
window.fetch = async function (...args: Parameters<typeof fetch>) {
  const input = args[0]
  const url = input instanceof Request ? input.url : String(input)
  const response = await xhsOriginalFetch.apply(this, args)

  if (XHS_API_PATTERNS.some(pattern => pattern.test(url))) {
    response.clone().text().then((text) => {
      if (text.length <= 8 * 1024 * 1024) {
        dispatchXhsRepeated(parseXhsPayload(text))
      }
    }).catch(() => {})
  }

  return response
}

const xhsOriginalOpen = XMLHttpRequest.prototype.open
const xhsOriginalSend = XMLHttpRequest.prototype.send

XMLHttpRequest.prototype.open = function (method: string, url: string | URL, ...rest: any[]) {
  ;(this as any).__videoToolXhsUrl = String(url)
  return (xhsOriginalOpen as any).apply(this, [method, url, ...rest])
}

XMLHttpRequest.prototype.send = function (...args: any[]) {
  this.addEventListener('load', function () {
    const url = (this as any).__videoToolXhsUrl || ''
    if (!XHS_API_PATTERNS.some(pattern => pattern.test(url))) return
    const text = String((this as XMLHttpRequest).responseText || '')
    if (text.length <= 8 * 1024 * 1024) {
      dispatchXhsRepeated(parseXhsPayload(text))
    }
  })
  return (xhsOriginalSend as any).apply(this, args)
}

tryReadInitialState()
document.addEventListener('DOMContentLoaded', tryReadInitialState, { once: true })
window.setTimeout(tryReadInitialState, 500)
window.setTimeout(tryReadInitialState, 1800)
window.setTimeout(tryReadInitialState, 3600)
