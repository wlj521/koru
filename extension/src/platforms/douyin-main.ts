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
  mimeType: string
}

const DOUYIN_API_PATTERNS = [
  /\/aweme\/v\d+\/web\/aweme\/detail/i,
  /\/aweme\/v\d+\/web\/aweme\/post/i,
  /\/aweme\/v\d+\/web\/feed/i,
  /\/aweme\/v\d+\/feed/i,
  /\/aweme\/v\d+\/web\/tab\/feed/i,
  /\/aweme\/v\d+\/web\/general\/search/i,
  /\/aweme\/v\d+\/web\/video\/info/i,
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
  return /^https?:\/\//i.test(decoded) ? decoded : ''
}

function pickAddressUrl(address?: DouyinAddress) {
  const urls = Array.isArray(address?.url_list) ? address!.url_list : []
  return normalizeDouyinUrl(urls.find(url => /^https?:\/\//i.test(normalizeDouyinUrl(url))) || urls[0])
}

function cleanDouyinTitle(value?: string) {
  const text = String(value || '')
    .replace(/\s+/g, ' ')
    .replace(/\u0000/g, '')
    .replace(/抖音[-_ ]?记录美好生活/gi, '')
    .replace(/\s*[-_|]\s*抖音(?:短视频)?\s*$/i, '')
    .trim()
  if (!text || /^douyin\s*[-_]\s*/i.test(text)) return ''
  return text
}

function pageTitleFromSelectors() {
  const selectors = [
    '[data-e2e="browse-video-desc"]',
    '[data-e2e="feed-active-video-desc"]',
    '[data-e2e="video-desc"]',
    '[data-e2e="note-desc"]',
    '[data-e2e*="desc"]',
    'h1',
  ]
  for (const selector of selectors) {
    const elements = [...document.querySelectorAll<HTMLElement>(selector)].slice(0, 12)
    for (const element of elements) {
      const title = cleanDouyinTitle(element.innerText || element.textContent || '')
      if (title) return title
    }
  }
  return ''
}

function pageTitleFallback() {
  const metaTitle = document.querySelector<HTMLMetaElement>('meta[property="og:title"], meta[name="title"]')?.content
  const description = document.querySelector<HTMLMetaElement>('meta[name="description"], meta[property="og:description"]')?.content
  return pageTitleFromSelectors() || cleanDouyinTitle(metaTitle) || cleanDouyinTitle(document.title) || cleanDouyinTitle(description)
}

function douyinAwemeId(value: any) {
  const directValues = [
    value?.aweme_id,
    value?.awemeId,
    value?.item_id,
    value?.itemId,
    value?.group_id,
    value?.groupId,
  ]
  for (const directValue of directValues) {
    const text = String(directValue || '').trim()
    if (/^\d{8,}$/.test(text)) return text
  }

  const textValues = [
    value?.share_url,
    value?.share_info?.share_url,
    value?.seo_info?.canonical_url,
    value?.schema,
  ]
  for (const textValue of textValues) {
    const text = String(textValue || '')
    const match = /(?:aweme_id|awemeId|item_id|itemId|group_id|groupId|modal_id|modalId)[^0-9]{0,24}(\d{8,})/.exec(text)
      || /\/(?:share\/)?video\/(\d{8,})/.exec(text)
    if (match?.[1]) return match[1]
  }

  return ''
}

function currentPageAwemeId() {
  const text = `${window.location.href} ${window.location.pathname}`
  const match = /\/video\/(\d{8,})/.exec(text)
    || /(?:aweme_id|awemeId|item_id|itemId|group_id|groupId|modal_id|modalId)[^0-9]{0,24}(\d{8,})/.exec(text)
  return match?.[1] || ''
}

function isGenericDouyinTitle(title?: string) {
  return !title || /^douyin_\d+$/i.test(title)
}

function douyinNumber(value: unknown) {
  const parsed = Number(value || 0)
  return Number.isFinite(parsed) ? parsed : 0
}

function douyinTrustedSize(value: unknown) {
  const parsed = douyinNumber(value)
  return parsed >= 100_000 && parsed <= 200 * 1024 * 1024 * 1024 ? parsed : 0
}

function labelFromDouyinGear(gear?: string) {
  const text = String(gear || '').trim()
  const heightMatch = /(?:^|[_-])(\d{3,4})(?:[_-]|$)/.exec(text)
  if (heightMatch) return `${Number(heightMatch[1])}p`
  if (/origin|source/i.test(text)) return 'source'
  if (/normal|default/i.test(text)) return 'default'
  return text
}

function isLikelyDouyinVideoUrl(url: string) {
  const lower = url.toLowerCase()
  if (/\.(jpe?g|png|webp|gif|avif|svg|css|js)(\?|$)/i.test(lower)) return false
  if (lower.includes('douyinvod.com')) return true
  if (/\.(mp4|m4v|webm|m3u8|mpd)(\?|$)/i.test(lower)) return true
  return lower.includes('/obj/') && (lower.includes('video') || lower.includes('tos-') || lower.includes('play'))
}

function labelFromDouyinKey(key: string) {
  const text = String(key || "").trim();

  if (/bytevc|h265|265|hevc/i.test(text)) return "H265";
  if (/h264|264/i.test(text)) return "H264";

  if (/low/i.test(text)) return "low bitrate";

  // 屏蔽来源类标签：origin / source / download / default 不返回
  const gearLabel = labelFromDouyinGear(text);
  if (gearLabel && !/source|origin|download|default|play_addr|download_addr/i.test(gearLabel))
    return gearLabel;

  return ""; // fallback 空字符串，不显示来源类
}

function qualityLabelFromBitrate(item: DouyinBitrate, address?: DouyinAddress) {
  const height = douyinNumber(address?.height)
  if (height > 0) return `${height}p`
  const gearLabel = labelFromDouyinGear(item.gear_name)
  if (gearLabel) return gearLabel
  if (item.quality_type !== undefined) return `Q${item.quality_type}`
  return 'default'
}

function pushUniqueFormat(formats: DouyinFormat[], format: DouyinFormat) {
  if (!format.url || formats.some(item => item.url === format.url)) return
  formats.push(format)
}

function pushAddressFormat(
  formats: DouyinFormat[],
  address: DouyinAddress | undefined,
  video: any,
  qualityLabel?: string,
  bitrate = 0,
) {
  const url = pickAddressUrl(address);
  if (!url || !isLikelyDouyinVideoUrl(url)) return;
  const height = douyinNumber(address?.height || video.height);
  // height + 编码
  const labelParts = [];
  if (height > 0) labelParts.push(`${height}p`);
  if (qualityLabel) labelParts.push(qualityLabel);

  const label = labelParts.join(" ").trim();
  if (!label) return; // 空标签就不加
  pushUniqueFormat(formats, {
    url,
    qualityLabel:label,
    width: douyinNumber(address?.width || video.width),
    height,
    bitrate,
    contentLength: douyinTrustedSize(address?.data_size),
    format: "mp4",
    mimeType: "video/mp4",
  });
}

function walkDouyinFormatAddresses(
  node: unknown,
  key: string,
  owner: any,
  formats: DouyinFormat[],
  depth = 0,
  seen = new WeakSet<object>(),
) {
  if (!node || typeof node !== 'object' || depth > 6) return
  if (seen.has(node as object)) return
  seen.add(node as object)

  const obj = node as any
  if (Array.isArray(obj.url_list)) {
    pushAddressFormat(
      formats,
      obj as DouyinAddress,
      owner || obj,
      labelFromDouyinKey(key),
      douyinNumber(owner?.bit_rate || owner?.bitrate || obj.bit_rate || obj.bitrate),
    )
  }

  for (const childKey of Object.keys(obj).slice(0, 80)) {
    if (/cover|avatar|image|poster|thumb|music|audio|sound|sticker|effect/i.test(childKey)) continue
    const child = obj[childKey]
    if (!child || typeof child !== 'object') continue
    if (
      depth <= 1
      || /play|download|addr|url|bit[_-]?rate|video|stream|h26|bytevc|dash|format|src/i.test(childKey)
      || Array.isArray(child)
    ) {
      if (Array.isArray(child)) {
        child.slice(0, 24).forEach(item => walkDouyinFormatAddresses(item, childKey, item || owner, formats, depth + 1, seen))
      } else {
        walkDouyinFormatAddresses(child, childKey, obj, formats, depth + 1, seen)
      }
    }
  }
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
      width: douyinNumber(address?.width || video.width),
      height: douyinNumber(address?.height || video.height),
      bitrate: douyinNumber(item.bit_rate),
      contentLength: douyinTrustedSize(address?.data_size),
      format: 'mp4',
      mimeType: 'video/mp4',
    })
  }

  if (fallbackUrl) {
    const height = douyinNumber(fallbackAddress?.height || video.height)
    pushUniqueFormat(formats, {
      url: fallbackUrl,
      qualityLabel: height > 0 ? `${height}p` : 'default',
      width: douyinNumber(fallbackAddress?.width || video.width),
      height,
      bitrate: douyinNumber(video.bit_rate),
      contentLength: douyinTrustedSize(fallbackAddress?.data_size),
      format: 'mp4',
      mimeType: 'video/mp4',
    })
  }

  const extraAddresses: Array<[DouyinAddress | undefined, string]> = [
    [video.play_addr_h264, 'H264'],
    [video.play_addr_265, 'H265'],
    [video.play_addr_bytevc1, 'ByteVC1'],
    [video.play_addr_lowbr, 'low bitrate'],
  ]
  for (const [address, label] of extraAddresses) {
    pushAddressFormat(formats, address, video, label, douyinNumber(video.bit_rate))
  }
  walkDouyinFormatAddresses(video, 'video', video, formats)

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

  const awemeId = douyinAwemeId(aweme)
  const metadataTitle = cleanDouyinTitle(aweme.desc)
    || cleanDouyinTitle(aweme.title)
    || cleanDouyinTitle(aweme.preview_title)
    || cleanDouyinTitle(aweme.share_info?.share_title)
    || cleanDouyinTitle(aweme.seo_info?.title)
  const fallbackTitle = pageTitleFallback()
  const hasMetadata = Boolean(
    awemeId
    || metadataTitle
    || aweme.share_info
    || aweme.seo_info
    || aweme.statistics
    || aweme.author
    || aweme.mix_info
  )
  if (!hasMetadata && !fallbackTitle) return null

  return {
    platform: 'douyin',
    awemeId,
    title: metadataTitle || fallbackTitle || `douyin_${Date.now()}`,
    formats,
  }
}

