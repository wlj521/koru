import {
  NATIVE_HOST, GLOBAL_INTERCEPT_KEY, DISABLED_HOSTS_KEY,
  Candidate, tabCandidates, tabAudioCandidates,
  requestHeadersById, globalInterceptDisabled,
  setGlobalInterceptDisabled, disabledHosts,
  interceptEnabled, desktopAvailable, setDesktopAvailable,
  bypassUrls, BYPASS_TTL,
  persistTabMaps, rehydrateTabMaps,
  API_TOKEN_KEY, API_PORT_KEY, authHeaders, desktopApi, setApiCredentials, apiToken,
  setAuthFailureHandler,
} from './types.js'
import { buildDownloadRequest } from './download-request.js'
import {
  isBypassed, isHostDisabled, hostFromUrl,
  persistDisabledHosts, loadStorageState, setupStorageListener,
  setActionState, broadcastEnabledState, safeGetTab,
  syncFileTypes, handleDownloadIntercept,
  inferFilenameFromLink, showNotification,
  checkTauriHealth,
} from './intercept.js'
import {
  detectSource, mediaMimeType, responseHeaderValue, responseHeaderRawValue,
  filenameFromContentDisposition, isMediaFilename, shouldCaptureRequestHeaders,
  mediaFilename,
  normalizeMediaUrl, stableServiceMediaUrl, titleFromUrl,
  captureRequestHeaders, rememberRequestHeaders,
  youtubePageUrl,
  youtubeFormatSelectorForDetails,
  youtubeQualityFromItag,
  isYoutubeVideoRequest, isYoutubeMediaRequest,
  isMediaRequest, isAudioRequest,
  isMediaContentType, isDefinitelyNotMediaContentType,
  mediaSizeFromHeaders,
  mergeCandidates, filterYoutubeCandidatesForPage,
  rememberTabAudioCandidate, rememberTabCandidate,
  bestYoutubeAudioForVideo, findMatchingNetworkCandidate,
  enrichDownloadMessage,
} from './candidates.js'
import { isSafeCandidateUrl } from './shared-candidate-utils.js'

// ===== Native messaging =====

let nativePort: chrome.runtime.Port | null = null
/**
 * 宿主不可用时的冷却截止时间。之前一次断开就永久 `nativeHostUnavailable = true`，
 * 桌面端重启/重装 nmh 后只能等 Chrome 回收 SW 才能恢复，表现为"点下载一直没反应"。
 */
let nativeHostRetryAt = 0
const NATIVE_RETRY_COOLDOWN_MS = 30_000

function connectNative() {
  if (nativePort || Date.now() < nativeHostRetryAt) return nativePort

  try {
    const port = chrome.runtime.connectNative(NATIVE_HOST)
    nativePort = port
    port.onMessage.addListener((msg: { status?: string; message?: string; token?: string }) => {
      // 握手响应携带令牌与端口，立即落缓存
      if (msg?.status === 'ok' && typeof msg.token === 'string' && msg.token) {
        const port = Number(msg.message)
        setApiCredentials(msg.token, Number.isFinite(port) && port > 0 ? port : 0)
        void chrome.storage.local.set({
          [API_TOKEN_KEY]: msg.token,
          ...(Number.isFinite(port) && port > 0 ? { [API_PORT_KEY]: port } : {}),
        })
      } else if (msg?.status === 'error') {
        // 宿主明确回了错误（常见于 nmh 版本过旧 / 桌面端未运行）——别静默丢掉
        reportAuthFailure(`native host error: ${msg.message || 'unknown'}`)
      }
    })
    port.onDisconnect.addListener(() => {
      const lastError = chrome.runtime.lastError
      if (lastError?.message) {
        nativeHostRetryAt = Date.now() + NATIVE_RETRY_COOLDOWN_MS
        console.info(`Koru native host unavailable: ${lastError.message}. Using desktop HTTP API fallback.`)
      }
      if (nativePort === port) {
        nativePort = null
      }
    })
    return port
  } catch (error) {
    nativeHostRetryAt = Date.now() + NATIVE_RETRY_COOLDOWN_MS
    console.info('Koru native host unavailable. Using desktop HTTP API fallback.', error)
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
    console.warn('Koru native messaging failed:', error)
    return false
  }
}

