interface Candidate {
  url: string
  filename: string
  mimeType: string
  source: string
  audioUrl?: string
  requestHeaders?: Record<string, string>
  audioRequestHeaders?: Record<string, string>
  pageUrl?: string
  referer?: string
  height?: number
  fps?: number
  bitrate?: number
  qualityLabel?: string
  contentLength?: number
  itag?: number | string
  container?: string
  formatSelector?: string
  captureSource?: string
}

interface PlatformFormat {
  url?: string
  audioUrl?: string
  mimeType?: string
  qualityLabel?: string
  height?: number
  width?: number
  fps?: number
  bandwidth?: number
  bitrate?: number
  contentLength?: number
  format?: string
  itag?: number | string
  formatSelector?: string
}

interface PlatformVideoDetail {
  platform?: string
  title?: string
  url?: string
  audioUrl?: string
  formats?: PlatformFormat[]
}

const BUTTON_CLASS = 'video-tool-download-button'
const MENU_CLASS = 'video-tool-candidate-menu'
const MIN_VIDEO_WIDTH = 180
const MIN_VIDEO_HEIGHT = 120
const MENU_OPTION_LIMIT = 10

let candidates: Candidate[] = []
let capturedCandidates: Candidate[] = []
let platformCandidates: Candidate[] = []
let refreshTimer: number | null = null
let periodicTimer: number | null = null
let scrollFrame: number | null = null
let fastScanTimer: number | null = null
let mutationObserver: MutationObserver | null = null
let activeMenu: HTMLIFrameElement | null = null
let activeMenuInteractionUntil = 0
let contextAlive = true
let extensionEnabled = true
let lastPageKey = ''
const videoButtons = new WeakMap<HTMLVideoElement, HTMLButtonElement>()

function detectPlatform(): string {
  const host = window.location.hostname
  if (host.includes('youtube.com') || host.includes('youtu.be')) return 'youtube'
  if (host.includes('bilibili.com')) return 'bilibili'
  if (host.includes('douyin.com')) return 'douyin'
  if (host.includes('xiaohongshu.com')) return 'xiaohongshu'
  return 'generic'
}

function youtubePageUrlFrom(value?: string) {
  if (!value) return ''
  try {
    const parsed = new URL(value)
    const host = parsed.hostname.replace(/^www\./, '')
    if (host === 'youtu.be') {
      const id = parsed.pathname.split('/').filter(Boolean)[0]
      return id ? `https://youtu.be/${id}` : ''
    }
    if (!host.endsWith('youtube.com')) return ''
    if (parsed.pathname === '/watch') {
      const id = parsed.searchParams.get('v')
      return id ? `https://www.youtube.com/watch?v=${id}` : ''
    }
    const match = /^\/(shorts|live|embed)\/([\w-]{6,})/.exec(parsed.pathname)
    if (match) return `https://www.youtube.com/${match[1]}/${match[2]}`
  } catch {
    // fall through
  }
  return ''
}

function currentYouTubePageUrl() {
  const canonical = document.querySelector<HTMLLinkElement>('link[rel="canonical"]')?.href
  return youtubePageUrlFrom(canonical) || youtubePageUrlFrom(window.location.href)
}

function youtubePageCandidate(): Candidate | null {
  const pageUrl = currentYouTubePageUrl()
  if (!pageUrl) return null
  return {
    url: pageUrl,
    filename: filenameFromPage('youtube'),
    mimeType: 'text/html',
    source: 'youtube',
    pageUrl,
    referer: pageUrl,
    qualityLabel: '\u6700\u4f73',
    captureSource: 'page',
  }
}

function currentPageKey() {
  if (detectPlatform() === 'youtube') {
    return currentYouTubePageUrl() || window.location.href
  }
  return window.location.href.split('#')[0]
}

function ensurePageStateCurrent() {
  const pageKey = currentPageKey()
  if (!lastPageKey) {
    lastPageKey = pageKey
    return
  }
  if (pageKey === lastPageKey) return

  lastPageKey = pageKey
  candidates = []
  capturedCandidates = []
  platformCandidates = []
  removeAllButtons()
  void safeSendMessage({ type: 'PAGE_CHANGED', pageUrl: pageKey })
}

function uniqueCandidates(items: Candidate[]) {
  const seen = new Set<string>()
  return items.filter(candidate => {
    if (seen.has(candidate.url)) return false
    seen.add(candidate.url)
    return true
  })
}

