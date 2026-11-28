import type { Candidate } from './types.js'
import { BUTTON_CLASS, MENU_CLASS } from './content-types.js'
import type { PlatformVideoDetail } from './content-types.js'
import { injectStyles } from './content-styles.js'
import { youtubePageUrl, youtubePageKey } from './youtube-helpers.js'
import {
  isLikelyAudioUrl, isYoutubeMediaUrl, isSafeCandidateUrl,
  type PlaybackLimitation,
} from './shared-candidate-utils.js'
import {
  youtubeDetailCache, currentYouTubeVideoId, currentYouTubePageUrl, currentYouTubePageKey,
  youtubePageCandidate, cacheYoutubeDetail,
} from './content-youtube.js'
import {
  detectPlatform, detectCandidates, candidateFromVideo, candidatesFromPlatformDetail,
  mergeCandidateList, addCandidateToMap, candidatesForVideo,
  isUnusableCandidate, sortCandidateOptions, filterYoutubeCandidatesForCurrentPage,
  isYoutubePageCandidate, youtubeHasMediaCandidate, youtubeCandidateFormatSelector,
  candidateLooksAudioOnly, contentStableMediaUrl, candidateExtension,
  douyinCurrentFilename, primaryVisibleVideo,
  menuCandidateQualityParts, menuCandidateSizeLabel, menuCandidateFlagsLabel,
  menuCandidateTitleLabel, menuCandidateOptions,
  setStateAccessors,
} from './content-candidates.js'

// ===== State =====

let candidates: Candidate[] = []
let capturedCandidates: Candidate[] = []
let platformCandidates: Candidate[] = []
let refreshTimer: number | null = null
let periodicTimer: number | null = null
let scrollFrame: number | null = null
let fastScanTimer: number | null = null
let mutationObserver: MutationObserver | null = null
let activeMenu: HTMLDivElement | null = null
let activeMenuInteractionUntil = 0
let contextAlive = true
let extensionEnabled = true
let lastPageKey = ''
// Perf gating: a frame that has never contained a <video> does no candidate
// polling/SW round-trips (kills waste in ad/tracking iframes and video-less pages).
// Once a video is ever seen we behave exactly as before for that frame.
let sawVideo = false
// Dedup: skip re-posting an unchanged candidate list to the service worker so
// idle frames stop waking it every interval.
let lastSentCandidatesJson = ''
let pageLimitation: PlaybackLimitation | null = null
let limitationNotice: HTMLDivElement | null = null
let limitationNoticeKind: PlaybackLimitation | null = null
let limitationDismissed = false
const videoButtons = new WeakMap<HTMLVideoElement, HTMLButtonElement>()

setStateAccessors({
  getCandidates: () => candidates,
  getCapturedCandidates: () => capturedCandidates,
  getPlatformCandidates: () => platformCandidates,
})

// ===== Page state management =====

function currentPageKey() {
  if (detectPlatform() === 'youtube') {
    return currentYouTubePageKey() || currentYouTubePageUrl() || window.location.href
  }
  return window.location.href.split('#')[0]
}

function ensurePageStateCurrent() {
  const pageKey = currentPageKey()
  if (!lastPageKey) { lastPageKey = pageKey; return }
  if (pageKey === lastPageKey) return

  lastPageKey = pageKey
  candidates = []
  capturedCandidates = []
  lastSentCandidatesJson = ''
  pageLimitation = null
  limitationDismissed = false
  removeLimitationNotice()
  const platform = detectPlatform()
  if (platform !== 'douyin') {
    platformCandidates = []
  }
  if (platform === 'youtube') {
    const pageKey = currentYouTubePageKey()
    if (pageKey) {
      const cachedDetail = youtubeDetailCache.get(pageKey)
      if (cachedDetail) {
        const nextCandidates = candidatesFromPlatformDetail(cachedDetail)
        if (nextCandidates.length > 0) {
          platformCandidates = mergeCandidateList([...platformCandidates, ...nextCandidates])
        }
      }
    }
  }
  removeAllButtons()
  if (platform !== 'douyin') {
    void safeSendMessage({ type: 'PAGE_CHANGED', pageUrl: pageKey })
  }
}

// ===== YouTube session restore =====