/** 鉴权/握手失败只提示一次，避免用户每点一次下载就弹一个通知。 */
let authFailureNotified = false

/**
 * 把"连不上"和"401"变成用户看得见的东西。
 *
 * 这两类失败原先只进 console（AGENTS.md 记录过：nmh 未更新时所有请求静默 401，
 * 表现就是"点下载没反应"）。至少给一个通知 + 带 tag 的日志，说明该查哪里。
 */
function reportAuthFailure(reason: string) {
  console.error(`[Koru:auth] ${reason}`)
  // 401 / 握手失败后主动刷新会话：清宿主冷却、重新握手拿最新端口与令牌、重建 SSE。
  refreshDesktopSession()
  if (authFailureNotified) return
  authFailureNotified = true
  try {
    chrome.notifications.create({
      type: 'basic',
      iconUrl: chrome.runtime.getURL('tarui-extension-48.png'),
      title: 'Koru 未完成握手',
      message: '无法连接到 Koru。请确认桌面端已启动；开发环境请重新编译并替换 NativeMessagingHosts\\koru-nmh.exe。',
      priority: 2,
    })
  } catch (error) {
    console.warn('[Koru:auth] notification failed', error)
  }
}

function postDownloadToDesktopApi(msg: { url: string; filename?: string; platform?: string; pageUrl?: string; audioUrl?: string; referer?: string; requestHeaders?: Record<string, string>; audioRequestHeaders?: Record<string, string>; formatSelector?: string; contentLength?: number; outputFormat?: string; subtitles?: any[] }) {
  fetch(`${desktopApi()}/download`, {
    method: 'POST',
    // 桌面端没起/端口被占时不要让请求悬着，6 秒后回到 Native Messaging 兜底。
    signal: AbortSignal.timeout(6000),
    headers: authHeaders({ 'Content-Type': 'application/json' }),
    body: JSON.stringify(buildDownloadRequest(msg)),
  }).then((response) => {
    if (response.status === 401) {
      reportAuthFailure('desktop API rejected the token (HTTP 401)')
    }
    if (!response.ok) {
      throw new Error(`desktop API returned ${response.status}`)
    }
  }).catch((error) => {
    console.warn('Koru desktop API unavailable, trying native host fallback:', error)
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
      subtitleUrls: msg.subtitles ? JSON.stringify(msg.subtitles) : undefined,
    })
  })
}

// ===== SSE =====

/** 当前 SSE 连接：refreshDesktopSession / 重连前必须先关掉旧的，否则会叠加。 */
let sseConnection: EventSource | null = null

function connectSse(delay = 1000) {
  if (sseConnection) {
    sseConnection.close()
    sseConnection = null
  }
  try {
    // EventSource 不能自定义请求头，令牌走查询参数；服务端两种都接受。
    const es = new EventSource(
      `${desktopApi()}/api/events${apiToken ? `?token=${encodeURIComponent(apiToken)}` : ''}`,
    )
    sseConnection = es
    es.addEventListener('file_types_changed', () => { syncFileTypes() })
    es.onopen = () => { delay = 1000; setDesktopAvailable(true) }
    es.onerror = () => {
      es.close()
      if (sseConnection === es) sseConnection = null
      setDesktopAvailable(false)
      setTimeout(() => connectSse(Math.min(delay * 2, 30000)), delay)
    }
  } catch {
    setDesktopAvailable(false)
    setTimeout(() => connectSse(Math.min(delay * 2, 30000)), delay)
  }
}

// ===== Chrome event listeners =====

