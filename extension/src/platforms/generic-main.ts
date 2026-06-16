// 通用 m3u8 内容嗅探（MAIN-world 注入）。
//
// 动漫聚合站（233dm / 樱花 / agefans 等）的 m3u8 有几个特征让现有嗅探失效：
//   1. URL 不带 `.m3u8` 后缀（伪装成 /m3u8/xxx、play.php?id=、token 拼接）；
//   2. Content-Type 常是 application/octet-stream / text/plain / 空；
//   3. 播放器在跨域 iframe 里，用 hls.js，<video>.src 是 blob:。
//
// 本脚本劫持 fetch / XMLHttpRequest，对 GET 响应体判定 `#EXTM3U`，
// 不依赖 URL 后缀与 Content-Type。命中后通过 postMessage 通知 content script
// （见 shared.ts 的 dispatchDetail），content.ts 已有通用监听会把它转成候选。
//
// 只在「非 4 大平台」的页面注入（见 manifest 的 exclude_matches），
// 避免与 bilibili/douyin/xiaohongshu/youtube 专属脚本重复劫持。

import { dispatchRepeated } from './shared.js'

// 已上报过的 m3u8 URL，避免短时间内重复 dispatch（同一条 m3u8 会被多次请求）。
const seen = new Set<string>()
const MAX_SEEN = 60

function remember(url: string) {
  seen.add(url)
  if (seen.size > MAX_SEEN) {
    const first = seen.values().next().value
    if (first) seen.delete(first)
  }
}

// URL 预过滤：明显不是媒体（css/js/图片/字体/文档）的直接跳过，
// 避免对每个响应都 .text() 读 body。
function looksLikeNonMedia(url: string): boolean {
  return /\.(css|js|json|html?|txt|xml|png|jpe?g|gif|webp|avif|svg|ico|woff2?|ttf|otf|map)(\?|$)/i.test(url)
}

// URL 预过滤：看起来「可能」是 m3u8（路径片段），优先读 body 确认。
function looksLikePlaylistUrl(url: string): boolean {
  const lower = url.toLowerCase()
  return lower.includes('m3u8')
    || lower.includes('/playlist')
    || lower.includes('/hls/')
    || lower.includes('/stream/')
    || lower.includes('index')
}

// 判定响应体是否为 m3u8 播放列表。
// master / media playlist 都以 `#EXTM3U` 开头，最稳。
function isM3u8Body(text: string): boolean {
  const head = text.slice(0, 512).trimStart()
  if (head.startsWith('#EXTM3U')) return true
  // 兜底：前 4KB 内出现 `#EXT-X-` 标签（如 #EXT-X-TARGETDURATION）。
  if (head.length < 512 && /#EXT-X-/.test(text.slice(0, 4096))) return true
  return false
}

function pageTitle(): string {
  const og = document.querySelector<HTMLMetaElement>('meta[property="og:title"]')?.content
  return (og || document.title || '').trim()
}

function dispatchM3u8(url: string, qualityLabel?: string) {
  if (seen.has(url)) return
  remember(url)
  dispatchRepeated({
    platform: 'generic',
    title: pageTitle(),
    url, // 顶层 url，candidatesFromPlatformDetail 会兜底用它
    formats: [
      {
        url,
        mimeType: 'application/vnd.apple.mpegurl',
        format: 'm3u8',
        // 设 qualityLabel 让 menuCandidateOptions 的 player 格式过滤通过，
        // 否则会被过滤掉、回退到含噪声的 menuItems。
        qualityLabel: qualityLabel || 'm3u8',
      },
    ],
  })
}

// 尝试从 master playlist 文本里提取最高分辨率的子流标签（如 RESOLUTION=1280x720），
// 用作 qualityLabel，让候选菜单能显示清晰度而非笼统的 "m3u8"。
function bestResolutionFromMaster(text: string): string | undefined {
  const matches = text.match(/RESOLUTION=\s*(\d+)x(\d+)/gi)
  if (!matches || matches.length === 0) return undefined
  // 取分辨率最高的那条（按高度排序）。
  const heights = matches
    .map(m => {
      const mm = /RESOLUTION=\s*\d+x(\d+)/i.exec(m)
      return mm ? Number(mm[1]) : 0
    })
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

  // 只关心 GET、且 URL 不明显是静态资源的响应。
  const method = (input instanceof Request ? input.method : (args[1]?.method)) || 'GET'
  if (String(method).toUpperCase() !== 'GET' || looksLikeNonMedia(url)) {
    return response
  }

  try {
    // 克隆后读 body（原响应 body 只能消费一次，clone 不影响调用方）。
    const clone = response.clone()
    clone.text().then((text) => {
      if (text.length <= 8 * 1024 * 1024 && isM3u8Body(text)) {
        // master playlist 含 RESOLUTION= 时提取最高清晰度；media playlist 则无。
        dispatchM3u8(url, bestResolutionFromMaster(text))
      }
    }).catch(() => {})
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
    if (xhr.responseType && xhr.responseType !== '' && xhr.responseType !== 'text') return
    const text = String(xhr.responseText || '')
    if (text && text.length <= 8 * 1024 * 1024 && isM3u8Body(text)) {
      dispatchM3u8(meta.url, bestResolutionFromMaster(text))
    }
  })
  return (originalSend as any).apply(this, args)
}

