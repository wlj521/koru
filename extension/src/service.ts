import {
  NATIVE_HOST, DESKTOP_API, GLOBAL_INTERCEPT_KEY, DISABLED_HOSTS_KEY,
  Candidate, tabCandidates, tabAudioCandidates,
  requestHeadersById, globalInterceptDisabled,
  setGlobalInterceptDisabled, disabledHosts,
  cachedFileTypes, interceptEnabled,
} from './types.js'
import {
  isBypassed, isHostDisabled, hostFromUrl,
  persistDisabledHosts, loadStorageState, setupStorageListener,
  setActionState, safeSendTabMessage, safeGetTab,
  syncFileTypes, handleDownloadIntercept,
  inferFilenameFromLink, showNotification,
  extractFilename,
} from './intercept.js'
import {
  detectSource, mediaMimeType, responseHeaderValue, mediaFilename,
  normalizeMediaUrl, stableServiceMediaUrl, titleFromUrl,
  captureRequestHeaders, rememberRequestHeaders,
  youtubePageUrl,
  youtubeFormatSelectorForDetails,
  isYoutubeVideoRequest, isYoutubeMediaRequest,
  isMediaRequest, isAudioRequest,
  isMediaContentType, isDefinitelyNotMediaContentType,
  mediaSizeFromHeaders,
  mergeCandidates, filterYoutubeCandidatesForPage,
  rememberTabAudioCandidate, rememberTabCandidate,
  bestYoutubeAudioForVideo, findMatchingNetworkCandidate,
  enrichDownloadMessage,
} from './candidates.js'

// ===== Native messaging =====

let nativePort: chrome.runtime.Port | null = null
let nativeHostUnavailable = false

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

// ===== SSE =====

function connectSse(delay = 1000) {
  try {
    const es = new EventSource(`${DESKTOP_API}/api/events`)
    es.addEventListener('file_types_changed', () => { syncFileTypes() })
    es.onopen = () => { delay = 1000 }
    es.onerror = () => {
      es.close()
      setTimeout(() => connectSse(Math.min(delay * 2, 30000)), delay)
    }
  } catch {
    setTimeout(() => connectSse(Math.min(delay * 2, 30000)), delay)
  }
}

// ===== Chrome event listeners =====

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

  setGlobalInterceptDisabled(!globalInterceptDisabled)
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
    try {
      const parsed = new URL(details.url)
      const itag = parsed.searchParams.get('itag') || ''
      const mime = parsed.searchParams.get('mime') || parsed.searchParams.get('mime_type') || ''
      if (itag || mime) {
        pendingYoutubeRequests.set(details.requestId, {
          itag,
          mime,
          capturedAt: Date.now(),
        })
        // Prune stale entries
        if (pendingYoutubeRequests.size > 200) {
          const oldest = pendingYoutubeRequests.keys().next().value
          if (oldest) pendingYoutubeRequests.delete(oldest)
        }
      }
    } catch {}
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
      const known: Record<string, string> = {
        '137': '1080p', '399': '1080p', '136': '720p', '398': '720p',
        '135': '480p', '397': '480p', '134': '360p', '396': '360p',
        '133': '240p', '395': '240p', '160': '144p', '394': '144p',
      }
      const quality = known[itag] || ''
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

    // File type check is handled inside handleDownloadIntercept (with re-sync)
    handleDownloadIntercept(item, suggest)
  })
  return true  // tell Chrome: suggest will be called asynchronously
})

// ===== Initialize =====
loadStorageState()
setupStorageListener()