chrome.runtime.onMessage.addListener((msg, sender, sendResponse) => {
  if (msg.type === 'GET_HOST_STATE') {
    // 内容脚本据此决定是否注入按钮：全局关闭时也必须报 disabled，否则新打开/刷新的
    // 页面会绕过 OFF 状态。开关值直接读 storage——SW 冷启动时 loadStorageState() 的
    // 回调可能晚于本条消息，用模块变量会误报"启用"（与 onDeterminingFilename 同一写法）。
    const hostDisabled = isHostDisabled(sender.tab?.url)
    chrome.storage.local.get([GLOBAL_INTERCEPT_KEY], (stored) => {
      sendResponse({
        enabled: stored[GLOBAL_INTERCEPT_KEY] !== true && !hostDisabled,
        disabledHosts: [...disabledHosts],
      })
    })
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
      persistTabMaps()
    }
    return false
  }

  if (msg.type === 'DOWNLOAD_CANDIDATES') {
    if (isHostDisabled(sender.tab?.url)) return false
    const rawCandidates = (Array.isArray(msg.candidates) ? msg.candidates as Candidate[] : [])
      .filter((c: Candidate) => !c.url.startsWith('blob:'))
    if (rawCandidates.length === 0) {
      if (sender.tab?.id !== undefined) {
        tabCandidates.delete(sender.tab.id)
        tabAudioCandidates.delete(sender.tab.id)
        persistTabMaps()
      }
      chrome.storage.local.set({ candidates: [] })
      return false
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
      persistTabMaps()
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
    if (globalInterceptDisabled || isHostDisabled(sender.tab?.url)) return false
    if (msg.url?.startsWith('blob:')) return false  // blob: URL 无法下载，忽略
    // content script 也在出口做过校验，这里再挡一次：SW 是真正发请求的地方，
    // 不能只信任消息发送方（content script 运行在页面上下文，可被页面影响）。
    if (!isSafeCandidateUrl(msg.url) || (msg.audioUrl && !isSafeCandidateUrl(msg.audioUrl))) {
      return false
    }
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
    // 防止 onDeterminingFilename 拦截器重复触发同一个 URL 的下载
    bypassUrls.set(download.url, Date.now() + BYPASS_TTL)
    chrome.storage.local.set({ lastDownload: { url: download.url, filename: download.filename } })


  }
  // Every branch that reaches here is synchronous or fire-and-forget; none call
  // sendResponse asynchronously, so return false to let Chrome close the message
  // port at once (returning true would leak an unanswered port and reject the
  // sender's promise). GET_HOST_STATE keeps its own `return true` above.
  return false
})

chrome.runtime.onInstalled.addListener(() => {
  // 重装/更新时清掉宿主冷却；重复 create 同一个菜单 id 会报错，先 removeAll。
  nativeHostRetryAt = 0
  chrome.contextMenus.removeAll(() => {
    chrome.contextMenus.create({
      id: 'vt-download',
      title: 'Koru 下载',
      contexts: ['link'],
    })
  })
})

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
  const body = buildDownloadRequest({
    url: linkUrl,
    platform: 'browser',
    filename,
    pageUrl: tab?.url,
    referer: tab?.url,
  })

  try {
    await fetch(`${desktopApi()}/download`, {
      method: 'POST',
      headers: authHeaders({ 'Content-Type': 'application/json' }),
      body: JSON.stringify(body),
    })
    // 防止 onDeterminingFilename 拦截器重复触发
    bypassUrls.set(linkUrl, Date.now() + BYPASS_TTL)
  } catch (e) {
    console.warn('[Koru] Failed to send download to Tauri:', e)
    showNotification('Koru 下载失败', '无法连接到 Koru，请确保应用正在运行。')
  }
})

chrome.action.onClicked.addListener(() => {
  setGlobalInterceptDisabled(!globalInterceptDisabled)
  chrome.storage.local.set({ [GLOBAL_INTERCEPT_KEY]: globalInterceptDisabled })

  if (globalInterceptDisabled) {
    tabCandidates.clear()
    tabAudioCandidates.clear()
    persistTabMaps()
  } else {
    // Re-enabling: clear stale per-host disabled entries so badge reflects clean state
    disabledHosts.clear()
    persistDisabledHosts()
  }

  broadcastEnabledState()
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
    persistTabMaps()
    if (tab.active) chrome.storage.local.set({ candidates: [] })
  }
})

