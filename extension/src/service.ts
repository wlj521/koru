let nativePort: chrome.runtime.Port | null = null
let nativeHostUnavailable = false
const NATIVE_HOST = 'com.videotool.native'
const DESKTOP_API = 'http://127.0.0.1:17320'
const DISABLED_HOSTS_KEY = 'disabledHosts'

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
  contentLength?: number
  height?: number
  fps?: number
  bitrate?: number
  qualityLabel?: string
  itag?: number | string
  container?: string
  formatSelector?: string
  captureSource?: string
  awemeId?: string
  pageKey?: string
  titleKey?: string
  capturedAt?: number
}

const tabCandidates = new Map<number, Candidate[]>()
const tabAudioCandidates = new Map<number, Candidate[]>()
const requestHeadersById = new Map<string, Record<string, string>>()
const requestHeadersByUrl = new Map<string, Record<string, string>>()
let disabledHosts = new Set<string>()
let globalInterceptDisabled = false
const GLOBAL_INTERCEPT_KEY = 'globalInterceptDisabled'

// ===== Download intercept: file types + bypass =====
const DEFAULT_FILE_TYPES = [
  '3gp', '7z', 'aac', 'ace', 'aif', 'apk', 'arj', 'asf', 'avi',
  'bin', 'bz2', 'exe', 'gz', 'gzip', 'img', 'iso', 'lzh',
  'm4a', 'm4v', 'mkv', 'mov', 'mp3', 'mp4', 'mpa', 'mpe', 'mpeg',
  'mpg', 'msi', 'msu', 'ogg', 'ogv', 'pdf', 'plj', 'pps', 'ppt',
  'qt', 'r0*', 'r1*', 'ra', 'rar', 'rm', 'rmvb', 'sea', 'sit',
  'sitx', 'tar', 'tif', 'tiff', 'wav', 'wma', 'wmv', 'z', 'zip',
]
let cachedFileTypes: string[] = DEFAULT_FILE_TYPES
let interceptEnabled = true
const bypassUrls = new Map<string, number>()
const BYPASS_TTL = 30_000

function isBypassed(url: string): boolean {
  const expireAt = bypassUrls.get(url)
  if (expireAt === undefined) return false
  if (Date.now() > expireAt) {
    bypassUrls.delete(url)
    return false
  }
  bypassUrls.delete(url)
  return true
}

function extractExtension(filenameOrUrl: string): string {
  const filename = filenameOrUrl.replace(/\\/g, '/').split('/').pop() || ''
  const queryStripped = filename.split('?')[0]
  const dotIndex = queryStripped.lastIndexOf('.')
  if (dotIndex === -1) return ''
  return queryStripped.slice(dotIndex + 1).toLowerCase()
}

function isFileTypeMatch(ext: string, fileTypes: string[]): boolean {
  if (!ext) return false
  const lower = ext.toLowerCase()
  for (const pattern of fileTypes) {
    const p = pattern.toLowerCase()
    if (p.endsWith('*')) {
      if (lower.startsWith(p.slice(0, -1))) return true
    } else if (lower === p) {
      return true
    }
  }
  return false
}

function extractFilename(item: chrome.downloads.DownloadItem): string | undefined {
  if (item.filename) {
    const parts = item.filename.replace(/\\/g, '/').split('/')
    const name = parts[parts.length - 1]
    if (name) return name
  }
  return extractFilenameFromUrl(item.finalUrl || item.url)
}

function extractFilenameFromUrl(url: string): string | undefined {
  try {
    const pathname = new URL(url).pathname
    const segments = pathname.split('/')
    const last = segments[segments.length - 1]
    if (last && last.includes('.')) return decodeURIComponent(last)
  } catch {}
  return undefined
}

function inferFilenameFromLink(linkUrl: string, selectionText?: string): string | undefined {
  return extractFilenameFromUrl(linkUrl) || (selectionText && selectionText.trim().length < 200 ? selectionText.trim() : undefined)
}

async function checkTauriHealth(): Promise<boolean> {
  try {
    const controller = new AbortController()
    const timeout = setTimeout(() => controller.abort(), 1500)
    const resp = await fetch(`${DESKTOP_API}/health`, { signal: controller.signal })
    clearTimeout(timeout)
    return resp.ok
  } catch {
    return false
  }
}

function showNotification(title: string, message: string) {
  chrome.notifications.create({
    type: 'basic',
    iconUrl: chrome.runtime.getURL('tarui-extension-48.png'),
    title,
    message,
    priority: 2,
  })
}

async function syncFileTypes(): Promise<void> {
  try {
    const resp = await fetch(`${DESKTOP_API}/api/file-types`)
    if (resp.ok) {
      const data = await resp.json()
      cachedFileTypes = data.file_types || DEFAULT_FILE_TYPES
      interceptEnabled = data.intercept_enabled !== false
      await chrome.storage.local.set({
        fileTypes: cachedFileTypes,
        downloadInterceptEnabled: interceptEnabled,
      })
      return
    }
  } catch {}
  // Tauri unavailable, use cached or defaults
  const cached = await chrome.storage.local.get(['fileTypes', 'downloadInterceptEnabled'])
  const stored = cached['fileTypes']
  cachedFileTypes = Array.isArray(stored) ? stored : DEFAULT_FILE_TYPES
  interceptEnabled = cached.downloadInterceptEnabled !== false
}

async function handleDownloadIntercept(item: chrome.downloads.DownloadItem, suggest?: () => void) {
  const tauriAvailable = await checkTauriHealth()
  if (!tauriAvailable) { suggest?.(); return }

  // If file type not in cache, re-sync from Tauri (safety net for SSE reconnection gap)
  const ext = extractExtension(item.filename || item.url)
  if (ext && !isFileTypeMatch(ext, cachedFileTypes)) {
    await syncFileTypes()
    if (!isFileTypeMatch(ext, cachedFileTypes)) { suggest?.(); return }
  }

  chrome.downloads.cancel(item.id)

  const referer = item.referrer || ''
  const body: Record<string, unknown> = {
    url: item.finalUrl || item.url,
    platform: 'browser',
  }
  const filename = extractFilename(item)
  if (filename) body.filename = filename
  if (item.mime) body.mimeType = item.mime
  if (referer) { body.pageUrl = referer; body.referer = referer }
  if (item.fileSize > 0) body.contentLength = item.fileSize

  let sent = false
  try {
    const resp = await fetch(`${DESKTOP_API}/download`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(body),
    })
    sent = resp.ok
  } catch {
    sent = false
  }

  if (!sent) {
    recoverBrowserDownload(item)
  }
}