function restoreYoutubeDetailFromSession() {
  try {
    const raw = sessionStorage.getItem('vt_yt_player')
    if (!raw) return
    const parsed = JSON.parse(raw)
    if (!parsed?.detail || !parsed?.href) return
    const storedKey = youtubePageKey(parsed.href)
    const currentKey = currentYouTubePageKey()
    if (!storedKey || !currentKey || storedKey !== currentKey) return
    if (youtubeDetailCache.has(storedKey)) return
    if (parsed.capturedAt && Date.now() - parsed.capturedAt > 10_000) return
    handlePlatformDetail(parsed.detail as PlatformVideoDetail)
  } catch {
    // ignore parse errors
  }
}

// ===== Platform detail handler =====

// The '__koru_platform_video' CustomEvent and the 'koru-platform-video' window
// message both cross an UNAUTHENTICATED boundary — any script in the page (incl.
// injected ads / XSS) can forge one. Validate download-URL sinks before they can
// become candidates the local downloader will fetch. pageUrl/referer are NOT
// validated here because the pipeline forces them to the real page URL, never a
// page-supplied value (see candidatesFromPlatformDetail).
const MAX_PLATFORM_FORMATS = 60
const MAX_PLATFORM_SUBTITLES = 40

function sanitizePlatformDetail(detail: PlatformVideoDetail): PlatformVideoDetail | null {
  if (!detail || typeof detail !== 'object') return null
  const clean: PlatformVideoDetail = { ...detail }
  if (Array.isArray(detail.formats)) {
    clean.formats = detail.formats
      .filter(format => format && typeof format === 'object')
      .slice(0, MAX_PLATFORM_FORMATS)
      // Keep url-less formats (YouTube itag-only, incl. empty-string urls from
      // SABR where the direct URL is absent); drop unsafe-url ones.
      .filter(format => !format.url || isSafeCandidateUrl(format.url))
      .map(format => (format.audioUrl != null && !isSafeCandidateUrl(format.audioUrl)
        ? { ...format, audioUrl: undefined }
        : format))
  } else {
    clean.formats = undefined
  }
  if (detail.url != null && !isSafeCandidateUrl(detail.url)) clean.url = undefined
  if (detail.audioUrl != null && !isSafeCandidateUrl(detail.audioUrl)) clean.audioUrl = undefined
  if (Array.isArray(detail.subtitles)) {
    clean.subtitles = detail.subtitles
      .filter(sub => sub && typeof sub === 'object' && isSafeCandidateUrl(sub.url))
      .slice(0, MAX_PLATFORM_SUBTITLES)
  }
  return clean
}

function handlePlatformDetail(detail?: PlatformVideoDetail) {
  if (!detail) return
  const safe = sanitizePlatformDetail(detail)
  if (!safe) return
  detail = safe
  const platform = detail.platform || detectPlatform()
  if (platform === 'youtube') {
    cacheYoutubeDetail(detail)
    if (!detail.pageUrl) return
    const detailPageKey = youtubePageKey(detail.pageUrl)
    const currentPageKey = currentYouTubePageKey()
    if (!detailPageKey) return
    if (currentPageKey && detailPageKey !== currentPageKey) return
  }
  const nextCandidates = candidatesFromPlatformDetail(detail)
  if (nextCandidates.length === 0) {
    // Subtitle-only: merge subtitles from detail into existing candidates
    if (detail.subtitles && detail.subtitles.length > 0 && platformCandidates.length > 0) {
      platformCandidates = platformCandidates.map(c =>
        c.subtitles && c.subtitles.length > 0
          ? c
          : { ...c, subtitles: detail.subtitles }
      )
      scheduleRefresh()
    }
    return
  }

  platformCandidates = mergeCandidateList([...platformCandidates, ...nextCandidates])
  if (platform === 'douyin' && platformCandidates.length > 80) {
    platformCandidates = [...platformCandidates]
      .sort((a, b) => (b.capturedAt || 0) - (a.capturedAt || 0))
      .slice(0, 80)
  }
  scheduleRefresh()
}

// ===== Service worker communication =====

async function loadCapturedCandidates() {
  try {
    const response = await safeSendMessage<{ candidates?: Candidate[] }>({ type: 'GET_TAB_CANDIDATES' })
    capturedCandidates = filterYoutubeCandidatesForCurrentPage(
      Array.isArray(response?.candidates) ? response.candidates as Candidate[] : [],
    )
  } catch {
    capturedCandidates = []
  }
}