chrome.tabs.onRemoved.addListener((tabId) => {
  tabCandidates.delete(tabId)
  tabAudioCandidates.delete(tabId)
  persistTabMaps()
})

chrome.webRequest.onBeforeSendHeaders.addListener((details) => {
  if (details.tabId < 0 || details.method !== 'GET') return
  if (!shouldCaptureRequestHeaders(details.url, details.type)) return
  const requestHeaders = captureRequestHeaders(details.requestHeaders)
  const mediaLike = isYoutubeMediaRequest(details.url)
    || isMediaRequest(details.url)
    || isAudioRequest(details.url)
  rememberRequestHeaders(details.requestId, details.url, requestHeaders, mediaLike)
}, { urls: ['<all_urls>'] }, ['requestHeaders', 'extraHeaders'] as chrome.webRequest.OnBeforeSendHeadersOptions[])

chrome.webRequest.onCompleted.addListener((details) => {
  requestHeadersById.delete(details.requestId)
}, { urls: ['<all_urls>'] })

chrome.webRequest.onErrorOccurred.addListener((details) => {
  requestHeadersById.delete(details.requestId)
}, { urls: ['<all_urls>'] })

chrome.webRequest.onHeadersReceived.addListener((details) => {
  if (details.tabId < 0 || details.method !== 'GET') return
  const contentType = responseHeaderValue(details.responseHeaders, 'content-type')
  const contentLength = mediaSizeFromHeaders(details)
  const dispositionFilename = filenameFromContentDisposition(
    responseHeaderRawValue(details.responseHeaders, 'content-disposition'),
  )
  const dispositionIsMedia = isMediaFilename(dispositionFilename)

  const source = detectSource(details.url)
  const pageUrl = details.initiator || ''
  const filenameTitle = titleFromUrl(details.url)
  const mediaUrl = normalizeMediaUrl(details.url)
  const requestHeaders = requestHeadersById.get(details.requestId) || undefined
  if (source === 'youtube') {
    if (!isYoutubeMediaRequest(details.url)) return

    const isAudio = contentType.startsWith('audio/') || isAudioRequest(details.url)
    const isVideo = contentType.startsWith('video/') || isYoutubeVideoRequest(details.url)
    if (!isAudio && !isVideo) return

    try {
      const parsed = new URL(mediaUrl)
      const itag = parsed.searchParams.get('itag') || ''
      const mime = parsed.searchParams.get('mime') || parsed.searchParams.get('mime_type') || ''
      const quality = youtubeQualityFromItag(itag)
      const heightMatch = /^(\d+)p$/i.exec(quality)
      const height = heightMatch ? Number(heightMatch[1]) : undefined

      const candidate: Candidate = {
        url: mediaUrl,
        filename: filenameTitle ? `${filenameTitle}.mp4` : mediaFilename(details.url, source),
        mimeType: contentType || mediaMimeType(details.url),
        source,
        contentLength,
        pageUrl,
        referer: pageUrl,
        requestHeaders,
        qualityLabel: quality || undefined,
        height,
        itag: itag || undefined,
        formatSelector: youtubeFormatSelectorForDetails({ itag, quality }),
        captureSource: 'network',
        capturedAt: Date.now(),
      }

      if (isAudio) {
        rememberTabAudioCandidate(details.tabId, candidate)
      } else {
        rememberTabCandidate(details.tabId, candidate)
      }
    } catch {}
    return
  }
  if (contentType.startsWith('audio/') || isAudioRequest(details.url)) return
  if (isDefinitelyNotMediaContentType(contentType) && !dispositionIsMedia) return
  if (!isMediaRequest(details.url) && !isMediaContentType(contentType) && !dispositionIsMedia) return

  rememberTabCandidate(details.tabId, {
    url: mediaUrl,
    filename: dispositionFilename
      || (filenameTitle ? `${filenameTitle}.mp4` : mediaFilename(details.url, source)),
    mimeType: contentType || mediaMimeType(details.url),
      source,
      contentLength,
      pageUrl,
      referer: pageUrl,
      requestHeaders,
      qualityLabel: undefined,
      height: undefined,
      captureSource: 'network',
      capturedAt: Date.now(),
  })
}, { urls: ['<all_urls>'] }, ['responseHeaders'])

