interface XhsFormat {
  url: string
  qualityLabel: string
  width: number
  height: number
  bitrate: number
  format: string
}

const XHS_API_PATTERNS = [
  /\/api\/sns\/web\/v1\/feed/,
  /\/api\/sns\/web\/v2\/note/,
]

function collectXhsFormats(stream: any): XhsFormat[] {
  const formats: XhsFormat[] = []
  if (!stream || typeof stream !== 'object') return formats

  for (const key of Object.keys(stream)) {
    const entries = stream[key]
    if (!Array.isArray(entries)) continue

    for (const item of entries) {
      const url = item?.masterUrl || item?.master_url || item?.url || item?.backupUrl
      if (typeof url !== 'string' || !url.startsWith('http')) continue
      if (/\.(m4a|mp3|aac|ogg)(\?|$)/i.test(url)) continue

      const height = Number(item?.height || 0)
      const bitrate = Number(item?.bitrate || item?.avgBitrate || 0)
      formats.push({
        url,
        qualityLabel: height > 0 ? `${height}P` : key,
        width: Number(item?.width || 0),
        height,
        bitrate,
        format: 'mp4',
      })
    }
  }

  return formats.sort((a, b) => (b.height || 0) - (a.height || 0) || (b.bitrate || 0) - (a.bitrate || 0))
}

function parseXhsPayload(payload: unknown) {
  let data: any = payload
  if (typeof payload === 'string') {
    try {
      data = JSON.parse(payload)
    } catch {
      return null
    }
  }

  const note = data?.data?.note
    || data?.data?.items?.[0]?.note
    || data?.data?.items?.[0]?.note_card
    || data?.data?.items?.[0]?.noteCard
    || data?.note

  const stream = note?.video?.media?.stream || note?.video?.stream
  const formats = collectXhsFormats(stream)
  if (formats.length === 0) return null

  return {
    platform: 'xiaohongshu',
    title: note?.title || note?.desc || document.title || '',
    formats,
  }
}

function dispatchXhsVideo(result: any) {
  if (!result) return
  window.dispatchEvent(new CustomEvent('__video_tool_platform_video', { detail: result }))
  window.postMessage({ source: 'video-tool-platform-video', detail: result }, '*')
}

function tryReadInitialState() {
  const state = (window as any).__INITIAL_STATE__
    || (window as any).__INITIAL_DATA__
    || (window as any).__APOLLO_STATE__
  const result = parseXhsPayload(state)
  if (result) dispatchXhsVideo(result)
}

const originalFetch = window.fetch
window.fetch = async function (...args: Parameters<typeof fetch>) {
  const input = args[0]
  const url = input instanceof Request ? input.url : String(input)
  const response = await originalFetch.apply(this, args)

  if (XHS_API_PATTERNS.some(pattern => pattern.test(url))) {
    response.clone().text().then((text) => {
      if (text.length <= 5 * 1024 * 1024) {
        dispatchXhsVideo(parseXhsPayload(text))
      }
    }).catch(() => {})
  }

  return response
}

const originalOpen = XMLHttpRequest.prototype.open
const originalSend = XMLHttpRequest.prototype.send

XMLHttpRequest.prototype.open = function (method: string, url: string | URL, ...rest: any[]) {
  ;(this as any).__videoToolUrl = String(url)
  return (originalOpen as any).apply(this, [method, url, ...rest])
}

XMLHttpRequest.prototype.send = function (...args: any[]) {
  this.addEventListener('load', function () {
    const url = (this as any).__videoToolUrl || ''
    if (!XHS_API_PATTERNS.some(pattern => pattern.test(url))) return
    const text = String((this as XMLHttpRequest).responseText || '')
    if (text.length <= 5 * 1024 * 1024) {
      dispatchXhsVideo(parseXhsPayload(text))
    }
  })
  return (originalSend as any).apply(this, args)
}

tryReadInitialState()
window.setTimeout(tryReadInitialState, 500)
window.setTimeout(tryReadInitialState, 1800)