async function safeSendMessage<T = unknown>(message: unknown): Promise<T | null> {
  if (!contextAlive) return null
  try {
    if (!chrome?.runtime?.id) { invalidateContext(); return null }
    return await chrome.runtime.sendMessage(message) as T
  } catch (error) {
    const text = String(error)
    if (text.includes('Extension context invalidated') || text.includes('message port closed')) {
      invalidateContext()
    }
    return null
  }
}

function sendCandidates() {
  if (!extensionEnabled) return
  const serialized = JSON.stringify(candidates)
  if (serialized === lastSentCandidatesJson) return           // unchanged — don't wake the SW
  if (candidates.length === 0 && lastSentCandidatesJson === '') return  // empty and nothing sent yet
  lastSentCandidatesJson = serialized
  void safeSendMessage({ type: 'DOWNLOAD_CANDIDATES', candidates })
}

// ===== Event listeners =====

window.addEventListener('__koru_platform_video', (event) => {
  handlePlatformDetail((event as CustomEvent<PlatformVideoDetail>).detail)
})

window.addEventListener('message', (event) => {
  if (event.source !== window) return
  if (event.data?.source !== 'koru-platform-video') return
  handlePlatformDetail(event.data.detail)
})

window.addEventListener('__koru_platform_limitation', (event) => {
  const detail = (event as CustomEvent<{ limitation?: PlaybackLimitation; href?: string }>).detail
  handlePlatformLimitation(detail?.limitation, detail?.href)
})

function handlePlatformLimitation(
  limitation: PlaybackLimitation | undefined,
  href?: string,
) {
  if (limitation !== 'mse' && limitation !== 'drm') return
  if (href && href.split('#')[0] !== currentPageKey()) {
    pageLimitation = null
    limitationDismissed = false
    removeLimitationNotice()
  }
  if (pageLimitation === 'drm' && limitation === 'mse') return
  if (pageLimitation === limitation) return
  pageLimitation = limitation
  limitationDismissed = false
  syncLimitationNotice()
}

if (chrome?.runtime?.onMessage) {
  chrome.runtime.onMessage.addListener((msg) => {
    if (msg.type === 'REFRESH_CANDIDATES') void refreshCandidates()
    if (msg.type === 'SET_HOST_ENABLED') setExtensionEnabled(Boolean(msg.enabled))
  })
}

// ===== Refresh loop =====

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

  if (platform !== 'youtube' && platform !== 'douyin') {
    for (const video of visibleVideos()) {
      const candidate = candidateFromVideo(video)
      if (candidate && !isUnusableCandidate(candidate, platform)) addCandidateToMap(byKey, candidate)
    }
  }

  const nextCandidates = [...byKey.values()].filter(candidate =>
    // 统一出口校验：平台 detail、DOM 发现的 <video src>、网络捕获都可能带进
    // 页面可控的 URL（例如指向 127.0.0.1 的地址），必须在这里一次性挡掉，
    // 而不是只在某一个来源上校验。
    isSafeCandidateUrl(candidate.url)
    && (!candidate.audioUrl || isSafeCandidateUrl(candidate.audioUrl)),
  )
  candidates = platform === 'youtube'
    ? sortCandidateOptions(filterYoutubeCandidatesForCurrentPage(nextCandidates), platform)
    : sortCandidateOptions(nextCandidates, platform)
  sendCandidates()
  syncVideoButtons()
  syncLimitationNotice()
}

function visibleVideos() {
  if (!extensionEnabled || !contextAlive) return []
  return [...document.querySelectorAll<HTMLVideoElement>('video')]
    .filter(video => {
      const rect = video.getBoundingClientRect()
      const visibleWidth = Math.min(rect.right, window.innerWidth) - Math.max(rect.left, 0)
      const visibleHeight = Math.min(rect.bottom, window.innerHeight) - Math.max(rect.top, 0)
      if (visibleWidth < 180 || visibleHeight < 120) return false
      const style = getComputedStyle(video)
      return style.visibility !== 'hidden' && style.display !== 'none'
    })
}

// ===== UI: Button creation & positioning =====

const VT_DOWNLOAD_ICON = '<svg viewBox="0 0 24 24"><path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/><polyline points="7 10 12 15 17 10"/><line x1="12" y1="15" x2="12" y2="3"/></svg>'

