export function extractJsonObject(
  text: string,
  marker: string,
  options?: { openers?: string[]; requireEqual?: boolean },
) {
  const openers = options?.openers ?? ['{']
  const requireEqual = options?.requireEqual ?? true
  const markerIndex = text.indexOf(marker)
  if (markerIndex < 0) return null
  const equalIndex = text.indexOf('=', markerIndex + marker.length)
  if (requireEqual && equalIndex < 0) return null
  const searchStart = equalIndex >= 0 ? equalIndex : markerIndex + marker.length
  const starts = openers.map(ch => text.indexOf(ch, searchStart)).filter(index => index >= 0)
  if (starts.length === 0) return null
  const start = Math.min(...starts)
  const opener = text[start]
  const closer = opener === '{' ? '}' : ']'

  let depth = 0
  let inString = false
  let escaped = false
  for (let index = start; index < text.length; index += 1) {
    const char = text[index]
    if (escaped) { escaped = false; continue }
    if (char === '\\') { escaped = true; continue }
    if (char === '"') { inString = !inString; continue }
    if (inString) continue
    if (char === opener) depth += 1
    if (char === closer) { depth -= 1; if (depth === 0) return text.slice(start, index + 1) }
  }
  return null
}

// Shared URL normalizer for platform scripts: decode unicode/HTML escapes and
// fix protocol-relative URLs. Byte-for-byte the logic previously duplicated in
// douyin / kuaishou / tiktok.
export function normalizeMediaUrl(url?: string): string {
  if (!url || typeof url !== 'string') return ''
  const decoded = url
    .replace(/\\u002F/g, '/')
    .replace(/\\u0026/g, '&')
    .replace(/\\\//g, '/')
    .replace(/&amp;/g, '&')
  if (decoded.startsWith('//')) return `https:${decoded}`
  return /^https?:\/\//i.test(decoded) ? decoded : ''
}

// Push an item into a list only if its url is non-empty and not already present.
export function pushUniqueByUrl<T extends { url: string }>(list: T[], item: T) {
  if (!item.url || list.some(existing => existing.url === item.url)) return
  list.push(item)
}

// Static assets that are never video, shared by platform isVideoUrl helpers.
const STATIC_ASSET_EXCLUDE = /\.(jpe?g|png|webp|gif|avif|svg|css|js|json|html?|txt|xml|ico|woff2?|ttf|otf)(\?|$)/i

// Classify a URL as probable video: reject static assets, accept the given media
// extension set, else defer to a platform-specific CDN predicate.
export function isProbablyVideoUrl(
  url: string,
  mediaExt: RegExp,
  cdnMatch: (lower: string) => boolean,
): boolean {
  if (!url) return false
  const lower = url.toLowerCase()
  if (STATIC_ASSET_EXCLUDE.test(lower)) return false
  if (mediaExt.test(lower)) return true
  return cdnMatch(lower)
}

// Observe <video> elements (existing + dynamically inserted) and dispatch a
// single-format detail when a non-blob playable src appears. Shared by kuaishou/tiktok.
export function watchVideoElements(opts: {
  platform: string
  isVideoUrl: (url: string) => boolean
  title: () => string
}) {
  const watchOne = (video: HTMLVideoElement) => {
    const check = () => {
      const src = video.currentSrc || video.src
      if (!src || src.startsWith('blob:') || !opts.isVideoUrl(src)) return
      dispatchRepeated({
        platform: opts.platform,
        title: opts.title(),
        url: src,
        formats: [{
          url: src,
          qualityLabel: '默认',
          width: 0, height: 0, bitrate: 0, contentLength: 0,
          format: 'mp4', mimeType: 'video/mp4',
        }],
      })
    }
    check()
    video.addEventListener('loadeddata', check)
    video.addEventListener('play', check)
  }
  document.querySelectorAll<HTMLVideoElement>('video').forEach(watchOne)
  const obs = new MutationObserver((muts) => {
    for (const m of muts) {
      for (const n of m.addedNodes) {
        if (n instanceof HTMLVideoElement) watchOne(n)
        if (n instanceof HTMLElement) n.querySelectorAll<HTMLVideoElement>('video').forEach(watchOne)
      }
    }
  })
  obs.observe(document.documentElement, { childList: true, subtree: true })
  window.addEventListener('beforeunload', () => obs.disconnect())
}

// `onPayload` also receives the REQUEST url: some platforms' API responses carry no
// video identity of their own (B站 playurl DASH has no bvid/aid), and the player
// prefetches the NEXT video's playurl on the same page — without the request URL that
// payload is indistinguishable from the current one and pollutes the candidate list.
export function interceptApiCalls(
  patterns: RegExp[],
  onPayload: (text: string, requestUrl: string) => void,
  options?: { maxSize?: number; urlKey?: string },
) {
  const maxSize = options?.maxSize ?? 8 * 1024 * 1024
  const urlKey = options?.urlKey || '__videoToolInterceptUrl'

  const originalFetch = window.fetch
  window.fetch = async function (...args: Parameters<typeof fetch>) {
    const input = args[0]
    const url = input instanceof Request ? input.url : String(input)
    const response = await originalFetch.apply(this, args)
    if (patterns.some(pattern => pattern.test(url))) {
      response.clone().text().then((text) => {
        if (text.length <= maxSize) onPayload(text, url)
      }).catch(() => {})
    }
    return response
  }

  const originalOpen = XMLHttpRequest.prototype.open
  const originalSend = XMLHttpRequest.prototype.send
  XMLHttpRequest.prototype.open = function (method: string, url: string | URL, ...rest: any[]) {
    ;(this as any)[urlKey] = String(url)
    return (originalOpen as any).apply(this, [method, url, ...rest])
  }
  XMLHttpRequest.prototype.send = function (...args: any[]) {
    this.addEventListener('load', function () {
      const url = (this as any)[urlKey] || ''
      if (!patterns.some(pattern => pattern.test(url))) return
      const xhr = this as XMLHttpRequest
      if (xhr.responseType && xhr.responseType !== 'text') return
      const text = String(xhr.responseText || '')
      if (text.length <= maxSize) onPayload(text, url)
    })
    return (originalSend as any).apply(this, args)
  }
}

export function dispatchDetail(detail: any) {
  if (!detail) return
  window.dispatchEvent(new CustomEvent('__koru_platform_video', { detail }))
  window.postMessage({ source: 'koru-platform-video', detail }, '*')
}

export function dispatchRepeated(detail: any, delays = [300, 1200]) {
  dispatchDetail(detail)
  for (const delay of delays) {
    window.setTimeout(() => dispatchDetail(detail), delay)
  }
}

export function safeNumber(value: unknown) {
  const parsed = Number(value || 0)
  return Number.isFinite(parsed) ? parsed : 0
}

export function trustedSize(value: unknown) {
  const parsed = safeNumber(value)
  return parsed >= 100_000 && parsed <= 200 * 1024 * 1024 * 1024 ? parsed : 0
}

export function scheduleAttempts(
  callback: () => void,
  options?: { delays?: number[]; onDomReady?: boolean },
) {
  callback()
  if (options?.onDomReady) {
    document.addEventListener('DOMContentLoaded', callback, { once: true })
  }
  for (const delay of options?.delays || []) {
    window.setTimeout(callback, delay)
  }
}
