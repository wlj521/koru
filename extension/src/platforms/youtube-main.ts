interface YoutubeFormat {
  itag?: number
  url?: string
  signatureCipher?: string
  cipher?: string
  mimeType?: string
  qualityLabel?: string
  width?: number
  height?: number
  fps?: number
  bitrate?: number
  contentLength?: string
  audioQuality?: string
  audioSampleRate?: string
}

interface YoutubePlatformFormat {
  url: string
  qualityLabel: string
  width: number
  height: number
  fps: number
  bitrate: number
  contentLength: number
  format: string
  mimeType: string
  audioUrl?: string
  audioContentLength?: number
  itag?: number
  formatSelector: string
}

// YouTube player API endpoints that return streamingData in the response body
// v1/player is the primary endpoint; variants appear in A/B tests and different clients
const YOUTUBE_PLAYER_API_PATTERNS = [
  /\/youtubei\/v1\/player/i,
  /\/youtubei\/v1\/player\/key_lkq/i,
  /\/youtubei\/v1\/next/i,
  /player\?key=AIzaSy/i,
]

function normalizeYoutubeUrl(url?: string) {
  if (!url || typeof url !== 'string') return ''
  try {
    return new URL(url, location.href).toString()
  } catch {
    return url
  }
}

function youtubePageUrlFromVideoId(videoId?: string) {
  const normalized = String(videoId || '').trim()
  return normalized ? `https://www.youtube.com/watch?v=${normalized}` : ''
}

function urlFromYoutubeFormat(format: YoutubeFormat) {
  const direct = normalizeYoutubeUrl(format.url)
  if (direct) return direct

  const cipher = format.signatureCipher || format.cipher || ''
  if (!cipher) return ''
  const params = new URLSearchParams(cipher)
  const cipherUrl = normalizeYoutubeUrl(params.get('url') || '')
  if (!cipherUrl) return ''

  // YouTube uses two signature schemes:
  //   Old: cipher has `sig=<signature>` (direct signature)
  //   New: cipher has `s=<token>&sp=<param>` (token + param name, e.g. sp=sig)
  const signature = params.get('sig') || params.get('signature') || params.get('s')
  if (!signature) return cipherUrl

  const sp = params.get('sp') || 'signature'
  try {
    const parsed = new URL(cipherUrl)
    parsed.searchParams.set(sp, signature)
    return parsed.toString()
  } catch {
    return cipherUrl
  }
}

function extractJsonAfterMarker(text: string, marker: string) {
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
    if (escaped) {
      escaped = false
      continue
    }
    if (char === '\\') {
      escaped = true
      continue
    }
    if (char === '"') {
      inString = !inString
      continue
    }
    if (inString) continue
    if (char === '{') depth += 1
    if (char === '}') {
      depth -= 1
      if (depth === 0) return text.slice(start, index + 1)
    }
  }
  return null
}

function readYoutubePlayerResponse(): any {
  try {
    const player = (window as any).movie_player
    const playerResponse = typeof player?.getPlayerResponse === 'function' ? player.getPlayerResponse() : null
    if (playerResponse?.streamingData) return playerResponse
  } catch {
    // ignore player access errors
  }

  const direct = (window as any).ytInitialPlayerResponse
  if (direct?.streamingData) return direct

  const playerConfig = (window as any).ytplayer?.config?.args?.player_response
  if (typeof playerConfig === 'string') {
    try {
      const parsed = JSON.parse(playerConfig)
      if (parsed?.streamingData) return parsed
    } catch {
      // keep scanning
    }
  }

  for (const script of document.querySelectorAll('script')) {
    const text = script.textContent || ''
    if (!text.includes('ytInitialPlayerResponse')) continue
    const jsonText = extractJsonAfterMarker(text, 'ytInitialPlayerResponse')
    if (!jsonText) continue
    try {
      const parsed = JSON.parse(jsonText)
      if (parsed?.streamingData) return parsed
    } catch {
      // keep scanning
    }
  }

  return null
}

function cleanYoutubeTitle(value?: string) {
  return String(value || document.title || '')
    .replace(/\s*[-_]\s*YouTube\s*$/i, '')
    .replace(/\s+/g, ' ')
    .trim()
}

function formatBytesToNumber(value?: string) {
  const parsed = Number(value || 0)
  return Number.isFinite(parsed) ? parsed : 0
}

function youtubeContainer(mime?: string) {
  const match = /^(?:video|audio)\/([^;\s]+)/i.exec(mime || '')
  return (match?.[1] || 'mp4').toLowerCase()
}

function isPlayableYoutubeMime(mime?: string) {
  return typeof mime === 'string' && /^(video|audio)\/(mp4|webm)/i.test(mime)
}