function createButton(video: HTMLVideoElement) {
  const button = document.createElement('button')
  button.className = BUTTON_CLASS + ' vt-btn'
  button.type = 'button'
  const isYoutube = detectPlatform() === 'youtube'
  const icon = document.createElement('span')
  icon.className = 'vt-btn__icon'
  icon.innerHTML = VT_DOWNLOAD_ICON
  const label = document.createElement('span')
  label.className = 'vt-btn__label'
  if (isYoutube) {
    label.textContent = '\u4e0b\u8f7d...'
    button.title = '\u6b63\u5728\u83b7\u53d6\u89c6\u9891\u4fe1\u606f...'
    button.dataset.vtWaitingSince = String(Date.now())
  } else {
    label.textContent = '\u4e0b\u8f7d\u6b64\u89c6\u9891'
    button.title = '\u53d1\u9001\u5230 Koru \u4e0b\u8f7d'
  }
  button.append(icon, label)
  button.addEventListener('click', event => {
    event.preventDefault()
    event.stopPropagation()
    void downloadVideo(video, button)
  })

  document.documentElement.appendChild(button)
  videoButtons.set(video, button)
  return button
}

function positionButton(video: HTMLVideoElement, button: HTMLButtonElement) {
  const rect = video.getBoundingClientRect()
  if (rect.width < 180 || rect.height < 120 || rect.bottom <= 0 || rect.right <= 0
    || rect.top >= window.innerHeight || rect.left >= window.innerWidth) {
    button.style.display = 'none'
    return
  }
  const buttonWidth = button.offsetWidth || 92
  button.style.display = 'inline-flex'
  button.style.left = `${Math.max(8, rect.right - buttonWidth - 12)}px`
  button.style.top = `${Math.max(8, rect.top + 12)}px`
}

// ===== UI: Button sync =====

function youtubeButtonReady(video?: HTMLVideoElement) {
  return youtubeHasMediaCandidate(candidatesForVideo(video))
}

function syncVideoButtons() {
  if (!extensionEnabled || !contextAlive) { removeAllButtons(); return }
  ensurePageStateCurrent()
  if (detectPlatform() === 'youtube' && !currentYouTubePageUrl()) { removeAllButtons(); return }
  const pageKey = currentPageKey()
  const targetVideo = primaryVisibleVideo()
  if (!targetVideo) { removeAllButtons(); return }

  const isYoutube = detectPlatform() === 'youtube'
  if (isYoutube && !youtubeButtonReady(targetVideo)) {
    const existingButton = videoButtons.get(targetVideo)
    if (existingButton?.isConnected) {
      const age = Date.now() - (Number(existingButton.dataset.vtWaitingSince) || 0)
      if (age < 5000) {
        const lbl = existingButton.querySelector('.vt-btn__label')
        if (lbl) lbl.textContent = '\u4e0b\u8f7d...'
        existingButton.title = '\u6b63\u5728\u83b7\u53d6\u89c6\u9891\u4fe1\u606f...'
        positionButton(targetVideo, existingButton)
        return
      }
      existingButton.remove()
      videoButtons.delete(targetVideo)
    }
    document.querySelectorAll<HTMLButtonElement>(`.${BUTTON_CLASS}`).forEach(button => {
      if (button.dataset.videoToolPageKey !== pageKey) button.remove()
    })
    scheduleRefresh(350)
    return
  }

  const activeVideos = new Set([targetVideo])
  activeVideos.forEach(video => {
    let button = videoButtons.get(video)
    if (!button || !button.isConnected || button.dataset.videoToolPageKey !== pageKey) {
      button?.remove()
      videoButtons.delete(video)
      button = createButton(video)
    }
    button.dataset.videoToolPageKey = pageKey
    if (isYoutube && button.dataset.vtWaitingSince) {
      const lbl = button.querySelector('.vt-btn__label')
      if (lbl) lbl.textContent = '\u4e0b\u8f7d\u6b64\u89c6\u9891'
      button.title = '\u53d1\u9001\u5230 Koru \u4e0b\u8f7d'
      delete button.dataset.vtWaitingSince
    }
    positionButton(video, button)
  })

  document.querySelectorAll<HTMLButtonElement>(`.${BUTTON_CLASS}`).forEach(button => {
    const stillOwned = [...activeVideos].some(video => videoButtons.get(video) === button)
    if (!stillOwned || button.dataset.videoToolPageKey !== pageKey) button.remove()
  })
}

// ===== UI: Menu =====

/** 菜单里最高的那一档（只在候选带 height 时可用），用于打「最高」标记。 */
function bestQualityIndex(options: Candidate[]): number {
  let best = -1
  let bestHeight = 0
  options.forEach((candidate, index) => {
    if (candidateLooksAudioOnly(candidate)) return
    const height = Number(candidate.height || 0)
    if (height > bestHeight) {
      bestHeight = height
      best = index
    }
  })
  return best
}

