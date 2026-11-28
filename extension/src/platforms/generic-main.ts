// 通用视频内容嗅探（MAIN-world 注入）。
//
// 功能：
//   1. 劫持 fetch / XMLHttpRequest，检测 m3u8 (HLS) 和 mpd (DASH) 播放列表；
//   2. 通过 URL 模式 + Content-Type 检测直链 MP4/WebM 视频；
//   3. 拦截 URL.createObjectURL 检测 MediaSource 使用，触发页面脚本重扫描；
//   4. DOM 扫描 <video>/<source> 标签和 <script> 中的媒体 URL。
//
// 只在「非 6 大平台」的页面注入（见 manifest 的 exclude_matches），
// 避免与 bilibili/douyin/xiaohongshu/youtube/kuaishou/tiktok 专属脚本重复劫持。

import { dispatchRepeated } from './shared.js'
import {
  detectDashDrm, detectM3u8Drm,
  type PlaybackLimitation,
} from '../shared-candidate-utils.js'

// 已上报过的 URL，避免短时间内重复 dispatch。
const seen = new Set<string>()
const MAX_SEEN = 80
let reportedLimitation: PlaybackLimitation | null = null
let lastPageHref = ''

function remember(url: string) {
  seen.add(url)
  if (seen.size > MAX_SEEN) {
    const first = seen.values().next().value
    if (first) seen.delete(first)
  }
}

function reportLimitation(limitation: PlaybackLimitation) {
  const href = window.location.href.split('#')[0]
  if (href !== lastPageHref) {
    lastPageHref = href
    reportedLimitation = null
  }
  // DRM 比 MSE 更具体；已经确认 DRM 后不要再被 MSE 覆盖。
  if (reportedLimitation === limitation || reportedLimitation === 'drm') return
  reportedLimitation = limitation
  window.dispatchEvent(new CustomEvent('__koru_platform_limitation', {
    detail: { limitation, href: window.location.href },
  }))
}

// ===== URL 预过滤 =====

function looksLikeNonMedia(url: string): boolean {
  return /\.(css|js|json|html?|txt|xml|png|jpe?g|gif|webp|avif|svg|ico|woff2?|ttf|otf|map)(\?|$)/i.test(url)
}

function looksLikePlaylistUrl(url: string): boolean {
  const lower = url.toLowerCase()
  return lower.includes('m3u8')
    || lower.includes('/playlist')
    || lower.includes('/hls/')
    || lower.includes('/stream/')
    || lower.includes('index')
}

function looksLikeVideoUrl(url: string): boolean {
  const lower = url.toLowerCase()
  return /\.(mp4|webm|m4v)(\?|$)/i.test(lower)
    || lower.includes('.mpd')
}

// Content-Type 可能承载 m3u8/mpd 清单时才值得读 body。明确的 JSON/HTML/图片/
// 视频二进制等一律跳过，避免为了嗅探而缓冲 API 响应正文。
function contentTypeMaybeManifest(contentType: string): boolean {
  // 未知类型不再放行：很多接口/流式响应没有 Content-Type，逐个 clone 正文
  // 既增加内存也会干扰页面自己的流式读取。只嗅探明确可能是清单的类型。
  if (!contentType) return false
  const ct = contentType.toLowerCase()
  return ct.includes('mpegurl')
    || ct.includes('dash+xml')
    || ct.includes('octet-stream')
    || ct.includes('/xml')
    || ct.startsWith('text/plain')
}

// ===== Body 内容检测 =====

