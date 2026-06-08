import {
  extractJsonObject, interceptApiCalls,
  dispatchRepeated, safeNumber, scheduleAttempts,
} from './shared.js'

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
    const jsonText = extractJsonObject(text, 'ytInitialPlayerResponse')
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
      || safeNumber(b.contentLength) - safeNumber(a.contentLength)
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
    const bestVideoAtHeight = height > 0 ? `bv*[height<=${height}]` : 'bv*'
    const bestAtHeight = height > 0 ? `b[height<=${height}]` : 'b'
    const bestAudio = 'ba/b'
    if (itag) {
      return `${itag}+${bestAudio}/${itag}/${bestVideoAtHeight}+${bestAudio}/${bestAtHeight}`
    }
    return `${bestVideoAtHeight}+${bestAudio}/${bestAtHeight}`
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
        contentLength: safeNumber(format.contentLength) + (audio ? safeNumber(audio.contentLength) : 0),
        format: youtubeContainer(format.mimeType),
        mimeType: format.mimeType || 'video/mp4',
        audioUrl: audio ? urlFromYoutubeFormat(audio) : undefined,
        audioContentLength: audio ? safeNumber(audio.contentLength) : undefined,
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

  const captionTracks = player?.captions?.playerCaptionsTracklistRenderer?.captionTracks
  const subtitles = Array.isArray(captionTracks)
    ? captionTracks
        .filter((t: any) => t.baseUrl)
        .map((t: any) => ({
          lang: t.languageCode || 'und',
          label: t.name?.simpleText || t.name?.runs?.[0]?.text || t.languageCode || 'Unknown',
          url: t.baseUrl,
          format: 'vtt',
        }))
    : []

  return {
    platform: 'youtube',
    title: cleanYoutubeTitle(player.videoDetails?.title),
    pageUrl: youtubePageUrlFromVideoId(videoId),
    formats: videoFormats,
    subtitles,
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

function tryDispatchYoutubePlayer() {
  const player = readYoutubePlayerResponse()
  if (player) {
    persistYoutubeResponse(player)
  }
  dispatchRepeated(collectYoutubeDetail(player))
}

window.addEventListener('__video_tool_refresh_youtube_player', () => {
  tryDispatchYoutubePlayer()
  window.setTimeout(tryDispatchYoutubePlayer, 200)
  window.setTimeout(tryDispatchYoutubePlayer, 800)
})

interceptApiCalls(
  YOUTUBE_PLAYER_API_PATTERNS,
  (text) => {
    try { dispatchRepeated(collectYoutubeDetail(JSON.parse(text))) } catch {}
  },
  { urlKey: '__videoToolYoutubeUrl' },
)

// Clear cached player response from previous page when SPA navigation starts
let lastYtPageUrl = ''
window.addEventListener('yt-navigate-start', () => {
  lastYtPageUrl = location.href
})

window.addEventListener('yt-page-data-updated', () => {
  if (lastYtPageUrl && lastYtPageUrl !== location.href) {
    lastYtPageUrl = location.href
  }
  tryDispatchYoutubePlayer()
  window.setTimeout(tryDispatchYoutubePlayer, 150)
})

window.addEventListener('yt-navigate-finish', () => {
  tryDispatchYoutubePlayer()
  window.setTimeout(tryDispatchYoutubePlayer, 200)
  window.setTimeout(tryDispatchYoutubePlayer, 1000)
})

scheduleAttempts(tryDispatchYoutubePlayer, { onDomReady: true, delays: [600, 1800] })
