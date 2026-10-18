export const NATIVE_HOST = 'com.koru.native'
// 端口以握手结果为准（desktopApi()），这里只保留默认值。
export const DESKTOP_API = 'http://127.0.0.1:17320'
export const DISABLED_HOSTS_KEY = 'disabledHosts'
export const GLOBAL_INTERCEPT_KEY = 'globalInterceptDisabled'

export interface SubtitleInfo {
  lang: string
  label: string
  url: string
  format: string
}

export interface Candidate {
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
  subtitles?: SubtitleInfo[]
}

export const tabCandidates = new Map<number, Candidate[]>()
export const tabAudioCandidates = new Map<number, Candidate[]>()
export const requestHeadersById = new Map<string, Record<string, string>>()
export const requestHeadersByUrl = new Map<string, Record<string, string>>()
export let disabledHosts = new Set<string>()
export let globalInterceptDisabled = false

export function setDisabledHosts(value: Set<string>) { disabledHosts = value }
export function setGlobalInterceptDisabled(value: boolean) { globalInterceptDisabled = value }

// ===== Per-tab candidate persistence (MV3 suspension survival) =====
// The candidate maps live in module scope and are wiped when the service worker
// is suspended. Mirror them to chrome.storage.session (in-memory, survives worker
// restart within a browser session, cleared when the browser closes) so a revived
// worker can restore captures instead of returning an empty list.
export function persistTabMaps() {
  try {
    chrome.storage.session.set({
      koruTabCandidates: [...tabCandidates.entries()],
      koruTabAudioCandidates: [...tabAudioCandidates.entries()],
    })
  } catch {}
}

// Restore maps on a fresh worker start. Never clobbers a tab already populated
// in memory (guards against a write that raced ahead of this async restore).
export async function rehydrateTabMaps(): Promise<void> {
  try {
    const stored = await chrome.storage.session.get(['koruTabCandidates', 'koruTabAudioCandidates'])
    const restore = (into: Map<number, Candidate[]>, entries: unknown) => {
      if (!Array.isArray(entries)) return
      for (const entry of entries as [number, Candidate[]][]) {
        if (Array.isArray(entry) && typeof entry[0] === 'number' && !into.has(entry[0])) {
          into.set(entry[0], entry[1])
        }
      }
    }
    restore(tabCandidates, stored.koruTabCandidates)
    restore(tabAudioCandidates, stored.koruTabAudioCandidates)
  } catch {}
}

// ===== Download intercept: file types + bypass =====
export const DEFAULT_FILE_TYPES = [
  '3gp', '7z', 'aac', 'ace', 'aif', 'apk', 'arj', 'asf', 'avi',
  'bin', 'bz2', 'exe', 'gz', 'gzip', 'img', 'iso', 'lzh',
  'm4a', 'm4v', 'mkv', 'mov', 'mp3', 'mp4', 'mpa', 'mpe', 'mpeg',
  'mpg', 'msi', 'msu', 'ogg', 'ogv', 'pdf', 'plj', 'pps', 'ppt',
  'qt', 'r0*', 'r1*', 'ra', 'rar', 'rm', 'rmvb', 'sea', 'sit',
  'sitx', 'tar', 'tif', 'tiff', 'wav', 'wma', 'wmv', 'z', 'zip',
]
export let cachedFileTypes: string[] = DEFAULT_FILE_TYPES
export let interceptEnabled = true
export const bypassUrls = new Map<string, number>()
export const BYPASS_TTL = 30_000

// 最近一次健康探测 / SSE 连接的结果。**只用于状态展示与诊断**，
// 不要拿它决定「是否拦截下载」——service worker 随时会被回收，
// 这个值随之归零，用作门禁会导致桌面端在线时拦截失效。
export let desktopAvailable = false

export function setCachedFileTypes(value: string[]) { cachedFileTypes = value }
export function setInterceptEnabled(value: boolean) { interceptEnabled = value }
export function setDesktopAvailable(value: boolean) { desktopAvailable = value }

// ===== Local API token =====
// 本地 API 除 /health 外都要求令牌。令牌经 Native Messaging 的 handshake 取得
// （只对本扩展可见），缓存在 storage.local 以便 service worker 重启后复用。
export const API_TOKEN_KEY = 'apiToken'
export const API_PORT_KEY = 'apiPort'

export let apiToken = ''
export let apiPort = 17320

export function setApiCredentials(token: string, port: number) {
  apiToken = token
  if (port > 0) apiPort = port
}

/** 组装带令牌的请求头。 */
export function authHeaders(extra?: Record<string, string>): Record<string, string> {
  return apiToken ? { ...extra, 'X-Koru-Token': apiToken } : { ...extra }
}

/** 本地 API 基址（端口以握手得到的为准）。 */
export function desktopApi(): string {
  return `http://127.0.0.1:${apiPort}`
}

// ===== 鉴权失败回调 =====
// 401 意味着「桌面端在运行，但令牌已过期」，必须重新握手。刷新逻辑住在
// service.ts（依赖握手/SSE 的模块级状态），而 intercept.ts 又会被 service.ts
// 导入——直接互相 import 会形成循环依赖。这里只放一个钩子：service.ts 启动时
// 注册实现，intercept.ts 在 401 时调用。
type AuthFailureHandler = (reason: string) => void
let authFailureHandler: AuthFailureHandler | null = null

export function setAuthFailureHandler(handler: AuthFailureHandler) {
  authFailureHandler = handler
}

/** 通知「令牌被拒」。未注册时静默——单测和 content script 环境没有 service 侧实现。 */
export function notifyAuthFailure(reason: string) {
  authFailureHandler?.(reason)
}
