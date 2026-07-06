//! TikTok 平台视频检测脚本（MAIN world 注入）。
//!
//! 策略：
//! 1. 劫持 fetch 捕获所有 JSON 响应
//! 2. 扫描页面全局变量和 script 标签
//! 3. 监听 video 元素 src 变化

import { dispatchRepeated, scheduleAttempts } from './shared.js'

// ===== Types =====

interface TikTokFormat {
  url: string
  qualityLabel: string
  width: number
  height: number
  bitrate: number
  contentLength: number
  format: string
  mimeType: string
}

// ===== 工具函数 =====

function normalizeUrl(url?: string): string {
  if (!url || typeof url !== 'string') return ''
  const decoded = url
    .replace(/\\u002F/g, '/')
    .replace(/\\u0026/g, '&')
    .replace(/\\\//g, '/')
    .replace(/&amp;/g, '&')
  if (decoded.startsWith('//')) return `https:${decoded}`
  return /^https?:\/\//i.test(decoded) ? decoded : ''
}

function isVideoUrl(url: string): boolean {
  if (!url) return false
  const lower = url.toLowerCase()
  if (/\.(jpe?g|png|webp|gif|avif|svg|css|js|json|html?|txt|xml|ico|woff2?|ttf|otf)(\?|$)/i.test(lower)) return false
  if (/\.(mp4|m4v|m3u8|mpd|webm|m4a)(\?|$)/i.test(lower)) return true
  // TikTok CDN domains (无扩展名的视频 URL)
  if (/v\d+-webapp.*\.tiktok\.com\/video\//i.test(lower)) return true
  if (/tiktokcdn|byteoversea|snssdk|douyinpic/i.test(lower)) return true
  if (lower.includes('tiktok.com/video')) return true
  return false
}

function pushUnique(formats: TikTokFormat[], format: TikTokFormat) {
  if (!format.url || formats.some(f => f.url === format.url)) return
  formats.push(format)
}

function safeNumber(value: unknown): number {
  const parsed = Number(value || 0)
  return Number.isFinite(parsed) ? parsed : 0
}

// ===== 标题提取 =====

function extractTitle(): string {
  // 优先从视频描述元素获取（最准确）
  for (const sel of [
    '[data-e2e="video-desc"]',
    '[data-e2e="browse-video-desc"]',
    '[class*="video-meta"] [class*="desc"]',
  ]) {
    for (const el of [...document.querySelectorAll<HTMLElement>(sel)].slice(0, 5)) {
      const text = (el.innerText || el.textContent || '').trim()
      if (text && text.length > 2 && text.length < 300) return text
    }
  }

  // og:title 可能只是 "XXX on TikTok"（频道名），需要过滤
  const og = document.querySelector<HTMLMetaElement>('meta[property="og:title"], meta[name="title"]')?.content
  if (og && og.length > 2 && !/\bon\b\s+tiktok$/i.test(og.trim())) return og.trim()

  const docTitle = document.title
  const m = docTitle.match(/^(.+?)(?:\s*[-_|]\s*TikTok|\s*\|\s*TikTok)/i)
  if (m && m[1].length > 2 && !/on\s+TikTok/i.test(m[1])) return m[1].trim()

  const videoMatch = /\/@[^/]+\/video\/(\d+)/.exec(location.href)
  if (videoMatch) return `tiktok_${videoMatch[1]}`
  return ''
}

// ===== 从对象中提取视频格式 =====

function extractFormatsFromObj(obj: any, depth = 0, seen = new WeakSet()): TikTokFormat[] {
  if (!obj || typeof obj !== 'object' || depth > 10) return []
  if (seen.has(obj as object)) return []
  seen.add(obj as object)

  const formats: TikTokFormat[] = []

  // 检查 bitrateInfo 数组（TikTok 多清晰度）
  if (Array.isArray(obj.bitrateInfo)) {
    for (const info of obj.bitrateInfo) {
      if (!info || typeof info !== 'object') continue
      const playAddr = info.PlayAddr || info.play_addr
      if (!playAddr) continue
      const urlList = playAddr.UrlList || playAddr.url_list || []
      const url = normalizeUrl(urlList[0] || playAddr.src || '')
      if (!url || !isVideoUrl(url)) continue

      const codec = (info.CodecType || info.codec_type || '').toLowerCase()
      const height = safeNumber(playAddr.Height || playAddr.height || info.Height)
      const width = safeNumber(playAddr.Width || playAddr.width || info.Width)
      const bitrate = safeNumber(info.Bitrate || info.bitrate)
      const dataSize = safeNumber(playAddr.DataSize || playAddr.data_size)

      let label = ''
      if (codec.includes('h265') || codec.includes('hvc1') || codec.includes('bytevc')) {
        label = 'H265'
      } else if (codec.includes('h264') || codec.includes('avc')) {
        label = 'H264'
      } else {
        label = codec.toUpperCase() || '默认'
      }
      if (height > 0) label += ` ${height}p`

      pushUnique(formats, {
        url,
        qualityLabel: label,
        width,
        height,
        bitrate,
        contentLength: dataSize,
        format: 'mp4',
        mimeType: 'video/mp4',
      })
    }
  }

  // 检查 PlayAddrStruct / play_addr（单流）
  if (formats.length === 0 && (obj.PlayAddrStruct || obj.play_addr)) {
    const addr = obj.PlayAddrStruct || obj.play_addr
    const urlList = addr.UrlList || addr.url_list || []
    const url = normalizeUrl(urlList[0] || addr.src || '')
    if (url && isVideoUrl(url)) {
      pushUnique(formats, {
        url,
        qualityLabel: obj.definition || obj.ratio || obj.quality_label || '默认',
        width: safeNumber(addr.Width || addr.width || obj.width),
        height: safeNumber(addr.Height || addr.height || obj.height),
        bitrate: safeNumber(obj.bitrate),
        contentLength: safeNumber(addr.DataSize || addr.data_size || obj.size),
        format: 'mp4',
        mimeType: 'video/mp4',
      })
    }
  }

  // 递归搜索子对象
  for (const key of Object.keys(obj).slice(0, 60)) {
    if (/author|user|comment|like|share|music|sticker|effect|cover|avatar|stat/i.test(key)) continue
    const child = obj[key]
    if (!child || typeof child !== 'object') continue
    if (Array.isArray(child)) {
      for (const item of child.slice(0, 40)) {
        formats.push(...extractFormatsFromObj(item, depth + 1, seen))
      }
    } else {
      formats.push(...extractFormatsFromObj(child, depth + 1, seen))
    }
  }

  return formats
}

// ===== fetch 劫持 + 批量数据缓存 =====

// 缓存 explore/item_list 等批量 API 响应中的视频数据，按视频 ID 索引
const videoCache = new Map<string, { title: string; formats: TikTokFormat[] }>()

function cacheItemList(data: any) {
  const list = data?.itemList
  if (!Array.isArray(list)) return
  for (const item of list) {
    if (!item?.id || !item?.video) continue
    const formats = extractFormatsFromObj(item.video)
    if (formats.length > 0) {
      videoCache.set(item.id, {
        title: item.desc || '',
        formats,
      })
    }
  }
}

function dispatchForCurrentVideo() {
  const match = /\/@[^/]+\/video\/(\d+)/.exec(location.href)
  if (!match) return
  const videoId = match[1]
  const cached = videoCache.get(videoId)
  if (cached) {
    const title = cached.title || extractTitle()
    dispatchRepeated({ platform: 'tiktok', title, formats: cached.formats })
  }
}

function processResponseData(data: unknown, source: string) {
  if (!data || typeof data !== 'object') return
  try {
    const obj = data as Record<string, unknown>
    // 批量响应：缓存所有视频，然后尝试匹配当前页面
    if (Array.isArray(obj.itemList)) {
      cacheItemList(obj)
      dispatchForCurrentVideo()
      return
    }
    // 单视频响应：直接提取
    const formats = extractFormatsFromObj(data)
    if (formats.length > 0) {
      dispatchRepeated({ platform: 'tiktok', title: extractTitle(), formats })
    }
  } catch { /* ignore */ }
}

function setupFetchInterceptor() {
  const origFetch = window.fetch
  window.fetch = async function (...args: Parameters<typeof fetch>) {
    const resp = await origFetch.apply(this, args)
    try {
      const clone = resp.clone()
      const text = await clone.text()
      if (text.length > 100 && text.length < 10 * 1024 * 1024) {
        try { processResponseData(JSON.parse(text), 'fetch') } catch { /* not JSON */ }
      }
    } catch { /* ignore */ }
    return resp
  }

  const OrigXHR = window.XMLHttpRequest
  function InterceptedXHR(this: XMLHttpRequest) {
    const real = new OrigXHR()
    const self = this as any
    for (const k of Object.getOwnPropertyNames(OrigXHR.prototype)) {
      if (k === 'constructor') continue
      const desc = Object.getOwnPropertyDescriptor(OrigXHR.prototype, k)!
      if (typeof desc.value === 'function') {
        (self as any)[k] = desc.value.bind(real)
      } else {
        Object.defineProperty(self, k, {
          get: desc.get ? () => desc.get!.call(real) : undefined,
          set: desc.set ? (v: any) => desc.set!.call(real, v) : undefined,
          configurable: true,
        })
      }
    }
    real.addEventListener('readystatechange', () => {
      if (real.readyState !== 4) return
      try {
        const text = real.responseText
        if (text && text.length > 100 && text.length < 10 * 1024 * 1024) {
          processResponseData(JSON.parse(text), 'xhr')
        }
      } catch { /* ignore */ }
    })
    return real
  }
  InterceptedXHR.prototype = OrigXHR.prototype
  ;(window as any).XMLHttpRequest = InterceptedXHR
}

// ===== 全局变量和 DOM 扫描 =====

function scanPageData(): TikTokFormat[] {
  for (const key of ['__NEXT_DATA__', '__INITIAL_STATE__', '__APOLLO_STATE__', '__NUXT__', '__data', 'SIGI_STATE', '_ROUTER_DATA', '__UNIVERSAL_DATA_FOR_REHYDRATION__']) {
    try {
      const state = (window as any)[key]
      if (!state || typeof state !== 'object') continue
      const formats = extractFormatsFromObj(state)
      if (formats.length > 0) return formats
    } catch { /* ignore */ }
  }

  for (const el of document.querySelectorAll('script')) {
    const text = el.textContent || ''
    if (text.length < 100 || text.length > 10 * 1024 * 1024) continue
    if (!/bitrateInfo|PlayAddr|play_addr|itemList|videoUrl|playAddr/i.test(text)) continue
    try {
      const data = JSON.parse(text)
      const formats = extractFormatsFromObj(data)
      if (formats.length > 0) return formats
    } catch {
      try {
        const match = text.match(/\{[^{}]*"bitrateInfo"[^{}]*\}/) || text.match(/\{[^{}]*"PlayAddr"[^{}]*\}/) || text.match(/\{[^{}]*"play_addr"[^{}]*\}/)
        if (match) {
          const formats = extractFormatsFromObj(JSON.parse(match[0]))
          if (formats.length > 0) return formats
        }
      } catch { /* ignore */ }
    }
  }

  // Regex fallback: 直接从 script 标签中提取视频 URL
  for (const el of document.querySelectorAll('script')) {
    const text = el.textContent || ''
    const urlMatch = text.match(/https?:\/\/[^"'\s]*(?:tiktokcdn|byteoversea|snssdk|douyinpic)[^"'\s]*\.(?:mp4|m3u8)/i)
    if (urlMatch) {
      const url = normalizeUrl(urlMatch[0])
      if (url && isVideoUrl(url)) {
        return [{ url, qualityLabel: '默认', width: 0, height: 0, bitrate: 0, contentLength: 0, format: 'mp4', mimeType: 'video/mp4' }]
      }
    }
  }

  return []
}

// ===== Video 元素监听（兜底） =====

function watchVideos() {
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

function watchOne(video: HTMLVideoElement) {
  const check = () => {
    const src = video.currentSrc || video.src
    if (!src || src.startsWith('blob:') || !isVideoUrl(src)) return
    dispatchRepeated({
      platform: 'tiktok',
      title: extractTitle(),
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

// ===== 启动 =====

setupFetchInterceptor()

function tryInit() {
  const formats = scanPageData()
  if (formats.length > 0) {
    dispatchRepeated({ platform: 'tiktok', title: extractTitle(), formats })
  }
}

scheduleAttempts(tryInit, { onDomReady: true, delays: [500, 1500, 3000, 5000] })
watchVideos()

// SPA 导航监听：URL 变化时从缓存匹配当前视频
let lastUrl = location.href
function onUrlChange() {
  if (location.href !== lastUrl) {
    lastUrl = location.href
    dispatchForCurrentVideo()
  }
}
const _origPushState = history.pushState
const _origReplaceState = history.replaceState
history.pushState = function (...args) { _origPushState.apply(this, args); onUrlChange() }
history.replaceState = function (...args) { _origReplaceState.apply(this, args); onUrlChange() }
window.addEventListener('popstate', onUrlChange)
