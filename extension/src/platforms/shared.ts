export function extractJsonObject(text: string, marker: string) {
  const markerIndex = text.indexOf(marker)
  if (markerIndex < 0) return null
  const equalIndex = text.indexOf('=', markerIndex + marker.length)
  if (equalIndex < 0) return null
  const start = text.indexOf('{', equalIndex)
  if (start < 0) return null

  let depth = 0
  let inString = false
  let escaped = false
  for (let index = start; index < text.length; index += 1) {
    const char = text[index]
    if (escaped) { escaped = false; continue }
    if (char === '\\') { escaped = true; continue }
    if (char === '"') { inString = !inString; continue }
    if (inString) continue
    if (char === '{') depth += 1
    if (char === '}') { depth -= 1; if (depth === 0) return text.slice(start, index + 1) }
  }
  return null
}

export function interceptApiCalls(
  patterns: RegExp[],
  onPayload: (text: string) => void,
  options?: { maxSize?: number; urlKey?: string },
) {
  const maxSize = options?.maxSize ?? 8 * 1024 * 1024
  const urlKey = options?.urlKey || '__videoToolInterceptUrl'

  const originalFetch = window.fetch
  window.fetch = async function (...args: Parameters<typeof fetch>) {
    const input = args[0]
    const url = input instanceof Request ? input.url : String(input)
    const response = await originalFetch.apply(this, args)
    if (patterns.some(pattern => pattern.test(url))) {
      response.clone().text().then((text) => {
        if (text.length <= maxSize) onPayload(text)
      }).catch(() => {})
    }
    return response
  }

  const originalOpen = XMLHttpRequest.prototype.open
  const originalSend = XMLHttpRequest.prototype.send
  XMLHttpRequest.prototype.open = function (method: string, url: string | URL, ...rest: any[]) {
    ;(this as any)[urlKey] = String(url)
    return (originalOpen as any).apply(this, [method, url, ...rest])
  }
  XMLHttpRequest.prototype.send = function (...args: any[]) {
    this.addEventListener('load', function () {
      const url = (this as any)[urlKey] || ''
      if (!patterns.some(pattern => pattern.test(url))) return
      const xhr = this as XMLHttpRequest
      if (xhr.responseType && xhr.responseType !== '' && xhr.responseType !== 'text') return
      const text = String(xhr.responseText || '')
      if (text.length <= maxSize) onPayload(text)
    })
    return (originalSend as any).apply(this, args)
  }
}

export function dispatchDetail(detail: any) {
  if (!detail) return
  window.dispatchEvent(new CustomEvent('__koru_platform_video', { detail }))
  window.postMessage({ source: 'koru-platform-video', detail }, '*')
}

export function dispatchRepeated(detail: any, delays = [300, 1200]) {
  dispatchDetail(detail)
  for (const delay of delays) {
    window.setTimeout(() => dispatchDetail(detail), delay)
  }
}

export function safeNumber(value: unknown) {
  const parsed = Number(value || 0)
  return Number.isFinite(parsed) ? parsed : 0
}

export function trustedSize(value: unknown) {
  const parsed = safeNumber(value)
  return parsed >= 100_000 && parsed <= 200 * 1024 * 1024 * 1024 ? parsed : 0
}

export function scheduleAttempts(
  callback: () => void,
  options?: { delays?: number[]; onDomReady?: boolean },
) {
  callback()
  if (options?.onDomReady) {
    document.addEventListener('DOMContentLoaded', callback, { once: true })
  }
  for (const delay of options?.delays || []) {
    window.setTimeout(callback, delay)
  }
}
