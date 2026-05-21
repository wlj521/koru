interface Candidate {
  url: string
  filename: string
  mimeType: string
  source: string
  audioUrl?: string
  pageUrl?: string
  referer?: string
  height?: number
  bitrate?: number
  qualityLabel?: string
  contentLength?: number
}

interface PlatformFormat {
  url?: string
  qualityLabel?: string
  height?: number
  width?: number
  bandwidth?: number
  bitrate?: number
  contentLength?: number
  format?: string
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

let candidates: Candidate[] = []
let capturedCandidates: Candidate[] = []
let platformCandidates: Candidate[] = []
let refreshTimer: number | null = null
let periodicTimer: number | null = null
let scrollFrame: number | null = null
let fastScanTimer: number | null = null
let mutationObserver: MutationObserver | null = null
let activeMenu: HTMLDivElement | null = null
let contextAlive = true
let extensionEnabled = true
const videoButtons = new WeakMap<HTMLVideoElement, HTMLButtonElement>()

function detectPlatform(): string {
  const host = window.location.hostname
  if (host.includes('youtube.com') || host.includes('youtu.be')) return 'youtube'
  if (host.includes('bilibili.com')) return 'bilibili'
  if (host.includes('douyin.com')) return 'douyin'
  if (host.includes('xiaohongshu.com')) return 'xiaohongshu'
  return 'generic'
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
  const items: Candidate[] = []

  const initialMatch = /var\s+ytInitialPlayerResponse\s*=\s*({.+?});/.exec(document.documentElement.innerHTML)
  if (initialMatch) {
    try {
      const player = JSON.parse(initialMatch[1])
      const details = player?.videoDetails
      if (details?.videoId) {
        const title = sanitizeFilename(details.title || details.videoId)
        items.push({
          url: `https://www.youtube.com/watch?v=${details.videoId}`,
          filename: `${title}.mp4`,
          mimeType: 'video/mp4',
          source: 'youtube',
        })
      }
    } catch {
      // ignore page parser misses
    }
  }

  const urlMatch = /\/watch\?v=([\w-]{11})/.exec(window.location.href)
  if (urlMatch) {
    const titleEl = document.querySelector('h1 yt-formatted-string')
    const title = sanitizeFilename(titleEl?.textContent?.trim() || urlMatch[1])
    items.push({
      url: window.location.href,
      filename: `${title}.mp4`,
      mimeType: 'video/mp4',
      source: 'youtube',
    })
  }

  return uniqueCandidates(items)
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

  if (formats.length > 0) {
    return formats
      .filter(format => Boolean(format?.url))
      .filter(format => !isLikelyAudioUrl(format.url || ''))
      .map(format => ({
        url: format.url!,
        filename: `${title}.mp4`,
        mimeType: 'video/mp4',
        source: platform,
        audioUrl: detail.audioUrl,
        pageUrl: window.location.href,
        referer: window.location.href,
        height: format.height || 0,
        bitrate: format.bandwidth || format.bitrate || 0,
        contentLength: format.contentLength || 0,
        qualityLabel: format.qualityLabel,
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
  const key = `${candidate.source}:${candidate.url}`
  const existing = byKey.get(key)
  byKey.set(key, existing ? mergeCandidateMetadata(existing, candidate) : candidate)
}

function mergeCandidateMetadata(existing: Candidate, incoming: Candidate): Candidate {
  return {
    ...incoming,
    ...existing,
    filename: chooseFilename(existing, incoming),
    mimeType: existing.mimeType || incoming.mimeType,
    source: existing.source || incoming.source,
    audioUrl: existing.audioUrl || incoming.audioUrl,
    pageUrl: existing.pageUrl || incoming.pageUrl,
    referer: existing.referer || incoming.referer,
    height: existing.height || incoming.height,
    bitrate: existing.bitrate || incoming.bitrate,
    qualityLabel: existing.qualityLabel || incoming.qualityLabel,
    contentLength: existing.contentLength || incoming.contentLength,
  }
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
  const direct = video ? candidateFromVideo(video) : null
  const items = direct
    ? [direct, ...platformCandidates, ...capturedCandidates, ...candidates]
    : [...platformCandidates, ...capturedCandidates, ...candidates]
  const merged = mergeCandidateList(items.filter(candidate => !isLikelyAudioUrl(candidate.url)))
  const platform = detectPlatform()
  return merged.sort((a, b) => candidateScore(b, platform) - candidateScore(a, platform))
}

function candidateScore(candidate: Candidate, platform: string) {
  const lower = candidate.url.toLowerCase()
  let score = 0

  if (candidate.source === platform) score += 80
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
    if (lower.includes('xhscdn.com') || lower.includes('sns-video')) score += 140
    if (lower.includes('xiaohongshu.com/explore/')) score += 30
  }

  return score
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

function candidateExtension(candidate: Candidate) {
  const lower = candidate.url.toLowerCase().split('?')[0]
  const match = /\.([a-z0-9]{2,5})$/i.exec(lower)
  if (candidate.audioUrl) return 'MP4'
  if (match) return match[1].toUpperCase()
  if (candidate.mimeType.includes('mpegurl')) return 'M3U8'
  return 'MP4'
}

function shortenText(value: string, max = 42) {
  return value.length > max ? `${value.slice(0, max - 1)}…` : value
}

function candidatePrimaryLabel(candidate: Candidate, index: number) {
  return candidate.qualityLabel
    || (candidate.height ? `${candidate.height}P` : '')
    || `候选 ${index + 1}`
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

function closeCandidateMenu() {
  activeMenu?.remove()
  activeMenu = null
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
    url: candidate.url,
    filename: candidate.filename,
    platform: candidate.source,
    audioUrl: candidate.audioUrl,
    pageUrl: candidate.pageUrl || window.location.href,
    referer: candidate.referer || window.location.href,
  })
}

function showCandidateMenu(button: HTMLButtonElement, options: Candidate[]) {
  closeCandidateMenu()

  const menu = document.createElement('div')
  menu.className = MENU_CLASS
  menu.style.cssText = `
    position: fixed;
    z-index: 2147483647;
    width: 292px;
    max-height: 360px;
    overflow: auto;
    padding: 6px;
    border: 1px solid rgba(17, 24, 39, 0.14);
    border-radius: 6px;
    color: #111827;
    background: rgba(255, 255, 255, 0.98);
    box-shadow: 0 18px 38px rgba(0, 0, 0, 0.24);
    font: 12px/1.35 "Microsoft YaHei UI", "Segoe UI", sans-serif;
  `

  options.slice(0, 12).forEach((candidate, index) => {
    const item = document.createElement('button')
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

    const quality = document.createElement('span')
    quality.textContent = candidatePrimaryLabel(candidate, index)
    quality.style.cssText = `
      align-self: center;
      min-width: 0;
      overflow: hidden;
      color: #dc2626;
      font-weight: 700;
      white-space: nowrap;
      text-overflow: ellipsis;
    `

    const detail = document.createElement('span')
    detail.style.cssText = 'min-width: 0; display: grid; gap: 2px;'

    const title = document.createElement('span')
    title.textContent = candidateTitleLabel(candidate)
    title.style.cssText = 'overflow: hidden; color: #111827; font-weight: 600; white-space: nowrap; text-overflow: ellipsis;'

    const meta = document.createElement('span')
    meta.textContent = candidateSecondaryLabel(candidate)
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
    menu.appendChild(item)
  })

  document.documentElement.appendChild(menu)
  activeMenu = menu

  const rect = button.getBoundingClientRect()
  const menuWidth = menu.offsetWidth || 292
  const menuHeight = Math.min(menu.offsetHeight || 0, 360)
  menu.style.left = `${Math.max(8, Math.min(window.innerWidth - menuWidth - 8, rect.right - menuWidth))}px`
  menu.style.top = `${Math.max(8, Math.min(window.innerHeight - menuHeight - 8, rect.bottom + 6))}px`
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
  if (extensionEnabled && candidates.length > 0) {
    void safeSendMessage({ type: 'DOWNLOAD_CANDIDATES', candidates })
  }
}

async function refreshCandidates() {
  if (!extensionEnabled || !contextAlive) return
  syncVideoButtons()
  await loadCapturedCandidates()
  if (!extensionEnabled || !contextAlive) return
  const detected = detectCandidates()
  const byKey = new Map<string, Candidate>()

  for (const candidate of [...platformCandidates, ...capturedCandidates, ...detected]) {
    if (isLikelyAudioUrl(candidate.url)) continue
    addCandidateToMap(byKey, candidate)
  }
  for (const video of visibleVideos()) {
    const candidate = candidateFromVideo(video)
    if (candidate) addCandidateToMap(byKey, candidate)
  }

  candidates = [...byKey.values()]
  sendCandidates()
  syncVideoButtons()
}

function createButton(video: HTMLVideoElement) {
  const button = document.createElement('button')
  button.className = BUTTON_CLASS
  button.type = 'button'
  button.textContent = '下载此视频'
  button.title = '发送到 Video Tool 下载'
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
  const activeVideos = new Set(visibleVideos())

  activeVideos.forEach(video => {
    const button = videoButtons.get(video) || createButton(video)
    positionButton(video, button)
  })

  document.querySelectorAll<HTMLButtonElement>(`.${BUTTON_CLASS}`).forEach(button => {
    const stillOwned = [...activeVideos].some(video => videoButtons.get(video) === button)
    if (!stillOwned) button.remove()
  })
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

function handleViewportChange() {
  closeCandidateMenu()
  scheduleButtonSync()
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