function recoverBrowserDownload(item: chrome.downloads.DownloadItem) {
  const url = item.finalUrl || item.url
  bypassUrls.set(url, Date.now() + BYPASS_TTL)
  chrome.downloads.download({
    url: url,
    filename: extractFilename(item),
  })
  showNotification(
    'VideoTool 下载接管失败',
    'Tauri 可能未正常运行，已恢复浏览器下载。请确保 VideoTool 正在运行。'
  )
}

chrome.storage.local.get([DISABLED_HOSTS_KEY], (result) => {
  disabledHosts = new Set(Array.isArray(result[DISABLED_HOSTS_KEY]) ? result[DISABLED_HOSTS_KEY] as string[] : [])
})

chrome.storage.local.get([GLOBAL_INTERCEPT_KEY], (result) => {
  globalInterceptDisabled = result[GLOBAL_INTERCEPT_KEY] === true
})

// Keep in-memory disabledHosts in sync when storage changes (e.g. after SW restart)
chrome.storage.onChanged.addListener((changes, area) => {
  if (area === 'local' && DISABLED_HOSTS_KEY in changes) {
    const val = changes[DISABLED_HOSTS_KEY].newValue
    disabledHosts = new Set(Array.isArray(val) ? val as string[] : [])
  }
  if (area === 'local' && GLOBAL_INTERCEPT_KEY in changes) {
    globalInterceptDisabled = changes[GLOBAL_INTERCEPT_KEY].newValue === true
  }
})

function hostFromUrl(url?: string) {
  if (!url) return ''
  try {
    return new URL(url).hostname.replace(/^www\./, '')
  } catch {
    return ''
  }
}

function isHostDisabled(url?: string) {
  const host = hostFromUrl(url)
  return Boolean(host && disabledHosts.has(host))
}

function persistDisabledHosts() {
  chrome.storage.local.set({ [DISABLED_HOSTS_KEY]: [...disabledHosts] })
}

function setActionState(tabId: number | undefined, url: string | undefined) {
  if (tabId === undefined) return
  const disabled = globalInterceptDisabled || isHostDisabled(url)
  chrome.action.setBadgeText({ tabId, text: disabled ? 'OFF' : '' })
  chrome.action.setBadgeBackgroundColor({ tabId, color: disabled ? '#6b7280' : '#16a34a' })
  chrome.action.setTitle({
    tabId,
    title: disabled
      ? (globalInterceptDisabled ? 'Video Tool 全局已禁用，点击启用' : 'Video Tool 已在此网站禁用，点击启用')
      : 'Video Tool 已启用，点击全局禁用',
  })
}

function safeSendTabMessage(tabId: number | undefined, message: unknown) {
  if (tabId === undefined) return
  chrome.tabs.sendMessage(tabId, message).catch((error) => {
    const text = String(error?.message || error)
    if (!text.includes('No tab with id')) {
      console.debug('Video Tool tab message skipped:', text)
    }
  })
}

function safeGetTab(tabId: number, callback: (tab: chrome.tabs.Tab) => void) {
  chrome.tabs.get(tabId, (tab) => {
    if (chrome.runtime.lastError || !tab) return
    callback(tab)
  })
}

function detectSource(url: string) {
  const lower = url.toLowerCase()
  if (lower.includes('youtube.com') || lower.includes('googlevideo.com')) return 'youtube'
  if (lower.includes('bilibili.com') || lower.includes('bilivideo.com')) return 'bilibili'
  if (lower.includes('douyin.com') || lower.includes('douyinvod.com')) return 'douyin'
  if (lower.includes('xiaohongshu.com') || lower.includes('xhscdn') || lower.includes('sns-video')) return 'xiaohongshu'
  return 'video'
}

function mediaMimeType(url: string) {
  const lower = url.toLowerCase()
  if (lower.includes('.m3u8')) return 'application/vnd.apple.mpegurl'
  if (lower.includes('.mpd')) return 'application/dash+xml'
  return 'video/mp4'
}

function responseHeaderValue(headers: chrome.webRequest.HttpHeader[] | undefined, name: string) {
  return headers
    ?.find(header => header.name.toLowerCase() === name)
    ?.value
    ?.toLowerCase() || ''
}