/**
 * 菜单标题栏：视频标题只在这里出现一次。
 *
 * 之前每行都重复同一个标题，既挤掉了真正有区分度的规格信息，又让菜单显得很啰嗦。
 */
function buildMenuHeader(titleText: string, count: number): HTMLElement {
  const head = document.createElement('div')
  head.className = 'vt-menu__head'

  const icon = document.createElement('span')
  icon.className = 'vt-menu__head-icon'
  icon.innerHTML = VT_DOWNLOAD_ICON

  const title = document.createElement('span')
  title.className = 'vt-menu__head-title'
  title.textContent = titleText

  const countText = document.createElement('span')
  countText.className = 'vt-menu__head-count'
  countText.textContent = `${count} 项`

  head.append(icon, title, countText)
  return head
}

function menuCompactSpec(candidate: Candidate): string {
  const parts: string[] = []
  if (candidate.fps && candidate.fps > 0) parts.push(`${Math.round(candidate.fps)}fps`)
  if (candidate.bitrate && candidate.bitrate > 0) parts.push(`${Math.round(candidate.bitrate / 1000)} kbps`)
  return parts.join(' \u00b7 ')
}

function showCandidateMenu(button: HTMLButtonElement, options: Candidate[], video?: HTMLVideoElement) {
  closeCandidateMenu()
  const visibleOptions = menuCandidateOptions(options)
  if (visibleOptions.length === 0) return

  const menu = document.createElement('div')
  menu.className = MENU_CLASS + ' vt-menu'
  // 视频标题对所有选项都一样，逐行重复只会挤掉真正有区分度的信息；
  // 收进原生 tooltip，菜单里只留清晰度与规格。
  menu.title = menuCandidateTitleLabel(visibleOptions[0])
  // Cap the menu at the video frame height (clamped to the viewport). Height is
  // left to the content (auto) so the menu hugs its items with no trailing blank
  // space; once it exceeds this cap, overflow-y:auto shows a scrollbar.
  const videoHeight = Math.round(video?.getBoundingClientRect().height || 0)
  const viewportCap = Math.max(160, window.innerHeight - 24)
  menu.style.maxHeight = `${videoHeight > 0 ? Math.min(videoHeight, viewportCap) : viewportCap}px`

  menu.addEventListener('wheel', markActiveMenuInteraction, { passive: true })
  menu.addEventListener('touchmove', markActiveMenuInteraction, { passive: true })

  // 标题对所有选项都一样，只放在标题栏里（单选时也要有，用户需要确认是哪条视频）
  menu.appendChild(buildMenuHeader(menuCandidateTitleLabel(visibleOptions[0]), visibleOptions.length))

  const best = visibleOptions.length > 1 ? bestQualityIndex(visibleOptions) : -1
  const groups = new Map<string, {
    label: string
    items: Array<{ candidate: Candidate; index: number; codec: string }>
  }>()

  visibleOptions.forEach((candidate, index) => {
    const { label, codec } = menuCandidateQualityParts(candidate, index)
    const groupLabel = label.trim().toUpperCase() || '其他'
    let group = groups.get(groupLabel)
    if (!group) {
      group = { label: groupLabel, items: [] }
      groups.set(groupLabel, group)
    }
    group.items.push({ candidate, index, codec })
  })

  groups.forEach(group => {
    const section = document.createElement('section')
    section.className = 'vt-menu__group'

    const groupHead = document.createElement('div')
    groupHead.className = 'vt-menu__group-head'
    const groupLabel = document.createElement('span')
    groupLabel.className = 'vt-menu__group-label'
    groupLabel.textContent = group.label
    groupHead.appendChild(groupLabel)
    if (group.items.length > 1) {
      const groupCount = document.createElement('span')
      groupCount.className = 'vt-menu__group-count'
      groupCount.textContent = `${group.items.length} 个版本`
      groupHead.appendChild(groupCount)
    }
    section.appendChild(groupHead)

    group.items.forEach(({ candidate, index, codec }) => {
      const isAudio = candidateLooksAudioOnly(candidate)
      const specText = menuCompactSpec(candidate)
      const sizeText = menuCandidateSizeLabel(candidate)
      const flagsText = menuCandidateFlagsLabel(candidate)
      const extension = candidateExtension(candidate)

      const item = document.createElement('button')
      item.type = 'button'
      item.className = `vt-menu__item${index === best ? ' vt-menu__item--best' : ''}`
      item.setAttribute(
        'aria-label',
        [group.label, codec || (isAudio ? '音频' : '标准'), specText, flagsText, extension, sizeText].filter(Boolean).join('，'),
      )

      const codecLabel = document.createElement('span')
      codecLabel.className = 'vt-menu__codec'
      codecLabel.textContent = codec || (isAudio ? '音轨' : '标准')

      const info = document.createElement('span')
      info.className = 'vt-menu__spec'
      info.textContent = specText

      const aside = document.createElement('span')
      aside.className = 'vt-menu__aside'
      if (flagsText) {
        const flag = document.createElement('span')
        flag.className = 'vt-menu__flag'
        flag.textContent = flagsText
        aside.appendChild(flag)
      }
      if (extension) {
        const format = document.createElement('span')
        format.className = 'vt-menu__format'
        format.textContent = extension
        aside.appendChild(format)
      }
      if (sizeText) {
        const size = document.createElement('span')
        size.className = 'vt-menu__size'
        size.textContent = sizeText
        aside.appendChild(size)
      }
      if (index === best) {
        const badge = document.createElement('span')
        badge.className = 'vt-menu__badge vt-menu__badge--best'
        badge.textContent = '最高'
        aside.appendChild(badge)
      }

      item.append(codecLabel, info, aside)
      item.addEventListener('click', event => {
        event.preventDefault()
        event.stopPropagation()
        sendDownloadCandidate(candidate)
      })
      section.appendChild(item)
    })

    menu.appendChild(section)
  })

  document.documentElement.appendChild(menu)
  activeMenu = menu

  const rect = button.getBoundingClientRect()
  const menuWidth = menu.offsetWidth || 280
  const menuHeight = menu.offsetHeight
  menu.style.left = `${Math.max(8, Math.min(window.innerWidth - menuWidth - 8, rect.right - menuWidth))}px`
  menu.style.top = `${Math.max(8, Math.min(window.innerHeight - menuHeight - 8, rect.bottom + 6))}px`
  window.setTimeout(() => document.addEventListener('pointerdown', closeCandidateMenuOnOutside, true), 0)
}

