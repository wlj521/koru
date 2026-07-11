export function isLikelyAudioUrl(url: string) {
  const lower = url.toLowerCase()
  return /\.(m4a|mp3|aac|ogg)(\?|$)/i.test(lower)
    || lower.includes('mime=audio')
    || lower.includes('mime_type=audio')
    || /\/audio[/?&._-]/i.test(url)
    || /[?&]audio=/i.test(url)
    || lower.includes('audioonly')
}

export function isNonVideoMimeType(mimeType?: string) {
  const lower = String(mimeType || '').toLowerCase()
  if (!lower) return false
  return lower.startsWith('text/')
    || lower.startsWith('image/')
    || lower.startsWith('font/')
    || lower.includes('javascript')
    || lower.includes('json')
    || lower.includes('css')
    || lower.includes('html')
    || lower.includes('xml')
}

export function isLikelyStaticAssetUrl(url: string) {
  return /\.(css|js|json|png|jpe?g|gif|webp|avif|svg|ico|woff2?|ttf|otf)(\?|$)/i.test(url.toLowerCase())
}

export function captureSourceRank(value?: string) {
  switch (value) {
    case 'network': return 4
    case 'player': return 3
    case 'dom': return 2
    default: return 1
  }
}

export function isYoutubeMediaUrl(url: string) {
  const lower = url.toLowerCase()
  return lower.includes('googlevideo.com') || lower.includes('youtube.com/videoplayback')
}

export function youtubeMediaContainer(url: string, mimeType?: string) {
  const lower = `${url} ${mimeType || ''}`.toLowerCase()
  if (lower.includes('webm')) return 'webm'
  return 'mp4'
}

export function trustedContentSize(value?: number) {
  const parsed = Number(value || 0)
  return Number.isFinite(parsed) && parsed >= 100_000 && parsed <= 200 * 1024 * 1024 * 1024 ? parsed : undefined
}

export function youtubeItagFromUrl(url: string) {
  try {
    return new URL(url).searchParams.get('itag') || ''
  } catch {
    return ''
  }
}

const ITAG_QUALITY_MAP: Record<string, string> = {
  '137': '1080p', '399': '1080p',
  '136': '720p', '398': '720p',
  '135': '480p', '397': '480p',
  '134': '360p', '396': '360p',
  '133': '240p', '395': '240p',
  '160': '144p', '394': '144p',
}

export function youtubeQualityFromItag(itag: string) {
  return ITAG_QUALITY_MAP[itag] || ''
}

// yt-dlp format selector string builder. Shared by content-candidates.ts and
// platforms/youtube-main.ts (identical logic).
export function buildYoutubeFormatSelector(input: { height?: number | string; itag?: number | string }) {
  const height = Number(input.height || 0)
  const itag = String(input.itag || '').trim()
  const bestVideoAtHeight = height > 0 ? `bv*[height<=${height}]` : 'bv*'
  const bestAtHeight = height > 0 ? `b[height<=${height}]` : 'b'
  const bestAudio = 'ba/b'
  if (itag) {
    return `${itag}+${bestAudio}/${itag}/${bestVideoAtHeight}+${bestAudio}/${bestAtHeight}`
  }
  return `${bestVideoAtHeight}+${bestAudio}/${bestAtHeight}`
}

export function sanitizeFilename(value: string) {
  const cleaned = value.trim().replace(/[<>:"/\\|?*]/g, '_')
  return cleaned.length > 0 ? cleaned : 'video.mp4'
}

export function filenameFromPage(prefix: string) {
  const title = document.title
    .replace(/\s*[-_]\s*(哔哩哔哩|bilibili|YouTube|抖音|小红书).*$/i, '')
    .trim()
  return `${sanitizeFilename(title || `${prefix}_${Date.now()}`)}.mp4`
}

export function formatBytes(bytes?: number) {
  if (!bytes || bytes <= 0) return ''
  const units = ['B', 'KB', 'MB', 'GB']
  let value = bytes
  let index = 0
  while (value >= 1024 && index < units.length - 1) {
    value /= 1024
    index += 1
  }
  return `${value >= 10 || index === 0 ? value.toFixed(0) : value.toFixed(1)} ${units[index]}`
}
