import type { Candidate } from './types.js'
import {
  PlatformFormat, PlatformVideoDetail,
  MIN_VIDEO_WIDTH, MIN_VIDEO_HEIGHT, MENU_OPTION_LIMIT,
} from './content-types.js'
import { youtubePageUrl, youtubeVideoId, youtubePageKey } from './youtube-helpers.js'
import {
  isLikelyAudioUrl, isNonVideoMimeType, isLikelyStaticAssetUrl,
  captureSourceRank, isYoutubeMediaUrl, youtubeMediaContainer,
  trustedContentSize, youtubeItagFromUrl, sanitizeFilename,
  filenameFromPage, formatBytes, buildYoutubeFormatSelector,
  stableYoutubeMediaUrl,
} from './shared-candidate-utils.js'
import { youtubePageCandidate, currentYouTubePageKey } from './content-youtube.js'

export function detectPlatform(): string {
  const host = window.location.hostname
  if (host.includes('youtube.com') || host.includes('youtu.be')) return 'youtube'
  if (host.includes('bilibili.com')) return 'bilibili'
  if (host.includes('douyin.com')) return 'douyin'
  if (host.includes('xiaohongshu.com')) return 'xiaohongshu'
  if (host.includes('kuaishou.com') || host.includes('gifshow.com')) return 'kuaishou'
  if (host.includes('tiktok.com')) return 'tiktok'
  return 'generic'
}

function basePageKey() {
  return window.location.href.split('#')[0]
}

function currentPageKey() {
  if (detectPlatform() === 'youtube') {
    return currentYouTubePageKey() || window.location.href
  }
  return basePageKey()
}

function uniqueCandidates(items: Candidate[]) {
  const seen = new Set<string>()
  return items.filter(candidate => {
    if (seen.has(candidate.url)) return false
    seen.add(candidate.url)
    return true
  })
}

// ===== DOM candidate detection =====

export function candidateFromVideo(video: HTMLVideoElement): Candidate | null {
  const src = video.currentSrc || video.src || video.querySelector<HTMLSourceElement>('source[src]')?.src || ''
  if (!src || src.startsWith('blob:')) return null

  const platform = detectPlatform() || 'video'
  return {
    url: src,
    filename: filenameFromPage(platform),
    mimeType: video.querySelector<HTMLSourceElement>('source[type]')?.type || 'video/mp4',
    source: platform,
    captureSource: 'dom',
  }
}

function detectGeneric(): Candidate[] {
  const items: Candidate[] = []

  // 只收播放器标签上的流媒体地址（<video>/<source>）。
  // 动漫站页面的 <a href=".mp4"> 几乎都是广告/下载按钮/其他剧集的噪声，
  // 不应作为候选——generic-main.ts 已专门通过 fetch/XHR 劫持精准捕获 m3u8。
  document.querySelectorAll<HTMLSourceElement>('video source').forEach(source => {
    if (!source.src || source.src.startsWith('blob:')) return
    items.push({
      url: source.src,
      filename: source.src.split('/').pop() || 'video.mp4',
      mimeType: source.type || 'video/mp4',
      source: 'video',
    })
  })

  document.querySelectorAll<HTMLVideoElement>('video[src]').forEach(video => {
    if (!video.src || video.src.startsWith('blob:')) return
    items.push({
      url: video.src,
      filename: video.src.split('/').pop() || 'video.mp4',
      mimeType: 'video/mp4',
      source: 'video',
    })
  })

  return uniqueCandidates(items)
}

function detectYouTube(): Candidate[] {
  const candidate = youtubePageCandidate()
  return candidate ? [candidate] : []
}

function detectBilibili(): Candidate[] {
  const items: Candidate[] = []
  const meta = document.querySelector('meta[name="title"]')
  const title = sanitizeFilename(meta?.getAttribute('content')?.trim() || document.title.replace(/ - bilibili.*$/i, '') || 'bilibili_video')
  const video = document.querySelector<HTMLVideoElement>('video')
  const isPlayablePage = /\/video\/|\/bangumi\/play\//.test(window.location.pathname)

  if (isPlayablePage) {
    items.push({ url: window.location.href, filename: `${title}.mp4`, mimeType: 'text/html', source: 'bilibili' })
  }
  if (video?.src) {
    items.push({ url: video.src, filename: `${title}.mp4`, mimeType: 'video/mp4', source: 'bilibili' })
  }

  const html = document.documentElement.innerHTML
  const aidMatch = /aid=(\d+)/.exec(html)
  const bvidMatch = /bvid["']:\s*["'](BV[\w]+)["']/.exec(html)
  if (aidMatch || bvidMatch) {
    const pageUrl = window.location.href.replace(/\?.*$/, '') + (bvidMatch ? `?bvid=${bvidMatch[1]}` : `?aid=${aidMatch![1]}`)
    items.push({ url: pageUrl, filename: `${title}.mp4`, mimeType: 'video/mp4', source: 'bilibili' })
  }

  return uniqueCandidates(items)
}

function detectTikTok(): Candidate[] {
  const items: Candidate[] = []
  const video = document.querySelector<HTMLVideoElement>('video')
  const filename = filenameFromPage('tiktok')

  if (video?.src && !video.src.startsWith('blob:')) {
    items.push({ url: video.src, filename, mimeType: 'video/mp4', source: 'tiktok' })
  }

  return uniqueCandidates(items)
}

function detectDouyin(): Candidate[] {
  const items: Candidate[] = []
  const video = document.querySelector<HTMLVideoElement>('video')
  const filename = filenameFromPage('douyin')

  if (video?.src && !video.src.startsWith('blob:')) {
    items.push({ url: video.src, filename, mimeType: 'video/mp4', source: 'douyin' })
  }

  const awemeMatch = /aweme_id["']:\s*["'](\d+)["']/.exec(document.documentElement.innerHTML)
  if (awemeMatch) {
    items.push({ url: window.location.href, filename, mimeType: 'video/mp4', source: 'douyin' })
  }

  return uniqueCandidates(items)
}

function detectXiaohongshu(): Candidate[] {
  const items: Candidate[] = []
  const video = document.querySelector<HTMLVideoElement>('video')
  if (video?.src) {
    items.push({ url: video.src, filename: `xiaohongshu_${Date.now()}.mp4`, mimeType: 'video/mp4', source: 'xiaohongshu' })
  }
  return uniqueCandidates(items)
}

export function detectCandidates(): Candidate[] {
  switch (detectPlatform()) {
    case 'youtube': return detectYouTube()
    case 'bilibili': return detectBilibili()
    case 'douyin': return detectDouyin()
    case 'tiktok': return detectTikTok()
    case 'xiaohongshu': return detectXiaohongshu()
    default: return detectGeneric()
  }
}

// ===== Platform detail → candidates =====

