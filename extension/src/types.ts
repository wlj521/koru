export const NATIVE_HOST = 'com.koru.native'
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

// Cached desktop availability — updated by SSE connection and health checks.
// Used as an instant gate in onDeterminingFilename to avoid blocking browser
// downloads while waiting for a health-check timeout when desktop is offline.
export let desktopAvailable = false

export function setCachedFileTypes(value: string[]) { cachedFileTypes = value }
export function setInterceptEnabled(value: boolean) { interceptEnabled = value }
export function setDesktopAvailable(value: boolean) { desktopAvailable = value }
