import {
  extractJsonObject, interceptApiCalls,
  dispatchDetail, dispatchRepeated,
  safeNumber, trustedSize, scheduleAttempts,
} from './shared.js'

interface BiliDashStream {
  baseUrl?: string
  base_url?: string
  backupUrl?: string[]
  backup_url?: string[]
  width?: number
  height?: number
  id?: number
  bandwidth?: number
  codecs?: string
  mimeType?: string
  codecid?: number
  size?: number
  frameRate?: number | string
  frame_rate?: number | string
}

interface BiliFormat {
  url: string
  qualityLabel: string
  width: number
  height: number
  bandwidth: number
  contentLength: number
  codecs: string
  format: string
  mimeType: string
  fps: number
  audioUrl?: string
}

const BILIBILI_API_PATTERNS = [
  /\/x\/player\/(?:wbi\/)?playurl/i,
  /\/pgc\/player\/web\/(?:v2\/)?playurl/i,
  /\/x\/player\/playurl/i,
  /\/x\/player\/wbi\/v2/i,
]

function readBilibiliPlayInfo(): any {
  const direct = (window as any).__playinfo__
  if (direct) return direct

  for (const script of document.querySelectorAll('script')) {
    const text = script.textContent || ''
    if (!text.includes('__playinfo__')) continue
    const jsonText = extractJsonObject(text, '__playinfo__')
    if (!jsonText) continue
    try {
      return JSON.parse(jsonText)
    } catch {
      // keep scanning
    }
  }

  return null
}

function readBilibiliInitialState(): any {
  const direct = (window as any).__INITIAL_STATE__
  if (direct) return direct

  for (const script of document.querySelectorAll('script')) {
    const text = script.textContent || ''
    if (!text.includes('__INITIAL_STATE__')) continue
    const jsonText = extractJsonObject(text, '__INITIAL_STATE__')
    if (!jsonText) continue
    try {
      return JSON.parse(jsonText)
    } catch {
      // keep scanning
    }
  }

  return null
}

function heightFromBiliQn(qn?: number) {
  const known: Record<number, number> = {
    127: 4320,
    120: 2160,
    116: 1080,
    112: 1080,
    80: 1080,
    74: 720,
    64: 720,
    32: 480,
    16: 360,
  }
  return qn ? known[qn] || 0 : 0
}

function qualityLabel(stream: BiliDashStream) {
  const height = safeNumber(stream.height) || heightFromBiliQn(stream.id)
  return height > 0 ? `${height}p` : 'default'
}

function normalizeBilibiliUrl(value?: string) {
  if (!value || typeof value !== 'string') return ''
  if (value.startsWith('//')) return `https:${value}`
  return /^https?:\/\//i.test(value) ? value : ''
}

function streamUrl(stream: BiliDashStream) {
  const url = normalizeBilibiliUrl(stream.baseUrl || stream.base_url)
  if (url) return url
  const backup = Array.isArray(stream.backupUrl) ? stream.backupUrl : stream.backup_url
  return normalizeBilibiliUrl(backup?.find(Boolean))
}

function codecSuffix(stream: BiliDashStream) {
  const codecs = String(stream.codecs || '').toLowerCase()
  if (codecs.includes('av01')) return ' AV1'
  if (codecs.includes('hev') || stream.codecid === 12) return ' HEVC'
  return ''
}

function biliContainer(mimeType?: string) {
  const match = /^(?:video|audio)\/([^;\s]+)/i.exec(mimeType || '')
  return (match?.[1] || 'mp4').toLowerCase()
}

