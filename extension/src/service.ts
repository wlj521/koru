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
  pageUrl?: string
  referer?: string
  contentLength?: number
}

const tabCandidates = new Map<number, Candidate[]>()
let disabledHosts = new Set<string>()

chrome.storage.local.get([DISABLED_HOSTS_KEY], (result) => {
  disabledHosts = new Set(Array.isArray(result[DISABLED_HOSTS_KEY]) ? result[DISABLED_HOSTS_KEY] as string[] : [])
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
  const disabled = isHostDisabled(url)
  chrome.action.setBadgeText({ tabId, text: disabled ? 'OFF' : '' })
  chrome.action.setBadgeBackgroundColor({ tabId, color: disabled ? '#6b7280' : '#16a34a' })
  chrome.action.setTitle({
    tabId,
    title: disabled ? 'Video Tool 已在此网站禁用，点击启用' : 'Video Tool 已启用，点击在此网站禁用',
  })
}

function detectSource(url: string) {
  const lower = url.toLowerCase()
  if (lower.includes('youtube.com') || lower.includes('googlevideo.com')) return 'youtube'
  if (lower.includes('bilibili.com') || lower.includes('bilivideo.com')) return 'bilibili'
  if (lower.includes('douyin.com') || lower.includes('douyinvod.com')) return 'douyin'
  if (lower.includes('xiaohongshu.com') || lower.includes('xhscdn.com')) return 'xiaohongshu'
  return 'video'
}

function mediaMimeType(url: string) {
  const lower = url.toLowerCase()
  if (lower.includes('.m3u8')) return 'application/vnd.apple.mpegurl'
  if (lower.includes('.mpd')) return 'application/dash+xml'
  return 'video/mp4'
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

function isMediaRequest(url: string) {
  const lower = url.toLowerCase()
  if (isAudioRequest(url)) return false
  return /\.(mp4|m4s|m3u8|mpd|webm)(\?|$)/i.test(lower)
    || lower.includes('mime=video')
    || lower.includes('videoplayback')
    || lower.includes('bilivideo.com')
    || lower.includes('douyinvod.com')
    || lower.includes('sns-video')
    || lower.includes('xhscdn.com')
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

function mergeCandidates(first: Candidate[], second: Candidate[]) {
  const merged = new Map<string, Candidate>()
  for (const candidate of [...first, ...second]) {
    merged.set(`${candidate.source}:${candidate.url}`, candidate)
  }
  return [...merged.values()].slice(-30)
}

function rememberTabCandidate(tabId: number, candidate: Candidate) {
  const next = mergeCandidates(tabCandidates.get(tabId) || [], [candidate])
  tabCandidates.set(tabId, next)
  chrome.storage.local.set({ candidates: next })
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

function postDownloadToDesktopApi(msg: { url: string; filename?: string; platform?: string; pageUrl?: string; audioUrl?: string; referer?: string }) {
  fetch(`${DESKTOP_API}/download`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({
      url: msg.url,
      filename: msg.filename,
      platform: msg.platform,
      pageUrl: msg.pageUrl,
      audioUrl: msg.audioUrl,
      referer: msg.referer,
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
      referer: msg.referer,
    })
  })
}

chrome.runtime.onMessage.addListener((msg, sender, sendResponse) => {
  if (msg.type === 'GET_HOST_STATE') {
    sendResponse({ enabled: !isHostDisabled(sender.tab?.url), disabledHosts: [...disabledHosts] })
    return true
  }

  if (msg.type === 'GET_TAB_CANDIDATES') {
    if (isHostDisabled(sender.tab?.url)) {
      sendResponse({ candidates: [] })
      return true
    }
    sendResponse({ candidates: tabCandidates.get(sender.tab?.id ?? -1) || [] })
    return true
  }

  if (msg.type === 'DOWNLOAD_CANDIDATES') {
    if (isHostDisabled(sender.tab?.url)) return true
    const merged = mergeCandidates(tabCandidates.get(sender.tab?.id ?? -1) || [], msg.candidates || [])
    if (sender.tab?.id !== undefined) {
      tabCandidates.set(sender.tab.id, merged)
    }
    if (nativePort) {
      postNativeMessage({
        type: 'candidates',
        candidates: merged,
        tabId: sender.tab?.id,
      })
    }
    chrome.storage.local.set({ candidates: merged })
  }

  if (msg.type === 'DOWNLOAD_NOW') {
    if (isHostDisabled(sender.tab?.url)) return true
    postDownloadToDesktopApi(msg)
    chrome.storage.local.set({ lastDownload: { url: msg.url, filename: msg.filename } })
  }

  if (msg.type === 'FETCH_INFO') {
    fetch(msg.url)
      .then(r => r.text())
      .then(text => {
        const contentType = msg.url.includes('youtube') ? 'text/html' : 'application/json'
        sendResponse({ text, contentType })
      })
      .catch(e => sendResponse({ error: String(e) }))
    return true
  }
  return true
})

chrome.runtime.onInstalled.addListener(() => {
  nativeHostUnavailable = false
})

chrome.action.onClicked.addListener((tab) => {
  const host = hostFromUrl(tab.url)
  if (!host || tab.id === undefined) return

  if (disabledHosts.has(host)) {
    disabledHosts.delete(host)
  } else {
    disabledHosts.add(host)
    tabCandidates.delete(tab.id)
  }
  persistDisabledHosts()
  setActionState(tab.id, tab.url)
  chrome.tabs.sendMessage(tab.id, {
    type: 'SET_HOST_ENABLED',
    enabled: !disabledHosts.has(host),
  }).catch(() => {})
})

chrome.tabs.onActivated.addListener(({ tabId }) => {
  chrome.tabs.get(tabId, (tab) => {
    if (chrome.runtime.lastError) return
    setActionState(tabId, tab.url)
  })
})

chrome.tabs.onUpdated.addListener((tabId, changeInfo, tab) => {
  if (changeInfo.status === 'loading' || changeInfo.url) {
    setActionState(tabId, changeInfo.url || tab.url)
  }
})

chrome.webRequest.onHeadersReceived.addListener((details) => {
  if (details.tabId < 0 || details.method !== 'GET') return
  const contentType = details.responseHeaders
    ?.find(header => header.name.toLowerCase() === 'content-type')
    ?.value
    ?.toLowerCase() || ''
  const contentLength = Number(details.responseHeaders
    ?.find(header => header.name.toLowerCase() === 'content-length')
    ?.value || 0)

  if (contentType.startsWith('audio/') || isAudioRequest(details.url)) return
  if (!isMediaRequest(details.url) && !contentType.startsWith('video/')) return
  if (contentLength > 0 && contentLength < 100_000) return

  const source = detectSource(details.url)
  rememberTabCandidate(details.tabId, {
    url: details.url,
    filename: mediaFilename(details.url, source),
    mimeType: contentType || mediaMimeType(details.url),
    source,
    contentLength,
  })
}, { urls: ['<all_urls>'] }, ['responseHeaders'])