// ===== 兜底：扫描页面里已有的 <video>/<source>/脚本中的 m3u8 直链 =====
//
// fetch/XHR 劫持已经能精确捕获播放器实际请求的 m3u8，这里只是最后兜底。
// 关键：只取「正在播放」的那条，避免把"相关推荐""其他剧集"的 m3u8 全收进来造成噪声。
//   1) 优先 <video>/<source> 标签上的 m3u8（最可能是当前播放器）；
//   2) 若 1) 没命中，再扫脚本里的 m3u8，但只取前 3 个去重后的 URL（避免推荐列表几十条）。

function scanExistingM3u8() {
  let foundFromDom = false

  // 1. <video><source src="...m3u8"> 或 <video src="...m3u8">（最可能是当前播放器）
  document.querySelectorAll<HTMLSourceElement>('video source').forEach(source => {
    if (source.src && /\.m3u8(\?|$)/i.test(source.src)) {
      dispatchM3u8(source.src)
      foundFromDom = true
    }
  })
  document.querySelectorAll<HTMLVideoElement>('video[src]').forEach(video => {
    if (video.src && !video.src.startsWith('blob:') && /\.m3u8(\?|$)/i.test(video.src)) {
      dispatchM3u8(video.src)
      foundFromDom = true
    }
  })

  // 2. 脚本兜底：仅当 DOM 标签没命中时才扫，且严格限量，避免推荐列表噪声。
  if (foundFromDom) return
  const html = document.documentElement.innerHTML || ''
  const seenHere = new Set<string>()
  const patterns = [
    /https?:\/\/[^\s"'<>]*\.m3u8[^\s"'<>]*/gi,
    /https?:\/\/[^\s"'<>]*\/m3u8\/[^\s"'<>]*/gi,
  ]
  for (const pattern of patterns) {
    const matches = html.match(pattern) || []
    for (const url of matches) {
      if (seenHere.has(url)) continue
      seenHere.add(url)
      dispatchM3u8(url)
      // 最多收 3 个不同 URL：当前正片 + 可能的多清晰度变体，足够覆盖正常场景。
      if (seenHere.size >= 3) return
    }
  }
}

// document_start 注入时 DOM 还没就绪，延后扫描。
if (document.readyState === 'loading') {
  document.addEventListener('DOMContentLoaded', () => {
    scanExistingM3u8()
    // SPAs 常在 readyState 之后异步加载播放器，再扫一次。
    window.setTimeout(scanExistingM3u8, 1500)
  }, { once: true })
} else {
  scanExistingM3u8()
}

// 持续监听 DOM 变化，捕捉异步插入的 m3u8（iframe 懒加载、SPA 路由切换）。
let scanTimer: number | null = null
const observer = new MutationObserver(() => {
  if (scanTimer !== null) return
  scanTimer = window.setTimeout(() => {
    scanTimer = null
    scanExistingM3u8()
  }, 800)
})
if (document.documentElement) {
  observer.observe(document.documentElement, { childList: true, subtree: true })
}
// 防止 observer 永不释放（页面长时间停留）。
window.addEventListener('beforeunload', () => observer.disconnect())