function isVideoFormat(format: YoutubeFormat) {
  return Boolean(format.url || format.signatureCipher || format.cipher || format.itag || format.height || format.qualityLabel)
    && /^video\//i.test(format.mimeType || '')
    && isPlayableYoutubeMime(format.mimeType)
}

function isAudioFormat(format: YoutubeFormat) {
  return Boolean(format.url || format.signatureCipher || format.cipher)
    && /^audio\//i.test(format.mimeType || '')
    && isPlayableYoutubeMime(format.mimeType)
}

function collectYoutubeDetail(player: any) {
  if (!player || typeof player !== 'object') return null
  const streamingData = player.streamingData || {}
  const videoId = String(player.videoDetails?.videoId || '').trim()
  if (!videoId) return null
  const formats = [
    ...(Array.isArray(streamingData.formats) ? streamingData.formats : []),
    ...(Array.isArray(streamingData.adaptiveFormats) ? streamingData.adaptiveFormats : []),
  ] as YoutubeFormat[]

  const audioFormats = formats
    .filter(isAudioFormat)
    .sort((a, b) =>
      Number(b.bitrate || 0) - Number(a.bitrate || 0)
      || formatBytesToNumber(b.contentLength) - formatBytesToNumber(a.contentLength)
    )

  function audioForVideo(video: YoutubeFormat) {
    const container = youtubeContainer(video.mimeType)
    // First try: same-container audio that has a usable URL
    const sameContainer = audioFormats.find(item =>
      youtubeContainer(item.mimeType) === container
      && hasUsableAudioUrl(item)
    )
    if (sameContainer) return sameContainer
    // Second try: any audio format with a usable URL (container mismatch is OK — yt-dlp muxes into MKV)
    const anyAudio = audioFormats.find(hasUsableAudioUrl)
    if (anyAudio) return anyAudio
    // Last resort: return the first audio format even if URL might be empty
    return audioFormats[0]
  }

  // Check whether an audio format has a URL we can actually extract
  function hasUsableAudioUrl(format: YoutubeFormat) {
    if (format.url) return true
    const cipher = format.signatureCipher || format.cipher || ''
    if (!cipher) return false
    const params = new URLSearchParams(cipher)
    return Boolean(params.get('url'))
  }

  function formatSelectorFor(video: YoutubeFormat) {
    const height = Number(video.height || 0)
    const itag = String(video.itag || '').trim()
    const mp4VideoAtHeight = height > 0 ? `bv*[height<=${height}][ext=mp4]` : 'bv*[ext=mp4]'
    const bestAtHeight = height > 0 ? `b[height<=${height}]` : 'b'
    const mp4Audio = 'ba[ext=m4a]/ba'
    if (itag) {
      return `${itag}+${mp4Audio}/${itag}/${mp4VideoAtHeight}+${mp4Audio}/${bestAtHeight}[ext=mp4]/${bestAtHeight}`
    }
    return `${mp4VideoAtHeight}+${mp4Audio}/${bestAtHeight}[ext=mp4]/${bestAtHeight}`
  }

  const videoFormats: YoutubePlatformFormat[] = formats
    .filter(isVideoFormat)
    .map((format) => {
      const hasAudio = Boolean(format.audioQuality || format.audioSampleRate || /mp4a|opus/i.test(format.mimeType || ''))
      const audio = hasAudio ? undefined : audioForVideo(format)
      return {
        url: urlFromYoutubeFormat(format),
        qualityLabel: format.qualityLabel || (format.height ? `${format.height}P` : '\u9ed8\u8ba4'),
        width: Number(format.width || 0),
        height: Number(format.height || 0),
        fps: Number(format.fps || 0),
        bitrate: Number(format.bitrate || 0),
        // Total expected size = video stream + audio stream (if paired)
        contentLength: formatBytesToNumber(format.contentLength) + (audio ? formatBytesToNumber(audio.contentLength) : 0),
        format: youtubeContainer(format.mimeType),
        mimeType: format.mimeType || 'video/mp4',
        audioUrl: audio ? urlFromYoutubeFormat(audio) : undefined,
        audioContentLength: audio ? formatBytesToNumber(audio.contentLength) : undefined,
        itag: format.itag,
        formatSelector: formatSelectorFor(format),
      }
    })
    .filter(format => Boolean(format.url || format.itag || format.height || format.qualityLabel))
    .sort((a, b) =>
      (b.height || 0) - (a.height || 0)
      || (b.bitrate || 0) - (a.bitrate || 0)
      || (b.contentLength || 0) - (a.contentLength || 0)
    )

  if (videoFormats.length === 0) return null

  return {
    platform: 'youtube',
    title: cleanYoutubeTitle(player.videoDetails?.title),
    pageUrl: youtubePageUrlFromVideoId(videoId),
    formats: videoFormats,
  }
}