function closeCandidateMenu() {
  activeMenu?.remove()
  activeMenu = null
  activeMenuInteractionUntil = 0
  document.removeEventListener('pointerdown', closeCandidateMenuOnOutside, true)
}

// ===== Playback limitation notice (MSE / DRM) =====

const LIMITATION_COPY: Record<PlaybackLimitation, { title: string; text: string }> = {
  mse: {
    title: '该站点使用 MSE 播放',
    text: 'Koru 暂时抓不到完整视频，可尝试切换原始播放源。',
  },
  drm: {
    title: '该视频受 DRM 保护',
    text: '受保护内容无法直接下载。',
  },
}

function updateLimitationNotice(kind: PlaybackLimitation) {
  if (!limitationNotice) {
    const notice = document.createElement('div')
    notice.className = 'vt-notice'
    notice.setAttribute('role', 'status')
    notice.setAttribute('aria-live', 'polite')

    const icon = document.createElement('span')
    icon.className = 'vt-notice__icon'
    icon.innerHTML = '<svg viewBox="0 0 24 24"><path d="M12 9v4"/><path d="M12 17h.01"/><path d="M10.3 3.9 2.3 18a2 2 0 0 0 1.7 3h16a2 2 0 0 0 1.7-3L13.7 3.9a2 2 0 0 0-3.4 0Z"/></svg>'

    const body = document.createElement('div')
    body.className = 'vt-notice__body'
    const title = document.createElement('div')
    title.className = 'vt-notice__title'
    const text = document.createElement('div')
    text.className = 'vt-notice__text'
    body.append(title, text)

    const close = document.createElement('button')
    close.type = 'button'
    close.className = 'vt-notice__close'
    close.setAttribute('aria-label', '关闭提示')
    close.textContent = '\u00d7'
    close.addEventListener('click', event => {
      event.preventDefault()
      event.stopPropagation()
      limitationDismissed = true
      removeLimitationNotice()
    })

    notice.append(icon, body, close)
    document.documentElement.appendChild(notice)
    limitationNotice = notice
  }
  limitationNoticeKind = kind
  const copy = LIMITATION_COPY[kind]
  const title = limitationNotice.querySelector<HTMLElement>('.vt-notice__title')
  const text = limitationNotice.querySelector<HTMLElement>('.vt-notice__text')
  if (title) title.textContent = copy.title
  if (text) text.textContent = copy.text
}

