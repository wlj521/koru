import {
  DISABLED_HOSTS_KEY, GLOBAL_INTERCEPT_KEY,
  DEFAULT_FILE_TYPES, BYPASS_TTL,
  cachedFileTypes, interceptEnabled, bypassUrls, disabledHosts, globalInterceptDisabled,
  setCachedFileTypes, setInterceptEnabled, setDisabledHosts, setGlobalInterceptDisabled,
  setDesktopAvailable,
  authHeaders, desktopApi,
  notifyAuthFailure,
  Candidate,
} from './types.js'
import { buildDownloadRequest } from './download-request.js'

export function isBypassed(url: string): boolean {
  const expireAt = bypassUrls.get(url)
  if (expireAt === undefined) return false
  if (Date.now() > expireAt) {
    bypassUrls.delete(url)
    return false
  }
  bypassUrls.delete(url)
  return true
}

export function extractExtension(filenameOrUrl: string): string {
  const filename = filenameOrUrl.replace(/\\/g, '/').split('/').pop() || ''
  const queryStripped = filename.split('?')[0]
  const dotIndex = queryStripped.lastIndexOf('.')
  if (dotIndex === -1) return ''
  return queryStripped.slice(dotIndex + 1).toLowerCase()
}

export function isFileTypeMatch(ext: string, fileTypes: string[]): boolean {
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

export function extractFilename(item: chrome.downloads.DownloadItem): string | undefined {
  if (item.filename) {
    const parts = item.filename.replace(/\\/g, '/').split('/')
    const name = parts[parts.length - 1]
    if (name) return name
  }
  return extractFilenameFromUrl(item.finalUrl || item.url)
}

export function extractFilenameFromUrl(url: string): string | undefined {
  try {
    const pathname = new URL(url).pathname
    const segments = pathname.split('/')
    const last = segments[segments.length - 1]
    if (last && last.includes('.')) return decodeURIComponent(last)
  } catch {}
  return undefined
}

export function inferFilenameFromLink(linkUrl: string, selectionText?: string): string | undefined {
  return extractFilenameFromUrl(linkUrl) || (selectionText && selectionText.trim().length < 200 ? selectionText.trim() : undefined)
}

export async function checkTauriHealth(): Promise<boolean> {
  try {
    const controller = new AbortController()
    const timeout = setTimeout(() => controller.abort(), 600)
    const resp = await fetch(`${desktopApi()}/health`, { signal: controller.signal })
    clearTimeout(timeout)
    if (resp.ok) { setDesktopAvailable(true); return true }
    setDesktopAvailable(false)
    return false
  } catch {
    setDesktopAvailable(false)
    return false
  }
}

export function showNotification(title: string, message: string) {
  chrome.notifications.create({
    type: 'basic',
    iconUrl: chrome.runtime.getURL('tarui-extension-48.png'),
    title,
    message,
    priority: 2,
  })
}

export async function syncFileTypes(): Promise<void> {
  try {
    const resp = await fetch(`${desktopApi()}/api/file-types`, { headers: authHeaders() })
    if (resp.ok) {
      const data = await resp.json()
      setCachedFileTypes(data.file_types || DEFAULT_FILE_TYPES)
      setInterceptEnabled(data.intercept_enabled !== false)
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
  setCachedFileTypes(Array.isArray(stored) ? stored : DEFAULT_FILE_TYPES)
  setInterceptEnabled(cached.downloadInterceptEnabled !== false)
}

export async function handleDownloadIntercept(item: chrome.downloads.DownloadItem, suggest?: () => void) {
  const tauriAvailable = await checkTauriHealth()
  if (!tauriAvailable) { suggest?.(); return }

  // If file type not in cache, re-sync from Tauri (safety net for SSE reconnection gap)
  const ext = extractExtension(item.filename || item.url)
  if (ext && !isFileTypeMatch(ext, cachedFileTypes)) {
    await syncFileTypes()
    if (!isFileTypeMatch(ext, cachedFileTypes)) { suggest?.(); return }
  }

  // Cancel the browser download; consume runtime.lastError to avoid
  // "Unchecked runtime.lastError: Download must be in progress" warnings.
  chrome.downloads.cancel(item.id, () => { void chrome.runtime.lastError })

  const referer = item.referrer || ''
  // 统一构造：浏览器接管只有基础字段（没有音视频双流、字幕、转码），
  // 但键名与其它两条路径共用同一份定义，避免各拼各的。
  const body = buildDownloadRequest({
    url: item.finalUrl || item.url,
    platform: 'browser',
    filename: extractFilename(item),
    pageUrl: referer || undefined,
    referer: referer || undefined,
    contentLength: item.fileSize > 0 ? item.fileSize : undefined,
  })

  let sent = false
  try {
    const resp = await fetch(`${desktopApi()}/download`, {
      method: 'POST',
      headers: authHeaders({ 'Content-Type': 'application/json' }),
      body: JSON.stringify(body),
    })
    sent = resp.ok
    // 401 = 桌面端在跑但令牌过期。必须重新握手，否则每次下载都会静默降级成
    // 浏览器接管，而提示还会把用户引向「Koru 可能未正常运行」这个错误方向。
    if (resp.status === 401) {
      notifyAuthFailure('desktop API rejected the token (HTTP 401)')
    }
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
    'Koru 下载接管失败',
    'Tauri 可能未正常运行，已恢复浏览器下载。请确保 Koru 正在运行。'
  )
}

// ===== Host management =====

export function hostFromUrl(url?: string) {
  if (!url) return ''
  try {
    return new URL(url).hostname.replace(/^www\./, '')
  } catch {
    return ''
  }
}

export function isHostDisabled(url?: string) {
  const host = hostFromUrl(url)
  return Boolean(host && disabledHosts.has(host))
}

export function persistDisabledHosts() {
  chrome.storage.local.set({ [DISABLED_HOSTS_KEY]: [...disabledHosts] })
}

export function loadStorageState() {
  chrome.storage.local.get([DISABLED_HOSTS_KEY], (result) => {
    setDisabledHosts(new Set(Array.isArray(result[DISABLED_HOSTS_KEY]) ? result[DISABLED_HOSTS_KEY] as string[] : []))
  })
  chrome.storage.local.get([GLOBAL_INTERCEPT_KEY], (result) => {
    setGlobalInterceptDisabled(result[GLOBAL_INTERCEPT_KEY] === true)
  })
}

export function setupStorageListener() {
  chrome.storage.onChanged.addListener((changes, area) => {
    if (area === 'local' && DISABLED_HOSTS_KEY in changes) {
      const val = changes[DISABLED_HOSTS_KEY].newValue
      setDisabledHosts(new Set(Array.isArray(val) ? val as string[] : []))
    }
    if (area === 'local' && GLOBAL_INTERCEPT_KEY in changes) {
      setGlobalInterceptDisabled(changes[GLOBAL_INTERCEPT_KEY].newValue === true)
    }
  })
}

export function safeSendTabMessage(tabId: number | undefined, message: unknown) {
  if (tabId === undefined) return
  chrome.tabs.sendMessage(tabId, message).catch((error) => {
    const text = String(error?.message || error)
    if (!text.includes('No tab with id')) {
      console.debug('Koru tab message skipped:', text)
    }
  })
}

// 把开关的最新状态广播给所有标签页：角标逐 tab 重算，内容脚本立刻撤掉/恢复注入的
// 下载按钮。只通知"被点击的那个 tab"会让其他已打开页面继续显示按钮。
export function broadcastEnabledState() {
  chrome.tabs.query({}, (tabs) => {
    for (const tab of tabs) {
      if (tab.id === undefined) continue
      const enabled = !globalInterceptDisabled && !isHostDisabled(tab.url)
      setActionState(tab.id, tab.url)
      safeSendTabMessage(tab.id, { type: 'SET_HOST_ENABLED', enabled })
    }
  })
}

export function safeGetTab(tabId: number, callback: (tab: chrome.tabs.Tab) => void) {
  chrome.tabs.get(tabId, (tab) => {
    if (chrome.runtime.lastError || !tab) return
    callback(tab)
  })
}

export function setActionState(tabId: number | undefined, url: string | undefined) {
  if (tabId === undefined) return
  const disabled = globalInterceptDisabled || isHostDisabled(url)
  chrome.action.setBadgeText({ tabId, text: disabled ? 'OFF' : '' })
  chrome.action.setBadgeBackgroundColor({ tabId, color: disabled ? '#6b7280' : '#16a34a' })
  chrome.action.setTitle({
    tabId,
    title: disabled
      ? globalInterceptDisabled
        ? "Koru 全局已禁用，点击启用"
        : "Koru已在此网站禁用，点击启用"
      : "Koru已启用，点击全局禁用",
  });
}
