//! 快手 (kuaishou.com) 平台视频检测脚本（MAIN world 注入）。
//!
//! 拦截 GraphQL API（hotVideoQuery / visionVideoDetail 等），
//! 从 photoUrl / photoH265Url / videoResource 中提取多清晰度流。

import {
  interceptApiCalls, dispatchRepeated,
  safeNumber, scheduleAttempts,
} from './shared.js'

// ===== Types =====

interface KuaishouFormat {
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
  if (/\.(mp4|m4v|m3u8|mpd|webm)(\?|$)/i.test(lower)) return true
  if (lower.includes('kuaishouzt.com') || lower.includes('gifshow.com')) return true
  if (lower.includes('v2.kuaishouzt.com') || lower.includes('txdirect.kuaishouzt.com')) return true
  return false
}

function pushUnique(formats: KuaishouFormat[], format: KuaishouFormat) {
  if (!format.url || formats.some(f => f.url === format.url)) return
  formats.push(format)
}

// ===== 标题提取 =====

function extractTitle(): string {
  const og = document.querySelector<HTMLMetaElement>('meta[property="og:title"], meta[name="title"]')?.content
  if (og && og.length > 2 && !/^\d+[小时分钟天月年]/.test(og)) return og.trim()

  const docTitle = document.title
  const m = docTitle.match(/^(.+?)(?:\s*[-_|]\s*(?:快手|Kuaishou)|\s*_快手)/i)
  if (m && m[1].length > 2) return m[1].trim()

  for (const sel of [
    '[class*="video-desc"]',
    '[class*="photo-desc"]',
    '[class*="video-info"] [class*="title"]',
    '.title-text',
    '.desc-text',
  ]) {
    for (const el of [...document.querySelectorAll<HTMLElement>(sel)].slice(0, 10)) {
      const text = (el.innerText || el.textContent || '').trim()
      if (!text || text.length < 3) continue
      if (/^\d+$/.test(text)) continue
      if (/^\S+\s+\d+[小时分钟天月年]前$/.test(text)) continue
      if (/^[\u4e00-\u9fa5]{1,8}\s+\d+[小时分钟天月年]前$/.test(text)) continue
      if (text.length > 200) continue
      return text
    }
  }

  const photoMatch = /\/short-video\/(\w+)/.exec(location.href)
  if (photoMatch) return `kuaishou_${photoMatch[1]}`
  return `kuaishou_${Date.now()}`
}

// ===== 从 GraphQL 响应中提取格式 =====

function getCurrentPhotoId(): string {
  const match = /\/short-video\/(\w+)/.exec(location.href)
  return match?.[1] || ''
}