function detailKey(detail: any) {
  return detail?.awemeId || detail?.formats?.[0]?.url || detail?.title || ''
}

function collectDouyinDetails(value: unknown, depth = 0, seen = new WeakSet<object>(), results: any[] = []) {
  if (!value || typeof value !== 'object' || depth > 8 || results.length >= 24) return results
  if (seen.has(value as object)) return results
  seen.add(value as object)

  const direct = detailFromAweme(value as any)
  if (direct) {
    const key = detailKey(direct)
    if (key && !results.some(item => detailKey(item) === key)) results.push(direct)
    if (results.length >= 24) return results
  }

  const obj = value as any
  const priorityKeys = ['aweme_detail', 'aweme', 'detail', 'item', 'data', 'video']
  for (const key of priorityKeys) {
    collectDouyinDetails(obj[key], depth + 1, seen, results)
    if (results.length >= 24) return results
  }

  const lists = [obj.aweme_list, obj.item_list, obj.items, obj.list, obj.data]
  for (const list of lists) {
    if (!Array.isArray(list)) continue
    for (const item of list.slice(0, 24)) {
      collectDouyinDetails(item, depth + 1, seen, results)
      if (results.length >= 24) return results
    }
  }

  if (depth >= 3) return results
  for (const key of Object.keys(obj).slice(0, 80)) {
    if (priorityKeys.includes(key)) continue
    collectDouyinDetails(obj[key], depth + 1, seen, results)
    if (results.length >= 24) return results
  }

  return results
}