function youtubeOutputExtension(format: PlatformFormat) {
  const haystack = `${format.url || ''} ${format.audioUrl || ''} ${format.mimeType || ''} ${format.format || ''}`.toLowerCase()
  if (format.audioUrl || format.formatSelector?.includes('+')) {
    return haystack.includes('webm') ? 'mkv' : 'mp4'
  }
  if (haystack.includes('webm')) return 'mkv'
  return 'mp4'
}

function youtubePlatformFormatUsable(format?: PlatformFormat) {
  if (!format) return false
  return Boolean(format.url || format.itag || format.height || format.qualityLabel || format.formatSelector)
}

function youtubeSyntheticFormatUrl(format: PlatformFormat) {
  const key = [
    format.itag || '', format.height || '', format.qualityLabel || '',
    format.format || '', format.mimeType || '',
  ].join('-')
  return `koru://youtube-format/${encodeURIComponent(key || 'unknown')}`
}

function youtubeFormatSelector(format: PlatformFormat) {
  return buildYoutubeFormatSelector(format)
}

export function candidatesFromPlatformDetail(detail: PlatformVideoDetail): Candidate[] {
  const platform = detail.platform || detectPlatform()
  const title = sanitizeFilename(detail.title || document.title || `${platform}_${Date.now()}`)
  const formats = Array.isArray(detail.formats) ? detail.formats : []
  const capturedAt = Date.now()
  const awemeId = detail.awemeId || ''
  const pageKey = platform === 'douyin' && awemeId ? `${basePageKey()}#aweme:${awemeId}` : currentPageKey()
  const titleKey = platform === 'douyin' ? douyinTitleKey(title) : undefined

  if (platform === 'youtube') {
    const pageCandidate = youtubePageCandidate()
    const detailPageUrl = youtubePageUrl(detail.pageUrl)
    const detailPageKey = youtubePageKey(detail.pageUrl)
    if (!detailPageUrl || !detailPageKey) {
      return pageCandidate ? [pageCandidate] : []
    }
    const effectivePageUrl = detailPageUrl
    const formatCandidates = formats
      .filter(youtubePlatformFormatUsable)
      .filter(format => !isLikelyAudioUrl(format.url || ''))
      .map(format => ({
        url: format.url || youtubeSyntheticFormatUrl(format),
        filename: `${title}.${youtubeOutputExtension(format)}`,
        mimeType: format.mimeType || 'video/mp4',
        source: platform,
        audioUrl: format.audioUrl || detail.audioUrl,
        pageUrl: effectivePageUrl,
        referer: effectivePageUrl,
        height: format.height || 0,
        fps: format.fps || 0,
        bitrate: format.bandwidth || format.bitrate || 0,
        contentLength: format.contentLength || 0,
        qualityLabel: format.qualityLabel,
        itag: format.itag,
        container: format.format,
        formatSelector: format.formatSelector || youtubeFormatSelector(format),
        captureSource: 'player',
        pageKey: detailPageKey,
        capturedAt,
        subtitles: detail.subtitles,
      }))
    // Standalone audio-only option: yt-dlp grabs bestaudio via the page URL and
    // transcodes to mp3 (see download_youtube_with_yt_dlp audio mode).
    const audioCandidate: Candidate | null = formatCandidates.length > 0 ? {
      url: youtubeSyntheticFormatUrl({ qualityLabel: '音频', format: 'mp3', mimeType: 'audio/mpeg' }),
      filename: `${title}.mp3`,
      mimeType: 'audio/mpeg',
      source: platform,
      qualityLabel: '音频',
      container: 'mp3',
      formatSelector: 'ba/b',
      pageUrl: effectivePageUrl,
      referer: effectivePageUrl,
      captureSource: 'player',
      pageKey: detailPageKey,
      capturedAt,
      subtitles: detail.subtitles,
    } : null
    return sortCandidateOptions(
      mergeCandidateList([pageCandidate, ...formatCandidates, audioCandidate].filter(Boolean) as Candidate[]),
      platform,
    )
  }

  if (formats.length > 0) {
    return formats
      .filter(format => Boolean(format?.url))
      .filter(format => !isLikelyAudioUrl(format.url || '') || platform === 'douyin')
      .filter(format => !(format.url || '').startsWith('blob:'))
      .map(format => {
        // 音频流(如 B站 DASH 音频): 产出 mp3(后端 download_direct_file 下载后转码)。
        // 保留原始直链 url——它不是 isLikelyAudioUrl 命中的形态，能存活到下载。
        const isAudio = format.qualityLabel === '音频'
          || String(format.mimeType || '').toLowerCase().startsWith('audio/')
        return {
          url: format.url!,
          filename: isAudio ? `${title}.mp3` : `${title}.mp4`,
          mimeType: format.mimeType || 'video/mp4',
          source: platform,
          audioUrl: format.audioUrl || detail.audioUrl,
          pageUrl: window.location.href,
          referer: window.location.href,
          height: format.height || 0,
          fps: format.fps || 0,
          bitrate: format.bandwidth || format.bitrate || 0,
          contentLength: trustedContentSize(format.contentLength),
          qualityLabel: normalizedQualityLabel(format.qualityLabel, format.height),
          container: isAudio ? 'mp3' : format.format,
          captureSource: 'player',
          awemeId,
          pageKey,
          titleKey,
          capturedAt,
          subtitles: detail.subtitles,
        }
      })
  }

  if (detail.url && !isLikelyAudioUrl(detail.url) && !detail.url.startsWith('blob:')) {
    return [{
      url: detail.url,
      filename: `${title}.mp4`,
      mimeType: 'video/mp4',
      source: platform,
      audioUrl: detail.audioUrl,
      pageUrl: window.location.href,
      referer: window.location.href,
      captureSource: 'player',
      awemeId,
      pageKey,
      titleKey,
      capturedAt,
      subtitles: detail.subtitles,
    }]
  }

  // Subtitle-only dispatch: no formats but subtitles available.
  // Return empty here; handlePlatformDetail will merge subtitles into existing candidates.
  return []
}

// ===== Candidate merging =====

export function mergeCandidateList(items: Candidate[]) {
  const byKey = new Map<string, Candidate>()
  for (const candidate of items) {
    addCandidateToMap(byKey, candidate)
  }
  return [...byKey.values()]
}

export function addCandidateToMap(byKey: Map<string, Candidate>, candidate: Candidate) {
  const key = contentCandidateKey(candidate)
  const existing = byKey.get(key)
  byKey.set(key, existing ? mergeCandidateMetadata(existing, candidate) : candidate)
}