// ===== Download intercept listener =====
chrome.downloads.onDeterminingFilename.addListener((item, suggest) => {
  // Read storage directly to avoid race with async SW startup
  chrome.storage.local.get([GLOBAL_INTERCEPT_KEY]).then((stored) => {
    if (stored[GLOBAL_INTERCEPT_KEY] === true) { suggest(); return }

    if (isBypassed(item.finalUrl || item.url)) { suggest(); return }
    if (isHostDisabled(item.finalUrl || item.url)) { suggest(); return }
    if (!interceptEnabled) { suggest(); return }

    // 不要用 desktopAvailable 做门禁：它是 service worker 内存里的变量，
    // SW 被回收后必然回到 false，而 SSE 也要等重连才置 true——
    // 这段时间里桌面端明明在线，拦截却是关闭的。
    // handleDownloadIntercept 内部本来就会做一次带超时的健康检查，
    // 离线时它会自己降级放行，这里的快速判断纯属多余且有害。
    handleDownloadIntercept(item, suggest)
  })
  return true  // tell Chrome: suggest will be called asynchronously
})

// ===== Local API credentials =====

/** 从 storage 恢复上次的令牌与端口，避免每次 SW 唤醒都要等握手。 */
function restoreApiCredentials() {
  chrome.storage.local.get([API_TOKEN_KEY, API_PORT_KEY], (stored) => {
    void chrome.runtime.lastError
    const token = typeof stored[API_TOKEN_KEY] === 'string' ? stored[API_TOKEN_KEY] : ''
    const port = Number(stored[API_PORT_KEY])
    if (token) setApiCredentials(token, Number.isFinite(port) && port > 0 ? port : 0)
  })
}

/** 通过 Native Messaging 向宿主索取最新令牌。拿不到就继续用缓存值。 */
async function handshake() {
  const port = nativePort || connectNative()
  if (!port) return
  try {
    port.postMessage({ type: 'handshake' })
  } catch {
    nativePort = null
    nativeHostRetryAt = Date.now() + NATIVE_RETRY_COOLDOWN_MS
  }
}

let lastHandshakeAt = 0
/**
 * 401 / 宿主重连后刷新会话：清冷却 → 重新握手 → 重建 SSE。
 * 2 秒内只做一次，避免一次失败触发连环重试。
 */
function refreshDesktopSession() {
  const now = Date.now()
  if (now - lastHandshakeAt < 2000) return
  lastHandshakeAt = now
  nativeHostRetryAt = 0
  void handshake()
  connectSse()
}

// intercept.ts 的下载接管路径遇到 401 时走这里：与 DOWNLOAD_NOW 路径共用同一套
// 通知 + 会话刷新，避免两条路径的鉴权处理分叉。
setAuthFailureHandler(reportAuthFailure)

// ===== Initialize (runs on every worker startup, including wake from suspension) =====
loadStorageState()
setupStorageListener()
// Restore per-tab captures and re-establish desktop connectivity on every wake.
// onInstalled/onStartup only fire at install/browser-launch, NOT when an event
// revives a suspended worker — so this MUST live at module top level.
rehydrateTabMaps()
// 恢复上次握手的令牌，然后重新握手拿最新的（桌面端重启后令牌可能变化）。
restoreApiCredentials()
void handshake()
syncFileTypes()
connectSse()
checkTauriHealth()
