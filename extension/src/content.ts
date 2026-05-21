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
const MIN_VIDEO_WIDTH = 180
const MIN_VIDEO_HEIGHT = 120

let candidates: Candidate[] = []
let capturedCandidates: Candidate[] = []
let platformCandidates: Candidate[] = []
let refreshTimer: number | null = null
let mutationObserver: MutationObserver | null = null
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

  if (video?.src) {
    items.push({
      url: video.src,
      filename: `douyin_${Date.now()}.mp4`,
      mimeType: 'video/mp4',
      source: 'douyin',
    })
  }

  const awemeMatch = /aweme_id["']:\s*["'](\d+)["']/.exec(document.documentElement.innerHTML)
  if (awemeMatch) {
    items.push({
      url: window.location.href,
      filename: `douyin_${awemeMatch[1]}.mp4`,
      mimeType: 'video/mp4',
      source: 'douyin',
    })
  }

  return uniqueCandidates(items)
}

function detectXiaohongshu(): Candidate[] {
  const items: Candidate[] = []
  const video = document.querySelector<HTMLVideoElement>('video')
  const html = document.documentElement.innerHTML

  if (video?.src) {
    items.push({
      url: video.src,
      filename: `xiaohongshu_${Date.now()}.mp4`,
      mimeType: 'video/mp4',
      source: 'xiaohongshu',
    })
  }

  const noteMatch = /\/explore\/([a-f0-9]+)/.exec(window.location.pathname)
  if (noteMatch) {
    items.push({
      url: window.location.href,
      filename: `xiaohongshu_${noteMatch[1]}.mp4`,
      mimeType: 'video/mp4',
      source: 'xiaohongshu',
    })
  }

  extractUrlsFromText(html).forEach(url => {
    if (!/xhscdn\.com|sns-video/i.test(url)) return
    items.push({
      url,
      filename: `xiaohongshu_${Date.now()}.mp4`,
      mimeType: 'video/mp4',
      source: 'xiaohongshu',
    })
  })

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
    byKey.set(`${candidate.source}:${candidate.url}:${candidate.audioUrl || ''}`, candidate)
  }
  return [...byKey.values()]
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
    const response = await chrome.runtime.sendMessage({ type: 'GET_TAB_CANDIDATES' })
    capturedCandidates = Array.isArray(response?.candidates) ? response.candidates as Candidate[] : []
  } catch {
    capturedCandidates = []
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
  const direct = video ? candidateFromVideo(video) : null
  const sorted = direct
    ? [direct, ...platformCandidates, ...capturedCandidates, ...candidates]
    : [...platformCandidates, ...capturedCandidates, ...candidates]
  const platform = detectPlatform()
  sorted.sort((a, b) => candidateScore(b, platform) - candidateScore(a, platform))
  return sorted[0] || null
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

function visibleVideos() {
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
  if (candidates.length > 0) {
    chrome.runtime.sendMessage({ type: 'DOWNLOAD_CANDIDATES', candidates })
  }
}

async function refreshCandidates() {
  await loadCapturedCandidates()
  const detected = detectCandidates()
  const byKey = new Map<string, Candidate>()

  for (const candidate of [...platformCandidates, ...capturedCandidates, ...detected]) {
    if (isLikelyAudioUrl(candidate.url)) continue
    byKey.set(`${candidate.source}:${candidate.url}`, candidate)
  }
  for (const video of visibleVideos()) {
    const candidate = candidateFromVideo(video)
    if (candidate) byKey.set(`${candidate.source}:${candidate.url}`, candidate)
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
    void downloadVideo(video)
  })

  document.documentElement.appendChild(button)
  videoButtons.set(video, button)
  return button
}

async function downloadVideo(video: HTMLVideoElement) {
  await refreshCandidates()
  const candidate = bestCandidate(video)
    if (!candidate) return

    chrome.runtime.sendMessage({
      type: 'DOWNLOAD_NOW',
      url: candidate.url,
      filename: candidate.filename,
      platform: candidate.source,
      audioUrl: candidate.audioUrl,
      pageUrl: window.location.href,
      referer: candidate.referer || window.location.href,
    })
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

function scheduleRefresh() {
  if (refreshTimer !== null) window.clearTimeout(refreshTimer)
  refreshTimer = window.setTimeout(refreshCandidates, 250)
}

refreshCandidates()

window.addEventListener('scroll', syncVideoButtons, true)
window.addEventListener('resize', syncVideoButtons)
window.setInterval(() => {
  refreshCandidates()
}, 2500)

mutationObserver = new MutationObserver(scheduleRefresh)
mutationObserver.observe(document.documentElement, {
  childList: true,
  subtree: true,
  attributes: true,
  attributeFilter: ['src', 'style', 'class'],
})

chrome.runtime.onMessage.addListener((msg) => {
  if (msg.type === 'REFRESH_CANDIDATES') {
    void refreshCandidates()
  }
})

window.addEventListener('beforeunload', () => {
  mutationObserver?.disconnect()
})