function detectGeneric(): Candidate[] {
  const items: Candidate[] = []
  const dlExtensions = ['.mp4', '.mkv', '.mp3', '.zip', '.pdf', '.m3u8', '.mpd', '.webm']

  document.querySelectorAll<HTMLSourceElement>('video > source').forEach(source => {
    if (!source.src) return
    items.push({
      url: source.src,
      filename: source.src.split('/').pop() || 'video.mp4',
      mimeType: source.type || 'video/mp4',
      source: 'video',
    })
  })

  document.querySelectorAll<HTMLVideoElement>('video[src]').forEach(video => {
    if (!video.src) return
    items.push({
      url: video.src,
      filename: video.src.split('/').pop() || 'video.mp4',
      mimeType: 'video/mp4',
      source: 'video',
    })
  })

  document.querySelectorAll<HTMLAnchorElement>('a[href]').forEach(anchor => {
    const href = anchor.href.split('?')[0].toLowerCase()
    const ext = `.${href.split('.').pop() || ''}`
    if (!dlExtensions.includes(ext)) return
    items.push({
      url: anchor.href,
      filename: anchor.download || anchor.href.split('/').pop() || 'download',
      mimeType: 'application/octet-stream',
      source: 'link',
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
    items.push({
      url: window.location.href,
      filename: `${title}.mp4`,
      mimeType: 'text/html',
      source: 'bilibili',
    })
  }

  if (video?.src) {
    items.push({
      url: video.src,
      filename: `${title}.mp4`,
      mimeType: 'video/mp4',
      source: 'bilibili',
    })
  }

  const aidMatch = /aid=(\d+)/.exec(document.documentElement.innerHTML)
  const bvidMatch = /bvid["']:\s*["'](BV[\w]+)["']/.exec(document.documentElement.innerHTML)
  if (aidMatch || bvidMatch) {
    const pageUrl = window.location.href.replace(/\?.*$/, '') + (bvidMatch ? `?bvid=${bvidMatch[1]}` : `?aid=${aidMatch![1]}`)
    items.push({
      url: pageUrl,
      filename: `${title}.mp4`,
      mimeType: 'video/mp4',
      source: 'bilibili',
    })
  }

  return uniqueCandidates(items)
}

function detectDouyin(): Candidate[] {
  const items: Candidate[] = []
  const video = document.querySelector<HTMLVideoElement>('video')
  const filename = filenameFromPage('douyin')

  if (video?.src) {
    items.push({
      url: video.src,
      filename,
      mimeType: 'video/mp4',
      source: 'douyin',
    })
  }

  const awemeMatch = /aweme_id["']:\s*["'](\d+)["']/.exec(document.documentElement.innerHTML)
  if (awemeMatch) {
    items.push({
      url: window.location.href,
      filename,
      mimeType: 'video/mp4',
      source: 'douyin',
    })
  }

  return uniqueCandidates(items)
}

function detectXiaohongshu(): Candidate[] {
  const items: Candidate[] = []
  const video = document.querySelector<HTMLVideoElement>('video')

  if (video?.src) {
    items.push({
      url: video.src,
      filename: `xiaohongshu_${Date.now()}.mp4`,
      mimeType: 'video/mp4',
      source: 'xiaohongshu',
    })
  }

  return uniqueCandidates(items)
}

function extractUrlsFromText(text: string) {
  const urls = new Set<string>()
  const normalized = text
    .replace(/\\u002F/g, '/')
    .replace(/\\u0026/g, '&')
    .replace(/\\\//g, '/')
  const re = /https?:\/\/[^"'<>\s\\]+/g
  let match: RegExpExecArray | null
  while ((match = re.exec(normalized))) {
    urls.add(decodeEscapedUrl(match[0]))
  }
  return [...urls]
}

function decodeEscapedUrl(value: string) {
  return value
    .replace(/\\u002F/g, '/')
    .replace(/\\u0026/g, '&')
    .replace(/\\\//g, '/')
    .replace(/&amp;/g, '&')
}

function detectCandidates(): Candidate[] {
  switch (detectPlatform()) {
    case 'youtube':
      return detectYouTube()
    case 'bilibili':
      return detectBilibili()
    case 'douyin':
      return detectDouyin()
    case 'xiaohongshu':
      return detectXiaohongshu()
    default:
      return detectGeneric()
  }
}

function candidatesFromPlatformDetail(detail: PlatformVideoDetail): Candidate[] {
  const platform = detail.platform || detectPlatform()
  const title = sanitizeFilename(detail.title || document.title || `${platform}_${Date.now()}`)
  const formats = Array.isArray(detail.formats) ? detail.formats : []

  if (platform === 'youtube') {
    const pageCandidate = youtubePageCandidate()
    const formatCandidates = formats
      .filter(youtubePlatformFormatUsable)
      .filter(format => !isLikelyAudioUrl(format.url || ''))
      .map(format => ({
        url: format.url || youtubeSyntheticFormatUrl(format),
        filename: `${title}.${youtubeOutputExtension(format)}`,
        mimeType: format.mimeType || 'video/mp4',
        source: platform,
        audioUrl: format.audioUrl || detail.audioUrl,
        pageUrl: currentYouTubePageUrl() || window.location.href,
        referer: currentYouTubePageUrl() || window.location.href,
        height: format.height || 0,
        fps: format.fps || 0,
        bitrate: format.bandwidth || format.bitrate || 0,
        contentLength: format.contentLength || 0,
        qualityLabel: format.qualityLabel,
        itag: format.itag,
        container: format.format,
        formatSelector: format.formatSelector || youtubeFormatSelector(format),
        captureSource: 'player',
      }))
    return sortCandidateOptions(
      mergeCandidateList([pageCandidate, ...formatCandidates].filter(Boolean) as Candidate[]),
      platform,
    )
  }

  if (formats.length > 0) {
    return formats
      .filter(format => Boolean(format?.url))
      .filter(format => !isLikelyAudioUrl(format.url || ''))
      .map(format => ({
        url: format.url!,
        filename: `${title}.mp4`,
        mimeType: format.mimeType || 'video/mp4',
        source: platform,
        audioUrl: format.audioUrl || detail.audioUrl,
        pageUrl: window.location.href,
        referer: window.location.href,
        height: format.height || 0,
        fps: format.fps || 0,
        bitrate: format.bandwidth || format.bitrate || 0,
        contentLength: trustedContentLength(format.contentLength),
        qualityLabel: normalizedQualityLabel(format.qualityLabel, format.height),
        container: format.format,
        captureSource: 'player',
      }))
  }

  if (detail.url && !isLikelyAudioUrl(detail.url)) {
    return [{
      url: detail.url,
      filename: `${title}.mp4`,
      mimeType: 'video/mp4',
      source: platform,
      audioUrl: detail.audioUrl,
      pageUrl: window.location.href,
      referer: window.location.href,
      captureSource: 'player',
    }]
  }

  return []
}

function mergeCandidateList(items: Candidate[]) {
  const byKey = new Map<string, Candidate>()
  for (const candidate of items) {
    addCandidateToMap(byKey, candidate)
  }
  return [...byKey.values()]
}

function addCandidateToMap(byKey: Map<string, Candidate>, candidate: Candidate) {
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
  }
}

function chooseContentRequestHeaders(existing: Candidate, incoming: Candidate) {
  if (incoming.captureSource === 'network' && incoming.requestHeaders) return incoming.requestHeaders
  return existing.requestHeaders || incoming.requestHeaders
}

function chooseContentCandidateUrl(existing: Candidate, incoming: Candidate) {
  if (incoming.captureSource === 'network') return incoming.url
  if (isSyntheticYoutubeFormatUrl(existing.url) && !isSyntheticYoutubeFormatUrl(incoming.url)) return incoming.url
  if (contentCaptureSourceRank(incoming.captureSource) >= contentCaptureSourceRank(existing.captureSource)) {
    return incoming.url
  }
  return existing.url
}

function trustedContentLength(value?: number) {
  const parsed = Number(value || 0)
  return Number.isFinite(parsed) && parsed >= 100_000 && parsed <= 200 * 1024 * 1024 * 1024 ? parsed : undefined
}

function chooseContentLength(existing: Candidate, incoming: Candidate) {
  const current = trustedContentLength(existing.contentLength)
  const next = trustedContentLength(incoming.contentLength)
  if (!next) return current
  if (!current) return next
  if (incoming.captureSource === 'player' && existing.captureSource !== 'player') return next
  if (existing.captureSource === 'player' && incoming.captureSource !== 'player') return current
  return Math.max(current, next)
}

function normalizedQualityLabel(label?: string, height?: number) {
  const cleaned = String(label || '').trim()
  const numericHeight = Number(height || 0)
  if (/^\d+\s*p$/i.test(cleaned)) return cleaned.replace(/\s+/g, '').toLowerCase()
  if (/^\d+\s*P\b/.test(cleaned)) return cleaned.replace(/^(\d+)\s*P/, '$1p')
  if (cleaned) return cleaned
  return numericHeight > 0 ? `${numericHeight}p` : undefined
}

function contentCandidateKey(candidate: Candidate) {
  if (candidate.source === 'youtube' && youtubePageUrlFrom(candidate.url)) {
    return `youtube:page:${youtubePageUrlFrom(candidate.url)}`
  }
  if (candidate.source === 'youtube' && candidate.formatSelector) {
    const quality = candidate.qualityLabel || candidate.height || candidate.itag || candidate.formatSelector
    return `youtube:format:${candidateExtension(candidate)}:${quality}`
  }
  if (candidate.source === 'youtube' && isYoutubeMediaCandidateUrl(candidate.url)) {
    const details = contentYoutubeMediaDetails(candidate.url)
    const quality = candidate.height || candidate.qualityLabel || details.itag || contentStableMediaUrl(candidate.url)
    return `youtube:${contentYoutubeContainer(candidate.url, details.mime)}:${quality}`
  }
  return `${candidate.source}:${contentStableMediaUrl(candidate.url)}`
}

function contentStableMediaUrl(url: string) {
  if (!isYoutubeMediaCandidateUrl(url)) return url
  try {
    const parsed = new URL(url)
    for (const key of ['range', 'rn', 'rbuf', 'alr', 'cpn']) {
      parsed.searchParams.delete(key)
    }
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

function isYoutubeMediaCandidateUrl(url: string) {
  const lower = url.toLowerCase()
  return lower.includes('googlevideo.com') || lower.includes('youtube.com/videoplayback')
}

function isSyntheticYoutubeFormatUrl(url: string) {
  return url.startsWith('video-tool://youtube-format/')
}

function contentYoutubeContainer(url: string, mime?: string) {
  const lower = `${url} ${mime || ''}`.toLowerCase()
  if (lower.includes('webm')) return 'webm'
  return 'mp4'
}

function contentCaptureSourceRank(value?: string) {
  switch (value) {
    case 'network':
      return 4
    case 'player':
      return 3
    case 'dom':
      return 2
    default:
      return 1
  }
}

function chooseContentCaptureSource(current?: string, next?: string) {
  return contentCaptureSourceRank(next) > contentCaptureSourceRank(current) ? next : current
}

function chooseFilename(current: Candidate, next: Candidate) {
  const nextHasPlatformMetadata = Boolean(next.qualityLabel || next.height || next.bitrate || next.audioUrl)
  if (nextHasPlatformMetadata && !isGenericFilename(next.filename)) return next.filename
  if (isGenericFilename(current.filename) && !isGenericFilename(next.filename)) return next.filename
  return current.filename || next.filename || filenameFromPage(detectPlatform())
}

function isGenericFilename(filename?: string) {
  const lower = (filename || '').toLowerCase()
  return !lower
    || /^video(\.\w+)?$/.test(lower)
    || /^(douyin|bilibili|xiaohongshu|youtube|video)_\d+\.\w+$/.test(lower)
    || /\.(m4s|m4a)(\?|$)/.test(lower)
    || (filename || '').includes('抖音-记录美好生活')
}

function isLikelyAudioUrl(url: string) {
  const lower = url.toLowerCase()
  return /\.(m4a|mp3|aac|ogg)(\?|$)/.test(lower)
    || lower.includes('mime=audio')
    || lower.includes('mime_type=audio')
    || /\/audio[/?&._-]/i.test(url)
    || /[?&]audio=/i.test(url)
    || lower.includes('audioonly')
}

function isLikelyStaticAssetUrl(url: string) {
  return /\.(css|js|json|png|jpe?g|gif|webp|avif|svg|ico|woff2?|ttf|otf)(\?|$)/i.test(url.toLowerCase())
}

function isNonVideoMimeType(mimeType?: string) {
  const lower = String(mimeType || '').toLowerCase()
  if (!lower) return false
  return lower.startsWith('text/')
    || lower.startsWith('image/')
    || lower.startsWith('font/')
    || lower.includes('javascript')
    || lower.includes('json')
    || lower.includes('css')
    || lower.includes('html')
    || lower.includes('xml')
}

function isLikelyPlatformMediaUrl(url: string, platform: string) {
  const lower = url.toLowerCase()
  if (/\.(mp4|m4v|m4s|webm|m3u8|mpd)(\?|$)/i.test(lower)) return true
  if (lower.includes('mime=video')) return true
  if (platform === 'bilibili') return lower.includes('bilivideo.com')
  if (platform === 'douyin') return lower.includes('douyinvod.com') || lower.includes('douyin.com/obj/')
  if (platform === 'xiaohongshu') {
    return lower.includes('sns-video') || (lower.includes('xhscdn') && lower.includes('video'))
  }
  return false
}

function sanitizeFilename(value: string) {
  const cleaned = value.trim().replace(/[<>:"/\\|?*]/g, '_')
  return cleaned.length > 0 ? cleaned : 'video.mp4'
}

function filenameFromPage(prefix: string) {
  const title = document.title
    .replace(/\s*[-_]\s*(哔哩哔哩|bilibili|YouTube|抖音|小红书).*$/i, '')
    .trim()
  return `${sanitizeFilename(title || `${prefix}_${Date.now()}`)}.mp4`
}

function candidateFromVideo(video: HTMLVideoElement): Candidate | null {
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

async function loadCapturedCandidates() {
  try {
    const response = await safeSendMessage<{ candidates?: Candidate[] }>({ type: 'GET_TAB_CANDIDATES' })
    capturedCandidates = Array.isArray(response?.candidates) ? response.candidates as Candidate[] : []
  } catch {
    capturedCandidates = []
  }
}

async function safeSendMessage<T = unknown>(message: unknown): Promise<T | null> {
  if (!contextAlive) return null

  try {
    if (!chrome?.runtime?.id) {
      invalidateContext()
      return null
    }

    return await chrome.runtime.sendMessage(message) as T
  } catch (error) {
    const text = String(error)
    if (text.includes('Extension context invalidated') || text.includes('message port closed')) {
      invalidateContext()
    }
    return null
  }
}

function invalidateContext() {
  contextAlive = false
  teardown()
}

function setExtensionEnabled(enabled: boolean) {
  extensionEnabled = enabled
  if (!enabled) {
    teardown()
  } else {
    contextAlive = true
    startObservers()
    scheduleRefresh(0)
  }
}

window.addEventListener('__video_tool_platform_video', (event) => {
  const detail = (event as CustomEvent<PlatformVideoDetail>).detail
  handlePlatformDetail(detail)
})

window.addEventListener('message', (event) => {
  if (event.source !== window) return
  if (event.data?.source !== 'video-tool-platform-video') return
  handlePlatformDetail(event.data.detail)
})

function handlePlatformDetail(detail?: PlatformVideoDetail) {
  if (!detail) return

  platformCandidates = mergeCandidateList([
    ...platformCandidates,
    ...candidatesFromPlatformDetail(detail),
  ])
  scheduleRefresh()
}

function bestCandidate(video?: HTMLVideoElement) {
  return candidatesForVideo(video)[0] || null
}

function candidatesForVideo(video?: HTMLVideoElement) {
  const platform = detectPlatform()
  if (platform === 'youtube') {
    const pageCandidate = youtubePageCandidate()
    const items = [pageCandidate, ...platformCandidates, ...capturedCandidates, ...candidates]
      .filter(Boolean) as Candidate[]
    const merged = mergeCandidateList(items.filter(candidate =>
      !isLikelyAudioUrl(candidate.url) && !isUnusableCandidate(candidate, platform)
    ))
    return sortCandidateOptions(merged, platform)
  }

  const direct = video ? candidateFromVideo(video) : null
  const items = direct
    ? [direct, ...platformCandidates, ...capturedCandidates, ...candidates]
    : [...platformCandidates, ...capturedCandidates, ...candidates]
  const merged = mergeCandidateList(items.filter(candidate =>
    !isLikelyAudioUrl(candidate.url) && !isUnusableCandidate(candidate, platform)
  ))
  return sortCandidateOptions(merged, platform)
}

function isUnusableCandidate(candidate: Candidate, platform: string) {
  const lower = candidate.url.toLowerCase()
  if (platform === 'youtube') {
    if (youtubePageUrlFrom(candidate.url)) return false
    if (candidate.formatSelector) return false
    const sourceIsUsable = candidate.captureSource === 'network' || candidate.captureSource === 'player'
    return !sourceIsUsable
      || lower.includes('youtube.com/watch')
      || lower.includes('youtu.be/')
      || !isYoutubeMediaCandidateUrl(candidate.url)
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
  if (lower.startsWith('blob:')) score -= 500

  if (platform === 'bilibili') {
    if (/bilibili\.com\/(video|bangumi)\//.test(lower)) score += 140
    if (lower.includes('bilivideo.com') && !candidate.audioUrl) score -= 80
  }

  if (platform === 'xiaohongshu') {
    if (lower.includes('xhscdn') || lower.includes('sns-video')) score += 140
    if (lower.includes('xiaohongshu.com/explore/')) score += 30
  }

  if (platform === 'youtube') {
    if (lower.includes('googlevideo.com') && candidate.audioUrl) score += 220
    if (lower.includes('youtube.com/watch') || lower.includes('youtu.be/')) score -= 420
  }

  return score
}

function sortCandidateOptions(items: Candidate[], platform: string) {
  const sorted = [...items].sort((a, b) => candidateScore(b, platform) - candidateScore(a, platform))
  if (platform !== 'youtube') return sorted

  const page = sorted.filter(isYoutubePageCandidate).slice(0, 1)
  const media = sorted.filter(candidate => !isYoutubePageCandidate(candidate))
  return [...page, ...media]
}

function formatBytes(bytes?: number) {
  if (!bytes || bytes <= 0) return ''
  const units = ['B', 'KB', 'MB', 'GB']
  let value = bytes
  let index = 0
  while (value >= 1024 && index < units.length - 1) {
    value /= 1024
    index += 1
  }
  return `${value >= 10 || index === 0 ? value.toFixed(0) : value.toFixed(1)} ${units[index]}`
}

function formatBitrate(bitrate?: number) {
  if (!bitrate || bitrate <= 0) return ''
  return `${Math.round(bitrate / 1000)} kbps`
}

function youtubeOutputExtension(format: PlatformFormat) {
  const haystack = `${format.url || ''} ${format.audioUrl || ''} ${format.mimeType || ''} ${format.format || ''}`.toLowerCase()
  if (haystack.includes('webm')) return format.audioUrl ? 'mkv' : 'webm'
  return 'mp4'
}

function youtubePlatformFormatUsable(format?: PlatformFormat) {
  if (!format) return false
  return Boolean(format.url || format.itag || format.height || format.qualityLabel || format.formatSelector)
}

function youtubeSyntheticFormatUrl(format: PlatformFormat) {
  const key = [
    format.itag || '',
    format.height || '',
    format.qualityLabel || '',
    format.format || '',
    format.mimeType || '',
  ].join('-')
  return `video-tool://youtube-format/${encodeURIComponent(key || 'unknown')}`
}

function youtubeFormatSelector(format: PlatformFormat) {
  const height = Number(format.height || 0)
  const itag = String(format.itag || '').trim()
  const mp4VideoAtHeight = height > 0 ? `bv*[height<=${height}][ext=mp4]` : 'bv*[ext=mp4]'
  const bestAtHeight = height > 0 ? `b[height<=${height}]` : 'b'
  const mp4Audio = 'ba[ext=m4a]/ba'
  if (itag) {
    return `${itag}+${mp4Audio}/${itag}/${mp4VideoAtHeight}+${mp4Audio}/${bestAtHeight}[ext=mp4]/${bestAtHeight}`
  }
  return `${mp4VideoAtHeight}+${mp4Audio}/${bestAtHeight}[ext=mp4]/${bestAtHeight}`
}

function youtubeItagFromUrl(url: string) {
  try {
    return new URL(url).searchParams.get('itag') || ''
  } catch {
    return ''
  }
}

function youtubeCandidateFormatSelector(candidate: Candidate) {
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

function candidateExtension(candidate: Candidate) {
  const lower = candidate.url.toLowerCase().split('?')[0]
  const haystack = `${candidate.url} ${candidate.audioUrl || ''} ${candidate.mimeType || ''} ${candidate.container || ''}`.toLowerCase()
  const match = /\.([a-z0-9]{2,5})$/i.exec(lower)
  if (candidate.audioUrl && haystack.includes('webm')) return 'MKV'
  if (candidate.audioUrl) return 'MP4'
  if (haystack.includes('webm')) return 'WEBM'
  if (match) return match[1].toUpperCase()
  if (candidate.mimeType.includes('mpegurl')) return 'M3U8'
  return 'MP4'
}

function shortenText(value: string, max = 42) {
  return value.length > max ? `${value.slice(0, max - 1)}…` : value
}

function candidatePrimaryLabel(candidate: Candidate, index: number) {
  const label = candidate.qualityLabel
    || (candidate.height ? `${candidate.height}P` : '')
    || `候选 ${index + 1}`
  return candidate.fps && candidate.fps > 30 && !/\d+\s*fps/i.test(label)
    ? `${label} ${Math.round(candidate.fps)}fps`
    : label
}

function candidateSecondaryLabel(candidate: Candidate) {
  return [
    formatBytes(candidate.contentLength),
    formatBitrate(candidate.bitrate),
    candidateExtension(candidate),
  ].filter(Boolean).join(' · ')
}

function candidateTitleLabel(candidate: Candidate) {
  return shortenText(candidate.filename.replace(/\.[^.]+$/, '') || document.title || 'video')
}

function isYoutubePageCandidate(candidate: Candidate) {
  return candidate.source === 'youtube' && Boolean(youtubePageUrlFrom(candidate.url))
}

function trimMenuText(value: string, max = 42) {
  return value.length > max ? `${value.slice(0, max - 3)}...` : value
}

function menuCandidatePrimaryLabel(candidate: Candidate, index: number) {
  if (isYoutubePageCandidate(candidate)) return '\u63a8\u8350'
  const label = candidate.qualityLabel
    || (candidate.height ? `${candidate.height}P` : '')
    || (index === 0 ? '\u63a8\u8350' : `\u9009\u9879 ${index + 1}`)
  return candidate.fps && candidate.fps > 30 && !/\d+\s*fps/i.test(label)
    ? `${label} ${Math.round(candidate.fps)}fps`
    : label
}

function menuCandidateSecondaryLabel(candidate: Candidate) {
  if (isYoutubePageCandidate(candidate)) {
    return 'yt-dlp \u81ea\u52a8\u9009\u62e9\u5e76\u5408\u5e76\u97f3\u9891'
  }
  const parts = [
    formatBytes(candidate.contentLength),
    formatBitrate(candidate.bitrate),
    candidateExtension(candidate),
    candidate.audioUrl ? '\u89c6\u9891+\u97f3\u9891' : '',
  ].filter(Boolean)
  return parts.length > 0 ? parts.join(' / ') : '\u6d4f\u89c8\u5668\u76f4\u94fe'
}

function menuCandidateTitleLabel(candidate: Candidate) {
  const title = candidate.filename.replace(/\.[^.]+$/, '') || document.title || 'video'
  return trimMenuText(title)
}

function menuCandidateOptions(items: Candidate[]) {
  const platform = detectPlatform()
  let menuItems = platform === 'youtube' && items.some(candidate => !isYoutubePageCandidate(candidate))
    ? items.filter(candidate => !isYoutubePageCandidate(candidate))
    : items
  const platformFormats = platform !== 'youtube'
    ? menuItems.filter(candidate => candidate.captureSource === 'player' && (candidate.qualityLabel || candidate.height))
    : []
  if (platformFormats.length > 0) menuItems = platformFormats
  const seen = new Set<string>()
  const result: Candidate[] = []
  for (const candidate of menuItems) {
    if (!isYoutubePageCandidate(candidate) && candidate.contentLength && candidate.contentLength < 100_000) continue
    const quality = candidate.qualityLabel || candidate.height || ''
    const urlKey = quality ? '' : contentStableMediaUrl(candidate.url)
    const key = isYoutubePageCandidate(candidate)
      ? `youtube:page:${youtubePageUrlFrom(candidate.url)}`
      : `${candidate.source}:${quality}:${candidateExtension(candidate)}:${Boolean(candidate.audioUrl)}:${urlKey}`
    if (seen.has(key)) continue
    seen.add(key)
    result.push(candidate)
    if (result.length >= MENU_OPTION_LIMIT) break
  }
  return result.length > 0 ? result : menuItems.slice(0, MENU_OPTION_LIMIT)
}

function closeCandidateMenu() {
  activeMenu?.remove()
  activeMenu = null
  activeMenuInteractionUntil = 0
  document.removeEventListener('pointerdown', closeCandidateMenuOnOutside, true)
}

function closeCandidateMenuOnOutside(event: PointerEvent) {
  if (!activeMenu) return
  const target = event.target as Node | null
  if (target && activeMenu.contains(target)) return
  closeCandidateMenu()
}

function sendDownloadCandidate(candidate: Candidate) {
  closeCandidateMenu()
  void safeSendMessage({
    type: 'DOWNLOAD_NOW',
    url: effectiveDownloadUrl(candidate),
    filename: candidate.filename,
    platform: candidate.source,
    audioUrl: candidate.audioUrl,
    requestHeaders: candidate.requestHeaders,
    audioRequestHeaders: candidate.audioRequestHeaders,
    pageUrl: effectivePageUrl(candidate),
    referer: effectivePageUrl(candidate),
    formatSelector: candidate.formatSelector || youtubeCandidateFormatSelector(candidate),
    contentLength: candidate.contentLength,
  })
}

function effectiveDownloadUrl(candidate: Candidate) {
  if (candidate.source === 'youtube') {
    return effectivePageUrl(candidate)
  }
  return candidate.url
}

function effectivePageUrl(candidate: Candidate) {
  if (candidate.source === 'youtube') {
    return youtubePageUrlFrom(candidate.pageUrl)
      || youtubePageUrlFrom(candidate.url)
      || currentYouTubePageUrl()
      || window.location.href
  }
  return candidate.pageUrl || window.location.href
}

function markActiveMenuInteraction(event: Event) {
  activeMenuInteractionUntil = Date.now() + 650
  event.stopPropagation()
}

function showCandidateMenu(button: HTMLButtonElement, options: Candidate[]) {
  closeCandidateMenu()

  const visibleOptions = menuCandidateOptions(options)
  const menu = document.createElement('iframe')
  menu.className = MENU_CLASS
  menu.title = 'Video Tool download choices'
  menu.style.cssText = `
    position: fixed;
    z-index: 2147483647;
    width: 314px;
    height: ${Math.min(360, Math.max(58, visibleOptions.length * 50 + 12))}px;
    border: 0;
    border-radius: 6px;
    box-shadow: 0 18px 38px rgba(0, 0, 0, 0.24);
    background: transparent;
    pointer-events: auto;
  `
  const renderMenu = () => {
    const doc = menu.contentDocument
    if (!doc?.body || doc.body.dataset.videoToolRendered === '1') return
    doc.body.dataset.videoToolRendered = '1'

    doc.body.style.cssText = `
      margin: 0;
      padding: 6px;
      height: 100%;
      max-height: 100%;
      overflow-y: auto;
      overscroll-behavior: contain;
      color: #111827;
      background: rgba(255, 255, 255, 0.98);
      border: 1px solid rgba(17, 24, 39, 0.14);
      border-radius: 6px;
      box-sizing: border-box;
      font: 12px/1.35 "Microsoft YaHei UI", "Segoe UI", sans-serif;
    `
    doc.documentElement.style.cssText = 'margin: 0; height: 100%; overflow: hidden;'
    doc.body.addEventListener('wheel', markActiveMenuInteraction, { passive: true })
    doc.body.addEventListener('touchmove', markActiveMenuInteraction, { passive: true })

    visibleOptions.forEach((candidate, index) => {
      const item = doc.createElement('button')
      item.type = 'button'
      item.style.cssText = `
        display: grid;
        grid-template-columns: 76px minmax(0, 1fr);
        gap: 8px;
        width: 100%;
        min-height: 42px;
        padding: 7px 8px;
        border: 0;
        border-radius: 4px;
        color: #111827;
        background: transparent;
        cursor: pointer;
        text-align: left;
        letter-spacing: 0;
      `

      const quality = doc.createElement('span')
      quality.textContent = menuCandidatePrimaryLabel(candidate, index)
      quality.style.cssText = `
        align-self: center;
        min-width: 0;
        overflow: hidden;
        color: #dc2626;
        font-weight: 700;
        white-space: nowrap;
        text-overflow: ellipsis;
      `

      const detail = doc.createElement('span')
      detail.style.cssText = 'min-width: 0; display: grid; gap: 2px;'

      const title = doc.createElement('span')
      title.textContent = menuCandidateTitleLabel(candidate)
      title.style.cssText = 'overflow: hidden; color: #111827; font-weight: 600; white-space: nowrap; text-overflow: ellipsis;'

      const meta = doc.createElement('span')
      meta.textContent = menuCandidateSecondaryLabel(candidate)
      meta.style.cssText = 'overflow: hidden; color: #6b7280; white-space: nowrap; text-overflow: ellipsis;'

      detail.append(title, meta)
      item.append(quality, detail)
      item.addEventListener('mouseenter', () => {
        item.style.background = 'rgba(220, 38, 38, 0.08)'
      })
      item.addEventListener('mouseleave', () => {
        item.style.background = 'transparent'
      })
      item.addEventListener('click', event => {
        event.preventDefault()
        event.stopPropagation()
        sendDownloadCandidate(candidate)
      })
      doc.body.appendChild(item)
    })
  }
  menu.addEventListener('load', renderMenu)

  document.documentElement.appendChild(menu)
  activeMenu = menu

  const rect = button.getBoundingClientRect()
  const menuWidth = menu.offsetWidth || 314
  const menuHeight = menu.offsetHeight || Math.min(360, Math.max(58, visibleOptions.length * 50 + 12))
  menu.style.left = `${Math.max(8, Math.min(window.innerWidth - menuWidth - 8, rect.right - menuWidth))}px`
  menu.style.top = `${Math.max(8, Math.min(window.innerHeight - menuHeight - 8, rect.bottom + 6))}px`
  renderMenu()
  window.setTimeout(() => document.addEventListener('pointerdown', closeCandidateMenuOnOutside, true), 0)
}

function visibleVideos() {
  if (!extensionEnabled || !contextAlive) return []
  return [...document.querySelectorAll<HTMLVideoElement>('video')]
    .filter(video => {
      const rect = video.getBoundingClientRect()
      return rect.width >= MIN_VIDEO_WIDTH
        && rect.height >= MIN_VIDEO_HEIGHT
        && rect.bottom > 0
        && rect.right > 0
        && rect.top < window.innerHeight
        && rect.left < window.innerWidth
        && getComputedStyle(video).visibility !== 'hidden'
        && getComputedStyle(video).display !== 'none'
    })
}

function sendCandidates() {
  if (extensionEnabled) {
    void safeSendMessage({ type: 'DOWNLOAD_CANDIDATES', candidates })
  }
}

async function refreshCandidates() {
  if (!extensionEnabled || !contextAlive) return
  ensurePageStateCurrent()
  syncVideoButtons()
  await loadCapturedCandidates()
  if (!extensionEnabled || !contextAlive) return
  const detected = detectCandidates()
  const platform = detectPlatform()

  const byKey = new Map<string, Candidate>()

  for (const candidate of [...platformCandidates, ...capturedCandidates, ...detected]) {
    if (isLikelyAudioUrl(candidate.url)) continue
    if (isUnusableCandidate(candidate, platform)) continue
    addCandidateToMap(byKey, candidate)
  }

  if (platform !== 'youtube') {
    for (const video of visibleVideos()) {
      const candidate = candidateFromVideo(video)
      if (candidate && !isUnusableCandidate(candidate, platform)) addCandidateToMap(byKey, candidate)
    }
  }

  candidates = sortCandidateOptions([...byKey.values()], platform)
  sendCandidates()
  syncVideoButtons()
}

function createButton(video: HTMLVideoElement) {
  const button = document.createElement('button')
  button.className = BUTTON_CLASS
  button.type = 'button'
  button.textContent = '\u4e0b\u8f7d\u6b64\u89c6\u9891'
  button.title = '\u53d1\u9001\u5230 Video Tool \u4e0b\u8f7d'
  button.style.cssText = `
    position: fixed;
    z-index: 2147483647;
    display: none;
    height: 32px;
    padding: 0 12px;
    border: 1px solid rgba(255, 255, 255, 0.38);
    border-radius: 4px;
    color: #fff;
    background: rgba(217, 69, 38, 0.94);
    box-shadow: 0 8px 22px rgba(0, 0, 0, 0.28);
    cursor: pointer;
    font: 700 13px/32px "Microsoft YaHei UI", "Segoe UI", sans-serif;
    letter-spacing: 0;
  `
  button.addEventListener('mouseenter', () => {
    button.style.background = 'rgba(239, 92, 52, 0.98)'
  })
  button.addEventListener('mouseleave', () => {
    button.style.background = 'rgba(217, 69, 38, 0.94)'
  })
  button.addEventListener('click', event => {
    event.preventDefault()
    event.stopPropagation()
    void downloadVideo(video, button)
  })

  document.documentElement.appendChild(button)
  videoButtons.set(video, button)
  return button
}

async function downloadVideo(video: HTMLVideoElement, button: HTMLButtonElement) {
  if (!extensionEnabled || !contextAlive) return
  await refreshCandidates()
  const options = candidatesForVideo(video)
  if (options.length === 0) return
  if (options.length === 1) {
    sendDownloadCandidate(options[0])
    return
  }
  showCandidateMenu(button, options)
}

function positionButton(video: HTMLVideoElement, button: HTMLButtonElement) {
  const rect = video.getBoundingClientRect()
  if (
    rect.width < MIN_VIDEO_WIDTH
    || rect.height < MIN_VIDEO_HEIGHT
    || rect.bottom <= 0
    || rect.right <= 0
    || rect.top >= window.innerHeight
    || rect.left >= window.innerWidth
  ) {
    button.style.display = 'none'
    return
  }

  const buttonWidth = button.offsetWidth || 92
  button.style.display = 'block'
  button.style.left = `${Math.max(8, rect.right - buttonWidth - 12)}px`
  button.style.top = `${Math.max(8, rect.top + 12)}px`
}

function syncVideoButtons() {
  if (!extensionEnabled || !contextAlive) {
    removeAllButtons()
    return
  }
  ensurePageStateCurrent()
  if (detectPlatform() === 'youtube' && !currentYouTubePageUrl()) {
    removeAllButtons()
    return
  }
  const pageKey = currentPageKey()
  const targetVideo = primaryVisibleVideo()
  const activeVideos = new Set(targetVideo ? [targetVideo] : [])

  activeVideos.forEach(video => {
    let button = videoButtons.get(video)
    if (!button || !button.isConnected || button.dataset.videoToolPageKey !== pageKey) {
      button?.remove()
      videoButtons.delete(video)
      button = createButton(video)
    }
    button.dataset.videoToolPageKey = pageKey
    positionButton(video, button)
  })

  document.querySelectorAll<HTMLButtonElement>(`.${BUTTON_CLASS}`).forEach(button => {
    const stillOwned = [...activeVideos].some(video => videoButtons.get(video) === button)
    if (!stillOwned || button.dataset.videoToolPageKey !== pageKey) button.remove()
  })
}

function primaryVisibleVideo() {
  return visibleVideos()
    .sort((a, b) => {
      const aRect = a.getBoundingClientRect()
      const bRect = b.getBoundingClientRect()
      return (bRect.width * bRect.height) - (aRect.width * aRect.height)
    })[0] || null
}

function scheduleRefresh(delay = 350) {
  if (!extensionEnabled || !contextAlive) return
  if (refreshTimer !== null) window.clearTimeout(refreshTimer)
  refreshTimer = window.setTimeout(refreshCandidates, delay)
}

function scheduleButtonSync() {
  if (scrollFrame !== null) return
  scrollFrame = window.requestAnimationFrame(() => {
    scrollFrame = null
    syncVideoButtons()
  })
}

function eventTargetsActiveMenu(event?: Event) {
  if (!activeMenu || !event) return false
  const path = typeof event.composedPath === 'function' ? event.composedPath() : []
  return path.includes(activeMenu) || Boolean(event.target instanceof Node && activeMenu.contains(event.target))
}

function handleViewportChange(event?: Event) {
  if (event?.type === 'scroll') {
    if (activeMenu) {
      scheduleButtonSync()
      return
    }
    if (eventTargetsActiveMenu(event) || Date.now() < activeMenuInteractionUntil) return
  }
  closeCandidateMenu()
  scheduleButtonSync()
}

function handlePageNavigation() {
  ensurePageStateCurrent()
  scheduleButtonSync()
  scheduleRefresh(250)
}

function removeAllButtons() {
  closeCandidateMenu()
  document.querySelectorAll<HTMLButtonElement>(`.${BUTTON_CLASS}`).forEach(button => button.remove())
}

function teardown() {
  if (refreshTimer !== null) {
    window.clearTimeout(refreshTimer)
    refreshTimer = null
  }
  if (periodicTimer !== null) {
    window.clearInterval(periodicTimer)
    periodicTimer = null
  }
  if (fastScanTimer !== null) {
    window.clearInterval(fastScanTimer)
    fastScanTimer = null
  }
  if (scrollFrame !== null) {
    window.cancelAnimationFrame(scrollFrame)
    scrollFrame = null
  }
  mutationObserver?.disconnect()
  mutationObserver = null
  removeAllButtons()
}

function startObservers() {
  if (!extensionEnabled || !contextAlive) return
  syncVideoButtons()
  if (!mutationObserver && document.documentElement) {
    mutationObserver = new MutationObserver(() => {
      scheduleButtonSync()
      scheduleRefresh(700)
    })
    mutationObserver.observe(document.documentElement, {
      childList: true,
      subtree: true,
    })
  }
  if (periodicTimer === null) {
    periodicTimer = window.setInterval(() => {
      void refreshCandidates()
    }, detectPlatform() === 'xiaohongshu' ? 12000 : 6000)
  }
  startFastButtonScan()
}

function startFastButtonScan() {
  if (fastScanTimer !== null) return

  const startedAt = Date.now()
  fastScanTimer = window.setInterval(() => {
    if (!extensionEnabled || !contextAlive || Date.now() - startedAt > 8000) {
      if (fastScanTimer !== null) {
        window.clearInterval(fastScanTimer)
        fastScanTimer = null
      }
      return
    }
    syncVideoButtons()
  }, 200)
}

async function init() {
  window.addEventListener('scroll', handleViewportChange, true)
  window.addEventListener('resize', handleViewportChange)
  window.addEventListener('popstate', handlePageNavigation)
  window.addEventListener('hashchange', handlePageNavigation)
  window.addEventListener('yt-navigate-start', handlePageNavigation)
  window.addEventListener('yt-navigate-finish', handlePageNavigation)
  startObservers()
  scheduleRefresh(0)

  const state = await safeSendMessage<{ enabled?: boolean }>({ type: 'GET_HOST_STATE' })
  if (state?.enabled === false) {
    setExtensionEnabled(false)
  }
}

if (chrome?.runtime?.onMessage) {
  chrome.runtime.onMessage.addListener((msg) => {
    if (msg.type === 'REFRESH_CANDIDATES') {
      void refreshCandidates()
    }
    if (msg.type === 'SET_HOST_ENABLED') {
      setExtensionEnabled(Boolean(msg.enabled))
    }
  })
}

window.addEventListener('beforeunload', teardown)
if (document.readyState === 'loading') {
  document.addEventListener('DOMContentLoaded', () => {
    syncVideoButtons()
    scheduleRefresh(0)
  }, { once: true })
}
void init()
