const VT_STYLES = `
:root {
  --vt-stone-900: #161618;
  --vt-stone-800: #232326;
  --vt-stone-750: #2a2a2e;
  --vt-stone-700: #333338;
  --vt-stone-600: #4a4a52;
  --vt-stone-500: #6b6b76;
  --vt-stone-400: #8e8e9a;
  --vt-stone-300: #b0b0bb;
  --vt-stone-200: #d1d1d8;
  --vt-stone-100: #ebebef;
  --vt-success: #22c55e;
}
.vt-btn {
  position: fixed;
  z-index: 2147483647;
  display: none;
  height: 32px;
  padding: 0 14px;
  border: 1px solid var(--vt-stone-600);
  border-radius: 8px;
  color: #fff;
  background: var(--vt-stone-800);
  box-shadow: 0 2px 8px rgba(0,0,0,0.3), 0 8px 24px rgba(0,0,0,0.2), inset 0 1px 0 rgba(255,255,255,0.05);
  cursor: pointer;
  font: 500 13px/32px "DM Sans","Microsoft YaHei UI","Segoe UI",sans-serif;
  letter-spacing: 0;
  white-space: nowrap;
  transition: all 0.2s cubic-bezier(0.4,0,0.2,1);
}
.vt-btn::before {
  content: '';
  position: absolute;
  inset: 0;
  border-radius: inherit;
  background: linear-gradient(180deg, rgba(255,255,255,0.06) 0%, transparent 50%);
  pointer-events: none;
}
.vt-btn:hover {
  border-color: var(--vt-stone-400);
  box-shadow: 0 2px 8px rgba(0,0,0,0.3), 0 8px 28px rgba(0,0,0,0.25), inset 0 1px 0 rgba(255,255,255,0.07);
  transform: translateY(-1px);
}
.vt-btn:active {
  transform: translateY(0);
  box-shadow: 0 1px 2px rgba(0,0,0,0.4), inset 0 1px 3px rgba(0,0,0,0.2);
}
.vt-btn--loading {
  pointer-events: none;
  opacity: 0.85;
}
.vt-btn--loading::after {
  content: '';
  display: inline-block;
  width: 14px;
  height: 14px;
  border: 2px solid rgba(255,255,255,0.25);
  border-top-color: #fff;
  border-radius: 50%;
  animation: vt-spin 0.7s linear infinite;
  margin-right: 6px;
  vertical-align: middle;
}
.vt-btn--done {
  color: var(--vt-success);
  background: rgba(34,197,94,0.1);
  border-color: rgba(34,197,94,0.25);
}
@keyframes vt-spin {
  to { transform: rotate(360deg); }
}

.vt-menu {
  all: initial;
  position: fixed;
  z-index: 2147483647;
  min-width: 280px;
  max-width: min(520px, 90vw);
  width: fit-content;
  display: block;
  box-sizing: border-box;
  padding: 6px;
  overflow-y: auto;
  overscroll-behavior: contain;
  color: #1a1a1a;
  background: #fff;
  border: 1px solid #e0e0e0;
  border-radius: 10px;
  box-shadow: 0 4px 12px rgba(0,0,0,0.08), 0 12px 32px rgba(0,0,0,0.12);
  pointer-events: auto;
  font: 400 12px/1.35 "DM Sans","Microsoft YaHei UI","Segoe UI",sans-serif;
  animation: vt-dropdown-in 0.25s cubic-bezier(0.34,1.56,0.64,1) both;
}
.vt-menu::-webkit-scrollbar { width: 5px; }
.vt-menu::-webkit-scrollbar-track { background: transparent; }
.vt-menu::-webkit-scrollbar-thumb { background: #d0d0d0; border-radius: 10px; }
.vt-menu__head {
  padding: 10px 14px 8px;
  border-bottom: 1px solid #eee;
  display: flex;
  align-items: center;
  justify-content: space-between;
}
.vt-menu__head-left {
  display: flex;
  align-items: center;
  gap: 8px;
}
.vt-menu__head-icon {
  width: 24px;
  height: 24px;
  border-radius: 5px;
  background: rgba(217,69,38,0.08);
  display: flex;
  align-items: center;
  justify-content: center;
}
.vt-menu__head-icon svg {
  width: 14px;
  height: 14px;
  stroke: #d94526;
  fill: none;
  stroke-width: 1.8;
  stroke-linecap: round;
  stroke-linejoin: round;
}
.vt-menu__head-title {
  font-size: 12px;
  font-weight: 500;
  color: #1a1a1a;
}
.vt-menu__head-count {
  font-size: 11px;
  color: #999;
  font-weight: 400;
}
.vt-menu__head-close {
  width: 22px;
  height: 22px;
  border: none;
  background: transparent;
  color: #999;
  cursor: pointer;
  border-radius: 4px;
  display: flex;
  align-items: center;
  justify-content: center;
  transition: all 0.15s;
}
.vt-menu__head-close:hover {
  background: #f0f0f0;
  color: #333;
}
.vt-menu__head-close svg {
  width: 12px;
  height: 12px;
  stroke: currentColor;
  fill: none;
  stroke-width: 1.8;
  stroke-linecap: round;
}
.vt-menu__list {
  padding: 4px 0;
}
.vt-menu__item {
  all: unset;
  display: grid;
  gap: 2px;
  width: 100%;
  min-height: 36px;
  padding: 6px 12px;
  box-sizing: border-box;
  border-radius: 6px;
  color: #1a1a1a;
  background: transparent;
  cursor: pointer;
  text-align: left;
  letter-spacing: 0;
  font: 400 12px/1.35 "DM Sans","Microsoft YaHei UI","Segoe UI",sans-serif;
  transition: background 0.12s;
}
.vt-menu__item:hover {
  background: #f5f5f5;
}
.vt-menu__item:active {
  background: #eaeaea;
}
.vt-menu__quality {
  align-self: center;
  min-width: 44px;
  height: 24px;
  padding: 0 8px;
  border-radius: 5px;
  display: flex;
  align-items: center;
  justify-content: center;
  font-size: 11px;
  font-weight: 600;
  letter-spacing: 0.3px;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.vt-menu__quality--4k {
  background: rgba(217,69,38,0.08);
  color: #d94526;
  border: 1px solid rgba(217,69,38,0.15);
}
.vt-menu__quality--1080 {
  background: rgba(34,197,94,0.06);
  color: #16a34a;
  border: 1px solid rgba(34,197,94,0.12);
}
.vt-menu__quality--720 {
  background: rgba(99,102,241,0.06);
  color: #6366f1;
  border: 1px solid rgba(99,102,241,0.12);
}
.vt-menu__quality--480 {
  background: #f5f5f5;
  color: #888;
  border: 1px solid #e0e0e0;
}
.vt-menu__quality--audio {
  background: rgba(245,158,11,0.06);
  color: #d97706;
  border: 1px solid rgba(245,158,11,0.12);
}
.vt-menu__quality--default {
  background: #f5f5f5;
  color: #666;
  border: 1px solid #e0e0e0;
}
.vt-menu__info {
  min-width: 0;
  display: grid;
  gap: 1px;
  padding-left: 4px;
}
.vt-menu__title {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  color: #1a1a1a;
  font-size: 12px;
}
.vt-menu__meta {
  overflow: hidden;
  color: #999;
  white-space: nowrap;
  text-overflow: ellipsis;
  font-size: 11px;
}
.vt-menu__meta--4k { color: #d94526; }
.vt-menu__meta--1080 { color: #16a34a; }
.vt-menu__meta--720 { color: #6366f1; }
.vt-menu__meta--480 { color: #888; }
.vt-menu__meta--audio { color: #d97706; }
.vt-menu__meta--default { color: #888; }
.vt-menu__sep {
  height: 1px;
  background: #eee;
  margin: 4px 12px;
}
.vt-menu__foot {
  padding: 8px 14px;
  border-top: 1px solid #eee;
  display: flex;
  align-items: center;
  justify-content: space-between;
}
.vt-menu__foot-hint {
  font-size: 11px;
  color: #aaa;
  display: flex;
  align-items: center;
  gap: 4px;
}
.vt-menu__foot-hint kbd {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  min-width: 16px;
  height: 16px;
  padding: 0 3px;
  border-radius: 3px;
  background: #f5f5f5;
  border: 1px solid #e0e0e0;
  font-family: inherit;
  font-size: 10px;
  color: #888;
  line-height: 1;
}
.vt-menu__foot-btn {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  height: 26px;
  padding: 0 10px;
  border: 1px solid #e0e0e0;
  border-radius: 5px;
  background: #fff;
  color: #1a1a1a;
  font-family: inherit;
  font-size: 12px;
  font-weight: 500;
  cursor: pointer;
  transition: all 0.15s;
}
.vt-menu__foot-btn:hover {
  background: #f5f5f5;
}
.vt-menu__foot-btn svg {
  width: 12px;
  height: 12px;
  stroke: currentColor;
  fill: none;
  stroke-width: 1.8;
  stroke-linecap: round;
  stroke-linejoin: round;
}
.vt-menu__empty {
  padding: 28px 24px;
  text-align: center;
}
.vt-menu__empty-icon {
  width: 40px;
  height: 40px;
  border-radius: 50%;
  background: #f5f5f5;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  margin-bottom: 10px;
  color: #bbb;
}
.vt-menu__empty-icon svg {
  width: 20px;
  height: 20px;
  stroke: currentColor;
  fill: none;
  stroke-width: 1.5;
  stroke-linecap: round;
  stroke-linejoin: round;
}
.vt-menu__empty-title {
  font-size: 12px;
  font-weight: 500;
  color: #888;
  margin-bottom: 4px;
}
.vt-menu__empty-desc {
  font-size: 11px;
  color: #aaa;
  line-height: 1.5;
}
@keyframes vt-dropdown-in {
  from { opacity: 0; transform: translateY(-8px) scale(0.97); }
  to   { opacity: 1; transform: translateY(0) scale(1); }
}
`;