function mergeCandidateMetadata(existing: Candidate, incoming: Candidate): Candidate {
  return {
    ...existing,
    url: chooseContentCandidateUrl(existing, incoming),
    filename: chooseFilename(existing, incoming),
    mimeType: existing.mimeType || incoming.mimeType,
    source: existing.source || incoming.source,
    audioUrl: existing.audioUrl || incoming.audioUrl,
    requestHeaders: chooseContentRequestHeaders(existing, incoming),
    audioRequestHeaders: existing.audioRequestHeaders || incoming.audioRequestHeaders,
    pageUrl: existing.pageUrl || incoming.pageUrl,
    referer: existing.referer || incoming.referer,
    height: existing.height || incoming.height,
    fps: existing.fps || incoming.fps,
    bitrate: existing.bitrate || incoming.bitrate,
    qualityLabel: existing.qualityLabel || incoming.qualityLabel,
    contentLength: chooseContentLength(existing, incoming),
    itag: existing.itag || incoming.itag,
    container: existing.container || incoming.container,
    formatSelector: existing.formatSelector || incoming.formatSelector,
    captureSource: chooseContentCaptureSource(existing.captureSource, incoming.captureSource),
    awemeId: existing.awemeId || incoming.awemeId,
    pageKey: existing.pageKey || incoming.pageKey,
    titleKey: existing.titleKey || incoming.titleKey,
    capturedAt: Math.max(existing.capturedAt || 0, incoming.capturedAt || 0) || undefined,
  }
}

function chooseContentRequestHeaders(existing: Candidate, incoming: Candidate) {
  if (incoming.captureSource === 'network' && incoming.requestHeaders) return incoming.requestHeaders
  return existing.requestHeaders || incoming.requestHeaders
}

function chooseContentCandidateUrl(existing: Candidate, incoming: Candidate) {
  if (incoming.captureSource === 'network') return incoming.url
  if (isSyntheticYoutubeFormatUrl(existing.url) && !isSyntheticYoutubeFormatUrl(incoming.url)) return incoming.url
  if (captureSourceRank(incoming.captureSource) >= captureSourceRank(existing.captureSource)) {
    return incoming.url
  }
  return existing.url
}

function chooseContentLength(existing: Candidate, incoming: Candidate) {
  const current = trustedContentSize(existing.contentLength)
  const next = trustedContentSize(incoming.contentLength)
  if (!next) return current
  if (!current) return next
  if (incoming.captureSource === 'player' && existing.captureSource !== 'player') return next
  if (existing.captureSource === 'player' && incoming.captureSource !== 'player') return current
  return Math.max(current, next)
}

function chooseContentCaptureSource(current?: string, next?: string) {
  return captureSourceRank(next) > captureSourceRank(current) ? next : current
}

function chooseFilename(current: Candidate, next: Candidate) {
  const nextHasPlatformMetadata = Boolean(next.qualityLabel || next.height || next.bitrate || next.audioUrl || next.awemeId || next.titleKey)
  if (nextHasPlatformMetadata && !isGenericFilename(next.filename)) return next.filename
  if (isGenericFilename(current.filename) && !isGenericFilename(next.filename)) return next.filename
  return current.filename || next.filename || filenameFromPage(detectPlatform())
}

// ===== Candidate keying & URL utilities =====

function normalizedQualityLabel(label?: string, height?: number) {
  const cleaned = String(label || '').trim()
  const numericHeight = Number(height || 0)
  if (/^\d+\s*p$/i.test(cleaned)) return cleaned.replace(/\s+/g, '').toLowerCase()
  if (/^\d+\s*P\b/.test(cleaned)) return cleaned.replace(/^(\d+)\s*P/, '$1p')
  if (cleaned) return cleaned
  return numericHeight > 0 ? `${numericHeight}p` : undefined
}

export function contentStableMediaUrl(url: string) {
  if (isYoutubeMediaUrl(url)) return stableYoutubeMediaUrl(url)
  if (!isDouyinMediaUrl(url)) return url
  try {
    const parsed = new URL(url)
    parsed.search = ''
    return parsed.toString()
  } catch {
    return url
  }
}

function contentYoutubeMediaDetails(url: string) {
  try {
    const parsed = new URL(url)
    return {
      itag: parsed.searchParams.get('itag') || '',
      mime: parsed.searchParams.get('mime') || parsed.searchParams.get('mime_type') || '',
    }
  } catch {
    return { itag: '', mime: '' }
  }
}

function isDouyinMediaUrl(url: string) {
  const lower = url.toLowerCase()
  return lower.includes('douyinvod.com') || lower.includes('douyin.com/obj/')
}

function isSyntheticYoutubeFormatUrl(url: string) {
  return url.startsWith('koru://youtube-format/')
}

function contentCandidateKey(candidate: Candidate) {
  const youtubePageScope = candidate.pageKey
    || youtubePageKey(candidate.pageUrl)
    || youtubePageKey(candidate.referer)
  if (candidate.source === 'youtube' && youtubePageUrl(candidate.url)) {
    return `youtube:page:${youtubePageUrl(candidate.url)}`
  }
  if (candidate.source === 'youtube' && candidate.formatSelector) {
    const quality = candidate.qualityLabel || candidate.height || candidate.itag || candidate.formatSelector
    return youtubePageScope
      ? `youtube:format:${youtubePageScope}:${candidateExtension(candidate)}:${quality}`
      : `youtube:format:${candidateExtension(candidate)}:${quality}`
  }
  if (candidate.source === 'youtube' && isYoutubeMediaUrl(candidate.url)) {
    const details = contentYoutubeMediaDetails(candidate.url)
    const quality = candidate.height || candidate.qualityLabel || details.itag || contentStableMediaUrl(candidate.url)
    const container = youtubeMediaContainer(candidate.url, details.mime)
    return youtubePageScope
      ? `youtube:${youtubePageScope}:${container}:${quality}`
      : `youtube:${container}:${quality}`
  }
  if (candidate.source === 'douyin' && candidate.awemeId) {
    const quality = candidate.qualityLabel || candidate.height || 'default'
    return `douyin:${candidate.awemeId}:${quality}:${contentStableMediaUrl(candidate.url)}`
  }
  return `${candidate.source}:${contentStableMediaUrl(candidate.url)}`
}

// ===== Candidate filtering & scoring =====

function isGenericFilename(filename?: string) {
  const lower = (filename || '').toLowerCase()
  return !lower
    || /^video(\.\w+)?$/.test(lower)
    || /^(douyin|bilibili|xiaohongshu|youtube|kuaishou|tiktok|video)_\d+\.\w+$/.test(lower)
    || /\.(m4s|m4a)(\?|$)/.test(lower)
    || (filename || '').includes('抖音-记录美好生活')
}

function isLikelyPlatformMediaUrl(url: string, platform: string) {
  const lower = url.toLowerCase()
  if (/\.(mp4|m4v|m4s|webm|m3u8|mpd)(\?|$)/i.test(lower)) return true
  if (lower.includes('mime=video')) return true
  // B站 CDN 有 .com(境内) 和 .cn(海外/镜像 mcdn，常带 :8082) 两套顶级域
  if (platform === 'bilibili') return lower.includes('bilivideo.com') || lower.includes('bilivideo.cn')
  if (platform === 'douyin') return lower.includes('douyinvod.com') || lower.includes('douyin.com/obj/')
  if (platform === 'xiaohongshu') {
    return lower.includes('sns-video') || (lower.includes('xhscdn') && lower.includes('video'))
  }
  if (platform === 'kuaishou') {
    return lower.includes('kuaishouzt.com') || lower.includes('gifshow.com') || lower.includes('kuaishou.com')
  }
  if (platform === 'tiktok') {
    return lower.includes('tiktokcdn') || lower.includes('tiktok.com')
  }
  return false
}