function extractFormatsFromResponse(data: any): KuaishouFormat[] {
  if (!data || typeof data !== 'object') return []

  const currentPhotoId = getCurrentPhotoId()
  const formats: KuaishouFormat[] = []

  function findPhoto(obj: any, depth = 0): any {
    if (!obj || typeof obj !== 'object' || depth > 10) return null
    if (obj.photoUrl && typeof obj.photoUrl === 'string') {
      if (currentPhotoId && obj.id && String(obj.id) === currentPhotoId) return obj
      return obj
    }
    for (const key of Object.keys(obj).slice(0, 50)) {
      if (/author|user|comment|like|share|music|sticker|effect|cover/i.test(key)) continue
      const child = obj[key]
      if (!child || typeof child !== 'object') continue
      if (Array.isArray(child)) {
        for (const item of child.slice(0, 32)) {
          const found = findPhoto(item, depth + 1)
          if (found) return found
        }
      } else {
        const found = findPhoto(child, depth + 1)
        if (found) return found
      }
    }
    return null
  }

  const photo = findPhoto(data)
  if (!photo) return []

  // photoUrl → H264
  const defaultUrl = normalizeUrl(photo.photoUrl)
  if (defaultUrl && isVideoUrl(defaultUrl)) {
    pushUnique(formats, {
      url: defaultUrl,
      qualityLabel: 'H264',
      width: safeNumber(photo.width),
      height: safeNumber(photo.height),
      bitrate: safeNumber(photo.bitrate),
      contentLength: 0,
      format: 'mp4',
      mimeType: 'video/mp4',
    })
  }

  // photoH265Url → H265
  const h265Url = normalizeUrl(photo.photoH265Url)
  if (h265Url && isVideoUrl(h265Url)) {
    pushUnique(formats, {
      url: h265Url,
      qualityLabel: 'H265',
      width: safeNumber(photo.width),
      height: safeNumber(photo.height),
      bitrate: safeNumber(photo.bitrate),
      contentLength: 0,
      format: 'mp4',
      mimeType: 'video/mp4',
    })
  }

  // videoResource
  const resource = photo.videoResource
  if (resource && typeof resource === 'object') {
    const normal = resource.normal
    if (normal && typeof normal === 'object') {
      // normal.h264
      if (normal.h264 && typeof normal.h264 === 'object') {
        const h264Url = normalizeUrl(normal.h264.videoUrl)
        if (h264Url && isVideoUrl(h264Url)) {
          pushUnique(formats, {
            url: h264Url,
            qualityLabel: 'H264',
            width: safeNumber(normal.h264.width),
            height: safeNumber(normal.h264.height),
            bitrate: 0,
            contentLength: 0,
            format: 'mp4',
            mimeType: 'video/mp4',
          })
        }
      }
      // normal.h265
      if (normal.h265 && typeof normal.h265 === 'object') {
        const h265Url = normalizeUrl(normal.h265.videoUrl)
        if (h265Url && isVideoUrl(h265Url)) {
          pushUnique(formats, {
            url: h265Url,
            qualityLabel: 'H265',
            width: safeNumber(normal.h265.width),
            height: safeNumber(normal.h265.height),
            bitrate: 0,
            contentLength: 0,
            format: 'mp4',
            mimeType: 'video/mp4',
          })
        }
      }
      // normal.videoUrl（兜底）
      const normalUrl = normalizeUrl(normal.videoUrl)
      if (normalUrl && isVideoUrl(normalUrl)) {
        pushUnique(formats, {
          url: normalUrl,
          qualityLabel: '默认',
          width: safeNumber(normal.width),
          height: safeNumber(normal.height),
          bitrate: 0,
          contentLength: 0,
          format: 'mp4',
          mimeType: 'video/mp4',
        })
      }
    }
  }

  return formats
}

// ===== GraphQL 响应解析 =====

function parseGraphQLResponse(text: string): KuaishouFormat[] {
  if (!/photoUrl|photoH265Url|videoResource/.test(text)) return []
  try {
    return extractFormatsFromResponse(JSON.parse(text))
  } catch { return [] }
}

// ===== 注册拦截 =====

interceptApiCalls(
  [/\/graphql/i, /\/mweb\//i, /\/api\//i],
  (text) => {
    const formats = parseGraphQLResponse(text)
    if (formats.length > 0) {
      dispatchRepeated({
        platform: 'kuaishou',
        title: extractTitle(),
        formats,
      })
    }
  },
  { maxSize: 5 * 1024 * 1024, urlKey: '__videoToolKuaishouUrl' },
)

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
      platform: 'kuaishou',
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

// ===== 全局变量扫描（兜底） =====

function scanGlobals(): KuaishouFormat[] {
  for (const key of ['__INITIAL_STATE__', '__APOLLO_STATE__', '__NEXT_DATA__', '__NUXT__']) {
    try {
      const state = (window as any)[key]
      if (!state || typeof state !== 'object') continue
      const formats = extractFormatsFromResponse(state)
      if (formats.length > 0) return formats
    } catch { /* ignore */ }
  }
  return []
}

// ===== 启动 =====

function tryInit() {
  const formats = scanGlobals()
  if (formats.length > 0) {
    dispatchRepeated({ platform: 'kuaishou', title: extractTitle(), formats })
  }
}

scheduleAttempts(tryInit, { onDomReady: true, delays: [1000, 3000] })
watchVideos()