function isM3u8Body(text: string): boolean {
  const head = text.slice(0, 512).trimStart()
  if (head.startsWith('#EXTM3U')) return true
  if (head.length < 512 && /#EXT-X-/.test(text.slice(0, 4096))) return true
  return false
}

function isDashBody(text: string): boolean {
  const head = text.slice(0, 4096).trimStart()
  if (head.startsWith('<MPD')) return true
  if (head.startsWith('<?xml') && head.includes('<MPD')) return true
  return false
}

function pageTitle(): string {
  const og = document.querySelector<HTMLMetaElement>('meta[property="og:title"]')?.content
  return (og || document.title || '').trim()
}

// ===== Dispatch 函数 =====

// 央视网（CNTV）的 m3u8 标签不可信：保护流 h5e/enc/enc2 标称 720p，明文通道
// 实际可能只有 360p；4K 专区的明文 master 只标 720p，实际却有 1080p。后端会
// 按档位实测并自动选最高明文流，所以这些流统一标「自动」，不展示假分辨率。
const CNTV_AUTO_QUALITY_STREAM = /\/asp\/(?:h5e|enc|enc2)\/hls\/|\/asp\/hls\/main\//i

function isCntvAutoQualityStream(url: string) {
  return CNTV_AUTO_QUALITY_STREAM.test(url)
}

function dispatchM3u8(url: string, qualityLabel?: string, body?: string) {
  if (body && detectM3u8Drm(body)) reportLimitation('drm')
  if (seen.has(url)) return
  remember(url)
  dispatchRepeated({
    platform: 'generic',
    title: pageTitle(),
    url,
    formats: [{
      url,
      mimeType: 'application/vnd.apple.mpegurl',
      format: 'm3u8',
      // 央视网流由后端反查 + 档位探测决定实际清晰度，用户无需选择。
      qualityLabel: isCntvAutoQualityStream(url) ? '自动' : (qualityLabel || 'm3u8'),
    }],
  })
}

function dispatchDash(url: string, qualityLabel?: string, body?: string) {
  if (body && detectDashDrm(body)) reportLimitation('drm')
  if (seen.has(url)) return
  remember(url)
  dispatchRepeated({
    platform: 'generic',
    title: pageTitle(),
    url,
    formats: [{
      url,
      mimeType: 'application/dash+xml',
      format: 'mpd',
      qualityLabel: qualityLabel || '自动',
    }],
  })
}

function dispatchVideoUrl(url: string, mimeType: string) {
  if (seen.has(url)) return
  remember(url)
  const format = mimeType.includes('webm') ? 'webm' : 'mp4'
  dispatchRepeated({
    platform: 'generic',
    title: pageTitle(),
    url,
    formats: [{
      url,
      mimeType,
      format,
      qualityLabel: format.toUpperCase(),
    }],
  })
}

function bestResolutionFromMaster(text: string): string | undefined {
  const matches = text.match(/RESOLUTION=\s*(\d+)x(\d+)/gi)
  if (!matches || matches.length === 0) return undefined
  const heights = matches
    .map(m => {
      const mm = /RESOLUTION=\s*\d+x(\d+)/i.exec(m)
      return mm ? Number(mm[1]) : 0
    })
    .filter(h => h > 0)
    .sort((a, b) => b - a)
  return heights[0] ? `${heights[0]}p` : undefined
}

function bestResolutionFromDash(text: string): string | undefined {
  const heights = [...text.matchAll(/\bheight="(\d+)"/gi)]
    .map(match => Number(match[1]))
    .filter(h => h > 0)
    .sort((a, b) => b - a)
  return heights[0] ? `${heights[0]}p` : undefined
}

// ===== fetch 劫持 =====

const originalFetch = window.fetch
window.fetch = async function (...args: Parameters<typeof fetch>) {
  const input = args[0]
  const url = input instanceof Request ? input.url : String(input)
  const response = await originalFetch.apply(this, args)

  const method = (input instanceof Request ? input.method : (args[1]?.method)) || 'GET'
  if (String(method).toUpperCase() !== 'GET' || looksLikeNonMedia(url)) {
    return response
  }

  try {
    // URL 模式 + Content-Type 快速检测直链视频（无需读 body）
    if (looksLikeVideoUrl(url)) {
      const contentType = response.headers.get('content-type') || ''
      if (contentType.includes('video/mp4') || contentType.includes('video/webm')) {
        dispatchVideoUrl(url, contentType)
        return response
      }
      if (contentType.includes('dash+xml')) {
        void response.clone().text()
          .then(text => dispatchDash(url, bestResolutionFromDash(text), text))
          .catch(() => dispatchDash(url))
        return response
      }
    }

    // Body 内容检测（m3u8 / mpd）——仅对疑似清单的响应读取 body，
    // 避免克隆并缓冲 API JSON 等大响应正文。
    const contentType = response.headers.get('content-type') || ''
    const contentLength = Number(response.headers.get('content-length') || 0)
    // 超过 2MB 的响应不可能是 m3u8/mpd 清单，别为了嗅探去克隆大 body。
    if (contentLength > 2 * 1024 * 1024) return response
    if (looksLikePlaylistUrl(url) || contentTypeMaybeManifest(contentType)) {
      const clone = response.clone()
      clone.text().then((text) => {
        if (text.length > 2 * 1024 * 1024) return
        if (isM3u8Body(text)) {
          dispatchM3u8(url, bestResolutionFromMaster(text), text)
        } else if (isDashBody(text)) {
          dispatchDash(url, bestResolutionFromDash(text), text)
        }
      }).catch(() => {})
    }
  } catch {
    // ignore
  }
  return response
}

// ===== XMLHttpRequest 劫持 =====

const originalOpen = XMLHttpRequest.prototype.open
const originalSend = XMLHttpRequest.prototype.send
const urlKey = '__koruGenericXhrUrl'

XMLHttpRequest.prototype.open = function (method: string, url: string | URL, ...rest: any[]) {
  ;(this as any)[urlKey] = { method: String(method).toUpperCase(), url: String(url) }
  return (originalOpen as any).apply(this, [method, url, ...rest])
}

XMLHttpRequest.prototype.send = function (...args: any[]) {
  this.addEventListener('load', () => {
    const meta = (this as any)[urlKey] as { method: string; url: string } | undefined
    if (!meta || meta.method !== 'GET') return
    if (looksLikeNonMedia(meta.url)) return
    const xhr = this as XMLHttpRequest

    // URL 模式 + Content-Type 快速检测
    if (looksLikeVideoUrl(meta.url)) {
      const contentType = (xhr.getResponseHeader('content-type') || '').toLowerCase()
      if (contentType.includes('video/mp4') || contentType.includes('video/webm')) {
        dispatchVideoUrl(meta.url, contentType)
        return
      }
      if (contentType.includes('dash+xml')) {
        const text = (!xhr.responseType || xhr.responseType === 'text')
          ? String(xhr.responseText || '')
          : ''
        dispatchDash(meta.url, text ? bestResolutionFromDash(text) : undefined, text || undefined)
        return
      }
    }

    // Body 内容检测——仅对疑似清单读取，避免处理 API JSON 等大响应
    if (xhr.responseType && xhr.responseType !== 'text') return
    const bodyContentType = xhr.getResponseHeader('content-type') || ''
    if (!looksLikePlaylistUrl(meta.url) && !contentTypeMaybeManifest(bodyContentType)) return
    const text = String(xhr.responseText || '')
    if (text && text.length <= 2 * 1024 * 1024) {
      if (isM3u8Body(text)) {
        dispatchM3u8(meta.url, bestResolutionFromMaster(text), text)
      } else if (isDashBody(text)) {
        dispatchDash(meta.url, bestResolutionFromDash(text), text)
      }
    }
  })
  return (originalSend as any).apply(this, args)
}

// ===== URL.createObjectURL 拦截（MediaSource 检测）=====

try {
  const originalCreateObjectURL = URL.createObjectURL
  URL.createObjectURL = function (obj: any) {
    const url = originalCreateObjectURL.call(this, obj)
    try {
      if (typeof MediaSource !== 'undefined' && obj instanceof MediaSource) {
        // MediaSource 被使用，延迟重扫描页面中的 manifest URL
        reportLimitation('mse')
        window.setTimeout(scanExistingManifests, 500)
      }
    } catch { /* ignore */ }
    return url
  }
} catch { /* ignore: 某些环境不支持覆写 */ }

// ===== DOM 扫描 =====

function scanExistingManifests(deep = true) {
  // 1. <video>/<source> 标签上的直链 URL
  document.querySelectorAll<HTMLSourceElement>('video source').forEach(source => {
    if (!source.src) return
    if (source.src.startsWith('blob:')) return
    if (/\.m3u8(\?|$)/i.test(source.src)) {
      dispatchM3u8(source.src)
    } else if (/\.mpd(\?|$)/i.test(source.src)) {
      dispatchDash(source.src)
    } else if (/\.(mp4|webm|m4v)(\?|$)/i.test(source.src)) {
      dispatchVideoUrl(source.src, 'video/mp4')
    }
  })

  let foundFromDom = false
  document.querySelectorAll<HTMLVideoElement>('video[src]').forEach(video => {
    if (!video.src || video.src.startsWith('blob:')) return
    if (/\.m3u8(\?|$)/i.test(video.src)) {
      dispatchM3u8(video.src)
      foundFromDom = true
    } else if (/\.mpd(\?|$)/i.test(video.src)) {
      dispatchDash(video.src)
      foundFromDom = true
    } else if (/\.(mp4|webm|m4v)(\?|$)/i.test(video.src)) {
      dispatchVideoUrl(video.src, 'video/mp4')
      foundFromDom = true
    }
  })

  // 2. 脚本兜底：整页 innerHTML 正则扫描。开销大，仅在 deep 时执行，
  //    且仅当 DOM 标签没命中。挂到 mutation 上的调用用 deep=false 走廉价路径。
  if (foundFromDom || !deep) return
  const html = document.documentElement.innerHTML || ''
  const seenHere = new Set<string>()
  const patterns = [
    /https?:\/\/[^\s"'<>]*\.m3u8[^\s"'<>]*/gi,
    /https?:\/\/[^\s"'<>]*\/m3u8\/[^\s"'<>]*/gi,
    /https?:\/\/[^\s"'<>]*\.mpd[^\s"'<>]*/gi,
    /https?:\/\/[^\s"'<>]*\.(mp4|webm|m4v)[^\s"'<>]*/gi,
  ]
  for (const pattern of patterns) {
    const matches = html.match(pattern) || []
    for (const url of matches) {
      if (seenHere.has(url)) continue
      seenHere.add(url)
      if (/\.m3u8/i.test(url)) {
        dispatchM3u8(url)
      } else if (/\.mpd/i.test(url)) {
        dispatchDash(url)
      } else if (/\.(mp4|webm|m4v)/i.test(url)) {
        dispatchVideoUrl(url, 'video/mp4')
      }
      // 最多收 5 个不同 URL
      if (seenHere.size >= 5) return
    }
  }
}

// document_start 注入时 DOM 还没就绪，延后扫描。
if (document.readyState === 'loading') {
  document.addEventListener('DOMContentLoaded', () => {
    scanExistingManifests()
    window.setTimeout(scanExistingManifests, 1500)
  }, { once: true })
} else {
  scanExistingManifests()
}

// 持续监听 DOM 变化，捕捉异步插入的媒体元素。
let scanTimer: number | null = null
let deepMutationScans = 0
const observer = new MutationObserver(() => {
  if (scanTimer !== null) return
  scanTimer = window.setTimeout(() => {
    scanTimer = null
    // 每批只做廉价的 <video>/<source> DOM 扫描；昂贵的整页 innerHTML 兜底
    // 仅在「尚未命中任何媒体」且预算内时执行，避免在繁忙/无媒体页面上
    // 每 800ms 反复序列化整个 DOM。
    const deep = seen.size === 0 && deepMutationScans < 12
    if (deep) deepMutationScans++
    scanExistingManifests(deep)
  }, 800)
})
if (document.documentElement) {
  observer.observe(document.documentElement, { childList: true, subtree: true })
}
window.addEventListener('beforeunload', () => observer.disconnect())
