import { detectCandidates, detectPlatform } from './detectors/index'
import { Candidate } from './detectors/types'

const BUTTON_CLASS = 'video-tool-download-button'
const MIN_VIDEO_WIDTH = 180
const MIN_VIDEO_HEIGHT = 120

let candidates: Candidate[] = []
let capturedCandidates: Candidate[] = []
let refreshTimer: number | null = null
let mutationObserver: MutationObserver | null = null
const videoButtons = new WeakMap<HTMLVideoElement, HTMLButtonElement>()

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

function bestCandidate(video?: HTMLVideoElement) {
  const direct = video ? candidateFromVideo(video) : null
  if (direct) return direct

  const sorted = [...capturedCandidates, ...candidates]
  const platform = detectPlatform()
  if (platform !== 'generic' && platform !== '') {
    sorted.sort((a, b) => Number(b.source === platform) - Number(a.source === platform))
  }
  return sorted[0] || null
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

  for (const candidate of [...capturedCandidates, ...detected]) {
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