function removeLimitationNotice() {
  limitationNotice?.remove()
  limitationNotice = null
  limitationNoticeKind = null
}

function syncLimitationNotice() {
  if (!extensionEnabled || !contextAlive || !pageLimitation
    || limitationDismissed || candidates.length > 0 || !primaryVisibleVideo()) {
    removeLimitationNotice()
    return
  }
  if (!limitationNotice?.isConnected || limitationNoticeKind !== pageLimitation) {
    removeLimitationNotice()
    updateLimitationNotice(pageLimitation)
  }
}

function closeCandidateMenuOnOutside(event: PointerEvent) {
  if (!activeMenu) return
  const target = event.target as Node | null
  if (target && activeMenu.contains(target)) return
  closeCandidateMenu()
}

function markActiveMenuInteraction(event: Event) {
  activeMenuInteractionUntil = Date.now() + 650
  event.stopPropagation()
}

// ===== Download =====

function isSyntheticYoutubeFormatUrl(url: string) {
  return url.startsWith('koru://youtube-format/')
}

function effectiveDownloadUrl(candidate: Candidate) {
  if (candidate.source === 'youtube') {
    if (isYoutubeMediaUrl(candidate.url) && !isSyntheticYoutubeFormatUrl(candidate.url)) {
      return candidate.url
    }
    return effectivePageUrl(candidate)
  }
  return candidate.url
}

function effectivePageUrl(candidate: Candidate) {
  if (candidate.source === 'youtube') {
    return youtubePageUrl(candidate.pageUrl)
      || youtubePageUrl(candidate.url)
      || currentYouTubePageUrl()
      || window.location.href
  }
  return candidate.pageUrl || window.location.href
}

function sendDownloadCandidate(candidate: Candidate) {
  closeCandidateMenu()
  const filename = candidate.source === 'douyin'
    ? (candidateLooksAudioOnly(candidate)
      ? candidate.filename
      : douyinCurrentFilename(primaryVisibleVideo() || undefined) || candidate.filename)
    : candidate.filename
  const ext = filename.split('.').pop()?.toLowerCase() || ''
  const outputFormat = (ext === 'mkv' || ext === 'mp4' || ext === 'mp3') ? ext : undefined
  void safeSendMessage({
    type: 'DOWNLOAD_NOW',
    url: effectiveDownloadUrl(candidate),
    filename,
    platform: candidate.source,
    audioUrl: candidate.audioUrl,
    requestHeaders: candidate.requestHeaders,
    audioRequestHeaders: candidate.audioRequestHeaders,
    pageUrl: effectivePageUrl(candidate),
    referer: effectivePageUrl(candidate),
    formatSelector: candidate.formatSelector || youtubeCandidateFormatSelector(candidate),
    contentLength: candidate.contentLength,
    outputFormat,
    subtitles: candidate.subtitles,
  })
}

function waitFor(milliseconds: number) {
  return new Promise<void>(resolve => window.setTimeout(resolve, milliseconds))
}

async function downloadVideo(video: HTMLVideoElement, button: HTMLButtonElement) {
  if (!extensionEnabled || !contextAlive) return
  await refreshCandidates()
  let options = candidatesForVideo(video)
  if (detectPlatform() === 'youtube' && !youtubeHasMediaCandidate(options)) {
    requestYouTubePlayerRefresh()
    for (const delay of [180, 360, 700, 1100]) {
      await waitFor(delay)
      if (!extensionEnabled || !contextAlive) return
      await refreshCandidates()
      options = candidatesForVideo(video)
      if (youtubeHasMediaCandidate(options)) break
    }
  }
  if (options.length === 0) return
  if (options.length === 1 && detectPlatform() !== 'douyin' && detectPlatform() !== 'youtube') {
    sendDownloadCandidate(options[0])
    return
  }
  showCandidateMenu(button, options, video)
}

// ===== Scheduling & observers =====

function requestYouTubePlayerRefresh() {
  if (detectPlatform() !== 'youtube') return
  window.dispatchEvent(new CustomEvent('__video_tool_refresh_youtube_player'))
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
    if (activeMenu) { scheduleButtonSync(); return }
    if (eventTargetsActiveMenu(event) || Date.now() < activeMenuInteractionUntil) return
  }
  closeCandidateMenu()
  scheduleButtonSync()
  if (detectPlatform() === 'douyin') scheduleRefresh(120)
}