// Cache the last player response in sessionStorage so content script can recover it
// even if postMessage/CustomEvent arrived before its listener was registered
function persistYoutubeResponse(player: any) {
  try {
    const detail = collectYoutubeDetail(player)
    if (!detail) return
    sessionStorage.setItem('vt_yt_player', JSON.stringify({
      detail,
      capturedAt: Date.now(),
      href: location.href,
    }))
  } catch {
    // storage may be full or unavailable
  }
}

function dispatchYoutubeDetail(detail: any) {
  if (!detail) return
  window.dispatchEvent(new CustomEvent('__video_tool_platform_video', { detail }))
  window.postMessage({ source: 'video-tool-platform-video', detail }, '*')
}

function dispatchYoutubeRepeated(detail: any) {
  dispatchYoutubeDetail(detail)
  window.setTimeout(() => dispatchYoutubeDetail(detail), 300)
  window.setTimeout(() => dispatchYoutubeDetail(detail), 1200)
}

function tryDispatchYoutubePlayer() {
  const player = readYoutubePlayerResponse()
  if (player) {
    persistYoutubeResponse(player)
  }
  dispatchYoutubeRepeated(collectYoutubeDetail(player))
}

window.addEventListener('__video_tool_refresh_youtube_player', () => {
  tryDispatchYoutubePlayer()
  window.setTimeout(tryDispatchYoutubePlayer, 200)
  window.setTimeout(tryDispatchYoutubePlayer, 800)
})

const youtubeOriginalFetch = window.fetch
window.fetch = async function (...args: Parameters<typeof fetch>) {
  const input = args[0]
  const url = input instanceof Request ? input.url : String(input)
  const response = await youtubeOriginalFetch.apply(this, args)

  if (YOUTUBE_PLAYER_API_PATTERNS.some(pattern => pattern.test(url))) {
    response.clone().text().then((text) => {
      if (text.length <= 8 * 1024 * 1024) {
        try {
          dispatchYoutubeRepeated(collectYoutubeDetail(JSON.parse(text)))
        } catch {
          // ignore non-player responses
        }
      }
    }).catch(() => {})
  }

  return response
}

const youtubeOriginalOpen = XMLHttpRequest.prototype.open
const youtubeOriginalSend = XMLHttpRequest.prototype.send

XMLHttpRequest.prototype.open = function (method: string, url: string | URL, ...rest: any[]) {
  ;(this as any).__videoToolYoutubeUrl = String(url)
  return (youtubeOriginalOpen as any).apply(this, [method, url, ...rest])
}

XMLHttpRequest.prototype.send = function (...args: any[]) {
  this.addEventListener('load', function () {
    const url = (this as any).__videoToolYoutubeUrl || ''
    if (!YOUTUBE_PLAYER_API_PATTERNS.some(pattern => pattern.test(url))) return
    const text = String((this as XMLHttpRequest).responseText || '')
    if (text.length <= 8 * 1024 * 1024) {
      try {
        dispatchYoutubeRepeated(collectYoutubeDetail(JSON.parse(text)))
      } catch {
        // ignore non-player responses
      }
    }
  })
  return (youtubeOriginalSend as any).apply(this, args)
}

// Clear cached player response from previous page when SPA navigation starts
// This prevents stale data from being dispatched for the wrong video
let lastYtPageUrl = ''
window.addEventListener('yt-navigate-start', () => {
  lastYtPageUrl = location.href
  // Don't try to read yet — data hasn't loaded
})

// yt-page-data-updated fires when YouTube has loaded new page JSON data
// This is EARLIER than yt-navigate-finish — the player response is ready now
window.addEventListener('yt-page-data-updated', () => {
  // Only act if we actually navigated to a different page
  if (lastYtPageUrl && lastYtPageUrl !== location.href) {
    lastYtPageUrl = location.href
  }
  // Immediate read — data should be available
  tryDispatchYoutubePlayer()
  // Fallback in case the data arrives slightly later
  window.setTimeout(tryDispatchYoutubePlayer, 150)
})

// yt-navigate-finish: the navigation animation has completed
// At this point player response should definitely be available
window.addEventListener('yt-navigate-finish', () => {
  tryDispatchYoutubePlayer()
  window.setTimeout(tryDispatchYoutubePlayer, 200)
  window.setTimeout(tryDispatchYoutubePlayer, 1000)
})

// Initial page load: immediate + staggered retries
tryDispatchYoutubePlayer()
document.addEventListener('DOMContentLoaded', tryDispatchYoutubePlayer, { once: true })
window.setTimeout(tryDispatchYoutubePlayer, 600)
window.setTimeout(tryDispatchYoutubePlayer, 1800)