export function isUnusableCandidate(candidate: Candidate, platform: string) {
  const lower = candidate.url.toLowerCase()
  if (platform === 'youtube') {
    if (youtubePageUrl(candidate.url)) return false
    if (candidate.formatSelector) return false
    const sourceIsUsable = candidate.captureSource === 'network' || candidate.captureSource === 'player'
    return !sourceIsUsable
      || lower.includes('youtube.com/watch')
      || lower.includes('youtu.be/')
      || !isYoutubeMediaUrl(candidate.url)
  }

  if (isLikelyStaticAssetUrl(candidate.url) || isNonVideoMimeType(candidate.mimeType)) return true
  if (candidate.mimeType === 'text/html' && candidate.captureSource !== 'page') return true
  if (candidate.captureSource === 'network' && !isLikelyPlatformMediaUrl(candidate.url, platform)) return true
  if (['bilibili', 'douyin', 'xiaohongshu'].includes(platform)) {
    return candidate.source !== platform && candidate.source !== 'video'
  }
  return false
}

function candidateScore(candidate: Candidate, platform: string) {
  const lower = candidate.url.toLowerCase()
  let score = 0

  if (candidate.source === platform) score += 80
  if (candidate.captureSource === 'network') score += 520
  if (platform === 'youtube' && candidate.captureSource === 'player') score -= 240
  if (candidate.audioUrl) score += 360
  if (/\.(mp4|webm)(\?|$)/.test(lower)) score += 70
  if (/\.(m3u8|mpd)(\?|$)/.test(lower)) score += 45
  if (/\.(m4s|m4a)(\?|$)/.test(lower)) score -= 120
  if (isLikelyAudioUrl(candidate.url)) score -= 1000
  if (candidate.height) score += Math.min(80, Math.floor(candidate.height / 20))
  if (candidate.bitrate) score += Math.min(60, Math.floor(candidate.bitrate / 100000))
  if (lower.startsWith('blob:')) score -= 200

  if (platform === 'bilibili') {
    if (/bilibili\.com\/(video|bangumi)\//.test(lower)) score += 140
    if (lower.includes('bilivideo') && !candidate.audioUrl) score -= 80
  }
  if (platform === 'xiaohongshu') {
    if (lower.includes('xhscdn') || lower.includes('sns-video')) score += 140
    if (lower.includes('xiaohongshu.com/explore/')) score += 30
  }
  if (platform === 'douyin' && candidateLooksAudioOnly(candidate)) score -= 420
  if (platform === 'youtube') {
    if (lower.includes('googlevideo.com') && candidate.audioUrl) score += 220
    if (lower.includes('youtube.com/watch') || lower.includes('youtu.be/')) score -= 420
  }

  return score
}

export function sortCandidateOptions(items: Candidate[], platform: string) {
  const sorted = [...items].sort((a, b) => {
    // 仅音频的永远排最后（菜单里也会用分隔线隔开）
    const audioRank = Number(candidateLooksAudioOnly(a)) - Number(candidateLooksAudioOnly(b))
    if (audioRank !== 0) return audioRank

    // 分辨率优先：打开清晰度列表时用户默认期待从高到低。
    // 旧逻辑完全按 candidateScore 排，而"带独立音轨 +360、网络捕获 +520"的权重
    // 远大于分辨率（最多 +80），于是会出现 2560p 排在 1280p 下面这种反直觉的次序。
    const heightDelta = Number(b.height || 0) - Number(a.height || 0)
    if (heightDelta !== 0) return heightDelta

    // 同分辨率（或都没有 height）再按可用性评分与捕获时间
    return candidateScore(b, platform) - candidateScore(a, platform)
      || (b.capturedAt || 0) - (a.capturedAt || 0)
  })
  if (platform !== 'youtube') return sorted

  const page = sorted.filter(isYoutubePageCandidate).slice(0, 1)
  const media = sorted.filter(candidate => !isYoutubePageCandidate(candidate))
  return [...page, ...media]
}

// ===== YouTube candidate utilities =====

export function isYoutubePageCandidate(candidate: Candidate) {
  return candidate.source === 'youtube' && Boolean(youtubePageUrl(candidate.url))
}

export function youtubeHasMediaCandidate(items: Candidate[]) {
  return items.some(candidate => !isYoutubePageCandidate(candidate))
}

export function youtubeCandidateFormatSelector(candidate: Candidate) {
  if (candidate.source !== 'youtube' || isYoutubePageCandidate(candidate)) return undefined
  return youtubeFormatSelector({
    url: candidate.url,
    audioUrl: candidate.audioUrl,
    mimeType: candidate.mimeType,
    height: candidate.height,
    format: candidate.container,
    itag: candidate.itag || youtubeItagFromUrl(candidate.url),
  })
}

function contentYoutubeCandidatePageKey(candidate: Candidate) {
  if (candidate.source !== 'youtube') return ''
  return candidate.pageKey
    || youtubePageKey(candidate.pageUrl)
    || youtubePageKey(candidate.referer)
    || youtubePageKey(candidate.url)
}

export function filterYoutubeCandidatesForCurrentPage(items: Candidate[]) {
  if (detectPlatform() !== 'youtube') return items
  const currentPageKey = currentYouTubePageKey()
  if (!currentPageKey) return items
  const scopedYoutubeItems = items.filter(candidate => candidate.source === 'youtube' && contentYoutubeCandidatePageKey(candidate))
  if (scopedYoutubeItems.length === 0) return items
  return items.filter(candidate => candidate.source !== 'youtube' || contentYoutubeCandidatePageKey(candidate) === currentPageKey)
}

// ===== Candidate extension & audio detection =====

export function candidateExtension(candidate: Candidate) {
  const lower = candidate.url.toLowerCase().split('?')[0]
  const haystack = `${candidate.url} ${candidate.audioUrl || ''} ${candidate.mimeType || ''} ${candidate.container || ''}`.toLowerCase()
  const match = /\.([a-z0-9]{2,5})$/i.exec(lower)
  const hasAudio = Boolean(candidate.audioUrl) || Boolean(candidate.formatSelector?.includes('+'))
  if (hasAudio && candidate.source === 'youtube' && haystack.includes('webm')) return 'MKV'
  if (hasAudio && haystack.includes('webm')) return 'MKV'
  if (candidate.source === 'youtube' && !candidateLooksAudioOnly(candidate) && haystack.includes('webm')) return 'MKV'
  if (candidate.audioUrl) return 'MP4'
  if (candidateLooksAudioOnly(candidate)) {
    if (haystack.includes('mp3')) return 'MP3'
    if (haystack.includes('aac')) return 'AAC'
    if (haystack.includes('ogg')) return 'OGG'
    if (haystack.includes('opus')) return 'OPUS'
    if (haystack.includes('webm')) return 'WEBM'
    return 'M4A'
  }
  if (haystack.includes('webm')) return 'MKV'
  if (match) {
    const extension = match[1].toUpperCase()
    return extension === 'MPD' ? 'DASH' : extension
  }
  if (candidate.mimeType.includes('mpegurl')) return 'M3U8'
  return 'MP4'
}

export function candidateLooksAudioOnly(candidate: Candidate) {
  if (candidate.audioUrl) return false
  const mime = String(candidate.mimeType || '').toLowerCase()
  const container = String(candidate.container || '').toLowerCase()
  const label = String(candidate.qualityLabel || '').toLowerCase()
  return mime.startsWith('audio/')
    || isLikelyAudioUrl(candidate.url)
    || hasAudioOnlyUrlSignature(candidate.url)
    || ['m4a', 'aac', 'mp3', 'ogg', 'opus'].includes(container)
    || label === '音频'
}

function hasAudioOnlyUrlSignature(url: string) {
  const lower = url.toLowerCase()
  return lower.includes('/media-audio-')
    || lower.includes('audio-und-mp4a')
    || (lower.includes('mp4a') && !lower.includes('avc1') && !lower.includes('h264') && !lower.includes('bytevc'))
}

// ===== Douyin candidate processing =====

function douyinAwemeIdFromText(value?: string) {
  const text = String(value || '')
  const direct = /(?:aweme_id|awemeId|item_id|itemId|group_id|groupId|modal_id|modalId)[^0-9]{0,24}(\d{8,})/.exec(text)
  if (direct) return direct[1]
  const videoPath = /\/(?:share\/)?video\/(\d{8,})/.exec(text)
  if (videoPath) return videoPath[1]
  const query = /[?&](?:aweme_id|item_id|modal_id)=(\d{8,})/.exec(text)
  return query?.[1] || ''
}

function douyinAwemeIdFromPageUrl() {
  return douyinAwemeIdFromText(window.location.href)
}

function douyinVideoContainer(video?: HTMLVideoElement | null) {
  if (!video) return null
  const videoRect = video.getBoundingClientRect()
  let node: HTMLElement | null = video.parentElement
  let fallback: HTMLElement | null = video.parentElement

  for (let depth = 0; node && depth < 8; depth += 1) {
    if (node === document.body || node === document.documentElement) break
    const rect = node.getBoundingClientRect()
    const text = (node.innerText || '').replace(/\s+/g, ' ').trim()
    if (rect.width >= videoRect.width * 0.8 && rect.height >= videoRect.height * 0.8) {
      fallback = node
    }
    if (
      text.length >= 6
      && rect.width >= MIN_VIDEO_WIDTH
      && rect.height >= MIN_VIDEO_HEIGHT
      && rect.height <= window.innerHeight * 1.65
    ) {
      return node
    }
    node = node.parentElement
  }

  return fallback
}

function douyinAwemeIdFromVideo(video?: HTMLVideoElement | null) {
  const fromPage = douyinAwemeIdFromPageUrl()
  if (fromPage) return fromPage

  const container = douyinVideoContainer(video)
  if (!container) return ''

  const anchors = [...container.querySelectorAll<HTMLAnchorElement>('a[href]')].slice(0, 40)
  for (const anchor of anchors) {
    const id = douyinAwemeIdFromText(anchor.href)
    if (id) return id
  }

  const elements = [container, ...container.querySelectorAll<HTMLElement>('*')].slice(0, 80)
  for (const element of elements) {
    for (const attr of [...element.attributes]) {
      const id = douyinAwemeIdFromText(attr.value)
      if (id) return id
    }
  }

  return douyinAwemeIdFromText(container.innerHTML.slice(0, 24000))
}

function shortHash(value: string) {
  let hash = 2166136261
  for (let index = 0; index < value.length; index += 1) {
    hash ^= value.charCodeAt(index)
    hash = Math.imul(hash, 16777619)
  }
  return (hash >>> 0).toString(36)
}

function stableVideoUrlFromElement(video?: HTMLVideoElement | null) {
  const src = video?.currentSrc || video?.src || video?.querySelector<HTMLSourceElement>('source[src]')?.src || ''
  if (!src || src.startsWith('blob:')) return ''
  return contentStableMediaUrl(src)
}

const videoElementKeys = new WeakMap<HTMLVideoElement, string>()
let videoElementId = 0

function videoElementKey(video: HTMLVideoElement) {
  let key = videoElementKeys.get(video)
  if (!key) {
    videoElementId += 1
    key = `el:${videoElementId}`
    videoElementKeys.set(video, key)
  }
  return key
}

function douyinTitleKey(value?: string) {
  return String(value || '')
    .replace(/\.[a-z0-9]{2,5}$/i, '')
    .replace(/抖音[-_ ]?记录美好生活/gi, '')
    .replace(/\s*[-_|]\s*抖音(?:短视频)?\s*$/i, '')
    .replace(/[<>:"/\\|?*#@，。！？、；：,.!?;:\s]+/g, '')
    .trim()
    .toLowerCase()
    .slice(0, 80)
}

function douyinVisibleText(video?: HTMLVideoElement | null) {
  const text = douyinVideoContainer(video)?.innerText || ''
  return text.replace(/\s+/g, ' ').trim().slice(0, 240)
}

function isLikelyDouyinTitleLine(line: string) {
  return Boolean(
    line
    && !/^(推荐|精选|关注|朋友|我的|直播|搜索|首页|评论|分享|收藏|点赞|展开|收起|登录|打开App|打开 APP)$/i.test(line)
    && !/^@[^#，。！？,.!?]{1,32}$/.test(line)
    && !/^\d+(\.\d+)?[w万]?$/.test(line)
    && line.length >= 3
    && line.length <= 96
  )
}

function douyinVisibleTitle(video?: HTMLVideoElement | null) {
  const raw = douyinVideoContainer(video)?.innerText || ''
  const lines = raw
    .split(/\n+/)
    .map(line => cleanDouyinPageTitle(line))
    .filter(Boolean)
    .filter(isLikelyDouyinTitleLine)

  return lines.find(line => !line.startsWith('@')) || lines[0] || ''
}

function douyinVideoIdentity(video?: HTMLVideoElement | null) {
  const awemeId = douyinAwemeIdFromVideo(video)
  if (awemeId) return `aweme:${awemeId}`

  const src = stableVideoUrlFromElement(video)
  if (src) return `src:${shortHash(src)}`

  const poster = video?.poster || ''
  if (poster) return `poster:${shortHash(poster)}`

  const titleKey = douyinTitleKey(douyinVisibleText(video))
  if (titleKey) return `title:${shortHash(titleKey)}`

  return video ? videoElementKey(video) : ''
}

function currentDouyinPageKey() {
  const identity = douyinVideoIdentity(primaryVisibleVideo())
  return identity ? `${basePageKey()}#${identity}` : basePageKey()
}

function cleanDouyinPageTitle(value?: string) {
  const cleaned = String(value || '')
    .replace(/\s+/g, ' ')
    .replace(/https?:\/\/\S+/gi, '')
    .replace(/下载此视频/g, '')
    .replace(/复制此链接.*$/i, '')
    .replace(/打开抖音.*$/i, '')
    .replace(/抖音[-_ ]?记录美好生活/gi, '')
    .replace(/\s*[-_|]\s*抖音(?:短视频)?\s*$/i, '')
    .trim()
  if (!cleaned || /^douyin\s*[-_]\s*/i.test(cleaned) || /^抖音$/i.test(cleaned)) return ''
  return cleaned.length > 96 ? cleaned.slice(0, 96).trim() : cleaned
}

function douyinTitleFromSelectors(video?: HTMLVideoElement | null) {
  const roots = [douyinVideoContainer(video), document].filter(Boolean) as Array<Document | HTMLElement>
  const selectors = [
    '[data-e2e="browse-video-desc"]',
    '[data-e2e="feed-active-video-desc"]',
    '[data-e2e="video-desc"]',
    '[data-e2e="note-desc"]',
    '[data-e2e*="desc"]',
    'h1',
  ]
  const seen = new Set<string>()

  for (const root of roots) {
    for (const selector of selectors) {
      const elements = [...root.querySelectorAll<HTMLElement>(selector)].slice(0, 12)
      for (const element of elements) {
        const title = cleanDouyinPageTitle(element.innerText || element.textContent || '')
        if (!title || seen.has(title)) continue
        seen.add(title)
        if (isLikelyDouyinTitleLine(title)) return title
      }
    }
  }

  return ''
}

function douyinTitleFromPage(video?: HTMLVideoElement | null) {
  const metaTitle = document.querySelector<HTMLMetaElement>('meta[property="og:title"], meta[name="title"]')?.content
  const description = document.querySelector<HTMLMetaElement>('meta[name="description"], meta[property="og:description"]')?.content
  const visibleTitle = douyinVisibleTitle(video)
  const visibleText = cleanDouyinPageTitle(douyinVisibleText(video))
  const titles = [
    douyinTitleFromSelectors(video),
    visibleTitle,
    metaTitle,
    document.title,
    description,
    visibleText.length <= 48 ? visibleText : '',
  ].map(cleanDouyinPageTitle).filter(Boolean)

  return titles.find(isLikelyDouyinTitleLine) || titles[0] || ''
}

function douyinIdentityForVideo(video?: HTMLVideoElement) {
  const awemeId = douyinAwemeIdFromVideo(video)
  return {
    awemeId,
    pageKey: awemeId ? `${basePageKey()}#aweme:${awemeId}` : currentDouyinPageKey(),
    stableUrl: stableVideoUrlFromElement(video),
    titleKey: douyinTitleKey(douyinTitleFromPage(video) || douyinVisibleText(video)),
  }
}

function douyinCandidateMatchesVideo(candidate: Candidate, identity: ReturnType<typeof douyinIdentityForVideo>) {
  if (identity.awemeId && candidate.awemeId) return candidate.awemeId === identity.awemeId
  if (identity.pageKey && candidate.pageKey === identity.pageKey) return true
  if (identity.stableUrl && contentStableMediaUrl(candidate.url) === identity.stableUrl) return true
  if (identity.titleKey && candidate.titleKey && candidate.titleKey === identity.titleKey) return true

  const filenameKey = douyinTitleKey(candidate.filename)
  return Boolean(
    identity.titleKey
    && filenameKey.length >= 4
    && (identity.titleKey.includes(filenameKey) || filenameKey.includes(identity.titleKey))
  )
}

export function douyinCurrentFilename(video?: HTMLVideoElement) {
  const title = douyinTitleFromPage(video) || cleanDouyinPageTitle(douyinVisibleText(video))
  return title ? `${sanitizeFilename(title)}.mp4` : ''
}

function douyinApplyCurrentMetadata(video: HTMLVideoElement | undefined, items: Candidate[]) {
  const awemeId = douyinAwemeIdFromVideo(video)
  const pageKey = awemeId ? `${basePageKey()}#aweme:${awemeId}` : currentDouyinPageKey()
  const filename = douyinCurrentFilename(video)
  const titleKey = filename ? douyinTitleKey(filename) : douyinTitleKey(douyinTitleFromPage(video) || douyinVisibleText(video))
  return items.map(candidate => ({
    ...candidate,
    filename: filename && (
      candidate.captureSource === 'dom'
      || candidate.captureSource === 'network'
      || isGenericFilename(candidate.filename)
      || !candidate.titleKey
      || candidate.titleKey !== titleKey
    )
      ? filename
      : candidate.filename,
    awemeId: candidate.awemeId || awemeId,
    pageKey: candidate.pageKey || pageKey,
    titleKey: titleKey || candidate.titleKey,
  }))
}

function douyinCandidatesForVideo(video: HTMLVideoElement | undefined, items: Candidate[]) {
  const identity = douyinIdentityForVideo(video)
  const matched = items.filter(candidate => douyinCandidateMatchesVideo(candidate, identity))
  if (matched.length > 0) return douyinFinalizeCandidates(video, matched)

  const directDom = items.filter(candidate => candidate.captureSource === 'dom')
  const recentCutoff = Date.now() - 20000
  const recentNetwork = items.filter(candidate =>
    candidate.captureSource === 'network' && (candidate.capturedAt || 0) >= recentCutoff
  )
  const recentPlayer = items.filter(candidate =>
    candidate.captureSource === 'player' && (candidate.capturedAt || 0) >= Date.now() - 3000
  )
  const recentAwemeIds = new Set(recentPlayer.map(candidate => candidate.awemeId).filter(Boolean))
  const safeRecentPlayer = recentAwemeIds.size <= 1 ? recentPlayer : []
  const currentLike = mergeCandidateList([...directDom, ...safeRecentPlayer, ...recentNetwork])
  if (currentLike.length > 0) {
    return douyinFinalizeCandidates(video, currentLike)
  }

  return douyinFinalizeCandidates(video, [...items]
    .sort((a, b) => (b.capturedAt || 0) - (a.capturedAt || 0))
    .slice(0, 3))
}

function douyinAudioMimeType(extension: string) {
  switch (extension) {
    case 'mp3': return 'audio/mpeg'
    case 'aac': return 'audio/aac'
    case 'ogg': return 'audio/ogg'
    case 'opus': return 'audio/opus'
    case 'webm': return 'audio/webm'
    default: return 'audio/mp4'
  }
}

function replaceFilenameExtension(filename: string, extension: string) {
  const normalized = extension.replace(/^\./, '')
  const base = filename.replace(/\.[^.]+$/, '') || filename || 'audio'
  return `${base}.${normalized}`
}

function douyinLikelyAudioCandidate(candidate: Candidate, items: Candidate[]) {
  if (candidate.source !== 'douyin' && candidate.source !== 'video') return false
  if (candidateLooksAudioOnly(candidate)) return true
  if (candidate.captureSource === 'player' || candidate.captureSource === 'dom') return false
  if (candidate.qualityLabel || candidate.height) return false

  const size = candidate.contentLength || 0
  if (size <= 0) return false

  const referenceSize = Math.max(
    0,
    ...items
      .filter(item =>
        item !== candidate
        && (item.source === 'douyin' || item.source === 'video')
        && !String(item.mimeType || '').toLowerCase().startsWith('audio/')
        && !isLikelyAudioUrl(item.url)
        && (
          item.captureSource === 'player'
          || item.captureSource === 'dom'
          || Boolean(item.qualityLabel)
          || Boolean(item.height)
        )
      )
      .map(item => item.contentLength || 0),
  )

  return referenceSize > 0 && size * 1.8 <= referenceSize
}

function douyinNormalizeLikelyAudioCandidates(items: Candidate[]) {
  return items.map(candidate => {
    if (!douyinLikelyAudioCandidate(candidate, items)) return candidate
    const extension = 'mp3'
    return {
      ...candidate,
      mimeType: douyinAudioMimeType(extension),
      filename: replaceFilenameExtension(candidate.filename, extension),
      qualityLabel: '音频',
      container: extension,
      height: undefined,
      fps: undefined,
    }
  })
}

function douyinFinalizeCandidates(video: HTMLVideoElement | undefined, items: Candidate[]) {
  const normalized = douyinApplyCurrentMetadata(video, items).map(candidate => ({
    ...candidate,
    source: 'douyin',
  }))
  return douyinNormalizeLikelyAudioCandidates(normalized)
}

// ===== Main candidate selection =====

export function candidatesForVideo(video?: HTMLVideoElement) {
  const platform = detectPlatform()
  if (platform === 'youtube') {
    const pageCandidate = youtubePageCandidate()
    const items = [pageCandidate, ...getPlatformCandidates(), ...getCapturedCandidates(), ...getCandidates()]
      .filter(Boolean) as Candidate[]
    const merged = mergeCandidateList(items.filter(candidate =>
      !isLikelyAudioUrl(candidate.url) && !isUnusableCandidate(candidate, platform)
    ))
    return sortCandidateOptions(filterYoutubeCandidatesForCurrentPage(merged), platform)
  }

  const direct = video ? candidateFromVideo(video) : null
  const items = direct
    ? [direct, ...getPlatformCandidates(), ...getCapturedCandidates(), ...getCandidates()]
    : [...getPlatformCandidates(), ...getCapturedCandidates(), ...getCandidates()]
  const merged = mergeCandidateList(items.filter(candidate =>
    (!isLikelyAudioUrl(candidate.url) || platform === 'douyin') && !isUnusableCandidate(candidate, platform)
  ))
  if (platform === 'douyin') {
    return sortCandidateOptions(douyinCandidatesForVideo(video, merged), platform)
  }
  return sortCandidateOptions(merged, platform)
}

// ===== State accessors (set by content.ts) =====

let _getCandidates: () => Candidate[] = () => []
let _getCapturedCandidates: () => Candidate[] = () => []
let _getPlatformCandidates: () => Candidate[] = () => []

export function setStateAccessors(fns: {
  getCandidates: () => Candidate[]
  getCapturedCandidates: () => Candidate[]
  getPlatformCandidates: () => Candidate[]
}) {
  _getCandidates = fns.getCandidates
  _getCapturedCandidates = fns.getCapturedCandidates
  _getPlatformCandidates = fns.getPlatformCandidates
}

function getCandidates() { return _getCandidates() }
function getCapturedCandidates() { return _getCapturedCandidates() }
function getPlatformCandidates() { return _getPlatformCandidates() }

// ===== Visible video detection (needed by douyin identity) =====

export function primaryVisibleVideo() {
  return visibleVideos()
    .sort((a, b) => videoViewportScore(b) - videoViewportScore(a))[0] || null
}

function visibleVideos() {
  return [...document.querySelectorAll<HTMLVideoElement>('video')]
    .filter(video => {
      const rect = video.getBoundingClientRect()
      const visibleWidth = Math.min(rect.right, window.innerWidth) - Math.max(rect.left, 0)
      const visibleHeight = Math.min(rect.bottom, window.innerHeight) - Math.max(rect.top, 0)
      if (visibleWidth < MIN_VIDEO_WIDTH || visibleHeight < MIN_VIDEO_HEIGHT) return false
      const style = getComputedStyle(video)
      return style.visibility !== 'hidden' && style.display !== 'none'
    })
}

function videoViewportScore(video: HTMLVideoElement) {
  const rect = video.getBoundingClientRect()
  const visibleWidth = Math.max(0, Math.min(rect.right, window.innerWidth) - Math.max(rect.left, 0))
  const visibleHeight = Math.max(0, Math.min(rect.bottom, window.innerHeight) - Math.max(rect.top, 0))
  const visibleArea = visibleWidth * visibleHeight
  if (visibleArea <= 0) return -Infinity

  const visibleRatio = visibleArea / Math.max(1, rect.width * rect.height)
  const centerX = Math.max(0, Math.min(window.innerWidth, rect.left + rect.width / 2))
  const centerY = Math.max(0, Math.min(window.innerHeight, rect.top + rect.height / 2))
  const distance = Math.hypot(
    (centerX - window.innerWidth / 2) / Math.max(1, window.innerWidth),
    (centerY - window.innerHeight / 2) / Math.max(1, window.innerHeight),
  )
  const playingBonus = !video.paused && !video.ended ? visibleArea * 0.35 : 0
  return visibleArea * (1 + visibleRatio) + playingBonus - distance * visibleArea
}

// ===== Menu option utilities =====

// Reserve up to this many menu slots for standalone audio options so they are
// never fully crowded out by video formats when the menu hits MENU_OPTION_LIMIT.
const AUDIO_RESERVED_SLOTS = 2

export function formatBitrate(bitrate?: number) {
  if (!bitrate || bitrate <= 0) return ''
  return `${Math.round(bitrate / 1000)} kbps`
}

function trimMenuText(value: string, max = 42) {
  return value.length > max ? `${value.slice(0, max - 3)}...` : value
}

export function menuCandidatePrimaryLabel(candidate: Candidate, index: number) {
  if (isYoutubePageCandidate(candidate)) return '推荐'
  const raw = candidate.qualityLabel || ''
  const cleaned = raw.replace(/\s*play_\w+/gi, '').trim()
    || (candidate.height ? `${candidate.height}P` : '')
  return cleaned || String(index + 1)
}

/**
 * 清晰度标签拆成「胶囊文字」和「编码后缀」。
 *
 * bilibili 给的是 `1080p AV1` / `1080p HEVC`，整串塞进胶囊会被撑宽、和右侧文字挤在一起；
 * 胶囊只留分辨率，编码挪到规格行。
 */
export function menuCandidateQualityParts(candidate: Candidate, index: number): { label: string; codec: string } {
  const primary = menuCandidatePrimaryLabel(candidate, index)
  const match = /^(.*?)\s+(AV1|HEVC|H\.?26[45]|VP9|AVC)$/i.exec(primary)
  if (!match) return { label: primary, codec: '' }
  const codec = match[2].toUpperCase().replace(/^H(26[45])$/, 'H.$1')
  return { label: match[1], codec }
}

/** 规格行：帧率 · 编码 · 码率 · 容器。没有可用字段时返回空串（调用方不渲染这一行）。 */
export function menuCandidateSpecLabel(candidate: Candidate, codec = ''): string {
  const fps = candidate.fps && candidate.fps > 0 ? `${Math.round(candidate.fps)}fps` : ''
  const parts = [
    fps,
    codec,
    formatBitrate(candidate.bitrate),
    candidateExtension(candidate),
  ]
  return parts.filter(Boolean).join(' \u00b7 ')
}

/** 大小：`248.1 MB`；未知时返回空串。 */
export function menuCandidateSizeLabel(candidate: Candidate): string {
  return formatBytes(candidate.contentLength)
}

/**
 * 行内提醒：只有"确定缺少音轨的视频流"才提示，其余不占宽度。
 *
 * 直链平台（快手/TikTok 等）的流本身封装了音轨、也没有 audioUrl 字段，
 * 不能因为 audioUrl 为空就一律标"无音轨"；只对 DASH 类平台做这个判断。
 */
export function menuCandidateFlagsLabel(candidate: Candidate): string {
  if (candidateLooksAudioOnly(candidate)) return ''
  if (/\.mpd(\?|$)/i.test(candidate.url)) return '自动'
  const hasAudio = Boolean(candidate.audioUrl) || Boolean(candidate.formatSelector?.includes('+'))
  if (hasAudio) return ''
  const dashPlatform = candidate.source === 'bilibili' || candidate.source === 'youtube'
  return dashPlatform ? '\u65e0\u97f3\u8f68' : ''
}

export function menuCandidateTitleLabel(candidate: Candidate) {
  if (candidate.source === 'douyin') {
    const title = douyinCurrentFilename(primaryVisibleVideo() || undefined).replace(/\.[^.]+$/, '')
    if (title) return trimMenuText(title)
  }
  const title = candidate.filename.replace(/\.[^.]+$/, '') || document.title || 'video'
  return trimMenuText(title)
}

function isUnpairedManifestSegment(candidate: Candidate) {
  if (candidate.captureSource !== 'network' || candidate.audioUrl) return false
  if (candidate.source !== 'video' && candidate.source !== 'generic') return false
  if (candidate.height || candidate.qualityLabel) return false
  return /\.(m4s|ts)$/i.test(candidate.url.split('?')[0])
}

export function menuCandidateOptions(items: Candidate[]) {
  const platform = detectPlatform()
  let menuItems = platform === 'youtube' && items.some(candidate => !isYoutubePageCandidate(candidate))
    ? items.filter(candidate => !isYoutubePageCandidate(candidate))
    : items
  const platformFormats = platform === 'douyin'
    ? (() => {
      const videoFormats = menuItems.filter(candidate =>
        candidate.source === 'douyin'
        && candidate.captureSource === 'player'
        && (candidate.qualityLabel || candidate.height)
        && !candidateLooksAudioOnly(candidate)
      )
      const audioFormats = menuItems.filter(candidate =>
        candidate.source === 'douyin'
        && candidateLooksAudioOnly(candidate)
      )
      return videoFormats.length > 0 ? mergeCandidateList([...videoFormats, ...audioFormats]) : []
    })()
    : platform !== 'youtube'
      ? menuItems.filter(candidate => candidate.captureSource === 'player' && (candidate.qualityLabel || candidate.height))
      : []
  if (platformFormats.length > 0) menuItems = platformFormats
  // 有 HLS/DASH 清单时，网络层顺带抓到的 m4s/ts 片段不再作为独立选项展示；
  // 否则菜单里会出现一堆几秒钟的碎片，真正的清单反而被挤下去。
  if (menuItems.some(candidate => /\.(m3u8|mpd)(\?|$)/i.test(candidate.url))) {
    menuItems = menuItems.filter(candidate => !isUnpairedManifestSegment(candidate))
  }

  const seen = new Set<string>()
  const belowMinSize = (candidate: Candidate) => {
    const size = candidate.contentLength
    return !isYoutubePageCandidate(candidate) && typeof size === 'number' && size > 0 && size < 100_000
  }
  const menuKey = (candidate: Candidate) => {
    const quality = candidate.qualityLabel || candidate.height || ''
    const urlKey = quality ? '' : contentStableMediaUrl(candidate.url)
    return isYoutubePageCandidate(candidate)
      ? `youtube:page:${youtubePageUrl(candidate.url)}`
      : candidate.source === 'douyin'
        ? `${candidate.source}:${quality}:${urlKey}`
        : `${candidate.source}:${quality}:${candidateExtension(candidate)}:${Boolean(candidate.audioUrl)}:${urlKey}`
  }
  const dedupe = (list: Candidate[]) => {
    const out: Candidate[] = []
    for (const candidate of list) {
      if (belowMinSize(candidate)) continue
      const key = menuKey(candidate)
      if (seen.has(key)) continue
      seen.add(key)
      out.push(candidate)
    }
    return out
  }

  // Standalone 音频 options always score below every video format (video formats
  // carry audioUrl), and platforms like bilibili expose one entry per
  // resolution×codec — enough to fill all MENU_OPTION_LIMIT slots and push the
  // audio option off the menu. Reserve a few slots so the best audio option(s)
  // always survive the cap; video is still listed first, audio last.
  const audioOptions = dedupe(menuItems.filter(candidateLooksAudioOnly))
  const videoOptions = dedupe(menuItems.filter(candidate => !candidateLooksAudioOnly(candidate)))
  const reservedAudio = Math.min(audioOptions.length, AUDIO_RESERVED_SLOTS)
  const videoOut = videoOptions.slice(0, Math.max(0, MENU_OPTION_LIMIT - reservedAudio))
  const audioOut = audioOptions.slice(0, MENU_OPTION_LIMIT - videoOut.length)
  const result = [...videoOut, ...audioOut]
  return result.length > 0 ? result : menuItems.slice(0, MENU_OPTION_LIMIT)
}