function detailScore(detail: any) {
  const pageAwemeId = currentPageAwemeId()
  let score = 0
  if (detail?.awemeId) score += 80
  if (detail?.awemeId && pageAwemeId && detail.awemeId === pageAwemeId) score += 240
  if (detail?.title && !isGenericDouyinTitle(detail.title)) score += 180
  if (detail?.title && detail.title.length >= 6) score += 40
  if (Array.isArray(detail?.formats)) score += Math.min(40, detail.formats.length * 10)
  if (detail?.current) score += 120
  return score
}

function bestDouyinDetail(details: any[]) {
  if (!Array.isArray(details) || details.length === 0) return null
  return [...details].sort((a, b) =>
    detailScore(b) - detailScore(a)
    || Number(Boolean(b?.awemeId)) - Number(Boolean(a?.awemeId))
    || Number(!isGenericDouyinTitle(b?.title)) - Number(!isGenericDouyinTitle(a?.title))
  )[0] || null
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
  const details = collectDouyinDetails(data)
  const best = bestDouyinDetail(details)
  if (best) {
    best.current = Boolean(best.awemeId && best.awemeId === currentPageAwemeId())
  }
  return best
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
  for (const state of [
    (window as any).__INITIAL_STATE__,
    (window as any).__UNIVERSAL_DATA_FOR_REHYDRATION__,
    (window as any).SIGI_STATE,
  ]) {
    const detail = parseDouyinPayload(state)
    if (detail) {
      dispatchRepeated(detail)
      return
    }
  }

  const scripts = [
    document.querySelector<HTMLScriptElement>('script#RENDER_DATA')?.textContent || '',
    document.querySelector<HTMLScriptElement>('script#SIGI_STATE')?.textContent || '',
    document.querySelector<HTMLScriptElement>('script#__UNIVERSAL_DATA_FOR_REHYDRATION__')?.textContent || '',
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