function collectBilibiliFormats(playInfo: any): BiliFormat[] {
  const data = playInfo?.result || playInfo?.data || playInfo
  const dash = data?.dash
  if (!dash) return []

  const audio = (dash.audio || [])
    .map((stream: BiliDashStream) => ({
      url: streamUrl(stream),
      bandwidth: safeNumber(stream.bandwidth),
      size: trustedSize(stream.size),
    }))
    .filter((stream: { url: string }) => Boolean(stream.url))
    .sort((a: { bandwidth: number }, b: { bandwidth: number }) => (b.bandwidth || 0) - (a.bandwidth || 0))[0]

  const seen = new Set<string>()
  const formats: BiliFormat[] = []
  for (const stream of dash.video || []) {
    const url = streamUrl(stream)
    if (!url) continue
    const height = safeNumber(stream.height) || heightFromBiliQn(stream.id)
    const codecs = String(stream.codecs || '')
    const videoSize = trustedSize(stream.size)
    const key = `${height}:${stream.codecid || ''}:${codecs}:${url}`
    if (seen.has(key)) continue
    seen.add(key)
    formats.push({
      url,
      qualityLabel: `${qualityLabel(stream)}${codecSuffix(stream)}`,
      height,
      width: safeNumber(stream.width),
      bandwidth: safeNumber(stream.bandwidth),
      contentLength: videoSize > 0 ? videoSize + (audio?.size || 0) : 0,
      codecs,
      format: biliContainer(stream.mimeType),
      mimeType: stream.mimeType || 'video/mp4',
      fps: safeNumber(stream.frameRate || stream.frame_rate),
      audioUrl: audio?.url,
    })
  }

  // 音频流作为独立候选（供菜单显示音频下载选项）
  for (const stream of dash.audio || []) {
    const url = streamUrl(stream)
    if (!url) continue
    const audioSize = trustedSize(stream.size)
    formats.push({
      url,
      qualityLabel: '音频',
      height: 0,
      width: 0,
      bandwidth: safeNumber(stream.bandwidth),
      contentLength: audioSize,
      codecs: String(stream.codecs || ''),
      format: biliContainer(stream.mimeType),
      mimeType: stream.mimeType || 'audio/mp4',
      fps: 0,
    })
  }

  return formats.sort((a, b) =>
    (b.height || 0) - (a.height || 0)
    || (b.bandwidth || 0) - (a.bandwidth || 0)
  )
}

function bilibiliTitle() {
  const state = readBilibiliInitialState()
  return state?.videoData?.title
    || state?.mediaInfo?.title
    || document.querySelector<HTMLMetaElement>('meta[name="title"]')?.content
    || document.title.replace(/\s*[-_]\s*(\u54d4\u54e9\u54d4\u54e9|bilibili).*$/i, '')
}

function collectBilibiliSubtitles(playInfo: any): Array<{ lang: string; label: string; url: string; format: string }> {
  const subs = playInfo?.data?.subtitle?.subtitles
    || playInfo?.result?.subtitle?.subtitles
  if (!Array.isArray(subs)) return []
  return subs
    .filter((s: any) => s.subtitle_url)
    .map((s: any) => ({
      lang: s.lan || 'und',
      label: s.lan_doc || s.lan || 'Unknown',
      url: s.subtitle_url.startsWith('//') ? 'https:' + s.subtitle_url : s.subtitle_url,
      format: 'bilibili-json',
    }))
}

function dispatchBilibiliVideo() {
  if (!/bilibili\.com$/i.test(location.hostname) && !/\.bilibili\.com$/i.test(location.hostname)) return

  const playInfo = readBilibiliPlayInfo()
  const formats = collectBilibiliFormats(playInfo)
  if (formats.length === 0) return
  // 页面内嵌的 __playinfo__ 也可能是切 P 之后残留的旧内容，同样按流地址校验一次
  if (!formatsBelongToCurrentPage(formats, currentPageIdentity())) return

  dispatchDetail({
    platform: 'bilibili',
    title: bilibiliTitle(),
    formats,
    subtitles: collectBilibiliSubtitles(playInfo),
  })
}

// 当前页面的视频身份。DASH 响应体里没有任何视频标识（只有 dash/quality/timelength），
// 只能拿"发起请求时的 URL 参数"和页面自身的 bvid/cid 对齐。
function currentPageIdentity() {
  const state = readBilibiliInitialState()
  const bvid = (
    String(state?.bvid || state?.videoData?.bvid || '') || readBvidFromLocation()
  ).toUpperCase()
  const cids = new Set<string>()
  const addCid = (value: unknown) => {
    if (value) cids.add(String(value))
  }
  addCid(state?.videoData?.cid)
  addCid(state?.cid)
  const pages = Array.isArray(state?.videoData?.pages) ? state.videoData.pages : []
  for (const page of pages) addCid(page?.cid)
  // 分P 切换时 __INITIAL_STATE__ 不一定同步，用 URL 的 p= / index_N.html 再定位一次
  const pageIndex = Number(
    /[?&]p=(\d+)/i.exec(window.location.search)?.[1] || /\/index_(\d+)\.html/i.exec(window.location.pathname)?.[1] || 1,
  ) || 1
  addCid(pages[pageIndex - 1]?.cid)
  for (const ep of Array.isArray(state?.epList) ? state.epList : []) addCid(ep?.cid)
  addCid(state?.playerInfo?.cid)
  return { bvid, cids }
}

function readBvidFromLocation() {
  return /\/(BV[\w]+)/i.exec(window.location.pathname)?.[1] || ''
}

