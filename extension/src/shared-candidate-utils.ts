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
  // 必须按 hostname 判断：`https://evil.com/?u=googlevideo.com` 用子串匹配
  // 会被误判成 YouTube 媒体流，进而被改写成页面 URL 下载到错误内容。
  try {
    const parsed = new URL(url)
    const host = parsed.hostname.toLowerCase()
    return host === 'googlevideo.com'
      || host.endsWith('.googlevideo.com')
      || (host.endsWith('.youtube.com') && parsed.pathname.startsWith('/videoplayback'))
  } catch {
    return false
  }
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

/**
 * 候选 URL 是否安全（防 SSRF）。
 *
 * 桌面端会用这个 URL 发请求，所以必须挡住指向本机 / 内网的地址：
 * 页面上的 `video.src` 完全由页面控制，指向 `http://127.0.0.1:<port>/...`
 * 就能让桌面端替它访问本地服务。
 *
 * 所有候选入口（平台 detail、DOM 发现的 `<video>`、DOWNLOAD_NOW）都要走这一套，
 * 否则等于留了旁路。
 */
export function isSafeCandidateUrl(url: unknown): boolean {
  if (typeof url !== 'string' || !url) return false
  // YouTube 的 itag-only 候选使用这个合成 scheme，下载前会解析成真实页面 URL，
  // 本身不会触发任何网络请求。
  if (url.startsWith('koru://youtube-format/')) return true
  let parsed: URL
  try {
    parsed = new URL(url, 'https://placeholder.invalid')
  } catch {
    return false
  }
  if (parsed.protocol !== 'http:' && parsed.protocol !== 'https:') return false
  const host = parsed.hostname.toLowerCase().replace(/^\[|\]$/g, '')
  if (host === 'localhost' || host.endsWith('.localhost') || host === '0.0.0.0') return false
  if (host === '::1' || host.startsWith('127.') || host.startsWith('169.254.')) return false
  if (host.startsWith('10.') || host.startsWith('192.168.')) return false
  if (/^172\.(1[6-9]|2\d|3[01])\./.test(host)) return false
  return true
}