function mediaFilename(url: string, source: string) {
  try {
    const parsed = new URL(url)
    const name = parsed.pathname.split('/').filter(Boolean).pop() || `${source}_${Date.now()}.mp4`
    if (/\.(mp4|m4s|m4a|m3u8|mpd|webm)(\?|$)/i.test(name)) return name.replace(/[<>:"/\\|?*]/g, '_')
  } catch {
    // fall through
  }
  return `${source}_${Date.now()}.mp4`
}

function normalizeMediaUrl(url: string) {
  if (!isYoutubeMediaRequest(url)) return url

  try {
    const parsed = new URL(url)
    for (const key of ['range', 'rn', 'rbuf']) {
      parsed.searchParams.delete(key)
    }
    return parsed.toString()
  } catch {
    return url
  }
}

function stableServiceMediaUrl(url: string) {
  if (!isYoutubeMediaRequest(url)) return url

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

function titleFromUrl(url?: string) {
  if (!url) return ''
  try {
    const parsed = new URL(url)
    if (parsed.hostname.includes('youtube.com')) {
      const title = parsed.searchParams.get('title')
      if (title) return title.replace(/[<>:"/\\|?*]/g, '_')
    }
  } catch {
    // fall through
  }
  return ''
}

function captureRequestHeaders(headers?: chrome.webRequest.HttpHeader[]) {
  const result: Record<string, string> = {}
  for (const header of headers || []) {
    const name = header.name.toLowerCase()
    if (!shouldForwardRequestHeader(name) || !header.value) continue
    result[name] = header.value
  }
  return Object.keys(result).length > 0 ? result : undefined
}

function rememberRequestHeaders(requestId: string, url: string, headers?: Record<string, string>) {
  if (!headers) return
  requestHeadersById.set(requestId, headers)
  requestHeadersByUrl.set(stableServiceMediaUrl(url), headers)
  if (requestHeadersByUrl.size > 120) {
    const firstKey = requestHeadersByUrl.keys().next().value
    if (firstKey) requestHeadersByUrl.delete(firstKey)
  }
}

function requestHeadersForUrl(url: string) {
  return requestHeadersByUrl.get(stableServiceMediaUrl(url))
}

function enrichDownloadMessage(msg: Candidate & { platform?: string }) {
  const source = msg.source || msg.platform || 'video'
  const current = [...tabCandidates.values()]
    .flat()
    .find(candidate => stableServiceMediaUrl(candidate.url) === stableServiceMediaUrl(msg.url))
  const currentTabYoutubeMedia = source === 'youtube'
    ? [...tabCandidates.values()].flat().find(candidate => candidate.source === 'youtube' && isYoutubeMediaRequest(candidate.url))
    : undefined
  const requestHeaders = msg.requestHeaders || current?.requestHeaders || requestHeadersForUrl(msg.url)
    || currentTabYoutubeMedia?.requestHeaders
  const audioUrl = msg.audioUrl || current?.audioUrl
  const audioRequestHeaders = msg.audioRequestHeaders
    || current?.audioRequestHeaders
    || (audioUrl ? requestHeadersForUrl(audioUrl) : undefined)

  const result = {
    ...msg,
    source,
    audioUrl,
    requestHeaders,
    audioRequestHeaders,
    formatSelector: msg.formatSelector || current?.formatSelector,
  }
  console.log('[VideoTool] enrichDownloadMessage outputFormat:', (msg as any).outputFormat, '→', (result as any).outputFormat)
  return result
}

function youtubePageUrl(url?: string) {
  if (!url) return undefined
  try {
    const parsed = new URL(url)
    const host = parsed.hostname.replace(/^www\./, '')
    if (host === 'youtu.be') {
      const id = parsed.pathname.split('/').filter(Boolean)[0]
      return id ? `https://youtu.be/${id}` : undefined
    }
    if (!host.endsWith('youtube.com')) return undefined
    if (parsed.pathname === '/watch') {
      const id = parsed.searchParams.get('v')
      return id ? `https://www.youtube.com/watch?v=${id}` : undefined
    }
    const match = /^\/(shorts|live|embed)\/([\w-]{6,})/.exec(parsed.pathname)
    if (match) return `https://www.youtube.com/${match[1]}/${match[2]}`
  } catch {
    // fall through
  }
  return undefined
}

function youtubeVideoId(url?: string) {
  if (!url) return undefined
  try {
    const parsed = new URL(url)
    const host = parsed.hostname.replace(/^www\./, '')
    if (host === 'youtu.be') {
      return parsed.pathname.split('/').filter(Boolean)[0] || undefined
    }
    if (!host.endsWith('youtube.com')) return undefined
    if (parsed.pathname === '/watch') {
      return parsed.searchParams.get('v') || undefined
    }
    const match = /^\/(shorts|live|embed)\/([\w-]{6,})/.exec(parsed.pathname)
    return match?.[2] || undefined
  } catch {
    return undefined
  }
}

function youtubePageKey(url?: string) {
  const videoId = youtubeVideoId(url)
  return videoId ? `youtube:${videoId}` : undefined
}

function shouldForwardRequestHeader(name: string) {
  return [
    'accept',
    'accept-language',
    'cookie',
    'origin',
    'referer',
    'user-agent',
    'x-client-data',
    'x-goog-visitor-id',
    'x-youtube-client-name',
    'x-youtube-client-version',
  ].includes(name)
}

function isMediaRequest(url: string) {
  const lower = url.toLowerCase()
  if (isAudioRequest(url)) return false
  return /\.(mp4|m4s|m3u8|mpd|webm)(\?|$)/i.test(lower)
    || lower.includes('mime=video')
    || lower.includes('videoplayback')
    || lower.includes('bilivideo.com')
    || lower.includes('douyinvod.com')
    || lower.includes('googlevideo.com')
    || isXhsVideoRequest(url)
}

function isAudioRequest(url: string) {
  const lower = url.toLowerCase()
  return /\.(m4a|mp3|aac|ogg)(\?|$)/i.test(lower)
    || lower.includes('mime=audio')
    || lower.includes('mime_type=audio')
    || /\/audio[/?&._-]/i.test(url)
    || /[?&]audio=/i.test(url)
    || lower.includes('audioonly')
}

function isXhsVideoRequest(url: string) {
  const lower = url.toLowerCase()
  if (/\.(css|js|json|png|jpe?g|gif|webp|avif|svg|woff2?|ttf|otf)(\?|$)/i.test(lower)) return false
  return lower.includes('sns-video')
    || (lower.includes('xhscdn') && (lower.includes('/video') || /\.(mp4|m4v|m3u8|mpd)(\?|$)/i.test(lower)))
}

function isMediaContentType(contentType: string) {
  return contentType.startsWith('video/')
    || contentType.includes('mpegurl')
    || contentType.includes('dash+xml')
    || contentType.includes('mp4')
    || contentType.includes('octet-stream')
}

function isDefinitelyNotMediaContentType(contentType: string) {
  if (!contentType) return false
  return contentType.startsWith('text/')
    || contentType.startsWith('image/')
    || contentType.startsWith('font/')
    || contentType.includes('javascript')
    || contentType.includes('json')
    || contentType.includes('css')
    || contentType.includes('html')
    || contentType.includes('xml')
}

function trustedMediaSize(value: number) {
  return Number.isFinite(value) && value >= 100_000 && value <= 200 * 1024 * 1024 * 1024 ? value : 0
}

function mediaSizeFromHeaders(details: { responseHeaders?: chrome.webRequest.HttpHeader[]; statusCode?: number }) {
  const contentRange = responseHeaderValue(details.responseHeaders, 'content-range')
  const rangeMatch = /\/(\d+)\s*$/.exec(contentRange)
  if (rangeMatch) return trustedMediaSize(Number(rangeMatch[1]))

  const contentLength = Number(responseHeaderValue(details.responseHeaders, 'content-length') || 0)
  if (details.statusCode === 206) return 0
  return trustedMediaSize(contentLength)
}

function mergeCandidates(first: Candidate[], second: Candidate[]) {
  const merged = new Map<string, Candidate>()
  for (const item of [...first, ...second]) {
    if (isUnusableServiceCandidate(item)) continue
    const candidate = {
      ...item,
      url: normalizeMediaUrl(item.url),
      audioUrl: item.audioUrl ? normalizeMediaUrl(item.audioUrl) : item.audioUrl,
    }
    const existing = merged.get(candidateKey(candidate))
    merged.set(candidateKey(candidate), existing ? {
      ...existing,
      url: chooseServiceCandidateUrl(existing, candidate),
      audioUrl: existing.audioUrl || candidate.audioUrl,
      requestHeaders: candidate.captureSource === 'network' && candidate.requestHeaders
        ? candidate.requestHeaders
        : existing.requestHeaders || candidate.requestHeaders,
      audioRequestHeaders: existing.audioRequestHeaders || candidate.audioRequestHeaders,
      pageUrl: candidate.pageUrl || existing.pageUrl,
      referer: candidate.referer || existing.referer,
      contentLength: Math.max(existing.contentLength || 0, candidate.contentLength || 0) || undefined,
      height: existing.height || candidate.height,
      fps: existing.fps || candidate.fps,
      bitrate: existing.bitrate || candidate.bitrate,
      qualityLabel: existing.qualityLabel || candidate.qualityLabel,
      itag: existing.itag || candidate.itag,
      container: existing.container || candidate.container,
      formatSelector: existing.formatSelector || candidate.formatSelector,
      captureSource: chooseServiceCaptureSource(existing.captureSource, candidate.captureSource),
      awemeId: existing.awemeId || candidate.awemeId,
      pageKey: existing.pageKey || candidate.pageKey,
      titleKey: existing.titleKey || candidate.titleKey,
      capturedAt: Math.max(existing.capturedAt || 0, candidate.capturedAt || 0) || undefined,
      filename: isGenericMediaFilename(existing.filename) && !isGenericMediaFilename(candidate.filename)
        ? candidate.filename
        : existing.filename,
    } : candidate)
  }
  return preferYoutubePageCandidates([...merged.values()])
    .sort((a, b) => {
      if (a.source === 'youtube' || b.source === 'youtube') return 0
      return (b.capturedAt || 0) - (a.capturedAt || 0)
    })
    .slice(0, 30)
}

function isUnusableServiceCandidate(candidate: Candidate) {
  if (candidate.source !== 'youtube') return false
  if (youtubePageUrl(candidate.url)) return false
  if (candidate.formatSelector) return false
  const sourceIsUsable = candidate.captureSource === 'network' || candidate.captureSource === 'player'
  return !sourceIsUsable || !isYoutubeMediaRequest(candidate.url)
}

function preferYoutubePageCandidates(items: Candidate[]) {
  const youtubePages = items.filter(candidate => candidate.source === 'youtube' && youtubePageUrl(candidate.url))
  if (youtubePages.length === 0) return items
  const latestPageByUrl = new Map<string, Candidate>()
  for (const candidate of youtubePages) {
    latestPageByUrl.set(youtubePageUrl(candidate.url)!, {
      ...candidate,
      url: youtubePageUrl(candidate.url)!,
      pageUrl: youtubePageUrl(candidate.pageUrl) || youtubePageUrl(candidate.url),
      referer: youtubePageUrl(candidate.referer) || youtubePageUrl(candidate.pageUrl) || youtubePageUrl(candidate.url),
      audioUrl: undefined,
      requestHeaders: undefined,
      audioRequestHeaders: undefined,
    })
  }
  const nonPageCandidates = items.filter(candidate => !(candidate.source === 'youtube' && youtubePageUrl(candidate.url)))
  return [...latestPageByUrl.values(), ...nonPageCandidates]
}

function chooseServiceCandidateUrl(existing: Candidate, incoming: Candidate) {
  if (incoming.captureSource === 'network') return incoming.url
  if (serviceCaptureSourceRank(incoming.captureSource) >= serviceCaptureSourceRank(existing.captureSource)) {
    return incoming.url
  }
  return existing.url
}

function serviceCaptureSourceRank(value?: string) {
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

function chooseServiceCaptureSource(current?: string, next?: string) {
  return serviceCaptureSourceRank(next) > serviceCaptureSourceRank(current) ? next : current
}

function serviceYoutubeCandidatePageKey(candidate: Candidate) {
  if (candidate.source !== 'youtube') return undefined
  return candidate.pageKey
    || youtubePageKey(candidate.pageUrl)
    || youtubePageKey(candidate.referer)
    || youtubePageKey(candidate.url)
}

function filterYoutubeCandidatesForPage(items: Candidate[], currentUrl?: string) {
  const currentPageKey = youtubePageKey(currentUrl)
  if (!currentPageKey) return items
  const scopedYoutubeItems = items.filter(candidate => candidate.source === 'youtube' && serviceYoutubeCandidatePageKey(candidate))
  if (scopedYoutubeItems.length === 0) return items
  return items.filter(candidate => candidate.source !== 'youtube' || serviceYoutubeCandidatePageKey(candidate) === currentPageKey)
}

function candidateKey(candidate: Candidate) {
  const pageUrl = candidate.source === 'youtube' ? youtubePageUrl(candidate.url) : undefined
  const pageScope = serviceYoutubeCandidatePageKey(candidate)
  if (pageUrl) return `youtube:page:${pageUrl}`
  if (candidate.source === 'youtube' && candidate.formatSelector) {
    const quality = candidate.qualityLabel || candidate.height || candidate.itag || candidate.formatSelector
    return pageScope
      ? `youtube:format:${pageScope}:${youtubeMediaContainer(candidate.url, candidate.mimeType)}:${quality}`
      : `youtube:format:${youtubeMediaContainer(candidate.url, candidate.mimeType)}:${quality}`
  }
  if (candidate.source === 'youtube' && isYoutubeMediaRequest(candidate.url)) {
    const details = serviceYoutubeMediaDetails(candidate.url)
    if (isAudioRequest(candidate.url)) {
      return pageScope
        ? `youtube:audio:${pageScope}:${youtubeMediaContainer(candidate.url, candidate.mimeType)}`
        : `youtube:audio:${youtubeMediaContainer(candidate.url, candidate.mimeType)}`
    }
    const quality = candidate.qualityLabel || candidate.height || details.quality || candidate.itag || details.itag || stableServiceMediaUrl(candidate.url)
    return pageScope
      ? `youtube:${pageScope}:${youtubeMediaContainer(candidate.url, candidate.mimeType || details.mime)}:${quality}`
      : `youtube:${youtubeMediaContainer(candidate.url, candidate.mimeType || details.mime)}:${quality}`
  }
  if (candidate.source === 'douyin' && candidate.awemeId) {
    const quality = candidate.qualityLabel || candidate.height || 'default'
    return `douyin:${candidate.awemeId}:${quality}:${candidate.bitrate || 0}:${stableServiceMediaUrl(candidate.url)}`
  }
  return `${candidate.source}:${stableServiceMediaUrl(candidate.url)}`
}

function serviceYoutubeMediaDetails(url: string) {
  try {
    const parsed = new URL(url)
    return {
      itag: parsed.searchParams.get('itag') || '',
      mime: parsed.searchParams.get('mime') || parsed.searchParams.get('mime_type') || '',
      quality: youtubeQualityFromItag(parsed.searchParams.get('itag') || ''),
    }
  } catch {
    return { itag: '', mime: '', quality: '' }
  }
}

function youtubeQualityFromItag(itag: string) {
  const known: Record<string, string> = {
    '137': '1080p',
    '399': '1080p',
    '136': '720p',
    '398': '720p',
    '135': '480p',
    '397': '480p',
    '134': '360p',
    '396': '360p',
    '133': '240p',
    '395': '240p',
    '160': '144p',
    '394': '144p',
  }
  return known[itag] || ''
}

function youtubeQualityFromUrl(url: string) {
  try {
    const parsed = new URL(url)
    return youtubeQualityFromItag(parsed.searchParams.get('itag') || '')
  } catch {
    return ''
  }
}

function youtubeHeightFromQuality(quality: string) {
  const match = /^(\d+)p$/i.exec(quality)
  return match ? Number(match[1]) : undefined
}

function youtubeFormatSelectorForDetails(details: { itag: string; quality: string }) {
  const height = youtubeHeightFromQuality(details.quality)
  const mp4VideoAtHeight = height ? `bv*[height<=${height}][ext=mp4]` : 'bv*[ext=mp4]'
  const bestAtHeight = height ? `b[height<=${height}]` : 'b'
  const mp4Audio = 'ba[ext=m4a]/ba'
  if (details.itag) {
    return `${details.itag}+${mp4Audio}/${details.itag}/${mp4VideoAtHeight}+${mp4Audio}/${bestAtHeight}[ext=mp4]/${bestAtHeight}`
  }
  return `${mp4VideoAtHeight}+${mp4Audio}/${bestAtHeight}[ext=mp4]/${bestAtHeight}`
}

function isGenericMediaFilename(filename?: string) {
  const lower = (filename || '').toLowerCase()
  return !lower
    || /^(videoplayback|video|youtube|googlevideo)(_\d+)?(\.\w+)?$/.test(lower)
    || /^(youtube|video)_\d+\.\w+$/.test(lower)
}

function rememberTabAudioCandidate(tabId: number, candidate: Candidate) {
  const next = mergeCandidates(tabAudioCandidates.get(tabId) || [], [candidate]).slice(-12)
  tabAudioCandidates.set(tabId, next)
  pairYoutubeCandidates(tabId)
}

function rememberTabCandidate(tabId: number, candidate: Candidate) {
  const next = mergeCandidates(tabCandidates.get(tabId) || [], [candidate])
  tabCandidates.set(tabId, next)
  chrome.storage.local.set({ candidates: next })
  pairYoutubeCandidates(tabId)
}

function pairYoutubeCandidates(tabId: number) {
  const audios = tabAudioCandidates.get(tabId) || []
  if (audios.length === 0) return
  const current = tabCandidates.get(tabId) || []
  let changed = false
  const paired = current.map(candidate => {
    if (candidate.source !== 'youtube' || !isYoutubeVideoRequest(candidate.url)) {
      return candidate
    }
    const bestAudio = bestYoutubeAudioForVideo(candidate, audios)
    if (!bestAudio) return candidate
    if (candidate.audioUrl && stableServiceMediaUrl(candidate.audioUrl) === stableServiceMediaUrl(bestAudio.url)) {
      return candidate
    }
    changed = true
    return {
      ...candidate,
      audioUrl: bestAudio.url,
      audioRequestHeaders: bestAudio.requestHeaders,
      pageUrl: candidate.pageUrl || bestAudio.pageUrl,
      referer: candidate.referer || bestAudio.referer,
    }
  })
  if (changed) {
    tabCandidates.set(tabId, paired)
    chrome.storage.local.set({ candidates: paired })
  }
}

function bestYoutubeAudioForVideo(video: Candidate, audios: Candidate[]) {
  const videoContainer = youtubeMediaContainer(video.url, video.mimeType)
  return [...audios]
    .sort((a, b) => {
      const aCompatible = youtubeMediaContainer(a.url, a.mimeType) === videoContainer ? 1 : 0
      const bCompatible = youtubeMediaContainer(b.url, b.mimeType) === videoContainer ? 1 : 0
      return bCompatible - aCompatible || (b.contentLength || 0) - (a.contentLength || 0)
    })[0]
}

/** 根据 itag 或 qualityLabel 匹配网络拦截到的真实 googlevideo 候选 */
function findMatchingNetworkCandidate(formatCandidate: Candidate, tabId?: number): Candidate | undefined {
  const candidates = tabId != null ? (tabCandidates.get(tabId) || []) : [...tabCandidates.values()].flat()
  const youtubeCandidates = candidates.filter(c => c.source === 'youtube' && isYoutubeMediaRequest(c.url) && !isAudioRequest(c.url))
  // 优先按 itag 匹配
  if (formatCandidate.itag) {
    const byItag = youtubeCandidates.find(c => c.itag === formatCandidate.itag)
    if (byItag) return byItag
  }
  // 按 qualityLabel 匹配
  if (formatCandidate.qualityLabel) {
    const byQuality = youtubeCandidates.find(c => c.qualityLabel === formatCandidate.qualityLabel)
    if (byQuality) return byQuality
  }
  // 按 height 匹配
  if (formatCandidate.height) {
    const byHeight = youtubeCandidates.find(c => c.height === formatCandidate.height)
    if (byHeight) return byHeight
  }
  return undefined
}

function youtubeMediaContainer(url: string, mimeType?: string) {
  const lower = `${url} ${mimeType || ''}`.toLowerCase()
  if (lower.includes('webm')) return 'webm'
  return 'mp4'
}

function connectNative() {
  if (nativePort || nativeHostUnavailable) return nativePort

  try {
    const port = chrome.runtime.connectNative(NATIVE_HOST)
    nativePort = port
    port.onMessage.addListener((msg) => console.log('NMH:', msg))
    port.onDisconnect.addListener(() => {
      const lastError = chrome.runtime.lastError
      if (lastError?.message) {
        nativeHostUnavailable = true
        console.info(`Video Tool native host unavailable: ${lastError.message}. Using desktop HTTP API fallback.`)
      }
      if (nativePort === port) {
        nativePort = null
      }
    })
    return port
  } catch (error) {
    nativeHostUnavailable = true
    console.info('Video Tool native host unavailable. Using desktop HTTP API fallback.', error)
    return null
  }
}

function postNativeMessage(message: unknown) {
  const port = nativePort || connectNative()
  if (!port) return false

  try {
    port.postMessage(message)
    return true
  } catch (error) {
    nativePort = null
    console.warn('Video Tool native messaging failed:', error)
    return false
  }
}

function postDownloadToDesktopApi(msg: { url: string; filename?: string; platform?: string; pageUrl?: string; audioUrl?: string; referer?: string; requestHeaders?: Record<string, string>; audioRequestHeaders?: Record<string, string>; formatSelector?: string; contentLength?: number; outputFormat?: string }) {
  console.log('[VideoTool] postDownloadToDesktopApi outputFormat:', msg.outputFormat, 'filename:', msg.filename)
  fetch(`${DESKTOP_API}/download`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({
      url: msg.url,
      filename: msg.filename,
      platform: msg.platform,
      pageUrl: msg.pageUrl,
      audioUrl: msg.audioUrl,
      requestHeaders: msg.requestHeaders,
      audioRequestHeaders: msg.audioRequestHeaders,
      referer: msg.referer,
      formatSelector: msg.formatSelector,
      contentLength: msg.contentLength,
      outputFormat: msg.outputFormat,
    }),
  }).then((response) => {
    if (!response.ok) {
      throw new Error(`desktop API returned ${response.status}`)
    }
  }).catch((error) => {
    console.warn('Video Tool desktop API unavailable, trying native host fallback:', error)
    postNativeMessage({
      type: 'download',
      url: msg.url,
      filename: msg.filename,
      platform: msg.platform,
      pageUrl: msg.pageUrl,
      audioUrl: msg.audioUrl,
      requestHeaders: msg.requestHeaders,
      audioRequestHeaders: msg.audioRequestHeaders,
      referer: msg.referer,
      formatSelector: msg.formatSelector,
      contentLength: msg.contentLength,
      outputFormat: msg.outputFormat,
    })
  })
}

chrome.runtime.onMessage.addListener((msg, sender, sendResponse) => {
  if (msg.type === 'GET_HOST_STATE') {
    sendResponse({ enabled: !isHostDisabled(sender.tab?.url), disabledHosts: [...disabledHosts] })
    return true
  }

  if (msg.type === 'GET_TAB_CANDIDATES') {
    if (globalInterceptDisabled || isHostDisabled(sender.tab?.url)) {
      sendResponse({ candidates: [] })
      return true
    }
    sendResponse({
      candidates: filterYoutubeCandidatesForPage(
        tabCandidates.get(sender.tab?.id ?? -1) || [],
        sender.tab?.url,
      ),
    })
    return true
  }

  if (msg.type === 'PAGE_CHANGED') {
    if (sender.tab?.id !== undefined) {
      const tabId = sender.tab.id
      const currentTabUrl = sender.tab?.url
      const isYoutubeTab = Boolean(
        currentTabUrl
        && ['youtube.com', 'youtu.be'].some(host => hostFromUrl(currentTabUrl).includes(host)),
      )
      if (isYoutubeTab) {
        const filteredCandidates = filterYoutubeCandidatesForPage(
          tabCandidates.get(tabId) || [],
          currentTabUrl,
        )
        const filteredAudios = filterYoutubeCandidatesForPage(
          tabAudioCandidates.get(tabId) || [],
          currentTabUrl,
        )
        tabCandidates.set(tabId, filteredCandidates)
        tabAudioCandidates.set(tabId, filteredAudios)
        chrome.storage.local.set({ candidates: filteredCandidates })
      } else {
        tabCandidates.delete(tabId)
        tabAudioCandidates.delete(tabId)
        chrome.storage.local.set({ candidates: [] })
      }
    }
    return true
  }

  if (msg.type === 'DOWNLOAD_CANDIDATES') {
    if (isHostDisabled(sender.tab?.url)) return true
    const rawCandidates = Array.isArray(msg.candidates) ? msg.candidates as Candidate[] : []
    if (rawCandidates.length === 0) {
      if (sender.tab?.id !== undefined) {
        tabCandidates.delete(sender.tab.id)
        tabAudioCandidates.delete(sender.tab.id)
      }
      chrome.storage.local.set({ candidates: [] })
      return true
    }
    const audio = tabAudioCandidates.get(sender.tab?.id ?? -1) || []
    const incoming = rawCandidates.map((candidate: Candidate) => {
      if (candidate.source !== 'youtube' || youtubePageUrl(candidate.url)) return candidate
      const bestAudio = bestYoutubeAudioForVideo(candidate, audio)
      if (candidate.audioUrl && (!bestAudio || stableServiceMediaUrl(candidate.audioUrl) === stableServiceMediaUrl(bestAudio.url))) {
        return candidate
      }
      return bestAudio
        ? { ...candidate, audioUrl: bestAudio.url, audioRequestHeaders: bestAudio.requestHeaders }
        : candidate
    })
    const merged = mergeCandidates(tabCandidates.get(sender.tab?.id ?? -1) || [], incoming)
    const filtered = filterYoutubeCandidatesForPage(merged, sender.tab?.url)
    if (sender.tab?.id !== undefined) {
      tabCandidates.set(sender.tab.id, filtered)
    }
    if (nativePort) {
      postNativeMessage({
        type: 'candidates',
        candidates: filtered,
        tabId: sender.tab?.id,
      })
    }
    chrome.storage.local.set({ candidates: filtered })
  }

  if (msg.type === 'DOWNLOAD_NOW') {
    if (globalInterceptDisabled || isHostDisabled(sender.tab?.url)) return true
    const download = enrichDownloadMessage(msg)
    if (download.source === 'youtube') {
      const isMediaUrl = isYoutubeMediaRequest(download.url)
      if (isMediaUrl) {
        // 真实 googlevideo 流 URL：直接传递给桌面端用自有引擎下载
        const pageUrl = youtubePageUrl(download.pageUrl)
          || youtubePageUrl(download.referer)
          || youtubePageUrl(sender.tab?.url)
        if (pageUrl) {
          download.pageUrl = pageUrl
          download.referer = pageUrl
        }
      } else {
        // 尝试匹配网络拦截到的真实 googlevideo 候选（按 itag/quality/height）
        const matched = findMatchingNetworkCandidate(download, sender.tab?.id)
        if (matched) {
          const audios = (tabAudioCandidates.get(sender.tab?.id ?? -1) || [])
          const pairedAudio = matched.audioUrl
            ? audios.find(a => stableServiceMediaUrl(a.url) === stableServiceMediaUrl(matched.audioUrl!))
            : bestYoutubeAudioForVideo(matched, audios)
          download.url = matched.url
          download.requestHeaders = matched.requestHeaders || download.requestHeaders
          if (pairedAudio) {
            download.audioUrl = pairedAudio.url
            download.audioRequestHeaders = pairedAudio.requestHeaders
          }
          const pageUrl = youtubePageUrl(matched.pageUrl)
            || youtubePageUrl(sender.tab?.url)
          if (pageUrl) {
            download.pageUrl = pageUrl
            download.referer = pageUrl
          }
        } else {
          // 无网络拦截候选：fallback 到页面 URL → yt-dlp
          const selectedPageUrl = youtubePageUrl(download.url)
          const pageUrl = youtubePageUrl(download.pageUrl)
            || youtubePageUrl(download.referer)
            || youtubePageUrl(sender.tab?.url)
            || selectedPageUrl
          if (pageUrl) {
            download.url = pageUrl
            download.pageUrl = pageUrl
            download.referer = pageUrl
            download.audioUrl = undefined
            download.audioRequestHeaders = undefined
          }
        }
      }
    }
    postDownloadToDesktopApi(download)
    chrome.storage.local.set({ lastDownload: { url: download.url, filename: download.filename } })


  }
  return true
})

chrome.runtime.onInstalled.addListener(() => {
  nativeHostUnavailable = false
  chrome.contextMenus.create({
    id: 'vt-download',
    title: 'VideoTool 下载',
    contexts: ['link'],
  })
  syncFileTypes()
  connectSse()
})

chrome.runtime.onStartup.addListener(() => {
  syncFileTypes()
  connectSse()
})

function connectSse() {
  try {
    const es = new EventSource(`${DESKTOP_API}/api/events`)
    es.addEventListener('file_types_changed', () => { syncFileTypes() })
    es.onerror = () => { es.close() }
  } catch {}
}

chrome.contextMenus.onClicked.addListener(async (info, tab) => {
  if (info.menuItemId !== 'vt-download') return
  const linkUrl = info.linkUrl
  if (!linkUrl) return

  // Respect global OFF state
  const globalResult = await chrome.storage.local.get([GLOBAL_INTERCEPT_KEY])
  if (globalResult[GLOBAL_INTERCEPT_KEY] === true) return

  // Respect OFF state: check storage directly
  const host = hostFromUrl(linkUrl)
  if (host) {
    const result = await chrome.storage.local.get([DISABLED_HOSTS_KEY])
    const disabled = new Set(Array.isArray(result[DISABLED_HOSTS_KEY]) ? result[DISABLED_HOSTS_KEY] as string[] : [])
    if (disabled.has(host)) return
  }

  const filename = inferFilenameFromLink(linkUrl, info.selectionText)
  const body: Record<string, unknown> = {
    url: linkUrl,
    platform: 'browser',
  }
  if (filename) body.filename = filename
  if (tab?.url) { body.pageUrl = tab.url; body.referer = tab.url }

  try {
    await fetch(`${DESKTOP_API}/download`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(body),
    })
  } catch (e) {
    console.warn('[VideoTool] Failed to send download to Tauri:', e)
    showNotification('VideoTool 下载失败', '无法连接到 VideoTool，请确保应用正在运行。')
  }
})

chrome.action.onClicked.addListener((tab) => {
  if (tab.id === undefined) return

  globalInterceptDisabled = !globalInterceptDisabled
  chrome.storage.local.set({ [GLOBAL_INTERCEPT_KEY]: globalInterceptDisabled })

  if (globalInterceptDisabled) {
    tabCandidates.clear()
    tabAudioCandidates.clear()
  } else {
    // Re-enabling: clear stale per-host disabled entries so badge reflects clean state
    disabledHosts.clear()
    persistDisabledHosts()
  }

  setActionState(tab.id, tab.url)
  safeSendTabMessage(tab.id, {
    type: 'SET_HOST_ENABLED',
    enabled: !globalInterceptDisabled,
  })
})

chrome.tabs.onActivated.addListener(({ tabId }) => {
  safeGetTab(tabId, (tab) => {
    setActionState(tabId, tab.url)
  })
})

chrome.tabs.onUpdated.addListener((tabId, changeInfo, tab) => {
  if (changeInfo.status === 'loading' || changeInfo.url) {
    setActionState(tabId, changeInfo.url || tab.url)
    tabCandidates.delete(tabId)
    tabAudioCandidates.delete(tabId)
    if (tab.active) chrome.storage.local.set({ candidates: [] })
  }
})

chrome.tabs.onRemoved.addListener((tabId) => {
  tabCandidates.delete(tabId)
  tabAudioCandidates.delete(tabId)
})

// Capture googlevideo URLs on before-request for early candidate creation
// This allows us to detect YouTube video playback from URL patterns alone,
// without waiting for response headers
const pendingYoutubeRequests = new Map<string, { itag: string; mime: string; capturedAt: number }>()

chrome.webRequest.onBeforeRequest.addListener((details) => {
  if (details.tabId < 0 || details.method !== 'GET') return
  if (!isYoutubeMediaRequest(details.url) && !isMediaRequest(details.url) && !isAudioRequest(details.url)) return

  // For YouTube googlevideo requests, extract itag/mime from URL early
  if (isYoutubeMediaRequest(details.url)) {
    const parsed = serviceYoutubeMediaDetails(details.url)
    if (parsed.itag || parsed.mime) {
      pendingYoutubeRequests.set(details.requestId, {
        itag: parsed.itag,
        mime: parsed.mime,
        capturedAt: Date.now(),
      })
      // Prune stale entries
      if (pendingYoutubeRequests.size > 200) {
        const oldest = pendingYoutubeRequests.keys().next().value
        if (oldest) pendingYoutubeRequests.delete(oldest)
      }
    }
  }
}, { urls: ['<all_urls>'] })

chrome.webRequest.onBeforeSendHeaders.addListener((details) => {
  if (details.tabId < 0 || details.method !== 'GET') return
  if (!isYoutubeMediaRequest(details.url) && !isMediaRequest(details.url) && !isAudioRequest(details.url)) return
  const requestHeaders = captureRequestHeaders(details.requestHeaders)
  rememberRequestHeaders(details.requestId, details.url, requestHeaders)
}, { urls: ['<all_urls>'] }, ['requestHeaders', 'extraHeaders'] as chrome.webRequest.OnBeforeSendHeadersOptions[])

chrome.webRequest.onCompleted.addListener((details) => {
  requestHeadersById.delete(details.requestId)
  pendingYoutubeRequests.delete(details.requestId)
}, { urls: ['<all_urls>'] })

chrome.webRequest.onErrorOccurred.addListener((details) => {
  requestHeadersById.delete(details.requestId)
  pendingYoutubeRequests.delete(details.requestId)
}, { urls: ['<all_urls>'] })

chrome.webRequest.onHeadersReceived.addListener((details) => {
  if (details.tabId < 0 || details.method !== 'GET') return
  const contentType = responseHeaderValue(details.responseHeaders, 'content-type')
  const contentLength = mediaSizeFromHeaders(details)

  const source = detectSource(details.url)
  const pageUrl = details.initiator || ''
  const filenameTitle = titleFromUrl(details.url)
  const mediaUrl = normalizeMediaUrl(details.url)
  const requestHeaders = requestHeadersById.get(details.requestId) || requestHeadersForUrl(details.url)
  if (source === 'youtube') {
    if (!isYoutubeMediaRequest(details.url)) return

    const isAudio = contentType.startsWith('audio/') || isAudioRequest(details.url)
    const isVideo = contentType.startsWith('video/') || isYoutubeVideoRequest(details.url)
    if (!isAudio && !isVideo) return
    const mediaDetails = serviceYoutubeMediaDetails(mediaUrl)

    const candidate: Candidate = {
      url: mediaUrl,
      filename: filenameTitle ? `${filenameTitle}.mp4` : mediaFilename(details.url, source),
      mimeType: contentType || mediaMimeType(details.url),
      source,
      contentLength,
      pageUrl,
      referer: pageUrl,
      requestHeaders,
      qualityLabel: mediaDetails.quality || undefined,
      height: youtubeHeightFromQuality(mediaDetails.quality),
      itag: mediaDetails.itag || undefined,
      formatSelector: youtubeFormatSelectorForDetails(mediaDetails),
      captureSource: 'network',
      capturedAt: Date.now(),
    }

    if (isAudio) {
      rememberTabAudioCandidate(details.tabId, candidate)
    } else {
      rememberTabCandidate(details.tabId, candidate)
    }
    return
  }
  if (contentType.startsWith('audio/') || isAudioRequest(details.url)) return
  if (isDefinitelyNotMediaContentType(contentType)) return
  if (!isMediaRequest(details.url) && !isMediaContentType(contentType)) return

  rememberTabCandidate(details.tabId, {
    url: mediaUrl,
    filename: filenameTitle ? `${filenameTitle}.mp4` : mediaFilename(details.url, source),
    mimeType: contentType || mediaMimeType(details.url),
      source,
      contentLength,
      pageUrl,
      referer: pageUrl,
      requestHeaders,
      qualityLabel: youtubeQualityFromUrl(mediaUrl) || undefined,
      height: youtubeHeightFromQuality(youtubeQualityFromUrl(mediaUrl)),
      captureSource: 'network',
      capturedAt: Date.now(),
  })
}, { urls: ['<all_urls>'] }, ['responseHeaders'])

function isYoutubeVideoRequest(url: string) {
  const lower = url.toLowerCase()
  return lower.includes('googlevideo.com') && (lower.includes('mime=video') || lower.includes('videoplayback'))
}

function isYoutubeMediaRequest(url: string) {
  const lower = url.toLowerCase()
  return lower.includes('googlevideo.com') || lower.includes('youtube.com/videoplayback')
}

// ===== Download intercept listener =====
chrome.downloads.onDeterminingFilename.addListener((item, suggest) => {
  // Read storage directly to avoid race with async SW startup
  chrome.storage.local.get([GLOBAL_INTERCEPT_KEY]).then((stored) => {
    if (stored[GLOBAL_INTERCEPT_KEY] === true) { suggest(); return }

    if (isBypassed(item.finalUrl || item.url)) { suggest(); return }
    if (isHostDisabled(item.finalUrl || item.url)) { suggest(); return }
    if (!interceptEnabled) { suggest(); return }

    // File type check is handled inside handleDownloadIntercept (with re-sync)
    handleDownloadIntercept(item, suggest)
  })
  return true  // tell Chrome: suggest will be called asynchronously
})