function handlePageNavigation() {
  if (detectPlatform() === 'youtube') requestYouTubePlayerRefresh()
  ensurePageStateCurrent()
  startFastButtonScan()
  scheduleButtonSync()
  scheduleRefresh(detectPlatform() === 'youtube' ? 0 : 250)
}

function removeAllButtons() {
  closeCandidateMenu()
  document.querySelectorAll<HTMLButtonElement>(`.${BUTTON_CLASS}`).forEach(button => button.remove())
}

function teardown() {
  if (refreshTimer !== null) { window.clearTimeout(refreshTimer); refreshTimer = null }
  if (periodicTimer !== null) { window.clearInterval(periodicTimer); periodicTimer = null }
  if (fastScanTimer !== null) { window.clearInterval(fastScanTimer); fastScanTimer = null }
  if (scrollFrame !== null) { window.cancelAnimationFrame(scrollFrame); scrollFrame = null }
  mutationObserver?.disconnect()
  mutationObserver = null
  removeAllButtons()
  removeLimitationNotice()
}

function invalidateContext() {
  contextAlive = false
  teardown()
}

function setExtensionEnabled(enabled: boolean) {
  extensionEnabled = enabled
  if (!enabled) { teardown(); removeLimitationNotice() }
  else { contextAlive = true; startObservers(); scheduleRefresh(0) }
}

function nodeTouchesVideo(node: Node): boolean {
  if (!(node instanceof HTMLElement)) return false
  return node.tagName === 'VIDEO' || node.tagName === 'SOURCE'
    || node.querySelector?.('video, source') != null
}

function mutationsTouchVideo(records: MutationRecord[]): boolean {
  for (const record of records) {
    for (const node of record.addedNodes) if (nodeTouchesVideo(node)) return true
    for (const node of record.removedNodes) if (nodeTouchesVideo(node)) return true
  }
  return false
}

function startObservers() {
  if (!extensionEnabled || !contextAlive) return
  syncVideoButtons()
  if (!mutationObserver && document.documentElement) {
    mutationObserver = new MutationObserver((records) => {
      scheduleButtonSync()
      // Before this frame has ever had a video, only refresh when a mutation
      // actually adds/removes a <video>/<source> — skips full-refresh churn in
      // video-less frames. Once a video exists, behave as before (refresh on any change).
      if (!sawVideo) {
        if (!mutationsTouchVideo(records)) return
        sawVideo = true
      }
      scheduleRefresh(700)
    })
    mutationObserver.observe(document.documentElement, { childList: true, subtree: true })
  }
  if (periodicTimer === null) {
    periodicTimer = window.setInterval(() => {
      // Skip the poll (and its two SW round-trips) entirely in frames that have
      // never contained a video; start once one appears.
      if (!sawVideo) {
        if (!document.querySelector('video')) return
        sawVideo = true
      }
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
      if (fastScanTimer !== null) { window.clearInterval(fastScanTimer); fastScanTimer = null }
      return
    }
    syncVideoButtons()
  }, 200)
}

// ===== Init =====

async function init() {
  injectStyles()
  window.addEventListener('scroll', handleViewportChange, true)
  window.addEventListener('resize', handleViewportChange)
  window.addEventListener('popstate', handlePageNavigation)
  window.addEventListener('hashchange', handlePageNavigation)
  window.addEventListener('yt-navigate-start', handlePageNavigation)
  window.addEventListener('yt-page-data-updated', handlePageNavigation)
  window.addEventListener('yt-navigate-finish', handlePageNavigation)

  // 先拿一次权威开关状态再动手：全局/本站 OFF 时不注册观察者、不注入按钮。
  // 取不到状态(扩展上下文失效等)时按"启用"处理，与原有行为一致。
  const state = await safeSendMessage<{ enabled?: boolean }>({ type: 'GET_HOST_STATE' })
  if (state?.enabled === false) {
    setExtensionEnabled(false)
    return
  }

  startObservers()

  if (detectPlatform() === 'youtube') {
    restoreYoutubeDetailFromSession()
  }

  scheduleRefresh(0)
}

window.addEventListener('beforeunload', teardown)
if (document.readyState === 'loading') {
  document.addEventListener('DOMContentLoaded', () => {
    syncVideoButtons()
    scheduleRefresh(0)
  }, { once: true })
}
void init()