// 播放器会在当前页面上预取"下一个推荐视频"的 playurl，而那个响应和当前视频的响应长得
// 一模一样。不做归属判断，别的视频的流就会不断混进当前页候选项——下载下来的内容
// 对不上，文件名却还用当前页标题。两处信号都只在"能确定比较对象"时才判定，判不了就
// 放行：宁可多留候选项，也不能让按钮在番剧等页面上失效。
function playurlBelongsToCurrentPage(
  requestUrl: string,
  identity: ReturnType<typeof currentPageIdentity>,
) {
  let params: URLSearchParams
  try {
    params = new URL(requestUrl, window.location.href).searchParams
  } catch {
    return true
  }
  const bvid = (params.get('bvid') || '').toUpperCase()
  if (bvid && identity.bvid) return bvid === identity.bvid
  const cid = params.get('cid') || ''
  if (cid && identity.cids.size > 0) return identity.cids.has(cid)
  return true
}

// 兜底：老播放器把参数放在 POST body 里，URL 上什么标识都没有。B站的 m4s 路径形如
// /upgcxcode/40/35/<cid>/<cid>-1-30032.m4s，内嵌的正是 cid，可以直接按流地址判归属。
function formatsBelongToCurrentPage(
  formats: BiliFormat[],
  identity: ReturnType<typeof currentPageIdentity>,
) {
  if (identity.cids.size === 0) return true
  const embedded = new Set<string>()
  for (const format of formats) {
    const match = /\/(\d{9,})-\d+-\d+\.(?:m4s|mp4|flv|f4v)(?:[?#]|$)/i.exec(format.url || '')
    if (match) embedded.add(match[1])
  }
  if (embedded.size === 0) return true
  for (const cid of embedded) {
    if (identity.cids.has(cid)) return true
  }
  return false
}

function dispatchBilibiliPayload(payload: unknown, requestUrl = '') {
  const identity = currentPageIdentity()
  if (!playurlBelongsToCurrentPage(requestUrl, identity)) return
  let data = payload
  if (typeof payload === 'string') {
    try { data = JSON.parse(payload) } catch { return }
  }
  const formats = collectBilibiliFormats(data)
  if (formats.length > 0 && !formatsBelongToCurrentPage(formats, identity)) return
  const subtitles = collectBilibiliSubtitles(data)
  if (formats.length === 0 && subtitles.length === 0) return

  dispatchDetail({
    platform: 'bilibili',
    title: bilibiliTitle(),
    formats,
    subtitles,
  })
}

interceptApiCalls(
  BILIBILI_API_PATTERNS,
  (text, url) => dispatchBilibiliPayload(text, url),
  { maxSize: 5 * 1024 * 1024, urlKey: '__videoToolBilibiliUrl' },
)

let bilibiliSubtitlesFetched = false

async function fetchBilibiliSubtitles() {
  if (bilibiliSubtitlesFetched) return
  if (!/bilibili\.com$/i.test(location.hostname) && !/\.bilibili\.com$/i.test(location.hostname)) return

  const state = readBilibiliInitialState()
  let aid = state?.aid || state?.videoData?.aid
  let cid = state?.videoData?.cid || state?.videoData?.pages?.[0]?.cid || state?.playerInfo?.cid

  // Fallback: only scan HTML if state doesn't have aid/cid
  if (!aid || !cid) {
    const html = document.documentElement.innerHTML
    if (!aid) aid = /aid["']?\s*[:=]\s*["']?(\d+)/i.exec(html)?.[1]
    if (!cid) cid = /cid["']?\s*[:=]\s*["']?(\d+)/i.exec(html)?.[1]
  }
  if (!aid || !cid) return

  bilibiliSubtitlesFetched = true
  try {
    const resp = await fetch(`https://api.bilibili.com/x/player/wbi/v2?aid=${aid}&cid=${cid}`, {
      credentials: 'include',
    })
    if (!resp.ok) return
    const json = await resp.json()
    const subtitles = collectBilibiliSubtitles(json)
    if (subtitles.length > 0) {
      dispatchDetail({
        platform: 'bilibili',
        title: bilibiliTitle(),
        formats: [],
        subtitles,
      })
    }
  } catch {
    // ignore fetch errors
  }
}

scheduleAttempts(dispatchBilibiliVideo, { delays: [300, 1200, 3000] })
// Delayed subtitle fetch — wait for page to fully load
setTimeout(() => { void fetchBilibiliSubtitles() }, 1500)
setTimeout(() => { void fetchBilibiliSubtitles() }, 4000)
