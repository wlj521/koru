interface DouyinAddress {
  url_list?: string[]
  data_size?: number
  width?: number
  height?: number
}

interface DouyinBitrate {
  play_addr?: DouyinAddress
  gear_name?: string
  quality_type?: number
  bit_rate?: number
}

interface DouyinFormat {
  url: string
  qualityLabel: string
  width: number
  height: number
  bitrate: number
  contentLength: number
  format: string
}

const DOUYIN_API_PATTERNS = [
  /\/aweme\/v\d+\/web\/aweme\/detail/i,
  /\/aweme\/v\d+\/web\/feed/i,
  /\/aweme\/v\d+\/feed/i,
  /\/aweme\/v\d+\/web\/tab\/feed/i,
  /\/web\/api\/v\d+\/aweme\/iteminfo/i,
]

function normalizeDouyinUrl(value?: string) {
  if (!value || typeof value !== 'string') return ''
  const decoded = value
    .replace(/\\u002F/g, '/')
    .replace(/\\u0026/g, '&')
    .replace(/\\\//g, '/')
    .replace(/&amp;/g, '&')
  if (decoded.startsWith('//')) return `https:${decoded}`
  return decoded
}

function pickAddressUrl(address?: DouyinAddress) {
  const urls = Array.isArray(address?.url_list) ? address!.url_list : []
  return normalizeDouyinUrl(urls.find(url => /^https?:\/\//i.test(normalizeDouyinUrl(url))) || urls[0])
}

function cleanDouyinTitle(value?: string) {
  const text = String(value || '')
    .replace(/\s+/g, ' ')
    .replace(/\u0000/g, '')
    .trim()
  if (!text || /^抖音\s*[-_]\s*记录美好生活/i.test(text)) return ''
  return text
}

function pageTitleFallback() {
  const metaTitle = document.querySelector<HTMLMetaElement>('meta[property="og:title"], meta[name="title"]')?.content
  const description = document.querySelector<HTMLMetaElement>('meta[name="description"], meta[property="og:description"]')?.content
  return cleanDouyinTitle(metaTitle) || cleanDouyinTitle(description) || cleanDouyinTitle(document.title)
}

function qualityLabelFromBitrate(item: DouyinBitrate, address?: DouyinAddress) {
  if (item.gear_name) return item.gear_name
  const height = Number(address?.height || 0)
  if (height > 0) return `${height}P`
  if (item.quality_type !== undefined) return `Q${item.quality_type}`
  return '默认'
}

function pushUniqueFormat(formats: DouyinFormat[], format: DouyinFormat) {
  if (!format.url || formats.some(item => item.url === format.url)) return
  formats.push(format)
}

function collectDouyinFormats(video: any): DouyinFormat[] {
  const formats: DouyinFormat[] = []
  if (!video || typeof video !== 'object') return formats

  const fallbackAddress = video.play_addr || video.download_addr
  const fallbackUrl = pickAddressUrl(fallbackAddress)
  const bitrateList = Array.isArray(video.bit_rate_list) ? video.bit_rate_list as DouyinBitrate[] : []

  for (const item of bitrateList) {
    const address = item.play_addr || fallbackAddress
    const url = pickAddressUrl(address) || fallbackUrl
    if (!url) continue

    pushUniqueFormat(formats, {
      url,
      qualityLabel: qualityLabelFromBitrate(item, address),
      width: Number(address?.width || video.width || 0),
      height: Number(address?.height || video.height || 0),
      bitrate: Number(item.bit_rate || 0),
      contentLength: Number(address?.data_size || 0),
      format: 'mp4',
    })
  }

  if (fallbackUrl) {
    pushUniqueFormat(formats, {
      url: fallbackUrl,
      qualityLabel: Number(fallbackAddress?.height || video.height || 0) > 0 ? `${Number(fallbackAddress?.height || video.height)}P` : '默认',
      width: Number(fallbackAddress?.width || video.width || 0),
      height: Number(fallbackAddress?.height || video.height || 0),
      bitrate: Number(video.bit_rate || 0),
      contentLength: Number(fallbackAddress?.data_size || 0),
      format: 'mp4',
    })
  }

  return formats.sort((a, b) =>
    (b.height || 0) - (a.height || 0)
    || (b.bitrate || 0) - (a.bitrate || 0)
    || (b.contentLength || 0) - (a.contentLength || 0)
  )
}

function detailFromAweme(aweme: any) {
  if (!aweme || typeof aweme !== 'object') return null
  const video = aweme.video || aweme.videoInfo || aweme
  const formats = collectDouyinFormats(video)
  if (formats.length === 0) return null

  return {
    platform: 'douyin',
    title: cleanDouyinTitle(aweme.desc)
      || cleanDouyinTitle(aweme.preview_title)
      || cleanDouyinTitle(aweme.share_info?.share_title)
      || pageTitleFallback()
      || `douyin_${Date.now()}`,
    formats,
  }
}

function findDouyinDetail(value: unknown, depth = 0, seen = new WeakSet<object>()): any {
  if (!value || typeof value !== 'object' || depth > 8) return null
  if (seen.has(value as object)) return null
  seen.add(value as object)

  const direct = detailFromAweme(value as any)
  if (direct) return direct

  const obj = value as any
  const priorityKeys = ['aweme_detail', 'aweme', 'detail', 'item', 'data', 'video']
  for (const key of priorityKeys) {
    const nested = obj[key]
    if (nested) {
      const result = findDouyinDetail(nested, depth + 1, seen)
      if (result) return result
    }
  }

  const lists = [obj.aweme_list, obj.item_list, obj.items, obj.list]
  for (const list of lists) {
    if (!Array.isArray(list)) continue
    for (const item of list.slice(0, 8)) {
      const result = findDouyinDetail(item, depth + 1, seen)
      if (result) return result
    }
  }

  if (depth >= 3) return null
  for (const key of Object.keys(obj).slice(0, 60)) {
    if (priorityKeys.includes(key)) continue
    const result = findDouyinDetail(obj[key], depth + 1, seen)
    if (result) return result
  }

  return null
}

function parseDouyinPayload(payload: unknown) {
  let data = payload
  if (typeof payload === 'string') {
    try {
      data = JSON.parse(payload)
    } catch {
      return null
    }
  }
  return findDouyinDetail(data)
}

function dispatchDouyinVideo(detail: any) {
  if (!detail) return
  window.dispatchEvent(new CustomEvent('__video_tool_platform_video', { detail }))
  window.postMessage({ source: 'video-tool-platform-video', detail }, '*')
}

function dispatchRepeated(detail: any) {
  dispatchDouyinVideo(detail)
  window.setTimeout(() => dispatchDouyinVideo(detail), 300)
  window.setTimeout(() => dispatchDouyinVideo(detail), 1200)
}

function tryReadRenderData() {
  const scripts = [
    document.querySelector<HTMLScriptElement>('script#RENDER_DATA')?.textContent || '',
    document.querySelector<HTMLScriptElement>('script#SIGI_STATE')?.textContent || '',
  ].filter(Boolean)

  for (const text of scripts) {
    const variants = [text]
    try {
      variants.push(decodeURIComponent(text))
    } catch {
      // keep raw variant only
    }

    for (const variant of variants) {
      const detail = parseDouyinPayload(variant)
      if (detail) {
        dispatchRepeated(detail)
        return
      }
    }
  }
}

const douyinOriginalFetch = window.fetch
window.fetch = async function (...args: Parameters<typeof fetch>) {
  const input = args[0]
  const url = input instanceof Request ? input.url : String(input)
  const response = await douyinOriginalFetch.apply(this, args)

  if (DOUYIN_API_PATTERNS.some(pattern => pattern.test(url))) {
    response.clone().text().then((text) => {
      if (text.length <= 5 * 1024 * 1024) {
        dispatchRepeated(parseDouyinPayload(text))
      }
    }).catch(() => {})
  }

  return response
}

const douyinOriginalOpen = XMLHttpRequest.prototype.open
const douyinOriginalSend = XMLHttpRequest.prototype.send

XMLHttpRequest.prototype.open = function (method: string, url: string | URL, ...rest: any[]) {
  ;(this as any).__videoToolDouyinUrl = String(url)
  return (douyinOriginalOpen as any).apply(this, [method, url, ...rest])
}

XMLHttpRequest.prototype.send = function (...args: any[]) {
  this.addEventListener('load', function () {
    const url = (this as any).__videoToolDouyinUrl || ''
    if (!DOUYIN_API_PATTERNS.some(pattern => pattern.test(url))) return
    const text = String((this as XMLHttpRequest).responseText || '')
    if (text.length <= 5 * 1024 * 1024) {
      dispatchRepeated(parseDouyinPayload(text))
    }
  })
  return (douyinOriginalSend as any).apply(this, args)
}

tryReadRenderData()
document.addEventListener('DOMContentLoaded', tryReadRenderData, { once: true })
window.setTimeout(tryReadRenderData, 800)
window.setTimeout(tryReadRenderData, 2200)