let vtStylesInjected = false;
function injectStyles(): void {
  if (vtStylesInjected) return;
  if (document.querySelector('style[data-vt-injected]')) {
    vtStylesInjected = true;
    return;
  }
  const style = document.createElement('style');
  style.dataset.vtInjected = '';
  style.textContent = VT_STYLES;
  document.documentElement.appendChild(style);
  vtStylesInjected = true;
}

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
  awemeId?: string
  pageKey?: string
  titleKey?: string
  capturedAt?: number
}

interface PlatformFormat {
  url?: string
  audioUrl?: string
  audioContentLength?: number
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
  awemeId?: string
  current?: boolean
  title?: string
  pageUrl?: string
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
let activeMenu: HTMLDivElement | null = null
let activeMenuInteractionUntil = 0
let contextAlive = true
let extensionEnabled = true
let lastPageKey = ''
let videoElementId = 0
const youtubeDetailCache = new Map<string, PlatformVideoDetail>()
const videoButtons = new WeakMap<HTMLVideoElement, HTMLButtonElement>()
const videoElementKeys = new WeakMap<HTMLVideoElement, string>()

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

function youtubeVideoIdFrom(value?: string) {
  if (!value) return ''
  try {
    const parsed = new URL(value)
    const host = parsed.hostname.replace(/^www\./, '')
    if (host === 'youtu.be') {
      return parsed.pathname.split('/').filter(Boolean)[0] || ''
    }
    if (!host.endsWith('youtube.com')) return ''
    if (parsed.pathname === '/watch') {
      return parsed.searchParams.get('v') || ''
    }
    const match = /^\/(shorts|live|embed)\/([\w-]{6,})/.exec(parsed.pathname)
    return match?.[2] || ''
  } catch {
    return ''
  }
}

function youtubePageKeyFrom(value?: string) {
  const videoId = youtubeVideoIdFrom(value)
  return videoId ? `youtube:${videoId}` : ''
}

function currentYouTubeVideoId() {
  const hrefId = youtubeVideoIdFrom(window.location.href)
  if (hrefId) return hrefId

  const watchFlexy = document.querySelector<HTMLElement>('ytd-watch-flexy')
  const flexyId = String(
    watchFlexy?.getAttribute('video-id')
      || watchFlexy?.getAttribute('current-video-id')
      || '',
  ).trim()
  if (flexyId) return flexyId

  const metaId = document.querySelector<HTMLMetaElement>('meta[itemprop="videoId"]')?.content?.trim()
  if (metaId) return metaId

  try {
    const videoData = (window as any).movie_player?.getVideoData?.()
    const playerId = String(videoData?.video_id || videoData?.videoId || '').trim()
    if (playerId) return playerId
  } catch {
    // ignore player access errors
  }

  const direct = String((window as any).ytInitialPlayerResponse?.videoDetails?.videoId || '').trim()
  if (direct) return direct

  return ''
}

function currentYouTubePageUrl() {
  const canonical = document.querySelector<HTMLLinkElement>('link[rel="canonical"]')?.href
  const currentVideoId = currentYouTubeVideoId()
  if (currentVideoId) return `https://www.youtube.com/watch?v=${currentVideoId}`
  return youtubePageUrlFrom(window.location.href) || youtubePageUrlFrom(canonical)
}

function currentYouTubePageKey() {
  const currentVideoId = currentYouTubeVideoId()
  if (currentVideoId) return `youtube:${currentVideoId}`
  return youtubePageKeyFrom(currentYouTubePageUrl()) || youtubePageKeyFrom(window.location.href)
}

function cacheYoutubeDetail(detail: PlatformVideoDetail) {
  const pageKey = youtubePageKeyFrom(detail.pageUrl)
  if (!pageKey) return
  youtubeDetailCache.delete(pageKey)
  youtubeDetailCache.set(pageKey, detail)
  while (youtubeDetailCache.size > 8) {
    const oldestKey = youtubeDetailCache.keys().next().value
    if (!oldestKey) break
    youtubeDetailCache.delete(oldestKey)
  }
  // Also persist to sessionStorage so content script can recover it
  // even if postMessage/CustomEvent arrived before listener registration
  try {
    sessionStorage.setItem('vt_yt_player', JSON.stringify({
      detail,
      capturedAt: Date.now(),
      href: window.location.href,
    }))
  } catch {
    // storage may be full
  }
}

// Restore YouTube player response from sessionStorage if available
// This bridges the race between MAIN-world dispatch and ISOLATED-world listener
function restoreYoutubeDetailFromSession() {
  try {
    const raw = sessionStorage.getItem('vt_yt_player')
    if (!raw) return
    const parsed = JSON.parse(raw)
    if (!parsed?.detail || !parsed?.href) return
    // Only restore if the stored page URL matches the current page
    const storedKey = youtubePageKeyFrom(parsed.href)
    const currentKey = currentYouTubePageKey()
    if (!storedKey || !currentKey || storedKey !== currentKey) return
    // Don't overwrite a fresher cache entry
    const existing = youtubeDetailCache.get(storedKey)
    if (existing && parsed.capturedAt) {
      const existingAge = Date.now() - (youtubeDetailCache.get(storedKey)?.title ? Date.now() : 0)
      if (existingAge < 5000) return // existing is recent enough
    }
    handlePlatformDetail(parsed.detail as PlatformVideoDetail)
  } catch {
    // ignore parse errors
  }
}

function hydrateYoutubeCandidatesFromCache() {
  const pageKey = currentYouTubePageKey()
  if (!pageKey) return
  const cachedDetail = youtubeDetailCache.get(pageKey)
  if (!cachedDetail) return
  const nextCandidates = candidatesFromPlatformDetail(cachedDetail)
  if (nextCandidates.length === 0) return
  platformCandidates = mergeCandidateList([
    ...platformCandidates,
    ...nextCandidates,
  ])
}

function youtubePageCandidate(): Candidate | null {
  const pageUrl = currentYouTubePageUrl()
  if (!pageUrl) return null
  const pageKey = currentYouTubePageKey()
  return {
    url: pageUrl,
    filename: filenameFromPage('youtube'),
    mimeType: 'text/html',
    source: 'youtube',
    pageUrl,
    referer: pageUrl,
    pageKey: pageKey || undefined,
    qualityLabel: '\u6700\u4f73',
    captureSource: 'page',
  }
}

function basePageKey() {
  return window.location.href.split('#')[0]
}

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

function stableVideoUrlFromElement(video?: HTMLVideoElement | null) {
  const src = video?.currentSrc || video?.src || video?.querySelector<HTMLSourceElement>('source[src]')?.src || ''
  if (!src || src.startsWith('blob:')) return ''
  return contentStableMediaUrl(src)
}

function videoElementKey(video: HTMLVideoElement) {
  let key = videoElementKeys.get(video)
  if (!key) {
    videoElementId += 1
    key = `el:${videoElementId}`
    videoElementKeys.set(video, key)
  }
  return key
}

function shortHash(value: string) {
  let hash = 2166136261
  for (let index = 0; index < value.length; index += 1) {
    hash ^= value.charCodeAt(index)
    hash = Math.imul(hash, 16777619)
  }
  return (hash >>> 0).toString(36)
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

function currentPageKey() {
  if (detectPlatform() === 'youtube') {
    return currentYouTubePageKey() || currentYouTubePageUrl() || window.location.href
  }
  return basePageKey()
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
  const platform = detectPlatform()
  if (platform !== 'douyin') {
    platformCandidates = []
  }
  if (platform === 'youtube') {
    hydrateYoutubeCandidatesFromCache()
  }
  removeAllButtons()
  if (platform !== 'douyin') {
    void safeSendMessage({ type: 'PAGE_CHANGED', pageUrl: pageKey })
  }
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

  if (video?.src && !video.src.startsWith('blob:')) {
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
  const capturedAt = Date.now()
  const awemeId = detail.awemeId || ''
  const pageKey = platform === 'douyin' && awemeId ? `${basePageKey()}#aweme:${awemeId}` : currentPageKey()
  const titleKey = platform === 'douyin' ? douyinTitleKey(title) : undefined

  if (platform === 'youtube') {
    const pageCandidate = youtubePageCandidate()
    const detailPageUrl = youtubePageUrlFrom(detail.pageUrl)
    const detailPageKey = youtubePageKeyFrom(detail.pageUrl)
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
        awemeId,
        pageKey,
        titleKey,
        capturedAt,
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
      awemeId,
      pageKey,
      titleKey,
      capturedAt,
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
  const youtubePageScope = candidate.pageKey
    || youtubePageKeyFrom(candidate.pageUrl)
    || youtubePageKeyFrom(candidate.referer)
  if (candidate.source === 'youtube' && youtubePageUrlFrom(candidate.url)) {
    return `youtube:page:${youtubePageUrlFrom(candidate.url)}`
  }
  if (candidate.source === 'youtube' && candidate.formatSelector) {
    const quality = candidate.qualityLabel || candidate.height || candidate.itag || candidate.formatSelector
    return youtubePageScope
      ? `youtube:format:${youtubePageScope}:${candidateExtension(candidate)}:${quality}`
      : `youtube:format:${candidateExtension(candidate)}:${quality}`
  }
  if (candidate.source === 'youtube' && isYoutubeMediaCandidateUrl(candidate.url)) {
    const details = contentYoutubeMediaDetails(candidate.url)
    const quality = candidate.height || candidate.qualityLabel || details.itag || contentStableMediaUrl(candidate.url)
    const container = contentYoutubeContainer(candidate.url, details.mime)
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

function contentStableMediaUrl(url: string) {
  if (!isYoutubeMediaCandidateUrl(url) && !isDouyinMediaUrl(url)) return url
  try {
    const parsed = new URL(url)
    // YouTube：去掉分片/缓冲相关参数
    if (isYoutubeMediaCandidateUrl(url)) {
      for (const key of ['range', 'rn', 'rbuf', 'alr', 'cpn', 'clen', 'lmt', 'expire', 'sig', 'lsig']) {
        parsed.searchParams.delete(key)
      }
    } else {
      // 抖音：只保留基础 URL（去掉所有查询参数），用于去重
      parsed.search = ''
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

function isDouyinMediaUrl(url: string) {
  const lower = url.toLowerCase()
  return lower.includes('douyinvod.com') || lower.includes('douyin.com/obj/')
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
  const nextHasPlatformMetadata = Boolean(next.qualityLabel || next.height || next.bitrate || next.audioUrl || next.awemeId || next.titleKey)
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
  const platform = detail.platform || detectPlatform()
  if (platform === 'youtube') {
    cacheYoutubeDetail(detail)
    if (!detail.pageUrl) return
    const detailPageKey = youtubePageKeyFrom(detail.pageUrl)
    const currentPageKey = currentYouTubePageKey()
    if (!detailPageKey) return
    if (currentPageKey && detailPageKey !== currentPageKey) return
  }
  const nextCandidates = candidatesFromPlatformDetail(detail)
  if (nextCandidates.length === 0) return

  platformCandidates = mergeCandidateList([
    ...platformCandidates,
    ...nextCandidates,
  ])
  if (platform === 'douyin' && platformCandidates.length > 80) {
    platformCandidates = [...platformCandidates]
      .sort((a, b) => (b.capturedAt || 0) - (a.capturedAt || 0))
      .slice(0, 80)
  }
  scheduleRefresh()
}

function bestCandidate(video?: HTMLVideoElement) {
  return candidatesForVideo(video)[0] || null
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

function douyinCurrentFilename(video?: HTMLVideoElement) {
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

function candidatesForVideo(video?: HTMLVideoElement) {
  const platform = detectPlatform()
  if (platform === 'youtube') {
    const pageCandidate = youtubePageCandidate()
    const items = [pageCandidate, ...platformCandidates, ...capturedCandidates, ...candidates]
      .filter(Boolean) as Candidate[]
    const merged = mergeCandidateList(items.filter(candidate =>
      !isLikelyAudioUrl(candidate.url) && !isUnusableCandidate(candidate, platform)
    ))
    return sortCandidateOptions(filterYoutubeCandidatesForCurrentPage(merged), platform)
  }

  const direct = video ? candidateFromVideo(video) : null
  const items = direct
    ? [direct, ...platformCandidates, ...capturedCandidates, ...candidates]
    : [...platformCandidates, ...capturedCandidates, ...candidates]
  const merged = mergeCandidateList(items.filter(candidate =>
    !isLikelyAudioUrl(candidate.url) && !isUnusableCandidate(candidate, platform)
  ))
  if (platform === 'douyin') {
    return sortCandidateOptions(douyinCandidatesForVideo(video, merged), platform)
  }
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

  if (platform === 'douyin' && candidateLooksAudioOnly(candidate)) {
    score -= 420
  }

  if (platform === 'youtube') {
    if (lower.includes('googlevideo.com') && candidate.audioUrl) score += 220
    if (lower.includes('youtube.com/watch') || lower.includes('youtu.be/')) score -= 420
  }

  return score
}

function sortCandidateOptions(items: Candidate[], platform: string) {
  const sorted = [...items].sort((a, b) =>
    candidateScore(b, platform) - candidateScore(a, platform)
    || (b.capturedAt || 0) - (a.capturedAt || 0)
  )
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
  // formatSelector with '+' means yt-dlp will merge video+audio → output as mkv
  if (format.audioUrl || format.formatSelector?.includes('+')) {
    return haystack.includes('webm') ? 'mkv' : 'mp4'
  }
  // 单流无合并：VP9/AV1 容器实际输出 mkv（yt-dlp 默认行为）
  if (haystack.includes('webm')) return 'mkv'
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
  const bestVideoAtHeight = height > 0 ? `bv*[height<=${height}]` : 'bv*'
  const bestAtHeight = height > 0 ? `b[height<=${height}]` : 'b'
  const bestAudio = 'ba/b'
  if (itag) {
    return `${itag}+${bestAudio}/${itag}/${bestVideoAtHeight}+${bestAudio}/${bestAtHeight}`
  }
  return `${bestVideoAtHeight}+${bestAudio}/${bestAtHeight}`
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
  const hasAudio = Boolean(candidate.audioUrl) || Boolean(candidate.formatSelector?.includes('+'))
  if (hasAudio && candidate.source === 'youtube' && haystack.includes('webm')) return 'MKV'
  if (hasAudio && haystack.includes('webm')) return 'MKV'
  // YouTube 来源的视频候选（即使没有 formatSelector），yt-dlp 也会合并音视频 → MKV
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
  if (match) return match[1].toUpperCase()
  if (candidate.mimeType.includes('mpegurl')) return 'M3U8'
  return 'MP4'
}

function isYoutubePageCandidate(candidate: Candidate) {
  return candidate.source === 'youtube' && Boolean(youtubePageUrlFrom(candidate.url))
}

function youtubeHasMediaCandidate(items: Candidate[]) {
  return items.some(candidate => !isYoutubePageCandidate(candidate))
}

function youtubeButtonReady(video?: HTMLVideoElement) {
  return youtubeHasMediaCandidate(candidatesForVideo(video))
}

function waitFor(milliseconds: number) {
  return new Promise<void>(resolve => window.setTimeout(resolve, milliseconds))
}

function replaceFilenameExtension(filename: string, extension: string) {
  const normalized = extension.replace(/^\./, '')
  const base = filename.replace(/\.[^.]+$/, '') || filename || 'audio'
  return `${base}.${normalized}`
}

function douyinAudioMimeType(extension: string) {
  switch (extension) {
    case 'mp3':
      return 'audio/mpeg'
    case 'aac':
      return 'audio/aac'
    case 'ogg':
      return 'audio/ogg'
    case 'opus':
      return 'audio/opus'
    case 'webm':
      return 'audio/webm'
    default:
      return 'audio/mp4'
  }
}

function hasAudioOnlyUrlSignature(url: string) {
  const lower = url.toLowerCase()
  return lower.includes('/media-audio-')
    || lower.includes('audio-und-mp4a')
    || (lower.includes('mp4a') && !lower.includes('avc1') && !lower.includes('h264') && !lower.includes('bytevc'))
}

function candidateLooksAudioOnly(candidate: Candidate) {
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
  const finalized = douyinNormalizeLikelyAudioCandidates(normalized)
  console.groupCollapsed('[Video Tool][Douyin Debug] Final candidates')
  console.table(finalized.map((candidate, index) => ({
    index: index + 1,
    label: candidate.qualityLabel || '',
    ext: candidateExtension(candidate),
    looksAudio: candidateLooksAudioOnly(candidate),
    source: candidate.source,
    captureSource: candidate.captureSource || '',
    mime: candidate.mimeType || '',
    container: candidate.container || '',
    sizeMB: candidate.contentLength ? (candidate.contentLength / 1024 / 1024).toFixed(2) : '',
    bitrate: candidate.bitrate || '',
    height: candidate.height || '',
    url: candidate.url,
  })))
  console.groupEnd()
  return finalized
}

function contentYoutubeCandidatePageKey(candidate: Candidate) {
  if (candidate.source !== 'youtube') return ''
  return candidate.pageKey
    || youtubePageKeyFrom(candidate.pageUrl)
    || youtubePageKeyFrom(candidate.referer)
    || youtubePageKeyFrom(candidate.url)
}

function filterYoutubeCandidatesForCurrentPage(items: Candidate[]) {
  if (detectPlatform() !== 'youtube') return items
  const currentPageKey = currentYouTubePageKey()
  if (!currentPageKey) return items
  const scopedYoutubeItems = items.filter(candidate => candidate.source === 'youtube' && contentYoutubeCandidatePageKey(candidate))
  if (scopedYoutubeItems.length === 0) return items
  return items.filter(candidate => candidate.source !== 'youtube' || contentYoutubeCandidatePageKey(candidate) === currentPageKey)
}

function requestYouTubePlayerRefresh() {
  if (detectPlatform() !== 'youtube') return
  window.dispatchEvent(new CustomEvent('__video_tool_refresh_youtube_player'))
}

function trimMenuText(value: string, max = 42) {
  return value.length > max ? `${value.slice(0, max - 3)}...` : value
}

function menuCandidatePrimaryLabel(candidate: Candidate, index: number) {
  if (isYoutubePageCandidate(candidate)) return '推荐'
  // 所有平台：只保留分辨率 + 编码，去掉 "play_adaptive" 等冗余文本，帧率放到副标题
  const raw = candidate.qualityLabel || ''
  const cleaned = raw.replace(/\s*play_\w+/gi, '').trim()
    || (candidate.height ? `${candidate.height}P` : '')
  return cleaned || String(index + 1)
}

function menuCandidateSecondaryLabel(candidate: Candidate) {
  if (isYoutubePageCandidate(candidate)) {
    return 'yt-dlp \u81ea\u52a8\u9009\u62e9\u5e76\u5408\u5e76\u97f3\u9891'
  }
  const hasAudio = Boolean(candidate.audioUrl) || Boolean(candidate.formatSelector?.includes('+'))
  const parts = [
    formatBytes(candidate.contentLength),
    formatBitrate(candidate.bitrate),
    candidateExtension(candidate),
    hasAudio ? '\u89c6\u9891+\u97f3\u9891' : '',
  ].filter(Boolean)
  return parts.length > 0 ? parts.join(' / ') : '\u6d4f\u89c8\u5668\u76f4\u94fe'
}

function menuCandidateTitleLabel(candidate: Candidate) {
  if (candidate.source === 'douyin') {
    const title = douyinCurrentFilename(primaryVisibleVideo() || undefined).replace(/\.[^.]+$/, '')
    if (title) return trimMenuText(title)
  }
  const title = candidate.filename.replace(/\.[^.]+$/, '') || document.title || 'video'
  return trimMenuText(title)
}

function menuCandidateOptions(items: Candidate[]) {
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
  // B站：在视频选项后面加上音频选项
  if (platform === 'bilibili') {
    const videoItems = menuItems.filter(c => !candidateLooksAudioOnly(c))
    const audioItems = menuItems.filter(c => candidateLooksAudioOnly(c))
    if (audioItems.length > 0 && videoItems.length > 0) {
      menuItems = [...videoItems, ...audioItems]
    }
  }
  if (platformFormats.length > 0) menuItems = platformFormats
  const seen = new Set<string>()
  const result: Candidate[] = []
  for (const candidate of menuItems) {
    if (!isYoutubePageCandidate(candidate) && candidate.contentLength && candidate.contentLength < 100_000) continue
    const quality = candidate.qualityLabel || candidate.height || ''
    const urlKey = quality ? '' : contentStableMediaUrl(candidate.url)
    const key = isYoutubePageCandidate(candidate)
      ? `youtube:page:${youtubePageUrlFrom(candidate.url)}`
      : candidate.source === 'douyin'
        ? `${candidate.source}:${quality}:${candidate.bitrate || 0}:${candidate.contentLength || 0}:${contentStableMediaUrl(candidate.url)}`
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
  const filename = candidate.source === 'douyin'
    ? (
      candidateLooksAudioOnly(candidate)
        ? candidate.filename
        : douyinCurrentFilename(primaryVisibleVideo() || undefined) || candidate.filename
    )
    : candidate.filename
  const ext = filename.split('.').pop()?.toLowerCase() || ''
  const outputFormat = (ext === 'mkv' || ext === 'mp4') ? ext : undefined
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
  })
}

function effectiveDownloadUrl(candidate: Candidate) {
  if (candidate.source === 'youtube') {
    // 如果有真实 googlevideo 流 URL，直接传递给自有引擎下载
    if (isYoutubeMediaCandidateUrl(candidate.url) && !isSyntheticYoutubeFormatUrl(candidate.url)) {
      return candidate.url
    }
    // 否则 fallback 到页面 URL，走 yt-dlp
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

function qualityTier(label: string): string {
  const q = label.toLowerCase()
  if (q.includes('4k') || q.includes('2160')) return '4k'
  if (q.includes('1080')) return '1080'
  if (q.includes('720')) return '720'
  if (q.includes('480') || q.includes('360') || q.includes('240')) return '480'
  if (q.includes('音') || q.includes('audio')) return 'audio'
  return 'default'
}

function showCandidateMenu(button: HTMLButtonElement, options: Candidate[]) {
  closeCandidateMenu()

  const visibleOptions = menuCandidateOptions(options)
  if (visibleOptions.length === 0) return

  const menu = document.createElement('div')
  menu.className = MENU_CLASS + ' vt-menu'
  menu.title = 'Video Tool download choices'
  menu.style.height = `${Math.min(360, Math.max(58, visibleOptions.length * 50 + 12))}px`

  menu.addEventListener('wheel', markActiveMenuInteraction, { passive: true })
  menu.addEventListener('touchmove', markActiveMenuInteraction, { passive: true })

  visibleOptions.forEach((candidate, index) => {
    const item = document.createElement('button')
    const primaryLabel = menuCandidatePrimaryLabel(candidate, index)
    const audioPrimaryLabel = String(candidate.qualityLabel || '').toLowerCase() === '音频'
      || String(candidate.qualityLabel || '').toLowerCase() === '闃抽'
    const qualityColumnWidth = /^\d+$/.test(primaryLabel) ? '44px' : audioPrimaryLabel ? '56px' : '72px'
    item.type = 'button'
    item.className = 'vt-menu__item'
    item.style.gridTemplateColumns = `${qualityColumnWidth} minmax(0, 1fr)`

    const quality = document.createElement('span')
    quality.textContent = primaryLabel
    const tier = qualityTier(primaryLabel)
    quality.className = `vt-menu__quality vt-menu__quality--${tier}`

    const detail = document.createElement('span')
    detail.className = 'vt-menu__info'

    const title = document.createElement('span')
    title.textContent = menuCandidateTitleLabel(candidate)
    title.className = 'vt-menu__title'

    const meta = document.createElement('span')
    meta.className = `vt-menu__meta vt-menu__meta--${tier}`
    meta.textContent = menuCandidateSecondaryLabel(candidate)

    detail.append(title, meta)
    item.append(quality, detail)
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
  const menuWidth = menu.offsetWidth || 280
  const menuHeight = menu.offsetHeight || Math.min(360, Math.max(58, visibleOptions.length * 50 + 12))
  menu.style.left = `${Math.max(8, Math.min(window.innerWidth - menuWidth - 8, rect.right - menuWidth))}px`
  menu.style.top = `${Math.max(8, Math.min(window.innerHeight - menuHeight - 8, rect.bottom + 6))}px`
  window.setTimeout(() => document.addEventListener('pointerdown', closeCandidateMenuOnOutside, true), 0)
}

function visibleVideos() {
  if (!extensionEnabled || !contextAlive) return []
  return [...document.querySelectorAll<HTMLVideoElement>('video')]
    .filter(video => {
      const rect = video.getBoundingClientRect()
      const visibleWidth = Math.min(rect.right, window.innerWidth) - Math.max(rect.left, 0)
      const visibleHeight = Math.min(rect.bottom, window.innerHeight) - Math.max(rect.top, 0)
      return visibleWidth >= MIN_VIDEO_WIDTH
        && visibleHeight >= MIN_VIDEO_HEIGHT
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

  if (platform !== 'youtube' && platform !== 'douyin') {
    for (const video of visibleVideos()) {
      const candidate = candidateFromVideo(video)
      if (candidate && !isUnusableCandidate(candidate, platform)) addCandidateToMap(byKey, candidate)
    }
  }

  const nextCandidates = [...byKey.values()]
  candidates = platform === 'youtube'
    ? sortCandidateOptions(filterYoutubeCandidatesForCurrentPage(nextCandidates), platform)
    : sortCandidateOptions(nextCandidates, platform)
  sendCandidates()
  syncVideoButtons()
}

function createButton(video: HTMLVideoElement) {
  const button = document.createElement('button')
  button.className = BUTTON_CLASS + ' vt-btn'
  button.type = 'button'
  const isYoutube = detectPlatform() === 'youtube'
  if (isYoutube) {
    button.textContent = '\u4e0b\u8f7d...'
    button.title = '\u6b63\u5728\u83b7\u53d6\u89c6\u9891\u4fe1\u606f...'
    button.dataset.vtWaitingSince = String(Date.now())
  } else {
    button.textContent = '\u4e0b\u8f7d\u6b64\u89c6\u9891'
    button.title = '\u53d1\u9001\u5230 Video Tool \u4e0b\u8f7d'
  }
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
  if (!targetVideo) {
    removeAllButtons()
    return
  }

  // For YouTube: keep the button visible even without media candidates yet,
  // as player data may arrive slightly later (SPA navigation race).
  // The button text shows "loading" until data is available.
  // Only remove if we've been waiting >5s without data.
  const isYoutube = detectPlatform() === 'youtube'
  if (isYoutube && !youtubeButtonReady(targetVideo)) {
    // Check how long we've been waiting — use existing button age
    const existingButton = videoButtons.get(targetVideo)
    if (existingButton?.isConnected) {
      const age = Date.now() - (Number(existingButton.dataset.vtWaitingSince) || 0)
      if (age < 5000) {
        // Keep button, show loading text
        existingButton.textContent = '\u4e0b\u8f7d...'
        existingButton.title = '\u6b63\u5728\u83b7\u53d6\u89c6\u9891\u4fe1\u606f...'
        positionButton(targetVideo, existingButton)
        return
      }
      // >5s without data — remove and let next refresh recreate
      existingButton.remove()
      videoButtons.delete(targetVideo)
    }
    // No existing button or expired — don't create one yet, wait for player data
    // But do ensure any orphan buttons from other page keys are cleaned up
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
    // Update button text from loading state once data is available
    if (isYoutube && button.dataset.vtWaitingSince) {
      button.textContent = '\u4e0b\u8f7d\u6b64\u89c6\u9891'
      button.title = '\u53d1\u9001\u5230 Video Tool \u4e0b\u8f7d'
      delete button.dataset.vtWaitingSince
    }
    positionButton(video, button)
  })

  document.querySelectorAll<HTMLButtonElement>(`.${BUTTON_CLASS}`).forEach(button => {
    const stillOwned = [...activeVideos].some(video => videoButtons.get(video) === button)
    if (!stillOwned || button.dataset.videoToolPageKey !== pageKey) button.remove()
  })
}

function primaryVisibleVideo() {
  return visibleVideos()
    .sort((a, b) => videoViewportScore(b) - videoViewportScore(a))[0] || null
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
  if (detectPlatform() === 'douyin') {
    scheduleRefresh(120)
  }
}

function handlePageNavigation() {
  if (detectPlatform() === 'youtube') {
    console.debug('[Video Tool][YouTube Debug] Navigation', {
      currentVideoId: currentYouTubeVideoId(),
      currentPageKey: currentYouTubePageKey(),
      currentPageUrl: currentYouTubePageUrl(),
      href: window.location.href,
      canonical: document.querySelector<HTMLLinkElement>('link[rel="canonical"]')?.href || '',
    })
    requestYouTubePlayerRefresh()
  }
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
  injectStyles()
  window.addEventListener('scroll', handleViewportChange, true)
  window.addEventListener('resize', handleViewportChange)
  window.addEventListener('popstate', handlePageNavigation)
  window.addEventListener('hashchange', handlePageNavigation)
  window.addEventListener('yt-navigate-start', handlePageNavigation)
  window.addEventListener('yt-page-data-updated', handlePageNavigation)
  window.addEventListener('yt-navigate-finish', handlePageNavigation)
  startObservers()

  // Try to restore cached YouTube player data from sessionStorage
  // to bridge the MAIN-world→ISOLATED-world message race
  if (detectPlatform() === 'youtube') {
    restoreYoutubeDetailFromSession()
  }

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
